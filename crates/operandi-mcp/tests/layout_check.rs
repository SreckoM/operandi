//! `layout_check` (layout_check.rs): a part against its layout's hull,
//! contacts and the other parts' proxies, in millimetres.
use operandi_mcp::Bridge;
use serde_json::{Value, json};

fn call(b: &mut Bridge, tool: &str, args: Value) -> Value {
    b.call(tool, &args)
        .unwrap_or_else(|e| panic!("{tool}: {e}"))
}

/// Adds a box of `size` centred at `position` as a new mesh item;
/// answers its item id.
fn cube(b: &mut Bridge, size: [f64; 3], position: [f64; 3]) -> u64 {
    call(b, "command_run", json!({"command": "mesh.new"}));
    call(
        b,
        "primitive_add",
        json!({"shape": "cube", "params": {"size": size, "position": position}}),
    );
    call(b, "scene_info", json!({}))["selection"]["item"]
        .as_u64()
        .unwrap()
}

/// A table (1 x 0.75 x 0.6, top at 0.75, back to the wall at z -1) and a
/// mug standing on it; the chair may slide under the table.
fn layout() -> Value {
    json!({
        "parts": {
            "Table": {
                "proxies": [{"name": "body", "shape": "box", "min": [-0.5, 0.0, -1.0], "max": [0.5, 0.75, -0.4]}],
                "contacts": [{"kind": "floor"}, {"kind": "wall", "z": -1.0}, {"kind": "top", "y": 0.75}]
            },
            "Mug": {
                "proxies": [{"shape": "cylinder", "centre": [0.2, 0.8, -0.7], "radius": 0.05, "height": 0.1}],
                "contacts": [{"kind": "on", "y": 0.75, "point": [0.2, -0.7], "radius": 0.02}]
            },
            "Chair": {
                "proxies": [{"shape": "box", "min": [-0.25, 0.0, -0.6], "max": [0.25, 0.9, 0.0]}],
                "contacts": [{"kind": "floor"}]
            }
        },
        "allowed_overlaps": [["Chair", "Table"]]
    })
}

fn check(b: &mut Bridge, part: &str, items: Option<Vec<u64>>) -> Value {
    let mut args = json!({"part": part, "layout": layout()});
    if let Some(items) = items {
        args["items"] = json!(items);
    }
    call(b, "layout_check", args)
}

#[test]
fn a_part_that_fits_its_layout_passes() {
    let mut b = Bridge::new();
    cube(&mut b, [1.0, 0.75, 0.6], [0.0, 0.375, -0.7]);
    let r = check(&mut b, "Table", None);
    assert_eq!(r["pass"], true, "{r:#}");
    assert_eq!(r["hull"]["worst_outside_mm"], 0.0);
    let kinds: Vec<&str> = r["contacts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["kind"].as_str().unwrap())
        .collect();
    assert_eq!(kinds, ["floor", "wall", "top"]);
    // The table is not reaching into the mug's or chair's proxies more
    // than the tolerance... except the chair, which is allowed.
    for hit in r["collisions"]["hits"].as_array().unwrap() {
        assert_eq!(hit["allowed"], true, "{hit}");
    }
}

#[test]
fn floating_and_oversized_parts_fail_with_the_distance() {
    let mut b = Bridge::new();
    // 2 cm above the floor (and so 2 cm over the top height and the hull).
    cube(&mut b, [1.0, 0.75, 0.6], [0.0, 0.395, -0.7]);
    let r = check(&mut b, "Table", None);
    assert_eq!(r["pass"], false);
    let floor = &r["contacts"][0];
    assert_eq!(floor["pass"], false, "{floor}");
    assert!(
        (floor["off_mm"].as_f64().unwrap() - 20.0).abs() < 0.2,
        "{floor}"
    );
    assert!(
        (r["hull"]["worst_outside_mm"].as_f64().unwrap() - 20.0).abs() < 0.2,
        "{r:#}"
    );
    // Within the 5 mm tolerance passes.
    let mut b = Bridge::new();
    cube(&mut b, [1.0, 0.75, 0.6], [0.0, 0.378, -0.7]);
    assert_eq!(check(&mut b, "Table", None)["pass"], true);
}

#[test]
fn reaching_into_a_neighbour_fails_unless_the_pair_is_allowed() {
    let mut b = Bridge::new();
    // A mug sunk 3 cm into the tabletop.
    let mug = cube(&mut b, [0.08, 0.1, 0.08], [0.2, 0.77, -0.7]);
    let r = check(&mut b, "Mug", Some(vec![mug]));
    assert_eq!(r["pass"], false);
    let hit = &r["collisions"]["hits"][0];
    assert_eq!(hit["part"], "Table");
    assert_eq!(hit["proxy"], "body");
    assert_eq!(hit["allowed"], false);
    assert!(
        (hit["depth_mm"].as_f64().unwrap() - 30.0).abs() < 0.2,
        "{hit}"
    );
    assert!((r["contacts"][0]["off_mm"].as_f64().unwrap() - 30.0).abs() < 0.2);
    // A chair pushed under the table only hits an allowed pair.
    let chair = cube(&mut b, [0.5, 0.9, 0.5], [0.0, 0.45, -0.3]);
    let r = check(&mut b, "Chair", Some(vec![chair]));
    assert_eq!(r["collisions"]["pass"], true, "{r:#}");
    assert_eq!(r["collisions"]["hits"][0]["part"], "Table");
    assert_eq!(r["pass"], true, "{r:#}");
}

#[test]
fn an_on_contact_checks_where_the_part_stands() {
    let mut b = Bridge::new();
    // Right height, 10 cm beside its spot.
    let mug = cube(&mut b, [0.08, 0.1, 0.08], [0.3, 0.8, -0.7]);
    let on = &check(&mut b, "Mug", Some(vec![mug]))["contacts"][0];
    assert_eq!(on["pass"], false, "{on}");
    assert!((on["off_mm"].as_f64().unwrap() - 100.0).abs() < 0.2, "{on}");
    // Within the radius passes.
    let mut b = Bridge::new();
    let mug = cube(&mut b, [0.08, 0.1, 0.08], [0.21, 0.8, -0.7]);
    assert_eq!(
        check(&mut b, "Mug", Some(vec![mug]))["contacts"][0]["pass"],
        true
    );
}

#[test]
fn items_pick_the_part_out_of_the_scene_and_a_file_holds_the_layout() {
    let mut b = Bridge::new();
    let table = cube(&mut b, [1.0, 0.75, 0.6], [0.0, 0.375, -0.7]);
    cube(&mut b, [0.5, 0.5, 0.5], [3.0, 0.25, 3.0]);
    let file = std::env::temp_dir().join(format!("layout-check-{}.json", std::process::id()));
    std::fs::write(&file, layout().to_string()).unwrap();
    let args = |items: Value| json!({"part": "Table", "layout_file": file.to_str().unwrap(), "items": items});
    assert_eq!(
        call(&mut b, "layout_check", args(json!([table])))["pass"],
        true
    );
    // The far cube, counted in, breaks the hull and the wall contact.
    let all = call(
        &mut b,
        "layout_check",
        json!({"part": "Table", "layout_file": file.to_str().unwrap()}),
    );
    assert_eq!(all["pass"], false);
    assert!(all["hull"]["worst_outside_mm"].as_f64().unwrap() > 3000.0);
    std::fs::remove_file(&file).ok();
}

#[test]
fn hidden_items_are_left_out() {
    let mut b = Bridge::new();
    cube(&mut b, [1.0, 0.75, 0.6], [0.0, 0.375, -0.7]);
    let stray = cube(&mut b, [0.5, 0.5, 0.5], [3.0, 0.25, 3.0]);
    call(
        &mut b,
        "command_run",
        json!({"command": "item.visibility", "args": {"item": stray, "visible": false}}),
    );
    assert_eq!(check(&mut b, "Table", None)["pass"], true);
}

#[test]
fn bad_requests_say_what_is_wrong() {
    let mut b = Bridge::new();
    cube(&mut b, [1.0, 1.0, 1.0], [0.0, 0.5, 0.0]);
    let err = |b: &mut Bridge, args: Value| b.call("layout_check", &args).unwrap_err();
    assert!(err(&mut b, json!({"part": "Sofa", "layout": layout()})).contains("Table"));
    // Neither layout nor layout_file: the scene has no tagged blocking.
    assert!(err(&mut b, json!({"part": "Table"})).contains("layout.part"));
    let mut broken = layout();
    broken["parts"]["Table"]["proxies"][0]["shape"] = json!("sphere");
    assert!(err(&mut b, json!({"part": "Table", "layout": broken})).contains("box"));
    let mut broken = layout();
    broken["parts"]["Table"]["contacts"][0] = json!({"kind": "ceiling"});
    assert!(err(&mut b, json!({"part": "Table", "layout": broken})).contains("floor, wall"));
    assert!(
        err(
            &mut b,
            json!({"part": "Table", "layout": layout(), "colour": 1})
        )
        .contains("colour")
    );
    // Nothing shown to check.
    let mut empty = Bridge::new();
    assert!(
        err(&mut empty, json!({"part": "Table", "layout": layout()})).contains("Nothing to check")
    );
}

#[test]
fn a_reference_item_checks_its_file_where_it_is_placed() {
    let dir = std::env::temp_dir().join(format!("layout-check-ref-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let part = dir.join("table.opscene");
    let mut worker = Bridge::new();
    cube(&mut worker, [1.0, 0.75, 0.6], [0.0, 0.375, -0.7]);
    call(&mut worker, "scene_save", json!({"path": part}));

    let mut b = Bridge::new();
    call(
        &mut b,
        "command_run",
        json!({"command": "reference.add", "args": {"filename": part}}),
    );
    let reference = call(&mut b, "scene_info", json!({}))["references"][0]["id"]
        .as_u64()
        .unwrap();
    // A stray cube the reference item filter leaves out.
    cube(&mut b, [0.5, 0.5, 0.5], [3.0, 0.25, 3.0]);
    assert_eq!(check(&mut b, "Table", Some(vec![reference]))["pass"], true);
    // Placing the reference 2 cm up lifts the part off the floor.
    call(
        &mut b,
        "command_run",
        json!({"command": "item.transform", "args": {"item": reference, "translation": [0.0, 0.02, 0.0]}}),
    );
    let r = check(&mut b, "Table", Some(vec![reference]));
    assert!(
        (r["contacts"][0]["off_mm"].as_f64().unwrap() - 20.0).abs() < 0.2,
        "{r:#}"
    );
    std::fs::remove_dir_all(&dir).ok();
}
