# M5-2 Settings: theme choice and HiDPI — design

_Approved by the maintainer 2026-12-04. Small change._

## Intent
Finish the first-release polish item M5-2: let people choose light or dark regardless
of the system, make the whole window (not only the web content) follow the choice,
and keep the canvas sharp on every display density.

## Current state
- CSS tokens switch with `@media (prefers-color-scheme: dark)` (`ui/src/style.css`);
  the canvas repaints on system scheme change (`App.svelte`).
- Settings (`app/src/settings.rs`, `ui/src/lib/SettingsPanel.svelte`) hold capture,
  shortcut and tray options; no theme.
- Tray icon follows the native window theme (`app/src/background.rs`).
- `devicePixelRatio` is read only inside the ResizeObserver: moving the window between
  displays of different density without resizing leaves the canvas at the old density.

## Goals
1. `theme` setting: `"system"` (default) | `"light"` | `"dark"`; old files load as system.
2. Native: apply with Tauri `set_theme` (`None` for system) at startup and on change,
   so title bar, menus and dialogs match; tray icon follows the effective theme.
3. CSS: `data-theme` on `<html>`; system keeps the media query; light/dark force tokens
   and `color-scheme`. Canvas repaints on any effective theme change.
4. Settings panel: "Appearance" control with three options, applied immediately, saved.
5. HiDPI: update the canvas ratio on resolution change (`matchMedia('(resolution: Xdppx)')`,
   re-armed after each change) as well as on resize. Tests at 1, 1.5 and 2.
6. Docs: app-shell.md, design-review.md (D1), roadmap, manual-testing.md checks.

## Non-goals
Other new settings (default colour/size, save format). Custom title bars on Windows/Linux.
Accent colour choice. New dependencies.

## Approaches
- **CSS `data-theme` attribute + native `set_theme` (chosen).** Works on every webview;
  native chrome matches.
- `light-dark()` + `color-scheme` only: neater CSS, but older WebKitGTK lacks it.
- Relying on native `set_theme` to change `prefers-color-scheme` in the webview: works in
  WKWebView/WebView2, unreliable on WebKitGTK.

## Left to the builder
Exact control (segmented buttons vs select) following existing panel style; browser dev
preview stores the choice in memory only.
