//! One atomic receive from a validated LWO3 revision.
//! Acceptance: keep selection on add, keep transforms and IDs on update,
//! change only requested data, keep UV seams and map names, refuse shared
//! materials and reject changed point order/topology without partial edits.
//! The caller checks both sides' revisions and commits the resulting scene
//! as one undoable step.
use crate::shader_tree::{Node, NodeKind, TagMask, TagType};
use crate::{Mesh, Result, Scene};
use std::collections::BTreeSet;
use std::path::Path;

mod materials;
#[cfg(test)]
mod tests;

fn load(scene: &mut Scene, path: &Path, bytes: &[u8]) -> Result<(Vec<u64>, BTreeSet<String>)> {
    if !bytes.starts_with(b"FORM") || bytes.get(8..12) != Some(b"LWO3") {
        return Err("Link requires a staged LWO3 object".into());
    }
    let mut notes = BTreeSet::new();
    let layers = super::lwo::add_object(
        scene,
        bytes,
        path,
        super::io_options().file_to_scene(),
        &mut notes,
    )?;
    if layers.is_empty()
        || layers
            .iter()
            .enumerate()
            .any(|(n, l)| !l.has_faces || l.order != n)
    {
        return Err("Link requires one polygon mesh per layer".into());
    }
    if let Some(issue) = notes
        .iter()
        .find(|s| s.contains("point(s) no polygon uses"))
    {
        return Err(format!("Cannot preserve point order. {issue}"));
    }
    Ok((layers.into_iter().map(|l| l.item).collect(), notes))
}

fn tag(node: &Node) -> Option<&str> {
    if let NodeKind::Group(g) = &node.kind
        && g.tag_type == TagType::Material
        && let TagMask::Name(name) = &g.tag
    {
        return Some(name);
    }
    None
}

/// Import directly into a copy so item and locator IDs come from the
/// destination, and the link gets layer order even if names are repeated.
pub(super) fn add(scene: &mut Scene, path: &Path, bytes: &[u8]) -> Result<Vec<u64>> {
    let mut next = scene.clone();
    let (ids, _) = load(&mut next, path, bytes)?;
    next.selection = scene.selection.clone();
    // A global tag mask could also shade unrelated existing polygons,
    // including through a SURF which no polygon in this file uses.
    let mut taken: BTreeSet<&str> = scene.shader_tree.nodes.iter().filter_map(tag).collect();
    taken.extend(scene.materials.keys().map(String::as_str));
    for item in scene.items.iter().filter(|i| i.is_mesh()) {
        taken.extend(item.mesh.faces.iter().map(|face| face.material.as_str()));
    }
    for n in &next.shader_tree.nodes {
        if scene.shader_tree.get(n.id).is_none()
            && let Some(name) = tag(n)
            && !taken.insert(name)
        {
            return Err(format!(
                "Material '{name}' already exists. Link into a separate scene"
            ));
        }
    }
    next.validate()?;
    *scene = next;
    Ok(ids)
}

fn update_mesh(dst: &mut Mesh, src: &Mesh, channels: &[String]) -> Result<()> {
    if dst.vertices.len() != src.vertices.len()
        || dst.faces.len() != src.faces.len()
        || dst
            .faces
            .iter()
            .zip(src.faces.iter())
            .any(|(a, b)| a.vertices != b.vertices)
    {
        return Err("Linked mesh topology or point order changed".into());
    }
    for channel in channels {
        match channel.as_str() {
            "geometry" => dst.vertices.clone_from(&src.vertices),
            "uv" => {
                if dst.uv_maps.keys().any(|key| !src.uv_maps.contains_key(key)) {
                    return Err("Receiving would remove a named UV map".into());
                }
                dst.uv_maps = src.uv_maps.clone();
                if dst.attributes.current_uv_map.is_none() {
                    dst.attributes
                        .current_uv_map
                        .clone_from(&src.attributes.current_uv_map);
                }
            }
            "weights" => {
                if dst
                    .attributes
                    .point_weights
                    .keys()
                    .any(|key| !src.attributes.point_weights.contains_key(key))
                {
                    return Err("Receiving would remove a named weight map".into());
                }
                dst.attributes
                    .point_weights
                    .clone_from(&src.attributes.point_weights);
            }
            "morphs" => {
                if dst
                    .attributes
                    .relative_morphs
                    .keys()
                    .any(|key| !src.attributes.relative_morphs.contains_key(key))
                {
                    return Err("Receiving would remove a named morph target".into());
                }
                dst.attributes
                    .relative_morphs
                    .clone_from(&src.attributes.relative_morphs);
            }
            "materials" => {}
            _ => return Err(format!("Unknown link channel '{channel}'")),
        }
    }
    dst.validate()
}

pub(super) fn apply(
    scene: &mut Scene,
    ids: &[u64],
    path: &Path,
    channels: &[String],
    bytes: &[u8],
) -> Result<()> {
    if ids.is_empty()
        || ids.iter().collect::<BTreeSet<_>>().len() != ids.len()
        || channels.is_empty()
    {
        return Err("Choose distinct linked meshes and at least one channel".into());
    }
    scene.refuse_locked(ids)?;
    let mut incoming = Scene::default();
    let (sources, notes) = load(&mut incoming, path, bytes)?;
    if sources.len() != ids.len() {
        return Err("Linked layer count changed".into());
    }
    incoming.validate()?;
    let receive_materials = channels.iter().any(|s| s == "materials");
    if let Some(issue) = notes.iter().find(|s| {
        (receive_materials && s.contains("Used a default material"))
            || (channels.iter().any(|c| c == "weights")
                && s.contains("per-polygon values of weight map"))
    }) {
        return Err(format!("Cannot safely receive. {issue}"));
    }
    let mut next = scene.clone();
    let mut tags = BTreeSet::new();
    for (&id, source) in ids.iter().zip(sources) {
        let item = next.item_mut(id).ok_or("Missing linked item")?;
        if !item.is_mesh()
            || item.instance_of.is_some()
            || item.mesh_stack.is_some()
            || item.reference.is_some()
            || item.multires.is_some()
            || !item.elements.locked.is_empty()
        {
            return Err(format!("{} is not a directly editable mesh", item.name));
        }
        let src = &incoming.item(source).ok_or("Missing incoming mesh")?.mesh;
        update_mesh(&mut item.mesh, src, channels)?;
        if receive_materials {
            for (a, b) in item.mesh.faces.iter().zip(src.faces.iter()) {
                if a.material != b.material || a.smooth != b.smooth {
                    return Err(
                        "Surface assignment or smoothing changed. Receive as a separate object"
                            .into(),
                    );
                }
                tags.insert(b.material.as_str());
            }
        }
    }
    for name in tags {
        materials::update(&mut next, &incoming, ids, name)?;
    }
    next.validate()?;
    *scene = next;
    Ok(())
}

// Hash the actual native layers we can replace, including fields the
// combined LWO3 export omits. Do not count editor names or unrelated groups.
pub(super) fn fingerprint(scene: &Scene, ids: &[u64]) -> Result<String> {
    let names: BTreeSet<_> = ids
        .iter()
        .filter_map(|&id| scene.item(id))
        .flat_map(|item| item.mesh.faces.iter().map(|f| f.material.as_str()))
        .collect();
    let mut bytes = Vec::new();
    for group in scene
        .shader_tree
        .nodes
        .iter()
        .filter(|g| tag(g).is_some_and(|t| names.contains(t)))
    {
        for n in std::iter::once(group).chain(scene.shader_tree.children(Some(group.id))) {
            serde_json::to_writer(&mut bytes, &(n.id, &n.layer, &n.kind, n.extras.tags()))
                .map_err(|e| e.to_string())?;
        }
    }
    Ok(super::lw_link::digest(&bytes))
}
