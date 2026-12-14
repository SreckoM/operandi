//! A release in a 3D view: the gesture in progress finishes. Was an arm of
//! `viewport_input` (untangle batch 7).
use super::*;

impl Operandi {
    pub(super) fn pointer_released(&mut self, ui: &Ui, r: Rect, pos: Pos2, button: PointerButton) {
        if std::mem::take(&mut self.modeling_menu_pressed) {
            self.modeling_menu_requested = true;
        }
        if button == PointerButton::Primary && self.drop_drag.is_some() {
            self.drop_release(ui.ctx(), pos, r);
            ui.ctx().request_repaint();
            return;
        }
        let Some(mut g) = self.navigation.take() else {
            return;
        };
        if g.button != button {
            self.navigation = Some(g);
            return;
        }
        // NAV-07 box zoom finishes on release.
        if let input::GestureKind::Navigate(kind) = g.kind {
            self.navigation_release(kind, g.start, pos, r);
            // The first orbit drag offers Trackball Rotation
            // (trackball_offer.rs).
            if kind == input::NavigationKind::Orbit && g.start.distance(pos) > 2. {
                self.orbited(ui.input(|i| i.time));
            }
            // Orbit Momentum: an Alt+Cmd orbit let go while the pointer
            // still moves throws the view. The release's own place counts
            // as the drag's last move.
            if kind == input::NavigationKind::Orbit {
                let now = ui.input(|i| i.time);
                if pos != g.last {
                    let first = g.last == g.start;
                    self.note_orbit_place(ui.ctx(), first, now, pos);
                }
                self.throw_orbit(ui.ctx(), now, pos, g.modifiers);
            }
        }
        if let input::GestureKind::Pose(d) = &g.kind {
            let d = d.clone();
            self.pose_release(&d);
            self.release_pointer();
            ui.ctx().request_repaint();
            return;
        }
        if let input::GestureKind::Skeleton(d) = &g.kind {
            let d = d.clone();
            self.skeleton_release(&d);
            self.release_pointer();
            ui.ctx().request_repaint();
            return;
        }
        if let input::GestureKind::SolidSketch(d) = &mut g.kind {
            let start = g.start;
            self.solid_sketch_drag(d, start, pos, r);
            let d = d.clone();
            self.solid_sketch_release(&d, start, pos);
            self.release_pointer();
            ui.ctx().request_repaint();
            return;
        }
        if let input::GestureKind::CenterGrip(drag) = g.kind {
            self.end_center_grip(drag, pos, r);
            ui.ctx().request_repaint();
            return;
        }
        if let input::GestureKind::CenterDrag { height_from } = g.kind {
            self.center_drag_move(height_from, pos, r);
            self.end_center_drag();
            ui.ctx().request_repaint();
            return;
        }
        if let input::GestureKind::PenDrag { .. } | input::GestureKind::PenOffset { .. } = g.kind {
            self.i2_gesture_ticket = None;
            self.snap_session = Default::default();
            self.snap_marker = None;
            self.snap_reticle = None;
            ui.ctx().request_repaint();
            return;
        }
        if matches!(g.kind, input::GestureKind::WeldDrag) {
            self.weld_release(pos, g.start, r);
            ui.ctx().request_repaint();
            return;
        }
        self.finish_gesture(ui, r, pos, button, g);
        // The press is over: the next change is a new tweak.
        self.release_pointer();
        self.snap_session = Default::default();
        self.snap_marker = None;
        self.snap_reticle = None;
        self.i2_gesture_ticket = None;
    }

    /// The released gesture's last step: its final move, then what its
    /// kind does on release.
    fn finish_gesture(
        &mut self,
        ui: &Ui,
        r: Rect,
        pos: Pos2,
        button: PointerButton,
        mut g: input::Navigation,
    ) {
        if matches!(g.kind, input::GestureKind::Blocked)
            && button == PointerButton::Primary
            && g.modifiers.is_none()
            && g.start.distance(pos) < 3.
            && g.start.distance(g.last) < 3.
            && self
                .editor
                .session
                .reduction
                .as_ref()
                .is_some_and(|r| !r.initialized())
        {
            let succeeded = self.run_ok(Command::InitializeReduction);
            if succeeded {
                self.status = self.reduction_status();
            }
        }
        if let input::GestureKind::Lasso(path, middle) = &mut g.kind {
            path.push(pos);
            if g.start.distance(pos) < 1. && path.iter().all(|p| p.distance(g.start) < 1.) {
                self.run(Command::EndSelection { cancel: true });
                if !*middle && !self.mouse_region_click(g.start, r) {
                    self.selection_context_requested = true;
                }
            } else {
                self.finish_lasso(path, *middle, g.modifiers, r);
            }
        }
        if let input::GestureKind::ScreenFalloffDraw { start, path } = &mut g.kind {
            let start = *start;
            self.screen_falloff_drag(start, path, pos, r);
            self.screen_falloff_release();
        }
        if let input::GestureKind::SketchStroke(stroke) = &mut g.kind {
            self.sketch_stroke_move(stroke, pos, true);
        } else {
            self.gesture_move(&g, pos, r);
        }
        ui.ctx().request_repaint();
        // PF-11a: a still left click with Radial Align sets its centre.
        if let input::GestureKind::Handle(axis, _, Tool::RadialAlign) = g.kind
            && is_off_handle(axis)
            && button == PointerButton::Primary
            && g.modifiers.is_none()
            && g.start.distance(pos) < click_finish::CLICK_SLOP
            && g.start.distance(g.last) < click_finish::CLICK_SLOP
        {
            self.radial_align_click(g.start, r);
        }
        // UIC-78: a plain click (no drag) finishes a numeric
        // session that waits for Apply.
        if let input::GestureKind::Numeric(drag) = &g.kind
            && button == PointerButton::Primary
            && g.modifiers.is_none()
            && g.start.distance(pos) < click_finish::CLICK_SLOP
            && g.start.distance(g.last) < click_finish::CLICK_SLOP
        {
            self.click_finish_numeric(drag);
        }
        if let input::GestureKind::Utility(drag) = &g.kind {
            self.utility_release(drag, pos, r);
        }
        if let input::GestureKind::Slice(drag) = &g.kind {
            self.slice_release(drag);
        }
        if let input::GestureKind::Duplicate(drag) = &g.kind {
            self.path_tool_release(drag, r);
        }
        if let input::GestureKind::Haul(drag) = &mut g.kind {
            self.haul_move(drag, pos);
            let drag = drag.clone();
            self.haul_release(&drag, pos, r);
        }
        if let input::GestureKind::Draw(d) = &mut g.kind {
            let start = g.start;
            self.draw_release(d, start, pos, r);
        }
        if matches!(g.kind, input::GestureKind::Select) {
            self.run(Command::EndSelection { cancel: false });
            // #55: an item press let go over the Items list
            // drops the selected items there. #82: only a
            // press that landed on an item; one on empty
            // space (Shift or not) carries nothing.
            if self.editor.scene.selection.mode == Mode::Item
                && std::mem::take(&mut self.select_press_hit)
                && !r.contains(pos)
                && self.editor.session.live.is_none()
            {
                self.drop_items_from_view(pos);
            }
        }
        // Each transform drag is its own undo step; the tool
        // stays active (Jason, 2026-11-03).
        self.finish_edge_extend_drag(&g);
        if let input::GestureKind::Handle(_, _, tool) = g.kind
            && tool.is_transform()
        {
            if g.modifiers.ctrl
                && g.modifiers.shift
                && self.editor.scene.selection.mode == Mode::Vertex
            {
                // UIC-224: the release's final sample can change the copy's
                // transform after the frame's initial history sample.
                self.record_tool_values(true);
            }
            self.run(Command::CommitTransformStep);
        }
        if matches!(g.kind, input::GestureKind::Handle(..)) {
            self.release_drag_readout(ui.ctx().input(|i| i.time));
        }
        if let input::GestureKind::Handle(id, _, _) = g.kind {
            self.finish_precision_handle(id);
        }
        if let input::GestureKind::Handle(_, _, tool) = g.kind
            && tool.is_bevel()
        {
            self.bevel_dragged = true;
        }
        // TWK-24: each Tweak drag is one undo step; a click
        // that didn't move records nothing.
        if let input::GestureKind::Tweak { pick, .. } = g.kind {
            // TP-30: a pen drag with a weld waiting is one
            // move-and-weld edit instead.
            if !(self.topology_pen_open() && self.pen_tweak_release(pick)) {
                self.run(Command::CommitTransformStep);
            }
        }
        // SC-90: one stroke, one undo step.
        match g.kind {
            input::GestureKind::Sculpt => self.finish_sculpt_stroke(),
            input::GestureKind::Paint => self.finish_paint_stroke(),
            input::GestureKind::PaintSize { .. } => self.paint_size_release(),
            input::GestureKind::SculptSize { .. } => self.sculpt_adjust_release(true, g.start, pos),
            input::GestureKind::SculptStrength { .. } => {
                self.sculpt_adjust_release(false, g.start, pos)
            }
            input::GestureKind::FalloffSteps { layer, start } => {
                self.falloff_steps_release(layer, start, g.start, pos)
            }
            _ => {}
        }
    }
}
