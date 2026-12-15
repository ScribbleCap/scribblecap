# PDF support

## Open and render (M6-3)

Install the renderer with `python3 scripts/setup-pdfium.py`, then run the app using
the normal source instructions. Packaged releases include that same pinned runtime
and its licence notices. An absolute `SCRIBBLECAP_PDFIUM_PATH` can select a compatible
shared library for development. Missing or incompatible runtimes produce an error
without replacing the current image. Password-protected files must be unlocked
before opening. Corrupt PDFs are rejected by PDFium.

Open or drop a PDF in the desktop app. A page sidebar provides neighbouring
thumbnails, Previous/Next, and a page-number field; PageUp/PageDown also navigate
when focus is in the viewport. Only the selected page and nearby thumbnails render,
so a 100-page document does not allocate 100 page-sized bitmaps. Existing standard
annotations are displayed by PDFium as page content for now.

M6-4 adds drawing tools, text, stamps, styles and selection on each page.
Annotations and undo/redo remain independent when navigating pages. Raster canvas
transforms and content privacy edits remain disabled for PDFs. Copy, Share, drag-out and Export flat produce the current
page as an image. Save remains disabled until standard PDF saving in M6-5; Export flat produces a PNG of the current annotated page.
Page previews render at two pixels per PDF point, up to 4096 pixels wide; zoom
scales this preview. Per-page editing and native PDF saves are later milestones.

The native source PDF stays in Rust. A session token rejects results from a PDF
that has since been replaced. Failed opens retain the previous document. Limits:
512 MiB input, 10,000 pages, and 64 Mi pixels / 16,384 pixels per render dimension.

## Renderer and distribution

The native `scribblecap-pdf` crate uses `pdfium-render` 0.9.7 (MIT OR Apache-2.0),
with thread-safe bindings and the 8179 API surface. Rendering is serialized; core
and core-wasm remain free of PDF and OS dependencies. SCIM v2 flag 2 identifies
a read-only PDF page; source PDF bytes never cross IPC.

The installer pins PDFium chromium/8206 archive SHA-256 digests for macOS arm64/x64,
Windows x64 and Linux x64. It bundles the BSD-3-Clause licence and supplied third-party
notices, rejects changed or oversized archives, and extracts only regular library
and licence files. It does not enable V8 or XFA. Unsupported architectures need a
compatible runtime supplied explicitly. Library loading uses app resources, a debug
source resource or the absolute development override, never the working directory.

## Verification

- Run the usual UI and Rust checks from AGENTS.md.
- Run the actual renderer checks with
  `SCRIBBLECAP_PDFIUM_PATH=/absolute/path/to/library cargo test -p scribblecap-pdf -- --ignored`.
  CI installs and exercises the pinned runtime on macOS, Windows and Linux.
- Render the original fixture for visual checks with
  `SCRIBBLECAP_PDFIUM_PATH=/absolute/path/to/library cargo run -p scribblecap-pdf --example pdf_preview`.
- The two-page test fixture is original code-generated vector artwork (solid red
  portrait page, solid blue landscape page), with no external artwork or fonts.
- [ ] Desktop: open a multi-page PDF; verify portrait/landscape sizes, transparency,
  existing annotations, page-number entry and thumbnails at 800 px and 1100 px.
- [ ] Desktop: test a 100-page PDF; navigation remains responsive, without loading
  all pages into full-resolution bitmap memory.
- [ ] Desktop: corrupt, password-protected and oversized PDF failures preserve the
  previous document. Opening an image or capture clears PDF navigation.
- [ ] Desktop: Copy/Export/drag-out show only the current page; drawing, privacy,
  canvas transforms and Save remain disabled in viewing mode.

## Next milestones

M6-4 adds per-page tool state and session undo. M6-5 adds standard annotations with
appearance streams and an embedded editable document, preserving original bytes via
incremental updates. M6-6 must remove actual content and historical copies of secrets;
M6-7 imports supported standard annotations from other applications.

## Page annotation sessions (M6-4)

Page documents and history remain in a single core WASM session. Switching pages
retains vectors/history without caching every full-page bitmap. Opening another
file resets the page session. Dirty state includes edits on every visited page, so
Open/Paste/capture and Quit still show the unsaved-work prompt after navigating away
from an edited page. Undo/redo applies to the current page and preserves other pages.

The core protocol adds `selectPage` (page index and canvas) and `pageDocuments`
(validated per-page documents for later saves). These are UI-free session operations;
core never loads PDF bytes or calls PDFium. Shapes and their appearance use the
existing tools and core geometry. Raster-only transforms and PDF content privacy
operations are reserved for their own milestones.

- [ ] Draw on two pages; return to each, move/resize, undo and redo independently.
- [ ] Add text, arrows, marker/highlighter and original stamps on different pages.
  Copy/export each page and compare its overlay with the editor.
- [ ] Navigate away from a dirty page, then Open/Paste/capture or Quit. Verify the
  unsaved-work prompt still appears; cancelling preserves every page's edits.
- [ ] Replace the PDF with an image or another PDF; old page state must not return.

### Pending edits and discarding a PDF session

Text and pending keyboard nudges are committed before changing pages, exporting,
or asking to replace the document. Navigation controls are disabled during a
pointer gesture. Copy/export continue to render the current page through the
existing output path; exporting does not mark all PDF pages saved.

PDF Save remains M6-5. A dirty PDF's discard prompt offers Cancel and Discard,
explains that annotations on all pages will be lost, and does not offer the
unavailable Save action. Cancel is focused by default. The session-only note and
viewport keyboard help explain the limits. Privacy tools remain disabled until
real PDF content redaction is available in M6-6.

Manual checks pending: navigate while typing/nudging or dragging; copy/export
unfinished text; cancel Open/Paste/capture/Quit from a different dirty page;
check the PDF toolbar with Stamp selected and More open at 800 × 560 and 1100 px.
The merged page-session protocol and annotated sidebar thumbnails are unchanged.
