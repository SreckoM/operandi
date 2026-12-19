//! Stepping the FLIP liquid (stage 10). [`crate::Simulation`] runs it
//! after the smoke each frame, against the rigid bodies of the frame
//! before and now (blended per step, so moving bodies push the liquid).
//!
//! Each step, after Zhu and Bridson 2005 and Bridson's "Fluid Simulation
//! for Computer Graphics" (2nd ed., chapters on FLIP and liquids):
//!
//! 1. emitters add particles (`flip_seed.rs`);
//! 2. voxels whose centres are inside a body turn solid, with the body's
//!    velocity (as for smoke);
//! 3. the particles' velocity goes onto the MAC grid and voxels holding a
//!    particle are liquid (`flip_grid.rs`); a copy is kept;
//! 4. gravity and the setup's forces change the velocity;
//! 5. the pressure projection makes the liquid incompressible, with zero
//!    pressure in the air (the free surface) and the bodies' velocity at
//!    their faces (`flip_pressure.rs`);
//! 6. the new velocity is extended into the air again;
//! 7. each particle takes the grid's change since the copy (FLIP) blended
//!    with the grid's velocity (PIC) by `flip_ratio`, and moves through
//!    the grid velocity with a midpoint (RK2) step;
//! 8. particles inside a body are pushed out to its surface, losing their
//!    velocity into it (and along it, for no-slip); closed walls hold them
//!    and open walls let them go.
//!
//! With `FlipDesc::push_bodies` the projection of step 5 also moves the
//! dynamic bodies the liquid touches (`flip_couple.rs`).
//!
//! A step works only on a box of voxels around each separate piece of
//! liquid (`flip_islands.rs`), so a big domain costs no more than the
//! liquid in it.
//!
//! The particles are the whole state, so a frame's particles are all a
//! resume needs. One thread where order matters, fixed blocks elsewhere:
//! the same input gives the same bits.

use rapier3d::math::Vector;

use crate::error::{PhysicsError, Result};
use crate::flip::{
    FlipDesc, FlipFrame, FlipTransfer, InteriorCell, MAX_FLIP_SUBSTEPS, MAX_FLIP_VOXELS,
};
use crate::flip_apic::{affine_at, to_grid_affine};
use crate::flip_band::{BandStep, merge, unpack, update_band};
use crate::flip_grid::{
    Faces, cell_of, centre_velocities, extrapolate, grid_point, liquid_cells, liquid_faces,
    to_grid, velocity_at,
};
use crate::flip_islands::{boxes, members, rejoin};
use crate::flip_level::{SolidFaces, curvature, liquid_level, solid_faces};
use crate::flip_pressure::{
    LiquidBoundary, enforce_shut, liquid_outflow, project_liquid, volume_targets,
    with_solid_neighbours,
};
use crate::flip_reseed::{ReseedTime, reseed};
use crate::flip_seed::{PlacedCollider, StepTime, emit, fill};
use crate::flip_sheet::keep_sheets;
use crate::forces::{ForceField, Probe};
use crate::particle_world::blend;
use crate::rest::{self, RestLayers};
use crate::results::FrameState;
use crate::setup::{BodyId, IDENTITY_QUAT, SimSetup};
use crate::shape_cache::ShapeCache;
use crate::smoke_advect::{Dims, par_map};
use crate::smoke_pressure::for_each_face;
use crate::smoke_window::Window;
use crate::smoke_world::{SmokeCollider, Solids, array, body_colliders, mark_solids, vector};

#[path = "flip_couple.rs"]
mod couple;
use crate::mpm_world::couple as carry;
use crate::mpm_world::{Mover, Pushed};
use couple::Afloat;

/// kg/m³: a force in newtons acts on a voxel's worth of water.
const WATER_DENSITY: f32 = 1000.0;
/// How far out of a body, in voxels, a pushed-out particle lands.
const SURFACE_MARGIN: f32 = 0.01;
/// How far inside a closed wall, in voxels, particles are held.
const WALL_MARGIN: f32 = 1.0e-3;

/// The most voxels a step may work on.
const MAX_VOXELS: usize = MAX_FLIP_VOXELS as usize;

/// The most hops a particle takes through one step's velocity field.
const MAX_HOPS: u32 = 32;

/// Voxels of air kept around the liquid's box past what a step reaches:
/// the level set and the curvature look this far.
const BOX_MARGIN: usize = 4;

/// What one step leaves for the tests: the projected grid velocity, the
/// liquid voxels, and (in tests only) each liquid voxel's weighted outflow
/// less its target right after the projection.
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) struct StepReport {
    pub vel: Faces,
    pub wet: Vec<bool>,
    pub residual: Vec<f64>,
}

/// A domain and its grid.
#[derive(Clone)]
pub(crate) struct FlipRun {
    pub desc: FlipDesc,
    /// The voxels a step works on: the whole domain, or the box around
    /// its liquid ([`FlipRun::around_liquid`]).
    pub d: Dims,
    /// The domain's walls: what holds the particles or lets them go.
    walls: Walls,
    /// m/s², the setup's gravity times the domain's scale.
    gravity: [f32; 3],
}

/// A domain's box and which of its walls are closed.
#[derive(Clone, Copy)]
struct Walls {
    d: Dims,
    closed: [bool; 6],
}

impl FlipRun {
    /// This domain cut down to one box of voxels around (a separate piece
    /// of) its liquid, so a step costs what the liquid costs and not what
    /// the domain does. Where the box ends inside the domain its walls are
    /// open, which is what the air beyond them is to the liquid.
    fn cut_to(&mut self, window: &Window) {
        self.d = window.dims(&self.walls.d);
        self.desc.closed_walls = window.closed(&self.walls.d, self.walls.closed);
    }
}

pub(crate) struct FlipWorld {
    pub(crate) runs: Vec<FlipRun>,
    colliders: Vec<SmokeCollider>,
    forces: ForceField,
    frame_seconds: f32,
    frame_start: i32,
    seed: u64,
}

/// The bodies and the moment of one step.
pub(crate) struct Moment<'a> {
    pub before: &'a FrameState,
    pub now: &'a FrameState,
    pub frame: i32,
    /// How far through the frame the step ends, and its length in seconds.
    pub t: f32,
    pub h: f32,
    /// Which step of the frame this is (from 0).
    pub step: u32,
}

impl FlipWorld {
    /// `None` when the setup has no liquid.
    pub fn new(setup: &SimSetup, shapes: &mut ShapeCache) -> Result<Option<FlipWorld>> {
        if setup.flips.is_empty() {
            return Ok(None);
        }
        let mut descs = setup.flips.clone();
        descs.sort_by_key(|f| f.id);
        let s = &setup.settings;
        let runs = descs
            .into_iter()
            .map(|desc| {
                let d = desc.lattice().ok_or_else(|| {
                    PhysicsError::InvalidSetup(format!("liquid {} has a bad grid", desc.id.0))
                })?;
                let gravity = s.gravity.map(|g| g * desc.gravity_scale);
                let walls = Walls {
                    d,
                    closed: desc.closed_walls,
                };
                Ok(FlipRun {
                    desc,
                    d,
                    walls,
                    gravity,
                })
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(Some(FlipWorld {
            runs,
            colliders: body_colliders(setup, shapes),
            forces: ForceField::new(
                &setup.forces,
                &[],
                s.frame_rate.frame_seconds(),
                s.frame_start,
            ),
            frame_seconds: s.frame_rate.frame_seconds() as f32,
            frame_start: s.frame_start,
            seed: s.seed,
        }))
    }

    /// The steps each domain's next frame takes from `state`.
    #[cfg(test)]
    pub(crate) fn steps(&self, state: &[FlipFrame]) -> Vec<u32> {
        (self.runs.iter().zip(state))
            .map(|(run, particles)| self.steps_for(run, particles))
            .collect()
    }

    /// Every domain's starting liquid, outside the bodies of `bodies`.
    pub fn start(&self, bodies: &FrameState) -> Vec<FlipFrame> {
        self.runs
            .iter()
            .map(|run| {
                let placed = if run.desc.collide {
                    self.placed(bodies, bodies, 1.0)
                } else {
                    Vec::new()
                };
                // The liquid starts inside the domain, grows or not.
                let start = run.desc.grid().unwrap_or(run.d);
                let mut liquid = fill(&run.desc, &start, self.seed, &placed);
                liquid.grid_origin = run.d.origin;
                liquid.grid_size = run.d.n.map(|n| n as u32);
                liquid
            })
            .collect()
    }

    /// The colliders where their bodies are `t` through the step from
    /// `before` to `now`.
    fn placed<'a>(
        &'a self,
        before: &FrameState,
        now: &FrameState,
        t: f32,
    ) -> Vec<PlacedCollider<'a>> {
        self.colliders
            .iter()
            .filter_map(|c| {
                let b = now.body(c.body)?;
                let a = before.body(c.body).unwrap_or(b);
                let body_pose = blend(a, b, t);
                let pose = body_pose * c.offset;
                Some(PlacedCollider {
                    collider: c,
                    aabb: c.shape.compute_aabb(&pose),
                    pose,
                    centre: body_pose.translation,
                    linear: vector(b.velocity.linear),
                    angular: vector(b.velocity.angular),
                })
            })
            .collect()
    }

    /// Steps every domain from the frame before into `frame`. `before` and
    /// `now` are the bodies at those frames, `movers` the dynamic ones as
    /// the solver left them. Returns how far the liquid pushed them, to be
    /// done in order.
    pub fn step(
        &self,
        state: &mut [FlipFrame],
        (before, now): (&FrameState, &FrameState),
        mut movers: Vec<Mover>,
        frame: i32,
    ) -> Vec<Pushed> {
        let mut pushes = Vec::new();
        // The next liquid meets the bodies where this one left them.
        let mut now = std::borrow::Cow::Borrowed(now);
        for (run, particles) in self.runs.iter().zip(state.iter_mut()) {
            let mut afloat = self.carry(run, particles, (before, &now), &movers);
            self.step_run(run, particles, (before, &now), frame, &mut afloat);
            let pushed = carry::pushes(&afloat.carried, &movers, |m| self.wakes_at(run, m));
            if !pushed.is_empty() {
                carry::move_on(&pushed, &mut movers, now.to_mut());
                pushes.extend(pushed);
            }
        }
        pushes
    }

    /// Whether any liquid pushes bodies.
    pub fn pushes_bodies(&self) -> bool {
        (self.runs.iter()).any(|r| r.desc.push_bodies && r.desc.collide)
    }

    fn step_run(
        &self,
        run: &FlipRun,
        particles: &mut FlipFrame,
        (before, now): (&FrameState, &FrameState),
        frame: i32,
        afloat: &mut Afloat,
    ) {
        let steps = self.steps_for(run, particles);
        let h = self.frame_seconds / steps as f32;
        for k in 0..steps {
            let t = (k + 1) as f32 / steps as f32;
            let time = StepTime {
                frame,
                frame_start: self.frame_start,
                frame_seconds: f64::from(self.frame_seconds),
                t0: k as f32 / steps as f32,
                t1: t,
            };
            let had = particles.len();
            emit(&run.desc, self.seed, &time, particles);
            if particles.band_volume > 0.0 {
                let added = (particles.len() - had) as f64;
                particles.band_volume += added * f64::from(particles.particle_volume);
            }
            let reach = self.layers_for(run, particles, h) as usize + BOX_MARGIN;
            // With bodies afloat, every body where this step has it.
            let posed = (!afloat.is_empty()).then(|| self.bodies_at(afloat, (before, now), t));
            let (before, now) = posed.as_ref().map_or((before, now), |p| (p, p));
            let moment = Moment {
                before,
                now,
                frame,
                t,
                h,
                step: k,
            };
            self.step_boxes(run, particles, reach, &moment, afloat);
            afloat.move_on(h);
        }
    }

    /// One step, in a box per separate piece of liquid with `reach` voxels
    /// of air around it (`flip_islands.rs`).
    fn step_boxes(
        &self,
        run: &FlipRun,
        particles: &mut FlipFrame,
        reach: usize,
        m: &Moment,
        afloat: &mut Afloat,
    ) {
        let d = &run.d;
        let narrow = run.desc.narrow_band > 0;
        let mut windows = boxes(d, particles, narrow, reach);
        if run.desc.grow && windows.iter().map(Window::cells).sum::<usize>() > MAX_VOXELS {
            // Too big to follow: what left the domain is gone, as through
            // an open wall.
            let start = run.desc.grid().unwrap_or(run.d);
            let lost = particles.leave_outside(&start, d);
            particles.band_volume = (particles.band_volume - lost).max(0.0);
            windows = boxes(d, particles, narrow, reach);
        }
        let mut boxed = run.clone();
        if let [window] = windows.as_slice() {
            boxed.cut_to(window);
            renumber(&mut particles.interior, |c| window.box_cell(d, c));
            self.substep_afloat(&boxed, particles, &self.solids(&boxed, m), m, afloat);
            renumber(&mut particles.interior, |c| window.domain_cell(d, c));
            return;
        }
        let mut parts = Vec::with_capacity(windows.len());
        let mut next_id = particles.next_id;
        for (window, picked) in windows.iter().zip(members(d, particles, &windows)) {
            boxed.cut_to(window);
            let mut part = particles.part(&picked);
            // Particles one box adds don't take the ids of another's.
            part.next_id = next_id;
            self.substep_afloat(&boxed, &mut part, &self.solids(&boxed, m), m, afloat);
            next_id = part.next_id;
            parts.push(part);
        }
        if let Some(all) = rejoin(parts) {
            *particles = all;
        }
    }

    /// The voxels of the run's box inside a body, with its velocity.
    fn solids(&self, run: &FlipRun, m: &Moment) -> Solids {
        let d = &run.d;
        let mut solids = Solids {
            solid: vec![false; d.cells()],
            velocity: vec![[0.0; 3]; d.cells()],
        };
        if run.desc.collide && !self.colliders.is_empty() {
            mark_solids(&self.colliders, d, m.before, m.now, m.t, &mut solids);
        }
        solids
    }

    /// Steps for this frame: at least the domain's substeps, more when the
    /// fastest particle (plus a frame of gravity) would cross more than
    /// `cfl` voxels in one (up to the domain's `max_substeps`), or surface
    /// tension needs shorter steps.
    fn steps_for(&self, run: &FlipRun, particles: &FlipFrame) -> u32 {
        let desc = &run.desc;
        if desc.cfl <= 0.0 {
            let capillary = capillary_steps(desc, self.frame_seconds) as u32;
            return capillary.clamp(desc.substeps, MAX_FLIP_SUBSTEPS);
        }
        let fastest = particles
            .velocities
            .iter()
            .chain(particles.interior.iter().map(|c| &c.velocity))
            .fold(0.0f32, |m, v| m.max(length(*v)));
        let speed = fastest + length(run.gravity) * self.frame_seconds;
        let needed = (speed * self.frame_seconds / (desc.cfl * run.d.dx)).ceil();
        if !needed.is_finite() {
            return MAX_FLIP_SUBSTEPS;
        }
        // Surface tension blows up past its own step, so the cap is only
        // on what speed asks for.
        let needed = needed.min(desc.max_substeps as f32);
        let capillary = capillary_steps(desc, self.frame_seconds);
        (needed.max(capillary) as u32).clamp(desc.substeps, MAX_FLIP_SUBSTEPS)
    }

    /// How many voxels into the air a step of `h` seconds needs the
    /// velocity: as far as the fastest particle moves, and two more.
    fn layers_for(&self, run: &FlipRun, particles: &FlipFrame, h: f32) -> u32 {
        let fastest = particles
            .velocities
            .iter()
            .fold(0.0f32, |s, v| s.max(length(*v)));
        let reach = fastest * h / run.d.dx;
        if reach.is_finite() {
            (reach.ceil() as u32).clamp(1, 2 * MAX_FLIP_SUBSTEPS) + 2
        } else {
            2
        }
    }

    /// One step of `m.h` seconds with no body afloat. Returns what the
    /// tests look at.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn substep(
        &self,
        run: &FlipRun,
        particles: &mut FlipFrame,
        solids: &Solids,
        m: &Moment,
    ) -> StepReport {
        self.substep_afloat(run, particles, solids, m, &mut Afloat::default())
    }

    /// One step of `m.h` seconds, which pushes the bodies `afloat`.
    fn substep_afloat(
        &self,
        run: &FlipRun,
        particles: &mut FlipFrame,
        solids: &Solids,
        m: &Moment,
        afloat: &mut Afloat,
    ) -> StepReport {
        let d = &run.d;
        // Particles from here on are new this step (reseeded, seeded under
        // the band or bridging a sheet): they take their rest layers from
        // their neighbours.
        let first_new = particles.next_id;
        let layers = self.layers_for(run, particles, m.h);
        let apic = run.desc.transfer == FlipTransfer::Apic;
        // Liquid seeded or emitted since starts without a gradient.
        if apic {
            particles.affine.resize(particles.len(), [0.0; 9]);
        } else {
            particles.affine.clear();
        }
        let mut transfer = if apic {
            to_grid_affine(
                d,
                &particles.positions,
                &particles.velocities,
                &particles.affine,
            )
        } else {
            to_grid(d, &particles.positions, &particles.velocities)
        };
        let mut liquid = liquid_cells(d, &particles.positions, &solids.solid);
        let interior = (run.desc.narrow_band > 0).then(|| unpack(d, &particles.interior));
        if let Some(deep) = &interior {
            merge(&mut transfer, deep);
            for ((l, &deep), &solid) in liquid.iter_mut().zip(&deep.liquid).zip(&solids.solid) {
                *l |= deep && !solid;
            }
        }
        // Every face a particle samples got some of that particle's own
        // weight, so the old velocity needs no extending: faces nothing
        // reached are just zeroed.
        let mut old = transfer.vel;
        let mut old_known = transfer.known;
        extrapolate(d, &mut old, &mut old_known, 0);
        let mut vel = old.clone();
        for (axis, field) in vel.iter_mut().enumerate() {
            let dv = run.gravity[axis] * m.h;
            if dv != 0.0 {
                field.iter_mut().for_each(|v| *v += dv);
            }
        }
        if !self.forces.is_empty() {
            self.add_field_forces(run, &mut vel, &liquid, m);
        }
        let mut placed = if run.desc.collide {
            self.placed(m.before, m.now, m.t)
        } else {
            Vec::new()
        };
        let deep = interior.as_ref().map(|i| i.liquid.as_slice());
        if run.desc.narrow_band > 0 && particles.band_volume <= 0.0 {
            particles.band_volume = particles.volume();
        }
        let (faces, wet, residual) = self.project(
            run,
            particles,
            &mut vel,
            (&liquid, deep),
            solids,
            (&mut placed, afloat),
            m.h,
        );
        let mut known = liquid_faces(d, &wet);
        let free = vel.clone();
        extrapolate(d, &mut vel, &mut known, layers);
        fall_freely(&mut vel, &known, &free, &old_known);
        enforce_shut(&mut vel, &faces.open, &faces.velocity);
        self.move_particles(run, particles, &vel, &old, &placed, m.h);
        if run.desc.reseed {
            let time = ReseedTime {
                seed: self.seed,
                frame: m.frame,
                step: m.step,
            };
            reseed(&run.desc, d, &time, particles, &vel, &solids.solid, &placed);
            if run.desc.keep_sheets {
                keep_sheets(&run.desc, d, &time, particles, &solids.solid, &placed);
            }
        }
        match &interior {
            Some(deep) => {
                let time = ReseedTime {
                    seed: self.seed,
                    frame: m.frame,
                    step: m.step,
                };
                let band = BandStep {
                    h: m.h,
                    time: &time,
                    vel: &vel,
                    start: &liquid,
                    solid: &solids.solid,
                    bodies: &placed,
                };
                update_band(&run.desc, d, particles, deep, &band);
            }
            None => particles.interior.clear(),
        }
        // Last, once the particles are settled for the step: new ones get
        // their rest layers.
        if let Some(settings) = &run.desc.rest {
            advance_rest(d, settings, particles, &vel, m.h);
            inherit_rest(d, settings, particles, first_new);
        }
        StepReport { vel, wet, residual }
    }

    /// The pressure projection (`flip_pressure.rs`) with the level set,
    /// the faces' open shares, the volume correction and surface tension;
    /// shut faces end with the velocity of what shuts them. The bodies
    /// `afloat` take the pressure's push and end with the velocity it
    /// leaves them.
    #[allow(clippy::too_many_arguments)]
    fn project(
        &self,
        run: &FlipRun,
        particles: &FlipFrame,
        vel: &mut Faces,
        (liquid, deep): (&[bool], Option<&[bool]>),
        solids: &Solids,
        (placed, afloat): (&mut [PlacedCollider], &mut Afloat),
        h: f32,
    ) -> (SolidFaces, Vec<bool>, Vec<f64>) {
        let d = &run.d;
        let desc = &run.desc;
        let level = liquid_level(d, &particles.positions, deep, liquid, desc.closed_walls);
        let unknown = with_solid_neighbours(d, &level.liquid, &solids.solid);
        let mut phi = level.phi;
        let inside = -1.0e-3 * d.dx;
        for (p, (&u, &l)) in phi.iter_mut().zip(unknown.iter().zip(&level.liquid)) {
            if u && !l {
                // A solid voxel taken in with the liquid beside it.
                *p = inside;
            }
        }
        let mut faces = solid_faces(
            d,
            desc.closed_walls,
            &solids.solid,
            &solids.velocity,
            placed,
        );
        let floaters = couple::floaters(d, afloat, &faces, placed);
        let mut targets = volume_targets(
            d,
            desc,
            &particles.positions,
            &level.liquid,
            &solids.solid,
            h,
        );
        if desc.narrow_band > 0 {
            hold_band_volume(d, particles, &level.liquid, h, &mut targets);
        }
        let surface = (desc.surface_tension > 0.0).then(|| {
            let scale = desc.surface_tension * h / WATER_DENSITY;
            curvature(d, &phi)
                .into_iter()
                .map(|k| k * scale)
                .collect::<Vec<f32>>()
        });
        let boundary = LiquidBoundary {
            liquid: &unknown,
            phi: &phi,
            open: &faces.open,
            solid_velocity: &faces.velocity,
            closed: desc.closed_walls,
            surface_pressure: surface.as_deref(),
            target: Some(&targets),
            floaters: &floaters,
        };
        let done = project_liquid(
            d,
            vel,
            &boundary,
            desc.pressure_iterations,
            desc.pressure_tolerance,
        );
        // Before the bodies take the push: against the velocity the
        // projection started from, as it was solved.
        let residual = if cfg!(test) && floaters.is_empty() {
            liquid_outflow(d, vel, &boundary)
        } else {
            Vec::new()
        };
        let wet = couple::Wet {
            done: &done,
            solids,
            closed: desc.closed_walls,
            fall: vector(run.gravity) * h,
        };
        couple::take_pressure(d, afloat, &wet, (&mut faces, placed), h);
        enforce_shut(vel, &faces.open, &faces.velocity);
        (faces, level.liquid, residual)
    }

    /// Grid to particle (FLIP/PIC), advection, bodies and walls.
    fn move_particles(
        &self,
        run: &FlipRun,
        particles: &mut FlipFrame,
        vel: &Faces,
        old: &Faces,
        placed: &[PlacedCollider],
        h: f32,
    ) {
        let d = &run.d;
        let desc = &run.desc;
        let ratio = desc.flip_ratio;
        let apic = desc.transfer == FlipTransfer::Apic;
        let moved = par_map(particles.len(), |i| {
            let p = particles.positions[i];
            let v = particles.velocities[i];
            let g = grid_point(d, p);
            let pic = velocity_at(d, vel, g);
            let mut affine = if apic { affine_at(d, vel, g) } else { [0.0; 9] };
            let mut v: [f32; 3] = if apic {
                pic
            } else {
                let before = velocity_at(d, old, g);
                [0, 1, 2].map(|a| ratio * (v[a] + pic[a] - before[a]) + (1.0 - ratio) * pic[a])
            };
            // A particle the step would carry further than the CFL number
            // (the frame's steps were capped, or the projection sped it
            // up) goes in shorter hops through the same velocity, meeting
            // the bodies after each, so it can't skip a thin one.
            let hops = hops_for(length(pic) * h, desc.cfl * d.dx);
            let hop = h / hops as f32;
            let mut p = p;
            for n in 0..hops {
                let k1 = if n == 0 {
                    pic
                } else {
                    velocity_at(d, vel, grid_point(d, p))
                };
                let mid = [0, 1, 2].map(|a| p[a] + 0.5 * hop * k1[a]);
                let k2 = velocity_at(d, vel, grid_point(d, mid));
                p = [0, 1, 2].map(|a| p[a] + hop * k2[a]);
                for body in placed {
                    push_out(body, desc.no_slip, d.dx, &mut p, &mut v);
                }
            }
            let keep = hold_in(&run.walls.d, run.walls.closed, &mut p, &mut v)
                && p.iter().chain(&v).chain(&affine).all(|x| x.is_finite());
            if v != pic {
                // A body or wall changed the velocity: its gradient no
                // longer describes the particle's neighbourhood.
                affine = [0.0; 9];
            }
            (p, v, affine, keep)
        });
        let mut keep = Vec::with_capacity(moved.len());
        for (i, (p, v, a, k)) in moved.into_iter().enumerate() {
            particles.positions[i] = p;
            particles.velocities[i] = v;
            if apic {
                particles.affine[i] = a;
            }
            keep.push(k);
        }
        if keep.iter().any(|k| !k) {
            if particles.band_volume > 0.0 {
                // Liquid that left through an open wall is gone for good.
                let lost = keep.iter().filter(|k| !**k).count() as f64;
                particles.band_volume -= lost * f64::from(particles.particle_volume);
            }
            particles.retain(&keep);
        }
    }

    /// The setup's force fields on each liquid voxel's water; each face
    /// gets the mean of the liquid voxels on either side.
    fn add_field_forces(&self, run: &FlipRun, vel: &mut Faces, liquid: &[bool], m: &Moment) {
        let d = &run.d;
        let centres = centre_velocities(d, vel);
        let mass = WATER_DENSITY * d.dx * d.dx * d.dx;
        let mut cells = Vec::new();
        let mut probes = Vec::new();
        for k in 0..d.n[2] {
            for j in 0..d.n[1] {
                for i in 0..d.n[0] {
                    let c = d.cell(i, j, k);
                    if !liquid[c] {
                        continue;
                    }
                    let p = d.cell_centre(i, j, k);
                    cells.push(c);
                    probes.push(Probe {
                        id: BodyId(run.desc.id.0),
                        com: p,
                        origin: p,
                        rotation: IDENTITY_QUAT,
                        linear: centres[c],
                        angular: [0.0; 3],
                        mass,
                    });
                }
            }
        }
        let pushes = self.forces.pushes_on_points(&probes, m.frame, m.t, m.h);
        let mut dv = vec![[0.0f32; 3]; d.cells()];
        for (&c, push) in cells.iter().zip(&pushes) {
            dv[c] = push.linear;
        }
        for (axis, field) in vel.iter_mut().enumerate() {
            for_each_face(d, axis, |face, lower, upper| {
                let (sum, count) = [lower, upper]
                    .into_iter()
                    .flatten()
                    .filter(|&c| liquid[c])
                    .fold((0.0, 0.0), |(s, n), c| (s + dv[c][axis], n + 1.0));
                if count > 0.0 {
                    field[face] += sum / count;
                }
            });
        }
    }
}

/// A lone drop too small to count as liquid (`flip_level.rs`), out of the
/// liquid's reach, keeps the velocity it had with gravity added (`free`,
/// on the faces `had` it reached): nothing presses on it. With the zero of
/// an unknown face it stopped dead in the air and hung there for good.
fn fall_freely(vel: &mut Faces, known: &[Vec<bool>; 3], free: &Faces, had: &[Vec<bool>; 3]) {
    for a in 0..3 {
        for (f, v) in vel[a].iter_mut().enumerate() {
            if !known[a][f] && had[a][f] {
                *v = free[a][f];
            }
        }
    }
}

/// Gives the deep liquid's voxels their numbers in another box.
fn renumber(cells: &mut [InteriorCell], number: impl Fn(usize) -> usize) {
    for c in cells {
        c.cell = number(c.cell as usize) as u32;
    }
}

/// Steps a frame needs so surface tension stays stable: a step no longer
/// than the shortest capillary wave's period allows, √(ρ Δx³ / (2π σ))
/// (Brackbill, Kothe and Zemach 1992).
fn capillary_steps(desc: &FlipDesc, frame_seconds: f32) -> f32 {
    if desc.surface_tension <= 0.0 {
        return 0.0;
    }
    let dx = desc.voxel_size;
    let limit =
        (WATER_DENSITY * dx * dx * dx / (std::f32::consts::TAU * desc.surface_tension)).sqrt();
    (frame_seconds / limit).ceil()
}

fn length(v: [f32; 3]) -> f32 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

/// Hops for a particle that moves `distance` metres in a step, none longer
/// than `longest` (0 is no limit: fixed substeps).
fn hops_for(distance: f32, longest: f32) -> u32 {
    if longest <= 0.0 || distance <= longest {
        return 1;
    }
    let hops = (distance / longest).ceil();
    if hops.is_finite() {
        (hops as u32).clamp(1, MAX_HOPS)
    } else {
        1
    }
}

/// Moves a particle inside a body out to its surface and takes away its
/// velocity into the body (relative to the body's own), and along it too
/// for no-slip.
fn push_out(body: &PlacedCollider, no_slip: bool, dx: f32, p: &mut [f32; 3], v: &mut [f32; 3]) {
    let (lo, hi) = (body.aabb.mins, body.aabb.maxs);
    let x = vector(*p);
    if x.x < lo.x || x.y < lo.y || x.z < lo.z || x.x > hi.x || x.y > hi.y || x.z > hi.z {
        return;
    }
    let proj = body.collider.shape.project_point(&body.pose, x, false);
    if !proj.is_inside {
        return;
    }
    let out = proj.point - x;
    let depth = out.length();
    if depth <= f32::EPSILON {
        return;
    }
    let normal = out / depth;
    *p = array(proj.point + normal * (SURFACE_MARGIN * dx));
    let body_v: Vector = body.linear + body.angular.cross(x - body.centre);
    let mut rel = vector(*v) - body_v;
    let into = rel.dot(normal);
    if into < 0.0 {
        rel -= normal * into;
    }
    if no_slip {
        rel = normal * rel.dot(normal).max(0.0);
    }
    *v = array(body_v + rel);
}

/// Holds a particle inside the closed walls (no velocity out through
/// them); `false` when it left through an open one.
fn hold_in(d: &Dims, closed: [bool; 6], p: &mut [f32; 3], v: &mut [f32; 3]) -> bool {
    for a in 0..3 {
        let lo = d.origin[a];
        let hi = d.origin[a] + d.n[a] as f32 * d.dx;
        let margin = WALL_MARGIN * d.dx;
        if p[a] < lo + margin {
            if !closed[2 * a] {
                if p[a] < lo {
                    return false;
                }
            } else {
                p[a] = lo + margin;
                v[a] = v[a].max(0.0);
            }
        }
        if p[a] > hi - margin {
            if !closed[2 * a + 1] {
                if p[a] > hi {
                    return false;
                }
            } else {
                p[a] = hi - margin;
                v[a] = v[a].min(0.0);
            }
        }
    }
    true
}

/// Rest layers for particles that have none yet (new ones, or all when
/// the layer count changed), then one step of every particle's layers
/// with the grid's velocity gradient where it now is (`rest.rs`).
fn advance_rest(d: &Dims, settings: &RestLayers, particles: &mut FlipFrame, vel: &Faces, h: f32) {
    let layers = settings.layers as usize;
    let have = particles.rest.len();
    if !have.is_multiple_of(layers) || have / layers > particles.len() {
        particles.rest.clear();
        particles.rest_distortion.clear();
    }
    for i in particles.rest.len() / layers..particles.len() {
        let p = particles.positions[i];
        rest::start(
            settings,
            p,
            &mut particles.rest,
            &mut particles.rest_distortion,
        );
    }
    let gradients = par_map(particles.len(), |i| {
        affine_at(d, vel, grid_point(d, particles.positions[i]))
    });
    for (i, c) in gradients.iter().enumerate() {
        let span = i * layers..(i + 1) * layers;
        rest::advance(
            settings,
            &mut particles.rest[span.clone()],
            &mut particles.rest_distortion[span],
            particles.positions[i],
            c,
            h,
        );
    }
}

/// How much of a narrow band's volume error one step corrects: the
/// particles in the band and the carried deep region each drift a little
/// (Ferstl et al. 2016 note it too), and nothing else holds the sum.
/// Tuned on the deep dam test: 0.05 was too slow to catch the drift, 0.5
/// overshoots and swings.
const BAND_VOLUME_RATE: f64 = 0.2;
/// The most a voxel's outflow target is moved by it, in voxels a step.
const MAX_BAND_PUSH: f32 = 0.05;

/// Adds to every liquid voxel's outflow target an even share of what it
/// takes to bring the narrow band's volume ([`FlipFrame::volume`]) a step
/// back towards what it should hold ([`FlipFrame::band_volume`]).
fn hold_band_volume(d: &Dims, particles: &FlipFrame, liquid: &[bool], h: f32, targets: &mut [f32]) {
    let cells = liquid.iter().filter(|&&l| l).count();
    if particles.band_volume <= 0.0 || cells == 0 || h <= 0.0 {
        return;
    }
    let error = particles.volume() - particles.band_volume;
    let area = f64::from(d.dx).powi(2);
    let push = (-BAND_VOLUME_RATE * error / (cells as f64 * area * f64::from(h))) as f32;
    let limit = MAX_BAND_PUSH * d.dx / h;
    let push = push.clamp(-limit, limit);
    for (t, &l) in targets.iter_mut().zip(liquid) {
        if l {
            *t += push;
        }
    }
}

/// Gives the particles with ids from `first_new` on the rest layers of the
/// nearest older particle within a voxel: each layer's offset from rest
/// and its distortion, so the texture runs on across them instead of
/// starting afresh there. (The nearest, not a blend: layers near their
/// limit wrap round, and a blend of a just-anchored and an about-to-be
/// layer would mean nothing.) A new particle with no older one near keeps
/// its fresh layers.
pub(crate) fn inherit_rest(
    d: &Dims,
    settings: &RestLayers,
    particles: &mut FlipFrame,
    first_new: u64,
) {
    let layers = settings.layers as usize;
    if particles.rest.len() != layers * particles.len()
        || !particles.ids.iter().any(|&id| id >= first_new)
    {
        return;
    }
    let mut buckets: std::collections::HashMap<usize, Vec<usize>> = Default::default();
    for (i, p) in particles.positions.iter().enumerate() {
        if particles.ids[i] < first_new {
            buckets.entry(cell_of(d, *p)).or_default().push(i);
        }
    }
    let pos = &particles.positions;
    let pairs: Vec<(usize, usize)> = (0..particles.len())
        .filter(|&i| particles.ids[i] >= first_new)
        .filter_map(|i| {
            let p = pos[i];
            neighbours(d, &buckets, p)
                .map(|j| (length([0, 1, 2].map(|a| pos[j][a] - p[a])), j))
                .filter(|&(r, _)| r < d.dx)
                .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)))
                .map(|(_, j)| (i, j))
        })
        .collect();
    for (i, j) in pairs {
        for l in 0..layers {
            let (new, old) = (i * layers + l, j * layers + l);
            let offset = [0, 1, 2].map(|a| particles.rest[old][a] - pos[j][a]);
            particles.rest[new] = [0, 1, 2].map(|a| pos[i][a] + offset[a]);
            particles.rest_distortion[new] = particles.rest_distortion[old];
        }
    }
}

/// The older particles in the 27 voxels around `p`.
fn neighbours<'a>(
    d: &'a Dims,
    buckets: &'a std::collections::HashMap<usize, Vec<usize>>,
    p: [f32; 3],
) -> impl Iterator<Item = usize> + 'a {
    let g = grid_point(d, p);
    let ijk = [0, 1, 2].map(|a| (g[a].floor() as i64).clamp(0, d.n[a] as i64 - 1));
    (0..27).flat_map(move |k| {
        let m = [k % 3, (k / 3) % 3, k / 9].map(|o| o as i64 - 1);
        let at = [0, 1, 2].map(|a| ijk[a] + m[a]);
        let inside = (0..3).all(|a| at[a] >= 0 && at[a] < d.n[a] as i64);
        let cell = inside.then(|| d.cell(at[0] as usize, at[1] as usize, at[2] as usize));
        cell.and_then(|c| buckets.get(&c))
            .into_iter()
            .flatten()
            .copied()
    })
}
