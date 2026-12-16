//! Independent measured times on the short first span and a second frame rate.
use super::*;
use crate::anim_curve::BezierTime;
use crate::animation::ChannelKey;
use crate::{Scene, persistence};

fn source(fps: u32, shape: u32, params: [&str; 3]) -> String {
    let [a, b, c] = params;
    let middle = 4. / f64::from(fps);
    let end = 18. / f64::from(fps);
    format!(
        "LWSC\n8\nFramesPerSecond {fps}\nFirstFrame -2\nLastFrame 22\nCurrentFrame 0\n\
         AddNullObject 10000001 Null\nObjectMotion\nNumChannels 1\nChannel 0\n{{ Envelope\n3\n\
         Key -1 0 {shape} {a}\nKey 2.5 {middle} {shape} {b}\nKey 0.75 {end} {shape} {c}\n\
         Behaviors 5 5\n}}\n"
    )
}

fn read_scene(shot: &str) -> Scene {
    read_layout_2025(shot.as_bytes(), Path::new("generated.lws"))
        .unwrap()
        .scene
}

fn channel(scene: &Scene) -> ChannelKey {
    ChannelKey::new(scene.items[0].id, "pos.X")
}

fn compare(scene: &Scene, expected: &[(i64, f64)]) {
    let curve = &scene.animation.channels[&channel(scene)].curve;
    for &(frame, value) in expected {
        let got = curve.value_at(scene.time.rate.tick_of(frame));
        assert!(
            (got - value).abs() < 5e-7,
            "frame {frame} got {got} vs {value}"
        );
    }
}

#[test]
fn full_hermite_controls_normalize_by_both_neighbours_and_leave_other_slots_out() {
    let params = ["0 0 0 0 0.675 0", "0 0 0 -0.8 -1.2 0", "0 0 0 1.75 0 0"];
    for shape in [1, 2] {
        let scene = read_scene(&source(24, shape, params));
        compare(
            &scene,
            &[
                (-2, -1.352452397),
                (1, -0.35002774),
                (2, 0.856456816),
                (3, 2.009712934),
                (7, 2.106790304),
                (11, 1.289687395),
                (16, 0.647026181),
                (22, 1.247636557),
            ],
        );
        let c = &scene.animation.channels[&channel(&scene)].curve;
        let mid = c.key_at(scene.time.rate.tick_of(4)).unwrap();
        assert!((c.slope(mid, true) + 0.8 / 0.75).abs() < 1e-12);
        assert!((c.slope(mid, false) + 1.2 / 0.75).abs() < 1e-12);
    }
    let empty = read_scene(&source(24, 1, ["0 0 0 0 0 0"; 3]));
    for slots in ["0 0 1.25 0 0 0", "0 0 0 0 0 -1.3"] {
        let ignored = read_scene(&source(24, 1, [slots; 3]));
        assert_eq!(ignored.animation.channels, empty.animation.channels);
    }
}

fn weighted() -> String {
    source(
        30,
        5,
        [
            "0 0 0.0125 0.115 0 0",
            "-0.084 -0.1 0.22 -0.535 0 0",
            "-0.0625 0.2 0 0 0 0",
        ],
    )
}

fn version(scene: &Scene) -> u64 {
    let json: serde_json::Value =
        serde_json::from_slice(&persistence::encode(scene).unwrap()).unwrap();
    json["version"].as_u64().unwrap()
}

#[test]
fn layout_weighted_time_matches_30fps_before_and_after_reopen() {
    let scene = read_scene(&weighted());
    let encoded = persistence::encode(&scene).unwrap();
    let reopened = persistence::decode(&encoded).unwrap();
    for s in [&scene, &reopened] {
        compare(
            s,
            &[
                (-2, -1.830839276),
                (1, 0.484452844),
                (2, 1.639966369),
                (3, 2.278744221),
                (7, 2.219548225),
                (11, 1.74227488),
                (16, 1.025085211),
                (22, 0.320846528),
            ],
        );
    }
    let mut native = scene.animation.channels[&channel(&scene)].curve.clone();
    for key in &mut native.keys {
        key.bezier_time_in = BezierTime::Precise;
    }
    // Lock the old native solve to an independent parametric evaluation.
    let x = native.value_at(scene.time.rate.tick_of(2));
    assert!((x - 1.639966368675232).abs() > 2e-5);
    assert!((x - precise_midpoint()).abs() < 1e-12);
}

fn precise_midpoint() -> f64 {
    let cubic = |points: [f64; 4], u: f64| {
        let mut p = points;
        for n in (1..4).rev() {
            for i in 0..n {
                p[i] = p[i] * (1. - u) + p[i + 1] * u;
            }
        }
        p[0]
    };
    let (mut left, mut right) = (0., 1.);
    for _ in 0..64 {
        let u = (left + right) / 2.;
        if cubic([0., 0.0125, 4. / 30. - 0.084, 4. / 30.], u) < 2. / 30. {
            left = u;
        } else {
            right = u;
        }
    }
    cubic([-1., -0.885, 2.4, 2.5], (left + right) / 2.)
}

#[test]
fn weighted_solver_is_optional_versioned_and_checked_for_hidden_curves() {
    let mut scene = read_scene(&weighted());
    assert_eq!(version(&scene), 135);
    let mut doc: serde_json::Value =
        serde_json::from_slice(&persistence::encode(&scene).unwrap()).unwrap();
    doc["version"] = 134.into();
    let error = persistence::decode(&serde_json::to_vec(&doc).unwrap()).unwrap_err();
    assert!(error.contains("Weighted time interpolation"));
    let channel = channel(&scene);
    let weighted = scene.animation.channels[&channel].curve.clone();
    for key in &mut scene
        .animation
        .channels
        .get_mut(&channel)
        .unwrap()
        .curve
        .keys
    {
        key.bezier_time_in = BezierTime::Precise;
    }
    let native = persistence::encode(&scene).unwrap();
    assert!(version(&scene) < 135);
    assert!(
        !std::str::from_utf8(&native)
            .unwrap()
            .contains("bezier_time_in")
    );
    let reopened = persistence::decode(&native).unwrap();
    assert_eq!(reopened.animation.channels, scene.animation.channels);
    scene.animation.shadows.insert(channel, weighted);
    assert_eq!(version(&scene), 135);
}

#[test]
fn layout_repeat_preserves_both_authored_keys_and_versions_only_the_affected_file() {
    use crate::time_tick::Tick;
    let raw = "LWSC\n8\nFramesPerSecond 24\nAddNullObject 10000000 Loop\nObjectMotion\nNumChannels 1\nChannel 0\n{ Envelope\n  2\n  Key 2 0 3 0 0 0 0 0 0\n  Key 4 0.5 3 0 0 0 0 0 0\n  Behaviors 2 2\n}\n";
    let mut scene = read_scene(raw);
    let id = channel(&scene);
    let period = Tick::from_seconds(0.5);
    let imported = scene.animation.channels[&id].curve.clone();
    assert_eq!(version(&scene), 136);
    let bytes = persistence::encode(&scene).unwrap();
    let reopened = persistence::decode(&bytes).unwrap();
    assert_eq!(reopened.animation.channels[&id].curve, imported);
    assert_eq!(imported.keys[1].value, 4.);
    for t in [-period.0, 0, period.0, period.0 * 2] {
        assert_eq!(imported.value_at(Tick(t)), 2.);
    }
    assert!(imported.value_at(period - Tick(1)) > 3.999);
    assert_eq!(imported.value_at(Tick(period.0 / 2)), 3.);
    let mut doc: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    doc["version"] = 135.into();
    let error = persistence::decode(&serde_json::to_vec(&doc).unwrap()).unwrap_err();
    assert!(error.contains("Layout endpoint timing"));

    // A document saved by the earlier reader has no endpoint metadata.
    // Never reinterpret those native curves just because they use Repeat.
    scene
        .animation
        .channels
        .get_mut(&id)
        .unwrap()
        .curve
        .layout_boundary = None;
    let legacy = persistence::encode(&scene).unwrap();
    assert!(version(&scene) < 136);
    assert!(
        !std::str::from_utf8(&legacy)
            .unwrap()
            .contains("layout_boundary")
    );
    let mut older: serde_json::Value = serde_json::from_slice(&legacy).unwrap();
    older["version"] = 135.into();
    let reopened = persistence::decode(&serde_json::to_vec(&older).unwrap()).unwrap();
    let curve = &reopened.animation.channels[&id].curve;
    assert_eq!(curve.value_at(period), 4.);
    assert_eq!(curve.value_at(Tick(-period.0)), 4.);
    assert!(version(&reopened) < 136);

    scene.animation.shadows.insert(id.clone(), imported);
    assert_eq!(version(&scene), 136);
    scene
        .animation
        .shadows
        .get_mut(&id)
        .unwrap()
        .layout_boundary
        .as_mut()
        .unwrap()
        .reset_value = f64::NAN;
    assert!(persistence::encode(&scene).is_err());
    assert!(version(&read_scene(&raw.replace("Behaviors 2 2", "Behaviors 1 1"))) < 136);
}

#[test]
fn precise_defaults_have_no_native_field() {
    let mut k = crate::anim_curve::Key::new(crate::time_tick::Tick::ZERO, 5.);
    let json = serde_json::to_string(&k).unwrap();
    assert!(!json.contains("bezier_time"));
    assert_eq!(k.bezier_time_in, BezierTime::Precise);
    k.bezier_time_in = BezierTime::Layout2025;
    assert_ne!(json, serde_json::to_string(&k).unwrap());
}
