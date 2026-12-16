use super::*;
use crate::anim_curve::{Behavior, Key, Slope};
use crate::animation::{self, ChannelKey};
use crate::interchange::{self, ExportFormat};
use crate::time_tick::Tick;
use crate::{Command, Editor, Mesh};
use std::fs;

mod mixed;

fn shot(value: &str, z: &str, pivot: &str) -> Vec<u8> {
    let mut bytes = format!("LWSC\r\n8\r\nFramesPerSecond 24\r\nCurrentFrame 6\r\nAddNullObject 1000000F Goal\r\nObjectMotion\r\nNumChannels 2\r\nChannel 0\r\n{{ Envelope\r\n  1\r\n  Key   {value} 0 0 0 0 0 0 0 0\r\n  Behaviors 1 1\r\n}}\r\nChannel 2\r\n{{ Envelope\r\n  2\r\n  Key 1 0 3 0 0 0 0 0 0\r\n  Key {z} 0.5000 3 0 0 0 0 0 0\r\n  Behaviors 1 1\r\n}}\r\nPivotPosition   {pivot}  0 -0\r\nParentItem 10000022\r\n").into_bytes();
    bytes.extend(b"Plugin Original 1 Custom\r\n\xff\xfe\nAddNullObject 1000000F Fake\nPivotPosition 8 9 10\nEndPlugin\nAddNullObject 10000022 Parent\nAddBone 40000001\nParentItem 10000022\n{ Envelope\n  Key 3 0\n}\n");
    bytes
}

fn original() -> Vec<u8> {
    shot("3.0000", "5.0", "1")
}

fn fixture(raw: &[u8]) -> (tempfile::TempDir, PathBuf, PathBuf, Scene) {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("Original shot.lws");
    let target = dir.path().join("New motion.lws");
    fs::write(&source, raw).unwrap();
    let scene = interchange::import(&source).unwrap().scene;
    (dir, source, target, scene)
}

fn z_key(scene: &Scene) -> ChannelKey {
    ChannelKey::new(scene.items[0].id, "pos.Z")
}

#[test]
fn single_space_envelopes_warn_on_import_and_refuse_edited_scene_copies() {
    for end in ["\n", "\r\n"] {
        for shape in [0, 3] {
            let text = format!(
                "LWSC\n8\nAddNullObject 10000000 Probe\nObjectMotion\nNumChannels 1\nChannel 0\n{{ Envelope\n 1\n Key 2 0 {shape} 0 0 0 0 0 0\n Behaviors 1 1\n}}\n"
            );
            let raw = text.replace('\n', end);
            let (_dir, source, target, mut scene) = fixture(raw.as_bytes());
            let shot = super::read_layout_2025(raw.as_bytes(), &source).unwrap();
            assert!(shot.notes.iter().any(|n| n.contains("one-space")));
            assert_eq!(scene.items[0].transform.translation.x, 2.);
            scene.select_item(Some(scene.items[0].id));
            scene.items[0].transform.translation.x += 1.;
            let err = save_layout_copy(&scene, &source, &target).unwrap_err();
            assert!(err.contains("one-space"));
            assert_eq!(fs::read(&source).unwrap(), raw.as_bytes());
            assert!(!target.exists());
            interchange::export(&target, &scene, ExportFormat::Lws).unwrap();
            let output = fs::read(&target).unwrap();
            assert!(
                std::str::from_utf8(&output)
                    .unwrap()
                    .contains("{ Envelope\n  1\n  Key 3 ")
            );
            let copy = super::read_layout_2025(&output, &target).unwrap();
            assert!(!copy.notes.iter().any(|n| n.contains("one-space")));
        }
    }
}

#[test]
fn editor_scene_copy_after_rename_and_native_reopen_changes_only_requested_numbers() {
    let (_dir, source, target, mut scene) = fixture(&original());
    scene.items[0].name = "Renamed".into();
    let native = crate::persistence::encode(&scene).unwrap();
    let mut e = Editor {
        scene: crate::persistence::decode(&native).unwrap(),
        ..Editor::default()
    };
    assert_eq!(layout_item_id(&e.scene.items[0]), Some(0x1000000f));
    let goal = e.scene.items[0].id;
    e.scene.select_item(Some(goal));
    e.scene.items[0].transform.translation.x += 2.;
    e.scene
        .animation
        .rig
        .pivots
        .get_mut(&goal)
        .unwrap()
        .position
        .x += 1.;
    let key = z_key(&e.scene);
    e.scene.animation.channels.get_mut(&key).unwrap().curve.keys[1].value = -7.;
    animation::repose(&mut e.scene);
    // An unselected local change must stay local.
    e.scene.items[1].transform.translation.x += 20.;
    let before = e.scene.clone();
    let status = e
        .lwo_link("sceneCopy", &target, Some(&source), "geometry", false)
        .unwrap();
    assert!(status.contains("Motion channels changed 2. Pivot positions changed 1."));
    assert_eq!(e.scene, before);
    assert_eq!(fs::read(&source).unwrap(), original());
    assert_eq!(fs::read(&target).unwrap(), shot("6", "7", "2"));
    let returned = interchange::import(&target).unwrap().scene;
    assert_eq!(returned.items[0].transform, before.items[0].transform);
    assert_eq!(returned.items[1].transform.translation.x, 0.);
    assert_eq!(returned.item_pivot(goal).unwrap(), DVec3::new(6., 0., -4.));
}

#[test]
fn stale_shot_cancel_missing_selection_and_collision_leave_every_file_alone() {
    let (_dir, source, target, mut scene) = fixture(&original());
    let id = scene.items[0].id;
    scene.select_item(Some(id));
    assert_eq!(
        save_layout_copy(&scene, &source, &target).unwrap(),
        CopyReport::default()
    );
    assert!(!target.exists());
    scene.items[0].transform.translation.x += 1.;
    assert!(save_layout_copy(&scene, &source, Path::new("")).is_err());
    assert!(save_layout_copy(&scene, &source, &source).is_err());
    let elsewhere = tempfile::tempdir().unwrap();
    assert!(save_layout_copy(&scene, &source, &elsewhere.path().join("copy.lws")).is_err());
    scene.select_item(None);
    assert!(save_layout_copy(&scene, &source, &target).is_err());
    scene.select_item(Some(id));
    fs::write(&source, shot("4", "5.0", "1")).unwrap();
    assert!(save_layout_copy(&scene, &source, &target).is_err());
    assert!(!target.exists());
    fs::write(&source, original()).unwrap();
    fs::write(&target, b"prior revision").unwrap();
    assert!(save_layout_copy(&scene, &source, &target).is_err());
    assert_eq!(fs::read(&source).unwrap(), original());
    assert_eq!(fs::read(&target).unwrap(), b"prior revision");
}

#[test]
fn duplicate_items_changed_parent_and_pending_edits_cannot_claim_an_original() {
    let (_dir, source, target, scene) = fixture(&original());
    let mut e = Editor {
        scene: scene.clone(),
        ..Editor::default()
    };
    let goal = scene.items[0].id;
    e.scene.select_item(Some(goal));
    e.dispatch(Command::DuplicateItem).unwrap();
    let copy = e.scene.selection.item.unwrap();
    assert_ne!(copy, goal);
    assert_eq!(layout_item_id(e.scene.item(copy).unwrap()), None);
    assert!(save_layout_copy(&e.scene, &source, &target).is_err());
    e.scene = scene;
    e.scene.select_item(Some(goal));
    e.scene.items[0].transform.translation.z += 1.;
    assert!(save_layout_copy(&e.scene, &source, &target).is_err());
    animation::repose(&mut e.scene);
    e.scene.items[0].parent = None;
    assert!(save_layout_copy(&e.scene, &source, &target).is_err());
    assert!(!target.exists());
}

#[test]
fn a_changed_object_blocks_an_otherwise_valid_null_edit() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("object.lws");
    let target = dir.path().join("copy.lws");
    let file = dir.path().join("model.lwo");
    let mut obj = Scene::default();
    obj.new_mesh_named(Some("Body".into())).unwrap();
    obj.items[0].mesh = Mesh::box_mesh(DVec3::ZERO, DVec3::ONE, 1).unwrap().into();
    interchange::export(&file, &obj, ExportFormat::Lwo).unwrap();
    let mut raw = original();
    raw.extend(b"LoadObjectLayer 1 10000009 model.lwo\n");
    fs::write(&source, &raw).unwrap();
    let mut scene = interchange::import(&source).unwrap().scene;
    let id = scene.items[0].id;
    scene.select_item(Some(id));
    scene.items[0].transform.translation.x += 1.;
    obj.items[0].mesh.vertices[0].x += 1.;
    interchange::export(&file, &obj, ExportFormat::Lwo).unwrap();
    assert!(save_layout_copy(&scene, &source, &target).is_err());
    assert!(!target.exists());
    assert_eq!(fs::read(&source).unwrap(), raw);
}

#[test]
fn retiming_and_inserting_a_stepped_key_preserves_subframes_and_extrapolation() {
    let (_dir, source, target, mut scene) = fixture(&original());
    let key = z_key(&scene);
    scene.select_item(Some(key.item));
    let curve = &mut scene.animation.channels.get_mut(&key).unwrap().curve;
    let mut step = Key::new(Tick::from_seconds(0.125), -3.);
    step.slope_in = Slope::Stepped;
    step.slope_out = Slope::Linear;
    curve.put(step);
    curve.keys[2].time = Tick::from_seconds(0.625);
    curve.pre = Behavior::Oscillate;
    curve.post = Behavior::OffsetRepeat;
    animation::repose(&mut scene);
    let report = save_layout_copy(&scene, &source, &target).unwrap();
    assert_eq!(report.channels, 1);
    let after = interchange::import(&target).unwrap().scene;
    let curve = &after.animation.channels[&key].curve;
    assert_eq!(
        (curve.pre, curve.post),
        (Behavior::Oscillate, Behavior::OffsetRepeat)
    );
    assert_eq!(curve.keys.len(), 3);
    assert_eq!(curve.value_at(Tick::from_seconds(0.1)), -1.);
    assert_eq!(curve.value_at(Tick::from_seconds(0.125)), -3.);
    assert_eq!(curve.value_at(Tick::from_seconds(0.375)), -4.);
    assert_eq!(curve.keys[2].time, Tick::from_seconds(0.625));
    assert_eq!(fs::read(source).unwrap(), original());
}

#[test]
fn shift_tcb_values_without_regenerating_handles_or_retiming() {
    let text = "LWSC\n8\nAddNullObject 10000004 Goal\nObjectMotion\nNumChannels 1\nChannel 0\n{ Envelope\n  2\n  Key 1 0 0 0.2 0.3 0.4 0 1.4 0\n  Key 3 0.25 0 -0.1 0 0 2.5 0 0\n  Behaviors 1 1\n}\n";
    let (_dir, source, target, mut scene) = fixture(text.as_bytes());
    let id = scene.items[0].id;
    scene.select_item(Some(id));
    let key = ChannelKey::new(id, "pos.X");
    scene.animation.channels.get_mut(&key).unwrap().curve.keys[0].value += 2.;
    animation::repose(&mut scene);
    assert!(save_layout_copy(&scene, &source, &target).is_err());
    assert!(!target.exists());
    scene.animation.channels.get_mut(&key).unwrap().curve.keys[1].value += 2.;
    animation::repose(&mut scene);
    save_layout_copy(&scene, &source, &target).unwrap();
    let expected = text.replace("Key 3 ", "Key 5 ").replace("Key 1 ", "Key 3 ");
    assert_eq!(fs::read_to_string(target).unwrap(), expected);
    assert_eq!(fs::read_to_string(source).unwrap(), text);
}

fn full_motion() -> String {
    let mut text =
        String::from("LWSC\n8\nAddNullObject 10000011 Pivot\nObjectMotion\nNumChannels 9\n");
    for i in 0..9 {
        let v = if i < 6 { 0. } else { 1. };
        text.push_str(&format!(
            "Channel {i}\n{{ Envelope\n  1\n  Key {v} 0 0 0 0 0 0 0 0\n  Behaviors 1 1\n}}\n"
        ));
    }
    text.push_str("PivotPosition 1 0 2\nPivotRotation 0 0 0\nAddNullObject 10000002 Child\nParentItem 10000011\n");
    text
}

#[test]
fn static_rotated_native_pivot_keeps_child_world_matrix_and_original_pivot_row() {
    let text = full_motion();
    let (_dir, source, target, mut scene) = fixture(text.as_bytes());
    let id = scene.items[0].id;
    scene.select_item(Some(id));
    scene.animation.rig.pivots.get_mut(&id).unwrap().rotation = DVec3::new(0.2, -0.7, 0.1);
    scene.items[0].transform.rotation = DVec3::new(-0.3, 1.1, 0.6);
    scene.items[0].transform.scale = DVec3::splat(1.5);
    let report = save_layout_copy(&scene, &source, &target).unwrap();
    assert_eq!(report.folded, 1);
    let after = interchange::import(&target).unwrap().scene;
    // Independent multiplication paths introduce f64 roundoff.
    const EPS: f64 = 1e-10;
    for item in &scene.items {
        let expected = scene.world_matrix(item.id).unwrap();
        let actual = after.world_matrix(item.id).unwrap();
        assert!(actual.abs_diff_eq(expected, EPS));
        assert!(
            after
                .item_pivot(item.id)
                .unwrap()
                .abs_diff_eq(scene.item_pivot(item.id).unwrap(), EPS)
        );
    }
    assert!(
        fs::read_to_string(target)
            .unwrap()
            .contains("PivotPosition 1 0 2\nPivotRotation 0 0 0\n")
    );
    assert_eq!(fs::read_to_string(source).unwrap(), text);
}

#[test]
fn rotated_pivot_with_shear_or_animated_rotation_cannot_be_silently_flattened() {
    let text = full_motion();
    let (_dir, source, target, mut scene) = fixture(text.as_bytes());
    let id = scene.items[0].id;
    scene.select_item(Some(id));
    scene.animation.rig.pivots.get_mut(&id).unwrap().rotation.z = 0.4;
    scene.items[0].transform.scale.x = 2.;
    assert!(
        save_layout_copy(&scene, &source, &target)
            .unwrap_err()
            .contains("shear")
    );
    scene.items[0].transform.scale.x = 1.;
    let mut curve = crate::anim_curve::Curve::default();
    curve.set(Tick::ZERO, 0.);
    curve.set(Tick::from_seconds(1.), 1.);
    scene.animation.channels.insert(
        ChannelKey::new(id, "rot.X"),
        animation::AnimChannel { rest: 0., curve },
    );
    assert!(
        save_layout_copy(&scene, &source, &target)
            .unwrap_err()
            .contains("animated")
    );
    assert!(!target.exists());
}

#[test]
#[ignore = "Set OPERANDI_LWS_2025_RIG to the generated Layout 2025.0.5 rig scene"]
fn layout_2025_rig_in_memory_copy_preserves_all_but_five_values() {
    let path = PathBuf::from(std::env::var_os("OPERANDI_LWS_2025_RIG").unwrap());
    let source = fs::read(&path).unwrap();
    let shot = read_layout_2025(&source, &path).unwrap();
    let goal = shot.items[&0x10000001];
    let native = crate::persistence::encode(&shot.scene).unwrap();
    let mut changed = crate::persistence::decode(&native).unwrap();
    assert_eq!(
        layout_item_id(changed.item(goal).unwrap()),
        Some(0x10000001)
    );
    let key = ChannelKey::new(goal, "pos.X");
    for k in &mut changed.animation.channels.get_mut(&key).unwrap().curve.keys {
        k.value += 0.125;
    }
    animation::repose(&mut changed);
    let (bytes, report) = stage(&shot, &changed, &[goal]).unwrap();
    assert_eq!((report.items, report.channels, report.pivots), (1, 1, 0));
    let slot = &shot.slots[&0x10000001].envelopes[&0];
    let mut count = 0;
    let mut returned = bytes.split_inclusive(|b| *b == b'\n');
    for (i, line) in source.split_inclusive(|b| *b == b'\n').enumerate() {
        let actual = returned.next().unwrap();
        if actual != line {
            assert!(slot.contains(&i));
            let text = std::str::from_utf8(line).unwrap();
            let mut words = text.split_ascii_whitespace();
            assert_eq!(words.next(), Some("Key"));
            let token = words.next().unwrap();
            let shifted = token.parse::<f64>().unwrap() + 0.125;
            let expected = text.replacen(token, &shifted.to_string(), 1);
            assert_eq!(actual, expected.as_bytes());
            count += 1;
        }
    }
    assert_eq!(count, 5);
    assert!(returned.next().is_none());
    let copy = read_layout_2025(&bytes, &path).unwrap();
    assert_eq!(copy.items, shot.items);
    assert_eq!(copy.dependencies, shot.dependencies);
    assert_eq!(
        copy.scene.animation.channels[&key].curve,
        changed.animation.channels[&key].curve
    );
    // The Phase 0 SDK reports the frame 6 position to six decimal places.
    let x = copy.scene.item(goal).unwrap().transform.translation.x;
    assert!((x - (0.386219 + 0.125)).abs() < 1e-6);
    assert_eq!(fs::read(&path).unwrap(), source);
}

#[test]
fn edited_envelopes_with_opaque_records_are_preserved_and_refused() {
    let text = "LWSC\n8\nAddNullObject 10000001 Goal\nObjectMotion\nNumChannels 1\nChannel 0\n{ Envelope\n  1\n  Key 1 0 0 0 0 0 0 0 0\n  Behaviors 1 1\n}\n";
    for extension in ["Plugin User 1 FX\nKey 2 0 0\nEndPlugin", "{ Extra\n3\n}"] {
        let original = text.replace("  Behaviors", &format!("{extension}\n  Behaviors"));
        let (_dir, source, target, mut scene) = fixture(original.as_bytes());
        let goal = scene.items[0].id;
        scene.select_item(Some(goal));
        scene.items[0].transform.translation.x += 1.;
        assert!(save_layout_copy(&scene, &source, &target).is_err());
        assert_eq!(fs::read_to_string(source).unwrap(), original);
        assert!(!target.exists());
    }
}

#[test]
fn uniform_bezier_offset_keeps_handles_and_refuses_fallback_curves() {
    let text = "LWSC\n8\nAddNullObject 10000001 Goal\nObjectMotion\nNumChannels 1\nChannel 0\n{ Envelope\n  2\n  Key 1 0 5 0 0 0.25 2 0 0\n  Key 4 1 5 -0.5 1 0 0 0 0\n  Behaviors 1 1\n}\n";
    for incoming in ["-0.5", "0"] {
        let raw = text.replace("-0.5", incoming);
        let (_dir, source, target, mut scene) = fixture(raw.as_bytes());
        let id = scene.items[0].id;
        scene.select_item(Some(id));
        let x = ChannelKey::new(id, "pos.X");
        for k in &mut scene.animation.channels.get_mut(&x).unwrap().curve.keys {
            k.value += 2.;
        }
        animation::repose(&mut scene);
        let report = save_layout_copy(&scene, &source, &target);
        if incoming == "0" {
            assert!(report.is_err());
            assert!(!target.exists());
        } else {
            assert_eq!(report.unwrap().channels, 1);
            let expected = text.replace("Key 1 ", "Key 3 ").replace("Key 4 ", "Key 6 ");
            assert_eq!(fs::read_to_string(target).unwrap(), expected);
        }
        assert_eq!(fs::read_to_string(source).unwrap(), raw);
    }
}

#[test]
fn copy_keeps_the_source_key_count_and_refuses_a_changed_reset_offset() {
    let text = "LWSC\n8\nAddNullObject 10000001 Goal\nObjectMotion\nNumChannels 1\nChannel 2\n{ Envelope\n  2\n  Key 1 0 3 0 0 0 0 0 0\n  Key 4 1 3 0 0 0 0 0 0\n  Behaviors 0 0\n}\nPivotPosition 0 0 2\n";
    let (_dir, source, target, raw) = fixture(text.as_bytes());
    let mut scene = crate::persistence::decode(&crate::persistence::encode(&raw).unwrap()).unwrap();
    let key = z_key(&scene);
    scene.select_item(Some(key.item));
    assert_eq!(
        save_layout_copy(&scene, &source, &target).unwrap(),
        CopyReport::default()
    );
    assert!(!target.exists());
    let curve = &mut scene.animation.channels.get_mut(&key).unwrap().curve;
    assert_eq!(curve.keys.len(), 2);
    curve.keys[0].value -= 2.;
    animation::repose(&mut scene);
    let mut altered = scene.clone();
    altered
        .animation
        .channels
        .get_mut(&key)
        .unwrap()
        .curve
        .layout_boundary
        .as_mut()
        .unwrap()
        .reset_value += 1.;
    animation::repose(&mut altered);
    let error = save_layout_copy(&altered, &source, &target).unwrap_err();
    assert!(error.contains("Reset boundary"), "{error}");
    assert!(!target.exists());
    assert_eq!(
        save_layout_copy(&scene, &source, &target).unwrap().channels,
        1
    );
    assert_eq!(
        fs::read_to_string(&target).unwrap(),
        text.replace("Key 1 ", "Key 3 ")
    );
    let after = interchange::import(&target).unwrap().scene;
    assert_eq!(
        after.animation.channels[&key].curve,
        scene.animation.channels[&key].curve
    );
    assert_eq!(fs::read_to_string(&source).unwrap(), text);
}

#[test]
fn duplicate_owner_tags_missing_selection_and_relative_paths_never_publish() {
    let (_dir, source, target, mut scene) = fixture(&original());
    let id = scene.items[0].id;
    scene.select_item(Some(id));
    scene.items[0].transform.translation.x += 1.;
    assert!(save_layout_copy(&scene, &source, Path::new("relative.lws")).is_err());
    assert!(save_layout_copy(&scene, Path::new("relative.lws"), &target).is_err());
    let tags = &mut scene.items[0].common.extras.tags;
    let copied = tags.iter().find(|t| t.kind == TAG).unwrap().clone();
    tags.push(copied);
    assert_eq!(layout_item_id(&scene.items[0]), None);
    assert!(save_layout_copy(&scene, &source, &target).is_err());
    assert!(!target.exists());
    assert_eq!(fs::read(&source).unwrap(), original());
}

#[test]
fn tangent_curve_time_offset_and_behavior_edit_change_only_requested_tokens() {
    let text = "LWSC\r\n8\r\nAddNullObject 10000001 Goal\r\nObjectMotion\r\nNumChannels 1\r\nChannel 0\r\n{ Envelope\r\n  2\r\n  Key  1.0000  0.00 0 0.2 0.3 0.4 0 1.4 0\r\n  Key\t3.0 0.2500 0 -0.1 0 0 2.5 0 0\r\n  Behaviors   1\t1\r\n}\r\n";
    let (_dir, source, target, mut scene) = fixture(text.as_bytes());
    let id = scene.items[0].id;
    scene.select_item(Some(id));
    let x = ChannelKey::new(id, "pos.X");
    let old = scene.animation.channels[&x].curve.clone();
    let curve = &mut scene.animation.channels.get_mut(&x).unwrap().curve;
    for k in &mut curve.keys {
        k.time = k.time - Tick::from_seconds(0.125);
    }
    curve.pre = Behavior::Oscillate;
    curve.post = Behavior::Linear;
    animation::repose(&mut scene);
    let report = save_layout_copy(&scene, &source, &target).unwrap();
    assert_eq!(report.channels, 1);
    let expected = text
        .replace("  0.00 ", "  -0.125 ")
        .replace(" 0.2500 ", " 0.125 ")
        .replace("   1\t1", "   3\t5");
    assert_eq!(fs::read_to_string(&target).unwrap(), expected);
    assert_eq!(fs::read_to_string(&source).unwrap(), text);
    let returned = interchange::import(&target).unwrap().scene;
    let curve = &returned.animation.channels[&x].curve;
    assert_eq!(curve, &scene.animation.channels[&x].curve);
    assert_eq!(
        curve.value_at(Tick::ZERO),
        old.value_at(Tick::from_seconds(0.125))
    );
}

#[test]
fn source_time_edits_keep_tangent_duration_or_refuse_the_whole_copy() {
    let text = "LWSC\n8\nAddNullObject 10000001 Goal\nObjectMotion\nNumChannels 1\nChannel 0\n{ Envelope\n  2\n  Key 1 0 0 0 0 0 0 2 0\n  Key 4 1 0 0 0 0 2 0 0\n  Behaviors 1 1\n}\n";
    let (_dir, source, target, raw) = fixture(text.as_bytes());
    for change in 0..3 {
        let mut scene = raw.clone();
        let id = scene.items[0].id;
        scene.select_item(Some(id));
        let curve = &mut scene
            .animation
            .channels
            .get_mut(&ChannelKey::new(id, "pos.X"))
            .unwrap()
            .curve;
        match change {
            0 => curve.keys[1].time = Tick::from_seconds(0.75),
            1 => curve.keys[0].manual_out = 5.,
            _ => curve.post = Behavior::OscillateSmooth,
        }
        animation::repose(&mut scene);
        assert!(save_layout_copy(&scene, &source, &target).is_err());
        assert!(!target.exists());
        assert_eq!(fs::read_to_string(&source).unwrap(), text);
    }
}

#[test]
#[ignore = "Set OPERANDI_LWS_2025_RIG to the generated Layout 2025.0.5 rig scene"]
fn layout_2025_rig_time_slide_preserves_tangent_records_and_intermediate_values() {
    let path = PathBuf::from(std::env::var_os("OPERANDI_LWS_2025_RIG").unwrap());
    let source = fs::read(&path).unwrap();
    let shot = read_layout_2025(&source, &path).unwrap();
    let goal = shot.items[&0x10000001];
    let x = ChannelKey::new(goal, "pos.X");
    let mut scene = shot.scene.clone();
    let shift = Tick::from_seconds(0.125);
    for key in &mut scene.animation.channels.get_mut(&x).unwrap().curve.keys {
        key.time = key.time + shift;
    }
    animation::repose(&mut scene);
    let (bytes, report) = stage(&shot, &scene, &[goal]).unwrap();
    assert_eq!((report.items, report.channels, report.pivots), (1, 1, 0));
    let after = read_layout_2025(&bytes, &path).unwrap();
    let before = &shot.scene.animation.channels[&x].curve;
    let returned = &after.scene.animation.channels[&x].curve;
    assert_eq!(returned, &scene.animation.channels[&x].curve);
    for frame in -1..=25 {
        let t = scene.time.rate.tick_of(frame);
        assert_eq!(returned.value_at(t + shift), before.value_at(t));
    }
    let slot = &shot.slots[&0x10000001].envelopes[&0];
    let mut edited = bytes.split_inclusive(|b| *b == b'\n');
    let mut changed = 0;
    for (i, line) in source.split_inclusive(|b| *b == b'\n').enumerate() {
        let row = edited.next().unwrap();
        if row != line {
            assert!(slot.contains(&i));
            let raw = std::str::from_utf8(line).unwrap();
            let time = raw.split_ascii_whitespace().nth(2).unwrap();
            let start = time.as_ptr() as usize - raw.as_ptr() as usize;
            let mut expected = raw.to_owned();
            expected.replace_range(
                start..start + time.len(),
                &returned.keys[changed].time.seconds().to_string(),
            );
            assert_eq!(row, expected.as_bytes());
            changed += 1;
        }
    }
    assert_eq!(changed, 5);
    assert!(edited.next().is_none());
    assert_eq!(fs::read(&path).unwrap(), source);
}

#[test]
fn mixed_step_rewrite_refuses_lost_manual_and_weight_controls() {
    use crate::anim_curve::BezierTime;
    let text = "LWSC\n8\nAddNullObject 10000001 Goal\nObjectMotion\nNumChannels 1\n\
                Channel 0\n{ Envelope\n3\n  Key 1 0 3 0 0 0 0 0 0\n\
                Key 4 1 4 0 0 0 0 0 0\n  Key 3 2 3 0 0 0 0 0 0\n  Behaviors 1 1\n}\n";
    let (_dir, source, target, raw) = fixture(text.as_bytes());
    for change in 0..6 {
        let mut scene = raw.clone();
        let id = scene.items[0].id;
        scene.select_item(Some(id));
        let key = ChannelKey::new(id, "pos.X");
        let curve = &mut scene.animation.channels.get_mut(&key).unwrap().curve;
        curve.keys[2].value += 0.25;
        match change {
            0 => curve.keys[0].weight_out = 2.,
            1 => curve.keys[1].weight_in = 0.5,
            2 => curve.keys[1].bezier_time_in = BezierTime::Layout2025,
            3 => curve.keys[0].slope_out = Slope::Manual,
            4 => curve.keys[0].manual_out = 1.,
            _ => curve.keys[1].manual_in = 0.5,
        }
        animation::repose(&mut scene);
        assert!(
            save_layout_copy(&scene, &source, &target).is_err(),
            "lost control {change}"
        );
        assert!(!target.exists());
        assert_eq!(fs::read_to_string(&source).unwrap(), text);
    }
}

#[test]
fn rewriting_count_never_drops_extra_source_controls_but_value_patch_keeps_them() {
    let text = "LWSC\n8\nAddNullObject 10000001 Goal\nObjectMotion\nNumChannels 1\n\
                Channel 0\n{ Envelope\n3\n  Key 1 0 3 0 0 0 0 0 0\n\
                Key 4 1 4 0 0 0 0 0.125 0\n  Key 3 2 3 0 0 0 0 0 0\n  Behaviors 1 1\n}\n";
    let (_dir, source, target, mut scene) = fixture(text.as_bytes());
    let id = scene.items[0].id;
    scene.select_item(Some(id));
    let key = ChannelKey::new(id, "pos.X");
    scene.animation.channels.get_mut(&key).unwrap().curve.keys[2].value = 5.;
    animation::repose(&mut scene);
    let patch = target.with_file_name("only-value.lws");
    save_layout_copy(&scene, &source, &patch).unwrap();
    assert_eq!(
        fs::read_to_string(patch).unwrap(),
        text.replace("Key 3 2", "Key 5 2")
    );
    let mut added = Key::new(Tick::from_seconds(1.5), 4.5);
    added.slope_in = Slope::Linear;
    added.slope_out = Slope::Linear;
    scene
        .animation
        .channels
        .get_mut(&key)
        .unwrap()
        .curve
        .put(added);
    animation::repose(&mut scene);
    assert!(save_layout_copy(&scene, &source, &target).is_err());
    assert!(!target.exists());
    assert_eq!(fs::read_to_string(&source).unwrap(), text);
}
