//! Sand, snow, soil and slurry push the rigid bodies they touch
//! (`MpmDesc::push_bodies`).
//!
//! The rigid solver steps a frame first, as if there were no material.
//! While the material then steps through the frame, each dynamic body near
//! it follows the solver's path plus what the material has pushed it off
//! that path so far. Every material substep, the grid nodes inside the
//! body and the body itself meet like one inelastic collision: the body's
//! new velocity is solved together with theirs (a 6 by 6 system), so a
//! light body in heavy sand stays stable, and what the nodes lose in
//! momentum the body gains. At the end of the frame the solver's body is
//! moved to where the material left it, and goes on from there.
//!
//! Own design; the contact rule (an inside node may not move further in,
//! with Coulomb friction) is the one-way path's.

use parry3d::math::{Matrix, Rotation, Vector};
use rapier3d::math::Pose as RPose;
use rapier3d::parry::bounding_volume::{Aabb, BoundingVolume};
use rayon::prelude::*;

use super::{
    Grid, MpmCollider, MpmRun, MpmWorld, Posed, Reached, State, THIN_DEPTH_CELLS, TINY, coulomb,
};
use crate::avbd_math::{System6, outer, rotation_between, turned};
use crate::mpm::MpmFrame;
use crate::rapier_solver::rapier_pose;
use crate::results::FrameState;
use crate::setup::BodyId;

/// A dynamic rigid body the material may push, as the rigid solver left it
/// at the end of the frame.
#[derive(Clone, Debug)]
pub struct Mover {
    /// The bodies that move as one (a bonded compound's pieces), never
    /// empty.
    pub members: Vec<BodyId>,
    pub mass: f32,
    /// World space.
    pub com: Vector,
    /// From there to the first member's own centre of mass, whose velocity
    /// a [`FrameState`] gives.
    pub arm: Vector,
    pub inertia: Matrix,
    pub linear: Vector,
    pub angular: Vector,
    pub asleep: bool,
    /// How many steps a frame the solver moves bodies in.
    pub steps: u32,
    /// Where it touches other bodies ([`find_supports`]).
    pub supports: Vec<Support>,
}

/// Where a mover touches another body, which the material may not push it
/// into.
#[derive(Clone, Copy, Debug)]
pub struct Support {
    other: BodyId,
    at: Vector,
    /// Towards the other body.
    normal: Vector,
    /// Between the two, metres.
    gap: f32,
    /// How hard the solver presses them together, newtons, and their
    /// friction.
    pub(crate) force: f32,
    friction: f32,
}

/// A point where two bodies of a solver touch.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Meeting {
    pub bodies: [BodyId; 2],
    /// On the surface of each.
    pub points: [Vector; 2],
    /// From the first to the second.
    pub normal: Vector,
    /// How hard they press on each other, newtons.
    pub force: f32,
    pub friction: f32,
}

/// Gives every mover the meetings it is part of.
pub(crate) fn find_supports(movers: &mut [Mover], meetings: impl Iterator<Item = Meeting>) {
    let mut of: Vec<(BodyId, usize)> = (movers.iter().enumerate())
        .flat_map(|(i, m)| m.members.iter().map(move |&b| (b, i)))
        .collect();
    of.sort_unstable();
    let mover = |b: BodyId| (of.binary_search_by_key(&b, |o| o.0).ok()).map(|i| of[i].1);
    for m in meetings {
        let [a, b] = m.bodies.map(mover);
        if a == b {
            continue;
        }
        let gap = (m.points[1] - m.points[0]).dot(m.normal);
        for (side, normal) in [(0, m.normal), (1, -m.normal)] {
            if let Some(i) = [a, b][side] {
                movers[i].supports.push(Support {
                    other: m.bodies[1 - side],
                    at: m.points[side],
                    normal,
                    gap,
                    force: m.force.max(0.0),
                    friction: m.friction,
                });
            }
        }
    }
}

/// How far the material moved a body off the rigid solver's result.
#[derive(Clone, Copy, Debug)]
pub struct Pushed {
    /// The first of the mover's members.
    pub body: BodyId,
    /// Of its centre of mass.
    pub shift: Vector,
    /// About its centre of mass.
    pub turn: Rotation,
    pub linear: Vector,
    pub angular: Vector,
}

impl Pushed {
    /// Where something at `pose` that moves with the body ends up, its
    /// centre of mass having been at `com`.
    pub fn moved(&self, com: Vector, pose: RPose) -> RPose {
        RPose::from_parts(
            com + self.shift + self.turn * (pose.translation - com),
            (self.turn * pose.rotation).normalize(),
        )
    }
}

/// The longest automatic substep while bodies are carried, seconds. A body
/// resting on position-based sand sways for good with the long substeps
/// that solver otherwise takes.
pub(super) const LONGEST_STEP: f32 = 1.0 / 480.0;
/// A sleeping body wakes when the material pushes it with more than this
/// share of its weight.
const WAKE_SHARE: f32 = 0.25;
/// How much heavier than the body and what pushes it a support is.
const SUPPORT_STIFFNESS: f32 = 1.0e3;
/// Two surfaces sliding on each other slower than this stick, m/s.
const STICK_SPEED: f32 = 0.02;
/// Rounds over the supports for their friction.
const GRIP_ROUNDS: usize = 4;
/// At most this many tries at which supports hold.
const SUPPORT_ROUNDS: usize = 8;

/// A mover while the material steps through a frame.
pub(crate) struct Carried {
    mover: Mover,
    /// Centre of mass, velocities and the first member's turn at the
    /// start of the frame.
    com: Vector,
    linear: Vector,
    angular: Vector,
    turn_path: Vector,
    /// What the solver's path has besides its velocities (m/s, rad/s).
    drift: Vector,
    angular_drift: Vector,
    /// The material's part so far.
    shift: Vector,
    turn: Rotation,
    dv: Vector,
    dw: Vector,
    /// How it moves right now.
    v: Vector,
    w: Vector,
    /// Impulse taken this frame, and how much of it wakes the body.
    impulse: Vector,
    wakes_at: f32,
    /// Impulse handed on at each of the mover's supports.
    loads: Vec<f32>,
    /// Whether a push off its supports first has to take the solver's
    /// own press off them (liquid: what rests on the floor lifts only
    /// when the water carries more than its weight). Sand never lifts,
    /// so it doesn't ask.
    unloads: bool,
}

/// A grid node or a material point inside a carried body.
struct Touch {
    index: usize,
    /// Where a node is on the lattice.
    at: [usize; 3],
    normal: Vector,
    /// From the body's centre of mass.
    arm: Vector,
    mass: f32,
    v: Vector,
}

/// `a × ·` as a matrix.
fn cross_matrix(a: Vector) -> Matrix {
    Matrix::from_cols(
        Vector::new(0.0, a.z, -a.y),
        Vector::new(-a.z, 0.0, a.x),
        Vector::new(a.y, -a.x, 0.0),
    )
}

/// How far through its frame's velocity change a solver with `steps` steps
/// is at `t`, and the same summed up over time (both 0 to 1): it changes
/// velocity at the start of each step, then moves.
fn ramp(t: f32, steps: u32) -> (f32, f32) {
    let s = steps.max(1) as f32;
    let whole = (t * s).floor().min(s - 1.0);
    let part = t * s - whole;
    let moved = (0.5 * whole * (whole + 1.0) + part * (whole + 1.0)) / (s * s);
    ((whole + 1.0) / s, moved)
}

impl Carried {
    fn new(
        mover: Mover,
        (before, now): (&FrameState, &FrameState),
        seconds: f32,
        wakes_at: f32,
    ) -> Option<Carried> {
        let first = mover.members[0];
        let (a, b) = (before.body(first)?, now.body(first)?);
        let (pa, pb) = (rapier_pose(a.pose), rapier_pose(b.pose));
        let com = pa.transform_point(pb.inverse_transform_point(mover.com));
        let angular = Vector::from_array(a.velocity.angular);
        let arm = pa.rotation * (pb.rotation.inverse() * mover.arm);
        let linear = Vector::from_array(a.velocity.linear) - angular.cross(arm);
        let (_, moved) = ramp(1.0, mover.steps);
        let path = (linear + (mover.linear - linear) * moved) * seconds;
        let turn_path = rotation_between(pa.rotation, pb.rotation);
        let turned_by = (angular + (mover.angular - angular) * moved) * seconds;
        Some(Carried {
            com,
            linear,
            angular,
            turn_path,
            drift: (mover.com - com - path) / seconds,
            angular_drift: (turn_path - turned_by) / seconds,
            shift: Vector::ZERO,
            turn: Rotation::IDENTITY,
            dv: Vector::ZERO,
            dw: Vector::ZERO,
            v: linear,
            w: angular,
            impulse: Vector::ZERO,
            wakes_at,
            loads: vec![0.0; mover.supports.len()],
            unloads: false,
            mover,
        })
    }

    /// Where its centre of mass is and how it moves at `t` through the
    /// frame.
    fn motion(&self, t: f32, seconds: f32) -> (Vector, Vector, Vector) {
        let (speed, moved) = ramp(t, self.mover.steps);
        let change = self.mover.linear - self.linear;
        let path = (self.linear * t + change * moved + self.drift * t) * seconds;
        (
            self.com + path + self.shift,
            self.linear + change * speed + self.drift + self.dv,
            self.angular
                + (self.mover.angular - self.angular) * speed
                + self.angular_drift
                + self.dw,
        )
    }

    /// Meets all of `touches` at once: each one's velocity afterwards, the
    /// body taking what they lose.
    fn exchange(&mut self, touches: &[Touch], friction: f32, dt: f32) -> Vec<Vector> {
        let (v, w) = if self.mover.asleep {
            (self.v, self.w)
        } else {
            let (sys, push, spin) = together(&self.mover, touches, self.v, self.w, friction);
            let solved = self.held(sys, push, spin, dt);
            solved.map_or((self.v, self.w), |(v, w, _)| (v, w))
        };
        let (mut push, mut spin) = (Vector::ZERO, Vector::ZERO);
        let after = (touches.iter())
            .map(|t| {
                let after = coulomb(t.v, v + w.cross(t.arm), t.normal, friction);
                let lost = (t.v - after) * t.mass;
                push += lost;
                spin += t.arm.cross(lost);
                after
            })
            .collect();
        self.take(push, spin, dt);
        after
    }

    /// Takes an impulse `push` with moment `spin` about the centre of mass,
    /// and hands on what would push it into its supports.
    fn take(&mut self, push: Vector, spin: Vector, dt: f32) {
        self.impulse += push;
        if self.mover.asleep {
            // From the next substep on it moves.
            self.mover.asleep = self.impulse.length() <= self.wakes_at;
            return;
        }
        let m = &self.mover;
        let alone = System6 {
            lin: Matrix::from_diagonal(Vector::splat(m.mass)),
            ang: m.inertia,
            cross: Matrix::ZERO,
        };
        let (push, spin) = (self.v * m.mass + push, m.inertia * self.w + spin);
        let Some((v, w, loads)) = self.held(alone, push, spin, dt) else {
            return;
        };
        let (v, w) = self.gripped(v, w, &loads, dt);
        self.dv += v - self.v;
        self.dw += w - self.w;
        (self.v, self.w) = (v, w);
        for (sum, load) in self.loads.iter_mut().zip(loads) {
            *sum += load;
        }
    }

    /// `v` and `w` after the friction at the supports has kept the body
    /// from being pushed along them, as far as it can.
    fn gripped(&self, mut v: Vector, mut w: Vector, loads: &[f32], dt: f32) -> (Vector, Vector) {
        let m = &self.mover;
        let (path_v, path_w) = (self.v - self.dv, self.w - self.dw);
        let light = m.inertia.inverse();
        let mut used = vec![Vector::ZERO; m.supports.len()];
        for _ in 0..GRIP_ROUNDS {
            for ((s, &load), used) in m.supports.iter().zip(loads).zip(&mut used) {
                let arm = s.at - m.com;
                let along = |v: Vector| v - s.normal * v.dot(s.normal);
                // What presses them in the solver grips too, unless it is
                // busy braking a slide.
                let slides = along(path_v + path_w.cross(arm)).length() > STICK_SPEED;
                let press = if slides { load } else { load + s.force * dt };
                let off = along(v - path_v + (w - path_w).cross(arm));
                let speed = off.length();
                if press <= 0.0 || speed <= TINY {
                    continue;
                }
                let way = off / speed;
                let lever = arm.cross(way);
                let mass = 1.0 / (1.0 / m.mass + lever.dot(light * lever));
                let most = s.friction * press;
                let next = (*used - way * (mass * speed)).clamp_length_max(most);
                let push = next - *used;
                *used = next;
                v += push / m.mass;
                w += light * arm.cross(push);
            }
        }
        (v, w)
    }

    /// Solves `sys` for the body's velocity so that the material doesn't
    /// push it into what it touches, with the impulse each support takes.
    fn held(
        &self,
        sys: System6,
        push: Vector,
        spin: Vector,
        dt: f32,
    ) -> Option<(Vector, Vector, Vec<f32>)> {
        let supports = &self.mover.supports;
        // The velocity off the solver's path that just reaches the other
        // body by the end of the substep; on the path they already meet.
        let (path_v, path_w) = (self.v - self.dv, self.w - self.dw);
        let turned_by = rotation_between(Rotation::IDENTITY, self.turn);
        let limits: Vec<(Vector, f32)> = (supports.iter())
            .map(|s| {
                let arm = s.at - self.mover.com;
                let used = (self.shift + turned_by.cross(arm)).dot(s.normal);
                let path = (path_v + path_w.cross(arm)).dot(s.normal);
                (arm, path + (s.gap.max(0.0) - used).max(0.0) / dt)
            })
            .collect();
        let lin = sys.lin.x_axis.x + sys.lin.y_axis.y + sys.lin.z_axis.z;
        let hold = SUPPORT_STIFFNESS * lin / 3.0;
        // With `unloads`, the solver's own press on the supports (which
        // the path has in it) is taken off first and they hold anew what
        // it takes: however the solver shared a body's weight out among
        // its supports, a push lifts the body only when it beats all of
        // it. Their loads are then the change from the solver's.
        let press: Vec<f32> = (supports.iter())
            .map(|s| {
                if self.unloads {
                    s.force.max(0.0) * dt
                } else {
                    0.0
                }
            })
            .collect();
        let (mut push, mut spin) = (push, spin);
        for ((s, &(arm, _)), &press) in supports.iter().zip(&limits).zip(&press) {
            if press > 0.0 {
                push += s.normal * press;
                spin += arm.cross(s.normal) * press;
            }
        }
        let mut active = vec![false; supports.len()];
        let mut best = None;
        for _ in 0..SUPPORT_ROUNDS {
            let (mut all, mut b_lin, mut b_ang) = (sys, push, spin);
            for ((s, &(arm, limit)), _) in (supports.iter().zip(&limits))
                .zip(&active)
                .filter(|(_, a)| **a)
            {
                let held = outer(s.normal, s.normal) * hold;
                let cross = cross_matrix(arm);
                all.lin += held;
                all.cross += cross * held;
                all.ang += cross * held * cross.transpose();
                b_lin += s.normal * (hold * limit);
                b_ang += arm.cross(s.normal) * (hold * limit);
            }
            let (v, w) = all.solve(b_lin, b_ang)?;
            let over: Vec<f32> = (supports.iter().zip(&limits))
                .map(|(s, &(arm, limit))| (v + w.cross(arm)).dot(s.normal) - limit)
                .collect();
            let loads = (over.iter().zip(&active).zip(&press))
                .map(|((o, a), p)| if *a { (hold * o).max(0.0) - p } else { 0.0 - p })
                .collect();
            best = Some((v, w, loads));
            let next: Vec<bool> = over.iter().map(|o| *o > 0.0).collect();
            if next == active {
                break;
            }
            active = next;
        }
        best
    }

    /// What the frame did to it; `None` when the material left it alone.
    fn pushed(&self) -> Option<Pushed> {
        if self.impulse == Vector::ZERO || self.mover.asleep {
            return None;
        }
        let all = [self.shift, self.dv, self.dw];
        all.iter().all(|v| v.is_finite()).then(|| Pushed {
            body: self.mover.members[0],
            shift: self.shift,
            turn: self.turn,
            linear: self.dv,
            angular: self.dw,
        })
    }
}

impl MpmWorld {
    /// The impulse in a frame that wakes `m`.
    fn wakes_at(&self, m: &Mover) -> f32 {
        wake_impulse(m, self.gravity.length(), self.frame_seconds)
    }

    /// The movers near `points`, which the material may reach this frame.
    pub(super) fn carry(
        &self,
        run: &MpmRun,
        points: &MpmFrame,
        (before, now): (&FrameState, &FrameState),
        movers: &[Mover],
    ) -> Vec<Carried> {
        let d = &run.desc;
        if !(d.push_bodies && d.collide) || points.positions.is_empty() {
            return Vec::new();
        }
        let (mut lo, mut hi) = (Vector::INFINITY, Vector::NEG_INFINITY);
        let mut fastest = 0.0f32;
        for (p, v) in points.positions.iter().zip(&points.velocities) {
            let p = Vector::from_array(*p);
            (lo, hi) = (lo.min(p), hi.max(p));
            fastest = fastest.max(Vector::from_array(*v).length());
        }
        let fall = self.gravity.length() * d.gravity_scale.abs() * self.frame_seconds;
        let reach = 2.0 * (fastest + fall) * self.frame_seconds + 4.0 * d.cell_size;
        let around = Aabb::new(lo, hi).loosened(reach);
        movers
            .iter()
            .filter(|m| {
                self.colliders.iter().any(|c| {
                    m.members.contains(&c.body)
                        && [before, now].into_iter().any(|f| {
                            f.body(c.body).is_some_and(|b| {
                                let pose = rapier_pose(b.pose) * c.offset;
                                c.shape.compute_aabb(&pose).intersects(&around)
                            })
                        })
                })
            })
            .filter_map(|m| {
                let wakes_at = self.wakes_at(m);
                Carried::new(m.clone(), (before, now), self.frame_seconds, wakes_at)
            })
            .collect()
    }

    /// Splits what `pose_colliders` posed into the bodies the material
    /// can't push and, by carried body, those it can, where they are now.
    pub(super) fn pose_carried(
        &self,
        carried: &mut [Carried],
        before: &FrameState,
        t: f32,
        posed: &mut Vec<Posed>,
    ) -> Vec<Vec<Posed>> {
        if carried.is_empty() {
            return Vec::new();
        }
        let mut own: Vec<Vec<Posed>> = carried.iter().map(|_| Vec::new()).collect();
        let mut rest = Vec::with_capacity(posed.len());
        for mut p in posed.drain(..) {
            let collider = &self.colliders[p.collider];
            let of = (carried.iter()).position(|c| c.mover.members.contains(&collider.body));
            let Some(n) = of else {
                rest.push(p);
                continue;
            };
            let c = &mut carried[n];
            let Some(start) = before.body(collider.body) else {
                rest.push(p);
                continue;
            };
            let (com, linear, angular) = c.motion(t, self.frame_seconds);
            let turn = c.turn * turned(Rotation::IDENTITY, c.turn_path * t);
            let at_start = rapier_pose(start.pose) * collider.offset;
            p.pose = RPose::from_parts(
                com + turn * (at_start.translation - c.com),
                turn * at_start.rotation,
            );
            p.aabb = collider.shape.compute_aabb(&p.pose);
            (p.origin, p.linear, p.angular) = (com, linear, angular);
            (c.v, c.w) = (linear, angular);
            own[n].push(p);
        }
        *posed = rest;
        own
    }

    /// The nodes inside carried bodies and the bodies exchange momentum.
    /// `kilos`: kilograms per unit of node mass.
    pub(super) fn meet(
        &self,
        (grid, reached): (&mut Grid, &Reached),
        carried: &mut [Carried],
        (own, fixed): (&[Vec<Posed>], &[Posed]),
        (friction, dt): (f32, f32),
        kilos: f32,
    ) {
        for (c, posed) in carried.iter_mut().zip(own) {
            if posed.is_empty() {
                continue;
            }
            let touches = grid.touches(reached, posed, &self.colliders, kilos);
            if touches.is_empty() {
                continue;
            }
            let after = c.exchange(&touches, friction, dt);
            let (lattice, nodes) = grid.split();
            for (t, mut after) in touches.iter().zip(after) {
                // What can't give way has the last word.
                after = lattice.walls(t.at, after, friction);
                if !fixed.is_empty() {
                    let at = lattice.position(t.at);
                    after = lattice.collide_node(at, after, friction, fixed, &self.colliders);
                }
                let node = &mut nodes[t.index];
                (node[0], node[1], node[2]) = (after.x, after.y, after.z);
            }
        }
    }

    /// Puts points that ended up inside carried bodies back on their
    /// surface, the bodies taking the momentum, and moves the bodies on.
    pub(super) fn move_carried(
        &self,
        run: &MpmRun,
        s: &mut State,
        carried: &mut [Carried],
        own: &[Vec<Posed>],
        dt: f32,
    ) {
        for (c, posed) in carried.iter_mut().zip(own) {
            let mut touches = Vec::new();
            for (i, x) in s.x.iter_mut().enumerate() {
                for p in posed {
                    let Some((point, normal)) = self.way_out(run, *x, p) else {
                        continue;
                    };
                    *x = point;
                    touches.push(Touch {
                        index: i,
                        at: [0; 3],
                        normal,
                        arm: point - p.origin,
                        mass: run.mass,
                        v: s.v[i],
                    });
                    break;
                }
            }
            let after = c.exchange(&touches, run.desc.friction, dt);
            for (t, v) in touches.iter().zip(after) {
                s.v[t.index] = v;
            }
            c.shift += c.dv * dt;
            c.turn = turned(c.turn, c.dw * dt);
        }
    }

    /// What the frame did to the carried bodies and, through them, to the
    /// movers they lean on.
    pub(super) fn pushes(&self, carried: &[Carried], movers: &[Mover]) -> Vec<Pushed> {
        pushes(carried, movers, |m| self.wakes_at(m))
    }
}

/// What a frame did to the carried bodies and, through them, to the movers
/// they lean on. `wakes_at`: the impulse in a frame that wakes a mover.
pub(crate) fn pushes(
    carried: &[Carried],
    movers: &[Mover],
    wakes_at: impl Fn(&Mover) -> f32,
) -> Vec<Pushed> {
    let mut out: Vec<Pushed> = (carried.iter()).filter_map(Carried::pushed).collect();
    for c in carried {
        for (s, &load) in c.mover.supports.iter().zip(&c.loads) {
            let Some(m) = movers.iter().find(|m| m.members.contains(&s.other)) else {
                continue;
            };
            if load <= 0.0 || (m.asleep && load <= wakes_at(m)) {
                continue;
            }
            let push = s.normal * load;
            let linear = push / m.mass;
            let angular = m.inertia.inverse() * (s.at - m.com).cross(push);
            if linear.is_finite() && angular.is_finite() {
                out.push(Pushed {
                    body: m.members[0],
                    shift: Vector::ZERO,
                    turn: Rotation::IDENTITY,
                    linear,
                    angular,
                });
            }
        }
    }
    out
}

/// What the liquid needs of a carried body (`flip_couple.rs`): the same
/// path, supports and waking as for sand, with the liquid's pressure in
/// place of the grid nodes' collisions.
impl Carried {
    /// `mover` at the start of the frame from `before` to `now`, or `None`
    /// when one of them doesn't have it. `wakes_at`: the impulse in a frame
    /// that wakes it.
    pub(crate) fn begin(
        mover: Mover,
        states: (&FrameState, &FrameState),
        seconds: f32,
        wakes_at: f32,
    ) -> Option<Carried> {
        let mut c = Carried::new(mover, states, seconds, wakes_at)?;
        c.unloads = true;
        Some(c)
    }

    pub(crate) fn mover(&self) -> &Mover {
        &self.mover
    }

    /// Where it is `t` through the frame: its centre of mass, the turn
    /// since the frame's start and its velocities. From here on the body
    /// moves like that until it is pushed.
    pub(crate) fn at(&mut self, t: f32, seconds: f32) -> (Vector, Rotation, Vector, Vector) {
        let (com, linear, angular) = self.motion(t, seconds);
        let turn = self.turn * turned(Rotation::IDENTITY, self.turn_path * t);
        (self.v, self.w) = (linear, angular);
        (com, turn, linear, angular)
    }

    /// Its centre of mass at the start of the frame.
    pub(crate) fn start(&self) -> Vector {
        self.com
    }

    /// How it moves right now.
    pub(crate) fn velocity(&self) -> (Vector, Vector) {
        (self.v, self.w)
    }

    /// Takes an impulse `push` with moment `spin` about the centre of mass
    /// over `dt` seconds; what it rests on holds it.
    pub(crate) fn take_push(&mut self, push: Vector, spin: Vector, dt: f32) {
        self.take(push, spin, dt);
    }

    /// What the material has changed of its velocity so far (linear,
    /// angular).
    pub(crate) fn changed(&self) -> (Vector, Vector) {
        (self.dv, self.dw)
    }

    /// Moves it off the solver's path at `linear` m/s and `angular` rad/s
    /// for `dt` seconds.
    pub(crate) fn move_by(&mut self, linear: Vector, angular: Vector, dt: f32) {
        self.shift += linear * dt;
        self.turn = turned(self.turn, angular * dt);
    }
}

/// The impulse in a frame of `seconds` that wakes `m` under `gravity`
/// m/s².
pub(crate) fn wake_impulse(m: &Mover, gravity: f32, seconds: f32) -> f32 {
    WAKE_SHARE * m.mass * gravity * seconds
}

/// The bodies after `pushes`, as the next material meets them.
pub(crate) fn move_on(pushes: &[Pushed], movers: &mut [Mover], now: &mut FrameState) {
    for p in pushes {
        let Some(m) = movers.iter_mut().find(|m| m.members[0] == p.body) else {
            continue;
        };
        for b in &mut now.bodies {
            if m.members.contains(&b.id) {
                let pose = p.moved(m.com, rapier_pose(b.pose));
                let q = pose.rotation;
                b.pose.position = pose.translation.to_array();
                b.pose.rotation = [q.x, q.y, q.z, q.w];
            }
        }
        let turn = Matrix::from_quat(p.turn);
        m.com += p.shift;
        m.arm = p.turn * m.arm;
        m.inertia = turn * m.inertia * turn.transpose();
        m.linear += p.linear;
        m.angular += p.angular;
        m.asleep = false;
    }
}

/// The system for the velocity of a body with what it touches, all meeting
/// at once. What the contact holds (or friction keeps from sliding) end with the
/// body; sliding ones only across its surface.
fn together(
    m: &Mover,
    touches: &[Touch],
    v0: Vector,
    w0: Vector,
    friction: f32,
) -> (System6, Vector, Vector) {
    let mut sys = System6 {
        lin: Matrix::from_diagonal(Vector::splat(m.mass)),
        ang: m.inertia,
        cross: Matrix::ZERO,
    };
    let (mut push, mut spin) = (v0 * m.mass, m.inertia * w0);
    for t in touches {
        let relative = t.v - (v0 + w0.cross(t.arm));
        let into = relative.dot(t.normal);
        if into >= 0.0 {
            continue;
        }
        let slide = (relative - t.normal * into).length();
        let held = if slide <= -friction * into {
            Matrix::IDENTITY
        } else {
            outer(t.normal, t.normal)
        } * t.mass;
        let arm = cross_matrix(t.arm);
        sys.lin += held;
        sys.cross += arm * held;
        sys.ang += arm * held * arm.transpose();
        push += held * t.v;
        spin += arm * held * t.v;
    }
    (sys, push, spin)
}

impl Grid {
    /// The reached nodes with mass inside the posed colliders of one body,
    /// in grid order, each with the first collider's normal.
    fn touches(
        &self,
        reached: &Reached,
        posed: &[Posed],
        colliders: &[MpmCollider],
        kilos: f32,
    ) -> Vec<Touch> {
        let lattice = self.lattice();
        let Some(around) = (posed.iter().map(|p| p.aabb)).reduce(|a, b| a.merged(&b)) else {
            return Vec::new();
        };
        let around = around.loosened(THIN_DEPTH_CELLS * self.dx);
        let planes = |a: usize| -> Vec<usize> {
            (0..self.size[a])
                .filter(|&n| {
                    let cells = self.axes[a].on_lattice(n) as i64 - self.lead[a] as i64;
                    let at = self.origin[a] + cells as f32 * self.dx;
                    at >= around.mins[a] && at <= around.maxs[a]
                })
                .collect()
        };
        let (xs, ys, zs) = (planes(0), planes(1), planes(2));
        let [nx, ny, _] = self.size;
        let find = |k: usize| -> Vec<Touch> {
            let mut out = Vec::new();
            for &j in &ys {
                let row = k * ny + j;
                for &i in &xs {
                    let node = row * nx + i;
                    let [x, y, z, mass] = self.nodes[node];
                    if !reached.has(row, i) || mass <= 0.0 {
                        continue;
                    }
                    let at = lattice.on_lattice([i, j, k]);
                    let position = lattice.position(at);
                    let normal = (posed.iter())
                        .find_map(|p| lattice.node_normal(position, p, &colliders[p.collider]));
                    if let Some(normal) = normal {
                        out.push(Touch {
                            index: node,
                            at,
                            normal,
                            arm: position - posed[0].origin,
                            mass: mass * kilos,
                            v: Vector::new(x, y, z),
                        });
                    }
                }
            }
            out
        };
        // Each layer on its own core, put together in order.
        zs.par_iter().flat_map_iter(|&k| find(k)).collect()
    }
}
