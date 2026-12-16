//! LWSC 8 bones own a motion block, separate rest values and a reference
//! to the object whose points they affect. Parse a whole skeleton before
//! installing any of its joints. A partial chain would change the binding.
use super::motion::{self, finite};
use super::parse::{id, parent, split, triple, unique};
use super::{BONE, Entry, Lines, transform::Axes};
use crate::animation::{ChannelKey, TRANSFORM_CHANNELS};
use crate::{Result, Scene};
use glam::{DMat3, DVec3};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

#[cfg(test)]
mod captures;
pub(super) mod controllers;
pub(super) mod sampled;
#[cfg(test)]
mod solvers;
#[cfg(test)]
mod tests;
pub(super) mod weights;
#[cfg(test)]
mod workflow;

const TAG: &str = "LWS.BONE.v1";

// Preserve the source controls that are meaningful to a later IK transfer.
// The Layout item tag owns the ID and source revision, independently of names.
#[derive(Debug, Default, Serialize)]
pub(super) struct Bone {
    owner: u32,
    position: Option<DVec3>,
    direction: Option<DVec3>,
    length: Option<f64>,
    active: Option<bool>,
    map: Option<String>,
    only: Option<bool>,
    normalized: Option<bool>,
    strength: Option<f64>,
    scale_strength: Option<bool>,
    kind: Option<u32>,
    goal: Option<u32>,
    ik: Option<bool>,
    controllers: BTreeMap<String, u32>,
    #[serde(skip)]
    options: controllers::Options,
}

pub(super) fn flag(s: &str) -> Result<bool> {
    match s {
        "0" => Ok(false),
        "1" => Ok(true),
        _ => Err(format!("Invalid Layout switch '{s}'")),
    }
}

fn number(s: &str) -> Result<u32> {
    s.parse().map_err(|_| "Invalid Layout bone option".into())
}

impl Bone {
    fn also_driven(&self) -> bool {
        self.goal.is_some()
            || self.ik == Some(true)
            || self.options.opaque
            || self.controllers.values().any(|n| *n != 0)
    }

    fn field(&mut self, word: &str, value: &str) -> Result<()> {
        match word {
            "BoneRestPosition" => unique(&mut self.position, triple(value)?, word)?,
            "BoneRestDirection" => unique(&mut self.direction, triple(value)?, word)?,
            "BoneRestLength" => unique(&mut self.length, finite(value)?, word)?,
            "BoneActive" => unique(&mut self.active, flag(value)?, word)?,
            "BoneType" => unique(&mut self.kind, number(value)?, word)?,
            "BoneWeightMapName" => unique(&mut self.map, value.to_string(), word)?,
            "BoneWeightMapOnly" => unique(&mut self.only, flag(value)?, word)?,
            "BoneNormalization" => unique(&mut self.normalized, flag(value)?, word)?,
            "BoneStrength" => unique(&mut self.strength, finite(value)?, word)?,
            "ScaleBoneStrength" => unique(&mut self.scale_strength, flag(value)?, word)?,
            "FullTimeIK" => unique(&mut self.ik, flag(value)?, word)?,
            "GoalObject" | "GoalItem" | "TargetItem" | "TargetObject" => {
                if let Some(target) = parent(word, value)? {
                    unique(&mut self.goal, target, word)?;
                }
            }
            _ if word.ends_with("Controller") => {
                let std::collections::btree_map::Entry::Vacant(slot) =
                    self.controllers.entry(word.to_owned())
                else {
                    return Err(format!("Duplicate bone {word}"));
                };
                slot.insert(number(value)?);
            }
            _ => {}
        }
        Ok(())
    }

    fn supported(&self, e: &Entry) -> bool {
        self.kind == Some(0)
            && self.length.is_some_and(|n| n >= 0.)
            && self.position.is_some()
            && self.direction.is_some()
            && self.active.is_some()
            && e.has_motion
            && e.has_order
            && e.channels.iter().all(Option::is_some)
            && e.pivot.unwrap_or_default() == DVec3::ZERO
            && e.slots.pivot_rotation.unwrap_or_default() == DVec3::ZERO
    }
}

fn one(
    lines: &mut Lines<'_>,
    token: &str,
    owner: u32,
    notes: &mut BTreeSet<String>,
) -> Result<Entry> {
    let mut bone = Bone {
        owner,
        ..Default::default()
    };
    let mut e = Entry {
        kind: BONE,
        lw: id(token, BONE)?,
        ..Default::default()
    };
    let mut name = None;
    while let Some((word, value)) = lines.peek().map(split) {
        match word {
            "AddBone" | "EndBones" | "LoadObjectLayer" | "LoadObject" | "AddNullObject"
            | "AddLight" | "AddCamera" => break,
            _ => lines.next(),
        };
        match word {
            "Plugin" | "{" => {
                // An opaque motion handler may replace FK channels. Keep
                // that chain source-owned even when its keys look ordinary.
                bone.options.opaque = true;
                lines.skip(word, notes)?;
            }
            "EndPlugin" | "}" => return Err("Unexpected end of Layout bone block".into()),
            "BoneName" => unique(&mut name, value.to_owned(), word)?,
            "BoneRestDirection" | "BoneRestPosition" => {
                e.slots.bind[usize::from(word == "BoneRestDirection")] = Some(lines.at - 1);
                bone.field(word, value)?;
            }
            "ShowBone" => e.hidden = split(value).0 == "0",
            "BoneMotion" => {
                if std::mem::replace(&mut e.has_motion, true) {
                    return Err("Duplicate Layout bone motion".into());
                }
                motion::read(&mut e, lines, 8, notes)?;
            }
            "RotationOrder" => {
                if std::mem::replace(&mut e.has_order, true) || value != "3" {
                    return Err("Ambiguous or unsupported bone rotation order".into());
                }
            }
            "PivotPosition" | "PivotPoint" => unique(&mut e.pivot, triple(value)?, word)?,
            "PivotRotation" => unique(&mut e.slots.pivot_rotation, triple(value)?, word)?,
            "ParentItem" | "ParentObject" => {
                if std::mem::replace(&mut e.has_parent, true) {
                    return Err("Duplicate Layout bone parent".into());
                }
                e.parent = parent(word, value)?;
            }
            "Channel" | "NumChannels" => return Err("Unexpected Layout bone channel".into()),
            _ => {
                bone.options.read(word, value)?;
                bone.field(word, value)?;
            }
        }
    }
    e.name = name
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| format!("Bone {:08X}", e.lw));
    e.slots.rig_owner = Some(owner);
    e.slots.bone_length = bone.length;
    e.bone = Some(bone);
    Ok(e)
}

pub(super) fn read(
    lines: &mut Lines<'_>,
    first: &str,
    owner: u32,
    joints: &mut Vec<Entry>,
    notes: &mut BTreeSet<String>,
) -> Result<()> {
    let mut group = vec![one(lines, first, owner, notes)?];
    while let Some(("AddBone", token)) = lines.peek().map(split) {
        lines.next();
        group.push(one(lines, token, owner, notes)?);
    }
    let ids: BTreeSet<_> = group.iter().map(|e| e.lw).collect();
    if ids.len() != group.len() {
        return Err("Duplicate Layout bone identifier".into());
    }
    let closed = lines.peek() == Some("EndBones");
    if closed {
        lines.next();
    }
    if !closed
        || group
            .iter()
            .any(|e| !e.bone.as_ref().is_some_and(|b| b.supported(e)))
    {
        notes.insert(format!("Bones on {owner:08X} omitted. Keep the original for incomplete chains, joints or bone pivots"));
        return Ok(());
    }
    if group
        .iter()
        .any(|e| !e.parent.is_some_and(|p| p == owner || ids.contains(&p)))
    {
        return Err("Missing or external Layout bone parent".into());
    }
    if group
        .iter()
        .any(|e| e.slots.driven || e.bone.as_ref().is_some_and(Bone::also_driven))
    {
        for joint in &mut group {
            joint.slots.driven = true;
        }
    }
    joints.extend(group);
    Ok(())
}

pub(super) fn install(
    scene: &mut Scene,
    entries: &[Entry],
    made: &BTreeMap<u32, u64>,
    turn: DMat3,
    notes: &mut BTreeSet<String>,
) -> Result<()> {
    let axes = Axes::new(turn);
    let mut count = 0;
    for e in entries {
        let Some(bone) = &e.bone else { continue };
        let joint = *made.get(&e.lw).ok_or("Missing Layout joint")?;
        let position = bone.position.ok_or("Missing Layout rest position")?;
        let hpb = bone.direction.ok_or("Missing Layout rest orientation")?;
        // BoneRestDirection stores HPB degrees, motion channels store radians.
        // Never reorient the local axes to aim at the next joint.
        crate::skin::ensure_setup_channels(scene, joint);
        for src in 0..9 {
            let (dst, sign) = axes.channel(src);
            let rest = match src {
                0..=2 => position[src],
                3..=5 => hpb[src - 3].to_radians(),
                _ => 1.,
            } * sign;
            let key = ChannelKey::new(joint, TRANSFORM_CHANNELS[dst]);
            let channel = scene
                .animation
                .channels
                .get_mut(&key)
                .ok_or("Missing joint channel")?;
            // A static pose can differ from its bind value. Keep that value
            // when Setup toggles, even if only one motion key was saved.
            if channel.curve.is_empty() && rest != channel.rest {
                channel
                    .curve
                    .set(crate::time_tick::Tick::ZERO, channel.rest);
            }
            channel.rest = rest;
        }
        let info = serde_json::to_string(bone).map_err(|e| e.to_string())?;
        let item = scene.item_mut(joint).ok_or("Missing joint")?;
        crate::item_extras::set_tag(&mut item.common.extras.tags, TAG, &info)?;
        count += 1;
    }
    if count > 0 {
        notes.insert(format!("{count} Layout bones converted to joints with setup transforms. Source lengths retained in joint tags. Display lengths follow child positions"));
        weights::install(scene, entries, made, notes)?;
        controllers::install(scene, entries, made, &axes, notes)?;
    }
    Ok(())
}
