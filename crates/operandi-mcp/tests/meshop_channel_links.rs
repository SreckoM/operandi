//! Linkable Mesh Op channels (feature request from scene building): a
//! Mesh Stack op's values are channels `op<id>.<name>` of its mesh item,
//! so one control (here a locator's position) can drive every op.
#![cfg(feature = "python")]
use operandi_mcp::{Bridge, protocol};
use serde_json::{Value, json};

fn call(b: &mut Bridge, name: &str, arguments: Value) -> Result<Value, String> {
    let r = protocol::handle(
        b,
        &json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
                "params": {"name": name, "arguments": arguments}}),
    )
    .expect("a request gets a response");
    let result = &r["result"];
    if result["isError"] == json!(true) {
        Err(result["content"][0]["text"].as_str().unwrap().to_string())
    } else {
        Ok(result["structuredContent"].clone())
    }
}

fn python(b: &mut Bridge, code: &str) -> String {
    call(b, "python_run", json!({"code": code})).unwrap()["output"]
        .as_str()
        .unwrap_or_default()
        .to_owned()
}

/// A Python Mesh Op making `count` points in a row; returns (item, op id).
fn generator(b: &mut Bridge) -> (u64, u64) {
    call(b, "command_run", json!({"command": "mesh.new"})).unwrap();
    let item = b.editor.scene.selection.item.unwrap();
    let code = "# channels:
#   count: integer = 2
#   gap: distance = 1.0
def run(mesh, channels):
    out = Mesh()
    for i in range(channels['count']):
        out.add_point(i * channels['gap'], 0.0, 0.0)
    return out
";
    let out = call(b, "pymeshop_set_code", json!({"item": item, "code": code})).unwrap();
    assert_eq!(out["ok"], true, "{out}");
    let op = b
        .editor
        .scene
        .item(item)
        .unwrap()
        .mesh_stack
        .as_ref()
        .unwrap()
        .ops[0]
        .id;
    (item, op)
}

fn points(b: &Bridge, item: u64) -> usize {
    b.editor.stack_result(item).unwrap().mesh.vertices.len()
}

#[test]
fn a_locator_drives_the_count_of_two_generators() {
    let mut b = Bridge::new();
    let (a, op_a) = generator(&mut b);
    let (c, op_c) = generator(&mut b);
    assert_eq!(points(&b, a), 2);
    let control: u64 = python(
        &mut b,
        "import operandi\nprint(operandi.create_item('locator', name='LOD', position=(5, 0, 0)))",
    )
    .trim()
    .parse()
    .unwrap();
    for (item, op) in [(a, op_a), (c, op_c)] {
        call(
            &mut b,
            "command_run",
            json!({"command": "operandi.rig.linkAdd", "args": {
                "driven": format!("{item}:op{op}.count"),
                "driver": format!("{control}:pos.X")
            }}),
        )
        .unwrap();
    }
    assert_eq!(points(&b, a), 5);
    assert_eq!(points(&b, c), 5);
    // Move the control: both follow; the stored values stay as they were.
    python(
        &mut b,
        &format!(
            "import operandi\noperandi.put_items([{{'item': {control}, 'position': [3.4, 0, 0]}}])"
        ),
    );
    assert_eq!(points(&b, a), 3, "whole-number channel rounds");
    assert_eq!(points(&b, c), 3);
    let stored = b
        .editor
        .scene
        .item(a)
        .unwrap()
        .mesh_stack
        .as_ref()
        .unwrap()
        .ops[0]
        .kind
        .values();
    assert_eq!(stored["channels"][0]["value"], 2);
}

#[test]
fn op_channels_list_read_and_refuse_text() {
    let mut b = Bridge::new();
    let (item, op) = generator(&mut b);
    let names = operandi_core::animation::keyable_channels(&b.editor.scene, item);
    let count = format!("op{op}.count");
    assert!(names.contains(&count), "{names:?}");
    assert!(names.contains(&format!("op{op}.gap")), "{names:?}");
    // Text (the script) isn't a channel.
    assert!(!names.contains(&format!("op{op}.code")), "{names:?}");
    let key = operandi_core::animation::ChannelKey::new(item, &count);
    assert_eq!(
        operandi_core::animation::read(&b.editor.scene, &key),
        Some(2.0)
    );
    let e = call(
        &mut b,
        "command_run",
        json!({"command": "operandi.rig.linkAdd", "args": {
            "driven": format!("{item}:op{op}.code"),
            "driver": format!("{item}:pos.X")
        }}),
    )
    .unwrap_err();
    assert!(e.contains("can't be linked"), "{e}");
}
