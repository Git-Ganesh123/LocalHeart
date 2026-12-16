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
            &gpu_layers,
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
    assets: Vec<Asset>,
}

#[derive(Deserialize, Clone)]
struct Asset {
    name: String,
    browser_download_url: String,
    size: u64,
}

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

fn find<'a>(assets: &'a [Asset], parts: &[&str]) -> Option<&'a Asset> {
    assets.iter().find(|a| {
        let n = a.name.as_str();
        n.starts_with("llama-")
            && parts.iter().all(|p| n.contains(p))
            && (n.ends_with(".zip") || n.ends_with(".tar.gz"))
    })
}

/// Downloads and unpacks llama-server. `progress` gets 0.0..=1.0.
pub async fn install(
    client: &reqwest::Client,
    data: &Path,
    hw: &Hardware,
    progress: impl Fn(f32),
) -> Result<PathBuf, String> {
    let rel: Release = net::get(
        client,
        "https://api.github.com/repos/ggml-org/llama.cpp/releases/latest",
    )
    .await?
    .json()
    .await
    .map_err(|_| "Couldn't read the engine release list.".to_string())?;

    let asset = wanted(hw)
        .iter()
        .find_map(|parts| find(&rel.assets, parts))
        .cloned()
        .ok_or("No AI engine is published for this computer yet.")?;
    let mut files = vec![asset.clone()];
    // NVIDIA builds on Windows need the CUDA runtime next to them.
    if asset.name.contains("cuda") {
        let ver = asset
            .name
            .split("cuda-")
            .nth(1)
            .and_then(|s| s.split('-').next())
            .unwrap_or("");
        if let Some(rt) = rel
            .assets
            .iter()
            .find(|a| a.name.starts_with("cudart-") && a.name.contains(ver))
        {
            files.push(rt.clone());
        }
    }

    let dir = data.join("engine").join(&rel.tag_name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let total: u64 = files.iter().map(|a| a.size).sum::<u64>().max(1);
    let mut got = 0u64;
    for a in &files {
        let archive = dir.join(&a.name);
        let mut out = std::fs::File::create(&archive).map_err(|e| e.to_string())?;
        let mut s = net::get(client, &a.browser_download_url)
            .await?
            .bytes_stream();
        while let Some(chunk) = s.next().await {
            let chunk = chunk.map_err(|_| "Lost the connection.".to_string())?;
            out.write_all(&chunk).map_err(|e| e.to_string())?;
            got += chunk.len() as u64;
            progress(got as f32 / total as f32);
        }
        drop(out);
        let (arch, d) = (archive.clone(), dir.clone());
        tokio::task::spawn_blocking(move || unpack(&arch, &d))
            .await
            .map_err(|e| e.to_string())??;
        let _ = std::fs::remove_file(&archive);
    }

    let bin = locate(&dir).ok_or("The engine download was missing a file.")?;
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
