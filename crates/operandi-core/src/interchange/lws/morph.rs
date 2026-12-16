//! Layout's object morph reads object points by index before skinning.
//! In the measured DisplacementHandler order, Morph Mixer instead adds a
//! named offset after skinning. Retain original maps and plugin records.
mod named;
use super::motion::{self, finite};
use super::parse::{id, split, unique};
use super::{Entry, Lines, OBJECT};
use crate::animation::{AnimChannel, ChannelKey};
use crate::{Mesh, Result, Scene};
use glam::DVec3;
use std::collections::{BTreeMap, BTreeSet};

const TAG: &str = "LWS.MORPH.v1";
// MeshAttributes::validate_labels_and_morphs bounds the whole native map set.
const MAX_MAPS: usize = 64;

#[derive(Debug, Clone)]
pub(super) enum Control {
    Target { target: u32, line: usize },
    Named { name: String, after_bones: bool },
}

#[derive(Debug)]
pub(super) struct Source {
    control: Control,
    amount: f64,
    pub envelope: Option<(std::ops::Range<usize>, crate::anim_curve::Curve)>,
}

fn source(lines: &mut Lines<'_>, notes: &mut BTreeSet<String>) -> Result<Source> {
    let unsupported = "Unsupported Layout object morph settings";
    let take = |l: &mut Lines<'_>, expected: &str| -> Result<()> {
        if l.nonempty() != Some(expected) {
            return Err(unsupported.into());
        }
        Ok(())
    };
    take(lines, "{ Morphing")?;
    take(lines, "Version 1")?;
    take(lines, "{ MorphAmount")?;
    lines.skip_empty();
    let envelope = if lines.peek() == Some("{ MorphAmountEnvelope") {
        lines.next();
        lines.skip_empty();
        let start = lines.at;
        let curve = motion::envelope(lines, 8, notes)?;
        if curve.is_empty() {
            return Err("Empty Layout morph amount envelope".into());
        }
        let span = start..lines.at;
        take(lines, "}")?;
        Some((span, curve))
    } else {
        None
    };
    let ("MorphAmountValue", value) = split(lines.nonempty().ok_or(unsupported)?) else {
        return Err(unsupported.into());
    };
    let amount = finite(value)?;
    let line = lines.at - 1;
    take(lines, "}")?;
    let ("MorphTarget", target) = split(lines.nonempty().ok_or(unsupported)?) else {
        return Err(unsupported.into());
    };
    let target = match target {
        "0" | "00000000" => 0,
        value => id(value, OBJECT)?,
    };
    take(lines, "MorphSurfaces 0")?;
    take(lines, "MTSEMorphing 0")?;
    take(lines, "}")?;
    take(lines, "EndPlugin")?;
    Ok(Source {
        control: Control::Target { target, line },
        amount,
        envelope,
    })
}

pub(super) fn read(
    entry: &mut Entry,
    lines: &mut Lines<'_>,
    notes: &mut BTreeSet<String>,
) -> Result<()> {
    if std::mem::replace(&mut entry.has_morph, true) {
        return Err("Duplicate Layout morph deformer".into());
    }
    let start = lines.at;
    let parsed = source(lines, notes);
    if parsed.is_err() {
        // Treat any unrecognised content as opaque. Do not search inside it
        // for identifiers, values or a second interpretation of the target.
        lines.at = start;
        lines.skip("Plugin", notes)?;
    }
    let active = super::rig::weights::enabled(lines)?;
    match parsed {
        Ok(src) if matches!(src.control, Control::Target { target: 0, .. }) => {}
        _ if !active => {
            notes.insert(format!(
                "Disabled morph on {:08X} kept in the source only",
                entry.lw
            ));
        }
        Ok(src) if entry.bones_on.is_none() => {
            if entry.morph.is_some() {
                notes.insert(format!(
                    "Morph Mixer omitted on {:08X} with another morph",
                    entry.lw
                ));
                entry.morph = None;
            }
            unique(&mut entry.morph, src, "object morph")?;
        }
        _ => {
            notes.insert(format!(
                "Morph omitted on {:08X}. Unsupported settings, animation or deformer order",
                entry.lw
            ));
        }
    }
    Ok(())
}

pub(super) fn read_mixer(
    entry: &mut Entry,
    lines: &mut Lines<'_>,
    notes: &mut BTreeSet<String>,
) -> Result<()> {
    if std::mem::replace(&mut entry.has_mixer, true) {
        return Err("Duplicate Layout Morph Mixer".into());
    }
    let start = lines.at;
    let parsed = named::source(lines, notes, entry.bones_on.is_some());
    if parsed.is_err() {
        lines.at = start;
        lines.skip("Plugin", notes)?;
    }
    let active = super::rig::weights::enabled(lines)?;
    if let Ok(src) = parsed
        && active
        && entry.morph.is_none()
    {
        entry.morph = Some(src);
    } else {
        notes.insert(format!(
            "Morph Mixer omitted on {:08X}. Disabled, combined or unsupported controls",
            entry.lw
        ));
    }
    Ok(())
}

fn offsets(base: &Mesh, target: &Mesh) -> Result<BTreeMap<u32, DVec3>> {
    if base.vertices.len() != target.vertices.len()
        || base.faces.len() != target.faces.len()
        || base
            .faces
            .iter()
            .zip(target.faces.iter())
            .any(|(a, b)| a.vertices != b.vertices)
    {
        return Err("point order or topology differs".into());
    }
    if base.attributes.relative_morphs.len() >= MAX_MAPS {
        return Err("no room for another morph map".into());
    }
    let mut map = BTreeMap::new();
    for (index, (a, b)) in base.vertices.iter().zip(target.vertices.iter()).enumerate() {
        let delta = *b - *a;
        if !delta.is_finite() {
            return Err("invalid point offset".into());
        }
        if delta != DVec3::ZERO {
            map.insert(u32::try_from(index).map_err(|_| "too many points")?, delta);
        }
    }
    Ok(map)
}

fn map_name(mesh: &Mesh, target: u32) -> String {
    let mut name = format!("Layout target {target:08X}");
    while mesh.attributes.relative_morphs.contains_key(&name) {
        name.push('_');
    }
    name
}

fn add(scene: &mut Scene, item: u64, src: &Source, name: String) -> Result<()> {
    let owner = scene.item_mut(item).ok_or("Missing Layout morph owner")?;
    let target = match src.control {
        Control::Target { target, .. } => Some(target),
        Control::Named { .. } => None,
    };
    let label = match target {
        Some(id) => format!("Layout morph {id:08X}"),
        None => format!("Morph Mixer {name}"),
    };
    let op = owner
        .mesh_stack
        .get_or_insert_with(Default::default)
        .insert_morph_influence(&name, src.amount, label, target.is_some())?;
    let tag = serde_json::json!({"target":target, "map":name,"op":op});
    crate::item_extras::set_tag(&mut owner.common.extras.tags, TAG, &tag.to_string())?;
    if let Some((_, curve)) = &src.envelope {
        let key = ChannelKey::new(item, &format!("op{op}.strength"));
        scene.animation.channels.insert(
            key,
            AnimChannel {
                curve: curve.clone(),
                rest: src.amount,
            },
        );
    }
    Ok(())
}

pub(super) fn install(
    scene: &mut Scene,
    entries: &mut [Entry],
    made: &BTreeMap<u32, u64>,
    notes: &mut BTreeSet<String>,
) -> Result<()> {
    if !entries.iter().any(|e| e.morph.is_some()) {
        return Ok(());
    }
    let compacted: BTreeSet<_> = entries
        .iter()
        .filter(|e| {
            made.get(&e.lw)
                .and_then(|id| scene.item(*id))
                .is_some_and(|i| i.mesh.vertices.len() != e.source_points)
        })
        .map(|e| e.lw)
        .collect();
    let dynamic: BTreeSet<_> = entries
        .iter()
        .filter(|e| e.morph.is_some())
        .map(|e| e.lw)
        .collect();
    for e in entries {
        let Some(src) = &e.morph else { continue };
        let Some(&owner) = made.get(&e.lw) else {
            continue;
        };
        let candidate = || -> Result<_> {
            let base = scene
                .item(owner)
                .filter(|i| i.is_mesh())
                .ok_or("owner has no mesh")?;
            let target = match &src.control {
                Control::Named { name, after_bones } => {
                    if !after_bones && base.mesh_stack.is_some() {
                        return Err("unverified Morph Mixer order before skinning".into());
                    }
                    if compacted.contains(&e.lw)
                        || !e.rig_maps.relative.contains(name)
                        || !base.mesh.attributes.relative_morphs.contains_key(name)
                    {
                        return Err("no complete matching relative morph map".into());
                    }
                    return Ok((name.clone(), None));
                }
                Control::Target { target, .. } => *target,
            };
            if compacted.contains(&e.lw) || compacted.contains(&target) {
                return Err("unused source points were removed".into());
            }
            let name = map_name(&base.mesh, target);
            let recursive = dynamic.contains(&target);
            let target = made
                .get(&target)
                .and_then(|id| scene.item(*id))
                .filter(|i| i.is_mesh())
                .ok_or("missing target mesh")?;
            if recursive || target.mesh_stack.is_some() {
                return Err("recursive or deformed morph target".into());
            }
            Ok((name, Some(offsets(&base.mesh, &target.mesh)?)))
        };
        match candidate() {
            Ok((name, map)) => {
                if let Some(map) = map {
                    scene
                        .item_mut(owner)
                        .ok_or("Missing morph owner")?
                        .mesh
                        .attributes
                        .relative_morphs
                        .insert(name.clone(), map);
                }
                add(scene, owner, src, name)?;
                e.slots.morph = Some(src.control.clone());
                if let Some((span, curve)) = &src.envelope {
                    e.slots.morph_span = Some(span.clone());
                    notes.insert(format!(
                        "Morph amount on {:08X} converted to {} editable Strength keys",
                        e.lw,
                        curve.keys.len()
                    ));
                }
                notes.insert(match &src.control {
                    Control::Target { target, .. } => format!("Object morph {target:08X} converted to a relative map on {:08X}. Target edits require a fresh import",e.lw),
                    Control::Named { name, .. } => format!("Morph Mixer on {:08X} drives the original relative map '{name}'",e.lw),
                });
            }
            Err(reason) => {
                notes.insert(format!(
                    "Morph omitted on {:08X} ({reason}). Keep the source target",
                    e.lw
                ));
            }
        }
    }
    Ok(())
}
