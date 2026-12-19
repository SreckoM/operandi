//! Smoke and fire, core side (physics stage 9): Smoke Domains, smoke and
//! fire sources, their settings, the simulated frames written as `.vdb`
//! files the domain's volume shows, Export, and save and reopen. Names and
//! defaults are Operandi's own provisional ones (PHYS-Q21).
#![cfg(feature = "physics")]
use glam::{DVec3, dvec3};
use operandi_core::evaluate::Purpose;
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

fn go_to(e: &mut Editor, frame: i64) {
    let t = e.scene.time.rate.tick_of(frame);
    e.set_current_time(t, false).unwrap();
}

fn add_box(e: &mut Editor, at: DVec3, size: f64) -> u64 {
    e.dispatch(Command::NewMesh).unwrap();
    let item = e.scene.active_mut().unwrap();
    item.name = "Burner".into();
    item.mesh = cube_geometry(DVec3::ZERO, DVec3::splat(size))
        .unwrap()
        .into();
    item.transform.translation = at;
    item.id
}

/// The only Smoke Domain's id.
fn domain(e: &Editor) -> u64 {
    e.scene.smoke_domains().next().unwrap().id
}

/// A small box source of `kind` at y = 0.3 in a coarse 1 × 1.5 × 1 m
/// domain, simulated to frame 10.
fn simulated(kind: &str) -> (Editor, u64, u64) {
    let mut e = Editor::default();
    let source = add_box(&mut e, dvec3(0., 0.3, 0.), 0.3);
    ok(
        &mut e,
        &format!("operandi.physics.smoke.source item:{source} type:{kind}"),
    );
    let d = domain(&e);
    ok(
        &mut e,
        &format!("operandi.physics.smoke.set item:{d} attr:voxelSize value:0.1"),
    );
    ok(
        &mut e,
        &format!("operandi.physics.smoke.set item:{d} attr:size value:[1,1.5,1]"),
    );
    ok(&mut e, "operandi.physics.simulate frame:10");
    (e, d, source)
}

#[test]
fn add_domain_is_a_volume_and_one_undo_step() {
    let mut e = Editor::default();
    ok(&mut e, "operandi.physics.smoke.add position:[1,0,2]");
    let d = domain(&e);
    let item = e.scene.item(d).unwrap();
    assert!(item.volume.is_some(), "a VDB Volume item");
    assert_eq!(item.transform.translation, dvec3(1., 0., 2.));
    assert_eq!(
        e.scene.dynamics_solvers().count(),
        1,
        "a solver came with it"
    );
    assert_eq!(e.scene.selection.item, Some(d));
    e.dispatch(Command::Undo).unwrap();
    assert_eq!(e.scene.smoke_domains().count(), 0);
    assert_eq!(e.scene.dynamics_solvers().count(), 0);
}

#[test]
fn sources_and_settings_change_in_one_undo_step_each() {
    let mut e = Editor::default();
    let source = add_box(&mut e, dvec3(0., 1., 0.), 0.2);
    ok(
        &mut e,
        &format!("operandi.physics.smoke.source item:{source}"),
    );
    assert_eq!(e.scene.smoke_domains().count(), 1, "a domain came with it");
    let s = e
        .scene
        .item(source)
        .unwrap()
        .smoke_source()
        .unwrap()
        .clone();
    assert_eq!((s.density, s.fuel), (1.0, 0.0), "smoke, no fuel");
    ok(
        &mut e,
        &format!("operandi.physics.smoke.sourceSet item:{source} attr:velocity value:[0,2,0]"),
    );
    ok(
        &mut e,
        &format!("operandi.physics.smoke.source item:{source} type:fire"),
    );
    let s = e.scene.item(source).unwrap().smoke_source().unwrap();
    assert!(s.fuel > 0.0, "fire has fuel");
    assert_eq!(s.velocity, dvec3(0., 2., 0.), "kept");
    e.dispatch(Command::Undo).unwrap();
    assert_eq!(
        e.scene.item(source).unwrap().smoke_source().unwrap().fuel,
        0.0
    );

    let d = domain(&e);
    ok(
        &mut e,
        &format!("operandi.physics.smoke.set item:{d} attr:swirl value:1.5"),
    );
    assert_eq!(e.scene.item(d).unwrap().smoke_domain().unwrap().swirl, 1.5);
    ok(
        &mut e,
        &format!("operandi.physics.smoke.remove item:{source}"),
    );
    assert!(e.scene.item(source).unwrap().smoke_source().is_none());
    e.dispatch(Command::Undo).unwrap();
    assert!(e.scene.item(source).unwrap().smoke_source().is_some());
}

#[test]
fn bad_input_is_refused_and_changes_nothing() {
    let mut e = Editor::default();
    ok(&mut e, "operandi.physics.smoke.add");
    let d = domain(&e);
    let before = e.scene.item(d).unwrap().smoke_domain().cloned();
    let too_fine = err(
        &mut e,
        &format!("operandi.physics.smoke.set item:{d} attr:voxelSize value:0.005"),
    );
    assert!(too_fine.contains("256"), "{too_fine}");
    for bad in [
        "attr:size value:[1,0,1]",
        "attr:cooling value:-1",
        "attr:substeps value:0",
        "attr:maxSubsteps value:0",
        "attr:maxSubsteps value:65",
        "attr:cfl value:0.1",
        "attr:cfl value:17",
        "attr:nonsense value:1",
    ] {
        err(
            &mut e,
            &format!("operandi.physics.smoke.set item:{d} {bad}"),
        );
    }
    assert_eq!(e.scene.item(d).unwrap().smoke_domain().cloned(), before);
    assert!(
        err(&mut e, "operandi.physics.smoke.source").contains("Select"),
        "the domain itself is no source"
    );
    let b = add_box(&mut e, DVec3::ZERO, 0.2);
    assert!(
        err(
            &mut e,
            &format!("operandi.physics.smoke.source item:{b} type:lava")
        )
        .contains("Unknown")
    );
    assert!(err(&mut e, "operandi.physics.smoke.export folder:/tmp/x").contains("Simulate"));
}

#[test]
fn smoke_rises_and_shows_through_the_domains_volume() {
    let (mut e, d, _) = simulated("smoke");
    go_to(&mut e, 0);
    assert!(
        e.scene.smoke_files.get(d).is_none(),
        "nothing before the start"
    );
    go_to(&mut e, 10);
    let file = e
        .scene
        .smoke_files
        .get(d)
        .expect("frame 10 is written")
        .clone();
    assert!(file.exists());
    let shown = e.evaluated(Purpose::Final);
    let volume = shown.item(d).unwrap().volume.as_deref().unwrap();
    assert_eq!(std::path::Path::new(&volume.file), file.as_path());
    // In the item's space: the domain's floor is at its origin.
    let [lo, hi] = volume_bricks::file_bounds(&file, "").unwrap();
    assert!(lo.y >= -1.0e-6 && hi.y <= 1.5 + 1.0e-6, "{lo} {hi}");
    assert!(hi.y > 0.45, "it rose above the source: {hi}");
    let grids = volume_bricks::grid_names(&file).unwrap();
    assert!(grids.contains_key("density") && grids.contains_key("temperature"));
    assert!(
        e.scene
            .item(d)
            .unwrap()
            .volume
            .as_deref()
            .unwrap()
            .file
            .is_empty(),
        "the document keeps no file"
    );
}

#[test]
fn warm_smoke_does_not_emit_as_fire_with_the_automatic_grid() {
    let (mut e, d, _) = simulated("smoke");
    go_to(&mut e, 10);
    let view = physics_smoke::with_smoke(&e.scene).unwrap();
    let volume = view.item(d).unwrap().volume.as_deref().unwrap();
    assert_eq!(volume.temperature_grid, "flame");
    let opts = volume_bricks::LoadOptions::of(&volume.source_key());
    let bricks = volume_bricks::load(std::path::Path::new(&volume.file), &opts).unwrap();
    assert!(bricks.bricks > 0);
    assert!(
        bricks.atlas.iter().all(|voxel| voxel[1] == 0),
        "no fuel is burning"
    );

    let authored = e.scene.item(d).unwrap().volume.as_deref().unwrap();
    assert!(
        authored.temperature_grid.is_empty(),
        "the setting is still automatic"
    );
    ok(
        &mut e,
        &format!("item.channel item:{d} name:vdbTemperatureGrid value:temperature"),
    );
    let view = physics_smoke::with_smoke(&e.scene).unwrap();
    let override_volume = view.item(d).unwrap().volume.as_deref().unwrap();
    assert_eq!(override_volume.temperature_grid, "temperature");
    let opts = volume_bricks::LoadOptions::of(&override_volume.source_key());
    let bricks = volume_bricks::load(std::path::Path::new(&override_volume.file), &opts).unwrap();
    assert!(
        bricks.atlas.iter().any(|voxel| voxel[1] != 0),
        "warm gas can still emit if chosen explicitly"
    );
}

#[test]
fn fire_burns_and_exports_a_sequence() {
    let (mut e, d, _) = simulated("fire");
    let dir = std::env::temp_dir().join(format!("operandi-smoke-export-{}", std::process::id()));
    ok(
        &mut e,
        &format!(
            "operandi.physics.smoke.export item:{d} folder:{}",
            dir.display()
        ),
    );
    let folder = dir.join("Smoke Domain");
    let files: Vec<_> = std::fs::read_dir(&folder).unwrap().collect();
    assert_eq!(files.len(), 10, "frames 1 to 10");
    let last = folder.join("Smoke Domain.0010.vdb");
    let grids = volume_bricks::grid_names(&last).unwrap();
    assert!(grids.contains_key("flame"), "{grids:?}");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn smoke_saves_and_reopens() {
    let (mut e, d, source) = simulated("fire");
    // A new domain's capped steps need a newer file.
    let bytes = persistence::encode(&e.scene).unwrap();
    let mut doc: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(doc["version"], 157);
    let new = e.scene.item(d).unwrap().smoke_domain().unwrap().clone();
    assert_eq!((new.cfl, new.max_substeps), (4.0, 4));
    let back = persistence::decode(&bytes).unwrap();
    assert_eq!(back.item(d).unwrap().smoke_domain(), Some(&new));
    doc["version"] = 156.into();
    let older = serde_json::to_vec(&doc).unwrap();
    assert!(persistence::decode(&older).unwrap_err().contains("157"));
    for old in ["cfl value:2", "maxSubsteps value:64"] {
        ok(
            &mut e,
            &format!("operandi.physics.smoke.set item:{d} attr:{old}"),
        );
    }
    // A growing domain needs a newer file; one that holds its smoke doesn't.
    let bytes = persistence::encode(&e.scene).unwrap();
    let mut doc: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(doc["version"], 155);
    let back = persistence::decode(&bytes).unwrap();
    assert!(back.item(d).unwrap().smoke_domain().unwrap().grow);
    doc["version"] = 154.into();
    let older = serde_json::to_vec(&doc).unwrap();
    assert!(persistence::decode(&older).unwrap_err().contains("155"));
    ok(
        &mut e,
        &format!("operandi.physics.smoke.set item:{d} attr:grow value:off"),
    );
    let bytes = persistence::encode(&e.scene).unwrap();
    let doc: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(doc["version"], 107);
    let back = persistence::decode(&bytes).unwrap();
    assert_eq!(
        back.item(d).unwrap().smoke_domain(),
        e.scene.item(d).unwrap().smoke_domain()
    );
    assert_eq!(
        back.item(source).unwrap().smoke_source(),
        e.scene.item(source).unwrap().smoke_source()
    );
}

#[test]
fn the_worker_writes_the_frames_and_play_knows_what_is_ready() {
    let mut e = Editor::default();
    let source = add_box(&mut e, dvec3(0., 0.3, 0.), 0.3);
    ok(
        &mut e,
        &format!("operandi.physics.smoke.source item:{source}"),
    );
    let d = domain(&e);
    ok(
        &mut e,
        &format!("operandi.physics.smoke.set item:{d} attr:voxelSize value:0.1"),
    );
    e.physics_sync();
    assert!(e.physics_ready_at(0), "the start frame needs nothing");
    assert!(!e.physics_ready_at(4), "not simulated yet: play waits");
    let job = e.physics_job(Some(4)).unwrap();
    job.run(&std::sync::atomic::AtomicBool::new(false), |_| {})
        .unwrap();
    assert!(e.physics_ready_at(4));
    assert!(!e.physics_ready_at(5));
    // Written by the worker, before any frame is shown.
    assert!(e.scene.smoke_files.get(d).is_none());
    go_to(&mut e, 4);
    let file = e.scene.smoke_files.get(d).expect("frame 4").clone();
    assert!(file.exists());
}

#[test]
fn smoke_rises_out_of_a_growing_domain_and_stays_in_a_held_one() {
    let top = |grow: &str| {
        let (mut e, d, _) = simulated("smoke");
        for set in [
            "size value:[1,0.6,1]".to_string(),
            format!("grow value:{grow}"),
        ] {
            ok(
                &mut e,
                &format!("operandi.physics.smoke.set item:{d} attr:{set}"),
            );
        }
        ok(&mut e, "operandi.physics.simulate frame:20");
        go_to(&mut e, 20);
        let file = e.scene.smoke_files.get(d).expect("frame 20").clone();
        volume_bricks::file_bounds(&file, "").unwrap()[1].y
    };
    assert!(top("off") <= 0.6 + 1.0e-6);
    assert!(top("on") > 0.8, "{}", top("on"));
}

#[test]
fn scaling_the_domain_grows_its_box_and_keeps_the_smoke_unstretched() {
    let mut e = Editor::default();
    let source = add_box(&mut e, dvec3(0., 0.3, 0.), 0.3);
    ok(
        &mut e,
        &format!("operandi.physics.smoke.source item:{source}"),
    );
    let d = domain(&e);
    ok(
        &mut e,
        &format!("operandi.physics.smoke.set item:{d} attr:voxelSize value:0.1"),
    );
    ok(
        &mut e,
        &format!("operandi.physics.smoke.set item:{d} attr:size value:[1,0.5,1]"),
    );
    ok(
        &mut e,
        &format!("operandi.physics.smoke.set item:{d} attr:grow value:off"),
    );
    e.scene.item_mut(d).unwrap().transform.scale = DVec3::new(2., 4., 2.);
    ok(&mut e, "operandi.physics.simulate frame:12");
    go_to(&mut e, 12);
    let file = e.scene.smoke_files.get(d).expect("frame 12").clone();
    let [_, hi] = volume_bricks::file_bounds(&file, "").unwrap();
    assert!(hi.y > 0.5 + 1.0e-3, "it rose past the unscaled box: {hi}");
    assert!(hi.y <= 2.0 + 1.0e-6, "within Size × scale: {hi}");
    let shown = e.evaluated(Purpose::Final);
    let item = shown.item(d).unwrap();
    assert_eq!(
        item.transform.scale,
        DVec3::ONE,
        "the smoke isn't stretched"
    );
    assert_eq!(
        item.volume.as_deref().unwrap().bounds,
        Some([dvec3(-1., 0., -1.), dvec3(1., 2., 1.)])
    );
}

/// Substeps and Max Substeps keep each other in order: the fewest steps
/// are never more than the most. Each change is one undo step, and an
/// old domain reads with the steps it was saved with.
#[test]
fn the_fewest_steps_stay_under_the_most() {
    let mut e = Editor::default();
    ok(&mut e, "operandi.physics.smoke.add");
    let d = domain(&e);
    let steps = |e: &Editor| {
        let s = e.scene.item(d).unwrap().smoke_domain().unwrap();
        (s.substeps, s.max_substeps)
    };
    let set = |attr: &str| format!("operandi.physics.smoke.set item:{d} attr:{attr}");
    assert_eq!(steps(&e).1, 4);
    ok(&mut e, &set("substeps value:6"));
    assert_eq!(steps(&e), (6, 6), "the most went up with the fewest");
    ok(&mut e, &set("maxSubsteps value:3"));
    assert_eq!(steps(&e), (3, 3), "the fewest came down with the most");
    e.dispatch(Command::Undo).unwrap();
    assert_eq!(steps(&e), (6, 6));
    let answer = command_line::run_line(&mut e, "operandi.physics.query")
        .expect("headless")
        .expect("answers")
        .expect("json");
    let doc: Value = serde_json::from_str(&answer).unwrap();
    let listed = &doc["smokeDomains"][0];
    assert_eq!(
        (listed["cfl"].as_f64(), listed["maxSubsteps"].as_u64()),
        (Some(4.0), Some(6)),
        "{listed}"
    );

    // A domain as a build before the cap wrote it: no step settings but
    // Substeps.
    let mut old = serde_json::to_value(e.scene.item(d).unwrap().smoke_domain().unwrap()).unwrap();
    let fields = old.as_object_mut().unwrap();
    assert!(fields.remove("cfl").is_some() && fields.remove("maxSubsteps").is_some());
    let read: operandi_core::physics_smoke::SmokeDomain = serde_json::from_value(old).unwrap();
    assert_eq!((read.cfl, read.max_substeps), (2.0, 64));
}
