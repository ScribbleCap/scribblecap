//! Native image input. No arbitrary filesystem commands are exposed to the UI.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use scribblecap_formats::{EditableDocument, RasterImage};
use tauri::{AppHandle, Manager, ipc::Response};
use tauri_plugin_clipboard_manager::ClipboardExt;
use tauri_plugin_dialog::DialogExt;

const MAX_FILE_BYTES: u64 = 512 * 1024 * 1024;
const MAX_IMAGE_BYTES: usize = 256 * 1024 * 1024;

fn read_limited(reader: impl Read, limit: u64) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    reader
        .take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("The image file could not be read: {e}"))?;
    if bytes.len() as u64 > limit {
        return Err("This image file is too large to open (maximum 512 MiB).".into());
    }
    Ok(bytes)
}

pub(crate) fn packet(name: &str, image: RasterImage) -> Result<Vec<u8>, String> {
    packet_from(name, image.width(), image.height(), image.pixels())
}

/// `packet` from borrowed straight RGBA8 pixels (`width * height * 4` bytes).
pub(crate) fn packet_from(
    name: &str,
    width: u32,
    height: u32,
    pixels: &[u8],
) -> Result<Vec<u8>, String> {
    if u64::from(width) * u64::from(height) * 4 != pixels.len() as u64 {
        return Err("The image pixels are incomplete.".into());
    }
    if pixels.len() > MAX_IMAGE_BYTES {
        return Err("This image is too large to display (about 67 million pixels maximum).".into());
    }
    if name.len() > 65536 {
        return Err("The image filename is too long.".into());
    }
    let mut out = Vec::new();
    out.try_reserve_exact(20 + name.len() + pixels.len())
        .map_err(|_| "There is not enough memory to open this image.".to_string())?;
    out.extend_from_slice(b"SCIM");
    out.extend_from_slice(&1u32.to_le_bytes());
    out.extend_from_slice(&width.to_le_bytes());
    out.extend_from_slice(&height.to_le_bytes());
    out.extend_from_slice(&(name.len() as u32).to_le_bytes());
    out.extend_from_slice(name.as_bytes());
    out.extend_from_slice(pixels);
    Ok(out)
}

pub(crate) fn loaded_packet(
    name: &str,
    image: RasterImage,
    editable: bool,
) -> Result<Vec<u8>, String> {
    let mut bytes = packet(name, image)?;
    if editable {
        bytes[4..8].copy_from_slice(&2u32.to_le_bytes());
        bytes.splice(20..20, 1u32.to_le_bytes());
    }
    Ok(bytes)
}

#[derive(Default)]
pub struct Session {
    pub editable: Option<EditableDocument>,
    pub preview: Option<RasterImage>,
    pub target: Option<PathBuf>,
    /// Set for a capture taken in the app: its first Save goes to the capture folder.
    pub capture_name: Option<String>,
}
#[derive(Default)]
pub struct ImageSession(pub std::sync::Mutex<Session>);

pub(crate) fn remember(
    app: &AppHandle,
    editable: Option<EditableDocument>,
    preview: RasterImage,
    target: Option<PathBuf>,
) -> Result<(), String> {
    crate::privacy::reset(app)?;
    *app.state::<crate::pdf::PdfState>()
        .0
        .lock()
        .map_err(|_| "PDF session is unavailable.")? = None;
    *app.state::<ImageSession>()
        .0
        .lock()
        .map_err(|_| "The image session is unavailable.")? = Session {
        target: target
            .clone()
            .filter(|path| save_in_place(editable.is_some(), path)),
        editable,
        preview: Some(preview),
        capture_name: None,
    };
    if let Some(path) = target {
        crate::privacy::file_written(app, &path)?;
    }
    Ok(())
}

/// Only ScribbleCap's editable containers are automatic overwrite targets.
/// Plain photos always start with a Save dialog and a new PNG suggestion.
pub(crate) fn save_in_place(editable: bool, path: &Path) -> bool {
    editable && crate::output::editable_format(path).is_ok()
}

/// Default SVG rasterisation resolution when the UI does not send one.
const DEFAULT_SVG_DPI: f32 = scribblecap_formats::SVG_BASE_DPI;

/// An SVG is rasterised once at `svg_dpi` and then behaves like any opened
/// non-editable image (see docs/svg.md).
fn decode_input(
    bytes: &[u8],
    svg_dpi: f32,
) -> Result<(Option<EditableDocument>, RasterImage), String> {
    // Raster signatures never begin with `<` or gzip's magic, so checking SVG first
    // cannot claim a raster file.
    if scribblecap_formats::is_svg(bytes) {
        let image = scribblecap_formats::decode_svg(bytes, svg_dpi)
            .map_err(|e| format!("This SVG could not be opened: {e}."))?;
        return Ok((None, image));
    }
    // Damaged editable metadata is an error, never silently flattened on save.
    let opened = scribblecap_formats::open(bytes)
        .map_err(|e| format!("This image could not be opened. {e}"))?;
    let editable = opened.editable.map(pixels_only).transpose()?;
    Ok((editable, opened.raster.image))
}

/// Keep only the pixels of an opened file's background, so metadata from its source
/// photo, such as a location or embedded thumbnail, never reaches the next save.
/// Resources that nothing draws are dropped for the same reason.
fn pixels_only(mut editable: EditableDocument) -> Result<EditableDocument, String> {
    let used = editable.document.background.as_ref().map(|b| &b.resource);
    editable.document.resources.retain(|r| Some(&r.id) == used);
    editable.resources.retain(|r| Some(&r.id) == used);
    for resource in &mut editable.resources {
        if png_without_metadata(&resource.bytes) {
            continue;
        }
        let background = scribblecap_formats::decode(&resource.bytes)
            .map_err(|e| format!("The picture under the annotations could not be read. {e}"))?;
        resource.bytes =
            scribblecap_formats::encode(&background.image, scribblecap_formats::RasterFormat::Png)
                .map_err(|e| format!("The picture under the annotations could not be read. {e}"))?;
        for declared in &mut editable.document.resources {
            declared.media_type = "image/png".into();
        }
    }
    Ok(editable)
}

/// Whether a PNG holds nothing but image data, as ScribbleCap writes it. This saves
/// re-encoding a large background each time a file is opened.
fn png_without_metadata(bytes: &[u8]) -> bool {
    let Some(mut rest) = bytes.strip_prefix(b"\x89PNG\r\n\x1a\n") else {
        return false;
    };
    while let Some((length, after)) = rest.split_first_chunk::<4>() {
        let Some((kind, after)) = after.split_first_chunk::<4>() else {
            return false;
        };
        // A chunk's data is followed by a 4-byte checksum.
        let length = u32::from_be_bytes(*length) as usize;
        let Some(next) = length.checked_add(4).and_then(|end| after.get(end..)) else {
            return false;
        };
        match kind {
            b"IHDR" | b"PLTE" | b"tRNS" | b"IDAT" => rest = next,
            b"IEND" => return length == 0 && next.is_empty(),
            _ => return false,
        }
    }
    false
}

type OpenedInput = (
    String,
    Vec<u8>,
    Option<EditableDocument>,
    RasterImage,
    Option<crate::pdf::PdfInput>,
);
fn read_image(app: Option<&AppHandle>, path: &Path, svg_dpi: f32) -> Result<OpenedInput, String> {
    let file = std::fs::File::open(path)
        .map_err(|e| format!("The image file could not be opened: {e}"))?;
    let bytes = read_limited(file, MAX_FILE_BYTES)?;
    if bytes.starts_with(b"%PDF-") {
        let name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let (pdf, preview) = crate::pdf::open(
            app.ok_or("PDF rendering requires the desktop app.")?,
            bytes,
            name.clone(),
        )?;
        let mut packet = loaded_packet(&name, preview.clone(), true)?;
        packet[20..24].copy_from_slice(&2u32.to_le_bytes());
        return Ok((name, packet, None, preview, Some(pdf)));
    }
    let (editable, preview) = decode_input(&bytes, svg_dpi)?;
    let name = path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    let bytes = loaded_packet(&name, preview.clone(), editable.is_some())?;
    Ok((name, bytes, editable, preview, None))
}

pub(crate) fn set_title(app: &AppHandle, name: &str) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.set_title(&format!("{name} — ScribbleCap"));
    }
}

/// Only paths delivered by the native OS drop event are accepted.
#[derive(Default)]
pub struct DroppedImage(pub Mutex<Vec<PathBuf>>);

/// `None` when there is nothing left to open; an error for a multi-file drop.
fn single_drop(mut paths: Vec<PathBuf>) -> Result<Option<PathBuf>, String> {
    match paths.len() {
        0 => Ok(None),
        1 => Ok(paths.pop()),
        _ => Err("Drop one image at a time.".into()),
    }
}

#[tauri::command]
pub async fn shell_drop_image(app: AppHandle, svg_dpi: Option<f32>) -> Result<Response, String> {
    let svg_dpi = svg_dpi.unwrap_or(DEFAULT_SVG_DPI);
    let paths = std::mem::take(
        &mut *app
            .state::<DroppedImage>()
            .0
            .lock()
            .map_err(|_| "The file drop is unavailable.")?,
    );
    let Some(path) = single_drop(paths)? else {
        // An earlier request already consumed this drop (two drops arrived before
        // the UI asked). An empty packet means "nothing to open".
        return Ok(Response::new(Vec::new()));
    };
    let target = path.clone();
    let worker = app.clone();
    let (name, bytes, editable, preview, pdf) =
        tauri::async_runtime::spawn_blocking(move || read_image(Some(&worker), &path, svg_dpi))
            .await
            .map_err(|e| format!("Image opening stopped: {e}"))??;
    remember(&app, editable, preview, Some(target))?;
    *app.state::<crate::pdf::PdfState>()
        .0
        .lock()
        .map_err(|_| "PDF session is unavailable.")? = pdf;
    set_title(&app, &name);
    Ok(Response::new(bytes))
}

#[tauri::command]
pub async fn shell_open_image(app: AppHandle, svg_dpi: Option<f32>) -> Result<Response, String> {
    let svg_dpi = svg_dpi.unwrap_or(DEFAULT_SVG_DPI);
    let worker = app.clone();
    let result = tauri::async_runtime::spawn_blocking(move || {
        let selected = worker
            .dialog()
            .file()
            .set_title("Open an image or PDF")
            .add_filter(
                "Images",
                &[
                    "png", "jpg", "jpeg", "webp", "heic", "heif", "avif", "tif", "tiff", "bmp",
                    "gif", "svg", "svgz", "pdf",
                ],
            )
            .blocking_pick_file();
        let Some(selected) = selected else {
            return Ok(None);
        };
        let path = selected
            .into_path()
            .map_err(|e| format!("The selected file is unavailable: {e}"))?;
        read_image(Some(&worker), &path, svg_dpi).map(|(name, bytes, editable, preview, pdf)| {
            Some((name, bytes, editable, preview, pdf, path))
        })
    })
    .await
    .map_err(|e| format!("Image opening stopped: {e}"))?;
    match result? {
        Some((name, bytes, editable, preview, pdf, target)) => {
            remember(&app, editable, preview, Some(target))?;
            *app.state::<crate::pdf::PdfState>()
                .0
                .lock()
                .map_err(|_| "PDF session is unavailable.")? = pdf;
            set_title(&app, &name);
            Ok(Response::new(bytes))
        }
        None => Ok(Response::new(Vec::new())),
    }
}

#[tauri::command]
pub async fn shell_paste_image(app: AppHandle, svg_dpi: Option<f32>) -> Result<Response, String> {
    let svg_dpi = svg_dpi.unwrap_or(DEFAULT_SVG_DPI);
    let worker = app.clone();
    let bytes = tauri::async_runtime::spawn_blocking(move || {
        let clipboard = worker.clipboard();
        let image = match clipboard.read_image() {
            Ok(image) => RasterImage::new(image.width(), image.height(), image.rgba().to_vec())
                .map_err(|e| e.to_string())?,
            // Copying from a vector editor or a text editor often leaves SVG markup
            // as text; it goes through the same bounded SVG decoder as Open.
            Err(_) => match clipboard.read_text() {
                Ok(text) if scribblecap_formats::is_svg(text.as_bytes()) => {
                    decode_input(text.as_bytes(), svg_dpi)?.1
                }
                _ => {
                    return Err("No image could be read from the clipboard. Copy an image and try again."
                        .to_string());
                }
            },
        };
        let bytes = packet("Clipboard image", image.clone())?;
        remember(&worker, None, image, None)?;
        Ok::<_, String>(bytes)
    })
    .await
    .map_err(|e| format!("Image paste stopped: {e}"))??;
    set_title(&app, "Clipboard image");
    Ok(Response::new(bytes))
}

#[cfg(test)]
mod tests {
    use super::*;
    use scribblecap_formats::{RasterFormat, encode};

    #[test]
    fn binary_packet_has_exact_unicode_name_dimensions_and_straight_pixels() {
        let bytes = packet(
            "résumé.png",
            RasterImage::new(2, 1, vec![255, 0, 0, 255, 0, 0, 255, 128]).unwrap(),
        )
        .unwrap();
        assert_eq!(&bytes[..8], b"SCIM\x01\0\0\0");
        assert_eq!(u32::from_le_bytes(bytes[8..12].try_into().unwrap()), 2);
        assert_eq!(u32::from_le_bytes(bytes[12..16].try_into().unwrap()), 1);
        let n = u32::from_le_bytes(bytes[16..20].try_into().unwrap()) as usize;
        assert_eq!(
            std::str::from_utf8(&bytes[20..20 + n]).unwrap(),
            "résumé.png"
        );
        assert_eq!(&bytes[20 + n..], &[255, 0, 0, 255, 0, 0, 255, 128]);
    }
    #[test]
    fn bounded_reads_reject_excess_data() {
        assert_eq!(read_limited(&b"1234"[..], 4).unwrap(), b"1234");
        assert!(read_limited(&b"12345"[..], 4).is_err());
    }
    #[test]
    fn native_file_pipeline_uses_formats_codecs_and_rejects_invalid_inputs() {
        let path =
            std::env::temp_dir().join(format!("scribblecap-shell-test-{}.png", std::process::id()));
        let image = RasterImage::new(1, 1, vec![255, 0, 0, 255]).unwrap();
        std::fs::write(&path, encode(&image, RasterFormat::Png).unwrap()).unwrap();
        let result = read_image(None, &path, DEFAULT_SVG_DPI);
        std::fs::remove_file(&path).unwrap();
        assert_eq!(result.unwrap().1.last(), Some(&255));
        assert!(read_image(None, &path, DEFAULT_SVG_DPI).is_err());

        // HEIC (read-only) and AVIF open through the same pipeline.
        let heic = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../crates/formats/tests/fixtures/gradient-8x4-alpha.heic");
        let (_, _, editable, preview, _) = read_image(None, &heic, DEFAULT_SVG_DPI).unwrap();
        assert!(editable.is_none());
        assert_eq!((preview.width(), preview.height()), (8, 4));
        let avif = path.with_extension("avif");
        std::fs::write(&avif, encode(&image, RasterFormat::Avif).unwrap()).unwrap();
        let result = read_image(None, &avif, DEFAULT_SVG_DPI);
        std::fs::remove_file(&avif).unwrap();
        assert_eq!(result.unwrap().3.width(), 1);
    }

    #[test]
    fn svg_files_open_at_the_chosen_dpi_as_non_editable_images() {
        let path =
            std::env::temp_dir().join(format!("scribblecap-shell-test-{}.svg", std::process::id()));
        std::fs::write(
            &path,
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="4" height="3"><rect width="4" height="3" fill="red"/></svg>"#,
        )
        .unwrap();
        let (name, packet, editable, preview, pdf) = read_image(None, &path, 192.0).unwrap();
        let invalid = read_image(None, &path, 5000.0);
        std::fs::remove_file(&path).unwrap();
        assert_eq!(name, path.file_name().unwrap().to_string_lossy());
        assert!(editable.is_none() && pdf.is_none());
        assert_eq!((preview.width(), preview.height()), (8, 6));
        assert_eq!(&packet[..8], b"SCIM\x01\0\0\0");
        assert!(invalid.err().is_some_and(|e| e.contains("DPI")));
        // Save never writes back over the SVG.
        assert!(!save_in_place(false, &path));
        assert!(!save_in_place(true, &path));
        assert!(decode_input(b"<svg", 96.0).is_err());
    }

    /// Files made by older versions can hold the source photo byte for byte.
    #[test]
    fn opening_an_editable_file_drops_metadata_of_its_source_photo() {
        use scribblecap_core::{Background, Document, Point, Resource, ResourceId, Size};
        use scribblecap_formats::{ResourceData, decode, encode_editable, extract_editable};
        const HIDDEN: &[u8] = b"Exif\0\0 51.5007N 0.1246W old-thumbnail";
        let contains = |bytes: &[u8]| bytes.windows(HIDDEN.len()).any(|w| w == HIDDEN);
        let image = RasterImage::new(8, 6, [10, 90, 200, 255].repeat(48)).unwrap();
        let clean_png = encode(&image, RasterFormat::Png).unwrap();
        assert!(png_without_metadata(&clean_png));
        let mut trailing_png = clean_png.clone();
        trailing_png.extend(HIDDEN);
        // A `tEXt` chunk straight after the signature and IHDR (8 + 25 bytes).
        let mut text_png = clean_png.clone();
        let mut chunk = u32::try_from(HIDDEN.len()).unwrap().to_be_bytes().to_vec();
        chunk.extend(b"tEXt");
        chunk.extend(HIDDEN);
        chunk.extend([0; 4]);
        text_png.splice(33..33, chunk);
        assert!(!png_without_metadata(&trailing_png));
        assert!(!png_without_metadata(&text_png));
        let mut jpeg = encode(&image, RasterFormat::Jpeg).unwrap();
        let mut segment = vec![0xFF, 0xE1];
        segment.extend(u16::try_from(HIDDEN.len() + 2).unwrap().to_be_bytes());
        segment.extend(HIDDEN);
        jpeg.splice(2..2, segment);

        for (media_type, photo) in [("image/jpeg", jpeg), ("image/png", trailing_png)] {
            let pixels = decode(&photo).unwrap().image;
            let (used, unused) = (ResourceId::from("photo"), ResourceId::from("unused"));
            let size = Size::new(8.0, 6.0);
            let mut document = Document::new(size);
            document.background = Some(Background {
                resource: used.clone(),
                origin: Point::new(0.0, 0.0),
            });
            let data = [(used, photo), (unused, HIDDEN.to_vec())].map(|(id, bytes)| {
                document.resources.push(Resource {
                    id: id.clone(),
                    media_type: media_type.into(),
                });
                ResourceData { id, bytes }
            });
            let old = EditableDocument::new(document, data.into()).unwrap();
            let file = encode_editable(&image, RasterFormat::Png, &old).unwrap();
            assert!(contains(&file));

            let (editable, preview) = decode_input(&file, DEFAULT_SVG_DPI).unwrap();
            let added = Document::new(size).to_json().unwrap();
            let output = crate::output::prepare(preview, &added, editable.as_ref(), true).unwrap();
            let saved = encode_editable(
                &output.preview,
                RasterFormat::Png,
                &output.editable.unwrap(),
            )
            .unwrap();
            assert!(!contains(&saved), "{media_type}");
            let reopened = extract_editable(&saved).unwrap().unwrap();
            assert_eq!(reopened.resources.len(), 1);
            assert_eq!(reopened.document.resources[0].media_type, "image/png");
            assert_eq!(decode(&reopened.resources[0].bytes).unwrap().image, pixels);
        }
    }

    #[test]
    fn a_consumed_drop_opens_nothing_and_multiple_files_are_rejected() {
        assert_eq!(single_drop(vec![]), Ok(None));
        let one = PathBuf::from("one.png");
        assert_eq!(single_drop(vec![one.clone()]), Ok(Some(one)));
        assert!(single_drop(vec!["a.png".into(), "b.png".into()]).is_err());
    }

    #[test]
    fn save_goes_back_only_to_supported_editable_images() {
        for name in [
            "notes.png",
            "NOTES.PNG",
            "notes.jpg",
            "notes.JPEG",
            "notes.webp",
        ] {
            assert!(save_in_place(true, Path::new(name)), "{name}");
            assert!(
                !save_in_place(false, Path::new(name)),
                "plain photo: {name}"
            );
        }
        for name in ["notes.tiff", "notes.bmp", "notes.gif", "notes.pdf", "notes"] {
            assert!(!save_in_place(true, Path::new(name)), "{name}");
        }
    }
}
