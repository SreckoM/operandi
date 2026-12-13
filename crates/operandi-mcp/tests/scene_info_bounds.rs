//! `scene_info`'s world bounds and visibility fields per item
//! (item_bounds.rs), and a headless reference reload moving `revision`.
use operandi_mcp::Bridge;
use serde_json::{Value, json};

fn call(b: &mut Bridge, tool: &str, args: Value) -> Value {
    b.call(tool, &args)
        .unwrap_or_else(|e| panic!("{tool}: {e}"))
}

fn item(info: &Value, id: u64) -> &Value {
    info["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["id"] == id)
        .unwrap()
}

fn close(v: &Value, want: [f64; 3]) -> bool {
    (0..3).all(|k| (v[k].as_f64().unwrap() - want[k]).abs() < 1e-9)
}

#[test]
fn every_item_reports_its_world_bounds() {
    let mut b = Bridge::new();
    call(
        &mut b,
        "primitive_add",
        json!({"shape": "cube", "params": {"size": [2.0, 1.0, 0.5], "position": [1.0, 0.5, -1.0]}}),
    );
    let info = call(&mut b, "scene_info", json!({}));
    let id = info["selection"]["item"].as_u64().unwrap();
    let bounds = &item(&info, id)["bounds"];
    assert!(close(&bounds["min"], [0.0, 0.0, -1.25]), "{bounds}");
    assert!(close(&bounds["max"], [2.0, 1.0, -0.75]), "{bounds}");
    assert!(close(&bounds["size"], [2.0, 1.0, 0.5]), "{bounds}");
    // Moving the item moves its bounds.
    call(
        &mut b,
        "command_run",
        json!({"command": "item.transform", "args": {"item": id, "translation": [0.0, 2.0, 0.0]}}),
    );
    let info = call(&mut b, "scene_info", json!({}));
    assert!(close(&item(&info, id)["bounds"]["min"], [0.0, 2.0, -1.25]));
    // An item without geometry has none.
    call(
        &mut b,
        "command_run",
        json!({"command": "item.create", "args": {"type": "light.directional"}}),
    );
    let info = call(&mut b, "scene_info", json!({}));
    let light = info["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["kind"] == "light")
        .unwrap();
    assert!(light["bounds"].is_null(), "{light}");
}

#[test]
fn the_eye_and_the_display_row_are_told_apart() {
    let mut b = Bridge::new();
    call(&mut b, "primitive_add", json!({"shape": "cube"}));
    let id = call(&mut b, "scene_info", json!({}))["selection"]["item"]
        .as_u64()
        .unwrap();
    // The Display tab's Visible row hides it in the 3D view only.
    call(
        &mut b,
        "command_run",
        json!({"command": "item.channel", "args": {"item": id, "name": "visible", "value": "No"}}),
    );
    let info = call(&mut b, "scene_info", json!({}));
    let i = item(&info, id);
    assert_eq!(
        (
            i["visible"].clone(),
            i["shown"].clone(),
            i["display_visible"].clone()
        ),
        (json!(true), json!(true), json!("No"))
    );
    // The eye hides it everywhere.
    call(
        &mut b,
        "command_run",
        json!({"command": "item.visibility", "args": {"item": id, "visible": false}}),
    );
    let info = call(&mut b, "scene_info", json!({}));
    let i = item(&info, id);
    assert_eq!(
        (i["visible"].clone(), i["shown"].clone()),
        (json!(false), json!(false))
    );
}

#[test]
fn a_reference_reports_its_files_bounds_and_a_reload_moves_revision() {
    let dir = std::env::temp_dir().join(format!("operandi-mcp-bounds-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let part = dir.join("part.opscene");
    let save_part = |position: [f64; 3]| {
        let mut w = Bridge::new();
        call(
            &mut w,
            "primitive_add",
            json!({"shape": "cube", "params": {"size": [1.0, 1.0, 1.0], "position": position}}),
        );
        call(&mut w, "scene_save", json!({"path": part}));
    };
    save_part([0.0, 0.5, 0.0]);
    let mut b = Bridge::new();
    call(
        &mut b,
        "command_run",
        json!({"command": "reference.add", "args": {"filename": part}}),
    );
    let info = call(&mut b, "scene_info", json!({}));
    let reference = info["references"][0]["id"].as_u64().unwrap();
    let bounds = &item(&info, reference)["bounds"];
    assert!(close(&bounds["min"], [-0.5, 0.0, -0.5]), "{bounds}");
    // A worker moves its part; the reload shows it and moves revision.
    // (File times can be equal within a second; reload reads it anyway.)
    save_part([3.0, 0.5, 0.0]);
    let before = info["revision"].as_u64().unwrap();
    call(
        &mut b,
        "command_run",
        json!({"command": "reference.reload", "args": {"filename": part}}),
    );
    let info = call(&mut b, "scene_info", json!({}));
    assert!(
        info["revision"].as_u64().unwrap() > before,
        "{}",
        info["revision"]
    );
    assert!(close(
        &item(&info, reference)["bounds"]["min"],
        [2.5, 0.0, -0.5]
    ));
    let _ = std::fs::remove_dir_all(&dir);
}
