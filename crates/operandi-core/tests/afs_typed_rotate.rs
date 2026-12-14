//! AFS-01, AFS-05 and AFS-04 part 3 (Action Center + falloff sweep,
//! 2026-12-14): Rotate under the Selection, Selection Border and Local
//! Action Centers turns about world axes through the frame's centre (typed
//! values and the handle, AFS-Q1); Automatic's centre under Symmetry keeps
//! a one-side patch's points on the plane; a lone point's Local frame.
//! Every test goes through the editor's own transform path.
use glam::{DMat3, DMat4, DQuat, DVec3, dvec3};
use operandi_core::*;

/// The spec's tolerance for measured positions.
const TOL: f64 = 1e-4;
/// The spec gives the lone point's move to three decimals.
const THREE_DECIMALS: f64 = 1e-3;

fn close(a: DVec3, b: DVec3, tol: f64, what: &str) {
    assert!(a.distance(b) < tol, "{what}: {a} != {b}");
}

fn quad(v: [u32; 4]) -> Face {
    Face {
        vertices: v.to_vec(),
        uv: None,
        material: "Default".into(),
        smooth: false,
        part: None,
        material_label: None,
    }
}

/// An editor holding `mesh` turned `turn_y` degrees about Y, in `mode`.
fn editor(mesh: Mesh, turn_y: f64, mode: Mode, context: ActionContext) -> Editor {
    let mut e = Editor::default();
    e.dispatch(Command::NewMesh).unwrap();
    e.scene.active_mut().unwrap().mesh = mesh.into();
    e.scene.active_mut().unwrap().transform.rotation = dvec3(0., turn_y.to_radians(), 0.);
    e.synchronize_identities().unwrap();
    e.dispatch(Command::Mode(mode)).unwrap();
    e.dispatch(Command::ActionContext(context)).unwrap();
    e
}

fn world(e: &Editor) -> DMat4 {
    e.scene.world_matrix(e.scene.active().unwrap().id).unwrap()
}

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

/// The polygon whose item-space normal is `normal`.
fn facing(e: &Editor, normal: DVec3) -> u32 {
    let mesh = &e.scene.active().unwrap().mesh;
    (0..mesh.faces.len())
        .find(|&f| mesh.normal(f).normalize().distance(normal) < 1e-9)
        .unwrap() as u32
}

/// Activates `tool`, sets the values with `set`, previews and drops;
/// checks preview = drop and undo / redo. Returns the frame the tool
/// showed and world points before and after.
fn typed(
    e: &mut Editor,
    tool: Tool,
    set: impl Fn(&mut Parameters),
) -> (ActionFrame, Vec<DVec3>, Vec<DVec3>) {
    let before = points(e);
    e.dispatch(Command::Activate(tool)).unwrap();
    let frame = e.handle_frame().unwrap();
    let mut p = e.session.live.as_ref().unwrap().params.clone();
    set(&mut p);
    e.dispatch(Command::Preview(p)).unwrap();
    let during = points(e);
    e.dispatch(Command::Drop).unwrap();
    let after = points(e);
    assert_eq!(during, after, "the preview is the dropped result");
    e.dispatch(Command::Undo).unwrap();
    assert_eq!(points(e), before, "undo");
    e.dispatch(Command::Redo).unwrap();
    assert_eq!(points(e), after, "redo");
    (frame, before, after)
}

/// The tall side wall of a 1×4×2 box facing +X: its Selection frame has
/// X along item Y, Z along item X and Y = Z × X along item Z, so world Y
/// is none of its own Y.
fn wall_box() -> Mesh {
    cube_geometry(DVec3::ZERO, dvec3(1., 4., 2.)).unwrap()
}

const CONTEXTS: [ActionContext; 3] = [
    ActionContext {
        center: CenterMode::Selection,
        axis: AxisOrientation::Selection,
    },
    ActionContext {
        center: CenterMode::SelectionBorder,
        axis: AxisOrientation::Selection,
    },
    ActionContext::LOCAL,
];

/// AFS-01: typed Rotate Y 30 turns the wall 30° about world Y through the
/// frame's centre, on an unturned item and on one turned 30° about Y, under
/// Selection, Selection Border and Local. The handle shows the world axes
/// (AFS-Q1). Move still goes along the frame.
#[test]
fn typed_rotate_turns_about_world_axes() {
    for context in CONTEXTS {
        for turn in [0., 30.] {
            let mut e = editor(wall_box(), turn, Mode::Polygon, context);
            let wall = facing(&e, DVec3::X);
            e.scene.selection.faces = vec![wall].into();
            let (frame, before, after) =
                typed(&mut e, Tool::Rotate, |p| p.delta = dvec3(0., 30., 0.));
            let what = format!("{context:?} turned {turn}");
            assert_eq!(frame.basis, DMat3::IDENTITY, "{what}: the handle is world");
            let spin = DQuat::from_rotation_y(30f64.to_radians());
            let mesh = e.scene.active().unwrap().mesh.clone();
            for &v in &mesh.faces[wall as usize].vertices {
                let v = v as usize;
                let want = frame.center + spin * (before[v] - frame.center);
                close(after[v], want, TOL, &format!("{what}, point {v}"));
            }
            // Move keeps the frame: X runs along the item's Y (world Y).
            let (_, before, after) = typed(&mut e, Tool::Move, |p| p.delta = dvec3(0.1, 0., 0.));
            let up = DMat3::from_mat4(world(&e)) * DVec3::Y;
            for &v in &mesh.faces[wall as usize].vertices {
                let v = v as usize;
                close(
                    after[v] - before[v],
                    up * 0.1,
                    TOL,
                    &format!("{what}: Move X"),
                );
            }
        }
    }
}

/// AFS-01: Transform's rotation turns about world axes too, while its
/// scale stays in the frame.
#[test]
fn transform_rotation_turns_about_world_axes() {
    let mut e = editor(wall_box(), 0., Mode::Polygon, CONTEXTS[0]);
    let wall = facing(&e, DVec3::X);
    e.scene.selection.faces = vec![wall].into();
    let (frame, before, after) = typed(&mut e, Tool::Transform, |p| {
        p.rotation_delta = dvec3(0., 30., 0.);
    });
    let spin = DQuat::from_rotation_y(30f64.to_radians());
    let mesh = e.scene.active().unwrap().mesh.clone();
    for &v in &mesh.faces[wall as usize].vertices {
        let v = v as usize;
        let want = frame.center + spin * (before[v] - frame.center);
        close(after[v], want, TOL, &format!("point {v}"));
    }
}

/// AFS-01 is Rotate's rule only: Move's handle keeps the Selection frame.
#[test]
fn only_rotate_takes_world_axes() {
    let mut e = editor(wall_box(), 0., Mode::Polygon, CONTEXTS[0]);
    e.scene.selection.faces = vec![facing(&e, DVec3::X)].into();
    e.dispatch(Command::Activate(Tool::Move)).unwrap();
    let frame = e.session.live.as_ref().unwrap().action_frame.unwrap();
    close(
        frame.basis.x_axis,
        DVec3::Y,
        1e-9,
        "Move's X is the frame's",
    );
    close(
        frame.basis.z_axis,
        DVec3::X,
        1e-9,
        "Move's Z is the frame's",
    );
}

/// AFS-05: Symmetry X, Automatic, the + side polygon of a strip from
/// x = -1 to 1 selected (it touches the plane at x = 0). The centre is the
/// middle of its box with its points on the plane, x = 0.5: Scale X 200%
/// moves the x = 1 points by 0.5.
#[test]
fn symmetry_automatic_centre_keeps_points_on_the_plane() {
    let mesh = Mesh {
        vertices: vec![
            dvec3(-1., 0., 0.),
            dvec3(0., 0., 0.),
            dvec3(1., 0., 0.),
            dvec3(1., 0., 1.),
            dvec3(0., 0., 1.),
            dvec3(-1., 0., 1.),
        ],
        faces: vec![quad([0, 1, 4, 5]), quad([1, 2, 3, 4])].into(),
        ..Default::default()
    };
    let mut e = editor(
        mesh,
        0.,
        Mode::Polygon,
        ActionContext {
            center: CenterMode::Automatic,
            axis: AxisOrientation::World,
        },
    );
    e.dispatch(Command::Symmetry(Symmetry::x())).unwrap();
    e.scene.selection.faces = vec![1].into();
    let (frame, before, after) = typed(&mut e, Tool::Scale, |p| p.delta = dvec3(2., 1., 1.));
    close(
        frame.center,
        dvec3(0.5, 0., 0.5),
        TOL,
        "the patch's whole box",
    );
    for v in [2, 3] {
        close(after[v] - before[v], dvec3(0.5, 0., 0.), TOL, "x = 1 point");
    }
}

/// AFS-04 part 3: a lone point under Local takes its point normal as Z
/// and a level X. The box corner (-1, -1, 1): Move (0.1, 0.2, 0.4) moves
/// it by (-0.242, -0.068, 0.383).
#[test]
fn local_lone_point_frame() {
    let mesh = cube_geometry(DVec3::ZERO, dvec3(2., 2., 2.)).unwrap();
    let corner = mesh
        .vertices
        .iter()
        .position(|p| p.distance(dvec3(-1., -1., 1.)) < 1e-9)
        .unwrap();
    let mut e = editor(mesh, 0., Mode::Vertex, ActionContext::LOCAL);
    e.scene.selection.vertices = vec![corner as u32].into();
    let (_, before, after) = typed(&mut e, Tool::Move, |p| p.delta = dvec3(0.1, 0.2, 0.4));
    close(
        after[corner] - before[corner],
        dvec3(-0.242, -0.068, 0.383),
        THREE_DECIMALS,
        "the corner",
    );
    for v in (0..before.len()).filter(|&v| v != corner) {
        assert_eq!(after[v], before[v], "only the corner moves");
    }
}
