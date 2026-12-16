//! Layout resets the position of the pivot to zero. Operandi resets
//! translation to zero. With an offset pivot those differ by the pivot
//! itself. A one-tick step can store the exact boundary in native curves.
use crate::Result;
use crate::anim_curve::{Behavior, Curve, Key, Slope};
use crate::time_tick::Tick;
use std::collections::BTreeSet;

const CHANGED: &str = "A pivoted Reset boundary changed. Keep its stepped boundary keys intact";

#[derive(Clone, Copy, Debug)]
pub(super) struct Edges {
    before: bool,
    after: bool,
}

fn loops(behavior: Behavior) -> bool {
    !matches!(
        behavior,
        Behavior::Constant | Behavior::Reset | Behavior::Linear
    )
}

fn guard(time: Tick, value: f64, before: bool) -> Key {
    let mut key = Key::new(time, value);
    key.slope_in = if before { Slope::Flat } else { Slope::Stepped };
    key.slope_out = Slope::Flat;
    key.broken = !before;
    key
}

impl Edges {
    pub(super) fn install(
        curve: &mut Curve,
        offset: f64,
        notes: &mut BTreeSet<String>,
    ) -> Result<Option<Self>> {
        let before = curve.pre == Behavior::Reset;
        let after = curve.post == Behavior::Reset;
        if offset == 0. || !(before || after) {
            return Ok(None);
        }
        if let Some(boundary) = &mut curve.layout_boundary {
            // The exact final time belongs to Reset. Inserting a later
            // key would move that boundary and change the loop period.
            boundary.reset_value = -offset;
            return Ok(None);
        }
        let edges = Self { before, after };
        // An extra tick would change the period on the other side, causing
        // drift at every repeat. Never change that period silently.
        if loops(curve.pre) || loops(curve.post) {
            notes.insert("Pivoted Reset opposite a looping behavior uses zero native translation. The original loop length is preserved".into());
            return Ok(Some(edges));
        }
        if before {
            let first = curve.keys.first_mut().ok_or(CHANGED)?;
            let time = first.time - Tick(1);
            first.slope_in = Slope::Stepped;
            first.broken = true;
            curve.keys.insert(0, guard(time, -offset, true));
            curve.pre = Behavior::Constant;
        }
        if after {
            let last = curve.keys.last_mut().ok_or(CHANGED)?;
            let time = last.time + Tick(1);
            last.slope_out = Slope::Flat;
            last.broken = true;
            curve.keys.push(guard(time, -offset, false));
            curve.post = Behavior::Constant;
        }
        let left = curve.keys[0].time.0;
        let right = curve.keys.last().ok_or(CHANGED)?.time.0;
        if left == i64::MIN || right == i64::MAX || right.checked_sub(left).is_none() {
            return Err("Pivoted Reset exceeds the native time range".into());
        }
        notes.insert("Pivoted Reset uses a stepped boundary key one tick outside the authored span. Keep that key for scene copies".into());
        Ok(Some(edges))
    }

    fn recognized(curve: &Curve, value: f64) -> Self {
        let keys = &curve.keys;
        let n = keys.len();
        let before = n >= 2
            && curve.pre == Behavior::Constant
            && !loops(curve.post)
            && keys[1].slope_in == Slope::Stepped
            && keys[0] == guard(keys[1].time - Tick(1), value, true);
        let after = n >= 2
            && curve.post == Behavior::Constant
            && !loops(curve.pre)
            && keys[n - 2].slope_out == Slope::Flat
            && keys[n - 1] == guard(keys[n - 2].time + Tick(1), value, false);
        Self { before, after }
    }

    /// The caller supplies the reset value in the current coordinate
    /// system, either zero after conversion or the negative native pivot.
    pub(super) fn remove(self, curve: &mut Curve, value: f64) -> Result<()> {
        let found = Self::recognized(curve, value);
        if (self.before && !found.before)
            || (self.after && !found.after)
            || curve.keys.len() <= usize::from(self.before) + usize::from(self.after)
        {
            return Err(CHANGED.into());
        }
        if self.before {
            curve.keys.remove(0);
            curve.pre = Behavior::Reset;
        }
        if self.after {
            curve.keys.pop();
            curve.post = Behavior::Reset;
        }
        Ok(())
    }

    pub(super) fn for_export(curve: &Curve, offset: f64) -> Option<Curve> {
        let edges = Self::recognized(curve, -offset);
        if offset == 0. || !(edges.before || edges.after) {
            return None;
        }
        let mut copy = curve.clone();
        edges.remove(&mut copy, -offset).ok()?;
        Some(copy)
    }
}
