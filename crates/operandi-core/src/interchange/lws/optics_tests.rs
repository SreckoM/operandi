//! Camera framing and spotlight measurements from generated LWSC 8 files.
//! SDK focal length is in mm. The other distances are in metres.
use super::*;
use crate::camera_light::{CameraSettings, LightFalloff};
use crate::{animation, persistence};
use serde_json::Value;
use std::fs;

const FRAMES: [i64; 7] = [0, 3, 6, 9, 12, 18, 24];
// Account for saved six-digit settings and SDK float precision.
const EPS: f64 = 5e-7;

fn number(value: &Value) -> f64 {
    let result = value.as_f64().expect("Missing SDK number");
    assert!(result.is_finite());
    result
}

fn check_camera(c: &CameraSettings, sdk: &Value, multiplier: f64) -> f64 {
    let resolution = &sdk["resolution"];
    let width = number(&resolution[0]);
    let height = number(&resolution[1]);
    let aspect = number(&sdk["pixelAspect"]);
    assert_eq!(sdk["usingGlobalResolution"], 0);
    assert!(c.resolution.enable);
    assert_eq!(
        c.resolution.width,
        (width * multiplier * aspect).round() as u32
    );
    assert_eq!(c.resolution.height, (height * multiplier).round() as u32);
    let display = f64::from(c.resolution.width) / f64::from(c.resolution.height);
    let (horizontal, vertical) = c.half_tangents(display);
    let field = &sdk["fovAngles"];
    let dx = (2. * horizontal.atan() - number(&field[0])).abs();
    let dy = (2. * vertical.atan() - number(&field[1])).abs();
    assert!(dx.max(dy) < EPS);
    let film = &sdk["filmSize"];
    assert!((c.film_width - number(&film[0])).abs() < 1e-8);
    assert!((c.film_height - number(&film[1])).abs() < 1e-8);
    assert!((1. / vertical - number(&sdk["zoomFactor"])).abs() < EPS);
    assert!((c.focal_length * 1000. - number(&sdk["focalLength"])).abs() < 5e-6);
    assert!((c.focus_distance - number(&sdk["focalDistance"])).abs() < EPS);
    assert!((c.dof.f_stop - number(&sdk["fStop"])).abs() < EPS);
    assert!(c.dof.enable);
    assert_eq!(c.dof.iris_blades, 6);
    dx.max(dy)
}

fn check_light(l: &LightSettings, sdk: &Value, srgb: bool) -> f64 {
    assert_eq!(
        l.kind,
        match sdk["type"].as_u64().unwrap() {
            0 => LightKind::Directional,
            1 => LightKind::Point,
            2 => LightKind::Spot,
            _ => panic!("Unexpected light type"),
        }
    );
    let mut max = 0_f64;
    let intensity = l.intensity / LightSettings::new(l.kind).intensity;
    assert!((intensity - number(&sdk["intensity"])).abs() < EPS);
    for (i, component) in l.color.into_iter().enumerate() {
        let raw = number(&sdk["rawColor"][i]);
        let color = number(&sdk["color"][i]);
        if srgb {
            // All three channels in this generated control are above
            // the sRGB linear toe.
            assert!(raw > 0.04045);
            assert!((component - ((raw + 0.055) / 1.055).powf(2.4)).abs() < EPS);
        } else {
            assert!((component - raw).abs() < EPS);
        }
        max = max.max((component * intensity - color).abs());
    }
    assert!(max < EPS);
    if l.kind != LightKind::Directional {
        assert_eq!(
            l.falloff,
            match sdk["falloff"].as_u64().unwrap() {
                0 => LightFalloff::None,
                1 => LightFalloff::InverseDistance,
                _ => panic!("Unexpected falloff code"),
            }
        );
    }
    if l.kind == LightKind::Spot {
        let angles = &sdk["coneAngles"];
        assert!((l.cone_angle / 2. - number(&angles[0])).abs() < EPS);
        assert!((l.soft_edge - number(&angles[1])).abs() < EPS);
    }
    max
}

type Measurement<'a> = (&'a str, &'a str, &'a str, i64, &'a str, Value, f64);

fn check_sdk(shot: &LayoutShot<'_>, log: &str, file: &str) {
    let native = persistence::decode(&persistence::encode(&shot.scene).unwrap()).unwrap();
    let mut seen = BTreeSet::new();
    let mut fov = 0_f64;
    let mut color = 0_f64;
    for line in log.lines() {
        let (filename, name, id, frame, kind, sdk, rate): Measurement<'_> =
            serde_json::from_str(line).unwrap();
        assert_eq!((filename, rate), (file, 24.));
        let id = u32::from_str_radix(id, 16).unwrap();
        assert!(FRAMES.contains(&frame) && seen.insert((id, frame)));
        for scene in [&shot.scene, &native] {
            assert_eq!(scene.time.rate.as_f64(), rate);
            let pose = animation::evaluate_at(scene, scene.time.rate.tick_of(frame));
            let item = pose.item(shot.items[&id]).unwrap();
            assert_eq!(layout_item_id(item), Some(id));
            assert_eq!(item.name, name);
            assert_eq!(item.parent, Some(shot.items[&0x10000000]));
            match kind {
                "camera" => {
                    let scale = if name == "WidePixels" && file == "14-lens-lights.lws" {
                        0.5
                    } else {
                        1.
                    };
                    fov = fov.max(check_camera(item.camera.as_ref().unwrap(), &sdk, scale));
                }
                "light" => {
                    color = color.max(check_light(
                        item.light.as_ref().unwrap(),
                        &sdk,
                        file == "15-spot-units.lws",
                    ))
                }
                _ => panic!("Unknown measurement {kind}"),
            }
        }
    }
    assert_eq!(seen.len(), 6 * FRAMES.len());
    println!(
        "{file} {} SDK records, max field error {fov:.9e} rad and RGB error {color:.9e}",
        seen.len()
    );
}

// Move the parent in a private duplicate. Every light and camera record
// must survive verbatim, including the raw (unclipped) angle controls.
fn copy_parent(shot: &LayoutShot<'_>, file: &str) {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join(file);
    let target = dir.path().join("shifted.lws");
    fs::write(&source, shot.source).unwrap();
    let mut scene = persistence::decode(&persistence::encode(&shot.scene).unwrap()).unwrap();
    let id = shot.items[&0x10000000];
    scene.select_item(Some(id));
    scene.item_mut(id).unwrap().transform.translation.x += 0.5;
    assert_eq!(
        save_layout_copy(&scene, &source, &target).unwrap().channels,
        1
    );
    let next = fs::read(&target).unwrap();
    let before = std::str::from_utf8(shot.source).unwrap();
    let after = std::str::from_utf8(&next).unwrap();
    let (start, _) = before.split_once("ObjectMotion").unwrap();
    let expected = before[start.len()..].replacen("Key 0 ", "Key 0.5 ", 1);
    assert_eq!(after, format!("{start}{expected}"));
    let back = read_layout_2025(&next, &target).unwrap();
    assert_eq!(back.scene.render_camera, scene.render_camera);
    assert_eq!(back.scene.animation.channels, scene.animation.channels);
    assert_eq!(fs::read(&source).unwrap(), shot.source);
}

fn inspect(folder: &str, file: &str) {
    let capture = PathBuf::from(std::env::var_os("OPERANDI_LWS_2025_CAPTURE").unwrap());
    let root = capture.with_file_name(folder);
    let qa = PathBuf::from(std::env::var_os("OPERANDI_LWS_2025_WORLD").unwrap());
    let log = fs::read_to_string(qa.join(format!("phase4-{folder}.jsonl"))).unwrap();
    for path in [root.join(file), root.join("returns").join(file)] {
        let bytes = fs::read(&path).unwrap();
        let shot = read_layout_2025(&bytes, &path).unwrap();
        println!("{}", path.display());
        if matches!(folder, "lead-08" | "lead-12") {
            // SDK selection changed CurrentCamera in the Layout copy.
            let (active, size) = if path.parent() == Some(&root) {
                (0x30000001, [960, 540])
            } else {
                (0x30000002, [960, 720])
            };
            assert_eq!(shot.scene.render_camera, Some(shot.items[&active]));
            assert_eq!(shot.scene.render.frame, size);
        }
        check_sdk(&shot, &log, file);
        copy_parent(&shot, file);
    }
}

#[test]
#[ignore = "Set OPERANDI_LWS_2025_CAPTURE to lead-01 and OPERANDI_LWS_2025_WORLD to the SDK logs"]
fn measured_camera_and_light_settings_after_native_and_layout_resave() {
    inspect("lead-08", "14-lens-lights.lws");
}

#[test]
#[ignore = "Set OPERANDI_LWS_2025_CAPTURE to lead-01 and OPERANDI_LWS_2025_WORLD to the SDK logs"]
fn measured_angle_units_falloff_and_srgb_after_native_and_layout_resave() {
    inspect("lead-09", "15-spot-units.lws");
}

#[test]
#[ignore = "Set OPERANDI_LWS_2025_CAPTURE to lead-01 and OPERANDI_LWS_2025_WORLD to the SDK logs"]
fn ordinary_export_camera_and_light_controls_after_native_and_layout_resave() {
    inspect("lead-12", "18-lens-8.lws");
    inspect("lead-13", "19-spot-8.lws");
}

type TimedReading<'a> = (&'a str, &'a str, &'a str, f64, &'a str, Value, f64);

fn long_keys(scene: &Scene, shot: &LayoutShot<'_>, log: &str) {
    use crate::animation::ChannelKey;
    use crate::time_tick::Tick;
    assert_eq!(scene.time.rate.as_f64(), 24.);
    assert_eq!(scene.time.end, scene.time.rate.tick_of(20_000));
    for (layout, name, time) in [
        (0x20000000, "intensity", 700.125),
        (0x30000000, "focalLength", 0.015625),
    ] {
        let channel = &scene.animation.channels[&ChannelKey::new(shot.items[&layout], name)];
        let keys = &channel.curve.keys;
        assert_eq!(keys.len(), 2);
        assert_eq!(keys[0].time, Tick::ZERO);
        assert_eq!(keys[1].time, Tick::from_seconds(time));
        if layout == 0x20000000 {
            let unit = LightSettings::new(LightKind::Directional).intensity;
            assert_eq!((keys[0].value, keys[1].value), (2. * unit, 4. * unit));
        }
    }
    let mut seen = BTreeSet::new();
    for line in log.lines() {
        let (file, name, id, frame, kind, sdk, rate): TimedReading<'_> =
            serde_json::from_str(line).unwrap();
        assert_eq!((file, rate), ("22-long-keys.lws", 24.));
        let id = u32::from_str_radix(id, 16).unwrap();
        let time = Tick::from_seconds(frame / rate);
        assert!(seen.insert((id, time)));
        let pose = animation::evaluate_at(scene, time);
        let item = pose.item(shot.items[&id]).unwrap();
        assert_eq!(item.name, name);
        match kind {
            "camera" => {
                let c = item.camera.as_ref().unwrap();
                assert!((c.focal_length * 1000. - number(&sdk["focalLength"])).abs() < 5e-6);
                assert!(
                    (2. * c.focal_length / c.film_height - number(&sdk["zoomFactor"])).abs() < EPS
                );
            }
            "light" => {
                assert_eq!(sdk["falloff"], 0);
                check_light(item.light.as_ref().unwrap(), &sdk, false);
            }
            _ => panic!("Unknown measurement {kind}"),
        }
    }
    assert_eq!(seen.len(), 22);
    assert!(seen.contains(&(0x20000000, Tick::from_seconds(700.125))));
    assert!(seen.contains(&(0x30000000, Tick::from_seconds(0.0078125))));
}

#[test]
#[ignore = "Set OPERANDI_LWS_2025_CAPTURE to lead-01 and OPERANDI_LWS_2025_WORLD to the SDK logs"]
fn ordinary_export_repeating_light_and_subframe_lens_after_twenty_thousand_frames() {
    let root = PathBuf::from(std::env::var_os("OPERANDI_LWS_2025_CAPTURE").unwrap())
        .with_file_name("lead-16");
    let qa = PathBuf::from(std::env::var_os("OPERANDI_LWS_2025_WORLD").unwrap());
    let log = fs::read_to_string(qa.join("phase4-lead-16.jsonl")).unwrap();
    for folder in [root.clone(), root.join("returns")] {
        let path = folder.join("22-long-keys.lws");
        let bytes = fs::read(&path).unwrap();
        let shot = read_layout_2025(&bytes, &path).unwrap();
        let native = persistence::decode(&persistence::encode(&shot.scene).unwrap()).unwrap();
        long_keys(&shot.scene, &shot, &log);
        long_keys(&native, &shot, &log);
    }
}
