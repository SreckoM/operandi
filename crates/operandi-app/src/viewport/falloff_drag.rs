//! Selection falloff right-drags (Steps and radius) and the falloff drawn on
//! screen: its handles, shape and per-point weights (drawn as surface
//! shading, FS-01).
use super::*;

impl Operandi {
    /// Falloff handles in world space: Linear Start (0) and End (1); Radial
    /// Center (0) and one Size handle per axis (1–3). Jason-specified
    /// on-screen editing (2026-11-02); the reference's pointer behaviour
    /// wasn't measured, so the layout is provisional.
    /// A right-drag on a Selection falloff: one Step per
    /// `FALLOFF_STEP_PIXELS` moved right from the press, fewer to the left,
    /// never below 1. Vertical movement is ignored.
    pub(crate) fn falloff_steps_drag(&mut self, layer: usize, start: u32, from: Pos2, to: Pos2) {
        let moved = ((to.x - from.x) / FALLOFF_STEP_PIXELS).trunc() as i64;
        self.set_falloff_steps(layer, start as i64 + moved);
    }
    /// FO-46 / FO-Q04 default: a right-click that didn't drag adds one Step.
    pub(crate) fn falloff_steps_release(&mut self, layer: usize, start: u32, from: Pos2, to: Pos2) {
        if from.distance(to) < FALLOFF_CLICK_PIXELS {
            self.set_falloff_steps(layer, start as i64 + 1);
        }
    }
    /// FO-Q05: start a Soft Selection Radius drag, measured at the
    /// selection's centre (or the view's target).
    pub(super) fn begin_falloff_radius(
        &mut self,
        layer: usize,
        start: f64,
        _pos: Pos2,
        r: Rect,
    ) -> Option<input::GestureKind> {
        let center = self.transform_handle_center();
        let metres_per_pixel = self.camera.metres_per_pixel(center, r)?;
        self.status = format!(
            "Soft Selection Radius: {} · drag right for more, left for less",
            crate::form::Unit::Distance.format(start)
        );
        Some(input::GestureKind::FalloffRadius {
            layer,
            start,
            metres_per_pixel,
        })
    }
    pub(crate) fn falloff_radius_drag(
        &mut self,
        layer: usize,
        start: f64,
        metres_per_pixel: f64,
        from: Pos2,
        to: Pos2,
    ) {
        let radius = (start + (to.x - from.x) as f64 * metres_per_pixel).max(0.);
        falloff_panel::set_soft_selection_radius(self, layer, radius);
        self.status = format!(
            "Soft Selection Radius: {} · drag right for more, left for less",
            crate::form::Unit::Distance.format(radius)
        );
    }
    pub(super) fn set_falloff_steps(&mut self, layer: usize, steps: i64) {
        let Some((at, f)) = falloff_panel::selection_layer(&self.editor) else {
            return;
        };
        let steps = steps.clamp(1, operandi_core::falloff::MAX_SELECTION_STEPS as i64) as u32;
        if at != layer || steps == f.steps {
            return;
        }
        falloff_panel::set_selection_steps(self, layer, steps);
        self.status =
            format!("Selection falloff Steps: {steps} · drag right for more, left for fewer");
    }
    /// The falloff on screen: its handles, the Linear line or Radial
    /// outline, (Show Edge) the edges it reaches, and the points' weights.
    /// Filled polygons show the weights as surface shading
    /// (`falloff_tint`, FS-01); points the shading can't show keep their
    /// dots (`falloff_dots`).
    pub(super) fn draw_falloff(&self, painter: &egui::Painter, r: Rect) {
        let Some(field) = self.shown_falloff() else {
            return;
        };
        if let Some(shown) = self.falloff_point_weights()
            && let Some(item) = self.editor.scene.item(shown.item)
        {
            let project = |v: u32| {
                let p = item.mesh.vertices.get(v as usize)?;
                let p = self.editor.scene.world_point(item.id, *p);
                self.camera.project(p, r).map(|(q, _)| q)
            };
            let at = |v: u32| shown.weights.get(v as usize).copied().unwrap_or(0.);
            let colour = |w: f32| palette::falloff_weight(w).gamma_multiply(0.25 + 0.75 * w);
            if shown.show_edge {
                for (a, b) in item.mesh.edges() {
                    let w = at(a).min(at(b));
                    if w > 0.
                        && let (Some(qa), Some(qb)) = (project(a), project(b))
                    {
                        painter.line_segment([qa, qb], Stroke::new(1.5_f32, colour(w)));
                    }
                }
            }
            if shown.show_vertex {
                let dots = self.falloff_dots(&item.mesh);
                for v in (0..item.mesh.vertices.len() as u32).filter(|&v| dots[v as usize]) {
                    let w = at(v);
                    if w > 0.
                        && let Some(q) = project(v)
                    {
                        painter.circle_filled(q, 2. + 2. * w, colour(w));
                    }
                }
            }
        }
        self.draw_falloff_shape(painter, r, field);
    }

    /// FS-02: the points whose weight shows as a dot rather than surface
    /// shading: every point in a view drawing the active mesh as
    /// wireframe (no fill to shade), else points on no polygon (curves,
    /// loose points). Tester feedback via Jason, 2026-12-14: shading reads
    /// best on filled views, dots are still needed where nothing is filled.
    pub(crate) fn falloff_dots(&self, mesh: &operandi_core::Mesh) -> Vec<bool> {
        let unfilled = self
            .display
            .group(true)
            .is_none_or(|g| g.style == crate::view_display::Style::Wireframe);
        if unfilled {
            return vec![true; mesh.vertices.len()];
        }
        mesh.used_points().into_iter().map(|used| !used).collect()
    }

    /// The falloff the viewport shows, if any. CS-01: nothing is drawn
    /// for an armed tool.
    fn shown_falloff(&self) -> Option<Falloff> {
        if self.editor.is_armed() || self.editor.active_falloff().is_none() {
            return None;
        }
        self.editor.spatial_falloff
    }

    /// FS-01: the falloff's weights as the views' surface shading, green
    /// (no influence) to red (full influence), in place of the per-point
    /// dots testers found ugly and hard to read (2026-12-14). `None` when
    /// no falloff shows, FO-06 Show Falloffs is off, or FO-47 Show Vertex
    /// is off.
    pub(crate) fn falloff_tint(&self) -> Option<crate::gpu_scene::FalloffTint> {
        let shown = self.falloff_point_weights()?;
        shown.show_vertex.then(|| crate::gpu_scene::FalloffTint {
            item: shown.item,
            weights: shown.weights.into(),
        })
    }

    /// Each point's weight (0 to 1) on the active mesh under the shown
    /// falloff, and its first layer's Show Vertex / Show Edge.
    fn falloff_point_weights(&self) -> Option<FalloffPointWeights> {
        let field = self.shown_falloff()?;
        let stack = self.editor.active_falloff()?;
        // FO-06: View ▸ Show Falloffs turns the weights off.
        if !self.show_falloffs {
            return None;
        }
        let item = self.editor.scene.active()?;
        if item.mesh.vertices.len() > FALLOFF_TINT_POINTS {
            return None;
        }
        // The whole stack, Vertex Map included; weights show 0…1.
        // Point weights come from the tool's starting mesh while it
        // edits, as the tool reads them (worked out once per drag).
        let base = self
            .editor
            .session
            .live
            .as_ref()
            .filter(|l| l.base.item(item.id).is_some())
            .map_or(&self.editor.scene, |l| &l.base);
        let prepared = stack.prepare(base, item.id).unwrap_or_default();
        let inputs = prepared.inputs();
        // FO-47/48 Show Vertex and Show Edge on the first layer.
        let (show_vertex, show_edge) = match field {
            Falloff::SoftSelection(f) => (f.show_vertex, f.show_edge),
            Falloff::Coplanar(f) => (f.show_vertex, f.show_edge),
            _ => (true, false),
        };
        // BF-02: Use World Transforms off reads the item's own space at
        // its world position.
        let own = operandi_core::falloff::own_space(base.world_matrix(item.id).unwrap_or_default());
        // PF-01: only the points the tool moves get weight.
        let acting = stack.acting_points(base, item.id);
        // Positions from the starting mesh too: the weights then hold
        // still through a drag, so the shading costs no rebuild per frame.
        let start = base.item(item.id)?;
        let weights = start
            .mesh
            .vertices
            .iter()
            .enumerate()
            .map(|(i, &v)| {
                if acting
                    .as_ref()
                    .is_some_and(|on| !on.get(i).copied().unwrap_or(false))
                {
                    return 0.;
                }
                let p = base.world_point(item.id, v);
                let own = own.transform_point3(v);
                (stack.weight_at_local(p, own, i as u32, inputs) as f32).clamp(0., 1.)
            })
            .collect();
        Some(FalloffPointWeights {
            item: item.id,
            weights,
            show_vertex,
            show_edge,
        })
    }
}

/// Meshes with more points than this show no falloff weights: working
/// them out runs every frame (the limit the point tints had).
const FALLOFF_TINT_POINTS: usize = 20_000;

/// `falloff_point_weights`: the weights and the first layer's toggles.
struct FalloffPointWeights {
    item: u64,
    weights: Vec<f32>,
    show_vertex: bool,
    show_edge: bool,
}
