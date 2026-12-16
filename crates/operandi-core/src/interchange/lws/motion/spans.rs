//! Convert controls for each span separately. A key's left and right
//! handles can use different span lengths and interpolation modes.
use super::{BAD, Sample};
use crate::Result;
use crate::anim_curve::{BezierTime, Slope};
use std::collections::BTreeSet;

// Layout's measured missing-neighbour interval also sets the tangent
// delta when a weighted key starts an ordinary cubic.
const LAYOUT_INTERVAL: f64 = 1. / 3600.;

#[derive(Clone, Copy)]
pub(super) enum Handles {
    Deltas([f64; 2]),
    Tcb([f64; 3]),
    LayoutTcb([f64; 3], f64),
    LayoutTangents([f64; 2]),
    LayoutSimple(f64),
    Bezier([f64; 4], BezierTime),
    Unknown,
}

impl Handles {
    pub(super) fn decode(version: u32, shape: u32, params: &[f64]) -> Self {
        if params.len() > 6 {
            return Self::Unknown;
        }
        match (shape, params) {
            // Layout 2025.0.5 recalculated the two cached deltas when a
            // generated shot was opened and saved with unchanged key data.
            (0, [t, c, b, _, out, 0.]) if version == 8 => Self::LayoutTcb([*t, *c, *b], *out),
            (0, [_, _, _, left, right, ..]) if version == 8 => Self::Deltas([*left, *right]),
            (0, [t, c, b, ..]) => Self::Tcb([*t, *c, *b]),
            (0, []) => Self::Tcb([0.; 3]),
            // Full Layout shape 1 and 2 keys carry incoming/outgoing
            // controls in slots four and five. A resave normalizes 2 to 1.
            (1 | 2, [_, _, _, left, right, _]) if version == 8 => {
                Self::LayoutTangents([*left, *right])
            }
            // Older Hermite and Bezier shapes carry in/out tangents. Accept
            // only plain controls with no extra nonzero parameters.
            (1 | 2, [left, right, pad @ ..]) if pad.iter().all(|v| *v == 0.) => {
                Self::Deltas([*left, *right])
            }
            (3 | 4, [0., 0., 0., 0., out, 0.]) if version == 8 => Self::LayoutSimple(*out),
            (5, [t0, v0, t1, v1, pad @ ..]) if pad.iter().all(|v| *v == 0.) => {
                let solver = if version == 8 && params.len() == 6 {
                    BezierTime::Layout2025
                } else {
                    BezierTime::Precise
                };
                Self::Bezier([*t0, *v0, *t1, *v1], solver)
            }
            _ => Self::Unknown,
        }
    }
}

struct Handle {
    slope: f64,
    weight: f64,
}

// Full Layout tangents use the elapsed seconds between the two
// neighbours. A missing neighbour contributes 1/3600 s, independently
// observed at 24 and 30 fps. Short legacy keys use the available span.
fn elapsed(samples: &[Sample], index: usize) -> f64 {
    let left = &samples[index.saturating_sub(1)].key;
    let right = &samples[(index + 1).min(samples.len() - 1)].key;
    let span = (right.time - left.time).seconds();
    if matches!(
        samples[index].handles,
        Handles::LayoutTcb(..) | Handles::LayoutTangents(_)
    ) && (index == 0 || index + 1 == samples.len())
    {
        span + LAYOUT_INTERVAL
    } else {
        span
    }
}

// Kochanek-Bartels derivative in value units per second. At an endpoint
// only one adjacent difference contributes.
fn tcb(samples: &[Sample], index: usize, incoming: bool, [t, c, b]: [f64; 3]) -> f64 {
    let key = &samples[index].key;
    let left = &samples[index.saturating_sub(1)].key;
    let right = &samples[(index + 1).min(samples.len() - 1)].key;
    let c = if incoming { -c } else { c };
    let prev = (1. + c) * (1. + b) * (key.value - left.value);
    let next = (1. - c) * (1. - b) * (right.value - key.value);
    (1. - t) * (prev + next) / elapsed(samples, index)
}

// The key ending the span chooses the interpolation. Full LWSC 8 keys
// that lead into a weighted span supply a value delta in slot five.
// The same control beside an ordinary cubic uses the neighbours' times.
fn outgoing(
    samples: &[Sample],
    index: usize,
    span: f64,
    notes: &mut BTreeSet<String>,
) -> Option<Handle> {
    use Handles::*;
    let slope = match (samples[index].handles, samples[index + 1].handles) {
        (
            LayoutTcb(_, delta) | LayoutTangents([_, delta]) | LayoutSimple(delta),
            Bezier(_, BezierTime::Layout2025),
        ) => delta / span,
        (LayoutSimple(_), LayoutTcb(..) | LayoutTangents(_)) => match samples[index].shape {
            3 => tcb(samples, index, false, [0.; 3]),
            4 => 0.,
            _ => return None,
        },
        (Bezier([_, _, t, v], BezierTime::Layout2025), LayoutTcb(..) | LayoutTangents(_)) => {
            // Across this join Layout treats the outgoing control as a
            // point, even though two weighted keys use relative handles.
            // The resulting value delta belongs to the *entire* span.
            let key = &samples[index].key;
            let dt = t - key.time.seconds();
            if !(0.01..=3.).contains(&(3. * t / span)) || dt.abs() < LAYOUT_INTERVAL {
                return None;
            }
            notes.insert("A weighted Bezier key starts an ordinary cubic. Keep its time and value unchanged for scene copies".into());
            (v - key.value) / dt * LAYOUT_INTERVAL / span
        }
        _ => return handle(samples, index, false, span, notes),
    };
    Some(Handle { slope, weight: 1. })
}

fn handle(
    samples: &[Sample],
    index: usize,
    incoming: bool,
    span: f64,
    notes: &mut BTreeSet<String>,
) -> Option<Handle> {
    let sample = &samples[index];
    let slope = match sample.handles {
        Handles::Deltas(deltas) => {
            if sample.shape == 0 {
                notes.insert("Layout TCB spans converted to editable manual slopes. Original TCB parameters remain in the source shot".into());
            } else {
                notes.insert("Hermite and Bezier tangent conversion is provisional. Check the result in Layout".into());
            }
            deltas[usize::from(!incoming)] / span
        }
        Handles::LayoutTangents(deltas) => {
            notes.insert(
                "Layout Hermite and Bezier controls converted to editable manual slopes".into(),
            );
            deltas[usize::from(!incoming)] / elapsed(samples, index)
        }
        Handles::LayoutTcb(params, _) => {
            notes.insert("Layout TCB parameters recalculated as editable manual slopes. The original shot retains its cached controls".into());
            tcb(samples, index, incoming, params)
        }
        Handles::Tcb(params) => {
            notes.insert("Reconstructed TCB handles from tension, continuity and bias. Check the result in Layout".into());
            tcb(samples, index, incoming, params)
        }
        Handles::Bezier([ti, vi, to, vo], _) => {
            let (dt, dv) = if incoming { (-ti, -vi) } else { (to, vo) };
            // The native Bezier weight is the time distance divided by
            // one third of the span. Do not silently clamp or flip handles.
            let weight = 3. * dt / span;
            if !(0.01..=3.).contains(&weight) {
                return None;
            }
            notes.insert(
                "Weighted Bezier handle conversion is provisional. Check the result in Layout"
                    .into(),
            );
            return Some(Handle {
                slope: dv / dt,
                weight,
            });
        }
        Handles::LayoutSimple(_) | Handles::Unknown => return None,
    };
    Some(Handle { slope, weight: 1. })
}

pub(super) fn convert(samples: &mut [Sample], notes: &mut BTreeSet<String>) -> Result<()> {
    if samples.windows(2).any(|s| s[0].key.time >= s[1].key.time) {
        return Err("LightWave keys overlap or are out of order".into());
    }
    if let (Some(first), Some(last)) = (samples.first(), samples.last())
        && last.key.time.0.checked_sub(first.key.time.0).is_none()
    {
        return Err("LightWave key span is out of range".into());
    }
    for i in 1..samples.len() {
        let shape = samples[i].shape;
        let span = (samples[i].key.time - samples[i - 1].key.time).seconds();
        let controls = if matches!(shape, 0..=2 | 5) {
            outgoing(samples, i - 1, span, notes).zip(handle(samples, i, true, span, notes))
        } else {
            None
        };
        let incoming_time = samples[i].handles;
        let (left, right) = samples.split_at_mut(i);
        let (a, b) = (&mut left[i - 1].key, &mut right[0].key);
        if let Some((out, incoming)) = controls {
            if !out.slope.is_finite() || !incoming.slope.is_finite() {
                return Err(BAD.into());
            }
            a.slope_out = Slope::Manual;
            b.slope_in = Slope::Manual;
            a.manual_out = out.slope;
            b.manual_in = incoming.slope;
            a.weight_out = out.weight;
            b.weight_in = incoming.weight;
            if let Handles::Bezier(_, solver) = incoming_time {
                b.bezier_time_in = solver;
            }
        } else if shape == 4 {
            a.slope_out = Slope::Flat;
            b.slope_in = Slope::Stepped;
        } else {
            if shape != 3 {
                notes.insert(format!("Envelope shape {shape} approximated by linear spans. Keep the original shot for its handles"));
            }
            a.slope_out = Slope::Linear;
            b.slope_in = Slope::Linear;
        }
    }
    for sample in samples {
        let k = &mut sample.key;
        k.broken =
            k.slope_in != k.slope_out || k.manual_in != k.manual_out || k.weight_in != k.weight_out;
    }
    Ok(())
}
