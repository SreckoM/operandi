//! Scene snapshots and resident box lists for one viewport. An LOD threshold
//! crossing changes the shown item stamp. Camera motion alone does not.
use super::replica_boxes::{BoxList, ReplicaBoxes};
use super::view_projected::ProjectedItems;
use super::*;
use operandi_core::duplication::instance_lod::{PlacementKey, ViewportLod};
use operandi_core::scene::StampedItems;
use std::collections::BTreeSet;
use std::sync::Arc;

#[derive(Clone, PartialEq)]
struct Shading {
    document: u64,
    mode: view_display::ReplicatorDisplay,
    selected: Option<u64>,
    also: operandi_core::SharedList<u64>,
}

impl Shading {
    fn new(app: &Operandi) -> Self {
        let scene = &app.editor.scene;
        Self {
            document: scene.items.stamp(),
            mode: app.display.settings.drawing.replicators,
            selected: scene.selection.item,
            also: scene.selection.also.clone(),
        }
    }
}

#[derive(Clone, Default)]
pub(super) struct ReplicaView {
    pub lod: ViewportLod,
    snapshot: Option<(u64, Shading, Option<StampedItems>)>,
    frame: Option<BoxFrame>,
}

#[derive(Clone, Default)]
pub(super) struct DrawBoxes {
    pub items: Arc<BTreeSet<u64>>,
    pub lists: Vec<BoxList>,
    pub colors: [Color32; 2],
}

#[derive(Clone, PartialEq)]
struct DrawSettings {
    shading: Shading,
    remembered: Option<u64>,
    meshes: bool,
    resident: bool,
    live: Option<u64>,
    threshold: viewport_preferences::BoxThreshold,
    hide_stand_ins: bool,
    colors: [Color32; 2],
}

#[derive(Clone)]
struct BoxFrame {
    placement: PlacementKey,
    settings: DrawSettings,
    stand_ins: BTreeSet<u64>,
    unloaded: BTreeSet<u64>,
    draw: DrawBoxes,
}

impl ReplicaView {
    pub(super) fn list_ids(&self) -> impl Iterator<Item = u64> + '_ {
        self.frame
            .iter()
            .flat_map(|frame| frame.draw.lists.iter().map(|list| list.0))
    }

    pub(super) fn boxed(&mut self, app: &Operandi, scene: &Scene) -> Option<Scene> {
        let stamp = scene.items.stamp();
        let shading = Shading::new(app);
        if self
            .snapshot
            .as_ref()
            .is_none_or(|(s, look, _)| *s != stamp || *look != shading)
        {
            let items = app.boxed_replicas(scene).map(|shown| shown.items);
            self.snapshot = Some((stamp, shading, items));
        }
        let items = self.snapshot.as_ref()?.2.as_ref()?;
        let mut out = scene.clone();
        out.items = items.clone();
        Some(out)
    }

    pub(super) fn draw_boxes(
        &mut self,
        app: &Operandi,
        items: &ProjectedItems<'_>,
        resident: bool,
        lod_boxes: Option<&BTreeSet<u64>>,
        lists: &mut ReplicaBoxes,
    ) -> DrawBoxes {
        let scene = items.display_scene;
        let settings = DrawSettings {
            shading: Shading::new(app),
            remembered: app.editor.scene.last_mesh.0,
            meshes: app.display.settings.drawing.meshes,
            resident,
            live: items.live_item,
            threshold: app.navigation_box_threshold(),
            hide_stand_ins: app.viewport_preferences.items_over_card_memory
                == viewport_preferences::ItemsOverMemory::DontShow,
            colors: [false, true].map(|active| box_colour(app.plain_wire_as(active))),
        };
        let memory = &app.gpu_memory;
        if let Some(frame) = &self.frame
            && frame.placement.matches(scene, app.editor.revision)
            && frame.settings == settings
            && frame.stand_ins == memory.stand_ins
            && frame.unloaded == memory.manual_unloads
        {
            return frame.draw.clone();
        }
        let boxed = app.boxed_items(scene, settings.threshold, lod_boxes);
        for item in scene.items.iter().filter(|i| boxed.contains(&i.id)) {
            let id = item.id;
            let Some(rep) = operandi_core::replicator::copy_replicator(id) else {
                continue;
            };
            if !items.resident.contains(&id)
                || (settings.hide_stand_ins && memory.stand_ins.contains(&id))
            {
                continue;
            }
            if !gpu_scene::hidden_whole(item)
                && let Some(matrix) = items.orbit_items.matrix(scene, id)
            {
                let color = settings.colors[usize::from(items.active_now.contains(&id))];
                lists.add(rep, item.mesh.bounds(), matrix, color);
            }
        }
        let draw = DrawBoxes {
            items: Arc::new(boxed),
            lists: lists.finish(),
            colors: settings.colors,
        };
        self.frame = Some(BoxFrame {
            placement: PlacementKey::new(scene, app.editor.revision),
            settings,
            stand_ins: memory.stand_ins.clone(),
            unloaded: memory.manual_unloads.clone(),
            draw: draw.clone(),
        });
        draw
    }
}

#[cfg(test)]
mod tests;
