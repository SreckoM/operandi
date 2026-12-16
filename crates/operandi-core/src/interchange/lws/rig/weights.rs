//! Map-only binding. Skin normalises each point over its named influences.
//! Never renormalise an incomplete set by silently dropping one bone.
use super::{Bone, Entry, Lines, Result, Scene, flag, split, unique};
use crate::skin::SkinValues;
use std::collections::{BTreeMap, BTreeSet};

pub(in crate::interchange::lws) fn enabled(lines: &mut Lines<'_>) -> Result<bool> {
    lines.skip_empty();
    if let Some(("PluginEnabled", raw)) = lines.peek().map(split) {
        lines.next();
        lines.skip_empty();
        if matches!(lines.peek().map(split), Some(("PluginEnabled", _))) {
            return Err("Duplicate Layout deformer enable switch".into());
        }
        return flag(raw);
    }
    Ok(true)
}

pub(in crate::interchange::lws) fn read(
    entry: &mut Entry,
    lines: &mut Lines<'_>,
    notes: &mut BTreeSet<String>,
) -> Result<()> {
    lines.skip_empty();
    let supported = lines.peek() == Some("EndPlugin");
    if supported {
        lines.next();
    } else {
        lines.skip("Plugin", notes)?;
        notes.insert(format!(
            "Unsupported bone deformer settings on {:08X}. Skin omitted",
            entry.lw
        ));
    }
    let on = enabled(lines)?;
    unique(&mut entry.bones_on, supported && on, "bone deformer")
}

fn binding(
    scene: &Scene,
    mesh: u64,
    members: &[(u64, &Bone)],
    source: &Entry,
) -> std::result::Result<SkinValues, String> {
    let item = scene.item(mesh).filter(|i| i.is_mesh()).ok_or("no mesh")?;
    let mut ancestor = Some(item);
    while let Some(it) = ancestor {
        if scene.animation.item_is_animated(it.id) {
            return Err("animated mesh space requires a separate bind transform".into());
        }
        ancestor = it.parent.and_then(|p| scene.item(p));
    }
    scene.world_to_local(mesh)?;
    let mut values = SkinValues {
        interpolation: crate::skin::LINEAR,
        ..SkinValues::default()
    };
    for &(joint, bone) in members {
        let name = bone
            .map
            .as_deref()
            .filter(|n| !n.is_empty())
            .ok_or("no weight map")?;
        if bone.only != Some(true) || bone.normalized != Some(true) || bone.strength != Some(1.) {
            return Err(format!(
                "'{name}' needs normalized map-only weights and unit bone strength"
            ));
        }
        if source.rig_maps.unsafe_weights.contains(name) {
            return Err(format!("'{name}' is not a complete point weight map"));
        }
        let points = item
            .mesh
            .attributes
            .point_weights
            .get(name)
            .ok_or_else(|| format!("missing weight map '{name}'"))?;
        if points
            .iter()
            .any(|(&i, w)| i as usize >= item.mesh.vertices.len() || !(0. ..=1.).contains(w))
        {
            return Err(format!("'{name}' has unsupported point weights"));
        }
        crate::skin::setup_world(scene, joint)?;
        values.add(joint, name);
    }
    Ok(values)
}

pub(super) fn install(
    scene: &mut Scene,
    entries: &[Entry],
    made: &BTreeMap<u32, u64>,
    notes: &mut BTreeSet<String>,
) -> Result<()> {
    let mut groups = BTreeMap::<u32, Vec<_>>::new();
    for e in entries {
        if let Some(bone) = &e.bone
            && bone.active == Some(true)
        {
            let joint = *made.get(&e.lw).ok_or("Missing Layout joint")?;
            groups.entry(bone.owner).or_default().push((joint, bone));
        }
    }
    for e in entries {
        let Some(members) = groups.remove(&e.lw) else {
            continue;
        };
        let owner = e.lw;
        if e.bones_on != Some(true) {
            notes.insert(format!(
                "Skin omitted on {owner:08X}. Missing or disabled Bones deformer"
            ));
            continue;
        }
        let mesh = *made.get(&owner).ok_or("Missing Layout skin owner")?;
        match binding(scene, mesh, &members, e) {
            Ok(values) => {
                crate::skin_bind::insert_skin(scene, mesh, &values)?;
                notes.insert(format!("Skin on {owner:08X} approximated with normalized linear blending over {} mapped bones. The source weight maps are unchanged", values.joints.len()));
            }
            Err(reason) => {
                notes.insert(format!(
                    "Skin omitted on {owner:08X} ({reason}). Keep the original Layout deformer"
                ));
            }
        }
    }
    Ok(())
}
