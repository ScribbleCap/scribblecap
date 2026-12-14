//! HEIC through the operating system's own decoder.
//!
//! Release builds ship libheif without any HEVC decoder (HEVC patents; see
//! `docs/raster-formats.md`). When libheif cannot decode HEVC, HEIC goes to
//! ImageIO on macOS and to WIC (Microsoft's HEIF and HEVC extensions) on Windows.
//! Linux has no system image decoder: `heif.rs` loads the user's installed
//! libheif plugins instead, and this module reports that HEIC is unavailable.

use crate::{RasterError, RasterImage};

/// Decode the primary image of a HEIC/HEIF file to RGBA8, with HEIF's
/// orientation applied.
pub(crate) fn decode(bytes: &[u8]) -> Result<RasterImage, RasterError> {
    platform::decode(bytes)
}

/// Apply an EXIF-style orientation (1–8), as both OS decoders report HEIF's
/// `irot`/`imir` that way without applying it to the pixels.
#[cfg_attr(not(any(target_os = "macos", windows)), allow(dead_code))]
fn oriented(image: RasterImage, orientation: Option<u16>) -> Result<RasterImage, RasterError> {
    let Some(orientation) = orientation
        .and_then(|o| u8::try_from(o).ok())
        .and_then(image::metadata::Orientation::from_exif)
        .filter(|o| *o != image::metadata::Orientation::NoTransforms)
    else {
        return Ok(image);
    };
    let (width, height) = (image.width(), image.height());
    let buffer = image::RgbaImage::from_raw(width, height, image.into_pixels())
        .ok_or(RasterError::InvalidPixels)?;
    let mut dynamic = image::DynamicImage::ImageRgba8(buffer);
    dynamic.apply_orientation(orientation);
    let rgba = dynamic.into_rgba8();
    RasterImage::new(rgba.width(), rgba.height(), rgba.into_raw())
}

/// Same allocation budget as the other decoders, checked before decoding.
#[cfg_attr(not(any(target_os = "macos", windows)), allow(dead_code))]
fn reserve(width: usize, height: usize) -> Result<(), RasterError> {
    let bytes = (width as u64)
        .checked_mul(height as u64)
        .and_then(|n| n.checked_mul(4))
        .ok_or(RasterError::InvalidPixels)?;
    image::Limits::default().reserve(bytes)?;
    Ok(())
}

#[cfg(target_os = "macos")]
#[allow(unsafe_code)] // ImageIO and Core Graphics FFI.
mod platform {
    use objc2_core_foundation::{CFData, CFNumber, CFRetained, CGPoint, CGRect, CGSize};
    use objc2_core_graphics::{
        CGBitmapContextCreate, CGColorSpace, CGContext, CGImage, CGImageAlphaInfo,
        CGImageByteOrderInfo, kCGColorSpaceSRGB,
    };
    use objc2_image_io::{CGImageSource, kCGImagePropertyOrientation};

    use super::{RasterError, RasterImage, oriented, reserve};

    fn failed(what: &str) -> RasterError {
        RasterError::Heif(format!("macOS could not decode this HEIC image ({what})"))
    }

    pub(super) fn decode(bytes: &[u8]) -> Result<RasterImage, RasterError> {
        let data = CFData::from_bytes(bytes);
        // SAFETY: no options dictionary is passed.
        let source = unsafe { CGImageSource::with_data(&data, None) }
            .ok_or_else(|| failed("not readable"))?;
        // SAFETY: index 0 is the primary image; no options.
        let image = unsafe { source.image_at_index(0, None) }.ok_or_else(|| failed("no image"))?;
        let (w, h) = (CGImage::width(Some(&image)), CGImage::height(Some(&image)));
        if w == 0 || h == 0 {
            return Err(failed("empty image"));
        }
        reserve(w, h)?;
        let mut pixels = vec![0u8; w * h * 4];
        // SAFETY: kCGColorSpaceSRGB is a valid constant name.
        let srgb = CGColorSpace::with_name(Some(unsafe { kCGColorSpaceSRGB }))
            .ok_or_else(|| failed("no sRGB colour space"))?;
        let info = CGImageAlphaInfo::PremultipliedLast.0 | CGImageByteOrderInfo::Order32Big.0;
        // SAFETY: `pixels` is exactly w × h × 4 bytes, outlives the context, and
        // the bytes-per-row match.
        let context: CFRetained<CGContext> = unsafe {
            CGBitmapContextCreate(
                pixels.as_mut_ptr().cast(),
                w,
                h,
                8,
                w * 4,
                Some(&srgb),
                info,
            )
        }
        .ok_or_else(|| failed("no bitmap context"))?;
        let bounds = CGRect::new(CGPoint::new(0.0, 0.0), CGSize::new(w as f64, h as f64));
        CGContext::draw_image(Some(&context), bounds, Some(&image));
        drop(context);
        crate::heif::unpremultiply(&mut pixels);
        let to_u32 = |n: usize| u32::try_from(n).map_err(|_| RasterError::InvalidPixels);
        let decoded = RasterImage::new(to_u32(w)?, to_u32(h)?, pixels)?;
        oriented(decoded, orientation(&source))
    }

    /// ImageIO reports HEIF's `irot`/`imir` as an EXIF-style orientation.
    fn orientation(source: &CGImageSource) -> Option<u16> {
        // SAFETY: index 0 exists (its image was decoded); no options.
        let properties = unsafe { source.properties_at_index(0, None) }?;
        // SAFETY: the key is a CFString constant; the value, if any, is a
        // CFNumber owned by `properties`, which outlives this borrow.
        let key: *const objc2_core_foundation::CFString = unsafe { kCGImagePropertyOrientation };
        let value = unsafe { properties.value(key.cast()) };
        let number = unsafe { value.cast::<CFNumber>().as_ref() }?;
        number.as_i32().and_then(|n| u16::try_from(n).ok())
    }
}

#[cfg(windows)]
#[allow(unsafe_code)] // WIC through COM.
mod platform {
    use windows::Win32::Foundation::{
        WINCODEC_ERR_COMPONENTINITIALIZEFAILURE, WINCODEC_ERR_COMPONENTNOTFOUND,
    };
    use windows::Win32::Graphics::Imaging::{
        CLSID_WICImagingFactory, GUID_WICPixelFormat32bppRGBA, IWICImagingFactory,
        WICConvertBitmapSource, WICDecodeMetadataCacheOnDemand,
    };
    use windows::Win32::System::Com::StructuredStorage::{
        PROPVARIANT, PropVariantClear, PropVariantToUInt16,
    };
    use windows::Win32::System::Com::{
        CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
    };
    use windows::core::w;

    use super::{RasterError, RasterImage, oriented, reserve};

    fn missing() -> RasterError {
        RasterError::Heif(
            "Windows cannot decode HEIC here: install the \"HEIF Image Extensions\" and \
             \"HEVC Video Extensions\" from the Microsoft Store"
                .into(),
        )
    }

    fn failed(error: windows::core::Error) -> RasterError {
        if matches!(
            error.code(),
            WINCODEC_ERR_COMPONENTNOTFOUND | WINCODEC_ERR_COMPONENTINITIALIZEFAILURE
        ) {
            RasterError::Heif(format!(
                "Windows could not initialize its HEIC decoder: {error}. Check that \
                 \"HEIF Image Extensions\" and \"HEVC Video Extensions\" from the Microsoft Store \
                 are installed"
            ))
        } else {
            RasterError::Heif(format!("Windows could not decode this HEIC image: {error}"))
        }
    }

    pub(super) fn decode(bytes: &[u8]) -> Result<RasterImage, RasterError> {
        // SAFETY: plain COM initialisation; an existing apartment of another
        // kind (RPC_E_CHANGED_MODE) still lets us create in-process objects.
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        // SAFETY: standard WIC usage; every pointer is owned by windows-rs.
        unsafe {
            let factory: IWICImagingFactory =
                CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)
                    .map_err(failed)?;
            let stream = factory.CreateStream().map_err(failed)?;
            stream.InitializeFromMemory(bytes).map_err(failed)?;
            let decoder = factory
                .CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnDemand)
                .map_err(failed)?;
            let frame = decoder.GetFrame(0).map_err(failed)?;
            let orientation = frame.GetMetadataQueryReader().ok().and_then(|reader| {
                let mut value = PROPVARIANT::default();
                let orientation = reader
                    .GetMetadataByName(w!("/heifProps/Orientation"), &mut value)
                    .and_then(|()| PropVariantToUInt16(&value))
                    .ok();
                // This windows-rs PROPVARIANT is raw, without a Drop implementation.
                // Release any metadata allocation on success or conversion failure.
                let _ = PropVariantClear(&mut value);
                orientation
            });
            let (mut width, mut height) = (0u32, 0u32);
            frame.GetSize(&mut width, &mut height).map_err(failed)?;
            if width == 0 || height == 0 {
                return Err(RasterError::InvalidPixels);
            }
            reserve(width as usize, height as usize)?;
            // Straight (not premultiplied) RGBA. Without the HEVC extension the
            // pixels fail here even though the container opened.
            let rgba = WICConvertBitmapSource(&GUID_WICPixelFormat32bppRGBA, &frame)
                .map_err(|_| missing())?;
            let mut pixels = vec![0u8; width as usize * height as usize * 4];
            rgba.CopyPixels(std::ptr::null(), width * 4, &mut pixels)
                .map_err(|_| missing())?;
            oriented(RasterImage::new(width, height, pixels)?, orientation)
        }
    }
}

#[cfg(not(any(target_os = "macos", windows)))]
mod platform {
    use super::{RasterError, RasterImage};

    pub(super) fn decode(_bytes: &[u8]) -> Result<RasterImage, RasterError> {
        Err(RasterError::Heif(
            "no HEVC decoder is installed: install your distribution's libheif HEVC plugin \
             (for example libheif-plugin-libde265) to open HEIC"
                .into(),
        ))
    }
}

/// The OS path runs only when libheif has no HEVC decoder, so CI (which has
/// libde265) never reaches it through `decode`: these tests call it directly and
/// compare it with libheif.
#[cfg(all(test, any(target_os = "macos", windows)))]
mod tests {
    use crate::RasterImage;

    /// Colour conversion, lossy coding and premultiplied drawing differ between
    /// decoders, more so at low alpha; alpha itself must stay close.
    fn assert_close(decoded: &RasterImage, expected: &RasterImage, colour: u32) {
        assert_eq!(
            (decoded.width(), decoded.height()),
            (expected.width(), expected.height())
        );
        let pairs = decoded
            .pixels()
            .as_chunks::<4>()
            .0
            .iter()
            .zip(expected.pixels().as_chunks::<4>().0);
        for (i, (a, b)) in pairs.enumerate() {
            assert!(a[3].abs_diff(b[3]) <= 2, "pixel {i} alpha: {a:?} vs {b:?}");
            let tolerance = colour + 255 / u32::from(b[3].max(1));
            for c in 0..3 {
                assert!(
                    u32::from(a[c].abs_diff(b[c])) <= tolerance,
                    "pixel {i} channel {c}: {a:?} vs {b:?}"
                );
            }
        }
    }

    /// A HEIC as macOS itself writes one (HEVC Main, 4:2:0, alpha as an
    /// auxiliary image), the kind users open. The checked-in fixture is lossless
    /// 4:4:4, an HEVC profile Apple's decoder may not support.
    #[cfg(target_os = "macos")]
    #[allow(unsafe_code)] // ImageIO encoder FFI.
    fn apple_heic(width: usize, height: usize, pixels: &[u8]) -> Vec<u8> {
        use objc2_core_foundation::{CFMutableData, CFString};
        use objc2_core_graphics::{
            CGBitmapContextCreate, CGBitmapContextCreateImage, CGColorSpace, CGImageAlphaInfo,
            CGImageByteOrderInfo, kCGColorSpaceSRGB,
        };
        use objc2_image_io::CGImageDestination;

        let mut premultiplied = pixels.to_vec();
        for p in premultiplied.as_chunks_mut::<4>().0 {
            for c in 0..3 {
                p[c] = ((u32::from(p[c]) * u32::from(p[3]) + 127) / 255) as u8;
            }
        }
        // SAFETY: kCGColorSpaceSRGB is a valid constant name.
        let srgb = CGColorSpace::with_name(Some(unsafe { kCGColorSpaceSRGB })).unwrap();
        let info = CGImageAlphaInfo::PremultipliedLast.0 | CGImageByteOrderInfo::Order32Big.0;
        // SAFETY: the buffer is width × height × 4 bytes and outlives the context.
        let context = unsafe {
            CGBitmapContextCreate(
                premultiplied.as_mut_ptr().cast(),
                width,
                height,
                8,
                width * 4,
                Some(&srgb),
                info,
            )
        }
        .unwrap();
        let image = CGBitmapContextCreateImage(Some(&context)).unwrap();
        let data = CFMutableData::new(None, 0).unwrap();
        let heic = CFString::from_static_str("public.heic");
        // SAFETY: valid data, type identifier and image; no options.
        unsafe {
            let destination = CGImageDestination::with_data(&data, &heic, 1, None)
                .expect("macOS can encode HEIC");
            destination.add_image(&image, None);
            assert!(destination.finalize(), "HEIC encoding failed");
        }
        data.to_vec()
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn imageio_reads_heic_like_libheif() {
        let (width, height) = (64, 32);
        let pixels: Vec<u8> = (0..height)
            .flat_map(|y| {
                (0..width).flat_map(move |x| {
                    [
                        (x * 4) as u8,
                        (y * 8) as u8,
                        128,
                        if x < 32 { 255 } else { 160 },
                    ]
                })
            })
            .collect();
        let heic = apple_heic(width, height, &pixels);
        assert_eq!(crate::heif::detect(&heic), Some(crate::RasterFormat::Heif));
        let expected = crate::heif::decode(&heic).expect("libheif decodes Apple's HEIC");
        let decoded = super::decode(&heic).expect("ImageIO decodes HEIC");
        assert_close(&decoded, &expected, 6);
        let source = RasterImage::new(width as u32, height as u32, pixels).unwrap();
        assert_close(&decoded, &source, 24);
    }

    /// PNG is built into WIC, so CI can exercise actual decoding even without HEVC.
    #[cfg(windows)]
    #[test]
    fn wic_decodes_builtin_png_without_hevc_extensions() {
        let source = RasterImage::new(
            2,
            2,
            vec![
                255, 0, 0, 255, 0, 255, 0, 160, 0, 0, 255, 255, 64, 96, 128, 255,
            ],
        )
        .unwrap();
        let png = crate::encode(&source, crate::RasterFormat::Png).unwrap();
        assert_eq!(super::decode(&png).unwrap(), source);
    }

    /// Hosted Windows runners lack the Store HEVC extension: then the error must
    /// tell the user what to install.
    #[cfg(windows)]
    #[test]
    fn wic_reads_heic_or_names_the_missing_extensions() {
        const FIXTURE: &[u8] = include_bytes!("../tests/fixtures/gradient-8x4-alpha.heic");
        match super::decode(FIXTURE) {
            Ok(decoded) => {
                let expected = crate::heif::decode(FIXTURE).expect("libheif decodes the fixture");
                assert_close(&decoded, &expected, 6);
            }
            Err(error) => assert!(error.to_string().contains("Microsoft Store"), "{error}"),
        }
    }
}
