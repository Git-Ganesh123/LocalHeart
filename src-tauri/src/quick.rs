//! Quick Ask: a shortcut that works in any app and opens a small pop-up for
//! short questions, summaries and rewrites. Nothing asked here is saved
//! unless the person continues it in the main window.
//!
//! It never runs a second AI next to the chat's. A brain that is already awake
//! answers; otherwise the smallest one wakes up, and rests again soon after.

use crate::db::{self, LocalModel, Message};
use crate::{chat, engine, AppState, Res};
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::ipc::Channel;
use tauri::{AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindow, WebviewWindowBuilder};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

pub const LABEL: &str = "quick";
/// The window is see-through and a bit larger than the card drawn in it.
const SIZE: (f64, f64) = (688.0, 560.0);
/// How long a brain that only Quick Ask woke stays in memory, in seconds.
pub const REST_AFTER: u64 = 90;
/// Chat memory for a freshly woken brain: small, so it wakes fast.
const CTX: u32 = 4096;

/// Shortcuts to choose from. The first is the default.
#[cfg(target_os = "macos")]
pub const KEYS: [&str; 3] = ["Alt+Space", "Alt+Shift+Space", "Ctrl+Shift+Space"];
#[cfg(not(target_os = "macos"))]
pub const KEYS: [&str; 3] = ["Ctrl+Shift+Space", "Ctrl+Alt+Space", "Alt+Space"];

#[derive(Default)]
pub struct Quick {
    /// Goes up with every question and every stop. An answer whose number is
    /// no longer the latest ends itself.
    turn: AtomicU64,
    /// The shortcut in use now.
    keys: Mutex<Option<String>>,
    /// Why the shortcut isn't working, in plain words.
    problem: Mutex<Option<String>>,
    /// When a click elsewhere last closed the pop-up.
    blurred: Mutex<Option<Instant>>,
    /// The brain that answered last.
    brain: Mutex<Option<String>>,
    /// The app to go back to when the pop-up closes.
    #[cfg(target_os = "macos")]
    front: Mutex<Option<i32>>,
}

impl Quick {
    pub fn begin(&self) -> u64 {
        self.turn.fetch_add(1, Ordering::Relaxed) + 1
    }
    pub fn stop(&self) {
        self.turn.fetch_add(1, Ordering::Relaxed);
    }
    pub fn is_over(&self, turn: u64) -> bool {
        self.turn.load(Ordering::Relaxed) != turn
    }
}

/// Still usable after a panic elsewhere held the lock.
fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

// ---------- what to ask ----------

#[derive(Deserialize, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "camelCase")]
pub enum Task {
    Ask,
    Sum,
    Rewrite,
    Fix,
}

#[derive(Deserialize, Clone)]
pub struct Said {
    pub role: String,
    pub text: String,
}

/// The parts of a chat turn that are special to Quick Ask.
#[derive(Clone)]
pub struct Ask {
    pub task: Task,
    pub history: Vec<Said>,
    pub turn: u64,
}

const SYSTEM: &str = "You are a quick helper in a small pop-up window. Answer directly, in a few short sentences. No greeting and no closing question.";

const EDITOR: &str = "You are a careful copy editor. You return the person's text with every spelling, grammar and punctuation mistake corrected, and nothing else.";
/// Shown to the brain before the real text. With one example, even the
/// smallest brains fix a question instead of answering it.
const EXAMPLE: (&str, &str) = (
    "does you know were the libary is",
    "Do you know where the library is?",
);

/// A cautious guess: most text has fewer tokens than this.
fn tokens(text: &str) -> u32 {
    (text.len() / 3) as u32
}

fn fix(text: &str) -> String {
    format!("Fix the spelling, grammar and punctuation:\n\n{text}")
}

impl Ask {
    pub fn system(&self) -> &'static str {
        if self.task == Task::Fix {
            EDITOR
        } else {
            SYSTEM
        }
    }

    pub fn prompt(&self, text: &str) -> String {
        let how = match self.task {
            Task::Ask => return text.into(),
            Task::Sum => "Sum up the text above in one to three short bullet points. Use only what the text says. Reply with the points only.",
            Task::Rewrite => "Rewrite the text above so it is clear and natural. Keep its meaning, language, names and numbers. Reply with the new text only.",
            Task::Fix => return fix(text),
        };
        format!("Text:\n\"\"\"\n{text}\n\"\"\"\n\n{how}")
    }

    pub fn max_tokens(&self, text: &str) -> u32 {
        match self.task {
            Task::Ask => 600,
            Task::Sum => 400,
            // Room for all of it again, and a bit more.
            Task::Rewrite | Task::Fix => (tokens(text) * 5 / 4 + 150).min(4096),
        }
    }

    /// Chat memory this question needs, instructions and answer included.
    pub fn needs(&self, text: &str) -> u32 {
        tokens(text) + self.max_tokens(text) + 400
    }

    /// Copying text faithfully needs a steady hand. (temperature, repeat penalty)
    pub fn steady(&self) -> Option<(f32, f32)> {
        match self.task {
            Task::Ask => None,
            Task::Sum | Task::Rewrite => Some((0.1, 1.05)),
            Task::Fix => Some((0.0, 1.0)),
        }
    }

    /// What was said before this question.
    pub fn messages(&self) -> Vec<Message> {
        let say = |role: &str, content: String| Message {
            id: 0,
            role: role.into(),
            content,
            meta: None,
            web: None,
        };
        if self.task == Task::Fix {
            return vec![
                say("user", fix(EXAMPLE.0)),
                say("assistant", EXAMPLE.1.into()),
            ];
        }
        self.history
            .iter()
            .filter(|s| s.role == "user" || s.role == "assistant")
            .map(|s| say(&s.role, s.text.clone()))
            .collect()
    }
}

/// The chat memory to load with: the smallest size that is enough.
pub fn ctx_for(needs: u32) -> u32 {
    [CTX, 8192, 16384]
        .into_iter()
        .find(|c| *c >= needs)
        .unwrap_or(32768)
}

/// Who answers: the brain that is awake, or else the smallest one. The very
/// tiniest garble rewrites, so they only answer when there is nothing else.
pub fn choose(models: Vec<LocalModel>, awake: &str, family: bool) -> Option<LocalModel> {
    let mut ok: Vec<LocalModel> = models
        .into_iter()
        .filter(|m| m.status == "ready" && (!family || m.family))
        .collect();
    if let Some(i) = ok.iter().position(|m| m.id == awake) {
        return Some(ok.swap_remove(i));
    }
    ok.into_iter().min_by(|a, b| {
        (a.params < 0.5, a.params)
            .partial_cmp(&(b.params < 0.5, b.params))
            .unwrap_or(std::cmp::Ordering::Equal)
    })
}

fn pick(state: &AppState, awake: &str) -> Option<LocalModel> {
    let family = state.family().enabled;
    let models = db::models(&state.db()).unwrap_or_default();
    choose(models, awake, family)
}

/// The brain for the next question. Waits for the chat to finish its answer.
pub async fn brain(state: &AppState) -> Option<LocalModel> {
    let awake = state.engine.lock().await.awake();
    let m = pick(state, &awake);
    *lock(&state.quick.brain) = m.as_ref().map(|m| m.id.clone());
    m
}

/// Wakes the small brain while the person is still typing. Does nothing when
/// a brain is awake or busy already, or the engine isn't here yet.
async fn warm(state: &AppState) {
    let Some(bin) = engine::installed(&state.data) else {
        return;
    };
    let hw = state.run_hw();
    let Ok(mut eng) = state.engine.try_lock() else {
        return;
    };
    if !eng.awake().is_empty() {
        return;
    }
    let Some(m) = pick(state, "") else { return };
    if eng.ensure(&bin, &m, CTX, &hw, &state.local).await.is_ok() {
        eng.brief = true;
    }
    state.set_engine_pid(eng.pid());
}

// ---------- the pop-up ----------

fn window(app: &AppHandle) -> tauri::Result<WebviewWindow> {
    if let Some(w) = app.get_webview_window(LABEL) {
        return Ok(w);
    }
    // Made on first use, so people who never press the shortcut pay nothing.
    WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("index.html".into()))
        .title("Quick Ask")
        .inner_size(SIZE.0, SIZE.1)
        .resizable(false)
        .maximizable(false)
        .minimizable(false)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .always_on_top(true)
        .visible_on_all_workspaces(true)
        .skip_taskbar(true)
        .visible(false)
        .build()
}

/// Near the top of whichever screen the mouse is on.
fn place(app: &AppHandle, w: &WebviewWindow) {
    let screen = app
        .cursor_position()
        .ok()
        .and_then(|p| app.monitor_from_point(p.x, p.y).ok().flatten())
        .or_else(|| app.primary_monitor().ok().flatten());
    let Some(s) = screen else { return };
    let (at, size) = (s.position(), s.size());
    let width = SIZE.0 * s.scale_factor();
    let x = at.x as f64 + (size.width as f64 - width) / 2.0;
    let y = at.y as f64 + size.height as f64 * 0.18;
    let _ = w.set_position(tauri::PhysicalPosition::new(x as i32, y as i32));
}

fn show(app: &AppHandle) {
    #[cfg(target_os = "macos")]
    {
        *lock(&app.state::<AppState>().quick.front) = mac::front();
    }
    let Ok(w) = window(app) else { return };
    place(app, &w);
    let _ = w.show();
    let _ = w.set_focus();
    let _ = app.emit_to(LABEL, "quick-open", ());
    let app = app.clone();
    tauri::async_runtime::spawn(async move { warm(&app.state::<AppState>()).await });
}

fn hide(app: &AppHandle) {
    let Some(w) = app.get_webview_window(LABEL) else {
        return;
    };
    let _ = w.hide();
    // Windows and Linux go back to the last app on their own.
    #[cfg(target_os = "macos")]
    if let Some(pid) = lock(&app.state::<AppState>().quick.front).take() {
        mac::activate(pid);
    }
}

fn toggle(app: &AppHandle) {
    let open = app
        .get_webview_window(LABEL)
        .is_some_and(|w| w.is_visible().unwrap_or(false));
    // Pressing the keys can itself take the focus away, which has just closed
    // the pop-up. That press meant "close", not "open again".
    let just_closed = lock(&app.state::<AppState>().quick.blurred)
        .take()
        .is_some_and(|t| t.elapsed() < Duration::from_millis(250));
    if open {
        hide(app);
    } else if !just_closed {
        show(app);
    }
}

/// A click anywhere else puts the pop-up away. The answer is still there
/// when it opens again.
pub fn on_blur(app: &AppHandle) {
    let Some(w) = app.get_webview_window(LABEL) else {
        return;
    };
    if w.is_visible().unwrap_or(false) {
        *lock(&app.state::<AppState>().quick.blurred) = Some(Instant::now());
        let _ = w.hide();
    }
}

pub fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

// ---------- the shortcut ----------

pub fn is_on(state: &AppState) -> bool {
    db::get(&state.db(), "quick_on").unwrap_or(true)
}

fn saved_keys(state: &AppState) -> String {
    db::get::<String>(&state.db(), "quick_keys")
        .filter(|k| KEYS.contains(&k.as_str()))
        .unwrap_or_else(|| KEYS[0].into())
}

/// Makes the live shortcut match the settings.
pub fn apply(app: &AppHandle) {
    let state = app.state::<AppState>();
    let want = is_on(&state).then(|| saved_keys(&state));
    let have = lock(&state.quick.keys).clone();
    if want == have && want.is_some() {
        return;
    }
    let mut problem = None;
    // The plugin is missing if this desktop has no shortcuts to offer.
    if app
        .try_state::<tauri_plugin_global_shortcut::GlobalShortcut<tauri::Wry>>()
        .is_none()
    {
        problem = Some("Shortcuts don't work on this desktop.".to_string());
    } else {
        if let Some(old) = have {
            let _ = app.global_shortcut().unregister(old.as_str());
            *lock(&state.quick.keys) = None;
        }
        if let Some(keys) = want {
            let done = app.global_shortcut().on_shortcut(keys.as_str(), |app, _, e| {
                if e.state == ShortcutState::Pressed {
                    // Off the main thread: Windows can't open a window from here.
                    let app = app.clone();
                    tauri::async_runtime::spawn_blocking(move || toggle(&app));
                }
            });
            match done {
                Ok(()) => *lock(&state.quick.keys) = Some(keys),
                Err(_) => problem = Some("Another app uses this shortcut. Pick a different one.".into()),
            }
            if problem.is_none() && wayland() {
                problem = Some("This Linux desktop (Wayland) may block it in some apps.".into());
            }
        }
    }
    *lock(&state.quick.problem) = problem;
}

fn wayland() -> bool {
    cfg!(target_os = "linux") && std::env::var("XDG_SESSION_TYPE").is_ok_and(|s| s == "wayland")
}

// ---------- commands ----------

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Info {
    on: bool,
    keys: String,
    options: Vec<&'static str>,
    problem: Option<String>,
    /// Who would answer now.
    brain: Option<Brain>,
}

#[derive(Serialize)]
struct Brain {
    name: String,
    color: String,
}

#[tauri::command]
pub fn quick_info(state: State<'_, AppState>) -> Info {
    let awake = state
        .engine
        .try_lock()
        .map(|mut e| e.awake())
        .unwrap_or_default();
    let problem = lock(&state.quick.problem).clone();
    Info {
        on: is_on(&state),
        keys: saved_keys(&state),
        options: KEYS.to_vec(),
        problem,
        brain: pick(&state, &awake).map(|m| Brain {
            name: m.name,
            color: m.color,
        }),
    }
}

#[tauri::command]
pub async fn set_quick(app: AppHandle, on: bool, keys: String) -> Res<()> {
    if !KEYS.contains(&keys.as_str()) {
        return Err("Unknown shortcut.".into());
    }
    {
        let state = app.state::<AppState>();
        let db = state.db();
        db::set(&db, "quick_on", &on).map_err(|e| e.to_string())?;
        db::set(&db, "quick_keys", &keys).map_err(|e| e.to_string())?;
    }
    apply(&app);
    Ok(())
}

#[tauri::command]
pub async fn quick_open(app: AppHandle) {
    show(&app);
}

#[tauri::command]
pub async fn quick_close(app: AppHandle) {
    hide(&app);
}

#[tauri::command]
pub fn quick_stop(state: State<'_, AppState>) {
    state.quick.stop();
}

/// The copied text, read only when someone taps a button that needs it.
#[tauri::command]
pub async fn quick_copied() -> String {
    tauri::async_runtime::spawn_blocking(|| {
        arboard::Clipboard::new()
            .and_then(|mut c| c.get_text())
            .unwrap_or_default()
    })
    .await
    .unwrap_or_default()
}

#[tauri::command]
pub async fn quick_ask(
    app: AppHandle,
    task: Task,
    text: String,
    history: Vec<Said>,
    on_event: Channel<chat::ChatEvent>,
) -> Res<()> {
    let turn = app.state::<AppState>().quick.begin();
    let ask = Ask {
        task,
        history,
        turn,
    };
    chat::send(app, chat::SendRequest::quick(text, ask), on_event)
        .await
        .map(|_| ())
}

/// Opens the main window. With a conversation, saves it as a normal chat first.
#[tauri::command]
pub async fn quick_continue(app: AppHandle, turns: Vec<Said>) -> Res<()> {
    let mut conv = None;
    if let Some(first) = turns.first() {
        let state = app.state::<AppState>();
        let id = uuid::Uuid::new_v4().to_string();
        let title: String = first.text.chars().take(48).collect();
        let brain = lock(&state.quick.brain).clone().unwrap_or_default();
        let db = state.db();
        db::ensure_conversation(&db, &id, &title, &brain).map_err(|e| e.to_string())?;
        for t in turns
            .iter()
            .filter(|t| t.role == "user" || t.role == "assistant")
        {
            db::add_message(&db, &id, &t.role, &t.text, None).map_err(|e| e.to_string())?;
        }
        conv = Some(id);
    }
    if let Some(w) = app.get_webview_window(LABEL) {
        let _ = w.hide();
    }
    show_main(&app);
    let _ = app.emit_to("main", "quick-continue", conv);
    Ok(())
}

#[cfg(target_os = "macos")]
mod mac {
    use objc2_app_kit::{NSApplicationActivationOptions, NSRunningApplication, NSWorkspace};

    /// The app in front, unless that's us.
    pub fn front() -> Option<i32> {
        let pid = NSWorkspace::sharedWorkspace()
            .frontmostApplication()?
            .processIdentifier();
        (pid != std::process::id() as i32).then_some(pid)
    }

    pub fn activate(pid: i32) {
        if let Some(a) = NSRunningApplication::runningApplicationWithProcessIdentifier(pid) {
            a.activateWithOptions(NSApplicationActivationOptions::empty());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn brain(id: &str, params: f64, status: &str, family: bool) -> LocalModel {
        LocalModel {
            id: id.into(),
            catalog_id: None,
            name: id.into(),
            real: String::new(),
            source: "hf".into(),
            repo: String::new(),
            file: String::new(),
            quant: String::new(),
            size: 1,
            sha256: None,
            url: String::new(),
            path: String::new(),
            license: String::new(),
            color: String::new(),
            family,
            params,
            status: status.into(),
            done: 1,
            last_used_at: None,
            released: None,
        }
    }

    #[test]
    fn the_right_brain_answers() {
        let all = || {
            vec![
                brain("nova", 4.0, "ready", true),
                brain("seed", 0.36, "ready", true),
                brain("pebble", 0.6, "ready", true),
                brain("dot", 0.55, "downloading", true),
                brain("byte", 7.6, "ready", false),
            ]
        };
        let who = |awake: &str, family| choose(all(), awake, family).unwrap().id;
        assert_eq!(who("", false), "pebble", "smallest that writes well");
        assert_eq!(who("byte", false), "byte", "awake: no reload");
        assert_eq!(who("byte", true), "pebble", "not allowed in Family mode");
        assert_eq!(who("dot", false), "pebble", "not ready yet");
        let only = vec![brain("seed", 0.36, "ready", true)];
        assert_eq!(choose(only, "", false).unwrap().id, "seed");
        assert!(choose(vec![], "", false).is_none());
    }

    #[test]
    fn long_text_gets_more_memory() {
        let ask = Ask {
            task: Task::Fix,
            history: vec![],
            turn: 1,
        };
        assert_eq!(ctx_for(ask.needs("Helo wrld")), 4096);
        assert_eq!(ctx_for(ask.needs(&"word ".repeat(2000))), 8192);
        // The answer always has room for the whole text again.
        for n in [10, 1000, 8000] {
            let t = "a".repeat(n);
            assert!(ask.max_tokens(&t) >= tokens(&t));
            assert!(ctx_for(ask.needs(&t)) >= tokens(&t) + ask.max_tokens(&t));
        }
    }

    #[test]
    fn a_new_question_ends_the_old_one() {
        let q = Quick::default();
        let a = q.begin();
        assert!(!q.is_over(a));
        let b = q.begin();
        assert!(q.is_over(a) && !q.is_over(b));
        q.stop();
        assert!(q.is_over(b));
    }

    #[test]
    fn shortcuts_are_valid() {
        for k in KEYS {
            assert!(k.parse::<tauri_plugin_global_shortcut::Shortcut>().is_ok(), "{k}");
        }
    }
}
