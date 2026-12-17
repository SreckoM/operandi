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

impl Rig {
    /// A primary drag from `from` to `to` with `mods` held throughout.
    fn drag_with(&mut self, from: Pos2, to: Pos2, mods: Modifiers) -> Vec<String> {
        self.mods = mods;
        let mut lines = vec![];
        for events in [
            vec![Event::PointerMoved(from)],
            vec![button(from, LEFT, true, mods)],
            vec![Event::PointerMoved(from + (to - from) * 0.3)],
            vec![Event::PointerMoved(to)],
            vec![button(to, LEFT, false, mods)],
            vec![],
        ] {
            lines.extend(self.frame(events).1);
        }
        self.mods = Modifiers::NONE;
        lines
    }
}

#[test]
fn ng218_cmd_drag_takes_a_node_into_a_frame_and_back_out() {
    let mut rig = Rig::new();
    let (a, piece, c) = (rig.item(0), rig.piece_key(), rig.item(2));
    rig.group(&[a.clone(), piece.clone()]);
    rig.s.a.schematic.selected_nodes.clear();
    let members = |rig: &Rig| {
        rig.s.a.editor.scene.animation.rig.graph_groups[0]
            .members
            .clone()
    };
    // A plain drag over the frame only moves the node.
    let frame = rig.frame_rect(&a, &piece);
    let from = rig.on_node(&c);
    let into = frame.center();
    rig.drag_with(from, into, Modifiers::NONE);
    assert!(!members(&rig).contains(&c), "a plain drag doesn't regroup");
    // A Cmd drag back over it takes it in, in one undo step with the move.
    let from = rig.on_node(&c);
    let lines = rig.drag_with(from, from + vec2(-30., 0.), Modifiers::COMMAND);
    assert!(
        lines.iter().any(|l| l.contains("operandi.graph.groupMove")),
        "{lines:?}"
    );
    assert!(members(&rig).contains(&c));
    let note = rig.s.a.schematic.note.clone().unwrap_or_default();
    assert!(note.contains("Moved into"), "{note}");
    // And Cmd-dragged far out, it leaves.
    let from = rig.on_node(&c);
    let out = pos2(rig.canvas().right() - 40., rig.canvas().bottom() - 40.);
    rig.drag_with(from, out, Modifiers::COMMAND);
    assert!(!members(&rig).contains(&c));
    rig.s
        .a
        .editor
        .dispatch(operandi_core::Command::Undo)
        .unwrap();
    assert!(members(&rig).contains(&c), "undo puts it back in one step");
}

#[test]
fn ng55_nodes_wire_across_groups_and_a_port_that_skips_scope_is_refused() {
    use crate::node_canvas::model::{PortRef, Side};
    let mut rig = Rig::new();
    let (a, piece, c) = (rig.item(0), rig.piece_key(), rig.item(2));
    rig.group(&[a.clone(), piece.clone()]);
    let g = rig.s.a.editor.scene.animation.rig.graph_groups[0].id;
    let page = rig.s.a.schematic.page.unwrap();
    let view = rig.s.a.schematic_page(page);
    let w = view
        .schematic
        .wires
        .iter()
        .find(|w| w.from == piece && w.to == c)
        .expect("piece feeds c")
        .clone();
    let member_out = PortRef::new(piece.clone(), w.from_port.clone(), Side::Output);
    let c_in = PortRef::new(c.clone(), w.to_port.clone(), Side::Input);
    // Straight from the member to c, outside: the ordinary rig wire; the
    // group edge it crosses shows a port for it (Sylvain, 2026-12-16).
    assert!(
        rig.s
            .a
            .schematic_group_wire(page, &view, &member_out, &c_in)
            .is_none()
    );
    // From the group's output port, outside, to a member: refused.
    let port = format!("out:{piece}|{}", w.from_port);
    let outside = PortRef::new(format!("group:{g}"), port, Side::Output);
    let a_in = PortRef::new(a.clone(), "pos.Y", Side::Input);
    let err = rig
        .s
        .a
        .schematic_group_wire(page, &view, &outside, &a_in)
        .expect("groups are involved")
        .unwrap_err();
    assert!(err.contains("through the group's ports"), "{err}");
    // From the group's output port, outside, to c: the rig wire.
    let port = format!("out:{piece}|{}", w.from_port);
    let group_out = PortRef::new(format!("group:{g}"), port, Side::Output);
    let lines = rig
        .s
        .a
        .schematic_group_wire(page, &view, &group_out, &c_in)
        .expect("a group port")
        .expect("allowed");
    assert!(
        lines.iter().any(|l| l.starts_with("operandi.rig.")),
        "{lines:?}"
    );
    // From the input slot, inside, to a member's input: a new port.
    let slot = PortRef::new(format!("group:{g}"), "in:+", Side::Output);
    let a_in = PortRef::new(a.clone(), "pos.Y", Side::Input);
    let lines = rig
        .s
        .a
        .schematic_group_wire(page, &view, &slot, &a_in)
        .expect("a slot")
        .expect("allowed");
    assert_eq!(
        lines,
        [format!(
            "operandi.graph.groupPortAdd group:{g} side:input feeds:{{{a}|pos.Y}}"
        )]
    );
    rig.s.a.schematic_run(lines);
    let ports = &rig.s.a.editor.scene.animation.rig.graph_groups[0].ports;
    assert_eq!(ports.len(), 1);
    assert_eq!(ports[0].feeds, [format!("{a}|pos.Y")]);
}

#[test]
fn ng217_a_selected_groups_box_lists_its_ports_and_removes_one() {
    let mut rig = Rig::new();
    let (a, piece) = (rig.item(0), rig.piece_key());
    rig.group(&[a.clone(), piece.clone()]);
    let g = rig.s.a.editor.scene.animation.rig.graph_groups[0].id;
    rig.s.a.schematic_run(vec![format!(
        "operandi.graph.groupPortAdd group:{g} name:Spare feeds:{{{a}|pos.Z}}"
    )]);
    rig.s.a.schematic.selected_nodes = [format!("group:{g}")].into_iter().collect();
    rig.frame(vec![]);
    assert!(rig.drawn("Inputs").is_some() && rig.drawn("Outputs").is_some());
    assert!(rig.drawn("Spare").is_some(), "the kept port is listed");
    // The first ✕ is the input's (inputs come first).
    let x = rig
        .texts()
        .into_iter()
        .filter(|(t, _)| t == "✕")
        .map(|(_, r)| r.center())
        .min_by(|p, q| p.y.total_cmp(&q.y))
        .expect("a ✕");
    for events in [
        vec![Event::PointerMoved(x)],
        vec![button(x, LEFT, true, Modifiers::NONE)],
        vec![button(x, LEFT, false, Modifiers::NONE)],
        vec![],
    ] {
        rig.frame(events);
    }
    assert!(
        rig.s.a.editor.scene.animation.rig.graph_groups[0]
            .ports
            .is_empty()
    );
    let note = rig.s.a.schematic.note.clone().unwrap_or_default();
    assert!(note.contains("Removed the port"), "{note}");
}

#[test]
fn ng56_an_unwired_group_input_shows_the_value_its_members_share() {
    let mut rig = Rig::new();
    let (a, piece, c) = (rig.item(0), rig.piece_key(), rig.item(2));
    rig.group(&[a.clone(), piece.clone()]);
    let port = |feeds: &str| operandi_core::rigging::graph_groups::PortView {
        input: true,
        feeds: feeds.split(',').map(str::to_owned).collect(),
        ..Default::default()
    };
    let id = |k: &str| k.trim_start_matches("item:").to_owned();
    rig.s.a.schematic_run(vec![format!(
        "operandi.channel.setValues channels:{}:pos.Z,{}:pos.Z values:2,2",
        id(&a),
        id(&c)
    )]);
    let scene = &rig.s.a.editor.scene;
    let both = port(&format!("{a}|pos.Z,{c}|pos.Z"));
    assert_eq!(
        super::schematic_group_props::shared_value(scene, &both),
        (Some(2.), false)
    );
    rig.s.a.schematic_run(vec![format!(
        "operandi.channel.setValues channels:{}:pos.Z values:3",
        id(&c)
    )]);
    let scene = &rig.s.a.editor.scene;
    assert!(
        super::schematic_group_props::shared_value(scene, &both).1,
        "mixed"
    );
}

#[test]
fn ng127a_the_title_mark_closes_a_group_and_the_closed_mark_opens_it() {
    let mut rig = Rig::new();
    let (a, piece) = (rig.item(0), rig.piece_key());
    rig.group(&[a.clone(), piece.clone()]);
    rig.on_title(&a, &piece);
    let close = rig.drawn("▾").expect("an open frame's ▾");
    rig.click_at(close);
    let closed = |rig: &Rig| {
        !rig.s.a.editor.scene.animation.rig.graph_groups[0]
            .closed
            .is_empty()
    };
    assert!(closed(&rig));
    // Past the double-click time (each frame is about 1/60 s), so the
    // next click isn't a double-click.
    for _ in 0..30 {
        rig.frame(vec![]);
    }
    let open = rig.drawn("▸").expect("a closed group's ▸");
    rig.click_at(open);
    assert!(!closed(&rig));
}

#[test]
fn ng127c_a_frames_ports_sit_in_banks_with_in_and_out_buttons_under_it() {
    let mut rig = Rig::new();
    let (a, piece) = (rig.item(0), rig.piece_key());
    rig.group(&[a.clone(), piece.clone()]);
    let frame = rig.frame_rect(&a, &piece);
    // The piece feeds an item outside: an output port, named inside the
    // frame, in its right-hand bank.
    let g = rig.s.a.editor.scene.animation.rig.graph_groups[0].id;
    let out = rig.s.a.editor.scene.animation.rig.pieces[0].id;
    let lines = vec![format!(
        "operandi.graph.groupPortSet group:{g} port:{{piece:{out}|out}} name:Lift"
    )];
    rig.s.a.schematic_run(lines);
    let name = "Lift".to_owned();
    let at = rig.drawn(&name).expect("the port's name is drawn");
    assert!(frame.contains(at), "{at:?} inside {frame:?}");
    assert!(at.x > frame.center().x, "in the downstream bank");
    // The bank is a darker column on the frame's right edge.
    let (shapes, _) = rig.frame(vec![]);
    let bank = shapes.iter().any(|s| match s {
        Shape::Rect(r) => {
            (r.rect.right() - frame.right()).abs() < 1.
                && r.rect.width() < frame.width() / 2.
                && r.rect.contains(at)
        }
        _ => false,
    });
    assert!(bank, "a bank behind the name");
    // An open group has no IN / OUT buttons: its banks take the drops.
    // (Expanded nodes have their own, inside the frame.)
    let under = rig.texts().into_iter().any(|(t, r)| {
        (t == "IN" || t == "OUT")
            && r.center().y > frame.bottom()
            && frame.x_range().contains(r.center().x)
    });
    assert!(!under, "no IN / OUT under an open frame");
}

/// The bank name `text`'s middle, checked to be inside the frame.
fn bank_name(rig: &mut Rig, text: &str) -> Pos2 {
    rig.drawn(text)
        .unwrap_or_else(|| panic!("{text} is drawn: {:?}", rig.texts()))
}

#[test]
fn ng127e_a_double_click_on_a_bank_name_types_a_new_one() {
    let mut rig = Rig::new();
    let (a, piece) = (rig.item(0), rig.piece_key());
    rig.group(&[a.clone(), piece.clone()]);
    let g = rig.s.a.editor.scene.animation.rig.graph_groups[0].id;
    let out = rig.s.a.editor.scene.animation.rig.pieces[0].id;
    rig.s.a.schematic_run(vec![format!(
        "operandi.graph.groupPortSet group:{g} port:{{piece:{out}|out}} name:Lift"
    )]);
    let at = bank_name(&mut rig, "Lift");
    rig.double_click(at);
    let typing = rig.s.a.schematic.bank_typing.clone().expect("typing");
    assert_eq!(typing.text, "Lift");
    rig.s.a.schematic.bank_typing.as_mut().unwrap().text = "Raise".into();
    let (_, lines) = rig.frame(vec![key(Key::Enter)]);
    let (_, more) = rig.frame(vec![]);
    let all: Vec<String> = lines.into_iter().chain(more).collect();
    assert!(
        all.iter()
            .any(|l| l.contains("groupPortSet") && l.contains("Raise")),
        "{all:?}"
    );
    assert!(rig.s.a.schematic.bank_typing.is_none());
    assert!(rig.drawn("Raise").is_some());
    // Typing over the name: the field takes the name's row and size, and
    // the canvas doesn't draw the name under it.
    let at = bank_name(&mut rig, "Raise");
    rig.double_click(at);
    let t = rig.s.a.schematic.bank_typing.clone().expect("typing");
    assert!(t.row.contains(at) && (t.centre.y - at.y).abs() < 2.);
    // Emptied, then left: back to the default name (nothing is wired
    // from outside to this output, so the member it carries).
    rig.s.a.schematic.bank_typing.as_mut().unwrap().text.clear();
    let (_, lines) = rig.frame(vec![key(Key::Enter)]);
    assert!(
        lines
            .iter()
            .any(|l| l.contains("groupPortSet") && l.ends_with("name:\"\"")),
        "{lines:?}"
    );
    let ports = &rig.s.a.editor.scene.animation.rig.graph_groups[0].ports;
    assert!(ports[0].name.is_empty());
}

#[test]
fn ng127e_a_wire_let_go_on_a_bank_makes_a_port_wired_to_it() {
    use crate::node_canvas::model::{PortRef, Side};
    let mut rig = Rig::new();
    let (a, piece, c) = (rig.item(0), rig.piece_key(), rig.item(2));
    rig.group(&[a.clone(), piece.clone()]);
    let g = rig.s.a.editor.scene.animation.rig.graph_groups[0].id;
    let page = rig.s.a.schematic.page.unwrap();
    let view = rig.s.a.schematic_page(page);
    // A member's input on the input bank: an input port feeding it.
    let a_in = PortRef::new(a.clone(), "pos.Y", Side::Input);
    let lines = rig
        .s
        .a
        .schematic_bank_drop(page, &view, (&a_in, g, true))
        .expect("allowed");
    assert_eq!(
        lines,
        [format!(
            "operandi.graph.groupPortAdd group:{g} side:input feeds:{{{a}|pos.Y}}"
        )]
    );
    // On the output bank it's refused with the bank to use.
    let err = rig
        .s
        .a
        .schematic_bank_drop(page, &view, (&a_in, g, false))
        .unwrap_err();
    assert!(err.contains("input bank"), "{err}");
    // An outside input on the output bank: an output port that will feed
    // it, nothing inside feeding it yet.
    let c_in = PortRef::new(c.clone(), "pos.X", Side::Input);
    let lines = rig
        .s
        .a
        .schematic_bank_drop(page, &view, (&c_in, g, false))
        .expect("allowed");
    assert_eq!(
        lines,
        [format!(
            "operandi.graph.groupPortAdd group:{g} side:output targets:{{{c}|pos.X}}"
        )]
    );
    rig.s.a.schematic_run(lines);
    let ports = &rig.s.a.editor.scene.animation.rig.graph_groups[0].ports;
    assert_eq!(ports[0].targets, [format!("{c}|pos.X")]);
    assert!(ports[0].source.is_none());
}

/// The group's worked-out output port for the piece's wire to `c`, and
/// the rig wire's source and target.
fn piece_port(rig: &mut Rig) -> (u64, String, String, String) {
    let (piece, c) = (rig.piece_key(), rig.item(2));
    let g = rig.s.a.editor.scene.animation.rig.graph_groups[0].id;
    let page = rig.s.a.schematic.page.unwrap();
    let view = rig.s.a.schematic_page(page);
    let w = view
        .schematic
        .wires
        .iter()
        .find(|w| w.from == piece && w.to == c)
        .expect("piece feeds c")
        .clone();
    let source = format!("{piece}|{}", w.from_port);
    (g, source.clone(), format!("{c}|{}", w.to_port), source)
}

#[test]
fn ng127e_a_cut_beside_a_group_port_keeps_the_port_with_its_other_side() {
    use super::schematic_group_cuts::cut_plan;
    use crate::node_canvas::model::{PortRef, Side};
    use operandi_core::rigging::graph_groups;
    for outside in [true, false] {
        let mut rig = Rig::new();
        let (a, piece) = (rig.item(0), rig.piece_key());
        rig.group(&[a.clone(), piece.clone()]);
        let (g, source, target, key) = piece_port(&mut rig);
        let page = rig.s.a.schematic.page.unwrap();
        let view = rig.s.a.schematic_page(page);
        let scene = rig.s.a.editor.scene.clone();
        let ports = |id: u64| Some(graph_groups::ports(&scene, &view.schematic, id));
        let name = format!("out:{key}");
        let (sp, tp) = (
            source.split_once('|').unwrap(),
            target.split_once('|').unwrap(),
        );
        let (from, to) = if outside {
            (
                PortRef::new(format!("group:{g}"), name, Side::Output),
                PortRef::new(tp.0, tp.1, Side::Input),
            )
        } else {
            (
                PortRef::new(sp.0, sp.1, Side::Output),
                PortRef::new(format!("group:{g}"), name, Side::Input),
            )
        };
        let lines = cut_plan(&view.schematic, &ports, (&from, &to), (&source, &target));
        assert!(!lines.is_empty());
        rig.s.a.schematic_run(lines);
        let model = rig.s.a.schematic_page(page).schematic;
        assert!(
            !model
                .wires
                .iter()
                .any(|w| format!("{}|{}", w.from, w.from_port) == source),
            "the rig wire is gone"
        );
        let kept = &rig.s.a.editor.scene.animation.rig.graph_groups[0].ports;
        assert_eq!(kept.len(), 1, "the port stays");
        if outside {
            assert_eq!(kept[0].source.as_deref(), Some(source.as_str()));
            assert!(kept[0].targets.is_empty());
        } else {
            assert!(kept[0].source.is_none());
            assert_eq!(kept[0].targets, std::slice::from_ref(&target));
        }
    }
}

#[test]
fn ng127e_no_line_is_drawn_under_a_bank_name() {
    let mut rig = Rig::new();
    let (a, piece) = (rig.item(0), rig.piece_key());
    rig.group(&[a.clone(), piece.clone()]);
    let g = rig.s.a.editor.scene.animation.rig.graph_groups[0].id;
    let out = rig.s.a.editor.scene.animation.rig.pieces[0].id;
    rig.s.a.schematic_run(vec![format!(
        "operandi.graph.groupPortSet group:{g} port:{{piece:{out}|out}} name:Lift"
    )]);
    let at = bank_name(&mut rig, "Lift");
    let (shapes, _) = rig.frame(vec![]);
    let crosses = |pts: &[Pos2]| {
        pts.windows(2).any(|w| {
            let (lo, hi) = (w[0].x.min(w[1].x), w[0].x.max(w[1].x));
            lo < at.x && at.x < hi && (w[0].y - at.y).abs() < 3. && (w[1].y - at.y).abs() < 3.
        })
    };
    let under = shapes.iter().any(|s| match s {
        Shape::Path(p) => crosses(&p.points),
        Shape::LineSegment { points, .. } => crosses(points),
        _ => false,
    });
    assert!(!under, "a wire runs under the name at {at:?}");
}

#[test]
fn ng216_the_go_in_mark_shows_only_the_groups_nodes_and_going_out_brings_the_rest_back() {
    let mut rig = Rig::new();
    let (a, piece, b) = (rig.item(0), rig.piece_key(), rig.item(2));
    rig.group(&[a.clone(), piece.clone()]);
    let id = rig.s.a.editor.scene.animation.rig.graph_groups[0].id;
    let name = rig.s.a.editor.scene.animation.rig.graph_groups[0]
        .name
        .clone();
    let outside = rig.label_of(&b);
    assert!(rig.drawn(&outside).is_some(), "{b} on the page");
    rig.on_title(&a, &piece);
    let close = rig.drawn("▾").expect("an open frame's ▾");
    let zoom = rig.s.a.schematic.transform.expect("drawn").zoom;
    // The go-in mark sits left of the ▾, one title band's height along.
    rig.click_at(close - vec2(22. * zoom, 0.));
    assert_eq!(rig.s.a.schematic.inside, Some(id), "gone in");
    for _ in 0..3 {
        rig.frame(vec![]);
    }
    assert!(rig.drawn(&outside).is_none(), "{b} is outside the group");
    let la = rig.label_of(&a);
    assert!(rig.drawn(&la).is_some(), "{a} is inside");
    assert!(rig.drawn("▾").is_none(), "no title band of its own inside");
    let path = rig.s.a.schematic_path();
    let labels: Vec<&str> = path.0.iter().map(|c| c.label.as_str()).collect();
    assert_eq!(labels, ["Scene", name.as_str()], "the breadcrumb");
    // The go-out key's command comes back to the top of the level.
    rig.s.a.schematic_level_up();
    assert_eq!(rig.s.a.schematic.inside, None);
    rig.frame(vec![]);
    assert!(rig.drawn(&outside).is_some(), "{b} back");
    // And openLevel goes straight in.
    rig.s
        .a
        .schematic_open_level_command(&format!("level:group:{id}"));
    assert_eq!(rig.s.a.schematic.inside, Some(id));
}
