//! Sand, snow, soil and liquids, core side (physics stages 8 and 10):
//! making meshes material bodies, their settings, the simulated points in
//! the shown scene, save and reopen, and the cache file. Names and
//! defaults are Operandi's own provisional ones (PHYS-Q20).
#![cfg(feature = "physics")]
use glam::{DVec3, dvec3};
use operandi_core::evaluate::Purpose;
use operandi_core::physics_continua::ContinuumKind;
use operandi_core::*;
use serde_json::Value;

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

fn answer(e: &mut Editor, text: &str) -> Value {
    let answer = command_line::run_line(e, text)
        .expect("headless")
        .expect("answers")
        .expect("some JSON");
    serde_json::from_str(&answer).unwrap()
}

fn go_to(e: &mut Editor, frame: i64) {
    let t = e.scene.time.rate.tick_of(frame);
    e.set_current_time(t, false).unwrap();
}

/// The shown mesh of item `id`: (points in world space, polygon count).
fn shown(e: &Editor, id: u64) -> (Vec<DVec3>, usize) {
    let scene = e.evaluated(Purpose::Final);
    let world = scene.world_matrix(id).unwrap();
    let mesh = &scene.item(id).unwrap().mesh;
    let points = mesh
        .vertices
        .iter()
        .map(|p| world.transform_point3(*p))
        .collect();
    (points, mesh.faces.len())
}

fn mean_height(points: &[DVec3]) -> f64 {
    points.iter().map(|p| p.y).sum::<f64>() / points.len() as f64
}

/// A 0.4 m cube mesh item centred at `at`.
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

/// A block at y = 1 made `kind`, in a small domain, run to frame 12.
fn simulated(kind: &str) -> (Editor, u64) {
    let mut e = Editor::default();
    let block = add_block(&mut e, dvec3(0., 1., 0.));
    ok(
        &mut e,
        &format!("operandi.physics.continuum.make item:{block} type:{kind}"),
    );
    ok(
        &mut e,
        &format!(
            "operandi.physics.continuum.set item:{block} attr:domain value:[-0.6,0,-0.6,0.6,1.4,0.6]"
        ),
    );
    // Pushing bodies and a liquid's capped steps would need a newer file.
    for old in [
        "pushBodies value:off",
        "cfl value:2",
        "maxSubsteps value:64",
    ] {
        ok(
            &mut e,
            &format!("operandi.physics.continuum.set item:{block} attr:{old}"),
        );
    }
    ok(&mut e, "operandi.physics.simulate frame:12");
    (e, block)
}

#[test]
fn make_set_and_remove_are_one_undo_step_each() {
    let mut e = Editor::default();
    let block = add_block(&mut e, DVec3::ZERO);
    ok(
        &mut e,
        &format!("operandi.physics.continuum.make item:{block}"),
    );
    let c = e.scene.item(block).unwrap().continuum().unwrap().clone();
    assert_eq!(c.kind, ContinuumKind::Sand, "sand unless told");
    assert_eq!(
        e.scene.dynamics_solvers().count(),
        1,
        "a solver came with it"
    );

    // Changing type keeps the other settings.
    ok(
        &mut e,
        &format!("operandi.physics.continuum.set item:{block} attr:resolution value:0.03"),
    );
    ok(
        &mut e,
        &format!("operandi.physics.continuum.make item:{block} type:liquid"),
    );
    let c = e.scene.item(block).unwrap().continuum().unwrap();
    assert_eq!((c.kind, c.resolution), (ContinuumKind::Liquid, 0.03));
    e.dispatch(Command::Undo).unwrap();
    let c = e.scene.item(block).unwrap().continuum().unwrap();
    assert_eq!(c.kind, ContinuumKind::Sand);
    e.dispatch(Command::Undo).unwrap();
    assert_eq!(
        e.scene.item(block).unwrap().continuum().unwrap().resolution,
        0.05
    );

    ok(
        &mut e,
        &format!("operandi.physics.continuum.remove item:{block}"),
    );
    assert!(!e.scene.item(block).unwrap().is_continuum());
    e.dispatch(Command::Undo).unwrap();
    assert!(e.scene.item(block).unwrap().is_continuum());
}

#[test]
fn bad_input_is_refused_and_changes_nothing() {
    let mut e = Editor::default();
    let block = add_block(&mut e, DVec3::ZERO);
    assert!(
        err(
            &mut e,
            "operandi.physics.continuum.set attr:resolution value:0.1"
        )
        .contains("Select")
    );
    assert!(
        err(
            &mut e,
            &format!("operandi.physics.continuum.make item:{block} type:lava")
        )
        .contains("Unknown material")
    );
    ok(
        &mut e,
        &format!("operandi.physics.continuum.make item:{block} type:snow"),
    );
    let before = e.scene.item(block).unwrap().continuum().cloned();
    for bad in [
        "attr:resolution value:0",
        "attr:frictionAngle value:95",
        "attr:splash value:2",
        "attr:surfaceTension value:-1",
        "attr:narrowBand value:1",
        "attr:narrowBand value:2.5",
        "attr:narrowBand value:17",
        "attr:domain value:[1,1,1,0,0,0]",
        "attr:velocity value:[1,2]",
        "attr:nonsense value:1",
    ] {
        err(
            &mut e,
            &format!("operandi.physics.continuum.set item:{block} {bad}"),
        );
    }
    assert_eq!(e.scene.item(block).unwrap().continuum().cloned(), before);

    // An empty mesh has nothing to fill; a cloth isn't made sand.
    e.dispatch(Command::NewMesh).unwrap();
    let empty = e.scene.active().unwrap().id;
    assert!(
        err(
            &mut e,
            &format!("operandi.physics.continuum.make item:{empty}")
        )
        .contains("no polygons")
    );
    let other = add_block(&mut e, DVec3::ZERO);
    ok(&mut e, &format!("operandi.physics.cloth.make item:{other}"));
    err(
        &mut e,
        &format!("operandi.physics.continuum.make item:{other}"),
    );
    assert!(e.scene.item(other).unwrap().is_cloth());
}

#[test]
fn sand_falls_as_points_and_the_mesh_shows_before_the_start() {
    let (mut e, block) = simulated("sand");
    go_to(&mut e, 0);
    let (points, faces) = shown(&e, block);
    assert_eq!((points.len(), faces), (8, 6), "the block itself");

    go_to(&mut e, 12);
    let (points, faces) = shown(&e, block);
    assert_eq!(faces, 0, "points only");
    assert!(points.len() > 300, "the inside is filled: {}", points.len());
    assert!(
        mean_height(&points) < 0.95,
        "it fell: {}",
        mean_height(&points)
    );
    for p in &points {
        assert!(
            p.y > -1.0e-3 && p.x.abs() < 0.6 && p.z.abs() < 0.6,
            "inside the domain: {p}"
        );
    }
    let q = answer(&mut e, "operandi.physics.query");
    let c = &q["continua"][0];
    assert_eq!(
        (c["type"].as_str(), c["simulated"].as_bool()),
        (Some("sand"), Some(true))
    );
}

#[test]
fn liquid_runs_on_flip_and_falls() {
    let (mut e, block) = simulated("liquid");
    go_to(&mut e, 12);
    let (points, faces) = shown(&e, block);
    assert_eq!(faces, 0);
    assert!(points.len() > 300, "{}", points.len());
    assert!(mean_height(&points) < 0.95, "{}", mean_height(&points));
}

/// The liquid's quality settings reach the solver: Keep Swirls off and a
/// narrow band still run, and the liquid under the band shows as points
/// (the display and meshers see it whole, not hollow).
#[test]
fn liquid_quality_settings_run_and_a_narrow_band_shows_whole() {
    let mut e = Editor::default();
    let block = add_block(&mut e, dvec3(0., 0.3, 0.));
    ok(
        &mut e,
        &format!("operandi.physics.continuum.make item:{block} type:liquid"),
    );
    for set in [
        "attr:domain value:[-0.6,0,-0.6,0.6,1,0.6]",
        "attr:apic value:off",
        "attr:surfaceTension value:0.073",
        "attr:narrowBand value:2",
        // Pushing bodies and capped steps would need a newer file.
        "attr:pushBodies value:off",
        "attr:cfl value:2",
        "attr:maxSubsteps value:64",
    ] {
        ok(
            &mut e,
            &format!("operandi.physics.continuum.set item:{block} {set}"),
        );
    }
    let q = answer(&mut e, "operandi.physics.query");
    let c = &q["continua"][0];
    assert_eq!(
        (
            c["apic"].as_bool(),
            c["reseed"].as_bool(),
            c["narrowBand"].as_u64()
        ),
        (Some(false), Some(true), Some(2))
    );
    assert_eq!(c["surfaceTension"].as_f64(), Some(0.073));
    let scene = persistence::encode(&e.scene).unwrap();
    let mut doc: Value = serde_json::from_slice(&scene).unwrap();
    assert_eq!(doc["version"], 117);
    let reopened = persistence::decode(&scene).unwrap();
    assert_eq!(
        reopened.item(block).unwrap().continuum(),
        e.scene.item(block).unwrap().continuum()
    );
    doc["version"] = 116.into();
    let older = serde_json::to_vec(&doc).unwrap();
    assert!(persistence::decode(&older).unwrap_err().contains("117"));

    ok(&mut e, "operandi.physics.simulate frame:6");
    go_to(&mut e, 6);
    let (points, _) = shown(&e, block);
    let data = &e.scene.particle_points.get(block).expect("simulated").data;
    let deep = data.ids.iter().filter(|&&id| id >> 63 == 1).count();
    assert!(
        deep > 0 && deep % 8 == 0,
        "{deep} points stand in for the deep liquid"
    );
    assert_eq!(points.len(), data.ids.len());
}

#[test]
fn materials_save_reopen_and_keep_their_cache() {
    let (mut e, block) = simulated("soil");
    let bytes = persistence::encode(&e.scene).unwrap();
    let doc: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(doc["version"], 106);
    let back = persistence::decode(&bytes).unwrap();
    assert_eq!(
        back.item(block).unwrap().continuum(),
        e.scene.item(block).unwrap().continuum()
    );

    let dir = std::env::temp_dir().join(format!("operandi-continua-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("soil.opscene");
    persistence::save(&path, &e.scene).unwrap();
    go_to(&mut e, 12);
    let simulated = shown(&e, block).0;
    e.physics_save_cache(&path).unwrap();
    let mut opened = Editor {
        scene: persistence::load(&path).unwrap(),
        ..Editor::default()
    };
    opened.physics_load_cache(&path);
    go_to(&mut opened, 12);
    assert_eq!(shown(&opened, block).0, simulated);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn play_sees_frames_while_a_worker_simulates_the_rest() {
    // The window asks every redraw while the worker steps frame after
    // frame: play sees frame 3 before the worker reaches the end.
    let mut e = Editor::default();
    let block = add_block(&mut e, dvec3(0., 1., 0.));
    ok(
        &mut e,
        &format!("operandi.physics.continuum.make item:{block}"),
    );
    ok(
        &mut e,
        &format!(
            "operandi.physics.continuum.set item:{block} attr:domain value:[-0.6,0,-0.6,0.6,1.4,0.6]"
        ),
    );
    e.physics_sync();
    let job = e.physics_job(Some(48)).unwrap();
    let done = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let worker_done = done.clone();
    let worker = std::thread::spawn(move || {
        job.run(&std::sync::atomic::AtomicBool::new(false), |_| {})
            .unwrap();
        worker_done.store(true, std::sync::atomic::Ordering::SeqCst);
    });
    let mut seen_early = false;
    while !done.load(std::sync::atomic::Ordering::SeqCst) {
        if e.physics_ready_at(3) {
            seen_early = !e.physics_ready_at(48);
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(16));
    }
    worker.join().unwrap();
    assert!(seen_early, "play saw frame 3 before the worker finished");
}

/// Method and Iterations: set by command, shown by the query, refused out
/// of range, saved as version 152, undone in one step, and a
/// position-based sand block falls like an MLS one.
#[test]
fn a_position_based_sand_block_falls_saves_and_undoes() {
    let mut e = Editor::default();
    let block = add_block(&mut e, dvec3(0., 1., 0.));
    ok(
        &mut e,
        &format!("operandi.physics.continuum.make item:{block} type:sand"),
    );
    ok(
        &mut e,
        &format!(
            "operandi.physics.continuum.set item:{block} attr:domain value:[-0.6,0,-0.6,0.6,1.4,0.6]"
        ),
    );
    let set = |what: &str| format!("operandi.physics.continuum.set item:{block} {what}");
    ok(&mut e, &set("attr:pushBodies value:off"));
    ok(&mut e, &set("attr:method value:positionBased"));
    ok(&mut e, &set("attr:iterations value:6"));
    assert!(err(&mut e, &set("attr:iterations value:0")).contains("between 1 and 64"));
    assert!(err(&mut e, &set("attr:iterations value:2.5")).contains("whole"));
    assert!(err(&mut e, &set("attr:method value:fast")).contains("mls or positionBased"));
    let q = answer(&mut e, "operandi.physics.query");
    let c = &q["continua"][0];
    assert_eq!(
        (c["method"].as_str(), c["iterations"].as_u64()),
        (Some("positionBased"), Some(6))
    );

    let bytes = persistence::encode(&e.scene).unwrap();
    let mut doc: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(doc["version"], 152);
    let back = persistence::decode(&bytes).unwrap();
    assert_eq!(
        back.item(block).unwrap().continuum(),
        e.scene.item(block).unwrap().continuum()
    );
    doc["version"] = 125.into();
    let older = serde_json::to_vec(&doc).unwrap();
    assert!(persistence::decode(&older).unwrap_err().contains("152"));

    for _ in 0..2 {
        e.dispatch(Command::Undo).unwrap();
    }
    let method = |e: &Editor| e.scene.item(block).unwrap().continuum().unwrap().method;
    assert_eq!(
        method(&e),
        operandi_core::physics_continua::ContinuumMethod::Mls,
        "two undos take Iterations and Method back"
    );
    for _ in 0..2 {
        e.dispatch(Command::Redo).unwrap();
    }
    assert_eq!(
        method(&e),
        operandi_core::physics_continua::ContinuumMethod::PositionBased
    );

    ok(&mut e, "operandi.physics.simulate frame:12");
    go_to(&mut e, 12);
    let (points, _) = shown(&e, block);
    assert!(points.len() > 300, "the inside is filled: {}", points.len());
    assert!(
        mean_height(&points) < 0.95,
        "it fell: {}",
        mean_height(&points)
    );
    assert!(points.iter().all(|p| p.is_finite() && p.y > -1.0e-3));
}
