//! Generated scalar probes checked in a separate Layout 2025.0.5 session.
//! LWItemInfo.param(LWIP_W_POSITION, frame / 24.0) reports f32 metres.
use super::*;
use crate::animation::{self, ChannelKey};
use crate::time_tick::Tick;
use std::fs;

const FRAMES: [i64; 11] = [-2, 0, 2, 4, 6, 8, 12, 16, 20, 24, 28];
const TCB: [f64; 11] = [
    -0.069109596,
    0.25,
    0.64242882,
    1.1029923,
    1.5120596,
    1.75,
    1.3148884,
    0.62720221,
    -0.061585017,
    -0.5,
    -0.73024035,
];
const FLAT: [f64; 11] = [
    0.24812709,
    0.25,
    0.484375,
    1.,
    1.515625,
    1.75,
    1.3984375,
    0.625,
    -0.1484375,
    -0.5,
    -0.50140548,
];
const WEIGHTED: [f64; 11] = [
    -0.81175035,
    0.25,
    0.93245161,
    1.3176135,
    1.5772167,
    1.75,
    1.0219953,
    0.30694968,
    -0.23594452,
    -0.5,
    -0.60047358,
];
const INPUT: [&str; 3] = [
    "0.2 0.15 -0.25 0 0.875 0",
    "-0.25 -0.3 0.2 0.675 -0.8 0",
    "0.15 0.4 -0.2 -1.65 0 0",
];
const RETURNED: [&str; 3] = [
    "0.2 0.15 -0.25 0 1.2739383846794339 0",
    "-0.25 -0.3 0.2 0.45 -0.9000000000000004 0",
    "0.15 0.4 -0.2 -0.9176176593086214 0 0",
];

fn text(shape: usize, [a, b, c]: [&str; 3]) -> String {
    format!(
        "LWSC\n8\nFramesPerSecond 24\nFirstFrame -2\nLastFrame 28\nCurrentFrame 0\n\
         AddNullObject 10000000 Probe\nObjectMotion\nNumChannels 1\nChannel 0\n{{ Envelope\n3\n\
         Key 0.25 0 {shape} {a}\nKey 1.75 0.3333333333333333 {shape} {b}\n\
         Key -0.5 1 {shape} {c}\nBehaviors 5 5\n}}\n"
    )
}

fn compare(scene: &Scene, id: u64, expected: [f64; 11]) {
    for (frame, answer) in FRAMES.into_iter().zip(expected) {
        let pose = animation::evaluate_at(scene, scene.time.rate.tick_of(frame));
        let x = pose.world_matrix(id).unwrap().w_axis.x;
        assert!(
            (x - answer).abs() < 5e-7,
            "frame {frame}, expected {answer}, got {x}"
        );
    }
}

fn generated(shot: &str, expected: [f64; 11]) {
    let read = read_layout_2025(shot.as_bytes(), Path::new("probe.lws")).unwrap();
    let native = crate::persistence::encode(&read.scene).unwrap();
    let reopened = crate::persistence::decode(&native).unwrap();
    let id = read.items[&0x10000000];
    compare(&read.scene, id, expected);
    compare(&reopened, id, expected);
}

#[test]
fn tcb_parameters_drive_both_raw_and_resaved_controls() {
    for params in [INPUT, RETURNED] {
        generated(&text(0, params), TCB);
    }
}

#[test]
fn full_hermite_and_legacy_bezier_with_zero_tangents_are_flat_inside() {
    generated(
        &text(
            1,
            ["0 1.9 0 0 0 0", "0.425 -0.675 0 0 0 0", "-2.25 0 0 0 0 0"],
        ),
        FLAT,
    );
    let b = ["0 0.625 0 0 0 0", "2.1 -2.3 0 0 0 0", "-0.35 0 0 0 0 0"];
    // A SaveSceneCopy in Layout normalized the shape tag from 2 to 1.
    for shape in [2, 1] {
        generated(&text(shape, b), FLAT);
    }
}

#[test]
fn asymmetric_weighted_tangents_match_interior_and_linear_tails() {
    generated(
        &text(
            5,
            [
                "0 0 0.0625 0.8 0 0",
                "-0.125 -0.2 0.2 -0.8 0 0",
                "-0.25 0.15 0 0 0 0",
            ],
        ),
        WEIGHTED,
    );
}

#[test]
fn selected_time_slide_keeps_only_the_three_authored_rows() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("source.lws");
    let destination = dir.path().join("copy.lws");
    let raw = text(0, INPUT);
    fs::write(&source, raw.as_bytes()).unwrap();
    let original = read_layout_2025(raw.as_bytes(), &source).unwrap();
    let id = original.items[&0x10000000];
    let mut scene = original.scene.clone();
    let channel = ChannelKey::new(id, "pos.X");
    let shift = Tick::from_seconds(0.125);
    for key in &mut scene
        .animation
        .channels
        .get_mut(&channel)
        .unwrap()
        .curve
        .keys
    {
        key.time = key.time + shift;
    }
    animation::repose(&mut scene);
    scene.select_item(Some(id));
    let report = save_layout_copy(&scene, &source, &destination).unwrap();
    assert_eq!(report.channels, 1);
    let copy = fs::read_to_string(&destination).unwrap();
    assert_eq!(copy.matches("Key ").count(), 3);
    assert!(INPUT.iter().all(|control| copy.contains(control)));
    assert_eq!(raw, fs::read_to_string(&source).unwrap());
    let reopened = read_layout_2025(copy.as_bytes(), &destination).unwrap();
    for (frame, answer) in FRAMES.into_iter().zip(TCB) {
        let time = scene.time.rate.tick_of(frame) + shift;
        assert!(
            (reopened.scene.animation.channels[&channel]
                .curve
                .value_at(time)
                - answer)
                .abs()
                < 1e-5
        );
    }
}

#[test]
fn edited_linear_support_or_dropped_endpoint_never_reaches_a_scene_copy() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("source.lws");
    let destination = dir.path().join("copy.lws");
    let raw = text(0, INPUT);
    fs::write(&source, raw.as_bytes()).unwrap();
    let original = read_layout_2025(raw.as_bytes(), &source).unwrap();
    let id = original.items[&0x10000000];
    let channel = ChannelKey::new(id, "pos.X");
    for change in 0..4 {
        let mut scene = original.scene.clone();
        let curve = &mut scene.animation.channels.get_mut(&channel).unwrap().curve;
        assert_eq!(curve.keys.len(), 5);
        match change {
            0 => curve.keys[0].value += 1.,
            1 => curve.keys[4].manual_in -= 0.25,
            2 => curve.keys[0].time = curve.keys[0].time - Tick(1),
            _ => {
                curve.keys.pop();
            }
        }
        animation::repose(&mut scene);
        scene.select_item(Some(id));
        assert!(save_layout_copy(&scene, &source, &destination).is_err());
        assert!(!destination.exists());
        assert_eq!(fs::read_to_string(&source).unwrap(), raw);
    }
}

#[test]
fn retain_loop_length_or_unmeasured_rate_without_extra_keys() {
    let control = text(0, INPUT);
    for raw in [
        control.replace("Behaviors 5 5", "Behaviors 2 5"),
        control.replace("Behaviors 5 5", "Behaviors 5 3"),
        control.replace("FramesPerSecond 24", "FramesPerSecond 48"),
    ] {
        let read = read_layout_2025(raw.as_bytes(), Path::new("curve.lws")).unwrap();
        let id = read.items[&0x10000000];
        let curve = &read.scene.animation.channels[&ChannelKey::new(id, "pos.X")].curve;
        assert_eq!(curve.keys.len(), 3);
        assert_eq!(curve.keys[0].time, Tick::ZERO);
        assert_eq!(curve.keys[2].time, Tick::from_seconds(1.));
        assert!(
            read.notes
                .iter()
                .any(|s| s.contains("native endpoint slope"))
        );
    }
}
