//! End-to-end observation record tests. Each uses a new local pair.
use super::super::super::sync::Paired;
use super::*;
use serde_json::{Value, json};

mod author;

fn key(p: &Path) -> String {
    let name = p.to_str().unwrap();
    if cfg!(windows) {
        digest(name.to_ascii_lowercase().replace('\\', "/").as_bytes())
    } else {
        digest(name.as_bytes())
    }
}

fn save(path: &Path, value: &Value) {
    fs::write(path, serde_json::to_vec(value).unwrap()).unwrap();
}

fn load(path: &Path) -> Value {
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}

fn stored(path: &Path) -> String {
    digest(&fs::read(path).unwrap())
}

fn invitation(editor: &Editor) -> PathBuf {
    let link = Link::selected(&editor.scene).unwrap();
    let scene = link.shot.unwrap();
    let watch = identity::unique();
    let stem = scene.file_stem().unwrap().to_str().unwrap();
    let file = scene.with_file_name(format!("{stem}-watch-{watch}.lwobs"));
    save(
        &file,
        &json!({
            "version":1, "watch":watch, "target":"10000000",
            "object_key":key(&link.object), "shot_key":key(&scene),
            "object_sha":stored(&link.object), "shot_sha":stored(&scene)
        }),
    );
    file
}

fn start() -> (tempfile::TempDir, Editor, PathBuf) {
    let (dir, mut editor) = linked();
    let shot = dir.path().join("Shot.lws");
    fs::write(
        &shot,
        b"LWSC\n8\nLoadObjectLayer 1 10000000 Object.lwo\nCurrentFrame 0\n",
    )
    .unwrap();
    editor
        .lwo_link(
            "reconnect",
            &dir.path().join("Object.lwo"),
            Some(&shot),
            "geometry",
            false,
        )
        .unwrap();
    let file = invitation(&editor);
    (dir, editor, file)
}

fn checkpoint(editor: &Editor, file: &Path, delta: f64) -> (PathBuf, PathBuf) {
    let mut external = editor.clone();
    offset(&mut external, delta);
    let link = Link::selected(&external.scene).unwrap();
    let bytes = export(&external.scene, &link).unwrap().0;
    let old = fs::read(&link.object).unwrap();
    let changed = lw_object::merge(&old, &bytes, &["geometry".into()]).unwrap();
    let suffix = identity::unique();
    let stem = link.object.file_stem().unwrap().to_str().unwrap();
    let name = format!("{stem}-checkpoint-{suffix}.lwo");
    let obj = link.object.with_file_name(&name);
    let stem = link
        .shot
        .unwrap()
        .file_stem()
        .unwrap()
        .to_str()
        .unwrap()
        .to_owned();
    let shot = file.with_file_name(format!("{stem}-checkpoint-{suffix}.lws"));
    fs::write(&obj, changed).unwrap();
    fs::write(
        &shot,
        format!("LWSC\n8\nLoadObjectLayer 1 10000000 {name}\nCurrentFrame 17\n"),
    )
    .unwrap();
    save(
        &file.with_extension("lwnote"),
        &json!({
            "peer":load(&file.with_extension("lwack")), "events": 40650,
            "checkpoint":suffix, "object_sha":stored(&obj), "shot_sha":stored(&shot)
        }),
    );
    (obj, shot)
}

#[test]
fn saved_owner_follows_paired_checkpoint_reopen_and_a_second_fresh_observation() {
    let (dir, mut e, file) = start();
    request(&mut e, "ownOperandi", "geometry").unwrap();
    let mark = e.history_mark();
    let mut first = Paired::pair(&e, &file).unwrap();
    checkpoint(&e, &file, 0.25);
    let report = first.check(&e, &file).unwrap();
    assert!(report.contains("geometry conflict (Operandi owns"));
    assert!(first.apply(&mut e, &file, "", "geometry", false).is_err());
    first.apply(&mut e, &file, "", "geometry", true).unwrap();
    assert_eq!(e.steps_since(mark), 1);
    let report = request(&mut e, "owners", "").unwrap();
    assert!(report.contains("geometry — Operandi, revision 3"));
    assert!(report.contains("uv — Shared, revision 1"));
    first.stop().unwrap();
    let path = dir.path().join("Reopen.opscene");
    crate::persistence::save(&path, &e.scene).unwrap();
    e.scene = crate::persistence::load(&path).unwrap();
    let current = Link::selected(&e.scene).unwrap();
    e.lwo_link(
        "reconnect",
        &current.object,
        current.shot.as_deref(),
        "geometry",
        false,
    )
    .unwrap();
    assert_eq!(request(&mut e, "owners", "").unwrap(), report);
    let before = e.scene.clone();
    let file = invitation(&e);
    let mut second = Paired::pair(&e, &file).unwrap();
    checkpoint(&e, &file, 0.125);
    assert!(
        second
            .check(&e, &file)
            .unwrap()
            .contains("geometry conflict")
    );
    assert!(second.apply(&mut e, &file, "geometry", "", false).is_err());
    second.apply(&mut e, &file, "geometry", "", true).unwrap();
    assert_eq!(before.items[1].mesh, e.scene.items[1].mesh);
    assert!(
        request(&mut e, "owners", "")
            .unwrap()
            .contains("geometry — Operandi, revision 4")
    );
    second.rollback(&mut e).unwrap();
    assert_eq!(e.scene, before);
    assert_eq!(request(&mut e, "owners", "").unwrap(), report);
}

#[test]
fn paired_conflict_requires_explicit_sources_and_one_atomic_history_step() {
    let (dir, mut e, file) = start();
    let base = Link::selected(&e.scene).unwrap();
    let mut pair = Paired::pair(&e, &file).unwrap();
    assert!(pair.check(&e, &file).unwrap().contains("Waiting"));
    let (obj, shot) = checkpoint(&e, &file, 0.375);
    let inputs = [&base.object, base.shot.as_ref().unwrap(), &obj, &shot];
    let hashes = inputs.map(|p| stored(p));
    offset(&mut e, 0.125);
    move_uv(&mut e, 0.625);
    let before = e.scene.clone();
    let mark = e.history_mark();
    let message = pair.check(&e, &file).unwrap();
    assert!(
        message.contains("40650 callbacks")
            && message.contains("geometry conflict")
            && message.contains("uv from Operandi"),
        "{message}"
    );
    assert_eq!(pair.check(&e, &file).unwrap(), message);
    for (send, receive, resolve) in [
        ("uv", "geometry", false),
        ("geometry,uv", "geometry", true),
        ("uv,uv", "", false),
        ("uv", "", true),
        ("", "uv", false),
        ("", "", false),
        ("uv,topology", "geometry", true),
    ] {
        assert!(pair.apply(&mut e, &file, send, receive, resolve).is_err());
        assert_eq!(e.scene, before);
        assert_eq!(e.history_mark(), mark);
    }
    let report = pair.apply(&mut e, &file, "uv", "geometry", true).unwrap();
    assert!(report.contains("Received geometry. Sent uv."));
    assert!(!report.contains("-checkpoint-"));
    assert!(report.contains("Stop Sync"));
    assert_eq!(report.matches(".lwo").count(), 1);
    assert_eq!(report.matches(".lws").count(), 1);
    assert_eq!(e.steps_since(mark), 1);
    assert_eq!(
        e.scene.items[1].mesh.vertices[0].x - before.items[1].mesh.vertices[0].x,
        0.25
    );
    assert_eq!(e.scene.items[1].mesh.uv_maps, before.items[1].mesh.uv_maps);
    let accepted = Link::selected(&e.scene).unwrap();
    assert_eq!(accepted.revision, base.revision + 3);
    assert_eq!(accepted.targets, base.targets);
    assert_ne!(accepted.object, obj);
    let text = fs::read_to_string(accepted.shot.unwrap()).unwrap();
    assert!(text.contains("CurrentFrame 17") && text.contains("-op-"));
    assert!(pair.check(&e, &file).is_err());
    assert!(pair.apply(&mut e, &file, "uv", "geometry", true).is_err());
    let path = dir.path().join("Saved.opscene");
    crate::persistence::save(&path, &e.scene).unwrap();
    let reopened = crate::persistence::load(&path).unwrap();
    assert_eq!(reopened.items[1].mesh, e.scene.items[1].mesh);
    let after = e.scene.clone();
    pair.rollback(&mut e).unwrap();
    assert_eq!(e.scene, before);
    assert!(pair.rollback(&mut e).is_err());
    e.dispatch(Command::Redo).unwrap();
    assert_eq!(e.scene, after);
    assert_eq!(inputs.map(|p| stored(p)), hashes);
}

#[test]
fn material_reports_separate_export_notes_and_honor_terminal_punctuation() {
    let mut status = "Transforms, rig and animation stay in the shot.".to_owned();
    append_notes(
        &mut status,
        &[
            "Copper retained its original network.".into(),
            "  ".into(),
            "Surface settings rebuilt".into(),
        ],
    );
    assert_eq!(
        status,
        "Transforms, rig and animation stay in the shot. Copper retained its original network. Surface settings rebuilt."
    );
}

#[test]
fn failed_or_abandoned_claims_do_not_authorize_restarts_or_cross_link_notices() {
    let (_dir, e, file) = start();
    let (other_dir, other, other_file) = start();
    assert!(Paired::pair(&other, &file).is_err());
    let mut copied = load(&file);
    copied["watch"] = load(&other_file)["watch"].clone();
    let pristine = load(&other_file);
    save(&other_file, &copied);
    assert!(Paired::pair(&other, &other_file).is_err());
    save(&other_file, &pristine);
    let ack = file.with_extension("lwack");
    fs::create_dir(&ack).unwrap();
    assert!(Paired::pair(&e, &file).is_err());
    assert!(ack.is_dir());
    fs::remove_dir(&ack).unwrap();
    let mut pair = Paired::pair(&e, &file).unwrap();
    let mut other_pair = Paired::pair(&other, &other_file).unwrap();
    assert!(pair.check(&other, &file).is_err());
    assert!(pair.check(&e, &other_file).is_err());
    checkpoint(&e, &file, 0.125);
    fs::copy(
        file.with_extension("lwnote"),
        other_file.with_extension("lwnote"),
    )
    .unwrap();
    assert!(other_pair.check(&other, &other_file).is_err());
    drop(pair);
    assert!(Paired::pair(&e, &file).is_err());
    let new_file = invitation(&e);
    let mut new_pair = Paired::pair(&e, &new_file).unwrap();
    assert_ne!(
        load(&ack)["session"],
        load(&new_file.with_extension("lwack"))["session"]
    );
    fs::copy(
        file.with_extension("lwnote"),
        new_file.with_extension("lwnote"),
    )
    .unwrap();
    assert!(new_pair.check(&e, &new_file).is_err());
    new_pair.stop().unwrap();
    assert!(new_file.with_extension("lwstop").is_file());
    drop(other_dir);
    assert!(other_pair.stop().is_err());
}

#[test]
fn reminder_only_reads_the_paired_records_and_never_authorizes_transfer() {
    let (_dir, mut e, file) = start();
    let (_other_dir, other, wrong) = start();
    let mut pair = Paired::pair(&e, &file).unwrap();
    assert!(pair.notice_probe(&e, &wrong).is_none());
    assert!(pair.notice_probe(&other, &file).is_none());
    assert!(pair.notice_probe(&e, &file).unwrap()().unwrap().is_none());
    let (object, shot) = checkpoint(&e, &file, 0.125);
    let before = e.scene.clone();
    let mark = e.history_mark();
    let note = file.with_extension("lwnote");
    let ack = file.with_extension("lwack");
    let records = [&file, &ack, &note];
    let hashes = records.map(|p| stored(p));
    let bytes = fs::read(&object).unwrap();
    fs::remove_file(&object).unwrap();
    let probe = pair.notice_probe(&e, &file).unwrap();
    let announced = std::thread::spawn(probe).join().unwrap().unwrap().unwrap();
    assert_eq!(announced.events(), 40_650);
    assert!(pair.apply(&mut e, &file, "", "geometry", false).is_err());
    assert!(pair.check_notice(&e, &file, Some(&announced)).is_err());
    assert!(pair.apply(&mut e, &file, "", "geometry", false).is_err());
    assert_eq!(records.map(|p| stored(p)), hashes);
    assert_eq!(e.scene, before);
    assert_eq!(e.history_mark(), mark);
    fs::write(&object, bytes).unwrap();
    assert!(shot.is_file());
    assert!(pair.check_notice(&e, &file, Some(&announced)).is_ok());
    assert!(pair.notice_probe(&e, &file).is_none());
}

#[test]
fn replacing_announced_records_or_cancelling_invalidates_the_reminder() {
    let (_dir, mut e, file) = start();
    let mut pair = Paired::pair(&e, &file).unwrap();
    checkpoint(&e, &file, 0.125);
    let announced = pair.notice_probe(&e, &file).unwrap()().unwrap().unwrap();
    for path in [
        file.clone(),
        file.with_extension("lwack"),
        file.with_extension("lwnote"),
    ] {
        let bytes = fs::read(&path).unwrap();
        fs::write(&path, b"bad").unwrap();
        assert!(pair.notice_probe(&e, &file).unwrap()().is_err());
        assert!(pair.check_notice(&e, &file, Some(&announced)).is_err());
        fs::write(&path, bytes).unwrap();
    }
    let note = file.with_extension("lwnote");
    fs::remove_file(&note).unwrap();
    assert!(pair.notice_probe(&e, &file).unwrap()().unwrap().is_none());
    assert!(pair.check_notice(&e, &file, Some(&announced)).is_err());
    checkpoint(&e, &file, 0.5);
    let replacement = pair.notice_probe(&e, &file).unwrap()().unwrap().unwrap();
    assert_eq!(announced.events(), replacement.events());
    assert!(announced != replacement);
    assert!(pair.check_notice(&e, &file, Some(&announced)).is_err());
    assert!(pair.apply(&mut e, &file, "", "geometry", false).is_err());
    let queued = pair.notice_probe(&e, &file).unwrap();
    fs::write(file.with_extension("lwstop"), b"stop").unwrap();
    assert!(queued().is_err());
    assert!(pair.check_notice(&e, &file, Some(&replacement)).is_err());
}

#[test]
fn stale_bad_or_changed_notices_cannot_reuse_a_review() {
    let (_dir, mut e, file) = start();
    let mut pair = Paired::pair(&e, &file).unwrap();
    checkpoint(&e, &file, 0.5);
    let note = file.with_extension("lwnote");
    let valid = load(&note);
    let before = e.scene.clone();
    for (field, value) in [
        ("events", json!(0)),
        ("object_sha", json!("f".repeat(63))),
        ("shot_sha", json!("A".repeat(64))),
        ("events", json!(100_001)),
        ("checkpoint", json!("../not-local")),
        ("command", json!("invalid")),
        ("revision", json!(0)),
        ("watch", json!(identity::unique())),
        ("session", json!(identity::unique())),
        ("link", json!(identity::unique())),
    ] {
        let mut bad = valid.clone();
        if bad["peer"].get(field).is_some() {
            bad["peer"][field] = value;
        } else {
            bad[field] = value;
        }
        save(&note, &bad);
        assert!(pair.notice_probe(&e, &file).unwrap()().is_err(), "{field}");
        assert!(pair.check(&e, &file).is_err(), "{field}");
        assert!(pair.apply(&mut e, &file, "", "geometry", false).is_err());
    }
    fs::write(&note, [b' '; 4097]).unwrap();
    assert!(pair.notice_probe(&e, &file).unwrap()().is_err());
    assert!(pair.check(&e, &file).is_err());
    save(&note, &valid);
    pair.check(&e, &file).unwrap();
    let mut changed = valid.clone();
    changed["events"] = json!(40649);
    save(&note, &changed);
    assert!(pair.apply(&mut e, &file, "", "geometry", false).is_err());
    assert!(pair.check(&e, &file).is_err());
    save(&note, &valid);
    assert!(pair.apply(&mut e, &file, "", "geometry", false).is_err());
    pair.check(&e, &file).unwrap();
    fs::write(file.with_extension("lwstop"), b"stop").unwrap();
    assert!(pair.apply(&mut e, &file, "", "geometry", false).is_err());
    assert_eq!(e.scene, before);
}

#[test]
fn source_and_checkpoint_bytes_remain_guarded_through_local_commit() {
    let (_dir, mut e, file) = start();
    let base = Link::selected(&e.scene).unwrap();
    let mut pair = Paired::pair(&e, &file).unwrap();
    let (obj, shot) = checkpoint(&e, &file, 0.25);
    let before = e.scene.clone();
    let mark = e.history_mark();
    for path in [
        file.clone(),
        file.with_extension("lwack"),
        base.object,
        base.shot.unwrap(),
        obj.clone(),
        shot.clone(),
    ] {
        pair.check(&e, &file).unwrap();
        let bytes = fs::read(&path).unwrap();
        fs::write(&path, b"interrupted").unwrap();
        assert!(pair.apply(&mut e, &file, "", "geometry", false).is_err());
        assert_eq!(e.scene, before);
        assert_eq!(e.history_mark(), mark);
        fs::write(&path, bytes).unwrap();
    }
    pair.check(&e, &file).unwrap();
    offset(&mut e, 0.0625);
    assert!(pair.apply(&mut e, &file, "", "geometry", false).is_err());
    let msg = pair.check(&e, &file).unwrap();
    assert!(msg.contains("geometry conflict"));
    pair.apply(&mut e, &file, "", "geometry", true).unwrap();
    let accepted = Link::selected(&e.scene).unwrap();
    assert_eq!(accepted.object, obj);
    assert_eq!(accepted.shot.unwrap(), shot);
    assert_eq!(e.steps_since(mark), 1);
}

#[test]
fn no_op_and_cancellation_keep_original_link_and_all_files() {
    let (_dir, mut e, file) = start();
    let mut pair = Paired::pair(&e, &file).unwrap();
    let before = e.scene.clone();
    let (obj, shot) = checkpoint(&e, &file, 0.0);
    assert!(
        pair.check(&e, &file)
            .unwrap()
            .contains("No channel changes")
    );
    assert!(pair.apply(&mut e, &file, "", "geometry", false).is_err());
    pair.stop().unwrap();
    assert!(file.with_extension("lwstop").is_file());
    assert_eq!(e.scene, before);
    assert!(obj.exists() && shot.exists());
}
