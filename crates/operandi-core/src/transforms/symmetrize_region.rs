//! Symmetrize on a polygon selection (#1506, DX-43a..i, research addendum
//! 2026-12-16, which replaces the old whole-mesh DX-43).
//!
//! In Polygon mode with polygons selected, only the selected polygons are
//! the tool's region: selected polygons on the removed side are deleted,
//! selected ones crossing the plane are cut there (the new point is shared
//! with an unselected neighbour on the same edge, DX-43f), and every
//! kept-side region polygon gets a mirrored copy (DX-43c). Unselected
//! polygons on both sides stay as they are, even where a copy overlaps
//! them (DX-43d). Merge welds only mirrored points that land on the plane,
//! including points unselected polygons use (DX-43g). Original selected
//! polygons left untouched stay selected (DX-43h).
use crate::symmetry::{Side, match_tolerance};
use crate::{Mesh, Result, Scene, SymmetrizeSide, Symmetry};
use std::collections::{BTreeMap, BTreeSet};

/// Which part of the mesh Symmetrize works on (DX-43a/b).
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Region {
    /// Nothing selected (any mode): the whole active mesh.
    Whole,
    /// Polygon mode with polygons selected: those polygons.
    Polygons(BTreeSet<usize>),
    /// Vertex or Edge mode with something selected: no change (DX-43b).
    Nothing,
}

/// The region the scene's selection gives.
pub(crate) fn region(scene: &Scene) -> Region {
    let s = &scene.selection;
    match s.mode {
        crate::Mode::Polygon if !s.faces.is_empty() => {
            Region::Polygons(s.faces.iter().map(|&f| f as usize).collect())
        }
        crate::Mode::Vertex if !s.vertices.is_empty() => Region::Nothing,
        crate::Mode::Edge if !s.edges.is_empty() => Region::Nothing,
        _ => Region::Whole,
    }
}

/// Symmetrize the active mesh's `selected` polygons across `symmetry`
/// (DX-43c..h). The selection afterwards is the selected polygons that
/// came through untouched.
pub(crate) fn symmetrize_selected(
    scene: &mut Scene,
    symmetry: Symmetry,
    side: SymmetrizeSide,
    merge: bool,
    selected: &BTreeSet<usize>,
) -> Result<()> {
    let mesh = Mesh::clone(&scene.active().ok_or("Select a mesh for Symmetrize")?.mesh);
    if selected.iter().any(|&f| f >= mesh.faces.len()) {
        return Err("A selected polygon no longer exists".into());
    }
    let (cut, region, untouched) = cut_region(&mesh, symmetry, selected)?;
    let tolerance = match_tolerance(&cut);
    let target = match side {
        SymmetrizeSide::Positive => Side::Negative,
        SymmetrizeSide::Negative => Side::Positive,
    };
    let doomed: BTreeSet<usize> = region
        .iter()
        .copied()
        .filter(|&f| {
            cut.faces[f]
                .vertices
                .iter()
                .any(|&v| symmetry.side(cut.vertices[v as usize], tolerance) == Some(target))
        })
        .collect();
    let mut out = cut.clone();
    out.remove_faces(&doomed)?;
    // Faces keep their order: a kept face's new index is its rank among
    // the survivors.
    let renumber = |f: usize| f - doomed.range(..f).count();
    let kept: BTreeSet<usize> = region.difference(&doomed).map(|&f| renumber(f)).collect();
    let selection: Vec<u32> = untouched
        .iter()
        .filter(|f| !doomed.contains(f))
        .map(|&f| renumber(f) as u32)
        .collect();
    // Points only the deleted polygons used go (loose points stay).
    crate::smooth_shift::compact(&cut, &mut out);
    // DX-43g welds the copy to on-plane points unselected polygons use too.
    // Where that would put a third polygon on an edge (an unselected
    // polygon already on the removed side there), the mesh can't hold it:
    // the copy then keeps its own points (provisional, DX-43-Q4).
    let out = match mirror_faces(symmetry, out.clone(), merge, &kept) {
        Err(_) if merge => mirror_faces(symmetry, out, false, &kept)?,
        result => result?,
    };
    let item = scene.active_mut().ok_or("Select a mesh")?;
    item.mesh = out.into();
    scene.clear_components();
    scene.selection.faces = selection.into();
    scene.validate()
}

/// `mesh` with the `selected` polygons that cross the plane cut there
/// (an edge's new point shared by both polygons using it, DX-43f), the
/// region's polygons in the result, and the selected polygons the cut
/// left whole, both as indices into the result.
fn cut_region(
    mesh: &Mesh,
    symmetry: Symmetry,
    selected: &BTreeSet<usize>,
) -> Result<(Mesh, BTreeSet<usize>, BTreeSet<usize>)> {
    let normal = symmetry
        .normal()
        .ok_or("Turn Symmetry on before Symmetrize")?;
    let tolerance = match_tolerance(mesh);
    let crossing: BTreeSet<usize> = selected
        .iter()
        .copied()
        .filter(|&f| {
            let mut seen = (false, false);
            for &v in &mesh.faces[f].vertices {
                match symmetry.side(mesh.vertices[v as usize], tolerance) {
                    Some(Side::Negative) => seen.0 = true,
                    Some(Side::Positive) => seen.1 = true,
                    _ => {}
                }
            }
            seen.0 && seen.1
        })
        .collect();
    if crossing.is_empty() {
        return Ok((mesh.clone(), selected.clone(), selected.clone()));
    }
    let origin = normal * symmetry.offset;
    let along = normal.any_orthonormal_vector();
    let ((out, _, pieces), _) =
        crate::slice::plane_cut(mesh, origin, normal, along, 0., true, &crossing)?;
    let pieces: BTreeSet<usize> = pieces.iter().map(|&f| f as usize).collect();
    // The cut keeps every other polygon in order; only points it adds on
    // a shared edge may appear in them. Pair them up, checking that.
    let originals = mesh.vertices.len();
    let mut whole = (0..out.faces.len()).filter(|f| !pieces.contains(f));
    let mut old_to_new = BTreeMap::new();
    for f in (0..mesh.faces.len()).filter(|f| !crossing.contains(f)) {
        let n = whole.next().ok_or("Symmetrize lost track of a polygon")?;
        let same: Vec<u32> = out.faces[n]
            .vertices
            .iter()
            .copied()
            .filter(|&v| (v as usize) < originals)
            .collect();
        if same != mesh.faces[f].vertices.to_vec() {
            return Err("Symmetrize lost track of a polygon".into());
        }
        old_to_new.insert(f, n);
    }
    let untouched: BTreeSet<usize> = selected
        .iter()
        .filter_map(|f| old_to_new.get(f).copied())
        .collect();
    let region = untouched.union(&pieces).copied().collect();
    Ok((out, region, untouched))
}

/// `mesh` with a mirrored copy of each of the `faces` added, wound to face
/// out (DX-43c). With `weld`, a copy's points on the plane are the
/// originals' own (DX-43g); every other mirrored point is new.
fn mirror_faces(
    symmetry: Symmetry,
    mut mesh: Mesh,
    weld: bool,
    faces: &BTreeSet<usize>,
) -> Result<Mesh> {
    if faces.is_empty() {
        return Ok(mesh);
    }
    crate::symmetry::check_mirrorable(&mesh)?;
    let tolerance = match_tolerance(&mesh);
    let mut copy_of: BTreeMap<u32, u32> = BTreeMap::new();
    for &f in faces {
        for &v in &mesh.faces[f].vertices {
            if copy_of.contains_key(&v) {
                continue;
            }
            let p = mesh.vertices[v as usize];
            let on_plane = symmetry.side(p, tolerance).is_none_or(|s| s == Side::Plane);
            let to = if weld && on_plane {
                v
            } else {
                mesh.vertices.push(symmetry.mirror(p));
                (mesh.vertices.len() - 1) as u32
            };
            copy_of.insert(v, to);
        }
    }
    let typed = mesh.attributes.representations.len() == mesh.faces.len();
    let mut list = mesh.faces.to_vec();
    let mut representations = mesh.attributes.representations.clone();
    let mut uv_maps = mesh.uv_maps.to_owned_value();
    fn flip<T>(corners: &mut [T]) {
        if corners.len() > 1 {
            corners[1..].reverse();
        }
    }
    for &f in faces {
        let polyline = mesh.is_polyline(f);
        let mut copy = mesh.faces[f].clone();
        for v in &mut copy.vertices {
            *v = copy_of[v];
        }
        if !polyline {
            flip(&mut copy.vertices);
            if let Some(uv) = &mut copy.uv {
                flip(uv);
            }
        }
        list.push(copy);
        if typed {
            representations.push(mesh.attributes.representations[f]);
        }
        for rows in uv_maps.values_mut() {
            let mut row = rows.get(f).cloned().unwrap_or_default();
            if !polyline {
                flip(&mut row);
            }
            rows.push(row);
        }
    }
    mesh.faces = list.into();
    mesh.uv_maps = uv_maps.into();
    mesh.attributes.representations = representations;
    mesh.validate()?;
    Ok(mesh)
}
