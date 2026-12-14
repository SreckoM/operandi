//! AFS-12..AFS-15 (Action Center + falloff sweep, follow-up 2026-12-14):
//! Local with several pieces (axes relative to the first piece), a lone
//! point's Local frame, Automatic's centre under Symmetry for a selection
//! across the plane, and a single piece's Local frame. Every test goes
//! through the editor's own transform path (choose the Action Center,
//! activate the tool, type values, preview, drop, undo, redo) and checks
//! the spec's measured numbers to 1e-4.
use glam::{DMat3, DQuat, DVec3, dvec3};
use operandi_core::*;

/// The spec's tolerance for measured positions.
const TOL: f64 = 1e-4;

/// The typed Move of the spec's checks.
const MOVE: DVec3 = dvec3(0.1, 0.2, 0.4);

fn close(a: DVec3, b: DVec3, what: &str) {
    assert!(a.distance(b) < TOL, "{what}: {a} != {b}");
}

/// For the spec's numbers given to three decimals.
fn close3(a: DVec3, b: DVec3, what: &str) {
    assert!(a.distance(b) < THREE_DECIMALS, "{what}: {a} != {b}");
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

/// An editor holding `mesh` (unturned item) in `mode` under `context`.
fn editor(mesh: Mesh, mode: Mode, context: ActionContext) -> Editor {
    let mut e = Editor::default();
    e.dispatch(Command::NewMesh).unwrap();
    e.scene.active_mut().unwrap().mesh = mesh.into();
    e.synchronize_identities().unwrap();
    e.dispatch(Command::Mode(mode)).unwrap();
    e.dispatch(Command::ActionContext(context)).unwrap();
    e
}

fn points(e: &Editor) -> Vec<DVec3> {
    e.scene.active().unwrap().mesh.vertices.to_vec()
}

/// Activates `tool`, types `delta`, previews and drops; checks the
/// preview is the dropped result and that undo / redo agree. Returns the
/// points before and after.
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
    e.dispatch(Command::Undo).unwrap();
    (before, after)
}

/// The middle of the box of `vs` in `all`.
fn box_middle(all: &[DVec3], vs: &[u32]) -> DVec3 {
    let (lo, hi) = vs.iter().fold(
        (DVec3::splat(f64::INFINITY), DVec3::splat(f64::NEG_INFINITY)),
        |(lo, hi), &v| (lo.min(all[v as usize]), hi.max(all[v as usize])),
    );
    (lo + hi) / 2.
}

/// The points used by polygons `faces`, each once.
fn corners(mesh: &Mesh, faces: &[u32]) -> Vec<u32> {
    let mut out: Vec<u32> = faces
        .iter()
        .flat_map(|&f| mesh.faces[f as usize].vertices.clone())
        .collect();
    out.sort_unstable();
    out.dedup();
    out
}

/// Typed Move `MOVE` moves every point of `vs` by `MOVE` along `axes`.
fn check_move(e: &mut Editor, vs: &[u32], axes: [DVec3; 3], what: &str) {
    let (before, after) = typed(e, Tool::Move, MOVE);
    let want = axes[0] * MOVE.x + axes[1] * MOVE.y + axes[2] * MOVE.z;
    for &v in vs {
        let v = v as usize;
        close(
            after[v] - before[v],
            want,
            &format!("{what}: Move, point {v}"),
        );
    }
}

/// Typed Rotate of 30° on each field in turn turns every point of `vs`
/// 30° about that field's axis in `axes` (`None`: not checked) through
/// `centre`.
fn check_rotate(e: &mut Editor, vs: &[u32], centre: DVec3, axes: [Option<DVec3>; 3], what: &str) {
    for (field, axis) in axes.into_iter().enumerate() {
        let Some(axis) = axis else { continue };
        let mut delta = DVec3::ZERO;
        delta[field] = 30.;
        let (before, after) = typed(e, Tool::Rotate, delta);
        let turn = DQuat::from_axis_angle(axis.normalize(), 30f64.to_radians());
        for &v in vs {
            let v = v as usize;
            let want = centre + turn * (before[v] - centre);
            close(
                after[v],
                want,
                &format!("{what}: Rotate field {field}, point {v}"),
            );
        }
    }
}

/// `b` appended to `a`, its points renumbered.
fn join(mut a: Mesh, b: &Mesh) -> Mesh {
    let offset = a.vertices.len() as u32;
    let mut vertices = a.vertices.to_vec();
    vertices.extend(b.vertices.iter().copied());
    let mut faces = a.faces.to_vec();
    faces.extend(b.faces.iter().map(|f| Face {
        vertices: f.vertices.iter().map(|v| v + offset).collect(),
        ..f.clone()
    }));
    a.vertices = vertices;
    a.faces = faces.into();
    a
}

/// The polygon of `mesh` among `range` whose normal is `normal`.
fn facing(mesh: &Mesh, range: std::ops::Range<usize>, normal: DVec3) -> u32 {
    range
        .clone()
        .find(|&f| mesh.normal(f).normalize().distance(normal) < 1e-9)
        .unwrap_or_else(|| panic!("no polygon facing {normal} in {range:?}")) as u32
}

/// The spec's two-box mesh: box 1 a unit cube at (2, 0.5, 1), lined up with
/// the item; box 2 a unit cube at (-1, 0.65, -1.5) turned 30° about Z. With
/// `box2_first` box 2's polygons come first. Returns the mesh and each
/// box's polygon range.
fn two_boxes(box2_first: bool) -> (Mesh, std::ops::Range<usize>, std::ops::Range<usize>) {
    let box1 = cube_geometry(dvec3(2., 0.5, 1.), DVec3::ONE).unwrap();
    let mut box2 = cube_geometry(DVec3::ZERO, DVec3::ONE).unwrap();
    let turn = DQuat::from_rotation_z(30f64.to_radians());
    let moved: Vec<DVec3> = box2
        .vertices
        .iter()
        .map(|&p| dvec3(-1., 0.65, -1.5) + turn * p)
        .collect();
    box2.vertices = moved;
    let n = box1.faces.len();
    if box2_first {
        (join(box2, &box1), n..2 * n, 0..n)
    } else {
        (join(box1, &box2), 0..n, n..2 * n)
    }
}

/// Box 2's L-patch: its top and its own +X side.
fn box2_l(mesh: &Mesh, range: std::ops::Range<usize>) -> Vec<u32> {
    let turn = DQuat::from_rotation_z(30f64.to_radians());
    vec![
        facing(mesh, range.clone(), turn * DVec3::Y),
        facing(mesh, range, turn * DVec3::X),
    ]
}

/// The spec's box 2 L-patch frame (AFS-12 table): Move axes and Rotate
/// axes when box 1's piece has a turn of the identity.
const BOX2_MOVE_AFTER_DEFAULT: [DVec3; 3] = [
    dvec3(0., 0., 1.),
    dvec3(0.966, -0.259, 0.),
    dvec3(0.259, 0.966, 0.),
];
const BOX2_OWN: [DVec3; 3] = [
    dvec3(0.966, -0.259, 0.),
    dvec3(0., 0., -1.),
    dvec3(0.259, 0.966, 0.),
];
const BOX2_TURN: [Option<DVec3>; 3] = [
    Some(dvec3(0.966, -0.259, 0.)),
    None,
    Some(dvec3(0., 0., 1.)),
];
const WORLD: [Option<DVec3>; 3] = [Some(DVec3::X), Some(DVec3::Y), Some(DVec3::Z)];

/// The spec's numbers are given to three decimals; the turned box's exact
/// directions agree with them to this.
const THREE_DECIMALS: f64 = 1e-3;

/// Exact directions behind the spec's three-decimal ones.
fn exact(axes: [DVec3; 3]) -> [DVec3; 3] {
    let turn = DQuat::from_rotation_z(30f64.to_radians());
    let candidates = [
        turn * dvec3(1., -1., 0.).normalize(),
        turn * dvec3(1., 1., 0.).normalize(),
        DQuat::from_rotation_z(15f64.to_radians()) * DVec3::X,
    ];
    axes.map(|a| {
        candidates
            .iter()
            .flat_map(|&c| [c, -c])
            .chain([
                DVec3::X,
                -DVec3::X,
                DVec3::Y,
                -DVec3::Y,
                DVec3::Z,
                -DVec3::Z,
            ])
            .find(|c| c.distance(a) < THREE_DECIMALS)
            .unwrap_or_else(|| panic!("{a} is not one of the spec's directions"))
    })
}

/// AFS-12, box 1 top (flat, its frame's turn the identity) + box 2's
/// L-patch, box 1 first: box 2 moves along its own frame and turns about
/// (0.966, -0.259, 0) / (0, 0, 1); box 1 turns about the world axes.
#[test]
fn afs12_box1_top_and_box2_l() {
    let (mesh, one, two) = two_boxes(false);
    let top = facing(&mesh, one, DVec3::Y);
    let mut faces = vec![top];
    faces.extend(box2_l(&mesh, two));
    let l_points = corners(&mesh, &faces[1..]);
    let top_points = corners(&mesh, &[top]);
    let mut e = editor(mesh.clone(), Mode::Polygon, ActionContext::LOCAL);
    e.scene.selection.faces = faces.into();
    let l_centre = box_middle(&mesh.vertices, &l_points);
    check_move(&mut e, &l_points, exact(BOX2_OWN), "box 2");
    check_rotate(
        &mut e,
        &l_points,
        l_centre,
        BOX2_TURN.map(|a| a.map(|a| exact([a, a, a])[0])),
        "box 2",
    );
    let top_centre = box_middle(&mesh.vertices, &top_points);
    check_move(
        &mut e,
        &top_points,
        [DVec3::X, -DVec3::Z, DVec3::Y],
        "box 1 top",
    );
    check_rotate(&mut e, &top_points, top_centre, WORLD, "box 1 top");
}

/// AFS-12, box 1 whole (default frame) + box 2's L-patch: box 2 moves along
/// (0, 0, 1) / (0.966, -0.259, 0) / (0.259, 0.966, 0) and turns about
/// (0.966, -0.259, 0) / (0, 0, 1); box 1 keeps the default frame. Move
/// (0.1, 0.2, 0.4) moves box 2 by (0.297, 0.335, 0.1), the spec's check.
#[test]
fn afs12_box1_whole_and_box2_l() {
    let (mesh, one, two) = two_boxes(false);
    let mut faces: Vec<u32> = one.clone().map(|f| f as u32).collect();
    faces.extend(box2_l(&mesh, two));
    let l_points = corners(&mesh, &faces[6..]);
    let box1_points = corners(&mesh, &faces[..6]);
    let mut e = editor(mesh.clone(), Mode::Polygon, ActionContext::LOCAL);
    e.scene.selection.faces = faces.into();
    let (before, after) = typed(&mut e, Tool::Move, MOVE);
    for &v in &l_points {
        let v = v as usize;
        close3(after[v] - before[v], dvec3(0.297, 0.335, 0.1), "spec check");
    }
    check_move(&mut e, &l_points, exact(BOX2_MOVE_AFTER_DEFAULT), "box 2");
    let l_centre = box_middle(&mesh.vertices, &l_points);
    check_rotate(
        &mut e,
        &l_points,
        l_centre,
        BOX2_TURN.map(|a| a.map(|a| exact([a, a, a])[0])),
        "box 2",
    );
    check_move(
        &mut e,
        &box1_points,
        [DVec3::Z, DVec3::X, DVec3::Y],
        "box 1",
    );
    let box1_centre = box_middle(&mesh.vertices, &box1_points);
    check_rotate(&mut e, &box1_points, box1_centre, WORLD, "box 1");
}

/// AFS-12, box 2's L-patch alone: its own frame for Move, world axes for
/// Rotate (AFS-01).
#[test]
fn afs12_box2_l_alone() {
    let (mesh, _, two) = two_boxes(false);
    let faces = box2_l(&mesh, two);
    let l_points = corners(&mesh, &faces);
    let mut e = editor(mesh.clone(), Mode::Polygon, ActionContext::LOCAL);
    e.scene.selection.faces = faces.into();
    check_move(&mut e, &l_points, exact(BOX2_OWN), "box 2");
    let l_centre = box_middle(&mesh.vertices, &l_points);
    check_rotate(&mut e, &l_points, l_centre, WORLD, "box 2");
}

/// AFS-12 rule 2: the first piece is the one holding the lowest-numbered
/// polygon. With box 2's polygons first, box 2's L-patch moves along its own
/// frame and turns about the world axes; box 1's top (its turn the
/// identity, as the spec's default-frame box 1 piece) moves along
/// (1, 0, 0) / (0, 0, -1) / (0, 1, 0) and turns about (0.966, 0.259, 0) /
/// (0, 0, 1), the spec's numbers for box 1 in "both, box 2 first".
#[test]
fn afs12_the_first_piece_holds_the_lowest_polygon() {
    let (mesh, one, two) = two_boxes(true);
    let top = facing(&mesh, one, DVec3::Y);
    let mut faces = box2_l(&mesh, two);
    faces.push(top);
    let l_points = corners(&mesh, &faces[..2]);
    let top_points = corners(&mesh, &[top]);
    let mut e = editor(mesh.clone(), Mode::Polygon, ActionContext::LOCAL);
    e.scene.selection.faces = faces.into();
    check_move(&mut e, &l_points, exact(BOX2_OWN), "box 2");
    let l_centre = box_middle(&mesh.vertices, &l_points);
    check_rotate(&mut e, &l_points, l_centre, WORLD, "box 2");
    check_move(
        &mut e,
        &top_points,
        [DVec3::X, -DVec3::Z, DVec3::Y],
        "box 1 top",
    );
    let top_centre = box_middle(&mesh.vertices, &top_points);
    let toward = DQuat::from_rotation_z(15f64.to_radians()) * DVec3::X;
    close3(toward, dvec3(0.966, 0.259, 0.), "the spec's axis");
    check_rotate(
        &mut e,
        &top_points,
        top_centre,
        [Some(toward), None, Some(DVec3::Z)],
        "box 1 top",
    );
}

/// AFS-12's two open patches on the 4×4×4 box: A, two top quads in a strip
/// along X (the first piece); B, two front quads in a strip along Y. A
/// moves along (1, 0, 0) / (0, 0, -1) / (0, 1, 0) and turns about the
/// world axes; B moves along (0, 1, 0) / (-1, 0, 0) / (0, 0, 1) and turns
/// about (0, 1, 0) / (0, 0, 1) / (1, 0, 0).
#[test]
fn afs12_two_open_patches() {
    let mesh = Mesh {
        vertices: vec![
            // A: y = 2, x from -1 to 1, z from -1 to 0.
            dvec3(-1., 2., -1.),
            dvec3(0., 2., -1.),
            dvec3(1., 2., -1.),
            dvec3(-1., 2., 0.),
            dvec3(0., 2., 0.),
            dvec3(1., 2., 0.),
            // B: z = 2, x from 1 to 2, y from 0 to 2.
            dvec3(1., 0., 2.),
            dvec3(2., 0., 2.),
            dvec3(1., 1., 2.),
            dvec3(2., 1., 2.),
            dvec3(1., 2., 2.),
            dvec3(2., 2., 2.),
        ],
        faces: vec![
            quad([0, 3, 4, 1]),
            quad([1, 4, 5, 2]),
            quad([6, 7, 9, 8]),
            quad([8, 9, 11, 10]),
        ]
        .into(),
        ..Default::default()
    };
    assert!(mesh.normal(0).normalize().distance(DVec3::Y) < 1e-9);
    assert!(mesh.normal(2).normalize().distance(DVec3::Z) < 1e-9);
    let mut e = editor(mesh.clone(), Mode::Polygon, ActionContext::LOCAL);
    e.scene.selection.faces = vec![0, 1, 2, 3].into();
    let (a, b): (Vec<u32>, Vec<u32>) = ((0..6).collect(), (6..12).collect());
    check_move(&mut e, &a, [DVec3::X, -DVec3::Z, DVec3::Y], "A");
    check_rotate(&mut e, &a, box_middle(&mesh.vertices, &a), WORLD, "A");
    check_move(&mut e, &b, [DVec3::Y, -DVec3::X, DVec3::Z], "B");
    check_rotate(
        &mut e,
        &b,
        box_middle(&mesh.vertices, &b),
        [Some(DVec3::Y), Some(DVec3::Z), Some(DVec3::X)],
        "B",
    );
}

/// AFS-12 with the Transform tool: its rotation turns each piece about the
/// same axes as Rotate (AFS-Q10); its move follows the piece's frame.
#[test]
fn afs12_transform_turns_like_rotate() {
    let (mesh, one, two) = two_boxes(false);
    let mut faces: Vec<u32> = one.map(|f| f as u32).collect();
    faces.extend(box2_l(&mesh, two));
    let l_points = corners(&mesh, &faces[6..]);
    let mut e = editor(mesh.clone(), Mode::Polygon, ActionContext::LOCAL);
    e.scene.selection.faces = faces.into();
    let (_, rotated) = typed(&mut e, Tool::Rotate, dvec3(30., 0., 0.));
    let before = points(&e);
    e.dispatch(Command::Activate(Tool::Transform)).unwrap();
    let mut p = e.session.live.as_ref().unwrap().params.clone();
    p.rotation_delta = dvec3(30., 0., 0.);
    e.dispatch(Command::Preview(p)).unwrap();
    let after = points(&e);
    e.dispatch(Command::Drop).unwrap();
    for v in 0..before.len() {
        close(after[v], rotated[v], &format!("point {v}"));
    }
    let axis = exact([BOX2_TURN[0].unwrap(); 3])[0];
    let turn = DQuat::from_axis_angle(axis, 30f64.to_radians());
    let centre = box_middle(&mesh.vertices, &l_points);
    for &v in &l_points {
        let v = v as usize;
        close(
            after[v],
            centre + turn * (before[v] - centre),
            "about box 2's X",
        );
    }
}

/// Selection and Selection Border with several pieces: one frame from all
/// the selected points (AFS-02), one centre (the middle of the whole
/// selection's box), Rotate about the world axes.
#[test]
fn selection_with_several_pieces_is_one_frame() {
    let (mesh, one, two) = two_boxes(false);
    let mut faces = vec![
        facing(&mesh, one.clone(), DVec3::Y),
        facing(&mesh, one, DVec3::X),
    ];
    faces.extend(box2_l(&mesh, two));
    let all = corners(&mesh, &faces);
    let centre = box_middle(&mesh.vertices, &all);
    for center in [CenterMode::Selection, CenterMode::SelectionBorder] {
        let context = ActionContext {
            center,
            axis: AxisOrientation::Selection,
        };
        let mut e = editor(mesh.clone(), Mode::Polygon, context);
        e.scene.selection.faces = faces.clone().into();
        e.dispatch(Command::Activate(Tool::Move)).unwrap();
        let pivots = e.live_pivots().unwrap().unwrap();
        let groups = &pivots.items[0].groups;
        assert_eq!(groups.len(), 1, "{center:?}: one group");
        let frame = groups[0].frame;
        let want =
            selection_axes::selection_axes(&mesh, &e.scene.selection, glam::DMat4::IDENTITY, None);
        assert_eq!(frame.basis, want, "{center:?}: one frame from every point");
        if center == CenterMode::Selection {
            close(frame.center, centre, "the whole selection's box middle");
        }
        e.dispatch(Command::Drop).unwrap();
        e.dispatch(Command::Activate(Tool::Rotate)).unwrap();
        let pivots = e.live_pivots().unwrap().unwrap();
        assert_eq!(pivots.items[0].groups[0].frame.basis, DMat3::IDENTITY);
        e.dispatch(Command::Drop).unwrap();
    }
}

/// A 2×2 grid of quads in the XZ plane at y = 0, facing +Y, its middle
/// point 4, turned by `turn` (so its middle's normal is `turn` · +Y).
fn grid(turn: DQuat) -> Mesh {
    let mut vertices = Vec::new();
    for z in [-1., 0., 1.] {
        for x in [-1., 0., 1.] {
            vertices.push(turn * dvec3(x, 0., z));
        }
    }
    let at = |i: u32, j: u32| j * 3 + i;
    let faces = [(0, 0), (1, 0), (0, 1), (1, 1)]
        .map(|(i, j)| quad([at(i, j), at(i, j + 1), at(i + 1, j + 1), at(i + 1, j)]))
        .to_vec();
    Mesh {
        vertices,
        faces: faces.into(),
        ..Default::default()
    }
}

/// AFS-13: a lone point's Local frame, Z its normal, Y the item's Y made
/// square to it (the item's +Z for a normal along ±Y), X = Y × Z; checked
/// with typed Move on the spec's table.
#[test]
fn afs13_lone_point_frames() {
    let cases: [(&str, DQuat, [DVec3; 3]); 4] = [
        ("+Y", DQuat::IDENTITY, [-DVec3::X, DVec3::Z, DVec3::Y]),
        (
            "-Y",
            DQuat::from_rotation_x(std::f64::consts::PI),
            [DVec3::X, DVec3::Z, -DVec3::Y],
        ),
        (
            "+X",
            DQuat::from_rotation_z(-std::f64::consts::FRAC_PI_2),
            [-DVec3::Z, DVec3::Y, DVec3::X],
        ),
        (
            "+Z",
            DQuat::from_rotation_x(std::f64::consts::FRAC_PI_2),
            [DVec3::X, DVec3::Y, DVec3::Z],
        ),
    ];
    for (name, turn, axes) in cases {
        let mesh = grid(turn);
        let normal = turn * DVec3::Y;
        assert!(
            normal.distance(axes[2]) < 1e-9,
            "{name}: the grid faces {normal}"
        );
        let mut e = editor(mesh, Mode::Vertex, ActionContext::LOCAL);
        e.scene.selection.vertices = vec![4].into();
        check_move(&mut e, &[4], axes, name);
    }
    // A box corner with normal (-0.577, -0.577, 0.577).
    let mesh = cube_geometry(DVec3::ZERO, DVec3::splat(2.)).unwrap();
    let corner = mesh
        .vertices
        .iter()
        .position(|p| p.distance(dvec3(-1., -1., 1.)) < 1e-9)
        .unwrap() as u32;
    let mut e = editor(mesh, Mode::Vertex, ActionContext::LOCAL);
    e.scene.selection.vertices = vec![corner].into();
    check_move(
        &mut e,
        &[corner],
        [
            dvec3(
                std::f64::consts::FRAC_1_SQRT_2,
                0.,
                std::f64::consts::FRAC_1_SQRT_2,
            ),
            dvec3(-0.40825, 0.8165, 0.40825),
            dvec3(-0.57735, -0.57735, 0.57735),
        ],
        "corner",
    );
}

/// The spec's symmetry strip for AFS-14: four top-row quads at y = 2, x at
/// -1, -0.5, 0, 0.5, 1, z from 0 to 2 (points 0..5 at z = 0, 5..10 at
/// z = 2, by x).
fn top_row() -> Mesh {
    let xs = [-1., -0.5, 0., 0.5, 1.];
    let vertices: Vec<DVec3> = [0., 2.]
        .into_iter()
        .flat_map(|z| xs.map(|x| dvec3(x, 2., z)))
        .collect();
    let faces = (0..4)
        .map(|i| quad([i, i + 5, i + 6, i + 1]))
        .collect::<Vec<_>>();
    Mesh {
        vertices,
        faces: faces.into(),
        ..Default::default()
    }
}

/// AFS-14: Symmetry X, Automatic, the top-row quads from x = -0.5 to 1
/// selected (polygons, then the same points). The centre is the middle of
/// the + side's selected points with those on the plane, (0.5, 2, 1); the
/// − side's selected points use the mirrored centre and the mirrored
/// transform; points on the plane keep x = 0; the unselected x = -1 points
/// stay. Symmetry off: one centre, (0.25, 2, 1).
#[test]
fn afs14_automatic_centre_for_a_selection_across_the_plane() {
    let automatic = ActionContext {
        center: CenterMode::Automatic,
        axis: AxisOrientation::World,
    };
    let selected: Vec<u32> = [1, 2, 3, 4, 6, 7, 8, 9].to_vec();
    for mode in [Mode::Polygon, Mode::Vertex] {
        let mut e = editor(top_row(), mode, automatic);
        e.dispatch(Command::Symmetry(Symmetry::x())).unwrap();
        match mode {
            Mode::Polygon => e.scene.selection.faces = vec![1, 2, 3].into(),
            _ => e.scene.selection.vertices = selected.clone().into(),
        }
        e.dispatch(Command::Activate(Tool::Scale)).unwrap();
        close(
            e.handle_frame().unwrap().center,
            dvec3(0.5, 2., 1.),
            &format!("{mode:?}: centre"),
        );
        e.dispatch(Command::Drop).unwrap();
        let (before, after) = typed(&mut e, Tool::Scale, DVec3::splat(2.));
        for v in 0..10 {
            let p = before[v];
            let want = if !selected.contains(&(v as u32)) {
                p
            } else if p.x.abs() < 1e-9 {
                // On the plane: x stays 0, the rest scales.
                dvec3(0., 2. + (p.y - 2.) * 2., 1. + (p.z - 1.) * 2.)
            } else {
                let c = dvec3(0.5 * p.x.signum(), 2., 1.);
                c + (p - c) * 2.
            };
            close(after[v], want, &format!("{mode:?}: Scale 2, point {v}"));
        }
        let (before, after) = typed(&mut e, Tool::Move, dvec3(1., 0., 0.));
        for v in 0..10 {
            let p = before[v];
            let dx = match () {
                _ if !selected.contains(&(v as u32)) => 0.,
                _ if p.x.abs() < 1e-9 => 0.,
                _ => p.x.signum(),
            };
            close(
                after[v] - p,
                dvec3(dx, 0., 0.),
                &format!("{mode:?}: Move X 1, point {v}"),
            );
        }
        // Symmetry off: one centre over the whole selection.
        e.dispatch(Command::Symmetry(Symmetry::OFF)).unwrap();
        e.dispatch(Command::Activate(Tool::Scale)).unwrap();
        close(
            e.handle_frame().unwrap().center,
            dvec3(0.25, 2., 1.),
            &format!("{mode:?}: centre without Symmetry"),
        );
        e.dispatch(Command::Drop).unwrap();
    }
}

/// AFS-15: a flat piece, selected or not, takes Z across it and X its
/// largest spread. A square plane facing +Y: (1, 0, 0) / (0, 0, -1) /
/// (0, 1, 0). A plane tilted 30° about X: Z (0, 0.866, 0.5) (its X is
/// arbitrary, equal spread). Checked with nothing selected.
#[test]
fn afs15_flat_pieces() {
    let all: Vec<u32> = (0..9).collect();
    let mut e = editor(grid(DQuat::IDENTITY), Mode::Polygon, ActionContext::LOCAL);
    check_move(
        &mut e,
        &all,
        [DVec3::X, -DVec3::Z, DVec3::Y],
        "square plane",
    );
    let tilt = DQuat::from_rotation_x(30f64.to_radians());
    let mut e = editor(grid(tilt), Mode::Polygon, ActionContext::LOCAL);
    let (before, after) = typed(&mut e, Tool::Move, dvec3(0., 0., 0.4));
    close(
        after[0] - before[0],
        dvec3(0., 0.866025, 0.5) * 0.4,
        "tilted plane Z",
    );
}

/// A closed box of `size` with its points turned by `turn` inside the
/// item.
fn turned_box(size: DVec3, turn: DQuat) -> Mesh {
    let mut mesh = cube_geometry(DVec3::ZERO, size).unwrap();
    let turned: Vec<DVec3> = mesh.vertices.iter().map(|&p| turn * p).collect();
    mesh.vertices = turned;
    mesh
}

/// An open cylinder of `sides` along the item's `axis`, radius 1, length 3.
fn cylinder(axis: DVec3, sides: u32) -> Mesh {
    let turn = DQuat::from_rotation_arc(DVec3::Y, axis);
    let mut vertices = Vec::new();
    for y in [0., 3.] {
        for k in 0..sides {
            let a = k as f64 / sides as f64 * std::f64::consts::TAU;
            vertices.push(turn * dvec3(a.cos(), y, a.sin()));
        }
    }
    let faces = (0..sides)
        .map(|k| {
            let j = (k + 1) % sides;
            quad([k, j, j + sides, k + sides])
        })
        .collect::<Vec<_>>();
    Mesh {
        vertices,
        faces: faces.into(),
        ..Default::default()
    }
}

/// AFS-15, not flat: a piece whose spread is lined up with the item's axes
/// takes the default frame (X = item Z, Y = item X, Z = item Y): closed
/// boxes of any proportions, cylinders along Y and X, an open box, a cube
/// turned about one axis, and a cube turned about two (equal spread every
/// way). A piece turned inside the item takes its principal-spread frame
/// with AFS-02's signs: the 3×1×0.5 box turned 30° about Z gives
/// (0.866, 0.5, 0) / (-0.5, 0.866, 0) / (0, 0, 1); turned 30° about Z then
/// 20° about X, (0.866, 0.47, 0.171) / (-0.5, 0.814, 0.296) /
/// (0, -0.342, 0.94). Checked with nothing selected; Rotate turns about
/// the world axes for every single piece.
#[test]
fn afs15_pieces_that_are_not_flat() {
    let default = [DVec3::Z, DVec3::X, DVec3::Y];
    let mut open_box = cube_geometry(DVec3::ZERO, dvec3(2., 1., 3.)).unwrap();
    let top = (0..open_box.faces.len())
        .find(|&f| open_box.normal(f).normalize().distance(DVec3::Y) < 1e-9)
        .unwrap();
    let mut faces = open_box.faces.to_vec();
    faces.remove(top);
    open_box.faces = faces.into();
    let cases: Vec<(&str, Mesh, [DVec3; 3])> = vec![
        (
            "3×1×0.5 box",
            turned_box(dvec3(3., 1., 0.5), DQuat::IDENTITY),
            default,
        ),
        ("cylinder along Y", cylinder(DVec3::Y, 12), default),
        ("cylinder along X", cylinder(DVec3::X, 12), default),
        ("open box", open_box, default),
        (
            "cube turned about Y",
            turned_box(DVec3::ONE, DQuat::from_rotation_y(0.5)),
            default,
        ),
        (
            "cube turned about two axes",
            turned_box(
                DVec3::ONE,
                DQuat::from_rotation_x(0.4) * DQuat::from_rotation_z(0.7),
            ),
            default,
        ),
        (
            "box turned Z30",
            turned_box(
                dvec3(3., 1., 0.5),
                DQuat::from_rotation_z(30f64.to_radians()),
            ),
            [
                dvec3(0.866025, 0.5, 0.),
                dvec3(-0.5, 0.866025, 0.),
                DVec3::Z,
            ],
        ),
        (
            "box turned Z30 then X20",
            turned_box(
                dvec3(3., 1., 0.5),
                DQuat::from_rotation_x(20f64.to_radians())
                    * DQuat::from_rotation_z(30f64.to_radians()),
            ),
            [
                dvec3(0.866025, 0.469846, 0.171010),
                dvec3(-0.5, 0.813798, 0.296198),
                dvec3(0., -0.342020, 0.939693),
            ],
        ),
    ];
    for (name, mesh, axes) in cases {
        let all: Vec<u32> = (0..mesh.vertices.len() as u32).collect();
        let centre = box_middle(&mesh.vertices, &all);
        let mut e = editor(mesh, Mode::Polygon, ActionContext::LOCAL);
        check_move(&mut e, &all, axes, name);
        check_rotate(&mut e, &all, centre, WORLD, name);
    }
}
