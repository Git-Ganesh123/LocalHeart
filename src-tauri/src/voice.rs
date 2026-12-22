//! Talk to the AI and hear it reply. Everything runs on this computer.
//!
//! Listening is Whisper. Anna and Alba are Pocket TTS, Bella is Kokoro, and
//! Supertonic 3 reads the languages those three don't speak. All are run by
//! small command line tools (sherpa-onnx, and Pocket TTS's own), started for
//! each sentence and gone right after, so voice never sits in memory next to
//! the brain. Each part is fetched once, when it is first needed. Recordings
//! are deleted as soon as they have been turned into words.

use crate::hardware;
use crate::net;
use futures_util::StreamExt;
use rodio::cpal::{
    self,
    traits::{DeviceTrait, HostTrait, StreamTrait},
    FromSample, SizedSample,
};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::ipc::Channel;
use tokio::process::Command;

// ---------- what to fetch ----------

/// One file, checked against its fingerprint before it is ever used.
struct Part {
    name: &'static str,
    size: u64,
    sha256: &'static str,
}

const fn part(name: &'static str, size: u64, sha256: &'static str) -> Part {
    Part { name, size, sha256 }
}

const TOOLS_VERSION: &str = "v1.13.6";
const TOOLS_URL: &str = "https://github.com/k2-fsa/sherpa-onnx/releases/download/v1.13.6/";

const EARS_URL: &str = "https://huggingface.co/csukuangfj/sherpa-onnx-whisper-base/resolve/bb53ee204431c90d314c1cc08d28d23e5b7927cc/";
const EARS: [Part; 3] = [
    part(
        "base-encoder.int8.onnx",
        29_120_534,
        "0b8fb1304b6109976038efff5ace81720e00386f3ff6b54ee8c75291ca0a1e11",
    ),
    part(
        "base-decoder.int8.onnx",
        130_672_026,
        "9759d217388a01b3a4c7c15533201067b48ae819c4daafc8624e64b9409dc02d",
    ),
    part(
        "base-tokens.txt",
        816_730,
        "b34b360dbb493e781e479794586d661700670d65564001f23024971d1f2fa126",
    ),
];

const MOUTH_URL: &str = "https://huggingface.co/csukuangfj2/sherpa-onnx-supertonic-3-tts-int8-2026-05-11/resolve/cca5a0e6c96e1d2c720986bf7e75fcc81dee3ae4/";
const MOUTH: [Part; 7] = [
    part(
        "duration_predictor.int8.onnx",
        3_700_147,
        "c3eb91414d5ff8a7a239b7fe9e34e7e2bf8a8140d8375ffb14718b1c639325db",
    ),
    part(
        "text_encoder.int8.onnx",
        36_416_150,
        "c7befd5ea8c3119769e8a6c1486c4edc6a3bc8365c67621c881bbb774b9902ff",
    ),
    part(
        "vector_estimator.int8.onnx",
        78_400_833,
        "20cd86fa5c6effedfda0e7cffe5b0569ca401c440a0c3a1d72bf39286c0db3fd",
    ),
    part(
        "vocoder.int8.onnx",
        25_991_073,
        "e923d60f53f95eb1ce235f1dc33ec56d9c057823c96fa6f8acf98f32b0da6152",
    ),
    part(
        "tts.json",
        8_253,
        "42078d3aef1cd43ab43021f3c54f47d2d75ceb4e75f627f118890128b06a0d09",
    ),
    part(
        "unicode_indexer.bin",
        262_144,
        "8402ca48e5189a8950138580b0fff64db6f072f24ac07cd54ba8b2fbb9883b30",
    ),
    part(
        "voice.bin",
        517_168,
        "67d5209b0ee8ce6c74105ffbe12fe6a7628aea3b4ba2fcb308a4a67938a93ce8",
    ),
];

/// Anna and Alba. Weights without voice cloning, so nobody's voice can be copied.
const POCKET_URL: &str = "https://huggingface.co/kyutai/pocket-tts-without-voice-cloning/resolve/0fc18535ef60b43603130f82832a2b6dbbe6b04b/languages/english/";
const POCKET: [Part; 4] = [
    part(
        "model.safetensors",
        219_029_196,
        "4c56cbd171c63e8a26ea61f5d48b8a0cd8f3c51f4652c0ab9a19bfcced8c931d",
    ),
    part(
        "tokenizer.json",
        245_020,
        "f498428e1eafee50492f7be13dc9bfafcfc12e508cd0eb1b01c92ecd5d8c6687",
    ),
    part(
        "embeddings/anna.safetensors",
        7_620_408,
        "626a19a37e3cbf5cac1e6893748c3f0dd2081b26b1ce787ae0deb42cb1ddb7f6",
    ),
    part(
        "embeddings/alba.safetensors",
        6_244_152,
        "5850f417028fb2bf6de31e5e395e56ee7a21ac0e52ef31aebd4a6a2847d72e9c",
    ),
];
/// Where those files are, and how the model is built.
const POCKET_CONFIG: &str = include_str!("pocket.yaml");

const BELLA_URL: &str = "https://huggingface.co/csukuangfj/kokoro-multi-lang-v1_0/resolve/f7b96bb6bef5c5da4d3aa4f4e0498fbbf62dc78b/";
const BELLA: [Part; 10] = [
    part(
        "model.onnx",
        325_560_556,
        "b40f62b166ac8164b0627ef48a0b358eda0985e272fb03ef5252e7206305da11",
    ),
    part(
        "voices.bin",
        28_200_960,
        "1c5a5b983d3d50d8586d437a51f3faa2da7919ce76a013c081e65671a3447c29",
    ),
    part(
        "tokens.txt",
        687,
        "6ebb6bb288f20f3ae8d004d3c2ca27697da27c037d75e81a60e2a6a663f95425",
    ),
    part(
        "lexicon-us-en.txt",
        5_956_885,
        "7daaab53a181be9885b853a8582bf1838186317e5dadacbcef9c426d6fa0da14",
    ),
    part(
        "espeak-ng-data/phontab",
        55_796,
        "886f3fa402cb0ba73d483aa8ad000af47a6b7cc06293c75a97913fba68a530f6",
    ),
    part(
        "espeak-ng-data/phonindex",
        39_074,
        "3ca7b8fa3b42624e4b0f152707e7a39245fce569aa99ea47c055d9e622fcf0c4",
    ),
    part(
        "espeak-ng-data/phondata",
        550_424,
        "4e0288957874029a8c3c9f41a8f517ad4bf18127046decbdd4b9d1d6807ce3a3",
    ),
    part(
        "espeak-ng-data/intonations",
        2_040,
        "3f8af65fd3eda9759a10f021d61361c120871f463515229c925995c7f90918cc",
    ),
    part(
        "espeak-ng-data/en_dict",
        166_944,
        "71bd330ba8a2e3e8076e631508208ef49449d6147c17b7bd2b4b1e1468292e35",
    ),
    part(
        "espeak-ng-data/lang/gmw/en-US",
        257,
        "41534c2a22df5dd4f1052ff9e1a33a3ea7bff5a26b5c02bdad5ba8ddb7524704",
    ),
];

/// The tools for one kind of computer.
fn tools(os: &str, arch: &str) -> Option<Part> {
    Some(match (os, arch) {
        ("macos", "aarch64") => part(
            "sherpa-onnx-v1.13.6-osx-arm64-shared.tar.bz2",
            19_950_341,
            "19b90f21925edb21ffbc003489316353b45d31712c6e88d93eaa13a72c31cb84",
        ),
        ("macos", "x86_64") => part(
            "sherpa-onnx-v1.13.6-osx-x64-shared.tar.bz2",
            22_522_936,
            "3c7843880d564753a333ea7f834aa429b204b60fcd71de3b169c41a7ea8be904",
        ),
        ("linux", "x86_64") => part(
            "sherpa-onnx-v1.13.6-linux-x64-shared.tar.bz2",
            27_877_161,
            "58cc7d360fdedf9702954e8b585eb400bbee8668484bf25e4461d5d22ba439d8",
        ),
        ("linux", "aarch64") => part(
            "sherpa-onnx-v1.13.6-linux-aarch64-shared-cpu.tar.bz2",
            27_732_639,
            "3a11e89b5a12cd1f8809e385087df7194e8463ab240cf530e5d7cc6d7b27fae7",
        ),
        ("windows", "x86_64") => part(
            "sherpa-onnx-v1.13.6-win-x64-shared-MT-Release.tar.bz2",
            24_497_928,
            "4a296ee44c0997ab9fd4d30d7196446ab77e0ef34f0ce66b5e01b3339fce4613",
        ),
        ("windows", "aarch64") => part(
            "sherpa-onnx-v1.13.6-win-arm64-shared-MT-Release.tar.bz2",
            22_956_595,
            "8298636d8db917ca399e0c6c76152c9c19a6d29d17684965fd281e2295ca067d",
        ),
        _ => return None,
    })
}

const POCKET_TOOL_URL: &str =
    "https://github.com/kyutai-labs/pocket-tts/releases/download/v4.0.1/";

/// Pocket TTS's own tool, for the computers it is made for.
fn pocket_tool(os: &str, arch: &str) -> Option<Part> {
    Some(match (os, arch) {
        ("macos", "aarch64") => part(
            "pocket-tts-3.3.0-aarch64-apple-darwin.tar.gz",
            7_696_220,
            "ee9ca6c7c000ee72c5846e3a8ba01d08f56636d94a614d2259c3f12b8fd69afa",
        ),
        ("macos", "x86_64") => part(
            "pocket-tts-3.3.0-x86_64-apple-darwin.tar.gz",
            8_376_592,
            "f04baa94d4fc47a689cc9f11ca2b0ba869dc002f9e78e15d387c6ecaeb1d654b",
        ),
        ("linux", "x86_64") => part(
            "pocket-tts-3.3.0-x86_64-unknown-linux-gnu.tar.gz",
            8_641_335,
            "9abff0aa138a804e44052952d8c3bdaae247fb267ca8f4b83fe178897d1a0559",
        ),
        ("linux", "aarch64") => part(
            "pocket-tts-3.3.0-aarch64-unknown-linux-gnu.tar.gz",
            8_172_287,
            "2b9a727bffd86ea6d73370d675cbd91a7db118f11b7f5a60343c2d5da12b187a",
        ),
        ("windows", "x86_64") => part(
            "pocket-tts-3.3.0-x86_64-pc-windows-msvc.zip",
            7_914_990,
            "98753041f2e65744b989776f87bccb93f1f574a08afe1890c5427ec94cd6309c",
        ),
        _ => return None,
    })
}

/// The one for this computer. On Intel and AMD it needs a processor from 2013 or later.
fn my_pocket_tool() -> Option<Part> {
    #[cfg(target_arch = "x86_64")]
    if !is_x86_feature_detected!("avx2") || !is_x86_feature_detected!("fma") {
        return None;
    }
    pocket_tool(std::env::consts::OS, std::env::consts::ARCH)
}

const HEAR: &str = if cfg!(windows) {
    "sherpa-onnx-offline.exe"
} else {
    "sherpa-onnx-offline"
};
const SPEAK: &str = if cfg!(windows) {
    "sherpa-onnx-offline-tts.exe"
} else {
    "sherpa-onnx-offline-tts"
};
const POCKET_SPEAK: &str = if cfg!(windows) {
    "pocket-tts.exe"
} else {
    "pocket-tts"
};

/// The parts of voice: "ears" to listen, "pocket" for Anna and Alba, "bella"
/// for Bella, "mouth" for every language but English.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Ears,
    Mouth,
    Pocket,
    Bella,
}

impl Kind {
    pub fn parse(s: &str) -> Result<Kind, String> {
        match s {
            "ears" => Ok(Kind::Ears),
            "mouth" => Ok(Kind::Mouth),
            "pocket" => Ok(Kind::Pocket),
            "bella" => Ok(Kind::Bella),
            _ => Err("Unknown voice part.".into()),
        }
    }
    fn folder(self) -> &'static str {
        match self {
            Kind::Ears => "ears",
            Kind::Mouth => "mouth",
            Kind::Pocket => "pocket",
            Kind::Bella => "bella",
        }
    }
    fn files(self) -> (&'static str, &'static [Part]) {
        match self {
            Kind::Ears => (EARS_URL, &EARS),
            Kind::Mouth => (MOUTH_URL, &MOUTH),
            Kind::Pocket => (POCKET_URL, &POCKET),
            Kind::Bella => (BELLA_URL, &BELLA),
        }
    }
    /// The tool that runs it, and where to get that.
    fn tool(self) -> Option<(&'static str, Part)> {
        if self == Kind::Pocket {
            return my_pocket_tool().map(|p| (POCKET_TOOL_URL, p));
        }
        tools(std::env::consts::OS, std::env::consts::ARCH).map(|p| (TOOLS_URL, p))
    }
    fn tool_ready(self, root: &Path) -> bool {
        if self == Kind::Pocket {
            let mine = my_pocket_tool().map(|p| p.sha256);
            return std::fs::read_to_string(root.join("pocket").join("ready"))
                .is_ok_and(|v| Some(v.as_str()) == mine);
        }
        tools_ready(root)
    }
}

pub fn root(data: &Path) -> PathBuf {
    data.join("voice")
}

fn tools_ready(root: &Path) -> bool {
    std::fs::read_to_string(root.join("tools").join("ready")).is_ok_and(|v| v == TOOLS_VERSION)
}

fn kind_ready(root: &Path, k: Kind) -> bool {
    let (_, files) = k.files();
    files.iter().all(|f| {
        std::fs::metadata(root.join(k.folder()).join(f.name)).is_ok_and(|m| m.len() == f.size)
    })
}

#[derive(Serialize)]
pub struct PartStatus {
    pub ready: bool,
    /// Megabytes still to fetch, without the tools most parts share.
    pub mb: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub ears: PartStatus,
    pub mouth: PartStatus,
    pub bella: PartStatus,
    /// None where Anna and Alba can't run.
    pub pocket: Option<PartStatus>,
    /// Megabytes still to fetch for the tools all but Pocket share.
    pub tools_mb: u64,
    /// Bytes on disk.
    pub used: u64,
}

pub fn status(data: &Path) -> Status {
    let root = root(data);
    let tool_size = |k: Kind| match k.tool() {
        Some((_, p)) if !k.tool_ready(&root) => p.size,
        _ => 0,
    };
    let part = |k: Kind| {
        let files = kind_ready(&root, k);
        let mut left: u64 = if files {
            0
        } else {
            k.files().1.iter().map(|f| f.size).sum()
        };
        if k == Kind::Pocket {
            left += tool_size(k);
        }
        PartStatus {
            ready: files && k.tool_ready(&root),
            mb: left.div_ceil(1_000_000),
        }
    };
    Status {
        ears: part(Kind::Ears),
        mouth: part(Kind::Mouth),
        bella: part(Kind::Bella),
        pocket: my_pocket_tool().map(|_| part(Kind::Pocket)),
        tools_mb: tool_size(Kind::Ears).div_ceil(1_000_000),
        used: crate::export::size_of(&root),
    }
}

/// Fetches whatever is missing for one part. `progress` gets 0.0..=1.0.
pub async fn get(
    client: &reqwest::Client,
    data: &Path,
    k: Kind,
    progress: impl Fn(f32),
) -> Result<(), String> {
    let root = root(data);
    let mut jobs: Vec<(String, Part, PathBuf, bool)> = vec![];
    if !k.tool_ready(&root) {
        let (url, t) = k
            .tool()
            .ok_or("This voice isn't available for this kind of computer yet.")?;
        jobs.push((format!("{url}{}", t.name), t, root.clone(), true));
    }
    let (url, files) = k.files();
    let dir = root.join(k.folder());
    for f in files {
        if !std::fs::metadata(dir.join(f.name)).is_ok_and(|m| m.len() == f.size) {
            jobs.push((
                format!("{url}{}", f.name),
                part(f.name, f.size, f.sha256),
                dir.clone(),
                false,
            ));
        }
    }
    if jobs.is_empty() {
        return Ok(());
    }
    net::online()?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let total: u64 = jobs.iter().map(|j| j.1.size).sum();
    let mut before = 0u64;
    for (url, f, dir, is_tools) in jobs {
        let mut last = String::new();
        let mut ok = false;
        for attempt in 0..3 {
            if attempt > 0 {
                tokio::time::sleep(Duration::from_secs(2)).await;
            }
            match fetch(client, &url, &f, &dir, |got| {
                progress((before + got) as f32 / total as f32)
            })
            .await
            {
                Ok(()) => {
                    ok = true;
                    break;
                }
                Err(e) => last = e,
            }
        }
        if !ok {
            return Err(last);
        }
        before += f.size;
        if is_tools {
            let (archive, root) = (dir.join(f.name), root.clone());
            tokio::task::spawn_blocking(move || {
                let r = if k == Kind::Pocket {
                    unpack_pocket(&archive, &root)
                } else {
                    unpack_tools(&archive, &root)
                };
                let _ = std::fs::remove_file(&archive);
                r
            })
            .await
            .map_err(|e| e.to_string())??;
        }
    }
    Ok(())
}

/// Downloads to a ".part" file, and only keeps it if size and fingerprint match.
async fn fetch(
    client: &reqwest::Client,
    url: &str,
    f: &Part,
    dir: &Path,
    progress: impl Fn(u64),
) -> Result<(), String> {
    let tmp = dir.join(format!("{}.part", f.name));
    if let Some(d) = tmp.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    let mut out = std::fs::File::create(&tmp).map_err(|e| e.to_string())?;
    let mut hash = Sha256::new();
    let mut got = 0u64;
    let mut s = net::get(client, url).await?.bytes_stream();
    loop {
        let chunk = match tokio::time::timeout(Duration::from_secs(60), s.next()).await {
            Ok(Some(c)) => c.map_err(|_| "Lost the connection. Try again.".to_string())?,
            Ok(None) => break,
            Err(_) => return Err("The connection went quiet. Try again.".into()),
        };
        got += chunk.len() as u64;
        if got > f.size {
            break;
        }
        hash.update(&chunk);
        out.write_all(&chunk)
            .map_err(|_| "Couldn't save the file. Is the disk full?".to_string())?;
        progress(got);
    }
    drop(out);
    if got != f.size || hex::encode(hash.finalize()) != f.sha256 {
        let _ = std::fs::remove_file(&tmp);
        return Err("The download was damaged. Try again.".into());
    }
    std::fs::rename(&tmp, dir.join(f.name)).map_err(|e| e.to_string())
}

/// Keeps only the two tools and the library they need, side by side.
fn unpack_tools(archive: &Path, root: &Path) -> Result<(), String> {
    let e = |e: std::io::Error| e.to_string();
    let dir = root.join("tools");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).map_err(e)?;
    let f = std::fs::File::open(archive).map_err(e)?;
    let mut tar = tar::Archive::new(bzip2::read::BzDecoder::new(f));
    for entry in tar.entries().map_err(e)? {
        let mut entry = entry.map_err(e)?;
        if !entry.header().entry_type().is_file() {
            continue;
        }
        let name = entry
            .path()
            .ok()
            .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
            .unwrap_or_default();
        let library = matches!(
            name.as_str(),
            "libonnxruntime.so" | "libonnxruntime.dylib" | "onnxruntime.dll"
        );
        if library || name == HEAR || name == SPEAK {
            entry.unpack(dir.join(&name)).map_err(e)?;
        }
    }
    for tool in [HEAR, SPEAK] {
        let p = dir.join(tool);
        if !p.exists() {
            return Err("The voice download was missing a file.".into());
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).map_err(e)?;
        }
    }
    if cfg!(windows) {
        let p = dir.join(SPEAK);
        let mut exe = std::fs::read(&p).map_err(e)?;
        if utf8_manifest(&mut exe) {
            std::fs::write(&p, exe).map_err(e)?;
        }
    }
    std::fs::write(dir.join("ready"), TOOLS_VERSION).map_err(e)
}

/// Keeps only the tool itself, next to its model.
fn unpack_pocket(archive: &Path, root: &Path) -> Result<(), String> {
    let e = |e: std::io::Error| e.to_string();
    let dir = root.join("pocket");
    std::fs::create_dir_all(&dir).map_err(e)?;
    let to = dir.join(POCKET_SPEAK);
    let _ = std::fs::remove_file(&to);
    let f = std::fs::File::open(archive).map_err(e)?;
    let missing = || "The voice download was missing a file.".to_string();
    if archive.extension().is_some_and(|x| x == "zip") {
        let mut z = zip::ZipArchive::new(f).map_err(|e| e.to_string())?;
        let name = z
            .file_names()
            .find(|n| n.rsplit(['/', '\\']).next() == Some(POCKET_SPEAK))
            .map(str::to_string)
            .ok_or_else(missing)?;
        let mut from = z.by_name(&name).map_err(|e| e.to_string())?;
        let mut out = std::fs::File::create(&to).map_err(e)?;
        std::io::copy(&mut from, &mut out).map_err(e)?;
    } else {
        let mut tar = tar::Archive::new(flate2::read::GzDecoder::new(f));
        for entry in tar.entries().map_err(e)? {
            let mut entry = entry.map_err(e)?;
            let is_it = entry.header().entry_type().is_file()
                && entry.path().is_ok_and(|p| p.ends_with(POCKET_SPEAK));
            if is_it {
                entry.unpack(&to).map_err(e)?;
            }
        }
    }
    if !to.exists() {
        return Err(missing());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&to, std::fs::Permissions::from_mode(0o755)).map_err(e)?;
    }
    std::fs::write(dir.join("config.yaml"), POCKET_CONFIG).map_err(e)?;
    let version = my_pocket_tool().map_or("", |p| p.sha256);
    std::fs::write(dir.join("ready"), version).map_err(e)
}

/// The speaking tool reads its text from the command line, which on Windows
/// arrives in the computer's old regional code page: "é" or "日" would be
/// garbled. Windows uses UTF-8 instead when a program's manifest asks for it,
/// so ask, in the space the tool's own (empty) manifest already takes.
fn utf8_manifest(exe: &mut [u8]) -> bool {
    const OPEN: &[u8] = b"<assembly xmlns='urn:schemas-microsoft-com:asm.v1' manifestVersion='1.0'>";
    const CLOSE: &[u8] = b"</assembly>";
    const ASK: &[u8] = br#"<application xmlns="urn:schemas-microsoft-com:asm.v3"><windowsSettings><activeCodePage xmlns="http://schemas.microsoft.com/SMI/2019/WindowsSettings">UTF-8</activeCodePage></windowsSettings></application>"#;
    let find = |hay: &[u8], needle: &[u8]| hay.windows(needle.len()).position(|w| w == needle);
    let Some(from) = find(exe, OPEN).map(|i| i + OPEN.len()) else {
        return false;
    };
    let Some(len) = find(&exe[from..(from + 2048).min(exe.len())], CLOSE) else {
        return false;
    };
    if len < ASK.len() {
        return false;
    }
    exe[from..from + ASK.len()].copy_from_slice(ASK);
    exe[from + ASK.len()..from + len].fill(b' ');
    true
}

// ---------- running the tools ----------

/// A file that is gone when we are done with it, whatever happens.
struct Temp(PathBuf);

impl Temp {
    fn new(root: &Path) -> Result<Temp, String> {
        let dir = root.join("tmp");
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        Ok(Temp(dir.join(format!("{}.wav", uuid::Uuid::new_v4()))))
    }
    /// The path as the tools see it. They run inside `root`, so a user name
    /// with special letters never has to pass through a command line.
    fn arg(&self) -> String {
        format!("tmp/{}", self.0.file_name().unwrap().to_string_lossy())
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// Recordings a crash may have left behind.
pub fn clean(data: &Path) {
    let _ = std::fs::remove_dir_all(root(data).join("tmp"));
}

fn tool(root: &Path, folder: &str, name: &str) -> Command {
    let mut c = Command::new(root.join(folder).join(name));
    c.current_dir(root)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    #[cfg(windows)]
    c.creation_flags(0x0800_0000);
    c
}

fn short_on_memory() -> Result<(), String> {
    if hardware::pressure() >= 2 {
        return Err("This computer is short on memory right now. Close a few apps, then try again.".into());
    }
    Ok(())
}

// ---------- listening ----------

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Heard {
    /// How loud it is right now, 0 to 1, for the wave on screen.
    Level { level: f32 },
    /// You stopped talking (or reached the limit): time to call `listen_stop`.
    Finished,
    /// Nobody said anything.
    Nothing,
    /// The computer isn't letting us hear anything, and where to change that.
    Blocked { message: String },
    /// The microphone went away.
    Lost,
}

const TICK: Duration = Duration::from_millis(50);
const PAUSE: f32 = 1.6; // seconds of quiet that end a message
const GIVE_UP: f32 = 8.0; // seconds without a word
const LIMIT: f32 = 120.0;

/// Works out from loudness alone when someone has started and stopped talking.
#[derive(Default)]
struct Ear {
    time: f32,
    noise: Option<f32>,
    talking: f32,
    quiet: f32,
    spoke: bool,
    any_sound: bool,
}

impl Ear {
    /// `rms`: loudness of the last `secs` seconds.
    fn hear(&mut self, rms: f32, secs: f32) -> Option<Heard> {
        // Exact silence is not a quiet room: it is a microphone we may not use
        // yet, for example while the Mac is still asking for permission.
        if rms > 0.0 {
            self.any_sound = true;
        }
        self.time += secs;
        if !self.any_sound {
            return (self.time > 25.0).then(|| Heard::Blocked {
                message: blocked().into(),
            });
        }
        // The room's own noise: falls at once, creeps up so slowly that a long
        // sentence is never mistaken for it (every breath brings it back down).
        let noise = match self.noise {
            None => rms.min(0.01),
            Some(n) if rms < n => rms,
            Some(n) => n + (rms - n) * 0.0002,
        };
        self.noise = Some(noise);
        if rms > (noise * 3.0).max(0.006) {
            self.talking += secs;
            self.quiet = 0.0;
            // A click or a cough is not a word.
            if self.talking >= 0.25 {
                self.spoke = true;
            }
        } else {
            self.quiet += secs;
            if self.quiet > 0.4 {
                self.talking = 0.0;
            }
        }
        if self.spoke && (self.quiet >= PAUSE || self.time >= LIMIT) {
            Some(Heard::Finished)
        } else if !self.spoke && self.quiet >= GIVE_UP {
            Some(Heard::Nothing)
        } else {
            None
        }
    }
}

#[derive(Default)]
struct Tape {
    samples: Vec<f32>,
    rate: u32,
    spoke: bool,
}

struct Mic {
    tape: Arc<Mutex<Tape>>,
    /// Dropping this closes the microphone.
    _on: mpsc::Sender<()>,
}

// ---------- speaking ----------

struct Speaker {
    player: Arc<rodio::Player>,
    /// Dropping this closes the speaker.
    _on: mpsc::Sender<()>,
}

/// Everything voice keeps between calls.
#[derive(Default)]
pub struct Voice {
    mic: Mutex<Option<Mic>>,
    speaker: Mutex<Option<Speaker>>,
    /// Goes up each time speaking is stopped, so sentences still being made know.
    hush: AtomicU64,
    getting: tokio::sync::Mutex<()>,
}

impl Voice {
    /// One download at a time; a second caller waits, then finds it done.
    pub async fn get(
        &self,
        client: &reqwest::Client,
        data: &Path,
        k: Kind,
        progress: impl Fn(f32),
    ) -> Result<(), String> {
        let _one = self.getting.lock().await;
        get(client, data, k, progress).await
    }

    pub async fn remove(&self, data: &Path) -> Result<(), String> {
        let _one = self.getting.lock().await;
        self.cancel();
        self.quiet();
        let root = root(data);
        if root.exists() {
            std::fs::remove_dir_all(root)
                .map_err(|_| "Couldn't remove the voice files.".to_string())?;
        }
        Ok(())
    }

    /// Opens the microphone. Loudness and the end of the message go to `events`.
    pub async fn listen(&self, events: Channel<Heard>) -> Result<(), String> {
        self.quiet();
        self.cancel();
        let tape = Arc::new(Mutex::new(Tape::default()));
        let (on, off) = mpsc::channel::<()>();
        let (ready, opened) = tokio::sync::oneshot::channel();
        *self.mic.lock().unwrap() = Some(Mic {
            tape: tape.clone(),
            _on: on,
        });
        // The stream has to live and die on one thread.
        std::thread::spawn(move || record(tape, off, ready, events));
        let r = opened
            .await
            .unwrap_or_else(|_| Err("Couldn't open the microphone.".into()));
        if r.is_err() {
            self.cancel();
        }
        r
    }

    /// Closes the microphone and forgets what it heard.
    pub fn cancel(&self) {
        self.mic.lock().unwrap().take();
    }

    /// Closes the microphone and turns what it heard into words.
    pub async fn finish(&self, data: &Path, threads: usize) -> Result<String, String> {
        let Some(mic) = self.mic.lock().unwrap().take() else {
            return Ok(String::new());
        };
        let tape = std::mem::take(&mut *mic.tape.lock().unwrap());
        drop(mic);
        if !tape.spoke || tape.rate == 0 {
            return Ok(String::new());
        }
        transcribe(&root(data), &tape.samples, tape.rate, threads).await
    }

    /// Makes one sentence and queues it behind the ones already playing.
    pub async fn say(
        &self,
        data: &Path,
        text: &str,
        near: &str,
        who: Who,
        threads: usize,
    ) -> Result<(), String> {
        let turn = self.hush.load(Ordering::SeqCst);
        let hushed = || self.hush.load(Ordering::SeqCst) != turn;
        // Stay about two sentences ahead, no more.
        while self.queued() >= 2 {
            if hushed() {
                return Ok(());
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        let root = root(data);
        let made = tokio::select! {
            m = speak(&root, text, near, who, threads) => m?,
            _ = async { while !hushed() { tokio::time::sleep(Duration::from_millis(50)).await } } => return Ok(()),
        };
        let mut speaker = self.speaker.lock().unwrap();
        if hushed() {
            return Ok(());
        }
        if speaker.is_none() {
            *speaker = Some(open_speaker()?);
        }
        speaker.as_ref().unwrap().player.append(made);
        Ok(())
    }

    fn queued(&self) -> usize {
        self.speaker
            .lock()
            .unwrap()
            .as_ref()
            .map_or(0, |s| s.player.len())
    }

    /// Waits until everything queued has been heard, then lets go of the speaker.
    pub async fn said(&self) {
        let turn = self.hush.load(Ordering::SeqCst);
        while self.queued() > 0 {
            tokio::time::sleep(Duration::from_millis(60)).await;
        }
        let mut speaker = self.speaker.lock().unwrap();
        if self.hush.load(Ordering::SeqCst) == turn {
            speaker.take();
        }
    }

    /// Stops speaking at once.
    pub fn quiet(&self) {
        let mut speaker = self.speaker.lock().unwrap();
        self.hush.fetch_add(1, Ordering::SeqCst);
        speaker.take();
    }
}

/// Runs on its own thread until `off` closes or the message is over.
fn record(
    tape: Arc<Mutex<Tape>>,
    off: mpsc::Receiver<()>,
    ready: tokio::sync::oneshot::Sender<Result<(), String>>,
    events: Channel<Heard>,
) {
    let (lost, gone) = mpsc::channel::<()>();
    let _stream = match open_mic(tape.clone(), lost) {
        Ok(s) => s,
        Err(e) => {
            let _ = ready.send(Err(e));
            return;
        }
    };
    let _ = ready.send(Ok(()));
    let mut ear = Ear::default();
    let mut seen = 0;
    let mut last = Instant::now();
    loop {
        match off.recv_timeout(TICK) {
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            _ => return,
        }
        if gone.try_recv().is_ok() {
            let _ = events.send(Heard::Lost);
            return;
        }
        let secs = last.elapsed().as_secs_f32();
        last = Instant::now();
        let mut t = tape.lock().unwrap();
        let rms = loudness(&t.samples[seen..]);
        seen = t.samples.len();
        let over = ear.hear(rms, secs);
        t.spoke = ear.spoke;
        drop(t);
        // Loudness feels logarithmic: a whisper should still move the wave.
        let level = ((rms.max(1e-4).log10() + 2.6) / 1.9).clamp(0.0, 1.0);
        let _ = events.send(Heard::Level { level });
        if let Some(e) = over {
            let _ = events.send(e);
            return;
        }
    }
}

fn loudness(s: &[f32]) -> f32 {
    if s.is_empty() {
        return 0.0;
    }
    (s.iter().map(|x| x * x).sum::<f32>() / s.len() as f32).sqrt()
}

fn mic_error(e: cpal::Error) -> String {
    match e.kind() {
        cpal::ErrorKind::PermissionDenied => blocked().into(),
        cpal::ErrorKind::DeviceBusy => "Another app is using the microphone.".into(),
        _ => "Couldn't open the microphone.".into(),
    }
}

/// Where to allow the microphone on this computer.
fn blocked() -> &'static str {
    if cfg!(target_os = "macos") {
        "LocalHeart can't hear you. Allow it in System Settings, Privacy & Security, Microphone."
    } else if cfg!(windows) {
        "LocalHeart can't hear you. Allow it in Settings, Privacy & security, Microphone."
    } else {
        "LocalHeart can't hear you. Check the microphone in your sound settings."
    }
}

fn open_mic(tape: Arc<Mutex<Tape>>, lost: mpsc::Sender<()>) -> Result<cpal::Stream, String> {
    let device = cpal::default_host()
        .default_input_device()
        .ok_or("No microphone found. Plug one in and try again.")?;
    let config = device.default_input_config().map_err(mic_error)?;
    tape.lock().unwrap().rate = config.sample_rate();
    let format = config.sample_format();
    let stream = match format {
        cpal::SampleFormat::F32 => build::<f32>(&device, config, tape, lost),
        cpal::SampleFormat::I16 => build::<i16>(&device, config, tape, lost),
        cpal::SampleFormat::U16 => build::<u16>(&device, config, tape, lost),
        cpal::SampleFormat::I32 => build::<i32>(&device, config, tape, lost),
        cpal::SampleFormat::I24 => build::<cpal::I24>(&device, config, tape, lost),
        cpal::SampleFormat::I8 => build::<i8>(&device, config, tape, lost),
        cpal::SampleFormat::U8 => build::<u8>(&device, config, tape, lost),
        _ => return Err("This microphone isn't supported yet.".into()),
    }
    .map_err(mic_error)?;
    stream.play().map_err(mic_error)?;
    Ok(stream)
}

fn build<T>(
    device: &cpal::Device,
    config: cpal::SupportedStreamConfig,
    tape: Arc<Mutex<Tape>>,
    lost: mpsc::Sender<()>,
) -> Result<cpal::Stream, cpal::Error>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    let channels = config.channels().max(1) as usize;
    let most = config.sample_rate() as usize * (LIMIT as usize + 30);
    device.build_input_stream(
        config.into(),
        move |data: &[T], _| {
            let mut t = tape.lock().unwrap();
            if t.samples.len() < most {
                t.samples.extend(data.chunks(channels).map(|frame| {
                    frame.iter().map(|s| f32::from_sample_(*s)).sum::<f32>() / channels as f32
                }));
            }
        },
        move |e| {
            // Hiccups are fine; only a microphone that is gone ends the recording.
            if !matches!(
                e.kind(),
                cpal::ErrorKind::DeviceChanged
                    | cpal::ErrorKind::Xrun
                    | cpal::ErrorKind::RealtimeDenied
            ) {
                let _ = lost.send(());
            }
        },
        None,
    )
}

fn open_speaker() -> Result<Speaker, String> {
    let (on, off) = mpsc::channel::<()>();
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut sink = match rodio::DeviceSinkBuilder::open_default_sink() {
            Ok(s) => s,
            Err(_) => {
                let _ = tx.send(None);
                return;
            }
        };
        sink.log_on_drop(false);
        let _ = tx.send(Some(Arc::new(rodio::Player::connect_new(sink.mixer()))));
        let _ = off.recv(); // until the Speaker is dropped
    });
    match rx.recv_timeout(Duration::from_secs(5)) {
        Ok(Some(player)) => Ok(Speaker { player, _on: on }),
        _ => Err("No speaker found. Check your sound settings.".into()),
    }
}

// ---------- words from sound ----------

/// Whisper hears 30 seconds at a time, so cut longer messages in the quietest spot.
fn cuts(samples: &[f32], rate: u32) -> Vec<&[f32]> {
    let rate = rate as usize;
    let (from, to, step) = (18 * rate, 28 * rate, (rate / 5).max(1));
    let mut out = vec![];
    let mut rest = samples;
    while rest.len() > to {
        let at = (from..to - step)
            .step_by(step)
            .min_by(|a, b| {
                loudness(&rest[*a..a + step]).total_cmp(&loudness(&rest[*b..b + step]))
            })
            .unwrap_or(from)
            + step / 2;
        out.push(&rest[..at]);
        rest = &rest[at..];
    }
    out.push(rest);
    out
}

async fn transcribe(
    root: &Path,
    samples: &[f32],
    rate: u32,
    threads: usize,
) -> Result<String, String> {
    short_on_memory()?;
    let mut files = vec![];
    for piece in cuts(samples, rate) {
        let t = Temp::new(root)?;
        std::fs::write(&t.0, wav(piece, rate)).map_err(|e| e.to_string())?;
        files.push(t);
    }
    let run = tool(root, "tools", HEAR)
        .args([
            "--whisper-encoder=ears/base-encoder.int8.onnx",
            "--whisper-decoder=ears/base-decoder.int8.onnx",
            "--tokens=ears/base-tokens.txt",
            &format!("--num-threads={threads}"),
        ])
        .args(files.iter().map(Temp::arg))
        .output();
    let out = match tokio::time::timeout(Duration::from_secs(120), run).await {
        Ok(Ok(o)) if o.status.success() => o.stdout,
        _ => return Err("Couldn't make out the words. Try again.".into()),
    };
    Ok(words(&String::from_utf8_lossy(&out)))
}

/// The text from the tool's JSON lines, without Whisper's stage directions.
fn words(out: &str) -> String {
    let said: Vec<String> = out
        .lines()
        .filter(|l| l.starts_with('{'))
        .filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok())
        .filter_map(|v| v.get("text").and_then(|t| t.as_str()).map(str::to_string))
        .collect();
    // "[Music]", "(coughs)", "*sighs*": sounds, not words.
    let notes = regex::Regex::new(r"\[[^\]]*\]|\([^)]*\)|\*[^*]*\*|♪").unwrap();
    notes
        .replace_all(&said.join(" "), " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn wav(samples: &[f32], rate: u32) -> Vec<u8> {
    let len = samples.len() as u32 * 2;
    let mut w = Vec::with_capacity(44 + len as usize);
    w.extend(b"RIFF");
    w.extend((36 + len).to_le_bytes());
    w.extend(b"WAVEfmt ");
    w.extend(16u32.to_le_bytes());
    w.extend(1u16.to_le_bytes()); // plain PCM
    w.extend(1u16.to_le_bytes()); // one channel
    w.extend(rate.to_le_bytes());
    w.extend((rate * 2).to_le_bytes());
    w.extend(2u16.to_le_bytes());
    w.extend(16u16.to_le_bytes());
    w.extend(b"data");
    w.extend(len.to_le_bytes());
    for s in samples {
        w.extend(((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
    }
    w
}

/// Reads back a 16-bit, one-channel WAV: its rate and samples.
fn unwav(b: &[u8]) -> Option<(u32, Vec<f32>)> {
    if b.get(0..4)? != b"RIFF" || b.get(8..12)? != b"WAVE" {
        return None;
    }
    let u32_at = |i: usize| Some(u32::from_le_bytes(b.get(i..i + 4)?.try_into().ok()?));
    let (mut at, mut rate) = (12, 0);
    loop {
        let (id, len) = (b.get(at..at + 4)?, u32_at(at + 4)? as usize);
        let body = at + 8;
        if id == b"fmt " {
            // PCM, one channel, 16 bits: what the speaking tool writes.
            if b.get(body..body + 4)? != [1, 0, 1, 0] || b.get(body + 14..body + 16)? != [16, 0] {
                return None;
            }
            rate = u32_at(body + 4)?;
        } else if id == b"data" {
            let pcm = b.get(body..(body + len).min(b.len()))?;
            let samples = pcm
                .chunks_exact(2)
                .map(|c| i16::from_le_bytes([c[0], c[1]]) as f32 / 32768.0)
                .collect();
            return (rate > 0).then_some((rate, samples));
        }
        at = body + len + (len & 1);
    }
}

// ---------- sound from words ----------

/// The voices people can pick. They speak English.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Who {
    Anna,
    Alba,
    Bella,
}

impl Who {
    pub fn parse(s: &str) -> Result<Who, String> {
        match s {
            "anna" => Ok(Who::Anna),
            "alba" => Ok(Who::Alba),
            "bella" => Ok(Who::Bella),
            _ => Err("Unknown voice.".into()),
        }
    }
}

/// What `speak` answers when the languages part is needed but not here yet.
const OTHER_LANGUAGES: &str = "other-languages";

/// Languages the voices speak: whatlang's code, then the voice's.
const SPOKEN: &[(&str, &str)] = &[
    ("eng", "en"), ("kor", "ko"), ("jpn", "ja"), ("ara", "ar"), ("bul", "bg"), ("ces", "cs"),
    ("dan", "da"), ("deu", "de"), ("ell", "el"), ("spa", "es"), ("est", "et"), ("fin", "fi"),
    ("fra", "fr"), ("hin", "hi"), ("hrv", "hr"), ("hun", "hu"), ("ind", "id"), ("ita", "it"),
    ("lit", "lt"), ("lav", "lv"), ("nld", "nl"), ("pol", "pl"), ("por", "pt"), ("ron", "ro"),
    ("rus", "ru"), ("slk", "sk"), ("slv", "sl"), ("swe", "sv"), ("tur", "tr"), ("ukr", "uk"),
    ("vie", "vi"),
];

/// The language to read a sentence in, or None when no voice speaks it. One
/// sentence is often too little to tell, so `near`, the question and the answer
/// so far, helps out.
pub fn language(text: &str, near: &str) -> Option<&'static str> {
    let code = |l: whatlang::Lang| SPOKEN.iter().find(|s| s.0 == l.code()).map(|s| s.1);
    let Some(info) = whatlang::detect(text) else {
        return Some("en");
    };
    if info.script() != whatlang::Script::Latin {
        return code(info.lang());
    }
    let sure = |i: whatlang::Info, least: f64| {
        (i.script() == whatlang::Script::Latin && i.confidence() > least).then(|| code(i.lang()))?
    };
    sure(info, 0.9)
        .or_else(|| sure(whatlang::detect(near)?, 0.45))
        // A few Latin letters could be anything; English reads them best.
        .or(Some("en"))
}

async fn speak(
    root: &Path,
    text: &str,
    near: &str,
    who: Who,
    threads: usize,
) -> Result<rodio::buffer::SamplesBuffer, String> {
    short_on_memory()?;
    // Text that starts with a dash would look like an option to the tools.
    let text = text.trim_start_matches(|c: char| c == '-' || c.is_whitespace());
    let lang = language(text, near).ok_or("The voice doesn't speak this language yet.")?;
    let out = Temp::new(root)?;
    let mut run = if lang != "en" {
        if !(tools_ready(root) && kind_ready(root, Kind::Mouth)) {
            return Err(OTHER_LANGUAGES.into());
        }
        let mut c = tool(root, "tools", SPEAK);
        c.args([
            "--supertonic-duration-predictor=mouth/duration_predictor.int8.onnx",
            "--supertonic-text-encoder=mouth/text_encoder.int8.onnx",
            "--supertonic-vector-estimator=mouth/vector_estimator.int8.onnx",
            "--supertonic-vocoder=mouth/vocoder.int8.onnx",
            "--supertonic-tts-json=mouth/tts.json",
            "--supertonic-unicode-indexer=mouth/unicode_indexer.bin",
            "--supertonic-voice-style=mouth/voice.bin",
            // More steps sound better and take longer.
            if threads > 2 { "--num-steps=8" } else { "--num-steps=5" },
            "--sid=0",
            &format!("--num-threads={threads}"),
            &format!("--lang={lang}"),
            &format!("--output-filename={}", out.arg()),
            text,
        ]);
        c
    } else if who == Who::Bella {
        let mut c = tool(root, "tools", SPEAK);
        c.args([
            "--kokoro-model=bella/model.onnx",
            "--kokoro-voices=bella/voices.bin",
            "--kokoro-tokens=bella/tokens.txt",
            "--kokoro-lexicon=bella/lexicon-us-en.txt",
            "--kokoro-data-dir=bella/espeak-ng-data",
            "--sid=2",
            &format!("--num-threads={threads}"),
            &format!("--output-filename={}", out.arg()),
            text,
        ]);
        c
    } else {
        let mut c = tool(root, "pocket", POCKET_SPEAK);
        let voice = if who == Who::Alba { "alba" } else { "anna" };
        c.env("RAYON_NUM_THREADS", threads.to_string())
            // Everything it needs is here. It must never go looking online.
            .env("HF_HUB_OFFLINE", "1")
            // A third less memory, and quicker.
            .args(["generate", "--quiet", "--quantize"])
            .args(["--config", "pocket/config.yaml"])
            .arg(format!("--voice=pocket/embeddings/{voice}.safetensors"))
            .arg(format!("--output-path={}", out.arg()))
            .arg(format!("--text={text}"));
        c
    };
    let run = run.output();
    let failed = || "Couldn't read that aloud. Try again.".to_string();
    match tokio::time::timeout(Duration::from_secs(90), run).await {
        Ok(Ok(o)) if o.status.success() => {}
        _ => return Err(failed()),
    }
    let (rate, samples) = std::fs::read(&out.0)
        .ok()
        .and_then(|b| unwav(&b))
        .ok_or_else(failed)?;
    Ok(rodio::buffer::SamplesBuffer::new(
        std::num::NonZero::new(1).unwrap(),
        std::num::NonZero::new(rate).ok_or_else(failed)?,
        samples,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ear(parts: &[(f32, f32)]) -> (Option<Heard>, f32) {
        let mut e = Ear::default();
        for (rms, secs) in parts {
            for _ in 0..(secs / 0.05).round() as usize {
                if let Some(h) = e.hear(*rms, 0.05) {
                    return (Some(h), e.time);
                }
            }
        }
        (None, e.time)
    }

    #[test]
    fn knows_when_you_stop_talking() {
        // A second of room noise, three of speech, then quiet.
        let (h, at) = ear(&[(0.002, 1.0), (0.08, 3.0), (0.002, 5.0)]);
        assert_eq!(h, Some(Heard::Finished));
        assert!((5.4..5.8).contains(&at), "{at}");
        // Talking without a breath for 20 seconds is still talking.
        let (h, at) = ear(&[(0.002, 1.0), (0.08, 20.0), (0.002, 5.0)]);
        assert_eq!(h, Some(Heard::Finished));
        assert!((22.4..22.8).contains(&at), "{at}");
        // Pauses for breath don't end it.
        assert_eq!(ear(&[(0.002, 0.5), (0.08, 1.0), (0.002, 1.2), (0.08, 1.0)]).0, None);
        // A noisy fan is not a voice.
        assert_eq!(ear(&[(0.02, 60.0)]).0, Some(Heard::Nothing));
        // A single click isn't either.
        assert_eq!(ear(&[(0.002, 1.0), (0.3, 0.1), (0.002, 9.0)]).0, Some(Heard::Nothing));
        // Exact zeros: the Mac is still asking, or said no.
        assert_eq!(ear(&[(0.0, 20.0)]).0, None);
        assert!(matches!(ear(&[(0.0, 30.0)]).0, Some(Heard::Blocked { .. })));
        assert_eq!(ear(&[(0.0, 10.0), (0.002, 1.0), (0.08, 2.0), (0.002, 2.0)]).0, Some(Heard::Finished));
        // It never records for ever.
        assert_eq!(ear(&[(0.002, 0.5), (0.08, 1.0), (0.002, 0.5), (0.3, 300.0)]).0, Some(Heard::Finished));
    }

    #[test]
    fn long_messages_are_cut_in_quiet_spots() {
        let rate = 1000;
        let mut s = vec![0.5f32; 70 * rate];
        s[25 * rate..26 * rate].fill(0.0);
        let c = cuts(&s, rate as u32);
        assert_eq!(c.iter().map(|p| p.len()).sum::<usize>(), s.len());
        assert!(c.iter().all(|p| p.len() <= 28 * rate));
        assert!((25 * rate..26 * rate).contains(&c[0].len()), "{}", c[0].len());
        assert_eq!(cuts(&s[..5000], rate as u32).len(), 1);
        assert_eq!(cuts(&[], 16000).len(), 1);
    }

    #[test]
    fn wav_round_trip() {
        let s = [0.0, 0.5, -0.5, 1.0, -1.0, 2.0];
        let (rate, back) = unwav(&wav(&s, 44100)).unwrap();
        assert_eq!(rate, 44100);
        assert_eq!(back.len(), s.len());
        assert!((back[1] - 0.5).abs() < 0.001 && back[5] > 0.99);
        assert!(unwav(b"RIFFxxxxWAVE").is_none());
        assert!(unwav(b"").is_none());
    }

    #[test]
    fn keeps_words_and_drops_stage_directions() {
        let out = "noise\n{\"lang\":\"en\",\"text\":\" Hello [Music] there.\"}\nx.wav\n{\"text\":\" (coughs) How are you?\"}\n";
        assert_eq!(words(out), "Hello there. How are you?");
        assert_eq!(words("{\"text\": \" [BLANK_AUDIO]\"}"), "");
        assert_eq!(words("not json"), "");
    }

    #[test]
    fn picks_the_language() {
        assert_eq!(language("Hi!", ""), Some("en"));
        assert_eq!(language("The heart pumps blood around your whole body, all day.", ""), Some("en"));
        assert_eq!(language("Los planetas giran alrededor del sol porque la gravedad los atrae.", ""), Some("es"));
        assert_eq!(language("Die Pflanzen brauchen Wasser und Licht, damit sie wachsen können.", ""), Some("de"));
        assert_eq!(language("植物は光と水で食べ物を作ります。", ""), Some("ja"));
        assert_eq!(language("पौधे सूरज की रोशनी से खाना बनाते हैं", ""), Some("hi"));
        assert_eq!(language("植物通过光合作用制造食物", ""), None);
        assert_eq!(language("42", ""), Some("en"));
        // Short sentences follow the answer they are in.
        let es = "¿Por qué el cielo es azul? Claro, te lo explico. La luz del sol se dispersa en la atmósfera.";
        assert_eq!(language("El cielo es azul.", es), Some("es"));
        let en = "How do I cook pasta? Sure! Boil some water with salt, then add the pasta and stir it.";
        assert_eq!(language("Pasta carbonara uses guanciale and pecorino.", en), Some("en"));
        assert_eq!(language("Step one: mix flour, salt and butter.", ""), Some("en"));
    }

    #[test]
    fn windows_tool_learns_utf8_without_growing() {
        let head = "junk<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\r\n<assembly xmlns='urn:schemas-microsoft-com:asm.v1' manifestVersion='1.0'>";
        let body = " ".repeat(238); // what the real tool has to spare
        let mut exe = format!("{head}{body}</assembly>\r\nmore").into_bytes();
        let len = exe.len();
        assert!(utf8_manifest(&mut exe));
        assert_eq!(exe.len(), len);
        let s = String::from_utf8(exe).unwrap();
        assert!(s.starts_with(head) && s.ends_with("</assembly>\r\nmore"));
        assert!(s.contains("UTF-8</activeCodePage>"));
        assert!(!utf8_manifest(&mut b"no manifest here".to_vec()));
    }

    #[test]
    fn every_download_is_pinned() {
        let all = EARS.iter().chain(&MOUTH).chain(&POCKET).chain(&BELLA);
        for p in all {
            assert_eq!(p.sha256.len(), 64, "{}", p.name);
        }
        for (os, arch) in [
            ("macos", "aarch64"), ("macos", "x86_64"), ("linux", "x86_64"),
            ("linux", "aarch64"), ("windows", "x86_64"), ("windows", "aarch64"),
        ] {
            let t = tools(os, arch).unwrap();
            assert!(t.name.contains(TOOLS_VERSION) && TOOLS_URL.contains(TOOLS_VERSION));
        }
        assert!(tools("linux", "riscv64").is_none());
        assert!(pocket_tool("macos", "aarch64").is_some());
        // No tool for these yet: people there get Bella.
        assert!(pocket_tool("windows", "aarch64").is_none());
        // The config finds its files next to it, never online.
        assert!(!POCKET_CONFIG.contains("hf://") && !POCKET_CONFIG.contains("https://"));
    }

    /// Really downloads both, says a sentence and hears it back.
    /// Run with: cargo test real_voice -- --ignored
    #[tokio::test]
    #[ignore]
    async fn real_voice() {
        let mut b = reqwest::Client::builder().user_agent("LocalHeart-test");
        // Behind a TLS-inspecting proxy, trust its CA too.
        if let Some(pem) = std::env::var("EXTRA_CA").ok().and_then(|p| std::fs::read(p).ok()) {
            for c in reqwest::Certificate::from_pem_bundle(&pem).unwrap() {
                b = b.add_root_certificate(c);
            }
        }
        let client = b.build().unwrap();
        // A folder name with letters old code pages don't have.
        let data = std::env::temp_dir().join("lh-voice-tést-日");
        assert!(tools(std::env::consts::OS, std::env::consts::ARCH).is_some());
        let root = root(&data);
        let spanish = "Las plantas necesitan agua y luz para crecer cada día.";
        for k in [Kind::Ears, Kind::Pocket, Kind::Bella] {
            get(&client, &data, k, |_| {}).await.unwrap();
        }
        if !status(&data).mouth.ready {
            assert_eq!(speak(&root, spanish, spanish, Who::Anna, 3).await.err().unwrap(), OTHER_LANGUAGES);
        }
        get(&client, &data, Kind::Mouth, |_| {}).await.unwrap();
        let st = status(&data);
        for p in [&st.ears, &st.mouth, &st.bella, st.pocket.as_ref().unwrap()] {
            assert!(p.ready && p.mb == 0);
        }
        let english = "- Plants make food from sunlight and water. \"Café\" is French, 日 is not.";
        for (who, text, want) in [
            (Who::Anna, english, "sunlight"),
            (Who::Alba, english, "sunlight"),
            (Who::Bella, english, "sunlight"),
            (Who::Bella, spanish, "plantas"),
        ] {
            let sound = speak(&root, text, text, who, 3).await.unwrap();
            let rate = rodio::Source::sample_rate(&sound).get();
            let samples: Vec<f32> = sound.collect();
            let heard = transcribe(&root, &samples, rate, 3).await.unwrap();
            println!("{heard}");
            assert!(heard.to_lowercase().contains(want), "{heard}");
        }
        // Nothing is left behind.
        assert_eq!(std::fs::read_dir(root.join("tmp")).unwrap().count(), 0);
    }
}
