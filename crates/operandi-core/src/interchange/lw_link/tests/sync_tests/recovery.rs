//! No system-wide configuration or Layout process. Each test owns an
//! isolated generated scene and original file pair.
use super::*;

fn shot() -> (tempfile::TempDir, Editor, Link) {
    let (dir, mut e) = linked();
    let object = Link::selected(&e.scene).unwrap().object;
    let path = dir.path().join("Shot.lws");
    let data = "LWSC\n8\nLoadObjectLayer 1 10000000 Object.lwo\nAddBone 40000000\nLoadObjectLayer 1 10000001 Object.lwo\nLoadObjectLayer 1 10000002 unlinked.lwo\n";
    fs::write(&path, data).unwrap();
    e.lwo_link("reconnect", &object, Some(&path), "geometry", false)
        .unwrap();
    let link = Link::selected(&e.scene).unwrap();
    (dir, e, link)
}

#[test]
fn shot_collision_keeps_original_pair_and_native_history_then_retry_uses_fresh_names() {
    let (dir, mut e, original) = shot();
    offset(&mut e, 0.125);
    let path = original.shot.as_ref().unwrap();
    let saved = fs::read(&original.object).unwrap();
    let scene = fs::read_to_string(path).unwrap();
    let before = e.scene.clone();
    let mark = e.history_mark();
    let (mut session, review) = Session::open(&e, Owners::new()).unwrap();
    let pending = session.prepare(review, &[(Geometry, Transfer)]).unwrap();
    let (object, shot) = pending.destinations();
    let orphan = object.to_owned();
    let collision = shot.unwrap().to_owned();
    assert!(!orphan.exists() && !collision.exists());
    fs::write(&collision, b"Reserved by a different writer").unwrap();
    let error = session.commit(&mut e, pending).unwrap_err();
    assert!(error.contains("Cannot publish"), "{error}");
    assert_eq!(e.scene, before);
    assert_eq!(e.history_mark(), mark);
    assert_eq!(session.revision(), original.revision);
    assert!(session.needs_review());
    assert_eq!(fs::read(&original.object).unwrap(), saved);
    assert_eq!(fs::read_to_string(path).unwrap(), scene);
    assert_eq!(
        fs::read(&collision).unwrap(),
        b"Reserved by a different writer"
    );
    let abandoned = fs::read(&orphan).unwrap();
    assert_ne!(abandoned, saved);
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 4);
    // A restart trusts only the saved link. No directory scan promotes
    // the abandoned object or the unrelated file with the same suffix.
    e.scene = crate::persistence::decode(&crate::persistence::encode(&e.scene).unwrap()).unwrap();
    let (mut next, review) = Session::open(&e, Owners::new()).unwrap();
    assert_eq!(review.change(Geometry), Change::Edited(Operandi));
    let pending = next.prepare(review, &[(Geometry, Transfer)]).unwrap();
    assert_ne!(pending.destinations().0, orphan);
    next.commit(&mut e, pending).unwrap();
    let current = Link::selected(&e.scene).unwrap();
    assert_eq!(fs::read(&current.object).unwrap(), abandoned);
    let expected = scene.replace(
        "Object.lwo",
        &current.object.to_str().unwrap().replace('\\', "/"),
    );
    assert_eq!(fs::read_to_string(current.shot.unwrap()).unwrap(), expected);
    assert_eq!(fs::read(&orphan).unwrap(), abandoned);
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 6);
}

#[test]
fn shot_only_edits_invalidate_preparation_even_if_both_mesh_fingerprints_match() {
    let (dir, mut e, original) = shot();
    offset(&mut e, 0.375);
    let path = original.shot.as_ref().unwrap();
    let scene = fs::read_to_string(path).unwrap();
    let before = e.scene.clone();
    let (mut session, review) = Session::open(&e, Owners::new()).unwrap();
    let pending = session.prepare(review, &[(Geometry, Transfer)]).unwrap();
    fs::write(path, format!("{scene}CurrentFrame 6\n")).unwrap();
    assert!(session.commit(&mut e, pending).is_err());
    assert_eq!(e.scene, before);
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 2);
    let review = session.review(&e).unwrap();
    fs::write(path, scene.replace("10000001", "10000009")).unwrap();
    assert!(session.prepare(review, &[(Geometry, Transfer)]).is_err());
    assert!(session.review(&e).is_err());
    assert!(session.reconnect(&e).is_err());
    assert_eq!(e.scene, before);
}

#[test]
fn reopened_document_expires_preparation_and_preserves_independent_pending_edits() {
    let (_dir, mut e) = linked();
    let mut other = e.clone();
    offset(&mut other, 0.25);
    save_remote(&other);
    move_uv(&mut e, 0.625);
    let saved = crate::persistence::encode(&e.scene).unwrap();
    let (mut session, review) =
        Session::open(&e, [(Geometry, Layout), (Uv, Operandi)].into()).unwrap();
    let pending = session.prepare(review, &[(Geometry, Transfer)]).unwrap();
    let previous = e.scene.clone();
    e.scene = crate::persistence::decode(&saved).unwrap();
    assert_eq!(e.scene, previous);
    assert!(session.commit(&mut e, pending).is_err());
    let review = session.reconnect(&e).unwrap();
    assert_eq!(review.change(Geometry), Change::Edited(Layout));
    assert_eq!(review.change(Uv), Change::Edited(Operandi));
    let pending = session.prepare(review, &[(Geometry, Transfer)]).unwrap();
    session.commit(&mut e, pending).unwrap();
    e.scene = crate::persistence::decode(&crate::persistence::encode(&e.scene).unwrap()).unwrap();
    let (_, review) = Session::open(&e, Owners::new()).unwrap();
    assert_eq!(review.change(Geometry), Change::Clean);
    assert_eq!(review.change(Uv), Change::Edited(Operandi));
}

#[test]
fn missing_target_recovery_requires_a_verified_manual_relink() {
    let (dir, mut e) = linked();
    offset(&mut e, 0.375);
    let original = Link::selected(&e.scene).unwrap();
    let (mut session, review) = Session::open(&e, Owners::new()).unwrap();
    let pending = session.prepare(review, &[(Geometry, Transfer)]).unwrap();
    let moved = dir.path().join("Relocated.lwo");
    fs::rename(&original.object, &moved).unwrap();
    assert!(session.commit(&mut e, pending).is_err());
    assert!(session.reconnect(&e).is_err());
    assert!(session.scope().is_none());
    let wrong = dir.path().join("Different.lwo");
    fs::write(&wrong, export(&e.scene, &original).unwrap().0).unwrap();
    assert!(
        e.lwo_link("reconnect", &wrong, None, "geometry", false)
            .is_err()
    );
    e.lwo_link("reconnect", &moved, None, "geometry", false)
        .unwrap();
    let review = session.reconnect(&e).unwrap();
    assert_eq!(review.change(Geometry), Change::Edited(Operandi));
    let pending = session.prepare(review, &[(Geometry, Transfer)]).unwrap();
    session.commit(&mut e, pending).unwrap();
    assert!(moved.is_file() && !original.object.exists());
}

#[test]
fn manual_receives_cannot_change_unlinked_instances_even_with_an_override() {
    let (dir, mut e) = linked();
    let mut other = e.clone();
    offset(&mut other, 0.125);
    move_uv(&mut other, 0.75);
    save_remote(&other);
    let file = Link::selected(&e.scene).unwrap().object;
    let bytes = fs::read(&file).unwrap();
    e.scene.items[0].instance_of = Some(e.scene.items[1].id);
    e.scene.items[0].mesh = e.scene.items[1].mesh.clone();
    let mark = e.history_mark();
    for locked in [false, true] {
        if locked {
            e.scene.items[0].common.assembly.lock = crate::item_common::Choice::Yes;
        }
        let outcomes = [false, true].map(|replace| {
            let mut attempt = e.clone();
            let result = attempt.lwo_link("receive", Path::new(""), None, "geometry,uv", replace);
            (
                result,
                attempt.scene.items[0].mesh != e.scene.items[0].mesh,
                attempt.scene != e.scene,
                attempt.history_mark() != mark,
            )
        });
        assert!(
            outcomes
                .iter()
                .all(|(result, propagated, changed, recorded)| {
                    matches!(result, Err(message) if message.contains("unlinked mesh instance"))
                        && !propagated
                        && !changed
                        && !recorded
                }),
            "locked={locked}, (result, instance changed, scene changed, recorded) for ordinary and override: {outcomes:?}"
        );
    }
    assert_eq!(fs::read(&file).unwrap(), bytes);
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    // The same transfer is valid once the other mesh is independent.
    e.scene.items[0].instance_of = None;
    let unrelated = e.scene.items[0].clone();
    request(&mut e, "receive", "geometry,uv").unwrap();
    assert_eq!(e.scene.items[0], unrelated);
    // Receiving UVs selects the imported map when none was active.
    let mut expected = other.scene.items[1].mesh.clone();
    expected.attributes.current_uv_map = Some("UVMap".into());
    assert_eq!(e.scene.items[1].mesh, expected);
    assert_eq!(e.steps_since(mark), 1);
}

#[test]
fn unlinked_instance_and_open_gesture_block_receives_without_changing_either_mesh() {
    let (_dir, mut e) = linked();
    let mut other = e.clone();
    offset(&mut other, 0.125);
    save_remote(&other);
    let (mut session, review) = Session::open(&e, Owners::new()).unwrap();
    let pending = session.prepare(review, &[(Geometry, Transfer)]).unwrap();
    e.dispatch(Command::BeginSelection).unwrap();
    assert!(session.commit(&mut e, pending).is_err());
    assert!(session.review(&e).is_err());
    e.dispatch(Command::EndSelection { cancel: true }).unwrap();
    e.scene.items[0].instance_of = Some(e.scene.items[1].id);
    e.scene.items[0].mesh = e.scene.items[1].mesh.clone();
    let before = e.scene.clone();
    let review = session.review(&e).unwrap();
    assert!(session.prepare(review, &[(Geometry, Transfer)]).is_err());
    assert_eq!(e.scene, before);
}

#[test]
fn bad_baseline_missing_owner_duplicate_and_topology_never_offer_resolution() {
    let (_dir, mut e) = linked();
    let original = Link::selected(&e.scene).unwrap();
    let valid = e.scene.clone();
    let rejected = |editor: &Editor| assert!(Session::open(editor, Owners::new()).is_err());
    let mut invalid = original.clone();
    invalid.local.remove("weights");
    invalid.save(&mut e.scene).unwrap();
    rejected(&e);
    let mut invalid = original.clone();
    invalid.remote.insert("uv".into(), "not a digest".into());
    invalid.save(&mut e.scene).unwrap();
    rejected(&e);
    e.scene = valid.clone();
    e.scene.select_item(None);
    rejected(&e);
    e.scene = valid.clone();
    e.dispatch(Command::DuplicateItem).unwrap();
    rejected(&e);
    e.scene = valid.clone();
    e.scene.items[1].mesh.faces.swap(0, 1);
    rejected(&e);
    save_remote(&e);
    e.scene = valid;
    rejected(&e);
}

#[test]
fn rollback_is_scoped_to_the_exact_transfer_and_keeps_published_files() {
    let (_dir, mut e, original) = shot();
    let mut other = e.clone();
    move_uv(&mut other, 0.5);
    save_remote(&other);
    offset(&mut e, 0.25);
    let before = e.scene.clone();
    let (mut session, review) = Session::open(&e, Owners::new()).unwrap();
    let pending = session
        .prepare(review, &[(Geometry, Transfer), (Uv, Transfer)])
        .unwrap();
    let receipt = session.commit(&mut e, pending).unwrap();
    let current = Link::selected(&e.scene).unwrap();
    let shot = current.shot.as_ref().unwrap();
    let copy = fs::read(shot).unwrap();
    let after = e.scene.clone();
    let mut wrong_id = receipt.clone();
    wrong_id.id.push('0');
    assert!(session.rollback(&mut e, &wrong_id).is_err());
    assert_eq!(e.scene, after);
    // An acknowledgement can be lost after publication. Disconnect
    // invalidates all decisions, but this exact undo step is still safe.
    session.disconnect();
    session.rollback(&mut e, &receipt).unwrap();
    assert_eq!(e.scene, before);
    assert_eq!(session.revision(), original.revision);
    assert!(session.scope().is_none());
    assert!(session.rollback(&mut e, &receipt).is_err());
    assert_eq!(fs::read(shot).unwrap(), copy);
    assert!(current.object.is_file() && original.object.is_file());
    let review = session.reconnect(&e).unwrap();
    assert_eq!(review.change(Geometry), Change::Edited(Operandi));
    assert_eq!(review.change(Uv), Change::Edited(Layout));
    e.dispatch(Command::Redo).unwrap();
    assert_eq!(e.scene, after);
    assert!(session.rollback(&mut e, &receipt).is_err());
}

#[test]
fn rollback_cannot_consume_a_later_gesture_or_an_unrecorded_edit() {
    let (_dir, mut e) = linked();
    offset(&mut e, 0.25);
    let (mut session, review) = Session::open(&e, Owners::new()).unwrap();
    let pending = session.prepare(review, &[(Geometry, Transfer)]).unwrap();
    let receipt = session.commit(&mut e, pending).unwrap();
    let mut edited = e.clone();
    move_uv(&mut edited, 0.75);
    let changed = edited.scene.clone();
    assert!(session.rollback(&mut edited, &receipt).is_err());
    assert_eq!(edited.scene, changed);
    e.dispatch(Command::NewMesh).unwrap();
    let newer = e.scene.clone();
    let mark = e.history_mark();
    assert!(session.rollback(&mut e, &receipt).is_err());
    assert_eq!(e.scene, newer);
    assert_eq!(e.history_mark(), mark);
}

#[test]
fn rollback_follows_command_metadata_only_on_the_exact_history_transition() {
    let (dir, mut e) = linked();
    offset(&mut e, 0.125);
    let (mut session, review) = Session::open(&e, Owners::new()).unwrap();
    let before = e.scene.clone();
    let pending = session.prepare(review, &[(Geometry, Transfer)]).unwrap();
    let receipt = session.commit(&mut e, pending).unwrap();
    let after = e.scene.clone();
    let mark = e.history_mark();
    // Operandi::attach_to_step appends a command record after the command
    // returns, making a new allocation even if only a weak reference exists.
    let old = std::sync::Arc::downgrade(e.history.undo.last().unwrap());
    let _ = std::sync::Arc::make_mut(e.history.undo.last_mut().unwrap());
    assert!(old.upgrade().is_none());
    let mut newer = e.clone();
    newer.record("LWO Link sync".into(), before.clone());
    assert_eq!(newer.scene, after);
    assert_ne!(newer.history_mark(), mark);
    assert!(session.rollback(&mut newer, &receipt).is_err());
    assert_eq!(newer.scene, after);
    let mut detached = e.clone();
    detached.history = Default::default();
    detached.history.history_mark = mark - 1;
    let mut unrelated = before.clone();
    unrelated.items[1].name = "Different history".into();
    detached.record("LWO Link sync".into(), unrelated);
    assert_eq!(detached.history_mark(), mark);
    assert_eq!(detached.scene, after);
    assert!(session.rollback(&mut detached, &receipt).is_err());
    let mut replaced = e.clone();
    let p = dir.path().join("Reloaded.opscene");
    crate::persistence::save(&p, &after).unwrap();
    replaced.scene = crate::persistence::load(&p).unwrap();
    assert_ne!(replaced.scene.items.stamp(), after.items.stamp());
    assert!(session.rollback(&mut replaced, &receipt).is_err());
    e.dispatch(Command::Undo).unwrap();
    assert_eq!(e.scene, before);
    assert!(session.rollback(&mut e, &receipt).is_err());
    e.dispatch(Command::Redo).unwrap();
    assert_eq!(e.scene, after);
    session.rollback(&mut e, &receipt).unwrap();
    assert_eq!(e.scene, before);
}

#[test]
fn manual_checkpoint_adoption_invalidates_old_decisions_and_retains_both_differences() {
    let (dir, mut e, original) = shot();
    let mut other = e.clone();
    offset(&mut other, 0.125);
    let raw = export(&other.scene, &original).unwrap().0;
    let object = dir
        .path()
        .join("Object-checkpoint-0123456789abcdef0123456789abcdef.lwo");
    let shot = dir
        .path()
        .join("Shot-checkpoint-0123456789abcdef0123456789abcdef.lws");
    let source = fs::read_to_string(original.shot.as_ref().unwrap()).unwrap();
    let copy = source.replace("Object.lwo", object.file_name().unwrap().to_str().unwrap());
    fs::write(&object, &raw).unwrap();
    fs::write(&shot, &copy).unwrap();
    move_uv(&mut e, 0.25);
    let (mut session, review) = Session::open(&e, Owners::new()).unwrap();
    let pending = session.prepare(review, &[(Uv, Transfer)]).unwrap();
    e.lwo_link("checkpoint", &object, Some(&shot), "geometry", false)
        .unwrap();
    assert!(session.commit(&mut e, pending).is_err());
    let review = session.reconnect(&e).unwrap();
    assert_eq!(review.change(Geometry), Change::Edited(Layout));
    assert_eq!(review.change(Uv), Change::Edited(Operandi));
    let pending = session
        .prepare(review, &[(Geometry, Transfer), (Uv, Transfer)])
        .unwrap();
    session.commit(&mut e, pending).unwrap();
    assert_eq!(fs::read(object).unwrap(), raw);
    assert_eq!(fs::read_to_string(shot).unwrap(), copy);
    assert_eq!(fs::read_to_string(original.shot.unwrap()).unwrap(), source);
    assert_eq!(
        e.scene.items[1].mesh.vertices,
        other.scene.items[1].mesh.vertices
    );
}

#[test]
fn revision_exhaustion_rolls_back_the_first_half_of_a_bidirectional_change() {
    let (dir, mut e) = linked();
    let mut original = Link::selected(&e.scene).unwrap();
    original.revision = u64::MAX - 1;
    original.save(&mut e.scene).unwrap();
    let mut other = e.clone();
    offset(&mut other, 0.25);
    save_remote(&other);
    move_uv(&mut e, 0.75);
    let before = e.scene.clone();
    let mark = e.history_mark();
    let (mut session, review) = Session::open(&e, Owners::new()).unwrap();
    assert!(
        session
            .prepare(review, &[(Geometry, Transfer), (Uv, Transfer)])
            .is_err()
    );
    assert_eq!(e.scene, before);
    assert_eq!(e.history_mark(), mark);
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
}
