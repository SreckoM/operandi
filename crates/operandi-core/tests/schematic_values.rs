//! Node graph 1.8 (#1390): live values on the rig Schematic (NG-137).
use operandi_core::animation::ChannelKey;
use operandi_core::rigging::schematic_values::{format_value, port_value, shows_values};
use operandi_core::*;

fn ok(e: &mut Editor, text: &str) {
    if let Err(err) = command_line::run_line(e, text).expect("headless") {
        panic!("{text}: {err}");
    }
}

/// Two items and a Math piece reading a's pos.X and driving b's pos.Y,
/// on one workspace. Returns (a, b, piece, workspace).
fn linked(e: &mut Editor) -> (u64, u64, u64, u64) {
    e.scene.new_mesh().unwrap();
    e.scene.new_mesh().unwrap();
    let ids: Vec<u64> = e.scene.items.iter().map(|i| i.id).collect();
    let (a, b) = (ids[ids.len() - 2], ids[ids.len() - 1]);
    ok(e, &format!("operandi.rig.modifierAdd kind:math item:{b}"));
    let link = e.scene.animation.rig.pieces.last().unwrap().id;
    ok(
        e,
        &format!("operandi.rig.modifierSet piece:{link} inputs:A={a}:pos.X"),
    );
    ok(
        e,
        &format!("operandi.rig.modifierSet piece:{link} output:{b}:pos.Y"),
    );
    ok(
        e,
        &format!(
            "operandi.rig.workspaceAdd name:Main place:{{item:{a}@0/0,item:{b}@300/0,piece:{link}@150/0}}"
        ),
    );
    let ws = e.scene.animation.rig.workspaces.last().unwrap().id;
    (a, b, link, ws)
}

fn version(e: &Editor) -> serde_json::Value {
    let saved: serde_json::Value =
        serde_json::from_slice(&persistence::encode(&e.scene).unwrap()).unwrap();
    saved["version"].clone()
}

#[test]
fn ng137_show_values_toggles_per_page_saves_as_146_and_is_one_undo_step() {
    let mut e = Editor::default();
    let (.., ws) = linked(&mut e);
    let before = version(&e);
    assert!(!shows_values(&e.scene, ws));
    let undo = e.history.undo.len();
    ok(&mut e, &format!("operandi.graph.showValues workspace:{ws}"));
    assert!(shows_values(&e.scene, ws));
    assert_eq!(e.history.undo.len(), undo + 1, "one undo step");
    assert_eq!(version(&e), 147);
    let back = persistence::decode(&persistence::encode(&e.scene).unwrap()).unwrap();
    assert_eq!(back.animation.rig, e.scene.animation.rig);
    ok(
        &mut e,
        &format!("operandi.graph.showValues workspace:{ws} on:toggle"),
    );
    assert!(!shows_values(&e.scene, ws));
    // Off again: the scene saves at its older version.
    assert_eq!(version(&e), before);
    // Setting it to what it is changes nothing and adds no step.
    let undo = e.history.undo.len();
    ok(
        &mut e,
        &format!("operandi.graph.showValues workspace:{ws} on:false"),
    );
    assert_eq!(e.history.undo.len(), undo);
    let bad = command_line::run_line(
        &mut e,
        &format!("operandi.graph.showValues workspace:{ws} on:maybe"),
    );
    assert!(matches!(bad, Some(Err(_))), "{bad:?}");
}

#[test]
fn ng137_a_port_carries_its_channel_or_the_channel_at_the_far_end() {
    let mut e = Editor::default();
    let (a, b, link, _) = linked(&mut e);
    animation::write(&mut e.scene, &ChannelKey::new(a, "pos.X"), 2.5).unwrap();
    let posed = e.posed();
    let wires = rig_schematic::build(&e.scene).wires;
    let (ak, bk, lk) = (
        format!("item:{a}"),
        format!("item:{b}"),
        format!("piece:{link}"),
    );
    assert_eq!(port_value(&posed, &wires, &ak, "pos.X", true), Some(2.5));
    // b's pos.Y is driven: the posed scene has the rig's result, which
    // the piece's output shows too.
    let driven = port_value(&posed, &wires, &bk, "pos.Y", false).expect("b's pos.Y");
    let out = wires
        .iter()
        .find(|w| w.from == lk)
        .expect("the piece's output wire");
    assert_eq!(
        port_value(&posed, &wires, &lk, &out.from_port, true),
        Some(driven)
    );
    // Its input shows the item channel feeding it.
    let inp = wires
        .iter()
        .find(|w| w.to == lk)
        .expect("the piece's input wire");
    assert_eq!(
        port_value(&posed, &wires, &lk, &inp.to_port, false),
        Some(2.5)
    );
    // No number to show: a port nothing is wired to on a piece.
    assert_eq!(port_value(&posed, &wires, &lk, "nothing", true), None);
}

#[test]
fn ng137_values_read_short() {
    assert_eq!(format_value(2.5), "2.5");
    assert_eq!(format_value(1.0), "1");
    assert_eq!(format_value(0.123456), "0.123");
    assert_eq!(format_value(-0.0001), "0");
    assert_eq!(format_value(12345.6), "12346");
}
