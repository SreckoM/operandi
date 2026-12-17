//! Selecting on the rig Schematic, driven through the real panel (node
//! graph 1.6, One Schematic step 5B): box and lasso drags, Shift and Cmd
//! clicks, moving and deleting a selection, chain drags and the cut line,
//! each as one undo step.
use super::schematic_canvas_tests::{FIRST_STEP, Rig, button, key};
use eframe::egui::{Event, Key, Modifiers, PointerButton, Pos2, vec2};
use operandi_core::schematic_layout::Metrics;
use std::collections::BTreeSet;

const LEFT: PointerButton = PointerButton::Primary;

impl Rig {
    /// A whole drag with `which` from `from` to `to`: the lines it ran.
    fn drag_lines(&mut self, which: PointerButton, from: Pos2, to: Pos2) -> Vec<String> {
        let first = from + (to - from).normalized() * FIRST_STEP;
        let mods = self.mods;
        let mut lines = vec![];
        for events in [
            vec![Event::PointerMoved(from)],
            vec![button(from, which, true, mods)],
            vec![Event::PointerMoved(first)],
            vec![Event::PointerMoved(to)],
            vec![button(to, which, false, mods)],
            vec![],
        ] {
            lines.extend(self.frame(events).1);
        }
        lines
    }

    pub(super) fn click_at(&mut self, p: Pos2) -> Vec<String> {
        let mods = self.mods;
        let mut lines = vec![];
        for events in [
            vec![Event::PointerMoved(p)],
            vec![button(p, LEFT, true, mods)],
            vec![button(p, LEFT, false, mods)],
        ] {
            lines.extend(self.frame(events).1);
        }
        lines
    }

    fn selected(&self) -> BTreeSet<String> {
        self.s.a.schematic.selected_nodes.clone()
    }

    fn undo_steps(&self) -> usize {
        self.s.a.editor.history.undo.len()
    }

    /// Right of node `key` and just below its top row, clear of every
    /// node (the channel link's node sits below the piece, from 90 down).
    fn below_right(&mut self, key: &str) -> Pos2 {
        self.node_screen(key).expect(key) + vec2(Metrics::default().node_w + 20., 82.)
    }

    /// Above and left of node `key`'s corner.
    fn above_left(&mut self, key: &str) -> Pos2 {
        self.node_screen(key).expect(key) - vec2(10., 10.)
    }

    fn wires(&mut self) -> usize {
        let page = self.s.a.schematic.page.expect("a page");
        self.s.a.schematic_page(page).schematic.wires.len()
    }
}

#[test]
fn ng162_a_box_drag_selects_its_nodes_their_wires_and_the_items_in_the_scene() {
    let mut rig = Rig::new();
    let (item, piece) = (rig.item(0), rig.piece_key());
    let from = rig.below_right(&piece);
    let to = rig.above_left(&item);
    let lines = rig.drag_lines(LEFT, from, to);
    assert_eq!(
        rig.selected(),
        BTreeSet::from([item.clone(), piece.clone()])
    );
    // The item's node selects the item; the piece selects nothing in the
    // scene (NG-164).
    assert_eq!(lines, [format!("select.item item:{}", rig.s.ids[0])]);
    assert_eq!(rig.s.a.editor.scene.selected_items(), [rig.s.ids[0]]);
    // The wire from the item into the piece is between them: selected.
    assert_eq!(rig.s.a.schematic.selected_wires.len(), 1);
}

#[test]
fn ng162_a_lasso_selects_the_nodes_whose_middle_it_holds() {
    let mut rig = Rig::new();
    rig.s.a.execute("operandi.graph.tool value:lasso");
    assert!(rig.s.a.ui_preferences.graph_lasso);
    let piece = rig.piece_key();
    let c = rig.node_screen(&piece).expect("piece") + vec2(Metrics::default().node_w / 2., 30.);
    // A diamond round the piece's middle, drawn point by point, started
    // below the channel link's node and leaving its middle outside.
    let pts = [
        c + vec2(0., 145.),
        c + vec2(125., 10.),
        c + vec2(0., -55.),
        c + vec2(-125., 10.),
        c + vec2(0., 140.),
    ];
    rig.frame(vec![Event::PointerMoved(pts[0])]);
    rig.frame(vec![button(pts[0], LEFT, true, Modifiers::NONE)]);
    rig.frame(vec![Event::PointerMoved(
        pts[0] + vec2(FIRST_STEP, FIRST_STEP),
    )]);
    for p in &pts[1..] {
        rig.frame(vec![Event::PointerMoved(*p)]);
    }
    rig.frame(vec![button(pts[4], LEFT, false, Modifiers::NONE)]);
    rig.frame(vec![]);
    assert_eq!(rig.selected(), BTreeSet::from([piece]));
    rig.s.a.execute("operandi.graph.tool value:box");
    assert!(!rig.s.a.ui_preferences.graph_lasso);
}

#[test]
fn ng160_shift_click_adds_a_node_and_a_second_shift_click_takes_it_out() {
    let mut rig = Rig::new();
    let (piece, item) = (rig.piece_key(), rig.item(2));
    let p = rig.on_node(&piece);
    rig.click_at(p);
    rig.mods = Modifiers::SHIFT;
    let q = rig.on_node(&item);
    let lines = rig.click_at(q);
    assert_eq!(rig.selected(), BTreeSet::from([piece.clone(), item]));
    assert_eq!(
        lines,
        [format!("select.item item:{} mode:toggle", rig.s.ids[2])]
    );
    rig.click_at(q);
    assert_eq!(rig.selected(), BTreeSet::from([piece]));
}

#[test]
fn ng164_a_click_on_empty_space_drops_the_nodes_and_their_items_in_one_step() {
    let mut rig = Rig::new();
    let (item, piece) = (rig.item(0), rig.piece_key());
    let from = rig.below_right(&piece);
    let to = rig.above_left(&item);
    rig.drag_lines(LEFT, from, to);
    assert_eq!(rig.s.a.editor.scene.selected_items(), [rig.s.ids[0]]);
    let steps = rig.undo_steps();
    let empty = rig.below_right(&piece);
    let lines = rig.click_at(empty);
    assert!(rig.selected().is_empty());
    assert!(rig.s.a.schematic.selected_wires.is_empty());
    assert!(
        rig.s.a.editor.scene.selected_items().is_empty(),
        "{lines:?}"
    );
    assert!(rig.undo_steps() <= steps + 1, "one undo step at most");
}

#[test]
fn schematic_add_modifier_without_selected_item() {
    use eframe::egui::epaint::Shape;

    for select_math in [false, true] {
        let mut rig = Rig::new();
        let piece = rig.piece_key();
        let page = rig.s.a.schematic.page.unwrap();
        let empty = rig.below_right(&piece);
        rig.click_at(empty);
        if select_math {
            let math = rig.on_node(&piece);
            rig.click_at(math);
        }
        assert!(rig.s.a.editor.scene.selected_items().is_empty());
        let selection = if select_math {
            BTreeSet::from([piece])
        } else {
            BTreeSet::new()
        };
        assert_eq!(rig.selected(), selection);

        for text in ["Add ▾", "Clamp"] {
            let (shapes, _) = rig.frame(vec![]);
            let center = shapes
                .iter()
                .find_map(|s| match s {
                    Shape::Text(t) if t.galley.text() == text => {
                        Some(t.galley.rect.translate(t.pos.to_vec2()).center())
                    }
                    _ => None,
                })
                .unwrap_or_else(|| {
                    panic!("{text} should be available with {selection:?} selected")
                });
            rig.click_at(center);
        }

        let added = rig.s.a.editor.scene.animation.rig.pieces.last().unwrap();
        assert_eq!(added.kind, "mod.clamp");
        let key = format!("piece:{}", added.id);
        let view = rig.s.a.schematic_page(page);
        assert!(view.saved.contains(&key));
        assert!(
            view.schematic
                .wires
                .iter()
                .all(|w| w.from != key && w.to != key)
        );
    }
}

#[test]
fn ng210_dragging_a_selected_node_moves_the_selection_in_one_undo_step() {
    let mut rig = Rig::new();
    let (piece, item) = (rig.piece_key(), rig.item(2));
    let p = rig.on_node(&piece);
    rig.click_at(p);
    rig.mods = Modifiers::SHIFT;
    let q = rig.on_node(&item);
    rig.click_at(q);
    rig.mods = Modifiers::NONE;
    let before = rig.undo_steps();
    let lines = rig.drag_lines(LEFT, p, p + vec2(0., 80.));
    let [line] = lines.as_slice() else {
        panic!("one place line: {lines:?}");
    };
    assert!(line.starts_with("operandi.rig.schematicPlace"), "{line}");
    assert!(line.contains(&piece) && line.contains(&item), "{line}");
    assert_eq!(rig.undo_steps(), before + 1);
}

#[test]
fn ng210a_shift_drag_moves_the_nodes_a_node_drives() {
    let mut rig = Rig::new();
    let (piece, driven, driver) = (rig.piece_key(), rig.item(2), rig.item(0));
    let p = rig.on_node(&piece);
    rig.mods = Modifiers::SHIFT;
    let lines = rig.drag_lines(LEFT, p, p + vec2(0., 80.));
    let [line] = lines.as_slice() else {
        panic!("one place line: {lines:?}");
    };
    assert!(line.contains(&piece) && line.contains(&driven), "{line}");
    assert!(!line.contains(&driver), "{line}");
    // Cmd+Shift takes the nodes that feed it instead.
    rig.mods = Modifiers {
        shift: true,
        ..Modifiers::COMMAND
    };
    let p = rig.on_node(&piece);
    let lines = rig.drag_lines(LEFT, p, p + vec2(0., 40.));
    let [line] = lines.as_slice() else {
        panic!("one place line: {lines:?}");
    };
    assert!(line.contains(&piece) && line.contains(&driver), "{line}");
    assert!(!line.contains(&driven), "{line}");
}

#[test]
fn ng200_delete_takes_items_off_the_page_and_deletes_pieces_in_one_undo_step() {
    let mut rig = Rig::new();
    let (item, piece) = (rig.item(0), rig.piece_key());
    let from = rig.below_right(&piece);
    let to = rig.above_left(&item);
    rig.drag_lines(LEFT, from, to);
    let (wires, before) = (rig.wires(), rig.undo_steps());
    let p = rig.on_node(&piece);
    rig.frame(vec![Event::PointerMoved(p)]);
    let (_, lines) = rig.frame(vec![key(Key::Delete)]);
    // The item node leaves the page (the item stays); the piece is
    // deleted for good, so it never shows up on an Unplaced page.
    let piece_id = piece.trim_start_matches("piece:");
    assert_eq!(
        lines,
        [
            "operandi.rig.unwire piece:4 port:A".to_owned(),
            format!("operandi.rig.schematicRemove workspace:6 nodes:{item}"),
            format!("operandi.rig.remove piece:{piece_id}"),
        ]
    );
    assert_eq!(rig.undo_steps(), before + 1, "{lines:?}");
    assert!(rig.selected().is_empty());
    let scene = &rig.s.a.editor.scene;
    assert!(
        !scene
            .animation
            .rig
            .pieces
            .iter()
            .any(|p| p.id.to_string() == piece_id),
        "the piece is gone"
    );
    assert!(
        scene.items.iter().any(|i| format!("item:{}", i.id) == item),
        "the item stays"
    );
    let pages = operandi_core::schematic_pages::pages(scene);
    assert!(
        !pages
            .iter()
            .any(|(p, _)| *p == operandi_core::schematic_pages::PageId::Unplaced),
        "no Unplaced page: {pages:?}"
    );
    rig.s.a.execute("Undo");
    rig.frame(vec![]);
    assert_eq!(rig.wires(), wires, "Undo brings the wire back");
    assert!(rig.node_screen(&piece).is_some(), "and the node");
}

#[test]
fn ng184a_x_then_a_drag_cuts_the_wires_it_crosses_in_one_undo_step() {
    let mut rig = Rig::new();
    let (item, piece, driven) = (rig.item(0), rig.piece_key(), rig.item(2));
    rig.s.a.execute("operandi.graph.tool value:cut");
    assert!(rig.s.a.schematic.cut_armed);
    // A vertical line through both of the piece's wires: x halfway
    // between each pair of nodes, top to bottom.
    let a = rig.port(&item, "pos.X", true);
    let b = rig.port(&piece, "A", false);
    let x = (a.x + b.x) / 2.;
    let top = rig.canvas().min.y + 4.;
    let first = rig.drag_lines(LEFT, Pos2::new(x, top), Pos2::new(x, a.y + 200.));
    assert_eq!(first.len(), 1, "{first:?}");
    assert!(first[0].starts_with("operandi.rig.unwire"), "{first:?}");
    assert!(
        !rig.s.a.schematic.cut_armed,
        "back to selecting after one cut"
    );
    // Middle-drag cuts too, without arming anything.
    let c = rig.port(&piece, "out", true);
    let d = rig.port(&driven, "rot.Y", false);
    let x = (c.x + d.x) / 2.;
    let before = rig.undo_steps();
    let second = rig.drag_lines(
        PointerButton::Middle,
        Pos2::new(x, top),
        Pos2::new(x, c.y + 200.),
    );
    assert_eq!(second.len(), 1, "{second:?}");
    assert_eq!(rig.undo_steps(), before + 1);
}

#[test]
fn ng184a_escape_puts_the_cut_tool_away() {
    let mut rig = Rig::new();
    rig.s.a.execute("operandi.graph.tool value:cut");
    let p = rig.on_node(&rig.piece_key());
    rig.frame(vec![Event::PointerMoved(p)]);
    rig.frame(vec![key(Key::Escape)]);
    assert!(!rig.s.a.schematic.cut_armed);
}
