//! `MeshCarry`: the one place that carries a mesh's extra data (UV maps,
//! weights, colours, normals, sets, labels, ...) through a change to its
//! polygons. A tool says where each polygon goes; the helper moves every
//! record that hangs on a polygon or one of its corners.
//!
//! The helper owns *how* data is transferred; each tool owns what its
//! operation means (design note, revision 2, 2026-12-11). Whole polygons
//! that move or go: [`FaceMap`] with [`carry_faces`] (in place;
//! `Mesh::permute_faces`, `Mesh::remove_faces`) or [`carried_faces`] (into
//! a new mesh; Polygon Remove). Append: `append.rs`. Part of a mesh as a
//! new mesh: `subset.rs` (Clipboard). New polygons from old ones, with
//! copied and averaged points: `rebuilt.rs` (the edge commands' `rebuild`,
//! Polygon Subdivide).
//!
//! Every field of `Mesh` and `MeshAttributes` is named in [`carry_faces`]
//! with no `..`: a field added to either doesn't build until it has a rule
//! here.
use crate::{Mesh, MeshAttributes, Result, TypedMap};
use std::collections::{BTreeMap, BTreeSet};

mod append;
pub(crate) mod rebuilt;
mod subset;
pub(crate) use append::append;
pub(crate) use rebuilt::{
    CornerBlend, NO_NEW_POINTS, NewPoints, OutFace, PointOrigin, blend_uv, rebuilt,
    rebuilt_with_face_uv,
};
pub(crate) use subset::{KeptFace, PartialPolygonRecords, subset};

/// Where each polygon of a mesh goes: to a new index, or away. The kept
/// polygons fill `0..len_after()` with no gaps.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FaceMap {
    /// New index of each old polygon; `None` for one that is removed.
    new_of_old: Vec<Option<u32>>,
    /// How many polygons stay.
    kept: usize,
    /// The kept polygons keep their order (a removal), so lists close up
    /// in place instead of being rebuilt.
    in_order: bool,
}

impl FaceMap {
    /// Every polygon stays and `old` moves to `new_of_old[old]`, which must
    /// be a permutation of `0..count`.
    pub fn permutation(count: usize, new_of_old: &[usize]) -> Result<Self> {
        let mut seen = vec![false; count];
        if new_of_old.len() != count
            || new_of_old
                .iter()
                .any(|&j| j >= count || std::mem::replace(&mut seen[j], true))
        {
            return Err("Invalid face permutation".into());
        }
        Ok(Self {
            new_of_old: new_of_old.iter().map(|&j| Some(j as u32)).collect(),
            kept: count,
            in_order: new_of_old.iter().enumerate().all(|(old, &new)| old == new),
        })
    }

    /// The polygons in `remove` go; the others close up in their order.
    pub fn removal(count: usize, remove: &BTreeSet<usize>) -> Result<Self> {
        if remove.iter().any(|&f| f >= count) {
            return Err("Invalid face removal".into());
        }
        let mut next = 0u32;
        let new_of_old = (0..count)
            .map(|f| {
                (!remove.contains(&f)).then(|| {
                    next += 1;
                    next - 1
                })
            })
            .collect();
        Ok(Self {
            new_of_old,
            kept: count - remove.len(),
            in_order: true,
        })
    }

    /// Polygons before the change.
    pub fn len_before(&self) -> usize {
        self.new_of_old.len()
    }

    /// Polygons after the change.
    pub fn len_after(&self) -> usize {
        self.kept
    }

    /// Some polygon is removed.
    fn shrinks(&self) -> bool {
        self.kept < self.new_of_old.len()
    }

    /// A list with one entry per polygon, rearranged. A list of another
    /// length is not per polygon: it is left alone, or cut to the kept
    /// count when polygons were removed and `cut_other_lengths` is set (the
    /// corner maps, as `Mesh::remove_faces` always did).
    fn place<T>(&self, items: &mut Vec<T>, cut_other_lengths: bool) {
        if items.len() != self.new_of_old.len() {
            if cut_other_lengths && self.shrinks() {
                items.truncate(self.kept);
            }
            return;
        }
        if self.in_order {
            let mut keep = self.new_of_old.iter();
            items.retain(|_| keep.next().is_some_and(Option::is_some));
            return;
        }
        let mut slots: Vec<Option<T>> = (0..self.kept).map(|_| None).collect();
        for (item, new) in items.drain(..).zip(&self.new_of_old) {
            if let Some(new) = new {
                slots[*new as usize] = Some(item);
            }
        }
        items.extend(slots.into_iter().flatten());
    }

    /// What `place` leaves, as a new list copied from `items`: only the
    /// kept entries are copied.
    fn picked<T: Clone>(&self, items: &[T], cut_other_lengths: bool) -> Vec<T> {
        if items.len() != self.new_of_old.len() {
            let keep = if cut_other_lengths && self.shrinks() {
                self.kept.min(items.len())
            } else {
                items.len()
            };
            return items[..keep].to_vec();
        }
        if self.in_order {
            // Sized up front: a growing list would briefly hold two copies.
            let mut out = Vec::with_capacity(self.kept);
            out.extend(
                items
                    .iter()
                    .zip(&self.new_of_old)
                    .filter(|(_, new)| new.is_some())
                    .map(|(item, _)| item.clone()),
            );
            return out;
        }
        let mut slots: Vec<Option<&T>> = vec![None; self.kept];
        for (item, new) in items.iter().zip(&self.new_of_old) {
            if let Some(new) = new {
                slots[*new as usize] = Some(item);
            }
        }
        slots.into_iter().flatten().cloned().collect()
    }

    /// A reference to a polygon, renumbered; `None` when its polygon goes.
    /// A number past the polygon list stays as it is while nothing is
    /// removed, and goes otherwise (as the two `Mesh` functions did).
    fn reference(&self, f: u32) -> Option<u32> {
        match self.new_of_old.get(f as usize) {
            Some(new) => *new,
            None => (!self.shrinks()).then_some(f),
        }
    }

    /// A set of polygon numbers, renumbered.
    fn references(&self, set: &BTreeSet<u32>) -> BTreeSet<u32> {
        set.iter().filter_map(|&f| self.reference(f)).collect()
    }
}

/// Move or remove the mesh's polygons as `map` says, with every record
/// that belongs to a polygon or its corners and every reference to a
/// polygon. Point and edge data don't change: no point is touched.
///
/// The exceptional-edge ledger (`extrude_edge_uses`) loses the uses of
/// removed polygons and, when polygons were removed, entries with no use
/// left. Whether a remaining entry is still exceptional is the calling
/// tool's rule (Polygon Remove applies it), not decided here.
pub fn carry_faces(mesh: &mut Mesh, map: &FaceMap) {
    debug_assert_eq!(mesh.faces.len(), map.len_before());
    let Mesh {
        attributes,
        // No point moves or is renumbered.
        vertices: _,
        faces,
        uv_maps,
    } = mesh;
    map.place(faces, false);
    for corners in uv_maps.values_mut() {
        map.place(corners, true);
    }
    let MeshAttributes {
        typed_maps,
        // Point data.
        vertex_sets: _,
        polygon_sets,
        // Edge data, by point pair: its points are untouched. Whether a
        // crease or edge-set entry outlives its last polygon is the
        // calling tool's rule.
        edge_sets: _,
        creases: _,
        // Groups name sets, never polygons.
        set_groups: _,
        point_uvs: _,
        corner_weights,
        corner_colors,
        extrude_edge_uses,
        relative_morphs: _,
        smoothing_labels,
        representations,
        uv_records,
        // Map names, in creation order.
        normal_map_order: _,
        corner_normals,
        point_weights: _,
        point_colors: _,
        degenerate_faces,
        // Whole-mesh records: they stay with the mesh.
        solid_sketch: _,
        current_uv_map: _,
        map_order: _,
    } = &mut **attributes;
    for m in typed_maps.values_mut() {
        // `points` is point data; only the corner rows follow polygons.
        map.place(&mut m.corners, true);
    }
    for set in polygon_sets.values_mut() {
        *set = map.references(set);
    }
    for m in corner_weights.values_mut() {
        map.place(m, true);
    }
    for m in corner_colors.values_mut() {
        map.place(m, true);
    }
    for m in corner_normals.values_mut() {
        map.place(m, true);
    }
    for m in uv_records.values_mut() {
        map.place(m, true);
    }
    for uses in extrude_edge_uses.values_mut() {
        *uses = uses
            .iter()
            .filter_map(|&[f, a, b]| map.reference(f).map(|f| [f, a, b]))
            .collect();
    }
    if map.shrinks() {
        extrude_edge_uses.retain(|_, uses| !uses.is_empty());
    }
    map.place(smoothing_labels, false);
    map.place(representations, false);
    *degenerate_faces = map.references(degenerate_faces);
    debug_assert_eq!(faces.len(), map.len_after());
}

/// [`carry_faces`] into a new mesh read from `source`: the result is
/// equal, but only kept records are copied, so a tool that builds a new
/// mesh (Polygon Remove) never copies what it removes. The rules are
/// [`carry_faces`]' and must stay so (`a_copy_matches_carrying_in_place`).
pub fn carried_faces(source: &Mesh, map: &FaceMap) -> Mesh {
    debug_assert_eq!(source.faces.len(), map.len_before());
    let Mesh {
        attributes,
        vertices,
        faces,
        uv_maps,
    } = source;
    Mesh {
        attributes: crate::Shared::new(carried_attributes(attributes, map)),
        vertices: vertices.clone(),
        faces: map.picked(faces, false).into_iter().collect(),
        uv_maps: uv_maps
            .iter()
            .map(|(name, corners)| (name.clone(), map.picked(corners, true)))
            .collect(),
    }
}

/// The attributes of [`carried_faces`], field by field as in
/// [`carry_faces`].
fn carried_attributes(a: &MeshAttributes, map: &FaceMap) -> MeshAttributes {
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
    let mut uses: BTreeMap<String, Vec<[u32; 3]>> = extrude_edge_uses
        .iter()
        .map(|(edge, uses)| {
            let uses = uses
                .iter()
                .filter_map(|&[f, a, b]| map.reference(f).map(|f| [f, a, b]))
                .collect();
            (edge.clone(), uses)
        })
        .collect();
    if map.shrinks() {
        uses.retain(|_, uses| !uses.is_empty());
    }
    MeshAttributes {
        typed_maps: typed_maps
            .iter()
            .map(|(name, m)| (name.clone(), carried_typed_map(m, map)))
            .collect(),
        vertex_sets: vertex_sets.clone(),
        polygon_sets: polygon_sets
            .iter()
            .map(|(name, set)| (name.clone(), map.references(set)))
            .collect(),
        edge_sets: edge_sets.clone(),
        creases: creases.clone(),
        set_groups: set_groups.clone(),
        point_uvs: point_uvs.clone(),
        corner_weights: picked_rows(corner_weights, map),
        corner_colors: picked_rows(corner_colors, map),
        extrude_edge_uses: uses,
        relative_morphs: relative_morphs.clone(),
        smoothing_labels: map.picked(smoothing_labels, false),
        representations: map.picked(representations, false),
        uv_records: picked_rows(uv_records, map),
        normal_map_order: normal_map_order.clone(),
        corner_normals: picked_rows(corner_normals, map),
        point_weights: point_weights.clone(),
        point_colors: point_colors.clone(),
        degenerate_faces: map.references(degenerate_faces),
        solid_sketch: solid_sketch.clone(),
        current_uv_map: current_uv_map.clone(),
        map_order: map_order.clone(),
    }
}

/// Named per-corner maps, each picked.
fn picked_rows<R: Clone>(
    maps: &BTreeMap<String, Vec<R>>,
    map: &FaceMap,
) -> BTreeMap<String, Vec<R>> {
    maps.iter()
        .map(|(name, rows)| (name.clone(), map.picked(rows, true)))
        .collect()
}

/// A typed map's corner rows follow the polygons; its point values stay.
fn carried_typed_map(m: &TypedMap, map: &FaceMap) -> TypedMap {
    let TypedMap {
        kind,
        dimension,
        zero_default,
        points,
        corners,
    } = m;
    TypedMap {
        kind: kind.clone(),
        dimension: *dimension,
        zero_default: *zero_default,
        points: points.clone(),
        corners: map.picked(corners, true),
    }
}

/// Old code against new code on random meshes.
#[cfg(test)]
mod old_vs_new;
/// Random valid meshes for the old-versus-new checks.
#[cfg(test)]
pub(crate) mod test_meshes;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_removal_closes_up_in_order() {
        let map = FaceMap::removal(5, &BTreeSet::from([1, 3])).unwrap();
        assert_eq!(map.len_before(), 5);
        assert_eq!(map.len_after(), 3);
        let mut items = vec!['a', 'b', 'c', 'd', 'e'];
        map.place(&mut items, false);
        assert_eq!(items, ['a', 'c', 'e']);
        assert_eq!(
            map.references(&BTreeSet::from([0, 1, 4, 9])),
            BTreeSet::from([0, 2])
        );
    }

    #[test]
    fn bad_maps_are_refused() {
        assert!(FaceMap::removal(2, &BTreeSet::from([2])).is_err());
        assert!(FaceMap::permutation(2, &[0, 0]).is_err());
        assert!(FaceMap::permutation(2, &[0, 2]).is_err());
        assert!(FaceMap::permutation(2, &[0]).is_err());
    }

    #[test]
    fn a_list_of_another_length_is_not_rearranged() {
        let swap = FaceMap::permutation(2, &[1, 0]).unwrap();
        let mut labels = vec!['a', 'b', 'c'];
        swap.place(&mut labels, true);
        assert_eq!(labels, ['a', 'b', 'c']);
        let drop = FaceMap::removal(2, &BTreeSet::from([0])).unwrap();
        let mut strict = vec!['a', 'b', 'c'];
        drop.place(&mut strict, false);
        assert_eq!(strict, ['a', 'b', 'c']);
        drop.place(&mut labels, true);
        assert_eq!(labels, ['a']);
    }
}
