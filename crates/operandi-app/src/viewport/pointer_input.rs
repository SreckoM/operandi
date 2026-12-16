//! A 3D view's pointer and key input: presses, drags and releases for tools,
//! handles, selection and navigation, routed to the editor's commands.
use super::pointer_press::Press;
use super::*;

impl Operandi {
    fn viewport_pointer_blocked(&self, ui: &Ui) -> bool {
        self.show_diagnostics
            || self.show_about
            || self.modal_owned_input
            || self.menu_owned_input
            || egui::Popup::is_any_open(ui.ctx())
            || self.file_dialog.is_some()
            || self.pending.is_some()
            || self.show_bindings
            || self.recovery_asking()
            || self.recovery_warning.is_some()
            // A preset dragged out of the browser (PB-110) owns the
            // pointer: the views neither select nor run tools under it.
            || self.preset_browser.drag.is_some()
            // UI build mode: the views only move as panels (Jason,
            // 2026-11-20), they don't select, navigate or run tools.
            || self.dots.build_mode
            || !ui.input(|i| i.focused)
    }

    pub(super) fn viewport_input(&mut self, ui: &Ui, response: &Response, r: Rect) {
        if self.viewport_pointer_blocked(ui) {
            self.cancel_kit_view_capture();
            self.end_gesture();
            self.drop_drag = None;
            return;
        }
        if self.pointer_held
            && (self.editor.falloff_edit_pending() || self.editor.selection_start.is_some())
            && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
        {
            self.end_gesture();
            return;
        }
        let mut events = self.view_events(ui, r);
        // G8: presses the user moved become the factory chords the press
        // handling below is written for (mouse_actions.rs).
        self.input_preferences.mouse_actions.apply(
            self.input_preferences.navigation,
            self.editor.session.live.is_some() || self.editor.session.pen_draft.is_some(),
            ui.ctx().cumulative_pass_nr(),
            |pos| r.contains(pos),
            &mut events,
        );
        self.kit_view_tool_input(ui, r, &mut events);
        // Screen Axis searches along the view the tool is used in: note it
        // on each press here (Constrain to Background).
        if self.editor.background_constraint.is_some()
            && events.iter().any(|e| {
                matches!(e, Event::PointerButton { pos, pressed: true, .. } if r.contains(*pos))
            })
        {
            self.note_constraint_view();
        }
        let press_time = ui.input(|i| i.time);
        let double_click_delay = ui.ctx().options(|o| o.input_options.max_double_click_delay);
        let badge = Rect::from_min_max(
            r.left_bottom() + vec2(0., -90.),
            r.left_bottom() + vec2(98., 0.),
        );
        // A release this view didn't see (outside it, or a path that
        // returned early) still ends the held tweak.
        if self.pointer_held
            && events
                .iter()
                .all(|e| !matches!(e, Event::PointerButton { .. }))
            && !ui.input(|i| i.pointer.any_down())
        {
            self.release_pointer();
        }
        self.wrap_cursor(ui, r, &mut events);
        // FreeHaul: Channel Haul takes its own presses, moves and release.
        self.channel_haul_take_events(ui, r, &mut events);
        let superseded = superseded_moves(&events);
        let pointer_down = ui.input(|i| i.pointer.any_down());
        for (index, event) in events.into_iter().enumerate() {
            match event {
                Event::PointerButton {
                    pos,
                    button,
                    pressed: true,
                    modifiers,
                } if self.gpu_memory.frozen && r.contains(pos) => {
                    self.frozen_press(button, modifiers, pos)
                }
                Event::PointerMoved(_)
                    if superseded[index]
                        && self
                            .navigation
                            .as_ref()
                            .is_some_and(|g| latest_position_only(&g.kind)) => {}
                // Alt+Shift+middle-click: the default field of view (view_fov.rs).
                Event::PointerButton {
                    pos,
                    button: PointerButton::Middle,
                    pressed: true,
                    modifiers,
                } if r.contains(pos) && self.is_fov_reset_press(modifiers) => {
                    self.reset_fov(press_time);
                }
                Event::PointerButton {
                    pos,
                    button,
                    pressed: true,
                    modifiers,
                } if r.contains(pos)
                    && matches!(button, PointerButton::Secondary | PointerButton::Middle) =>
                {
                    self.non_primary_press(
                        ui,
                        Press {
                            pos,
                            r,
                            button,
                            modifiers,
                            press_time,
                            double_click_delay,
                        },
                    );
                }
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed: true,
                    modifiers,
                } if r.contains(pos) => {
                    if self.plane_widget && badge.contains(pos) {
                        continue;
                    }
                    self.primary_press(
                        ui,
                        Press {
                            pos,
                            r,
                            button: PointerButton::Primary,
                            modifiers,
                            press_time,
                            double_click_delay,
                        },
                    );
                }
                Event::PointerMoved(pos) => self.pointer_moved(ui, r, pos),
                Event::PointerButton {
                    pos,
                    button,
                    pressed: false,
                    ..
                } => self.pointer_released(ui, r, pos, button),
                // A press still held when the pointer leaves the window
                // keeps going until its release, as egui's own drags do:
                // orbiting, a tool drag or a stroke that runs off the edge
                // doesn't stop dead (Windows tester, 2026-11-21). The OS
                // still sends the moves and the release to this window.
                // Losing focus still ends it, below.
                Event::PointerGone if pointer_down => {}
                Event::WindowFocused(false) | Event::PointerGone => {
                    self.editor.cancel_channel_haul_drag();
                    self.cancel_drop();
                    // An abandoned Command-press must not open the menu later.
                    self.modeling_menu_pressed = false;
                    self.end_gesture();
                }
                _ => {}
            }
        }
        if response.hovered()
            && !self.editor_owned_input
            && !egui::Popup::is_any_open(ui.ctx())
            && !self.fov_wheel(ui)
        {
            let scroll = self.view_scroll(ui).y;
            if scroll != 0. {
                self.wheel_zoom(response.hover_pos(), scroll, r);
            }
        }
    }

    /// This frame's events, less the presses that belong to something drawn
    /// over the view: the frame's controls, popovers, the tool bar, a
    /// window above (UIC-71).
    fn view_events(&self, ui: &Ui, r: Rect) -> Vec<Event> {
        // UIC-71: the frame and its controls take their own presses.
        let header = self.corner.header_hits.get(&self.drawing_view);
        let grip = self
            .dots
            .rects
            .get(&panel_dot::Dot::View(self.drawing_view));
        let drawing_falloff = self.falloff_draw_armed && self.screen_falloff_press().is_some();
        ui.input(|i| i.events.clone())
            .into_iter()
            .filter(|event| {
                let Event::PointerButton {
                    pos,
                    button,
                    pressed: true,
                    modifiers,
                } = *event
                else {
                    return true;
                };
                // #83: a dock split's resize line reaches a few points into
                // the views either side. A press on it resizes the panels;
                // the active tool never sees it (UIC-71).
                if self.resize_line_hot && on_resize_line(ui, r, pos) {
                    return false;
                }
                // N03: a popover's title bar must not drive the active tool.
                if self.overlay_rects.iter().any(|rect| rect.contains(pos)) {
                    return false;
                }
                // TMB-08: nor the tool bar's strip or pop-out floating over
                // the view.
                if self.over_toolbar_float(pos) {
                    return false;
                }
                // UIC-61/181: a press on a window drawn above this view (a
                // popover such as the Add browser, a floating panel, a
                // menu) is that window's. A panel drawn after this view
                // claims the pointer (`menu_owned_input`) too late for
                // this frame, so ask egui which layer is on top instead: in
                // Item mode the press deselected the mesh, which closed the
                // Mesh Stack's Add Operator browser (bug report #5).
                if over_window_above(ui, pos) {
                    return false;
                }
                let over_grip = grip.is_some_and(|rect| rect.contains(pos));
                if over_grip && button == PointerButton::Primary && drawing_falloff {
                    return true;
                }
                !over_grip
                    && !header.is_some_and(|hits| hits.iter().any(|rect| rect.contains(pos)))
                    && !(r.contains(pos) && panel_dot::grip_shortcut(button, modifiers))
            })
            .collect()
    }

    /// Free Cursor: during a drag the pointer is put back in at the
    /// opposite edge when it reaches one, and the drag reads on as if it
    /// had kept going.
    fn wrap_cursor(&mut self, ui: &Ui, r: Rect, events: &mut [Event]) {
        // Free Cursor (the tester, 2026-11-25): during a drag the pointer
        // is put back in at the opposite edge when it reaches one, and the
        // drag reads on as if it had kept going.
        if self.navigation.is_none() {
            self.cursor_wrap.reset();
        }
        let real_latest = crate::cursor_wrap::latest(events);
        self.cursor_wrap.read_events(events);
        // Whatever the Input Device (the tester, 2026-11-26): with a pen,
        // whose place can't be moved, the drag simply goes on unwrapped.
        if self.input_preferences.options.unrestricted_cursor
            && self.navigation.as_ref().is_some_and(|g| wraps(&g.kind))
            && ui.input(|i| i.pointer.any_down())
            && let Some(real) = real_latest
            && let Some(to) = self.cursor_wrap.put_back(real, r)
        {
            ui.ctx()
                .send_viewport_cmd(egui::ViewportCommand::CursorPosition(to));
        }
    }

    /// The pointer moved: the gesture in progress follows it.
    fn pointer_moved(&mut self, ui: &Ui, r: Rect, pos: Pos2) {
        if self.drop_drag.is_some() {
            let _ = pos;
            ui.ctx().request_repaint();
        }
        if let Some(mut g) = self.navigation.take() {
            // A press that became a paint drag is no first click
            // of a double-click, even if it comes back.
            if matches!(g.kind, input::GestureKind::Select)
                && pos.distance(g.start) > EDGE_DOUBLE_CLICK_DISTANCE
            {
                self.last_component_press = None;
                self.last_empty_shift_press = None;
            }
            if let input::GestureKind::Draw(d) = &mut g.kind {
                let start = g.start;
                self.draw_drag(d, start, pos, r);
            }
            if let input::GestureKind::SolidSketch(d) = &mut g.kind {
                let start = g.start;
                self.solid_sketch_drag(d, start, pos, r);
            }
            if let input::GestureKind::Skeleton(d) = &g.kind {
                let (d, start) = (d.clone(), g.start);
                self.skeleton_drag(&d, start, pos, r);
            }
            if let input::GestureKind::Pose(d) = &g.kind {
                let (d, start) = (d.clone(), g.start);
                self.pose_drag(&d, start, pos, r);
            }
            if let input::GestureKind::PenDrag { point } = g.kind
                && pos.distance(g.start) >= 1.
            {
                self.pen_drag(point, pos, r);
            }
            if matches!(g.kind, input::GestureKind::WeldDrag) {
                self.weld_move(pos, r);
            }
            if let input::GestureKind::Haul(drag) = &mut g.kind {
                self.haul_move(drag, pos);
            }
            if let input::GestureKind::PenOffset {
                start_offset,
                metres_per_pixel,
            } = g.kind
            {
                self.pen_offset_drag(start_offset, metres_per_pixel, pos.x - g.start.x);
            }
            if let input::GestureKind::Lasso(path, _) = &mut g.kind
                && path.last().is_none_or(|p| p.distance(pos) >= 1.)
            {
                if path.len() < 4096 {
                    path.push(pos);
                } else {
                    self.status = "Lasso path budget is 4096 points".into();
                }
            }
            if let input::GestureKind::ScreenFalloffDraw { start, path } = &mut g.kind {
                let start = *start;
                self.screen_falloff_drag(start, path, pos, r);
            }
            if let input::GestureKind::SketchStroke(stroke) = &mut g.kind {
                self.sketch_stroke_move(stroke, pos, false);
            } else {
                self.gesture_move(&g, pos, r);
            }
            // Orbit Momentum reads the pointer's speed at the release.
            if matches!(
                g.kind,
                input::GestureKind::Navigate(input::NavigationKind::Orbit)
            ) {
                let first = g.last == g.start;
                self.note_orbit_place(ui.ctx(), first, ui.input(|i| i.time), pos);
            }
            ui.ctx().request_repaint();
            g.last = pos;
            self.navigation = Some(g);
        }
    }
}

// A real mouse reports several moves per frame. A move followed by
// another before any button change is superseded: gestures that
// read only the start and the latest position skip it, so a drag
// runs its tool update once per frame instead of once per event
// (on a large mesh the per-event updates outran the frame and the
// drag fell behind further every frame).
fn superseded_moves(events: &[Event]) -> Vec<bool> {
    (0..events.len())
        .map(|i| {
            matches!(events[i], Event::PointerMoved(_))
                && events[i + 1..]
                    .iter()
                    .take_while(|e| !matches!(e, Event::PointerButton { .. }))
                    .any(|e| matches!(e, Event::PointerMoved(_)))
        })
        .collect()
}

/// Gestures whose drag depends only on where it started and where the
/// pointer is now, so intermediate pointer moves in a frame can be skipped.
/// Paths (lasso, sketch, pen, draw), painting and navigation keep every
/// move.
/// Drags that go on past the view's edge with Free Cursor: navigation and
/// the value drags (tool handles, the drag layer, counts and sizes). Not
/// those that draw or pick under the pointer (selection, lasso, strokes,
/// drawing shapes, tweaking a point).
fn wraps(kind: &input::GestureKind) -> bool {
    use input::GestureKind as G;
    match kind {
        G::Navigate(k) => *k != input::NavigationKind::BoxZoom,
        G::Numeric(n) => matches!(
            n,
            input::NumericDrag::Spike(_)
                | input::NumericDrag::Bridge(_)
                | input::NumericDrag::Reduction(..)
        ),
        G::Handle(..)
        | G::ItemHandle(_)
        | G::PolyHaul(_)
        | G::Haul(_)
        | G::Falloff(..)
        | G::FalloffSteps { .. }
        | G::FalloffRadius { .. }
        | G::AirbrushSize { .. }
        | G::SculptSize { .. }
        | G::SculptStrength { .. }
        | G::Bend(_)
        | G::Duplicate(_) => true,
        G::PaintSize { .. } => true,
        _ => false,
    }
}

pub(super) fn latest_position_only(kind: &input::GestureKind) -> bool {
    matches!(
        kind,
        input::GestureKind::Handle(..)
            | input::GestureKind::CenterDrag { .. }
            | input::GestureKind::ItemHandle(_)
            | input::GestureKind::Falloff(..)
            | input::GestureKind::FalloffDraw { .. }
            | input::GestureKind::Tweak { .. }
            | input::GestureKind::Numeric(_)
            | input::GestureKind::PolyHaul(_)
            | input::GestureKind::Haul(_)
            // A stroke lays its dabs along the straight line from its last
            // dab, so skipped moves cost nothing but their kinks.
            | input::GestureKind::Sculpt
            | input::GestureKind::SculptSize { .. }
            | input::GestureKind::SculptStrength { .. }
    ) || painting_fast(kind)
}

/// Whether `pos` is on a window (an egui area that takes the pointer) drawn
/// above the layer `ui` draws on: what the user clicks there is that window.
/// Is `pos` on the strip along the view's edge that a dock split's resize
/// line covers (the gap between panels plus the line's grab reach)?
fn on_resize_line(ui: &Ui, r: Rect, pos: Pos2) -> bool {
    let reach = ui.style().interaction.resize_grab_radius_side + operandi_layout::GAP;
    r.expand(reach).contains(pos) && !r.shrink(reach).contains(pos)
}

pub(super) fn over_window_above(ui: &Ui, pos: Pos2) -> bool {
    let own = ui.layer_id();
    ui.ctx()
        .layer_id_at(pos)
        .is_some_and(|top| top != own && top.order >= own.order)
}

/// Paint strokes skip moves like sculpt strokes (the dabs follow the
/// straight line from the last one).
pub(super) fn painting_fast(kind: &input::GestureKind) -> bool {
    matches!(
        kind,
        input::GestureKind::Paint | input::GestureKind::PaintSize { .. }
    )
}
