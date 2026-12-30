# Raster input and flat export

Implemented by `scribblecap-formats` (roadmap M1-5; HEIC/HEIF and AVIF in M6-1).
These operations handle encoded bytes and pixels; they do not render annotations,
access the filesystem or embed editable documents.

## API

```rust
use scribblecap_formats::{RasterFormat, RasterImage, decode, encode};

// In an application, obtain encoded bytes from a file or clipboard.
let pixels = RasterImage::new(1, 1, vec![255, 0, 0, 255])?;
let png = encode(&pixels, RasterFormat::Png)?;
let opened = decode(&png)?;
assert_eq!(opened.format, RasterFormat::Png);
assert_eq!(opened.image, pixels);
# Ok::<(), scribblecap_formats::RasterError>(())
```

`RasterImage::new` rejects zero dimensions, overflowing pixel counts and buffers
whose length differs from `width * height * 4`. Pixels are top-left-origin,
row-major RGBA8 with straight alpha. `pixels()` borrows them and `into_pixels()`
transfers ownership. This type does not depend on core geometry or the renderer.

`decode` identifies the container by signature (for HEIF-family files, the brands
in the leading `ftyp` box; other ISOBMFF files such as MP4 are not claimed), returns `DecodedRaster { format,
image }`, and rejects unsupported containers or corrupt input. There is no
extension-based fallback. EXIF orientation is applied to pixels and dimensions
for formats that carry it (PNG, JPEG, WebP and TIFF). HEIC/HEIF and AVIF apply
their own `irot`/`imir`/`clap` transformations instead, as the HEIF specification
requires; an EXIF orientation inside those files is not applied a second time. An
export of those pixels has no old orientation tag, so reopening does not rotate the
image a second time.

## Format behavior

| Container | Open | Flat export |
|---|---|---|
| PNG | Normalize to RGBA8 | Lossless RGBA8 |
| JPEG | Normalize to RGBA8 | Quality 90; transparency composited on white |
| WebP | Normalize to RGBA8 | Lossless RGBA8 |
| TIFF | First image; normalize to RGBA8 | Single-image RGBA8 |
| BMP | Normalize to RGBA8 | RGBA8 |
| GIF | First frame on its logical canvas | One frame, at most 256 colors, binary transparency |
| HEIC / HEIF | Primary image; alpha; any bit depth → RGBA8 | Not written (read-only, see below) |
| AVIF | Primary image; alpha; any bit depth → RGBA8 | Lossy quality 90, 4:4:4 chroma; alpha plane only when some pixel is not opaque |

JPEG and AVIF compression change pixels. GIF quantization can change colors; fully
transparent pixels remain transparent, while nonzero alpha becomes opaque.
GIF palette transparency cannot preserve hidden RGB values under transparent pixels.

Decoding retains the codec's default resource limits and rejects decoded or
normalized pixel buffers over its default 512 MiB allocation budget before creating
them. Internal codec allocations and temporary conversion buffers mean total
process memory may exceed that figure.

Input bit depths and channel layouts are normalized to RGBA8. No ICC profile
conversion is performed. Metadata, animation, extra TIFF pages and hidden payloads
are not copied into flat output. Callers that want to preserve editability must use
the M1-8 `encode_editable` API described in [editable-containers.md](editable-containers.md),
rather than treating a flat export as an editable save.

SVG is not a raster container and `decode` rejects it. `decode_svg` rasterises an
SVG at a chosen DPI into the same `RasterImage`; see [svg.md](svg.md).

## HEIF and AVIF through libheif

The maintainer chose one library for HEIC/HEIF and AVIF on every OS, rather than
each OS's own decoders (ImageIO, WIC, none on Linux), so that what opens and how it
looks is the same on macOS, Windows and Linux. This section records that choice in
place of a decision record.

**Binding.** [`libheif-rs`](https://crates.io/crates/libheif-rs) 3.0 (MIT) over
`libheif-sys` 5.3 (MIT), with default features off and `v1_17`: the crate needs
libheif ≥ 1.17 at build time, the version in Ubuntu 24.04. Newer libheif works. The
code uses only the 1.17 API, and `heif.rs` keeps all libheif calls in one module.

**Codecs.**

| Codec | Used for | Licence | Shipped |
|---|---|---|---|
| libheif | Container, colour conversion | LGPL-3.0 (library), MIT (examples) | Yes |
| libde265 | HEVC decoding (read HEIC) | LGPL-3.0 | Development and CI only; **not in installers** (patents) |
| aom | AV1 decoding and encoding (AVIF) | BSD-2-Clause + AOM patent licence | Yes |
| dav1d | AV1 decoding | BSD-2-Clause | Optional; Linux/macOS may have it |
| x265 | HEVC encoding | **GPL-2.0+** | **No.** Not compatible with an MIT/Apache app |
| kvazaar | HEVC encoding | BSD-3-Clause | No (see patents) |

**HEIC is read-only.** Every HEVC encoder that libheif can use is either GPL (x265),
which the project licence (MIT OR Apache-2.0) cannot ship, or permissive but
patent-encumbered (kvazaar), with no royalty-free licence like AV1's. `encode`
returns `RasterError::ReadOnlyFormat` for HEIC/HEIF, and the app offers AVIF for
small files with transparency. HEVC decoding has the same patent background (pools such
as Access Advance and Via LA, plus independent holders, into the 2030s), so
installers do not ship any HEVC decoder. The maintainer chose to read HEIC through
each operating system's own decoder instead (roadmap M6-8), so the patent
licensing stays with the OS vendor.

**HEIC through the OS.** `heif.rs` uses libheif for HEIC only when libheif has an
HEVC decoder (development and CI builds, which install libde265). Otherwise
`heic_os.rs` decodes it:

| OS | Decoder | When it is missing |
|---|---|---|
| macOS | ImageIO (built in since macOS 10.13) | — |
| Windows | WIC with Microsoft's *HEIF Image Extensions* and *HEVC Video Extensions* (Microsoft Store; often preinstalled by PC makers) | Error naming both extensions |
| Linux | The bundled libheif loads an installed HEVC plugin from the distribution's plugin folder (for example `libheif-plugin-libde265`) | Error naming the plugin package |

Both OS decoders report HEIF's `irot`/`imir` as an EXIF-style orientation, which
is applied to the pixels; the result is RGBA8 as from libheif. Loading Linux
plugins depends on the bundled libheif's plugin support and plugin API version,
so check it in the prerelease. Tests in `heic_os.rs` compare the OS decoders with
libheif: on macOS with a HEIC that ImageIO itself encodes (the checked-in
fixture is lossless 4:4:4, an HEVC profile Apple's decoder may not support); on Windows
they accept the missing-extension error, since hosted runners lack it.

**LGPL.** libheif (and libde265, where used) are LGPL-3.0. The app must let users replace them:
link them dynamically, or ship object files that permit relinking. The source code
itself stays MIT/Apache; only the binaries carry the obligation. How to replace the
library, and where its source is, is in
[third-party-notices.md](third-party-notices.md#replacing-libheif).

**Building on each OS.**

| OS | How libheif is found | CI setup (`.github/scripts/install-libheif.sh`) |
|---|---|---|
| Linux | `pkg-config` (`libheif.pc`); codecs are libheif plugins | `apt-get install libheif-dev libheif-plugin-libde265 libheif-plugin-aomdec libheif-plugin-aomenc`, without recommends (so no x265 plugin) |
| macOS | `pkg-config` | `brew install libheif` (Homebrew's build also links x265; ScribbleCap never calls it) |
| Windows (MSVC) | `vcpkg` crate, `VCPKG_ROOT` + `VCPKGRS_TRIPLET=x64-windows-static-md` | `vcpkg install libheif[core,libde265,aom]:x64-windows-static-md`, with vcpkg's binary cache kept between runs |

Local development needs the same packages. On Linux, include the plugin packages:
`libheif-dev` alone opens nothing.

**Release packaging.** Installers ship libheif and aom as shared libraries, so
users can replace the LGPL libheif. No HEVC code ships. `release.yml` runs
`.github/scripts/bundle-libheif.sh`, which builds them with vcpkg (pinned release
tag and commit, overlay triplets in `.github/vcpkg-triplets/`) using only
`libheif[core,aom]`; it fails the release if x265, libde265 or kvazaar appears.
The build is the same on every OS, so Linux packages no longer depend on the
distribution's libheif (Ubuntu 22.04 has only 1.12).

| OS | Where the libraries go | How the app finds them |
|---|---|---|
| Linux | `/usr/lib/scribblecap/` in the `.deb` and the AppImage, each under its SONAME | executable rpath `$ORIGIN/../lib/scribblecap`; the libraries' rpath `$ORIGIN` |
| macOS | `ScribbleCap.app/Contents/Frameworks/` (Tauri `macOS.frameworks`), ad-hoc signed | install names `@rpath/…`, executable rpath `@executable_path/../Frameworks` |
| Windows | DLLs beside `ScribbleCap.exe` (Tauri resources) | Windows DLL search order; linked through the `vcpkg` crate with `VCPKGRS_DYNAMIC=1` |

The script writes a Tauri config overlay listing the staged files and passes it to
`tauri build --config`, so development builds and CI are unchanged. The rpath flags
are target-specific (`CARGO_TARGET_<triple>_RUSTFLAGS`) and do not reach the UI's
WebAssembly build. The macOS libraries target macOS 14, as the app does.

Not verified until the first tag is pushed: the workflow only runs on `v*` tags.
Check each installer with the steps in [releases.md](releases.md) and also open a
AVIF file and export AVIF.

## Verification

`cargo test -p scribblecap-formats --locked` covers all six containers, independent
ordinary-image decoding of exports, exact lossless pixels and alpha, JPEG alpha
compositing, animated GIF first-frame selection, EXIF transforms, grayscale/16-bit
normalization, invalid pixel buffers, unsupported/truncated files and excessive
declared dimensions. `tests/heif.rs` covers HEIC decoding with alpha, AVIF round
trips with and without alpha, HEIF rotation, 10-bit input, corrupt and truncated
files, MP4 rejection and HEIC being read-only. All test inputs are synthetic. The
one checked-in file, a tiny HEIC (CI cannot encode HEIC), is described in
`crates/formats/tests/fixtures/README.md`.
