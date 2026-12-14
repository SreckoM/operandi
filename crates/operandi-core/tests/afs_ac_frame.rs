//! AFS-02, AFS-03 and AFS-04 parts 1-2 (Action Center + falloff sweep,
//! 2026-12-14): the Selection frame's signs, worked out in the item's own
//! space; the Selection family's centre from the world-space box; Local's
//! frame for an open patch and for a whole closed piece. Every test goes
//! through the editor's own transform path: choose the Action Center,
//! activate the tool, type values, drop.
use glam::{DMat3, DMat4, DVec3, dvec3};
use operandi_core::*;

/// The spec's tolerance for measured positions.
const TOL: f64 = 1e-4;

fn close(a: DVec3, b: DVec3, what: &str) {
    assert!(a.distance(b) < TOL, "{what}: {a} != {b}");
}

/// A box of `size` at the origin, turned `turn_y` degrees about Y, in
/// `mode`, with the Action Center `center` and `axis`.
fn editor(size: DVec3, turn_y: f64, mode: Mode, context: ActionContext) -> Editor {
    let mut e = Editor::default();
    e.dispatch(Command::NewMesh).unwrap();
    e.scene.active_mut().unwrap().mesh = cube_geometry(DVec3::ZERO, size).unwrap().into();
    e.scene.active_mut().unwrap().transform.rotation = dvec3(0., turn_y.to_radians(), 0.);
    e.synchronize_identities().unwrap();
    e.dispatch(Command::Mode(mode)).unwrap();
    e.dispatch(Command::ActionContext(context)).unwrap();
    e
}

const SELECTION: ActionContext = ActionContext {
    center: CenterMode::Selection,
    axis: AxisOrientation::Selection,
};

fn world(e: &Editor) -> DMat4 {
    e.scene.world_matrix(e.scene.active().unwrap().id).unwrap()
}

/// The box's polygon whose item-space normal is `normal`.
fn facing(e: &Editor, normal: DVec3) -> u32 {
    let mesh = &e.scene.active().unwrap().mesh;
    (0..mesh.faces.len())
        .find(|&f| mesh.normal(f).normalize().distance(normal) < 1e-9)
        .unwrap() as u32
}

/// World positions of every point.
fn points(e: &Editor) -> Vec<DVec3> {
    let w = world(e);
    e.scene
        .active()
        .unwrap()
        .mesh
        .vertices
        .iter()
        .map(|&p| w.transform_point3(p))
        .collect()
}

/// Activates `tool`, types `delta`, drops; checks the preview is the
/// dropped result and that undo / redo agree. Returns world positions
/// before and after.
fn typed(e: &mut Editor, tool: Tool, delta: DVec3) -> (Vec<DVec3>, Vec<DVec3>) {
    let before = points(e);
    e.dispatch(Command::Activate(tool)).unwrap();
    let mut p = e.session.live.as_ref().unwrap().params.clone();
    p.delta = delta;
    e.dispatch(Command::Preview(p)).unwrap();
    let during = points(e);
    e.dispatch(Command::Drop).unwrap();
    let after = points(e);
    assert_eq!(during, after, "the preview is the dropped result");
    e.dispatch(Command::Undo).unwrap();
    assert_eq!(points(e), before, "undo");
    e.dispatch(Command::Redo).unwrap();
    assert_eq!(points(e), after, "redo");
    (before, after)
}

/// AFS-02 rule 3: a patch facing down gets Z with its largest part
/// positive (up), as one facing up does; the polygons' facing no longer
/// picks Z's side. Typed Move Z 0.1 lifts the bottom of a long box.
#[test]
fn selection_z_points_up_on_a_patch_facing_down() {
    for normal in [-DVec3::Y, DVec3::Y] {
        let mut e = editor(dvec3(4., 2., 1.), 0., Mode::Polygon, SELECTION);
        e.scene.selection.faces = vec![facing(&e, normal)].into();
        let (before, after) = typed(&mut e, Tool::Move, dvec3(0., 0., 0.1));
        let mesh = &e.scene.active().unwrap().mesh;
        let face = &mesh.faces[facing(&e, normal) as usize].vertices;
        for &v in face {
            let v = v as usize;
            close(after[v] - before[v], dvec3(0., 0.1, 0.), "Move Z goes up");
        }
    }
}

/// AFS-02 rule 1: the frame is worked out in the item's own space and
/// turns with the item. On a box turned 120° about Y, the long bottom
/// face's X is the item's X in the world (its world X part is negative;
/// the old world-sign rule flipped it).
#[test]
fn selection_frame_turns_with_the_item() {
    let mut e = editor(dvec3(4., 2., 1.), 120., Mode::Polygon, SELECTION);
    let item_x = DMat3::from_mat4(world(&e)) * DVec3::X;
    assert!(item_x.x < -0.4, "the turn puts item X toward world -X");
    e.scene.selection.faces = vec![facing(&e, -DVec3::Y)].into();
    e.dispatch(Command::Activate(Tool::Move)).unwrap();
    let frame = e.session.live.as_ref().unwrap().action_frame.unwrap();
    close(frame.basis.x_axis, item_x.normalize(), "frame X");
    close(frame.basis.z_axis, DVec3::Y, "frame Z");
    e.dispatch(Command::Drop).unwrap();
    let (before, after) = typed(&mut e, Tool::Move, dvec3(0.1, 0., 0.));
    let moved = (0..before.len())
        .filter(|&v| before[v].distance(after[v]) > 1e-9)
        .count();
    assert_eq!(moved, 4, "the bottom face's corners");
    for v in 0..before.len() {
        if before[v].distance(after[v]) > 1e-9 {
            close(after[v] - before[v], item_x * 0.1, "Move X along item X");
        }
    }
}

/// AFS-02 for a vertex selection: X along the largest spread with its
/// largest part positive, Z the least spread likewise, Y = Z × X. Three
/// corners of a 2×4×6 box spread most along (0, -2, 6) (seen from the
/// first point), whose largest part (Z) is positive.
#[test]
fn selection_vertex_frame_signs() {
    let mut e = editor(dvec3(2., 4., 6.), 0., Mode::Vertex, SELECTION);
    let mesh = e.scene.active().unwrap().mesh.clone();
    let find = |p: DVec3| {
        mesh.vertices
            .iter()
            .position(|&q| q.distance(p) < 1e-9)
            .unwrap() as u32
    };
    e.scene.selection.vertices = vec![
        find(dvec3(1., 2., -3.)),
        find(dvec3(1., -2., 3.)),
        find(dvec3(-1., -2., 3.)),
    ]
    .into();
    e.dispatch(Command::Activate(Tool::Move)).unwrap();
    let f = e.session.live.as_ref().unwrap().action_frame.unwrap().basis;
    for (axis, name) in [(f.x_axis, "X"), (f.z_axis, "Z")] {
        let parts = axis.to_array();
        let largest = parts
            .iter()
            .copied()
            .max_by(|a, b| a.abs().total_cmp(&b.abs()))
            .unwrap();
        assert!(largest > 0., "{name} {axis}: largest part positive");
    }
    assert!(f.x_axis.z > 0.7, "X runs mostly along +Z: {}", f.x_axis);
    close(f.y_axis, f.z_axis.cross(f.x_axis), "Y = Z × X");
}

/// AFS-03: on a turned item, Selection, Selection Center Auto Axis and
/// Selection Border (with no border edge) centre on the middle of the
/// selection's box measured in world space. Typed Scale 200% leaves that
/// point where it is.
#[test]
fn selection_centre_is_the_world_box_middle_on_a_turned_item() {
    let centres = [
        CenterMode::Selection,
        CenterMode::SelectionAutoAxis,
        CenterMode::SelectionBorder,
    ];
    for center in centres {
        let context = ActionContext {
            center,
            axis: AxisOrientation::Selection,
        };
        let mut e = editor(dvec3(2., 2., 2.), 30., Mode::Vertex, context);
        let mesh = e.scene.active().unwrap().mesh.clone();
        let find = |p: DVec3| {
            mesh.vertices
                .iter()
                .position(|&q| q.distance(p) < 1e-9)
                .unwrap() as u32
        };
        let chosen = [dvec3(1., 1., 1.), dvec3(1., 1., -1.), dvec3(-1., 1., 1.)];
        e.scene.selection.vertices = chosen.map(find).to_vec().into();
        let w = world(&e);
        let (lo, hi) = chosen.iter().map(|&p| w.transform_point3(p)).fold(
            (DVec3::splat(f64::INFINITY), DVec3::splat(f64::NEG_INFINITY)),
            |(lo, hi), p| (lo.min(p), hi.max(p)),
        );
        let middle = (lo + hi) / 2.;
        let item_middle = w.transform_point3(dvec3(0., 1., 0.));
        assert!(
            middle.distance(item_middle) > 0.1,
            "the two boxes differ on a turned item"
        );
        e.dispatch(Command::Activate(Tool::Move)).unwrap();
        let frame = e.session.live.as_ref().unwrap().action_frame.unwrap();
        close(frame.center, middle, &format!("{center:?} centre"));
        e.dispatch(Command::Drop).unwrap();
        let (before, after) = typed(&mut e, Tool::Scale, dvec3(2., 2., 2.));
        for p in chosen {
            let v = find(p) as usize;
            close(
                after[v],
                middle + (before[v] - middle) * 2.,
                &format!("{center:?}: scaled about the world box middle"),
            );
        }
    }
}

/// AFS-04 part 2: under Local, a whole closed piece (every polygon
/// selected) and an unselected mesh take X = item Z, Y = item X, Z = item
/// Y. Measured: Move (0.1, 0.2, 0.4) moves every point by (0.2, 0.4, 0.1).
#[test]
fn local_whole_closed_piece_moves_on_the_fixed_frame() {
    for whole_selected in [true, false] {
        let mut e = editor(dvec3(2., 2., 2.), 0., Mode::Polygon, ActionContext::LOCAL);
        if whole_selected {
            let count = e.scene.active().unwrap().mesh.faces.len() as u32;
            e.scene.selection.faces = (0..count).collect::<Vec<_>>().into();
        }
        let (before, after) = typed(&mut e, Tool::Move, dvec3(0.1, 0.2, 0.4));
        for v in 0..before.len() {
            close(after[v] - before[v], dvec3(0.2, 0.4, 0.1), "moved");
        }
    }
}

/// AFS-04 part 2 on two separate boxes in one mesh, nothing selected:
/// each box is its own closed piece and moves by (0.2, 0.4, 0.1).
#[test]
fn local_unselected_two_box_mesh() {
    let mut e = editor(dvec3(2., 2., 2.), 0., Mode::Polygon, ActionContext::LOCAL);
    let mut mesh = cube_geometry(DVec3::ZERO, dvec3(2., 2., 2.)).unwrap();
    let second = cube_geometry(dvec3(4., 0., 0.), dvec3(1., 2., 3.)).unwrap();
    let base = mesh.vertices.len() as u32;
    mesh.vertices.extend(second.vertices.iter().copied());
    for face in second.faces.iter() {
        let mut face = face.clone();
        face.vertices.iter_mut().for_each(|v| *v += base);
        mesh.faces.push(face);
    }
    e.scene.active_mut().unwrap().mesh = mesh.into();
    e.synchronize_identities().unwrap();
    let (before, after) = typed(&mut e, Tool::Move, dvec3(0.1, 0.2, 0.4));
    for v in 0..before.len() {
        close(after[v] - before[v], dvec3(0.2, 0.4, 0.1), "moved");
    }
}

/// AFS-04 part 1: one open patch of polygons under Local takes the
/// Selection frame, signs included: the long bottom face's Z points up
/// (Operandi used its averaged normal, down). Typed Move Z 0.1 lifts it,
/// and the Local cluster's frame equals the Selection frame.
#[test]
fn local_open_patch_takes_the_selection_frame() {
    let mut e = editor(dvec3(4., 2., 1.), 0., Mode::Polygon, SELECTION);
    let bottom = facing(&e, -DVec3::Y);
    e.scene.selection.faces = vec![bottom].into();
    e.dispatch(Command::Activate(Tool::Move)).unwrap();
    let selection = e.session.live.as_ref().unwrap().action_frame.unwrap().basis;
    e.dispatch(Command::Drop).unwrap();
    e.dispatch(Command::ActionContext(ActionContext::LOCAL))
        .unwrap();
    e.dispatch(Command::Activate(Tool::Move)).unwrap();
    let pivots = e.live_pivots().unwrap().unwrap();
    let group = &pivots.items[0].groups[0];
    for (a, b, axis) in [
        (group.frame.basis.x_axis, selection.x_axis, "X"),
        (group.frame.basis.y_axis, selection.y_axis, "Y"),
        (group.frame.basis.z_axis, selection.z_axis, "Z"),
    ] {
        close(a, b, &format!("Local {axis} is Selection's"));
    }
    e.dispatch(Command::Drop).unwrap();
    let (before, after) = typed(&mut e, Tool::Move, dvec3(0., 0., 0.1));
    let mesh = &e.scene.active().unwrap().mesh;
    for &v in &mesh.faces[bottom as usize].vertices {
        let v = v as usize;
        close(after[v] - before[v], dvec3(0., 0.1, 0.), "Move Z goes up");
    }
}
