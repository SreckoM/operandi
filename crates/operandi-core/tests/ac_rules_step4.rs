//! Action Center rule sheet v6, step 4: Item mode (section 4). Item
//! transforms go through the pivot service: the "points" are the selected
//! items' pivots. Two differently turned items under two different
//! parents are moved, turned and scaled under every Action Center; each
//! item's result is compared with a world edit worked out here by hand
//! from the rule sheet (its centre, its axes, the typed values). The
//! preview equals the dropped result, undo and redo round-trip, and
//! Symmetry changes nothing.
use glam::{DMat3, DMat4, DQuat, DVec3, EulerRot, dvec3};
use operandi_core::item_pivots::ItemEdit;
use operandi_core::*;
use std::f64::consts::FRAC_PI_2;

/// The fixture's items.
struct Rig {
    e: Editor,
    /// Parent of `a`: at (4, 0, 0), turned 90° about Y.
    p1: u64,
    /// Parent of `b`: at (0, 3, 0), turned 90° about Z.
    p2: u64,
    /// Child of `p1` at its (1, 0, 0), turned 90° about its own X. In the
    /// world: pivot (4, 0, -1), axes X = (0, 0, -1), Y = (1, 0, 0),
    /// Z = (0, -1, 0).
    a: u64,
    /// Child of `p2` at its (2, 0, 0), not turned. In the world: pivot
    /// (0, 5, 0), axes X = (0, 1, 0), Y = (-1, 0, 0), Z = (0, 0, 1).
    b: u64,
}

const A_PIVOT: DVec3 = dvec3(4., 0., -1.);
const B_PIVOT: DVec3 = dvec3(0., 5., 0.);
const P1_PIVOT: DVec3 = dvec3(4., 0., 0.);
const P2_PIVOT: DVec3 = dvec3(0., 3., 0.);
fn a_axes() -> DMat3 {
    DMat3::from_cols(dvec3(0., 0., -1.), dvec3(1., 0., 0.), dvec3(0., -1., 0.))
}
fn b_axes() -> DMat3 {
    DMat3::from_cols(dvec3(0., 1., 0.), dvec3(-1., 0., 0.), dvec3(0., 0., 1.))
}
fn p1_axes() -> DMat3 {
    DMat3::from_cols(dvec3(0., 0., -1.), dvec3(0., 1., 0.), dvec3(1., 0., 0.))
}
fn p2_axes() -> DMat3 {
    b_axes()
}

fn new_item(e: &mut Editor, translation: DVec3, rotation: DVec3) -> u64 {
    e.dispatch(Command::NewMesh).unwrap();
    let id = e.scene.active().unwrap().id;
    let item = e.scene.item_mut(id).unwrap();
    item.transform.translation = translation;
    item.transform.rotation = rotation;
    id
}

/// The fixture in Item mode with `a` and `b` selected, `a` the primary.
fn rig(context: ActionContext) -> Rig {
    let mut e = Editor::default();
    let p1 = new_item(&mut e, P1_PIVOT, dvec3(0., FRAC_PI_2, 0.));
    let p2 = new_item(&mut e, P2_PIVOT, dvec3(0., 0., FRAC_PI_2));
    let a = new_item(&mut e, dvec3(1., 0., 0.), dvec3(FRAC_PI_2, 0., 0.));
    let b = new_item(&mut e, dvec3(2., 0., 0.), DVec3::ZERO);
    e.scene.set_parent(a, Some(p1), false).unwrap();
    e.scene.set_parent(b, Some(p2), false).unwrap();
    e.dispatch(Command::Mode(Mode::Item)).unwrap();
    e.dispatch(Command::SelectItems(vec![a, b])).unwrap();
    assert_eq!(e.scene.selection.item, Some(a), "a is the primary");
    e.dispatch(Command::ActionContext(context)).unwrap();
    let r = Rig { e, p1, p2, a, b };
    // The fixture is what the constants say.
    assert!(near(world(&r.e, a).w_axis.truncate(), A_PIVOT));
    assert!(near(world(&r.e, b).w_axis.truncate(), B_PIVOT));
    assert!(DMat3::from_mat4(world(&r.e, a)).abs_diff_eq(a_axes(), 1e-12));
    assert!(DMat3::from_mat4(world(&r.e, b)).abs_diff_eq(b_axes(), 1e-12));
    r
}

fn world(e: &Editor, id: u64) -> DMat4 {
    e.scene.world_matrix(id).unwrap()
}
fn near(a: DVec3, b: DVec3) -> bool {
    a.distance(b) < 1e-9
}
fn with(center: CenterMode, axis: AxisOrientation) -> ActionContext {
    ActionContext { center, axis }
}

/// A tool with the values typed into it.
#[derive(Clone, Copy, Debug)]
struct Use {
    name: &'static str,
    tool: Tool,
    moved: DVec3,
    turned: DVec3,
    scaled: DVec3,
}
const BLANK: Use = Use {
    name: "",
    tool: Tool::Move,
    moved: DVec3::ZERO,
    turned: DVec3::ZERO,
    scaled: DVec3::ONE,
};
const MOVE: Use = Use {
    name: "Move",
    moved: dvec3(0.3, -0.2, 0.5),
    ..BLANK
};
const ROTATE: Use = Use {
    name: "Rotate",
    tool: Tool::Rotate,
    turned: dvec3(20., -35., 50.),
    ..BLANK
};
const SCALE: Use = Use {
    name: "Scale",
    tool: Tool::Scale,
    scaled: DVec3::splat(1.5),
    ..BLANK
};
const STRETCH: Use = Use {
    name: "Stretch",
    tool: Tool::Scale,
    scaled: dvec3(2., 0.5, 1.25),
    ..BLANK
};
/// Transform with a turn and an even scale (an uneven one is `STRETCH`'s
/// job; with a turn in the same edit it would skew an item).
const TRANSFORM: Use = Use {
    name: "Transform",
    tool: Tool::Transform,
    moved: dvec3(0.3, -0.2, 0.5),
    turned: dvec3(20., -35., 50.),
    scaled: DVec3::splat(1.5),
};

impl Use {
    fn params(self, e: &Editor) -> Parameters {
        let live = e.session.live.as_ref().unwrap().params.clone();
        match self.tool {
            Tool::Move => Parameters {
                delta: self.moved,
                ..live
            },
            Tool::Rotate => Parameters {
                delta: self.turned,
                ..live
            },
            Tool::Scale => Parameters {
                delta: self.scaled,
                ..live
            },
            _ => Parameters {
                delta: self.moved,
                rotation_delta: self.turned,
                scale_delta: self.scaled,
                ..live
            },
        }
    }
    /// The world edit about `center` in `axes`, as the rule sheet has it
    /// for any point v: C + B·(R·((Bᵀ·(v − C))·s) + d).
    fn edit(self, center: DVec3, axes: DMat3) -> DMat4 {
        let turn = DQuat::from_euler(
            EulerRot::XYZ,
            self.turned.x.to_radians(),
            self.turned.y.to_radians(),
            self.turned.z.to_radians(),
        );
        let b = DMat4::from_mat3(axes);
        DMat4::from_translation(center)
            * b
            * DMat4::from_translation(self.moved)
            * DMat4::from_quat(turn)
            * DMat4::from_scale(self.scaled)
            * b.transpose()
            * DMat4::from_translation(-center)
    }
}

/// Apply `u` to the live selection: preview, check the preview is what Drop
/// keeps, and that undo and redo round-trip. Returns the editor after the
/// drop.
fn apply(e: &mut Editor, u: Use) {
    let start = e.scene.clone();
    let steps = e.history.undo.len();
    e.dispatch(Command::Activate(u.tool)).unwrap();
    e.dispatch(Command::Preview(u.params(e)))
        .unwrap_or_else(|err| panic!("{}: {err}", u.name));
    let previewed = e.scene.clone();
    e.dispatch(Command::Drop).unwrap();
    assert!(e.scene == previewed, "{}: preview = dropped result", u.name);
    assert_eq!(e.history.undo.len(), steps + 1, "{}: one undo step", u.name);
    e.dispatch(Command::Undo).unwrap();
    assert!(e.scene == start, "{}: undo", u.name);
    e.dispatch(Command::Redo).unwrap();
    assert!(e.scene == previewed, "{}: redo", u.name);
}

/// Under `context`, each of `uses` on the two items gives each item the
/// world edit about its own `frames` entry (centre, axes): a's, then b's.
fn check(context: ActionContext, uses: &[Use], frames: [(DVec3, DMat3); 2]) {
    for &u in uses {
        let mut r = rig(context);
        let before = [world(&r.e, r.a), world(&r.e, r.b)];
        let parents = [world(&r.e, r.p1), world(&r.e, r.p2)];
        apply(&mut r.e, u);
        for (i, id) in [r.a, r.b].into_iter().enumerate() {
            let want = u.edit(frames[i].0, frames[i].1) * before[i];
            let got = world(&r.e, id);
            assert!(
                got.abs_diff_eq(want, 1e-9),
                "{} under {context:?}, item {i}:\n got {got:?}\nwant {want:?}",
                u.name
            );
        }
        // The parents aren't selected: they stay.
        assert_eq!([world(&r.e, r.p1), world(&r.e, r.p2)], parents);
    }
}

const WORLD: DMat3 = DMat3::IDENTITY;
const EVEN: [Use; 4] = [MOVE, ROTATE, SCALE, TRANSFORM];

#[test]
fn origin_turns_the_items_round_the_world_origin() {
    // C-ORIGIN + A-ORIGIN: one centre, World axes.
    let origin = with(CenterMode::Origin, AxisOrientation::World);
    check(origin, &EVEN, [(DVec3::ZERO, WORLD); 2]);
    // An item turned about the origin moves round it: 90° about world Z.
    let mut r = rig(origin);
    apply(
        &mut r.e,
        Use {
            turned: dvec3(0., 0., 90.),
            ..ROTATE
        },
    );
    assert!(near(world(&r.e, r.a).w_axis.truncate(), dvec3(0., 4., -1.)));
    assert!(near(world(&r.e, r.b).w_axis.truncate(), dvec3(-5., 0., 0.)));
    // ... and is turned itself: a's own X pointed along world -Z, which
    // world Z leaves alone; its own Y went from world X to world Y.
    let axes = DMat3::from_mat4(world(&r.e, r.a));
    assert!(near(axes.x_axis, dvec3(0., 0., -1.)));
    assert!(near(axes.y_axis, dvec3(0., 1., 0.)));
}

#[test]
fn parent_turns_each_item_round_its_own_parent() {
    // C-PARENT + A-PARENT, per item: the parent's pivot and axes.
    let parent = with(CenterMode::Parent, AxisOrientation::Parent);
    check(
        parent,
        &EVEN,
        [(P1_PIVOT, p1_axes()), (P2_PIVOT, p2_axes())],
    );
    // 90° about each parent's own Y: a orbits p1 (whose Y is world Y), b
    // orbits p2 (whose Y is world -X).
    let mut r = rig(parent);
    apply(
        &mut r.e,
        Use {
            turned: dvec3(0., 90., 0.),
            ..ROTATE
        },
    );
    // a: (0, 0, -1) from p1 turned 90° about world Y is (-1, 0, 0).
    assert!(near(world(&r.e, r.a).w_axis.truncate(), dvec3(3., 0., 0.)));
    // b: (0, 2, 0) from p2 turned 90° about world -X is (0, 0, -2).
    assert!(near(world(&r.e, r.b).w_axis.truncate(), dvec3(0., 3., -2.)));
    // In the parent's own space that is a plain turn about its Y: the
    // channels show it.
    let a = r.e.scene.item(r.a).unwrap();
    assert!(near(a.transform.translation, dvec3(0., 0., -1.)));
}

#[test]
fn parent_without_a_parent_is_the_world_origin_and_world_axes() {
    let mut e = Editor::default();
    let lone = new_item(&mut e, dvec3(2., 0., 0.), dvec3(0., 0., 0.4));
    e.dispatch(Command::Mode(Mode::Item)).unwrap();
    e.dispatch(Command::ActionContext(with(
        CenterMode::Parent,
        AxisOrientation::Parent,
    )))
    .unwrap();
    let before = world(&e, lone);
    apply(&mut e, ROTATE);
    assert!(world(&e, lone).abs_diff_eq(ROTATE.edit(DVec3::ZERO, WORLD) * before, 1e-9));
}

#[test]
fn pivot_center_parent_axis_and_item_parent_turn_in_place_on_the_parents_axes() {
    // C-PIVOT + A-PARENT (both menu names): each item's own pivot, its
    // parent's axes. Nothing orbits.
    let context = with(CenterMode::Pivot, AxisOrientation::Parent);
    check(context, &EVEN, [(A_PIVOT, p1_axes()), (B_PIVOT, p2_axes())]);
    let mut r = rig(context);
    apply(&mut r.e, ROTATE);
    assert!(near(world(&r.e, r.a).w_axis.truncate(), A_PIVOT));
    assert!(near(world(&r.e, r.b).w_axis.truncate(), B_PIVOT));
}

#[test]
fn selection_local_and_pivot_use_each_items_own_pivot_and_axes() {
    // Every selection-based centre, Local and Pivot: the item's own pivot.
    // A-SEL, A-ELEM, A-LOCAL (and A-PIVOT): the item's own axes. Own axes
    // take an uneven scale too (STRETCH): it is the item's own Scale.
    let own = [(A_PIVOT, a_axes()), (B_PIVOT, b_axes())];
    let all = [MOVE, ROTATE, SCALE, STRETCH, TRANSFORM];
    for context in [
        with(CenterMode::Selection, AxisOrientation::Selection),
        with(CenterMode::SelectionBorder, AxisOrientation::Selection),
        ActionContext::LOCAL,
        with(CenterMode::Pivot, AxisOrientation::Item),
        // Item Local.
        with(CenterMode::Pivot, AxisOrientation::Local),
        with(CenterMode::Automatic, AxisOrientation::Local),
    ] {
        check(context, &all, own);
    }
    // The channels say the same thing plainly: an uneven scale multiplies
    // the item's own Scale, and nothing else changes.
    let mut r = rig(ActionContext::LOCAL);
    let before = r.e.scene.item(r.a).unwrap().transform.clone();
    apply(&mut r.e, STRETCH);
    let after = &r.e.scene.item(r.a).unwrap().transform;
    assert!(near(after.scale, STRETCH.scaled));
    assert_eq!(after.translation, before.translation);
    assert_eq!(after.rotation, before.rotation);
}

#[test]
fn selection_centres_with_world_axes_turn_each_item_in_place() {
    // Automatic, Selection Center Auto Axis and Item World: own pivot,
    // World axes.
    for context in [
        with(CenterMode::Automatic, AxisOrientation::World),
        with(CenterMode::SelectionAutoAxis, AxisOrientation::World),
        with(CenterMode::Pivot, AxisOrientation::World),
    ] {
        check(context, &EVEN, [(A_PIVOT, WORLD), (B_PIVOT, WORLD)]);
    }
}

#[test]
fn an_uneven_scale_along_axes_the_item_lines_up_with_lands_in_its_own_scale() {
    // Item World (C-PIVOT + A-ORIGIN) on the fixture: both items are
    // turned by quarter turns, so the world axes run along their own axes
    // in another order. World (2, 0.5, 1.25): a's own X lies along world
    // Z, its Y along world X, its Z along world Y.
    let context = with(CenterMode::Pivot, AxisOrientation::World);
    check(context, &[STRETCH], [(A_PIVOT, WORLD), (B_PIVOT, WORLD)]);
    let mut r = rig(context);
    apply(&mut r.e, STRETCH);
    assert!(near(
        r.e.scene.item(r.a).unwrap().transform.scale,
        dvec3(1.25, 2., 0.5)
    ));
    assert!(near(
        r.e.scene.item(r.b).unwrap().transform.scale,
        dvec3(0.5, 2., 1.25)
    ));
}

#[test]
fn an_edit_that_skews_an_item_leans_it_as_its_polygons_would() {
    // An item turned 45° about Z, Origin: an uneven scale along the world
    // axes leans its sides. The item takes a shear (item_shear.rs; refused
    // before items could hold one, ACR-Q32) and lands where the world edit
    // puts it.
    let mut e = Editor::default();
    let id = new_item(&mut e, dvec3(2., 1., 0.), dvec3(0., 0., 45f64.to_radians()));
    e.dispatch(Command::Mode(Mode::Item)).unwrap();
    e.dispatch(Command::ActionContext(with(
        CenterMode::Origin,
        AxisOrientation::World,
    )))
    .unwrap();
    let start = e.scene.clone();
    let before = start.world_matrix(id).unwrap();
    apply(&mut e, STRETCH);
    let after = e.scene.world_matrix(id).unwrap();
    assert!(after.abs_diff_eq(DMat4::from_scale(STRETCH.scaled) * before, 1e-9));
    let t = e.scene.item(id).unwrap().transform.clone();
    assert!(t.shear.x.abs() > 0.1, "X and Y lean in the XY plane: {t:?}");
    assert_eq!((t.shear.y, t.shear.z), (0., 0.));
    e.scene.validate().unwrap();
    // The opposite stretch takes the lean out again, exactly none.
    apply(
        &mut e,
        Use {
            scaled: STRETCH.scaled.recip(),
            ..STRETCH
        },
    );
    let back = &e.scene.item(id).unwrap().transform;
    assert_eq!(back.shear, DVec3::ZERO);
    assert!(e.scene.world_matrix(id).unwrap().abs_diff_eq(before, 1e-9));
    // An even scale never leans: the item moves away from the origin and
    // grows.
    e.scene = start.clone();
    apply(&mut e, SCALE);
    let t = &e.scene.item(id).unwrap().transform;
    assert!(near(t.translation, dvec3(3., 1.5, 0.)));
    assert!(near(t.scale, DVec3::splat(1.5)));
    assert_eq!(t.shear, DVec3::ZERO);
    assert_eq!(t.rotation, start.item(id).unwrap().transform.rotation);
}

#[test]
fn a_turn_under_an_unevenly_scaled_parent_leans_the_child() {
    // The parent is three times as wide as tall; its child turned about
    // world Z keeps its true shape in the world, which in the parent's
    // squashed space is a lean.
    let mut e = Editor::default();
    let parent = new_item(&mut e, dvec3(1., 0., 0.), DVec3::ZERO);
    e.scene.item_mut(parent).unwrap().transform.scale = dvec3(3., 1., 1.);
    let child = new_item(&mut e, dvec3(0., 2., 0.), DVec3::ZERO);
    e.scene.item_mut(child).unwrap().parent = Some(parent);
    e.dispatch(Command::Mode(Mode::Item)).unwrap();
    e.scene.select_item(Some(child));
    e.dispatch(Command::ActionContext(with(
        CenterMode::Origin,
        AxisOrientation::World,
    )))
    .unwrap();
    let before = e.scene.world_matrix(child).unwrap();
    let turn = Use {
        name: "Turn",
        tool: Tool::Rotate,
        turned: dvec3(0., 0., 30.),
        ..BLANK
    };
    apply(&mut e, turn);
    let after = e.scene.world_matrix(child).unwrap();
    let edit = DMat4::from_rotation_z(30f64.to_radians());
    assert!(after.abs_diff_eq(edit * before, 1e-9));
    assert!(e.scene.item(child).unwrap().transform.shear.x.abs() > 0.1);
    assert_eq!(e.scene.item(parent).unwrap().transform.shear, DVec3::ZERO);
}

#[test]
fn element_and_screen_turn_the_items_round_the_picked_point() {
    let point = dvec3(1., 2., 3.);
    // C-ELEM with A-ELEM: the picked point, each item's own axes.
    let element = with(
        CenterMode::Element(PickedPoint::new(point)),
        AxisOrientation::Element(PickedFrame::WORLD),
    );
    check(element, &EVEN, [(point, a_axes()), (point, b_axes())]);
    // C-SCREEN with A-SCREEN: the placed point, the view's axes as kept.
    let view = DMat3::from_cols(dvec3(0., 0., 1.), dvec3(0., 1., 0.), dvec3(-1., 0., 0.));
    let screen = with(
        CenterMode::Screen(PickedPoint::new(point)),
        AxisOrientation::Screen(PickedFrame::from_basis(view)),
    );
    check(screen, &EVEN, [(point, view); 2]);
}

#[test]
fn a_placed_centre_is_one_centre_for_every_item() {
    // C-AUTO's press (SetActionCenter): the items turn round the point.
    let placed = dvec3(-1., 0., 2.);
    let mut r = rig(with(CenterMode::Automatic, AxisOrientation::World));
    let before = [world(&r.e, r.a), world(&r.e, r.b)];
    r.e.dispatch(Command::Activate(Tool::Rotate)).unwrap();
    r.e.dispatch(Command::SetActionCenter(placed)).unwrap();
    assert_eq!(r.e.handle_frame().unwrap().center, placed);
    r.e.dispatch(Command::Preview(ROTATE.params(&r.e))).unwrap();
    let previewed = r.e.scene.clone();
    r.e.dispatch(Command::Drop).unwrap();
    assert!(r.e.scene == previewed);
    for (i, id) in [r.a, r.b].into_iter().enumerate() {
        let want = ROTATE.edit(placed, WORLD) * before[i];
        assert!(world(&r.e, id).abs_diff_eq(want, 1e-9), "item {i}");
    }
}

#[test]
fn symmetry_changes_nothing_in_item_mode() {
    for context in [
        ActionContext::default(),
        with(CenterMode::Origin, AxisOrientation::World),
        with(CenterMode::Selection, AxisOrientation::Selection),
        ActionContext::LOCAL,
    ] {
        for u in EVEN {
            let mut plain = rig(context);
            apply(&mut plain.e, u);
            let mut mirrored = rig(context);
            mirrored
                .e
                .dispatch(Command::Symmetry(Symmetry::x()))
                .unwrap();
            apply(&mut mirrored.e, u);
            assert!(
                plain.e.scene == mirrored.e.scene,
                "{} under {context:?}",
                u.name
            );
            mirrored.e.dispatch(Command::Activate(Tool::Move)).unwrap();
            let pivots = mirrored.e.live_pivots().unwrap().unwrap();
            assert_eq!(pivots.primary, None, "no primary side in Item mode");
        }
    }
}

#[test]
fn the_service_lists_one_frame_per_item_and_the_handle_is_the_primarys() {
    let r = rig(with(CenterMode::Parent, AxisOrientation::Parent));
    let resolved =
        r.e.pivot_request(&r.e.scene, Tool::Rotate)
            .resolve()
            .unwrap();
    assert!(resolved.items.is_empty(), "no mesh points in Item mode");
    let targets = &resolved.item_targets;
    assert_eq!(
        targets.iter().map(|t| t.item).collect::<Vec<_>>(),
        [r.a, r.b]
    );
    assert!(targets.iter().all(|t| t.edit == ItemEdit::About));
    assert!(near(targets[0].frame.center, P1_PIVOT));
    assert!(targets[0].frame.basis.abs_diff_eq(p1_axes(), 1e-12));
    assert!(near(targets[1].frame.center, P2_PIVOT));
    assert!(targets[1].frame.basis.abs_diff_eq(p2_axes(), 1e-12));
    // The one handle is the primary item's frame, and the live tool shows
    // and uses the same answer.
    assert_eq!(resolved.handle, targets[0].frame);
    let mut e = r.e;
    e.dispatch(Command::Activate(Tool::Rotate)).unwrap();
    assert_eq!(e.handle_frame(), Some(resolved.handle));
    assert_eq!(e.live_pivots().unwrap().unwrap().item_targets, *targets);
    // Local: the handle sits on the primary item with its own axes.
    e.dispatch(Command::ActionContext(ActionContext::LOCAL))
        .unwrap();
    let handle = e.handle_frame().unwrap();
    assert!(near(handle.center, A_PIVOT));
    assert!(handle.basis.abs_diff_eq(a_axes(), 1e-12));
}

#[test]
fn locked_items_and_children_of_selected_parents_stay_out() {
    let origin = with(CenterMode::Origin, AxisOrientation::World);
    // b's parent selected with it: b follows p2 and isn't moved twice.
    let mut r = rig(origin);
    r.e.dispatch(Command::SelectItems(vec![r.a, r.b, r.p2]))
        .unwrap();
    let before = [world(&r.e, r.a), world(&r.e, r.b), world(&r.e, r.p2)];
    let b_channels = r.e.scene.item(r.b).unwrap().transform.clone();
    apply(&mut r.e, ROTATE);
    let edit = ROTATE.edit(DVec3::ZERO, WORLD);
    assert!(world(&r.e, r.a).abs_diff_eq(edit * before[0], 1e-9));
    assert!(world(&r.e, r.p2).abs_diff_eq(edit * before[2], 1e-9));
    assert!(world(&r.e, r.b).abs_diff_eq(edit * before[1], 1e-9));
    assert_eq!(r.e.scene.item(r.b).unwrap().transform, b_channels);
    // A locked item stays where it is; the other still turns.
    let mut r = rig(origin);
    r.e.scene.item_mut(r.b).unwrap().common.assembly.lock = item_common::Choice::Yes;
    let before = [world(&r.e, r.a), world(&r.e, r.b)];
    apply(&mut r.e, ROTATE);
    assert!(world(&r.e, r.a).abs_diff_eq(edit * before[0], 1e-9));
    assert_eq!(world(&r.e, r.b), before[1]);
    // Every item locked: refused.
    r.e.scene.item_mut(r.a).unwrap().common.assembly.lock = item_common::Choice::Yes;
    r.e.dispatch(Command::Activate(Tool::Rotate)).unwrap();
    assert!(r.e.dispatch(Command::Preview(ROTATE.params(&r.e))).is_err());
}

#[test]
fn the_default_action_center_still_writes_the_channels() {
    // (none): the values go straight into the channels (ACR-Q31). One
    // item: a child's Move is in its parent's space (IT-07).
    let mut r = rig(ActionContext::default());
    r.e.dispatch(Command::SelectItems(vec![r.a])).unwrap();
    let before = r.e.scene.item(r.a).unwrap().transform.clone();
    apply(&mut r.e, MOVE);
    apply(&mut r.e, ROTATE);
    apply(&mut r.e, STRETCH);
    let t = &r.e.scene.item(r.a).unwrap().transform;
    assert_eq!(t.translation, before.translation + MOVE.moved);
    assert_eq!(
        t.rotation,
        before.rotation + ROTATE.turned.map(f64::to_radians)
    );
    assert_eq!(t.scale, before.scale * STRETCH.scaled);
    // Several items: each turns and scales about its own pivot (C-AUTO in
    // Item mode; it was their shared middle, MAM-Q08), and Move is in the
    // world so they move together (MAM-Q10).
    let mut r = rig(ActionContext::default());
    let before = [world(&r.e, r.a), world(&r.e, r.b)];
    let resolved =
        r.e.pivot_request(&r.e.scene, Tool::Rotate)
            .resolve()
            .unwrap();
    assert!(
        resolved
            .item_targets
            .iter()
            .all(|t| t.edit == ItemEdit::ChannelsWorldMove)
    );
    assert!(near(resolved.handle.center, A_PIVOT), "on the primary");
    apply(&mut r.e, ROTATE);
    apply(&mut r.e, SCALE);
    assert!(near(world(&r.e, r.a).w_axis.truncate(), A_PIVOT));
    assert!(near(world(&r.e, r.b).w_axis.truncate(), B_PIVOT));
    assert!(near(
        r.e.scene.item(r.b).unwrap().transform.rotation,
        ROTATE.turned.map(f64::to_radians)
    ));
    apply(&mut r.e, MOVE);
    assert!(near(
        world(&r.e, r.a).w_axis.truncate(),
        before[0].w_axis.truncate() + MOVE.moved
    ));
    assert!(near(
        world(&r.e, r.b).w_axis.truncate(),
        before[1].w_axis.truncate() + MOVE.moved
    ));
}

#[test]
fn a_lone_child_under_the_default_action_center_shows_its_parents_axes() {
    // GitHub #506: one child of a turned parent takes Move in its
    // parent's space (IT-07), so the handle's arrows point along the
    // parent's axes and a drag along an arrow moves the child along it.
    let mut r = rig(ActionContext::default());
    r.e.dispatch(Command::SelectItems(vec![r.a])).unwrap();
    r.e.dispatch(Command::Activate(Tool::Move)).unwrap();
    let handle = r.e.handle_frame().expect("a handle frame");
    assert!(
        handle.basis.abs_diff_eq(p1_axes(), 1e-12),
        "the parent's axes"
    );
    assert!(near(handle.center, A_PIVOT), "on the child's pivot");
    r.e.dispatch(Command::Drop).unwrap();
    let before = world(&r.e, r.a).w_axis.truncate();
    let along_x = Use {
        moved: dvec3(0.5, 0., 0.),
        ..MOVE
    };
    apply(&mut r.e, along_x);
    let moved = world(&r.e, r.a).w_axis.truncate() - before;
    assert!(
        near(moved, handle.basis.x_axis * 0.5),
        "along the X arrow: {moved}"
    );
    // Without a parent, and with several items selected, the arrows stay
    // the World's.
    for selected in [vec![r.p1], vec![r.a, r.b]] {
        r.e.dispatch(Command::SelectItems(selected)).unwrap();
        r.e.dispatch(Command::Activate(Tool::Move)).unwrap();
        assert_eq!(r.e.handle_frame().unwrap().basis, DMat3::IDENTITY);
        r.e.dispatch(Command::Drop).unwrap();
    }
}

#[test]
fn changing_the_action_center_re_applies_the_live_values_in_one_step() {
    // Section 7: no jump to zero, no doubling, one undo step.
    let origin = with(CenterMode::Origin, AxisOrientation::World);
    let pivot = with(CenterMode::Pivot, AxisOrientation::Item);
    let mut r = rig(origin);
    let start = r.e.scene.clone();
    let before = [world(&r.e, r.a), world(&r.e, r.b)];
    let steps = r.e.history.undo.len();
    r.e.dispatch(Command::Activate(Tool::Rotate)).unwrap();
    r.e.dispatch(Command::Preview(ROTATE.params(&r.e))).unwrap();
    r.e.dispatch(Command::ActionContext(pivot)).unwrap();
    let frames = [(A_PIVOT, a_axes()), (B_PIVOT, b_axes())];
    for (i, id) in [r.a, r.b].into_iter().enumerate() {
        let want = ROTATE.edit(frames[i].0, frames[i].1) * before[i];
        assert!(world(&r.e, id).abs_diff_eq(want, 1e-9), "item {i}");
    }
    assert_eq!(
        r.e.session.live.as_ref().unwrap().params.delta,
        ROTATE.turned
    );
    r.e.dispatch(Command::Drop).unwrap();
    assert_eq!(r.e.history.undo.len(), steps + 1);
    r.e.dispatch(Command::Undo).unwrap();
    assert!(r.e.scene == start);
}

#[test]
fn a_small_turn_is_a_small_change_in_the_rotation_channels() {
    // An item whose Rotation is outside the angles a matrix gives back on
    // its own (Y past 90°, X wound past a whole turn): a 2° turn about
    // world X keeps every channel near where it was.
    let was = dvec3(
        400f64.to_radians(),
        120f64.to_radians(),
        -30f64.to_radians(),
    );
    let mut e = Editor::default();
    let id = new_item(&mut e, dvec3(1., 0., 0.), was);
    e.dispatch(Command::Mode(Mode::Item)).unwrap();
    e.dispatch(Command::ActionContext(with(
        CenterMode::Pivot,
        AxisOrientation::World,
    )))
    .unwrap();
    let before = world(&e, id);
    let turn = Use {
        turned: dvec3(2., 0., 0.),
        ..ROTATE
    };
    apply(&mut e, turn);
    assert!(world(&e, id).abs_diff_eq(turn.edit(dvec3(1., 0., 0.), WORLD) * before, 1e-9));
    let now = e.scene.item(id).unwrap().transform.rotation;
    assert!(
        (now - was).abs().max_element() < 5f64.to_radians(),
        "{:?} -> {:?}",
        was.map(f64::to_degrees),
        now.map(f64::to_degrees)
    );
}

#[test]
fn a_negative_scale_on_the_items_own_axes_flips_that_scale_channel() {
    let mut r = rig(ActionContext::LOCAL);
    let before = r.e.scene.item(r.a).unwrap().transform.clone();
    r.e.dispatch(Command::Activate(Tool::Scale)).unwrap();
    let params = Parameters {
        delta: dvec3(1., -2., 1.),
        negative_scale: true,
        ..r.e.session.live.as_ref().unwrap().params.clone()
    };
    r.e.dispatch(Command::Preview(params)).unwrap();
    r.e.dispatch(Command::Drop).unwrap();
    let after = &r.e.scene.item(r.a).unwrap().transform;
    assert!(near(after.scale, dvec3(1., -2., 1.)));
    assert_eq!(after.rotation, before.rotation);
    assert_eq!(after.translation, before.translation);
}

#[test]
fn between_drags_the_frame_is_the_action_centers_answer_for_the_moved_items() {
    // A drag ends as its own step and the tool stays on. The Action
    // Center is placed when the tool starts: after a Move the handle rides
    // along with the items, as in component modes (#697, ACR-Q36a), so the
    // next turn goes round the moved handle.
    let origin = with(CenterMode::Origin, AxisOrientation::World);
    let mut r = rig(origin);
    r.e.dispatch(Command::Activate(Tool::Transform)).unwrap();
    let moved = Parameters {
        delta: MOVE.moved,
        ..r.e.session.live.as_ref().unwrap().params.clone()
    };
    r.e.dispatch(Command::Preview(moved)).unwrap();
    r.e.dispatch(Command::CommitTransformStep).unwrap();
    let carried = r.e.handle_frame().unwrap().center;
    assert!(near(carried, MOVE.moved), "{carried}");
    let before = [world(&r.e, r.a), world(&r.e, r.b)];
    let turned = Parameters {
        rotation_delta: ROTATE.turned,
        ..r.e.session.live.as_ref().unwrap().params.clone()
    };
    r.e.dispatch(Command::Preview(turned)).unwrap();
    for (i, id) in [r.a, r.b].into_iter().enumerate() {
        let want = ROTATE.edit(carried, WORLD) * before[i];
        assert!(world(&r.e, id).abs_diff_eq(want, 1e-9), "item {i}");
    }
    // An item's own pivot moves with it: the handle follows the primary.
    let mut r = rig(with(CenterMode::Pivot, AxisOrientation::Item));
    r.e.dispatch(Command::Activate(Tool::Move)).unwrap();
    r.e.dispatch(Command::Preview(MOVE.params(&r.e))).unwrap();
    r.e.dispatch(Command::CommitTransformStep).unwrap();
    let handle = r.e.handle_frame().unwrap();
    assert!(near(handle.center, A_PIVOT + a_axes() * MOVE.moved));
    assert!(near(handle.center, world(&r.e, r.a).w_axis.truncate()));
    // A placed centre stays where it was put, and a continued drag
    // (Shift-drag) takes it up again.
    let placed = dvec3(-1., 0., 2.);
    let mut r = rig(with(CenterMode::Automatic, AxisOrientation::World));
    let before = [world(&r.e, r.a), world(&r.e, r.b)];
    r.e.dispatch(Command::Activate(Tool::Rotate)).unwrap();
    r.e.dispatch(Command::SetActionCenter(placed)).unwrap();
    r.e.dispatch(Command::Preview(ROTATE.params(&r.e))).unwrap();
    r.e.dispatch(Command::CommitTransformStep).unwrap();
    assert_eq!(r.e.handle_frame().unwrap().center, placed);
    let after = r.e.scene.clone();
    r.e.dispatch(Command::ContinueTransformStep).unwrap();
    r.e.dispatch(Command::Preview(ROTATE.params(&r.e))).unwrap();
    assert!(
        r.e.scene == after,
        "the continued drag re-applies the same turn"
    );
    for (i, id) in [r.a, r.b].into_iter().enumerate() {
        let want = ROTATE.edit(placed, WORLD) * before[i];
        assert!(world(&r.e, id).abs_diff_eq(want, 1e-9), "item {i}");
    }
}
