//! Layouts kept in the scene (layout_tags.rs): blocking items tagged
//! `layout.part` are the proxies `layout_get` and `layout_check` read.
use operandi_mcp::Bridge;
use serde_json::{Value, json};

fn call(b: &mut Bridge, tool: &str, args: Value) -> Value {
    b.call(tool, &args)
        .unwrap_or_else(|e| panic!("{tool}: {e}"))
}

fn run(b: &mut Bridge, command: &str, args: Value) -> Value {
    call(b, "command_run", json!({"command": command, "args": args}))
}

fn cube(b: &mut Bridge, size: [f64; 3], position: [f64; 3]) -> u64 {
    run(b, "mesh.new", json!({}));
    call(
        b,
        "primitive_add",
        json!({"shape": "cube", "params": {"size": size, "position": position}}),
    );
    call(b, "scene_info", json!({}))["selection"]["item"]
        .as_u64()
        .unwrap()
}

fn tag(b: &mut Bridge, item: u64, kind: &str, value: &str) {
    run(
        b,
        "item.channel",
        json!({"item": item, "name": format!("tag:{kind}"), "value": value}),
    );
}

/// The manager's blocking: a table box with its contacts and a round
/// stool that may stand under it.
fn blocking(b: &mut Bridge) {
    let table = cube(b, [1.0, 0.75, 0.6], [0.0, 0.375, -0.7]);
    run(b, "item.name", json!({"name": "Table proxy"}));
    tag(b, table, "layout.part", "Table");
    tag(b, table, "layout.contacts", "floor; wall z=-1; top y=0.75");
    let stool = cube(b, [0.4, 0.45, 0.3], [0.0, 0.225, -0.5]);
    run(b, "item.name", json!({"name": "Stool proxy"}));
    tag(b, stool, "layout.part", "Stool");
    tag(b, stool, "layout.shape", "cylinder");
    tag(b, stool, "layout.contacts", "floor");
    tag(b, stool, "layout.allow", "Table");
}

fn close(v: &Value, want: f64) -> bool {
    (v.as_f64().unwrap() - want).abs() < 1e-6
}

#[test]
fn tagged_blocking_items_are_the_layout() {
    let mut b = Bridge::new();
    blocking(&mut b);
    let layout = &call(&mut b, "layout_get", json!({}))["layout"];
    let table = &layout["parts"]["Table"];
    assert_eq!(table["proxies"][0]["name"], "Table proxy");
    assert_eq!(table["proxies"][0]["shape"], "box");
    assert!(close(&table["proxies"][0]["min"][2], -1.0), "{table}");
    assert!(close(&table["proxies"][0]["max"][1], 0.75), "{table}");
    let kinds: Vec<&str> = table["contacts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["kind"].as_str().unwrap())
        .collect();
    assert_eq!(kinds, ["floor", "wall", "top"]);
    let stool = &layout["parts"]["Stool"]["proxies"][0];
    assert_eq!(stool["shape"], "cylinder");
    assert!(
        close(&stool["radius"], 0.2) && close(&stool["height"], 0.45),
        "{stool}"
    );
    assert!(close(&stool["centre"][1], 0.225), "{stool}");
    assert_eq!(layout["allowed_overlaps"], json!([["Stool", "Table"]]));
}

#[test]
fn layout_check_reads_the_tags_and_leaves_the_proxies_out() {
    let mut b = Bridge::new();
    blocking(&mut b);
    // The built table, 2 cm narrower than its proxy, back to the wall.
    let built = cube(&mut b, [0.98, 0.75, 0.6], [0.0, 0.375, -0.7]);
    let r = call(
        &mut b,
        "layout_check",
        json!({"part": "Table", "items": [built]}),
    );
    assert_eq!(r["pass"], true, "{r:#}");
    assert!(r["hull"]["at"].is_null(), "inside: {r:#}");
    // Without items the scene holds every part, so it needs a name.
    let err = b
        .call("layout_check", &json!({"part": "Table"}))
        .unwrap_err();
    assert!(err.contains("Give items, or name an item"), "{err}");
    // A stray mesh in the scene doesn't count once the table is named.
    cube(&mut b, [0.5, 0.5, 0.5], [3.0, 0.25, 3.0]);
    run(&mut b, "item.name", json!({"name": "Floor"}));
    call(&mut b, "select", json!({"mode": "item", "item": built}));
    run(&mut b, "item.name", json!({"name": "table"}));
    let r = call(&mut b, "layout_check", json!({"part": "Table"}));
    assert_eq!(r["pass"], true, "{r:#}");
    assert!(close(&r["bounds"]["min"][0], -0.49), "{r:#}");
}

#[test]
fn a_reference_named_by_its_file_is_the_part() {
    let dir = std::env::temp_dir().join(format!("layout-tags-ref-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("Stool.opscene");
    let mut worker = Bridge::new();
    cube(&mut worker, [0.26, 0.45, 0.26], [0.0, 0.225, -0.5]);
    call(&mut worker, "scene_save", json!({"path": file}));
    let mut b = Bridge::new();
    blocking(&mut b);
    run(&mut b, "reference.add", json!({"filename": file}));
    let r = call(&mut b, "layout_check", json!({"part": "Stool"}));
    assert_eq!(r["pass"], true, "{r:#}");
    assert_eq!(r["collisions"]["hits"][0]["part"], "Table");
    assert_eq!(r["collisions"]["hits"][0]["allowed"], true);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn a_written_layout_drives_a_headless_worker() {
    let mut manager = Bridge::new();
    blocking(&mut manager);
    let file = std::env::temp_dir().join(format!("layout-tags-{}.json", std::process::id()));
    let r = call(&mut manager, "layout_get", json!({"path": file}));
    assert_eq!(r["path"], file.to_str().unwrap());
    // A worker's own scene: just its part, floating 1 cm.
    let mut worker = Bridge::new();
    cube(&mut worker, [0.38, 0.45, 0.28], [0.0, 0.235, -0.5]);
    let r = call(
        &mut worker,
        "layout_check",
        json!({"part": "Stool", "layout_file": file}),
    );
    assert_eq!(r["pass"], false);
    assert!(
        (r["contacts"][0]["off_mm"].as_f64().unwrap() - 10.0).abs() < 0.2,
        "{r:#}"
    );
    std::fs::remove_file(&file).ok();
}

#[test]
fn bad_tags_say_which_item() {
    let mut b = Bridge::new();
    let err = |b: &mut Bridge| b.call("layout_get", &json!({})).unwrap_err();
    cube(&mut b, [1.0, 1.0, 1.0], [0.0, 0.5, 0.0]);
    assert!(err(&mut b).contains("layout.part"), "no tags");
    let item = cube(&mut b, [1.0, 1.0, 1.0], [0.0, 0.5, 0.0]);
    run(&mut b, "item.name", json!({"name": "Box"}));
    tag(&mut b, item, "layout.part", "Crate");
    tag(&mut b, item, "layout.contacts", "on y=1 x=0");
    assert!(err(&mut b).contains("Box layout.contacts: on needs x= and z="));
    tag(&mut b, item, "layout.contacts", "wall height=2");
    assert!(err(&mut b).contains("wall takes no height"));
    tag(&mut b, item, "layout.contacts", "ceiling");
    assert!(err(&mut b).contains("floor, wall"));
    tag(&mut b, item, "layout.contacts", "floor");
    tag(&mut b, item, "layout.shape", "sphere");
    assert!(err(&mut b).contains("box or cylinder"));
}
