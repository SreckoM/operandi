//! Skeleton Bake, adapted from Auto Character System 3 by Lukasz Pazera
//! (github.com/lukpazera/AutoCharacterSystem at 6805cdf6), Copyright (c)
//! 2024 Lukasz Pazera, MIT license: LICENSES/MIT-AutoCharacterSystem.txt.
//!
//! - The ACS3 bake shadow copies visible bind locators, skipping terminal
//!   markers with no socket. It joins the module chains, bypasses hidden
//!   parents, and honors the rig's baked-parent links. Operandi already
//!   records the joined hierarchy and parents twist joints as ACS3 bakes
//!   them. Twist joints and standalone module roots are retained.
//! - The two LXPR presets store (module/side/bind role keyed) user
//!   channels in ITEM: UCHN descriptions identify the roles, CHNS has
//!   export names, and CHNL has orientation offsets. Empty names fall back
//!   to the source name. The presets contain no parent links or key range.
//! - The shadow has a separate group at the scene root. Rest comes from
//!   Setup, then source world positions and orientations are sampled at
//!   each whole frame and converted to the new parent's space. ACS3 uses
//!   each chosen action's key range (0..1 when empty). Here explicit frames
//!   override the rig's range on Operandi's timeline. Keys also preserve
//!   scale and shear when needed to follow the source's evaluated transform.
//! - Operandi adds the plain skeleton in one undo step. ACS3's game export
//!   also moves skin connections and writes FBX. Our FBX and glTF writers
//!   cannot export an animated skeleton with skins yet.

use crate::anim_curve::{Curve, Key, Slope};
use crate::animation::{self, AnimChannel, ChannelKey};
use crate::rigging::acs3_retarget::angles_near;
use crate::rigging::character_rig::CharacterRig;
use crate::rigging::character_rig_commands::{num, target_rig};
use crate::rigging::{rig_eval, skeleton};
use crate::scene_items::{item_shear, scene_time};
use crate::time_tick::Tick;
use crate::transform_channel::CHANNELS;
use crate::{Command, Editor, Result, Scene, Transform};
use glam::{DQuat, DVec3};
use serde_json::{Map, Value};
use std::collections::{HashMap, HashSet};
use std::ops::RangeInclusive;

// Orientation offsets are stored as radians in the presets. Their values
// are all whole quarter turns.
type PresetJoint = (&'static str, &'static str, [i8; 3]);

const UNREAL_SHARED: &[PresetJoint] = &[
    ("arm.L.arm", "upperarm_l", [0, -1, 2]),
    ("arm.L.armTwist1", "upperarm_twist_01_l", [0, -1, 2]),
    ("arm.L.forearm", "lowerarm_l", [0, -1, 2]),
    ("arm.L.forearmTwist1", "lowerarm_twist_01_l", [0, -1, 2]),
    ("arm.L.hand", "hand_l", [0, -1, 2]),
    ("arm.R.arm", "upperarm_r", [0, -1, 0]),
    ("arm.R.armTwist1", "upperarm_twist_01_r", [0, -1, 0]),
    ("arm.R.forearm", "lowerarm_r", [0, -1, 0]),
    ("arm.R.forearmTwist1", "lowerarm_twist_01_r", [0, -1, 0]),
    ("arm.R.hand", "hand_r", [0, -1, 0]),
    ("base.C.rootMotion", "root", [1, 0, 0]),
    ("head.C.base", "head", [0, 1, -1]),
    ("index.L.seg1", "index_01_l", [0, -1, 2]),
    ("index.L.seg2", "index_02_l", [0, -1, 2]),
    ("index.L.seg3", "index_03_l", [0, -1, 2]),
    ("index.R.seg1", "index_01_r", [0, -1, 0]),
    ("index.R.seg2", "index_02_r", [0, -1, 0]),
    ("index.R.seg3", "index_03_r", [0, -1, 0]),
    ("leg.L.foot", "foot_l", [0, 1, 3]),
    ("leg.L.footToes", "ball_l", [0, 1, 0]),
    ("leg.L.shin", "calf_l", [0, 1, 2]),
    ("leg.L.shinTwist1", "calf_twist_01_l", [0, 1, 2]),
    ("leg.L.thigh", "thigh_l", [0, 1, 2]),
    ("leg.L.thighTwist1", "thigh_twist_01_l", [0, 1, 2]),
    ("leg.R.foot", "foot_r", [0, 1, 1]),
    ("leg.R.footToes", "ball_r", [0, 1, 2]),
    ("leg.R.shin", "calf_r", [0, 1, 0]),
    ("leg.R.shinTwist1", "calf_twist_01_r", [0, 1, 0]),
    ("leg.R.thigh", "thigh_r", [0, 1, 0]),
    ("leg.R.thighTwist1", "thigh_twist_01_r", [0, 1, 0]),
    ("middle.L.seg1", "middle_01_l", [0, -1, 2]),
    ("middle.L.seg2", "middle_02_l", [0, -1, 2]),
    ("middle.L.seg3", "middle_03_l", [0, -1, 2]),
    ("middle.R.seg1", "middle_01_r", [0, -1, 0]),
    ("middle.R.seg2", "middle_02_r", [0, -1, 0]),
    ("middle.R.seg3", "middle_03_r", [0, -1, 0]),
    ("neck.C.seg1", "neck_01", [0, 1, 0]),
    ("pinky.L.seg1", "pinky_01_l", [0, -1, 2]),
    ("pinky.L.seg2", "pinky_02_l", [0, -1, 2]),
    ("pinky.L.seg3", "pinky_03_l", [0, -1, 2]),
    ("pinky.R.seg1", "pinky_01_r", [0, -1, 0]),
    ("pinky.R.seg2", "pinky_02_r", [0, -1, 0]),
    ("pinky.R.seg3", "pinky_03_r", [0, -1, 0]),
    ("ring.L.seg1", "ring_01_l", [0, -1, 2]),
    ("ring.L.seg2", "ring_02_l", [0, -1, 2]),
    ("ring.L.seg3", "ring_03_l", [0, -1, 2]),
    ("ring.R.seg1", "ring_01_r", [0, -1, 0]),
    ("ring.R.seg2", "ring_02_r", [0, -1, 0]),
    ("ring.R.seg3", "ring_03_r", [0, -1, 0]),
    ("thumb.L.seg1", "thumb_01_l", [0, -1, 2]),
    ("thumb.L.seg2", "thumb_02_l", [0, -1, 2]),
    ("thumb.L.seg3", "thumb_03_l", [0, -1, 2]),
    ("thumb.R.seg1", "thumb_01_r", [0, -1, 0]),
    ("thumb.R.seg2", "thumb_02_r", [0, -1, 0]),
    ("thumb.R.seg3", "thumb_03_r", [0, -1, 0]),
];

const UNREAL_BIPED: &[PresetJoint] = &[
    ("shoulder.L.base", "clavicle_l", [-1, 2, -1]),
    ("shoulder.R.base", "clavicle_r", [-1, 0, 1]),
    ("spine.C.chest", "spine_03", [0, 1, 0]),
    ("spine.C.root", "pelvis", [0, 1, 0]),
    ("spine.C.vertebra2", "spine_02", [0, 1, 0]),
    ("spine.C.vertebra1", "spine_01", [0, 1, 0]),
];

const UNREAL_RETARGET_BIPED: &[PresetJoint] = &[
    ("chest.C.main", "spine_03", [0, 1, 0]),
    ("root.C.main", "pelvis", [0, 1, -1]),
    ("shoulder.L.main", "clavicle_l", [-1, 2, -1]),
    ("shoulder.R.main", "clavicle_r", [-1, 0, 1]),
    ("spine.C.seg1", "spine_01", [0, 1, 0]),
    ("spine.C.seg2", "spine_02", [0, 1, 0]),
];

#[derive(Clone, Copy)]
enum Preset {
    None,
    UnrealBiped,
    UnrealRetargetBiped,
}

impl Preset {
    fn parse(value: Option<&Value>) -> Result<Self> {
        match value {
            None | Some(Value::Null) => Ok(Self::None),
            Some(value) => match value.as_str() {
                Some("none") => Ok(Self::None),
                Some("unrealBiped") => Ok(Self::UnrealBiped),
                Some("unrealRetargetBiped") => Ok(Self::UnrealRetargetBiped),
                _ => Err("preset must be none, unrealBiped or unrealRetargetBiped".into()),
            },
        }
    }

    fn joint(self, rig: &CharacterRig, role: &str) -> Option<(&'static str, [i8; 3])> {
        // Today's Biped uses a top bind joint in place of the
        // separate Base root-motion joint found in the presets.
        let role = if rig.is_acs3()
            && role == "root.C.main"
            && rig.joint(super::acs3_root_motion::ROLE).is_none()
        {
            "base.C.rootMotion"
        } else {
            role
        };
        let (specific, role) = match self {
            Self::None => return None,
            Self::UnrealBiped => (UNREAL_BIPED, role),
            Self::UnrealRetargetBiped => {
                // Resolve the Retarget preset's different module roles to
                // their equivalent slots on the current Biped.
                let role = if rig.is_acs3() {
                    match role {
                        "spine.C.root" => "root.C.main",
                        "spine.C.vertebra1" => "spine.C.seg1",
                        "spine.C.vertebra2" => "spine.C.seg2",
                        "spine.C.chest" => "chest.C.main",
                        "shoulder.L.base" => "shoulder.L.main",
                        "shoulder.R.base" => "shoulder.R.main",
                        _ => role,
                    }
                } else {
                    role
                };
                (UNREAL_RETARGET_BIPED, role)
            }
        };
        specific
            .iter()
            .chain(UNREAL_SHARED)
            .find(|entry| entry.0 == role)
            .map(|&(_, name, offset)| (name, offset))
    }
}

// Same maximum interval as Bake Selected (operandi.rig.bake).
const MAX_FRAME_SPAN: i64 = 100_000;

fn frame_range(
    scene: &Scene,
    rig: &CharacterRig,
    args: &Map<String, Value>,
) -> Result<RangeInclusive<i64>> {
    let rate = scene.time.rate;
    let owned_pieces: HashSet<_> = scene
        .animation
        .rig
        .pieces
        .iter()
        .filter(|p| rig.owns(p.item))
        .map(|p| p.id)
        .collect();
    let keyed = scene
        .animation
        .channels
        .iter()
        .filter(|(key, _)| rig.owns(key.item) || owned_pieces.contains(&key.item))
        .filter_map(|(_, ch)| Some((ch.curve.keys.first()?.time, ch.curve.keys.last()?.time)))
        .reduce(|(a, b), (x, y)| (a.min(x), b.max(y)));
    let (first, last) = keyed.unwrap_or((rate.tick_of(0), rate.tick_of(1)));
    let frame = |arg, fallback| -> Result<f64> {
        let value = num(args, arg)?.unwrap_or_else(|| animation::frames(rate, fallback));
        if !value.is_finite() || (value / rate.as_f64()).abs() > scene_time::MAX_SECONDS {
            return Err(format!("{arg} is outside the scene's time limits"));
        }
        Ok(value)
    };
    let start = frame("start", first)?;
    let end = frame("end", last)?;
    if end < start {
        return Err("end is before start".into());
    }
    let (start, end) = (start.round() as i64, end.round() as i64);
    if end.saturating_sub(start) > MAX_FRAME_SPAN {
        return Err("That range is too long to bake".into());
    }
    Ok(start..=end)
}

fn transform_values(transform: &Transform) -> impl Iterator<Item = f64> {
    [
        transform.translation,
        transform.rotation,
        transform.scale,
        transform.shear,
    ]
    .into_iter()
    .flat_map(|v| v.to_array())
}

struct Joint {
    source: u64,
    name: String,
    parent: Option<usize>,
    offset: DQuat,
    rest: Transform,
    previous: Transform,
    curves: [Curve; CHANNELS.len()],
}

fn bake_joints(scene: &Scene, rig: &CharacterRig, preset: Preset) -> Result<Vec<Joint>> {
    let source_ids: HashSet<_> = rig.joints.iter().map(|p| p.item).collect();
    let has_children: HashSet<_> = scene.items.iter().filter_map(|i| i.parent).collect();
    let mut joints = Vec::new();
    for part in &rig.joints {
        let item = scene
            .item(part.item)
            .filter(|i| i.is_joint())
            .ok_or_else(|| format!("Bind joint {} is missing", part.role))?;
        let standalone = part.role == "eyes.C.base" || part.role.starts_with("eyeball.");
        let leaf = item.parent.is_some_and(|p| source_ids.contains(&p))
            && !has_children.contains(&part.item)
            && !part.role.contains("Twist")
            && !standalone;
        if !item.visible || leaf {
            continue;
        }
        let (name, offset) = preset.joint(rig, &part.role).map_or_else(
            || (item.name.clone(), [0; 3]),
            |(name, angles)| (name.into(), angles),
        );
        joints.push(Joint {
            source: part.item,
            name,
            parent: None,
            offset: crate::RotationOrder::Xyz.quat(DVec3::from_array(
                offset.map(|n| f64::from(n) * std::f64::consts::FRAC_PI_2),
            )),
            rest: Transform::default(),
            previous: Transform::default(),
            curves: std::array::from_fn(|_| Curve::default()),
        });
    }
    if joints.is_empty() {
        return Err("Build the rig's bind skeleton before baking".into());
    }
    let index: HashMap<_, _> = joints
        .iter()
        .enumerate()
        .map(|(i, j)| (j.source, i))
        .collect();
    for joint in &mut joints {
        let mut parent = scene.item(joint.source).and_then(|i| i.parent);
        while let Some(id) = parent {
            if let Some(&index) = index.get(&id) {
                joint.parent = Some(index);
                break;
            }
            parent = scene.item(id).and_then(|i| i.parent);
        }
    }
    Ok(joints)
}

fn sample(
    scene: &Scene,
    evaluated: &rig_eval::RigResult,
    joints: &mut [Joint],
    time: Option<Tick>,
) -> Result<()> {
    let worlds = joints
        .iter()
        .map(|joint| {
            let world = match evaluated.world.get(&joint.source) {
                Some(world) => *world,
                None => scene.world_matrix(joint.source)?,
            };
            if joint.offset == DQuat::IDENTITY {
                return Ok(world);
            }
            let mut transform = item_shear::from_matrix(world, &Transform::default())
                .ok_or("Cannot bake a joint with a singular world transform")?;
            let rotation = transform.rotation_quat() * joint.offset;
            transform.rotation = transform.angles_for(rotation);
            Ok(transform.matrix())
        })
        .collect::<Result<Vec<_>>>()?;
    for (i, joint) in joints.iter_mut().enumerate() {
        let local = joint
            .parent
            .map_or(worlds[i], |p| worlds[p].inverse() * worlds[i]);
        let mut transform = item_shear::from_matrix(local, &joint.previous)
            .ok_or_else(|| format!("Cannot bake {} with a singular transform", joint.name))?;
        transform.rotation = angles_near(
            transform.rotation_order(),
            transform.rotation_quat(),
            joint.previous.rotation,
        );
        if let Some(t) = time {
            for (curve, value) in joint.curves.iter_mut().zip(transform_values(&transform)) {
                let mut key = Key::new(t, value);
                key.slope_in = Slope::Linear;
                key.slope_out = Slope::Linear;
                curve.keys.push(key);
            }
        } else {
            joint.rest = transform.clone();
        }
        joint.previous = transform;
    }
    Ok(())
}

fn build_bake(
    scene: &Scene,
    rig: &CharacterRig,
    preset: Preset,
    frames: RangeInclusive<i64>,
) -> Result<Vec<Joint>> {
    let mut joints = bake_joints(scene, rig, preset)?;
    let mut probe = scene.clone();
    let mut cache = rig_eval::RigCache::default();
    probe.animation.setup = true;
    probe.time.current = Tick::ZERO;
    animation::repose(&mut probe);
    sample(
        &probe,
        &rig_eval::evaluate_cached(&probe, &mut cache),
        &mut joints,
        None,
    )?;
    probe.animation.setup = false;
    for frame in frames {
        let t = probe.time.rate.tick_of(frame);
        probe.time.current = t;
        animation::pose(&mut probe, t);
        sample(
            &probe,
            &rig_eval::evaluate_cached(&probe, &mut cache),
            &mut joints,
            Some(t),
        )?;
    }
    Ok(joints)
}

fn add_bake(scene: &mut Scene, root: u64, joints: Vec<Joint>) -> Result<()> {
    let name = &scene.item(root).ok_or("No rig root")?.name;
    let group =
        scene.add_group_locator_named(Some(scene.free_name(&format!("{name} Skeleton Bake"))))?;
    let ids = joints
        .iter()
        .map(|joint| skeleton::add_joint(scene, None, DVec3::ZERO, joint.name.clone()))
        .collect::<Result<Vec<_>>>()?;
    for (joint, id) in joints.into_iter().zip(ids.iter().copied()) {
        let item = scene.item_mut(id).expect("new baked joint");
        item.parent = Some(joint.parent.map_or(group, |p| ids[p]));
        item.transform = joint.rest.clone();
        let values = CHANNELS
            .into_iter()
            .zip(transform_values(&joint.rest))
            .zip(joint.curves);
        for ((name, rest), curve) in values {
            let key = ChannelKey::new(id, name);
            if !scene.animation.setup {
                animation::write(scene, &key, curve.value_at(scene.time.current))?;
            }
            scene
                .animation
                .channels
                .insert(key, AnimChannel { curve, rest });
        }
    }
    Ok(())
}

/// UIC-160: the command uses the same scene and undo path as other rig edits.
pub fn run(e: &mut Editor, _: &str, args: &Map<String, Value>) -> Result<Option<Command>> {
    let root = target_rig(&e.scene, args)?;
    let preset = Preset::parse(args.get("preset"))?;
    e.anim_step("Skeleton Bake", |e| {
        let rig = e.scene.character_rig(root).ok_or("No such rig")?;
        let frames = frame_range(&e.scene, rig, args)?;
        let joints = build_bake(&e.scene, rig, preset, frames)?;
        add_bake(&mut e.scene, root, joints)?;
        Ok(true)
    })?;
    Ok(None)
}
