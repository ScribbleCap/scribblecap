# SVG as background (M6-2)

An SVG file can be opened, dropped or pasted like any image. It is rasterised
**once**, when it is opened, at a resolution the user chooses. After that it is an
ordinary background: you annotate it, Save writes an editable PNG, and Export flat
writes a plain PNG. The source SVG is never written.

## Choices and why

| Choice | Decision | Why |
|---|---|---|
| Renderer | `resvg` 0.51.0 (`usvg` parser, `tiny-skia` 0.12 rasteriser) | Pure Rust, same on all three OSes, no system libraries. `tiny-skia` 0.12 is already used by `core`. Apache-2.0 OR MIT. |
| Features | `text` and `system-fonts` only (no `memmap-fonts`, no `raster-images`) | SVG text renders with installed fonts. No memory-mapped font files. Embedded `data:` PNG images and nested SVGs still work, because `tiny-skia` decodes PNG itself. Embedded JPEG, GIF and WebP images are skipped. |
| Vector or raster | **Rasterise on open** | Every tool (privacy edits, crop, rotate, export, editable PNG) already works on a raster background. Keeping vectors would need a new background kind in the document format and in every renderer. |
| Document format | **No change, no version bump** | The background is stored as the PNG resource it became. The DPI only matters at open time, so it is not stored. Reopening the editable PNG gives the same pixels. |
| DPI | Chosen in the status bar (**SVG** menu): 0.75×, 1×, 1.5×, 2×, 3× or 4× (72–384 DPI). The default is 2× (192 DPI), sharp on high-density screens. | 96 DPI maps one SVG user unit (a CSS pixel) to one image pixel. Absolute units (`in`, `mm`, `pt`) scale too: a `1in` wide SVG at 300 DPI is 300 pixels wide. The choice is remembered on this device and applies to the next SVG. |

## API (`scribblecap-formats`)

```rust
use scribblecap_formats::{decode_svg, is_svg, svg_size};

let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="20"/>"#;
assert!(is_svg(svg));
assert_eq!(svg_size(svg, 192.0)?, (20, 40));
let image = decode_svg(svg, 192.0)?; // RasterImage, straight-alpha RGBA8
# Ok::<(), scribblecap_formats::SvgError>(())
```

Unpainted areas stay transparent. Pixels are converted from `tiny-skia`'s
premultiplied alpha to the straight alpha that `RasterImage` uses.
`.svgz` (gzip) input is accepted.

## Security and limits

SVG is untrusted input. The decoder:

- **Never loads external resources.** It ignores any `href` that is not a `data:`
  URL (file paths, `file:`, `http(s):`). It sets no resource directory, so nothing
  is resolved relative to the SVG or the working directory. External CSS and
  remote fonts are not supported by `usvg`.
- **Limits the input**: at most 32 MiB of source (the app reads at most 512 MiB
  from disk before this check).
- **Limits the output before allocating it**: at most 16,384 pixels per side and
  64 Mi pixels in total (256 MiB of RGBA8, the app's display limit). It rejects a
  DPI that would go over these limits and asks for a lower one.
- **Limits the structure**: element nesting is capped at 256, below `usvg`'s
  default of 1024. `roxmltree` rejects XML entity expansion attacks ("billion
  laughs").
- **Accepts only 24–1200 DPI.** The UI offers 72–384; Rust checks the range again.

**Time limit:** `resvg` cannot be cancelled while it renders. Render time is
bounded by the output-size limit and the parser's structure limits, not by a
timer. Decoding runs on a blocking worker thread, so the window stays responsive.
A very complex but small SVG (for example, many heavy blur filters) can still take
a few seconds.

## App integration

- **Open** (`Ctrl/⌘ O`) lists `.svg` and `.svgz`. **Drop** and **Paste** use the
  same bounded decoder. Paste first reads a clipboard image. If the clipboard holds
  SVG markup as text instead (what many vector editors copy), it decodes that.
- The file is recognised by its content, not its extension. Raster signatures
  never start with `<` or the gzip magic bytes, so an SVG check cannot take over a
  PNG/JPEG/... file.
- An opened SVG is not editable. **Save** therefore asks for a new `.png` and never
  writes over the SVG, as for any non-editable source.
- The browser-only development preview opens rasters only. SVG needs the desktop
  app.

## Verification

- `cargo test -p scribblecap-formats` covers:
  - several DPIs and absolute units, straight alpha
  - DPI range, oversized output (per side, per area, high DPI) and oversized source
  - malformed input, entity expansion and deep nesting
  - external `href`s not loaded, while `data:` images render
  - format detection
  - an annotate → flat PNG export golden
    (`crates/formats/tests/golden/svg-annotated.png`, shapes only so it does not
    depend on installed fonts)
- `cargo test -p scribblecap-app` checks that an `.svg` opens at the chosen DPI
  and is not editable, rejects an invalid DPI, and that Save never targets the SVG.
- `ui/src/lib/svg-dpi.test.ts` covers the DPI choice, its storage and validation.
  `bridge.test.ts` checks that Open, Paste and Drop send the chosen DPI.

### Dependencies added

`resvg`, `usvg` 0.51.0 and their lockfile additions. Licences are read from the
crates' published manifests. All allow MIT, Apache-2.0 or Zlib distribution, which
is compatible with the project's MIT OR Apache-2.0 licence: `data-url`, `euclid`,
`fearless_simd`, `filtra`/`filtra_core`/`filtra_kernels`/`filtra_types`,
`font-types`, `kurbo`, `polycool`, `read-fonts`, `roxmltree`, `simplecss`, `skrifa`,
`svgtypes` (MIT OR Apache-2.0); `float-cmp`, `fontconfig-parser`, `fontdb`,
`harfrust`, `imagesize`, `pico-args`, `rgb`, `xmlwriter` (MIT);
`unicode-vo` (MIT/Apache-2.0); `slotmap` (Zlib); `bytemuck_derive`
(Zlib OR Apache-2.0 OR MIT).
