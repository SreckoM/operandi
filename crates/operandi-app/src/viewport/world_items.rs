//! Scene-dependent inputs to the resident item walk. OrbitItems drops this plan
//! when its scene, placement or selection inputs change. A view can also change
//! which meshes it boxes, batches or hides without editing the document.
use super::{instance_batches, orbit_items::OrbitItems, replica_boxes, view_item_sets};
use crate::{Color32, Mode, Operandi, gpu, gpu_scene, viewport_preferences};
use glam::DMat4;
use operandi_core::{Scene, fxhash::FxHashSet};
use std::collections::{BTreeSet, HashSet};
use std::sync::Arc;

#[derive(PartialEq)]
struct ViewInputs {
    settings: crate::view_display::Settings,
    palette: u64,
    mode: Mode,
    perspective: bool,
    selected: Option<u64>,
    also: operandi_core::SharedList<u64>,
    box_threshold: viewport_preferences::BoxThreshold,
    hide_unloaded: bool,
    wire: [Color32; 2],
    box_color: [Color32; 2],
    batches_off: bool,
}

pub(super) struct Saved {
    inputs: ViewInputs,
    stand_ins: BTreeSet<u64>,
    manual_unloads: BTreeSet<u64>,
    lod: Option<BTreeSet<u64>>,
    refused: FxHashSet<u64>,
    plan: Arc<WorldItems>,
}

pub(super) struct Row {
    pub index: usize,
    pub matrix: DMat4,
    pub group: gpu::LookGroup,
    pub stand_in: Option<Vec<gpu_scene::EdgeVertex>>,
}

#[derive(Default)]
pub(super) struct WorldItems {
    pub rows: Vec<Row>,
    pub held: BTreeSet<u64>,
    pub instanced: instance_batches::Gathered,
    pub replica_boxes: Vec<replica_boxes::BoxList>,
    pub active: Vec<u64>,
    pub active_ids: Arc<FxHashSet<u64>>,
    pub lights: std::sync::OnceLock<Vec<crate::graphics::viewport_lighting::Light>>,
    pub volumes: Vec<usize>,
    pub splats: Vec<usize>,
    pub active_indices: Vec<usize>,
    pub ready: HashSet<u64>,
    pub remembered: Option<u64>,
    pub picked: HashSet<u64>,
    pub shared_meshes: Arc<gpu_scene::ShownMeshes>,
    pub edit_meshes: Arc<FxHashSet<u64>>,
    pub smooth_pieces: std::sync::OnceLock<u64>,
}

impl OrbitItems {
    pub(super) fn world_items(
        &self,
        app: &Operandi,
        scene: &Scene,
        lod: Option<&BTreeSet<u64>>,
        instancers: &mut view_item_sets::InstancerDraw,
    ) -> Arc<WorldItems> {
        // Install the selected fill before keying any of the frame's colours.
        crate::theme::set_selection_fill(app.selection_preferences.fill_percent());
        let memory = &app.gpu_memory;
        let navigating = matches!(
            app.navigation.as_ref().map(|n| &n.kind),
            Some(crate::input::GestureKind::Navigate(_))
        );
        let wire = [app.plain_wire_as(false), app.plain_wire_as(true)];
        let inputs = ViewInputs {
            settings: app.display.settings,
            palette: crate::theme::viewport_generation(),
            perspective: app.camera.view == crate::camera::View::Perspective,
            mode: app
                .editor
                .inferred_mode()
                .unwrap_or(app.editor.scene.selection.mode),
            selected: scene.selection.item,
            also: scene.selection.also.clone(),
            box_threshold: if navigating && memory.pressed() {
                app.viewport_preferences.box_threshold
            } else {
                viewport_preferences::BoxThreshold::None
            },
            hide_unloaded: app.viewport_preferences.items_over_card_memory
                == viewport_preferences::ItemsOverMemory::DontShow,
            wire,
            box_color: wire.map(super::box_colour),
            batches_off: instance_batches::OFF.with(std::cell::Cell::get),
        };
        let mut saved = self.world.borrow_mut();
        if let Some(last) = saved.as_ref()
            && last.inputs == inputs
            && last.stand_ins == memory.stand_ins
            && last.manual_unloads == memory.manual_unloads
            && last.lod.as_ref() == lod
            && last.refused == instancers.batches.refused
        {
            return last.plan.clone();
        }
        self.settled.borrow_mut().clear();
        let plan = Arc::new(self.collect_world_items(app, scene, lod, instancers, &inputs));
        *saved = Some(Saved {
            inputs,
            stand_ins: memory.stand_ins.clone(),
            manual_unloads: memory.manual_unloads.clone(),
            lod: lod.cloned(),
            refused: instancers.batches.refused.clone(),
            plan: plan.clone(),
        });
        plan
    }

    fn collect_world_items(
        &self,
        app: &Operandi,
        scene: &Scene,
        lod: Option<&BTreeSet<u64>>,
        instancers: &mut view_item_sets::InstancerDraw,
        inputs: &ViewInputs,
    ) -> WorldItems {
        instancers.lists_changed();
        let doc = &app.editor.scene;
        let boxed = app.boxed_items(scene, lod);
        let instanced = view_item_sets::instanced_copies(
            &mut instancers.batches,
            &app.display,
            inputs.mode,
            scene,
            (&self.resident, &boxed),
        );
        let held =
            view_item_sets::held_items(&self.resident, &app.gpu_memory.stand_ins, &instanced);
        let muscle_wire = app.muscle_wires(scene, &self.active);
        let mut plan = WorldItems {
            active: doc.shown_active_meshes(),
            ready: doc.ready_to_edit_meshes().into_iter().collect(),
            remembered: doc.remembered_mesh(),
            picked: doc.selected_items().into_iter().collect(),
            instanced,
            held,
            ..Default::default()
        };
        let selected = super::view_world::selected_set(&scene.selection);
        plan.active_ids = Arc::new(plan.active.iter().copied().collect());
        plan.edit_meshes = Arc::new(plan.ready.iter().copied().chain(plan.remembered).collect());
        let mut shared_meshes = gpu_scene::ShownMeshes::default();
        for (index, item) in scene.items.iter().enumerate() {
            if item.volume.is_some() {
                plan.volumes.push(index);
            }
            if item.splats.is_some() {
                plan.splats.push(index);
            }
            let id = item.id;
            if !self.resident.contains(&id) {
                continue;
            }
            if plan.active_ids.contains(&id) && !app.gpu_memory.unloaded(id) {
                plan.active_indices.push(index);
            }
            if item.mesh.polygon_count() >= gpu_scene::OWN_SPACE_POLYGONS {
                shared_meshes.insert(
                    id,
                    (
                        item.mesh.cache_id(),
                        scene.instance_source(id).unwrap_or(id),
                    ),
                );
            }
            if gpu_scene::hidden_whole(item) || plan.instanced.members.contains(&id) {
                continue;
            }
            let Some(matrix) = self.matrix(scene, id) else {
                continue;
            };
            let stand_in = if boxed.contains(&id) {
                if inputs.hide_unloaded && app.gpu_memory.stand_ins.contains(&id) {
                    continue;
                }
                let color = inputs.box_color[usize::from(self.active.contains(&id))];
                if let Some(rep) = operandi_core::replicator::copy_replicator(id) {
                    instancers.boxes.add(rep, item.mesh.bounds(), matrix, color);
                    continue;
                }
                let mut strokes = Vec::new();
                super::box_strokes(item.mesh.bounds(), matrix, color, &mut strokes);
                Some(strokes)
            } else if let Some(&color) = muscle_wire.get(&id) {
                let mut strokes = Vec::new();
                super::wire_strokes(&item.mesh, matrix, color, &mut strokes);
                Some(strokes)
            } else {
                None
            };
            let group = if selected.contains(&id) || plan.remembered == Some(id) {
                gpu::LookGroup::Active
            } else if app.display.group(false).is_none() {
                gpu::LookGroup::Hidden
            } else {
                gpu::LookGroup::Inactive
            };
            plan.rows.push(Row {
                index,
                matrix,
                group,
                stand_in,
            });
        }
        plan.shared_meshes = Arc::new(shared_meshes);
        plan.replica_boxes = instancers.boxes.finish();
        plan
    }
}
