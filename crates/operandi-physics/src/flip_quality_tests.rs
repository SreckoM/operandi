//! The FLIP liquid's quality work (2026-12): APIC, reseeding, the
//! ghost-fluid surface, partly open faces at bodies, the volume
//! correction and surface tension.

use crate::flip_seed::fill;
use crate::flip_tests::{BLOCK, DX, block_fill, fastest, liquid, run, scene};
use crate::flip_world::FlipWorld;
use crate::shape_cache::ShapeCache;
use crate::smoke_advect::Dims;
use crate::test_scenes::*;
use crate::*;

/// The tank of the FLIP tests with every quality option on (they are
/// opt-in in `FlipDesc::new`; the app turns them on).
fn tank() -> FlipDesc {
    quality(crate::flip_tests::tank())
}

/// `desc` with APIC, reseeding and sheet keeping on.
fn quality(mut desc: FlipDesc) -> FlipDesc {
    desc.transfer = FlipTransfer::Apic;
    desc.reseed = true;
    desc.keep_sheets = true;
    desc
}

fn still_state() -> FrameState {
    FrameState {
        frame: 1,
        bodies: Vec::new(),
        broken: Vec::new(),
        flips: Vec::new(),
        particles: Vec::new(),
        cloths: Vec::new(),
        mpms: Vec::new(),
        smokes: Vec::new(),
    }
}

/// A closed 0.5 m box in zero gravity with a block of liquid of half size
/// `half` in its middle, voxels of 1/40 m.
fn floating(half: f32) -> FlipDesc {
    let mut desc = quality(FlipDesc::new(FlipId(700), [0.0; 3], [0.5; 3], 1.0 / 40.0));
    desc.gravity_scale = 0.0;
    desc.fills
        .push(block_fill([0.25 - half; 3], [0.25 + half; 3]));
    desc
}

/// The liquid's angular momentum about the vertical through the domain's
/// middle, per unit mass.
fn spin(f: &FlipFrame) -> f64 {
    f.positions
        .iter()
        .zip(&f.velocities)
        .map(|(p, v)| {
            let (x, z) = (f64::from(p[0] - 0.25), f64::from(p[2] - 0.25));
            x * f64::from(v[2]) - z * f64::from(v[0])
        })
        .sum::<f64>()
        / f.len().max(1) as f64
}

/// Spins a floating block like a rigid body at `rate` rad/s about the
/// vertical and steps it `frames` frames; the spin kept, as a share.
fn spin_kept(desc: FlipDesc, rate: f32, frames: i32) -> f64 {
    let setup = scene(desc, frames + 1).normalized();
    let world = FlipWorld::new(&setup, &mut ShapeCache::default())
        .unwrap()
        .unwrap();
    let state = still_state();
    let mut particles = world.start(&state);
    let f = &mut particles[0];
    for (p, v) in f.positions.iter().zip(f.velocities.iter_mut()) {
        let (x, z) = (p[0] - 0.25, p[2] - 0.25);
        *v = [-rate * z, 0.0, rate * x];
    }
    let before = spin(&particles[0]);
    for frame in 2..=frames + 1 {
        world.step(&mut particles, (&state, &state), Vec::new(), frame);
    }
    spin(&particles[0]) / before
}

/// A thin slab (two voxels) floating in zero gravity, pulled apart in x
/// and z and squeezed in y like a splash crown's sheet until it spans the
/// box and is thinner than a voxel, stepped `frames` frames: the columns
/// (one voxel across) it left empty, and its particles.
fn sheet_holes(keep: bool, frames: i32) -> (usize, usize) {
    const RATE: f32 = 3.0;
    let mut desc = floating(0.0);
    desc.fills.clear();
    desc.fills
        .push(block_fill([0.15, 0.225, 0.15], [0.35, 0.275, 0.35]));
    desc.keep_sheets = keep;
    let setup = scene(desc, frames + 1).normalized();
    let world = FlipWorld::new(&setup, &mut ShapeCache::default())
        .unwrap()
        .unwrap();
    let state = still_state();
    let mut particles = world.start(&state);
    let f = &mut particles[0];
    for (p, v) in f.positions.iter().zip(f.velocities.iter_mut()) {
        let r = [p[0] - 0.25, p[1] - 0.25, p[2] - 0.25];
        *v = [RATE * r[0], -2.0 * RATE * r[1], RATE * r[2]];
    }
    for frame in 2..=frames + 1 {
        world.step(&mut particles, (&state, &state), Vec::new(), frame);
    }
    let f = &particles[0];
    let wet: std::collections::HashSet<(i32, i32)> = f
        .positions
        .iter()
        .map(|p| ((p[0] * 40.0) as i32, (p[2] * 40.0) as i32))
        .collect();
    (20 * 20 - wet.len(), f.len())
}

#[test]
fn a_stretching_sheet_keeps_together() {
    let (kept, n) = sheet_holes(true, 12);
    let (torn, m) = sheet_holes(false, 12);
    assert!(2 * kept < torn, "holes: kept {kept} vs {torn}");
    // The gaps were mostly filled from bunched-up particles.
    let growth = n as f64 / m as f64 - 1.0;
    assert!(growth.abs() < 0.03, "particles {n} vs {m}");
}

#[test]
fn apic_keeps_a_swirl_that_pic_damps() {
    let apic = floating(0.1);
    let mut pic = floating(0.1);
    pic.transfer = FlipTransfer::Flip;
    pic.flip_ratio = 0.0;
    let mut blend = floating(0.1);
    blend.transfer = FlipTransfer::Flip;
    let (a, p) = (spin_kept(apic, 4.0, 12), spin_kept(pic, 4.0, 12));
    let b = spin_kept(blend, 4.0, 12);
    // FLIP at 95% keeps about as much, but noisily; PIC loses a third.
    assert!(b > 0.8, "FLIP kept {b}");
    assert!(a > 0.85, "APIC kept {a}");
    assert!(p < a - 0.1, "PIC kept {p}, APIC {a}");
}

/// How square a floating blob still is: its outermost particle's
/// distance from the middle over its furthest reach along an axis (√3 for
/// a cube, 1 for a ball).
fn squareness(f: &FlipFrame) -> f32 {
    let centre = (0..3)
        .map(|a| f.positions.iter().map(|p| p[a]).sum::<f32>() / f.len() as f32)
        .collect::<Vec<_>>();
    let rel = |p: &[f32; 3]| [0, 1, 2].map(|a| p[a] - centre[a]);
    let round = f
        .positions
        .iter()
        .map(|p| rel(p).iter().map(|v| v * v).sum::<f32>().sqrt())
        .fold(0.0, f32::max);
    let axis = f
        .positions
        .iter()
        .map(|p| rel(p).iter().fold(0.0f32, |m, v| m.max(v.abs())))
        .fold(0.0, f32::max);
    round / axis
}

#[test]
fn surface_tension_rounds_a_floating_cube() {
    const END: i32 = 25;
    let plain = floating(0.1);
    let mut tense = floating(0.1);
    tense.surface_tension = 2.0;
    let a = liquid(&run(scene(plain, END), END), END);
    let b = liquid(&run(scene(tense, END), END), END);
    let (sa, sb) = (squareness(&a), squareness(&b));
    assert!(sb < sa - 0.1, "with tension {sb}, without {sa}");
    // Still all there and together.
    assert!(b.len() > a.len() * 9 / 10);
}

#[test]
fn still_water_round_a_ball_stays_still() {
    // A ball sitting in the tank's water: its voxels are only partly open
    // all round, and the water must still be at rest.
    const END: i32 = 25;
    let mut desc = tank();
    desc.fills.push(block_fill([0.0; 3], [1.0, 0.25, 0.25]));
    let mut setup = scene(desc, END);
    setup
        .bodies
        .push(body(BLOCK, BodyKind::Static, [0.5, 0.1, 0.125]));
    setup.colliders.push(collider(
        BodyId(BLOCK),
        ColliderShape::Sphere { radius: 0.07 },
    ));
    let sim = run(setup, END);
    let end = liquid(&sim, END);
    assert!(fastest(&end) < 0.02, "{}", fastest(&end));
}

#[test]
fn liquid_slides_down_a_slope() {
    // A ramp 20° steep, its top at the tank's −X end; liquid poured on
    // the top runs down and off its low end without getting into it.
    const END: i32 = 24;
    let angle = 20.0f32.to_radians();
    let (s, c) = ((-angle / 2.0).sin(), (-angle / 2.0).cos());
    let centre = [0.45, 0.15, 0.125];
    let half = [0.4, 0.05, 0.2];
    let mut desc = tank();
    desc.fills
        .push(block_fill([0.1, 0.33, 0.05], [0.25, 0.45, 0.2]));
    let mut setup = scene(desc, END);
    let mut ramp = body(BLOCK, BodyKind::Static, centre);
    ramp.start_pose.rotation = [0.0, 0.0, s, c];
    setup.bodies.push(ramp);
    setup.colliders.push(collider(
        BodyId(BLOCK),
        ColliderShape::Box { half_extents: half },
    ));
    let sim = run(setup, END);
    let inside = |p: &[f32; 3]| {
        // Into the ramp's own frame (a turn about Z by +angle undoes it).
        let (x, y) = (p[0] - centre[0], p[1] - centre[1]);
        let (sa, ca) = angle.sin_cos();
        let lx = ca * x - sa * y;
        let ly = sa * x + ca * y;
        lx.abs() < half[0] - 1.0e-3
            && ly.abs() < half[1] - 1.0e-3
            && (p[2] - centre[2]).abs() < half[2]
    };
    for frame in 1..=END {
        let f = liquid(&sim, frame);
        assert!(
            !f.positions.iter().any(inside),
            "liquid inside the ramp on frame {frame}"
        );
    }
    let end = liquid(&sim, END);
    let past = end.positions.iter().filter(|p| p[0] > 0.7).count();
    assert!(
        past > end.len() / 5,
        "{past} of {} ran off the ramp",
        end.len()
    );
}

#[test]
fn reseeding_refills_a_hole_and_thins_a_crowd() {
    use crate::flip_reseed::{ReseedTime, reseed};
    let mut desc = tank();
    desc.fills.push(block_fill([0.0; 3], [1.0, 0.25, 0.25]));
    let d = Dims {
        n: desc.dims().unwrap(),
        dx: DX,
        origin: [0.0; 3],
    };
    let mut f = fill(&desc, &d, 7, &[]);
    let hole = d.cell(10, 2, 3);
    let crowd = d.cell(14, 2, 3);
    let crowd_centre = d.cell_centre(14, 2, 3);
    let in_cell = |p: &[f32; 3], c: usize| crate::flip_grid::cell_of(&d, *p) == c;
    // Leave one particle in the hole's voxel: empty voxels are air.
    let mut first = true;
    let keep: Vec<bool> = f
        .positions
        .iter()
        .map(|p| {
            if !in_cell(p, hole) {
                return true;
            }
            std::mem::take(&mut first)
        })
        .collect();
    f.retain(&keep);
    for n in 0..30 {
        let o = 0.01 * (n % 5) as f32 * DX;
        f.push(
            [crowd_centre[0] + o, crowd_centre[1] - o, crowd_centre[2]],
            [0.0; 3],
            None,
        );
    }
    let vel = [0, 1, 2].map(|a| vec![0.0f32; d.face_size(a).iter().product()]);
    let solid = vec![false; d.cells()];
    let time = ReseedTime {
        seed: 7,
        frame: 2,
        step: 0,
    };
    reseed(&desc, &d, &time, &mut f, &vel, &solid, &[]);
    let count = |c: usize| f.positions.iter().filter(|p| in_cell(p, c)).count();
    assert!(count(hole) >= 2, "{}", count(hole));
    assert_eq!(count(crowd), 16);
    assert!(f.is_consistent());
}

/// A deeper dam (half the tank high) for the narrow band to have an
/// inside.
fn deep_dam(band: u32) -> FlipDesc {
    let mut desc = tank();
    desc.fills.push(block_fill([0.0; 3], [0.4, 0.45, 0.25]));
    desc.narrow_band = band;
    desc
}

#[test]
fn a_narrow_band_keeps_the_volume_with_fewer_particles() {
    const END: i32 = 37;
    let full = run(scene(deep_dam(0), END), END);
    let banded = run(scene(deep_dam(2), END), END);
    let start = liquid(&full, 1).volume();
    let front = |f: &FlipFrame| {
        let deep = f
            .interior
            .iter()
            .map(|c| (c.cell as usize % 24) as f32 * DX)
            .fold(0.0f32, f32::max);
        f.positions.iter().map(|p| p[0]).fold(deep, f32::max)
    };
    for frame in [2, 13, 25, END] {
        let (a, b) = (liquid(&full, frame), liquid(&banded, frame));
        assert!(b.is_consistent());
        // The band's volume correction holds it within a few percent.
        assert!(
            (b.volume() - start).abs() < 0.05 * start,
            "frame {frame}: {} vs {start}",
            b.volume()
        );
        if frame > 2 {
            assert!(!b.interior.is_empty(), "frame {frame} has no deep liquid");
            assert!(
                b.len() < a.len() * 3 / 4,
                "frame {frame}: {} vs {}",
                b.len(),
                a.len()
            );
        }
        assert!(
            (front(&a) - front(&b)).abs() < 0.15,
            "frame {frame}: fronts {} and {}",
            front(&a),
            front(&b)
        );
    }
}

#[test]
fn a_narrow_band_run_resumes_like_a_straight_one() {
    let setup = || scene(deep_dam(2), 12);
    let straight = run(setup(), 12);
    let dir = crate::opsim_tests::scratch("flip-band-resume");
    let path = dir.join("flip.opsim");
    run(setup(), 6).save(&path, 1).unwrap();
    let mut loaded = Simulation::load(&path, 1, setup()).unwrap();
    loaded
        .advance_to(12, &std::sync::atomic::AtomicBool::new(false), |_| {})
        .unwrap();
    for frame in 1..=12 {
        assert_eq!(
            liquid(&loaded, frame),
            liquid(&straight, frame),
            "frame {frame}"
        );
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn still_water_under_a_narrow_band_stays_still() {
    const END: i32 = 25;
    let mut desc = tank();
    desc.fills.push(block_fill([0.0; 3], [1.0, 0.25, 0.25]));
    desc.narrow_band = 2;
    let sim = run(scene(desc, END), END);
    let end = liquid(&sim, END);
    assert!(fastest(&end) < 0.02, "{}", fastest(&end));
    let deepest = end
        .interior
        .iter()
        .map(|c| c.velocity)
        .fold(0.0f32, |m, v| {
            m.max(v.iter().fold(0.0f32, |m, x| m.max(x.abs())))
        });
    assert!(deepest < 0.02, "{deepest}");
    assert!(!end.interior.is_empty());
}

#[test]
#[ignore]
fn band_probe() {
    const END: i32 = 49;
    let banded = run(scene(deep_dam(2), END), END);
    let full = run(scene(deep_dam(0), END), END);
    for frame in (1..=END).step_by(4) {
        let b = liquid(&banded, frame);
        let a = liquid(&full, frame);
        let cells = |f: &crate::FlipFrame| {
            let mut set = std::collections::HashSet::new();
            for p in &f.positions {
                let q = p.map(|v| (v / f.voxel_size).floor() as i32);
                set.insert(q);
            }
            set.len() + f.interior.len()
        };
        eprintln!(
            "frame {frame}: band particles {} deep {} volume {:.5} cells {} | full {} {:.5} cells {}",
            b.len(),
            b.interior.len(),
            b.volume(),
            cells(&b),
            a.len(),
            a.volume(),
            cells(&a)
        );
    }
}

/// Particles that reseeding, the narrow band and sheet keeping add or drop
/// keep their rest layers in step: every frame stays consistent and every
/// particle has all its layers.
#[test]
fn added_and_dropped_particles_keep_their_rest_layers() {
    const END: i32 = 25;
    for band in [0, 2] {
        let mut desc = deep_dam(band);
        desc.rest = Some(RestLayers::default());
        let sim = run(scene(desc, END), END);
        for frame in [2, 13, END] {
            let f = liquid(&sim, frame);
            assert!(f.is_consistent(), "band {band} frame {frame}");
            assert_eq!(f.rest_layers(), 3, "band {band} frame {frame}");
            assert!(f.rest.iter().flatten().all(|x| x.is_finite()));
        }
    }
}

/// A particle added among older ones takes the nearest one's rest offset
/// and distortion, so the texture runs on across it.
#[test]
fn a_new_particle_inherits_its_neighbours_rest_layers() {
    let d = Dims {
        n: [4, 4, 4],
        dx: 0.1,
        origin: [0.0; 3],
    };
    let settings = RestLayers {
        layers: 2,
        max_distortion: 1.0,
    };
    let mut f = FlipFrame::default();
    for p in [[0.15, 0.15, 0.15], [0.17, 0.15, 0.15], [0.15, 0.17, 0.15]] {
        f.push(p, [0.0; 3], None);
        f.rest
            .extend([[p[0] + 0.05, p[1], p[2]], [p[0], p[1] - 0.02, p[2]]]);
        f.rest_distortion.extend([0.3, 0.8]);
    }
    let first_new = f.next_id;
    f.push([0.16, 0.16, 0.15], [0.0; 3], Some(&settings));
    crate::flip_world::inherit_rest(&d, &settings, &mut f, first_new);
    let near = |a: [f32; 3], b: [f32; 3]| (0..3).all(|k| (a[k] - b[k]).abs() < 1e-5);
    assert!(near(f.rest[6], [0.21, 0.16, 0.15]), "{:?}", f.rest[6]);
    assert!(near(f.rest[7], [0.16, 0.14, 0.15]), "{:?}", f.rest[7]);
    assert!((f.rest_distortion[6] - 0.3).abs() < 1e-5);
    assert!((f.rest_distortion[7] - 0.8).abs() < 1e-5);
}
