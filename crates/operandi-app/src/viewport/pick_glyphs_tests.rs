//! #130: cameras, lights and locators pick by their glyphs in the viewport
//! (pick_glyphs.rs).
//!
//! Acceptance criteria:
//! 1. In Item mode a click on a light's, camera's or Group Locator's glyph
//!    selects that item; Shift adds it to a mesh selection.
//! 2. A glyph that isn't drawn (its Show option off, Visible No, the view
//!    looks through it) isn't picked.
//! 3. A glyph drawn over a mesh wins; a click on the mesh away from the
//!    glyph still picks the mesh, and empty space clears.
//! 4. Select No items are passed over (CP-A01).
//! 5. Other modes don't pick glyphs.
use crate::camera_light_ui::Mark;
use crate::tests::box_app;
use crate::*;
use operandi_core::camera_light::LightKind;
use operandi_core::item_common::{Choice, ItemCommonEdit};

fn view_rect() -> Rect {
    Rect::from_min_size(Pos2::ZERO, vec2(800., 600.))
}

/// The 2 m box seen from the top, in Item mode, with every glyph kind
/// shown, and the selection cleared.
fn scene() -> (Operandi, u64, Rect) {
    let mut a = box_app();
    let mesh = a.editor.scene.items[0].id;
    a.camera.distance = 20.;
    let drawing = &mut a.display.settings.drawing;
    drawing.cameras = true;
    drawing.lights = true;
    drawing.locators = true;
    a.run(Command::Mode(Mode::Item));
    (a, mesh, view_rect())
}

/// A new item made by `make`, moved to `at`; the selection cleared.
fn add(a: &mut Operandi, make: Command, at: DVec3) -> u64 {
    a.run(make);
    let id = a.editor.scene.selection.item.unwrap();
    a.editor.scene.item_mut(id).unwrap().transform.translation = at;
    a.run(Command::ClearSelection);
    id
}

/// The screen point halfway along `id`'s first glyph line.
fn on_glyph(a: &Operandi, id: u64, r: Rect) -> Pos2 {
    let item = a.editor.scene.item(id).unwrap();
    let marks = a.glyph_marks(item, r).expect("the glyph is drawn");
    let [p, q] = marks
        .iter()
        .find_map(|m| match m {
            Mark::Line(s) => Some(*s),
            _ => None,
        })
        .expect("a line");
    let (p, q) = (
        a.camera.project(p, r).unwrap().0,
        a.camera.project(q, r).unwrap().0,
    );
    p + (q - p) / 2.
}

fn selected(a: &Operandi) -> Vec<u64> {
    a.editor.scene.selected_items()
}

#[test]
fn a_click_on_a_light_camera_or_group_locator_selects_it() {
    let (mut a, mesh, r) = scene();
    let light = add(
        &mut a,
        Command::NewLight(LightKind::Point),
        DVec3::new(5., 0., 0.),
    );
    let camera = add(&mut a, Command::NewCamera, DVec3::new(-5., 0., 3.));
    let group = add(
        &mut a,
        Command::AddItem(operandi_core::item_list::AddItemKind::GroupLocator),
        DVec3::new(0., 0., -5.),
    );
    for id in [light, camera, group] {
        let p = on_glyph(&a, id, r);
        assert!(a.select_at(p, r, Modifiers::NONE), "{id}");
        assert_eq!(selected(&a), [id]);
        // A few points off the line still picks it.
        a.run(Command::ClearSelection);
        a.select_at(p + vec2(3., 3.), r, Modifiers::NONE);
        assert_eq!(selected(&a), [id]);
    }
    // Shift adds it to a mesh.
    let on_mesh = a.camera.project(DVec3::ZERO, r).unwrap().0;
    a.select_at(on_mesh, r, Modifiers::NONE);
    a.select_at(on_glyph(&a, light, r), r, Modifiers::SHIFT);
    let mut both = selected(&a);
    both.sort_unstable();
    let mut want = vec![mesh, light];
    want.sort_unstable();
    assert_eq!(both, want);
    // Empty space clears.
    a.select_at(pos2(2., 2.), r, Modifiers::NONE);
    assert!(selected(&a).is_empty());
}

#[test]
fn only_drawn_glyphs_pick() {
    let (mut a, _, r) = scene();
    let light = add(
        &mut a,
        Command::NewLight(LightKind::Point),
        DVec3::new(5., 0., 0.),
    );
    let p = on_glyph(&a, light, r);
    a.display.settings.drawing.lights = false;
    assert!(
        a.glyph_marks(a.editor.scene.item(light).unwrap(), r)
            .is_none()
    );
    assert_eq!(a.pick_glyph(p, r), None);
    a.display.settings.drawing.lights = true;
    assert_eq!(a.pick_glyph(p, r), Some(light));
    // Hidden in the Items list: not drawn, not picked.
    a.editor.scene.item_mut(light).unwrap().visible = false;
    assert_eq!(a.pick_glyph(p, r), None);
}

#[test]
fn a_glyph_over_a_mesh_wins_and_the_mesh_still_picks_elsewhere() {
    let (mut a, mesh, r) = scene();
    // A Group Locator at the box's centre: its cross lies over the box.
    let group = add(
        &mut a,
        Command::AddItem(operandi_core::item_list::AddItemKind::GroupLocator),
        DVec3::new(0., 0., 0.),
    );
    let p = on_glyph(&a, group, r);
    a.select_at(p, r, Modifiers::NONE);
    assert_eq!(selected(&a), [group]);
    // Near the box's corner, away from the glyph: the mesh.
    let corner = a.camera.project(DVec3::new(0.8, 1., 0.3), r).unwrap().0;
    assert_eq!(a.pick_glyph(corner, r), None);
    a.select_at(corner, r, Modifiers::NONE);
    assert_eq!(selected(&a), [mesh]);
}

#[test]
fn select_no_and_other_modes_pass_glyphs_over() {
    let (mut a, _, r) = scene();
    let light = add(
        &mut a,
        Command::NewLight(LightKind::Point),
        DVec3::new(5., 0., 0.),
    );
    let p = on_glyph(&a, light, r);
    a.run(Command::Mode(Mode::Polygon));
    assert_eq!(a.pick_component(p, r), None);
    a.run(Command::Mode(Mode::Item));
    assert_eq!(a.pick_component(p, r), Some((light, Component::Item)));
    a.run(Command::EditItemCommon {
        items: vec![light],
        edit: ItemCommonEdit::Select(Choice::No),
    });
    assert_eq!(a.pick_component(p, r), None);
}

#[test]
fn empty_mesh_origin_picks_and_moves_in_item_mode() {
    let (mut a, mesh, r) = scene();
    assert!(
        a.glyph_marks(a.editor.scene.item(mesh).unwrap(), r)
            .is_some()
    );
    let origin = DVec3::new(4., 0., 0.);
    let empty = add(&mut a, Command::NewMesh, origin);
    let p = on_glyph(&a, empty, r);
    a.display.settings.drawing.locators = false;
    assert_eq!(a.pick_glyph(p, r), None);
    a.display.settings.drawing.locators = true;
    a.editor.scene.item_mut(empty).unwrap().visible = false;
    assert_eq!(a.pick_glyph(p, r), None);
    a.editor.scene.item_mut(empty).unwrap().visible = true;
    assert!(a.select_at(p, r, Modifiers::NONE));
    assert_eq!(selected(&a), [empty]);

    a.activate(Tool::Move);
    let mut params = a.editor.session.live.as_ref().unwrap().params.clone();
    params.delta = DVec3::X;
    assert!(a.run_ok(Command::Preview(params)), "{}", a.status);
    assert!(a.run_ok(Command::Drop), "{}", a.status);

    let item = a.editor.scene.item(empty).unwrap();
    assert!(item.mesh.vertices.is_empty());
    assert_eq!(item.transform.translation, origin + DVec3::X);
    assert_eq!(a.pick_glyph(on_glyph(&a, empty, r), r), Some(empty));
    a.run(Command::Undo);
    assert_eq!(
        a.editor.scene.item(empty).unwrap().transform.translation,
        origin
    );
}

#[test]
fn linked_mesh_origin_and_polygon_move_follow_the_evaluated_transform() {
    crate::anim_switch::set_for_test(true);
    let (mut a, mesh, r) = scene();
    let driver = add(
        &mut a,
        Command::AddItem(operandi_core::item_list::AddItemKind::GroupLocator),
        DVec3::ZERO,
    );
    for (driven, source) in [("pos.X", "pos.Y"), ("rot.Y", "rot.Y")] {
        a.execute(&format!(
            "operandi.rig.linkAdd driven:{mesh}:{driven} driver:{driver}:{source}"
        ));
        assert!(operandi_core::rig::driven_by(&a.editor.scene, mesh, driven).is_some());
    }
    let driver_transform = &mut a.editor.scene.item_mut(driver).unwrap().transform;
    driver_transform.translation.y = 5.;
    driver_transform.rotation.y = std::f64::consts::FRAC_PI_2;

    let center = DVec3::X * 5.;
    let screen = a.camera.project(center, r).unwrap().0;
    assert_eq!(a.pick_glyph(screen, r), Some(mesh));
    for mode in [Mode::Center, Mode::Pivot] {
        a.run(Command::Mode(mode));
        assert_eq!(a.pick_item_frame_marker(screen, r), Some(mesh));
    }

    a.editor.scene.select_item(Some(mesh));
    a.run(Command::Mode(Mode::Polygon));
    a.editor.scene.selection.faces = vec![0].into();
    let item = a.editor.scene.active().unwrap();
    let point = item.mesh.faces[0].vertices[0] as usize;
    let face_center = operandi_core::box_centre(
        item.mesh.faces[0]
            .vertices
            .iter()
            .map(|&v| item.mesh.vertices[v as usize]),
    );
    let shown_face_center = center + DVec3::new(face_center.z, face_center.y, -face_center.x);
    a.activate(Tool::Move);
    assert!(a.transform_handle_center().distance(shown_face_center) < 1e-9);
    assert!(
        a.run_ok(Command::ActionContext(ActionContext {
            center: CenterMode::Pivot,
            axis: AxisOrientation::Item,
        })),
        "{}",
        a.status
    );
    let frame = a.transform_handle_frame().unwrap();
    assert!(frame.center.distance(center) < 1e-9, "{frame:?}");
    assert!(frame.basis.x_axis.distance(-DVec3::Z) < 1e-9, "{frame:?}");

    // A unit along the displayed X arrow is a unit along the mesh's own X.
    let before = a.editor.scene.active().unwrap().mesh.vertices[point];
    let mut params = a.editor.session.live.as_ref().unwrap().params.clone();
    params.delta = DVec3::X;
    assert!(a.run_ok(Command::Preview(params)), "{}", a.status);
    let item = a.editor.scene.active().unwrap();
    assert!(item.mesh.vertices[point].distance(before + DVec3::X) < 1e-9);
    assert_eq!(item.transform.translation, DVec3::ZERO);
    assert_eq!(item.transform.rotation, DVec3::ZERO);
}
