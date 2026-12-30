# PDFium runtime

Run `python3 scripts/setup-pdfium.py` from the repository root before opening PDFs
or packaging the app. This directory receives PDFium chromium/8206 and all supplied
licence notices after SHA-256 verification. They are bundled as application resources.
The downloader does not run downloaded programs. For another build, point the
absolute `SCRIBBLECAP_PDFIUM_PATH` at its shared library.

PDFium is BSD-3-Clause; bundled third-party licence notices are under `licenses/`.
The archive is from https://github.com/bblanchon/pdfium-binaries, built from the
Google PDFium source. Keep the supplied notices when redistributing the runtime.
They are also in the app's own list ([third-party-notices.md](../../docs/third-party-notices.md)).
