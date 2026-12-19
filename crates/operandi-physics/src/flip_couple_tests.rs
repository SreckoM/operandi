//! Liquid pushing rigid bodies (`flip_couple.rs`).

use crate::flip_tests::{block_fill, liquid, run};
use crate::opsim_tests::scratch;
use crate::test_scenes::*;
use crate::*;

const BOX: BodyId = BodyId(500);
const POOL: u64 = 700;
/// Voxels of 1/24 m.
const DX: f32 = 1.0 / 24.0;
/// How deep the pool's water stands, metres.
const LEVEL: f32 = 0.5;
/// The cube's side, metres: six voxels.
const SIDE: f32 = 0.25;
/// Half the pool's width, metres.
const HALF: f32 = 0.375;

/// A cube of [`SIDE`] at `at`.
fn cube(at: Vec3, density: f32) -> (BodyDesc, ColliderDesc) {
    let mut b = body(BOX.0, BodyKind::Dynamic, at);
    b.mass = MassSpec::Density(density);
    let shape = ColliderShape::Box {
        half_extents: [0.5 * SIDE; 3],
    };
    (b, collider(BOX, shape))
}

/// A closed tank standing on y = 0 with water up to [`LEVEL`], that pushes
/// bodies.
fn pool() -> FlipDesc {
    let (lo, hi) = ([-HALF, 0.0, -HALF], [HALF, 0.875, HALF]);
    let mut d = FlipDesc::new(FlipId(POOL), lo, hi, DX);
    d.fills.push(block_fill(lo, [HALF, LEVEL, HALF]));
    d.transfer = FlipTransfer::Apic;
    d.reseed = true;
    d.push_bodies = true;
    d
}

/// The ground under the tank, `bodies` and one liquid.
fn scene(bodies: Vec<(BodyDesc, ColliderDesc)>, flip: FlipDesc, frames: i32) -> SimSetup {
    let mut s = falling_cubes(0, frames);
    let (more, colliders): (Vec<_>, Vec<_>) = bodies.into_iter().unzip();
    s.bodies.extend(more);
    s.colliders.extend(colliders);
    s.flips.push(flip);
    s
}

fn the_box(sim: &Simulation, frame: i32) -> BodyState {
    *sim.frame(frame).unwrap().state.body(BOX).unwrap()
}

fn speed(b: &BodyState) -> f32 {
    b.velocity.linear.iter().map(|v| v * v).sum::<f32>().sqrt()
}

/// Where the cube's centre floats in the pool: as deep in as its density
/// says, in water the cube itself has raised.
fn afloat_at(density: f32) -> f32 {
    let draft = SIDE * density / 1000.0;
    let raised = SIDE * SIDE * draft / (4.0 * HALF * HALF);
    LEVEL + raised + 0.5 * SIDE - draft
}

/// A cube put where it floats stays there, a light one high and a heavy
/// one low. (Between about 0.2 and 0.8 of water's density a cube floats
/// on an edge, so not those.)
#[test]
fn a_box_floats_as_deep_as_its_density_says() {
    for density in [150.0, 850.0] {
        let at = afloat_at(density);
        let sim = run(scene(vec![cube([0.0, at, 0.0], density)], pool(), 48), 48);
        for frame in [24, 36, 48] {
            let b = the_box(&sim, frame);
            println!("{density} frame {frame}: {b:?}");
            // Within a voxel: the grid sees the cube's faces no finer.
            let off = b.pose.position[1] - at;
            assert!(off.abs() < DX, "{density} frame {frame}: {off}");
            assert!(speed(&b) < 0.2, "{density} frame {frame}: {b:?}");
        }
    }
}

/// A stone sinks slower than it falls, comes to rest on the floor and
/// lies still there; the liquid alone decides nothing with the switch
/// off.
#[test]
fn a_stone_sinks_slowly_and_rests_on_the_floor() {
    let sink = |push: bool| {
        let mut d = pool();
        d.push_bodies = push;
        run(scene(vec![cube([0.0, 0.7, 0.0], 2000.0)], d, 36), 36)
    };
    let (pushed, alone) = (sink(true), sink(false));
    let dry = run(
        {
            let mut s = scene(vec![cube([0.0, 0.7, 0.0], 2000.0)], pool(), 36);
            s.flips.clear();
            s
        },
        36,
    );
    for frame in 1..=36 {
        // Off, the body goes as if there were no liquid.
        assert_eq!(the_box(&alone, frame), the_box(&dry, frame), "{frame}");
    }
    let y = |sim: &Simulation, frame| the_box(sim, frame).pose.position[1];
    println!("frame 8: {} vs {}", y(&pushed, 8), y(&alone, 8));
    assert!(y(&pushed, 8) > y(&alone, 8) + 0.02);
    for frame in [30, 36] {
        let b = the_box(&pushed, frame);
        println!("frame {frame}: {b:?}");
        assert!((b.pose.position[1] - 0.5 * SIDE).abs() < 0.01, "{b:?}");
        assert!(speed(&b) < 0.05, "{b:?}");
    }
}

/// What lies on the floor under water comes up when it is lighter than
/// the water (the liquid's film gets under it), and stays when it is
/// heavier.
#[test]
fn a_box_on_the_floor_comes_up_only_when_lighter_than_water() {
    let lying = |density: f32| {
        let on_floor = cube([0.0, 0.5 * SIDE, 0.0], density);
        run(scene(vec![on_floor], pool(), 30), 30)
    };
    let wood = lying(500.0);
    let up = the_box(&wood, 30).pose.position[1];
    println!("wood: {up}");
    assert!(up > LEVEL - 0.5 * SIDE, "{up}");
    let stone = lying(2000.0);
    for frame in [2, 12, 30] {
        let b = the_box(&stone, frame);
        assert!((b.pose.position[1] - 0.5 * SIDE).abs() < 2.0e-3, "{b:?}");
        assert!(speed(&b) < 0.02, "{b:?}");
    }
    // The stone displaces liquid without destroying it.
    let (start, end) = (liquid(&stone, 1).len(), liquid(&stone, 30).len());
    assert!(start - end < start / 100, "{start} to {end}");
}

/// A dam break in a trough with a light box standing in its way, awake or
/// asleep: the wave takes the box along.
#[test]
fn a_wave_carries_a_box_along() {
    for asleep in [false, true] {
        let (lo, hi) = ([-0.5, 0.0, -0.25], [0.5, 0.75, 0.25]);
        let mut d = FlipDesc::new(FlipId(POOL), lo, hi, DX);
        d.fills.push(block_fill(lo, [-0.2, 0.5, 0.25]));
        d.transfer = FlipTransfer::Apic;
        d.reseed = true;
        d.push_bodies = true;
        let (mut b, c) = cube([0.15, 0.5 * SIDE, 0.0], 400.0);
        b.start_asleep = asleep;
        let sim = run(scene(vec![(b, c)], d, 16), 16);
        // The wave reaches the box after a quarter of a second and takes
        // it to the far wall, 0.3 m further.
        let path: Vec<f32> = (1..=16)
            .map(|f| the_box(&sim, f).pose.position[0])
            .collect();
        println!("asleep {asleep}: {path:.3?}");
        assert!((path[4] - 0.15).abs() < 0.01, "asleep {asleep}: {path:?}");
        let furthest = path.iter().copied().fold(0.0, f32::max);
        assert!(furthest > 0.25, "asleep {asleep}: {path:?}");
        // Nothing blew up: it stays in the trough, at a wave's speed.
        for frame in 1..=16 {
            let b = the_box(&sim, frame);
            let p = b.pose.position;
            assert!(
                p[0].abs() < 0.5 && p[1] < 0.75 && p[2].abs() < 0.25,
                "{b:?}"
            );
            assert!(speed(&b) < 4.0, "{frame}: {b:?}");
        }
    }
}

/// The same frames whether stepped in one go, in two, or from a file.
#[test]
fn pushing_frames_are_exact_again_and_resumed() {
    let setup = || scene(vec![cube([0.05, 0.6, 0.0], 400.0)], pool(), 16);
    let straight = run(setup(), 16);
    let mut parts = run(setup(), 7);
    let go = std::sync::atomic::AtomicBool::new(false);
    parts.advance_to(16, &go, |_| {}).unwrap();
    let path = scratch("flip-couple").join("pool.opsim");
    run(setup(), 11).save(&path, 1).unwrap();
    let mut read = Simulation::load(&path, 1, setup()).unwrap();
    read.advance_to(16, &go, |_| {}).unwrap();
    for frame in 1..=16 {
        let one = straight.frame(frame).unwrap().state;
        assert_eq!(one, parts.frame(frame).unwrap().state, "{frame}");
        assert_eq!(one, read.frame(frame).unwrap().state, "{frame}");
    }
    // And the box did get wet.
    assert_ne!(the_box(&straight, 16), {
        let mut dry = setup();
        dry.flips.clear();
        the_box(&run(dry, 16), 16)
    });
}

/// One thread or all of them: the same bits.
#[test]
fn pushing_is_the_same_on_one_thread() {
    let setup = || scene(vec![cube([0.05, 0.6, 0.0], 400.0)], pool(), 8);
    let all = run(setup(), 8);
    let one = rayon::ThreadPoolBuilder::new()
        .num_threads(1)
        .build()
        .unwrap()
        .install(|| run(setup(), 8));
    for frame in 1..=8 {
        assert_eq!(
            all.frame(frame).unwrap().state,
            one.frame(frame).unwrap().state,
            "{frame}"
        );
    }
}
