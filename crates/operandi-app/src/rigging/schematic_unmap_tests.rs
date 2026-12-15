//! NG-128b: an unwired channel the user mapped on an item node has a small
//! round ✕ while its ports fan out; clicking it unmaps the channel in one
//! undo step.
use super::schematic_canvas_tests::{Rig, button};
use eframe::egui::{Event, Modifiers, PointerButton};
use operandi_core::rigging::rig_node_maps::map_of;

#[test]
fn ng128b_the_x_beside_an_unwired_mapped_channel_unmaps_it() {
    let mut rig = Rig::compact();
    let (id, key) = (rig.s.ids[0], rig.item(0));
    rig.s.a.execute(&format!(
        "operandi.graph.map node:{key} channel:scl.Y as:output"
    ));
    assert!(map_of(&rig.s.a.editor.scene, id).is_some());
    let middle = rig.middle_of(&key);
    rig.hover(middle);
    let marks = rig.s.a.schematic.canvas.marks.clone();
    // Only the mapped channel has one: wired channels and "+" don't.
    let names: Vec<&str> = marks.removes.iter().map(|(p, _)| p.port.as_str()).collect();
    assert_eq!(names, ["scl.Y"], "{marks:?}");
    let at = marks.removes[0].1.center();
    let undo = rig.s.a.editor.history.undo.len();
    let mut lines = vec![];
    for events in [
        vec![Event::PointerMoved(at)],
        vec![button(at, PointerButton::Primary, true, Modifiers::NONE)],
        vec![button(at, PointerButton::Primary, false, Modifiers::NONE)],
        vec![],
    ] {
        lines.extend(rig.frame(events).1);
    }
    assert_eq!(
        lines,
        [format!(
            "operandi.graph.map node:{key} channel:scl.Y as:none"
        )]
    );
    assert!(map_of(&rig.s.a.editor.scene, id).is_none());
    assert_eq!(rig.s.a.editor.history.undo.len(), undo + 1, "one undo step");
}
