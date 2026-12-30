//! HEIF-family containers (HEIC/HEIF and AVIF) through libheif.
//!
//! AVIF always uses libheif. HEIC uses libheif when it has an HEVC decoder
//! (development and CI builds); release builds ship none (HEVC patents), so HEIC
//! then goes to the operating system's decoder (`heic_os.rs`), or on Linux to the
//! user's installed libheif plugins. HEIC is read-only: HEVC encoders available
//! to libheif are GPL (x265) or carry patent risk, see `docs/raster-formats.md`.

use libheif_rs::{
    Channel, ColorSpace, CompressionFormat, EncoderParameterValue, EncoderQuality, HeifContext,
    HeifError, Image, LibHeif, RgbChroma,
};

use crate::{RasterError, RasterFormat, RasterImage};

/// AVIF export quality (0–100), matching the JPEG export's visual target.
const AVIF_QUALITY: u8 = 90;

/// Identify a HEIF-family file from the brands in its leading `ftyp` box.
/// Extensions are never consulted. Returns `None` for other ISOBMFF files (MP4).
pub(crate) fn detect(bytes: &[u8]) -> Option<RasterFormat> {
    if bytes.get(4..8) != Some(b"ftyp") {
        return None;
    }
    let size = u32::from_be_bytes(bytes.get(..4)?.try_into().ok()?) as usize;
    if size < 16 || !size.is_multiple_of(4) {
        return None;
    }
    let ftyp = bytes.get(8..size)?;
    let classify = |brand: &[u8]| match brand {
        b"avif" | b"avis" => Some(RasterFormat::Avif),
        b"heic" | b"heix" | b"heim" | b"heis" | b"hevc" | b"hevx" | b"mif1" | b"msf1" | b"mif2" => {
            Some(RasterFormat::Heif)
        }
        _ => None,
    };
    // The major brand decides when it is specific; otherwise AVIF wins over the
    // generic HEIF structural brands among the compatible brands.
    if let Some(format) = classify(&ftyp[..4]).filter(|_| &ftyp[..4] != b"mif1") {
        return Some(format);
    }
    let compatible: Vec<_> = ftyp[8..]
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| &b[..])
        .filter_map(classify)
        .collect();
    if compatible.contains(&RasterFormat::Avif) {
        Some(RasterFormat::Avif)
    } else if !compatible.is_empty() || &ftyp[..4] == b"mif1" {
        Some(RasterFormat::Heif)
    } else {
        None
    }
}

fn codec(error: HeifError) -> RasterError {
    RasterError::Heif(error.to_string())
}

/// Decode the primary image with its `irot`/`imir`/`clap` transformations
/// applied (HEIF's orientation; EXIF orientation in these files is informative
/// only and is not applied a second time). Any bit depth becomes RGBA8.
pub(crate) fn decode(bytes: &[u8]) -> Result<RasterImage, RasterError> {
    let lib = LibHeif::new();
    if detect(bytes) == Some(RasterFormat::Heif) && !has_hevc_decoder(&lib) {
        return crate::heic_os::decode(bytes);
    }
    let context = HeifContext::read_from_bytes(bytes).map_err(codec)?;
    let handle = context.primary_image_handle().map_err(codec)?;
    let rgba_bytes = u64::from(handle.width())
        .checked_mul(u64::from(handle.height()))
        .and_then(|n| n.checked_mul(4))
        .ok_or(RasterError::InvalidPixels)?;
    // Same allocation budget as the other decoders, checked before decoding.
    image::Limits::default().reserve(rgba_bytes)?;
    let image = lib
        .decode(&handle, ColorSpace::Rgb(RgbChroma::Rgba), None)
        .map_err(codec)?;
    let planes = image.planes();
    let plane = planes
        .interleaved
        .filter(|plane| plane.storage_bits_per_pixel == 32)
        .ok_or_else(|| RasterError::Heif("libheif returned no 8-bit RGBA plane".into()))?;
    let (width, height) = (plane.width, plane.height);
    let row = width as usize * 4;
    let mut pixels = Vec::new();
    pixels
        .try_reserve_exact(row * height as usize)
        .map_err(|_| RasterError::InvalidPixels)?;
    for y in 0..height as usize {
        let start = y * plane.stride;
        let source = plane
            .data
            .get(start..start + row)
            .ok_or_else(|| RasterError::Heif("libheif plane is shorter than its size".into()))?;
        pixels.extend_from_slice(source);
    }
    if image.is_premultiplied_alpha() {
        unpremultiply(&mut pixels);
    }
    RasterImage::new(width, height, pixels)
}

/// Standard libheif plugin folders of Linux distributions, tried when the
/// bundled libheif has no HEVC decoder of its own.
#[cfg(target_os = "linux")]
const SYSTEM_PLUGIN_DIRS: &[&str] = &[
    "/usr/lib/x86_64-linux-gnu/libheif/plugins",
    "/usr/lib/aarch64-linux-gnu/libheif/plugins",
    "/usr/lib64/libheif/plugins",
    "/usr/lib/libheif/plugins",
];

/// Whether libheif can decode HEVC. On Linux, first loads any HEVC plugin the
/// user installed (for example `libheif-plugin-libde265`); libheif rejects
/// plugins built for an incompatible API, and missing folders are skipped.
fn has_hevc_decoder(lib: &LibHeif) -> bool {
    let available = |lib: &LibHeif| {
        !lib.decoder_descriptors(1, Some(CompressionFormat::Hevc))
            .is_empty()
    };
    #[cfg(target_os = "linux")]
    if !available(lib) {
        for dir in SYSTEM_PLUGIN_DIRS {
            if std::path::Path::new(dir).is_dir() {
                let _ = lib.load_plugins(dir);
            }
        }
    }
    available(lib)
}

/// Undo premultiplied alpha in RGBA8 pixels.
pub(crate) fn unpremultiply(pixels: &mut [u8]) {
    for pixel in pixels.as_chunks_mut::<4>().0 {
        let alpha = u32::from(pixel[3]);
        if alpha != 0 && alpha != 255 {
            for channel in &mut pixel[..3] {
                *channel = ((u32::from(*channel) * 255 + alpha / 2) / alpha).min(255) as u8;
            }
        }
    }
}

/// Lossy AV1 at [`AVIF_QUALITY`] with full-resolution (4:4:4) chroma so that
/// thin coloured annotation strokes stay sharp. Opaque images carry no alpha plane.
pub(crate) fn encode_avif(source: &RasterImage) -> Result<Vec<u8>, RasterError> {
    let lib = LibHeif::new();
    let (width, height) = (source.width(), source.height());
    let opaque = source
        .pixels()
        .as_chunks::<4>()
        .0
        .iter()
        .all(|p| p[3] == 255);
    let (chroma, channels) = if opaque {
        (RgbChroma::Rgb, 3)
    } else {
        (RgbChroma::Rgba, 4)
    };
    let mut image = Image::new(width, height, ColorSpace::Rgb(chroma)).map_err(codec)?;
    image
        .create_plane(Channel::Interleaved, width, height, 8)
        .map_err(codec)?;
    {
        let planes = image.planes_mut();
        let plane = planes
            .interleaved
            .ok_or_else(|| RasterError::Heif("libheif created no interleaved plane".into()))?;
        let row = width as usize * channels;
        for (y, source_row) in source.pixels().chunks_exact(width as usize * 4).enumerate() {
            let start = y * plane.stride;
            let target = plane.data.get_mut(start..start + row).ok_or_else(|| {
                RasterError::Heif("libheif plane is shorter than its size".into())
            })?;
            if opaque {
                for (to, from) in target
                    .as_chunks_mut::<3>()
                    .0
                    .iter_mut()
                    .zip(source_row.as_chunks::<4>().0.iter())
                {
                    to.copy_from_slice(&from[..3]);
                }
            } else {
                target.copy_from_slice(source_row);
            }
        }
    }
    let mut encoder = lib
        .encoder_for_format(CompressionFormat::Av1)
        .map_err(|e| RasterError::Heif(format!("no AVIF encoder is available: {e}")))?;
    encoder
        .set_quality(EncoderQuality::Lossy(AVIF_QUALITY))
        .map_err(codec)?;
    encoder
        .set_parameter_value("chroma", EncoderParameterValue::String("444".into()))
        .map_err(codec)?;
    let mut context = HeifContext::new().map_err(codec)?;
    context
        .encode_image(&image, &mut encoder, None)
        .map_err(codec)?;
    context.write_to_bytes().map_err(codec)
}
