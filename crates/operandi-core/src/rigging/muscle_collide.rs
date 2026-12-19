//! Muscles that don't sink into each other (spec muscles stage 3, part
//! B, MU-110..113): Operandi's own design.
//!
//! Nothing is simulated. Each muscle with Collide on is flattened against
//! the other colliding muscles' shapes as they stand at this time
//! ([`flatten`]), so a frame looks the same however you reach it (MU-113,
//! MU-31). A skin pushed by several colliding muscles takes the
//! strongest push in each direction instead of their sum
//! ([`total_push`]).
use crate::Scene;
use crate::rigging::muscle::{self, MUSCLE_OP, Shape};
use glam::DVec3;

/// MU-111: how much of an overlap each muscle gives way. Both give way
/// by half, so two muscles meet about halfway.
const GIVE: f64 = 0.5;

/// MU-111: how far towards its own centre line a point may be pushed, as
/// a fraction of how far it is from that line: a muscle is never
/// flattened past its middle.
const KEEP: f64 = 0.9;

/// Shorter than this counts as no distance (metres).
const TINY: f64 = 1e-12;

/// MU-110: the shapes of every enabled muscle in `scene` with Collide
/// on, except item `skip`'s.
pub fn colliders(scene: &Scene, skip: u64) -> Vec<Shape> {
    scene
        .items
        .iter()
        .filter(|i| i.id != skip)
        .filter_map(|i| {
            let op = i
                .mesh_stack
                .as_ref()?
                .ops
                .iter()
                .find(|o| o.live() && o.kind.type_id() == MUSCLE_OP)?;
            let v = muscle::parse_muscle(&op.kind.values()).ok()?;
            if !v.collide {
                return None;
            }
            muscle::shape(scene, &v).ok()
        })
        .collect()
}

/// The point on `s`'s centre line nearest `p`, and how far along it is
/// (0 Start, 1 End).
fn nearest_on_line(s: &Shape, p: DVec3) -> (DVec3, f64) {
    let line = s.b - s.a;
    let len2 = line.length_squared();
    if len2 < TINY {
        return (s.a, 0.);
    }
    let u = ((p - s.a).dot(line) / len2).clamp(0., 1.);
    (s.a + line * u, u)
}

/// How far `p` has to move to come out of `other` by [`GIVE`] of the way,
/// straight away from its centre line; zero when `p` is outside it.
fn way_out(other: &Shape, p: DVec3) -> DVec3 {
    let (centre, u) = nearest_on_line(other, p);
    let away = p - centre;
    let d = away.length();
    let r = other.radius(u);
    if d >= r || d < TINY {
        return DVec3::ZERO;
    }
    away / d * ((r - d) * GIVE)
}

/// MU-111: moves `points` (a muscle's surface in world space, shaped
/// `own`) out of the `others` they sink into.
pub fn flatten(points: &mut [DVec3], own: &Shape, others: &[Shape]) {
    if others.is_empty() {
        return;
    }
    for p in points.iter_mut() {
        let (centre, _) = nearest_on_line(own, *p);
        let from_middle = *p - centre;
        let reach = from_middle.length();
        if reach < TINY {
            continue;
        }
        let mut moved: DVec3 = others.iter().map(|o| way_out(o, *p)).sum();
        // The part of the move towards its own middle, kept short of it.
        let inward = -moved.dot(from_middle / reach);
        if inward > KEEP * reach {
            moved *= KEEP * reach / inward;
        }
        let to = *p + moved;
        if to.is_finite() {
            *p = to;
        }
    }
}

/// MU-112: pushes that don't stack. The strongest counts in full; each
/// weaker one adds only what it pushes past what is already there in its
/// own direction, so two muscles pushing one point the same way push it
/// as far as the stronger alone.
pub fn strongest_wins(mut pushes: Vec<DVec3>) -> DVec3 {
    pushes.sort_by(|a, b| b.length_squared().total_cmp(&a.length_squared()));
    let mut total = DVec3::ZERO;
    for push in pushes {
        let length = push.length();
        if length < TINY {
            continue;
        }
        let dir = push / length;
        let already = total.dot(dir).max(0.);
        if already < length {
            total += dir * (length - already);
        }
    }
    total
}

/// MU-21, MU-112: the Muscle Push of every shape at world point `at`.
/// Muscles with Collide off add up as they always have; colliding ones
/// combine by [`strongest_wins`].
pub fn total_push(shapes: &[Shape], reach: f64, at: DVec3) -> DVec3 {
    let mut free = DVec3::ZERO;
    let mut colliding = Vec::new();
    for s in shapes {
        let push = muscle::push(s, reach, at);
        if push == DVec3::ZERO {
            continue;
        }
        if s.collide {
            colliding.push(push);
        } else {
            free += push;
        }
    }
    free + strongest_wins(colliding)
}
