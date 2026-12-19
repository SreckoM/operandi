//! Liquid pushes the rigid bodies it touches (`FlipDesc::push_bodies`):
//! light ones float, heavy ones sink slower than they fall, and a wave
//! carries what is in its way.
//!
//! The rigid solver steps a frame first, as if there were no liquid. While
//! the liquid then steps through the frame, each dynamic body near it is
//! carried as for sand (`mpm_couple.rs`): it follows the solver's path plus
//! what the liquid has pushed it off that path so far, and what it rests on
//! holds it. Where sand and a body collide node by node, liquid and a body
//! meet in the pressure projection (`flip_pressure.rs`): the body's
//! velocity is solved together with the pressure, after Batty, Bertails
//! and Bridson 2007 ("A Fast Variational Framework for Accurate
//! Solid-Fluid Coupling", section 4), so the pressure that holds the liquid
//! out of the body is also what lifts, slows and turns it. At the end of
//! the frame the solver's body is moved to where the liquid left it.
//!
//! Where a body lies against another body or a closed wall no voxel of
//! liquid is left between them, so the projection has no pressure there:
//! a box flat on the floor would be pressed down by the water above it and
//! never float up. The liquid is taken to reach in between as a film
//! ([`film`]): such a face gets the pressure of the liquid around the
//! body, carried through the body's own voxels.
//!
//! Own design apart from the cited solve. One thread wherever sums are
//! taken, in voxel order: the same input gives the same bits.

use parry3d::math::{Matrix, Vector};
use rapier3d::math::Pose as RPose;
use rapier3d::parry::bounding_volume::{Aabb, BoundingVolume};

use super::{FlipRun, FlipWorld, length};
use crate::flip::FlipFrame;
use crate::flip_level::{NO_BODY, SolidFaces, square_inside};
use crate::flip_pressure::{Floater, Projected, face_impulse};
use crate::flip_seed::PlacedCollider;
use crate::mpm_world::Mover;
use crate::mpm_world::couple::{Carried, wake_impulse};
use crate::particle_world::blend;
use crate::rapier_solver::rapier_pose;
use crate::results::{BodyState, FrameState};
use crate::setup::{Pose, Velocity};
use crate::smoke_advect::Dims;
use crate::smoke_world::{Solids, array, cell_range, vector};

/// The bodies a liquid carries while it steps through a frame.
#[derive(Default)]
pub(crate) struct Afloat {
    pub carried: Vec<Carried>,
    /// Each one's centre of mass where the step in hand has it.
    com: Vec<Vector>,
    /// What the liquid had changed of each one's velocity when the step
    /// in hand began (linear, angular).
    changed: Vec<(Vector, Vector)>,
}

impl Afloat {
    pub fn is_empty(&self) -> bool {
        self.carried.is_empty()
    }

    /// Which carried body a placed collider belongs to.
    fn of(&self, placed: &PlacedCollider) -> Option<usize> {
        let body = placed.collider.body;
        (self.carried.iter()).position(|c| c.mover().members.contains(&body))
    }

    /// The step of `dt` seconds is over: the bodies move on by what the
    /// liquid has changed of their velocity, which grew over the step from
    /// what it was to what it is. (Taking all of the new change for the
    /// whole step leaves a floating body falling at half a frame of
    /// gravity for good.)
    pub fn move_on(&mut self, dt: f32) {
        for (c, was) in self.carried.iter_mut().zip(&self.changed) {
            let now = c.changed();
            c.move_by(0.5 * (was.0 + now.0), 0.5 * (was.1 + now.1), dt);
        }
    }
}

/// A [`Pose`] from the solver's kind.
fn our_pose(pose: &RPose) -> Pose {
    let q = pose.rotation;
    Pose {
        position: array(pose.translation),
        rotation: [q.x, q.y, q.z, q.w],
    }
}

impl FlipWorld {
    /// The impulse in a frame that wakes `m`.
    pub(super) fn wakes_at(&self, run: &FlipRun, m: &Mover) -> f32 {
        // The setup's gravity: a liquid with its own scale still wakes
        // bodies that weigh what they weigh.
        let gravity = length(run.gravity) / run.desc.gravity_scale.abs().max(f32::EPSILON);
        wake_impulse(m, gravity, self.frame_seconds)
    }

    /// The movers near `particles`, which the liquid may reach this frame.
    pub(super) fn carry(
        &self,
        run: &FlipRun,
        particles: &FlipFrame,
        (before, now): (&FrameState, &FrameState),
        movers: &[Mover],
    ) -> Afloat {
        let desc = &run.desc;
        if !(desc.push_bodies && desc.collide) || particles.is_empty() || movers.is_empty() {
            return Afloat::default();
        }
        let (mut lo, mut hi) = (Vector::INFINITY, Vector::NEG_INFINITY);
        let mut fastest = 0.0f32;
        for (p, v) in particles.positions.iter().zip(&particles.velocities) {
            let p = vector(*p);
            (lo, hi) = (lo.min(p), hi.max(p));
            fastest = fastest.max(length(*v));
        }
        let fall = length(run.gravity) * self.frame_seconds;
        let reach = 2.0 * (fastest + fall) * self.frame_seconds + 4.0 * run.d.dx;
        let around = Aabb::new(lo, hi).loosened(reach);
        let near = |m: &&Mover| {
            self.colliders.iter().any(|c| {
                m.members.contains(&c.body)
                    && [before, now].into_iter().any(|f| {
                        f.body(c.body).is_some_and(|b| {
                            let pose = rapier_pose(b.pose) * c.offset;
                            c.shape.compute_aabb(&pose).intersects(&around)
                        })
                    })
            })
        };
        let carried: Vec<Carried> = (movers.iter().filter(near))
            .filter_map(|m| {
                let wakes_at = self.wakes_at(run, m);
                Carried::begin(m.clone(), (before, now), self.frame_seconds, wakes_at)
            })
            .collect();
        Afloat {
            com: vec![Vector::ZERO; carried.len()],
            changed: vec![(Vector::ZERO, Vector::ZERO); carried.len()],
            carried,
        }
    }

    /// Every body where it is `t` through the frame: the carried ones
    /// where the liquid has them, with the velocity they have there, the
    /// others on their way from `before` to `now`. A step that takes this
    /// for both ends of the frame meets every body in the right place.
    pub(super) fn bodies_at(
        &self,
        afloat: &mut Afloat,
        (before, now): (&FrameState, &FrameState),
        t: f32,
    ) -> FrameState {
        let seconds = self.frame_seconds;
        let at: Vec<_> = (afloat.carried.iter_mut())
            .map(|c| c.at(t, seconds))
            .collect();
        for (com, at) in afloat.com.iter_mut().zip(&at) {
            *com = at.0;
        }
        afloat.changed = afloat.carried.iter().map(Carried::changed).collect();
        let bodies = (now.bodies.iter())
            .map(|b| {
                let start = before.body(b.id);
                let carried = (afloat.carried.iter())
                    .position(|c| c.mover().members.contains(&b.id))
                    .zip(start);
                let Some((n, start)) = carried else {
                    return BodyState {
                        pose: our_pose(&blend(start.unwrap_or(b), b, t)),
                        ..*b
                    };
                };
                let (com, turn, linear, angular) = at[n];
                let from = rapier_pose(start.pose);
                let origin = com + turn * (from.translation - afloat.carried[n].start());
                let pose = RPose::from_parts(origin, (turn * from.rotation).normalize());
                BodyState {
                    id: b.id,
                    pose: our_pose(&pose),
                    // Of the body's origin, which is what the liquid's
                    // colliders turn about.
                    velocity: Velocity {
                        linear: array(linear + angular.cross(origin - com)),
                        angular: array(angular),
                    },
                    asleep: false,
                }
            })
            .collect();
        FrameState {
            frame: now.frame,
            bodies,
            broken: Vec::new(),
            flips: Vec::new(),
            particles: Vec::new(),
            cloths: Vec::new(),
            mpms: Vec::new(),
            smokes: Vec::new(),
        }
    }
}

/// The carried bodies as the pressure projection takes them: per body,
/// what its velocity adds to the outflow of each voxel it covers a face
/// of, and how readily it gives way.
pub(super) fn floaters(
    d: &Dims,
    afloat: &Afloat,
    faces: &SolidFaces,
    placed: &[PlacedCollider],
) -> Vec<Floater> {
    if afloat.is_empty() {
        return Vec::new();
    }
    let of: Vec<Option<usize>> = placed.iter().map(|p| afloat.of(p)).collect();
    let mut rows: Vec<Vec<(u32, [f64; 6])>> = afloat.carried.iter().map(|_| Vec::new()).collect();
    for axis in 0..3 {
        let size = d.face_size(axis);
        let mut unit = Vector::ZERO;
        unit[axis] = 1.0;
        for (face, &owner) in faces.owner[axis].iter().enumerate() {
            let covered = 1.0 - faces.open[axis][face];
            if owner == NO_BODY || covered <= 0.0 {
                continue;
            }
            let Some(n) = of[owner as usize] else {
                continue;
            };
            let ijk = [
                face % size[0],
                (face / size[0]) % size[1],
                face / (size[0] * size[1]),
            ];
            let centre = vector(d.world(Dims::node_offset(Some(axis)), ijk[0], ijk[1], ijk[2]));
            let turn = (centre - afloat.com[n]).cross(unit);
            let share = f64::from(covered);
            let row =
                [unit.x, unit.y, unit.z, turn.x, turn.y, turn.z].map(|v| share * f64::from(v));
            // The face lets the body's motion out of the voxel below it
            // and into the one above.
            if ijk[axis] > 0 {
                let mut below = ijk;
                below[axis] -= 1;
                rows[n].push((d.cell(below[0], below[1], below[2]) as u32, row));
            }
            if ijk[axis] < d.n[axis] {
                rows[n].push((d.cell(ijk[0], ijk[1], ijk[2]) as u32, row.map(|v| -v)));
            }
        }
    }
    (afloat.carried.iter().zip(rows))
        .map(|(c, rows)| Floater {
            rows: by_voxel(rows),
            light: lightness(c),
        })
        .collect()
}

/// One row per voxel, in voxel order: a voxel's faces added up in the
/// order they came.
fn by_voxel(mut rows: Vec<(u32, [f64; 6])>) -> Vec<(u32, [f64; 6])> {
    rows.sort_by_key(|r| r.0);
    let mut out: Vec<(u32, [f64; 6])> = Vec::with_capacity(rows.len());
    for (cell, row) in rows {
        match out.last_mut() {
            Some((last, sum)) if *last == cell => {
                for (s, r) in sum.iter_mut().zip(row) {
                    *s += r;
                }
            }
            _ => out.push((cell, row)),
        }
    }
    out
}

/// The inverse of a carried body's mass and inertia; all zero while it
/// sleeps (it takes the pressure without giving way, and wakes by it).
fn lightness(c: &Carried) -> [[f64; 6]; 6] {
    let mut light = [[0.0f64; 6]; 6];
    let m = c.mover();
    if m.asleep || !(m.mass.is_finite() && m.mass > 0.0) {
        return light;
    }
    let turns: Matrix = m.inertia.inverse();
    if !turns.is_finite() {
        return light;
    }
    for a in 0..3 {
        light[a][a] = 1.0 / f64::from(m.mass);
        for b in 0..3 {
            light[3 + a][3 + b] = f64::from(turns.col(b)[a]);
        }
    }
    light
}

/// What a projection leaves for the bodies afloat: where the liquid and
/// the bodies' voxels are, and the walls.
pub(super) struct Wet<'a> {
    pub done: &'a Projected,
    pub solids: &'a Solids,
    pub closed: [bool; 6],
    /// What gravity adds to a velocity over the step, m/s: the folded
    /// pressure of still liquid rises by this much per metre.
    pub fall: Vector,
}

/// The most layers of a body's voxels the film's pressure is carried
/// through: bodies wider than twice this get none in their middle.
const FILM_LAYERS: usize = 64;

/// An empty gap of up to this many voxels between a body and what it lay
/// on still has the film: the liquid takes a moment to run in under a
/// body that lifts off, and with nothing there the body would drop back.
const FILM_GAP: usize = 2;

/// What lies past a face of one of a body's voxels.
enum Past {
    /// Another of its voxels, by its place in the body's box.
    Own(usize),
    /// Liquid with this pressure.
    Liquid(f64),
    Air,
    /// Another body or a closed wall.
    Shut,
}

/// The voxels around body `n` and what the film needs of them.
struct Footprint<'a> {
    d: &'a Dims,
    wet: &'a Wet<'a>,
    own: Vec<&'a PlacedCollider<'a>>,
    range: [(usize, usize); 3],
    /// Per voxel of `range`, in voxel order: whether it is the body's.
    inside: Vec<bool>,
}

impl<'a> Footprint<'a> {
    fn new(
        d: &'a Dims,
        n: usize,
        afloat: &Afloat,
        placed: &'a [PlacedCollider<'a>],
        wet: &'a Wet<'a>,
    ) -> Option<Footprint<'a>> {
        let own: Vec<&PlacedCollider> = (placed.iter())
            .filter(|p| afloat.of(p) == Some(n))
            .collect();
        let around = (own.iter().map(|p| p.aabb)).reduce(|a, b| a.merged(&b))?;
        let range = cell_range(d, around.mins.to_array(), around.maxs.to_array())?;
        let mut all = Footprint {
            d,
            wet,
            own,
            range,
            inside: Vec::new(),
        };
        all.inside = (all.cells())
            .map(|[i, j, k]| {
                let centre = d.cell_centre(i, j, k);
                wet.solids.solid[d.cell(i, j, k)] && all.own.iter().any(|b| b.contains(centre))
            })
            .collect();
        Some(all)
    }

    /// The voxels of the body's box, in voxel order.
    fn cells(&self) -> impl Iterator<Item = [usize; 3]> + use<> {
        let r = self.range;
        (r[2].0..=r[2].1)
            .flat_map(move |k| (r[1].0..=r[1].1).map(move |j| (j, k)))
            .flat_map(move |(j, k)| (r[0].0..=r[0].1).map(move |i| [i, j, k]))
    }

    fn local(&self, ijk: [usize; 3]) -> usize {
        let r = &self.range;
        let size = [0, 1, 2].map(|a| r[a].1 - r[a].0 + 1);
        let at = [0, 1, 2].map(|a| ijk[a] - r[a].0);
        at[0] + size[0] * (at[1] + size[1] * at[2])
    }

    /// What lies past the face of voxel `ijk` up or down `axis`. An empty
    /// gap of up to [`FILM_GAP`] voxels before something shut counts as
    /// shut.
    fn past(&self, ijk: [usize; 3], axis: usize, up: bool) -> Past {
        let (d, wet) = (self.d, self.wet);
        let mut m = ijk;
        for gap in 0..=FILM_GAP {
            if (up && m[axis] + 1 >= d.n[axis]) || (!up && m[axis] == 0) {
                let closed = wet.closed[2 * axis + usize::from(up)];
                return if closed { Past::Shut } else { Past::Air };
            }
            m[axis] = if up { m[axis] + 1 } else { m[axis] - 1 };
            let c = d.cell(m[0], m[1], m[2]);
            let within = (0..3).all(|a| m[a] >= self.range[a].0 && m[a] <= self.range[a].1);
            let next = if within && self.inside[self.local(m)] {
                Past::Own(self.local(m))
            } else if wet.done.unknown[c] {
                Past::Liquid(wet.done.pressure[c])
            } else if wet.solids.solid[c] {
                return Past::Shut;
            } else {
                continue;
            };
            return if gap == 0 { next } else { Past::Air };
        }
        Past::Air
    }

    /// The pressure in each of the body's voxels, carried inwards from the
    /// liquid around it layer by layer: the mean of what is known next
    /// door (the air's is zero), each taken to this voxel's depth as in
    /// still liquid. `None` where none gets to.
    fn pressures(&self) -> Vec<Option<f64>> {
        let (d, wet) = (self.d, self.wet);
        let cells: Vec<[usize; 3]> = self.cells().collect();
        let mut value: Vec<Option<f64>> = (cells.iter().zip(&self.inside))
            .map(|(&[i, j, k], &inside)| {
                let c = d.cell(i, j, k);
                (inside && wet.done.unknown[c]).then(|| wet.done.pressure[c])
            })
            .collect();
        for _ in 0..FILM_LAYERS {
            let next: Vec<(usize, f64)> = (cells.iter().enumerate())
                .filter(|(at, _)| self.inside[*at] && value[*at].is_none())
                .filter_map(|(at, &ijk)| {
                    let (mut total, mut count) = (0.0f64, 0u32);
                    for axis in 0..3 {
                        for up in [false, true] {
                            // From the voxel next door to this one.
                            let way = if up { -d.dx } else { d.dx };
                            let deeper = f64::from(wet.fall[axis] * way);
                            let known = match self.past(ijk, axis, up) {
                                Past::Own(m) => value[m].map(|v| (v + deeper).max(0.0)),
                                Past::Liquid(p) => Some((p + deeper).max(0.0)),
                                Past::Air => Some(0.0),
                                Past::Shut => None,
                            };
                            if let Some(v) = known {
                                total += v;
                                count += 1;
                            }
                        }
                    }
                    (count > 0).then(|| (at, total / f64::from(count)))
                })
                .collect();
            if next.is_empty() {
                break;
            }
            for (at, v) in next {
                value[at] = Some(v);
            }
        }
        value
    }

    /// The share of a face across `axis` the body covers where it goes
    /// through the middle of its voxel `ijk` (at the face itself a body
    /// that has lifted a little covers nothing).
    fn covered(&self, axis: usize, ijk: [usize; 3]) -> f32 {
        let d = self.d;
        let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
        let corner = |du: usize, dv: usize| {
            let mut c = ijk.map(|n| n as f32);
            c[axis] += 0.5;
            c[u] += du as f32;
            c[v] += dv as f32;
            let x = vector([0, 1, 2].map(|a| d.origin[a] + c[a] * d.dx));
            (self.own.iter())
                .map(|b| {
                    let proj = b.collider.shape.project_point(&b.pose, x, false);
                    let dist = (proj.point - x).length();
                    if proj.is_inside { -dist } else { dist }
                })
                .fold(f32::INFINITY, f32::min)
        };
        square_inside([corner(0, 0), corner(1, 0), corner(1, 1), corner(0, 1)])
    }
}

/// The impulse (and its moment about the centre of mass) of the liquid's
/// film on body `n`: on every face where one of its voxels lies against
/// another body's or a closed wall. The pressure there is the liquid's
/// around the body ([`Footprint::pressures`]), at the face's own depth, on
/// as much of the face as the body covers: in still water the film lifts
/// as much as the liquid it stands for.
fn film(d: &Dims, n: usize, afloat: &Afloat, placed: &[PlacedCollider], wet: &Wet) -> [f64; 6] {
    let mut sum = [0.0f64; 6];
    let Some(all) = Footprint::new(d, n, afloat, placed, wet) else {
        return sum;
    };
    let value = all.pressures();
    let area = face_impulse(d.dx);
    for (at, ijk) in all.cells().enumerate() {
        let Some(v) = value[at].filter(|_| all.inside[at]) else {
            continue;
        };
        for axis in 0..3 {
            for up in [false, true] {
                if !matches!(all.past(ijk, axis, up), Past::Shut) {
                    continue;
                }
                let way = if up { 0.5 * d.dx } else { -0.5 * d.dx };
                let at_face = (v + f64::from(wet.fall[axis] * way)).max(0.0);
                // A voxel the projection gave a pressure has pushed the
                // body with it through its other faces already, as if
                // this face were open: the film closes it.
                let c = d.cell(ijk[0], ijk[1], ijk[2]);
                let solved = if wet.done.unknown[c] {
                    wet.done.pressure[c]
                } else {
                    0.0
                };
                let v = at_face - solved;
                let mut face = ijk;
                face[axis] += usize::from(up);
                let share = f64::from(all.covered(axis, ijk));
                if v == 0.0 || share <= 0.0 {
                    continue;
                }
                // The film pushes the body off what it lies against.
                let mut push = Vector::ZERO;
                push[axis] = if up { -1.0 } else { 1.0 };
                let centre =
                    vector(d.world(Dims::node_offset(Some(axis)), face[0], face[1], face[2]));
                let turn = (centre - afloat.com[n]).cross(push);
                let add = [push.x, push.y, push.z, turn.x, turn.y, turn.z];
                for (s, a) in sum.iter_mut().zip(add) {
                    *s += v * share * area * f64::from(a);
                }
            }
        }
    }
    sum
}

/// Hands the carried bodies the impulses the pressure gave them over `dt`
/// seconds (the film's too), and gives the faces and colliders they own
/// the velocity the bodies have afterwards, which is the one the pressure
/// was solved for.
pub(super) fn take_pressure(
    d: &Dims,
    afloat: &mut Afloat,
    wet: &Wet,
    (faces, placed): (&mut SolidFaces, &mut [PlacedCollider]),
    dt: f32,
) {
    if afloat.is_empty() {
        return;
    }
    let films: Vec<[f64; 6]> = (0..afloat.carried.len())
        .map(|n| film(d, n, afloat, placed, wet))
        .collect();
    let impulses = (wet.done.impulses.iter().zip(&films))
        .map(|(i, f)| [0, 1, 2, 3, 4, 5].map(|k| i[k] + f[k]));
    for (c, i) in afloat.carried.iter_mut().zip(impulses) {
        let i = i.map(|v| v as f32);
        let (push, spin) = (Vector::new(i[0], i[1], i[2]), Vector::new(i[3], i[4], i[5]));
        if push.is_finite() && spin.is_finite() && (push != Vector::ZERO || spin != Vector::ZERO) {
            c.take_push(push, spin, dt);
        }
    }
    let of: Vec<Option<usize>> = placed.iter().map(|p| afloat.of(p)).collect();
    for (p, n) in placed.iter_mut().zip(&of) {
        if let Some(n) = *n {
            let (linear, angular) = afloat.carried[n].velocity();
            (p.centre, p.linear, p.angular) = (afloat.com[n], linear, angular);
        }
    }
    for axis in 0..3 {
        let size = d.face_size(axis);
        for (face, &owner) in faces.owner[axis].iter().enumerate() {
            if owner == NO_BODY || of[owner as usize].is_none() {
                continue;
            }
            let ijk = [
                face % size[0],
                (face / size[0]) % size[1],
                face / (size[0] * size[1]),
            ];
            let body = &placed[owner as usize];
            faces.velocity[axis][face] = crate::flip_level::body_velocity(body, d, ijk, axis);
        }
    }
}
