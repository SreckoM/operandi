//! Percent snapping on drags (Jason 2026-12-14, from a tester video;
//! approved departure, see docs/SPECIFICATION_QUESTIONS.md "PF-12"): a
//! percentage dragged with Ctrl held lands on whole percents (fine), with
//! Shift on tens (coarse). Distances and other values keep their own
//! modifiers (Ctrl slow on hauls, Shift fast and Alt slow on field
//! scrubs).

/// Ctrl: fine steps, in percent.
pub(crate) const FINE_PERCENT_STEP: f64 = 1.;
/// Shift: coarse steps, in percent.
pub(crate) const COARSE_PERCENT_STEP: f64 = 10.;

/// The step a percent drag snaps to with Ctrl (`fine`) or Shift
/// (`coarse`) held, or `None` with neither. Ctrl wins when both are held.
pub(crate) fn step(fine: bool, coarse: bool) -> Option<f64> {
    if fine {
        Some(FINE_PERCENT_STEP)
    } else if coarse {
        Some(COARSE_PERCENT_STEP)
    } else {
        None
    }
}

/// `value` (in percent) on the nearest multiple of `step`.
pub(crate) fn snap(value: f64, step: f64) -> f64 {
    (value / step).round() * step
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ctrl_snaps_to_whole_percents_and_shift_to_tens() {
        assert_eq!(step(true, false), Some(1.));
        assert_eq!(step(false, true), Some(10.));
        assert_eq!(step(true, true), Some(1.));
        assert_eq!(step(false, false), None);
        assert_eq!(snap(37.4, 1.), 37.);
        assert_eq!(snap(37.6, 1.), 38.);
        assert_eq!(snap(37.4, 10.), 40.);
        assert_eq!(snap(-14., 10.), -10.);
    }
}
