//! Keep the receiving group's position and IDs. A layout change would
//! require remapping layer channels, instances and locator references.
//! Only update groups whose structure still matches the imported one.
use super::{Node, NodeKind, Result, Scene, tag};
use crate::shader_tree::TextureSource;

fn archive(kind: &str) -> bool {
    kind.starts_with("LWO3.SURF.v1.")
        || kind.starts_with("LWO3.CLIP.v1.")
        || kind == crate::interchange::lwo::lwo3::PREVIEW_TAG
}

fn group<'a>(scene: &'a Scene, name: &str, require_source: bool) -> Result<&'a Node> {
    let mut found = scene
        .shader_tree
        .nodes
        .iter()
        .filter(|n| tag(n) == Some(name));
    let node = found
        .next()
        .ok_or_else(|| format!("Missing imported surface '{name}'"))?;
    if found.next().is_some()
        || node.parent.is_some()
        || !node.layer.enable
        || require_source
            && !node
                .extras
                .tags()
                .iter()
                .any(|t| t.kind == "LWO3.SURF.v1.0")
    {
        return Err(format!("Surface '{name}' needs a unique material group"));
    }
    Ok(node)
}

fn image(scene: &Scene, id: Option<u64>) -> Result<&str> {
    scene
        .images
        .iter()
        .find(|i| Some(i.id) == id)
        .map(|i| i.path.as_str())
        .ok_or_else(|| "Missing linked image".into())
}

fn layer(
    scene: &Scene,
    src: &Scene,
    target: &Node,
    incoming: &Node,
    imported: bool,
) -> Result<Node> {
    let mut next = target.clone();
    let conflict = || {
        format!(
            "Incompatible shader layer '{}'. Receive as a separate object",
            target.name
        )
    };
    if target.extras.locked
        || target.extras.library
        || target.extras.instance.is_some()
        || target.extras.reference.is_some()
        || !target.layer.enable
        || target.layer.invert != incoming.layer.invert
        || target.layer.blend != incoming.layer.blend
        || scene.shader_tree.nodes.iter().any(|n| {
            n.extras.reference == Some(target.id)
                || n.extras
                    .instance
                    .as_ref()
                    .is_some_and(|i| i.source == target.id)
        })
    {
        return Err(conflict());
    }
    match (&mut next.kind, &incoming.kind) {
        (NodeKind::Group(a), NodeKind::Group(b)) if a == b => {
            next.extras.edit_tags(|tags| {
                tags.retain(|t| !archive(&t.kind));
                tags.extend(
                    incoming
                        .extras
                        .tags()
                        .iter()
                        .filter(|t| archive(&t.kind))
                        .cloned(),
                );
            });
        }
        (NodeKind::Material(a), NodeKind::Material(b)) if a.shading_model == b.shading_model => {
            // Copy only the slots populated by the LWO3 reader. Native
            // settings such as double-sidedness and thin film stay put.
            a.diffuse_color = b.diffuse_color;
            a.metallic = b.metallic;
            a.specular_amount = b.specular_amount;
            a.more.use_refractive_index = b.more.use_refractive_index;
            a.refractive_index = b.refractive_index;
            a.roughness = b.roughness;
            a.transparent_amount = b.transparent_amount;
            // A newly created link emits only the basic Principled slots.
            // Keep native-only settings until an imported graph owns them.
            if imported {
                a.refraction_roughness = b.refraction_roughness;
                a.anisotropy = b.anisotropy;
                a.transparent_color = b.transparent_color;
                a.absorption_distance = b.absorption_distance;
                a.subsurface_amount = b.subsurface_amount;
                a.subsurface_distance = b.subsurface_distance;
                a.openpbr.subsurface_albedo = b.openpbr.subsurface_albedo;
                a.openpbr.subsurface_uses_diffuse = b.openpbr.subsurface_uses_diffuse;
                a.more.subsurface_phase = b.more.subsurface_phase;
                a.sheen = b.sheen;
                a.clearcoat_amount = b.clearcoat_amount;
                a.clearcoat_roughness = b.clearcoat_roughness;
            }
            a.luminous_color = b.luminous_color;
            a.luminous_intensity = b.luminous_intensity;
            if imported {
                a.bump_amplitude = b.bump_amplitude;
            }
        }
        (NodeKind::Texture(a), NodeKind::Texture(b)) if a.effect == b.effect => {
            let (
                TextureSource::ImageMap {
                    image: ia,
                    settings: sa,
                },
                TextureSource::ImageMap {
                    image: ib,
                    settings: sb,
                },
            ) = (&mut a.source, &b.source)
            else {
                return Err(conflict());
            };
            if image(scene, *ia)? != image(src, *ib)? {
                return Err(conflict());
            }
            let la = scene
                .item(a.locator.ok_or_else(conflict)?)
                .ok_or_else(conflict)?;
            let lb = src
                .item(b.locator.ok_or_else(conflict)?)
                .ok_or_else(conflict)?;
            if la.texture != lb.texture || la.transform != lb.transform {
                return Err(conflict());
            }
            sa.clone_from(sb);
        }
        _ => return Err(conflict()),
    }
    if matches!(next.kind, NodeKind::Texture(_)) {
        next.layer.opacity = incoming.layer.opacity;
    }
    Ok(next)
}

pub(super) fn update(scene: &mut Scene, src: &Scene, ids: &[u64], name: &str) -> Result<()> {
    if scene.items.iter().any(|i| {
        !ids.contains(&i.id)
            && (i.instance_of.is_some_and(|other| ids.contains(&other))
                || i.mesh.faces.iter().any(|f| f.material == name))
    }) {
        return Err(format!("Surface '{name}' is shared with another item"));
    }
    let old = group(scene, name, false)?;
    let new = group(src, name, true)?;
    let mismatch = || format!("Surface '{name}' has a different layer structure");
    let imported = old.extras.tags().iter().any(|t| archive(&t.kind));
    let mut changes = vec![layer(scene, src, old, new, imported)?];
    {
        let mut children = scene.shader_tree.children(Some(old.id));
        let mut count = 0;
        for n in src.shader_tree.children(Some(new.id)) {
            let destination = children.next().ok_or_else(mismatch)?;
            if scene.shader_tree.has_children(destination.id) || src.shader_tree.has_children(n.id)
            {
                return Err(mismatch());
            }
            if matches!(n.kind, NodeKind::Material(_)) {
                count += 1;
            }
            changes.push(layer(scene, src, destination, n, imported)?);
        }
        if count != 1 || children.next().is_some() {
            return Err(mismatch());
        }
    }
    for node in changes {
        let index = scene.shader_tree.index(node.id).ok_or_else(mismatch)?;
        scene.shader_tree.nodes[index] = node;
    }
    Ok(())
}
