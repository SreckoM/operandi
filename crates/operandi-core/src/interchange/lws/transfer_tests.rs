//! Direct Layout SDK measurements of scene copies, with untouched blank forms.
//! Additional native edits use only disposable duplicates of the Layout returns.
use super::captured_tests::{Point, compare, compare_vertices, transformed};
use super::*;
use crate::animation::{ChannelKey, repose};
use crate::persistence;
use crate::time_tick::Tick;
use glam::DVec3;
use std::fs;

type TimedPosition<'a> = (&'a str, &'a str, &'a str, f64, &'a str, [f64; 3], f64);

fn check_subframes(shot: &LayoutShot<'_>, log: &str) -> f64 {
    let native = reopened(shot);
    let mut seen = BTreeSet::new();
    let mut max = 0_f64;
    let id = shot.items[&MARKER];
    for line in log.lines() {
        let (file, name, layout_id, frame, kind, xyz, fps): TimedPosition<'_> =
            serde_json::from_str(line).unwrap();
        assert_eq!(
            (file, name, layout_id),
            ("21-subframes.lws", "Mover", "10000000")
        );
        assert_eq!((kind, fps), ("world_origin", 24.));
        let time = Tick::from_seconds(frame / fps);
        assert!(frame.is_finite() && seen.insert(time));
        let expected = DVec3::from_array(xyz);
        assert!(expected.is_finite());
        for scene in [&shot.scene, &native] {
            let pose = crate::animation::evaluate_at(scene, time);
            let p = pose.world_matrix(id).unwrap().w_axis.truncate();
            let delta = (DVec3::new(p.x, p.y, -p.z) - expected).abs().max_element();
            assert!(delta < 5e-7, "frame {frame}, error {delta:.9e} m");
            max = max.max(delta);
        }
    }
    let rate = shot.scene.time.rate;
    assert_eq!(seen.len(), 73);
    assert!((0..=48).all(|frame| seen.contains(&rate.tick_of(frame))));
    assert!(seen.contains(&Tick::from_seconds(0.015625)));
    assert!(seen.contains(&Tick::from_seconds(0.109375)));
    for (axis, count) in [("pos.X", 6), ("pos.Y", 6), ("pos.Z", 49)] {
        let channel = &native.animation.channels[&ChannelKey::new(id, axis)];
        assert_eq!(channel.curve.keys.len(), count);
    }
    max
}

#[test]
#[ignore = "Set OPERANDI_LWS_2025_CAPTURE to lead-01 and OPERANDI_LWS_2025_WORLD to the SDK logs"]
fn ordinary_lwsc8_export_at_exact_subframes_and_outside_the_shot() {
    let root = PathBuf::from(std::env::var_os("OPERANDI_LWS_2025_CAPTURE").unwrap())
        .with_file_name("lead-15");
    let qa = PathBuf::from(std::env::var_os("OPERANDI_LWS_2025_WORLD").unwrap());
    let log = fs::read_to_string(qa.join("phase4-lead-15.jsonl")).unwrap();
    for folder in [root.clone(), root.join("returns")] {
        let path = folder.join("21-subframes.lws");
        let bytes = fs::read(&path).unwrap();
        let shot = read_layout_2025(&bytes, &path).unwrap();
        let rate = shot.scene.time.rate;
        assert_eq!(rate.as_f64(), 24.);
        assert_eq!(shot.scene.time.start, rate.tick_of(0));
        assert_eq!(shot.scene.time.end, rate.tick_of(48));
        let max = check_subframes(&shot, &log);
        println!(
            "{} 73 SDK positions, max component error {max:.9e} m",
            path.display()
        );
    }
}

const MARKER: u32 = 0x10000000;
const WEIGHTED: u32 = 0x10000003;

#[derive(Clone, Copy)]
struct Shot {
    folder: &'static str,
    file: &'static str,
    fps: f64,
    item: u32,
}

const PIVOT: Shot = Shot {
    folder: "lead-04",
    file: "10-pivot-transfer.lws",
    fps: 24.,
    item: MARKER,
};
const CURVES: Shot = Shot {
    folder: "lead-05",
    file: "11-weighted-transfer.lws",
    fps: 30.,
    item: WEIGHTED,
};

type Record<'a> = (&'a str, &'a str, &'a str, i64, &'a str, [f64; 3], f64);

fn measurements(log: &str, shot: Shot) -> Vec<Point<'_>> {
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for line in log.lines() {
        let (file, name, id, frame, kind, xyz, fps): Record<'_> =
            serde_json::from_str(line).unwrap();
        assert_eq!((file, fps), (shot.file, shot.fps));
        let id = u32::from_str_radix(id, 16).unwrap();
        assert!(seen.insert((id, frame)));
        if shot.item == MARKER {
            assert_eq!(frame, 0);
            assert!((MARKER..=MARKER + 6).contains(&id));
            if id == MARKER {
                assert_eq!(kind, "world_pivot");
                if shot.folder == "lead-14" {
                    assert_eq!(name, "20-parent-8");
                } else {
                    assert!(name.to_ascii_lowercase().contains("marker"));
                }
            } else {
                assert_eq!(kind, "world_origin");
            }
        } else {
            assert_eq!(kind, "world_origin");
            assert!((MARKER..=WEIGHTED).contains(&id));
            let sample = frame - if id == WEIGHTED { 15 } else { 0 };
            assert!([-2, 0, 1, 2, 3, 4, 7, 11, 16, 18, 22].contains(&sample));
        }
        let xyz = DVec3::from_array(xyz);
        assert!(xyz.is_finite());
        out.push(Point {
            name,
            id,
            frame,
            kind,
            xyz,
        });
    }
    assert_eq!(out.len(), if shot.item == MARKER { 7 } else { 44 });
    out
}

fn reopened(shot: &LayoutShot<'_>) -> Scene {
    let scene = persistence::decode(&persistence::encode(&shot.scene).unwrap()).unwrap();
    for (&layout, &native) in &shot.items {
        assert_eq!(layout_item_id(scene.item(native).unwrap()), Some(layout));
    }
    scene
}

fn verify_read(shot: &LayoutShot<'_>, samples: &[Point<'_>], mesh: &[DVec3]) -> f64 {
    let mut worst = 0_f64;
    for scene in [&shot.scene, &reopened(shot)] {
        worst = worst.max(compare(shot, scene, samples));
        if !mesh.is_empty() {
            worst = worst.max(compare_vertices(scene, shot.items[&MARKER], mesh));
        }
    }
    worst
}

fn shift(scene: &mut Scene, item: u64, shot: Shot, sign: f64) {
    scene.select_item(Some(item));
    if shot.item == WEIGHTED {
        let key = ChannelKey::new(item, "pos.X");
        let dt = Tick::from_seconds(sign * 0.5);
        let curve = &mut scene.animation.channels.get_mut(&key).unwrap().curve;
        assert_eq!(curve.keys.len(), 5);
        for point in &mut curve.keys {
            point.time = point.time + dt;
        }
        repose(scene);
    } else {
        scene.item_mut(item).unwrap().transform.translation.x += sign * 0.5;
    }
}

// A Layout resave can print extra decimal places. After the first edit
// the changed times have native formatting. Every other byte must survive.
fn check_edit(a: &[u8], b: &[u8], shot: Shot, sign: f64) {
    let before = std::str::from_utf8(a).unwrap();
    let after = std::str::from_utf8(b).unwrap();
    assert_eq!(before.lines().count(), after.lines().count());
    let mut edits = 0;
    for (old, new) in before
        .split_inclusive('\n')
        .zip(after.split_inclusive('\n'))
    {
        if old == new {
            continue;
        }
        let column = if shot.item == MARKER { 1 } else { 2 };
        let mut words = old.split_ascii_whitespace();
        assert_eq!(words.next(), Some("Key"));
        let left = words.nth(column - 1).unwrap();
        let right = new.split_ascii_whitespace().nth(column).unwrap();
        let start = left.as_ptr() as usize - old.as_ptr() as usize;
        let mut expected = old.to_owned();
        expected.replace_range(start..start + left.len(), right);
        assert_eq!(expected, new);
        let diff = right.parse::<f64>().unwrap() - left.parse::<f64>().unwrap();
        assert!((diff - sign * 0.5).abs() < 1e-12);
        edits += 1;
    }
    assert_eq!(edits, if shot.item == MARKER { 1 } else { 3 });
}

fn repeated_edits(root: &Path, shot: Shot, samples: &[Point<'_>], mesh: &[DVec3]) {
    let work = tempfile::tempdir().unwrap();
    let mut path = work.path().join(shot.file);
    let source = fs::read(root.join("returns").join(shot.file)).unwrap();
    fs::write(&path, &source).unwrap();
    if !mesh.is_empty() {
        fs::copy(root.join("marker.lwo"), work.path().join("marker.lwo")).unwrap();
    }
    let mut shifted = samples.to_vec();
    for p in &mut shifted {
        if shot.item == MARKER {
            p.xyz.x += 0.5;
        } else if p.id == WEIGHTED {
            p.frame += 15;
        }
    }
    let moved: Vec<_> = mesh.iter().map(|p| *p + DVec3::X * 0.5).collect();
    let mut reference = [None, None];
    for i in 0..6 {
        let raw = fs::read(&path).unwrap();
        let original = read_layout_2025(&raw, &path).unwrap();
        let id = original.items[&shot.item];
        let mut scene = reopened(&original);
        let output = work.path().join(format!("round-{i}.lws"));
        scene.select_item(Some(id));
        assert_eq!(save_layout_copy(&scene, &path, &output).unwrap().items, 0);
        assert!(!output.exists());
        let sign = if i % 2 == 0 { 1. } else { -1. };
        shift(&mut scene, id, shot, sign);
        let report = save_layout_copy(&scene, &path, &output).unwrap();
        assert_eq!((report.items, report.channels, report.pivots), (1, 1, 0));
        assert_eq!(fs::read(&path).unwrap(), raw);
        let edited = fs::read(&output).unwrap();
        check_edit(&raw, &edited, shot, sign);
        let next = read_layout_2025(&edited, &output).unwrap();
        assert_eq!(original.items, next.items);
        assert_eq!(scene.animation.channels, next.scene.animation.channels);
        if i % 2 == 0 {
            verify_read(&next, &shifted, &moved);
        } else {
            verify_read(&next, samples, mesh);
        }
        let expected = reference[i % 2].get_or_insert_with(|| edited.clone());
        assert_eq!(edited.as_slice(), expected.as_slice(), "repeat edit drift");
        path = output;
    }
    println!(
        "{} six alternating edits and native reopens without byte drift",
        shot.file
    );
}

fn inspect(shot: Shot) {
    let capture = PathBuf::from(std::env::var_os("OPERANDI_LWS_2025_CAPTURE").unwrap());
    let root = capture.with_file_name(shot.folder);
    let qa = PathBuf::from(std::env::var_os("OPERANDI_LWS_2025_WORLD").unwrap());
    let log = fs::read_to_string(qa.join(format!("phase4-{}.jsonl", shot.folder))).unwrap();
    let mut samples = measurements(&log, shot);
    let mut mesh = Vec::new();
    if shot.item == MARKER {
        mesh = transformed(&qa.join("10-pivot-transfer-world.lwo"));
        samples.push(Point {
            name: "Marker",
            id: MARKER,
            frame: 0,
            kind: "world_vertex_0",
            xyz: mesh[0],
        });
    }
    for input in [&root, &root.join("returns")] {
        let bytes = fs::read(input.join(shot.file)).unwrap();
        let loaded = read_layout_2025(&bytes, &root.join(shot.file)).unwrap();
        assert_eq!(loaded.scene.time.rate.as_f64(), shot.fps);
        let worst = verify_read(&loaded, &samples, &mesh);
        println!(
            "{} {} positions, {} vertices including native reopen, max component error {worst:.9e} m",
            input.display(),
            samples.len(),
            mesh.len()
        );
    }
    repeated_edits(&root, shot, &samples, &mesh);
}

#[test]
#[ignore = "Set OPERANDI_LWS_2025_CAPTURE to lead-01 and OPERANDI_LWS_2025_WORLD to the SDK logs"]
fn measured_pivot_transfer_and_its_layout_resave_survive_repeated_edits() {
    inspect(PIVOT);
}

#[test]
#[ignore = "Set OPERANDI_LWS_2025_CAPTURE to lead-01 and OPERANDI_LWS_2025_WORLD to the SDK logs"]
fn measured_weighted_transfer_and_its_layout_resave_survive_repeated_edits() {
    inspect(CURVES);
}

fn inspect_joins(folder: &str, file: &str, count: usize, frames: &[i64]) {
    let capture = PathBuf::from(std::env::var_os("OPERANDI_LWS_2025_CAPTURE").unwrap());
    let root = capture.with_file_name(folder);
    let qa = PathBuf::from(std::env::var_os("OPERANDI_LWS_2025_WORLD").unwrap());
    let log = fs::read_to_string(qa.join(format!("phase4-{folder}.jsonl"))).unwrap();
    let mut seen = BTreeSet::new();
    let mut samples = Vec::new();
    for line in log.lines() {
        let (filename, name, id, frame, kind, xyz, fps): Record<'_> =
            serde_json::from_str(line).unwrap();
        assert_eq!((filename, fps, kind), (file, 24., "world_origin"));
        let id = u32::from_str_radix(id, 16).unwrap();
        assert!((MARKER..MARKER + count as u32).contains(&id));
        assert!(frames.contains(&frame));
        assert!(seen.insert((id, frame)));
        let xyz = DVec3::from_array(xyz);
        assert!(xyz.is_finite());
        samples.push(Point {
            name,
            id,
            frame,
            kind,
            xyz,
        });
    }
    assert_eq!(samples.len(), count * frames.len());
    for input in [&root, &root.join("returns")] {
        let path = input.join(file);
        let bytes = fs::read(&path).unwrap();
        let loaded = read_layout_2025(&bytes, &path).unwrap();
        assert_eq!(loaded.scene.time.rate.as_f64(), 24.);
        let worst = verify_read(&loaded, &samples, &[]);
        println!(
            "{} {} positions including native reopen, max component error {worst:.9e} m",
            path.display(),
            samples.len()
        );
    }
}

#[test]
#[ignore = "Set OPERANDI_LWS_2025_CAPTURE to lead-01 and OPERANDI_LWS_2025_WORLD to the SDK logs"]
fn ordinary_lwsc8_export_preserves_companion_placement_in_layout_and_native_reopen() {
    let control = Shot {
        folder: "lead-14",
        file: "20-parent-8.lws",
        ..PIVOT
    };
    let root = PathBuf::from(std::env::var_os("OPERANDI_LWS_2025_CAPTURE").unwrap())
        .with_file_name(control.folder);
    let qa = PathBuf::from(std::env::var_os("OPERANDI_LWS_2025_WORLD").unwrap());
    let log = fs::read_to_string(qa.join("phase4-lead-14.jsonl")).unwrap();
    let samples = measurements(&log, control);
    let vertices = transformed(&qa.join("phase4-lead-14-transformed.lwo"));
    for folder in [root.clone(), root.join("returns")] {
        let path = folder.join(control.file);
        let bytes = fs::read(&path).unwrap();
        let shot = read_layout_2025(&bytes, &path).unwrap();
        assert_eq!(shot.scene.time.rate.as_f64(), control.fps);
        for i in 1..=6 {
            let child = shot.scene.item(shot.items[&(MARKER + i)]).unwrap();
            assert_eq!(child.parent, Some(shot.items[&MARKER]));
        }
        let max = verify_read(&shot, &samples, &vertices);
        println!(
            "{} 7 positions and 4 vertices, max error {max:.9e} m",
            path.display()
        );
    }
}

#[test]
#[ignore = "Set OPERANDI_LWS_2025_CAPTURE to lead-01 and OPERANDI_LWS_2025_WORLD to the SDK logs"]
fn measured_all_mixed_spans_after_native_and_layout_resave() {
    inspect_joins("lead-06", "12-mixed-spans.lws", 36, &[2, 5, 7, 11, 16, 21]);
}

#[test]
#[ignore = "Set OPERANDI_LWS_2025_CAPTURE to lead-01 and OPERANDI_LWS_2025_WORLD to the SDK logs"]
fn measured_varied_weighted_joins_after_native_and_layout_resave() {
    inspect_joins(
        "lead-07",
        "13-weighted-joins.lws",
        36,
        &[2, 5, 7, 11, 16, 21],
    );
}

type BoundaryProbe<'a> = (
    &'a str,
    &'a str,
    &'a str,
    f64,
    &'a str,
    serde_json::Value,
    f64,
);

fn compare_boundary(shot: &LayoutShot<'_>, file: &str, log: &str, count: usize) -> f64 {
    let mut seen = BTreeSet::new();
    let native = reopened(shot);
    let mut worst = 0_f64;
    for line in log.lines() {
        let (name, label, layout, frame, kind, value, fps): BoundaryProbe<'_> =
            serde_json::from_str(line).unwrap();
        assert_eq!(name, file);
        assert_eq!(fps, 24.);
        let time = Tick::from_seconds(frame / fps);
        let id = shot.items[&u32::from_str_radix(layout, 16).unwrap()];
        assert!(seen.insert((id, time)));
        for scene in [&shot.scene, &native] {
            let pose = crate::animation::evaluate_at(scene, time);
            let item = pose.item(id).unwrap();
            assert_eq!(item.name, label);
            let delta = match kind {
                "light" => {
                    let light = item.light.as_ref().unwrap();
                    let unit = LightSettings::new(light.kind).intensity;
                    (light.intensity / unit - value["intensity"].as_f64().unwrap()).abs()
                }
                "world_origin" | "world_pivot" => {
                    let xyz: [f64; 3] = serde_json::from_value(value.clone()).unwrap();
                    let p = if kind == "world_pivot" {
                        pose.item_pivot(id).unwrap()
                    } else {
                        pose.world_matrix(id).unwrap().w_axis.truncate()
                    };
                    (DVec3::new(p.x, p.y, -p.z) - DVec3::from_array(xyz))
                        .abs()
                        .max_element()
                }
                _ => panic!("Unexpected boundary measurement {kind}"),
            };
            assert!(delta < 5e-7, "{label} at frame {frame} error {delta:.9e}");
            worst = worst.max(delta);
        }
    }
    assert_eq!(seen.len(), count);
    worst
}

#[test]
#[ignore = "Set OPERANDI_LWS_2025_CAPTURE to lead-01 and OPERANDI_LWS_2025_WORLD to the SDK logs"]
fn measured_exact_endpoints_step_extrapolation_and_shifted_reset_in_both_saved_forms() {
    let first = PathBuf::from(std::env::var_os("OPERANDI_LWS_2025_CAPTURE").unwrap());
    let qa = PathBuf::from(std::env::var_os("OPERANDI_LWS_2025_WORLD").unwrap());
    for (run, file, count) in [
        ("lead-17", "23-endpoints.lws", 154),
        ("lead-18", "24-bounds.lws", 120),
    ] {
        let root = first.with_file_name(run);
        let log = fs::read_to_string(qa.join(format!("phase4-{run}.jsonl"))).unwrap();
        for folder in [&root, &root.join("returns")] {
            let path = folder.join(file);
            let bytes = fs::read(&path).unwrap();
            let shot = read_layout_2025(&bytes, &path).unwrap();
            let max = compare_boundary(&shot, file, &log, count);
            println!(
                "{} {count} endpoint readings, max error {max:.9e}",
                path.display()
            );
        }
    }
}
