//! Text integrity and interpolation checks for adjacent shape pairs.
use super::*;
use crate::persistence;

const TIMES: [&str; 4] = ["0", "0.16666666666666666", "0.75", "1"];
const VALUES: [&str; 4] = ["-1", "2.5", "0.75", "2"];

fn controls(shape: usize, index: usize) -> &'static str {
    match shape {
        0 => [
            "0.2 0.15 -0.25 0 0 0",
            "-0.25 -0.3 0.2 0 0 0",
            "0.15 0.4 -0.2 0 0 0",
            "0.05 -0.175 0.125 0 0 0",
        ][index],
        1 | 2 => [
            "0 0 0 0 0.675 0",
            "0 0 0 -0.8 -1.2 0",
            "0 0 0 1.75 0.4 0",
            "0 0 0 -0.6 0 0",
        ][index],
        3 | 4 => "0 0 0 0 0 0",
        5 => [
            "0 0 0.0125 0.115 0 0",
            "-0.084 -0.1 0.22 -0.535 0 0",
            "-0.0625 0.2 0.075 0.18 0 0",
            "-0.05 -0.175 0 0 0 0",
        ][index],
        _ => unreachable!(),
    }
}

fn text(left: usize, right: usize) -> String {
    let mut result = String::from(
        "LWSC\n8\nFramesPerSecond 24\nFirstFrame 0\nLastFrame 24\nCurrentFrame 0\n\
        AddNullObject 10000000 Mixed\nObjectMotion\nNumChannels 2\nChannel 0\n{ Envelope\n  4\n",
    );
    for (i, shape) in [left, left, right, right].into_iter().enumerate() {
        result.push_str(&format!(
            "  Key {} {} {shape} {}\n",
            VALUES[i],
            TIMES[i],
            controls(shape, i)
        ));
    }
    result.push_str(
        "  Behaviors 1 1\n}\nChannel 1\n{ Envelope\n  1\n  Key 6 0 0 0 0 0 0 0 0\n  Behaviors 1 1\n}\n",
    );
    result
}

fn channel(scene: &Scene) -> ChannelKey {
    ChannelKey::new(scene.items[0].id, "pos.X")
}

fn sample(scene: &Scene, frame: i64) -> f64 {
    let time = scene.time.rate.tick_of(frame);
    scene.animation.channels[&channel(scene)]
        .curve
        .value_at(time)
}

fn native(scene: &Scene) -> Scene {
    persistence::decode(&persistence::encode(scene).unwrap()).unwrap()
}

#[test]
fn mixed_span_midpoints_match_layout_after_native_reopen() {
    // SDK world positions at frame 11 on the 24 fps four-key controls.
    // Shape 2 was normalized to 1 in the corresponding Layout resave.
    for (left, right, expected) in [
        (0, 5, 1.87378311),
        (1, 5, 1.70588720),
        (2, 5, 1.70588720),
        (3, 0, 1.70142639),
        (3, 1, 1.64201391),
        (3, 2, 1.64201391),
        (3, 5, 1.87378311),
        (4, 0, 1.53128755),
        (4, 1, 1.47187495),
        (4, 2, 1.47187495),
        (4, 5, 1.87378311),
        (5, 0, 1.52931154),
        (5, 1, 1.46989906),
        (5, 2, 1.46989906),
    ] {
        let raw = text(left, right);
        let shot = read_layout_2025(raw.as_bytes(), Path::new("mixed.lws")).unwrap();
        let scene = native(&shot.scene);
        let actual = sample(&scene, 11);
        assert!(
            (actual - expected).abs() < 5e-7,
            "{left} to {right} got {actual}"
        );
        assert!(
            !shot
                .notes
                .iter()
                .any(|n| n.contains("approximated by linear"))
        );
    }
}

#[test]
fn invalid_mixed_controls_never_gain_permission_to_edit_a_source_envelope() {
    let weighted = text(5, 1);
    let linear = text(3, 5);
    for raw in [
        weighted.replace("0.22 -0.535", "0 -0.535"),
        weighted.replace("0.22 -0.535", "0.16666666666666666 -0.535"),
        weighted.replace("0.22 -0.535", "-0.22 -0.535"),
        weighted.replace("0.22 -0.535", "0.22 -0.535 9"),
        linear.replace("3 0 0 0 0 0 0", "3 0 0 0 0 0 7"),
        linear.replace("-0.0625 0.2", "0.0625 0.2"),
    ] {
        let (_temp, source, target, scene) = fixture(raw.as_bytes());
        let mut scene = native(&scene);
        let key = channel(&scene);
        scene.select_item(Some(key.item));
        let curve = &mut scene.animation.channels.get_mut(&key).unwrap().curve;
        assert_eq!(curve.keys[2].slope_in, crate::anim_curve::Slope::Linear);
        for point in &mut curve.keys {
            point.value += 0.5;
        }
        animation::repose(&mut scene);
        assert!(save_layout_copy(&scene, &source, &target).is_err());
        assert!(!target.exists());
        assert_eq!(fs::read_to_string(&source).unwrap(), raw);
    }
}

#[test]
fn mixed_spans_do_not_change_the_neighboring_spans_after_native_reopen() {
    let read = |a, b| {
        read_layout_2025(text(a, b).as_bytes(), Path::new("mixed.lws"))
            .unwrap()
            .scene
    };
    let controls: Vec<_> = (0..6).map(|shape| read(shape, shape)).collect();
    for left in 0..6 {
        for right in 0..6 {
            let scene = read(left, right);
            let reopened = native(&scene);
            assert_eq!(scene.animation.channels, reopened.animation.channels);
            for f in 0..=24 {
                let x = sample(&reopened, f);
                assert!(x.is_finite());
                if f <= 4 {
                    assert_eq!(x, sample(&controls[left], f));
                } else if f >= 18 {
                    assert_eq!(x, sample(&controls[right], f));
                } else if right == 4 {
                    assert_eq!(x, 2.5);
                } else if right == 3 {
                    let linear = 2.5 + (0.75 - 2.5) * (f - 4) as f64 / 14.;
                    assert!((x - linear).abs() < 1e-12);
                }
            }
        }
    }
}

fn slide(raw: &str, source: &Path, target: &Path, mut scene: Scene, absolute_control: bool) {
    let key = channel(&scene);
    let old = scene.animation.channels[&key].curve.clone();
    let shift = Tick::from_seconds(0.5);
    let edited = &mut scene.animation.channels.get_mut(&key).unwrap().curve;
    let mut expected = raw.to_owned();
    for (i, k) in edited.keys.iter_mut().enumerate() {
        k.time = k.time + shift;
        expected = expected.replacen(
            &format!("Key {} {} ", VALUES[i], TIMES[i]),
            &format!("Key {} {} ", VALUES[i], k.time.seconds()),
            1,
        );
    }
    animation::repose(&mut scene);
    let report = save_layout_copy(&scene, source, target);
    if absolute_control {
        assert!(report.is_err());
        assert!(!target.exists());
        return;
    }
    assert_eq!(report.unwrap().channels, 1);
    let saved = fs::read_to_string(target).unwrap();
    assert_eq!(saved, expected);
    let after = read_layout_2025(saved.as_bytes(), target).unwrap().scene;
    assert_eq!(scene.animation.channels, after.animation.channels);
    for f in -1..=25 {
        let t = scene.time.rate.tick_of(f);
        assert_eq!(old.value_at(t), sample(&after, f + 12));
    }
}

#[test]
fn independent_value_edits_keep_mixed_bytes_and_unsafe_slides_never_replace_controls() {
    for left in 0..6 {
        for right in 0..6 {
            let raw = text(left, right);
            let (_temp, source, target, original) = fixture(raw.as_bytes());
            let mut scene = native(&original);
            let key = channel(&scene);
            scene.select_item(Some(key.item));
            let mut other = scene.clone();
            other.item_mut(key.item).unwrap().transform.translation.y += 1.;
            let y_only = source.with_file_name("y.lws");
            assert_eq!(
                save_layout_copy(&other, &source, &y_only).unwrap().channels,
                1
            );
            assert_eq!(
                fs::read_to_string(y_only).unwrap(),
                raw.replace("Key 6 ", "Key 7 ")
            );
            if [left, right].iter().any(|n| !matches!(n, 3 | 4)) {
                let mut unsupported = scene.clone();
                unsupported
                    .animation
                    .channels
                    .get_mut(&key)
                    .unwrap()
                    .curve
                    .keys[1]
                    .value += 0.25;
                animation::repose(&mut unsupported);
                assert!(save_layout_copy(&unsupported, &source, &target).is_err());
                assert!(!target.exists());
            }
            slide(&raw, &source, &target, scene, left == 5 && right <= 2);
            assert_eq!(fs::read_to_string(&source).unwrap(), raw);
        }
    }
}

#[test]
fn absolute_joins_refuse_value_shifts_but_preserve_unrelated_edits() {
    for right in 0..=2 {
        let raw = text(5, right);
        let (_temp, source, target, scene) = fixture(raw.as_bytes());
        let key = channel(&scene);
        let mut edited = native(&scene);
        edited.select_item(Some(key.item));
        for point in &mut edited.animation.channels.get_mut(&key).unwrap().curve.keys {
            point.value += 0.5;
        }
        animation::repose(&mut edited);
        assert!(save_layout_copy(&edited, &source, &target).is_err());
        assert!(!target.exists());

        let mut safe = native(&scene);
        safe.select_item(Some(key.item));
        safe.animation.channels.get_mut(&key).unwrap().curve.post = Behavior::Repeat;
        animation::repose(&mut safe);
        // The native endpoint is inclusive. A fresh Layout Repeat would
        // start the next cycle at that key, changing the measured value.
        assert!(save_layout_copy(&safe, &source, &target).is_err());
        assert!(!target.exists());
        safe.animation.channels.get_mut(&key).unwrap().curve.post = Behavior::Oscillate;
        animation::repose(&mut safe);
        assert_eq!(
            save_layout_copy(&safe, &source, &target).unwrap().channels,
            1
        );
        assert_eq!(
            fs::read_to_string(&target).unwrap(),
            raw.replacen("Behaviors 1 1", "Behaviors 1 3", 1)
        );
        assert_eq!(fs::read_to_string(&source).unwrap(), raw);
    }
}
