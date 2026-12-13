//! Auto Rig's module list (acs3_modules.rs): the Biped's list, a rig's
//! own list (saved at native version 127), and building from it.
use operandi_core::acs3_biped;
use operandi_core::character_rig::acs3_modules::{FK_CHAIN, ModuleInstance};
use operandi_core::character_rig::{CharacterRig, Side};
use operandi_core::*;

fn ok(e: &mut Editor, text: &str) {
    if let Err(err) = command_line::run_line(e, text).expect("headless") {
        panic!("{text}: {err}");
    }
}

fn rig(e: &Editor) -> CharacterRig {
    e.scene.character_rigs().last().expect("a rig").clone()
}

fn biped() -> Editor {
    let mut e = Editor::default();
    ok(&mut e, "operandi.acs.rigAdd height:2");
    e
}

/// Takes the pinky modules out of the rig's list.
fn drop_pinkies(e: &mut Editor) {
    let root = rig(e).root;
    let c = e.scene.character_rig_mut(root).unwrap();
    let list: Vec<ModuleInstance> = c
        .module_instances()
        .into_iter()
        .filter(|m| m.name != "pinky")
        .collect();
    c.modules = Some(list);
}

#[test]
fn the_biped_uses_its_presets_list() {
    let e = biped();
    let r = rig(&e);
    assert_eq!(r.modules, None);
    let list = r.module_instances();
    assert_eq!(list, acs3_biped::module_list());
    // Root, spine, neck, head, jaw, eyes controller, two eyeballs, and
    // per side shoulder, arm, five fingers and leg.
    assert_eq!(list.len(), 8 + 2 * 8);
    assert_eq!(r.modules_of_kind(FK_CHAIN).len(), 11);
    let arm = list.iter().find(|m| m.id() == "arm.L").unwrap();
    assert_eq!(arm.twin.as_deref(), Some("arm.R"));
    assert_eq!(arm.plug.as_ref().unwrap().module, "shoulder.L");
    let thumb = list.iter().find(|m| m.id() == "thumb.R").unwrap();
    assert_eq!(thumb.owner.as_deref(), Some("arm.R"));
    assert_eq!(thumb.side, Side::Right);
}

#[test]
fn a_rig_builds_from_its_own_list() {
    let mut e = biped();
    drop_pinkies(&mut e);
    ok(&mut e, "operandi.acs.build");
    let r = rig(&e);
    assert!(r.joint("pinky.L.seg1").is_none());
    assert!(r.controller("pinky.R.seg1").is_none());
    assert!(r.joint("ring.L.tip").is_some());
    assert!(r.controller("ring.R.seg3").is_some());
    // The arm's twist joints still follow its remaining fingers.
    assert!(r.joint("arm.L.forearmTwist1").is_some());
}

#[test]
fn an_own_list_saves_at_version_127_and_a_presets_list_does_not() {
    let mut e = biped();
    let text = String::from_utf8(persistence::encode(&e.scene).unwrap()).unwrap();
    assert!(!text.contains("\"version\": 127"));
    assert!(!text.contains("\"modules\""));
    drop_pinkies(&mut e);
    let text = String::from_utf8(persistence::encode(&e.scene).unwrap()).unwrap();
    assert!(text.contains("\"version\": 127"), "{}", &text[..200]);
    let back = persistence::decode(text.as_bytes()).unwrap();
    let r = back.character_rigs().last().unwrap();
    assert_eq!(r.modules, rig(&e).modules);
    let older = text.replacen("\"version\": 127", "\"version\": 126", 1);
    assert!(persistence::decode(older.as_bytes()).is_err());
}
