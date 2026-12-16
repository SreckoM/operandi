//! Rig transfer edits owned controls in their original source slots. Never
//! synthesise a skeleton, change a graph or update a referenced object here.
use super::super::morph::Control;
use super::{Axes, LayoutShot, Motion, OWNER, STALE, Slots, Values, owner, patch};
use crate::animation::{self, ChannelKey, TRANSFORM_CHANNELS};
use crate::{Item, Result, Scene};
use glam::DVec3;
use std::collections::BTreeSet;

#[cfg(test)]
mod tests;

const DIFFERENT: &str = "A source mesh, map or deformer changed. Keep those intact for a rig copy";
const BIND: &str = "The original joint setup channels are required for a rig copy";
const MORPH: &str = "Select an original joint or a mesh with a supported morph";

fn owned<'a>(shot: &LayoutShot<'_>, scene: &'a Scene, id: u64, revision: &str) -> Result<&'a Item> {
    let item = scene.item(id).ok_or(STALE)?;
    let tag = owner(item).ok_or(OWNER)?;
    let original = shot.scene.item(id).and_then(owner).ok_or(STALE)?;
    if shot.items.get(&tag.layout) != Some(&id)
        || tag.layout != original.layout
        || tag.up != original.up
        || tag.revision != revision
    {
        return Err(STALE.into());
    }
    Ok(item)
}

fn verify_mesh(shot: &LayoutShot<'_>, scene: &Scene, layout: u32, revision: &str) -> Result<()> {
    let id = *shot.items.get(&layout).ok_or(STALE)?;
    let source = shot.scene.item(id).ok_or(STALE)?;
    let candidate = owned(shot, scene, id, revision)?;
    if source.is_mesh() != candidate.is_mesh()
        || source.parent != candidate.parent
        || source.mesh != candidate.mesh
    {
        return Err(DIFFERENT.into());
    }
    let mut stack = candidate.mesh_stack.clone();
    if shot.slots[&layout].morph.is_some() {
        // Only Strength on the expected row is allowed to change.
        let (row, from) = source
            .mesh_stack
            .as_ref()
            .and_then(|s| {
                s.ops
                    .iter()
                    .enumerate()
                    .find(|(_, op)| op.kind.is_morph_influence())
            })
            .ok_or(DIFFERENT)?;
        let op = stack
            .as_mut()
            .and_then(|s| s.ops.get_mut(row))
            .ok_or(DIFFERENT)?;
        if !op.kind.is_morph_influence() {
            return Err(DIFFERENT.into());
        }
        let mut values = serde_json::Map::new();
        values.insert("strength".into(), from.kind.values()["strength"].clone());
        op.kind = op.kind.with_values(&values)?;
    }
    if source.mesh_stack != stack {
        return Err(DIFFERENT.into());
    }
    Ok(())
}

pub(super) fn validate(shot: &LayoutShot<'_>, scene: &Scene, selected: &[u64]) -> Result<()> {
    let Some(&id) = selected.first() else {
        return Ok(());
    };
    let source = shot.scene.item(id).and_then(owner).ok_or(STALE)?;
    validate_revision(shot, scene, selected, &source.revision)
}

// Ordinary copies require the exact source revision. A reviewed revision
// also verifies the immutable shot records before comparing local members
// with the ID and revision from their original import.
pub(super) fn validate_revision(
    shot: &LayoutShot<'_>,
    scene: &Scene,
    selected: &[u64],
    revision: &str,
) -> Result<()> {
    let mut groups = BTreeSet::new();
    let mut meshes = BTreeSet::new();
    for &id in selected {
        let item = owned(shot, scene, id, revision)?;
        let layout = owner(item).ok_or(OWNER)?.layout;
        let slots = &shot.slots[&layout];
        if let Some(body) = slots.rig_owner {
            if slots.driven {
                return Err(
                    "This chain uses IK or controllers. Keep its motion and bind pose in Layout"
                        .into(),
                );
            }
            groups.insert(body);
            meshes.insert(body);
        } else if let Some(control) = &slots.morph {
            meshes.insert(layout);
            if let Control::Target { target, .. } = control {
                meshes.insert(*target);
            }
        } else {
            return Err(MORPH.into());
        }
    }
    for key in meshes {
        verify_mesh(shot, scene, key, revision)?;
    }
    for (&layout, slots) in &shot.slots {
        if slots.rig_owner.is_some_and(|body| groups.contains(&body)) {
            let id = shot.items[&layout];
            owned(shot, scene, id, revision)?;
            let original = Motion::new(&shot.scene, id)?;
            let changed = Motion::new(scene, id)?;
            original.same_basis(&changed)?;
            if changed.pivot != DVec3::ZERO || changed.folded {
                return Err("A joint pivot changed. Keep the original bone axes".into());
            }
        }
    }
    Ok(())
}

pub(super) fn rest(m: &Motion<'_>, axes: &Axes) -> Result<[DVec3; 3]> {
    let mut out = [DVec3::ZERO; 3];
    for src in 0..9 {
        let (dst, sign) = axes.channel(src);
        let key = ChannelKey::new(m.item.id, TRANSFORM_CHANNELS[dst]);
        let c = m.scene.animation.channels.get(&key).ok_or(BIND)?;
        let value = c.rest * sign;
        out[src / 3][src % 3] = if (3..6).contains(&src) {
            value.to_degrees()
        } else {
            value
        };
    }
    Ok(out)
}

pub(super) fn bind(
    bytes: &mut patch::Lines<'_>,
    slots: &Slots,
    axes: &Axes,
    original: &Motion<'_>,
    changed: &Motion<'_>,
) -> Result<usize> {
    let a = rest(original, axes)?;
    let b = rest(changed, axes)?;
    if a[2] != b[2] {
        return Err("The source has no per-axis rest scale. Keep unit setup scale".into());
    }
    let mut count = 0;
    for (i, line) in slots.bind.iter().enumerate() {
        if a[i] != b[i] {
            // The validated rest rows are triples, as are PivotPosition rows.
            bytes.pivot(line.ok_or(BIND)?, b[i])?;
            count += 1;
        }
    }
    Ok(count)
}

pub(super) fn verify_bind(actual: &Motion<'_>, wanted: &Motion<'_>, axes: &Axes) -> Result<()> {
    // Account for a radians to degrees round trip at double precision.
    const EPS: f64 = 1e-11;
    if rest(actual, axes)?
        .into_iter()
        .zip(rest(wanted, axes)?)
        .any(|(a, b)| !a.abs_diff_eq(b, EPS))
    {
        return Err("The staged bone setup did not round-trip".into());
    }
    Ok(())
}

pub(super) fn strength(m: &Motion<'_>) -> Result<(f64, Values)> {
    let op = m
        .item
        .mesh_stack
        .as_ref()
        .and_then(|s| s.ops.iter().find(|op| op.kind.is_morph_influence()))
        .ok_or(MORPH)?;
    let key = ChannelKey::new(m.item.id, &format!("op{}.strength", op.id));
    if animation::is_pending(m.scene, &key) {
        return Err("Apply or discard the pending morph amount edit first".into());
    }
    if let Some(c) = m
        .scene
        .animation
        .channels
        .get(&key)
        .filter(|c| !c.curve.is_empty())
    {
        return Ok((c.rest, Values::Animated(c.curve.clone())));
    }
    let v = animation::read(m.scene, &key).ok_or(MORPH)?;
    Ok((v, Values::Fixed(v)))
}

pub(super) fn morph(
    bytes: &mut patch::Lines<'_>,
    slots: &Slots,
    original: &Motion<'_>,
    changed: &Motion<'_>,
) -> Result<bool> {
    let line = match slots.morph.as_ref().ok_or(MORPH)? {
        Control::Target { line, .. } => Some(*line),
        Control::Named { .. } => None,
    };
    let (base, mut before) = strength(original)?;
    let (rest, mut after) = strength(changed)?;
    if base != rest {
        bytes.morph(
            line.ok_or("Morph Mixer has no separate setup amount")?,
            rest,
        )?;
    }
    if before == after {
        return Ok(base != rest);
    }
    match (&mut before, &mut after) {
        (Values::Fixed(_), Values::Fixed(_)) => {}
        (Values::Fixed(_), Values::Animated(curve)) => {
            bytes.start_morph_curve(line.ok_or(MORPH)?, curve)?
        }
        (Values::Animated(a), Values::Animated(b)) => {
            let span = slots.morph_span.clone().ok_or(MORPH)?;
            if let Some(edges) = slots.morph_edges {
                edges.remove(a)?;
                edges.remove(b)?;
            }
            bytes.require_uniform_shape(span.clone())?;
            bytes.change(span, &before, &after)?;
        }
        _ => return Err("Keep the saved Layout morph channel and its last key".into()),
    }
    Ok(true)
}

pub(super) fn verify_morph(actual: &Motion<'_>, wanted: &Motion<'_>, slots: &Slots) -> Result<()> {
    let (base, actual) = strength(actual)?;
    let (rest, wanted) = strength(wanted)?;
    if base != rest {
        return Err("The staged morph setup did not round-trip".into());
    }
    patch::verify(&actual, wanted, slots.morph_edges)
}
