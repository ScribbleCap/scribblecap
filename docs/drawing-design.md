# Design of the arrow, freehand strokes and readable colours

How these three pieces of `crates/core/src/geometry` work, where the methods come from and
how each number was chosen. The arrow is an original construction; the strokes and colours
use the published methods cited below.

## 1. Arrow (`arrow.rs`)

Original construction: a straight bar and a plain triangle. Every measure is a multiple of one
unit, so all arrows are the same drawing, scaled.

Five shapes were drawn at sizes 4 to 32, 30 px and 190 px long, over a cluttered background:

| Bar / head width / head length (× size) | Result |
|---|---|
| 0.5 / 2.0 / 1.8, flat back | Bar gets lost in the clutter |
| 0.6 / 2.4 / 2.1, swept back | Busier outline, no easier to read |
| **0.75 / 2.6 / 2.2, flat back** | **Chosen: strong bar, head clearly wider** |
| 0.75 / 2.6 / 2.3, swept back | As above, busier when short |
| 1.0 / 3.0 / 2.6, flat back | Too heavy from size 16 |

| Number | Value | Why |
|---|---|---|
| `UNIT_EXTRA` | 2 | unit = size + 2. Without it the head at size 4 is only 10 px wide; now 15.6 px. Hardly noticeable at size 32. |
| `BAR_HALF`, `HEAD_HALF`, `HEAD_LENGTH` | 0.375, 1.3, 2.2 | The chosen row. |
| `MIN_BAR` | 1.2 | Shorter arrows shrink as a whole, so they still show a bar and read as arrows. |
| `ROUNDING` | 0.16 | Softens the tail and the back corners. The tip stays sharp, exactly on the end point. |

Because of the shrinking, sizes look the same once an arrow is too short to show the
difference. A larger size is never lighter.

## 2. Freehand (`freehand.rs`)

`filter_points`: drop bad and repeated points → find corners → smooth between corners → drop
points that are not needed → round. `freehand_path`: the same corner search, a much weaker
smoothing, then a curve through the points.

| Step | Source |
|---|---|
| Corners | Wolin, Eoff, Hammond, "ShortStraw", SBIM 2008; two arm lengths after Xiong, LaViola, "Revisiting ShortStraw", SBIM 2009 |
| Smoothing | Reinsch, "Smoothing by Spline Functions", Numerische Mathematik 10, 1967; banded form from Green, Silverman, "Nonparametric Regression and Generalized Linear Models", 1994 |
| Less shrinking of curves | "Twicing": Tukey, "Exploratory Data Analysis", 1977 |
| Fewer points | Douglas, Peucker, Cartographica 10(2), 1973 |
| Curve | Catmull, Rom, 1974; centripetal form: Yuksel, Schaefer, Keyser, CAD 43(7), 2011 |

Two parts are our own additions: weakening the smoothing where the line misses the pointer,
and limiting each curve handle to the length of the neighbouring piece.

Numbers were chosen on a sheet of 18 strokes: loops of radius 4 to 50 px, corners of 30° to
150°, tremor with waves of 10, 20 and 30 px, small handwriting in whole pixels, a fast circle,
arches meeting in points, and a few uneven points. For each setting the drawn line was looked
at and its largest distance from the input measured.

| Number | Value | Tried, and why |
|---|---|---|
| `LAMBDA` | 5000 | 1500 leaves 20 px tremor visible; 8000 and 15000 pull small loops inwards. |
| twicing | on | Without it, arches and loops were drawn 1 to 2 px too small. |
| `MAX_MISS` | 0.8 px | 0.6 keeps 30 px tremor; 1.0 and 1.5 shrink loops. |
| `MISS_REACH` | 10 px | 6 and 8 mistake slow tremor for a real curve. |
| `MAX_SINGLE_MISS` | 1.8 px | 1.5 follows ordinary jitter; without it, small loops missed by up to 3 px. |
| `MISS_FACTOR`, `MISS_ROUNDS` | 0.25, 8 | A factor of 0.1 was no better overall. Eight rounds weaken smoothing up to about 16 000 times. |
| `SHORT_ARM`, `LONG_ARM` | 4, 10 px | First values; they separated every corner from every loop on the sheet. |
| `CORNER_TURN` | 60° | First value, kept: the fast circle on the sheet (29° between samples) stays round with room to spare, and 90° corners stay sharp. |
| `CORNER_SUDDEN` | 0.7 | First value, kept. Between a circle of radius 4 (0.5) and a true corner (1). |
| `DROP_DISTANCE` | 0.5 px | 0.25 saves far more points on curves; 0.8 looks the same but adds error. |
| `SAVED_STEP` | 1 px | 2 and 3 smooth saved points a second time, up to 1.3 px off. |
| `MIN_STEP` | 0.5 px | First value, kept. Too small to see. Also bounds the work per point. |
| `SAVED_STEPS` | 1/100 px | Invisible, and shortens each number in the file. |

Result on the sheet: the line stays within 2.3 px of the input, jitter included. Strokes keep
about 10 % of their points on nearly straight lines, about 70 % in tiny handwriting, and 85 to
100 % where the pointer recorded few points on a curve.

Known limits:

- Tremor of more than about 1.8 px is kept, because it cannot be told from a meant curve.
- Turns under 60° are drawn slightly rounded.
- Raw points drawn directly (older files, or a stroke in progress) are smoothed less than
  saved ones, so a very shaky stroke can shift by about 2 px once it is filtered.

8192 points take under 0.1 s in an unoptimised build on the machine used.

## 3. Readable colours (`contrast` in `text.rs`)

Black or white, whichever has the higher contrast ratio as defined by WCAG 2.2
(<https://www.w3.org/TR/WCAG22/#dfn-contrast-ratio>).

- The better of the two is never below √21 ≈ 4.58; WCAG asks 4.5 for text. All 16 777 216
  colours were checked once; the lowest was 4.5826, for `#CF0DCC`. The test suite checks a
  grid and every grey.
- Tinted or softened colours were not used: near the middle, any step away from pure black or
  white falls below 4.5.
- Pure red gets black (5.25) and not white (4.0), because of the same rule.
- Alpha is copied. The ratio describes the colours themselves; a translucent colour also
  depends on what is behind it.
- The formula needs a power of 2.4, and `powf` can differ between systems. It is computed as
  x² · ⁵√(x²), with the fifth root by Newton's method.

## Same bits everywhere

Only `+ − × ÷`, `sqrt`, `abs`, `min`, `max` and `round` are used. A test compares a fingerprint
of every coordinate bit of a stroke with fixed values. It gave the same values on macOS (ARM)
and in WebAssembly. Linux and Windows were not available here; the test covers them when run
there.
