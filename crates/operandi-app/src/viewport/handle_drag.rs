//! Dragging the live tool's handles: the axis, free and off-handle drags,
//! moving the transform centre, axis constraints, and publishing the result
//! to the tool's parameters.
use super::*;

/// PF-04: the smallest Radius a Radial Align drag leaves; 0 would mean
/// "measured" (DP-11) and jump the ring back out.
const RADIAL_DRAG_MIN_RADIUS: f64 = 1e-4;

impl Operandi {
    /// Where a Radial Align Radius drag starts: the typed Radius, or the
    /// radius the tool measures when it is 0 (DP-11), from the session's
    /// starting mesh.
    fn radial_drag_start_radius(&self, radius: f64) -> f64 {
        if radius > 0. {
            return radius;
        }
        let Some(live) = self.editor.session.live.as_ref() else {
            return radius;
        };
        live.base
            .active()
            .and_then(|item| {
                operandi_core::deform_finish::radial_measured_radius(
                    &item.mesh,
                    &live.base.selection,
                )
            })
            .unwrap_or(radius)
    }

    /// The axes a Move's values are along: `basis` (the handle's square
    /// axes), or in Item mode, when a lone child takes the values in its
    /// channels, its parent's world axes at their world length. A world
    /// drag goes into the values through the inverse, so the item stays
    /// under the pointer under a scaled parent (#917).
    pub(crate) fn move_axes(&self, tool: Tool, basis: glam::DMat3) -> glam::DMat3 {
        if matches!(tool, Tool::Move | Tool::Transform) {
            self.editor.handle_channel_axes().unwrap_or(basis)
        } else {
            basis
        }
    }
    /// World origin at the press, including the translation already previewed.
    pub(super) fn move_drag_origin(&self, tool: Tool, delta: DVec3) -> Option<DVec3> {
        let frame = self.transform_handle_frame()?;
        Some(frame.center + self.move_axes(tool, frame.basis) * delta)
    }

    /// The least a Scale handle goes: 0 % for components (GitHub #24),
    /// 0.1 % for items, whose scale can't be zero (IT-04).
    pub(crate) fn scale_floor(&self) -> f64 {
        if self.editor.scene.selection.mode == Mode::Item {
            0.001
        } else {
            0.
        }
    }
    pub(crate) fn update_handle(
        &mut self,
        axis: usize,
        base: Parameters,
        start: Pos2,
        p: Pos2,
        tool: Tool,
        r: Rect,
    ) {
        let Some(base) = self.update_own_handle(axis, base, start, p, tool, r) else {
            return;
        };
        let combined = combined_handles(tool);
        let family = axis / 3;
        let axis = if combined { axis % 3 } else { axis };
        let tool = if combined {
            match family {
                0 => Tool::Move,
                1 => Tool::Rotate,
                _ => Tool::Scale,
            }
        } else {
            tool
        };
        let Some(base) = self.update_off_axis_handle(axis, base, start, p, tool, r) else {
            return;
        };
        // A ring turns about its own axis: an item's gimbal axis in Item
        // mode under the default Action Center (IRS-02).
        let direction = if tool == Tool::Rotate {
            self.ring_axis(axis)
        } else {
            self.handle_axis(axis)
        };
        let (_, right, up, _) = self.camera.basis();
        let screen = vec2(direction.dot(right) as f32, -direction.dot(up) as f32);
        let pixels = (p - start).dot(screen) / screen.length_sq().max(0.001);
        // #40: the arrow stays under the pointer: the distance along its
        // line to where the pointer ray passes. The screen-scaled amount is
        // the fallback for an end-on arrow.
        let origin = if tool == Tool::Move {
            self.move_drag_origin(tool, base.delta)
        } else {
            self.handle_origin.get()
        };
        let amount = origin
            .filter(|_| direction.length() > 1e-9)
            .and_then(|origin| self.camera.axis_drag(origin, direction, start, p, r))
            .map(|t| t / direction.length())
            .unwrap_or(pixels as f64 * self.camera.distance / (r.height() as f64 * 0.9));
        let amount = if tool == Tool::Move {
            let scale = self
                .editor
                .handle_channel_axes()
                .map_or(1., |axes| axes.col(axis).length());
            amount / scale
        } else {
            amount
        };
        let mut params = base;
        let saved_delta = params.delta;
        if combined {
            params.delta = match family {
                1 => params.rotation_delta,
                2 => params.scale_delta,
                _ => params.delta,
            };
        }
        if has_no_axis_drag(tool, axis) {
            return;
        }
        let drag = AxisDragSample {
            axis,
            direction,
            amount,
            pixels: pixels as f64,
            start,
            p,
        };
        self.apply_axis_drag(tool, &drag, &mut params, r);
        if combined && family > 0 {
            if family == 1 {
                params.rotation_delta = params.delta;
            } else {
                params.scale_delta = params.delta;
            }
            params.delta = saved_delta;
        }
        // SN-08: a Move drag's handle snaps to the nearest target; on an
        // axis arrow it stays on that axis (SN2-30b Constraint Snapping).
        let line = (!combined || family == 0).then_some(crate::snapping::MoveConstraint::Axis {
            axis,
            base_delta: saved_delta,
            moved: p - start,
        });
        let params = self.snap_move(tool, params, line, r);
        self.publish_handle_params(tool, params);
    }

    /// Handles that have a drag of their own (free, off, plane, precision,
    /// Twist Bevel's and Edge Extend's local ones). Returns `base` back
    /// when `axis` is none of them.
    fn update_own_handle(
        &mut self,
        axis: usize,
        base: Parameters,
        start: Pos2,
        p: Pos2,
        tool: Tool,
        r: Rect,
    ) -> Option<Parameters> {
        if axis == FREE_HANDLE {
            self.update_free_handle(base, start, p, tool, r);
        } else if is_off_handle(axis) {
            self.update_off_handle(axis, base, start, p, tool, r);
        } else if is_plane_handle(axis) {
            self.update_plane_handle(axis, base, start, p, tool, r);
        } else if precision_handles::is_precision_handle(axis) {
            self.update_precision_handle(axis, base, p, tool, r);
        } else if tool == Tool::TwistBevel {
            self.update_twist_bevel_handle(axis, base, start, p, r);
        } else if tool == Tool::EdgeExtend
            && matches!(axis, EXTEND_INSET_HANDLE | EXTEND_SHIFT_HANDLE)
        {
            self.update_extend_local_handle(axis, base, start, p, r);
        } else if tool == Tool::RadialAlign && super::radial_align_handles::is_radial_handle(axis) {
            // PF-11a: the centre gizmo and the edge point.
            self.update_radial_handle(axis, base, start, p, r);
        } else if tool == Tool::VertexSlide
            && super::vertex_slide_drag::is_vertex_slide_handle(axis)
        {
            // #586: the pressed arrow's edge or normal (vertex_slide_drag.rs).
            self.update_vertex_slide_drag(axis, base, start, p, r);
        } else if tool == Tool::EdgeExtend
            && matches!(
                axis,
                ctrl_shift_drags::EXTEND_ROTATE_FREE | ctrl_shift_drags::EXTEND_SCALE_FREE
            )
        {
            self.update_extend_transform_free(axis, base, start, p);
        } else if tool == Tool::Move && axis == ctrl_shift_drags::VERTEX_EDGE_MOVE {
            self.update_vertex_edge_move(base, start, p, r);
        } else {
            return Some(base);
        }
        None
    }

    /// The handles that aren't an arrow along an axis: Extrude's free
    /// handle, Vertex Bevel's off-handle drag and Scale's uniform handle.
    /// Returns `base` back when `axis` is none of them.
    fn update_off_axis_handle(
        &mut self,
        axis: usize,
        base: Parameters,
        start: Pos2,
        p: Pos2,
        tool: Tool,
        r: Rect,
    ) -> Option<Parameters> {
        if tool == Tool::Extrude && axis == EXTRUDE_FREE_HANDLE {
            // Free movement parallel to the view, at the pivot's depth scale
            // used by the axis handles.
            let (_, right, up, _) = self.camera.basis();
            let scale = self.camera.distance / (r.height() as f64 * 0.9);
            let d = p - start;
            if d == Vec2::ZERO {
                // Nothing moved (a click, or its release): republishing the
                // press's values would take back the in-place extrusion a
                // fresh Extrude's press just made (DT-Q10).
                return None;
            }
            let mut params = base;
            params.extent += (right * d.x as f64 - up * d.y as f64) * scale;
            self.publish_handle_params(tool, params);
            return None;
        }
        if tool == Tool::VertexBevel && axis == VERTEX_BEVEL_FREE_HANDLE {
            // Off the handle: dragging right widens the Inset, left narrows it
            // (Jason's GUI test, 2026-10-31), at the axis handles' scale.
            let pixels = (p.x - start.x) as f64;
            let mut params = base;
            params.inset =
                (params.inset + pixels * self.camera.distance / (r.height() as f64 * 0.9)).max(0.);
            self.publish_handle_params(tool, params);
            return None;
        }
        if tool == Tool::Scale && axis == SCALE_UNIFORM_HANDLE {
            // Right or up enlarges, left or down shrinks; ratios are kept.
            let pixels = ((p.x - start.x) - (p.y - start.y)) as f64;
            let mut params = base;
            // #24: down to 0%. A drag that starts at 0 on every axis has no
            // ratio to keep, so it grows all three from 0 together.
            let floor = self.scale_floor();
            if params.delta.abs().max_element() <= 1e-9 {
                params.delta = DVec3::splat((pixels * FREE_SCALE_PER_PX).max(floor));
            } else {
                let least = params.delta.min_element();
                let factor = (1. + pixels * FREE_SCALE_PER_PX).max(if least > 0. {
                    floor / least
                } else {
                    0.
                });
                params.delta *= factor;
            }
            self.run(Command::Preview(params));
            self.clear_fields();
            return None;
        }
        Some(base)
    }

    /// Apply one axis-handle drag sample to `params`.
    fn apply_axis_drag(&self, tool: Tool, drag: &AxisDragSample, params: &mut Parameters, r: Rect) {
        let AxisDragSample {
            axis,
            direction,
            amount,
            pixels,
            ..
        } = *drag;
        match tool {
            // Same feel as Bevel's Inset handle: dragging out, away from the
            // polygon's middle, makes the inner copy bigger (less Inset).
            Tool::Inset => params.inset -= amount,
            // Smart Inset only works inward: out stops at 0.
            Tool::SmartInset => {
                params.smart_inset.offset = (params.smart_inset.offset - amount).max(0.)
            }
            Tool::Shift => params.shift += amount,
            // PF-11c: Push's arrow sets Distance, out along the normal.
            Tool::Push => params.shift += amount,
            // N21: the move arrows (0..3) position the shape; its bound
            // squares drag through the primitive gesture.
            Tool::Sphere | Tool::Cylinder | Tool::Box => params.position[axis] += amount,
            // Chamfer Edit's Offset is a change to the existing chamfer
            // (rule 2: 0.5 - 0.1 = 0.4), so it goes below 0 to narrow it.
            Tool::Chamfer => params.chamfer.offset += amount,
            Tool::EdgeExtend => params.delta[axis] += amount,
            Tool::EdgeCrease => {
                // Dragging the handle by the camera's quarter-view raises
                // the weight by 100 %; it runs from -100 % to 100 % (EW-01).
                let span = (self.camera.distance * 0.25).max(1e-9);
                params.shift = (params.shift + amount / span).clamp(-1., 1.);
            }
            // Edge Bevel's second handle: Support Edges (2026-11-23).
            Tool::EdgeBevel if axis == 1 => {
                params.edge_bevel.support = (params.edge_bevel.support + amount).max(0.);
            }
            Tool::EdgeBevel | Tool::EdgeChamfer => {
                params.chamfer.offset = (params.chamfer.offset + amount).max(0.);
            }
            Tool::EdgeRelax => params.shift += amount,
            Tool::VertexBevel => params.inset = (params.inset + amount).max(0.),
            Tool::VertexMerge => params.shift = (params.shift + amount).max(0.),
            Tool::VertexExtrude | Tool::EdgeExtrude => {
                if axis == 0 {
                    params.shift += amount;
                } else {
                    params.inset = (params.inset + amount).max(0.);
                }
            }
            Tool::VertexTear => params.delta[axis] += amount,
            Tool::EdgeSlide => self.slide_axis_drag(amount, params),
            Tool::Bevel => {
                if axis == 0 {
                    params.shift += amount;
                } else {
                    // User correction 2026-10-30: dragging the square out,
                    // away from the selection center, enlarges the cap (less
                    // Inset); dragging in toward the center shrinks it.
                    params.inset -= amount;
                }
            }
            // D18-A: visible resolved axes write equivalent WORLD Extent XYZ.
            Tool::Extrude => params.extent += direction * amount,
            Tool::SmoothShift | Tool::Thicken => {
                if axis == 0 {
                    params.smooth_shift.offset += amount;
                } else {
                    params.smooth_shift.scale += pixels * 0.01;
                }
            }
            Tool::Move => params.delta[axis] += amount,
            Tool::Rotate => self.rotate_axis_drag(drag, params, r),
            Tool::Scale => self.scale_axis_drag(axis, pixels, params),
            // Everything else has no axis drag (`has_no_axis_drag`).
            _ => {}
        }
    }

    /// Edge Slide's rail handle (Vertex Slide's drag is
    /// `update_vertex_slide_drag`).
    fn slide_axis_drag(&self, amount: f64, params: &mut Parameters) {
        // World drag along the rail: a fraction of the rail length, or
        // the distance itself in Distance mode. Not clamped (ES-05).
        if params.edge_slide_distance {
            params.shift += amount;
        } else {
            let rail = self.edge_slide_frame().map_or(1., |f| f.2.max(1e-9));
            params.shift += amount / rail;
        }
        // Stop Negative Slide drags both ways (ESS-01). Percent stops at
        // ±100 % here so dragging back responds at once (ESS-02); the core
        // limits a Distance to the shortest rail (ESS-03).
        if params.slide_extras.stop_negative && !params.edge_slide_distance {
            params.shift = params.shift.clamp(-1., 1.);
        }
    }

    /// Rotate's ring handle: the angle swept around the handle centre.
    fn rotate_axis_drag(&self, drag: &AxisDragSample, params: &mut Parameters, r: Rect) {
        let axis = drag.axis;
        if let Some((o, _)) = self.camera.project(self.transform_handle_center(), r) {
            let a = drag.start - o;
            let b = drag.p - o;
            let angle = (a.x * b.y - a.y * b.x).atan2(a.dot(b));
            params.delta[axis] += angle.to_degrees() as f64 * self.ring_turn_sign(drag.direction);
            // Ctrl held as the drag began: whole steps of Rotation
            // Snap Angle.
            if self.handle_constrain {
                params.delta[axis] = self
                    .handle_preferences
                    .round_to_snap_angle(params.delta[axis]);
            }
        }
    }

    /// Scale's axis handle.
    fn scale_axis_drag(&self, axis: usize, pixels: f64, params: &mut Parameters) {
        // #24: an axis handle reaches 0% (it stopped at 0.1%).
        let floor = self.scale_floor();
        let scaled = (params.delta[axis] + pixels * 0.01).max(floor);
        if self.handle_constrain {
            // HM-30: Ctrl on one axis handle scales all three axes by
            // the same factor (equal when they start equal). From 0
            // there is no factor: all three take the dragged value.
            if params.delta[axis].abs() <= 1e-9 {
                params.delta = DVec3::splat(scaled);
            } else {
                let factor = scaled / params.delta[axis];
                params.delta = (params.delta * factor).max(DVec3::splat(floor));
            }
        } else {
            params.delta[axis] = scaled;
        }
    }
    /// Publish one handle sample: through the captured I2 stage for Extrude
    /// when one is active, else as an ordinary live preview.
    /// C-AUTO's and C-SCREEN's press with transform tool `tool` on
    /// (Automatic, None and Screen; AC-RULES v6, GitHub #39): every press
    /// off the handle puts the tool's center where the press lands on the
    /// work plane. The two coordinates in the plane come from that hit;
    /// the third keeps the current center's value, or the selection's in
    /// a view without perspective (RBQ-1). With `snapped` it then snaps to
    /// whatever is under the pointer when Snapping is on, and otherwise
    /// goes onto the 5 mm step (RBQ-3); Screen's never snaps (AC-12),
    /// stays exact, and takes this view's axes with it (A-SCREEN).
    /// What was done before the press is kept as its own step, and the
    /// same press drags from the new center like the center handle
    /// (Scale: uniformly).
    pub(super) fn place_center_press(
        &mut self,
        tool: Tool,
        pos: Pos2,
        r: Rect,
        snapped: bool,
    ) -> input::GestureKind {
        if !self.place_center(tool, pos, r, snapped) {
            return input::GestureKind::Blocked;
        }
        self.free_transform_drag(tool)
    }
    /// The placement half of `place_center_press`, shared with the right
    /// press (UIC-320, RB-02). False when nothing was placed.
    pub(super) fn place_center(&mut self, tool: Tool, pos: Pos2, r: Rect, snapped: bool) -> bool {
        let Some(point) = self.center_press_point(self.press_depth_from(pos, r), pos, r) else {
            return false;
        };
        // The step so far is kept before the centre moves, so the snap
        // below sees the mesh as it now is.
        if self.editor.session.live.as_ref().is_some_and(|l| l.applied) {
            self.run(Command::Drop);
            self.activate(tool);
        }
        // SN-12: the new center snaps (Rotate's and Scale's centre too).
        let snap = if snapped {
            self.snap_placed_center(point, pos, r)
        } else {
            None
        };
        let point = self.stored_center(point, snap);
        if snapped {
            let placed = self.run_ok(Command::SetActionCenter(point));
            if placed {
                self.press_main_axis(pos, r);
            }
            placed
        } else {
            self.run_ok(Command::ActionContext(self.screen_context(point)))
        }
    }
    /// C-ELEM's press with transform tool `tool` on: the polygon, edge or
    /// point under the pointer becomes the Element pick (any shown mesh,
    /// selected or not; the selection stays as it is), and the same press
    /// drags the tool. A press on empty space changes nothing. What was
    /// done before the press is kept as its own step, as for a placed
    /// centre.
    pub(super) fn element_press(&mut self, tool: Tool, pos: Pos2, r: Rect) -> input::GestureKind {
        if !self.pick_element_center(tool, pos, r) {
            return input::GestureKind::Blocked;
        }
        self.free_transform_drag(tool)
    }
    /// The pick half of `element_press`, shared with the right press
    /// (UIC-320, RB-02). False only when the pick was refused; a press on
    /// empty space changes nothing and is not a refusal.
    pub(super) fn pick_element_center(&mut self, tool: Tool, pos: Pos2, r: Rect) -> bool {
        let picked = self.element_pick_any(pos, r).and_then(|pick| {
            operandi_core::element_frame(&self.editor.scene, pick.grab.item, pick.grab.element).ok()
        });
        let context = match picked {
            Some(frame) => self.editor.action_context.picked(frame),
            None => self.editor.action_context,
        };
        if context != self.editor.action_context {
            if self.editor.session.live.as_ref().is_some_and(|l| l.applied) {
                self.run(Command::Drop);
                self.activate(tool);
            }
            return self.run_ok(Command::ActionContext(context));
        }
        true
    }
    /// FO-45: an Element falloff press picks the element under the pointer
    /// (the falloff's Mode decides which kinds), puts the action centre on
    /// it and drags the tool freely. Each press is its own tool
    /// application, so its own undo step.
    pub(super) fn begin_element_falloff_drag(
        &mut self,
        tool: Tool,
        pos: Pos2,
        r: Rect,
    ) -> input::GestureKind {
        let Some(pick) = self.tweak_pick(pos, r) else {
            self.status = "Element falloff: press on a vertex, edge or polygon".into();
            return input::GestureKind::Blocked;
        };
        if self.editor.session.live.as_ref().is_some_and(|l| l.applied) {
            self.run(Command::Drop);
            self.activate(tool);
        }
        if !self.run_ok(Command::FalloffElementPick(Some(pick.grab)))
            || !self.run_ok(Command::SetActionCenter(pick.at))
        {
            return input::GestureKind::Blocked;
        }
        self.free_transform_drag(tool)
    }
    /// Start a free drag of the live transform tool, as if its center
    /// handle were grabbed (Scale: uniform scale).
    pub(super) fn free_transform_drag(&mut self, tool: Tool) -> input::GestureKind {
        let axis = if tool == Tool::Scale {
            SCALE_UNIFORM_HANDLE
        } else {
            FREE_HANDLE
        };
        match i2_route::capture(&mut self.editor, axis, false) {
            Ok((params, ticket)) => {
                self.i2_gesture_ticket = ticket;
                self.clear_fields();
                input::GestureKind::Handle(axis, params, tool)
            }
            Err(e) => {
                self.status = e;
                input::GestureKind::Blocked
            }
        }
    }
    /// HM-01: the press decides the modifiers for the whole drag. Ctrl is
    /// the constrain key on every platform; a new press forgets the last
    /// drag's axis lock.
    pub(crate) fn begin_constrain(&mut self, modifiers: egui::Modifiers) {
        self.handle_constrain = modifiers.ctrl;
        self.handle_coarse = modifiers.shift;
        self.haul_axis = None;
    }
    /// DT-06: a middle press on a creation tool that has made nothing yet
    /// acts as a left drag, but a click must still change nothing (MR-06).
    /// So while nothing has changed and the pointer is still inside the
    /// click's dead zone, the drag waits.
    pub(super) fn middle_drag_waiting(&self, g: &input::Navigation, tool: Tool, pos: Pos2) -> bool {
        let d = pos - g.start;
        g.button == PointerButton::Middle
            && tool.repeats_on_middle()
            && d.x.abs().max(d.y.abs()) < operandi_core::haul::feel::AXIS_LOCK_PX
            && self
                .editor
                .session
                .live
                .as_ref()
                .is_some_and(|l| self.editor.scene == l.base)
    }
    /// How fast this drag off the handles runs: Ctrl makes it ten times
    /// finer (DT-09), a Shift new step ten times faster (DT-10), a middle
    /// repeat's drag adds at `REPEAT_HAUL_SPEED` (DT-07).
    fn off_handle_speed(&self, kind: usize, tool: Tool) -> f32 {
        let fine =
            if self.handle_constrain && super::pointer_press_gesture::ctrl_hauls_off_handle(tool) {
                FINE_HAUL_SPEED
            } else {
                1.
            };
        fine * match kind {
            OFF_HANDLE_NEW_STEP => NEW_STEP_HAUL_SPEED,
            OFF_HANDLE_REPEAT => REPEAT_HAUL_SPEED,
            _ => 1.,
        }
    }
    /// HM-10/12/71: the axis a Ctrl drag is locked to, picked once the
    /// pointer has travelled `HAUL_AXIS_PICK_PIXELS` from the press and kept
    /// until the next press (HM-12a). Shared by Move/Transform hauls and
    /// Tweak so they follow the same rule (HM-70).
    pub(crate) fn haul_lock_axis(&mut self, travel: Vec2) -> Option<DVec3> {
        let axes = crate::draw_tools::plane_axes(self.actual_plane());
        self.lock_axis_among(travel, axes)
    }
    /// `haul_lock_axis` choosing between two given axes (a plane handle's,
    /// PH-22).
    pub(crate) fn lock_axis_among(&mut self, travel: Vec2, axes: [DVec3; 2]) -> Option<DVec3> {
        if self.haul_axis.is_none() && travel.length() >= HAUL_AXIS_PICK_PIXELS {
            self.haul_axis = Some(self.pick_axis_among(travel, axes));
        }
        self.haul_axis
    }
    /// HM-12 (confirmed): of the work plane's two axes, the one whose
    /// on-screen direction is closest to the pointer's travel so far. The
    /// same axes as the curve tools' Ctrl drag (CRV-05).
    pub(super) fn pick_axis_among(&self, travel: Vec2, [a, b]: [DVec3; 2]) -> DVec3 {
        let (_, right, up, _) = self.camera.basis();
        let travel = travel.normalized();
        let closeness = |a: DVec3| {
            let screen = vec2(a.dot(right) as f32, -a.dot(up) as f32);
            if screen.length_sq() < 1e-6 {
                0.
            } else {
                screen.normalized().dot(travel).abs()
            }
        };
        if closeness(a) >= closeness(b) { a } else { b }
    }
    /// Dragging the center handle (or off the model, after the click that
    /// put the center there): Move and Transform follow the pointer in the
    /// view plane; Rotate turns about the frame axes nearest the view's up
    /// (left/right drag) and right (up/down drag), `FREE_ROTATE_DEG_PER_PX`.
    /// Provisional (Jason, 2026-11-03); the reference's free rules aren't
    /// measured (HND-Q01/Q02).
    pub(super) fn update_free_handle(
        &mut self,
        base: Parameters,
        start: Pos2,
        p: Pos2,
        tool: Tool,
        r: Rect,
    ) {
        let Some(mut frame) = self
            .editor
            .session
            .live
            .as_ref()
            .and_then(|l| l.action_frame)
        else {
            return;
        };
        // The drag is measured along the handle's own axes: the pivot
        // service's (under Local the last-selected cluster's, AC-75).
        if let Some(handle) = self.editor.handle_frame() {
            frame.basis = handle.basis;
        }
        let (_, right, up, _) = self.camera.basis();
        let d = p - start;
        let origin = self
            .move_drag_origin(tool, base.delta)
            .unwrap_or(frame.center);
        let mut params = base;
        match tool {
            Tool::Move | Tool::Transform if self.handle_constrain => {
                // HM-10/11: a Ctrl haul moves along one axis of the work
                // plane, picked once (HM-12) and kept for the whole drag.
                let Some(axis) = self.haul_lock_axis(d) else {
                    return;
                };
                // Distance along the axis as its own arrow would measure it.
                let screen = vec2(axis.dot(right) as f32, -axis.dot(up) as f32);
                let pixels = d.dot(screen) / screen.length_sq().max(0.001);
                let scale = self.camera.distance / (r.height() as f64 * 0.9);
                // #40: along the axis line through the handle, under the
                // pointer; screen-scaled when the axis is end-on.
                let along = self
                    .camera
                    .axis_drag(origin, axis, start, p, r)
                    .unwrap_or(pixels as f64 * scale);
                let world = axis.normalize_or_zero() * along;
                params.delta += self.move_axes(tool, frame.basis).inverse() * world;
            }
            Tool::Move | Tool::Transform => {
                // #40: on the view-facing plane through the handle, so the
                // handle stays under the pointer at any depth.
                let scale = self.camera.distance / (r.height() as f64 * 0.9);
                let world = self
                    .camera
                    .view_plane_drag(origin, start, p, r)
                    .unwrap_or_else(|| (right * d.x as f64 - up * d.y as f64) * scale);
                params.delta += self.move_axes(tool, frame.basis).inverse() * world;
            }
            Tool::Rotate => {
                let (step, turned) = self.free_rotate_step(frame.basis, d);
                params.delta += step;
                // HM-20/21: Ctrl (held at the press) turns in whole steps of
                // Rotation Snap Angle, on a haul as on a ring.
                if self.handle_constrain {
                    for a in turned {
                        params.delta[a] =
                            self.handle_preferences.round_to_snap_angle(params.delta[a]);
                    }
                }
            }
            _ => return,
        }
        let params = self.snap_move(tool, params, None, r);
        self.publish_handle_params(tool, params);
    }
    /// Rotate's free drag (center handle, or off the handles): degrees to
    /// add about the frame axes nearest the view's up (left/right drag) and
    /// right (up/down drag), `FREE_ROTATE_DEG_PER_PX`; and those two axes.
    pub(super) fn free_rotate_step(&self, basis: glam::DMat3, d: Vec2) -> (DVec3, [usize; 2]) {
        let (_, right, up, _) = self.camera.basis();
        let nearest = |v: DVec3| {
            (0..3)
                .max_by(|&a, &b| {
                    basis
                        .col(a)
                        .dot(v)
                        .abs()
                        .total_cmp(&basis.col(b).dot(v).abs())
                })
                .unwrap_or(0)
        };
        let (about_up, about_right) = (nearest(up), nearest(right));
        // A mirror-image frame (S-09) turns the other way round.
        let handed = basis.determinant().signum();
        let mut step = DVec3::ZERO;
        step[about_up] +=
            d.x as f64 * FREE_ROTATE_DEG_PER_PX * basis.col(about_up).dot(up).signum() * handed;
        step[about_right] += d.y as f64
            * FREE_ROTATE_DEG_PER_PX
            * basis.col(about_right).dot(right).signum()
            * handed;
        (step, [about_up, about_right])
    }
    /// A drag away from the handles (Jason, 2026-11-04): up/down acts like
    /// the move arrow, left/right like the scale widget, at the axis
    /// handles' scale. Tools with one size-like value (Inset, Offset,
    /// Distance, Crease) take it from left/right; the slides follow their
    /// rail as if its handle were dragged; Extend and Tear move freely in the
    /// view plane. Provisional (DRAG-Q01).
    pub(super) fn update_off_handle(
        &mut self,
        kind: usize,
        base: Parameters,
        start: Pos2,
        p: Pos2,
        tool: Tool,
        r: Rect,
    ) {
        // DT-Q19: a drag off the handles drives both of a tool's values at
        // once (no first-direction lock; DT-01 corrected 2026-12-07).
        let d = (p - start) * self.off_handle_speed(kind, tool);
        let scale = self.camera.distance / (r.height() as f64 * 0.9);
        let vertical = -d.y as f64 * scale;
        let horizontal = d.x as f64 * scale;
        let mut params = base;
        match tool {
            Tool::Bevel | Tool::EdgeBevel => bevel_family_haul(tool, &mut params, d, scale),
            // DT-17: one value, Shift, on the sideways drag at the bevel
            // rate; up/down drives nothing.
            Tool::SmoothShift | Tool::Thicken => {
                params.smooth_shift.offset += horizontal * BEVEL_HAUL_RATE;
            }
            // DT-17: sideways Inset, up Shift, at the bevel rate, both
            // together (DT-Q19).
            Tool::EdgeExtrude | Tool::VertexExtrude => {
                params.shift += vertical * BEVEL_HAUL_RATE;
                params.inset = (params.inset + horizontal * BEVEL_HAUL_RATE).max(0.);
            }
            // Chamfer Edit: right widens, left narrows (relative Offset,
            // rule 2), so no stop at 0.
            Tool::Chamfer => params.chamfer.offset += horizontal,
            Tool::EdgeChamfer => {
                params.chamfer.offset = (params.chamfer.offset + horizontal).max(0.);
            }
            // DT-18 (measured): right insets more (the face shrinks
            // inward), left goes negative (outward), up does nothing; at
            // the bevel rate, like Polygon Bevel's sideways drag (DT-02).
            Tool::Inset => params.inset += horizontal * BEVEL_HAUL_RATE,
            Tool::SmartInset => {
                params.smart_inset.offset = (params.smart_inset.offset - horizontal).max(0.)
            }
            Tool::Shift => params.shift += vertical,
            // TB-Q08 (provisional): a drag off the handles changes Shift,
            // like Bevel's plain drag.
            Tool::TwistBevel => params.twist_bevel.shift += vertical,
            Tool::EdgeRelax => params.shift += horizontal,
            // Push: up pushes out, down pulls in, like the move arrow.
            Tool::Push => params.shift += vertical,
            // Symmetry Tool: right raises Threshold, left lowers it.
            Tool::SymmetryTool => {
                params.symmetry_fix.threshold =
                    (params.symmetry_fix.threshold + horizontal).max(0.);
            }
            // Jitter: right widens Range on every enabled axis (a world
            // distance, like the move arrows).
            Tool::Jitter => {
                let r = (params.jitter.range.max_element() + horizontal).max(0.);
                params.jitter.range = DVec3::new(
                    if params.jitter.enable[0] {
                        r
                    } else {
                        params.jitter.range.x
                    },
                    if params.jitter.enable[1] {
                        r
                    } else {
                        params.jitter.range.y
                    },
                    if params.jitter.enable[2] {
                        r
                    } else {
                        params.jitter.range.z
                    },
                );
            }
            // Quantize: right makes the grid step bigger on every axis.
            Tool::Quantize => {
                params.quantize.step =
                    DVec3::splat((params.quantize.step.max_element() + horizontal).max(0.));
            }
            // PF-04 (FreeHaul defaults from the tester video): Radial
            // Align's left drag sideways sets Radius, up/down Start Angle
            // (Weight moved to the middle drag, factory-hauls.toml).
            Tool::RadialAlign => {
                let o = &mut params.radial_align;
                o.radius = (self.radial_drag_start_radius(o.radius) + horizontal)
                    .max(RADIAL_DRAG_MIN_RADIUS);
                o.start_angle += -d.y as f64 * operandi_core::haul::feel::DEGREES_PER_PX;
            }
            // Linear Align: right raises Weight (200 px = 100%).
            Tool::LinearAlign => {
                params.linear_align.weight =
                    (params.linear_align.weight + d.x as f64 / 200.).clamp(0., 1.);
            }
            // Smooth: right raises Strength, left lowers it (200 px = 1).
            Tool::Smooth => {
                params.smooth.strength =
                    (params.smooth.strength + d.x as f64 / 200.).clamp(0., 100.);
            }
            Tool::VertexMerge => params.shift = (params.shift + horizontal).max(0.),
            Tool::EdgeCrease => {
                let span = (self.camera.distance * 0.25).max(1e-9);
                params.shift = (params.shift + horizontal / span).clamp(-1., 1.);
            }
            Tool::EdgeSlide => {
                self.update_handle(0, params, start, p, tool, r);
                return;
            }
            // Edge Extend's Haul Local: horizontal = Inset, vertical = Shift.
            Tool::EdgeExtend if params.edge_extend.haul == operandi_core::ExtendHaul::Local => {
                params.inset += horizontal;
                params.shift += vertical;
            }
            Tool::EdgeExtend | Tool::VertexTear => {
                let (_, right, up, _) = self.camera.basis();
                let world = (right * d.x as f64 - up * d.y as f64) * scale;
                let frame = self
                    .editor
                    .session
                    .live
                    .as_ref()
                    .and_then(|l| l.action_frame);
                params.delta += frame.map_or(world, |f| f.basis.transpose() * world);
            }
            // UV Unwrap, Relax and Unwrap & Relax: Iterations (UV-Q6).
            Tool::UvUnwrap | Tool::UvRelax | Tool::UvPelt => {
                match self.uv_iterations_drag(&params, tool, d.x as f64) {
                    Some(p) => params = p,
                    None => return,
                }
            }
            _ => return,
        }
        self.publish_handle_params(tool, params);
    }
    pub(super) fn publish_handle_params(&mut self, tool: Tool, params: Parameters) {
        if tool == Tool::Extrude && (self.editor.i2_active() || self.i2_gesture_ticket.is_some()) {
            let Some(ticket) = self.i2_gesture_ticket else {
                self.status = "Stale extrusion gesture; recapture the current handle".into();
                return;
            };
            match i2_route::move_captured(&mut self.editor, ticket, params) {
                Ok(()) => {
                    self.i2_gesture_ticket = self.editor.extrude_stage_ticket().ok();
                    self.status = "Ready".into();
                    self.clear_fields();
                }
                Err(error) => self.status = error,
            }
        } else {
            self.run(Command::Preview(params));
            self.clear_fields();
        }
    }
}

/// One sample of an axis-handle drag.
struct AxisDragSample {
    axis: usize,
    /// The handle's axis in world space.
    direction: DVec3,
    /// World distance along the axis.
    amount: f64,
    /// Screen pixels along the axis (Scale and Smooth Shift's Scale).
    pixels: f64,
    start: Pos2,
    p: Pos2,
}

/// Tools (or handles) whose axis arrows don't drag: they have no handles,
/// or drag through their own gesture.
fn has_no_axis_drag(tool: Tool, axis: usize) -> bool {
    match tool {
        // N21: the shape's bound squares drag through the primitive
        // gesture; only the move arrows (0..3) drag here.
        Tool::Sphere | Tool::Cylinder => axis >= 3,
        // Twist Bevel's handles have their own drags (twist_bevel_handles.rs).
        // Tweak has no handles in TWK-1; it drags through its own gesture.
        Tool::TwistBevel | Tool::PolyHaul | Tool::SketchExtrude | Tool::Tweak => true,
        // No handles: they drag anywhere (`update_off_handle`).
        Tool::Smooth | Tool::SymmetryTool => true,
        Tool::Jitter | Tool::Quantize | Tool::RadialAlign | Tool::LinearAlign => true,
        // The UV tab's tools have no handles: fields, a click (Project
        // from View) or a drag anywhere (Iterations).
        Tool::UvProject
        | Tool::UvViewProject
        | Tool::UvUnwrap
        | Tool::UvRelax
        | Tool::UvPelt
        | Tool::UvPeeler
        | Tool::UvBoxTransform => true,
        // Bend drags through its own gesture (bend_view.rs).
        Tool::Bend => true,
        // The Slice tools drag through their own gestures (slice_view.rs).
        Tool::LoopSlice
        | Tool::EdgeSlice
        | Tool::PolygonSlice
        | Tool::CurveSlice
        | Tool::PenSlice
        | Tool::PrimitiveSlice
        | Tool::AxisSlice
        | Tool::Contour => true,
        // So do the Duplicate tools (duplicate_view.rs).
        Tool::Mirror
        | Tool::Lathe
        | Tool::Clone
        | Tool::Array
        | Tool::RadialArray
        | Tool::ScatterClone
        | Tool::Symmetrize => true,
        // The path tools drag their path points (path_tool_view.rs).
        Tool::CurveExtrude | Tool::CurveClone => true,
        Tool::Transform | Tool::VertexCreate => true,
        _ => false,
    }
}

/// The bevel family's drag off the handles (`d` already locked and sped),
/// at `BEVEL_HAUL_RATE` of the pointer at the view's `scale` (DT-03).
/// Polygon Bevel: up/down is Shift; right insets, left goes outward (DT-02).
/// Edge Bevel: sideways is Width, up/down Mitering Offset (DT-12); both
/// stop at 0.
fn bevel_family_haul(tool: Tool, params: &mut Parameters, d: Vec2, scale: f64) {
    let rate = scale * BEVEL_HAUL_RATE;
    let (horizontal, vertical) = (d.x as f64 * rate, -d.y as f64 * rate);
    if tool == Tool::Bevel {
        params.shift += vertical;
        params.inset += horizontal;
    } else {
        params.chamfer.offset = (params.chamfer.offset + horizontal).max(0.);
        params.edge_bevel.support = (params.edge_bevel.support + vertical).max(0.);
    }
}
