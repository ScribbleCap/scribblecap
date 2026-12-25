# Roadmap

_Each task is sized for one agent session / one pull request. Pick a task whose
dependencies are done; meet every acceptance criterion; tick it here in the same PR.
Larger work gets split into new tasks here first._

Legend: `[ ]` todo · `[~]` in progress (put your branch name) · `[x]` done

## M0 — Foundations

- [x] **M0-1 Accept the tech stack, capture, save-format and PDF plans.** _Owner: maintainer._
  All four accepted 2026-10-29; name **ScribbleCap**; GitHub org `ScribbleCap` and crate
  `scribblecap` claimed. No formal trademark search done (web search found no conflict;
  no plan to register a trademark).
- [x] **M0-2 Repository scaffold.** Deps: M0-1. Must provide the commands listed in M0-3.
  Cargo workspace with `core`, `formats`, `capture`, `cli`, `app` (Tauri 2), `ui`
  (`pdf` is added in M6); `AGENTS.md` "Commands" section filled in.
  Done when: `build`, `test`, `lint` commands documented and passing locally.
- [x] **M0-3 CI on Linux, Windows, macOS.** Can run **in parallel with M0-2**; merges
  after it (rebase onto M0-2, then confirm a green run).
  Scope: only files under `.github/` (workflows, dependabot). Do not edit other files.
  Contract with M0-2 (the scaffold provides exactly these):
  - Rust toolchain pinned in `rust-toolchain.toml`; Node version in `ui/.node-version`;
    pnpm version in `ui/package.json` `packageManager`.
  - Order: UI first (the Tauri app embeds `ui/dist`), then Rust.
    1. `pnpm --dir ui install --frozen-lockfile`
    2. `pnpm --dir ui lint` · `pnpm --dir ui test` · `pnpm --dir ui build`
    3. `cargo fmt --all -- --check`
    4. `cargo clippy --workspace --all-targets --locked -- -D warnings`
    5. `cargo test --workspace --locked`
  - Linux runner needs Tauri 2's system packages (WebKitGTK 4.1 etc.; see Tauri's
    "Prerequisites" page for Linux/Debian).
  - Workflow `.github/workflows/ci.yml`, runs on pull requests and pushes to `main`;
    jobs on `ubuntu-latest`, `windows-latest`, `macos-latest` with check names
    **`linux`**, **`windows`**, **`macos`** (the branch ruleset will require these
    names); Rust and pnpm caching.
  Done when: all three checks pass on the M0-2 scaffold; the maintainer adds the three
  checks + "require pull request" to the `main` ruleset.
  CI is implemented and green. Remaining: require pull requests and the three
  checks in the `main` ruleset (currently only deletion/force-push protection).

- [x] **M0-4 Skip CI work for documentation-only changes.** Deps: M0-3. Done in #5;
  repository-settings-only changes also skip builds (#16). See the note in `AGENTS.md`.
  Scope: files under `.github/`, plus one note in `AGENTS.md`. A pull request or push that changes only
  documentation (`**/*.md`, `docs/**`, `LICENSE*`) must not build or test, while
  every other change still runs the full checks.
  Constraint: the `linux`, `windows` and `macos` checks are (or will be) required by
  the `main` ruleset, so plain `paths-ignore` is not enough: skipped workflows never
  report, which would leave doc-only PRs blocked. Instead, a small first job detects
  whether non-doc files changed, and the three platform jobs skip their steps (but
  still report success) when they did not. Apply the same rule to `codeql.yml` if it
  runs on pull requests.
  Done when: a doc-only PR shows the three checks passing in seconds without
  installing toolchains; a PR touching code runs them in full; the rule is described
  in `AGENTS.md` (Commands section).

## First release scope

- [x] **Output and agent-check follow-ups (#5, #13, #14).** Document sandbox-safe
  pnpm runtime locks; retain five recent drag files while pinning active drags;
  allocate drag gesture IDs in Rust across page reloads; send output/transform
  pixels in binary request bodies; run full CI for crate READMEs.

v1 handles **raster images only**: PNG, JPEG, WebP, TIFF, BMP, GIF (first frame).
HEIF/AVIF, SVG and PDF follow after the first release (M6).

## M1 — Document model and file formats (no UI)

- [x] **M1-1 Write `docs/file-format.md` and implement the document model in `core`.**
  Elements: arrow, line, rect, rounded rect, ellipse, freehand (marker/highlighter),
  text (plain/bubble/label), stamp, step counter. JSON round-trip.
  Done when: schema documented; serialise → parse → equal for every element type.
- [x] **M1-2 Geometry: arrow outline.** Deps: M1-1. Use findings §5.3.
  Done when: golden tests for short, normal and long arrows at all 5 sizes.
- [x] **M1-3 Geometry: freehand smoothing + curve fitting.** Deps: M1-1. Findings §5.4.
  Done when: noisy input strokes produce smooth paths within tolerance; tests.
- [x] **M1-4 Flat renderer (tiny-skia).** Deps: M1-2, M1-3.
  Done when: golden-image tests for every element type pass on all OSes.
  Split into:
  - [x] **M1-4a Shapes and vector stamps**: arrow, line,
    rectangle/rounded rectangle, ellipse, marker/highlighter and original vector
    stamps; background compositing, clipping, alpha conversion and golden images.
    API and verification: [rendering.md](rendering.md).
  - [x] **M1-4b Text and step numbers**: deterministic bundled fonts and text layout,
    plain/bubble/label text and numbered circles, with golden images. Implemented
    using bundled Noto Sans and shared glyph paths; see and [rendering.md](rendering.md).
- [x] **M1-5 Read/write raster formats** (PNG, JPEG, WebP, TIFF, BMP, GIF first frame).
  Done when: each opens; flat save of each verified by re-opening; EXIF orientation
  applied.
  Implemented in `crates/formats`; API and export behavior: [raster-formats.md](raster-formats.md).
- _M1-6 (HEIF/AVIF) and M1-7 (SVG) moved to M6._
- [x] **M1-8 Embed/extract editable document** (`m1-8-editable-containers`) in PNG, JPEG, WebP.
  Deps: M1-1, M1-5.
  Done when: round-trip tests; files still open in the default viewer of each OS
  (manual check listed in PR).
  Merged in PR #14. The manual default-viewer checks on each OS are not yet
  recorded as done. API/wire format: [editable-containers.md](editable-containers.md).
- _M1-9 / M1-10 (re-editing files saved by Skitch) moved to Later._

## M2 — Editor MVP (images)

_UI work follows the [design review](design-review.md): its D1–D7 items are
scheduled alongside the tasks below (D1–D3 and D6a can start now)._

- [x] **D6a Drop files onto the window.** Native single-image drops share the bounded
  Open pipeline; failed drops preserve the document and listeners are cleaned up.

- [x] **M2-1 App shell**: open file, paste image from clipboard,
  window, zoom/pan. Framework: Svelte 5.
  Behavior and validation: [app-shell.md](app-shell.md).
- [x] **M2-2 Tools**: arrow, line, rect, rounded rect, ellipse. Selection, move, resize,
  delete. Deps: M1-4.
  Core runs in the UI as WebAssembly;
  behaviour and protocol: [editor.md](editor.md). Includes design-review D4 (layout)
  and D7 (cursors and panning).
- [x] **M2-3 Marker and highlighter.** Deps: M1-3. Core-filtered strokes,
  selection/move, translucent highlighter and undo; see [editor-tools.md](editor-tools.md).
- [x] **M2-4 Text**: plain, bubble, label attached to a shape.
  Inline typing, editing, wrap handle; labels move and delete with their shape.
  See [editor-tools.md](editor-tools.md#text-m2-4).
- [x] **M2-5 Colour and size pickers**, keyboard shortcuts for every tool.
  Includes native menus and selected-annotation styling; see [editor-tools.md](editor-tools.md).
- [x] **M2-6 Undo/redo** for every operation. Snapshot history in `core`; see
  [editor.md](editor.md#undo-and-redo).
- [x] **M2-7 Crop, resize, expand canvas, rotate/flip.**
  Current-session annotations remain editable; each transform is one undo step.
  Crop discloses clipping with optional hidden-annotation deletion. Imported editable
  files remain blocked (separate follow-up). See [canvas-transforms.md](canvas-transforms.md).
- [x] **M2-8 Pixelate and redact** (destructive; original replaced in stored resource).
  Background-only privacy edits preserve annotations and session undo;
  extraction regression tests cover current-resource-only saves.
- [~] **M2-9 Copy, drag-out, save / save as** in every supported format.
  Current annotations render through core. Save defaults to editable PNG; Save As
  also offers editable JPEG/WebP. Plain photos are never overwritten automatically;
  Export writes a flat PNG, JPEG, WebP, TIFF, BMP or GIF.
  Atomic writes, native drag-out and binary pixel requests implemented. Desktop clipboard,
  dialogs and drag delivery smoke checks remain on all three OSes; see [app-shell.md](app-shell.md).
- [x] **M2-10 Stamps and step counters.** Newly authored Signal vector set,
  placement, resize, renumbering, undo and rendering golden; see [editor-tools.md](editor-tools.md).

## M3 — _moved to M6 (PDF annotation after the first release)_

## M4 — Capture

- [x] **M4-1 `capture` trait + macOS backend** (ScreenCaptureKit, macOS 14+).
- [x] **M4-2 Windows backend** (Windows.Graphics.Capture, Windows 10 2004+).
  Display/window/region capture, native enumeration, own-window exclusion and
  RGBA readback. API, limitations and interactive validation checklist:
  [windows-capture.md](windows-capture.md).
- [x] **M4-3 Linux X11 backend** (x11rb; Wayland sessions report unsupported). Built
  and tested by Linux CI; capture itself still needs a manual check on a real X11 desktop.
- [ ] **M4-4 Linux Wayland backend** (xdg-desktop-portal).
  Screenshot portal implementation supports interactive `capture_screen(None)`;
  explicit IDs, enumeration and desktop-coordinate regions remain unsupported.
  Host tests and Linux cross-compilation cover the implementation; real Wayland
  desktop approval/cancellation checks remain pending. See [wayland-capture.md](wayland-capture.md).
- [ ] **M4-5 Capture inside the app**: Capture button and menu (region, window, full
  screen, previous region, timer), own selection overlay on macOS/Windows/X11,
  portal capture plus crop in the editor on Wayland, capture folder, optional
  auto-save, unsaved-work prompt. Automated tests pass; the manual desktop
  checklist in [app-shell.md](app-shell.md#capture-m4-5) is still to be run
  (mixed DPI, Windows and X11 overlay placement, Wayland portal, macOS permission).
- [~] **M4-6 Global hotkey / tray icon**, `app capture` CLI command.
  Tray/menu-bar requests, configurable native/Wayland portal shortcuts, guarded
  close/quit and single-instance CLI implemented. Requests wait for a fresh listener
  after main-page reloads; regression tests cover queue ordering and overlay loads.
  Real desktop checklist pending;
  see [app-shell.md](app-shell.md#background-capture-m4-6).

## M5 — v1 polish

- [ ] **M5-1 Packaging and releases** via GitHub Actions: pushing a `v*` tag builds on
  macOS (arm64 + x86_64), Windows and Linux runners and uploads `.dmg`, `.msi`,
  AppImage and `.deb` to a draft GitHub Release (`tauri-action` if Tauri, else
  `cargo-dist`). Signing: Apple Developer ID + notarisation (paid account) and Windows
  signing via SignPath Foundation (free for OSS); unsigned builds are allowed until then,
  with the warnings documented. Flathub submission as a follow-up.
  Implemented by `.github/workflows/release.yml`; see [releases.md](releases.md).
  The first live tagged build and installer smoke checks remain to be recorded.
- [ ] **M5-2 Settings**, light/dark theme, HiDPI checks. Theme (system, light, dark)
  for the window and the page, default export format, default tool colour and size,
  hide-editor-while-capturing, tray/menu-bar icon visibility and reset to defaults;
  the canvas follows a display scale change without a resize. Implemented and tested;
  native theme, tray and HiDPI/mixed-DPI checks on each OS remain pending, see
  [app-shell.md](app-shell.md#settings-m5-2).
- [ ] **M5-3 Accessibility pass** (keyboard-only, screen-reader labels).
  Keyboard creation/selection/resizing, tool navigation, labels and announcements
  implemented and tested. Native screen-reader and OS menu smoke checks remain;
  see [editor-tools.md](editor-tools.md#keyboard-and-screen-reader-access-m5-3).
- [ ] **Editor feedback follow-up** (`fix/editor-feedback`): correct privacy preview
  projection, transient status expiry, concise cancellable privacy hint and menu
  dismissal. Automated tests pass; macOS maintainer re-check and native toolbar
  layout inspection remain pending; see [editor-tools.md](editor-tools.md#editor-feedback-fixes-macos-follow-up).
- [x] **M5-4 CLI**: `annotate`, `render`, `convert` with docs and examples ([cli.md](cli.md)).
- [ ] **M5-5 System share** on macOS and Windows: a **Share…** item in the Share menu
  opens the operating system's share sheet with the annotated image (macOS
  `NSSharingServicePicker`; Windows `DataTransferManager` share UI). Linux has no
  standard share sheet (no `xdg-desktop-portal` share interface), so the item is hidden
  there; Copy, Save and drag-out cover it. Tauri has no desktop share API, so this needs
  native code in `app`. Done when: the
  sheet opens anchored to the Share button and shares a PNG on macOS and Windows.
  Implemented with a flat temporary PNG and native completion/cancellation cleanup.
  Windows uses its HWND-positioned panel. Desktop verification is
  pending; see [app-shell.md](app-shell.md#system-share-m5-5).
- [ ] **M5-6 Look-alike review** (before the first release): check that nothing in
  ScribbleCap copies Skitch's distinctive interface. Compare arrow styling, toolbar
  icons, stamps, typography, colour combinations and the overall editor appearance, in
  the app, the website and its browser demo. Start with the arrow: `arrow_outline` in
  `crates/core/src/geometry/arrow.rs` follows proportions measured from Skitch, and the
  browser demo draws the same shape. Done when: each area is recorded in
  [assets/README.md](../assets/README.md) as original, common practice or changed, with
  screenshots in the PR; the arrow has its own proportions and new golden files; anything
  too close is redesigned. This is a design check, not legal clearance.
- [~] **M5-7 Redaction safety** (before the first release): nothing hidden with Redact can
  be recovered from anything ScribbleCap writes. Done when:
  - tests change only the hidden pixels and get byte-identical editable saves, flat
    exports, clipboard pixels and drag-out files, for new and reopened images, after
    undo and redo;
  - after a redaction, the app says when an unredacted original is still on disk (for
    example an auto-saved capture) and names the file;
  - Pixelate is clearly marked as not safe for secrets where it is chosen;
  - the first save or drag-out with marker strokes, stamps or steps warns that they only
    cover the picture, and points to Redact and Export flat;
  - `scribblecap annotate` does not carry the source file's metadata, such as an embedded
    thumbnail or location, into the editable file;
  - the limits (old copies, backups, clipboard history, system thumbnails) are documented
    for users.
  Implemented; see [editor-tools.md](editor-tools.md#destructive-privacy-m2-8). Checks in
  the desktop app on each OS remain pending.

Release safeguards from the 2026-12-24 IP and compliance audit. Start these after the
basic pending work above (manual desktop checks in [manual-testing.md](manual-testing.md)).

- [~] **M5-8 Independent arrow, stroke smoothing and text style** (before the first
  release). Replace `arrow_outline`, the freehand point filter, the rule that picks
  black or white behind bubble text and for step digits, and any curve-fit tuning values
  that came from the reverse-engineering findings. The text outline is already removed.
  The author, human or AI session, must not have read the findings, `re-work/`, the code
  being replaced or the docs that describe its values; they work from a short behaviour
  brief. Arrow: a plain, common arrow drawn to any length and width. Smoothing: a
  published algorithm with its source cited and values chosen by our own testing. Text:
  an optional outline or shadow, off by default, whose values we choose ourselves. Done
  when: the app and the website demo use the new shapes and text style; [rendering.md](rendering.md) and
  [file-format.md](file-format.md) describe the new text style; design
  sources are recorded in [assets/README.md](../assets/README.md); golden files are
  regenerated and reviewed; strokes look smooth without lagging or missing the pointer;
  existing files still open.
- [ ] **M5-9 Third-party notices in installers** (before the first release). Generate
  the licence list from the resolved Rust and npm packages, PDFium, libheif, aom and
  fonts. Done when: every installer contains the required licence texts, copyright
  notices and libheif source information; replacing libheif is documented and tried on
  each OS; the app's Third-party notices shows the full list; the release fails if a
  notice is missing.
- [~] **M5-10 Accurate public claims and clean-room rules** (before the first release).
  Done when: redaction, privacy, "no Skitch code" and format statements in the README
  and on the website match what is implemented and tested; the rules in `AGENTS.md`
  and `CONTRIBUTING.md` no longer allow constants or formulas from decompiled code and
  no longer link to the unpublished findings file.
  Done in this repository; the website and the organisation profile still need the same
  corrections.
- [ ] **M5-11 Name and legal check** (before the first release). Done when: a basic
  search for "ScribbleCap" and the icon in the target countries' trademark registers and
  app stores is recorded; a lawyer has been consulted on the reverse-engineering
  history, LGPL packaging and codec patents.

Found while checking M5-7 by hand:

- [x] **M5-12 Show the stamp's real colour in the toolbar.** Stamps have fixed artwork
  colours, but Style still showed the last chosen colour as if it applied. Done when:
  with the Stamp tool active, or a stamp selected with Select, the toolbar shows that
  stamp's own colour and the colour choices are disabled with a short reason, also
  announced to screen readers; size still works; the previous colour returns with the
  next tool; a UI test covers each.

## M6 — After first release: HEIF/AVIF, SVG, PDF

- [x] **M6-1 HEIF/AVIF read/write** (was M1-6), including embedding the editable
  document in a `uuid` box. Uses libheif on all three OSes. HEIC/HEIF is
  read-only (no GPL-free, patent-free HEVC encoder); AVIF is read and written. Done when:
  open + save works on all three OSes or the gap is documented. Installers bundle
  libheif and aom as shared libraries, without any HEVC decoder ([raster-formats.md](raster-formats.md#heif-and-avif-through-libheif)).
- [x] **M6-2 SVG as background** (was M1-7, resvg). Done when: SVG opens at chosen DPI,
  annotates, exports PNG. See [svg.md](svg.md).

PDF annotation (was M3). Adds the `pdf` crate.

- [~] **M6-3 Open and render PDFs** (PDFium), page thumbnails, page navigation.
  Read-only viewing implemented; native desktop checklist remains in
  [pdf.md](pdf.md). Page editing and PDF saving remain separate milestones.
- [~] **M6-4 Annotate pages** with the M2 drawing tools. Per-page annotations,
  selection and undo/redo survive navigation; native desktop checks remain in
  [pdf.md](pdf.md). PDF content redaction follows in M6-6.
- [ ] **M6-5 Save as standard annotations** with appearance streams + embedded document,
  as an incremental update. Done when: output checked in Acrobat Reader, macOS Preview,
  Chrome, Firefox, Okular (screenshots in PR).
- [ ] **M6-6 Real redaction** removes underlying text/images. Done when: text
  extraction of the redacted area returns nothing.
- [ ] **M6-7 Open PDFs annotated by other apps** (editable standard annotations).
- [x] **M6-8 Read HEIC through the OS decoder.** Installers ship no HEVC decoder
  (patents). Decode HEIC/HEIF with ImageIO on macOS, WIC (with Microsoft's HEIF/HEVC
  extensions) on Windows, and the user's installed libheif plugins on Linux. Done
  when: release builds open HEIC where the OS can decode it, and show a clear
  message where it cannot ([raster-formats.md](raster-formats.md#heif-and-avif-through-libheif)).
  Verify Linux plugin loading and Windows with the extensions in the first prerelease.

## Later (not scheduled)

- **Re-edit files saved by Skitch.** Skitch 2.x saved ordinary PNG/JPEG/HEIC/PDF files
  with its editable drawing hidden inside; reading that data would let those annotations
  be edited again. Plus Skitch 1.x `.skitch` (SVG) import. Not to be started before the
  legal check in M5-11, because the format notes came from reverse engineering. Low
  priority: few such files are likely still around.

OCR copy-text, auto-redact suggestions, spotlight and magnifier, emoji/custom stamps,
snap guides, GIF/video capture, mobile.
