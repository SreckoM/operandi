//! The points and edges a 3D view draws over the active meshes with the
//! painter: loose points, the point or edge under the pointer, and Edge
//! mode's weighted and selected edges where the graphics card didn't draw
//! them. Was a section of `view_ui` (untangle batch 7).
use super::*;

/// The width of a selected, locked or pre-highlighted edge, in points.
pub(super) const HIGHLIGHT_EDGE_WIDTH: f32 = 2.;
/// EW-08: a weighted edge's brightness, as [at no weight, added at full
/// weight].
pub(super) const WEIGHTED_EDGE_BRIGHTNESS: [f32; 2] = [0.35, 0.65];
/// EW-08: a weighted edge's width, as [at no weight, added at full weight].
pub(super) const WEIGHTED_EDGE_WIDTH: [f32; 2] = [1.5, 2.];
/// A highlighted cage edge is cut into this many pieces, each hidden or
/// shown on its own, so an edge half behind the mesh draws half.
const HIDDEN_LINE_STEPS: u32 = 32;

/// The frame's facts the component overlays read.
pub(super) struct ComponentOverlay<'a> {
    pub painter: &'a Painter,
    pub r: Rect,
    /// The scene as drawn (a tool's preview or a Mesh Stack's result).
    pub display_scene: &'a operandi_core::Scene,
    /// The picking surface, built on first use.
    pub surface: &'a dyn Fn() -> std::sync::Arc<picking::Surface>,
    /// Items the graphics card draws: it drew their points and edges too.
    pub resident: &'a operandi_core::fxhash::FxHashSet<u64>,
    /// The symmetry half of the selected points, drawn dimmer.
    pub mirror_vertices: &'a std::collections::BTreeSet<u32>,
    pub hover_pos: Option<Pos2>,
    /// Off during a playblast: nothing draws.
    pub hud: bool,
    /// The graphics card drew the simulated points (particle_gpu.rs).
    pub points_drawn: bool,
}

impl Operandi {
    /// Whether this frame looks for the point or edge under the pointer.
    /// Item and Polygon modes draw neither here (`view_hover` lights their
    /// rollover), and nothing pre-highlights while the view orbits, pans or
    /// zooms. The search ran on every frame anyway, so an orbit without a
    /// tool dropped from 10 to 90 ms a frame wherever the pointer passed
    /// over the copies of a scene with 88,667 of them.
    pub(super) fn hovers_points_or_edges(&self) -> bool {
        let mode = self.editor.scene.selection.mode;
        (matches!(mode, Mode::Vertex | Mode::Edge) || self.closest_rollovers())
            && self.editor.session.live.is_none()
            && self.rollovers_on()
            && !self
                .navigation
                .as_ref()
                .is_some_and(|g| matches!(g.kind, input::GestureKind::Navigate(_)))
    }
    /// Every shown active mesh's points and edges (multi_active.rs).
    pub(super) fn draw_component_overlays(&self, frame: &ComponentOverlay) {
        if self.advanced_widgets_hidden() || self.cycles_hides_overlays() {
            return;
        }
        let ComponentOverlay {
            r,
            display_scene,
            surface,
            hover_pos,
            hud,
            ..
        } = *frame;
        let hovered_component = if self.hovers_points_or_edges() {
            hover_pos.and_then(|p| self.rollover_component_on(p, r, &surface()))
        } else {
            None
        };
        // Every shown active mesh draws its points and edges
        // (multi_active.rs).
        // A set, for the same reason as `active_ids` above.
        let mut shown_active: std::collections::HashSet<u64> = self
            .editor
            .scene
            .shown_active_meshes()
            .into_iter()
            .collect();
        if !hud {
            shown_active.clear();
        }
        // The drawn scene's meshes: a Mesh Stack's geometry at the
        // selected row while selecting on it (MSS-31). A Static Mesh has
        // no points or edges to show (HS-13), and reading them would open
        // its packed form every frame.
        for item in display_scene.items.iter().filter(|i| {
            shown_active.contains(&i.id) && !i.is_static_mesh() && !self.gpu_memory.unloaded(i.id)
        }) {
            self.draw_loose_points(frame, item, hovered_component);
            self.draw_hovered_edge(frame, item, hovered_component);
            if display_scene.selection.mode == Mode::Edge {
                self.draw_edge_mode_edges(frame, item, hovered_component);
            }
        }
    }

    /// A mesh's loose points, its selected points, and the point under the
    /// pointer. An item on the graphics card had all but the rollover
    /// drawn there.
    fn draw_loose_points(
        &self,
        frame: &ComponentOverlay,
        item: &operandi_core::Item,
        hovered_component: Option<(u64, Component)>,
    ) {
        let ComponentOverlay {
            painter,
            r,
            display_scene,
            surface,
            resident,
            mirror_vertices,
            ..
        } = *frame;
        let s = &display_scene.selection;
        let project = |p| self.camera.project(p, r).map(|p| p.0);
        // Find loose points once per snapshot, not by scanning
        // every element for every point in surface/edge modes.
        let all_points = self.display.draws_points(s.mode);
        // Drawn on the graphics card (all but the rollover): then
        // only the rollover point is looked at here, instead of
        // every point and polygon on every frame.
        let on_gpu = resident.contains(&item.id);
        let count = item.mesh.vertices.len();
        let candidates: Vec<usize> = if on_gpu {
            match hovered_component {
                Some((id, Component::Vertex(h))) if id == item.id && (h as usize) < count => {
                    vec![h as usize]
                }
                _ => Vec::new(),
            }
        } else {
            (0..count).collect()
        };
        let needs_masks = !on_gpu && !candidates.is_empty();
        let used_mask = (needs_masks && s.mode != Mode::Vertex && !all_points).then(|| {
            let mut used = vec![false; count];
            for face in &item.mesh.faces {
                for &v in &face.vertices {
                    used[v as usize] = true;
                }
            }
            used
        });
        let around = (!needs_masks && !candidates.is_empty()).then(|| item.mesh.point_faces());
        let connected = |i: usize| {
            if s.mode == Mode::Vertex || all_points {
                false
            } else if let Some(used) = &used_mask {
                used[i]
            } else {
                around.as_ref().is_some_and(|a| !a.of(i as u32).is_empty())
            }
        };
        // The point selection is remembered outside Vertex mode (SEL-017/018).
        let selected = if s.mode == Mode::Vertex {
            s.vertices_of(item.id)
        } else {
            &[]
        };
        let selected_mask =
            (needs_masks && !selected.is_empty()).then(|| selected_vertex_mask(count, selected));
        let is_selected = |i: usize| match &selected_mask {
            Some(mask) => mask[i],
            None => selected.contains(&(i as u32)),
        };
        let shown = (!candidates.is_empty()).then(|| self.shown_points(item));
        for i in candidates {
            let v = shown.as_ref().map_or(item.mesh.vertices[i], |s| s[i]);
            let selected_i = is_selected(i);
            // MV-C03: with Show Vertices off, Vertex mode draws
            // only the selected and pre-highlighted points.
            let hovered = matches!(hovered_component,Some((id,Component::Vertex(v))) if id==item.id&&v==i as u32);
            if !hovered && connected(i) {
                continue;
            }
            if s.mode == Mode::Vertex && !all_points && !selected_i && !hovered {
                continue;
            }
            if surface().visible(&self.camera, display_scene.world_point(item.id, v), r)
                && let Some(p) = project(display_scene.world_point(item.id, v))
            {
                painter.circle_filled(
                        p,
                        if selected_i {
                            self.selection_preferences.selected_point_radius()
                        } else {
                            self.selection_preferences.point_radius()
                        },
                        if matches!(hovered_component,Some((id,Component::Vertex(v))) if id==item.id&&v==i as u32) {palette::rollover()}
                        else if selected_i && display_scene.selection.item == Some(item.id) && mirror_vertices.contains(&(i as u32)) {
                            palette::mirror_selection()
                        } else if selected_i {
                            palette::selection()
                        } else {
                            palette::vertex()
                        },
                    );
            }
        }
    }

    /// Closest rollovers outside Edge mode: the edge under the pointer, on
    /// top (Edge mode draws its own, `draw_edge_mode_edges`).
    fn draw_hovered_edge(
        &self,
        frame: &ComponentOverlay,
        item: &operandi_core::Item,
        hovered_component: Option<(u64, Component)>,
    ) {
        let ComponentOverlay {
            painter,
            r,
            display_scene,
            ..
        } = *frame;
        let s = &display_scene.selection;
        let project = |p| self.camera.project(p, r).map(|p| p.0);
        if s.mode != Mode::Edge
            && let Some((id, Component::Edge(a, b))) = hovered_component
            && id == item.id
            && let Ok(matrix) = display_scene.world_matrix(item.id)
        {
            // On the smooth surface where the edge borders one.
            let wanted = [(a.min(b), a.max(b))].into();
            for (_, segments) in crate::subdivision_view::edge_segments(
                &self.subdivision_cache,
                item,
                matrix,
                &wanted,
            ) {
                for (wa, wb) in segments {
                    if let (Some(pa), Some(pb)) = (project(wa), project(wb)) {
                        painter.line_segment(
                            [pa, pb],
                            Stroke::new(HIGHLIGHT_EDGE_WIDTH, palette::rollover()),
                        );
                    }
                }
            }
        }
    }

    /// Edge mode's edges: the weighted ones, then the selected and
    /// pre-highlighted ones.
    fn draw_edge_mode_edges(
        &self,
        frame: &ComponentOverlay,
        item: &operandi_core::Item,
        hovered_component: Option<(u64, Component)>,
    ) {
        let ComponentOverlay {
            painter,
            r,
            display_scene,
            surface,
            resident,
            ..
        } = *frame;
        let s = &display_scene.selection;
        let segment = |a, b, color: Color32, width: f32| {
            // Cut at the near clip, not dropped (as the GPU wire).
            if let Some((a, b)) = self.camera.project_segment(a, b, r) {
                painter.line_segment([a, b], Stroke::new(width, color));
            }
        };
        // EW-08: weighted edges, brighter and wider with weight,
        // then the selected and pre-highlighted edges. On the
        // smooth surface where the edge borders one (the cage
        // floats off it). Items on the graphics card drew the
        // weighted and selected ones above.
        let on_gpu = resident.contains(&item.id);
        let weights: BTreeMap<(u32, u32), f32> = item
            .mesh
            .attributes
            .creases
            .iter()
            .filter(|_| !on_gpu)
            .map(|c| {
                (
                    (c.a.min(c.b), c.a.max(c.b)),
                    c.weight.clamp(-1., 1.).abs() as f32,
                )
            })
            .filter(|&(_, w)| w > 0.)
            .collect();
        let pre = match hovered_component {
            Some((id, Component::Edge(x, y))) if id == item.id => Some((x.min(y), x.max(y))),
            _ => None,
        };
        let selected: std::collections::BTreeSet<(u32, u32)> = s
            .edges_of(item.id)
            .iter()
            .filter(|_| !on_gpu)
            .map(|&(a, b)| (a.min(b), a.max(b)))
            .collect();
        let wanted = weights
            .keys()
            .copied()
            .chain(selected.iter().copied())
            .chain(pre)
            .collect();
        let paths = match display_scene.world_matrix(item.id) {
            Ok(matrix) => crate::subdivision_view::edge_segments(
                &self.subdivision_cache,
                item,
                matrix,
                &wanted,
            ),
            Err(_) => Vec::new(),
        };
        // Hidden-line test on the cage edge's midpoint (the
        // picking surface is the cage).
        let shown = |edge: (u32, u32)| {
            let va = display_scene.world_point(item.id, item.mesh.vertices[edge.0 as usize]);
            let vb = display_scene.world_point(item.id, item.mesh.vertices[edge.1 as usize]);
            surface().visible(&self.camera, va.lerp(vb, 0.5), r)
        };
        for (edge, segments) in &paths {
            if let Some(&w) = weights.get(edge)
                && shown(*edge)
            {
                for &(va, vb) in segments {
                    segment(
                        va,
                        vb,
                        palette::edge_weight().gamma_multiply(
                            WEIGHTED_EDGE_BRIGHTNESS[0] + WEIGHTED_EDGE_BRIGHTNESS[1] * w,
                        ),
                        WEIGHTED_EDGE_WIDTH[0] + WEIGHTED_EDGE_WIDTH[1] * w,
                    );
                }
            }
        }
        for (edge, segments) in &paths {
            let pre = pre == Some(*edge);
            if !pre && !selected.contains(edge) {
                continue;
            }
            let color = if pre {
                palette::rollover()
            } else {
                palette::selection()
            };
            if let [(va, vb)] = segments[..] {
                // A cage edge: hidden-line test along it.
                for step in 0..HIDDEN_LINE_STEPS {
                    let t = step as f64 / HIDDEN_LINE_STEPS as f64;
                    let u = (step + 1) as f64 / HIDDEN_LINE_STEPS as f64;
                    if surface().visible(&self.camera, va.lerp(vb, (t + u) * 0.5), r) {
                        segment(va.lerp(vb, t), va.lerp(vb, u), color, HIGHLIGHT_EDGE_WIDTH);
                    }
                }
            } else if shown(*edge) {
                for &(va, vb) in segments {
                    segment(va, vb, color, HIGHLIGHT_EDGE_WIDTH);
                }
            }
        }
    }
}
