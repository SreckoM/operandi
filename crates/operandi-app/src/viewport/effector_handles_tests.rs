//! Transform Effector handles: W, E and R on a picked Transform Effector
//! step show Move, Rotate and Scale handles at the effector, and dragging
//! one edits the step's Position, Rotation or Scale live, one undo step
//! per drag.
use crate::tests::{draw, key};
use crate::viewport::effector_handles::{EffectorHandle, EffectorTool};
use crate::viewport::meshop_handles::OpHandle;
use crate::*;

fn rect() -> Rect {
    Rect::from_min_size(Pos2::ZERO, vec2(800., 600.))
}
/// A mesh with a Transform Effector step, picked as it was added.
fn effector_app() -> Operandi {
    let mut a = Operandi::empty();
    a.run(Command::NewMesh);
    a.run(Command::MeshOpCreate(
        operandi_core::meshop_transform_effector::TRANSFORM_EFFECTOR_ID.into(),
    ));
    assert!(a.selected_primitive_op().is_some(), "{}", a.status);
    a
}
fn values(a: &Operandi) -> serde_json::Value {
    a.selected_primitive_op().expect("the step is picked").1
}
fn vec3(a: &Operandi, prefix: &str) -> DVec3 {
    let v = values(a);
    let c = |x: &str| v[format!("{prefix}{x}")].as_f64().unwrap();
    DVec3::new(c("X"), c("Y"), c("Z"))
}
fn kinds(a: &Operandi) -> Vec<EffectorHandle> {
    a.effector_handles(rect())
        .into_iter()
        .map(|h| h.1)
        .collect()
}
/// Drags the effector handle `h` by `by` pixels, in four steps.
fn drag(a: &mut Operandi, h: EffectorHandle, start: Pos2, by: Vec2) {
    let r = rect();
    let grab = a
        .meshop_handle_hit(start, r)
        .expect("a handle under the pointer");
    assert_eq!(grab.handle, OpHandle::Effector(h));
    for step in 1..=4 {
        a.drag_meshop_handle(&grab, start, start + by * step as f32 / 4., r);
    }
}
fn screen(a: &Operandi, h: EffectorHandle) -> Pos2 {
    let (p, _) = a
        .effector_handles(rect())
        .into_iter()
        .find(|x| x.1 == h)
        .expect("the handle is shown");
    a.camera.project(p, rect()).unwrap().0
}

#[test]
fn a_picked_effector_shows_its_place_until_w_e_or_r() {
    let a = effector_app();
    assert_eq!(kinds(&a), [EffectorHandle::Centre]);
    assert_eq!(
        a.meshop_handles(rect())
            .into_iter()
            .map(|h| h.1)
            .collect::<Vec<_>>(),
        [OpHandle::Effector(EffectorHandle::Centre)],
        "no primitive handles at its Center"
    );
}

#[test]
fn r_shows_the_scale_handles_instead_of_starting_the_scale_tool() {
    let mut a = effector_app();
    a.run(Command::Activate(Tool::Scale));
    assert!(a.editor.session.live.is_none(), "no tool on the mesh");
    assert_eq!(a.effector_tool(), Some(EffectorTool::Scale));
    assert_eq!(
        kinds(&a),
        [
            EffectorHandle::Centre,
            EffectorHandle::Scale(0),
            EffectorHandle::Scale(1),
            EffectorHandle::Scale(2),
            EffectorHandle::ScalePlane(0),
            EffectorHandle::ScalePlane(1),
            EffectorHandle::ScalePlane(2),
        ]
    );
    // Space (Drop) puts them away; with the step unpicked R is left alone.
    a.run(Command::Drop);
    assert_eq!(a.effector_tool(), None);
    assert_eq!(kinds(&a), [EffectorHandle::Centre]);
    a.run(Command::MeshOpSelect(None));
    assert!(
        !a.effector_command(&Command::Activate(Tool::Scale)),
        "with no effector picked R is the Scale tool again"
    );
}

#[test]
fn the_r_key_reaches_the_effector() {
    let ctx = Context::default();
    theme::install(&ctx);
    let mut a = effector_app();
    for _ in 0..2 {
        let _ = draw(&mut a, &ctx, vec2(1440., 900.), vec![]);
    }
    ctx.memory_mut(|m| m.surrender_focus(m.focused().unwrap_or(Id::NULL)));
    let _ = draw(&mut a, &ctx, vec2(1440., 900.), vec![key(Key::R)]);
    assert!(a.editor.session.live.is_none(), "{}", a.status);
    assert_eq!(a.effector_tool(), Some(EffectorTool::Scale));
    let _ = draw(&mut a, &ctx, vec2(1440., 900.), vec![key(Key::W)]);
    assert_eq!(a.effector_tool(), Some(EffectorTool::Move));
}

#[test]
fn dragging_a_scale_handle_scales_that_axis_in_one_undo_step() {
    let mut a = effector_app();
    a.run(Command::Activate(Tool::Scale));
    let history = a.editor.history.undo.len();
    let tip = screen(&a, EffectorHandle::Scale(0));
    let centre = screen(&a, EffectorHandle::Centre);
    let outward = (tip - centre).normalized() * 36.;
    drag(&mut a, EffectorHandle::Scale(0), tip, outward);
    let s = vec3(&a, "scl");
    assert!(s.x > 1.2, "wider along X: {s}");
    assert_eq!((s.y, s.z), (1., 1.), "only X");
    assert_eq!(a.editor.history.undo.len(), history + 1, "one step");
    a.run(Command::Undo);
    assert_eq!(vec3(&a, "scl"), DVec3::ONE);
}

#[test]
fn dragging_the_scale_centre_scales_evenly() {
    let mut a = effector_app();
    a.run(Command::Activate(Tool::Scale));
    let centre = screen(&a, EffectorHandle::Centre);
    drag(&mut a, EffectorHandle::Centre, centre, vec2(-30., 0.));
    let s = vec3(&a, "scl");
    assert!(s.x < 1., "smaller: {s}");
    assert!(
        (s.x - s.y).abs() < 1e-12 && (s.y - s.z).abs() < 1e-12,
        "{s}"
    );
}

#[test]
fn dragging_a_move_arrow_moves_the_effector_along_it() {
    let mut a = effector_app();
    a.run(Command::Activate(Tool::Move));
    assert_eq!(a.effector_tool(), Some(EffectorTool::Move));
    let tip = screen(&a, EffectorHandle::Move(1));
    let centre = screen(&a, EffectorHandle::Centre);
    let along = (tip - centre).normalized() * 40.;
    drag(&mut a, EffectorHandle::Move(1), tip, along);
    let p = vec3(&a, "pos");
    assert!(p.y > 0., "up: {p}");
    assert_eq!((p.x, p.z), (0., 0.), "only Y");
    // The handles follow: the place is Center + Position.
    let (at, _) = a.effector_handles(rect())[0];
    assert!((at - p).length() < 1e-9, "{at} vs {p}");
}

#[test]
fn dragging_a_ring_turns_the_effector_about_that_axis() {
    let mut a = effector_app();
    a.run(Command::Activate(Tool::Rotate));
    assert_eq!(a.effector_tool(), Some(EffectorTool::Rotate));
    let r = rect();
    // A point on the Y ring, then round it.
    let (at, _) = a.effector_handles(r)[0];
    let mpp = a.camera.metres_per_pixel(at, r).unwrap();
    let radius = 72. * mpp * f64::from(a.handle_scale_at(at));
    let on_ring = |t: f64| {
        let p = at + DVec3::new(t.cos(), 0., t.sin()) * radius;
        a.camera.project(p, r).unwrap().0
    };
    let (start, end) = (on_ring(0.7), on_ring(1.3));
    drag(&mut a, EffectorHandle::Ring(1), start, end - start);
    let rot = vec3(&a, "rot");
    assert!(rot.y.abs() > 0.1, "turned about Y: {rot}");
    assert!(rot.x.abs() < 1e-9 && rot.z.abs() < 1e-9, "only Y: {rot}");
}
