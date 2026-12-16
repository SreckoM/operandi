//! A signed axis permutation instead of decomposing a scaled matrix.
//! This keeps authored turns, negative scales and even zero-scale keys.
use super::{Entry, to_lw};
use crate::animation::{AnimChannel, ChannelKey, TRANSFORM_CHANNELS};
use crate::{Result, RotationOrder, Scene, Transform};
use glam::{DMat3, DVec3};
use std::collections::{BTreeMap, BTreeSet};

pub(super) struct Axes {
    to_scene: DMat3,
    order: RotationOrder,
}

impl Axes {
    pub(super) fn new(turn: DMat3) -> Self {
        let to_scene = DMat3::from_mat4(to_lw(turn.transpose())).transpose();
        let axes = [2, 0, 1].map(|i| to_scene.col(i).abs().max_position());
        let order = RotationOrder::ALL
            .into_iter()
            .find(|o| o.axes() == axes)
            .expect("File I/O axes are a permutation of XYZ");
        Self { to_scene, order }
    }

    // Heading, pitch and bank are rotations about Y, X and Z. A reflection
    // reverses the positive sense of a rotation. Scale is unsigned by the
    // change of basis, regardless of the authored value's sign.
    pub(super) fn channel(&self, src: usize) -> (usize, f64) {
        let i = match src {
            3 => 1,
            4 => 0,
            _ => src % 3,
        };
        let col = self.to_scene.col(i);
        let j = col.abs().max_position();
        let sign = match src {
            0..=2 => col[j],
            3..=5 => -col[j],
            _ => 1.,
        };
        (src / 3 * 3 + j, sign)
    }

    pub(super) fn direct(&self, t: &Transform, pivot: DVec3) -> Option<(DVec3, DVec3, DVec3)> {
        if t.shear != DVec3::ZERO || t.rotation_order() != self.order {
            return None;
        }
        let values = [t.translation + pivot, t.rotation, t.scale];
        let mut out = [DVec3::ZERO; 3];
        for src in 0..9 {
            let (dest, sign) = self.channel(src);
            out[src / 3][src % 3] = values[dest / 3][dest % 3] * sign;
        }
        Some((out[0], out[1], out[2]))
    }

    // In measured LWSC 8 object space, Layout composes column vectors as
    // Position + PivotHPB(degrees) * MotionHPB(radians) * Scale * (p - pivot).
    // A native pivot instead conjugates the rotation and scale. Put the
    // preceding turn in the static rotation so scale stays on the right.
    fn source_turn(&self, entry: &Entry) -> Result<Option<glam::DQuat>> {
        let Some(raw) = entry.slots.pivot_rotation.filter(|p| *p != DVec3::ZERO) else {
            return Ok(None);
        };
        if !entry.has_order {
            return Err("A rotated Layout pivot needs an explicit RotationOrder 3".into());
        }
        if (3..6).any(|src| entry.curves.contains_key(&src)) {
            return Err(
                "Animated rotation with a rotated Layout pivot needs conversion first".into(),
            );
        }
        let mut t = Transform::default();
        t.set_rotation_order(self.order);
        for src in 3..6 {
            let (dest, sign) = self.channel(src);
            t.rotation[dest % 3] = raw[src - 3].to_radians() * sign;
        }
        Ok(Some(t.rotation_quat()))
    }

    fn place(
        &self,
        scene: &mut Scene,
        id: u64,
        e: &mut Entry,
        layer_pivot: DVec3,
        notes: &mut BTreeSet<String>,
    ) -> Result<()> {
        let turn = self.source_turn(e)?;
        let pivot = e.pivot.map(|p| self.to_scene * p).unwrap_or(layer_pivot);
        // LW stores the pivot's location as Position. Operandi stores the
        // item's translation, then applies T(pivot) R S T(-pivot).
        if pivot != DVec3::ZERO {
            scene.animation.rig.pivots.insert(
                id,
                crate::rig::Pivot {
                    position: pivot,
                    ..Default::default()
                },
            );
        }
        let mut values = [DVec3::ZERO, DVec3::ZERO, DVec3::ONE];
        for (src, channel) in e.channels.iter().enumerate() {
            let (dest, sign) = self.channel(src);
            let offset = if dest < 3 { pivot[dest] } else { 0. };
            let value = channel.unwrap_or(if src < 6 { 0. } else { 1. }) * sign - offset;
            if !value.is_finite() {
                return Err("LightWave transform is out of range".into());
            }
            values[dest / 3][dest % 3] = value;
            if let Some(mut curve) = e.curves.remove(&src) {
                for key in &mut curve.keys {
                    key.value = key.value * sign - offset;
                    key.manual_in *= sign;
                    key.manual_out *= sign;
                    if !key.value.is_finite() {
                        return Err("LightWave pivoted key is out of range".into());
                    }
                }
                if let Some(edges) = super::reset::Edges::install(&mut curve, offset, notes)? {
                    e.slots.resets.insert(src, edges);
                }
                scene.animation.channels.insert(
                    ChannelKey::new(id, TRANSFORM_CHANNELS[dest]),
                    AnimChannel { curve, rest: value },
                );
            }
        }
        let item = scene.item_mut(id).ok_or("Missing LightWave item")?;
        item.transform.set_rotation_order(self.order);
        item.transform.translation = values[0];
        item.transform.rotation = values[1];
        item.transform.scale = values[2];
        if let Some(turn) = turn {
            let combined = turn * item.transform.rotation_quat();
            item.transform.rotation = item.transform.angles_for(combined);
            let before = DMat3::from_quat(combined);
            let after = DMat3::from_quat(item.transform.rotation_quat());
            if !before.is_finite() || !after.abs_diff_eq(before, 1e-10) {
                return Err("Cannot preserve the rotated Layout pivot in native angles".into());
            }
            notes.insert("Layout pivot orientation combined with static item rotation. Keep the rotation unchanged for scene copies".into());
        }
        if e.hidden {
            item.visible = false;
        }
        Ok(())
    }
}

pub(super) fn place_items(
    scene: &mut Scene,
    entries: &mut [Entry],
    placed_entries: &[(u64, usize, DVec3)],
    made: &BTreeMap<u32, u64>,
    turn: DMat3,
    notes: &mut BTreeSet<String>,
) -> Result<()> {
    let axes = Axes::new(turn);
    for &(id, index, layer_pivot) in placed_entries {
        let entry = &mut entries[index];
        let parent = entry
            .parent
            .map(|p| {
                made.get(&p)
                    .copied()
                    .ok_or_else(|| format!("Could not load LightWave parent {p:08X}"))
            })
            .transpose()?;
        axes.place(scene, id, entry, layer_pivot, notes)?;
        super::properties::install(scene, id, entry, notes)?;
        scene.item_mut(id).ok_or("Missing LightWave item")?.parent = parent;
    }
    Ok(())
}

/// Convert Operandi's known rig pivot conjugation to ordinary channels,
/// keeping the pivot point. A source Layout pivot turn is handled
/// separately by Axes::source_turn.
pub(super) fn fold_pivot(
    scene: &Scene,
    item: &crate::Item,
    pivot: crate::rig::Pivot,
) -> Result<Transform> {
    if TRANSFORM_CHANNELS[3..].iter().any(|name| {
        scene
            .animation
            .channels
            .contains_key(&ChannelKey::new(item.id, name))
    }) {
        return Err("Rotated pivots with animated rotation or scale need baking first".into());
    }
    let p = pivot.rotation;
    let basis = glam::DQuat::from_euler(glam::EulerRot::XYZ, p.x, p.y, p.z);
    let turn = DMat3::from_quat(basis);
    let t = &item.transform;
    let scaled = turn * DMat3::from_diagonal(t.scale) * turn.transpose();
    let mut folded = t.clone();
    folded.scale = DVec3::new(scaled.x_axis.x, scaled.y_axis.y, scaled.z_axis.z);
    let rotation = basis * t.rotation_quat() * basis.inverse();
    folded.rotation = t.angles_for(rotation);
    let plain = crate::rig::Pivot {
        rotation: DVec3::ZERO,
        ..pivot
    };
    // A rotated nonuniform scale can introduce shear. Compare the entire
    // matrix with the original, allowing only f64 roundoff.
    const PLACEMENT_EPS: f64 = 1e-10;
    if !plain
        .apply(folded.matrix())
        .abs_diff_eq(scene.local_matrix(item), PLACEMENT_EPS)
    {
        return Err("The pivot introduces shear that Layout motion cannot represent".into());
    }
    Ok(folded)
}
