# Artwork provenance

Product artwork must be authored for ScribbleCap or carry an explicit compatible
licence and attribution. Do not trace, extract, recolour or adapt another app's
icons, stamp set, screenshots, sounds, fonts or branded illustrations.

| Asset | Source and evidence | Licence / notes |
|---|---|---|
| App capture-frame / loop-arrow icon | `icon/scribblecap.svg`, an original design made with AI assistance. PNG and platform icon files are exports. | MIT OR Apache-2.0. |
| Signal check, alert and spark stamps | Vector coordinates in `crates/core/src/geometry/primitives.rs`, authored for this project; preview in `crates/core/tests/golden/render/signal_stamps.png`. No reference image used. | MIT OR Apache-2.0. |
| Earlier `approved`, `rejected`, `question`, `exclaim`, `perfect` stamps | Inline check, cross, question, exclamation and star paths in `crates/core/src/geometry/primitives.rs`, recorded as original vector badges when added. | MIT OR Apache-2.0. Kept so older files still open; not offered in the current palette. |
| New marker, highlighter, stamp and step toolbar glyphs | Inline paths in `ui/src/App.svelte`, authored during the same change from basic geometric primitives. | MIT OR Apache-2.0. No downloaded icon set. |
| Arrow shape | Original bar-and-triangle construction in `crates/core/src/geometry/arrow.rs`; see [drawing-design.md](../docs/drawing-design.md). | MIT OR Apache-2.0. |
| Step digits / text font | Unmodified Noto Sans Regular; source, SHA-256 and copyright in `crates/core/assets/fonts/README.md` and `OFL.txt`. | SIL OFL 1.1; separate from project code licensing. The built app includes the complete OFL notice in Third-party notices. |
| Rendering fixtures | Core renderer outputs from synthetic test documents, including the Signal golden. | No third-party screenshots or artwork. |

Earlier stamp names remain readable for file compatibility; the current palette offers
only the Signal set. The [original work rule](../AGENTS.md#hard-rules) applies to artwork
too. Licences of linked libraries are in
[third-party-notices.md](../docs/third-party-notices.md).

The M4-6 monochrome tray template is a new reduction of our own capture-frame /
loop-arrow icon: `icon/tray-template.svg`, with matching runtime line geometry in
`app/src/background.rs`. No external icon set or icon font was used.
