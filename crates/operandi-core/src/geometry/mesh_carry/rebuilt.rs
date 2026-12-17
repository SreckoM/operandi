//! A mesh rebuilt from new polygons that each come from an old one: every
//! edge command, Polygon Subdivide, Triangulate and the other tools that
//! build their result through `edges::edge_commands::rebuild` land here.
//!
//! The tool gives the family tree: each new polygon's template polygon
//! ([`OutFace::template`]: material, part, smoothing, sets, labels), each
//! corner's donor corner or [`CornerBlend`], and where each new point's
//! point data comes from ([`PointOrigin`]). The helper carries every kind
//! of data along it with these rules (design note revision 2):
//!
//! * Corner maps: a donor corner is copied; a blended corner blends UV
//!   coordinates inside its one source polygon ([`blend_uv`]); any other
//!   new corner is refused when the map has values anywhere.
//! * UV identity: a donor corner keeps its record id (`KeepId`); a blended
//!   corner with a UV gets an id of its own (`FreshId`; MC-Q8).
//! * Point data on a [`PointOrigin::Average`] point: the equal-weight
//!   average when every parent has a value, else absent; in a point set
//!   when every parent is. These are the design note's defaults; no tool
//!   on this path asks for another rule yet.
//! * Edge data by point pair: a crease stays only while a polygon still
//!   bounds its edge; edge sets and the exceptional-edge ledger are kept as
//!   they were (see MC-Q7 in docs/SPECIFICATION_QUESTIONS.md).
//!
//! What a tool's operation means (Subdivide's lowered crease weights and
//! smoothed UVs, Fractal) stays in the tool, applied to the result.
use crate::topology::edge_key;
use crate::{Face, Mesh, MeshAttributes, NormalRow, Result, TypedMap};
use glam::{DVec2, DVec3};
use std::collections::{BTreeMap, BTreeSet};

/// One output polygon: the source polygon it takes its tags from, and per
/// corner the source corner `(face, corner)` its corner data comes from.
/// A corner with no donor may instead name a `blend` of source corners for
/// its UVs; `blends` is either empty or one entry per corner.
pub(crate) struct OutFace {
    pub(crate) template: usize,
    pub(crate) vertices: Vec<u32>,
    pub(crate) donors: Vec<Option<(usize, usize)>>,
    pub(crate) blends: Vec<Option<CornerBlend>>,
}

/// Weighted source corners `((face, corner), weight)`; weights sum to 1.
pub(crate) type CornerBlend = Vec<((usize, usize), f64)>;

impl OutFace {
    /// An unchanged copy of source polygon `f` with new point ids.
    pub(crate) fn copy(mesh: &Mesh, f: usize, vertices: Vec<u32>) -> Self {
        Self {
            template: f,
            donors: (0..mesh.faces[f].vertices.len())
                .map(|c| Some((f, c)))
                .collect(),
            blends: Vec::new(),
            vertices,
        }
    }
}

/// Where a new point's point data (weights, colours, morph deltas, point
/// UVs, typed point maps, point-set membership) comes from. A point with
/// no origin listed has none.
#[derive(Clone, Copy, Debug)]
pub(crate) enum PointOrigin<'a> {
    /// A duplicate of this old point: every record it has is copied.
    Copy(u32),
    /// The equal-weight average of these old points (Polygon Subdivide).
    /// Kept apart from a weighted blend because typed point maps divide by
    /// the count while the other kinds multiply by its inverse, and the
    /// ports stay bit-identical (MC-Q6).
    Average(&'a [u32]),
}

/// The new points that have an origin, read one at a time, so a tool
/// that already keeps its own list (Subdivide's `NewPoint`s) lends it
/// instead of building a second one. A plain list of `(new point,
/// origin)` is one too.
pub(crate) trait NewPoints {
    /// How many new points have an origin.
    fn count(&self) -> usize;
    /// The `i`th of them: its number and its origin.
    fn origin(&self, i: usize) -> (u32, PointOrigin<'_>);
}

/// No new point has an origin.
pub(crate) const NO_NEW_POINTS: &[(u32, PointOrigin<'static>)] = &[];

impl NewPoints for [(u32, PointOrigin<'_>)] {
    fn count(&self) -> usize {
        self.len()
    }
    fn origin(&self, i: usize) -> (u32, PointOrigin<'_>) {
        self[i]
    }
}

/// Provisional UV rule for new corners (Jason, 2026-11-01): within one
/// source polygon, blend the UVs of the corners the new point was cut
/// between. Staying inside one polygon keeps UV seams intact. Absent if any
/// blended source corner has no UV.
pub(crate) fn blend_uv(rows: &[Vec<Option<DVec2>>], blend: &CornerBlend) -> Option<DVec2> {
    blend.iter().try_fold(DVec2::ZERO, |sum, &((f, c), w)| {
        Some(sum + *rows.get(f)?.get(c)?.as_ref()? * w)
    })
}

/// The mesh made of `vertices` and `faces`, with `source`'s data carried
/// along the family tree (`points` lists `(new point, origin)`). Refuses a
/// source with legacy per-polygon UVs, which this path cannot place on new
/// corners.
pub(crate) fn rebuilt(
    source: &Mesh,
    vertices: Vec<DVec3>,
    faces: Vec<OutFace>,
    points: &(impl NewPoints + ?Sized),
    what: &str,
) -> Result<Mesh> {
    if source.faces.iter().any(|f| f.uv.is_some()) {
        return Err(format!(
            "{what} cannot yet remap legacy per-polygon UVs; nothing changed"
        ));
    }
    rebuilt_with_face_uv(source, vertices, faces, points, what, |_| None)
}

/// As [`rebuilt`], with the caller supplying legacy UVs for each output
/// polygon.
pub(crate) fn rebuilt_with_face_uv(
    source: &Mesh,
    vertices: Vec<DVec3>,
    faces: Vec<OutFace>,
    points: &(impl NewPoints + ?Sized),
    what: &str,
    legacy_uv: impl Fn(&OutFace) -> Option<Vec<DVec2>>,
) -> Result<Mesh> {
    let uv_maps: BTreeMap<String, UvRows> = source
        .uv_maps
        .iter()
        .map(|(name, rows)| Ok((name.clone(), remap_uv_rows(rows, &faces, what)?)))
        .collect::<Result<_>>()?;
    let attributes = carried_attributes(&source.attributes, &uv_maps, &faces, points, what)?;
    // Consumed one by one: each polygon's corner list moves over and the
    // rest of its family tree goes as soon as it is used.
    let new_faces: Vec<Face> = faces
        .into_iter()
        .map(|f| carried_face(&source.faces[f.template], f, &legacy_uv))
        .collect();
    let mut out = Mesh {
        attributes: crate::Shared::new(attributes),
        vertices,
        faces: crate::Shared::new(new_faces),
        uv_maps: crate::Shared::new(uv_maps),
    };
    // Zero-area polygons flagged on purpose (Inset 0, a Spin's in-between
    // state) follow their polygon; the flag goes once the polygon has area
    // again.
    let flagged = std::mem::take(&mut out.attributes.degenerate_faces);
    out.attributes.degenerate_faces = flagged
        .into_iter()
        .filter(|&f| out.normal(f as usize) == DVec3::ZERO)
        .collect();
    let edges: BTreeSet<(u32, u32)> = out.edges().into_iter().collect();
    out.attributes
        .creases
        .retain(|c| edges.contains(&edge_key(c.a, c.b)));
    Ok(out)
}

type UvRows = Vec<Vec<Option<DVec2>>>;

/// A new polygon: its corners, legacy UVs from the caller, the rest from
/// its template polygon.
fn carried_face(
    template: &Face,
    f: OutFace,
    legacy_uv: &impl Fn(&OutFace) -> Option<Vec<DVec2>>,
) -> Face {
    let Face {
        vertices: _,
        uv: _,
        material,
        smooth,
        part,
        material_label,
    } = template;
    let uv = legacy_uv(&f);
    Face {
        vertices: f.vertices,
        uv,
        material: material.clone(),
        smooth: *smooth,
        part: part.clone(),
        material_label: material_label.clone(),
    }
}

/// Every attribute of the rebuilt mesh, field by field. `uv_maps` are the
/// new UV rows (record ids follow them).
fn carried_attributes(
    a: &MeshAttributes,
    uv_maps: &BTreeMap<String, UvRows>,
    faces: &[OutFace],
    points: &(impl NewPoints + ?Sized),
    what: &str,
) -> Result<MeshAttributes> {
    let MeshAttributes {
        typed_maps,
        vertex_sets,
        polygon_sets,
        edge_sets,
        creases,
        set_groups,
        point_uvs,
        corner_weights,
        corner_colors,
        extrude_edge_uses,
        relative_morphs,
        smoothing_labels,
        representations,
        uv_records,
        normal_map_order,
        corner_normals,
        point_weights,
        point_colors,
        degenerate_faces,
        solid_sketch,
        current_uv_map,
        map_order,
    } = a;
    // Corner data first, in this order: a refusal names the first map that
    // can't follow, as before.
    let uv_records = uv_records
        .iter()
        .map(|(name, rows)| {
            let uvs = uv_maps
                .get(name)
                .ok_or("UV record map has no coordinate map")?;
            Ok((name.clone(), remap_record_rows(rows, uvs, faces, what)?))
        })
        .collect::<Result<_>>()?;
    let corner_weights = remap_named(corner_weights, faces, what)?;
    let corner_colors = remap_named(corner_colors, faces, what)?;
    let corner_normals = corner_normals
        .iter()
        .map(|(name, rows)| Ok((name.clone(), remap_normals(rows, faces, what)?)))
        .collect::<Result<_>>()?;
    let typed_maps = typed_maps
        .iter()
        .map(|(name, m)| Ok((name.clone(), carried_typed_map(m, faces, what)?)))
        .collect::<Result<_>>()?;
    let follow = |set: &BTreeSet<u32>| -> BTreeSet<u32> {
        faces
            .iter()
            .enumerate()
            .filter(|(_, f)| set.contains(&(f.template as u32)))
            .map(|(i, _)| i as u32)
            .collect()
    };
    let mut out = MeshAttributes {
        typed_maps,
        vertex_sets: vertex_sets.clone(),
        polygon_sets: polygon_sets
            .iter()
            .map(|(name, set)| (name.clone(), follow(set)))
            .collect(),
        // Edge data by point pair; creases are checked against the new
        // edges once the polygons exist.
        edge_sets: edge_sets.clone(),
        creases: creases.clone(),
        set_groups: set_groups.clone(),
        point_uvs: point_uvs.clone(),
        corner_weights,
        corner_colors,
        // Kept as it was (MC-Q7); Subdivide and the edge commands refuse a
        // mesh that has one.
        extrude_edge_uses: extrude_edge_uses.clone(),
        relative_morphs: relative_morphs.clone(),
        smoothing_labels: by_template(smoothing_labels, faces),
        representations: by_template(representations, faces),
        uv_records,
        normal_map_order: normal_map_order.clone(),
        corner_normals,
        point_weights: point_weights.clone(),
        point_colors: point_colors.clone(),
        degenerate_faces: follow(degenerate_faces),
        // Whole-mesh records stay with the mesh.
        solid_sketch: solid_sketch.clone(),
        current_uv_map: current_uv_map.clone(),
        map_order: map_order.clone(),
    };
    carry_points(&mut out, points);
    Ok(out)
}

/// A per-polygon list read through each new polygon's template; an empty
/// list stays empty.
fn by_template<T: Clone>(items: &[T], faces: &[OutFace]) -> Vec<T> {
    if items.is_empty() {
        return Vec::new();
    }
    faces.iter().map(|f| items[f.template].clone()).collect()
}

/// A typed map's corner rows follow the donors (an empty corner list stays
/// empty); its point values are carried with the other point data.
fn carried_typed_map(m: &TypedMap, faces: &[OutFace], what: &str) -> Result<TypedMap> {
    let TypedMap {
        kind,
        dimension,
        zero_default,
        points,
        corners,
    } = m;
    Ok(TypedMap {
        kind: kind.clone(),
        dimension: *dimension,
        zero_default: *zero_default,
        points: points.clone(),
        corners: if corners.is_empty() {
            Vec::new()
        } else {
            remap_rows(corners, faces, what)?
        },
    })
}

/// Named per-corner maps, each remapped.
fn remap_named<T: Clone>(
    maps: &BTreeMap<String, Vec<Vec<Option<T>>>>,
    faces: &[OutFace],
    what: &str,
) -> Result<BTreeMap<String, Vec<Vec<Option<T>>>>> {
    maps.iter()
        .map(|(name, rows)| Ok((name.clone(), remap_rows(rows, faces, what)?)))
        .collect()
}

/// A normal map, remapped as plain rows.
fn remap_normals(rows: &[NormalRow], faces: &[OutFace], what: &str) -> Result<Vec<NormalRow>> {
    let rows = remap_rows(&crate::normal_rows_to_options(rows), faces, what)?;
    Ok(crate::normal_rows_from_options(rows))
}

/// The refusal for a new corner that has neither a donor nor a blend in a
/// map that has values.
fn no_rule(what: &str) -> String {
    format!("{what} cannot yet interpolate UVs or corner maps for new points; nothing changed")
}

/// UV rows for `faces`: donors copy, blends interpolate, other new corners
/// are refused when the map has any UVs (as `remap_rows`).
fn remap_uv_rows(rows: &[Vec<Option<DVec2>>], faces: &[OutFace], what: &str) -> Result<UvRows> {
    let assigned = rows.iter().flatten().any(Option::is_some);
    let mut out = Vec::with_capacity(faces.len());
    for f in faces {
        let mut row = Vec::with_capacity(f.donors.len());
        for (c, donor) in f.donors.iter().enumerate() {
            match (donor, f.blends.get(c).and_then(Option::as_ref)) {
                (Some((sf, sc)), _) => {
                    row.push(rows.get(*sf).and_then(|r| r.get(*sc)).cloned().flatten())
                }
                (None, Some(blend)) => row.push(blend_uv(rows, blend)),
                (None, None) if assigned => return Err(no_rule(what)),
                (None, None) => row.push(None),
            }
        }
        out.push(row);
    }
    Ok(out)
}

/// UV record ids for `faces`: donors copy (`KeepId`); a blended corner
/// with a UV gets a fresh id of its own (`FreshId`; records only say which
/// corners share a UV).
fn remap_record_rows(
    rows: &[Vec<Option<u32>>],
    uvs: &[Vec<Option<DVec2>>],
    faces: &[OutFace],
    what: &str,
) -> Result<Vec<Vec<Option<u32>>>> {
    let mut next = rows
        .iter()
        .flatten()
        .flatten()
        .max()
        .map_or(0, |m| u64::from(*m) + 1);
    let assigned = rows.iter().flatten().any(Option::is_some);
    let mut out = Vec::with_capacity(faces.len());
    for (fi, f) in faces.iter().enumerate() {
        let mut row = Vec::with_capacity(f.donors.len());
        for (c, donor) in f.donors.iter().enumerate() {
            match (donor, f.blends.get(c).and_then(Option::as_ref)) {
                (Some((sf, sc)), _) => {
                    row.push(rows.get(*sf).and_then(|r| r.get(*sc)).cloned().flatten())
                }
                (None, Some(_)) => row.push(if uvs[fi][c].is_some() {
                    let id = u32::try_from(next)
                        .map_err(|_| format!("{what} exhausted UV record ids"))?;
                    next += 1;
                    Some(id)
                } else {
                    None
                }),
                (None, None) if assigned => return Err(no_rule(what)),
                (None, None) => row.push(None),
            }
        }
        out.push(row);
    }
    Ok(out)
}

/// Corner rows for `faces`: donors copy; any other new corner is refused
/// when the map has values (blends are for UVs only).
fn remap_rows<T: Clone>(
    rows: &[Vec<Option<T>>],
    faces: &[OutFace],
    what: &str,
) -> Result<Vec<Vec<Option<T>>>> {
    let assigned = rows.iter().flatten().any(Option::is_some);
    let mut out = Vec::with_capacity(faces.len());
    for f in faces {
        let mut row = Vec::with_capacity(f.donors.len());
        for donor in &f.donors {
            match donor {
                Some((sf, sc)) => {
                    row.push(rows.get(*sf).and_then(|r| r.get(*sc)).cloned().flatten())
                }
                None if assigned => return Err(no_rule(what)),
                None => row.push(None),
            }
        }
        out.push(row);
    }
    Ok(out)
}

/// Point data of the new points: copies first, then averages (an average
/// reads only old points). A mesh with no point data skips this.
fn carry_points(a: &mut MeshAttributes, points: &(impl NewPoints + ?Sized)) {
    let has_point_data = !(a.vertex_sets.is_empty()
        && a.point_uvs.is_empty()
        && a.relative_morphs.is_empty()
        && a.point_weights.is_empty()
        && a.point_colors.is_empty()
        && a.typed_maps.is_empty());
    if !has_point_data {
        return;
    }
    for i in 0..points.count() {
        if let (new, PointOrigin::Copy(old)) = points.origin(i) {
            copy_point(a, new, old);
        }
    }
    average_points(a, points);
}

/// Each `Average` point's parents.
fn averages(points: &(impl NewPoints + ?Sized)) -> impl Iterator<Item = (u32, &[u32])> {
    (0..points.count()).filter_map(|i| match points.origin(i) {
        (new, PointOrigin::Average(parents)) => Some((new, parents)),
        (_, PointOrigin::Copy(_)) => None,
    })
}

/// Every point record of `old` copied onto `new`.
fn copy_point(o: &mut MeshAttributes, new: u32, old: u32) {
    for set in o.vertex_sets.values_mut() {
        if set.contains(&old) {
            set.insert(new);
        }
    }
    for m in o.point_uvs.values_mut() {
        if let Some(&v) = m.get(&old) {
            m.insert(new, v);
        }
    }
    for m in o.relative_morphs.values_mut() {
        if let Some(&v) = m.get(&old) {
            m.insert(new, v);
        }
    }
    for m in o.point_weights.values_mut() {
        if let Some(&v) = m.get(&old) {
            m.insert(new, v);
        }
    }
    for m in o.point_colors.values_mut() {
        if let Some(&v) = m.get(&old) {
            m.insert(new, v);
        }
    }
    for m in o.typed_maps.values_mut() {
        if let Some(v) = m.points.get(&old).cloned() {
            m.points.insert(new, v);
        }
    }
}

/// Each new point takes the average of its parents' point data when every
/// parent has a value, and joins a point set when every parent is in it.
fn average_points(a: &mut MeshAttributes, points: &(impl NewPoints + ?Sized)) {
    for m in a.point_weights.values_mut() {
        average(m, points);
    }
    for m in a.point_colors.values_mut() {
        average(m, points);
    }
    for m in a.relative_morphs.values_mut() {
        average(m, points);
    }
    for m in a.point_uvs.values_mut() {
        average(m, points);
    }
    for map in a.typed_maps.values_mut() {
        average_rows(&mut map.points, points);
    }
    for set in a.vertex_sets.values_mut() {
        for (new, parents) in averages(points) {
            if parents.iter().all(|s| set.contains(s)) {
                set.insert(new);
            }
        }
    }
}

/// One point map: the sum of each parent's value times 1/n.
fn average<T: Copy + std::ops::Add<Output = T> + std::ops::Mul<f64, Output = T>>(
    map: &mut BTreeMap<u32, T>,
    points: &(impl NewPoints + ?Sized),
) {
    for (new, parents) in averages(points) {
        let values: Option<Vec<T>> = parents.iter().map(|s| map.get(s).copied()).collect();
        if let Some(values) = values
            && let Some((first, rest)) = values.split_first()
        {
            let w = 1. / values.len() as f64;
            let sum = rest.iter().fold(*first * w, |acc, v| acc + *v * w);
            map.insert(new, sum);
        }
    }
}

/// A typed point map: the sum of each parent's row divided by n, when all
/// parents have rows of one length.
fn average_rows(map: &mut BTreeMap<u32, Vec<f64>>, points: &(impl NewPoints + ?Sized)) {
    for (new, parents) in averages(points) {
        let values: Option<Vec<&Vec<f64>>> = parents.iter().map(|s| map.get(s)).collect();
        if let Some(values) = values
            && let Some(first) = values.first()
            && values.iter().all(|v| v.len() == first.len())
        {
            let mut sum = vec![0.; first.len()];
            for v in &values {
                for (s, x) in sum.iter_mut().zip(v.iter()) {
                    *s += x / values.len() as f64;
                }
            }
            map.insert(new, sum);
        }
    }
}

/// The old `rebuild` against the new, on random meshes and family trees.
#[cfg(test)]
pub(crate) mod rebuilt_old_vs_new_tests;
