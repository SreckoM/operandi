//! Primitives with no mesh selected (research spec
//! primitive-no-mesh-2026-12-15): the last selected mesh takes the shape
//! (PNM-02..04); with none, a new Mesh item does (PNM-D1, Jason
//! 2026-12-15), and goes again when the tool closes with nothing drawn.
use glam::DVec3;
use operandi_core::*;

/// No items at all, in Items mode (a scene whose meshes were deleted).
fn empty() -> Editor {
    let mut e = Editor::default();
    e.scene.selection.mode = Mode::Item;
    e
}

fn meshes(e: &Editor) -> Vec<u64> {
    e.scene
        .items
        .iter()
        .filter(|i| i.is_mesh())
        .map(|i| i.id)
        .collect()
}

fn polygons(e: &Editor, id: u64) -> usize {
    e.scene.item(id).map_or(0, |i| i.mesh.faces.len())
}

/// Draws the open Cube at 2 m and drops it.
fn draw_cube(e: &mut Editor) {
    let p = Parameters {
        size: DVec3::splat(2.),
        ..e.session.live.as_ref().unwrap().params.clone()
    };
    e.dispatch(Command::Preview(p)).unwrap();
    e.dispatch(Command::Drop).unwrap();
}

#[test]
fn a_cube_with_no_mesh_makes_one_and_builds_in_it() {
    let mut e = empty();
    e.dispatch(Command::Activate(Tool::Box)).unwrap();
    // Picked, nothing drawn yet (12-15 rule), but the mesh is there.
    let ids = meshes(&e);
    assert_eq!(ids.len(), 1);
    let id = ids[0];
    assert_eq!(e.scene.item(id).unwrap().name, "Mesh");
    assert_eq!(e.scene.selection.item, Some(id));
    assert_eq!(polygons(&e, id), 0);
    draw_cube(&mut e);
    assert_eq!(meshes(&e), vec![id]);
    assert_eq!(polygons(&e, id), 6);
    let labels: Vec<_> = e.history.undo.iter().map(|c| c.label.clone()).collect();
    assert_eq!(labels.len(), 2, "{labels:?}");
    assert_eq!(labels[0], "New Mesh");
    e.dispatch(Command::Undo).unwrap();
    assert_eq!(polygons(&e, id), 0);
    e.dispatch(Command::Undo).unwrap();
    assert!(meshes(&e).is_empty());
}

#[test]
fn closing_the_tool_with_nothing_drawn_takes_the_new_mesh_back() {
    for (end, cmd) in [("Drop", Command::Drop), ("Cancel", Command::Cancel)] {
        let mut e = empty();
        e.dispatch(Command::Activate(Tool::Sphere)).unwrap();
        assert_eq!(meshes(&e).len(), 1);
        e.dispatch(cmd).unwrap();
        assert!(meshes(&e).is_empty(), "{end:?}");
        assert!(e.history.undo.is_empty(), "{end:?}: no step left");
        assert!(e.session.primitive_mesh.is_none());
    }
}

#[test]
fn switching_primitives_keeps_one_new_mesh() {
    let mut e = empty();
    e.dispatch(Command::Activate(Tool::Box)).unwrap();
    e.dispatch(Command::Activate(Tool::Cylinder)).unwrap();
    assert_eq!(meshes(&e).len(), 1);
    e.dispatch(Command::Drop).unwrap();
    assert!(meshes(&e).is_empty());
}

#[test]
fn the_last_selected_mesh_takes_the_shape_when_nothing_is_selected() {
    let mut e = empty();
    e.dispatch(Command::NewMesh).unwrap();
    let mesh = e.scene.selection.item.unwrap();
    e.dispatch(Command::SelectItem(None)).unwrap();
    e.dispatch(Command::Activate(Tool::Box)).unwrap();
    assert_eq!(meshes(&e), vec![mesh], "no new mesh (PNM-03)");
    draw_cube(&mut e);
    assert_eq!(polygons(&e, mesh), 6);
}

#[test]
fn a_selected_camera_sends_the_shape_to_the_last_selected_mesh() {
    let mut e = empty();
    e.dispatch(Command::NewMesh).unwrap();
    let mesh = e.scene.selection.item.unwrap();
    e.dispatch(Command::NewCamera).unwrap();
    assert_ne!(e.scene.selection.item, Some(mesh));
    e.dispatch(Command::Activate(Tool::Box)).unwrap();
    assert_eq!(meshes(&e), vec![mesh], "PNM-04");
    draw_cube(&mut e);
    assert_eq!(polygons(&e, mesh), 6);
}

#[test]
fn numeric_shapes_make_and_take_back_a_mesh_too() {
    for (arm, cmd) in [
        ("Cone", Command::ArmCone),
        ("Ellipsoid", Command::ArmEllipsoid),
        ("Torus", Command::ArmShape(ShapeKind::Torus)),
        ("Capsule", Command::ArmShape(ShapeKind::Capsule)),
    ] {
        let mut e = empty();
        e.dispatch(cmd).unwrap();
        assert_eq!(meshes(&e).len(), 1, "{arm:?}");
        e.dispatch(Command::Drop).unwrap();
        assert!(meshes(&e).is_empty(), "{arm:?}");
        assert!(e.history.undo.is_empty(), "{arm:?}");
    }
}

#[test]
fn a_unit_shape_with_no_mesh_makes_one_in_the_same_step() {
    for shape in [UnitShape::Plane, UnitShape::Teapot] {
        let mut e = empty();
        e.dispatch(Command::InsertShapeUnit(
            shape,
            UnitDestination::ExistingMesh,
        ))
        .unwrap();
        let ids = meshes(&e);
        assert_eq!(ids.len(), 1, "{shape:?}");
        assert!(polygons(&e, ids[0]) > 0, "{shape:?}");
        assert_eq!(e.history.undo.len(), 1, "{shape:?}: one step");
        e.dispatch(Command::Undo).unwrap();
        assert!(meshes(&e).is_empty(), "{shape:?}");
    }
}

#[test]
fn deleting_the_mesh_under_an_open_primitive_makes_no_new_one() {
    let mut e = empty();
    e.dispatch(Command::NewMesh).unwrap();
    e.dispatch(Command::Activate(Tool::Sphere)).unwrap();
    // UIC-307: the tool settles, the delete runs, and the tool can't start
    // again with no mesh left: it stays closed rather than make one.
    e.dispatch(Command::DeleteItem).unwrap();
    assert!(e.scene.items.is_empty());
    assert!(!e.session.has_active_task());
}

/// Each Ctrl-click (Unit) insertion, as the Create tab runs it.
fn unit_commands() -> Vec<(&'static str, Command)> {
    let unit = |tool| Command::InsertUnit {
        tool,
        destination: UnitDestination::ExistingMesh,
    };
    vec![
        ("Cube", unit(Tool::Box)),
        ("Sphere", unit(Tool::Sphere)),
        ("Cylinder", unit(Tool::Cylinder)),
        (
            "Ellipsoid",
            Command::InsertEllipsoidUnit(UnitDestination::ExistingMesh),
        ),
        (
            "Cone",
            Command::InsertShapeUnit(UnitShape::Cone, UnitDestination::ExistingMesh),
        ),
        (
            "Torus",
            Command::InsertShapeUnit(UnitShape::Torus, UnitDestination::ExistingMesh),
        ),
    ]
}

#[test]
fn unit_primitives_with_no_mesh_make_one_in_the_same_step() {
    for (name, cmd) in unit_commands() {
        let mut e = empty();
        e.dispatch(cmd).unwrap();
        let ids = meshes(&e);
        assert_eq!(ids.len(), 1, "{name}");
        assert!(polygons(&e, ids[0]) > 0, "{name}");
        assert_eq!(e.history.undo.len(), 1, "{name}: one step");
        e.dispatch(Command::Undo).unwrap();
        assert!(meshes(&e).is_empty(), "{name}");
        // The next id is past the undone mesh: ids are never reused.
        e.dispatch(Command::NewMesh).unwrap();
        assert!(e.scene.selection.item > Some(ids[0]), "{name}");
    }
}

#[test]
fn unit_primitives_go_into_the_last_selected_mesh() {
    for (name, cmd) in unit_commands() {
        let mut e = empty();
        e.dispatch(Command::NewMesh).unwrap();
        let mesh = e.scene.selection.item.unwrap();
        e.dispatch(Command::NewCamera).unwrap();
        e.dispatch(cmd).unwrap();
        assert_eq!(meshes(&e), vec![mesh], "{name}: no new mesh (PNM-04)");
        assert!(polygons(&e, mesh) > 0, "{name}");
    }
}
