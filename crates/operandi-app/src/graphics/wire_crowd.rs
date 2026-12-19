//! Which of a mesh's never-fading wires stand in a crowd.
//!
//! Fade Wireframe on Small Polygons keeps open borders and sharp edges
//! however short they are on screen, so a dense mesh still reads as its
//! shape. On a mesh made of hundreds of small blocks (cobblestones, a brick
//! wall, gravel) nearly every edge is such an edge, and from afar they all
//! ran together into a solid black patch (Leo, 2026-12-18). A sharp edge
//! outlines a shape only where few others are near it, so one with many
//! round it is marked `EdgeVertex::crowded` here and fades by its length on
//! screen like any other wire: softly, stroke by stroke, so the near end of
//! a street keeps its lines and the far end loses them.
//!
//! Worked out once when the geometry is built, from the mesh alone: nothing
//! depends on the view.
use crate::gpu_scene::{EdgeVertex, never_fades};
use glam::Vec3;
use operandi_core::fxhash::FxHashMap;

/// A stroke's neighbourhood is a cube this many times its length (rounded
/// up to a power of two) across.
const ACROSS: f32 = 8.;
/// Strokes down to this many powers of two shorter count in a stroke's
/// neighbourhood (a quarter of its length): gravel round a block doesn't
/// crowd the block.
const SHORTER: i32 = 2;
/// Crowded: the sharp edges and borders in the neighbourhood, about as long
/// or a little shorter, add up to this many times its size. A line straight
/// through gives 1, a cylinder's two close rims 2 to 4, blocks standing side
/// by side 20 and more (Operandi's choice, provisional).
const CROWD: f32 = 6.;

/// A cell of one of two grids half a cell apart (a crowd cut by the sides
/// of one lies inside the other's): the level, the grid and the place.
type Cell = (i32, bool, [i32; 3]);

/// Marks the crowded strokes of `edges`, `step` records a stroke.
pub fn mark(edges: &mut [EdgeVertex], step: usize) {
    let kept = |e: &EdgeVertex| e.width == 0. && !e.always && never_fades(e);
    let ends = |e: &EdgeVertex| (Vec3::from(e.a), Vec3::from(e.b));
    // Measured from the first one, in units of the longest, so moving or
    // scaling the item changes no mark.
    let Some(first) = edges.iter().step_by(step).find(|e| kept(e)) else {
        return;
    };
    let origin = ends(first).0;
    let unit = edges
        .iter()
        .step_by(step)
        .filter(|e| kept(e))
        .map(|e| ends(e).0.distance(ends(e).1))
        .filter(|l| l.is_finite())
        .fold(0., f32::max);
    let strokes: Vec<(usize, Vec3, f32, i32)> = edges
        .iter()
        .enumerate()
        .step_by(step)
        .filter(|(_, e)| kept(e))
        .filter_map(|(k, e)| {
            let (a, b) = ends(e);
            let length = (b - a).length() / unit;
            let at = ((a + b) * 0.5 - origin) / unit;
            (length.is_finite() && length > 0.)
                .then(|| (k, at, length, length.log2().ceil() as i32))
        })
        .collect();
    let mut levels: Vec<i32> = strokes.iter().map(|s| s.3).collect();
    levels.sort_unstable();
    levels.dedup();
    let cell = |at: Vec3, level: i32, half: bool| -> Cell {
        let p = at / size(level) + if half { 0.5 } else { 0. };
        (level, half, [p.x, p.y, p.z].map(|x| x.floor() as i32))
    };
    // Each stroke counts for its own level and the next longer ones.
    let mut sums: FxHashMap<Cell, f32> = FxHashMap::default();
    for &(_, at, length, own) in &strokes {
        for &level in levels
            .iter()
            .filter(|l| (0..=SHORTER).contains(&(**l - own)))
        {
            for half in [false, true] {
                *sums.entry(cell(at, level, half)).or_default() += length;
            }
        }
    }
    for (k, at, _, level) in strokes {
        let near = [false, true].map(|half| sums[&cell(at, level, half)]);
        if near[0].max(near[1]) >= CROWD * size(level) {
            for e in &mut edges[k..k + step] {
                e.crowded = true;
            }
        }
    }
}

/// A neighbourhood's size for strokes of `level`.
fn size(level: i32) -> f32 {
    ACROSS * 2f32.powi(level)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gpu_scene::stroke;
    use eframe::egui::Color32;
    use glam::DVec3;

    /// The twelve sides of a block at `at`, as open strokes.
    fn block(out: &mut Vec<EdgeVertex>, at: DVec3, size: f64) {
        for axis in 0..3 {
            for k in 0..4 {
                let mut a = [0.; 3];
                a[(axis + 1) % 3] = f64::from(k & 1) * size;
                a[(axis + 2) % 3] = f64::from(k >> 1) * size;
                let mut b = a;
                b[axis] = size;
                let color = Color32::BLACK;
                stroke(out, at + DVec3::from(a), at + DVec3::from(b), false, color);
            }
        }
    }

    fn crowded(mut edges: Vec<EdgeVertex>) -> (usize, usize) {
        mark(&mut edges, 6);
        let strokes = || edges.iter().step_by(6);
        (strokes().filter(|e| e.crowded).count(), strokes().count())
    }

    #[test]
    fn blocks_side_by_side_are_crowded_and_one_alone_is_not() {
        let mut paving = Vec::new();
        for k in 0..900 {
            let at = DVec3::new(f64::from(k % 30), 0., f64::from(k / 30));
            block(&mut paving, at * 0.11, 0.1);
        }
        let (marked, all) = crowded(paving);
        assert!(marked * 10 > all * 9, "{marked} of {all}");
        let mut alone = Vec::new();
        block(&mut alone, DVec3::ONE, 0.1);
        assert_eq!(crowded(alone).0, 0);
    }

    /// A finely divided rim and an open border stay, and so does a big
    /// block among small ones.
    #[test]
    fn outlines_are_not_crowded() {
        let mut rims = Vec::new();
        for y in [0., 0.02, 1.] {
            let at = |k: i32| {
                let t = f64::from(k) / 256. * std::f64::consts::TAU;
                DVec3::new(t.cos(), y, t.sin())
            };
            for k in 0..256 {
                stroke(&mut rims, at(k), at(k + 1), false, Color32::BLACK);
            }
        }
        assert_eq!(crowded(rims).0, 0);
        let mut mixed = Vec::new();
        block(&mut mixed, DVec3::splat(-9.), 8.);
        for k in 0..900 {
            let at = DVec3::new(f64::from(k % 30), 0., f64::from(k / 30));
            block(&mut mixed, at * 0.11, 0.1);
        }
        mark(&mut mixed, 6);
        assert!(mixed[..12 * 6].iter().all(|e| !e.crowded));
    }
}
