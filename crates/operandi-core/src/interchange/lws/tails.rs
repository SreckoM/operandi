//! The measured 24 and 30 fps Layout linear behavior uses a short secant.
//! Keep native interior handles exact by placing a support key a single
//! tick outside each affected end. No representable time lies between it
//! and the authored key. The original shot never gets those extra rows.
use super::Parsed;
use crate::Result;
use crate::anim_curve::{Behavior, Curve, Key, Slope};
use crate::time_tick::Tick;

const INTERVAL: f64 = 1. / 1800.;
const CHANGED: &str = "A Layout linear boundary changed. Keep its support keys intact";
const APPROX: &str = "Layout linear extrapolation uses the native endpoint slope where the measured boundary treatment is unavailable";

#[derive(Clone, Copy, Debug)]
pub(super) struct Edges {
    before: bool,
    after: bool,
}

fn cubic(controls: [f64; 3], u: f64) -> f64 {
    let [one, two, end] = controls;
    let v = 1. - u;
    u * (3. * v * v * one + 3. * u * v * two + u * u * end)
}

fn slope(keys: &[Key], before: bool) -> Option<f64> {
    let i = if before { 0 } else { keys.len() - 2 };
    let (a, b) = (&keys[i], &keys[i + 1]);
    let span = (b.time - a.time).seconds();
    if span <= INTERVAL || a.slope_out != Slope::Manual || b.slope_in != Slope::Manual {
        return None;
    }
    let (start, end, out, incoming, w0, w1, sign) = if before {
        (
            a,
            b,
            a.manual_out,
            b.manual_in,
            a.weight_out,
            b.weight_in,
            1.,
        )
    } else {
        (
            b,
            a,
            b.manual_in,
            a.manual_out,
            b.weight_in,
            a.weight_out,
            -1.,
        )
    };
    let dt0 = span * w0 / 3.;
    let dt1 = span * w1 / 3.;
    let solver = b.bezier_time_in;
    let u = if w0 == 1. && w1 == 1. && solver == crate::anim_curve::BezierTime::Precise {
        INTERVAL / span
    } else {
        solver.parameter(w0, w1, span, INTERVAL / span)
    };
    let diff = sign * (end.value - start.value);
    Some(cubic([out * dt0, diff - incoming * dt1, diff], u) / INTERVAL)
}

fn support(anchor: &Key, before: bool, slope: f64) -> Result<Key> {
    let dt = Tick(if before { -1 } else { 1 });
    let value = anchor.value + slope * dt.seconds();
    let time = anchor.time + dt;
    if !slope.is_finite() || !value.is_finite() || matches!(time.0, i64::MIN | i64::MAX) {
        return Err("Layout linear extrapolation exceeds the native range".into());
    }
    let mut edge = Key::new(time, value);
    edge.slope_in = Slope::Manual;
    edge.slope_out = Slope::Manual;
    edge.manual_in = slope;
    edge.manual_out = slope;
    Ok(edge)
}

impl Edges {
    // Shifting a curve adds the offset after constructing its support.
    // Reimport adds it before. A one-ulp difference in this helper key can
    // inflate the adjacent auto slope across one tick, which has no interior
    // sample time. Align only that value on the temporary comparison copy.
    pub(super) fn align_roundoff(self, actual: &Curve, wanted: &mut Curve) {
        if actual.keys.len() != wanted.keys.len() || actual.keys.len() < 2 {
            return;
        }
        let align = |a: &Key, b: &mut Key| {
            if a.value.to_bits().abs_diff(b.value.to_bits()) == 1
                && (a.value - b.value).abs() <= 1e-12
            {
                let mut same = a.clone();
                same.value = b.value;
                if same == *b {
                    b.value = a.value;
                }
            }
        };
        if self.before {
            align(&actual.keys[0], &mut wanted.keys[0]);
        }
        if self.after {
            let last = actual.keys.len() - 1;
            align(&actual.keys[last], &mut wanted.keys[last]);
        }
    }

    fn needed(curve: &Curve) -> Option<Self> {
        let keys = &curve.keys;
        if keys.len() < 2 {
            return None;
        }
        let before = curve.pre == Behavior::Linear && keys[0].slope_out == Slope::Manual;
        let after = curve.post == Behavior::Linear && keys.last()?.slope_in == Slope::Manual;
        (before || after).then_some(Self { before, after })
    }

    fn add(self, curve: &mut Curve) -> Result<bool> {
        // An added tick would change the period of a looping opposite end.
        if [curve.pre, curve.post].iter().any(|behavior| {
            !matches!(
                behavior,
                Behavior::Constant | Behavior::Linear | Behavior::Reset
            )
        }) {
            return Ok(false);
        }
        let left = slope(&curve.keys, true);
        let right = slope(&curve.keys, false);
        if self.before && left.is_none() || self.after && right.is_none() {
            return Ok(false);
        }
        if self.before {
            curve
                .keys
                .insert(0, support(&curve.keys[0], true, left.ok_or(CHANGED)?)?);
        }
        if self.after {
            let last = curve.keys.last().ok_or(CHANGED)?;
            curve
                .keys
                .push(support(last, false, right.ok_or(CHANGED)?)?);
        }
        let start = curve.keys[0].time.0;
        let end = curve.keys.last().ok_or(CHANGED)?.time.0;
        if end.checked_sub(start).is_none() {
            return Err("Layout linear boundary exceeds the native time span".into());
        }
        Ok(true)
    }

    // Copy staging also reimports and verifies the entire edited curve,
    // including the reconstructed boundary values, weights and slopes.
    pub(super) fn remove(self, curve: &mut Curve) -> Result<()> {
        let n = curve.keys.len();
        if n < 2 + usize::from(self.before) + usize::from(self.after) {
            return Err(CHANGED.into());
        }
        if self.after {
            if curve.post != Behavior::Linear
                || curve.keys[n - 1].time - curve.keys[n - 2].time != Tick(1)
            {
                return Err(CHANGED.into());
            }
            curve.keys.pop();
        }
        if self.before {
            if curve.pre != Behavior::Linear || curve.keys[1].time - curve.keys[0].time != Tick(1) {
                return Err(CHANGED.into());
            }
            curve.keys.remove(0);
        }
        Ok(())
    }
}

fn install_curve(
    curve: &mut Curve,
    fps: Option<f64>,
    notes: &mut std::collections::BTreeSet<String>,
) -> Result<Option<Edges>> {
    let Some(edges) = Edges::needed(curve) else {
        return Ok(None);
    };
    if !matches!(fps, Some(24. | 30.)) || !edges.add(curve)? {
        notes.insert(APPROX.into());
        return Ok(None);
    }
    notes.insert("Linear extrapolation uses a support key one tick beyond each affected endpoint. Keep those keys for scene copies".into());
    Ok(Some(edges))
}

pub(super) fn install(shot: &mut Parsed) -> Result<()> {
    for entry in &mut shot.entries {
        for (&src, curve) in &mut entry.curves {
            if let Some(edges) = install_curve(curve, shot.fps, &mut shot.more)? {
                entry.slots.tails.insert(src, edges);
            }
        }
        if let Some((_, curve)) = entry.morph.as_mut().and_then(|m| m.envelope.as_mut()) {
            entry.slots.morph_edges = install_curve(curve, shot.fps, &mut shot.more)?;
        }
    }
    Ok(())
}
