//! A new mesh made of some of a mesh's polygons (or fewer of their
//! corners) and some of its points: Cut, Copy, Duplicate and the curve
//! and meshop copies build theirs here.
//!
//! Kept elements keep their data; data of dropped elements goes. Points
//! and polygons keep their old order. UV identity: every kept corner keeps
//! its record id (`KeepId`). Whole-mesh records are not carried (the copy
//! is a new mesh): see "Mesh data carry" MC-Q4 in
//! docs/SPECIFICATION_QUESTIONS.md.
use crate::{Face, Mesh, MeshAttributes, MeshCrease};
use std::collections::{BTreeMap, BTreeSet};

/// One polygon of a subset: the source polygon and which of its corners
/// stay, in order.
pub(crate) struct KeptFace {
    pub source: usize,
    pub corners: Vec<usize>,
}

/// What a polygon that keeps only some of its corners keeps of the
/// records that describe a whole polygon (polygon-set membership, the
/// degenerate-polygon list). Its material, part, smoothing, kind and
/// smoothing label always stay.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PartialPolygonRecords {
    /// Kept, like a whole polygon's.
    Kept,
    /// Dropped: only whole polygons stay in sets (Clipboard; the design
    /// note's `WholeOnly`), since a polygon with fewer corners is a new
    /// shape.
    WholeOnly,
}

/// The new mesh: `faces` (in that order), the points their kept corners
/// use and `extra_points` (numbers past the point list are ignored).
/// Returns the mesh, not yet validated, and each source point's new
/// index.
///
/// Panics, as `clipboard::subset` always did, when a kept polygon or
/// corner is past its list or a corner list is shorter than its polygon.
pub(crate) fn subset(
    source: &Mesh,
    faces: &[KeptFace],
    extra_points: &BTreeSet<u32>,
    partial: PartialPolygonRecords,
) -> (Mesh, Vec<Option<u32>>) {
    let Mesh {
        attributes,
        vertices,
        faces: _,
        uv_maps,
    } = source;
    let point = kept_points(source, faces, extra_points);
    let id = |v: u32| point.get(v as usize).copied().flatten();
    let mut out = Mesh {
        vertices: point
            .iter()
            .enumerate()
            .filter(|(_, p)| p.is_some())
            .map(|(v, _)| vertices[v])
            .collect(),
        ..Mesh::default()
    };
    let whole = kept_faces(source, faces, &id, &mut out, partial);
    out.uv_maps = uv_maps
        .iter()
        .map(|(k, rows)| (k.clone(), corners(rows, faces)))
        .collect();
    // Polyline spans aren't surface edges; filtering on all spans is fine.
    let edges: BTreeSet<(u32, u32)> = (0..out.faces.len())
        .flat_map(|f| out.element_spans(f).collect::<Vec<_>>())
        .map(|(a, b)| (a.min(b), a.max(b)))
        .collect();
    *out.attributes = attributes_subset(attributes, faces, &id, &whole, &edges);
    (out, point)
}

/// Every attribute field of a subset, named with no `..`.
fn attributes_subset(
    a: &MeshAttributes,
    faces: &[KeptFace],
    id: &impl Fn(u32) -> Option<u32>,
    whole: &BTreeMap<usize, u32>,
    edges: &BTreeSet<(u32, u32)>,
) -> MeshAttributes {
    let MeshAttributes {
        typed_maps: _,
        vertex_sets,
        polygon_sets,
        edge_sets: _,
        set_groups,
        point_uvs,
        corner_weights,
        corner_colors,
        // Not carried: the copy is checked afresh (MC-Q4).
        extrude_edge_uses: _,
        relative_morphs,
        smoothing_labels,
        representations,
        creases: _,
        uv_records,
        normal_map_order,
        corner_normals,
        point_weights,
        point_colors,
        degenerate_faces,
        // Whole-mesh records of the source, not carried (MC-Q4).
        solid_sketch: _,
        current_uv_map: _,
        map_order,
    } = a;
    let (creases, edge_sets) = edge_records(a, id, edges);
    MeshAttributes {
        typed_maps: typed_maps(a, faces, id),
        vertex_sets: vertex_sets
            .iter()
            .map(|(k, s)| (k.clone(), s.iter().filter_map(|&v| id(v)).collect()))
            .collect(),
        polygon_sets: polygon_sets
            .iter()
            .map(|(k, s)| (k.clone(), polygons(s, whole)))
            .collect(),
        edge_sets,
        set_groups: set_groups.clone(),
        point_uvs: points(point_uvs, id),
        corner_weights: corner_maps(corner_weights, faces),
        corner_colors: corner_maps(corner_colors, faces),
        extrude_edge_uses: BTreeMap::new(),
        relative_morphs: points(relative_morphs, id),
        smoothing_labels: if smoothing_labels.is_empty() {
            Vec::new()
        } else {
            faces
                .iter()
                .map(|f| smoothing_labels[f.source].clone())
                .collect()
        },
        representations: if representations.is_empty() {
            Vec::new()
        } else {
            faces.iter().map(|f| representations[f.source]).collect()
        },
        creases,
        uv_records: corner_maps(uv_records, faces),
        normal_map_order: normal_map_order.clone(),
        corner_normals: corner_maps(corner_normals, faces),
        point_weights: points(point_weights, id),
        point_colors: points(point_colors, id),
        degenerate_faces: polygons(degenerate_faces, whole),
        solid_sketch: None,
        current_uv_map: None,
        // The part keeps its maps' order (VMO-01).
        map_order: map_order.clone(),
    }
}

/// Each source point's new index: the points the kept corners use and
/// `extra_points`, in their old order.
fn kept_points(
    source: &Mesh,
    faces: &[KeptFace],
    extra_points: &BTreeSet<u32>,
) -> Vec<Option<u32>> {
    let mut keep = vec![false; source.vertices.len()];
    for f in faces {
        for &c in &f.corners {
            keep[source.faces[f.source].vertices[c] as usize] = true;
        }
    }
    for &v in extra_points {
        if let Some(k) = keep.get_mut(v as usize) {
            *k = true;
        }
    }
    let mut next = 0u32;
    keep.iter()
        .map(|&k| {
            k.then(|| {
                next += 1;
                next - 1
            })
        })
        .collect()
}

/// The kept polygons into `out`. Returns source polygon -> new polygon for
/// the polygons whose whole-polygon records stay (`partial`).
fn kept_faces(
    source: &Mesh,
    faces: &[KeptFace],
    id: &impl Fn(u32) -> Option<u32>,
    out: &mut Mesh,
    partial: PartialPolygonRecords,
) -> BTreeMap<usize, u32> {
    let mut whole: BTreeMap<usize, u32> = BTreeMap::new();
    for (i, f) in faces.iter().enumerate() {
        let Face {
            vertices,
            uv,
            material,
            smooth,
            part,
            material_label,
        } = &source.faces[f.source];
        out.faces.push(Face {
            vertices: f
                .corners
                .iter()
                .map(|&c| id(vertices[c]).expect("kept"))
                .collect(),
            uv: uv
                .as_ref()
                .map(|uv| f.corners.iter().map(|&c| uv[c]).collect()),
            material: material.clone(),
            smooth: *smooth,
            part: part.clone(),
            material_label: material_label.clone(),
        });
        if partial == PartialPolygonRecords::Kept || f.corners.len() == vertices.len() {
            whole.insert(f.source, i as u32);
        }
    }
    whole
}

/// Per-corner rows: each kept polygon's kept corners.
fn corners<R: crate::CornerRow>(rows: &[R], faces: &[KeptFace]) -> Vec<R> {
    faces
        .iter()
        .map(|f| {
            let row = &rows[f.source];
            f.corners.iter().map(|&c| row[c].clone()).collect()
        })
        .collect()
}

/// Named per-corner maps, each cut to the kept corners.
fn corner_maps<R: crate::CornerRow>(
    maps: &BTreeMap<String, Vec<R>>,
    faces: &[KeptFace],
) -> BTreeMap<String, Vec<R>> {
    maps.iter()
        .map(|(k, rows)| (k.clone(), corners(rows, faces)))
        .collect()
}

/// Per-point records, under each kept point's new index.
fn points<T: Clone>(
    m: &BTreeMap<String, BTreeMap<u32, T>>,
    id: &impl Fn(u32) -> Option<u32>,
) -> BTreeMap<String, BTreeMap<u32, T>> {
    m.iter()
        .map(|(k, map)| {
            (
                k.clone(),
                map.iter()
                    .filter_map(|(v, x)| id(*v).map(|i| (i, x.clone())))
                    .collect(),
            )
        })
        .collect()
}

/// A set of polygon numbers, under the new numbers of the polygons whose
/// whole-polygon records stay.
fn polygons(set: &BTreeSet<u32>, whole: &BTreeMap<usize, u32>) -> BTreeSet<u32> {
    set.iter()
        .filter_map(|f| whole.get(&(*f as usize)).copied())
        .collect()
}

/// Typed maps: point values under the new point numbers, corner rows of
/// the kept corners.
fn typed_maps(
    a: &MeshAttributes,
    faces: &[KeptFace],
    id: &impl Fn(u32) -> Option<u32>,
) -> BTreeMap<String, crate::TypedMap> {
    a.typed_maps
        .iter()
        .map(|(k, m)| {
            let mut m = m.clone();
            m.points = m
                .points
                .iter()
                .filter_map(|(v, x)| id(*v).map(|i| (i, x.clone())))
                .collect();
            if !m.corners.is_empty() {
                m.corners = corners(&m.corners, faces);
            }
            (k.clone(), m)
        })
        .collect()
}

/// Named edge selection sets.
type EdgeSets = BTreeMap<String, BTreeSet<(u32, u32)>>;

/// Creases and edge sets: renumbered, kept only on an edge of a kept
/// polygon (`edges`).
fn edge_records(
    a: &MeshAttributes,
    id: &impl Fn(u32) -> Option<u32>,
    edges: &BTreeSet<(u32, u32)>,
) -> (Vec<MeshCrease>, EdgeSets) {
    let creases = a
        .creases
        .iter()
        .filter_map(|c| {
            let (x, y) = (id(c.a)?, id(c.b)?);
            let (x, y) = (x.min(y), x.max(y));
            edges.contains(&(x, y)).then(|| MeshCrease {
                a: x,
                b: y,
                ..c.clone()
            })
        })
        .collect();
    let edge_sets = a
        .edge_sets
        .iter()
        .map(|(k, s)| {
            (
                k.clone(),
                s.iter()
                    .filter_map(|&(x, y)| {
                        let (x, y) = (id(x)?, id(y)?);
                        let e = (x.min(y), x.max(y));
                        edges.contains(&e).then_some(e)
                    })
                    .collect(),
            )
        })
        .collect();
    (creases, edge_sets)
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::DVec3;

    /// A quad in a polygon set, copied with three of its corners.
    #[test]
    fn a_partial_polygon_keeps_its_sets_only_when_asked() {
        let mut mesh = Mesh {
            vertices: vec![DVec3::ZERO, DVec3::X, DVec3::new(1., 1., 0.), DVec3::Y],
            ..Default::default()
        };
        mesh.faces.push(Face {
            vertices: vec![0, 1, 2, 3],
            uv: None,
            material: "Red".into(),
            smooth: false,
            part: None,
            material_label: None,
        });
        mesh.attributes
            .polygon_sets
            .insert("set".into(), BTreeSet::from([0]));
        let three = [KeptFace {
            source: 0,
            corners: vec![0, 1, 2],
        }];
        let none = BTreeSet::new();
        let (kept, _) = subset(&mesh, &three, &none, PartialPolygonRecords::Kept);
        let (whole_only, points) = subset(&mesh, &three, &none, PartialPolygonRecords::WholeOnly);
        assert_eq!(kept.attributes.polygon_sets["set"], BTreeSet::from([0]));
        assert!(whole_only.attributes.polygon_sets["set"].is_empty());
        assert_eq!(whole_only.faces[0].material, "Red");
        assert_eq!(points, [Some(0), Some(1), Some(2), None]);
        whole_only.validate().unwrap();
    }
}
