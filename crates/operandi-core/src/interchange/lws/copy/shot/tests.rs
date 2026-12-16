use super::*;
use crate::{Command, animation, interchange, persistence};
use std::fs;

mod captures;

fn envelope(index: usize, start: f64, end: Option<f64>) -> String {
    let count = if end.is_some() { 2 } else { 1 };
    let last = end.map_or_else(String::new, |v| format!("  Key {v} 1 3 0 0 0 0 0 0\n"));
    format!(
        "Channel {index}\n{{ Envelope\n  {count}\n  Key {start} 0 3 0 0 0 0 0 0\n{last}  Behaviors 1 1\n}}\n"
    )
}

fn fixture(x: f64, end: f64, second: f64) -> Vec<u8> {
    let mut raw = format!(
        "LWSC\n8\nFramesPerSecond 24\nCurrentFrame 6\nAddNullObject 10000001 Hero\nObjectMotion\nNumChannels 2\n{}{}RotationOrder 3\nPivotPosition 0 0 0\nPlugin Original 1 Custom\n",
        envelope(0, x, None),
        envelope(1, 0., Some(end)),
    ).replace('\n', "\r\n").into_bytes();
    raw.extend(b"\xff\xfe\nCurrentFrame 17\nKey 1 0 3\nEndPlugin\n");
    raw.extend(
        format!(
            "AddNullObject 10000002 Other\nObjectMotion\nNumChannels 1\n{}",
            envelope(0, second, None)
        )
        .as_bytes(),
    );
    raw
}

fn rig(bind: f64, end: f64) -> Vec<u8> {
    let mut raw = format!(
        "LWSC\n8\nAddNullObject 10000001 Root\nAddBone 40000001\nBoneName Joint\nBoneType 0\nBoneActive 0\nBoneRestLength 0.5\nBoneRestPosition 0 0 1\nBoneRestDirection {bind} 0 0\nParentItem 10000001\nRotationOrder 3\nBoneMotion\nNumChannels 9\n"
    );
    for (src, v) in [0., 0., 0.5, 0.25, 0., 0., 1., 1., 1.]
        .into_iter()
        .enumerate()
    {
        raw += &envelope(src, v, (src == 3).then_some(end));
    }
    raw.push_str("EndBones\n");
    raw.into_bytes()
}

fn reopened(scene: &Scene) -> Scene {
    persistence::decode(&persistence::encode(scene).unwrap()).unwrap()
}

fn open(path: &Path, data: &[u8], layout: u32) -> (Editor, u64) {
    fs::write(path, data).unwrap();
    let mut scene = interchange::import(path).unwrap().scene;
    let id = scene
        .items
        .iter()
        .find(|i| layout_item_id(i) == Some(layout))
        .unwrap()
        .id;
    scene.select_item(Some(id));
    (
        Editor {
            scene: reopened(&scene),
            ..Editor::default()
        },
        id,
    )
}

fn sibling(path: &Path) -> PathBuf {
    let files: Vec<_> = fs::read_dir(path.parent().unwrap())
        .unwrap()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().contains("-op-"))
        .collect();
    assert_eq!(files.len(), 1);
    files[0].path()
}

fn cycle(editor: &mut Editor, before: &Scene, path: &Path) {
    let applied = editor.scene.clone();
    let files = fs::read(path).unwrap();
    editor.dispatch(Command::Undo).unwrap();
    assert_eq!(&editor.scene, before);
    editor.dispatch(Command::Redo).unwrap();
    assert_eq!(editor.scene, applied);
    editor.scene = reopened(&editor.scene);
    let review = ShotReview::check(editor, path).unwrap();
    assert_eq!(review.changes, [Change::Clean; 3], "{}", review.summary());
    assert_eq!(fs::read(path).unwrap(), files);
}

#[test]
fn mixed_directions_preserve_other_items_opaque_bytes_native_time_and_reopen() {
    let dir = tempfile::tempdir().unwrap();
    let original = dir.path().join("Day shot.lws");
    let path = dir.path().join("Day shot revision.lws");
    let data = fixture(1., 4., 9.);
    let (mut editor, id) = open(&original, &data, 0x10000001);
    let remote = |x| {
        let mut bytes = fixture(x, 8., 18.);
        let at = bytes
            .windows(14)
            .position(|v| v == b"CurrentFrame 6")
            .unwrap();
        bytes[at + 13] = b'3';
        bytes
    };
    fs::write(&path, remote(1.)).unwrap();
    editor.scene.item_mut(id).unwrap().name = "Local name".to_owned();
    editor.scene.item_mut(id).unwrap().transform.translation.x = 2.;
    editor.scene.items[1].transform.translation.x = 20.;
    let before = editor.scene.clone();
    let review = ShotReview::check(&editor, &path).unwrap();
    assert_eq!(editor.scene, before);
    assert_eq!(
        review.changes,
        [
            Change::Edited(Side::Operandi),
            Change::Clean,
            Change::Edited(Side::Layout)
        ]
    );
    assert!(save_layout_copy(&editor.scene, &path, &dir.path().join("strict.lws")).is_err());
    review
        .apply(&mut editor, &path, "transforms", "animation", false)
        .unwrap();
    assert_eq!(editor.scene.time.current_frame(), 6);
    assert_eq!(
        editor.scene.item(id).unwrap().transform.translation,
        DVec3::new(2., 2., 0.)
    );
    assert_eq!(editor.scene.items[1], before.items[1]);
    assert_eq!(fs::read(&original).unwrap(), data);
    assert_eq!(fs::read(&path).unwrap(), remote(1.));
    let copy = sibling(&path);
    assert_eq!(fs::read(&copy).unwrap(), remote(2.));
    cycle(&mut editor, &before, &copy);
}

#[test]
fn weighted_linear_support_accepts_roundoff_but_rejects_an_edited_helper() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("Weighted.lws");
    let raw = b"LWSC\n8\nFramesPerSecond 30\nAddNullObject 10000001 Driver\nObjectMotion\nNumChannels 1\nChannel 0\n{ Envelope\n  3\n  Key -1 0.5 5 0 0 0.0125 0.115 0 0\n  Key 2.5 0.6333333333333333 5 -0.084 -0.1 0.22 -0.535 0 0\n  Key 0.75 1.1 5 -0.0625 0.2 0 0 0 0\n  Behaviors 5 5\n}\n";
    let (mut editor, id) = open(&path, raw, 0x10000001);
    let key = ChannelKey::new(id, "pos.X");
    let curve = &mut editor.scene.animation.channels.get_mut(&key).unwrap().curve;
    assert_eq!(curve.keys.len(), 5);
    for sample in &mut curve.keys {
        sample.value += 0.125;
    }
    animation::repose(&mut editor.scene);
    let mut damaged = editor.clone();
    damaged
        .scene
        .animation
        .channels
        .get_mut(&key)
        .unwrap()
        .curve
        .keys[0]
        .value += 1e-8;
    animation::repose(&mut damaged.scene);
    let before = damaged.scene.clone();
    let review = ShotReview::check(&damaged, &path).unwrap();
    assert!(
        review
            .apply(&mut damaged, &path, "animation", "", false)
            .is_err()
    );
    assert_eq!(damaged.scene, before);
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    let before = editor.scene.clone();
    let review = ShotReview::check(&editor, &path).unwrap();
    review
        .apply(&mut editor, &path, "animation", "", false)
        .unwrap();
    let copy = sibling(&path);
    assert_eq!(
        fs::read_to_string(&copy).unwrap().matches("  Key ").count(),
        3
    );
    cycle(&mut editor, &before, &copy);
    assert_eq!(fs::read(path).unwrap(), raw);
}

#[test]
fn receive_new_keys_and_subframe_times_without_replacing_the_other_track() {
    use crate::anim_curve::{Behavior, Key, Slope};
    use crate::time_tick::Tick;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("Keys.lws");
    let data = fixture(1., 4., 9.);
    let (mut editor, id) = open(&path, &data, 0x10000001);
    let mut receiver = editor.clone();
    let key = ChannelKey::new(id, "pos.Y");
    let curve = &mut editor.scene.animation.channels.get_mut(&key).unwrap().curve;
    let mut step = Key::new(Tick::from_seconds(0.125), 3.);
    step.slope_in = Slope::Stepped;
    step.slope_out = Slope::Linear;
    curve.put(step);
    curve.keys[2].time = Tick::from_seconds(0.625);
    curve.pre = Behavior::Oscillate;
    animation::repose(&mut editor.scene);
    let before = editor.scene.clone();
    ShotReview::check(&editor, &path)
        .unwrap()
        .apply(&mut editor, &path, "animation", "", false)
        .unwrap();
    let copy = sibling(&path);
    cycle(&mut editor, &before, &copy);
    receiver.scene.item_mut(id).unwrap().transform.translation.x = 5.;
    let check = ShotReview::check(&receiver, &copy).unwrap();
    assert_eq!(
        check.changes,
        [
            Change::Edited(Side::Operandi),
            Change::Clean,
            Change::Edited(Side::Layout)
        ]
    );
    check
        .apply(&mut receiver, &copy, "", "animation", false)
        .unwrap();
    receiver.scene = reopened(&receiver.scene);
    assert_eq!(receiver.scene.item(id).unwrap().transform.translation.x, 5.);
    let curve = &receiver.scene.animation.channels[&key].curve;
    assert_eq!(curve.keys.len(), 3);
    assert_eq!(curve.pre, Behavior::Oscillate);
    assert_eq!(curve.keys[2].time, Tick::from_seconds(0.625));
    assert_eq!(curve.value_at(Tick::from_seconds(0.1)), 0.);
    let check = ShotReview::check(&receiver, &copy).unwrap();
    assert_eq!(
        check.changes,
        [Change::Edited(Side::Operandi), Change::Clean, Change::Clean]
    );
    assert_eq!(fs::read(&path).unwrap(), data);
}

#[test]
fn missing_source_components_do_not_replace_native_edits() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("Partial.lws");
    let (mut editor, id) = open(&path, &fixture(1., 4., 9.), 0x10000001);
    editor.scene.item_mut(id).unwrap().transform.translation.z = 2.;
    fs::write(&path, fixture(3., 4., 9.)).unwrap();
    let before = editor.scene.clone();
    let message = ShotReview::check(&editor, &path).err().unwrap();
    assert!(message.contains("no envelope"), "{message}");
    assert_eq!(editor.scene, before);
}

#[test]
fn resaved_key_noise_is_quiet_but_changed_bytes_expire_a_review() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("Resave.lws");
    let key = 0.2094395102393196_f64;
    let raw = fixture(1., key, 9.);
    let (mut editor, id) = open(&path, &raw, 0x10000001);
    editor.scene.item_mut(id).unwrap().transform.translation.x = 4.;
    let before = editor.scene.clone();
    let check = ShotReview::check(&editor, &path).unwrap();
    fs::write(&path, fixture(1., key.next_up(), 9.)).unwrap();
    assert!(
        check
            .apply(&mut editor, &path, "transforms", "", false)
            .is_err()
    );
    assert_eq!(editor.scene, before);
    let review = ShotReview::check(&editor, &path).unwrap();
    assert_ne!(
        review.base.channels[ANIMATION].remote,
        review.remote.channels[ANIMATION].remote
    );
    assert_eq!(review.changes[ANIMATION], Change::Clean);
    fs::write(&path, fixture(1., key + 1e-13, 9.)).unwrap();
    let review = ShotReview::check(&editor, &path).unwrap();
    assert_eq!(review.changes[ANIMATION], Change::Edited(Side::Layout));
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
}

#[test]
fn conflicting_edits_require_a_choice_and_deferred_channels_stay_pending() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("Shot.lws");
    let (mut editor, id) = open(&path, &fixture(1., 4., 9.), 0x10000001);
    let key = ChannelKey::new(id, "pos.Y");
    editor.scene.item_mut(id).unwrap().transform.translation.x = 3.;
    editor
        .scene
        .animation
        .channels
        .get_mut(&key)
        .unwrap()
        .curve
        .keys[1]
        .value = 8.;
    animation::repose(&mut editor.scene);
    fs::write(&path, fixture(2., 5., 9.)).unwrap();
    let before = editor.scene.clone();
    for (send, receive, resolve) in [
        ("transforms", "", false),
        ("", "animation", false),
        ("rig", "", true),
        ("geometry", "", false),
        ("animation", "animation", true),
        ("", "", true),
    ] {
        let review = ShotReview::check(&editor, &path).unwrap();
        assert_eq!(
            review.changes,
            [Change::BothEdited, Change::Clean, Change::BothEdited]
        );
        assert!(
            review
                .apply(&mut editor, &path, send, receive, resolve)
                .is_err()
        );
        assert_eq!(editor.scene, before);
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }
    ShotReview::check(&editor, &path)
        .unwrap()
        .apply(&mut editor, &path, "transforms", "", true)
        .unwrap();
    let copy = sibling(&path);
    assert_eq!(fs::read(&copy).unwrap(), fixture(3., 5., 9.));
    editor.scene = reopened(&editor.scene);
    let review = ShotReview::check(&editor, &copy).unwrap();
    assert_eq!(
        review.changes,
        [Change::Clean, Change::Clean, Change::BothEdited]
    );
    assert_eq!(
        review.base.channels.each_ref().map(|c| c.revision),
        [2, 1, 1]
    );
    let before = editor.scene.clone();
    review
        .apply(&mut editor, &copy, "", "animation", true)
        .unwrap();
    assert_eq!(
        editor.scene.animation.channels[&key].curve.keys[1].value,
        5.
    );
    cycle(&mut editor, &before, &copy);
}

#[test]
fn assigning_an_owner_is_an_independent_undoable_change_and_overrides_last_once() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("Shot.lws");
    let (mut editor, id) = open(&path, &fixture(1., 4., 9.), 0x10000001);
    editor.scene.item_mut(id).unwrap().transform.translation.x = 3.;
    let before = editor.scene.clone();
    ShotReview::check(&editor, &path)
        .unwrap()
        .assign(&mut editor, &path, "transforms", Some(Side::Layout))
        .unwrap();
    editor.dispatch(Command::Undo).unwrap();
    assert_eq!(editor.scene, before);
    editor.dispatch(Command::Redo).unwrap();
    editor.scene = reopened(&editor.scene);
    let review = ShotReview::check(&editor, &path).unwrap();
    assert_eq!(review.changes[0], Change::EditedByNonOwner(Side::Operandi));
    assert!(review.summary().contains("transforms — Layout, revision 2"));
    assert!(
        review
            .apply(&mut editor, &path, "transforms", "", false)
            .is_err()
    );
    ShotReview::check(&editor, &path)
        .unwrap()
        .apply(&mut editor, &path, "", "transforms", true)
        .unwrap();
    assert_eq!(editor.scene.item(id).unwrap().transform.translation.x, 1.);
    let current = ShotReview::check(&editor, &path).unwrap();
    assert_eq!(current.changes, [Change::Clean; 3]);
    assert!(
        current
            .summary()
            .contains("transforms — Layout, revision 3")
    );
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
}

#[test]
fn bind_changes_and_animated_fk_move_independently_in_both_directions() {
    for send_bind in [true, false] {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Rig.lws");
        let (mut editor, id) = open(&path, &rig(15., 0.5), 0x40000001);
        let key = ChannelKey::new(id, "rot.Y");
        let channel = editor.scene.animation.channels.get_mut(&key).unwrap();
        let (send, receive) = if send_bind {
            channel.rest = -30_f64.to_radians();
            fs::write(&path, rig(15., 1.)).unwrap();
            ("rig", "animation")
        } else {
            channel.curve.keys[1].value = -1.;
            fs::write(&path, rig(30., 0.5)).unwrap();
            ("animation", "rig")
        };
        let before = editor.scene.clone();
        let review = ShotReview::check(&editor, &path).unwrap();
        assert_eq!(review.changes[TRANSFORMS], Change::Clean);
        review
            .apply(&mut editor, &path, send, receive, false)
            .unwrap();
        let copy = sibling(&path);
        let data = fs::read(&copy).unwrap();
        let shot = read_layout_2025(&data, &copy).unwrap();
        for scene in [&editor.scene, &shot.scene] {
            let final_channel = &scene.animation.channels[&key];
            assert_eq!(final_channel.curve.keys[1].value, -1.);
            assert!((final_channel.rest + 30_f64.to_radians()).abs() < 1e-12);
        }
        cycle(&mut editor, &before, &copy);
    }
}

#[test]
fn stale_disk_native_selection_and_document_changes_never_apply_a_review() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("Shot.lws");
    let (original, id) = open(&path, &fixture(1., 4., 9.), 0x10000001);
    for case in 0..6 {
        let mut editor = original.clone();
        editor.scene.item_mut(id).unwrap().transform.translation.x = 3.;
        fs::write(&path, fixture(1., 4., 9.)).unwrap();
        let review = ShotReview::check(&editor, &path).unwrap();
        match case {
            0 => fs::write(&path, fixture(1., 4., 10.)).unwrap(),
            1 => editor.scene.items[1].name = "Changed since check".to_owned(),
            2 => editor.scene.select_item(None),
            3 => editor.scene = reopened(&editor.scene),
            4 => editor.identities = Default::default(),
            _ => {
                let mut data = fixture(1., 4., 9.);
                data.push(b'\n');
                fs::write(&path, data).unwrap();
            }
        }
        let before = editor.scene.clone();
        assert!(
            review
                .apply(&mut editor, &path, "transforms", "", false)
                .is_err(),
            "{case}"
        );
        assert_eq!(editor.scene, before);
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }
}

#[test]
fn cannot_review_changed_opaque_records_duplicate_damaged_or_unrelated_owners() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("Shot.lws");
    let (original, id) = open(&path, &fixture(1., 4., 9.), 0x10000001);
    for case in 0..7 {
        let mut editor = original.clone();
        let mut data = fixture(1., 4., 9.);
        match case {
            0 => {
                let at = data.iter().position(|&b| b == 0xff).unwrap();
                data[at] = 0xfb;
            }
            1 => editor.dispatch(Command::DuplicateItem).unwrap(),
            2 => editor.scene.item_mut(id).unwrap().parent = Some(editor.scene.items[1].id),
            3 => {
                let tags = &mut editor.scene.item_mut(id).unwrap().common.extras.tags;
                tags.push(tags.last().unwrap().clone());
            }
            4 => editor.scene.item_mut(id).unwrap().transform.translation.y = 12.,
            5 => {
                editor
                    .scene
                    .item_mut(id)
                    .unwrap()
                    .common
                    .extras
                    .tags
                    .last_mut()
                    .unwrap()
                    .value = "{}".into()
            }
            _ => {
                let at = data
                    .windows(15)
                    .position(|v| v == b"CurrentFrame 17")
                    .unwrap();
                data[at + 14] = b'5';
            }
        }
        fs::write(&path, data).unwrap();
        assert!(ShotReview::check(&editor, &path).is_err(), "{case}");
    }
}

#[test]
fn the_same_object_layer_must_stay_unchanged_at_open_review_and_commit() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("Shot.lws");
    let object = dir.path().join("Body.lwo");
    let mut model = Scene::default();
    model.new_mesh_named(Some("Body".into())).unwrap();
    model.items[0].mesh = crate::Mesh::box_mesh(DVec3::ZERO, DVec3::ONE, 1)
        .unwrap()
        .into();
    interchange::export(&object, &model, interchange::ExportFormat::Lwo).unwrap();
    let old = fs::read(&object).unwrap();
    let mut raw = fixture(1., 4., 9.);
    raw.extend(b"LoadObjectLayer 1 10000003 Body.lwo\n");
    let (mut editor, id) = open(&path, &raw, 0x10000001);
    editor.scene.item_mut(id).unwrap().transform.translation.x = 4.;
    let before = editor.scene.clone();
    let checked = ShotReview::check(&editor, &path).unwrap();
    model.items[0].mesh.vertices[0].x += 1.;
    interchange::export(&object, &model, interchange::ExportFormat::Lwo).unwrap();
    let newer = fs::read(&object).unwrap();
    assert_ne!(newer, old);
    assert!(ShotReview::check(&editor, &path).is_err());
    assert!(
        checked
            .apply(&mut editor, &path, "transforms", "", false)
            .is_err()
    );
    assert_eq!(editor.scene, before);
    assert_eq!(fs::read(&object).unwrap(), newer);
    assert_eq!(fs::read(&path).unwrap(), raw);
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 2);
}

#[test]
fn older_native_document_requires_the_exact_imported_shot_to_establish_history() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("Shot.lws");
    let raw = fixture(1., 4., 9.);
    let (mut editor, id) = open(&path, &raw, 0x10000001);
    crate::item_extras::remove_tag(
        &mut editor.scene.item_mut(id).unwrap().common.extras.tags,
        TAG,
    )
    .unwrap();
    let before = editor.scene.clone();
    fs::write(&path, fixture(2., 4., 9.)).unwrap();
    assert!(ShotReview::check(&editor, &path).is_err());
    fs::write(&path, &raw).unwrap();
    let check = ShotReview::check(&editor, &path).unwrap();
    assert_eq!(editor.scene, before);
    check
        .assign(&mut editor, &path, "rig", Some(Side::Layout))
        .unwrap_err();
    let mut shared = editor.clone();
    ShotReview::check(&shared, &path)
        .unwrap()
        .assign(&mut shared, &path, "animation", None)
        .unwrap();
    assert!(
        State::read(shared.scene.item(id).unwrap())
            .unwrap()
            .is_some()
    );
    shared.dispatch(Command::Undo).unwrap();
    assert_eq!(shared.scene, before);
    ShotReview::check(&editor, &path)
        .unwrap()
        .assign(&mut editor, &path, "animation", Some(Side::Layout))
        .unwrap();
    editor.scene = reopened(&editor.scene);
    fs::write(&path, fixture(2., 4., 9.)).unwrap();
    let check = ShotReview::check(&editor, &path).unwrap();
    assert_eq!(check.changes[0], Change::Edited(Side::Layout));
}
