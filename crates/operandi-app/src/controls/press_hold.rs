//! UIC-25 press-and-hold for pop-up buttons: held long enough, a button
//! opens its list instead of running (the mode bar's Center / Pivot
//! button, the top bar's zone toggles).
use crate::*;

/// UIC-25 press-and-hold: the toolkit's longest click (egui's default
/// `max_click_duration`), as the Materials button holds, so the release
/// that follows is never a click.
const HOLD_SECS: f64 = 0.8;

/// UIC-25: true once `button` has been pressed and held long enough to
/// open the list; keeps the frames coming until then.
pub(crate) fn hold_opens(ui: &Ui, button: &Response) -> bool {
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
