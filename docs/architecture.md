# Architecture

_Status: accepted stack ([0001-tech-stack](decisions/0001-tech-stack.md)); module layout proposed._

## Shape of the system

```
┌───────────────────────────── desktop app (Tauri 2) ─────────────────────────────┐
│  UI (TypeScript, Canvas 2D)                                                       │
│   tools · selection · toolbar · page thumbnails · live rendering of paths         │
│        │  commands / document snapshots (JSON)          ▲ path geometry           │
│        ▼                                                 │                        │
│  app shell (Rust)  ── clipboard · drag-out · dialogs · settings · hotkeys         │
│        │                                                                          │
│        ├── capture (Rust, per-OS backends)                                        │
│        └── core (Rust library, also compiled to WASM for the UI: core-wasm)       │
└───────────────────────────────────────────────────────────────────────────────────┘
                     ▲
     CLI (Rust) ─────┘   uses the same core: annotate / render / convert headless
```

## Crates / packages

| Unit | Responsibility | Must not depend on |
|---|---|---|
| `core` | Document model, JSON (de)serialisation, undo history, **geometry** (arrow outline, freehand smoothing + curve fit, shapes, text layout boxes), flat rendering for export (tiny-skia) | UI, OS APIs |
| `formats` | Read/write images (PNG, JPEG, HEIF/AVIF, WebP, TIFF, BMP, GIF, SVG→raster), embed/extract the editable document | UI, OS APIs |
| `pdf` (added in M6) | Render PDF pages, write standard annotations + embedded document as an incremental update | UI, OS APIs |
| `capture` | Screen/window/region capture, one backend per OS; Linux uses `formats` at runtime to decode portal screenshots | UI |

`capture` exposes one `Capturer` trait (`list_windows`, `displays`, `capture_screen`,
`capture_window`, `capture_region`) in desktop points; images come back as sRGB RGBA8
with the display's scale factor. Backends: macOS uses ScreenCaptureKit's
`SCScreenshotManager`, so capture needs **macOS 14+** (decision 0002 said 12.3+; the
one-shot screenshot API arrived in 14). Platform capture modules allow `unsafe`
for native calls, each block with a `SAFETY` note. Windows uses
Windows.Graphics.Capture with Direct3D11 readback on Windows 10 2004+; its desktop
points use a uniform system-DPI scale across all monitors (decision 0010).
See [windows-capture.md](windows-capture.md) for validation and limitations.
Linux X11 uses `x11rb` (pure-Rust
protocol, no libxcb, no `unsafe`): RandR monitors for `displays`, EWMH
`_NET_CLIENT_LIST_STACKING` for `list_windows`, core `GetImage` on the root window for
screen/region, and Composite `NameWindowPixmap` for windows (so covered windows capture
whole under a compositing manager; without one, covered parts show what is on top).
X11 has no scale factor (scale 1, points = pixels), needs no permission, and cannot
exclude our own windows from root captures, so the app hides them first. A Wayland
session (`XDG_SESSION_TYPE=wayland` or `WAYLAND_DISPLAY` set) selects the
xdg-desktop-portal Screenshot backend instead of XWayland. It supports interactive
`capture_screen(None)` only, returns pixel-space scale 1, and cannot enumerate
windows/displays or honour native IDs/desktop-coordinate regions. See
[wayland-capture.md](wayland-capture.md) and [decision 0012](decisions/0012-wayland-screenshot.md).
Pure helpers (pixel decoding, region
rounding, session detection) live in `x11_pixels.rs` and are tested on every OS.
| `app` | Tauri shell: windows, menus, clipboard, drag-and-drop, settings, hotkeys | — |
| `ui` | Svelte 5/TypeScript editor front-end, Canvas 2D viewport | OS APIs (goes through `app`) |
| `cli` | Headless commands for scripts and agents ([cli.md](cli.md)) | UI |
| `core-wasm` | Core for the editor UI: holds the open document, answers JSON edit requests with paths ([editor.md](editor.md), decision 0011) | UI, OS APIs |

Layout on disk: `crates/{core,formats,capture,cli}`, `app/` (Tauri), `ui/`; see the
table in `AGENTS.md`.

## Key ideas

- **One geometry, two painters.** The core turns every element into plain path
  commands. The UI paints those paths with Canvas 2D for live editing; export paints the
  same paths with tiny-skia. Because both draw identical paths, on-screen and exported
  output match without two implementations of each tool.
  M1-4a exposes `geometry::shape_paths` (paths plus fill/stroke instructions) and
  `render::render` (tiny-skia to straight RGBA8). Background pixels are decoded by
  the caller, keeping core independent of formats. Text and step-number paths are
  generated from bundled Noto Sans through rustybuzz (decision 0009), including
  decoration paths and fitted multi-digit steps. Details: [rendering.md](rendering.md).
- **Document = JSON tree** (layers → elements), close to Skitch's model (findings §4),
  which keeps a later Skitch re-edit feature simple. Every element also stores a ready-to-draw `path`, so
  older or simpler readers can render elements they don't understand.
- **Undo history in `core`.** Every edit is applied to the document in `core`;
  undo/redo is history kept in `core`, not UI state. It stores document snapshots
  per step (`core::History`; see [editor.md](editor.md#undo-and-redo)).
- **Background is immutable** except through explicit destructive operations (crop,
  pixelate/redact, resize), each of which is an undoable command.

## Data flow: open → edit → save

1. `formats`/`pdf` detects the file type and returns a background (bitmap or PDF pages)
   plus our embedded document if one exists.
2. `core` builds the document; the UI renders it.
3. On save: `core` renders a flat preview, `formats`/`pdf` writes the target format and
   embeds the JSON document (when the format supports it).

## Testing

M2-1's shell uses native Rust image-input commands and a versioned RGBA packet,
with Svelte owning input state and viewport transforms. No image/geometry logic
is duplicated in the UI. See [app-shell.md](app-shell.md) and
[decision 0006](decisions/0006-ui-framework.md).

- `core`, `formats`, `pdf`: unit tests + golden-image tests (render → compare PNG).
- Round-trip tests: open → save → open gives an identical document, for every format.
- CI on Linux, Windows, macOS for every change.

Canvas transforms (decision 0020) use the pure `core::canvas_document` parameter
mapper and `core::canvas` raster operations. WASM commits one document history entry
with a runtime background revision; the native session store shared with privacy
edits retains matching exact rasters. These runtime identities are stripped from
output, which embeds only the current background. No transform fields or platform
APIs enter the core document schema.
