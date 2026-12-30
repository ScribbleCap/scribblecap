//! Deterministic bundled-font shaping and image-pixel glyph outlines.
use rustybuzz::{
    Face, UnicodeBuffer,
    ttf_parser::{GlyphId, OutlineBuilder},
};
use unicode_segmentation::UnicodeSegmentation;

use super::primitives::{circle, fill, rounded_rect};
use super::{PaintedPath, UnsupportedShape};
use crate::path::PathEl;
use crate::{Color, Path, Point, Rect, Step, Text, TextAlign, TextStyle};

const FONT: &[u8] = include_bytes!("../../assets/fonts/NotoSans-Regular.ttf");
const MAX_TEXT: usize = 16_384;

/// The glyph path and logical box, before decoration. Origin is the top-left of
/// the font's ascender box; width includes the requested wrapping/alignment box.
#[derive(Clone, Debug, PartialEq)]
pub struct TextLayout {
    pub path: Path,
    pub width: f64,
    pub height: f64,
}

fn face() -> Face<'static> {
    Face::from_slice(FONT, 0).expect("bundled Noto Sans is a valid font")
}

fn shape(face: &Face<'_>, text: &str) -> Result<Vec<rustybuzz::GlyphBuffer>, UnsupportedShape> {
    let bidi = unicode_bidi::BidiInfo::new(text, None);
    let mut result = Vec::new();
    if let Some(paragraph) = bidi.paragraphs.first() {
        let (levels, runs) = bidi.visual_runs(paragraph, paragraph.range.clone());
        for run in runs {
            let mut buffer = UnicodeBuffer::new();
            buffer.push_str(&text[run.clone()]);
            buffer.guess_segment_properties();
            buffer.set_direction(if levels[run.start].is_rtl() {
                rustybuzz::Direction::RightToLeft
            } else {
                rustybuzz::Direction::LeftToRight
            });
            let buffer = rustybuzz::shape(face, &[], buffer);
            if buffer.glyph_infos().iter().any(|g| g.glyph_id == 0) {
                return Err(UnsupportedShape(
                    "text contains a glyph absent from bundled Noto Sans",
                ));
            }
            result.push(buffer);
        }
    }
    Ok(result)
}

fn advance(face: &Face<'_>, text: &str, scale: f64) -> Result<f64, UnsupportedShape> {
    Ok(shape(face, text)?
        .iter()
        .flat_map(|b| b.glyph_positions())
        .map(|p| f64::from(p.x_advance) * scale)
        .sum())
}

fn wrap<'a>(
    face: &Face<'_>,
    text: &'a str,
    scale: f64,
    width: Option<f64>,
) -> Result<Vec<&'a str>, UnsupportedShape> {
    let Some(width) = width else {
        return Ok(vec![text]);
    };
    let budget = std::cell::Cell::new(1_000_000_usize);
    let measure = |value: &str| {
        let remaining = budget
            .get()
            .checked_sub(value.len())
            .ok_or(UnsupportedShape("text wrapping exceeds shaping budget"))?;
        budget.set(remaining);
        advance(face, value, scale)
    };
    let mut lines = Vec::new();
    let mut start = 0;
    while start < text.len() {
        let remaining = &text[start..];
        if measure(remaining)? <= width {
            lines.push(remaining);
            break;
        }
        let mut end = 0;
        for (boundary, _) in unicode_linebreak::linebreaks(remaining) {
            if measure(remaining[..boundary].trim_end())? > width {
                break;
            }
            end = boundary;
        }
        if end == 0 {
            for (i, grapheme) in remaining.grapheme_indices(true) {
                let boundary = i + grapheme.len();
                if end > 0 && measure(&remaining[..boundary])? > width {
                    break;
                }
                end = boundary;
            }
        }
        lines.push(remaining[..end].trim_end());
        start += end;
    }
    if text.is_empty() {
        lines.push("");
    }
    Ok(lines)
}

/// Shape text using bundled Noto Sans only. Unknown family names use that font;
/// unsupported glyphs, invalid metrics and excessive input return explicit errors.
pub fn layout_text(text: &Text) -> Result<TextLayout, UnsupportedShape> {
    if text.text.len() > MAX_TEXT
        || !text.origin.is_finite()
        || !text.font_size.is_finite()
        || text.font_size <= 0.0
        || text.wrap_width.is_some_and(|w| !w.is_finite() || w <= 0.0)
    {
        return Err(UnsupportedShape("invalid or excessive text layout"));
    }
    let face = face();
    let scale = text.font_size / f64::from(face.units_per_em());
    let ascent = f64::from(face.ascender()) * scale;
    let line_height = f64::from(
        i32::from(face.ascender()) - i32::from(face.descender()) + i32::from(face.line_gap()),
    ) * scale;
    let normalized = text
        .text
        .replace("\r\n", "\n")
        .replace('\r', "\n")
        .replace('\t', "    ");
    if normalized.len() > MAX_TEXT {
        return Err(UnsupportedShape("normalized text exceeds layout limit"));
    }
    let mut lines = Vec::new();
    for paragraph in normalized.split('\n') {
        lines.extend(wrap(&face, paragraph, scale, text.wrap_width)?);
    }
    let widths = lines
        .iter()
        .map(|s| advance(&face, s, scale))
        .collect::<Result<Vec<_>, _>>()?;
    let width = text
        .wrap_width
        .unwrap_or_else(|| widths.iter().copied().fold(0.0, f64::max));
    let height = line_height * lines.len() as f64;
    if !width.is_finite()
        || !height.is_finite()
        || width > f64::from(f32::MAX)
        || height > f64::from(f32::MAX)
    {
        return Err(UnsupportedShape("text metrics exceed geometry limits"));
    }
    let mut outline = GlyphOutline {
        path: Path::new(),
        pen: Point::new(0.0, 0.0),
        scale,
        current: Point::new(0.0, 0.0),
    };
    for (index, (line, measured)) in lines.iter().zip(widths).enumerate() {
        let offset = match text.align {
            TextAlign::Left => 0.0,
            TextAlign::Center => (width - measured) / 2.0,
            TextAlign::Right => width - measured,
        };
        let mut x = text.origin.x + offset;
        let baseline = text.origin.y + ascent + index as f64 * line_height;
        for glyphs in shape(&face, line)? {
            for (info, pos) in glyphs.glyph_infos().iter().zip(glyphs.glyph_positions()) {
                outline.pen = Point::new(
                    x + f64::from(pos.x_offset) * scale,
                    baseline - f64::from(pos.y_offset) * scale,
                );
                face.outline_glyph(GlyphId(info.glyph_id as u16), &mut outline);
                x += f64::from(pos.x_advance) * scale;
            }
        }
    }

    Ok(TextLayout {
        path: outline.path,
        width,
        height,
    })
}

struct GlyphOutline {
    path: Path,
    pen: Point,
    scale: f64,
    current: Point,
}
impl GlyphOutline {
    fn point(&self, x: f32, y: f32) -> Point {
        Point::new(
            self.pen.x + f64::from(x) * self.scale,
            self.pen.y - f64::from(y) * self.scale,
        )
    }
}
impl OutlineBuilder for GlyphOutline {
    fn move_to(&mut self, x: f32, y: f32) {
        self.current = self.point(x, y);
        self.path.move_to(self.current);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.current = self.point(x, y);
        self.path.line_to(self.current);
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let control = self.point(x1, y1);
        let end = self.point(x, y);
        let a = Point::new(
            self.current.x + (control.x - self.current.x) * (2.0 / 3.0),
            self.current.y + (control.y - self.current.y) * (2.0 / 3.0),
        );
        let b = Point::new(
            end.x + (control.x - end.x) * (2.0 / 3.0),
            end.y + (control.y - end.y) * (2.0 / 3.0),
        );
        self.path.cubic_to(a, b, end);
        self.current = end;
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let end = self.point(x, y);
        self.path
            .cubic_to(self.point(x1, y1), self.point(x2, y2), end);
        self.current = end;
    }
    fn close(&mut self) {
        self.path.close();
    }
}

/// Colour that stays readable against `color`: black or white, whichever has the higher
/// contrast ratio, with `color`'s alpha.
///
/// Contrast ratio and relative luminance as defined in W3C, "Web Content Accessibility
/// Guidelines (WCAG) 2.2", 2023, <https://www.w3.org/TR/WCAG22/#dfn-contrast-ratio>. The
/// better of the two is always at least √21 ≈ 4.58, above the 4.5 that WCAG asks of text.
fn contrast(color: Color) -> Color {
    let luminance = relative_luminance(color);
    let on_white = 1.05 / (luminance + 0.05);
    let on_black = (luminance + 0.05) / 0.05;
    let level = if on_white >= on_black { 255 } else { 0 };
    Color::rgba(level, level, level, color.a)
}

/// WCAG relative luminance, 0 for black to 1 for white. Ignores alpha.
fn relative_luminance(color: Color) -> f64 {
    let linear = |channel: u8| {
        let c = f64::from(channel) / 255.0;
        if c <= 0.04045 {
            c / 12.92
        } else {
            let base = (c + 0.055) / 1.055;
            // base^2.4 = base² · (base²)^⅕; `powf` differs between systems.
            base * base * fifth_root(base * base)
        }
    };
    0.2126 * linear(color.r) + 0.7152 * linear(color.g) + 0.0722 * linear(color.b)
}

/// Fifth root of a value in (0, 1], by Newton's method from above.
fn fifth_root(value: f64) -> f64 {
    let mut root = 1.0;
    // The smallest value used, 0.0081, needs 8 steps; the rest is margin.
    for _ in 0..12 {
        let fourth = root * root * root * root;
        root = (4.0 * root + value / fourth) / 5.0;
    }
    root
}

/// The area a text element covers in image pixels: the layout box, plus the
/// padding and pointer of a bubble. The editor uses it for hit testing and handles.
pub fn text_bounds(text: &Text) -> Result<Rect, UnsupportedShape> {
    let layout = layout_text(text)?;
    Ok(match text.style {
        TextStyle::Bubble => {
            let pad = text.font_size * 0.3;
            Rect::new(
                text.origin.x - pad,
                text.origin.y - pad,
                layout.width + 2.0 * pad,
                layout.height + 3.0 * pad,
            )
        }
        TextStyle::Plain | TextStyle::Label => {
            Rect::new(text.origin.x, text.origin.y, layout.width, layout.height)
        }
    })
}

pub(super) fn text_paths(text: &Text) -> Result<Vec<PaintedPath>, UnsupportedShape> {
    let layout = layout_text(text)?;
    let mut paths = Vec::new();
    if text.text.is_empty() {
        return Ok(paths);
    }
    if text.style == TextStyle::Bubble {
        let pad = text.font_size * 0.3;
        let rect = Rect::new(
            text.origin.x - pad,
            text.origin.y - pad,
            layout.width + 2.0 * pad,
            layout.height + 2.0 * pad,
        );
        let mut tail = Path::new();
        tail.move_to(Point::new(rect.x + pad, rect.y + rect.height - pad))
            .line_to(Point::new(rect.x + pad, rect.y + rect.height + pad))
            .line_to(Point::new(rect.x + 3.0 * pad, rect.y + rect.height - pad))
            .close();
        fill(&mut paths, tail, contrast(text.color));
        fill(&mut paths, rounded_rect(rect, pad), contrast(text.color));
    }
    fill(&mut paths, layout.path, text.color);
    Ok(paths)
}

pub(super) fn step_paths(step: &Step) -> Result<Vec<PaintedPath>, UnsupportedShape> {
    if !step.center.is_finite()
        || !step.diameter.is_finite()
        || step.diameter <= 0.0
        || step.number == 0
    {
        return Err(UnsupportedShape("invalid step geometry"));
    }
    let text = Text {
        origin: Point::new(0.0, 0.0),
        text: step.number.to_string(),
        style: TextStyle::Plain,
        color: contrast(step.color),
        font_size: 1.0,
        font: None,
        wrap_width: None,
        align: TextAlign::Left,
        attached_to: None,
    };
    let layout = layout_text(&text)?;
    // Fit and center the actual ink, including multi-digit u32 numbers.
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    );
    for p in layout.path.points() {
        min_x = min_x.min(p.x);
        min_y = min_y.min(p.y);
        max_x = max_x.max(p.x);
        max_y = max_y.max(p.y);
    }
    // Sideways, balance the ink's area, not its edges: "1" has a flag on one side only and
    // looks pushed over when its edges are centred.
    let middle = middle_of_area(&layout.path).unwrap_or((min_x + max_x) / 2.0);
    let half_width = (middle - min_x).max(max_x - middle);
    let scale = (step.diameter * 0.325 / half_width).min(step.diameter * 0.55 / (max_y - min_y));
    let path = layout.path.map_points(|p| {
        Point::new(
            step.center.x + (p.x - middle) * scale,
            step.center.y + (p.y - (min_y + max_y) / 2.0) * scale,
        )
    });
    let mut paths = Vec::new();
    fill(
        &mut paths,
        circle(step.center, step.diameter / 2.0),
        step.color,
    );
    fill(&mut paths, path, contrast(step.color));
    Ok(paths)
}

/// Horizontal centre of the filled area: the polygon centroid (Green's theorem), with curves
/// cut into short lines. Holes run the other way round, so they subtract.
fn middle_of_area(path: &Path) -> Option<f64> {
    const PIECES: u32 = 8;
    let (mut area, mut moment) = (0.0, 0.0);
    let (mut start, mut at) = (Point::default(), Point::default());
    let mut line = |a: Point, b: Point| {
        let cross = a.x * b.y - b.x * a.y;
        area += cross / 2.0;
        moment += (a.x + b.x) * cross / 6.0;
    };
    for el in path.elements() {
        match *el {
            PathEl::MoveTo(p) => {
                line(at, start);
                (start, at) = (p, p);
            }
            PathEl::LineTo(p) => {
                line(at, p);
                at = p;
            }
            PathEl::CubicTo(c1, c2, p) => {
                let from = at;
                for i in 1..=PIECES {
                    let t = f64::from(i) / f64::from(PIECES);
                    let u = 1.0 - t;
                    let mix = |a: f64, b: f64, c: f64, d: f64| {
                        u * u * u * a + 3.0 * u * u * t * b + 3.0 * u * t * t * c + t * t * t * d
                    };
                    let next =
                        Point::new(mix(from.x, c1.x, c2.x, p.x), mix(from.y, c1.y, c2.y, p.y));
                    line(at, next);
                    at = next;
                }
            }
            PathEl::Close => {
                line(at, start);
                at = start;
            }
        }
    }
    line(at, start);
    (area != 0.0).then(|| moment / area)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(style: TextStyle) -> Text {
        Text {
            origin: Point::new(10.0, 20.0),
            text: "Hello\nworld".into(),
            style,
            color: Color::rgba(229, 25, 74, 255),
            font_size: 20.0,
            font: None,
            wrap_width: None,
            align: TextAlign::Left,
            attached_to: None,
        }
    }

    #[test]
    fn bounds_cover_the_layout_and_bubble_decoration() {
        let plain = text(TextStyle::Plain);
        let layout = layout_text(&plain).unwrap();
        let bounds = text_bounds(&plain).unwrap();
        assert_eq!(bounds, Rect::new(10.0, 20.0, layout.width, layout.height));
        assert!(layout.height > 2.0 * 20.0, "two lines");
        let bubble = text_bounds(&text(TextStyle::Bubble)).unwrap();
        assert_eq!((bubble.x, bubble.y), (4.0, 14.0));
        assert_eq!(bubble.width, layout.width + 12.0);
        assert_eq!(bubble.height, layout.height + 18.0, "pointer below the box");
    }

    #[test]
    fn bounds_follow_wrap_width_and_reject_invalid_text() {
        let mut wrapped = text(TextStyle::Plain);
        wrapped.wrap_width = Some(300.0);
        assert_eq!(text_bounds(&wrapped).unwrap().width, 300.0);
        wrapped.font_size = -1.0;
        assert!(text_bounds(&wrapped).is_err());
    }

    #[test]
    fn area_centre_balances_the_ink_and_subtracts_holes() {
        let mut path = Path::new();
        let mut square = |x: f64, size: f64, reverse: bool| {
            let mut corners = [(x, 0.0), (x + size, 0.0), (x + size, size), (x, size)];
            if reverse {
                corners.reverse();
            }
            path.move_to(Point::new(corners[0].0, corners[0].1));
            for (x, y) in &corners[1..] {
                path.line_to(Point::new(*x, *y));
            }
            path.close();
        };
        square(0.0, 4.0, false);
        square(0.0, 2.0, true);
        // (16 * 2 - 4 * 1) / 12
        assert!((middle_of_area(&path).unwrap() - 7.0 / 3.0).abs() < 1e-12);
        assert_eq!(middle_of_area(&Path::new()), None);
    }

    #[test]
    fn the_stem_of_a_one_is_near_the_middle_of_its_circle() {
        let paths = step_paths(&Step {
            center: Point::new(0.0, 0.0),
            number: 1,
            color: Color::rgb(255, 220, 80),
            diameter: 60.0,
        })
        .unwrap();
        let right = paths[1].path.points().map(|p| p.x).fold(f64::MIN, f64::max);
        let left = paths[1].path.points().map(|p| p.x).fold(f64::MAX, f64::min);
        assert!(right < -left, "{left}..{right}");
    }

    /// WCAG contrast ratio, written separately from the code under test.
    fn ratio(a: Color, b: Color) -> f64 {
        let luminance = |c: Color| {
            let linear = |v: u8| {
                let v = f64::from(v) / 255.0;
                if v <= 0.04045 {
                    v / 12.92
                } else {
                    ((v + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * linear(c.r) + 0.7152 * linear(c.g) + 0.0722 * linear(c.b)
        };
        let (a, b) = (luminance(a) + 0.05, luminance(b) + 0.05);
        a.max(b) / a.min(b)
    }

    #[test]
    fn contrast_is_readable_for_every_colour() {
        // Every 5th level of each channel, and every grey.
        let levels = || (0..=255).step_by(5);
        let all = levels()
            .flat_map(|r| levels().flat_map(move |g| levels().map(move |b| Color::rgb(r, g, b))));
        for color in all.chain((0..=255).map(|v| Color::rgb(v, v, v))) {
            let ratio = ratio(color, contrast(color));
            assert!(ratio >= 4.58, "{color}: {ratio}");
        }
        let (black, white) = (Color::rgb(0, 0, 0), Color::rgb(255, 255, 255));
        assert_eq!(contrast(white), black);
        assert_eq!(contrast(black), white);
        assert_eq!(contrast(Color::rgb(25, 110, 230)), white);
        assert_eq!(contrast(Color::rgb(255, 220, 80)), black);
    }

    #[test]
    fn contrast_keeps_alpha_and_ignores_it() {
        for a in 0..=255 {
            for color in [Color::rgb(229, 25, 74), Color::rgb(255, 247, 0)] {
                let opaque = contrast(color);
                let expected = Color::rgba(opaque.r, opaque.g, opaque.b, a);
                assert_eq!(
                    contrast(Color::rgba(color.r, color.g, color.b, a)),
                    expected
                );
            }
        }
    }

    #[test]
    fn luminance_matches_the_published_formula() {
        for v in 0..=255 {
            let c = f64::from(v) / 255.0;
            let expected = if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            };
            assert!(
                (relative_luminance(Color::rgb(v, v, v)) - expected).abs() < 1e-14,
                "{v}"
            );
        }
    }
}
