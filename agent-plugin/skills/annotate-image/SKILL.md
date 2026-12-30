---
name: annotate-image
description: Annotate screenshots or raster images with arrows, rectangles, text and step numbers using the ScribbleCap CLI; render editable images for sharing or convert raster formats. Use when a user wants image annotations or editable and flattened image deliverables.
---

# Annotate an image

Use the installed `scribblecap` CLI. Run `scribblecap --version` and
`scribblecap --help` first. If it is missing, explain the prerequisite and refer to
https://github.com/ScribbleCap/scribblecap/blob/main/docs/cli.md for source-build
instructions. Do not install software automatically.

1. Identify the input image, its pixel dimensions and the requested annotations.
   Inspect the image using the host's image tools. If dimensions or placement cannot
   be determined, ask the user. Do not invent an inspection CLI command.
2. Choose new output paths. The CLI overwrites existing files: never use the input
   path as output, and check for an existing destination before running it. Ask
   before replacing a file unless the user already requested replacement. Pass
   paths as separate process arguments, or quote each shell path safely.
3. Write a `scribblecap/1` JSON document. Follow
   [the annotation reference](references.md) and
   [the runnable example](examples/annotations.json). Set `canvas` to the actual
   image dimensions; adapt every coordinate to the image. Omit `background` and
   `resources` so the CLI attaches the original image bytes.
4. Run `scribblecap annotate INPUT DOCUMENT.json -o annotated.png`. This produces
   a flattened preview plus embedded editable annotations. The input must be a
   plain raster image; annotating an already editable file is refused.
5. Inspect the output with the host's image tools. Check placement, legibility and
   that the original input is unchanged. Report the output paths and any limits.

## Other outputs

- `scribblecap render annotated.png -o share.png` renders an editable document into
  a plain image without the embedded source or editable document.
- `scribblecap convert annotated.png -o annotated.webp` preserves editability.
- `scribblecap convert input.png --flat -o share.jpg` converts stored preview pixels
  and removes the editable payload. Use `render` when a fresh render is needed.

Editable outputs: PNG, JPEG, WebP and AVIF. Flat outputs also include TIFF, BMP and
GIF. HEIC/HEIF are read-only. JPEG is composited on white. Text and steps use the
bundled font. PDF input, PDF annotation and desktop capture are outside this skill.

Exit codes are 0 (success), 1 (operation failed), 2 (usage error); diagnostics go to
stderr. Stop on failure and explain it; do not claim an output succeeded merely
because a file exists. Encoding finishes before writing, but writing is not atomic.

## Privacy

Annotations cover pixels; they do not securely redact them. Editable outputs retain
original background pixels. Do not use rectangles, blur or other annotations to claim
sensitive data has been removed. For a redaction request, explain that this CLI has
no dedicated secure-redaction command and ask for a suitable sanitized source.
