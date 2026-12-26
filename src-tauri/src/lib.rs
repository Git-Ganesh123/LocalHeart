//! LocalHeart core. The interface calls these commands; only this side
//! touches the disk, the internet (through `net`) and the AI engine.

mod catalog;
mod chat;
mod db;
mod download;
mod engine;
mod export;
mod find;
mod hardware;
mod menu;
mod net;
mod own;
mod place;
mod quick;
mod settings;
mod share;
mod teach;
mod vitals;
mod voice;
mod web;

use catalog::{Model, Offer};
use db::{Conversation, LocalModel, Message};
use hardware::Hardware;
use serde::Serialize;
use settings::{Family, Tune};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;
use tauri::ipc::Channel;
use tauri::{AppHandle, Emitter, Manager, State};

pub struct AppState {
    pub data: PathBuf,
    db: Mutex<rusqlite::Connection>,
    pub http: reqwest::Client,
    pub local: reqwest::Client,
    hw: Mutex<Option<Hardware>>,
    pub jobs: Mutex<HashMap<String, Arc<AtomicBool>>>,
    pub engine: tokio::sync::Mutex<engine::Engine>,
    pub stop: AtomicBool,
    install_lock: tokio::sync::Mutex<()>,
    /// Engine download progress in thousandths, shared by everyone waiting.
    pub engine_pct: std::sync::atomic::AtomicU32,
    /// The running engine's process id (0 when none), watched by the memory guard.
    pub engine_pid: std::sync::atomic::AtomicU32,
    /// Set when the memory guard had to stop the engine.
    pub guard_tripped: AtomicBool,
    /// Last power reading (on battery, battery %, hot) and when it was taken.
    power: Mutex<Option<((bool, Option<u8>, bool), std::time::Instant)>>,
    /// Set at start when the last run ended suddenly while the AI was loaded.
    crashed: AtomicBool,
    pub quick: quick::Quick,
    voice: voice::Voice,
    /// Brains are being moved to another folder.
    pub moving: AtomicBool,
}

impl AppState {
    fn new(data: PathBuf, conn: rusqlite::Connection, crashed: bool) -> Self {
        AppState {
            data,
            db: Mutex::new(conn),
            http: net::client(),
            local: net::local_client(),
            hw: Mutex::new(None),
            jobs: Mutex::new(HashMap::new()),
            engine: tokio::sync::Mutex::new(engine::Engine::default()),
            stop: AtomicBool::new(false),
            install_lock: tokio::sync::Mutex::new(()),
            engine_pct: std::sync::atomic::AtomicU32::new(0),
            engine_pid: std::sync::atomic::AtomicU32::new(0),
            guard_tripped: AtomicBool::new(false),
            power: Mutex::new(None),
            crashed: AtomicBool::new(crashed),
            quick: Default::default(),
            voice: voice::Voice::default(),
            moving: AtomicBool::new(false),
        }
    }
    #[cfg(test)]
    pub fn test(data: &std::path::Path) -> Self {
        std::fs::create_dir_all(data).unwrap();
        let conn = db::open(&data.join("t.db")).unwrap();
        Self::new(data.into(), conn, false)
    }
    pub fn db(&self) -> MutexGuard<'_, rusqlite::Connection> {
        self.db.lock().unwrap_or_else(|e| e.into_inner())
    }
    pub fn hardware(&self) -> Hardware {
        let setting: Option<bool> = db::get(&self.db(), "safe");
        let hw = {
            let mut hw = self.hw.lock().unwrap();
            hw.get_or_insert_with(|| hardware::probe(&self.data))
                .clone()
        };
        self.with_safe(hw, setting)
    }
    fn with_safe(&self, hw: Hardware, setting: Option<bool>) -> Hardware {
        if setting.unwrap_or_else(|| hardware::safe_by_default(&hw)) {
            hardware::into_safe(hw)
        } else {
            hw
        }
    }
    /// "auto", "on" or "off" for the Tune switch.
    pub fn safe_setting(&self) -> String {
        match db::get::<bool>(&self.db(), "safe") {
            Some(true) => "on".into(),
            Some(false) => "off".into(),
            None => "auto".into(),
        }
    }
    /// Battery and heat, re-read at most every 20 seconds.
    pub fn power(&self) -> (bool, Option<u8>, bool) {
        let mut p = self.power.lock().unwrap();
        match *p {
            Some((v, at)) if at.elapsed() < Duration::from_secs(20) => v,
            _ => {
                let v = vitals::power();
                *p = Some((v, std::time::Instant::now()));
                v
            }
        }
    }
    /// "auto" (on battery or hot), "on" or "off".
    pub fn eco_setting(&self) -> String {
        db::get(&self.db(), "eco").unwrap_or_else(|| "auto".into())
    }
    pub fn eco(&self) -> bool {
        match self.eco_setting().as_str() {
            "on" => true,
            "off" => false,
            _ => {
                let (battery, _, hot) = self.power();
                battery || hot
            }
        }
    }
    /// The hardware as the engine should use it right now: half the
    /// processor in eco mode, so the fan stays quiet and the battery lasts.
    pub fn run_hw(&self) -> Hardware {
        let mut hw = self.hardware();
        if self.eco() {
            hw.threads = (hw.threads / 2).max(1);
        }
        hw
    }
    /// Remembers the engine's process id, also on disk, so an engine left
    /// behind by a crash or force-quit is cleaned up at the next start.
    pub fn set_engine_pid(&self, pid: u32) {
        self.engine_pid.store(pid, Ordering::Relaxed);
        let _ = std::fs::write(self.data.join("engine.pid"), pid.to_string());
    }
    pub fn tune(&self) -> Tune {
        db::get(&self.db(), "tune").unwrap_or_default()
    }
    pub fn family(&self) -> Family {
        db::get(&self.db(), "family").unwrap_or_default()
    }
}

type Res<T> = Result<T, String>;

/// The engine, fetched once. Safe to call from several places at the same time.
pub async fn get_engine(state: &AppState, progress: impl Fn(f32)) -> Res<PathBuf> {
    if let Some(b) = engine::installed(&state.data) {
        return Ok(b);
    }
    let _one_at_a_time = state.install_lock.lock().await;
    if let Some(b) = engine::installed(&state.data) {
        return Ok(b);
    }
    state.engine_pct.store(0, Ordering::Relaxed);
    engine::install(&state.http, &state.data, &state.hardware(), |p| {
        state
            .engine_pct
            .store((p * 1000.0) as u32, Ordering::Relaxed);
        progress(p)
    })
    .await
}

fn err<E: ToString>(e: E) -> String {
    e.to_string()
}

// ---------- computer and models ----------

#[tauri::command]
async fn get_hardware(state: State<'_, AppState>) -> Res<Hardware> {
    // Fresh look each time the scan screen asks.
    let data = state.data.clone();
    let hw = tokio::task::spawn_blocking(move || hardware::probe(&data))
        .await
        .map_err(err)?;
    *state.hw.lock().unwrap() = Some(hw.clone());
    let setting: Option<bool> = db::get(&state.db(), "safe");
    Ok(state.with_safe(hw, setting))
}

#[tauri::command]
fn get_catalog(state: State<'_, AppState>) -> Vec<Offer> {
    let hw = state.hardware();
    let mut models = catalog::bundled();
    if state.family().enabled {
        models.retain(|m| m.family);
    }
    catalog::offers(models, &hw, state.tune().params().ctx)
}

#[tauri::command]
async fn search_models(state: State<'_, AppState>, query: String) -> Res<Vec<Offer>> {
    if state.family().enabled {
        return Err("Search is off in Family mode.".into());
    }
    let found: Vec<Model> = catalog::search(&state.http, &query).await?;
    Ok(catalog::offers(
        found,
        &state.hardware(),
        state.tune().params().ctx,
    ))
}

// ---------- share a brain ----------

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Shared {
    code: String,
    link: String,
}

#[tauri::command]
fn share_brain(
    state: State<'_, AppState>,
    model: Model,
    pick: catalog::FileOpt,
    with_tune: bool,
) -> Shared {
    let tune = with_tune.then(|| state.tune());
    let code = share::encode(&share::from_model(&model, &pick, tune));
    Shared {
        link: format!("{}{code}", share::LINK),
        code,
    }
}

#[tauri::command]
fn save_share(path: String, code: String) -> Res<()> {
    let s = share::decode(&code)?;
    let mut path = PathBuf::from(path);
    if path.extension().and_then(|e| e.to_str()) != Some("localheart") {
        path.set_extension("localheart");
    }
    let text = serde_json::to_string_pretty(&s).map_err(err)?;
    std::fs::write(&path, text).map_err(|_| "Couldn't save the file there.".to_string())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Preview {
    offer: Offer,
    tune: Option<Tune>,
}

#[tauri::command]
fn open_share(state: State<'_, AppState>, text: String) -> Res<Preview> {
    let s = share::decode(&text)?;
    let model = share::to_model(&s, &catalog::bundled());
    if state.family().enabled && !model.family {
        return Err("Family mode only allows brains from the family list.".into());
    }
    let mut offer = catalog::offers(vec![model], &state.hardware(), state.tune().params().ctx)
        .pop()
        .ok_or("That shared brain is empty.")?;
    offer.recommended = false;
    Ok(Preview {
        offer,
        tune: s.tune,
    })
}

/// A .localheart file someone sent you.
#[tauri::command]
fn open_share_file(state: State<'_, AppState>, path: String) -> Res<Preview> {
    if std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0) > 64_000 {
        return Err("That file is too big to be a shared brain.".into());
    }
    let text =
        std::fs::read_to_string(&path).map_err(|_| "Couldn't open that file.".to_string())?;
    open_share(state, text)
}

// ---------- your own model file ----------

fn own_allowed(state: &AppState) -> Res<()> {
    if state.family().enabled {
        return Err("Adding your own brain is off in Family mode.".into());
    }
    Ok(())
}

#[derive(Serialize)]
struct OwnFile {
    #[serde(flatten)]
    offer: Offer,
    /// Made for chatting, as far as the file says.
    chats: bool,
}

/// Looks at a .gguf file: what it is, and whether it runs well here.
#[tauri::command]
async fn check_file(state: State<'_, AppState>, path: String) -> Res<OwnFile> {
    own_allowed(&state)?;
    let (model, chats) = tokio::task::spawn_blocking(move || own::inspect(&PathBuf::from(path), None))
        .await
        .map_err(err)??;
    catalog::offers(vec![model], &state.hardware(), state.tune().params().ctx)
        .pop()
        .map(|offer| OwnFile { offer, chats })
        .ok_or_else(|| "That file is empty.".into())
}

/// A model already on this computer that isn't in LocalHeart yet.
#[derive(Serialize)]
struct FoundFile {
    #[serde(flatten)]
    file: OwnFile,
    path: PathBuf,
    /// The app or folder it was found in.
    from: String,
}

/// Looks for models from other apps, or in one folder. The ones that run best come first.
#[tauri::command]
async fn find_files(app: AppHandle, folder: Option<String>) -> Res<Vec<FoundFile>> {
    let state = app.state::<AppState>();
    own_allowed(&state)?;
    let p = app.path();
    let homes = find::Homes {
        home: p.home_dir().map_err(err)?,
        config: p.config_dir().map_err(err)?,
        data: p.data_dir().map_err(err)?,
        local: p.local_data_dir().map_err(err)?,
        cache: p.cache_dir().map_err(err)?,
        downloads: p.download_dir().ok(),
    };
    let found = tokio::task::spawn_blocking(move || match folder {
        Some(f) => find::inside(&PathBuf::from(f)),
        None => find::everywhere(&homes),
    })
    .await
    .map_err(err)?;
    let mine = db::models(&state.db()).map_err(err)?;
    let (hw, ctx) = (state.hardware(), state.tune().params().ctx);
    let mut out: Vec<FoundFile> = found
        .into_iter()
        // The same file has the same size, to the byte, wherever it came from.
        .filter(|f| {
            !mine
                .iter()
                .any(|m| m.status == "ready" && m.size == f.model.files[0].size)
        })
        .filter_map(|f| {
            let offer = catalog::offers(vec![f.model], &hw, ctx).pop()?;
            Some(FoundFile {
                file: OwnFile {
                    offer,
                    chats: f.chats,
                },
                path: f.path,
                from: f.from,
            })
        })
        .collect();
    let rank = |f: &FoundFile| match f.file.offer.fit.as_str() {
        "great" => 0,
        "ok" => 1,
        _ => 2,
    };
    out.sort_by_key(|f| (rank(f), std::cmp::Reverse(f.file.offer.pick.size)));
    Ok(out)
}

/// Adds a .gguf file as a brain. Needs no internet.
#[tauri::command]
async fn add_file(
    app: AppHandle,
    path: String,
    name: Option<String>,
    on_progress: Channel<f32>,
) -> Res<LocalModel> {
    own_allowed(&app.state::<AppState>())?;
    let app2 = app.clone();
    let m = tokio::task::spawn_blocking(move || {
        let last = std::sync::atomic::AtomicU32::new(u32::MAX);
        own::add(&app2.state::<AppState>(), &PathBuf::from(path), name.as_deref(), |p| {
            // Once per percent is plenty.
            let pct = (p * 100.0) as u32;
            if last.swap(pct, Ordering::Relaxed) != pct {
                let _ = on_progress.send(p);
            }
        })
    })
    .await
    .map_err(err)??;
    // Fetch the small AI engine now, so the first chat starts sooner.
    tauri::async_runtime::spawn(async move {
        let _ = get_engine(&app.state::<AppState>(), |_| {}).await;
    });
    Ok(m)
}

#[tauri::command]
fn list_models(state: State<'_, AppState>) -> Res<Vec<LocalModel>> {
    db::models(&state.db()).map_err(err)
}

#[tauri::command]
async fn start_download(app: AppHandle, req: download::Request) -> Res<LocalModel> {
    download::start(app, req).await
}

#[tauri::command]
fn pause_download(state: State<'_, AppState>, id: String) {
    download::pause(&state, &id);
}

#[tauri::command]
fn resume_download(app: AppHandle, id: String) -> Res<()> {
    download::resume(app, &id)
}

#[tauri::command]
async fn remove_model(state: State<'_, AppState>, id: String) -> Res<()> {
    not_moving(&state)?;
    download::remove(&state, &id).await;
    Ok(())
}

// ---------- chat ----------

/// Loads a brain ahead of time so the first answer starts right away.
#[tauri::command]
async fn warm_up(state: State<'_, AppState>, id: String) -> Res<()> {
    let m = db::model(&state.db(), &id).ok_or("Not found")?;
    if m.status != "ready" || (state.family().enabled && !m.family) {
        return Ok(());
    }
    let bin = get_engine(&state, |_| {}).await?;
    let ctx = state.tune().params().ctx;
    let hw = state.run_hw();
    let mut eng = state.engine.lock().await;
    eng.ensure(&bin, &m, ctx, &hw, &state.local).await?;
    eng.brief = false;
    state.set_engine_pid(eng.pid());
    Ok(())
}

#[tauri::command]
async fn send_message(
    app: AppHandle,
    req: chat::SendRequest,
    on_event: Channel<chat::ChatEvent>,
) -> Res<String> {
    chat::send(app, req, on_event).await
}

#[tauri::command]
fn stop_reply(state: State<'_, AppState>) {
    state.stop.store(true, Ordering::Relaxed);
}

#[tauri::command]
fn list_conversations(state: State<'_, AppState>) -> Res<Vec<Conversation>> {
    db::conversations(&state.db()).map_err(err)
}

#[tauri::command]
fn get_messages(state: State<'_, AppState>, id: String) -> Res<Vec<Message>> {
    db::messages(&state.db(), &id).map_err(err)
}

#[tauri::command]
fn delete_conversation(state: State<'_, AppState>, id: String) -> Res<()> {
    db::delete_conversation(&state.db(), &id).map_err(err)
}

// ---------- settings ----------

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Settings {
    tune: Tune,
    params: settings::Params,
    family: bool,
    family_age: String,
    has_pin: bool,
    offline: bool,
    onboarded: bool,
    engine_ready: bool,
    version: String,
    eco: String,
    safe: String,
    /// The last run ended suddenly with the AI running; safe mode was turned on.
    crashed: bool,
    web: web::Status,
}

#[tauri::command]
fn get_settings(state: State<'_, AppState>) -> Settings {
    let tune = state.tune();
    let fam = state.family();
    let eco = state.eco_setting();
    let safe = state.safe_setting();
    let crashed = state.crashed.swap(false, Ordering::Relaxed);
    let db = state.db();
    Settings {
        params: tune.params(),
        tune,
        family: fam.enabled,
        family_age: if fam.age.is_empty() {
            "10to12".into()
        } else {
            fam.age
        },
        has_pin: fam.pin_hash.is_some(),
        offline: net::OFFLINE.load(Ordering::Relaxed),
        onboarded: db::get(&db, "onboarded").unwrap_or(false),
        engine_ready: engine::installed(&state.data).is_some(),
        version: env!("CARGO_PKG_VERSION").into(),
        eco,
        safe,
        crashed,
        web: web::status(&db),
    }
}

#[tauri::command]
async fn set_safe(state: State<'_, AppState>, mode: String) -> Res<()> {
    match mode.as_str() {
        "auto" => db::del(&state.db(), "safe").map_err(err)?,
        "on" => db::set(&state.db(), "safe", &true).map_err(err)?,
        "off" => db::set(&state.db(), "safe", &false).map_err(err)?,
        _ => return Err("Unknown mode.".into()),
    }
    // Reload the AI the new way next time it's needed.
    state.engine.lock().await.stop().await;
    state.set_engine_pid(0);
    Ok(())
}

#[tauri::command]
fn set_eco(state: State<'_, AppState>, mode: String) -> Res<()> {
    if !["auto", "on", "off"].contains(&mode.as_str()) {
        return Err("Unknown eco mode.".into());
    }
    db::set(&state.db(), "eco", &mode).map_err(err)
}

/// How hard the AI is working the computer, for the heart in the chat header.
#[tauri::command]
async fn get_vitals(state: State<'_, AppState>) -> Res<vitals::Vitals> {
    let pid = state.engine_pid.load(Ordering::Relaxed);
    let (on_battery, battery, hot) = state.power();
    let eco = state.eco();
    let mut v =
        tauri::async_runtime::spawn_blocking(move || vitals::read(pid, hardware::pressure()))
            .await
            .map_err(err)?;
    v.on_battery = on_battery;
    v.battery = battery;
    v.hot = hot;
    v.eco = eco;
    Ok(v)
}

/// The real engine numbers for one brain and these settings (the ones on
/// screen, which may not be saved yet), with its makers' settings if known.
#[tauri::command]
fn brain_params(
    state: State<'_, AppState>,
    model_id: Option<String>,
    tune: Tune,
) -> settings::Params {
    let model = model_id.and_then(|id| db::model(&state.db(), &id));
    let best = model.and_then(|m| catalog::best_for(m.catalog_id.as_deref(), &m.repo));
    tune.params_for(best.as_ref())
}

#[tauri::command]
fn set_tune(state: State<'_, AppState>, tune: Tune) -> Res<()> {
    let fam = state.family();
    if fam.enabled && !settings::FAMILY_PRESETS.contains(&tune.preset.as_str()) {
        return Err("That personality is off in Family mode.".into());
    }
    db::set(&state.db(), "tune", &tune).map_err(err)
}

#[tauri::command]
fn set_offline(state: State<'_, AppState>, on: bool) -> Res<()> {
    net::OFFLINE.store(on, Ordering::Relaxed);
    db::set(&state.db(), "offline", &on).map_err(err)
}

#[tauri::command]
fn set_onboarded(state: State<'_, AppState>) -> Res<()> {
    db::set(&state.db(), "onboarded", &true).map_err(err)
}

#[tauri::command]
fn family_on(state: State<'_, AppState>, pin: String, age: String) -> Res<()> {
    let mut f = state.family();
    if f.pin_hash.is_some() && !f.check(&pin) {
        return Err("That PIN isn't right.".into());
    }
    if f.pin_hash.is_none() {
        if !settings::valid_pin(&pin) {
            return Err("Use 4 to 6 numbers.".into());
        }
        let salt = uuid::Uuid::new_v4().to_string();
        f.pin_hash = Some(settings::hash_pin(&pin, &salt));
        f.salt = Some(salt);
    }
    f.enabled = true;
    f.age = match age.as_str() {
        "under10" | "13to15" => age,
        _ => "10to12".into(),
    };
    let db = state.db();
    let mut tune: Tune = db::get(&db, "tune").unwrap_or_default();
    if !settings::FAMILY_PRESETS.contains(&tune.preset.as_str()) {
        tune.preset = "friend".into();
        db::set(&db, "tune", &tune).map_err(err)?;
    }
    db::set(&db, "family", &f).map_err(err)
}

#[tauri::command]
fn family_off(state: State<'_, AppState>, pin: String) -> Res<()> {
    let mut f = state.family();
    if !f.check(&pin) {
        return Err("That PIN isn't right.".into());
    }
    f.enabled = false;
    db::set(&state.db(), "family", &f).map_err(err)
}

// ---------- teach it about me ----------

#[tauri::command]
fn get_about(state: State<'_, AppState>) -> teach::About {
    teach::about(&state.db())
}

#[tauri::command]
fn set_about(state: State<'_, AppState>, about: teach::About) -> Res<teach::About> {
    teach::set_about(&state.db(), about)
}

#[tauri::command]
fn list_docs(state: State<'_, AppState>) -> Vec<teach::Doc> {
    teach::docs(&state.db())
}

#[derive(Serialize)]
struct Added {
    added: Vec<teach::Doc>,
    problems: Vec<String>,
}

#[tauri::command]
async fn add_docs(state: State<'_, AppState>, paths: Vec<String>) -> Res<Added> {
    let mut out = Added {
        added: vec![],
        problems: vec![],
    };
    for p in paths.into_iter().take(50) {
        let path = PathBuf::from(&p);
        let read = path.clone();
        let text = tokio::task::spawn_blocking(move || teach::read_text(&read))
            .await
            .unwrap_or_else(|_| Err("Couldn't read that file.".into()));
        match text {
            Ok(t) => match teach::add(&mut state.db(), &path, &t) {
                Ok(d) => out.added.push(d),
                Err(e) => out.problems.push(e),
            },
            Err(e) => out.problems.push(e),
        }
    }
    Ok(out)
}

#[tauri::command]
fn remove_doc(state: State<'_, AppState>, id: i64) -> Res<()> {
    teach::remove(&state.db(), id).map_err(err)
}

#[tauri::command]
async fn clear_all_data(
    app: AppHandle,
    state: State<'_, AppState>,
    pin: Option<String>,
) -> Res<()> {
    let f = state.family();
    if f.enabled && !f.check(pin.as_deref().unwrap_or("")) {
        return Err("That PIN isn't right.".into());
    }
    not_moving(&state)?;
    state.engine.lock().await.stop().await;
    for (_, flag) in state.jobs.lock().unwrap().iter() {
        flag.store(true, Ordering::Relaxed);
    }
    tokio::time::sleep(Duration::from_millis(500)).await;
    place::clear(&state);
    let _ = state.voice.remove(&state.data).await;
    {
        let db = state.db();
        db::clear_chats(&db).map_err(err)?;
        db.execute_batch(
            "DELETE FROM models; DELETE FROM settings; DELETE FROM pieces; DELETE FROM docs;",
        )
        .map_err(err)?;
    }
    net::OFFLINE.store(false, Ordering::Relaxed);
    quick::apply(&app);
    Ok(())
}

/// A newer LocalHeart on GitHub, if there is one. Quietly nothing when offline.
#[tauri::command]
async fn check_update(state: State<'_, AppState>) -> Res<Option<String>> {
    #[derive(serde::Deserialize)]
    struct Rel {
        tag_name: String,
    }
    let Ok(r) = net::get(
        &state.http,
        "https://api.github.com/repos/Git-Ganesh123/localheart/releases/latest",
    )
    .await
    else {
        return Ok(None);
    };
    let Ok(rel) = r.json::<Rel>().await else {
        return Ok(None);
    };
    let latest = rel.tag_name.trim_start_matches('v').to_string();
    Ok(newer(&latest, env!("CARGO_PKG_VERSION")).then_some(latest))
}

fn newer(a: &str, b: &str) -> bool {
    let p = |v: &str| -> Vec<u32> { v.split('.').map(|x| x.parse().unwrap_or(0)).collect() };
    p(a) > p(b)
}

// ---------- voice ----------

/// Processor threads for voice: enough to keep up, never the whole computer.
fn voice_threads(state: &AppState) -> usize {
    state.run_hw().threads.clamp(1, 4)
}

#[tauri::command]
fn voice_status(state: State<'_, AppState>) -> voice::Status {
    voice::status(&state.data)
}

/// Fetches one part of voice, once: see `voice::Kind`.
#[tauri::command]
async fn voice_get(state: State<'_, AppState>, part: String, on_progress: Channel<f32>) -> Res<()> {
    let kind = voice::Kind::parse(&part)?;
    let last = std::sync::atomic::AtomicU32::new(u32::MAX);
    state
        .voice
        .get(&state.http, &state.data, kind, |p| {
            // Once per percent is plenty.
            let pct = (p * 100.0) as u32;
            if last.swap(pct, Ordering::Relaxed) != pct {
                let _ = on_progress.send(p);
            }
        })
        .await
}

#[tauri::command]
async fn voice_remove(state: State<'_, AppState>) -> Res<()> {
    state.voice.remove(&state.data).await
}

#[tauri::command]
async fn listen_start(state: State<'_, AppState>, on_event: Channel<voice::Heard>) -> Res<()> {
    state.voice.listen(on_event).await
}

/// Closes the microphone and gives back what was said.
#[tauri::command]
async fn listen_stop(state: State<'_, AppState>) -> Res<String> {
    let threads = voice_threads(&state);
    state.voice.finish(&state.data, threads).await
}

#[tauri::command]
fn listen_cancel(state: State<'_, AppState>) {
    state.voice.cancel();
}

/// Reads one sentence aloud, after any that are still playing.
#[tauri::command]
async fn speak(state: State<'_, AppState>, text: String, near: String, voice: String) -> Res<()> {
    let who = voice::Who::parse(&voice)?;
    let threads = voice_threads(&state);
    state.voice.say(&state.data, &text, &near, who, threads).await
}

/// Comes back once everything has been said.
#[tauri::command]
async fn speak_done(state: State<'_, AppState>) -> Res<()> {
    state.voice.said().await;
    Ok(())
}

#[tauri::command]
fn speak_stop(state: State<'_, AppState>) {
    state.voice.quiet();
}

// ---------- file and storage ----------

/// A suggested file name for saving a chat.
#[tauri::command]
fn chat_file_name(state: State<'_, AppState>, id: String) -> Res<String> {
    let db = state.db();
    let conv = db::conversations(&db)
        .map_err(err)?
        .into_iter()
        .find(|c| c.id == id)
        .ok_or("That chat is gone.")?;
    Ok(export::file_name(&conv.title))
}

/// Saves a chat as Markdown where the person chose in the save dialog.
/// The text is made here from the saved chat, never sent in from the page.
#[tauri::command]
fn export_chat(state: State<'_, AppState>, id: String, path: String) -> Res<String> {
    let text = {
        let db = state.db();
        let conv = db::conversations(&db)
            .map_err(err)?
            .into_iter()
            .find(|c| c.id == id)
            .ok_or("That chat is gone.")?;
        let brain = conv
            .model_id
            .as_deref()
            .and_then(|m| db::model(&db, m))
            .map(|m| m.name);
        let msgs = db::messages(&db, &id).map_err(err)?;
        export::markdown(&conv, brain.as_deref(), &msgs)
    };
    let path = export::md_path(&path);
    std::fs::write(&path, text).map_err(|_| "Couldn't save the file there.".to_string())?;
    Ok(path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default())
}

fn not_moving(state: &AppState) -> Res<()> {
    if state.moving.load(Ordering::Relaxed) {
        return Err("Your brains are moving. Try again when they're done.".into());
    }
    Ok(())
}

/// Picks the folder for new brains. Without one, back to LocalHeart's own.
#[tauri::command]
async fn set_brains_folder(app: AppHandle, folder: Option<String>) -> Res<()> {
    let state = app.state::<AppState>();
    if state.family().enabled {
        return Err("That's off in Family mode.".into());
    }
    place::choose(&state, folder.map(PathBuf::from).as_deref())
}

/// Moves the brains kept elsewhere into the picked folder.
#[tauri::command]
async fn move_brains(app: AppHandle, on_progress: Channel<f32>) -> Res<()> {
    let state = app.state::<AppState>();
    if state.family().enabled {
        return Err("That's off in Family mode.".into());
    }
    let last = Arc::new(std::sync::atomic::AtomicU32::new(u32::MAX));
    place::bring_all(&state, move |p| {
        // Once per percent is plenty.
        let pct = (p * 100.0) as u32;
        if last.swap(pct, Ordering::Relaxed) != pct {
            let _ = on_progress.send(p);
        }
    })
    .await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Storage {
    /// Brains, finished or not.
    brains: u64,
    /// The AI engine.
    engine: u64,
    /// Chats, settings and taught files.
    other: u64,
    count: usize,
    /// The folder people picked for brains, if they did.
    folder: Option<PathBuf>,
    /// How many brains are kept somewhere else.
    elsewhere: usize,
}

#[tauri::command]
async fn get_storage(state: State<'_, AppState>) -> Res<Storage> {
    let models = db::models(&state.db()).map_err(err)?;
    let count = models.iter().filter(|m| m.status == "ready").count();
    let data = state.data.clone();
    let folder = place::chosen(&state);
    let elsewhere = place::elsewhere(models, &place::current(&state)).len();
    tokio::task::spawn_blocking(move || {
        let own = export::size_of(&data.join("models"));
        let brains = own + folder.as_deref().map(export::size_of).unwrap_or(0);
        let engine = export::size_of(&data.join("engine"));
        let all = export::size_of(&data);
        Storage {
            brains,
            engine,
            other: all.saturating_sub(own + engine),
            count,
            folder,
            elsewhere,
        }
    })
    .await
    .map_err(err)
}

/// Opens LocalHeart's folder in Finder, Explorer or the file manager.
#[tauri::command]
fn show_data_folder(app: AppHandle, state: State<'_, AppState>) -> Res<()> {
    use tauri_plugin_opener::OpenerExt;
    let models = place::current(&state);
    let target = if models.exists() { models } else { state.data.clone() };
    app.opener()
        .reveal_item_in_dir(target)
        .map_err(|_| "Couldn't open the folder.".to_string())
}

#[tauri::command]
fn clear_chats(state: State<'_, AppState>, pin: Option<String>) -> Res<()> {
    let f = state.family();
    if f.enabled && !f.check(pin.as_deref().unwrap_or("")) {
        return Err("That PIN isn't right.".into());
    }
    db::clear_chats(&state.db()).map_err(err)
}

#[tauri::command]
fn diagnostics(state: State<'_, AppState>) -> String {
    let hw = state.hardware();
    format!(
        "LocalHeart {}\nOS: {} {}\nMemory: {} GB, fast budget {} GB, tier {}\nGraphics: {} ({})\nEngine installed: {}",
        env!("CARGO_PKG_VERSION"),
        hw.os,
        hw.arch,
        hw.ram_gb,
        hw.budget_gb,
        hw.tier,
        hw.gpu_name.unwrap_or_else(|| "none".into()),
        hw.backend,
        engine::installed(&state.data).is_some()
    )
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default();
    // The Mac menu bar. Windows and Linux use the same actions by shortcut.
    #[cfg(target_os = "macos")]
    let builder = builder
        .menu(menu::build)
        .on_menu_event(|app, e| menu::on_event(app, e.id().as_ref()));
    builder
        .on_window_event(|window, event| {
            use tauri::WindowEvent;
            let app = window.app_handle();
            match event {
                WindowEvent::Focused(false) if window.label() == quick::LABEL => {
                    quick::on_blur(app)
                }
                // On a Mac, closing the window leaves the app in the Dock, so
                // Quick Ask keeps working. Cmd+Q quits.
                #[cfg(target_os = "macos")]
                WindowEvent::CloseRequested { api, .. }
                    if window.label() == "main"
                        && !window.is_fullscreen().unwrap_or(false)
                        && quick::is_on(&app.state::<AppState>()) =>
                {
                    api.prevent_close();
                    let _ = window.hide();
                }
                // The hidden pop-up must not keep a closed app running.
                WindowEvent::Destroyed if window.label() == "main" => app.exit(0),
                _ => {}
            }
        })
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        // Closing the window may only hide it. Either way, nothing keeps
        // listening or talking behind it.
        .on_window_event(|window, event| {
            if window.label() == "main" && matches!(event, tauri::WindowEvent::CloseRequested { .. }) {
                let _ = window.emit("voice-stop", ());
                if let Some(state) = window.try_state::<AppState>() {
                    state.voice.cancel();
                    state.voice.quiet();
                }
            }
        })
        .setup(|app| {
            let data = app.path().app_data_dir()?;
            std::fs::create_dir_all(&data)?;
            // An engine id left on disk means the last run ended suddenly (a crash,
            // a forced power-off) while the AI was loaded. Play it safe from now on.
            let crashed = engine::kill_leftover(&data.join("engine.pid"));
            // Older versions didn't track the engine: stop any of ours still running.
            engine::kill_strays(&data.join("engine"));
            let conn = db::open(&data.join("localheart.db"))?;
            let crashed = crashed && db::get::<bool>(&conn, "safe") != Some(true);
            if crashed {
                let _ = db::set(&conn, "safe", &true);
            }
            teach::init(&conn)?;
            voice::clean(&data);
            place::clean_up(&data.join("models"));
            if let Some(dir) = db::get::<PathBuf>(&conn, "models_dir") {
                // It may be on a slow or sleeping disk: don't hold up the start.
                std::thread::spawn(move || place::clean_up(&dir));
            }
            if db::get::<bool>(&conn, "offline").unwrap_or(false) {
                net::OFFLINE.store(true, Ordering::Relaxed);
            }
            app.manage(AppState::new(data, conn, crashed));

            // The Quick Ask shortcut. A desktop that can't offer one still gets the app.
            let _ = app
                .handle()
                .plugin(tauri_plugin_global_shortcut::Builder::new().build());
            quick::apply(app.handle());

            // Memory guard: if the computer runs short of memory while the AI is
            // loaded, stop the AI at once rather than let everything freeze.
            let handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                // Swap readings from the last ~6 seconds. Many 8 GB Macs sit at
                // "warning" all day, so warning alone isn't enough: what freezes a
                // computer is swapping fast, so watch for that.
                let mut swaps: std::collections::VecDeque<u64> = Default::default();
                loop {
                    tokio::time::sleep(Duration::from_millis(1500)).await;
                    let state = handle.state::<AppState>();
                    let pid = state.engine_pid.load(Ordering::Relaxed);
                    if pid == 0 {
                        swaps.clear();
                        continue;
                    }
                    let (level, swap) = tokio::task::spawn_blocking(|| {
                        (hardware::pressure(), hardware::swap_used_mb())
                    })
                    .await
                    .unwrap_or((0, 0));
                    swaps.push_back(swap);
                    if swaps.len() > 4 {
                        swaps.pop_front();
                    }
                    let swapping_fast = swaps.len() == 4
                        && swap.saturating_sub(*swaps.front().unwrap()) > 500;
                    if level >= 2 || (level >= 1 && swapping_fast) {
                        state.engine_pid.store(0, Ordering::Relaxed);
                        state.guard_tripped.store(true, Ordering::Relaxed);
                        state.stop.store(true, Ordering::Relaxed);
                        engine::kill_pid(pid);
                        swaps.clear();
                        let _ = handle.emit(
                            "guard",
                            "Paused the AI to keep your computer smooth. It was running low on memory.",
                        );
                    }
                }
            });

            // Free memory when the AI sits idle: after 10 minutes, after 3 on
            // small computers, and after 1 when memory is already tight.
            let handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                loop {
                    tokio::time::sleep(Duration::from_secs(20)).await;
                    let state = handle.state::<AppState>();
                    let small = state.hardware().ram_gb <= 8.7;
                    let tight = tokio::task::spawn_blocking(hardware::pressure)
                        .await
                        .unwrap_or(0)
                        >= 1;
                    let limit = if tight {
                        60
                    } else if small {
                        180
                    } else {
                        600
                    };
                    if let Ok(mut eng) = state.engine.try_lock() {
                        let limit = if eng.brief { limit.min(quick::REST_AFTER) } else { limit };
                        if eng
                            .last_used
                            .map(|t| t.elapsed() > Duration::from_secs(limit))
                            .unwrap_or(false)
                        {
                            eng.stop().await;
                            eng.last_used = None;
                            state.set_engine_pid(0);
                        }
                    };
                }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_hardware,
            get_catalog,
            search_models,
            check_file,
            add_file,
            find_files,
            set_brains_folder,
            move_brains,
            list_models,
            start_download,
            pause_download,
            resume_download,
            remove_model,
            send_message,
            warm_up,
            stop_reply,
            list_conversations,
            get_messages,
            delete_conversation,
            get_settings,
            brain_params,
            set_tune,
            set_offline,
            set_onboarded,
            family_on,
            family_off,
            clear_all_data,
            diagnostics,
            check_update,
            get_about,
            set_about,
            list_docs,
            add_docs,
            remove_doc,
            set_eco,
            set_safe,
            get_vitals,
            share_brain,
            save_share,
            open_share,
            open_share_file,
            chat_file_name,
            export_chat,
            get_storage,
            show_data_folder,
            clear_chats,
            quick::quick_info,
            quick::set_quick,
            quick::quick_open,
            quick::quick_close,
            quick::quick_stop,
            quick::quick_copied,
            quick::quick_ask,
            quick::quick_continue,
            voice_status,
            voice_get,
            voice_remove,
            listen_start,
            listen_stop,
            listen_cancel,
            speak,
            speak_done,
            speak_stop,
            web::set_web,
            web::set_web_key,
            web::set_web_paid,
            web::web_left,
        ])
        .build(tauri::generate_context!())
        .expect("error while running LocalHeart")
        .run(|app, event| {
            // A click on the Dock icon brings the window back.
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Reopen { .. } = event {
                quick::show_main(app);
            }
            // Quitting must never leave the AI holding memory in the background.
            if let tauri::RunEvent::Exit = event {
                if let Some(state) = app.try_state::<AppState>() {
                    state.engine_pid.store(0, Ordering::Relaxed);
                    engine::kill_pid(engine::LAUNCHED.swap(0, Ordering::Relaxed));
                    let _ = std::fs::remove_file(state.data.join("engine.pid"));
                }
            }
        });
}
