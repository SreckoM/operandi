//! World bounds per item for `scene_info`: where each item's geometry is,
//! so an agent can check a part against its layout without reading every
//! point with `mesh_get`.
//!
//! Bounds come from the scene as the viewport picks it (`Purpose::Pick`:
//! deformers and Mesh Stacks applied) with references' files brought in,
//! so they move with the geometry the person sees. A Reference item's bounds cover
//! everything it brings in. Each mesh's own-space box is turned into
//! world space by its corners, so the box is exact for items that are
//! only moved and scaled, and may be a little larger for rotated ones.
use glam::DVec3;
use operandi_core::Editor;
use serde_json::{Value, json};
use std::collections::HashMap;

/// A box from `min` to `max`, metres in world space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    pub min: DVec3,
    pub max: DVec3,
}

impl Bounds {
    fn of_point(p: DVec3) -> Self {
        Self { min: p, max: p }
    }
    fn add(&mut self, other: Bounds) {
        self.min = self.min.min(other.min);
        self.max = self.max.max(other.max);
    }
    /// `{"min": [x, y, z], "max": [x, y, z], "size": [x, y, z]}`.
    pub fn json(self) -> Value {
        let v = |p: DVec3| json!([p.x, p.y, p.z]);
        json!({"min": v(self.min), "max": v(self.max), "size": v(self.max - self.min)})
    }
}

/// The world bounds of every item with geometry, by document item id
/// (a reference's members count for the Reference item).
pub fn world_bounds(editor: &Editor) -> HashMap<u64, Bounds> {
    let picked = editor.evaluated(operandi_core::evaluate::Purpose::Pick);
    // Picking leaves references' files out; bring them in (cached reads).
    let expanded = operandi_core::reference_item::expand(&picked);
    let scene = expanded.as_ref().unwrap_or(&picked);
    let mut out: HashMap<u64, Bounds> = HashMap::new();
    for item in &scene.items {
        let Some(first) = item.mesh.vertices.first() else {
            continue;
        };
        let Ok(world) = scene.world_matrix(item.id) else {
            continue;
        };
        let mut local = Bounds::of_point(*first);
        for p in &item.mesh.vertices[1..] {
            local.add(Bounds::of_point(*p));
        }
        let mut b: Option<Bounds> = None;
        for corner in 0..8 {
            let pick = |bit: usize, lo: f64, hi: f64| if corner & bit == 0 { lo } else { hi };
            let p = DVec3::new(
                pick(1, local.min.x, local.max.x),
                pick(2, local.min.y, local.max.y),
                pick(4, local.min.z, local.max.z),
            );
            let w = Bounds::of_point(world.transform_point3(p));
            match &mut b {
                Some(b) => b.add(w),
                None => b = Some(w),
            }
        }
        let Some(b) = b else { continue };
        let owner = operandi_core::reference_item::member_reference(item.id).unwrap_or(item.id);
        out.entry(owner).and_modify(|o| o.add(b)).or_insert(b);
    }
    out
}
