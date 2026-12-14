//! The node graph model (docs/design/node-graph, page 02; #1383).
use super::*;

fn key(text: &str) -> NodeKey {
    NodeKey::parse(text).unwrap()
}

fn fixed(name: &str, direction: Direction, ty: PortType) -> Port {
    Port {
        name: name.into(),
        label: name.into(),
        direction,
        ty,
        binding: Binding::Domain(name.into()),
        fixed: true,
    }
}

fn node(k: &str, label: &str, role: NodeRole, ports: Vec<Port>) -> Node {
    Node {
        key: key(k),
        kind: "test".into(),
        role,
        label: label.into(),
        detail: None,
        ports,
        broken: false,
    }
}

fn math(k: &str, label: &str) -> Node {
    node(
        k,
        label,
        NodeRole::Stored,
        vec![
            fixed("a", Direction::Input, PortType::Number),
            fixed("b", Direction::Input, PortType::Number),
            fixed("out", Direction::Output, PortType::Number),
        ],
    )
}

fn camera(k: &str, ports: Vec<Port>) -> Node {
    node(k, "Camera 1", NodeRole::Reference, ports)
}

fn wire(from: &str, out: &str, to: &str, input: &str) -> Wire {
    Wire {
        from: PortRef::new(key(from), out),
        to: PortRef::new(key(to), input),
    }
}

fn graph(nodes: Vec<Node>, wires: Vec<Wire>) -> Graph {
    Graph {
        domain: "rig".into(),
        level: "scene".into(),
        nodes,
        wires,
    }
}

// --- Types (NG-21, NG-21a, NG-22, NG-27) ---

#[test]
fn every_built_in_type_round_trips_by_name() {
    for t in PortType::built_in() {
        assert_eq!(PortType::from_name(t.name()), Some(t.clone()), "{t}");
    }
    assert_eq!(PortType::built_in().count(), 16);
}

#[test]
fn unknown_names_are_kit_types_and_no_port_is_untyped() {
    let t = PortType::from_name("particles").unwrap();
    assert_eq!(t, PortType::Kit("particles".into()));
    assert!(t.is_data());
    assert_eq!(PortType::from_name("  "), None);
}

#[test]
fn compatible_types_follow_ng22() {
    use PortType::*;
    let yes = [
        (Number, Number),
        (Number, Vector3),
        (Number, Color3),
        (Vector3, Color3),
        (Color3, Vector3),
        (Integer, Number),
        (Boolean, Number),
    ];
    for (a, b) in yes {
        assert!(a.connects_to(&b), "{a} → {b}");
    }
    let no = [
        (Vector3, Number),
        (Number, Integer),
        (Number, Vector2),
        (Color4, Color3),
        (Matrix, Vector3),
        (Text, Number),
    ];
    for (a, b) in no {
        assert!(!a.connects_to(&b), "{a} → {b}");
    }
}

#[test]
fn data_types_connect_only_to_themselves_and_have_no_parts() {
    use PortType::*;
    for t in [Mesh, Selection, Falloff, Curve, Tool, Kit("x".into())] {
        assert!(t.is_data());
        assert!(t.components().is_empty());
        for other in PortType::built_in().filter(|o| *o != t) {
            assert!(
                !t.connects_to(&other) && !other.connects_to(&t),
                "{t} / {other}"
            );
        }
        assert!(t.connects_to(&t));
    }
    assert!(!Kit("a".into()).connects_to(&Kit("b".into())));
}

#[test]
fn composed_types_list_their_components() {
    let names = |t: PortType| t.components().iter().map(|(n, _)| *n).collect::<Vec<_>>();
    assert_eq!(names(PortType::Vector2), ["x", "y"]);
    assert_eq!(names(PortType::Color4), ["r", "g", "b", "a"]);
    assert_eq!(
        names(PortType::Matrix),
        ["translation", "rotation", "scale"]
    );
    assert!(
        PortType::Matrix
            .components()
            .iter()
            .all(|(_, t)| *t == PortType::Vector3)
    );
    assert!(PortType::Number.components().is_empty());
}

// --- Keys (NG-13, NG-14a) ---

#[test]
fn keys_read_and_write_with_instance_numbers() {
    for text in [
        "item:12",
        "piece:40",
        "free:Noise2",
        "step:17/4",
        "item:5#2",
    ] {
        assert_eq!(key(text).to_string(), text);
    }
    let k = key("item:5#3");
    assert_eq!(k.target, TargetRef::new("item", "5"));
    assert_eq!(k.instance, 3);
    assert_eq!(key("item:5").instance, 1);
}

#[test]
fn bad_keys_are_refused_with_a_reason() {
    for text in [
        "item", ":5", "item:", "it em:5", "item:5#1", "item:5#x", "item:5#",
    ] {
        assert!(NodeKey::parse(text).is_err(), "{text}");
    }
}

#[test]
fn channels_overlap_with_their_group_and_components() {
    assert!(channels_overlap("pos", "pos"));
    assert!(channels_overlap("pos", "pos.X"));
    assert!(channels_overlap("pos.x", "pos.X"));
    assert!(!channels_overlap("pos.X", "pos.Y"));
    assert!(!channels_overlap("pos", "position"));
}

#[test]
fn new_nodes_of_a_target_get_the_next_unused_number() {
    let cam = TargetRef::new("item", "5");
    let empty = graph(vec![], vec![]);
    assert_eq!(empty.new_node_key(&cam, 0).to_string(), "item:5");
    let g = graph(
        vec![camera("item:5", vec![]), camera("item:5#2", vec![])],
        vec![],
    );
    assert_eq!(g.new_node_key(&cam, 0).to_string(), "item:5#3");
    // #3 and #4 were used before and deleted: never reused (NG-13).
    assert_eq!(g.new_node_key(&cam, 4).to_string(), "item:5#5");
}

#[test]
fn headers_number_nodes_only_when_a_target_has_several() {
    let g = graph(
        vec![camera("item:5", vec![]), math("piece:1", "Add")],
        vec![],
    );
    assert_eq!(g.header(&key("item:5")).unwrap(), "Camera 1");
    let g = graph(
        vec![camera("item:5", vec![]), camera("item:5#2", vec![])],
        vec![],
    );
    assert_eq!(g.header(&key("item:5#2")).unwrap(), "Camera 1 (2)");
    assert_eq!(g.header(&key("item:5")).unwrap(), "Camera 1 (1)");
}

// --- Mapping (NG-17..17d, NG-14a) ---

fn pos_in() -> Port {
    Port::mapped_channel("pos", "Position", PortType::Vector3, Direction::Input)
}

#[test]
fn a_channel_has_one_direction_per_node() {
    let g = graph(vec![camera("item:5", vec![pos_in()])], vec![]);
    let k = key("item:5");
    let err = g.check_map(&k, "pos", Direction::Output).unwrap_err();
    assert_eq!(
        err.0,
        "pos is already an input here: reading it back would make a loop"
    );
    let err = g.check_map(&k, "pos.Y", Direction::Output).unwrap_err();
    assert!(err.0.contains("reading it back"), "{err}");
    assert_eq!(
        g.check_map(&k, "pos.X", Direction::Input).unwrap_err().0,
        "pos is already mapped here"
    );
    assert!(g.check_map(&k, "rot", Direction::Output).is_ok());
}

#[test]
fn a_channel_is_driven_from_one_node_but_read_from_many() {
    let g = graph(
        vec![camera("item:5", vec![pos_in()]), camera("item:5#2", vec![])],
        vec![],
    );
    let second = key("item:5#2");
    let err = g.check_map(&second, "pos", Direction::Input).unwrap_err();
    assert_eq!(err.0, "Camera 1 · pos is already an input on Camera 1 (1)");
    assert!(g.check_map(&second, "pos.Z", Direction::Input).is_err());
    assert!(g.check_map(&second, "pos", Direction::Output).is_ok());
}

#[test]
fn mapping_on_a_missing_node_is_refused() {
    let g = graph(vec![], vec![]);
    assert!(
        g.check_map(&key("item:9"), "pos", Direction::Input)
            .is_err()
    );
}

#[test]
fn unmapping_lists_the_wires_that_go_with_the_port() {
    let g = graph(
        vec![camera("item:5", vec![pos_in()]), math("piece:1", "Add")],
        vec![wire("piece:1", "out", "item:5", "pos")],
    );
    assert_eq!(g.wires_on(&PortRef::new(key("item:5"), "pos")).len(), 1);
    assert!(g.wires_on(&PortRef::new(key("piece:1"), "a")).is_empty());
}

// --- Wires (NG-22, NG-23, NG-30..32, NG-34) ---

#[test]
fn a_connect_into_a_wired_input_replaces_its_wire() {
    let g = graph(
        vec![
            math("piece:1", "A"),
            math("piece:2", "B"),
            math("piece:3", "C"),
        ],
        vec![wire("piece:1", "out", "piece:3", "a")],
    );
    let c = g
        .check_connect(
            &PortRef::new(key("piece:2"), "out"),
            &PortRef::new(key("piece:3"), "a"),
        )
        .unwrap();
    assert_eq!(c.replaces, vec![wire("piece:1", "out", "piece:3", "a")]);
    assert_eq!(c.wire, wire("piece:2", "out", "piece:3", "a"));
}

#[test]
fn wires_need_an_output_and_an_input_that_fit() {
    let mut cam = camera("item:5", vec![pos_in()]);
    cam.ports.push(Port::mapped_channel(
        "world",
        "World",
        PortType::Matrix,
        Direction::Output,
    ));
    let g = graph(vec![cam, math("piece:1", "Add")], vec![]);
    let at = |k: &str, p: &str| PortRef::new(key(k), p);
    let err = g
        .check_connect(&at("item:5", "world"), &at("piece:1", "a"))
        .unwrap_err();
    assert_eq!(
        err.0,
        "Those types don't fit: world gives matrix, a takes number"
    );
    assert!(
        g.check_connect(&at("piece:1", "a"), &at("item:5", "pos"))
            .is_err()
    );
    assert!(
        g.check_connect(&at("piece:1", "out"), &at("piece:1", "out"))
            .is_err()
    );
    assert!(
        g.check_connect(&at("piece:1", "out"), &at("item:5", "pos"))
            .is_ok()
    );
}

#[test]
fn a_connect_that_makes_a_loop_is_refused_and_names_it() {
    let g = graph(
        vec![math("piece:1", "A"), math("piece:2", "B")],
        vec![wire("piece:1", "out", "piece:2", "a")],
    );
    let at = |k: &str, p: &str| PortRef::new(key(k), p);
    let err = g
        .check_connect(&at("piece:2", "out"), &at("piece:1", "a"))
        .unwrap_err();
    assert_eq!(err.0, "That would make B depend on itself (A → B → A)");
    let err = g
        .check_connect(&at("piece:1", "out"), &at("piece:1", "b"))
        .unwrap_err();
    assert!(
        err.0.starts_with("That would make A depend on itself"),
        "{err}"
    );
}

#[test]
fn replacing_the_wire_that_closed_the_loop_is_allowed() {
    // C.a is fed by B; rewiring C.a from A is fine even though A feeds B.
    let g = graph(
        vec![
            math("piece:1", "A"),
            math("piece:2", "B"),
            math("piece:3", "C"),
        ],
        vec![
            wire("piece:1", "out", "piece:2", "a"),
            wire("piece:2", "out", "piece:3", "a"),
        ],
    );
    let at = |k: &str, p: &str| PortRef::new(key(k), p);
    assert!(
        g.check_connect(&at("piece:1", "out"), &at("piece:3", "a"))
            .is_ok()
    );
}

#[test]
fn loops_brought_in_by_a_file_are_found() {
    let g = graph(
        vec![
            math("piece:1", "A"),
            math("piece:2", "B"),
            math("piece:3", "C"),
        ],
        vec![
            wire("piece:1", "out", "piece:2", "a"),
            wire("piece:2", "out", "piece:1", "a"),
            wire("piece:2", "out", "piece:3", "a"),
        ],
    );
    assert_eq!(g.nodes_in_loops(), vec![key("piece:1"), key("piece:2")]);
    assert!(
        graph(vec![math("piece:1", "A")], vec![])
            .nodes_in_loops()
            .is_empty()
    );
}
