//! Items dropped from the Items list onto the rig Schematic (node graph
//! 2.2b): new nodes at the drop, spaced on a line across the flow.
use super::schematic_canvas_tests::{Rig, button};
use super::schematic_item_drop::drop_places;
use crate::node_canvas::dots::Orientation;
use crate::render::pass_group_tree_ui::ItemsDrag;
use eframe::egui::{self, Event, Modifiers, PointerButton};
use operandi_core::schematic_layout::Metrics;

fn keys(n: usize) -> Vec<String> {
    (1..=n).map(|i| format!("item:{i}")).collect()
}

#[test]
fn several_items_line_up_across_a_left_to_right_flow() {
    let m = Metrics::default();
    let p = drop_places(&keys(3), [100., 200.], Orientation::Horizontal, &m);
    let xs: Vec<f32> = p.iter().map(|(_, a)| a[0]).collect();
    let ys: Vec<f32> = p.iter().map(|(_, a)| a[1]).collect();
    assert_eq!(xs, [100., 100., 100.], "one column");
    assert_eq!(ys[1], 200., "centred on the drop");
    assert!(
        (ys[1] - ys[0] - (ys[2] - ys[1])).abs() < 1e-3,
        "evenly spaced"
    );
    assert!(ys[1] - ys[0] > m.head_h + m.row_h, "no overlap");
}

#[test]
fn several_items_line_up_across_a_top_to_bottom_flow() {
    let m = Metrics::default();
    let p = drop_places(&keys(2), [100., 200.], Orientation::Vertical, &m);
    assert_eq!(p[0].1[1], p[1].1[1], "one row");
    assert!(p[1].1[0] - p[0].1[0] > m.node_w, "side by side, no overlap");
    assert_eq!(p[0].1[0] + p[1].1[0], 200., "centred on the drop");
}

#[test]
fn dropping_items_from_the_items_list_adds_their_nodes_in_one_step() {
    let mut rig = Rig::new();
    let before: Vec<u64> = rig.s.a.editor.scene.items.iter().map(|i| i.id).collect();
    rig.s.a.editor.scene.new_mesh().unwrap();
    rig.s.a.editor.scene.new_mesh().unwrap();
    let new: Vec<u64> = rig
        .s
        .a
        .editor
        .scene
        .items
        .iter()
        .map(|i| i.id)
        .filter(|id| !before.contains(id))
        .collect();
    let (a, b) = (new[0], new[1]);
    let on_page = rig.s.ids[0];
    let at = rig.canvas().center();
    // The pointer goes down in the Items list, outside the canvas
    // (simulated here by the payload set while it is held), and comes up
    // over the canvas.
    rig.frame(vec![Event::PointerMoved(at)]);
    rig.frame(vec![button(
        at,
        PointerButton::Primary,
        true,
        Modifiers::NONE,
    )]);
    egui::DragAndDrop::set_payload(&rig.ctx, ItemsDrag(vec![a, b, on_page]));
    let (_, lines) = rig.frame(vec![button(
        at,
        PointerButton::Primary,
        false,
        Modifiers::NONE,
    )]);
    rig.frame(vec![]);
    let lines: Vec<String> = lines
        .into_iter()
        .filter(|l| l.starts_with("operandi.rig."))
        .collect();
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(
        lines[0].starts_with("operandi.rig.schematicPlace"),
        "{lines:?}"
    );
    // Only the two new items: the one already on the page stays put.
    assert!(lines[0].contains(&format!("item:{a}@")), "{lines:?}");
    assert!(lines[0].contains(&format!("item:{b}@")), "{lines:?}");
    assert!(!lines[0].contains(&format!("item:{on_page}@")), "{lines:?}");
    let page = rig.s.a.schematic.page.expect("a page");
    let view = rig.s.a.schematic_page(page);
    let (pa, pb) = (
        view.positions[&format!("item:{a}")],
        view.positions[&format!("item:{b}")],
    );
    assert_eq!(pa[0], pb[0], "one column in a left-to-right flow");
    assert!(pb[1] > pa[1]);
}

/// Lets a channel drag go at `at`, as if it came from Properties.
fn drop_channel(rig: &mut Rig, channel: String, at: egui::Pos2) -> Vec<String> {
    rig.frame(vec![Event::PointerMoved(at)]);
    rig.frame(vec![button(
        at,
        PointerButton::Primary,
        true,
        Modifiers::NONE,
    )]);
    egui::DragAndDrop::set_payload(
        &rig.ctx,
        crate::form::rows::ChannelDrag {
            channels: vec![channel],
            selected: false,
        },
    );
    let (_, lines) = rig.frame(vec![button(
        at,
        PointerButton::Primary,
        false,
        Modifiers::NONE,
    )]);
    rig.frame(vec![]);
    lines
        .into_iter()
        .filter(|l| l.starts_with("operandi.rig."))
        .collect()
}

#[test]
fn ng177_a_channel_dropped_on_its_node_s_left_half_maps_as_an_input() {
    let mut rig = Rig::new();
    let (id, key) = (rig.s.ids[0], rig.item(0));
    let corner = rig.node_screen(&key).expect("on the page");
    let lines = drop_channel(
        &mut rig,
        format!("{id}:scl.Y"),
        corner + egui::vec2(8., 12.),
    );
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].ends_with("as:input"), "{lines:?}");
    let map = operandi_core::rigging::rig_node_maps::map_of(&rig.s.a.editor.scene, id).unwrap();
    assert_eq!(map.inputs, vec!["scl.Y".to_owned()]);
    // On empty space: an output.
    let empty = rig.canvas().max - egui::vec2(30., 30.);
    let lines = drop_channel(&mut rig, format!("{id}:scl.X"), empty);
    assert!(!lines[0].contains("as:input"), "{lines:?}");
}
