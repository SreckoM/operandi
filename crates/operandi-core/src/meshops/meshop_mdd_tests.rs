use super::*;
use crate::mesh_stack::Evaluated;
use glam::{DVec2, DVec4};
use serde_json::json;
use std::fs;

fn editor() -> (Editor, u64) {
    let mut e = Editor::default();
    e.scene.new_mesh_named(Some("MDD Test".into())).unwrap();
    let mut mesh = Mesh::box_mesh(DVec3::ZERO, DVec3::ONE, 1).unwrap();
    mesh.attributes
        .point_colors
        .insert("color".into(), [(0, DVec4::ONE)].into());
    let uv_rows = mesh
        .faces
        .iter()
        .map(|face| vec![None; face.vertices.len()])
        .collect();
    mesh.uv_maps.insert("texture".into(), uv_rows);
    mesh.attributes
        .point_uvs
        .insert("texture".into(), [(1, DVec2::ONE)].into());
    // A non-trivial authored decimal exercises the saved rest signature.
    mesh.vertices[0].z += 0.12345678912345678;
    mesh.faces[0].part = Some("Untouched".into());
    mesh.validate().unwrap();
    e.scene.items[0].mesh = mesh.into();
    e.scene.items[0].transform.translation = DVec3::new(10., 20., 30.);
    let id = e.scene.items[0].id;
    e.scene.selection.item = Some(id);
    (e, id)
}

fn cache(path: &Path, rest: &[DVec3], end_offset: DVec3) {
    let mut writer = MddWriter::new(&[0., 1.], rest.len()).unwrap();
    writer
        .push_frame(rest.iter().copied().map(reflect_z))
        .unwrap();
    writer
        .push_frame(rest.iter().map(|&p| reflect_z(p + end_offset)))
        .unwrap();
    fs::write(path, writer.finish().unwrap()).unwrap();
}

fn shown(e: &Editor, id: u64) -> Evaluated {
    e.mesh_stack
        .current(&e.scene, e.scene.item(id).unwrap())
        .unwrap()
}

fn layout_cache(path: &Path, rest: &[DVec3], pivot: DVec3) {
    let mut writer = MddWriter::new(&[0., 1.], rest.len()).unwrap();
    for translation in [DVec3::new(2., 3., -4.), DVec3::new(6., 7., -8.)] {
        writer
            .push_frame(rest.iter().map(|&point| reflect_z(point + translation)))
            .unwrap();
    }
    let timed = writer.finish().unwrap();
    let mut extended = timed[..16].to_vec();
    for &point in rest {
        for word in (reflect_z(point) + pivot).as_vec3().to_array() {
            extended.extend_from_slice(&word.to_be_bytes());
        }
    }
    extended.extend(&timed[16..]);
    extended.extend(b"MDDE\0\0\0\x01\0\0\0\0");
    fs::write(path, extended).unwrap();
}

fn layout_options(pivot: DVec3) -> CacheCoordinates {
    CacheCoordinates {
        space: CacheSpace::LayoutWorld,
        pivot: Some(pivot),
    }
}

#[test]
fn mdd_layout_binding_requires_explicit_space_pivot_and_unchanged_point_order() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("layout.mdd");
    let standard = temp.path().join("standard.mdd");
    let (mut e, id) = editor();
    let before = e.scene.clone();
    let undo = e.history.undo.len();
    let rest = &before.items[0].mesh.vertices;
    let pivot = DVec3::new(1.25, -2.5, 0.75);
    layout_cache(&path, rest, pivot);
    cache(&standard, rest, DVec3::Y);
    assert!(
        attach(&mut e, id, &path, 0.)
            .unwrap_err()
            .contains("space:layout-world")
    );
    assert!(
        attach_with_options(&mut e, id, &path, 0., layout_options(DVec3::ZERO))
            .unwrap_err()
            .contains("pivot:")
    );
    assert!(
        attach_with_options(&mut e, id, &standard, 0., layout_options(pivot))
            .unwrap_err()
            .contains("space:local")
    );
    let mut reordered = rest.clone();
    reordered.swap(0, 1);
    layout_cache(&path, &reordered, pivot);
    assert!(
        attach_with_options(&mut e, id, &path, 0., layout_options(pivot))
            .unwrap_err()
            .contains("point order")
    );
    assert_eq!(e.scene, before);
    assert_eq!(e.history.undo.len(), undo);

    layout_cache(&path, rest, pivot);
    attach_with_options(&mut e, id, &path, 0., layout_options(pivot)).unwrap();
    let bound = e.scene.clone();
    assert!(relink(&mut e, id, &standard, true).is_err());
    assert_eq!(e.scene, bound);
    let moved = path.with_file_name("moved.mdd");
    fs::rename(path, &moved).unwrap();
    relink(&mut e, id, &moved, false).unwrap();
    assert_eq!(shown(&e, id).statuses, [OpStatus::Ok]);
}

#[test]
fn mdd_layout_world_playback_uses_the_current_item_and_parent_transform() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("layout.mdd");
    let (mut e, id) = editor();
    let rest = e.scene.items[0].mesh.vertices.clone();
    let pivot = DVec3::ZERO;
    layout_cache(&path, &rest, pivot);
    e.scene.new_mesh().unwrap();
    let parent = e.scene.selection.item.unwrap();
    e.scene.set_parent(id, Some(parent), false).unwrap();
    attach_with_options(&mut e, id, &path, 0., layout_options(pivot)).unwrap();
    e.set_current_time(Tick::from_seconds(0.5), false).unwrap();
    let initial = shown(&e, id);

    // The time and mesh are identical. The parent transform must invalidate
    // the cached local coordinates while the recorded world coordinates hold.
    let t = &mut e.scene.item_mut(parent).unwrap().transform;
    t.translation = DVec3::new(-2., 5., 7.);
    t.rotation = DVec3::new(1.2, -0.3, 0.4);
    t.scale = DVec3::new(0.5, 2., 0.25);
    let result = shown(&e, id);
    assert_eq!(result.statuses, [OpStatus::Ok]);
    assert_ne!(initial.mesh.vertices, result.mesh.vertices);
    let world = e.scene.world_matrix(id).unwrap();
    for (&local, &rest) in result.mesh.vertices.iter().zip(&rest) {
        let expected = rest + DVec3::new(4., 5., -6.);
        assert!(world.transform_point3(local).abs_diff_eq(expected, 1e-6));
    }
    e.scene.item_mut(parent).unwrap().transform.scale.x = 0.;
    let failed = shown(&e, id);
    assert!(
        matches!(failed.statuses.as_slice(), [OpStatus::Failed(reason)] if reason.contains("invertible"))
    );
    assert_eq!(failed.mesh.vertices, rest);
}

#[test]
fn mdd_layout_object_export_is_dense_absolute_and_attaches_relative_to_the_pivot() {
    let temp = tempfile::tempdir().unwrap();
    let standard = temp.path().join("generic.mdd");
    let absolute = temp.path().join("layout-object.mdd");
    let (mut e, id) = editor();
    let rest_scene = e.scene.clone();
    let rest = &rest_scene.items[0].mesh.vertices;
    cache(&standard, rest, DVec3::new(0., 1., 0.5));
    // Delay the generic local motion so the export starts with the rest pose
    // on a nonzero scene frame.
    attach(&mut e, id, &standard, 0.125).unwrap();
    let export_args = json!({
        "filename": absolute, "first": 3, "last": 7,
        "space": "layout-object", "pivot": [1.25, -2.5, 0.75]
    });
    crate::command_exec::run(
        &mut e,
        "operandi.mdd.export",
        export_args.as_object().unwrap(),
    )
    .unwrap();
    let bytes = fs::read(&absolute).unwrap();
    let clip = MddClip::from_bytes(bytes).unwrap();
    assert_eq!(clip.format(), MddFormat::Standard);
    assert_eq!(clip.frame_count(), 5);
    assert!(
        clip.times()
            .zip(3..=7)
            .all(|(time, frame)| (time - frame as f64 / 24.).abs() < 1e-8)
    );
    let pivot = DVec3::new(1.25, -2.5, 0.75);
    for (time, frame) in clip.times().zip(3..=7) {
        let expected_offset = DVec3::new(0., 1., 0.5) * ((frame - 3) as f64 / 24.);
        for (file_position, &rest) in clip.sample(time).unwrap().iter().zip(rest) {
            let expected = reflect_z(rest + expected_offset) + pivot;
            assert!(file_position.abs_diff_eq(expected, 1e-6));
        }
    }

    e.scene = rest_scene.clone();
    assert!(attach(&mut e, id, &absolute, 0.).is_err());
    let args = json!({"filename": absolute, "space": "layout-object", "pivot": [1.25, -2.5, 0.75]});
    crate::command_exec::run(&mut e, "operandi.mdd.attach", args.as_object().unwrap()).unwrap();
    e.set_current_time(Tick::from_seconds(7. / 24.), false)
        .unwrap();
    let shown = shown(&e, id);
    assert_eq!(shown.statuses, [OpStatus::Ok]);
    for (&actual, &point) in shown.mesh.vertices.iter().zip(rest) {
        let expected = point + DVec3::new(0., 1., 0.5) / 6.;
        assert!(actual.abs_diff_eq(expected, 1e-6));
    }
}

#[test]
fn mdd_layout_object_rejects_anchors_ambiguous_after_local_quantization() {
    let mesh = Mesh {
        vertices: vec![DVec3::X * 100_000_001., DVec3::X * 100_000_002.],
        ..Default::default()
    };
    let mut writer = MddWriter::new(&[0.], mesh.vertices.len()).unwrap();
    writer
        .push_frame([DVec3::X, DVec3::X * 2.].into_iter())
        .unwrap();
    let clip = MddClip::from_bytes(writer.finish().unwrap()).unwrap();
    let coords = CacheCoordinates {
        space: CacheSpace::LayoutObject,
        pivot: Some(DVec3::X * -100_000_000.),
    };
    // Both local points quantize to 100_000_000 before rebaking. The file
    // positions 1 and 2 are distinct, but their alternate anchors overlap.
    assert!(
        verify_anchor(&mesh, &clip, coords)
            .unwrap_err()
            .contains("ambiguous")
    );
}

#[test]
fn mdd_registered_attach_is_undoable_and_plays_after_save_and_reopen() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("cache.mdd");
    let scene_path = temp.path().join("cache.opscene");
    let (mut e, id) = editor();
    let before = e.scene.clone();
    let base = &before.items[0].mesh;
    let undo = e.history.undo.len();
    cache(&path, &base.vertices, DVec3::new(2., 4., 8.));
    let args = json!({ "filename": path, "offset": 0.25 });
    crate::command_exec::run(&mut e, "operandi.mdd.attach", args.as_object().unwrap()).unwrap();
    assert_eq!(e.history.undo.len(), undo + 1);
    e.dispatch(Command::Undo).unwrap();
    assert_eq!(e.scene, before);
    e.dispatch(Command::Redo).unwrap();
    crate::persistence::save(&scene_path, &e.scene).unwrap();
    e.scene = crate::persistence::load(&scene_path).unwrap();
    let transform = e.scene.items[0].transform.clone();
    e.set_current_time(Tick::from_seconds(0.75), false).unwrap();
    let mid = shown(&e, id);
    assert_eq!(mid.statuses, [OpStatus::Ok]);
    assert_eq!(mid.mesh.faces, base.faces);
    assert_eq!(mid.mesh.attributes, base.attributes);
    assert_eq!(mid.mesh.uv_maps, base.uv_maps);
    assert_eq!(e.scene.items[0].transform, transform);
    assert_eq!(e.scene.items[0].mesh.vertices, base.vertices);
    let expected = base.vertices[0] + DVec3::new(1., 2., 4.);
    assert!(mid.mesh.vertices[0].abs_diff_eq(expected, 1e-6));
    e.set_current_time(Tick::from_seconds(1.25), false).unwrap();
    let last = shown(&e, id);
    assert_eq!(last.statuses, [OpStatus::Ok]);
    assert_ne!(last.mesh.vertices, mid.mesh.vertices);
    let final_scene = e.evaluated(Purpose::Final);
    assert_eq!(final_scene.items[0].mesh.vertices, last.mesh.vertices);
}

#[test]
fn mdd_binding_refuses_wrong_count_order_and_ambiguous_rest_without_history() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("bad.mdd");
    let (mut e, id) = editor();
    let before = e.scene.clone();
    let n = e.history.undo.len();
    let mut order = before.items[0].mesh.vertices.clone();
    cache(&path, &order[1..], DVec3::Y);
    assert!(
        attach(&mut e, id, &path, 0.)
            .unwrap_err()
            .contains("points")
    );
    order.swap(0, 1);
    cache(&path, &order, DVec3::Y);
    assert!(
        attach(&mut e, id, &path, 0.)
            .unwrap_err()
            .contains("point order")
    );
    fs::write(&path, [1, 2, 3]).unwrap();
    assert!(
        attach(&mut e, id, &path, 0.)
            .unwrap_err()
            .contains("header")
    );
    assert_eq!(e.scene, before);
    assert_eq!(e.history.undo.len(), n);

    let last = order.len() - 1;
    e.scene.items[0].mesh.vertices[last] = before.items[0].mesh.vertices[0];
    cache(&path, &e.scene.items[0].mesh.vertices, DVec3::Y);
    assert!(
        attach(&mut e, id, &path, 0.)
            .unwrap_err()
            .contains("ambiguous")
    );
    assert_eq!(e.history.undo.len(), n);
}

#[test]
fn mdd_changed_connectivity_order_and_cache_fail_only_the_playback_row() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("affected.mdd");
    let (mut e, id) = editor();
    let base = e.scene.items[0].mesh.clone();
    cache(&path, &base.vertices, DVec3::Y);
    attach(&mut e, id, &path, 0.).unwrap();
    assert_eq!(shown(&e, id).statuses, [OpStatus::Ok]);
    e.scene.items[0].mesh.faces[0].vertices.rotate_left(1);
    let failed = shown(&e, id);
    assert!(
        matches!(failed.statuses.as_slice(), [OpStatus::Failed(reason)] if reason.contains("topology"))
    );
    assert_eq!(failed.mesh.faces, e.scene.items[0].mesh.faces);
    e.scene.items[0].mesh = base.clone();
    let faces = e.scene.items[0].mesh.faces.len();
    e.scene.items[0].mesh.attributes.representations =
        vec![crate::PolygonRepresentation::CatmullClark; faces];
    assert!(
        matches!(shown(&e, id).statuses.as_slice(), [OpStatus::Failed(reason)] if reason.contains("topology"))
    );
    e.scene.items[0].mesh = base.clone();
    e.scene.items[0].mesh.vertices.swap(0, 1);
    let failed = shown(&e, id);
    assert!(
        matches!(failed.statuses.as_slice(), [OpStatus::Failed(reason)] if reason.contains("point order"))
    );
    assert_eq!(failed.mesh.vertices, e.scene.items[0].mesh.vertices);
    e.scene.items[0].mesh = base;
    // Change both file size and contents so this is independent of filesystem
    // timestamp precision.
    fs::write(&path, [0]).unwrap();
    e.set_current_time(Tick::from_seconds(1.), false).unwrap();
    assert!(
        matches!(shown(&e, id).statuses.as_slice(), [OpStatus::Failed(reason)] if reason.contains("changed"))
    );
    fs::remove_file(&path).unwrap();
    e.set_current_time(Tick::from_seconds(2.), false).unwrap();
    assert!(
        matches!(shown(&e, id).statuses.as_slice(), [OpStatus::Failed(reason)] if reason.contains("Cannot open"))
    );
}

#[test]
fn mdd_registered_export_bakes_scene_frames_in_place_without_overwriting() {
    let temp = tempfile::tempdir().unwrap();
    let source = temp.path().join("original.mdd");
    let output = temp.path().join("baked.mdd");
    let (mut e, id) = editor();
    let rest = e.scene.items[0].mesh.vertices.clone();
    cache(&source, &rest, DVec3::new(2., 3., 4.));
    attach(&mut e, id, &source, 0.).unwrap();
    e.scene.time.rate = crate::time_tick::FrameRate::new(2, 1);
    e.set_current_time(Tick::from_seconds(3.), false).unwrap();
    let before = e.scene.clone();
    let undo = e.history.undo.len();
    let args = json!({ "filename": output, "first": 0, "last": 2 });
    crate::command_exec::run(&mut e, "operandi.mdd.export", args.as_object().unwrap()).unwrap();
    let bytes = fs::read(&output).unwrap();
    let clip = MddClip::from_bytes(bytes.clone()).unwrap();
    assert_eq!(clip.times().collect::<Vec<_>>(), [0., 0.5, 1.]);
    assert_eq!(clip.point_count(), rest.len());
    let expected = reflect_z(rest[0] + DVec3::new(1., 1.5, 2.));
    assert!(clip.sample(0.5).unwrap()[0].abs_diff_eq(expected, 1e-6));
    assert!(
        export(&e, id, 0, 1, &output)
            .unwrap_err()
            .contains("exists")
    );
    assert_eq!(fs::read(&output).unwrap(), bytes);
    assert_eq!(e.scene, before);
    assert_eq!(e.history.undo.len(), undo);
}

#[test]
fn mdd_export_refuses_failed_or_topology_changing_stacks_before_publication() {
    let temp = tempfile::tempdir().unwrap();
    let output = temp.path().join("refused.mdd");
    let (mut e, id) = editor();
    let ref_op = |type_id| OpKind::new(type_id).unwrap();
    e.scene.items[0].mesh_stack = Some(crate::mesh_stack::MeshStack {
        layout: Default::default(),
        next_id: 2,
        ops: vec![MeshOp {
            id: 1,
            name: None,
            enabled: true,
            kind: ref_op(MDD_PLAYBACK_ID),
            selection: vec![],
            falloffs: vec![],
            stash: None,
            unplugged: false,
        }],
    });
    assert!(
        export(&e, id, 0, 1, &output)
            .unwrap_err()
            .contains("Bind a cache")
    );
    e.scene.items[0].mesh_stack.as_mut().unwrap().ops[0].kind = ref_op("pmodel.triangulate.item");
    assert!(
        export(&e, id, 0, 1, &output)
            .unwrap_err()
            .contains("ordered topology")
    );
    assert!(!output.exists());
    assert!(export(&e, id, 1, 0, &output).is_err());
    assert!(!output.exists());
}

#[test]
fn mdd_cache_uses_pivot_relative_object_coordinates() {
    let temp = tempfile::tempdir().unwrap();
    let wrong = temp.path().join("pivot-baked.mdd");
    let right = temp.path().join("object-local.mdd");
    let (mut e, id) = editor();
    e.scene.items[0].transform.translation = DVec3::X;
    e.scene.items[0].mesh.vertices[0].x = -0.625;
    let rest = e.scene.items[0].mesh.vertices.clone();
    let pivot_baked: Vec<_> = rest.iter().map(|&p| p + DVec3::X).collect();
    assert_eq!(pivot_baked[0].x, 0.375);
    cache(&wrong, &pivot_baked, DVec3::Y);
    assert!(
        attach(&mut e, id, &wrong, 0.)
            .unwrap_err()
            .contains("point order")
    );
    cache(&right, &rest, DVec3::Y);
    attach(&mut e, id, &right, 0.).unwrap();
    assert_eq!(shown(&e, id).mesh.vertices[0].x, -0.625);
}

#[test]
#[ignore = "Writes a new generated scene and cache into the Phase 8 QA directory"]
fn mdd_write_gui_fixture() {
    let qa = std::env::var_os("OPERANDI_DEV_DATA").expect("set the Phase 8 QA environment");
    let dir = tempfile::Builder::new()
        .prefix("mdd-fixture-")
        .tempdir_in(qa)
        .unwrap();
    let path = dir.path();
    let (mut e, id) = editor();
    e.scene.items[0].transform = Default::default();
    e.scene.time.end = Tick::from_seconds(1.);
    let rest = &e.scene.items[0].mesh.vertices;
    cache(
        &path.join("reference.mdd"),
        rest,
        DVec3::new(0.5, 0.25, 0.75),
    );
    crate::interchange::export(
        &path.join("rest.lwo"),
        &e.scene,
        crate::interchange::ExportFormat::Lwo3,
    )
    .unwrap();
    crate::persistence::save(&path.join("rest.opscene"), &e.scene).unwrap();
    attach(&mut e, id, &path.join("reference.mdd"), 0.).unwrap();
    export(&e, id, 0, 24, &path.join("baked.mdd")).unwrap();
    println!("MDD QA fixture: {}", dir.keep().display());
}

#[test]
fn mdd_relinks_identical_moved_bytes_as_one_undoable_edit() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("before.mdd");
    let moved = temp.path().join("moved.mdd");
    let saved = temp.path().join("relinked.opscene");
    let (mut e, id) = editor();
    cache(&path, &e.scene.items[0].mesh.vertices, DVec3::Y);
    let op = attach(&mut e, id, &path, 0.25).unwrap().op;
    let row = &mut e.scene.items[0].mesh_stack.as_mut().unwrap().ops[0];
    row.name = Some("Character Motion".into());
    row.enabled = false;
    let before = e.scene.clone();
    let history = e.history.undo.len();
    fs::rename(&path, &moved).unwrap();
    let args = json!({"filename": moved});
    crate::command_exec::run(&mut e, "operandi.mdd.relink", args.as_object().unwrap()).unwrap();
    let row = playback_row(&e.scene.items[0]).unwrap();
    assert_eq!(row.id, op);
    assert_eq!(row.name.as_deref(), Some("Character Motion"));
    assert!(!row.enabled);
    assert_eq!(row.kind.values()["offsetSeconds"], 0.25);
    assert_eq!(row.kind.values()["path"], moved.to_str().unwrap());
    assert_eq!(e.history.undo.len(), history + 1);
    relink(&mut e, id, &moved, false).unwrap();
    assert_eq!(e.history.undo.len(), history + 1);
    let after = e.scene.clone();
    e.dispatch(Command::Undo).unwrap();
    assert_eq!(e.scene, before);
    e.dispatch(Command::Redo).unwrap();
    assert_eq!(e.scene, after);
    crate::persistence::save(&saved, &e.scene).unwrap();
    e.scene = crate::persistence::load(&saved).unwrap();
    e.scene.items[0].mesh_stack.as_mut().unwrap().ops[0].enabled = true;
    e.set_current_time(Tick::from_seconds(1.25), false).unwrap();
    let playback = shown(&e, id);
    assert_eq!(playback.statuses, [OpStatus::Ok]);
    assert!((playback.mesh.vertices[0].y - e.scene.items[0].mesh.vertices[0].y - 1.).abs() < 1e-6);
}

#[test]
fn mdd_replacement_requires_consent_and_the_original_rest_anchor() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("original.mdd");
    let replacement = temp.path().join("replacement.mdd");
    let wrong_order = temp.path().join("wrong-order.mdd");
    let (mut e, id) = editor();
    let mut rest = e.scene.items[0].mesh.vertices.clone();
    cache(&path, &rest, DVec3::Y);
    attach(&mut e, id, &path, 0.).unwrap();
    cache(&replacement, &rest, DVec3::X);
    rest.swap(0, 1);
    cache(&wrong_order, &rest, DVec3::X);
    let before = e.scene.clone();
    assert!(
        relink(&mut e, id, &replacement, false)
            .unwrap_err()
            .contains("replace:true")
    );
    assert!(
        relink(&mut e, id, &wrong_order, true)
            .unwrap_err()
            .contains("point order")
    );
    assert_eq!(e.scene, before);
    e.scene.items[0].mesh.faces[0].vertices.rotate_left(1);
    assert!(
        relink(&mut e, id, &replacement, true)
            .unwrap_err()
            .contains("original rest mesh")
    );
    e.scene = before;
    relink(&mut e, id, &replacement, true).unwrap();
    e.set_current_time(Tick::from_seconds(1.), false).unwrap();
    assert!(
        (shown(&e, id).mesh.vertices[0].x - e.scene.items[0].mesh.vertices[0].x - 1.).abs() < 1e-6
    );
}

#[test]
fn mdd_export_accepts_negative_frame_numbers_from_a_command_line() {
    let temp = tempfile::tempdir().unwrap();
    let (mut e, _) = editor();
    e.scene.time.rate = crate::time_tick::FrameRate::new(2, 1);
    let output = temp.path().join("negative.mdd");
    let line = format!(
        "operandi.mdd.export filename:{{{}}} first:-2 last:1",
        output.display()
    );
    crate::command_line::run_line(&mut e, &line)
        .unwrap()
        .unwrap();
    let clip = MddClip::from_bytes(fs::read(output).unwrap()).unwrap();
    assert_eq!(clip.times().collect::<Vec<_>>(), [-1., -0.5, 0., 0.5]);
}

#[test]
fn mdd_irregular_samples_interpolate_across_negative_time() {
    let mut writer = MddWriter::new(&[-1.25, -0.75, 0.5, 2.75], 1).unwrap();
    for x in [0., 2., 7., -2.] {
        writer.push_frame([DVec3::X * x].into_iter()).unwrap();
    }
    let clip = MddClip::from_bytes(writer.finish().unwrap()).unwrap();
    for (seconds, expected) in [
        (-3., 0.),
        (-1., 1.),
        (-0.75, 2.),
        (0.25, 6.),
        (1.625, 2.5),
        (3., -2.),
    ] {
        assert_eq!(clip.sample(seconds).unwrap()[0].x, expected);
    }
}

#[test]
fn mdd_same_path_relink_refreshes_a_failed_row_while_paused() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("restored.mdd");
    let parked = temp.path().join("parked.mdd");
    let (mut e, id) = editor();
    cache(&path, &e.scene.items[0].mesh.vertices, DVec3::Y);
    attach(&mut e, id, &path, 0.).unwrap();
    fs::rename(&path, &parked).unwrap();
    assert!(matches!(
        shown(&e, id).statuses.as_slice(),
        [OpStatus::Failed(_)]
    ));
    fs::rename(&parked, &path).unwrap();
    let history = e.history.undo.len();
    relink(&mut e, id, &path, false).unwrap();
    assert_eq!(e.history.undo.len(), history);
    assert_eq!(shown(&e, id).statuses, [OpStatus::Ok]);
}

fn resident(path: &str, value: f64) -> CachedClip {
    let mut writer = MddWriter::new(&[0.], 1).unwrap();
    writer.push_frame([DVec3::X * value].into_iter()).unwrap();
    let bytes = writer.finish().unwrap();
    CachedClip {
        path: path.into(),
        stamp: Stamp {
            size: bytes.len() as u64,
            modified: SystemTime::UNIX_EPOCH,
        },
        digest: sha256_hex(&bytes),
        clip: Arc::new(MddClip::from_bytes(bytes).unwrap()),
    }
}

#[test]
fn mdd_cache_retains_recent_clips_within_byte_and_entry_limits() {
    let mut cache = ClipCache(VecDeque::new());
    let a = resident("a.mdd", 1.);
    let b = resident("b.mdd", 2.);
    let c = resident("c.mdd", 3.);
    let stamp = Stamp {
        size: a.stamp.size,
        modified: a.stamp.modified,
    };
    let bytes = a.clip.byte_len() * 2;
    let original = a.clip.clone();
    let digest = a.digest.clone();
    cache.insert(a, bytes);
    cache.insert(b, bytes);
    assert!(Arc::ptr_eq(
        &cache.get(Path::new("a.mdd"), &stamp, &digest).unwrap(),
        &original
    ));
    cache.insert(c, bytes);
    assert_eq!(
        cache
            .0
            .iter()
            .map(|c| c.path.to_str().unwrap())
            .collect::<Vec<_>>(),
        ["c.mdd", "a.mdd"]
    );
    assert_eq!(
        cache.0.iter().map(|c| c.clip.byte_len()).sum::<usize>(),
        bytes
    );

    let revision = resident("a.mdd", 4.);
    let revised_digest = revision.digest.clone();
    cache.insert(revision, bytes);
    assert!(cache.get(Path::new("a.mdd"), &stamp, &digest).is_none());
    assert!(
        cache
            .get(Path::new("a.mdd"), &stamp, &revised_digest)
            .is_some()
    );
    for i in 0..MAX_CACHED_CLIPS * 2 {
        cache.insert(resident(&format!("clip-{i}.mdd"), 1.), MAX_BYTES);
    }
    assert_eq!(cache.0.len(), MAX_CACHED_CLIPS);
}

#[test]
#[ignore = "Opt-in timing and cache residency probe for generated clips"]
fn mdd_multi_cache_probe() {
    const POINTS: usize = 16_384;
    const FRAMES: usize = 64;
    let temp = tempfile::tempdir().unwrap();
    let times: Vec<_> = (0..FRAMES).map(|n| n as f64 / 24.).collect();
    let mut inputs = Vec::new();
    for offset in [0., 1., 2.] {
        let file = temp.path().join(format!("clip-{offset}.mdd"));
        let mut writer = MddWriter::new(&times, POINTS).unwrap();
        for (frame, _) in times.iter().enumerate() {
            writer
                .push_frame((0..POINTS).map(|point| DVec3::new(point as f64, offset, frame as f64)))
                .unwrap();
        }
        let bytes = writer.finish().unwrap();
        let digest = sha256_hex(&bytes);
        fs::write(&file, bytes).unwrap();
        inputs.push((file, digest));
    }
    let start = std::time::Instant::now();
    let original: Vec<_> = inputs
        .iter()
        .map(|(file, digest)| playback_clip(file, digest).unwrap())
        .collect();
    let load = start.elapsed();
    let start = std::time::Instant::now();
    for (frame, &seconds) in times.iter().enumerate() {
        for (index, (file, digest)) in inputs.iter().enumerate() {
            let clip = playback_clip(file, digest).unwrap();
            assert!(
                Arc::ptr_eq(&clip, &original[index]),
                "cached bytes must be reused across clips"
            );
            let sample = clip.sample(seconds).unwrap();
            assert!(sample[0].abs_diff_eq(DVec3::new(0., index as f64, frame as f64), 1e-5));
        }
    }
    let sample = start.elapsed();
    let resident = original.iter().map(|clip| clip.byte_len()).sum::<usize>();
    assert!(resident <= MAX_BYTES);
    let mut e = Editor::default();
    let items: Vec<_> = inputs
        .iter()
        .enumerate()
        .map(|(index, (file, _))| {
            e.scene.new_mesh().unwrap();
            let item = e.scene.selection.item.unwrap();
            e.scene.item_mut(item).unwrap().mesh.vertices = (0..POINTS)
                .map(|point| DVec3::new(point as f64, index as f64, 0.))
                .collect();
            attach(&mut e, item, file, 0.).unwrap();
            item
        })
        .collect();
    let begin = std::time::Instant::now();
    for (frame, &seconds) in times.iter().enumerate() {
        e.scene.time.current = Tick::from_seconds(seconds);
        for (index, &item) in items.iter().enumerate() {
            let shown = shown(&e, item);
            assert_eq!(shown.statuses, [OpStatus::Ok]);
            assert!(
                shown.mesh.vertices[0]
                    .abs_diff_eq(DVec3::new(0., index as f64, -(frame as f64)), 1e-5)
            );
        }
    }
    let stack = begin.elapsed();
    println!(
        "3 clips, {POINTS} points × {FRAMES} frames each, {resident} retained bytes, load {load:?}, 192 interpolated samples {sample:?}, 192 point-only Mesh Stack samples {stack:?}"
    );
}

#[test]
fn mdd_streamed_export_matches_memory_and_removes_a_failed_temporary() {
    let temp = tempfile::tempdir().unwrap();
    let output = temp.path().join("streamed.mdd");
    let reference = temp.path().join("reference.mdd");
    let collapses = temp.path().join("collapses.mdd");
    let failure = temp.path().join("failure.mdd");
    let (mut e, id) = editor();
    let rest = e.scene.items[0].mesh.vertices.clone();
    e.scene.time.rate = crate::time_tick::FrameRate::new(1, 1);
    cache(&reference, &rest, DVec3::ZERO);
    export(&e, id, 0, 1, &output).unwrap();
    assert_eq!(fs::read(&output).unwrap(), fs::read(&reference).unwrap());
    assert!(
        export(&e, id, i64::MAX, i64::MAX, &failure)
            .unwrap_err()
            .contains("supported time range")
    );

    let mut bad = MddWriter::new(&[0., 1.], rest.len()).unwrap();
    bad.push_frame(rest.iter().copied().map(reflect_z)).unwrap();
    bad.push_frame((0..rest.len()).map(|_| DVec3::ZERO))
        .unwrap();
    fs::write(&collapses, bad.finish().unwrap()).unwrap();
    attach(&mut e, id, &collapses, 0.).unwrap();
    let paths = || {
        fs::read_dir(temp.path())
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect::<std::collections::BTreeSet<_>>()
    };
    let before = paths();
    assert!(
        export(&e, id, 0, 1, &failure)
            .unwrap_err()
            .contains("MDD frame 1")
    );
    assert_eq!(paths(), before);
}

#[test]
fn mdd_wire_order_tracks_independent_point_trajectories() {
    // Independent wire fixture: two points per sample, in order. Their
    // trajectories cross, so sorting either frame changes the result.
    let mut bytes = vec![0, 0, 0, 2, 0, 0, 0, 2];
    for word in [
        0_f32, 1., -2., 7., 3., 2., 5., 6., 5., 11., -1., -4., 2., 9.,
    ] {
        bytes.extend_from_slice(&word.to_be_bytes());
    }
    let clip = MddClip::from_bytes(bytes.clone()).unwrap();
    let first = [DVec3::new(-2., 7., 3.), DVec3::new(2., 5., 6.)];
    let last = [DVec3::new(5., 11., -1.), DVec3::new(-4., 2., 9.)];
    assert_eq!(clip.sample(0.).unwrap(), first);
    assert_eq!(clip.sample(1.).unwrap(), last);
    assert_eq!(
        clip.sample(0.5).unwrap(),
        [DVec3::new(1.5, 9., 1.), DVec3::new(-1., 3.5, 7.5)]
    );
    let mut writer = MddWriter::new(&[0., 1.], 2).unwrap();
    writer.push_frame(first.into_iter()).unwrap();
    writer.push_frame(last.into_iter()).unwrap();
    assert_eq!(writer.finish().unwrap(), bytes);
}

#[test]
#[ignore = "Opt-in playback probe for three generated quad meshes"]
fn mdd_surface_cache_probe() {
    const SIDE: usize = 128;
    const FRAMES: usize = 64;
    let temp = tempfile::tempdir().unwrap();
    let mut e = Editor::default();
    let rate = e.scene.time.rate;
    let times: Vec<_> = (0..FRAMES)
        .map(|frame| rate.tick_of(frame as i64).seconds())
        .collect();
    let vertices: Vec<_> = (0..SIDE * SIDE)
        .map(|point| DVec3::new((point % SIDE) as f64, 0., (point / SIDE) as f64))
        .collect();
    let faces: Vec<_> = (0..SIDE - 1)
        .flat_map(|row| {
            (0..SIDE - 1).map(move |column| {
                let point = row * SIDE + column;
                crate::Face {
                    vertices: [point, point + SIDE, point + SIDE + 1, point + 1]
                        .map(|v| v as u32)
                        .to_vec(),
                    uv: None,
                    material: String::new(),
                    smooth: true,
                    part: None,
                    material_label: None,
                }
            })
        })
        .collect();
    let mut ids = Vec::new();
    for scale in [1., 2., 3.] {
        let path = temp.path().join(format!("grid-{scale}.mdd"));
        let mut writer = MddWriter::new(&times, vertices.len()).unwrap();
        for frame in 0..FRAMES {
            writer
                .push_frame(vertices.iter().map(|&p| {
                    let y = scale * p.x / (SIDE - 1) as f64 * frame as f64 / (FRAMES - 1) as f64;
                    reflect_z(DVec3::new(p.x, y, p.z))
                }))
                .unwrap();
        }
        fs::write(&path, writer.finish().unwrap()).unwrap();
        e.scene.new_mesh().unwrap();
        let item = e.scene.selection.item.unwrap();
        e.scene.item_mut(item).unwrap().mesh = Mesh {
            vertices: vertices.clone(),
            faces: faces.clone().into(),
            ..Default::default()
        }
        .into();
        attach(&mut e, item, &path, 0.).unwrap();
        ids.push((item, scale));
    }
    let start = std::time::Instant::now();
    for frame in 0..FRAMES {
        e.scene.time.current = rate.tick_of(frame as i64);
        for &(item, scale) in &ids {
            let result = shown(&e, item);
            assert_eq!(result.statuses, [OpStatus::Ok]);
            assert_eq!(result.mesh.faces.len(), faces.len());
            let expected = scale * frame as f64 / (FRAMES - 1) as f64;
            assert!((result.mesh.vertices[SIDE - 1].y - expected).abs() < 1e-6);
        }
    }
    println!(
        "3 meshes, {} quads and {} points each, 192 Mesh Stack samples {:?}",
        faces.len(),
        vertices.len(),
        start.elapsed()
    );
}

#[path = "meshop_mdd_pivot_qa.rs"]
mod pivot_qa;
