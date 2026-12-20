//! Motion blur's samples (CP-21..CP-28, operandi-core motion_blur.rs): the
//! scene's meshes rendered at several times across the open shutter are
//! matched to the render's own meshes, and each mesh keeps its places (and,
//! with Deformation Blur, its points) at the samples its Steps ask for.
//! Cycles then blurs between them.
//!
//! Every item's sample times are a subset of the finest one's, as in
//! Cycles' Blender add-on (`2^steps + 1` evenly spaced samples, so 3 lie
//! on 5, 5 on 9 and so on): the scene is evaluated once per time.
use crate::{CameraMotion, MeshMotion, RenderMesh, View};
use operandi_core::Scene;
use operandi_core::motion_blur::{CAMERA_SAMPLES, ItemMotion, MotionBlur};
use std::collections::HashMap;

/// How many times the scene is sampled across the shutter: enough for the
/// item with the most steps, and at least the camera's own.
pub fn sample_count(scene: &Scene) -> u32 {
    scene
        .items
        .iter()
        .filter_map(|i| i.common.motion.as_deref())
        .map(ItemMotion::samples)
        .fold(CAMERA_SAMPLES, u32::max)
}

/// The indices of `count` samples spread evenly over `all` samples (both
/// odd; `count` divides into `all`'s spacing).
pub fn spread(count: u32, all: u32) -> Vec<usize> {
    if count < 2 || all < 2 {
        return vec![(all / 2) as usize];
    }
    let stride = ((all - 1) / (count - 1)).max(1) as usize;
    (0..count as usize).map(|k| k * stride).collect()
}

/// The render camera's shutter with the camera at its samples (`views`,
/// one per scene sample).
pub fn camera_motion(blur: &MotionBlur, views: &[View]) -> CameraMotion {
    let picked = spread(CAMERA_SAMPLES, views.len() as u32);
    let mut views: Vec<View> = picked
        .into_iter()
        .filter_map(|k| views.get(k).copied())
        .collect();
    // A camera that stays put needs no samples of its own.
    if views.windows(2).all(|w| w[0] == w[1]) {
        views.clear();
    }
    CameraMotion {
        shutter: blur.shutter as f32,
        position: blur.position.cycles_code(),
        rolling: blur.rolling == operandi_core::motion_blur::RollingShutter::TopToBottom,
        rolling_duration: blur.rolling_duration as f32,
        views,
    }
}

/// A mesh's place in its list: its item and which of that item's meshes
/// it is (an item makes one mesh per surface, in a fixed order).
fn keys(meshes: &[RenderMesh]) -> Vec<(u64, usize)> {
    let mut seen: HashMap<u64, usize> = HashMap::new();
    meshes
        .iter()
        .map(|m| {
            let n = seen.entry(m.item_id).or_default();
            *n += 1;
            (m.item_id, *n - 1)
        })
        .collect()
}

const IDENTITY: [f32; 12] = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];

/// Gives each of `meshes` (the render's own) its motion from `samples`
/// (the same scene's meshes at each sample time, shutter open to close).
/// `motion_of` is an item's own rows. A mesh missing from a sample, or
/// one that neither moves nor changes shape, keeps no motion.
pub fn attach(
    meshes: &mut [RenderMesh],
    samples: &[Vec<RenderMesh>],
    motion_of: impl Fn(u64) -> ItemMotion,
) {
    let all = samples.len() as u32;
    if all < 2 {
        return;
    }
    let found: Vec<HashMap<(u64, usize), &RenderMesh>> = samples
        .iter()
        .map(|list| keys(list).into_iter().zip(list).collect())
        .collect();
    for (key, mesh) in keys(meshes).into_iter().zip(meshes.iter_mut()) {
        let own = motion_of(key.0);
        let picked: Option<Vec<&RenderMesh>> = spread(own.samples().min(all), all)
            .into_iter()
            .map(|k| found[k].get(&key).copied())
            .collect();
        if let Some(picked) = picked {
            mesh.motion = motion_from(mesh, &picked, own.deformation);
        }
    }
}

/// `mesh`'s motion through the meshes `picked` at its samples.
fn motion_from(mesh: &RenderMesh, picked: &[&RenderMesh], deformation: bool) -> MeshMotion {
    let transforms: Vec<[f32; 12]> = picked
        .iter()
        .map(|m| m.transform.unwrap_or(IDENTITY))
        .collect();
    let moves = transforms.windows(2).any(|w| w[0] != w[1]);
    let same_points = picked
        .iter()
        .all(|m| m.positions.len() == mesh.positions.len());
    let reshapes = same_points && picked.windows(2).any(|w| w[0].positions != w[1].positions);
    MeshMotion {
        transforms: if moves { transforms } else { Vec::new() },
        positions: if deformation && reshapes {
            picked.iter().map(|m| m.positions.clone()).collect()
        } else {
            Vec::new()
        },
    }
}

/// Cycles' sample counts must match between a mesh's places and points:
/// the count both use (0 = no motion).
pub fn steps_of(motion: &MeshMotion) -> usize {
    motion.transforms.len().max(motion.positions.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mesh(item: u64, x: f32, points: Vec<[f32; 3]>) -> RenderMesh {
        let mut t = IDENTITY;
        t[3] = x;
        RenderMesh {
            item_id: item,
            positions: points,
            transform: Some(t),
            ..Default::default()
        }
    }

    #[test]
    fn spread_nests_coarser_samples() {
        assert_eq!(spread(3, 3), vec![0, 1, 2]);
        assert_eq!(spread(3, 9), vec![0, 4, 8]);
        assert_eq!(spread(5, 9), vec![0, 2, 4, 6, 8]);
    }

    #[test]
    fn moving_and_still_meshes() {
        let p = vec![[0.0; 3]];
        let mut meshes = vec![mesh(1, 0.0, p.clone()), mesh(2, 0.0, p.clone())];
        let samples: Vec<Vec<RenderMesh>> = (0..3)
            .map(|k| {
                vec![
                    mesh(1, k as f32, p.clone()),
                    mesh(2, 0.0, vec![[k as f32, 0.0, 0.0]]),
                ]
            })
            .collect();
        attach(&mut meshes, &samples, |_| ItemMotion::default());
        assert_eq!(meshes[0].motion.transforms.len(), 3);
        assert_eq!(meshes[0].motion.transforms[2][3], 2.0);
        assert!(meshes[0].motion.positions.is_empty());
        // Still in place but changing shape: points only.
        assert!(meshes[1].motion.transforms.is_empty());
        assert_eq!(meshes[1].motion.positions.len(), 3);
        // Deformation Blur off: nothing.
        let mut again = vec![mesh(2, 0.0, p.clone())];
        attach(&mut again, &samples, |_| ItemMotion {
            deformation: false,
            ..Default::default()
        });
        assert_eq!(steps_of(&again[0].motion), 0);
    }

    #[test]
    fn a_mesh_missing_from_a_sample_keeps_no_motion() {
        let p = vec![[0.0; 3]];
        let mut meshes = vec![mesh(1, 0.0, p.clone())];
        let samples = vec![vec![mesh(1, 0.0, p.clone())], vec![], vec![mesh(1, 2.0, p)]];
        attach(&mut meshes, &samples, |_| ItemMotion::default());
        assert_eq!(steps_of(&meshes[0].motion), 0);
    }

    #[test]
    fn more_steps_take_more_samples() {
        let p = vec![[0.0; 3]];
        let mut meshes = vec![mesh(1, 0.0, p.clone())];
        let samples: Vec<Vec<RenderMesh>> =
            (0..5).map(|k| vec![mesh(1, k as f32, p.clone())]).collect();
        attach(&mut meshes, &samples, |_| ItemMotion {
            steps: 2,
            ..Default::default()
        });
        assert_eq!(meshes[0].motion.transforms.len(), 5);
        attach(&mut meshes, &samples, |_| ItemMotion::default());
        assert_eq!(meshes[0].motion.transforms.len(), 3);
        assert_eq!(meshes[0].motion.transforms[1][3], 2.0);
    }
}
