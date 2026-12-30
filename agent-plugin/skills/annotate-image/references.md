# Annotation JSON

Use image pixels, origin at the top left, x rightwards and y downwards. Canvas
width and height must exactly match the input. Colours are `#RRGGBBAA`; use unique
nonempty element ids. JSON numbers are unquoted. No background/resources are needed.

The example uses a 320 × 200 image. Its rectangle, arrow, text and step are original
example content. Replace the dimensions and coordinates for each real input.

Common elements:

- Rectangle: `kind: "rectangle"`, `rect: {x, y, width, height}`, `stroke`, `width`.
- Arrow: `kind: "arrow"`, `start: [x,y]`, `end: [x,y]`, `color`, `width`.
- Text: `kind: "text"`, `style: "plain"`, `origin: [x,y]`, `text`, `color`, `fontSize`.
- Step: `kind: "step"`, `center: [x,y]`, `number`, `color`, `diameter`.

For the full format (including lines, ellipses, freehand and stamps), consult
https://github.com/ScribbleCap/scribblecap/blob/main/docs/file-format.md.

Given a plain 320 × 200 `input.png`, run from this skill's directory:

```sh
scribblecap annotate input.png examples/annotations.json -o annotated.png
scribblecap render annotated.png -o share.png
scribblecap convert annotated.png -o annotated.webp
```

The repository's CLI integration test generates that input and runs this exact
example through all three commands. It verifies the source bytes, editable payload,
flat rendering and converted file.
