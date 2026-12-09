//! Persistent app settings, stored as JSON in the app config directory.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::DialogExt;

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub capture_folder: Option<PathBuf>,
    pub auto_save: bool,
    pub capture_hotkey: String,
    pub keep_running: bool,
    pub hide_dock_icon: bool,
    pub theme: Theme,
    pub export_format: ExportFormat,
    pub tool_color: String,
    pub tool_width: u8,
    pub hide_editor_on_capture: bool,
    pub show_tray_icon: bool,
}

/// Window and page appearance; `System` follows the operating system.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

impl Theme {
    pub fn native(self) -> Option<tauri::Theme> {
        match self {
            Self::System => None,
            Self::Light => Some(tauri::Theme::Light),
            Self::Dark => Some(tauri::Theme::Dark),
        }
    }
}

/// The format Export offers first. Save always stays an editable PNG.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum ExportFormat {
    #[default]
    Png,
    Jpeg,
    Webp,
}

impl ExportFormat {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpeg => "jpg",
            Self::Webp => "webp",
        }
    }
}

pub const TOOL_WIDTHS: [u8; 5] = [2, 4, 6, 10, 16];
const DEFAULT_TOOL_COLOR: &str = "#e5194a";

fn is_hex_color(value: &str) -> bool {
    value.len() == 7 && value.starts_with('#') && value[1..].bytes().all(|b| b.is_ascii_hexdigit())
}

impl Settings {
    /// Repairs values a hand-edited file or an old version could hold, and never
    /// leaves the app without both its Dock icon and its tray icon.
    pub fn normalized(mut self) -> Self {
        if !is_hex_color(&self.tool_color) {
            self.tool_color = DEFAULT_TOOL_COLOR.into();
        }
        if !TOOL_WIDTHS.contains(&self.tool_width) {
            self.tool_width = 6;
        }
        if !self.show_tray_icon {
            self.hide_dock_icon = false;
        }
        self
    }

    /// Closing the window keeps the app running only while its tray icon is shown.
    pub fn stays_in_tray(&self) -> bool {
        self.keep_running && self.show_tray_icon
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            capture_folder: None,
            auto_save: false,
            capture_hotkey: "CmdOrCtrl+Shift+Digit2".into(),
            keep_running: true,
            hide_dock_icon: false,
            theme: Theme::System,
            export_format: ExportFormat::Png,
            tool_color: DEFAULT_TOOL_COLOR.into(),
            tool_width: 6,
            hide_editor_on_capture: true,
            show_tray_icon: true,
        }
    }
}

pub struct SettingsState(pub Mutex<Settings>);

/// Reads settings; a missing or corrupt file yields the defaults, never an error.
pub fn load(path: &Path) -> Settings {
    std::fs::read(path)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Settings>(&bytes).ok())
        .unwrap_or_default()
        .normalized()
}

pub fn store(path: &Path, settings: &Settings) -> Result<(), String> {
    let bytes = serde_json::to_vec_pretty(settings).map_err(|e| e.to_string())?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("The settings folder is unavailable: {e}"))?;
    }
    crate::output::atomic_save(path, &bytes)
}

/// A folder is usable when it exists, is a directory and accepts a new file.
pub fn usable_folder(folder: &Path) -> bool {
    folder.is_dir() && tempfile::NamedTempFile::new_in(folder).is_ok()
}

fn settings_path(app: &AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_config_dir()
        .map(|dir| dir.join("settings.json"))
        .map_err(|e| format!("The settings location is unavailable: {e}"))
}

/// Loads settings at startup (defaults when the location or file is unavailable).
pub fn initial(app: &AppHandle) -> SettingsState {
    SettingsState(Mutex::new(
        settings_path(app).map(|p| load(&p)).unwrap_or_default(),
    ))
}

fn update(
    app: &AppHandle,
    state: &SettingsState,
    change: impl FnOnce(&mut Settings),
) -> Result<Settings, String> {
    let mut settings = state
        .0
        .lock()
        .map_err(|_| "The settings are unavailable.".to_string())?;
    let mut next = settings.clone();
    change(&mut next);
    let next = next.normalized();
    store(&settings_path(app)?, &next)?;
    *settings = next.clone();
    Ok(next)
}

fn pick_folder(app: &AppHandle) -> Result<Option<PathBuf>, String> {
    let Some(selected) = app
        .dialog()
        .file()
        .set_title("Choose where captures are saved")
        .blocking_pick_folder()
    else {
        return Ok(None);
    };
    selected
        .into_path()
        .map(Some)
        .map_err(|e| format!("The selected folder is unavailable: {e}"))
}

/// Keeps the saved folder if usable; otherwise asks `pick` until a usable folder
/// is chosen. Returns the folder and whether it is new, or `None` if cancelled.
fn resolve_folder(
    saved: Option<PathBuf>,
    usable: impl Fn(&Path) -> bool,
    mut pick: impl FnMut() -> Result<Option<PathBuf>, String>,
) -> Result<Option<(PathBuf, bool)>, String> {
    if let Some(folder) = saved.filter(|f| usable(f)) {
        return Ok(Some((folder, false)));
    }
    loop {
        match pick()? {
            None => return Ok(None),
            Some(folder) if usable(&folder) => return Ok(Some((folder, true))),
            Some(_) => {}
        }
    }
}

/// The saved capture folder if usable, otherwise a folder picker (asked again while
/// the choice is unusable) whose choice is stored. `Ok(None)` when the picker is
/// cancelled. Blocks on the dialog: call off the main thread.
pub fn ensure_capture_folder(app: &AppHandle) -> Result<Option<PathBuf>, String> {
    let state = app.state::<SettingsState>();
    let saved = state
        .0
        .lock()
        .map_err(|_| "The settings are unavailable.".to_string())?
        .capture_folder
        .clone();
    let Some((folder, changed)) = resolve_folder(saved, usable_folder, || pick_folder(app))? else {
        return Ok(None);
    };
    if changed {
        update(app, &state, |s| s.capture_folder = Some(folder.clone()))?;
    }
    Ok(Some(folder))
}

#[tauri::command]
pub fn shell_get_settings(state: State<'_, SettingsState>) -> Result<Settings, String> {
    state
        .0
        .lock()
        .map(|s| s.clone())
        .map_err(|_| "The settings are unavailable.".to_string())
}

#[tauri::command]
pub fn shell_set_auto_save(
    app: AppHandle,
    state: State<'_, SettingsState>,
    enabled: bool,
) -> Result<Settings, String> {
    update(&app, &state, |s| s.auto_save = enabled)
}

/// Always shows the folder picker; a cancelled picker leaves the settings unchanged.
#[tauri::command]
pub async fn shell_choose_capture_folder(app: AppHandle) -> Result<Settings, String> {
    let worker = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let state = worker.state::<SettingsState>();
        match pick_folder(&worker)? {
            Some(folder) if !usable_folder(&folder) => {
                Err("That folder cannot be written to. Choose another.".to_string())
            }
            Some(folder) => update(&worker, &state, |s| s.capture_folder = Some(folder)),
            None => state
                .0
                .lock()
                .map(|s| s.clone())
                .map_err(|_| "The settings are unavailable.".to_string()),
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unusable_picks_ask_again_until_usable_or_cancelled() {
        let usable = |p: &Path| p.ends_with("good");
        let mut picks = vec![
            Some("bad".into()),
            Some("worse".into()),
            Some("good".into()),
        ]
        .into_iter();
        let mut asked = 0;
        let got = resolve_folder(Some("stale".into()), usable, || {
            asked += 1;
            Ok(picks.next().unwrap())
        });
        assert_eq!(got, Ok(Some((PathBuf::from("good"), true))));
        assert_eq!(asked, 3);
        assert_eq!(
            resolve_folder(Some("good".into()), usable, || panic!("no picker")),
            Ok(Some((PathBuf::from("good"), false)))
        );
        let mut once = vec![Some("bad".into()), None].into_iter();
        assert_eq!(
            resolve_folder(None, usable, || Ok(once.next().unwrap())),
            Ok(None)
        );
    }

    #[test]
    fn settings_default_off_and_survive_a_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        assert_eq!(
            load(&path),
            Settings {
                capture_folder: None,
                auto_save: false,
                ..Settings::default()
            }
        );
        let s = Settings {
            capture_folder: Some(dir.path().into()),
            auto_save: true,
            ..Settings::default()
        };
        store(&path, &s).unwrap();
        assert_eq!(load(&path), s);
    }

    #[test]
    fn corrupt_or_unknown_settings_fall_back_safely() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        std::fs::write(&path, b"{not json").unwrap();
        assert_eq!(load(&path), Settings::default());
        std::fs::write(&path, br#"{"autoSave":true,"theme":"dark"}"#).unwrap();
        assert!(load(&path).auto_save);
        assert_eq!(load(&path).capture_hotkey, "CmdOrCtrl+Shift+Digit2");
        assert!(load(&path).keep_running);
        assert!(!load(&path).hide_dock_icon);
    }

    #[test]
    fn new_preferences_default_round_trip_and_repair() {
        let d = Settings::default();
        assert_eq!(d.theme, Theme::System);
        assert_eq!(d.export_format, ExportFormat::Png);
        assert_eq!((d.tool_color.as_str(), d.tool_width), ("#e5194a", 6));
        assert!(d.hide_editor_on_capture && d.show_tray_icon);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        std::fs::write(
            &path,
            br#"{"theme":"dark","exportFormat":"webp","toolColor":"red","toolWidth":7,"showTrayIcon":false,"hideDockIcon":true,"keepRunning":true}"#,
        )
        .unwrap();
        let s = load(&path);
        assert_eq!(s.theme, Theme::Dark);
        assert_eq!(s.theme.native(), Some(tauri::Theme::Dark));
        assert_eq!(Theme::System.native(), None);
        assert_eq!(s.export_format.extension(), "webp");
        // Invalid colour and size fall back; a hidden tray never hides the Dock icon
        // or keeps the app running with no way to reach it.
        assert_eq!((s.tool_color.as_str(), s.tool_width), ("#e5194a", 6));
        assert!(!s.hide_dock_icon);
        assert!(!s.stays_in_tray());
        assert!(Settings::default().stays_in_tray());
        store(&path, &s).unwrap();
        assert_eq!(load(&path), s);
        // An unknown theme is a corrupt file: defaults, not an error.
        std::fs::write(&path, br#"{"theme":"sepia"}"#).unwrap();
        assert_eq!(load(&path), Settings::default());
    }

    #[test]
    fn missing_or_read_only_folders_are_not_usable() {
        let dir = tempfile::tempdir().unwrap();
        assert!(usable_folder(dir.path()));
        assert!(!usable_folder(&dir.path().join("gone")));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o555)).unwrap();
            assert!(!usable_folder(dir.path()));
            std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o755)).unwrap();
        }
    }
}

#[tauri::command]
pub async fn shell_set_background_settings(
    app: AppHandle,
    hotkey: String,
    keep_running: bool,
    hide_dock_icon: bool,
) -> Result<Settings, String> {
    hotkey
        .parse::<tauri_plugin_global_shortcut::Shortcut>()
        .map_err(|e| format!("Invalid shortcut: {e}"))?;
    let old = app
        .state::<SettingsState>()
        .0
        .lock()
        .map_err(|_| "Settings are unavailable")?
        .clone();
    let retry = app
        .state::<crate::background::Runtime>()
        .status
        .lock()
        .map(|s| s.hotkey_available && s.hotkey_error.is_some())
        .unwrap_or(false);
    if (hotkey != old.capture_hotkey || retry)
        && let Err(error) = crate::background::register_hotkey(&app, &hotkey).await
    {
        let available = app
            .state::<crate::background::Runtime>()
            .status
            .lock()
            .map(|s| s.hotkey_available)
            .unwrap_or(false);
        crate::background::set_hotkey_error(&app, Some(error.clone()), available);
        return Err(error);
    }
    let hide_dock_icon = hide_dock_icon && old.show_tray_icon;
    if let Err(error) = crate::background::dock_policy(&app, hide_dock_icon) {
        if hotkey != old.capture_hotkey {
            let _ = crate::background::register_hotkey(&app, &old.capture_hotkey).await;
        }
        return Err(error);
    }
    let state = app.state::<SettingsState>();
    let saved = update(&app, &state, |s| {
        s.capture_hotkey = hotkey.clone();
        s.keep_running = keep_running;
        s.hide_dock_icon = hide_dock_icon
    });
    if saved.is_err() {
        if hotkey != old.capture_hotkey {
            let _ = crate::background::register_hotkey(&app, &old.capture_hotkey).await;
        }
        let _ = crate::background::dock_policy(&app, old.hide_dock_icon);
    }
    saved
}

/// The appearance, export, tool and capture preferences set together in Settings.
#[derive(Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Preferences {
    pub theme: Theme,
    pub export_format: ExportFormat,
    pub tool_color: String,
    pub tool_width: u8,
    pub hide_editor_on_capture: bool,
    pub show_tray_icon: bool,
}

/// Applies the settings that live outside the page: window theme, tray and Dock.
pub fn apply(app: &AppHandle, settings: &Settings) {
    app.set_theme(settings.theme.native());
    crate::background::tray_visible(app, settings.show_tray_icon);
    let _ = crate::background::dock_policy(app, settings.hide_dock_icon);
}

#[tauri::command]
pub fn shell_set_preferences(
    app: AppHandle,
    state: State<'_, SettingsState>,
    preferences: Preferences,
) -> Result<Settings, String> {
    if !is_hex_color(&preferences.tool_color) {
        return Err("Choose a colour like #e5194a.".into());
    }
    if !TOOL_WIDTHS.contains(&preferences.tool_width) {
        return Err("Choose one of the listed sizes.".into());
    }
    let saved = update(&app, &state, |s| {
        s.theme = preferences.theme;
        s.export_format = preferences.export_format;
        s.tool_color = preferences.tool_color.to_ascii_lowercase();
        s.tool_width = preferences.tool_width;
        s.hide_editor_on_capture = preferences.hide_editor_on_capture;
        s.show_tray_icon = preferences.show_tray_icon;
    })?;
    apply(&app, &saved);
    Ok(saved)
}

/// Back to the defaults, including the capture folder and the global shortcut.
#[tauri::command]
pub async fn shell_reset_settings(app: AppHandle) -> Result<Settings, String> {
    let saved = {
        let state = app.state::<SettingsState>();
        update(&app, &state, |s| *s = Settings::default())?
    };
    apply(&app, &saved);
    if let Err(error) = crate::background::register_hotkey(&app, &saved.capture_hotkey).await {
        let available = app
            .state::<crate::background::Runtime>()
            .status
            .lock()
            .map(|s| s.hotkey_available)
            .unwrap_or(false);
        crate::background::set_hotkey_error(&app, Some(error), available);
    }
    Ok(saved)
}
