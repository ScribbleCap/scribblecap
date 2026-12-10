//! Render the original fixture for visual checks, using the same renderer as the app.
use std::path::Path;
fn main() -> Result<(), String> {
    let library = std::env::var("SCRIBBLECAP_PDFIUM_PATH")
        .map_err(|_| "Set SCRIBBLECAP_PDFIUM_PATH to the pinned runtime.")?;
    let renderer = scribblecap_pdf::Renderer::bind(Path::new(&library))?;
    let bytes = include_bytes!("../tests/fixtures/two-pages.pdf");
    std::fs::create_dir_all("target/pdf-preview").map_err(|e| e.to_string())?;
    for index in 0..2 {
        let image = renderer.render(bytes, index, 300)?;
        let png = scribblecap_formats::encode(&image, scribblecap_formats::RasterFormat::Png)
            .map_err(|e| e.to_string())?;
        std::fs::write(format!("target/pdf-preview/page-{}.png", index + 1), png)
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}
