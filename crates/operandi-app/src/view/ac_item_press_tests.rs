//! Action Center rule sheet v6, step 4: Item mode in the views. A press
//! off the handle follows the Action Center's own rule in Item mode too
//! (it places, picks or stays), a placed centre is one centre for every
//! selected item, and the one handle is the pivot service's: the primary
//! item's frame.
use crate::tests::{draw, pointer};
use crate::*;

const SIZE: Vec2 = vec2(1440., 900.);

/// A 4 m quad in z = `z` facing +z, its corner at (`x`, `y`).
fn quad(x: f64, y: f64, z: f64) -> operandi_core::Mesh {
    operandi_core::Mesh {
        vertices: [(0., 0.), (4., 0.), (4., 4.), (0., 4.)]
            .map(|(u, v)| DVec3::new(x + u, y + v, z))
            .to_vec(),
        faces: vec![operandi_core::Face {
            vertices: vec![0, 1, 2, 3],
            uv: None,
            material: "Default".into(),
            smooth: false,
            part: None,
            material_label: None,
        }]
        .into(),
        ..Default::default()
    }
}

/// Where the two items' pivots are.
const FIRST: DVec3 = DVec3::new(2., 1., 0.);
const SECOND: DVec3 = DVec3::new(12., 5., 0.);

struct Rig {
    a: Operandi,
    ctx: Context,
    /// The primary item, at `FIRST`, and the other, at `SECOND` and turned
    /// 90° about Z. Each has a quad beside its pivot.
    first: u64,
    second: u64,
}
impl Rig {
    /// The Front view over both items, Item mode, both selected.
    fn new(center: CenterMode, axis: AxisOrientation) -> Self {
        let ctx = Context::default();
        theme::install(&ctx);
        let mut a = Operandi::empty();
        let item = |a: &mut Operandi, at: DVec3, turn: f64| {
            a.run(Command::NewMesh);
            let item = a.editor.scene.active_mut().unwrap();
            item.mesh = quad(1., 1., 0.).into();
            item.transform.translation = at;
            item.transform.rotation.z = turn;
            item.id
        };
        let second = item(&mut a, SECOND, std::f64::consts::FRAC_PI_2);
        let first = item(&mut a, FIRST, 0.);
        a.camera.view = View::Front;
        a.camera.target = DVec3::new(8., 4., 0.);
        a.camera.distance = 40.;
        a.run(Command::Mode(Mode::Item));
        a.run(Command::SelectItems(vec![first, second]));
        assert_eq!(a.editor.scene.selection.item, Some(first));
        assert!(
            a.run_ok(Command::ActionContext(ActionContext { center, axis })),
            "{}",
            a.status
        );
        a.editor.history.undo.clear();
        let mut rig = Self {
            a,
            ctx,
            first,
            second,
        };
        rig.frame(vec![]);
        rig
    }
    fn frame(&mut self, events: Vec<Event>) {
        draw(&mut self.a, &self.ctx, SIZE, events);
    }
    fn activate(&mut self, tool: Tool) {
        self.a.activate(tool);
        assert_eq!(
            self.a.editor.session.live.as_ref().map(|l| l.tool),
            Some(tool),
            "{}",
            self.a.status
        );
        self.frame(vec![]);
    }
    /// A press and release at world point `p`, off the tool's handles,
    /// dragging by `by` pixels in between.
    fn press(&mut self, p: DVec3, by: Vec2) {
        let at = self.a.camera.project(p, self.a.viewport_rect).unwrap().0;
        assert_eq!(
            self.a.handle_hit(at, self.a.viewport_rect),
            None,
            "{p} is on a handle"
        );
        self.frame(vec![Event::PointerMoved(at)]);
        self.frame(vec![pointer(at, true, Modifiers::NONE)]);
        for step in 1..=4 {
            self.frame(vec![Event::PointerMoved(at + by * (step as f32 / 4.))]);
        }
        self.frame(vec![pointer(at + by, false, Modifiers::NONE)]);
    }
    fn held(&self) -> operandi_core::ActionFrame {
        self.a
            .editor
            .session
            .live
            .as_ref()
            .unwrap()
            .action_frame
            .unwrap()
    }
    fn pivot(&self, id: u64) -> DVec3 {
        self.a.editor.scene.item_pivot(id).unwrap()
    }
    fn rotation(&self, id: u64) -> DVec3 {
        self.a.editor.scene.item(id).unwrap().transform.rotation
    }
}

/// Equal within what a press at a screen position (32-bit) can say.
fn close(a: DVec3, b: DVec3, what: &str) {
    assert!(a.distance(b) < 1e-4, "{what}: {a} != {b}");
}

/// Origin, Selection, Local, Pivot and Parent: a press never moves the
/// centre in Item mode either; it drags the tool, and the items turn.
#[test]
fn fixed_centres_stay_put_under_a_press_in_item_mode() {
    for (center, axis) in [
        (CenterMode::Origin, AxisOrientation::World),
        (CenterMode::Selection, AxisOrientation::Selection),
        (CenterMode::Local, AxisOrientation::Local),
        (CenterMode::Pivot, AxisOrientation::Item),
        (CenterMode::Parent, AxisOrientation::Parent),
    ] {
        let mut rig = Rig::new(center, axis);
        rig.activate(Tool::Rotate);
        let frame = rig.held();
        let turned = [rig.rotation(rig.first), rig.rotation(rig.second)];
        rig.press(DVec3::new(-3., 12., 0.), Vec2::ZERO);
        assert_eq!(rig.held(), frame, "{center:?}: a press beside the items");
        rig.press(DVec3::new(4., 3., 0.), Vec2::ZERO);
        assert_eq!(rig.held(), frame, "{center:?}: a press on an item");
        rig.press(DVec3::new(-3., 12., 0.), vec2(40., 0.));
        assert_eq!(rig.a.editor.action_context, ActionContext { center, axis });
        assert_ne!(rig.rotation(rig.first), turned[0], "{center:?}: dragged");
        assert_ne!(rig.rotation(rig.second), turned[1], "{center:?}: dragged");
        // Origin, and Parent with no parent (the origin too): the items
        // went round it; the others turned in place.
        let orbits = matches!(center, CenterMode::Origin | CenterMode::Parent);
        assert_eq!(rig.pivot(rig.first).distance(FIRST) > 1e-6, orbits);
        assert_eq!(rig.pivot(rig.second).distance(SECOND) > 1e-6, orbits);
    }
}

/// None: every press puts the centre where it lands on the work plane,
/// and that one centre is every item's: both go round it. (Automatic's
/// drag moves only the centre, #145: below.)
#[test]
fn a_press_places_one_centre_for_every_item() {
    for center in [CenterMode::None] {
        let mut rig = Rig::new(center, AxisOrientation::World);
        rig.activate(Tool::Rotate);
        close(rig.held().center, FIRST, "the primary item's pivot");
        let place = DVec3::new(-3., 12., 0.);
        rig.press(place, vec2(40., 0.));
        // The press was kept as its own step with the centre where it
        // landed, and both items went round that point: their distance
        // from it is kept, their place is not.
        for (id, was) in [(rig.first, FIRST), (rig.second, SECOND)] {
            let now = rig.pivot(id);
            assert!(now.distance(was) > 1e-3, "{center:?}: item moved");
            assert!(
                (now.distance(place) - was.distance(place)).abs() < 1e-4,
                "{center:?}: round the placed centre"
            );
        }
        assert_eq!(rig.a.editor.action_context.center, center);
    }
}

/// Element: a press picks the polygon under the pointer (the selection
/// stays), and the items go round it.
#[test]
fn element_picks_under_a_press_in_item_mode() {
    let mut rig = Rig::new(
        CenterMode::Element(operandi_core::PickedPoint::ORIGIN),
        AxisOrientation::Element(operandi_core::PickedFrame::WORLD),
    );
    rig.activate(Tool::Rotate);
    let selected = rig.a.editor.scene.selected_items();
    // The first item's quad: its middle is at (3, 3) from the pivot.
    let middle = FIRST + DVec3::new(3., 3., 0.);
    rig.press(middle + DVec3::new(0.5, -0.5, 0.), Vec2::ZERO);
    let CenterMode::Element(picked) = rig.a.editor.action_context.center else {
        panic!("Element stays on");
    };
    close(picked.point(), middle, "the picked polygon's middle");
    assert_eq!(rig.a.editor.scene.selected_items(), selected);
    let pivots = rig.a.editor.live_pivots().unwrap().unwrap();
    assert_eq!(pivots.item_targets.len(), 2);
    for target in &pivots.item_targets {
        close(target.frame.center, middle, "every item's centre");
    }
}

/// The one handle is the pivot service's answer: on the primary item,
/// with its axes; under Parent on its parent (none here: the origin).
#[test]
fn the_handle_is_the_primary_items_frame() {
    let mut rig = Rig::new(CenterMode::Pivot, AxisOrientation::Item);
    // The second item as the primary: it is turned 90° about Z.
    rig.a.run(Command::SelectItems(vec![rig.second, rig.first]));
    rig.activate(Tool::Rotate);
    let handle = rig.a.transform_handle_frame().unwrap();
    assert_eq!(Some(handle), rig.a.editor.handle_frame());
    close(handle.center, SECOND, "on the primary item");
    close(handle.basis.x_axis, DVec3::Y, "its own X");
    close(handle.basis.y_axis, -DVec3::X, "its own Y");
    assert!(rig.a.run_ok(Command::ActionContext(ActionContext {
        center: CenterMode::Parent,
        axis: AxisOrientation::Parent,
    })));
    rig.frame(vec![]);
    let handle = rig.a.transform_handle_frame().unwrap();
    close(handle.center, DVec3::ZERO, "no parent: the world origin");
    close(handle.basis.x_axis, DVec3::X, "World axes");
}

/// GitHub #610: under the default Action Center the Rotate rings are the
/// item's gimbal (IRS-02). Each drawn ring lies square to the axis its
/// rotation channel turns about, and a ring drag turns about that axis.
#[test]
fn the_default_action_centers_rings_are_the_items_gimbal() {
    let mut rig = Rig::new(CenterMode::None, AxisOrientation::World);
    // The first item alone, turned so no two of its rings are square.
    let turned = DVec3::new(30f64, 40., 50.).map(f64::to_radians);
    rig.a
        .editor
        .scene
        .item_mut(rig.first)
        .unwrap()
        .transform
        .rotation = turned;
    rig.a.run(Command::SelectItems(vec![rig.first]));
    rig.a.camera.view = View::Perspective;
    rig.activate(Tool::Rotate);
    let gimbal = rig.a.editor.item_ring_axes().expect("gimbal rings");
    assert!(
        gimbal.x_axis.dot(gimbal.z_axis).abs() > 0.1,
        "the first and last rings are not square to each other"
    );
    for axis in 0..3 {
        let ring = rig.a.ring_frame(axis, rig.a.viewport_rect).unwrap();
        close(ring.center, FIRST, "on the item's pivot");
        close(
            ring.u.cross(ring.v),
            gimbal.col(axis),
            "the ring's own axis",
        );
        close(rig.a.ring_axis(axis), gimbal.col(axis), "the drag's axis");
    }
    // Any other Action Center keeps the rings in its frame's planes.
    assert!(rig.a.run_ok(Command::ActionContext(ActionContext::LOCAL)));
    rig.frame(vec![]);
    assert_eq!(rig.a.editor.item_ring_axes(), None);
    let frame = rig.a.transform_handle_frame().unwrap();
    close(rig.a.ring_axis(2), frame.basis.z_axis, "the frame's Z");
}

/// Screen chosen in Item mode starts on the primary item's pivot (not the
/// middle of the view), with the view's axes.
#[test]
fn screen_starts_on_the_primary_items_pivot_in_item_mode() {
    let mut rig = Rig::new(CenterMode::None, AxisOrientation::World);
    rig.a.choose_screen_center();
    let CenterMode::Screen(point) = rig.a.editor.action_context.center else {
        panic!("Screen is on: {}", rig.a.status);
    };
    close(point.point(), FIRST, "the primary item's pivot");
    rig.activate(Tool::Rotate);
    close(rig.held().center, FIRST, "the handle");
}

/// #145: Automatic in Items mode: a drag off the handle moves only the
/// centre; the items stay where they are.
#[test]
fn automatic_drags_only_the_centre_in_item_mode() {
    let mut rig = Rig::new(CenterMode::Automatic, AxisOrientation::World);
    rig.activate(Tool::Rotate);
    let turned = [rig.rotation(rig.first), rig.rotation(rig.second)];
    rig.press(DVec3::new(-3., 12., 0.), vec2(40., 0.));
    assert_eq!(rig.pivot(rig.first), FIRST, "first item stayed");
    assert_eq!(rig.pivot(rig.second), SECOND, "second item stayed");
    assert_eq!(rig.rotation(rig.first), turned[0]);
    assert_eq!(rig.rotation(rig.second), turned[1]);
    let placed = rig.held().center;
    assert!((placed.y - 12.).abs() < 1e-3, "{placed}");
    assert!(placed.x > -3. + 1e-3, "{placed}: followed the drag");
}

/// #697: the Action Center places the handle when the tool starts. After
/// a Move drag in Item mode under Origin the handle stays with the moved
/// items, and the next drag carries on from there.
#[test]
fn an_item_move_keeps_its_handle_where_the_drag_left_it() {
    let mut rig = Rig::new(CenterMode::Origin, AxisOrientation::World);
    rig.activate(Tool::Move);
    close(
        rig.a.transform_handle_center(),
        DVec3::ZERO,
        "starts at the origin",
    );
    rig.press(DVec3::new(-3., 12., 0.), vec2(60., 0.));
    let moved = rig.pivot(rig.first) - FIRST;
    assert!(moved.length() > 0.1, "the drag moved the items: {moved}");
    close(
        rig.a.transform_handle_center(),
        moved,
        "after the first drag",
    );
    rig.press(DVec3::new(-3., 12., 0.) + moved, vec2(0., -40.));
    let moved = rig.pivot(rig.first) - FIRST;
    close(
        rig.a.transform_handle_center(),
        moved,
        "after the second drag",
    );
    assert_eq!(
        rig.a.editor.action_context.center,
        CenterMode::Origin,
        "the setting itself is unchanged"
    );
}
