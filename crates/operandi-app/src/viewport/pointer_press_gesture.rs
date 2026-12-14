//! The gesture a left press starts: navigation, a handle, a falloff, the
//! live tool's drag, or a selection. Was the middle of `viewport_input`
//! (untangle batch 7).
use super::pointer_press::Press;
use super::*;

impl Operandi {
    /// What a left press that nothing claimed outright begins.
    /// `continues`: Shift continues the transform just made (HM-02).
    /// `screen_rule`: the Screen falloff's fresh-edit rule is on (MN-03.3).
    pub(super) fn primary_press_gesture(
        &mut self,
        ctx: &egui::Context,
        press: Press,
        continues: bool,
        screen_rule: bool,
    ) -> input::GestureKind {
        let pos = press.pos;
        let r = press.r;
        let modifiers = press.modifiers;
        let press_time = press.press_time;
        let double_click_delay = press.double_click_delay;
        if let Some(nav) = self
            .input_preferences
            .navigation
            .navigation(PointerButton::Primary, modifiers)
        {
            input::GestureKind::Navigate(nav)
        } else if modifiers.is_none() && self.uv_view_project_click(r) {
            // UVT-19: Project from View projects from this view.
            input::GestureKind::Blocked
        } else if modifiers.is_none()
            && let Some(grab) = self.meshop_handle_hit(pos, r)
        {
            // The selected primitive MeshOp's handles.
            input::GestureKind::MeshOpHandle(Box::new(grab))
        } else if modifiers.is_none()
            && !self.free_handle_hit(pos, r)
            && let Some(axis) = self.center_grip_hit(pos, r)
        {
            // UIC-327: the move cross's arms move the handle itself; the
            // centre square keeps its own press.
            self.begin_center_grip(axis, pos, r)
        } else if modifiers.is_none()
            && let Some(square) = self.axis_handle_hit(pos, r)
            && let Some(frame) = self
                .editor
                .session
                .live
                .as_ref()
                .and_then(|l| l.action_frame)
        {
            // AAX-10/11: Automatic's axis handle turns the frame.
            input::GestureKind::AxisHandle(square, frame.basis)
        } else if let (Some(handle), Some(field)) =
            (self.falloff_hit(pos, r), self.editor.spatial_falloff)
        {
            self.editor.begin_falloff_edit();
            self.path_drag_base = Some(self.editor.falloff_path.clone());
            input::GestureKind::Falloff(handle, field)
        } else if let Some(f) = self.screen_falloff_press()
            && let Some(stroke) = if matches!(f, Falloff::Airbrush(_)) {
                // MN-03.4: Shift lowers, Ctrl (Cmd) erases.
                falloff_screen_view::AirbrushStroke::for_press(modifiers)
            } else {
                modifiers
                    .is_none()
                    .then_some(falloff_screen_view::AirbrushStroke::Add)
            }
        {
            // FO-43/52 draw, FO-44 paint.
            self.begin_screen_falloff(f, pos, r, stroke)
        } else if modifiers.is_none() && self.path_falloff_click(pos, r) {
            // FO-53: the click added a Path point.
            input::GestureKind::Blocked
        } else if modifiers.is_none() && self.falloff_draw_ready() {
            // FO-05: the press after choosing a geometric
            // falloff draws it.
            self.begin_falloff_draw(pos, r)
        } else if self.preset_center_click && modifiers.is_none() {
            // A Snaps and Precision preset's set-up click.
            self.place_preset_center(pos, r);
            input::GestureKind::Blocked
        } else if let Some(grab) = self.item_handle_hit(pos, r)
            && modifiers.is_none()
        {
            input::GestureKind::ItemHandle(grab)
        } else if self.editor.session.pen_draft.is_some() {
            self.status = "Pen capture uses an unmodified primary click".into();
            input::GestureKind::Blocked
        } else if let Some(height) = self.begin_session_height(pos, r) {
            height
        } else if let Some(handle) = self
            .begin_session_handle(pos, r)
            .filter(|_| modifiers.is_none())
        {
            // #37: the drawn shape's move arrows and radius squares.
            handle
        } else if self.editor.session.reduction.is_some()
            || self.editor.session.bridge.is_some()
            || self.editor.session.spike.is_some()
            || self.editor.session.shape.is_some()
        {
            // A drag anywhere drives these numeric sessions too
            // (Jason, 2026-11-04; DRAG-Q01; was RED-002, BRI-Q05,
            // SA-Q01, NPR-Q01).
            if modifiers.is_none() {
                self.begin_numeric_drag(pos, r)
            } else {
                input::GestureKind::Blocked
            }
        } else if self.editor.session.ellipsoid.is_some() {
            self.begin_solid_draw(false, pos, r)
        } else if self.editor.session.cone.is_some() {
            self.begin_solid_draw(true, pos, r)
        } else if let Some(l) = self.editor.session.live.clone() {
            self.live_tool_press(l, press, continues, screen_rule)
        } else if let Some(kind) =
            self.strip_press(pos, r, modifiers, press_time, double_click_delay)
        {
            // MeshBlend Pick Strips takes the press (#114).
            kind
        } else if let Some(kind) = self.fill_press(pos, r, modifiers) {
            kind
        } else if modeling_menu::wants_menu(modifiers) {
            // Capture the press; the menu opens on release (as the
            // selection context menu does), so the release doesn't
            // count as a click outside it and close it again.
            self.modeling_menu_pressed = true;
            input::GestureKind::Blocked
        } else if let Some(kind) =
            self.empty_expand_double_click(pos, r, modifiers, press_time, double_click_delay)
        {
            kind
        } else if let Some(kind) =
            self.polygon_connected_double_click(pos, r, modifiers, press_time, double_click_delay)
        {
            kind
        } else if let Some(kind) =
            self.edge_loop_double_click(pos, r, modifiers, press_time, double_click_delay)
        {
            kind
        } else {
            // A possible first press of an Edge (loop) or
            // Polygon (connected) double-click.
            if matches!(self.editor.scene.selection.mode, Mode::Edge | Mode::Polygon) {
                self.last_component_press = Some((press_time, pos));
            }
            self.run(Command::BeginSelection);
            let hit = self.click_at(Some(ctx), pos, r, modifiers);
            self.select_press_hit = hit;
            // A possible first press of a Shift+double-click on
            // empty space (Expand Selection, empty_expand.rs).
            self.note_empty_shift_press(hit, modifiers, press_time, pos);
            input::GestureKind::Select
        }
    }

    /// A press while a tool is live: the tools with their own press, else
    /// a handle or a drag (`live_handle_press`).
    fn live_tool_press(
        &mut self,
        l: operandi_core::Live,
        press: Press,
        continues: bool,
        screen_rule: bool,
    ) -> input::GestureKind {
        let pos = press.pos;
        let r = press.r;
        let modifiers = press.modifiers;
        if l.tool.is_primitive() {
            self.begin_primitive(l, pos, r, modifiers)
        } else if l.tool == Tool::Tweak && self.topology_pen_open() {
            // TP-10/20: the pen's Mode and modifier gestures.
            self.topology_pen_press(PointerButton::Primary, modifiers, pos, r)
        } else if l.tool == Tool::Tweak {
            // HM-61/71: Ctrl locks the drag to one axis.
            let ctrl_only =
                modifiers.ctrl && !modifiers.shift && !modifiers.alt && !modifiers.mac_cmd;
            if modifiers.is_none() || ctrl_only {
                self.begin_tweak(pos, r)
            } else {
                self.status =
                    "Tweak: drag without modifier keys, or with Ctrl to keep to one axis".into();
                input::GestureKind::Blocked
            }
        } else if l.tool == Tool::SketchExtrude && modifiers.is_none() {
            let center = l
                .base
                .active()
                .and_then(|item| {
                    l.base
                        .selection
                        .faces
                        .first()
                        .map(|&face| item.mesh.center(face as usize))
                })
                .unwrap_or(DVec3::ZERO);
            let camera = self.camera.clone();
            let normal = camera.basis().3;
            if let Some(anchor) = Self::sketch_plane_point(&camera, r, pos, center, normal) {
                input::GestureKind::SketchStroke(input::SketchStroke {
                    camera,
                    rect: r,
                    plane_center: center,
                    plane_normal: normal,
                    last_sample: pos,
                    precision: l.params.sketch_precision,
                    samples: vec![anchor],
                    current: anchor,
                    started: false,
                })
            } else {
                self.status = "Sketch Extrude cannot initialize its camera-facing plane".into();
                input::GestureKind::Blocked
            }
        } else if l.tool == Tool::PolyHaul && modifiers.shift_only() {
            // As with Extrude, keep this stage. The next haul starts at
            // zero on its result, with its own press and drag.
            self.continue_on_press()
        } else if l.tool == Tool::PolyHaul && modifiers.is_none() {
            // Selection modes: a drag anywhere (Jason,
            // 2026-11-04; DRAG-Q01). Element modes: the
            // element under the pointer.
            self.begin_poly_haul(&l, pos, r)
        } else if l.tool.is_smooth_shift() && modifiers.shift && !modifiers.ctrl && !modifiers.alt {
            self.run(Command::Continue);
            if let Some(l) = &self.editor.session.live {
                self.run(Command::Preview(l.params.clone()));
            }
            input::GestureKind::Blocked
        } else if l.tool == Tool::Extrude && !l.applied && !self.editor.i2_active() {
            self.fresh_extrude_press()
        } else if l.tool.is_smooth_shift() && !l.applied {
            self.run(Command::Preview(l.params));
            input::GestureKind::Blocked
        } else if modifiers.ctrl && modifiers.shift && !modifiers.alt && l.tool.transforms_items() {
            self.copy_drag_press(&l, press, screen_rule)
        } else {
            self.live_handle_press(&l, press, continues, screen_rule)
        }
    }

    /// A left press on an Extrude that has made nothing yet: the press
    /// makes the extrusion in place (zero distance) and the gizmo appears;
    /// a drag then moves it freely in the view plane, 1:1 with the pointer,
    /// like any later drag off the gizmo (DT-Q10, measured: the first drag
    /// extrudes). A click without moving leaves the zero extrusion.
    fn fresh_extrude_press(&mut self) -> input::GestureKind {
        let started = if self.editor.i2_begin_source_supported() {
            self.run_ok(Command::BeginExtrude)
        } else {
            self.run_ok(Command::StartExtrude)
        };
        if !started {
            return input::GestureKind::Blocked;
        }
        match i2_route::capture(&mut self.editor, EXTRUDE_FREE_HANDLE, false) {
            Ok((params, ticket)) => {
                self.i2_gesture_ticket = ticket;
                self.clear_fields();
                input::GestureKind::Handle(EXTRUDE_FREE_HANDLE, params, Tool::Extrude)
            }
            Err(e) => {
                self.status = e;
                input::GestureKind::Blocked
            }
        }
    }

    /// IT-PHY-04 / HM-06: Ctrl+Shift with a transform tool copies the
    /// selection and drags the copy, leaving the original. On a handle the
    /// copy follows that handle; anywhere else it follows the plain drag in
    /// empty space (DT-08, drag-tool parity v0.1, measured: Move in Polygon
    /// mode copies the faces and moves the copy 1:1 with the pointer).
    /// Duplicate Mode (#184) picks plain copies or Mesh Instances in Item
    /// mode; in Vertex/Edge/Polygon mode the whole selected polygons are
    /// copied into the same mesh, and in Vertex mode also the selected
    /// points no polygon uses (#799, point clouds).
    fn copy_drag_press(
        &mut self,
        l: &operandi_core::Live,
        press: Press,
        screen_rule: bool,
    ) -> input::GestureKind {
        let axis = self.handle_hit(press.pos, press.r);
        let tool = l.tool;
        let selection_mode = self.editor.scene.selection.mode;
        if selection_mode == Mode::Edge
            && matches!(
                tool,
                Tool::Move | Tool::Rotate | Tool::Scale | Tool::Transform
            )
        {
            return self.edge_extend_drag_press(tool, axis);
        }
        // #799: points no polygon uses (a point cloud's) have no edges to
        // slide along; Ctrl+Shift copies them, as with Rotate and Scale.
        if selection_mode == Mode::Vertex {
            if tool == Tool::Move {
                if !self.editor.only_loose_points_selected() {
                    return self.vertex_edge_move_press();
                }
                return self.point_copy_drag_press(tool, axis);
            }
            if self.editor.has_loose_points_selected() {
                return self.point_copy_drag_press(tool, axis);
            }
        }
        let mode = l.params.transform_duplicate;
        let component = !self.editor.scene.selection.mode.is_item_selection();
        self.run(Command::Drop);
        let copied = if component {
            self.run_ok(Command::DuplicateSelectedPolygons)
        } else {
            self.run_ok(Command::DuplicateForDrag(mode))
        };
        let status = self.status.clone();
        self.activate(tool);
        if !copied {
            // Nothing to copy: the tool comes back and the refusal stays
            // on the status line.
            self.status = status;
            return input::GestureKind::Blocked;
        }
        let Some(axis) = axis else {
            // Off the handles: the plain drag's own rule (the Action
            // Center's press, then a free drag in the view plane).
            let Some(live) = self.editor.session.live.clone() else {
                return input::GestureKind::Blocked;
            };
            let plain = Press {
                modifiers: egui::Modifiers::NONE,
                ..press
            };
            return self.live_transform_press(&live, plain, false, screen_rule);
        };
        self.capture_copy_handle(tool, axis)
    }

    /// UIC-161 / UIC-224: the transform records the copy and its final
    /// values, so the same edit can run through the command line.
    fn point_copy_drag_press(&mut self, tool: Tool, axis: Option<usize>) -> input::GestureKind {
        let Some(owner) = self.history_tool() else {
            return input::GestureKind::Blocked;
        };
        let attr = crate::commands::command::DUPLICATE_SELECTION_ATTR;
        let line = format!("tool.attr {owner} {attr} true");
        if self
            .execute_reporting(operandi_core::command_record::Source::Button, &line)
            .is_err()
        {
            return input::GestureKind::Blocked;
        }
        // The chord asks for a copy. That copy follows the chosen handle,
        // or follows the pointer in the view plane for an off-handle Move.
        self.handle_constrain = false;
        let Some(axis) = axis else {
            return self.free_transform_drag(tool);
        };
        self.capture_copy_handle(tool, axis)
    }

    fn capture_copy_handle(&mut self, tool: Tool, axis: usize) -> input::GestureKind {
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

    /// DT-11 / DT-20 (measured): Ctrl+Shift drag with Move, Rotate, Scale
    /// or Transform in Edge mode extrudes the selected edges: a copy of
    /// each follows the tool's drag (along the handle pressed, or the
    /// tool's free drag off the handles), joined to the original by a new
    /// quad. Built on Edge Extend's own drag; the release brings the tool
    /// back (`finish_edge_extend_drag`).
    fn edge_extend_drag_press(&mut self, tool: Tool, axis: Option<usize>) -> input::GestureKind {
        self.run(Command::Drop);
        self.activate(Tool::EdgeExtend);
        self.editor.session.extend_drag_return = Some(tool);
        let handle = ctrl_shift_drags::extend_handle_for(tool, axis);
        let captured =
            if self.editor.session.live.as_ref().map(|l| l.tool) == Some(Tool::EdgeExtend) {
                i2_route::capture(&mut self.editor, handle, false)
            } else {
                Err(self.status.clone())
            };
        match captured {
            Ok((params, ticket)) => {
                self.i2_gesture_ticket = ticket;
                self.clear_fields();
                input::GestureKind::Handle(handle, params, Tool::EdgeExtend)
            }
            Err(e) => {
                self.editor.session.extend_drag_return = None;
                self.activate(tool);
                self.status = e;
                input::GestureKind::Blocked
            }
        }
    }

    /// DT-23 (measured): Ctrl+Shift drag with Move in Vertex mode copies
    /// nothing; the points slide along an edge (`update_vertex_edge_move`).
    fn vertex_edge_move_press(&mut self) -> input::GestureKind {
        self.capture_vertex_edge_rays();
        let axis = ctrl_shift_drags::VERTEX_EDGE_MOVE;
        match i2_route::capture(&mut self.editor, axis, false) {
            Ok((params, ticket)) => {
                self.i2_gesture_ticket = ticket;
                self.clear_fields();
                input::GestureKind::Handle(axis, params, Tool::Move)
            }
            Err(e) => {
                self.status = e;
                input::GestureKind::Blocked
            }
        }
    }

    /// The release of a DT-11 edge-extend drag (an Edge Extend handle drag
    /// pressed with Ctrl+Shift, which only `edge_extend_drag_press`
    /// starts): keep the extension and bring the transform tool back, with
    /// the new edges selected.
    pub(super) fn finish_edge_extend_drag(&mut self, g: &input::Navigation) {
        let input::GestureKind::Handle(_, _, Tool::EdgeExtend) = g.kind else {
            return;
        };
        if g.button == PointerButton::Primary && g.modifiers.ctrl && g.modifiers.shift {
            let tool = self
                .editor
                .session
                .extend_drag_return
                .take()
                .unwrap_or(Tool::Move);
            self.run(Command::Drop);
            self.activate(tool);
        }
    }

    /// A press on the live tool's handle, or the tools' own drags off it;
    /// else a transform (`live_transform_press`).
    fn live_handle_press(
        &mut self,
        l: &operandi_core::Live,
        press: Press,
        continues: bool,
        screen_rule: bool,
    ) -> input::GestureKind {
        let pos = press.pos;
        let r = press.r;
        let modifiers = press.modifiers;
        if let Some(axis) = self.handle_hit(pos, r) {
            if super::vertex_slide_drag::is_vertex_slide_handle(axis) {
                self.vertex_slide_press(l);
            }
            // Jason, 2026-11-09: a second handle drag adjusts
            // the same bevel while the tool stays on (Drop ends
            // it); `BEVEL_REDRAG_STACKS` flips back to bevel-drag
            // G2, where a drag after a released one commits that
            // bevel and starts the next on its cap. Panel edits
            // adjust the current bevel either way (TA-02).
            if self.bevel_redrag_stacks
                && !screen_rule
                && l.tool.is_bevel()
                && modifiers.is_none()
                && std::mem::take(&mut self.bevel_dragged)
                && self.editor.scene != l.base
            {
                self.run(Command::Continue);
            }
            // Jason, 2026-11-09: Shift+drag on a handle keeps
            // this bevel and shapes a fresh one on its caps.
            // MN-03.3: not with the Screen falloff on, where
            // Shift keeps adjusting this one.
            if l.tool.is_bevel() && modifiers.shift_only() && !screen_rule {
                self.run(Command::Continue);
            }
            match i2_route::capture(&mut self.editor, axis, modifiers.is_none()) {
                Ok((params, ticket)) => {
                    self.i2_gesture_ticket = ticket;
                    self.clear_fields();
                    input::GestureKind::Handle(axis, params, l.tool)
                }
                Err(e) => {
                    self.status = e;
                    input::GestureKind::Blocked
                }
            }
        } else if (modifiers.is_none() || ctrl_only(modifiers))
            && let Some(kind) =
                self.begin_user_haul(operandi_core::haul::Button::Left, pos, r, modifiers)
        {
            // UIC-318/326: off the handles, a left button the user gave a
            // value hauls it instead of the tool's own drag; Shift keeps
            // continuing (HM-02) and a click keeps its old job.
            kind
        } else if l.tool == Tool::VertexBevel && modifiers.is_none() {
            match i2_route::capture(&mut self.editor, VERTEX_BEVEL_FREE_HANDLE, false) {
                Ok((params, _)) => {
                    self.clear_fields();
                    input::GestureKind::Handle(VERTEX_BEVEL_FREE_HANDLE, params, Tool::VertexBevel)
                }
                Err(e) => {
                    self.status = e;
                    input::GestureKind::Blocked
                }
            }
        } else if l.tool == Tool::Extrude && !modifiers.shift {
            // Off the gizmo: move the extrusion freely in the
            // view plane (user correction 2026-10-30).
            match i2_route::capture(&mut self.editor, EXTRUDE_FREE_HANDLE, false) {
                Ok((params, ticket)) => {
                    self.i2_gesture_ticket = ticket;
                    self.clear_fields();
                    input::GestureKind::Handle(EXTRUDE_FREE_HANDLE, params, Tool::Extrude)
                }
                Err(e) => {
                    self.status = e;
                    input::GestureKind::Blocked
                }
            }
        } else if l.tool == Tool::EdgeExtend && modifiers.shift_only() {
            // Spec: Shift+click keeps this extension and
            // extends again from the new edges with the same
            // values; a drag then shapes the new one like a
            // plain drag anywhere.
            if !self.run_ok(Command::Continue) {
                input::GestureKind::Blocked
            } else {
                match i2_route::capture(&mut self.editor, OFF_HANDLE, false) {
                    Ok((params, ticket)) => {
                        self.i2_gesture_ticket = ticket;
                        self.clear_fields();
                        input::GestureKind::Handle(OFF_HANDLE, params, l.tool)
                    }
                    Err(e) => {
                        self.status = e;
                        input::GestureKind::Blocked
                    }
                }
            }
        } else if l.tool.is_bevel() && modifiers.shift_only() && !screen_rule {
            // Jason, 2026-11-09: Shift+click or Shift+drag
            // keeps this bevel and starts a fresh one (values
            // reset) on the current polygon selection; a drag
            // then shapes it like a plain drag anywhere. The
            // selection stays as it is (provisional, TA-Q02).
            // DT-10 (measured, one case): Polygon Bevel's new step
            // starts from zero and hauls ten times faster.
            self.run(Command::Continue);
            let kind = if l.tool == Tool::Bevel {
                OFF_HANDLE_NEW_STEP
            } else {
                OFF_HANDLE
            };
            match i2_route::capture(&mut self.editor, kind, false) {
                Ok((params, ticket)) => {
                    self.i2_gesture_ticket = ticket;
                    self.clear_fields();
                    input::GestureKind::Handle(kind, params, l.tool)
                }
                Err(e) => {
                    self.status = e;
                    input::GestureKind::Blocked
                }
            }
        } else if matches!(l.tool, Tool::Bevel | Tool::TwistBevel | Tool::Extrude)
            && !screen_rule
            && modifiers.shift
            && !modifiers.alt
            && !modifiers.ctrl
            && !modifiers.command
            && !modifiers.mac_cmd
        {
            self.continue_on_press()
        } else {
            self.live_transform_press(l, press, continues, screen_rule)
        }
    }

    /// Keep the current stage without applying displacement on this press.
    fn continue_on_press(&mut self) -> input::GestureKind {
        self.run(Command::Continue);
        input::GestureKind::Blocked
    }

    /// A press off the handles with a transform tool live.
    fn live_transform_press(
        &mut self,
        l: &operandi_core::Live,
        press: Press,
        continues: bool,
        screen_rule: bool,
    ) -> input::GestureKind {
        let pos = press.pos;
        let r = press.r;
        let modifiers = press.modifiers;
        if l.tool.is_transform()
            && (!modifiers.shift || continues)
            && !modifiers.alt
            && !modifiers.mac_cmd
        // HM-10 / HM-20 / HM-32 / HM-40: Ctrl hauls are
        // constrained (axis lock, snapped turns; Scale's
        // haul is uniform either way).
        {
            // Off the handles (a press on a handle was taken
            // above, so a handle always wins): the Action
            // Center's rule says what the press does to the
            // centre (AC-RULES v6, `ActionContext::press`),
            // then the press drags the tool freely in the
            // view plane. HM-02: a Shift haul adds to the
            // continued drag where it is; the center stays.
            use operandi_core::CenterPress;
            if continues {
                self.free_transform_drag(l.tool)
            } else if self.element_falloff().is_some() {
                // FO-45: a press picks the element under the
                // pointer and the drag moves it.
                self.begin_element_falloff_drag(l.tool, pos, r)
            } else {
                // Item mode follows the same rule (rule
                // sheet section 4): a placed centre is one
                // centre for every selected item. The
                // press then drags the tool (UIC-76).
                match self.editor.action_context.press() {
                    // A Snaps and Precision preset sets its
                    // own centre with its one click.
                    CenterPress::Pick if self.snap_preset.is_none() => {
                        self.element_press(l.tool, pos, r)
                    }
                    // #145: under Automatic the drag
                    // moves only the centre.
                    CenterPress::Place { snapped: true }
                        if self.editor.action_context.center
                            == operandi_core::CenterMode::Automatic =>
                    {
                        self.begin_center_drag(l.tool, pos, r)
                    }
                    CenterPress::Place { snapped } => {
                        self.place_center_press(l.tool, pos, r, snapped)
                    }
                    // Selection, Selection Border, Origin,
                    // Parent, Local and Pivot: the centre
                    // stays where its rule puts it.
                    _ => self.free_transform_drag(l.tool),
                }
            }
        } else if l.tool == Tool::Bend && !modifiers.shift && !modifiers.alt && !modifiers.mac_cmd {
            // Bend v2: the ring bends, the spine's end moves
            // the spine, any other press moves the centre.
            self.begin_bend(pos, r)
        } else if (modifiers.is_none()
            || (screen_rule && modifiers.shift_only())
            || (ctrl_only(modifiers) && ctrl_hauls_off_handle(l.tool)))
            && off_handle_drag(l.tool)
        {
            // Element Push (FO-45): with an Element falloff a
            // press first picks the element under the
            // pointer; nothing under it, nothing moves.
            let picked = self.element_falloff().is_none() || {
                match self.tweak_pick(pos, r) {
                    Some(pick) => self.run_ok(Command::FalloffElementPick(Some(pick.grab))),
                    None => {
                        self.status = "Element falloff: press on a vertex, edge or polygon".into();
                        false
                    }
                }
            };
            // Off the handles: a drag anywhere drives the tool
            // (Jason, 2026-11-04; DRAG-Q01).
            if !picked {
                input::GestureKind::Blocked
            } else {
                match i2_route::capture(&mut self.editor, OFF_HANDLE, false) {
                    Ok((params, ticket)) => {
                        self.i2_gesture_ticket = ticket;
                        self.clear_fields();
                        input::GestureKind::Handle(OFF_HANDLE, params, l.tool)
                    }
                    Err(e) => {
                        self.status = e;
                        input::GestureKind::Blocked
                    }
                }
            }
        } else {
            self.status="Drag an explicit handle. Overlapping handles require orbiting. Edit fields or Drop/Cancel to finish.".into();
            input::GestureKind::Blocked
        }
    }
}

/// Ctrl alone, no other modifier.
fn ctrl_only(m: egui::Modifiers) -> bool {
    m.ctrl && !m.shift && !m.alt && !m.mac_cmd
}

/// DT-09 (measured on Polygon Bevel): Ctrl + drag off the handles hauls
/// the tool's values ten times finer (`off_handle_speed`). Not for the
/// drags that move elements freely or along rails, which aren't hauls.
pub(super) fn ctrl_hauls_off_handle(tool: Tool) -> bool {
    !matches!(
        tool,
        Tool::EdgeSlide | Tool::VertexSlide | Tool::EdgeExtend | Tool::VertexTear
    )
}
