//! Vertex Remove edge cases (#1775), against the measured addendum
//! VTO-C13.1..C13.7 (vertex-tool-options-2026-11-03, 2026-12-20): each
//! selected point leaves its polygons; a polygon left under 3 corners is
//! deleted with nothing merged or filled; unselected points always stay.
use glam::DVec3;
use operandi_core::*;

fn face(vertices: Vec<u32>) -> Face {
    Face {
        vertices,
        uv: None,
        material: "Default".into(),
        smooth: false,
        part: None,
        material_label: None,
    }
}

/// `n`×`n` quads in z = 0; point `j * (n + 1) + i` sits at (i, j, 0).
fn grid(n: u32) -> Mesh {
    let w = n + 1;
    let mut m = Mesh {
        vertices: (0..w * w)
            .map(|k| DVec3::new((k % w) as f64, (k / w) as f64, 0.))
            .collect(),
        ..Default::default()
    };
    for j in 0..n {
        for i in 0..n {
            let k = j * w + i;
            m.faces.push(face(vec![k, k + 1, k + w + 1, k + w]));
        }
    }
    m.validate().unwrap();
    m
}

fn at(n: u32, i: u32, j: u32) -> u32 {
    j * (n + 1) + i
}

fn remove(m: &Mesh, sel: &[u32]) -> Mesh {
    let (out, _) = vertex_command_geometry(m, sel, VertexCommand::Remove).unwrap();
    out.validate().unwrap();
    out
}

/// Each polygon's corners as (x, y) positions.
fn corners(m: &Mesh) -> Vec<Vec<(i64, i64)>> {
    m.faces
        .iter()
        .map(|f| {
            f.vertices
                .iter()
                .map(|&v| {
                    let p = m.vertices[v as usize];
                    (p.x.round() as i64, p.y.round() as i64)
                })
                .collect()
        })
        .collect()
}

fn loose(m: &Mesh) -> usize {
    (0..m.vertices.len() as u32)
        .filter(|v| m.faces.iter().all(|f| !f.vertices.contains(v)))
        .count()
}

#[test]
fn case_a_two_joined_points_delete_the_quads_left_with_two_corners() {
    let out = remove(&grid(3), &[at(3, 1, 1), at(3, 2, 1)]);
    assert_eq!((out.vertices.len(), out.faces.len()), (14, 7));
    let c = corners(&out);
    // VTO-C13.1: remaining corners keep their order.
    assert!(c.contains(&vec![(0, 0), (1, 0), (0, 1)]));
    assert!(c.contains(&vec![(2, 0), (3, 0), (3, 1)]));
    assert_eq!(c.iter().filter(|f| f.len() == 3).count(), 4);
}

#[test]
fn case_b_a_whole_column_leaves_a_gap_and_no_triangles() {
    let sel: Vec<u32> = (0..5).map(|j| at(4, 2, j)).collect();
    let out = remove(&grid(4), &sel);
    assert_eq!((out.vertices.len(), out.faces.len()), (20, 8));
    assert!(out.faces.iter().all(|f| f.vertices.len() == 4));
}

#[test]
fn case_b_tube_ring_deletes_both_bands_and_keeps_the_end_ring_loose() {
    // Open 8-sided tube, 4 rings: point r * 8 + s.
    let mut m = Mesh {
        vertices: (0..32)
            .map(|k| {
                let a = (k % 8) as f64 * std::f64::consts::TAU / 8.;
                DVec3::new(a.cos(), a.sin(), (k / 8) as f64)
            })
            .collect(),
        ..Default::default()
    };
    for r in 0..3 {
        for s in 0..8 {
            let (a, b) = (r * 8 + s, r * 8 + (s + 1) % 8);
            m.faces.push(face(vec![a, b, b + 8, a + 8]));
        }
    }
    m.validate().unwrap();
    let ring1: Vec<u32> = (8..16).collect();
    let out = remove(&m, &ring1);
    assert_eq!((out.vertices.len(), out.faces.len()), (24, 8));
    // VTO-C13.5: ring 0 loses every polygon but its points stay.
    assert_eq!(loose(&out), 8);
}

#[test]
fn case_c_border_and_corner_points_make_triangles() {
    let out = remove(&grid(3), &[at(3, 1, 0)]);
    assert_eq!((out.vertices.len(), out.faces.len()), (15, 9));
    let c = corners(&out);
    assert!(c.contains(&vec![(0, 0), (1, 1), (0, 1)]));
    assert!(c.contains(&vec![(2, 0), (2, 1), (1, 1)]));
    let out = remove(&grid(3), &[at(3, 0, 0)]);
    assert_eq!((out.vertices.len(), out.faces.len()), (15, 9));
    assert!(corners(&out).contains(&vec![(1, 0), (1, 1), (0, 1)]));
}

#[test]
fn case_d_a_whole_quad_leaves_four_corner_triangles() {
    let sel = [at(3, 1, 1), at(3, 2, 1), at(3, 2, 2), at(3, 1, 2)];
    let out = remove(&grid(3), &sel);
    assert_eq!((out.vertices.len(), out.faces.len()), (12, 4));
    assert!(out.faces.iter().all(|f| f.vertices.len() == 3));
}

#[test]
fn case_e_a_touching_line_goes_and_its_far_end_stays_loose() {
    let mut m = grid(3);
    let up = m.vertices.len() as u32;
    m.vertices.push(DVec3::new(1., 1., 1.));
    m.vertices.push(DVec3::new(5., 0., 0.));
    m.vertices.push(DVec3::new(6., 0., 0.));
    m.faces.push(face(vec![at(3, 1, 1), up]));
    m.faces.push(face(vec![up + 1, up + 2]));
    let line = PolygonRepresentation::Polyline {
        closed: false,
        curve: CurveKind::Line,
    };
    m.attributes.representations = vec![PolygonRepresentation::Face; 9];
    m.attributes.representations.extend([line, line]);
    m.validate().unwrap();
    let out = remove(&m, &[at(3, 1, 1)]);
    assert_eq!((out.vertices.len(), out.faces.len()), (18, 10));
    assert_eq!(loose(&out), 1);
    assert_eq!(
        out.faces.iter().filter(|f| f.vertices.len() == 2).count(),
        1
    );
}

#[test]
fn case_f_triangle_goes_and_pentagon_keeps_its_corner_order() {
    let p = |x: f64, y: f64| DVec3::new(x, y, 0.);
    let m = Mesh {
        vertices: vec![
            p(0., 0.),
            p(1., 0.),
            p(0., 1.),
            p(3., 0.),
            p(5., 0.),
            p(6., 2.),
            p(4., 3.),
            p(2., 2.),
        ],
        faces: vec![face(vec![0, 1, 2]), face(vec![3, 4, 5, 6, 7])].into(),
        ..Default::default()
    };
    m.validate().unwrap();
    let out = remove(&m, &[0, 4, 6]);
    assert_eq!((out.vertices.len(), out.faces.len()), (5, 1));
    assert_eq!(corners(&out), vec![vec![(3, 0), (6, 2), (2, 2)]]);
    assert_eq!(loose(&out), 2);
}
