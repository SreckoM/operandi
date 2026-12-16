use super::*;

fn use_checkpoint(editor: &mut Editor, pair: &Pair) -> operandi_core::Result<String> {
    editor.lwo_link(
        "checkpoint",
        &pair.object,
        Some(&pair.shot),
        CHANNELS,
        false,
    )
}

fn unchanged(editor: &Editor, scene: &Scene, mark: u64, dir: &Path, files: usize) {
    assert_eq!(&editor.scene, scene);
    assert_eq!(editor.history_mark(), mark);
    assert_eq!(file_count(dir), files);
}

fn missing_files_and_mismatched_checkpoint(
    dir: &Path,
    editor: &mut Editor,
    old: &Pair,
    expected: &Scene,
) {
    let before = editor.scene.clone();
    let mark = editor.history_mark();
    let files = file_count(dir);
    for missing in [&old.object, &old.shot] {
        let held = dir
            .join("held")
            .with_extension(missing.extension().unwrap());
        fs::rename(missing, &held).unwrap();
        for action in ["send", "receive"] {
            let err = editor
                .lwo_link(action, Path::new(""), None, "geometry", false)
                .unwrap_err();
            assert!(err.contains("Missing linked file"), "{err}");
            unchanged(editor, &before, mark, dir, files);
        }
        fs::rename(held, missing).unwrap();
    }

    let bad = old.checkpoint(99);
    fixture::export(expected, &bad.object);
    fixture::write(
        &bad.shot,
        bad.shot_text(false)
            .replace("10000002", "10000009")
            .as_bytes(),
    );
    let files = file_count(dir);
    let err = use_checkpoint(editor, &bad).unwrap_err();
    assert!(err.contains("item IDs"), "{err}");
    unchanged(editor, &before, mark, dir, files);
    check_clean(editor);
}

fn resolution() -> [(Channel, Choice); 2] {
    [
        (Channel::Geometry, Choice::Resolve(Side::Layout)),
        (Channel::Uv, Choice::Transfer),
    ]
}

fn check_commit_refusal(dir: &Path, editor: &mut Editor, session: &mut Session, old: &Pair) {
    let review = session.review(editor).unwrap();
    let choices = resolution();
    let prepared = session.prepare(review, &choices).unwrap();
    let object = prepared.destinations().0.to_owned();
    let shot = prepared.destinations().1.unwrap().to_owned();
    let before = editor.scene.clone();
    let mark = editor.history_mark();
    let files = file_count(dir);

    // The alternate bytes preserve all parsed references but invalidate the approved disk digest.
    let shot_bytes = fs::read(&old.shot).unwrap();
    fs::write(&old.shot, [&shot_bytes[..], b"\r\n"].concat()).unwrap();
    assert!(session.commit(editor, prepared).is_err());
    fs::write(&old.shot, shot_bytes).unwrap();
    unchanged(editor, &before, mark, dir, files);
    assert!(!object.exists() && !shot.exists());

    let review = session.review(editor).unwrap();
    let prepared = session.prepare(review, &choices).unwrap();
    fixture::edit(&mut editor.scene, Channel::Geometry, 9);
    let latest = editor.scene.clone();
    assert!(session.commit(editor, prepared).is_err());
    unchanged(editor, &latest, mark, dir, files);
}

#[test]
fn stale_conflict_missing_targets_and_rollback_preserve_revisions() {
    let work = Workspace::new("recovery");
    let dir = &work.path;
    let (mut expected, mut editor, old, _) = fixture::start(dir, 4);
    let original = old.read();
    missing_files_and_mismatched_checkpoint(dir, &mut editor, &old, &expected);

    let checkpoint = old.checkpoint(1);
    fixture::edit(&mut expected, Channel::Geometry, 1);
    checkpoint.stage(&expected);
    let checkpoint_bytes = checkpoint.read();
    use_checkpoint(&mut editor, &checkpoint).unwrap();
    fixture::edit(&mut editor.scene, Channel::Geometry, 2);
    fixture::edit(&mut editor.scene, Channel::Uv, 3);
    fixture::edit(&mut expected, Channel::Uv, 3);
    let (mut session, review) = Session::open(&editor, Default::default()).unwrap();
    assert_eq!(review.change(Channel::Geometry), Change::BothEdited);
    assert!(
        session
            .prepare(review, &[(Channel::Geometry, Choice::Transfer)])
            .is_err()
    );
    check_commit_refusal(dir, &mut editor, &mut session, &checkpoint);

    let before = editor.scene.clone();
    let mark = editor.history_mark();
    let review = session.review(&editor).unwrap();
    let prepared = session.prepare(review, &resolution()).unwrap();
    let (object, shot) = prepared.destinations();
    let published = Pair {
        object: object.to_owned(),
        shot: shot.unwrap().to_owned(),
    };
    let receipt = session.commit(&mut editor, prepared).unwrap();
    let published_bytes = published.read();
    assert_eq!(editor.steps_since(mark), 1);
    fixture::compare(&editor.scene, &expected);
    check_clean(&mut editor);
    session.rollback(&mut editor, &receipt).unwrap();
    assert_eq!(editor.scene, before);
    let review = session.reconnect(&editor).unwrap();
    assert_eq!(review.change(Channel::Geometry), Change::BothEdited);
    assert_eq!(review.change(Channel::Uv), Change::Edited(Side::Operandi));
    assert_eq!(published.read(), published_bytes);
    assert_eq!(old.read(), original);
    assert_eq!(checkpoint.read(), checkpoint_bytes);
}
