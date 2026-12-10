//! SVG input: rasterise an SVG document once, at a caller-chosen DPI, into an
//! ordinary [`RasterImage`] background (roadmap M6-2, see `docs/svg.md`).
//!
//! The document is never kept as vectors: after opening, an SVG behaves exactly
//! like an opened PNG. Parsing never touches the filesystem or the network:
//! `<image>` elements may only use `data:` URLs, and every other reference is
//! dropped.

use std::fmt;
use std::sync::LazyLock;

use resvg::tiny_skia::{Pixmap, Transform};
use resvg::usvg::{self, ImageHrefResolver, Options, Resolvers};

use crate::raster::RasterImage;

/// SVG user units are CSS pixels: 96 per inch. At this DPI one user unit is one
/// output pixel.
pub const SVG_BASE_DPI: f32 = 96.0;
/// Lowest accepted rasterisation DPI.
pub const SVG_MIN_DPI: f32 = 24.0;
/// Highest accepted rasterisation DPI (12.5x the base size).
pub const SVG_MAX_DPI: f32 = 1200.0;
/// Largest SVG source accepted, before parsing (gzip-compressed `.svgz` is
/// decompressed by the parser, which applies its own limits).
pub const SVG_MAX_SOURCE_BYTES: usize = 32 * 1024 * 1024;
/// Largest output edge, in pixels.
pub const SVG_MAX_SIDE: u32 = 16_384;
/// Largest output area: 64 MiPx, i.e. at most 256 MiB of RGBA8 (the app's
/// display limit).
pub const SVG_MAX_PIXELS: u64 = 64 * 1024 * 1024;
/// Deepest element nesting accepted (usvg's default is 1024).
const SVG_MAX_DEPTH: u32 = 256;

/// Why an SVG could not be rasterised.
#[derive(Debug, Clone, PartialEq)]
pub enum SvgError {
    /// The DPI is not finite or outside [`SVG_MIN_DPI`]..=[`SVG_MAX_DPI`].
    InvalidDpi(f32),
    /// The source is larger than [`SVG_MAX_SOURCE_BYTES`].
    SourceTooLarge,
    /// The output at this DPI would exceed [`SVG_MAX_SIDE`] or [`SVG_MAX_PIXELS`].
    TooLarge { width: u64, height: u64 },
    /// Not well-formed SVG, or a structure the parser rejects.
    Parse(String),
}

impl fmt::Display for SvgError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidDpi(dpi) => write!(
                f,
                "the SVG resolution must be between {SVG_MIN_DPI} and {SVG_MAX_DPI} DPI (got {dpi})"
            ),
            Self::SourceTooLarge => write!(
                f,
                "the SVG file is too large (maximum {} MiB)",
                SVG_MAX_SOURCE_BYTES / (1024 * 1024)
            ),
            Self::TooLarge { width, height } => write!(
                f,
                "at this resolution the SVG would be {width} x {height} pixels; choose a lower DPI \
                 (maximum {SVG_MAX_SIDE} pixels per side and about 67 million pixels)"
            ),
            Self::Parse(message) => write!(f, "the SVG could not be read: {message}"),
        }
    }
}

impl std::error::Error for SvgError {}

/// True when `bytes` look like an SVG document (optionally gzip-compressed).
/// Cheap: inspects at most the first 4 KiB. Raster signatures are checked first
/// by callers, so this never claims a PNG/JPEG/... file.
pub fn is_svg(bytes: &[u8]) -> bool {
    if bytes.starts_with(&[0x1f, 0x8b]) {
        // .svgz: no reliable peek without decompressing; callers only treat gzip
        // as SVG when nothing else recognised the file.
        return true;
    }
    let head = &bytes[..bytes.len().min(4096)];
    let text = String::from_utf8_lossy(head);
    let text = text.trim_start_matches('\u{feff}').trim_start();
    (text.starts_with('<') && text.contains("<svg"))
        && !text.starts_with("<html")
        && !text.starts_with("<!DOCTYPE html")
}

/// Pixel size of `bytes` at `dpi`, after the same checks as [`decode_svg`],
/// without rendering. Useful to show the size before opening.
pub fn svg_size(bytes: &[u8], dpi: f32) -> Result<(u32, u32), SvgError> {
    let tree = parse(bytes, dpi)?;
    output_size(&tree, dpi)
}

/// Rasterise `bytes` (SVG or SVGZ) at `dpi` to straight-alpha RGBA8 with a
/// transparent background. 96 DPI maps one SVG user unit to one pixel.
pub fn decode_svg(bytes: &[u8], dpi: f32) -> Result<RasterImage, SvgError> {
    let tree = parse(bytes, dpi)?;
    let (width, height) = output_size(&tree, dpi)?;
    let mut pixmap = Pixmap::new(width, height).ok_or(SvgError::TooLarge {
        width: width.into(),
        height: height.into(),
    })?;
    let scale = dpi / SVG_BASE_DPI;
    resvg::render(
        &tree,
        Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    let mut pixels = pixmap.take();
    unpremultiply(&mut pixels);
    RasterImage::new(width, height, pixels).map_err(|e| SvgError::Parse(e.to_string()))
}

fn check_dpi(dpi: f32) -> Result<(), SvgError> {
    if dpi.is_finite() && (SVG_MIN_DPI..=SVG_MAX_DPI).contains(&dpi) {
        Ok(())
    } else {
        Err(SvgError::InvalidDpi(dpi))
    }
}

static FONTS: LazyLock<usvg::FontdbResolver> = LazyLock::new(usvg::FontdbResolver::system);

fn parse(bytes: &[u8], dpi: f32) -> Result<usvg::Tree, SvgError> {
    check_dpi(dpi)?;
    if bytes.len() > SVG_MAX_SOURCE_BYTES {
        return Err(SvgError::SourceTooLarge);
    }
    let options = Options {
        // `dpi` converts absolute units (in, cm, mm, pt, pc) to user units. Those
        // are defined against CSS's 96 DPI; the chosen DPI is applied as a scale
        // when rendering instead, so it affects px and absolute units alike.
        dpi: SVG_BASE_DPI,
        resources_dir: None,
        max_depth: SVG_MAX_DEPTH,
        ..Options::default()
    };
    let resolvers = Resolvers {
        image_href: ImageHrefResolver {
            // data: URLs (PNG/JPEG/GIF/WebP/nested SVG) are self-contained.
            resolve_data: ImageHrefResolver::default_data_resolver(),
            // Never read files or URLs named by the document.
            resolve_string: Box::new(|_, _, _| None),
        },
        font: &*FONTS,
    };
    usvg::Tree::from_data(bytes, &options, &resolvers).map_err(|e| SvgError::Parse(e.to_string()))
}

fn output_size(tree: &usvg::Tree, dpi: f32) -> Result<(u32, u32), SvgError> {
    let scale = f64::from(dpi / SVG_BASE_DPI);
    let size = tree.size();
    let width = (f64::from(size.width()) * scale).ceil().max(1.0);
    let height = (f64::from(size.height()) * scale).ceil().max(1.0);
    let too_large = || SvgError::TooLarge {
        width: width.min(u64::MAX as f64) as u64,
        height: height.min(u64::MAX as f64) as u64,
    };
    if !(width.is_finite() && height.is_finite())
        || width > f64::from(SVG_MAX_SIDE)
        || height > f64::from(SVG_MAX_SIDE)
        || width * height > SVG_MAX_PIXELS as f64
    {
        return Err(too_large());
    }
    Ok((width as u32, height as u32))
}

fn unpremultiply(pixels: &mut [u8]) {
    for pixel in pixels.as_chunks_mut::<4>().0 {
        let alpha = u32::from(pixel[3]);
        if alpha != 0 && alpha != 255 {
            for channel in &mut pixel[..3] {
                *channel = ((u32::from(*channel) * 255 + alpha / 2) / alpha).min(255) as u8;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SQUARE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="20">
        <rect width="10" height="20" fill="#ff0000"/></svg>"##;

    fn pixel(image: &RasterImage, x: u32, y: u32) -> [u8; 4] {
        let i = ((y * image.width() + x) * 4) as usize;
        image.pixels()[i..i + 4].try_into().unwrap()
    }

    #[test]
    fn dpi_scales_output() {
        for (dpi, w, h) in [
            (96.0, 10, 20),
            (192.0, 20, 40),
            (48.0, 5, 10),
            (300.0, 32, 63),
        ] {
            let image = decode_svg(SQUARE.as_bytes(), dpi).unwrap();
            assert_eq!((image.width(), image.height()), (w, h), "dpi {dpi}");
            assert_eq!(pixel(&image, 2, 2), [255, 0, 0, 255]);
            assert_eq!(svg_size(SQUARE.as_bytes(), dpi).unwrap(), (w, h));
        }
    }

    #[test]
    fn absolute_units_follow_the_chosen_dpi() {
        let inch = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1in" height="0.5in"/>"#;
        assert_eq!(svg_size(inch, 96.0).unwrap(), (96, 48));
        assert_eq!(svg_size(inch, 300.0).unwrap(), (300, 150));
    }

    #[test]
    fn transparency_is_straight_alpha() {
        let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" width="4" height="4">
            <rect width="4" height="4" fill="#0000ff" fill-opacity="0.5"/></svg>"##;
        let image = decode_svg(svg, 96.0).unwrap();
        let [r, g, b, a] = pixel(&image, 1, 1);
        assert_eq!((r, g), (0, 0));
        assert!(b >= 254, "blue stays saturated after unpremultiply: {b}");
        assert!((127..=129).contains(&a));
        // Unpainted area stays fully transparent.
        let empty = decode_svg(
            br#"<svg xmlns="http://www.w3.org/2000/svg" width="3" height="3"/>"#,
            96.0,
        )
        .unwrap();
        assert!(empty.pixels().iter().all(|&v| v == 0));
    }

    #[test]
    fn rejects_bad_dpi() {
        for dpi in [0.0, -96.0, 23.9, 1200.5, f32::NAN, f32::INFINITY] {
            assert!(matches!(
                decode_svg(SQUARE.as_bytes(), dpi),
                Err(SvgError::InvalidDpi(_))
            ));
        }
        assert!(decode_svg(SQUARE.as_bytes(), SVG_MIN_DPI).is_ok());
        assert!(decode_svg(SQUARE.as_bytes(), SVG_MAX_DPI).is_ok());
    }

    #[test]
    fn rejects_oversized_output_before_allocating() {
        let huge = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1000000" height="1000000"/>"#;
        assert!(matches!(
            decode_svg(huge, 96.0),
            Err(SvgError::TooLarge { .. })
        ));
        let wide = br#"<svg xmlns="http://www.w3.org/2000/svg" width="20000" height="1"/>"#;
        assert!(matches!(
            decode_svg(wide, 96.0),
            Err(SvgError::TooLarge { .. })
        ));
        // 10000 x 10000 px = 100 MPx: each side fits but the area does not.
        let area = br#"<svg xmlns="http://www.w3.org/2000/svg" width="10000" height="10000"/>"#;
        assert!(matches!(
            decode_svg(area, 96.0),
            Err(SvgError::TooLarge { .. })
        ));
        // A size that fits at 96 DPI can be too large at a higher DPI.
        let page = br#"<svg xmlns="http://www.w3.org/2000/svg" width="8.5in" height="11in"/>"#;
        assert!(svg_size(page, 96.0).is_ok());
        assert!(matches!(
            svg_size(page, 1200.0),
            Err(SvgError::TooLarge { .. })
        ));
    }

    #[test]
    fn rejects_oversized_source() {
        let mut big = SQUARE.as_bytes().to_vec();
        big.resize(SVG_MAX_SOURCE_BYTES + 1, b' ');
        assert_eq!(
            decode_svg(&big, 96.0).unwrap_err(),
            SvgError::SourceTooLarge
        );
    }

    #[test]
    fn rejects_malformed_input() {
        for bad in [
            &b""[..],
            b"not svg",
            b"<svg",
            b"<html><body/></html>",
            b"<svg xmlns=\"http://www.w3.org/2000/svg\"><rect></svg>",
            &[0xff, 0xfe, 0x00, 0x3c],
            &[0x1f, 0x8b, 0x08, 0x00, 0x00],
        ] {
            assert!(
                matches!(decode_svg(bad, 96.0), Err(SvgError::Parse(_))),
                "{bad:?}"
            );
        }
    }

    #[test]
    fn entity_expansion_is_rejected() {
        let laughs = br#"<?xml version="1.0"?>
<!DOCTYPE svg [
 <!ENTITY a "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa">
 <!ENTITY b "&a;&a;&a;&a;&a;&a;&a;&a;&a;&a;&a;&a;&a;&a;&a;&a;&a;&a;&a;&a;">
 <!ENTITY c "&b;&b;&b;&b;&b;&b;&b;&b;&b;&b;&b;&b;&b;&b;&b;&b;&b;&b;&b;&b;">
 <!ENTITY d "&c;&c;&c;&c;&c;&c;&c;&c;&c;&c;&c;&c;&c;&c;&c;&c;&c;&c;&c;&c;">
 <!ENTITY e "&d;&d;&d;&d;&d;&d;&d;&d;&d;&d;&d;&d;&d;&d;&d;&d;&d;&d;&d;&d;">
 <!ENTITY f "&e;&e;&e;&e;&e;&e;&e;&e;&e;&e;&e;&e;&e;&e;&e;&e;&e;&e;&e;&e;">
]>
<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><text>&f;</text></svg>"#;
        assert!(matches!(decode_svg(laughs, 96.0), Err(SvgError::Parse(_))));
    }

    #[test]
    fn deep_nesting_is_rejected() {
        let depth = 5000;
        let svg = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="4" height="4">{}{}</svg>"#,
            "<g>".repeat(depth),
            "</g>".repeat(depth)
        );
        assert!(decode_svg(svg.as_bytes(), 96.0).is_err());
    }

    #[test]
    fn external_resources_are_never_loaded() {
        // A readable file next to the test binary must not be pulled in.
        let dir = std::env::temp_dir().join(format!("scribblecap-svg-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let png = crate::encode(
            &RasterImage::new(1, 1, vec![0, 255, 0, 255]).unwrap(),
            crate::RasterFormat::Png,
        )
        .unwrap();
        let file = dir.join("green.png");
        std::fs::write(&file, png).unwrap();
        let href = file.to_string_lossy().replace('\\', "/");
        for reference in [
            href.as_str(),
            "file:///etc/passwd",
            "https://example.invalid/x.png",
        ] {
            let svg = format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" width="4" height="4">
                   <image href="{reference}" width="4" height="4"/></svg>"#
            );
            let image = decode_svg(svg.as_bytes(), 96.0).unwrap();
            assert!(image.pixels().iter().all(|&v| v == 0), "{reference}");
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn embedded_data_url_images_render() {
        let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" width="2" height="2">
            <image width="2" height="2" href="data:image/svg+xml;utf8,&lt;svg xmlns='http://www.w3.org/2000/svg' width='2' height='2'&gt;&lt;rect width='2' height='2' fill='%2300ff00'/&gt;&lt;/svg&gt;"/></svg>"#;
        let image = decode_svg(svg, 96.0).unwrap();
        assert_eq!(pixel(&image, 0, 0), [0, 255, 0, 255]);
    }

    #[test]
    fn detects_svg() {
        assert!(is_svg(SQUARE.as_bytes()));
        assert!(is_svg(b"\xef\xbb\xbf<?xml version=\"1.0\"?>\n<svg/>"));
        assert!(is_svg(
            b"  <!-- c -->\n<svg xmlns='http://www.w3.org/2000/svg'/>"
        ));
        assert!(!is_svg(b"\x89PNG\r\n\x1a\n"));
        assert!(!is_svg(b"<html><svg/></html>"));
        assert!(!is_svg(b"hello <svg"));
    }
}
