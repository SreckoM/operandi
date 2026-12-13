use super::*;
use crate::items::replicator_ui::BOX_SCANS;
use crate::viewport::{replica_boxes::GATHERED, view_item_sets::InstancerDraw};
use operandi_core::replicator::Replicator;

struct Fixture {
    app: Operandi,
    ctx: Context,
    rep: u64,
    cloud: u64,
    source: u64,
}

impl Fixture {
    fn new() -> Self {
        let mut app = crate::tests::box_app();
        let source = app.editor.scene.active().unwrap().id;
        app.run(Command::NewMesh);
        let cloud = app.editor.scene.active().unwrap().id;
        app.editor.scene.item_mut(cloud).unwrap().mesh = operandi_core::Mesh {
            vertices: vec![DVec3::ZERO, DVec3::X],
            ..Default::default()
        }
        .into();
        app.run(Command::AddItem(
            operandi_core::item_list::AddItemKind::Replicator,
        ));
        let rep = app.editor.scene.selection.item.unwrap();
        app.run(Command::SetReplicator {
            item: rep,
            settings: Box::new(Replicator {
                point_source: cloud,
                prototype: source,
                ..Default::default()
            }),
        });
        app.force_resident = true;
        app.camera.view = crate::camera::View::Perspective;
        app.display.settings.drawing.replicators = view_display::ReplicatorDisplay::None;
        let ctx = Context::default();
        theme::install(&ctx);
        Self {
            app,
            ctx,
            rep,
            cloud,
            source,
        }
    }

    fn frame(&mut self) -> DrawBoxes {
        crate::tests::draw(&mut self.app, &self.ctx, vec2(1000., 700.), vec![]);
        let cache = InstancerDraw::take(&self.ctx);
        let frame = cache.views[&self.app.active_view]
            .frame
            .as_ref()
            .unwrap()
            .draw
            .clone();
        cache.keep(&self.ctx);
        frame
    }
}

#[test]
fn replica_view_orbit_reuses_boxes_until_look_selection_or_time_changes() {
    let mut f = Fixture::new();
    // Start the frame guard at its input: the already expanded copies.
    // Another parallel editor test can evict the upstream expansion memo
    // and produce a fresh item stamp even though this camera alone moved.
    let mut shown = f
        .app
        .editor
        .evaluated(operandi_core::evaluate::Purpose::Display { base_edit: None })
        .into_owned();
    shown.item_mut(f.rep).unwrap().replicator = None;
    f.app.editor.scene = shown;
    let first = f.frame();
    assert_eq!(first.lists.len(), 1);
    assert_eq!(first.lists[0].2.len(), 2 * 12 * 6);
    let warm = (BOX_SCANS.get(), GATHERED.get());
    for _ in 0..3 {
        f.app.camera.yaw += 0.25;
        let next = f.frame();
        assert!(Arc::ptr_eq(&first.items, &next.items));
        assert!(Arc::ptr_eq(&first.lists[0].2, &next.lists[0].2));
        assert_eq!((BOX_SCANS.get(), GATHERED.get()), warm);
    }

    f.app.display.settings.drawing.inactive_same_as_active = false;
    f.app.display.settings.inactive.wire_color = Some([20, 80, 120]);
    let recolored = f.frame();
    assert_eq!(
        recolored.lists[0].2[0].color,
        Color32::from_rgb(20, 80, 120)
    );
    assert!(!Arc::ptr_eq(&first.lists[0].2, &recolored.lists[0].2));
    f.app.editor.scene.time.current.0 += 1;
    assert!(!Arc::ptr_eq(&f.frame().items, &recolored.items));

    f.app.display.settings.drawing.replicators = view_display::ReplicatorDisplay::Selected;
    f.app.editor.scene.select_item(Some(f.rep));
    assert!(f.frame().lists.is_empty());
    f.app.editor.scene.select_item(None);
    assert_eq!(f.frame().lists[0].2.len(), 2 * 12 * 6);
}

#[test]
fn replica_view_updates_placements_settings_history_and_membership() {
    let mut f = Fixture::new();
    let first = f.frame();
    f.app.editor.scene.item_mut(f.cloud).unwrap().mesh.vertices[0] += DVec3::X;
    let moved = f.frame();
    assert_ne!(first.lists[0].2[0].a, moved.lists[0].2[0].a);
    f.app.editor.scene.item_mut(f.source).unwrap().mesh =
        operandi_core::Mesh::box_mesh(DVec3::ZERO, DVec3::splat(6.), 0)
            .unwrap()
            .into();
    let resized = f.frame();
    assert_ne!(moved.lists[0].2[0].a, resized.lists[0].2[0].a);

    let mut settings = f
        .app
        .editor
        .scene
        .item(f.rep)
        .unwrap()
        .replicator
        .as_deref()
        .unwrap()
        .clone();
    settings.display_density = 0.;
    f.app.run(Command::SetReplicator {
        item: f.rep,
        settings: Box::new(settings),
    });
    assert!(f.frame().lists.is_empty());
    f.app.run(Command::Undo);
    assert_eq!(f.frame().lists[0].1, resized.lists[0].1);
    f.app.run(Command::Redo);
    assert!(f.frame().lists.is_empty());
    f.app.run(Command::Undo);
    f.app
        .editor
        .scene
        .item_mut(f.cloud)
        .unwrap()
        .mesh
        .vertices
        .push(DVec3::Z);
    assert_eq!(f.frame().lists[0].2.len(), 3 * 12 * 6);

    let owner = f.app.editor.scene.item(f.rep).unwrap().clone();
    f.app.editor.scene.items.retain(|i| i.id != f.rep);
    assert!(f.frame().lists.is_empty());
    f.app.editor.scene.items.push(owner);
    assert_eq!(f.frame().lists[0].2.len(), 3 * 12 * 6);
}

#[test]
fn replica_view_keeps_other_instancers_strokes_after_a_point_edit() {
    let mut f = Fixture::new();
    f.app.run(Command::NewMesh);
    let other_cloud = f.app.editor.scene.active().unwrap().id;
    f.app.editor.scene.item_mut(other_cloud).unwrap().mesh = operandi_core::Mesh {
        vertices: vec![DVec3::Y],
        ..Default::default()
    }
    .into();
    f.app.run(Command::AddItem(
        operandi_core::item_list::AddItemKind::Replicator,
    ));
    let other = f.app.editor.scene.selection.item.unwrap();
    f.app.run(Command::SetReplicator {
        item: other,
        settings: Box::new(Replicator {
            point_source: other_cloud,
            prototype: f.source,
            ..Default::default()
        }),
    });
    let first = f.frame();
    assert_eq!(first.lists.len(), 2);
    f.app.editor.scene.item_mut(f.cloud).unwrap().mesh.vertices[0] += DVec3::Y;
    let next = f.frame();
    for (_, key, strokes) in first.lists {
        let (_, after, new_strokes) = next
            .lists
            .iter()
            .find(|l| l.2.len() == strokes.len())
            .unwrap();
        let unchanged_owner = strokes.len() == 12 * 6;
        assert_eq!(*after == key, unchanged_owner);
        assert_eq!(Arc::ptr_eq(&strokes, new_strokes), unchanged_owner);
    }
}
