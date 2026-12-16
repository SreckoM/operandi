//! BEHAVIOR-RIG-PHASE4 §7 in core: the Schematic's nodes and wires
//! (RG-70), wiring from it (RG-71) and deleting wires (RG-72).
use glam::DVec3;
use operandi_core::*;

fn line(e: &mut Editor, text: &str) -> Result<Option<String>> {
    command_line::run_line(e, text).expect("headless")
}

fn ok(e: &mut Editor, text: &str) {
    if let Err(err) = line(e, text) {
        panic!("{text}: {err}");
    }
}

fn item(e: &mut Editor) -> u64 {
    e.scene.new_mesh().unwrap();
    e.scene.items.last().unwrap().id
}

#[test]
fn rg70_pieces_and_used_channels_are_nodes_and_wires() {
    let mut e = Editor::default();
    let a = item(&mut e);
    let b = item(&mut e);
    let c = item(&mut e);
    ok(
        &mut e,
        &format!("operandi.rig.constrain kind:position items:{c} targets:{a}"),
    );
    ok(
        &mut e,
        &format!("operandi.rig.linkAdd driven:{b}:scl.Z driver:{a}:pos.X"),
    );
    let s = rig_schematic::build(&e.scene);
    // The constraint is a node; the plain link is only a wire, a to b.
    assert_eq!(s.nodes.iter().filter(|n| n.piece).count(), 1);
    assert!(s.wires.iter().any(|w| w.from == format!("item:{a}")
        && w.from_port == "pos.X"
        && w.to == format!("item:{b}")
        && w.to_port == "scl.Z"));
    let node = |id: u64| {
        s.nodes
            .iter()
            .find(|n| n.key == format!("item:{id}"))
            .unwrap()
    };
    // a: only the ports in use (its world for the constraint, pos.X for the link).
    assert_eq!(node(a).outputs, ["world", "pos.X"]);
    assert_eq!(node(b).inputs, ["scl.Z"]);
    assert_eq!(node(c).inputs, ["world"]);
    assert_eq!(node(a).column, 0);
    assert_eq!(s.wires.len(), 3);
    // As a query too.
    let q = command_exec::answer(&e, "operandi.rig.schematic", &Default::default())
        .unwrap()
        .unwrap();
    assert!(q.contains("\"wires\""));
}

#[test]
fn rg71_a_modifier_added_alone_is_wired_by_hand_and_rg72_unwired() {
    let mut e = Editor::default();
    let a = item(&mut e);
    let b = item(&mut e);
    ok(
        &mut e,
        &format!("operandi.rig.modifierAdd kind:math item:{b}"),
    );
    let m = e.scene.animation.rig.pieces[0].id;
    let s = rig_schematic::build(&e.scene);
    assert!(s.wires.is_empty(), "created, not wired");
    ok(
        &mut e,
        &format!("operandi.rig.modifierSet piece:{m} inputs:A={a}:pos.Y output:{b}:pos.X"),
    );
    e.scene.item_mut(a).unwrap().transform.translation.y = 3.;
    let shown = e.evaluated(evaluate::Purpose::Final);
    assert_eq!(shown.item(b).unwrap().transform.translation.x, 3.);
    assert_eq!(rig_schematic::build(&e.scene).wires.len(), 2);
    // Deleting the input wire unwires it; the output wire too.
    ok(&mut e, &format!("operandi.rig.unwire piece:{m} port:A"));
    ok(&mut e, &format!("operandi.rig.unwire piece:{m} port:out"));
    assert!(rig_schematic::build(&e.scene).wires.is_empty());
    // A constraint loses a target; with its last, the piece.
    let c = item(&mut e);
    ok(
        &mut e,
        &format!("operandi.rig.constrain kind:position items:{c} targets:{a},{b}"),
    );
    let p = e.scene.animation.rig.pieces.last().unwrap().id;
    ok(
        &mut e,
        &format!("operandi.rig.unwire piece:{p} port:{{target 1}}"),
    );
    assert_eq!(e.scene.animation.rig.piece(p).unwrap().targets, [b]);
    ok(
        &mut e,
        &format!("operandi.rig.unwire piece:{p} port:{{target 1}}"),
    );
    assert!(e.scene.animation.rig.piece(p).is_none());
    // A link wire removes the link.
    ok(
        &mut e,
        &format!("operandi.rig.linkAdd driven:{b}:scl.Z driver:{a}:pos.X"),
    );
    let l = e.scene.animation.rig.pieces.last().unwrap().id;
    ok(
        &mut e,
        &format!("operandi.rig.unwire piece:{l} port:driver"),
    );
    assert!(e.scene.animation.rig.piece(l).is_none());
    let _ = DVec3::ZERO;
}

#[test]
fn rg02_broken_pieces_show_as_broken_nodes() {
    let mut e = Editor::default();
    let a = item(&mut e);
    let b = item(&mut e);
    ok(
        &mut e,
        &format!("operandi.rig.constrain kind:position items:{a} targets:{b}"),
    );
    e.scene
        .animation
        .rig
        .pieces
        .push(rig::Piece::new(900, "position", b, vec![a]));
    let s = rig_schematic::build(&e.scene);
    assert_eq!(s.nodes.iter().filter(|n| n.broken).count(), 2);
}

/// #1193: a Math node says which operation it does, and the operation
/// can be changed (one undo step).
#[test]
fn a_math_node_shows_and_changes_its_operation() {
    let mut e = Editor::default();
    let a = item(&mut e);
    let b = item(&mut e);
    ok(
        &mut e,
        &format!("operandi.rig.modifierAdd kind:math item:{b}"),
    );
    let m = e.scene.animation.rig.pieces[0].id;
    ok(
        &mut e,
        &format!(
            "operandi.rig.modifierSet piece:{m} inputs:A={a}:pos.X,B={a}:pos.Y output:{b}:pos.Z"
        ),
    );
    let detail = |e: &Editor| {
        rig_schematic::build(&e.scene)
            .nodes
            .into_iter()
            .find(|n| n.key == format!("piece:{m}"))
            .and_then(|n| n.detail)
    };
    assert_eq!(detail(&e).as_deref(), Some("A + B"), "add by default");
    {
        let t = &mut e.scene.item_mut(a).unwrap().transform.translation;
        (t.x, t.y) = (3., 4.);
    }
    let z = |e: &Editor| {
        e.evaluated(evaluate::Purpose::Final)
            .item(b)
            .unwrap()
            .transform
            .translation
            .z
    };
    assert_eq!(z(&e), 7.);
    ok(
        &mut e,
        &format!("operandi.rig.modifierSet piece:{m} op:multiply"),
    );
    assert_eq!(detail(&e).as_deref(), Some("A × B"));
    assert_eq!(z(&e), 12.);
    ok(
        &mut e,
        &format!("operandi.rig.modifierSet piece:{m} op:power"),
    );
    assert_eq!(detail(&e).as_deref(), Some("A ^ B"));
    e.dispatch(Command::Undo).unwrap();
    assert_eq!(detail(&e).as_deref(), Some("A × B"), "one undo step");
    assert!(
        line(
            &mut e,
            &format!("operandi.rig.modifierSet piece:{m} op:modulo")
        )
        .is_err()
    );
}

/// #1194: an Expression node's input ports are its formula's names
/// (not the built-in time and frame), so they can be wired.
#[test]
fn an_expression_node_has_a_port_per_name_in_its_formula() {
    let mut e = Editor::default();
    let a = item(&mut e);
    let b = item(&mut e);
    ok(
        &mut e,
        &format!("operandi.rig.modifierAdd kind:expression item:{b}"),
    );
    let m = e.scene.animation.rig.pieces[0].id;
    let inputs = |e: &Editor| {
        rig_schematic::build(&e.scene)
            .nodes
            .into_iter()
            .find(|n| n.key == format!("piece:{m}"))
            .unwrap()
            .inputs
    };
    assert_eq!(inputs(&e), ["A"], "a new one reads A: one port");
    ok(
        &mut e,
        &format!(
            "operandi.rig.modifierSet piece:{m} expr:{{speed * 2 + offset + time * 0 + frame * 0}}"
        ),
    );
    assert_eq!(inputs(&e), ["offset", "speed"]);
    ok(
        &mut e,
        &format!("operandi.rig.modifierSet piece:{m} inputs:speed={a}:pos.X output:{b}:pos.Y"),
    );
    e.scene.item_mut(a).unwrap().transform.translation.x = 1.5;
    let y = e
        .evaluated(evaluate::Purpose::Final)
        .item(b)
        .unwrap()
        .transform
        .translation
        .y;
    assert_eq!(y, 3., "speed * 2, offset unwired reads 0");
    // A formula that doesn't parse keeps the old one.
    assert!(
        line(
            &mut e,
            &format!("operandi.rig.modifierSet piece:{m} expr:{{speed *}}")
        )
        .is_err()
    );
    assert_eq!(inputs(&e), ["offset", "speed"]);
}

// --- #1393 (node graph plan 2.1): typed ports and locked wires ---

fn port(
    e: &Editor,
    s: &rig_schematic::Schematic,
    key: &str,
    port: &str,
    direction: nodes::graph_model::Direction,
) -> String {
    let node = s.nodes.iter().find(|n| n.key == key).unwrap();
    rig_schematic::port_type(&e.scene, &Default::default(), node, port, direction)
        .name()
        .to_owned()
}

#[test]
fn ng21_every_rig_port_has_a_type() {
    use nodes::graph_model::Direction::{Input, Output};
    let mut e = Editor::default();
    let a = item(&mut e);
    let b = item(&mut e);
    let c = item(&mut e);
    ok(
        &mut e,
        &format!("operandi.rig.constrain kind:position items:{c} targets:{a}"),
    );
    ok(
        &mut e,
        &format!("operandi.rig.modifierAdd kind:math item:{b}"),
    );
    let m = e.scene.animation.rig.pieces.last().unwrap().id;
    ok(
        &mut e,
        &format!("operandi.rig.modifierSet piece:{m} inputs:A={a}:pos.Y output:{b}:pos.X"),
    );
    ok(
        &mut e,
        &format!("operandi.rig.userChannelAdd item:{b} name:flip type:boolean"),
    );
    ok(
        &mut e,
        &format!("operandi.rig.userChannelAdd item:{b} name:mode type:integer"),
    );
    let s = rig_schematic::build(&e.scene);
    let p = e.scene.animation.rig.pieces[0].id;
    let (ia, ib, pc, pm) = (
        format!("item:{a}"),
        format!("item:{b}"),
        format!("piece:{p}"),
        format!("piece:{m}"),
    );
    assert_eq!(port(&e, &s, &ia, "world", Output), "matrix");
    assert_eq!(port(&e, &s, &ia, "pos.Y", Output), "number");
    assert_eq!(
        port(&e, &s, &ia, "rot", Output),
        "vector3",
        "a transform group"
    );
    assert_eq!(port(&e, &s, &pc, "target 1", Input), "matrix");
    assert_eq!(port(&e, &s, &pc, "out", Output), "matrix");
    assert_eq!(port(&e, &s, &pm, "A", Input), "number");
    assert_eq!(port(&e, &s, &pm, "out", Output), "number");
    assert_eq!(port(&e, &s, &ib, "flip", Input), "boolean");
    assert_eq!(port(&e, &s, &ib, "mode", Input), "integer");
    // The query carries them.
    let q = command_exec::answer(&e, "operandi.rig.schematic", &Default::default())
        .unwrap()
        .unwrap();
    let json: serde_json::Value = serde_json::from_str(&q).unwrap();
    assert_eq!(json["types"][&pc]["in"]["target 1"], "matrix");
    assert_eq!(json["types"][&ia]["out"]["pos.Y"], "number");
}

#[test]
fn q5_a_constraint_s_own_output_wire_is_locked_and_refuses_delete() {
    let mut e = Editor::default();
    let a = item(&mut e);
    let b = item(&mut e);
    let c = item(&mut e);
    ok(
        &mut e,
        &format!("operandi.rig.constrain kind:position items:{c} targets:{a},{b}"),
    );
    ok(
        &mut e,
        &format!("operandi.rig.linkAdd driven:{b}:scl.Z driver:{a}:pos.X"),
    );
    let p = e.scene.animation.rig.pieces[0].id;
    let s = rig_schematic::build(&e.scene);
    let locked: Vec<_> = s.wires.iter().filter(|w| w.locked).collect();
    assert_eq!(locked.len(), 1, "only the constraint's wire to its item");
    assert_eq!(
        (locked[0].from_port.as_str(), locked[0].to.as_str()),
        ("out", format!("item:{c}").as_str())
    );
    let q = command_exec::answer(&e, "operandi.rig.schematic", &Default::default())
        .unwrap()
        .unwrap();
    assert_eq!(q.matches("\"locked\":true").count(), 1);

    let before = e.scene.animation.rig.pieces.clone();
    let err = line(&mut e, &format!("operandi.rig.unwire piece:{p} port:out")).unwrap_err();
    assert!(err.contains("makes that wire itself"), "{err}");
    assert_eq!(
        e.scene.animation.rig.pieces, before,
        "a refusal changes nothing"
    );
    // Target wires stay deletable (RG-72).
    ok(
        &mut e,
        &format!("operandi.rig.unwire piece:{p} port:{{target 1}}"),
    );
    assert_eq!(e.scene.animation.rig.piece(p).unwrap().targets, [b]);
}
