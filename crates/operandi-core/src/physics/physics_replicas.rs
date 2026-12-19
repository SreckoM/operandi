//! The Dynamic Replicator (physics stage 5, core side): an Instancer made
//! Dynamic or Collider (`can_be_body`) simulates every copy as a body of
//! its own (physics_replica_adapter.rs), and **Freeze Simulation** writes
//! where the copies are now back into its Point Source, so a settled pile
//! stays when the simulation is gone.
//!
//! Names and the freeze rules are *provisional* (PHYS-Q14).
use std::collections::HashMap;

use glam::DMat4;

use crate::replicator::{self, ROTATION_MAP, SCALE_MAP};
use crate::scene::Transform;
use crate::{Editor, Mesh, Result, Scene};

/// A point keeps no Scale map entry closer than this to 1.
const SCALE_EPSILON: f64 = 1.0e-9;

/// Instancer `rep`'s Point Source with every simulated copy's point moved
/// and turned to where the copy is in `scene` (its shown, simulated
/// state): (cloud item, new mesh, points moved). Each point becomes
/// cloud⁻¹ × copy × offset⁻¹, so the copy lands where it is now with the
/// Instancer's own randoms unchanged.
pub fn frozen_cloud(scene: &Scene, rep: u64) -> Result<(u64, Mesh, usize)> {
    let item = scene.item(rep).ok_or("The Instancer is gone")?;
    let r = item
        .replicator
        .as_deref()
        .ok_or("Select an Instancer whose copies are simulated")?;
    let cloud = scene
        .item(r.point_source)
        .filter(|c| c.is_mesh() && !c.is_particles())
        .ok_or("The Instancer's Point Source isn't a mesh it can write to")?;
    if cloud.mesh_stack.is_some() {
        return Err("The Point Source is made by a Mesh Stack; freeze needs plain points".into());
    }
    let cloud_world = crate::replica_carry::points_world(scene, rep, scene.world_matrix(cloud.id)?);
    let unplace = cloud_world.inverse();
    if !unplace.is_finite() {
        return Err("The Point Source's scale is zero".into());
    }
    let index: HashMap<u64, usize> = replicator::point_ids(&cloud.mesh)
        .into_iter()
        .enumerate()
        .map(|(v, id)| (id, v))
        .collect();
    let mut mesh = Mesh::clone(&cloud.mesh);
    let order = Transform::default();
    let mut moved = 0;
    for copy in replicator::copies(scene, rep, false) {
        if copy.id > replicator::MAX_REPLICA_ID
            || scene
                .physics_poses
                .get(replicator::copy_id(rep, copy.id as usize))
                .is_none()
        {
            continue;
        }
        let Some(&v) = index.get(&copy.id) else {
            continue;
        };
        let point: DMat4 = unplace * copy.world * copy.offset.inverse();
        let (scale, turn, at) = point.to_scale_rotation_translation();
        if !point.is_finite() || !turn.is_finite() {
            continue;
        }
        mesh.vertices[v] = at;
        let maps = &mut mesh.attributes.typed_maps;
        let angles = order.angles_for(turn.normalize()).to_array().to_vec();
        maps.entry(ROTATION_MAP.into())
            .or_insert_with(|| crate::physics_particles::vector_map(std::iter::empty()))
            .points
            .insert(v as u32, angles);
        let scaled = (scale - glam::DVec3::ONE).abs().max_element() > SCALE_EPSILON;
        if scaled || maps.contains_key(SCALE_MAP) {
            maps.entry(SCALE_MAP.into())
                .or_insert_with(|| crate::physics_particles::vector_map(std::iter::empty()))
                .points
                .insert(v as u32, scale.to_array().to_vec());
        }
        moved += 1;
    }
    if moved == 0 {
        return Err(
            "None of the Instancer's copies is simulated at this frame: play or simulate first"
                .into(),
        );
    }
    Ok((cloud.id, mesh, moved))
}

impl Editor {
    /// Freeze Simulation on Instancers `items` (the selected ones when
    /// empty): their Point Sources take the copies' simulated places and
    /// the Instancers stop being physics bodies, so the copies stay where
    /// they are. One undo step.
    pub(crate) fn physics_freeze_replicas(&mut self, items: &[u64]) -> Result<()> {
        let items: Vec<u64> = items
            .iter()
            .copied()
            .filter(|&id| {
                self.scene
                    .item(id)
                    .is_some_and(|i| i.replicator.is_some() && i.physics_body().is_some())
            })
            .collect();
        if items.is_empty() {
            return Err("Select an Instancer that is a physics body".into());
        }
        // Two Instancers on one Point Source would each write all of its
        // points, and the last would win: freeze them one at a time.
        let mut clouds = std::collections::HashSet::new();
        for &id in &items {
            let cloud = self.scene.item(id).and_then(|i| i.replicator.as_deref());
            if let Some(r) = cloud
                && !clouds.insert(r.point_source)
            {
                return Err(
                    "Two of the selected Instancers share a Point Source: freeze one at a time"
                        .into(),
                );
            }
        }
        let simulated = self.physics_simulated_now(|s| !s.physics_poses.is_empty())?;
        let mut frozen = Vec::new();
        for &id in &items {
            frozen.push((id, frozen_cloud(&simulated, id)?));
        }
        drop(simulated);
        let before = self.scene.clone();
        for (rep, (cloud, mesh, _)) in frozen {
            if let Some(c) = self.scene.item_mut(cloud) {
                c.mesh = mesh.into();
            }
            if let Some(r) = self.scene.item_mut(rep) {
                r.common.physics = None;
            }
        }
        // The copies are where the points say now: nothing more to show.
        self.scene.physics_poses = Default::default();
        self.record("Freeze Simulation".into(), before);
        Ok(())
    }
}
