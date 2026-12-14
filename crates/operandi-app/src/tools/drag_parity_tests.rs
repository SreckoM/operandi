//! Drag-tool parity v0.2 (spec drag-tool-parity-2026-12-04, DT-03..15):
//! bevel haul rate, Ctrl fine drags, Shift new steps, middle drags after a
//! step, Edge Bevel's vertical Mitering drag, Edge-mode Ctrl+Shift
//! extrude, the Cube's right drag and Pen Merge. Original test scenes.
use crate::tests::pointer;
use crate::tools::drag_anywhere_tests::{ONE, Rig, TWO, counts};
use crate::viewport::BEVEL_HAUL_RATE;
use crate::*;

/// Metres per view point at the rig's framing (the drags' view scale).
fn per_px(rig: &Rig) -> f64 {
    rig.a.camera.distance / (rig.a.viewport_rect.height() as f64 * 0.9)
}

/// A left drag with `mods` held, in four steps.
fn drag_with(rig: &mut Rig, from: Pos2, by: Vec2, mods: Modifiers) {
    rig.frame(vec![Event::PointerMoved(from)]);
    rig.frame(vec![pointer(from, true, mods)]);
    for step in 1..=4 {
        rig.frame(vec![Event::PointerMoved(from + by * (step as f32 / 4.))]);
    }
    rig.frame(vec![pointer(from + by, false, mods)]);
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9
}

/// DT-03 (measured): Polygon Bevel's Inset moves 0.28 of the pointer.
#[test]
fn dt03_bevel_inset_hauls_at_028_of_the_pointer() {
    let mut rig = Rig::new(Mode::Polygon);
    rig.activate(Tool::Bevel);
    let corner = rig.corner();
    rig.drag(corner, vec2(100., 0.));
    let want = BEVEL_HAUL_RATE * 100. * per_px(&rig);
    assert!(
        close(rig.params().inset, want),
        "{} vs {want}",
        rig.params().inset
    );
}

/// DT-03 and DT-12 (measured): Edge Bevel's Width sideways and Mitering
/// Offset up/down, at the bevel rate (both together, DT-Q19).
#[test]
fn dt12_edge_bevel_up_drives_mitering() {
    let mut rig = Rig::new(Mode::Edge);
    rig.activate(Tool::EdgeBevel);
    let corner = rig.corner();
    rig.drag(corner, vec2(0., -100.));
    let want = BEVEL_HAUL_RATE * 100. * per_px(&rig);
    let p = rig.params();
    assert!(
        close(p.edge_bevel.support, want),
        "{}",
        p.edge_bevel.support
    );
    assert_eq!(p.chamfer.offset, 0.);
    rig.drag(corner, vec2(100., 0.));
    let p = rig.params();
    assert!(close(p.chamfer.offset, want), "{}", p.chamfer.offset);
    assert!(close(p.edge_bevel.support, want), "up/down kept");
}

/// DT-17 (measured): Smooth Shift and Thicken drive one value, Shift,
/// sideways at the bevel rate; up/down drives nothing. A drag that starts
/// upward still follows its sideways part (no lock, DT-Q19).
#[test]
fn dt17_smooth_shift_and_thicken_drive_shift_sideways_only() {
    for tool in [Tool::SmoothShift, Tool::Thicken] {
        let mut rig = Rig::new(Mode::Polygon);
        rig.activate(tool);
        let corner = rig.corner();
        // The first click starts it.
        rig.drag(corner, vec2(0., 0.));
        let start = rig.params().smooth_shift.offset;
        drag_with(&mut rig, corner, vec2(100., -30.), Modifiers::NONE);
        let want = start + BEVEL_HAUL_RATE * 100. * per_px(&rig);
        let got = rig.params().smooth_shift.offset;
        assert!(
            close(got, want),
            "{tool:?}: {got} vs {want}: {}",
            rig.a.status
        );

        let mut rig = Rig::new(Mode::Polygon);
        rig.activate(tool);
        let corner = rig.corner();
        rig.drag(corner, vec2(0., 0.));
        let before = rig.params().smooth_shift;
        drag_with(&mut rig, corner, vec2(20., -100.), Modifiers::NONE);
        let want = before.offset + BEVEL_HAUL_RATE * 20. * per_px(&rig);
        let got = rig.params().smooth_shift.offset;
        assert!(close(got, want), "{tool:?}: upward first: {got} vs {want}");
    }
}

/// DT-17 rates, DT-Q19 (lock corrected 2026-12-07): Edge and Vertex
/// Extrude drive Inset sideways and Shift up, both together, at the bevel
/// rate.
#[test]
fn dt17_edge_and_vertex_extrude_drive_both_values() {
    for (mode, tool) in [
        (Mode::Edge, Tool::EdgeExtrude),
        (Mode::Vertex, Tool::VertexExtrude),
    ] {
        let mut rig = Rig::new(mode);
        rig.activate(tool);
        let corner = rig.corner();
        drag_with(&mut rig, corner, vec2(100., -30.), Modifiers::NONE);
        let rate = BEVEL_HAUL_RATE * per_px(&rig);
        let p = rig.params();
        assert!(close(p.inset, rate * 100.), "{tool:?}: inset {}", p.inset);
        assert!(close(p.shift, rate * 30.), "{tool:?}: shift {}", p.shift);
    }
}

/// DT-18 (measured): the Inset tool's drag right insets more, left goes
/// negative, at the bevel rate.
#[test]
fn dt18_inset_drag_right_insets_more() {
    for dx in [100., -100.] {
        let mut rig = Rig::new(Mode::Polygon);
        rig.activate(Tool::Inset);
        let corner = rig.corner();
        rig.drag(corner, vec2(dx, 0.));
        let want = BEVEL_HAUL_RATE * dx as f64 * per_px(&rig);
        let got = rig.params().inset;
        assert!(close(got, want), "{dx}: {got} vs {want}: {}", rig.a.status);
    }
}

/// DT-09 (measured): Ctrl + drag off the handles is ten times finer, on
/// both values (DT-Q19).
#[test]
fn dt09_ctrl_drag_off_the_handles_is_ten_times_finer() {
    let mut rig = Rig::new(Mode::Polygon);
    rig.activate(Tool::Bevel);
    let corner = rig.corner();
    drag_with(&mut rig, corner, vec2(100., -60.), Modifiers::CTRL);
    let want = 0.1 * BEVEL_HAUL_RATE * 100. * per_px(&rig);
    let p = rig.params();
    assert!(
        close(p.inset, want),
        "{} vs {want}: {}",
        p.inset,
        rig.a.status
    );
    let want = 0.1 * BEVEL_HAUL_RATE * 60. * per_px(&rig);
    assert!(close(p.shift, want), "{} vs {want}", p.shift);
}

/// DT-10 (measured, one case): Shift + drag after a step keeps it, starts
/// a new step from zero and hauls ten times faster.
#[test]
fn dt10_shift_drag_starts_a_new_step_from_zero_ten_times_faster() {
    let mut rig = Rig::new(Mode::Polygon);
    rig.activate(Tool::Bevel);
    let corner = rig.corner();
    rig.drag(corner, vec2(50., 0.));
    assert_eq!(counts(&rig), ONE, "{}", rig.a.status);
    drag_with(&mut rig, corner, vec2(50., 0.), Modifiers::SHIFT);
    assert_eq!(counts(&rig), TWO, "{}", rig.a.status);
    let want = 10. * BEVEL_HAUL_RATE * 50. * per_px(&rig);
    let p = rig.params();
    assert!(close(p.inset, want), "{} vs {want}", p.inset);
    assert_eq!(p.shift, 0.);
}

/// DT-07 (measured): a middle drag after a Bevel step repeats it and adds
/// the drag to the value it started along, at 0.64 of the plain rate.
#[test]
fn dt07_bevel_middle_drag_adds_to_the_repeat() {
    let mut rig = Rig::new(Mode::Polygon);
    rig.activate(Tool::Bevel);
    let corner = rig.corner();
    rig.drag(corner, vec2(50., 0.));
    let first = rig.params().inset;
    rig.middle_drag(corner, vec2(100., 0.));
    assert_eq!(counts(&rig), TWO, "{}", rig.a.status);
    let want = first + 0.64 * BEVEL_HAUL_RATE * 100. * per_px(&rig);
    let p = rig.params();
    assert!((p.inset - want).abs() < 1e-6, "{} vs {want}", p.inset);
    assert_eq!(p.shift, 0.);
}

/// DT-05 (measured): after a step, Edge Bevel's middle drag changes
/// Depth on that step (one step, the Width kept).
#[test]
fn dt05_edge_bevel_middle_drag_after_a_step_keeps_one_step() {
    let mut rig = Rig::new(Mode::Edge);
    rig.activate(Tool::EdgeBevel);
    let corner = rig.corner();
    rig.drag(corner, vec2(50., 0.));
    let one = counts(&rig);
    let width = rig.params().chamfer.offset;
    assert!(width > 0., "{}", rig.a.status);
    rig.middle_drag(corner, vec2(100., 0.));
    let p = rig.params();
    assert!(
        close(p.chamfer.depth, 132.),
        "{}: {}",
        p.chamfer.depth,
        rig.a.status
    );
    assert_eq!(p.chamfer.offset, width);
    assert_eq!(counts(&rig), one);
}

/// DT-11 (measured): Ctrl+Shift drag with Move in Edge mode, off the
/// handles, extrudes the edge: a new edge moved with the pointer, joined
/// to the old one by a new quad; Move is back afterwards.
#[test]
fn dt11_ctrl_shift_drag_in_edge_mode_extrudes_the_edge() {
    let mut rig = Rig::new(Mode::Edge);
    rig.a.editor.scene.selection.edges = vec![(0, 1)].into();
    rig.frame(vec![]);
    rig.activate(Tool::Move);
    let (points, faces) = counts(&rig);
    let corner = rig.corner();
    assert_eq!(rig.a.handle_hit(corner, rig.a.viewport_rect), None);
    drag_with(
        &mut rig,
        corner,
        vec2(0., 100.),
        Modifiers::CTRL | Modifiers::SHIFT,
    );
    assert_eq!(counts(&rig), (points + 2, faces + 1), "{}", rig.a.status);
    assert_eq!(rig.tool(), Some(Tool::Move));
    let m = &rig.a.editor.scene.active().unwrap().mesh;
    let low = m.vertices.iter().map(|v| v.y).fold(f64::MAX, f64::min);
    let want = -100. * per_px(&rig);
    assert!(
        (low - want).abs() < 1e-6,
        "the new edge moved 1:1: {low} vs {want}"
    );
}

/// A right drag with no modifiers, in four steps.
fn right_drag(rig: &mut Rig, from: Pos2, by: Vec2) {
    let press = |pos, pressed| Event::PointerButton {
        pos,
        pressed,
        modifiers: Modifiers::NONE,
        button: PointerButton::Secondary,
    };
    rig.frame(vec![Event::PointerMoved(from)]);
    rig.frame(vec![press(from, true)]);
    for step in 1..=4 {
        rig.frame(vec![Event::PointerMoved(from + by * (step as f32 / 4.))]);
    }
    rig.frame(vec![press(from + by, false)]);
}

/// A Cube drawn by a left drag around the view's centre, still live.
fn drawn_cube(rig: &mut Rig) {
    rig.activate(Tool::Box);
    let centre = rig.a.viewport_rect.center();
    rig.drag(centre - vec2(60., 60.), vec2(120., 120.));
    let live = rig.a.editor.session.live.as_ref().unwrap();
    assert!(rig.a.editor.scene != live.base, "{}", rig.a.status);
}

/// DT-13 (measured): after drawing, a right drag off the shape sets all
/// three counts together at the whole-step rate; vertical does nothing.
#[test]
fn dt13_cube_right_drag_off_the_shape_sets_every_count() {
    let mut rig = Rig::new(Mode::Polygon);
    drawn_cube(&mut rig);
    let base = rig.params().segments;
    let corner = rig.corner();
    right_drag(&mut rig, corner, vec2(100., 0.));
    let steps = (100. / operandi_core::haul::feel::WHOLE_STEP_PX) as u32;
    assert_eq!(
        rig.params().segments,
        base.map(|n| n + steps),
        "{}",
        rig.a.status
    );
    let after = rig.params().segments;
    right_drag(&mut rig, corner, vec2(0., -100.));
    assert_eq!(rig.params().segments, after, "vertical does nothing");
}

/// DT-13 / DT-24: starting on the shape, or with nothing drawn, only X
/// changes, one step per 66.7 px (200 px = 3 steps).
#[test]
fn dt13_cube_right_drag_on_the_shape_or_undrawn_is_slow_x_only() {
    let steps = 3;
    let mut rig = Rig::new(Mode::Polygon);
    drawn_cube(&mut rig);
    let base = rig.params().segments;
    let centre = rig.a.viewport_rect.center();
    right_drag(&mut rig, centre, vec2(200., 0.));
    assert_eq!(rig.params().segments, [base[0] + steps, base[1], base[2]]);

    let mut rig = Rig::new(Mode::Polygon);
    rig.activate(Tool::Box);
    let base = rig.params().segments;
    let corner = rig.corner();
    right_drag(&mut rig, corner, vec2(200., 0.));
    assert_eq!(rig.params().segments, [base[0] + steps, base[1], base[2]]);
}

/// DT-24 (measured): with nothing drawn, 100 px adds one X segment,
/// 200 px three and 300 px four (X = 1 + floor(px / 66.7) from 1).
#[test]
fn dt24_cube_slow_steps_follow_the_measured_samples() {
    for (px, added) in [(100., 1), (200., 3), (300., 4)] {
        let mut rig = Rig::new(Mode::Polygon);
        rig.activate(Tool::Box);
        let base = rig.params().segments;
        let corner = rig.corner();
        right_drag(&mut rig, corner, vec2(px, 0.));
        assert_eq!(rig.params().segments[0], base[0] + added, "{px} px");
    }
}

/// The Pen's draft points after a click at `at`.
fn pen_click(rig: &mut Rig, at: Pos2) -> Vec<DVec3> {
    rig.frame(vec![Event::PointerMoved(at)]);
    rig.frame(vec![pointer(at, true, Modifiers::NONE)]);
    rig.frame(vec![pointer(at, false, Modifiers::NONE)]);
    let draft = rig.a.editor.session.pen_draft.as_ref().expect("Pen draft");
    draft.points().to_vec()
}

/// DT-15 / DT-25 (measured): with Merge on, a click within about 25 px of a mesh point
/// lands exactly on it; off, or farther away, the click lands where it is.
#[test]
fn dt15_pen_merge_puts_a_near_click_on_the_mesh_point() {
    use crate::viewport::pen_merge::PEN_MERGE_PX;
    for (merge, off, lands) in [
        (true, PEN_MERGE_PX - 2., true),
        (true, PEN_MERGE_PX + 3., false),
        (false, 2., false),
    ] {
        let mut rig = Rig::new(Mode::Polygon);
        rig.a.execute("tool.set prim.pen on");
        rig.a.run(Command::PenOptions(PenOptions {
            merge,
            ..rig.a.editor.session.pen_draft.as_ref().unwrap().options()
        }));
        rig.frame(vec![]);
        let point = rig.a.editor.scene.active().unwrap().mesh.vertices[0];
        let world = rig
            .a
            .editor
            .scene
            .world_matrix(rig.a.editor.scene.active().unwrap().id)
            .unwrap()
            .transform_point3(point);
        let (at, _) = rig.a.camera.project(world, rig.a.viewport_rect).unwrap();
        let points = pen_click(&mut rig, at + vec2(off, 0.));
        let last = *points.last().unwrap();
        assert_eq!(
            last == world,
            lands,
            "merge {merge}, {off} px: {last} vs {world}"
        );
    }
}

/// DT-20 (measured): Ctrl+Shift drag off the handles with Rotate, Scale or
/// Transform in Edge mode extrudes the edge too, and the tool is back
/// afterwards.
#[test]
fn dt20_ctrl_shift_rotate_scale_transform_extrude_in_edge_mode() {
    for tool in [Tool::Rotate, Tool::Scale, Tool::Transform] {
        let mut rig = Rig::new(Mode::Edge);
        // Two edges, so the turn's centre is off each of them (turning one
        // edge about its own middle makes a self-crossing quad, which
        // Edge Extend refuses).
        rig.a.editor.scene.selection.edges = vec![(5, 6), (9, 10)].into();
        rig.frame(vec![]);
        rig.activate(tool);
        let (points, faces) = counts(&rig);
        let corner = rig.corner();
        // Rotate turns them about the axis across the view and Transform
        // moves them down (an up/down drag), so each new edge leaves its
        // old line.
        let by = if tool != Tool::Scale {
            vec2(0., 100.)
        } else {
            vec2(100., 0.)
        };
        drag_with(&mut rig, corner, by, Modifiers::CTRL | Modifiers::SHIFT);
        assert_eq!(
            counts(&rig),
            (points + 4, faces + 2),
            "{tool:?}: {}",
            rig.a.status
        );
        assert_eq!(rig.tool(), Some(tool));
        assert_eq!(rig.a.editor.session.extend_drag_return, None);
        // The new edge was transformed: it isn't where the old one is.
        let m = &rig.a.editor.scene.active().unwrap().mesh;
        let old = [5, 6, 9, 10].map(|v| m.vertices[v]);
        let moved = m.vertices[points..]
            .iter()
            .all(|v| old.iter().all(|o| v.distance(*o) > 1e-6));
        assert!(moved, "{tool:?}");
    }
}

/// DT-23 (measured): Ctrl+Shift drag with Move in Vertex mode copies
/// nothing; the point moves along its edge closest to the drag on screen,
/// by the whole drag length.
#[test]
fn dt23_ctrl_shift_move_in_vertex_mode_slides_along_an_edge() {
    for (by, along) in [
        (vec2(100., 0.), DVec3::X),
        (vec2(0., -100.), DVec3::Y),
        (vec2(100., -50.), DVec3::X),
        (vec2(-100., 30.), -DVec3::X),
    ] {
        let mut rig = Rig::new(Mode::Vertex);
        rig.activate(Tool::Move);
        let before = counts(&rig);
        let start = rig.a.editor.scene.active().unwrap().mesh.vertices[5];
        let corner = rig.corner();
        drag_with(&mut rig, corner, by, Modifiers::CTRL | Modifiers::SHIFT);
        assert_eq!(counts(&rig), before, "{by:?}: nothing copied");
        assert_eq!(rig.tool(), Some(Tool::Move));
        let at = rig.a.editor.scene.active().unwrap().mesh.vertices[5];
        let want = start + along * by.length() as f64 * per_px(&rig);
        assert!(
            at.distance(want) < 1e-6,
            "{by:?}: {at} vs {want}: {}",
            rig.a.status
        );
    }
}

/// DT-20 (measured, DT-Q18): Rotate's plain free drag turns 30 degrees
/// per 100 px, and Scale's uniform drag grows 100 % to 132 %.
#[test]
fn dt20_rotate_and_scale_plain_drags_match_the_measured_rates() {
    let start = pos2(400., 300.);
    let mut rig = Rig::new(Mode::Polygon);
    rig.activate(Tool::Rotate);
    let (base, r) = (rig.params(), rig.a.viewport_rect);
    rig.a.update_handle(
        crate::viewport::FREE_HANDLE,
        base,
        start,
        start + vec2(100., 0.),
        Tool::Rotate,
        r,
    );
    let turned = rig.params().delta.abs().max_element();
    assert!((turned - 30.).abs() < 1e-6, "{turned}: {}", rig.a.status);

    let mut rig = Rig::new(Mode::Polygon);
    rig.activate(Tool::Scale);
    let (base, r) = (rig.params(), rig.a.viewport_rect);
    rig.a.update_handle(
        crate::viewport::SCALE_UNIFORM_HANDLE,
        base,
        start,
        start + vec2(100., 0.),
        Tool::Scale,
        r,
    );
    let scaled = rig.params().delta;
    assert!(
        (scaled - DVec3::splat(1.32)).abs().max_element() < 1e-6,
        "{scaled}: {}",
        rig.a.status
    );
}

/// PF-04 (tester video): Radial Align's left drag off the handles sets
/// Radius sideways, from the measured radius when Radius is 0 (DP-11), and
/// Start Angle up and down; Weight is left to the middle drag.
#[test]
fn pf04_radial_align_left_drag_sets_radius_and_start_angle() {
    let mut rig = Rig::new(Mode::Polygon);
    rig.activate(Tool::RadialAlign);
    let measured = {
        let live = rig.a.editor.session.live.as_ref().unwrap();
        let mesh = &live.base.active().unwrap().mesh;
        operandi_core::deform_finish::radial_measured_radius(mesh, &live.base.selection).unwrap()
    };
    let weight = rig.params().radial_align.weight;
    let corner = rig.corner();
    rig.drag(corner, vec2(100., 0.));
    let o = rig.params().radial_align;
    let want = measured + 100. * per_px(&rig);
    assert!((o.radius - want).abs() < 1e-6, "{} vs {want}", o.radius);
    assert_eq!(o.start_angle, 0.);
    assert_eq!(o.weight, weight, "the left drag leaves Weight alone");
    rig.drag(corner, vec2(0., -40.));
    let o = rig.params().radial_align;
    let want = 40. * operandi_core::haul::feel::DEGREES_PER_PX;
    assert!((o.start_angle - want).abs() < 1e-9, "{}", o.start_angle);
}

/// PF-11c (probed 2026-12-14): Push shows one arrow along the selection's
/// normal, labelled Distance; dragging it out pushes out.
#[test]
fn pf11_push_arrow_sets_distance() {
    let mut rig = Rig::new(Mode::Polygon);
    // Seen from the front the arrow points straight at the camera.
    rig.a.camera.view = View::Perspective;
    rig.activate(Tool::Push);
    rig.frame(vec![]);
    let r = rig.a.viewport_rect;
    let before = rig.params().shift;
    let handles = rig.a.handles(r);
    assert_eq!(handles.len(), 1, "{handles:?}");
    let (id, base, tip, label) = handles[0].clone();
    assert_eq!((id, label.as_str()), (0, "Distance"));
    let out = (tip - base).normalized() * 40.;
    rig.drag(tip, out);
    assert!(rig.params().shift > before, "{}", rig.params().shift);
}

/// PF-11a (probed 2026-12-14): a click places Radial Align's centre
/// handle; then a centre gizmo and an edge point show. The edge point
/// changes Radius only; the X arrow moves the centre along X (it steers
/// the handles only, TX-07).
#[test]
fn pf11a_radial_align_click_sets_the_centre_and_handles_drag() {
    let mut rig = Rig::new(Mode::Polygon);
    rig.a.camera.view = View::Perspective;
    rig.activate(Tool::RadialAlign);
    rig.frame(vec![]);
    let r = rig.a.viewport_rect;
    let ids = |rig: &Rig| -> Vec<usize> { rig.a.handles(r).iter().map(|h| h.0).collect() };
    assert!(ids(&rig).is_empty(), "no handles before the click");
    let corner = rig.corner();
    rig.drag(corner, vec2(0., 0.));
    rig.frame(vec![]);
    let o = rig.params().radial_align;
    let center = rig
        .params()
        .hands_on
        .radial_center
        .expect("the click places the centre");
    assert!(
        ids(&rig).contains(&100) && ids(&rig).contains(&104),
        "{:?}",
        ids(&rig)
    );
    // The edge point: Radius changes, Start Angle and the centre don't.
    let edge = rig.a.handles(r).into_iter().find(|h| h.0 == 104).unwrap();
    let out = (edge.2 - edge.1).normalized() * 30.;
    rig.drag(edge.2, out);
    let after = rig.params().radial_align;
    assert!(after.radius > 0., "{}", after.radius);
    assert_eq!(after.start_angle, o.start_angle);
    assert_eq!(rig.params().hands_on.radial_center, Some(center));
    // The X arrow moves the centre along X only.
    rig.frame(vec![]);
    let x = rig.a.handles(r).into_iter().find(|h| h.0 == 101).unwrap();
    let along = (x.2 - x.1).normalized() * 30.;
    rig.drag(x.2, along);
    let moved = rig.params().hands_on.radial_center.unwrap();
    assert!(moved.x > center.x, "{moved} vs {center}");
    assert!((moved.y - center.y).abs() < 1e-9 && (moved.z - center.z).abs() < 1e-9);
}
