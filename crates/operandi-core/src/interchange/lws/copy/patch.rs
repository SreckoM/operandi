//! Patch only parsed lines in edited motion blocks. Keep raw bytes, even
//! for unknown encodings elsewhere in the shot. A changed envelope with
//! opaque records is refused instead of replacing its contents.
use super::super::motion;
use super::Values;
use crate::Result;
use crate::anim_curve::{BezierTime, Curve, Slope};
use glam::DVec3;
use std::borrow::Cow;
use std::ops::Range;

const UNSUPPORTED: &str = "This Layout envelope has unsupported controls. Keep its original keys";
const INVALID: &str = "Ambiguous Layout envelope. No scene copy written";
// Key keyword, value, time, shape and the six LWSC 8 control fields.
const FULL_KEY_FIELDS: usize = 10;
// Allow double-precision roundoff when pivot offsets are added and removed.
const EPS: f64 = 1e-12;

pub(super) struct Lines<'a> {
    rows: Vec<Cow<'a, [u8]>>,
}

fn number(value: f64) -> Result<String> {
    if !value.is_finite() {
        return Err("Cannot save a non-finite Layout value".into());
    }
    Ok(value.to_string())
}

// Layout 2025.0.5 can resave angles and the fourth linear control field
// one or two units in the last place away. This is for reporting only.
// The complete source revision remains exact through publication.
fn resaved(value: f64) -> f64 {
    // Round away the last two mantissa bits with ties to even. Also
    // bound any difference between matching values by the writer's EPS.
    let bits = value.to_bits();
    let rounded = f64::from_bits((bits + 1 + ((bits >> 2) & 1)) & !3);
    if (value - rounded).abs() <= EPS / 2. {
        rounded
    } else {
        value
    }
}

struct Envelope {
    count: usize,
    keys: Vec<usize>,
    shapes: Vec<u32>,
    behaviors: usize,
}

impl Lines<'_> {
    pub(super) fn new(data: &[u8]) -> Lines<'_> {
        Lines {
            rows: data
                .split_inclusive(|&b| b == b'\n')
                .map(Cow::Borrowed)
                .collect(),
        }
    }

    pub(super) fn finish(self) -> Vec<u8> {
        self.rows.concat()
    }

    fn line(&self, at: usize) -> Result<&str> {
        std::str::from_utf8(self.rows.get(at).ok_or(INVALID)?).map_err(|_| INVALID.into())
    }

    fn replace(&mut self, at: usize, column: usize, value: f64) -> Result<()> {
        let line = self.line(at)?;
        let word = line.split_ascii_whitespace().nth(column).ok_or(INVALID)?;
        let old = motion::finite(word)?;
        if old == value {
            return Ok(());
        }
        let start = word.as_ptr() as usize - line.as_ptr() as usize;
        let mut updated = line.to_owned();
        updated.replace_range(start..start + word.len(), &number(value)?);
        self.rows[at] = Cow::Owned(updated.into_bytes());
        Ok(())
    }

    pub(super) fn require_uniform_shape(&self, span: Range<usize>) -> Result<()> {
        let env = self.envelope(span)?;
        // Mixed weighted joins may use absolute time/value parameters.
        if env.shapes.windows(2).any(|pair| pair[0] != pair[1]) {
            return Err("Mixed bone or morph curve shapes need the original controls".into());
        }
        Ok(())
    }

    // Never mask a plug-in, unknown row or unsupported shape when making
    // the immutable scene fingerprint. Numeric source controls also go into
    // the channel revision, including handles the native curve cannot store.
    pub(super) fn controls(
        &self,
        span: Range<usize>,
        value: &Values,
        animation: &mut Vec<u8>,
    ) -> Result<Vec<u8>> {
        let env = self.envelope(span)?;
        if env.keys.is_empty() || env.shapes.iter().any(|&shape| shape > 5) {
            return Err(UNSUPPORTED.into());
        }
        if let Values::Animated(curve) = value
            && (env.keys.len() != curve.keys.len() || !env.converted(curve))
        {
            return Err(UNSUPPORTED.into());
        }
        let mut data = Vec::new();
        let animated = matches!(value, Values::Animated(_));
        for (index, line) in env.keys.into_iter().chain([env.behaviors]).enumerate() {
            let fields = self.line(line)?.split_ascii_whitespace().skip(1);
            let count = u8::try_from(fields.clone().count()).map_err(|_| UNSUPPORTED)?;
            data.push(count);
            if animated {
                animation.push(count);
            }
            let shape = env.shapes.get(index);
            for (column, field) in fields.enumerate() {
                let v = motion::finite(field)?;
                data.extend(v.to_be_bytes());
                if animated {
                    let may_round =
                        shape.is_some() && column == 0 || shape == Some(&3) && column == 6;
                    let signal = if may_round { resaved(v) } else { v };
                    animation.extend(signal.to_be_bytes());
                }
            }
        }
        Ok(data)
    }

    pub(super) fn morph(&mut self, at: usize, value: f64) -> Result<()> {
        let mut row = self.line(at)?.split_ascii_whitespace();
        if row.next() != Some("MorphAmountValue") || row.count() != 1 {
            return Err("Ambiguous Layout morph strength".into());
        }
        self.replace(at, 1, value)
    }

    pub(super) fn start_morph_curve(&mut self, at: usize, curve: &Curve) -> Result<()> {
        Self::simple_controls(curve)?;
        let row = self.line(at)?;
        let indent = &row[..row.len() - row.trim_start().len()];
        let end = if row.ends_with("\r\n") { "\r\n" } else { "\n" };
        let body = motion::body(curve, &format!("{indent}    "), end, |v| v).ok_or(UNSUPPORTED)?;
        // Preserve the scalar as the setup amount and keep every line
        // outside this control byte-identical, even for CRLF input.
        let data = format!(
            "{indent}{{ MorphAmountEnvelope{end}{indent}  {{ Envelope{end}{body}{indent}  }}{end}{indent}}}{end}{row}"
        );
        self.rows[at] = Cow::Owned(data.into_bytes());
        Ok(())
    }

    pub(super) fn pivot(&mut self, at: usize, pivot: DVec3) -> Result<()> {
        if self.line(at)?.split_ascii_whitespace().count() != 4 {
            return Err("Ambiguous Layout pivot".into());
        }
        for axis in 0..3 {
            self.replace(at, axis + 1, pivot[axis])?;
        }
        Ok(())
    }

    fn envelope(&self, range: Range<usize>) -> Result<Envelope> {
        let mut count = None;
        let mut keys = Vec::new();
        let mut shapes = Vec::new();
        let mut behaviors = None;
        let top_level = self.line(range.start)?.starts_with('{');
        for at in range.start + 1..range.end - 1 {
            let raw = self.line(at)?;
            if top_level && motion::one_space(raw) {
                return Err(motion::INDENT.into());
            }
            let line = raw.trim();
            let mut parts = line.split_ascii_whitespace();
            match parts.next() {
                None => {}
                Some("Key") if behaviors.is_none() => {
                    let shape = parts.nth(2).ok_or(INVALID)?.parse().map_err(|_| INVALID)?;
                    if parts.count() > 6 {
                        return Err(UNSUPPORTED.into());
                    }
                    keys.push(at);
                    shapes.push(shape);
                }
                Some("Behaviors") if behaviors.is_none() && parts.count() == 2 => {
                    behaviors = Some(at);
                }
                _ if count.is_none() && line.parse::<usize>().is_ok() => count = Some(at),
                _ => return Err(UNSUPPORTED.into()),
            }
        }
        Ok(Envelope {
            count: count.ok_or(INVALID)?,
            keys,
            shapes,
            behaviors: behaviors.ok_or(INVALID)?,
        })
    }

    pub(super) fn change(
        &mut self,
        range: Range<usize>,
        before: &Values,
        after: &Values,
    ) -> Result<()> {
        let envelope = self.envelope(range)?;
        if envelope.shapes.iter().any(|s| *s > 5) {
            return Err(UNSUPPORTED.into());
        }
        match (before, after) {
            (Values::Fixed(_), Values::Fixed(v)) if envelope.keys.len() == 1 => {
                self.replace(envelope.keys[0], 1, *v)
            }
            (Values::Animated(old), Values::Animated(new))
                if old.keys.len() == envelope.keys.len() =>
            {
                let simple = envelope.shapes.iter().all(|s| matches!(s, 3 | 4));
                // A linear approximation of a source tangent is not evidence
                // that the original controls can safely be edited.
                let converted = envelope.converted(old);
                if same_controls(old, new) && (simple || converted && shifted(old, new)) {
                    // A full weighted key leading into a regular cubic
                    // uses absolute coordinates for its outgoing control.
                    // Shifting all the keys would change that derivative.
                    for (i, shapes) in envelope.shapes.windows(2).enumerate() {
                        if matches!(shapes, [5, 0..=2])
                            && self
                                .line(envelope.keys[i])?
                                .split_ascii_whitespace()
                                .count()
                                == FULL_KEY_FIELDS
                            && (old.keys[i].time != new.keys[i].time
                                || old.keys[i].value != new.keys[i].value)
                        {
                            return Err(UNSUPPORTED.into());
                        }
                    }
                    return self.patch_controls(&envelope, old, new);
                }
                if !simple {
                    return Err(UNSUPPORTED.into());
                }
                self.rewrite(&envelope, new)
            }
            (Values::Fixed(_), Values::Animated(new))
                if matches!(envelope.shapes.as_slice(), [0 | 3 | 4]) =>
            {
                self.rewrite(&envelope, new)
            }
            _ => Err("Deleting a Layout channel or its last key is unsupported".into()),
        }
    }

    // Leave original span controls, line endings and unchanged numbers
    // byte-for-byte intact, even when moving a whole curve in time.
    fn patch_controls(&mut self, envelope: &Envelope, old: &Curve, new: &Curve) -> Result<()> {
        for ((&line, a), b) in envelope.keys.iter().zip(&old.keys).zip(&new.keys) {
            if a.value != b.value {
                self.replace(line, 1, b.value)?;
            }
            if a.time != b.time {
                self.replace(line, 2, b.time.seconds())?;
            }
        }
        for (column, a, b) in [(1, old.pre, new.pre), (2, old.post, new.post)] {
            if a != b {
                let code = motion::behavior_code(b).ok_or(UNSUPPORTED)?;
                self.replace(envelope.behaviors, column, f64::from(code))?;
            }
        }
        Ok(())
    }

    // When changing the number or shape of keys, rewrite only the known
    // envelope body. Leave the Channel row and braces in place.
    fn simple_controls(curve: &Curve) -> Result<()> {
        if curve.cycle || curve.keys.len() < 2 {
            return Err(UNSUPPORTED.into());
        }
        // A body rewrite emits zeroed linear/step handles. Even a held span
        // can carry edited manual handles or source controls. Never discard
        // those when changing unrelated values or inserting a key.
        if curve.keys.iter().any(|key| {
            key.slope_in == Slope::Manual
                || key.slope_out == Slope::Manual
                || key.manual_in != 0.
                || key.manual_out != 0.
                || key.weight_in != 1.
                || key.weight_out != 1.
                || key.bezier_time_in != BezierTime::Precise
        }) {
            return Err(UNSUPPORTED.into());
        }
        Ok(())
    }

    fn rewrite(&mut self, envelope: &Envelope, curve: &Curve) -> Result<()> {
        Self::simple_controls(curve)?;
        for &at in &envelope.keys {
            for word in self.line(at)?.split_ascii_whitespace().skip(4) {
                if motion::finite(word)? != 0. {
                    return Err(UNSUPPORTED.into());
                }
            }
        }
        let line = self.line(envelope.count)?;
        let indent = &line[..line.len() - line.trim_start().len()];
        let end = if line.ends_with("\r\n") { "\r\n" } else { "\n" };
        let body = motion::body(curve, indent, end, |v| v).ok_or(UNSUPPORTED)?;
        self.rows[envelope.count] = Cow::Owned(body.into_bytes());
        for row in &mut self.rows[envelope.count + 1..=envelope.behaviors] {
            *row = Cow::Borrowed(&[]);
        }
        Ok(())
    }
}

impl Envelope {
    fn converted(&self, curve: &Curve) -> bool {
        self.shapes
            .iter()
            .zip(&curve.keys)
            .skip(1)
            .all(|(shape, key)| matches!(shape, 3 | 4) || key.slope_in == Slope::Manual)
    }
}

fn same_controls(old: &Curve, new: &Curve) -> bool {
    old.keys.len() == new.keys.len()
        && old.stepped == new.stepped
        && !new.cycle
        && old.keys.iter().zip(&new.keys).all(|(a, b)| {
            let mut compare = a.clone();
            compare.value = b.value;
            compare.time = b.time;
            compare == *b
        })
}

fn shifted(old: &Curve, new: &Curve) -> bool {
    let offset = new.keys[0].value - old.keys[0].value;
    // Tick subtraction normally saturates. Use a wider difference so two
    // different large shifts cannot be mistaken for a rigid translation.
    let delta =
        |a: crate::time_tick::Tick, b: crate::time_tick::Tick| i128::from(b.0) - i128::from(a.0);
    let elapsed = delta(old.keys[0].time, new.keys[0].time);
    old.keys.iter().zip(&new.keys).all(|(a, b)| {
        delta(a.time, b.time) == elapsed && ((b.value - a.value) - offset).abs() <= EPS
    })
}

pub(super) fn verify(
    actual: &Values,
    mut wanted: Values,
    support: Option<super::super::tails::Edges>,
) -> Result<()> {
    let error = "The staged Layout keys did not round-trip";
    if let (Some(edges), Values::Animated(a), Values::Animated(b)) = (support, actual, &mut wanted)
    {
        edges.align_roundoff(a, b);
    }
    match (actual, &wanted) {
        (Values::Fixed(a), Values::Fixed(b)) if (a - b).abs() <= EPS => Ok(()),
        (Values::Animated(a), Values::Animated(b))
            if a.keys.len() == b.keys.len() && a.pre == b.pre && a.post == b.post && !b.cycle =>
        {
            if a.layout_boundary.is_some() && a.layout_boundary != b.layout_boundary {
                return Err("This edit changes Layout endpoint timing. Keep the original Repeat, Reset and stepped boundaries".into());
            }
            for (i, (ka, kb)) in a.keys.iter().zip(&b.keys).enumerate() {
                if ka.time != kb.time || (ka.value - kb.value).abs() > EPS {
                    return Err(error.into());
                }
                if i == 0 {
                    continue;
                }
                let held =
                    |curve: &Curve| curve.stepped || curve.keys[i].slope_in == Slope::Stepped;
                if held(a) != held(b) {
                    return Err(error.into());
                }
                if !held(a) {
                    let (a0, a1) = a.segment_slopes(i - 1);
                    let (b0, b1) = b.segment_slopes(i - 1);
                    if (a0 - b0).abs() > EPS
                        || (a1 - b1).abs() > EPS
                        || ka.bezier_time_in != kb.bezier_time_in
                        || ka.weight_in != kb.weight_in
                        || a.keys[i - 1].weight_out != b.keys[i - 1].weight_out
                    {
                        return Err(error.into());
                    }
                }
            }
            Ok(())
        }
        _ => Err(error.into()),
    }
}
