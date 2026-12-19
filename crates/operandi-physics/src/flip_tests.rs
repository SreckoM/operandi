//! FLIP liquid (stage 10): a dam break, liquid at rest, a body in the way,
//! emitters, an incompressible velocity, mesh filling, bad domains,
//! determinism, resume and the cache file. Grids stay small (24 voxels
//! across or less) because tests run unoptimised.

use std::sync::atomic::AtomicBool;

use crate::flip_world::{FlipWorld, Moment};
use crate::opsim_tests::scratch;
use crate::results::BodyState;
use crate::shape_cache::ShapeCache;
use crate::smoke_world::Solids;
use crate::test_scenes::*;
use crate::*;

const LIQUID: u64 = 700;
pub(crate) const BLOCK: u64 = 2;
/// Voxels of 1/24 m.
pub(crate) const DX: f32 = 1.0 / 24.0;

pub(crate) fn run(setup: SimSetup, to: i32) -> Simulation {
    let mut sim = Simulation::new(setup).unwrap();
    sim.advance_to(to, &AtomicBool::new(false), |_| {}).unwrap();
    sim
}

pub(crate) fn liquid(sim: &Simulation, frame: i32) -> FlipFrame {
    sim.frame(frame).unwrap().state.flips[0].clone()
}

/// A closed tank 1 m long, 0.5 m high and 0.25 m deep (24 × 12 × 6).
pub(crate) fn tank() -> FlipDesc {
    FlipDesc::new(FlipId(LIQUID), [0.0; 3], [1.0, 0.5, 0.25], DX)
}

/// Liquid in an axis-aligned box from `lo` to `hi`.
pub(crate) fn block_fill(lo: Vec3, hi: Vec3) -> FlipFill {
    FlipFill {
        shape: FlipShape::Box {
            half_extents: [0, 1, 2].map(|a| 0.5 * (hi[a] - lo[a])),
        },
        frame: Pose::at([0, 1, 2].map(|a| 0.5 * (hi[a] + lo[a]))),
        velocity: [0.0; 3],
    }
}

/// A column of water at the tank's −X end.
pub(crate) fn dam() -> FlipDesc {
    let mut desc = tank();
    desc.fills.push(block_fill([0.0; 3], [0.25, 0.375, 0.25]));
    desc
}

pub(crate) fn scene(desc: FlipDesc, frames: i32) -> SimSetup {
    SimSetup {
        settings: settings(frames),
        bodies: Vec::new(),
        colliders: Vec::new(),
        kinematic_tracks: Vec::new(),
        constraints: Vec::new(),
        flips: vec![desc],
        forces: Vec::new(),
        goals: Vec::new(),
        hook_key: None,
        particles: Vec::new(),
        cloths: Vec::new(),
        mpms: Vec::new(),
        smokes: Vec::new(),
    }
}

/// The scene with a static box of half size `half` at `centre`.
fn with_block(mut setup: SimSetup, centre: Vec3, half: Vec3) -> SimSetup {
    setup.bodies.push(body(BLOCK, BodyKind::Static, centre));
    setup.colliders.push(collider(
        BodyId(BLOCK),
        ColliderShape::Box { half_extents: half },
    ));
    setup
}

/// m³ of the voxels that hold at least half their share of particles.
fn filled_volume(f: &FlipFrame, ppc: u32) -> f64 {
    let mut counts = std::collections::BTreeMap::<[i64; 3], u32>::new();
    for p in &f.positions {
        let cell = p.map(|v| (v / DX).floor() as i64);
        *counts.entry(cell).or_default() += 1;
    }
    let full = counts.values().filter(|&&n| 2 * n >= ppc).count();
    full as f64 * f64::from(DX).powi(3)
}

pub(crate) fn fastest(f: &FlipFrame) -> f32 {
    f.velocities
        .iter()
        .map(|v| (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt())
        .fold(0.0, f32::max)
}

#[test]
fn dam_break_spreads_and_keeps_its_volume() {
    const END: i32 = 49; // 2 s at 24 fps
    let sim = run(scene(dam(), END), END);
    let start = liquid(&sim, 1);
    // 0.25 × 0.375 × 0.25 m of water, 8 particles a voxel.
    let column = 0.25 * 0.375 * 0.25;
    assert!(
        (start.volume() - column).abs() < 0.02 * column,
        "{} vs {column}",
        start.volume()
    );
    let front = |f: &FlipFrame| f.positions.iter().map(|p| p[0]).fold(0.0, f32::max);
    assert!(front(&start) <= 0.25);
    assert!(
        front(&liquid(&sim, 13)) > 0.7,
        "{}",
        front(&liquid(&sim, 13))
    );
    // A closed tank loses no liquid (reseeding only tops up or thins out
    // a few voxels), and the liquid stays about as dense as it started (no
    // clumping into a smaller volume).
    let filled = filled_volume(&start, 8);
    for frame in [13, 25, END] {
        let f = liquid(&sim, frame);
        let drift = f.len().abs_diff(start.len()) as f64 / start.len() as f64;
        assert!(
            drift < 0.03,
            "frame {frame}: {} vs {}",
            f.len(),
            start.len()
        );
        let now = filled_volume(&f, 8);
        assert!(
            (now - filled).abs() < 0.08 * filled,
            "frame {frame}: {now} vs {filled}"
        );
    }
    // Nothing got out of the tank.
    let end = liquid(&sim, END);
    assert!(
        end.positions
            .iter()
            .all(|p| { (0..3).all(|a| p[a] >= 0.0 && p[a] <= [1.0, 0.5, 0.25][a]) })
    );
}

#[test]
fn liquid_at_rest_stays_at_rest() {
    let mut desc = tank();
    // Six voxels deep, filling the tank's floor.
    desc.fills.push(block_fill([0.0; 3], [1.0, 0.25, 0.25]));
    let sim = run(scene(desc, 25), 25);
    let start = liquid(&sim, 1);
    let end = liquid(&sim, 25);
    assert!(fastest(&end) < 0.01, "{}", fastest(&end));
    let moved = start
        .positions
        .iter()
        .zip(&end.positions)
        .map(|(a, b)| (0..3).map(|i| (a[i] - b[i]).abs()).fold(0.0, f32::max))
        .fold(0.0, f32::max);
    assert!(moved < 0.1 * DX, "a particle moved {moved} m");
}

#[test]
fn liquid_does_not_pass_through_a_static_box() {
    const END: i32 = 24;
    let centre = [0.5, 0.15, 0.125];
    let half = [0.15, 0.1, 0.2];
    let mut desc = tank();
    desc.fills
        .push(block_fill([0.4, 0.3, 0.05], [0.6, 0.45, 0.2]));
    let sim = run(with_block(scene(desc, END), centre, half), END);
    for frame in 1..=END {
        let f = liquid(&sim, frame);
        for p in &f.positions {
            let inside = (0..3).all(|a| (p[a] - centre[a]).abs() < half[a] - 1.0e-4);
            assert!(!inside, "liquid inside the box at {p:?} on frame {frame}");
        }
    }
    // It ran off the top and reached the floor beside the box.
    let end = liquid(&sim, END);
    let floor = end
        .positions
        .iter()
        .filter(|p| p[1] < 0.1 && (p[0] - 0.5).abs() > 0.15)
        .count();
    assert!(floor > end.len() / 4, "{floor} of {}", end.len());
}

#[test]
fn an_emitter_adds_liquid_at_its_rate() {
    let mut desc = tank();
    let mut emitter = FlipEmitter::new(
        FlipEmitterShape::Sphere { radius: 0.06 },
        Pose::at([0.5, 0.35, 0.125]),
    );
    emitter.rate = 0.002;
    emitter.velocity = [0.5, 0.0, 0.0];
    emitter.start = 2;
    emitter.end = 13;
    desc.emitters.push(emitter);
    // Counting particles measures the emitter only without reseeding.
    desc.reseed = false;
    let sim = run(scene(desc.clone(), 20), 20);
    assert!(liquid(&sim, 1).is_empty());
    let one = f64::from(desc.particle_volume());
    for frame in [7, 13, 20] {
        // 0.002 m³/s over the frames emitted into so far.
        let seconds = f64::from(frame.min(13) - 1) / 24.0;
        let expected = 0.002 * seconds;
        let got = liquid(&sim, frame).volume();
        assert!(
            got <= expected && got > expected - one,
            "frame {frame}: {got} vs {expected}"
        );
    }
    // Every particle has its own id.
    let end = liquid(&sim, 20);
    assert!(end.ids.windows(2).all(|w| w[0] < w[1]));
    assert_eq!(end.next_id, end.len() as u64);
}

#[test]
fn projected_velocity_is_divergence_free() {
    let mut desc = dam();
    desc.pressure_tolerance = 1.0e-7;
    desc.pressure_iterations = 1000;
    let setup = with_block(scene(desc, 8), [0.6, 0.05, 0.125], [0.05, 0.05, 0.2]);
    let setup = setup.normalized();
    let world = FlipWorld::new(&setup, &mut ShapeCache::default())
        .unwrap()
        .unwrap();
    let state = FrameState {
        frame: 1,
        bodies: setup
            .bodies
            .iter()
            .map(|b| BodyState {
                id: b.id,
                pose: b.start_pose,
                velocity: Velocity::default(),
                asleep: false,
            })
            .collect(),
        broken: Vec::new(),
        flips: Vec::new(),
        particles: Vec::new(),
        cloths: Vec::new(),
        mpms: Vec::new(),
        smokes: Vec::new(),
    };
    let mut particles = world.start(&state);
    for frame in 2..=8 {
        world.step(&mut particles, (&state, &state), Vec::new(), frame);
    }
    let run = &world.runs[0];
    let d = run.d;
    let mut solids = Solids {
        solid: vec![false; d.cells()],
        velocity: vec![[0.0; 3]; d.cells()],
    };
    crate::smoke_world::mark_solids(
        &crate::smoke_world::body_colliders(&setup, &mut ShapeCache::default()),
        &d,
        &state,
        &state,
        1.0,
        &mut solids,
    );
    assert!(solids.solid.iter().any(|&s| s));
    let moment = Moment {
        before: &state,
        now: &state,
        frame: 9,
        t: 1.0,
        h: 1.0 / 48.0,
        step: 0,
    };
    let report = world.substep(run, &mut particles[0], &solids, &moment);
    let fastest = report
        .vel
        .iter()
        .flat_map(|f| f.iter())
        .fold(0.0f32, |m, v| m.max(v.abs()));
    assert!(fastest > 0.3, "the liquid should move: {fastest}");
    // Each liquid voxel's flow, counted by how open its faces are, is what
    // the volume correction asked of it (nothing, for most).
    let worst = report
        .residual
        .iter()
        .zip(&report.wet)
        .filter(|(_, l)| **l)
        .fold(0.0f64, |m, (v, _)| m.max(v.abs())) as f32;
    assert!(worst < 1.0e-4 * fastest, "{worst} against {fastest}");
}

/// The six sides of an axis-aligned cube as twelve triangles, outward.
fn cube_mesh(half: f32) -> Vec<[Vec3; 3]> {
    let c = |x: f32, y: f32, z: f32| [x * half, y * half, z * half];
    let quads = [
        [
            c(-1., -1., -1.),
            c(-1., 1., -1.),
            c(1., 1., -1.),
            c(1., -1., -1.),
        ],
        [
            c(-1., -1., 1.),
            c(1., -1., 1.),
            c(1., 1., 1.),
            c(-1., 1., 1.),
        ],
        [
            c(-1., -1., -1.),
            c(-1., -1., 1.),
            c(-1., 1., 1.),
            c(-1., 1., -1.),
        ],
        [
            c(1., -1., -1.),
            c(1., 1., -1.),
            c(1., 1., 1.),
            c(1., -1., 1.),
        ],
        [
            c(-1., -1., -1.),
            c(1., -1., -1.),
            c(1., -1., 1.),
            c(-1., -1., 1.),
        ],
        [
            c(-1., 1., -1.),
            c(-1., 1., 1.),
            c(1., 1., 1.),
            c(1., 1., -1.),
        ],
    ];
    quads
        .iter()
        .flat_map(|q| [[q[0], q[1], q[2]], [q[0], q[2], q[3]]])
        .collect()
}

#[test]
fn a_closed_mesh_fills_like_its_shape() {
    let frame = Pose {
        position: [0.5, 0.25, 0.125],
        rotation: [0.0, 0.2588, 0.0, 0.9659], // 30° about Y
    };
    let mut meshed = tank();
    meshed.fills.push(FlipFill {
        shape: FlipShape::Mesh {
            triangles: cube_mesh(0.1),
        },
        frame,
        velocity: [0.0; 3],
    });
    let mut boxed = tank();
    boxed.fills.push(FlipFill {
        shape: FlipShape::Box {
            half_extents: [0.1; 3],
        },
        frame,
        velocity: [0.0; 3],
    });
    let a = liquid(&Simulation::new(scene(meshed, 2)).unwrap(), 1);
    let b = liquid(&Simulation::new(scene(boxed, 2)).unwrap(), 1);
    // Same samples, same inside test: the same particles (bar samples on
    // the very surface).
    let diff = (a.len() as i64 - b.len() as i64).abs();
    assert!(diff <= 2, "{} vs {}", a.len(), b.len());
    assert!((b.volume() - 0.008).abs() < 0.05 * 0.008, "{}", b.volume());
}

#[test]
fn bad_domains_are_refused() {
    let refused = |change: &dyn Fn(&mut FlipDesc)| {
        let mut desc = dam();
        change(&mut desc);
        matches!(
            scene(desc, 2).validate(),
            Err(PhysicsError::InvalidSetup(_))
        )
    };
    assert!(!refused(&|_| {}));
    assert!(refused(&|d| d.voxel_size = 0.0));
    assert!(refused(&|d| d.voxel_size = f32::NAN));
    assert!(refused(&|d| d.domain_max = d.domain_min));
    // 300³ voxels is past the cap.
    assert!(refused(&|d| {
        d.domain_max = [1.0; 3];
        d.voxel_size = 1.0 / 300.0;
    }));
    assert!(refused(&|d| d.particles_per_cell = 0));
    assert!(refused(&|d| d.particles_per_cell = 65));
    assert!(refused(&|d| d.flip_ratio = 1.5));
    assert!(refused(&|d| d.substeps = 0));
    assert!(refused(&|d| d.pressure_iterations = 0));
    assert!(refused(&|d| d.pressure_tolerance = 0.0));
    assert!(refused(&|d| d.max_particles = MAX_FLIP_PARTICLES + 1));
    assert!(refused(
        &|d| d.fills[0].shape = FlipShape::Sphere { radius: -1.0 }
    ));
    // An open mesh has no inside.
    assert!(refused(&|d| {
        let mut triangles = cube_mesh(0.1);
        triangles.pop();
        d.fills[0].shape = FlipShape::Mesh { triangles };
    }));
    assert!(refused(&|d| {
        let mut e = FlipEmitter::new(FlipEmitterShape::Sphere { radius: 0.1 }, Pose::IDENTITY);
        e.rate = -1.0;
        d.emitters.push(e);
    }));
    // A liquid can't share its id with a body.
    let mut setup = with_block(scene(dam(), 2), [0.5; 3], [0.1; 3]);
    setup.flips[0].id = FlipId(BLOCK);
    assert!(setup.validate().is_err());
    // Without liquid the setup (and its hash) is as before stage 10.
    let mut plain = scene(dam(), 2);
    plain.flips.clear();
    assert!(!serde_json::to_string(&plain).unwrap().contains("flips"));
}

/// A busy scene: a dam break against a block, an emitter, a wind.
pub(crate) fn busy() -> SimSetup {
    let mut desc = dam();
    let mut emitter = FlipEmitter::new(
        FlipEmitterShape::Box {
            half_extents: [0.04; 3],
        },
        Pose::at([0.8, 0.4, 0.125]),
    );
    emitter.rate = 0.003;
    emitter.velocity = [-1.0, 0.0, 0.0];
    desc.emitters.push(emitter);
    let mut setup = with_block(scene(desc, 12), [0.55, 0.05, 0.125], [0.05, 0.05, 0.2]);
    setup.forces.push(ForceDesc {
        id: ForceId(1),
        kind: ForceKind::Wind { speed: 1.0 },
        frame: Pose {
            position: [0.0; 3],
            rotation: [
                0.0,
                0.0,
                -std::f32::consts::FRAC_1_SQRT_2,
                std::f32::consts::FRAC_1_SQRT_2,
            ],
        },
        strength: 1.0,
        per_mass: true,
        falloff: None,
        bodies: None,
        track: None,
    });
    setup.settings.checkpoint_interval = 4;
    setup
}

pub(crate) fn bytes(sim: &Simulation, frames: std::ops::RangeInclusive<i32>) -> Vec<Vec<u8>> {
    frames
        .map(|f| postcard::to_stdvec(&sim.frame(f).unwrap().state.flips).unwrap())
        .collect()
}

#[test]
fn reruns_are_bit_for_bit_the_same() {
    let a = run(busy(), 12);
    let b = run(busy(), 12);
    assert_eq!(bytes(&a, 1..=12), bytes(&b, 1..=12));
    assert!(liquid(&a, 12).len() > liquid(&a, 1).len());
}

#[test]
fn saved_and_resumed_runs_match_a_straight_run() {
    let straight = run(busy(), 12);
    let dir = scratch("flip-resume");
    let path = dir.join("flip.opsim");
    let first = run(busy(), 7);
    first.save(&path, 1).unwrap();
    let mut loaded = Simulation::load(&path, 1, busy()).unwrap();
    assert_eq!(bytes(&loaded, 1..=7), bytes(&straight, 1..=7));
    loaded
        .advance_to(12, &AtomicBool::new(false), |_| {})
        .unwrap();
    assert_eq!(bytes(&loaded, 1..=12), bytes(&straight, 1..=12));
    // A cancelled run resumes from where it stopped.
    let mut stopped = Simulation::new(busy()).unwrap();
    let cancel = AtomicBool::new(false);
    stopped
        .advance_to(12, &cancel, |p| {
            if p.done == 6 {
                cancel.store(true, std::sync::atomic::Ordering::Relaxed);
            }
        })
        .unwrap();
    stopped
        .advance_to(12, &AtomicBool::new(false), |_| {})
        .unwrap();
    assert_eq!(bytes(&stopped, 1..=12), bytes(&straight, 1..=12));
    let _ = std::fs::remove_dir_all(dir);
}

/// Per-frame cost on bigger grids. Opt-in:
/// `cargo test --release -p operandi-physics flip_speed_probe -- --ignored --nocapture`
#[test]
#[ignore = "timing probe; run with --release --ignored"]
fn flip_speed_probe() {
    for n in [24u32, 48, 96] {
        let mut desc = dam();
        desc.voxel_size = 1.0 / n as f32;
        let frames = 25;
        let setup = with_block(scene(desc, frames), [0.6, 0.05, 0.125], [0.05, 0.05, 0.2]);
        let mut sim = Simulation::new(setup).unwrap();
        let t = std::time::Instant::now();
        sim.advance_to(frames, &AtomicBool::new(false), |_| {})
            .unwrap();
        let ms = t.elapsed().as_secs_f64() * 1000.0 / f64::from(frames - 1);
        println!(
            "{n} voxels a metre: {ms:.1} ms a frame, {} particles",
            liquid(&sim, frames).len()
        );
    }
}

#[test]
#[ignore]
fn reseed_probe() {
    const END: i32 = 49;
    for reseed in [false, true] {
        let mut desc = dam();
        desc.reseed = reseed;
        let sim = run(scene(desc, END), END);
        let start = liquid(&sim, 1);
        let filled = filled_volume(&start, 8);
        for frame in [7, 13, 25, 37, END] {
            let f = liquid(&sim, frame);
            eprintln!(
                "reseed {reseed} frame {frame}: n {} (start {}), filled {:.5} vs {:.5}",
                f.len(),
                start.len(),
                filled_volume(&f, 8),
                filled
            );
        }
    }
}

#[test]
#[ignore]
fn sheet_probe() {
    const END: i32 = 49;
    for keep in [false, true] {
        let mut desc = dam();
        desc.reseed = true;
        desc.keep_sheets = keep;
        let sim = run(scene(desc, END), END);
        let v: Vec<String> = [13, 25, 37, END]
            .iter()
            .map(|&f| {
                let l = liquid(&sim, f);
                format!("{} {:.5}", l.len(), filled_volume(&l, 8))
            })
            .collect();
        eprintln!("keep {keep}: {v:?}");
    }
}

#[test]
fn empty_room_beside_the_liquid_changes_nothing() {
    // A step works on the box around the liquid, so a tank twice as deep
    // gives the same liquid, bit for bit, while it hasn't got there.
    // (Deeper, not taller: the seeding's hash counts voxels x, y, z.)
    let tank = |depth: f32| {
        let mut desc = dam();
        desc.domain_max[2] = depth;
        run(scene(desc, 12), 12)
    };
    let (near, far) = (tank(2.0), tank(4.0));
    for frame in [2, 12] {
        let (a, b) = (liquid(&near, frame), liquid(&far, frame));
        assert_eq!(a.positions, b.positions, "frame {frame}");
        assert_eq!(a.velocities, b.velocities, "frame {frame}");
    }
}

/// What empty room costs. Opt-in:
/// `cargo test --release -p operandi-physics flip_room_probe -- --ignored --nocapture`
#[test]
#[ignore = "timing probe; run with --release --ignored"]
fn flip_room_probe() {
    for taller in [1.0f32, 4.0, 16.0] {
        let mut desc = dam();
        desc.voxel_size = 1.0 / 48.0;
        desc.domain_max[1] =
            desc.domain_min[1] + taller * (desc.domain_max[1] - desc.domain_min[1]);
        let t = std::time::Instant::now();
        run(scene(desc, 25), 25);
        let ms = t.elapsed().as_secs_f64() * 1000.0 / 24.0;
        println!("{taller} times as tall: {ms:.1} ms a frame");
    }
}

/// A block of water dropped onto a floor (a body) in a wide, closed box:
/// it splashes up the walls and settles into a puddle thinner than a voxel.
fn puddle() -> Simulation {
    let (lo, hi) = ([-1.3, -0.7, -1.3], [1.3, 1.9, 1.3]);
    let mut desc = FlipDesc::new(FlipId(LIQUID), lo, hi, 0.05);
    desc.fills
        .push(block_fill([-0.3, 0.3, -0.3], [0.3, 0.9, 0.3]));
    desc.transfer = crate::flip::FlipTransfer::Apic;
    desc.reseed = true;
    desc.keep_sheets = true;
    let floor = with_block(scene(desc, 72), [0.0, -0.1, 0.0], [3.0, 0.1, 3.0]);
    run(floor, 72)
}

#[test]
fn a_puddle_keeps_its_volume_and_no_drop_hangs_in_the_air() {
    let sim = puddle();
    let start = liquid(&sim, 1).len() as f32;
    for frame in [24, 48, 72] {
        let n = liquid(&sim, frame).len() as f32;
        // Reseeding used to add to it for as long as it ran.
        assert!(
            (n / start - 1.0).abs() < 0.03,
            "frame {frame}: {start} to {n}"
        );
    }
    // Lone drops used to stop dead where they were, off the ground.
    let (before, end) = (liquid(&sim, 71), liquid(&sim, 72));
    let hanging = (end.ids.iter().zip(&end.positions).zip(&end.velocities))
        .filter(|((id, p), v)| {
            let was = before.ids.iter().position(|b| b == *id);
            p[1] > 0.2 && **v == [0.0; 3] && was.is_some_and(|i| before.positions[i] == **p)
        })
        .count();
    assert_eq!(hanging, 0, "drops hanging in the air");
}
