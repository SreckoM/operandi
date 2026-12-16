//! Opt-in comparison with the SDK and independent SaveTransformed results.
//! Original scenes, resaves, and measurements live outside the repository.
use super::super::{captured_tests::transformed, read_layout_2025};
use super::tests::{SDK_EPS, reopen};
use crate::animation::evaluate_at;
use crate::{Editor, Scene, evaluate::Purpose};
use glam::{DMat3, DVec3};
use serde::Deserialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};

#[derive(Deserialize)]
struct Sample {
    shot: String,
    fps: f64,
    frame: i64,
    seconds: f64,
    items: BTreeMap<String, serde_json::Value>,
    world_lwo: String,
    #[serde(rename = "morphAmount")]
    amount: Option<f64>,
    #[serde(rename = "namedChannel")]
    named_channel: Option<String>,
    #[serde(rename = "namedValue")]
    named_value: Option<f64>,
}

fn vector(value: &serde_json::Value, key: &str) -> DVec3 {
    let v: [f64; 3] = serde_json::from_value(value[key].clone()).unwrap();
    DVec3::from_array(v)
}

// Layout stops about 10 micrometres from the measured goal. The exact planar
// triangle therefore differs by up to 4e-5 radians at the middle joint.
// Keep FK, bind and the goal itself at the original SDK precision.
pub(super) const IK_POSITION_EPS: f64 = 1.5e-5;
const IK_ROTATION_EPS: f64 = 5e-5;
const IK_BASIS_EPS: f64 = 3e-5;
const IK_VERTEX_EPS: f64 = 4e-5;
// Exact reach for these nonsingular, reachable goal positions (double).
const REACH_EPS: f64 = 1e-10;

#[derive(Default, Debug)]
struct Errors {
    position: f64,
    rotation: f64,
    basis: f64,
    setup: f64,
    vertex: f64,
    goal: f64,
    residual: f64,
}

fn check_bound(a: DVec3, b: DVec3, worst: &mut f64, bound: f64) {
    let diff = (a - b).abs().max_element();
    assert!(diff < bound, "expected {b:?}, got {a:?}, diff {diff}");
    *worst = worst.max(diff);
}

fn check(a: DVec3, b: DVec3, worst: &mut f64) {
    check_bound(a, b, worst, SDK_EPS);
}

fn placement(
    scene: &Scene,
    ids: &BTreeMap<u32, u64>,
    sample: &Sample,
    errors: &mut Errors,
    ik: bool,
) {
    let mirror = DMat3::from_diagonal(DVec3::new(1., 1., -1.));
    if ik {
        let world = |id| scene.world_matrix(ids[&id]).unwrap().w_axis.truncate();
        let goal = world(0x10000001);
        check(
            mirror * goal,
            vector(&sample.items["Goal"], "W_POSITION"),
            &mut errors.goal,
        );
        let residual = world(0x40020000).distance(goal);
        assert!(residual < REACH_EPS, "tip-to-goal distance {residual}");
        errors.residual = errors.residual.max(residual);
    }
    for (name, layout) in [
        ("Upper", 0x40000000),
        ("Lower", 0x40010000),
        ("Tip", 0x40020000),
    ] {
        let record = &sample.items[name];
        assert_eq!(record["id"], format!("{layout:08X}"));
        let id = ids[&layout];
        let item = scene.item(id).unwrap();
        assert_eq!(item.name, name);
        let world = scene.world_matrix(id).unwrap();
        check_bound(
            mirror * world.w_axis.truncate(),
            vector(record, "W_POSITION"),
            &mut errors.position,
            if ik { IK_POSITION_EPS } else { SDK_EPS },
        );
        check(
            mirror * item.transform.translation,
            vector(record, "POSITION"),
            &mut errors.position,
        );
        let hpb = |p: DVec3| DVec3::new(-p.y, -p.x, p.z);
        check_bound(
            hpb(item.transform.rotation),
            vector(record, "ROTATION"),
            &mut errors.rotation,
            if ik { IK_ROTATION_EPS } else { SDK_EPS },
        );
        // SDK axes are rows. A child's Z offset follows column three.
        let m = mirror * DMat3::from_mat4(world) * mirror;
        for (axis, field) in ["W_RIGHT", "W_UP", "W_FORWARD"].into_iter().enumerate() {
            check_bound(
                m.row(axis),
                vector(record, field),
                &mut errors.basis,
                if ik { IK_BASIS_EPS } else { SDK_EPS },
            );
        }
        let local = crate::skin::setup_local(scene, id);
        check(
            mirror * local.w_axis.truncate(),
            vector(record, "rest_POSITION"),
            &mut errors.setup,
        );
        let rest = vector(record, "rest_ROTATION");
        let expected = DMat3::from_euler(glam::EulerRot::YXZ, rest.x, rest.y, rest.z);
        let got = mirror * DMat3::from_mat4(local) * mirror;
        for axis in 0..3 {
            check(got.col(axis), expected.col(axis), &mut errors.setup);
        }
    }
}

fn compare(folder: &Path, stem: &str) {
    let set = match stem {
        "06-edit" => "02",
        "07-amount" => "03",
        "08-smile" => "04",
        "09-smile" => "05",
        "10-blend" => "06",
        "11-order" => "07",
        "12-new" => "08",
        "13-target" | "14-goal" | "15-target" => "09",
        _ => "01",
    };
    let root = folder.join(format!("lead-{set}"));
    let sdk = folder.join(format!("sdk-{set}"));
    let filename = format!("{stem}.lws");
    let records = fs::read_to_string(sdk.join(format!("{stem}.jsonl"))).unwrap();
    let ik = matches!(stem, "01-ik" | "14-goal");
    let mut errors = Errors::default();
    let mut paths = vec![root.join("returns").join(&filename)];
    // The lead authored these two controls inside Layout.
    if !matches!(stem, "05-morph" | "08-smile") {
        paths.push(root.join(&filename));
    }
    for path in paths {
        let raw = fs::read(path).unwrap();
        let shot = read_layout_2025(&raw, &root.join(&filename)).unwrap();
        let body = shot.items[&0x10000000];
        if stem == "13-target" {
            assert_eq!(shot.scene.animation.rig.pieces[0].kind, "direction");
        }
        if stem == "15-target" {
            assert!(shot.scene.animation.rig.pieces.is_empty());
            assert!(shot.notes.iter().any(|s| s.contains("keyed motion only")));
        }
        let mut seen = BTreeSet::new();
        for line in records.lines() {
            let sample: Sample = serde_json::from_str(line).unwrap();
            assert_eq!(sample.shot, filename);
            assert_eq!(sample.fps, 24.);
            assert_eq!(sample.seconds, sample.frame as f64 / sample.fps);
            assert!(seen.insert(sample.frame));
            let object = format!("{stem}-{:02}-world.lwo", sample.frame);
            assert!(sample.world_lwo.ends_with(&object));
            let points = transformed(&sdk.join(object));
            for source in [&shot.scene, &reopen(&shot.scene)] {
                let time = source.time.rate.tick_of(sample.frame);
                let editor = Editor {
                    scene: evaluate_at(source, time).into_owned(),
                    ..Editor::default()
                };
                if ik {
                    let solver = editor
                        .scene
                        .animation
                        .rig
                        .pieces
                        .first()
                        .unwrap_or_else(|| panic!("{:?}", shot.notes));
                    assert_eq!(solver.kind, crate::ik::TWO_BONE);
                    assert_eq!(solver.targets, [shot.items[&0x10000001]]);
                    for layout in [0x40000000, 0x40010000, 0x40020000] {
                        let item = editor.scene.item(shot.items[&layout]).unwrap();
                        assert_eq!(item.transform.rotation, DVec3::ZERO);
                    }
                }
                let named = matches!(stem, "08-smile" | "09-smile" | "10-blend" | "11-order");
                if named || matches!(stem, "05-morph" | "06-edit" | "07-amount" | "12-new") {
                    let stack = editor
                        .scene
                        .item(body)
                        .unwrap()
                        .mesh_stack
                        .as_ref()
                        .unwrap();
                    let row = usize::from(matches!(stem, "10-blend" | "11-order"));
                    if row == 1 {
                        assert_eq!(stack.ops[0].kind.type_id(), crate::skin::SKIN_OP);
                    }
                    let value = stack.ops[row].kind.values()["strength"].as_f64().unwrap();
                    let expected = if named {
                        assert_eq!(sample.named_channel.as_deref(), Some("MorphGroup/Smile"));
                        assert_eq!(sample.amount, Some(0.));
                        assert_eq!(stack.ops[row].kind.values()["mapName"], "Smile");
                        sample.named_value.unwrap()
                    } else {
                        sample.amount.unwrap()
                    };
                    assert!((value - expected).abs() < SDK_EPS);
                }
                let evaluated = editor.evaluated(Purpose::Final);
                placement(&evaluated, &shot.items, &sample, &mut errors, ik);
                let world = evaluated.world_matrix(body).unwrap();
                let actual = &evaluated.item(body).unwrap().mesh.vertices;
                assert_eq!(actual.len(), points.len());
                for (p, v) in points.iter().zip(actual.iter()) {
                    let local = world.transform_point3(*v);
                    check_bound(
                        DVec3::new(local.x, local.y, -local.z),
                        *p,
                        &mut errors.vertex,
                        if ik { IK_VERTEX_EPS } else { SDK_EPS },
                    );
                }
            }
        }
        assert_eq!(seen, BTreeSet::from([0, 3, 6, 12, 18, 24]));
    }
    eprintln!("{stem} {errors:?}");
}

#[test]
#[ignore = "Set OPERANDI_LWS_FK to the folder with lead-01 and sdk-01"]
fn measured_fk_binding_and_skin() {
    let dir = std::path::PathBuf::from(std::env::var_os("OPERANDI_LWS_FK").unwrap());
    for stem in ["02-fk", "03-bind", "04-single", "01-ik", "05-morph"] {
        compare(&dir, stem);
    }
}

#[test]
#[ignore = "Set OPERANDI_LWS_FK to the private lead-02 source, SDK observations and return"]
fn measured_selected_rig_edits_after_layout_return() {
    let dir = std::path::PathBuf::from(std::env::var_os("OPERANDI_LWS_FK").unwrap());
    compare(&dir, "06-edit");
}

#[test]
#[ignore = "Set OPERANDI_LWS_FK to a private root containing lead-01"]
fn selective_object_map_send_reopens_with_same_rig_and_editable_morph() {
    let original =
        std::path::PathBuf::from(std::env::var_os("OPERANDI_LWS_FK").unwrap()).join("lead-01");
    let temp = tempfile::tempdir().unwrap();
    let folder = temp.path();
    let path = folder.join("Rig.lws");
    fs::copy(original.join("returns/02-fk.lws"), &path).unwrap();
    let object = folder.join("Wired.lwo");
    for file in ["Wired.lwo", "MorphTarget.lwo"] {
        fs::copy(original.join(file), folder.join(file)).unwrap();
    }
    let prior = fs::read(&path).unwrap();
    let previous_object = fs::read(&object).unwrap();
    let before = read_layout_2025(&prior, &path).unwrap();
    let mut e = Editor::default();
    e.lwo_link("import", &object, Some(&path), "weights,morphs", false)
        .unwrap();
    let id = e
        .scene
        .items
        .iter()
        .find(|i| i.mesh.attributes.point_weights.contains_key("Weight"))
        .unwrap()
        .id;
    e.scene.select_item(Some(id));
    e.scene = reopen(&e.scene);
    let attrs = &mut e.scene.item_mut(id).unwrap().mesh.attributes;
    attrs
        .point_weights
        .get_mut("Weight")
        .unwrap()
        .insert(1, 0.25);
    attrs
        .relative_morphs
        .get_mut("Smile")
        .unwrap()
        .insert(0, -0.625 * DVec3::Z);
    let send = |e: &mut Editor, channel: &str| {
        e.lwo_link("send", Path::new(""), None, channel, false)
            .unwrap()
    };
    let mut seen = BTreeSet::from([path.clone()]);
    for (request, smile) in [("weights", 1.), ("morphs", 0.625)] {
        let message = send(&mut e, request);
        assert!(message.contains(&format!("Sent {request}")), "{message}");
        e.scene = reopen(&e.scene);
        assert!(send(&mut e, request).contains("No changes"));
        let files: Vec<_> = fs::read_dir(folder)
            .unwrap()
            .map(|d| d.unwrap().path())
            .filter(|p| p.extension().is_some_and(|e| e == "lws") && !seen.contains(p))
            .collect();
        assert_eq!(files.len(), 1);
        let current = &files[0];
        seen.insert(current.clone());
        let raw = fs::read(current).unwrap();
        let shot = read_layout_2025(&raw, current).unwrap();
        assert_eq!(shot.items, before.items);
        let scene = reopen(&shot.scene);
        assert_eq!(scene.animation.channels, before.scene.animation.channels);
        let body = shot.items[&0x10000000];
        let owner = scene.item(body).unwrap();
        let attrs = &owner.mesh.attributes;
        assert_eq!(attrs.point_weights["Weight"][&1], 0.25);
        assert_eq!(attrs.point_weights["Weight"][&2], 0.5);
        assert_eq!(attrs.relative_morphs["Smile"][&0], -DVec3::Z * smile);
        assert_eq!(
            attrs.relative_morphs["Layout target 10000002"][&0],
            -DVec3::Z
        );
        assert_eq!(
            owner.mesh_stack,
            before.scene.item(body).unwrap().mesh_stack
        );
        // SaveSceneCopy can reset CurrentFrame to zero, a bind frame. Use
        // the measured bend at frame 12 and independent SDK matrices.
        let posed = Editor {
            scene: evaluate_at(&scene, scene.time.rate.tick_of(12)).into_owned(),
            ..Editor::default()
        };
        let shown = posed.evaluated(Purpose::Final);
        let log =
            fs::read_to_string(original.with_file_name("sdk-01").join("02-fk.jsonl")).unwrap();
        let sample = log
            .lines()
            .map(|line| serde_json::from_str::<Sample>(line).unwrap())
            .find(|s| s.frame == 12)
            .unwrap();
        let placed = |name: &str, rest_z: f64| {
            let record = &sample.items[name];
            let axes = ["W_RIGHT", "W_UP", "W_FORWARD"].map(|key| vector(record, key));
            let m = DMat3::from_cols_array_2d(&axes.map(|p| p.to_array())).transpose();
            vector(record, "W_POSITION") + m * DVec3::new(0., 1., -rest_z)
        };
        let expected = 0.5 * (placed("Upper", 0.) + placed("Lower", 0.5));
        let p = shown.item(body).unwrap().mesh.vertices[1];
        check(DVec3::new(p.x, p.y, -p.z), expected, &mut 0.);
        assert_eq!(fs::read(&path).unwrap(), prior);
        assert_eq!(fs::read(&object).unwrap(), previous_object);
    }
}

#[test]
#[ignore = "Set OPERANDI_LWS_FK to the private lead-03 source, SDK observations and return"]
fn measured_morph_key_edit_after_layout_return() {
    let dir = std::path::PathBuf::from(std::env::var_os("OPERANDI_LWS_FK").unwrap());
    compare(&dir, "07-amount");
}

#[test]
#[ignore = "Set OPERANDI_LWS_FK to the root with the private Morph Mixer recording"]
fn measured_named_morph_after_layout_authoring() {
    let dir = std::path::PathBuf::from(std::env::var_os("OPERANDI_LWS_FK").unwrap());
    compare(&dir, "08-smile");
    compare(&dir, "09-smile");
}

#[test]
#[ignore = "Set OPERANDI_LWS_FK to the root with the two combined controls"]
fn measured_named_morph_after_skin_order_and_reopen() {
    let dir = std::path::PathBuf::from(std::env::var_os("OPERANDI_LWS_FK").unwrap());
    for stem in ["10-blend", "11-order"] {
        compare(&dir, stem);
    }
}

#[test]
#[ignore = "Set OPERANDI_LWS_FK to the root with the private 12-new return and SDK samples"]
fn measured_created_amount_after_layout_return() {
    let dir = std::path::PathBuf::from(std::env::var_os("OPERANDI_LWS_FK").unwrap());
    compare(&dir, "12-new");
}
#[test]
#[ignore = "Set OPERANDI_LWS_CONTROLS to the folder with lead-09 and sdk-09"]
fn measured_goal_edit_and_target_controller_codes() {
    let dir = std::path::PathBuf::from(std::env::var_os("OPERANDI_LWS_CONTROLS").unwrap());
    for stem in ["13-target", "14-goal", "15-target"] {
        compare(&dir, stem);
    }
}

fn baked_control(stem: &str, sdk: &Path, scene: &Scene, ids: &BTreeMap<u32, u64>, ik: bool) {
    let mut seen = BTreeSet::new();
    let mut errors = Errors::default();
    let log = fs::read_to_string(sdk.join(format!("{stem}.jsonl"))).unwrap();
    let back = reopen(scene);
    for line in log.lines() {
        let sample: Sample = serde_json::from_str(line).unwrap();
        assert_eq!(sample.shot, format!("{stem}.lws"));
        assert!(seen.insert(sample.frame));
        let points = transformed(&sdk.join(format!("{stem}-{:02}-world.lwo", sample.frame)));
        for source in [scene, &back] {
            let time = source.time.rate.tick_of(sample.frame);
            let editor = Editor {
                scene: evaluate_at(source, time).into_owned(),
                ..Editor::default()
            };
            let shown = editor.evaluated(Purpose::Final);
            placement(&shown, ids, &sample, &mut errors, ik);
            let body = ids[&0x10000000];
            let world = shown.world_matrix(body).unwrap();
            let vertices = &shown.item(body).unwrap().mesh.vertices;
            assert_eq!(vertices.len(), points.len());
            for (&vertex, &expected) in vertices.iter().zip(&points) {
                let p = world.transform_point3(vertex);
                check_bound(
                    DVec3::new(p.x, p.y, -p.z),
                    expected,
                    &mut errors.vertex,
                    if ik { IK_VERTEX_EPS } else { SDK_EPS },
                );
            }
        }
    }
    assert_eq!(seen, BTreeSet::from([0, 3, 6, 12, 18, 24]));
    eprintln!("baked {stem} {errors:?}");
}

#[test]
#[ignore = "Set OPERANDI_LWS_SAMPLED to the exact generated lead-10 capture LWS"]
fn sampled_layout_pair_survives_import_undo_and_reopen() {
    let path = std::path::PathBuf::from(std::env::var_os("OPERANDI_LWS_SAMPLED").unwrap());
    let samples = path.with_extension("json");
    let sdk = path.parent().unwrap().with_file_name("sdk-10");
    let bytes = fs::read(&path).unwrap();
    let data = fs::read(&samples).unwrap();
    let source = read_layout_2025(&bytes, &path).unwrap();
    assert!(source.notes.iter().any(|n| n.contains("keyed motion only")));
    assert!(source.scene.animation.rig.pieces.is_empty());
    let mut editor = Editor::default();
    editor
        .scene
        .add_group_locator_named(Some("Prior item".into()))
        .unwrap();
    let mut before = editor.scene.clone();
    let message = editor
        .lwo_link("sampledRig", &samples, Some(&path), "geometry", false)
        .unwrap();
    assert!(
        message.contains("baked 3 joints on frames 0 through 24"),
        "{message}"
    );
    assert!(!message.contains("keyed motion only"));
    let after = editor.scene.clone();
    assert!(after.animation.rig.pieces.is_empty());
    let mut ids = BTreeMap::new();
    for (name, layout) in [
        ("Upper", 0x40000000),
        ("Lower", 0x40010000),
        ("Tip", 0x40020000),
    ] {
        let joint = after
            .items
            .iter()
            .find(|item| item.name == name && item.is_joint())
            .unwrap();
        ids.insert(layout, joint.id);
        for name in crate::animation::TRANSFORM_CHANNELS {
            let key = crate::animation::ChannelKey::new(joint.id, name);
            assert_eq!(after.animation.channels[&key].curve.keys.len(), 25);
        }
    }
    let body = after.items.iter().find(|i| i.mesh_stack.is_some()).unwrap();
    ids.insert(0x10000000, body.id);
    baked_control("16-tilt", &sdk, &after, &ids, false);
    before.time.current = after.time.current;
    editor.dispatch(crate::Command::Undo).unwrap();
    assert_eq!(editor.scene, before);
    editor.dispatch(crate::Command::Redo).unwrap();
    assert_eq!(editor.scene, after);
    assert!(fs::read(path).unwrap() == bytes && fs::read(samples).unwrap() == data);
}

#[test]
#[ignore = "Set OPERANDI_LWS_FK and OPERANDI_LWS_CONTROLS to the generated capture folders"]
fn baking_reconstructed_controls_agrees_with_independent_transformed_points() {
    for (root, set, stem) in [
        ("OPERANDI_LWS_FK", "01", "01-ik"),
        ("OPERANDI_LWS_CONTROLS", "09", "13-target"),
        ("OPERANDI_LWS_CONTROLS", "09", "14-goal"),
    ] {
        let folder = std::path::PathBuf::from(std::env::var_os(root).unwrap());
        let path = folder.join(format!("lead-{set}/{stem}.lws"));
        let raw = fs::read(&path).unwrap();
        let shot = read_layout_2025(&raw, &path).unwrap();
        let ik = stem != "13-target";
        let id = shot.items[&if ik { 0x40010000 } else { 0x40000000 }];
        let mut editor = Editor {
            scene: reopen(&shot.scene),
            ..Editor::default()
        };
        let command = format!("operandi.rig.bake items:{id} start:0 end:24");
        crate::command_line::run_line(&mut editor, &command)
            .unwrap()
            .unwrap();
        let solver = &editor.scene.animation.rig.pieces[0];
        if ik {
            assert_eq!(solver.num("blend"), 0.);
        } else {
            assert!(!solver.flag("enable"));
        }
        baked_control(
            stem,
            &folder.join(format!("sdk-{set}")),
            &editor.scene,
            &shot.items,
            ik,
        );
        assert!(fs::read(path).unwrap() == raw);
    }
}
