use super::*;
use crate::anim_curve::{Behavior, Slope};
use crate::animation::{ChannelKey, evaluate_at};
use crate::camera_light::FilmFit;
use crate::interchange::{self, ExportFormat, IoOptions};
use crate::time_tick::Tick;
use crate::{Command, Editor, Mesh, MeshSlot};
use std::fs;

// Matrix and scalar checks below compare f64 computations in different orders.
const EPS: f64 = 1e-9;

fn channel(index: usize, value: f64) -> String {
    format!(
        "Channel {index}\n{{ Envelope\n  1\n  Key {value} 0 0 0 0 0 0 0 0\n  Behaviors 1 1\n}}\n"
    )
}

fn pivot_shot() -> String {
    let motion: String = [4., 5., 6., 0.4, -0.3, 0.7, 2., -3., 0.5]
        .into_iter()
        .enumerate()
        .map(|(i, v)| channel(i, v))
        .collect();
    format!(
        "LWSC\n8\nAddNullObject 10000009 Child\nParentItem 1000002a\nObjectMotion\nNumChannels 1\n{}AddNullObject 1000002A Rig\nObjectMotion\nNumChannels 9\n{motion}PivotPosition 1 2 3\n",
        channel(0, 7.)
    )
}

#[test]
fn forward_parent_nonuniform_signed_scale_and_pivot_in_all_up_axes() {
    let bytes = pivot_shot();
    let lw = DMat4::from_translation(DVec3::new(4., 5., 6.))
        * DMat4::from_rotation_y(0.4)
        * DMat4::from_rotation_x(-0.3)
        * DMat4::from_rotation_z(0.7)
        * DMat4::from_scale(DVec3::new(2., -3., 0.5))
        * DMat4::from_translation(DVec3::new(-1., -2., -3.));
    for up_axis in 0..3 {
        let turn = IoOptions {
            up_axis,
            ..Default::default()
        }
        .file_to_scene();
        let f = to_lw(turn.transpose());
        let shot = read(bytes.as_bytes(), Path::new("gen.lws"), turn, true).unwrap();
        let (parent, child) = (shot.items[&0x1000002a], shot.items[&0x10000009]);
        let scene = &shot.scene;
        assert_eq!(scene.item(child).unwrap().parent, Some(parent));
        let w = scene.world_matrix(parent).unwrap();
        assert!(w.abs_diff_eq(f.inverse() * lw * f, EPS));
        assert!(
            scene
                .item_pivot(parent)
                .unwrap()
                .abs_diff_eq(turn * DVec3::new(4., 5., -6.), EPS)
        );
        let child_world = scene.world_matrix(child).unwrap().w_axis.truncate();
        assert!(child_world.abs_diff_eq(w.transform_point3(turn * DVec3::X * 7.), EPS));
        let t = &scene.item(parent).unwrap().transform;
        assert!(t.scale.min_element() < 0.);
    }
}

#[test]
fn source_ids_ignore_bones_nested_sections_and_plugin_payloads() {
    let bytes = b"LWSC\r\n8\r\nAddNullObject 10000012 A\r\nPivotPosition 1 0 2\r\nPlugin Example\n\xff\nAddCamera 30000002\nParentItem 10000012\nEndPlugin\n{ Controls\n { Nested\n AddLight 20000001\n }\n}\nAddBone 40000000\nBoneName Upper\nParentItem 10000012\nPivotPosition 9 8 7\nAddNullObject 10000019 A\nParentItem 10000012\n";
    let shot = read_layout_2025(bytes, Path::new("gen.lws")).unwrap();
    assert_eq!(shot.source, bytes);
    assert_eq!(shot.items.len(), 2);
    let a = shot.items[&0x10000012];
    let b = shot.items[&0x10000019];
    assert_ne!(a, b);
    assert_eq!(shot.scene.item(a).unwrap().parent, None);
    assert_eq!(shot.scene.item(b).unwrap().parent, Some(a));
    assert_eq!(
        shot.scene.animation.rig.pivots[&a].position,
        DVec3::new(1., 0., -2.)
    );
    assert!(shot.notes.iter().any(|n| n.contains("Bones")));
    assert!(shot.notes.iter().any(|n| n.contains("Plug-ins")));
}

#[test]
fn reject_ambiguous_ids_missing_parents_bad_motion_and_unclosed_blocks() {
    for invalid in [
        "AddNullObject 10000000 Duplicate",
        "AddLight 10000001",
        "AddCamera",
        "ParentItem ZZZZZZZZ",
        "ParentItem 100000FE",
        "ParentItem 10000000",
        "ParentItem 10000001\nAddNullObject 10000001 Cycle\nParentItem 10000000",
        "PivotPosition 0 NaN 4",
        "PivotRotation 0 1 0",
        "Plugin Unclosed",
        "{ Unclosed",
        "ObjectMotion\nNumChannels 1\nChannel 0\n{ Envelope\n1\nKey inf 0 0\n}",
        "ObjectMotion\nNumChannels 1\nChannel 0\n{ Envelope\n2\nKey 1 0 3\nKey 2 0 3\n}",
        "ObjectMotion\nNumChannels 1\nChannel 0\n{ Envelope\n2\nKey 0 0 0\n}",
        "ObjectMotion\nNumChannels 1\nChannel 0\n{ Envelope\n1\nKey 1 0 3",
        "FramesPerSecond 0",
        "LoadObjectLayer 1 10000002 Missing.lwo",
    ] {
        let text = format!("LWSC\n8\nAddNullObject 10000000 Test\n{invalid}\n");
        assert!(
            read_layout_2025(text.as_bytes(), Path::new("gen.lws")).is_err(),
            "{invalid}"
        );
    }
}

#[test]
fn native_pivots_survive_save_and_two_file_export() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("copy.lws");
    let shot = read_layout_2025(pivot_shot().as_bytes(), &path)
        .unwrap()
        .scene;
    let native = crate::persistence::encode(&shot).unwrap();
    let reopened = crate::persistence::decode(&native).unwrap();
    assert_eq!(shot.animation.rig.pivots, reopened.animation.rig.pivots);
    interchange::export(&path, &reopened, ExportFormat::Lws).unwrap();
    let text = fs::read_to_string(&path).unwrap();
    assert!(text.contains("PivotPosition 1 2 3"));
    let after = interchange::import(&path).unwrap().scene;
    for before in &shot.items {
        let other = after.items.iter().find(|i| i.name == before.name).unwrap();
        assert!(
            shot.world_matrix(before.id)
                .unwrap()
                .abs_diff_eq(after.world_matrix(other.id).unwrap(), EPS)
        );
        assert!(
            shot.item_pivot(before.id)
                .unwrap()
                .abs_diff_eq(after.item_pivot(other.id).unwrap(), EPS)
        );
    }
}

#[test]
fn different_scene_pivots_share_one_layer_without_changing_file_points() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("shot.lws");
    let mut obj = Scene::default();
    obj.new_mesh_named(Some("Body".into())).unwrap();
    obj.items[0].mesh = Mesh::box_mesh(DVec3::ZERO, DVec3::ONE, 1).unwrap().into();
    obj.items[0].transform.translation = DVec3::new(2., 0., 0.);
    interchange::export(&path.with_extension("lwo"), &obj, ExportFormat::Lwo).unwrap();
    let text = b"LWSC\n8\nLoadObjectLayer 1 10000001 shot.lwo\nLoadObjectLayer 1 10000003 shot.lwo\nPivotPosition 1 0 0\n";
    let shot = read_layout_2025(text, &path).unwrap();
    let (a, b) = (shot.items[&0x10000001], shot.items[&0x10000003]);
    let scene = shot.scene;
    let mesh = &scene.item(a).unwrap().mesh;
    assert!(MeshSlot::same(mesh, &scene.item(b).unwrap().mesh));
    assert_eq!(scene.animation.rig.pivots[&a].position, DVec3::X * 2.);
    assert_eq!(scene.animation.rig.pivots[&b].position, DVec3::X);
    let p = mesh.vertices[0];
    assert_eq!(p, obj.items[0].mesh.vertices[0] + DVec3::X * 2.);
    assert_eq!(
        scene.world_matrix(a).unwrap().transform_point3(p),
        p - DVec3::X * 2.
    );
    assert_eq!(
        scene.world_matrix(b).unwrap().transform_point3(p),
        p - DVec3::X
    );
}

fn keyed() -> &'static [u8] {
    b"LWSC\n8\nFramesPerSecond 24\nFirstFrame 0\nLastFrame 48\nCurrentFrame 6\nAddNullObject 10000001 Goal\nObjectMotion\nNumChannels 3
Channel 0
{ Envelope
  3
  Key 0.15 0 0 0 0 0 0 0.4497501388 0
  Key 0.6 0.5 0 0 0 0 0.36 0.09 0
  Key 0.6 0.625 0 0 0 0 -0.1125 0 0
  Behaviors 1 1
}
Channel 2
{ Envelope
  2
  Key 3 0 3
  Key 5 0.5 3
  Behaviors 2 3
}
Channel 3
{ Envelope
  2
  Key 9 0 4
  Key 12 0.5 4
  Behaviors 1 1
}
PivotPosition 0 0 1\n"
}

#[test]
fn saved_tcb_handles_reproduce_phase_zero_pose_and_remain_editable() {
    let mut scene = read_layout_2025(keyed(), Path::new("keyed.lws"))
        .unwrap()
        .scene;
    let id = scene.items[0].id;
    let x = ChannelKey::new(id, "pos.X");
    let curve = &scene.animation.channels[&x].curve;
    assert_eq!(curve.keys.len(), 3);
    assert_eq!(curve.keys[2].time, Tick::from_seconds(0.625));
    assert_eq!(curve.keys[1].slope_in, Slope::Manual);
    assert_eq!(scene.time.current_frame(), 6);
    // Phase 0 SDK measurement for the generated Goal, rounded to 1 μm.
    const SDK_TOLERANCE: f64 = 1e-6;
    assert!((scene.items[0].transform.translation.x - 0.386219).abs() < SDK_TOLERANCE);
    assert_eq!(scene.items[0].transform.translation.z, -3.);
    assert_eq!(scene.items[0].transform.rotation.y, -9.);
    let z = &scene.animation.channels[&ChannelKey::new(id, "pos.Z")].curve;
    assert_eq!((z.pre, z.post), (Behavior::Repeat, Behavior::Oscillate));
    let posed = evaluate_at(&scene, Tick::from_seconds(0.5));
    assert_eq!(posed.items[0].transform.rotation.y, -12.);
    scene.animation.channels.get_mut(&x).unwrap().curve.keys[1].value = 4.;
    crate::animation::repose(&mut scene);
    let native = crate::persistence::encode(&scene).unwrap();
    let after = crate::persistence::decode(&native).unwrap();
    assert_eq!(after.animation.channels, scene.animation.channels);
    assert_eq!(
        evaluate_at(&after, Tick::from_seconds(0.5)).items[0]
            .transform
            .translation
            .x,
        4.
    );
}

#[test]
fn editor_import_is_one_undo_step_and_bad_input_changes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("animation.lws");
    let mut e = Editor::default();
    e.scene
        .add_group_locator_named(Some("Existing".into()))
        .unwrap();
    let mut original = e.scene.clone();
    fs::write(
        &path,
        b"LWSC\n8\nAddNullObject 10000000 A\nParentItem 10000000\n",
    )
    .unwrap();
    assert!(e.import_into(&path).is_err());
    assert_eq!(e.scene, original);
    fs::write(&path, keyed()).unwrap();
    e.import_into(&path).unwrap();
    let imported = e.scene.clone();
    assert_eq!(imported.animation.rig.pivots.len(), 1);
    assert_eq!(imported.animation.channels.len(), 3);
    // TK-05 keeps the playhead where it was when Undo was pressed.
    original.time.current = imported.time.current;
    e.dispatch(Command::Undo).unwrap();
    assert_eq!(e.scene, original);
    e.dispatch(Command::Redo).unwrap();
    assert_eq!(e.scene, imported);
    assert_eq!(fs::read(&path).unwrap(), keyed());
}

#[test]
fn explicit_linear_light_colour_and_intensity_survive_native_reopen() {
    let text = b"LWSC\n8\nColorSpaceLightColor \"Linear\" \"none\"\nAddLight 20000000\nLightColor 0.125 0.5 0.75\nLightIntensity 3.14\nLightType 0\n";
    let shot = read_layout_2025(text, Path::new("linear.lws")).unwrap();
    let scene =
        crate::persistence::decode(&crate::persistence::encode(&shot.scene).unwrap()).unwrap();
    let light = scene.items[0].light.as_ref().unwrap();
    let gain = light.intensity / LightSettings::new(light.kind).intensity;
    assert_eq!(light.color, [0.125, 0.5, 0.75]);
    let sdk = [0.392500013, 1.570000052, 2.355000079];
    for (value, measured) in light.color.into_iter().zip(sdk) {
        assert!((value * gain - measured).abs() < 5e-7);
    }
}

#[test]
fn ambiguous_light_records_fail_and_unknown_profiles_are_reported() {
    for duplicates in [
        "LightColor 1 0 0\nLightColor 0 1 0",
        "LightFalloffType 1\nLightFalloffType 2",
        "LightFalloffType bad",
        "ColorSpaceLightColor \"sRGB\" \"none\"\nColorSpaceLightColor \"Linear\" \"none\"",
    ] {
        let raw = format!("LWSC\n8\nAddLight 20000000\n{duplicates}\n");
        assert!(read_layout_2025(raw.as_bytes(), Path::new("ambiguous.lws")).is_err());
    }
    let text = b"LWSC\n8\nColorSpaceLightColor \"Unknown\" \"none\"\nAddLight 20000000\nLightColor 1.2 0.5 -0.2\n";
    let shot = read_layout_2025(text, Path::new("unknown.lws")).unwrap();
    assert!(
        shot.notes
            .iter()
            .any(|n| n.contains("Unsupported light colour profile"))
    );
    assert!(
        shot.notes
            .iter()
            .any(|n| n.contains("Out-of-range light colours"))
    );
    assert_eq!(shot.source, text);
}

#[test]
fn modern_camera_fit_current_camera_and_spotlight_aliases() {
    let text = b"LWSC\n8\nAddCamera 30000020\nCameraName A\nAddCamera 30000012\nCameraName B\nZoomFactor 1.944444\nFrameSize 1280 720\nApertureHeight 0.015\nPixelAspect 1\nCurrentCamera 1\nAddLight 20000005\nLightName Key\nLightType 2\nLightConeAngle 25\nLightEdgeAngle 5\nParentItem 30000012\n";
    let shot = read_layout_2025(text, Path::new("frame.lws")).unwrap();
    let camera = shot.items[&0x30000012];
    let scene = shot.scene;
    assert_eq!(scene.render_camera, Some(camera));
    assert_eq!(scene.render.frame, [1280, 720]);
    let lens = scene.item(camera).unwrap().camera.as_ref().unwrap();
    assert!((lens.focal_length - 0.01458333).abs() < EPS);
    let half = lens.half_tangents(16. / 9.).0;
    assert!((half - (16. / 9.) / 1.944444).abs() < EPS);
    let key = scene.item(shot.items[&0x20000005]).unwrap();
    assert_eq!(key.parent, Some(camera));
    let spot = key.light.as_ref().unwrap();
    assert!((spot.cone_angle.to_degrees() - 50.).abs() < EPS);
    assert!((spot.soft_edge.to_degrees() - 5.).abs() < EPS);
}

#[test]
#[ignore = "Set OPERANDI_LWS_2025_RIG to the generated Phase 0 Rig.lws"]
fn layout_2025_rig_scene_probe() {
    let path = PathBuf::from(std::env::var_os("OPERANDI_LWS_2025_RIG").unwrap());
    let source = fs::read(&path).unwrap();
    let shot = read_layout_2025(&source, &path).unwrap();
    let goal = shot.items[&0x10000001];
    let body = shot.items[&0x10000000];
    let scene = shot.scene;
    assert_eq!(scene.time.current_frame(), 6);
    assert_eq!(scene.animation.rig.pivots[&body].position, DVec3::X);
    assert_eq!(scene.item(body).unwrap().parent, None);
    let setups = 3 * crate::animation::TRANSFORM_CHANNELS.len();
    let ik = scene.animation.rig.pieces.first().unwrap();
    assert_eq!(ik.kind, crate::ik::TWO_BONE);
    assert_eq!(scene.animation.channels.len(), 9 + setups + 1);
    let camera = scene
        .item(shot.items[&0x30000000])
        .unwrap()
        .camera
        .as_ref()
        .unwrap();
    assert_eq!(scene.render.frame, [1280, 720]);
    assert_eq!(
        (camera.focus_distance, camera.dof.f_stop, camera.dof.enable),
        (1., 4., false)
    );
    assert!((camera.focal_length - 0.01458333).abs() < EPS);
    let key_light = scene
        .item(shot.items[&0x20000000])
        .unwrap()
        .light
        .as_ref()
        .unwrap();
    assert_eq!(key_light.kind, LightKind::Directional);
    // Layout's generated default is the decimal record "3.14".
    let relative = key_light.intensity / LightSettings::new(LightKind::Directional).intensity;
    assert!((relative - 314. / 100.).abs() < EPS);
    assert!(scene.item(shot.items[&0x20000001]).unwrap().light.is_none());
    let x = &scene.animation.channels[&ChannelKey::new(goal, "pos.X")].curve;
    assert_eq!(x.keys.len(), 5);
    // Phase 0 SDK position is recorded to six decimal places.
    const SDK_TOLERANCE: f64 = 1e-6;
    for (frame, expected) in [(0, 0.15), (6, 0.386219), (12, 0.6), (24, 0.15)] {
        let posed = evaluate_at(&scene, scene.time.rate.tick_of(frame));
        assert!(
            (posed.item(goal).unwrap().transform.translation.x - expected).abs() < SDK_TOLERANCE
        );
    }
    assert_eq!(fs::read(path).unwrap(), shot.source);
}

#[test]
fn checkpoint_refuses_ambiguous_or_relocated_references() {
    let dir = tempfile::tempdir().unwrap();
    let scenes = dir.path().join("Scenes");
    fs::create_dir(&scenes).unwrap();
    let path = scenes.join("shot.lws");
    let mut obj = Scene::default();
    obj.new_mesh_named(Some("Body".into())).unwrap();
    obj.items[0].mesh = Mesh::box_mesh(DVec3::ZERO, DVec3::ONE, 1).unwrap().into();
    let file = scenes.join("Body.lwo");
    interchange::export(&file, &obj, ExportFormat::Lwo).unwrap();
    let text = b"LWSC\n8\nLoadObjectLayer 1 10000000 Body.lwo\n";
    assert!(read_layout_2025(text, &path).is_ok());
    fs::copy(&file, dir.path().join("Body.lwo")).unwrap();
    assert!(read_layout_2025(text, &path).is_err());
    let relocated = b"LWSC\n8\nLoadObjectLayer 1 10000000 Other/Body.lwo\n";
    assert!(read_layout_2025(relocated, &path).is_err());
}

#[test]
fn nonrepresentable_shear_does_not_replace_a_companion_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("shot.lws");
    let object = path.with_extension("lwo");
    fs::write(&object, b"earlier object").unwrap();
    let mut scene = Scene::default();
    scene.new_mesh_named(Some("Box".into())).unwrap();
    scene.items[0].mesh = Mesh::box_mesh(DVec3::ZERO, DVec3::ONE, 1).unwrap().into();
    scene.items[0].transform.shear.x = 0.5;
    assert!(interchange::export(&path, &scene, ExportFormat::Lws).is_err());
    assert!(!path.exists());
    assert_eq!(fs::read(object).unwrap(), b"earlier object");
}

#[test]
fn horizontal_fit_exports_vertical_zoom_for_multiple_display_aspects() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("camera.lws");
    let mut scene = Scene::default();
    let settings = crate::camera_light::CameraSettings {
        film_fit: FilmFit::Horizontal,
        film_width: 0.036,
        focal_length: 0.035,
        ..Default::default()
    };
    scene.add_camera(settings, Transform::default()).unwrap();
    for frame in [[1280, 720], [960, 720], [720, 720]] {
        scene.render.frame = frame;
        interchange::export(&file, &scene, ExportFormat::Lws).unwrap();
        let after = interchange::import(&file).unwrap().scene;
        assert_eq!(after.render.frame, frame);
        let camera = after.items[0].camera.as_ref().unwrap();
        let aspect = f64::from(frame[0]) / f64::from(frame[1]);
        assert!((camera.film_height - 0.036 / aspect).abs() < EPS);
        assert!((camera.focal_length - 0.035).abs() < EPS);
        assert!((camera.half_tangents(aspect).0 - 0.036 / 0.07).abs() < EPS);
    }
}

fn interval(word: &str, from: f64, to: f64, duration: f64) -> String {
    format!(
        "{word}\n{{ Envelope\n  2\n  Key {from} 0 3 0 0 0 0 0 0\n  Key {to} {duration} 3 0 0 0 0 0 0\n  Behaviors 1 1\n}}\n"
    )
}

#[test]
fn one_key_reset_and_all_six_extrapolations_use_time_in_seconds() {
    for (mode, before, after) in [
        (0, 0., 0.),
        (1, 2., 6.),
        (2, 5., 3.),
        (3, 3., 5.),
        (4, 1., 7.),
        (5, 1., 7.),
    ] {
        let env = interval("Channel 0", 2., 6., 1.)
            .replace("Behaviors 1 1", &format!("Behaviors {mode} {mode}"));
        let text = format!(
            "LWSC\n8\nFirstFrame -24\nLastFrame 48\nCurrentFrame -6\nFramesPerSecond 24\nAddNullObject 10000009 Mover\nObjectMotion\nNumChannels 2\n{env}{}",
            channel(1, 9.).replace("Behaviors 1 1", "Behaviors 0 0")
        );
        let scene = read_layout_2025(text.as_bytes(), Path::new("behavior.lws"))
            .unwrap()
            .scene;
        assert_eq!(scene.time.start, Tick::from_seconds(-1.));
        assert_eq!(scene.time.current_frame(), -6);
        assert_eq!(
            scene.items[0].transform.translation,
            DVec3::new(before, 0., 0.)
        );
        assert_eq!(
            evaluate_at(&scene, Tick::ZERO).items[0]
                .transform
                .translation
                .y,
            9.
        );
        assert_eq!(
            evaluate_at(&scene, Tick::from_seconds(1.25)).items[0]
                .transform
                .translation,
            DVec3::new(after, 0., 0.)
        );
    }
}

#[test]
fn direct_euler_channels_keep_more_than_one_turn_in_a_frame() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("turn.lws");
    let end = 2. * std::f64::consts::TAU;
    let env = interval("Channel 3", 0., end, 1. / 24.);
    let text = format!(
        "LWSC\n8\nFirstFrame 0\nLastFrame 1\nFramesPerSecond 24\nAddNullObject 10000000 Turn\nObjectMotion\nNumChannels 1\n{env}"
    );
    let scene = read_layout_2025(text.as_bytes(), &path).unwrap().scene;
    interchange::export(&path, &scene, ExportFormat::Lws).unwrap();
    let after = interchange::import(&path).unwrap().scene;
    let rotation = &after.animation.channels[&ChannelKey::new(after.items[0].id, "rot.Y")].curve;
    assert_eq!(rotation.keys[1].value, -end);
    assert_eq!(rotation.keys[1].time, scene.time.rate.tick_of(1));
}

#[test]
fn clipped_spot_tracks_keep_the_linear_ramps_between_crossings() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("spot.lws");
    let export = dir.path().join("interchange.lws");
    for prefix in ["Light", ""] {
        let raw = format!(
            "LWSC\n8\nFramesPerSecond 24\nAddLight 20000000\nLightType 2\n{}{}",
            interval(&format!("{prefix}ConeAngle (envelope)"), 4.5, 2., 0.5),
            interval(&format!("{prefix}EdgeAngle (envelope)"), 0.8, 2.5, 0.5),
        );
        let shot = read_layout_2025(raw.as_bytes(), &path).unwrap();
        assert!(shot.notes.iter().any(|n| n.contains("crossing times")));
        let native =
            crate::persistence::decode(&crate::persistence::encode(&shot.scene).unwrap()).unwrap();
        let id = native.items[0].id;
        let cone = &native.animation.channels[&ChannelKey::new(id, "coneAngle")].curve;
        let edge = &native.animation.channels[&ChannelKey::new(id, "softEdge")].curve;
        assert_eq!(cone.keys.len(), 3);
        assert_eq!(edge.keys.len(), 4);
        interchange::export(&export, &native, ExportFormat::Lws).unwrap();
        let back = interchange::import(&export).unwrap().scene;
        for scene in [&native, &back] {
            for n in 0..=48 {
                let u = f64::from(n) / 48.;
                let pose = evaluate_at(scene, Tick::from_seconds(u * 0.5));
                let spot = pose.items[0].light.as_ref().unwrap();
                let half = (4.5 - 2.5 * u).min(std::f64::consts::PI);
                assert!((spot.cone_angle - 2. * half).abs() < EPS);
                assert!((spot.soft_edge - (0.8 + 1.7 * u).min(half)).abs() < EPS);
            }
        }
    }
}

#[test]
fn clipped_cubic_is_reported_and_scene_copy_keeps_the_original_light_block() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("spot.lws");
    let copy = dir.path().join("copy.lws");
    let envelope = interval("LightConeAngle (envelope)", 1.5, 4.5, 0.5)
        .replace(" 3 0 0 0 0 0 0", " 1 0 0 0 0 0 0");
    let raw = format!(
        "LWSC\n8\nAddLight 20000000\nLightMotion\nNumChannels 1\n{}LightType 2\n{envelope}\nPlugin LightHandler 1 SpotLight\n{{ Original\n  Gain 8\n}}\nEndPlugin\n",
        channel(0, 1.)
    );
    fs::write(&path, &raw).unwrap();
    let shot = read_layout_2025(raw.as_bytes(), &path).unwrap();
    assert!(
        shot.notes
            .iter()
            .any(|s| s.contains("Unsupported spot angle limit"))
    );
    let mut scene =
        crate::persistence::decode(&crate::persistence::encode(&shot.scene).unwrap()).unwrap();
    assert!(scene.animation.channels.is_empty());
    assert_eq!(scene.items[0].light.as_ref().unwrap().cone_angle, 3.);
    scene.items[0].transform.translation.x = 2.;
    let report = save_layout_copy(&scene, &path, &copy).unwrap();
    assert_eq!(report.channels, 1);
    assert_eq!(
        fs::read_to_string(copy).unwrap(),
        raw.replacen("Key 1 ", "Key 2 ", 1)
    );
    assert_eq!(fs::read_to_string(path).unwrap(), raw);
}

#[test]
fn animated_lens_intensity_and_spotlight_angles_round_trip_at_frame_six() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("lens.lws");
    let mut text = String::from(
        "LWSC\n8\nFirstFrame 0\nLastFrame 12\nCurrentFrame 6\nFramesPerSecond 24\nAddCamera 30000001\nCameraName Lens\nFrameSize 1280 720\nApertureHeight 0.02\n",
    );
    text.push_str(&interval("ZoomFactor (envelope)", 2., 4., 0.5));
    text.push_str("AddLight 20000000\nLightName Spot\nLightType 2\n");
    text.push_str(&interval("LightIntensity (envelope)", 2., 4., 0.5));
    text.push_str(&interval("LightConeAngle (envelope)", 0.4, 0.8, 0.5));
    text.push_str(&interval("LightEdgeAngle (envelope)", 0.1, 0.2, 0.5));
    let scene = read_layout_2025(text.as_bytes(), &path).unwrap().scene;
    assert_eq!(scene.animation.channels.len(), 4);
    interchange::export(&path, &scene, ExportFormat::Lws).unwrap();
    let back = interchange::import(&path).unwrap().scene;
    for sample in [&scene, &back] {
        let camera = sample.item(sample.render_camera.unwrap()).unwrap();
        let lens = camera.camera.as_ref().unwrap();
        assert!((lens.focal_length - 0.03).abs() < EPS);
        let spot = sample.items.iter().find_map(|i| i.light.as_ref()).unwrap();
        let reference = LightSettings::new(LightKind::Spot).intensity;
        assert!((spot.intensity / reference - 3.).abs() < EPS);
        assert!((spot.cone_angle - 1.2).abs() < EPS);
        assert!((spot.soft_edge - 0.15).abs() < EPS);
        let key = ChannelKey::new(camera.id, "focalLength");
        let curve = &sample.animation.channels[&key].curve;
        assert!((curve.value_at(Tick::from_seconds(0.125)) - 0.025).abs() < EPS);
    }
}

#[test]
fn sampled_animated_pivot_compensates_against_the_written_fixed_position() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("pivot.lws");
    let mut scene = read_layout_2025(pivot_shot().as_bytes(), &path)
        .unwrap()
        .scene;
    let id = scene.items.iter().find(|i| i.name == "Rig").unwrap().id;
    let mut curve = crate::anim_curve::Curve::default();
    scene.time.end = scene.time.rate.tick_of(5);
    curve.set(Tick::ZERO, 1.);
    curve.set(scene.time.end, 3.);
    scene.animation.channels.insert(
        ChannelKey::new(id, "pivot.pos.X"),
        crate::animation::AnimChannel { curve, rest: 1. },
    );
    interchange::export(&path, &scene, ExportFormat::Lws).unwrap();
    let after = interchange::import(&path).unwrap().scene;
    for frame in 0..=5 {
        let t = scene.time.rate.tick_of(frame);
        let before = evaluate_at(&scene, t);
        let posed = evaluate_at(&after, t);
        for item in &before.items {
            let id = posed.items.iter().find(|i| i.name == item.name).unwrap().id;
            assert!(
                before
                    .world_matrix(item.id)
                    .unwrap()
                    .abs_diff_eq(posed.world_matrix(id).unwrap(), EPS)
            );
        }
    }
}

fn generated_span(keys: &str, post: u32) -> (crate::anim_curve::Curve, Vec<String>) {
    let text = format!(
        "LWSC\n8\nAddNullObject 10000000 Goal\nObjectMotion\nNumChannels 1\nChannel 2\n{{ Envelope\n{}\n{keys}\nBehaviors 1 {post}\n}}\n",
        keys.lines().count()
    );
    let shot = read_layout_2025(text.as_bytes(), Path::new("keys.lws")).unwrap();
    let channel = ChannelKey::new(shot.scene.items[0].id, "pos.Z");
    (
        shot.scene.animation.channels[&channel].curve.clone(),
        shot.notes,
    )
}

#[test]
fn tcb_derivatives_follow_elapsed_time_and_independent_in_out_parameters() {
    // The middle key's neighbours are 0.25 and 0.75 s away. The Z
    // reflection negates derivatives as well as values.
    let (curve, notes) = generated_span(
        "Key 1 -0.25 0 0 0 0\nKey 3 0 0 0.5 0.5 -0.5\nKey 7 0.75 0 0 0 0",
        5,
    );
    assert!(notes.iter().any(|n| n.contains("Reconstructed TCB")));
    assert_eq!(curve.segment_slopes(0), (-8., -4.75));
    assert_eq!(curve.segment_slopes(1), (-2.25, -4. / 0.75));
    assert!(curve.keys[1].broken);
    // Cubic Hermite midpoint = mean plus one eighth of the tangent difference.
    let midpoint = -2. + 0.25 * (-8. + 4.75) / 8.;
    assert!((curve.value_at(Tick::from_seconds(-0.125)) - midpoint).abs() < EPS);
    assert_eq!(curve.value_at(Tick::from_seconds(1.5)), -11.);
}

#[test]
fn explicit_tangents_preserve_sign_span_length_and_mixed_interpolation() {
    for shape in [1, 2] {
        let keys = format!("Key 0 0 {shape} 0 2\nKey 1 0.5 {shape} -1 0\nKey 3 0.75 3\nKey 4 1 4");
        let (curve, notes) = generated_span(&keys, 1);
        assert!(notes.iter().any(|n| n.contains("provisional")));
        assert_eq!(curve.segment_slopes(0), (-4., 2.));
        assert_eq!(curve.value_at(Tick::from_seconds(0.25)), -0.875);
        assert_eq!(curve.value_at(Tick::from_seconds(0.625)), -2.);
        assert_eq!(curve.value_at(Tick::from_seconds(0.875)), -3.);
        assert_eq!(curve.value_at(Tick::from_seconds(1.)), -4.);
    }
}

#[test]
fn weighted_bezier_handles_preserve_parametric_time_after_axis_reflection() {
    // Control points (t, v) = (0, 1), (0.25, 3), (0.5, 5), (1, 4).
    // Direct cubic evaluation at u = 0.5 gives t = 0.40625 and v = 3.625.
    let (curve, notes) = generated_span("Key 1 0 5 0 0 0.25 2 0 0\nKey 4 1 5 -0.5 1 0 0 0 0", 1);
    assert!(notes.iter().any(|n| n.contains("Weighted Bezier")));
    assert_eq!(curve.segment_slopes(0), (-8., 2.));
    assert_eq!(
        (curve.keys[0].weight_out, curve.keys[1].weight_in),
        (0.75, 1.5)
    );
    assert!((curve.value_at(Tick::from_seconds(0.40625)) + 3.625).abs() < EPS);
}

#[test]
fn unsupported_or_unrepresentable_handles_are_reported_and_never_clamped() {
    for keys in [
        "Key 1 0 5 0 0 0.25 2\nKey 4 1 5 0 1 0 0",
        "Key 1 0 5 0 0 -0.1 2\nKey 4 1 5 -0.25 1 0 0",
        "Key 1 0 5 0 0 2 2\nKey 4 1 5 -0.25 1 0 0",
        "Key 1 0 1 0 2 7\nKey 4 1 1 2 0 0",
        "Key 1 0 3\nKey 4 1 77",
    ] {
        let (curve, notes) = generated_span(keys, 1);
        assert!(
            notes.iter().any(|n| n.contains("approximated by linear")),
            "{keys}"
        );
        assert_eq!(curve.keys[1].slope_in, Slope::Linear);
        assert_eq!(curve.value_at(Tick::from_seconds(0.5)), -2.5);
    }
}

#[test]
fn focus_distance_and_f_stop_stay_editable_through_native_and_sampled_reopen() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("focus.lws");
    let mut text = String::from(
        "LWSC\n8\nFirstFrame 0\nLastFrame 12\nCurrentFrame 6\nFramesPerSecond 24\nAddCamera 30000000\nCameraName Lens\nZoomFactor 2\nZoomType 1\nFrameSize 1440 1080\nApertureHeight 0.02\nDepthOfField 1\nDiaphragmSides 7\n",
    );
    text.push_str(&interval("FocalDistance (envelope)", 2., 6., 0.5));
    text.push_str(&interval("LensFStop (envelope)", 4., 8., 0.5));
    let shot = read_layout_2025(text.as_bytes(), &path).unwrap();
    assert_eq!(shot.scene.animation.channels.len(), 2);
    let native = crate::persistence::encode(&shot.scene).unwrap();
    let reopened = crate::persistence::decode(&native).unwrap();
    interchange::export(&path, &reopened, ExportFormat::Lws).unwrap();
    let exported = interchange::import(&path).unwrap().scene;
    for scene in [&shot.scene, &reopened, &exported] {
        let id = scene.render_camera.unwrap();
        for (frame, focus, f_stop) in [(0, 2., 4.), (3, 3., 5.), (6, 4., 6.), (12, 6., 8.)] {
            let pose = evaluate_at(scene, scene.time.rate.tick_of(frame));
            let camera = pose.item(id).unwrap().camera.as_ref().unwrap();
            assert!(camera.dof.enable);
            assert_eq!(camera.dof.iris_blades, 7);
            assert!((camera.focus_distance - focus).abs() < EPS);
            assert!((camera.dof.f_stop - f_stop).abs() < EPS);
        }
    }
}

#[test]
fn camera_display_includes_pixel_aspect_and_resolution_multiplier() {
    let source = b"LWSC\n8\nAddCamera 30000000\nApertureHeight 0.024\nResolutionMultiplier 0.5\nZoomFactor 2\nFrameSize 1440 1080\nPixelAspect 1.3333333333333333\n";
    let shot = read_layout_2025(source, Path::new("display.lws")).unwrap();
    assert_eq!(shot.source, source);
    assert!(
        shot.notes
            .iter()
            .any(|n| n.contains("1440 × 1080, pixel aspect 1.333")
                && n.contains("resolution multiplier 0.5")
                && n.contains("960 × 540 square-pixel frame"))
    );
    assert_eq!(shot.scene.render.frame, [960, 540]);
    let c = shot.scene.items[0].camera.as_ref().unwrap();
    assert_eq!((c.resolution.width, c.resolution.height), (960, 540));
    assert_eq!(c.film_fit, FilmFit::Vertical);
    assert!((c.film_width - 0.024 * 16. / 9.).abs() < EPS);
    assert!((c.half_tangents(16. / 9.).0 - 8. / 9.).abs() < EPS);
}

#[test]
fn malformed_or_ambiguous_camera_and_transform_records_are_refused() {
    for bad in [
        "FrameSize 1280 720\nResolutionMultiplier 0",
        "FrameSize 1280 720\nPixelAspect 0",
        "FrameSize 1280 720\nPixelAspect 1e100",
        "FrameSize 1280 720\nResolutionMultiplier 1e-30",
        "ZoomFactor 2\nZoomFactor 3",
        "ApertureHeight -1",
        "RotationOrder 3\nRotationOrder 3",
        "RotationOrder 0",
        "ParentItem 00000000\nParentItem 00000000",
        "PivotPosition 0 0 0 1",
        "PivotRotation 0 0 0\nPivotRotation 0 0 0",
        "CurrentFrame 9223372036854775807",
        "FirstFrame -600000000\nLastFrame 600000000\nFramesPerSecond 24",
    ] {
        let text = format!("LWSC\n8\nAddCamera 30000000\n{bad}\n");
        assert!(
            read_layout_2025(text.as_bytes(), Path::new("bad.lws")).is_err(),
            "{bad}"
        );
    }
}

#[test]
fn unsupported_camera_modes_and_depth_of_field_report_every_approximation() {
    let source = b"LWSC\n8\nAddCamera 30000000\nZoomType 10\nDiaphragmSides 2\nDiaphragmRotation 4\nLensFStop 0.5\nFocalDistance 0\nPlugin CameraHandler 1 UnknownCamera\nCameraName Opaque\nEndPlugin\n";
    let shot = read_layout_2025(source, Path::new("mode.lws")).unwrap();
    for message in [
        "zoom mode",
        "iris blade",
        "iris rotation",
        "f-stop",
        "focal distance",
        "perspective camera",
    ] {
        assert!(shot.notes.iter().any(|n| n.contains(message)), "{message}");
    }
    assert_ne!(shot.scene.items[0].name, "Opaque");
    let camera = shot.scene.items[0].camera.as_ref().unwrap();
    assert_eq!(camera.dof.iris_blades, 0);
    assert_eq!(camera.dof.f_stop, crate::camera_props::F_STOP);
}

#[test]
fn fractional_rates_keep_negative_and_single_frame_ranges_at_exact_ticks() {
    use crate::time_tick::FrameRate;
    for (fps, rate, first, last) in [
        ("23.976", FrameRate::FPS_23_976, -25, 48),
        ("29.97", FrameRate::FPS_29_97, 500_000, 500_000),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("time.lws");
        let text = format!(
            "LWSC\n8\nFramesPerSecond {fps}\nFirstFrame {first}\nLastFrame {last}\nCurrentFrame {first}\nAddNullObject 10000001 Clock\nRotationOrder 3\n"
        );
        let shot = read_layout_2025(text.as_bytes(), &path).unwrap();
        interchange::export(&path, &shot.scene, ExportFormat::Lws).unwrap();
        let exported = interchange::import(&path).unwrap().scene;
        for scene in [&shot.scene, &exported] {
            assert_eq!(scene.time.rate, rate);
            assert_eq!(scene.time.start, rate.tick_of(first));
            assert_eq!(scene.time.end, rate.tick_of(last));
            assert_eq!(scene.time.current, rate.tick_of(first));
        }
    }
}

#[test]
fn falloff_normalization_is_limited_to_measured_light_kinds_regardless_of_record_order() {
    for (kind, expected) in [
        (1, LightFalloff::InverseDistance),
        (2, LightFalloff::InverseDistance),
        (3, LightFalloff::InverseDistanceSquared),
        (4, LightFalloff::InverseDistanceSquared),
    ] {
        let text = format!(
            "LWSC\n8\nAddLight 20000000\nLightFalloffType 3\nLightType {kind}\nLightColor 0.5 0.5 0.5\nColorSpaceLightColor \"Linear\"  \t  \"none\"\n"
        );
        let shot = read_layout_2025(text.as_bytes(), Path::new("falloff.lws")).unwrap();
        let light = shot.scene.items[0].light.as_ref().unwrap();
        assert_eq!(light.falloff, expected);
        assert_eq!(light.color, [0.5; 3]);
    }
}

#[test]
fn ordinary_export_explicitly_disables_directional_falloff() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("directional.lws");
    let source = b"LWSC\n8\nAddLight 20000000\nLightType 0\nLightFalloffType 0\n";
    let shot = read_layout_2025(source, &path).unwrap();
    interchange::export(&path, &shot.scene, ExportFormat::Lws).unwrap();
    let out = fs::read_to_string(&path).unwrap();
    assert!(out.contains("LightType 0\nLightFalloffType 0\n"));
    assert!(out.contains("{ Envelope\n  1\n  Key "));
}

#[test]
fn spot_light_preserves_wide_cones_falloff_and_soft_edge() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("wide.lws");
    let source = b"LWSC\n8\nAddLight 20000000\nLightType 2\nLightFalloffType 3\nLightConeAngle 120\nLightEdgeAngle 5\nLightIntensity 1.5\n";
    let shot = read_layout_2025(source, &path).unwrap();
    interchange::export(&path, &shot.scene, ExportFormat::Lws).unwrap();
    let exported = interchange::import(&path).unwrap().scene;
    for scene in [&shot.scene, &exported] {
        let spot = scene.items[0].light.as_ref().unwrap();
        assert_eq!(spot.kind, LightKind::Spot);
        assert_eq!(spot.falloff, LightFalloff::InverseDistance);
        assert!((spot.cone_angle.to_degrees() - 240.).abs() < EPS);
        assert!((spot.soft_edge.to_degrees() - 5.).abs() < EPS);
        assert!((spot.intensity / LightSettings::new(LightKind::Spot).intensity - 1.5).abs() < EPS);
    }
}

#[test]
fn ordinary_export_preserves_signed_subframe_stepped_and_linear_keys_and_behaviors() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("subframe.lws");
    let text = b"LWSC\n8\nFirstFrame -3\nLastFrame 24\nCurrentFrame 3\nFramesPerSecond 24\nAddNullObject 10000000 Mover\nObjectMotion\nNumChannels 2\nChannel 2\n{ Envelope\n3\nKey 1 -0.0625 3\nKey 5 0.015625 4\nKey 7 0.109375 3\nBehaviors 2 4\n}\nChannel 3\n{ Envelope\n2\nKey -2 0.015625 3\nKey 7 0.109375 3\nBehaviors 5 3\n}\nPivotPosition 0 0 2\n";
    let scene = read_layout_2025(text, &path).unwrap().scene;
    let before = scene.clone();
    let report = interchange::export(&path, &scene, ExportFormat::Lws).unwrap();
    assert_eq!(scene, before);
    assert!(!report.notes.iter().any(|n| n.contains("sampled on frames")));
    let after = interchange::import(&path).unwrap().scene;
    assert_eq!(after.animation.channels.len(), 2);
    for channel in ["pos.Z", "rot.Y"] {
        let curve = |s: &Scene| {
            s.animation.channels[&ChannelKey::new(s.items[0].id, channel)]
                .curve
                .clone()
        };
        assert_eq!(curve(&scene), curve(&after));
    }
    for t in [-0.25, -0.0625, 0., 0.015625, 0.0625, 0.109375, 0.3] {
        let pose = |s: &Scene| {
            evaluate_at(s, Tick::from_seconds(t))
                .world_matrix(s.items[0].id)
                .unwrap()
        };
        assert!(pose(&scene).abs_diff_eq(pose(&after), EPS));
    }
}

#[test]
fn manual_channel_fallback_preserves_other_exact_and_constant_axes() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("mixed.lws");
    let scene = read_layout_2025(keyed(), &path).unwrap().scene;
    let report = interchange::export(&path, &scene, ExportFormat::Lws).unwrap();
    assert!(
        report
            .notes
            .iter()
            .any(|n| n.contains("sampled on frames 0 to 48"))
    );
    let after = interchange::import(&path).unwrap().scene;
    let id = after.items[0].id;
    assert_eq!(after.animation.channels.len(), 3);
    assert_eq!(
        after.animation.channels[&ChannelKey::new(id, "pos.X")]
            .curve
            .keys
            .len(),
        49
    );
    for name in ["pos.Z", "rot.Y"] {
        let original = &scene.animation.channels[&ChannelKey::new(scene.items[0].id, name)].curve;
        assert_eq!(
            &after.animation.channels[&ChannelKey::new(id, name)].curve,
            original
        );
    }
    for frame in 0..=48 {
        let t = scene.time.rate.tick_of(frame);
        let world = |s: &Scene| evaluate_at(s, t).world_matrix(s.items[0].id).unwrap();
        assert!(
            world(&scene).abs_diff_eq(world(&after), EPS),
            "frame {frame}"
        );
    }
}

#[test]
fn direct_camera_light_keys_survive_a_range_longer_than_the_sampling_limit() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("lens.lws");
    let mut text = String::from(
        "LWSC\n8\nFirstFrame 0\nLastFrame 20000\nCurrentFrame 0\nFramesPerSecond 24\nAddCamera 30000001\nCameraName Lens\nFrameSize 1280 720\nApertureHeight 0.02\n",
    );
    text.push_str(&interval("ZoomFactor (envelope)", 2., 4., 0.015625));
    text.push_str("AddLight 20000000\nLightName Spot\nLightType 2\n");
    text.push_str(
        &interval("LightIntensity (envelope)", 2., 4., 700.125)
            .replace("700.125 3", "700.125 4")
            .replace("Behaviors 1 1", "Behaviors 1 2"),
    );
    let scene = read_layout_2025(text.as_bytes(), &path).unwrap().scene;
    let report = interchange::export(&path, &scene, ExportFormat::Lws).unwrap();
    assert!(!report.notes.iter().any(|n| n.contains("sampled on frames")));
    let after = interchange::import(&path).unwrap().scene;
    assert_eq!(after.animation.channels.len(), 2);
    let lens = &after.animation.channels
        [&ChannelKey::new(after.render_camera.unwrap(), "focalLength")]
        .curve;
    assert_eq!(lens.keys.len(), 2);
    assert_eq!(lens.keys[1].time, Tick::from_seconds(0.015625));
    let light = after.items.iter().find(|i| i.light.is_some()).unwrap();
    let power = &after.animation.channels[&ChannelKey::new(light.id, "intensity")].curve;
    assert_eq!(power.keys.len(), 2);
    assert_eq!(power.keys[1].time, Tick::from_seconds(700.125));
    assert_eq!(power.keys[1].slope_in, Slope::Stepped);
    assert_eq!(power.post, Behavior::Repeat);
}

#[test]
fn shifted_reset_exports_the_original_behavior_and_validates_boundary_ticks() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("reset.lws");
    let z = interval("Channel 2", 3., 5., 0.25).replace("Behaviors 1 1", "Behaviors 0 0");
    let text = format!(
        "LWSC\n8\nFirstFrame -1\nLastFrame 7\nCurrentFrame 0\nFramesPerSecond 24\nAddNullObject 10000001 Goal\nObjectMotion\nNumChannels 1\n{z}PivotPosition 0 0 1\n"
    );
    let scene = read_layout_2025(text.as_bytes(), &path).unwrap().scene;
    let report = interchange::export(&path, &scene, ExportFormat::Lws).unwrap();
    assert!(!report.notes.iter().any(|n| n.contains("sampled on frames")));
    let file = fs::read_to_string(&path).unwrap();
    let block = file
        .split("Channel 2\n")
        .nth(1)
        .unwrap()
        .split("Channel 3\n")
        .next()
        .unwrap();
    assert_eq!(block.matches("Key ").count(), 2);
    assert!(block.contains("Behaviors 0 0"));
    let after = interchange::import(&path).unwrap().scene;
    let native = crate::persistence::encode(&scene).unwrap();
    let reopened = crate::persistence::decode(&native).unwrap();
    for s in [&scene, &reopened, &after] {
        let end = Tick::from_seconds(0.25);
        for (time, expected) in [
            (Tick(-1), 0.),
            (Tick::ZERO, -3.),
            (end - Tick(1), -5.),
            (end, 0.),
            (end + Tick(1), 0.),
        ] {
            let pose = evaluate_at(s, time);
            assert!((pose.item_pivot(s.items[0].id).unwrap().z - expected).abs() < EPS);
        }
    }
    for frame in -1..=7 {
        let t = scene.time.rate.tick_of(frame);
        let position = |s: &Scene| evaluate_at(s, t).items[0].transform.translation;
        assert!(position(&scene).abs_diff_eq(position(&after), EPS));
    }
}

#[test]
fn single_key_pivoted_reset_has_exact_boundaries_in_all_up_axes() {
    let env = channel(2, 5.).replace("Behaviors 1 1", "Behaviors 0 0");
    let text = format!(
        "LWSC\n8\nAddNullObject 10000001 Goal\nObjectMotion\nNumChannels 1\n{env}PivotPosition 0 0 -2\n"
    );
    for up_axis in 0..3 {
        let turn = IoOptions {
            up_axis,
            ..Default::default()
        }
        .file_to_scene();
        let shot = read(text.as_bytes(), Path::new("single.lws"), turn, true).unwrap();
        assert!(shot.notes.iter().any(|n| n.contains("one tick")));
        let scene = &shot.scene;
        let curve = &scene.animation.channels.values().next().unwrap().curve;
        assert_eq!(curve.keys.len(), 3);
        for (time, z) in [(Tick(-1), 0.), (Tick::ZERO, -5.), (Tick(1), 0.)] {
            let pose = evaluate_at(scene, time);
            assert_eq!(
                pose.item_pivot(scene.items[0].id).unwrap(),
                turn * DVec3::Z * z
            );
        }
    }
}

#[test]
fn opposite_repeat_keeps_its_period_and_the_exact_pivot_reset() {
    let env = interval("Channel 0", 3., 5., 0.25).replace("Behaviors 1 1", "Behaviors 0 2");
    let text = format!(
        "LWSC\n8\nAddNullObject 10000001 Goal\nObjectMotion\nNumChannels 1\n{env}PivotPosition 1 0 0\n"
    );
    let shot = read_layout_2025(text.as_bytes(), Path::new("loop.lws")).unwrap();
    assert!(!shot.notes.iter().any(|n| n.contains("loop length")));
    let curve = &shot.scene.animation.channels.values().next().unwrap().curve;
    assert_eq!((curve.keys.len(), curve.post), (2, Behavior::Repeat));
    assert_eq!(curve.value_at(Tick(-1)), -1.);
    assert_eq!(curve.value_at(Tick::from_seconds(0.25)), 2.);
    assert_eq!(curve.value_at(Tick::from_seconds(250.125)), 3.);
}

#[test]
fn duplicate_timeline_or_ambiguous_envelope_records_are_refused() {
    let header = "LWSC\n8\nAddNullObject 10000000 Bad\n";
    for word in [
        "FramesPerSecond",
        "FirstFrame",
        "LastFrame",
        "CurrentFrame",
        "CurrentCamera",
    ] {
        let text = format!("{header}{word} 1\n{word} 2\n");
        assert!(
            read_layout_2025(text.as_bytes(), Path::new("duplicate.lws")).is_err(),
            "{word}"
        );
    }
    for envelope in [
        "{ Envelope extra\n1\nKey 1 0 3\n}",
        "{ Envelope\n1\nKey 1 0 3\n} extra",
        "{ Envelope\n1\nKey 1 0 3\nBehaviors 1 1\nBehaviors 1 1\n}",
        "{ Envelope\n1\nKey 1 0 3\n}\nChannel 0\n{ Envelope\n1\nKey 1 0 3\n}",
    ] {
        let text = format!("{header}ObjectMotion\nNumChannels 1\nChannel 0\n{envelope}\n");
        assert!(
            read_layout_2025(text.as_bytes(), Path::new("duplicate.lws")).is_err(),
            "{envelope}"
        );
    }
}
