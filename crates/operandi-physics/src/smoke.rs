//! Smoke and fire (stage 9): plain-data descriptions of a smoke domain and
//! its sources, and the per-frame voxels that come back.
//!
//! A smoke domain is a box of air cut into cubic voxels. Sources put
//! density (smoke), heat, fuel and a push into the voxels they cover; hot
//! air rises and dense smoke sinks (buoyancy), the air swirls (vorticity
//! confinement), forces blow it, rigid bodies block it, and fuel above its
//! ignition temperature burns into flame, heat and more smoke. The solver
//! (`smoke_world.rs`) is an Eulerian grid after Stam 1999 ("Stable
//! Fluids") and Fedkiw, Stam and Jensen 2001 ("Visual Simulation of
//! Smoke"), with the burning step of the usual fuel and temperature model
//! (after Nguyen, Fedkiw and Jensen 2002).
//!
//! Units: metres and seconds. Density and fuel are amounts per voxel
//! without a unit (1 is thick smoke); temperature is kelvin above the
//! ambient air. Names and defaults are provisional.

use serde::{Deserialize, Serialize};

use crate::error::{PhysicsError, Result};
use crate::setup::{Pose, Vec3};

/// A smoke domain's identity: core derives it from the item, in the same
/// number space as bodies, particle systems and cloth (a force's body list
/// can name it).
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct SmokeId(pub u64);

/// The most voxels one domain may have: 16 777 216 (256³). A dense
/// channel of that grid is 64 MB, and the solver keeps about twenty of
/// them (velocity, scratch, the pressure solve in f64), so this is about
/// as far as a desktop goes without a sparse grid.
pub const MAX_VOXELS: u64 = 1 << 24;
/// The most steps the solver may take for one frame.
pub const MAX_SUBSTEPS: u32 = 64;
/// The most pressure iterations a step may ask for.
pub const MAX_PRESSURE_ITERATIONS: u32 = 10_000;

/// What a description that names no step cap means: any number of steps
/// up to the solver's limit, as before the cap.
fn most_substeps() -> u32 {
    MAX_SUBSTEPS
}

fn is_most_substeps(v: &u32) -> bool {
    *v == MAX_SUBSTEPS
}

/// Where a source puts smoke, in its frame's space.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "type")]
#[non_exhaustive]
pub enum SmokeShape {
    /// The voxels whose centres are inside this sphere.
    Sphere { radius: f32 },
    /// The voxels whose centres are inside this box (half sizes).
    Box { half_extents: Vec3 },
    /// The voxels whose centres are within `thickness` of these triangles
    /// (a mesh's surface): a shell, not the inside.
    Surface {
        triangles: Vec<[Vec3; 3]>,
        thickness: f32,
    },
    /// The voxels whose centres are within `radius` of any of these points.
    Points { points: Vec<Vec3>, radius: f32 },
}

/// One source of smoke, heat and fuel.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SmokeSource {
    pub shape: SmokeShape,
    /// The source's frame in world space at the start frame.
    pub frame: Pose,
    /// Its frame per whole frame from `track_first_frame`, when animated;
    /// steps blend between frames.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub track: Vec<Pose>,
    #[serde(default)]
    pub track_first_frame: i32,
    /// Density added per second to each voxel it covers.
    pub density: f32,
    /// Kelvin above ambient: the voxels it covers are heated to at least
    /// this.
    pub temperature: f32,
    /// Fuel added per second to each voxel it covers.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub fuel: f32,
    /// m/s in the frame's space that the source blows the air at, inside
    /// it; zero leaves the air alone.
    #[serde(default, skip_serializing_if = "is_zero_vec")]
    pub velocity: Vec3,
    /// It emits during the steps into frames `start..=end`.
    pub start: i32,
    pub end: i32,
}

impl SmokeSource {
    /// A source of this shape at `frame`: 1 density a second, 300 K hot,
    /// no fuel, emitting into every frame.
    pub fn new(shape: SmokeShape, frame: Pose) -> SmokeSource {
        SmokeSource {
            shape,
            frame,
            track: Vec::new(),
            track_first_frame: 0,
            density: 1.0,
            temperature: 300.0,
            fuel: 0.0,
            velocity: [0.0; 3],
            start: i32::MIN,
            end: i32::MAX,
        }
    }
}

/// How fuel burns (Nguyen, Fedkiw and Jensen 2002, simplified): in a voxel
/// at or above the ignition temperature, fuel burns at `burn_rate`; each
/// unit burned heats the voxel by `heat` and leaves `smoke` density. The
/// flame channel is the fuel burning per second.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct FireSettings {
    /// Kelvin above ambient.
    pub ignition_temperature: f32,
    /// Fuel burned per second in a voxel hot enough.
    pub burn_rate: f32,
    /// Kelvin gained per unit of fuel burned.
    pub heat: f32,
    /// Density made per unit of fuel burned.
    pub smoke: f32,
}

impl Default for FireSettings {
    fn default() -> Self {
        FireSettings {
            ignition_temperature: 150.0,
            burn_rate: 2.0,
            heat: 400.0,
            smoke: 0.5,
        }
    }
}

/// How the air's velocity is carried along each step.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum SmokeAdvection {
    /// MacCormack advection, then the pressure projection.
    #[default]
    MacCormack,
    /// Advection-reflection (Zehnder, Narain and Thomaszewski 2018): half
    /// a step, a projection, the velocity reflected about the projected
    /// one, the second half and a second projection. Keeps much more of
    /// the swirling motion for a second pressure solve per step.
    Reflection,
}

/// One smoke domain: an axis-aligned box of voxels in world space.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SmokeDesc {
    pub id: SmokeId,
    /// The domain's corners in world space. The far corner is moved out to
    /// a whole number of voxels.
    pub domain_min: Vec3,
    pub domain_max: Vec3,
    /// Metres along each voxel's side.
    pub voxel_size: f32,
    pub sources: Vec<SmokeSource>,
    /// m/s² per unit of density that smoke sinks (against "up", which is
    /// against gravity, or +Y without gravity). Smoke itself has no weight
    /// otherwise.
    pub density_weight: f32,
    /// m/s² per kelvin that hot air rises.
    pub heat_lift: f32,
    /// Share of density and of heat lost per second (0: kept).
    pub density_dissipation: f32,
    pub temperature_dissipation: f32,
    /// Vorticity confinement (Fedkiw et al. 2001): how much small swirls
    /// lost to the grid are put back, 0 for none.
    pub vorticity: f32,
    /// Fuel burns when this is set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fire: Option<FireSettings>,
    /// Rigid bodies block the air (one way: smoke doesn't push them).
    pub collide: bool,
    /// The domain has no far end: past its open sides the smoke goes on and
    /// the boxes the solver works in follow it (`smoke_islands.rs`); closed
    /// walls stay where they are. It stops growing where the box around
    /// all the smoke would pass [`MAX_VOXELS`].
    #[serde(default, skip_serializing_if = "is_false")]
    pub grow: bool,
    /// Which domain walls are closed (air can't pass), in the order −X,
    /// +X, −Y, +Y, −Z, +Z; the others are open (smoke leaves through them).
    #[serde(default, skip_serializing_if = "all_open")]
    pub closed_walls: [bool; 6],
    /// The fewest steps per frame.
    pub substeps: u32,
    /// More steps when the air moves fast: a step moves nothing further
    /// than this many voxels (the CFL number); 0 keeps `substeps`.
    pub cfl: f32,
    /// The most steps `cfl` may ask for in a frame, so fast air costs at
    /// most this many pressure solves; past it a step moves further than
    /// `cfl` voxels.
    #[serde(default = "most_substeps", skip_serializing_if = "is_most_substeps")]
    pub max_substeps: u32,
    /// The pressure solve stops after this many iterations, or once its
    /// residual is below `pressure_tolerance` of where it started.
    pub pressure_iterations: u32,
    pub pressure_tolerance: f32,
    /// Also hand back the air's velocity per voxel.
    #[serde(default, skip_serializing_if = "is_false")]
    pub output_velocity: bool,
    /// MacCormack (the default) or advection-reflection.
    #[serde(default, skip_serializing_if = "is_maccormack")]
    pub advection: SmokeAdvection,
}

impl SmokeDesc {
    /// A domain from `min` to `max` with voxels of `voxel_size` and the
    /// provisional defaults: rising hot smoke that fades slowly, a little
    /// swirl, open walls, colliding with bodies.
    pub fn new(id: SmokeId, min: Vec3, max: Vec3, voxel_size: f32) -> SmokeDesc {
        SmokeDesc {
            id,
            domain_min: min,
            domain_max: max,
            voxel_size,
            sources: Vec::new(),
            density_weight: 0.5,
            heat_lift: 0.034,
            density_dissipation: 0.0,
            temperature_dissipation: 0.5,
            vorticity: 0.3,
            fire: None,
            collide: true,
            grow: false,
            closed_walls: [false; 6],
            substeps: 1,
            cfl: 2.0,
            max_substeps: MAX_SUBSTEPS,
            pressure_iterations: 200,
            pressure_tolerance: 1.0e-4,
            output_velocity: false,
            advection: SmokeAdvection::MacCormack,
        }
    }

    /// The lattice the solver counts voxels on: the domain's own, or for a
    /// domain that grows one that reaches [`GROW_REACH`] voxels further on
    /// every open side (the domain's voxels stay where they are). Nothing
    /// is kept for the voxels, so its size costs nothing.
    pub(crate) fn lattice(&self) -> Option<crate::smoke_advect::Dims> {
        let dims = self.dims()?;
        Some(reaching(
            crate::smoke_advect::Dims {
                n: dims,
                dx: self.voxel_size,
                origin: self.domain_min,
            },
            self.closed_walls,
            if self.grow { GROW_REACH } else { 0 },
        ))
    }

    /// Voxels along x, y and z, or `None` when the domain is empty, the
    /// voxel size isn't positive, or the grid is past [`MAX_VOXELS`].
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
            if n > MAX_VOXELS as f32 {
                return None;
            }
            *dim = n as usize;
            total = total.checked_mul(n as u64)?;
        }
        (total <= MAX_VOXELS).then_some(dims)
    }
}

/// How many voxels past an open side a growing domain may reach: far
/// enough not to matter (over 100 m at 5 cm), near enough that positions
/// counted from the far corner stay exact to a thousandth of a voxel.
pub(crate) const GROW_REACH: usize = 2048;

/// Grid `d` with `reach` more voxels on every side that isn't `closed`.
pub(crate) fn reaching(
    d: crate::smoke_advect::Dims,
    closed: [bool; 6],
    reach: usize,
) -> crate::smoke_advect::Dims {
    let mut out = d;
    for a in 0..3 {
        if !closed[2 * a] {
            out.n[a] += reach;
            out.origin[a] -= reach as f32 * d.dx;
        }
        if !closed[2 * a + 1] {
            out.n[a] += reach;
        }
    }
    out
}

fn is_zero(v: &f32) -> bool {
    *v == 0.0
}

fn is_zero_vec(v: &Vec3) -> bool {
    *v == [0.0; 3]
}

fn is_maccormack(v: &SmokeAdvection) -> bool {
    *v == SmokeAdvection::MacCormack
}

fn is_false(v: &bool) -> bool {
    !*v
}

fn all_open(walls: &[bool; 6]) -> bool {
    walls.iter().all(|w| !w)
}

/// A channel of a [`SmokeFrame`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SmokeChannel {
    Density,
    Temperature,
    Fuel,
    Flame,
}

/// A smoke domain at the end of one frame. Only the box around the voxels
/// with anything in them is kept (`active_min..active_max`, voxel indices,
/// the far end excluded); the channels are dense over that box, x fastest,
/// then y, then z. Everything outside it is zero.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SmokeFrame {
    pub smoke: SmokeId,
    /// Voxels along x, y and z of the whole domain.
    pub dims: [u32; 3],
    /// The domain's near corner (the corner of voxel 0, 0, 0), world space.
    pub origin: Vec3,
    pub voxel_size: f32,
    pub active_min: [u32; 3],
    pub active_max: [u32; 3],
    pub density: Vec<f32>,
    /// Kelvin above ambient.
    pub temperature: Vec<f32>,
    pub fuel: Vec<f32>,
    /// Fuel burning per second (0 where nothing burns).
    pub flame: Vec<f32>,
    /// The air's velocity at each voxel's centre, m/s; only when the
    /// domain asks for it (`SmokeDesc::output_velocity`).
    #[serde(default)]
    pub velocity: Vec<Vec3>,
}

impl SmokeFrame {
    /// Voxels along each side of the active box.
    pub fn active_dims(&self) -> [u32; 3] {
        [0, 1, 2].map(|a| self.active_max[a].saturating_sub(self.active_min[a]))
    }

    /// How many voxels the active box holds.
    pub fn active_len(&self) -> usize {
        self.active_dims().iter().map(|&n| n as usize).product()
    }

    /// Whether every channel has one value per active voxel.
    pub(crate) fn is_consistent(&self) -> bool {
        let n = self.active_len();
        [&self.density, &self.temperature, &self.fuel, &self.flame]
            .iter()
            .all(|c| c.len() == n)
            && (self.velocity.is_empty() || self.velocity.len() == n)
            && (0..3).all(|a| {
                self.active_min[a] <= self.active_max[a] && self.active_max[a] <= self.dims[a]
            })
    }

    /// The values of one channel over the active box.
    pub fn channel(&self, channel: SmokeChannel) -> &[f32] {
        match channel {
            SmokeChannel::Density => &self.density,
            SmokeChannel::Temperature => &self.temperature,
            SmokeChannel::Fuel => &self.fuel,
            SmokeChannel::Flame => &self.flame,
        }
    }

    /// A voxel's value (zero outside the active box or the domain).
    pub fn value(&self, channel: SmokeChannel, voxel: [u32; 3]) -> f32 {
        self.active_index(voxel)
            .map_or(0.0, |i| self.channel(channel)[i])
    }

    fn active_index(&self, voxel: [u32; 3]) -> Option<usize> {
        let d = self.active_dims();
        let mut local = [0usize; 3];
        for a in 0..3 {
            if voxel[a] < self.active_min[a] || voxel[a] >= self.active_max[a] {
                return None;
            }
            local[a] = (voxel[a] - self.active_min[a]) as usize;
        }
        Some(local[0] + d[0] as usize * (local[1] + d[1] as usize * local[2]))
    }

    /// The world position of a voxel's centre.
    pub fn voxel_centre(&self, voxel: [u32; 3]) -> Vec3 {
        [0, 1, 2].map(|a| self.origin[a] + (voxel[a] as f32 + 0.5) * self.voxel_size)
    }

    /// Every voxel of a channel that isn't zero, with its index in the
    /// whole domain, x fastest. This is what a VDB writer needs.
    pub fn voxels(&self, channel: SmokeChannel) -> impl Iterator<Item = ([u32; 3], f32)> + '_ {
        let d = self.active_dims();
        let min = self.active_min;
        self.channel(channel)
            .iter()
            .enumerate()
            .filter(|(_, v)| **v != 0.0)
            .map(move |(i, &v)| {
                let i = i as u32;
                let x = i % d[0];
                let y = (i / d[0]) % d[1];
                let z = i / (d[0] * d[1]);
                ([min[0] + x, min[1] + y, min[2] + z], v)
            })
    }

    /// The sum of a channel over the domain.
    pub fn total(&self, channel: SmokeChannel) -> f64 {
        self.channel(channel).iter().map(|&v| f64::from(v)).sum()
    }
}

fn bad<T>(message: String) -> Result<T> {
    Err(PhysicsError::InvalidSetup(message))
}

/// Checks a smoke domain.
pub(crate) fn validate_smoke(s: &SmokeDesc, pose_ok: impl Fn(&Pose) -> bool) -> Result<()> {
    let id = s.id.0;
    if !(s.voxel_size > 0.0 && s.voxel_size.is_finite()) {
        return bad(format!("smoke {id}: the voxel size must be above 0"));
    }
    let corners_ok = (0..3).all(|a| {
        s.domain_min[a].is_finite()
            && s.domain_max[a].is_finite()
            && s.domain_max[a] > s.domain_min[a]
    });
    if !corners_ok {
        return bad(format!("smoke {id}: the domain is empty or not finite"));
    }
    if s.dims().is_none() {
        return bad(format!(
            "smoke {id}: the domain has more than {MAX_VOXELS} voxels; use bigger voxels"
        ));
    }
    let numbers = [
        s.density_weight,
        s.heat_lift,
        s.density_dissipation,
        s.temperature_dissipation,
        s.vorticity,
        s.cfl,
        s.pressure_tolerance,
    ];
    if !numbers.iter().all(|v| v.is_finite())
        || [
            s.density_dissipation,
            s.temperature_dissipation,
            s.vorticity,
            s.cfl,
        ]
        .iter()
        .any(|&v| v < 0.0)
        || s.pressure_tolerance <= 0.0
    {
        return bad(format!("smoke {id} has a setting out of range"));
    }
    if s.substeps == 0 || s.substeps > MAX_SUBSTEPS {
        return bad(format!("smoke {id}: substeps are 1 to {MAX_SUBSTEPS}"));
    }
    if s.max_substeps < s.substeps || s.max_substeps > MAX_SUBSTEPS {
        return bad(format!(
            "smoke {id}: max substeps are substeps to {MAX_SUBSTEPS}"
        ));
    }
    if s.pressure_iterations == 0 || s.pressure_iterations > MAX_PRESSURE_ITERATIONS {
        return bad(format!(
            "smoke {id}: pressure iterations are 1 to {MAX_PRESSURE_ITERATIONS}"
        ));
    }
    if let Some(f) = s.fire {
        let values = [f.ignition_temperature, f.burn_rate, f.heat, f.smoke];
        if !values.iter().all(|v| v.is_finite())
            || f.burn_rate <= 0.0
            || f.heat < 0.0
            || f.smoke < 0.0
        {
            return bad(format!("smoke {id} has a fire setting out of range"));
        }
    }
    for (n, source) in s.sources.iter().enumerate() {
        validate_source(id, n, source, &pose_ok)?;
    }
    Ok(())
}

fn validate_source(
    id: u64,
    n: usize,
    s: &SmokeSource,
    pose_ok: &impl Fn(&Pose) -> bool,
) -> Result<()> {
    let positive = |v: f32| v > 0.0 && v.is_finite();
    let shape_ok = match &s.shape {
        SmokeShape::Sphere { radius } => positive(*radius),
        SmokeShape::Box { half_extents } => half_extents.iter().all(|&h| positive(h)),
        SmokeShape::Surface {
            triangles,
            thickness,
        } => {
            !triangles.is_empty()
                && positive(*thickness)
                && triangles.iter().flatten().flatten().all(|v| v.is_finite())
        }
        SmokeShape::Points { points, radius } => {
            !points.is_empty()
                && positive(*radius)
                && points.iter().flatten().all(|v| v.is_finite())
        }
    };
    if !shape_ok {
        return bad(format!("smoke {id}, source {n}: its shape is empty or bad"));
    }
    if !pose_ok(&s.frame) || s.track.iter().any(|p| !pose_ok(p)) {
        return bad(format!("smoke {id}, source {n} has a bad frame"));
    }
    let amounts = [s.density, s.temperature, s.fuel];
    if !amounts.iter().chain(&s.velocity).all(|v| v.is_finite()) || s.density < 0.0 || s.fuel < 0.0
    {
        return bad(format!(
            "smoke {id}, source {n}: density and fuel are 0 or more, all finite"
        ));
    }
    if s.end < s.start {
        return bad(format!("smoke {id}, source {n} ends before it starts"));
    }
    Ok(())
}
