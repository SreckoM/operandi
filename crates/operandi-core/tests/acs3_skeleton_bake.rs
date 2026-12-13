//! Skeleton Bake through the command registry, using a rig built in the test.
use operandi_core::animation::{self, AnimChannel, ChannelKey};
use operandi_core::character_rig::CharacterRig;
use operandi_core::rig_eval;
use operandi_core::{Command, Editor, Scene, command_line, persistence};

fn run(e: &mut Editor, line: &str) -> operandi_core::Result<()> {
    command_line::run_line(e, line).expect("headless command")?;
    Ok(())
}

fn built() -> (Editor, CharacterRig) {
    let mut e = Editor::default();
    run(&mut e, "operandi.acs.rigAdd height:2 position:1,0,2").unwrap();
    run(&mut e, "operandi.acs.build").unwrap();
    let rig = e.scene.character_rigs()[0].clone();
    (e, rig)
}

fn key(e: &mut Editor, item: u64, name: &str, keys: &[(i64, f64)]) {
    let key = ChannelKey::new(item, name);
    let mut channel = AnimChannel {
        rest: animation::read(&e.scene, &key).unwrap(),
        curve: Default::default(),
    };
    for &(frame, value) in keys {
        channel.curve.set(e.scene.time.rate.tick_of(frame), value);
    }
    e.scene.animation.channels.insert(key, channel);
}

fn baked(scene: &Scene, name: &str, first_new_id: u64) -> u64 {
    let ids: Vec<_> = scene
        .items
        .iter()
        .filter(|i| i.id >= first_new_id && i.is_joint() && i.name == name)
        .map(|i| i.id)
        .collect();
    assert_eq!(ids.len(), 1, "{name}");
    ids[0]
}

#[test]
fn unreal_presets_bake_evaluated_joints_at_three_frames() {
    for preset in ["unrealBiped", "unrealRetargetBiped"] {
        let (mut e, rig) = built();
        let root = rig.controller("root.C.main").unwrap();
        let arm = rig.controller("arm.L.forearm").unwrap();
        key(&mut e, root, "pos.X", &[(2, 0.0), (4, 0.3), (6, -0.1)]);
        key(&mut e, arm, "rot.X", &[(2, 0.0), (4, 0.4), (6, 0.7)]);
        // Bake from Setup, where the motion itself is currently hidden.
        e.scene.animation.setup = true;
        animation::repose(&mut e.scene);
        let original = e.scene.clone();
        let first_id = original.next_id;
        run(
            &mut e,
            &format!(
                "operandi.acs.skeletonBake rig:{} preset:{preset} start:2 end:6",
                rig.root
            ),
        )
        .unwrap();

        let names = [
            ("root.C.main", "root"),
            ("spine.C.root", "pelvis"),
            ("spine.C.vertebra1", "spine_01"),
            ("spine.C.chest", "spine_03"),
            ("leg.L.thigh", "thigh_l"),
            ("shoulder.R.base", "clavicle_r"),
            ("arm.L.forearm", "lowerarm_l"),
            ("arm.L.forearmTwist1", "lowerarm_twist_01_l"),
            ("arm.L.hand", "hand_l"),
            ("index.L.seg3", "index_03_l"),
        ];
        let pairs: Vec<_> = names
            .into_iter()
            .map(|(role, name)| (rig.joint(role).unwrap(), baked(&e.scene, name, first_id)))
            .collect();
        let game_root = pairs[0].1;
        let pelvis = pairs[1].1;
        assert_eq!(e.scene.item(pelvis).unwrap().parent, Some(game_root));
        assert_eq!(e.scene.item(pairs[7].1).unwrap().parent, Some(pairs[6].1));
        assert_eq!(
            e.scene.item(rig.root).unwrap(),
            original.item(rig.root).unwrap()
        );
        assert_eq!(e.scene.animation.rig, original.animation.rig);
        assert!(e.scene.animation.setup);
        assert_eq!(e.scene.time, original.time);
        assert_eq!(e.scene.selected_items(), original.selected_items());

        let rest = original.world_matrix(pairs[4].0).unwrap();
        let exported_rest = e.scene.world_matrix(pairs[4].1).unwrap();
        assert!(!rest.abs_diff_eq(exported_rest, 1e-4), "orientation offset");
        for frame in [2, 4, 6] {
            e.scene.animation.setup = false;
            let tick = e.scene.time.rate.tick_of(frame);
            e.set_current_time(tick, false).unwrap();
            let evaluated = rig_eval::evaluate(&e.scene);
            for &(source, copy) in &pairs {
                let world = evaluated
                    .world
                    .get(&source)
                    .copied()
                    .unwrap_or_else(|| e.scene.world_matrix(source).unwrap());
                let from = world.w_axis.truncate();
                let to = e.scene.world_matrix(copy).unwrap().w_axis.truncate();
                assert!(
                    from.distance(to) < 1e-4,
                    "{preset}, frame {frame}, joint {source}: {from} vs {to}"
                );
            }
        }
        let curve = &e.scene.animation.channels[&ChannelKey::new(game_root, "pos.X")].curve;
        assert_eq!(curve.keys.len(), 5);
        assert!((curve.keys[0].value - curve.keys[2].value).abs() > 0.1);
    }
}

#[test]
fn no_preset_keeps_names_and_skips_terminal_markers() {
    let (mut e, rig) = built();
    let first_id = e.scene.next_id;
    run(&mut e, "operandi.acs.skeletonBake preset:none").unwrap();
    for role in [
        "root.C.main",
        "spine.C.root",
        "leg.L.thigh",
        "arm.R.armTwist1",
    ] {
        let src = e.scene.item(rig.joint(role).unwrap()).unwrap();
        let copy = baked(&e.scene, &src.name, first_id);
        let a = e.scene.world_matrix(src.id).unwrap();
        let b = e.scene.world_matrix(copy).unwrap();
        assert!(a.abs_diff_eq(b, 1e-4), "{role}");
        let curve = &e.scene.animation.channels[&ChannelKey::new(copy, "pos.X")].curve;
        assert_eq!(curve.keys.len(), 2);
        assert_eq!(curve.keys[0].time, e.scene.time.rate.tick_of(0));
        assert_eq!(curve.keys[1].time, e.scene.time.rate.tick_of(1));
    }
    let tip = e.scene.item(rig.joint("arm.L.handTip").unwrap()).unwrap();
    assert!(
        !e.scene
            .items
            .iter()
            .any(|i| i.id >= first_id && i.name == tip.name)
    );
}

#[test]
fn hidden_bind_parent_is_bypassed_without_moving_its_children() {
    let (mut e, rig) = built();
    let spine = rig.joint("spine.C.vertebra1").unwrap();
    e.scene.item_mut(spine).unwrap().visible = false;
    let first_id = e.scene.next_id;
    run(
        &mut e,
        "operandi.acs.skeletonBake preset:unrealBiped start:0 end:0",
    )
    .unwrap();
    let pelvis = baked(&e.scene, "pelvis", first_id);
    let spine2 = baked(&e.scene, "spine_02", first_id);
    assert_eq!(e.scene.item(spine2).unwrap().parent, Some(pelvis));
    let source = rig.joint("spine.C.vertebra2").unwrap();
    let a = e.scene.world_matrix(source).unwrap().w_axis;
    let b = e.scene.world_matrix(spine2).unwrap().w_axis;
    assert!(a.abs_diff_eq(b, 1e-4));
    assert!(
        !e.scene
            .items
            .iter()
            .any(|i| i.id >= first_id && i.name == "spine_01")
    );
}

#[test]
fn invalid_requests_leave_the_scene_as_it_was() {
    let mut empty = Editor::default();
    run(&mut empty, "operandi.acs.rigAdd").unwrap();
    let before = empty.scene.clone();
    assert!(run(&mut empty, "operandi.acs.skeletonBake").is_err());
    assert_eq!(empty.scene, before);

    let (mut e, _) = built();
    let before = e.scene.clone();
    for args in [
        "rig:9999",
        "preset:invalid",
        "start:10 end:9",
        "start:1e99 end:1e99",
    ] {
        assert!(run(&mut e, &format!("operandi.acs.skeletonBake {args}")).is_err());
        assert_eq!(e.scene, before, "{args}");
    }
}

#[test]
fn bake_is_one_undo_step_and_round_trips() {
    let (mut e, rig) = built();
    let root = rig.controller("root.C.main").unwrap();
    key(&mut e, root, "pos.X", &[(-2, 0.0), (3, 0.2)]);
    let first_id = e.scene.next_id;
    run(&mut e, "operandi.acs.skeletonBake preset:unrealBiped").unwrap();
    let copy = baked(&e.scene, "root", first_id);
    let key = ChannelKey::new(copy, "pos.X");
    let baked_channel = e.scene.animation.channels[&key].clone();
    assert_eq!(baked_channel.curve.keys.len(), 6);
    assert_eq!(
        baked_channel.curve.keys[0].time,
        e.scene.time.rate.tick_of(-2)
    );
    e.dispatch(Command::Undo).unwrap();
    assert!(e.scene.item(copy).is_none());
    assert!(!e.scene.animation.channels.contains_key(&key));
    assert!(e.scene.item(root).is_some());
    e.dispatch(Command::Redo).unwrap();
    assert_eq!(e.scene.animation.channels[&key], baked_channel);
    let reopened = persistence::decode(&persistence::encode(&e.scene).unwrap()).unwrap();
    assert_eq!(reopened.animation.channels[&key], baked_channel);
    assert_eq!(
        reopened.item(copy).unwrap().parent,
        e.scene.item(copy).unwrap().parent
    );
}
