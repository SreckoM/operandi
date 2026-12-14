//! AFS-07: Polygon Bevel under a Linear falloff bevels every selected
//! polygon, including where the weight is 0: those corners get their new
//! points on top of the old ones (Shift and Inset scaled to 0), so the
//! result has the same topology as the bevel without a falloff.
//! Acceptance criteria:
//!
//! 1. Point and polygon counts equal the no-falloff bevel's.
//! 2. Every cap corner sits at source + weight x (full bevel's corner −
//!    source): exactly on its source point at weight 0, at the full Shift
//!    and Inset at weight 1. Checked per point (Vertex) and per polygon
//!    average (Averaged, the default).
//! 3. Undo gives the mesh back; the result saves and reopens.
use glam::DVec3;
use operandi_core::*;

const TOLERANCE: f64 = 1e-4;
const SHIFT: f64 = 0.5;
const INSET: f64 = 0.2;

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

/// 7×7-point grid, x and y from -3 to 3, with the middle row of six
/// polygons (y -1…0, x -3…3) selected.
fn grid() -> Editor {
    let mut vertices = Vec::new();
    for j in 0..7 {
        for i in 0..7 {
            vertices.push(DVec3::new(i as f64 - 3., j as f64 - 3., 0.));
        }
    }
    let mut faces = Vec::new();
    for j in 0..6 {
        for i in 0..6 {
            let a = j * 7 + i;
            faces.push(face(vec![a, a + 1, a + 8, a + 7]));
        }
    }
    let mut e = Editor::default();
    e.dispatch(Command::NewMesh).unwrap();
    e.scene.active_mut().unwrap().mesh = Mesh {
        vertices,
        faces: faces.into(),
        ..Default::default()
    }
    .into();
    e.dispatch(Command::Mode(Mode::Polygon)).unwrap();
    e.scene.selection.faces = SELECTED.to_vec().into();
    e
}

/// The middle row: polygons 12..18.
const SELECTED: [u32; 6] = [12, 13, 14, 15, 16, 17];

/// Weight 1 for x ≤ 0, falling to 0 at x 1 and staying 0 beyond: the
/// polygons from x 1 to 3 are all weight 0.
fn ramp() -> LinearFalloff {
    LinearFalloff {
        start: DVec3::ZERO,
        end: DVec3::X,
        ..Default::default()
    }
}

fn bevel(e: &mut Editor, falloff: Option<LinearFalloff>, mode: BevelFalloff) -> Mesh {
    e.dispatch(Command::Activate(Tool::Bevel)).unwrap();
    e.dispatch(Command::SpatialFalloff(falloff.map(Into::into)))
        .unwrap();
    let base = e.session.live.as_ref().unwrap().params.clone();
    let mut options = base.bevel.clone();
    options.falloff = mode;
    e.dispatch(Command::Preview(Parameters {
        shift: SHIFT,
        inset: INSET,
        group_polygons: false,
        bevel: options,
        ..base
    }))
    .unwrap();
    e.dispatch(Command::Drop).unwrap();
    (*e.scene.active().unwrap().mesh).clone()
}

fn check(mode: BevelFalloff) {
    let source = (*grid().scene.active().unwrap().mesh).clone();
    let full = bevel(&mut grid(), None, mode);
    let mut e = grid();
    let weighted = bevel(&mut e, Some(ramp()), mode);
    assert_eq!(
        (weighted.vertices.len(), weighted.faces.len()),
        (full.vertices.len(), full.faces.len()),
        "same topology as without a falloff"
    );
    let mut on_source = 0;
    for &f in &SELECTED {
        let corners = &source.faces[f as usize].vertices;
        let weights: Vec<f64> = corners
            .iter()
            .map(|&v| ramp().weight(source.vertices[v as usize]))
            .collect();
        let mean = weights.iter().sum::<f64>() / weights.len() as f64;
        for (c, &v) in corners.iter().enumerate() {
            let w = match mode {
                BevelFalloff::Vertex => weights[c],
                _ => mean,
            };
            let src = source.vertices[v as usize];
            let all = full.vertices[full.faces[f as usize].vertices[c] as usize];
            let new = weighted.faces[f as usize].vertices[c];
            assert!(new as usize >= source.vertices.len(), "a new point");
            let got = weighted.vertices[new as usize];
            let want = src + w * (all - src);
            assert!(
                (got - want).length() < TOLERANCE,
                "polygon {f} corner {c} weight {w}: {got:?} != {want:?}"
            );
            if w == 0. {
                on_source += 1;
            }
        }
    }
    assert!(on_source >= 8, "the two right polygons sit on their source");
    assert!(weighted.validate().is_ok());
    let reopened = persistence::decode(&persistence::encode(&e.scene).unwrap()).unwrap();
    assert_eq!(reopened.active().unwrap().mesh.faces, weighted.faces);
    e.dispatch(Command::Undo).unwrap();
    assert_eq!(e.scene.active().unwrap().mesh.vertices, source.vertices);
}

#[test]
fn afs07_zero_weight_corners_keep_their_points_per_vertex() {
    check(BevelFalloff::Vertex);
}

#[test]
fn afs07_zero_weight_polygons_keep_their_points_averaged() {
    check(BevelFalloff::Averaged);
}
