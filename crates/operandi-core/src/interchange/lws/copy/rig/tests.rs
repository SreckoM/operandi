use super::*;
use crate::Editor;
use crate::interchange::lws::{read_layout_2025, save_layout_copy, save_rig_copy};
use std::{fs, path::PathBuf};

fn returned(scene: &Scene) -> Scene {
    crate::persistence::decode(&crate::persistence::encode(scene).unwrap()).unwrap()
}

fn edit(scene: &mut Scene, lookup: &LayoutShot<'_>) {
    let body = lookup.items[&0x10000000];
    let upper = lookup.items[&0x40000000];
    let lower = lookup.items[&0x40010000];
    scene.select_item(Some(body));
    scene.toggle_item(upper);
    scene.toggle_item(lower);
    scene.item_mut(upper).unwrap().name = "Renamed joint".into();
    let heading = ChannelKey::new(upper, "rot.Y");
    scene
        .animation
        .channels
        .get_mut(&heading)
        .unwrap()
        .curve
        .keys[1]
        .value = -24_f64.to_radians();
    let bind = ChannelKey::new(lower, "rot.X");
    scene.animation.channels.get_mut(&bind).unwrap().rest = -10_f64.to_radians();
    let strength = scene.item(body).unwrap().mesh_stack.as_ref().unwrap().ops[0].id;
    animation::write(
        scene,
        &ChannelKey::new(body, &format!("op{strength}.strength")),
        0.5,
    )
    .unwrap();
    animation::repose(scene);
}

#[test]
#[ignore = "Set OPERANDI_LWS_FK to the private lead-01 capture root"]
fn selected_rig_copy_preserves_untouched_records_and_has_no_side_effect_on_failure() {
    let dir = PathBuf::from(std::env::var_os("OPERANDI_LWS_FK").unwrap()).join("lead-01");
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("02-fk.lws");
    let target = temp.path().join("06-edit.lws");
    for name in ["Wired.lwo", "MorphTarget.lwo"] {
        fs::copy(dir.join(name), temp.path().join(name)).unwrap();
    }
    let original = fs::read(dir.join("returns/02-fk.lws")).unwrap();
    fs::write(&path, &original).unwrap();
    let shot = read_layout_2025(&original, &path).unwrap();
    let mut scene = returned(&shot.scene);
    let body = shot.items[&0x10000000];
    let upper = shot.items[&0x40000000];
    scene.select_item(Some(upper));
    assert_eq!(save_rig_copy(&scene, &path, &target).unwrap().items, 0);
    assert!(!target.exists());
    edit(&mut scene, &shot);
    assert!(save_layout_copy(&scene, &path, &target).is_err());
    for index in 0..6 {
        let mut invalid = scene.clone();
        match index {
            0 => invalid.item_mut(upper).unwrap().parent = None,
            1 => invalid.item_mut(body).unwrap().mesh.vertices[0].x += 0.5,
            2 => invalid
                .item_mut(body)
                .unwrap()
                .mesh_stack
                .as_mut()
                .unwrap()
                .ops
                .reverse(),
            3 => invalid.item_mut(upper).unwrap().transform.rotation.y = 3.,
            4 => invalid.item_mut(upper).unwrap().common.extras.tags.clear(),
            _ => {
                invalid
                    .item_mut(shot.items[&0x10000002])
                    .unwrap()
                    .mesh
                    .vertices[0]
                    .z = 0.
            }
        }
        assert!(save_rig_copy(&invalid, &path, &target).is_err(), "{index}");
        assert!(!target.exists());
    }
    let saved = save_rig_copy(&scene, &path, &target).unwrap();
    assert_eq!(
        (
            saved.items,
            saved.channels,
            saved.rest_vectors,
            saved.morphs
        ),
        (3, 1, 1, 1)
    );
    let copy = fs::read(&target).unwrap();
    let rows = |data: &[u8]| {
        data.split_inclusive(|&c| c == b'\n')
            .map(<[u8]>::to_vec)
            .collect::<Vec<_>>()
    };
    let a = rows(&original);
    let b = rows(&copy);
    assert_eq!(a.len(), b.len());
    let changed: Vec<_> = a
        .iter()
        .zip(&b)
        .filter(|(a, b)| a != b)
        .map(|(_, b)| std::str::from_utf8(b).unwrap().trim())
        .collect();
    assert_eq!(changed.len(), 3, "{changed:?}");
    assert!(changed[0].starts_with("Key 0.418879"));
    assert_eq!(
        &changed[1..],
        &["BoneRestDirection 0 10 0", "MorphAmountValue 0.5"]
    );
    assert!(save_rig_copy(&scene, &path, &target).is_err());
    assert_eq!(fs::read(&target).unwrap(), copy);
    assert_eq!(fs::read(&path).unwrap(), original);
    let mut modified = original.clone();
    modified.push(b'\n');
    fs::write(&path, modified).unwrap();
    let other = temp.path().join("other.lws");
    assert!(save_rig_copy(&scene, &path, &other).is_err());
    assert!(!other.exists());
}

#[test]
#[ignore = "Set OPERANDI_LWS_FK to the root containing lead-01"]
fn stage_disposable_rig_transfer() {
    let temp = tempfile::tempdir().unwrap();
    let dir = if let Some(path) = std::env::var_os("OPERANDI_LWS_RIG_RETURN") {
        PathBuf::from(path)
    } else {
        let base = PathBuf::from(std::env::var_os("OPERANDI_LWS_FK").unwrap()).join("lead-01");
        for (from, to) in [
            ("returns/02-fk.lws", "02-fk.lws"),
            ("Wired.lwo", "Wired.lwo"),
            ("MorphTarget.lwo", "MorphTarget.lwo"),
        ] {
            fs::copy(base.join(from), temp.path().join(to)).unwrap();
        }
        temp.path().to_owned()
    };
    let source = dir.join("02-fk.lws");
    let raw = fs::read(&source).unwrap();
    let shot = read_layout_2025(&raw, &source).unwrap();
    let mut editor = Editor {
        scene: returned(&shot.scene),
        ..Editor::default()
    };
    edit(&mut editor.scene, &shot);
    let before = editor.scene.clone();
    let result = editor
        .lwo_link(
            "rigCopy",
            &dir.join("06-edit.lws"),
            Some(&source),
            "geometry",
            false,
        )
        .unwrap();
    assert_eq!(editor.scene, before);
    assert!(
        result.contains(
            "Motion channels changed 1. Setup vectors changed 1. Morph amounts changed 1."
        )
    );
    eprintln!("{result}");
}

#[test]
#[ignore = "Set OPERANDI_LWS_FK to the root with the Layout-authored 05-morph return"]
fn edited_amount_preserves_source_handle_fields_and_reopens() {
    transfer_amount(false);
}

#[test]
#[ignore = "Set OPERANDI_LWS_FK to the root with the Layout-authored 08-smile return"]
fn edited_named_morph_preserves_mixer_and_reopens() {
    transfer_amount(true);
}

fn transfer_amount(named: bool) {
    let (set, env, input, output, anchor, peak) = if named {
        (
            "lead-04",
            "OPERANDI_LWS_NAMED_RETURN",
            "08-smile.lws",
            "09-smile.lws",
            "{ KeyedMorph",
            0.625,
        )
    } else {
        (
            "lead-01",
            "OPERANDI_LWS_MORPH_RETURN",
            "05-morph.lws",
            "07-amount.lws",
            "{ MorphAmountEnvelope",
            0.75,
        )
    };
    let root = PathBuf::from(std::env::var_os("OPERANDI_LWS_FK").unwrap()).join(set);
    let temp = tempfile::tempdir().unwrap();
    let directory = std::env::var_os(env)
        .map(PathBuf::from)
        .unwrap_or_else(|| temp.path().to_owned());
    let source = directory.join(input);
    let target = directory.join(output);
    let mut files = vec![
        (PathBuf::from("returns").join(input), input),
        (PathBuf::from("Wired.lwo"), "Wired.lwo"),
    ];
    if !named {
        files.push((PathBuf::from("MorphTarget.lwo"), "MorphTarget.lwo"));
    }
    for (from, to) in files {
        let dest = directory.join(to);
        let bytes = fs::read(root.join(from)).unwrap();
        use std::io::Write;
        fs::File::create_new(dest)
            .unwrap()
            .write_all(&bytes)
            .unwrap();
    }
    let raw = fs::read_to_string(&source).unwrap();
    let shot = read_layout_2025(raw.as_bytes(), &source).unwrap();
    let id = shot.items[&0x10000000];
    let mut scene = returned(&shot.scene);
    scene.select_item(Some(id));
    let op = scene.item(id).unwrap().mesh_stack.as_ref().unwrap().ops[0].id;
    let key = ChannelKey::new(id, &format!("op{op}.strength"));
    let channel = scene.animation.channels.get_mut(&key).unwrap();
    assert_eq!(channel.curve.keys.len(), 3);
    channel.curve.keys[1].value = peak;
    animation::repose(&mut scene);
    assert_eq!(save_rig_copy(&scene, &source, &target).unwrap().morphs, 1);
    let bytes = fs::read_to_string(&target).unwrap();
    let anchor = raw.find(anchor).unwrap();
    let expected = raw[anchor..].replacen("Key 1 0.5 ", &format!("Key {peak} 0.5 "), 1);
    assert_eq!(bytes[..anchor], raw[..anchor]);
    assert_eq!(bytes[anchor..], expected);
    let after = read_layout_2025(bytes.as_bytes(), &target).unwrap();
    assert_eq!(
        returned(&after.scene).animation.channels[&key],
        scene.animation.channels[&key]
    );
    assert_eq!(fs::read_to_string(source).unwrap(), raw);
}

#[test]
#[ignore = "Set OPERANDI_LWS_FK to the root with the Layout-authored 05-morph return"]
fn new_amount_curve_preserves_the_static_source_and_reopens() {
    use std::io::Write;
    let root = PathBuf::from(std::env::var_os("OPERANDI_LWS_FK").unwrap()).join("lead-01");
    let temp = tempfile::tempdir().unwrap();
    let dir = std::env::var_os("OPERANDI_LWS_NEW_AMOUNT")
        .map(PathBuf::from)
        .unwrap_or_else(|| temp.path().to_owned());
    let source = dir.join("static.lws");
    let target = dir.join("12-new.lws");
    // Use the Layout-authored return as a template with local references.
    // Strip only its amount envelope to exercise creation from a scalar.
    let authored = fs::read_to_string(root.join("returns/05-morph.lws")).unwrap();
    let start = authored.find("    { MorphAmountEnvelope").unwrap();
    let end = authored[start..].find("    MorphAmountValue").unwrap() + start;
    let mut flat = authored.clone();
    flat.replace_range(start..end, "");
    assert!(!flat.contains("MorphAmountEnvelope"));
    for object in ["Wired.lwo", "MorphTarget.lwo"] {
        fs::File::create_new(dir.join(object))
            .unwrap()
            .write_all(&fs::read(root.join(object)).unwrap())
            .unwrap();
    }
    fs::File::create_new(&source)
        .unwrap()
        .write_all(flat.as_bytes())
        .unwrap();
    let original = read_layout_2025(flat.as_bytes(), &source).unwrap();
    let id = original.items[&0x10000000];
    let mut scene = returned(&original.scene);
    scene.select_item(Some(id));
    let op = scene.item(id).unwrap().mesh_stack.as_ref().unwrap().ops[0].id;
    let key = ChannelKey::new(id, &format!("op{op}.strength"));
    assert!(!scene.animation.is_animated(&key));
    let reference = read_layout_2025(authored.as_bytes(), &source).unwrap();
    let mut channel = reference.scene.animation.channels[&key].clone();
    assert_eq!(channel.rest, 0.);
    for (key, value) in channel.curve.keys.iter_mut().zip([0., 0.875, 0.25]) {
        key.value = value;
    }
    scene.animation.channels.insert(key.clone(), channel);
    animation::repose(&mut scene);
    assert_eq!(save_rig_copy(&scene, &source, &target).unwrap().morphs, 1);
    let output = fs::read_to_string(&target).unwrap();
    let end = output[start..].find("    MorphAmountValue").unwrap() + start;
    assert_eq!(output[..start], flat[..start]);
    assert_eq!(output[end..], flat[start..]);
    assert!(output[start..end].contains("        Key 0.875 0.5 3 "));
    assert!(output[start..end].contains("        Key 0.25 1 3 "));
    let after = read_layout_2025(output.as_bytes(), &target).unwrap();
    assert_eq!(
        returned(&after.scene).animation.channels[&key],
        scene.animation.channels[&key]
    );
    assert_eq!(fs::read_to_string(&source).unwrap(), flat);
}
