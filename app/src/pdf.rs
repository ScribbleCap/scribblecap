//! Lazy PDF pages; document bytes stay native and no UI-supplied path is opened.
use scribblecap_pdf::{PageInfo, Renderer};
use std::{
    path::PathBuf,
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicU64, Ordering},
    },
};
use tauri::{AppHandle, Manager, ipc::Response};

#[derive(Clone)]
pub(crate) struct PdfInput {
    bytes: Arc<Vec<u8>>,
    info: Info,
}
#[derive(Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Info {
    token: u64,
    name: String,
    pages: Vec<PageInfo>,
    page: u16,
}
#[derive(Default)]
pub struct PdfState(pub(crate) Mutex<Option<PdfInput>>);
static RENDERER: OnceLock<Result<Renderer, String>> = OnceLock::new();
static NEXT: AtomicU64 = AtomicU64::new(1);
fn renderer(app: &AppHandle) -> Result<&'static Renderer, String> {
    RENDERER
        .get_or_init(|| {
            let library = if cfg!(target_os = "macos") {
                "lib/libpdfium.dylib"
            } else if cfg!(target_os = "windows") {
                "bin/pdfium.dll"
            } else {
                "lib/libpdfium.so"
            };
            let path = if let Some(path) = std::env::var_os("SCRIBBLECAP_PDFIUM_PATH") {
                PathBuf::from(path)
            } else {
                let bundled = app
                    .path()
                    .resource_dir()
                    .map_err(|e| e.to_string())?
                    .join("pdfium")
                    .join(library);
                if cfg!(debug_assertions) && !bundled.exists() {
                    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                        .join("pdfium")
                        .join(library)
                } else {
                    bundled
                }
            };
            if !path.is_absolute() {
                return Err("SCRIBBLECAP_PDFIUM_PATH must be an absolute library path.".into());
            }
            Renderer::bind(&path)
        })
        .as_ref()
        .map_err(Clone::clone)
}
pub(crate) fn open(
    app: &AppHandle,
    bytes: Vec<u8>,
    name: String,
) -> Result<(PdfInput, scribblecap_formats::RasterImage), String> {
    let renderer = renderer(app)?;
    let pages = renderer.pages(&bytes)?;
    let width = (pages[0].width * 2.).clamp(1., 4096.) as u32;
    let image = renderer.render(&bytes, 0, width)?;
    Ok((
        PdfInput {
            bytes: Arc::new(bytes),
            info: Info {
                token: NEXT.fetch_add(1, Ordering::Relaxed),
                name,
                pages,
                page: 0,
            },
        },
        image,
    ))
}
#[tauri::command]
pub fn shell_pdf_info(app: AppHandle) -> Result<Option<Info>, String> {
    app.state::<PdfState>()
        .0
        .lock()
        .map(|state| state.as_ref().map(|input| input.info.clone()))
        .map_err(|_| "PDF session is unavailable.".into())
}
#[tauri::command]
pub async fn shell_pdf_page(
    app: AppHandle,
    token: u64,
    page: u16,
    thumbnail: bool,
) -> Result<Response, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let input = app
            .state::<PdfState>()
            .0
            .lock()
            .map_err(|_| "PDF session is unavailable.")?
            .clone()
            .ok_or("No PDF is open.")?;
        if input.info.token != token {
            return Err("This PDF is no longer open.".into());
        }
        let info = input
            .info
            .pages
            .get(usize::from(page))
            .ok_or("The PDF page does not exist.")?;
        let width = if thumbnail {
            144
        } else {
            (info.width * 2.).clamp(1., 4096.) as u32
        };
        let image = renderer(&app)?.render(&input.bytes, page, width)?;
        let state = app.state::<PdfState>();
        let mut state = state.0.lock().map_err(|_| "PDF session is unavailable.")?;
        let current = state
            .as_mut()
            .filter(|state| state.info.token == token)
            .ok_or("This PDF is no longer open.")?;
        if !thumbnail {
            crate::privacy::reset(&app)?;
            *app.state::<crate::shell::ImageSession>()
                .0
                .lock()
                .map_err(|_| "Image session is unavailable.")? = crate::shell::Session {
                preview: Some(image.clone()),
                ..Default::default()
            };
            current.info.page = page;
        }
        Ok(Response::new(crate::shell::packet(
            &input.info.name,
            image,
        )?))
    })
    .await
    .map_err(|e| e.to_string())?
}
