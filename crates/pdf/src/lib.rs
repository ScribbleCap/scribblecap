//! Bounded PDFium rendering. Native bindings are confined to this crate.
use pdfium_render::prelude::*;
use scribblecap_formats::RasterImage;
use std::{path::Path, sync::Mutex};

pub const MAX_FILE_BYTES: usize = 512 * 1024 * 1024;
pub const MAX_PAGES: usize = 10_000;
const MAX_PIXELS: u64 = 64 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PageInfo {
    pub width: f32,
    pub height: f32,
}

pub struct Renderer(Mutex<Pdfium>);
impl Renderer {
    /// Bind only the explicitly selected library; never load from the working directory.
    pub fn bind(path: &Path) -> Result<Self, String> {
        Pdfium::bind_to_library(path)
            .map(|bindings| Self(Mutex::new(Pdfium::new(bindings))))
            .map_err(|e| {
                format!("PDF rendering is unavailable. Install the pinned PDFium runtime: {e}")
            })
    }
    pub fn pages(&self, bytes: &[u8]) -> Result<Vec<PageInfo>, String> {
        validate_bytes(bytes)?;
        let renderer = self.0.lock().map_err(|_| "PDF renderer is unavailable.")?;
        let document = renderer
            .load_pdf_from_byte_slice(bytes, None)
            .map_err(pdf_error)?;
        let count =
            usize::try_from(document.pages().len()).map_err(|_| "Invalid PDF page count.")?;
        if count == 0 || count > MAX_PAGES {
            return Err("The PDF must contain between 1 and 10,000 pages.".into());
        }
        document
            .pages()
            .iter()
            .map(|page| {
                let (width, height) = (page.width().value, page.height().value);
                if !width.is_finite() || !height.is_finite() || width <= 0. || height <= 0. {
                    return Err("The PDF has an invalid page size.".into());
                }
                Ok(PageInfo { width, height })
            })
            .collect()
    }
    pub fn render(&self, bytes: &[u8], page: u16, width: u32) -> Result<RasterImage, String> {
        validate_bytes(bytes)?;
        if width == 0 || width > 16_384 {
            return Err("The PDF render width must be between 1 and 16,384 pixels.".into());
        }
        let renderer = self.0.lock().map_err(|_| "PDF renderer is unavailable.")?;
        let document = renderer
            .load_pdf_from_byte_slice(bytes, None)
            .map_err(pdf_error)?;
        let page = document.pages().get(i32::from(page)).map_err(pdf_error)?;
        let height = (f64::from(width) * f64::from(page.height().value)
            / f64::from(page.width().value))
        .ceil();
        if !height.is_finite()
            || height <= 0.
            || height > 16_384.
            || f64::from(width) * height > MAX_PIXELS as f64
        {
            return Err("This PDF page is too large to render at the requested size.".into());
        }
        let bitmap = page
            .render_with_config(&PdfRenderConfig::new().set_target_width(width as i32))
            .map_err(pdf_error)?;
        RasterImage::new(
            bitmap.width() as u32,
            bitmap.height() as u32,
            bitmap.as_rgba_bytes(),
        )
        .map_err(|e| e.to_string())
    }
}
fn pdf_error(error: PdfiumError) -> String {
    format!(
        "The PDF could not be read: {error}. Password-protected PDFs must be unlocked before opening."
    )
}
pub fn validate_bytes(bytes: &[u8]) -> Result<(), String> {
    if bytes.len() > MAX_FILE_BYTES {
        return Err("This PDF exceeds the 512 MiB limit.".into());
    }
    if !bytes.starts_with(b"%PDF-") {
        return Err("This file is not a PDF.".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_non_pdf_input() {
        assert!(validate_bytes(b"image").is_err());
    }
    #[test]
    #[ignore = "requires the pinned PDFium runtime; CI runs this explicitly"]
    fn native_page_sizes_pixels_and_bounds() {
        let path = std::env::var("SCRIBBLECAP_PDFIUM_PATH").expect("set SCRIBBLECAP_PDFIUM_PATH");
        let renderer = Renderer::bind(Path::new(&path)).unwrap();
        let bytes = include_bytes!("../tests/fixtures/two-pages.pdf");
        assert_eq!(
            renderer.pages(bytes).unwrap(),
            vec![
                PageInfo {
                    width: 200.,
                    height: 300.
                },
                PageInfo {
                    width: 300.,
                    height: 200.
                }
            ]
        );
        let first = renderer.render(bytes, 0, 200).unwrap();
        assert_eq!((first.width(), first.height()), (200, 300));
        assert_eq!(&first.pixels()[..4], &[255, 0, 0, 255]);
        assert_eq!(
            &renderer.render(bytes, 1, 300).unwrap().pixels()[..4],
            &[0, 0, 255, 255]
        );
        assert!(renderer.render(bytes, 2, 200).is_err());
        assert!(renderer.render(bytes, 0, 0).is_err());
        assert!(renderer.render(bytes, 0, 16_385).is_err());
        assert!(renderer.pages(b"%PDF-invalid").is_err());
    }
}
