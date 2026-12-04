# 0020 — Canvas transforms with editable annotations

_Status: Proposed · 2026-12-04 · revised after maintainer feedback_

## Context

M2-7 currently transforms raster pixels only. Both the Canvas controls and the
native command reject annotated inputs. The goal of this milestone is to transform
the current session's annotations without flattening them, and make each transform
one Undo step restoring the image and annotations together.

The first proposal used rational per-element matrices and a version-2 format.
The maintainer requested floating-point arithmetic, changes to element parameters,
readable text/stamps/digits on flips, proportionate text resizing, a crop deletion
choice and continued blocking of imported editable files. This revision replaces
that proposal. It remains Proposed: Step 2 waits for approval of this record.

References: [canvas transforms](../canvas-transforms.md),
[editor history](../editor.md#undo-and-redo), [file format](../file-format.md),
[architecture](../architecture.md), and
[decision 0017](0017-background-privacy-session-undo.md).

## Options and recommendation

- A matrix on every element and a version bump are unnecessary for the selected
  readable/upright behavior. Do not introduce fractions or general affine matrices.
- A stored rotation on text, stamps and steps could make these rotate with the
  image while staying unmirrored on flips. That introduces format and editor
  complexity and makes quarter-turned text harder to read.
- **Recommended:** update existing element parameters directly. Keep text, stamp
  motifs and step digits upright on both flips and quarter turns; transform their
  centers instead. Preserve text proportions during resize. This fits the existing
  version-1 schema without a stored transform field.

This is a canvas-and-annotation layout transform, not an exact affine warp of every
painted feature. In particular, nonuniform resize moves geometry in each axis but
keeps text, badges and scalar-width outlines proportionate. Both renderers must
agree on the resulting model. No new dependencies are proposed.

## Proposed decision

### Scope and coordinate mapping

Enable transforms for flat raster inputs with annotations created in the current
session, including sessions with privacy edits. **Imported editable PNG/JPEG/WebP
files remain blocked in both UI and native commands**, even after adding or removing
annotations. Keep an explanatory message; do not flatten, strip metadata or silently
route them through the flat-input path. Supporting imported editable files is a
separate task. Ordinary opened raster files without editable metadata are supported.

For a canvas of width `W` and height `H`, map continuous annotation coordinates
using the following operations. These use canvas edges, not pixel-center indices.
The existing raster implementation retains its pixel-index mapping (for example,
`H - 1 - y` for a clockwise turn).

| Operation | Point mapping `P(x,y)` | Resulting canvas |
|---|---|---|
| Crop at `(left, top)` to `(w, h)` | `(x - left, y - top)` | `w × h` |
| Resize to `(w, h)` | `(sx*x, sy*y)`, where `sx=w/W`, `sy=h/H` | `w × h` |
| Expand to `(w, h)`, old image placed at `(left, top)` | `(x + left, y + top)` | `w × h` |
| Rotate clockwise 90° | `(H - y, x)` | `H × W` |
| Rotate counterclockwise 90° | `(y, W - x)` | `H × W` |
| Flip horizontally | `(W - x, y)` | `W × H` |
| Flip vertically | `(x, H - y)` | `W × H` |

Keep integer crop/expansion bounds, positive whole-pixel canvas dimensions and the
existing image allocation budget. Reject invalid/nonfinite results without changing
state. No arbitrary-angle rotation, shear, rounding of element coordinates to
pixels, or new numeric clamping is introduced.

### Parameter updates, style sizes and readable anchors

Use `f64` for geometry. A pure operation returns a transformed copy of the model,
rewriting its existing parameters rather than attaching a matrix. It does not
mutate the input before validation and history preparation succeed.

- Points and freehand samples receive `P` directly. Do not filter input samples
  again or reverse their order. Recompute derived geometry from the updated model.
- Rectangle/ellipse bounds come from mapping their four corners and taking the
  normalized axis-aligned bounds. Quarter turns swap width and height; flips do not
  introduce negative dimensions. Endpoint identities on arrows/lines stay unchanged.
- On resize, scalar sizes use `s = sqrt(sx*sy)`: stroke/arrow widths, corner radii,
  font sizes, optional text wrap widths and stamp/step diameters. Thus a uniform
  resize scales them conventionally; a nonuniform resize keeps their proportions
  instead of stretching glyphs or turning badges into ellipses. The reciprocal
  resize has reciprocal `s`, unlike choosing `min(sx,sy)`, which would shrink text
  repeatedly in a resize/inverse pair. Use a numerically safe equivalent calculation
  and reject invalid results rather than clamping them.
- Crop, expand, flip and quarter turns leave scalar sizes unchanged. A rounded
  rectangle's stored radius is not clamped to its new bounds: existing rendering
  may limit the visible radius, but must not rewrite the parameter and lose it.
- **Text anchor:** use the center of the measured bounds, including bubble/label
  decorations. Measure the old center, map it through `P`, update font/wrap sizes
  if resizing, then translate `origin` so the newly measured center equals that
  mapped center. Plain, bubble and label text remain upright and unmirrored.
  Scale font size and wrap width together, preserving the current wrapping policy
  and proportions rather than fitting text into the independently scaled image box.
  Regenerate bubble/label decorations using the existing layout rules; fixed padding
  and pointer constants remain unchanged because version 1 has no fields for them.
- Stamp and step anchors are their stored centers, mapped through `P`. Badge/motif
  and digit orientation stay unchanged. For a stamp tail, preserve its attachment
  direction: clockwise adds 90°, counterclockwise subtracts 90°, horizontal flip
  uses `180-angle`, and vertical flip uses `-angle`. Resize leaves its direction
  unchanged, consistent with keeping the stamp's artwork proportionate. Do not
  normalize the stored angle after each operation; equivalent angles can be
  normalized for painting without damaging inverse parameter comparisons.

These choices may leave an upright text box partly outside a rotated or resized
canvas. Preserve its geometry; report clipped annotations through the same accessible
notice used after crop. Do not silently shrink, relocate or remove it to fit.

### Every element type and transform

In the table, `P`, scalar scale `s` and text-center anchoring mean the rules above.
All retained IDs, colors, element order, text content, font choice, alignment and
attachment IDs remain unchanged.

| Element | Crop | Resize | Expand | Quarter turns | Horizontal/vertical flips |
|---|---|---|---|---|---|
| Arrow | Translate endpoints; clip rendering | Map endpoints, scale arrow width by `s` | Translate endpoints | Rotate endpoints; regenerate head/shaft | Reflect endpoints; retain head-at-start meaning |
| Line | Translate endpoints; clip rendering | Map endpoints, scale width by `s` | Translate endpoints | Rotate endpoints | Reflect endpoints |
| Rectangle / rounded rectangle | Translate bounds; clip rendering | Map bounds; scale outline/radius by `s` | Translate bounds | Rotate bounds; swap extents | Reflect bounds; retain outline/radius |
| Ellipse | Translate bounds; clip rendering | Map bounds; scale outline by `s` | Translate bounds | Rotate bounds; swap extents | Reflect bounds |
| Marker / highlighter | Translate samples; clip rendering | Map samples; scale width by `s`; preserve alpha | Translate samples | Rotate samples | Reflect samples; retain sample order |
| Plain text | Translate measured center; clip rendering | Map center; scale font/wrap by `s`; retain proportions | Translate measured center | Rotate center only; text upright | Reflect center only; glyphs readable |
| Bubble text | Translate center; clip rendering | Map center; scale font/wrap by `s`; regenerate bubble with existing padding/pointer rules | Translate center | Rotate center; whole bubble stays upright | Reflect center; glyphs/bubble stay upright |
| Attached label | Translate center and target once each | Map center and target; proportionate text | Translate center and target once each | Rotate anchors; label upright | Reflect anchors; label readable |
| Stamp, including legacy/unknown identifiers | Translate center; clip rendering | Map center; scale diameter by `s`; motif stays proportionate | Translate center | Rotate center and tail direction; motif upright | Reflect center and tail direction; motif unmirrored |
| Step counter | Translate center; clip rendering | Map center; scale diameter by `s`; circle remains round | Translate center | Rotate center; digit upright | Reflect center; digit readable |
| Privacy edits | Crop current sanitized pixels | Resize current sanitized pixels | Place current pixels on transparent canvas | Rotate current sanitized pixels | Reflect current sanitized pixels |

Apply each element's update once; attachment handling must not translate a label
a second time after its target is transformed. Bubble pointers remain part of the
upright decoration because the current text model has no independent tail angle.
Privacy edits remain burned-in pixels, not vector elements. Never reload original
or pre-redaction data while transforming the current background.

### Crop: keep or delete hidden annotations

The crop dialog previews counts for partly clipped and wholly hidden annotations
using their complete painted bounds, including strokes, text decorations and tails.
Include pre-existing off-canvas elements in these counts.

- Default: **keep all annotations**. Translate them, but do not clamp, split or delete
  them. Clip only rendering to the new canvas. Disclose that hidden vectors remain
  in the editable file and can reappear after expansion or Undo. Crop is not redaction.
- Add an unchecked **Delete hidden annotations** option. It deletes only elements
  wholly outside the final crop, not partially clipped elements. Show the deletion
  count before confirmation. Cancel changes nothing.
- Follow normal attachment deletion rules: deleting a hidden target also deletes
  its attached labels to avoid dangling references. Show the additional label count,
  explicitly identifying any partly or wholly visible labels that would be removed.
  The confirmation must disclose the complete deletion set, not just hidden targets.
- Keeping annotations never renumbers steps. Explicit deletion uses the editor's
  normal step-renumbering policy. All deletion, any renumbering, image crop and
  retained geometry changes belong to the same single Undo step.
- After a crop that retains clipped annotations, keep an accessible notice and
  keyboard access to the retained elements. Expansion can reveal their vectors,
  but cannot recover cropped raster pixels; Undo can restore both.

### Format and background resources

Keep `scribblecap/1`. All outcomes above fit its existing parameters. Do not add
fractions, matrices, rotation/reflection fields, a version bump or a migration in
this milestone. If implementation reveals an operation that genuinely needs a
stored transform for text/stamps/steps, bring a revised proposal back for approval;
do not silently add one or extend ordinary shapes with transform state.

Use the current unannotated background and its existing origin, including privacy
edits, in canvas coordinates. Transform pixels with the existing pure raster function;
never use an annotated preview as the new background and paint its vectors twice.
Keep active vectors separate. Normalize the resulting current background resource
to canvas size at origin `[0,0]`. Historical raster bytes stay only in session Undo
snapshots. Save/export/share include only the active state and current resources,
not cropped-out raster data or old privacy revisions. Retained off-canvas vectors
are deliberately saved as disclosed by the crop dialog.

### One atomic history step

Core prepares and validates the rewritten document and raster result without UI,
codecs, file IO or OS dependencies. The caller publishes the complete result once,
using core document history plus a session background-revision reference. Encoding
stays in `formats`/`app`. A no-op records no history; a successful state-changing
transform makes exactly one entry and clears redo.

Generalize decision 0017's session mechanism so transforms and privacy edits use
one revision sequence. Do not reset history on a transform. Snapshots restore old
canvas dimensions, exact raster bytes, complete element parameters/order/IDs,
background origin and active resources. Selection is retained if its ID survives;
a selected element deleted by crop is cleared. The result marks the document dirty
and fits the viewport. Zoom/pan is presentation state, not document history.

Stale revisions, rejected crop confirmation, invalid geometry, failed allocation,
encoding or restore must not partially update native state, WASM state or history.
Prepare both sides before publishing; a failed publish restores both previous
snapshots. Keep the existing 500-step document-history limit and combined 512 MiB
background-history budget; reject an over-budget edit rather than clear history
to force it through. New/Open/Paste still starts fresh history. Background changes
and restores clear automatic/in-place save targets as in 0017, without writing
or replacing the opened file implicitly. Imported editable files stay blocked.

### Proposed partial supersession of decision 0017

Upon acceptance, 0020 supersedes **only** the sentence in 0017 stating that raster
canvas transforms clear snapshots. They instead join the shared revision/history
sequence and become undoable with their annotations. It does not supersede:

- Background-only privacy edits and their session Undo behavior.
- Current-resource-only saves, with no historical sensitive pixels embedded.
- The background-history memory budget and explicit over-budget errors.
- Fresh history for New/Open/Paste, or clearing save targets on background changes.

Leave the Accepted 0017 file unchanged. The lifecycle index marks this proposed
partial supersession; it is not effective until 0020 is accepted and implemented.

### Acceptance and numerical tolerances

- Test every element row against crop, resize, expand, both quarter turns and both
  flips, including every text style, stamp tails, attachments and privacy-edited
  backgrounds. Test nonuniform resize, fractional and off-canvas coordinates.
- In transform/inverse geometry tests, compare floating-point parameters using
  `abs(a-b) <= 1e-9 + 1e-12 * max(abs(a),abs(b))`. Retained IDs/order/content/style
  enums and canvas dimensions compare exactly. Do not treat tolerant comparison
  as the model's general equality operator or round persisted values to pass tests.
- Parameter inverses cover clockwise/counterclockwise, double flips, reciprocal
  resize and opposite translations. Any explicit crop deletion is recovered by
  Undo, not by expansion. Do not expect clipped/downsampled pixels to be invertible.
- Undo/Redo restores document snapshots, raster bytes and active resources exactly,
  not within tolerance, after every operation. Include delete-hidden, attached-label
  cascades, step renumbering, privacy/transform interleaving and rollback/budget cases.
- Review golden renders containing one of every element/style after each transform.
  Assert upright/readable glyphs and stamp motifs, proportionate resized text,
  scalar outline sizing and correct tails, positions and clipping.
- Transform → editable PNG → reopen preserves equal annotations. Reopening that
  file does not enable further canvas transforms: imported-file support remains
  a separate task. Ordinary viewers must still show the standard flattened image.
- UI tests cover enabled controls for current-session annotations, blocked imported
  files, one history entry, crop keep/delete/cancel and the complete deletion counts.
- Run every check in `AGENTS.md`; list native/ordinary-viewer checks not performed.

## Consequences and approval gate

The simpler version-1 representation preserves editability and readability rather
than applying a literal affine warp to glyphs, badge artwork or pen widths. Text,
stamps and digits stay upright during quarter turns as well as flips. Nonuniform
resize preserves text proportions using the geometric-mean style scale, which is
reversible within floating-point tolerance. No stored transform is currently needed.

The maintainer has approved the direction with changes, not this final revised
record. Request confirmation of the rotation policy, resize scale, crop deletion
semantics and partial supersession above. Do not implement Step 2, remove native
or imported-file guards, or mark M2-7 complete before that confirmation.
