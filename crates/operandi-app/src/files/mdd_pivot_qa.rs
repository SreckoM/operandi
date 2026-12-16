//! Opt-in app-command readback for the generated nonzero-pivot fixture.
use crate::Operandi;
use crate::file_chooser::HeldAnswer;
use glam::DVec3;
use operandi_core::evaluate::Purpose;
use operandi_core::interchange::mdd::{MddClip, MddFormat};
use operandi_core::meshop_mdd::playback_row;
use operandi_core::time_tick::FrameRate;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const FIRST: i64 = 3;
const LAST: i64 = 7;
const SAVE_FRAME: i64 = 5;
const RATE: FrameRate = FrameRate::FPS_24;
const ITEM_POSITION: DVec3 = DVec3::new(4.75, 1.5, 3.25);
const REST: [DVec3; 4] = [
    DVec3::new(-0.625, 0.25, -0.125),
    DVec3::new(1., -0.375, -0.625),
    DVec3::new(0.5, 1.25, 0.5),
    DVec3::new(-0.375, 0.5, -1.625),
];

fn open_document(path: &Path, profile: PathBuf) -> Operandi {
    fs::create_dir(&profile).unwrap();
    let mut app = Operandi::empty_at(profile);
    app.initialize_new_document();
    app.execute(&format!("scene.open filename:{}", path.display()));
    assert_eq!(app.path.as_deref(), Some(path), "{}", app.status);
    assert!(!app.dirty(), "The loaded native scene should be clean");
    app
}

fn check_frames(app: &mut Operandi, item: u64, source: &str) -> f64 {
    let time = app.editor.scene.time;
    assert_eq!(time.rate, RATE);
    assert_eq!(
        (time.start, time.end),
        (RATE.tick_of(FIRST), RATE.tick_of(LAST))
    );
    let mut maximum = 0.0_f64;
    for frame in FIRST..=LAST {
        app.execute(&format!("operandi.time.set frame:{frame}"));
        assert_eq!(
            app.editor.scene.time.current,
            RATE.tick_of(frame),
            "{}",
            app.status
        );
        let evaluated = app.editor.evaluated(Purpose::Final);
        let base = app.editor.scene.item(item).unwrap();
        let shown = evaluated.item(item).unwrap();
        assert_eq!(base.mesh.vertices, REST);
        assert_eq!(shown.mesh.faces, base.mesh.faces);
        assert_eq!(shown.transform.translation, ITEM_POSITION);
        let world = evaluated.world_matrix(item).unwrap();
        let mut expected = REST;
        expected[0].y += (frame - FIRST) as f64 * 0.125;
        assert_eq!(shown.mesh.vertices.len(), expected.len());
        for (&position, expected) in shown.mesh.vertices.iter().zip(expected) {
            let local_error = (position - expected).abs().max_element();
            let world_error = (world.transform_point3(position) - (expected + ITEM_POSITION))
                .abs()
                .max_element();
            maximum = maximum.max(local_error).max(world_error);
            assert!(
                local_error <= 1e-6 && world_error <= 1e-6,
                "frame {frame} point {position:?}, error {local_error} local, {world_error} world"
            );
        }
        let p = shown.mesh.vertices[0];
        println!(
            "{source} frame {frame} ({:.9} s) point 0 local {p} m, world {} m",
            time.rate.tick_of(frame).seconds(),
            world.transform_point3(p)
        );
    }
    maximum
}

#[test]
#[ignore = "Uses the generated Phase 8 pivot fixture and writes a fresh native QA save"]
fn mdd_generated_pivot_reader_round_trips_through_app_commands() {
    let qa = PathBuf::from(
        std::env::var_os("OPERANDI_DEV_DATA").expect("load the Phase 8 track environment"),
    );
    let fixture = PathBuf::from(
        std::env::var_os("OPERANDI_MDD_PIVOT_FIXTURE").expect("choose the generated pivot fixture"),
    );
    assert!(
        fixture
            .canonicalize()
            .unwrap()
            .starts_with(qa.canonicalize().unwrap())
    );
    let source = fixture.join("pivot-rest.opscene");
    let cache = fixture.join("reader-probe.mdd");
    let original_scene = fs::read(&source).unwrap();
    let original_cache = fs::read(&cache).unwrap();
    let clip = MddClip::from_bytes(original_cache.clone()).unwrap();
    assert_eq!((clip.frame_count(), clip.point_count()), (5, 4));
    for (frame, seconds) in (FIRST..=LAST).zip(clip.times()) {
        assert!((seconds - RATE.tick_of(frame).seconds()).abs() < 2e-8);
    }

    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let run = qa.join(format!(
        "mdd-pivot-app-reader-{}-{nonce}",
        std::process::id()
    ));
    fs::create_dir(&run).unwrap();
    let mut app = open_document(&source, run.join("open-profile"));
    let item = app.editor.scene.active().unwrap().id;
    assert_eq!(app.editor.scene.time.current, RATE.tick_of(FIRST));
    app.execute(&format!(
        "operandi.mdd.attach filename:{{{}}} offset:0",
        cache.display()
    ));
    assert!(
        app.status.starts_with("Attached MDD cache"),
        "{}",
        app.status
    );
    let row = playback_row(app.editor.scene.item(item).unwrap())
        .unwrap()
        .clone();
    assert_eq!(row.kind.values()["path"].as_str(), cache.to_str());
    assert_eq!(row.kind.values()["offsetSeconds"], 0.);
    let initial_error = check_frames(&mut app, item, "Attached");

    app.execute(&format!("operandi.time.set frame:{SAVE_FRAME}"));
    let saved_path = run.join("pivot reader reopened.opscene");
    app.execute(&format!(
        "scene.saveAs filename:{{{}}}",
        saved_path.display()
    ));
    assert_eq!(
        app.path.as_deref(),
        Some(saved_path.as_path()),
        "{}",
        app.status
    );
    assert!(!app.dirty());
    let mut reopened = open_document(&saved_path, run.join("reopen-profile"));
    assert_eq!(reopened.editor.scene.time.current, RATE.tick_of(SAVE_FRAME));
    assert_eq!(
        playback_row(reopened.editor.scene.item(item).unwrap()).unwrap(),
        &row
    );
    let reopened_error = check_frames(&mut reopened, item, "Reopened");
    assert_eq!(fs::read(source).unwrap(), original_scene);
    assert_eq!(fs::read(cache).unwrap(), original_cache);
    println!(
        "Maximum local or world component error: {:.9} m. Fresh QA save: {}",
        initial_error.max(reopened_error),
        saved_path.display()
    );
}

struct LayoutRecording<'a> {
    scene: &'a str,
    cache: &'a str,
    range: std::ops::RangeInclusive<i64>,
    points: usize,
    pivot: DVec3,
    first_position: DVec3,
    motion_per_frame: DVec3,
}

fn check_layout_frames(app: &mut Operandi, recording: &LayoutRecording, item: u64) -> f64 {
    assert_eq!(app.editor.scene.time.rate, RATE);
    let mut maximum = 0.0_f64;
    for frame in recording.range.clone() {
        app.execute(&format!("operandi.time.set frame:{frame}"));
        assert_eq!(app.editor.scene.time.current, RATE.tick_of(frame));
        let base = app.editor.scene.item(item).unwrap();
        let stack = app
            .editor
            .mesh_stack
            .current(&app.editor.scene, base)
            .unwrap();
        assert_eq!(stack.statuses, [operandi_core::mesh_stack::OpStatus::Ok]);
        let shown = app.editor.evaluated(Purpose::Final);
        let mesh = &shown.item(item).unwrap().mesh;
        let world = shown.world_matrix(item).unwrap();
        let shift = recording.first_position
            + (frame - recording.range.start()) as f64 * recording.motion_per_frame;
        assert_eq!(mesh.vertices.len(), recording.points);
        assert_eq!(mesh.faces, base.mesh.faces);
        for (&local, &rest) in mesh.vertices.iter().zip(&base.mesh.vertices) {
            let expected = rest + shift;
            let world_error = (world.transform_point3(local) - expected)
                .abs()
                .max_element();
            let local_error = (local - (expected - base.transform.translation))
                .abs()
                .max_element();
            maximum = maximum.max(local_error).max(world_error);
            assert!(
                local_error < 1e-6 && world_error < 1e-6,
                "frame {frame}, expected {expected}, local error {local_error}, world error {world_error}"
            );
        }
    }
    maximum
}

fn exercise_recording(qa: &Path, run: &Path, recording: LayoutRecording) {
    let source = qa.join(recording.scene);
    let cache = qa.join(recording.cache);
    let original_scene = fs::read(&source).unwrap();
    let original_cache = fs::read(&cache).unwrap();
    let clip = MddClip::from_bytes(original_cache.clone()).unwrap();
    assert_eq!(clip.format(), MddFormat::LayoutMdde);
    assert_eq!(
        (clip.frame_count(), clip.point_count()),
        (recording.range.clone().count(), recording.points)
    );
    for (frame, seconds) in recording.range.clone().zip(clip.times()) {
        assert!((seconds - RATE.tick_of(frame).seconds()).abs() < 2e-8);
    }

    let mut app = open_document(&source, run.join("open-profile"));
    let item = app.editor.scene.active().unwrap().id;
    app.execute(&format!(
        "operandi.mdd.attach filename:{{{}}}",
        cache.display()
    ));
    assert!(app.status.contains("space:layout-world"), "{}", app.status);
    let [x, y, z] = recording.pivot.to_array();
    let answer = HeldAnswer::default();
    app.held_panel = Some(answer.clone());
    if recording.pivot == DVec3::ZERO {
        app.execute("operandi.mdd.attach space:layout-world");
    } else {
        app.execute(&format!(
            "operandi.mdd.attach space:layout-world pivot:{x},{y},{z}"
        ));
    }
    assert!(app.choosing.is_some(), "{}", app.status);
    *answer.borrow_mut() = Some(Some(cache.clone()));
    app.poll_choice(&eframe::egui::Context::default());
    assert!(app.choosing.is_none());
    assert!(
        app.status.starts_with("Attached MDD cache"),
        "{}",
        app.status
    );
    let row = playback_row(app.editor.scene.item(item).unwrap())
        .unwrap()
        .clone();
    assert_eq!(row.kind.values()["space"], "layout-world");
    if recording.pivot == DVec3::ZERO {
        assert!(row.kind.values()["sourcePivot"].is_null());
    } else {
        assert_eq!(
            row.kind.values()["sourcePivot"],
            serde_json::json!([x, y, z])
        );
    }
    let attached = check_layout_frames(&mut app, &recording, item);

    let middle = (recording.range.start() + recording.range.end()) / 2;
    app.execute(&format!("operandi.time.set frame:{middle}"));
    let save = run.join("saved Layout world cache.opscene");
    app.execute(&format!("scene.saveAs filename:{{{}}}", save.display()));
    assert_eq!(app.path.as_deref(), Some(save.as_path()), "{}", app.status);
    let mut reopened = open_document(&save, run.join("reopen-profile"));
    assert_eq!(reopened.editor.scene.time.current, RATE.tick_of(middle));
    assert_eq!(
        playback_row(reopened.editor.scene.item(item).unwrap()).unwrap(),
        &row
    );
    let reopened_error = check_layout_frames(&mut reopened, &recording, item);
    assert_eq!(fs::read(source).unwrap(), original_scene);
    assert_eq!(fs::read(&cache).unwrap(), original_cache);
    println!(
        "{}: {} frames, maximum local or world component error {:.3e} m",
        cache.display(),
        clip.frame_count(),
        attached.max(reopened_error)
    );
}

#[test]
#[ignore = "Reads both actual Layout captures from the Phase 8 QA directory"]
fn mdd_layout_recordings_round_trip_through_app_commands() {
    let qa = PathBuf::from(
        std::env::var_os("OPERANDI_DEV_DATA").expect("load the Phase 8 track environment"),
    );
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let scratch = qa.join(format!("mdd-layout-app-{}-{nonce}", std::process::id()));
    fs::create_dir(&scratch).unwrap();
    for (name, recording) in [
        (
            "zero",
            LayoutRecording {
                scene: "lead-zero-01/rest.opscene",
                cache: "lead-zero-01/VertCache/rest.mdd",
                range: 0..=24,
                points: 8,
                pivot: DVec3::ZERO,
                first_position: DVec3::ZERO,
                motion_per_frame: DVec3::ZERO,
            },
        ),
        (
            "pivot",
            LayoutRecording {
                scene: "mdd-pivot-fixture-bTarcj/pivot-rest.opscene",
                cache: "mdd-pivot-fixture-bTarcj/VertCache/pivot-rest.mdd",
                range: FIRST..=LAST,
                points: 4,
                pivot: DVec3::new(1.25, -2.5, 0.75),
                first_position: ITEM_POSITION,
                motion_per_frame: DVec3::new(0.25, -0.125, -0.375),
            },
        ),
    ] {
        let run = scratch.join(name);
        fs::create_dir(&run).unwrap();
        exercise_recording(&qa, &run, recording);
    }
}

#[test]
#[ignore = "Writes a fresh standard MDD for the lead's Layout Object Space reader pass"]
fn mdd_export_layout_object_probe_through_app_commands() {
    let qa = PathBuf::from(
        std::env::var_os("OPERANDI_DEV_DATA").expect("load the Phase 8 track environment"),
    );
    let input = qa.join("mdd-pivot-fixture-bTarcj");
    let source = input.join("pivot-rest.opscene");
    let cache = input.join("reader-probe.mdd");
    let original = fs::read(&cache).unwrap();
    let fixture = MddClip::from_bytes(original.clone()).unwrap();

    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let run = qa.join(format!(
        "mdd-layout-object-export-{}-{nonce}",
        std::process::id()
    ));
    fs::create_dir(&run).unwrap();
    let mut app = open_document(&source, run.join("export-profile"));
    app.execute(&format!(
        "operandi.mdd.attach filename:{{{}}}",
        cache.display()
    ));
    assert!(
        app.status.starts_with("Attached MDD cache"),
        "{}",
        app.status
    );
    let base = app.editor.scene.clone();
    let path = run.join("operandi-layout-object.mdd");
    app.execute(&format!(
        "operandi.mdd.export space:layout-object pivot:1.25,-2.5,0.75 first:3 last:7 filename:{{{}}}",
        path.display()
    ));
    assert!(
        app.status.starts_with("Exported MDD cache"),
        "{}",
        app.status
    );
    assert_eq!(app.editor.scene, base);
    assert_eq!(fs::read(cache).unwrap(), original);

    let bytes = fs::read(&path).unwrap();
    let exported = MddClip::from_bytes(bytes.clone()).unwrap();
    assert_eq!(exported.format(), MddFormat::Standard);
    assert_eq!((exported.frame_count(), exported.point_count()), (5, 4));
    assert!(exported.times().eq(fixture.times()));
    let source_pivot = DVec3::new(1.25, -2.5, 0.75);
    for time in exported.times() {
        let relative = fixture.sample(time).unwrap();
        for (actual, relative) in exported.sample(time).unwrap().iter().zip(relative) {
            assert!(actual.abs_diff_eq(relative + source_pivot, 1e-7));
        }
    }
    println!("Fresh Layout Object Space MDD export: {}", path.display());

    let mut returned = open_document(&source, run.join("return-profile"));
    returned.execute(&format!(
        "operandi.mdd.attach space:layout-object pivot:1.25,-2.5,0.75 filename:{{{}}}",
        path.display()
    ));
    assert!(
        returned.status.starts_with("Attached MDD cache"),
        "{}",
        returned.status
    );
    let item = returned.editor.scene.active().unwrap().id;
    let error = check_frames(&mut returned, item, "Layout object reattached");
    println!("Layout object attach maximum local or world component error: {error:.3e} m");
}
