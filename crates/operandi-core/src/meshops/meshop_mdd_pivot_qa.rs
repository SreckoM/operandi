//! Generated-only nonzero-pivot companion for lead-driven Layout QA.
use crate::interchange::{self, ExportFormat, mdd::MddWriter};
use crate::time_tick::FrameRate;
use crate::{Face, Mesh, Scene};
use glam::DVec3;
use std::fmt::Write as _;
use std::fs;
use std::path::Path;

const FIRST: i64 = 3;
const LAST: i64 = 7;
const RATE: FrameRate = FrameRate::FPS_24;
const PIVOT: DVec3 = DVec3::new(1.25, -2.5, 0.75);
const INITIAL_POSITION: DVec3 = DVec3::new(4.75, 1.5, -3.25);
const STEP: DVec3 = DVec3::new(0.25, -0.125, 0.375);
const REST: [DVec3; 4] = [
    DVec3::new(-0.625, 0.25, 0.125),
    DVec3::new(1., -0.375, 0.625),
    DVec3::new(0.5, 1.25, -0.5),
    DVec3::new(-0.375, 0.5, 1.625),
];

fn native(p: DVec3) -> DVec3 {
    DVec3::new(p.x, p.y, -p.z)
}

fn fixture_mesh() -> Mesh {
    let vertices = REST.map(native);
    let signed_volume = (vertices[1] - vertices[0])
        .cross(vertices[2] - vertices[0])
        .dot(vertices[3] - vertices[0]);
    assert_ne!(signed_volume, 0.);
    let faces: Vec<_> = [[0, 2, 1], [0, 1, 3], [1, 2, 3], [2, 0, 3]]
        .into_iter()
        .map(|mut indices| {
            if signed_volume < 0. {
                indices.reverse();
            }
            Face {
                vertices: indices.to_vec(),
                uv: None,
                material: String::new(),
                smooth: false,
                part: None,
                material_label: None,
            }
        })
        .collect();
    Mesh {
        vertices: vertices.to_vec(),
        faces: faces.into(),
        ..Default::default()
    }
}

fn fixture_shot(object: &Path) -> String {
    let object = object
        .to_str()
        .expect("QA path must be UTF-8")
        .replace('\\', "/");
    let mut text = format!(
        "LWSC\n8\n\nFirstFrame {FIRST}\nLastFrame {LAST}\nFrameStep 1\n\
         PreviewFirstFrame {FIRST}\nPreviewLastFrame {LAST}\nPreviewFrameStep 1\n\
         CurrentFrame {FIRST}\nFramesPerSecond 24\n\n\
         LoadObjectLayer 1 10000000 {object}\nShowObject 6 7\nObjectMotion\nNumChannels 9\n"
    );
    for channel in 0..9 {
        let frames = if channel < 3 {
            FIRST..=LAST
        } else {
            FIRST..=FIRST
        };
        let count = frames.end() - frames.start() + 1;
        writeln!(text, "Channel {channel}\n{{ Envelope\n  {count}").unwrap();
        for frame in frames {
            let step = (frame - FIRST) as f64;
            let value = match channel {
                0..=2 => (INITIAL_POSITION + STEP * step)[channel],
                3..=5 => 0.,
                _ => 1.,
            };
            let seconds = frame as f64 / RATE.as_f64();
            writeln!(text, "  Key {value} {seconds:.12} 3 0 0 0 0 0 0").unwrap();
        }
        writeln!(text, "  Behaviors 1 1\n}}").unwrap();
    }
    // Keep the scene's pivot explicit. Translation places this pivot at
    // INITIAL_POSITION plus one step per frame for the world hypothesis.
    writeln!(text, "PivotPosition {} {} {}", PIVOT.x, PIVOT.y, PIVOT.z).unwrap();
    text
}

fn fixture_reader_probe(path: &Path) {
    let times: Vec<_> = (FIRST..=LAST).map(|f| f as f64 / RATE.as_f64()).collect();
    let mut writer = MddWriter::new(&times, REST.len()).unwrap();
    for (step, _) in times.iter().enumerate() {
        let mut sample = REST;
        sample[0].y += 0.125 * step as f64;
        writer.push_frame(sample.into_iter()).unwrap();
    }
    fs::write(path, writer.finish().unwrap()).unwrap();
}

/// The existing reader checks the authored inputs, independently of the
/// command-line QA checker and without assuming Layout's recorder space.
fn verify_operandi_inputs(object: &Path, shot: &Path, native_scene: &Path) {
    let ins = |path| interchange::import(path).unwrap().scene;
    let imported = ins(object);
    assert_eq!(imported.items[0].transform.translation, native(PIVOT));
    assert_eq!(imported.items[0].mesh.vertices, REST.map(native));
    let imported = ins(shot);
    let item = &imported.items[0];
    // A scene shares absolute LWO points across instances, each with
    // its own pivot. The standalone object above is pivot-relative.
    let pivot = imported.animation.rig.pivots[&item.id].position;
    assert_eq!(pivot, native(PIVOT));
    assert_eq!(item.transform.translation, native(INITIAL_POSITION - PIVOT));
    assert_eq!(item.transform.translation + pivot, native(INITIAL_POSITION));
    assert_eq!(item.mesh.vertices, REST.map(|p| native(p + PIVOT)));
    let world = imported.world_matrix(item.id).unwrap();
    assert_eq!(
        world.transform_point3(item.mesh.vertices[0]),
        native(REST[0] + INITIAL_POSITION)
    );
    assert_eq!(imported.time.rate, RATE);
    assert_eq!(imported.time.start, RATE.tick_of(FIRST));
    assert_eq!(imported.time.end, RATE.tick_of(LAST));
    verify_shot_frames(imported);
    let mut editor = crate::Editor {
        scene: crate::persistence::load(native_scene).unwrap(),
        ..Default::default()
    };
    let id = editor.scene.items[0].id;
    crate::meshop_mdd::attach(
        &mut editor,
        id,
        &object.with_file_name("reader-probe.mdd"),
        0.,
    )
    .unwrap();
    editor.set_current_time(RATE.tick_of(LAST), false).unwrap();
    let result = editor
        .mesh_stack
        .current(&editor.scene, &editor.scene.items[0])
        .unwrap();
    assert_eq!(result.statuses, [crate::mesh_stack::OpStatus::Ok]);
    assert!(result.mesh.vertices[0].abs_diff_eq(native(REST[0] + DVec3::Y * 0.5), 1e-6));
}

fn verify_shot_frames(scene: Scene) {
    use crate::meshop_mdd::{CacheCoordinates, CacheSpace, attach_with_options};
    let mut editor = crate::Editor {
        scene,
        ..Default::default()
    };
    let id = editor.scene.items[0].id;
    check_world_points(&mut editor, false);
    // The optional Windows capture is the independent MD Multi-Baker
    // recording of this same generated shot, with its absolute rest row.
    if let Some(cache) = std::env::var_os("OPERANDI_MDD_SCENE_CAPTURE") {
        let path = Path::new(&cache);
        let mut coords = CacheCoordinates {
            space: CacheSpace::LayoutWorld,
            pivot: Some(PIVOT),
        };
        let prior = editor.scene.clone();
        let err = attach_with_options(&mut editor, id, path, 0., coords).unwrap_err();
        assert!(err.contains("MDD rest point order differs"), "{err}");
        assert_eq!(editor.scene, prior);
        coords.pivot = None;
        attach_with_options(&mut editor, id, path, 0., coords).unwrap();
        check_world_points(&mut editor, true);
    }
}

fn check_world_points(editor: &mut crate::Editor, recorded: bool) {
    let mut peak = 0.0_f64;
    for frame in FIRST..=LAST {
        editor.set_current_time(RATE.tick_of(frame), false).unwrap();
        let item = &editor.scene.items[0];
        let world = editor.scene.world_matrix(item.id).unwrap();
        let pose = INITIAL_POSITION + STEP * (frame - FIRST) as f64;
        let evaluated = editor.mesh_stack.current(&editor.scene, item);
        let points = if recorded {
            let evaluated = evaluated.as_ref().unwrap();
            assert_eq!(evaluated.statuses, [crate::mesh_stack::OpStatus::Ok]);
            &evaluated.mesh.vertices
        } else {
            &item.mesh.vertices
        };
        assert_eq!(points.len(), REST.len());
        for (point, rest) in points.iter().zip(REST) {
            let error = (world.transform_point3(*point) - native(rest + pose)).abs();
            assert!(error.max_element() < 1e-6, "frame {frame}: {error:?}");
            peak = peak.max(error.max_element());
        }
    }
    println!("20 pivoted shot points, recorded={recorded}, max error {peak:.3e} m");
}

#[test]
#[ignore = "Writes a fresh nonzero-pivot companion into the Phase 8 QA directory"]
fn mdd_write_pivot_gui_fixture() {
    let qa = std::env::var_os("OPERANDI_DEV_DATA").expect("set the Phase 8 QA environment");
    let dir = tempfile::Builder::new()
        .prefix("mdd-pivot-fixture-")
        .tempdir_in(qa)
        .unwrap();
    let object = dir.path().join("pivot-rest.lwo");
    let shot = dir.path().join("pivot-motion.lws");
    let native_scene = dir.path().join("pivot-rest.opscene");
    let mut scene = Scene::default();
    scene
        .new_mesh_named(Some("MDD Pivot Probe".into()))
        .unwrap();
    scene.items[0].mesh = fixture_mesh().into();
    scene.items[0].transform.translation = native(PIVOT);
    interchange::export(&object, &scene, ExportFormat::Lwo3).unwrap();
    fs::write(&shot, fixture_shot(&object)).unwrap();

    // Keep the native scene at the first pose so a verified local cache
    // can be attached separately.
    scene.items[0].transform.translation = native(INITIAL_POSITION);
    scene.time.start = RATE.tick_of(FIRST);
    scene.time.end = RATE.tick_of(LAST);
    scene.time.current = scene.time.start;
    crate::persistence::save(&native_scene, &scene).unwrap();
    fixture_reader_probe(&dir.path().join("reader-probe.mdd"));
    verify_operandi_inputs(&object, &shot, &native_scene);
    println!("MDD pivot QA fixture: {}", dir.keep().display());
}
