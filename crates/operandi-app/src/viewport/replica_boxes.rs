//! Instancer copies drawn as wire boxes, one stroke list per Instancer
//! kept on the graphics card (Leo, 2026-12-07: "Display mit Instanzern ist
//! etwas lahm"). Before, every boxed copy added its twelve strokes to the
//! frame's overlay, so 20,000 copies rebuilt, hashed and uploaded 240,000
//! strokes every frame (10 fps). Now each Instancer's boxes are built only
//! when a copy's placement, size or colour changes, and a still or
//! orbiting view only sends the card a key.
use crate::Color32;
use crate::gpu_scene::EdgeVertex;
use glam::DMat4;
use std::collections::BTreeMap;
use std::hash::Hasher;
use std::sync::Arc;

// 72 edge vertices per box. This keeps even the largest list under a
// downlevel device's buffer limit and bounds the size of each upload.
const BOXES_PER_LIST: usize = 16_384;

/// One frame's boxed copies, gathered per Instancer, and the stroke lists
/// built from earlier frames.
#[derive(Clone, Default)]
pub(crate) struct ReplicaBoxes {
    /// This frame's boxes: per (Instancer, colour), the hash of every
    /// copy's box so far and the boxes themselves.
    pending: BTreeMap<(u64, u32), Vec<Pending>>,
    /// Built lists: per (Instancer, colour), the key they were built for
    /// and their strokes.
    built: BTreeMap<(u64, u32, usize), Built>,
    /// The lists of the last frames, for a view whose copies are as they
    /// were (an orbit): given again without a walk over the copies. Emptied
    /// when a built list changes, so they are always among `built`.
    replays: Vec<(ReplayKey, Vec<BoxList>)>,
}

/// A built list: the key it was built for and its strokes.
type Built = (u64, Arc<Vec<EdgeVertex>>);

#[derive(Clone, Default)]
struct Pending {
    hash: operandi_core::fxhash::FxHasher,
    boxes: Vec<((glam::DVec3, glam::DVec3), DMat4)>,
}

/// What a frame's lists were made from: the copies (view_item_sets.rs
/// `ViewSets::id`), their wire colours (inactive, active) and whether
/// unloaded ones are left out.
pub(crate) type ReplayKey = (u64, [Color32; 2], bool);

/// Views whose lists are remembered: a quad layout's, with room to spare.
const REPLAYS: usize = 8;

/// One list for the graphics card. Moving an Instancer or selecting it
/// changes `matrix` and `mark`, never the strokes.
#[derive(Clone)]
pub(crate) struct BoxList {
    pub id: u64,
    /// Changes with the strokes (the list's key).
    pub generation: u64,
    pub strokes: Arc<Vec<EdgeVertex>>,
    /// The Instancer whose copies these are.
    pub rep: u64,
    /// What a drag carries the copies by.
    pub matrix: glam::Mat4,
    pub mark: Mark,
}

/// How an Instancer's boxes draw: their own wire colour, or Item mode's
/// selection or rollover colour over all of them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Mark {
    #[default]
    None,
    Selected,
    Rollover,
}

impl ReplicaBoxes {
    /// Copy box: Instancer `rep`'s copy with `bounds` placed by `matrix`,
    /// in `color`.
    pub(crate) fn add(
        &mut self,
        rep: u64,
        bounds: Option<(glam::DVec3, glam::DVec3)>,
        matrix: DMat4,
        color: Color32,
    ) {
        let Some(bounds) = bounds else {
            return;
        };
        let chunks = self
            .pending
            .entry((rep, u32::from_le_bytes(color.to_array())))
            .or_default();
        if chunks
            .last()
            .is_none_or(|p| p.boxes.len() == BOXES_PER_LIST)
        {
            chunks.push(Pending::default());
        }
        let Some(p) = chunks.last_mut() else { return };
        for v in bounds
            .0
            .to_array()
            .into_iter()
            .chain(bounds.1.to_array())
            .chain(matrix.to_cols_array())
        {
            p.hash.write_u64(v.to_bits());
        }
        p.boxes.push((bounds, matrix));
    }

    /// Whether `finish` can give `key`'s lists again with no copy added.
    pub(crate) fn replays(&self, key: &ReplayKey) -> bool {
        self.replays.iter().any(|(k, _)| k == key)
    }

    /// The lists for `key`: an earlier frame's (`replays`), else made from
    /// the copies added.
    pub(crate) fn finish(&mut self, key: ReplayKey) -> Vec<BoxList> {
        if let Some((_, lists)) = self.replays.iter().find(|(k, _)| *k == key) {
            return lists.clone();
        }
        let lists = self.build();
        if self.replays.len() == REPLAYS {
            self.replays.remove(0);
        }
        self.replays.push((key, lists.clone()));
        lists
    }

    /// The added copies' lists: each reused when its copies are as before, else
    /// built anew. Lists of Instancers with no boxed copy this frame stay
    /// built for a later frame or another view (`retain`).
    fn build(&mut self) -> Vec<BoxList> {
        let mut out = Vec::with_capacity(self.pending.len());
        for ((rep, color), chunks) in std::mem::take(&mut self.pending) {
            let before = self.built.len();
            self.built.retain(|&(owner, rgba, chunk), _| {
                owner != rep || rgba != color || chunk < chunks.len()
            });
            if self.built.len() != before {
                self.replays.clear();
            }
            for (chunk, p) in chunks.into_iter().enumerate() {
                let key = p.hash.finish() ^ u64::from(color).rotate_left(17);
                let entry = self.built.get(&(rep, color, chunk));
                let strokes = match entry {
                    Some((k, strokes)) if *k == key => strokes.clone(),
                    _ => {
                        let mut strokes = Vec::with_capacity(p.boxes.len() * 12 * 6);
                        let c = Color32::from_rgba_premultiplied(
                            color.to_le_bytes()[0],
                            color.to_le_bytes()[1],
                            color.to_le_bytes()[2],
                            color.to_le_bytes()[3],
                        );
                        for (bounds, matrix) in &p.boxes {
                            super::box_strokes(Some(*bounds), *matrix, c, &mut strokes);
                        }
                        // Boxes fade by their size on screen (wire_crowd.rs).
                        for stroke in &mut strokes {
                            stroke.crowded = true;
                        }
                        let strokes = Arc::new(strokes);
                        self.replays.clear();
                        self.built
                            .insert((rep, color, chunk), (key, strokes.clone()));
                        strokes
                    }
                };
                out.push(BoxList {
                    id: list_id(rep, color, chunk),
                    generation: key,
                    strokes,
                    rep,
                    matrix: glam::Mat4::IDENTITY,
                    mark: Mark::None,
                });
            }
        }
        out
    }

    /// Forgets the lists of Instancers not in `reps` (deleted or gone from
    /// the scene).
    pub(crate) fn retain(&mut self, reps: &std::collections::BTreeSet<u64>) {
        let before = self.built.len();
        self.built.retain(|(rep, _, _), _| reps.contains(rep));
        if self.built.len() != before {
            self.replays.clear();
        }
        self.pending.retain(|(rep, _), _| reps.contains(rep));
    }

    /// The ids of every list still built, for the graphics card's buffers.
    pub(crate) fn ids(&self) -> std::collections::BTreeSet<u64> {
        self.built
            .keys()
            .map(|&(rep, color, chunk)| list_id(rep, color, chunk))
            .collect()
    }
}

/// A list's id on the graphics card: the Instancer and the colour.
fn list_id(rep: u64, color: u32, chunk: usize) -> u64 {
    let mut h = operandi_core::fxhash::FxHasher::default();
    h.write_u64(rep);
    h.write_u32(color);
    h.write_usize(chunk);
    h.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::DVec3;

    #[test]
    fn box_lists_split_before_the_buffer_limit() {
        let mut boxes = ReplicaBoxes::default();
        let bounds = Some((DVec3::ZERO, DVec3::ONE));
        for _ in 0..=BOXES_PER_LIST {
            boxes.add(1, bounds, DMat4::IDENTITY, Color32::WHITE);
        }
        let lists = boxes.build();
        assert_eq!(lists.len(), 2);
        assert_ne!(lists[0].id, lists[1].id);
        assert_eq!(lists[0].strokes.len(), BOXES_PER_LIST * 12 * 6);
        assert_eq!(lists[1].strokes.len(), 12 * 6);
        boxes.add(1, bounds, DMat4::IDENTITY, Color32::WHITE);
        assert_eq!(boxes.build().len(), 1);
        assert_eq!(boxes.ids().len(), 1);
    }

    #[test]
    fn lists_are_built_once_and_rebuilt_on_change() {
        let mut boxes = ReplicaBoxes::default();
        let bounds = Some((DVec3::ZERO, DVec3::ONE));
        let add = |b: &mut ReplicaBoxes, x: f64| {
            for k in 0..3 {
                b.add(
                    7,
                    bounds,
                    DMat4::from_translation(DVec3::new(k as f64 + x, 0., 0.)),
                    Color32::WHITE,
                );
            }
        };
        add(&mut boxes, 0.);
        let first = boxes.build();
        assert_eq!(first.len(), 1);
        assert_eq!(first[0].strokes.len(), 3 * 12 * 6);
        add(&mut boxes, 0.);
        let again = boxes.build();
        assert_eq!(again[0].generation, first[0].generation);
        assert!(
            Arc::ptr_eq(&again[0].strokes, &first[0].strokes),
            "reused, not rebuilt"
        );
        add(&mut boxes, 0.5);
        let moved = boxes.build();
        assert_ne!(moved[0].generation, first[0].generation);
        assert!(!Arc::ptr_eq(&moved[0].strokes, &first[0].strokes));
        assert_eq!(boxes.ids().len(), 1);
        boxes.retain(&Default::default());
        assert!(boxes.ids().is_empty());
    }

    /// A view whose copies are as they were gets its lists again with no
    /// copy added; a list changed by another view, or an Instancer gone,
    /// makes it add them again.
    #[test]
    fn unchanged_copies_replay_their_lists() {
        let bounds = Some((DVec3::ZERO, DVec3::ONE));
        let wires = [Color32::WHITE, Color32::RED];
        let (first, other) = ((1, wires, false), (2, wires, false));
        let mut boxes = ReplicaBoxes::default();
        boxes.add(7, bounds, DMat4::IDENTITY, Color32::WHITE);
        let made = boxes.finish(first);
        assert!(boxes.replays(&first));
        assert!(!boxes.replays(&other) && !boxes.replays(&(1, wires, true)));
        let again = boxes.finish(first);
        assert_eq!(again.len(), 1);
        assert_eq!(again[0].generation, made[0].generation);
        assert!(Arc::ptr_eq(&again[0].strokes, &made[0].strokes));
        let moved = DMat4::from_translation(DVec3::X);
        boxes.add(7, bounds, moved, Color32::WHITE);
        boxes.finish(other);
        assert!(boxes.replays(&other) && !boxes.replays(&first));
        boxes.retain(&Default::default());
        assert!(!boxes.replays(&other));
    }
}
