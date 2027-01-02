# App shell and file output

Svelte 5/TypeScript provides the shell inside Tauri 2; Canvas 2D displays images.

## Behavior

With no image open, the start screen (`ui/src/lib/StartScreen.svelte`) offers
**Capture a region** first, then **Open an image** and **Paste**. It names the global
capture shortcut only while one is registered, and follows changes made in Settings.
Dragging files over the window outlines the drop area. The browser preview has no
capture, so Open is the main button there.

**Open image** uses a native single-file picker. Rust's formats crate decodes PNG,
JPEG, WebP, HEIC/HEIF, AVIF, TIFF, BMP and GIF (first frame), including EXIF
orientation (HEIF rotation for HEIC/AVIF), and rasterises SVG/SVGZ at the
resolution chosen under **SVG resolution** in Settings (M6-2, [svg.md](svg.md)).
**Paste image** reads an image from the system clipboard, or SVG markup copied
as text. Text-only or unavailable clipboard
content produces a recoverable message. Copy image writes pixels only when explicitly
requested.

An image initially fits the viewport without enlarging small images. Fit repeats
that action. Clicking the percentage selects actual size (one image pixel per CSS
pixel). Zoom preserves its center/pointer anchor. While the image is fitted (after
opening, pasting or Fit), resizing the window re-fits it, as native image viewers
do; once the user zooms or pans, resize preserves zoom and shifts the image with
the viewport center. Canvas backing resolution follows device scale.

Colours follow the system light/dark setting (`prefers-color-scheme`) through
CSS tokens in `ui/src/style.css`; focus uses the system accent colour where the
webview supports `AccentColor`. The image has a soft shadow and a hairline edge so
dark images stay distinct from the dark canvas.

The current image remains after cancellation or failure. Only one input request
runs at a time; errors can be dismissed. Opening does not write source files.
Explicit Save actions write the destination.

| Input | Action |
|---|---|
| Ctrl/⌘ O | Open |
| Ctrl/⌘ V / Paste button | Paste image |
| Ctrl/⌘ C | Copy the annotated image |
| Ctrl/⌘ S / Ctrl/⌘ Shift S | Save / Save As |
| Ctrl/⌘ + or − / zoom buttons | Zoom around viewport center |
| Ctrl/⌘ 0 / Fit | Fit |
| Ctrl/⌘ 1 / percentage | Actual size |
| Arrow keys | Pan (move the selection when one exists, see [editor.md](editor.md)) |
| Scroll / Space + drag / middle-button drag | Pan (left-button drag draws or selects since M2-2) |
| Ctrl/⌘ + scroll/pinch | Zoom around pointer |

Shortcuts avoid editable controls. Toolbar buttons expose labels, disabled/focus
states; the viewport is focusable for keyboard editing and panning.

## Copy, save and drag-out

Copy (its own title-bar button, or Ctrl/⌘ C), Save (Ctrl/⌘ S) and Save As
(Ctrl/⌘ Shift S), both in the Share menu, use the
current WASM core document and source RGBA pixels. Rust's core renderer produces
the complete image; selection handles and viewport zoom are excluded. The Share
menu also offers Export flat. Output operations serialize with input and editing,
and cancellation or failure leaves the current image and annotations intact.

Save defaults to an editable PNG for a new image. Save As also offers editable
JPEG and WebP; its destination's extension selects the container. A filename without
an extension becomes PNG. Subsequent Saves keep that destination and format.
An opened ScribbleCap editable PNG, JPEG or WebP can be saved in place; a plain
photo (including a plain PNG) or pasted image first gets a dialog suggesting
`<name>.png`, so Save never automatically replaces the original. Save As always asks.
JPEG uses quality 90 and composites transparency on white; PNG and WebP preserve
transparency and lossless pixels. Every editable save retains the normalized PNG
background and annotations, including when there are no annotations yet.

Export flat offers PNG, JPEG, WebP, AVIF, TIFF, BMP and GIF as separate file types. Its
initial format and suggested extension follow Settings; an explicitly typed supported
extension wins. A name without an extension uses that initial format. TIFF, BMP and
GIF are flat-only and cannot be chosen for editable Save. Encoding completes before
a same-folder temporary file is written, synced and atomically persisted. A replaced
file keeps its permissions; a new file gets 0644 on macOS and Linux.

Imported editable documents and their binary resources are preserved. This session
adds annotations above the imported preview; new element IDs are remapped before
merging them into the original document. Imported elements cannot yet be selected
in the UI. Damaged imported metadata is an error, rather than silently treating the
file as flat. Export flat refuses to replace existing editable or damaged files,
including when reached through an alias, and keeps the Save destination unchanged.

The thumbnail tab at the image corner starts a native PNG file drag while the
primary button is held. It includes current annotations and editable data. Releasing
before preparation finishes cancels dispatch. Keyboard activation copies instead.
Rust allocates gesture IDs so cancellation continues to work after a webview reload.
The newest five share directories remain available for asynchronous recipients;
older directories are removed once their native drag has also finished.

Runtime smoke checks remain required on macOS, Windows and Linux: paste an image,
draw an arrow, copy into another application; save/reopen editable PNG, JPEG and
WebP, then Save again without a dialog; export flat TIFF, BMP and GIF; drag into a file manager and a chat/email application;
cancel Save As; verify a failed save preserves the original. GTK delivery requires
a real Linux session, in addition to passing Linux CI.

## Native pixel boundary

`shell_open_image` accepts no JavaScript file path. It reads only the native picker
selection. `shell_paste_image` exposes image input only. Operations use a blocking
worker; cancellation is an empty response. Nonempty responses contain:

`SCIM`, version/width/height/name-length (u32 little-endian), UTF-8 basename, RGBA8.
Version 1 has a 20-byte header. Version 2 adds a flags word at byte 20 (24-byte
header), whose bit 0 identifies an imported editable document held by the native
session. Unknown flags and versions are rejected.

The frontend validates the packet before replacing its state. Tauri's raw response
can arrive as ArrayBuffer or a byte array on WebKit; both are supported. This is an
in-process transport, not a saved file format.

Copy, save, drag, privacy edits and canvas transforms send pixels through Tauri's raw binary
request body. The `SCOP` version 1 envelope contains a 12-byte header (magic,
u32 little-endian version and metadata byte length), UTF-8 JSON metadata, then
straight RGBA8 bytes. Dimensions and command-specific options live in metadata;
pixels are never expanded into a JSON number array. Both sides enforce the
256 MiB pixel limit, exact dimensions and a 16 MiB metadata limit. Rust rejects
JSON request bodies and unsupported packet versions. See the
[4K preparation benchmark](pixel-ipc-benchmark.md).

Encoded reads are limited to 512 MiB; display pixels to 256 MiB (roughly 67 million
pixels). The formats decoder has its own limits. Source data, decoded pixels,
transport buffers and canvases can coexist: these are not total memory limits.
Frontend plugin commands receive no general filesystem or clipboard-text
permissions. Purpose-built output commands perform native dialog-selected writes.

The browser-only development preview uses a file input and browser-supported codecs
and clipboard APIs. It is useful for layout testing but does not replace desktop
format/clipboard testing. Native saving and drag-out require the desktop app;
imported annotation selection is later integration work.

## Validation

Run the commands in `AGENTS.md`: UI install/lint/test/build before workspace Rust
checks. The build includes Svelte diagnostics. Tests cover native transport variants,
transform anchors/bounds, cancelled/error/duplicate input requests, shortcuts and
redraws. Rust tests cover bounded reads, codec input and packet framing.

For a local macOS package: `pnpm --dir ui tauri build --debug --bundles app`.
Native smoke checks cover opening, cancelling, known-image paste, zoom/pan and
recovering from failure. Record native QA limitations and OS results in the PR;
Windows/Linux runtime behavior still needs testing on those OSes.

2026-10-30 macOS validation: a debug `.app` was built and its native window/controls
inspected. The maintainer confirmed Open image and Paste image both work after the
WebKit byte-array transport fix. Automated native UI capture became unreliable
(ScreenCaptureKit stream error), so zoom/drag/resize behavior is covered by the UI
interaction/transform tests rather than claimed as fully automated native QA.

## File drops (D6a)

Drop one image (raster or SVG) anywhere on the window to open it. Native OS paths enter the same
bounded decoder as Open; JavaScript cannot supply a filesystem path. A failed or
multiple-file drop leaves the current image and annotations intact. Browser-only
preview supports one dropped Blob. Native drop delivery still needs desktop smoke tests.

## Raster canvas transforms (M2-7 milestone)

The Canvas menu provides crop, resize, transparent expansion, quarter-turn rotations
and flips through the shared core implementation. Dimensions use source pixels,
independent of zoom. Transforms fit the new raster and never write files by themselves.

Current-session annotations remain editable through transforms, with one undo step
restoring the canvas, original pixels and annotation parameters together. Crops
report hidden or partly clipped annotations and keep them unless explicitly deleted.
Transforms remain disabled for imported editable images and read-only PDF previews;
see [canvas-transforms.md](canvas-transforms.md).

## Privacy session replacement

`shell_privacy_image` sanitizes the background while preserving annotation elements.
It returns a u32 little-endian session revision followed by a SCIM image packet.
`shell_restore_privacy` switches native background snapshots for session undo/redo.
Only the active session's resources enter output; old snapshots are not serialized.
Both commands allocate their response before changing the current native session.
See [editor-tools.md](editor-tools.md) for limits and behavior.

## Capture (M4-5)

The Capture button (top left of the title bar) captures a region. Its menu offers
**Window**, **Full screen**, **Previous region** and **Timer** (3, 5 or 10 s), and
**Settings**.

- **Region / Window (macOS, Windows, X11).** The editor window hides, every display is
  captured, and one full-screen overlay per display shows the frozen picture. Drag to
  select a region, or hover and click a window; the result is cropped from the frozen
  pixels. Escape or a right click cancels and restores the editor. If an overlay page
  does not report ready within 10 s the capture is cancelled.
- **Full screen** captures the display under the pointer without an overlay.
  **Previous region** re-captures the last region while that display keeps the same
  ID, bounds and scale; otherwise it opens the Region overlay. It is disabled until a
  region has been captured in this session.
- **Timer.** The editor hides and a small countdown badge shows in a corner of the
  display under the pointer. The freeze happens when it ends, so menus opened
  meanwhile are captured. When the countdown ends the screen is frozen and the Region
  overlay opens (on Wayland the portal request is sent instead). Escape or a click
  on the badge cancels.
- **Wayland.** Region and Full screen send one portal request; the system dialog
  chooses what to capture, and the user crops in the editor. Window and Previous
  region are disabled. Timer waits, then sends the request.
- **Capture folder and auto-save.** Captures use one remembered folder, asked for the
  first time it is needed and again if it disappears or is not writable. Settings
  (`settings.json` in the app config folder) hold the folder and *Auto-save captures*
  (off by default). Off: the first Save writes `<folder>/Screenshot <date time>.png`
  (editable PNG) without a dialog; later Saves overwrite it; Save As starts in the
  folder. On: each capture is written on arrival. Existing files are never overwritten
  by a new capture (milliseconds are added to the name).
- **Unsaved work.** Capture, Open, Paste and Drop first ask **Save… / Discard / Cancel**
  when the image has unsaved changes. The prompt is modal. An untouched capture is
  replaced without asking, even with auto-save off.
  Privacy edits (Pixelate, Redact) and their undo/redo count as unsaved work like any
  other edit; undoing back to the last saved state is clean again. While the prompt
  or Settings is open, editor shortcuts, native menu commands and drops are ignored.
- **Captures and privacy edits.** A capture starts with fresh privacy history, like
  any newly opened image. A privacy edit, or its undo/redo, clears both the in-place
  save target and the capture-folder save, so the next Save asks where to write;
  an earlier auto-saved capture file is never overwritten with different pixels
  without asking.
- **Errors.** A permission error (macOS Screen Recording, or a cancelled portal)
  shows text naming System Settings > Privacy & Security > Screen & System Audio
  Recording; there is no link yet. A folder that does not support new-file creation
  by hard link (some exFAT or network shares) shows the save error.

### Manual desktop checklist (not yet run)

- [ ] macOS: permission prompt on first capture; Retina and non-Retina displays side
  by side, selection lands on the right pixels.
- [ ] Windows: mixed-DPI displays; overlay covers each display exactly.
- [ ] X11 without a compositor: overlays appear and cover the displays.
- [ ] Wayland: portal dialog, approval and cancellation; crop in the editor.
- [ ] Timer with a menu opened during the countdown: menu is in the picture, badge is not.
- [ ] Unplug a monitor, then Previous region: falls back to the Region overlay.
- [ ] Read-only capture folder: asks for another folder; no loop.
- [ ] Auto-save on and off: files and names as above, no overwrites; Alt+F4 on an
  overlay restores the editor.

## Background capture (M4-6)

The tray/menu-bar menu offers Region, Window, Full screen, Previous region, 3/5/10 s
Timer, Show editor, Settings and Quit. Previous region enables after a region is
captured; Wayland keeps Window/Previous unavailable. The default global region key
is Command+Shift+2 on macOS, Control+Shift+2 on Windows/Linux. Settings accepts
plugin shortcut spelling such as CmdOrCtrl+Shift+Digit2; failures (including an
occupied key) are shown rather than stopping app startup. On Wayland a supporting
GlobalShortcuts portal asks for approval and may choose the actual shortcut; its
registered description is displayed. No portal means that setting is disabled.

Closing hides the editor only when a tray exists and “Keep running in the tray/menu
bar when the window is closed” is on. This defaults on for supported Windows/macOS
and Linux trays; without a Linux StatusNotifier watcher (for example stock GNOME),
no tray is created and closing quits normally. No crash or forced hidden window.
The document remains in memory when hidden. Show editor restores it. Quit always
uses the existing Save/Discard/Cancel guard before anything can be discarded,
cancels capture and waits for ongoing work. macOS can hide the Dock icon while a
menu-bar icon is available. Settings live in the same JSON file as capture settings.

On macOS, **ScribbleCap → Quit ScribbleCap** (Cmd+Q) takes the same route as the
tray's Quit, directly from Rust, so it also works while a dialog is open; a request
made while the unsaved-work prompt is showing does not open a second one. If the
editor page is not listening yet, Quit waits for it; a second Quit then exits at
once, so a page that never loads cannot keep the app running.

Dock → Quit, logout, restart and shutdown send Cocoa's `terminate:` instead. AppKit then
asks the application delegate `applicationShouldTerminate:`, which tao does not implement,
so `app/src/quit_macos.rs` adds it to tao's delegate class at startup (M5-22):

- **Dock → Quit** (no quit reason in the Apple event) is cancelled and follows the Cmd+Q
  route. A second Dock → Quit while the prompt shows changes nothing.
- **Logout, restart and shutdown** (the event has a `kAEQuitReason`) wait for the page's
  answer. Save and Discard let them continue; Cancel, a failed or cancelled save, or
  another unsaved-work prompt that is already open stops them. macOS gives up by itself
  if no answer comes.

Tray/hotkey/CLI requests wait for the editor's listener-ready handshake, then use
its existing unsaved-work prompt and the existing Rust capture/countdown flow.
They work with the editor hidden or unfocused. Starting a main-page load clears readiness, including on reload; requests received
while it loads remain in the bounded queue until the new listener acknowledges
readiness. A reload also pauses an in-progress queue drain before its next request.
Capture overlay page loads leave editor readiness unchanged.
The app executable's CLI is documented
separately in [cli.md](cli.md#desktop-app-capture-entry-point).

### Manual background checklist (pending)

- macOS: use the region shortcut from another app; approve Screen Recording if
  needed; verify timer, previous region and every menu item; switch system theme;
  hide/show the Dock icon; close to menu bar and Show editor; click the visible Dock
  icon to reopen and focus the hidden/minimized editor; test Cmd+Q with clean
  and dirty images and Save/Discard/Cancel. Check the default does not conflict
  with custom shortcuts on the test machine (OS screenshot defaults use 3/4/5).
- Windows: verify tray icon/theme/menu, shortcut from another app, occupied-key
  failure/rebinding, close-to-tray and Show editor; Quit while dirty and while a
  timer/capture is active; first-instance and forwarded CLI capture requests.
- Linux X11: check an AppIndicator/StatusNotifier tray desktop and a no-tray desktop;
  no tray must disable keep-running and leave close/quit usable; check shortcuts,
  rebinding and single-instance CLI forwarding. Verify desktop-specific icon support.
- Wayland: test a desktop with GlobalShortcuts portal, approve/reject the request,
  verify the reported trigger fires once, change it and verify old sessions close;
  test a desktop without the portal and confirm the disabled reason in Settings.
- Every OS: dirty annotations must survive cancelled background capture and Quit;
  verify capture never proceeds before the Save/Discard/Cancel decision. Launch
  CLI before the page is ready and while an instance is hidden. Then reload the
  editor page while issuing CLI requests and confirm queued requests
  arrive after its new listener is ready; overlay creation must not pause delivery.
  Launch with an unknown argument on Windows: the editor opens and displays usage
  instead of exiting silently. Repeat with an instance already running. Duplicate requests
  must not start simultaneous captures. Verify settings survive restart and old
  two-field settings files load. None of these native checks is claimed by unit tests.

## System share (M5-5)

On macOS and Windows, **Share → Share…** renders the current annotated image as a
flat PNG through the same renderer as Copy. It opens the native sharing panel;
it does not save or alter the opened file, mark the document saved, or embed the
editable document or undo history. Cancel silently returns to the editor. Failures
appear in the usual dismissible error message. Linux hides Share…; Copy, Save,
Export and drag-out remain available.

macOS anchors the picker to the Share button. Windows opens the panel for the main
window; Windows chooses its position. Windows requires version 10 2004 or newer
for cancellation notifications. The temporary `ScribbleCap.png` lives in a private,
unique OS temporary directory until completion/cancellation (or normal app exit).
It can remain after a crash. Destination applications and the OS control their own
copies. Undoing a privacy edit restores the previous pixels; apply/redo redaction
before sharing when needed.

### System share desktop checklist (pending)

- [ ] macOS: annotated image, including marker, text and a privacy edit; Share…
  opens below the Share button at normal and Retina scaling, including after
  resizing the window. Check light and dark appearance.
- [ ] macOS: AirDrop, Messages and Mail each receive a readable flat PNG with the
  expected pixels. Cancel the picker and each destination without an error.
- [ ] Windows: Nearby Share and Mail receive the expected PNG; check the HWND panel
  on mixed-DPI displays. Cancel before and after selecting a destination.
- [ ] Both: inspect the temporary directory while transferring; it exists during
  the transfer and disappears after success/cancel. Repeat sharing, close normally,
  and verify no retained temporary directories remain.
- [ ] Both: simulate an unavailable destination/panel; the editor reports an error
  and permits retry. Share never writes the opened file or clears unsaved changes.
- [ ] Linux: Share… is absent; Copy, Save, Export and drag-out still work.

Automated checks cover SCOP framing, flat rendering, temporary file naming and
cleanup, the command capability, Linux visibility and UI error handling. Native
panel checks have not been completed in the agent environment.

## Settings (M5-2)

Settings are one JSON file, `settings.json` in the app config directory, written
atomically by `app/src/settings.rs`. A missing or corrupt file gives the defaults;
unknown keys are ignored and missing keys take their default, so older and newer
versions can share a file. Each preference below is saved as soon as it changes.

| Setting | Key | Default | Effect |
|---|---|---|---|
| Theme | `theme` | `system` | `system`, `light` or `dark`. Sets the native window theme (title bar, menus) and `data-theme` on the page root, which overrides the system scheme in `style.css`. |
| Default colour | `toolColor` | `#e5194a` | Colour new annotations start with. |
| Default size | `toolWidth` | `6` | Stroke size new annotations start with (2, 4, 6, 10 or 16). |
| Default export format | `exportFormat` | `png` | `png`, `jpeg` or `webp`: the format the Export dialog opens on. Save still always writes an editable PNG. |
| Hide ScribbleCap while capturing | `hideEditorOnCapture` | `true` | Off keeps the editor window on screen so it appears in the capture. |
| Show tray/menu-bar icon | `showTrayIcon` | `true` | Off hides the icon. Closing the window then quits, and the Dock icon cannot be hidden, so the app is never left running with no way to reach it. |

Settings also has the **SVG resolution** ([svg.md](svg.md)), kept in the page's local
storage and not in this file, and the **Third-party notices**. On macOS the app menu
opens Settings too (⌘,); elsewhere it is in the Capture menu and the tray menu.

Changing the default colour or size also changes the current tool style. An invalid
colour or size in the file falls back to its default. **Reset to defaults** asks
first, then restores every setting, including the capture folder, the global
shortcut and the SVG resolution. JPEG export quality is fixed at 90.

HiDPI: the canvas backing store is sized by `devicePixelRatio`. The ratio is now
re-read when the window moves to a display with another scale factor, not only when
the window is resized.

Native checks, pending on macOS, Windows and Linux:

- Theme: Light and Dark each change the title bar and the page together and survive a
  restart; Match system follows the OS setting live.
- Tray icon: hiding and showing it works without a restart (Linux tray hosts vary);
  with it hidden, closing the window quits.
- HiDPI: drag the window between a 1x and a 2x display; the image and annotations
  stay sharp without resizing the window. On Windows also try 125% and 150% scaling.

## PDF page viewing

The main editor can open or drop PDFs and navigate lazy page previews and
thumbnails; see [pdf.md](pdf.md). PDF viewing uses SCIM version 2 flag 2, distinct
from editable raster flag 1. This flag prompts a native PDF-session information
request; subsequent page requests carry the session token. Overlay capabilities
are unchanged. M6-3 keeps PDF editing and Save disabled.
