# Third-party notices

Every installer contains `notices/THIRD-PARTY-NOTICES.txt`, with the licence texts and
copyright notices of all the software in it. The app shows the same file under
**Settings → Third-party notices**. It is generated for each build, never edited by hand.

## What is in it

| Part | Where the texts come from |
|---|---|
| Rust packages in the app and in the editor's WebAssembly core | Each package's own licence files, for the packages `cargo metadata` resolves for that target. Build-only and test-only packages are left out |
| Rust standard library | The copyright page shipped with the pinned toolchain |
| npm packages | Licence files of the UI's runtime dependencies, followed through `node_modules` |
| PDFium and the libraries inside it | `app/pdfium/`, installed by `scripts/setup-pdfium.py` |
| libheif and aom | vcpkg's record of what the release built |
| Noto Sans | `crates/core/assets/fonts/OFL.txt` |

The Linux AppImage also carries system libraries such as GTK and WebKitGTK. Their
copyright files are in `usr/share/doc/` inside the AppImage.

## Generating it

`python3 scripts/third-party-notices.py --without-libheif` writes
`app/notices/THIRD-PARTY-NOTICES.txt` for your computer. Install the UI packages and
PDFium first. Without the file, a development build shows only the font licence.
`--without-libheif` is for development and CI, which use the system's libheif.
The release passes `--native` instead.

## When a notice is missing

The script stops and names the package. CI runs it on every code change, so this normally
shows up in the pull request that adds the dependency. The release runs it again with
libheif and aom, then opens each finished installer and compares the file inside
(`.github/scripts/check-installer-notices.sh`).

To fix a missing text:

1. Find the licence in the package's own repository, not a similar text elsewhere.
2. Save it in `scripts/notices/` and add the package, its exact licence expression and the
   source address to `scripts/notices/recorded.json`. If the package later changes its
   licence, the script stops again.
3. If a package contains a `vendor` folder, check whether that code is compiled in, and
   record the feature that controls it in `VENDORED` in the script.

Two npm packages, `is-reference` and `locate-character`, are skipped. They have no licence
file and belong to Svelte's compiler. A source map of the built editor (2026-12-29) has code
only from `svelte`, `@tauri-apps/api` and `esm-env`. To check again, run
`vite build --sourcemap` in `ui/` and look at `sources` in the `.map` files.

## Replacing libheif

libheif is licensed under the LGPL, version 3, so you can use your own version of it in
ScribbleCap. It is a separate shared library. Each release has a
`libheif-<version>-source.tar.gz` with the source, our patches and the build scripts.

Your build must be libheif 1.17 or newer with the same major library version (`1`), for the
same processor, and must be able to read and write AVIF. Quit ScribbleCap first, keep a
copy of the original file, and give yours exactly the same name.

| System | File to replace |
|---|---|
| macOS | `ScribbleCap.app/Contents/Frameworks/libheif.<version>.dylib` |
| Windows | `heif.dll`, beside `ScribbleCap.exe` |
| Linux, `.deb` | `/usr/lib/scribblecap/libheif.so.1` |
| Linux, AppImage | Run it with `--appimage-extract`, replace `libheif.so.1` in `squashfs-root`, then start `squashfs-root/AppRun` |

If your library needs others, put them in the same folder.

On macOS, sign the app again afterwards, because changing a file breaks its signature:

```sh
codesign --force --deep --sign - ScribbleCap.app
```

To check it, open an AVIF file and export one.

Tried on macOS (2026-12-29) with the command-line program in the same folder layout: the
libheif 1.23.5 from `bundle-libheif.sh` was swapped for Homebrew's 1.23.7, and AVIF files
were written and read back. The installed app still needs trying on each system
([manual-testing.md](manual-testing.md), section 8).
