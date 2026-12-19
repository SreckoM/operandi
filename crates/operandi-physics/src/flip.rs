//! FLIP liquid (stage 10): plain-data descriptions of a liquid domain, its
//! starting liquid and emitters, and the per-frame particles that come
//! back.
//!
//! A FLIP domain is a box cut into cubic voxels, holding liquid as
//! particles (about eight per voxel). Each step the particles hand their
//! velocity to the voxel grid, the grid makes it incompressible (with a
//! free surface where the liquid meets air), and the particles take back
//! the grid's change (FLIP) blended with a little of its velocity (PIC),
//! after Zhu and Bridson 2005 ("Animating Sand as a Fluid") and Bridson's
//! "Fluid Simulation for Computer Graphics". The solver is in
//! `flip_world.rs`, `flip_grid.rs` and `flip_seed.rs`.
//!
//! Units: metres, seconds; the liquid is water (1000 kg/m³) where a force
//! needs a mass. Names and defaults are provisional.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::error::{PhysicsError, Result};
use crate::rest::RestLayers;
use crate::setup::{Pose, Vec3};
use crate::smoke::{GROW_REACH, reaching};
use crate::smoke_advect::Dims;

/// A FLIP domain's identity: core derives it from the item, in the same
/// number space as bodies, particle systems, cloth and smoke.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct FlipId(pub u64);

/// The most voxels one domain may have: 16 777 216 (256³), as for smoke.
pub const MAX_FLIP_VOXELS: u64 = 1 << 24;
/// The most particles a domain may hold (and the default cap): 4 million
/// particles are 128 MB a frame in the cache.
pub const MAX_FLIP_PARTICLES: u32 = 4_000_000;
/// The most particles per voxel a domain may ask for.
pub const MAX_PARTICLES_PER_CELL: u32 = 64;
/// The most steps the solver may take for one frame.
pub const MAX_FLIP_SUBSTEPS: u32 = 64;
/// The most pressure iterations a step may ask for.
pub const MAX_FLIP_PRESSURE_ITERATIONS: u32 = 10_000;

/// The shape of a starting liquid, in its frame's space.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "type")]
#[non_exhaustive]
pub enum FlipShape {
    /// Half sizes.
    Box {
        half_extents: Vec3,
    },
    Sphere {
        radius: f32,
    },
    /// The inside of a closed triangle mesh (every edge shared by an even
    /// number of triangles), found by ray parity.
    Mesh {
        triangles: Vec<[Vec3; 3]>,
    },
    /// One particle at each point, as given (no filling); for liquid
    /// handed over from another simulation.
    Points {
        points: Vec<Vec3>,
    },
}

/// Liquid that is there at the start frame.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FlipFill {
    pub shape: FlipShape,
    /// Where the shape sits, in world space.
    pub frame: Pose,
    /// m/s in world space that the liquid starts with.
    #[serde(default, skip_serializing_if = "is_zero_vec")]
    pub velocity: Vec3,
}

/// Where an emitter puts new liquid, in its frame's space.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "type")]
#[non_exhaustive]
pub enum FlipEmitterShape {
    Sphere {
        radius: f32,
    },
    /// Half sizes.
    Box {
        half_extents: Vec3,
    },
}

/// A source that adds liquid while it runs.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FlipEmitter {
    pub shape: FlipEmitterShape,
    /// Its frame in world space at the start frame.
    pub frame: Pose,
    /// Its frame per whole frame from `track_first_frame`, when animated.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub track: Vec<Pose>,
    #[serde(default)]
    pub track_first_frame: i32,
    /// m³ of liquid added per second.
    pub rate: f32,
    /// m/s in the frame's space that new liquid starts with.
    #[serde(default, skip_serializing_if = "is_zero_vec")]
    pub velocity: Vec3,
    /// It emits during the steps into frames `start..=end`.
    pub start: i32,
    pub end: i32,
}

impl FlipEmitter {
    /// An emitter of this shape at `frame`, 1 litre a second, still,
    /// emitting into every frame.
    pub fn new(shape: FlipEmitterShape, frame: Pose) -> FlipEmitter {
        FlipEmitter {
            shape,
            frame,
            track: Vec::new(),
            track_first_frame: 0,
            rate: 0.001,
            velocity: [0.0; 3],
            start: i32::MIN,
            end: i32::MAX,
        }
    }
}

/// How velocity moves between the particles and the grid.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum FlipTransfer {
    /// The grid's change (FLIP) blended with its velocity (PIC) by
    /// `flip_ratio`: lively, a little noisy.
    #[default]
    Flip,
    /// Affine particle-in-cell (Jiang et al. 2015): each particle also
    /// carries its velocity's change across space, so turning and shearing
    /// motion survives the round trip without FLIP's noise or PIC's
    /// damping. `flip_ratio` is not used.
    Apic,
}

/// One FLIP liquid domain: an axis-aligned box of voxels in world space.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FlipDesc {
    pub id: FlipId,
    /// The domain's corners in world space. The far corner is moved out to
    /// a whole number of voxels.
    pub domain_min: Vec3,
    pub domain_max: Vec3,
    /// Metres along each voxel's side.
    pub voxel_size: f32,
    /// Particles seeded per voxel of starting or emitted liquid (jittered
    /// from the setup's seed).
    pub particles_per_cell: u32,
    /// The liquid at the start frame.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fills: Vec<FlipFill>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub emitters: Vec<FlipEmitter>,
    /// 1 is pure FLIP (lively, noisy), 0 pure PIC (calm, viscous-looking).
    pub flip_ratio: f32,
    /// FLIP (the default, blended by `flip_ratio`) or APIC.
    #[serde(default, skip_serializing_if = "is_flip")]
    pub transfer: FlipTransfer,
    /// Rest positions for textures that stay on the liquid
    /// (`rest.rs`); none when unset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rest: Option<RestLayers>,
    /// Times the setup's gravity.
    pub gravity_scale: f32,
    /// Rigid bodies block the liquid (one way: it doesn't push them).
    pub collide: bool,
    /// And it pushes the dynamic bodies back (`flip_couple.rs`): they
    /// float, sink or are carried along. Only with `collide`.
    #[serde(default, skip_serializing_if = "is_false")]
    pub push_bodies: bool,
    /// Liquid sticks to bodies (no-slip) instead of sliding along them.
    #[serde(default, skip_serializing_if = "is_false")]
    pub no_slip: bool,
    /// Which domain walls are closed, in the order −X, +X, −Y, +Y, −Z, +Z;
    /// liquid leaving through an open wall is gone, unless the domain grows.
    pub closed_walls: [bool; 6],
    /// Past its open walls the liquid goes on and the boxes the solver
    /// works in follow it (`flip_islands.rs`).
    #[serde(default, skip_serializing_if = "is_false")]
    pub grow: bool,
    /// The fewest steps per frame.
    pub substeps: u32,
    /// More steps when the liquid moves fast: a step moves nothing further
    /// than this many voxels (the CFL number); 0 keeps `substeps`.
    pub cfl: f32,
    /// The most steps `cfl` may ask for in a frame, so fast liquid costs at
    /// most this many pressure solves; past it a step moves further than
    /// `cfl` voxels. Surface tension's own shortest step is still kept.
    #[serde(
        default = "most_flip_substeps",
        skip_serializing_if = "is_most_flip_substeps"
    )]
    pub max_substeps: u32,
    /// The pressure solve stops after this many iterations, or once its
    /// residual is below `pressure_tolerance` of where it started.
    pub pressure_iterations: u32,
    pub pressure_tolerance: f32,
    /// No more particles are seeded or emitted past this many.
    pub max_particles: u32,
    /// Refill liquid voxels that ran low on particles, and thin out
    /// crowded ones (`flip_reseed.rs`).
    #[serde(default, skip_serializing_if = "is_false")]
    pub reseed: bool,
    /// Bridge the holes that open in thin, stretching sheets
    /// (`flip_sheet.rs`); only with `reseed`.
    #[serde(default, skip_serializing_if = "is_false")]
    pub keep_sheets: bool,
    /// N/m: the surface tension (water is 0.073); 0 is none.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub surface_tension: f32,
    /// Narrow-band FLIP (`flip_band.rs`): particles only this many voxels
    /// deep under the surface, the rest of the liquid kept on the grid;
    /// 0 is off (particles everywhere). At least 2: the surface's level set
    /// looks two voxels in.
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub narrow_band: u32,
}

/// The most voxels deep a narrow band may be.
pub const MAX_NARROW_BAND: u32 = 16;

/// What a description that names no step cap means: any number of steps
/// up to the solver's limit, as before the cap.
fn most_flip_substeps() -> u32 {
    MAX_FLIP_SUBSTEPS
}

fn is_most_flip_substeps(v: &u32) -> bool {
    *v == MAX_FLIP_SUBSTEPS
}

/// One voxel of liquid deep under a narrow band (`flip_band.rs`).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct InteriorCell {
    /// The voxel's index, x fastest.
    pub cell: u32,
    /// How deep under the surface it is, in voxels.
    pub depth: u16,
    /// m/s on its three lower faces (across x, y and z).
    pub velocity: Vec3,
}

impl FlipDesc {
    /// A domain from `min` to `max` with voxels of `voxel_size` and the
    /// provisional defaults: a closed tank, 8 particles per voxel, 95%
    /// FLIP, colliding with bodies.
    pub fn new(id: FlipId, min: Vec3, max: Vec3, voxel_size: f32) -> FlipDesc {
        FlipDesc {
            id,
            domain_min: min,
            domain_max: max,
            voxel_size,
            particles_per_cell: 8,
            fills: Vec::new(),
            emitters: Vec::new(),
            flip_ratio: 0.95,
            transfer: FlipTransfer::Flip,
            rest: None,
            gravity_scale: 1.0,
            collide: true,
            push_bodies: false,
            no_slip: false,
            closed_walls: [true; 6],
            grow: false,
            substeps: 1,
            cfl: 2.0,
            max_substeps: MAX_FLIP_SUBSTEPS,
            pressure_iterations: 300,
            pressure_tolerance: 1.0e-4,
            max_particles: MAX_FLIP_PARTICLES,
            reseed: false,
            keep_sheets: false,
            surface_tension: 0.0,
            narrow_band: 0,
        }
    }

    /// The domain's own grid.
    pub(crate) fn grid(&self) -> Option<Dims> {
        Some(Dims {
            n: self.dims()?,
            dx: self.voxel_size,
            origin: self.domain_min,
        })
    }

    /// The lattice the solver counts voxels on: [`FlipDesc::grid`], and for
    /// a domain that grows more voxels past every open wall. A narrow band
    /// reaches only as far as [`InteriorCell::cell`] can count.
    pub(crate) fn lattice(&self) -> Option<Dims> {
        let grid = self.grid()?;
        if !self.grow {
            return Some(grid);
        }
        let mut reach = GROW_REACH;
        loop {
            let d = reaching(grid, self.closed_walls, reach);
            if reach == 0 || self.narrow_band == 0 || d.cells() <= u32::MAX as usize {
                return Some(d);
            }
            reach /= 2;
        }
    }

    /// Voxels along x, y and z, or `None` when the domain is empty, the
    /// voxel size isn't positive, or the grid is past [`MAX_FLIP_VOXELS`].
    pub fn dims(&self) -> Option<[usize; 3]> {
        let size = self.voxel_size;
        if !(size > 0.0 && size.is_finite()) {
            return None;
        }
        let mut dims = [0usize; 3];
        let mut total: u64 = 1;
        for (a, dim) in dims.iter_mut().enumerate() {
            let span = self.domain_max[a] - self.domain_min[a];
            if !(span > 0.0 && span.is_finite()) || !self.domain_min[a].is_finite() {
                return None;
            }
            let n = (span / size).ceil().max(1.0);
            if n > MAX_FLIP_VOXELS as f32 {
                return None;
            }
            *dim = n as usize;
            total = total.checked_mul(n as u64)?;
        }
        (total <= MAX_FLIP_VOXELS).then_some(dims)
    }

    /// m³ of liquid each particle stands for.
    pub fn particle_volume(&self) -> f32 {
        self.voxel_size.powi(3) / self.particles_per_cell.max(1) as f32
    }
}

fn is_zero_vec(v: &Vec3) -> bool {
    *v == [0.0; 3]
}

fn is_flip(v: &FlipTransfer) -> bool {
    *v == FlipTransfer::Flip
}

fn is_zero(v: &f32) -> bool {
    *v == 0.0
}

fn is_zero_u32(v: &u32) -> bool {
    *v == 0
}

fn is_false(v: &bool) -> bool {
    !*v
}

/// A FLIP domain's particles at the end of one frame, in id order. This is
/// the domain's whole state: the grid is rebuilt from it every step.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct FlipFrame {
    pub flip: FlipId,
    pub ids: Vec<u64>,
    /// World space.
    pub positions: Vec<Vec3>,
    /// m/s.
    pub velocities: Vec<Vec3>,
    /// With [`FlipTransfer::Apic`], each particle's velocity gradient
    /// (1/s, row-major: entry `3 * a + b` is how velocity component `a`
    /// changes along axis `b`); empty with FLIP.
    #[serde(default)]
    pub affine: Vec<[f32; 9]>,
    /// With [`FlipDesc::rest`], each particle's rest positions, one per
    /// layer, particle by particle (`layers * len()` entries); empty
    /// without.
    #[serde(default)]
    pub rest: Vec<Vec3>,
    /// Each rest layer's distortion since it was anchored, in the same
    /// order: [`crate::rest_weight`] turns it into the layer's weight.
    #[serde(default)]
    pub rest_distortion: Vec<f32>,
    /// The id the next new particle gets.
    pub next_id: u64,
    /// m³ of liquid each particle stands for (voxel volume over particles
    /// per voxel); a mesher can take a radius from it.
    pub particle_volume: f32,
    /// The domain's voxel size.
    pub voxel_size: f32,
    /// Narrow band only (empty otherwise): the liquid deeper than the band,
    /// in voxel order. It is state, like the particles.
    #[serde(default)]
    pub interior: Vec<InteriorCell>,
    /// The domain grid's low corner (world) and voxels along x, y and z:
    /// where [`InteriorCell::cell`] lies.
    #[serde(default)]
    pub grid_origin: Vec3,
    #[serde(default)]
    pub grid_size: [u32; 3],
    /// Narrow band only: m³ of liquid the domain should hold (its volume
    /// when the band started, plus what emitters added since, less what
    /// left through open walls); 0 before. The band's volume correction
    /// steers [`FlipFrame::volume`] towards it.
    #[serde(default)]
    pub band_volume: f64,
}

impl FlipFrame {
    /// The centre (world) of a deep voxel of [`FlipFrame::interior`].
    pub fn interior_centre(&self, cell: &InteriorCell) -> Vec3 {
        let c = cell.cell;
        let [nx, ny, _] = self.grid_size.map(|n| n.max(1));
        let ijk = [c % nx, (c / nx) % ny, c / (nx * ny)];
        [0, 1, 2].map(|a| self.grid_origin[a] + (ijk[a] as f32 + 0.5) * self.voxel_size)
    }

    pub fn len(&self) -> usize {
        self.ids.len()
    }

    pub fn is_empty(&self) -> bool {
        self.ids.is_empty()
    }

    /// m³ of liquid: particles times the volume of one, and the voxels
    /// under a narrow band.
    pub fn volume(&self) -> f64 {
        self.len() as f64 * f64::from(self.particle_volume)
            + self.interior.len() as f64 * f64::from(self.voxel_size).powi(3)
    }

    /// Adds one particle and gives it the next id: no velocity gradient
    /// (when the others carry one), and with `rest` fresh rest layers
    /// where it is (when the others carry them).
    pub(crate) fn push(&mut self, position: Vec3, velocity: Vec3, rest: Option<&RestLayers>) {
        let had = self.len();
        self.ids.push(self.next_id);
        self.positions.push(position);
        self.velocities.push(velocity);
        if !self.affine.is_empty() {
            self.affine.push([0.0; 9]);
        }
        if let Some(settings) = rest
            && (had == 0 || !self.rest.is_empty())
        {
            crate::rest::start(
                settings,
                position,
                &mut self.rest,
                &mut self.rest_distortion,
            );
        }
        self.next_id += 1;
    }

    /// Whether every list has one entry per particle.
    pub(crate) fn is_consistent(&self) -> bool {
        self.positions.len() == self.ids.len()
            && self.velocities.len() == self.ids.len()
            && (self.affine.is_empty() || self.affine.len() == self.ids.len())
            && self.rest.len() == self.rest_distortion.len()
            && (self.ids.is_empty() || self.rest.len().is_multiple_of(self.ids.len()))
    }

    /// Keeps the particles `keep` says yes to, in order.
    pub(crate) fn retain(&mut self, keep: &[bool]) {
        fn go<T>(v: &mut Vec<T>, keep: &[bool]) {
            let mut i = 0;
            v.retain(|_| {
                i += 1;
                keep[i - 1]
            });
        }
        go(&mut self.ids, keep);
        go(&mut self.positions, keep);
        go(&mut self.velocities, keep);
        if self.affine.len() == keep.len() {
            go(&mut self.affine, keep);
        } else {
            self.affine.clear();
        }
        let layers = self.rest.len() / keep.len().max(1);
        if layers > 0 && self.rest.len() == layers * keep.len() {
            let wide: Vec<bool> = keep
                .iter()
                .flat_map(|&k| std::iter::repeat_n(k, layers))
                .collect();
            go(&mut self.rest, &wide);
            go(&mut self.rest_distortion, &wide);
        } else {
            self.rest.clear();
            self.rest_distortion.clear();
        }
    }

    /// Takes away the liquid outside `keep`, a part of this frame's grid
    /// `grid`. Returns the m³ taken.
    pub(crate) fn leave_outside(&mut self, keep: &Dims, grid: &Dims) -> f64 {
        let before = self.volume();
        let inside: Vec<bool> = (self.positions.iter())
            .map(|p| crate::flip_seed::in_domain(keep, *p))
            .collect();
        self.retain(&inside);
        self.interior.retain(|c| {
            let [i, j, k] = grid.ijk(c.cell as usize);
            crate::flip_seed::in_domain(keep, grid.cell_centre(i, j, k))
        });
        before - self.volume()
    }

    /// The particles at `picked`, as a liquid of their own: same settings,
    /// next id and grid, without deep voxels.
    pub(crate) fn part(&self, picked: &[usize]) -> FlipFrame {
        let layers = self.rest_layers();
        let wide = || picked.iter().flat_map(|&i| i * layers..(i + 1) * layers);
        let affine = !self.affine.is_empty();
        FlipFrame {
            flip: self.flip,
            ids: picked.iter().map(|&i| self.ids[i]).collect(),
            positions: picked.iter().map(|&i| self.positions[i]).collect(),
            velocities: picked.iter().map(|&i| self.velocities[i]).collect(),
            affine: if affine {
                picked.iter().map(|&i| self.affine[i]).collect()
            } else {
                Vec::new()
            },
            rest: wide().map(|i| self.rest[i]).collect(),
            rest_distortion: wide().map(|i| self.rest_distortion[i]).collect(),
            next_id: self.next_id,
            particle_volume: self.particle_volume,
            voxel_size: self.voxel_size,
            interior: Vec::new(),
            grid_origin: self.grid_origin,
            grid_size: self.grid_size,
            band_volume: self.band_volume,
        }
    }

    /// Adds the particles of `other`.
    pub(crate) fn append(&mut self, mut other: FlipFrame) {
        self.ids.append(&mut other.ids);
        self.positions.append(&mut other.positions);
        self.velocities.append(&mut other.velocities);
        self.affine.append(&mut other.affine);
        self.rest.append(&mut other.rest);
        self.rest_distortion.append(&mut other.rest_distortion);
    }

    /// Rest layers per particle (0 without rest positions).
    pub fn rest_layers(&self) -> usize {
        self.rest.len() / self.ids.len().max(1)
    }
}

fn bad<T>(message: String) -> Result<T> {
    Err(PhysicsError::InvalidSetup(message))
}

/// Checks a FLIP domain.
pub(crate) fn validate_flip(f: &FlipDesc, pose_ok: impl Fn(&Pose) -> bool) -> Result<()> {
    let id = f.id.0;
    if !(f.voxel_size > 0.0 && f.voxel_size.is_finite()) {
        return bad(format!("liquid {id}: the voxel size must be above 0"));
    }
    let corners_ok = (0..3).all(|a| {
        f.domain_min[a].is_finite()
            && f.domain_max[a].is_finite()
            && f.domain_max[a] > f.domain_min[a]
    });
    if !corners_ok {
        return bad(format!("liquid {id}: the domain is empty or not finite"));
    }
    if f.dims().is_none() {
        return bad(format!(
            "liquid {id}: the domain has more than {MAX_FLIP_VOXELS} voxels; use bigger voxels"
        ));
    }
    if f.particles_per_cell == 0 || f.particles_per_cell > MAX_PARTICLES_PER_CELL {
        return bad(format!(
            "liquid {id}: particles per voxel are 1 to {MAX_PARTICLES_PER_CELL}"
        ));
    }
    let ratio_ok = (0.0..=1.0).contains(&f.flip_ratio);
    let numbers_ok = f.gravity_scale.is_finite()
        && f.cfl.is_finite()
        && f.cfl >= 0.0
        && f.pressure_tolerance.is_finite()
        && f.pressure_tolerance > 0.0;
    let tension_ok = f.surface_tension.is_finite() && f.surface_tension >= 0.0;
    if !ratio_ok || !numbers_ok || !tension_ok {
        return bad(format!("liquid {id} has a setting out of range"));
    }
    if f.substeps == 0 || f.substeps > MAX_FLIP_SUBSTEPS {
        return bad(format!(
            "liquid {id}: substeps are 1 to {MAX_FLIP_SUBSTEPS}"
        ));
    }
    if f.max_substeps < f.substeps || f.max_substeps > MAX_FLIP_SUBSTEPS {
        return bad(format!(
            "liquid {id}: max substeps are substeps to {MAX_FLIP_SUBSTEPS}"
        ));
    }
    if f.pressure_iterations == 0 || f.pressure_iterations > MAX_FLIP_PRESSURE_ITERATIONS {
        return bad(format!(
            "liquid {id}: pressure iterations are 1 to {MAX_FLIP_PRESSURE_ITERATIONS}"
        ));
    }
    if f.narrow_band == 1 || f.narrow_band > MAX_NARROW_BAND {
        return bad(format!(
            "liquid {id}: the narrow band is 0 (off) or 2 to {MAX_NARROW_BAND} voxels"
        ));
    }
    if f.max_particles == 0 || f.max_particles > MAX_FLIP_PARTICLES {
        return bad(format!(
            "liquid {id}: the particle cap is 1 to {MAX_FLIP_PARTICLES}"
        ));
    }
    if let Some(rest) = &f.rest {
        rest.validate(&format!("liquid {id}"))?;
    }
    for (n, fill) in f.fills.iter().enumerate() {
        validate_fill(id, n, fill, &pose_ok)?;
    }
    for (n, emitter) in f.emitters.iter().enumerate() {
        validate_emitter(id, n, emitter, &pose_ok)?;
    }
    Ok(())
}

fn positive(v: f32) -> bool {
    v > 0.0 && v.is_finite()
}

fn validate_fill(
    id: u64,
    n: usize,
    fill: &FlipFill,
    pose_ok: &impl Fn(&Pose) -> bool,
) -> Result<()> {
    let shape_ok = match &fill.shape {
        FlipShape::Box { half_extents } => half_extents.iter().all(|&h| positive(h)),
        FlipShape::Sphere { radius } => positive(*radius),
        FlipShape::Mesh { triangles } => {
            !triangles.is_empty() && triangles.iter().flatten().flatten().all(|v| v.is_finite())
        }
        FlipShape::Points { points } => {
            !points.is_empty() && points.iter().flatten().all(|v| v.is_finite())
        }
    };
    if !shape_ok {
        return bad(format!("liquid {id}, fill {n}: its shape is empty or bad"));
    }
    if let FlipShape::Mesh { triangles } = &fill.shape
        && !is_closed(triangles)
    {
        return bad(format!(
            "liquid {id}, fill {n}: the mesh isn't closed, so it has no inside"
        ));
    }
    if !pose_ok(&fill.frame) || !fill.velocity.iter().all(|v| v.is_finite()) {
        return bad(format!("liquid {id}, fill {n} has a bad frame or velocity"));
    }
    Ok(())
}

/// Every edge (between exactly equal corners) is used by an even number of
/// triangles.
fn is_closed(triangles: &[[Vec3; 3]]) -> bool {
    let key = |p: Vec3| p.map(f32::to_bits);
    let mut edges: BTreeMap<([u32; 3], [u32; 3]), u32> = BTreeMap::new();
    for tri in triangles {
        for e in 0..3 {
            let (a, b) = (key(tri[e]), key(tri[(e + 1) % 3]));
            let edge = if a <= b { (a, b) } else { (b, a) };
            *edges.entry(edge).or_default() += 1;
        }
    }
    edges.values().all(|&count| count % 2 == 0)
}

fn validate_emitter(
    id: u64,
    n: usize,
    e: &FlipEmitter,
    pose_ok: &impl Fn(&Pose) -> bool,
) -> Result<()> {
    let shape_ok = match &e.shape {
        FlipEmitterShape::Sphere { radius } => positive(*radius),
        FlipEmitterShape::Box { half_extents } => half_extents.iter().all(|&h| positive(h)),
    };
    if !shape_ok {
        return bad(format!(
            "liquid {id}, emitter {n}: its shape is empty or bad"
        ));
    }
    if !pose_ok(&e.frame) || e.track.iter().any(|p| !pose_ok(p)) {
        return bad(format!("liquid {id}, emitter {n} has a bad frame"));
    }
    if !(e.rate.is_finite() && e.rate >= 0.0) || !e.velocity.iter().all(|v| v.is_finite()) {
        return bad(format!(
            "liquid {id}, emitter {n}: the rate is 0 or more, all finite"
        ));
    }
    if e.end < e.start {
        return bad(format!("liquid {id}, emitter {n} ends before it starts"));
    }
    Ok(())
}
