//! Scene-wide reads of Resident's per-item triangle counts. Geometry can
//! finish building or leave a shared pool between two reads of the same scene.
use super::Resident;
use operandi_core::Scene;
use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;
use std::sync::Arc;

pub(crate) type Weights = Arc<Vec<(u64, u64, bool)>>;

#[derive(Clone, Copy, PartialEq)]
pub(crate) struct CountKey {
    items: u64,
    revision: u64,
    time: i64,
    generation: u64,
    adoptions: u64,
    held: usize,
}

struct WeightRows {
    key: CountKey,
    parked: BTreeSet<u64>,
    unloaded: BTreeSet<u64>,
    rows: Weights,
}

#[derive(Default)]
pub(super) struct TriangleCounts {
    stacks: Cell<Option<(u64, bool)>>,
    smooth: Cell<Option<(u64, bool)>>,
    hud: Cell<Option<(CountKey, u64)>>,
    weights: RefCell<Option<WeightRows>>,
}

fn for_items(
    cell: &Cell<Option<(u64, bool)>>,
    scene: &Scene,
    compute: impl FnOnce() -> bool,
) -> bool {
    let stamp = scene.items.stamp();
    if let Some((old, answer)) = cell.get()
        && old == stamp
    {
        return answer;
    }
    let answer = compute();
    cell.set(Some((stamp, answer)));
    answer
}

impl Resident {
    pub(crate) fn count_key(&self, scene: &Scene, revision: u64) -> CountKey {
        CountKey {
            items: scene.items.stamp(),
            revision,
            time: scene.time.current.0,
            generation: self.next_generation,
            adoptions: self.adoptions,
            held: self.items.len(),
        }
    }

    pub(crate) fn has_stack(&self, scene: &Scene) -> bool {
        for_items(&self.triangle_counts.stacks, scene, || {
            scene.items.iter().any(|i| i.mesh_stack.is_some())
        })
    }

    pub(crate) fn visible_triangles(&self, scene: &Scene, count: impl Fn(u64) -> bool) -> u64 {
        let hidden = scene.display_hidden();
        scene
            .items
            .iter()
            .filter(|i| i.visible && !hidden.contains(&i.id) && count(i.id))
            .map(|i| self.triangles(i).0)
            .sum()
    }

    pub(crate) fn triangle_total(&self, scene: &Scene, revision: u64) -> u64 {
        let key = self.count_key(scene, revision);
        if let Some((old, total)) = self.triangle_counts.hud.get()
            && old == key
        {
            return total;
        }
        let total = self.visible_triangles(scene, |_| true);
        self.triangle_counts.hud.set(Some((key, total)));
        total
    }

    pub(crate) fn memory_weights(
        &self,
        scene: &Scene,
        revision: u64,
        unloaded: &BTreeSet<u64>,
        compute: impl FnOnce() -> Vec<(u64, u64, bool)>,
    ) -> Weights {
        // For smooth meshes, each view's subdivision plan can change the
        // weight independently of the items (including during the fill).
        if for_items(&self.triangle_counts.smooth, scene, || {
            scene
                .items
                .iter()
                .any(|i| operandi_core::subdivision::slot_has_smooth(&i.mesh))
        }) {
            return compute().into();
        }
        let key = self.count_key(scene, revision);
        let mut saved = self.triangle_counts.weights.borrow_mut();
        if let Some(old) = &*saved
            && old.key == key
            && old.parked == self.parked
            && &old.unloaded == unloaded
        {
            return old.rows.clone();
        }
        let rows: Weights = compute().into();
        *saved = Some(WeightRows {
            key,
            parked: self.parked.clone(),
            unloaded: unloaded.clone(),
            rows: rows.clone(),
        });
        rows
    }
}
