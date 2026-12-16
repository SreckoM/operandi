//! Small generated cases run without the private Layout recordings.
mod named;
use super::tests::{generated, reopen};
use crate::animation::{self, ChannelKey};
use crate::interchange::lws::{layout_item_id, read_layout_2025, save_rig_copy};
use crate::interchange::{self, ExportFormat};
use crate::{Command, Editor, Mesh, Scene, evaluate::Purpose};
use glam::DVec3;
use std::{collections::BTreeMap, fs, path::PathBuf};

const MORPH: &str = "Plugin MeshDeformerHandler 1 _Morphing
{ Morphing
  Version 1
  { MorphAmount
    { MorphAmountEnvelope
      { Envelope
        2
        Key 0 0 3 0 0 0 0 0 0
        Key 1 1 3 0 0 0 0 0 0
        Behaviors 1 1
      }
    }
    MorphAmountValue 0
  }
  MorphTarget 10000002
  MorphSurfaces 0
  MTSEMorphing 0
}
EndPlugin
";
const BONES: &str = "Plugin MeshDeformerHandler 2 _Bones\nEndPlugin\n";
const WEIGHTS: &str = "BoneActive 1\nBoneWeightMapName Weight\nBoneWeightMapOnly 1\nBoneNormalization 1\nBoneStrength 1";

fn fixture() -> (tempfile::TempDir, PathBuf, String) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sample.lws");
    let mut scene = Scene::default();
    scene.new_mesh_named(Some("Body".into())).unwrap();
    let mut mesh = Mesh::box_mesh(DVec3::ZERO, DVec3::ONE, 1).unwrap();
    mesh.attributes
        .point_weights
        .insert("Weight".into(), BTreeMap::from([(0, 0.5)]));
    mesh.attributes.relative_morphs.insert(
        "Layout target 10000002".into(),
        BTreeMap::from([(0, DVec3::X)]),
    );
    scene.items[0].mesh = mesh.into();
    interchange::export(&dir.path().join("base.lwo"), &scene, ExportFormat::Lwo).unwrap();
    scene.items[0].mesh.vertices[0] += DVec3::Z;
    interchange::export(&dir.path().join("target.lwo"), &scene, ExportFormat::Lwo).unwrap();
    let text = generated()
        .replace(
            "AddNullObject 10000001 Root",
            "FramesPerSecond 24\nCurrentFrame 12\nLoadObjectLayer 1 10000001 base.lwo",
        )
        .replace("BoneActive 0", WEIGHTS)
        + MORPH
        + BONES
        + "LoadObjectLayer 1 10000002 target.lwo\n";
    fs::write(&path, &text).unwrap();
    (dir, path, text)
}

#[test]
fn morph_map_precedes_skin_and_reopen_preserves_independent_named_maps() {
    let (dir, path, text) = fixture();
    let shot = read_layout_2025(text.as_bytes(), &path).unwrap();
    let id = shot.items[&0x10000001];
    let bone = shot.items[&0x40000001];
    let mut editor = Editor {
        scene: reopen(&shot.scene),
        ..Editor::default()
    };
    let item = editor.scene.item(id).unwrap();
    let maps = &item.mesh.attributes.relative_morphs;
    assert_eq!(maps["Layout target 10000002"][&0], DVec3::X);
    assert_eq!(maps["Layout target 10000002_"][&0], DVec3::Z);
    assert_eq!(item.mesh.attributes.point_weights["Weight"][&0], 0.5);
    let stack = item.mesh_stack.as_ref().unwrap();
    assert_eq!(stack.ops.len(), 2);
    assert_eq!(stack.ops[1].kind.type_id(), crate::skin::SKIN_OP);
    let key = ChannelKey::new(id, &format!("op{}.strength", stack.ops[0].id));
    assert_eq!(animation::read(&editor.scene, &key), Some(0.5));
    let moved = item.mesh.vertices[0] + DVec3::Z * 0.5;
    let pose = editor.scene.world_matrix(bone).unwrap()
        * crate::skin::setup_world(&editor.scene, bone)
            .unwrap()
            .inverse();
    let shown = editor.evaluated(Purpose::Final);
    let points = &shown.item(id).unwrap().mesh.vertices;
    assert!(points[0].abs_diff_eq(pose.transform_point3(moved), 1e-10));
    assert_eq!(points[1..], item.mesh.vertices[1..]);
    drop(shown);
    editor.scene.select_item(Some(id));
    editor
        .scene
        .animation
        .channels
        .get_mut(&key)
        .unwrap()
        .curve
        .keys[1]
        .value = 0.6;
    animation::repose(&mut editor.scene);
    let target = dir.path().join("amount.lws");
    assert_eq!(
        save_rig_copy(&editor.scene, &path, &target).unwrap().morphs,
        1
    );
    assert_eq!(
        fs::read_to_string(target).unwrap(),
        text.replace("Key 1 1 3", "Key 0.6 1 3")
    );
}

#[test]
fn importing_a_rig_remaps_skin_joints_and_undo_restores_the_prior_scene() {
    let (_dir, path, text) = fixture();
    let mut editor = Editor::default();
    editor
        .scene
        .add_group_locator_named(Some("Existing".into()))
        .unwrap();
    let mut before = editor.scene.clone();
    editor.import_into(&path).unwrap();
    let after = editor.scene.clone();
    let mesh = after.items.iter().find(|i| i.mesh_stack.is_some()).unwrap();
    let joint = after.items.iter().find(|i| i.is_joint()).unwrap();
    let (_, skin) = crate::skin_commands::skin_op(&after, mesh.id).unwrap();
    assert_eq!(skin.joints, [joint.id]);
    assert_eq!(joint.parent, Some(mesh.id));
    assert_eq!(layout_item_id(joint), None);
    before.time.current = after.time.current;
    editor.dispatch(Command::Undo).unwrap();
    assert_eq!(editor.scene, before);
    editor.dispatch(Command::Redo).unwrap();
    assert_eq!(editor.scene, after);
    assert_eq!(fs::read_to_string(path).unwrap(), text);
}

#[test]
fn unsupported_controls_omit_only_the_affected_deformer() {
    let (_dir, path, text) = fixture();
    for (from, to, skin) in [
        ("MorphTarget 10000002", "MorphTarget 10000001", true),
        ("MorphTarget 10000002", "MorphTarget 10000009", true),
        ("MorphSurfaces 0", "MorphSurfaces 1", true),
        ("MorphAmountValue 0", "MorphAmountValue NaN", true),
        (
            "EndPlugin\nPlugin MeshDeformerHandler 2",
            "EndPlugin\nPluginEnabled 0\nPlugin MeshDeformerHandler 2",
            true,
        ),
        (
            "BoneWeightMapName Weight",
            "BoneWeightMapName Missing",
            false,
        ),
        ("BoneWeightMapOnly 1", "BoneWeightMapOnly 0", false),
        ("BoneNormalization 1", "BoneNormalization 0", false),
        ("BoneStrength 1", "BoneStrength 2", false),
        (
            "_Bones\nEndPlugin",
            "_Bones\nEndPlugin\nPluginEnabled 0",
            false,
        ),
    ] {
        let changed = text.replace(from, to);
        let shot = read_layout_2025(changed.as_bytes(), &path).unwrap();
        let item = shot.scene.item(shot.items[&0x10000001]).unwrap();
        let stack = item.mesh_stack.as_ref().unwrap();
        assert_eq!(stack.ops.len(), 1, "{from}");
        assert_eq!(
            stack.ops[0].kind.type_id() == crate::skin::SKIN_OP,
            skin,
            "{from}"
        );
        assert!(
            shot.notes
                .iter()
                .any(|n| n.contains("omitted") || n.contains("Disabled morph"))
        );
        assert_eq!(item.mesh.attributes.point_weights["Weight"][&0], 0.5);
    }
}

#[test]
fn an_ik_chain_cannot_be_returned_as_forward_kinematic_motion() {
    let (dir, path, text) = fixture();
    let driven = text.replace("BoneMotion", "HController 3\nBoneMotion");
    fs::write(&path, &driven).unwrap();
    let shot = read_layout_2025(driven.as_bytes(), &path).unwrap();
    let mut scene = shot.scene;
    let joint = shot.items[&0x40000001];
    scene.select_item(Some(joint));
    scene.item_mut(joint).unwrap().transform.translation.x += 1.;
    let target = dir.path().join("blocked.lws");
    assert!(
        save_rig_copy(&scene, &path, &target)
            .unwrap_err()
            .contains("IK")
    );
    assert!(!target.exists());
}

#[test]
fn static_morph_accepts_new_linear_curve_and_preserves_fallback_and_line_endings() {
    let (dir, path, text) = fixture();
    let keyed = read_layout_2025(text.as_bytes(), &path).unwrap();
    let id = keyed.items[&0x10000001];
    let op = keyed
        .scene
        .item(id)
        .unwrap()
        .mesh_stack
        .as_ref()
        .unwrap()
        .ops[0]
        .id;
    let key = ChannelKey::new(id, &format!("op{op}.strength"));
    let mut channel = keyed.scene.animation.channels[&key].clone();
    let first = text.find("    { MorphAmountEnvelope").unwrap();
    let end = text.find("    MorphAmountValue").unwrap();
    let mut flat = text.clone();
    flat.replace_range(first..end, "");
    let flat = flat.replace('\n', "\r\n");
    fs::write(&path, &flat).unwrap();
    let original = read_layout_2025(flat.as_bytes(), &path).unwrap();
    let mut scene = reopen(&original.scene);
    scene.select_item(Some(id));
    assert!(!scene.animation.is_animated(&key));
    channel.rest = 0.125;
    scene.animation.channels.insert(key.clone(), channel);
    animation::repose(&mut scene);
    let target = dir.path().join("new curve.lws");
    assert_eq!(save_rig_copy(&scene, &path, &target).unwrap().morphs, 1);
    let output = fs::read_to_string(&target).unwrap();
    assert_eq!(
        output,
        text.replace("MorphAmountValue 0", "MorphAmountValue 0.125")
            .replace('\n', "\r\n")
    );
    let after = read_layout_2025(output.as_bytes(), &target).unwrap();
    let mut reopened = reopen(&after.scene);
    assert_eq!(animation::read(&reopened, &key), Some(0.5));
    assert_eq!(reopened.animation.channels[&key].rest, 0.125);
    reopened.animation.channels.remove(&key);
    reopened.select_item(Some(id));
    let blocked = dir.path().join("delete curve.lws");
    assert!(save_rig_copy(&reopened, &target, &blocked).is_err());
    assert!(!blocked.exists());
}

#[test]
fn mixed_amount_and_partial_chains_remain_source_controlled() {
    let (dir, path, text) = fixture();
    let mixed = text.replace("Key 1 1 3", "Key 1 1 4");
    fs::write(&path, &mixed).unwrap();
    let shot = read_layout_2025(mixed.as_bytes(), &path).unwrap();
    let mut scene = shot.scene;
    let id = shot.items[&0x10000001];
    scene.select_item(Some(id));
    let op = scene.item(id).unwrap().mesh_stack.as_ref().unwrap().ops[0].id;
    let key = ChannelKey::new(id, &format!("op{op}.strength"));
    scene.animation.channels.get_mut(&key).unwrap().curve.keys[1].value = 0.25;
    animation::repose(&mut scene);
    let blocked = dir.path().join("changed mixed.lws");
    assert!(
        save_rig_copy(&scene, &path, &blocked)
            .unwrap_err()
            .contains("Mixed")
    );
    assert!(!blocked.exists());
    let incomplete = text.replace(
        "EndBones",
        "AddBone 40010001\nBoneName Other\nParentItem 40000001\nEndBones",
    );
    let after = read_layout_2025(incomplete.as_bytes(), &path).unwrap();
    assert!(after.scene.items.iter().all(|i| !i.is_joint()));
    assert!(
        after
            .notes
            .iter()
            .any(|n| n.contains("Bones") && n.contains("omitted"))
    );
}

fn write_object(path: &std::path::Path, mut data: Vec<u8>) {
    let len = (data.len() - 8) as u32;
    data[4..8].copy_from_slice(&len.to_be_bytes());
    fs::write(path, data).unwrap();
}

#[test]
fn dropped_points_and_corner_weight_overrides_do_not_become_false_bindings() {
    let (dir, path, text) = fixture();
    let base = dir.path().join("base.lwo");
    let bytes = fs::read(&base).unwrap();
    assert_eq!(&bytes[8..12], b"LWO2");
    let mut corner = bytes.clone();
    let row = b"WGHT\x00\x01Weight\x00\x00\x00\x00\x00\x00\x3e\x80\x00\x00";
    corner.extend_from_slice(b"VMAD");
    corner.extend_from_slice(&(row.len() as u32).to_be_bytes());
    corner.extend_from_slice(row);
    write_object(&base, corner);
    let shot = read_layout_2025(text.as_bytes(), &path).unwrap();
    let body = shot.scene.item(shot.items[&0x10000001]).unwrap();
    assert_eq!(body.mesh_stack.as_ref().unwrap().ops.len(), 1);
    assert_eq!(body.mesh.attributes.point_weights["Weight"][&0], 0.5);
    assert!(
        shot.notes
            .iter()
            .any(|n| n.contains("complete point weight"))
    );
    let mut stray = bytes.clone();
    let pos = bytes.windows(4).position(|v| v == b"PNTS").unwrap() + 4;
    let size = u32::from_be_bytes(bytes[pos..pos + 4].try_into().unwrap());
    let end = pos + 4 + size as usize;
    stray[pos..pos + 4].copy_from_slice(&(size + 12).to_be_bytes());
    stray.splice(end..end, [0; 12]);
    write_object(&base, stray);
    let shot = read_layout_2025(text.as_bytes(), &path).unwrap();
    let owner = shot.scene.item(shot.items[&0x10000001]).unwrap();
    assert_eq!(owner.mesh_stack.as_ref().unwrap().ops.len(), 1);
    assert!(
        shot.notes
            .iter()
            .any(|n| n.contains("unused source points"))
    );
}

#[test]
fn opaque_bone_motion_preserves_keyed_pose_but_blocks_return() {
    let (dir, path, text) = fixture();
    let modified = text.replace(
        "BoneMotion",
        "Plugin ItemMotionHandler 1 Custom\nAddBone 40000009\nEndPlugin\nBoneMotion",
    );
    fs::write(&path, &modified).unwrap();
    let shot = read_layout_2025(modified.as_bytes(), &path).unwrap();
    assert_eq!(shot.scene.items.iter().filter(|i| i.is_joint()).count(), 1);
    let mut scene = shot.scene;
    let joint = shot.items[&0x40000001];
    scene.select_item(Some(joint));
    scene.item_mut(joint).unwrap().transform.translation.x += 0.5;
    let target = dir.path().join("no opaque edit.lws");
    assert!(save_rig_copy(&scene, &path, &target).is_err());
    assert!(!target.exists());
    for suffix in [
        "AddBone 40000001\nEndBones",
        "EndBones\nAddBone 40010001\nEndBones",
    ] {
        let extra = text.replace("EndBones", suffix);
        assert!(read_layout_2025(extra.as_bytes(), &path).is_err());
    }
}

#[test]
fn alternating_six_revisions_transfer_only_the_selected_control_and_keep_object_bytes() {
    let (dir, mut path, original) = fixture();
    let base = dir.path().join("base.lwo");
    let saved = fs::read(&base).unwrap();
    let mut expected = original.clone();
    let mut rest_z = 1.;
    let mut peak = 1.;
    for i in 1..=6 {
        let raw = fs::read_to_string(&path).unwrap();
        assert_eq!(raw, expected);
        let shot = read_layout_2025(raw.as_bytes(), &path).unwrap();
        let mut scene = reopen(&shot.scene);
        let joint = shot.items[&0x40000001];
        let body = shot.items[&0x10000001];
        let op = scene.item(body).unwrap().mesh_stack.as_ref().unwrap().ops[0].id;
        let strength = ChannelKey::new(body, &format!("op{op}.strength"));
        let rest = ChannelKey::new(joint, "pos.Z");
        let next_z = 1. + f64::from(i) * 0.125;
        let next_peak = f64::from(i) * 0.125;
        scene.animation.channels.get_mut(&rest).unwrap().rest = -next_z;
        scene
            .animation
            .channels
            .get_mut(&strength)
            .unwrap()
            .curve
            .keys[1]
            .value = next_peak;
        animation::repose(&mut scene);
        // Both controls are edited. Only the selection may cross this revision.
        let bone = i % 2 != 0;
        scene.select_item(Some(if bone { joint } else { body }));
        let next = dir.path().join(format!("revision-{i}.lws"));
        let report = save_rig_copy(&scene, &path, &next).unwrap();
        assert_eq!(report.items, 1);
        assert_eq!(report.rest_vectors, usize::from(bone));
        assert_eq!(report.morphs, usize::from(!bone));
        if bone {
            expected = expected.replace(
                &format!("BoneRestPosition 0 0 {rest_z}"),
                &format!("BoneRestPosition 0 0 {next_z}"),
            );
            rest_z = next_z;
        } else {
            expected =
                expected.replace(&format!("Key {peak} 1 3"), &format!("Key {next_peak} 1 3"));
            peak = next_peak;
        }
        let after = fs::read_to_string(&next).unwrap();
        assert_eq!(after, expected);
        let reloaded = reopen(&read_layout_2025(after.as_bytes(), &next).unwrap().scene);
        assert_eq!(reloaded.animation.channels[&rest].rest, -rest_z);
        assert_eq!(
            reloaded.animation.channels[&strength].curve.keys[1].value,
            peak
        );
        assert_eq!(fs::read_to_string(&path).unwrap(), raw);
        assert_eq!(fs::read(&base).unwrap(), saved);
        path = next;
    }
    assert_eq!(
        fs::read_to_string(dir.path().join("sample.lws")).unwrap(),
        original
    );
}
