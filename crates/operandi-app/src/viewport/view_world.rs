//! The graphics-card frame of a 3D view: every resident item's geometry,
//! looks, selection tint, point dots, edge strokes and rollover, gathered
//! into one `WorldDraw`. Was the `world` closure of `view_ui` (untangle
//! batch 7).
//!
//! `view_ui` reads the shown scene out of the editor while it fills the
//! drawing caches, so this can't be a method on `Operandi` (that would
//! borrow all of it). `WorldFrame` borrows just the parts it needs, under
//! the names they have on `Operandi`, so the code reads the same.
use super::view_components::{HIGHLIGHT_EDGE_WIDTH, WEIGHTED_EDGE_BRIGHTNESS, WEIGHTED_EDGE_WIDTH};
use super::*;

/// A tag selection's outline is a little wider than a selected edge.
const TAG_OUTLINE_WIDTH: f32 = 2.5;
/// A point dot is two triangles: six corners in the dot list.
const CORNERS_PER_DOT: usize = 6;

/// What one view's graphics-card frame is built from: the parts of
/// `Operandi` it reads and fills, then this frame's own facts.
pub(super) struct WorldFrame<'a> {
    pub editor: &'a Editor,
    pub camera: &'a Camera,
    pub display: &'a view_display::ViewDisplay,
    pub volumes: &'a mut volume_cache::VolumeCache,
    pub splat_clouds: &'a mut splat_cache::SplatCache,
    pub resident_cache: &'a mut gpu_scene::Resident,
    /// Instancer copies drawn as boxes, built once per change.
    pub replica_boxes: &'a mut super::replica_boxes::ReplicaBoxes,
    /// What this view does with each item: drawn one by one, in a batch or
    /// as a box, and kept on the card.
    pub sets: &'a super::view_item_sets::ViewSets,
    /// Batches found unfit for instancing (their copies draw one by one
    /// from the next frame on).
    pub instance_refused: &'a mut operandi_core::fxhash::FxHashSet<u64>,
    pub gpu_memory: &'a mut gpu_memory::MemoryWatch,
    pub viewport_gpu: &'a mut Option<gpu::ViewportGpu>,
    pub subdivision_cache: &'a subdivision_view::SubdivisionCache,
    pub viewport_preferences: &'a viewport_preferences::ViewportPreferences,
    pub selection_preferences: &'a selection_preferences::SelectionPreferences,
    pub navigation: &'a Option<input::Navigation>,
    pub preset_browser: &'a preset_browser::PresetBrowser,
    pub mesh_items_preferences: &'a mesh_items_preferences::MeshItemsPreferences,
    pub anim_ui: &'a anim_ui::AnimUi,
    pub show_locked: bool,
    pub orbit_items: &'a super::orbit_items::OrbitItems,
    /// The scene as this view shows it (a tool preview or Mesh Stack result, else the scene).
    pub display_scene: &'a operandi_core::Scene,
    /// The view's rectangle.
    pub r: Rect,
    pub ctx: &'a Context,
    /// When this view began drawing (the fill-in time budget).
    pub view_started: std::time::Instant,
    /// An environment picture lighting the Advanced style.
    pub env_light: &'a Option<(
        crate::gpu::EnvLook,
        std::sync::Arc<crate::environment_gpu::SkyPicture>,
    )>,
    /// A whole-mesh drag: the mesh before the drag and the drag's map.
    pub whole: &'a Option<(operandi_core::Item, glam::DMat4)>,
    /// Items drawn from geometry kept on the graphics card.
    pub resident: &'a operandi_core::fxhash::FxHashSet<u64>,
    /// Boxed items' colour (`box_colour`): inactive ones', active ones'.
    pub box_wire: [Color32; 2],
    /// The wire of an item waiting to be built.
    pub waiting_wire: Color32,
    /// Muscles' wire colour (they draw as wire only).
    pub muscle_wire: &'a std::collections::BTreeMap<u64, Color32>,
    /// The polygon under the pointer: item, polygon, distance.
    pub hover: Option<(u64, u32, f64)>,
    pub polygon_rollovers: bool,
    /// Symmetry: the mirror half of the selection.
    pub mirror_vertices: &'a std::collections::BTreeSet<u32>,
    pub mirror_faces: &'a std::collections::BTreeSet<u32>,
    /// Item Highlight draws a fill (a Style choice).
    pub item_style: bool,
    /// Item Highlight draws the silhouette outline.
    pub item_outline: bool,
    /// Item mode: the whole item under the pointer.
    pub whole_rollover: Option<u64>,
    /// MeshBlend strips (#114): selected, and the hovered one.
    pub strips: &'a crate::items::meshblend_strip_pick::StripMarks,
    /// Show Selections as drawn now.
    pub selections_drawn: bool,
    pub wide_wire: bool,
    /// Point sizes (`point_radii`).
    pub radii: [f32; 2],
}

/// What one frame's walks over the items share.
struct ItemPass {
    /// A tool, a drag or playback is running: an item whose placement
    /// alone changed reuses its geometry through a matrix.
    live: bool,
    /// Every shown active mesh (multi_active.rs): their indexes in the
    /// shown scene, in its order.
    active_items: Vec<usize>,
    /// Those kept ready to edit (`Scene::ready_to_edit_meshes`): all of
    /// them unless a great deal is selected.
    ready_ids: std::collections::HashSet<u64>,
    /// The last selected mesh, active while nothing is (VP-05).
    remembered: Option<u64>,
    /// Every selected item (N09).
    item_picked: std::collections::HashSet<u64>,
}

use gpu_scene::Picked as PickedFill;

/// The document item shown item `id` stands for: a copy's Instancer.
fn owner(id: u64) -> u64 {
    operandi_core::replicator::copy_replicator(id).unwrap_or(id)
}

/// Every item `selection` holds, as a set: `Selection::has_item` for each
/// of them at once.
fn selected_set(selection: &operandi_core::Selection) -> operandi_core::fxhash::FxHashSet<u64> {
    selection
        .item
        .into_iter()
        .chain(selection.also.iter().copied())
        .collect()
}

/// How long a view waits before it looks again for a mesh being built
/// behind the frames: two frames at 60 a second, soon enough that the
/// mesh seems to appear when it is done.
const BEHIND_LOOK: std::time::Duration = std::time::Duration::from_millis(33);

impl<'a> WorldFrame<'a> {
    /// Builds the frame: looks and lights, then each resident item's
    /// geometry, the active meshes' point dots, Edge mode's strokes and a
    /// tag selection's outline.
    pub(super) fn build(mut self) -> crate::gpu::WorldDraw {
        let display_scene = self.display_scene;
        // A point or edge tool started from another mode shows the
        // elements it works on, on the smooth surface where there
        // is one, as that mode's selection (SI-17, SI-Q05,
        // provisional: the ordinary selected look).
        let inferred_view;
        let selection = match self.editor.inferred_mode() {
            Some(mode) => {
                inferred_view = operandi_core::Selection {
                    mode,
                    ..display_scene.selection.clone()
                };
                &inferred_view
            }
            None => &display_scene.selection,
        };
        if let Some(gpu) = self.viewport_gpu.as_mut() {
            gpu.begin_budget_frame(
                self.ctx.cumulative_pass_nr(),
                self.display.settings.drawing.meshes,
            );
        }
        self.park_unshown();
        let mut draw = self.start_draw(selection.mode);
        let pass = self.begin_items(&draw);
        self.add_items(&mut draw, selection, &pass);
        self.add_hovered_member(&mut draw);
        self.add_box_copies();
        self.add_instanced(&mut draw, &pass);
        // Image layers the items' polygons asked for, drawn per pixel.
        draw.materials = self.resident_cache.gpu_materials();
        draw.replica_boxes = self.marked_boxes(draw.outline);
        self.add_point_dots(&mut draw, selection, &pass);
        self.add_edge_mode_edges(&mut draw, selection, &pass);
        self.add_tag_outline(&mut draw, selection);
        self.resident_cache.retain(&self.sets.held);
        self.gpu_memory
            .restoring
            .retain(|id| !self.resident_cache.holds(*id));
        if self.resident_cache.deferred() {
            self.ctx.request_repaint();
        }
        draw
    }

    /// `item` as this frame draws it: a mesh a component transform moves
    /// as a whole draws as it was before the drag, through the drag's map
    /// (`whole_mesh_drag`).
    fn placed(
        &self,
        item: &'a operandi_core::Item,
        matrix: glam::DMat4,
    ) -> (&'a operandi_core::Item, glam::DMat4) {
        match self.whole {
            Some((base, map)) if base.id == item.id => (base, matrix * *map),
            _ => (item, matrix),
        }
    }

    fn progressive_sampling(&self) -> Option<crate::gpu::ProgressiveSampling> {
        use crate::view::advanced_view::{self, PROGRESSIVE_AA_OFF};

        let settings = &self.display.settings;
        if !advanced_view::visible(settings)
            || self.navigation.is_some()
            || self.camera.settling.is_some()
            || self.editor.anim.playing.is_some()
            || self.anim_ui.time_moved
            || self.ctx.input(|input| input.pointer.any_down())
        {
            return None;
        }
        let advanced = settings.drawing.advanced;
        let aperture = if advanced.progressive_dof && self.camera.through {
            self.camera
                .scene_item(&self.editor.scene)
                .and_then(|id| crate::gpu::Aperture::from_scene(self.display_scene, id))
        } else {
            None
        };
        let subpixel = advanced.progressive_aa > PROGRESSIVE_AA_OFF;
        (subpixel || aperture.is_some()).then(|| crate::gpu::ProgressiveSampling {
            frames: advanced
                .progressive_aa
                .max(aperture.map_or(0, |_| crate::gpu::DOF_FRAMES)),
            subpixel,
            aperture,
            ctx: self.ctx.clone(),
        })
    }

    /// The frame before any item is in it: the camera, the two looks, the
    /// view's light, and the volumes and splats to draw.
    fn start_draw(&mut self, mode: Mode) -> crate::gpu::WorldDraw {
        let display_scene = self.display_scene;
        let r = self.r;
        let ctx = self.ctx;
        use crate::view::advanced_view::{self, DisplayOverride};
        let drawing = &self.display.settings.drawing;
        let advanced = drawing.advanced;
        let display_override = advanced_view::display_override(&self.display.settings);
        let env_light = self.env_light;
        let selections_drawn = self.selections_drawn;
        let wide_wire = self.wide_wire;
        let looks = crate::gpu::Look::pair(self.display, mode).map(|look| crate::gpu::Look {
            fade_small_wire: self.viewport_preferences.fade_small_wire,
            checker: self.display.settings.drawing.checker,
            // FS-01: a shown falloff draws as the weight tint too.
            weights: self.display.settings.drawing.weights || crate::gpu_scene::falloff_tinted(),
            distortion: self.display.settings.drawing.distortion,
            material_transparency: self.viewport_preferences.material_transparency,
            ..look
        });
        // MT7 Topology Mode: the active group's own look
        // (topology_mode.rs).
        let topology = self.display.settings.drawing.topology;
        let mut looks = looks;
        if topology {
            looks[0] = crate::topology_mode::topology_look(
                looks[0],
                self.viewport_preferences.topology_opacity,
            );
        }
        let lights = if advanced.detail.shadows() && looks.iter().any(|l| l.style.shadows()) {
            let (_, right, up, forward) = self.camera.basis();
            let head = crate::display_shading::ViewBasis::new(
                right.as_vec3(),
                up.as_vec3(),
                forward.as_vec3(),
            )
            .headlight();
            crate::graphics::viewport_lighting::lights(
                display_scene,
                advanced.lighting,
                drawing.scene_lighting,
                head,
            )
        } else {
            Vec::new()
        };
        let mut draw = crate::gpu::WorldDraw {
            camera: {
                let mut camera = crate::gpu_scene::camera_uniform(self.camera, r, wide_wire);
                camera[22] = crate::gpu_scene::plain_wire_width(wide_wire, ctx.pixels_per_point());
                camera
            },
            progressive: self.progressive_sampling(),
            raster_samples: advanced_view::raster_samples(&self.display.settings),
            looks,
            items: Vec::new(),
            overlay: Default::default(),
            overlay_look: crate::gpu::LookGroup::Active,
            polygon_hover: None,
            dots: Vec::new(),
            replica_boxes: Vec::new(),
            instances: Vec::new(),
            seams: Vec::new(),
            shadows: drawing.shadows && lights.iter().any(|light| light.casts),
            lights,
            display_override,
            xray_items: self.editor.scene.shown_active_meshes(),
            xray_edges: Vec::new(),
            outline: selections_drawn && self.display.settings.drawing.selected_outline,
            materials: None,
            env_picture: None,
            whole_selected: Default::default(),
            whole_rollover: Default::default(),
            outlined: Default::default(),
            outlined_rollover: Default::default(),
            outline_width: crate::item_outline_gpu::WIDTH_POINTS * ctx.pixels_per_point(),
            topology,
            kinds: Vec::new(),
        };
        // VDB Volumes whose voxels are read (volume_ui.rs).
        draw.kinds = crate::volume_ui::volume_draws(
            self.volumes,
            display_scene,
            &self.editor.scene,
            &self.editor.mesh_stack,
        );
        // Gaussian Splats whose splats are read (splat_ui.rs).
        draw.kinds.extend(crate::splat_ui::splat_draws(
            self.splat_clouds,
            display_scene,
            &self.editor.scene,
            &self.editor.mesh_stack,
        ));
        // Simulated particles and material points (physics_particle_ui.rs);
        // like the other marks, gone with the Display Override No Widgets.
        if display_override != DisplayOverride::NoWidgets {
            draw.kinds
                .extend(crate::physics_particle_ui::point_draws(&self.editor.scene));
        }
        if let Some((env, picture)) = env_light.clone() {
            for look in &mut draw.looks {
                look.env = env;
            }
            draw.env_picture = Some(picture);
        }
        // Selection x-ray opacity (0 = off) rides in the camera
        // uniform's spare slot.
        if display_override == DisplayOverride::None {
            draw.camera[23] = self.selection_preferences.xray_opacity();
        }
        draw
    }

    /// Items this view doesn't show keep their built geometry while the
    /// graphics memory has room (gpu_scene.rs `Resident::park`): none
    /// while anything is a stand-in or the card is near its budget
    /// (`MemoryWatch::pressed`), so memory goes to what is shown first.
    fn park_unshown(&mut self) {
        let room = self.gpu_memory.stand_ins.is_empty() && !self.gpu_memory.pressed();
        let candidates = self
            .orbit_items
            .park_candidates
            .iter()
            .map(|&i| &self.display_scene.items[i]);
        let parked = self.resident_cache.park(candidates, self.resident, room);
        if let Some(gpu) = self.viewport_gpu.as_mut() {
            gpu.park(parked);
        }
    }

    /// Readies the caches for this frame's item walk: materials, which
    /// meshes keep evaluated surfaces, and the patches built ahead on
    /// worker threads.
    fn begin_items(&mut self, draw: &crate::gpu::WorldDraw) -> ItemPass {
        let display_scene = self.display_scene;
        let ctx = self.ctx;
        let boxed = &self.sets.boxed;
        let muscle_wire = self.muscle_wire;
        // Selection Fill Opacity / Selection Style, before any
        // geometry is built: a change rebuilds the fill colours.
        crate::theme::set_selection_fill(self.selection_preferences.fill_percent());
        // Defer Smoothing During Interaction: flat while a tool drag
        // changes the mesh.
        let all_flat = self.mesh_items_preferences.defer_smoothing
            && self.navigation.is_some()
            && self.editor.session.live.is_some();
        self.resident_cache.sync_materials(display_scene, all_flat);
        // While a tool or drag is live, an item whose placement alone
        // changed reuses its cached geometry through a matrix on the
        // graphics card (gpu_scene.rs `delta`); it is rebuilt exactly
        // once the tool is dropped.
        // Playback and scrubbing move items every frame (an imported
        // shot moves hundreds of meshes under one locator): those
        // reuse their geometry through a matrix too, and settle at
        // their places a few at a time once time stops
        // (`Resident::begin_frame`).
        let live = self.editor.session.live.is_some()
            || self.navigation.is_some()
            || self.editor.anim.playing.is_some()
            || self.anim_ui.time_moved;
        self.resident_cache.begin_frame(ctx.cumulative_pass_nr());
        // A giant mesh is built behind the frames, unless this one must
        // show everything (a picture capture).
        self.resident_cache.set_behind(self.gpu_memory.fill.waits());
        // Every selected mesh draws as active (multi_active.rs).
        // A set: with thousands of items selected, a list search per
        // item made this frame cost grow with the square of the count.
        let active_ids: std::collections::HashSet<u64> = self
            .editor
            .scene
            .shown_active_meshes()
            .into_iter()
            .collect();
        let ready_ids: std::collections::HashSet<u64> = self
            .editor
            .scene
            .ready_to_edit_meshes()
            .into_iter()
            .collect();
        let remembered = self.editor.scene.remembered_mesh();
        // A big mesh several items show is built and uploaded once
        // (gpu_scene.rs `OWN_SPACE_POLYGONS`): which mesh each item
        // shows, and whose Mesh Instance it is.
        self.resident_cache.begin_items(
            self.orbit_items
                .big
                .iter()
                .map(|&i| &display_scene.items[i])
                .map(|i| {
                    let source = display_scene.instance_source(i.id).unwrap_or(i.id);
                    (i.id, i.mesh.cache_id(), source)
                }),
            ready_ids.iter().copied().chain(remembered),
            display_scene.selection.mode != Mode::Item,
        );
        // A big scene draws every smooth mesh that can as patches
        // and keeps evaluated surfaces only for the meshes being
        // edited (subdivision_view.rs `plan`).
        self.subdivision_cache.plan(
            ctx.cumulative_pass_nr(),
            self.orbit_items
                .smooth
                .iter()
                .map(|&i| &display_scene.items[i]),
            active_ids.iter().copied(),
            crate::subdivision_view::patterned(display_scene),
            draw.needs_stored_fill(crate::gpu::LookGroup::Inactive),
        );
        // The patches of the next meshes to build for the first
        // time are made on worker threads before the items are
        // walked (subdivision_view.rs `prepare`; they are over
        // half the work of opening a film set).
        let ahead = self.gpu_memory.fill.ahead();
        self.prebuild_waiting(&ready_ids, remembered, ahead.is_some());
        if self.viewport_gpu.is_some()
            && crate::subd_gpu::on()
            && !draw.needs_stored_fill(crate::gpu::LookGroup::Inactive)
            && let Some((count, until)) = ahead
        {
            self.subdivision_cache.prepare(
                self.walked()
                    .filter(|i| {
                        !boxed.contains(&i.id)
                            && !muscle_wire.contains_key(&i.id)
                            && !active_ids.contains(&i.id)
                            && remembered != Some(i.id)
                            && !self.resident_cache.holds(i.id)
                    })
                    .take(count),
                until,
            );
        }
        let mut active_items: Vec<usize> = active_ids
            .iter()
            .filter_map(|&id| display_scene.item_index(id))
            .collect();
        active_items.sort_unstable();
        ItemPass {
            live,
            active_items,
            ready_ids,
            remembered,
            item_picked: self.editor.scene.selected_items().into_iter().collect(),
        }
    }

    /// The next small plain items not built yet (while `unbuilt`: the view
    /// before met some), built ahead on every core (gpu_scene.rs
    /// `prebuild`), up to `PREBUILD_POLYGONS`: the item walk then takes
    /// them instead of building them one at a time. Also every such item
    /// whose mesh an edit changed since it was built (the Mesh Instances
    /// of an edited mesh), whatever their number: the walk builds all of
    /// those this frame either way. And a frame's share of those a
    /// material edit changed (`RELOOK_POLYGONS`).
    fn prebuild_waiting(
        &mut self,
        active_ids: &std::collections::HashSet<u64>,
        remembered: Option<u64>,
        unbuilt: bool,
    ) {
        let display_scene = self.display_scene;
        let selection = &display_scene.selection;
        // After a material edit: the items it didn't touch keep their
        // geometry, the others count as changed below.
        self.resident_cache
            .carry_looks_of(display_scene.items.iter());
        let small = |i: &operandi_core::Item| {
            !self.sets.boxed.contains(&i.id)
                && !self.muscle_wire.contains_key(&i.id)
                && !active_ids.contains(&i.id)
                && remembered != Some(i.id)
                && selection.faces_of(i.id).is_empty()
                && !self.whole.as_ref().is_some_and(|(base, _)| base.id == i.id)
                && i.mesh.polygon_count() < crate::gpu_scene::PARALLEL_BUILD
                && !operandi_core::subdivision::slot_has_smooth(&i.mesh)
        };
        // Nothing to build ahead in most frames: found before the
        // selected items are gathered.
        let changed = |i: &operandi_core::Item| {
            self.resident_cache.mesh_changed(i) || self.resident_cache.looks_changed(i)
        };
        if !unbuilt && !self.walked().any(changed) {
            self.resident_cache.prebuild(&[], &display_scene.smoothing);
            return;
        }
        let selected: std::collections::HashSet<u64> =
            display_scene.selected_items().into_iter().collect();
        let mut polygons = 0;
        // A material edit's items: a frame's share (`RELOOK_POLYGONS`),
        // the rest keep their old colours for the frames after it.
        let relooks_all = self.resident_cache.relooks_all();
        let mut relooked = 0;
        let waiting: Vec<(&operandi_core::Item, glam::DMat4)> = self
            .walked()
            .filter(|i| !selected.contains(&i.id) && small(i))
            .filter(|i| {
                if self.resident_cache.holds(i.id) {
                    if self.resident_cache.mesh_changed(i) {
                        return true;
                    }
                    if !self.resident_cache.looks_changed(i) {
                        return false;
                    }
                    let fits = relooked < crate::gpu_scene::relook_most();
                    relooked += i.mesh.polygon_count();
                    return relooks_all || fits;
                }
                polygons += i.mesh.polygon_count();
                unbuilt && polygons <= crate::gpu_scene::PREBUILD_POLYGONS
            })
            .filter_map(|i| Some((i, self.orbit_items.matrix(display_scene, i.id)?)))
            .collect();
        let left = !relooks_all && relooked > crate::gpu_scene::relook_most();
        self.resident_cache
            .prebuild(&waiting, &display_scene.smoothing);
        if left {
            self.resident_cache.leave_relooks();
        }
    }

    /// The resident items drawn one by one (view_item_sets.rs `walk`).
    fn walked(&self) -> impl Iterator<Item = &'a operandi_core::Item> + use<'a> {
        let scene = self.display_scene;
        self.sets.walk.iter().map(move |&i| &scene.items[i])
    }

    /// What this frame's Instancer box lists are made from: the copies,
    /// their wire colours, and whether unloaded ones are left out.
    fn box_lists_key(&self) -> super::replica_boxes::ReplayKey {
        (self.sets.id, self.box_wire, self.hides_stand_ins())
    }

    /// Items left off the card to save its memory show nothing, not a box.
    fn hides_stand_ins(&self) -> bool {
        self.viewport_preferences.items_over_card_memory
            == crate::viewport_preferences::ItemsOverMemory::DontShow
    }

    /// The boxed Instancer copies, unless their lists are still those of
    /// an earlier frame (replica_boxes.rs `replays`).
    fn add_box_copies(&mut self) {
        if self.replica_boxes.replays(&self.box_lists_key()) {
            return;
        }
        let scene = self.display_scene;
        crate::view::copy_walks::note(self.sets.box_copies.len());
        for item in self.sets.box_copies.iter().map(|&i| &scene.items[i]) {
            let Some(rep) = operandi_core::replicator::copy_replicator(item.id) else {
                continue;
            };
            if self.hides_stand_ins() && self.gpu_memory.stand_ins.contains(&item.id) {
                continue;
            }
            if let Some(matrix) = self.orbit_items.kept_matrix(scene, item.id) {
                let color = self.box_colour_of(item.id);
                self.replica_boxes
                    .add(rep, item.mesh.bounds(), matrix, color);
            }
        }
    }

    /// This frame's box lists, each moved with its Instancer and marked
    /// while Item mode highlights it; the marked ones last, over the rest.
    fn marked_boxes(&mut self, outline: bool) -> Vec<super::replica_boxes::BoxList> {
        use super::replica_boxes::Mark;
        let mut lists = self.replica_boxes.finish(self.box_lists_key());
        let selection = &self.editor.scene.selection;
        for list in &mut lists {
            if let Some(step) = self.display_scene.carried.of_copies(list.rep) {
                list.matrix = step.as_mat4();
            }
            list.mark = if self.whole_rollover == Some(list.rep) {
                Mark::Rollover
            } else if outline && selection.mode == Mode::Item && selection.has_item(list.rep) {
                Mark::Selected
            } else {
                Mark::None
            };
        }
        lists.sort_by_key(|list| list.mark != Mark::None);
        lists
    }

    /// Boxed item `id`'s colour.
    fn box_colour_of(&self, id: u64) -> Color32 {
        self.box_wire[usize::from(self.orbit_items.active.contains(&id))]
    }

    /// The rollover over a copy its batch draws (`add_instanced`): the only
    /// part of such a copy drawn here.
    fn add_hovered_member(&self, draw: &mut crate::gpu::WorldDraw) {
        let scene = self.display_scene;
        if let Some((id, ..)) = self.hover
            && self.sets.instanced.members.contains(&id)
            && let Some(item) = scene.item(id)
            && let Some(matrix) = self.orbit_items.matrix(scene, id)
        {
            let group = crate::gpu::LookGroup::Inactive;
            self.add_item_rollovers(draw, group, item, matrix, &None);
        }
    }

    /// Every resident item's geometry, selection tint and rollover, but for
    /// the Instancer copies a batch or a box list draws.
    fn add_items(
        &mut self,
        draw: &mut crate::gpu::WorldDraw,
        selection: &operandi_core::Selection,
        pass: &ItemPass,
    ) {
        let display_scene = self.display_scene;
        let ctx = self.ctx;
        let view_started = self.view_started;
        let item_outline = self.item_outline;
        let &ItemPass {
            live,
            remembered,
            ref item_picked,
            ..
        } = pass;
        // How many of `draw.items` the graphics card already has
        // (a big scene uploads as it builds, below).
        let mut sent = 0;
        // The selected items, gathered once per frame: asking the
        // selection about each item searched its whole list every time,
        // so with everything selected a frame cost the square of the item
        // count (huge-scene B2).
        let selected = selected_set(selection);
        for item in self.walked() {
            let Some(matrix) = self.orbit_items.matrix(display_scene, item.id) else {
                continue;
            };
            if self.draws_stand_in(draw, item, matrix, pass) {
                continue;
            }
            let (item, matrix) = self.placed(item, matrix);
            // VP-04/05: every selected mesh item is active, and
            // the last selected one while nothing is.
            let group = if selected.contains(&item.id) || remembered == Some(item.id) {
                crate::gpu::LookGroup::Active
            } else if self.display.group(false).is_none() {
                crate::gpu::LookGroup::Hidden
            } else {
                crate::gpu::LookGroup::Inactive
            };
            // Subdivision polygons draw as patches on the graphics
            // card when they can (subd_gpu.rs); the CPU surface is
            // then only for the rollover, picking and overlays,
            // which ask for it when they need it.
            let patches = self
                .viewport_gpu
                .as_ref()
                .filter(|_| crate::subd_gpu::on() && !draw.needs_stored_fill(group))
                .and_then(|gpu| {
                    self.subdivision_cache
                        .patches(item)
                        .filter(|net| gpu.patches_fit(net))
                });
            let smooth = (patches.is_none()
                && operandi_core::subdivision::slot_has_smooth(&item.mesh))
            .then(|| self.subdivision_cache.get(item))
            .flatten();
            // Only Item and Polygon selections color the mesh; in other
            // modes the key stays the same, so selecting points or
            // edges never rebuilds the mesh geometry.
            // A tag selection mode draws an outline instead (below).
            // Show Selections / Show Selected Filling off: no fill
            // (two views that differ re-tint the selected polygons
            // each frame; VP-Q06).
            let picked = self.picked_fill(item, selection, item_picked);
            // A whole selected item draws its unselected geometry
            // with the selection applied on the graphics card
            // (gpu.rs `Selected`), so selecting it or switching
            // into Item mode rebuilds nothing. With symmetry pairs
            // (mirror colours per polygon) it is built selected.
            let whole = matches!(&picked, Some((true, _, mirror)) if mirror.is_empty())
                && !crate::gpu_scene::reference_drawing();
            let picked = if whole { None } else { picked };
            if whole {
                draw.whole_selected.insert(item.id);
            }
            // UIC-316 / UIC-01: the silhouette outline in the
            // selection colour (Show Selections and Show Selected
            // Outline on; gpu.rs `outlined`).
            if item_outline
                && draw.outline
                && selection.mode == Mode::Item
                && item_picked.contains(&owner(item.id))
            {
                draw.outlined.insert(item.id);
            }
            // Lists given back (gpu_scene.rs `release`) leave the
            // card's copy the only one: if the card doesn't hold it
            // (it was made anew), the item is built again.
            if let Some(generation) = self.resident_cache.released(item.id)
                && !self
                    .viewport_gpu
                    .as_ref()
                    .is_some_and(|gpu| gpu.holds(item.id, generation))
            {
                self.resident_cache.forget(item.id);
            }
            let gpu = self.viewport_gpu.as_ref();
            let drawn = self.resident_cache.item_patched(
                item,
                matrix,
                picked,
                smooth.as_deref(),
                patches.as_ref(),
                &display_scene.smoothing,
                live,
                &|generation| gpu.is_some_and(|gpu| gpu.holds_shared(generation)),
            );
            let Some((geometry, generation, patch, placement)) = drawn else {
                self.waits_behind(draw, item, matrix);
                continue;
            };
            self.mark_dense_mesh(draw, group, item, matrix);
            // Kept on the card and up to date, but not drawn in a view it
            // is wholly outside of.
            let drawn = if self.out_of_view(draw, group, item, matrix)
                || self.too_small(draw, group, item, matrix)
            {
                crate::gpu::LookGroup::Hidden
            } else {
                group
            };
            draw.items
                .push((item.id, generation, geometry, patch, drawn, placement));
            sent = self.upload_built(draw, sent, &pass.ready_ids);
            if self.display.settings.drawing.uv_seams && group != crate::gpu::LookGroup::Hidden {
                let (seams, generation, placement) = self.resident_cache.seams(item, matrix, live);
                draw.seams.push((item.id, generation, seams, placement));
            }
            self.add_item_rollovers(draw, group, item, matrix, &smooth);
        }
        // Items left waiting: another frame builds more. One being built
        // behind the frames: a frame looks for it again shortly (frames
        // one after another would take a core from the build). So does
        // one that waited for another mesh's build: the frame that takes
        // that build is the last to see a build running, and an item it
        // walked before then stayed a box until the pointer next moved.
        if self.gpu_memory.fill.waits_its_turn() || self.resident_cache.relooks_left() {
            ctx.request_repaint();
        } else if self.resident_cache.building_behind() || self.gpu_memory.fill.waits_behind() {
            ctx.request_repaint_after(BEHIND_LOOK);
        }
        self.gpu_memory.fill.end(view_started.elapsed());
    }

    /// The Instancer batches (instance_batches.rs): each prototype's
    /// geometry built once at the origin, kept on the card as a hidden
    /// item, and drawn through its copies' placements
    /// (graphics/instance_draw.rs). A batch whose geometry the instanced
    /// pipelines can't draw is refused; its copies draw one by one from
    /// the next frame.
    fn add_instanced(&mut self, draw: &mut crate::gpu::WorldDraw, pass: &ItemPass) {
        let pulls = self
            .viewport_gpu
            .as_ref()
            .is_some_and(|gpu| gpu.pulls_wire());
        for batch in &self.sets.instanced.batches {
            let item = &batch.item;
            if let Some(generation) = self.resident_cache.released(item.id)
                && !self
                    .viewport_gpu
                    .as_ref()
                    .is_some_and(|gpu| gpu.holds(item.id, generation))
            {
                self.resident_cache.forget(item.id);
            }
            let gpu = self.viewport_gpu.as_ref();
            let drawn = self.resident_cache.item_patched(
                item,
                glam::DMat4::IDENTITY,
                None,
                None,
                None,
                &self.display_scene.smoothing,
                pass.live,
                &|generation| gpu.is_some_and(|gpu| gpu.holds_shared(generation)),
            );
            let Some((geometry, generation, patch, placement)) = drawn else {
                continue;
            };
            let per_stroke = !geometry.strokes.is_empty();
            if geometry.clear || geometry.cut || (per_stroke && !pulls) {
                self.instance_refused.insert(item.id);
                self.ctx.request_repaint();
                continue;
            }
            let carried = self.display_scene.carried.of_copies(batch.rep);
            draw.items.push((
                item.id,
                generation,
                geometry,
                patch,
                crate::gpu::LookGroup::Hidden,
                carried.map_or(placement, |step| step.as_mat4() * placement),
            ));
            draw.instances.push(batch.list.clone());
            self.mark_batch(draw, batch, &pass.item_picked);
        }
    }

    /// A batch of the selected or hovered Instancer, highlighted as an
    /// item is (`add_items`, `add_item_rollovers`).
    fn mark_batch(
        &self,
        draw: &mut crate::gpu::WorldDraw,
        batch: &super::instance_batches::Batch,
        item_picked: &std::collections::HashSet<u64>,
    ) {
        let id = batch.item.id;
        if self.whole_rollover == Some(batch.rep) {
            if self.item_style {
                draw.whole_rollover.insert(id);
            }
            if self.item_outline {
                draw.outlined_rollover.insert(id);
            }
        }
        let drawing = &self.display.settings.drawing;
        if self.editor.scene.selection.mode != Mode::Item || !item_picked.contains(&batch.rep) {
            return;
        }
        if self.item_style && self.selections_drawn && drawing.selected_filling {
            draw.whole_selected.insert(id);
        }
        if self.item_outline && draw.outline {
            draw.outlined.insert(id);
        }
    }

    /// `item` is being built behind the frames and has nothing to show
    /// yet (gpu_scene.rs `built_behind`): a box in the waiting colour, as
    /// an item waiting its turn to be built.
    fn waits_behind(
        &mut self,
        draw: &mut crate::gpu::WorldDraw,
        item: &operandi_core::Item,
        matrix: glam::DMat4,
    ) {
        if !self.hide_restoring(item.id) {
            box_strokes(
                item.mesh.bounds(),
                matrix,
                box_colour(self.waiting_wire),
                &mut draw.overlay.edges,
            );
        }
        self.gpu_memory.fill.behind(item.mesh.polygon_count());
    }

    /// Whether `item`, a big mesh (gpu_scene.rs `OWN_SPACE_POLYGONS`: it
    /// has draw calls of its own), lies wholly outside this view
    /// (out_of_view.rs). Never while the view draws shadows, which an item
    /// out of view may cast into it, nor in the Advanced style, whose
    /// displacement moves a surface out of its mesh's box.
    fn out_of_view(
        &self,
        draw: &crate::gpu::WorldDraw,
        group: crate::gpu::LookGroup,
        item: &operandi_core::Item,
        matrix: glam::DMat4,
    ) -> bool {
        let look = match group {
            crate::gpu::LookGroup::Active => &draw.looks[0],
            crate::gpu::LookGroup::Inactive => &draw.looks[1],
            crate::gpu::LookGroup::Hidden => return false,
        };
        let out = item.mesh.polygon_count() >= crate::gpu_scene::OWN_SPACE_POLYGONS
            && !draw.shadows
            && look.style != crate::view_display::Style::Advanced
            && !crate::gpu_scene::reference_drawing()
            && item
                .mesh
                .bounds()
                .is_some_and(|(lo, hi)| out_of_view::out_of_view(&draw.camera, lo, hi, matrix));
        if out {
            out_of_view::count_left_out();
        }
        out
    }

    /// Whether `item`, unselected (VP-04/05: a selected or remembered
    /// item is in the Active group), covers under `TINY_POINTS` across
    /// in this view (out_of_view.rs `too_small`), so is left undrawn
    /// (O9). Never while the view draws shadows (a sliver can cast a long
    /// one) or in the Advanced style (displacement leaves the box).
    fn too_small(
        &self,
        draw: &crate::gpu::WorldDraw,
        group: crate::gpu::LookGroup,
        item: &operandi_core::Item,
        matrix: glam::DMat4,
    ) -> bool {
        let tiny = group == crate::gpu::LookGroup::Inactive
            && !draw.shadows
            && draw.looks[1].style != crate::view_display::Style::Advanced
            && !crate::gpu_scene::reference_drawing()
            && item
                .mesh
                .bounds()
                .is_some_and(|(lo, hi)| out_of_view::too_small(&draw.camera, lo, hi, matrix));
        if tiny {
            out_of_view::count_tiny_left_out();
        }
        tiny
    }

    fn hide_restoring(&self, id: u64) -> bool {
        self.viewport_preferences.items_over_card_memory
            == crate::viewport_preferences::ItemsOverMemory::DontShow
            && self.gpu_memory.restoring.contains(&id)
    }

    /// Items that draw as wire instead of being built: boxed ones,
    /// muscles, and ones waiting their turn. True when `item` was one.
    fn draws_stand_in(
        &mut self,
        draw: &mut crate::gpu::WorldDraw,
        item: &operandi_core::Item,
        matrix: glam::DMat4,
        pass: &ItemPass,
    ) -> bool {
        let waiting_wire = self.waiting_wire;
        let muscle_wire = self.muscle_wire;
        let &ItemPass { remembered, .. } = pass;
        if self.sets.boxed.contains(&item.id) {
            if self.hides_stand_ins() && self.gpu_memory.stand_ins.contains(&item.id) {
                return true;
            }
            box_strokes(
                item.mesh.bounds(),
                matrix,
                self.box_colour_of(item.id),
                &mut draw.overlay.edges,
            );
            return true;
        }
        // MU-41: a muscle shows as wire, so the skin over it is
        // what you see.
        if let Some(&color) = muscle_wire.get(&item.id) {
            wire_strokes(&item.mesh, matrix, color, &mut draw.overlay.edges);
            return true;
        }
        // An item not built yet waits as a box once this
        // frame has built for long enough (gpu_memory.rs
        // `Fill`); the meshes being edited never wait.
        let waits = !pass.ready_ids.contains(&item.id)
            && remembered != Some(item.id)
            && !self.resident_cache.holds(item.id)
            && !self.gpu_memory.fill.admit();
        // How far the view has filled in (its loading bar).
        self.gpu_memory.fill.count(item.mesh.polygon_count(), waits);
        if waits && !self.hide_restoring(item.id) {
            box_strokes(
                item.mesh.bounds(),
                matrix,
                box_colour(waiting_wire),
                &mut draw.overlay.edges,
            );
        }
        waits
    }

    /// The selected polygons that tint `item`'s geometry: (whole item,
    /// polygons, their symmetry half), or none when nothing fills.
    fn picked_fill(
        &mut self,
        item: &operandi_core::Item,
        selection: &operandi_core::Selection,
        item_picked: &std::collections::HashSet<u64>,
    ) -> Option<PickedFill> {
        let mirror_faces = self.mirror_faces;
        let item_style = self.item_style;
        let selections_drawn = self.selections_drawn;
        // Show Selections (Viewport Properties > Visibility).
        let shows_filling = selections_drawn && self.display.settings.drawing.selected_filling;
        (shows_filling
            && ((selection.mode == Mode::Item
                && item_style
                && item_picked.contains(&owner(item.id)))
                || (selection.mode == Mode::Polygon
                    && selection.tag.is_none()
                    && !selection.faces_of(item.id).is_empty())))
        .then(|| {
            // Every polygon selected (Select All): the item draws as a
            // whole selected one does in Item mode, its selection applied
            // on the graphics card, so nothing is built or sent. Built
            // selected, a 20-million-triangle mesh took 25 to 40 seconds
            // in one frame and sent 12 GB to the card (huge-scene
            // baseline, 2026-12-06). The list holds each polygon once, so
            // its length says whether it holds them all.
            let every = selection.mode == Mode::Polygon
                && selection.faces_of(item.id).len() == item.mesh.polygon_count();
            let faces = if selection.mode == Mode::Polygon && !every {
                self.resident_cache
                    .picked_set(item.id, selection.faces_of(item.id))
            } else {
                Default::default()
            };
            // Symmetry pairs belong to the primary.
            let mirror = if selection.item == Some(item.id) {
                std::sync::Arc::new(mirror_faces.clone())
            } else {
                Default::default()
            };
            let picked: PickedFill = (selection.mode == Mode::Item || every, faces, mirror);
            picked
        })
    }

    /// Fade Wireframe on Small Polygons: the corners of a dense inactive
    /// mesh's box show where it is.
    fn mark_dense_mesh(
        &self,
        draw: &mut crate::gpu::WorldDraw,
        group: crate::gpu::LookGroup,
        item: &operandi_core::Item,
        matrix: glam::DMat4,
    ) {
        let r = self.r;
        // An inactive mesh whose polygons are too small on screen
        // for their wire keeps only its sharp edges and open borders
        // (not its contour any more, Jason 2026-12-02); the corners
        // of its box show where it is (Fade Wireframe on Small
        // Polygons, Jason 2026-11-13).
        let inactive = &draw.looks[1];
        if group == crate::gpu::LookGroup::Inactive
            && inactive.fade_small_wire
            && inactive.style != crate::view_display::Style::Wireframe
            && inactive.overlay != crate::view_display::Overlay::None
            && item.mesh.polygon_count() >= DENSE_BOX_POLYGONS
            && let Some((lo, hi)) = item.mesh.bounds()
            && too_dense_for_wire(
                &self.camera.projector(r),
                lo,
                hi,
                matrix,
                item.mesh.polygon_count(),
            )
        {
            box_corner_strokes(
                lo,
                hi,
                matrix,
                crate::theme::viewport::dense_mesh_box(),
                &mut draw.overlay.edges,
            );
        }
    }

    /// A big scene uploads as it builds and gives the built lists back.
    /// Returns how many of `draw.items` the graphics card now has.
    fn upload_built(
        &mut self,
        draw: &mut crate::gpu::WorldDraw,
        mut sent: usize,
        active_ids: &std::collections::HashSet<u64>,
    ) -> usize {
        // A big scene's first frame (or a rebuild of everything:
        // a material or colour change) uploads as it goes and
        // gives the built lists back, instead of holding every
        // item's until the frame is drawn (big-scene-perf,
        // 2026-11-29: the lists were over half its memory).
        if self.resident_cache.pending_bytes() > crate::gpu_scene::RELEASE_BYTES
            && let Some(gpu) = self.viewport_gpu.as_mut()
        {
            gpu.upload(&draw.items[sent..]);
            self.resident_cache.release(
                |id, generation| gpu.holds(id, generation),
                active_ids,
                crate::gpu_memory::list_budget(),
            );
            for (id, _, geometry, ..) in &mut draw.items[sent..] {
                if let Some(now) = self.resident_cache.geometry(*id) {
                    *geometry = now;
                }
            }
            sent = draw.items.len();
        }
        sent
    }

    /// The pointer's marks on `item`: the whole-item rollover, the polygon
    /// under the pointer, and the material group a dragged material would
    /// land on.
    fn add_item_rollovers(
        &self,
        draw: &mut crate::gpu::WorldDraw,
        group: crate::gpu::LookGroup,
        item: &operandi_core::Item,
        matrix: glam::DMat4,
        smooth: &Option<crate::subdivision_view::Surface>,
    ) {
        let hover = self.hover;
        let polygon_rollovers = self.polygon_rollovers;
        let item_style = self.item_style;
        let item_outline = self.item_outline;
        let whole_rollover = self.whole_rollover;
        if whole_rollover == Some(owner(item.id)) {
            if item_style {
                draw.whole_rollover.insert(item.id);
            }
            if item_outline {
                draw.outlined_rollover.insert(item.id);
            }
        }
        // The rollover lies on the smooth surface: a patch
        // item's is made when the pointer first rests on it.
        let on_surface = |cache: &crate::subdivision_view::SubdivisionCache| {
            smooth.clone().or_else(|| {
                operandi_core::subdivision::slot_has_smooth(&item.mesh)
                    .then(|| cache.get(item))
                    .flatten()
            })
        };
        if let Some((id, f, _)) = hover
            && id == item.id
            && self.editor.session.live.is_none()
            && polygon_rollovers
        {
            draw.overlay_look = group;
            let face = f as usize;
            let colour = crate::theme::viewport::polygon_rollover(&item.mesh, face);
            let tint_in_surface = draw.tint_hovered_face(item.id, face, colour);
            crate::gpu_scene::rollover(
                item,
                matrix,
                face,
                on_surface(self.subdivision_cache).as_deref(),
                !tint_in_surface,
                &mut draw.overlay,
            );
        }
        // MeshBlend strips (#114) and the hovered Rig Clay region.
        if let Some(faces) = self.strips.faces(item.id) {
            draw.overlay_look = group;
            let mut marks: Vec<_> = faces.iter().collect();
            marks.sort_unstable_by_key(|(f, _)| **f);
            for (&f, &color) in marks {
                crate::gpu_scene::highlight(
                    item,
                    matrix,
                    f,
                    smooth.as_deref(),
                    color,
                    Some(color),
                    &mut draw.overlay,
                );
            }
        }
        // MSS-90: a picked selection row's edges and points.
        if self.strips.item == Some(item.id)
            && !(self.strips.edges.is_empty() && self.strips.points.is_empty())
        {
            draw.overlay_look = group;
            crate::gpu_scene::selection_op_marks(
                item,
                matrix,
                &self.strips.edges,
                &self.strips.points,
                self.strips.line_colour,
                &mut draw.overlay,
            );
        }
        // PB-110: the material group a dragged material would
        // land on, highlighted as a whole.
        if let Some(drop) = &self.preset_browser.drop_hover
            && drop.item == item.id
        {
            draw.overlay_look = group;
            let smooth = on_surface(self.subdivision_cache);
            for &f in &drop.faces {
                crate::gpu_scene::rollover(
                    item,
                    matrix,
                    f,
                    smooth.as_deref(),
                    true,
                    &mut draw.overlay,
                );
            }
        }
    }

    /// Each active mesh's point dots, depth-tested on the graphics card
    /// instead of a ray cast per point per frame.
    fn add_point_dots(
        &mut self,
        draw: &mut crate::gpu::WorldDraw,
        selection: &operandi_core::Selection,
        pass: &ItemPass,
    ) {
        let display_scene = self.display_scene;
        let resident = self.resident;
        let mirror_vertices = self.mirror_vertices;
        let radii = self.radii;
        let &ItemPass {
            live,
            ref active_items,
            ..
        } = pass;
        let topology = draw.topology;
        let shows_vertex_selection = selection.mode == Mode::Vertex && self.selections_drawn;
        for item in active_items
            .iter()
            .map(|&i| &display_scene.items[i])
            // A Static Mesh has no points to show or select (HS-13), and
            // reading them would open its packed form every frame.
            .filter(|i| {
                resident.contains(&i.id) && !self.gpu_memory.unloaded(i.id) && !i.is_static_mesh()
            })
        {
            let Some(matrix) = self.orbit_items.matrix(display_scene, item.id) else {
                continue;
            };
            let (item, matrix) = self.placed(item, matrix);
            // Stored point selections belong to Vertex mode (SEL-017/018),
            // including the Vertex mode chosen by an inferring tool.
            let selected = if shows_vertex_selection {
                selection.vertices_of(item.id)
            } else {
                &[]
            };
            let mirror = if !selected.is_empty() && selection.item == Some(item.id) {
                mirror_vertices.iter().copied().collect()
            } else {
                Default::default()
            };
            let (dots, generation, placement) = self.resident_cache.dots(
                item,
                matrix,
                selection.mode == Mode::Vertex,
                self.display.draws_points(selection.mode),
                // LCK-23: locked points show in Vertex and Edge mode.
                matches!(selection.mode, Mode::Vertex | Mode::Edge),
                selected,
                &mirror,
                radii,
                live,
                &|| self.subdivision_cache.shown_points(item),
                topology.then(|| {
                    let (eye, _, _, forward) = self.camera.basis();
                    crate::gpu_scene::TopologyDots {
                        color: crate::theme::color(crate::theme::ColorId::TopoVertices),
                        hide_back: self
                            .viewport_preferences
                            .topology_hide_back_points
                            .then(|| {
                                let perspective =
                                    self.camera.view == crate::camera::View::Perspective;
                                (if perspective { eye } else { forward }, perspective)
                            }),
                    }
                }),
            );
            // Selected points come last (six corners each); only
            // Vertex mode draws every selected one.
            let mut xray_from = u32::MAX;
            if !selected.is_empty() {
                let n = item.mesh.vertices.len();
                let mut seen = vec![false; n];
                let selected_count = selected
                    .iter()
                    .filter(|&&v| {
                        (v as usize) < n && !std::mem::replace(&mut seen[v as usize], true)
                    })
                    .count();
                xray_from = (dots.len().saturating_sub(selected_count * CORNERS_PER_DOT)) as u32;
            }
            draw.dots
                .push((item.id, generation, dots, placement, xray_from));
        }
    }

    /// Edge mode: the active items' creased, locked and selected edges,
    /// depth-tested on the graphics card like the points.
    fn add_edge_mode_edges(
        &mut self,
        draw: &mut crate::gpu::WorldDraw,
        selection: &operandi_core::Selection,
        pass: &ItemPass,
    ) {
        let display_scene = self.display_scene;
        let resident = self.resident;
        let selections_drawn = self.selections_drawn;
        let shows_selections = selections_drawn;
        // Edge mode: the active item's creased and selected edges,
        // depth-tested on the graphics card like the points (a CPU
        // hidden-line test needs the picking surface, which a drag
        // changes every frame). The pre-highlighted edge stays on
        // the CPU path below.
        let active = pass.active_items.iter().map(|&i| &display_scene.items[i]);
        for item in active.filter(|i| {
            selection.mode == Mode::Edge
                && resident.contains(&i.id)
                && !self.gpu_memory.unloaded(i.id)
        }) {
            let Some(matrix) = self.orbit_items.matrix(display_scene, item.id) else {
                continue;
            };
            let (item, matrix) = self.placed(item, matrix);
            // On the smooth surface where the edge has one (the
            // cage floats off it), else on the cage.
            let weights: BTreeMap<(u32, u32), f32> = item
                .mesh
                .attributes
                .creases
                .iter()
                .map(|c| {
                    (
                        (c.a.min(c.b), c.a.max(c.b)),
                        c.weight.clamp(-1., 1.).abs() as f32,
                    )
                })
                .filter(|&(_, w)| w > 0.)
                .collect();
            let selected: std::collections::BTreeSet<(u32, u32)> = selection
                .edges_of(item.id)
                .iter()
                .filter(|_| shows_selections)
                .map(|&(a, b)| (a.min(b), a.max(b)))
                .collect();
            // LCK-23: locked edges in the locked colour.
            let locked: std::collections::BTreeSet<(u32, u32)> = if self.show_locked {
                operandi_core::Protection::of(&item.mesh, &item.elements)
                    .map(|p| {
                        p.locked_edges()
                            .iter()
                            .copied()
                            .filter(|&(a, b)| !p.edge_hidden(a, b))
                            .collect()
                    })
                    .unwrap_or_default()
            } else {
                Default::default()
            };
            let wanted = weights
                .keys()
                .copied()
                .chain(selected.iter().copied())
                .chain(locked.iter().copied())
                .collect();
            let paths = crate::subdivision_view::edge_segments(
                self.subdivision_cache,
                item,
                matrix,
                &wanted,
            );
            let out = &mut draw.overlay.edges;
            for (edge, segments) in &paths {
                if let Some(&w) = weights.get(edge) {
                    for &(pa, pb) in segments {
                        crate::gpu_scene::stroke_width(
                            out,
                            pa,
                            pb,
                            WEIGHTED_EDGE_WIDTH[0] + WEIGHTED_EDGE_WIDTH[1] * w,
                            palette::edge_weight().gamma_multiply(
                                WEIGHTED_EDGE_BRIGHTNESS[0] + WEIGHTED_EDGE_BRIGHTNESS[1] * w,
                            ),
                        );
                    }
                }
            }
            for (edge, segments) in &paths {
                if locked.contains(edge) {
                    for &(pa, pb) in segments {
                        crate::gpu_scene::stroke_width(
                            out,
                            pa,
                            pb,
                            HIGHLIGHT_EDGE_WIDTH,
                            palette::locked(),
                        );
                    }
                }
            }
            for (edge, segments) in &paths {
                if selected.contains(edge) {
                    for &(pa, pb) in segments {
                        // No dark backing under selected edges
                        // (Jason 2026-11-22: it read as a wireframe
                        // outline around the selection). The 2 pt
                        // line (2 device px standard, 4 on Retina)
                        // fully covers the 1-device-pixel plain wire
                        // (`plain_wire_width`).
                        crate::gpu_scene::stroke_width(
                            out,
                            pa,
                            pb,
                            HIGHLIGHT_EDGE_WIDTH,
                            palette::selection(),
                        );
                        crate::gpu_scene::stroke_width(
                            &mut draw.xray_edges,
                            pa,
                            pb,
                            HIGHLIGHT_EDGE_WIDTH,
                            palette::selection(),
                        );
                    }
                }
            }
        }
    }

    /// Tag selection modes: the selected regions' outline in the selection
    /// colour, depth-tested like selected edges.
    fn add_tag_outline(
        &mut self,
        draw: &mut crate::gpu::WorldDraw,
        selection: &operandi_core::Selection,
    ) {
        let display_scene = self.display_scene;
        let resident = self.resident;
        if selection.tag.is_some()
            && selection.mode == Mode::Polygon
            && let Some(item) = display_scene.items.iter().find(|i| {
                Some(i.id) == selection.item
                    && resident.contains(&i.id)
                    && !self.gpu_memory.unloaded(i.id)
            })
            && let Some(matrix) = self.orbit_items.matrix(display_scene, item.id)
        {
            let (item, matrix) = self.placed(item, matrix);
            let wanted = crate::tag_mode_ui::outline(
                item,
                &selection.faces,
                self.editor.history.history_serial,
            );
            let paths = crate::subdivision_view::edge_segments(
                self.subdivision_cache,
                item,
                matrix,
                &wanted,
            );
            for (_, segments) in &paths {
                for &(pa, pb) in segments {
                    let out = &mut draw.overlay.edges;
                    crate::gpu_scene::stroke_width(
                        out,
                        pa,
                        pb,
                        TAG_OUTLINE_WIDTH,
                        palette::selection(),
                    );
                    crate::gpu_scene::stroke_width(
                        &mut draw.xray_edges,
                        pa,
                        pb,
                        HIGHLIGHT_EDGE_WIDTH,
                        palette::selection(),
                    );
                }
            }
        }
    }
}

#[cfg(test)]
mod selected_set_tests {
    use super::selected_set;

    /// A selection of `count` items, ids 1..=count, the last the primary.
    fn selection(count: u64) -> operandi_core::Selection {
        let mut selection = operandi_core::Scene::default().selection;
        selection.also = (1..count).collect();
        selection.item = Some(count);
        selection
    }

    #[test]
    fn the_set_answers_as_has_item_does() {
        let selection = selection(50);
        let set = selected_set(&selection);
        for id in 0..60 {
            assert_eq!(set.contains(&id), selection.has_item(id), "item {id}");
        }
    }

    /// Timing probe for huge-scene B2: the per-frame "is it selected?"
    /// decision for 100,000 items, none and all selected. Run with
    /// `cargo test --release -p operandi-app -- selected_set_time --ignored --nocapture`.
    #[test]
    #[ignore = "timing probe"]
    fn selected_set_time() {
        let items = 100_000;
        for selected in [0, items] {
            let selection = selection(selected);
            let start = std::time::Instant::now();
            let set = selected_set(&selection);
            let hits = (1..=items).filter(|id| set.contains(id)).count();
            let new = start.elapsed();
            let start = std::time::Instant::now();
            let old_hits = (1..=items).filter(|&id| selection.has_item(id)).count();
            let old = start.elapsed();
            assert_eq!(hits, old_hits);
            println!("B2 {items} items, {selected} selected: per item {old:.2?}, set {new:.2?}");
        }
    }
}
