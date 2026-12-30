//! Arrow shape: a straight bar with a triangular head, as one filled outline.
//!
//! Original construction, no published algorithm. Every measure is a multiple of one unit,
//! so arrows of all sizes are the same drawing, scaled. `docs/drawing-design.md` explains the numbers.

use crate::geom::is_positive;
use crate::{Path, Point};

/// Added to `size` to get the unit: keeps the head visible at the smallest sizes.
const UNIT_EXTRA: f64 = 2.0;
/// Half the bar's thickness, in units.
const BAR_HALF: f64 = 0.375;
/// Tip to the back of the head, in units.
const HEAD_LENGTH: f64 = 2.2;
/// Half the head's width, in units.
const HEAD_HALF: f64 = 1.3;
/// Bar that always stays visible, in units. Shorter arrows shrink as a whole.
const MIN_BAR: f64 = 1.2;
/// How far the rounding of the tail and the head's back corners reaches, in units.
const ROUNDING: f64 = 0.16;

/// Filled outline of an arrow from `start` to its tip at `end`. `size` is the element's
/// `width`. Returns an empty path when there is nothing to draw.
pub fn arrow_outline(start: Point, end: Point, size: f64, head_at_start: bool) -> Path {
    let (dx, dy) = (end.x - start.x, end.y - start.y);
    // Dividing by the longer side first keeps the squares in range at any length.
    let longest = dx.abs().max(dy.abs());
    if !(start.is_finite() && end.is_finite() && is_positive(longest) && is_positive(size)) {
        return Path::new();
    }
    let (sx, sy) = (dx / longest, dy / longest);
    let norm = (sx * sx + sy * sy).sqrt();
    let (ux, uy) = (sx / norm, sy / norm);
    let length = longest * norm;

    let heads = if head_at_start { 2.0 } else { 1.0 };
    let unit = (size + UNIT_EXTRA).min(length / (heads * HEAD_LENGTH + MIN_BAR));

    // `along` runs from the given end towards the other one, `side` to the right of start→end.
    let from_start = |along: f64, side: f64| {
        let (a, s) = (along * unit, side * unit);
        Point::new(start.x + ux * a - uy * s, start.y + uy * a + ux * s)
    };
    let from_end = |along: f64, side: f64| {
        let (a, s) = (along * unit, side * unit);
        Point::new(end.x - ux * a - uy * s, end.y - uy * a + ux * s)
    };

    let mut path = Path::new();
    if head_at_start {
        path.move_to(start);
        head_side(&mut path, &from_start, -1.0, true);
    } else {
        path.move_to(from_start(0.0, 0.0));
        round_corner(
            &mut path,
            from_start(0.0, -BAR_HALF + ROUNDING),
            from_start(0.0, -BAR_HALF),
            from_start(ROUNDING, -BAR_HALF),
        );
    }
    head_side(&mut path, &from_end, -1.0, false);
    path.line_to(end);
    head_side(&mut path, &from_end, 1.0, true);
    if head_at_start {
        head_side(&mut path, &from_start, 1.0, false);
    } else {
        round_corner(
            &mut path,
            from_start(ROUNDING, BAR_HALF),
            from_start(0.0, BAR_HALF),
            from_start(0.0, BAR_HALF - ROUNDING),
        );
    }
    path.close();
    if path.points().all(Point::is_finite) {
        path
    } else {
        Path::new()
    }
}

/// One side of a head: the inner corner at the bar and the rounded back corner, in the order
/// met when walking away from the tip (`leaving`) or towards it.
fn head_side(path: &mut Path, at: &impl Fn(f64, f64) -> Point, side: f64, leaving: bool) {
    let slant = (HEAD_LENGTH * HEAD_LENGTH + HEAD_HALF * HEAD_HALF).sqrt();
    let edge = at(
        HEAD_LENGTH * (1.0 - ROUNDING / slant),
        side * HEAD_HALF * (1.0 - ROUNDING / slant),
    );
    let corner = at(HEAD_LENGTH, side * HEAD_HALF);
    let back = at(HEAD_LENGTH, side * (HEAD_HALF - ROUNDING));
    let inner = at(HEAD_LENGTH, side * BAR_HALF);
    if leaving {
        round_corner(path, edge, corner, back);
        path.line_to(inner);
    } else {
        path.line_to(inner);
        round_corner(path, back, corner, edge);
    }
}

/// Line to `from`, then a curve to `to` that stays inside `corner`: the quadratic Bézier with
/// `corner` as its control point, written as a cubic.
fn round_corner(path: &mut Path, from: Point, corner: Point, to: Point) {
    let towards = |p: Point| {
        Point::new(
            p.x + (corner.x - p.x) * (2.0 / 3.0),
            p.y + (corner.y - p.y) * (2.0 / 3.0),
        )
    };
    path.line_to(from).cubic_to(towards(from), towards(to), to);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::PathEl;

    const START: Point = Point::new(30.0, 40.0);

    /// Unsigned area; the rounded corners count by their end points.
    fn area(path: &Path) -> f64 {
        let points: Vec<Point> = path
            .elements()
            .iter()
            .filter_map(|el| match *el {
                PathEl::MoveTo(p) | PathEl::LineTo(p) | PathEl::CubicTo(_, _, p) => Some(p),
                PathEl::Close => None,
            })
            .collect();
        let next = points.iter().cycle().skip(1);
        let twice: f64 = points
            .iter()
            .zip(next)
            .map(|(a, b)| a.x * b.y - b.x * a.y)
            .sum();
        twice.abs() / 2.0
    }

    /// Largest distance of any outline point from the line start→end.
    fn half_width(path: &Path, start: Point, end: Point) -> f64 {
        let (dx, dy) = (end.x - start.x, end.y - start.y);
        let length = (dx * dx + dy * dy).sqrt();
        path.points()
            .map(|p| (((p.x - start.x) * dy - (p.y - start.y) * dx) / length).abs())
            .fold(0.0, f64::max)
    }

    #[test]
    fn tips_are_exact_and_nothing_passes_the_ends() {
        for end in [
            Point::new(130.3, -17.7),
            Point::new(30.0, 41.0),
            Point::new(-900.1, 40.0),
        ] {
            for size in [0.1, 4.0, 13.7, 32.0] {
                for both in [false, true] {
                    let path = arrow_outline(START, end, size, both);
                    assert!(path.points().any(|p| p == end));
                    assert!(
                        path.points().any(|p| p == START),
                        "starts at the start point"
                    );
                    let (dx, dy) = (end.x - START.x, end.y - START.y);
                    let square = dx * dx + dy * dy;
                    for p in path.points() {
                        let t = ((p.x - START.x) * dx + (p.y - START.y) * dy) / square;
                        assert!((-1e-9..=1.0 + 1e-9).contains(&t));
                        assert!((t < 1.0 - 1e-9) || p == end, "one sharp tip");
                        assert!(
                            !both || t > 1e-9 || p == START,
                            "one sharp tip at the start"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn it_is_one_closed_outline() {
        for both in [false, true] {
            let path = arrow_outline(START, Point::new(200.0, 90.0), 8.0, both);
            let els = path.elements();
            assert!(matches!(els[0], PathEl::MoveTo(_)));
            assert_eq!(els.last(), Some(&PathEl::Close));
            assert!(
                els[1..els.len() - 1]
                    .iter()
                    .all(|el| matches!(el, PathEl::LineTo(_) | PathEl::CubicTo(..)))
            );
        }
    }

    #[test]
    fn a_second_head_mirrors_the_first() {
        let end = Point::new(230.0, 40.0);
        let points: Vec<Point> = arrow_outline(START, end, 10.0, true).points().collect();
        for p in &points {
            let mirrored = 260.0 - p.x;
            assert!(
                points
                    .iter()
                    .any(|q| (q.x - mirrored).abs() < 1e-9 && (q.y - p.y).abs() < 1e-9)
            );
        }
    }

    #[test]
    fn larger_sizes_never_look_lighter() {
        for length in [1.0, 10.0, 25.0, 40.0, 80.0, 120.0, 600.0] {
            for both in [false, true] {
                let end = Point::new(START.x + length, START.y);
                let mut previous = (0.0, 0.0);
                for step in 1..=80 {
                    let path = arrow_outline(START, end, f64::from(step) / 2.0, both);
                    let now = (area(&path), half_width(&path, START, end));
                    assert!(now.0 >= previous.0 - 1e-9 && now.1 >= previous.1 - 1e-9);
                    previous = now;
                }
            }
        }
        // With room to show it, every size step in the editor is visibly heavier.
        let end = Point::new(400.0, 40.0);
        let weight = |size| area(&arrow_outline(START, end, size, true));
        for size in 4..32 {
            assert!(weight(f64::from(size) + 1.0) > weight(f64::from(size)) * 1.02);
        }
    }

    #[test]
    fn any_length_keeps_a_head_and_a_bar() {
        for length in [1e-300, 1e-6, 0.5, 3.0, 17.0, 5000.0, 1e200] {
            for both in [false, true] {
                let end = Point::new(length, 0.0);
                let path = arrow_outline(Point::default(), end, 32.0, both);
                assert!(!path.is_empty());
                assert!(
                    path.points()
                        .all(|p| p.is_finite() && p.x >= 0.0 && p.x <= length)
                );
                let half = path.points().map(|p| p.y.abs()).fold(0.0, f64::max);
                assert!(half > 0.0);
                assert!(half <= length, "a short arrow is not wider than it is long");
            }
        }
    }

    #[test]
    fn turning_the_ends_turns_the_same_shape() {
        // Rotations with exact sine and cosine.
        for (cos, sin) in [
            (0.0, 1.0),
            (-1.0, 0.0),
            (0.0, -1.0),
            (0.6, 0.8),
            (-0.28, 0.96),
        ] {
            for (length, both) in [(9.0, false), (150.0, false), (150.0, true)] {
                let origin = Point::default();
                let flat = arrow_outline(origin, Point::new(length, 0.0), 12.0, both);
                let end = Point::new(length * cos, length * sin);
                let turned = arrow_outline(origin, end, 12.0, both);
                assert_eq!(flat.elements().len(), turned.elements().len());
                for (p, q) in flat.points().zip(turned.points()) {
                    assert!((p.x * cos - p.y * sin - q.x).abs() < 1e-9);
                    assert!((p.x * sin + p.y * cos - q.y).abs() < 1e-9);
                }
            }
        }
    }

    #[test]
    fn nothing_to_draw_gives_an_empty_path() {
        let end = Point::new(100.0, 40.0);
        assert!(arrow_outline(START, START, 8.0, true).is_empty());
        for size in [0.0, -1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert!(arrow_outline(START, end, size, false).is_empty());
        }
        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            for p in [Point::new(bad, 0.0), Point::new(0.0, bad)] {
                assert!(arrow_outline(p, end, 8.0, false).is_empty());
                assert!(arrow_outline(START, p, 8.0, true).is_empty());
            }
        }
    }
}
