//! Native menus route editor actions to the active webview.
use crate::background::{self, Action};
use tauri::{
    App, Emitter,
    menu::{Menu, MenuItem, PredefinedMenuItem, Submenu},
};

const QUIT: &str = "quit";
const SETTINGS: &str = "settings";

/// Menu items handled in Rust. The page ignores `shell-menu` while a dialog is
/// open, and Quit must work then too. Settings takes the tray's route, which also
/// brings back a hidden editor.
fn background_action(id: &str) -> Option<Action> {
    match id {
        QUIT => Some(Action::Quit),
        SETTINGS => Some(Action::Settings),
        _ => None,
    }
}

pub fn install(app: &App) -> tauri::Result<()> {
    let item = |id: &str, label: &str, shortcut: Option<&str>| {
        MenuItem::with_id(app, id, label, true, shortcut)
    };
    let open = item("open", "Open image…", Some("CmdOrCtrl+O"))?;
    let save = item("save", "Save image", Some("CmdOrCtrl+S"))?;
    let save_as = item("save-as", "Save image as…", Some("CmdOrCtrl+Shift+S"))?;
    let export = item("export", "Export flat…", None)?;
    let file = Submenu::with_items(app, "File", true, &[&open, &save, &save_as, &export])?;
    let undo = item("undo", "Undo", Some("CmdOrCtrl+Z"))?;
    let redo = item("redo", "Redo", Some("CmdOrCtrl+Shift+Z"))?;
    let cut = PredefinedMenuItem::cut(app, None)?;
    let copy = item("copy", "Copy", Some("CmdOrCtrl+C"))?;
    let paste = item("paste", "Paste", Some("CmdOrCtrl+V"))?;
    let select_all = PredefinedMenuItem::select_all(app, None)?;
    let edit = Submenu::with_items(
        app,
        "Edit",
        true,
        &[&undo, &redo, &cut, &copy, &paste, &select_all],
    )?;
    let fit = item("fit", "Fit image", Some("CmdOrCtrl+0"))?;
    let actual = item("actual", "Actual size", Some("CmdOrCtrl+1"))?;
    let zoom_in = item("zoom-in", "Zoom in", Some("CmdOrCtrl+="))?;
    let zoom_out = item("zoom-out", "Zoom out", Some("CmdOrCtrl+-"))?;
    let view = Submenu::with_items(app, "View", true, &[&fit, &actual, &zoom_in, &zoom_out])?;
    // Not PredefinedMenuItem::quit: it sends `terminate:`, which only quit_macos.rs can
    // hold back. This item reaches the unsaved-work prompt directly.
    #[cfg(target_os = "macos")]
    let quit = item(QUIT, "Quit ScribbleCap", Some("CmdOrCtrl+Q"))?;
    #[cfg(target_os = "macos")]
    let settings = item(SETTINGS, "Settings…", Some("CmdOrCtrl+,"))?;
    #[cfg(target_os = "macos")]
    let application = Submenu::with_items(
        app,
        "ScribbleCap",
        true,
        &[
            &PredefinedMenuItem::about(app, None, None)?,
            &settings,
            &PredefinedMenuItem::hide(app, None)?,
            &quit,
        ],
    )?;
    let window = Submenu::with_items(
        app,
        "Window",
        true,
        &[
            &PredefinedMenuItem::minimize(app, None)?,
            &PredefinedMenuItem::close_window(app, None)?,
        ],
    )?;
    let menu = Menu::with_items(
        app,
        &[
            #[cfg(target_os = "macos")]
            &application,
            &file,
            &edit,
            &view,
            &window,
        ],
    )?;
    app.set_menu(menu)?;
    app.on_menu_event(|app, event| {
        let id = event.id().as_ref();
        if let Some(action) = background_action(id) {
            background::request(app, action);
        } else {
            let _ = app.emit("shell-menu", id);
        }
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_quit_and_settings_are_handled_in_rust() {
        assert_eq!(background_action(QUIT), Some(Action::Quit));
        assert_eq!(background_action(SETTINGS), Some(Action::Settings));
        // Tray events reach this handler as well; the tray requests its own actions.
        for id in ["open", "save", "paste", "bg-quit", "bg-settings", ""] {
            assert_eq!(background_action(id), None, "{id}");
        }
    }
}
