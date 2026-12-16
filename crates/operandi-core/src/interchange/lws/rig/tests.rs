use super::*;
use crate::animation::{evaluate_at, repose};
use crate::interchange::lws::{layout_item_id, read_layout_2025};
use std::{fs, path::Path};

// Allow the source SDK's single precision, including two composed rotations.
pub(super) const SDK_EPS: f64 = 1e-6;

fn world(scene: &Scene, joint: u64) -> DVec3 {
    scene.world_matrix(joint).unwrap().w_axis.truncate()
}

pub(super) fn reopen(scene: &Scene) -> Scene {
    let encoded = crate::persistence::encode(scene).unwrap();
    crate::persistence::decode(&encoded).unwrap()
}

pub(super) fn generated() -> String {
    let channels: String = [0., 0., 0.5, 0.25, 0., 0., 1., 1., 1.]
        .into_iter()
        .enumerate()
        .map(|(index, v)| {
            format!("Channel {index}\n{{ Envelope\n  1\n  Key {v} 0 3 0 0 0 0 0 0\n  Behaviors 1 1\n}}\n")
        })
        .collect();
    format!(
        "LWSC\n8\nAddNullObject 10000001 Root\nAddBone 40000001\nBoneName Root\nBoneType 0\nBoneActive 0\nBoneRestLength 0.4\nBoneRestPosition 0 0 1\nBoneRestDirection 15 0 0\nParentItem 10000001\nRotationOrder 3\nBoneMotion\nNumChannels 9\n{channels}EndBones\n"
    )
}

#[test]
fn setup_is_distinct_from_static_motion_after_reopen() {
    let data = generated();
    let shot = read_layout_2025(data.as_bytes(), Path::new("rig.lws")).unwrap();
    let joint = shot.items[&0x40000001];
    let mut scene = reopen(&shot.scene);
    let before = scene.world_matrix(joint).unwrap();
    let bind = crate::skin::setup_world(&scene, joint).unwrap();
    assert_eq!(before.w_axis.truncate(), -0.5 * DVec3::Z);
    assert_eq!(bind.w_axis.truncate(), -DVec3::Z);
    assert_eq!(scene.item(joint).unwrap().transform.rotation.y, -0.25);
    scene.animation.setup = true;
    repose(&mut scene);
    assert_eq!(scene.world_matrix(joint).unwrap(), bind);
    assert_eq!(
        scene.item(joint).unwrap().transform.rotation.y,
        -15f64.to_radians()
    );
    scene.animation.setup = false;
    repose(&mut scene);
    assert_eq!(scene.world_matrix(joint).unwrap(), before);
}

#[test]
fn ambiguous_and_incomplete_bindings_never_create_partial_skin() {
    let data = generated();
    for (from, to) in [
        ("ParentItem 10000001", "ParentItem 40000001"),
        ("ParentItem 10000001", "ParentItem 10000002"),
        (
            "BoneRestLength 0.4",
            "BoneRestLength 0.4\nBoneRestLength 0.4",
        ),
        ("BoneRestDirection 15", "BoneRestDirection NaN"),
        ("BoneActive 0", "BoneActive 2"),
        ("BoneActive 0", "BoneActive 0\nHController 1\nHController 2"),
        ("AddBone 40000001", "AddBone 10000001"),
        ("Key 0.25", "Key inf"),
    ] {
        let edited = data.replace(from, to);
        assert!(
            read_layout_2025(edited.as_bytes(), Path::new("bad.lws")).is_err(),
            "{from}"
        );
    }
    for (from, to) in [
        ("BoneType 0", "BoneType 1"),
        ("EndBones", ""),
        (
            "BoneRestLength 0.4",
            "PivotPosition 1 0 0\nBoneRestLength 0.4",
        ),
    ] {
        let edited = data.replace(from, to);
        let shot = read_layout_2025(edited.as_bytes(), Path::new("bad.lws")).unwrap();
        assert_eq!(shot.items.len(), 1);
        assert!(shot.notes.iter().any(|note| note.contains("omitted")));
    }
}

#[test]
#[ignore = "Set OPERANDI_LWS_BONES to the private generated Rig, its objects and samples.log"]
fn generated_rig_solves_from_the_goal_after_native_reopen() {
    let dir = std::path::PathBuf::from(std::env::var_os("OPERANDI_LWS_BONES").unwrap());
    let path = dir.join("Rig.lws");
    let original = fs::read(&path).unwrap();
    let shot = read_layout_2025(&original, &path).unwrap();
    assert!(shot.notes.iter().any(|n| n.contains("IK")));
    let [owner, goal, upper, lower, tip] =
        [0x10000000, 0x10000001, 0x40000000, 0x40010000, 0x40020000].map(|id| shot.items[&id]);
    let scene = reopen(&shot.scene);
    for (joint, parent, name, z, length) in [
        (upper, owner, "Upper", 0., 0.5),
        (lower, upper, "Lower", -0.5, 0.5),
        (tip, lower, "Tip", -1., 0.1),
    ] {
        let item = scene.item(joint).unwrap();
        assert!(item.is_joint());
        assert_eq!(item.name, name);
        assert_eq!(item.parent, Some(parent));
        assert_eq!(
            layout_item_id(item),
            layout_item_id(shot.scene.item(joint).unwrap())
        );
        let tag = item
            .common
            .extras
            .tags
            .iter()
            .find(|t| t.kind == TAG)
            .unwrap();
        let info: serde_json::Value = serde_json::from_str(&tag.value).unwrap();
        assert_eq!(info["length"].as_f64(), Some(length));
        let setup = crate::skin::setup_world(&scene, joint).unwrap();
        assert_eq!(setup.w_axis.truncate(), DVec3::Z * z);
        assert_eq!(DMat3::from_mat4(setup), DMat3::IDENTITY);
    }
    let mut seen = BTreeSet::new();
    let mut max_error: f64 = 0.;
    for line in fs::read_to_string(dir.join("samples.log")).unwrap().lines() {
        let (name, frame, points): (String, i64, [[f64; 3]; 4]) =
            serde_json::from_str(line).unwrap();
        if name != "Rig.lws" {
            continue;
        }
        seen.insert(frame);
        let [target, a, b, c] = points.map(|[x, y, z]| DVec3::new(x, y, -z));
        let editor = crate::Editor {
            scene: evaluate_at(&scene, scene.time.rate.tick_of(frame)).into_owned(),
            ..Default::default()
        };
        let posed = editor.evaluated(crate::evaluate::Purpose::Final);
        assert!(world(&posed, tip).distance(world(&posed, goal)) < 1e-10);
        for (id, expected) in [(goal, target), (upper, a), (lower, b), (tip, c)] {
            let delta = (world(&posed, id) - expected).abs().max_element();
            let tolerance = if id == goal {
                SDK_EPS
            } else {
                super::captures::IK_POSITION_EPS
            };
            assert!(delta < tolerance, "frame {frame} item {id} error {delta}");
            max_error = max_error.max(delta);
        }
    }
    assert_eq!(seen, BTreeSet::from([0, 6, 12, 24]));
    eprintln!("Rig goal-only solve max error {max_error} m");
    assert_eq!(fs::read(path).unwrap(), original);
}
