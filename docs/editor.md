# Editor (M2-2, M2-3, M2-4, M2-5, M2-6, M2-8, M2-10)

The editor draws annotations on the open image. Shapes are edited through the core
library running as WebAssembly;
the UI never computes painted geometry itself.

Marker, highlighter, text, privacy, styles, stamps and keyboard-access details are in
[editor-tools.md](editor-tools.md).

## Layout

The visual rules are in [ui-design.md](ui-design.md).

- **Title bar:** Open and Paste on the left (Capture replaces them in M4-5), tools on
  the right. On macOS the title bar is an overlay beside the window buttons and can
  be dragged to move the window. Windows and Linux keep their native title bar above
  it for now. **Copy** sits directly before Share: after a successful copy by any
  route (button, Ctrl/⌘ C, Edit menu) it reads "Copied" with a check for 1.5 seconds.
  Every tool shows its name. Everything stays on one row down to the 800 px minimum
  window. Measured in Chromium with the macOS layout (80 px left padding for the
  window buttons):

  | Window width | Change | Row needs about |
  |---|---|---|
  | 1250 px and below | Tighter gaps | 965 px |
  | 1000 px and below | Narrower tools without menu arrows, tighter More and Share | 840 px |
  | 980 px and below | Copy shows only its icon | 785 px |

- **Status bar:** file name and size on the left, Fit and zoom on the right. Short result
  messages (saved, copied, pixelated) appear before Fit for a few seconds, never over the
  picture. While an action runs, a label at the top of the picture names it (Copying…,
  Saving…, Capturing…).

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
- **Shift while dragging** keeps shapes straight. Pressing or releasing it takes effect
  at once, and the whole drag is still one undo step:
  - Drawing: arrows and lines snap to the nearest 45° direction, rectangles become
    squares and ellipses circles. Other tools ignore Shift.
  - Handles: an arrow or line endpoint snaps to 45° around the other endpoint; a corner
    keeps the proportions the box had, anchored at the opposite corner. Edge handles
    ignore Shift.
  - Moving: only the larger of the horizontal and vertical movement counts. Attached
    labels follow.
- **Delete** or **Backspace** removes the selected shape; **Escape** deselects.
- **Arrow keys** move the selected shape by 1 pixel (10 with Shift); with nothing
  selected they pan.
- **Pan:** hold Space and drag, drag with the middle button, or scroll.
  ⌘/Ctrl + scroll zooms.
- Cursors follow the tool: crosshair for drawing, move over a shape with Select,
  grab/grabbing while panning.
- Colour and size are chosen in the [style row](editor-tools.md#colour-size-and-native-menus-m2-5).
  Defaults are pink `#e5194a`, 6 px outlines
  and 12 px arrows.

## Crop and rotate

**Crop** (toolbar, or **C**) is a mode rather than a drawing tool:

- Drag over the part to keep. The rest is dimmed and the size in image pixels is shown
  beside the area.
- Drag one of the eight handles to adjust it, or drag inside to move it. Drag outside
  it to start again; a plain click changes nothing. The area is always whole pixels
  and stays inside the image.
- **Arrow keys** move the area by 1 pixel (10 with Shift).
- **Enter** or the **Crop** button applies. **Escape**, **Cancel** or choosing another
  tool leaves without changes. Undo restores the picture afterwards.
- The crop bar also has one-click **Rotate left** and **Rotate right**, and a chosen
  area turns with the picture. The same buttons are at the top of **⋯ > Canvas**,
  whose numeric form is the precise and keyboard-only way to crop.
- Space-drag, scroll and zoom work as usual while cropping.

Crop is unavailable for PDFs and imported editable files; its tooltip gives the reason,
and pressing C shows it as a message. The rectangle maths is in `ui/src/lib/crop.ts`;
applying uses the same path as the Canvas panel
([canvas transforms](canvas-transforms.md)).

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
in `ui/src/lib/shapes.ts`; `ui/src/lib/constrain.ts` adjusts the pointer position first
while Shift is held. Painted outlines, arrowheads and rounded corners come only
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

## Per-page PDF sessions

`selectPage` accepts a zero-based `page` below 10,000 and `canvas: [width,height]`.
It retains the current document, IDs and undo/redo stack and returns the selected
page's restored elements/history state. An existing page cannot change canvas
size. `pageDocuments` returns a map of visited page indices to validated document
JSON strings, with runtime background identities removed. `reset` clears all pages.
Neither operation loads PDF bytes or introduces UI/OS code into core.
