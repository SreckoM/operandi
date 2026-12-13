//! The item sets a view frame works out before it draws (view_ui.rs):
//! which items draw as boxes, which Instancer copies draw by instancing,
//! which items the graphics card keeps, and the muscles' wire colours.
use super::*;
use std::collections::{BTreeMap, BTreeSet};

impl Operandi {
    pub(super) fn navigation_box_threshold(&self) -> viewport_preferences::BoxThreshold {
        if self.gpu_memory.pressed()
            && matches!(
                self.navigation.as_ref().map(|g| &g.kind),
                Some(input::GestureKind::Navigate(_))
            )
        {
            self.viewport_preferences.box_threshold
        } else {
            viewport_preferences::BoxThreshold::None
        }
    }

    /// The items `scene` draws as wire boxes in this view: graphics memory
    /// stand-ins (gpu_memory.rs), with Bounding Box Threshold near the
    /// memory budget while the view is navigated, copies of an Instancer
    /// this view doesn't shade (G8 RP-3) and copies past their Instancer's
    /// viewport detail distance (`lod_boxes`, RP2-Q11).
    pub(super) fn boxed_items(
        &self,
        scene: &operandi_core::Scene,
        threshold: viewport_preferences::BoxThreshold,
        lod_boxes: Option<&BTreeSet<u64>>,
    ) -> BTreeSet<u64> {
        let over_cap = threshold != viewport_preferences::BoxThreshold::None;
        scene
            .items
            .iter()
            .map(|i| i.id)
            .filter(|id| {
                self.gpu_memory.unloaded(*id)
                    || (over_cap && self.draws_as_box(*id, true))
                    // A boxed copy's mesh is already the box's twelve
                    // lines (`boxed_replicas`), which the graphics card's
                    // shaded pass has no triangles for, so it goes through
                    // the box strokes.
                    || self.replica_boxed(*id)
                    || lod_boxes.is_some_and(|b| b.contains(id))
            })
            .collect()
    }

    /// MU-41: muscles draw as wire only, always in their own Draw Options
    /// colour (CP-D07; a new muscle gets a red), brighter while selected.
    /// Only a muscle with no colour of its own uses the view's wire colours.
    pub(super) fn muscle_wires(
        &self,
        scene: &operandi_core::Scene,
        active_now: &operandi_core::fxhash::FxHashSet<u64>,
    ) -> BTreeMap<u64, Color32> {
        scene
            .items
            .iter()
            .filter(|i| operandi_core::muscle::is_muscle(i))
            .map(|i| {
                let color = muscle_wire_color(
                    crate::items::item_extras_ui::draw_options_color(i),
                    self.editor.scene.selection.has_item(i.id),
                    || self.plain_wire_as(active_now.contains(&i.id)),
                );
                (i.id, color)
            })
            .collect()
    }
}

/// The Instancer copies of `scene` this view draws by instancing
/// (instance_batches.rs): shaded copies kept on the card (`resident`),
/// not boxed, in a solid inactive look. With no Instancer shaded (every
/// copy a box) there is nothing to gather, and 20,000 copies aren't walked
/// for it.
pub(super) fn instanced_copies(
    batches: &mut instance_batches::InstanceBatches,
    display: &crate::view::view_display::ViewDisplay,
    mode: Mode,
    scene: &operandi_core::Scene,
    (resident, boxed): (&BTreeSet<u64>, &BTreeSet<u64>),
) -> instance_batches::Gathered {
    let instancing = !resident.is_empty()
        && display.settings.drawing.replicators
            != crate::view::view_display::ReplicatorDisplay::None
        && display.group(false).is_some()
        && !crate::graphics::gpu::Look::pair(display, mode)[1].see_through();
    if !instancing {
        return Default::default();
    }
    batches.gather(scene, |i| {
        resident.contains(&i.id) && !boxed.contains(&i.id)
    })
}

/// The items the graphics card keeps for this view: the shown ones but
/// graphics memory stand-ins and the copies a batch draws, and the
/// batches.
pub(super) fn held_items(
    resident: &BTreeSet<u64>,
    stand_ins: &BTreeSet<u64>,
    instanced: &instance_batches::Gathered,
) -> BTreeSet<u64> {
    resident
        .difference(stand_ins)
        .copied()
        .filter(|id| !instanced.members.contains(id))
        .chain(instanced.ids())
        .collect()
}

/// What the views keep across frames for drawing Instancers: the box
/// lists and the instancing batches. It lives in egui's memory (taken for
/// a frame and put back), like the orbit throw's samples, so the app's
/// start-up list of fields doesn't grow.
#[derive(Clone, Default)]
pub(super) struct InstancerDraw {
    document: Option<u64>,
    pub boxes: replica_boxes::ReplicaBoxes,
    pub views: BTreeMap<u32, super::replica_view::ReplicaView>,
    pub batches: instance_batches::InstanceBatches,
}

impl InstancerDraw {
    fn id() -> egui::Id {
        egui::Id::new("operandi-instancer-draw")
    }
    /// This frame's: what earlier frames kept, or new.
    pub(super) fn take(ctx: &egui::Context) -> Self {
        ctx.data_mut(|d| d.remove_temp::<Self>(Self::id()))
            .unwrap_or_default()
    }
    /// Release deleted owners and snapshots of a previous document even
    /// when the CPU-only resident path is drawing without a graphics card.
    pub(super) fn begin_view(&mut self, app: &Operandi) -> &mut super::replica_view::ReplicaView {
        let view = app.drawing_view;
        let scene = &app.editor.scene;
        self.views
            .retain(|id, _| *id == view || app.cameras.contains_key(id));
        let stamp = scene.items.stamp();
        if self.document != Some(stamp) {
            let reps = scene
                .items
                .iter()
                .filter(|i| i.replicator.is_some())
                .map(|i| i.id)
                .collect();
            self.boxes.retain(&reps);
            self.batches.retain(&reps);
            self.views.retain(|&id, _| id == view);
            self.document = Some(stamp);
        }
        self.views.entry(view).or_default()
    }

    /// Kept for the next frame.
    pub(super) fn keep(mut self, ctx: &egui::Context) {
        self.boxes.release_unused();
        ctx.data_mut(|d| d.insert_temp(Self::id(), self));
    }
}

/// Release graphics buffers whose CPU lists were pruned in `begin_view`.
pub(super) fn retain_instancer_lists(
    instancers: &InstancerDraw,
    gpu: &mut crate::graphics::gpu::ViewportGpu,
) {
    let ids = instancers
        .views
        .values()
        .flat_map(|view| view.list_ids())
        .collect();
    gpu.retain_replica_boxes(&ids);
    gpu.retain_instance_lists(&instancers.batches.ids());
}
