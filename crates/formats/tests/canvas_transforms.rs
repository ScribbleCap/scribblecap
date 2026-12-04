use scribblecap_core::{
    Document, canvas::CanvasOperation::*, canvas_document::transform_document, render::render,
};
use scribblecap_formats::{EditableDocument, RasterFormat, RasterImage, encode_editable, open};
#[test]
fn all_annotation_types_survive_transform_save_and_reopen_as_editable_png() {
    let doc = Document::from_json(include_str!(
        "../../core/tests/fixtures/canvas-annotations.json"
    ))
    .unwrap();
    for op in [
        Crop {
            x: 13,
            y: 17,
            width: 600,
            height: 320,
        },
        Resize {
            width: 960,
            height: 180,
        },
        Expand {
            x: 13,
            y: 17,
            width: 700,
            height: 400,
        },
        RotateClockwise,
        RotateCounterclockwise,
        FlipHorizontal,
        FlipVertical,
    ] {
        let next = transform_document(&doc, op, false).unwrap().document;
        let pixels = render(&next, None).unwrap();
        let image =
            RasterImage::new(pixels.width(), pixels.height(), pixels.into_pixels()).unwrap();
        let editable = EditableDocument::new(next.clone(), vec![]).unwrap();
        let encoded = encode_editable(&image, RasterFormat::Png, &editable).unwrap();
        let reopened = open(&encoded).unwrap();
        assert_eq!(reopened.editable.unwrap().document, next);
        assert_eq!(scribblecap_formats::decode(&encoded).unwrap().image, image);
    }
}
