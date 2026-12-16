//! LightWave scene export and import (lws.rs).
use super::*;
use crate::Transform;
use crate::animation::{AnimChannel, ChannelKey};
use crate::camera_light::{CameraSettings, LightFalloff, LightKind, LightSettings};
use std::fs;
use std::path::PathBuf;

fn scratch(name: &str) -> PathBuf {
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("operandi-lws-{name}-{}-{n}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn item<'s>(scene: &'s Scene, name: &str) -> &'s Item {
    scene
        .items
        .iter()
        .find(|i| i.name == name)
        .unwrap_or_else(|| panic!("no item {name}"))
}

fn close(a: DVec3, b: DVec3) -> bool {
    (a - b).abs().max_element() < 1e-4
}

fn close_m(a: glam::DMat4, b: glam::DMat4) -> bool {
    a.to_cols_array()
        .iter()
        .zip(b.to_cols_array())
        .all(|(x, y)| (x - y).abs() < 1e-4)
}

fn parent_name(scene: &Scene, i: &Item) -> Option<String> {
    i.parent.map(|p| scene.item(p).unwrap().name.clone())
}

/// A group holding a turned, scaled box, a spotlight under the box, and a
/// camera.
fn sample() -> Scene {
    let mut scene = Scene::default();
    let rig = scene.add_group_locator_named(Some("Rig".into())).unwrap();
    scene.item_mut(rig).unwrap().transform.translation = DVec3::new(1., 2., 3.);
    scene.item_mut(rig).unwrap().transform.rotation = DVec3::new(0., 30., 0.);
    scene.new_mesh_named(Some("Box".into())).unwrap();
    let it = scene.items.last_mut().unwrap();
    it.mesh = Mesh::box_mesh(DVec3::ZERO, DVec3::ONE, 1).unwrap().into();
    it.transform.translation = DVec3::new(0.5, 0., -2.);
    it.transform.rotation = DVec3::new(10., 20., 30.);
    it.transform.scale = DVec3::new(2., 1., 0.5);
    let boxed = it.id;
    scene.set_parent(boxed, Some(rig), false).unwrap();
    let mut spot = LightSettings::new(LightKind::Spot);
    spot.color = [1., 0.5, 0.25];
    spot.intensity *= 2.;
    spot.cone_angle = 50f64.to_radians();
    spot.falloff = LightFalloff::InverseDistanceSquared;
    let light = scene
        .add_light(
            spot,
            Transform {
                translation: DVec3::new(0., 3., 0.),
                rotation: DVec3::new(-90., 0., 0.),
                ..Default::default()
            },
        )
        .unwrap();
    scene.item_mut(light).unwrap().name = "Key".into();
    scene.set_parent(light, Some(boxed), false).unwrap();
    let camera = CameraSettings {
        focal_length: 0.035,
        ..Default::default()
    };
    scene
        .add_camera(
            camera,
            Transform {
                translation: DVec3::new(0., 1., 6.),
                rotation: DVec3::new(-10., 5., 0.),
                ..Default::default()
            },
        )
        .unwrap();
    scene
}

#[test]
fn lws_export_then_import_keeps_items_places_and_hierarchy() {
    let first = sample();
    let dir = scratch("round");
    let path = dir.join("shot.lws");
    let report = export(&path, &first, ExportFormat::Lws).unwrap();
    assert!(
        report
            .notes
            .iter()
            .any(|n| n.contains("Key inverse-square falloff"))
    );
    assert!(
        dir.join("shot.lwo").exists(),
        "the object file sits beside it"
    );
    let text = fs::read_to_string(&path).unwrap();
    assert!(text.starts_with("LWSC\n8\n"));
    assert!(text.contains("ColorSpaceLightColor \"Linear\" \"none\""));
    assert!(text.contains("LightColor 1 0.5 0.25\n"));
    assert!(text.contains("LightFalloffType 1\n"));
    assert!(text.contains("AddNullObject 10000000 Rig\n"));
    assert!(text.contains("LoadObjectLayer 1 10000001 "));
    assert!(text.contains("AddLight 20000000\n"));
    assert!(text.contains("AddCamera 30000000\n"));
    assert_eq!(text.matches("RotationOrder 3\n").count(), 4);
    let shot = lws::read_layout_2025(text.as_bytes(), &path).unwrap();
    for (id, name) in [
        (0x10000000, "Rig"),
        (0x10000001, "Box"),
        (0x20000000, "Key"),
        (0x30000000, "Camera"),
    ] {
        assert_eq!(shot.items[&id], item(&shot.scene, name).id);
    }
    let second = import(&path).unwrap().scene;
    for name in ["Rig", "Box", "Key", "Camera"] {
        let (a, b) = (item(&first, name), item(&second, name));
        assert_eq!(parent_name(&first, a), parent_name(&second, b), "{name}");
        let (wa, wb) = (
            first.world_matrix(a.id).unwrap(),
            second.world_matrix(b.id).unwrap(),
        );
        assert!(close_m(wa, wb), "{name}\n{wa}\n{wb}");
    }
    assert!(item(&second, "Rig").is_group_locator());
    // The box's points land in the same world places.
    let (a, b) = (item(&first, "Box"), item(&second, "Box"));
    let (wa, wb) = (
        first.world_matrix(a.id).unwrap(),
        second.world_matrix(b.id).unwrap(),
    );
    assert_eq!(a.mesh.vertices.len(), b.mesh.vertices.len());
    for (p, q) in a.mesh.vertices.iter().zip(&b.mesh.vertices) {
        assert!(close(wa.transform_point3(*p), wb.transform_point3(*q)));
    }
    // The light and camera keep their settings.
    let (la, lb) = (
        item(&first, "Key").light.as_ref().unwrap(),
        item(&second, "Key").light.as_ref().unwrap(),
    );
    assert_eq!(lb.kind, LightKind::Spot);
    assert_eq!(lb.falloff, LightFalloff::InverseDistance);
    assert!((la.intensity - lb.intensity).abs() < 1e-6 * la.intensity.max(1.));
    assert!((la.cone_angle - lb.cone_angle).abs() < 1e-6);
    for k in 0..3 {
        assert!((la.color[k] - lb.color[k]).abs() < 1e-4, "{la:?} {lb:?}");
    }
    let (ca, cb) = (
        item(&first, "Camera").camera.as_ref().unwrap(),
        item(&second, "Camera").camera.as_ref().unwrap(),
    );
    assert!((ca.focal_length / ca.film_width - cb.focal_length / cb.film_width).abs() < 1e-6);
    assert_eq!(second.render_camera, Some(item(&second, "Camera").id));
}

#[test]
fn empty_layers_do_not_claim_a_stale_companion_or_shift_populated_layer_numbers() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("first.lws");
    let previous = path.with_extension("lwo");
    fs::write(&previous, b"unrelated object").unwrap();
    let mut scene = Scene::default();
    scene.new_mesh_named(Some("Empty".into())).unwrap();
    let parent = scene.items[0].id;
    scene.items[0].transform.translation = DVec3::new(1., 2., 3.);
    let result = export(&path, &scene, ExportFormat::Lws).unwrap();
    assert!(result.notes.iter().any(|n| n.contains("without polygons")));
    let text = fs::read_to_string(&path).unwrap();
    assert!(text.contains("AddNullObject 10000000 Empty\n"));
    assert!(!text.contains("LoadObject"));
    assert_eq!(fs::read(&previous).unwrap(), b"unrelated object");
    let back = lws::read_layout_2025(text.as_bytes(), &path).unwrap();
    assert!(back.scene.items[0].is_group_locator());
    assert_eq!(
        back.scene.items[0].transform.translation,
        DVec3::new(1., 2., 3.)
    );

    scene.new_mesh_named(Some("Child".into())).unwrap();
    let child = scene.items.last_mut().unwrap();
    child.mesh = Mesh::box_mesh(DVec3::ZERO, DVec3::ONE, 1).unwrap().into();
    let id = child.id;
    scene.set_parent(id, Some(parent), false).unwrap();
    let mixed = dir.path().join("mixed.lws");
    export(&mixed, &scene, ExportFormat::Lws).unwrap();
    let text = fs::read_to_string(&mixed).unwrap();
    assert!(text.contains("LoadObjectLayer 2 10000001 "));
    assert!(text.contains("ParentItem 10000000\n"));
    let back = lws::read_layout_2025(text.as_bytes(), &mixed).unwrap();
    assert_eq!(back.scene.items.len(), 2);
    let empty = item(&back.scene, "Empty");
    assert!(empty.is_group_locator());
    let child = item(&back.scene, "Child");
    assert!(child.is_mesh());
    assert_eq!(child.parent, Some(empty.id));
    assert!(close_m(
        scene.world_matrix(id).unwrap(),
        back.scene.world_matrix(child.id).unwrap()
    ));
}

#[test]
fn lws_single_line_records_reject_malformed_names_before_writing_companion() {
    let dir = tempfile::tempdir().unwrap();
    let mut first = sample();
    let path = dir.path().join("name.lws");
    for name in ["Rig\nAddLight 20000000", "Rig\0Name", "Rig\rLightName Bad"] {
        first.items[0].name = name.into();
        let error = export(&path, &first, ExportFormat::Lws).unwrap_err();
        assert!(error.contains("one line"));
        assert!(!path.exists() && !path.with_extension("lwo").exists());
    }
}

#[test]
fn lws_hand_written_scene_reads_positions_lights_and_parents() {
    let dir = scratch("hand");
    // One object with one layer, written by our own LWO export.
    let mut obj = Scene::default();
    obj.new_mesh_named(Some("Ball".into())).unwrap();
    obj.items[0].mesh = Mesh::box_mesh(DVec3::ZERO, DVec3::ONE, 1).unwrap().into();
    export(&dir.join("ball.lwo"), &obj, ExportFormat::Lwo).unwrap();
    // Older files write the motion as plain numbers in degrees; this one
    // uses version-3 envelopes (radians), with a relative object path.
    let lws = "LWSC
3

FirstFrame 1
LastFrame 48
FramesPerSecond 24

LoadObjectLayer 1 10000000 ball.lwo
ShowObject 6 7
ObjectMotion
NumChannels 9
Channel 0
{ Envelope
  1
  Key 1 0 0 0 0 0 0 0 0
  Behaviors 1 1
}
Channel 1
{ Envelope
  1
  Key 2 0 0 0 0 0 0 0 0
  Behaviors 1 1
}
Channel 2
{ Envelope
  1
  Key 3 0 0 0 0 0 0 0 0
  Behaviors 1 1
}
Channel 3
{ Envelope
  1
  Key 1.5707963 0 0 0 0 0 0 0 0
  Behaviors 1 1
}
PivotPosition 0 0 0

AddNullObject 10000001 Handle
ObjectMotion
NumChannels 9
Channel 0
{ Envelope
  1
  Key 0 0 0 0 0 0 0 0 0
  Behaviors 1 1
}
Channel 1
{ Envelope
  1
  Key 1 0 0 0 0 0 0 0 0
  Behaviors 1 1
}
ParentItem 10000000

AddLight 20000000
LightName Sun
LightMotion
LightColor 1 1 1
LightIntensity 1
LightType 0

AddCamera 30000000
CameraName Shot Cam
CameraMotion
ZoomFactor 3.2
";
    let path = dir.join("hand.lws");
    fs::write(&path, lws).unwrap();
    let scene = import(&path).unwrap().scene;
    let ball = item(&scene, "Ball");
    // LightWave's +Z (into the screen) is Operandi's -Z.
    assert!(
        close(ball.transform.translation, DVec3::new(1., 2., -3.)),
        "{}",
        ball.transform.translation
    );
    let handle = item(&scene, "Handle");
    assert_eq!(parent_name(&scene, handle).as_deref(), Some("Ball"));
    // A heading of 90° turns LightWave's forward (+Z, Operandi's -Z) to +X.
    let w = scene.world_matrix(handle.id).unwrap();
    assert!(close(
        w.transform_point3(DVec3::ZERO),
        DVec3::new(1., 3., -3.)
    ));
    let fwd = scene
        .world_matrix(ball.id)
        .unwrap()
        .transform_vector3(DVec3::NEG_Z);
    assert!(close(fwd, DVec3::X), "{fwd}");
    assert_eq!(
        item(&scene, "Sun").light.as_ref().unwrap().kind,
        LightKind::Directional
    );
    let cam = item(&scene, "Shot Cam");
    assert_eq!(scene.render_camera, Some(cam.id));
    assert_eq!(scene.time.rate.as_f64(), 24.);
    assert_eq!(scene.time.rate.frame_at(scene.time.end), 48);
}

#[test]
fn lws_animated_items_get_a_key_every_frame() {
    let mut scene = Scene::default();
    scene.add_group_locator_named(Some("Mover".into())).unwrap();
    let id = scene.items[0].id;
    let rate = scene.time.rate;
    scene.time.start = rate.tick_of(0);
    scene.time.end = rate.tick_of(4);
    let mut channel = AnimChannel {
        curve: Default::default(),
        rest: 0.,
    };
    channel.curve.set(rate.tick_of(0), 0.);
    channel.curve.set(rate.tick_of(4), 4.);
    scene
        .animation
        .channels
        .insert(ChannelKey::new(id, "pos.X"), channel);
    let dir = scratch("anim");
    let path = dir.join("move.lws");
    let report = export(&path, &scene, ExportFormat::Lws).unwrap();
    assert!(
        !dir.join("move.lwo").exists(),
        "no polygons, no object file"
    );
    let _ = report;
    let text = fs::read_to_string(&path).unwrap();
    let after = text.split("ObjectMotion").nth(1).unwrap();
    let channel0 = after.split("Channel 1").next().unwrap();
    assert!(channel0.contains("\n  5\n"), "five keys:\n{channel0}");
    assert_eq!(channel0.matches("Key ").count(), 5);
}

#[test]
fn lws_is_listed_and_empty_scenes_are_refused() {
    assert!(IMPORT_EXTENSIONS.contains(&"lws"));
    assert_eq!(ExportFormat::Lws.extension(), "lws");
    let dir = scratch("empty");
    let path = dir.join("nothing.lws");
    assert!(export(&path, &Scene::default(), ExportFormat::Lws).is_err());
    assert!(!path.exists());
    fs::write(&path, "not a scene").unwrap();
    assert!(import(&path).is_err());
}
