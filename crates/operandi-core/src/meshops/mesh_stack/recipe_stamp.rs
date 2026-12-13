//! Dependencies collected while resolving the recipe, including those inherited
//! from linked stacks. Scene snapshots are shared across one substitution.
use super::*;
use crate::meshop_selection_items::SelectionItems;
use crate::meshop_types::InputScope;
use crate::{Item, Scene};
use std::cell::OnceCell;
use std::collections::BTreeMap;

#[derive(Default)]
pub(super) struct Request {
    pub visiting: Vec<u64>,
    pub reads: Reads,
    placements: OnceCell<Arc<Placements>>,
    selections: OnceCell<Arc<SelectionItems>>,
}

#[derive(Clone, Default)]
pub(super) struct Reads {
    pub scope: InputScope,
    pub time: bool,
    pub selections: bool,
    named: BTreeMap<u64, Option<Item>>,
}

impl Reads {
    pub fn include(&mut self, other: &Self) {
        self.scope = self.scope.max(other.scope);
        self.time |= other.time;
        self.selections |= other.selections;
        if self.scope == InputScope::Values {
            self.named
                .extend(other.named.iter().map(|(&id, item)| (id, item.clone())));
        }
    }

    /// Current and setup worlds read the item's parents and any aim targets.
    /// Keep missing ids too, so adding a formerly missing link changes the key.
    pub fn placement(&mut self, scene: &Scene, id: u64) {
        if self.scope != InputScope::Values {
            return;
        }
        let mut pending = vec![id];
        while let Some(id) = pending.pop() {
            if self.named.contains_key(&id) {
                continue;
            }
            let item = scene.item(id);
            if let Some(item) = item {
                pending.extend(item.parent);
                pending.extend(
                    item.common
                        .target
                        .as_ref()
                        .filter(|t| t.enable)
                        .map(|t| t.item),
                );
            }
            self.named.insert(id, item.cloned());
        }
    }

    fn named_match(&self, scene: &Scene) -> bool {
        self.scope == InputScope::Values
            && self
                .named
                .iter()
                .all(|(&id, old)| match (old, scene.item(id)) {
                    (Some(old), Some(now)) => Item::same(old, now),
                    (None, None) => true,
                    _ => false,
                })
    }
}

/// Inputs outside the item list to world_matrix and skin::setup_world.
struct Placements {
    poses: crate::physics_items::PhysicsPoses,
    pivots: BTreeMap<u64, crate::rig::Pivot>,
    setup: BTreeMap<u64, DMat4>,
    channels: BTreeMap<crate::animation::ChannelKey, crate::animation::AnimChannel>,
}

impl Placements {
    fn new(scene: &Scene) -> Self {
        Self {
            poses: scene.physics_poses.clone(),
            pivots: scene.animation.rig.pivots.clone(),
            setup: scene.animation.rig.setup_locals.clone(),
            channels: scene.animation.channels.clone(),
        }
    }

    fn matches(&self, scene: &Scene) -> bool {
        self.poses.same_snapshot(&scene.physics_poses)
            && self.pivots == scene.animation.rig.pivots
            && self.setup == scene.animation.rig.setup_locals
            && self.channels == scene.animation.channels
    }
}

pub(super) struct RecipeStamp {
    item: Item,
    reads: Reads,
    verified_items: AtomicU64,
    time: Tick,
    selections: Option<Arc<SelectionItems>>,
    placements: Option<Arc<Placements>>,
}

impl RecipeStamp {
    pub fn capture(scene: &Scene, item: &Item, request: &Request) -> Option<Arc<Self>> {
        let reads = &request.reads;
        if reads.scope == InputScope::Live {
            return None;
        }
        Some(Arc::new(Self {
            item: item.clone(),
            reads: reads.clone(),
            verified_items: AtomicU64::new(scene.items.stamp()),
            time: scene.time.current,
            selections: reads.selections.then(|| {
                request
                    .selections
                    .get_or_init(|| Arc::new(scene.selection_items.clone()))
                    .clone()
            }),
            placements: (reads.scope == InputScope::Items || !reads.named.is_empty()).then(|| {
                request
                    .placements
                    .get_or_init(|| Arc::new(Placements::new(scene)))
                    .clone()
            }),
        }))
    }

    fn items_match(&self, scene: &Scene) -> bool {
        let stamp = scene.items.stamp();
        if self.verified_items.load(Ordering::Relaxed) == stamp {
            return true;
        }
        if !self.reads.named_match(scene) {
            return false;
        }
        // An unrelated edit leaves every named input shared. Remember the
        // new stamp so subsequent orbit frames return to the constant-time check.
        self.verified_items.store(stamp, Ordering::Relaxed);
        true
    }

    pub fn matches(&self, scene: &Scene, item: &Item) -> bool {
        Item::same(item, &self.item)
            && (!self.reads.time || scene.time.current == self.time)
            && self
                .selections
                .as_deref()
                .is_none_or(|old| old == &scene.selection_items)
            && self
                .placements
                .as_ref()
                .is_none_or(|old| self.items_match(scene) && old.matches(scene))
    }

    pub fn inherit(&self, request: &mut Request) {
        if !request.visiting.is_empty() {
            request.reads.include(&self.reads);
        }
    }
}
