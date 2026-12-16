//! Runs llama.cpp's llama-server on 127.0.0.1 for the chosen model.
//! The engine itself is fetched once, on first chat, from llama.cpp's
//! official GitHub Releases, in the build that suits this computer.

use crate::db::LocalModel;
use crate::hardware::Hardware;
use crate::net;
use futures_util::StreamExt;
use serde::Deserialize;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use tokio::process::{Child, Command};

#[derive(Default)]
pub struct Engine {
    child: Option<Child>,
    pub port: u16,
    pub model_id: String,
    ctx: u32,
    pub last_used: Option<Instant>,
}

impl Engine {
    pub async fn stop(&mut self) {
        if let Some(mut c) = self.child.take() {
            let _ = c.kill().await;
        }
        self.model_id.clear();
    }

    pub async fn unload_if(&mut self, model_id: &str) {
        if self.model_id == model_id {
            self.stop().await;
        }
    }

    fn alive(&mut self) -> bool {
        matches!(self.child.as_mut().map(|c| c.try_wait()), Some(Ok(None)))
    }

    /// Makes sure `m` is loaded with `ctx` memory. Returns the port.
    pub async fn ensure(
        &mut self,
        bin: &Path,
        m: &LocalModel,
        ctx: u32,
        hw: &Hardware,
        local: &reqwest::Client,
    ) -> Result<u16, String> {
        self.last_used = Some(Instant::now());
        if self.alive() && self.model_id == m.id && self.ctx == ctx {
            return Ok(self.port);
        }
        self.stop().await;

        let port = std::net::TcpListener::bind("127.0.0.1:0")
            .and_then(|l| l.local_addr())
            .map(|a| a.port())
            .map_err(|e| e.to_string())?;
        let need = crate::catalog::need_gb(m.size, m.params, ctx);
        let gpu_layers = if hw.backend == "cpu" {
            "0".to_string()
        } else if need <= hw.budget_gb {
            "999".to_string()
        } else {
            // Part of it on the graphics chip, the rest on the processor.
            let share = (hw.budget_gb / need).clamp(0.0, 1.0);
            ((share * 48.0) as u32).to_string()
        };

        // If the graphics chip can't take it, try again on the processor alone.
        let mut tries = vec![gpu_layers];
        if tries[0] != "0" {
            tries.push("0".to_string());
        }
        let mut last = String::new();
        for layers in tries {
            match self.launch(bin, m, ctx, &layers, port, hw, local).await {
                Ok(p) => return Ok(p),
                Err(e) => last = e,
            }
        }
        Err(last)
    }

    async fn launch(
        &mut self,
        bin: &Path,
        m: &LocalModel,
        ctx: u32,
        gpu_layers: &str,
        port: u16,
        hw: &Hardware,
        local: &reqwest::Client,
    ) -> Result<u16, String> {
        self.stop().await;
        let mut cmd = Command::new(bin);
        cmd.args([
            "-m",
            &m.path,
            "--host",
            "127.0.0.1",
            "--port",
            &port.to_string(),
        ])
        .args([
            "-c",
            &ctx.to_string(),
            "-ngl",
            gpu_layers,
            "-t",
            &hw.threads.to_string(),
        ])
        .arg("--jinja")
        .current_dir(bin.parent().unwrap_or(Path::new(".")))
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .kill_on_drop(true);
        #[cfg(windows)]
        cmd.creation_flags(0x0800_0000);
        let child = cmd
            .spawn()
            .map_err(|_| "The AI engine couldn't start.".to_string())?;
        self.child = Some(child);
        self.port = port;
        self.model_id = m.id.clone();
        self.ctx = ctx;

        // Wait until the model is loaded.
        let health = format!("http://127.0.0.1:{port}/health");
        let started = Instant::now();
        loop {
            if !self.alive() {
                self.stop().await;
                return Err(format!(
                    "{} needs more memory than is free right now. Try a smaller brain, or lower Memory in Tune.",
                    m.name
                ));
            }
            if let Ok(r) = local.get(&health).send().await {
                if r.status().is_success() {
                    return Ok(port);
                }
            }
            if started.elapsed() > Duration::from_secs(300) {
                self.stop().await;
                return Err("The AI took too long to wake up.".into());
            }
            tokio::time::sleep(Duration::from_millis(300)).await;
        }
    }
}

// ---------- getting the engine ----------

fn exe() -> &'static str {
    if cfg!(windows) {
        "llama-server.exe"
    } else {
        "llama-server"
    }
}

/// The installed engine, if any.
pub fn installed(data: &Path) -> Option<PathBuf> {
    // A developer can point at their own build.
    if let Ok(p) = std::env::var("LOCALHEART_LLAMA_SERVER") {
        return Some(PathBuf::from(p));
    }
    let rel = std::fs::read_to_string(data.join("engine").join("current.txt")).ok()?;
    let p = data.join("engine").join(rel.trim());
    p.exists().then_some(p)
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    #[serde(default)]
    draft: bool,
    assets: Vec<Asset>,
}

#[derive(Deserialize, Clone)]
struct Asset {
    name: String,
    browser_download_url: String,
    #[serde(default)]
    size: u64,
}

/// A build we have tested. Used when GitHub's list can't be read
/// (rate limits, odd releases), so chat never dead-ends.
const KNOWN_GOOD: &str = "b12939";

/// Which release files fit this computer, best first.
fn wanted(hw: &Hardware) -> Vec<Vec<&'static str>> {
    match (hw.os.as_str(), hw.arch.as_str(), hw.backend.as_str()) {
        ("macos", "aarch64", _) => vec![vec!["bin-macos-arm64"]],
        ("macos", _, _) => vec![vec!["bin-macos-x64"]],
        ("windows", "aarch64", _) => vec![vec!["bin-win-cpu-arm64"]],
        ("windows", _, "cuda") => vec![
            vec!["bin-win-cuda-12", "x64"],
            vec!["bin-win-vulkan-x64"],
            vec!["bin-win-cpu-x64"],
        ],
        ("windows", _, _) => vec![vec!["bin-win-cpu-x64"]],
        ("linux", "aarch64", _) => vec![vec!["bin-ubuntu-arm64"]],
        ("linux", _, "cpu") => vec![vec!["bin-ubuntu-x64"]],
        ("linux", _, _) => vec![vec!["bin-ubuntu-vulkan-x64"], vec!["bin-ubuntu-x64"]],
        _ => vec![],
    }
}

/// Plain file names for the tested build, no list needed.
fn known_good(hw: &Hardware) -> Vec<String> {
    let t = KNOWN_GOOD;
    let n = match (hw.os.as_str(), hw.arch.as_str(), hw.backend.as_str()) {
        ("macos", "aarch64", _) => vec!["bin-macos-arm64.tar.gz"],
        ("macos", _, _) => vec!["bin-macos-x64.tar.gz"],
        ("windows", "aarch64", _) => vec!["bin-win-cpu-arm64.zip"],
        ("windows", _, "cuda") => vec!["bin-win-vulkan-x64.zip", "bin-win-cpu-x64.zip"],
        ("windows", _, _) => vec!["bin-win-cpu-x64.zip"],
        ("linux", "aarch64", _) => vec!["bin-ubuntu-arm64.tar.gz"],
        ("linux", _, "cpu") => vec!["bin-ubuntu-x64.tar.gz"],
        ("linux", _, _) => vec!["bin-ubuntu-vulkan-x64.tar.gz", "bin-ubuntu-x64.tar.gz"],
        _ => vec![],
    };
    n.iter().map(|s| format!("llama-{t}-{s}")).collect()
}

fn is_archive(n: &str) -> bool {
    n.ends_with(".zip") || n.ends_with(".tar.gz")
}

fn find<'a>(assets: &'a [Asset], parts: &[&str]) -> Option<&'a Asset> {
    assets.iter().find(|a| {
        let n = a.name.as_str();
        n.starts_with("llama-") && parts.iter().all(|p| n.contains(p)) && is_archive(n)
    })
}

/// One thing to try: a folder name plus the files that make it up.
struct Candidate {
    tag: String,
    files: Vec<Asset>,
}

/// Every build worth trying, best first. llama.cpp marks its nightly
/// builds as pre-releases, so "latest" alone is not enough: we scan the
/// recent list and take the newest release that has a file for us.
fn candidates(releases: &[Release], hw: &Hardware) -> Vec<Candidate> {
    let mut out = vec![];
    for rel in releases.iter().filter(|r| !r.draft) {
        for parts in wanted(hw) {
            let Some(asset) = find(&rel.assets, &parts) else {
                continue;
            };
            let mut files = vec![asset.clone()];
            // NVIDIA builds on Windows need the CUDA runtime next to them.
            if asset.name.contains("cuda") {
                let ver = asset
                    .name
                    .split("cuda-")
                    .nth(1)
                    .and_then(|s| s.split('-').next())
                    .unwrap_or("");
                match rel
                    .assets
                    .iter()
                    .find(|a| a.name.starts_with("cudart-") && a.name.contains(ver))
                {
                    Some(rt) => files.push(rt.clone()),
                    None => continue,
                }
            }
            out.push(Candidate {
                tag: rel.tag_name.clone(),
                files,
            });
            break;
        }
        if out.len() >= 3 {
            break;
        }
    }
    out
}

fn fallback(hw: &Hardware) -> Vec<Candidate> {
    known_good(hw)
        .into_iter()
        .map(|name| Candidate {
            tag: KNOWN_GOOD.into(),
            files: vec![Asset {
                browser_download_url: format!(
                    "https://github.com/ggml-org/llama.cpp/releases/download/{KNOWN_GOOD}/{name}"
                ),
                name,
                size: 0,
            }],
        })
        .collect()
}

/// Downloads and unpacks llama-server. `progress` gets 0.0..=1.0.
/// Tries several builds and retries each, so a single bad file or a busy
/// GitHub doesn't stop anyone from chatting.
pub async fn install(
    client: &reqwest::Client,
    data: &Path,
    hw: &Hardware,
    progress: impl Fn(f32),
) -> Result<PathBuf, String> {
    net::online()?;
    let mut list = match net::get(
        client,
        "https://api.github.com/repos/ggml-org/llama.cpp/releases?per_page=20",
    )
    .await
    {
        Ok(r) => r
            .json::<Vec<Release>>()
            .await
            .map(|rels| candidates(&rels, hw))
            .unwrap_or_default(),
        Err(_) => vec![],
    };
    for f in fallback(hw) {
        if !list.iter().any(|c| c.tag == f.tag) {
            list.push(f);
        }
    }
    if list.is_empty() {
        return Err("This computer type isn't supported yet.".into());
    }

    let mut last = String::new();
    for c in &list {
        for attempt in 0..2 {
            if attempt > 0 {
                tokio::time::sleep(Duration::from_secs(2)).await;
            }
            match fetch_build(client, data, c, &progress).await {
                Ok(bin) => return Ok(bin),
                Err(e) => last = e,
            }
        }
    }
    Err(if last.is_empty() {
        "Couldn't get the AI engine. Check the internet and try again.".into()
    } else {
        format!("Couldn't get the AI engine ({last}). Try again in a minute.")
    })
}

async fn fetch_build(
    client: &reqwest::Client,
    data: &Path,
    c: &Candidate,
    progress: &impl Fn(f32),
) -> Result<PathBuf, String> {
    let dir = data.join("engine").join(&c.tag);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let mut total: u64 = c.files.iter().map(|a| a.size).sum();
    let mut got = 0u64;
    for a in &c.files {
        let archive = dir.join(&a.name);
        let mut out = std::fs::File::create(&archive).map_err(|e| e.to_string())?;
        let resp = net::get(client, &a.browser_download_url).await?;
        if a.size == 0 {
            total += resp.content_length().unwrap_or(0);
        }
        let mut s = resp.bytes_stream();
        loop {
            let chunk = match tokio::time::timeout(Duration::from_secs(60), s.next()).await {
                Ok(Some(c)) => c.map_err(|_| "lost the connection".to_string())?,
                Ok(None) => break,
                Err(_) => return Err("the connection went quiet".into()),
            };
            out.write_all(&chunk).map_err(|e| e.to_string())?;
            got += chunk.len() as u64;
            if total > 0 {
                progress((got as f32 / total as f32).min(1.0));
            }
        }
        drop(out);
        let (arch, d) = (archive.clone(), dir.clone());
        tokio::task::spawn_blocking(move || unpack(&arch, &d))
            .await
            .map_err(|e| e.to_string())??;
        let _ = std::fs::remove_file(&archive);
    }

    let bin = locate(&dir).ok_or("the download was missing a file")?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        for e in std::fs::read_dir(bin.parent().unwrap())
            .map_err(|e| e.to_string())?
            .flatten()
        {
            if let Ok(meta) = e.metadata() {
                if meta.is_file() {
                    let mut p = meta.permissions();
                    p.set_mode(p.mode() | 0o755);
                    let _ = std::fs::set_permissions(e.path(), p);
                }
            }
        }
    }
    // Make sure it actually starts on this computer before we keep it.
    let mut cmd = Command::new(&bin);
    #[cfg(windows)]
    cmd.creation_flags(0x0800_0000);
    let ok = cmd
        .arg("--version")
        .current_dir(bin.parent().unwrap())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .kill_on_drop(true)
        .status();
    match tokio::time::timeout(Duration::from_secs(20), ok).await {
        Ok(Ok(st)) if st.success() => {}
        _ => return Err("the engine wouldn't start here".into()),
    }
    let rel_path = bin
        .strip_prefix(data.join("engine"))
        .map_err(|e| e.to_string())?;
    std::fs::write(
        data.join("engine").join("current.txt"),
        rel_path.to_string_lossy().as_bytes(),
    )
    .map_err(|e| e.to_string())?;
    Ok(bin)
}

fn unpack(archive: &Path, dir: &Path) -> Result<(), String> {
    let f = std::fs::File::open(archive).map_err(|e| e.to_string())?;
    let name = archive.to_string_lossy();
    if name.ends_with(".zip") {
        let mut z = zip::ZipArchive::new(f).map_err(|e| e.to_string())?;
        z.extract(dir).map_err(|e| e.to_string())
    } else {
        let gz = flate2::read::GzDecoder::new(f);
        tar::Archive::new(gz).unpack(dir).map_err(|e| e.to_string())
    }
}

fn locate(dir: &Path) -> Option<PathBuf> {
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).ok()?.flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else if p.file_name().map(|n| n == exe()).unwrap_or(false) {
                return Some(p);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rel(tag: &str, pre_assets: &[&str]) -> Release {
        Release {
            tag_name: tag.into(),
            draft: false,
            assets: pre_assets
                .iter()
                .map(|n| Asset {
                    name: n.to_string(),
                    browser_download_url: String::new(),
                    size: 1,
                })
                .collect(),
        }
    }

    fn mac() -> Hardware {
        let mut h = crate::hardware::Hardware::default();
        h.os = "macos".into();
        h.arch = "aarch64".into();
        h.backend = "metal".into();
        h
    }

    #[test]
    fn skips_releases_without_our_file() {
        // A tagged release with only source files, then a nightly build.
        let rels = vec![
            rel(
                "v0.7.0",
                &["source.zip", "source.tar.gz", "llama.cpp-v0.7.0.tar.gz"],
            ),
            rel(
                "b12939",
                &[
                    "llama-b12939-bin-macos-arm64.tar.gz",
                    "llama-b12939-bin-macos-x64.tar.gz",
                ],
            ),
        ];
        let c = candidates(&rels, &mac());
        assert_eq!(c[0].tag, "b12939");
        assert_eq!(c[0].files[0].name, "llama-b12939-bin-macos-arm64.tar.gz");
        assert!(!fallback(&mac()).is_empty());
    }

    /// Real download. Run with: cargo test real_install -- --ignored
    #[tokio::test]
    #[ignore]
    async fn real_install() {
        let mut hw = Hardware::default();
        hw.os = std::env::consts::OS.into();
        hw.arch = std::env::consts::ARCH.into();
        hw.backend = "cpu".into();
        let dir = std::env::temp_dir().join("lh-engine-test");
        let _ = std::fs::remove_dir_all(&dir);
        // Behind a TLS-inspecting proxy, trust its CA too.
        let mut b = reqwest::Client::builder().user_agent("LocalHeart-test");
        if let Ok(pem) = std::env::var("EXTRA_CA")
            .and_then(|p| std::fs::read(p).map_err(|_| std::env::VarError::NotPresent))
        {
            for c in reqwest::Certificate::from_pem_bundle(&pem).unwrap() {
                b = b.add_root_certificate(c);
            }
        }
        let bin = install(&b.build().unwrap(), &dir, &hw, |_| {})
            .await
            .unwrap();
        assert!(bin.exists());
        assert_eq!(installed(&dir).unwrap(), bin);
    }
}
