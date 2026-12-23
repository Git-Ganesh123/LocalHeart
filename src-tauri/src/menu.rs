//! The Mac menu bar. Each item sends its id to the interface as a "menu"
//! event, so the menu and the keyboard shortcuts on Windows and Linux run
//! the very same code. Windows and Linux keep a clean window with no menu bar.

#![cfg_attr(not(target_os = "macos"), allow(dead_code))]
use tauri::menu::{Menu, MenuItemBuilder, SubmenuBuilder};
use tauri::{AppHandle, Emitter, Runtime};

/// Every action the menu can ask for. The interface handles exactly these.
pub const ACTIONS: &[&str] = &[
    "new-chat",
    "quick-ask",
    "open-shared",
    "add-own",
    "export-chat",
    "settings",
    "about",
    "whats-new",
    "check-updates",
    "website",
    "report",
];

pub fn build<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<Menu<R>> {
    let item = |id: &str, text: &str, keys: Option<&str>| {
        let b = MenuItemBuilder::with_id(id, text);
        match keys {
            Some(k) => b.accelerator(k),
            None => b,
        }
        .build(app)
    };

    let app_menu = SubmenuBuilder::new(app, "LocalHeart")
        .item(&item("about", "About LocalHeart", None)?)
        .item(&item("check-updates", "Check for Updates…", None)?)
        .separator()
        .item(&item("settings", "Settings…", Some("CmdOrCtrl+,"))?)
        .separator()
        .services()
        .separator()
        .hide()
        .hide_others()
        .show_all()
        .separator()
        .quit()
        .build()?;

    let file = SubmenuBuilder::new(app, "File")
        .item(&item("new-chat", "New Chat", Some("CmdOrCtrl+N"))?)
        .item(&item("quick-ask", "Quick Ask", None)?)
        .item(&item("open-shared", "Open Shared Brain…", Some("CmdOrCtrl+O"))?)
        .item(&item("add-own", "Add Your Own Brain…", None)?)
        .separator()
        .item(&item("export-chat", "Save Chat As…", Some("CmdOrCtrl+S"))?)
        .separator()
        .close_window()
        .build()?;

    let edit = SubmenuBuilder::new(app, "Edit")
        .undo()
        .redo()
        .separator()
        .cut()
        .copy()
        .paste()
        .select_all()
        .build()?;

    let window = SubmenuBuilder::new(app, "Window")
        .minimize()
        .maximize()
        .separator()
        .fullscreen()
        .build()?;

    let help = SubmenuBuilder::new(app, "Help")
        .item(&item("whats-new", "What’s New", None)?)
        .item(&item("website", "LocalHeart Website", None)?)
        .item(&item("report", "Report a Problem", None)?)
        .build()?;

    Menu::with_items(app, &[&app_menu, &file, &edit, &window, &help])
}

pub fn on_event<R: Runtime>(app: &AppHandle<R>, id: &str) {
    if ACTIONS.contains(&id) {
        let _ = app.emit("menu", id);
    }
}
