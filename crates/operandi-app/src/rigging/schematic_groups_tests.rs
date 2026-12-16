//! Groups on the rig Schematic, driven through the real panel (node graph
//! plan 1.3, #1385; NG-53..59, NG-127a, NG-215).
use super::schematic_canvas_tests::{Rig, button, key};
use eframe::egui::epaint::Shape;
use eframe::egui::{Event, Key, Modifiers, PointerButton, Pos2, pos2, vec2};

const LEFT: PointerButton = PointerButton::Primary;
const RIGHT: PointerButton = PointerButton::Secondary;

impl Rig {
    /// Picks nodes the way a click or box select would, then presses
    /// Cmd+G with the pointer over the canvas.
    fn group(&mut self, keys: &[String]) -> Vec<String> {
        self.s.a.schematic.selected_nodes = keys.iter().cloned().collect();
        let over = self.canvas().center();
        self.frame(vec![Event::PointerMoved(over)]);
        self.mods = Modifiers::COMMAND;
        let (_, lines) = self.frame(vec![key(Key::G)]);
        self.mods = Modifiers::NONE;
        self.frame(vec![]);
        lines
    }

    /// A point on a group frame's title band (only that picks a frame;
    /// its inside is canvas). Pans the view down first when the band is
    /// above the canvas.
    fn on_title(&mut self, a: &str, b: &str) -> Pos2 {
        let frame = self.frame_rect(a, b);
        let top = self.canvas().top();
        if frame.min.y < top + 4. {
            let from = self.canvas().left_bottom() + vec2(10., -10.);
            let to = from + vec2(0., top - frame.min.y + 40.);
            for events in [
                vec![Event::PointerMoved(from)],
                vec![button(from, RIGHT, true, Modifiers::NONE)],
                vec![Event::PointerMoved(from + vec2(0., 10.))],
                vec![Event::PointerMoved(to)],
                vec![button(to, RIGHT, false, Modifiers::NONE)],
                vec![],
            ] {
                self.frame(events);
            }
        }
        let frame = self.frame_rect(a, b);
        pos2(frame.center().x, frame.min.y + 6.)
    }

    /// A point inside a frame, below its members: canvas, not the frame.
    fn in_frame(&mut self, a: &str, b: &str) -> Pos2 {
        let frame = self.frame_rect(a, b);
        pos2(frame.center().x, frame.max.y - 4.)
    }

    /// The smallest drawn rectangle holding both nodes' names.
    fn frame_rect(&mut self, a: &str, b: &str) -> eframe::egui::Rect {
        let (la, lb) = (self.label_of(a), self.label_of(b));
        let (pa, pb) = (self.drawn(&la).expect(a), self.drawn(&lb).expect(b));
        let (shapes, _) = self.frame(vec![]);
        shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Rect(r) if r.rect.contains(pa) && r.rect.contains(pb) => Some(r.rect),
                _ => None,
            })
            .min_by(|x, y| x.area().total_cmp(&y.area()))
            .expect("the frame")
    }

    fn drawn(&mut self, text: &str) -> Option<Pos2> {
        self.texts()
            .into_iter()
            .find(|(t, _)| t == text)
            .map(|(_, r)| r.center())
    }
}

#[test]
fn ng215_cmd_g_groups_the_picked_nodes_and_draws_their_frame() {
    let mut rig = Rig::new();
    let (a, piece) = (rig.item(0), rig.piece_key());
    let lines = rig.group(&[a.clone(), piece.clone()]);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(
        lines[0].starts_with("operandi.graph.group nodes:"),
        "{lines:?}"
    );
    let g = &rig.s.a.editor.scene.animation.rig.graph_groups;
    assert_eq!(g.len(), 1);
    assert!(g[0].members.contains(&a) && g[0].members.contains(&piece));
    assert!(rig.drawn("Group").is_some(), "the frame's title is drawn");
    // Members are still drawn inside the open frame.
    let label = rig.label_of(&a);
    assert!(rig.drawn(&label).is_some());
}

#[test]
fn ng215_cmd_g_with_one_node_says_why_and_changes_nothing() {
    let mut rig = Rig::new();
    let a = rig.item(0);
    let lines = rig.group(&[a]);
    assert!(lines.is_empty(), "{lines:?}");
    assert!(rig.s.a.editor.scene.animation.rig.graph_groups.is_empty());
    assert!(rig.s.a.status.contains("two or more"), "{}", rig.s.a.status);
}

#[test]
fn ng127a_double_click_closes_a_group_into_one_node_and_opens_it_again() {
    let mut rig = Rig::new();
    let (a, piece) = (rig.item(0), rig.piece_key());
    rig.group(&[a.clone(), piece.clone()]);
    let label = rig.label_of(&a);
    let at = rig.on_title(&a, &piece);
    let lines = rig.double_click(at);
    assert!(
        lines.iter().any(|l| l.contains("operandi.graph.groupOpen")),
        "{lines:?}"
    );
    let ws = rig.s.a.editor.scene.animation.rig.workspaces[0].id;
    assert_eq!(
        rig.s.a.editor.scene.animation.rig.graph_groups[0].closed,
        [ws]
    );
    assert!(
        rig.drawn(&label).is_none(),
        "a closed group hides its members"
    );
    let node = rig.drawn("Group").expect("the closed group's node");
    rig.double_click(node);
    assert!(
        rig.s.a.editor.scene.animation.rig.graph_groups[0]
            .closed
            .is_empty()
    );
    assert!(rig.drawn(&label).is_some());
}

#[test]
fn ng215_dragging_a_frame_moves_its_members() {
    let mut rig = Rig::new();
    let (a, piece) = (rig.item(0), rig.piece_key());
    rig.group(&[a.clone(), piece.clone()]);
    rig.s.a.schematic.selected_nodes.clear();
    let from = rig.on_title(&a, &piece);
    let before = rig.node_screen(&a).expect("a");
    let to = from + vec2(60., 40.);
    for events in [
        vec![Event::PointerMoved(from)],
        vec![button(from, LEFT, true, Modifiers::NONE)],
        vec![Event::PointerMoved(from + vec2(20., 10.))],
        vec![Event::PointerMoved(to)],
        vec![button(to, LEFT, false, Modifiers::NONE)],
        vec![],
    ] {
        rig.frame(events);
    }
    let after = rig.node_screen(&a).expect("a");
    assert!(
        (after - before - vec2(60., 40.)).length() < 1.5,
        "{before:?} -> {after:?}"
    );
}

#[test]
fn a_click_inside_a_frame_is_canvas_not_the_group() {
    let mut rig = Rig::new();
    let (a, piece) = (rig.item(0), rig.piece_key());
    rig.group(&[a.clone(), piece.clone()]);
    rig.s.a.schematic.selected_nodes.clear();
    let at = rig.in_frame(&a, &piece);
    let lines = rig.double_click(at);
    assert!(!lines.iter().any(|l| l.contains("groupOpen")), "{lines:?}");
    assert!(
        rig.s.a.editor.scene.animation.rig.graph_groups[0]
            .closed
            .is_empty()
    );
    assert!(rig.s.a.schematic.selected_nodes.is_empty());
}
