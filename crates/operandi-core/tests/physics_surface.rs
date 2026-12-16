//! Particle Surface, core side (physics stage 11): the mesher on its own
//! (a lone particle is a ball of its radius, packed particles one closed
//! sheet, the result is closed, facing out and the same every time), and
//! the item in the scene (add, settings, undo, the shown surface around
//! simulated liquid and particles, Freeze, save and reopen). Names and
//! defaults are Operandi's own provisional ones (PHYS-Q22).
use std::collections::HashMap;

use glam::{DVec3, dvec3};
use operandi_core::evaluate::Purpose;
use operandi_core::physics_surface_mesh::{SurfaceMesh, SurfaceParams, mesh_particles};
use operandi_core::*;
use serde_json::Value;

fn params(radius: f64) -> SurfaceParams {
    SurfaceParams {
        radius,
        voxel_size: radius * 0.25,
        reach: 2.0,
        smoothing: 0,
    }
}

/// Every edge has exactly two quads, running opposite ways (closed and
/// consistently facing).
fn assert_closed(m: &SurfaceMesh) {
    let mut edges: HashMap<(u32, u32), i32> = HashMap::new();
    for q in &m.quads {
        let mut seen = q.to_vec();
        seen.sort_unstable();
        seen.dedup();
        assert_eq!(seen.len(), 4, "a quad repeats a point: {q:?}");
        for j in 0..4 {
            *edges.entry((q[j], q[(j + 1) % 4])).or_default() += 1;
        }
    }
    for (&(a, b), &n) in &edges {
        assert_eq!(n, 1, "edge {a}-{b} is used {n} times one way");
        assert_eq!(edges.get(&(b, a)), Some(&1), "edge {a}-{b} is open");
    }
}

/// Six times the signed volume (positive when the quads face out).
fn volume(m: &SurfaceMesh) -> f64 {
    let mut v = 0.0;
    for q in &m.quads {
        let p = q.map(|i| m.points[i as usize]);
        v += p[0].dot(p[1].cross(p[2])) + p[0].dot(p[2].cross(p[3]));
    }
    v / 6.0
}

fn components(m: &SurfaceMesh) -> usize {
    let mut parent: Vec<usize> = (0..m.points.len()).collect();
    fn root(p: &mut [usize], mut i: usize) -> usize {
        while p[i] != i {
            p[i] = p[p[i]];
            i = p[i];
        }
        i
    }
    for q in &m.quads {
        for j in 1..4 {
            let (a, b) = (
                root(&mut parent, q[0] as usize),
                root(&mut parent, q[j] as usize),
            );
            parent[a] = b;
        }
    }
    (0..m.points.len())
        .filter(|&i| root(&mut parent, i) == i)
        .count()
}

#[test]
fn a_lone_particle_is_a_closed_ball_of_its_radius() {
    let at = dvec3(0.31, -1.2, 4.07);
    let m = mesh_particles(&[at], &[], &params(0.1)).unwrap();
    assert!(m.quads.len() > 50, "{} quads", m.quads.len());
    assert_closed(&m);
    assert!(volume(&m) > 0.0, "faces out");
    let mean = m.points.iter().map(|p| (*p - at).length()).sum::<f64>() / m.points.len() as f64;
    assert!((mean - 0.1).abs() < 0.01, "mean radius {mean}");
    let ball = 4.0 / 3.0 * std::f64::consts::PI * 0.001;
    assert!(
        (volume(&m) / ball - 1.0).abs() < 0.15,
        "volume {}",
        volume(&m)
    );
}

#[test]
fn near_particles_join_and_far_ones_stay_apart() {
    let p = params(0.1);
    let near = mesh_particles(&[DVec3::ZERO, dvec3(0.15, 0., 0.)], &[], &p).unwrap();
    assert_eq!(components(&near), 1);
    assert_closed(&near);
    let far = mesh_particles(&[DVec3::ZERO, dvec3(1.0, 0., 0.)], &[], &p).unwrap();
    assert_eq!(components(&far), 2);
    assert_closed(&far);
}

#[test]
fn a_packed_block_has_a_flat_top() {
    // A 10×10×4 block of particles 0.05 apart, as FLIP packs them.
    let mut pts = Vec::new();
    for z in 0..10 {
        for y in 0..4 {
            for x in 0..10 {
                pts.push(dvec3(x as f64, y as f64, z as f64) * 0.05);
            }
        }
    }
    let p = SurfaceParams {
        radius: 0.03,
        voxel_size: 0.0125,
        reach: 2.0,
        smoothing: 4,
    };
    let m = mesh_particles(&pts, &[], &p).unwrap();
    assert_closed(&m);
    assert_eq!(components(&m), 1);
    // Points over the middle of the top sit at one height.
    let top: Vec<f64> = (m.points.iter())
        .filter(|q| q.y > 0.15 && (0.1..0.35).contains(&q.x) && (0.1..0.35).contains(&q.z))
        .map(|q| q.y)
        .collect();
    assert!(top.len() > 20);
    let (lo, hi) = top
        .iter()
        .fold((f64::MAX, f64::MIN), |(l, h), &y| (l.min(y), h.max(y)));
    assert!(hi - lo < 0.006, "bumpy top: {lo}..{hi}");
}

#[test]
fn sizes_scale_the_radius_and_bad_settings_are_refused() {
    let big = mesh_particles(&[DVec3::ZERO], &[2.0], &params(0.1)).unwrap();
    let r = big.points.iter().map(|p| p.length()).sum::<f64>() / big.points.len() as f64;
    assert!((r - 0.2).abs() < 0.02, "radius {r}");
    assert_eq!(
        mesh_particles(&[], &[], &params(0.1)).unwrap(),
        SurfaceMesh::default()
    );
    let zero = mesh_particles(&[DVec3::ZERO], &[0.0], &params(0.1)).unwrap();
    assert!(zero.quads.is_empty(), "a size 0 particle has no surface");
    for bad in [
        SurfaceParams {
            radius: 0.0,
            ..params(0.1)
        },
        SurfaceParams {
            voxel_size: -1.0,
            ..params(0.1)
        },
        SurfaceParams {
            reach: 0.5,
            ..params(0.1)
        },
    ] {
        assert!(mesh_particles(&[DVec3::ZERO], &[], &bad).is_err());
    }
    // A grid far too fine for the spread is refused, not allocated.
    let spread = [
        DVec3::ZERO,
        dvec3(1000., 1000., 1000.),
        dvec3(-1000., 0., 500.),
    ];
    let fine = SurfaceParams {
        radius: 50.0,
        voxel_size: 0.01,
        reach: 2.0,
        smoothing: 0,
    };
    assert!(
        mesh_particles(&spread, &[], &fine)
            .unwrap_err()
            .contains("Voxel Size")
    );
}

#[test]
fn the_same_particles_give_the_same_surface() {
    let pts: Vec<DVec3> = (0..200)
        .map(|i| {
            let t = i as f64 * 0.37;
            dvec3(t.sin(), (t * 1.3).cos(), (t * 0.7).sin()) * 0.4
        })
        .collect();
    let p = SurfaceParams {
        smoothing: 3,
        ..params(0.06)
    };
    let a = mesh_particles(&pts, &[], &p).unwrap();
    let b = mesh_particles(&pts, &[], &p).unwrap();
    assert_eq!(a, b);
    assert_closed(&a);
}

// ------------------------------------------------------------ in the scene

fn ok(e: &mut Editor, text: &str) {
    if let Err(err) = command_line::run_line(e, text).expect("headless") {
        panic!("{text}: {err}");
    }
}

fn err(e: &mut Editor, text: &str) -> String {
    command_line::run_line(e, text)
        .expect("headless")
        .expect_err("should be refused")
}

#[cfg(feature = "physics")]
fn go_to(e: &mut Editor, frame: i64) {
    let t = e.scene.time.rate.tick_of(frame);
    e.set_current_time(t, false).unwrap();
}

/// The shown polygons of item `id`.
fn shown_faces(e: &Editor, id: u64) -> usize {
    e.evaluated(Purpose::Final)
        .item(id)
        .unwrap()
        .mesh
        .faces
        .len()
}

/// A mesh item of eight points (a 0.4 m cube's corners) at `at`.
fn add_block(e: &mut Editor, at: DVec3) -> u64 {
    e.dispatch(Command::NewMesh).unwrap();
    let item = e.scene.active_mut().unwrap();
    item.name = "Block".into();
    item.mesh = cube_geometry(DVec3::ZERO, DVec3::splat(0.4))
        .unwrap()
        .into();
    item.transform.translation = at;
    item.id
}

fn surfaces(e: &Editor) -> Vec<u64> {
    e.scene.particle_surfaces().map(|i| i.id).collect()
}

#[test]
fn add_set_and_undo_are_one_step_each() {
    let mut e = Editor::default();
    let block = add_block(&mut e, DVec3::ZERO);
    ok(
        &mut e,
        &format!("operandi.physics.surface.add item:{block}"),
    );
    let s = surfaces(&e)[0];
    let item = e.scene.item(s).unwrap();
    assert_eq!(item.name, "Block Surface");
    assert_eq!(
        e.scene.selection.item,
        Some(s),
        "the new surface is selected"
    );
    let settings = item.particle_surface().unwrap().clone();
    assert_eq!(settings.source, Some(block));
    assert_eq!(settings.voxel_size, settings.radius * 0.5);

    ok(
        &mut e,
        &format!("operandi.physics.surface.set item:{s} attr:radius value:0.08"),
    );
    ok(
        &mut e,
        &format!("operandi.physics.surface.set item:{s} attr:smoothing value:2"),
    );
    let now = e.scene.item(s).unwrap().particle_surface().unwrap();
    assert_eq!((now.radius, now.smoothing), (0.08, 2));
    e.dispatch(Command::Undo).unwrap();
    e.dispatch(Command::Undo).unwrap();
    assert_eq!(e.scene.item(s).unwrap().particle_surface(), Some(&settings));
    e.dispatch(Command::Undo).unwrap();
    assert!(surfaces(&e).is_empty());

    // Refusals change nothing.
    ok(
        &mut e,
        &format!("operandi.physics.surface.add item:{block}"),
    );
    let s = surfaces(&e)[0];
    for bad in [
        "attr:radius value:0",
        "attr:voxelSize value:-1",
        "attr:reach value:0.5",
        "attr:smoothing value:1.5",
        "attr:material value:\"\"",
        &format!("attr:source value:{s}"),
        "attr:nonsense value:1",
    ] {
        err(
            &mut e,
            &format!("operandi.physics.surface.set item:{s} {bad}"),
        );
    }
    assert_eq!(
        e.scene.item(s).unwrap().particle_surface().unwrap().source,
        Some(block)
    );
    assert!(
        err(
            &mut e,
            &format!("operandi.physics.surface.set item:{block} attr:radius value:1")
        )
        .contains("Select")
    );
    assert!(err(&mut e, &format!("operandi.physics.surface.add item:{s}")).contains("Select"));
}

#[test]
fn a_plain_mesh_s_points_are_wrapped_where_it_is() {
    let mut e = Editor::default();
    let block = add_block(&mut e, dvec3(3., 0., 0.));
    ok(
        &mut e,
        &format!("operandi.physics.surface.add item:{block}"),
    );
    let s = surfaces(&e)[0];
    ok(
        &mut e,
        &format!("operandi.physics.surface.set item:{s} attr:radius value:0.1"),
    );
    let shown = e.evaluated(Purpose::Final);
    let mesh = &shown.item(s).unwrap().mesh;
    assert!(!mesh.faces.is_empty());
    // Eight corner balls around x = 3.
    let (lo, hi) = mesh.bounds().unwrap();
    assert!(
        (lo.x - 2.7).abs() < 0.02 && (hi.x - 3.3).abs() < 0.02,
        "{lo} {hi}"
    );
    let source = e.scene.item(block).unwrap().mesh.faces[0].material.clone();
    assert!(
        mesh.faces.iter().all(|f| f.smooth && f.material == source),
        "the source's material"
    );
    // The document keeps its own (empty) mesh; picking sees that.
    assert!(e.scene.item(s).unwrap().mesh.faces.is_empty());
    assert!(
        e.evaluated(Purpose::Pick)
            .item(s)
            .unwrap()
            .mesh
            .faces
            .is_empty()
    );
    // Switched off, it shows its own mesh.
    ok(
        &mut e,
        &format!("operandi.physics.surface.set item:{s} attr:enable value:off"),
    );
    assert_eq!(shown_faces(&e, s), 0);
}

#[cfg(feature = "physics")]
#[test]
fn liquid_gets_a_surface_once_simulated_and_freezes() {
    let mut e = Editor::default();
    let block = add_block(&mut e, dvec3(0., 1., 0.));
    ok(
        &mut e,
        &format!("operandi.physics.continuum.make item:{block} type:liquid"),
    );
    ok(
        &mut e,
        &format!(
            "operandi.physics.continuum.set item:{block} attr:domain value:[-0.6,0,-0.6,0.6,1.4,0.6]"
        ),
    );
    ok(
        &mut e,
        &format!("operandi.physics.surface.add item:{block}"),
    );
    let s = surfaces(&e)[0];
    let settings = e.scene.item(s).unwrap().particle_surface().unwrap().clone();
    assert!(
        (settings.radius - 0.03).abs() < 1e-12,
        "0.6 × Resolution 0.05"
    );
    // Before the simulation there are no particles: an empty surface.
    assert_eq!(shown_faces(&e, s), 0);
    err(&mut e, &format!("operandi.physics.surface.freeze item:{s}"));

    ok(&mut e, "operandi.physics.simulate frame:12");
    go_to(&mut e, 12);
    let shown = e.evaluated(Purpose::Final);
    let mesh = shown.item(s).unwrap().mesh.clone();
    drop(shown);
    assert!(mesh.faces.len() > 100, "{} polygons", mesh.faces.len());
    assert!(mesh.is_closed(), "a closed body of water");
    let (lo, hi) = mesh.bounds().unwrap();
    assert!(lo.y > -0.05 && hi.y < 1.3, "inside the domain: {lo} {hi}");

    ok(&mut e, &format!("operandi.physics.surface.freeze item:{s}"));
    let frozen = e.scene.item(s).unwrap();
    assert!(!frozen.is_particle_surface());
    assert_eq!(frozen.mesh.faces.len(), mesh.faces.len());
    go_to(&mut e, 0);
    assert_eq!(
        shown_faces(&e, s),
        mesh.faces.len(),
        "frozen: it no longer follows"
    );
    e.dispatch(Command::Undo).unwrap();
    assert!(e.scene.item(s).unwrap().is_particle_surface());
    assert!(e.scene.item(s).unwrap().mesh.faces.is_empty());
}

#[cfg(feature = "physics")]
#[test]
fn freeze_simulates_when_the_frame_is_not_cached() {
    let mut e = Editor::default();
    let block = add_block(&mut e, dvec3(0., 1., 0.));
    ok(
        &mut e,
        &format!("operandi.physics.continuum.make item:{block} type:liquid"),
    );
    ok(
        &mut e,
        &format!(
            "operandi.physics.continuum.set item:{block} attr:domain value:[-0.6,0,-0.6,0.6,1.4,0.6]"
        ),
    );
    ok(
        &mut e,
        &format!("operandi.physics.surface.add item:{block}"),
    );
    let s = surfaces(&e)[0];
    go_to(&mut e, 6);
    ok(&mut e, &format!("operandi.physics.surface.freeze item:{s}"));
    assert!(e.scene.item(s).unwrap().mesh.faces.len() > 100);
}

#[test]
fn surfaces_save_reopen_as_version_115() {
    let mut e = Editor::default();
    let block = add_block(&mut e, DVec3::ZERO);
    let bytes = persistence::encode(&e.scene).unwrap();
    let doc: Value = serde_json::from_slice(&bytes).unwrap();
    assert!(
        doc["version"].as_u64().unwrap() < 115,
        "no surface, older number"
    );

    ok(
        &mut e,
        &format!("operandi.physics.surface.add item:{block}"),
    );
    let s = surfaces(&e)[0];
    ok(
        &mut e,
        &format!("operandi.physics.surface.set item:{s} attr:voxelSize value:0.02"),
    );
    let bytes = persistence::encode(&e.scene).unwrap();
    let mut doc: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(doc["version"], 115);
    let back = persistence::decode(&bytes).unwrap();
    assert_eq!(
        back.item(s).unwrap().particle_surface(),
        e.scene.item(s).unwrap().particle_surface()
    );
    assert!(
        back.item(s).unwrap().mesh.faces.is_empty(),
        "the surface itself isn't saved"
    );

    // A file that says 114 but holds a surface is refused.
    doc["version"] = 114.into();
    let old = serde_json::to_vec(&doc).unwrap();
    assert!(persistence::decode(&old).unwrap_err().contains("115"));
}

/// How long a liquid-sized surface takes: 128,000 particles in a
/// 2 × 0.5 × 2 m slab, 0.025 m apart, voxel 0.0075 m. Prints the time.
#[test]
#[ignore = "speed probe: cargo test --release --workspace -- --ignored surface_speed_probe --nocapture"]
fn surface_speed_probe() {
    let mut pts = Vec::new();
    for z in 0..80 {
        for y in 0..20 {
            for x in 0..80 {
                let jitter = ((x * 7 + y * 13 + z * 29) % 17) as f64 / 17.0 - 0.5;
                pts.push(
                    dvec3(x as f64, y as f64, z as f64) * 0.025 + DVec3::splat(jitter * 0.005),
                );
            }
        }
    }
    let p = SurfaceParams {
        radius: 0.015,
        voxel_size: 0.0075,
        reach: 2.0,
        smoothing: 4,
    };
    let t = std::time::Instant::now();
    let m = mesh_particles(&pts, &[], &p).unwrap();
    println!(
        "{} particles -> {} quads in {:.2?}",
        pts.len(),
        m.quads.len(),
        t.elapsed()
    );
    assert_closed(&m);
}
