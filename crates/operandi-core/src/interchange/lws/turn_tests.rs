//! Static Layout pivot pre-rotation is different from native rig pivot axes.
use super::*;
use crate::interchange::{self, ExportFormat, IoOptions};
use crate::persistence;
use std::fs;

fn motion(values: &[f64]) -> String {
    let mut text = format!("ObjectMotion\nNumChannels {}\n", values.len());
    for (index, value) in values.iter().enumerate() {
        text.push_str(&format!(
            "Channel {index}\n{{ Envelope\n1\nKey {value} 0 0 0 0 0 0 0 0\nBehaviors 1 1\n}}\n"
        ));
    }
    text
}

fn generated() -> String {
    let parent = motion(&[1.25, -0.7, 2.1, 0.43, -0.27, 0.18, 1.5, 0.75, 2.]);
    let child = motion(&[0.25, -0.5, 0.625]);
    format!(
        "LWSC\n8\nFramesPerSecond 24\nAddNullObject 10000000 Parent\n{parent}\
         RotationOrder 3\nPivotPosition 0.35 -0.2 0.15\nPivotRotation 32 -28 14\n\
         AddNullObject 10000001 VertexChild\n{child}ParentItem 10000000\n"
    )
}

#[test]
fn measured_parent_rotation_precedes_hpb_and_preserves_nonuniform_scale_in_all_up_axes() {
    let source = generated();
    let matrix = DMat4::from_translation(DVec3::new(1.25, -0.7, 2.1))
        * DMat4::from_rotation_y(32_f64.to_radians())
        * DMat4::from_rotation_x((-28_f64).to_radians())
        * DMat4::from_rotation_z(14_f64.to_radians())
        * DMat4::from_rotation_y(0.43)
        * DMat4::from_rotation_x(-0.27)
        * DMat4::from_rotation_z(0.18)
        * DMat4::from_scale(DVec3::new(1.5, 0.75, 2.))
        * DMat4::from_translation(DVec3::new(-0.35, 0.2, -0.15));
    let measured = DVec3::new(1.9199178219, -0.1813085526, 2.6077342033);
    for up_axis in 0..3 {
        let turn = IoOptions {
            up_axis,
            ..Default::default()
        }
        .file_to_scene();
        let f = to_lw(turn.transpose());
        let shot = read(source.as_bytes(), Path::new("probe.lws"), turn, true).unwrap();
        let parent = shot.items[&0x10000000];
        let child = shot.items[&0x10000001];
        assert!(
            shot.notes
                .iter()
                .any(|s| s.contains("combined with static"))
        );
        let reopened = persistence::decode(&persistence::encode(&shot.scene).unwrap()).unwrap();
        for scene in [&shot.scene, &reopened] {
            assert_eq!(scene.animation.rig.pivots[&parent].rotation, DVec3::ZERO);
            let actual = scene.world_matrix(parent).unwrap();
            assert!(actual.abs_diff_eq(f.inverse() * matrix * f, 1e-10));
            let point = scene.world_matrix(child).unwrap().w_axis.truncate();
            assert!(f.transform_point3(point).abs_diff_eq(measured, 5e-7));
        }
    }
}

#[test]
fn save_copy_after_native_reopen_preserves_raw_turn_and_only_changes_requested_position() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("source.lws");
    let target = dir.path().join("copy.lws");
    let raw = generated();
    fs::write(&path, &raw).unwrap();
    let shot = read_layout_2025(raw.as_bytes(), &path).unwrap();
    let id = shot.items[&0x10000000];
    let mut scene = persistence::decode(&persistence::encode(&shot.scene).unwrap()).unwrap();
    scene.select_item(Some(id));
    scene.item_mut(id).unwrap().transform.translation.x += 0.5;
    let report = save_layout_copy(&scene, &path, &target).unwrap();
    assert_eq!((report.items, report.channels, report.pivots), (1, 1, 0));
    let saved = fs::read_to_string(&target).unwrap();
    assert_eq!(saved, raw.replacen("Key 1.25 ", "Key 1.75 ", 1));
    let returned = read_layout_2025(saved.as_bytes(), &target).unwrap();
    let child = shot.items[&0x10000001];
    assert!(
        scene
            .world_matrix(child)
            .unwrap()
            .abs_diff_eq(returned.scene.world_matrix(child).unwrap(), 1e-10)
    );
    assert_eq!(fs::read_to_string(path).unwrap(), raw);
}

#[test]
fn rotated_source_copy_refuses_native_basis_or_hpb_change_without_creating_output() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("source.lws");
    let target = dir.path().join("copy.lws");
    let raw = generated();
    fs::write(&path, &raw).unwrap();
    let shot = read_layout_2025(raw.as_bytes(), &path).unwrap();
    let id = shot.items[&0x10000000];
    for axis in 0..3 {
        let mut scene = shot.scene.clone();
        scene.select_item(Some(id));
        scene.item_mut(id).unwrap().transform.rotation[axis] += 0.125;
        assert!(save_layout_copy(&scene, &path, &target).is_err());
        assert!(!target.exists());
    }
    let mut scene = shot.scene.clone();
    scene.select_item(Some(id));
    scene.animation.rig.pivots.get_mut(&id).unwrap().rotation.x = 0.5;
    assert!(save_layout_copy(&scene, &path, &target).is_err());
    assert!(!target.exists());
    assert_eq!(fs::read_to_string(path).unwrap(), raw);
}

#[test]
fn static_fold_survives_ordinary_export_and_reimport() {
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("scene.lws");
    let raw = generated();
    let shot = read_layout_2025(raw.as_bytes(), &target).unwrap();
    interchange::export(&target, &shot.scene, ExportFormat::Lws).unwrap();
    let back = interchange::import(&target).unwrap().scene;
    for item in &shot.scene.items {
        let copy = back.items.iter().find(|i| i.name == item.name).unwrap();
        assert!(
            shot.scene
                .world_matrix(item.id)
                .unwrap()
                .abs_diff_eq(back.world_matrix(copy.id).unwrap(), 1e-8)
        );
    }
}

#[test]
fn unsupported_order_animated_rotation_legacy_turn_and_unknown_item_type_stay_blocked() {
    let raw = generated();
    for source in [
        raw.replace("RotationOrder 3\n", ""),
        raw.replace("RotationOrder 3", "RotationOrder 2"),
        raw.replace("LWSC\n8", "LWSC\n7"),
        raw.replace("PivotRotation 32", "PivotRotation NaN"),
        raw.replace("\n1\nKey 0.43 ", "\n2\nKey 0.45 -1 3\nKey 0.43 "),
        "LWSC\n8\nAddCamera 30000000\nRotationOrder 3\nPivotRotation 10 0 0\n".into(),
        "LWSC\n8\nAddLight 20000000\nRotationOrder 3\nPivotRotation 0 -20 0\n".into(),
    ] {
        assert!(
            read(
                source.as_bytes(),
                Path::new("probe.lws"),
                DMat3::IDENTITY,
                false
            )
            .is_err(),
            "{source}"
        );
    }
}
