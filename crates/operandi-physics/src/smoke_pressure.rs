//! Making the smoke's air incompressible (stage 9): boundary velocities and
//! the pressure projection.
//!
//! The projection (Stam 1999; Fedkiw, Stam and Jensen 2001) finds the
//! pressure whose gradient takes the divergence out of the velocity, by
//! solving the 7-point Poisson system over the open voxels. Faces next to
//! a solid voxel or a closed wall keep the solid's velocity (zero for a
//! wall): no pressure term there (Neumann). Beyond an open wall the
//! pressure is zero (Dirichlet), so air may leave or come in.
//!
//! The system is solved by conjugate gradients preconditioned with one
//! multigrid V-cycle (`smoke_multigrid.rs`). Until 2026-12 it used a
//! slab-wise MIC(0) incomplete Cholesky preconditioner; multigrid needs
//! about the same handful of iterations on any grid size, where MIC(0)
//! needed more and more as the grid grew. The matrix product and the
//! vector updates run per Z layer, and sums add fixed blocks of
//! [`SUM_BLOCK`] voxels in order, so the same input gives the same bits
//! on any machine. Vectors and sums are f64.
//!
//! A liquid (stage 10, FLIP) passes a mask of its liquid voxels: only
//! those get a pressure unknown, and the open voxels outside it are air
//! with a pressure of zero (the free surface, Dirichlet), as in Foster
//! and Fedkiw 2001 and Bridson's "Fluid Simulation for Computer Graphics".

use rayon::prelude::*;

use crate::smoke_advect::{Dims, par_map};
use crate::smoke_multigrid::Multigrid;

/// The graphics card to solve on, when Compute is GPU (`smoke_gpu.rs`).
#[cfg(feature = "gpu")]
pub(crate) type Card<'a> = Option<&'a crate::smoke_gpu::SmokeGpu>;
/// Without the `gpu` feature there is never a card.
#[cfg(not(feature = "gpu"))]
pub(crate) type Card<'a> = Option<&'a std::convert::Infallible>;

/// Voxels per block of a sum.
const SUM_BLOCK: usize = 4096;

/// What the air can't pass: solid voxels with their velocity, and closed
/// walls (−X, +X, −Y, +Y, −Z, +Z).
pub(crate) struct Boundary<'a> {
    pub solid: &'a [bool],
    pub solid_velocity: &'a [[f32; 3]],
    pub closed: [bool; 6],
    /// For a liquid: its voxels. The other open voxels are air at zero
    /// pressure. `None` for smoke, which fills every open voxel.
    pub liquid: Option<&'a [bool]>,
}

impl Boundary<'_> {
    /// A voxel with a pressure to solve for.
    fn fluid(&self, c: usize) -> bool {
        !self.solid[c] && self.liquid.is_none_or(|l| l[c])
    }

    /// An open voxel outside the liquid: its pressure is zero.
    fn air(&self, c: usize) -> bool {
        !self.solid[c] && self.liquid.is_some_and(|l| !l[c])
    }
}

/// The voxels below and above face `face` across `axis` (`None` beyond
/// the domain), as [`for_each_face`] hands them out.
pub(crate) fn face_sides(d: &Dims, axis: usize, face: usize) -> (Option<usize>, Option<usize>) {
    let size = d.face_size(axis);
    let ijk = [
        face % size[0],
        (face / size[0]) % size[1],
        face / (size[0] * size[1]),
    ];
    let at = ijk[axis];
    let mut cell = ijk;
    let upper = (at < d.n[axis]).then(|| d.cell(cell[0], cell[1], cell[2]));
    let lower = (at > 0).then(|| {
        cell[axis] = at - 1;
        d.cell(cell[0], cell[1], cell[2])
    });
    (lower, upper)
}

/// Calls `visit(face, lower, upper)` for every face across `axis`, with
/// the voxels on either side (`None` beyond the domain), in face order.
pub(crate) fn for_each_face(
    d: &Dims,
    axis: usize,
    mut visit: impl FnMut(usize, Option<usize>, Option<usize>),
) {
    let size = d.face_size(axis);
    let mut face = 0;
    for k in 0..size[2] {
        for j in 0..size[1] {
            for i in 0..size[0] {
                let ijk = [i, j, k];
                let at = ijk[axis];
                let mut cell = ijk;
                let upper = (at < d.n[axis]).then(|| d.cell(cell[0], cell[1], cell[2]));
                let lower = (at > 0).then(|| {
                    cell[axis] = at - 1;
                    d.cell(cell[0], cell[1], cell[2])
                });
                visit(face, lower, upper);
                face += 1;
            }
        }
    }
}

/// Sets every face the air can't pass to the velocity of what blocks it.
pub(crate) fn enforce(d: &Dims, vel: [&mut [f32]; 3], b: &Boundary) {
    for (axis, field) in vel.into_iter().enumerate() {
        for_each_face(d, axis, |face, lower, upper| {
            let solid = |c: Option<usize>| c.filter(|&c| b.solid[c]);
            let value = match (lower, upper) {
                (None, _) if b.closed[2 * axis] => Some(0.0),
                (_, None) if b.closed[2 * axis + 1] => Some(0.0),
                _ => match (solid(lower), solid(upper)) {
                    (Some(l), Some(u)) => {
                        Some(0.5 * (b.solid_velocity[l][axis] + b.solid_velocity[u][axis]))
                    }
                    (Some(c), None) | (None, Some(c)) => Some(b.solid_velocity[c][axis]),
                    (None, None) => None,
                },
            };
            if let Some(value) = value {
                field[face] = value;
            }
        });
    }
}

/// The net flow out of each voxel, m³/s per m² (the divergence times the
/// voxel size); zero in solid voxels.
pub(crate) fn outflow(d: &Dims, vel: [&[f32]; 3], solid: &[bool]) -> Vec<f32> {
    let mut out = vec![0.0f32; d.cells()];
    for (axis, field) in vel.into_iter().enumerate() {
        for_each_face(d, axis, |face, lower, upper| {
            if let Some(l) = lower {
                out[l] += field[face];
            }
            if let Some(u) = upper {
                out[u] -= field[face];
            }
        });
    }
    for (o, &s) in out.iter_mut().zip(solid) {
        if s {
            *o = 0.0;
        }
    }
    out
}

/// The Poisson system over the open voxels.
struct System {
    /// Voxels with a pressure unknown: open, with somewhere for air to go.
    unknown: Vec<bool>,
    diag: Vec<f64>,
    /// Per voxel, bit `2a` when the voxel before it along axis `a` is an
    /// unknown too, bit `2a + 1` for the one after.
    links: Vec<u8>,
    stride: [usize; 3],
    /// Some voxel touches an open wall or air, so the pressure is pinned
    /// there.
    pinned: bool,
}

impl System {
    fn new(d: &Dims, b: &Boundary) -> System {
        let n = d.n;
        let stride = [1, n[0], n[0] * n[1]];
        // Per voxel: how many neighbours it has a pressure link to, and
        // whether one of them is an open wall or air (pinned). Each voxel
        // reads only the boundary, so this runs in parallel.
        let counts = par_map(d.cells(), |c| {
            if !b.fluid(c) {
                return (0.0, false);
            }
            let ijk = d.ijk(c);
            let mut count = 0.0;
            let mut pinned = false;
            for a in 0..3 {
                for (side, inside) in [(0, ijk[a] > 0), (1, ijk[a] + 1 < n[a])] {
                    if inside {
                        let m = if side == 0 {
                            c - stride[a]
                        } else {
                            c + stride[a]
                        };
                        if b.fluid(m) {
                            count += 1.0;
                        } else if b.air(m) {
                            count += 1.0;
                            pinned = true;
                        }
                    } else if !b.closed[2 * a + side] {
                        count += 1.0;
                        pinned = true;
                    }
                }
            }
            (count, pinned)
        });
        let pinned = counts.iter().any(|&(_, p)| p);
        let diag: Vec<f64> = counts.into_iter().map(|(count, _)| count).collect();
        let unknown: Vec<bool> = diag.iter().map(|&v| v > 0.0).collect();
        let links = par_map(d.cells(), |c| {
            if !unknown[c] {
                return 0u8;
            }
            let ijk = d.ijk(c);
            let mut links = 0u8;
            for a in 0..3 {
                if ijk[a] > 0 && unknown[c - stride[a]] {
                    links |= 1 << (2 * a);
                }
                if ijk[a] + 1 < n[a] && unknown[c + stride[a]] {
                    links |= 1 << (2 * a + 1);
                }
            }
            links
        });
        System {
            unknown,
            diag,
            links,
            stride,
            pinned,
        }
    }

    fn linked(&self, c: usize, axis: usize, after: bool) -> bool {
        self.links[c] & (1 << (2 * axis + usize::from(after))) != 0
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
                    if self.linked(c, a, false) {
                        sum -= s[c - self.stride[a]];
                    }
                    if self.linked(c, a, true) {
                        sum -= s[c + self.stride[a]];
                    }
                }
                *o = sum;
            }
        });
    }

    /// The multigrid preconditioner for this matrix.
    fn multigrid(&self, n: [usize; 3]) -> Multigrid {
        let rows = par_map(self.diag.len(), |c| {
            let w = |a: usize| if self.linked(c, a, true) { 1.0 } else { 0.0 };
            [self.diag[c] as f32, w(0), w(1), w(2)]
        });
        Multigrid::new(n, rows)
    }
}

/// The dot product, block sums added in block order.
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

/// Solves `A p = b` by multigrid-preconditioned conjugate gradients; returns
/// the iterations taken.
fn solve(
    sys: &System,
    dims: [usize; 3],
    b: &[f64],
    p: &mut [f64],
    iterations: u32,
    tolerance: f64,
    card: Card,
) -> u32 {
    let n = b.len();
    let start = max_abs(b);
    if start == 0.0 {
        return 0;
    }
    let mut mg = sys.multigrid(dims);
    #[cfg(feature = "gpu")]
    if let Some(gpu) = card
        && let Some((solved, taken)) = gpu.solve_pressure(&mg, b, iterations, tolerance)
    {
        p.copy_from_slice(&solved);
        return taken;
    }
    #[cfg(not(feature = "gpu"))]
    let _ = card;
    let mut r = b.to_vec();
    let mut z = vec![0.0; n];
    mg.apply(&r, &mut z);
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
        mg.apply(&r, &mut z);
        let next = dot(&z, &r);
        let beta = next / sigma;
        sigma = next;
        s.par_iter_mut()
            .zip(z.par_iter())
            .for_each(|(s, z)| *s = z + beta * *s);
    }
    iterations
}

/// Makes the velocity divergence-free in the open voxels: sets the
/// blocked faces, solves for the pressure and subtracts its gradient.
/// Returns the pressure iterations taken.
pub(crate) fn project(
    d: &Dims,
    vel: [&mut [f32]; 3],
    b: &Boundary,
    iterations: u32,
    tolerance: f32,
    card: Card,
) -> u32 {
    let [u, v, w] = vel;
    enforce(d, [&mut *u, &mut *v, &mut *w], b);
    let sys = System::new(d, b);
    let flow = outflow(d, [&*u, &*v, &*w], b.solid);
    let dx = f64::from(d.dx);
    let mut rhs: Vec<f64> = flow
        .iter()
        .zip(&sys.unknown)
        .map(|(&f, &k)| if k { -dx * f64::from(f) } else { 0.0 })
        .collect();
    if !sys.pinned {
        // A closed box: the pressure is free up to a constant, and only a
        // right-hand side that sums to zero has a solution.
        let count = sys.unknown.iter().filter(|&&k| k).count().max(1) as f64;
        let mean = rhs.iter().sum::<f64>() / count;
        for (r, &k) in rhs.iter_mut().zip(&sys.unknown) {
            if k {
                *r -= mean;
            }
        }
    }
    let mut p = vec![0.0f64; d.cells()];
    let taken = solve(
        &sys,
        d.n,
        &rhs,
        &mut p,
        iterations,
        f64::from(tolerance),
        card,
    );
    for (axis, field) in [u, v, w].into_iter().enumerate() {
        for_each_face(d, axis, |face, lower, upper| {
            let side = |c: Option<usize>, wall: usize| match c {
                Some(c) if sys.unknown[c] => Some(p[c]),
                Some(c) if b.air(c) => Some(0.0),
                Some(_) => None,
                None if !b.closed[wall] => Some(0.0),
                None => None,
            };
            let (Some(pl), Some(pu)) = (side(lower, 2 * axis), side(upper, 2 * axis + 1)) else {
                return;
            };
            if lower.is_none() && upper.is_none() {
                return;
            }
            field[face] -= ((pu - pl) / dx) as f32;
        });
    }
    taken
}
