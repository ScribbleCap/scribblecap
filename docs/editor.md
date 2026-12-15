# Editor (M2-2, M2-3, M2-4, M2-5, M2-6, M2-8, M2-10)

The editor draws annotations on the open image. Shapes are edited through the core
library running as WebAssembly;
the UI never computes painted geometry itself.

Marker, highlighter, text, privacy, styles, stamps and keyboard-access details are in
[editor-tools.md](editor-tools.md).

## Layout

The layout from the [design review](design-review.md):

- **Title bar:** Open and Paste on the left (Capture replaces them in M4-5), tools on
  the right. On macOS the title bar is an overlay beside the window buttons and can
  be dragged to move the window. Windows and Linux keep their native title bar above
  it for now.
- **Status bar:** file name and size on the left, Fit and zoom on the right.

## Tools

| Tool | Key | Drag does |
|---|---|---|
| Select | V | On a shape: move it. On empty space: pan. |
| Arrow | A | Draw an arrow from the press point to the tip. This is the starting tool. |
| Line | L | Draw a line. |
| Rectangle | R | Draw a rectangle (any drag direction). |
| Rounded rectangle | U | Draw a rectangle with rounded corners. |
| Ellipse | O | Draw an ellipse inside the dragged rectangle. |

- A click without a drag (under 3 screen pixels) draws nothing.
- A newly drawn shape is selected. Its handles are in the system accent colour:
  two endpoints for arrows and lines, eight for boxes. Dragging a handle resizes the
  shape with any tool; boxes flip cleanly when dragged past the opposite edge.
- **Delete** or **Backspace** removes the selected shape; **Escape** deselects.
- **Arrow keys** move the selected shape by 1 pixel (10 with Shift); with nothing
  selected they pan.
- **Pan:** hold Space and drag, drag with the middle button, or scroll.
  ⌘/Ctrl + scroll zooms.
- Cursors follow the tool: crosshair for drawing, move over a shape with Select,
  grab/grabbing while panning.
- Colour and size are chosen in Style. Defaults are pink `#e5194a`, 6 px outlines
  and 12 px arrows; see [tool styles](editor-tools.md#colour-size-and-native-menus-m2-5).

## Undo and redo

| Action | macOS | Windows / Linux |
|---|---|---|
| Undo | ⌘Z | Ctrl+Z |
| Redo | ⇧⌘Z | Ctrl+Y or Ctrl+Shift+Z |

Undo and Redo buttons sit left of the tools. Each finished edit is one step: a drawn
shape, a move, a resize, a delete, or a run of arrow-key nudges (one step when the
key is released). A click that draws nothing adds no step. A new edit clears redo;
opening or pasting an image starts a new history. Background privacy edits participate in
the same session history and preserve annotations. Canvas transforms
are also one step, restoring image pixels, canvas dimensions and editable annotations
together. Imported editable files remain blocked from transforms. Undo is ignored while a drag is in
progress. After undo, the selection stays if its shape still exists.

The history lives in the core (`scribblecap_core::History`) as whole-document
snapshots, up to 500 steps. A document holds elements and resource ids, not image
bytes. Native session snapshots retain the exact backgrounds under a shared
512 MiB budget; only current resources enter saved files. A failed transform leaves
both histories unchanged. See [canvas transforms](canvas-transforms.md) for crop
confirmation and retained hidden annotations.

Hit testing and handle dragging work on shape parameters (endpoints and rectangles)
in `ui/src/lib/shapes.ts`. Painted outlines, arrowheads and rounded corners come only
from the core.

## Core protocol

`ui/src/lib/core.ts` wraps the module. Each call sends one JSON request and receives
`{"ok": …}` or `{"error": "…"}`; a request that would make the document invalid
changes nothing.

| Request | Response `ok` |
|---|---|
| `{"op":"reset","canvas":[w,h]}` | `null`; starts an empty document |
| `{"op":"add","shape":{…}}` | `{"id","paths"}`; the shape goes on top |
| `{"op":"update","id","shape":{…}}` | `{"paths"}`; keeps id and stacking order |
| `{"op":"remove","id"}` | removed ids: the element, then any labels attached to it |
| `{"op":"measure","shape":{…}}` | `[x,y,w,h]` a text shape covers (layout box; bubbles include padding and pointer); other kinds are an error |
| `{"op":"setBackgroundRevision","revision":n}` | `null`; sets a runtime-only background identity for the next undo commit; omitted from output document JSON |
| `{"op":"filterPoints","points":[[x,y],…]}` | filtered points for a completed stroke (maximum 8192 input points) |
| `{"op":"paint"}` | `[{"id","paths"}]`, bottom-most first |
| `{"op":"document"}` | the document JSON ([file-format.md](file-format.md)) |
| `{"op":"commit"}` | `{"changed","canUndo","canRedo"}`; ends an undoable step if the document changed |
| `{"op":"undo"}` / `{"op":"redo"}` | `{"elements","backgroundRevision","canUndo","canRedo"}`; `elements` is `[{"id","shape","paths"}]` bottom-most first, or `null` if there was no step |

Shapes use the element JSON from `file-format.md` without `id`. Ids are `el-1`,
`el-2`, … and are not reused within a document, even after undo.
`reset` clears the history. `undo` commits uncommitted changes first, so they are
undone as one step. A path is
`{"d": SVG path data, "fill": colour}` or
`{"d", "stroke": colour, "width", "round"}`, in image pixels; `round` selects round
caps and joins, otherwise butt caps and miter joins (limit 4), matching the flat
renderer.

## Validation

`pnpm --dir ui test` builds the module and runs the UI tests against it: tool
switching, drawing, ignoring a click, selecting, moving, resizing, nudging, deleting,
Space-panning, and undo/redo of each edit. `cargo test -p scribblecap-core-wasm` covers the protocol
natively. Manual check: run `pnpm --dir ui tauri dev`, open an image and draw each
shape.

## PDF page sessions (M6-4)

After `reset`, `{"op":"pdfPage","page":0,"canvas":[w,h]}` activates a page and
returns the same complete state as undo/redo. Subsequent switches retain each
visited page's vector document, history and ID counter; they never retain page
bitmap bytes. A changed size for an already visited page is rejected. `reset`
clears the page bank when the document is replaced, including PDFs with the same
page indices. `{"op":"pdfHasAnnotations"}` reports annotations on any page for
the unsaved-work prompt. The `document` operation still describes only the active
page, allowing all raster outputs to reuse their existing renderer. See
[pdf.md](pdf.md#annotate-pages-m6-4) for session-only persistence and privacy limits.
