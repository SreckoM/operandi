//! Once the item walk has finished filling the view, a row needs only its
//! generation and placement to get the current resident geometry. Holding
//! the geometry itself here would defeat the graphics-memory release policy.
use super::WorldFrame;
use crate::gpu_scene;
use operandi_core::Selection;
use std::collections::BTreeSet;

#[derive(PartialEq)]
struct Inputs {
    looks: gpu_scene::FrameLooks,
    smoothing: operandi_core::shading::SmoothingSettings,
    subdivision: u64,
    patch_min: u64,
    patch_device: Option<eframe::egui_wgpu::wgpu::Device>,
    stored: [bool; 2],
    live: bool,
    behind: bool,
    selections: bool,
    item_style: bool,
    outline: bool,
    radii: [f32; 2],
    topology_hide_back: bool,
}

#[derive(Clone, Copy)]
pub(super) struct MeshDraw {
    pub generation: u64,
    pub placement: glam::Mat4,
    pub whole: bool,
    pub outlined: bool,
    pub smooth: bool,
}

#[derive(Default)]
pub(in crate::viewport) struct SettledRows {
    inputs: Option<Inputs>,
    pub(super) counts: Option<gpu_scene::CountKey>,
    selection: Selection,
    mirror_faces: BTreeSet<u32>,
    mirror_vertices: BTreeSet<u32>,
    pub(super) components: Option<ComponentDraws>,
    /// Same order as WorldItems::rows. None for stand-ins or unfinished rows.
    pub(super) draws: Vec<Option<MeshDraw>>,
    pub(super) batches: Vec<Option<(u64, glam::Mat4)>>,
}

/// The active components' world-space marks. Topology's back-point test
/// consults the eye and keeps its dots on the live path.
pub(super) struct ComponentDraws {
    pub dots: Vec<crate::gpu::WorldDots>,
    pub edges: Vec<gpu_scene::EdgeVertex>,
    pub xray: Vec<gpu_scene::EdgeVertex>,
}

impl SettledRows {
    pub(in crate::viewport) fn clear(&mut self) {
        self.inputs = None;
        self.counts = None;
        self.components = None;
        self.draws.clear();
        self.batches.clear();
    }

    pub(super) fn fully_built(&self, frame: &WorldFrame<'_>) -> bool {
        self.counts
            == Some(
                frame
                    .resident_cache
                    .count_key(frame.display_scene, frame.editor.revision),
            )
            && self
                .inputs
                .as_ref()
                .is_some_and(|i| frame.resident_cache.same_frame_materials(&i.looks))
    }

    pub(super) fn prepare(
        &mut self,
        frame: &WorldFrame<'_>,
        draw: &crate::gpu::WorldDraw,
        selection: &Selection,
        live: bool,
    ) {
        use crate::gpu::LookGroup::{Active, Inactive};
        let inputs = Inputs {
            looks: frame.resident_cache.frame_looks(),
            smoothing: frame.display_scene.smoothing.clone(),
            subdivision: frame.subdivision_cache.epoch(),
            patch_min: crate::subd_gpu::min_pieces(),
            patch_device: frame
                .viewport_gpu
                .as_ref()
                .filter(|_| crate::subd_gpu::on())
                .map(|gpu| gpu.state.device.clone()),
            stored: [Active, Inactive].map(|g| draw.needs_stored_fill(g)),
            live,
            behind: frame.gpu_memory.fill.waits(),
            selections: frame.selections_drawn,
            item_style: frame.item_style,
            outline: frame.item_outline && draw.outline,
            radii: frame.radii,
            topology_hide_back: frame.viewport_preferences.topology_hide_back_points,
        };
        if self.inputs.as_ref() != Some(&inputs)
            || self.selection != *selection
            || self.mirror_faces != *frame.mirror_faces
            || self.mirror_vertices != *frame.mirror_vertices
            || frame.whole.is_some()
        {
            self.components = None;
            self.draws.clear();
            self.draws.resize(frame.plan.rows.len(), None);
            self.batches.clear();
            self.batches
                .resize(frame.plan.instanced.batches.len(), None);
            self.inputs = Some(inputs);
            self.selection.clone_from(selection);
            self.mirror_faces.clone_from(frame.mirror_faces);
            self.mirror_vertices.clone_from(frame.mirror_vertices);
        }
    }
}
