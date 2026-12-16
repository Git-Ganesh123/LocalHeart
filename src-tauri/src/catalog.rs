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
}

pub fn bundled() -> Vec<Model> {
    let mut c: Catalog = serde_json::from_str(BUNDLED).expect("catalog.json is valid");
    for m in &mut c.models {
        m.curated = true;
    }
    c.models
}

/// Estimated memory a model needs, in GB: file + chat memory + overhead.
pub fn need_gb(size: u64, params: f64, ctx: u32) -> f64 {
    size as f64 / 1e9 + params * 0.016 * (ctx as f64 / 1024.0) + 0.8
}

pub fn fit(need: f64, size_gb: f64, hw: &Hardware) -> &'static str {
    let by_memory = if need <= 0.85 * hw.budget_gb {
        "great"
    } else if need <= hw.budget_gb || need <= hw.free_ram_gb.max(hw.ram_gb * 0.6) - 1.0 {
        "ok"
    } else {
        "big"
    };
    // Without a graphics chip, speed is limited by memory bandwidth
    // (about 40 GB/s on a typical PC): words per second ~ 40 / file size.
    if hw.backend == "cpu" && by_memory != "big" {
        let speed = 40.0 / size_gb.max(0.1);
        if speed < 3.0 {
            return "big";
        }
        if speed < 10.0 {
            return "ok";
        }
    }
    by_memory
}

const ORDER: &[&str] = &["Q6_K", "Q5_K_M", "Q4_K_M", "Q3_K_M"];

/// Highest quality file that runs great; else the smallest that runs at all.
pub fn pick(m: &Model, hw: &Hardware, ctx: u32) -> (FileOpt, &'static str) {
    let mut opts: Vec<&FileOpt> = ORDER
        .iter()
        .filter_map(|q| m.files.iter().find(|f| f.quant == *q))
        .collect();
    if opts.is_empty() {
        opts = m.files.iter().collect();
    }
    for f in &opts {
        if fit(need_gb(f.size, m.params, ctx), f.size as f64 / 1e9, hw) == "great" {
            return ((*f).clone(), "great");
        }
    }
    let smallest = opts.iter().min_by_key(|f| f.size).expect("model has files");
    (
        (*smallest).clone(),
        fit(
            need_gb(smallest.size, m.params, ctx),
            smallest.size as f64 / 1e9,
            hw,
        ),
    )
}

pub fn offers(models: Vec<Model>, hw: &Hardware, ctx: u32) -> Vec<Offer> {
    let mut out: Vec<Offer> = models
        .into_iter()
        .filter(|m| !m.files.is_empty())
        .map(|m| {
            let (pick, fit) = pick(&m, hw, ctx);
            Offer {
                model: m,
                pick,
                fit: fit.into(),
                recommended: false,
            }
        })
        .collect();
    // Recommend the biggest general-purpose curated brain that still runs great.
    if let Some(best) = out
        .iter_mut()
        .filter(|o| {
            o.model.curated && o.fit == "great" && o.model.good_for.iter().any(|g| g == "chat")
        })
        .max_by(|a, b| a.model.params.total_cmp(&b.model.params))
    {
        best.recommended = true;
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
        if !a.is_empty() && b.to_lowercase().starts_with(&a.to_lowercase()[..1]) {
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

fn hash_color(s: &str) -> String {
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
            let quant = quant_re()
                .captures(&f.path)?
                .get(1)?
                .as_str()
                .to_uppercase();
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
        restrictive: !OPEN_LICENSES.contains(&license.as_str()),
        license_url: format!("https://huggingface.co/{}", h.id),
        license,
        source: "hf".into(),
        color: hash_color(&h.id),
        repo: h.id,
        files: opts,
        gated,
        curated: false,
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
            cpu_name: String::new(),
            threads: 4,
            gpu_name: None,
            vram_gb: None,
            backend: "gpu".into(),
            budget_gb: budget,
            tier: "everyday".into(),
            disk_free_gb: 100.0,
            os: "linux".into(),
            arch: "x86_64".into(),
        }
    }

    #[test]
    fn catalog_parses() {
        let m = bundled();
        assert!(m.len() >= 8);
        assert!(m.iter().all(|m| !m.files.is_empty()));
    }

    #[test]
    fn picks_best_file_that_fits() {
        let sage = bundled().into_iter().find(|m| m.id == "sage").unwrap();
        let (f, fit) = pick(&sage, &hw(20.0), 8192);
        assert_eq!((f.quant.as_str(), fit), ("Q6_K", "great"));
        let (f, _) = pick(&sage, &hw(8.5), 8192);
        assert_eq!(f.quant, "Q4_K_M");
        let titan = bundled().into_iter().find(|m| m.id == "titan").unwrap();
        assert_eq!(pick(&titan, &hw(8.0), 8192).1, "big");
    }

    #[test]
    fn processor_only_prefers_small_files() {
        let mut h = hw(13.0);
        h.backend = "cpu".into();
        let atlas = bundled().into_iter().find(|m| m.id == "atlas").unwrap();
        assert_eq!(pick(&atlas, &h, 8192).1, "ok");
        let spark = bundled().into_iter().find(|m| m.id == "spark").unwrap();
        assert_eq!(pick(&spark, &h, 8192).1, "great");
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
    }
}
