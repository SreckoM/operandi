//! Exercises the public offline workflow with the same generated LWO3
//! fixtures, editor history and saved tags as the manual link.
use super::super::sync::{
    Change, Channel, Channel::*, Choice::*, Delivery, Notice, Owners, Session, Side::*,
};
use super::*;

mod exercise;
mod observe;
mod ownership;
mod paired;
mod recovery;
mod worker;

#[test]
fn policies_require_one_use_decisions_and_leave_unselected_conflicts_pending() {
    let (_dir, mut e) = linked();
    let mut other = e.clone();
    offset(&mut other, 0.5);
    move_uv(&mut other, 0.75);
    save_remote(&other);
    offset(&mut e, 0.25);
    let owners = [(Uv, Operandi)].into();
    let before = e.scene.clone();
    let (mut session, review) = Session::open(&e, owners).unwrap();
    assert_eq!(review.change(Geometry), Change::BothEdited);
    assert_eq!(review.change(Uv), Change::EditedByNonOwner(Layout));
    assert!(session.prepare(review, &[(Geometry, Transfer)]).is_err());
    for choices in [
        vec![],
        vec![(Uv, Transfer)],
        vec![(Geometry, Resolve(Layout)), (Geometry, Resolve(Operandi))],
        vec![(Materials, Resolve(Layout))],
    ] {
        let review = session.review(&e).unwrap();
        assert!(session.prepare(review, &choices).is_err());
        assert_eq!(e.scene, before);
    }
    let review = session.review(&e).unwrap();
    let pending = session
        .prepare(review, &[(Geometry, Resolve(Layout))])
        .unwrap();
    let receipt = session.commit(&mut e, pending).unwrap();
    assert_eq!(
        receipt.deferred,
        [(Uv, Change::EditedByNonOwner(Layout))].into()
    );
    assert!(session.needs_review());
    let review = session.review(&e).unwrap();
    assert_eq!(review.change(Geometry), Change::Clean);
    assert_eq!(review.change(Uv), Change::EditedByNonOwner(Layout));
    assert_eq!(
        e.scene.items[1].mesh.vertices,
        other.scene.items[1].mesh.vertices
    );
    let pending = session.prepare(review, &[(Uv, Resolve(Operandi))]).unwrap();
    session.commit(&mut e, pending).unwrap();
    assert_eq!(session.owner(Uv), Some(Operandi));
    assert_eq!(session.review(&e).unwrap().change(Uv), Change::Clean);
    other = e.clone();
    move_uv(&mut other, 0.125);
    save_remote(&other);
    let review = session.review(&e).unwrap();
    assert!(session.prepare(review, &[(Uv, Transfer)]).is_err());
}

#[test]
fn one_gesture_for_mixed_directions_retains_both_revisions_and_recovers_after_undo() {
    let (dir, mut e) = linked();
    let mut other = e.clone();
    move_uv(&mut other, 0.5);
    save_remote(&other);
    offset(&mut e, 0.25);
    let old = Link::selected(&e.scene).unwrap();
    let bytes = fs::read(&old.object).unwrap();
    let before = e.scene.clone();
    let mark = e.history_mark();
    let (mut session, review) = Session::open(&e, Owners::new()).unwrap();
    assert_eq!(review.change(Geometry), Change::Edited(Operandi));
    assert_eq!(review.change(Uv), Change::Edited(Layout));
    let pending = session
        .prepare(review, &[(Geometry, Transfer), (Uv, Transfer)])
        .unwrap();
    assert_eq!(e.scene, before);
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    let receipt = session.commit(&mut e, pending).unwrap();
    assert_eq!(receipt.revision, old.revision + 2);
    assert_eq!(receipt.sources, [(Geometry, Operandi), (Uv, Layout)].into());
    assert_eq!(e.steps_since(mark), 1);
    assert_eq!(fs::read(&old.object).unwrap(), bytes);
    assert_eq!(e.scene.items[0], before.items[0]);
    assert_eq!(
        e.scene.items[1].mesh.uv_maps,
        other.scene.items[1].mesh.uv_maps
    );
    let sent = Link::selected(&e.scene).unwrap();
    assert_ne!(sent.object, old.object);
    let raw = fs::read(&sent.object).unwrap();
    assert_eq!(lw_object::inspect(&raw).unwrap(), sent.remote);
    let after = e.scene.clone();
    e.dispatch(Command::Undo).unwrap();
    assert_eq!(e.scene, before);
    assert!(session.review(&e).is_err());
    let review = session.reconnect(&e).unwrap();
    assert_eq!(review.change(Geometry), Change::Edited(Operandi));
    assert_eq!(review.change(Uv), Change::Edited(Layout));
    assert_eq!(fs::read(&sent.object).unwrap(), raw);
    e.dispatch(Command::Redo).unwrap();
    assert_eq!(e.scene, after);
    let review = session.reconnect(&e).unwrap();
    assert!(
        Channel::ALL
            .into_iter()
            .all(|k| review.change(k) == Change::Clean)
    );
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 2);
}

#[test]
fn cancellation_or_late_native_or_disk_changes_leave_no_partial_transfer() {
    let (dir, mut e) = linked();
    let mut other = e.clone();
    move_uv(&mut other, 0.5);
    save_remote(&other);
    offset(&mut e, 0.25);
    let mark = e.history_mark();
    let (mut session, review) = Session::open(&e, Owners::new()).unwrap();
    let choices = [(Geometry, Transfer), (Uv, Transfer)];
    let pending = session.prepare(review, &choices).unwrap();
    session.cancel();
    assert!(session.commit(&mut e, pending).is_err());

    let review = session.review(&e).unwrap();
    let pending = session.prepare(review, &choices).unwrap();
    // Native changes smaller than LWO3's precision also expire approval.
    offset(&mut e, 1e-12);
    let expected = e.scene.clone();
    assert!(session.commit(&mut e, pending).is_err());
    assert_eq!(e.scene, expected);

    let review = session.review(&e).unwrap();
    let pending = session.prepare(review, &choices).unwrap();
    move_uv(&mut other, 0.75);
    save_remote(&other);
    assert!(session.commit(&mut e, pending).is_err());
    assert_eq!(e.scene, expected);
    assert_eq!(e.history_mark(), mark);
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    let review = session.review(&e).unwrap();
    move_uv(&mut other, 0.375);
    save_remote(&other);
    assert!(session.prepare(review, &choices).is_err());
    assert_eq!(e.scene, expected);
}

#[test]
fn native_only_shader_conflict_cannot_be_pushed_even_with_explicit_choice() {
    let (dir, mut e) = linked();
    let mut other = e.clone();
    let node = e.scene.shader_tree.material_for_tag("Copper").unwrap();
    let idx = e.scene.shader_tree.index(node).unwrap();
    let NodeKind::Material(m) = &mut other.scene.shader_tree.nodes[idx].kind else {
        panic!()
    };
    m.roughness = 0.625;
    move_uv(&mut other, 0.375);
    save_remote(&other);
    let NodeKind::Material(m) = &mut e.scene.shader_tree.nodes[idx].kind else {
        panic!()
    };
    m.clearcoat_amount = 0.125;
    let before = e.scene.clone();
    let (mut session, review) = Session::open(&e, Owners::new()).unwrap();
    assert_eq!(review.change(Materials), Change::BothEdited);
    assert!(
        session
            .prepare(review, &[(Uv, Transfer), (Materials, Resolve(Operandi))])
            .is_err()
    );
    assert_eq!(e.scene, before);
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
}

#[test]
fn a_burst_schedules_one_full_review_and_supersedes_the_previous_decision() {
    let (_dir, mut e) = linked();
    offset(&mut e, 0.125);
    let (mut session, review) = Session::open(&e, Owners::new()).unwrap();
    let scope = session.scope().unwrap();
    let pending = session.prepare(review, &[(Geometry, Transfer)]).unwrap();
    let first = Notice {
        scope: &scope,
        side: Layout,
        sequence: 1,
        channel: Some(Geometry),
        receipt: None,
    };
    let mut other = e.clone();
    offset(&mut other, -0.125);
    move_uv(&mut other, 0.75);
    save_remote(&other);
    let before = e.scene.clone();
    assert_eq!(session.notify(first), Delivery::Queued);
    assert_eq!(session.notify(first), Delivery::Duplicate);
    // Windows Layout 2025.0.5 delivered 39,206 events during the
    // generated 100-null playback and selection probe, 38,916 of them
    // motion notifications. Even treating every callback as dirty
    // requires only one review at the next gesture boundary.
    const OBSERVED_CALLBACKS: u64 = 39_206;
    for sequence in 2..=OBSERVED_CALLBACKS {
        assert_eq!(
            session.notify(Notice { sequence, ..first }),
            Delivery::Coalesced
        );
    }
    assert_eq!(session.notify(first), Delivery::Stale);
    assert_eq!(
        session.notify(Notice {
            side: Operandi,
            ..first
        }),
        Delivery::Coalesced
    );
    assert!(session.needs_review());
    assert!(session.commit(&mut e, pending).is_err());
    assert_eq!(e.scene, before);
    let review = session.review(&e).unwrap();
    assert!(!session.needs_review());
    assert_eq!(review.change(Geometry), Change::Edited(Operandi));
    // Layout's notification mislabeled the channel. The review still sees it.
    assert_eq!(review.change(Uv), Change::Edited(Layout));
    assert_eq!(
        session.notify(Notice {
            sequence: OBSERVED_CALLBACKS,
            ..first
        }),
        Delivery::Duplicate
    );
    assert!(!session.needs_review());
}

#[test]
fn exact_feedback_deduplicates_per_recipient_and_gaps_still_require_a_scan() {
    let (_dir, mut e) = linked();
    let mut other = e.clone();
    move_uv(&mut other, 0.375);
    save_remote(&other);
    offset(&mut e, 0.25);
    let (mut session, review) = Session::open(&e, Owners::new()).unwrap();
    let old = session.scope().unwrap();
    let pending = session
        .prepare(review, &[(Geometry, Transfer), (Uv, Transfer)])
        .unwrap();
    let receipt = session.commit(&mut e, pending).unwrap();
    let scope = session.scope().unwrap();
    let ack = Notice {
        scope: &scope,
        side: Layout,
        sequence: 1,
        channel: Some(Geometry),
        receipt: Some(&receipt.id),
    };
    assert_eq!(
        session.notify(Notice { scope: &old, ..ack }),
        Delivery::Stale
    );
    assert_eq!(session.notify(ack), Delivery::Echo);
    assert_eq!(session.notify(ack), Delivery::Duplicate);
    assert_eq!(
        session.notify(Notice {
            side: Operandi,
            channel: Some(Uv),
            ..ack
        }),
        Delivery::Echo
    );
    assert!(!session.needs_review());
    // Same receipt, wrong destination, unrelated channel or broken sequence.
    assert_eq!(
        session.notify(Notice {
            sequence: 2,
            side: Operandi,
            ..ack
        }),
        Delivery::Queued
    );
    let review = session.review(&e).unwrap();
    assert!(
        Channel::ALL
            .into_iter()
            .all(|k| review.change(k) == Change::Clean)
    );
    assert_eq!(
        session.notify(Notice {
            sequence: 2,
            channel: Some(Weights),
            ..ack
        }),
        Delivery::Queued
    );
    session.review(&e).unwrap();
    assert_eq!(
        session.notify(Notice { sequence: 4, ..ack }),
        Delivery::Queued
    );
    session.review(&e).unwrap();
    assert_eq!(
        session.notify(Notice {
            sequence: 5,
            receipt: None,
            ..ack
        }),
        Delivery::Queued
    );
    session.review(&e).unwrap();
    assert_eq!(
        session.notify(Notice {
            sequence: 6,
            receipt: Some("old"),
            ..ack
        }),
        Delivery::Queued
    );
}

#[test]
fn reconnect_rotates_scope_and_never_replays_old_work_or_another_links_decision() {
    let (_dir, mut e) = linked();
    offset(&mut e, 0.25);
    let (mut session, review) = Session::open(&e, Owners::new()).unwrap();
    let old = session.scope().unwrap();
    let pending = session.prepare(review, &[(Geometry, Transfer)]).unwrap();
    let stale = Notice {
        scope: &old,
        side: Layout,
        sequence: 1,
        channel: None,
        receipt: None,
    };
    session.disconnect();
    assert!(session.scope().is_none());
    assert_eq!(session.notify(stale), Delivery::WrongSession);
    assert!(session.review(&e).is_err());
    let review = session.reconnect(&e).unwrap();
    assert!(session.commit(&mut e, pending).is_err());
    assert_eq!(session.notify(stale), Delivery::WrongSession);
    let scope = session.scope().unwrap();
    assert_ne!(old.session, scope.session);
    assert_eq!(review.change(Geometry), Change::Edited(Operandi));
    let (_dir2, different) = linked();
    let (_, wrong) = Session::open(&different, Owners::new()).unwrap();
    assert!(session.prepare(wrong, &[(Geometry, Transfer)]).is_err());
    let mut future = scope.clone();
    future.revision += 1;
    assert_eq!(
        session.notify(Notice {
            scope: &future,
            ..stale
        }),
        Delivery::Reconnect
    );
    assert!(session.prepare(review, &[(Geometry, Transfer)]).is_err());
    assert!(session.reconnect(&different).is_err());
    assert!(session.scope().is_none());
    session.reconnect(&e).unwrap();
    let scope = session.scope().unwrap();
    assert_eq!(
        session.notify(Notice {
            scope: &scope,
            sequence: u64::MAX,
            ..stale
        }),
        Delivery::Reconnect
    );
}

#[test]
fn changing_authority_expires_approval_and_allows_one_explicit_exception() {
    let (_dir, mut e) = linked();
    offset(&mut e, 0.125);
    let (mut session, review) = Session::open(&e, Owners::new()).unwrap();
    let pending = session.prepare(review, &[(Geometry, Transfer)]).unwrap();
    session.set_owner(Geometry, Some(Layout));
    assert!(session.commit(&mut e, pending).is_err());
    let review = session.review(&e).unwrap();
    assert_eq!(review.change(Geometry), Change::EditedByNonOwner(Operandi));
    let pending = session
        .prepare(review, &[(Geometry, Resolve(Operandi))])
        .unwrap();
    session.commit(&mut e, pending).unwrap();
    offset(&mut e, 0.25);
    let review = session.reconnect(&e).unwrap();
    assert_eq!(review.change(Geometry), Change::EditedByNonOwner(Operandi));
    session.set_owner(Geometry, None);
    assert!(
        session
            .prepare(review, &[(Geometry, Resolve(Layout))])
            .is_err()
    );
    let review = session.review(&e).unwrap();
    assert_eq!(review.change(Geometry), Change::Edited(Operandi));
}

#[test]
fn all_five_channels_can_be_resolved_independently_in_one_atomic_update() {
    assert_eq!(Channel::ALL.map(Channel::name), CHANNELS);
    let dir = tempfile::tempdir().unwrap();
    let mut e = editor();
    set_maps(&mut e, 0.125, 0.25);
    let path = dir.path().join("Body.lwo");
    e.lwo_link("create", &path, None, "geometry", false)
        .unwrap();
    let mut other = e.clone();
    move_uv(&mut e, 0.25);
    move_uv(&mut other, 0.75);
    offset(&mut e, 0.25);
    offset(&mut other, 0.125);
    set_maps(&mut e, 0.625, 0.5);
    set_maps(&mut other, 0.375, 0.75);
    let id = e.scene.shader_tree.material_for_tag("Copper").unwrap();
    let idx = e.scene.shader_tree.index(id).unwrap();
    for (target, value) in [(&mut e, 0.25), (&mut other, 0.625)] {
        let NodeKind::Material(m) = &mut target.scene.shader_tree.nodes[idx].kind else {
            panic!()
        };
        m.roughness = value;
    }
    save_remote(&other);
    let original = fs::read(&path).unwrap();
    let before = e.scene.clone();
    let mark = e.history_mark();
    let (mut session, review) = Session::open(&e, Owners::new()).unwrap();
    for channel in Channel::ALL {
        assert_eq!(review.change(channel), Change::BothEdited, "{channel:?}");
    }
    let pending = session
        .prepare(
            review,
            &[
                (Geometry, Resolve(Layout)),
                (Uv, Resolve(Operandi)),
                (Weights, Resolve(Operandi)),
                (Morphs, Resolve(Layout)),
                (Materials, Resolve(Layout)),
            ],
        )
        .unwrap();
    let receipt = session.commit(&mut e, pending).unwrap();
    assert_eq!(e.steps_since(mark), 1);
    assert_eq!(receipt.sources.len(), Channel::ALL.len());
    assert!(receipt.deferred.is_empty());
    assert_eq!(fs::read(path).unwrap(), original);
    let mesh = &e.scene.items[1].mesh;
    assert_eq!(mesh.vertices, other.scene.items[1].mesh.vertices);
    assert_eq!(mesh.uv_maps, before.items[1].mesh.uv_maps);
    assert_eq!(mesh.attributes.point_weights["Arm"][&1], 0.625);
    assert_eq!(
        mesh.attributes.relative_morphs["Smile"][&2],
        DVec3::Z * 0.75
    );
    let NodeKind::Material(m) = &e.scene.shader_tree.nodes[idx].kind else {
        panic!()
    };
    assert_eq!(m.roughness, 0.625);
    assert_eq!(e.scene.items[0], before.items[0]);
    e.scene = crate::persistence::decode(&crate::persistence::encode(&e.scene).unwrap()).unwrap();
    let review = session.reconnect(&e).unwrap();
    assert!(
        Channel::ALL
            .into_iter()
            .all(|k| review.change(k) == Change::Clean)
    );
}
