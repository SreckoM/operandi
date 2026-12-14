//! The mode bar's nested Center / Pivot button (Jason, 2026-12-14): one
//! square icon button to the right of the Materials control, built the
//! same way. It shows Center or Pivot, whichever was used last; a quick
//! click turns that mode on (or, while it is on, back to Items, #960). The
//! UIC-25 corner triangle, a right-click, press-and-hold or the narrow ▾
//! button beside it opens the list with both, each with its icon and key.
use crate::*;

/// The two item-frame modes the button holds, in list order.
const MODES: [(Mode, &str, icons::Icon); 2] = [
    (Mode::Center, "Center", icons::Icon::CenterMode),
    (Mode::Pivot, "Pivot", icons::Icon::PivotMode),
];

/// The icon button's size: as tall as the Vertices / Edges / Polygons
/// buttons and square, like the Materials button.
const BUTTON_SIZE: f32 = 22.;
/// The icon drawn inside it.
const ICON_SIZE: f32 = 20.;
/// The narrow ▾ button's width (the Materials control's).
const ARROW_WIDTH: f32 = 11.;
/// UIC-25 press-and-hold: the toolkit's longest click (egui's default
/// `max_click_duration`), as the Materials button holds, so the release
/// that follows is never a click.
const HOLD_SECS: f64 = 0.8;

/// Where the mode last picked from the list is kept, so the button keeps
/// showing it after going back to Items.
fn face_id() -> Id {
    Id::new("center-pivot-face")
}

/// The mode the button shows: the current one if it is Center or Pivot,
/// otherwise the one used last (Center at first).
pub(crate) fn face(current: Mode, remembered: Option<Mode>) -> Mode {
    match current {
        Mode::Center | Mode::Pivot => current,
        _ => remembered.unwrap_or(Mode::Center),
    }
}

fn entry(mode: Mode) -> (Mode, &'static str, icons::Icon) {
    MODES
        .into_iter()
        .find(|(m, ..)| *m == mode)
        .unwrap_or(MODES[0])
}

impl Operandi {
    /// The nested Center / Pivot button and its ▾ list (UIC-25).
    pub(crate) fn center_pivot_button(&mut self, ui: &mut Ui) {
        let current = self.editor.scene.selection.mode;
        let remembered = ui.data(|d| d.get_temp::<Mode>(face_id()));
        let (mode, label, icon) = entry(face(current, remembered));
        let active = current == mode;
        let (button, arrow) = ui
            .scope(|ui| {
                // No gap before the ▾ so the two read as one control.
                ui.spacing_mut().item_spacing.x = 0.;
                let button = self.center_pivot_face(ui, icon, label, active);
                (button, self.center_pivot_arrow(ui))
            })
            .inner;
        self.help_region(button.rect, label);
        let held = hold_opens(ui, &button);
        let open = if arrow.clicked() {
            Some(egui::SetOpenCommand::Toggle)
        } else if button.secondary_clicked() || held {
            Some(egui::SetOpenCommand::Bool(true))
        } else {
            None
        };
        if button.clicked() {
            self.click_item_frame_mode(mode, label);
        }
        let shortcut = self.shortcut(label);
        // UIC-04: name, shortcut and usage.
        button.on_hover_text(format!(
            "{label} selection mode{shortcut}\nClick again to go back to Items.\n\
             Right-click or ▾: choose Center or Pivot."
        ));
        let anchor = arrow
            .rect
            .union(arrow.rect.translate(vec2(-BUTTON_SIZE, 0.)));
        let arrow = arrow.on_hover_text("Center or Pivot");
        let chosen = egui::Popup::menu(&arrow)
            .id(Id::new("center-pivot-popup"))
            .anchor(anchor)
            .open_memory(open)
            .show(|ui| {
                self.menu_owned_input = true;
                let chosen = self.center_pivot_list(ui, current);
                if chosen.is_some() {
                    ui.close();
                }
                chosen
            })
            .and_then(|r| r.inner);
        if let Some(picked) = chosen {
            self.pick_center_pivot(ui.ctx(), picked);
        }
    }

    /// The square face: the shown mode's icon, lit while it is on, with
    /// the UIC-25 corner triangle.
    fn center_pivot_face(
        &mut self,
        ui: &mut Ui,
        icon: icons::Icon,
        label: &str,
        active: bool,
    ) -> Response {
        let (rect, button) = ui.allocate_exact_size(vec2(BUTTON_SIZE, BUTTON_SIZE), Sense::click());
        // UIC-01 / UIC-23: lit in the accent while the mode is on.
        ui.painter()
            .rect_filled(rect, 2., theme::chrome::button_fill(&button, active));
        icons::paint(
            ui,
            Rect::from_center_size(rect.center(), vec2(ICON_SIZE, ICON_SIZE)),
            icon,
        );
        let c = rect.right_bottom() - vec2(2., 2.);
        ui.painter().add(Shape::convex_polygon(
            vec![c, c - vec2(0., 4.), c - vec2(4., 0.)],
            theme::text(),
            Stroke::NONE,
        ));
        let label = label.to_owned();
        button.widget_info(|| {
            WidgetInfo::selected(WidgetType::SelectableLabel, true, active, &label)
        });
        button
    }

    /// The narrow ▾ button that opens the list.
    fn center_pivot_arrow(&mut self, ui: &mut Ui) -> Response {
        let (rect, arrow) = ui.allocate_exact_size(vec2(ARROW_WIDTH, BUTTON_SIZE), Sense::click());
        ui.painter()
            .rect_filled(rect, 2., theme::chrome::button_fill(&arrow, false));
        let c = rect.center();
        ui.painter().add(Shape::convex_polygon(
            vec![c + vec2(-3., -1.5), c + vec2(3., -1.5), c + vec2(0., 2.5)],
            theme::text(),
            Stroke::NONE,
        ));
        arrow.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, "Center or Pivot"));
        arrow
    }

    /// Center and Pivot, each with its icon and key; the current mode is
    /// lit. Returns the one picked this frame.
    fn center_pivot_list(&self, ui: &mut Ui, current: Mode) -> Option<Mode> {
        let mut chosen = None;
        for (mode, label, icon) in MODES {
            let text = format!("{label}{}", self.shortcut(label));
            let button = icons::button(ui, icon, &text).selected(current == mode);
            if ui.add(button).clicked() {
                chosen = Some(mode);
            }
        }
        chosen
    }

    /// A pick from the list: that mode goes on (a pick of the mode already
    /// on leaves it on) and becomes the button's face.
    pub(crate) fn pick_center_pivot(&mut self, ctx: &Context, mode: Mode) {
        ctx.data_mut(|d| d.insert_temp(face_id(), mode));
        if self.editor.scene.selection.mode != mode {
            let (_, label, _) = entry(mode);
            self.click_item_frame_mode(mode, label);
        }
    }
}

/// UIC-25: true once the face has been pressed and held long enough to
/// open the list; keeps the frames coming until then.
fn hold_opens(ui: &Ui, button: &Response) -> bool {
    let pressed_for = ui.input(|i| i.pointer.press_start_time().map(|t| i.time - t));
    let holding = button.is_pointer_button_down_on() && button.contains_pointer();
    let held = holding && pressed_for.is_some_and(|t| t > HOLD_SECS);
    if holding && !held {
        let left = HOLD_SECS - pressed_for.unwrap_or(0.) + 0.01;
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_secs_f64(left.max(0.01)));
    }
    held
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_face_follows_the_mode_then_remembers_the_last_pick() {
        assert_eq!(face(Mode::Item, None), Mode::Center);
        assert_eq!(face(Mode::Pivot, None), Mode::Pivot);
        assert_eq!(face(Mode::Polygon, Some(Mode::Pivot)), Mode::Pivot);
        assert_eq!(face(Mode::Center, Some(Mode::Pivot)), Mode::Center);
    }

    #[test]
    fn picking_from_the_list_turns_the_mode_on_and_keeps_it_on() {
        let mut a = Operandi::empty();
        let ctx = Context::default();
        a.pick_center_pivot(&ctx, Mode::Pivot);
        assert_eq!(a.editor.scene.selection.mode, Mode::Pivot, "{}", a.status);
        assert_eq!(
            ctx.data(|d| d.get_temp::<Mode>(face_id())),
            Some(Mode::Pivot)
        );
        // Picking the mode that is already on never turns it off.
        a.pick_center_pivot(&ctx, Mode::Pivot);
        assert_eq!(a.editor.scene.selection.mode, Mode::Pivot);
        a.pick_center_pivot(&ctx, Mode::Center);
        assert_eq!(a.editor.scene.selection.mode, Mode::Center);
    }

    #[test]
    fn both_modes_have_rendered_icons() {
        for (_, _, icon) in MODES {
            assert!(
                icons::Icon::RENDERED_ONLY.iter().any(|(i, _)| *i == icon),
                "{icon:?}"
            );
        }
    }
}
