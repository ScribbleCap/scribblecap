# Manual testing checklist (first release)

Every item below is implemented and covered by automated tests, but still needs a
check on a real desktop. Tick items as you go and note the OS version, hardware
(displays, scaling) and result. Failures become GitHub issues; link them inline.

Detailed steps live in the linked docs; this page is the tracker.

Build to test: `pnpm --dir ui tauri build --debug` (or the release-candidate
installers, see section 8).

## 1. Files, clipboard, drag-out — M2-9 ([app-shell.md](app-shell.md))

Run on **macOS, Windows and Linux**.

| Check | macOS | Windows | Linux |
|---|---|---|---|
| Paste an image, draw an arrow, Copy into another app | [ ] | [ ] | [ ] |
| Save and reopen PNG, JPEG, WebP (annotations still editable) | [ ] | [ ] | [ ] |
| Export flat TIFF, BMP, GIF; opens in the default viewer | [ ] | [ ] | [ ] |
| Drag out into a file manager | [ ] | [ ] | [ ] |
| Drag out into a chat or email app | [ ] | [ ] | [ ] |
| Cancel Save As: nothing written | [ ] | [ ] | [ ] |
| Failed save (e.g. read-only folder) keeps the original | [ ] | [ ] | [ ] |
| Drop an image file onto the window | [ ] | [ ] | [ ] |
| Zoom/pan, open/cancel, recover from failure | [ ] | [ ] | [ ] |

## 2. Capture backends ([windows-capture.md](windows-capture.md), [wayland-capture.md](wayland-capture.md))

- [ ] **Windows** (M4-2): run the commands under "Windows validation", check the PNGs.
- [ ] **Linux X11** (M4-3): `cargo run -p scribblecap-capture --example capture -- screen`,
  `list`, `window <id>` and `region`; outputs correct.
- [ ] **Wayland GNOME** (M4-4): `screen` approve → correct image; cancel → permission
  error, no file.
- [ ] **Wayland KDE**: same as GNOME.
- [ ] Wayland with fractional scaling and multiple monitors.
- [ ] Wayland: `list`, `displays`, `screen 1`, `window 1`, `region` report
  unsupported without opening a dialog.
- [ ] wlroots desktop with a Screenshot portal backend (record versions).
- [ ] Missing portal backend or session bus: clear error.
- [ ] X11 still uses the X11 backend.

## 3. Capture inside the app — M4-5 ([app-shell.md](app-shell.md#capture-m4-5))

- [ ] macOS: permission prompt on first capture; Retina + non-Retina side by side,
  selection lands on the right pixels.
- [ ] Windows: mixed-DPI displays; overlay covers each display exactly.
- [ ] X11 without a compositor: overlays appear and cover the displays.
- [ ] Wayland: portal dialog, approve and cancel; crop in the editor.
- [ ] Timer with a menu open during the countdown: menu is captured, badge is not.
- [ ] Unplug a monitor, then Previous region: falls back to the Region overlay.
- [ ] Read-only capture folder: asks for another folder, no loop.
- [ ] Auto-save on and off: expected file names, no overwrites.
- [ ] Alt+F4 on an overlay restores the editor.

## 4. Global hotkey and tray — M4-6 ([app-shell.md](app-shell.md#background-capture-m4-6))

**macOS**
- [ ] Region shortcut works from another app; Screen Recording approval.
- [ ] Timer, Previous region and every menu-bar item.
- [ ] Switch the system theme: icon follows.
- [ ] Hide/show the Dock icon; close to menu bar; Show editor.
- [ ] Dock click reopens and focuses a hidden or minimized editor.
- [ ] Cmd+Q with clean and with unsaved images: Save / Discard / Cancel.
- [ ] Cmd+, and ScribbleCap → Settings… open Settings, also with the editor hidden;
  pressing Cmd+, again changes nothing.
- [ ] Cmd+Q and ScribbleCap → Quit ScribbleCap with unsaved work, also with Settings
  open: one prompt; Cmd+Q again while it shows adds no second prompt; Cancel keeps
  the work and a later Cmd+Q asks again.
- [ ] Dock → Quit with unsaved work: Save / Discard / Cancel, also with the editor hidden;
  Dock → Quit again while the prompt shows does not end the app; with nothing unsaved it
  quits at once.
- [ ] Log out with unsaved work: Cancel stops the logout and keeps the work; Discard lets it
  continue. With nothing unsaved the logout is not interrupted.
- [ ] Default shortcut doesn't clash with the OS screenshot keys (3/4/5).

**Windows**
- [ ] Tray icon, theme and menu.
- [ ] Shortcut from another app; occupied key shows an error; rebinding works.
- [ ] Close to tray; Show editor.
- [ ] Quit with unsaved work and during a timer or capture.
- [ ] First-instance and forwarded CLI capture requests.
- [ ] Unknown CLI argument: editor opens and shows usage (also with an instance running).

**Linux X11**
- [ ] Desktop with an AppIndicator/StatusNotifier tray.
- [ ] Desktop without a tray: keep-running disabled, close/quit work.
- [ ] Shortcuts, rebinding, single-instance CLI forwarding, icon display.

**Wayland**
- [ ] With GlobalShortcuts portal: approve and reject; trigger fires once; change it,
  old session closes.
- [ ] Without the portal: Settings shows why the shortcut is disabled.

**Every OS**
- [ ] Unsaved annotations survive a cancelled background capture and Quit.
- [ ] Capture never starts before the Save / Discard / Cancel decision.
- [ ] CLI launched before the page is ready, and while the editor is hidden.
- [ ] Duplicate requests don't start two captures at once.
- [ ] Settings survive a restart; old two-field settings files still load.

## 5. System share — M5-5 ([app-shell.md](app-shell.md#system-share-m5-5))

- [ ] macOS: image with marker, text and a privacy edit; Share… opens below the
  Share button at normal and Retina scaling, after resizing; light and dark.
- [ ] macOS: AirDrop, Messages, Mail each receive the expected flat PNG; cancel the
  picker and each destination without an error.
- [ ] Windows: Nearby Share and Mail receive the PNG; panel on mixed-DPI displays;
  cancel before and after choosing a destination.
- [ ] macOS + Windows: temp directory exists during transfer and is gone after
  success/cancel; none left after repeated shares and a normal quit.
- [ ] macOS + Windows: unavailable destination shows an error and allows retry;
  share never writes the opened file or clears unsaved changes.
- [ ] Linux: Share… is absent; Copy, Save, Export, drag-out still work.

## 6. Accessibility — M5-3 ([editor-tools.md](editor-tools.md#keyboard-and-screen-reader-access-m5-3))

| Check | macOS (VoiceOver) | Windows (NVDA) | Linux (Orca) |
|---|---|---|---|
| Edits, selection and counts are announced | [ ] | [ ] | [ ] |
| Menu shortcuts work in text fields and the canvas | [ ] | [ ] | [ ] |
| OS colour dialog usable | [ ] | [ ] | [ ] |
| High contrast | [ ] | [ ] | [ ] |
| 200% UI scaling | [ ] | [ ] | [ ] |
| Everything reachable with Tab, no mouse | [ ] | [ ] | [ ] |

## 7. Editor feedback re-check — macOS ([editor-tools.md](editor-tools.md))

- [ ] Stamp tool selected: title bar at 1100 px and at the 800 px minimum; icons on
  one row; no Tool select/Open/Paste buttons; More opens inside the window.
- [ ] Privacy preview while zoomed and panned; Escape cancels it.
- [ ] Crop (C): drag, handles and size label at 100% and zoomed, light and dark; title bar still one row at 800 px and 961 px.
- [ ] Tool and Share menus close on outside click and Escape.
- [ ] Style row (M5-18): opens with a drawing tool, hides after a colour or size, after
  drawing and on Escape; Style reopens it; the custom colour dialog works; the macOS
  window buttons look centred in the title bar.
- [ ] Status messages expire; errors stay until dismissed.
- [ ] Press and release Shift while drawing, resizing and moving, pointer still: the
  shape straightens and returns at once ([editor.md](editor.md#tools)).

## 8. Release candidate — M5-1 ([releases.md](releases.md))

- [ ] Push a `v*` tag; CI green; all four packaging jobs pass.
- [ ] Draft has macOS arm64 + x86_64, Windows MSI, AppImage and `.deb`.
- [ ] Install each one; open, annotate, copy, save, reopen. Record OS versions.
- [ ] AppImage and `.deb` tested separately.
- [ ] **Settings → Third-party notices** in each installed app opens the full list, including libheif
  and aom; the draft has `libheif-<version>-source.tar.gz` (M5-9).
- [ ] Replace libheif in each installed app and open and export an AVIF file (M5-9,
  [steps](third-party-notices.md#replacing-libheif)).

| Replace libheif | macOS | Windows | `.deb` | AppImage |
|---|---|---|---|---|
| Works | [ ] | [ ] | [ ] | [ ] |

- [ ] Unsigned-build warnings match the docs; known limitations in release notes.

When a section is fully ticked, remove its task from [roadmap.md](roadmap.md).
