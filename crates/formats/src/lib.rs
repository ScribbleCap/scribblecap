//! Platform-independent raster decoding and flat export.
//!
//! [`decode`] detects the format from file bytes and applies EXIF orientation.
//! [`encode`] produces a normal flat image, without source metadata or embedded
//! editable documents. [`encode_editable`] writes the preview plus a versioned
//! document/resources payload in PNG, JPEG, WebP or AVIF; [`open`] restores both.
//! HEIC/HEIF and AVIF go through libheif (module `heif`).
//! [`decode_svg`] rasterises an SVG once, at a chosen DPI, into a background.

mod editable;
mod heic_os;
mod heif;
mod raster;
mod svg;

pub use editable::{
    EditableDocument, EditableError, OpenedImage, ResourceData, encode_editable, extract_editable,
    open,
};
pub use raster::{DecodedRaster, RasterError, RasterFormat, RasterImage, decode, encode};
pub use svg::{
    SVG_BASE_DPI, SVG_MAX_DPI, SVG_MAX_PIXELS, SVG_MAX_SIDE, SVG_MAX_SOURCE_BYTES, SVG_MIN_DPI,
    SvgError, decode_svg, is_svg, svg_size,
};
