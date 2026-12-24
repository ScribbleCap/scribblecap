//! Native output paths are chosen by the user; frontend input is bounded RGBA only.
use scribblecap_formats::{EditableDocument, RasterFormat, RasterImage};
use std::{
    collections::VecDeque,
    io::Write,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicU32, Ordering},
    },
};

use tauri::{AppHandle, Manager};
use tauri_plugin_dialog::DialogExt;

#[derive(Default)]
pub struct ShareState {
    issued: AtomicU32,
    cancelled: AtomicU32,
    files: Mutex<ShareFiles>,
}
// The cache owns the newest five shares. Native completion callbacks hold an
// extra reference, so evicting an older share never removes an active drag's file.
#[derive(Default)]
struct ShareFiles(VecDeque<Arc<tempfile::TempDir>>);
impl ShareFiles {
    fn retain(&mut self, directory: tempfile::TempDir) -> Arc<tempfile::TempDir> {
        let directory = Arc::new(directory);
        self.0.push_back(directory.clone());
        while self.0.len() > 5 {
            self.0.pop_front();
        }
        directory
    }
    fn clear(&mut self) {
        self.0.clear();
    }
}
impl ShareState {
    fn begin(&self) -> Result<u32, String> {
        self.issued
            .try_update(Ordering::SeqCst, Ordering::SeqCst, |id| id.checked_add(1))
            .map(|id| id + 1)
            .map_err(|_| "Restart the app before sharing another image.".into())
    }
    fn cancel(&self, gesture: u32) {
        if gesture <= self.issued.load(Ordering::SeqCst) {
            self.cancelled.fetch_max(gesture, Ordering::SeqCst);
        }
    }
    fn is_cancelled(&self, gesture: u32) -> bool {
        gesture == 0
            || gesture > self.issued.load(Ordering::SeqCst)
            || self.cancelled.load(Ordering::SeqCst) >= gesture
    }
}

#[tauri::command]
pub fn shell_begin_drag(app: AppHandle) -> Result<u32, String> {
    app.state::<ShareState>().begin()
}

/// Tauri exits the process without unwinding managed state; clean generated files
/// explicitly on normal exit rather than relying on TempDir's destructor then.
pub fn cleanup_share_files(app: &AppHandle) {
    if let Ok(mut files) = app.state::<ShareState>().files.lock() {
        files.clear();
    }
}

#[tauri::command]
pub fn shell_cancel_drag(app: AppHandle, gesture: u32) {
    app.state::<ShareState>().cancel(gesture);
}

#[cfg(test)]
fn image(width: u32, height: u32, pixels: Vec<u8>) -> Result<RasterImage, String> {
    if pixels.len() > 256 * 1024 * 1024 {
        return Err("This image is too large to save.".into());
    }
    RasterImage::new(width, height, pixels).map_err(|e| e.to_string())
}
pub(crate) struct Prepared {
    pub(crate) preview: RasterImage,
    pub(crate) editable: Option<EditableDocument>,
}

/// Render the current WASM document with the same core painter used by CLI export.
/// Imported annotations are already in the displayed preview; append only this
/// session's new elements to their retained original editable document.
pub(crate) fn prepare(
    source: RasterImage,
    json: &str,
    original: Option<&EditableDocument>,
    build_editable: bool,
) -> Result<Prepared, String> {
    use scribblecap_core::render::{BackgroundImage, render};
    use scribblecap_core::{Background, Document, ElementId, Point, Resource, ResourceId, Shape};
    if json.len() > 16 * 1024 * 1024 {
        return Err("The annotation document is too large to save.".into());
    }
    let mut overlay = Document::from_json(json).map_err(|e| e.to_string())?;
    if overlay.canvas.width != f64::from(source.width())
        || overlay.canvas.height != f64::from(source.height())
        || overlay.background.is_some()
        || !overlay.resources.is_empty()
    {
        return Err("The annotation canvas does not match the loaded image.".into());
    }
    let added = overlay.elements.clone();
    let id = ResourceId("scribblecap-output-background".into());
    overlay.background = Some(Background {
        resource: id.clone(),
        origin: Point::new(0.0, 0.0),
    });
    overlay.resources.push(Resource {
        id: id.clone(),
        media_type: "image/png".into(),
    });
    let background = BackgroundImage::new(&id, source.width(), source.height(), source.pixels())
        .map_err(|e| e.to_string())?;
    let rendered = render(&overlay, Some(background)).map_err(|e| e.to_string())?;
    let preview = RasterImage::new(rendered.width(), rendered.height(), rendered.into_pixels())
        .map_err(|e| e.to_string())?;
    if !build_editable {
        return Ok(Prepared {
            preview,
            editable: None,
        });
    }
    let editable = if let Some(original) = original {
        let mut document = original.document.clone();
        if document.canvas != overlay.canvas {
            return Err(
                "The imported document canvas changed. Reopen the image before saving.".into(),
            );
        }
        let mut occupied: std::collections::HashSet<_> =
            document.elements.iter().map(|e| e.id.clone()).collect();
        let mut mapping = std::collections::HashMap::new();
        for (index, element) in added.iter().enumerate() {
            let mut number = index;
            let target = loop {
                let target = ElementId(format!("scribblecap-addition-{number}"));
                if occupied.insert(target.clone()) {
                    break target;
                }
                number += 1;
            };
            mapping.insert(element.id.clone(), target);
        }
        for mut element in added {
            element.id = mapping[&element.id].clone();
            if let Shape::Text(text) = &mut element.shape
                && let Some(target) = &mut text.attached_to
            {
                *target = mapping
                    .get(target)
                    .ok_or("An added text label has an invalid attachment.")?
                    .clone();
            }
            document.elements.push(element);
        }
        Some(
            EditableDocument::new(document, original.resources.clone())
                .map_err(|e| e.to_string())?,
        )
    } else {
        Some(with_background(&source, overlay, id)?)
    };
    Ok(Prepared { preview, editable })
}

/// An editable document whose background resource is `source` as PNG.
fn with_background(
    source: &RasterImage,
    document: scribblecap_core::Document,
    id: scribblecap_core::ResourceId,
) -> Result<EditableDocument, String> {
    let bytes =
        scribblecap_formats::encode(source, RasterFormat::Png).map_err(|e| e.to_string())?;
    EditableDocument::new(
        document,
        vec![scribblecap_formats::ResourceData { id, bytes }],
    )
    .map_err(|e| e.to_string())
}

/// An editable PNG of an image with no annotations (auto-saved captures, M2-9 rule).
pub(crate) fn editable_png(image: &RasterImage) -> Result<Vec<u8>, String> {
    use scribblecap_core::{Background, Document, Point, Resource, ResourceId, Size};
    let mut document = Document::new(Size {
        width: f64::from(image.width()),
        height: f64::from(image.height()),
    });
    let id = ResourceId("scribblecap-output-background".into());
    document.background = Some(Background {
        resource: id.clone(),
        origin: Point::new(0.0, 0.0),
    });
    document.resources.push(Resource {
        id: id.clone(),
        media_type: "image/png".into(),
    });
    let editable = with_background(image, document, id)?;
    encode(image, RasterFormat::Png, Some(&editable))
}

/// Where Save writes.
#[derive(Debug, PartialEq)]
pub(crate) enum SaveTarget {
    Dialog,
    Existing(PathBuf),
    /// A new file in the capture folder (first Save of a capture).
    NewCapture,
}

pub(crate) fn save_target(
    save_as: bool,
    flat: bool,
    target: Option<&Path>,
    capture: bool,
) -> SaveTarget {
    match target {
        _ if save_as || flat => SaveTarget::Dialog,
        Some(path) => SaveTarget::Existing(path.to_path_buf()),
        None if capture => SaveTarget::NewCapture,
        None => SaveTarget::Dialog,
    }
}

fn format(path: &Path) -> Result<RasterFormat, String> {
    match path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "png" => Ok(RasterFormat::Png),
        "jpg" | "jpeg" => Ok(RasterFormat::Jpeg),
        "webp" => Ok(RasterFormat::WebP),
        "tif" | "tiff" => Ok(RasterFormat::Tiff),
        "bmp" => Ok(RasterFormat::Bmp),
        "gif" => Ok(RasterFormat::Gif),
        "avif" => Ok(RasterFormat::Avif),
        _ => Err("Choose a PNG, JPEG, WebP, AVIF, TIFF, BMP or GIF filename extension.".into()),
    }
}
/// Editable saves must never silently discard annotations in a flat-only container.
pub(crate) fn editable_format(path: &Path) -> Result<RasterFormat, String> {
    match format(path) {
        Ok(format @ (RasterFormat::Png | RasterFormat::Jpeg | RasterFormat::WebP)) => Ok(format),
        _ => {
            Err("Choose PNG, JPEG or WebP to keep annotations editable, or use Export flat.".into())
        }
    }
}
fn encode(
    image: &RasterImage,
    format: RasterFormat,
    editable: Option<&EditableDocument>,
) -> Result<Vec<u8>, String> {
    if let Some(editable) = editable {
        scribblecap_formats::encode_editable(image, format, editable).map_err(|e| format!("This format cannot preserve the editable image. Choose PNG, JPEG or WebP, or use Export flat. {e}"))
    } else {
        scribblecap_formats::encode(image, format).map_err(|e| e.to_string())
    }
}
type FileFilters = &'static [(&'static str, &'static [&'static str])];
const SAVE_FORMATS: FileFilters = &[
    ("PNG image (editable)", &["png"]),
    (
        "JPEG image (editable; transparency becomes white)",
        &["jpg", "jpeg"],
    ),
    ("WebP image (editable)", &["webp"]),
];
const EXPORT_FORMATS: FileFilters = &[
    ("PNG image", &["png"]),
    ("JPEG image", &["jpg", "jpeg"]),
    ("WebP image (smaller, keeps transparency)", &["webp"]),
    ("AVIF image (smallest, keeps transparency)", &["avif"]),
    ("TIFF image", &["tif", "tiff"]),
    ("BMP image", &["bmp"]),
    ("GIF image", &["gif"]),
];

/// `photo.jpg` → `photo.png`: both Save and Export start from a PNG name.
fn suggested_name(name: &str, extension: &str) -> String {
    Path::new(name)
        .with_extension(extension)
        .to_string_lossy()
        .into_owned()
}

/// An export typed without an extension becomes PNG rather than an error.
fn with_default_extension(path: std::path::PathBuf, extension: &str) -> std::path::PathBuf {
    if path.extension().is_some() {
        path
    } else {
        path.with_extension(extension)
    }
}

/// The export filters with the preferred format first, so the dialog opens on it.
fn export_formats(preferred: &str) -> Vec<(&'static str, &'static [&'static str])> {
    let mut formats = EXPORT_FORMATS.to_vec();
    formats.sort_by_key(|(_, extensions)| !extensions.contains(&preferred));
    formats
}

/// Writes a new file without ever replacing one: the bytes go to a temporary
/// file in the same folder, then are linked into place only if `path` is free.
/// Fails with `ErrorKind::AlreadyExists` if something is already there.
pub(crate) fn save_new(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let parent = path
        .parent()
        .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::InvalidInput, "no save folder"))?;
    let mut temporary = tempfile::NamedTempFile::new_in(parent)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        temporary
            .as_file()
            .set_permissions(std::fs::Permissions::from_mode(0o644))?;
    }
    temporary.write_all(bytes)?;
    temporary.as_file().sync_all()?;
    temporary.persist_noclobber(path).map_err(|e| e.error)?;
    Ok(())
}

pub(crate) fn atomic_save(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let parent = path.parent().ok_or("The save folder is unavailable.")?;
    let mut temporary = tempfile::NamedTempFile::new_in(parent)
        .map_err(|e| format!("The save folder could not be written: {e}"))?;
    // NamedTempFile is owner-only (0600) on Unix. Keep a replaced file's
    // permissions; give a new file the usual permissions an editor would.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(path).map_or(0o644, |m| m.permissions().mode() & 0o7777);
        temporary
            .as_file()
            .set_permissions(std::fs::Permissions::from_mode(mode))
            .map_err(|e| format!("The image could not be saved: {e}"))?;
    }
    temporary
        .write_all(bytes)
        .and_then(|()| temporary.as_file().sync_all())
        .map_err(|e| format!("The image could not be saved: {e}"))?;
    temporary
        .persist(path)
        .map_err(|e| format!("The image could not replace the destination: {e}"))?;
    Ok(())
}

#[derive(serde::Deserialize)]
struct CopyMetadata {
    document: String,
}
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct SaveMetadata {
    name: String,
    document: String,
    save_as: bool,
    flat: bool,
}
#[derive(serde::Deserialize)]
struct DragMetadata {
    document: String,
    gesture: u32,
}

#[tauri::command]
pub async fn shell_copy_image(
    app: AppHandle,
    request: tauri::ipc::Request<'_>,
) -> Result<(), String> {
    use tauri_plugin_clipboard_manager::ClipboardExt;
    let (source, CopyMetadata { document }) = crate::pixel_request::decode(&request)?;
    let (width, height) = (source.width(), source.height());
    tauri::async_runtime::spawn_blocking(move || {
        let prepared = prepare(source, &document, None, false)?;
        app.clipboard()
            .write_image(&tauri::image::Image::new_owned(
                prepared.preview.into_pixels(),
                width,
                height,
            ))
            .map_err(|e| format!("The image could not be copied: {e}"))
    })
    .await
    .map_err(|e| format!("Image copying stopped: {e}"))?
}

#[tauri::command]
pub async fn shell_save_image(
    app: AppHandle,
    request: tauri::ipc::Request<'_>,
) -> Result<Option<String>, String> {
    let (
        image,
        SaveMetadata {
            name,
            document,
            save_as,
            flat,
        },
    ) = crate::pixel_request::decode(&request)?;
    tauri::async_runtime::spawn_blocking(move || {
        let (editable, preview, target, capture) = {
            let session = app.state::<crate::shell::ImageSession>();
            let session = session
                .0
                .lock()
                .map_err(|_| "The image session is unavailable.")?;
            (
                session.editable.clone(),
                session.preview.clone(),
                session.target.clone(),
                session.capture_name.is_some(),
            )
        };
        if editable.is_some() && preview.as_ref() != Some(&image) {
            return Err("The imported preview changed. Reopen the image before saving.".into());
        }
        let prepared = prepare(image, &document, editable.as_ref(), !flat)?;
        // The first Save of a capture goes to the capture folder without a dialog;
        // a cancelled folder picker falls back to the Save dialog.
        let decision = save_target(save_as, flat, target.as_deref(), capture);
        let capture_folder = if decision == SaveTarget::NewCapture {
            crate::settings::ensure_capture_folder(&app)?
        } else {
            None
        };
        let extension = if flat {
            app.state::<crate::settings::SettingsState>()
                .0
                .lock()
                .map(|s| s.export_format.extension())
                .unwrap_or("png")
        } else {
            "png"
        };
        let mut target = if let Some(folder) = &capture_folder {
            folder.join("capture.png")
        } else if let SaveTarget::Existing(path) = decision {
            path
        } else {
            let mut dialog = app
                .dialog()
                .file()
                .set_title(if flat {
                    "Export a flat image"
                } else {
                    "Save image as"
                })
                .set_file_name(suggested_name(&name, extension));
            // Save offers editable containers; Export offers each flat format,
            // starting with the one chosen in Settings.
            let filters = if flat {
                export_formats(extension)
            } else {
                SAVE_FORMATS.to_vec()
            };
            for (label, extensions) in filters {
                dialog = dialog.add_filter(label, extensions);
            }
            let Some(selected) = dialog.blocking_save_file() else {
                return Ok(None);
            };
            let selected = selected
                .into_path()
                .map_err(|e| format!("The destination is unavailable: {e}"))?;
            if flat {
                with_default_extension(selected, extension)
            } else {
                with_default_extension(selected, "png")
            }
        };
        let format = if flat {
            format(&target)?
        } else {
            editable_format(&target)?
        };
        let bytes = encode(&prepared.preview, format, prepared.editable.as_ref())?;
        // Export flat always creates a separate file for editable inputs, even when
        // the user chooses the original path in the save dialog.
        if flat && target.exists() {
            let metadata = std::fs::metadata(&target).map_err(|e| e.to_string())?;
            if metadata.len() > 512 * 1024 * 1024 {
                return Err("Choose a new filename for this export.".into());
            }
            let existing = std::fs::read(&target).map_err(|e| e.to_string())?;
            match scribblecap_formats::extract_editable(&existing) {
                Ok(None) => (),
                _ => {
                    return Err(
                        "Export to a different filename to preserve the editable destination."
                            .into(),
                    );
                }
            }
        }
        if let Some(folder) = &capture_folder {
            target = crate::capture::session::save_capture(folder, &bytes, || {
                chrono::Local::now().naive_local()
            })?;
        } else {
            atomic_save(&target, &bytes)?;
        }
        crate::privacy::file_written(&app, &target)?;
        let name = target
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        if !flat {
            app.state::<crate::shell::ImageSession>()
                .0
                .lock()
                .map_err(|_| "The image session is unavailable.")?
                .target = Some(target);
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.set_title(&format!("{name} — ScribbleCap"));
            }
        }
        Ok(Some(name))
    })
    .await
    .map_err(|e| format!("Image saving stopped: {e}"))?
}

/// The editable PNG that a drag-out hands to the other app.
pub(crate) fn drag_png(
    image: RasterImage,
    document: &str,
    imported: Option<&EditableDocument>,
) -> Result<Vec<u8>, String> {
    let prepared = prepare(image, document, imported, true)?;
    encode(
        &prepared.preview,
        RasterFormat::Png,
        prepared.editable.as_ref(),
    )
}

#[tauri::command]
pub async fn shell_drag_image(
    app: AppHandle,
    request: tauri::ipc::Request<'_>,
) -> Result<(), String> {
    let (image, DragMetadata { document, gesture }) = crate::pixel_request::decode(&request)?;
    let worker = app.clone();
    let temporary = tauri::async_runtime::spawn_blocking(move || {
        let session = worker.state::<crate::shell::ImageSession>();
        let session = session
            .0
            .lock()
            .map_err(|_| "The image session is unavailable.")?;
        if session.editable.is_some() && session.preview.as_ref() != Some(&image) {
            return Err(
                "The editable preview changed. Reopen the original before sharing.".to_string(),
            );
        }
        let bytes = drag_png(image, &document, session.editable.as_ref())?;
        let directory = tempfile::Builder::new()
            .prefix("scribblecap-share-")
            .tempdir()
            .map_err(|e| e.to_string())?;
        std::fs::write(directory.path().join("ScribbleCap.png"), bytes)
            .map_err(|e| e.to_string())?;
        Ok::<_, String>(directory)
    })
    .await
    .map_err(|e| format!("Image sharing stopped: {e}"))??;
    let window = app
        .get_webview_window("main")
        .ok_or("The editor window is unavailable.")?;
    let (sender, receiver) = std::sync::mpsc::sync_channel(1);
    let worker = app.clone();
    app.run_on_main_thread(move || {
        if worker.state::<ShareState>().is_cancelled(gesture) {
            let _ = sender.send(Ok(()));
            return;
        }
        let path = temporary.path().join("ScribbleCap.png");
        // Retain recent completed shares for asynchronous destination reads and
        // pin the active share until the native completion callback is released.
        let state = worker.state::<ShareState>();
        let pin = if let Ok(mut files) = state.files.lock() {
            files.retain(temporary)
        } else {
            let _ = sender.send(Err("The share files are unavailable.".into()));
            return;
        };
        let active = Mutex::new(Some(pin));
        let start = || {
            #[cfg(target_os = "linux")]
            {
                crate::output_linux::start(
                    &window.gtk_window().map_err(|e| e.to_string())?,
                    &path,
                    move || {
                        if let Ok(mut pin) = active.lock() {
                            pin.take();
                        }
                    },
                )
            }
            #[cfg(not(target_os = "linux"))]
            {
                drag::start_drag(
                    &window,
                    drag::DragItem::Files(vec![path]),
                    drag::Image::Raw(include_bytes!("../icons/32x32.png").to_vec()),
                    move |_, _| {
                        if let Ok(mut pin) = active.lock() {
                            pin.take();
                        }
                    },
                    drag::Options {
                        mode: drag::DragMode::Copy,
                        ..Default::default()
                    },
                )
                .map_err(|e| e.to_string())
            }
        };
        let _ = sender.send(start());
    })
    .map_err(|e| e.to_string())?;
    tauri::async_runtime::spawn_blocking(move || receiver.recv().map_err(|e| e.to_string())?)
        .await
        .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    #[test]
    fn save_new_refuses_to_overwrite_and_writes_fresh_paths() {
        let directory = tempfile::tempdir().unwrap();
        let existing = directory.path().join("a.png");
        std::fs::write(&existing, b"original").unwrap();
        let error = save_new(&existing, b"new").unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::AlreadyExists);
        assert_eq!(std::fs::read(&existing).unwrap(), b"original");
        let fresh = directory.path().join("b.png");
        save_new(&fresh, b"fresh").unwrap();
        assert_eq!(std::fs::read(&fresh).unwrap(), b"fresh");
    }

    use super::*;
    #[test]
    fn share_cache_keeps_five_newest_and_pins_in_progress_drags() {
        let mut files = ShareFiles::default();
        let active = files.retain(tempfile::tempdir().unwrap());
        let active_path = active.path().to_owned();
        std::fs::write(active_path.join("ScribbleCap.png"), b"active").unwrap();
        let completed = files.retain(tempfile::tempdir().unwrap());
        let completed_path = completed.path().to_owned();
        drop(completed);
        for _ in 0..5 {
            files.retain(tempfile::tempdir().unwrap());
        }
        assert_eq!(files.0.len(), 5);
        assert!(!completed_path.exists());
        assert_eq!(
            std::fs::read(active_path.join("ScribbleCap.png")).unwrap(),
            b"active"
        );
        drop(active);
        assert!(!active_path.exists());
        let newest: Vec<_> = files.0.iter().map(|d| d.path().to_owned()).collect();
        assert!(newest.iter().all(|path| path.exists()));
        files.clear();
        assert!(newest.iter().all(|path| !path.exists()));
    }
    #[test]
    fn native_gesture_ids_survive_webview_reload_and_stale_cancellation() {
        let state = ShareState::default();
        let before_reload = state.begin().unwrap();
        state.cancel(before_reload);
        assert!(state.is_cancelled(before_reload));
        // A new frontend asks the same Rust state for its next gesture.
        let after_reload = state.begin().unwrap();
        assert!(after_reload > before_reload);
        state.cancel(before_reload);
        assert!(!state.is_cancelled(after_reload));
        state.cancel(u32::MAX); // Unissued IDs cannot poison future gestures.
        assert!(!state.is_cancelled(after_reload));
        state.cancel(after_reload);
        assert!(state.is_cancelled(after_reload));
        assert!(state.is_cancelled(0));
    }
    fn annotated_document() -> scribblecap_core::Document {
        use scribblecap_core::{Color, Document, Element, ElementId, Line, Point, Shape, Size};
        let mut document = Document::new(Size::new(8.0, 8.0));
        document.elements.push(Element {
            id: ElementId("el-1".into()),
            shape: Shape::Line(Line {
                start: Point::new(1.0, 4.0),
                end: Point::new(7.0, 4.0),
                color: Color::rgb(255, 0, 0),
                width: 2.0,
            }),
        });
        document
    }
    #[test]
    fn current_annotations_are_rendered_and_saved_with_the_original_background() {
        let source = image(8, 8, vec![255; 8 * 8 * 4]).unwrap();
        let prepared = prepare(
            source.clone(),
            &annotated_document().to_json().unwrap(),
            None,
            true,
        )
        .unwrap();
        assert_ne!(prepared.preview, source);
        let editable = prepared.editable.unwrap();
        assert_eq!(editable.document.elements.len(), 1);
        assert_eq!(
            scribblecap_formats::decode(&editable.resources[0].bytes)
                .unwrap()
                .image,
            source
        );
        let saved = encode(&prepared.preview, RasterFormat::Png, Some(&editable)).unwrap();
        let opened = scribblecap_formats::open(&saved).unwrap();
        assert_eq!(opened.raster.image, prepared.preview);
        assert_eq!(opened.editable, Some(editable));
    }
    #[test]
    fn imported_annotations_and_resources_survive_added_overlays_without_id_collisions() {
        let source = image(8, 8, vec![255; 8 * 8 * 4]).unwrap();
        let original =
            prepare(source, &annotated_document().to_json().unwrap(), None, true).unwrap();
        let mut editable = original.editable.unwrap();
        editable.document.elements[0].id =
            scribblecap_core::ElementId("scribblecap-addition-0".into());
        let additions = annotated_document();
        let combined = prepare(
            original.preview,
            &additions.to_json().unwrap(),
            Some(&editable),
            true,
        )
        .unwrap();
        let combined = combined.editable.unwrap();
        assert_eq!(combined.document.elements.len(), 2);
        assert_eq!(combined.document.elements[0], editable.document.elements[0]);
        assert_ne!(
            combined.document.elements[0].id,
            combined.document.elements[1].id
        );
        assert_eq!(combined.resources, editable.resources);
        combined.document.validate().unwrap();
    }
    #[test]
    fn stale_canvas_requests_are_rejected_and_copy_does_not_build_hidden_resources() {
        let source = image(8, 8, vec![255; 8 * 8 * 4]).unwrap();
        let copied = prepare(
            source.clone(),
            &annotated_document().to_json().unwrap(),
            None,
            false,
        )
        .unwrap();
        assert_ne!(copied.preview, source);
        assert!(copied.editable.is_none());
        let wrong = scribblecap_core::Document::new(scribblecap_core::Size::new(9.0, 8.0));
        assert!(prepare(source, &wrong.to_json().unwrap(), None, true).is_err());
    }
    #[test]
    fn all_flat_formats_save_as_valid_images() {
        let directory = tempfile::tempdir().unwrap();
        let source = image(8, 8, vec![255; 8 * 8 * 4]).unwrap();
        let image = prepare(
            source,
            &annotated_document().to_json().unwrap(),
            None,
            false,
        )
        .unwrap()
        .preview;
        for extension in ["png", "jpg", "webp", "avif", "tiff", "bmp", "gif"] {
            let path = directory.path().join(format!("test.{extension}"));
            atomic_save(
                &path,
                &encode(&image, format(&path).unwrap(), None).unwrap(),
            )
            .unwrap();
            let opened = scribblecap_formats::open(&std::fs::read(&path).unwrap()).unwrap();
            assert_eq!(
                (opened.raster.image.width(), opened.raster.image.height()),
                (8, 8)
            );
            assert_eq!(opened.raster.format, format(&path).unwrap());
            assert!(opened.editable.is_none());
            // Every flat output contains the drawn red line, never just its background.
            let center = &opened.raster.image.pixels()[(4 * 8 + 4) * 4..][..4];
            assert!(
                i16::from(center[0]) - i16::from(center[1]) > 60,
                "{extension}: {center:?}"
            );
            // JPEG and AVIF are lossy.
            if !matches!(extension, "jpg" | "avif") {
                assert_eq!(opened.raster.image, image);
            }
            atomic_save(
                &path,
                &encode(&image, format(&path).unwrap(), None).unwrap(),
            )
            .unwrap();
        }
        assert!(format(Path::new("test.pdf")).is_err());
    }
    #[test]
    fn editable_save_formats_retain_annotations_and_original_pixels() {
        let source = image(8, 8, vec![255; 8 * 8 * 4]).unwrap();
        let prepared = prepare(
            source.clone(),
            &annotated_document().to_json().unwrap(),
            None,
            true,
        )
        .unwrap();
        let editable = prepared.editable.as_ref().unwrap();
        for extension in ["png", "jpg", "jpeg", "WEBP"] {
            let format = editable_format(Path::new(&format!("notes.{extension}"))).unwrap();
            let bytes = encode(&prepared.preview, format, Some(editable)).unwrap();
            let opened = scribblecap_formats::open(&bytes).unwrap();
            assert_eq!(opened.raster.format, format);
            assert_eq!(opened.editable.as_ref(), Some(editable));
            assert_eq!(
                scribblecap_formats::decode(&opened.editable.unwrap().resources[0].bytes)
                    .unwrap()
                    .image,
                source
            );
            if format != RasterFormat::Jpeg {
                assert_eq!(opened.raster.image, prepared.preview);
            }
        }
        for extension in ["tiff", "bmp", "gif", "pdf"] {
            assert!(editable_format(Path::new(&format!("notes.{extension}"))).is_err());
        }
    }
    #[test]
    fn saving_without_annotations_still_preserves_an_editable_background() {
        let source = image(8, 8, vec![255; 8 * 8 * 4]).unwrap();
        let document = scribblecap_core::Document::new(scribblecap_core::Size::new(8., 8.));
        let prepared = prepare(source.clone(), &document.to_json().unwrap(), None, true).unwrap();
        let editable = prepared.editable.unwrap();
        assert!(editable.document.elements.is_empty());
        assert_eq!(
            scribblecap_formats::decode(&editable.resources[0].bytes)
                .unwrap()
                .image,
            source
        );
    }
    #[test]
    fn failed_atomic_save_preserves_an_existing_destination() {
        let directory = tempfile::tempdir().unwrap();
        let target = directory.path().join("destination");
        std::fs::create_dir(&target).unwrap();
        std::fs::write(target.join("precious.txt"), b"keep me").unwrap();
        assert!(atomic_save(&target, b"replacement").is_err());
        assert_eq!(
            std::fs::read(target.join("precious.txt")).unwrap(),
            b"keep me"
        );
    }
    #[test]
    fn editable_payload_survives_save_and_flat_only_formats_are_rejected() {
        let image = image(1, 1, vec![255, 0, 0, 255]).unwrap();
        let editable = EditableDocument::new(
            scribblecap_core::Document::new(scribblecap_core::Size::new(1.0, 1.0)),
            vec![],
        )
        .unwrap();
        for format in [
            RasterFormat::Png,
            RasterFormat::Jpeg,
            RasterFormat::WebP,
            RasterFormat::Avif,
        ] {
            let bytes = encode(&image, format, Some(&editable)).unwrap();
            assert_eq!(
                scribblecap_formats::open(&bytes).unwrap().editable,
                Some(editable.clone())
            );
        }
        assert!(encode(&image, RasterFormat::Tiff, Some(&editable)).is_err());
    }

    #[test]
    fn save_and_export_suggest_a_png_name() {
        assert_eq!(suggested_name("photo.jpg", "png"), "photo.png");
        assert_eq!(
            suggested_name("Clipboard image", "png"),
            "Clipboard image.png"
        );
        assert_eq!(suggested_name("photo.png", "webp"), "photo.webp");
        assert_eq!(export_formats("jpg")[0].0, "JPEG image");
        assert_eq!(export_formats("webp")[0].1, ["webp"]);
        assert_eq!(export_formats("png"), EXPORT_FORMATS.to_vec());
        assert_eq!(
            with_default_extension("/tmp/export".into(), "jpg"),
            Path::new("/tmp/export.jpg")
        );
        let typed = std::path::PathBuf::from("/tmp/export");
        assert_eq!(
            with_default_extension(typed, "png"),
            Path::new("/tmp/export.png")
        );
        let webp = std::path::PathBuf::from("/tmp/export.webp");
        assert_eq!(with_default_extension(webp.clone(), "png"), webp);
        assert_eq!(SAVE_FORMATS[0].1, ["png"]);
        assert_eq!(
            SAVE_FORMATS
                .iter()
                .flat_map(|(_, e)| e.iter().copied())
                .collect::<Vec<_>>(),
            ["png", "jpg", "jpeg", "webp"]
        );
        for extension in EXPORT_FORMATS.iter().flat_map(|(_, e)| e.iter()) {
            assert!(
                format(Path::new(&format!("x.{extension}"))).is_ok(),
                "{extension}"
            );
        }
    }
    #[cfg(unix)]
    #[test]
    fn saving_keeps_or_sets_normal_file_permissions() {
        use std::os::unix::fs::PermissionsExt;
        let directory = tempfile::tempdir().unwrap();
        let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
        let fresh = directory.path().join("new.png");
        atomic_save(&fresh, b"x").unwrap();
        assert_eq!(mode(&fresh), 0o644);
        let existing = directory.path().join("shared.png");
        std::fs::write(&existing, b"old").unwrap();
        std::fs::set_permissions(&existing, std::fs::Permissions::from_mode(0o664)).unwrap();
        atomic_save(&existing, b"new").unwrap();
        assert_eq!(mode(&existing), 0o664);
    }

    #[test]
    fn save_target_for_captures_and_other_images() {
        use std::path::PathBuf;
        let file = PathBuf::from("/c/Screenshot 2026-11-24 18.42.07.png");
        // Auto-save off, first Save of a capture: capture folder, no dialog.
        assert_eq!(
            save_target(false, false, None, true),
            SaveTarget::NewCapture
        );
        // Later Save, or auto-save on (target already written): overwrite it.
        assert_eq!(
            save_target(false, false, Some(&file), true),
            SaveTarget::Existing(file.clone())
        );
        // Save As and Export always ask.
        assert_eq!(save_target(true, false, None, true), SaveTarget::Dialog);
        assert_eq!(
            save_target(true, false, Some(&file), true),
            SaveTarget::Dialog
        );
        assert_eq!(save_target(false, true, None, true), SaveTarget::Dialog);
        // Not a capture, nothing to save back to: ask.
        assert_eq!(save_target(false, false, None, false), SaveTarget::Dialog);
    }

    #[test]
    fn an_unannotated_capture_is_written_as_an_editable_png() {
        let image = RasterImage::new(2, 1, vec![1, 2, 3, 255, 4, 5, 6, 255]).unwrap();
        let bytes = editable_png(&image).unwrap();
        let opened = scribblecap_formats::open(&bytes).unwrap();
        assert!(opened.editable.is_some());
        assert_eq!(opened.raster.image, image);
    }
}
