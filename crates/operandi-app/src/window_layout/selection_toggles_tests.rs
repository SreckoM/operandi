//! SMB-01..07: the four selection switches left of Vertices.
use super::selection_toggles::SELECTION_TOGGLES;
use crate::tests::{box_app, draw};
use crate::*;

const SIZE: Vec2 = vec2(1440., 900.);

fn toggle_rect(a: &Operandi, line: &str) -> Rect {
    a.layouts.mode_bar_rects[&format!("toggle:{line}")]
}

/// SMB-01/02: in order, all left of the Vertices button.
#[test]
fn the_four_sit_left_of_vertices_in_order() {
    let ctx = Context::default();
    let mut a = box_app();
    draw(&mut a, &ctx, SIZE, vec![]);
    let rects: Vec<Rect> = SELECTION_TOGGLES
        .iter()
        .map(|t| toggle_rect(&a, t.line))
        .collect();
    for pair in rects.windows(2) {
        assert!(pair[0].right() <= pair[1].left(), "{rects:?}");
    }
    let part = a.layouts.mode_bar_rects["part:Selection Modes"];
    assert!(part.contains_rect(rects[3]));
}

/// SMB-06/07: off at first; a click runs the command and lights it.
#[test]
fn a_click_toggles_and_lights_each_switch() {
    for toggle in &SELECTION_TOGGLES {
        let ctx = Context::default();
        let mut a = box_app();
        a.run(Command::Mode(Mode::Polygon));
        draw(&mut a, &ctx, SIZE, vec![]);
        assert!(!a.line_state(toggle.line).unwrap().on, "{}", toggle.line);
        let at = toggle_rect(&a, toggle.line).center();
        let button = |pressed| Event::PointerButton {
            pos: at,
            pressed,
            modifiers: Modifiers::NONE,
            button: PointerButton::Primary,
        };
        draw(&mut a, &ctx, SIZE, vec![Event::PointerMoved(at)]);
        draw(&mut a, &ctx, SIZE, vec![button(true)]);
        draw(&mut a, &ctx, SIZE, vec![button(false)]);
        assert!(
            a.line_state(toggle.line).unwrap().on,
            "{}: {}",
            toggle.line,
            a.status
        );
    }
}

/// SMB-12 / SMB-41: in Item mode Select Through stays usable, Auto
/// Select greys.
#[test]
fn item_mode_greys_only_auto_select() {
    let mut a = box_app();
    a.run(Command::Mode(Mode::Item));
    assert!(
        a.line_state("Select Through")
            .unwrap()
            .unavailable
            .is_none()
    );
    assert!(
        a.line_state("componentMode.autoSelect")
            .unwrap()
            .unavailable
            .is_some()
    );
}
