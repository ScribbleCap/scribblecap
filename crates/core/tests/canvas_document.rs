use scribblecap_core::{Document, canvas::CanvasOperation::*, canvas_document::transform_document};
use serde_json::{Value, json};
fn fixture() -> Document {
    Document::from_json(include_str!("fixtures/canvas-annotations.json")).unwrap()
}
fn near(a: &Value, b: &Value) {
    match (a, b) {
        (Value::Number(a), Value::Number(b)) => {
            let (a, b) = (a.as_f64().unwrap(), b.as_f64().unwrap());
            assert!(
                (a - b).abs() <= 1e-9 + 1e-12 * a.abs().max(b.abs()),
                "{a} != {b}"
            );
        }
        (Value::Array(a), Value::Array(b)) => {
            assert_eq!(a.len(), b.len());
            for (a, b) in a.iter().zip(b) {
                near(a, b);
            }
        }
        (Value::Object(a), Value::Object(b)) => {
            assert_eq!(a.len(), b.len());
            for (k, v) in a {
                near(v, &b[k]);
            }
        }
        _ => assert_eq!(a, b),
    }
}
#[test]
fn every_element_maps_and_inverse_parameters_return_within_tolerance() {
    let original = fixture();
    for (op, inverse) in [
        (RotateClockwise, RotateCounterclockwise),
        (RotateCounterclockwise, RotateClockwise),
        (FlipHorizontal, FlipHorizontal),
        (FlipVertical, FlipVertical),
        (
            Resize {
                width: 960,
                height: 180,
            },
            Resize {
                width: 640,
                height: 360,
            },
        ),
        (
            Expand {
                width: 700,
                height: 400,
                x: 13,
                y: 17,
            },
            Crop {
                x: 13,
                y: 17,
                width: 640,
                height: 360,
            },
        ),
        (
            Crop {
                x: 13,
                y: 17,
                width: 600,
                height: 320,
            },
            Expand {
                width: 640,
                height: 360,
                x: 13,
                y: 17,
            },
        ),
    ] {
        let next = transform_document(&original, op, false).unwrap();
        assert_eq!(next.document.elements.len(), original.elements.len());
        let restored = transform_document(&next.document, inverse, false).unwrap();
        near(
            &serde_json::to_value(&original).unwrap(),
            &serde_json::to_value(restored.document).unwrap(),
        );
    }
}
#[test]
fn crop_deletion_discloses_visible_attached_labels_and_is_optional() {
    let original = fixture();
    let op = Crop {
        x: 340,
        y: 0,
        width: 300,
        height: 360,
    };
    let kept = transform_document(&original, op, false).unwrap();
    assert!(kept.report.hidden.contains(&"rect".into()));
    assert!(kept.report.attached_labels.contains(&"label".into()));
    assert!(kept.report.visible_labels.contains(&"label".into()));
    assert_eq!(kept.document.elements.len(), original.elements.len());
    let deleted = transform_document(&original, op, true).unwrap();
    assert!(
        !deleted
            .document
            .elements
            .iter()
            .any(|e| e.id.0 == "rect" || e.id.0 == "label")
    );
    assert_eq!(original.elements.len(), 14);
}
#[test]
fn invalid_dimensions_and_overflow_leave_input_unchanged() {
    let original = fixture();
    let before = original.to_json().unwrap();
    assert!(
        transform_document(
            &original,
            Resize {
                width: 0,
                height: 1
            },
            false
        )
        .is_err()
    );
    assert!(
        transform_document(
            &original,
            Crop {
                x: 640,
                y: 0,
                width: 1,
                height: 1
            },
            false
        )
        .is_err()
    );
    assert_eq!(original.to_json().unwrap(), before);
}
#[test]
fn mapping_changes_positions_and_preserves_readable_proportions() {
    use scribblecap_core::{Point, Shape, geometry::text_bounds};
    let doc = fixture();
    let center = |t: &scribblecap_core::Text| {
        let r = text_bounds(t).unwrap();
        Point::new(r.x + r.width / 2., r.y + r.height / 2.)
    };
    for (op, expected) in [
        (RotateClockwise, [319.5, 30.25]),
        (RotateCounterclockwise, [40.5, 609.75]),
        (FlipHorizontal, [609.75, 40.5]),
        (FlipVertical, [30.25, 319.5]),
        (
            Resize {
                width: 960,
                height: 180,
            },
            [45.375, 20.25],
        ),
        (
            Crop {
                x: 10,
                y: 20,
                width: 600,
                height: 300,
            },
            [20.25, 20.5],
        ),
        (
            Expand {
                x: 10,
                y: 20,
                width: 700,
                height: 400,
            },
            [40.25, 60.5],
        ),
    ] {
        let next = transform_document(&doc, op, false).unwrap().document;
        let Shape::Arrow(a) = &next.elements[0].shape else {
            unreachable!()
        };
        assert_eq!([a.start.x, a.start.y], expected);
        let Shape::Text(old) = &doc.elements[7].shape else {
            unreachable!()
        };
        let Shape::Text(text) = &next.elements[7].shape else {
            unreachable!()
        };
        let scale = if matches!(op, Resize { .. }) {
            (0.75_f64).sqrt()
        } else {
            1.
        };
        near(&json!(text.font_size), &json!(old.font_size * scale));
        assert_eq!(text.text, old.text);
        assert_eq!(text.align, old.align);
        if matches!(op, FlipHorizontal) {
            near(&json!(center(text).x), &json!(640. - center(old).x));
        }
        let Shape::Stamp(stamp) = &next.elements[10].shape else {
            unreachable!()
        };
        near(&json!(stamp.diameter), &json!(48. * scale));
        assert_eq!(stamp.stamp, "signal-check");
        let expected_tail = match op {
            RotateClockwise => 120.,
            RotateCounterclockwise => -60.,
            FlipHorizontal => 150.,
            FlipVertical => -30.,
            _ => 30.,
        };
        assert_eq!(stamp.tail_angle, Some(expected_tail));
        let Shape::Step(step) = &next.elements[13].shape else {
            unreachable!()
        };
        assert_eq!(step.number, 3);
    }
}
#[test]
fn transform_render_goldens() {
    use scribblecap_core::{
        Background, Point, Resource, ResourceId,
        canvas::transform,
        render::{BackgroundImage, render},
    };
    let mut original = fixture();
    let id = ResourceId::from("background");
    original.background = Some(Background {
        resource: id.clone(),
        origin: Point::new(0., 0.),
    });
    original.resources = vec![Resource {
        id: id.clone(),
        media_type: "image/png".into(),
    }];
    // Synthetic sanitized background: a black privacy band and colored quadrants.
    let pixels: Vec<u8> = (0..360)
        .flat_map(|y| {
            (0..640).flat_map(move |x| {
                if (190..210).contains(&y) {
                    [0, 0, 0, 255]
                } else {
                    [
                        if x < 320 { 235 } else { 205 },
                        if y < 180 { 225 } else { 245 },
                        235,
                        255,
                    ]
                }
            })
        })
        .collect();
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/canvas");
    let mut sheet = tiny_skia::Pixmap::new(1400, 2800).unwrap();
    sheet.fill(tiny_skia::Color::WHITE);
    for (index, (name, op)) in [
        (
            "original",
            Resize {
                width: 640,
                height: 360,
            },
        ),
        (
            "crop",
            Crop {
                x: 100,
                y: 40,
                width: 480,
                height: 280,
            },
        ),
        (
            "resize",
            Resize {
                width: 960,
                height: 180,
            },
        ),
        (
            "expand",
            Expand {
                x: 20,
                y: 20,
                width: 680,
                height: 400,
            },
        ),
        ("clockwise", RotateClockwise),
        ("counterclockwise", RotateCounterclockwise),
        ("horizontal", FlipHorizontal),
        ("vertical", FlipVertical),
    ]
    .into_iter()
    .enumerate()
    {
        let doc = transform_document(&original, op, false).unwrap().document;
        let bg = transform(640, 360, &pixels, op).unwrap();
        let image = render(
            &doc,
            Some(BackgroundImage::new(&id, bg.width, bg.height, &bg.pixels).unwrap()),
        )
        .unwrap();
        let mut pix = tiny_skia::Pixmap::new(image.width(), image.height()).unwrap();
        for (src, dst) in image
            .pixels()
            .as_chunks::<4>()
            .0
            .iter()
            .zip(pix.data_mut().as_chunks_mut::<4>().0)
        {
            let a = u16::from(src[3]);
            for i in 0..3 {
                dst[i] = ((u16::from(src[i]) * a + 127) / 255) as u8;
            }
            dst[3] = src[3];
        }
        let file = dir.join(format!("{name}.png"));
        if std::env::var_os("SCRIBBLECAP_UPDATE_GOLDEN").is_some() {
            std::fs::create_dir_all(&dir).unwrap();
            pix.save_png(&file).unwrap();
        }
        let expected =
            tiny_skia::Pixmap::load_png(&file).expect("regenerate and review canvas goldens");
        assert_eq!(
            (expected.width(), expected.height()),
            (image.width(), image.height())
        );
        assert_eq!(expected.take_demultiplied(), image.pixels(), "{name}");
        sheet.draw_pixmap(
            (index % 2 * 700) as i32,
            (index / 2 * 700) as i32,
            pix.as_ref(),
            &tiny_skia::PixmapPaint::default(),
            tiny_skia::Transform::from_scale(
                (680. / image.width() as f32).min(1.),
                (680. / image.width() as f32).min(1.),
            ),
            None,
        );
    }
    let preview = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/preview");
    std::fs::create_dir_all(&preview).unwrap();
    sheet
        .save_png(preview.join("canvas-transforms.png"))
        .unwrap();
}
