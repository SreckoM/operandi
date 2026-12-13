//! Auto Rig module commands (acs3_module_commands.rs, lane 2f) and Rig
//! presets.
use operandi_core::character_rig::CharacterRig;
use operandi_core::*;

fn ok(e: &mut Editor, text: &str) {
    if let Err(err) = command_line::run_line(e, text).expect("headless") {
        panic!("{text}: {err}");
    }
}

fn err(e: &mut Editor, text: &str) -> String {
    command_line::run_line(e, text)
        .expect("headless")
        .expect_err(text)
}

fn rig(e: &Editor) -> CharacterRig {
    e.scene.character_rigs().last().expect("a rig").clone()
}

fn biped() -> Editor {
    let mut e = Editor::default();
    ok(&mut e, "operandi.acs.rigAdd height:2");
    e
}

fn ids(e: &Editor) -> Vec<String> {
    rig(e).module_instances().iter().map(|m| m.id()).collect()
}

#[test]
fn add_a_tail_chain_and_build_it() {
    let mut e = biped();
    ok(
        &mut e,
        "operandi.acs.moduleAdd kind:std.fkChain name:tail plug:spine.C socket:root count:3",
    );
    let r = rig(&e);
    assert!(r.guide("tail.C.seg1").is_some() && r.guide("tail.C.tip").is_some());
    ok(&mut e, "operandi.acs.build");
    let r = rig(&e);
    for role in ["tail.C.seg1", "tail.C.seg2", "tail.C.seg3", "tail.C.tip"] {
        assert!(r.joint(role).is_some(), "{role}");
    }
    let seg1 = r.joint("tail.C.seg1").unwrap();
    let hips = r.joint("spine.C.root").unwrap();
    assert_eq!(e.scene.item(seg1).unwrap().parent, Some(hips));
    assert!(r.controller("tail.C.seg3").is_some());
    // One undo takes it all back.
    assert!(err(&mut e, "operandi.acs.moduleAdd kind:std.arm.v2 name:x").contains("duplicate"));
}

#[test]
fn delete_a_right_arm_takes_its_left_twin_and_fingers() {
    let mut e = biped();
    let before = rig(&e).guides.len();
    ok(&mut e, "operandi.acs.moduleDelete module:arm.R");
    let list = ids(&e);
    for gone in ["arm.R", "arm.L", "thumb.R", "pinky.L"] {
        assert!(!list.contains(&gone.to_string()), "{gone}");
    }
    let r = rig(&e);
    assert!(r.guides.len() < before);
    assert!(r.guide("arm.L.forearm").is_none());
    assert!(r.guides.iter().all(|g| e.scene.item(g.item).is_some()));
    ok(&mut e, "operandi.acs.build");
    assert!(rig(&e).joint("arm.L.forearm").is_none());
}

#[test]
fn delete_a_left_finger_keeps_its_twin() {
    let mut e = biped();
    ok(&mut e, "operandi.acs.moduleDelete module:pinky.L");
    let list = ids(&e);
    assert!(!list.contains(&"pinky.L".to_string()));
    assert!(list.contains(&"pinky.R".to_string()));
    let r = rig(&e);
    let twin = r
        .module_instances()
        .into_iter()
        .find(|m| m.id() == "pinky.R")
        .unwrap();
    assert_eq!(twin.twin, None);
    ok(&mut e, "operandi.acs.build");
}

#[test]
fn duplicate_a_finger() {
    let mut e = biped();
    ok(&mut e, "operandi.acs.moduleDuplicate module:index.L");
    let r = rig(&e);
    let copy = r
        .module_instances()
        .into_iter()
        .find(|m| m.id() == "index2.L")
        .expect("copy");
    assert_eq!(copy.owner.as_deref(), Some("arm.L"));
    let a = r.guide("index.L.seg1").unwrap();
    let b = r.guide("index2.L.seg1").unwrap();
    let d = character_rig::world_pos(&e.scene, b) - character_rig::world_pos(&e.scene, a);
    assert!((d - glam::DVec3::new(-0.1, 0., 0.1)).length() < 1e-9, "{d}");
    ok(&mut e, "operandi.acs.build");
    assert!(rig(&e).joint("index2.L.seg1").is_some());
}

#[test]
fn mirror_a_new_left_module() {
    let mut e = biped();
    ok(
        &mut e,
        "operandi.acs.moduleAdd kind:std.joint name:pouch side:left plug:spine.C socket:root at:0.3,1,0",
    );
    ok(
        &mut e,
        "operandi.acs.moduleMirror module:pouch.L symmetry:true",
    );
    let r = rig(&e);
    let p = character_rig::world_pos(&e.scene, r.guide("pouch.R.main").unwrap());
    assert!((p.x + 0.3).abs() < 1e-9 && (p.y - 1.).abs() < 1e-9, "{p}");
    let list = r.module_instances();
    let l = list.iter().find(|m| m.id() == "pouch.L").unwrap();
    assert_eq!(l.twin.as_deref(), Some("pouch.R"));
    assert!(err(&mut e, "operandi.acs.moduleMirror module:neck.C").contains("centre"));
    assert!(err(&mut e, "operandi.acs.moduleMirror module:pouch.L").contains("already"));
}

#[test]
fn rename_and_change_properties() {
    let mut e = biped();
    ok(&mut e, "operandi.acs.build");
    let joint = rig(&e).joint("jaw.C.main");
    ok(&mut e, "operandi.acs.moduleRename module:jaw.C name:mouth");
    let r = rig(&e);
    assert!(ids(&e).contains(&"mouth.C".to_string()));
    assert_eq!(r.joint("mouth.C.main"), joint);
    let g = r.guide("mouth.C.main").unwrap();
    assert!(e.scene.item(g).unwrap().name.starts_with("Mouth"));
    assert!(err(&mut e, "operandi.acs.moduleRename module:mouth.C name:head").contains("already"));
    assert!(err(&mut e, "operandi.acs.moduleRename module:mouth.C name:a.b").contains("letters"));
    ok(&mut e, "operandi.acs.build");
    assert_eq!(rig(&e).joint("mouth.C.main"), joint);

    ok(&mut e, "operandi.acs.moduleSet module:neck.C count:3");
    let neck = rig(&e)
        .module_instances()
        .into_iter()
        .find(|m| m.id() == "neck.C")
        .unwrap();
    assert_eq!((neck.count, neck.options.len()), (3, 0));
    ok(&mut e, "operandi.acs.build");
    assert!(rig(&e).joint("neck.C.seg3").is_some());
    assert!(err(&mut e, "operandi.acs.moduleSet module:jaw.C count:2").contains("no module"));
}

#[test]
fn rig_preset_round_trip() {
    let mut e = biped();
    ok(&mut e, "operandi.acs.moduleDelete module:pinky.L");
    ok(
        &mut e,
        "operandi.acs.moduleAdd kind:std.fkChain name:tail plug:spine.C socket:root count:2",
    );
    let dir = std::env::temp_dir().join(format!("acs3-rigpreset-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("custom.rigpreset");
    ok(
        &mut e,
        &format!(
            "operandi.acs.presetSave kind:rig filename:{}",
            file.display()
        ),
    );
    let saved = rig(&e);
    let mut f = biped();
    ok(
        &mut f,
        &format!("operandi.acs.presetLoad filename:{}", file.display()),
    );
    let loaded = rig(&f);
    assert_eq!(loaded.module_instances(), saved.module_instances());
    let mut a: Vec<_> = saved.guides.iter().map(|g| g.role.clone()).collect();
    let mut b: Vec<_> = loaded.guides.iter().map(|g| g.role.clone()).collect();
    a.sort();
    b.sort();
    assert_eq!(a, b);
    let p = |ed: &Editor, r: &CharacterRig| {
        character_rig::world_pos(&ed.scene, r.guide("tail.C.tip").unwrap())
    };
    assert!((p(&e, &saved) - p(&f, &loaded)).length() < 1e-9);
    ok(&mut f, "operandi.acs.build");
    assert!(rig(&f).joint("tail.C.seg2").is_some());
    assert!(rig(&f).joint("pinky.L.seg1").is_none());
    std::fs::remove_dir_all(&dir).ok();
}
