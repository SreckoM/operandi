//! Selected-item motion transfer to a fresh LWSC 8 sibling. An original
//! item is identified by its native ID, Layout ID and the complete input
//! revision. Names, selection order and file paths cannot claim ownership.
use super::{LayoutShot, io_options, read_layout_2025, transform::Axes};
use crate::anim_curve::Curve;
use crate::animation::{ChannelKey, TRANSFORM_CHANNELS, is_pending};
use crate::interchange::lw_link::{digest, disk};
use crate::{Item, Result, Scene};
use glam::{DMat3, DVec3};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::ops::Range;
use std::path::{Path, PathBuf};

#[cfg(test)]
mod fixtures;
mod patch;
mod rig;
pub(super) mod shot;
#[cfg(test)]
mod tests;

pub(super) const TAG: &str = "LWS.ITEM.v1";
const OWNER: &str = "Select original items from an opened LWSC 8 scene";
const STALE: &str =
    "The source shot, object files or item identities changed. Open a fresh checkpoint";

/// Original line numbers, recorded by the same scoped parser that
/// creates the native channels. Opaque sections never become edit sites.
#[derive(Default, Debug)]
pub(super) struct Slots {
    pub(super) morph: Option<super::morph::Control>,
    pub(super) morph_span: Option<Range<usize>>,
    pub(super) morph_edges: Option<super::tails::Edges>,
    pub(super) object_hash: Option<String>,
    pub(super) bone_length: Option<f64>,
    pub(super) rig_owner: Option<u32>,
    pub(super) bind: [Option<usize>; 2],
    pub(super) driven: bool,
    pub(super) pivot: Option<usize>,
    pub(super) pivot_rotation: Option<DVec3>,
    pub(super) envelopes: BTreeMap<usize, Range<usize>>,
    pub(super) resets: BTreeMap<usize, super::reset::Edges>,
    pub(super) tails: BTreeMap<usize, super::tails::Edges>,
}

#[derive(Serialize, Deserialize, PartialEq, Clone)]
#[serde(deny_unknown_fields)]
struct Owner {
    native: u64,
    layout: u32,
    up: usize,
    revision: String,
}

pub(super) fn remember(
    scene: &mut Scene,
    items: &BTreeMap<u32, u64>,
    source: &[u8],
    turn: DMat3,
    dependencies: &BTreeMap<PathBuf, String>,
) -> Result<()> {
    // Each digest is fixed-width. No path from a saved tag is ever read.
    let mut hashes = digest(source);
    for hash in dependencies.values() {
        hashes.push_str(hash);
    }
    let revision = digest(hashes.as_bytes());
    for (&layout, &native) in items {
        let owner = Owner {
            native,
            layout,
            up: turn.y_axis.abs().max_position(),
            revision: revision.clone(),
        };
        let value = serde_json::to_string(&owner).map_err(|e| e.to_string())?;
        let item = scene.item_mut(native).ok_or(OWNER)?;
        crate::item_extras::set_tag(&mut item.common.extras.tags, TAG, &value)?;
    }
    Ok(())
}

fn owner(item: &Item) -> Option<Owner> {
    let mut tags = item.common.extras.tags.iter().filter(|t| t.kind == TAG);
    let data: Owner = serde_json::from_str(&tags.next()?.value).ok()?;
    (tags.next().is_none() && data.native == item.id).then_some(data)
}

/// The original Layout ID of an opened item, including after native
/// save/reopen. A duplicate or a remapped preset item has no ownership.
pub fn layout_item_id(item: &Item) -> Option<u32> {
    owner(item).map(|owner| owner.layout)
}

/// Counts of edits in the new sibling. A zero count means no file was made.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct CopyReport {
    pub items: usize,
    pub channels: usize,
    pub pivots: usize,
    /// Pivot orientation absorbed into static item rotation and scale.
    pub folded: usize,
    pub rest_vectors: usize,
    pub morphs: usize,
}

#[derive(PartialEq, Serialize)]
enum Values {
    Fixed(f64),
    Animated(Curve),
}

impl Slots {
    // Compare the original controls after removing the native support
    // keys, both when fingerprinting a source and when staging a change.
    fn authored(&self, src: usize, value: &mut Values) -> Result<()> {
        if let Some(edges) = self.resets.get(&src) {
            let Values::Animated(curve) = value else {
                return Err("Cannot delete a pivoted Reset envelope".into());
            };
            edges.remove(curve, 0.)?;
        }
        if let Some(edges) = self.tails.get(&src) {
            let Values::Animated(curve) = value else {
                return Err("Cannot delete a Layout linear boundary".into());
            };
            edges.remove(curve)?;
        }
        Ok(())
    }
}

struct Motion<'a> {
    scene: &'a Scene,
    item: &'a Item,
    pivot: DVec3,
    transform: crate::Transform,
    folded: bool,
}

impl<'a> Motion<'a> {
    fn new(scene: &'a Scene, id: u64) -> Result<Self> {
        let item = scene.item(id).ok_or(OWNER)?;
        let pivot = scene
            .animation
            .rig
            .pivots
            .get(&id)
            .copied()
            .unwrap_or_default();
        if crate::rig::PIVOT_CHANNELS
            .iter()
            .any(|name| scene.animation.is_animated(&ChannelKey::new(id, name)))
        {
            return Err("Animated pivots require a sampled interchange export".into());
        }
        if item.transform_stack.is_some()
            || item.transform.shear != DVec3::ZERO
            || scene.animation.setup
            || scene.animation.rig.on(id).next().is_some()
        {
            return Err("A transform stack, rig or setup pose needs conversion first".into());
        }
        let folded = pivot.rotation != DVec3::ZERO;
        let transform = if folded {
            super::transform::fold_pivot(scene, item, pivot)?
        } else {
            item.transform.clone()
        };
        Ok(Self {
            scene,
            item,
            pivot: pivot.position,
            transform,
            folded,
        })
    }

    fn channel(&self, axes: &Axes, src: usize) -> Result<Values> {
        let (dest, sign) = axes.channel(src);
        let axis = dest % 3;
        let offset = if dest < 3 { self.pivot[axis] } else { 0. };
        let key = ChannelKey::new(self.item.id, TRANSFORM_CHANNELS[dest]);
        if is_pending(self.scene, &key) {
            return Err(format!(
                "Apply or discard the pending edit to {} first",
                key.channel
            ));
        }
        if let Some(channel) = self.scene.animation.channels.get(&key)
            && !channel.curve.keys.is_empty()
        {
            // A constant key can carry a static pose distinct from setup.
            if self.item.is_joint()
                && channel.curve.keys.len() == 1
                && channel.curve.keys[0].time == crate::time_tick::Tick::ZERO
                && channel.curve.pre == crate::anim_curve::Behavior::Constant
                && channel.curve.post == crate::anim_curve::Behavior::Constant
            {
                return Ok(Values::Fixed(channel.curve.keys[0].value * sign));
            }
            let mut curve = channel.curve.clone();
            if let Some(boundary) = &mut curve.layout_boundary
                && [curve.pre, curve.post].contains(&crate::anim_curve::Behavior::Reset)
            {
                if (boundary.reset_value + offset).abs() > 1e-12 {
                    return Err(
                        "A Layout Reset boundary must keep its original pivot offset".into(),
                    );
                }
                boundary.reset_value = 0.;
            }
            for key in &mut curve.keys {
                key.value = (key.value + offset) * sign;
                key.manual_in *= sign;
                key.manual_out *= sign;
            }
            return Ok(Values::Animated(curve));
        }
        let t = &self.transform;
        let v = [t.translation, t.rotation, t.scale][dest / 3][axis];
        Ok(Values::Fixed((v + offset) * sign))
    }

    fn same_basis(&self, candidate: &Self) -> Result<()> {
        let a = self.item;
        let b = candidate.item;
        if a.parent != b.parent
            || a.transform.rotation_order() != b.transform.rotation_order()
            || a.is_joint() != b.is_joint()
            || a.is_mesh() != b.is_mesh()
            || a.camera.is_some() != b.camera.is_some()
            || a.light.is_some() != b.light.is_some()
        {
            return Err("Item type, parent or rotation order no longer matches the shot".into());
        }
        Ok(())
    }
}

#[cfg(test)]
fn stage(shot: &LayoutShot<'_>, scene: &Scene, selected: &[u64]) -> Result<(Vec<u8>, CopyReport)> {
    stage_selected(shot, scene, selected, false)
}

fn stage_selected(
    shot: &LayoutShot<'_>,
    scene: &Scene,
    selected: &[u64],
    rig_only: bool,
) -> Result<(Vec<u8>, CopyReport)> {
    let mut bytes = patch::Lines::new(shot.source);
    let report = patch_selected(&mut bytes, shot, scene, selected, rig_only)?;
    Ok((bytes.finish(), report))
}

fn patch_selected(
    bytes: &mut patch::Lines<'_>,
    shot: &LayoutShot<'_>,
    scene: &Scene,
    selected: &[u64],
    rig_only: bool,
) -> Result<CopyReport> {
    let mut report = CopyReport::default();
    let turn = io_options().file_to_scene();
    let axes = Axes::new(turn);
    let to_file = super::to_lw(turn.transpose());
    if rig_only {
        rig::validate(shot, scene, selected)?;
    }
    for &id in selected {
        let changed = Motion::new(scene, id)?;
        let tag = owner(changed.item).ok_or(OWNER)?;
        if shot.items.get(&tag.layout) != Some(&id) {
            return Err(STALE.into());
        }
        let original = Motion::new(&shot.scene, id)?;
        if owner(original.item).as_ref() != Some(&tag) {
            return Err(STALE.into());
        }
        original.same_basis(&changed)?;
        let slots = shot.slots.get(&tag.layout).ok_or(STALE)?;
        if !rig_only && slots.driven && !original.item.is_joint() {
            return Err("Keep transforms driven by source controllers in Layout".into());
        }
        let before = report.pivots + report.channels + report.rest_vectors;
        if rig_only {
            if !original.item.is_joint() {
                if rig::morph(bytes, slots, &original, &changed)? {
                    report.morphs += 1;
                    report.items += 1;
                }
                continue;
            }
            report.rest_vectors += rig::bind(bytes, slots, &axes, &original, &changed)?;
        } else if original.item.is_joint() {
            return Err("Use Save Selected Rig Edits for supported bone motion".into());
        }
        // The source pivot turn is already part of the native orientation.
        // Never write the combined angles into the untouched raw HPB slots.
        let rotated = slots.pivot_rotation.is_some_and(|p| p != DVec3::ZERO);
        if rotated && changed.folded {
            return Err("Keep the source pivot orientation intact when saving a scene copy".into());
        }
        if original.pivot != changed.pivot {
            let line = slots
                .pivot
                .ok_or("This item has no saved Layout pivot position")?;
            bytes.pivot(line, to_file.transform_vector3(changed.pivot))?;
            report.pivots += 1;
        }
        for src in 0..9 {
            let mut old = original.channel(&axes, src)?;
            let mut new = changed.channel(&axes, src)?;
            if old == new {
                continue;
            }
            if rotated && (3..6).contains(&src) {
                return Err(
                    "A rotated Layout pivot requires the original item rotation for scene copies"
                        .into(),
                );
            }
            slots.authored(src, &mut old)?;
            slots.authored(src, &mut new)?;
            let span = slots.envelopes.get(&src).ok_or_else(|| {
                format!(
                    "{} has no saved motion envelope for channel {src}",
                    changed.item.name
                )
            })?;
            if rig_only {
                bytes.require_uniform_shape(span.clone())?;
            }
            bytes.change(span.clone(), &old, &new)?;
            report.channels += 1;
        }
        if before != report.pivots + report.channels + report.rest_vectors {
            report.items += 1;
            report.folded += usize::from(changed.folded);
        }
    }
    Ok(report)
}

/// Save the selected original items' supported transform changes to an
/// unused sibling path. Re-read the candidate and recheck every input
/// immediately before no-overwrite publication. The scene is never mutated.
pub fn save_layout_copy(scene: &Scene, source: &Path, destination: &Path) -> Result<CopyReport> {
    save(scene, source, destination, false)
}

/// Transfer selected FK and setup channels or object morph strengths to
/// an unused LWSC 8 sibling, without applying ordinary object transforms.
pub fn save_rig_copy(scene: &Scene, source: &Path, destination: &Path) -> Result<CopyReport> {
    save(scene, source, destination, true)
}

fn save(scene: &Scene, source: &Path, destination: &Path, rig_only: bool) -> Result<CopyReport> {
    let selected = scene.selected_items();
    if selected.is_empty() {
        return Err(OWNER.into());
    }
    let source = disk::path(source, "lws")?;
    let target = disk::path(destination, "lws")?;
    if source.parent() != target.parent() || source == target {
        return Err("Choose a different .lws sibling beside the original shot".into());
    }
    scene.validate()?;
    let mut batch = disk::Batch::default();
    let raw = batch.read(&source)?;
    let shot = read_layout_2025(&raw, &source)?;
    let (edited, report) = stage_selected(&shot, scene, &selected, rig_only)?;
    if report.items == 0 {
        return Ok(report);
    }
    let checked = read_layout_2025(&edited, &target)?;
    verify_selected(&shot, &checked, scene, &selected, rig_only)?;
    for (path, expected) in shot.dependencies {
        batch.watch(&path, expected)?;
    }
    drop(checked);
    batch.add(target, edited)?;
    batch.publish()?;
    Ok(report)
}

fn verify_selected(
    shot: &LayoutShot<'_>,
    checked: &LayoutShot<'_>,
    scene: &Scene,
    selected: &[u64],
    rig_only: bool,
) -> Result<()> {
    if checked.items != shot.items || checked.dependencies != shot.dependencies {
        return Err(STALE.into());
    }
    // A changed goal can invalidate the proof that a heading-only chain
    // stays planar, even when its edited keys round-trip individually.
    if checked.scene.animation.rig.pieces != shot.scene.animation.rig.pieces {
        return Err("This edit would change how a Layout controller is reconstructed. Keep the goal in its supported space".into());
    }
    let axes = Axes::new(io_options().file_to_scene());
    for &id in selected {
        let actual = Motion::new(&checked.scene, id)?;
        let wanted = Motion::new(scene, id)?;
        let layout = owner(actual.item).ok_or(OWNER)?.layout;
        let slots = checked.slots.get(&layout).ok_or(STALE)?;
        actual.same_basis(&wanted)?;
        if rig_only {
            if !actual.item.is_joint() {
                rig::verify_morph(&actual, &wanted, slots)?;
                continue;
            }
            rig::verify_bind(&actual, &wanted, &axes)?;
        }
        if actual.pivot != wanted.pivot {
            return Err("The staged Layout pivot did not round-trip".into());
        }
        for src in 0..9 {
            patch::verify(
                &actual.channel(&axes, src)?,
                wanted.channel(&axes, src)?,
                slots.tails.get(&src).copied(),
            )?;
        }
    }
    Ok(())
}
