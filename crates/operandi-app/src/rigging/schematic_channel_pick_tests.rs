//! The channel menu on an item node's "+" (node graph plan 2.2b, #1394;
//! NG-178, NG-178a, NG-179).
use super::schematic_canvas_tests::{Rig, button, key};
use super::schematic_channel_pick::{ChannelPick, pick_line, pick_rows};
use eframe::egui::{Key, Modifiers, PointerButton, Pos2};
use operandi_core::nodes::graph_model::PortType;

/// A "+" button's centre is this far from its word: the 4-point gap and
/// the 7-point radius (`paint_fan::paint_button`).
const WORD_TO_BUTTON: f32 = 11.;

fn menu(rig: &Rig, item: u64, input: bool) -> ChannelPick {
    let _ = rig;
    ChannelPick {
        item,
        input,
        line: None,
        wire: None,
        taken: vec![],
        matrix: false,
        at: Pos2::ZERO,
        search: String::new(),
        held: false,
    }
}

impl Rig {
    /// The "+" button on one side of a compact node, from its word: OUT
    /// sits left of its button, IN right of it (Sylvain, 2026-12-15).
    fn plus_dot(&mut self, node: &str, output: bool) -> Pos2 {
        let middle = self.middle_of(node);
        self.hover(middle);
        let word = if output { "OUT" } else { "IN" };
        let texts = self.texts();
        let (_, r) = texts
            .iter()
            .find(|(t, _)| t == word)
            .unwrap_or_else(|| panic!("no {word} on {node}: {texts:?}"));
        if output {
            Pos2::new(r.right() + WORD_TO_BUTTON, r.center().y)
        } else {
            Pos2::new(r.left() - WORD_TO_BUTTON, r.center().y)
        }
    }

    fn click_plus(&mut self, p: Pos2) -> Vec<String> {
        let mut lines = vec![];
        for events in [
            vec![eframe::egui::Event::PointerMoved(p)],
            vec![button(p, PointerButton::Primary, true, Modifiers::NONE)],
            vec![button(p, PointerButton::Primary, false, Modifiers::NONE)],
            vec![],
        ] {
            lines.extend(self.frame(events).1);
        }
        lines
    }
}

#[test]
fn ng178_the_menu_offers_the_channels_not_on_that_side_and_filters_by_search() {
    let rig = Rig::new();
    let item = rig.s.ids[0];
    let scene = &rig.s.a.editor.scene;
    let mut pick = menu(&rig, item, false);
    pick.taken = vec!["pos.X".into()];
    let names: Vec<String> = pick_rows(scene, &pick)
        .into_iter()
        .map(|r| r.name)
        .collect();
    assert!(names.iter().any(|n| n == "pos.Y"), "{names:?}");
    let taken = pick_rows(scene, &pick)
        .into_iter()
        .find(|r| r.name == "pos.X")
        .expect("listed greyed");
    assert!(taken.refused.is_some(), "already on that side");
    pick.search = "ROT".into();
    let names: Vec<String> = pick_rows(scene, &pick)
        .into_iter()
        .map(|r| r.name)
        .collect();
    assert!(!names.is_empty());
    assert!(
        names.iter().all(|n| n.to_lowercase().contains("rot")),
        "{names:?}"
    );
}

#[test]
fn ng178_channels_that_don_t_fit_the_wire_are_listed_with_the_reason() {
    let rig = Rig::new();
    let scene = &rig.s.a.editor.scene;
    let mut pick = menu(&rig, rig.s.ids[0], true);
    pick.search = "pos.x".into();
    pick.wire = Some(PortType::Matrix);
    let rows = pick_rows(scene, &pick);
    let pos_x = rows.iter().find(|r| r.name == "pos.X").expect("pos.X");
    let why = pos_x.refused.as_deref().expect("a matrix wire doesn't fit");
    assert!(why.contains("doesn't fit"), "{why}");
    pick.wire = Some(PortType::Number);
    let rows = pick_rows(scene, &pick);
    assert!(rows.iter().all(|r| r.refused.is_none()), "{rows:?}");
}

#[test]
fn ng178a_a_pick_without_a_wire_maps_the_channel_on_that_side() {
    let rig = Rig::new();
    let pick = menu(&rig, 7, true);
    assert_eq!(
        pick_line(&pick, "pos.Y"),
        "operandi.graph.map node:item:7 channel:{pos.Y} as:input"
    );
    let mut wired = menu(&rig, 7, false);
    wired.line = Some("operandi.rig.linkAdd driven:3:scl.Z driver:7:{}".into());
    assert_eq!(
        pick_line(&wired, "pos.Y"),
        "operandi.rig.linkAdd driven:3:scl.Z driver:7:pos.Y"
    );
}

#[test]
fn ng178a_clicking_plus_opens_the_menu_and_enter_maps_the_first_channel() {
    let mut rig = Rig::compact();
    let item = rig.item(0);
    let at = rig.plus_dot(&item, true);
    rig.click_plus(at);
    let pick = rig.s.a.schematic.pick.clone().expect("the menu is open");
    assert!(!pick.input, "the output side's +");
    assert!(pick.line.is_none());
    let lines = rig.frame(vec![key(Key::Enter)]).1;
    assert_eq!(lines.len(), 1, "{lines:?}");
    let line = &lines[0];
    assert!(
        line.starts_with(&format!("operandi.graph.map node:{item} "))
            && line.ends_with("as:output"),
        "{line}"
    );
    assert!(rig.s.a.schematic.pick.is_none(), "the pick closes the menu");
    let ok = rig.s.a.history.log.records.back().is_some_and(|r| r.ok);
    assert!(ok, "{}", rig.s.a.status);
}

#[test]
fn ng178_esc_closes_the_menu_and_changes_nothing() {
    let mut rig = Rig::compact();
    let item = rig.item(0);
    let at = rig.plus_dot(&item, false);
    rig.click_plus(at);
    assert!(rig.s.a.schematic.pick.as_ref().is_some_and(|p| p.input));
    let lines = rig.frame(vec![key(Key::Escape)]).1;
    assert!(lines.is_empty(), "{lines:?}");
    assert!(rig.s.a.schematic.pick.is_none());
}

#[test]
fn pressing_plus_opens_the_menu_and_letting_go_on_a_row_picks_it() {
    let mut rig = Rig::compact();
    let item = rig.item(0);
    let at = rig.plus_dot(&item, true);
    rig.frame(vec![eframe::egui::Event::PointerMoved(at)]);
    rig.frame(vec![button(
        at,
        PointerButton::Primary,
        true,
        Modifiers::NONE,
    )]);
    let pick = rig.s.a.schematic.pick.clone().expect("open on the press");
    assert!(pick.held, "the button is still down");
    let first = pick_rows(&rig.s.a.editor.scene, &pick)
        .into_iter()
        .find(|r| r.refused.is_none())
        .expect("a channel to add")
        .name;
    let row = rig
        .texts()
        .into_iter()
        .find(|(t, _)| *t == first)
        .map(|(_, r)| r.center())
        .expect("its row on screen");
    rig.frame(vec![eframe::egui::Event::PointerMoved(row)]);
    assert!(rig.s.a.schematic.pick.is_some(), "still open while held");
    let lines = rig
        .frame(vec![button(
            row,
            PointerButton::Primary,
            false,
            Modifiers::NONE,
        )])
        .1;
    assert_eq!(
        lines,
        vec![format!(
            "operandi.graph.map node:{item} channel:{first} as:output"
        )]
    );
    assert!(rig.s.a.schematic.pick.is_none(), "the pick closes it");
}

#[test]
fn letting_go_of_plus_where_it_was_pressed_leaves_the_menu_open_for_a_click() {
    let mut rig = Rig::compact();
    let item = rig.item(0);
    let at = rig.plus_dot(&item, false);
    let lines = rig.click_plus(at);
    assert!(lines.is_empty(), "{lines:?}");
    let pick = rig.s.a.schematic.pick.clone().expect("still open");
    assert!(pick.input && !pick.held);
}

impl Rig {
    /// The port dot drawn beside a menu channel: the small circle on that
    /// channel's row.
    fn menu_dot(&mut self, channel: &str) -> Pos2 {
        let row = self
            .texts()
            .into_iter()
            .find(|(t, _)| t == channel)
            .map(|(_, r)| r)
            .unwrap_or_else(|| panic!("no {channel} row"));
        let (shapes, _) = self.frame(vec![]);
        shapes
            .iter()
            .find_map(|s| match s {
                eframe::egui::epaint::Shape::Circle(c)
                    if (c.center.y - row.center().y).abs() < 3. && c.radius < 7. =>
                {
                    Some(c.center)
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("no dot on the {channel} row"))
    }
}

#[test]
fn a_channel_s_dot_in_the_menu_drags_a_wire_that_links_it_to_the_port_it_is_let_go_on() {
    let mut rig = Rig::compact();
    let (item, piece) = (rig.item(0), rig.piece_key());
    let at = rig.plus_dot(&item, true);
    rig.click_plus(at);
    assert!(rig.s.a.schematic.pick.is_some(), "the OUT menu is open");
    let dot = rig.menu_dot("pos.Y");
    let step = dot + eframe::egui::vec2(20., 0.);
    for events in [
        vec![eframe::egui::Event::PointerMoved(dot)],
        vec![button(dot, PointerButton::Primary, true, Modifiers::NONE)],
        vec![eframe::egui::Event::PointerMoved(step)],
        vec![],
    ] {
        rig.frame(events);
    }
    assert!(rig.s.a.schematic.menu_wire.is_some(), "a wire is drawn");
    // The piece lights up the inputs that can take it; B is one.
    let to = rig.fan_dot("B", false);
    let mut lines = vec![];
    for events in [
        vec![eframe::egui::Event::PointerMoved(to)],
        vec![button(to, PointerButton::Primary, false, Modifiers::NONE)],
        vec![],
    ] {
        lines.extend(rig.frame(events).1);
    }
    let id = piece.trim_start_matches("piece:");
    assert!(
        lines
            .iter()
            .any(|l| l.contains(&format!("piece:{id}")) && l.contains("B=") && l.contains("pos.Y")),
        "pos.Y wired into B: {lines:?} ({})",
        rig.s.a.status
    );
    assert!(rig.s.a.schematic.menu_wire.is_none());
    assert!(rig.s.a.schematic.pick.is_none(), "the menu closes");
}

#[test]
fn ng188_a_menu_wire_let_go_on_empty_background_asks_for_a_nodegraph_port() {
    let mut rig = Rig::compact();
    let item = rig.item(0);
    let at = rig.plus_dot(&item, true);
    rig.click_plus(at);
    let dot = rig.menu_dot("pos.Y");
    let empty = dot + eframe::egui::vec2(120., 140.);
    for events in [
        vec![eframe::egui::Event::PointerMoved(dot)],
        vec![button(dot, PointerButton::Primary, true, Modifiers::NONE)],
        vec![eframe::egui::Event::PointerMoved(empty)],
        vec![],
        vec![button(
            empty,
            PointerButton::Primary,
            false,
            Modifiers::NONE,
        )],
        vec![],
    ] {
        rig.frame(events);
    }
    let draft = rig
        .s
        .a
        .schematic
        .port_draft
        .clone()
        .expect("the port dialog opens");
    assert_eq!(
        (draft.from.node.0.as_str(), draft.from.port.as_str()),
        (item.as_str(), "pos.Y")
    );
    assert!(!draft.global, "local by default");
    assert!(rig.texts().iter().any(|(t, _)| t == "New nodegraph port"));
    // Global, then Enter creates it where the wire was let go.
    rig.s.a.schematic.port_draft.as_mut().unwrap().global = true;
    let lines = rig.frame(vec![key(Key::Enter)]).1;
    let add = lines
        .iter()
        .find(|l| l.starts_with("operandi.graph.ngPortAdd"))
        .unwrap_or_else(|| panic!("a port is made: {lines:?}"));
    assert!(add.contains(&format!("node:{item}")), "{add}");
    assert!(
        add.contains("pos.Y") && add.contains("scope:global"),
        "{add}"
    );
    assert!(!add.contains("refused"), "{add} ({})", rig.s.a.status);
    let ports = &rig.s.a.editor.scene.animation.rig.graph_ports;
    assert_eq!(ports.len(), 1, "{lines:?}");
    assert!(ports[0].global && ports[0].instances[0].receiving);
    // Its instance is drawn on the page, under its name (NG-127c).
    let name = ports[0].name.clone();
    rig.frame(vec![]);
    assert!(
        rig.texts().iter().any(|(t, _)| *t == name),
        "{name} on the page: {:?}",
        rig.texts()
    );
    assert!(rig.s.a.schematic.port_draft.is_none(), "the dialog closes");
}

#[test]
fn ng188_esc_closes_the_port_dialog_and_changes_nothing() {
    let mut rig = Rig::compact();
    let item = rig.item(0);
    rig.s.a.schematic.port_draft = Some(super::schematic_ng_ports::PortDraft {
        from: crate::node_canvas::model::PortRef::new(
            &item,
            "pos.Y",
            crate::node_canvas::model::Side::Output,
        ),
        at: [0., 0.],
        screen: Pos2::new(200., 200.),
        name: "Lift".into(),
        global: false,
    });
    let lines = rig.frame(vec![key(Key::Escape)]).1;
    assert!(lines.is_empty(), "{lines:?}");
    assert!(rig.s.a.schematic.port_draft.is_none());
}

#[test]
fn ng189_an_input_picks_a_port_from_the_list_and_gets_a_giving_instance() {
    let mut rig = Rig::compact();
    let (item, piece) = (rig.item(0), rig.piece_key());
    let ws = rig.s.a.editor.scene.animation.rig.workspaces[0].id;
    for line in [
        format!("operandi.graph.map node:{item} channel:pos.Y as:output"),
        format!(
            "operandi.graph.ngPortAdd workspace:{ws} node:{item} channel:pos.Y name:Lift at:400/40"
        ),
    ] {
        rig.s.a.execute(&line);
    }
    let id = rig.s.a.editor.scene.animation.rig.graph_ports[0].id;
    rig.s.a.schematic.port_choice = Some(super::schematic_ng_ports::PortChoice {
        to: crate::node_canvas::model::PortRef::new(
            &piece,
            "B",
            crate::node_canvas::model::Side::Input,
        ),
        at: [420., 200.],
        screen: Pos2::new(300., 300.),
        search: String::new(),
    });
    rig.frame(vec![]);
    let row = rig
        .texts()
        .into_iter()
        .filter(|(t, _)| t == "Lift")
        .map(|(_, r)| r.center())
        .next_back()
        .expect("Lift in the list");
    let mut lines = vec![];
    for events in [
        vec![eframe::egui::Event::PointerMoved(row)],
        vec![button(row, PointerButton::Primary, true, Modifiers::NONE)],
        vec![button(row, PointerButton::Primary, false, Modifiers::NONE)],
        vec![],
    ] {
        lines.extend(rig.frame(events).1);
    }
    assert!(
        lines
            .iter()
            .any(|l| l.contains("B=") && l.contains("pos.Y")),
        "the rig wire from the source: {lines:?} ({})",
        rig.s.a.status
    );
    let p = &rig.s.a.editor.scene.animation.rig.graph_ports[0];
    assert_eq!(p.instances.len(), 2, "{lines:?} ({})", rig.s.a.status);
    assert_eq!(p.instances[1].feeds, [format!("{piece}|B")]);
    assert!(rig.s.a.schematic.port_choice.is_none(), "the list closes");
    // Two instances on the page, under the same name.
    rig.frame(vec![]);
    assert_eq!(rig.texts().iter().filter(|(t, _)| t == "Lift").count(), 2);
    // Delete on the giving instance takes it and its wire away.
    rig.s.a.schematic.selected_nodes = [format!("ngport:{id}.1")].into_iter().collect();
    let lines = rig.frame(vec![key(Key::Delete)]).1;
    assert!(
        lines.iter().any(|l| l.contains("ngPortUnplace")),
        "{lines:?}"
    );
    assert!(
        lines.iter().any(|l| l.contains("operandi.rig.unwire")),
        "{lines:?}"
    );
    assert_eq!(
        rig.s.a.editor.scene.animation.rig.graph_ports[0]
            .instances
            .len(),
        1
    );
}

/// A port "Lift" from item 0's pos.Y, with a giving instance feeding the
/// piece's B: (receiving key, giving key).
fn lift_port(rig: &mut Rig) -> (String, String) {
    let (item, piece) = (rig.item(0), rig.piece_key());
    let ws = rig.s.a.editor.scene.animation.rig.workspaces[0].id;
    for line in [
        format!("operandi.graph.map node:{item} channel:pos.Y as:output"),
        format!(
            "operandi.graph.ngPortAdd workspace:{ws} node:{item} channel:pos.Y name:Lift at:400/40"
        ),
    ] {
        rig.s.a.execute(&line);
    }
    let id = rig.s.a.editor.scene.animation.rig.graph_ports[0].id;
    // The page as it is now, with pos.Y mapped as an output.
    rig.frame(vec![]);
    let view = rig.s.a.schematic.shown_page_view().expect("a page").clone();
    let to = crate::node_canvas::model::PortRef::new(
        &piece,
        "B",
        crate::node_canvas::model::Side::Input,
    );
    let lines = rig.s.a.schematic_port_feed_lines(
        operandi_core::schematic_pages::PageId::Saved(ws),
        &view,
        id,
        None,
        &to,
        [420., 220.],
    );
    for line in lines {
        rig.s.a.execute(&line);
    }
    assert_eq!(
        rig.s.a.editor.scene.animation.rig.graph_ports[0]
            .instances
            .len(),
        2
    );
    assert!(
        rig.s
            .a
            .editor
            .scene
            .animation
            .rig
            .pieces
            .iter()
            .any(|p| format!("{p:?}").contains("pos.Y")),
        "the rig wire from the source to B"
    );
    (format!("ngport:{id}.0"), format!("ngport:{id}.1"))
}

#[test]
fn ng127c_a_port_s_name_never_crosses_its_ring_in_either_flow() {
    for vertical in [false, true] {
        let mut rig = Rig::compact();
        rig.s.a.ui_preferences.rig_vertical = vertical;
        lift_port(&mut rig);
        let (shapes, _) = rig.frame(vec![]);
        let names: Vec<_> = rig
            .texts()
            .into_iter()
            .filter(|(t, _)| t == "Lift")
            .map(|(_, r)| r)
            .collect();
        assert_eq!(names.len(), 2, "both instances named");
        // The ring's dashes: short segments; every one stays off the names.
        let dashes: Vec<[Pos2; 2]> = shapes
            .iter()
            .filter_map(|s| match s {
                eframe::egui::epaint::Shape::LineSegment { points, .. }
                    if points[0].distance(points[1]) < 4. =>
                {
                    Some(*points)
                }
                _ => None,
            })
            .collect();
        assert!(!dashes.is_empty(), "rings drawn");
        for name in &names {
            for d in &dashes {
                assert!(
                    !name.contains(d[0]) && !name.contains(d[1]),
                    "vertical {vertical}: a dash at {d:?} crosses the name at {name:?}"
                );
            }
        }
        if !vertical {
            // Centred on its dot: the ring's middle is level with the name.
            for name in &names {
                let own: Vec<f32> = dashes
                    .iter()
                    .flat_map(|d| [d[0].y, d[1].y])
                    .filter(|y| (y - name.center().y).abs() < 15.)
                    .collect();
                assert!(!own.is_empty(), "a ring beside {name:?}");
                let (lo, hi) = own
                    .iter()
                    .fold((f32::MAX, f32::MIN), |(a, b), y| (a.min(*y), b.max(*y)));
                let mid = (lo + hi) / 2.;
                assert!(
                    (name.center().y - mid).abs() < 2.,
                    "name {name:?} off its ring's middle {mid}"
                );
            }
        }
    }
}

#[test]
fn ng127d_port_links_toggle_and_are_on_by_default() {
    let mut rig = Rig::compact();
    assert!(rig.s.a.ui_preferences.graph_port_links);
    lift_port(&mut rig);
    rig.s.a.execute("operandi.graph.portLinks value:toggle");
    assert!(!rig.s.a.ui_preferences.graph_port_links);
    rig.s.a.execute("operandi.graph.portLinks value:on");
    assert!(rig.s.a.ui_preferences.graph_port_links);
}

/// A port dialog opened for item 0's pos.Y, as if its wire was let go on
/// empty background.
fn draft_from_item(rig: &mut Rig) {
    let item = rig.item(0);
    rig.s.a.schematic.port_draft = Some(super::schematic_ng_ports::PortDraft {
        from: crate::node_canvas::model::PortRef::new(
            &item,
            "pos.Y",
            crate::node_canvas::model::Side::Output,
        ),
        at: [380., 260.],
        screen: Pos2::new(300., 300.),
        name: "New".into(),
        global: false,
    });
}

/// Clicks the text `label` on screen and returns the lines it ran.
fn click_text(rig: &mut Rig, label: &str) -> Vec<String> {
    rig.frame(vec![]);
    let at = rig
        .texts()
        .into_iter()
        .find(|(t, _)| t == label)
        .map(|(_, r)| r.center())
        .unwrap_or_else(|| panic!("{label} on screen: {:?}", rig.texts()));
    let mut lines = vec![];
    for events in [
        vec![eframe::egui::Event::PointerMoved(at)],
        vec![button(at, PointerButton::Primary, true, Modifiers::NONE)],
        vec![button(at, PointerButton::Primary, false, Modifiers::NONE)],
        vec![],
    ] {
        lines.extend(rig.frame(events).1);
    }
    lines
}

#[test]
fn ng69_deleting_the_receiving_instance_unbinds_and_bind_wires_it_again() {
    let mut rig = Rig::compact();
    let (receiving, _) = lift_port(&mut rig);
    let piece = rig.piece_key();
    // Keys reach the canvas while the pointer is over it.
    rig.frame(vec![eframe::egui::Event::PointerMoved(Pos2::new(
        300., 300.,
    ))]);
    rig.s.a.schematic.selected_nodes = [receiving].into_iter().collect();
    let lines = rig.frame(vec![key(Key::Delete)]).1;
    assert!(
        lines.iter().any(|l| l.contains("ngPortUnbind")),
        "{lines:?}"
    );
    assert!(
        lines.iter().any(|l| l.contains("operandi.rig.unwire")),
        "the source's wire to B goes: {lines:?}"
    );
    let p = &rig.s.a.editor.scene.animation.rig.graph_ports[0];
    assert!(p.node.is_empty(), "unbound");
    assert_eq!(p.instances.len(), 1, "the giving instance stays");
    assert_eq!(p.instances[0].feeds, [format!("{piece}|B")]);
    rig.frame(vec![]);
    assert_eq!(rig.texts().iter().filter(|(t, _)| t == "Lift").count(), 1);

    // An output's wire let go on the background offers to bind it.
    draft_from_item(&mut rig);
    let lines = click_text(&mut rig, "Bind \"Lift\"");
    assert!(lines.iter().any(|l| l.contains("ngPortBind")), "{lines:?}");
    assert!(
        lines
            .iter()
            .any(|l| l.contains("B=") && l.contains("pos.Y")),
        "the source is wired to B again: {lines:?} ({})",
        rig.s.a.status
    );
    let p = &rig.s.a.editor.scene.animation.rig.graph_ports[0];
    assert_eq!(p.node, rig.item(0));
    assert_eq!(p.instances.len(), 2);
    assert!(rig.s.a.schematic.port_draft.is_none(), "the dialog closes");
}

#[test]
fn ng188_an_output_that_feeds_a_port_places_another_instance_of_it() {
    let mut rig = Rig::compact();
    lift_port(&mut rig);
    draft_from_item(&mut rig);
    rig.frame(vec![]);
    assert!(
        rig.texts()
            .iter()
            .any(|(t, _)| t == "Place another instance of \"Lift\""),
        "{:?}",
        rig.texts()
    );
    let lines = rig.frame(vec![key(Key::Enter)]).1;
    assert!(lines.iter().any(|l| l.contains("ngPortPlace")), "{lines:?}");
    let p = &rig.s.a.editor.scene.animation.rig.graph_ports[0];
    assert_eq!(p.instances.len(), 3);
    assert!(!p.instances[2].receiving && p.instances[2].feeds.is_empty());
}

#[test]
fn ng189_a_selected_instance_shows_its_port_and_delete_port_removes_it() {
    let mut rig = Rig::compact();
    let (_, giving) = lift_port(&mut rig);
    rig.s.a.schematic.selected_nodes = [giving].into_iter().collect();
    rig.frame(vec![]);
    let texts: Vec<String> = rig.texts().into_iter().map(|(t, _)| t).collect();
    for want in ["Nodegraph port", "Instances: 2", "Inputs fed: 1"] {
        assert!(texts.iter().any(|t| t == want), "{want} in {texts:?}");
    }
    assert!(texts.iter().any(|t| t.starts_with("Source: ")), "{texts:?}");
    let lines = click_text(&mut rig, "Delete port");
    assert!(
        lines.iter().any(|l| l.contains("ngPortRemove")),
        "{lines:?}"
    );
    assert!(rig.s.a.editor.scene.animation.rig.graph_ports.is_empty());
}
