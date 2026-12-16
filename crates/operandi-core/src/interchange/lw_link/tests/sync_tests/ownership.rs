//! Persisted owners and counters on the original selected link.
use super::*;
use serde_json::{Value, json};

fn metadata(e: &Editor) -> Value {
    serde_json::to_value(Link::selected(&e.scene).unwrap()).unwrap()
}

fn state(e: &Editor, key: &str, owner: &str, revision: u64) {
    assert_eq!(
        metadata(e)["channel_state"][key],
        json!({"owner":owner,"revision":revision})
    );
}

#[test]
fn legacy_report_is_read_only_and_first_owner_edit_survives_reopen_undo_and_redo() {
    let (dir, mut e) = linked();
    let mut old = Link::selected(&e.scene).unwrap();
    old.revision = 7;
    old.save(&mut e.scene).unwrap();
    let original = crate::persistence::encode(&e.scene).unwrap();
    let mark = e.history_mark();
    assert!(metadata(&e).get("channel_state").is_none());
    let report = request(&mut e, "owners", "").unwrap();
    for key in CHANNELS {
        assert!(report.contains(&format!("{key} — Shared, revision 7")));
    }
    request(&mut e, "shareOwnership", "uv").unwrap();
    for key in ["", "  ", "uv,", "geometry,unknown", "transforms"] {
        assert!(request(&mut e, "ownOperandi", key).is_err());
    }
    for (path, shot, replace) in [
        (old.object.as_path(), None, false),
        (Path::new(""), Some(old.object.as_path()), false),
        (Path::new(""), None, true),
    ] {
        assert!(
            e.lwo_link("ownOperandi", path, shot, "geometry", replace)
                .is_err()
        );
    }
    assert_eq!(e.history_mark(), mark);
    assert_eq!(original, crate::persistence::encode(&e.scene).unwrap());
    let before = e.scene.clone();
    let object = fs::read(&old.object).unwrap();
    request(&mut e, "ownLayout", "uv, geometry,uv").unwrap();
    request(&mut e, "ownLayout", "geometry").unwrap();
    assert_eq!(e.steps_since(mark), 1);
    assert_eq!(metadata(&e)["revision"], 8);
    for key in ["uv", "geometry"] {
        state(&e, key, "layout", 8);
    }
    for key in ["weights", "materials", "morphs"] {
        state(&e, key, "shared", 7);
    }
    assert_eq!(e.scene.items[0], before.items[0]);
    let path = dir.path().join("Owner.opscene");
    crate::persistence::save(&path, &e.scene).unwrap();
    let after = crate::persistence::load(&path).unwrap();
    assert_eq!(after, e.scene);
    e.dispatch(Command::Undo).unwrap();
    assert_eq!(e.scene, before);
    assert_eq!(original, crate::persistence::encode(&e.scene).unwrap());
    e.dispatch(Command::Redo).unwrap();
    assert_eq!(e.scene, after);
    request(&mut e, "ownOperandi", "weights, morphs, materials").unwrap();
    request(&mut e, "shareOwnership", "uv,materials").unwrap();
    state(&e, "geometry", "layout", 8);
    state(&e, "uv", "shared", 9);
    state(&e, "materials", "shared", 9);
    state(&e, "morphs", "operandi", 8);
    state(&e, "weights", "operandi", 8);
    assert_eq!(fs::read(&old.object).unwrap(), object);
}

#[test]
fn ordinary_transfers_reject_non_owner_edits_on_either_side_and_explicit_choices_keep_policy() {
    let (dir, mut e) = linked();
    request(&mut e, "ownLayout", "geometry").unwrap();
    request(&mut e, "ownOperandi", "uv").unwrap();
    let mut other = e.clone();
    move_uv(&mut other, 0.75);
    save_remote(&other);
    offset(&mut e, 0.25);
    let original = Link::selected(&e.scene).unwrap();
    let bytes = fs::read(&original.object).unwrap();
    let before = e.scene.clone();
    let mark = e.history_mark();
    let report = status(&mut e);
    assert!(report.contains("geometry (conflict, Layout owns"));
    assert!(report.contains("uv (conflict, Operandi owns"));
    for action in ["send", "receive"] {
        for keys in ["geometry", "uv", "geometry,uv"] {
            let message = request(&mut e, action, keys).unwrap_err();
            assert!(message.contains("conflict"), "{message}");
        }
    }
    assert_eq!(e.scene, before);
    assert_eq!(mark, e.history_mark());
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    e.lwo_link("receive", Path::new(""), None, "uv", true)
        .unwrap();
    state(&e, "uv", "operandi", 3);
    state(&e, "geometry", "layout", 2);
    e.lwo_link("send", Path::new(""), None, "geometry", true)
        .unwrap();
    state(&e, "geometry", "layout", 3);
    state(&e, "uv", "operandi", 3);
    assert_eq!(e.steps_since(mark), 2);
    assert_eq!(fs::read(&original.object).unwrap(), bytes);
    assert!(status(&mut e).contains("up to date"));
    let saved = e.scene.clone();
    request(&mut e, "send", "geometry").unwrap();
    assert_eq!(e.scene, saved);
    move_uv(&mut e, 0.375);
    request(&mut e, "send", "uv").unwrap();
    state(&e, "uv", "operandi", 4);
    state(&e, "geometry", "layout", 3);
    state(&e, "materials", "shared", 1);
}

#[test]
fn saved_owner_cannot_be_overridden_by_a_session_and_editing_it_expires_prepared_work() {
    let (_dir, mut e) = linked();
    offset(&mut e, 0.5);
    let (mut session, review) = Session::open(&e, Owners::new()).unwrap();
    let prepared = session.prepare(review, &[(Geometry, Transfer)]).unwrap();
    request(&mut e, "ownLayout", "geometry").unwrap();
    let before = e.scene.clone();
    assert!(session.commit(&mut e, prepared).is_err());
    assert_eq!(e.scene, before);
    let review = session.reconnect(&e).unwrap();
    assert_eq!(session.owner(Geometry), Some(Layout));
    assert_eq!(review.change(Geometry), Change::EditedByNonOwner(Operandi));
    let (mut session, review) = Session::open(&e, [(Geometry, Operandi)].into()).unwrap();
    session.set_owner(Geometry, None);
    assert_eq!(session.owner(Geometry), Some(Layout));
    assert!(session.prepare(review, &[(Geometry, Transfer)]).is_err());
    let review = session.review(&e).unwrap();
    let prepared = session
        .prepare(review, &[(Geometry, Resolve(Layout))])
        .unwrap();
    let receipt = session.commit(&mut e, prepared).unwrap();
    state(&e, "geometry", "layout", 3);
    assert_eq!(session.review(&e).unwrap().change(Geometry), Change::Clean);
    session.rollback(&mut e, &receipt).unwrap();
    assert_eq!(e.scene, before);
    state(&e, "geometry", "layout", 2);
    request(&mut e, "shareOwnership", "geometry").unwrap();
    let (session, review) = Session::open(&e, Owners::new()).unwrap();
    assert_eq!(session.owner(Geometry), None);
    assert_eq!(review.change(Geometry), Change::Edited(Operandi));
}

#[test]
fn bad_metadata_duplicate_or_exhausted_link_cannot_claim_ownership() {
    let (_dir, mut e) = linked();
    request(&mut e, "ownLayout", "geometry").unwrap();
    let valid = metadata(&e);
    let mut missing = valid.clone();
    missing["channel_state"]
        .as_object_mut()
        .unwrap()
        .remove("uv");
    let mut invalid = vec![missing];
    for (key, value) in [
        ("revision", json!(0)),
        ("revision", json!(3)),
        ("owner", json!("other")),
        ("arb", json!(true)),
    ] {
        let mut bad = valid.clone();
        bad["channel_state"]["geometry"][key] = value;
        invalid.push(bad);
    }
    for value in [json!({}), Value::Null] {
        let mut bad = valid.clone();
        bad["channel_state"] = value;
        invalid.push(bad);
    }
    let good = e.scene.clone();
    for bad in invalid {
        let tags = &mut e.scene.items[1].common.extras.tags;
        crate::item_extras::set_tag(tags, "LWO.LINK.v1", &bad.to_string()).unwrap();
        let before = e.scene.clone();
        assert!(request(&mut e, "owners", "").is_err());
        assert!(request(&mut e, "shareOwnership", "geometry").is_err());
        assert!(request(&mut e, "send", "geometry").is_err());
        assert_eq!(e.scene, before);
    }
    e.scene = good.clone();
    e.dispatch(Command::DuplicateItem).unwrap();
    assert!(request(&mut e, "ownOperandi", "geometry").is_err());
    e.scene = good;
    let mut exhausted = Link::selected(&e.scene).unwrap();
    exhausted.revision = u64::MAX;
    exhausted.save(&mut e.scene).unwrap();
    let before = e.scene.clone();
    assert!(request(&mut e, "ownOperandi", "geometry").is_err());
    assert_eq!(e.scene, before);
}
