//! Finds AI models already on this computer: the ones other apps keep, those
//! in Downloads, or in any folder the person picks. It only ever reads.

use crate::catalog::Model;
use crate::own;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// A model file, what to call it, and the app it belongs to.
#[derive(Debug, Clone, PartialEq)]
struct Lead {
    path: PathBuf,
    name: String,
    from: String,
}

pub struct Found {
    pub path: PathBuf,
    pub from: String,
    pub model: Model,
    pub chats: bool,
}

/// The folders of this person's account.
pub struct Homes {
    pub home: PathBuf,
    pub config: PathBuf,
    pub data: PathBuf,
    pub local: PathBuf,
    pub cache: PathBuf,
    pub downloads: Option<PathBuf>,
}

/// A search never runs longer than this, however big the disk.
const PATIENCE: Duration = Duration::from_secs(20);

/// Looks around in one folder, within limits.
struct Look {
    until: Instant,
    left: usize,
}

impl Look {
    fn new() -> Self {
        Look {
            until: Instant::now() + PATIENCE,
            left: 100_000,
        }
    }

    /// Every file under `dir`. Links to folders are not followed, so it can't go in circles.
    fn files(&mut self, dir: &Path, depth: u32, out: &mut Vec<PathBuf>) {
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            if self.left == 0 || Instant::now() > self.until {
                return;
            }
            self.left -= 1;
            match e.file_type() {
                Ok(t) if t.is_dir() => {
                    let hidden = e.file_name().to_string_lossy().starts_with('.');
                    if depth > 0 && !hidden {
                        self.files(&e.path(), depth - 1, out);
                    }
                }
                // Hugging Face keeps links to its files.
                Ok(_) => out.push(e.path()),
                Err(_) => {}
            }
        }
    }

    fn gguf(&mut self, dir: &Path, depth: u32, from: &str, out: &mut Vec<Lead>) {
        let mut files = vec![];
        self.files(dir, depth, &mut files);
        for path in files {
            let is = path
                .extension()
                .is_some_and(|x| x.eq_ignore_ascii_case("gguf"));
            if is {
                out.push(Lead {
                    name: called(&path),
                    path,
                    from: from.into(),
                });
            }
        }
    }

    /// Ollama names its files by number. A small list beside them says which is which.
    fn ollama(&mut self, models: &Path, out: &mut Vec<Lead>) {
        let mut lists = vec![];
        let root = models.join("manifests");
        self.files(&root, 6, &mut lists);
        for list in lists {
            let Some(path) = ollama_file(models, &list) else {
                continue;
            };
            let parts: Vec<_> = list
                .strip_prefix(&root)
                .unwrap_or(&list)
                .iter()
                .map(|p| p.to_string_lossy().into_owned())
                .collect();
            let [.., name, tag] = &parts[..] else {
                continue;
            };
            out.push(Lead {
                path,
                name: if tag == "latest" {
                    name.clone()
                } else {
                    format!("{name}-{tag}")
                },
                from: "Ollama".into(),
            });
        }
    }
}

/// The model file an Ollama list points to.
fn ollama_file(models: &Path, list: &Path) -> Option<PathBuf> {
    if list.metadata().ok()?.len() > 100_000 {
        return None;
    }
    let v: serde_json::Value = serde_json::from_slice(&std::fs::read(list).ok()?).ok()?;
    let digest = v
        .get("layers")?
        .as_array()?
        .iter()
        .find(|l| l["mediaType"] == "application/vnd.ollama.image.model")?
        .get("digest")?
        .as_str()?
        .strip_prefix("sha256:")?;
    // It becomes part of a path, so it must be only what it claims to be.
    if digest.len() != 64 || !digest.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    Some(models.join("blobs").join(format!("sha256-{digest}")))
}

/// The file's own name. Some apps call every file "model", so then its folder's.
fn called(path: &Path) -> String {
    let text = |s: Option<&std::ffi::OsStr>| {
        s.map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default()
    };
    let stem = text(path.file_stem());
    if stem.eq_ignore_ascii_case("model") {
        text(path.parent().and_then(|p| p.file_name()))
    } else {
        stem
    }
}

fn env(key: &str) -> Option<PathBuf> {
    std::env::var_os(key)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

/// LM Studio lets people move its folder, and notes where here.
fn lm_studio(home: &Path) -> Option<PathBuf> {
    let text = std::fs::read(home.join(".lmstudio/settings.json")).ok()?;
    let v: serde_json::Value = serde_json::from_slice(&text).ok()?;
    Some(PathBuf::from(v.get("downloadsFolder")?.as_str()?))
}

/// Everywhere other apps keep models.
fn leads(h: &Homes) -> Vec<Lead> {
    let mut look = Look::new();
    let mut out = vec![];

    let mut lm = vec![
        h.home.join(".lmstudio/models"),
        h.home.join(".cache/lm-studio/models"),
    ];
    lm.extend(lm_studio(&h.home));
    for dir in lm {
        look.gguf(&dir, 4, "LM Studio", &mut out);
    }

    let mut ollama = vec![
        h.home.join(".ollama/models"),
        PathBuf::from("/usr/share/ollama/.ollama/models"),
    ];
    ollama.extend(env("OLLAMA_MODELS"));
    for dir in ollama {
        look.ollama(&dir, &mut out);
    }

    for dir in [&h.config, &h.data] {
        look.gguf(&dir.join("Jan/data"), 6, "Jan", &mut out);
    }
    for dir in [&h.data, &h.local] {
        look.gguf(&dir.join("nomic.ai/GPT4All"), 2, "GPT4All", &mut out);
    }

    let mut hf = vec![h.home.join(".cache/huggingface/hub")];
    hf.extend(env("HF_HUB_CACHE"));
    hf.extend(env("HF_HOME").map(|p| p.join("hub")));
    for dir in hf {
        look.gguf(&dir, 5, "Hugging Face", &mut out);
    }

    let mut llama = vec![h.cache.join("llama.cpp"), h.local.join("llama.cpp")];
    llama.extend(env("LLAMA_CACHE"));
    for dir in llama {
        look.gguf(&dir, 5, "llama.cpp", &mut out);
    }

    if let Some(dir) = &h.downloads {
        look.gguf(dir, 2, "Downloads", &mut out);
    }
    out
}

/// Opens each file once and keeps the ones that can chat.
fn open(leads: Vec<Lead>) -> Vec<Found> {
    let until = Instant::now() + PATIENCE;
    let mut seen = HashSet::new();
    let mut out: Vec<Found> = vec![];
    for l in leads {
        if Instant::now() > until {
            break;
        }
        // The same file can be reached by more than one name.
        let Ok(real) = l.path.canonicalize() else {
            continue;
        };
        if !seen.insert(real) {
            continue;
        }
        let Ok((model, chats)) = own::inspect(&l.path, Some(&l.name)) else {
            continue;
        };
        if !out.iter().any(|f| f.model.id == model.id) {
            out.push(Found {
                path: l.path,
                from: l.from,
                model,
                chats,
            });
        }
    }
    out
}

/// Models from other apps and Downloads.
pub fn everywhere(h: &Homes) -> Vec<Found> {
    open(leads(h))
}

/// Models in one folder the person picked, whichever app it belongs to.
pub fn inside(dir: &Path) -> Vec<Found> {
    let mut look = Look::new();
    let mut out = vec![];
    let from = dir
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    look.gguf(dir, 6, &from, &mut out);
    for models in [dir.to_path_buf(), dir.join("models")] {
        look.ollama(&models, &mut out);
    }
    open(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put(path: PathBuf, bytes: &[u8]) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, bytes).unwrap();
    }

    fn homes(root: &Path) -> Homes {
        Homes {
            home: root.join("me"),
            config: root.join("config"),
            data: root.join("data"),
            local: root.join("local"),
            cache: root.join("cache"),
            downloads: Some(root.join("me/Downloads")),
        }
    }

    #[test]
    fn finds_what_other_apps_keep() {
        let d = own::tests::temp();
        let h = homes(&d);
        // Each a different size, so each is a different brain.
        let brain = |n: usize| {
            let mut b = own::tests::brain();
            b.resize(b.len() + n, 1);
            b
        };
        let elsewhere = d.join("big disk/lm");
        put(
            h.home.join(".lmstudio/settings.json"),
            serde_json::json!({ "downloadsFolder": elsewhere })
                .to_string()
                .as_bytes(),
        );
        put(
            elsewhere.join("google/gemma/Gemma-2B-Q4_K_M.gguf"),
            &brain(1),
        );
        put(
            h.data
                .join("Jan/data/llamacpp/models/Jan-Nano-4B/model.gguf"),
            &brain(2),
        );
        put(h.home.join("Downloads/Own-7B.gguf"), &brain(3));
        // A copy of one we have already seen, and files that aren't brains.
        put(h.home.join("Downloads/again.gguf"), &brain(1));
        put(h.home.join("Downloads/broken.gguf"), b"GGUFnope");
        put(h.home.join("Downloads/photo.jpg"), b"hi");

        let digest = "ab".repeat(32);
        let models = h.home.join(".ollama/models");
        put(models.join(format!("blobs/sha256-{digest}")), &brain(4));
        let list = |digest: &str| {
            serde_json::json!({ "layers": [
                { "mediaType": "application/vnd.ollama.image.license", "digest": "sha256:00" },
                { "mediaType": "application/vnd.ollama.image.model", "digest": format!("sha256:{digest}") },
            ]})
            .to_string()
        };
        let lists = models.join("manifests/registry.ollama.ai/library");
        put(lists.join("llama3.2/3b"), list(&digest).as_bytes());
        // Never led outside its own folder.
        put(
            lists.join("evil/latest"),
            list("../../../Downloads/Own-7B.gguf").as_bytes(),
        );

        let mut got: Vec<_> = everywhere(&h)
            .into_iter()
            .filter(|f| f.path.starts_with(&d))
            .map(|f| (f.model.name, f.from))
            .collect();
        got.sort();
        let want = [
            ("Gemma 2B", "LM Studio"),
            ("Jan Nano 4B", "Jan"),
            ("Own 7B", "Downloads"),
            ("llama3.2 3b", "Ollama"),
        ];
        assert_eq!(got, want.map(|(a, b)| (a.to_string(), b.to_string())));

        // Pointing at another app's folder by hand works too.
        assert_eq!(inside(&h.home.join(".ollama")).len(), 1);
        assert_eq!(inside(&d.join("big disk"))[0].from, "big disk");
        assert!(inside(&d.join("nothing")).is_empty());
        let _ = std::fs::remove_dir_all(d);
    }

    #[cfg(unix)]
    #[test]
    fn circles_and_links() {
        use std::os::unix::fs::symlink;
        let d = own::tests::temp();
        put(d.join("blobs/x"), &own::tests::brain());
        std::fs::create_dir_all(d.join("snap")).unwrap();
        symlink(d.join("blobs/x"), d.join("snap/One-1B.gguf")).unwrap();
        symlink(&d, d.join("snap/circle")).unwrap();
        let found = inside(&d);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].model.name, "One 1B");
        let _ = std::fs::remove_dir_all(d);
    }
}
