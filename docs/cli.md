# Command line (`scribblecap`)

_M5-4._ Headless access to the same core as the app, for scripts and agents. The
binary is built from `crates/cli` (`cargo run -p scribblecap-cli -- <args>`).

```text
scribblecap annotate <IMAGE> <DOCUMENT.json> -o <OUTPUT> [--format <FMT>]
scribblecap render   <EDITABLE>              -o <OUTPUT> [--format <FMT>]
scribblecap convert  <INPUT>                 -o <OUTPUT> [--format <FMT>] [--flat]
scribblecap --version | --help
```

`FMT` is one of `png`, `jpeg`/`jpg`, `webp`, `avif`, `tiff`/`tif`, `bmp`, `gif`. Without
`--format`, the output's file extension is used. An unrecognised extension is a usage
error. Input formats are detected from the file contents, not the extension.

Exit codes: `0` success, `1` the operation failed (unreadable input, invalid document,
unsupported target, ...), `2` invalid usage. Messages go to stderr. The output file is
encoded fully before writing begins. Writing is not atomic: a filesystem write
failure can leave a partial output. Existing output files are overwritten; use a new
path and keep the input unchanged.

## `annotate`: attach an editable document to an image

The image becomes the document's background. Its pixels are stored as a
PNG background resource (see [editable-containers.md](editable-containers.md)); the
source file's metadata, such as a location or embedded thumbnail, is not copied. The output
is a normal flattened image, with the annotations rendered by the core renderer. It
also holds the editable document, so the output must be PNG, JPEG, WebP or AVIF.

The document is `scribblecap/1` JSON ([file-format.md](file-format.md)), and
its `canvas` must match the image size. There are two ways to give the background:

- **Omit it** (simplest). Leave out `background` and `resources`. The CLI adds a
  `background` resource with id `background`, origin `[0, 0]`, and MIME type
  `image/png`.
- **Declare it**: set `background.resource` and list exactly that one resource. The
  image's pixels are attached under that id as PNG, and its `mediaType` is set to match.

Annotating a file that already holds an editable document is refused. Text and step
elements are rendered using the bundled font, just as in the editor. Coordinates
are image pixels, measured from the top-left corner, with y increasing downward.

```sh
cat > notes.json <<'EOF'
{
  "format": "scribblecap/1",
  "canvas": { "width": 1280, "height": 800 },
  "elements": [
    { "id": "a1", "kind": "rectangle",
      "rect": { "x": 100, "y": 120, "width": 400, "height": 160 },
      "stroke": "#FF0000FF", "width": 6, "cornerRadius": 20 },
    { "id": "a2", "kind": "arrow",
      "start": [700, 500], "end": [520, 260], "color": "#FF0000FF", "width": 12 }
  ]
}
EOF
scribblecap annotate screenshot.png notes.json -o annotated.png
```

## `render`: flatten an editable file

The command reads an editable PNG, JPEG, WebP or AVIF, decodes its background resource, and
renders the document again. The result is a plain image with no embedded document,
in any supported format. A file without an editable document is an error; use
`convert` for plain images.

```sh
scribblecap render annotated.png -o share.jpg
```

## `convert`: change raster format

The command re-encodes the image's pixels. If the input holds an editable document
and the target is PNG, JPEG, WebP or AVIF, the document is kept, with its background stored
as pixels only: metadata of the source photo and resources that nothing draws are left
out. The stored preview pixels are reused; nothing is rendered again. For TIFF, BMP or GIF
targets, a warning is printed and a flat image is written. `--flat` always drops
the document, without a warning. A damaged editable payload is an error, not a
silent downgrade.

```sh
scribblecap convert annotated.png -o annotated.webp        # still editable
scribblecap convert annotated.png -o print.tiff            # flat, with a warning
scribblecap convert annotated.png --flat --format jpeg -o out.bin
```

JPEG output uses quality 90 and is composited on white. GIF output is quantised. See
[raster-formats.md](raster-formats.md).

## Skills-only agent plugin

The [agent plugin](../agent-plugin/README.md) packages image annotation guidance
using Agent Plugins 1.0.0. It reuses this CLI and renderer; it adds no server or new
runtime dependencies. Host installation support varies.

Build the CLI separately from the desktop app (the UI build is not required):

```sh
cargo build --release --locked -p scribblecap-cli
# Put target/release/scribblecap (scribblecap.exe on Windows) on PATH.
scribblecap --version
```

The pinned Rust toolchain and libheif development libraries are required; see
[prerequisites](../README.md#prerequisites) and [raster formats](raster-formats.md).
The [packaged JSON example](../agent-plugin/skills/annotate-image/examples/annotations.json)
uses a 320 × 200 image, with rectangle, arrow, text and step elements. With a plain
image of that size, from the repository root:

```sh
scribblecap annotate input.png agent-plugin/skills/annotate-image/examples/annotations.json -o annotated.png
scribblecap render annotated.png -o share.png
scribblecap convert annotated.png -o annotated.webp
```

Adapt the canvas dimensions and coordinates to each input. Editable files retain
original background pixels; covering sensitive data with annotations is not secure
redaction. The CLI does not provide PDF annotation or a dedicated redaction command.

## Desktop app capture entry point

`scribblecap-app` is the desktop app executable, separate from the `scribblecap`
image-processing CLI described above. From its install/build location:

```sh
scribblecap-app capture
scribblecap-app capture window --delay 5
scribblecap-app capture screen --delay 7
scribblecap-app capture previous
```

Modes are region (default), window, screen and previous. Delay is an integer 0–60
seconds; invalid arguments open the editor and show usage in its dismissible error
message, including Windows GUI builds without a console. If an instance is running, the request is
forwarded to it; otherwise the app starts and queues it until the editor is ready.
The same unsaved-work guard and capture flow apply as the in-app Capture menu.
On Wayland the existing portal restrictions apply. Native forwarding and capture
require the manual desktop checks listed in app-shell.md.
