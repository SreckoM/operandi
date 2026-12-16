//! Generated, fixture-free checks for the native rig, bake and failure paths.
use super::tests::reopen;
use crate::animation::{self, ChannelKey, TRANSFORM_CHANNELS};
use crate::interchange::lws::{self, read_layout_2025, save_layout_copy, save_rig_copy};
use crate::{Command, Editor, Scene, evaluate::Purpose, interchange::IoOptions, time_tick::Tick};
use glam::{DMat4, DVec3};
use std::{fs, path::Path};

const GOAL: u32 = 0x10000001;
const JOINTS: [u32; 3] = [0x40000000, 0x40010000, 0x40020000];
// Double-precision matrix composition and the native bake's angle cleaning.
const EPS: f64 = 1e-10;

fn motion(kind: &str, position: [f64; 3], animated: bool) -> String {
    let mut text = format!("{kind}Motion\nNumChannels 9\n");
    for (index, value) in position
        .into_iter()
        .chain([0., 0., 0., 1., 1., 1.])
        .enumerate()
    {
        let keys = if animated && index == 0 {
            "  2\n  Key 0.2 0 3 0 0 0 0 0 0\n  Key 0.6 1 3 0 0 0 0 0 0\n".into()
        } else {
            format!("  1\n  Key {value} 0 3 0 0 0 0 0 0\n")
        };
        text.push_str(&format!(
            "Channel {index}\n{{ Envelope\n{keys}  Behaviors 1 1\n}}\n"
        ));
    }
    text.push_str(
        "RotationOrder 3\nGoalStrength 1\nIKFKBlending 0\nIKInitialState 0\nUseIKChainValues 1\n",
    );
    text
}

pub(super) fn chain(aim: bool) -> String {
    let mut text = "LWSC\n8\nFirstFrame 0\nLastFrame 24\nCurrentFrame 6\nFramesPerSecond 24\nAddNullObject 10000000 Root\n".to_string();
    text.push_str(&motion("Object", [0.; 3], false));
    for (i, name) in ["Upper", "Lower", "Tip"].into_iter().enumerate() {
        let parent = [0x10000000, JOINTS[0], JOINTS[1]][i];
        let z = if i == 0 { 0. } else { 0.5 };
        text.push_str(&format!("AddBone {:08X}\nBoneName {name}\nBoneType 0\nBoneActive 0\nBoneRestLength 0.5\nBoneRestPosition 0 0 {z}\nBoneRestDirection 0 0 0\nParentItem {parent:08X}\n", JOINTS[i]));
        text.push_str(&motion("Bone", [0., 0., z], false));
        text.push_str(match (aim, i) {
            (true, 0) => "HController 1\nPController 1\nTargetItem 10000001\n",
            (true, _) => "",
            (false, 2) => {
                "GoalObject 10000001\nFullTimeIK 1\nGoalObjective 0\nIKSoft 0\nIKSoftDistType 0\n"
            }
            _ => "HController 3\n",
        });
    }
    text.push_str("EndBones\nAddNullObject 10000001 Goal\n");
    text.push_str(&motion(
        "Object",
        [0.2, if aim { 0.25 } else { 0. }, 0.6],
        true,
    ));
    text
}

fn pose(scene: &Scene, t: Tick) -> Scene {
    let editor = Editor {
        scene: animation::evaluate_at(scene, t).into_owned(),
        ..Editor::default()
    };
    editor.evaluated(Purpose::Final).into_owned()
}

#[test]
fn shot_review_checks_combined_goal_and_owner_before_receiving() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("Before.lws");
    let path = dir.path().join("Changed goal.lws");
    let data = chain(false);
    let changed = data.replace("Key 0.2 0 3", "Key 0.05 0 3");
    fs::write(&source, &data).unwrap();
    fs::write(&path, &changed).unwrap();
    let shot = read_layout_2025(data.as_bytes(), &source).unwrap();
    let (owner, goal) = (shot.items[&0x10000000], shot.items[&GOAL]);
    let mut editor = Editor {
        scene: reopen(&shot.scene),
        ..Editor::default()
    };
    editor.scene.select_item(Some(goal));
    // Both inputs are individually valid. A goal starting at X=.05
    // crosses the local owner's X=.1, breaking the heading-plane proof.
    editor
        .scene
        .item_mut(owner)
        .unwrap()
        .transform
        .translation
        .x = 0.1;
    let before = editor.scene.clone();
    let review = lws::ShotReview::check(&editor, &path).unwrap();
    let error = review
        .apply(&mut editor, &path, "", "animation", false)
        .unwrap_err();
    assert!(error.contains("supported space"), "{error}");
    assert_eq!(editor.scene, before);
    editor
        .scene
        .item_mut(owner)
        .unwrap()
        .transform
        .translation
        .x = -0.1;
    let review = lws::ShotReview::check(&editor, &path).unwrap();
    review
        .apply(&mut editor, &path, "", "animation", false)
        .unwrap();
    let key = ChannelKey::new(goal, "pos.X");
    assert_eq!(
        editor.scene.animation.channels[&key].curve.keys[0].value,
        0.05
    );
    assert_eq!(fs::read_to_string(&source).unwrap(), data);
    assert_eq!(fs::read_to_string(&path).unwrap(), changed);
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 2);
}

fn expected(x: f64, aim: bool) -> [DMat4; 3] {
    let z = 0.6;
    let h = x.atan2(z);
    let (root, mid) = if aim {
        (
            DMat4::from_rotation_y(h) * DMat4::from_rotation_x(-0.25_f64.atan2(x.hypot(z))),
            DMat4::IDENTITY,
        )
    } else {
        // Equal half-metre links. Use the positive lower-heading branch.
        let angle = x.hypot(z).acos();
        (
            DMat4::from_rotation_y(h - angle),
            DMat4::from_rotation_y(2. * angle),
        )
    };
    let offset = DMat4::from_translation(DVec3::Z * 0.5);
    let middle = root * offset * mid;
    [root, middle, middle * offset]
}

#[test]
fn target_and_two_bone_use_native_axes_setup_and_subframe_motion() {
    for aim in [false, true] {
        let data = chain(aim);
        for up_axis in 0..3 {
            let turn = IoOptions {
                up_axis,
                ..Default::default()
            }
            .file_to_scene();
            let f = lws::to_lw(turn.transpose());
            let shot = lws::read(data.as_bytes(), Path::new("shot.lws"), turn, true).unwrap();
            assert_eq!(shot.scene.animation.rig.pieces.len(), 1, "{:?}", shot.notes);
            let joints = JOINTS.map(|id| shot.items[&id]);
            let mut scene = reopen(&shot.scene);
            for seconds in [0., 0.125, 0.25, 0.4375, 0.8125, 1.] {
                let shown = pose(&scene, Tick::from_seconds(seconds));
                for (joint, reference) in joints.into_iter().zip(expected(0.2 + 0.4 * seconds, aim))
                {
                    let world = f * shown.world_matrix(joint).unwrap() * f.inverse();
                    assert!(
                        world.abs_diff_eq(reference, EPS),
                        "{aim} {up_axis} {world:?} {reference:?}"
                    );
                }
            }
            scene.animation.setup = true;
            animation::repose(&mut scene);
            let setup = pose(&scene, scene.time.current);
            for id in joints {
                assert!(
                    setup
                        .world_matrix(id)
                        .unwrap()
                        .abs_diff_eq(crate::skin::setup_world(&scene, id).unwrap(), EPS)
                );
            }
            scene.animation.setup = false;
            animation::repose(&mut scene);
            assert_eq!(scene, shot.scene);
        }
    }
}

#[test]
fn refuse_ambiguous_controls_and_retain_complete_unsupported_chains_as_keys() {
    let source = chain(false);
    let path = Path::new("controls.lws");
    for (from, to) in [
        ("GoalObject 10000001", "GoalObject 0\nGoalObject 10000001"),
        ("FullTimeIK 1", "FullTimeIK 2"),
        ("GoalObjective 0", "GoalObjective 0\nGoalObjective 0"),
        ("IKSoft 0", "IKSoft NaN"),
    ] {
        let changed = source.replacen(from, to, 1);
        assert!(read_layout_2025(changed.as_bytes(), path).is_err(), "{to}");
    }
    for (from, to) in [
        ("FullTimeIK 1", "FullTimeIK 0"),
        ("GoalObjective 0", "GoalObjective 1"),
        ("GoalObject 10000001", "GoalObject 10000002"),
        ("GoalObject 10000001", "GoalObject 40010000"),
        ("HController 3", "HController 3\nPLimits 0 0"),
        ("HController 3", "HController 3\nPController 3"),
        (
            "UseIKChainValues 1\nHController 3",
            "UseIKChainValues 0\nHController 3",
        ),
        (
            "HController 3",
            "HController 3\nPlugin ItemMotionHandler 1 unknown\nEndPlugin",
        ),
        (
            "HController 3",
            "HController 3\n{ Unknown\n  GoalObject 10000001\n}",
        ),
        ("IKSoft 0", "IKSoft 1"),
        ("IKSoftDistType 0", "IKSoftDistType 0\nIKGoalLimits 1"),
        (
            "GoalStrength 1\nIKFKBlending 0\nIKInitialState 0\nUseIKChainValues 1\nHController",
            "GoalStrength 0.5\nIKFKBlending 0\nIKInitialState 0\nUseIKChainValues 1\nHController",
        ),
        (
            "IKFKBlending 0\nIKInitialState 0\nUseIKChainValues 1\nGoalObject",
            "IKFKBlending 0.5\nIKInitialState 0\nUseIKChainValues 1\nGoalObject",
        ),
        ("BoneRestLength 0.5", "BoneRestLength 0"),
        (
            "Goal\nObjectMotion",
            "Goal\nParentItem 40000000\nObjectMotion",
        ),
        ("Goal\nObjectMotion", "Goal\nHController 3\nObjectMotion"),
        (
            "Goal\nObjectMotion",
            "Goal\nPlugin ItemMotionHandler 1 unknown\nEndPlugin\nObjectMotion",
        ),
        (
            "Goal\nObjectMotion",
            "Goal\nPivotPosition 1 0 0\nObjectMotion",
        ),
        ("Key 0.6 1 3", "Key -0.2 1 3"),
        (
            "Key 0.2 0 3 0 0 0 0 0 0\n  Key 0.6 1 3",
            "Key 0.2 0 1 0 0 0 0 -5 0\n  Key 0.6 1 1",
        ),
        ("Key 0.6 0 3", "Key -0.6 0 3"),
    ] {
        let changed = source.replacen(from, to, 1);
        assert_ne!(changed, source);
        let shot = read_layout_2025(changed.as_bytes(), path).unwrap();
        assert!(shot.scene.animation.rig.pieces.is_empty(), "{to}");
        assert_eq!(shot.scene.items.iter().filter(|i| i.is_joint()).count(), 3);
        assert!(shot.notes.iter().any(|n| n.contains("keyed motion only")));
        assert_eq!(shot.source, changed.as_bytes());
    }
}

#[test]
fn imported_solver_is_remapped_and_a_middle_joint_bakes_the_whole_chain() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("bake.lws");
    let source = chain(false);
    fs::write(&path, &source).unwrap();
    let mut editor = Editor::default();
    let occupied = editor
        .scene
        .add_group_locator_named(Some("Existing".into()))
        .unwrap();
    let mut before = editor.scene.clone();
    editor.import_into(&path).unwrap();
    let original = editor.scene.clone();
    let p = &original.animation.rig.pieces[0];
    let joints = crate::ik_commands::chain(&original, p);
    assert_eq!(joints.len(), 3);
    assert!(joints.iter().all(|&id| id != occupied));
    assert_eq!(original.item(p.targets[0]).unwrap().name, "Goal");
    let command = |id| format!("operandi.rig.bake items:{id} start:0 end:24");
    crate::command_line::run_line(&mut editor, &command(joints[1]))
        .unwrap()
        .unwrap();
    let baked = editor.scene.clone();
    let piece = &baked.animation.rig.pieces[0];
    assert_eq!(piece.num("blend"), 0.);
    for &id in &joints {
        for name in TRANSFORM_CHANNELS {
            let key = ChannelKey::new(id, name);
            let curve = &baked.animation.channels[&key];
            assert_eq!(curve.curve.keys.len(), 25);
            assert_eq!(original.animation.channels[&key].rest, curve.rest);
        }
    }
    let after = reopen(&baked);
    for f in 0..=24 {
        let time = original.time.rate.tick_of(f);
        let wanted = pose(&original, time);
        let shown = pose(&after, time);
        for &id in &joints {
            assert!(
                wanted
                    .world_matrix(id)
                    .unwrap()
                    .abs_diff_eq(shown.world_matrix(id).unwrap(), EPS)
            );
        }
    }
    editor.dispatch(Command::Undo).unwrap();
    assert_eq!(editor.scene, original);
    editor.dispatch(Command::Undo).unwrap();
    before.time.current = original.time.current;
    assert_eq!(editor.scene, before);
    editor.dispatch(Command::Redo).unwrap();
    editor.dispatch(Command::Redo).unwrap();
    assert_eq!(editor.scene, baked);
    assert_eq!(fs::read_to_string(path).unwrap(), source);
}

#[test]
fn only_the_goal_can_be_returned_and_original_ik_controls_stay_intact() {
    let dir = tempfile::tempdir().unwrap();
    let source = chain(false);
    let path = dir.path().join("base.lws");
    let out = dir.path().join("new.lws");
    fs::write(&path, &source).unwrap();
    let shot = read_layout_2025(source.as_bytes(), &path).unwrap();
    let mut scene = reopen(&shot.scene);
    for joint in JOINTS {
        scene.select_item(Some(shot.items[&joint]));
        assert!(
            save_rig_copy(&scene, &path, &out)
                .unwrap_err()
                .contains("IK")
        );
        assert!(!out.exists());
    }
    let id = shot.items[&GOAL];
    scene.select_item(Some(id));
    let key = ChannelKey::new(id, "pos.X");
    let keys = &mut scene.animation.channels.get_mut(&key).unwrap().curve.keys;
    keys[0].value = 0.25;
    keys[1].value = 0.65;
    animation::repose(&mut scene);
    let report = save_layout_copy(&scene, &path, &out).unwrap();
    assert_eq!((report.items, report.channels), (1, 1));
    let edited = fs::read_to_string(&out).unwrap();
    assert_eq!(
        edited,
        source
            .replace("Key 0.2 0 3", "Key 0.25 0 3")
            .replace("Key 0.6 1 3", "Key 0.65 1 3")
    );
    assert!(save_layout_copy(&scene, &path, &out).is_err());
    let reopened = read_layout_2025(edited.as_bytes(), &out).unwrap();
    let shown = pose(&reopened.scene, Tick::ZERO);
    let tip = shown.world_matrix(reopened.items[&JOINTS[2]]).unwrap();
    assert!((tip.w_axis.x - 0.25).abs() < EPS);
    assert_eq!(fs::read_to_string(path).unwrap(), source);
}

#[test]
#[ignore = "Set OPERANDI_LWS_CONTROLS to the generated lead-09 folder's parent"]
fn goal_copy_recreates_the_independent_layout_input_byte_for_byte() {
    let folder = std::path::PathBuf::from(std::env::var_os("OPERANDI_LWS_CONTROLS").unwrap())
        .join("lead-09");
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("base.lws");
    let out = dir.path().join("14-goal.lws");
    let source = fs::read(folder.join("base.lws")).unwrap();
    fs::write(&path, &source).unwrap();
    let shot = read_layout_2025(&source, &path).unwrap();
    let mut scene = reopen(&shot.scene);
    let goal = shot.items[&GOAL];
    let key = ChannelKey::new(goal, "pos.X");
    scene.select_item(Some(goal));
    for k in &mut scene.animation.channels.get_mut(&key).unwrap().curve.keys {
        k.value += 0.05;
    }
    animation::repose(&mut scene);
    let report = save_layout_copy(&scene, &path, &out).unwrap();
    assert_eq!((report.items, report.channels), (1, 1));
    assert!(fs::read(out).unwrap() == fs::read(folder.join("14-goal.lws")).unwrap());
    assert_eq!(fs::read(path).unwrap(), source);
}

#[test]
fn goal_copy_is_blocked_if_it_would_drop_the_solve_on_reopen() {
    let dir = tempfile::tempdir().unwrap();
    let source = chain(false);
    let path = dir.path().join("base.lws");
    let out = dir.path().join("changed.lws");
    fs::write(&path, &source).unwrap();
    let shot = read_layout_2025(source.as_bytes(), &path).unwrap();
    let mut scene = reopen(&shot.scene);
    let id = shot.items[&GOAL];
    scene.select_item(Some(id));
    scene.item_mut(id).unwrap().transform.translation.y = 0.1;
    let err = save_layout_copy(&scene, &path, &out).unwrap_err();
    assert!(err.contains("supported space"), "{err}");
    assert!(!out.exists());
    assert_eq!(fs::read_to_string(path).unwrap(), source);
}
