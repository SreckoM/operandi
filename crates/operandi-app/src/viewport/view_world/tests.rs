//! Exercise the resident frame without a graphics device so these guards
//! run on every builder. Inspect what is actually submitted to the renderer.
use super::*;
use crate::tests::box_app;
use std::collections::BTreeSet;

fn frame(app: &mut Operandi, scene: &Scene, hover: Option<u64>) -> gpu::WorldDraw {
    let ctx = Context::default();
    let mut orbit = app.resident_cache.orbit_views.take(app.drawing_view, 0);
    orbit.prepare(app, scene, None, true);
    let mut instancers = super::super::view_item_sets::InstancerDraw::default();
    let plan = orbit.world_items(app, scene, None, &mut instancers);
    app.gpu_memory.fill.begin(true);
    let draw = WorldFrame {
        editor: &app.editor,
        camera: &app.camera,
        display: &app.display,
        volumes: &mut app.volumes,
        splat_clouds: &mut app.splat_clouds,
        resident_cache: &mut app.resident_cache,
        plan: &plan,
        instance_refused: &mut instancers.batches.refused,
        gpu_memory: &mut app.gpu_memory,
        viewport_gpu: &mut app.viewport_gpu,
        subdivision_cache: &app.subdivision_cache,
        viewport_preferences: &app.viewport_preferences,
        selection_preferences: &app.selection_preferences,
        navigation: &app.navigation,
        preset_browser: &app.preset_browser,
        mesh_items_preferences: &app.mesh_items_preferences,
        anim_ui: &app.anim_ui,
        show_locked: app.show_locked,
        orbit_items: &orbit,
        display_scene: scene,
        r: Rect::from_min_size(Pos2::ZERO, vec2(900., 600.)),
        ctx: &ctx,
        view_started: std::time::Instant::now(),
        env_light: &None,
        whole: &None,
        resident: &orbit.resident,
        waiting_wire: Color32::WHITE,
        hover: hover.map(|id| (id, 0, 0.)),
        polygon_rollovers: true,
        mirror_vertices: &BTreeSet::new(),
        mirror_faces: &BTreeSet::new(),
        item_style: true,
        item_outline: true,
        whole_rollover: hover,
        strips: &Default::default(),
        selections_drawn: true,
        wide_wire: false,
        radii: [2., 3.],
    }
    .build();
    app.resident_cache
        .orbit_views
        .keep(app.drawing_view, 0, orbit);
    draw
}

fn current(app: &mut Operandi, hover: Option<u64>) -> gpu::WorldDraw {
    let scene = app.editor.scene.clone();
    frame(app, &scene, hover)
}

#[test]
fn world_items_orbit_reuses_draw_rows_and_updates_hover_and_selection() {
    let mut app = box_app();
    app.run(Command::Mode(Mode::Item));
    app.display.settings.drawing.selected_outline = true;
    app.display.settings.drawing.selected_filling = true;
    let id = app.editor.scene.active().unwrap().id;
    app.camera.view = crate::camera::View::Perspective;
    let first = current(&mut app, None);
    assert!(first.whole_selected.contains(&id) && first.outlined.contains(&id));
    let resolved = app
        .resident_cache
        .orbit_views
        .get(app.drawing_view)
        .resolutions
        .get();
    assert!(resolved > 0);

    app.camera.yaw += 0.5;
    let hovered = current(&mut app, Some(id));
    assert_ne!(first.camera, hovered.camera);
    assert!(hovered.outlined_rollover.contains(&id) && hovered.whole_rollover.contains(&id));
    assert!(!hovered.overlay.edges.is_empty());
    let away = current(&mut app, None);
    assert!(away.outlined_rollover.is_empty() && away.whole_rollover.is_empty());
    assert!(away.overlay.edges.is_empty());
    assert_eq!(
        app.resident_cache
            .orbit_views
            .get(app.drawing_view)
            .resolutions
            .get(),
        resolved
    );

    app.editor.scene.select_item(None);
    app.editor.scene.last_mesh.0 = None;
    let cleared = current(&mut app, None);
    assert!(cleared.whole_selected.is_empty() && cleared.outlined.is_empty());
    assert_eq!(cleared.items[0].4, gpu::LookGroup::Inactive);
    app.display.settings.drawing.inactive_invisible = true;
    assert_eq!(current(&mut app, None).items[0].4, gpu::LookGroup::Hidden);
}

#[test]
fn world_items_follow_edits_history_time_and_evaluated_inputs() {
    let mut app = box_app();
    let id = app.editor.scene.active().unwrap().id;
    let before = current(&mut app, None);
    app.run(Command::NewMesh);
    let with_new = current(&mut app, None);
    assert_eq!(with_new.items.len(), before.items.len() + 1);
    app.run(Command::Undo);
    assert_eq!(current(&mut app, None).items.len(), before.items.len());
    app.run(Command::Redo);
    assert_eq!(current(&mut app, None).items.len(), with_new.items.len());

    let builds = app
        .resident_cache
        .orbit_views
        .get(app.drawing_view)
        .resolutions
        .get();
    app.editor.scene.time.current.0 += 1;
    current(&mut app, None);
    assert!(
        app.resident_cache
            .orbit_views
            .get(app.drawing_view)
            .resolutions
            .get()
            > builds
    );

    let mut evaluated = app.editor.scene.clone();
    evaluated.item_mut(id).unwrap().transform.translation = DVec3::X;
    let moved = frame(&mut app, &evaluated, None);
    let original = before.items.iter().find(|row| row.0 == id).unwrap();
    let changed = moved.items.iter().find(|row| row.0 == id).unwrap();
    assert!(original.1 != changed.1 || original.5 != changed.5);
    evaluated.item_mut(id).unwrap().visible = false;
    assert!(
        frame(&mut app, &evaluated, None)
            .items
            .iter()
            .all(|row| row.0 != id)
    );
}

#[test]
fn world_items_follow_residency_and_unstamped_draw_inputs() {
    let mut app = box_app();
    let id = app.editor.scene.active().unwrap().id;
    let drawn = current(&mut app, None);
    app.resident_cache.forget(id);
    assert_ne!(current(&mut app, None).items[0].1, drawn.items[0].1);
    app.gpu_memory.manual_unloads.insert(id);
    let boxed = current(&mut app, None);
    assert!(boxed.items.is_empty());
    assert!(!boxed.overlay.edges.is_empty());
    app.gpu_memory.manual_unloads.clear();
    assert!(!current(&mut app, None).items.is_empty());

    let old = app
        .resident_cache
        .orbit_views
        .get(app.drawing_view)
        .resolutions
        .get();
    app.editor.scene.smoothing.angle += 1.;
    current(&mut app, None);
    assert!(
        app.resident_cache
            .orbit_views
            .get(app.drawing_view)
            .resolutions
            .get()
            > old
    );
}

#[test]
fn world_items_reuse_batches_and_refresh_detail_distance_refusals_and_box_colour() {
    use super::super::{orbit_items::OrbitItems, view_item_sets::InstancerDraw};
    use crate::view_display::ReplicatorDisplay;
    use std::sync::Arc;

    let mut app = box_app();
    let proto = app.editor.scene.active().unwrap().clone();
    app.run(Command::AddItem(
        operandi_core::item_list::AddItemKind::Replicator,
    ));
    let owner = app.editor.scene.selection.item.unwrap();
    let mut shown = app.editor.scene.clone();
    let mut copy = proto.clone();
    copy.id = operandi_core::replicator::copy_id(owner, 0);
    let id = copy.id;
    shown.items.push(copy);
    app.display.settings.drawing.replicators = ReplicatorDisplay::All;
    let mut orbit = OrbitItems::default();
    orbit.prepare(&app, &shown, None, true);
    let mut instancers = InstancerDraw::default();
    let first = orbit.world_items(&app, &shown, None, &mut instancers);
    assert!(first.instanced.members.contains(&id));
    app.camera.yaw += 0.25;
    let turned = orbit.world_items(&app, &shown, None, &mut instancers);
    assert!(Arc::ptr_eq(&first, &turned));
    let lod = [id].into();
    let boxed = orbit.world_items(&app, &shown, Some(&lod), &mut instancers);
    assert!(!boxed.instanced.members.contains(&id));
    assert_eq!(boxed.replica_boxes.len(), 1);
    app.display.settings.drawing.inactive_same_as_active = false;
    app.display.settings.inactive.wire_color = Some([45, 67, 89]);
    let recolored = orbit.world_items(&app, &shown, Some(&lod), &mut instancers);
    assert_ne!(boxed.replica_boxes[0].1, recolored.replica_boxes[0].1);
    instancers
        .batches
        .refused
        .insert(first.instanced.batches[0].list.id);
    let individual = orbit.world_items(&app, &shown, None, &mut instancers);
    assert!(individual.instanced.batches.is_empty());
    assert!(individual.held.contains(&id));
    assert!(
        individual
            .rows
            .iter()
            .any(|row| shown.items[row.index].id == id)
    );
}

#[test]
fn world_items_component_selection_refreshes_edges_and_point_xray() {
    let mut app = box_app();
    app.run(Command::Mode(Mode::Edge));
    let plain = current(&mut app, None);
    app.editor.scene.selection.edges.push((0, 1));
    let marked = current(&mut app, None);
    assert!(marked.xray_edges.len() > plain.xray_edges.len());
    app.camera.yaw += 0.2;
    assert_eq!(current(&mut app, None).xray_edges, marked.xray_edges);
    app.editor.scene.selection.edges.clear();
    assert_eq!(current(&mut app, None).xray_edges, plain.xray_edges);
    app.run(Command::Mode(Mode::Vertex));
    app.editor.scene.selection.vertices = vec![0, 1].into();
    let selected = current(&mut app, None);
    assert_eq!(
        selected.dots[0].4 as usize + 2 * CORNERS_PER_DOT,
        selected.dots[0].2.len()
    );
}

#[test]
fn world_items_cull_again_with_the_new_camera() {
    let mut app = box_app();
    app.run(Command::Mode(Mode::Item));
    app.editor.scene.select_item(None);
    app.editor.scene.last_mesh.0 = None;
    app.display.settings.drawing.inactive_invisible = false;
    let near = app.camera.distance;
    assert_eq!(current(&mut app, None).items[0].4, gpu::LookGroup::Inactive);
    let resolved = app
        .resident_cache
        .orbit_views
        .get(app.drawing_view)
        .resolutions
        .get();
    app.camera.distance = 1_000_000.;
    assert_eq!(current(&mut app, None).items[0].4, gpu::LookGroup::Hidden);
    app.camera.distance = near;
    assert_eq!(current(&mut app, None).items[0].4, gpu::LookGroup::Inactive);
    assert_eq!(
        app.resident_cache
            .orbit_views
            .get(app.drawing_view)
            .resolutions
            .get(),
        resolved
    );
}

#[test]
fn world_items_two_views_keep_their_own_draw_rows() {
    let mut app = box_app();
    app.editor.scene.select_item(None);
    app.editor.scene.last_mesh.0 = None;
    let first_view = app.drawing_view;
    assert_eq!(current(&mut app, None).items[0].4, gpu::LookGroup::Inactive);
    let resolved = app
        .resident_cache
        .orbit_views
        .get(first_view)
        .resolutions
        .get();
    app.drawing_view += 1;
    app.display.settings.drawing.inactive_invisible = true;
    assert_eq!(current(&mut app, None).items[0].4, gpu::LookGroup::Hidden);
    app.drawing_view = first_view;
    app.display.settings.drawing.inactive_invisible = false;
    assert_eq!(current(&mut app, None).items[0].4, gpu::LookGroup::Inactive);
    assert_eq!(
        app.resident_cache
            .orbit_views
            .get(first_view)
            .resolutions
            .get(),
        resolved
    );
}
