//! Viewport level of detail for an Instancer's copies (Replicators 2.0,
//! RP2-Q11, provisional): copies far from the view (or all of them) draw
//! as a lighter proxy mesh, a bounding box or a point marker, so a field of
//! heavy copies stays quick to navigate. Only the viewport changes:
//! renders, exports and Freeze use the full copies.
use crate::scene::StampedItems;
use crate::{Result, Scene};
use glam::DVec3;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// How copies past the distance draw in the viewport.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum LodStyle {
    /// The copies' own meshes.
    #[default]
    Full,
    /// The Proxy item's mesh, placed like the copy.
    Proxy,
    /// A wire box around the copy.
    BoundingBox,
    /// A small marker at the copy's centre.
    Point,
}

impl LodStyle {
    pub const ALL: [LodStyle; 4] = [
        LodStyle::Full,
        LodStyle::Proxy,
        LodStyle::BoundingBox,
        LodStyle::Point,
    ];
    pub fn label(self) -> &'static str {
        match self {
            LodStyle::Full => "Full",
            LodStyle::Proxy => "Proxy",
            LodStyle::BoundingBox => "Bounding Box",
            LodStyle::Point => "Point",
        }
    }
}

/// An Instancer's viewport level of detail.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct InstanceLod {
    pub style: LodStyle,
    /// Metres from the view's eye: copies nearer than this draw in full;
    /// 0 gives every copy `style`.
    pub distance: f64,
    /// The mesh item drawn for Proxy (0: none, copies draw in full).
    #[serde(skip_serializing_if = "is_zero")]
    pub proxy: u64,
}

fn is_zero(v: &u64) -> bool {
    *v == 0
}

impl InstanceLod {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    pub fn validate(&self) -> Result<()> {
        if !self.distance.is_finite() || self.distance < 0. {
            return Err("The detail distance is 0 or more metres".into());
        }
        Ok(())
    }
}

/// `scene` (an evaluated scene) with copies drawn at their Instancer's
/// level of detail as seen from `eye`, and the copies the view should draw
/// as wire boxes (Bounding Box and Point); `None` when nothing changes.
pub fn viewport_lod(scene: &Scene, eye: DVec3) -> Option<(Scene, BTreeSet<u64>)> {
    let (view, boxes) = ViewportLod::default().shown(scene, eye, 0)?;
    Some((view, std::sync::Arc::unwrap_or_clone(boxes)))
}

/// Inputs to a cached world-space placement on the evaluated item list.
/// A pose or a pivot can change between two evaluations at the same time.
#[derive(Clone)]
pub struct PlacementKey {
    items: u64,
    revision: u64,
    time: i64,
    poses: crate::physics_items::PhysicsPoses,
    pivots: BTreeMap<u64, crate::rig::Pivot>,
}

impl PlacementKey {
    pub fn new(scene: &Scene, revision: u64) -> Self {
        Self {
            items: scene.items.stamp(),
            revision,
            time: scene.time.current.0,
            poses: scene.physics_poses.clone(),
            pivots: scene.animation.rig.pivots.clone(),
        }
    }

    pub fn matches(&self, scene: &Scene, revision: u64) -> bool {
        self.items == scene.items.stamp()
            && self.revision == revision
            && self.time == scene.time.current.0
            && self.poses.same_snapshot(&scene.physics_poses)
            && self.pivots == scene.animation.rig.pivots
    }
}

#[derive(Clone)]
struct Candidate {
    index: usize,
    style: LodStyle,
    proxy: u64,
    distance: f64,
    centre: DVec3,
    far: bool,
}

type BoxIds = std::sync::Arc<BTreeSet<u64>>;

/// Per-view candidates and their last distance decisions. Orbiting only
/// compares the eye to world-space centres until a copy crosses its threshold.
#[derive(Clone, Default)]
pub struct ViewportLod {
    key: Option<PlacementKey>,
    candidates: Vec<Candidate>,
    eye: Option<DVec3>,
    items: Option<StampedItems>,
    boxes: BoxIds,
    far_count: usize,
}

impl ViewportLod {
    pub fn shown(&mut self, scene: &Scene, eye: DVec3, revision: u64) -> Option<(Scene, BoxIds)> {
        let fresh = !self
            .key
            .as_ref()
            .is_some_and(|key| key.matches(scene, revision));
        if fresh {
            self.candidates = candidates(scene);
            self.key = Some(PlacementKey::new(scene, revision));
            self.items = None;
            self.boxes = Default::default();
            self.far_count = 0;
        }
        if fresh || self.eye != Some(eye) {
            for c in &mut self.candidates {
                let far = c.distance == 0. || c.centre.distance(eye) >= c.distance;
                if c.far == far {
                    continue;
                }
                c.far = far;
                let items = self.items.get_or_insert_with(|| scene.items.clone());
                let item = &mut items[c.index];
                if far {
                    self.far_count += 1;
                    c.apply(scene, item);
                } else {
                    self.far_count -= 1;
                    *item = scene.items[c.index].clone();
                }
                if matches!(c.style, LodStyle::Point | LodStyle::BoundingBox) {
                    let boxes = std::sync::Arc::make_mut(&mut self.boxes);
                    if far {
                        boxes.insert(item.id);
                    } else {
                        boxes.remove(&item.id);
                    }
                }
            }
            // Zero distance applies for every eye. Once installed, those
            // copies need no more distance tests on this item list.
            if fresh {
                self.candidates.retain(|c| c.distance > 0.);
            }
            self.eye = Some(eye);
        }
        if self.far_count == 0 {
            self.items = None;
        }
        let items = self.items.as_ref()?;
        let mut out = scene.clone();
        out.items = items.clone();
        Some((out, self.boxes.clone()))
    }
}

fn candidates(scene: &Scene) -> Vec<Candidate> {
    let lods: BTreeMap<_, _> = scene
        .items
        .iter()
        .filter_map(|i| {
            let lod = &i.replicator.as_deref()?.lod;
            if lod.style == LodStyle::Full
                || (lod.style == LodStyle::Proxy
                    && !scene
                        .item(lod.proxy)
                        .is_some_and(|p| p.is_mesh() && p.replicator.is_none()))
            {
                return None;
            }
            Some((i.id, lod))
        })
        .collect();
    if lods.is_empty() {
        return Vec::new();
    }
    scene
        .items
        .iter()
        .enumerate()
        .filter_map(|(index, item)| {
            let lod = lods.get(&super::replicator::copy_replicator(item.id)?)?;
            if !item.is_mesh() {
                return None;
            }
            let centre = if lod.distance > 0. {
                let local = item
                    .mesh
                    .bounds()
                    .map_or(DVec3::ZERO, |(lo, hi)| (lo + hi) / 2.);
                scene.world_matrix(item.id).ok()?.transform_point3(local)
            } else {
                DVec3::ZERO
            };
            Some(Candidate {
                index,
                style: lod.style,
                proxy: lod.proxy,
                distance: lod.distance,
                centre,
                far: false,
            })
        })
        .collect()
}

impl Candidate {
    fn apply(&self, scene: &Scene, item: &mut crate::Item) {
        item.instance_of = None;
        item.subdivision = None;
        match self.style {
            LodStyle::Full => unreachable!("full copies are not candidates"),
            LodStyle::Proxy => {
                // candidates() validated the proxy on this same list.
                if let Some(proxy) = scene.item(self.proxy) {
                    item.mesh = proxy.mesh.clone();
                    item.subdivision.clone_from(&proxy.subdivision);
                }
            }
            LodStyle::BoundingBox => item.mesh = super::replicator::box_lines(item.mesh.shared()),
            LodStyle::Point => item.mesh = point_lines(item.mesh.shared()),
        }
    }
}

/// A small wire cube at `mesh`'s centre (2% of its size, cached per mesh).
fn point_lines(mesh: &crate::Shared<crate::Mesh>) -> crate::MeshSlot {
    // Scale with the prototype, with a visible marker for degenerate bounds.
    const MARKER_HALF_SIZE_FRACTION: f64 = 0.01;
    const MIN_MARKER_HALF_SIZE: f64 = 1e-3;
    let slot = mesh.derived(|m| {
        let (lo, hi) = m
            .vertices
            .iter()
            .fold(None, |b: Option<(DVec3, DVec3)>, p| {
                Some(b.map_or((*p, *p), |(lo, hi)| (lo.min(*p), hi.max(*p))))
            })
            .unwrap_or((DVec3::ZERO, DVec3::ZERO));
        let centre = (lo + hi) / 2.;
        let half = ((hi - lo).length() * MARKER_HALF_SIZE_FRACTION).max(MIN_MARKER_HALF_SIZE);
        let marker = crate::Mesh {
            vertices: vec![centre - DVec3::splat(half), centre + DVec3::splat(half)],
            ..Default::default()
        };
        PointLines(crate::MeshSlot::from(super::replicator::box_mesh(&marker)))
    });
    slot.0.clone()
}
struct PointLines(crate::MeshSlot);
