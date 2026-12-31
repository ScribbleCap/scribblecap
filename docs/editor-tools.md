# Drawing, privacy, styles and keyboard access

## Marker and highlighter (M2-3)

M selects marker; H selects highlighter. Pointer samples accumulate in image
coordinates, with a maximum of 8192 per stroke. On completion WASM runs the core's
point filter; shared curve geometry paints both the live editor and exports
([how it smooths](drawing-design.md)).
Highlighter uses the selected RGB with alpha 0x66 and four times the base width.
Marker uses opaque RGB and the base width. Each stroke is one undo step. Cancelled
pointer gestures discard the new stroke or restore the shape being moved/resized.
Strokes can be selected and moved; resize them with the numeric annotation controls.

## Text (M2-4)

T selects Text. Click to place a text box and type; Enter starts a new line.
Escape, ⌘/Ctrl+Enter or a click elsewhere finishes typing. Text left empty is
removed and adds no undo step; otherwise placing and typing are one step.
Click existing text with the Text tool, or double-click it with Select, to edit it.
While typing, tool keys, Delete and the undo shortcuts edit the text, not the canvas.

The Text style choice in the style row picks the style for new text:

- **Plain**: text with no outline (the default; `style` is omitted from the file).
- **Speech bubble**: text in a filled bubble with a pointer.
- **Label on a shape**: click a shape (not text) to attach the label to it. The label
  moves with the shape when it is dragged or nudged and is deleted with it. Clicking
  empty space with Label shows a hint and creates nothing. A label can still be
  moved on its own.

Font size is four times the base width (6 px gives 24 px text). Colour and size
changes apply to selected text like other annotations. Selected text has one
handle on its right edge that sets the wrapping width (at least one em); the
numeric Resize selection sets it by width. The core lays out and paints text with
the bundled Noto Sans; hit
testing and the handle use the core's measured box (`measure` in
[editor.md](editor.md#core-protocol)). Text with a glyph outside the bundled font is
refused with an error and the previous text is kept.

The typing box is a native text area over the canvas using the system font, so its
line breaks can differ slightly from the finished text, which the core paints when
typing ends.

## Destructive privacy (M2-8)

P selects Pixelate, X selects Redact; drag a rectangular background region to apply.
Privacy also offers numeric bounds for keyboard users. Drag regions round outwards
and clip to the canvas; numeric regions must fit entirely.

Redact writes opaque black. Pixelate averages clipped 12-pixel blocks and makes
results opaque; it is not a substitute for redaction of sensitive information.
Annotations stay editable above the changed background. Imported documents keep
their vector elements while their background is sanitized and unused resources
are removed. Sensitive text in annotation elements is not redacted by this operation.

Privacy edits and annotation edits share session undo/redo. Native snapshots retain
previous backgrounds in memory, with a 512 MiB pixel/encoded-resource history budget;
an operation exceeding it fails without changing the current state. Saves, exports,
copy and drag contain only the active background, never older snapshots. Undoing
redaction restores original pixels as the current image: redo the privacy edit
before saving or sharing the cleaned version. A visible, screen-reader-announced
status note after undoing a background edit explains this. Starting a new document
clears history. The history-limit error says to save the current image and reopen
the saved file to continue privacy editing.
Old disk files, clipboard images and previous exports are unchanged. After a privacy
edit the editor names every file it opened, saved or exported in this session that
still holds an earlier background (for example an auto-saved capture). The notice stays
until it is dismissed, the edit is undone, or a Save replaces those files.
ScribbleCap never deletes them itself, and cannot see copies made elsewhere: backups,
clipboard history, drag-outs already dropped, or thumbnails kept by the system.

Choosing Pixelate shows that it is not for secrets, with a switch to Redact. Marks only
cover the picture in an editable file, so the first Save or drag-out of a picture with
marker strokes, stamps or steps says so. Copy, Share… and Export flat produce
pictures without editable data.

Privacy requires the native desktop shell, as do save and clipboard output.

## Colour, size and native menus (M2-5)

Picking a drawing tool opens the style row over the top of the picture, without moving
the picture. Choosing a colour, size, text style or stamp hides it again, and so does
pressing on the picture, Escape, or a tool without a style (Select, Hide, Crop). The
**Style** button after Crop shows the current colour and size and opens or closes the
row at any time; opened from the keyboard, the row takes focus.

The row offers eight presets, a custom RGB colour and base widths 2, 4, 6, 10 and
16 px. `[` / `]` decrease/increase the width. Arrow width is twice the base;
highlighter width is four times it; stamp/step diameter is eight times it.
Changing a style updates the selected annotation with an undo step and sets the
style for new annotations. Stamps have fixed artwork colours and accept size edits:
while Stamp is the tool, or Select has a stamp selected, Style shows the stamp's own
colour and disables the colour choices. The chosen colour returns with the next tool.

Every tool has a unique key: V select, A arrow, L line, R rectangle, U rounded
rectangle, O ellipse, T text, M marker, H highlighter, P pixelate, X redact, S stamp, N step.
Native File, Edit, View and Window menus expose file actions, undo/redo and zoom;
macOS also has its application menu. Menu accelerators use the platform modifier.
Text inputs retain native text editing rather than triggering canvas operations.

## Keyboard and screen-reader access (M5-3)

The tool toolbar uses one Tab stop and Left/Right/Home/End navigation. Select,
Arrow, Text and Crop are buttons; related tools share a named menu: Shapes (rectangle,
rounded rectangle, ellipse, line), Draw (marker, highlighter), Steps (step counter,
stamp) and Hide (redact, pixelate). Arrow keys move onto a menu without opening it;
Enter or Space opens it. The window is at least 800 × 560 px; below 720 px (for example
with large text zoom) a labelled native Tool select replaces the tool row. Canvas, Annotations
and the numeric Privacy controls are under the ⋯ More menu. Controls have visible
focus outlines, accessible names and pressed states. Small windows reflow controls
instead of clipping them; popovers scroll within the viewport.

Annotations exposes an ordered list of named annotations, keyboard selection and
numeric creation/resizing. Choosing an item returns focus to the viewport, where
arrow keys move it (Shift for ten pixels), Delete removes it and Escape deselects.
Creation accepts start/end coordinates; marker/highlighter create a two-point stroke.
Stamp/step placement uses the end point; Text opens a text box at the end point. Circular annotations resize by width.
Privacy's numeric form provides the same operation without pointer dragging.
Escape in any popover closes it and returns focus to its summary. Space/Enter on
buttons keep normal activation. Live regions announce edits, selection and counts;
errors use alerts. Existing imported annotations remain flattened in their preview
and cannot be individually selected (an existing editor limitation).

Automated tests exercise these routes against the real WASM core. Manual validation
still required on native desktops: VoiceOver/NVDA/Orca announcements, native menu
accelerators in both text inputs and the viewport, OS colour dialogs, high contrast,
200% UI scaling, and Tab traversal without a pointer. This is not a WCAG certification.

## Original stamps and steps (M2-10)

The Signal set (check, alert, spark) is newly authored vector geometry in
`crates/core/src/geometry/primitives.rs`. No outside images, paths, fonts or
other artwork were used. Each badge is a solid circle with a thin white ring inside its
edge and one upright symbol in the middle. The symbols, frames, proportions and colours are
specified directly in code and covered by the `signal_stamps` rendering golden. See the
[artwork provenance record](../assets/README.md) for sources and licensing.
The product palette exposes only this new set; older stamp names remain readable
for format compatibility.

S chooses stamps, N chooses numbered steps. Click to place at the pointer, or drag
and release to place at the end point. Stamp artwork selects one of the three Signal
variants. Steps start at one and renumber in document order after deletion; undo
restores the previous numbers. Move them with Select or keyboard nudging; resize by
the circular handle or numeric width. Shared core paths, including bundled step
number glyphs, are used in both preview and saved output.

## Editor feedback fixes (macOS follow-up)

Privacy drag previews project image bounds into screen coordinates after the image
border is painted, with a two-screen-pixel outline. The mode hint is one line:
“Drag over the area to redact/pixelate. Esc to stop”. Escape exits the mode and
cancels an active privacy drag. Detailed privacy guidance remains in More → Privacy.

Transient output messages stay in the polite live region for four seconds. A new
message restarts that timer; errors still require manual dismissal. Title-bar
details menus close on outside pointer-down, Escape or opening another top-level
menu. Tool and Share choices close their menu. A preset, committed custom colour or
size closes the style row; dragging inside the custom colour picker does not.
When a native dialog or ARIA modal is open, its Escape handling takes precedence
over title-bar menus, preserving the dialog's dismissal and focus behavior.

Manual macOS re-check pending: run the native app, open an image, select Stamp and
inspect the title bar at 1100 px and the 800 px minimum. Confirm icons stay on one
row, no Tool select/Open/Paste buttons appear, and More opens within the window.
Also check a zoomed/panned privacy preview, Escape cancellation, colour/size and
Share dismissal, outside clicks, and message expiry. The native dev app launched
during development; computer-use's native pipe was unavailable for visual inspection.
