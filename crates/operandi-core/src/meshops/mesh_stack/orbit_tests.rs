//! Guard the viewport entry point: counting op runs alone misses a full recipe
//! comparison that finds the output was already current.
use super::*;
use crate::{Command, Editor, Scene};

fn display(editor: &Editor) -> Scene {
    editor.evaluated_display().unwrap()
}

fn checks(editor: &Editor) -> u64 {
    editor.mesh_stack.input_checks.load(Ordering::Relaxed)
}

fn stack_mut(editor: &mut Editor, id: u64) -> &mut MeshStack {
    editor
        .scene
        .item_mut(id)
        .unwrap()
        .mesh_stack
        .as_mut()
        .unwrap()
}

fn setting(
    key: &str,
    value: impl Into<serde_json::Value>,
) -> serde_json::Map<String, serde_json::Value> {
    [(key.to_owned(), value.into())].into_iter().collect()
}

fn cube() -> Editor {
    let mut editor = Editor::default();
    editor.scene.new_mesh().unwrap();
    editor.scene.selection.mode = crate::Mode::Item;
    editor
        .dispatch(Command::MeshOpCreate("prim.cube.item".into()))
        .unwrap();
    editor
}

#[test]
fn mesh_stack_orbit_reuses_inputs_and_the_displayed_item_list() {
    let editor = cube();
    let shown = display(&editor);
    let checked = checks(&editor);
    for _ in 0..60 {
        let next = display(&editor);
        assert_eq!(checks(&editor), checked);
        assert_eq!(next.items.stamp(), shown.items.stamp());
    }
}

fn max_x(scene: &crate::Scene, id: u64) -> f64 {
    scene
        .item(id)
        .unwrap()
        .mesh
        .vertices
        .iter()
        .map(|p| p.x)
        .fold(f64::NEG_INFINITY, f64::max)
}

#[test]
fn mesh_stack_orbit_tracks_edits_undo_redo_and_base_edit() {
    let mut editor = cube();
    let item = editor.scene.active().unwrap().id;
    let row = editor
        .scene
        .active()
        .unwrap()
        .mesh_stack
        .as_ref()
        .unwrap()
        .ops[0]
        .id;
    let before = max_x(&display(&editor), item);
    editor
        .dispatch(Command::MeshOpSet {
            op: crate::mesh_stack_editor::OpRef { item, op: row },
            values: setting("sizeX", 4.),
        })
        .unwrap();
    assert_eq!(max_x(&display(&editor), item), 2.);
    editor.dispatch(Command::Undo).unwrap();
    assert_eq!(max_x(&display(&editor), item), before);
    editor.dispatch(Command::Redo).unwrap();
    assert_eq!(max_x(&display(&editor), item), 2.);
    editor.base_edit = Some(item);
    assert!(editor.evaluated_display().is_none());
}

#[test]
fn mesh_stack_orbit_carries_current_selection_look_and_unrelated_items() {
    let mut editor = cube();
    let id = editor.scene.active().unwrap().id;
    editor.scene.new_mesh().unwrap();
    let plain = editor.scene.active().unwrap().id;
    editor.scene.selection.faces.push(7);
    let shown = display(&editor);
    assert_eq!(&*shown.selection.faces, &[7]);
    let checked = checks(&editor);
    editor.scene.select_item(Some(id));
    editor.scene.selection.faces.push(3);
    editor.scene.item_draw_size = 2.;
    let shown = display(&editor);
    assert_eq!(shown.selection.item, Some(id));
    assert!(shown.selection.faces.is_empty());
    assert_eq!(shown.item_draw_size, 2.);
    editor.scene.item_mut(plain).unwrap().visible = false;
    assert!(!display(&editor).item(plain).unwrap().visible);
    editor.scene.items.retain(|i| i.id != plain);
    assert!(display(&editor).item(plain).is_none());
    assert_eq!(checks(&editor), checked);
}

fn merge_source(editor: &mut Editor, source: u64) -> u64 {
    editor.scene.new_mesh().unwrap();
    let item = editor.scene.active_mut().unwrap();
    item.mesh_stack = Some(MeshStack {
        ops: vec![stack_op(
            1,
            OpKind::new(crate::mesh_stack_items::MERGE_MESHES_OP)
                .unwrap()
                .with_values(&setting("sources", vec![source]))
                .unwrap(),
        )],
        next_id: 2,
    });
    item.id
}

#[test]
fn mesh_stack_orbit_tracks_linked_edits_removal_and_same_tick_poses() {
    let mut editor = cube();
    let source = editor.scene.active().unwrap().id;
    let reader = merge_source(&mut editor, source);
    let shown = display(&editor);
    let edge = max_x(&shown, source);
    assert_eq!(max_x(&shown, reader), edge);
    let checked = checks(&editor);
    editor.scene.new_mesh().unwrap();
    assert_eq!(max_x(&display(&editor), reader), edge);
    assert_eq!(checks(&editor), checked);
    editor
        .scene
        .item_mut(source)
        .unwrap()
        .transform
        .translation
        .x = 3.;
    assert_eq!(max_x(&display(&editor), reader), edge + 3.);
    let posed = DMat4::from_translation(glam::DVec3::X * 6.);
    editor.scene.physics_poses = crate::physics_items::PhysicsPoses::new([(source, posed)].into());
    assert_eq!(max_x(&display(&editor), reader), edge + 6.);
    let old = editor.scene.item(source).unwrap().clone();
    editor.scene.items.retain(|i| i.id != source);
    assert!(display(&editor).item(reader).unwrap().mesh.faces.is_empty());
    editor.scene.items.push(old);
    assert_eq!(max_x(&display(&editor), reader), edge + 6.);
}

#[test]
fn mesh_stack_orbit_follows_transitive_time_without_rechecking_static_stacks() {
    let mut editor = cube();
    let independent = editor.scene.active().unwrap().id;
    editor.scene.new_mesh().unwrap();
    editor
        .dispatch(Command::MeshOpCreate("prim.cube.item".into()))
        .unwrap();
    let source = editor.scene.active().unwrap().id;
    // An unapproved Python op passes its input through, but reads time when
    // requested. Its caller must still see a changed input recipe.
    let kind = OpKind::from_raw(
        crate::meshop_python::PYTHON_MESHOP,
        1,
        serde_json::json!({"code": "# scene_time"}),
    );
    assert!(kind.uses_time());
    let timed = stack_mut(&mut editor, source);
    timed.ops.push(stack_op(timed.next_id, kind));
    timed.next_id += 1;
    let middle = merge_source(&mut editor, source);
    let reader = merge_source(&mut editor, middle);
    let runtime = &editor.mesh_stack;
    let read = |id, scene: &crate::Scene| runtime.current(scene, scene.item(id).unwrap()).unwrap();
    read(independent, &editor.scene);
    read(reader, &editor.scene);
    let checked = runtime.input_checks.load(Ordering::Relaxed);
    editor.scene.time.current.0 += 1;
    read(independent, &editor.scene);
    assert_eq!(runtime.input_checks.load(Ordering::Relaxed), checked);
    read(reader, &editor.scene);
    assert_eq!(runtime.input_checks.load(Ordering::Relaxed), checked + 3);
    read(reader, &editor.scene);
    assert_eq!(runtime.input_checks.load(Ordering::Relaxed), checked + 3);
}

fn stack_op(id: u64, kind: OpKind) -> MeshOp {
    MeshOp {
        id,
        kind,
        enabled: true,
        name: None,
        selection: vec![],
        falloffs: vec![],
    }
}

#[test]
fn mesh_stack_orbit_checks_selection_inputs_outside_the_item_list() {
    let mut editor = cube();
    let selection = &mut editor.scene.selection_items;
    let row = selection.add(crate::meshop_selection::SelKind::Index {
        index: "0".into(),
        made_on: None,
    });
    let item = editor.scene.active_mut().unwrap();
    item.mesh_stack.as_mut().unwrap().ops[0]
        .selection
        .push(SelLink::new(row));
    let before = editor.scene.items.stamp();
    display(&editor);
    let checked = checks(&editor);
    let runs = editor.mesh_stack.op_runs();
    editor.scene.selection_items.get_mut(row).unwrap().kind =
        crate::meshop_selection::SelKind::Index {
            index: "2".into(),
            made_on: None,
        };
    assert_eq!(editor.scene.items.stamp(), before);
    display(&editor);
    assert_eq!(checks(&editor), checked + 1);
    assert_eq!(editor.mesh_stack.op_runs(), runs + 1);
}

#[test]
fn mesh_stack_orbit_background_placeholder_and_deferred_edits_settle() {
    let mut editor = cube();
    let id = editor.scene.active().unwrap().id;
    editor.mesh_stack.forget_results();
    editor.mesh_stack.set_background(true, None);
    let _ = editor.evaluated_display();
    editor.mesh_stack.wait();
    let shown = display(&editor);
    let extent = max_x(&shown, id);
    assert!(extent > 0.);
    editor.mesh_stack.set_interaction(Interaction {
        dragging: true,
        defer: true,
    });
    let op = &mut stack_mut(&mut editor, id).ops[0];
    op.kind = op.kind.with_values(&setting("sizeX", 8.)).unwrap();
    assert_eq!(max_x(&display(&editor), id), extent);
    editor.mesh_stack.set_interaction(Interaction::default());
    let _ = editor.evaluated_display();
    editor.mesh_stack.wait();
    assert_eq!(max_x(&display(&editor), id), 4.);
}

#[test]
fn mesh_stack_orbit_reads_a_changed_base_mesh() {
    let mut editor = cube();
    let id = editor.scene.active().unwrap().id;
    stack_mut(&mut editor, id).ops[0].enabled = false;
    assert!(display(&editor).item(id).unwrap().mesh.vertices.is_empty());
    let new_base = Mesh::box_mesh(glam::DVec3::ZERO, glam::DVec3::ONE, 0).unwrap();
    editor.scene.item_mut(id).unwrap().mesh = new_base.clone().into();
    assert_eq!(*display(&editor).item(id).unwrap().mesh, new_base);
}

#[test]
fn mesh_stack_orbit_finds_new_hierarchy_inputs_and_moved_ancestors() {
    let mut editor = cube();
    let root = editor.scene.active().unwrap().id;
    let reader = merge_source(&mut editor, root);
    let merge = &mut stack_mut(&mut editor, reader).ops[0];
    merge.kind = merge.kind.with_values(&setting("hierarchy", true)).unwrap();
    let faces = display(&editor).item(reader).unwrap().mesh.faces.len();
    assert_eq!(faces, 6);
    editor.scene.new_mesh().unwrap();
    let child = editor.scene.active().unwrap().id;
    editor
        .dispatch(Command::MeshOpCreate("prim.cube.item".into()))
        .unwrap();
    editor.scene.item_mut(child).unwrap().parent = Some(root);
    assert_eq!(
        display(&editor).item(reader).unwrap().mesh.faces.len(),
        2 * faces
    );

    // A direct link must still follow edits to an ancestor of its source.
    let direct = merge_source(&mut editor, child);
    let before = max_x(&display(&editor), direct);
    editor.scene.item_mut(root).unwrap().transform.translation.x = 2.;
    assert_eq!(max_x(&display(&editor), direct), before + 2.);
}

#[test]
fn mesh_stack_orbit_releases_the_projected_list_when_its_items_are_removed() {
    let mut editor = cube();
    let _ = display(&editor);
    let projected = Arc::downgrade(editor.mesh_stack.lock().substitution.as_ref().unwrap());
    editor.scene.items.clear();
    editor.mesh_stack.retain(&editor.scene);
    assert!(projected.upgrade().is_none());
    assert!(editor.evaluated_display().is_none());
}
