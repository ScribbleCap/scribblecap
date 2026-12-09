//! HEIF-family input (HEIC, AVIF) and AVIF output through libheif (roadmap M6-1).

use libheif_rs::{
    Channel, ColorSpace, CompressionFormat, EncoderQuality, EncodingOptions, HeifContext, Image,
    ImageOrientation, LibHeif, RgbChroma,
};
use scribblecap_core::{Background, Document, Point, Resource, ResourceId, Size};
use scribblecap_formats::{
    EditableDocument, EditableError, RasterError, RasterFormat, RasterImage, ResourceData, decode,
    encode, encode_editable, extract_editable, open,
};

/// 8×4 synthetic gradient, left half opaque and right half alpha 128, encoded
/// as lossless HEIC (see `fixtures/README.md`).
const HEIC_FIXTURE: &[u8] = include_bytes!("fixtures/gradient-8x4-alpha.heic");

/// Lossy AV1/HEVC tolerance per 8-bit channel for these small smooth images.
const TOLERANCE: u8 = 24;

fn gradient(width: u32, height: u32, alpha: impl Fn(u32) -> u8) -> RasterImage {
    let mut pixels = Vec::new();
    for y in 0..height {
        for x in 0..width {
            pixels.extend_from_slice(&[
                (x * 255 / width.max(2).saturating_sub(1)) as u8,
                (y * 255 / height.max(2).saturating_sub(1)) as u8,
                128,
                alpha(x),
            ]);
        }
    }
    RasterImage::new(width, height, pixels).unwrap()
}

fn assert_close(actual: &RasterImage, expected: &RasterImage) {
    assert_eq!(
        (actual.width(), actual.height()),
        (expected.width(), expected.height())
    );
    for (index, (a, e)) in actual.pixels().iter().zip(expected.pixels()).enumerate() {
        assert!(
            a.abs_diff(*e) <= TOLERANCE,
            "byte {index}: decoded {a}, expected {e}"
        );
    }
}

#[test]
fn heic_opens_primary_image_with_alpha_as_rgba8() {
    let decoded = decode(HEIC_FIXTURE).unwrap();
    assert_eq!(decoded.format, RasterFormat::Heif);
    let expected = RasterImage::new(
        8,
        4,
        (0..4u32)
            .flat_map(|y| {
                (0..8u32).flat_map(move |x| {
                    [
                        (x * 32) as u8,
                        (y * 64) as u8,
                        128,
                        if x < 4 { 255 } else { 128 },
                    ]
                })
            })
            .collect(),
    )
    .unwrap();
    assert_eq!(decoded.image, expected);
    assert!(
        extract_editable(HEIC_FIXTURE).unwrap().is_none(),
        "a plain HEIC has no editable payload"
    );
}

#[test]
fn heic_is_read_only() {
    let image = gradient(4, 4, |_| 255);
    assert!(matches!(
        encode(&image, RasterFormat::Heif),
        Err(RasterError::ReadOnlyFormat)
    ));
}

#[test]
fn avif_round_trips_pixels_and_alpha() {
    let image = gradient(16, 8, |x| if x < 8 { 255 } else { 96 });
    let bytes = encode(&image, RasterFormat::Avif).unwrap();
    assert_eq!(bytes.get(4..12), Some(&b"ftypavif"[..]));
    let decoded = decode(&bytes).unwrap();
    assert_eq!(decoded.format, RasterFormat::Avif);
    assert_close(&decoded.image, &image);
}

#[test]
fn opaque_avif_has_no_alpha_plane_and_decodes_opaque() {
    let image = gradient(8, 8, |_| 255);
    let bytes = encode(&image, RasterFormat::Avif).unwrap();
    let context = HeifContext::read_from_bytes(&bytes).unwrap();
    assert!(!context.primary_image_handle().unwrap().has_alpha_channel());
    let decoded = decode(&bytes).unwrap().image;
    assert!(
        decoded
            .pixels()
            .as_chunks::<4>()
            .0
            .iter()
            .all(|p| p[3] == 255)
    );
    assert_close(&decoded, &image);
}

/// Encode `image` (RGBA8) directly with libheif, as another application would.
fn foreign_avif(width: u32, height: u32, orientation: ImageOrientation) -> Vec<u8> {
    let lib = LibHeif::new();
    let mut image = Image::new(width, height, ColorSpace::Rgb(RgbChroma::Rgba)).unwrap();
    image
        .create_plane(Channel::Interleaved, width, height, 8)
        .unwrap();
    {
        let planes = image.planes_mut();
        let plane = planes.interleaved.unwrap();
        for y in 0..height as usize {
            for x in 0..width as usize {
                // Left half red, right half blue.
                let pixel = if x < width as usize / 2 {
                    [255, 0, 0, 255]
                } else {
                    [0, 0, 255, 255]
                };
                plane.data[y * plane.stride + x * 4..][..4].copy_from_slice(&pixel);
            }
        }
    }
    let mut encoder = lib.encoder_for_format(CompressionFormat::Av1).unwrap();
    encoder.set_quality(EncoderQuality::Lossy(95)).unwrap();
    let mut options = EncodingOptions::new().unwrap();
    options.set_image_orientation(orientation);
    let mut context = HeifContext::new().unwrap();
    context
        .encode_image(&image, &mut encoder, Some(options))
        .unwrap();
    context.write_to_bytes().unwrap()
}

#[test]
fn orientation_is_applied_before_returning_pixels() {
    // Stored 8×4 with a red left half, displayed rotated 90° clockwise:
    // the result is 4×8 with the red half on top.
    let bytes = foreign_avif(8, 4, ImageOrientation::Rotate90Cw);
    let decoded = decode(&bytes).unwrap().image;
    assert_eq!((decoded.width(), decoded.height()), (4, 8));
    let pixel = |x: usize, y: usize| &decoded.pixels()[(y * 4 + x) * 4..][..3];
    assert!(pixel(1, 1)[0] > 200 && pixel(1, 1)[2] < 60, "top is red");
    assert!(
        pixel(1, 6)[2] > 200 && pixel(1, 6)[0] < 60,
        "bottom is blue"
    );

    // Reopening an export does not rotate a second time.
    let exported = encode(&decoded, RasterFormat::Avif).unwrap();
    let reopened = decode(&exported).unwrap().image;
    assert_eq!((reopened.width(), reopened.height()), (4, 8));
}

#[test]
fn ten_bit_input_is_normalized_to_rgba8() {
    let lib = LibHeif::new();
    let (width, height) = (8u32, 4u32);
    let mut image = Image::new(width, height, ColorSpace::Rgb(RgbChroma::HdrRgbaLe)).unwrap();
    image
        .create_plane(Channel::Interleaved, width, height, 10)
        .unwrap();
    {
        let planes = image.planes_mut();
        let plane = planes.interleaved.unwrap();
        for y in 0..height as usize {
            for x in 0..width as usize {
                let sample: [u16; 4] = [1023, 512, 0, 1023];
                for (channel, value) in sample.iter().enumerate() {
                    plane.data[y * plane.stride + x * 8 + channel * 2..][..2]
                        .copy_from_slice(&value.to_le_bytes());
                }
            }
        }
    }
    let mut encoder = lib.encoder_for_format(CompressionFormat::Av1).unwrap();
    encoder.set_quality(EncoderQuality::Lossy(95)).unwrap();
    let mut context = HeifContext::new().unwrap();
    context.encode_image(&image, &mut encoder, None).unwrap();
    let bytes = context.write_to_bytes().unwrap();
    let handle = HeifContext::read_from_bytes(&bytes)
        .unwrap()
        .primary_image_handle()
        .unwrap()
        .luma_bits_per_pixel();
    assert_eq!(handle, 10);

    let decoded = decode(&bytes).unwrap().image;
    let expected = RasterImage::new(width, height, [255, 128, 0, 255].repeat(32)).unwrap();
    assert_close(&decoded, &expected);
}

#[test]
fn corrupt_and_truncated_heif_files_are_errors() {
    let bytes = encode(&gradient(8, 8, |_| 255), RasterFormat::Avif).unwrap();
    for length in [12, 32, bytes.len() / 2, bytes.len() - 1] {
        assert!(decode(&bytes[..length]).is_err(), "length {length}");
    }
    // A bare `ftyp` box with a HEIF brand and nothing else.
    let mut ftyp = Vec::new();
    ftyp.extend_from_slice(&20u32.to_be_bytes());
    ftyp.extend_from_slice(b"ftypheic\0\0\0\0mif1");
    assert!(decode(&ftyp).is_err());
    assert!(open(&ftyp).is_err());
    // Brands that are not HEIF are not claimed.
    let mut mp4 = ftyp.clone();
    mp4[8..12].copy_from_slice(b"isom");
    mp4[16..20].copy_from_slice(b"mp41");
    assert!(matches!(decode(&mp4), Err(RasterError::UnsupportedFormat)));
}

fn bundle(width: u32, height: u32) -> (EditableDocument, RasterImage) {
    let original = gradient(width, height, |_| 255);
    let mut document = Document::new(Size::new(f64::from(width), f64::from(height)));
    let id = ResourceId::from("original-background");
    document.resources.push(Resource {
        id: id.clone(),
        media_type: "image/png".into(),
    });
    document.background = Some(Background {
        resource: id.clone(),
        origin: Point::new(0.0, 0.0),
    });
    let editable = EditableDocument::new(
        document,
        vec![ResourceData {
            id,
            bytes: encode(&original, RasterFormat::Png).unwrap(),
        }],
    )
    .unwrap();
    (editable, original)
}

#[test]
fn editable_avif_round_trips_in_a_uuid_box_and_still_opens_as_an_ordinary_avif() {
    let (editable, preview) = bundle(16, 8);
    let bytes = encode_editable(&preview, RasterFormat::Avif, &editable).unwrap();
    assert_eq!(extract_editable(&bytes).unwrap(), Some(editable.clone()));
    let opened = open(&bytes).unwrap();
    assert_eq!(opened.raster.format, RasterFormat::Avif);
    assert_eq!(opened.editable, Some(editable.clone()));
    assert_close(&opened.raster.image, &preview);

    // libheif, which knows nothing of the box, still reads the same image.
    let context = HeifContext::read_from_bytes(&bytes).unwrap();
    let handle = context.primary_image_handle().unwrap();
    assert_eq!((handle.width(), handle.height()), (16, 8));

    // Re-saving is deterministic and never accumulates old payloads.
    let again = encode_editable(&opened.raster.image, RasterFormat::Avif, &editable).unwrap();
    assert_eq!(count(&again, b"uuid"), 1);
    assert_eq!(extract_editable(&again).unwrap(), Some(editable));
}

fn count(haystack: &[u8], needle: &[u8]) -> usize {
    haystack
        .windows(needle.len())
        .filter(|w| *w == needle)
        .count()
}

/// Top-level boxes as (offset, size, type).
fn boxes(bytes: &[u8]) -> Vec<(usize, usize, [u8; 4])> {
    let mut out = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        let size = u32::from_be_bytes(bytes[at..at + 4].try_into().unwrap()) as usize;
        out.push((at, size, bytes[at + 4..at + 8].try_into().unwrap()));
        at += size;
    }
    out
}

#[test]
fn damaged_duplicate_or_stale_avif_payloads_are_errors() {
    let (editable, preview) = bundle(8, 8);
    let bytes = encode_editable(&preview, RasterFormat::Avif, &editable).unwrap();
    let (at, size, kind) = *boxes(&bytes).last().unwrap();
    assert_eq!(&kind, b"uuid");
    assert_eq!(at + size, bytes.len());

    // Damaged envelope byte.
    let mut damaged = bytes.clone();
    let last = damaged.len() - 6;
    damaged[last] ^= 0xff;
    assert!(matches!(
        extract_editable(&damaged),
        Err(EditableError::InvalidPayload(_))
    ));

    // A second copy of the box (an older document hiding behind a newer one).
    let mut duplicate = bytes.clone();
    duplicate.extend_from_slice(&bytes[at..]);
    assert!(matches!(
        extract_editable(&duplicate),
        Err(EditableError::InvalidContainer(_))
    ));

    // Truncated box, and a forged size beyond the end of the file.
    assert!(extract_editable(&bytes[..bytes.len() - 3]).is_err());
    let mut forged = bytes.clone();
    forged[at..at + 4].copy_from_slice(&u32::MAX.to_be_bytes());
    assert!(extract_editable(&forged).is_err());

    // The flat image changed but the payload was carried over unchanged.
    let other = encode(&gradient(8, 8, |_| 200), RasterFormat::Avif).unwrap();
    let mut stale = other;
    stale.extend_from_slice(&bytes[at..]);
    assert!(matches!(
        extract_editable(&stale),
        Err(EditableError::PreviewChanged)
    ));

    // Wrong preview size for the canvas is rejected before encoding.
    let (wide, _) = bundle(9, 8);
    assert!(matches!(
        encode_editable(&preview, RasterFormat::Avif, &wide),
        Err(EditableError::PreviewDimensions)
    ));
    // HEIC cannot be written, editable or not.
    assert!(encode_editable(&preview, RasterFormat::Heif, &editable).is_err());
}

#[test]
fn foreign_uuid_boxes_are_ignored() {
    let mut bytes = encode(&gradient(8, 8, |_| 255), RasterFormat::Avif).unwrap();
    bytes.extend_from_slice(&28u32.to_be_bytes());
    bytes.extend_from_slice(b"uuid");
    bytes.extend_from_slice(&[0x11; 16]);
    bytes.extend_from_slice(b"data");
    assert_eq!(extract_editable(&bytes).unwrap(), None);
    assert!(open(&bytes).unwrap().editable.is_none());
}
