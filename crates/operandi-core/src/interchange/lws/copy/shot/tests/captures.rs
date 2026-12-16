//! Exercise independently generated Layout 2025.0.5 returns. No reference
//! path is ever written. Recreate each pair inside a private temporary folder.
use super::*;

fn pair(set: &str, a: &str, b: &str, layout: u32, group: usize) {
    let source = PathBuf::from(std::env::var_os("OPERANDI_LWS_FK").unwrap()).join(set);
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("Original.lws");
    let changed = temp.path().join("Revision.lws");
    let saved = temp.path().join("Resaved.lws");
    for name in ["Wired.lwo", "MorphTarget.lwo"] {
        if source.join(name).exists() {
            fs::copy(source.join(name), temp.path().join(name)).unwrap();
        }
    }
    let original = fs::read(source.join(a)).unwrap();
    let edited = fs::read(source.join(b)).unwrap();
    fs::write(&changed, &edited).unwrap();
    fs::copy(source.join("returns").join(b), &saved).unwrap();
    let (mut editor, id) = open(&path, &original, layout);
    let before = editor.scene.clone();
    let review = ShotReview::check(&editor, &changed).unwrap();
    eprintln!("{set} {}", review.summary());
    let mut expected = [Change::Clean; 3];
    expected[group] = Change::Edited(Side::Layout);
    assert_eq!(review.changes, expected);
    review
        .apply(&mut editor, &changed, "", NAMES[group], false)
        .unwrap();
    cycle(&mut editor, &before, &changed);
    let returned = ShotReview::check(&editor, &saved).unwrap();
    eprintln!("{set} after Layout resave {}", returned.summary());
    assert_eq!(returned.changes, [Change::Clean; 3]);
    if layout == 0x10000000 && group == ANIMATION {
        let item = editor.scene.item(id).unwrap();
        let op = item
            .mesh_stack
            .as_ref()
            .unwrap()
            .ops
            .iter()
            .find(|op| op.kind.is_morph_influence())
            .unwrap();
        let key = ChannelKey::new(id, &format!("op{}.strength", op.id));
        let channel = editor.scene.animation.channels.get_mut(&key).unwrap();
        assert_eq!(
            channel.curve.keys[1].value,
            if set == "lead-03" { 0.75 } else { 0.625 }
        );
        channel.curve.keys[1].value = 0.5;
        animation::repose(&mut editor.scene);
        let before = editor.scene.clone();
        let send = ShotReview::check(&editor, &changed).unwrap();
        assert_eq!(send.changes[group], Change::Edited(Side::Operandi));
        send.apply(&mut editor, &changed, NAMES[group], "", false)
            .unwrap();
        let copy = sibling(&changed);
        cycle(&mut editor, &before, &copy);
        let bytes = fs::read(&copy).unwrap();
        let final_shot = read_layout_2025(&bytes, &copy).unwrap();
        assert_eq!(
            final_shot.scene.animation.channels[&key].curve.keys[1].value,
            0.5
        );
    }
    assert_eq!(fs::read(path).unwrap(), original);
    assert_eq!(fs::read(changed).unwrap(), edited);
}

#[test]
#[ignore = "Set OPERANDI_LWS_FK to the generated lead-02, lead-03 and lead-05 capture root"]
fn saved_layout_fk_bind_and_morph_edits_review_by_selected_id() {
    for (id, group) in [
        (0x40000000, ANIMATION),
        (0x40010000, RIG),
        (0x10000000, RIG),
    ] {
        pair("lead-02", "02-fk.lws", "06-edit.lws", id, group);
    }
    pair(
        "lead-03",
        "05-morph.lws",
        "07-amount.lws",
        0x10000000,
        ANIMATION,
    );
    pair(
        "lead-05",
        "08-smile.lws",
        "09-smile.lws",
        0x10000000,
        ANIMATION,
    );
}

// Start from the complete Layout save, edit a single supported control
// in Operandi and receive its sibling in an independent original document.
fn transfer(set: &str, name: &str, layout: u32, group: usize) {
    let source = PathBuf::from(std::env::var_os("OPERANDI_LWS_RETURNS").unwrap()).join(set);
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("Shot.lws");
    for file in ["marker.lwo", "Wired.lwo", "MorphTarget.lwo"] {
        if source.join(file).exists() {
            fs::copy(source.join(file), temp.path().join(file)).unwrap();
        }
    }
    let original = fs::read(source.join(name)).unwrap();
    let (mut editor, id) = open(&path, &original, layout);
    let mut receiver = editor.clone();
    if group == TRANSFORMS {
        editor.scene.item_mut(id).unwrap().transform.translation.x += 0.125;
    } else {
        let key = ChannelKey::new(id, "pos.X");
        let channel = editor.scene.animation.channels.get_mut(&key).unwrap();
        for sample in &mut channel.curve.keys {
            sample.value += 0.125;
        }
        animation::repose(&mut editor.scene);
    }
    let review = ShotReview::check(&editor, &path).unwrap();
    eprintln!("{name} {}", review.summary());
    assert_eq!(review.changes[group], Change::Edited(Side::Operandi));
    let before = editor.scene.clone();
    review
        .apply(&mut editor, &path, NAMES[group], "", false)
        .unwrap();
    let sibling = sibling(&path);
    cycle(&mut editor, &before, &sibling);
    let before = receiver.scene.clone();
    let review = ShotReview::check(&receiver, &sibling).unwrap();
    assert_eq!(review.changes[group], Change::Edited(Side::Layout));
    review
        .apply(&mut receiver, &sibling, "", NAMES[group], false)
        .unwrap();
    cycle(&mut receiver, &before, &sibling);
    assert_eq!(fs::read(path).unwrap(), original);
    let edited = fs::read(sibling).unwrap();
    assert_ne!(edited, original);
    let lines = |v: &[u8]| v.split(|&b| b == b'\n').count();
    assert_eq!(lines(&original), lines(&edited));
    for (a, b) in original
        .split(|&b| b == b'\n')
        .zip(edited.split(|&b| b == b'\n'))
    {
        if a != b {
            assert!(a.starts_with(b"  Key ") && b.starts_with(b"  Key "));
            let mut a = a[6..].splitn(2, |v| *v == b' ');
            let mut b = b[6..].splitn(2, |v| *v == b' ');
            let read = |n: &[u8]| std::str::from_utf8(n).unwrap().parse::<f64>().unwrap();
            assert!((read(b.next().unwrap()) - read(a.next().unwrap()) - 0.125).abs() < 1e-12);
            assert_eq!(a.next(), b.next());
        }
    }
}

#[test]
#[ignore = "Set OPERANDI_LWS_RETURNS to private pivot, weighted and IK Layout saves"]
fn saved_layout_pivot_weighted_curve_and_ik_goal_preserve_unrelated_bytes() {
    transfer("pivot", "10-pivot-transfer.lws", 0x10000000, TRANSFORMS);
    transfer(
        "weighted",
        "11-weighted-transfer.lws",
        0x10000003,
        ANIMATION,
    );
    transfer("ik", "01-ik.lws", 0x10000001, ANIMATION);
}
