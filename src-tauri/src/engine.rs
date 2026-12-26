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
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};
use tokio::process::{Child, Command};

/// The engine process from the moment it starts, even while it's still
/// loading, so quitting can end it at any time. 0 when there is none.
pub static LAUNCHED: AtomicU32 = AtomicU32::new(0);

#[derive(Default)]
pub struct Engine {
    child: Option<Child>,
    pub port: u16,
    pub model_id: String,
    pub ctx: u32,
    /// Processor threads it runs with (fewer in eco mode).
    pub threads: usize,
    pub last_used: Option<Instant>,
    /// Woken only for Quick Ask, so it rests sooner.
    pub brief: bool,
}

impl Engine {
    pub async fn stop(&mut self) {
        if let Some(mut c) = self.child.take() {
            let _ = c.kill().await;
            LAUNCHED.store(0, Ordering::Relaxed);
        }
        self.model_id.clear();
    }

    pub async fn unload_if(&mut self, model_id: &str) {
        if self.model_id == model_id {
            self.stop().await;
        }
    }

    /// The id of the brain in memory right now, or "" when none is.
    pub fn awake(&mut self) -> String {
        if self.alive() {
            self.model_id.clone()
        } else {
            String::new()
        }
    }

    /// The engine's process id while it runs, for the memory guard.
    pub fn pid(&mut self) -> u32 {
        if self.alive() {
            self.child.as_ref().and_then(|c| c.id()).unwrap_or(0)
        } else {
            0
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
        // Never let the chat memory push the model past what this computer can spare.
        let ctx = crate::catalog::safe_ctx(m.size, m.params, ctx, hw);
        if self.alive() && self.model_id == m.id && self.ctx == ctx && self.threads == hw.threads {
            return Ok(self.port);
        }
        self.stop().await;

        if !Path::new(&m.path).exists() {
            return Err(format!(
                "Can't find {}'s file. If it's on another disk, connect it and try again.",
                m.name
            ));
        }
        let smallest = crate::catalog::need_gb(m.size, m.params, 2048);
        if smallest > hw.budget_gb + 0.05 {
            return Err(format!(
                "{} is too big for this computer and could freeze it. Pick a brain marked Runs great.",
                m.name
            ));
        }
        if crate::hardware::pressure() >= 2
            || (!cfg!(target_os = "macos") && crate::hardware::available_gb() < smallest * 0.6)
        {
            return Err(
                "This computer is short on memory right now. Close a few apps, then try again."
                    .into(),
            );
        }

        let port = std::net::TcpListener::bind("127.0.0.1:0")
            .and_then(|l| l.local_addr())
            .map(|a| a.port())
            .map_err(|e| e.to_string())?;
        let need = crate::catalog::need_gb(m.size, m.params, ctx);
        let gpu_layers = if hw.backend == "cpu" {
            "0".to_string()
        } else if hw.backend == "metal" || need <= hw.budget_gb {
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
        // "none": keep the graphics chip out of it entirely (not even for
        // reading the question). If this engine is too old for that, plain 0.
        if hw.backend == "cpu" || tries.len() > 1 {
            let at = tries.iter().position(|t| t == "0").unwrap_or(tries.len());
            tries.insert(at, "none".to_string());
        }
        let mut last = String::new();
        for layers in tries {
            match self.launch(bin, m, ctx, &layers, port, hw, local).await {
                Ok(p) => return Ok(p),
                Err(e) => last = e,
            }
        }
        if m.source == crate::own::SOURCE {
            return Err(format!(
                "{} wouldn't start. The file may be damaged, or too new for LocalHeart's engine.",
                m.name
            ));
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
            if gpu_layers == "none" {
                "0"
            } else {
                gpu_layers
            },
            "-t",
            &hw.threads.to_string(),
            "-tb",
            &hw.threads.to_string(),
        ])
        .args(if gpu_layers == "none" {
            &["-dev", "none"][..]
        } else {
            &[][..]
        })
        .arg("--jinja")
        // The server's defaults are built for big machines. Each of these can
        // quietly take gigabytes, so keep them small. Set through the
        // environment so older engine builds simply ignore them.
        .env("LLAMA_ARG_N_PARALLEL", "1") // one chat at a time, not four
        .env("LLAMA_ARG_CACHE_RAM", "0") // no extra prompt cache (default 8 GB)
        .env("LLAMA_ARG_CTX_CHECKPOINTS", "2") // default 32, large for Gemma
        .current_dir(bin.parent().unwrap_or(Path::new(".")))
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .kill_on_drop(true);
        // No console window, and a lower priority so the rest of the computer stays smooth.
        #[cfg(windows)]
        cmd.creation_flags(0x0800_0000 | 0x0000_4000);
        let child = cmd
            .spawn()
            .map_err(|_| "The AI engine couldn't start.".to_string())?;
        LAUNCHED.store(child.id().unwrap_or(0), Ordering::Relaxed);
        #[cfg(unix)]
        if let Some(pid) = child.id() {
            let _ = std::process::Command::new("renice")
                .args(["-n", "8", "-p", &pid.to_string()])
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .status();
        }
        self.child = Some(child);
        self.port = port;
        self.model_id = m.id.clone();
        self.ctx = ctx;
        self.threads = hw.threads;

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

    /// Loads a real small model with the safe settings and checks it answers.
    /// Run with: LH_BIN=... LH_GGUF=... cargo test real_ensure -- --ignored
    #[tokio::test]
    #[ignore]
    async fn real_ensure() {
        let bin = PathBuf::from(std::env::var("LH_BIN").unwrap());
        let gguf = std::env::var("LH_GGUF").unwrap();
        let size = std::fs::metadata(&gguf).unwrap().len();
        let m = LocalModel {
            id: "t".into(),
            catalog_id: None,
            name: "Test".into(),
            real: String::new(),
            source: "hf".into(),
            repo: String::new(),
            file: String::new(),
            quant: String::new(),
            size,
            sha256: None,
            url: String::new(),
            path: gguf,
            license: String::new(),
            color: String::new(),
            family: false,
            params: 1.0,
            status: "ready".into(),
            done: size,
            last_used_at: None,
            released: None,
        };
        let mut hw = Hardware::default();
        hw.backend = "cpu".into();
        hw.threads = 3;
        hw.budget_gb = 2.0;
        let local = reqwest::Client::builder().no_proxy().build().unwrap();
        let mut e = Engine::default();
        let port = e.ensure(&bin, &m, 32768, &hw, &local).await.unwrap();
        // 32k asked, but only what fits in 2 GB is used.
        assert!(e.ctx < 32768, "ctx {}", e.ctx);
        let pid = e.pid();
        let nice = std::fs::read_to_string(format!("/proc/{pid}/stat")).unwrap();
        let nice: i32 = nice.split_whitespace().nth(18).unwrap().parse().unwrap();
        assert!(nice > 0, "nice {nice}");
        let r: serde_json::Value = local
            .post(format!("http://127.0.0.1:{port}/v1/chat/completions"))
            .json(&serde_json::json!({"messages":[{"role":"user","content":"Say hi"}],"max_tokens":8}))
            .send().await.unwrap().json().await.unwrap();
        assert!(r.pointer("/choices/0/message/content").is_some());
        // Too big for the budget: refused before loading.
        hw.budget_gb = 0.5;
        e.stop().await;
        assert!(e
            .ensure(&bin, &m, 4096, &hw, &local)
            .await
            .unwrap_err()
            .contains("too big"));
        e.stop().await;
    }
}

/// Stops an engine an earlier run left behind (after a crash or force-quit),
/// but only if that process really is our engine.
/// Returns true if the last run ended while the engine was loaded.
pub fn kill_leftover(pid_file: &Path) -> bool {
    let Some(pid) = std::fs::read_to_string(pid_file)
        .ok()
        .and_then(|s| s.trim().parse::<u32>().ok())
        .filter(|p| *p != 0)
    else {
        return false;
    };
    let mut sys = sysinfo::System::new();
    let p = sysinfo::Pid::from_u32(pid);
    sys.refresh_processes(sysinfo::ProcessesToUpdate::Some(&[p]), true);
    if sys
        .process(p)
        .map(|x| x.name().to_string_lossy().contains("llama-server"))
        .unwrap_or(false)
    {
        kill_pid(pid);
    }
    let _ = std::fs::remove_file(pid_file);
    true
}

/// Stops every engine started from our own engine folder. At start-up none of
/// them can be in use, so any that run were left behind.
pub fn kill_strays(engine_dir: &Path) {
    let dir = engine_dir
        .canonicalize()
        .unwrap_or_else(|_| engine_dir.to_path_buf());
    let mut sys = sysinfo::System::new();
    sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
    for (pid, p) in sys.processes() {
        let ours = p.name().to_string_lossy().contains("llama-server")
            && p.exe()
                .map(|e| e.starts_with(&dir) || e.starts_with(engine_dir))
                .unwrap_or(false);
        if ours {
            kill_pid(pid.as_u32());
        }
    }
}

/// Ends the engine at once, from outside its lock (used by the memory guard).
pub fn kill_pid(pid: u32) {
    if pid == 0 {
        return;
    }
    #[cfg(unix)]
    let mut c = std::process::Command::new("kill");
    #[cfg(unix)]
    c.args(["-9", &pid.to_string()]);
    #[cfg(windows)]
    let mut c = {
        use std::os::windows::process::CommandExt;
        let mut c = std::process::Command::new("taskkill");
        c.args(["/F", "/PID", &pid.to_string()])
            .creation_flags(0x0800_0000);
        c
    };
    let _ = c
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status();
}
