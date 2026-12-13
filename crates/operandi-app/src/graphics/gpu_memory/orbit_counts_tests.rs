use crate::{Operandi, tests::draw};
use eframe::egui::{Context, vec2};
use glam::DVec3;
use operandi_core::Mesh;
use std::sync::Arc;

#[test]
fn orbit_items_triangle_counts_follow_residency_edits_and_visibility() {
    let mut app = Operandi::empty();
    app.editor.scene.new_mesh().unwrap();
    let item = app.editor.scene.active_mut().unwrap();
    item.mesh = Mesh::box_mesh(DVec3::ZERO, DVec3::ONE, 0).unwrap().into();
    let id = item.id;
    let before = app.triangles_in(&app.editor.scene);
    assert!(before.contains(&(id, 12, false)));
    app.camera.yaw += 1.;
    assert!(Arc::ptr_eq(&before, &app.triangles_in(&app.editor.scene)));
    assert_eq!(app.drawn_triangles(), 12);

    let ctx = Context::default();
    crate::theme::install(&ctx);
    app.force_resident = true;
    draw(&mut app, &ctx, vec2(1000., 700.), vec![]);
    let held = app.triangles_in(&app.editor.scene);
    assert!(held.contains(&(id, 12, true)));
    app.resident_cache.forget(id);
    assert!(
        app.triangles_in(&app.editor.scene)
            .contains(&(id, 12, false))
    );
    app.gpu_memory.manual_unloads.insert(id);
    assert!(
        !app.triangles_in(&app.editor.scene)
            .iter()
            .any(|r| r.0 == id)
    );
    app.gpu_memory.manual_unloads.clear();

    app.editor.scene.item_mut(id).unwrap().visible = false;
    assert_eq!(app.drawn_triangles(), 0);
    assert!(
        !app.triangles_in(&app.editor.scene)
            .iter()
            .any(|r| r.0 == id)
    );
    app.editor.scene.item_mut(id).unwrap().visible = true;
    app.editor.scene.item_mut(id).unwrap().mesh = Mesh::default().into();
    assert_eq!(app.drawn_triangles(), 0);
    assert!(
        app.triangles_in(&app.editor.scene)
            .contains(&(id, 0, false))
    );
    app.editor.scene.items.retain(|i| i.id != id);
    assert!(
        !app.triangles_in(&app.editor.scene)
            .iter()
            .any(|r| r.0 == id)
    );
}
