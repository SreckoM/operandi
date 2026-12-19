//! Operandi's physics (stage 0: rigid bodies on Rapier).
//!
//! This crate knows nothing of Operandi's scene. Core turns the scene into
//! a plain-data [`SimSetup`], hands it over to a [`Simulation`], and turns
//! the answers ([`FrameState`], [`DebugDraw`], [`CacheStatus`]) back into
//! poses and overlays. See README.md for the calls and the stage plan.
//!
//! All names are provisional until the Dynamics behaviour spec lands.

mod avbd_contacts;
mod avbd_joints;
mod avbd_math;
mod avbd_restitution;
mod avbd_solver;
pub mod bake;
mod cache;
mod cloth;
mod cloth_vbd;
mod cloth_world;
mod collider_mesh;
mod constraint;
mod debug_draw;
mod error;
mod events;
pub mod fit;
mod flip;
mod flip_apic;
mod flip_band;
mod flip_grid;
mod flip_islands;
mod flip_level;
mod flip_pressure;
mod flip_reseed;
mod flip_seed;
mod flip_sheet;
mod flip_world;
mod forces;
pub mod hooks;
mod mpm;
mod mpm_axes;
mod mpm_fill;
#[cfg(feature = "gpu")]
mod mpm_gpu;
mod mpm_material;
mod mpm_pb;
mod mpm_world;
pub mod opsim;
#[cfg(feature = "gpu")]
mod particle_gpu;
mod particle_world;
mod particles;
mod rapier_bonds;
mod rapier_joints;
mod rapier_solver;
mod rest;
mod results;
pub mod runner;
mod setup;
mod shape_cache;
mod simulation;
mod smoke;
mod smoke_advect;
#[cfg(feature = "gpu")]
mod smoke_gpu;
#[cfg(feature = "gpu")]
mod smoke_gpu_pressure;
mod smoke_islands;
mod smoke_multigrid;
mod smoke_pressure;
mod smoke_window;
mod smoke_world;
pub mod solver;
mod usd_samples;

pub use cloth::{ClothDesc, ClothFrame, ClothId, ClothSolver, DEFAULT_VBD_PASSES};
pub use constraint::{ConstraintDesc, ConstraintId, ConstraintKind, Motor, touching_pairs};
pub use error::{PhysicsError, Result};
pub use events::{SimEvent, events_between};
pub use flip::{
    FlipDesc, FlipEmitter, FlipEmitterShape, FlipFill, FlipFrame, FlipId, FlipShape, FlipTransfer,
    InteriorCell, MAX_FLIP_PARTICLES, MAX_FLIP_SUBSTEPS, MAX_FLIP_VOXELS, MAX_NARROW_BAND,
};
pub use forces::{
    FalloffCurve, FalloffRegion, ForceDesc, ForceFalloff, ForceId, ForceKind, ForceTrack, GoalDesc,
};
pub use mpm::{
    DEFAULT_PB_ITERATIONS, MAX_MPM_GRID_NODES, MAX_MPM_POINTS, MAX_PB_ITERATIONS, MpmDesc,
    MpmFrame, MpmId, MpmMaterial, MpmSolver, MpmSource,
};
pub use particles::{
    EmitterDesc, EmitterId, EmitterSource, ParticleFrame, ParticleSystemDesc, ParticleSystemId,
};
pub use rest::{MAX_REST_LAYERS, RestLayers, rest_weight};
pub use results::{
    BodyState, CacheStatus, Contact, DebugArrow, DebugDraw, DebugDrawOptions, DebugKind, DebugLine,
    DebugPoint, FrameState, FrameStatus, Outcome, Progress,
};
pub use setup::{
    BodyDesc, BodyId, BodyKind, ColliderDesc, ColliderShape, CollisionGroup, Compute, FrameRate,
    IDENTITY_QUAT, KinematicTrack, MassSpec, Pose, Quat, SimSetup, SolverMethod, SolverSettings,
    Vec3, Velocity,
};
pub use simulation::{FrameView, Simulation};
pub use smoke::{
    FireSettings, MAX_SUBSTEPS as MAX_SMOKE_SUBSTEPS, MAX_VOXELS, SmokeAdvection, SmokeChannel,
    SmokeDesc, SmokeFrame, SmokeId, SmokeShape, SmokeSource,
};

#[cfg(test)]
mod avbd_tests;
#[cfg(test)]
mod bond_tests;
#[cfg(test)]
mod cloth_contact_tests;
#[cfg(test)]
mod cloth_tests;
#[cfg(test)]
mod cloth_vbd_tests;
#[cfg(test)]
mod constraint_tests;
#[cfg(test)]
mod flip_apic_tests;
#[cfg(test)]
mod flip_couple_tests;
#[cfg(test)]
mod flip_island_tests;
#[cfg(test)]
mod flip_quality_tests;
#[cfg(test)]
mod flip_rest_tests;
#[cfg(test)]
mod flip_tests;
#[cfg(test)]
mod forces_tests;
#[cfg(test)]
mod mpm_couple_tests;
#[cfg(all(test, feature = "gpu"))]
mod mpm_gpu_tests;
#[cfg(test)]
mod mpm_pb_tests;
#[cfg(test)]
mod mpm_rest_tests;
#[cfg(test)]
mod mpm_tests;
#[cfg(test)]
mod open_domain_tests;
#[cfg(test)]
mod opsim_tests;
#[cfg(test)]
mod output_tests;
#[cfg(all(test, feature = "gpu"))]
mod particle_gpu_tests;
#[cfg(test)]
mod particle_tests;
#[cfg(test)]
mod rope_tests;
#[cfg(test)]
mod setup_tests;
#[cfg(test)]
mod simulation_tests;
#[cfg(all(test, feature = "gpu"))]
mod smoke_gpu_tests;
#[cfg(test)]
mod smoke_island_tests;
#[cfg(test)]
mod smoke_reflection_tests;
#[cfg(test)]
mod smoke_tests;
#[cfg(test)]
mod speed_probe;
#[cfg(test)]
mod stage1_tests;
#[cfg(test)]
mod step_cap_tests;
#[cfg(test)]
mod test_scenes;
