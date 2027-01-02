# Roadmap

Planned work only. Each task is sized for one pull request. Pick one whose
dependencies are done and meet its "Done when". Remove a task here in the pull request
that finishes it, and describe the result in the relevant doc.

Tasks marked **to verify** are implemented but still need checks on a real desktop;
the steps are in [manual-testing.md](manual-testing.md).

## First release

### Drawing

- **M5-14 Crop by dragging and one-click rotate** (to verify). See
  [editor.md](editor.md#crop-and-rotate).
- **M5-17 Shift keeps shapes straight** (to verify). See [editor.md](editor.md#tools).
- **M5-18 Named tools and a style row that hides** (to verify). See
  [editor-tools.md](editor-tools.md#colour-size-and-native-menus-m2-5).

### Files and sharing

- **M2-9 Copy, drag-out, save and save as** (to verify). See [app-shell.md](app-shell.md).
- **M5-5 System share** on macOS and Windows (to verify). See
  [app-shell.md](app-shell.md#system-share-m5-5).
- **M5-7 Redaction safety** (to verify). See
  [editor-tools.md](editor-tools.md#destructive-privacy-m2-8).
- **M5-16 Copy button in the title bar** (to verify). See [editor.md](editor.md#layout).

### Capture

- **M4-4 Linux Wayland backend** (to verify). See [wayland-capture.md](wayland-capture.md).
- **M4-5 Capture inside the app** (to verify). See [app-shell.md](app-shell.md#capture-m4-5).
- **M4-6 Global hotkey, tray icon and `capture` command** (to verify). See
  [app-shell.md](app-shell.md#background-capture-m4-6).
- **M5-15 Start screen leads with capture** (to verify). See [app-shell.md](app-shell.md).

### App

- **M5-2 Settings, themes and HiDPI** (to verify). See [app-shell.md](app-shell.md#settings-m5-2).
- **M5-3 Accessibility** (to verify): native screen readers and menus on each OS. See
  [editor-tools.md](editor-tools.md#keyboard-and-screen-reader-access-m5-3).
- **M5-20 Clearer messages, colours and Settings** (to verify). See
  [app-shell.md](app-shell.md#settings-m5-2) and [ui-design.md](ui-design.md#colours).
- **M5-21 Settings without a long scroll.** Settings is one narrow list that scrolls even on a
  27-inch display. Done when: every setting is visible without scrolling on a large display,
  grouped so it is easy to find, and small windows can still reach all of them.
- **M5-13 Quit asks about unsaved work on macOS** (to verify). See [app-shell.md](app-shell.md).
- **M5-22 Dock Quit, logout and shutdown ask about unsaved work on macOS** (to verify). See
  [app-shell.md](app-shell.md).
- **Custom title bars on Windows and Linux.** Done when: tools sit in the title bar as on
  macOS, with native window controls. See [ui-design.md](ui-design.md).

### Packaging

- **M5-1 Packaging and releases.** Done when: a first `v*` tag produces a draft release
  and each installer passes its smoke test; signing for macOS and Windows is set up, or
  the unsigned-build warnings are documented; a Flathub submission follows. See
  [releases.md](releases.md).
- **M5-9 Third-party notices in installers** (to verify): open the notices and try
  replacing libheif on each OS. See [third-party-notices.md](third-party-notices.md).

## After the first release

- **M6-3 Open and render PDFs** (to verify). See [pdf.md](pdf.md).
- **M6-4 Annotate PDF pages** (to verify). See [pdf.md](pdf.md).
- **M6-5 Save PDFs with standard annotations**, with appearance streams and the embedded
  document, as an incremental update. Done when: output is checked in Acrobat Reader,
  macOS Preview, Chrome, Firefox and Okular.
- **M6-6 PDF redaction** that removes the underlying text and images. Done when: text
  extraction of the redacted area returns nothing.
- **M6-7 Open PDFs annotated by other apps** (editable standard annotations).
- **M6-8 HEIC through the OS decoder** (to verify): Linux plugin loading, and Windows with
  Microsoft's extensions. See
  [raster-formats.md](raster-formats.md#heif-and-avif-through-libheif).

## Ideas (not scheduled)

Optional text outline or shadow, OCR copy-text, auto-redact suggestions, spotlight and
magnifier, emoji and custom stamps, snap guides, GIF/video capture, mobile.
