//! Share a brain: a short code (or a small .localheart file) that says which
//! model to download and, if you like, how you tuned it. It never holds the
//! model itself, or anything personal: your friend downloads the model from
//! the same official source you did.

use crate::catalog::{FileOpt, Model};
use crate::settings::Tune;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use regex::Regex;
use serde::{Deserialize, Serialize};

pub const LINK: &str = "https://mylocalheart.com/import.html#";
const PREFIX: &str = "lh1.";

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Share {
    /// Catalogue id when the brain comes from LocalHeart's list.
    #[serde(default)]
    pub id: String,
    pub name: String,
    pub real: String,
    pub source: String,
    pub repo: String,
    pub quant: String,
    pub file: String,
    pub size: u64,
    #[serde(default)]
    pub sha256: Option<String>,
    pub params: f64,
    pub license: String,
    pub license_url: String,
    #[serde(default)]
    pub restrictive: bool,
    pub color: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tune: Option<Tune>,
}

pub fn from_model(m: &Model, pick: &FileOpt, tune: Option<Tune>) -> Share {
    Share {
        id: if m.curated {
            m.id.clone()
        } else {
            String::new()
        },
        name: m.name.clone(),
        real: m.real.clone(),
        source: m.source.clone(),
        repo: m.repo.clone(),
        quant: pick.quant.clone(),
        file: pick.file.clone(),
        size: pick.size,
        sha256: pick.sha256.clone(),
        params: m.params,
        license: m.license.clone(),
        license_url: m.license_url.clone(),
        restrictive: m.restrictive,
        color: m.color.clone(),
        tune,
    }
}

pub fn encode(s: &Share) -> String {
    format!(
        "{PREFIX}{}",
        URL_SAFE_NO_PAD.encode(serde_json::to_vec(s).unwrap_or_default())
    )
}

/// Reads a pasted link, a bare code, or the text of a .localheart file.
pub fn decode(text: &str) -> Result<Share, String> {
    let bad = || "That doesn't look like a shared brain. Paste the whole link.".to_string();
    let t = text.trim();
    let s: Share = if t.starts_with('{') {
        serde_json::from_str(t).map_err(|_| bad())?
    } else {
        let code = t.rsplit('#').next().unwrap_or(t).trim();
        let code = code
            .find(PREFIX)
            .map(|i| &code[i + PREFIX.len()..])
            .ok_or_else(bad)?;
        let code: String = code
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
            .collect();
        let bytes = URL_SAFE_NO_PAD.decode(code).map_err(|_| bad())?;
        serde_json::from_slice(&bytes).map_err(|_| bad())?
    };
    check(&s).map_err(|e| format!("This shared brain looks wrong ({e})."))?;
    Ok(s)
}

/// Only plain models from the official sources, with sane names and sizes.
fn check(s: &Share) -> Result<(), &'static str> {
    let repo = Regex::new(r"^[A-Za-z0-9][A-Za-z0-9._-]{0,95}/[A-Za-z0-9._-]{1,96}$").unwrap();
    let file = Regex::new(r"^[A-Za-z0-9._/-]{1,200}$").unwrap();
    // An Ollama "file" is a tag, such as "latest" or "4b-it-q4_K_M".
    let tag = Regex::new(r"^[A-Za-z0-9_][A-Za-z0-9._-]{0,127}$").unwrap();
    let color = Regex::new(r"^#[0-9A-Fa-f]{6}$").unwrap();
    if !matches!(s.source.as_str(), "hf" | "ollama") {
        return Err("unknown source");
    }
    if !repo.is_match(&s.repo) || s.repo.contains("..") {
        return Err("repo");
    }
    let file_ok = if s.source == "ollama" {
        tag.is_match(&s.file)
    } else {
        file.is_match(&s.file)
            && !s.file.contains("..")
            && s.file.to_lowercase().ends_with(".gguf")
    };
    if !file_ok {
        return Err("file");
    }
    if s.size == 0 || s.size > 400_000_000_000 || !(0.01..=1000.0).contains(&s.params) {
        return Err("size");
    }
    if s.name.trim().is_empty() || s.name.chars().count() > 40 || s.real.chars().count() > 80 {
        return Err("name");
    }
    if !color.is_match(&s.color) {
        return Err("colour");
    }
    if let Some(h) = &s.sha256 {
        if h.len() != 64 || !h.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err("checksum");
        }
    }
    if !(s.license_url.is_empty() || s.license_url.starts_with("https://")) {
        return Err("licence link");
    }
    if let Some(t) = &s.tune {
        if t.creativity > 4 || t.length > 4 || t.memory > 4 || t.preset.len() > 20 {
            return Err("settings");
        }
    }
    Ok(())
}

/// The brain to offer for download. A brain from LocalHeart's own list keeps
/// the list's details (and checksums); anything else uses what was shared.
pub fn to_model(s: &Share, catalogue: &[Model]) -> Model {
    if let Some(m) = catalogue
        .iter()
        .find(|m| m.id == s.id && m.repo == s.repo && m.files.iter().any(|f| f.file == s.file))
    {
        let mut m = m.clone();
        // Offer exactly the file the friend used.
        m.files.retain(|f| f.file == s.file);
        return m;
    }
    Model {
        id: format!("shared-{}", s.repo.replace('/', "-").to_lowercase()),
        name: s.name.trim().into(),
        real: s.real.trim().into(),
        tagline: "Shared with you".into(),
        summary: String::new(),
        good_for: vec!["chat".into()],
        family: false,
        params: s.params,
        active_params: None,
        rank: 0.0,
        license: s.license.chars().take(60).collect(),
        license_url: s.license_url.clone(),
        restrictive: s.restrictive,
        source: s.source.clone(),
        repo: s.repo.clone(),
        files: vec![FileOpt {
            quant: s.quant.chars().take(20).collect(),
            file: s.file.clone(),
            size: s.size,
            sha256: s.sha256.clone(),
        }],
        color: s.color.clone(),
        gated: false,
        curated: false,
        best: None,
        released: None,
        knows: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let cat = crate::catalog::bundled();
        let m = cat.iter().find(|m| m.id == "seed").unwrap();
        let tune = Tune {
            creativity: 3,
            length: 1,
            memory: 2,
            preset: "stories".into(),
        };
        let code = encode(&from_model(m, &m.files[1], Some(tune)));
        assert!(code.len() < 900, "{}", code.len());
        for text in [
            code.clone(),
            format!("{LINK}{code}"),
            format!("Try this: {LINK}{code} \n"),
        ] {
            let s = decode(&text).unwrap();
            let back = to_model(&s, &cat);
            assert_eq!(back.id, "seed");
            assert_eq!(back.files.len(), 1);
            assert_eq!(back.files[0].file, m.files[1].file);
            assert_eq!(s.tune.unwrap().preset, "stories");
        }
    }

    #[test]
    fn rejects_tampering() {
        let cat = crate::catalog::bundled();
        let m = &cat[0];
        let mut s = from_model(m, &m.files[0], None);
        s.file = "../../etc/passwd".into();
        assert!(decode(&serde_json::to_string(&s).unwrap()).is_err());
        let mut s = from_model(m, &m.files[0], None);
        s.source = "evil".into();
        assert!(decode(&encode(&s)).is_err());
        assert!(decode("hello").is_err());
        // Not in the catalogue: offered as-is, never as curated.
        let mut s = from_model(m, &m.files[0], None);
        s.id = String::new();
        s.repo = "someone/Cool-Model-GGUF".into();
        let back = to_model(&decode(&encode(&s)).unwrap(), &cat);
        assert!(!back.curated && !back.family);
    }

    fn sample() -> Share {
        let m = &crate::catalog::bundled()[0];
        from_model(m, &m.files[0], None)
    }

    #[test]
    fn ollama_tags_are_checked() {
        let with = |tag: &str| {
            let mut s = sample();
            s.source = "ollama".into();
            s.repo = "library/llama3.2".into();
            s.file = tag.into();
            decode(&encode(&s)).is_ok()
        };
        for ok in ["latest", "3b", "4b-it-q4_K_M", "v1.5", &"a".repeat(128)] {
            assert!(with(ok), "{ok}");
        }
        for bad in [
            "",
            "..",
            "../../../v2/other/blobs/x",
            "a/b",
            "a?b",
            "a b",
            "latest\n",
            &"a".repeat(129),
        ] {
            assert!(!with(bad), "{bad:?}");
        }
    }

    /// The limits, checked right at their edges.
    #[test]
    fn sizes_and_names_stop_at_the_limit() {
        let ok = |change: &dyn Fn(&mut Share)| {
            let mut s = sample();
            change(&mut s);
            check(&s).is_ok()
        };
        assert!(ok(&|s| s.size = 1));
        assert!(!ok(&|s| s.size = 0));
        assert!(ok(&|s| s.size = 400_000_000_000));
        assert!(!ok(&|s| s.size = 400_000_000_001));
        assert!(ok(&|s| s.params = 0.01));
        assert!(!ok(&|s| s.params = 0.009));
        assert!(ok(&|s| s.params = 1000.0));
        assert!(!ok(&|s| s.params = 1000.1));
        assert!(!ok(&|s| s.name = " ".into()));
        assert!(ok(&|s| s.name = "é".repeat(40)));
        assert!(!ok(&|s| s.name = "é".repeat(41)));
        assert!(ok(&|s| s.real = "é".repeat(80)));
        assert!(!ok(&|s| s.real = "é".repeat(81)));
        let tune = |creativity, length, memory, preset: usize| {
            ok(&|s| {
                s.tune = Some(Tune {
                    creativity,
                    length,
                    memory,
                    preset: "p".repeat(preset),
                })
            })
        };
        assert!(tune(4, 4, 4, 20));
        assert!(!tune(5, 4, 4, 20));
        assert!(!tune(4, 5, 4, 20));
        assert!(!tune(4, 4, 5, 20));
        assert!(!tune(4, 4, 4, 21));
    }
}
