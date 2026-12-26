//! Downloads model files straight from their source, with pause, resume
//! (HTTP range requests, also after a restart) and a SHA-256 check.

use crate::catalog::{FileOpt, Model};
use crate::db::{self, LocalModel};
use crate::{hardware, net, AppState};
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};
use tokio::io::AsyncWriteExt;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Request {
    pub model: Model,
    pub pick: FileOpt,
    #[serde(default)]
    pub accepted: bool,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    pub id: String,
    /// downloading, verifying, ready, paused, failed
    pub status: String,
    pub done: u64,
    pub total: u64,
    /// bytes per second
    pub speed: u64,
    pub message: Option<String>,
}

fn safe(s: &str) -> String {
    s.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

/// Tells apart names that look the same once `safe` has cleaned them.
fn tag(source: &str, repo: &str, file: &str) -> String {
    let hash = Sha256::digest(format!("{source}\n{repo}\n{file}"));
    hex::encode(&hash[..6])
}

/// One id for each file at each source.
fn model_id(source: &str, repo: &str, file: &str) -> String {
    format!(
        "{}-{}",
        safe(&format!("{source}-{repo}-{file}")),
        tag(source, repo, file)
    )
}

/// Where a file is kept, inside the models folder.
fn model_file(source: &str, repo: &str, file: &str) -> PathBuf {
    let name = safe(file);
    let name = name.strip_suffix(".gguf").unwrap_or(&name);
    Path::new(&safe(source))
        .join(safe(repo))
        .join(format!("{name}-{}.gguf", tag(source, repo, file)))
}

pub fn part_path(m: &LocalModel) -> PathBuf {
    PathBuf::from(format!("{}.part", m.path))
}

#[derive(Deserialize)]
struct Manifest {
    layers: Vec<Layer>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Layer {
    media_type: String,
    digest: String,
    size: u64,
}

/// Where to fetch the file, and its real size and hash.
async fn resolve(
    client: &reqwest::Client,
    m: &Model,
    f: &FileOpt,
) -> Result<(String, u64, Option<String>), String> {
    match m.source.as_str() {
        "ollama" => {
            net::online()?;
            let url = format!(
                "https://registry.ollama.ai/v2/{}/manifests/{}",
                m.repo, f.file
            );
            let man: Manifest = client
                .get(&url)
                .header(
                    "Accept",
                    "application/vnd.docker.distribution.manifest.v2+json",
                )
                .send()
                .await
                .and_then(|r| r.error_for_status())
                .map_err(|_| "Can't reach the Ollama library right now.".to_string())?
                .json()
                .await
                .map_err(|_| "The Ollama library answered in an odd way.".to_string())?;
            let layer = man
                .layers
                .into_iter()
                .find(|l| l.media_type == "application/vnd.ollama.image.model")
                .ok_or("No model file found in the Ollama library.")?;
            let sha = layer.digest.strip_prefix("sha256:").map(str::to_string);
            Ok((
                format!(
                    "https://registry.ollama.ai/v2/{}/blobs/{}",
                    m.repo, layer.digest
                ),
                layer.size,
                sha,
            ))
        }
        _ => Ok((
            format!("https://huggingface.co/{}/resolve/main/{}", m.repo, f.file),
            f.size,
            f.sha256.clone(),
        )),
    }
}

pub async fn start(app: AppHandle, req: Request) -> Result<LocalModel, String> {
    let state = app.state::<AppState>();
    if req.model.gated {
        return Err("This model needs approval on Hugging Face first.".into());
    }
    if req.model.restrictive && !req.accepted {
        return Err("Please accept the licence first.".into());
    }
    if state.family().enabled && !req.model.family {
        return Err("This brain isn't allowed in Family mode.".into());
    }
    let (url, size, sha) = resolve(&state.http, &req.model, &req.pick).await?;

    // A file we already know keeps its id and place, so it resumes or is
    // replaced rather than showing up twice.
    let (source, repo, file) = (&req.model.source, &req.model.repo, &req.pick.file);
    let known = db::find_model(&state.db(), source, repo, file);
    if known.is_some() && state.moving.load(Ordering::Relaxed) {
        return Err("Your brains are moving. Try again when they're done.".into());
    }
    let (id, path) = match known {
        Some(m) => (m.id, PathBuf::from(m.path)),
        None => (
            model_id(source, repo, file),
            crate::place::ready(&state)?.join(model_file(source, repo, file)),
        ),
    };
    let dir = path.parent().unwrap_or(&state.data).to_path_buf();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;

    let have = std::fs::metadata(format!("{}.part", path.display()))
        .map(|m| m.len())
        .unwrap_or(0);
    let free = hardware::free_space(&dir);
    // 0 means we couldn't tell: let the download try rather than block it.
    if free > 0 && free < size.saturating_sub(have) + 500_000_000 {
        return Err(format!(
            "Not enough free space. This needs {:.1} GB.",
            size as f64 / 1e9
        ));
    }

    let m = LocalModel {
        id: id.clone(),
        catalog_id: req.model.curated.then(|| req.model.id.clone()),
        name: req.model.name.clone(),
        real: req.model.real.clone(),
        source: req.model.source.clone(),
        repo: req.model.repo.clone(),
        file: req.pick.file.clone(),
        quant: req.pick.quant.clone(),
        size,
        sha256: sha,
        url,
        path: path.to_string_lossy().into(),
        license: req.model.license.clone(),
        color: req.model.color.clone(),
        family: req.model.family,
        params: req.model.params,
        status: "downloading".into(),
        done: have,
        last_used_at: None,
        released: req.model.released.clone(),
    };
    db::insert_model(&state.db(), &m).map_err(|e| e.to_string())?;
    spawn(app.clone(), m.clone());
    // Fetch the small AI engine at the same time, so the first chat starts sooner.
    let app2 = app.clone();
    tauri::async_runtime::spawn(async move {
        let state = app2.state::<AppState>();
        let _ = crate::get_engine(&state, |_| {}).await;
    });
    Ok(m)
}

pub fn resume(app: AppHandle, id: &str) -> Result<(), String> {
    let state = app.state::<AppState>();
    net::online()?;
    let m = db::model(&state.db(), id).ok_or("Not found")?;
    if state.moving.load(Ordering::Relaxed) {
        return Err("Your brains are moving. Try again when they're done.".into());
    }
    if m.status == "ready" || state.jobs.lock().unwrap().contains_key(id) {
        return Ok(());
    }
    db::set_status(&state.db(), id, "downloading", m.done);
    spawn(app.clone(), m);
    Ok(())
}

pub fn pause(state: &AppState, id: &str) {
    if let Some(flag) = state.jobs.lock().unwrap().get(id) {
        flag.store(true, Ordering::Relaxed);
    }
}

/// Stops a download (if running) and deletes the model and its files.
pub async fn remove(state: &AppState, id: &str) {
    pause(state, id);
    for _ in 0..50 {
        if !state.jobs.lock().unwrap().contains_key(id) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    state.engine.lock().await.unload_if(id).await;
    if let Some(m) = db::model(&state.db(), id) {
        let _ = std::fs::remove_file(&m.path);
        let _ = std::fs::remove_file(part_path(&m));
    }
    db::delete_model(&state.db(), id);
}

fn spawn(app: AppHandle, m: LocalModel) {
    let flag = Arc::new(AtomicBool::new(false));
    app.state::<AppState>()
        .jobs
        .lock()
        .unwrap()
        .insert(m.id.clone(), flag.clone());
    tauri::async_runtime::spawn(async move {
        let state = app.state::<AppState>();
        let result = run(&app, &state, &m, &flag).await;
        state.jobs.lock().unwrap().remove(&m.id);
        let (status, message) = match result {
            Ok(true) => ("ready", None),
            Ok(false) => ("paused", None),
            Err(e) => ("failed", Some(e)),
        };
        let done = if status == "ready" {
            m.size
        } else {
            file_len(&part_path(&m))
        };
        // A removed model has no row left; don't bring it back.
        if db::model(&state.db(), &m.id).is_some() {
            db::set_status(
                &state.db(),
                &m.id,
                if status == "failed" { "paused" } else { status },
                done,
            );
        }
        let _ = app.emit(
            "download",
            Progress {
                id: m.id.clone(),
                status: status.into(),
                done,
                total: m.size,
                speed: 0,
                message,
            },
        );
    });
}

fn file_len(p: &Path) -> u64 {
    std::fs::metadata(p).map(|m| m.len()).unwrap_or(0)
}

/// Ok(true) finished, Ok(false) paused.
async fn run(
    app: &AppHandle,
    state: &AppState,
    m: &LocalModel,
    stop: &AtomicBool,
) -> Result<bool, String> {
    let part = part_path(m);
    let mut tries = 0;
    loop {
        match fetch(app, state, m, &part, stop).await {
            Ok(true) => break,
            Ok(false) => return Ok(false),
            Err(e) => {
                tries += 1;
                if tries >= 4 || stop.load(Ordering::Relaxed) {
                    return Err(e);
                }
                tokio::time::sleep(Duration::from_secs(2 * tries)).await;
            }
        }
    }

    // Check the file is exactly what the source published.
    if let Some(expected) = m.sha256.clone() {
        let _ = app.emit(
            "download",
            Progress {
                id: m.id.clone(),
                status: "verifying".into(),
                done: m.size,
                total: m.size,
                speed: 0,
                message: None,
            },
        );
        db::set_status(&state.db(), &m.id, "verifying", m.size);
        let p = part.clone();
        let got = tokio::task::spawn_blocking(move || sha256_file(&p))
            .await
            .map_err(|e| e.to_string())?
            .map_err(|e| e.to_string())?;
        if !got.eq_ignore_ascii_case(&expected) {
            let _ = std::fs::remove_file(&part);
            return Err("The file arrived damaged, so it was deleted. Please try again.".into());
        }
    }
    std::fs::rename(&part, &m.path).map_err(|e| e.to_string())?;
    Ok(true)
}

async fn fetch(
    app: &AppHandle,
    state: &AppState,
    m: &LocalModel,
    part: &Path,
    stop: &AtomicBool,
) -> Result<bool, String> {
    net::online()?;
    let mut done = file_len(part);
    if done >= m.size && m.size > 0 {
        return Ok(true);
    }
    let resp = state
        .http
        .get(&m.url)
        .header("Range", format!("bytes={done}-"))
        .send()
        .await
        .map_err(|_| "Lost the connection.".to_string())?;
    let status = resp.status();
    if status.as_u16() == 401 || status.as_u16() == 403 {
        return Err("This model needs approval on its website first.".into());
    }
    if !status.is_success() {
        return Err(format!("The download server said no ({status})."));
    }
    let mut file = if status.as_u16() == 206 && done > 0 {
        tokio::fs::OpenOptions::new().append(true).open(part).await
    } else {
        done = 0;
        tokio::fs::File::create(part).await
    }
    .map_err(|e| e.to_string())?;

    let _ = app.emit(
        "download",
        Progress {
            id: m.id.clone(),
            status: "downloading".into(),
            done,
            total: m.size,
            speed: 0,
            message: None,
        },
    );
    let mut stream = resp.bytes_stream();
    let (mut last, mut last_done) = (Instant::now(), done);
    let mut speed = 0u64;
    loop {
        // A connection that goes quiet for a minute is treated as lost, so it resumes instead of hanging.
        let chunk = match tokio::time::timeout(Duration::from_secs(60), stream.next()).await {
            Ok(Some(c)) => c,
            Ok(None) => break,
            Err(_) => return Err("Lost the connection.".into()),
        };
        if stop.load(Ordering::Relaxed) {
            file.flush().await.ok();
            return Ok(false);
        }
        let chunk = chunk.map_err(|_| "Lost the connection.".to_string())?;
        file.write_all(&chunk).await.map_err(|e| e.to_string())?;
        done += chunk.len() as u64;
        let dt = last.elapsed();
        if dt >= Duration::from_millis(250) {
            let now_speed = ((done - last_done) as f64 / dt.as_secs_f64()) as u64;
            speed = if speed == 0 {
                now_speed
            } else {
                (speed * 3 + now_speed) / 4
            };
            last = Instant::now();
            last_done = done;
            db::set_status(&state.db(), &m.id, "downloading", done);
            let _ = app.emit(
                "download",
                Progress {
                    id: m.id.clone(),
                    status: "downloading".into(),
                    done,
                    total: m.size,
                    speed,
                    message: None,
                },
            );
        }
    }
    file.flush().await.map_err(|e| e.to_string())?;
    if m.size > 0 && done < m.size {
        return Err("Lost the connection.".into());
    }
    Ok(true)
}

pub fn sha256_file(p: &Path) -> std::io::Result<String> {
    let mut f = std::fs::File::open(p)?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(hex::encode(h.finalize()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Different files must never share an id or a place on disk.
    #[test]
    fn lookalike_downloads_stay_apart() {
        let pairs = [
            (("bartowski/Qwen3-4B", "GGUF-Q4_K_M.gguf"), ("bartowski/Qwen3-4B-GGUF", "Q4_K_M.gguf")),
            (("org_x/model", "f.gguf"), ("org/x_model", "f.gguf")),
            (("aa/b", "b-aa.gguf"), ("aa/b-b", "aa.gguf")),
            (("a/b", "q4/m.gguf"), ("a/b", "q4_m.gguf")),
            (("a/b", "m"), ("a/b", "m.gguf")),
        ];
        for ((r1, f1), (r2, f2)) in pairs {
            assert_ne!(model_id("hf", r1, f1), model_id("hf", r2, f2));
            // Ignoring case, as Mac and Windows disks do.
            let place = |r, f| model_file("hf", r, f).to_string_lossy().to_lowercase();
            assert_ne!(place(r1, f1), place(r2, f2));
        }
        assert_ne!(model_id("hf", "a/b", "c"), model_id("ollama", "a/b", "c"));
        // The same file always gets the same answer.
        assert_eq!(model_id("hf", "a/b", "c"), model_id("hf", "a/b", "c"));
    }

    #[test]
    fn files_stay_inside_the_models_folder() {
        for file in ["m.gguf", "../../x.gguf", "/etc/x", "..", "a\\b"] {
            let p = model_file("hf", "../up", file);
            assert_eq!(p.components().count(), 3, "{}", p.display());
            assert!(p
                .components()
                .all(|c| matches!(c, std::path::Component::Normal(_))));
            assert!(p.to_string_lossy().ends_with(".gguf"));
        }
    }

    /// Brains downloaded before ids changed are still recognised.
    #[test]
    fn older_downloads_keep_their_id() {
        let dir = std::env::temp_dir().join(format!("lh-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        {
            let c = db::open(&dir.join("t.db")).unwrap();
            let m = LocalModel {
                id: "hf-org_x-f.gguf".into(),
                catalog_id: None,
                name: "X".into(),
                real: "X".into(),
                source: "hf".into(),
                repo: "org/x".into(),
                file: "f.gguf".into(),
                quant: "Q4".into(),
                size: 1,
                sha256: None,
                url: "https://huggingface.co/x".into(),
                path: "/old/place/f.gguf".into(),
                license: "MIT".into(),
                color: "#FFFFFF".into(),
                family: false,
                params: 1.0,
                status: "paused".into(),
                done: 0,
                last_used_at: None,
                released: None,
            };
            db::insert_model(&c, &m).unwrap();
            let found = db::find_model(&c, "hf", "org/x", "f.gguf").unwrap();
            assert_eq!((found.id, found.path), (m.id, m.path));
            assert!(db::find_model(&c, "hf", "org_x", "f.gguf").is_none());
            assert!(db::find_model(&c, "ollama", "org/x", "f.gguf").is_none());
        }
        let _ = std::fs::remove_dir_all(dir);
    }
}
