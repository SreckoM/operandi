//! Setup's Position and Rotation dialogs (CP-43, UIC-80..99).
use super::set_position_dialog::PositionDialog;
use crate::*;
#[derive(Clone, Copy)]
enum Part {
    Position,
    Rotation,
}

const POSITION: &str = "operandi.transform.setPosition";
const ROTATION: &str = "operandi.transform.setRotation";

pub(crate) struct FrameDialog {
    part: Part,
    form: form::Dialog,
}

impl Operandi {
    // UIC-160/164: dialogs, menus and scripts dispatch the same parsed edit.
    pub(crate) fn run_frame_edit_line(&mut self, line: &str) {
        match operandi_core::command_line::command_for_line(&mut self.editor, line) {
            Some(Ok(Some(command))) => self.run(command),
            Some(Err(error)) => {
                self.status = error.clone();
                self.last_failure = Some(error);
            }
            _ => {}
        }
    }

    pub(crate) fn item_frame_mode_buttons(&mut self, ui: &mut Ui) {
        for (mode, label) in [(Mode::Center, "Center"), (Mode::Pivot, "Pivot")] {
            // UIC-22..24: text-only mode buttons with a lit active state.
            // UIC-04/06: the effective binding and the mode's help topic.
            let selected = self.editor.scene.selection.mode == mode;
            let response = ui
                .selectable_label(selected, format!("{label}{}", self.shortcut(label)))
                .on_hover_text(format!("{label} selection mode{}", self.shortcut(label)));
            self.help_region(response.rect, label);
            if response.clicked() {
                self.click_item_frame_mode(mode, label);
            }
        }
    }

    /// A click on Center or Pivot. Like Vertices, Edges and Polygons
    /// (`run_button_action`), a second click on the lit button turns the
    /// mode off and goes back to Items (#960).
    pub(crate) fn click_item_frame_mode(&mut self, mode: Mode, label: &str) {
        if self.editor.scene.selection.mode == mode {
            self.run(Command::Mode(Mode::Item));
        } else {
            self.execute_from(operandi_core::command_record::Source::Button, label);
        }
    }

    pub(crate) fn set_frame_command(&mut self, rotate: bool, line: &str, rest: &str) {
        let part = if rotate {
            Part::Rotation
        } else {
            Part::Position
        };
        if !rest.trim().is_empty() {
            self.run_frame_edit_line(line);
            return;
        }
        if self.has_modal() {
            return;
        }
        if !self.editor.scene.selection.mode.is_item_selection()
            || self.editor.scene.active().is_none()
        {
            self.status = "Select an item in Item, Center or Pivot mode".into();
            self.last_failure = Some(self.status.clone());
            return;
        }
        use form::{Row, Unit};
        let (title, unit) = match part {
            Part::Position => ("Position", Unit::Distance),
            Part::Rotation => ("Rotation", Unit::Angle),
        };
        let mode = Row::segments("mode", "Mode", &["Local", "World"], 0)
            .tip("Local offsets the current placement. World sets an absolute value.");
        self.set_position = Some(PositionDialog::Frame(FrameDialog {
            part,
            form: self
                .form_dialog(
                    title,
                    vec![
                        mode,
                        Row::number("x", "X", unit, 0.),
                        Row::number("y", "Y", unit, 0.),
                        Row::number("z", "Z", unit, 0.),
                    ],
                )
                .focus("x"),
        }));
    }

    pub(crate) fn show_frame_dialog(&mut self, ctx: &Context, mut dialog: FrameDialog) {
        match self.show_form(ctx, &mut dialog.form) {
            form::Outcome::Cancel => {}
            form::Outcome::Ok => {
                let (name, factor) = match dialog.part {
                    Part::Position => (POSITION, 1.),
                    Part::Rotation => (ROTATION, 1f64.to_radians()),
                };
                let v = &dialog.form.values;
                let mode = if v.choice("mode") == 0 {
                    "local"
                } else {
                    "world"
                };
                let [x, y, z] = ["x", "y", "z"].map(|axis| v.number(axis) * factor);
                let line = format!("{name} mode:{mode} x:{x} y:{y} z:{z}");
                match self.execute_dialog_line(&line) {
                    Ok(()) => self.remember_form(&dialog.form),
                    Err(error) => {
                        dialog.form.error = Some(error);
                        self.set_position = Some(PositionDialog::Frame(dialog));
                    }
                }
            }
            _ => self.set_position = Some(PositionDialog::Frame(dialog)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_click_on_center_or_pivot_goes_back_to_items() {
        for (mode, label) in [(Mode::Center, "Center"), (Mode::Pivot, "Pivot")] {
            let mut a = Operandi::empty();
            a.click_item_frame_mode(mode, label);
            assert_eq!(a.editor.scene.selection.mode, mode, "{}", a.status);
            a.click_item_frame_mode(mode, label);
            assert_eq!(a.editor.scene.selection.mode, Mode::Item, "{label}");
        }
    }

    #[test]
    fn center_and_pivot_switch_straight_to_each_other() {
        let mut a = Operandi::empty();
        a.click_item_frame_mode(Mode::Center, "Center");
        a.click_item_frame_mode(Mode::Pivot, "Pivot");
        assert_eq!(a.editor.scene.selection.mode, Mode::Pivot, "{}", a.status);
    }
}
