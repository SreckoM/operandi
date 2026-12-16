//! What a selection drag, a cut line or a chain drag reaches (node graph
//! spec NG-162, NG-184a, NG-210a; One Schematic step 5B). Pure: screen
//! geometry in, box and wire ids out, so all of it is unit-tested.
use super::geometry::ScreenGeometry;
use super::model::{BoxId, CanvasModel};
use eframe::egui::{Modifiers, Pos2, Rect};
use std::collections::BTreeSet;

/// Straight pieces a wire's curve is cut into when testing it against a
/// cut line: the same count the pointer's wire hit test samples.
const CUT_SAMPLES: usize = 16;

/// What a left-drag on empty space does (`graph.tool`, NG-162, NG-184a).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum CanvasTool {
    /// Selects every box the rectangle touches.
    #[default]
    Box,
    /// Selects every box whose centre is inside the drawn shape.
    Lasso,
    /// Draws the cut line: the next left-drag cuts every wire it crosses.
    Cut,
}

/// How a selection drag or click combines with what was selected (NG-160,
/// NG-162): Shift adds, Cmd (Ctrl off macOS) toggles, nothing replaces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SelectOp {
    Replace,
    Add,
    Toggle,
}

impl SelectOp {
    pub(crate) fn from_mods(mods: Modifiers) -> Self {
        if mods.command {
            Self::Toggle
        } else if mods.shift {
            Self::Add
        } else {
            Self::Replace
        }
    }

    /// `selected` after this op with `picked`.
    pub(crate) fn apply<T: Ord + Clone>(self, selected: &mut BTreeSet<T>, picked: &[T]) {
        match self {
            Self::Replace => {
                selected.clear();
                selected.extend(picked.iter().cloned());
            }
            Self::Add => selected.extend(picked.iter().cloned()),
            Self::Toggle => {
                for p in picked {
                    if !selected.remove(p) {
                        selected.insert(p.clone());
                    }
                }
            }
        }
    }
}

/// The shown boxes a selection drag reaches: with `lasso`, those whose
/// centre is inside the shape `points` draws; otherwise every box the
/// rectangle from the first point to the last touches.
pub(crate) fn marked_boxes(geo: &ScreenGeometry, lasso: bool, points: &[Pos2]) -> Vec<BoxId> {
    let (Some(first), Some(last)) = (points.first(), points.last()) else {
        return vec![];
    };
    let rect = Rect::from_two_pos(*first, *last);
    geo.boxes()
        .filter(|(b, _)| !b.hidden)
        .filter(|(b, r)| {
            // A frame is marked only when the shape takes in all of it,
            // so a drag started inside it picks its members, not it
            // (Sylvain's QA, 2026-12-16).
            let whole = b.display == super::model::Display::Frame;
            match (lasso, whole) {
                (true, false) => inside(points, r.center()),
                (true, true) => [
                    r.left_top(),
                    r.right_top(),
                    r.left_bottom(),
                    r.right_bottom(),
                ]
                .iter()
                .all(|c| inside(points, *c)),
                (false, false) => rect.intersects(*r),
                (false, true) => rect.contains_rect(*r),
            }
        })
        .map(|(b, _)| b.id.clone())
        .collect()
}

/// The wires both of whose ends are on `boxes` (NG-162: a selection drag
/// also selects the wires between the nodes it selects). Wires that pass
/// clicks through are never selected.
pub(crate) fn wires_between(model: &CanvasModel, boxes: &[BoxId]) -> Vec<String> {
    model
        .wires
        .iter()
        .filter(|w| {
            !w.ignores_pointer && boxes.contains(&w.from.node) && boxes.contains(&w.to.node)
        })
        .map(|w| w.id.clone())
        .collect()
}

/// The shown wires the straight line from `a` to `b` crosses (NG-184a).
/// Wires that pass clicks through can't be cut.
pub(crate) fn crossed_wires(geo: &ScreenGeometry, a: Pos2, b: Pos2) -> Vec<String> {
    geo.wire_curves()
        .filter(|(w, _)| !w.ignores_pointer)
        .filter(|(_, pts)| {
            let at = |i: usize| bezier(*pts, i as f32 / CUT_SAMPLES as f32);
            (0..CUT_SAMPLES).any(|i| segments_cross(a, b, at(i), at(i + 1)))
        })
        .map(|(w, _)| w.id.clone())
        .collect()
}

/// `start` and every box it feeds (`downstream`) or that feeds it,
/// following wires through any number of boxes (NG-210a: Shift+drag and
/// Cmd+Shift+drag). `start` comes first; each box once.
pub(crate) fn chain(model: &CanvasModel, start: &BoxId, downstream: bool) -> Vec<BoxId> {
    let mut found = vec![start.clone()];
    let mut next = 0;
    while next < found.len() {
        let at = found[next].clone();
        next += 1;
        for w in &model.wires {
            let (here, there) = if downstream {
                (&w.from.node, &w.to.node)
            } else {
                (&w.to.node, &w.from.node)
            };
            if here == &at && !found.contains(there) {
                found.push(there.clone());
            }
        }
    }
    found
}

/// A point along a cubic bezier.
fn bezier(pts: [Pos2; 4], t: f32) -> Pos2 {
    let u = 1. - t;
    (pts[0].to_vec2() * u * u * u
        + pts[1].to_vec2() * 3. * u * u * t
        + pts[2].to_vec2() * 3. * u * t * t
        + pts[3].to_vec2() * t * t * t)
        .to_pos2()
}

/// Whether the pieces `a..b` and `c..d` cross (touching counts).
fn segments_cross(a: Pos2, b: Pos2, c: Pos2, d: Pos2) -> bool {
    let side = |p: Pos2, q: Pos2, r: Pos2| (q - p).x * (r - p).y - (q - p).y * (r - p).x;
    let (d1, d2) = (side(c, d, a), side(c, d, b));
    let (d3, d4) = (side(a, b, c), side(a, b, d));
    (d1 * d2 <= 0.) && (d3 * d4 <= 0.) && !(d1 == 0. && d2 == 0. && d3 == 0. && d4 == 0.)
}

/// Whether `p` is inside the closed shape `points` (even-odd rule).
fn inside(points: &[Pos2], p: Pos2) -> bool {
    let mut odd = false;
    let n = points.len();
    for i in 0..n {
        let (a, b) = (points[i], points[(i + n - 1) % n]);
        if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
            odd = !odd;
        }
    }
    odd
}
