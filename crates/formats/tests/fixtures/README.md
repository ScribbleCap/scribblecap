# Test fixtures

Synthetic, project-generated inputs only. No photos or third-party files.

| File | What | How it was made |
|---|---|---|
| `gradient-8x4-alpha.heic` | 8×4 RGBA, pixel `(x, y)` = `(32x, 64y, 128, x < 4 ? 255 : 128)` | A PNG written by a short script, then `heif-enc -e x265 -L` (libheif 1.23.7, x265 4.3, lossless) |

The HEIC is checked in because CI cannot write HEIC: ScribbleCap builds libheif
without an HEVC encoder (see `docs/raster-formats.md`). AVIF test inputs are
encoded during the tests.
