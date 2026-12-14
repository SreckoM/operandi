//! Composed ports and component wires (NG-27..29c; #1384).
use super::*;
use crate::nodes::graph_model::{Binding, Node, NodeKey, NodeRole, Port, Wire};

fn key(text: &str) -> NodeKey {
    NodeKey::parse(text).unwrap()
}

fn port(name: &str, direction: Direction, ty: PortType) -> Port {
    Port {
        name: name.into(),
        label: name.into(),
        direction,
        ty,
        binding: Binding::Channel(name.into()),
        fixed: false,
    }
}

fn node(k: &str, label: &str, ports: Vec<Port>) -> Node {
    Node {
        key: key(k),
        kind: "test".into(),
        role: NodeRole::Reference,
        label: label.into(),
        detail: None,
        ports,
        broken: false,
    }
}

/// A source with a number, a vector, a matrix and a UV output, and a
/// target with a vector, a colour, a matrix and a UV input.
fn graph(wires: Vec<Wire>) -> Graph {
    use Direction::*;
    Graph {
        domain: "rig".into(),
        level: "scene".into(),
        nodes: vec![
            node(
                "item:1",
                "Source",
                vec![
                    port("value", Output, PortType::Number),
                    port("pos", Output, PortType::Vector3),
                    port("world", Output, PortType::Matrix),
                    port("uv", Output, PortType::Vector2),
                ],
            ),
            node(
                "item:2",
                "Target",
                vec![
                    port("pos", Input, PortType::Vector3),
                    port("tint", Input, PortType::Color4),
                    port("world", Input, PortType::Matrix),
                    port("uv", Input, PortType::Vector2),
                ],
            ),
        ],
        wires,
    }
}

fn end(text: &str) -> PortRef {
    PortRef::parse(text).unwrap()
}

fn wire(from: &str, to: &str) -> Wire {
    Wire {
        from: end(from),
        to: end(to),
    }
}

// --- Addresses (NG-27, NG-29) ---

#[test]
fn port_ends_read_and_write_whole_or_by_component() {
    for text in [
        "item:1.pos",
        "item:1.pos.x",
        "item:5#2.world.translation.y",
        "step:17/4.mesh",
    ] {
        assert_eq!(end(text).to_string(), text);
    }
    let e = end("item:5#2.world.translation.y");
    assert_eq!(e.node, key("item:5#2"));
    assert_eq!(e.port, "world");
    assert_eq!(e.component.as_deref(), Some("translation.y"));
    for bad in ["item:1", "item:1.", "item:1.pos.", "item:1.pos..x", "pos.x"] {
        assert!(PortRef::parse(bad).is_err(), "{bad}");
    }
}

#[test]
fn components_resolve_one_level_or_all_the_way_down() {
    assert_eq!(
        PortType::Matrix.component("translation"),
        Some(PortType::Vector3)
    );
    assert_eq!(
        PortType::Matrix.component("rotation.Z"),
        Some(PortType::Number)
    );
    assert_eq!(PortType::Color4.component("a"), Some(PortType::Number));
    assert_eq!(PortType::Vector3.component("w"), None);
    assert_eq!(PortType::Number.component("x"), None);
    assert_eq!(PortType::Matrix.component("translation.y.x"), None);
}

#[test]
fn a_uv_takes_u_and_v_for_its_x_and_y() {
    assert_eq!(
        PortType::Vector2.canonical_component("u").as_deref(),
        Some("x")
    );
    assert_eq!(
        PortType::Vector2.canonical_component("V").as_deref(),
        Some("y")
    );
    assert_eq!(PortType::Vector3.canonical_component("u"), None);
}

// --- Component wires (NG-29, NG-29a) ---

#[test]
fn a_component_wire_connects_component_types() {
    let g = graph(vec![]);
    let c = g
        .check_connect(&end("item:1.value"), &end("item:2.pos.X"))
        .unwrap();
    assert_eq!(c.wire.to, end("item:2.pos.x"), "stored in canonical form");
    assert!(c.replaces.is_empty());
    assert!(
        g.check_connect(&end("item:1.pos.y"), &end("item:2.tint.a"))
            .is_ok()
    );
    assert!(
        g.check_connect(&end("item:1.world.translation"), &end("item:2.pos"))
            .is_ok()
    );
    assert!(
        g.check_connect(&end("item:1.uv.u"), &end("item:2.uv.v"))
            .is_ok()
    );
    let err = g
        .check_connect(&end("item:1.pos"), &end("item:2.pos.x"))
        .unwrap_err();
    assert_eq!(
        err.0,
        "Those types don't fit: pos gives vector3, pos.x takes number"
    );
}

#[test]
fn unknown_parts_are_refused_with_the_port_s_parts() {
    let g = graph(vec![]);
    let err = g
        .check_connect(&end("item:1.value"), &end("item:2.pos.w"))
        .unwrap_err();
    assert_eq!(err.0, "pos has no part named w (its parts are x, y, z)");
    let err = g
        .check_connect(&end("item:1.value.x"), &end("item:2.pos.x"))
        .unwrap_err();
    assert_eq!(err.0, "value is a number and has no parts to wire");
}

#[test]
fn a_whole_wire_replaces_the_input_s_component_wires() {
    let g = graph(vec![
        wire("item:1.value", "item:2.pos.x"),
        wire("item:1.value", "item:2.pos.z"),
    ]);
    let c = g
        .check_connect(&end("item:1.pos"), &end("item:2.pos"))
        .unwrap();
    assert_eq!(c.replaces.len(), 2);
}

#[test]
fn a_component_wire_replaces_a_whole_wire_but_not_other_components() {
    let g = graph(vec![wire("item:1.pos", "item:2.pos")]);
    let c = g
        .check_connect(&end("item:1.value"), &end("item:2.pos.y"))
        .unwrap();
    assert_eq!(c.replaces, vec![wire("item:1.pos", "item:2.pos")]);

    let g = graph(vec![wire("item:1.value", "item:2.pos.x")]);
    let c = g
        .check_connect(&end("item:1.value"), &end("item:2.pos.y"))
        .unwrap();
    assert!(c.replaces.is_empty(), "pos.x keeps its wire");
}

#[test]
fn a_nested_component_replaces_its_parent_and_children() {
    let g = graph(vec![
        wire("item:1.value", "item:2.world.translation.x"),
        wire("item:1.value", "item:2.world.rotation.x"),
    ]);
    let c = g
        .check_connect(&end("item:1.pos"), &end("item:2.world.translation"))
        .unwrap();
    assert_eq!(
        c.replaces,
        vec![wire("item:1.value", "item:2.world.translation.x")]
    );
}

#[test]
fn unmapping_a_port_takes_its_component_wires_too() {
    let g = graph(vec![
        wire("item:1.value", "item:2.pos.x"),
        wire("item:1.pos.y", "item:2.tint.r"),
    ]);
    assert_eq!(g.wires_on(&end("item:2.pos")).len(), 1);
    assert_eq!(g.wires_on(&end("item:1.pos")).len(), 1);
    assert!(g.wires_on(&end("item:2.pos.z")).is_empty());
}

// --- Drive and display (NG-28, NG-29a..c) ---

#[test]
fn an_input_is_free_whole_or_driven_part_by_part() {
    let g = graph(vec![
        wire("item:1.pos", "item:2.pos"),
        wire("item:1.value", "item:2.tint.g"),
        wire("item:1.value", "item:2.tint.r"),
    ]);
    assert_eq!(g.input_drive(&end("item:2.pos")), Drive::Whole);
    assert_eq!(
        g.input_drive(&end("item:2.tint")),
        Drive::Parts(vec!["g".into(), "r".into()])
    );
    assert_eq!(g.input_drive(&end("item:2.world")), Drive::Free);
}

#[test]
fn ports_start_decomposed_only_when_a_component_is_wired() {
    let g = graph(vec![
        wire("item:1.pos.x", "item:2.tint.r"),
        wire("item:1.world", "item:2.world"),
    ]);
    use Direction::*;
    assert_eq!(
        g.default_display(&end("item:2.tint"), Input),
        PortDisplay::Decomposed
    );
    assert_eq!(
        g.default_display(&end("item:1.pos"), Output),
        PortDisplay::Decomposed
    );
    assert_eq!(
        g.default_display(&end("item:2.world"), Input),
        PortDisplay::Composed
    );
    assert_eq!(
        g.default_display(&end("item:1.value"), Output),
        PortDisplay::Composed
    );
}
