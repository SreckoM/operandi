//! LWS transform envelopes. The shape on a key describes the span that
//! ends there. Layout 2025 recalculates cached TCB handles from tension,
//! continuity and bias. Operandi edits a slope in units per second.
use super::{Entry, Lines};
use crate::Result;
use crate::anim_curve::{Behavior, Curve, Key, Slope};
use crate::time_tick::Tick;
use std::collections::BTreeSet;

mod spans;

const BAD: &str = "Invalid LightWave motion envelope";

// Generated top-level LWSC 8 envelopes with a single space before
// count, Key and Behaviors gave zero positions on both LF and CRLF.
// Keep the numbers inspectable on import. Never patch this layout.
pub(super) fn one_space(line: &str) -> bool {
    line.strip_prefix(' ')
        .is_some_and(|rest| rest.starts_with(|c: char| !c.is_whitespace()))
}

pub(super) const INDENT: &str =
    "Layout may ignore one-space envelope indentation. Check the motion in a new two-space export";

pub(super) fn finite(s: &str) -> Result<f64> {
    s.parse::<f64>()
        .ok()
        .filter(|v| v.is_finite())
        .ok_or_else(|| BAD.into())
}

fn behavior(s: Option<&str>) -> Result<Behavior> {
    match s {
        Some("0") => Ok(Behavior::Reset),
        Some("1") => Ok(Behavior::Constant),
        Some("2") => Ok(Behavior::Repeat),
        Some("3") => Ok(Behavior::Oscillate),
        Some("4") => Ok(Behavior::OffsetRepeat),
        Some("5") => Ok(Behavior::Linear),
        _ => Err("Unknown LightWave envelope behavior".into()),
    }
}

pub(super) fn behavior_code(value: Behavior) -> Option<u8> {
    Some(match value {
        Behavior::Reset => 0,
        Behavior::Constant => 1,
        Behavior::Repeat => 2,
        Behavior::Oscillate => 3,
        Behavior::OffsetRepeat => 4,
        Behavior::Linear => 5,
        _ => return None,
    })
}

/// A curve whose span and extrapolation semantics can be written directly.
/// Linear extrapolation must still use the same derivative at either end.
pub(super) fn simple(curve: &Curve) -> bool {
    if curve.cycle
        || curve.keys.is_empty()
        || behavior_code(curve.pre).is_none()
        || behavior_code(curve.post).is_none()
    {
        return false;
    }
    let last = curve.keys.len() - 1;
    for (i, pair) in curve.keys.windows(2).enumerate() {
        let held = curve.stepped || pair[1].slope_in == Slope::Stepped;
        if held {
            if (i == 0 && curve.pre == Behavior::Linear && curve.slope(0, false) != 0.)
                || (i + 1 == last
                    && curve.post == Behavior::Linear
                    && curve.slope(last, true) != 0.)
            {
                return false;
            }
        } else if pair[0].slope_out != Slope::Linear || pair[1].slope_in != Slope::Linear {
            return false;
        }
    }
    curve
        .keys
        .iter()
        .all(|k| Tick::from_seconds(k.time.seconds()) == k.time)
}

/// Shared by ordinary interchange and the selected-transform sibling writer.
/// Keep the sibling's indentation and line endings when replacing controls.
pub(super) fn body(
    curve: &Curve,
    indent: &str,
    end: &str,
    convert: impl Fn(f64) -> f64,
) -> Option<String> {
    if !simple(curve) {
        return None;
    }
    let mut body = format!("{indent}{}{end}", curve.keys.len());
    for (i, key) in curve.keys.iter().enumerate() {
        let flat_head = i == 0
            && curve.pre == Behavior::Linear
            && curve
                .keys
                .get(1)
                .is_some_and(|k| curve.stepped || k.slope_in == Slope::Stepped)
            && !curve.layout_boundary.is_some_and(|b| b.linear_into_step);
        let shape = if flat_head || i > 0 && (curve.stepped || key.slope_in == Slope::Stepped) {
            4
        } else {
            3
        };
        let v = convert(key.value);
        if !v.is_finite() {
            return None;
        }
        let t = key.time.seconds();
        body.push_str(&format!("{indent}Key {v} {t} {shape} 0 0 0 0 0 0{end}"));
    }
    let (pre, post) = (behavior_code(curve.pre)?, behavior_code(curve.post)?);
    body.push_str(&format!("{indent}Behaviors {pre} {post}{end}"));
    Some(body)
}

struct Sample {
    key: Key,
    shape: u32,
    handles: spans::Handles,
}

fn layout_boundaries(curve: &mut Curve, samples: &[Sample], notes: &mut BTreeSet<String>) {
    use crate::anim_curve::LayoutBoundary;
    if samples.len() < 2 {
        if let [single] = samples
            && [curve.pre, curve.post].contains(&Behavior::Reset)
        {
            if single.shape == 3 {
                // The SDK holds one linear key even with Reset on both sides.
                curve.pre = Behavior::Constant;
                curve.post = Behavior::Constant;
                notes.insert("Layout holds a single linear key across Reset. The source retains the behavior rows".into());
            } else {
                notes.insert(
                    "Unverified single-key Reset. Check the motion outside the key in Layout"
                        .into(),
                );
            }
        }
        return;
    }
    let linear_into_step =
        curve.pre == Behavior::Linear && samples[0].shape == 3 && samples[1].shape == 4;
    if linear_into_step
        || curve.pre == Behavior::Repeat
        || matches!(curve.post, Behavior::Repeat | Behavior::Reset)
    {
        curve.layout_boundary = Some(LayoutBoundary {
            reset_value: 0.,
            linear_into_step,
        });
    }
}

fn sample(rest: &str, version: u32) -> Result<Sample> {
    let mut parts = rest.split_whitespace();
    let value = finite(parts.next().ok_or(BAD)?)?;
    let seconds = finite(parts.next().ok_or(BAD)?)?;
    let time = Tick::from_seconds(seconds);
    if matches!(time.0, i64::MIN | i64::MAX) {
        return Err("LightWave key time is out of range".into());
    }
    let shape = parts.next().ok_or(BAD)?.parse().map_err(|_| BAD)?;
    let params = parts.map(finite).collect::<Result<Vec<_>>>()?;
    let handles = spans::Handles::decode(version, shape, &params);
    Ok(Sample {
        key: Key::new(time, value),
        shape,
        handles,
    })
}

pub(super) fn envelope(
    l: &mut Lines<'_>,
    version: u32,
    notes: &mut BTreeSet<String>,
) -> Result<Curve> {
    let mut head = l.nonempty().ok_or(BAD)?.split_whitespace();
    if head.next() != Some("{")
        || head.next() != Some("Envelope")
        || (version == 8 && head.next().is_some())
    {
        return Err(BAD.into());
    }
    let top_level = version == 8 && l.lines[l.at - 1].starts_with('{');
    let count: usize = l.nonempty().ok_or(BAD)?.parse().map_err(|_| BAD)?;
    let mut single = top_level && one_space(l.lines[l.at - 1]);
    let mut curve = Curve::default();
    let mut samples = Vec::new();
    let mut seen_behaviors = false;
    loop {
        let line = l.nonempty().ok_or(BAD)?;
        let (word, rest) = super::split(line);
        if top_level && matches!(word, "Key" | "Behaviors") {
            single |= one_space(l.lines[l.at - 1]);
        }
        match word {
            "Key" if !seen_behaviors => samples.push(sample(rest, version)?),
            "Behaviors" if !seen_behaviors => {
                seen_behaviors = true;
                let mut parts = rest.split_whitespace();
                curve.pre = behavior(parts.next())?;
                curve.post = behavior(parts.next())?;
                if parts.next().is_some() {
                    return Err(BAD.into());
                }
            }
            "}" if rest.is_empty() => break,
            "Plugin" | "{" => l.skip(word, notes)?,
            _ => return Err(BAD.into()),
        }
    }
    if samples.len() != count {
        return Err("LightWave envelope key count does not match its data".into());
    }
    if single {
        notes.insert(INDENT.into());
    }
    if version == 8 {
        layout_boundaries(&mut curve, &samples, notes);
    }
    spans::convert(&mut samples, notes)?;
    curve.keys = samples.into_iter().map(|s| s.key).collect();
    Ok(curve)
}

pub(super) fn animated(curve: &Curve) -> bool {
    curve.keys.len() > 1
        || (curve.keys.len() == 1 && [curve.pre, curve.post].contains(&Behavior::Reset))
}

pub(super) fn read(
    e: &mut Entry,
    l: &mut Lines<'_>,
    version: u32,
    notes: &mut BTreeSet<String>,
) -> Result<()> {
    if version < 3 {
        return legacy(e, l, notes);
    }
    l.skip_empty();
    let Some(("NumChannels", count)) = l.peek().map(super::split) else {
        if version == 8 {
            return Err("Missing Layout motion channel count".into());
        }
        return Ok(());
    };
    let count = count.parse::<usize>().map_err(|_| BAD)?;
    l.next();
    let mut seen = BTreeSet::new();
    for _ in 0..count {
        l.skip_empty();
        let Some(("Channel", index)) = l.peek().map(super::split) else {
            // Version 3 exporters may omit constant channels.
            if version == 8 {
                return Err("Incomplete Layout motion block".into());
            }
            break;
        };
        let index = index.parse::<usize>().map_err(|_| BAD)?;
        if !seen.insert(index) {
            return Err("Duplicate LightWave motion channel".into());
        }
        l.next();
        l.skip_empty();
        let first = l.at;
        let curve = envelope(l, version, notes)?;
        e.slots.envelopes.insert(index, first..l.at);
        let Some(channel) = e.channels.get_mut(index) else {
            notes.insert(format!(
                "Motion channel {index} kept only in the source shot"
            ));
            continue;
        };
        if let Some(key) = curve.keys.first() {
            *channel = Some(key.value);
        }
        if animated(&curve) {
            e.curves.insert(index, curve);
        }
    }
    Ok(())
}

fn legacy(e: &mut Entry, l: &mut Lines<'_>, notes: &mut BTreeSet<String>) -> Result<()> {
    // Pre-v3: channel count, key count, then values and spline data per key.
    let _count: usize = l.nonempty().ok_or(BAD)?.parse().map_err(|_| BAD)?;
    let keys: usize = l.nonempty().ok_or(BAD)?.parse().map_err(|_| BAD)?;
    for i in 0..keys {
        let values = l.nonempty().ok_or(BAD)?;
        l.nonempty().ok_or(BAD)?;
        if i == 0 {
            for (c, token) in values.split_whitespace().take(9).enumerate() {
                let value = finite(token)?;
                e.channels[c] = Some(if (3..6).contains(&c) {
                    value.to_radians()
                } else {
                    value
                });
            }
        }
    }
    if keys > 1 {
        notes.insert("Pre-v3 animation left at the first key".into());
    }
    Ok(())
}
