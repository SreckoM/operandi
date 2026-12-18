//! Polygon Slice and Curve Slice use global snapping (#1662, #1664;
//! spec SPEC-20261218T165234-d118, PSN-xx / CSN-xx, test cases SLS-T* and
//! CSS-T*).
use crate::tests::{draw, pointer};
use crate::*;

const SIZE: Vec2 = vec2(1440., 900.);
/// How far off a target the pointer is aimed, in screen points (the spec
/// aimed 5-7 px off).
const OFF: f32 = 6.;

/// A 2 x 2 grid of unit quads in XZ (y = 0), seen from the top.
fn grid_app(ctx: &Context) -> Operandi {
    theme::install(ctx);
    let mut a = Operandi::empty();
    a.run(Command::NewMesh);
    let mut mesh = operandi_core::Mesh::default();
    for j in 0..=2u32 {
        for i in 0..=2u32 {
            mesh.vertices.push(DVec3::new(i as f64, 0., j as f64));
        }
    }
    for j in 0..2u32 {
        for i in 0..2u32 {
            let v = j * 3 + i;
            mesh.faces
                .push(crate::tests::face(vec![v, v + 3, v + 4, v + 1]));
        }
    }
    a.editor.scene.active_mut().unwrap().mesh = mesh.into();
    a.camera.view = View::Top;
    a.frame(false);
    draw(&mut a, ctx, SIZE, vec![]);
    a
}

/// Snapping on with only `ticks` set.
fn snap_on(a: &mut Operandi, ticks: impl FnOnce(&mut crate::snapping::Targets)) {
    a.snapping.enabled = true;
    let mut t = crate::snapping::Targets::NONE;
    ticks(&mut t);
    a.snapping.global = t;
}

fn screen(a: &Operandi, p: DVec3) -> Pos2 {
    a.camera.project(p, a.viewport_rect).unwrap().0
}

/// The world point under `at` on the y = 0 ground.
fn ground(a: &Operandi, at: Pos2) -> DVec3 {
    a.camera
        .plane_point(at, a.viewport_rect, 0, DVec3::ZERO)
        .unwrap()
}

/// `p` on screen, nudged `OFF` points right and down.
fn near(a: &Operandi, p: DVec3) -> Pos2 {
    screen(a, p) + vec2(OFF, OFF * 0.5)
}

fn drag(a: &mut Operandi, ctx: &Context, from: Pos2, to: Pos2, mods: Modifiers) {
    draw(a, ctx, SIZE, vec![Event::PointerMoved(from)]);
    draw(a, ctx, SIZE, vec![pointer(from, true, mods)]);
    for k in 1..=4 {
        let at = from + (to - from) * (k as f32 / 4.);
        draw(a, ctx, SIZE, vec![Event::PointerMoved(at)]);
    }
    draw(a, ctx, SIZE, vec![pointer(to, false, mods)]);
}

fn click(a: &mut Operandi, ctx: &Context, at: Pos2) {
    drag(a, ctx, at, at, Modifiers::NONE);
}

fn cut(a: &Operandi) -> operandi_core::PlaneCut {
    *a.slice_params()
        .unwrap()
        .slice
        .polygon_slice
        .cuts
        .last()
        .expect("a cut")
}

fn curve_points(a: &Operandi) -> Vec<DVec3> {
    a.slice_params().unwrap().slice.curve_slice.points
}

fn close(a: DVec3, b: DVec3) -> bool {
    (a - b).length() < 1e-6
}

/// The cut's angle in the ground plane from +X toward +Z, in degrees.
fn angle(c: operandi_core::PlaneCut) -> f64 {
    let d = c.end - c.start;
    d.z.atan2(d.x).to_degrees()
}

fn polygon_slice(ctx: &Context) -> Operandi {
    let mut a = grid_app(ctx);
    a.activate(Tool::PolygonSlice);
    draw(&mut a, ctx, SIZE, vec![]);
    a
}

/// The screen point at `degrees` (from +X toward +Z) and `length` metres
/// from the ground point `from`.
fn at_angle(a: &Operandi, from: DVec3, degrees: f64, length: f64) -> Pos2 {
    let t = degrees.to_radians();
    screen(a, from + DVec3::new(t.cos(), 0., t.sin()) * length)
}

#[test]
fn sls_t1_snapping_off_ends_stay_at_the_pointer() {
    let ctx = Context::default();
    let mut a = polygon_slice(&ctx);
    let (from, to) = (near(&a, DVec3::ZERO), near(&a, DVec3::new(2., 0., 1.)));
    drag(&mut a, &ctx, from, to, Modifiers::NONE);
    let c = cut(&a);
    assert!(close(c.start, ground(&a, from)), "{:?}", c.start);
    assert!(
        !close(c.end, DVec3::new(2., 0., 1.)),
        "no snap: {:?}",
        c.end
    );
}

#[test]
fn sls_t2_t3_vertex_snap_both_ends_or_only_the_one_in_range() {
    let ctx = Context::default();
    let mut a = polygon_slice(&ctx);
    snap_on(&mut a, |t| t.vertex = true);
    let (from, to) = (near(&a, DVec3::ZERO), near(&a, DVec3::new(2., 0., 1.)));
    drag(&mut a, &ctx, from, to, Modifiers::NONE);
    let c = cut(&a);
    assert!(
        close(c.start, DVec3::ZERO),
        "start {:?} ({})",
        c.start,
        a.status
    );
    assert!(close(c.end, DVec3::new(2., 0., 1.)), "end {:?}", c.end);
    // SLS-T3: a start in empty space stays put; the end still snaps.
    let free = screen(&a, DVec3::new(0.5, 0., 1.5));
    let to = near(&a, DVec3::new(2., 0., 2.));
    drag(&mut a, &ctx, free, to, Modifiers::NONE);
    let c = cut(&a);
    assert!(close(c.start, ground(&a, free)), "free start {:?}", c.start);
    assert!(close(c.end, DVec3::new(2., 0., 2.)), "end {:?}", c.end);
}

#[test]
fn sls_t4_edge_snap_projects_onto_the_edge() {
    let ctx = Context::default();
    let mut a = polygon_slice(&ctx);
    snap_on(&mut a, |t| t.edge = true);
    // Just off the edge x = 1, a third of the way along it.
    let from = screen(&a, DVec3::new(1., 0., 0.3)) + vec2(OFF, 0.);
    let to = screen(&a, DVec3::new(1.5, 0., 1.5));
    drag(&mut a, &ctx, from, to, Modifiers::NONE);
    let s = cut(&a).start;
    assert!((s.x - 1.).abs() < 1e-6, "on the edge: {s:?} ({})", a.status);
    assert!((s.z - ground(&a, from).z).abs() < 0.02, "along kept: {s:?}");
}

#[test]
fn sls_t5_grid_snap_lands_both_ends_on_grid_crossings() {
    let ctx = Context::default();
    let mut a = polygon_slice(&ctx);
    snap_on(&mut a, |t| t.grid = true);
    let from = screen(&a, DVec3::new(0.27, 0., 0.33));
    let to = screen(&a, DVec3::new(1.61, 0., 1.47));
    drag(&mut a, &ctx, from, to, Modifiers::NONE);
    let c = cut(&a);
    for p in [c.start, c.end] {
        assert!(
            !close(p, ground(&a, from)) && !close(p, ground(&a, to)),
            "{p:?}"
        );
        let step = crate::grid::spacing(&a.camera, a.viewport_rect, 0, a.workplane_center());
        for v in [p.x, p.z] {
            let k = v / step;
            assert!((k - k.round()).abs() < 1e-6, "{v} on the {step} grid");
        }
    }
}

#[test]
fn sls_t6_background_vertex_keeps_its_height() {
    let ctx = Context::default();
    let mut a = polygon_slice(&ctx);
    snap_on(&mut a, |t| t.vertex = true);
    // A raised point in a second, inactive mesh item.
    let high = DVec3::new(0.5, 0.4, 2.6);
    a.run(Command::Drop);
    a.run(Command::NewMesh);
    let mut mesh = operandi_core::Mesh::default();
    mesh.vertices
        .extend([high, high + DVec3::X, high + DVec3::X * 0.5 + DVec3::Z]);
    mesh.faces.push(crate::tests::face(vec![0, 1, 2]));
    a.editor.scene.active_mut().unwrap().mesh = mesh.into();
    let first = a.editor.scene.items[0].id;
    a.run(Command::SelectItem(Some(first)));
    a.activate(Tool::PolygonSlice);
    draw(&mut a, &ctx, SIZE, vec![]);
    let from = near(&a, high);
    let to = screen(&a, DVec3::new(1.5, 0., 0.5));
    drag(&mut a, &ctx, from, to, Modifiers::NONE);
    let s = cut(&a).start;
    assert!(
        close(s, high),
        "background vertex, height 0.4: {s:?} ({})",
        a.status
    );
}

#[test]
fn sls_t7_end_handle_drag_snaps() {
    let ctx = Context::default();
    let mut a = polygon_slice(&ctx);
    let (from, to) = (
        screen(&a, DVec3::new(0.4, 0., 0.3)),
        screen(&a, DVec3::new(1.6, 0., 1.3)),
    );
    drag(&mut a, &ctx, from, to, Modifiers::NONE);
    snap_on(&mut a, |t| t.vertex = true);
    let end = screen(&a, cut(&a).end);
    let p3 = near(&a, DVec3::new(2., 0., 2.));
    drag(&mut a, &ctx, end, p3, Modifiers::NONE);
    let c = cut(&a);
    assert!(
        close(c.end, DVec3::new(2., 0., 2.)),
        "end {:?} ({})",
        c.end,
        a.status
    );
    assert!(
        close(c.start, ground(&a, from)),
        "start stays {:?}",
        c.start
    );
}

/// A drag of `length` m at `degrees` from a free start, with snapping on
/// and nothing ticked; returns the cut's angle and length.
fn angle_drag(a: &mut Operandi, ctx: &Context, degrees: f64) -> (f64, f64) {
    // Each drag starts 0.1 m left of the last one's start, off its handle
    // and its line (a press there would grab them instead).
    let start = match a.slice_params().unwrap().slice.polygon_slice.cuts.last() {
        Some(c) => c.start - DVec3::X * 0.1,
        None => DVec3::new(0.9, 0., 0.3),
    };
    let from = screen(a, start);
    drag(
        a,
        ctx,
        from,
        at_angle(a, start, degrees, 1.5),
        Modifiers::NONE,
    );
    let c = cut(a);
    (angle(c), (c.end - c.start).length())
}

#[test]
fn sls_t8_to_t12_angle_snap_turns_only_near_a_multiple_and_only_with_snapping_on() {
    let ctx = Context::default();
    let mut a = polygon_slice(&ctx);
    assert!(a.slice_params().unwrap().slice.polygon_slice.angle_snap);
    snap_on(&mut a, |_| {});
    // Angle 45: 37 -> 45 (length kept), 12 unchanged, 10 -> 0.
    let (deg, len) = angle_drag(&mut a, &ctx, 37.);
    assert!((deg - 45.).abs() < 1e-6, "37 -> 45: {deg}");
    assert!((len - 1.5).abs() < 0.01, "length kept: {len}");
    let (deg, _) = angle_drag(&mut a, &ctx, 12.);
    assert!((deg - 12.).abs() < 0.3, "12 unchanged: {deg}");
    let (deg, _) = angle_drag(&mut a, &ctx, 10.);
    assert!(deg.abs() < 1e-6, "10 -> 0: {deg}");
    // SLS-T10: Angle 30: 27 -> 30, 22 unchanged.
    let mut p = a.slice_params().unwrap();
    p.slice.polygon_slice.angle = 30.;
    a.slice_publish(p);
    let (deg, _) = angle_drag(&mut a, &ctx, 27.);
    assert!((deg - 30.).abs() < 1e-6, "27 -> 30: {deg}");
    let (deg, _) = angle_drag(&mut a, &ctx, 22.);
    assert!((deg - 22.).abs() < 0.3, "22 unchanged: {deg}");
    // SLS-T12: snapping on, Angle Snap off: no turning.
    let mut p = a.slice_params().unwrap();
    p.slice.polygon_slice.angle = 45.;
    p.slice.polygon_slice.angle_snap = false;
    a.slice_publish(p);
    let (deg, _) = angle_drag(&mut a, &ctx, 37.);
    assert!((deg - 37.).abs() < 0.3, "Angle Snap off: {deg}");
    // SLS-T11: snapping off, Angle Snap on: no turning.
    let mut p = a.slice_params().unwrap();
    p.slice.polygon_slice.angle_snap = true;
    a.slice_publish(p);
    a.snapping.enabled = false;
    let (deg, _) = angle_drag(&mut a, &ctx, 37.);
    assert!((deg - 37.).abs() < 0.3, "snapping off: {deg}");
}

#[test]
fn sls_t13_ctrl_holds_the_end_on_the_nearer_axis_line() {
    let ctx = Context::default();
    let mut a = polygon_slice(&ctx);
    let start = DVec3::new(0.3, 0., 0.3);
    let from = screen(&a, start);
    let p3 = at_angle(&a, start, 15., 1.5);
    drag(&mut a, &ctx, from, p3, Modifiers::CTRL);
    let c = cut(&a);
    assert!(
        (c.end.z - c.start.z).abs() < 1e-9,
        "15 deg -> along X: {c:?}"
    );
    assert!(c.end.x > c.start.x + 1., "{c:?}");
    let p3 = at_angle(&a, start, 60., 1.5);
    drag(&mut a, &ctx, from, p3, Modifiers::CTRL);
    let c = cut(&a);
    assert!(
        (c.end.x - c.start.x).abs() < 1e-9,
        "60 deg -> along Z: {c:?}"
    );
}

fn curve_slice(ctx: &Context) -> Operandi {
    let mut a = grid_app(ctx);
    a.activate(Tool::CurveSlice);
    draw(&mut a, ctx, SIZE, vec![]);
    a
}

#[test]
fn css_t1_t2_clicked_points_snap_only_with_snapping_on() {
    let ctx = Context::default();
    let mut a = curve_slice(&ctx);
    let clicks = [
        near(&a, DVec3::ZERO),
        near(&a, DVec3::new(2., 0., 0.)),
        screen(&a, DVec3::new(1.5, 0., 1.5)),
    ];
    for at in clicks {
        click(&mut a, &ctx, at);
    }
    let off = curve_points(&a);
    assert_eq!(off.len(), 3, "{}", a.status);
    assert!(close(off[0], ground(&a, clicks[0])), "CSS-T1 {:?}", off[0]);
    a.run(Command::Cancel);
    let mut a = curve_slice(&ctx);
    snap_on(&mut a, |t| t.vertex = true);
    for at in clicks {
        click(&mut a, &ctx, at);
    }
    let on = curve_points(&a);
    assert!(
        close(on[0], DVec3::ZERO),
        "CSS-T2 {:?} ({})",
        on[0],
        a.status
    );
    assert!(close(on[1], DVec3::new(2., 0., 0.)), "{:?}", on[1]);
    assert!(
        close(on[2], ground(&a, clicks[2])),
        "out of range {:?}",
        on[2]
    );
}

#[test]
fn css_t3_t4_edge_and_grid_snaps() {
    let ctx = Context::default();
    let mut a = curve_slice(&ctx);
    snap_on(&mut a, |t| t.edge = true);
    let p2 = screen(&a, DVec3::new(1., 0., 0.4)) + vec2(OFF, 0.);
    click(&mut a, &ctx, p2);
    let p = curve_points(&a)[0];
    assert!((p.x - 1.).abs() < 1e-6, "on the edge: {p:?} ({})", a.status);
    let mut a = curve_slice(&ctx);
    snap_on(&mut a, |t| t.grid = true);
    let p2 = screen(&a, DVec3::new(0.27, 0., 0.33));
    click(&mut a, &ctx, p2);
    let p = curve_points(&a)[0];
    let step = crate::grid::spacing(&a.camera, a.viewport_rect, 0, a.workplane_center());
    for v in [p.x, p.z] {
        let k = v / step;
        assert!((k - k.round()).abs() < 1e-6, "{v} on the {step} grid");
    }
}

#[test]
fn css_t5_to_t7_dragged_points_snap_where_released() {
    let ctx = Context::default();
    let mut a = curve_slice(&ctx);
    snap_on(&mut a, |t| t.vertex = true);
    let p2 = screen(&a, DVec3::new(0.5, 0., 0.5));
    click(&mut a, &ctx, p2);
    // CSS-T5: press in empty space, drag to near a vertex.
    let empty = screen(&a, DVec3::new(1.5, 0., 0.4));
    let p3 = near(&a, DVec3::new(2., 0., 1.));
    drag(&mut a, &ctx, empty, p3, Modifiers::NONE);
    let pts = curve_points(&a);
    assert_eq!(pts.len(), 2);
    assert!(
        close(pts[1], DVec3::new(2., 0., 1.)),
        "{:?} ({})",
        pts[1],
        a.status
    );
    // CSS-T6: drag an existing point onto a vertex: still 2 points. (Not
    // onto (1, 0, 1): a cut along an existing edge is refused.)
    let first = screen(&a, pts[0]);
    let p3 = near(&a, DVec3::new(0., 0., 2.));
    drag(&mut a, &ctx, first, p3, Modifiers::NONE);
    let pts = curve_points(&a);
    assert_eq!(pts.len(), 2);
    assert!(
        close(pts[0], DVec3::new(0., 0., 2.)),
        "{:?} ({})",
        pts[0],
        a.status
    );
    // CSS-T7: snapping off, the same drag lands where released.
    a.snapping.enabled = false;
    let to = near(&a, DVec3::new(1., 0., 0.));
    let p2 = screen(&a, pts[0]);
    drag(&mut a, &ctx, p2, to, Modifiers::NONE);
    let pts = curve_points(&a);
    assert!(close(pts[0], ground(&a, to)), "{:?}", pts[0]);
}

#[test]
fn sls_t15_a_vertex_in_range_beats_angle_snap() {
    let ctx = Context::default();
    let mut a = polygon_slice(&ctx);
    snap_on(&mut a, |t| t.vertex = true);
    // From a free start, the vertex (2, 0, 2) lies about 40 degrees away:
    // within Angle / 4 of 45, but the end lands on the vertex unturned.
    let start = DVec3::new(2. - 1.6 * 0.766, 0., 2. - 1.6 * 0.643);
    let from = screen(&a, start);
    let to = near(&a, DVec3::new(2., 0., 2.));
    drag(&mut a, &ctx, from, to, Modifiers::NONE);
    let c = cut(&a);
    assert!(
        close(c.end, DVec3::new(2., 0., 2.)),
        "{:?} ({})",
        c.end,
        a.status
    );
    assert!((angle(c) - 40.).abs() < 0.5, "not turned: {}", angle(c));
}

#[test]
fn sls_t16_start_handle_drag_snaps_and_the_end_stays() {
    let ctx = Context::default();
    let mut a = polygon_slice(&ctx);
    let (from, to) = (
        screen(&a, DVec3::new(0.4, 0., 0.3)),
        screen(&a, DVec3::new(1.6, 0., 1.3)),
    );
    drag(&mut a, &ctx, from, to, Modifiers::NONE);
    let end = cut(&a).end;
    snap_on(&mut a, |t| t.vertex = true);
    let start = screen(&a, cut(&a).start);
    let onto = near(&a, DVec3::ZERO);
    drag(&mut a, &ctx, start, onto, Modifiers::NONE);
    let c = cut(&a);
    assert!(
        close(c.start, DVec3::ZERO),
        "start {:?} ({})",
        c.start,
        a.status
    );
    assert!(close(c.end, end), "end stays {:?}", c.end);
    // Snapping off: the start lands where released.
    a.snapping.enabled = false;
    let start = screen(&a, c.start);
    let onto = near(&a, DVec3::new(1., 0., 0.));
    drag(&mut a, &ctx, start, onto, Modifiers::NONE);
    let s = cut(&a).start;
    assert!(close(s, ground(&a, onto)), "{s:?}");
}
