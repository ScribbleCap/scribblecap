# Canvas transforms

The Canvas menu provides integer-pixel crop bounds, nearest-neighbour image resize,
transparent canvas expansion with an explicit image offset, quarter-turn rotations,
and horizontal/vertical flips. Dimensions and offsets are in source image pixels,
independent of viewport zoom. A successful operation fits the result in the viewport.
Invalid bounds leave the previous image on screen and report an error. Opening or
transforming an image never writes to its source file.

The [Crop tool](editor.md#crop-and-rotate) selects the same integer-pixel bounds by
dragging, and one-click rotate buttons sit in its bar and at the top of the Canvas
menu. Both send the same requests as the numeric form, and `CropConfirm.svelte` runs
the check for clipped annotations for both.

Desktop transformations call `scribblecap_core::canvas::transform` through a native
worker. Core accepts straight RGBA8, checks input/output buffers against the 256 MiB
render budget before allocation, and returns new pixels without changing its input.
Crop and expansion must fit their respective source and destination bounds.
Quarter turns and flips preserve every channel exactly, including transparent RGB.
Resize uses nearest-neighbour sampling, preserving screenshot edges and avoiding
alpha interpolation fringes. The browser development preview uses Canvas 2D.

Current-session annotations remain editable through every transform. Core rewrites
existing parameters using floating-point coordinates; the schema stays version 1.
Text, stamp motifs and step digits stay upright and readable during flips and
quarter turns. Resize scales positions independently in each axis, and scales
stroke widths, text font/wrap sizes and badge diameters by `sqrt(sx*sy)` to preserve
their proportions. Expand shifts every annotation by the image offset.

## Annotation mapping

Transforms rewrite the stored parameters; no transform matrix is added to the
document, so a transformed file is an ordinary version 1 document. This is the
hard-to-reverse choice: once saved, the original coordinates are gone, except
through Undo in the same session. For an image of `w` × `h` pixels, a point maps as:

| Operation | Point `(x, y)` becomes |
|---|---|
| Crop at `(cx, cy)` | `(x - cx, y - cy)` |
| Expand with image offset `(ox, oy)` | `(x + ox, y + oy)` |
| Resize to `W` × `H` | `(x * W / w, y * H / h)` |
| Rotate clockwise | `(h - y, x)` |
| Rotate counterclockwise | `(y, w - x)` |
| Flip horizontally | `(w - x, y)` |
| Flip vertically | `(x, h - y)` |

- **Arrows and lines** map both ends; **freehand** maps every point.
- **Rectangles and ellipses** map two opposite corners and store the normalised
  bounding box, so a quarter turn swaps width and height.
- **Text and labels** keep their reading direction: the centre of the text bounds
  moves, and the origin is shifted so the new bounds share that centre. Attached
  labels keep their `attachedTo` link.
- **Stamps and step badges** move their centre. A stamp's speech tail angle
  turns with the canvas (+90° clockwise, −90° counterclockwise, `180° − a` for a
  horizontal flip, `−a` for a vertical one); motifs and step digits stay upright.
- Only Resize changes sizes: stroke width, corner radius, font size, wrap width
  and diameter are multiplied by `sqrt(W/w × H/h)`.

Applying an operation and then its inverse (for example clockwise then
counterclockwise, or resize there and back) returns every parameter to within
1e-9 (plus a 1e-12 relative term); `crates/core/tests/canvas_document.rs` checks this for every
element type.

A crop that clips annotations, dragged or numeric, opens a confirmation dialog showing wholly hidden
and partly clipped counts. Annotations are kept by default, including those outside
the new canvas. The unchecked **Delete hidden annotations** option removes wholly
hidden elements and their attached labels, with the additional label count shown
before confirmation. Partly clipped elements stay unless their target is deleted.
A persistent notice reports retained clipped annotations; expanding or Undo can
reveal them. Crop is not redaction: retained vectors remain in editable exports.

Each successful transform is one history step containing the canvas and annotations
plus a session background revision. Undo/Redo restores exact image pixels,
dimensions and annotations; transforms can be interleaved with privacy edits.
Native history shares the existing 512 MiB budget and rejects an operation before
publishing it if exhausted. Old background pixels stay in session memory only;
saves embed the current raster and editable annotations. Transforms clear remembered
save targets, so Save asks for a destination. Identity operations add no history.

**Imported editable PNG/JPEG/WebP files remain blocked**, in both controls and the
native command. Supporting their embedded documents is a separate task. Flat
images opened from disk and annotations created in the current session work.

Validation covers every element type under all seven transforms, inverse geometry
within the documented tolerance, exact pixel permutations, crop deletion/cascades,
one-step document history, native background/privacy restoration, editable PNG
round trips and UI history/control behavior; `ui/src/App.test.ts` applies each of the
seven operations through the Canvas controls and checks one undo step and an exact redo. Golden renders in
`crates/core/tests/golden/canvas/` cover a document with every element after each
operation; the test writes `target/preview/canvas-transforms.png` for review.
