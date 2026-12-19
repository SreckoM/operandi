//! The cap on a frame's steps (`max_substeps` on smoke and liquid): fast
//! smoke and liquid cost at most that many pressure solves a frame, and
//! what then moves further than the CFL number in one step still behaves.

use crate::flip_tests as liquid;
use crate::smoke_tests as air;
use crate::test_scenes::*;
use crate::*;

const PLATE: u64 = 3;
/// Voxels of 1/24 m, as in `flip_tests.rs`.
const DX: f32 = liquid::DX;

/// The dam with its water thrown along +X at `speed` m/s.
fn thrown(speed: f32) -> FlipDesc {
    let mut desc = liquid::dam();
    desc.fills[0].velocity = [speed, 0.0, 0.0];
    desc
}

/// The steps the liquid's second frame takes.
fn liquid_steps(desc: FlipDesc) -> u32 {
    liquid::run(liquid::scene(desc, 2), 1).next_steps().1[0]
}

#[test]
fn a_fast_liquid_takes_no_more_steps_than_its_cap() {
    // 6 m/s is six voxels a frame: three steps at the CFL number 2.
    assert!(liquid_steps(thrown(6.0)) >= 3);
    let mut capped = thrown(6.0);
    capped.max_substeps = 2;
    assert_eq!(liquid_steps(capped), 2);
    // Slow liquid is below the cap anyway.
    let mut slow = liquid::dam();
    slow.max_substeps = 2;
    assert_eq!(liquid_steps(slow.clone()), liquid_steps(liquid::dam()));
    // The fewest steps still count.
    slow.substeps = 2;
    assert_eq!(liquid_steps(slow), 2);
}

#[test]
fn surface_tension_keeps_its_steps_past_the_cap() {
    let mut desc = liquid::dam();
    desc.surface_tension = 50.0;
    let free = liquid_steps(desc.clone());
    assert!(free > 1, "this much tension needs short steps");
    desc.max_substeps = 1;
    assert_eq!(liquid_steps(desc), free);
}

#[test]
fn a_capped_jet_does_not_skip_a_thin_plate() {
    // One step a frame carries the water eight voxels; the plate across
    // the tank is one and a half thick.
    let mut desc = thrown(8.0);
    desc.max_substeps = 1;
    let mut setup = liquid::scene(desc, 13);
    let (at, half) = (0.6, 0.75 * DX);
    setup
        .bodies
        .push(body(PLATE, BodyKind::Static, [at, 0.25, 0.125]));
    setup.colliders.push(collider(
        BodyId(PLATE),
        ColliderShape::Box {
            half_extents: [half, 0.3, 0.2],
        },
    ));
    let sim = liquid::run(setup, 13);
    for frame in [2, 5, 13] {
        let f = liquid::liquid(&sim, frame);
        let past = f.positions.iter().filter(|p| p[0] > at).count();
        assert_eq!(past, 0, "frame {frame}: {past} of {} got through", f.len());
    }
}

/// The mean position of a frame's particles.
fn centre(f: &FlipFrame) -> Vec3 {
    let n = f.len().max(1) as f32;
    let sum = f
        .positions
        .iter()
        .fold([0.0f32; 3], |s, p| [s[0] + p[0], s[1] + p[1], s[2] + p[2]]);
    sum.map(|v| v / n)
}

#[test]
fn a_capped_dam_break_runs_like_a_free_one() {
    const END: i32 = 37;
    // Fine enough that the free run takes several steps a frame.
    let fine = |cap: Option<(f32, u32)>| {
        let mut desc = liquid::dam();
        desc.voxel_size = DX / 2.0;
        if let Some((cfl, most)) = cap {
            (desc.cfl, desc.max_substeps) = (cfl, most);
        }
        liquid::run(liquid::scene(desc, END), END)
    };
    let (free, capped) = (fine(None), fine(Some((4.0, 2))));
    for frame in [13, 25, END] {
        let (a, b) = (liquid::liquid(&free, frame), liquid::liquid(&capped, frame));
        assert_eq!(a.len(), b.len(), "frame {frame}: nothing is lost");
        assert!(b.positions.iter().flatten().all(|v| v.is_finite()));
        let (ca, cb) = (centre(&a), centre(&b));
        let apart = [0, 1, 2].map(|k| (ca[k] - cb[k]).abs());
        // The wave is at the same place to within a few voxels.
        assert!(
            apart[0] < 0.08 && apart[1] < 0.03,
            "frame {frame}: centres {ca:?} and {cb:?}"
        );
    }
}

/// A hot source that drives the air fast.
fn chimney() -> SmokeDesc {
    let mut source = air::hot_source();
    source.temperature = 40.0;
    let mut desc = air::domain(source);
    desc.heat_lift = 0.5;
    desc
}

fn total(f: &SmokeFrame) -> f64 {
    f.density.iter().map(|&v| f64::from(v)).sum()
}

#[test]
fn capped_smoke_keeps_its_plume() {
    const END: i32 = 25;
    let run = |most: u32| {
        let mut desc = chimney();
        desc.max_substeps = most;
        air::run(air::scene(desc, END), END)
    };
    let (free, capped) = (run(MAX_SMOKE_SUBSTEPS), run(1));
    let (a, b) = (air::smoke(&free, END), air::smoke(&capped, END));
    assert!(b.density.iter().all(|v| v.is_finite() && *v >= 0.0));
    let (ta, tb) = (total(&a), total(&b));
    assert!(ta > 0.0 && tb > 0.0);
    // The same source gave about as much smoke, and it rose about as far.
    assert!((tb / ta - 1.0).abs() < 0.25, "smoke {ta} free, {tb} capped");
    let top = |f: &SmokeFrame| f.active_max[1] as f32 * f.voxel_size;
    assert!(
        (top(&a) - top(&b)).abs() < 0.2,
        "{} and {}",
        top(&a),
        top(&b)
    );
}

#[test]
fn fast_smoke_takes_no_more_steps_than_its_cap() {
    let steps = |most: u32| {
        let mut desc = chimney();
        desc.max_substeps = most;
        air::run(air::scene(desc, 13), 12).next_steps().0[0]
    };
    let free = steps(MAX_SMOKE_SUBSTEPS);
    assert!(free > 2, "the chimney is fast: {free} steps");
    assert_eq!(steps(2), 2);
}

#[test]
fn a_cap_below_the_fewest_steps_is_refused() {
    let refused =
        |setup: SimSetup| matches!(Simulation::new(setup), Err(PhysicsError::InvalidSetup(_)));
    let mut wet = liquid::dam();
    (wet.substeps, wet.max_substeps) = (4, 3);
    assert!(refused(liquid::scene(wet.clone(), 2)));
    wet.max_substeps = MAX_FLIP_SUBSTEPS + 1;
    assert!(refused(liquid::scene(wet.clone(), 2)));
    wet.max_substeps = 4;
    assert!(!refused(liquid::scene(wet, 2)));
    let mut smoky = chimney();
    (smoky.substeps, smoky.max_substeps) = (4, 3);
    assert!(refused(air::scene(smoky.clone(), 2)));
    smoky.max_substeps = MAX_SMOKE_SUBSTEPS + 1;
    assert!(refused(air::scene(smoky.clone(), 2)));
    smoky.max_substeps = 4;
    assert!(!refused(air::scene(smoky, 2)));
}

#[test]
fn a_description_from_before_the_cap_has_none() {
    let wet = serde_json::to_value(liquid::dam()).unwrap();
    assert!(wet.get("max_substeps").is_none(), "left out while unset");
    let back: FlipDesc = serde_json::from_value(wet).unwrap();
    assert_eq!(back.max_substeps, MAX_FLIP_SUBSTEPS);
    let smoky = serde_json::to_value(chimney()).unwrap();
    assert!(smoky.get("max_substeps").is_none());
    let back: SmokeDesc = serde_json::from_value(smoky).unwrap();
    assert_eq!(back.max_substeps, MAX_SMOKE_SUBSTEPS);
    let mut capped = chimney();
    capped.max_substeps = 4;
    let back: SmokeDesc = serde_json::from_value(serde_json::to_value(&capped).unwrap()).unwrap();
    assert_eq!(back, capped);
}

/// What the cap saves. Opt-in:
/// `cargo test --release -p operandi-physics step_cap_probe -- --ignored --nocapture`
#[test]
#[ignore = "timing probe; run with --release --ignored"]
fn step_cap_probe() {
    use std::sync::atomic::AtomicBool;
    let settings = [(2.0, MAX_FLIP_SUBSTEPS), (4.0, 4)];
    for (cfl, most) in settings {
        let mut desc = liquid::dam();
        desc.voxel_size = 1.0 / 96.0;
        (desc.cfl, desc.max_substeps) = (cfl, most);
        let frames = 25;
        let mut sim = Simulation::new(liquid::scene(desc, frames)).unwrap();
        let t = std::time::Instant::now();
        sim.advance_to(frames, &AtomicBool::new(false), |_| {})
            .unwrap();
        let ms = t.elapsed().as_secs_f64() * 1000.0 / f64::from(frames - 1);
        println!("liquid, CFL {cfl}, at most {most} steps: {ms:.1} ms a frame");
    }
    for (cfl, most) in settings {
        let mut source = air::hot_source();
        source.fuel = 3.0;
        let mut desc = air::domain(source);
        desc.voxel_size = 1.0 / 64.0;
        desc.fire = Some(FireSettings::default());
        (desc.cfl, desc.max_substeps) = (cfl, most);
        let frames = 24;
        let mut sim = Simulation::new(air::scene(desc, frames)).unwrap();
        let t = std::time::Instant::now();
        sim.advance_to(frames, &AtomicBool::new(false), |_| {})
            .unwrap();
        let ms = t.elapsed().as_secs_f64() * 1000.0 / f64::from(frames - 1);
        println!("fire, CFL {cfl}, at most {most} steps: {ms:.1} ms a frame");
    }
}
