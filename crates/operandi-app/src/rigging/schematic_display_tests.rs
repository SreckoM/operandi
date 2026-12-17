//! Compact and expanded nodes, double-click expand, the port fan and the
//! flow on the rig Schematic, driven through the real panel (node graph
//! plan 1.5, #1387; NG-44, NG-75..79).
use super::schematic_canvas_tests::{FIRST_STEP, Rig, button};
use eframe::egui::epaint::Shape;
use eframe::egui::{Event, Modifiers, PointerButton, Pos2, Rect, vec2};

const LEFT: PointerButton = PointerButton::Primary;
/// Empty frames (1/60 s each) that outlast egui's 0.3 s double-click time.
const IDLE_FRAMES: usize = 30;

impl Rig {
    /// The Schematic with compact nodes, as a new user sees it.
    pub(super) fn compact() -> Rig {
        let mut rig = Rig::new();
        rig.s.a.ui_preferences.graph_compact = true;
        rig.frame(vec![]);
        rig
    }

    pub(super) fn label_of(&mut self, key: &str) -> String {
        let page = self.s.a.schematic.page.expect("a page");
        let view = self.s.a.schematic_page(page);
        let n = view.schematic.nodes.iter().find(|n| n.key == key);
        n.expect(key).label.clone()
    }

    /// Every text drawn this frame, with its rectangle on screen.
    pub(super) fn texts(&mut self) -> Vec<(String, Rect)> {
        let (shapes, _) = self.frame(vec![]);
        shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Text(t) => Some((
                    t.galley.text().to_owned(),
                    Rect::from_min_size(t.pos, t.galley.size()),
                )),
                _ => None,
            })
            .collect()
    }

    /// The middle of a compact node: its name is drawn centred in it.
    pub(super) fn middle_of(&mut self, key: &str) -> Pos2 {
        let label = self.label_of(key);
        let texts = self.texts();
        let found = texts.iter().find(|(t, _)| *t == label);
        found.expect(&label).1.center()
    }

    pub(super) fn double_click(&mut self, p: Pos2) -> Vec<String> {
        let mods = self.mods;
        let mut lines = vec![];
        // egui counts a click within its double-click time of the last
        // double-click as a triple click; let that time (0.3 s, 1/60 s a
        // frame) run out first.
        for _ in 0..IDLE_FRAMES {
            lines.extend(self.frame(vec![]).1);
        }
        for events in [
            vec![Event::PointerMoved(p)],
            vec![button(p, LEFT, true, mods)],
            vec![button(p, LEFT, false, mods)],
            vec![button(p, LEFT, true, mods)],
            vec![button(p, LEFT, false, mods)],
            vec![],
        ] {
            lines.extend(self.frame(events).1);
        }
        lines
    }

    pub(super) fn hover(&mut self, p: Pos2) {
        self.frame(vec![Event::PointerMoved(p)]);
        self.frame(vec![]);
    }

    /// A fan dot from its label pill: the pill sits `PILL_GAP` past the
    /// dot's edge (4-point dot, 5-point gap, 5-point pad), on the right of
    /// an output's dot and the left of an input's.
    pub(super) fn fan_dot(&mut self, label: &str, output: bool) -> Pos2 {
        let texts = self.texts();
        let (_, r) = texts
            .iter()
            .find(|(t, _)| t == label)
            .unwrap_or_else(|| panic!("no fan label {label}: {texts:?}"));
        if output {
            Pos2::new(r.left() - 14., r.center().y)
        } else {
            Pos2::new(r.right() + 14., r.center().y)
        }
    }
}

#[test]
fn ng75_compact_nodes_draw_their_names_and_no_port_rows() {
    let mut rig = Rig::compact();
    let keys = [rig.item(0), rig.piece_key()];
    let names: Vec<String> = keys.iter().map(|k| rig.label_of(k)).collect();
    let texts: Vec<String> = rig.texts().into_iter().map(|(t, _)| t).collect();
    for name in &names {
        assert!(texts.contains(name), "{name} in {texts:?}");
    }
    assert!(
        !texts.iter().any(|t| t == "pos.X" || t == "A"),
        "no port rows on compact nodes: {texts:?}"
    );
}

#[test]
fn ng76a_double_click_expands_one_node_at_a_time_and_again_shrinks_it() {
    let mut rig = Rig::compact();
    let (item, piece) = (rig.item(0), rig.piece_key());
    let at = rig.middle_of(&item);
    let lines = rig.double_click(at);
    let display: Vec<&String> = lines
        .iter()
        .filter(|l| l.starts_with("operandi.graph.display"))
        .collect();
    assert_eq!(display.len(), 1, "{lines:?}");
    assert!(display[0].contains(&format!("node:{item}")), "{lines:?}");
    assert_eq!(rig.s.a.schematic.expanded.as_deref(), Some(item.as_str()));
    assert!(rig.s.a.status.ends_with("expanded"), "{}", rig.s.a.status);
    let texts: Vec<String> = rig.texts().into_iter().map(|(t, _)| t).collect();
    assert!(
        texts.iter().any(|t| t == "pos.X"),
        "its rows show: {texts:?}"
    );
    // Expanding the piece shrinks the item, and the status says so.
    let at = rig.middle_of(&piece);
    rig.double_click(at);
    assert_eq!(rig.s.a.schematic.expanded.as_deref(), Some(piece.as_str()));
    assert!(
        rig.s.a.status.contains("shrinks back"),
        "{}",
        rig.s.a.status
    );
    // Double-clicking it again shrinks it; nothing is an undo step.
    let steps = rig.s.a.editor.history.undo.len();
    rig.s.a.execute(&format!(
        "operandi.graph.display node:{piece} display:toggle"
    ));
    assert_eq!(rig.s.a.schematic.expanded, None);
    assert_eq!(rig.s.a.editor.history.undo.len(), steps);
}

#[test]
fn ng76a_shift_double_click_only_selects_and_an_expanded_page_has_nothing_to_expand() {
    let mut rig = Rig::compact();
    let item = rig.item(0);
    let at = rig.middle_of(&item);
    rig.mods = Modifiers::SHIFT;
    let lines = rig.double_click(at);
    assert!(
        lines
            .iter()
            .all(|l| !l.starts_with("operandi.graph.display")),
        "{lines:?}"
    );
    assert_eq!(rig.s.a.schematic.expanded, None);
    rig.mods = Modifiers::NONE;
    rig.s.a.execute("operandi.graph.display display:expanded");
    assert!(!rig.s.a.ui_preferences.graph_compact);
    rig.frame(vec![]);
    let corner = rig.node_screen(&item).expect("its node");
    let lines = rig.double_click(corner + vec2(80., 8.));
    assert!(
        lines
            .iter()
            .all(|l| !l.starts_with("operandi.graph.display")),
        "{lines:?}"
    );
}

#[test]
fn ng76a_moving_the_expanded_node_saves_where_its_compact_node_goes() {
    let mut rig = Rig::compact();
    let item = rig.item(0);
    let at = rig.middle_of(&item);
    rig.double_click(at);
    let page = rig.s.a.schematic.page.expect("a page");
    let before = rig.s.a.schematic_page(page).positions[&item];
    // Drag the expanded node by its title row 40 to the right.
    let label = rig.label_of(&item);
    let title = rig
        .texts()
        .into_iter()
        .find(|(t, _)| *t == label)
        .expect("its title")
        .1
        .center();
    let to = title + vec2(40., 0.);
    let mut lines = vec![];
    for events in [
        vec![Event::PointerMoved(title)],
        vec![button(title, LEFT, true, Modifiers::NONE)],
        vec![Event::PointerMoved(title + vec2(FIRST_STEP, 0.))],
        vec![Event::PointerMoved(to)],
        vec![button(to, LEFT, false, Modifiers::NONE)],
        vec![],
    ] {
        lines.extend(rig.frame(events).1);
    }
    let place = lines
        .iter()
        .find(|l| l.starts_with("operandi.rig.schematicPlace"))
        .unwrap_or_else(|| panic!("a place line in {lines:?}"));
    assert!(
        place.ends_with(&format!("{item}@{}/{}", before[0] + 40., before[1])),
        "the compact corner moves with it: {place}"
    );
}

#[test]
fn ng78_hovering_a_compact_node_fans_its_ports_and_a_fan_dot_draws_a_wire() {
    let mut rig = Rig::compact();
    let (item, piece) = (rig.item(0), rig.piece_key());
    let at = rig.middle_of(&item);
    rig.hover(at);
    // The item's output pos.X, wired to the piece's A, is in its fan.
    let from = rig.fan_dot("pos.X", true);
    let first = from + vec2(FIRST_STEP, 0.);
    for events in [
        vec![Event::PointerMoved(from)],
        vec![button(from, LEFT, true, Modifiers::NONE)],
        vec![Event::PointerMoved(first)],
        vec![],
    ] {
        rig.frame(events);
    }
    // While the wire is drawn, the piece fans the inputs that take it.
    let to = rig.fan_dot("B", false);
    let mut lines = vec![];
    for events in [
        vec![Event::PointerMoved(to)],
        vec![button(to, LEFT, false, Modifiers::NONE)],
        vec![],
    ] {
        lines.extend(rig.frame(events).1);
    }
    let id = piece.trim_start_matches("piece:");
    assert!(
        lines
            .iter()
            .any(|l| l.contains(&format!("piece:{id}")) && l.contains("B=")),
        "wired into B: {lines:?} ({})",
        rig.s.a.status
    );
    let _ = item;
}

#[test]
fn ng44_the_flow_is_a_preference_and_its_command_says_which_way() {
    let mut rig = Rig::compact();
    rig.s.a.execute("operandi.graph.orientation value:vertical");
    assert!(rig.s.a.ui_preferences.rig_vertical);
    assert_eq!(rig.s.a.status, "Schematic flow: top to bottom");
    rig.s.a.execute("operandi.graph.orientation value:toggle");
    assert!(!rig.s.a.ui_preferences.rig_vertical);
    rig.s.a.execute("operandi.graph.orientation value:sideways");
    assert!(
        !rig.s.a.ui_preferences.rig_vertical,
        "refused: {}",
        rig.s.a.status
    );
}

#[test]
fn schematic_flow_buttons_turn_the_connected_layout() {
    let mut rig = Rig::compact();
    let before = rig.s.a.editor.scene.animation.rig.clone();
    let undo_steps = rig.s.a.editor.history.undo.len();
    let (source, target) = (rig.item(0), rig.piece_key());
    let separation = |rig: &mut Rig| rig.middle_of(&target) - rig.middle_of(&source);
    let horizontal = separation(&mut rig);
    assert!(horizontal.x > horizontal.y.abs(), "{horizontal:?}");

    for (arrow, value) in [("↓", "vertical"), ("→", "horizontal")] {
        let at = rig
            .texts()
            .into_iter()
            .find(|(t, _)| t == arrow)
            .expect("flow button")
            .1
            .center();
        rig.frame(vec![Event::PointerMoved(at)]);
        rig.frame(vec![button(at, LEFT, true, Modifiers::NONE)]);
        let (_, lines) = rig.frame(vec![button(at, LEFT, false, Modifiers::NONE)]);
        assert!(lines.contains(&format!("operandi.graph.orientation value:{value}")));

        let delta = separation(&mut rig);
        if value == "vertical" {
            assert!(
                delta.y > delta.x.abs(),
                "Expected downward flow, got {delta:?}"
            );
            // The switch turned the stored layout, in one undo step.
            assert_eq!(rig.s.a.editor.history.undo.len(), undo_steps + 1);
        } else {
            // Turning twice gives the layout back (NG-44).
            assert_eq!(delta, horizontal);
            assert_eq!(rig.s.a.editor.scene.animation.rig, before);
            assert_eq!(rig.s.a.editor.history.undo.len(), undo_steps + 2);
        }
    }
}

#[test]
fn schematic_flow_switch_turns_positions_and_drags_stay_as_drawn() {
    let mut rig = Rig::compact();
    let piece = rig.piece_key();
    let page = rig.s.a.schematic.page.expect("a page");
    let before = rig.s.a.schematic_page(page).positions[&piece];
    rig.s.a.execute("operandi.graph.orientation value:vertical");
    let turned = rig.s.a.schematic_page(page).positions[&piece];
    assert_eq!(turned, [before[1], before[0]]);
    let from = rig.middle_of(&piece);
    let to = from + vec2(40., 0.);
    for events in [
        vec![Event::PointerMoved(from)],
        vec![button(from, LEFT, true, Modifiers::NONE)],
        vec![Event::PointerMoved(from + vec2(FIRST_STEP, 0.))],
        vec![Event::PointerMoved(to)],
        vec![button(to, LEFT, false, Modifiers::NONE)],
        vec![],
    ] {
        rig.frame(events);
    }
    assert_eq!(rig.middle_of(&piece), to);
    assert_eq!(
        rig.s.a.schematic_page(page).positions[&piece],
        [turned[0] + 40., turned[1]]
    );
}
