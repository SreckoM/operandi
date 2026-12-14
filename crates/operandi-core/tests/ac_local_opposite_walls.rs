//! Jason's hands-on report (2026-11-28): a plain cube, Polygons, Symmetry
//! off, Local, its two opposite X walls selected. Dragging the ring whose
//! axis is the direction the walls share leaned them opposite ways (a
//! wedge); he expected both to lean the same way (a sheared box).
//!
//! The cause was Local's axes rule (AC-Q5): a wall's X went on its outward
//! normal with Y kept up, so the wall facing −X got the opposite Z of the
//! one facing +X. Since AFS-12 / AFS-15 (2026-12-14) both walls take the
//! same Selection-style frame and Rotate turns both about the world axes.
use glam::{DMat3, DQuat, DVec3, dvec3};
use operandi_core::pivot_service::Role;
use operandi_core::*;

/// A 1 m cube at the origin, or a box of `size`.
fn editor(size: DVec3) -> Editor {
    let mut e = Editor::default();
    e.dispatch(Command::NewMesh).unwrap();
    e.scene.active_mut().unwrap().mesh = cube_geometry(DVec3::ZERO, size).unwrap().into();
    e.synchronize_identities().unwrap();
    e.dispatch(Command::Mode(Mode::Polygon)).unwrap();
    e.dispatch(Command::ActionContext(ActionContext::LOCAL))
        .unwrap();
    e
}

/// The cube's polygon facing `normal`.
fn facing(e: &Editor, normal: DVec3) -> u32 {
    let mesh = &e.scene.active().unwrap().mesh;
    (0..mesh.faces.len())
        .find(|&f| mesh.normal(f).normalize().distance(normal) < 1e-9)
        .unwrap() as u32
}

fn close(a: DVec3, b: DVec3, what: &str) {
    assert!(a.distance(b) < 1e-9, "{what}: {a} != {b}");
}

fn points(e: &Editor) -> Vec<DVec3> {
    e.scene.active().unwrap().mesh.vertices.to_vec()
}

/// The three pairs of opposite walls: the outward normal of the first.
/// Since AFS-12 / AFS-15 (2026-12-14) both walls of a pair take the same
/// frame (a square wall's Selection-style frame: Z across it with its
/// largest part positive), so their turn relative to the first wall is
/// the identity and Rotate turns both about the world axes.
const PAIRS: [DVec3; 3] = [DVec3::X, DVec3::Z, DVec3::Y];

/// Each wall's frame: Z across the wall along +normal (both walls the
/// same), X along the wall, Y = Z × X; under Rotate both turn about the
/// world axes (AFS-12: Q = R_wall · R_firstᵀ = identity). The handle sits on
/// the last-selected wall.
#[test]
fn opposite_walls_share_their_frame() {
    for normal in PAIRS {
        for last in [normal, -normal] {
            let mut e = editor(DVec3::ONE);
            e.scene.selection.faces = vec![facing(&e, -last), facing(&e, last)].into();
            e.dispatch(Command::Activate(Tool::Move)).unwrap();
            let pivots = e.live_pivots().unwrap().unwrap();
            assert_eq!(pivots.primary, None, "Symmetry is off");
            let groups = &pivots.items[0].groups;
            assert_eq!(groups.len(), 2, "two walls, two clusters");
            for group in groups {
                close(group.frame.basis.z_axis, normal, "Z along +normal");
                assert!(group.frame.basis.x_axis.dot(normal).abs() < 1e-9);
                close(
                    group.frame.basis.x_axis,
                    groups[0].frame.basis.x_axis,
                    "same X",
                );
                assert!(group.targets.iter().all(|t| t.role == Role::Primary));
            }
            let handle = e.handle_frame().unwrap();
            close(handle.center, last * 0.5, "on the last-selected wall");
            e.dispatch(Command::Drop).unwrap();
            e.dispatch(Command::Activate(Tool::Rotate)).unwrap();
            let pivots = e.live_pivots().unwrap().unwrap();
            for group in &pivots.items[0].groups {
                assert_eq!(group.frame.basis, DMat3::IDENTITY, "world axes");
            }
        }
    }
}

/// The acceptance case, typed: Rotate X turns both walls the same way
/// about world X (AFS-12, both walls' turn is the identity), each about its
/// own middle. The two walls stay parallel (a sheared box, not a wedge).
/// Whichever wall was picked last.
#[test]
fn rotate_turns_both_walls_the_same_way() {
    for normal in PAIRS {
        for last in [normal, -normal] {
            let mut e = editor(DVec3::ONE);
            let walls = [facing(&e, -last), facing(&e, last)];
            e.scene.selection.faces = walls.to_vec().into();
            let before = points(&e);
            e.dispatch(Command::Activate(Tool::Rotate)).unwrap();
            let mut p = e.session.live.as_ref().unwrap().params.clone();
            p.delta = dvec3(25., 0., 0.);
            e.dispatch(Command::Preview(p)).unwrap();
            let during = points(&e);
            e.dispatch(Command::Drop).unwrap();
            let after = points(&e);
            assert_eq!(during, after, "the preview is the dropped result");
            let turn = DQuat::from_axis_angle(DVec3::X, 25f64.to_radians());
            let mesh = e.scene.active().unwrap().mesh.clone();
            for (wall, out) in walls.into_iter().zip([-last, last]) {
                for &v in &mesh.faces[wall as usize].vertices {
                    let centre = out * 0.5;
                    close(
                        after[v as usize],
                        centre + turn * (before[v as usize] - centre),
                        &format!("wall facing {out}, point {v}"),
                    );
                }
            }
            // Sheared, not a wedge: the walls' normals still oppose.
            let (a, b) = (
                mesh.normal(walls[0] as usize).normalize(),
                mesh.normal(walls[1] as usize).normalize(),
            );
            close(a, -b, "the walls stay parallel");
            e.dispatch(Command::Undo).unwrap();
            assert_eq!(points(&e), before, "undo");
            e.dispatch(Command::Redo).unwrap();
            assert_eq!(points(&e), after, "redo");
        }
    }
}

/// Walls that aren't square take the same axes: a tall wall facing X gets
/// its level direction for X (the item's Z), not its longer upright one.
#[test]
fn a_tall_wall_facing_x_takes_its_level_direction() {
    let mut e = editor(dvec3(1., 3., 2.));
    for out in [DVec3::X, -DVec3::X] {
        e.scene.selection.faces = vec![facing(&e, out)].into();
        let frame = e.pivot_request(&e.scene, Tool::Move).resolve().unwrap();
        // AFS-04 part 1 (one open patch: the Selection frame): X along
        // its longest side (item Y), Z across it with its largest part
        // positive, the same on both walls (was X level, Z out).
        close(frame.handle.basis.x_axis, DVec3::Y, "X along the tall side");
        close(frame.handle.basis.z_axis, DVec3::X, "Z toward +X");
    }
}

/// The frames of the everyday cases, so a change to them is seen: a floor
/// polygon, a wall facing Z, a slope.
#[test]
fn everyday_local_frames() {
    let mut e = editor(dvec3(2., 1., 1.));
    let axes = |e: &mut Editor, out: DVec3| {
        e.scene.selection.faces = vec![facing(e, out)].into();
        e.pivot_request(&e.scene, Tool::Move)
            .resolve()
            .unwrap()
            .handle
            .basis
    };
    // The top: Z up, X along the item's X (also its longer side).
    let top = axes(&mut e, DVec3::Y);
    close(top.x_axis, DVec3::X, "top X");
    close(top.y_axis, -DVec3::Z, "top Y");
    close(top.z_axis, DVec3::Y, "top Z");
    // The front wall: Z toward the viewer, X to the right, Y up.
    let front = axes(&mut e, DVec3::Z);
    assert_eq!(front, DMat3::IDENTITY);
    // The back wall: the same frame as the front (AFS-04 part 1: Z's
    // largest part positive; it pointed out of the box, -Z, before).
    let back = axes(&mut e, -DVec3::Z);
    assert_eq!(back, DMat3::IDENTITY);
}

/// AFS-12 rule 1: a piece's turn frame R = [X, Z, X × Z] of its own frame.
fn turn_frame(f: DMat3) -> DMat3 {
    DMat3::from_cols(f.x_axis, f.z_axis, f.x_axis.cross(f.z_axis))
}

/// Two mirror-image roof slopes that only meet at the ridge (two pieces).
/// Each has its own frame (AFS-15, flat: X along the ridge, Z across it
/// with its largest part positive). AFS-12: Move goes along Q · the first
/// slope's frame, which is each slope's own; Rotate turns the first slope
/// about the world axes and the second about Q = R_2 · R_1ᵀ.
#[test]
fn roof_slopes_turn_relative_to_the_first() {
    let quad = |v: [u32; 4]| Face {
        vertices: v.to_vec(),
        uv: None,
        material: "Default".into(),
        smooth: false,
        part: None,
        material_label: None,
    };
    let mut e = editor(DVec3::ONE);
    e.scene.active_mut().unwrap().mesh = Mesh {
        vertices: vec![
            dvec3(-1., 0., 0.),
            dvec3(-1., 0., 3.),
            dvec3(0., 2., 3.),
            dvec3(0., 2., 0.),
            dvec3(1., 0., 0.),
            dvec3(0., 2., 0.),
            dvec3(0., 2., 3.),
            dvec3(1., 0., 3.),
        ],
        faces: vec![quad([0, 1, 2, 3]), quad([4, 5, 6, 7])].into(),
        ..Default::default()
    }
    .into();
    e.synchronize_identities().unwrap();
    e.scene.selection.faces = vec![0, 1].into();
    let before = points(&e);
    // Each slope's own frame: X along the ridge (+Z), Z across it.
    let own = |n: DVec3| {
        let z = n.normalize();
        DMat3::from_cols(DVec3::Z, z.cross(DVec3::Z), z)
    };
    let (first, second) = (own(dvec3(2., -1., 0.)), own(dvec3(2., 1., 0.)));
    e.dispatch(Command::Activate(Tool::Move)).unwrap();
    let pivots = e.live_pivots().unwrap().unwrap();
    for (group, f) in pivots.items[0].groups.iter().zip([first, second]) {
        for (a, b) in [
            (group.frame.basis.x_axis, f.x_axis),
            (group.frame.basis.y_axis, f.y_axis),
            (group.frame.basis.z_axis, f.z_axis),
        ] {
            close(a, b, "Move frame");
        }
    }
    e.dispatch(Command::Drop).unwrap();
    e.dispatch(Command::Activate(Tool::Rotate)).unwrap();
    let mut p = e.session.live.as_ref().unwrap().params.clone();
    p.delta = dvec3(0., 20., 0.);
    e.dispatch(Command::Preview(p)).unwrap();
    let after = points(&e);
    let q = turn_frame(second) * turn_frame(first).transpose();
    let turn_y = DQuat::from_axis_angle(DVec3::Y, 20f64.to_radians());
    for (centre, slope, axes) in [
        (dvec3(-0.5, 1., 1.5), 0..4, DMat3::IDENTITY),
        (dvec3(0.5, 1., 1.5), 4..8, q),
    ] {
        for v in slope {
            let want = centre + axes * (turn_y * (axes.transpose() * (before[v] - centre)));
            close(after[v], want, "turn");
        }
    }
}

/// With Symmetry X on, the same selection is a mirrored pair (S-09): the
/// − wall takes the mirror image, so here the walls do lean opposite ways.
#[test]
fn symmetry_x_still_mirrors_the_walls() {
    let mut e = editor(DVec3::ONE);
    e.dispatch(Command::Symmetry(Symmetry::x())).unwrap();
    e.scene.selection.faces = vec![facing(&e, -DVec3::X), facing(&e, DVec3::X)].into();
    e.dispatch(Command::Activate(Tool::Rotate)).unwrap();
    let mut p = e.session.live.as_ref().unwrap().params.clone();
    p.delta = dvec3(25., 0., 0.);
    e.dispatch(Command::Preview(p)).unwrap();
    for v in points(&e) {
        let twin = dvec3(-v.x, v.y, v.z);
        assert!(
            points(&e).iter().any(|w| w.distance(twin) < 1e-9),
            "{v} has its mirror image"
        );
    }
}
