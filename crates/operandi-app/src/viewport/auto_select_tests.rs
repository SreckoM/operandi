//! Auto Select (SMB-40..44): with nothing selected, a plain click on
//! another kind of element switches to its mode and selects it.
use super::*;
use crate::tests::{box_app, draw};

const SIZE: Vec2 = vec2(1440., 900.);
/// How finely the view is searched for a spot over each kind of element.
const SEARCH_STEP: f32 = 3.;

/// The box from above in `mode`, nothing selected, Auto Select `on`.
fn app(mode: Mode, on: bool, ctx: &Context) -> Operandi {
    let mut a = box_app();
    a.run(Command::Mode(mode));
    a.selection_preferences.auto_select = on;
    draw(&mut a, ctx, SIZE, vec![]);
    a
}

/// A spot in the view whose nearest element is of `kind`'s mode.
fn spot_over(a: &Operandi, kind: Mode) -> (Pos2, Component) {
    let r = a.viewport_rect;
    let mut y = r.top();
    while y < r.bottom() {
        let mut x = r.left();
        while x < r.right() {
            let p = pos2(x, y);
            if let Some((_, hit)) = a.pick_closest(p, r) {
                let mode = match hit {
                    Component::Vertex(_) => Mode::Vertex,
                    Component::Edge(..) => Mode::Edge,
                    _ => Mode::Polygon,
                };
                if mode == kind {
                    return (p, hit);
                }
            }
            x += SEARCH_STEP;
        }
        y += SEARCH_STEP;
    }
    panic!("no spot over a {kind:?}");
}

fn click(a: &mut Operandi, ctx: &Context, at: Pos2) {
    let button = |pressed| Event::PointerButton {
        pos: at,
        pressed,
        modifiers: Modifiers::NONE,
        button: PointerButton::Primary,
    };
    draw(a, ctx, SIZE, vec![Event::PointerMoved(at)]);
    draw(a, ctx, SIZE, vec![button(true)]);
    draw(a, ctx, SIZE, vec![button(false)]);
}

fn mode(a: &Operandi) -> Mode {
    a.editor.scene.selection.mode
}

fn count(a: &Operandi) -> usize {
    a.editor.scene.selection.component_count()
}

/// SMB-42: Polygons to Edges, Edges to Polygons, Polygons to Vertices.
#[test]
fn a_click_on_another_kind_switches_and_selects_it() {
    for (from, to) in [
        (Mode::Polygon, Mode::Edge),
        (Mode::Edge, Mode::Polygon),
        (Mode::Polygon, Mode::Vertex),
    ] {
        let ctx = Context::default();
        let mut a = app(from, true, &ctx);
        let (at, _) = spot_over(&a, to);
        click(&mut a, &ctx, at);
        assert_eq!(mode(&a), to, "{from:?} -> {to:?}: {}", a.status);
        assert_eq!(count(&a), 1, "{from:?} -> {to:?}: {}", a.status);
    }
}

/// SMB-43: with something selected the click stays in the mode.
#[test]
fn with_a_selection_the_mode_stays() {
    let ctx = Context::default();
    let mut a = app(Mode::Edge, true, &ctx);
    let (edge, _) = spot_over(&a, Mode::Edge);
    click(&mut a, &ctx, edge);
    assert_eq!((mode(&a), count(&a)), (Mode::Edge, 1));
    let (face, _) = spot_over(&a, Mode::Polygon);
    click(&mut a, &ctx, face);
    assert_eq!(mode(&a), Mode::Edge, "{}", a.status);
}

#[test]
fn switched_off_nothing_changes_mode() {
    let ctx = Context::default();
    let mut a = app(Mode::Polygon, false, &ctx);
    let (at, _) = spot_over(&a, Mode::Edge);
    click(&mut a, &ctx, at);
    assert_eq!(mode(&a), Mode::Polygon, "{}", a.status);
}

#[test]
fn undo_takes_back_the_pick() {
    let ctx = Context::default();
    let mut a = app(Mode::Polygon, true, &ctx);
    let (at, _) = spot_over(&a, Mode::Edge);
    click(&mut a, &ctx, at);
    assert_eq!(count(&a), 1);
    a.run(Command::Undo);
    assert_eq!(count(&a), 0, "{}", a.status);
}

/// SMB-41: refused and greyed in Item mode; the state is kept.
#[test]
fn item_mode_refuses_and_keeps_the_state() {
    let mut a = box_app();
    a.run(Command::Mode(Mode::Vertex));
    a.execute_line("componentMode.autoSelect");
    assert!(a.selection_preferences.auto_select, "{}", a.status);
    assert!(a.line_state("componentMode.autoSelect").unwrap().on);
    a.run(Command::Mode(Mode::Item));
    let state = a.line_state("componentMode.autoSelect").unwrap();
    assert!(state.unavailable.is_some());
    a.execute_line("componentMode.autoSelect on:false");
    assert!(a.selection_preferences.auto_select, "refused in Item mode");
    assert!(a.status.contains("only in Vertices, Edges or Polygons"));
    a.run(Command::Mode(Mode::Edge));
    assert!(a.selection_preferences.auto_select);
    a.execute_line("componentMode.autoSelect on:false");
    assert!(!a.selection_preferences.auto_select);
}
