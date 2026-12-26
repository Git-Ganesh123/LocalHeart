//! Bring your own brain: a .gguf model file from anywhere, checked and added
//! without the internet. The person's file is only ever read, never changed.

use crate::catalog::{self, FileOpt, Model};
use crate::db::{self, LocalModel};
use crate::{hardware, place, AppState};
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::{self, BufReader, Read, Seek, SeekFrom, Write};
use std::path::Path;

/// Marks a brain that came from the person's own file.
pub const SOURCE: &str = "file";

const DAMAGED: &str = "This file looks damaged or only half downloaded. Try getting it again.";
const NOT_GGUF: &str = "That isn't a GGUF file. Look for one ending in .gguf.";

/// What a GGUF file says about itself.
#[derive(Debug, Default, PartialEq)]
struct Header {
    arch: String,
    name: String,
    license: String,
    kind: String,
    /// More than 1 when the model is cut into several files.
    pieces: u64,
    experts: u64,
    experts_used: u64,
    /// How its numbers are stored, as a code.
    format: u64,
    /// It knows how a chat is laid out, so it was made for chatting.
    chats: bool,
    /// All its numbers, and how many of those sit in experts.
    weights: u64,
    expert_weights: u64,
}

enum Value {
    Number(u64),
    Text(String),
    Other,
}

/// Reads a GGUF header. The file is untrusted, so every size is checked
/// before it is used.
struct Reader<R> {
    r: R,
}

impl<R: Read + Seek> Reader<R> {
    fn bytes<const N: usize>(&mut self) -> io::Result<[u8; N]> {
        let mut b = [0; N];
        self.r.read_exact(&mut b)?;
        Ok(b)
    }
    fn u32(&mut self) -> io::Result<u32> {
        Ok(u32::from_le_bytes(self.bytes()?))
    }
    fn u64(&mut self) -> io::Result<u64> {
        Ok(u64::from_le_bytes(self.bytes()?))
    }
    fn skip(&mut self, n: u64) -> io::Result<()> {
        // Past the end is caught by the next read.
        let n = i64::try_from(n).map_err(|_| bad())?;
        self.r.seek_relative(n)
    }
    /// The start of a text. Long ones, like chat templates, are only passed over.
    fn text(&mut self) -> io::Result<String> {
        let len = self.u64()?;
        let keep = len.min(1024);
        let mut b = vec![0; keep as usize];
        self.r.read_exact(&mut b)?;
        self.skip(len - keep)?;
        Ok(String::from_utf8_lossy(&b).into_owned())
    }
    fn value(&mut self, kind: u32) -> io::Result<Value> {
        Ok(match kind {
            0 | 1 | 7 => Value::Number(self.bytes::<1>()?[0] as u64),
            2 | 3 => Value::Number(u16::from_le_bytes(self.bytes()?) as u64),
            4 | 5 => Value::Number(self.u32()? as u64),
            10 | 11 => Value::Number(self.u64()?),
            6 => {
                self.skip(4)?;
                Value::Other
            }
            12 => {
                self.skip(8)?;
                Value::Other
            }
            8 => Value::Text(self.text()?),
            9 => {
                let (of, count) = (self.u32()?, self.u64()?);
                let size = match of {
                    0 | 1 | 7 => 1,
                    2 | 3 => 2,
                    4..=6 => 4,
                    10..=12 => 8,
                    8 => {
                        for _ in 0..count {
                            let len = self.u64()?;
                            self.skip(len)?;
                        }
                        0
                    }
                    _ => return Err(bad()),
                };
                self.skip(count.checked_mul(size).ok_or_else(bad)?)?;
                Value::Other
            }
            _ => return Err(bad()),
        })
    }
}

fn bad() -> io::Error {
    io::ErrorKind::InvalidData.into()
}

fn read_header<R: Read + Seek>(r: R, size: u64) -> io::Result<Header> {
    let mut r = Reader { r };
    // The magic word was checked already; then the version.
    r.skip(4)?;
    if !(2..=3).contains(&r.u32()?) {
        return Err(bad());
    }
    let (tensors, facts) = (r.u64()?, r.u64()?);
    if tensors > 1_000_000 || facts > 1_000_000 {
        return Err(bad());
    }

    let mut h = Header::default();
    let mut align = 32;
    for _ in 0..facts {
        let key = r.text()?;
        let kind = r.u32()?;
        match (key.as_str(), r.value(kind)?) {
            ("general.architecture", Value::Text(t)) => h.arch = t,
            ("general.name", Value::Text(t)) => h.name = t,
            ("general.license", Value::Text(t)) => h.license = t,
            ("general.type", Value::Text(t)) => h.kind = t,
            ("general.alignment", Value::Number(n)) if n > 0 => align = n,
            ("general.file_type", Value::Number(n)) => h.format = n,
            ("split.count", Value::Number(n)) => h.pieces = n,
            ("tokenizer.chat_template", _) => h.chats = true,
            (k, Value::Number(n)) if k.ends_with(".expert_count") => h.experts = n,
            (k, Value::Number(n)) if k.ends_with(".expert_used_count") => h.experts_used = n,
            _ => {}
        }
    }

    let mut last = 0;
    for _ in 0..tensors {
        let name = r.text()?;
        let dims = r.u32()?;
        if dims > 8 {
            return Err(bad());
        }
        let mut n = 1u64;
        for _ in 0..dims {
            n = n.checked_mul(r.u64()?).ok_or_else(bad)?;
        }
        r.u32()?;
        last = last.max(r.u64()?);
        h.weights = h.weights.saturating_add(n);
        if name.contains("_exps") {
            h.expert_weights = h.expert_weights.saturating_add(n);
        }
    }
    // The weights come after the header. A download that stopped early ends
    // before the last of them starts.
    let start = r.r.stream_position()?.checked_next_multiple_of(align);
    if h.pieces <= 1
        && start
            .and_then(|s| s.checked_add(last))
            .map_or(true, |s| s >= size)
    {
        return Err(bad());
    }
    Ok(h)
}

/// Model families that turn text into numbers or sounds, not into answers.
const NOT_CHATTY: &[&str] = &[
    "bert",
    "t5encoder",
    "whisper",
    "wavtokenizer",
    "clip",
    "embedding",
];

/// Says no, in plain words, to files that can't be chatted with.
fn check(h: &Header) -> Result<(), String> {
    if h.pieces > 1 {
        return Err("This brain is cut into several files. Look for it as one single file.".into());
    }
    if h.kind == "mmproj" || h.arch == "clip" {
        return Err(
            "This file only adds pictures to another brain. Get the main file instead.".into(),
        );
    }
    if h.kind == "adapter" {
        return Err("This file only changes another brain. Get the full brain instead.".into());
    }
    if h.weights == 0 || h.kind == "vocab" || h.kind == "imatrix" {
        return Err("This file has no brain in it. Look for a bigger .gguf file.".into());
    }
    if NOT_CHATTY.iter().any(|a| h.arch.contains(a)) {
        return Err("This kind of AI can't chat. Look for a chat or instruct model.".into());
    }
    Ok(())
}

/// Tells files apart by their size and a few samples. Reading all of a big
/// file would take too long.
fn fingerprint(f: &mut File, size: u64) -> io::Result<String> {
    const SAMPLE: u64 = 1 << 20;
    let mut hash = Sha256::new();
    hash.update(size.to_le_bytes());
    for at in [0, size / 3, size / 3 * 2, size.saturating_sub(SAMPLE)] {
        f.seek(SeekFrom::Start(at))?;
        let mut b = vec![];
        f.take(SAMPLE).read_to_end(&mut b)?;
        hash.update(&b);
    }
    Ok(hex::encode(&hash.finalize()[..12]))
}

/// A checked file, as a brain. Slow on a slow disk: run it off the main thread.
/// `called` is a better name than the file's, when there is one.
/// Also says whether it was made for chatting.
pub fn inspect(path: &Path, called: Option<&str>) -> Result<(Model, bool), String> {
    let cant = |_| "Couldn't open that file.".to_string();
    let mut f = File::open(path).map_err(cant)?;
    let meta = f.metadata().map_err(cant)?;
    let mut magic = [0; 4];
    if !meta.is_file() || f.read_exact(&mut magic).is_err() || &magic != b"GGUF" {
        return Err(NOT_GGUF.into());
    }
    f.rewind().map_err(cant)?;
    let size = meta.len();
    let h = read_header(BufReader::with_capacity(1 << 16, &f), size).map_err(|_| DAMAGED)?;
    check(&h)?;
    let id = fingerprint(&mut f, size).map_err(cant)?;

    let file = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let stem = called.map(String::from).unwrap_or_else(|| {
        path.file_stem()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default()
    });
    let params = h.weights as f64 / 1e9;
    let active_params = (h.experts > 0 && h.experts_used > 0 && h.expert_weights > 0).then(|| {
        let share = (h.experts_used as f64 / h.experts as f64).min(1.0);
        (h.weights - h.expert_weights) as f64 / 1e9 + h.expert_weights as f64 / 1e9 * share
    });
    let model = Model {
        name: name(&stem, &h.name),
        real: "Your own file".into(),
        tagline: "Added by you".into(),
        summary: String::new(),
        good_for: vec![],
        family: false,
        params,
        active_params,
        rank: 0.0,
        license: if h.license.trim().is_empty() {
            "unknown".into()
        } else {
            clean(&h.license)
        },
        license_url: String::new(),
        restrictive: false,
        source: SOURCE.into(),
        color: catalog::hash_color(&id),
        // Also how its makers' settings are found, so keep the name in it.
        repo: stem,
        files: vec![FileOpt {
            quant: catalog::quant(&file).unwrap_or_else(|| format_name(h.format).into()),
            file,
            size,
            sha256: None,
        }],
        gated: false,
        curated: false,
        best: None,
        released: None,
        knows: None,
        id: format!("{SOURCE}-{id}"),
    };
    Ok((model, h.chats))
}

/// The usual formats, for files whose name doesn't say.
fn format_name(code: u64) -> &'static str {
    match code {
        1 => "F16",
        2 => "Q4_0",
        7 => "Q8_0",
        12 => "Q3_K_M",
        14 => "Q4_K_S",
        15 => "Q4_K_M",
        16 => "Q5_K_S",
        17 => "Q5_K_M",
        18 => "Q6_K",
        _ => "GGUF",
    }
}

/// A short single line, whatever the file claims.
fn clean(s: &str) -> String {
    let s: String = s.chars().filter(|c| !c.is_control()).collect();
    s.trim().chars().take(60).collect()
}

/// The file's name, which people recognise. If that says nothing, the name inside.
fn name(stem: &str, inside: &str) -> String {
    let says_nothing = |s: &str| {
        matches!(
            s.to_lowercase().as_str(),
            "" | "model" | "ggml model" | "download" | "unsloth"
        ) || s.to_lowercase().starts_with("sha256")
    };
    [stem, inside]
        .into_iter()
        .map(|s| clean(&catalog::friendly(s)))
        .find(|s| !says_nothing(s))
        .unwrap_or_else(|| "My brain".into())
}

/// Clears copies that were cut off when the app closed.
pub fn clean_up(models: &Path) {
    for e in std::fs::read_dir(models.join(SOURCE))
        .into_iter()
        .flatten()
        .flatten()
    {
        if e.path().extension().is_some_and(|x| x == "part") {
            let _ = std::fs::remove_file(e.path());
        }
    }
}

/// Puts the file in LocalHeart's folder, so it still works if the original is
/// moved or deleted. On the same disk both names share one file, which takes
/// no time and no extra space. Otherwise it is copied.
fn bring(from: &Path, to: &Path, size: u64, progress: impl Fn(f32)) -> Result<(), String> {
    let dir = to.parent().ok_or("Not found")?;
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    // Follow shortcuts, so we never link to a link.
    let from = from
        .canonicalize()
        .map_err(|_| "Couldn't open that file.".to_string())?;
    // Already in place: there is nothing to bring, and nothing to replace.
    if to.canonicalize().is_ok_and(|t| t == from) {
        return Ok(());
    }
    let _ = std::fs::remove_file(to);
    if std::fs::hard_link(&from, to).is_ok() {
        return Ok(());
    }
    let free = hardware::free_space(dir);
    if free > 0 && free < size + 500_000_000 {
        return Err(format!(
            "Not enough free space. This needs {:.1} GB.",
            size as f64 / 1e9
        ));
    }
    let part = dir.join(format!("{}.part", uuid::Uuid::new_v4()));
    let done = copy(&from, &part, size, progress)
        .and_then(|_| std::fs::rename(&part, to))
        .map_err(|_| "Couldn't copy the file. Is its disk still connected?".to_string());
    if done.is_err() {
        let _ = std::fs::remove_file(&part);
    }
    done
}

pub fn copy(from: &Path, to: &Path, size: u64, progress: impl Fn(f32)) -> io::Result<()> {
    let (mut from, mut to) = (File::open(from)?, File::create(to)?);
    let mut buf = vec![0; 4 << 20];
    let mut done = 0u64;
    loop {
        let n = from.read(&mut buf)?;
        if n == 0 {
            break;
        }
        to.write_all(&buf[..n])?;
        done += n as u64;
        progress((done as f32 / size.max(1) as f32).min(1.0));
    }
    if done != size {
        return Err(io::ErrorKind::UnexpectedEof.into());
    }
    to.sync_all()
}

/// Checks the file again and adds it, ready to chat. Blocking.
pub fn add(
    state: &AppState,
    path: &Path,
    called: Option<&str>,
    progress: impl Fn(f32),
) -> Result<LocalModel, String> {
    let (model, _) = inspect(path, called)?;
    if let Some(m) = db::model(&state.db(), &model.id) {
        if Path::new(&m.path).exists() {
            return Ok(m);
        }
    }
    let (_, fit) = catalog::pick(&model, &state.hardware(), catalog::FIT_CTX);
    if fit == "big" {
        return Err("This brain is too big for this computer and could freeze it.".into());
    }
    let pick = model.files[0].clone();
    let to = place::ready(state)?
        .join(SOURCE)
        .join(format!("{}.gguf", model.id));
    bring(path, &to, pick.size, progress)?;
    let m = LocalModel {
        id: model.id,
        catalog_id: None,
        name: model.name,
        real: model.real,
        source: model.source,
        repo: model.repo,
        file: pick.file,
        quant: pick.quant,
        size: pick.size,
        sha256: None,
        url: String::new(),
        path: to.to_string_lossy().into(),
        license: model.license,
        color: model.color,
        family: false,
        params: model.params,
        status: "ready".into(),
        done: pick.size,
        last_used_at: None,
        released: None,
    };
    db::insert_model(&state.db(), &m).map_err(|e| e.to_string())?;
    Ok(m)
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::io::Cursor;
    use std::path::PathBuf;

    fn text(s: &str) -> Vec<u8> {
        [&(s.len() as u64).to_le_bytes()[..], s.as_bytes()].concat()
    }

    /// A tiny made-up GGUF: some facts, one normal weight and one expert weight.
    fn gguf(facts: &[(&str, &str)], extra: &[u8], extra_count: u64) -> Vec<u8> {
        let mut b = b"GGUF".to_vec();
        b.extend(3u32.to_le_bytes());
        b.extend(2u64.to_le_bytes());
        b.extend((facts.len() as u64 + extra_count).to_le_bytes());
        for (k, v) in facts {
            b.extend(text(k));
            b.extend(8u32.to_le_bytes());
            b.extend(text(v));
        }
        b.extend(extra);
        for (name, at) in [
            ("blk.0.attn.weight", 0u64),
            ("blk.0.ffn_up_exps.weight", 64),
        ] {
            b.extend(text(name));
            b.extend(2u32.to_le_bytes());
            b.extend(8u64.to_le_bytes());
            b.extend(2u64.to_le_bytes());
            b.extend(0u32.to_le_bytes());
            b.extend(at.to_le_bytes());
        }
        b.resize(b.len().next_multiple_of(32) + 128, 1);
        b
    }

    fn number(key: &str, n: u32) -> Vec<u8> {
        [
            text(key),
            4u32.to_le_bytes().to_vec(),
            n.to_le_bytes().to_vec(),
        ]
        .concat()
    }

    fn read(b: &[u8]) -> io::Result<Header> {
        read_header(Cursor::new(b), b.len() as u64)
    }

    /// The smallest file that passes for a brain.
    pub fn brain() -> Vec<u8> {
        gguf(&[("general.architecture", "llama")], &[], 0)
    }

    pub fn temp() -> PathBuf {
        let d = std::env::temp_dir().join(format!("lh-own-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn reads_what_a_file_says() {
        // A list of words and a list of numbers come before the facts we want.
        let mut extra = [text("tokenizer.ggml.tokens"), 9u32.to_le_bytes().to_vec()].concat();
        extra.extend(8u32.to_le_bytes());
        extra.extend(2u64.to_le_bytes());
        extra.extend(text("hello"));
        extra.extend(text("world"));
        extra.extend(text("tokenizer.ggml.scores"));
        extra.extend(9u32.to_le_bytes());
        extra.extend(6u32.to_le_bytes());
        extra.extend(3u64.to_le_bytes());
        extra.extend([0; 12]);
        extra.extend(number("llama.expert_count", 8));
        extra.extend(number("llama.expert_used_count", 2));
        let long = "x".repeat(5000);
        let facts = [
            ("general.architecture", "llama"),
            ("tokenizer.chat_template", &long),
        ];
        let h = read(&gguf(&facts, &extra, 4)).unwrap();
        assert_eq!(h.arch, "llama");
        assert!(h.chats);
        assert_eq!((h.experts, h.experts_used), (8, 2));
        assert_eq!((h.weights, h.expert_weights), (32, 16));
        assert!(check(&h).is_ok());
    }

    /// Cut anywhere, or with any byte changed, a file gives an answer or an
    /// error. It never crashes, hangs or asks for huge memory.
    #[test]
    fn damaged_files_are_refused_calmly() {
        let whole = gguf(
            &[("general.architecture", "llama")],
            &number("split.count", 1),
            1,
        );
        assert!(read(&whole).is_ok());
        for end in 0..whole.len() - 64 {
            assert!(read(&whole[..end]).is_err(), "cut at {end}");
        }
        for at in 4..whole.len() {
            for v in [0, 1, 0x7f, 0xff] {
                let mut b = whole.clone();
                b[at] = v;
                let _ = read(&b);
            }
        }
    }

    #[test]
    fn only_whole_chat_brains() {
        let no = |facts: &[(&str, &str)], extra: &[u8], n| {
            check(&read(&gguf(facts, extra, n)).unwrap()).unwrap_err()
        };
        assert!(no(&[("general.architecture", "clip")], &[], 0).contains("pictures"));
        assert!(no(&[("general.type", "adapter")], &[], 0).contains("full brain"));
        assert!(no(&[("general.architecture", "nomic-bert")], &[], 0).contains("can't chat"));
        assert!(no(&[], &number("split.count", 3), 1).contains("several files"));
    }

    #[test]
    fn names_people_recognise() {
        assert_eq!(name("Qwen3-4B-Instruct-Q4_K_M", "x"), "Qwen3 4B");
        assert_eq!(name("model", "Llama 3.2 1B"), "Llama 3.2 1B");
        assert_eq!(name("ggml-model-Q4_K_M", ""), "My brain");
        assert_eq!(name("a\nb", ""), "a b");
        assert_eq!(name("é_模型", ""), "é 模型");
    }

    #[test]
    fn brings_the_file_and_leaves_the_original() {
        let d = temp();
        let from = d.join("My-Model-7B-Q5_K_M.gguf");
        std::fs::write(&from, gguf(&[("general.architecture", "llama")], &[], 0)).unwrap();
        let (m, chats) = inspect(&from, None).unwrap();
        assert!(!chats);
        assert_eq!(
            (m.name.as_str(), m.files[0].quant.as_str()),
            ("My Model 7B", "Q5_K_M")
        );

        let to = d.join("models/file/a.gguf");
        bring(&from, &to, m.files[0].size, |_| {}).unwrap();
        // Same file, same id, whatever it's called.
        assert_eq!(inspect(&to, None).unwrap().0.id, m.id);
        // Taking away either one leaves the other.
        std::fs::remove_file(&to).unwrap();
        assert!(from.exists());
        bring(&from, &to, m.files[0].size, |_| {}).unwrap();
        std::fs::remove_file(&from).unwrap();
        // Adding the file that is already in place must not lose it.
        bring(&to, &to, m.files[0].size, |_| {}).unwrap();
        assert!(to.exists());
        assert!(inspect(&to, None).is_ok());

        // The plain copy, for another disk.
        let copied = d.join("b.gguf");
        copy(&to, &copied, m.files[0].size, |_| {}).unwrap();
        assert_eq!(std::fs::read(&to).unwrap(), std::fs::read(&copied).unwrap());
        assert!(copy(&to, &copied, m.files[0].size + 1, |_| {}).is_err());

        std::fs::write(d.join("notes.gguf"), "hello there").unwrap();
        assert_eq!(inspect(&d.join("notes.gguf"), None).unwrap_err(), NOT_GGUF);
        assert!(inspect(&d, None).is_err());
        let _ = std::fs::remove_dir_all(d);
    }

    /// Run with: LH_GGUF=... cargo test real_file -- --ignored --nocapture
    #[test]
    #[ignore]
    fn real_file() {
        let t = std::time::Instant::now();
        let (m, chats) = inspect(Path::new(&std::env::var("LH_GGUF").unwrap()), None).unwrap();
        println!("{m:#?}\n{:?}", t.elapsed());
        assert!(chats && m.params > 0.05);
    }
}
