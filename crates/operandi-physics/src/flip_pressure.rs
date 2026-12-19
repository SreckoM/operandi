//! The FLIP liquid's pressure projection, finer than whole voxels.
//!
//! The smoke's projection (`smoke_pressure.rs`) treats a voxel as all
//! liquid or all air and a face as all open or all blocked. The liquid
//! gets its own, which differs in four ways:
//!
//! * **Ghost-fluid free surface** (Gibou et al. 2002, "A Second-Order-
//!   Accurate Symmetric Discretization of the Poisson Equation on
//!   Irregular Domains"; Enright, Nguyen, Gibou and Fedkiw 2003): where a
//!   liquid voxel meets air, the surface's pressure is set where the level
//!   set crosses between the two centres (`flip_level.rs`), not at the air
//!   voxel's centre. Waves and drops stop stepping along the voxel faces.
//! * **Partly open faces** (Batty, Bertails and Bridson 2007): a face's
//!   flow counts by the share of it outside the bodies, so liquid runs
//!   along slopes and round bodies instead of down voxel stairs, and
//!   doesn't stick in corners.
//! * **Surface tension** (optional): the surface's pressure is the
//!   tension times its curvature instead of zero, in the same ghost-fluid
//!   step (as in Enright et al.'s and Bridson's treatment).
//! * **Volume correction**: voxels deep inside the liquid holding more than
//!   their share of particles get a little outflow to aim for, so the
//!   liquid spreads back out instead of slowly losing volume (the idea of
//!   density-based correction, e.g. Kugelstadt et al. 2019, "Implicit
//!   Density Projection for Volume Conserving Liquids", in its simplest
//!   form: a target divergence).
//!
//! * **Bodies the liquid pushes** (optional, `flip_couple.rs`; Batty,
//!   Bertails and Bridson 2007, section 4): such a body's velocity is
//!   solved together with the pressure. What the pressure on its covered
//!   faces does to it within the step counts in every voxel's flow, which
//!   adds a low-rank term per body to the system, so even a light body
//!   in heavy liquid stays stable.
//!
//! The system stays symmetric and positive, solved by conjugate gradients
//! with a modified incomplete Cholesky preconditioner (MIC(0), Bridson and
//! Müller-Fischer's 2007 course notes) per slab of [`SLAB_LAYERS`] Z
//! layers so it runs on every core; slab and sum block sizes don't depend
//! on the thread count, so the same input gives the same bits anywhere.
//! As in the smoke, the pressure has the step's length over the density
//! folded in: a face's velocity changes by the pressure difference over
//! the voxel size.

use rayon::prelude::*;

use crate::flip::FlipDesc;
use crate::flip_grid::{Faces, cell_of};
use crate::flip_level::crossing;
use crate::smoke_advect::{Dims, par_map};

/// Z layers per slab of the preconditioner.
const SLAB_LAYERS: usize = 8;
/// Voxels per block of a sum.
const SUM_BLOCK: usize = 4096;
/// kg/m³: what a floater weighs against (water, as for the forces).
const LIQUID_DENSITY: f64 = 1000.0;
/// MIC(0)'s tuning and safety, as for the smoke.
const MIC_TUNING: f64 = 0.97;
const MIC_SAFETY: f64 = 0.25;
/// How far from the voxel face, as a share of the way between centres, the
/// surface is still put on the face (see [`settle`]).
const SURFACE_DEADBAND: f32 = 0.15;
/// The surface is never put closer than this share of the way to a liquid
/// voxel's centre: closer would give that voxel an enormous weight for no
/// visible gain (Gibou et al. use a similar floor).
const MIN_CROSSING: f32 = 0.01;

/// Everything the projection needs besides the velocity.
pub(crate) struct LiquidBoundary<'a> {
    /// Voxels with a pressure unknown: the liquid, and solid voxels next to
    /// it (so a partly open face into a body isn't taken for air).
    pub liquid: &'a [bool],
    /// The liquid's level set at the voxel centres, metres.
    pub phi: &'a [f32],
    /// Each face's open share (0 shut, 1 open) and the velocity of what
    /// covers the rest.
    pub open: &'a Faces,
    pub solid_velocity: &'a Faces,
    /// The domain walls that are closed (shut faces in `open` too).
    pub closed: [bool; 6],
    /// The surface's pressure per voxel (tension times curvature, folded
    /// like the pressure), used where the surface crosses next to it.
    pub surface_pressure: Option<&'a [f32]>,
    /// Extra outflow to aim for per voxel, m/s (the volume correction).
    pub target: Option<&'a [f32]>,
    /// The bodies the liquid pushes; their velocity in `solid_velocity`
    /// is the one before the pressure acts.
    pub floaters: &'a [Floater],
}

/// A body the liquid pushes, as the projection sees it.
pub(crate) struct Floater {
    /// Per voxel with a face the body covers: what the body's velocity
    /// (linear, then angular about its centre of mass) adds to the voxel's
    /// weighted outflow. Voxel order.
    pub rows: Vec<(u32, [f64; 6])>,
    /// What an impulse (linear, then its moment about the centre of mass)
    /// changes of that velocity: the inverse of its mass and inertia.
    /// All zero for a body that takes the pressure without giving way.
    pub light: [[f64; 6]; 6],
}

impl Floater {
    /// The pressure's pull on the body, summed over its voxels: an
    /// impulse (and moment) once times the liquid's density and a face's
    /// area.
    fn pull(&self, p: &[f64], unknown: &[bool]) -> [f64; 6] {
        let mut sum = [0.0f64; 6];
        for (c, row) in &self.rows {
            let c = *c as usize;
            if unknown[c] {
                for (s, r) in sum.iter_mut().zip(row) {
                    *s += r * p[c];
                }
            }
        }
        sum
    }

    /// The body's change of velocity for a pull, per unit of `scale`.
    fn gives(&self, pull: [f64; 6]) -> [f64; 6] {
        self.light
            .map(|row| row.iter().zip(&pull).map(|(l, g)| l * g).sum())
    }
}

/// What a projection did besides changing the velocity.
pub(crate) struct Projected {
    /// Conjugate gradient iterations taken.
    #[cfg_attr(not(test), allow(dead_code))]
    pub iterations: u32,
    /// Per floater, the impulse the pressure gave it and its moment about
    /// the centre of mass (N·s and N·m·s).
    pub impulses: Vec<[f64; 6]>,
    /// The pressure per voxel (folded, as solved) and which voxels have
    /// one; only kept with floaters.
    pub pressure: Vec<f64>,
    pub unknown: Vec<bool>,
}

/// A face's index in its axis's face grid, from the voxel below it.
fn face_index(d: &Dims, axis: usize, ijk: [usize; 3]) -> usize {
    let s = d.face_size(axis);
    ijk[0] + s[0] * (ijk[1] + s[1] * ijk[2])
}

/// What lies past one face of a liquid voxel.
enum Past {
    /// Another unknown.
    Unknown,
    /// Air: the surface crosses at this share of the way, with this
    /// pressure.
    Surface { theta: f32, pressure: f32 },
}

/// The neighbour of voxel `c` (at `ijk`) across `axis` (`up` or down), as
/// the solve sees it; `None` past a closed wall.
fn past(
    d: &Dims,
    b: &LiquidBoundary,
    c: usize,
    ijk: [usize; 3],
    axis: usize,
    up: bool,
) -> Option<Past> {
    let at = ijk[axis];
    let beyond = if up { at + 1 >= d.n[axis] } else { at == 0 };
    if beyond {
        return (!b.closed[2 * axis + usize::from(up)]).then_some(Past::Surface {
            theta: 1.0,
            pressure: 0.0,
        });
    }
    let mut m = ijk;
    m[axis] = if up { at + 1 } else { at - 1 };
    let m = d.cell(m[0], m[1], m[2]);
    if b.liquid[m] {
        return Some(Past::Unknown);
    }
    let theta = settle(crossing(b.phi[c], b.phi[m])).clamp(MIN_CROSSING, 1.0);
    let pressure = b
        .surface_pressure
        .map_or(0.0, |s| s[c] + theta * (s[m] - s[c]));
    Some(Past::Surface { theta, pressure })
}

/// The crossing with the particles' jitter taken out: within
/// [`SURFACE_DEADBAND`] of the voxel face (half way) it is the face, and
/// past that it moves on continuously to the level set's own crossing at
/// the centres. The level set of jittered particles wanders about a tenth
/// of a voxel from column to column even on still water; taken as it is,
/// that much uneven surface keeps a still pool stirring (a few hundredths
/// of a voxel of head drive centimetres a second). Drops, thin sheets and
/// a surface well inside a voxel still get their own crossing.
fn settle(theta: f32) -> f32 {
    let band = SURFACE_DEADBAND;
    let off = theta - 0.5;
    let past = (off.abs() - band).max(0.0);
    0.5 + off.signum() * past * 0.5 / (0.5 - band)
}

/// The open share of the face of voxel `ijk` across `axis`.
fn open_share(d: &Dims, b: &LiquidBoundary, ijk: [usize; 3], axis: usize, up: bool) -> f32 {
    let mut f = ijk;
    if up {
        f[axis] += 1;
    }
    b.open[axis][face_index(d, axis, f)]
}

/// The weighted Poisson system over the liquid voxels.
struct System<'a> {
    unknown: Vec<bool>,
    diag: Vec<f64>,
    /// Per voxel, the weight of its link to the next voxel along x, y and
    /// z (zero for none).
    link: Vec<[f64; 3]>,
    rhs: Vec<f64>,
    stride: [usize; 3],
    /// Some voxel touches air or an open wall, so the pressure is pinned.
    pinned: bool,
    /// The bodies whose velocity is solved along, and a voxel of liquid's
    /// mass, kg: with it a floater's `light` is in the system's units.
    floaters: &'a [Floater],
    voxel_mass: f64,
}

/// The weighted outflow of voxel `c`: each face's velocity counted by its
/// open share, the covering body's by the rest.
fn outflow(d: &Dims, vel: &Faces, b: &LiquidBoundary, ijk: [usize; 3]) -> f64 {
    let mut out = 0.0f64;
    for axis in 0..3 {
        for up in [false, true] {
            let mut f = ijk;
            if up {
                f[axis] += 1;
            }
            let face = face_index(d, axis, f);
            let w = b.open[axis][face];
            let flow = w * vel[axis][face] + (1.0 - w) * b.solid_velocity[axis][face];
            out += if up {
                f64::from(flow)
            } else {
                -f64::from(flow)
            };
        }
    }
    out
}

impl<'a> System<'a> {
    fn new(d: &Dims, vel: &Faces, b: &LiquidBoundary<'a>) -> System<'a> {
        let n = d.n;
        let stride = [1, n[0], n[0] * n[1]];
        let dx = f64::from(d.dx);
        let rows = par_map(d.cells(), |c| {
            if !b.liquid[c] {
                return (0.0, [0.0; 3], 0.0, false);
            }
            let ijk = [c % n[0], (c / n[0]) % n[1], c / (n[0] * n[1])];
            let mut diag = 0.0f64;
            let mut link = [0.0f64; 3];
            let mut rhs = 0.0f64;
            let mut pinned = false;
            for (axis, link) in link.iter_mut().enumerate() {
                for up in [false, true] {
                    let w = f64::from(open_share(d, b, ijk, axis, up));
                    if w == 0.0 {
                        continue;
                    }
                    match past(d, b, c, ijk, axis, up) {
                        None => {}
                        Some(Past::Unknown) => {
                            diag += w;
                            if up {
                                *link = w;
                            }
                        }
                        Some(Past::Surface { theta, pressure }) => {
                            let k = w / f64::from(theta);
                            diag += k;
                            rhs += k * f64::from(pressure);
                            pinned = true;
                        }
                    }
                }
            }
            let target = b.target.map_or(0.0, |t| f64::from(t[c]));
            rhs -= dx * (outflow(d, vel, b, ijk) - target);
            (diag, link, rhs, pinned)
        });
        let pinned = rows.iter().any(|r| r.3);
        let unknown: Vec<bool> = rows.iter().map(|r| r.0 > 0.0).collect();
        let mut sys = System {
            diag: rows.iter().map(|r| r.0).collect(),
            link: rows.iter().map(|r| r.1).collect(),
            rhs: rows
                .iter()
                .map(|r| if r.0 > 0.0 { r.2 } else { 0.0 })
                .collect(),
            unknown,
            stride,
            pinned,
            floaters: b.floaters,
            voxel_mass: LIQUID_DENSITY * dx * dx * dx,
        };
        // A link to a voxel that got no unknown (shut all round) is no link.
        for (c, (link, diag)) in sys.link.iter_mut().zip(sys.diag.iter_mut()).enumerate() {
            for (w, step) in link.iter_mut().zip(stride) {
                if *w != 0.0 && !sys.unknown.get(c + step).copied().unwrap_or(false) {
                    *diag -= *w;
                    *w = 0.0;
                }
            }
        }
        sys
    }

    /// The weight of the link from `c` to the voxel before it along `a`.
    fn before(&self, c: usize, a: usize) -> f64 {
        if c < self.stride[a] || (c / self.stride[a]).is_multiple_of(self.size_along(a)) {
            return 0.0;
        }
        self.link[c - self.stride[a]][a]
    }

    fn size_along(&self, a: usize) -> usize {
        match a {
            0 => self.stride[1],
            1 => self.stride[2] / self.stride[1],
            _ => usize::MAX,
        }
    }

    fn after(&self, c: usize, a: usize) -> f64 {
        self.link[c][a]
    }

    /// `out = A s`, a Z layer per task.
    fn apply(&self, s: &[f64], out: &mut [f64]) {
        let layer = self.stride[2].max(1);
        out.par_chunks_mut(layer).enumerate().for_each(|(l, out)| {
            for (k, o) in out.iter_mut().enumerate() {
                let c = l * layer + k;
                if !self.unknown[c] {
                    *o = 0.0;
                    continue;
                }
                let mut sum = self.diag[c] * s[c];
                for a in 0..3 {
                    let lo = self.before(c, a);
                    if lo != 0.0 {
                        sum -= lo * s[c - self.stride[a]];
                    }
                    let hi = self.after(c, a);
                    if hi != 0.0 {
                        sum -= hi * s[c + self.stride[a]];
                    }
                }
                *o = sum;
            }
        });
        // A floater gives way to the pressure on it, which lets liquid
        // out of (or into) every voxel it covers a face of. One thread, in
        // voxel order: the same bits anywhere.
        for f in self.floaters {
            let gives = f.gives(f.pull(s, &self.unknown));
            for (c, row) in &f.rows {
                let c = *c as usize;
                if self.unknown[c] {
                    let flow: f64 = row.iter().zip(&gives).map(|(r, g)| r * g).sum();
                    out[c] += self.voxel_mass * flow;
                }
            }
        }
    }

    fn slab(&self) -> usize {
        SLAB_LAYERS * self.stride[2].max(1)
    }

    /// Link weights MIC(0) sees: Z links that leave the slab are dropped
    /// (block Jacobi over slabs, still symmetric and positive).
    fn slab_before(&self, c: usize, a: usize) -> f64 {
        if a == 2 && c / self.slab() != c.saturating_sub(self.stride[2]) / self.slab() {
            return 0.0;
        }
        self.before(c, a)
    }

    fn slab_after(&self, c: usize, a: usize) -> f64 {
        if a == 2 && c / self.slab() != (c + self.stride[2]) / self.slab() {
            return 0.0;
        }
        self.after(c, a)
    }

    /// MIC(0)'s inverse square roots of the factor's diagonal, per slab.
    fn preconditioner(&self) -> Vec<f64> {
        let mut precon = vec![0.0f64; self.diag.len()];
        let slab = self.slab();
        precon
            .par_chunks_mut(slab)
            .enumerate()
            .for_each(|(n, part)| {
                let base = n * slab;
                for k in 0..part.len() {
                    let c = base + k;
                    if !self.unknown[c] {
                        continue;
                    }
                    let mut e = self.diag[c];
                    for a in 0..3 {
                        let w = self.slab_before(c, a);
                        if w == 0.0 {
                            continue;
                        }
                        let m = c - self.stride[a];
                        let pm = part[m - base];
                        let others: f64 = (0..3)
                            .filter(|&b| b != a)
                            .map(|b| self.slab_after(m, b))
                            .sum();
                        e -= (w * pm).powi(2) + MIC_TUNING * w * others * pm * pm;
                    }
                    if e < MIC_SAFETY * self.diag[c] {
                        e = self.diag[c];
                    }
                    part[k] = 1.0 / e.sqrt();
                }
            });
        precon
    }

    /// `z = M⁻¹ r` by the two triangular sweeps, per slab.
    fn precondition(&self, precon: &[f64], r: &[f64], q: &mut [f64], z: &mut [f64]) {
        let slab = self.slab();
        q.par_chunks_mut(slab)
            .zip(z.par_chunks_mut(slab))
            .enumerate()
            .for_each(|(n, (q, z))| {
                let base = n * slab;
                for k in 0..q.len() {
                    let c = base + k;
                    if !self.unknown[c] {
                        q[k] = 0.0;
                        continue;
                    }
                    let mut t = r[c];
                    for a in 0..3 {
                        let w = self.slab_before(c, a);
                        if w != 0.0 {
                            let m = c - self.stride[a];
                            t += w * precon[m] * q[m - base];
                        }
                    }
                    q[k] = t * precon[c];
                }
                for k in (0..z.len()).rev() {
                    let c = base + k;
                    if !self.unknown[c] {
                        z[k] = 0.0;
                        continue;
                    }
                    let mut t = q[k];
                    for a in 0..3 {
                        let w = self.slab_after(c, a);
                        if w != 0.0 {
                            t += w * precon[c] * z[c + self.stride[a] - base];
                        }
                    }
                    z[k] = t * precon[c];
                }
            });
    }
}

fn dot(a: &[f64], b: &[f64]) -> f64 {
    let blocks: Vec<f64> = a
        .par_chunks(SUM_BLOCK)
        .zip(b.par_chunks(SUM_BLOCK))
        .map(|(a, b)| a.iter().zip(b).map(|(x, y)| x * y).sum())
        .collect();
    blocks.iter().sum()
}

fn max_abs(a: &[f64]) -> f64 {
    a.par_chunks(SUM_BLOCK)
        .map(|a| a.iter().fold(0.0, |m: f64, v| m.max(v.abs())))
        .reduce(|| 0.0, f64::max)
}

/// Solves `A p = b` by preconditioned conjugate gradients; returns the
/// iterations taken.
fn solve(sys: &System, p: &mut [f64], iterations: u32, tolerance: f64) -> u32 {
    let b = &sys.rhs;
    let n = b.len();
    let start = max_abs(b);
    if start == 0.0 {
        return 0;
    }
    let precon = sys.preconditioner();
    let mut r = b.clone();
    let mut q = vec![0.0; n];
    let mut z = vec![0.0; n];
    sys.precondition(&precon, &r, &mut q, &mut z);
    let mut s = z.clone();
    let mut sigma = dot(&z, &r);
    for iteration in 1..=iterations {
        sys.apply(&s, &mut z);
        let curvature = dot(&z, &s);
        if curvature <= 0.0 {
            return iteration;
        }
        let alpha = sigma / curvature;
        p.par_iter_mut()
            .zip(r.par_iter_mut())
            .zip(s.par_iter().zip(z.par_iter()))
            .for_each(|((p, r), (s, z))| {
                *p += alpha * s;
                *r -= alpha * z;
            });
        if max_abs(&r) <= tolerance * start {
            return iteration;
        }
        sys.precondition(&precon, &r, &mut q, &mut z);
        let next = dot(&z, &r);
        let beta = next / sigma;
        sigma = next;
        s.par_iter_mut()
            .zip(z.par_iter())
            .for_each(|(s, z)| *s = z + beta * *s);
    }
    iterations
}

/// Sets every shut face to the velocity of what shuts it.
pub(crate) fn enforce_shut(vel: &mut Faces, open: &Faces, solid_velocity: &Faces) {
    for axis in 0..3 {
        for (face, v) in vel[axis].iter_mut().enumerate() {
            if open[axis][face] == 0.0 {
                *v = solid_velocity[axis][face];
            }
        }
    }
}

/// The liquid voxels and the solid voxels beside them: a face partly open
/// into a body is liquid on both sides, not a free surface.
pub(crate) fn with_solid_neighbours(d: &Dims, liquid: &[bool], solid: &[bool]) -> Vec<bool> {
    let n = d.n;
    par_map(d.cells(), |c| {
        if liquid[c] {
            return true;
        }
        if !solid[c] {
            return false;
        }
        let ijk = [c % n[0], (c / n[0]) % n[1], c / (n[0] * n[1])];
        let stride = [1, n[0], n[0] * n[1]];
        (0..3).any(|a| {
            (ijk[a] > 0 && liquid[c - stride[a]]) || (ijk[a] + 1 < n[a] && liquid[c + stride[a]])
        })
    })
}

/// How hard the volume correction pushes: the share of a voxel's extra
/// particles' volume it aims to move out in one step. Tuned on the dam
/// break test: stronger spreads the liquid out past its own volume.
const VOLUME_RATE: f32 = 0.1;
/// Extra share a voxel may hold before it is corrected: with 8 particles a
/// voxel, one more or less is already an eighth, which is just noise.
const VOLUME_SLACK: f32 = 0.25;
/// The most extra share one voxel is corrected for.
const MAX_EXCESS: f32 = 1.0;

/// The volume correction's outflow targets, m/s: voxels deep inside the
/// liquid (every neighbour liquid, solid or a closed wall) holding more
/// than their share of particles (past [`VOLUME_SLACK`]) aim to push the
/// extra out over several steps; every other voxel aims for none.
pub(crate) fn volume_targets(
    d: &Dims,
    desc: &FlipDesc,
    positions: &[[f32; 3]],
    liquid: &[bool],
    solid: &[bool],
    h: f32,
) -> Vec<f32> {
    let mut count = vec![0u32; d.cells()];
    for p in positions {
        count[cell_of(d, *p)] += 1;
    }
    let n = d.n;
    let stride = [1, n[0], n[0] * n[1]];
    let share = desc.particles_per_cell as f32;
    let closed = desc.closed_walls;
    par_map(d.cells(), |c| {
        if !liquid[c] || h <= 0.0 {
            return 0.0;
        }
        let excess = (count[c] as f32 / share - 1.0 - VOLUME_SLACK).min(MAX_EXCESS);
        if excess <= 0.0 {
            return 0.0;
        }
        let ijk = [c % n[0], (c / n[0]) % n[1], c / (n[0] * n[1])];
        let deep = (0..3).all(|a| {
            let below = if ijk[a] > 0 {
                liquid[c - stride[a]] || solid[c - stride[a]]
            } else {
                closed[2 * a]
            };
            let above = if ijk[a] + 1 < n[a] {
                liquid[c + stride[a]] || solid[c + stride[a]]
            } else {
                closed[2 * a + 1]
            };
            below && above
        });
        if deep {
            VOLUME_RATE * excess * d.dx / h
        } else {
            0.0
        }
    })
}

/// Makes the liquid's velocity divergence-free (up to the volume
/// correction's targets): solves for the pressure and takes its gradient
/// off every open face next to liquid. The faces a floater covers keep
/// the velocity it had; the impulse it took is handed back.
pub(crate) fn project_liquid(
    d: &Dims,
    vel: &mut Faces,
    b: &LiquidBoundary,
    iterations: u32,
    tolerance: f32,
) -> Projected {
    enforce_shut(vel, b.open, b.solid_velocity);
    let mut sys = System::new(d, vel, b);
    let gives_way = |f: &Floater| f.light.iter().flatten().any(|l| *l != 0.0);
    if !sys.pinned && !b.floaters.iter().any(gives_way) {
        // Liquid filling a closed box: the pressure is free up to a
        // constant, and only a right-hand side summing to zero is solvable.
        // (A body that gives way sets the level itself: the pressure
        // rises until the body has made room.)
        let count = sys.unknown.iter().filter(|&&k| k).count().max(1) as f64;
        let mean = sys.rhs.iter().sum::<f64>() / count;
        for (r, &k) in sys.rhs.iter_mut().zip(&sys.unknown) {
            if k {
                *r -= mean;
            }
        }
    }
    let mut p = vec![0.0f64; d.cells()];
    let taken = solve(&sys, &mut p, iterations, f64::from(tolerance));
    subtract_gradient(d, vel, b, &sys.unknown, &p);
    // Folded pressure times density is pressure times the step; times a
    // face's area it is an impulse.
    let area = face_impulse(d.dx);
    let impulses = (b.floaters.iter())
        .map(|f| f.pull(&p, &sys.unknown).map(|v| v * area))
        .collect();
    let keep = !b.floaters.is_empty();
    Projected {
        iterations: taken,
        impulses,
        pressure: if keep { p } else { Vec::new() },
        unknown: if keep { sys.unknown } else { Vec::new() },
    }
}

/// An impulse per unit of folded pressure on one face of a grid of `dx`.
pub(crate) fn face_impulse(dx: f32) -> f64 {
    LIQUID_DENSITY * f64::from(dx) * f64::from(dx)
}

/// Takes the pressure's gradient off the open faces with an unknown on at
/// least one side; air sides get the ghost pressure that puts the
/// surface's own pressure where the surface crosses.
fn subtract_gradient(d: &Dims, vel: &mut Faces, b: &LiquidBoundary, unknown: &[bool], p: &[f64]) {
    let dx = f64::from(d.dx);
    let n = d.n;
    for axis in 0..3 {
        let size = d.face_size(axis);
        let field = &mut vel[axis];
        let changes = par_map(field.len(), |face| {
            if b.open[axis][face] == 0.0 {
                return None;
            }
            let ijk = [
                face % size[0],
                (face / size[0]) % size[1],
                face / (size[0] * size[1]),
            ];
            let cell = |up: bool| -> Option<([usize; 3], usize)> {
                let mut c = ijk;
                if up {
                    (c[axis] < n[axis]).then(|| (c, d.cell(c[0], c[1], c[2])))
                } else {
                    (c[axis] > 0).then(|| {
                        c[axis] -= 1;
                        (c, d.cell(c[0], c[1], c[2]))
                    })
                }
            };
            let (lower, upper) = (cell(false), cell(true));
            let known = |s: Option<([usize; 3], usize)>| s.filter(|&(_, c)| unknown[c]);
            let (pl, pu) = match (known(lower), known(upper)) {
                (Some((_, l)), Some((_, u))) => (p[l], p[u]),
                (Some((lijk, l)), None) => (p[l], ghost(d, b, p, l, lijk, axis, true)?),
                (None, Some((uijk, u))) => (ghost(d, b, p, u, uijk, axis, false)?, p[u]),
                (None, None) => return None,
            };
            Some(((pu - pl) / dx) as f32)
        });
        for (v, change) in field.iter_mut().zip(changes) {
            if let Some(change) = change {
                *v -= change;
            }
        }
    }
}

/// The pressure just past the liquid voxel `c` across `axis`: the value
/// that, interpolated, gives the surface's pressure where it crosses.
fn ghost(
    d: &Dims,
    b: &LiquidBoundary,
    p: &[f64],
    c: usize,
    ijk: [usize; 3],
    axis: usize,
    up: bool,
) -> Option<f64> {
    match past(d, b, c, ijk, axis, up)? {
        Past::Unknown => None,
        Past::Surface { theta, pressure } => {
            let pc = p[c];
            Some(pc + (f64::from(pressure) - pc) / f64::from(theta))
        }
    }
}

/// What is left of each liquid voxel's weighted outflow after a
/// projection, less its target (for tests: zero once solved).
pub(crate) fn liquid_outflow(d: &Dims, vel: &Faces, b: &LiquidBoundary) -> Vec<f64> {
    (0..d.cells())
        .map(|c| {
            if !b.liquid[c] {
                return 0.0;
            }
            let ijk = [c % d.n[0], (c / d.n[0]) % d.n[1], c / (d.n[0] * d.n[1])];
            outflow(d, vel, b, ijk) - b.target.map_or(0.0, |t| f64::from(t[c]))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_projection_leaves_no_outflow() {
        let d = Dims {
            n: [6, 7, 5],
            dx: 0.1,
            origin: [0.0; 3],
        };
        let liquid: Vec<bool> = (0..d.cells()).map(|c| (c / 6) % 7 < 4).collect();
        let phi: Vec<f32> = (0..d.cells())
            .map(|c| if liquid[c] { -0.05 } else { 0.05 })
            .collect();
        let mut open: Faces = [0, 1, 2].map(|a| vec![1.0f32; d.face_size(a).iter().product()]);
        for axis in 0..3 {
            let s = d.face_size(axis);
            for (f, w) in open[axis].iter_mut().enumerate() {
                let at = [f % s[0], (f / s[0]) % s[1], f / (s[0] * s[1])][axis];
                if at == 0 || at == d.n[axis] {
                    *w = 0.0;
                }
            }
        }
        // Part-open faces too.
        open[0][7] = 0.5;
        open[2][40] = 0.3;
        let zero: Faces = [0, 1, 2].map(|a| vec![0.0f32; d.face_size(a).iter().product()]);
        let mut vel = zero.clone();
        for (i, v) in vel[1].iter_mut().enumerate() {
            *v = -1.0 + 0.01 * (i % 13) as f32;
        }
        for (i, v) in vel[0].iter_mut().enumerate() {
            *v = 0.3 * ((i * 7 % 11) as f32 / 11.0 - 0.5);
        }
        let b = LiquidBoundary {
            liquid: &liquid,
            phi: &phi,
            open: &open,
            solid_velocity: &zero,
            closed: [true; 6],
            surface_pressure: None,
            target: None,
            floaters: &[],
        };
        project_liquid(&d, &mut vel, &b, 500, 1.0e-9);
        let worst = liquid_outflow(&d, &vel, &b)
            .iter()
            .fold(0.0f64, |m, v| m.max(v.abs()));
        assert!(worst < 1.0e-4, "{worst}");
    }

    /// A light piston coming down on a column of liquid that has nowhere
    /// to go: the pressure takes all of its momentum, and the solve still
    /// converges with a body much lighter than the liquid.
    #[test]
    fn a_full_column_stops_a_piston() {
        let d = Dims {
            n: [3, 6, 3],
            dx: 0.1,
            origin: [0.0; 3],
        };
        const TOP: usize = 4;
        let liquid: Vec<bool> = (0..d.cells()).map(|c| (c / 3) % 6 < TOP).collect();
        let phi: Vec<f32> = (0..d.cells())
            .map(|c| if liquid[c] { -0.05 } else { 0.05 })
            .collect();
        let mut open: Faces = [0, 1, 2].map(|a| vec![1.0f32; d.face_size(a).iter().product()]);
        let zero: Faces = [0, 1, 2].map(|a| vec![0.0f32; d.face_size(a).iter().product()]);
        let mut solid_velocity = zero.clone();
        let mut rows = Vec::new();
        for axis in 0..3 {
            let s = d.face_size(axis);
            for (f, w) in open[axis].iter_mut().enumerate() {
                let ijk = [f % s[0], (f / s[0]) % s[1], f / (s[0] * s[1])];
                if ijk[axis] == 0 || ijk[axis] == d.n[axis] {
                    *w = 0.0;
                }
                if axis == 1 && ijk[1] == TOP {
                    // The piston's face, coming down at 1 m/s.
                    *w = 0.0;
                    solid_velocity[1][f] = -1.0;
                    let below = d.cell(ijk[0], TOP - 1, ijk[2]) as u32;
                    rows.push((below, [0.0, 1.0, 0.0, 0.0, 0.0, 0.0]));
                }
            }
        }
        rows.sort_by_key(|r| r.0);
        const MASS: f64 = 5.0; // the liquid is 36 kg
        let mut light = [[0.0f64; 6]; 6];
        for (a, row) in light.iter_mut().enumerate().take(3) {
            row[a] = 1.0 / MASS;
        }
        let floaters = [Floater { rows, light }];
        let mut vel = zero.clone();
        let b = LiquidBoundary {
            liquid: &liquid,
            phi: &phi,
            open: &open,
            solid_velocity: &solid_velocity,
            closed: [true; 6],
            surface_pressure: None,
            target: None,
            floaters: &floaters,
        };
        let done = project_liquid(&d, &mut vel, &b, 500, 1.0e-9);
        assert!(done.iterations < 100, "{}", done.iterations);
        let push = done.impulses[0];
        assert!((push[1] - MASS).abs() < 1.0e-3 * MASS, "{push:?}");
        assert!(push[0].abs() + push[2].abs() < 1.0e-6, "{push:?}");
        // The liquid itself has nowhere to go (the piston's own faces
        // keep the velocity it came with).
        let fastest = (vel.iter().flatten().zip(open.iter().flatten()))
            .filter(|(_, w)| **w > 0.0)
            .fold(0.0f32, |m, (v, _)| m.max(v.abs()));
        assert!(fastest < 1.0e-3, "{fastest}");
    }
}
