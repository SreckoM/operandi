//! MP-C09 basic Polygon Merge (MER-001..003): replace explicitly selected,
//! edge-adjacent, consistently oriented coplanar surface polygons of the
//! active mesh by their single outer boundary polygon, as one undoable edit.
//!
//! Technique (Operandi's own, from general mesh-topology practice): a
//! directed edge used by one selected face whose reverse is used by another
//! selected face is interior and disappears; every other directed edge of the
//! selection is boundary. The basic supported region is a topological disc
//! whose points all lie on its boundary:
//! * every boundary point has exactly one outgoing boundary edge (no pinch);
//!   the boundary edges form one loop. Operandi has no keyhole polygons
//!   (Jason 2026-11-29, a deliberate difference from the reference's
//!   CMD-P-05): a region with holes is first cut into hole-free pieces along
//!   two interior edge paths per hole ([`hole_free_pieces`]), so a ring
//!   merges into two ordinary polygons;
//! * every selected point is on that cycle (no fully interior point; that
//!   class is later scope, not inferred from this one);
//! * faces are edge-connected and `faces == interior edges + 1` (Euler
//!   characteristic of a disc when all points are boundary points).
//!
//! Geometry uses the Triple eligibility chart and tolerances
//! (`TRIPLE_*_TOLERANCE`, see `polygon_triple`) on the merged boundary: it
//! must be planar, nonzero-area and simple. Each source face must face the
//! merged normal, and the source face area vectors must sum to the merged
//! area vector, so the faces tile the merged polygon without folds. Collinear
//! boundary points remain corners; nothing is triangulated, moved or cleaned.
//!
//! Data: points and their payloads are unchanged. Each merged corner is the
//! source occurrence that owns its outgoing boundary edge; every other
//! occurrence of that point on a selected face must carry exactly equal
//! sparse corner data (presence included) in every corner class, otherwise
//! the edit refuses as a seam/discontinuity the merged polygon cannot hold.
//! Face metadata and polygon-set membership must be common to all selected
//! faces. Creases on removed interior edges cease to exist; boundary creases
//! are kept. Unselected faces keep their data and order; indices compact.
use crate::polygon_triple::{
    TRIPLE_AREA_TOLERANCE, TRIPLE_LENGTH_TOLERANCE, chart, require_simple,
};
use crate::{Editor, Face, Mesh, MeshAttributes, Mode, Result, TypedMap};
use glam::DVec3;
use std::collections::{BTreeMap, BTreeSet};

/// Explicit source of one output face of [`merge_faces`]. Also the identity
/// correspondence consumed by `MeshIdentity::merge_faces`.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub enum FaceMergeOrigin {
    /// Unselected source face, unchanged apart from its compacted index.
    Retained(usize),
    /// The merged polygon.
    Merged {
        /// Every selected source face, ascending (also faces with no
        /// boundary corner).
        sources: Vec<usize>,
        /// Per output corner, the source occurrence `(face, corner ordinal)`.
        corners: Vec<(usize, usize)>,
    },
}

/// A successful Merge result for one mesh.
#[derive(Clone, Debug, PartialEq)]
pub struct MergeOutcome {
    pub mesh: Mesh,
    /// One entry per output face.
    pub origins: Vec<FaceMergeOrigin>,
    /// Output index of the merged polygon: the lowest selected source index.
    pub merged: u32,
    /// Removed interior edges as canonical `(min, max)` point pairs, sorted.
    pub removed_edges: Vec<(u32, u32)>,
}

fn refuse(detail: impl std::fmt::Display) -> String {
    format!("Merge refuses {detail}; nothing changed")
}

/// A corner occurrence: `(source face, corner ordinal)`.
type Occurrence = (usize, usize);
/// A canonical `(min, max)` point pair.
type EdgeKey = (u32, u32);

/// The selected region's boundary: the merged polygon's corners (source
/// occurrences) and the removed interior edges; or a refusal when it is not
/// a supported disc.
struct Region {
    cycle: Vec<Occurrence>,
    removed: Vec<EdgeKey>,
}

fn region(mesh: &Mesh, targets: &BTreeSet<u32>) -> Result<Region> {
    let mut directed: BTreeMap<(u32, u32), (usize, usize)> = BTreeMap::new();
    for &f in targets {
        let vs = &mesh.faces[f as usize].vertices;
        for c in 0..vs.len() {
            if directed
                .insert((vs[c], vs[(c + 1) % vs.len()]), (f as usize, c))
                .is_some()
            {
                return Err(refuse("selected polygons with inconsistent winding"));
            }
        }
    }
    // Union-find over selected faces, joined across interior edges.
    let slots: BTreeMap<usize, usize> = targets
        .iter()
        .enumerate()
        .map(|(i, &f)| (f as usize, i))
        .collect();
    let mut parent: Vec<usize> = (0..targets.len()).collect();
    fn root(parent: &mut [usize], mut x: usize) -> usize {
        while parent[x] != x {
            parent[x] = parent[parent[x]];
            x = parent[x];
        }
        x
    }
    let mut removed = Vec::new();
    let mut boundary: BTreeMap<u32, (u32, usize, usize)> = BTreeMap::new();
    for (&(a, b), &(f, c)) in &directed {
        if let Some(&(g, _)) = directed.get(&(b, a)) {
            if a < b {
                removed.push((a, b));
                let (x, y) = (root(&mut parent, slots[&f]), root(&mut parent, slots[&g]));
                parent[x] = y;
            }
        } else if boundary.insert(a, (b, f, c)).is_some() {
            return Err(refuse(format!(
                "a region whose boundary touches itself at point {a}"
            )));
        }
    }
    let first = root(&mut parent, 0);
    if (0..targets.len()).any(|i| root(&mut parent, i) != first) {
        return Err(refuse("polygons that are not one edge-adjacent region"));
    }
    if boundary.is_empty() {
        return Err(refuse("a closed selection with no outer boundary"));
    }
    // Start at the lowest selected face's first boundary corner, so the
    // result is deterministic for an identical mesh and selection set.
    let start = targets
        .iter()
        .find_map(|&f| {
            let vs = &mesh.faces[f as usize].vertices;
            (0..vs.len())
                .find(|&c| {
                    boundary
                        .get(&vs[c])
                        .is_some_and(|&(_, g, d)| (g, d) == (f as usize, c))
                })
                .map(|c| vs[c])
        })
        .ok_or_else(|| refuse("a region without a boundary corner"))?;
    // Every boundary loop, the first from `start`.
    let mut loops: Vec<Vec<Occurrence>> = Vec::new();
    let mut on_loop: BTreeSet<u32> = BTreeSet::new();
    let starts = std::iter::once(start).chain(boundary.keys().copied());
    for first in starts.collect::<Vec<_>>() {
        if on_loop.contains(&first) {
            continue;
        }
        let mut cycle = Vec::new();
        let mut v = first;
        loop {
            let &(next, f, c) = boundary
                .get(&v)
                .ok_or_else(|| refuse("an open selected boundary"))?;
            if !on_loop.insert(v) {
                return Err(refuse("an open selected boundary"));
            }
            cycle.push((f, c));
            v = next;
            if v == first {
                break;
            }
        }
        loops.push(cycle);
    }
    // No keyhole polygons (Jason 2026-11-29): Merge never makes a polygon
    // with a hole. `merge_polygons` cuts such a region into hole-free
    // pieces first ([`hole_free_pieces`]); here it is refused.
    if loops.len() > 1 {
        return Err(refuse("a region with a hole"));
    }
    let points: BTreeSet<u32> = targets
        .iter()
        .flat_map(|&f| mesh.faces[f as usize].vertices.iter().copied())
        .collect();
    // Disc check (Euler characteristic 1): faces = interior edges −
    // interior points + 1. Interior points lose every edge and are deleted
    // afterwards.
    let interior_points = points.len() - boundary.len();
    if targets.len() + interior_points != removed.len() + 1 {
        return Err(refuse("a region that is not a disc"));
    }
    let cycle = loops.swap_remove(0);
    if cycle.len() > 4096 {
        return Err(refuse("a merged polygon over the 4096-corner budget"));
    }
    Ok(Region { cycle, removed })
}

/// Planar, simple, consistently oriented and exactly tiled merged boundary.
fn require_geometry(mesh: &Mesh, targets: &BTreeSet<u32>, cycle: &[(usize, usize)]) -> Result<()> {
    let position = |f: usize, c: usize| mesh.vertices[mesh.faces[f].vertices[c] as usize];
    let points: Vec<DVec3> = cycle.iter().map(|&(f, c)| position(f, c)).collect();
    let plane = match chart(&points) {
        Ok(plane) => plane,
        // Nonplanar regions merge into a nonplanar polygon; only require that
        // every source face faces the merged side (no folds).
        Err(e) if e.contains("nonplanar") => return require_facing(mesh, targets, &points),
        Err(e) => return Err(refuse(format!("the merged boundary: {e}"))),
    };
    require_simple(&plane.points, TRIPLE_LENGTH_TOLERANCE * plane.extent)
        .map_err(|e| refuse(format!("the merged boundary: {e}")))?;
    let min_area2 = 2. * TRIPLE_AREA_TOLERANCE * plane.extent * plane.extent;
    let mut total = 0.;
    for &f in targets {
        let vs = &mesh.faces[f as usize].vertices;
        let corners: Vec<DVec3> = (0..vs.len()).map(|c| position(f as usize, c)).collect();
        let centroid = corners.iter().copied().sum::<DVec3>() / corners.len() as f64;
        let mut area = DVec3::ZERO;
        for (i, &p) in corners.iter().enumerate() {
            area += (p - centroid).cross(corners[(i + 1) % corners.len()] - centroid);
        }
        let facing = area.dot(plane.normal);
        if facing.is_nan() || facing <= min_area2 {
            return Err(refuse(format!(
                "polygon {f}, which faces away from the merged side"
            )));
        }
        total += facing;
    }
    if (total - plane.area2).abs() > 1e-9 * plane.area2 {
        return Err(refuse(
            "polygons that overlap or fold within the merged boundary",
        ));
    }
    Ok(())
}

/// Nonplanar merge check: every selected face faces the merged Newell side.
fn require_facing(mesh: &Mesh, targets: &BTreeSet<u32>, boundary: &[DVec3]) -> Result<()> {
    let newell =
        |p: &[DVec3]| (0..p.len()).fold(DVec3::ZERO, |n, i| n + p[i].cross(p[(i + 1) % p.len()]));
    let merged = newell(boundary);
    for &f in targets {
        let corners: Vec<DVec3> = mesh.faces[f as usize]
            .vertices
            .iter()
            .map(|&v| mesh.vertices[v as usize])
            .collect();
        if newell(&corners).dot(merged) <= 0. {
            return Err(refuse(format!(
                "polygon {f}, which faces away from the merged side"
            )));
        }
    }
    Ok(())
}

fn corner_rows<R: crate::CornerRow>(rows: &[R], origins: &[FaceMergeOrigin]) -> Vec<R> {
    origins
        .iter()
        .map(|o| match o {
            FaceMergeOrigin::Retained(f) => rows[*f].clone(),
            FaceMergeOrigin::Merged { corners, .. } => {
                corners.iter().map(|&(f, c)| rows[f][c].clone()).collect()
            }
        })
        .collect()
}

fn per_corner_maps<R: crate::CornerRow>(
    maps: &BTreeMap<String, Vec<R>>,
    origins: &[FaceMergeOrigin],
) -> BTreeMap<String, Vec<R>> {
    maps.iter()
        .map(|(name, rows)| (name.clone(), corner_rows(rows, origins)))
        .collect()
}

/// Source face whose face-level data a given output face carries. All merged
/// sources share it (`require_lossless`), so the lowest one is used.
fn face_source(o: &FaceMergeOrigin) -> usize {
    match o {
        FaceMergeOrigin::Retained(f) => *f,
        FaceMergeOrigin::Merged { sources, .. } => sources[0],
    }
}

fn face_rows<T: Clone>(rows: &[T], origins: &[FaceMergeOrigin]) -> Vec<T> {
    origins
        .iter()
        .map(|o| rows[face_source(o)].clone())
        .collect()
}

/// The output polygons, one per origin (split out of `remap_mesh`).
fn merged_faces(faces: &[Face], origins: &[FaceMergeOrigin]) -> Vec<Face> {
    origins
        .iter()
        .map(|o| match o {
            FaceMergeOrigin::Retained(f) => faces[*f].clone(),
            FaceMergeOrigin::Merged { sources, corners } => {
                let Face {
                    vertices: _,
                    uv: _,
                    material,
                    smooth,
                    part,
                    material_label,
                } = &faces[sources[0]];
                Face {
                    vertices: corners.iter().map(|&(f, c)| faces[f].vertices[c]).collect(),
                    // Presence is common to all sources (`require_lossless`).
                    uv: corners
                        .iter()
                        .map(|&(f, c)| faces[f].uv.as_ref().map(|uv| uv[c]))
                        .collect(),
                    material: material.clone(),
                    smooth: *smooth,
                    part: part.clone(),
                    material_label: material_label.clone(),
                }
            }
        })
        .collect()
}

/// Typed maps with their corner rows through `origins` (split out of
/// `remap_mesh`).
fn remapped_typed_maps(
    typed_maps: &BTreeMap<String, TypedMap>,
    origins: &[FaceMergeOrigin],
) -> BTreeMap<String, TypedMap> {
    typed_maps
        .iter()
        .map(|(name, map)| {
            let TypedMap {
                kind,
                dimension,
                zero_default,
                points,
                corners,
            } = map;
            let corners = if corners.is_empty() {
                Vec::new()
            } else {
                corner_rows(corners, origins)
            };
            (
                name.clone(),
                TypedMap {
                    kind: kind.clone(),
                    dimension: *dimension,
                    zero_default: *zero_default,
                    points: points.clone(),
                    corners,
                },
            )
        })
        .collect()
}

/// Polygon sets with each member at its output polygons (split out of
/// `remap_mesh`).
fn remapped_polygon_sets(
    polygon_sets: &BTreeMap<String, BTreeSet<u32>>,
    origins: &[FaceMergeOrigin],
) -> BTreeMap<String, BTreeSet<u32>> {
    polygon_sets
        .iter()
        .map(|(name, set)| {
            let members = origins
                .iter()
                .enumerate()
                .filter(|(_, o)| set.contains(&(face_source(o) as u32)))
                .map(|(i, _)| i as u32)
                .collect();
            (name.clone(), members)
        })
        .collect()
}

/// Rebuild every face/corner/edge-indexed authored datum through `origins`.
/// The destructuring is deliberately exhaustive: a new attribute class fails
/// to compile here until its Merge mapping is decided.
fn remap_mesh(
    mesh: &Mesh,
    origins: &[FaceMergeOrigin],
    new_index: &[u32],
    removed: &BTreeSet<(u32, u32)>,
) -> Result<Mesh> {
    let Mesh {
        attributes,
        vertices,
        faces,
        uv_maps,
    } = mesh;
    let MeshAttributes {
        typed_maps,
        vertex_sets,
        edge_sets,
        set_groups,
        polygon_sets,
        point_uvs,
        corner_weights,
        corner_colors,
        extrude_edge_uses,
        relative_morphs,
        smoothing_labels,
        representations,
        creases,
        uv_records,
        normal_map_order,
        corner_normals,
        point_weights,
        point_colors,
        degenerate_faces,
        solid_sketch,
        current_uv_map,
        map_order,
    } = &**attributes;
    let out_faces = merged_faces(faces, origins);
    let typed_maps = remapped_typed_maps(typed_maps, origins);
    let polygon_sets = remapped_polygon_sets(polygon_sets, origins);
    // Exceptional uses on selected faces are refused before remapping; the
    // others follow their retained face's compacted index.
    let mut edge_uses = BTreeMap::new();
    for (key, uses) in extrude_edge_uses {
        let mut mapped: Vec<[u32; 3]> = uses
            .iter()
            .map(|&[f, a, b]| [new_index[f as usize], a, b])
            .collect();
        mapped.sort_by_key(|&[f, _, _]| f);
        edge_uses.insert(key.clone(), mapped);
    }
    Ok(Mesh {
        attributes: (MeshAttributes {
            solid_sketch: solid_sketch.clone(),
            current_uv_map: current_uv_map.clone(),
            map_order: map_order.clone(),
            typed_maps,
            vertex_sets: vertex_sets.clone(),
            // Points keep their numbers; edges the edit removed leave their
            // sets when the edit is recorded.
            edge_sets: edge_sets.clone(),
            set_groups: set_groups.clone(),
            polygon_sets,
            point_uvs: point_uvs.clone(),
            corner_weights: per_corner_maps(corner_weights, origins),
            corner_colors: per_corner_maps(corner_colors, origins),
            extrude_edge_uses: edge_uses,
            relative_morphs: relative_morphs.clone(),
            smoothing_labels: if smoothing_labels.is_empty() {
                Vec::new()
            } else {
                face_rows(smoothing_labels, origins)
            },
            representations: if representations.is_empty() {
                Vec::new()
            } else {
                face_rows(representations, origins)
            },
            // A crease on a removed interior edge ceases with that edge.
            creases: creases
                .iter()
                .filter(|c| !removed.contains(&(c.a, c.b)))
                .cloned()
                .collect(),
            uv_records: per_corner_maps(uv_records, origins),
            normal_map_order: normal_map_order.clone(),
            corner_normals: per_corner_maps(corner_normals, origins),
            point_weights: point_weights.clone(),
            point_colors: point_colors.clone(),
            // Selected degenerate faces are refused; listed faces compact.
            degenerate_faces: degenerate_faces
                .iter()
                .map(|&f| new_index[f as usize])
                .collect(),
        })
        .into(),
        vertices: vertices.clone(),
        faces: out_faces.into(),
        uv_maps: per_corner_maps(uv_maps, origins).into(),
    })
}

/// Merge the selected faces of `mesh` into one boundary polygon. Errors leave
/// nothing changed. A one-face selection is refused (no neutral edit).
/// Edge-connected regions of a face selection (faces joined by a shared edge),
/// each ascending, ordered by lowest face. Out-of-range faces are kept as
/// their own region so `merge_faces` reports them.
fn edge_regions(mesh: &Mesh, selected: &[u32]) -> Vec<Vec<u32>> {
    let faces: BTreeSet<u32> = selected.iter().copied().collect();
    let mut by_edge: BTreeMap<(u32, u32), Vec<u32>> = BTreeMap::new();
    for &f in &faces {
        let Some(face) = mesh.faces.get(f as usize) else {
            continue;
        };
        let n = face.vertices.len();
        for i in 0..n {
            let (a, b) = (face.vertices[i], face.vertices[(i + 1) % n]);
            by_edge.entry((a.min(b), a.max(b))).or_default().push(f);
        }
    }
    let mut seen = BTreeSet::new();
    let mut regions = Vec::new();
    for &start in &faces {
        if !seen.insert(start) {
            continue;
        }
        let mut region = vec![start];
        let mut stack = vec![start];
        while let Some(f) = stack.pop() {
            let Some(face) = mesh.faces.get(f as usize) else {
                continue;
            };
            let n = face.vertices.len();
            for i in 0..n {
                let (a, b) = (face.vertices[i], face.vertices[(i + 1) % n]);
                for &g in &by_edge[&(a.min(b), a.max(b))] {
                    if seen.insert(g) {
                        region.push(g);
                        stack.push(g);
                    }
                }
            }
        }
        region.sort_unstable();
        regions.push(region);
    }
    regions
}

/// No keyhole polygons (Jason 2026-11-29): the pieces a region of faces
/// merges into, none with a hole. A region without holes is one piece. For
/// each hole, two paths of interior edges are kept, from two points of the
/// hole (the second as far round the hole from the first as one reaches) to
/// the outer border, an earlier hole or an earlier path, through interior
/// points only and not touching each other; the faces between them are the
/// pieces (a ring gives two). As Path Slice (PS-13) and Drill split their
/// holes. When no such paths exist the region is returned whole, and
/// [`merge_faces`] refuses it.
pub fn hole_free_pieces(mesh: &Mesh, faces: &[u32]) -> Vec<Vec<u32>> {
    let whole = || vec![faces.to_vec()];
    let mut directed: BTreeMap<(u32, u32), u32> = BTreeMap::new();
    for &f in faces {
        let Some(face) = mesh.faces.get(f as usize) else {
            return whole();
        };
        let vs = &face.vertices;
        for c in 0..vs.len() {
            if directed
                .insert((vs[c], vs[(c + 1) % vs.len()]), f)
                .is_some()
            {
                return whole();
            }
        }
    }
    // Interior edges (with the faces on each side) and the boundary.
    let mut interior: BTreeMap<EdgeKey, (u32, u32)> = BTreeMap::new();
    let mut next: BTreeMap<u32, u32> = BTreeMap::new();
    for (&(a, b), &f) in &directed {
        if let Some(&g) = directed.get(&(b, a)) {
            if a < b {
                interior.insert((a, b), (f, g));
            }
        } else if next.insert(a, b).is_some() {
            return whole();
        }
    }
    let mut loop_of: BTreeMap<u32, usize> = BTreeMap::new();
    let mut loops: Vec<Vec<u32>> = Vec::new();
    for &first in next.keys() {
        if loop_of.contains_key(&first) {
            continue;
        }
        let mut cycle = Vec::new();
        let mut v = first;
        while loop_of.insert(v, loops.len()).is_none() {
            cycle.push(v);
            let Some(&n) = next.get(&v) else {
                return whole();
            };
            v = n;
        }
        if v != first {
            return whole();
        }
        loops.push(cycle);
    }
    if loops.len() < 2 {
        return whole();
    }
    // The outer loop encloses the most area; the rest are holes.
    let newell = |cycle: &[u32]| {
        let p: Vec<DVec3> = cycle.iter().map(|&v| mesh.vertices[v as usize]).collect();
        (0..p.len())
            .fold(DVec3::ZERO, |n, i| n + p[i].cross(p[(i + 1) % p.len()]))
            .length()
    };
    let outer = (0..loops.len())
        .max_by(|&a, &b| {
            newell(&loops[a])
                .total_cmp(&newell(&loops[b]))
                .then(b.cmp(&a))
        })
        .unwrap_or(0);
    let mut around: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    for &(a, b) in interior.keys() {
        around.entry(a).or_default().push(b);
        around.entry(b).or_default().push(a);
    }
    // Shortest interior-edge path from `starts` to a point of `goal`,
    // passing only through interior points not in `blocked`.
    let path = |starts: &[u32], goal: &BTreeSet<u32>, blocked: &BTreeSet<u32>| {
        let mut from: BTreeMap<u32, u32> = BTreeMap::new();
        let mut queue: std::collections::VecDeque<u32> = starts.iter().copied().collect();
        let mut seen: BTreeSet<u32> = starts.iter().copied().collect();
        while let Some(v) = queue.pop_front() {
            for &n in around.get(&v).into_iter().flatten() {
                if seen.contains(&n) || blocked.contains(&n) {
                    continue;
                }
                if goal.contains(&n) {
                    let mut out = vec![n, v];
                    let mut at = v;
                    while let Some(&p) = from.get(&at) {
                        out.push(p);
                        at = p;
                    }
                    out.reverse();
                    return Some(out);
                }
                seen.insert(n);
                if !loop_of.contains_key(&n) {
                    from.insert(n, v);
                    queue.push_back(n);
                }
            }
        }
        None
    };
    let mut reached: BTreeSet<u32> = loops[outer].iter().copied().collect();
    let mut cuts: BTreeSet<EdgeKey> = BTreeSet::new();
    let mut used: BTreeSet<u32> = BTreeSet::new();
    let mut left: Vec<usize> = (0..loops.len()).filter(|&l| l != outer).collect();
    while !left.is_empty() {
        let mut progress = false;
        for slot in 0..left.len() {
            let hole = &loops[left[slot]];
            let Some(first) = path(hole, &reached, &used) else {
                continue;
            };
            let start = hole.iter().position(|&v| v == first[0]).unwrap_or(0);
            let end = first[first.len() - 1];
            let mut blocked = used.clone();
            blocked.extend(&first);
            let goal: BTreeSet<u32> = reached.iter().copied().filter(|&v| v != end).collect();
            // The second path starts as far round the hole as possible.
            let n = hole.len();
            let mut order: Vec<usize> = (1..n).collect();
            order.sort_by_key(|&k| std::cmp::Reverse(k.min(n - k)));
            let Some(second) = order
                .iter()
                .find_map(|&k| path(&[hole[(start + k) % n]], &goal, &blocked))
            else {
                continue;
            };
            for p in [&first, &second] {
                for w in p.windows(2) {
                    cuts.insert((w[0].min(w[1]), w[0].max(w[1])));
                }
                used.extend(p[1..p.len() - 1].iter().copied());
                reached.extend(p.iter().copied());
            }
            reached.extend(hole.iter().copied());
            left.remove(slot);
            progress = true;
            break;
        }
        if !progress {
            return whole();
        }
    }
    // The pieces: faces joined across every interior edge but the cuts.
    let mut piece: BTreeMap<u32, u32> = faces.iter().map(|&f| (f, f)).collect();
    fn root(piece: &mut BTreeMap<u32, u32>, mut f: u32) -> u32 {
        while piece[&f] != f {
            let up = piece[&piece[&f]];
            piece.insert(f, up);
            f = up;
        }
        f
    }
    for (edge, &(f, g)) in &interior {
        if !cuts.contains(edge) {
            let (a, b) = (root(&mut piece, f), root(&mut piece, g));
            piece.insert(a.max(b), a.min(b));
        }
    }
    let mut groups: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    for &f in faces {
        let r = root(&mut piece, f);
        groups.entry(r).or_default().push(f);
    }
    let mut out: Vec<Vec<u32>> = groups
        .into_values()
        .map(|mut g| {
            g.sort_unstable();
            g
        })
        .collect();
    out.sort();
    out
}

/// After one merge of a mesh with `faces` polygons, map each tracked face
/// index through the merge's `origins`.
pub(crate) fn follow_merge(current: &mut [u32], faces: usize, origins: &[FaceMergeOrigin]) {
    let mut out_of = vec![0u32; faces];
    for (out, origin) in origins.iter().enumerate() {
        match origin {
            FaceMergeOrigin::Retained(f) => out_of[*f] = out as u32,
            FaceMergeOrigin::Merged { sources, .. } => {
                for &f in sources {
                    out_of[f] = out as u32;
                }
            }
        }
    }
    for c in current {
        *c = out_of[*c as usize];
    }
}

pub fn merge_faces(mesh: &Mesh, selected: &[u32]) -> Result<MergeOutcome> {
    mesh.validate()?;
    if selected.is_empty() {
        return Err("Select polygons before Merge".into());
    }
    let mut targets = BTreeSet::new();
    for &f in selected {
        let fi = f as usize;
        if fi >= mesh.faces.len() {
            return Err("Selected polygon no longer exists".into());
        }
        if !targets.insert(f) {
            return Err("Duplicate polygon selection".into());
        }
        if mesh.is_polyline(fi) {
            return Err(refuse("Polyline elements (surface polygons only)"));
        }
        if mesh.attributes.degenerate_faces.contains(&f) {
            return Err(refuse(format!("degenerate cage polygon {f}")));
        }
    }
    if targets.len() < 2 {
        return Err("Merge needs two or more adjacent selected polygons; nothing changed".into());
    }
    if mesh
        .attributes
        .extrude_edge_uses
        .values()
        .flatten()
        .any(|&[f, _, _]| targets.contains(&f))
    {
        return Err(refuse("polygons on an exceptional winding boundary"));
    }
    let Region { cycle, removed } = region(mesh, &targets)?;
    require_geometry(mesh, &targets, &cycle)?;
    // Faces before the lowest selected one are all retained, so this source
    // index is also the merged polygon's output index.
    let merged = *targets.first().ok_or("Select polygons before Merge")?;
    let mut origins = Vec::with_capacity(mesh.faces.len() + 1 - targets.len());
    let mut new_index = vec![0u32; mesh.faces.len()];
    for (f, slot) in new_index.iter_mut().enumerate() {
        let out = u32::try_from(origins.len()).map_err(|_| "Mesh face budget exceeded")?;
        if f as u32 == merged {
            origins.push(FaceMergeOrigin::Merged {
                sources: targets.iter().map(|&s| s as usize).collect(),
                corners: cycle.clone(),
            });
        } else if targets.contains(&(f as u32)) {
            *slot = merged;
            continue;
        } else {
            origins.push(FaceMergeOrigin::Retained(f));
        }
        *slot = out;
    }
    let removed_set: BTreeSet<(u32, u32)> = removed.iter().copied().collect();
    let out = remap_mesh(mesh, &origins, &new_index, &removed_set)?;
    out.validate()
        .map_err(|e| format!("Merge result failed validation ({e}); nothing changed"))?;
    Ok(MergeOutcome {
        mesh: out,
        origins,
        merged,
        removed_edges: removed,
    })
}

impl Editor {
    /// Read-only MER-001 eligibility: idle editor, visible active mesh,
    /// Polygon mode and a nonempty explicit polygon selection (never implicit
    /// all). Returns the active item and selection order.
    pub fn merge_target(&self) -> Result<(u64, Vec<u32>)> {
        if self.i2_active() {
            return Err("Finish or Cancel the Extrude stage before Merge".into());
        }
        self.require_idle()?;
        if self.selection_start.is_some() {
            return Err("Finish the selection gesture before Merge".into());
        }
        if self.scene.selection.mode != Mode::Polygon {
            return Err("Merge requires Polygon selection mode".into());
        }
        let item = self.scene.active().ok_or("Select a mesh before Merge")?;
        if !self.scene.shows(item) {
            return Err("Show the mesh before Merge".into());
        }
        if self.scene.selection.faces.is_empty() {
            return Err("Select polygons before Merge".into());
        }
        Ok((item.id, self.scene.selection.faces.to_vec()))
    }
    /// One atomic edit. The selection is split into edge-connected regions;
    /// each region of two or more polygons merges into one polygon, or into
    /// a few when it has holes ([`hole_free_pieces`]; single selected
    /// polygons are left alone). Points left without any edge are
    /// deleted. Unselected faces keep identities and
    /// relative order; the participating face selection is cleared (MER-002).
    /// Remembered edges that were removed interior edges leave the remembered
    /// edge selection (Undo restores them).
    pub(crate) fn merge_polygons(&mut self) -> Result<()> {
        let (item_id, selected) = self.merge_target()?;
        let source: Mesh = (*self.scene.active().ok_or("Select a mesh")?.mesh).clone();
        // Each region of two or more polygons, cut into hole-free pieces
        // (a piece of one polygon is left as it is, still selected).
        let regions: Vec<Vec<u32>> = edge_regions(&source, &selected)
            .into_iter()
            .filter(|r| r.len() >= 2)
            .flat_map(|r| hole_free_pieces(&source, &r))
            .collect();
        if regions.is_empty() {
            return Err(
                "Merge needs two or more adjacent selected polygons; nothing changed".into(),
            );
        }
        let mut ids: crate::MeshIdentity = (**self
            .identities
            .current
            .meshes
            .get(&item_id)
            .ok_or("Missing mesh identity owner")?)
        .clone();
        let mut mesh = source.clone();
        // Source face index -> current face index, updated after each merge.
        let mut current: Vec<u32> = (0..source.faces.len() as u32).collect();
        let mut removed: BTreeSet<(u32, u32)> = BTreeSet::new();
        for region in regions.iter().filter(|r| r.len() >= 2) {
            let faces: Vec<u32> = region.iter().map(|&f| current[f as usize]).collect();
            let outcome = merge_faces(&mesh, &faces)?;
            ids = self
                .identities
                .with_ids(|next| ids.merge_faces(&mesh, &outcome.mesh, &outcome.origins, next))?;
            follow_merge(&mut current, mesh.faces.len(), &outcome.origins);
            removed.extend(outcome.removed_edges.iter().copied());
            mesh = outcome.mesh;
        }
        // Delete the points this Merge orphaned (interior points of regions).
        let mut used = vec![false; mesh.vertices.len()];
        for face in &mesh.faces {
            for &v in &face.vertices {
                used[v as usize] = true;
            }
        }
        let orphaned: BTreeSet<u32> = regions
            .iter()
            .flatten()
            .flat_map(|&f| source.faces[f as usize].vertices.iter().copied())
            .filter(|&v| !used[v as usize])
            .collect();
        let mut point_remap: Vec<Option<u32>> = (0..mesh.vertices.len() as u32).map(Some).collect();
        if !orphaned.is_empty() {
            let cleaned = crate::mesh_cleanup::remove_unreferenced(&mesh, Some(&orphaned))?;
            ids = crate::mesh_cleanup::remap_identities(
                &mesh,
                &cleaned.mesh,
                &ids,
                &cleaned.survivors,
            )?;
            point_remap = vec![None; mesh.vertices.len()];
            for (new, &old) in cleaned.survivors.iter().enumerate() {
                point_remap[old] = Some(new as u32);
            }
            mesh = cleaned.mesh;
        }
        let map_point = |v: u32| point_remap.get(v as usize).copied().flatten();
        // CMD-O-merge-*: each merged polygon is selected afterwards (this
        // supersedes the basic spec's cleared selection).
        let mut merged: Vec<u32> = regions.iter().map(|r| current[r[0] as usize]).collect();
        merged.sort_unstable();
        merged.dedup();
        let before = self.scene.clone();
        let identities_before = self.identities.current.clone();
        self.scene
            .active_mut()
            .ok_or("Select a mesh before Merge")?
            .mesh = mesh.into();
        let selection = &mut self.scene.selection;
        selection.faces = merged.into();
        selection.edges = selection
            .edges
            .iter()
            .filter(|e| !removed.contains(&(e.0.min(e.1), e.0.max(e.1))))
            .filter_map(|&(a, b)| Some((map_point(a)?, map_point(b)?)))
            .collect();
        selection.vertices = selection
            .vertices
            .iter()
            .filter_map(|&v| map_point(v))
            .collect();
        self.identities.current.meshes.insert(item_id, ids.into());
        if let Err(e) = self
            .scene
            .validate()
            .and_then(|()| self.identities.observe(&self.scene))
        {
            self.scene = before;
            self.identities.current = identities_before;
            return Err(e);
        }
        self.record("Merge".into(), before);
        Ok(())
    }
}
