//! `MeshCarry` step 2: Append. Another mesh's points and polygons go after
//! the target's, with every kind of extra data. The incoming mesh's point
//! and polygon numbers move past the target's ([`Offsets`]); a map that
//! only one side has gets absent entries on the other side; maps of the
//! same name join; UV record ids are offset so the two meshes' UV islands
//! never share an id (the `OffsetIds` UV identity of the design note).
//!
//! The rules are written once per *kind* of data (per point, per corner,
//! per polygon, sets, mesh-wide), not once per field, so the next tool that
//! adds polygons reuses them. Every field of `Mesh`, `MeshAttributes` and
//! `Face` is named in [`append`] with no `..`.
use crate::{Face, Mesh, MeshAttributes, MeshCrease, NormalRow, Result, TypedMap};
use std::collections::{BTreeMap, BTreeSet};

/// How far the incoming mesh's numbers move: past the target's points and
/// polygons.
#[derive(Clone, Copy, Debug)]
struct Offsets {
    points: u32,
    faces: u32,
}

impl Offsets {
    fn point(self, v: u32) -> u32 {
        v + self.points
    }
    fn face(self, f: u32) -> u32 {
        f + self.faces
    }
    fn edge(self, (a, b): (u32, u32)) -> (u32, u32) {
        (self.point(a), self.point(b))
    }
}

/// A row of corner values for one polygon that can say "nothing here".
trait AbsentRow: Clone {
    fn absent(corners: usize) -> Self;
}

impl<T: Clone> AbsentRow for Vec<Option<T>> {
    fn absent(corners: usize) -> Self {
        vec![None; corners]
    }
}

impl AbsentRow for NormalRow {
    fn absent(corners: usize) -> Self {
        NormalRow::absent(corners)
    }
}

/// An absent row for each polygon.
fn absent_rows<R: AbsentRow>(faces: &[Face]) -> Vec<R> {
    faces.iter().map(|f| R::absent(f.vertices.len())).collect()
}

/// Named corner maps join. A map only one side has gets absent rows for
/// the other side's polygons; the incoming rows go through `incoming`
/// (a copy, or new UV record ids), which is also told the target's rows
/// so far.
fn join_corner_maps<R: AbsentRow>(
    out: &mut BTreeMap<String, Vec<R>>,
    from: &BTreeMap<String, Vec<R>>,
    target_faces: &[Face],
    incoming_faces: &[Face],
    mut incoming: impl FnMut(&[R], &[R]) -> Result<Vec<R>>,
) -> Result<()> {
    for name in from.keys() {
        out.entry(name.clone())
            .or_insert_with(|| absent_rows(target_faces));
    }
    for (name, rows) in out.iter_mut() {
        match from.get(name) {
            Some(new) => {
                let new = incoming(rows, new)?;
                rows.extend(new);
            }
            None => rows.extend(absent_rows::<R>(incoming_faces)),
        }
    }
    Ok(())
}

/// Copy the incoming rows as they are.
fn copied<R: Clone>(_: &[R], new: &[R]) -> Result<Vec<R>> {
    Ok(new.to_vec())
}

/// `OffsetIds`: the incoming UV record ids move past the largest id the
/// target's map has, so equal coordinates never merge two islands.
/// Source ids stay as they are; a missing (legacy) id stays unknown rather
/// than inferring a seam.
fn offset_uv_ids(
    target: &[Vec<Option<u32>>],
    new: &[Vec<Option<u32>>],
) -> Result<Vec<Vec<Option<u32>>>> {
    const EXHAUSTED: &str = "UV record identity budget exhausted";
    let offset = match target.iter().flatten().flatten().max() {
        Some(id) => id.checked_add(1).ok_or(EXHAUSTED)?,
        None => 0,
    };
    new.iter()
        .map(|face| {
            face.iter()
                .map(|id| {
                    id.map(|id| id.checked_add(offset).ok_or(EXHAUSTED))
                        .transpose()
                })
                .collect::<std::result::Result<Vec<_>, _>>()
                .map_err(Into::into)
        })
        .collect()
}

/// Named maps keyed by point join, the incoming keys renumbered.
fn join_point_maps<V: Clone>(
    out: &mut BTreeMap<String, BTreeMap<u32, V>>,
    from: &BTreeMap<String, BTreeMap<u32, V>>,
    at: Offsets,
) {
    for (name, map) in from {
        out.entry(name.clone())
            .or_default()
            .extend(map.iter().map(|(&v, x)| (at.point(v), x.clone())));
    }
}

/// Named sets join, the incoming members renumbered.
fn join_sets<K: Ord + Copy>(
    out: &mut BTreeMap<String, BTreeSet<K>>,
    from: &BTreeMap<String, BTreeSet<K>>,
    renumber: impl Fn(K) -> K,
) {
    for (name, set) in from {
        out.entry(name.clone())
            .or_default()
            .extend(set.iter().map(|&k| renumber(k)));
    }
}

/// A list with one entry per polygon, where empty means "every polygon has
/// the default". It stays empty while both sides are; otherwise the side
/// that is empty is filled with `default`.
fn join_polygon_list<T: Clone>(
    out: &mut Vec<T>,
    from: &[T],
    target_faces: usize,
    incoming_faces: usize,
    default: T,
) {
    if out.is_empty() && from.is_empty() {
        return;
    }
    if out.is_empty() {
        out.resize(target_faces, default.clone());
    }
    if from.is_empty() {
        out.extend(std::iter::repeat_n(default, incoming_faces));
    } else {
        out.extend_from_slice(from);
    }
}

/// Typed maps join by name. A map of the same name must agree on kind,
/// size and default, or the append is refused. A map's corner rows exist
/// only once either side has them.
fn join_typed_maps(
    out: &mut BTreeMap<String, TypedMap>,
    from: &BTreeMap<String, TypedMap>,
    target_faces: &[Face],
    incoming_faces: &[Face],
    at: Offsets,
) -> Result<()> {
    use crate::geometry::mesh_attributes::CLAY_POLYGON_ID;
    // Incoming polygons are new to this owner. A paste or an appended
    // duplicate must not alias an existing Rig Clay polygon identity.
    for (name, map) in from
        .iter()
        .filter(|(name, _)| name.as_str() != CLAY_POLYGON_ID)
    {
        if let Some(old) = out.get(name)
            && (old.kind != map.kind
                || old.dimension != map.dimension
                || old.zero_default != map.zero_default)
        {
            return Err(format!("Incompatible typed map {name}"));
        }
        out.entry(name.clone()).or_insert_with(|| TypedMap {
            kind: map.kind.clone(),
            dimension: map.dimension,
            zero_default: map.zero_default,
            points: BTreeMap::new(),
            corners: absent_rows(target_faces),
        });
    }
    for (name, map) in out.iter_mut() {
        let new = from.get(name).filter(|_| name != CLAY_POLYGON_ID);
        let needs_corners = !map.corners.is_empty() || new.is_some_and(|m| !m.corners.is_empty());
        if map.corners.is_empty() && needs_corners {
            map.corners = absent_rows(target_faces);
        }
        if let Some(new) = new {
            map.points
                .extend(new.points.iter().map(|(&v, x)| (at.point(v), x.clone())));
        }
        if needs_corners {
            match new.filter(|m| !m.corners.is_empty()) {
                Some(new) => map.corners.extend(new.corners.iter().cloned()),
                None => map.corners.extend(absent_rows(incoming_faces)),
            }
        }
    }
    Ok(())
}

/// The exceptional-edge ledger: keys are "a:b" point pairs, entries
/// `[polygon, a, b]`; all renumbered.
fn join_edge_ledger(
    out: &mut BTreeMap<String, Vec<[u32; 3]>>,
    from: &BTreeMap<String, Vec<[u32; 3]>>,
    at: Offsets,
) -> Result<()> {
    const INVALID: &str = "Invalid extrusion edge";
    for (name, uses) in from {
        let (a, b) = name.split_once(':').ok_or(INVALID)?;
        let a: u32 = a.parse().map_err(|_| INVALID)?;
        let b: u32 = b.parse().map_err(|_| INVALID)?;
        out.insert(
            format!("{}:{}", at.point(a), at.point(b)),
            uses.iter()
                .map(|&[f, a, b]| [at.face(f), at.point(a), at.point(b)])
                .collect(),
        );
    }
    Ok(())
}

/// Normal maps keep their creation order: the target's first, then the
/// incoming mesh's new names. An order that can't be known (several maps
/// and no recorded order) is refused rather than guessed (BV-R12).
fn join_normal_order(out: &mut MeshAttributes, from: &MeshAttributes) -> Result<()> {
    if out.normal_map_order.is_empty() && from.normal_map_order.is_empty() {
        return Ok(());
    }
    if out.normal_map_order.is_empty() {
        if out.corner_normals.len() > 1 {
            return Err("Normal-map creation order is unknown in destination".into());
        }
        out.normal_map_order = out.corner_normals.keys().cloned().collect();
    }
    let names: Vec<_> = if from.normal_map_order.is_empty() {
        from.corner_normals.keys().cloned().collect()
    } else {
        from.normal_map_order.clone()
    };
    if from.normal_map_order.is_empty() && names.len() > 1 {
        return Err("Normal-map creation order is unknown in appended mesh".into());
    }
    for n in names {
        if !out.normal_map_order.contains(&n) {
            out.normal_map_order.push(n);
        }
    }
    Ok(())
}

/// Selection-set groups of the same name combine: the union of their
/// members, in order, each once (Jason, 2026-11-22).
fn join_set_groups(
    out: &mut BTreeMap<String, Vec<crate::SetRef>>,
    from: &BTreeMap<String, Vec<crate::SetRef>>,
) {
    for (name, members) in from {
        let group = out.entry(name.clone()).or_default();
        for m in members {
            if !group.contains(m) {
                group.push(m.clone());
            }
        }
    }
}

/// Carry the incoming mesh's polygon and corner data onto `out`, a copy of
/// `target` that doesn't have the new polygons yet. Refusals happen here,
/// before anything is kept.
fn carry_attributes(target: &Mesh, generated: &Mesh, out: &mut Mesh) -> Result<()> {
    let (target_faces, incoming_faces) = (&target.faces[..], &generated.faces[..]);
    let at = Offsets {
        points: target.vertices.len() as u32,
        faces: target_faces.len() as u32,
    };
    let Mesh {
        attributes: out_attributes,
        vertices: _,
        faces: _,
        uv_maps,
    } = out;
    // UV coordinates: corner rows, copied.
    join_corner_maps(
        uv_maps,
        &generated.uv_maps,
        target_faces,
        incoming_faces,
        copied,
    )?;
    let from = &*generated.attributes;
    let out = &mut **out_attributes;
    // Order matters only for which refusal is reported first; it is the
    // order the old code checked in.
    join_sets(&mut out.vertex_sets, &from.vertex_sets, |v| at.point(v));
    join_sets(&mut out.polygon_sets, &from.polygon_sets, |f| at.face(f));
    join_sets(&mut out.edge_sets, &from.edge_sets, |e| at.edge(e));
    join_set_groups(&mut out.set_groups, &from.set_groups);
    join_typed_maps(
        &mut out.typed_maps,
        &from.typed_maps,
        target_faces,
        incoming_faces,
        at,
    )?;
    join_point_maps(&mut out.point_uvs, &from.point_uvs, at);
    join_edge_ledger(&mut out.extrude_edge_uses, &from.extrude_edge_uses, at)?;
    join_corner_maps(
        &mut out.corner_weights,
        &from.corner_weights,
        target_faces,
        incoming_faces,
        copied,
    )?;
    join_corner_maps(
        &mut out.corner_colors,
        &from.corner_colors,
        target_faces,
        incoming_faces,
        copied,
    )?;
    join_point_maps(&mut out.relative_morphs, &from.relative_morphs, at);
    join_polygon_list(
        &mut out.smoothing_labels,
        &from.smoothing_labels,
        target_faces.len(),
        incoming_faces.len(),
        None,
    );
    join_corner_maps(
        &mut out.uv_records,
        &from.uv_records,
        target_faces,
        incoming_faces,
        offset_uv_ids,
    )?;
    join_polygon_list(
        &mut out.representations,
        &from.representations,
        target_faces.len(),
        incoming_faces.len(),
        crate::PolygonRepresentation::Face,
    );
    join_normal_order(out, from)?;
    join_corner_maps(
        &mut out.corner_normals,
        &from.corner_normals,
        target_faces,
        incoming_faces,
        copied,
    )?;
    out.creases.extend(from.creases.iter().map(|c| MeshCrease {
        a: at.point(c.a),
        b: at.point(c.b),
        weight: c.weight,
    }));
    join_point_maps(&mut out.point_weights, &from.point_weights, at);
    join_point_maps(&mut out.point_colors, &from.point_colors, at);
    out.degenerate_faces
        .extend(from.degenerate_faces.iter().map(|&f| at.face(f)));
    Ok(())
}

/// Append `generated` after `target`'s points and polygons, keeping every
/// original point number, polygon, tag and assignment. New map slots on the
/// other side's geometry are absent; equal UV coordinates never merge
/// corners; creases are renumbered, not rebuilt from edge order.
///
/// All or nothing: a refusal (an invalid mesh, too many elements, a typed
/// map that disagrees, an unknown normal-map order, UV ids running out, or
/// a result that fails `validate`) leaves `target` as it was.
pub(crate) fn append(target: &mut Mesh, generated: Mesh) -> Result<()> {
    target.validate()?;
    generated.validate()?;
    // Every field named, with no `..`: a field added to `MeshAttributes`
    // doesn't build until it has a rule here (Astra P3-002: edge sets and
    // selection-set groups were once silently dropped).
    let MeshAttributes {
        // Point data, renumbered: join by name.
        typed_maps: _,
        vertex_sets: _,
        point_uvs: _,
        relative_morphs: _,
        point_weights: _,
        point_colors: _,
        // Polygon data, renumbered: join by name.
        polygon_sets: _,
        degenerate_faces: _,
        // Edges by point pair, renumbered.
        edge_sets: _,
        creases: _,
        extrude_edge_uses: _,
        // Corner rows: absent on the side that lacks the map.
        corner_weights: _,
        corner_colors: _,
        corner_normals: _,
        // UV identity: `OffsetIds`.
        uv_records: _,
        // Per-polygon lists, empty = all default.
        smoothing_labels: _,
        representations: _,
        // Whole mesh: groups combine; normal-map order is target first.
        set_groups: _,
        normal_map_order: _,
        // Whole mesh, the target's kept: a Solid Sketch belongs to the
        // mesh it was drawn on, and the current UV map is the target's.
        solid_sketch: _,
        current_uv_map: _,
        map_order: _,
    } = &*generated.attributes;
    if target
        .vertices
        .len()
        .saturating_add(generated.vertices.len())
        > crate::MAX_MESH_ELEMENTS
        || target.faces.len().saturating_add(generated.faces.len()) > crate::MAX_MESH_ELEMENTS
    {
        return Err("Mesh append budget exceeded".into());
    }
    let mut out = target.clone();
    // A mesh with no extra data on either side has nothing to carry.
    let plain = |m: &Mesh| m.uv_maps.is_empty() && *m.attributes == MeshAttributes::default();
    if !(plain(target) && plain(&generated)) {
        carry_attributes(target, &generated, &mut out)?;
    }
    let start = target.vertices.len() as u32;
    let Mesh {
        attributes: _,
        vertices,
        faces,
        uv_maps: _,
    } = generated;
    out.vertices.extend(vertices);
    out.faces.extend(faces.into_iter().map(|face| {
        let Face {
            mut vertices,
            // Legacy per-polygon UVs, material, part, smoothing and label
            // ride with their polygon.
            uv,
            material,
            smooth,
            part,
            material_label,
        } = face;
        for v in &mut vertices {
            *v += start;
        }
        Face {
            vertices,
            uv,
            material,
            smooth,
            part,
            material_label,
        }
    }));
    out.validate()?;
    *target = out;
    Ok(())
}

/// Old code against new code on random meshes.
#[cfg(test)]
mod old_vs_new;
