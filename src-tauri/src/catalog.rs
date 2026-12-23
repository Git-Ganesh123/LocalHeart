//! The model list: a curated catalogue plus live Hugging Face search,
//! each with a plain "will it run?" verdict for this computer.

use crate::hardware::Hardware;
use crate::net;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::OnceLock;

const BUNDLED: &str = include_str!("../../catalog/catalog.json");

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct FileOpt {
    pub quant: String,
    pub file: String,
    pub size: u64,
    pub sha256: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Model {
    pub id: String,
    pub name: String,
    pub real: String,
    pub tagline: String,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub good_for: Vec<String>,
    #[serde(default)]
    pub family: bool,
    pub params: f64,
    /// For "mixture of experts" models: billions used per word (speed), if less than params.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_params: Option<f64>,
    /// How good it is overall, for picking the top pick (higher is better).
    #[serde(default)]
    pub rank: f64,
    pub license: String,
    pub license_url: String,
    pub restrictive: bool,
    /// hf or ollama
    pub source: String,
    pub repo: String,
    pub files: Vec<FileOpt>,
    pub color: String,
    #[serde(default)]
    pub gated: bool,
    #[serde(default)]
    pub curated: bool,
    /// The settings its makers recommend, from the model card.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub best: Option<Best>,
    /// "2025-04": when it came out. For a search result, when it was put online.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub released: Option<String>,
    /// "2024-08": the newest things it learned from, only when its makers say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub knows: Option<String>,
}

/// Sampling settings a model's makers recommend in its model card or
/// generation_config.json. Anything left out keeps LocalHeart's own default.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Best {
    pub temperature: f32,
    pub top_p: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub top_k: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_p: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repeat_penalty: Option<f32>,
    /// Who recommends them, e.g. "Qwen".
    pub by: String,
}

#[derive(Deserialize)]
struct Catalog {
    models: Vec<Model>,
}

/// A model plus the file picked for this computer and its verdict.
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Offer {
    #[serde(flatten)]
    pub model: Model,
    pub pick: FileOpt,
    /// great, ok or big
    pub fit: String,
    pub recommended: bool,
    /// Memory it uses while chatting, in GB.
    pub need_gb: f64,
    /// Rough words per second on this computer.
    pub words_per_sec: f64,
}

pub fn bundled() -> Vec<Model> {
    let mut c: Catalog = serde_json::from_str(BUNDLED).expect("catalog.json is valid");
    for m in &mut c.models {
        m.curated = true;
    }
    c.models
}

/// Brains found by search get the settings of the catalogue brain from the
/// same family. Checked in order, so specific names come first.
const FAMILIES: &[(&str, &str)] = &[
    ("qwen3", "nova"),
    ("qwen2.5", "byte"),
    ("gemma-3", "pip"),
    ("llama-3", "harbor"),
    ("llama3", "harbor"),
    ("smollm3", "hop"),
    ("smollm2", "seed"),
    ("gpt-oss", "orbit"),
    ("mistral-small-3.2", "vista"),
];

/// The makers' settings for a brain. Only ever read from the bundled
/// catalogue, never from a download, search result or shared link.
pub fn best_for(catalog_id: Option<&str>, repo: &str) -> Option<Best> {
    static BEST: OnceLock<HashMap<String, Best>> = OnceLock::new();
    let all = BEST.get_or_init(|| {
        bundled()
            .into_iter()
            .filter_map(|m| m.best.map(|b| (m.id, b)))
            .collect()
    });
    if let Some(id) = catalog_id {
        return all.get(id).cloned();
    }
    // "bartowski/Qwen_Qwen3-4B-GGUF" -> "bartowski/qwen-qwen3-4b-gguf"
    let name = repo.to_lowercase().replace(['_', ' '], "-");
    FAMILIES
        .iter()
        .find(|(key, _)| name.contains(key))
        .and_then(|(_, id)| all.get(*id).cloned())
}

/// Estimated memory a model needs, in GB: file + chat memory + overhead.
/// Memory a model needs while running, in GB: the file, its short-term
/// memory for the chat (grows with `ctx`), and working space.
pub fn need_gb(size: u64, params: f64, ctx: u32) -> f64 {
    let chat_memory = (0.05 + params * 0.025) * (ctx as f64 / 1024.0);
    size as f64 / 1e9 + chat_memory + 0.7
}

/// The chat memory used to judge fit. The engine trims longer settings
/// down on small computers, so this is what it will really run with.
pub const FIT_CTX: u32 = 4096;

/// Rough words per second: reading the whole model once per word.
pub fn words_per_sec(size_gb: f64, hw: &Hardware) -> f64 {
    let tokens = hw.speed_gbs * 0.75 / size_gb.max(0.1);
    // About 3 tokens make 2 words.
    (tokens * 0.66 * 10.0).round() / 10.0
}

/// great: plenty of room and quick replies. ok: works, but tight or slower.
/// big: would squeeze the computer, so we don't offer it.
pub fn fit(need: f64, size_gb: f64, hw: &Hardware) -> &'static str {
    let wps = words_per_sec(size_gb, hw);
    if need <= 0.8 * hw.budget_gb && wps >= 8.0 {
        "great"
    } else if need <= hw.budget_gb && wps >= 4.0 {
        "ok"
    } else {
        "big"
    }
}

/// The longest chat memory that keeps the model inside the budget.
pub fn safe_ctx(size: u64, params: f64, wanted: u32, hw: &Hardware) -> u32 {
    [32768u32, 16384, 8192, 4096, 2048]
        .into_iter()
        .filter(|c| *c <= wanted.max(2048))
        .find(|c| need_gb(size, params, *c) <= hw.budget_gb)
        .unwrap_or(2048)
}

/// The part of the file read for each word, in GB (smaller for mixture-of-experts models).
pub fn read_gb(m: &Model, size: u64) -> f64 {
    let share = m
        .active_params
        .map(|a| (a / m.params).clamp(0.05, 1.0))
        .unwrap_or(1.0);
    size as f64 / 1e9 * share
}

const ORDER: &[&str] = &["Q6_K", "Q5_K_M", "Q4_K_M", "Q3_K_M"];

/// Highest quality file that runs great; else the smallest that runs at all.
pub fn pick(m: &Model, hw: &Hardware, _ctx: u32) -> (FileOpt, &'static str) {
    let ctx = FIT_CTX;
    let mut opts: Vec<&FileOpt> = ORDER
        .iter()
        .filter_map(|q| m.files.iter().find(|f| f.quant == *q))
        .collect();
    if opts.is_empty() {
        opts = m.files.iter().collect();
    }
    for f in &opts {
        if fit(need_gb(f.size, m.params, ctx), read_gb(m, f.size), hw) == "great" {
            return ((*f).clone(), "great");
        }
    }
    let smallest = opts.iter().min_by_key(|f| f.size).expect("model has files");
    (
        (*smallest).clone(),
        fit(
            need_gb(smallest.size, m.params, ctx),
            read_gb(m, smallest.size),
            hw,
        ),
    )
}

pub fn offers(models: Vec<Model>, hw: &Hardware, ctx: u32) -> Vec<Offer> {
    let mut out: Vec<Offer> = models
        .into_iter()
        .filter(|m| !m.files.is_empty())
        .map(|mut m| {
            // Only the bundled catalogue decides a brain's best settings.
            m.best = best_for(m.curated.then_some(m.id.as_str()), &m.repo);
            let (pick, fit) = pick(&m, hw, ctx);
            let need = need_gb(pick.size, m.params, FIT_CTX);
            Offer {
                words_per_sec: words_per_sec(read_gb(&m, pick.size), hw),
                need_gb: (need * 10.0).round() / 10.0,
                model: m,
                pick,
                fit: fit.into(),
                recommended: false,
            }
        })
        .collect();
    // Recommend the best general-purpose curated brain that still runs great.
    // Old laptops with nothing "great" get the best one that runs okay.
    for want in ["great", "ok"] {
        if let Some(best) = out
            .iter_mut()
            .filter(|o| {
                o.model.curated && o.fit == want && o.model.good_for.iter().any(|g| g == "chat")
            })
            .max_by(|a, b| {
                a.model
                    .rank
                    .total_cmp(&b.model.rank)
                    .then(a.model.params.total_cmp(&b.model.params))
            })
        {
            best.recommended = true;
            break;
        }
    }
    out
}

// ---------- Hugging Face search ----------

#[derive(Deserialize)]
struct HfHit {
    id: String,
    #[serde(default)]
    tags: Vec<String>,
    #[serde(default)]
    downloads: u64,
    #[serde(default)]
    gated: serde_json::Value,
    /// "2025-04-28T15:03:11.000Z"
    #[serde(rename = "createdAt")]
    created_at: Option<String>,
}

#[derive(Deserialize)]
struct HfFile {
    path: String,
    #[serde(default)]
    size: u64,
    lfs: Option<HfLfs>,
}

#[derive(Deserialize)]
struct HfLfs {
    oid: String,
    size: u64,
}

const OPEN_LICENSES: &[&str] = &[
    "apache-2.0",
    "mit",
    "bsd-3-clause",
    "bsd-2-clause",
    "cc-by-4.0",
    "cc0-1.0",
];
const COLORS: &[&str] = &[
    "#FF7A3D", "#7BE0A8", "#8DB8FF", "#FFC857", "#F7A8C8", "#A98BFF", "#5FD4E8",
];

fn quant_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| {
        Regex::new(r"(?i)[-_.](Q[2-8]_K(?:_[SML])?|Q[4-8]_0|IQ[1-4]_[A-Z]+|F16|BF16)\.gguf$")
            .unwrap()
    })
}

/// "Qwen3-8B-Q4_K_M.gguf" -> "Q4_K_M"
pub fn quant(file: &str) -> Option<String> {
    Some(quant_re().captures(file)?.get(1)?.as_str().to_uppercase())
}

fn params_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(r"(?i)(?:^|[-_ ])(\d+(?:\.\d+)?)[bB](?:$|[-_ ])").unwrap())
}

/// "bartowski/Qwen_Qwen3-8B-Instruct-GGUF" -> "Qwen3 8B"
pub fn friendly(repo: &str) -> String {
    let base = repo.rsplit('/').next().unwrap_or(repo);
    let mut s = base.to_string();
    for cut in [
        "-GGUF",
        "-gguf",
        "_GGUF",
        "-Instruct",
        "-instruct",
        "-it",
        "-Chat",
        "-chat",
    ] {
        s = s.replace(cut, "");
    }
    // Drop a leading "Org_" copy prefix.
    if let Some((a, b)) = s.split_once('_') {
        let first = |s: &str| s.chars().next().map(|c| c.to_ascii_lowercase());
        if !a.is_empty() && first(a) == first(b) {
            s = b.to_string();
        }
    }
    static NOISE: OnceLock<Regex> = OnceLock::new();
    let noise = NOISE.get_or_init(|| {
        Regex::new(
            r"(?i)[-_. ](i?q\d(_[a-z0-9]+)*|f16|bf16|fp16|imatrix|i1|gguf|quantized)(?:$|[-_. ])",
        )
        .unwrap()
    });
    while let Some(m) = noise.find(&s) {
        let end = if m.end() < s.len() {
            m.end() - 1
        } else {
            m.end()
        };
        s.replace_range(m.start()..end, "");
    }
    s.replace(['-', '_'], " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn hash_color(s: &str) -> String {
    let h = s
        .bytes()
        .fold(7u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32));
    COLORS[(h as usize) % COLORS.len()].into()
}

pub async fn search(client: &reqwest::Client, query: &str) -> Result<Vec<Model>, String> {
    let q: String = query.chars().take(80).collect();
    let mut url = reqwest::Url::parse("https://huggingface.co/api/models").unwrap();
    url.query_pairs_mut()
        .append_pair("search", q.trim())
        .append_pair("filter", "gguf")
        .append_pair("pipeline_tag", "text-generation")
        .append_pair("sort", "downloads")
        .append_pair("direction", "-1")
        .append_pair("limit", "16");
    let hits: Vec<HfHit> = net::get(client, url.as_str())
        .await?
        .json()
        .await
        .map_err(|_| "Search answered in an odd way.".to_string())?;

    let tasks = hits.into_iter().map(|h| {
        let client = client.clone();
        async move {
            let url = format!("https://huggingface.co/api/models/{}/tree/main", h.id);
            let files: Vec<HfFile> = net::get(&client, &url).await.ok()?.json().await.ok()?;
            Some(to_model(h, files))
        }
    });
    let found = futures_util::future::join_all(tasks).await;

    // One card per base model: keep the most downloaded build.
    let mut seen: HashMap<String, Model> = HashMap::new();
    let mut order = vec![];
    for m in found.into_iter().flatten().flatten() {
        let key = m.name.to_lowercase();
        if !seen.contains_key(&key) {
            order.push(key.clone());
            seen.insert(key, m);
        }
    }
    Ok(order.into_iter().filter_map(|k| seen.remove(&k)).collect())
}

fn to_model(h: HfHit, files: Vec<HfFile>) -> Option<Model> {
    let opts: Vec<FileOpt> = files
        .into_iter()
        .filter(|f| f.path.ends_with(".gguf") && !f.path.contains('/'))
        .filter(|f| !f.path.to_lowercase().contains("mmproj") && !f.path.contains("-of-0"))
        .filter_map(|f| {
            let quant = quant(&f.path)?;
            let (size, sha) = match f.lfs {
                Some(l) => (l.size, Some(l.oid)),
                None => (f.size, None),
            };
            Some(FileOpt {
                quant,
                file: f.path,
                size,
                sha256: sha,
            })
        })
        .collect();
    if opts.is_empty() {
        return None;
    }
    let real = friendly(&h.id);
    let params = params_re()
        .captures(&real)
        .and_then(|c| c[1].parse::<f64>().ok())
        .unwrap_or_else(|| {
            let q4 = opts
                .iter()
                .find(|f| f.quant == "Q4_K_M")
                .unwrap_or(&opts[0]);
            q4.size as f64 / 1e9 / 0.6
        });
    let license = h
        .tags
        .iter()
        .find_map(|t| t.strip_prefix("license:"))
        .unwrap_or("unknown")
        .to_string();
    let gated = !matches!(
        h.gated,
        serde_json::Value::Bool(false) | serde_json::Value::Null
    );
    let org = h.id.split('/').next().unwrap_or("").to_string();
    Some(Model {
        id: format!("hf:{}", h.id),
        name: real.clone(),
        real: format!("by {org}"),
        tagline: format!("{} downloads", compact(h.downloads)),
        summary: String::new(),
        good_for: vec![],
        family: false,
        params,
        active_params: None,
        rank: 0.0,
        restrictive: !OPEN_LICENSES.contains(&license.as_str()),
        license_url: format!("https://huggingface.co/{}", h.id),
        license,
        source: "hf".into(),
        color: hash_color(&h.id),
        repo: h.id,
        files: opts,
        gated,
        curated: false,
        best: None,
        released: h.created_at.and_then(|d| d.get(..7).map(String::from)),
        knows: None,
    })
}

fn compact(n: u64) -> String {
    match n {
        n if n >= 1_000_000 => format!("{:.1}M", n as f64 / 1e6),
        n if n >= 1_000 => format!("{}k", n / 1000),
        n => n.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hw(budget: f64) -> Hardware {
        Hardware {
            ram_gb: 16.0,
            free_ram_gb: 10.0,
            threads: 4,
            backend: "cuda".into(),
            budget_gb: budget,
            speed_gbs: 200.0,
            os: "linux".into(),
            arch: "x86_64".into(),
            ..Default::default()
        }
    }

    /// An Apple chip Mac with `ram` GB, sized the way the app sizes it.
    fn mac(ram: f64, chip: &str) -> Hardware {
        Hardware {
            ram_gb: ram,
            free_ram_gb: ram * 0.3,
            cpu_name: chip.into(),
            threads: 3,
            backend: "metal".into(),
            budget_gb: crate::hardware::budget(ram, ram * 0.3, true, None),
            speed_gbs: crate::hardware::speed(chip, true, false),
            os: "macos".into(),
            arch: "aarch64".into(),
            ..Default::default()
        }
    }

    fn by_id(id: &str) -> Model {
        bundled().into_iter().find(|m| m.id == id).unwrap()
    }

    #[test]
    fn catalog_parses() {
        let m = bundled();
        assert!(m.len() >= 8);
        assert!(m.iter().all(|m| !m.files.is_empty()));
    }

    #[test]
    fn picks_best_file_that_fits() {
        let (f, fit) = pick(&by_id("sage"), &hw(20.0), 8192);
        assert_eq!((f.quant.as_str(), fit), ("Q6_K", "great"));
        let (f, _) = pick(&by_id("sage"), &hw(8.0), 8192);
        assert_eq!(f.quant, "Q4_K_M");
        assert_eq!(pick(&by_id("titan"), &hw(8.0), 8192).1, "big");
    }

    /// The bug that froze an 8 GB MacBook: never recommend anything that
    /// leaves macOS short of memory.
    #[test]
    fn eight_gb_mac_stays_safe() {
        let h = mac(8.6, "Apple M2");
        assert!(h.budget_gb <= 4.2, "budget {}", h.budget_gb);
        let offers = offers(bundled(), &h, 8192);
        for o in &offers {
            if o.fit != "big" {
                assert!(
                    o.need_gb <= h.budget_gb,
                    "{} needs {}",
                    o.model.name,
                    o.need_gb
                );
                assert!(o.words_per_sec >= 4.0, "{} too slow", o.model.name);
            }
        }
        let rec = offers.iter().find(|o| o.recommended).expect("a pick");
        assert!(
            rec.pick.size < 2_600_000_000,
            "{} is {} bytes",
            rec.model.name,
            rec.pick.size
        );
        assert_ne!(
            offers.iter().find(|o| o.model.id == "pip").unwrap().fit,
            "great"
        );
        for big in ["sage", "muse", "atlas", "oracle", "titan"] {
            assert_eq!(
                offers.iter().find(|o| o.model.id == big).unwrap().fit,
                "big",
                "{big}"
            );
        }
        // The engine trims chat memory to fit.
        let swift = by_id("swift");
        assert!(
            need_gb(
                swift.files[0].size,
                swift.params,
                safe_ctx(swift.files[0].size, swift.params, 32768, &h)
            ) <= h.budget_gb
        );
    }

    #[test]
    #[ignore]
    fn print_table() {
        for (ram, chip) in [
            (8.6, "Apple M2"),
            (17.2, "Apple M2"),
            (25.8, "Apple M3"),
            (34.4, "Apple M2 Pro"),
        ] {
            let h = mac(ram, chip);
            println!("\n{chip} {ram} GB  budget {:.1}", h.budget_gb);
            for o in offers(bundled(), &h, 8192) {
                println!(
                    "  {:8} {:6} {:4.1}GB need {:4.1} {:5.1} w/s {}{}",
                    o.model.id,
                    o.pick.quant,
                    o.pick.size as f64 / 1e9,
                    o.need_gb,
                    o.words_per_sec,
                    o.fit,
                    if o.recommended { " *" } else { "" }
                );
            }
        }
    }

    #[test]
    fn bigger_macs_get_bigger_brains() {
        let rec = |h: &Hardware| {
            offers(bundled(), h, 8192)
                .into_iter()
                .find(|o| o.recommended)
                .unwrap()
        };
        assert!(rec(&mac(17.2, "Apple M2")).model.params >= 3.5);
        assert!(rec(&mac(34.4, "Apple M2 Pro")).model.params >= 8.0);
    }

    #[test]
    fn processor_only_prefers_small_files() {
        let mut h = hw(10.0);
        h.backend = "cpu".into();
        h.speed_gbs = 25.0;
        assert_eq!(pick(&by_id("atlas"), &h, 8192).1, "big");
        assert_eq!(pick(&by_id("spark"), &h, 8192).1, "great");
    }

    /// Old laptop rescue: a 4 GB processor-only machine still gets an
    /// honest, tiny pick and nothing that would choke it.
    #[test]
    fn old_laptop_gets_a_tiny_pick() {
        let mut h = hw(crate::hardware::budget(6.0, 3.0, false, None));
        h.ram_gb = 6.0;
        h.backend = "cpu".into();
        h.speed_gbs = 12.0;
        let offers = offers(bundled(), &h, 4096);
        let rec = offers.iter().find(|o| o.recommended).expect("a pick");
        assert!(rec.model.params <= 1.0, "{}", rec.model.name);
        for o in offers.iter().filter(|o| o.fit != "big") {
            assert!(
                o.need_gb <= h.budget_gb,
                "{} needs {}",
                o.model.name,
                o.need_gb
            );
        }
    }

    /// Safe mode on an 8 GB Mac (the default there): processor only, still a
    /// quick pick, and nothing that needs the graphics chip.
    #[test]
    fn eight_gb_mac_safe_mode() {
        let h = mac(8.6, "Apple M2");
        assert!(crate::hardware::safe_by_default(&h));
        let h = crate::hardware::into_safe(h);
        assert_eq!(h.backend, "cpu");
        let offers = offers(bundled(), &h, 4096);
        let rec = offers.iter().find(|o| o.recommended).expect("a pick");
        assert!(
            rec.words_per_sec >= 8.0,
            "{} {}",
            rec.model.name,
            rec.words_per_sec
        );
        assert!(rec.pick.size < 2_600_000_000, "{}", rec.model.name);
        assert!(!crate::hardware::safe_by_default(&mac(16.0, "Apple M2")));
    }

    #[test]
    fn friendly_names() {
        assert_eq!(friendly("bartowski/Qwen_Qwen3-8B-GGUF"), "Qwen3 8B");
        assert_eq!(
            friendly("bartowski/Llama-3.2-3B-Instruct-GGUF"),
            "Llama 3.2 3B"
        );
        assert_eq!(friendly("Qwen/Qwen3-14B-GGUF"), "Qwen3 14B");
        assert_eq!(
            friendly("hugging-quants/Llama-3.2-1B-Instruct-Q4_K_M-GGUF"),
            "Llama 3.2 1B"
        );
        assert_eq!(friendly("x/Llama-3.2-1B-Q8_0-GGUF"), "Llama 3.2 1B");
        // Noise in the middle goes; the words around it stay whole and apart.
        assert_eq!(friendly("x/Mistral-Q4_K_M-v2-GGUF"), "Mistral v2");
        assert_eq!(friendly("x/Mistral-imatrix-Q4_K_M-v2"), "Mistral v2");
    }

    #[test]
    fn makers_settings_are_sane() {
        let all = bundled();
        let with: Vec<_> = all.iter().filter(|m| m.best.is_some()).collect();
        assert!(with.len() >= 20, "most brains have their makers' settings");
        for m in with {
            let b = m.best.as_ref().unwrap();
            assert!((0.0..=1.5).contains(&b.temperature), "{}", m.id);
            assert!(b.top_p > 0.0 && b.top_p <= 1.0, "{}", m.id);
            assert!(b.top_k.map_or(true, |k| (1..=100).contains(&k)), "{}", m.id);
            assert!(
                b.min_p.map_or(true, |p| (0.0..=0.2).contains(&p)),
                "{}",
                m.id
            );
            assert!(!b.by.is_empty(), "{}", m.id);
        }
    }

    #[test]
    fn searched_brains_borrow_their_familys_settings() {
        let best = |repo| best_for(None, repo).map(|b| b.by);
        assert_eq!(
            best("bartowski/Qwen_Qwen3-4B-GGUF").as_deref(),
            Some("Qwen")
        );
        assert_eq!(
            best("unsloth/gemma-3-27b-it-GGUF").as_deref(),
            Some("Google")
        );
        assert_eq!(
            best("lmstudio-community/Meta-Llama-3.1-8B-Instruct-GGUF").as_deref(),
            Some("Meta")
        );
        assert_eq!(best("library/llama3.2").as_deref(), Some("Meta"));
        assert_eq!(best("TheBloke/phi-2-GGUF"), None);
        // A catalogue brain uses its own entry, even with an odd repo name.
        assert_eq!(best_for(Some("vista"), "x/y").unwrap().temperature, 0.15);
        assert_eq!(best_for(Some("quill"), "x/qwen3"), None);
        // Offers carry it, for search results too.
        let h = hw(16.0);
        let o = offers(vec![by_id("nova")], &h, 4096);
        assert_eq!(o[0].model.best.as_ref().unwrap().top_k, Some(20));
    }

    /// Every brain on the shelf says how old it is, and never claims to know
    /// things from after it came out.
    #[test]
    fn every_brain_has_its_dates() {
        let month = Regex::new(r"^20\d\d-(0[1-9]|1[0-2])$").unwrap();
        for m in bundled() {
            let released = m.released.expect("a release month");
            assert!(month.is_match(&released), "{}: {released}", m.id);
            if let Some(k) = m.knows {
                assert!(month.is_match(&k) && k <= released, "{}: {k}", m.id);
            }
        }
    }
}
