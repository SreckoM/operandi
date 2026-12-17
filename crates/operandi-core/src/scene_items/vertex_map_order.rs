//! The order of a mesh's vertex maps (VMO-01..08, Jason 2026-12-17: keep
//! the file's order, and let people reorder maps in the Vertex Maps list).
//!
//! Maps live in name-keyed tables (`Mesh::uv_maps`, the weight, colour,
//! morph and normal tables), which always list them by name. The order a
//! person or a file gave is kept beside them, per kind, in
//! `MeshAttributes::map_order` (native version 144):
//!
//! - VMO-01 Within a kind, the maps named in `map_order` come first, in
//!   that order; any other map of the kind follows, by name. Names the mesh
//!   no longer has are skipped. A mesh with no entry lists by name, as
//!   before.
//! - VMO-02 Importers record each kind's order as the file lists it
//!   ([`record_file_order`]); exporters write maps in [`ordered`] order, so
//!   import, save, reopen and export keep it.
//! - VMO-03 Renaming a map keeps its place; deleting one drops its entry.
//! - VMO-04 `operandi.statistics.move row:vertices.map:<kind>:<name>
//!   index:<n>` moves a map to place `n` (0 = first) among its kind's maps,
//!   one undo step (the Vertex Maps list's drag and Move Up / Move Down).
//! - VMO-05 The first map in order is the fallback current UV map when the
//!   mesh has none chosen and no `Texture` map (`uv_tools::target_uv_map`).
use crate::Mesh;
use crate::statistics::{MapKind, map_names};

/// Every map of `kind` on `mesh`, in its kept order (VMO-01).
pub fn ordered(mesh: &Mesh, kind: MapKind) -> Vec<String> {
    let names: Vec<String> = map_names(mesh)
        .into_iter()
        .filter(|(k, _)| *k == kind)
        .map(|(_, n)| n)
        .collect();
    sort_by_kept(&names, mesh.attributes.map_order.get(kind.word()))
}

/// The UV maps of `mesh`, in kept order: [`ordered`] for `MapKind::Uv`
/// without the typed `uv2` maps, which UV tools don't read.
pub fn ordered_uv_maps(mesh: &Mesh) -> Vec<String> {
    let names: Vec<String> = mesh.uv_maps.keys().cloned().collect();
    sort_by_kept(&names, mesh.attributes.map_order.get(MapKind::Uv.word()))
}

/// The first UV map in kept order, if the mesh has any.
pub fn first_uv_map(mesh: &Mesh) -> Option<String> {
    first_uv_map_name(mesh).map(str::to_owned)
}

/// [`first_uv_map`] without allocating, for per-polygon callers (the
/// viewport's and renderer's default UV map).
pub fn first_uv_map_name(mesh: &Mesh) -> Option<&str> {
    let kept = mesh.attributes.map_order.get(MapKind::Uv.word());
    kept.and_then(|list| {
        list.iter()
            .find_map(|n| mesh.uv_maps.get_key_value(n).map(|(k, _)| k.as_str()))
    })
    .or_else(|| mesh.uv_maps.keys().next().map(String::as_str))
}

/// Every vertex map of `mesh`, by kind (`MapKind::ALL` order) and kept
/// order within a kind.
pub fn ordered_map_names(mesh: &Mesh) -> Vec<(MapKind, String)> {
    MapKind::ALL
        .into_iter()
        .flat_map(|k| ordered(mesh, k).into_iter().map(move |n| (k, n)))
        .collect()
}

/// `names` (name sorted) with the kept ones first, in kept order.
fn sort_by_kept(names: &[String], kept: Option<&Vec<String>>) -> Vec<String> {
    let Some(kept) = kept else {
        return names.to_vec();
    };
    let mut out: Vec<String> = Vec::with_capacity(names.len());
    for n in kept {
        if names.contains(n) && !out.contains(n) {
            out.push(n.clone());
        }
    }
    out.extend(names.iter().filter(|n| !kept.contains(n)).cloned());
    out
}

/// Records `names` as the kind's order, as a file listed them (VMO-02).
/// Nothing is stored for fewer than two maps, or when the file's order is
/// already name order, so such meshes save as they did before.
pub fn record_file_order(mesh: &mut Mesh, kind: MapKind, names: &[String]) {
    let mut unique: Vec<String> = Vec::with_capacity(names.len());
    for n in names {
        if !unique.contains(n) {
            unique.push(n.clone());
        }
    }
    let sorted = unique.is_sorted();
    let attributes = &mut mesh.attributes;
    if unique.len() < 2 || sorted {
        if attributes.map_order.contains_key(kind.word()) {
            attributes.map_order.remove(kind.word());
        }
        return;
    }
    attributes.map_order.insert(kind.word().to_owned(), unique);
}

/// [`record_file_order`] for every kind at once: `maps` as the file
/// listed them, of any kinds; names the mesh doesn't have are left out.
pub fn record_file_orders(mesh: &mut Mesh, maps: &[(MapKind, String)]) {
    let present = map_names(mesh);
    for kind in MapKind::ALL {
        let names: Vec<String> = maps
            .iter()
            .filter(|(k, n)| *k == kind && present.contains(&(kind, n.clone())))
            .map(|(_, n)| n.clone())
            .collect();
        record_file_order(mesh, kind, &names);
    }
}

/// Moves the map `name` of `kind` to place `index` among its kind's maps
/// (clamped to the last place). `false` when the mesh has no such map.
pub fn move_map(mesh: &mut Mesh, kind: MapKind, name: &str, index: usize) -> bool {
    let mut order = ordered(mesh, kind);
    let Some(from) = order.iter().position(|n| n == name) else {
        return false;
    };
    let moved = order.remove(from);
    order.insert(index.min(order.len()), moved);
    let attributes = &mut mesh.attributes;
    if order.is_sorted() {
        attributes.map_order.remove(kind.word());
    } else {
        attributes.map_order.insert(kind.word().to_owned(), order);
    }
    true
}

/// A renamed map keeps its place (VMO-03).
pub fn rename(attributes: &mut crate::MeshAttributes, kind: MapKind, from: &str, to: &str) {
    if let Some(list) = attributes.map_order.get_mut(kind.word()) {
        for n in list.iter_mut() {
            if n == from {
                *n = to.to_owned();
            }
        }
    }
}

/// A deleted map's entry goes (VMO-03); an emptied kind is dropped.
pub fn forget(attributes: &mut crate::MeshAttributes, kind: MapKind, name: &str) {
    let word = kind.word();
    if let Some(list) = attributes.map_order.get_mut(word) {
        list.retain(|n| n != name);
        if list.is_empty() {
            attributes.map_order.remove(word);
        }
    }
}

/// `operandi.statistics.move`: moves the row's map to place `index` on
/// every counted mesh that has it, one undo step (VMO-04).
pub fn move_command(
    e: &mut crate::Editor,
    row: &crate::statistics::Row,
    index: usize,
) -> crate::Result<()> {
    use crate::scene_items::statistics_edit::{finish, named_targets};
    e.require_idle()?;
    let crate::statistics::Row::VertexMap(kind, name) = row else {
        return Err("Move works on vertex maps".into());
    };
    let before = e.scene.clone();
    let mut found = false;
    for id in named_targets(e, row) {
        if let Some(item) = e.scene.item_mut(id) {
            found |= move_map(&mut item.mesh, *kind, name, index);
        }
    }
    if !found {
        return Err(format!("No {} map named {name}", kind.label()));
    }
    finish(e, before, format!("Move {row} (Statistics)"))
}
