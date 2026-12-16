use super::*;

const MIXER: &str = r#"Plugin DisplacementHandler 7 LW_MorphMixer
"NEW"
-100
100
100
1
"Body"
-1
1
"Layout target 10000002"
"Layout target 10000002"
0
1
{ KeyedMorph
  "Layout target 10000002"
  { Envelope
    2
    Key 0 0 3 0 0 0 0 0 0
    Key 1 1 3 0 0 0 0 0 0
    Behaviors 1 1
  }
}
EndPlugin
"#;

fn with_mixer(raw: &str) -> String {
    raw.replace(WEIGHTS, "BoneActive 0")
        .replace(MORPH, "")
        .replace(BONES, &format!("{BONES}{MIXER}"))
}

#[test]
fn original_named_map_reopens_driven_and_only_its_key_is_editable() {
    let (dir, path, raw) = fixture();
    let text = with_mixer(&raw);
    fs::write(&path, &text).unwrap();
    let shot = read_layout_2025(text.as_bytes(), &path).unwrap();
    let body = shot.items[&0x10000001];
    let mut editor = Editor {
        scene: reopen(&shot.scene),
        ..Editor::default()
    };
    let item = editor.scene.item(body).unwrap();
    let ops = &item.mesh_stack.as_ref().unwrap().ops;
    assert_eq!(ops.len(), 1);
    assert_eq!(item.mesh.attributes.relative_morphs.len(), 1);
    let key = ChannelKey::new(body, &format!("op{}.strength", ops[0].id));
    let original = item.mesh.vertices[0];
    assert_eq!(animation::read(&editor.scene, &key), Some(0.5));
    assert_eq!(
        editor
            .evaluated(Purpose::Final)
            .item(body)
            .unwrap()
            .mesh
            .vertices[0],
        original + DVec3::X * 0.5
    );
    editor.scene.select_item(Some(body));
    let output = dir.path().join("named.lws");
    editor.scene.animation.channels.get_mut(&key).unwrap().rest = 0.2;
    assert!(save_rig_copy(&editor.scene, &path, &output).is_err());
    assert!(!output.exists());
    let ch = editor.scene.animation.channels.get_mut(&key).unwrap();
    ch.rest = 0.;
    ch.curve.keys[1].value = 0.625;
    animation::repose(&mut editor.scene);
    let mut changed = editor.scene.clone();
    changed
        .item_mut(body)
        .unwrap()
        .mesh
        .attributes
        .relative_morphs
        .clear();
    assert!(save_rig_copy(&changed, &path, &output).is_err());
    assert!(!output.exists());
    assert_eq!(
        save_rig_copy(&editor.scene, &path, &output).unwrap().morphs,
        1
    );
    assert_eq!(
        fs::read_to_string(output).unwrap(),
        text.replace("Key 1 1 3", "Key 0.625 1 3")
    );
    assert_eq!(fs::read_to_string(path).unwrap(), text);
}

#[test]
fn unknown_or_disabled_mixers_keep_the_source_map_without_a_partial_controller() {
    let (_dir, path, raw) = fixture();
    let text = with_mixer(&raw);
    for variant in [
        MIXER.replace("\"NEW\"", "\"OLD\""),
        MIXER.replace("\n-1\n1\n", "\n-1\n2\n"),
        MIXER.replace("Layout target 10000002", "Missing"),
        MIXER.replacen("Layout target 10000002", "Another", 1),
        MIXER.replace("EndPlugin", "EndPlugin\nPluginEnabled 0"),
        MIXER.replace("{ KeyedMorph", "{ KeyedMorph\n\"Another\""),
    ] {
        let changed = text.replace(MIXER, &variant);
        let shot = read_layout_2025(changed.as_bytes(), &path).unwrap();
        let body = shot.scene.item(shot.items[&0x10000001]).unwrap();
        assert!(body.mesh_stack.is_none(), "{variant}");
        assert_eq!(body.mesh.attributes.relative_morphs.len(), 1);
        assert!(shot.notes.iter().any(|s| s.contains("omitted")));
    }
    let duplicate = text.replace(MIXER, &MIXER.repeat(2));
    assert!(read_layout_2025(duplicate.as_bytes(), &path).is_err());
}

#[test]
fn named_offset_follows_skin_and_only_the_named_envelope_changes() {
    let (dir, path, raw) = fixture();
    let text = with_mixer(&raw).replace("BoneActive 0", WEIGHTS);
    fs::write(&path, &text).unwrap();
    let shot = read_layout_2025(text.as_bytes(), &path).unwrap();
    let body = shot.items[&0x10000001];
    let joint = shot.items[&0x40000001];
    let mut editor = Editor {
        scene: reopen(&shot.scene),
        ..Editor::default()
    };
    let item = editor.scene.item(body).unwrap();
    let stack = item.mesh_stack.as_ref().unwrap();
    assert_eq!(stack.ops.len(), 2);
    assert_eq!(stack.ops[0].kind.type_id(), crate::skin::SKIN_OP);
    let key = ChannelKey::new(body, &format!("op{}.strength", stack.ops[1].id));
    let posed = editor.scene.world_matrix(joint).unwrap()
        * crate::skin::setup_world(&editor.scene, joint)
            .unwrap()
            .inverse();
    let expected = posed.transform_point3(item.mesh.vertices[0]) + DVec3::X * 0.5;
    assert!(
        editor
            .evaluated(Purpose::Final)
            .item(body)
            .unwrap()
            .mesh
            .vertices[0]
            .abs_diff_eq(expected, 1e-10)
    );
    editor.scene.select_item(Some(body));
    editor
        .scene
        .animation
        .channels
        .get_mut(&key)
        .unwrap()
        .curve
        .keys[1]
        .value = 0.375;
    animation::repose(&mut editor.scene);
    let output = dir.path().join("ordered.lws");
    assert_eq!(
        save_rig_copy(&editor.scene, &path, &output).unwrap().morphs,
        1
    );
    assert_eq!(
        fs::read_to_string(output).unwrap(),
        text.replace("Key 1 1 3", "Key 0.375 1 3")
    );
    let reversed = text.replace(&format!("{BONES}{MIXER}"), &format!("{MIXER}{BONES}"));
    let unknown = read_layout_2025(reversed.as_bytes(), &path).unwrap();
    assert_eq!(
        unknown
            .scene
            .item(body)
            .unwrap()
            .mesh_stack
            .as_ref()
            .unwrap()
            .ops
            .len(),
        1
    );
    assert!(
        unknown
            .notes
            .iter()
            .any(|n| n.contains("unverified Morph Mixer order"))
    );
}
