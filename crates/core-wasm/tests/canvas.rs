use scribblecap_core_wasm::editor::Editor;
use serde_json::{Value, json};
fn ok(e: &mut Editor, v: Value) -> Value {
    let v: Value = serde_json::from_str(&e.handle(&v.to_string())).unwrap();
    assert!(v.get("error").is_none(), "{v}");
    v["ok"].clone()
}
fn request(op: &str, revision: Option<u32>) -> Value {
    json!({"op":"canvasTransform","revision":revision,"transform":{"operation":op,"outputWidth":160,"outputHeight":40,"x":0,"y":0}})
}
#[test]
fn preview_is_pure_transform_is_one_step_and_undo_redo_restore_exact_documents() {
    let mut e = Editor::default();
    ok(&mut e, json!({"op":"reset","canvas":[80,40]}));
    ok(
        &mut e,
        json!({"op":"add","shape":{"kind":"line","start":[2,3],"end":[30,20],"width":2,"color":"#000000"}}),
    );
    ok(&mut e, json!({"op":"commit"}));
    let before = ok(&mut e, json!({"op":"document"}));
    ok(&mut e, request("resize", None));
    assert_eq!(ok(&mut e, json!({"op":"document"})), before);
    let state = ok(&mut e, request("resize", Some(1)));
    assert_eq!(state["changed"], true);
    assert_eq!(state["canvas"], json!({"width":160.,"height":40.}));
    let after = ok(&mut e, json!({"op":"document"}));
    assert_ne!(after, before);
    let back = ok(&mut e, json!({"op":"undo"}));
    assert_eq!(back["backgroundRevision"], 0);
    assert_eq!(back["canvas"], json!({"width":80.,"height":40.}));
    assert_eq!(ok(&mut e, json!({"op":"document"})), before);
    assert_eq!(ok(&mut e, json!({"op":"redo"}))["backgroundRevision"], 1);
    assert_eq!(ok(&mut e, json!({"op":"document"})), after);
    ok(&mut e, json!({"op":"undo"}));
    let empty = ok(&mut e, json!({"op":"undo"}));
    assert_eq!(empty["elements"], json!([]));
}
#[test]
fn invalid_transform_preserves_history_and_canvas() {
    let mut e = Editor::default();
    ok(&mut e, json!({"op":"reset","canvas":[80,40]}));
    let before = ok(&mut e, json!({"op":"document"}));
    let mut r = request("crop", Some(1));
    r["transform"]["outputWidth"] = json!(900);
    assert!(e.handle(&r.to_string()).contains("error"));
    assert_eq!(ok(&mut e, json!({"op":"document"})), before);
    assert_eq!(ok(&mut e, json!({"op":"undo"}))["elements"], Value::Null);
}

#[test]
fn every_transform_and_crop_deletion_is_one_exactly_reversible_history_step() {
    for op in [
        "crop",
        "resize",
        "expand",
        "clockwise",
        "counterclockwise",
        "horizontal",
        "vertical",
    ] {
        let mut e = Editor::default();
        ok(&mut e, json!({"op":"reset","canvas":[80,40]}));
        ok(
            &mut e,
            json!({"op":"add","shape":{"kind":"line","start":[60,30],"end":[70,35],"width":2,"color":"#000000"}}),
        );
        ok(&mut e, json!({"op":"commit"}));
        let before = ok(&mut e, json!({"op":"document"}));
        let mut r = request(op, Some(1));
        if op == "crop" {
            r["transform"]["outputWidth"] = json!(20);
            r["transform"]["deleteHidden"] = json!(true);
        }
        ok(&mut e, r);
        let after = ok(&mut e, json!({"op":"document"}));
        assert_ne!(after, before);
        ok(&mut e, json!({"op":"undo"}));
        assert_eq!(ok(&mut e, json!({"op":"document"})), before);
        ok(&mut e, json!({"op":"redo"}));
        assert_eq!(ok(&mut e, json!({"op":"document"})), after);
        ok(&mut e, json!({"op":"undo"}));
        assert_eq!(ok(&mut e, json!({"op":"undo"}))["elements"], json!([]));
    }
}
