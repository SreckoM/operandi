//! Select Through (`select_through.rs`): with the switch on and Move live,
//! a press on an unselected polygon selects it and drags it; a press on
//! empty space drags the tool and keeps the selection.
use super::*;
use crate::tests::{box_app, draw};

const SIZE: Vec2 = vec2(1440., 900.);

/// The box from above, Polygons mode, nothing selected, Move live.
fn app(select_through: bool) -> Operandi {
    let mut a = box_app();
    a.run(Command::Mode(Mode::Polygon));
    a.selection_preferences.select_through = select_through;
    a.activate(Tool::Move);
    assert_eq!(
        a.editor.session.live.as_ref().map(|l| l.tool),
        Some(Tool::Move)
    );
    a
}

fn button(pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos,
        pressed,
        modifiers: Modifiers::NONE,
        button: PointerButton::Primary,
    }
}

/// Presses at `at`, drags 40 px up in steps and lets go.
fn press_drag(a: &mut Operandi, ctx: &Context, at: Pos2) {
    draw(a, ctx, SIZE, vec![Event::PointerMoved(at)]);
    draw(a, ctx, SIZE, vec![button(at, true)]);
    for step in 1..=4 {
        let to = at + vec2(0., -10. * step as f32);
        draw(a, ctx, SIZE, vec![Event::PointerMoved(to)]);
    }
    draw(a, ctx, SIZE, vec![button(at + vec2(0., -40.), false)]);
}

fn points(a: &Operandi) -> Vec<DVec3> {
    a.editor.scene.active().unwrap().mesh.vertices.clone()
}

fn moved(before: &[DVec3], after: &[DVec3]) -> usize {
    before.iter().zip(after).filter(|(b, a)| b != a).count()
}

fn selected_faces(a: &Operandi) -> Vec<u32> {
    let id = a.editor.scene.active().unwrap().id;
    a.editor.scene.selection.faces_of(id).to_vec()
}

/// Over the top polygon, off the Move handle in the middle.
fn on_top(a: &Operandi) -> Pos2 {
    a.viewport_rect.center() + vec2(25., 25.)
}

#[test]
fn press_on_an_unselected_polygon_selects_it_and_drags_it() {
    let ctx = Context::default();
    let mut a = app(true);
    draw(&mut a, &ctx, SIZE, vec![]);
    let at = on_top(&a);
    let Some((_, Component::Polygon(top))) = a.pick_component(at, a.viewport_rect) else {
        panic!("no polygon under the press");
    };
    let before = points(&a);
    press_drag(&mut a, &ctx, at);
    assert_eq!(selected_faces(&a), vec![top], "{}", a.status);
    // Only the picked polygon's four points moved, not the whole box.
    assert_eq!(moved(&before, &points(&a)), 4, "{}", a.status);
    assert_eq!(
        a.editor.session.live.as_ref().map(|l| l.tool),
        Some(Tool::Move)
    );
}

#[test]
fn press_on_empty_space_keeps_the_selection_and_drags_it() {
    let ctx = Context::default();
    let mut a = app(true);
    draw(&mut a, &ctx, SIZE, vec![]);
    let at = on_top(&a);
    press_drag(&mut a, &ctx, at);
    let picked = selected_faces(&a);
    assert_eq!(picked.len(), 1);
    let before = points(&a);
    let empty = a.viewport_rect.min + vec2(60., 120.);
    assert!(a.pick_component(empty, a.viewport_rect).is_none());
    press_drag(&mut a, &ctx, empty);
    assert_eq!(selected_faces(&a), picked, "{}", a.status);
    assert_eq!(moved(&before, &points(&a)), 4, "{}", a.status);
}

#[test]
fn switched_off_the_press_drags_the_tool_as_before() {
    let ctx = Context::default();
    let mut a = app(false);
    draw(&mut a, &ctx, SIZE, vec![]);
    let before = points(&a);
    let at = on_top(&a);
    press_drag(&mut a, &ctx, at);
    assert!(selected_faces(&a).is_empty(), "{}", a.status);
    // Nothing selected: Move moves the whole box.
    assert_eq!(moved(&before, &points(&a)), before.len(), "{}", a.status);
}

#[test]
fn undo_takes_back_the_drag_then_the_pick() {
    let ctx = Context::default();
    let mut a = app(true);
    draw(&mut a, &ctx, SIZE, vec![]);
    let before = points(&a);
    let at = on_top(&a);
    press_drag(&mut a, &ctx, at);
    a.run(Command::Drop);
    a.run(Command::Undo);
    assert_eq!(points(&a), before);
    assert_eq!(selected_faces(&a).len(), 1);
    a.run(Command::Undo);
    assert!(selected_faces(&a).is_empty());
}

#[test]
fn the_command_toggles_the_switch() {
    let mut a = box_app();
    assert!(!a.selection_preferences.select_through);
    a.execute_line("Select Through");
    assert!(a.selection_preferences.select_through);
    assert_eq!(a.status, "Select Through on");
    a.execute_line("Select Through");
    assert!(!a.selection_preferences.select_through);
}

/// Presses and lets go at `at` with `mods` held, without moving.
fn click_held(a: &mut Operandi, ctx: &Context, at: Pos2, mods: Modifiers) {
    let event = |pressed| Event::PointerButton {
        pos: at,
        pressed,
        modifiers: mods,
        button: PointerButton::Primary,
    };
    crate::tests::draw_held(a, ctx, SIZE, vec![Event::PointerMoved(at)], mods);
    crate::tests::draw_held(a, ctx, SIZE, vec![event(true)], mods);
    crate::tests::draw_held(a, ctx, SIZE, vec![event(false)], mods);
}

/// Spots over two different points of the box, off the Move handle.
fn two_points(a: &Operandi) -> (Pos2, Pos2) {
    let r = a.viewport_rect;
    let mut found: Vec<(Pos2, Component)> = Vec::new();
    let mut y = r.top();
    while y < r.bottom() && found.len() < 2 {
        let mut x = r.left();
        while x < r.right() && found.len() < 2 {
            let p = pos2(x, y);
            if let Some((_, hit @ Component::Vertex(_))) = a.pick_component(p, r)
                && a.handle_hit(p, r).is_none()
                && found.iter().all(|(_, h)| *h != hit)
            {
                found.push((p, hit));
            }
            x += 3.;
        }
        y += 3.;
    }
    assert_eq!(found.len(), 2, "two points in view");
    (found[0].0, found[1].0)
}

fn selected_points(a: &Operandi) -> usize {
    let id = a.editor.scene.active().unwrap().id;
    a.editor.scene.selection.vertices_of(id).len()
}

/// Jason, 2026-12-20: Shift on an element adds it, Ctrl removes it; the
/// tool stays on.
#[test]
fn shift_adds_and_ctrl_removes_on_elements() {
    let ctx = Context::default();
    let mut a = box_app();
    a.run(Command::Mode(Mode::Vertex));
    a.selection_preferences.select_through = true;
    a.activate(Tool::Move);
    draw(&mut a, &ctx, SIZE, vec![]);
    let (first, second) = two_points(&a);
    click_held(&mut a, &ctx, first, Modifiers::NONE);
    assert_eq!(selected_points(&a), 1, "{}", a.status);
    click_held(&mut a, &ctx, second, Modifiers::SHIFT);
    assert_eq!(selected_points(&a), 2, "{}", a.status);
    click_held(&mut a, &ctx, first, Modifiers::CTRL);
    assert_eq!(selected_points(&a), 1, "{}", a.status);
    assert_eq!(
        a.editor.session.live.as_ref().map(|l| l.tool),
        Some(Tool::Move)
    );
}

/// In empty space Ctrl keeps its drag job: the selection stays.
#[test]
fn ctrl_in_empty_space_keeps_the_selection() {
    let ctx = Context::default();
    let mut a = app(true);
    draw(&mut a, &ctx, SIZE, vec![]);
    let at = on_top(&a);
    press_drag(&mut a, &ctx, at);
    let picked = selected_faces(&a);
    let empty = a.viewport_rect.min + vec2(60., 120.);
    click_held(&mut a, &ctx, empty, Modifiers::CTRL);
    assert_eq!(selected_faces(&a), picked, "{}", a.status);
}
