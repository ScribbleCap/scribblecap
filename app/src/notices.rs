//! The third-party notices bundled with the app (docs/third-party-notices.md).
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager};

const FILE: &str = "THIRD-PARTY-NOTICES.txt";

/// The full text for the Third-party notices window.
#[tauri::command]
pub async fn shell_third_party_notices(app: AppHandle) -> Result<String, String> {
    let bundled = app
        .path()
        .resource_dir()
        .map_err(|error| error.to_string())?
        .join("notices");
    // Development builds may start before the notices are generated.
    let folder = if cfg!(debug_assertions) && !bundled.join(FILE).exists() {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("notices")
    } else {
        bundled
    };
    read(&folder)
}

fn read(folder: &Path) -> Result<String, String> {
    let path = folder.join(FILE);
    std::fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_bundled_notices() {
        let folder = tempfile::tempdir().unwrap();
        std::fs::write(folder.path().join(FILE), "All notices — here").unwrap();
        assert_eq!(read(folder.path()).unwrap(), "All notices — here");
    }

    #[test]
    fn missing_notices_name_the_file_and_folder() {
        let folder = tempfile::tempdir().unwrap();
        let error = read(folder.path()).unwrap_err();
        assert!(error.contains(FILE), "{error}");
        assert!(error.contains(folder.path().to_str().unwrap()), "{error}");
    }
}
