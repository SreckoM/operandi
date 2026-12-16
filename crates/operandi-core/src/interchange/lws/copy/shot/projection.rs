//! A stream of whole native channels, applied to a private copy in either
//! direction. Posing the complete scene would discard unrelated pending edits.
use super::*;
use crate::animation;

impl Tracks {
    pub(super) fn project(
        self,
        source: &Scene,
        dest: &mut Scene,
        id: u64,
        chosen: [bool; 3],
    ) -> Result<()> {
        if chosen[TRANSFORMS] {
            if let Some(pivot) = source.animation.rig.pivots.get(&id) {
                dest.animation.rig.pivots.insert(id, *pivot);
            } else {
                dest.animation.rig.pivots.remove(&id);
            }
        }
        let axes = Axes::new(io_options().file_to_scene());
        for axis in 0..9 {
            let channel = self.channel(axis);
            let key = ChannelKey::new(id, TRANSFORM_CHANNELS[axes.channel(axis).0]);
            copy_value(
                source,
                dest,
                &key,
                chosen[channel],
                self.joint && chosen[RIG],
            )?;
        }
        if self.morph && (chosen[RIG] || chosen[ANIMATION]) {
            let op = source
                .item(id)
                .and_then(|item| item.mesh_stack.as_ref())
                .and_then(|stack| stack.ops.iter().find(|op| op.kind.is_morph_influence()))
                .ok_or(STALE)?;
            let key = ChannelKey::new(id, &format!("op{}.strength", op.id));
            copy_value(source, dest, &key, chosen[self.channel(9)], chosen[RIG])?;
        }
        Ok(())
    }
}

fn copy_value(
    source: &Scene,
    dest: &mut Scene,
    key: &ChannelKey,
    pose: bool,
    setup: bool,
) -> Result<()> {
    if !pose && !setup {
        return Ok(());
    }
    let authored = source.animation.channels.get(key);
    if setup && let Some(c) = authored {
        dest.animation.channels.get_mut(key).ok_or(STALE)?.rest = c.rest;
    }
    if !pose {
        return Ok(());
    }
    let value = if let Some(c) = authored {
        if let Some(to) = dest.animation.channels.get_mut(key) {
            to.curve = c.curve.clone();
        } else if !c.curve.is_empty() {
            return Err(STALE.into());
        }
        if c.curve.is_empty() {
            animation::read(source, key).ok_or(STALE)?
        } else {
            c.curve.value_at(dest.time.current)
        }
    } else {
        animation::read(source, key).ok_or(STALE)?
    };
    animation::write(dest, key, value)
}

// Always begin with the exact reviewed source. Patch only requested slots,
// preserving the candidate's native IDs, unrelated items and opaque bytes.
// Rig edits and ordinary motion share one set of original line numbers.
pub(super) fn stage(
    shot: &LayoutShot<'_>,
    candidate: &Scene,
    id: u64,
    target: &Path,
    tracks: Tracks,
) -> Result<(Vec<u8>, State)> {
    let mut bytes = patch::Lines::new(shot.source);
    let ordinary = !tracks.joint;
    let rig = tracks.joint || tracks.morph;
    if ordinary {
        patch_selected(&mut bytes, shot, candidate, &[id], false)?;
    }
    if rig {
        patch_selected(&mut bytes, shot, candidate, &[id], true)?;
    }
    let bytes = bytes.finish();
    let checked = read_layout_2025(&bytes, target)?;
    if ordinary {
        verify_selected(shot, &checked, candidate, &[id], false)?;
    }
    if rig {
        verify_selected(shot, &checked, candidate, &[id], true)?;
    }
    same_skins(shot, &checked.scene)?;
    let remote = State::remote(&checked, id)?;
    Ok((bytes, remote))
}

// A motion edit can also change whether a skin can be reconstructed.
pub(super) fn same_skins(shot: &LayoutShot<'_>, scene: &Scene) -> Result<()> {
    for &member in shot.items.values() {
        let a = shot.scene.item(member).ok_or(STALE)?;
        let b = scene.item(member).ok_or(STALE)?;
        let skin = |item: &Item| {
            item.mesh_stack.as_ref().is_some_and(|stack| {
                stack
                    .ops
                    .iter()
                    .any(|op| op.kind.type_id() == crate::skin::SKIN_OP)
            })
        };
        if skin(a) != skin(b) {
            return Err("This edit would change the reconstructed skin".into());
        }
    }
    Ok(())
}

// The two scenes may each satisfy an IK constraint while the combined
// pose does not. Test every affected owner's and target's native motion
// together against the original controller parser, entirely in memory.
pub(super) fn verify_drivers(
    shot: &LayoutShot<'_>,
    scene: &Scene,
    selected: u64,
    path: &Path,
) -> Result<()> {
    let mut drivers = std::collections::BTreeSet::new();
    for piece in &shot.scene.animation.rig.pieces {
        let owner = shot
            .scene
            .item(piece.item)
            .and_then(|i| i.parent)
            .ok_or(STALE)?;
        if owner == selected || piece.targets.contains(&selected) {
            drivers.insert(owner);
            drivers.extend(piece.targets.iter().copied());
        }
    }
    if drivers.is_empty() {
        return Ok(());
    }
    let axes = Axes::new(io_options().file_to_scene());
    let mut candidate = shot.scene.clone();
    for &id in &drivers {
        let from = Motion::new(scene, id)?;
        let to = Motion::new(&shot.scene, id)?;
        from.same_basis(&to)?;
        let remote = State::remote(shot, id)?;
        let slots = shot.slots.get(&remote.origin.layout).ok_or(STALE)?;
        let local = ValuesAt::read(&from, slots, &axes)?;
        remote.check_tracks(local.tracks)?;
        remote.tracks.guard_motion(&to, &from, slots, &axes)?;
        let mut tracks = remote.tracks;
        tracks.morph = false;
        tracks.project(scene, &mut candidate, id, [true, false, true])?;
    }
    let drivers: Vec<_> = drivers.into_iter().collect();
    let (data, _) = stage_selected(shot, &candidate, &drivers, false)?;
    let checked = read_layout_2025(&data, path)?;
    verify_selected(shot, &checked, &candidate, &drivers, false)?;
    same_skins(shot, &checked.scene)
}
