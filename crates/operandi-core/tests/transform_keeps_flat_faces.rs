//! AFS-06: a component transform under a falloff that squashes some
//! polygons flat (zero area) applies and keeps them, instead of refusing
//! the whole edit. Acceptance criteria:
//!
//! 1. Scale 200 % under a Linear falloff with Symmetric Start, and with
//!    Symmetric End, applies; the squashed polygon is kept (same polygon
//!    list) and every point lands where the weighted scale puts it.
//! 2. The Transform tool's Scale does the same.
//! 3. Undo gives the mesh back; redo flattens it again; the result saves
//!    and reopens.
//! 4. A later transform that gives the polygon its area back clears its
//!    flat mark, so it is an ordinary polygon again.
//! 5. Genuinely invalid results are still refused: a non-finite value.
use glam::DVec3;
use operandi_core::*;

const TOLERANCE: f64 = 1e-4;

fn face(vertices: Vec<u32>) -> Face {
    Face {
        vertices,
        uv: None,
        material: String::new(),
        smooth: false,
        part: None,
        material_label: None,
    }
}

/// A strip of unit-high quads in the XY plane whose columns sit at `xs`.
fn strip(xs: &[f64]) -> Editor {
    let mut vertices = Vec::new();
    for &x in xs {
        vertices.push(DVec3::new(x, 0., 0.));
        vertices.push(DVec3::new(x, 1., 0.));
    }
    let faces: Vec<Face> = (0..xs.len() as u32 - 1)
        .map(|i| face(vec![2 * i, 2 * i + 2, 2 * i + 3, 2 * i + 1]))
        .collect();
    let mut e = Editor::default();
    e.dispatch(Command::NewMesh).unwrap();
    e.scene.active_mut().unwrap().mesh = Mesh {
        vertices,
        faces: faces.into(),
        ..Default::default()
    }
    .into();
    e.dispatch(Command::ActionContext(ActionContext {
        center: CenterMode::Origin,
        axis: AxisOrientation::World,
    }))
    .unwrap();
    e.dispatch(Command::Mode(Mode::Vertex)).unwrap();
    e
}

fn linear(start: f64, end: f64, symmetric: FalloffSymmetric) -> Falloff {
    LinearFalloff {
        start: DVec3::new(start, 0., 0.),
        end: DVec3::new(end, 0., 0.),
        symmetric,
        ..Default::default()
    }
    .into()
}

fn mesh(e: &Editor) -> Mesh {
    (*e.scene.active().unwrap().mesh).clone()
}

fn run(e: &mut Editor, tool: Tool, p: impl FnOnce(Parameters) -> Parameters) -> Result<()> {
    e.dispatch(Command::Activate(tool)).unwrap();
    let base = e.session.live.as_ref().unwrap().params.clone();
    let out = e.dispatch(Command::Preview(p(base)));
    if out.is_ok() {
        e.dispatch(Command::Drop).unwrap();
    } else {
        e.dispatch(Command::Cancel).unwrap();
    }
    out
}

fn scale(e: &mut Editor, factor: f64) -> Result<()> {
    run(e, Tool::Scale, |p| Parameters {
        delta: DVec3::splat(factor),
        ..p
    })
}

/// Each point scaled about the origin by its weight's share of `factor`.
fn expected(before: &Mesh, f: &Falloff, factor: f64) -> Vec<DVec3> {
    let Falloff::Linear(l) = f else {
        unreachable!()
    };
    before
        .vertices
        .iter()
        .map(|&p| p + l.weight(p) * (p * factor - p))
        .collect()
}

fn same_points(got: &[DVec3], want: &[DVec3]) {
    assert_eq!(got.len(), want.len());
    for (a, b) in got.iter().zip(want) {
        assert!((*a - *b).length() < TOLERANCE, "{a:?} != {b:?}");
    }
}

/// Scales `xs` 200 % under `falloff` and checks polygon `flat` came out
/// with no area and was kept.
fn scale_flattens(xs: &[f64], falloff: Falloff, flat: usize) -> Editor {
    let mut e = strip(xs);
    e.dispatch(Command::SpatialFalloff(Some(falloff))).unwrap();
    let before = mesh(&e);
    scale(&mut e, 2.).expect("the squashed polygon is kept, not refused");
    let after = mesh(&e);
    assert_eq!(after.faces, before.faces, "every polygon kept");
    same_points(&after.vertices, &expected(&before, &falloff, 2.));
    assert!(
        after.normal(flat).length() < TOLERANCE,
        "polygon {flat} flat"
    );
    assert!(after.validate().is_ok());
    e
}

#[test]
fn afs06_scale_under_symmetric_start_keeps_flat_polygon() {
    // Weight 0 at End (x -2), 1 at Start (x -3) and, mirrored, at x -1:
    // the column at -1 doubles onto the one at -2.
    let falloff = linear(-3., -2., FalloffSymmetric::Start);
    scale_flattens(&[-3., -2., -1., 0.], falloff, 1);
}

#[test]
fn afs06_scale_under_symmetric_end_keeps_flat_polygon() {
    // Weight 1 at Start (x -2), 0 at End (x -3) and, mirrored, at x -1:
    // the column at -2 doubles onto the one at -4.
    let falloff = linear(-2., -3., FalloffSymmetric::End);
    scale_flattens(&[-4., -2., -1.], falloff, 0);
}

#[test]
fn afs06_transform_tool_scale_keeps_flat_polygon() {
    let falloff = linear(-3., -2., FalloffSymmetric::Start);
    let mut e = strip(&[-3., -2., -1., 0.]);
    e.dispatch(Command::SpatialFalloff(Some(falloff))).unwrap();
    let before = mesh(&e);
    run(&mut e, Tool::Transform, |p| Parameters {
        scale_delta: DVec3::splat(2.),
        ..p
    })
    .expect("kept, not refused");
    let after = mesh(&e);
    assert_eq!(after.faces, before.faces);
    same_points(&after.vertices, &expected(&before, &falloff, 2.));
    assert!(after.normal(1).length() < TOLERANCE);
}

#[test]
fn afs06_flat_result_undoes_redoes_and_reopens() {
    let mut e = scale_flattens(
        &[-3., -2., -1., 0.],
        linear(-3., -2., FalloffSymmetric::Start),
        1,
    );
    let after = mesh(&e);
    e.dispatch(Command::Undo).unwrap();
    assert!(mesh(&e).normal(1).length() > TOLERANCE);
    e.dispatch(Command::Redo).unwrap();
    assert_eq!(mesh(&e), after);
    let reopened = persistence::decode(&persistence::encode(&e.scene).unwrap()).unwrap();
    let back = &reopened.active().unwrap().mesh;
    assert_eq!(back.vertices, after.vertices);
    assert_eq!(back.faces, after.faces);
    assert!(back.validate().is_ok());
}

#[test]
fn afs06_polygon_given_area_back_loses_its_flat_mark() {
    let mut e = scale_flattens(
        &[-3., -2., -1., 0.],
        linear(-3., -2., FalloffSymmetric::Start),
        1,
    );
    assert!(mesh(&e).attributes.degenerate_faces.contains(&1));
    // Without the falloff, a move of one flattened corner opens it again.
    e.dispatch(Command::SpatialFalloff(None)).unwrap();
    let id = e.scene.active().unwrap().id;
    e.dispatch(Command::Select {
        item: id,
        hit: Component::Vertex(4),
        replace: true,
        remove: false,
    })
    .unwrap();
    run(&mut e, Tool::Move, |p| Parameters {
        delta: DVec3::X,
        ..p
    })
    .unwrap();
    let m = mesh(&e);
    assert!(m.normal(1).length() > TOLERANCE);
    assert!(!m.attributes.degenerate_faces.contains(&1));
    assert!(m.validate().is_ok());
}

#[test]
fn afs06_non_finite_values_are_still_refused() {
    let mut e = strip(&[-3., -2., -1., 0.]);
    let before = mesh(&e);
    assert!(
        run(&mut e, Tool::Move, |p| Parameters {
            delta: DVec3::new(f64::NAN, 0., 0.),
            ..p
        })
        .is_err()
    );
    assert_eq!(mesh(&e), before);
}
