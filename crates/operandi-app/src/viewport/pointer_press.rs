//! A press in a 3D view: which tool, handle, brush or selection takes it.
//! Was two arms of `viewport_input` (untangle batch 7). Each claimant is
//! asked in turn; the first that takes the press ends the search.
use super::*;

/// A pointer button going down inside a view.
#[derive(Clone, Copy)]
pub(super) struct Press {
    pub pos: Pos2,
    /// The view's rectangle.
    pub r: Rect,
    pub button: PointerButton,
    pub modifiers: egui::Modifiers,
    /// When, in egui's seconds, and the longest gap that still makes a
    /// double click.
    pub press_time: f64,
    pub double_click_delay: f64,
}

impl Operandi {
    /// A right or middle press: navigation, the brushes' and tools' own
    /// right-button gestures, then the lasso.
    pub(super) fn non_primary_press(&mut self, ui: &Ui, press: Press) {
        let pos = press.pos;
        let r = press.r;
        let button = press.button;
        let modifiers = press.modifiers;
        if !self.confirm_fields() {
            return;
        }
        // Every press to its release is one undo step, whatever
        // gesture it starts below.
        self.hold_pointer();
        // HM-01: modifiers are decided at the press.
        self.begin_constrain(modifiers);
        // UIC-76/320/326: a button the user gave a value hauls it ahead of
        // the tool's own right or middle drag; navigation still wins.
        if input::navigation(modifiers).is_none()
            && !self.editor_owned_input
            && let Some(which) = crate::haul_view::button_of(button)
            && let Some(kind) = self.begin_user_haul(which, pos, r, modifiers)
        {
            self.navigation = Some(input::Navigation {
                kind,
                start: pos,
                last: pos,
                modifiers,
                button,
            });
            return;
        }
        if self.non_primary_tool_press(ui, press)
            || self.middle_tool_press(press)
            || self.secondary_tool_press(press)
        {
            return;
        }
        // The shared drag layer (DL-01..09): after navigation,
        // the falloff layer's own right-drag and the tool's
        // other claims above, a right or middle drag drives the
        // value the tool's row lists for that button. A middle
        // click on Smooth Shift still clones it.
        if input::navigation(modifiers).is_none()
            && !self.editor_owned_input
            && let Some(which) = crate::haul_view::button_of(button)
            && let Some(kind) = {
                let click = self.haul_click(which, modifiers);
                self.begin_haul(which, pos, r, click)
            }
        {
            self.navigation = Some(input::Navigation {
                kind,
                start: pos,
                last: pos,
                modifiers,
                button,
            });
            return;
        }
        // TP-20: Topology Pen's right and middle gestures.
        if matches!(button, PointerButton::Secondary | PointerButton::Middle)
            && input::navigation(modifiers).is_none()
            && self.topology_pen_open()
        {
            let kind = self.topology_pen_press(button, modifiers, pos, r);
            self.navigation = Some(input::Navigation {
                kind,
                start: pos,
                last: pos,
                modifiers,
                button,
            });
            return;
        }
        // TWR-06/10: with Tweak, a right-drag anywhere resizes
        // Range; Shift, Ctrl and Cmd change nothing. (Alt drags
        // stay navigation, above.)
        if button == PointerButton::Secondary
            && input::navigation(modifiers).is_none()
            && self
                .editor
                .session
                .live
                .as_ref()
                .is_some_and(|l| l.tool == Tool::Tweak)
        {
            // Press to release is one undo step (TWR-14).
            self.navigation = Some(input::Navigation {
                kind: self.begin_tweak_range(pos, r),
                start: pos,
                last: pos,
                modifiers,
                button,
            });
            return;
        }
        if button == PointerButton::Middle
            && input::navigation(modifiers).is_none()
            && !self.editor_owned_input
            && let Some(kind) = self.slice_press(pos, r, modifiers, button)
        {
            self.navigation = Some(input::Navigation {
                kind,
                start: pos,
                last: pos,
                modifiers,
                button,
            });
            return;
        }
        if button == PointerButton::Middle
            && input::navigation(modifiers).is_none()
            && self
                .editor
                .session
                .live
                .as_ref()
                .is_some_and(|l| l.tool.is_smooth_shift())
        {
            self.run(Command::CloneSmoothShift);
            self.clear_fields();
            return;
        }
        // DPM-06/10 (D1): middle-click a Pen or Tube point
        // deletes it in any mode; Shift also deletes every later
        // point. A middle-click elsewhere does nothing.
        if button == PointerButton::Middle
            && input::navigation(modifiers).is_none()
            && !modifiers.ctrl
            && !modifiers.mac_cmd
            && (self.editor.session.pen_draft.is_some() || self.tube_active())
        {
            self.point_delete_press(pos, r, modifiers.shift);
            self.navigation = Some(input::Navigation {
                kind: input::GestureKind::Blocked,
                start: pos,
                last: pos,
                modifiers,
                button,
            });
            return;
        }
        if self.editor.session.live.is_some()
            || self.editor.session.pen_draft.is_some()
            || input::navigation(modifiers).is_some()
        {
            self.status="This tool/navigation context owns non-primary hauling; selection lasso is unavailable".into();
            return;
        }
        // Items lasso too (the tester, 2026-11-29): right drag the items
        // it touches, middle drag through.
        if self.editor.scene.selection.mode == Mode::Item
            && button == PointerButton::Secondary
            && self.mouse_region_click(pos, r)
        {
            return;
        }
        self.run(Command::BeginSelection);
        self.navigation = Some(input::Navigation {
            kind: input::GestureKind::Lasso(vec![pos], button == PointerButton::Middle),
            start: pos,
            last: pos,
            modifiers,
            button,
        });
    }

    /// Navigation and the tools that take either non-primary button. True
    /// when one took the press.
    fn non_primary_tool_press(&mut self, ui: &Ui, press: Press) -> bool {
        let pos = press.pos;
        let r = press.r;
        let button = press.button;
        let modifiers = press.modifiers;
        // Blender- and Maya-style presets navigate with these buttons.
        if let Some(nav) = self
            .input_preferences
            .navigation
            .navigation(button, modifiers)
        {
            self.navigation = Some(input::Navigation {
                kind: input::GestureKind::Navigate(nav),
                start: pos,
                last: pos,
                modifiers,
                button,
            });
            return true;
        }
        // IK-51: middle-drag (FK) and right-click (pins).
        if self.pose_active()
            && input::navigation(modifiers).is_none()
            && let Some(kind) = self.pose_press(pos, r, button, modifiers)
        {
            self.navigation = Some(input::Navigation {
                kind,
                start: pos,
                last: pos,
                modifiers,
                button,
            });
            ui.ctx().request_repaint();
            return true;
        }
        // Solid Sketch: right drag scales, middle click deletes.
        if let Some(kind) = self.solid_sketch_press(pos, r, button, modifiers) {
            self.navigation = Some(input::Navigation {
                kind,
                start: pos,
                last: pos,
                modifiers,
                button,
            });
            return true;
        }
        // SC-22/23: with a sculpt brush, right-drag sizes it and
        // middle-drag sets its strength; a right-click that
        // doesn't move still opens the menu (on release).
        // PNT-53: with a paint tool, right-drag sizes the tip;
        // middle-drag does nothing.
        if self.painting.brush.tool.is_some() && input::navigation(modifiers).is_none() {
            let kind = if button == PointerButton::Secondary {
                self.begin_paint_size(pos)
            } else {
                input::GestureKind::Blocked
            };
            self.navigation = Some(input::Navigation {
                kind,
                start: pos,
                last: pos,
                modifiers,
                button,
            });
            return true;
        }
        if self.sculpt.brush.is_some() && input::navigation(modifiers).is_none() {
            let kind = if button == PointerButton::Secondary {
                self.begin_sculpt_size(pos)
            } else {
                self.begin_sculpt_strength(pos)
            };
            self.navigation = Some(input::Navigation {
                kind,
                start: pos,
                last: pos,
                modifiers,
                button,
            });
            return true;
        }
        false
    }

    /// The middle button's own gestures, and the draw tools' non-primary
    /// press. True when one took the press.
    fn middle_tool_press(&mut self, press: Press) -> bool {
        let pos = press.pos;
        let r = press.r;
        let button = press.button;
        let modifiers = press.modifiers;
        // MN-03.1: a drawn Cube, Sphere or Cylinder: a middle drag
        // keeps it and starts a copy at the pointer with the same
        // settings, which the drag then adjusts.
        if button == PointerButton::Middle
            && modifiers.is_none()
            && self
                .haul_tool(operandi_core::haul::Button::Middle)
                .is_none()
            && let Some(live) = self
                .editor
                .session
                .live
                .clone()
                .filter(|l| matches!(l.tool, Tool::Box | Tool::Sphere | Tool::Cylinder))
        {
            let kind = self.begin_primitive_copy(live, pos, r);
            self.navigation = Some(input::Navigation {
                kind,
                start: pos,
                last: pos,
                modifiers,
                button,
            });
            return true;
        }
        // MR-01: with a geometry creation tool (Bevel, Extrude, Inset,
        // Edge Bevel...), a middle press keeps the step and repeats it
        // as a new one; a drag shapes the new step (creation_repeat.rs).
        if self.creation_repeat_applies(button, modifiers) {
            let kind = self.creation_repeat_press(pos, r);
            self.navigation = Some(input::Navigation {
                kind,
                start: pos,
                last: pos,
                modifiers,
                button,
            });
            return true;
        }
        // HM-04: with a transform tool, a middle press repeats the
        // previous drag's amounts and a drag goes on from there; a
        // click without moving keeps the repeat. Navigation
        // presets that claim the button win (above).
        if button == PointerButton::Middle
            && modifiers.is_none()
            && let Some(tool) = self
                .editor
                .session
                .live
                .as_ref()
                .map(|l| l.tool)
                .filter(|t| t.transforms_items())
        {
            // RPT-02/07: a typed amount still showing counts as
            // an apply, so record it as its own step first and
            // the middle-click repeats it (type 15, click: 30°).
            if self.editor.transform_change_pending() {
                self.run(Command::CommitTransformStep);
                self.clear_fields();
            }
            // The repeat and the drag after it are one tweak
            // (the press holds the pointer, above).
            let kind = match self.editor.repeat_transform_params() {
                Ok(params) => {
                    self.run(Command::Preview(params));
                    self.free_transform_drag(tool)
                }
                Err(e) => {
                    self.status = e;
                    input::GestureKind::Blocked
                }
            };
            self.navigation = Some(input::Navigation {
                kind,
                start: pos,
                last: pos,
                modifiers,
                button,
            });
            return true;
        }
        if self.draw.is_some()
            && input::navigation(modifiers).is_none()
            && let Some(kind) = self.draw_press(
                pos,
                r,
                modifiers,
                if button == PointerButton::Secondary {
                    1
                } else {
                    2
                },
            )
        {
            self.navigation = Some(input::Navigation {
                kind,
                start: pos,
                last: pos,
                modifiers,
                button,
            });
            return true;
        }
        false
    }

    /// The tools' right-button gestures. True when one took the press.
    fn secondary_tool_press(&mut self, press: Press) -> bool {
        let pos = press.pos;
        let r = press.r;
        let button = press.button;
        let modifiers = press.modifiers;
        // Pen walls: right-drag left/right sets Offset.
        if button == PointerButton::Secondary
            && input::navigation(modifiers).is_none()
            && let Some(draft) = &self.editor.session.pen_draft
            && draft.options().wall != WallMode::Off
        {
            let at = draft
                .points()
                .last()
                .copied()
                .unwrap_or(self.workplane_center());
            let metres_per_pixel = self.camera.metres_per_pixel(at, r).unwrap_or(0.01);
            self.navigation = Some(input::Navigation {
                kind: input::GestureKind::PenOffset {
                    start_offset: draft.options().offset,
                    metres_per_pixel,
                },
                start: pos,
                last: pos,
                modifiers,
                button,
            });
            return true;
        }
        if button == PointerButton::Secondary
            && self.utility.is_some()
            && input::navigation(modifiers).is_none()
            && let Some(kind) = self.utility_press(pos, r, modifiers, true)
        {
            self.navigation = Some(input::Navigation {
                kind,
                start: pos,
                last: pos,
                modifiers,
                button,
            });
            return true;
        }
        if button == PointerButton::Secondary
                        && input::navigation(modifiers).is_none()
                        && let Some(live) = self.editor.session.live.as_ref()
                        && live.tool.is_primitive()
                        // Sphere and Cylinder right-drag through the drag
                        // layer below; Box keeps its own Segments drag.
                        && self.haul_tool(operandi_core::haul::Button::Right).is_none()
        {
            self.navigation = Some(input::Navigation {
                kind: self.begin_primitive_alternate(live.clone(), pos, r),
                start: pos,
                last: pos,
                modifiers,
                button,
            });
            return true;
        }
        // Duplicate tools: right-drag changes counts (CL-22,
        // AR-22, RA-21); press to release is one step.
        if button == PointerButton::Secondary
            && input::navigation(modifiers).is_none()
            && let Some(kind) = self.duplicate_count_press(pos)
        {
            self.navigation = Some(input::Navigation {
                kind,
                start: pos,
                last: pos,
                modifiers,
                button,
            });
            return true;
        }
        // SPEC-SELECTION-FALLOFF-FLEX §1, FO-46: with a
        // Selection falloff in the stack under a live tool, a
        // right-drag anywhere changes Steps instead of the
        // tool's own right-drag, and a right-click adds one
        // (provisional, SF-Q7, FO-Q04).
        if button == PointerButton::Secondary
            && input::navigation(modifiers).is_none()
            && let Some((layer, f)) = falloff_panel::selection_layer(&self.editor)
            && self
                .editor
                .session
                .live
                .as_ref()
                .is_some_and(|l| l.tool.card().layers.falloff)
        {
            self.status = format!(
                "Selection falloff Steps: {} · drag right for more, left for fewer",
                f.steps
            );
            self.navigation = Some(input::Navigation {
                kind: input::GestureKind::FalloffSteps {
                    layer,
                    start: f.steps,
                },
                start: pos,
                last: pos,
                modifiers,
                button,
            });
            return true;
        }
        // FO-44: a right-drag resizes the Airbrush brush.
        if button == PointerButton::Secondary
            && input::navigation(modifiers).is_none()
            && let Some(kind) = self.begin_airbrush_size()
        {
            self.navigation = Some(input::Navigation {
                kind,
                start: pos,
                last: pos,
                modifiers,
                button,
            });
            return true;
        }
        // MN-03.2 / RB-08/09: the falloff's right drag; FO-47:
        // Soft Selection Radius; UIC-320: a transform tool's
        // right press places the Action Center
        // (right_press_center.rs).
        if button == PointerButton::Secondary
            && input::navigation(modifiers).is_none()
            && let Some(kind) = self.right_press_tool(pos, r, modifiers)
        {
            self.navigation = Some(input::Navigation {
                kind,
                start: pos,
                last: pos,
                modifiers,
                button,
            });
            return true;
        }
        false
    }

    /// A left press: the modes and tools that own every press first, then
    /// the gesture it starts (`primary_press_gesture`).
    pub(super) fn primary_press(&mut self, ui: &Ui, press: Press) {
        let pos = press.pos;
        let r = press.r;
        let modifiers = press.modifiers;
        self.hold_pointer();
        if !self.confirm_fields() {
            if let Some(id) = self.field_focus {
                ui.memory_mut(|m| m.request_focus(id));
            }
            return;
        }
        self.release_field_for_view_press(ui.ctx());
        if self.mode_press(ui, press)
            || self.brush_press(ui, press)
            || self.click_tool_press(ui, press)
            || self.pen_or_drop_press(ui, press)
        {
            return;
        }
        // HM-01: modifiers are decided at the press.
        self.begin_constrain(modifiers);
        // HM-02: Shift-drag with a transform tool continues the
        // drag just made (its values keep growing); a plain drag
        // starts fresh.
        let continues = modifiers.shift
            && !modifiers.ctrl
            && !modifiers.alt
            && !modifiers.mac_cmd
            && self
                .input_preferences
                .navigation
                .navigation(PointerButton::Primary, modifiers)
                .is_none()
            && self
                .editor
                .session
                .live
                .as_ref()
                .is_some_and(|l| l.tool.transforms_items());
        if continues {
            self.run(Command::ContinueTransformStep);
        }
        // MN-03.3: with the Screen falloff on, Bevel and Twist
        // Bevel follow the transform rule: a plain drag starts a
        // fresh edit on the last one's result, Shift keeps
        // adjusting the same edit.
        let screen_rule = self.screen_fresh_rule();
        if screen_rule
            && modifiers.is_none()
            && !self.falloff_draw_armed
            && self.falloff_hit(pos, r).is_none()
            && self
                .editor
                .session
                .live
                .as_ref()
                .is_some_and(|l| l.applied && self.editor.scene != l.base)
        {
            self.run(Command::Continue);
            self.bevel_dragged = false;
        }
        // Soft Drag (DEFORM, FO-43): every press centres the
        // screen circle on the pointer before the drag moves
        // what is inside it.
        if modifiers.is_none() {
            self.soft_drag_press(pos, r);
        }
        let kind = self.primary_press_gesture(ui.ctx(), press, continues, screen_rule);
        ui.ctx().request_repaint();
        self.navigation = Some(input::Navigation {
            kind,
            start: pos,
            last: pos,
            modifiers,
            button: PointerButton::Primary,
        });
    }

    /// The sketch, draw, pose, skeleton and utility modes. True when one
    /// took the press.
    fn mode_press(&mut self, ui: &Ui, press: Press) -> bool {
        let pos = press.pos;
        let r = press.r;
        let modifiers = press.modifiers;
        if self.editor.session.solid_sketch.is_some()
            && !self.text_editor_focused(ui.ctx())
            && let Some(kind) = self.solid_sketch_press(pos, r, PointerButton::Primary, modifiers)
        {
            self.navigation = Some(input::Navigation {
                kind,
                start: pos,
                last: pos,
                modifiers,
                button: PointerButton::Primary,
            });
            ui.ctx().request_repaint();
            return true;
        }
        if self.draw.is_some()
            && input::navigation(modifiers).is_none()
            && !self.text_editor_focused(ui.ctx())
            && let Some(kind) = self.draw_press(pos, r, modifiers, 0)
        {
            self.navigation = Some(input::Navigation {
                kind,
                start: pos,
                last: pos,
                modifiers,
                button: PointerButton::Primary,
            });
            return true;
        }
        // IK-50: the Pose tool takes the press first.
        if self.pose_active()
            && input::navigation(modifiers).is_none()
            && !self.text_editor_focused(ui.ctx())
            && let Some(kind) = self.pose_press(pos, r, PointerButton::Primary, modifiers)
        {
            self.navigation = Some(input::Navigation {
                kind,
                start: pos,
                last: pos,
                modifiers,
                button: PointerButton::Primary,
            });
            ui.ctx().request_repaint();
            return true;
        }
        // SK-10: the Skeleton tool takes a plain or Shift press;
        // Alt stays navigation.
        if self.skeleton_active()
            && input::navigation(modifiers).is_none()
            && !self.text_editor_focused(ui.ctx())
            && let Some(kind) = self.skeleton_press(pos, r, modifiers)
        {
            self.navigation = Some(input::Navigation {
                kind,
                start: pos,
                last: pos,
                modifiers,
                button: PointerButton::Primary,
            });
            ui.ctx().request_repaint();
            return true;
        }
        if !self.text_editor_focused(ui.ctx()) && self.rig_clay_press(pos, r, modifiers) {
            ui.ctx().request_repaint();
            return true;
        }
        // ACS-30: in a rig's Guide context, a press on a guide
        // drags it (no tool active; Alt stays navigation).
        if input::navigation(modifiers).is_none()
            && !self.text_editor_focused(ui.ctx())
            && let Some(kind) = self
                .rig_guide_press(pos, r)
                .or_else(|| self.rig_controller_press(pos, r))
        {
            self.navigation = Some(input::Navigation {
                kind,
                start: pos,
                last: pos,
                modifiers,
                button: PointerButton::Primary,
            });
            ui.ctx().request_repaint();
            return true;
        }
        // A Create panel utility (Paste Tool, Ruler, Align…) takes
        // the press when it wants it. Mesh Paint reads the tool
        // falloff, so a press on one of its handles moves the
        // falloff instead of painting (#46 point 9).
        if self.utility.is_some()
            && input::navigation(modifiers).is_none()
            && !self.text_editor_focused(ui.ctx())
            && !(matches!(
                self.utility,
                Some(crate::create_utility::Utility::MeshPaint(_))
            ) && self.editor.spatial_falloff.is_some()
                && self.falloff_hit(pos, r).is_some())
            && let Some(kind) = self.utility_press(pos, r, modifiers, false)
        {
            self.navigation = Some(input::Navigation {
                kind,
                start: pos,
                last: pos,
                modifiers,
                button: PointerButton::Primary,
            });
            return true;
        }
        false
    }

    /// The paint and sculpt brushes. True when one took the press.
    fn brush_press(&mut self, ui: &Ui, press: Press) -> bool {
        let pos = press.pos;
        let r = press.r;
        let modifiers = press.modifiers;
        // A sculpt brush takes a plain, Ctrl or Shift press (SC-60,
        // SC-61); Alt stays navigation (SC-64) and Cmd keeps its
        // menu.
        // PNT-48: a paint tool takes a plain press; Alt stays
        // navigation, Cmd keeps its menu.
        if (self.painting.brush.tool.is_some() || self.painting.brush.lasso_mode)
            && input::navigation(modifiers).is_none()
            && !(modifiers.mac_cmd
                && self.painting.brush.tool != Some(operandi_core::paint_stroke::PaintTool::Clone))
            && self
                .input_preferences
                .navigation
                .navigation(PointerButton::Primary, modifiers)
                .is_none()
            && !self.text_editor_focused(ui.ctx())
        {
            let kind = self.paint_press(pos, r, modifiers);
            ui.ctx().request_repaint();
            self.navigation = Some(input::Navigation {
                kind,
                start: pos,
                last: pos,
                modifiers,
                button: PointerButton::Primary,
            });
            return true;
        }
        if self.sculpt.brush.is_some()
            && input::navigation(modifiers).is_none()
            && !modifiers.mac_cmd
            && self
                .input_preferences
                .navigation
                .navigation(PointerButton::Primary, modifiers)
                .is_none()
            && !self.text_editor_focused(ui.ctx())
        {
            let kind = self.sculpt_press(pos, r, modifiers);
            ui.ctx().request_repaint();
            self.navigation = Some(input::Navigation {
                kind,
                start: pos,
                last: pos,
                modifiers,
                button: PointerButton::Primary,
            });
            return true;
        }
        false
    }

    /// The click-driven tools: armed Edge tools, armed commands, welds.
    /// True when one took the press.
    fn click_tool_press(&mut self, ui: &Ui, press: Press) -> bool {
        let pos = press.pos;
        let r = press.r;
        let modifiers = press.modifiers;
        // Armed Edge panel tool (Add Loop / Add Point): a click on
        // an edge adds one; Ctrl places it at the middle, Shift
        // is an ordinary click (AL-PHY-02/03), and Command does
        // nothing and opens no menu (AL-PHY-04).
        if self.edge_click.is_some() && modifiers.mac_cmd && input::navigation(modifiers).is_none()
        {
            return true;
        }
        if self.edge_click.is_some()
            && input::navigation(modifiers).is_none()
            && !self.editor_owned_input
            && !self.text_editor_focused(ui.ctx())
        {
            let (taken, slide) = self.edge_click_at(pos, r, modifiers.ctrl);
            if let Some(kind) = slide {
                self.navigation = Some(input::Navigation {
                    kind,
                    start: pos,
                    last: pos,
                    modifiers,
                    button: PointerButton::Primary,
                });
            }
            if taken {
                return true;
            }
        }
        // CS-02/15: the first press with an armed tool makes it
        // live at the click, then goes on as that tool's own
        // press (click_start_view.rs).
        if self.editor.is_armed()
            && input::navigation(modifiers).is_none()
            && !self.editor_owned_input
            && !self.text_editor_focused(ui.ctx())
            && !self.start_armed_tool(pos, r)
        {
            self.navigation = Some(input::Navigation {
                kind: input::GestureKind::Blocked,
                start: pos,
                last: pos,
                modifiers,
                button: PointerButton::Primary,
            });
            return true;
        }
        // Duplicate tools take their presses (duplicate_view.rs).
        if input::navigation(modifiers).is_none()
            && !self.editor_owned_input
            && !self.text_editor_focused(ui.ctx())
            && let Some(kind) = self.duplicate_press(pos, r, modifiers)
        {
            self.navigation = Some(input::Navigation {
                kind,
                start: pos,
                last: pos,
                modifiers,
                button: PointerButton::Primary,
            });
            ui.ctx().request_repaint();
            return true;
        }
        // DL-Q04 (provisional): on a Mac trackpad Cmd+drag
        // stands in for a middle drag and Cmd+Shift+drag for a
        // right drag, for tools whose drag-control row lists
        // that button. Handles and the tool's own on-screen
        // controls still win (DL-01).
        if input::navigation(modifiers).is_none()
            && !self.editor_owned_input
            && !self.text_editor_focused(ui.ctx())
            && self
                .input_preferences
                .navigation
                .navigation(PointerButton::Primary, modifiers)
                .is_none()
            && let Some(which) = crate::haul_view::trackpad_button(modifiers)
            && self.haul_owner(which).is_some()
            && self.handle_hit(pos, r).is_none()
            && !self.haul_on_tool_control(pos, r)
            && let Some(kind) = {
                // Shift is part of the Cmd+Shift stand-in for a right
                // drag here, not percent snapping (PF-12).
                self.handle_coarse = false;
                let click = self.haul_click(which, modifiers);
                self.begin_haul(which, pos, r, click)
            }
        {
            self.navigation = Some(input::Navigation {
                kind,
                start: pos,
                last: pos,
                modifiers,
                button: PointerButton::Primary,
            });
            ui.ctx().request_repaint();
            return true;
        }
        // Slice tools take their presses (slice_view.rs).
        if input::navigation(modifiers).is_none()
            && !self.editor_owned_input
            && !self.text_editor_focused(ui.ctx())
            && let Some(kind) = self.slice_press(pos, r, modifiers, PointerButton::Primary)
        {
            self.navigation = Some(input::Navigation {
                kind,
                start: pos,
                last: pos,
                modifiers,
                button: PointerButton::Primary,
            });
            ui.ctx().request_repaint();
            return true;
        }
        // Weld (WD-01): the press picks a point and drags it.
        if self.vertex_weld
            && input::navigation(modifiers).is_none()
            && !self.editor_owned_input
            && !self.text_editor_focused(ui.ctx())
        {
            let kind = self.weld_press(pos, r);
            self.navigation = Some(input::Navigation {
                kind,
                start: pos,
                last: pos,
                modifiers,
                button: PointerButton::Primary,
            });
            ui.ctx().request_repaint();
            return true;
        }
        // A click adding a point with Create. A press on a
        // handle is left to the handle gesture.
        if input::navigation(modifiers).is_none()
            && !self.editor_owned_input
            && !self.text_editor_focused(ui.ctx())
            && self
                .editor
                .session
                .live
                .as_ref()
                .is_some_and(|l| l.tool == Tool::VertexCreate)
            && self.vertex_click_at(pos, r)
        {
            return true;
        }
        false
    }

    /// The Pen's draft, then a drop. True when one took the press.
    fn pen_or_drop_press(&mut self, ui: &Ui, press: Press) -> bool {
        let pos = press.pos;
        let r = press.r;
        let modifiers = press.modifiers;
        // Draw tools Pen: Shift-click ends this polygon and starts
        // the next; it adds no point.
        if self.editor.session.pen_draft.is_some()
            && modifiers.shift_only()
            && !self.editor_owned_input
            && !self.text_editor_focused(ui.ctx())
        {
            if self.run_ok(Command::Drop) {
                self.run(Command::PenStart);
                self.status = "Pen · new polygon · click its first point".into();
            }
            return true;
        }
        // Make Quads: Ctrl+click ends the strip with a triangle.
        let strip_end = modifiers.ctrl
            && !modifiers.shift
            && !modifiers.alt
            && !modifiers.mac_cmd
            && self
                .editor
                .session
                .pen_draft
                .as_ref()
                .is_some_and(|d| d.options().strip())
            && self
                .input_preferences
                .navigation
                .navigation(PointerButton::Primary, modifiers)
                .is_none();
        if self.editor.session.pen_draft.is_some() && (modifiers.is_none() || strip_end) {
            if self.editor_owned_input || self.text_editor_focused(ui.ctx()) {
                self.status = "Finish editing the field before capturing a Pen point".into();
            } else if let Some(point) = self.pen_press(pos, r, strip_end) {
                // A click adds a vertex; pressing on a
                // vertex of this session picks it; dragging moves it.
                self.navigation = Some(input::Navigation {
                    kind: input::GestureKind::PenDrag { point },
                    start: pos,
                    last: pos,
                    modifiers,
                    button: PointerButton::Primary,
                });
            }
            return true;
        }
        // Drop Action (DA-4): a press on an item in Item mode
        // with no tool may become a drop; it waits for release.
        if self.drop_press(pos, r, modifiers) {
            ui.ctx().request_repaint();
            return true;
        }
        false
    }
}
