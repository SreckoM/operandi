//! Base root motion through the command registry, native persistence and Skeleton Bake.
use glam::{DMat4, DQuat, DVec3};
use operandi_core::animation::{self, AnimChannel, ChannelKey};
use operandi_core::character_rig::{CharacterRig, Side};
use operandi_core::{Command, Editor, Scene, command_line, persistence, rig_eval};

const ROLE: &str = "base.C.rootMotion";
const COUNTER: &str = "base.C.rootMotionCounter";
const MAIN: &str = "root.C.main";
const TOLERANCE: f64 = 1e-6;

fn run(e: &mut Editor, line: &str) -> operandi_core::Result<()> {
    command_line::run_line(e, line).expect("headless command")?;
    Ok(())
}

fn rig(scene: &Scene) -> &CharacterRig {
    &scene.character_rigs()[0]
}

fn new_rig(built: bool) -> Editor {
    let mut e = Editor::default();
    run(&mut e, "operandi.acs.rigAdd height:2 position:1,0,2").unwrap();
    if built {
        run(&mut e, "operandi.acs.build").unwrap();
    }
    e
}

fn set_motion(e: &mut Editor, on: bool) {
    run(e, &format!("operandi.acs.rootMotion on:{on}")).unwrap();
}

fn enabled(scene: &Scene) -> bool {
    rig(scene)
        .module_instances()
        .iter()
        .any(|m| m.kind == "base" && m.options.iter().any(|o| o == "rootMotion"))
}

#[test]
fn toggle_before_build_survives_native_round_trip() {
    let mut e = new_rig(false);
    assert!(!enabled(&e.scene));
    set_motion(&mut e, true);
    assert!(rig(&e.scene).joints.is_empty());
    e.scene = persistence::decode(&persistence::encode(&e.scene).unwrap()).unwrap();
    assert!(enabled(&e.scene));
    run(&mut e, "operandi.acs.build").unwrap();
    let r = rig(&e.scene);
    let bind = r.joint(ROLE).unwrap();
    assert_eq!(
        e.scene.item(r.joint(MAIN).unwrap()).unwrap().parent,
        Some(bind)
    );
    assert!(r.controller(ROLE).is_some());
    let saved = persistence::encode(&e.scene).unwrap();
    assert_eq!(
        persistence::encode(&persistence::decode(&saved).unwrap()).unwrap(),
        saved
    );
}

#[test]
fn built_toggle_is_one_undo_step_and_keeps_existing_joints() {
    let mut e = new_rig(true);
    let main = rig(&e.scene).joint(MAIN).unwrap();
    let rest = e.scene.world_matrix(main).unwrap();
    set_motion(&mut e, true);
    let bind = rig(&e.scene).joint(ROLE).unwrap();
    let ctrl = rig(&e.scene).controller(ROLE).unwrap();
    let counter = rig(&e.scene).controller(COUNTER).unwrap();
    assert_eq!(rig(&e.scene).joint(MAIN), Some(main));
    assert!(
        e.scene
            .world_matrix(main)
            .unwrap()
            .abs_diff_eq(rest, TOLERANCE)
    );

    let unchanged = e.scene.clone();
    set_motion(&mut e, true);
    assert_eq!(e.scene, unchanged);
    e.dispatch(Command::Undo).unwrap();
    assert!(!enabled(&e.scene));
    assert!(e.scene.item(bind).is_none());
    e.dispatch(Command::Redo).unwrap();
    assert_eq!(rig(&e.scene).joint(ROLE), Some(bind));
    assert_eq!(rig(&e.scene).controller(ROLE), Some(ctrl));
    let key = ChannelKey::new(ctrl, "pos.X");
    let mut channel = AnimChannel {
        rest: 0.0,
        curve: Default::default(),
    };
    channel.curve.set(e.scene.time.rate.tick_of(1), 2.0);
    e.scene.animation.channels.insert(key.clone(), channel);
    set_motion(&mut e, false);
    assert!(!e.scene.animation.channels.contains_key(&key));
    assert!(!enabled(&e.scene));
    assert!(rig(&e.scene).modules.is_none());
    assert_eq!(rig(&e.scene).joint(MAIN), Some(main));
    assert!(
        e.scene
            .world_matrix(main)
            .unwrap()
            .abs_diff_eq(rest, TOLERANCE)
    );
    for id in [bind, ctrl, counter] {
        assert!(e.scene.item(id).is_none());
    }
    e.dispatch(Command::Undo).unwrap();
    assert_eq!(rig(&e.scene).controller(ROLE), Some(ctrl));
    assert!(e.scene.animation.channels.contains_key(&key));
}

#[test]
fn cycle_mode_counters_local_translation_and_rotation_but_the_bind_joint_keeps_both() {
    let mut e = new_rig(true);
    set_motion(&mut e, true);
    let r = rig(&e.scene);
    let bind = r.joint(ROLE).unwrap();
    let ctrl = r.controller(ROLE).unwrap();
    let root_ctrl = r.controller(MAIN).unwrap();
    let base = r.controller("base.C.main").unwrap();
    let panel = r.controller("base.C.panel").unwrap();
    let rest = e.scene.world_matrix(root_ctrl).unwrap();
    let space = e.scene.world_matrix(base).unwrap();
    let position = DVec3::new(1.0, 0.2, 0.5);
    let angle = 0.7;
    e.scene.item_mut(ctrl).unwrap().transform.translation = position;
    e.scene.item_mut(ctrl).unwrap().transform.rotation.y = angle;
    let mut cache = rig_eval::RigCache::default();
    let evaluate_off = rig_eval::evaluate_cached(&e.scene, &mut cache);
    let expected_bind =
        space * DMat4::from_rotation_translation(DQuat::from_rotation_y(angle), position);
    assert!(evaluate_off.broken.is_empty(), "{:?}", evaluate_off.broken);
    assert!(evaluate_off.world[&bind].abs_diff_eq(expected_bind, TOLERANCE));
    assert!(
        evaluate_off
            .world
            .get(&root_ctrl)
            .copied()
            .unwrap_or(rest)
            .abs_diff_eq(rest, TOLERANCE)
    );

    run(
        &mut e,
        &format!("operandi.acs.panelSet panel:{panel} channel:CycleMode value:1"),
    )
    .unwrap();
    let evaluate_on = rig_eval::evaluate_cached(&e.scene, &mut cache);
    let expected_root = space
        * DMat4::from_rotation_translation(DQuat::from_rotation_y(-angle), -position)
        * space.inverse()
        * rest;
    assert!(evaluate_on.broken.is_empty(), "{:?}", evaluate_on.broken);
    assert!(evaluate_on.world[&bind].abs_diff_eq(expected_bind, TOLERANCE));
    assert!(evaluate_on.world[&root_ctrl].abs_diff_eq(expected_root, TOLERANCE));
}

#[test]
fn skeleton_bake_keys_the_dedicated_unreal_root() {
    let mut e = new_rig(true);
    set_motion(&mut e, true);
    let ctrl = rig(&e.scene).controller(ROLE).unwrap();
    let key = ChannelKey::new(ctrl, "pos.X");
    let mut channel = AnimChannel {
        rest: animation::read(&e.scene, &key).unwrap(),
        curve: Default::default(),
    };
    channel.curve.set(e.scene.time.rate.tick_of(0), 0.0);
    channel.curve.set(e.scene.time.rate.tick_of(2), 3.0);
    e.scene.animation.channels.insert(key, channel);

    let first = e.scene.next_id;
    run(
        &mut e,
        "operandi.acs.skeletonBake preset:unrealBiped start:0 end:2",
    )
    .unwrap();
    let roots: Vec<_> = e
        .scene
        .items
        .iter()
        .filter(|i| i.id >= first && i.is_joint() && i.name == "root")
        .collect();
    assert_eq!(roots.len(), 1);
    let curve = &e.scene.animation.channels[&ChannelKey::new(roots[0].id, "pos.X")].curve;
    assert_eq!(curve.keys.len(), 3);
    assert!((curve.keys[2].value - curve.keys[0].value - 3.0).abs() < TOLERANCE);
    let spacer = e
        .scene
        .items
        .iter()
        .find(|i| i.id >= first && i.name == "Root_Main")
        .unwrap();
    assert_eq!(spacer.parent, Some(roots[0].id));
}

#[test]
fn rejects_missing_rig_or_value_without_editing() {
    let mut empty = Editor::default();
    assert!(run(&mut empty, "operandi.acs.rootMotion on:true").is_err());
    let mut e = new_rig(false);
    let before = e.scene.clone();
    for line in [
        "operandi.acs.rootMotion",
        "operandi.acs.rootMotion on:maybe",
        "operandi.acs.rootMotion rig:99999 on:true",
    ] {
        assert!(run(&mut e, line).is_err(), "{line}");
        assert_eq!(e.scene, before);
    }
}

fn lxo_string(s: &str) -> Vec<u8> {
    let mut bytes = s.as_bytes().to_vec();
    bytes.push(0);
    bytes.resize(bytes.len().next_multiple_of(2), 0);
    bytes
}

fn lxo_chunk(tag: &[u8; 4], payload: Vec<u8>, item_field: bool) -> Vec<u8> {
    let mut bytes = tag.to_vec();
    if item_field {
        bytes.extend(u16::try_from(payload.len()).unwrap().to_be_bytes());
    } else {
        bytes.extend(u32::try_from(payload.len()).unwrap().to_be_bytes());
    }
    bytes.extend(payload);
    bytes.resize(bytes.len().next_multiple_of(2), 0);
    bytes
}

fn lxo_item(kind: &str, name: &str, id: u32, fields: &[Vec<u8>]) -> Vec<u8> {
    lxo_chunk(
        b"ITEM",
        [
            lxo_string(kind),
            lxo_string(name),
            id.to_be_bytes().to_vec(),
            fields.concat(),
        ]
        .concat(),
        false,
    )
}

fn lxo_tag(tag: &[u8; 4], value: &str) -> Vec<u8> {
    lxo_chunk(b"ITAG", [&tag[..], &lxo_string(value)].concat(), true)
}

fn lxo_character(root_motion: bool) -> Vec<u8> {
    const ROOT: u32 = 1;
    let root = lxo_item(
        "rs.root",
        "Hero__Hero (Folder)",
        ROOT,
        &[lxo_tag(b"RSIT", "rootitem")],
    );
    let mut body = [b"LXOB".to_vec(), root].concat();
    let mut modules = operandi_core::acs3_biped::module_list();
    let mut base = modules[0].clone();
    base.name = "base".into();
    base.kind = "base".into();
    modules.insert(0, base);
    for (i, m) in modules.into_iter().enumerate() {
        let side = match m.side {
            Side::Centre => "",
            Side::Left => "Left.",
            Side::Right => "Right.",
        };
        let title = if m.name == "eyes" {
            "EyesController".into()
        } else {
            m.name[..1].to_ascii_uppercase() + &m.name[1..]
        };
        let linked_root = [
            lxo_string("rs.modules"),
            ROOT.to_be_bytes().to_vec(),
            vec![0; 4],
        ]
        .concat();
        body.extend(lxo_item(
            "rs.module",
            &format!("Hero__{side}{title} (Module)"),
            u32::try_from(i).unwrap() + 2,
            &[
                lxo_tag(b"RSIT", "moduleroot"),
                lxo_tag(b"RSID", &m.kind),
                lxo_chunk(b"LINK", linked_root, true),
            ],
        ));
    }
    if root_motion {
        body.extend(lxo_item(
            "locator",
            "Hero__Base_RootMotion (Bind)",
            1000,
            &[],
        ));
    }
    lxo_chunk(b"FORM", body, false)
}

#[test]
fn lxo_import_restores_the_base_piece_from_its_bind_locator() {
    use operandi_core::lxo::{self, Control};

    for on in [false, true] {
        let imported = lxo::parse(&lxo_character(on), &mut Control::new(&mut |_| true)).unwrap();
        assert_eq!(
            imported.scene.character_rigs().len(),
            1,
            "{:?}",
            imported.report.notes
        );
        assert_eq!(enabled(&imported.scene), on);
        assert_eq!(rig(&imported.scene).joint(ROLE).is_some(), on);
    }
}
