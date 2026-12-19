//! `Simulation`: the one thing core talks to. It owns the setup, a solver
//! and the cache, steps frames on request, keeps checkpoints, marks frames
//! stale when the setup changes and resumes from the nearest checkpoint.
//!
//! The stepping loop is ported from aisPhysics (`live.py`, FrameStepper and
//! LiveSession's stop) under the MIT licence; its copyright and permission
//! notice is in LICENSES/MIT-aisPhysics.txt. Unlike the original it
//! never calls back into the scene: kinematic poses come in the setup.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::cache::SimCache;
use crate::cloth::ClothFrame;
use crate::cloth_world::ClothWorld;
use crate::debug_draw::Segment;
use crate::error::{PhysicsError, Result};
use crate::events::{SimEvent, events_between};
use crate::flip::FlipFrame;
use crate::flip_world::FlipWorld;
use crate::mpm::MpmFrame;
use crate::mpm_world::MpmWorld;
use crate::particle_world::{Impact, ParticleWorld, crack};
use crate::particles::ParticleFrame;
use crate::results::{CacheStatus, Contact, FrameState, FrameStatus, Outcome, Progress};
use crate::setup::SimSetup;
use crate::shape_cache::ShapeCache;
use crate::smoke_world::{SmokeGrid, SmokeWorld};
use crate::solver::{SolvedFrame, Solver, new_solver_reusing};

/// A cached frame as core sees it.
#[derive(Clone, Copy, Debug)]
pub struct FrameView<'a> {
    pub state: &'a FrameState,
    pub contacts: &'a [Contact],
    /// Valid or stale (a missing frame has no view).
    pub status: FrameStatus,
}

pub struct Simulation {
    /// Normalised (`BodyId` order).
    pub(crate) setup: SimSetup,
    pub(crate) hash: u64,
    pub(crate) cache: SimCache,
    pub(crate) solver: Box<dyn Solver>,
    /// Built hulls and decompositions, kept for the next solver start.
    shapes: ShapeCache,
    /// Each collider's debug outline in its own space, in collider order;
    /// filled on the first debug drawing after a setup change.
    pub(crate) outlines: OnceLock<Vec<Vec<Segment>>>,
    /// The frame the solver's state belongs to; `None` when it must be
    /// restored from a checkpoint before it can step.
    solver_at: Option<i32>,
    /// The user's step hook, handed to every solver this simulation
    /// starts.
    hook: Option<std::sync::Arc<dyn crate::hooks::StepHook>>,
    /// The particle systems (stage 4), stepped after the solver; `None`
    /// without any.
    particles: Option<ParticleWorld>,
    /// The particles where the solver is now (`solver_at`).
    particle_state: Vec<ParticleFrame>,
    /// The cloth (stage 6), stepped after the particles; `None` without
    /// any.
    cloths: Option<ClothWorld>,
    /// The cloth where the solver is now (`solver_at`).
    cloth_state: Vec<ClothFrame>,
    /// Sand, snow, soil and liquid (stage 8), stepped after the
    /// solver, whose bodies it may push; `None` without any.
    mpms: Option<MpmWorld>,
    /// The material points where the solver is now (`solver_at`).
    mpm_state: Vec<MpmFrame>,
    /// Smoke and fire (stage 9), stepped after the cloth; `None` without
    /// any.
    smokes: Option<SmokeWorld>,
    /// The smoke where the solver is now (`solver_at`); it goes into every
    /// checkpoint.
    smoke_state: Vec<Vec<SmokeGrid>>,
    /// FLIP liquid (stage 10), stepped after the smoke; `None` without
    /// any.
    flips: Option<FlipWorld>,
    /// The liquid where the solver is now (`solver_at`); a cached frame
    /// holds all of it.
    flip_state: Vec<FlipFrame>,
}

impl Simulation {
    /// A simulation at its first frame: that frame (the start poses) is
    /// cached and checkpointed, nothing is stepped yet.
    pub fn new(setup: SimSetup) -> Result<Simulation> {
        setup.validate()?;
        let setup = setup.normalized();
        let mut shapes = ShapeCache::default();
        let solver = new_solver_reusing(&setup, &mut shapes)?;
        let particles = ParticleWorld::new(&setup, &mut shapes)?;
        let cloths = ClothWorld::new(&setup, &mut shapes)?;
        let mpms = MpmWorld::new(&setup, &mut shapes)?;
        let smokes = SmokeWorld::new(&setup, &mut shapes)?;
        let flips = FlipWorld::new(&setup, &mut shapes)?;
        let mut sim = Simulation {
            flips,
            flip_state: Vec::new(),
            smokes,
            smoke_state: Vec::new(),
            particles,
            cloths,
            cloth_state: Vec::new(),
            mpms,
            mpm_state: Vec::new(),
            particle_state: Vec::new(),
            shapes,
            outlines: OnceLock::new(),
            hash: setup.setup_hash(),
            setup,
            cache: SimCache::default(),
            solver,
            solver_at: None,
            hook: None,
        };
        sim.cache_start_frame()?;
        Ok(sim)
    }

    /// How many built mesh shapes are kept for the next solver start.
    #[cfg(test)]
    pub(crate) fn kept_shapes(&self) -> usize {
        self.shapes.len()
    }

    /// The steps the next frame takes from where the solver is now: each
    /// smoke domain's, then each liquid's.
    #[cfg(test)]
    pub(crate) fn next_steps(&self) -> (Vec<u32>, Vec<u32>) {
        let smokes = (self.smokes.as_ref()).map_or_else(Vec::new, |w| w.steps(&self.smoke_state));
        let flips = (self.flips.as_ref()).map_or_else(Vec::new, |w| w.steps(&self.flip_state));
        (smokes, flips)
    }

    pub fn setup(&self) -> &SimSetup {
        &self.setup
    }

    pub fn setup_hash(&self) -> u64 {
        self.hash
    }

    pub fn solver_name(&self) -> &'static str {
        self.solver.name()
    }

    /// Which path makes this simulation's frames.
    pub fn compute_path(&self) -> crate::solver::ComputePath {
        #[cfg(feature = "gpu")]
        if let Some(path) = self.particles.as_ref().and_then(|w| w.compute_path()) {
            return path;
        }
        #[cfg(feature = "gpu")]
        if let Some(path) = self.smokes.as_ref().and_then(|w| w.compute_path()) {
            return path;
        }
        #[cfg(feature = "gpu")]
        if let Some(path) = self.mpms.as_ref().and_then(|w| w.compute_path()) {
            return path;
        }
        self.solver.compute_path()
    }

    fn start(&self) -> i32 {
        self.setup.settings.frame_start
    }

    fn end(&self) -> i32 {
        self.setup.settings.frame_end
    }

    /// Caches and checkpoints the solver's untouched state as the start frame.
    fn cache_start_frame(&mut self) -> Result<()> {
        let start = self.start();
        let mut solved = self.solver.current(start);
        self.particle_state = self.particles.as_ref().map_or_else(Vec::new, |w| w.start());
        solved.state.particles = self.particle_state.clone();
        self.cloth_state = self.cloths.as_ref().map_or_else(Vec::new, |w| w.start());
        solved.state.cloths = self.cloth_state.clone();
        self.mpm_state = self.mpms.as_ref().map_or_else(Vec::new, |w| w.start());
        solved.state.mpms = self.mpm_state.clone();
        self.smoke_state = self.smokes.as_ref().map_or_else(Vec::new, |w| w.start());
        solved.state.smokes = self
            .smokes
            .as_ref()
            .map_or_else(Vec::new, |w| w.frames(&self.smoke_state));
        self.flip_state = self
            .flips
            .as_ref()
            .map_or_else(Vec::new, |w| w.start(&solved.state));
        solved.state.flips = self.flip_state.clone();
        self.cache.store_frame(solved);
        self.cache.store_checkpoint(start, self.snapshot()?);
        self.solver_at = Some(start);
        Ok(())
    }

    /// A cached frame, valid or stale. Never steps.
    pub fn frame(&self, frame: i32) -> Option<FrameView<'_>> {
        let cached = self.cache.frames.get(&frame)?;
        Some(FrameView {
            state: &cached.solved.state,
            contacts: &cached.solved.contacts,
            status: if cached.stale {
                FrameStatus::Stale
            } else {
                FrameStatus::Valid
            },
        })
    }

    /// Valid, stale or missing for every frame of the range.
    pub fn cache_status(&self) -> CacheStatus {
        let frames = (self.start()..=self.end())
            .map(|f| match self.cache.frames.get(&f) {
                None => FrameStatus::Missing,
                Some(c) if c.stale => FrameStatus::Stale,
                Some(_) => FrameStatus::Valid,
            })
            .collect();
        CacheStatus {
            frame_start: self.start(),
            frames,
        }
    }

    /// Simulates until every frame up to `target` (clamped to the range) is
    /// valid. Checks `cancel` before each frame: a cancelled run keeps every
    /// frame it finished and leaves a checkpoint there, so the next run
    /// carries on without re-stepping. `on_progress` hears about every frame.
    pub fn advance_to(
        &mut self,
        target: i32,
        cancel: &AtomicBool,
        mut on_progress: impl FnMut(Progress),
    ) -> Result<Progress> {
        let wanted = self.setup.hook_key;
        if wanted.is_some() && self.hook.as_ref().map(|h| h.key()) != wanted {
            return Err(PhysicsError::Solver(
                "the setup's step hook isn't attached (or it changed): attach it first".into(),
            ));
        }
        let target = target.clamp(self.start(), self.end());
        let Some(first_missing) = (self.start()..=target).find(|&f| !self.cache.is_valid(f)) else {
            return Ok(progress(0, 0, Outcome::Finished));
        };
        let from = self.resume_solver_at(first_missing - 1)?;
        let total = u32::try_from(target - from).unwrap_or(0);
        for (done, frame) in (from + 1..=target).enumerate() {
            let done = done as u32;
            if cancel.load(Ordering::Relaxed) {
                self.checkpoint_here()?;
                let p = progress(done, total - done, Outcome::Cancelled);
                on_progress(p);
                return Ok(p);
            }
            let mut solved = self.solver.step_frame(frame)?;
            // First: it may push the bodies, and the others meet them where
            // they end up.
            self.step_mpms(&mut solved, frame);
            self.step_flips(&mut solved, frame);
            self.step_particles(&mut solved, frame);
            self.step_cloths(&mut solved, frame);
            self.step_smokes(&mut solved, frame);
            self.solver_at = Some(frame);
            if !self.cache.is_valid(frame) {
                self.cache.store_frame(solved);
            }
            if (frame - self.start()) % self.setup.settings.checkpoint_interval as i32 == 0 {
                self.cache.store_checkpoint(frame, self.snapshot()?);
            }
            on_progress(progress(done + 1, total - done - 1, Outcome::Running));
        }
        let p = progress(total, 0, Outcome::Finished);
        on_progress(p);
        Ok(p)
    }

    /// Brings the solver to a frame at or before `frame` from which stepping
    /// can go on: where it already is, or the nearest checkpoint. Returns
    /// that frame. Frames between it and `frame` are valid and get stepped
    /// again (to the same result) without being rewritten.
    fn resume_solver_at(&mut self, frame: i32) -> Result<i32> {
        let (checkpoint, _) = self.cache.nearest_checkpoint(frame).ok_or_else(|| {
            PhysicsError::Solver(format!("no checkpoint at or before frame {frame}"))
        })?;
        if let Some(at) = self.solver_at
            && (checkpoint..=frame).contains(&at)
            && (at + 1..=frame).all(|f| self.cache.is_valid(f))
        {
            return Ok(at);
        }
        let at = self.restore_nearest(frame)?;
        self.solver_at = Some(at);
        // A cached frame holds the particles' whole state.
        self.particle_state = match self.cache.frames.get(&at) {
            Some(c) if !c.solved.state.particles.is_empty() => c.solved.state.particles.clone(),
            _ => self.particles.as_ref().map_or_else(Vec::new, |w| w.start()),
        };
        let fresh_cloth = self.cloths.as_ref().map_or_else(Vec::new, |w| w.start());
        self.cloth_state = match self.cache.frames.get(&at) {
            Some(c) if !c.solved.state.cloths.is_empty() => c.solved.state.cloths.clone(),
            _ => fresh_cloth.clone(),
        };
        // A damaged cache can hold cloth whose points don't match the
        // setup's (its pins index them): refuse it rather than panic
        // (review of #862).
        let fits = self.cloth_state.len() == fresh_cloth.len()
            && (self.cloth_state.iter().zip(&fresh_cloth)).all(|(c, f)| {
                c.cloth == f.cloth
                    && c.positions.len() == f.positions.len()
                    && c.velocities.len() == f.velocities.len()
            });
        if !fits {
            return Err(PhysicsError::Solver(format!(
                "the cloth of frame {at} doesn't match its setup; simulate from the start"
            )));
        }
        self.mpm_state = match self.cache.frames.get(&at) {
            Some(c) if !c.solved.state.mpms.is_empty() => c.solved.state.mpms.clone(),
            _ => self.mpms.as_ref().map_or_else(Vec::new, |w| w.start()),
        };
        self.flip_state = match self.cache.frames.get(&at) {
            Some(c) => c.solved.state.flips.clone(),
            None => Vec::new(),
        };
        if self.flips.as_ref().map_or(0, |w| w.runs.len()) != self.flip_state.len() {
            return Err(PhysicsError::Solver(format!(
                "the liquid of frame {at} isn't cached; simulate from the start"
            )));
        }
        Ok(at)
    }

    /// Steps the particles into `frame` against the bodies of the frame
    /// before (cached) and of `solved`, and puts them in `solved`.
    fn step_particles(&mut self, solved: &mut SolvedFrame, frame: i32) {
        let Some(world) = &self.particles else {
            return;
        };
        let before = self.cache.frames.get(&(frame - 1)).map(|c| FrameView {
            state: &c.solved.state,
            contacts: &c.solved.contacts,
            status: FrameStatus::Valid,
        });
        let now = FrameView {
            state: &solved.state,
            contacts: &solved.contacts,
            status: FrameStatus::Valid,
        };
        let impacts: Vec<Impact> = events_between(before, now, 0.0)
            .into_iter()
            .filter_map(|e| match e {
                SimEvent::Impact { point, impulse, .. } => Some(Impact {
                    point,
                    impulse,
                    velocity: [0.0; 3],
                    broke: false,
                }),
                SimEvent::Broke { constraint } => crack(&self.setup, constraint, &solved.state),
            })
            .collect();
        let before_state = before.map_or(&solved.state, |b| b.state);
        world.step(
            &mut self.particle_state,
            before_state,
            &solved.state,
            &impacts,
            frame,
        );
        solved.state.particles = self.particle_state.clone();
    }

    /// Steps the cloth into `frame` against the bodies of the frame before
    /// (cached) and of `solved`, and puts it in `solved`.
    fn step_cloths(&mut self, solved: &mut SolvedFrame, frame: i32) {
        let Some(world) = &self.cloths else {
            return;
        };
        let before = self
            .cache
            .frames
            .get(&(frame - 1))
            .map_or(&solved.state, |c| &c.solved.state);
        world.step(&mut self.cloth_state, before, &solved.state, frame);
        solved.state.cloths = self.cloth_state.clone();
    }

    /// Steps the material bodies into `frame` against the bodies of the
    /// frame before (cached) and of `solved`, and puts them in `solved`,
    /// with the bodies where the material pushed them.
    fn step_mpms(&mut self, solved: &mut SolvedFrame, frame: i32) {
        let Some(world) = &self.mpms else {
            return;
        };
        let before = self
            .cache
            .frames
            .get(&(frame - 1))
            .map_or(&solved.state, |c| &c.solved.state);
        let movers = if world.pushes_bodies() {
            self.solver.movers()
        } else {
            Vec::new()
        };
        let pushes = world.step(&mut self.mpm_state, (before, &solved.state), movers, frame);
        if !pushes.is_empty() {
            self.solver.push(&pushes);
            solved.state.bodies = self.solver.current(frame).state.bodies;
        }
        solved.state.mpms = self.mpm_state.clone();
    }

    /// Steps the smoke into `frame` against the bodies of the frame before
    /// (cached) and of `solved`, and puts it in `solved`.
    fn step_smokes(&mut self, solved: &mut SolvedFrame, frame: i32) {
        let Some(world) = &self.smokes else {
            return;
        };
        let before = self
            .cache
            .frames
            .get(&(frame - 1))
            .map_or(&solved.state, |c| &c.solved.state);
        world.step(&mut self.smoke_state, before, &solved.state, frame);
        solved.state.smokes = world.frames(&self.smoke_state);
    }

    /// Steps the liquid into `frame` against the bodies of the frame before
    /// (cached) and of `solved`, and puts it in `solved`, with the bodies
    /// where the liquid pushed them.
    fn step_flips(&mut self, solved: &mut SolvedFrame, frame: i32) {
        let Some(world) = &self.flips else {
            return;
        };
        let before = self
            .cache
            .frames
            .get(&(frame - 1))
            .map_or(&solved.state, |c| &c.solved.state);
        let movers = if world.pushes_bodies() {
            self.solver.movers()
        } else {
            Vec::new()
        };
        let pushes = world.step(&mut self.flip_state, (before, &solved.state), movers, frame);
        if !pushes.is_empty() {
            self.solver.push(&pushes);
            solved.state.bodies = self.solver.current(frame).state.bodies;
        }
        solved.state.flips = self.flip_state.clone();
    }

    /// Restores the solver from the latest checkpoint at or before `frame`
    /// that it can read, and returns that checkpoint's frame. A checkpoint
    /// it can't read (one a file written by an older build kept, whose
    /// snapshot holds less) is dropped and the one before it tried; the
    /// start frame's checkpoint is always fresh from the setup, so stepping
    /// can always go on from there. The cached frames stay: stepping again
    /// gives the same result.
    fn restore_nearest(&mut self, frame: i32) -> Result<i32> {
        loop {
            let (at, snapshot) = self.cache.nearest_checkpoint(frame).ok_or_else(|| {
                PhysicsError::Solver(format!("no checkpoint at or before frame {frame}"))
            })?;
            let read = match &self.smokes {
                Some(_) => crate::smoke_world::split_state(snapshot),
                None => Ok((snapshot, Vec::new())),
            }
            .and_then(|(snapshot, smoke)| {
                self.solver.restore(snapshot)?;
                Ok(smoke)
            });
            match read {
                Ok(smoke) => {
                    self.smoke_state = smoke;
                    return Ok(at);
                }
                Err(e) if at == self.start() => return Err(e),
                Err(_) => {
                    self.cache.checkpoints.remove(&at);
                }
            }
        }
    }

    /// The solver's snapshot, with the smoke's whole state after it.
    fn snapshot(&self) -> Result<Vec<u8>> {
        let mut bytes = self.solver.snapshot()?;
        if self.smokes.is_some() {
            crate::smoke_world::append_state(&mut bytes, &self.smoke_state)?;
        }
        Ok(bytes)
    }

    /// A checkpoint where the solver is now, unless one is there already.
    fn checkpoint_here(&mut self) -> Result<()> {
        if let Some(at) = self.solver_at
            && !self.cache.checkpoints.contains_key(&at)
        {
            self.cache.store_checkpoint(at, self.snapshot()?);
        }
        Ok(())
    }

    /// Attaches the user's step hook. The setup's `hook_key` must name it
    /// (set it with [`Simulation::update_setup`]), so its frames are
    /// cached for this hook only; stepping refuses while they differ.
    pub fn set_hook(&mut self, hook: Option<std::sync::Arc<dyn crate::hooks::StepHook>>) {
        self.solver.set_hook(hook.clone());
        self.hook = hook;
    }

    /// Takes a changed setup. Frames from `from_frame` on turn stale when
    /// only kinematic tracks (or the last frame) changed; any other change
    /// turns the whole range stale. Stale frames stay visible until they are
    /// simulated again.
    pub fn update_setup(&mut self, new: SimSetup, from_frame: i32) -> Result<()> {
        new.validate()?;
        let new = new.normalized();
        let new_hash = new.setup_hash();
        if new_hash == self.hash {
            return Ok(());
        }
        let only_tracks_or_end = new.static_hash() == self.setup.static_hash();
        self.solver = new_solver_reusing(&new, &mut self.shapes)?;
        self.particles = ParticleWorld::new(&new, &mut self.shapes)?;
        self.cloths = ClothWorld::new(&new, &mut self.shapes)?;
        self.mpms = MpmWorld::new(&new, &mut self.shapes)?;
        self.smokes = SmokeWorld::new(&new, &mut self.shapes)?;
        self.flips = FlipWorld::new(&new, &mut self.shapes)?;
        self.solver.set_hook(self.hook.clone());
        self.setup = new;
        self.hash = new_hash;
        self.outlines = OnceLock::new();
        self.cache.keep_range(self.start(), self.end());
        if only_tracks_or_end {
            // The start frame never depends on a track.
            self.cache.mark_stale_from(from_frame.max(self.start() + 1));
            // The start checkpoint survives; the next run resumes from the
            // nearest one before the change with the new tracks.
            self.solver_at = None;
        } else {
            self.cache.mark_stale_from(self.start());
            self.cache_start_frame()?;
        }
        Ok(())
    }
}

fn progress(done: u32, left: u32, outcome: Outcome) -> Progress {
    Progress {
        done,
        left,
        outcome,
    }
}
