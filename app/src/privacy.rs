//! Background-only privacy edits and session-only undo resources. Output commands
//! see only the current Session; historical resources never enter saved files.
use scribblecap_core::{
    Background, Point, Resource, ResourceId,
    render::{BackgroundImage, render},
};
use scribblecap_formats::{EditableDocument, RasterFormat, RasterImage, ResourceData};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
    sync::Mutex,
};
use tauri::{
    AppHandle, Manager,
    ipc::{Request, Response},
};

const MAX_HISTORY_BYTES: usize = 512 * 1024 * 1024;
#[derive(Default)]
pub struct PrivacyHistory(Mutex<History>);
#[derive(Default)]
struct History {
    snapshots: BTreeMap<u32, Snapshot>,
    current: u32,
    next: u32,
    /// Files this picture was opened from, saved or exported to in this session,
    /// with the background revision each one holds.
    files: BTreeMap<PathBuf, u32>,
    /// Revisions made by a privacy edit, on the current undo/redo path.
    edits: BTreeSet<u32>,
}
impl History {
    /// Files written before a privacy edit that is still in effect, such as the
    /// unredacted original. Canvas changes and undone edits do not count.
    fn older_copies(&self) -> Vec<String> {
        self.files
            .iter()
            .filter(|(path, revision)| {
                self.edits
                    .iter()
                    .any(|edit| *revision < edit && *edit <= self.current)
                    && path.exists()
            })
            .map(|(path, _)| path.display().to_string())
            .collect()
    }
}
struct Snapshot {
    name: String,
    source: RasterImage,
    editable: Option<EditableDocument>,
}
impl Snapshot {
    fn weight(&self) -> usize {
        self.source.pixels().len()
            + self.editable.as_ref().map_or(0, |e| {
                e.resources.iter().map(|r| r.bytes.len()).sum::<usize>()
            })
    }
    fn session(&self) -> crate::shell::Session {
        crate::shell::Session {
            editable: self.editable.clone(),
            preview: self.editable.as_ref().map(|_| self.source.clone()),
            target: None,
            capture_name: None,
        }
    }
    fn packet(&self, revision: u32) -> Result<Vec<u8>, String> {
        let mut out = revision.to_le_bytes().to_vec();
        out.extend(crate::shell::loaded_packet(
            &self.name,
            self.source.clone(),
            self.editable.is_some(),
        )?);
        Ok(out)
    }
}
pub fn reset(app: &AppHandle) -> Result<(), String> {
    *app.state::<PrivacyHistory>()
        .0
        .lock()
        .map_err(|_| "Privacy history is unavailable")? = History::default();
    Ok(())
}
/// Note that `path` now holds the current background.
pub(crate) fn file_written(app: &AppHandle, path: &Path) -> Result<(), String> {
    let history = app.state::<PrivacyHistory>();
    let mut history = history
        .0
        .lock()
        .map_err(|_| "Privacy history is unavailable")?;
    let current = history.current;
    history.files.insert(path.to_path_buf(), current);
    Ok(())
}
/// Full paths of files that still show what a privacy edit removed.
#[tauri::command]
pub fn shell_older_copies(app: AppHandle) -> Result<Vec<String>, String> {
    Ok(app
        .state::<PrivacyHistory>()
        .0
        .lock()
        .map_err(|_| "Privacy history is unavailable")?
        .older_copies())
}
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct Metadata {
    name: String,
    rect: [u32; 4],
    operation: String,
    current_revision: u32,
}

#[tauri::command]
pub async fn shell_privacy_image(app: AppHandle, request: Request<'_>) -> Result<Response, String> {
    let (source, metadata): (_, Metadata) = crate::pixel_request::decode(&request)?;
    tauri::async_runtime::spawn_blocking(move || {
        let history = app.state::<PrivacyHistory>();
        let mut history = history
            .0
            .lock()
            .map_err(|_| "Privacy history is unavailable")?;
        let state = app.state::<crate::shell::ImageSession>();
        let mut session = state.0.lock().map_err(|_| "Image state is unavailable")?;
        apply(&mut history, &mut session, source, metadata).map(Response::new)
    })
    .await
    .map_err(|e| format!("Privacy editing stopped: {e}"))?
}
#[tauri::command]
pub async fn shell_restore_privacy(app: AppHandle, revision: u32) -> Result<Response, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let history = app.state::<PrivacyHistory>();
        let mut history = history
            .0
            .lock()
            .map_err(|_| "Privacy history is unavailable")?;
        let state = app.state::<crate::shell::ImageSession>();
        let mut session = state.0.lock().map_err(|_| "Image state is unavailable")?;
        restore(&mut history, &mut session, revision).map(Response::new)
    })
    .await
    .map_err(|e| format!("Privacy history stopped: {e}"))?
}
fn restore(
    history: &mut History,
    session: &mut crate::shell::Session,
    revision: u32,
) -> Result<Vec<u8>, String> {
    let snapshot = history
        .snapshots
        .get(&revision)
        .ok_or("That background revision is unavailable")?;
    let packet = snapshot.packet(revision)?;
    *session = snapshot.session();
    history.current = revision;
    Ok(packet)
}
fn apply(
    history: &mut History,
    session: &mut crate::shell::Session,
    source: RasterImage,
    metadata: Metadata,
) -> Result<Vec<u8>, String> {
    apply_with_budget(history, session, source, metadata, MAX_HISTORY_BYTES)
}

fn apply_with_budget(
    history: &mut History,
    session: &mut crate::shell::Session,
    source: RasterImage,
    metadata: Metadata,
    budget: usize,
) -> Result<Vec<u8>, String> {
    if history.current != metadata.current_revision
        || session.editable.is_some() && session.preview.as_ref() != Some(&source)
        || history
            .snapshots
            .get(&history.current)
            .is_some_and(|s| s.source != source)
    {
        return Err("The background changed. Retry the privacy edit on the current image.".into());
    }
    let operation = match metadata.operation.as_str() {
        "redact" => scribblecap_core::privacy::PrivacyOperation::Redact,
        "pixelate" => scribblecap_core::privacy::PrivacyOperation::Pixelate { block: 12 },
        _ => return Err("Unknown privacy operation".into()),
    };
    let (background, mut imported) = if let Some(editable) = &session.editable {
        let mut document = editable.document.clone();
        document.elements.clear();
        let raster = match &document.background {
            Some(bg) => Some(
                scribblecap_formats::decode(
                    &editable
                        .resources
                        .iter()
                        .find(|r| r.id == bg.resource)
                        .ok_or("Missing background resource")?
                        .bytes,
                )
                .map_err(|e| e.to_string())?
                .image,
            ),
            None => None,
        };
        let bg = match (&document.background, &raster) {
            (Some(bg), Some(raster)) => Some(
                BackgroundImage::new(
                    &bg.resource,
                    raster.width(),
                    raster.height(),
                    raster.pixels(),
                )
                .map_err(|e| e.to_string())?,
            ),
            _ => None,
        };
        let rendered = render(&document, bg).map_err(|e| e.to_string())?;
        (
            RasterImage::new(rendered.width(), rendered.height(), rendered.into_pixels())
                .map_err(|e| e.to_string())?,
            Some(editable.document.clone()),
        )
    } else {
        (source.clone(), None)
    };
    let clean = scribblecap_core::privacy::apply(
        background.width(),
        background.height(),
        background.pixels(),
        metadata.rect,
        operation,
    )
    .map_err(|e| e.to_string())?;
    let clean =
        RasterImage::new(clean.width, clean.height, clean.pixels).map_err(|e| e.to_string())?;
    let (preview, editable) = if let Some(document) = &mut imported {
        let id = ResourceId("scribblecap-private-background".into());
        // Normalize the background onto the canvas and drop unused resources;
        // no old or off-canvas source pixels are carried into the current save.
        document.background = Some(Background {
            resource: id.clone(),
            origin: Point::new(0.0, 0.0),
        });
        document.resources = vec![Resource {
            id: id.clone(),
            media_type: "image/png".into(),
        }];
        let bytes =
            scribblecap_formats::encode(&clean, RasterFormat::Png).map_err(|e| e.to_string())?;
        let rendered = render(
            document,
            Some(
                BackgroundImage::new(&id, clean.width(), clean.height(), clean.pixels())
                    .map_err(|e| e.to_string())?,
            ),
        )
        .map_err(|e| e.to_string())?;
        let preview = RasterImage::new(rendered.width(), rendered.height(), rendered.into_pixels())
            .map_err(|e| e.to_string())?;
        let editable = EditableDocument::new(document.clone(), vec![ResourceData { id, bytes }])
            .map_err(|e| e.to_string())?;
        (preview, Some(editable))
    } else {
        (clean, None)
    };
    let snapshot = Snapshot {
        name: metadata.name.clone(),
        source: preview,
        editable,
    };
    let packet = record(history, session, source, metadata.name, snapshot, budget)?;
    history.edits.insert(history.current);
    Ok(packet)
}

fn record(
    history: &mut History,
    session: &mut crate::shell::Session,
    source: RasterImage,
    name: String,
    snapshot: Snapshot,
    budget: usize,
) -> Result<Vec<u8>, String> {
    let revision = history
        .next
        .checked_add(1)
        .ok_or("Background revision limit reached")?;
    let baseline_weight = if history.snapshots.is_empty() {
        source.pixels().len()
            + session.editable.as_ref().map_or(0, |e| {
                e.resources.iter().map(|r| r.bytes.len()).sum::<usize>()
            })
    } else {
        0
    };
    let bytes = history
        .snapshots
        .values()
        .map(Snapshot::weight)
        .sum::<usize>()
        + baseline_weight
        + snapshot.weight();
    if bytes > budget {
        return Err("Background undo history reached its 512 MiB resource limit. Save the current image, then reopen the saved file to clear session history and continue editing.".into());
    }
    let packet = snapshot.packet(revision)?;
    if history.snapshots.is_empty() {
        history.snapshots.insert(
            0,
            Snapshot {
                name,
                source,
                editable: session.editable.clone(),
            },
        );
    }
    *session = snapshot.session();
    history.snapshots.insert(revision, snapshot);
    // A new revision replaces the redo path, so its edits are no longer in effect.
    let base = history.current;
    history.edits.retain(|edit| *edit <= base);
    history.current = revision;
    history.next = revision;
    Ok(packet)
}

/// Canvas edits share privacy's revision store; the core document keeps the matching token.
pub(crate) fn transform_canvas(
    app: &AppHandle,
    source: RasterImage,
    name: String,
    current_revision: u32,
    document: &str,
    request: scribblecap_core::canvas_document::CanvasRequest,
) -> Result<Vec<u8>, String> {
    let history = app.state::<PrivacyHistory>();
    let mut history = history
        .0
        .lock()
        .map_err(|_| "Background history is unavailable")?;
    let state = app.state::<crate::shell::ImageSession>();
    let mut session = state.0.lock().map_err(|_| "Image state is unavailable")?;
    canvas_edit(
        &mut history,
        &mut session,
        source,
        name,
        current_revision,
        document,
        request,
        MAX_HISTORY_BYTES,
    )
}
#[allow(clippy::too_many_arguments)]
fn canvas_edit(
    history: &mut History,
    session: &mut crate::shell::Session,
    source: RasterImage,
    name: String,
    current_revision: u32,
    document: &str,
    request: scribblecap_core::canvas_document::CanvasRequest,
    budget: usize,
) -> Result<Vec<u8>, String> {
    if session.editable.is_some() {
        return Err("Canvas transforms on imported editable files are not supported yet.".into());
    }
    if history.current != current_revision
        || history
            .snapshots
            .get(&history.current)
            .is_some_and(|s| s.source != source)
    {
        return Err("The background changed. Retry the transform on the current image.".into());
    }
    let document = scribblecap_core::Document::from_json(document).map_err(|e| e.to_string())?;
    if document.canvas.width != f64::from(source.width())
        || document.canvas.height != f64::from(source.height())
        || document.background.is_some()
        || !document.resources.is_empty()
    {
        return Err("The annotation canvas does not match the image.".into());
    }
    let result = scribblecap_core::canvas_document::transform_document(
        &document,
        request.operation(),
        request.delete_hidden,
    )
    .map_err(|e| e.to_string())?;
    let next = scribblecap_core::canvas::transform(
        source.width(),
        source.height(),
        source.pixels(),
        request.operation(),
    )
    .map_err(|e| e.to_string())?;
    let next = RasterImage::new(next.width, next.height, next.pixels).map_err(|e| e.to_string())?;
    if next == source && result.document == document {
        return Snapshot {
            name,
            source,
            editable: None,
        }
        .packet(current_revision);
    }
    record(
        history,
        session,
        source,
        name.clone(),
        Snapshot {
            name,
            source: next,
            editable: None,
        },
        budget,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use scribblecap_core::{Color, Document, Element, ElementId, Line, Shape, Size};
    fn metadata(revision: u32, operation: &str) -> Metadata {
        Metadata {
            name: "secret.png".into(),
            rect: [0, 0, 2, 1],
            operation: operation.into(),
            current_revision: revision,
        }
    }
    fn source() -> RasterImage {
        RasterImage::new(2, 1, vec![17, 31, 73, 255, 19, 37, 79, 255]).unwrap()
    }
    #[test]
    fn imported_annotations_survive_and_only_current_background_is_embedded_in_saves() {
        let mut doc = Document::new(Size::new(2.0, 1.0));
        doc.elements.push(Element {
            id: ElementId::from("line"),
            shape: Shape::Line(Line {
                start: Point::new(0.0, 0.0),
                end: Point::new(2.0, 0.0),
                width: 1.0,
                color: Color::rgb(220, 0, 0),
            }),
        });
        let prepared =
            crate::output::prepare(source(), &doc.to_json().unwrap(), None, true).unwrap();
        let original = prepared.editable.clone().unwrap();
        let mut session = crate::shell::Session {
            editable: prepared.editable,
            preview: Some(prepared.preview.clone()),
            target: Some("old.png".into()),
            capture_name: None,
        };
        let mut history = History::default();
        apply(
            &mut history,
            &mut session,
            prepared.preview,
            metadata(0, "redact"),
        )
        .unwrap();
        assert!(session.target.is_none());
        let current = session.editable.as_ref().unwrap();
        assert_eq!(current.document.elements, original.document.elements);
        assert_eq!(history.snapshots.len(), 2);
        let clean = scribblecap_formats::decode(&current.resources[0].bytes)
            .unwrap()
            .image;
        assert_eq!(clean.pixels(), &[0, 0, 0, 255, 0, 0, 0, 255]);
        let overlay = Document::new(Size::new(2.0, 1.0)).to_json().unwrap();
        let output = crate::output::prepare(
            session.preview.clone().unwrap(),
            &overlay,
            session.editable.as_ref(),
            true,
        )
        .unwrap();
        let bytes = scribblecap_formats::encode_editable(
            &output.preview,
            RasterFormat::Png,
            &output.editable.unwrap(),
        )
        .unwrap();
        let saved = scribblecap_formats::extract_editable(&bytes)
            .unwrap()
            .unwrap();
        assert_eq!(saved.resources.len(), 1);
        assert_eq!(saved.document.elements, original.document.elements);
        assert_eq!(
            scribblecap_formats::decode(&saved.resources[0].bytes)
                .unwrap()
                .image
                .pixels(),
            clean.pixels()
        );
        restore(&mut history, &mut session, 0).unwrap();
        assert_eq!(
            session.editable.as_ref().unwrap().resources,
            original.resources
        );
        restore(&mut history, &mut session, 1).unwrap();
        assert_eq!(
            scribblecap_formats::decode(&session.editable.as_ref().unwrap().resources[0].bytes)
                .unwrap()
                .image
                .pixels(),
            clean.pixels()
        );
    }
    #[test]
    fn background_undo_redo_and_branching_use_distinct_revisions() {
        let mut history = History::default();
        let mut session = crate::shell::Session::default();
        apply(&mut history, &mut session, source(), metadata(0, "redact")).unwrap();
        assert_eq!(history.current, 1);
        restore(&mut history, &mut session, 0).unwrap();
        apply(
            &mut history,
            &mut session,
            source(),
            metadata(0, "pixelate"),
        )
        .unwrap();
        assert_eq!(history.current, 2);
        assert_ne!(history.snapshots[&2].source, history.snapshots[&1].source);
        let packet = restore(&mut history, &mut session, 2).unwrap();
        assert_eq!(&packet[..4], &2_u32.to_le_bytes());
    }
    #[test]
    fn privacy_edits_and_undo_make_a_capture_save_ask_for_a_destination() {
        use crate::output::{SaveTarget, save_target};
        let saved = |session: &crate::shell::Session| {
            save_target(
                false,
                false,
                session.target.as_deref(),
                session.capture_name.is_some(),
            )
        };
        let mut history = History::default();
        // An auto-saved capture: Save would overwrite its file in place.
        let mut session = crate::shell::Session {
            preview: Some(source()),
            target: Some("/c/Screenshot 2026-11-25 10.00.00.png".into()),
            capture_name: Some("Screenshot 2026-11-25 10.00.00".into()),
            ..Default::default()
        };
        assert!(matches!(saved(&session), SaveTarget::Existing(_)));
        apply(&mut history, &mut session, source(), metadata(0, "redact")).unwrap();
        assert_eq!(saved(&session), SaveTarget::Dialog);
        // Undo back to the original pixels must not resume silent capture saves either.
        restore(&mut history, &mut session, 0).unwrap();
        assert_eq!(saved(&session), SaveTarget::Dialog);
        restore(&mut history, &mut session, 1).unwrap();
        assert_eq!(saved(&session), SaveTarget::Dialog);
    }
    #[test]
    fn exhausted_history_budget_rejects_without_discarding_undo_or_current_pixels() {
        let mut history = History::default();
        let mut session = crate::shell::Session::default();
        apply(&mut history, &mut session, source(), metadata(0, "redact")).unwrap();
        let current = history.snapshots[&1].source.clone();
        let before = history.snapshots.len();
        let error = apply_with_budget(
            &mut history,
            &mut session,
            current,
            metadata(1, "pixelate"),
            1,
        )
        .unwrap_err();
        assert!(error.contains("Save the current image, then reopen the saved file"));
        assert_eq!(history.current, 1);
        assert_eq!(history.snapshots.len(), before);
        restore(&mut history, &mut session, 0).unwrap();
        assert_eq!(history.snapshots[&0].source, source());
    }

    #[test]
    fn invalid_request_and_invalid_restore_preserve_session_and_history() {
        let mut history = History::default();
        let mut session = crate::shell::Session {
            target: Some("keep.png".into()),
            ..Default::default()
        };
        let mut bad = metadata(0, "redact");
        bad.rect[2] = 3;
        assert!(apply(&mut history, &mut session, source(), bad).is_err());
        assert!(history.snapshots.is_empty());
        assert!(restore(&mut history, &mut session, 99).is_err());
        assert_eq!(
            session.target.unwrap(),
            std::path::PathBuf::from("keep.png")
        );
    }
    fn canvas_request(
        op: &str,
        w: u32,
        h: u32,
    ) -> scribblecap_core::canvas_document::CanvasRequest {
        serde_json::from_value(
            serde_json::json!({"operation":op,"outputWidth":w,"outputHeight":h,"x":0,"y":0}),
        )
        .unwrap()
    }
    #[test]
    fn canvas_and_privacy_revisions_restore_exact_pixels_and_save_only_current_resources() {
        let mut history = History::default();
        let mut session = crate::shell::Session {
            target: Some("old.png".into()),
            ..Default::default()
        };
        let mut doc = Document::new(Size::new(2., 1.));
        doc.elements.push(Element {
            id: ElementId::from("line"),
            shape: Shape::Line(Line {
                start: Point::new(0., 0.),
                end: Point::new(2., 1.),
                width: 0.25,
                color: Color::rgb(220, 0, 0),
            }),
        });
        let request = canvas_request("clockwise", 1, 2);
        canvas_edit(
            &mut history,
            &mut session,
            source(),
            "test.png".into(),
            0,
            &doc.to_json().unwrap(),
            request,
            MAX_HISTORY_BYTES,
        )
        .unwrap();
        let turned = history.snapshots[&1].source.clone();
        assert_eq!((turned.width(), turned.height()), (1, 2));
        assert!(session.target.is_none());
        let mut private = metadata(1, "redact");
        private.rect = [0, 0, 1, 1];
        apply(&mut history, &mut session, turned.clone(), private).unwrap();
        let clean = history.snapshots[&2].source.clone();
        for (revision, expected) in [(0, source()), (1, turned), (2, clean.clone())] {
            restore(&mut history, &mut session, revision).unwrap();
            assert_eq!(history.snapshots[&history.current].source, expected);
        }
        let transformed =
            scribblecap_core::canvas_document::transform_document(&doc, request.operation(), false)
                .unwrap()
                .document;
        let output =
            crate::output::prepare(clean.clone(), &transformed.to_json().unwrap(), None, true)
                .unwrap();
        let bytes = scribblecap_formats::encode_editable(
            &output.preview,
            RasterFormat::Png,
            &output.editable.unwrap(),
        )
        .unwrap();
        assert_eq!(
            scribblecap_formats::decode(&bytes).unwrap().image,
            output.preview
        );
        let reopened = scribblecap_formats::extract_editable(&bytes)
            .unwrap()
            .unwrap();
        assert_eq!(reopened.document.elements, transformed.elements);
        assert_eq!(reopened.resources.len(), 1);
        assert_eq!(
            scribblecap_formats::decode(&reopened.resources[0].bytes)
                .unwrap()
                .image,
            clean
        );
    }
    #[test]
    fn canvas_rejects_stale_imported_and_over_budget_without_publishing_and_identity_is_noop() {
        let mut history = History::default();
        let mut session = crate::shell::Session {
            target: Some("keep.png".into()),
            ..Default::default()
        };
        let doc = Document::new(Size::new(2., 1.)).to_json().unwrap();
        canvas_edit(
            &mut history,
            &mut session,
            source(),
            "test.png".into(),
            0,
            &doc,
            canvas_request("resize", 2, 1),
            MAX_HISTORY_BYTES,
        )
        .unwrap();
        assert!(history.snapshots.is_empty());
        assert!(session.target.is_some());
        for (revision, budget) in [(1, MAX_HISTORY_BYTES), (0, 1)] {
            assert!(
                canvas_edit(
                    &mut history,
                    &mut session,
                    source(),
                    "test.png".into(),
                    revision,
                    &doc,
                    canvas_request("clockwise", 1, 2),
                    budget
                )
                .is_err()
            );
            assert!(history.snapshots.is_empty());
            assert!(session.target.is_some());
        }
        session.editable =
            Some(EditableDocument::new(Document::from_json(&doc).unwrap(), vec![]).unwrap());
        assert!(
            canvas_edit(
                &mut history,
                &mut session,
                source(),
                "test.png".into(),
                0,
                &doc,
                canvas_request("clockwise", 1, 2),
                MAX_HISTORY_BYTES
            )
            .unwrap_err()
            .contains("imported editable")
        );
        assert!(history.snapshots.is_empty());
    }

    #[test]
    fn older_copies_follow_the_background_each_file_holds() {
        let directory = tempfile::tempdir().unwrap();
        let original = directory.path().join("capture.png");
        let clean = directory.path().join("clean.png");
        std::fs::write(&original, b"original").unwrap();
        std::fs::write(&clean, b"clean").unwrap();
        let mut history = History::default();
        let mut session = crate::shell::Session::default();
        history.files.insert(original.clone(), 0);
        assert!(history.older_copies().is_empty());
        apply(&mut history, &mut session, source(), metadata(0, "redact")).unwrap();
        history.files.insert(clean.clone(), history.current);
        assert_eq!(history.older_copies(), [original.display().to_string()]);
        // Saving over the original replaces what it held.
        history.files.insert(original.clone(), history.current);
        assert!(history.older_copies().is_empty());
        // A second redaction makes both saved files older copies; deleted files are dropped.
        let current = history.snapshots[&1].source.clone();
        apply(&mut history, &mut session, current, metadata(1, "redact")).unwrap();
        std::fs::remove_file(&clean).unwrap();
        assert_eq!(history.older_copies(), [original.display().to_string()]);
    }
    #[test]
    fn undo_keeps_naming_files_that_predate_a_privacy_edit_still_in_effect() {
        let directory = tempfile::tempdir().unwrap();
        let original = directory.path().join("capture.png");
        let clean = directory.path().join("clean.png");
        std::fs::write(&original, b"original").unwrap();
        std::fs::write(&clean, b"clean").unwrap();
        let listed = |history: &History| history.older_copies();
        let original_only = [original.display().to_string()];
        let mut history = History::default();
        let mut session = crate::shell::Session::default();
        history.files.insert(original.clone(), 0);
        apply(&mut history, &mut session, source(), metadata(0, "redact")).unwrap();
        history.files.insert(clean.clone(), 1);
        let first = history.snapshots[&1].source.clone();
        apply(&mut history, &mut session, first, metadata(1, "redact")).unwrap();
        assert_eq!(listed(&history).len(), 2);
        // Undoing the second edit: the original still shows what the first one hid.
        restore(&mut history, &mut session, 1).unwrap();
        assert_eq!(listed(&history), original_only);
        // Nothing is hidden any more, so the cleaned file is not an older copy either.
        restore(&mut history, &mut session, 0).unwrap();
        assert!(listed(&history).is_empty());
        restore(&mut history, &mut session, 1).unwrap();
        assert_eq!(listed(&history), original_only);
    }
    #[test]
    fn a_canvas_change_alone_makes_no_older_copies() {
        let directory = tempfile::tempdir().unwrap();
        let original = directory.path().join("capture.png");
        std::fs::write(&original, b"original").unwrap();
        let mut history = History::default();
        let mut session = crate::shell::Session::default();
        history.files.insert(original, 0);
        // An undone redaction followed by a canvas change hides nothing.
        apply(&mut history, &mut session, source(), metadata(0, "redact")).unwrap();
        restore(&mut history, &mut session, 0).unwrap();
        let cropped = Snapshot {
            name: "secret.png".into(),
            source: source(),
            editable: None,
        };
        record(
            &mut history,
            &mut session,
            source(),
            "secret.png".into(),
            cropped,
            MAX_HISTORY_BYTES,
        )
        .unwrap();
        assert!(history.older_copies().is_empty());
    }
    /// Same picture outside `SECRET`; different pixels inside it.
    const SECRET: [u32; 4] = [16, 8, 48, 24];
    fn picture(secret: u8) -> RasterImage {
        let mut pixels = Vec::new();
        for y in 0..64_u32 {
            for x in 0..96_u32 {
                let hidden = (SECRET[0]..SECRET[0] + SECRET[2]).contains(&x)
                    && (SECRET[1]..SECRET[1] + SECRET[3]).contains(&y);
                if hidden {
                    let v = (x * 31 + y * 17) as u8 ^ secret;
                    pixels.extend([v, v.wrapping_mul(3), secret, 255 - secret / 2]);
                } else {
                    pixels.extend([(x * 2) as u8, (y * 3) as u8, 90, 255]);
                }
            }
        }
        RasterImage::new(96, 64, pixels).unwrap()
    }
    fn annotations() -> String {
        let mut doc = Document::new(Size::new(96.0, 64.0));
        doc.elements.push(Element {
            id: ElementId::from("line"),
            shape: Shape::Line(Line {
                start: Point::new(2.0, 2.0),
                end: Point::new(90.0, 60.0),
                width: 3.0,
                color: Color::rgb(220, 0, 0),
            }),
        });
        doc.to_json().unwrap()
    }
    /// Redact (or pixelate), undo, redo, then make every kind of output.
    fn outputs(secret: u8, operation: &str, imported: bool) -> Vec<(String, Vec<u8>)> {
        let mut history = History::default();
        let mut session = crate::shell::Session::default();
        let mut source = picture(secret);
        if imported {
            let first = crate::output::prepare(source, &annotations(), None, true).unwrap();
            let bytes = scribblecap_formats::encode_editable(
                &first.preview,
                RasterFormat::Png,
                &first.editable.unwrap(),
            )
            .unwrap();
            let opened = scribblecap_formats::open(&bytes).unwrap();
            source = opened.raster.image;
            session.preview = Some(source.clone());
            session.editable = opened.editable;
        }
        let edit = Metadata {
            name: "secret.png".into(),
            rect: SECRET,
            operation: operation.into(),
            current_revision: 0,
        };
        apply(&mut history, &mut session, source, edit).unwrap();
        restore(&mut history, &mut session, 0).unwrap();
        restore(&mut history, &mut session, 1).unwrap();
        let shown = history.snapshots[&1].source.clone();
        let dragged =
            crate::output::drag_png(shown.clone(), &annotations(), session.editable.as_ref())
                .unwrap();
        let output =
            crate::output::prepare(shown, &annotations(), session.editable.as_ref(), true).unwrap();
        let editable = output.editable.unwrap();
        let mut files = vec![
            ("clipboard".into(), output.preview.pixels().to_vec()),
            ("drag-out".into(), dragged),
        ];
        for format in [RasterFormat::Png, RasterFormat::Jpeg, RasterFormat::WebP] {
            files.push((
                format!("editable {format:?}"),
                scribblecap_formats::encode_editable(&output.preview, format, &editable).unwrap(),
            ));
        }
        for format in [
            RasterFormat::Png,
            RasterFormat::Jpeg,
            RasterFormat::WebP,
            RasterFormat::Avif,
            RasterFormat::Tiff,
            RasterFormat::Bmp,
            RasterFormat::Gif,
        ] {
            files.push((
                format!("flat {format:?}"),
                scribblecap_formats::encode(&output.preview, format).unwrap(),
            ));
        }
        files
    }
    /// If the hidden pixels change and no output byte does, no output can reveal them.
    #[test]
    fn redacted_pixels_never_influence_any_output() {
        for imported in [false, true] {
            let first = outputs(7, "redact", imported);
            let second = outputs(200, "redact", imported);
            for ((name, a), (_, b)) in first.iter().zip(&second) {
                assert!(
                    a == b,
                    "{name} (imported: {imported}) depends on redacted pixels"
                );
            }
        }
    }
}
