//! Compare only the records the copy writer can own. A zero byte is an
//! unambiguous marker because the LWSC reader refuses NUL anywhere. The
//! scope parser, never a keyword search, identifies every replaceable row.
use super::*;
use crate::interchange::lws::morph::Control;

pub(super) struct Proof<'a> {
    rows: Vec<&'a [u8]>,
    lines: patch::Lines<'a>,
}

impl<'a> Proof<'a> {
    pub(super) fn new(bytes: &'a [u8], volatile: &[usize]) -> Self {
        let mut proof = Self {
            rows: bytes.split_inclusive(|&b| b == b'\n').collect(),
            lines: patch::Lines::new(bytes),
        };
        for &at in volatile {
            proof.scalar(at);
        }
        proof
    }

    fn scalar(&mut self, at: usize) {
        let row = self.rows[at].trim_ascii();
        self.rows[at] = row
            .split(u8::is_ascii_whitespace)
            .next()
            .unwrap_or_default();
    }

    fn curve(
        &self,
        span: Range<usize>,
        value: &Values,
        raw: &mut Vec<u8>,
        animation: &mut Vec<u8>,
    ) -> Result<()> {
        let bytes = self.lines.controls(span, value, animation)?;
        raw.extend((bytes.len() as u64).to_be_bytes());
        raw.extend(bytes);
        Ok(())
    }

    pub(super) fn item(
        &mut self,
        slots: &Slots,
        tracks: Tracks,
        motion: &Motion<'_>,
        axes: &Axes,
    ) -> Result<([Vec<u8>; 3], String)> {
        let mut raw = [Vec::new(), Vec::new(), Vec::new()];
        let mut animation = Vec::new();
        for (&axis, span) in slots.envelopes.range(..9) {
            let mut value = motion.channel(axes, axis)?;
            slots.authored(axis, &mut value)?;
            if tracks.joint {
                self.lines.require_uniform_shape(span.clone())?;
            }
            self.curve(
                span.clone(),
                &value,
                &mut raw[tracks.channel(axis)],
                &mut animation,
            )?;
        }
        if let Some(span) = &slots.morph_span {
            let (_, mut value) = rig::strength(motion)?;
            if let Some(edges) = slots.morph_edges
                && let Values::Animated(curve) = &mut value
            {
                edges.remove(curve)?;
            }
            self.lines.require_uniform_shape(span.clone())?;
            self.curve(span.clone(), &value, &mut raw[ANIMATION], &mut animation)?;
        }
        // Only relax an item after every slot proved safe. Leave both
        // braces and the enclosing Channel or Morph ID intact.
        for span in slots
            .envelopes
            .range(..9)
            .map(|(_, s)| s)
            .chain(&slots.morph_span)
        {
            self.rows[span.start + 1..span.end - 1].fill(&[]);
            self.rows[span.start + 1] = b"\0Envelope\0";
        }
        if let Some(Control::Target { line, .. }) = slots.morph {
            self.scalar(line);
        }
        for at in slots.bind.into_iter().flatten().chain(slots.pivot) {
            self.scalar(at);
        }
        Ok((raw, digest(&animation)))
    }

    pub(super) fn finish(self, shot: &LayoutShot<'_>) -> String {
        let mut data = Vec::with_capacity(shot.source.len());
        for row in self.rows {
            data.extend_from_slice(row);
            if !row.is_empty() && !row.ends_with(b"\n") {
                data.push(0);
            }
        }
        // The original LoadObject records remain verbatim above. Also bind
        // each layout ID to the bytes it resolved, even for repeated layers.
        data.push(0);
        for (&layout, &native) in &shot.items {
            data.extend(layout.to_be_bytes());
            data.extend(native.to_be_bytes());
            if let Some(hash) = &shot.slots[&layout].object_hash {
                data.extend(hash.as_bytes());
            }
            data.push(0);
        }
        for hash in shot.dependencies.values() {
            data.extend(hash.as_bytes());
        }
        digest(&data)
    }
}
