//! Where brains are kept. By default that's LocalHeart's own folder. People
//! can pick another, such as a bigger disk, and take their brains along.

use crate::db::{self, LocalModel};
use crate::{hardware, own, AppState};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;

/// Our own folder inside the one people pick, so we never mix with their files.
const NAME: &str = "LocalHeart";
/// Half-moved files, cleared at the next start.
const MOVING: &str = "moving";

pub fn standard(state: &AppState) -> PathBuf {
    state.data.join("models")
}

/// The folder people picked, if they did.
pub fn chosen(state: &AppState) -> Option<PathBuf> {
    db::get::<PathBuf>(&state.db(), "models_dir")
}

pub fn current(state: &AppState) -> PathBuf {
    chosen(state).unwrap_or_else(|| standard(state))
}

/// The folder for something new. Says so when its disk isn't there, rather
/// than quietly filling another one.
pub fn ready(state: &AppState) -> Result<PathBuf, String> {
    match chosen(state) {
        Some(d) if !d.is_dir() => Err(
            "Can't find your brains folder. Connect its disk, or pick another in Settings.".into(),
        ),
        Some(d) => Ok(d),
        None => Ok(standard(state)),
    }
}

/// Makes our folder inside the one that was picked, and tries it out.
fn prepare(picked: &Path) -> Result<PathBuf, String> {
    let no = |_| "LocalHeart can't save there. Pick another folder.".to_string();
    let dir = if picked.file_name().is_some_and(|n| n == NAME) {
        picked.to_path_buf()
    } else {
        picked.join(NAME)
    };
    std::fs::create_dir_all(&dir).map_err(no)?;
    let probe = dir.join(format!("{}.{MOVING}", uuid::Uuid::new_v4()));
    std::fs::write(&probe, "x").map_err(no)?;
    std::fs::remove_file(&probe).map_err(no)?;
    Ok(dir)
}

/// From now on, new brains go to `picked` (None: back to LocalHeart's own folder).
pub fn choose(state: &AppState, picked: Option<&Path>) -> Result<(), String> {
    if state.moving.load(Ordering::Relaxed) {
        return Err("Your brains are still moving.".into());
    }
    // Picking LocalHeart's own data folder means the usual place.
    let dir = match picked.filter(|p| !p.starts_with(&state.data)) {
        Some(p) => Some(prepare(p)?),
        None => None,
    };
    let db = state.db();
    match dir {
        Some(d) => db::set(&db, "models_dir", &d),
        None => db::del(&db, "models_dir"),
    }
    .map_err(|e| e.to_string())
}

/// Brains that are kept somewhere other than `dir`.
pub fn elsewhere(models: Vec<LocalModel>, dir: &Path) -> Vec<LocalModel> {
    models
        .into_iter()
        .filter(|m| !Path::new(&m.path).starts_with(dir))
        .collect()
}

fn part(path: &Path) -> PathBuf {
    PathBuf::from(format!("{}.part", path.display()))
}

/// The files a brain has now: the finished one, or a paused download.
fn files(m: &LocalModel) -> Vec<PathBuf> {
    let p = PathBuf::from(&m.path);
    [part(&p), p].into_iter().filter(|p| p.is_file()).collect()
}

fn size(p: &Path) -> u64 {
    std::fs::metadata(p).map(|m| m.len()).unwrap_or(0)
}

/// Where a brain goes in `to`: the same place it had in its old folder.
fn new_path(m: &LocalModel, standard: &Path, to: &Path) -> PathBuf {
    let p = Path::new(&m.path);
    let ours = p
        .ancestors()
        .find(|a| a.file_name().is_some_and(|n| n == NAME));
    let rel = p
        .strip_prefix(standard)
        .ok()
        .or_else(|| p.strip_prefix(ours?).ok());
    to.join(rel.unwrap_or_else(|| Path::new(p.file_name().unwrap_or_default())))
}

/// Can files move from one folder to the other in an instant?
fn same_disk(from: &Path, to: &Path) -> bool {
    let name = format!("{}.{MOVING}", uuid::Uuid::new_v4());
    let (a, b) = (from.join(&name), to.join(&name));
    let same = std::fs::write(&a, "x").is_ok() && std::fs::rename(&a, &b).is_ok();
    let _ = std::fs::remove_file(a);
    let _ = std::fs::remove_file(b);
    same
}

/// Moves every brain to the current folder, one at a time. Each keeps working
/// from its old place until it is safely in the new one, so stopping halfway
/// loses nothing.
pub async fn bring_all(
    state: &AppState,
    progress: impl Fn(f32) + Send + Sync + Clone + 'static,
) -> Result<(), String> {
    if state.moving.swap(true, Ordering::Relaxed) {
        return Err("Your brains are still moving.".into());
    }
    let done = if state.jobs.lock().unwrap().is_empty() {
        move_all(state, progress).await
    } else {
        Err("Pause your download first, then try again.".into())
    };
    state.moving.store(false, Ordering::Relaxed);
    done
}

async fn move_all(
    state: &AppState,
    progress: impl Fn(f32) + Send + Sync + Clone + 'static,
) -> Result<(), String> {
    let to = ready(state)?;
    std::fs::create_dir_all(&to).map_err(|e| e.to_string())?;
    let all = db::models(&state.db()).map_err(|e| e.to_string())?;
    let todo = elsewhere(all, &to);

    // Only copying needs room.
    let slow: u64 = todo
        .iter()
        .flat_map(files)
        .filter(|f| !f.parent().is_some_and(|d| same_disk(d, &to)))
        .map(|f| size(&f))
        .sum();
    let free = hardware::free_space(&to);
    if slow > 0 && free > 0 && free < slow + 500_000_000 {
        return Err(format!(
            "Not enough free space there. This needs {:.1} GB.",
            slow as f64 / 1e9
        ));
    }

    let total = todo.iter().flat_map(files).map(|f| size(&f)).sum::<u64>();
    let mut before = 0;
    for m in todo {
        let mine: u64 = files(&m).iter().map(|f| size(f)).sum();
        let path = new_path(&m, &standard(state), &to);
        let say = progress.clone();
        let step = move |p: f32| say((before as f32 + p * mine as f32) / total.max(1) as f32);
        move_one(state, &m, path, step).await?;
        before += mine;
    }
    Ok(())
}

async fn move_one(
    state: &AppState,
    m: &LocalModel,
    path: PathBuf,
    progress: impl Fn(f32) + Send + Sync + Clone + 'static,
) -> Result<(), String> {
    let sorry = format!(
        "Couldn't move {}. It still works from where it was.",
        m.name
    );
    let old = PathBuf::from(&m.path);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|_| sorry.clone())?;
    }
    for from in files(m) {
        let to = if from == old {
            path.clone()
        } else {
            part(&path)
        };
        // Close the brain, so Windows lets go of its file.
        let quick = {
            let mut engine = state.engine.lock().await;
            engine.unload_if(&m.id).await;
            let quick = std::fs::rename(&from, &to).is_ok();
            if quick {
                db::set_path(&state.db(), &m.id, &path);
            }
            quick
        };
        if quick {
            progress(1.0);
            continue;
        }
        let temp = PathBuf::from(format!("{}.{MOVING}", to.display()));
        let (a, b, n, say) = (from.clone(), temp.clone(), size(&from), progress.clone());
        let copied = tokio::task::spawn_blocking(move || own::copy(&a, &b, n, say))
            .await
            .is_ok_and(|r| r.is_ok());
        if !copied || std::fs::rename(&temp, &to).is_err() {
            let _ = std::fs::remove_file(&temp);
            return Err(sorry);
        }
        let mut engine = state.engine.lock().await;
        engine.unload_if(&m.id).await;
        if db::model(&state.db(), &m.id).is_none() {
            // Removed while it was being copied.
            let _ = std::fs::remove_file(&to);
            continue;
        }
        db::set_path(&state.db(), &m.id, &path);
        let _ = std::fs::remove_file(&from);
    }
    // A download that hasn't written anything yet has no file to move.
    if files(m).is_empty() && db::model(&state.db(), &m.id).is_some() {
        db::set_path(&state.db(), &m.id, &path);
    }
    if let Some(dir) = old.parent() {
        tidy(dir);
    }
    Ok(())
}

/// Removes a brain's folder and the one above it, but only if they are empty.
fn tidy(dir: &Path) {
    for d in dir.ancestors().take(2) {
        if std::fs::remove_dir(d).is_err() {
            return;
        }
    }
}

/// Clears what was cut off when the app closed.
pub fn clean_up(dir: &Path) {
    own::clean_up(dir);
    fn sweep(dir: &Path, depth: u32) {
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let p = e.path();
            if e.file_type().is_ok_and(|t| t.is_dir()) {
                if depth > 0 {
                    sweep(&p, depth - 1);
                }
            } else if p.extension().is_some_and(|x| x == MOVING) {
                let _ = std::fs::remove_file(p);
            }
        }
    }
    sweep(dir, 3);
}

/// Deletes every brain, wherever it is. In a folder people picked, only our
/// own files go.
pub fn clear(state: &AppState) {
    let models = db::models(&state.db()).unwrap_or_default();
    for m in models {
        for f in files(&m) {
            let _ = std::fs::remove_file(f);
        }
        if let Some(dir) = Path::new(&m.path).parent() {
            tidy(dir);
        }
    }
    if let Some(d) = chosen(state) {
        clean_up(&d);
        let _ = std::fs::remove_dir(d);
    }
    let _ = std::fs::remove_dir_all(standard(state));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn brain(path: &Path) -> LocalModel {
        LocalModel {
            id: path.file_name().unwrap().to_string_lossy().into(),
            catalog_id: None,
            name: "X".into(),
            real: "X".into(),
            source: "hf".into(),
            repo: "org/x".into(),
            file: "f.gguf".into(),
            quant: "Q4".into(),
            size: 3,
            sha256: None,
            url: String::new(),
            path: path.to_string_lossy().into(),
            license: "MIT".into(),
            color: "#FFFFFF".into(),
            family: false,
            params: 1.0,
            status: "ready".into(),
            done: 3,
            last_used_at: None,
            released: None,
        }
    }

    fn put(p: &Path) {
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, "abc").unwrap();
    }

    #[test]
    fn makes_its_own_folder() {
        let d = own::tests::temp();
        let ours = prepare(&d).unwrap();
        assert_eq!(ours, d.join("LocalHeart"));
        // Picking that folder again doesn't nest another inside.
        assert_eq!(prepare(&ours).unwrap(), ours);
        assert_eq!(std::fs::read_dir(&ours).unwrap().count(), 0);
        put(&d.join("file"));
        assert!(prepare(&d.join("file")).is_err());
        let _ = std::fs::remove_dir_all(d);
    }

    #[tokio::test]
    async fn brains_move_and_others_files_stay() {
        let d = own::tests::temp();
        let state = AppState::test(&d.join("data"));
        let old = standard(&state);
        let (a, b) = (old.join("hf/org_x/a.gguf"), old.join("hf/org_y/b.gguf"));
        put(&a);
        put(&part(&b));
        let mut paused = brain(&b);
        paused.status = "paused".into();
        for m in [brain(&a), paused] {
            db::insert_model(&state.db(), &m).unwrap();
        }

        let picked = d.join("big disk");
        put(&picked.join("LocalHeart/holiday.jpg"));
        choose(&state, Some(&picked)).unwrap();
        let new = current(&state);
        assert_eq!(new, picked.join("LocalHeart"));
        // Still in the old place, and still found there.
        assert!(Path::new(&db::model(&state.db(), "a.gguf").unwrap().path).exists());

        bring_all(&state, |_| {}).await.unwrap();
        let at = |id: &str| PathBuf::from(db::model(&state.db(), id).unwrap().path);
        assert_eq!(at("a.gguf"), new.join("hf/org_x/a.gguf"));
        assert!(at("a.gguf").exists() && !a.exists());
        // The paused download carries on from where it was.
        assert_eq!(at("b.gguf"), new.join("hf/org_y/b.gguf"));
        assert!(part(&at("b.gguf")).exists());
        assert!(!old.join("hf").exists(), "empty folders are tidied");

        // And back again.
        choose(&state, None).unwrap();
        bring_all(&state, |_| {}).await.unwrap();
        assert_eq!(at("a.gguf"), a);
        assert!(a.exists());

        choose(&state, Some(&picked)).unwrap();
        clear(&state);
        assert!(!at("a.gguf").exists());
        assert!(picked.join("LocalHeart/holiday.jpg").exists());
        let _ = std::fs::remove_dir_all(d);
    }

    #[tokio::test]
    async fn a_missing_disk_is_said() {
        let d = own::tests::temp();
        let state = AppState::test(&d.join("data"));
        choose(&state, Some(&d.join("usb"))).unwrap();
        std::fs::remove_dir_all(d.join("usb")).unwrap();
        assert!(ready(&state).unwrap_err().contains("Connect its disk"));
        assert!(bring_all(&state, |_| {}).await.is_err());
        // It can be tried again.
        assert!(!state.moving.load(Ordering::Relaxed));
        let _ = std::fs::remove_dir_all(d);
    }

    /// Run with: LH_OTHER_DISK=/dev/shm cargo test real_other_disk -- --ignored
    #[tokio::test]
    #[ignore]
    async fn real_other_disk() {
        let d = own::tests::temp();
        let other = PathBuf::from(std::env::var("LH_OTHER_DISK").unwrap()).join("lh-place");
        let state = AppState::test(&d.join("data"));
        let a = standard(&state).join("hf/org_x/a.gguf");
        put(&a);
        assert!(!same_disk(a.parent().unwrap(), other.parent().unwrap()));
        db::insert_model(&state.db(), &brain(&a)).unwrap();
        choose(&state, Some(&other)).unwrap();
        bring_all(&state, |_| {}).await.unwrap();
        let now = db::model(&state.db(), "a.gguf").unwrap().path;
        assert!(now.starts_with(&*other.to_string_lossy()) && !a.exists());
        assert_eq!(std::fs::read_to_string(now).unwrap(), "abc");
        let _ = std::fs::remove_dir_all(other);
        let _ = std::fs::remove_dir_all(d);
    }
}
