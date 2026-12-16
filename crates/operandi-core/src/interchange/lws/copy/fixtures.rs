//! Captured inputs are read-only. File operations use private, temporary copies.
use super::*;
use crate::interchange::{self, ExportFormat, IoOptions, set_io_options};
use crate::{Mesh, MeshSlot};
use std::fs;

#[test]
#[ignore = "Set OPERANDI_LWS_2025_RIG to the generated Rig.lws beside Combined and Compare-Body"]
fn layout_2025_object_checkpoints_preserve_geometry_and_unselected_motion() {
    let rig = PathBuf::from(std::env::var_os("OPERANDI_LWS_2025_RIG").unwrap());
    for (name, count) in [("Compare-Body.lws", 1), ("Combined.lws", 2)] {
        let path = rig.with_file_name(name);
        let source = fs::read(&path).unwrap();
        let shot = read_layout_2025(&source, &path).unwrap();
        assert_eq!(shot.dependencies.len(), count);
        assert_eq!(shot.scene.time.current_frame(), 6);
        let body = shot.items[&0x10000000];
        let native = crate::persistence::encode(&shot.scene).unwrap();
        let mut scene = crate::persistence::decode(&native).unwrap();
        assert_eq!(layout_item_id(scene.item(body).unwrap()), Some(0x10000000));
        assert_eq!(scene.item_pivot(body).unwrap(), DVec3::X);
        let item = scene.item(body).unwrap();
        assert_eq!(item.parent, None);
        assert_eq!(item.mesh.vertices.len(), 4);
        assert_eq!(item.mesh.vertices[0], DVec3::ZERO);
        let point = |s: &Scene, id| {
            s.world_matrix(id)
                .unwrap()
                .transform_point3(s.item(id).unwrap().mesh.vertices[0])
        };
        assert_eq!(point(&scene, body), DVec3::ZERO);
        if count == 2 {
            let goal = shot.items[&0x10000001];
            // The Phase 0 SDK measurement is rounded to six decimal places.
            assert!((scene.item(goal).unwrap().transform.translation.x - 0.386219).abs() < 1e-6);
            let target = shot.items[&0x10000002];
            assert_eq!(scene.item_pivot(target).unwrap(), DVec3::X);
            assert_eq!(point(&scene, target), -DVec3::Z);
            assert!(!MeshSlot::same(
                &item.mesh,
                &scene.item(target).unwrap().mesh
            ));
        }
        // At frame zero the combined shot's goal X is only 0.15 m.
        // Moving the owner right by 0.375 m would cross the IK pole.
        // Exercise the real file guard, then move left by the same distance.
        let travel = if count == 2 {
            assert!(!shot.scene.animation.rig.pieces.is_empty());
            reject_owner_crossing(&path, &source, &scene, body);
            -0.375
        } else {
            0.375
        };
        scene.item_mut(body).unwrap().transform.translation.x += travel;
        let (bytes, report) = stage(&shot, &scene, &[body]).unwrap();
        assert_eq!((report.items, report.channels, report.pivots), (1, 1, 0));
        let original: Vec<_> = source.split_inclusive(|b| *b == b'\n').collect();
        let edited: Vec<_> = bytes.split_inclusive(|b| *b == b'\n').collect();
        assert_eq!(original.len(), edited.len());
        let mut changes = 0;
        for (i, (a, b)) in original.iter().zip(&edited).enumerate() {
            if a != b {
                assert!(shot.slots[&0x10000000].envelopes[&0].contains(&i));
                let expected = std::str::from_utf8(a).unwrap().replacen(
                    "Key 1 ",
                    &format!("Key {} ", 1. + travel),
                    1,
                );
                assert_eq!(*b, expected.as_bytes());
                changes += 1;
            }
        }
        assert_eq!(changes, 1);
        let after = read_layout_2025(&bytes, &path).unwrap();
        assert_eq!(after.dependencies, shot.dependencies);
        assert_eq!(after.items, shot.items);
        assert_eq!(
            after.scene.animation.channels,
            shot.scene.animation.channels
        );
        assert_eq!(
            after.scene.animation.rig.pieces,
            shot.scene.animation.rig.pieces
        );
        assert_eq!(point(&after.scene, body), DVec3::X * travel);
        for &id in shot.items.values() {
            assert_eq!(
                after.scene.world_matrix(id).unwrap(),
                scene.world_matrix(id).unwrap()
            );
        }
        assert_eq!(fs::read(&path).unwrap(), source);
        for (path, hash) in &shot.dependencies {
            assert_eq!(&digest(&fs::read(path).unwrap()), hash);
        }
    }
}

fn reject_owner_crossing(path: &Path, source: &[u8], scene: &Scene, body: u64) {
    let dir = tempfile::tempdir().unwrap();
    let original = dir.path().join("original.lws");
    let target = dir.path().join("changed.lws");
    fs::write(&original, source).unwrap();
    for name in ["Wired.lwo", "MorphTarget.lwo"] {
        fs::copy(path.with_file_name(name), dir.path().join(name)).unwrap();
    }
    let mut moved = scene.clone();
    moved.select_item(Some(body));
    moved.item_mut(body).unwrap().transform.translation.x += 0.375;
    let err = save_layout_copy(&moved, &original, &target).unwrap_err();
    assert!(err.contains("supported space"), "{err}");
    assert!(!target.exists());
    assert_eq!(fs::read(original).unwrap(), source);
}

#[test]
fn instance_copy_uses_the_original_axis_and_preserves_nested_world_placement() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("shot.lws");
    let object = dir.path().join("body.lwo");
    let target = dir.path().join("sibling.lws");
    let mut mesh = Scene::default();
    mesh.new_mesh_named(Some("Body".into())).unwrap();
    mesh.items[0].mesh = Mesh::box_mesh(DVec3::ZERO, DVec3::ONE, 1).unwrap().into();
    interchange::export(&object, &mesh, ExportFormat::Lwo).unwrap();
    let original = fs::read(&object).unwrap();
    let mut text = String::from(
        "LWSC\n8\nAddNullObject 10000000 Root\nObjectMotion\nNumChannels 1\nChannel 3\n{ Envelope\n1\nKey 0.5 0 0 0 0 0 0 0 0\nBehaviors 1 1\n}\n",
    );
    for (id, parent, z) in [(1, 0, 4), (2, 1, 5)] {
        text.push_str(&format!("LoadObjectLayer 1 1000000{id} body.lwo\nObjectMotion\nNumChannels 1\nChannel 2\n{{ Envelope\n1\nKey {z} 0 0 0 0 0 0 0 0\nBehaviors 1 1\n}}\nPivotPosition {id} 0 0\nParentItem 1000000{parent}\n"));
    }
    fs::write(&source, &text).unwrap();
    let old = io_options();
    let options = IoOptions {
        up_axis: 2,
        ..Default::default()
    };
    set_io_options(options.clone());
    let shot = read_layout_2025(text.as_bytes(), &source).unwrap();
    let first = shot.items[&0x10000001];
    let second = shot.items[&0x10000002];
    let native = crate::persistence::encode(&shot.scene).unwrap();
    let mut scene = crate::persistence::decode(&native).unwrap();
    scene.select_item(Some(second));
    scene.item_mut(second).unwrap().transform.translation.y += 1.;
    set_io_options(IoOptions::default());
    assert!(save_layout_copy(&scene, &source, &target).is_err());
    assert!(!target.exists());
    set_io_options(options);
    let report = save_layout_copy(&scene, &source, &target).unwrap();
    assert_eq!((report.items, report.channels), (1, 1));
    let after = interchange::import(&target).unwrap().scene;
    set_io_options(old);
    assert_eq!(fs::read_to_string(&source).unwrap(), text);
    assert_eq!(
        fs::read_to_string(&target).unwrap(),
        text.replace("Key 5 ", "Key 6 ")
    );
    assert_eq!(fs::read(&object).unwrap(), original);
    assert!(MeshSlot::same(
        &after.item(first).unwrap().mesh,
        &after.item(second).unwrap().mesh
    ));
    for id in [first, second] {
        assert_eq!(
            after.world_matrix(id).unwrap(),
            scene.world_matrix(id).unwrap()
        );
        assert_eq!(after.item_pivot(id).unwrap(), scene.item_pivot(id).unwrap());
    }
}

#[test]
fn repeated_quoted_and_absolute_paths_share_only_the_same_resolved_layer() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("scene.lws");
    let destination = dir.path().join("copy.lws");
    let mut mesh = Scene::default();
    mesh.new_mesh_named(Some("Box".into())).unwrap();
    mesh.items[0].mesh = Mesh::box_mesh(DVec3::ZERO, DVec3::ONE, 1).unwrap().into();
    for name in ["first", "second"] {
        fs::create_dir(dir.path().join(name)).unwrap();
        let object = dir.path().join(name).join("body.lwo");
        interchange::export(&object, &mesh, ExportFormat::Lwo).unwrap();
        mesh.items[0].mesh.vertices[0].x += 2.;
    }
    let absolute = dir
        .path()
        .join("first/body.lwo")
        .to_string_lossy()
        .replace('\\', "/");
    let mut text = String::from("LWSC\n8\n");
    for (i, name) in [
        "first/body.lwo",
        "\"first/body.lwo\"",
        absolute.as_str(),
        "second/body.lwo",
    ]
    .into_iter()
    .enumerate()
    {
        text.push_str(&format!("LoadObjectLayer 1 1000000{i} {name}\nObjectMotion\nNumChannels 1\nChannel 0\n{{ Envelope\n1\nKey {i} 0 0 0 0 0 0 0 0\nBehaviors 1 1\n}}\n"));
    }
    fs::write(&source, &text).unwrap();
    let original = read_layout_2025(text.as_bytes(), &source).unwrap();
    assert_eq!(original.dependencies.len(), 2);
    let mut opened = interchange::import(&source).unwrap().scene;
    for scene in [&original.scene, &opened] {
        assert_eq!(scene.items.len(), 4);
        for i in [1, 2] {
            assert!(MeshSlot::same(&scene.items[0].mesh, &scene.items[i].mesh));
            assert_ne!(scene.items[0].id, scene.items[i].id);
        }
        assert!(!MeshSlot::same(&scene.items[0].mesh, &scene.items[3].mesh));
        assert_eq!(
            scene.items[3].mesh.vertices[0].x - scene.items[0].mesh.vertices[0].x,
            2.
        );
    }
    opened.select_item(Some(opened.items[2].id));
    opened.items[2].transform.translation.x += 5.;
    let report = save_layout_copy(&opened, &source, &destination).unwrap();
    assert_eq!(report.items, 1);
    assert_eq!(
        fs::read_to_string(&destination).unwrap(),
        text.replace("Key 2 ", "Key 7 ")
    );
    assert_eq!(fs::read_to_string(&source).unwrap(), text);
}
