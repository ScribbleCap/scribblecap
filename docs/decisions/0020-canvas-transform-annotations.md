# 0020 — Canvas transforms with editable annotations

_Status: Proposed · 2026-12-04_

## Context

M2-7 currently transforms raster pixels only. Both the Canvas controls and the
native command reject annotated inputs. `scribblecap/1` cannot represent rotated
text, reflected stamp artwork or a nonuniformly scaled numbered circle without
changing what the annotation draws.

The requested behavior is a whole-document transform: background and annotations
move together, every annotation remains editable, and one Undo restores their
previous states exactly. Core must remain independent of the UI, codecs and OS.
The existing raster functions, document snapshot history and session-only privacy
revisions provide the starting points; see [canvas-transforms](../canvas-transforms.md),
[editor history](../editor.md#undo-and-redo), [file format](../file-format.md),
[architecture](../architecture.md) and [decision 0017](0017-background-privacy-session-undo.md).

This record proposes behavior and a format change. It does not authorize their
implementation until the maintainer approves it. No Accepted record is edited.

## Options

1. **Keep text, stamp motifs and step digits upright.** Move their anchors, swap
   or scale their bounds, and leave their contents readable. This can avoid a
   version bump for some operations, but does not transform the whole picture
   faithfully. Nonuniform resizing still cannot represent stretched glyphs or
   badge artwork in version 1. Applying a flip would affect an arrow and its
   label differently. Not recommended for M2-7.
2. **Add floating-point affine transforms to every element.** This preserves
   appearance, including glyphs and artwork, but repeated resize/inverse pairs
   can introduce rounding into persisted geometry. Exact document equality is
   not a sound acceptance promise with that representation.
3. **Add canonical rational affine transforms to every element, in version 2.**
   Keep original shape parameters, compose exact transforms, and convert to
   floating point only for painting and pointer calculations. Recommended below.
   This adds validation and arithmetic work, but avoids changing every shape's
   parameters after each transform and supports exact inverse geometry tests.

## Proposed decision

### Coordinate mapping

For a canvas of width `W` and height `H`, map continuous image coordinates using
the following operations. These use canvas edges, not pixel-center indices.
The existing raster implementation continues to use its correct pixel-index
mapping (for example, `H - 1 - y` for a clockwise turn).

| Operation | Annotation mapping `(x, y)` | Resulting canvas |
|---|---|---|
| Crop at `(left, top)` to `(w, h)` | `(x - left, y - top)` | `w × h` |
| Resize to `(w, h)` | `(x × w/W, y × h/H)` | `w × h` |
| Expand to `(w, h)`, old image placed at `(left, top)` | `(x + left, y + top)` | `w × h` |
| Rotate clockwise 90° | `(H - y, x)` | `H × W` |
| Rotate counterclockwise 90° | `(y, W - x)` | `H × W` |
| Flip horizontally | `(W - x, y)` | `W × H` |
| Flip vertically | `(x, H - y)` | `W × H` |

Crop and expansion retain their existing integer bounds checks. Raster canvas
dimensions must be positive whole pixels within the existing image budget.
An imported fractional canvas is rejected with an actionable error rather than
silently rounded by this operation. Arbitrary-angle rotation and shear are out
of scope.

### Element behavior for every operation

In this table, mapping means the entire painted geometry, including its stroke,
receives the coordinate mapping above. Shape parameters remain in local space;
element IDs, order, colors and attachment IDs remain unchanged.

| Element | Crop | Resize | Expand | Quarter-turn rotations | Horizontal/vertical flips |
|---|---|---|---|---|---|
| Arrow | Translate and clip drawing | Scale endpoints, head and shaft together | Translate | Rotate complete arrow; preserve head-at-start meaning | Reflect complete arrow; preserve endpoint identities |
| Line | Translate and clip drawing | Scale complete stroked line | Translate | Rotate complete stroke | Reflect complete stroke |
| Rectangle / rounded rectangle | Translate and clip drawing | Scale bounds, outline and corner geometry | Translate | Rotate complete shape | Reflect complete shape |
| Ellipse | Translate and clip drawing | Scale outline and fill, possibly into a differently proportioned ellipse | Translate | Rotate complete shape | Reflect complete shape |
| Marker / highlighter | Translate and clip drawing | Scale already-derived curve and stroke together; retain filtered local samples | Translate | Rotate curve and stroke | Reflect curve and stroke; preserve sample order |
| Plain text | Translate and clip drawing | Scale glyphs, outline and layout box without reflow | Translate | Rotate glyphs and box | Mirror glyphs and box |
| Bubble text | Translate and clip drawing | Scale glyphs, bubble, padding and pointer together without reflow | Translate | Rotate entire bubble | Mirror entire bubble |
| Attached label | Translate label and target together; retain attachment even if clipped | Scale label and target together without reflow | Translate label and target together | Rotate label with target | Mirror label with target |
| Stamp, including legacy/unknown identifiers and optional tail | Translate and clip drawing | Scale motif, badge and tail together; nonuniform resize can make the badge elliptical | Translate | Rotate motif, badge and tail | Mirror motif, badge and tail |
| Step counter | Translate and clip drawing; do not delete or renumber | Scale digit and circle together; nonuniform resize can make the circle elliptical | Translate | Rotate digit and circle | Mirror digit and circle; number value stays the same |
| Privacy edits | Crop the current sanitized background pixels | Resize the current sanitized pixels | Place sanitized pixels on transparent canvas | Rotate sanitized pixels | Reflect sanitized pixels |

Privacy edits remain burned-in pixels, not vector elements. No transform reloads
an original photo or pre-redaction resource. Existing session Undo can still
restore previous sensitive pixels, as decision 0017 already documents.

**Style scaling:** a resize scales everything visually. Uniform scale `s` makes
stroke widths, arrow widths, corner radii, font sizes, wrapping boxes and badge
diameters appear `s` times as large. Nonuniform scale stretches complete outlines
and glyphs in each axis; do not substitute an average scalar width or rewrap text.
The local numeric style values stay unchanged under the element transform.
Crop, expand, rotate and flip do not change style magnitudes.

Generate geometry and text layout in local space, then transform the complete
painted result. A nonuniform stroke must be painted with the corresponding painter
transform or converted to an outline before transforming: transforming only a
centerline and retaining a scalar pen width is incorrect. Both painters must agree.

### Version 2 and exact geometry

Write transformed editable documents as `scribblecap/2`. Add an optional element
`transform` array in the order `[a, b, c, d, tx, ty]`, with:

```text
x_canvas = a*x_local + c*y_local + tx
y_canvas = b*x_local + d*y_local + ty
```

Each coefficient is a reduced fraction `[numerator, denominator]`. Denominators
are positive, zero is `[0,1]`, and every integer is within the exact JSON/JavaScript
integer range `[-(2^53-1), 2^53-1]`. Identity is represented by absence of the field.
For example, a clockwise turn of a 640 × 360 canvas adds:

```json
{"transform": [[0,1], [1,1], [-1,1], [0,1], [360,1], [0,1]]}
```

Only nonsingular axis scales, translations, reflections and quarter-turn
compositions are accepted: the linear part has exactly one nonzero coefficient
per row and column. Do not use trigonometric approximations for quarter turns.
Compose each new canvas operation on the left of the existing element matrix.
Normalize fractions and remove identity so an accepted mapping followed by its
exact inverse restores the original element representation, including elements
that already had a transform. Existing floating-point local coordinates are never
multiplied and rewritten in the saved model.

Use checked integer arithmetic with wider intermediates and fraction reduction;
reject overflow, noncanonical input or out-of-budget results before changing any
state. Never round, saturate or silently flatten to make an operation fit. This
proposal adds no arithmetic dependency; any later need for one requires approval.

Version 1 input migrates to the version 2 in-memory model with identity transforms;
preserve all shape values, IDs, order, attachments and resources. All editable
writers use version 2 after this migration. There is no automatic downgrade that
could discard transforms. Version 1-only ScribbleCap readers reject the newer
payload, while ordinary viewers still display its standard flattened PNG/JPEG/WebP.
Keep the existing editable container envelope; change its JSON format identifier,
not its binary framing. Explicit flat export remains available.

Editing, selection, hit testing, handles and text measurement must understand the
transform. Map pointer coordinates through its inverse for local edits and paint
handles in canvas space. Moving and resizing cannot erase the transform or turn
text/stamps into raster elements. Labels retain their existing attachment rules.
The same requirements apply to imported annotations, not only newly drawn ones.

### Crop visibility and retained annotations

Cropping never deletes, clamps or splits vector elements. Keep all elements and
their complete local geometry, including partly or wholly off-canvas annotations
and their attachments. Rendering clips them to the new canvas. Expansion or Undo
can reveal retained vectors again; expansion cannot recover cropped raster pixels.

Before applying a crop that will clip any painted annotation bounds, show counts
of partly and wholly hidden elements and require confirmation. State plainly:
"Cropping hides annotations outside the canvas. They remain in the editable file.
Undo or expand the canvas to show them again." Cancel leaves everything unchanged.
After applying, keep an accessible notice while annotations remain clipped; expose
the retained elements through keyboard selection. Crop is not a privacy/redaction
operation, and saving must not hide this fact from the user.

### Background resources and imported files

Obtain the current unannotated background, including its existing origin and all
applied privacy edits, in canvas coordinates. Transform those pixels with the
existing pure raster function. Do not transform the flattened preview and then
paint its annotations a second time. Keep vectors separate from the new background.

The active editable document references only its current background resource,
normalized to canvas size at origin `[0,0]`. Old raster data, including pixels
removed by crop, stays only in session Undo snapshots. Do not embed old snapshots
or unused background resources when saving. Crop does retain off-canvas vectors
as explicitly disclosed above; retaining vectors does not retain cropped pixels.

For imported editable files, restore their vectors to the live document rather
than leaving them only in the preview/native base document. Use one authoritative
element list; output must not merge a second copy of the imported annotations.
Migration/import normalization establishes the history baseline before editing.

### One atomic history step

A pure core operation prepares the new annotation document and raster result
without mutating its inputs. A caller commits the complete result once, using
core document history plus a session background-revision reference. No UI, file
IO, Tauri, OS API or codec enters core. Raster encoding stays in `formats`/`app`.

Generalize the session mechanism in decision 0017 so crop, resize, expansion,
rotation, flips and privacy edits share one revision sequence. Do not clear
history on a transform. A snapshot must identify the old dimensions, exact raster,
document, imported-resource state and background origin; restoring just pixels or
just a matrix is insufficient. A successful transform clears redo, preserves IDs
and selection where valid, marks the document dirty and fits the viewport. Viewport
zoom/pan is presentation state, not part of the document equality guarantee.

Prepare/validate the raster, geometry, resources and response before publishing
either the native or WASM state. Stale revisions, failed allocation/encoding,
invalid bounds or rejected crop confirmation change neither state nor history.
If publishing/restoring one side fails, restore both from the previous snapshot.
Keep the existing 500-step and combined 512 MiB background-history budgets;
reject an operation that exceeds the budget without silently dropping required
history. New/Open/Paste starts a fresh history. Save/export/share include only the
active state. Changing or restoring a background clears automatic/in-place save
targets as in decision 0017; it never overwrites an opened file implicitly.

If approved, this record supersedes only decision 0017's rule that raster canvas
transforms clear snapshots. Its background-only privacy and current-resource-only
save policies continue to apply. Leave that Accepted file unchanged and record
the replacement in the decision lifecycle index during implementation.

### Exactness and acceptance criteria

Two distinct tests are required:

1. **Exact algebraic inverse for annotation geometry.** Every element type,
   including nonidentity version 2 inputs, must compare exactly equal after a
   transform/inverse composition. Include clockwise/counterclockwise, double
   flips, reciprocal resize ratios and opposite translations. No epsilon-based
   equality is substituted for persisted document geometry.
2. **Exact whole-state Undo/Redo for every operation.** Undo returns the exact
   baseline document, dimensions, raster bytes and active resources; Redo returns
   the exact committed result. This covers crop and downsize, not merely rotations.

Crop and downsize are lossy raster operations. Re-expanding or resizing their
output cannot reconstruct removed pixels. Resource normalization and the version 1
migration also change representation. Consequently, a literal fresh inverse
operation cannot promise exact equality of the entire original document/resource
state for all operations. Approval must explicitly accept the distinction above;
otherwise the implementation brief's inverse criterion needs a different design.
Undo does satisfy exact restoration; it does not rerasterize an inverse.

After approval, cover every table cell in core tests and review golden renders
with one of every element type/style after each operation, including clipping,
nonuniform resize, mirrored text/digits, stamp tails and privacy-edited backgrounds.
Add version 1 migration/version 2 round trips, invalid/overflow matrix tests,
rollback/budget tests and transform → editable PNG → reopen equality tests.
UI tests must exercise enabled annotated controls, one history step, exact
Undo/Redo, crop disclosure/cancellation, imported vectors and transformed editing.
Run every check in `AGENTS.md`. Report native/ordinary-viewer checks not actually
performed, rather than treating golden tests as desktop validation.

## Consequences and approval gate

The recommendation preserves visual fidelity and local editability, at the cost
of a breaking editable-format version and transform-aware editor geometry. Text
and step digits will actually rotate and mirror; nonuniform resizing stretches
them instead of keeping them upright. Canonical rational matrices add complexity
specifically to meet exact inverse-geometry requirements.

Maintainer approval is required for:

- Version 2, its migration/write policy and rational element-transform representation.
- Full visual transforms, including mirrored text, stamp motifs and step digits.
- Complete visual style scaling, retained/disclosed off-canvas vectors and offsets
  during expansion.
- Exact algebraic annotation inverses plus snapshot-based whole-state restoration,
  rather than a mathematically impossible raster inverse for crop/downsize.

Do not implement Step 2, change the current file format, remove the existing
controls/native guards, or mark M2-7 complete until this proposal is approved.
