# 0021 — Bounded PDFium page viewing and runtime distribution

_Status: Proposed · 2026-12-09_

## Context

M6-3 starts PDF support before page editing and saving. Decision 0004 selects
PDFium. That existing local decision is included unchanged so its requirements are
available in a clean clone; it was absent from main's tracked tree.

## Decision

Add `scribblecap-pdf`, with `pdfium-render` 0.9.7 (MIT OR Apache-2.0), using its
thread-safe bindings and the explicit 8179 API surface. No PDF/OS dependency is
added to core or core-wasm. Serialize native rendering, retain source bytes in Rust,
and create only the page or thumbnail requested. Limit inputs to 512 MiB, 10,000
pages and rendered pages to 64 Mi pixels / 16,384 pixels per dimension.

Bundle the non-V8 PDFium chromium/8206 shared library from bblanchon/pdfium-binaries
for macOS arm64/x64, Linux x64 and Windows x64. The installer pins SHA-256 digests,
rejects changed/oversized archives and writes only regular library and licence
files. CI and release jobs install it explicitly. Keep PDFium's BSD-3-Clause and
all supplied third-party notices in the resource directory. Unsupported targets
require an explicit compatible library build. Do not search the working directory;
load an app resource, debug source resource, or an absolute development override
`SCRIBBLECAP_PDFIUM_PATH`. No JavaScript engine or XFA feature is enabled.

The main editor receives two narrowly scoped commands: PDF session information and
page rendering. An opaque session token rejects stale page requests. Overlay
windows receive no PDF commands. SCIM version 2 adds the mutually exclusive PDF
view flag `2`; flag `1` still means editable raster. Source PDF bytes never cross IPC.

M6-3 is read-only: drawing, raster privacy, transforms and Save are disabled for a
PDF, while Copy, flat PNG export and drag-out use the existing current-page output.
Navigation does not alter the opened file. Show up to nine neighbouring thumbnails
and allow direct page-number navigation, keeping large documents out of an eager
full-document bitmap cache. Normal rendering uses two pixels per PDF point, capped
at 4096 pixels wide; thumbnails use 144 pixels. Zoom currently scales that preview;
resolution-aware rerendering is a follow-up rather than a second renderer.

## Consequences

Page tools and per-page histories follow in M6-4. Incremental standard annotation
saving follows in M6-5; destructive content removal in M6-6 must use a rewritten
file rather than leave secrets in earlier incremental revisions. Standard annotation
import follows in M6-7. None is claimed complete by the viewing milestone.

Native PDFium tests are explicitly marked as runtime-dependent, and CI runs them
with the pinned library on all three OSes. Tests use an original two-page PDF;
no competitor assets or sample documents are copied.
