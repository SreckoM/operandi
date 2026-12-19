//! Item mode pre-highlights the whole item under the pointer, not only the
//! polygon there (Jason, 2026-11-27).
use crate::tests::box_app;
use crate::*;
use operandi_core::item_common::{Choice, ItemCommonEdit};

fn view_rect() -> Rect {
    Rect::from_min_size(Pos2::ZERO, vec2(800., 600.))
}

#[test]
fn item_mode_rolls_over_the_whole_item() {
    let mut a = box_app();
    let mesh = a.editor.scene.items[0].id;
    let r = view_rect();
    let at = a.camera.project(DVec3::ZERO, r).unwrap().0;
    // Polygon mode: just the polygon under the pointer.
    a.run(Command::Mode(Mode::Polygon));
    assert!(a.pick_component(at, r).is_some());
    assert_eq!(a.whole_item_rollover(mesh), None);
    // Item mode: the whole item.
    a.run(Command::Mode(Mode::Item));
    assert_eq!(a.whole_item_rollover(mesh), Some(mesh));
    // Back in Polygon mode, the polygon again.
    a.run(Command::Mode(Mode::Polygon));
    assert_eq!(a.whole_item_rollover(mesh), None);
}

#[test]
fn select_no_items_dont_roll_over() {
    // CP-A01: a click passes over it, so the pointer doesn't light it.
    let mut a = box_app();
    let mesh = a.editor.scene.items[0].id;
    a.run(Command::Mode(Mode::Item));
    a.run(Command::EditItemCommon {
        items: vec![mesh],
        edit: ItemCommonEdit::Select(Choice::No),
    });
    assert_eq!(a.whole_item_rollover(mesh), None);
}

/// Item and Polygon modes draw no hovered point or edge, and nothing
/// pre-highlights during an orbit, so neither looks for one: the search cost
/// up to 80 ms a frame over 88,667 copies (2026-12-18).
#[test]
fn only_point_and_edge_modes_look_for_a_hovered_element_and_not_in_an_orbit() {
    let mut a = box_app();
    let ctx = Context::default();
    let size = vec2(1000., 800.);
    for (mode, looks) in [
        (Mode::Item, false),
        (Mode::Polygon, false),
        (Mode::Vertex, true),
        (Mode::Edge, true),
    ] {
        a.run(Command::Mode(mode));
        assert_eq!(a.hovers_points_or_edges(), looks, "{mode:?}");
    }
    crate::tests::draw(&mut a, &ctx, size, vec![]);
    let at = a.viewport_rect.center();
    let press = |pressed| Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::ALT,
    };
    let held = |a: &mut Operandi, events| {
        crate::tests::draw_held(a, &ctx, size, events, Modifiers::ALT);
    };
    held(&mut a, vec![Event::PointerMoved(at)]);
    held(&mut a, vec![press(true)]);
    held(&mut a, vec![Event::PointerMoved(at + vec2(20., 5.))]);
    assert!(a.navigation.is_some(), "orbiting");
    assert!(!a.hovers_points_or_edges());
    held(&mut a, vec![press(false)]);
    assert!(a.hovers_points_or_edges(), "back after the release");
}
