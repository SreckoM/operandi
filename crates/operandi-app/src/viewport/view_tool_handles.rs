//! The live tool's handles drawn over a 3D view: arrows, scale boxes,
//! rings, plane circles and the free square, with their tooltips. Was a
//! section of `view_ui` (untangle batch 7).
use super::*;

/// How pale Transform's centre disc is with Translate off (TX-Q6): faint
/// next to the full-white square, so it reads as "no move part".
const PALE_CENTER_ALPHA: f32 = 0.45;

impl Operandi {
    /// Every handle of the live tool: its hover target, tooltip and shape.
    pub(super) fn draw_tool_handles(
        &self,
        ui: &Ui,
        painter: &Painter,
        response: &Response,
        r: Rect,
    ) {
        for (axis, origin, end, label) in self.handles(r) {
            let handle_rect =
                Rect::from_center_size(end, Vec2::splat(self.handle_preferences.point_hit_size));
            if !self.view_passive {
                ui.interact(handle_rect, Id::new(("live-handle", axis)), Sense::hover())
                    .widget_info(|| WidgetInfo::labeled(WidgetType::DragValue, true, &label));
            }
            let hovered = response
                .hover_pos()
                .is_some_and(|p| self.handle_hit(p, r) == Some(axis));
            // MN-09.2: the tooltip shows while hovered, not mid-drag.
            if hovered && self.navigation.is_none() {
                let text = self.handle_tooltip(axis, &label);
                response.clone().on_hover_text(text);
            }
            let dragging = self.navigation.as_ref().is_some_and(|g| match &g.kind {
                input::GestureKind::Handle(id, _, tool) => {
                    *id == axis
                        && (*tool != Tool::VertexSlide
                            || !super::vertex_slide_drag::is_vertex_slide_edge_handle(axis)
                            || self.vertex_slide_edge_still_grabbed(axis))
                }
                input::GestureKind::SessionHandle { id, .. } => *id == axis,
                input::GestureKind::Primitive(primitive_input::Gesture::RadialSide(
                    a,
                    max,
                    _,
                    _,
                )) => 3 + *a * 2 + usize::from(*max) == axis,
                _ => false,
            });
            let fade = self.handle_fade(origin, end, r);
            if self
                .editor
                .session
                .live
                .as_ref()
                .is_some_and(|l| l.tool.card().handles.kind == HandleKind::Spine)
            {
                self.draw_twist_bevel_handle(
                    painter,
                    axis,
                    (origin, end),
                    hovered || dragging,
                    fade,
                    r,
                );
                continue;
            }
            if is_plane_handle(axis) {
                self.draw_plane_handle(painter, axis, r, hovered || dragging, fade);
                continue;
            }
            if axis == FREE_HANDLE {
                self.draw_free_handle(painter, end, hovered || dragging, fade);
                continue;
            }
            let uniform = axis == SCALE_UNIFORM_HANDLE
                && self
                    .editor
                    .session
                    .live
                    .as_ref()
                    .is_some_and(|l| l.tool == Tool::Scale);
            // A blue scale handle (square end) instead of an arrow.
            let scale_look = self
                .editor
                .session
                .live
                .as_ref()
                .is_some_and(|l| scale_look_handle(l.tool, axis));
            // #586 (VS-EDGE-11/13): Vertex Slide's edge arrows are blue
            // arrows, highlighted under the pointer like the others.
            let edge_arrow = super::vertex_slide_drag::is_vertex_slide_edge_handle(axis);
            // VS-EDGE-12: its normal arrow is green.
            let normal_arrow = axis == super::vertex_slide_drag::VERTEX_SLIDE_NORMAL_HANDLE
                && self
                    .editor
                    .session
                    .live
                    .as_ref()
                    .is_some_and(|l| l.tool == Tool::VertexSlide);
            // PF-11a: Radial Align's centre gizmo, X red, Y green, Z blue.
            let radial_arrow = super::radial_align_handles::radial_arrow_axis(axis);
            let color = if normal_arrow && !(hovered || dragging) {
                palette::handles()[1]
            } else if let Some(a) = radial_arrow.filter(|_| !(hovered || dragging)) {
                palette::handles()[a]
            } else {
                self.handle_color(
                    axis,
                    hovered || dragging,
                    uniform || scale_look || edge_arrow,
                )
            };
            let color = color.gamma_multiply(fade);
            if self.editor.session.live.as_ref().is_some_and(|l| {
                let kind = l.tool.card().handles.kind;
                kind == HandleKind::Rings
                    || (kind == HandleKind::Combined && (3..6).contains(&axis))
            }) {
                // #156: a closed ring, no arrowhead; #392: drawn with
                // depth, and its angle marker while dragged.
                self.draw_rotation_ring(painter, axis % 3, r, color);
            } else {
                if uniform {
                    // PH-31: a larger circle for uniform scale; only its
                    // rim takes the hover colour (PH-10).
                    let rim = if hovered || dragging {
                        palette::handle_active()
                    } else {
                        palette::handles()[2]
                    };
                    self.draw_scale_center(painter, end, rim, fade);
                } else if (axis >= 3 && !edge_arrow && !normal_arrow && radial_arrow.is_none())
                    || scale_look
                    || self.editor.session.live.as_ref().is_some_and(|l| {
                        l.tool == Tool::Scale
                            || (axis == 1 && l.tool.card().handles.kind == HandleKind::Pair)
                    })
                {
                    painter.line_segment(
                        [origin, end],
                        Stroke::new(self.handle_preferences.line_width, color),
                    );
                    painter.rect_filled(
                        Rect::from_center_size(
                            end,
                            Vec2::splat(
                                self.handle_preferences.large_point_size() * self.handle_zoom.get(),
                            ),
                        ),
                        0.,
                        color,
                    );
                } else {
                    painter.line_segment(
                        [origin, end],
                        Stroke::new(self.handle_preferences.line_width, color),
                    );
                    handle_arrow_head(painter, origin, end, color);
                }
            }
            // Handle roles stay named for tooltips/accessibility; the
            // viewport draws no ink labels (user correction 2026-10-30).
        }
    }

    /// What a handle's tooltip says: its tool and role, and what Ctrl does
    /// on it (MN-09.1, PH-10).
    fn handle_tooltip(&self, axis: usize, label: &str) -> String {
        let primitive_side = axis >= 3
            && self
                .editor
                .session
                .live
                .as_ref()
                .is_some_and(|l| l.tool.is_primitive());
        // What Ctrl does on this handle; it is read at the press
        // (HM-01/12a).
        let tool = self.editor.session.live.as_ref().map(|l| l.tool);
        let family = match tool {
            Some(Tool::Transform | Tool::EdgeExtend) if axis < 9 => Some(axis / 3),
            Some(Tool::Rotate) if axis < 3 => Some(1),
            Some(Tool::Scale) if axis < 3 => Some(2),
            _ => None,
        };
        let ctrl_hint = if primitive_side {
            ". Ctrl-drag: move the whole shape without resizing. Hold Ctrl as you press; it can't be added mid-drag."
        } else if axis == FREE_HANDLE {
            ". Ctrl-drag: keep to the work-plane axis you head toward first (Rotate: snap to Rotation Snap Angle)."
        } else {
            match family {
                Some(1) => ". Ctrl-drag: turn in steps of Rotation Snap Angle.",
                Some(2) => ". Ctrl-drag: scale all three axes equally.",
                _ => "",
            }
        };
        // PH-10: a plane circle's tooltip says what it does (UIC-05).
        match tool.filter(|_| is_plane_handle(axis)) {
            Some(t) => Self::plane_handle_tooltip(self.plane_tool(t), axis),
            // MN-09.1: the other tools' handles say what they
            // are and what a drag changes.
            None if tool.is_some_and(|t| {
                !t.transforms_items()
                    && !t.is_primitive()
                    && t.card().handles.kind != HandleKind::None
            }) =>
            {
                let t = tool.unwrap();
                format!(
                    "{}{ctrl_hint}",
                    crate::handle_tips::live_tool_tip(t, t.card().handles.kind, axis)
                )
            }
            None => format!(
                "{} {label}{ctrl_hint}",
                tool.map(|t| t.label()).unwrap_or("Handle")
            ),
        }
    }

    /// The free handle: a small square where the axes meet.
    fn draw_free_handle(&self, painter: &Painter, end: Pos2, active: bool, fade: f32) {
        // TX-Q6 (research 9791660): with Translate off, Transform's centre
        // mark is a pale filled disc; a drag there still moves (Haul).
        if self
            .transform_parts_shown()
            .is_some_and(|parts| !parts.translate)
        {
            let fill = if active {
                palette::handle_active()
            } else {
                Color32::WHITE.gamma_multiply(PALE_CENTER_ALPHA)
            };
            let radius = self.handle_preferences.plane_point_size() * self.handle_zoom.get() / 2.;
            painter.circle_filled(end, radius, fill.gamma_multiply(fade));
            return;
        }
        // The free handle: a small square where the axes meet.
        let square = Rect::from_center_size(
            end,
            Vec2::splat(self.handle_preferences.plane_point_size() * self.handle_zoom.get()),
        );
        painter.rect_filled(
            square,
            1.,
            if active {
                palette::handle_active()
            } else {
                Color32::WHITE
            }
            .gamma_multiply(fade),
        );
        painter.rect_stroke(
            square,
            1.,
            Stroke::new(1_f32, Color32::from_gray(40)),
            egui::StrokeKind::Outside,
        );
    }

    /// A handle's colour: the active colour while hovered or dragged, blue
    /// for scale-style handles, else its axis colour.
    fn handle_color(&self, axis: usize, active: bool, blue: bool) -> Color32 {
        if active {
            palette::handle_active()
        } else if blue {
            palette::handles()[2]
        } else {
            palette::handles()[if self.editor.session.live.as_ref().is_some_and(|l| {
                // Handle 0 runs along the normal: blue.
                matches!(
                    l.tool.card().handles.kind,
                    HandleKind::Pair | HandleKind::Normal
                )
            }) {
                if axis == 0 { 2 } else { 0 }
            } else if self
                .editor
                .session
                .live
                .as_ref()
                .is_some_and(|l| l.tool == Tool::Transform)
            {
                axis % 3
            } else if self
                .editor
                .session
                .live
                .as_ref()
                .is_some_and(|l| l.tool == Tool::EdgeExtend)
            {
                // Local handles match Bevel's: red Inset, blue Shift.
                match axis {
                    EXTEND_INSET_HANDLE => 0,
                    EXTEND_SHIFT_HANDLE => 2,
                    a => a % 3,
                }
            } else if axis < 3 {
                axis
            } else {
                (axis - 3) / 2
            }
            .min(2)]
        }
    }
}

/// Whether `tool`'s handle `axis` is drawn as a blue scale handle (a line
/// with a square end) rather than an arrow: Vertex Bevel's Inset, which
/// grows the cap the way a scale does (the maintainer, 2026-11-26).
pub(crate) fn scale_look_handle(tool: Tool, axis: usize) -> bool {
    tool == Tool::VertexBevel && axis == 0
}
