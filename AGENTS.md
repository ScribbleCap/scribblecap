# AGENTS.md

Instructions for AI coding agents (and humans) working in this repository.

## What we are building

**ScribbleCap** (crate/binary name `scribblecap`): an open-source, cross-platform
(Linux, Windows, macOS) app to **capture, annotate and mark up images and PDFs**,
inspired by Skitch. Full picture: [docs/vision.md](docs/vision.md).

## Read before working

| Need | Read |
|---|---|
| Why / what / what not | [docs/vision.md](docs/vision.md) |
| What to work on next | [docs/roadmap.md](docs/roadmap.md) |
| How the code is organized | [docs/architecture.md](docs/architecture.md) |
| Editable document format (JSON schema) | [docs/file-format.md](docs/file-format.md) |
| How arrows, strokes and contrast colours are computed | [docs/drawing-design.md](docs/drawing-design.md) |
| How the desktop UI should look and feel | [docs/ui-design.md](docs/ui-design.md) |

## Workflow

1. Pick **one** task from `docs/roadmap.md` (or a GitHub issue) whose dependencies are done.
2. Read the docs that task links to. If the task is ambiguous, ask instead of guessing.
3. Write tests first where practical; every task has acceptance criteria — meet them all.
4. Keep the change scoped to the task. No drive-by refactors.
5. Update docs in the same change when behaviour, file formats or architecture change.
   Remove the finished task from `docs/roadmap.md`.
6. Explain a hard-to-reverse choice (new dependency, format change, platform approach)
   in the PR description and the relevant doc.

## Commits and pull requests

Follow [docs/contributing/commits.md](docs/contributing/commits.md) for every commit
and [docs/contributing/pull-requests.md](docs/contributing/pull-requests.md) for every
PR: imperative subject <= 72 chars ending in `(TASK-ID)` or `(#issue)`, no type
prefixes, body explaining why, every PR template section filled in. CI enforces
the title and commit rules (`.github/workflows/message-lint.yml`).

## Hard rules

- **Original work only.** Code, formulas, geometry, file formats, images, sounds, fonts and
  branding must be original or properly licensed. Never take them from another product.
  - Work from the behaviour described in this repository, public documentation and your
    own testing. Cite the source of any published algorithm, and record how you chose
    tuning values.
  - Do not open or commit `notes/`, or any copy of another product's app or code. `notes/`
    holds private files, not a reference for product work.
  - If you have seen another product's non-public code or notes made from it, say so in the
    PR and leave the areas they cover to someone who has not.
- The core library must stay UI-free and platform-free: no Tauri, no OS APIs in `core`.
- Do not lose user data: saving an editable file must always produce an image or PDF
  that opens in ordinary viewers.
- Dependencies must have licences compatible with the project licence (see
  [LICENSE-MIT](LICENSE-MIT) and [LICENSE-APACHE](LICENSE-APACHE)). Note new ones in the PR description.
- Code must build and tests must pass on all three OSes (CI enforces this).

## Repository layout

| Path | What |
|---|---|
| `crates/core` | `scribblecap-core`: document model, geometry, flat rendering (no UI, no OS APIs) |
| `crates/formats` | `scribblecap-formats`: image formats, embedded editable document |
| `crates/pdf` | `scribblecap-pdf`: bounded PDFium page rendering (native runtime, no UI) |
| `crates/capture` | `scribblecap-capture`: screen capture backends |
| `crates/cli` | `scribblecap-cli`: the `scribblecap` command-line binary |
| `crates/core-wasm` | `scribblecap-core-wasm`: core compiled to WebAssembly for the editor UI |
| `app/` | `scribblecap-app`: Tauri 2 desktop shell (`tauri.conf.json`, capabilities, icons) |
| `ui/` | Editor front-end: Vite + TypeScript, built into `ui/dist` and embedded by `app` |
| `assets/icon/` | Icon source (`scribblecap.svg`); app icons in `app/icons/` are generated from it |

## Commands

Toolchains: Rust is pinned in `rust-toolchain.toml` with the `wasm32-unknown-unknown`
target (rustup installs both; the UI's `dev`, `build` and `test` scripts build the core
as WebAssembly first, so they need Rust too);
Node version in `ui/.node-version`; pnpm version in `ui/package.json` (`packageManager`,
use `corepack pnpm` if pnpm is not installed). Linux needs Tauri 2's system packages.
All OSes need libheif ≥ 1.17 with libde265 and aom for HEIC/AVIF
(`.github/scripts/install-libheif.sh` installs them; details in
[docs/raster-formats.md](docs/raster-formats.md#heif-and-avif-through-libheif)).

Run from the repository root. Build the UI first: the app embeds `ui/dist`, so Rust
builds of `app` fail until it exists.

In an agent sandbox on macOS, set `export XDG_RUNTIME_DIR="${TMPDIR:-/tmp}"`
before running pnpm 12.16.1. Its store operation locks live at
`$XDG_RUNTIME_DIR/pnpm-store-operation-locks-<uid>` (default `/tmp` when unset),
outside `storeDir`; changing `--store-dir` alone does not relocate them.
Use an absolute writable directory. This follows
[pnpm's runtime lock directory behavior](https://github.com/pnpm/pnpm/issues/16390).
Verified by running the pinned pnpm's UI lint inside the sandbox with this export.

```sh
# UI
pnpm --dir ui install --frozen-lockfile
pnpm --dir ui lint
pnpm --dir ui test
pnpm --dir ui build

# PDF runtime (Python 3; required for PDF use, native PDF tests and packaging)
python3 scripts/setup-pdfium.py
# Native PDF tests also need SCRIBBLECAP_PDFIUM_PATH set to the installed shared library.

# Third-party notices shown in the app (docs/third-party-notices.md)
python3 -m unittest discover -s scripts
python3 scripts/third-party-notices.py --without-libheif

# Rust
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked

# Run
pnpm --dir ui tauri dev            # desktop app with hot reload
cargo run -p scribblecap-cli -- --version
cargo run -p scribblecap-core --example preview   # SVG sheet of core geometry -> target/preview/
cargo run -p scribblecap-capture --example capture -- list   # also: displays, screen, window <id>, region x y w h

# Golden tests: after an intended geometry change, regenerate and review the preview
SCRIBBLECAP_UPDATE_GOLDEN=1 cargo test -p scribblecap-core

# Regenerate app icons after changing assets/icon/scribblecap-1024.png
pnpm --dir ui tauri icon ../assets/icon/scribblecap-1024.png -o ../app/icons
```

All of these must pass before a change is ready (CI runs the same list).

CI detects documentation-only changes (`**/*.md`, `docs/**`, root `LICENSE*`, and
repository settings no build reads: `.github/dependabot.yml`, `.github/CODEOWNERS`,
`.github/ISSUE_TEMPLATE/**`, root `.gitignore`):
`linux`, `windows`, and `macos` still report success, but skip toolchain installation,
builds and tests. CodeQL also skips analysis for these PRs/pushes; scheduled and
manual scans always run. Any other changed file runs the full checks.
`README.md` files under `crates/<crate>/` and `app/` always run full checks:
Rust may include them as source or doctests. This guard is conservative even
when the crate does not currently use `include_str!`.
