//! An Instancer's own transform moves its copies (Leo, 2026-12-18).
//! Acceptance criteria:
//!
//! 1. Moving, turning or scaling the Instancer moves, turns and scales
//!    every copy about the Instancer, in the view and in renders alike.
//! 2. An Instancer that was never moved has its copies where they were.
//! 3. Moving the group that holds the Instancer and its cloud moves the
//!    copies by as much as the group, not twice.
//! 4. A parent given to the Instancer alone carries the copies too; a
//!    cloud parented to the Instancer isn't moved twice.
//! 5. A drag's preview, its drop, undo and redo, and save and reopen agree.
//! 6. Freeze Instancer leaves the copies where they were shown.
//! 7. Parent in Place leaves the copies in place too.
use glam::{DMat4, DVec3};
use operandi_core::evaluate::Purpose;
use operandi_core::item_list::AddItemKind;
use operandi_core::replicator::{self, Replicator};
use operandi_core::*;

const DISPLAY: Purpose = Purpose::Display { base_edit: None };

struct Ids {
    group: u64,
    cloud: u64,
    rep: u64,
}

/// A group at X 5 holding a cloud (three points) and an Instancer of a box
/// outside it.
fn scene() -> (Editor, Ids) {
    let mut e = Editor::default();
    e.dispatch(Command::NewMesh).unwrap();
    let proto = e.scene.active().unwrap().id;
    e.scene.active_mut().unwrap().mesh = Mesh::box_mesh(DVec3::ZERO, DVec3::splat(0.5), 0)
        .unwrap()
        .into();
    e.dispatch(Command::NewMesh).unwrap();
    let cloud = e.scene.active().unwrap().id;
    e.scene.active_mut().unwrap().mesh = Mesh {
        vertices: (0..3).map(|k| DVec3::new(f64::from(k), 0., 0.)).collect(),
        ..Default::default()
    }
    .into();
    let mut add = |kind| {
        e.dispatch(Command::AddItem(kind)).unwrap();
        e.scene.selection.item.unwrap()
    };
    let group = add(AddItemKind::GroupLocator);
    let rep = add(AddItemKind::Replicator);
    e.scene.item_mut(group).unwrap().transform.translation.x = 5.;
    for id in [cloud, rep] {
        e.scene.item_mut(id).unwrap().parent = Some(group);
    }
    e.scene.item_mut(rep).unwrap().replicator = Some(Box::new(Replicator {
        point_source: cloud,
        prototype: proto,
        ..Default::default()
    }));
    e.dispatch(Command::Mode(Mode::Item)).unwrap();
    e.history.undo.clear();
    (e, Ids { group, cloud, rep })
}

/// The copies' world matrices, the same in the view and in a render.
fn shown(e: &Editor) -> Vec<DMat4> {
    let [view, render] = [DISPLAY, Purpose::Final].map(|purpose| {
        let s = e.evaluated(purpose);
        s.items
            .iter()
            .filter(|i| replicator::copy_replicator(i.id).is_some())
            .map(|i| s.world_matrix(i.id).unwrap())
            .collect::<Vec<_>>()
    });
    assert_eq!(view.len(), 3);
    close(&view, &render);
    view
}

fn close(a: &[DMat4], b: &[DMat4]) {
    assert_eq!(a.len(), b.len());
    for (a, b) in a.iter().zip(b) {
        assert!(a.abs_diff_eq(*b, 1e-9), "{a}\n{b}");
    }
}

fn places(e: &Editor) -> Vec<DVec3> {
    shown(e).iter().map(|m| m.w_axis.truncate()).collect()
}

fn near(got: &[DVec3], want: [DVec3; 3]) {
    for (g, w) in got.iter().zip(want) {
        assert!(g.abs_diff_eq(w, 1e-9), "{got:?} vs {want:?}");
    }
}

#[test]
fn the_instancer_moves_turns_and_scales_its_copies() {
    let (mut e, ids) = scene();
    let at = |x: f64, y: f64, z: f64| DVec3::new(x, y, z);
    near(
        &places(&e),
        [at(5., 0., 0.), at(6., 0., 0.), at(7., 0., 0.)],
    );
    let t = |e: &mut Editor, f: fn(&mut Transform)| {
        f(&mut e.scene.item_mut(ids.rep).unwrap().transform);
    };
    t(&mut e, |t| t.translation = DVec3::new(0., 2., 1.));
    near(
        &places(&e),
        [at(5., 2., 1.), at(6., 2., 1.), at(7., 2., 1.)],
    );
    // A quarter turn about Y takes +X to -Z, round the Instancer.
    t(&mut e, |t| t.rotation.y = std::f64::consts::FRAC_PI_2);
    near(
        &places(&e),
        [at(5., 2., 1.), at(5., 2., 0.), at(5., 2., -1.)],
    );
    let x = shown(&e)[0].transform_vector3(DVec3::X);
    assert!(x.abs_diff_eq(-DVec3::Z, 1e-9), "each copy turns too: {x}");
    t(&mut e, |t| t.scale = DVec3::splat(2.));
    near(
        &places(&e),
        [at(5., 2., 1.), at(5., 2., -1.), at(5., 2., -3.)],
    );
    let size = shown(&e)[0].transform_vector3(DVec3::X).length();
    assert!((size - 2.).abs() < 1e-9, "each copy grows too: {size}");
}

#[test]
fn a_group_above_both_counts_once() {
    let (mut e, ids) = scene();
    e.scene.item_mut(ids.rep).unwrap().transform.translation.y = 2.;
    let before = shown(&e);
    e.scene.item_mut(ids.group).unwrap().transform.translation.z = 3.;
    let up = DMat4::from_translation(DVec3::Z * 3.);
    close(
        &shown(&e),
        &before.iter().map(|m| up * *m).collect::<Vec<_>>(),
    );
    // The cloud's own move still moves them.
    e.scene.item_mut(ids.cloud).unwrap().transform.translation.x = 1.;
    near(&places(&e), [6., 7., 8.].map(|x| DVec3::new(x, 2., 3.)));
}

#[test]
fn parents_of_the_instancer_alone_carry_the_copies() {
    let (mut e, ids) = scene();
    e.dispatch(Command::AddItem(AddItemKind::GroupLocator))
        .unwrap();
    let outer = e.scene.selection.item.unwrap();
    e.scene.item_mut(outer).unwrap().parent = None;
    let before = shown(&e);
    e.scene.item_mut(outer).unwrap().transform.translation.x = 5.;
    e.scene.set_parent(ids.rep, Some(outer), true).unwrap();
    e.scene.set_parent(ids.cloud, None, true).unwrap();
    // Its new parent already stood at X 5, so its own place undoes that.
    e.scene.item_mut(ids.rep).unwrap().transform.translation.x = -5.;
    close(&shown(&e), &before);
    e.scene.item_mut(outer).unwrap().transform.translation.y = 4.;
    near(&places(&e), [5., 6., 7.].map(|x| DVec3::new(x, 4., 0.)));
    // The cloud under the Instancer: the Instancer's move counts once.
    e.scene.item_mut(ids.rep).unwrap().transform = Transform::default();
    e.scene.item_mut(outer).unwrap().transform = Transform::default();
    e.scene.item_mut(ids.cloud).unwrap().transform = Transform::default();
    e.scene.set_parent(ids.cloud, Some(ids.rep), false).unwrap();
    e.scene.item_mut(ids.rep).unwrap().transform.translation.z = 2.;
    near(&places(&e), [0., 1., 2.].map(|x| DVec3::new(x, 0., 2.)));
}

#[test]
fn a_drag_its_undo_and_a_reopened_file_agree() {
    let (mut e, ids) = scene();
    let start = shown(&e);
    e.dispatch(Command::SelectItem(Some(ids.rep))).unwrap();
    e.dispatch(Command::Activate(Tool::Move)).unwrap();
    for step in 1..=4 {
        let mut p = e.session.live.as_ref().unwrap().params.clone();
        p.delta = DVec3::new(0., f64::from(step), 0.);
        e.dispatch(Command::Preview(p)).unwrap();
        let y: Vec<f64> = places(&e).iter().map(|p| p.y).collect();
        assert!(
            y.iter().all(|y| (y - f64::from(step)).abs() < 1e-9),
            "{y:?}"
        );
    }
    e.dispatch(Command::Drop).unwrap();
    let moved = shown(&e);
    assert!((moved[0].w_axis.y - 4.).abs() < 1e-9);
    e.dispatch(Command::Undo).unwrap();
    close(&shown(&e), &start);
    e.dispatch(Command::Redo).unwrap();
    close(&shown(&e), &moved);
    let path = std::env::temp_dir().join(format!("replicator-move-{}.opscene", std::process::id()));
    operandi_core::persistence::save(&path, &e.scene).unwrap();
    let reopened = Editor {
        scene: operandi_core::persistence::load(&path).unwrap(),
        ..Default::default()
    };
    std::fs::remove_file(path).ok();
    close(&shown(&reopened), &moved);
}

#[test]
fn freezing_a_moved_instancer_keeps_its_copies_in_place() {
    let (mut e, ids) = scene();
    let t = &mut e.scene.item_mut(ids.rep).unwrap().transform;
    t.translation.y = 2.;
    t.rotation.y = 0.5;
    let before = shown(&e);
    e.scene.select_item(Some(ids.rep));
    e.dispatch(Command::FreezeReplicator).unwrap();
    let frozen: Vec<DMat4> = e
        .scene
        .items
        .iter()
        .filter(|i| i.parent == Some(ids.group) && i.instance_of.is_some())
        .map(|i| e.scene.world_matrix(i.id).unwrap())
        .collect();
    close(&frozen, &before);
}

/// An Instancer at the world's origin, put into its cloud's turned and
/// moved group in place (and out again): its copies stay.
#[test]
fn parenting_in_place_leaves_the_copies_where_they_are() {
    let (mut e, ids) = scene();
    let group = &mut e.scene.item_mut(ids.group).unwrap().transform;
    group.translation = DVec3::new(-6., 0., -24.);
    group.rotation.y = 1.54;
    e.scene.item_mut(ids.rep).unwrap().parent = None;
    let before = shown(&e);
    e.scene.set_parent(ids.rep, Some(ids.group), true).unwrap();
    close(&shown(&e), &before);
    // Now the group moves them once.
    e.scene.item_mut(ids.group).unwrap().transform.translation.y += 3.;
    let up = DMat4::from_translation(DVec3::Y * 3.);
    let moved: Vec<DMat4> = before.iter().map(|m| up * *m).collect();
    close(&shown(&e), &moved);
    // The cloud leaves the group, then the Instancer does.
    for id in [ids.cloud, ids.rep] {
        e.scene.set_parent(id, None, true).unwrap();
        close(&shown(&e), &moved);
    }
}
