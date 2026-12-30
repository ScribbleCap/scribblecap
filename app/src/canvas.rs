//! Bounded binary canvas edits; imported editable files remain guarded.
use scribblecap_core::canvas_document::CanvasRequest;
use tauri::{AppHandle, ipc::Response};
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct Metadata {
    name: String,
    document: String,
    current_revision: u32,
    #[serde(flatten)]
    transform: CanvasRequest,
}
#[tauri::command]
pub async fn shell_transform_image(
    app: AppHandle,
    request: tauri::ipc::Request<'_>,
) -> Result<Response, String> {
    let (source, metadata): (_, Metadata) = crate::pixel_request::decode(&request)?;
    tauri::async_runtime::spawn_blocking(move || {
        crate::privacy::transform_canvas(
            &app,
            source,
            metadata.name,
            metadata.current_revision,
            &metadata.document,
            metadata.transform,
        )
        .map(Response::new)
    })
    .await
    .map_err(|e| format!("Canvas transform stopped: {e}"))?
}
