# Canvas transforms

The Canvas menu provides integer-pixel crop bounds, nearest-neighbour image resize,
transparent canvas expansion with an explicit image offset, quarter-turn rotations,
and horizontal/vertical flips. Dimensions and offsets are in source image pixels,
independent of viewport zoom. A successful operation fits the result in the viewport.
Invalid bounds leave the previous image on screen and report an error. Opening or
transforming an image never writes to its source file.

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
their proportions. Expand shifts every annotation by the image offset. The parameter mapper in `core::canvas_document` defines each element's mapping;
inverse-geometry tests allow floating-point rounding while document undo restores
the exact stored parameters.

A crop that clips annotations opens a confirmation dialog showing wholly hidden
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
round trips and UI history/control behavior. Golden renders in
`crates/core/tests/golden/canvas/` cover a document with every element after each
operation; the test writes `target/preview/canvas-transforms.png` for review.
