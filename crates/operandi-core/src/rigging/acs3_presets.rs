//! Auto Rig presets, ACS3 port phase 3: save a rig's guide, a pose or an
//! action to a file and load it onto any ACS3 Biped. Values are stored by
//! the part they belong to (its role, `arm.L.forearm`) and the channel,
//! so a preset fits every rig made from the same template.
//!
//! Adapted from Auto Character System 3 by Lukasz Pazera
//! (github.com/lukpazera/AutoCharacterSystem at 6805cdf6), Copyright (c)
//! 2024 Lukasz Pazera, MIT licence: LICENSES/MIT-AutoCharacterSystem.txt
//! (also in NOTICE). What comes from where:
//!
//! - The three kinds and what each stores (`rs/preset_guide.py`,
//!   `rs/preset_anim.py`): a Guide preset holds the guides' channels and
//!   the rig's reference size; a Pose preset the controllers' channels as
//!   values (the selected controllers', or all of them when none is
//!   selected; loading keys them at the current time); an Action preset
//!   their whole curves.
//! - Channel identifiers by side, part and channel (`rs/preset.py`
//!   `renderChannelIdentifier`), matched on load; channels a rig doesn't
//!   have are skipped.
//! - Mirroring a pose (`ContentItem.mirror`): left goes to right and right
//!   to left, the whole pose as its mirror image. ACS3 flips channel values
//!   (Position X, and Rotation Y and Z on centre parts), which works on its
//!   zeroed, mirrored controllers; Operandi's controllers keep their rest
//!   turn in their channels, so the pose is mirrored where it shows: each
//!   controller's turn and move since rest, mirrored across the rig's
//!   X = 0 plane, put on its twin (`mirror_pose`).
//! - A one-sided pose (all its controllers on one side) remembers its
//!   side, and loading it onto the other side's controller mirrors it
//!   (`_addSidedSetting`, `_checkIfSidedAndDroppedOnTheOtherSide`).
//!
//! PROVISIONAL (ACSF-Q45..Q47 in docs/SPECIFICATION_QUESTIONS.md): the file
//! is Operandi's own JSON (`.rigpreset`), not a Modo assembly; an Action
//! preset replaces the curves of the channels it holds (ACS3 makes a new
//! action, which Operandi doesn't have yet); a Guide preset doesn't carry
//! the rig's options (ACS3's doesn't either), so guides a rig lacks are
//! skipped. Not ported yet: thumbnails, the world-space offset of
//! character-space controllers (ACS3 `_checkAndApplyWorldOffset`).
use crate::animation::{AnimChannel, ChannelKey, TRANSFORM_CHANNELS};
use crate::character_rig::{BipedOptions, CharacterRig, Side, side_of};
use crate::rigging::acs3_modules::ModuleInstance;
use crate::scene::Scene;
use crate::{Result, anim_curve::Curve};
use glam::{DMat4, DQuat, DVec3};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

/// File extension of Auto Rig presets (without the dot).
pub const EXTENSION: &str = "rigpreset";
/// The format's version; a newer file is refused.
pub const VERSION: u32 = 1;
/// Largest preset file read.
const MAX_PRESET_BYTES: u64 = 64 << 20;

/// What a preset holds (ACS3's preset identifiers).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Guide,
    Pose,
    Action,
    /// A whole rig: its module list, options and guides (ACS3
    /// `Presets/Rigs/*.lxp`; lane 2f).
    Rig,
}

impl Kind {
    pub fn parse(word: &str) -> Option<Kind> {
        match word.trim().to_ascii_lowercase().as_str() {
            "guide" => Some(Kind::Guide),
            "pose" => Some(Kind::Pose),
            "action" => Some(Kind::Action),
            "rig" => Some(Kind::Rig),
            _ => None,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Kind::Guide => "Guide",
            Kind::Pose => "Pose",
            Kind::Action => "Action",
            Kind::Rig => "Rig",
        }
    }
}

/// An Auto Rig preset file.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct RigPreset {
    pub kind: Kind,
    pub version: u32,
    /// The template the preset was saved from (`acs3Biped`).
    pub template: String,
    /// Guide presets: the reference size they were saved at (metres).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reference_size: Option<f64>,
    /// Pose presets: the side when every controller is on one side.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub side: Option<String>,
    /// Values by `role:channel` (guides and poses).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub values: BTreeMap<String, f64>,
    /// Curves by `role:channel` (actions).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub curves: BTreeMap<String, Curve>,
    /// Rig presets: the module list.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub modules: Vec<ModuleInstance>,
    /// Rig presets: the rig's options.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub options: Option<BipedOptions>,
    /// Rig presets: each guide's parent guide role (guides under the
    /// guides group are left out).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub guide_parents: BTreeMap<String, String>,
}

fn ident(role: &str, channel: &str) -> String {
    format!("{role}:{channel}")
}

fn split_ident(ident: &str) -> Option<(&str, &str)> {
    ident.split_once(':')
}

/// The channels a controller keeps in a pose (ACS3 `animatedChannels`):
/// its transform and its own user channels (a panel's switches).
pub fn pose_channels(scene: &Scene, id: u64) -> Vec<String> {
    let mut out: Vec<String> = TRANSFORM_CHANNELS.iter().map(|s| s.to_string()).collect();
    for u in scene.animation.rig.user.iter().filter(|u| u.item == id) {
        out.extend(u.channel_names());
    }
    out
}

/// The controllers a pose saves: the selected ones of the rig, else all
/// (ACS3 `Pose.currentControllers`).
pub fn pose_scope(scene: &Scene, rig: &CharacterRig) -> Vec<u64> {
    let selected: Vec<u64> = scene
        .selected_items()
        .into_iter()
        .filter(|i| rig.controllers.iter().any(|p| p.item == *i))
        .collect();
    if selected.is_empty() {
        rig.controllers.iter().map(|p| p.item).collect()
    } else {
        selected
    }
}

/// The side every one of `roles` is on, if they share a side other than
/// the centre (ACS3 `_addSidedSetting`).
fn one_side<'a>(roles: impl Iterator<Item = &'a str>) -> Option<Side> {
    let mut side = None;
    for role in roles {
        let s = side_of(role);
        if s == Side::Centre || side.is_some_and(|o| o != s) {
            return None;
        }
        side = Some(s);
    }
    side
}

/// A preset of `kind` from rig `rig` as the scene shows it now.
pub fn capture(scene: &Scene, rig: &CharacterRig, kind: Kind) -> Result<RigPreset> {
    let mut preset = RigPreset {
        kind,
        version: VERSION,
        template: rig.preset.clone(),
        reference_size: None,
        side: None,
        values: BTreeMap::new(),
        curves: BTreeMap::new(),
        modules: Vec::new(),
        options: None,
        guide_parents: BTreeMap::new(),
    };
    match kind {
        Kind::Rig => capture_rig(scene, rig, &mut preset),
        Kind::Guide => capture_guides(scene, rig, &mut preset),
        Kind::Pose => {
            let scope = pose_scope(scene, rig);
            let roles: Vec<&str> = scope.iter().filter_map(|i| rig.role_of(*i)).collect();
            preset.side = one_side(roles.iter().copied()).map(|s| s.token().to_string());
            for id in scope {
                let role = rig.role_of(id).ok_or("Not a controller")?;
                for channel in pose_channels(scene, id) {
                    if let Some(v) = crate::animation::read(scene, &ChannelKey::new(id, &channel)) {
                        preset.values.insert(ident(role, &channel), v);
                    }
                }
            }
        }
        Kind::Action => {
            for part in &rig.controllers {
                for channel in pose_channels(scene, part.item) {
                    let key = ChannelKey::new(part.item, &channel);
                    if let Some(c) = scene.animation.channels.get(&key)
                        && !c.curve.is_empty()
                    {
                        preset
                            .curves
                            .insert(ident(&part.role, &channel), c.curve.clone());
                    }
                }
            }
            if preset.curves.is_empty() {
                return Err("The rig's controllers have no keys to save".into());
            }
        }
    }
    Ok(preset)
}

/// Writes `preset` to `path`.
pub fn save(preset: &RigPreset, path: &Path) -> Result<()> {
    let bytes = serde_json::to_vec_pretty(preset).map_err(|e| e.to_string())?;
    operandi_files::write_atomic(path, &bytes)
}

/// Reads a preset file.
pub fn read(path: &Path) -> Result<RigPreset> {
    let bytes = operandi_files::read_whole(path, MAX_PRESET_BYTES)?;
    let preset: RigPreset =
        serde_json::from_slice(&bytes).map_err(|e| format!("Not an Auto Rig preset: {e}"))?;
    if preset.version > VERSION {
        return Err(format!(
            "This preset is version {}; this Operandi reads up to {VERSION}",
            preset.version
        ));
    }
    Ok(preset)
}

/// `role` with left and right swapped.
pub fn mirror_role(role: &str) -> String {
    let mut parts: Vec<&str> = role.split('.').collect();
    if parts.len() >= 2 {
        parts[1] = match parts[1] {
            "L" => "R",
            "R" => "L",
            other => other,
        };
    }
    parts.join(".")
}

/// The mirror image of world turn `q` across the X = 0 plane.
fn mirror_turn(q: DQuat) -> DQuat {
    DQuat::from_xyzw(q.x, -q.y, -q.z, q.w)
}

/// A controller's move since rest, smaller than this (metres), is no move.
const STILL: f64 = 1e-9;

/// Pose `values` mirrored: values for the twins of the controllers they
/// name (centre parts mirror onto themselves), so that each twin turns and
/// moves as the mirror image of what the pose does to its controller,
/// across the rig root's X = 0 plane. User channels (panel switches) go to
/// the twin unchanged.
pub fn mirror_pose(
    scene: &Scene,
    rig: &CharacterRig,
    values: &BTreeMap<String, f64>,
) -> Result<BTreeMap<String, f64>> {
    use crate::rigging::acs3_retarget::{rest_scene, rotation, world};
    let mut shown = scene.clone();
    apply_pose(&mut shown, rig, values)?;
    let posed = crate::rig_eval::evaluate(&shown);
    let rest_scene = rest_scene(scene, rig)?;
    let rest = crate::rig_eval::evaluate(&rest_scene);
    let root = scene.world_matrix(rig.root)?;
    let in_root = |m: DMat4| root.inverse() * m;
    let mut roles: Vec<String> = values
        .keys()
        .filter_map(|k| split_ident(k).map(|(r, _)| r.to_string()))
        .filter(|r| rig.controller(r).is_some() && rig.controller(&mirror_role(r)).is_some())
        .collect();
    roles.dedup();
    // What each twin should show, in the root's space.
    let mut wants: Vec<(String, u64, DQuat, Option<DVec3>)> = Vec::new();
    for role in &roles {
        let (from, to) = (rig.controller(role).expect("kept"), mirror_role(role));
        let twin = rig.controller(&to).expect("kept");
        let now = in_root(world(&shown, &posed, from));
        let was = in_root(world(&rest_scene, &rest, from));
        let twin_rest = in_root(world(&rest_scene, &rest, twin));
        let turn = mirror_turn(rotation(&now) * rotation(&was).inverse());
        let moved = (now.w_axis - was.w_axis).truncate();
        let place = (moved.length() > STILL)
            .then(|| twin_rest.w_axis.truncate() + moved * DVec3::new(-1., 1., 1.));
        wants.push((to, twin, turn * rotation(&twin_rest), place));
    }
    let mut out = solve_locals(scene, rig, root, &wants)?;
    // Scale and user channels go across as they are.
    for (id, v) in values {
        let Some((role, channel)) = split_ident(id) else {
            continue;
        };
        if !channel.starts_with("pos.") && !channel.starts_with("rot.") {
            out.insert(ident(&mirror_role(role), channel), *v);
        }
    }
    Ok(out)
}

/// Local channel values that give each wanted controller its world turn
/// (and place), solved parents first on a copy of `scene`.
fn solve_locals(
    scene: &Scene,
    rig: &CharacterRig,
    root: DMat4,
    wants: &[(String, u64, DQuat, Option<DVec3>)],
) -> Result<BTreeMap<String, f64>> {
    use crate::rigging::acs3_retarget::{angles_near, rotation, solve_depths, world};
    let roles: Vec<&str> = wants.iter().map(|w| w.0.as_str()).collect();
    let depths = solve_depths(rig, &roles);
    let mut order: Vec<usize> = (0..wants.len()).collect();
    order.sort_by_key(|i| depths[*i]);
    let mut work = scene.clone();
    let mut level = usize::MAX;
    let mut posed = crate::rig_eval::RigResult::default();
    let mut out = BTreeMap::new();
    for i in order {
        if depths[i] != level {
            level = depths[i];
            posed = crate::rig_eval::evaluate(&work);
        }
        let (role, ctrl, turn, place) = &wants[i];
        let parent = work
            .item(*ctrl)
            .and_then(|it| it.parent)
            .map_or(DMat4::IDENTITY, |p| world(&work, &posed, p));
        let parent = root.inverse() * parent;
        let local = (rotation(&parent).inverse() * *turn).normalize();
        let item = work.item_mut(*ctrl).ok_or("A controller is missing")?;
        let near = item.transform.rotation;
        item.transform.rotation = angles_near(item.transform.rotation_order(), local, near);
        if let Some(p) = place {
            item.transform.translation = parent.inverse().transform_point3(*p);
        }
        for (axis, name) in ["X", "Y", "Z"].iter().enumerate() {
            let t = &item.transform;
            out.insert(
                ident(role, &format!("rot.{name}")),
                crate::rig::clean(t.rotation[axis]),
            );
            out.insert(
                ident(role, &format!("pos.{name}")),
                crate::rig::clean(t.translation[axis]),
            );
        }
    }
    Ok(out)
}

/// Whether a one-sided pose lands on the other side: the controller it is
/// loaded onto (`onto`) is on the side opposite the pose's.
pub fn lands_opposite(preset: &RigPreset, rig: &CharacterRig, onto: Option<u64>) -> bool {
    let Some(side) = preset.side.as_deref() else {
        return false;
    };
    let Some(target) = onto.and_then(|i| rig.role_of(i)).map(side_of) else {
        return false;
    };
    target != Side::Centre && target.token() != side
}

/// Puts a Guide preset's values on the rig's guides and sets its reference
/// size. Returns how many channels it set.
pub fn apply_guide(scene: &mut Scene, rig: &CharacterRig, preset: &RigPreset) -> Result<usize> {
    let mut set = 0;
    for (id, v) in &preset.values {
        let Some((role, channel)) = split_ident(id) else {
            continue;
        };
        if let Some(item) = rig.guide(role)
            && crate::animation::write(scene, &ChannelKey::new(item, channel), *v).is_ok()
        {
            set += 1;
        }
    }
    if let Some(size) = preset.reference_size.filter(|s| s.is_finite() && *s > 0.) {
        scene
            .character_rig_mut(rig.root)
            .ok_or("No such rig")?
            .reference_size = size;
    }
    Ok(set)
}

/// Puts pose `values` on the rig's controllers and keys them at the
/// current time (ACS3 keys static values it loads). Returns how many.
pub fn apply_pose(
    scene: &mut Scene,
    rig: &CharacterRig,
    values: &BTreeMap<String, f64>,
) -> Result<usize> {
    let now = scene.time.current;
    let mut set = 0;
    for (id, v) in values {
        let Some((role, channel)) = split_ident(id) else {
            continue;
        };
        let Some(item) = rig.controller(role) else {
            continue;
        };
        let key = ChannelKey::new(item, channel);
        let Some(before) = crate::animation::read(scene, &key) else {
            continue;
        };
        let stepped = crate::animation::is_stepped(scene, &key);
        crate::animation::write(scene, &key, *v)?;
        let chan = scene
            .animation
            .channels
            .entry(key.clone())
            .or_insert_with(|| AnimChannel {
                curve: Curve {
                    stepped,
                    ..Default::default()
                },
                rest: before,
            });
        chan.curve.set(now, *v);
        set += 1;
    }
    Ok(set)
}

/// Puts an Action preset's curves on the rig's controllers, replacing the
/// curves those channels had. Returns how many.
pub fn apply_action(scene: &mut Scene, rig: &CharacterRig, preset: &RigPreset) -> Result<usize> {
    let mut set = 0;
    for (id, curve) in &preset.curves {
        let Some((role, channel)) = split_ident(id) else {
            continue;
        };
        let Some(item) = rig.controller(role) else {
            continue;
        };
        let key = ChannelKey::new(item, channel);
        let Some(before) = crate::animation::read(scene, &key) else {
            continue;
        };
        let rest = scene
            .animation
            .channels
            .get(&key)
            .map_or(before, |c| c.rest);
        scene.animation.channels.insert(
            key,
            AnimChannel {
                curve: curve.clone(),
                rest,
            },
        );
        set += 1;
    }
    let now = scene.time.current;
    crate::animation::pose(scene, now);
    Ok(set)
}

/// Guide values by `role:channel` and the reference size.
fn capture_guides(scene: &Scene, rig: &CharacterRig, preset: &mut RigPreset) {
    preset.reference_size = Some(rig.reference_size);
    for part in &rig.guides {
        for channel in TRANSFORM_CHANNELS {
            let key = ChannelKey::new(part.item, channel);
            if let Some(v) = crate::animation::read(scene, &key) {
                preset.values.insert(ident(&part.role, channel), v);
            }
        }
    }
}

/// A Rig preset (lane 2f, after ACS3's rig presets, `Presets/Rigs`): the
/// guides as a Guide preset holds them, plus the module list, the options
/// and how the guides parent, so loading it can rebuild a rig whose
/// modules differ.
fn capture_rig(scene: &Scene, rig: &CharacterRig, preset: &mut RigPreset) {
    capture_guides(scene, rig, preset);
    preset.modules = rig.module_instances();
    preset.options = Some(rig.options);
    for g in &rig.guides {
        let parent = scene.item(g.item).and_then(|i| i.parent);
        if let Some(p) = parent.and_then(|p| rig.guides.iter().find(|o| o.item == p)) {
            preset.guide_parents.insert(g.role.clone(), p.role.clone());
        }
    }
}

/// The guide roles a preset's values name, in first-seen order.
fn preset_guide_roles(preset: &RigPreset) -> Vec<String> {
    let mut roles: Vec<String> = Vec::new();
    for id in preset.values.keys() {
        if let Some((role, _)) = split_ident(id)
            && !roles.iter().any(|r| r == role)
        {
            roles.push(role.to_string());
        }
    }
    roles
}

/// Loads a Rig preset onto `rig` (Setup): the rig takes the preset's
/// module list and options, gets the guides it lacks, loses the guides
/// the preset hasn't, and its guides take the preset's values. Build
/// Skeleton then makes the joints and controllers match. Returns how many
/// channels it set.
pub fn apply_rig(scene: &mut Scene, rig: &CharacterRig, preset: &RigPreset) -> Result<usize> {
    if preset.modules.is_empty() {
        return Err("This rig preset has no modules".into());
    }
    let roles = preset_guide_roles(preset);
    let extra: Vec<u64> = rig
        .guides
        .iter()
        .filter(|g| !roles.contains(&g.role))
        .map(|g| g.item)
        .collect();
    let mut guides: Vec<crate::character_rig::Part> = rig
        .guides
        .iter()
        .filter(|g| roles.contains(&g.role) && scene.item(g.item).is_some())
        .cloned()
        .collect();
    make_missing_guides(scene, rig, preset, &roles, &mut guides)?;
    for id in &extra {
        let orphans: Vec<u64> = scene
            .items
            .iter()
            .filter(|i| i.parent == Some(*id) && !extra.contains(&i.id))
            .map(|i| i.id)
            .collect();
        for o in orphans {
            scene.set_parent(o, Some(rig.guides_group), true)?;
        }
    }
    if !extra.is_empty() {
        scene.delete_items(&extra, crate::item_delete::ChildrenOnDelete::MoveToRoot)?;
    }
    let c = scene.character_rig_mut(rig.root).ok_or("No such rig")?;
    c.modules = Some(preset.modules.clone());
    if let Some(o) = &preset.options {
        c.options = *o;
    }
    c.guides = guides;
    let rig = c.clone();
    apply_guide(scene, &rig, preset)
}

/// Makes the guides of `roles` the rig lacks, parents first, under their
/// preset parent (or the guides group).
fn make_missing_guides(
    scene: &mut Scene,
    rig: &CharacterRig,
    preset: &RigPreset,
    roles: &[String],
    guides: &mut Vec<crate::character_rig::Part>,
) -> Result<()> {
    let mut todo: Vec<&String> = roles
        .iter()
        .filter(|r| !guides.iter().any(|g| &g.role == *r))
        .collect();
    while !todo.is_empty() {
        let before = todo.len();
        let mut left = Vec::new();
        for role in todo {
            let parent = match preset.guide_parents.get(role) {
                Some(p) => match guides.iter().find(|g| &g.role == p) {
                    Some(g) => g.item,
                    None if roles.contains(p) => {
                        left.push(role);
                        continue;
                    }
                    None => rig.guides_group,
                },
                None => rig.guides_group,
            };
            let id = crate::character_rig::add_locator(
                scene,
                crate::locator::LocatorKind::Guide,
                &rig.guide_name(role),
                Some(parent),
                DVec3::ZERO,
            )?;
            guides.push(crate::character_rig::Part {
                role: role.clone(),
                item: id,
            });
        }
        if left.len() == before {
            return Err("The rig preset's guide parents loop".into());
        }
        todo = left;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roles_swap_sides() {
        assert_eq!(mirror_role("arm.L.arm"), "arm.R.arm");
        assert_eq!(mirror_role("index.R.seg2"), "index.L.seg2");
        assert_eq!(mirror_role("head.C.base"), "head.C.base");
    }

    #[test]
    fn a_mirrored_turn_is_the_mirror_image() {
        let q = DQuat::from_rotation_y(0.5);
        assert!(mirror_turn(q).abs_diff_eq(DQuat::from_rotation_y(-0.5), 1e-12));
        let q = DQuat::from_rotation_x(0.5);
        assert!(mirror_turn(q).abs_diff_eq(q, 1e-12));
    }

    #[test]
    fn a_pose_is_one_sided_only_without_centre_parts() {
        assert_eq!(
            one_side(["arm.L.arm", "index.L.seg1"].into_iter()),
            Some(Side::Left)
        );
        assert_eq!(one_side(["arm.L.arm", "arm.R.arm"].into_iter()), None);
        assert_eq!(one_side(["arm.L.arm", "head.C.base"].into_iter()), None);
    }
}
