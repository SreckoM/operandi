//! Drawing one 3D view: the scene, wireframes and overlays, the live tool's
//! handles and falloff, rollovers, and the view's own menu and messages.
use super::*;

use std::collections::{BTreeMap, BTreeSet};

/// Projected meshes and the marks shared by projected and resident geometry.
struct ProjectedView {
    triangles: Vec<gpu::Vertex>,
    edges: Vec<gpu::Vertex>,
    hover: Option<(u64, u32, f64)>,
    polygon_rollovers: bool,
    mirror_vertices: BTreeSet<u32>,
    mirror_faces: BTreeSet<u32>,
    item_style: bool,
    item_outline: bool,
    whole_rollover: Option<u64>,
    wide_wire: bool,
    strips: view_projected::StripMarks,
}

/// Item sets and their drawing attributes for one resident frame.
struct ResidentView {
    whole: Option<(operandi_core::Item, glam::DMat4)>,
    boxes: super::replica_view::DrawBoxes,
    instancers: view_item_sets::InstancerDraw,
    instanced: super::instance_batches::Gathered,
    held: BTreeSet<u64>,
    waiting_wire: Color32,
    muscle_wire: BTreeMap<u64, Color32>,
    radii: [f32; 2],
    selections_drawn: bool,
}

/// Keep the scene variants alive through drawing so borrowed geometry remains valid.
struct ViewSceneSnapshots {
    preview: Option<Scene>,
    mesh_stack: Option<Scene>,
    /// The pose Storm's picture shows while it is behind (#1229).
    storm: Option<Scene>,
    lod: Option<(Scene, std::sync::Arc<BTreeSet<u64>>)>,
    boxed: Option<Scene>,
}

impl ViewSceneSnapshots {
    fn display<'a>(&'a self, source: &'a Scene) -> &'a Scene {
        self.boxed
            .as_ref()
            .or_else(|| self.lod.as_ref().map(|(scene, _)| scene))
            .or(self.preview.as_ref())
            .or(self.mesh_stack.as_ref())
            .or(self.storm.as_ref())
            .unwrap_or(source)
    }

    fn lod_boxes(&self) -> Option<&BTreeSet<u64>> {
        self.lod.as_ref().map(|(_, boxes)| boxes.as_ref())
    }
}

/// Layers and work-plane information prepared before mesh projection.
struct ViewBackground {
    sky: Option<crate::environment_gpu::SkyDraw>,
    env_light: Option<(
        gpu::EnvLook,
        std::sync::Arc<crate::environment_gpu::SkyPicture>,
    )>,
    picture: Option<crate::storm_gpu::ViewportPicture>,
    backdrops: crate::backdrop_gpu::Frame,
    plane: u8,
    grids: Vec<grid::PlaneGrid>,
    grid_label: String,
}

/// A composed viewport image, with geometry kept alive through submission.
struct ViewImage<'a> {
    resident_on: bool,
    held: &'a BTreeSet<u64>,
    triangles: &'a [gpu::Vertex],
    edges: &'a [gpu::Vertex],
    grids: &'a [grid::PlaneGrid],
    backdrops: &'a crate::backdrop_gpu::Frame,
    sky: Option<crate::environment_gpu::SkyDraw>,
    world: Option<gpu::WorldDraw>,
    picture: Option<crate::storm_gpu::ViewportPicture>,
}

/// Just the app fields needed for submission, while the scene stays borrowed.
struct ViewRenderTarget<'a> {
    gpu: &'a mut gpu::ViewportGpu,
    resident_cache: &'a mut gpu_scene::Resident,
    last_drawable: &'a mut [u32; 2],
    diagnostics: Option<(&'a app_environment::AppEnvironment, &'a str)>,
    scene: &'a Scene,
    backdrop_images: &'a backdrop_ui::Images,
    sky_cache: &'a environment_gpu::SkyCache,
}

impl ViewRenderTarget<'_> {
    fn paint(
        self,
        ctx: &Context,
        painter: &Painter,
        view: u32,
        r: Rect,
        instancers: view_item_sets::InstancerDraw,
        image: ViewImage<'_>,
    ) {
        let Self {
            gpu,
            resident_cache,
            last_drawable,
            diagnostics,
            scene,
            backdrop_images,
            sky_cache,
        } = self;
        let ViewImage {
            resident_on,
            held,
            triangles,
            edges,
            grids,
            backdrops,
            sky,
            world,
            picture,
        } = image;
        if resident_on {
            gpu.retain_resident(held);
        }
        view_item_sets::retain_instancer_lists(&instancers, gpu);
        instancers.keep(ctx);
        // A painted image's changed tiles (undo, redo, UV-view
        // strokes) go into the texture the views already have.
        for (key, rect, rgba) in resident_cache.take_painted_patches() {
            gpu.patch_painted(key, rect, &rgba);
        }
        let scale = ctx.pixels_per_point();
        let drawable = [
            (r.width() * scale).round() as u32,
            (r.height() * scale).round() as u32,
        ];
        if let Some((environment, adapter)) = diagnostics
            && *last_drawable != drawable
        {
            let record = serde_json::json!({"logical_viewport":[r.width(),r.height()],"framebuffer_viewport":drawable,"pixels_per_point":scale,"native_pixels_per_point":ctx.input(|i|i.viewport().native_pixels_per_point),"gpu":adapter,"msaa_samples":gpu.sample_count(),"typography":crate::typography::diagnostics(ctx)});
            let _ = std::fs::write(environment.paths().runtime_viewport(), record.to_string());
            *last_drawable = drawable;
        }
        let texture = gpu.draw(
            view,
            drawable,
            triangles,
            edges,
            grids,
            backdrops,
            sky.as_ref(),
            world.as_ref(),
            picture.as_ref(),
        );
        // The card holds the geometry now: its lists go back
        // (gpu_scene.rs `release`), but for the meshes being edited.
        // The frame's own references first.
        drop(world);
        if resident_on && resident_cache.lists_held() {
            let active = scene.shown_active_meshes().into_iter().collect();
            resident_cache.release(
                |id, generation| gpu.holds(id, generation),
                &active,
                crate::gpu_memory::list_budget(),
            );
        }
        gpu.retain_backdrops(&backdrop_images.keys());
        gpu.retain_skies(&sky_cache.keys());
        painter.image(
            texture,
            r,
            Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
            Color32::WHITE,
        );
    }
}

impl Operandi {
    /// One view's toolbar, drawing and input. The view being drawn has its
    /// camera in `self.camera` (views.rs swaps the others in). A passive
    /// view (not the active one) draws but takes no input.
    pub(crate) fn view_ui(&mut self, ui: &mut Ui) {
        // Each view kind draws with its stock scheme (colors-2026-11-16
        // section 3): perspective and camera views, or Top/Front/Side.
        let _scheme = theme::viewport::use_scheme(if self.camera.view == View::Perspective {
            theme::viewport::ViewScheme::Perspective
        } else {
            theme::viewport::ViewScheme::Orthographic
        });
        self.sync_layer_locator();
        // Graphics memory (gpu_memory.rs) is read before the view builds
        // geometry, not only after the frame: a scene just opened then has
        // its heaviest items planned as stand-ins instead of every item
        // built first (big-scene-perf: ALab ran past 150 GB on its first
        // frame). The watch asks at most every quarter second.
        self.watch_gpu_memory();
        // A big scene fills in over frames (gpu_memory.rs `Fill`).
        let view_started = std::time::Instant::now();
        self.gpu_memory
            .fill
            .begin(self.mcp.capturing() || self.playblasting());
        let ctx = ui.ctx().clone();
        let (response, status_in_view) = self.layout_view(ui);
        self.paint_scene_view(ui, &ctx, &response, view_started);
        self.finish_view_ui(ui, &ctx, &response, status_in_view);
    }

    fn layout_view(&mut self, ui: &mut Ui) -> (egui::Response, bool) {
        // The message line sits under Tool Properties when that is
        // docked; then the view keeps its full height.
        let status_in_view = !self.layouts.message_line_here || self.status.starts_with("Help:");
        let status_height = if self.status.starts_with("Help:") {
            140.
        } else if status_in_view {
            24.
        } else {
            0.
        };
        let (r, response) = ui.allocate_exact_size(
            vec2(
                ui.available_width(),
                (ui.available_height() - status_height).max(1.),
            ),
            Sense::click_and_drag(),
        );
        self.viewport_rect = r;
        self.keep_world_scale(r);
        self.sync_camera_view(r);
        // A wheel move in Camera view is written once the view holds
        // still: come back then even if nothing else repaints.
        if let Some(wait) = self.camera_view_settle_in() {
            ui.ctx().request_repaint_after(wait);
        }
        // A texture's shader compiling in the background: look again
        // soon, so it shows when ready without a pointer move.
        if self.viewport_gpu.as_ref().is_some_and(|g| g.compiling()) {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(30));
        }
        (response, status_in_view)
    }

    fn paint_scene_view(
        &mut self,
        ui: &mut Ui,
        ctx: &Context,
        response: &egui::Response,
        view_started: std::time::Instant,
    ) {
        let r = response.rect;
        let painter = ui.painter_at(r);
        let background = self.paint_view_background_layers(ctx, &painter, r);
        let mut instancers = view_item_sets::InstancerDraw::take(ctx);
        let view = instancers.begin_view(self);
        let snapshots = self.view_scene_snapshots(ctx, view);
        let display_scene = snapshots.display(&self.editor.scene);
        // The picking surface is built only when something this frame
        // needs it (a drag on a large mesh changes it every frame, and
        // nothing picks during the drag).
        let surface_cell: std::cell::OnceCell<std::sync::Arc<picking::Surface>> =
            Default::default();
        let surface_cache = &self.surface_cache;
        let subdivision_cache = &self.subdivision_cache;
        let surface = || {
            surface_cell
                .get_or_init(|| surface_cache.get(display_scene, subdivision_cache))
                .clone()
        };
        // Items drawn from geometry kept on the graphics card
        // (gpu_scene.rs): all visible items, except while a Cone or
        // Ellipsoid preview replaces the scene and except an item a
        // primitive tool is drawing.
        let resident_on =
            (self.viewport_gpu.is_some() || self.force_resident) && snapshots.preview.is_none();
        // Only primitive tools draw their item specially (new polygons in
        // the handle color, flat previews); transform tools like Move use
        // the cached path, rebuilt when the mesh changes during a drag.
        let live_item = self.primitive_live_item(display_scene);
        // CP-D01: items whose Display Visible is No (or under No (Hide
        // Children)) leave the view; empty in the common case.
        let mut orbit_items = std::mem::take(&mut self.resident_cache.orbit_items);
        orbit_items.prepare(self, display_scene, live_item, resident_on);
        let display_hidden = &orbit_items.hidden;
        let resident = &orbit_items.resident;
        let items = view_projected::ProjectedItems {
            display_scene,
            r,
            surface_cell: &surface_cell,
            resident,
            display_hidden,
            orbit_items: &orbit_items,
            active_now: &orbit_items.active,
            live_item,
        };
        let projected = self.project_view_geometry(&items, response.hover_pos());
        let mut resident_view =
            self.resident_view(instancers, &items, snapshots.lod_boxes(), resident_on);
        let world = resident_on.then(|| {
            view_world::WorldFrame {
                editor: &self.editor,
                camera: &self.camera,
                display: &self.display,
                volumes: &mut self.volumes,
                splat_clouds: &mut self.splat_clouds,
                resident_cache: &mut self.resident_cache,
                replica_boxes: std::mem::take(&mut resident_view.boxes.lists),
                instanced: &resident_view.instanced,
                instance_refused: &mut resident_view.instancers.batches.refused,
                gpu_memory: &mut self.gpu_memory,
                viewport_gpu: &mut self.viewport_gpu,
                subdivision_cache: &self.subdivision_cache,
                viewport_preferences: &self.viewport_preferences,
                selection_preferences: &self.selection_preferences,
                navigation: &self.navigation,
                preset_browser: &self.preset_browser,
                mesh_items_preferences: &self.mesh_items_preferences,
                anim_ui: &self.anim_ui,
                show_locked: self.show_locked,
                orbit_items: &orbit_items,
                display_scene,
                r,
                ctx,
                view_started,
                env_light: &background.env_light,
                whole: &resident_view.whole,
                resident,
                held: &resident_view.held,
                boxed: &resident_view.boxes.items,
                box_colors: resident_view.boxes.colors,
                waiting_wire: resident_view.waiting_wire,
                muscle_wire: &resident_view.muscle_wire,
                hover: projected.hover,
                polygon_rollovers: projected.polygon_rollovers,
                mirror_vertices: &projected.mirror_vertices,
                mirror_faces: &projected.mirror_faces,
                item_style: projected.item_style,
                item_outline: projected.item_outline,
                whole_rollover: projected.whole_rollover,
                strips: &projected.strips,
                selections_drawn: resident_view.selections_drawn,
                wide_wire: projected.wide_wire,
                radii: resident_view.radii,
            }
            .build()
        });
        let mut world = world;
        let (picture, triangles) =
            self.prepare_live_view_layers(world.as_mut(), background.picture, projected.triangles);
        if let Some(gpu) = &mut self.viewport_gpu {
            let target = ViewRenderTarget {
                gpu,
                resident_cache: &mut self.resident_cache,
                last_drawable: &mut self.last_drawable,
                diagnostics: (self.drawing_view == self.active_view)
                    .then_some((&self.environment, self.gpu.as_str())),
                scene: &self.editor.scene,
                backdrop_images: &self.backdrop_images,
                sky_cache: &self.sky_cache,
            };
            target.paint(
                ctx,
                &painter,
                self.drawing_view,
                r,
                resident_view.instancers,
                ViewImage {
                    resident_on,
                    held: &resident_view.held,
                    triangles: &triangles,
                    edges: &projected.edges,
                    grids: &background.grids,
                    backdrops: &background.backdrops,
                    sky: background.sky,
                    world,
                    picture,
                },
            );
        } else {
            resident_view.instancers.keep(ctx);
        }
        self.paint_view_overlays(
            ui,
            ctx,
            response,
            background.plane,
            &background.grid_label,
            view_components::ComponentOverlay {
                painter: &painter,
                r,
                display_scene,
                surface: &surface,
                resident,
                mirror_vertices: &projected.mirror_vertices,
                hover_pos: response.hover_pos(),
                // TL-71: a playblast records the view without its overlays.
                hud: !self.playblasting(),
            },
        );
        self.resident_cache.orbit_items = orbit_items;
    }

    fn paint_view_overlays(
        &self,
        ui: &mut Ui,
        ctx: &Context,
        response: &egui::Response,
        plane: u8,
        grid_label: &str,
        components: view_components::ComponentOverlay<'_>,
    ) {
        let r = response.rect;
        let painter = components.painter;
        let display_scene = components.display_scene;
        let hud = components.hud;
        if hud {
            self.draw_view_hud(ui, ctx, painter, r);
        }
        self.draw_component_overlays(&components);
        self.draw_pointer_feedback(ui, painter, response, r);
        self.draw_plane_widget(painter, r, plane);
        self.draw_height_handle(painter, r);
        self.draw_view_information(painter, r, plane, grid_label, display_scene);
        self.draw_tool_overlays(ui, painter, response, r);
        self.draw_channel_haul_overlay(painter, r);
    }

    fn view_scene_snapshots(
        &mut self,
        ctx: &Context,
        view: &mut super::replica_view::ReplicaView,
    ) -> ViewSceneSnapshots {
        // Version-local immutable projected snapshot; GPU depth resolves occlusion.
        // A numeric tool's preview (Cone, Ellipsoid, the Shapes) stands
        // in for the scene; otherwise the Mesh Stack (MO-01): items with a
        // stack show its result, the mesh in Edit Base Mesh its Base
        // Mesh (MO-27). Frame All reads the same (`shown_display`).
        let preview_snapshot = self.editor.tool_preview_display();
        let mesh_stack_snapshot = preview_snapshot
            .is_none()
            // MU-71: muscles wobble live here, and only here.
            .then(|| self.muscle_live.display(&self.editor, ctx))
            .flatten();
        // A Storm view draws from the scene its picture shows while that
        // is behind (storm_pose.rs, #1229).
        let storm_snapshot = (preview_snapshot.is_none() && mesh_stack_snapshot.is_none())
            .then(|| self.storm_pose(self.drawing_view))
            .flatten();
        let display_scene = preview_snapshot
            .as_ref()
            .or(mesh_stack_snapshot.as_ref())
            .or(storm_snapshot.as_ref())
            .unwrap_or(&self.editor.scene);
        // G8 RP-3: Replicators' copies draw as wire boxes unless this
        // view's Replicators option shades them.
        // RP2-Q11: Instancers' viewport level of detail (proxy, box or
        // point past their distance from this view's eye).
        let lod_snapshot =
            view.lod
                .shown(display_scene, self.camera.basis().0, self.editor.revision);
        let display_scene = lod_snapshot
            .as_ref()
            .map_or(display_scene, |(scene, _)| scene);
        let boxed = view.boxed(self, display_scene);
        ViewSceneSnapshots {
            preview: preview_snapshot,
            mesh_stack: mesh_stack_snapshot,
            storm: storm_snapshot,
            lod: lod_snapshot,
            boxed,
        }
    }

    fn paint_view_background_layers(
        &mut self,
        ctx: &Context,
        painter: &Painter,
        r: Rect,
    ) -> ViewBackground {
        self.paint_view_background(painter, r);
        // HDRI stage 2: the environment's picture, drawn on the card
        // over the gradient above (gradient-only skies keep that path).
        let sky = (self.display.settings.drawing.background
            == view_display::Background::Environment)
            .then(|| self.sky_draw(ctx))
            .flatten();
        // HDRI stage 3: an environment picture lights the Advanced style.
        let env_light = self.env_light(ctx);
        let picture = self.live_view_picture(ctx, r);
        let (backdrops, placeholders) = self.backdrop_frame(r);
        self.draw_backdrop_placeholders(painter, r, &placeholders);
        let plane = self.actual_plane();
        let plane_center = self.workplane_center();
        let (grids, grid_label) = self.view_grids(ctx, r, plane, plane_center);
        ViewBackground {
            sky,
            env_light,
            picture,
            backdrops,
            plane,
            grids,
            grid_label,
        }
    }

    fn project_view_geometry(
        &self,
        items: &view_projected::ProjectedItems<'_>,
        hover_pos: Option<Pos2>,
    ) -> ProjectedView {
        let r = items.r;
        let faces = self.projected_faces(items);
        let clay = self.view_clay_marks(items.display_scene, hover_pos, r);
        let hover = if clay.is_some() {
            None
        } else {
            self.view_hover(hover_pos, items)
        };
        let drop_flags = self.material_drop_flags(items.display_scene);
        // Polygons pre-highlight in Polygon and Item modes, and in every
        // component mode with Closest rollovers.
        let polygon_rollovers =
            matches!(self.editor.scene.selection.mode, Mode::Polygon | Mode::Item)
                || self.closest_rollovers();
        // Symmetry: the mirror half of the selection draws dimmer.
        let (mirror_vertices, mirror_faces) = self
            .editor
            .scene
            .symmetry_secondary(self.editor.active_symmetry());
        // The display styles' colours, read once per frame.
        let item_picked: std::collections::HashSet<u64> =
            self.editor.scene.selected_items().into_iter().collect();
        // Item mode pre-highlights the pointer's whole item, not the
        // polygon under it; a selected item keeps showing selected.
        let whole_rollover = hover
            .and_then(|(i, _, _)| self.whole_item_rollover(i))
            .filter(|i| !item_picked.contains(i));
        // UIC-316: with Item Highlight Outline a selected (or rolled
        // over) item shows only its silhouette (drawn by gpu.rs), no
        // tint; the Style choices keep the fill and selection wire.
        let item_style = self.selection_preferences.item_highlight.style();
        let item_outline = self.selection_preferences.item_highlight.outline();
        let polygon_rollovers = polygon_rollovers && self.editor.scene.selection.mode != Mode::Item;
        let strips =
            clay.unwrap_or_else(|| self.view_strip_marks(items.display_scene, hover_pos, r));
        let (triangles, outlines) = self.projected_geometry(
            items,
            &faces,
            &view_projected::Highlights {
                hover,
                drop_flags: &drop_flags,
                polygon_rollovers,
                mirror_faces: &mirror_faces,
                item_style,
                item_picked: &item_picked,
                whole_rollover,
                strips: &strips,
            },
        );
        let wide_wire = self.wireframe_view();
        let edges = outlines.tessellate(&self.camera, r, wide_wire);
        #[cfg(test)]
        if self.drawing_view == self.active_view && PROJECTED_VERTEX_COUNTS.get().is_some() {
            PROJECTED_VERTEX_COUNTS.set(Some([triangles.len(), edges.len()]));
        }
        ProjectedView {
            triangles,
            edges,
            hover,
            polygon_rollovers,
            mirror_vertices,
            mirror_faces,
            item_style,
            item_outline,
            whole_rollover,
            wide_wire,
            strips,
        }
    }

    fn resident_view(
        &self,
        mut instancers: view_item_sets::InstancerDraw,
        items: &view_projected::ProjectedItems<'_>,
        lod_boxes: Option<&std::collections::BTreeSet<u64>>,
        resident_on: bool,
    ) -> ResidentView {
        // The cached items for this view, and the rollover overlay.
        // A component transform moving the whole mesh together draws the
        // mesh as it was before the drag through the drag's map, so
        // nothing is rebuilt per frame (`whole_mesh_drag`).
        // Locked or hidden geometry stays put while the rest moves, so
        // such a mesh can't be drawn through one matrix (LCK-20).
        let whole = resident_on
            .then(|| self.whole_mesh_drag(items.display_scene))
            .flatten()
            .filter(|(base, _)| base.elements.is_empty());
        crate::gpu_scene::set_show_locked(self.show_locked);
        // HT-5/HT-6: the geometry carries the tints some view shows
        // (it is shared by every view); each view's look picks its own.
        crate::gpu_scene::set_tints(self.view_tints());
        // Graphics memory stand-ins, Instancer copies this view
        // doesn't shade and so on draw as boxes (view_item_sets.rs).
        let view = instancers.views.entry(self.drawing_view).or_default();
        let boxes = view.draw_boxes(self, items, resident_on, lod_boxes, &mut instancers.boxes);
        // Instancer copies drawn by instancing (instance_batches.rs).
        let mode = self.editor.inferred_mode();
        let mode = mode.unwrap_or(self.editor.scene.selection.mode);
        let instanced = view_item_sets::instanced_copies(
            &mut instancers.batches,
            &self.display,
            mode,
            items.display_scene,
            (items.resident, &boxes.items),
        );
        let stand_ins = &self.gpu_memory.stand_ins;
        let held = view_item_sets::held_items(items.resident, stand_ins, &instanced);
        // The wire of an item waiting to be built (its box;
        // gpu_memory.rs `Fill`).
        let waiting_wire = self.plain_wire_as(false);
        let muscle_wire = self.muscle_wires(items.display_scene, items.active_now);
        let radii = self.point_radii();
        // Show Selections as drawn now (off while a brush hides it).
        let selections_drawn = self.shows_selections();
        ResidentView {
            whole,
            boxes,
            instancers,
            instanced,
            held,
            waiting_wire,
            muscle_wire,
            radii,
            selections_drawn,
        }
    }

    fn finish_view_ui(
        &mut self,
        ui: &mut Ui,
        ctx: &Context,
        response: &egui::Response,
        status_in_view: bool,
    ) {
        let r = response.rect;
        if self.status.starts_with("Help:") {
            egui::ScrollArea::vertical()
                .id_salt("command-help-status")
                .max_height(130.)
                .show(ui, |ui| {
                    ui.add(Label::new(&self.status).wrap());
                });
        } else if status_in_view {
            ui.add(Label::new(&self.status).truncate());
        }
        // The header's buttons float over the view's top edge, drawn
        // after (so over) the 3D view; presses on them stay theirs.
        let pane = ui.max_rect();
        self.view_dot(ui, self.drawing_view, r, pane);
        self.view_header(ui, r);
        if !self.view_passive {
            self.viewport_input(ui, response, r);
        }
        self.selection_context_menu(ui, ctx);
        if !self.view_passive {
            self.modeling_menu(ui);
        }
    }

    /// Transparency: Handles. Where a surface hides a handle (its middle,
    /// at the action centre's depth), it draws at this opacity. Not while
    /// a drag changes the scene: the picking surface is stale then and
    /// rebuilding it every frame costs too much on large meshes.
    /// The item a primitive tool draws itself (new polygons in the handle
    /// colour, flat previews) instead of from the graphics card: the
    /// tool's item, only while the view shows that item's own mesh. A
    /// Mesh Stack item shows its stack's result, whose polygons aren't the
    /// tool's, so it stays on the graphics card with no new-polygon
    /// colour. Drawn here instead, a 1.5M-polygon stack result was
    /// projected on the CPU every frame and coloured all new (Steve's
    /// ToroidalDwarrowdelf with the Cube tool, 2026-11-29).
    pub(crate) fn primitive_live_item(&self, display_scene: &operandi_core::Scene) -> Option<u64> {
        let id = self
            .editor
            .session
            .live
            .as_ref()
            .filter(|l| l.tool.is_primitive())
            .and_then(|l| l.base.active().map(|b| b.id))?;
        let shown = display_scene.item(id)?;
        let own = self.editor.scene.item(id)?;
        operandi_core::MeshSlot::same(&shown.mesh, &own.mesh).then_some(id)
    }
    pub(crate) fn handle_fade(&self, a: Pos2, b: Pos2, r: Rect) -> f32 {
        let xray = self.handle_preferences.xray_opacity();
        let Some(center) = self
            .editor
            .session
            .live
            .as_ref()
            .and_then(|l| l.action_frame)
            .map(|f| f.center)
            .filter(|_| xray < 1. && self.navigation.is_none())
        else {
            return 1.;
        };
        let (o, d) = self.camera.ray(a.lerp(b, 0.5), r);
        let at = o + d * (center - o).dot(d);
        let surface = self.pick_surface();
        if surface.visible(&self.camera, at, r) {
            1.
        } else {
            xray
        }
    }
    /// What the views need baked into their shared geometry.
    pub(crate) fn view_tints(&self) -> crate::gpu_scene::Tints {
        use crate::gpu_scene::VertexMapFill;
        let displays = || std::iter::once(&self.display).chain(self.displays.values());
        let drawings = || displays().map(|d| &d.settings.drawing);
        let show_map = displays().any(|display| {
            [true, false].into_iter().any(|active| {
                display
                    .group(active)
                    .is_some_and(|group| group.style == crate::view_display::Style::VertexMap)
            })
        });
        let selected = &self.editor.selected_weight_map;
        crate::gpu_scene::Tints {
            weights: drawings()
                .any(|d| d.weights)
                .then(|| selected.clone())
                .flatten(),
            vertex_map: show_map.then(|| {
                selected
                    .clone()
                    .map_or(VertexMapFill::First, VertexMapFill::Weight)
            }),
            distortion: drawings().any(|d| d.distortion),
            checker: drawings().any(|d| d.checker),
        }
    }
}

impl Operandi {
    /// A material dragged from the preset browser highlights the material
    /// group it would land on (PB-110): that item's polygons, flagged.
    fn material_drop_flags(
        &self,
        display_scene: &operandi_core::Scene,
    ) -> Option<(u64, Vec<bool>)> {
        let h = self.preset_browser.drop_hover.as_ref()?;
        let item = display_scene.item(h.item)?;
        let mut flags = vec![false; item.mesh.faces.len()];
        for &f in &h.faces {
            if let Some(flag) = flags.get_mut(f) {
                *flag = true;
            }
        }
        Some((h.item, flags))
    }
}
