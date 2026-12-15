//! The channel menu on an item node's "+" (node graph plan 2.2b, #1394;
//! NG-178, NG-178a, NG-179).
use super::schematic_canvas_tests::{Rig, button, key};
use super::schematic_channel_pick::{ChannelPick, pick_line, pick_rows};
use eframe::egui::{Key, Modifiers, PointerButton, Pos2};
use operandi_core::nodes::graph_model::PortType;

/// The fan dot sits this far from its pill's near edge: a 4-point dot,
/// a 5-point gap and 5 points of padding (as `fan_dot` in the display
/// tests).
const PILL_TO_DOT: f32 = 14.;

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
    }
}

impl Rig {
    /// The "+" fan dot on one side of a compact node, from its pill: the
    /// output's "+" is right of the node's middle, the input's left.
    fn plus_dot(&mut self, node: &str, output: bool) -> Pos2 {
        let middle = self.middle_of(node);
        self.hover(middle);
        let texts = self.texts();
        let (_, r) = texts
            .iter()
            .filter(|(t, _)| t == "+")
            .find(|(_, r)| (r.center().x > middle.x) == output)
            .unwrap_or_else(|| panic!("no + on {node}: {texts:?}"));
        if output {
            Pos2::new(r.left() - PILL_TO_DOT, r.center().y)
        } else {
            Pos2::new(r.right() + PILL_TO_DOT, r.center().y)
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
    assert!(!names.iter().any(|n| n == "pos.X"), "taken: {names:?}");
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
