//! Explicit import of a shot and a companion saved by OperandiSampleRig.py.
//! The companion supplies numbers only. Never follow a path from JSON, guess
//! a companion filename, or apply a partial skeleton to an existing document.
use super::super::{LayoutShot, copy, io_options, read_layout_2025};
use super::{Axes, ChannelKey, TRANSFORM_CHANNELS};
use crate::anim_curve::{Curve, Key, Slope};
use crate::interchange::lw_link::{digest, disk};
use crate::preset::{Preset, PresetHeader, PresetKind};
use crate::{Editor, Result, Scene};
use glam::{DMat4, DQuat, DVec3, EulerRot};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

#[cfg(test)]
mod tests;

// One foreground import. The capture helper enforces these same limits.
// 64k poses yield at most 576k scalar keys, independent of file size.
const MAX_FRAMES: usize = 10_000;
const MAX_JOINTS: usize = 512;
const MAX_POSES: usize = 64_000;
const MAX_JSON: u64 = 16 << 20;
const MAX_SHOT: u64 = 64 << 20;
// SDK rest data can have single-precision rounding in metres or radians.
const REST_EPS: f64 = 1e-6;
const DIFFERENT: &str = "The sampled rig and this shot or its object files do not match";
const INCOMPLETE: &str = "The capture must contain every bone and every whole frame exactly once";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Object {
    id: u32,
    sha256: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Joint {
    id: u32,
    parent: u32,
    // Local position, HPB in radians, length.
    rest: [f64; 7],
    // Dense, in frame order. Local position, HPB in radians, scale.
    keys: Vec<[f64; 9]>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Capture {
    version: u32,
    scene_sha256: String,
    objects: Vec<Object>,
    owner: u32,
    first: i64,
    last: i64,
    fps: f64,
    joints: Vec<Joint>,
}

impl Capture {
    fn parse(data: &[u8], shot: &[u8]) -> Result<Self> {
        let samples: Self = serde_json::from_slice(data)
            .map_err(|e| format!("Cannot read the sampled skeleton file. {e}"))?;
        if samples.version != 1 {
            return Err("Unsupported sampled skeleton version".into());
        }
        if samples.scene_sha256 != digest(shot) {
            return Err(DIFFERENT.into());
        }
        let frames = samples
            .last
            .checked_sub(samples.first)
            .and_then(|delta| delta.checked_add(1))
            .and_then(|v| usize::try_from(v).ok())
            .filter(|n| (1..=MAX_FRAMES).contains(n))
            .ok_or("A sampled skeleton needs 1 to 10,000 frames")?;
        if !(1..=MAX_JOINTS).contains(&samples.joints.len())
            || samples.joints.len() * frames > MAX_POSES
        {
            return Err("Limit a sampled rig to 512 joints and 64,000 joint poses".into());
        }
        if samples
            .joints
            .iter()
            .any(|joint| joint.keys.len() != frames)
        {
            return Err(INCOMPLETE.into());
        }
        Ok(samples)
    }

    fn validate(&self, shot: &LayoutShot<'_>, axes: &Axes) -> Result<BTreeSet<u64>> {
        // A native FrameRate can snap nearby source rates to the same
        // broadcast standard. Compare the two saved numbers instead, allowing
        // only the rounding from the independent JSON and LWS decimal parsers.
        let (range, fps) = shot.source_timing.ok_or("Missing shot timing")?;
        if range != (self.first, self.last)
            || !self.fps.is_finite()
            || (self.fps - fps).abs() > 4. * f64::EPSILON * fps
        {
            return Err("The sampled frame range or rate differs from the shot".into());
        }
        let mut objects: BTreeMap<_, _> = shot
            .slots
            .iter()
            .filter_map(|(&id, slots)| Some((id, slots.object_hash.as_deref()?)))
            .collect();
        if !objects.contains_key(&self.owner) {
            return Err("The sampled skeleton must belong to a loaded object".into());
        }
        for object in &self.objects {
            if objects.remove(&object.id) != Some(object.sha256.as_str()) {
                return Err(DIFFERENT.into());
            }
        }
        if !objects.is_empty() {
            return Err(DIFFERENT.into());
        }
        let mut expected: BTreeSet<_> = shot
            .slots
            .iter()
            .filter_map(|(&id, slots)| (slots.rig_owner == Some(self.owner)).then_some(id))
            .collect();
        let mut ids = BTreeSet::new();
        for joint in &self.joints {
            if !expected.remove(&joint.id) {
                return Err(INCOMPLETE.into());
            }
            ids.insert(joint.validate(shot, axes)?);
        }
        if !expected.is_empty() {
            return Err(INCOMPLETE.into());
        }
        self.check_transforms()?;
        Ok(ids)
    }

    // Call only after the complete hierarchy matches the acyclic shot.
    // Individually finite scales can overflow or collapse when composed.
    // Check the full range in mesh space, even frames away from the playhead.
    fn check_transforms(&self) -> Result<()> {
        let mut children = BTreeMap::<_, Vec<_>>::new();
        for joint in &self.joints {
            children.entry(joint.parent).or_default().push(joint);
        }
        let mut todo = Vec::with_capacity(self.joints.len());
        for i in 0..self.joints[0].keys.len() {
            todo.push((self.owner, DMat4::IDENTITY));
            while let Some((id, parent)) = todo.pop() {
                for joint in children.get(&id).into_iter().flatten() {
                    let [x, y, z, h, p, b, sx, sy, sz] = joint.keys[i];
                    let local = DMat4::from_scale_rotation_translation(
                        DVec3::new(sx, sy, sz),
                        DQuat::from_euler(EulerRot::YXZ, h, p, b),
                        DVec3::new(x, y, z),
                    );
                    let m = parent * local;
                    // Both directions must be usable at display precision.
                    if !m.as_mat4().is_finite()
                        || m.determinant() == 0.
                        || !m.inverse().as_mat4().is_finite()
                    {
                        return Err("Sampled transform is out of range in mesh space".into());
                    }
                    todo.push((joint.id, m));
                }
            }
        }
        Ok(())
    }

    fn bake(&self, shot: &mut LayoutShot<'_>) -> Result<()> {
        let axes = Axes::new(io_options().file_to_scene());
        let ids = self.validate(shot, &axes)?;
        let scene = &mut shot.scene;
        // Discard the reconstructed solve only on this imported copy.
        // Its goals and the source's FK, IK and bind controls stay intact.
        let solved: BTreeSet<_> = scene
            .animation
            .rig
            .pieces
            .iter()
            .filter(|p| ids.contains(&p.item))
            .map(|p| p.id)
            .collect();
        scene
            .animation
            .rig
            .pieces
            .retain(|p| !solved.contains(&p.id));
        scene
            .animation
            .channels
            .retain(|key, _| !solved.contains(&key.item));
        for joint in &self.joints {
            joint.install(scene, shot.items[&joint.id], &axes, self.first)?;
        }
        // A sampled import is a new assembly. Even a coincident native ID
        // must never confer permission to send baked motion as source keys.
        for &id in shot.items.values() {
            let item = scene.item_mut(id).ok_or(DIFFERENT)?;
            crate::item_extras::remove_tag(&mut item.common.extras.tags, copy::TAG)?;
            item.common
                .extras
                .tags
                .retain(|tag| tag.kind != copy::shot::TAG);
        }
        crate::animation::repose(scene);
        let prefix = format!("Skeleton {:08X} ", self.owner);
        shot.notes.retain(|n| !n.starts_with(&prefix));
        if shot.slots[&self.owner].driven {
            shot.notes.push("The recording contains local joint motion only. Source controllers on the mesh can change the world pose".into());
        }
        scene.validate()?;
        Ok(())
    }
}

fn close(a: f64, b: f64) -> bool {
    a.is_finite() && (a - b).abs() <= REST_EPS * b.abs().max(1.)
}

impl Joint {
    fn validate(&self, shot: &LayoutShot<'_>, axes: &Axes) -> Result<u64> {
        let id = *shot.items.get(&self.id).ok_or(INCOMPLETE)?;
        let item = shot.scene.item(id).ok_or(INCOMPLETE)?;
        let parent = *shot.items.get(&self.parent).ok_or(DIFFERENT)?;
        let length = shot.slots[&self.id].bone_length.ok_or(INCOMPLETE)?;
        if !item.is_joint() || item.parent != Some(parent) || !close(self.rest[6], length) {
            return Err(DIFFERENT.into());
        }
        for src in 0..6 {
            let (dest, sign) = axes.channel(src);
            let key = ChannelKey::new(id, TRANSFORM_CHANNELS[dest]);
            let channel = shot.scene.animation.channels.get(&key).ok_or(INCOMPLETE)?;
            if !close(self.rest[src] * sign, channel.rest) {
                return Err("The sampled bind pose differs from the source".into());
            }
        }
        if self.keys.iter().any(|v| {
            v.iter()
                .any(|n| !n.is_finite() || n.abs() > f32::MAX as f64)
                || v[6..].iter().any(|s| *s <= 0.)
        }) {
            return Err("Invalid sampled transform or non-positive joint scale".into());
        }
        Ok(id)
    }

    fn install(&self, scene: &mut Scene, id: u64, axes: &Axes, first: i64) -> Result<()> {
        for src in 0..9 {
            let (dest, sign) = axes.channel(src);
            let key = ChannelKey::new(id, TRANSFORM_CHANNELS[dest]);
            let channel = scene.animation.channels.get_mut(&key).ok_or(INCOMPLETE)?;
            let mut curve = Curve::default();
            curve.keys.reserve(self.keys.len());
            for (offset, pose) in self.keys.iter().enumerate() {
                // Count and frame span were checked before allocating.
                let time = scene.time.rate.tick_of(first + offset as i64);
                let mut value = sign * pose[src];
                if (3..6).contains(&src)
                    && let Some(last) = curve.keys.last()
                {
                    // Choose the nearest equivalent angle across a wrap.
                    let turn = std::f64::consts::TAU;
                    value += ((last.value - value) / turn).round() * turn;
                }
                let mut sample = Key::new(time, value);
                sample.slope_in = Slope::Linear;
                sample.slope_out = Slope::Linear;
                curve.keys.push(sample);
            }
            channel.curve = curve;
        }
        Ok(())
    }
}

fn read(path: &Path, limit: u64, batch: &mut disk::Batch) -> Result<Vec<u8>> {
    if !path.is_file() || path.is_symlink() {
        return Err("Choose the saved shot and its sampled JSON file".into());
    }
    let bytes = operandi_files::read_whole(path, limit)?;
    batch.watch(path, digest(&bytes))?;
    Ok(bytes)
}

// UIC-96, UIC-160. The caller records the validated assembly and restores
// selection in the same undo step. Batch rechecks the pinned files first.
pub(in crate::interchange) fn import(
    editor: &Editor,
    scene: &mut Scene,
    original: &Path,
    samples: &Path,
    batch: &mut disk::Batch,
) -> Result<String> {
    let source = disk::path(original, "lws")?;
    let samples = disk::path(samples, "json")?;
    if source.parent() != samples.parent() {
        return Err("Choose the sampled JSON beside its shot".into());
    }
    let data = read(&samples, MAX_JSON, batch)?;
    let bytes = read(&source, MAX_SHOT, batch)?;
    let capture = Capture::parse(&data, &bytes)?;
    let mut shot = read_layout_2025(&bytes, &source)?;
    capture.bake(&mut shot)?;
    for (path, hash) in shot.dependencies {
        batch.watch(&path, hash)?;
    }
    if !scene.animation.channels.is_empty() && scene.time != shot.scene.time {
        shot.notes.push(
            "Existing animation keeps its timeline. Imported keys keep their times in seconds"
                .into(),
        );
    }
    let preset = Preset {
        header: PresetHeader {
            kind: PresetKind::Assembly,
            thumbnail: None,
            source: None,
        },
        scene: shot.scene,
    };
    let mut candidate = editor.preset_candidate(scene.clone(), preset, None)?;
    candidate.selection = scene.selection.clone();
    *scene = candidate;
    Ok(format!(
        "Imported the shot and baked {} joints on frames {} through {} at {} fps. Linear interpolation uses the nearest angle between poses. Original controls remain in the shot. {}",
        capture.joints.len(),
        capture.first,
        capture.last,
        capture.fps,
        shot.notes.join(". ")
    ))
}
