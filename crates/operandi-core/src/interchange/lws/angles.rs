//! Layout evaluates its spot channels in radians, limiting the half-cone
//! to pi and the soft edge to the current half-cone. Clipping just the
//! authored keys would pull the ramps away from their measured values.
use super::{Entry, Property};
use crate::anim_curve::{Behavior, Curve, Key, Slope};
use crate::time_tick::Tick;
use std::collections::BTreeSet;
use std::f64::consts::PI;

#[derive(Clone, Copy)]
struct Angle<'a> {
    setup: f64,
    curve: Option<&'a Curve>,
}

impl Angle<'_> {
    fn at(self, time: Tick) -> f64 {
        self.curve.map_or(self.setup, |c| c.value_at(time))
    }

    fn linear(self) -> bool {
        self.curve.is_none_or(|c| {
            c.pre == Behavior::Constant
                && c.post == Behavior::Constant
                && c.keys.windows(2).all(|pair| {
                    pair[0].slope_out == Slope::Linear && pair[1].slope_in == Slope::Linear
                })
        })
    }
}

// Both the upper bound and the limited value can animate. Their union
// partitions the timeline into intervals with at most one crossing each.
fn clipped(value: Angle<'_>, cap: Angle<'_>) -> Result<Option<Curve>, ()> {
    let times: BTreeSet<_> = [value, cap]
        .into_iter()
        .filter_map(|a| a.curve)
        .flat_map(Curve::times)
        .collect();
    let delta = |t| value.at(t) - cap.at(t);
    if !times.iter().any(|&t| delta(t) > 0.) {
        return Ok(None);
    }
    if !value.linear() || !cap.linear() {
        return Err(());
    }
    let mut output = Curve::default();
    let mut add = |time| {
        let mut key = Key::new(time, value.at(time).min(cap.at(time)));
        key.slope_in = Slope::Linear;
        key.slope_out = Slope::Linear;
        output.keys.push(key);
    };
    let mut previous = None;
    for t in times {
        if let Some(start) = previous {
            let (a, b) = (delta(start), delta(t));
            if (a > 0. && b < 0.) || (a < 0. && b > 0.) {
                let span = t.0.checked_sub(start.0).ok_or(())?;
                let cross = start + Tick((span as f64 * (a / (a - b))).round() as i64);
                if cross <= start || cross >= t {
                    return Err(());
                }
                add(cross);
            }
        }
        add(t);
        previous = Some(t);
    }
    Ok(Some(output))
}

pub(super) fn limit(entry: &mut Entry, notes: &mut BTreeSet<String>) {
    for property in [Property::Cone, Property::Edge] {
        let (slot, cap) = if property == Property::Cone {
            (
                &mut entry.cone,
                Angle {
                    setup: PI,
                    curve: None,
                },
            )
        } else {
            let Some(setup) = entry.cone else { continue };
            (
                &mut entry.edge,
                Angle {
                    setup,
                    curve: entry.settings.get(&Property::Cone),
                },
            )
        };
        let Some(setup) = *slot else { continue };
        let value = Angle {
            setup,
            curve: entry.settings.get(&property),
        };
        *slot = Some(setup.min(cap.setup));
        let result = clipped(value, cap);
        if result.as_ref().is_ok_and(Option::is_none) && setup <= cap.setup {
            continue;
        }
        match result {
            Ok(curve) => {
                if let Some(curve) = curve {
                    entry.settings.insert(property, curve);
                }
                notes.insert("Spot angles limited to the Layout cone. Linear ramps keep their crossing times".into());
            }
            Err(()) => {
                entry.settings.remove(&property);
                notes.insert("Unsupported spot angle limit. Using the first value and preserving the source envelope".into());
            }
        }
    }
}
