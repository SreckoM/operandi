//! Reduced motion channels and native animated pivot orientation.
use super::*;
use crate::Mesh;
use crate::anim_curve::Curve;
use crate::animation::{self, AnimChannel, ChannelKey};
use crate::interchange::{self, ExportFormat};
use crate::time_tick::Tick;
use std::fs;

fn animate(scene: &mut Scene, id: u64, channel: &str, from: f64, to: f64) {
    let mut curve = Curve::default();
    scene.time.start = Tick::ZERO;
    scene.time.current = Tick::ZERO;
    scene.time.end = scene.time.rate.tick_of(8);
    curve.set(Tick::ZERO, from);
    curve.set(scene.time.end, to);
    scene.animation.channels.insert(
        ChannelKey::new(id, channel),
        AnimChannel { rest: from, curve },
    );
    animation::repose(scene);
}

fn native_rig() -> Scene {
    let text = b"LWSC\n8\nAddNullObject 10000001 Parent\nPivotPosition 1 2 -1\nAddNullObject 10000002 Child\nParentItem 10000001\nPivotPosition 0 1 0\n";
    let mut scene = read_layout_2025(text, Path::new("generated.lws"))
        .unwrap()
        .scene;
    let parent = scene.items[0].id;
    scene.items[0].transform.rotation = DVec3::new(-0.25, 0.4, 0.1);
    scene.items[0].transform.scale = DVec3::splat(1.5);
    scene.items[1].transform.translation = DVec3::new(1., -2., 3.);
    animate(&mut scene, parent, "pivot.rot.Z", 0., 0.6);
    scene
}

#[test]
fn animated_native_pivot_rotation_preserves_child_placement_on_each_frame() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("rotated.lws");
    let scene = native_rig();
    let original = scene.clone();
    let report = interchange::export(&path, &scene, ExportFormat::Lws).unwrap();
    assert_eq!(original, scene);
    assert!(
        report
            .notes
            .iter()
            .any(|note| note.contains("Pivot orientation folded"))
    );
    let after = interchange::import(&path).unwrap().scene;
    // Independent decomposition and recomposition at each sampled pose.
    const EPS: f64 = 1e-9;
    for frame in 0..=8 {
        let time = scene.time.rate.tick_of(frame);
        let before = animation::evaluate_at(&scene, time);
        let returned = animation::evaluate_at(&after, time);
        for item in &before.items {
            let id = returned
                .items
                .iter()
                .find(|other| item.name == other.name)
                .unwrap()
                .id;
            assert!(
                returned
                    .world_matrix(id)
                    .unwrap()
                    .abs_diff_eq(before.world_matrix(item.id).unwrap(), EPS),
                "frame {frame}"
            );
            assert!(
                returned
                    .item_pivot(id)
                    .unwrap()
                    .abs_diff_eq(before.item_pivot(item.id).unwrap(), EPS),
                "frame {frame}"
            );
        }
    }
}

#[test]
fn animated_pivot_shear_refuses_before_companion_write() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("rotated.lws");
    let object = path.with_extension("lwo");
    fs::write(&object, b"previous object").unwrap();
    let mut scene = native_rig();
    scene.items[0].transform.scale.x = 2.;
    scene.new_mesh_named(Some("Companion".into())).unwrap();
    scene.items.last_mut().unwrap().mesh =
        Mesh::box_mesh(DVec3::ZERO, DVec3::ONE, 1).unwrap().into();
    let error = interchange::export(&path, &scene, ExportFormat::Lws).unwrap_err();
    assert!(error.contains("shear"), "{error}");
    assert!(!path.exists());
    assert_eq!(fs::read(object).unwrap(), b"previous object");
}

#[test]
fn six_channel_camera_cannot_silently_rescale_a_child_on_export() {
    let text = b"LWSC\n8\nAddCamera 30000001\nCameraName Parent\nAddNullObject 10000001 Child\nParentItem 30000001\n";
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("parent.lws");
    for animated in [false, true] {
        let mut scene = read_layout_2025(text, &path).unwrap().scene;
        let camera = scene.render_camera().unwrap();
        scene.items[1].transform.translation.x = 3.;
        if animated {
            animate(&mut scene, camera, "scl.X", 1., 2.);
        } else {
            scene.item_mut(camera).unwrap().transform.scale.x = 2.;
        }
        let error = interchange::export(&path, &scene, ExportFormat::Lws).unwrap_err();
        assert!(error.contains("camera parent"), "{error}");
        assert!(!path.exists());
    }
}

#[test]
fn isolated_camera_reports_omitted_scale_without_losing_its_position() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("camera.lws");
    let text = b"LWSC\n8\nAddCamera 30000001\nCameraName Isolated\n";
    let mut scene = read_layout_2025(text, &path).unwrap().scene;
    scene.items[0].transform.translation = DVec3::new(1., 2., 3.);
    scene.items[0].transform.scale = DVec3::splat(2.);
    let report = interchange::export(&path, &scene, ExportFormat::Lws).unwrap();
    assert!(
        report
            .notes
            .iter()
            .any(|note| note.contains("Camera scale omitted"))
    );
    let after = interchange::import(&path).unwrap().scene;
    assert_eq!(
        after.items[0].transform.translation,
        scene.items[0].transform.translation
    );
}
