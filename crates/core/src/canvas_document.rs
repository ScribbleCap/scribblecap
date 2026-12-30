//! Parameter-based canvas transforms (docs/canvas-transforms.md). No raster codecs or UI.
use crate::{
    Document, ElementId, Point, Rect, Shape, Size,
    canvas::{CanvasError, CanvasOperation, dimensions},
    geometry::{PaintStyle, shape_paths, text_bounds},
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Tool {
    Crop,
    Resize,
    Expand,
    Clockwise,
    Counterclockwise,
    Horizontal,
    Vertical,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CanvasRequest {
    pub operation: Tool,
    pub output_width: u32,
    pub output_height: u32,
    pub x: u32,
    pub y: u32,
    #[serde(default)]
    pub delete_hidden: bool,
}
impl CanvasRequest {
    pub fn operation(self) -> CanvasOperation {
        match self.operation {
            Tool::Crop => CanvasOperation::Crop {
                x: self.x,
                y: self.y,
                width: self.output_width,
                height: self.output_height,
            },
            Tool::Resize => CanvasOperation::Resize {
                width: self.output_width,
                height: self.output_height,
            },
            Tool::Expand => CanvasOperation::Expand {
                x: self.x,
                y: self.y,
                width: self.output_width,
                height: self.output_height,
            },
            Tool::Clockwise => CanvasOperation::RotateClockwise,
            Tool::Counterclockwise => CanvasOperation::RotateCounterclockwise,
            Tool::Horizontal => CanvasOperation::FlipHorizontal,
            Tool::Vertical => CanvasOperation::FlipVertical,
        }
    }
}
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClipReport {
    pub hidden: Vec<ElementId>,
    pub partial: Vec<ElementId>,
    pub attached_labels: Vec<ElementId>,
    pub visible_labels: Vec<ElementId>,
}
pub struct TransformedDocument {
    pub document: Document,
    pub report: ClipReport,
}
fn map(p: Point, w: f64, h: f64, op: CanvasOperation) -> Point {
    use CanvasOperation::*;
    match op {
        Crop { x, y, .. } => Point::new(p.x - f64::from(x), p.y - f64::from(y)),
        Expand { x, y, .. } => Point::new(p.x + f64::from(x), p.y + f64::from(y)),
        Resize { width, height } => {
            Point::new(p.x * f64::from(width) / w, p.y * f64::from(height) / h)
        }
        RotateClockwise => Point::new(h - p.y, p.x),
        RotateCounterclockwise => Point::new(p.y, w - p.x),
        FlipHorizontal => Point::new(w - p.x, p.y),
        FlipVertical => Point::new(p.x, h - p.y),
    }
}
fn map_rect(r: Rect, w: f64, h: f64, op: CanvasOperation) -> Rect {
    let a = map(Point::new(r.x, r.y), w, h, op);
    let b = map(Point::new(r.x + r.width, r.y + r.height), w, h, op);
    Rect::new(
        a.x.min(b.x),
        a.y.min(b.y),
        (b.x - a.x).abs(),
        (b.y - a.y).abs(),
    )
}
fn center(r: Rect) -> Point {
    Point::new(r.x + r.width / 2., r.y + r.height / 2.)
}
/// Update existing element parameters without adding transform state. Input is untouched.
pub fn transform_document(
    document: &Document,
    op: CanvasOperation,
    delete_hidden: bool,
) -> Result<TransformedDocument, CanvasError> {
    document.validate().map_err(|_| CanvasError)?;
    let (w, h) = (document.canvas.width, document.canvas.height);
    if w.fract() != 0. || h.fract() != 0. || w > f64::from(u32::MAX) || h > f64::from(u32::MAX) {
        return Err(CanvasError);
    }
    let (ow, oh) = dimensions(w as u32, h as u32, op)?;
    let scale = match op {
        CanvasOperation::Resize { width, height } => {
            (f64::from(width) / w).sqrt() * (f64::from(height) / h).sqrt()
        }
        _ => 1.,
    };
    let mut next = document.clone();
    next.canvas = Size::new(f64::from(ow), f64::from(oh));
    let identity = matches!(op,CanvasOperation::Resize{width,height}|CanvasOperation::Crop{x:0,y:0,width,height}|CanvasOperation::Expand{x:0,y:0,width,height} if f64::from(width)==w && f64::from(height)==h);
    for e in &mut next.elements {
        if identity {
            continue;
        }
        match &mut e.shape {
            Shape::Arrow(a) => {
                a.start = map(a.start, w, h, op);
                a.end = map(a.end, w, h, op);
                a.width *= scale;
            }
            Shape::Line(a) => {
                a.start = map(a.start, w, h, op);
                a.end = map(a.end, w, h, op);
                a.width *= scale;
            }
            Shape::Rectangle(a) => {
                a.rect = map_rect(a.rect, w, h, op);
                a.width *= scale;
                a.corner_radius *= scale;
            }
            Shape::Ellipse(a) => {
                a.rect = map_rect(a.rect, w, h, op);
                a.width *= scale;
            }
            Shape::Freehand(a) => {
                for p in &mut a.points {
                    *p = map(*p, w, h, op);
                }
                a.width *= scale;
            }
            Shape::Text(a) => {
                let target = map(center(text_bounds(a).map_err(|_| CanvasError)?), w, h, op);
                a.font_size *= scale;
                if let Some(width) = &mut a.wrap_width {
                    *width *= scale;
                }
                let current = center(text_bounds(a).map_err(|_| CanvasError)?);
                a.origin.x += target.x - current.x;
                a.origin.y += target.y - current.y;
            }
            Shape::Stamp(a) => {
                a.center = map(a.center, w, h, op);
                a.diameter *= scale;
                if let Some(angle) = &mut a.tail_angle {
                    use CanvasOperation::*;
                    *angle = match op {
                        RotateClockwise => *angle + 90.,
                        RotateCounterclockwise => *angle - 90.,
                        FlipHorizontal => 180. - *angle,
                        FlipVertical => -*angle,
                        _ => *angle,
                    };
                }
            }
            Shape::Step(a) => {
                a.center = map(a.center, w, h, op);
                a.diameter *= scale;
            }
        }
    }
    next.validate().map_err(|_| CanvasError)?;
    let report = clip_report(&next)?;
    if delete_hidden && matches!(op, CanvasOperation::Crop { .. }) {
        next.elements
            .retain(|e| !report.hidden.contains(&e.id) && !report.attached_labels.contains(&e.id));
        if next.elements.len() != document.elements.len() {
            let mut n = 0;
            for e in &mut next.elements {
                if let Shape::Step(s) = &mut e.shape {
                    n += 1;
                    s.number = n;
                }
            }
        }
    }
    Ok(TransformedDocument {
        document: next,
        report,
    })
}
/// Complete painted bounds, including outlined strokes, used for crop disclosure.
fn bounds(shape: &Shape) -> Result<Option<Rect>, CanvasError> {
    let mut result: Option<Rect> = None;
    for painted in shape_paths(shape).map_err(|_| CanvasError)? {
        let Some(mut path) = crate::render::skia_path(&painted.path).map_err(|_| CanvasError)?
        else {
            continue;
        };
        if let PaintStyle::Stroke { width, round, .. } = painted.style {
            path = path
                .stroke(
                    &tiny_skia::Stroke {
                        width: width as f32,
                        line_cap: if round {
                            tiny_skia::LineCap::Round
                        } else {
                            tiny_skia::LineCap::Butt
                        },
                        line_join: if round {
                            tiny_skia::LineJoin::Round
                        } else {
                            tiny_skia::LineJoin::Miter
                        },
                        miter_limit: 4.,
                        ..Default::default()
                    },
                    1.,
                )
                .ok_or(CanvasError)?;
        }
        let Some(b) = path.compute_tight_bounds() else {
            continue;
        };
        let r = Rect::new(
            f64::from(b.left()),
            f64::from(b.top()),
            f64::from(b.width()),
            f64::from(b.height()),
        );
        result = Some(match result {
            None => r,
            Some(a) => {
                let x = a.x.min(r.x);
                let y = a.y.min(r.y);
                Rect::new(
                    x,
                    y,
                    (a.x + a.width).max(r.x + r.width) - x,
                    (a.y + a.height).max(r.y + r.height) - y,
                )
            }
        });
    }
    Ok(result)
}
pub fn clip_report(document: &Document) -> Result<ClipReport, CanvasError> {
    let mut report = ClipReport::default();
    for e in &document.elements {
        if let Some(b) = bounds(&e.shape)? {
            if b.x + b.width <= 0.
                || b.y + b.height <= 0.
                || b.x >= document.canvas.width
                || b.y >= document.canvas.height
            {
                report.hidden.push(e.id.clone());
            } else if b.x < 0.
                || b.y < 0.
                || b.x + b.width > document.canvas.width
                || b.y + b.height > document.canvas.height
            {
                report.partial.push(e.id.clone());
            }
        }
    }
    for e in &document.elements {
        if let Shape::Text(t) = &e.shape
            && t.attached_to
                .as_ref()
                .is_some_and(|id| report.hidden.contains(id))
            && !report.hidden.contains(&e.id)
        {
            report.attached_labels.push(e.id.clone());
            report.visible_labels.push(e.id.clone());
        }
    }
    Ok(report)
}
