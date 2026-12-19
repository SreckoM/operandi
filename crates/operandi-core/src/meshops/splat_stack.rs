//! Deformers acting on a Gaussian Splats item directly (GS-Q2,
//! provisional). The item's own Mesh Stack holds deformer steps (Bend,
//! Twist, Lattice, ...; see [`takes_op`]); they run on a carrier of bare
//! points made from the splats, so each step is the same code that bends
//! a mesh. Each splat puts four points on the carrier: its centre and its
//! centre plus each of its three axes. Where the three axis points land
//! gives the local deformation J at the splat (the deformation gradient
//! over the splat's own size, as GSDeformer and PhysGaussian use it).
//! J then turns and stretches the splat's axes, so a stretched splat gets
//! longer, not only turned, and its view-dependent colour (SH band 1)
//! turns with J's closest rotation.
//!
//! Skin and Wrap need data a splat doesn't have (bone weights, a surface
//! to sit on), so they go through a proxy mesh instead (`SplatItem::proxy`,
//! [`proxy_deformation`] with splat_deform.rs).
use crate::mesh_stack::{MeshOp, OpStatus, guarded_point_op};
use crate::meshop_types::Linked;
use crate::splat_cloud::{Splat, SplatHeader};
use crate::splat_deform::{Binding, polar_rotation};
use crate::time_tick::Tick;
use glam::{DMat3, DVec3, Mat3, Vec3};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

/// Splats per carrier mesh: small enough that a step's copy of its input
/// stays a few megabytes, big enough that the per-step cost is amortised.
const CHUNK: usize = 16_384;

/// Neighbours each splat follows on a proxy.
pub const PROXY_NEIGHBOURS: usize = 6;

/// Whether a Gaussian Splats item's stack takes op type `type_id`: the
/// Deformers. Falloffs shape them through each deformer's own Falloffs
/// slot (meshop_tool_chain.rs), not a step of their own.
pub fn takes_op(type_id: &str) -> bool {
    crate::meshop_types::op_def(type_id)
        .is_some_and(|d| d.folder() == crate::meshop_deformer_common::FOLDER)
}

/// What one op of a splat stack reads besides its values: its item links,
/// the time, its Tool Chain and its scene reads
/// (`mesh_stack::Runtime::op_inputs`).
pub type OpInput = (
    Vec<Linked>,
    Tick,
    crate::meshop_tool_chain::ToolChain,
    Vec<f64>,
);

/// Where every splat's centre went and the local deformation at it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Deformation {
    pub moved: Vec<Vec3>,
    pub jacobian: Vec<Mat3>,
}

impl Deformation {
    /// No change for `splats`.
    pub fn identity(splats: &[Splat]) -> Self {
        Self {
            moved: splats.iter().map(|s| s.position).collect(),
            jacobian: vec![Mat3::IDENTITY; splats.len()],
        }
    }

    /// `self` followed by `next` (which was run on `self`'s result).
    pub fn then(self, next: Deformation) -> Self {
        let jacobian = next
            .jacobian
            .iter()
            .zip(&self.jacobian)
            .map(|(b, a)| *b * *a)
            .collect();
        Self {
            moved: next.moved,
            jacobian,
        }
    }

    /// The splats as deformed: centres moved, axes turned and stretched by
    /// J, SH band 1 turned by J's closest rotation. A splat whose result
    /// isn't finite stays where it was.
    pub fn apply(&self, splats: &[Splat]) -> Vec<Splat> {
        splats
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let (Some(&p), Some(&j)) = (self.moved.get(i), self.jacobian.get(i)) else {
                    return *s;
                };
                deformed_splat(s, p, j)
            })
            .collect()
    }
}

fn deformed_splat(s: &Splat, p: Vec3, j: Mat3) -> Splat {
    let u = j * s.axis_u;
    let v = j * s.axis_v;
    if !p.is_finite() || !u.is_finite() || !v.is_finite() {
        return *s;
    }
    let mut out = *s;
    out.position = p;
    // Keep `axis_u` the larger one, as the reader does.
    let (u, v) = if v.length_squared() > u.length_squared() {
        (v, u)
    } else {
        (u, v)
    };
    out.axis_u = u;
    out.axis_v = v;
    out.radius = u.length();
    if s.sh1.iter().any(|c| *c != 0.0) {
        out.sh1 = turned_sh1(&s.sh1, rotation_of(j));
    }
    out
}

/// J's closest rotation (identity when J is flat or flips).
pub fn rotation_of(j: Mat3) -> Mat3 {
    let j = j.as_dmat3();
    if j.determinant().is_nan() || j.determinant() <= 1e-18 {
        return Mat3::IDENTITY;
    }
    let r = polar_rotation(j);
    if r.is_finite() {
        r.as_mat3()
    } else {
        Mat3::IDENTITY
    }
}

/// SH band 1 for a splat turned by `r`. Band 1 reads the view direction
/// d as `C1 (-d.y c0 + d.z c1 - d.x c2)` (splat_gpu.rs), a dot product
/// of d with g = (-c2, -c0, c1); turning the splat turns g.
pub fn turned_sh1(sh1: &[f32; 9], r: Mat3) -> [f32; 9] {
    let mut out = [0f32; 9];
    for c in 0..3 {
        let (c0, c1, c2) = (sh1[c], sh1[3 + c], sh1[6 + c]);
        let g = r * Vec3::new(-c2, -c0, c1);
        out[c] = -g.y;
        out[3 + c] = g.z;
        out[6 + c] = -g.x;
    }
    out
}

/// The three carrier offsets for a splat: its two drawn axes and its
/// normal at the smaller axis's length, or a small cube's edges for a
/// splat too thin to give three directions.
fn offsets(s: &Splat) -> [DVec3; 3] {
    let u = s.axis_u.as_dvec3();
    let v = s.axis_v.as_dvec3();
    let size = u.length().max(v.length()).max(1e-6);
    let n = u.cross(v);
    if v.length() < 1e-3 * size || n.length() < 1e-6 * size * size {
        return [DVec3::X * size, DVec3::Y * size, DVec3::Z * size];
    }
    [u, v, n.normalize() * v.length()]
}

/// How every op of a splat stack ended, and the deformation.
#[derive(Clone, Debug)]
pub struct StackRun {
    pub deformation: Deformation,
    pub statuses: Vec<OpStatus>,
}

/// Runs `ops` (a Gaussian Splats item's stack, bottom first) on `splats`.
/// `inputs` are each op's item links, time and Tool Chain
/// (`mesh_stack::Runtime::op_inputs`); a missing entry reads nothing.
/// Uses every core; `None` when `cancel` is set.
pub fn run_stack(
    splats: &[Splat],
    ops: &[MeshOp],
    inputs: &[OpInput],
    cancel: &AtomicBool,
) -> Option<StackRun> {
    let mut statuses: Vec<OpStatus> = ops
        .iter()
        .map(|op| {
            if !op.live() {
                OpStatus::Off
            } else if !takes_op(op.kind.type_id()) {
                OpStatus::Failed(NOT_A_DEFORMER.into())
            } else {
                OpStatus::Ok
            }
        })
        .collect();
    let runs: Vec<usize> = (0..ops.len())
        .filter(|&i| statuses[i] == OpStatus::Ok)
        .collect();
    if runs.is_empty() || splats.is_empty() {
        return Some(StackRun {
            deformation: Deformation::identity(splats),
            statuses,
        });
    }
    let mut moved = vec![Vec3::ZERO; splats.len()];
    let mut jacobian = vec![Mat3::IDENTITY; splats.len()];
    let work = Mutex::new(
        splats
            .chunks(CHUNK)
            .zip(moved.chunks_mut(CHUNK).zip(jacobian.chunks_mut(CHUNK))),
    );
    let found = Mutex::new(vec![None::<OpStatus>; ops.len()]);
    let threads = std::thread::available_parallelism()
        .map_or(1, |n| n.get())
        .min(splats.len().div_ceil(CHUNK));
    let no_links: OpInput = Default::default();
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                loop {
                    if cancel.load(Ordering::Relaxed) {
                        return;
                    }
                    let Some((part, (moved, jacobian))) =
                        work.lock().ok().and_then(|mut w| w.next())
                    else {
                        return;
                    };
                    let mut carrier = crate::Mesh::default();
                    carrier.vertices.reserve(part.len() * 4);
                    let mut frames = Vec::with_capacity(part.len());
                    for s in part {
                        let p = s.position.as_dvec3();
                        let o = offsets(s);
                        carrier.vertices.extend([p, p + o[0], p + o[1], p + o[2]]);
                        frames.push(DMat3::from_cols(o[0], o[1], o[2]));
                    }
                    let mut mine = vec![None::<OpStatus>; ops.len()];
                    for (i, op) in ops.iter().enumerate() {
                        if runs.contains(&i) {
                            let (links, time, chain, reads) = inputs.get(i).unwrap_or(&no_links);
                            match guarded_point_op(&carrier, op, links, reads, *time, chain) {
                                Ok((out, notes)) => {
                                    carrier = out;
                                    if !notes.is_empty() {
                                        mine[i] = Some(OpStatus::Noted(notes));
                                    }
                                }
                                Err(reason) => mine[i] = Some(OpStatus::Failed(reason)),
                            }
                        }
                    }
                    for (n, frame) in frames.iter().enumerate() {
                        let q = &carrier.vertices[n * 4..n * 4 + 4];
                        let d = DMat3::from_cols(q[1] - q[0], q[2] - q[0], q[3] - q[0]);
                        let j = d * frame.inverse();
                        if q[0].is_finite() && j.is_finite() {
                            moved[n] = q[0].as_vec3();
                            jacobian[n] = j.as_mat3();
                        } else {
                            moved[n] = part[n].position;
                        }
                    }
                    if let Ok(mut found) = found.lock() {
                        for (slot, status) in found.iter_mut().zip(mine) {
                            // A failure anywhere fails the step.
                            if status.is_some() && !matches!(slot, Some(OpStatus::Failed(_))) {
                                *slot = status;
                            }
                        }
                    }
                }
            });
        }
    });
    if cancel.load(Ordering::Relaxed) {
        return None;
    }
    for (status, f) in statuses
        .iter_mut()
        .zip(found.into_inner().unwrap_or_default())
    {
        if let Some(f) = f {
            *status = f;
        }
    }
    Some(StackRun {
        deformation: Deformation { moved, jacobian },
        statuses,
    })
}

/// The refusal for a step a splat stack doesn't take.
pub const NOT_A_DEFORMER: &str =
    "Gaussian Splats and VDB Volumes take only deformers and Falloff steps in their stack";

/// The hash grid cell for binding splats to `rest`: about the points'
/// spacing.
pub fn proxy_cell(rest: &[Vec3]) -> f32 {
    let Some(first) = rest.first() else {
        return 1.0;
    };
    let (lo, hi) = rest
        .iter()
        .fold((*first, *first), |(lo, hi), p| (lo.min(*p), hi.max(*p)));
    let extent = (hi - lo).max(Vec3::splat(1e-6));
    // Volume per point, but a flat or thin proxy uses its larger sides.
    let mut sides = extent.to_array();
    sides.sort_by(f32::total_cmp);
    let area = sides[1] * sides[2];
    let cell = (area / rest.len() as f32).sqrt();
    if cell.is_finite() && cell > 0.0 {
        cell * 2.0
    } else {
        1.0
    }
}

/// How the splats follow a proxy: each moves with its bound points' mean
/// displacement and turns with their closest rotation. `targets` are the
/// splat centres `binding` was made for.
pub fn proxy_deformation(
    binding: &Binding,
    rest: &[Vec3],
    deformed: &[Vec3],
    targets: &[Vec3],
) -> Deformation {
    let mut turns = Vec::new();
    let moved = crate::splat_deform::apply(binding, rest, deformed, targets, Some(&mut turns));
    Deformation {
        moved,
        jacobian: turns.into_iter().map(Mat3::from_quat).collect(),
    }
}

/// `count` splat centres spread evenly through `splats` (every n-th), the
/// points of a new proxy mesh.
pub fn proxy_points(splats: &[Splat], count: usize) -> Vec<DVec3> {
    let count = count.clamp(1, splats.len().max(1));
    let step = (splats.len() as f64 / count as f64).max(1.0);
    (0..count)
        .filter_map(|i| splats.get((i as f64 * step) as usize))
        .map(|s| s.position.as_dvec3())
        .collect()
}

/// A proxy mesh's points in the splat item's space: as set up (its Base
/// Mesh) and as shown now (its own stack, a skin or a Wrap, evaluated).
#[derive(Clone, Debug, PartialEq)]
pub struct ProxyDrive {
    pub item: u64,
    pub rest: Vec<Vec3>,
    pub deformed: Vec<Vec3>,
}

/// Everything that moves a Gaussian Splats item's splats: its proxy,
/// then its own deformer steps.
#[derive(Clone, Debug, Default)]
pub struct SplatDrive {
    pub proxy: Option<ProxyDrive>,
    pub ops: Vec<MeshOp>,
    pub inputs: Vec<OpInput>,
}

impl SplatDrive {
    /// Same inputs: the same proxy points, steps and linked results, so a
    /// deformation made for one stands for the other.
    pub fn same(&self, other: &Self) -> bool {
        self.proxy == other.proxy
            && self.ops == other.ops
            && self.inputs.len() == other.inputs.len()
            && self
                .inputs
                .iter()
                .zip(&other.inputs)
                .all(|((la, ta, ca, ra), (lb, tb, cb, rb))| {
                    ta == tb && ca == cb && ra == rb && Linked::same(la, lb)
                })
    }

    /// Nothing moves the splats.
    pub fn is_empty(&self) -> bool {
        self.proxy.is_none() && self.ops.iter().all(|o| !o.live())
    }

    /// The splats' deformation and how each step ended. `binding` is the
    /// splats' binding to the proxy's rest points when already made
    /// ([`bind_to_proxy`]); `None` when `cancel` is set.
    pub fn run(
        &self,
        splats: &[Splat],
        binding: Option<&Binding>,
        cancel: &AtomicBool,
    ) -> Option<(Deformation, Vec<OpStatus>)> {
        let first = match &self.proxy {
            Some(proxy) => {
                let made;
                let binding = match binding {
                    Some(b) => b,
                    None => {
                        made = bind_to_proxy(&proxy.rest, splats);
                        &made
                    }
                };
                let targets: Vec<Vec3> = splats.iter().map(|s| s.position).collect();
                Some(proxy_deformation(
                    binding,
                    &proxy.rest,
                    &proxy.deformed,
                    &targets,
                ))
            }
            None => None,
        };
        if cancel.load(Ordering::Relaxed) {
            return None;
        }
        let proxied;
        let input = match &first {
            Some(d) => {
                proxied = d.apply(splats);
                &proxied[..]
            }
            None => splats,
        };
        let run = run_stack(input, &self.ops, &self.inputs, cancel)?;
        let deformation = match first {
            Some(d) => d.then(run.deformation),
            None => run.deformation,
        };
        Some((deformation, run.statuses))
    }
}

/// Binds `splats` to a proxy's rest points.
pub fn bind_to_proxy(rest: &[Vec3], splats: &[Splat]) -> Binding {
    let targets: Vec<Vec3> = splats.iter().map(|s| s.position).collect();
    crate::splat_deform::bind(rest, &targets, PROXY_NEIGHBOURS, proxy_cell(rest))
}

/// Writes a deformed splat into its file record (Bake): centre, rotation,
/// scales and SH band 1. `moved` and `j` are in the item's space; with
/// `flip`, the file's axes are the item's turned 180° about X. Higher SH
/// bands keep their values (provisional, GS-Q2).
pub fn patch_record(header: &SplatHeader, record: &mut [f32], moved: Vec3, j: Mat3, flip: bool) {
    let len = record.len();
    let at = |name: &str| header.index_of(name).filter(|&i| i < len);
    let f = if flip {
        DMat3::from_diagonal(DVec3::new(1.0, -1.0, -1.0))
    } else {
        DMat3::IDENTITY
    };
    let p = f * moved.as_dvec3();
    let jf = f * j.as_dmat3() * f;
    if !p.is_finite() || !jf.is_finite() {
        return;
    }
    if let (Some(x), Some(y), Some(z)) = (at("x"), at("y"), at("z")) {
        record[x] = p.x as f32;
        record[y] = p.y as f32;
        record[z] = p.z as f32;
    }
    let (Some(s0), Some(q0)) = (at("scale_0"), at("rot_0")) else {
        return;
    };
    let s1 = at("scale_1").unwrap_or(s0);
    let s2 = at("scale_2").unwrap_or(s0);
    if q0 + 3 >= record.len() {
        return;
    }
    let q = glam::DQuat::from_xyzw(
        record[q0 + 1].into(),
        record[q0 + 2].into(),
        record[q0 + 3].into(),
        record[q0].into(),
    );
    let q = if q.length_squared() > 1e-24 {
        q.normalize()
    } else {
        glam::DQuat::IDENTITY
    };
    let sigma = DVec3::new(
        f64::from(record[s0]).exp(),
        f64::from(record[s1]).exp(),
        f64::from(record[s2]).exp(),
    );
    let m = jf * DMat3::from_quat(q) * DMat3::from_diagonal(sigma);
    let (vectors, values) = symmetric_eigen(m * m.transpose());
    let mut r = vectors;
    if r.determinant() < 0.0 {
        r.z_axis = -r.z_axis;
    }
    let turned = glam::DQuat::from_mat3(&r).normalize();
    let scales = values
        .max(DVec3::splat(1e-30))
        .to_array()
        .map(|l| 0.5 * l.ln());
    if !turned.is_finite() || scales.iter().any(|s| !s.is_finite()) {
        return;
    }
    record[s0] = scales[0] as f32;
    if s1 != s0 {
        record[s1] = scales[1] as f32;
    }
    if s2 != s0 {
        record[s2] = scales[2] as f32;
    }
    record[q0] = turned.w as f32;
    record[q0 + 1] = turned.x as f32;
    record[q0 + 2] = turned.y as f32;
    record[q0 + 3] = turned.z as f32;
    // Band 1 sits at f_rest_{channel * 15 + coefficient} (degree 3 files,
    // as the reader takes them).
    if let Some(sh) = at("f_rest_0")
        && at("f_rest_44").is_some()
    {
        let mut band = [0f32; 9];
        for k in 0..3 {
            for c in 0..3 {
                band[k * 3 + c] = record[sh + c * 15 + k];
            }
        }
        let band = turned_sh1(&band, rotation_of(jf.as_mat3()));
        for k in 0..3 {
            for c in 0..3 {
                record[sh + c * 15 + k] = band[k * 3 + c];
            }
        }
    }
}

/// Eigenvectors (columns) and eigenvalues of a symmetric 3×3 matrix, by
/// cyclic Jacobi rotations.
// Index loops read clearer for the 3×3 rotations.
#[allow(clippy::needless_range_loop)]
pub fn symmetric_eigen(a: DMat3) -> (DMat3, DVec3) {
    let mut m = a.to_cols_array_2d();
    let mut v = DMat3::IDENTITY.to_cols_array_2d();
    // m[col][row]; symmetric, so the order only matters for v.
    for _ in 0..32 {
        let off = m[1][0].powi(2) + m[2][0].powi(2) + m[2][1].powi(2);
        let scale = m[0][0].powi(2) + m[1][1].powi(2) + m[2][2].powi(2);
        if off <= 1e-30 * scale.max(1e-300) {
            break;
        }
        for (p, q) in [(0usize, 1usize), (0, 2), (1, 2)] {
            let apq = m[q][p];
            if apq.abs() < 1e-300 {
                continue;
            }
            let theta = (m[q][q] - m[p][p]) / (2.0 * apq);
            let t = theta.signum() / (theta.abs() + (theta * theta + 1.0).sqrt());
            let t = if theta == 0.0 { 1.0 } else { t };
            let c = 1.0 / (t * t + 1.0).sqrt();
            let s = t * c;
            for k in 0..3 {
                let mkp = m[p][k];
                let mkq = m[q][k];
                m[p][k] = c * mkp - s * mkq;
                m[q][k] = s * mkp + c * mkq;
            }
            for k in 0..3 {
                let mpk = m[k][p];
                let mqk = m[k][q];
                m[k][p] = c * mpk - s * mqk;
                m[k][q] = s * mpk + c * mqk;
            }
            for k in 0..3 {
                let vkp = v[p][k];
                let vkq = v[q][k];
                v[p][k] = c * vkp - s * vkq;
                v[q][k] = s * vkp + c * vkq;
            }
        }
    }
    (
        DMat3::from_cols_array_2d(&v),
        DVec3::new(m[0][0], m[1][1], m[2][2]),
    )
}
