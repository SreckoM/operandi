//! Action Center rule sheet v6, step 6: falloff and Symmetry (sections 5
//! and 6).
//!
//! - Section 6: each moved point goes to p + w(p)·(T(p) − p), with T the
//!   transform of the pivot that drives it; the pivot itself is never
//!   weighted. Under Symmetry a point across the plane from the falloff's
//!   side takes its weight at its mirror position, and a vertex map's
//!   value from its mirror partner.
//! - S-09: under Local a mirrored cluster moves as its twin's mirror
//!   image, and its handle shows the mirror image of its twin's frame.
//! - S-02: a selected polygon lying across the plane counts whole.
//!
//! Every expected coordinate here is worked out by hand from the sheet.
use glam::{DMat3, DVec3, dvec3};
use operandi_core::pivot_service::Role;
use operandi_core::*;
use std::collections::BTreeMap;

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

fn points(e: &Editor) -> Vec<DVec3> {
    e.scene.active().unwrap().mesh.vertices.to_vec()
}

#[track_caller]
fn close(got: DVec3, want: DVec3) {
    assert!((got - want).length() < 1e-9, "{got} want {want}");
}

#[track_caller]
fn all_close(got: &[DVec3], want: &[DVec3]) {
    assert_eq!(got.len(), want.len());
    for (i, (g, w)) in got.iter().zip(want).enumerate() {
        assert!((*g - *w).length() < 1e-9, "point {i}: {g} want {w}");
    }
}

#[track_caller]
fn same_axes(got: DMat3, want: DMat3) {
    for axis in 0..3 {
        assert!(
            (got.col(axis) - want.col(axis)).length() < 1e-9,
            "{got} want {want}"
        );
    }
}

fn preview(e: &mut Editor, delta: DVec3) {
    let mut p = e.session.live.as_ref().unwrap().params.clone();
    p.delta = delta;
    e.dispatch(Command::Preview(p)).unwrap();
}

/// Loose points with all of them selected in Vertex mode.
fn loose(points: &[DVec3], symmetry: Symmetry, context: ActionContext) -> Editor {
    let mut e = Editor::default();
    e.dispatch(Command::NewMesh).unwrap();
    e.scene.active_mut().unwrap().mesh = Mesh {
        vertices: points.to_vec(),
        ..Default::default()
    }
    .into();
    e.dispatch(Command::Mode(Mode::Vertex)).unwrap();
    e.scene.selection.vertices = (0..points.len() as u32).collect();
    e.dispatch(Command::Symmetry(symmetry)).unwrap();
    e.dispatch(Command::ActionContext(context)).unwrap();
    e
}

const AUTOMATIC: ActionContext = ActionContext {
    center: CenterMode::Automatic,
    axis: AxisOrientation::World,
};

/// Three points on the + side of the X plane (0..3) and their mirror
/// images (3..6).
const PAIRS: [DVec3; 6] = [
    dvec3(1., 0., 0.),
    dvec3(2., 1., 0.),
    dvec3(3., 0., 0.),
    dvec3(-1., 0., 0.),
    dvec3(-2., 1., 0.),
    dvec3(-3., 0., 0.),
];

/// A falloff stack that isn't the same on the two sides: a Linear falloff
/// fading along +X from x = 1 (weight 1) to x = 3 (weight 0), multiplied
/// by a Linear falloff fading up from y = 0 (1) to y = 2 (0).
///
/// Read where the points are, the weights are 1, 1/4 and 0 on the + side
/// (points 0, 1, 2) and 1, 1/2 and 1 on the − side (points 3, 4, 5).
fn uneven_stack(e: &mut Editor) {
    e.dispatch(Command::SpatialFalloff(Some(
        LinearFalloff {
            start: dvec3(1., 0., 0.),
            end: dvec3(3., 0., 0.),
            ..Default::default()
        }
        .into(),
    )))
    .unwrap();
    e.dispatch(Command::AddedFalloffs(vec![(
        LinearFalloff {
            start: DVec3::ZERO,
            end: dvec3(0., 2., 0.),
            ..Default::default()
        }
        .into(),
        MixMode::Multiply,
    )]))
    .unwrap();
}

/// Section 6 with the + side primary. Rotate Z 90 about the + side's box
/// middle c = (2, 0.5, 0): T(p) = c + (−(p−c).y, (p−c).x).
///
/// - point 0 (1, 0): T = (2.5, −0.5), weight 1: all the way.
/// - point 1 (2, 1): T = (1.5, 0.5), weight 1/4: (1.875, 0.875).
/// - point 2 (3, 0): weight 0: stays.
/// - points 3..6 take their weights at their mirror positions (1, 1/4, 0;
///   their own places would give 1, 1/2, 1) and move as mirror images.
///
/// The pivot stays where it was; the preview is the dropped result; undo
/// and redo round-trip.
#[test]
fn a_falloff_blends_each_point_toward_its_pivots_transform() {
    let mut e = loose(&PAIRS, Symmetry::x(), AUTOMATIC);
    uneven_stack(&mut e);
    let before = points(&e);
    e.dispatch(Command::Activate(Tool::Rotate)).unwrap();
    let pivot = dvec3(2., 0.5, 0.);
    close(e.handle_frame().unwrap().center, pivot);
    let pivots = e.live_pivots().unwrap().unwrap();
    assert_eq!(pivots.primary, Some(Side::Positive));
    preview(&mut e, dvec3(0., 0., 90.));
    let want = [
        dvec3(2.5, -0.5, 0.),
        dvec3(1.875, 0.875, 0.),
        dvec3(3., 0., 0.),
        dvec3(-2.5, -0.5, 0.),
        dvec3(-1.875, 0.875, 0.),
        dvec3(-3., 0., 0.),
    ];
    all_close(&points(&e), &want);
    // The pivot itself is never weighted: it stays put.
    close(e.handle_frame().unwrap().center, pivot);
    e.dispatch(Command::Drop).unwrap();
    all_close(&points(&e), &want);
    e.dispatch(Command::Undo).unwrap();
    assert_eq!(points(&e), before);
    e.dispatch(Command::Redo).unwrap();
    all_close(&points(&e), &want);
}

/// The same stack with the − side primary: the centre is placed on the −
/// side (S-07), so the − side's points take the turn as entered and the +
/// side's mirror it. Rotate Z 90 about c = (−2, 0.5, 0).
///
/// The falloff is still read on the + side (FAL-B2-04; decided,
/// ACR-Q41), so the weights are 1, 1/4 and 0 on both sides:
/// - point 3 (−1, 0): T = (−1.5, 1.5), weight 1.
/// - point 4 (−2, 1): T = (−2.5, 0.5), weight 1/4: (−2.125, 0.875).
/// - point 5 (−3, 0): weight 0: stays.
/// - points 0..3 are their mirror images.
///
/// (Read on the primary side instead, as the sheet's wording has it, the
/// − side's weights would be its own 1, 1/2 and 1: point 4 would go to
/// (−2.25, 0.75) and point 5 to (−1.5, −0.5).)
#[test]
fn switching_the_primary_side_keeps_the_falloffs_side() {
    let mut e = loose(&PAIRS, Symmetry::x(), AUTOMATIC);
    uneven_stack(&mut e);
    e.dispatch(Command::Activate(Tool::Rotate)).unwrap();
    let pivot = dvec3(-2., 0.5, 0.);
    e.dispatch(Command::SetActionCenter(pivot)).unwrap();
    let pivots = e.live_pivots().unwrap().unwrap();
    assert_eq!(pivots.primary, Some(Side::Negative));
    let role = |v: u32| {
        pivots.items[0].groups[0]
            .targets
            .iter()
            .find(|t| t.point == v)
            .unwrap()
            .role
    };
    assert_eq!(role(4), Role::Primary);
    assert_eq!(role(1), Role::Other);
    preview(&mut e, dvec3(0., 0., 90.));
    all_close(
        &points(&e),
        &[
            dvec3(1.5, 1.5, 0.),
            dvec3(2.125, 0.875, 0.),
            dvec3(3., 0., 0.),
            dvec3(-1.5, 1.5, 0.),
            dvec3(-2.125, 0.875, 0.),
            dvec3(-3., 0., 0.),
        ],
    );
    close(e.handle_frame().unwrap().center, pivot);
    // Cancel leaves the scene as it was.
    e.dispatch(Command::Cancel).unwrap();
    assert_eq!(points(&e), PAIRS);
}

/// With Symmetry off every point reads the stack where it is: 1, 1/4, 0
/// and 1, 1/2, 1. Move Y 1.
#[test]
fn without_symmetry_each_point_reads_its_own_place() {
    let mut e = loose(&PAIRS, Symmetry::OFF, AUTOMATIC);
    uneven_stack(&mut e);
    e.dispatch(Command::Activate(Tool::Move)).unwrap();
    preview(&mut e, DVec3::Y);
    let moved: Vec<f64> = points(&e)
        .iter()
        .zip(PAIRS)
        .map(|(after, before)| after.y - before.y)
        .collect();
    for (got, want) in moved.iter().zip([1., 0.25, 0., 1., 0.5, 1.]) {
        assert!((got - want).abs() < 1e-9, "{moved:?}");
    }
}

/// Four loose points with a weight map "Mask": point 0 (1, 0, 0) holds
/// 1/4 and its mirror partner, point 1 (−1, 0, 0), holds 1; point 2
/// (−3, 0, 0) holds 3/4 and has no partner; point 3 (2, 0, 0) holds 1/2.
fn masked(symmetry: Symmetry) -> Editor {
    let mut e = loose(
        &[
            dvec3(1., 0., 0.),
            dvec3(-1., 0., 0.),
            dvec3(-3., 0., 0.),
            dvec3(2., 0., 0.),
        ],
        symmetry,
        AUTOMATIC,
    );
    let mask: BTreeMap<u32, f64> = [(0, 0.25), (1, 1.), (2, 0.75), (3, 0.5)].into();
    e.scene
        .active_mut()
        .unwrap()
        .mesh
        .attributes
        .point_weights
        .insert("Mask".into(), mask);
    e.dispatch(Command::SpatialFalloff(Some(Falloff::VertexMap(
        VertexMapFalloff::default(),
    ))))
    .unwrap();
    e.dispatch(Command::SelectWeightMap(Some("Mask".into())))
        .unwrap();
    e
}

fn lifts(e: &Editor) -> Vec<f64> {
    points(e).iter().map(|p| p.y).collect()
}

/// Section 6 for a falloff that reads a vertex map: a point across the
/// plane takes its mirror partner's value (point 1 moves by point 0's 1/4,
/// not its own 1); a point with no partner keeps its own (point 2, 3/4;
/// provisional, ACR-Q42). Move Y 1.
#[test]
fn a_vertex_map_falloff_reads_the_mirror_partner() {
    let mut e = masked(Symmetry::x());
    e.dispatch(Command::Activate(Tool::Move)).unwrap();
    let pivots = e.live_pivots().unwrap().unwrap();
    let partner = |v: u32| {
        pivots.items[0].groups[0]
            .targets
            .iter()
            .find(|t| t.point == v)
            .unwrap()
            .partner
    };
    assert_eq!(partner(1), Some(0));
    assert_eq!(partner(2), None, "nothing at its mirror position");
    assert_eq!(partner(0), None, "read where it is");
    preview(&mut e, DVec3::Y);
    assert_eq!(lifts(&e), [0.25, 0.25, 0.75, 0.5]);
    e.dispatch(Command::Drop).unwrap();
    assert_eq!(lifts(&e), [0.25, 0.25, 0.75, 0.5]);
    e.dispatch(Command::Undo).unwrap();
    assert_eq!(lifts(&e), [0.; 4]);
}

/// Without Symmetry a vertex map falloff reads every point's own value.
#[test]
fn a_vertex_map_falloff_without_symmetry_reads_each_points_own_value() {
    let mut e = masked(Symmetry::OFF);
    e.dispatch(Command::Activate(Tool::Move)).unwrap();
    let pivots = e.live_pivots().unwrap().unwrap();
    assert!(
        pivots.items[0].groups[0]
            .targets
            .iter()
            .all(|t| t.partner.is_none())
    );
    preview(&mut e, DVec3::Y);
    assert_eq!(lifts(&e), [0.25, 1., 0.75, 0.5]);
}

/// The selection's own falloff isn't mirrored (S-06): with only the − side
/// selected, a Selection falloff still gives its points their own weight
/// (their unselected + side partners would give none).
#[test]
fn a_selection_falloff_keeps_each_points_own_weight() {
    let mut e = loose(&PAIRS, Symmetry::x(), AUTOMATIC);
    e.scene.selection.vertices = vec![3, 4, 5].into();
    e.dispatch(Command::SpatialFalloff(Some(Falloff::Selection(
        SelectionFalloff::default(),
    ))))
    .unwrap();
    e.dispatch(Command::Activate(Tool::Move)).unwrap();
    preview(&mut e, DVec3::Y);
    let after = points(&e);
    for v in 0..3 {
        assert_eq!(after[v], PAIRS[v], "the + side isn't selected");
    }
    for v in 3..6 {
        assert!(after[v].y - PAIRS[v].y > 0.5, "point {v} moves: {after:?}");
    }
}

/// Two walls facing each other across the X plane, 2 along Z by 1 up:
/// P (polygon 0, points 0..4) at x = 1 facing −X, and its mirror image C
/// (polygon 1, points 4..8) at x = −1 facing +X.
fn facing_walls() -> Mesh {
    Mesh {
        vertices: vec![
            dvec3(1., 0., 0.),
            dvec3(1., 0., 2.),
            dvec3(1., 1., 2.),
            dvec3(1., 1., 0.),
            dvec3(-1., 0., 0.),
            dvec3(-1., 1., 0.),
            dvec3(-1., 1., 2.),
            dvec3(-1., 0., 2.),
        ],
        faces: vec![quad([0, 1, 2, 3]), quad([4, 5, 6, 7])].into(),
        ..Default::default()
    }
}

fn polygons(mesh: Mesh, faces: Vec<u32>, symmetry: Symmetry, context: ActionContext) -> Editor {
    let mut e = Editor::default();
    e.dispatch(Command::NewMesh).unwrap();
    e.scene.active_mut().unwrap().mesh = mesh.into();
    e.dispatch(Command::Mode(Mode::Polygon)).unwrap();
    e.scene.selection.faces = faces.into();
    e.dispatch(Command::Symmetry(symmetry)).unwrap();
    e.dispatch(Command::ActionContext(context)).unwrap();
    e
}

/// S-09 on walls that face each other. P's Local frame (AFS-15, flat): X
/// its largest spread, (0, 0, 1); Z across it with its largest part
/// positive, (1, 0, 0); Y = Z × X = (0, −1, 0). Move 0.3, 0.2, 0.1 moves P
/// by 0.3·X + 0.2·Y + 0.1·Z = (0.1, −0.2, 0.3), and C by the mirror image,
/// (−0.1, −0.2, 0.3).
///
/// With C selected last the handle sits on C and shows the mirror image
/// of P's frame: X (0, 0, 1), Y (0, −1, 0), Z (−1, 0, 0), each arrow
/// pointing the way its value moves C.
#[test]
fn local_mirrored_clusters_move_as_mirror_images() {
    let mut e = polygons(
        facing_walls(),
        vec![0, 1],
        Symmetry::x(),
        ActionContext::LOCAL,
    );
    e.dispatch(Command::Activate(Tool::Move)).unwrap();
    let handle = e.handle_frame().unwrap();
    close(handle.center, dvec3(-1., 0.5, 1.));
    close(handle.basis.x_axis, DVec3::Z);
    close(handle.basis.y_axis, -DVec3::Y);
    close(handle.basis.z_axis, -DVec3::X);
    assert!(handle.basis.determinant() < 0., "a mirror image");
    // Each cluster keeps its own centre.
    let pivots = e.live_pivots().unwrap().unwrap();
    assert_eq!(pivots.primary, Some(Side::Positive));
    let groups = &pivots.items[0].groups;
    assert_eq!(groups.len(), 2);
    close(groups[0].frame.center, dvec3(1., 0.5, 1.));
    close(groups[1].twin.center, dvec3(1., 0.5, 1.));
    same_axes(groups[1].twin.basis, groups[0].frame.basis);
    close(
        pivots.items[0].map.mirror_frame(groups[1].twin).center,
        dvec3(-1., 0.5, 1.),
    );

    preview(&mut e, dvec3(0.3, 0.2, 0.1));
    let before = facing_walls().vertices;
    let after = points(&e);
    for v in 0..4 {
        close(after[v] - before[v], dvec3(0.1, -0.2, 0.3));
    }
    for v in 4..8 {
        close(after[v] - before[v], dvec3(-0.1, -0.2, 0.3));
    }
    // The handle rides along with the cluster it sits on.
    let p = e.session.live.as_ref().unwrap().params.clone();
    close(handle.basis * p.delta, dvec3(-0.1, -0.2, 0.3));
}

/// With P selected last the handle is P's own frame, right-handed.
#[test]
fn local_handle_on_the_primary_side_is_that_clusters_own_frame() {
    let mut e = polygons(
        facing_walls(),
        vec![1, 0],
        Symmetry::x(),
        ActionContext::LOCAL,
    );
    e.dispatch(Command::Activate(Tool::Move)).unwrap();
    let handle = e.handle_frame().unwrap();
    close(handle.center, dvec3(1., 0.5, 1.));
    same_axes(
        handle.basis,
        DMat3::from_cols(DVec3::Z, -DVec3::Y, DVec3::X),
    );
}

/// A square tube round the X axis, open at both ends: x from `near` to
/// `far`, 2 up by 3 along Z. Not flat, its spread lined up with the item's
/// axes: Local's default frame (AFS-15), Z along the item's Y.
fn tube(near: f64, far: f64, first: u32) -> (Vec<DVec3>, Vec<Face>) {
    let ring = [(0., 0.), (2., 0.), (2., 3.), (0., 3.)];
    let points = [near, far]
        .into_iter()
        .flat_map(|x| ring.map(|(y, z)| dvec3(x, y, z)))
        .collect();
    let faces = (0..4)
        .map(|i| {
            let j = (i + 1) % 4;
            quad([first + i, first + j, first + 4 + j, first + 4 + i])
        })
        .collect();
    (points, faces)
}

/// S-09 on two tubes round the X axis, mirror images of each other (a
/// band round each arm). Each takes Local's default frame (AFS-15): Move
/// X 0.5 (along the item's Z) and Z 0.5 (the item's Y) move both alike,
/// and Move Y 0.5 (the item's X) slides them apart, mirror images.
#[test]
fn local_mirrored_tubes_move_as_mirror_images() {
    let (mut vertices, mut faces) = tube(1., 2., 0);
    let (more, other) = tube(-1., -2., 8);
    vertices.extend(more);
    faces.extend(other);
    let mesh = Mesh {
        vertices,
        faces: faces.into(),
        ..Default::default()
    };
    let before = mesh.vertices.to_vec();
    let mut e = polygons(mesh, (0..8).collect(), Symmetry::x(), ActionContext::LOCAL);
    e.dispatch(Command::Activate(Tool::Move)).unwrap();
    let pivots = e.live_pivots().unwrap().unwrap();
    let groups = &pivots.items[0].groups;
    assert_eq!(groups.len(), 2);
    close(groups[0].frame.basis.z_axis, DVec3::Y);
    same_axes(groups[1].twin.basis, groups[0].frame.basis);
    preview(&mut e, dvec3(0.5, 0.5, 0.5));
    let after = points(&e);
    for v in 0..8 {
        close(after[v] - before[v], dvec3(0.5, 0.5, 0.5));
    }
    for v in 8..16 {
        close(after[v] - before[v], dvec3(-0.5, 0.5, 0.5));
    }
}

/// One polygon on the ground lying across the X plane: x from −1 to 3,
/// 1 along Z, facing +Y.
fn across() -> Mesh {
    Mesh {
        vertices: vec![
            dvec3(-1., 0., 0.),
            dvec3(-1., 0., 1.),
            dvec3(3., 0., 1.),
            dvec3(3., 0., 0.),
        ],
        faces: vec![quad([0, 1, 2, 3])].into(),
        ..Default::default()
    }
}

/// S-02 (ACR-Q10): a selected polygon lying across the plane counts whole
/// for A-SEL. All four corners: X along its length, (1, 0, 0); Z its
/// normal, (0, 1, 0); Y = Z × X = (0, 0, −1). (Its two + side corners
/// alone are a line along Z.) The centre still comes from the + side's
/// points (S-01): (3, 0, 0.5).
#[test]
fn a_polygon_across_the_plane_votes_whole() {
    let mut e = polygons(
        across(),
        vec![0],
        Symmetry::x(),
        ActionContext {
            center: CenterMode::Selection,
            axis: AxisOrientation::Selection,
        },
    );
    e.dispatch(Command::Activate(Tool::Scale)).unwrap();
    let frame = e.handle_frame().unwrap();
    close(frame.center, dvec3(3., 0., 0.5));
    close(frame.basis.x_axis, DVec3::X);
    close(frame.basis.y_axis, -DVec3::Z);
    close(frame.basis.z_axis, DVec3::Y);
}

/// The same for an edge lying across the plane (by analogy, provisional):
/// the edges from (−1, 0, 0) to (3, 0, 0) and from (3, 0, 0) to (3, 0, 1).
/// With both ends of the first counted the points spread mostly along X;
/// its + side end and the second edge alone are a line along Z.
#[test]
fn an_edge_across_the_plane_votes_whole() {
    let mut e = polygons(
        across(),
        Vec::new(),
        Symmetry::x(),
        ActionContext {
            center: CenterMode::Selection,
            axis: AxisOrientation::Selection,
        },
    );
    e.dispatch(Command::Mode(Mode::Edge)).unwrap();
    e.scene.selection.edges = vec![(0, 3), (2, 3)].into();
    e.dispatch(Command::Activate(Tool::Scale)).unwrap();
    let frame = e.handle_frame().unwrap();
    assert!(frame.basis.x_axis.x > 0.9, "{}", frame.basis.x_axis);
}

/// A polygon wholly on the − side still doesn't vote: with the polygon
/// across the plane and a tilted one at x from −5 to −4 selected, the
/// frame is the one the polygon across the plane gives alone.
#[test]
fn a_polygon_on_the_other_side_still_does_not_vote() {
    let mut vertices = across().vertices;
    vertices.extend([
        dvec3(-5., 0., 0.),
        dvec3(-5., 3., 4.),
        dvec3(-4., 3., 4.),
        dvec3(-4., 0., 0.),
    ]);
    let mesh = Mesh {
        vertices,
        faces: vec![quad([0, 1, 2, 3]), quad([4, 5, 6, 7])].into(),
        ..Default::default()
    };
    let mut e = polygons(
        mesh,
        vec![0, 1],
        Symmetry::x(),
        ActionContext {
            center: CenterMode::Selection,
            axis: AxisOrientation::Selection,
        },
    );
    e.dispatch(Command::Activate(Tool::Scale)).unwrap();
    let frame = e.handle_frame().unwrap();
    close(frame.basis.x_axis, DVec3::X);
    close(frame.basis.z_axis, DVec3::Y);
}
