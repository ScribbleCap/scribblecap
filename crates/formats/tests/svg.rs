//! M6-2: an SVG opened at a chosen DPI is an ordinary raster background that
//! can be annotated and exported as a flat PNG. Regenerate the golden after an
//! intended change with `SCRIBBLECAP_UPDATE_GOLDEN=1 cargo test -p scribblecap-formats`.

use scribblecap_core::render::{BackgroundImage, render};
use scribblecap_core::*;
use scribblecap_formats::{RasterFormat, RasterImage, decode, decode_svg, encode};

/// Shapes only (no text), so the result does not depend on installed fonts.
const DIAGRAM: &str = r##"<?xml version="1.0" encoding="UTF-8"?>
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 80 60" width="80" height="60">
  <rect x="0" y="0" width="80" height="60" fill="#f4f1ea"/>
  <rect x="6" y="8" width="30" height="20" rx="4" fill="#2f6fbf"/>
  <circle cx="58" cy="40" r="14" fill="none" stroke="#c0392b" stroke-width="3"/>
  <path d="M10 50 L40 34 L70 12" fill="none" stroke="#1e8449" stroke-width="2"/>
</svg>"##;

#[test]
fn svg_background_annotates_and_exports_png() {
    // 144 DPI = 1.5x: 80 x 60 user units become 120 x 90 pixels.
    let background = decode_svg(DIAGRAM.as_bytes(), 144.0).unwrap();
    assert_eq!((background.width(), background.height()), (120, 90));

    let mut document = Document::new(Size::new(120.0, 90.0));
    let id = ResourceId::from("svg-background");
    document.resources.push(Resource {
        id: id.clone(),
        media_type: "image/png".into(),
    });
    document.background = Some(Background {
        resource: id.clone(),
        origin: Point::new(0.0, 0.0),
    });
    document.elements = vec![
        Element {
            id: ElementId::from("arrow"),
            shape: Shape::Arrow(Arrow {
                start: Point::new(10.0, 80.0),
                end: Point::new(80.0, 30.0),
                color: Color::rgb(225, 45, 65),
                width: 10.0,
                head_at_start: false,
            }),
        },
        Element {
            id: ElementId::from("box"),
            shape: Shape::Rectangle(Rectangle {
                rect: Rect::new(60.0, 6.0, 50.0, 30.0),
                fill: None,
                stroke: Color::rgb(25, 110, 230),
                width: 3.0,
                corner_radius: 0.0,
            }),
        },
    ];
    let pixels = background.pixels();
    let flat = render(
        &document,
        Some(BackgroundImage::new(&id, background.width(), background.height(), pixels).unwrap()),
    )
    .unwrap();
    let flat = RasterImage::new(flat.width(), flat.height(), flat.pixels().to_vec()).unwrap();
    let png = encode(&flat, RasterFormat::Png).unwrap();

    // The export is an ordinary PNG and round-trips exactly.
    let reopened = decode(&png).unwrap();
    assert_eq!(reopened.format, RasterFormat::Png);
    assert_eq!(reopened.image, flat);

    let file =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/svg-annotated.png");
    if std::env::var_os("SCRIBBLECAP_UPDATE_GOLDEN").is_some() {
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, &png).unwrap();
    }
    let golden = decode(&std::fs::read(&file).expect("golden missing; regenerate and review it"))
        .unwrap()
        .image;
    assert_eq!(
        golden,
        flat,
        "annotated SVG export differs from {}",
        file.display()
    );
}
