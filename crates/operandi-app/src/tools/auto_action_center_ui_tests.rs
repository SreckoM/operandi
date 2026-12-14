//! The Automatic Action Center's centre rows (spec ac-axis-fields-2026-12-12
//! AAX-01/02/14, issue #1166).
use crate::live_fields::LiveFields;
use crate::tool_form::{Item, ToolFields};
use crate::tools::auto_action_center_ui::{
    AXIS_KEY, AXIS_SECTION, CENTER_KEY, HANDLE_KEY, SECTION,
};
use crate::*;
use glam::DMat3;
use operandi_core::auto_axis::AxisHandle;
use operandi_core::{ActionContext, AxisOrientation, CenterMode, PickedFrame};

/// The named mode with centre `center`: its own axes (Selection's are the
/// selection's), World otherwise.
fn named(center: CenterMode) -> ActionContext {
    let axis = match center {
        CenterMode::Selection => AxisOrientation::Selection,
        _ => AxisOrientation::World,
    };
    ActionContext { center, axis }
}

fn live(tool: Tool, center: CenterMode) -> Operandi {
    let mut a = Operandi::empty();
    a.run(Command::NewMesh);
    a.editor.scene.active_mut().unwrap().mesh =
        operandi_core::CubeShape::default().mesh().unwrap().into();
    a.run(Command::Mode(Mode::Polygon));
    a.editor.scene.selection.faces = vec![0].into();
    a.run(Command::ActionContext(named(center)));
    a.activate(tool);
    assert!(a.editor.session.live.is_some(), "{tool:?}: {}", a.status);
    a
}

/// The keys of the rows in the "Auto Action Center" section, if shown.
fn section_keys(a: &Operandi) -> Option<Vec<String>> {
    keys_in(a, SECTION)
}

fn keys_in(a: &Operandi, section: &str) -> Option<Vec<String>> {
    let p = LiveFields::params(a).unwrap();
    LiveFields::form(a, &p)
        .items
        .iter()
        .find_map(|item| match item {
            Item::Section { name, items, .. } if *name == section => Some(
                items
                    .iter()
                    .filter_map(|i| match i {
                        Item::Field(f) => Some(f.row.key.clone()),
                        _ => None,
                    })
                    .collect(),
            ),
            _ => None,
        })
}

fn centre(a: &Operandi) -> DVec3 {
    a.editor
        .session
        .live
        .as_ref()
        .unwrap()
        .action_frame
        .unwrap()
        .center
}

fn set(a: &mut Operandi, key: &str, value: &str) {
    a.tool_attr_form::<LiveFields>(key, value)
        .expect("the live panel is up")
        .expect("the row takes the value");
}

/// AAX-01: Automatic's transform tools show Center X / Y / Z.
#[test]
fn automatic_shows_the_centre_rows() {
    for tool in [Tool::Move, Tool::Rotate, Tool::Scale, Tool::Transform] {
        let a = live(tool, CenterMode::Automatic);
        let keys: Vec<String> = (0..3).map(|i| format!("{CENTER_KEY}{i}")).collect();
        assert_eq!(section_keys(&a), Some(keys), "{tool:?}");
    }
}

/// AAX-01: only Automatic has centre rows; (none) shares its centre rule
/// but not the section.
#[test]
fn other_action_centers_have_no_centre_rows() {
    for center in [CenterMode::None, CenterMode::Selection, CenterMode::Origin] {
        let a = live(Tool::Move, center);
        assert_eq!(section_keys(&a), None, "{center:?}");
    }
}

/// AAX-14: typing moves the centre at once and leaves the geometry; the
/// other two coordinates stay.
#[test]
fn typing_a_centre_moves_only_the_centre() {
    let mut a = live(Tool::Move, CenterMode::Automatic);
    let before = centre(&a);
    let points = a.editor.scene.active().unwrap().mesh.vertices.clone();
    set(&mut a, &format!("{CENTER_KEY}0"), "0.75");
    set(&mut a, &format!("{CENTER_KEY}2"), "-1.5");
    let now = centre(&a);
    assert!(
        (now - DVec3::new(0.75, before.y, -1.5)).length() < 1e-9,
        "{now}"
    );
    assert_eq!(a.editor.scene.active().unwrap().mesh.vertices, points);
    // The rows read the centre back.
    let p = LiveFields::params(&a).unwrap();
    assert_eq!(p.centre, Some(now));
}

/// AAX-14 through the panel itself (field sweep, 2026-12-14): typing a
/// Center row and pressing Enter moved nothing, though `tool.attr` did.
#[test]
fn typing_a_centre_row_in_the_panel_moves_the_centre() {
    let mut a = live(Tool::Move, CenterMode::Automatic);
    let before = centre(&a);
    a.fields.insert(format!("{CENTER_KEY}0"), "0.75 m".into());
    assert!(a.confirm_fields(), "{}", a.status);
    let now = centre(&a);
    assert!(
        (now - DVec3::new(0.75, before.y, before.z)).length() < 1e-9,
        "{now}"
    );
}

/// AAX-14 / ACS-07: the tool then works about the typed centre: Scale
/// pulls the points toward it.
#[test]
fn the_tool_works_about_the_typed_centre() {
    let mut a = live(Tool::Scale, CenterMode::Automatic);
    set(&mut a, &format!("{CENTER_KEY}0"), "10");
    let at = centre(&a);
    assert!((at.x - 10.).abs() < 1e-9);
    let mut p = a.editor.session.live.as_ref().unwrap().params.clone();
    p.delta = DVec3::splat(0.5);
    a.run(Command::Preview(p));
    let mesh = &a.editor.scene.active().unwrap().mesh;
    let face = &mesh.faces[0];
    for v in &face.vertices {
        // Halfway from the point's old x (±0.5) to 10.
        let x = mesh.vertices[*v as usize].x;
        assert!(
            x > 4.5,
            "point at x {x} wasn't scaled about the typed centre"
        );
    }
}

fn context(a: &mut Operandi, center: CenterMode) {
    a.run(Command::ActionContext(named(center)));
}

fn handle_basis(a: &Operandi) -> DMat3 {
    a.editor
        .session
        .live
        .as_ref()
        .unwrap()
        .action_frame
        .unwrap()
        .basis
}

/// A frame turned 90° about world Z: X runs along world Y.
fn quarter_turn() -> PickedFrame {
    PickedFrame::from_basis(DMat3::from_rotation_z(std::f64::consts::FRAC_PI_2))
}

/// AAX-01/05/06: the axis section has the X / Y / Z buttons (X lit,
/// AAX-Q3) and the Handle dropdown (None); Selection Center Auto Axis
/// shows it too, (none) and Selection don't.
#[test]
fn automatic_axes_show_the_action_axis_rows() {
    let a = live(Tool::Move, CenterMode::Automatic);
    let keys = vec![AXIS_KEY.to_owned(), HANDLE_KEY.to_owned()];
    assert_eq!(keys_in(&a, AXIS_SECTION), Some(keys.clone()));
    assert_eq!(a.editor.auto_axis.lit(), Some(0));
    assert_eq!(a.editor.auto_axis.handle, AxisHandle::None);
    let b = live(Tool::Rotate, CenterMode::SelectionAutoAxis);
    assert_eq!(keys_in(&b, AXIS_SECTION), Some(keys));
    for center in [CenterMode::None, CenterMode::Selection] {
        let c = live(Tool::Move, center);
        assert_eq!(keys_in(&c, AXIS_SECTION), None, "{center:?}");
    }
}

/// AAX-06/09: the buttons and the dropdown set the state; a button puts
/// a turned frame back on the world axes.
#[test]
fn buttons_choose_the_main_axis_and_square_the_frame() {
    let mut a = live(Tool::Move, CenterMode::Automatic);
    set(&mut a, HANDLE_KEY, "Single Handle");
    assert_eq!(a.editor.auto_axis.handle, AxisHandle::Single);
    a.run(Command::TurnActionAxis(quarter_turn()));
    assert!((handle_basis(&a).x_axis - DVec3::Y).length() < 1e-6);
    assert_eq!(a.editor.auto_axis.lit(), None, "no button lit after a turn");
    set(&mut a, AXIS_KEY, "Z");
    assert_eq!(a.editor.auto_axis.lit(), Some(2));
    assert!((handle_basis(&a).x_axis - DVec3::X).length() < 1e-9);
}

/// AAX-10 with section 7: the tool moves along the turned axes.
#[test]
fn the_tool_moves_along_the_turned_axes() {
    let mut a = live(Tool::Move, CenterMode::Automatic);
    a.run(Command::TurnActionAxis(quarter_turn()));
    let before = a.editor.scene.active().unwrap().mesh.vertices.clone();
    let basis = handle_basis(&a);
    let mut p = a.editor.session.live.as_ref().unwrap().params.clone();
    p.delta = DVec3::new(1., 0., 0.);
    a.run(Command::Preview(p));
    let after = &a.editor.scene.active().unwrap().mesh.vertices;
    let v = a
        .editor
        .scene
        .selection
        .faces
        .first()
        .map(|f| a.editor.scene.active().unwrap().mesh.faces[*f as usize].vertices[0] as usize);
    let v = v.unwrap();
    let moved = after[v] - before[v];
    // Whatever frame the typed X is read in, it is the handle's X.
    assert!((moved - basis.x_axis).length() < 1e-6, "moved {moved}");
    assert!((moved - DVec3::Y).length() < 1e-6, "moved {moved}");
}

/// AAX-15/16/07/18: not an undo step; kept when the tool is dropped and
/// picked again and when switching to Selection Center Auto Axis; reset
/// by another axis rule.
#[test]
fn the_turned_axis_lives_until_the_axis_rule_changes() {
    let mut a = live(Tool::Move, CenterMode::Automatic);
    let steps = a.editor.history.undo.len();
    set(&mut a, HANDLE_KEY, "Two Handles");
    a.run(Command::TurnActionAxis(quarter_turn()));
    assert_eq!(a.editor.history.undo.len(), steps, "AAX-15: no undo step");
    a.run(Command::Drop);
    a.activate(Tool::Move);
    assert!(
        (handle_basis(&a).x_axis - DVec3::Y).length() < 1e-6,
        "AAX-16"
    );
    assert_eq!(a.editor.auto_axis.handle, AxisHandle::Two);
    context(&mut a, CenterMode::SelectionAutoAxis);
    assert!(
        (handle_basis(&a).x_axis - DVec3::Y).length() < 1e-6,
        "AAX-07"
    );
    context(&mut a, CenterMode::Selection);
    context(&mut a, CenterMode::Automatic);
    assert_eq!(a.editor.auto_axis, Default::default(), "AAX-18");
    assert!((handle_basis(&a).x_axis - DVec3::X).length() < 1e-9);
}

/// (none) has no Action Axis (A-NONE): the commands refuse.
#[test]
fn none_has_no_action_axis() {
    let mut a = live(Tool::Move, CenterMode::None);
    assert!(a.editor.dispatch(Command::SetActionAxis(1)).is_err());
    assert!(
        a.editor
            .dispatch(Command::TurnActionAxis(quarter_turn()))
            .is_err()
    );
    assert_eq!(a.editor.auto_axis, Default::default());
}
