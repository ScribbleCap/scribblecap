//! Freehand strokes: smoothing, corner detection, point reduction and the drawn curve.
//!
//! Published algorithms used, each implemented here from its mathematical description:
//!
//! - Corners: turning angle over a short and a long arm. ShortStraw compares points across a
//!   window (A. Wolin, B. Eoff, T. Hammond, "ShortStraw: A Simple and Effective Corner Finder
//!   for Polylines", SBIM 2008); telling corners from tight curves with two arm lengths
//!   follows Y. Xiong, J. LaViola, "Revisiting ShortStraw", SBIM 2009.
//! - Smoothing: cubic smoothing spline (C. H. Reinsch, "Smoothing by Spline Functions",
//!   Numerische Mathematik 10, 1967), in the banded form of P. J. Green and B. W. Silverman,
//!   "Nonparametric Regression and Generalized Linear Models", 1994, section 2.3.
//!   Applied twice, the second time to the residual ("twicing"; J. W. Tukey, "Exploratory
//!   Data Analysis", 1977).
//! - Fewer points: D. H. Douglas, T. K. Peucker, "Algorithms for the Reduction of the Number
//!   of Points Required to Represent a Digitized Line or its Caricature", Cartographica 10(2),
//!   1973.
//! - Curve through the points: Catmull-Rom tangents (E. Catmull, R. Rom, "A Class of Local
//!   Interpolating Splines", 1974) with centripetal spacing (C. Yuksel, S. Schaefer,
//!   J. Keyser, "Parameterization and Applications of Catmull-Rom Curves", CAD 43(7), 2011).
//!
//! Only basic arithmetic and `sqrt` are used, so results are the same on every system.
//! `docs/drawing-design.md` explains the numbers. Lengths are in image pixels.

use crate::{Path, Point};

/// Input closer together than this is one position.
const MIN_STEP: f64 = 0.5;
/// Arms over which the turn at a point is measured.
const SHORT_ARM: f64 = 4.0;
const LONG_ARM: f64 = 10.0;
/// Sine of half the smallest turn that is a corner: 60 degrees.
const CORNER_TURN: f64 = 0.5;
/// How much of the long arm's turn the short arm must already show. A corner turns at once;
/// a curve turns gradually.
const CORNER_SUDDEN: f64 = 0.7;
/// Smoothing strength: waves shorter than about 2π·λ^¼ pixels are removed.
const LAMBDA: f64 = 5000.0;
/// Largest steady distance between the smoothed line and the pointer. Where it is exceeded,
/// smoothing is weakened.
const MAX_MISS: f64 = 0.8;
/// Largest distance between the smoothed line and any single pointer position.
const MAX_SINGLE_MISS: f64 = 1.8;
/// Reach, along the line, of the average that tells a steady miss from jitter.
const MISS_REACH: f64 = 10.0;
/// When drawing, smoothing fades out where points are further apart than this
/// on average: they were saved by
/// `filter_points` and are smooth already.
const SAVED_STEP: f64 = 1.0;
const MISS_ROUNDS: usize = 8;
const MISS_FACTOR: f64 = 0.25;
/// Most that a dropped point may lie off the straight line between its saved neighbours.
const DROP_DISTANCE: f64 = 0.5;
/// Saved coordinates are multiples of 1/100 pixel, except the two ends.
const SAVED_STEPS: f64 = 100.0;

/// Prepares the raw pointer positions of a finished stroke for storing.
pub fn filter_points(points: &[Point]) -> Vec<Point> {
    let points = distinct(points);
    let (corners, smooth) = smooth(&points, |_| 1.0);
    let mut saved = Vec::new();
    for run in corners.windows(2) {
        reduce(&smooth, run[0], run[1], &mut saved);
    }
    let count = saved.len();
    for p in saved.iter_mut().take(count.max(1) - 1).skip(1) {
        *p = Point::new(round(p.x), round(p.y));
    }
    saved.dedup();
    if saved.is_empty() {
        return points; // Zero or one position.
    }
    saved
}

/// Centre line of a stroke drawn `width` pixels wide, from its stored points.
///
/// Accepts any list, including raw input: that is smoothed in the same way. The line itself
/// does not depend on `width`.
pub fn freehand_path(points: &[Point], _width: f64) -> Path {
    let points = distinct(points);
    let mut path = Path::new();
    let Some(&first) = points.first() else {
        return path;
    };
    path.move_to(first);
    if points.len() == 1 {
        // A line without length: round caps make it a dot.
        path.line_to(first);
        return path;
    }
    let (corners, smooth) = smooth(&points, |step| {
        let f = (SAVED_STEP / step).min(1.0);
        f * f * f * f
    });
    for run in corners.windows(2) {
        curve_through(&smooth[run[0]..=run[1]], &mut path);
    }
    path
}

/// The finite points without those that hardly move. Always keeps the first and last.
fn distinct(points: &[Point]) -> Vec<Point> {
    let mut kept: Vec<Point> = Vec::new();
    let mut last = None;
    for &p in points.iter().filter(|p| p.is_finite()) {
        last = Some(p);
        if kept.last().is_none_or(|&k| distance(k, p) >= MIN_STEP) {
            kept.push(p);
        }
    }
    if let Some(p) = last
        && kept.last() != Some(&p)
    {
        if kept.len() > 1 {
            kept.pop();
        }
        kept.push(p);
    }
    kept
}

/// Splits the line at its corners and smooths each part. Returns the indices of the parts'
/// ends (first point, corners, last point) and the smoothed points, one for each input point.
/// Part ends do not move. `strength` scales the smoothing by the average
/// distance between points. A list of fewer than two points has no parts.
fn smooth(points: &[Point], strength: impl Fn(f64) -> f64) -> (Vec<usize>, Vec<Point>) {
    let steps: Vec<f64> = points.windows(2).map(|w| distance(w[0], w[1])).collect();
    let mut result = points.to_vec();
    if steps.is_empty() {
        return (Vec::new(), result);
    }
    let corners = find_corners(points, &steps);
    for run in corners.windows(2) {
        smooth_run(
            &points[run[0]..=run[1]],
            &steps[run[0]..run[1]],
            &strength,
            &mut result[run[0]..=run[1]],
        );
    }
    (corners, result)
}

fn find_corners(points: &[Point], steps: &[f64]) -> Vec<usize> {
    let last = points.len() - 1;
    let turns: Vec<f64> = (0..=last)
        .map(|i| {
            let long = turn(points, steps, i, LONG_ARM);
            let short = turn(points, steps, i, SHORT_ARM);
            if long >= CORNER_TURN && short >= CORNER_TURN && short >= CORNER_SUDDEN * long {
                short + long
            } else {
                0.0
            }
        })
        .collect();
    let mut corners = vec![0];
    for i in 1..last {
        // The sharpest point within a long arm on each side; the first of equals.
        let sharpest = |mut j: usize, forward: bool| {
            let mut walked = 0.0;
            loop {
                if forward {
                    walked += steps[j];
                    j += 1;
                } else {
                    j -= 1;
                    walked += steps[j];
                }
                if walked > LONG_ARM {
                    return true;
                }
                if turns[j] > turns[i] || (!forward && turns[j] == turns[i]) {
                    return false;
                }
                if j == 0 || j == last {
                    return true;
                }
            }
        };
        if turns[i] > 0.0 && sharpest(i, false) && sharpest(i, true) {
            corners.push(i);
        }
    }
    corners.push(last);
    corners
}

/// Sine of half the turn at point `i`, between chords that reach `arm` pixels along the line.
/// 0 is straight on, 1 is straight back.
fn turn(points: &[Point], steps: &[f64], i: usize, arm: f64) -> f64 {
    let (p, last) = (points[i], points.len() - 1);
    let mut left = arm;
    let mut j = i;
    let mut before = points[0];
    while j > 0 {
        if steps[j - 1] >= left {
            before = mix(points[j], points[j - 1], left / steps[j - 1]);
            break;
        }
        left -= steps[j - 1];
        j -= 1;
    }
    left = arm;
    j = i;
    let mut after = points[last];
    while j < last {
        if steps[j] >= left {
            after = mix(points[j], points[j + 1], left / steps[j]);
            break;
        }
        left -= steps[j];
        j += 1;
    }
    let (a, b) = (distance(before, p), distance(p, after));
    if a < MIN_STEP || b < MIN_STEP {
        return 0.0;
    }
    let cos =
        (p.x - before.x) / a * ((after.x - p.x) / b) + (p.y - before.y) / a * ((after.y - p.y) / b);
    ((1.0 - cos) / 2.0).max(0.0).sqrt()
}

/// Smoothing spline through one part, with its ends fixed. Starts with full smoothing, then
/// weakens it wherever the line steadily misses the input, as at the top of a tight curve.
fn smooth_run(
    points: &[Point],
    steps: &[f64],
    strength: &impl Fn(f64) -> f64,
    result: &mut [Point],
) {
    let n = points.len();
    if n < 3 {
        return;
    }
    let strength = LAMBDA * strength(steps.iter().sum::<f64>() / steps.len() as f64);
    // λ over each point's weight. Weighting by the length of line a point stands for makes
    // the result independent of how densely the pointer was sampled.
    let mut slack: Vec<f64> = (0..n)
        .map(|i| {
            if i == 0 || i == n - 1 {
                0.0
            } else {
                strength * 2.0 / (steps[i - 1] + steps[i])
            }
        })
        .collect();
    for _ in 0..MISS_ROUNDS {
        // Twicing: smooth what the first pass left over and add it back. This undoes most
        // of the pass's shrinking of curves but hardly any of its smoothing.
        let first = smoothing_spline(points, steps, &slack);
        let left: Vec<Point> = (0..n)
            .map(|i| Point::new(points[i].x - first[i].x, points[i].y - first[i].y))
            .collect();
        let second = smoothing_spline(&left, steps, &slack);
        let smoothed: Vec<Point> = (0..n)
            .map(|i| Point::new(first[i].x + second[i].x, first[i].y + second[i].y))
            .collect();
        if !smoothed.iter().all(|p| p.is_finite()) {
            return; // Coordinates beyond any image: keep the input.
        }
        result.copy_from_slice(&smoothed);
        let misses: Vec<bool> = (0..n)
            .map(|i| {
                steady_miss(points, steps, result, i) > MAX_MISS
                    || distance(points[i], result[i]) > MAX_SINGLE_MISS
            })
            .collect();
        if !misses.contains(&true) {
            return;
        }
        for (slack, miss) in slack.iter_mut().zip(misses) {
            if miss {
                *slack *= MISS_FACTOR;
            }
        }
    }
}

/// Length of the average offset between input and result near point `i`. Jitter cancels out.
fn steady_miss(points: &[Point], steps: &[f64], result: &[Point], i: usize) -> f64 {
    let offset = |j: usize| (result[j].x - points[j].x, result[j].y - points[j].y);
    let (mut x, mut y) = offset(i);
    let mut count = 1.0;
    let mut add = |j: usize| {
        let (dx, dy) = offset(j);
        x += dx;
        y += dy;
        count += 1.0;
    };
    let mut walked = 0.0;
    for j in (0..i).rev() {
        walked += steps[j];
        if walked > MISS_REACH {
            break;
        }
        add(j);
    }
    walked = 0.0;
    for j in i + 1..points.len() {
        walked += steps[j - 1];
        if walked > MISS_REACH {
            break;
        }
        add(j);
    }
    ((x / count) * (x / count) + (y / count) * (y / count)).sqrt()
}

/// Values at the knots of the cubic spline g that minimises
/// `Σ (points[i] − g[i])² / slack[i] + ∫ g″²`, the knots being `steps` apart.
///
/// Green and Silverman: solve `(R + Qᵀ S Q) γ = Qᵀ y` for the second derivatives γ, then
/// `g = y − S Q γ`, with S the diagonal of `slack`. The matrix has five diagonals and is
/// symmetric and positive definite, so it is factored as LDLᵀ without pivoting.
fn smoothing_spline(points: &[Point], steps: &[f64], slack: &[f64]) -> Vec<Point> {
    let m = points.len() - 2;
    // Column k of Q: its entries in rows k, k + 1 and k + 2.
    let q = |k: usize| {
        let (a, b) = (1.0 / steps[k], 1.0 / steps[k + 1]);
        [a, -a - b, b]
    };
    // D, and the first and second subdiagonals of L, by row.
    let mut d = vec![0.0; m];
    let mut l1 = vec![0.0; m];
    let mut l2 = vec![0.0; m];
    let mut gx = vec![0.0; m];
    let mut gy = vec![0.0; m];
    for k in 0..m {
        let c = q(k);
        let s = &slack[k..k + 3];
        d[k] = (steps[k] + steps[k + 1]) / 3.0
            + c[0] * c[0] * s[0]
            + c[1] * c[1] * s[1]
            + c[2] * c[2] * s[2];
        gx[k] = c[0] * points[k].x + c[1] * points[k + 1].x + c[2] * points[k + 2].x;
        gy[k] = c[0] * points[k].y + c[1] * points[k + 1].y + c[2] * points[k + 2].y;
        if k >= 2 {
            let far = q(k - 2)[2] * c[0] * s[0];
            l2[k] = far / d[k - 2];
            d[k] -= l2[k] * far;
            gx[k] -= l2[k] * gx[k - 2];
            gy[k] -= l2[k] * gy[k - 2];
        }
        if k >= 1 {
            let p = q(k - 1);
            let mut near = steps[k] / 6.0 + p[1] * c[0] * s[0] + p[2] * c[1] * s[1];
            if k >= 2 {
                near -= l2[k] * d[k - 2] * l1[k - 1];
            }
            l1[k] = near / d[k - 1];
            d[k] -= l1[k] * near;
            gx[k] -= l1[k] * gx[k - 1];
            gy[k] -= l1[k] * gy[k - 1];
        }
    }
    for g in [&mut gx, &mut gy] {
        for k in (0..m).rev() {
            g[k] /= d[k];
            if k + 1 < m {
                g[k] -= l1[k + 1] * g[k + 1];
            }
            if k + 2 < m {
                g[k] -= l2[k + 2] * g[k + 2];
            }
        }
    }
    let mut result = points.to_vec();
    for k in 0..m {
        for (i, c) in q(k).into_iter().enumerate() {
            result[k + i].x -= slack[k + i] * c * gx[k];
            result[k + i].y -= slack[k + i] * c * gy[k];
        }
    }
    result
}

/// Douglas-Peucker on `points[from..=to]`. Appends the kept points, without repeating the
/// first one when it already ends `out`.
fn reduce(points: &[Point], from: usize, to: usize, out: &mut Vec<Point>) {
    if out.is_empty() {
        out.push(points[from]);
    }
    let mut open = vec![(from, to)];
    while let Some((a, b)) = open.pop() {
        let mut worst = (DROP_DISTANCE, None);
        for i in a + 1..b {
            let off = distance_to_segment(points[i], points[a], points[b]);
            if off > worst.0 {
                worst = (off, Some(i));
            }
        }
        match worst.1 {
            Some(i) => open.extend([(i, b), (a, i)]),
            None => out.push(points[b]),
        }
    }
}

/// Appends a smooth curve through `points`, whose first point is where the path already is.
fn curve_through(points: &[Point], path: &mut Path) {
    let n = points.len();
    if n == 2 {
        path.line_to(points[1]);
        return;
    }
    let chords: Vec<f64> = points.windows(2).map(|w| distance(w[0], w[1])).collect();
    let mut tangents = vec![Point::default(); n];
    for i in 1..n - 1 {
        tangents[i] = tangent(
            points[i - 1],
            points[i],
            points[i + 1],
            chords[i - 1],
            chords[i],
        );
    }
    // At an end, aim at the neighbour's near control point: a curve without a wiggle.
    let end = |p: Point, near: Point, tangent: Point, chord: f64| {
        let c = Point::new(
            near.x + tangent.x * chord / 3.0,
            near.y + tangent.y * chord / 3.0,
        );
        unit(p, c)
    };
    let back = Point::new(-tangents[1].x, -tangents[1].y);
    tangents[0] = end(points[0], points[1], back, chords[0]);
    let t = end(points[n - 1], points[n - 2], tangents[n - 2], chords[n - 2]);
    tangents[n - 1] = Point::new(-t.x, -t.y);

    for i in 0..n - 1 {
        let (a, b, chord) = (points[i], points[i + 1], chords[i]);
        // A handle is a third of the chord, but no longer than the chord next to it:
        // otherwise a short piece would swing the long one beside it off the points.
        let before = if i > 0 { chords[i - 1] } else { chords[1] };
        let after = if i + 2 < n {
            chords[i + 1]
        } else {
            chords[n - 3]
        };
        let (ha, hb) = (before.min(chord / 3.0), after.min(chord / 3.0));
        let c1 = Point::new(a.x + tangents[i].x * ha, a.y + tangents[i].y * ha);
        let c2 = Point::new(b.x - tangents[i + 1].x * hb, b.y - tangents[i + 1].y * hb);
        if c1.is_finite() && c2.is_finite() {
            path.cubic_to(c1, c2, b);
        } else {
            path.line_to(b); // Coordinates near the limits of `f64`.
        }
    }
}

/// Unit tangent at `p` of the centripetal Catmull-Rom curve through its neighbours.
fn tangent(before: Point, p: Point, after: Point, d1: f64, d2: f64) -> Point {
    let (t1, t2) = (d1.sqrt(), d2.sqrt());
    if !(t1 > 0.0 && t2 > 0.0) {
        return unit(before, after);
    }
    let along =
        |a: f64, b: f64, c: f64| (b - a) / t1 * (t2 / (t1 + t2)) + (c - b) / t2 * (t1 / (t1 + t2));
    unit(
        Point::default(),
        Point::new(along(before.x, p.x, after.x), along(before.y, p.y, after.y)),
    )
}

/// Direction from `a` to `b` with length 1, or zero when there is none.
fn unit(a: Point, b: Point) -> Point {
    let d = distance(a, b);
    if d > 0.0 && d.is_finite() {
        Point::new((b.x - a.x) / d, (b.y - a.y) / d)
    } else {
        Point::default()
    }
}

/// Length of a→b; the squares cannot overflow or vanish.
fn distance(a: Point, b: Point) -> f64 {
    let (dx, dy) = ((b.x - a.x).abs(), (b.y - a.y).abs());
    let longest = dx.max(dy);
    if longest == 0.0 || !longest.is_finite() {
        return longest;
    }
    let (x, y) = (dx / longest, dy / longest);
    longest * (x * x + y * y).sqrt()
}

fn distance_to_segment(p: Point, a: Point, b: Point) -> f64 {
    let d = distance(a, b);
    let u = unit(a, b);
    let along = (p.x - a.x) * u.x + (p.y - a.y) * u.y;
    if along <= 0.0 {
        distance(p, a)
    } else if along >= d {
        distance(p, b)
    } else {
        ((p.x - a.x) * u.y - (p.y - a.y) * u.x).abs()
    }
}

fn mix(a: Point, b: Point, t: f64) -> Point {
    Point::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t)
}

fn round(v: f64) -> f64 {
    let rounded = (v * SAVED_STEPS).round() / SAVED_STEPS;
    if rounded.is_finite() { rounded } else { v }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::PathEl;

    /// Repeatable noise in [-amp, amp].
    struct Noise(u64);
    impl Noise {
        fn next(&mut self, amp: f64) -> f64 {
            self.0 = self
                .0
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            ((self.0 >> 11) as f64 / (1u64 << 53) as f64 * 2.0 - 1.0) * amp
        }
    }

    /// Points along straight pieces, `step` apart, with jitter.
    fn polyline(corners: &[(f64, f64)], step: f64, amp: f64) -> Vec<Point> {
        let mut noise = Noise(11);
        let mut points = Vec::new();
        for w in corners.windows(2) {
            let (a, b) = (Point::new(w[0].0, w[0].1), Point::new(w[1].0, w[1].1));
            let count = (distance(a, b) / step) as usize;
            points.extend((0..count).map(|i| mix(a, b, i as f64 / count as f64)));
        }
        let &(x, y) = corners.last().unwrap();
        points.push(Point::new(x, y));
        for p in &mut points {
            *p = Point::new(p.x + noise.next(amp), p.y + noise.next(amp));
        }
        points
    }

    fn circle(radius: f64, step: f64, amp: f64) -> Vec<Point> {
        let mut noise = Noise(5);
        (0..=(radius * 5.5 / step) as usize)
            .map(|i| {
                let (sin, cos) = (i as f64 * step / radius).sin_cos();
                Point::new(
                    100.0 + radius * cos + noise.next(amp),
                    100.0 + radius * sin + noise.next(amp),
                )
            })
            .collect()
    }

    /// The path as a dense polyline.
    fn trace(path: &Path) -> Vec<Point> {
        let mut out: Vec<Point> = Vec::new();
        for el in path.elements() {
            match *el {
                PathEl::MoveTo(p) | PathEl::LineTo(p) => out.push(p),
                PathEl::CubicTo(a, b, c) => {
                    let from = *out.last().unwrap();
                    out.extend((1..=16).map(|i| {
                        let t = f64::from(i) / 16.0;
                        let (ab, bc) = (mix(from, a, t), mix(b, c, t));
                        let mid = mix(a, b, t);
                        mix(mix(ab, mid, t), mix(mid, bc, t), t)
                    }));
                }
                PathEl::Close => panic!("a stroke is open"),
            }
        }
        out
    }

    fn off(p: Point, line: &[Point]) -> f64 {
        line.windows(2)
            .map(|w| distance_to_segment(p, w[0], w[1]))
            .fold(f64::INFINITY, f64::min)
    }

    fn worst(points: &[Point], line: &[Point]) -> f64 {
        points.iter().map(|&p| off(p, line)).fold(0.0, f64::max)
    }

    /// Sum of all turning along a line, in units where a U-turn is 2.
    fn wiggle(line: &[Point]) -> f64 {
        line.windows(3)
            .map(|w| {
                let (a, b) = (unit(w[0], w[1]), unit(w[1], w[2]));
                distance(a, b)
            })
            .sum()
    }

    fn drawn(raw: &[Point]) -> Vec<Point> {
        trace(&freehand_path(&filter_points(raw), 6.0))
    }

    #[test]
    fn a_shaky_line_becomes_smooth() {
        let raw = polyline(&[(0.0, 0.0), (300.0, 60.0)], 2.0, 1.2);
        let line = drawn(&raw);
        assert!(wiggle(&raw) > 50.0);
        assert!(wiggle(&line) < 2.0, "{}", wiggle(&line));
        // Slow tremor: 1.5 px waves, 30 px long. Larger ones may be meant, and are kept.
        let raw: Vec<Point> = (0..150)
            .map(|i| f64::from(i) * 2.0)
            .map(|x| Point::new(x, 50.0 + 1.5 * (x / 30.0 * std::f64::consts::TAU).sin()))
            .collect();
        let line = drawn(&raw);
        assert!(
            wiggle(&line) < wiggle(&raw) / 3.0,
            "{} {}",
            wiggle(&line),
            wiggle(&raw)
        );
        // Raw input, as found in older files, is smoothed too.
        let raw = polyline(&[(0.0, 0.0), (300.0, 60.0)], 2.0, 1.2);
        assert!(wiggle(&trace(&freehand_path(&raw, 6.0))) < wiggle(&raw) / 5.0);
    }

    #[test]
    fn sharp_corners_stay_sharp() {
        for tip in [(100.0, 100.0), (0.0, 100.0), (20.0, 30.0)] {
            let raw = polyline(&[(0.0, 0.0), (100.0, 0.0), tip], 3.0, 0.6);
            let line = drawn(&raw);
            assert!(
                off(Point::new(100.0, 0.0), &line) < 1.0,
                "reaches the corner"
            );
            let sharpest = line
                .windows(3)
                .map(|w| distance(unit(w[0], w[1]), unit(w[1], w[2])))
                .fold(0.0, f64::max);
            assert!(sharpest > 1.2, "turns at one point: {sharpest}");
        }
    }

    #[test]
    fn curves_do_not_get_corners() {
        for radius in [4.0, 6.0, 10.0, 25.0, 80.0] {
            let points = distinct(&circle(radius, 1.5, 0.2));
            let (corners, _) = smooth(&points, |_| 1.0);
            assert_eq!(corners.len(), 2, "radius {radius}: only the two ends");
        }
    }

    #[test]
    fn the_line_keeps_its_ends_and_follows_the_pointer() {
        for raw in [
            circle(4.0, 1.5, 0.3),
            circle(10.0, 2.5, 0.3),
            circle(60.0, 2.5, 1.0),
            polyline(
                &[(0.0, 0.0), (100.0, 0.0), (20.0, 60.0), (150.0, 80.0)],
                3.0,
                1.0,
            ),
            polyline(&[(0.0, 0.0), (3.0, 1.0)], 1.0, 0.0),
        ] {
            let saved = filter_points(&raw);
            assert_eq!((saved[0], saved.last()), (raw[0], raw.last()));
            for points in [&raw, &saved] {
                let line = trace(&freehand_path(points, 6.0));
                assert_eq!((line[0], line.last()), (raw[0], raw.last()));
                let miss = worst(&raw, &line);
                assert!(miss < 2.5, "misses by {miss}");
                let stray = worst(&line, &raw);
                assert!(stray < 2.5, "strays by {stray}");
            }
        }
    }

    #[test]
    fn a_long_piece_beside_a_short_one_does_not_bulge() {
        let points = [
            (0.0, 0.0),
            (400.0, 0.0),
            (404.0, 2.0),
            (406.0, 6.0),
            (406.0, 300.0),
        ]
        .map(|(x, y)| Point::new(x, y));
        let line = trace(&freehand_path(&points, 6.0));
        assert!(worst(&line, &points) < 2.0);
    }

    #[test]
    fn saved_points_take_less_space_and_draw_the_same_stroke() {
        for (raw, most) in [
            (polyline(&[(0.0, 0.0), (300.0, 60.0)], 2.0, 1.0), 0.15),
            (circle(60.0, 1.5, 0.8), 0.35),
            (circle(6.0, 1.0, 0.2), 0.6),
        ] {
            let saved = filter_points(&raw);
            assert!(
                (saved.len() as f64) < raw.len() as f64 * most,
                "{} of {}",
                saved.len(),
                raw.len()
            );
            let json = |p: &[Point]| serde_json::to_string(p).unwrap().len() as f64;
            assert!(json(&saved) < json(&raw) * most);
            // The drawn line passes through the saved points, close to the full smoothed line.
            let line = trace(&freehand_path(&saved, 6.0));
            assert!(worst(&saved, &line) < 0.7, "{}", worst(&saved, &line));
            let all = distinct(&raw);
            let (_, full) = smooth(&all, |_| 1.0);
            assert!(worst(&full, &line) < 1.0, "{}", worst(&full, &line));
        }
    }

    #[test]
    fn small_and_broken_input_is_handled() {
        let p = Point::new(5.25, 7.125);
        let bad = [
            Point::new(f64::NAN, 0.0),
            Point::new(0.0, f64::INFINITY),
            Point::new(f64::NEG_INFINITY, 1.0),
        ];
        assert!(filter_points(&[]).is_empty() && filter_points(&bad).is_empty());
        assert!(freehand_path(&[], 6.0).is_empty() && freehand_path(&bad, 6.0).is_empty());
        for points in [vec![p], vec![p; 5], [&bad[..], &[p, p], &bad[..]].concat()] {
            assert_eq!(filter_points(&points), [p]);
            assert_eq!(
                freehand_path(&points, 6.0).to_svg(),
                "M 5.25 7.125 L 5.25 7.125"
            );
        }
        // Bad and repeated points inside a stroke change nothing.
        let clean = polyline(&[(0.0, 0.0), (60.0, 0.0), (60.0, 60.0)], 3.0, 0.4);
        let messy: Vec<Point> = clean
            .iter()
            .flat_map(|&p| [p, bad[0], p, bad[1], p])
            .collect();
        assert_eq!(filter_points(&messy), filter_points(&clean));
        assert_eq!(freehand_path(&messy, 6.0), freehand_path(&clean, 6.0));
    }

    #[test]
    fn any_finite_list_gives_a_finite_path_with_the_same_ends() {
        let mut noise = Noise(3);
        for scale in [1e-300, 1e-3, 1.0, 100.0, 1e9, 1e150, 1e300, f64::MAX] {
            for count in [2, 3, 4, 7, 60] {
                let points: Vec<Point> = (0..count)
                    .map(|_| Point::new(noise.next(scale), noise.next(scale)))
                    .collect();
                for list in [filter_points(&points), points.clone()] {
                    let path = freehand_path(&list, 6.0);
                    assert!(path.points().all(Point::is_finite), "scale {scale}");
                    assert_eq!(path.points().next(), points.first().copied());
                    assert_eq!(path.points().last(), points.last().copied());
                }
            }
        }
        // There and back again on the same line.
        let points =
            [(0.0, 0.0), (50.0, 0.0), (0.0, 0.0), (50.0, 0.0)].map(|(x, y)| Point::new(x, y));
        assert_eq!(
            freehand_path(&points, 6.0).to_svg(),
            "M 0 0 L 50 0 L 0 0 L 50 0"
        );
    }

    #[test]
    fn long_strokes_are_quick() {
        let mut noise = Noise(9);
        let mut at = Point::new(0.0, 0.0);
        let wander: Vec<Point> = (0..8192)
            .map(|_| {
                at = Point::new(at.x + noise.next(3.0), at.y + noise.next(3.0));
                at
            })
            .collect();
        let spiral: Vec<Point> = (0..8192)
            .map(|i| f64::from(i) * 0.02)
            .map(|a| Point::new(a * 5.0 * a.cos(), a * 5.0 * a.sin()))
            .collect();
        let dense: Vec<Point> = (0..8192)
            .map(|i| Point::new(f64::from(i) * 0.01, 0.0))
            .collect();
        for points in [wander, spiral, dense] {
            let clock = std::time::Instant::now();
            let saved = filter_points(&points);
            let path = freehand_path(&saved, 6.0);
            let spent = clock.elapsed();
            assert!(!path.is_empty());
            // Far above the unoptimised time here; catches quadratic growth, not slow machines.
            assert!(spent.as_millis() < 2000, "{spent:?}");
            println!("8192 points: {spent:?}, {} saved", saved.len());
        }
    }

    #[test]
    fn results_are_the_same_bits_on_every_system() {
        let raw = polyline(
            &[(0.0, 0.0), (90.0, 10.0), (30.0, 70.0), (140.0, 90.0)],
            2.0,
            0.9,
        );
        let saved = filter_points(&raw);
        // FNV-1a over the bits of every coordinate.
        let print = |points: &mut dyn Iterator<Item = Point>| {
            points
                .flat_map(|p| [p.x.to_bits(), p.y.to_bits()])
                .fold(0xcbf2_9ce4_8422_2325_u64, |h, v| {
                    (h ^ v).wrapping_mul(0x100_0000_01b3)
                })
        };
        assert_eq!(
            [
                print(&mut saved.iter().copied()),
                print(&mut freehand_path(&saved, 6.0).points()),
                print(&mut freehand_path(&raw, 6.0).points()),
            ],
            [
                12706446756918051392,
                498162739716378807,
                12218549033245285452
            ]
        );
    }
}
