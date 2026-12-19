//! The finer material values of sand, snow, soil and slurry and their
//! presets (physics_continua_presets.rs): a preset only fills in numbers
//! that stay editable, a body without them simulates and saves as before,
//! and with them the file is version 116 and reopens the same. Names and
//! values are Operandi's own provisional ones (PHYS-Q20).
#![cfg(feature = "physics")]
use glam::{DVec3, dvec3};
use operandi_core::evaluate::Purpose;
use operandi_core::physics_continua::{CONTINUUM_PRESETS, ContinuumKind, ContinuumSettings};
use operandi_core::physics_smoke::{OLD_CFL, OLD_MAX_SUBSTEPS};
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

fn settings(e: &Editor, id: u64) -> ContinuumSettings {
    e.scene.item(id).unwrap().continuum().unwrap().clone()
}

/// A 0.4 m cube at y = 1 made `kind`, in a small domain.
fn body(kind: &str) -> (Editor, u64) {
    let mut e = Editor::default();
    e.dispatch(Command::NewMesh).unwrap();
    let item = e.scene.active_mut().unwrap();
    item.mesh = cube_geometry(DVec3::ZERO, DVec3::splat(0.4))
        .unwrap()
        .into();
    item.transform.translation = dvec3(0., 1., 0.);
    let id = item.id;
    ok(
        &mut e,
        &format!("operandi.physics.continuum.make item:{id} type:{kind}"),
    );
    ok(
        &mut e,
        &format!(
            "operandi.physics.continuum.set item:{id} attr:domain value:[-0.6,0,-0.6,0.6,1.4,0.6]"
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
            &format!("operandi.physics.continuum.set item:{id} attr:{old}"),
        );
    }
    (e, id)
}

/// The world-space points item `id` shows at `frame`, simulating to it.
fn points_at(e: &mut Editor, id: u64, frame: i64) -> Vec<DVec3> {
    ok(e, &format!("operandi.physics.simulate frame:{frame}"));
    let t = e.scene.time.rate.tick_of(frame);
    e.set_current_time(t, false).unwrap();
    let scene = e.evaluated(Purpose::Final);
    let world = scene.world_matrix(id).unwrap();
    (scene.item(id).unwrap().mesh.vertices.iter())
        .map(|p| world.transform_point3(*p))
        .collect()
}

fn version(e: &Editor) -> u64 {
    let bytes = persistence::encode(&e.scene).unwrap();
    let doc: Value = serde_json::from_slice(&bytes).unwrap();
    doc["version"].as_u64().unwrap()
}

#[test]
fn a_body_without_the_new_values_saves_as_before() {
    for kind in ["sand", "snow", "soil", "slurry", "liquid"] {
        let (e, id) = body(kind);
        let c = settings(&e, id);
        assert!(!c.has_fine_material_settings(), "{kind}");
        assert_eq!(version(&e), 106, "{kind}: no reason for a newer file");
        let text = serde_json::to_string(&c).unwrap();
        for name in [
            "poissonRatio",
            "criticalCompression",
            "criticalStretch",
            "hardening",
            "bulkModulus",
        ] {
            assert!(!text.contains(name), "{kind} wrote {name}: {text}");
        }
        // The solver gets the type's own numbers.
        let own = c.kind.own_values();
        let v = c.material_values();
        assert_eq!(
            (v.poisson_ratio, v.hardening, v.bulk_modulus),
            (own.poisson_ratio, own.hardening, own.bulk_modulus)
        );
    }
}

#[test]
fn an_old_material_body_reads_unchanged() {
    // A version-106 block as an earlier build wrote it.
    let old = r#"{"enabled":true,"kind":"snow","resolution":0.05,"domainMargin":1.0,
        "velocity":[0.0,0.0,0.0],"gravityScale":1.0,"collide":true,"friction":0.5,
        "frictionAngle":30.0,"cohesion":2000.0,"stiffness":0.0,"density":0.0,
        "viscosity":1.0,"flipRatio":0.95,"noSlip":false,"openTop":false}"#;
    let c: ContinuumSettings = serde_json::from_str(old).unwrap();
    // It keeps its box and its steps and leaves bodies alone: all came
    // later.
    let held = ContinuumSettings {
        grow: false,
        push_bodies: false,
        cfl: OLD_CFL,
        max_substeps: OLD_MAX_SUBSTEPS,
        ..ContinuumSettings::of(ContinuumKind::Snow)
    };
    assert_eq!(c, held);
    let v = c.material_values();
    assert_eq!(
        (v.youngs_modulus, v.density, v.critical_compression),
        (1.4e5, 400.0, 2.5e-2)
    );
}

#[test]
fn a_preset_fills_values_that_stay_editable() {
    let (mut e, id) = body("sand");
    ok(
        &mut e,
        "operandi.physics.continuum.set attr:preset value:wetSnow",
    );
    let c = settings(&e, id);
    assert_eq!(c.kind, ContinuumKind::Snow);
    assert_eq!(c.hardening, Some(5.0));
    assert_eq!(c.density, 500.0);
    assert_eq!(c.stiffness, 1.4e5);
    assert_eq!(c.bulk_modulus, None, "snow doesn't use it");
    assert_eq!(c.resolution, 0.05, "not a material value: kept");

    ok(
        &mut e,
        "operandi.physics.continuum.set attr:hardening value:7",
    );
    ok(
        &mut e,
        "operandi.physics.continuum.set attr:poissonRatio value:0.25",
    );
    let c = settings(&e, id);
    assert_eq!((c.hardening, c.poisson_ratio), (Some(7.0), Some(0.25)));
    assert_eq!(version(&e), 116);

    // Each step is one undo.
    e.dispatch(Command::Undo).unwrap();
    e.dispatch(Command::Undo).unwrap();
    assert_eq!(settings(&e, id).hardening, Some(5.0));
    e.dispatch(Command::Undo).unwrap();
    assert_eq!(settings(&e, id).kind, ContinuumKind::Sand);

    // own puts a value back to the type's.
    e.dispatch(Command::Redo).unwrap();
    ok(
        &mut e,
        "operandi.physics.continuum.set attr:hardening value:own",
    );
    assert_eq!(settings(&e, id).hardening, None);
    assert_eq!(settings(&e, id).material_values().hardening, 10.0);
}

#[test]
fn every_preset_applies_and_its_type_presets_are_the_types_own() {
    let (mut e, id) = body("sand");
    for p in CONTINUUM_PRESETS {
        ok(
            &mut e,
            &format!(
                "operandi.physics.continuum.set attr:preset value:{}",
                p.word
            ),
        );
        let c = settings(&e, id);
        assert_eq!(c.kind, p.kind, "{}", p.word);
        let v = c.material_values();
        assert_eq!(v.friction_angle, p.values.friction_angle, "{}", p.word);
        if p.kind != ContinuumKind::Liquid {
            assert_eq!(v.density, p.values.density, "{}", p.word);
        }
        // The resolved form matches the preset again (the tab shows its name).
        let mut again = c.clone();
        p.apply(&mut again);
        assert_eq!(again.resolved(), c.resolved(), "{}", p.word);
    }
    for kind in ContinuumKind::ALL {
        let first = CONTINUUM_PRESETS.iter().find(|p| p.kind == kind).unwrap();
        assert_eq!(first.values, kind.own_values(), "{kind:?}");
    }
    let refused = err(
        &mut e,
        "operandi.physics.continuum.set attr:preset value:jelly",
    );
    assert!(refused.contains("drySand"), "{refused}");
}

#[test]
fn out_of_range_values_are_refused() {
    let (mut e, id) = body("snow");
    let before = settings(&e, id);
    for (attr, value) in [
        ("poissonRatio", "0.5"),
        ("poissonRatio", "-0.1"),
        ("criticalCompression", "0"),
        ("criticalCompression", "1"),
        ("criticalStretch", "2"),
        ("hardening", "101"),
        ("bulkModulus", "0"),
    ] {
        let message = err(
            &mut e,
            &format!("operandi.physics.continuum.set attr:{attr} value:{value}"),
        );
        assert!(message.contains("between"), "{attr} {value}: {message}");
    }
    assert_eq!(settings(&e, id), before);
}

#[test]
fn the_values_reach_the_solver() {
    // Snow's own values change how it moves.
    let (mut reference, a) = body("snow");
    let reference_points = points_at(&mut reference, a, 18);
    for attr in [
        "poissonRatio value:0.4",
        "hardening value:2",
        "criticalCompression value:0.2",
        "criticalStretch value:0.05",
    ] {
        let (mut changed, b) = body("snow");
        ok(
            &mut changed,
            &format!("operandi.physics.continuum.set attr:{attr}"),
        );
        assert_ne!(points_at(&mut changed, b, 18), reference_points, "{attr}");
    }

    // A slurry that barely resists squeezing ends lower than the default.
    let (mut firm, a) = body("slurry");
    let (mut squashy, b) = body("slurry");
    ok(
        &mut squashy,
        "operandi.physics.continuum.set attr:bulkModulus value:2000",
    );
    let mean = |p: &[DVec3]| p.iter().map(|p| p.y).sum::<f64>() / p.len() as f64;
    let firm_points = points_at(&mut firm, a, 18);
    let squashy_points = points_at(&mut squashy, b, 18);
    assert!(
        mean(&squashy_points) < mean(&firm_points),
        "squashy {} firm {}",
        mean(&squashy_points),
        mean(&firm_points)
    );
}

#[test]
fn values_save_and_reopen() {
    let (mut e, id) = body("soil");
    ok(
        &mut e,
        "operandi.physics.continuum.set attr:preset value:clay",
    );
    ok(
        &mut e,
        "operandi.physics.continuum.set attr:poissonRatio value:0.4",
    );
    let bytes = persistence::encode(&e.scene).unwrap();
    let back = persistence::decode(&bytes).unwrap();
    assert_eq!(
        back.item(id).unwrap().continuum(),
        e.scene.item(id).unwrap().continuum()
    );
    let mut doc: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(doc["version"], 116);

    doc["version"] = 115.into();
    let older = serde_json::to_vec(&doc).unwrap();
    assert!(persistence::decode(&older).unwrap_err().contains("116"));
}

#[test]
fn query_lists_the_values_in_use() {
    let (mut e, _) = body("slurry");
    ok(
        &mut e,
        "operandi.physics.continuum.set attr:bulkModulus value:5e4",
    );
    let answer = command_line::run_line(&mut e, "operandi.physics.query")
        .expect("headless")
        .expect("answers")
        .expect("json");
    let doc: Value = serde_json::from_str(&answer).unwrap();
    let material = &doc["continua"][0]["material"];
    assert_eq!(material["bulkModulus"], 5e4);
    assert_eq!(material["density"], 1000.0);
}

#[test]
fn pushing_bodies_saves_undoes_and_needs_a_newer_file() {
    let (mut e, id) = body("sand");
    ok(
        &mut e,
        "operandi.physics.continuum.set attr:pushBodies value:on",
    );
    assert!(settings(&e, id).push_bodies);
    let bytes = persistence::encode(&e.scene).unwrap();
    let mut doc: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(doc["version"], 156);
    let back = persistence::decode(&bytes).unwrap();
    assert!(back.item(id).unwrap().continuum().unwrap().push_bodies);
    doc["version"] = 155.into();
    let older = serde_json::to_vec(&doc).unwrap();
    assert!(persistence::decode(&older).unwrap_err().contains("156"));
    e.dispatch(Command::Undo).unwrap();
    assert!(!settings(&e, id).push_bodies);
}

/// A liquid's CFL Number and Max Substeps: checked, one undo each, in
/// the query, and a file with them is version 157.
#[test]
fn a_liquids_steps_save_undo_and_need_a_newer_file() {
    let (mut e, id) = body("liquid");
    let c = settings(&e, id);
    assert_eq!((c.cfl, c.max_substeps), (OLD_CFL, OLD_MAX_SUBSTEPS));
    assert_eq!(version(&e), 106);
    let set = |attr: &str| format!("operandi.physics.continuum.set item:{id} attr:{attr}");
    assert!(err(&mut e, &set("cfl value:0.1")).contains("CFL Number"));
    assert!(err(&mut e, &set("cfl value:17")).contains("CFL Number"));
    assert!(err(&mut e, &set("maxSubsteps value:0")).contains("Max Substeps"));
    assert!(err(&mut e, &set("maxSubsteps value:65")).contains("Max Substeps"));
    ok(&mut e, &set("cfl value:4"));
    ok(&mut e, &set("maxSubsteps value:4"));
    let c = settings(&e, id);
    assert_eq!((c.cfl, c.max_substeps), (4.0, 4));
    let answer = command_line::run_line(&mut e, "operandi.physics.query")
        .expect("headless")
        .expect("answers")
        .expect("json");
    let doc: Value = serde_json::from_str(&answer).unwrap();
    let listed = &doc["continua"][0];
    assert_eq!(
        (listed["cfl"].as_f64(), listed["maxSubsteps"].as_u64()),
        (Some(4.0), Some(4))
    );

    let bytes = persistence::encode(&e.scene).unwrap();
    let mut doc: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(doc["version"], 157);
    let back = persistence::decode(&bytes).unwrap();
    assert_eq!(back.item(id).unwrap().continuum(), Some(&c));
    doc["version"] = 156.into();
    let older = serde_json::to_vec(&doc).unwrap();
    assert!(persistence::decode(&older).unwrap_err().contains("157"));

    e.dispatch(Command::Undo).unwrap();
    assert_eq!(settings(&e, id).max_substeps, OLD_MAX_SUBSTEPS);
    e.dispatch(Command::Undo).unwrap();
    assert_eq!(settings(&e, id).cfl, OLD_CFL);
    // A new liquid takes the faster steps; sand has no use for them and
    // needs no newer file.
    assert_eq!(
        {
            let c = ContinuumSettings::of(ContinuumKind::Liquid);
            (c.cfl, c.max_substeps)
        },
        (4.0, 4)
    );
    let (mut sand, grains) = body("sand");
    ok(
        &mut sand,
        &format!("operandi.physics.continuum.set item:{grains} attr:cfl value:4"),
    );
    assert_eq!(version(&sand), 106);
}

/// A liquid that pushes bodies is version 158. Builds from 156 on wrote
/// the setting for liquids without using it, so an older file is read
/// with it off instead of being refused.
#[test]
fn a_liquid_pushing_bodies_needs_a_newer_file_and_an_older_one_keeps_it_off() {
    let (mut e, id) = body("liquid");
    assert!(!settings(&e, id).push_bodies);
    ok(
        &mut e,
        &format!("operandi.physics.continuum.set item:{id} attr:pushBodies value:on"),
    );
    let bytes = persistence::encode(&e.scene).unwrap();
    let mut doc: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(doc["version"], 158);
    let back = persistence::decode(&bytes).unwrap();
    assert!(back.item(id).unwrap().continuum().unwrap().push_bodies);
    doc["version"] = 156.into();
    let older = serde_json::to_vec(&doc).unwrap();
    let back = persistence::decode(&older).unwrap();
    assert!(!back.item(id).unwrap().continuum().unwrap().push_bodies);
    e.dispatch(Command::Undo).unwrap();
    assert!(!settings(&e, id).push_bodies);
    assert_eq!(version(&e), 106);
}
