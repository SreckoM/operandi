# operandi-physics

Operandi's physics: the plain-data interface between core and the
solvers, two rigid-body solvers (Rapier and AVBD), the stepper with checkpoints, the
`.opsim` cache file, debug drawing and a headless runner.

The crate knows nothing of Operandi's scene. Core turns the scene into a
`SimSetup`, hands it over, and turns the answers back into poses, keys and
overlays. Core links it behind its `physics` feature, which the app turns on with
its own `physics` feature (on by default since 2026-12-09, maintainer), and
builds its half (items, commands, timeline, files, the scene adapter).

Built from Jason's physics handoff spec (2 Dec 2026): stage 0 and Leo's
part of stage 1. **All
names are provisional** until the Dynamics behaviour spec lands.

## The interface (the contract)

Ground rules: plain data (`[f32; 3]`, quaternions `[x, y, z, w]`), SI
units, no scale (core bakes scale into collider sizes), a stable `BodyId`
per item and always `BodyId` order, whole frames at an exact frame rate
`num / den`. Physics never calls back into core during a step.

Setup, sent by core (`src/setup.rs`):

| Type | What |
|---|---|
| `SolverSettings` | frame range, frame rate, substeps, iterations, gravity, seed, checkpoint interval, method (Rapier or AVBD), compute (CPU, or particles on the graphics card with the `gpu` feature: `src/particle_gpu.rs`, `src/particle_world_gpu.rs`) |
| `BodyDesc` | id, kind (dynamic / kinematic / static), mass or density, start pose and velocity, may sleep |
| `ColliderDesc` | shape (box, sphere, capsule; from stage 1 convex hull, triangle mesh for unmoved bodies, convex decomposition), offset from its body, friction, restitution, margin, collision group |
| `KinematicTrack` | a kinematic body's pose per frame, evaluated by core; physics fills the substeps |
| `ConstraintDesc` | stage 2: a joint between body A and body B (or the world) with one frame in world space at the start frame; fixed (glue), bond (stage 8b: on Rapier, bonded dynamic bodies are one compound until a hit breaks bonds near it, `src/rapier_bonds.rs`), ball, hinge and slider about or along the frame's X axis with limits and a velocity motor, spring; break force and torque; collide connected (`src/constraint.rs`) |
| `ForceDesc` | stage 3: a force field with a frame (Y is its direction or axis): directional, wind, radial, Newton, drag, vortex, turbulence; strength per mass or in newtons; sphere, box, cylinder or linear falloff with a curve; optional body list and per-frame track (`src/forces.rs`) |
| `GoalDesc` | stage 3: a damped spring pulling a dynamic body's origin (and optionally its turn) to a pose per frame |
| `ParticleSystemDesc` | stage 4: a particle system's radius, mass, drag, gravity scale, collisions (bounce, friction, roll, die on hit), most alive, seed (`src/particles.rs`) |
| `EmitterDesc` | stage 4: where particles start (point, sphere, box, disc, surface triangles, body impacts, particle hits or deaths), its frame and track, rate and burst, speed, spread, lifetime, size, spin, random rotation |
| `ClothDesc` | stage 6: a triangle mesh in world space (also its rest shape), pinned points riding on a frame and its track, mass per area, stretch and bend compliance, strain limit, tethers, pressure, air drag, damping, collisions with thickness and friction, self-collision, substeps, and the solver (`ClothSolver`: XPBD, or Vertex Block Descent after Chen et al. 2024 in `src/cloth_vbd.rs`, with contacts as penalty planes inside its sweeps); stage 6b: rope lines with a mass per length, and a keep-shape stiffness that makes a closed mesh a soft body (`src/cloth.rs`) |
| `MpmDesc` | stage 8: sand, snow, soil or liquid (`MpmMaterial`, `#[non_exhaustive]`) as material points from given points or a filled closed mesh (`MpmSource`) at a spacing, in a grid of `cell_size` over a domain box (its faces are walls, or with `open_sides` the grid follows the points past them, `src/mpm_axes.rs`); stiffness, density, friction, substeps (fixed, or from a CFL number), initial velocity, MLS or position-based solving (`MpmSolver`); collides with the bodies and, with `push_bodies`, pushes the dynamic ones back (`src/mpm.rs`, solver `src/mpm_world.rs`, coupling `src/mpm_couple.rs`) |
| `SmokeDesc` | stage 9: a smoke and fire domain (an axis-aligned box of voxels, at most `MAX_VOXELS` = 256³), its sources (sphere, box, mesh surface shell or points, on a frame with a track; density and fuel per second, temperature, a push, frame range), buoyancy, fading, vorticity confinement, fire (ignition, burn rate, heat, smoke), closed or open walls, `grow` (the solver follows the smoke past the open ones), collisions with bodies, substeps, CFL and `max_substeps` (the most steps a frame takes, however fast the smoke; 64 unless set), pressure iterations (`src/smoke.rs`) |
| `FlipDesc` | stage 10: a FLIP liquid domain (an axis-aligned box of voxels, at most `MAX_FLIP_VOXELS` = 256³), particles per voxel (8, jittered from the seed), starting liquid (`FlipFill`: box, sphere, closed triangle mesh filled by ray parity, or points as given, with a velocity), emitters (`FlipEmitter`: sphere or box on a frame with a track, m³ per second, velocity, frame range), FLIP ratio (0.95), gravity scale, collide, `push_bodies` (the liquid pushes the dynamic bodies back: their velocity is solved with the pressure, `src/flip_couple.rs`), no-slip, closed walls per side, `grow` (the solver follows the liquid past the open ones), substeps, CFL and `max_substeps` (the most steps a frame takes; particles then move in hops no longer than the CFL number, so they can't skip a thin body), pressure iterations and tolerance, a particle cap (at most `MAX_FLIP_PARTICLES` = 4 million) (`src/flip.rs`) |
| `SimSetup` | all of the above, `validate()`, `setup_hash()`; `hook_key` names an attached `StepHook` |

Results, handed back (`src/results.rs`):

| Type | What |
|---|---|
| `FrameState` | per body: pose, linear and angular velocity, asleep; the constraints broken so far; per particle system a `ParticleFrame` (ids, positions, velocities, orientations, spins, scales, ages, prototypes); per cloth a `ClothFrame` (point positions and velocities); per material body an `MpmFrame` (point ids, positions, velocities, and the solver state that makes a resume exact); per smoke domain a `SmokeFrame`; per FLIP liquid a `FlipFrame` |
| `FlipFrame` | stage 10: a liquid's particles in id order (ids, positions, velocities), the next id, the volume each stands for and the voxel size; `volume()` is particles × that volume. It is the liquid's whole state (the grid is rebuilt from it each step), so it is all a resume needs |
| `SmokeFrame` | stage 9: the grid (dims, origin, voxel size) and the box around the busy voxels, with dense density, temperature, fuel and flame (and optionally velocity) over that box; `voxels(channel)` walks the non-zero voxels for core's VDB writer. The full state (face velocities too) rides in the checkpoints |
| `Contact` | touching body pairs at the end of a frame: point, normal, impulse |
| `CacheStatus` | per frame: valid, stale or missing |
| `Progress` | frames done and left, running, finished or cancelled (cancelled keeps the finished frames) |
| `DebugDraw` | lines, points and arrows, each with a kind (collider, contact, velocity, sleep) |

Room for later domains (points, meshes, volumes, an optional USD cache
folder): they arrive as new optional fields and new enum variants (the
shape and kind enums are `#[non_exhaustive]`), and as new chunk kinds in
`.opsim`, which readers skip when they don't know them. An optional field
left unset doesn't change `setup_hash()`.

Stage 9, smoke and fire (`src/smoke_world.rs`, `smoke_advect.rs`,
`smoke_pressure.rs`, `smoke_multigrid.rs`, `smoke_window.rs`,
`smoke_islands.rs`): a MAC grid
stepped after the cloth, after Stam 1999 and Fedkiw, Stam and Jensen
2001. MacCormack advection (Selle et al. 2008, clamped), buoyancy,
vorticity confinement, the setup's forces on each voxel's air, voxels
inside bodies solid with the body's velocity, and a pressure projection
by conjugate gradients preconditioned with a multigrid V-cycle (McAdams,
Sifakis and Teran 2010; aggregation coarsening, red-black Gauss-Seidel,
f32). With `SmokeDesc::advection` set to `Reflection`, a step is
advection-reflection (Zehnder, Narain and Thomaszewski 2018): half a step
of advection and forces, a projection, the velocity reflected about the
projected one, the other half and a second projection. It costs a second
pressure solve and keeps far more of the swirl (a closed-box swirl keeps
0.99 of its energy over a second, against 0.85). Each step works only in a box around the busy voxels and the
sources that are on, grown by a margin (`smoke_window.rs`); outside it the
air is still and empty, and the box's inner walls are open. Air drawn in
through an open side comes in clean and still (carrying the edge's speed in
made small domains blow up). Smoke in
separate places gets a box each (`smoke_islands.rs`): busy voxels are
gathered in 8³ tiles, tiles whose boxes would meet share one, and boxes
join or part as the smoke does. Plumes in separate boxes don't feel each
other's air. Only the boxes are stored, so memory too follows the smoke
(`OPSMOKE3` checkpoints). Advection,
forces and the pressure solve run on every core in fixed blocks, so
reruns, resumes and thread counts give the same bits. The `.opsim` file
keeps the frames' voxels in a `SMOK` chunk; the dense state is appended
to each solver checkpoint.
Per frame on `smoke_tests::smoke_big_domain_probe` (a small fire in a
2 × 3 × 2 m domain, 48 frames, 4-core cloud machine): 32 voxels a metre
(393k voxels) 2.0 s before 2026-12-09, now 0.34 s. On
`smoke_speed_probe` (smoke filling a 1 m box, 64³) 1.6 s, now 0.67 s.
With the `gpu` feature and Compute = GPU, advection (`smoke_gpu.rs`) and
the multigrid-preconditioned pressure solve (`smoke_gpu_pressure.rs`) run
on the graphics card in f32; sources, burning, forces and the boundary
setup stay on the CPU, and the fields go up and down each step.
On `smoke_island_tests::smoke_islands_probe` (2 × 3 × 2 m at 64 voxels a
metre, 48 frames, single runs on a busy M-series Mac), two fires in
opposite corners took 249 s in one box and 85 s in two; one fire (about
50 s) and a ring of eight whose boxes meet (about 340 s) cost the same as
before.
Not there yet: tiles only where smoke is inside a box (OpenVDB-style
sparse grids; a single plume fills 70 to 90 % of its box's tiles, so they
would mostly help rings and diagonals), frames that store only the boxes
(a frame still holds one dense box around all the smoke), keeping the fields on the card between steps, upres or turbulence detail, smoke
pushing bodies or particles, and writing VDB (core's
job).

Stage 10 uses a MAC grid for incompressible liquid (`src/flip_world.rs`,
`flip_grid.rs`, `flip_seed.rs`, `flip_apic.rs`). The solver transfers
particle velocity to the grid, applies gravity and other forces, and
projects the velocity to preserve volume. The projection uses a ghost-fluid
free surface, cut-cell wall fractions and volume correction
(`flip_pressure.rs`, `flip_level.rs`). The resulting grid velocity advances
the particles. Optional surface tension, reseeding and thin-sheet support
shape the free surface. A narrow band can store only the surface particles
and carry the deeper liquid on the grid. Each step works only in a box
around the liquid, so an empty part of the domain costs nothing (a dam
break in a tank 16 times as tall: 48 ms a frame, 109 ms on the whole
domain). Pieces of liquid with enough air between them get a box each
(`flip_islands.rs`, the smoke's boxes; not under a narrow band). On
`flip_island_tests::flip_islands_probe` a pool with one drop falling in
the far corner of a 4 m tank went from about 545 to about 102 ms a frame,
and two dams in opposite corners from 165-201 to 134-159 ms; where little
air is saved the liquid stays in one box, because splitting it costs time
too. Reseeding moves particles from crowded voxels to thin ones and
never adds volume. The `.opsim` file keeps the particle
state in the `FLIP` chunk, with deep cells added in format 4.
Per frame on the dam-break probe (single run on a busy
machine, `flip_tests::flip_speed_probe`): 24 voxels a metre (2.6k
particles) 3-6 ms, 48 (21k) about 65 ms, 96 (166k) about 1.4 s.
`FlipDesc::transfer` picks how velocity moves between particles and grid:
FLIP (the default, blended by `flip_ratio`) or APIC (`flip_apic.rs`, after
Jiang et al. 2015), where each particle also carries its velocity's
gradient. APIC keeps turning and shearing motion without FLIP's noise or
PIC's damping (a spinning ball keeps about as much spin as 95% FLIP, PIC
loses nearly all of it). The gradients ride in `FlipFrame::affine`, so a
resume stays exact; `.opsim` writes them in format 2 of the `FLIP` chunk
and still reads format 1.
`FlipDesc::rest` gives each particle rest layers for textures that stay
on the liquid (`rest.rs`, after Neyret 2003): each layer keeps a rest
position and how much the liquid around the particle has been distorted
since (strain rate times time). A layer that reaches `max_distortion` is
anchored again where the particle is; the layers start spread over that
limit, so a shader can blend them with `rest_weight` and never shows a
layer jumping. Moving and turning are not distortion. They ride in
`FlipFrame::rest` and `rest_distortion` (format 3 of the `FLIP` chunk).
Operandi core can mesh the liquid points as a Particle Surface. The liquid
solver still lacks spray, foam, bubbles, viscosity, two-way body coupling,
tiles only where liquid is inside a box (OpenVDB-style sparse grids),
graphics-card stepping and multigrid.

## Calls

```rust
let mut sim = Simulation::new(setup)?;           // validates; caches the start frame
sim.advance_to(48, &cancel, |p| show(p))?;       // steps, checkpoints, cancellable
sim.frame(12);                                   // cached only (valid or stale), never steps
sim.update_setup(new_setup, from_frame)?;        // stale from there on
sim.cache_status();
sim.debug_draw(12, DebugDrawOptions::ALL);
sim.save(&path, solver_key)?;                    // or opsim::write_all for several solvers
Simulation::load(&path, solver_key, setup)?;     // another setup hash: all frames stale
sim.to_usda();                                   // transform time samples
```

`update_setup` keeps frames before `from_frame` valid only when nothing
but kinematic tracks (or the last frame) changed; any other change makes
every frame after the start stale. Stale frames stay visible until they
are simulated again. A run resumes from the nearest checkpoint (every
`checkpoint_interval` frames, plus one where a cancelled run stopped), and
a resumed run gives bit for bit the frames of a straight run.

Stage 3: forces and goals turn into velocity changes before every
substep, the same way on both solvers. `sim.set_hook(hook)` attaches a
`StepHook` (`src/hooks.rs`) that reads the bodies before each substep and
pushes them; its `key()` must match `SimSetup::hook_key`, which goes into
the setup hash, so a changed hook makes the cache stale.
`events_between(before, now, min_impulse)` (`src/events.rs`) reads impacts
and broken constraints from two cached frames.

Stage 1 helpers for core:

- `fit::auto_shape(points, fit::DEFAULT_FIT_TOLERANCE)`: a box or sphere
  when the mesh is one (a subdivided cube, a UV sphere), else its convex
  hull. Primitives are much cheaper: 400 cubes as boxes average 3.5 ms a
  frame, as 8-point hulls 4.2 ms with peaks of 18 ms.
- `sim.body_track(id)` gives a body's poses per frame; core turns them
  into its channels and `bake::bake_keys(id, frames, channels, tolerances)`
  thins them to the keys that matter (linear slopes; every channel keyed
  on the same frames). Turn rotations into core's angles first and pass
  them through `bake::unwrap_euler(angles, middle_axis)` (no 360° jumps or
  Euler flips between frames), or keep quaternions and use
  `bake::unwrap_quaternions`; rotation tolerances are in radians.
- Hulls and decompositions are built once and kept while the setup uses
  them, so a setup change or a load doesn't run the decomposition again.
  Debug outlines are worked out once per setup.

The `Solver` trait (`src/solver.rs`: step a frame, snapshot, restore) is
internal. `SolverSettings::method` picks the solver:

- **Rapier** (`src/rapier_solver.rs`), the default and the fallback.
- **AVBD** (`src/avbd_solver.rs`, `avbd_contacts.rs`, `avbd_math.rs`):
  Augmented Vertex Block Descent (Giles, Diaz, Yuksel 2025), on the CPU.
  Each body solves its own 6x6 system (in f64) against the contacts
  touching it; contact forces are clamped by friction and their stiffness
  ramps up while they are violated, so tall stacks and a heavy body on a
  light one stay put. Contacts come from Parry, fresh every substep, keyed
  by feature so forces carry over; stiffness scales with the lighter body's
  mass. Same sleep rule as Rapier. Bounce comes from a velocity pass after
  each substep (`avbd_restitution.rs`). Joints (stage 2,
  `avbd_joints.rs`) are rows of their own with the same ramped stiffness,
  limits and motors as one-sided rows, breaking when a row's force passes
  its limit.

Constraints on Rapier are impulse joints (`rapier_joints.rs`), with a
break test after each substep from the joint's last solver pass; a short
knock between passes can be missed there. Both solvers pass the same
constraint tests (`constraint_tests.rs`). `touching_pairs` finds the
pairs Glue joins (ported from aisPhysics, MIT).

Leaving `method` at Rapier keeps it out of the JSON and the setup hash, so
older caches stay valid. Both solvers run the shared tests
(`test_scenes::both_solvers!` makes a `::rapier` and an `::avbd` test of
each), including exact resume from a checkpoint and a pinned fingerprint of
every pose (`avbd_tests.rs`), which CI checks on other machines.

Stage 8: material bodies are MLS-MPM with APIC transfers (Hu et al.
2018) on a dense grid over each body's domain box, or with
`MpmDesc::open_sides` over the planes its points reach (at most
`MAX_MPM_GRID_NODES`, 128 MB, allocated while a frame steps; at most
`MAX_MPM_POINTS` points). Snow is Stomakhin et al. 2013, sand Klár et al.
2016's Drucker-Prager, soil the same with a cohesion, liquids weakly
compressible with a viscosity. Bodies push the material, not the other
way yet. A cached frame holds every point's whole state, in the `MPMS`
chunk of `.opsim`. `MpmDesc::rest` gives every point rest layers for
textures, as for FLIP (`rest.rs`), driven by the points' own velocity
gradient (format 2 of the chunk; format 1 still reads). Per-frame cost (release, 3,456 points in 5 cm cells,
on a busy machine): sand 80-140 ms, snow 130-190 ms (packed snow hardens,
so it takes more substeps), liquid 11-13 ms: `cargo test --release -p
operandi-physics mpm_speed_probe -- --ignored --nocapture`.
`MpmDesc::solver` picks position-based MPM instead (`MpmSolver`,
`src/mpm_pb.rs`; Lewin 2024, adapted from EA SEED's BSD-3 reference): the
material laws become constraints relaxed `iterations` times a substep, so
substeps follow the motion, not the sound speed. On the speed probe's
34,560-point column (4 cores): sand 70 to 31 ms a frame, snow 128 to 90 ms,
liquid about even, the material a little softer: `cargo test --release -p
operandi-physics pb_speed_probe -- --ignored --nocapture`. With
`Compute::Gpu`, a position-based body that no force reaches and that has
no rest layers runs whole frames on the card (`mpm_gpu.rs`,
`mpm_gpu.wgsl`, `mpm_world_gpu.rs`): P2G adds fixed-point integers, so a
card gives the same frames every time; the CPU finds the grid nodes next
to bodies each substep (with their distance from the surface, so points
are kept out of bodies on the card too). `mpm_gpu_speed_probe` times it.
A step on the CPU clears and visits only the grid nodes the points reach
(`Reached` in `mpm_world.rs`: 64 blocks with a bit each per row of nodes),
so piles far apart don't pay for the grid between them. On
`mpm_tests::mpm_far_probe` two sand piles in opposite corners of a 105³
grid took about 85 ms a frame in their common box and about 66 ms now
(medians of five alternating runs on a busy machine); one pile costs the
same as before and the results are the same. The grid's memory is still
the whole domain's.

## Headless runner

```bash
cargo run --release -p operandi-physics --bin operandi-physics-run -- crates/operandi-physics/setups/falling_shapes.json /tmp/sim
```

`setups/showcase.json` is the bigger test scene: a ball knocking over a
pyramid of cubes, dominoes pushed by an animated (kinematic) paddle,
balls falling into a decomposed cup, tumbling capsules and hull wedges,
180 frames.

Reads a `SimSetup` as JSON, simulates the whole range and writes
`<name>.opsim` and `<name>.usda` (an Xform per body with translate and
orient time samples; colliders as Mesh prims, since Operandi's USD import
reads meshes). Import the
`.usda` into Operandi to watch it.

## Tests

They run without a window or GPU. The crate doesn't depend on core, so
building it alone is fine here:

```bash
cargo test --locked -p operandi-physics
```

The many-body speed probe (400 tumbling cubes; target under 16 ms a frame)
is opt-in; `four_hundred_cubes_per_frame_avbd` runs it on AVBD:

```bash
cargo test --release -p operandi-physics speed_probe -- --ignored --nocapture
```

## Licences

GPL-3.0-or-later. The stepper (`simulation.rs`), cache (`cache.rs`), shape
fitting (`fit.rs`) and key thinning (`bake.rs`) are ported from aisPhysics
(MIT, `LICENSES/MIT-aisPhysics.txt`). The AVBD solver is ported from
avbd-demo3d by Chris Giles (MIT, `LICENSES/MIT-avbd-demo3d.txt`). Rapier
and Parry are Apache-2.0. See
`NOTICE` and `docs/DEPENDENCIES.md`.
