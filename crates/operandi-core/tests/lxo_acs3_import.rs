//! LXO import of ACS3 rigs onto Auto Rig (spec lxo-acs3-rigs LAR-xx).
//!
//! The always-on tests build ACS3 rig data by hand from our own template;
//! the `ACS3_KIT` ones read ACS3's own presets and sample scenes (MIT,
//! github.com/lukpazera/AutoCharacterSystem at 6805cdf, folder
//! `Kit/AutoCharacterSystem`).
use glam::{DMat4, DVec3};
use operandi_core::acs3_biped;
use operandi_core::character_rig::acs3_modules::{AIM_AT_JOINT, ModuleInstance};
use operandi_core::character_rig::{self, Side};
use operandi_core::lxo::acs3_import::{build, map};
use operandi_core::lxo::acs3_rig_read::{AcsGuide, AcsModule, AcsRig, read};
use operandi_core::*;
use std::collections::BTreeSet;

/// ACS3's reference size for its rig presets.
const ACS_SIZE: f64 = 2.0;

/// `Left.` / `Right.` / ``.
fn side_prefix(side: Side) -> &'static str {
    match side {
        Side::Left => "Left.",
        Side::Right => "Right.",
        Side::Centre => "",
    }
}

/// ACS3 rig data for our own Biped template, as ACS3 would hold it:
/// one module per module of our list, named ACS3's way, each guide at
/// its template place times ACS3's reference size.
fn biped_rig() -> AcsRig {
    let mut modules = vec![AcsModule {
        item: 1,
        kind: "base".into(),
        name: "Base".into(),
        side: Side::Centre,
        variant: None,
        props: serde_json::Value::Null,
        parent_module: None,
        twin: None,
        plugged_into: None,
    }];
    for (i, m) in acs3_biped::module_list().iter().enumerate() {
        let title = match m.name.as_str() {
            "eyes" => "EyesController".to_string(),
            n => n[..1].to_uppercase() + &n[1..],
        };
        modules.push(AcsModule {
            item: 10 + i as u32,
            kind: m.kind.clone(),
            name: format!("{}{title}", side_prefix(m.side)),
            side: m.side,
            variant: None,
            props: serde_json::Value::Null,
            parent_module: None,
            twin: None,
            plugged_into: None,
        });
    }
    let mut guides = Vec::new();
    for (n, (role, _, at)) in acs3_biped::guides(3).into_iter().enumerate() {
        let base = acs3_biped::base_name(&role);
        let (module, piece) = base.split_once('_').unwrap();
        let module = modules.iter().find(|m| m.name == module).unwrap().item;
        guides.push(AcsGuide {
            item: 1000 + n as u32,
            module,
            piece: piece.into(),
            world: DMat4::from_translation(at * ACS_SIZE),
            tied_to: None,
            linked_to: None,
        });
    }
    AcsRig {
        name: "Bob".into(),
        preset_id: String::new(),
        alternate_names: false,
        colour_scheme: None,
        modules,
        guides,
        panels: Vec::new(),
        bind_meshes: Vec::new(),
        skipped: Vec::new(),
    }
}

/// Builds `rig` in a new scene; returns the scene and the rig's root.
fn built(rig: &AcsRig) -> (Scene, u64) {
    let mapped = map(rig, &BTreeSet::new()).unwrap();
    let mut scene = Scene::default();
    let root = build(&mut scene, &mapped).unwrap();
    (scene, root)
}

#[test]
fn our_own_biped_maps_onto_the_preset_list() {
    let rig = biped_rig();
    let mapped = map(&rig, &BTreeSet::new()).unwrap();
    assert_eq!(mapped.modules, acs3_biped::module_list());
    assert_eq!(mapped.options, acs3_biped::default_options());
    assert!(mapped.notes.is_empty(), "{:?}", mapped.notes);
    assert_eq!(mapped.guides.len(), acs3_biped::guides(3).len());
}

#[test]
fn a_built_biped_matches_a_new_one_at_the_files_places() {
    let (scene, root) = built(&biped_rig());
    let rig = scene.character_rig(root).unwrap();
    // The preset's own list: nothing saved on the rig.
    assert!(rig.modules.is_none());
    assert!((rig.reference_size - ACS_SIZE).abs() < 1e-9);
    assert!(rig.symmetry);
    assert_eq!(rig.context, character_rig::RigContext::Animate);
    // Same skeleton as a new Biped of the same size.
    let mut fresh = Scene::default();
    let other =
        character_rig::add_biped(&mut fresh, acs3_biped::PRESET, "B", DVec3::ZERO, ACS_SIZE)
            .unwrap();
    character_rig::build_skeleton(&mut fresh, other).unwrap();
    let theirs = fresh.character_rig(other).unwrap();
    assert_eq!(rig.joints.len(), theirs.joints.len());
    for (a, b) in rig.joints.iter().zip(&theirs.joints) {
        assert_eq!(a.role, b.role);
        let (pa, pb) = (
            character_rig::world_pos(&scene, a.item),
            character_rig::world_pos(&fresh, b.item),
        );
        assert!((pa - pb).length() < 1e-6, "{}: {pa} vs {pb}", a.role);
    }
}

#[test]
fn a_moved_guide_lands_where_the_file_has_it() {
    let mut rig = biped_rig();
    let arm = rig
        .modules
        .iter()
        .find(|m| m.name == "Left.Arm")
        .unwrap()
        .item;
    let forearm = rig
        .guides
        .iter_mut()
        .find(|g| g.module == arm && g.piece == "Forearm")
        .unwrap();
    let at = DVec3::new(0.5, 1.4, -0.2);
    forearm.world = DMat4::from_translation(at);
    let (scene, root) = built(&rig);
    let rig = scene.character_rig(root).unwrap();
    let joint = rig.joint("arm.L.forearm").unwrap();
    assert!((character_rig::world_pos(&scene, joint) - at).length() < 1e-9);
    // One side moved: symmetry is off so the twin doesn't follow.
    assert!(!rig.symmetry);
}

#[test]
fn modules_the_file_lacks_are_left_out() {
    // Biped Game has no jaw or eyes.
    let mut rig = biped_rig();
    let gone: Vec<u32> = rig
        .modules
        .iter()
        .filter(|m| m.name.contains("Jaw") || m.name.contains("Eye"))
        .map(|m| m.item)
        .collect();
    rig.modules.retain(|m| !gone.contains(&m.item));
    rig.guides.retain(|g| !gone.contains(&g.module));
    let mapped = map(&rig, &BTreeSet::new()).unwrap();
    let ids: Vec<String> = mapped.modules.iter().map(ModuleInstance::id).collect();
    for id in ["jaw.C", "eyes.C", "eyeball.L", "eyeball.R"] {
        assert!(!ids.contains(&id.to_string()), "{id}");
    }
    assert!(mapped.notes.iter().any(|n| n.contains("left out")));
    let (scene, root) = built(&rig);
    let rig = scene.character_rig(root).unwrap();
    assert!(rig.modules.is_some());
    assert!(rig.joint("jaw.C.main").is_none());
    assert!(rig.joint("arm.L.hand").is_some());
    assert!(rig.guide("jaw.C.main").is_none());
}

#[test]
fn counts_come_from_the_files_bind_joints() {
    let rig = biped_rig();
    let bind: BTreeSet<String> = [
        "Right.Arm_ArmTwist1",
        "Right.Arm_ArmTwist2",
        "Right.Arm_ArmTwist3",
        "Right.Leg_ShinTwist1",
        "Right.Leg_ShinTwist2",
        "Neck_Seg1",
        "Neck_Seg2",
    ]
    .into_iter()
    .map(String::from)
    .collect();
    let mapped = map(&rig, &bind).unwrap();
    assert_eq!(mapped.options.upper_arm_twist, 3);
    assert_eq!(mapped.options.shin_twist, 2);
    assert_eq!(mapped.options.neck, 2);
    // Not in the file: the template's own.
    assert_eq!(mapped.options.forearm_twist, 2);
}

#[test]
fn an_unknown_module_is_listed_and_the_rest_built() {
    let mut rig = biped_rig();
    rig.modules.push(AcsModule {
        item: 500,
        kind: "std.muscleJoint".into(),
        name: "Left.ShoulderPad".into(),
        side: Side::Left,
        variant: None,
        props: serde_json::Value::Null,
        parent_module: None,
        twin: None,
        plugged_into: None,
    });
    let mapped = map(&rig, &BTreeSet::new()).unwrap();
    assert!(
        mapped
            .notes
            .iter()
            .any(|n| n.contains("Left.ShoulderPad") && n.contains("std.muscleJoint")),
        "{:?}",
        mapped.notes
    );
    assert_eq!(mapped.modules, acs3_biped::module_list());
}

#[test]
fn a_rig_without_biped_legs_is_not_rebuilt() {
    let mut rig = biped_rig();
    for m in &mut rig.modules {
        if m.name.ends_with("Leg") {
            m.kind = "std.quadLeg".into();
            m.name = m.name.replace("Leg", "BackLeg");
        }
    }
    let why = map(&rig, &BTreeSet::new()).unwrap_err();
    assert!(why.contains("std.quadLeg"), "{why}");
}

#[test]
fn a_plain_joint_shoulder_goes_onto_our_aiming_shoulder() {
    let mut rig = biped_rig();
    for m in &mut rig.modules {
        if m.name.ends_with("Shoulder") {
            m.kind = "std.joint".into();
        }
    }
    for g in &mut rig.guides {
        if g.piece == "Base"
            && rig
                .modules
                .iter()
                .any(|m| m.item == g.module && m.name.ends_with("Shoulder"))
        {
            g.piece = "Main".into();
        }
    }
    let mapped = map(&rig, &BTreeSet::new()).unwrap();
    let shoulder = mapped
        .modules
        .iter()
        .find(|m| m.id() == "shoulder.L")
        .unwrap();
    assert_eq!(shoulder.kind, AIM_AT_JOINT);
    assert!(mapped.guides.iter().any(|(r, _)| r == "shoulder.L.base"));
    assert!(mapped.notes.iter().any(|n| n.contains("G2")));
}

// LXO bytes, written as the format describes (see lxo_acs3_rig_read.rs).
fn s0(text: &str) -> Vec<u8> {
    let mut bytes = text.as_bytes().to_vec();
    bytes.push(0);
    bytes.resize(bytes.len().next_multiple_of(2), 0);
    bytes
}

fn chunk(id: &[u8; 4], data: Vec<u8>, sub: bool) -> Vec<u8> {
    let mut bytes = id.to_vec();
    if sub {
        bytes.extend(u16::try_from(data.len()).unwrap().to_be_bytes());
    } else {
        bytes.extend(u32::try_from(data.len()).unwrap().to_be_bytes());
    }
    bytes.extend(data);
    bytes.resize(bytes.len().next_multiple_of(2), 0);
    bytes
}

fn lxo_item(kind: &str, name: &str, id: u32, records: &[Vec<u8>]) -> Vec<u8> {
    chunk(
        b"ITEM",
        [
            s0(kind),
            s0(name),
            id.to_be_bytes().into(),
            records.concat(),
        ]
        .concat(),
        false,
    )
}

fn lxo_tag(key: &[u8; 4], value: &str) -> Vec<u8> {
    chunk(b"ITAG", [&key[..], &s0(value)].concat(), true)
}

fn lxo_link(graph: &str, target: u32) -> Vec<u8> {
    chunk(
        b"LINK",
        [s0(graph), target.to_be_bytes().into(), vec![0; 4]].concat(),
        true,
    )
}

/// Channel `channel` of the CHNM table set to `value`.
fn lxo_float(channel: u16, value: f64) -> Vec<u8> {
    let mut data = channel.to_be_bytes().to_vec();
    data.extend(2_u16.to_be_bytes());
    data.extend((value as f32).to_be_bytes());
    chunk(b"CHAN", data, true)
}

/// A modern scene file holding `rig` as ACS3 saves it (root, modules,
/// guides placed by translation items, bind joints named `bind`), plus a
/// user's group locator and a channel modifier wiring two rig items.
fn scene_file(rig: &AcsRig, bind: &[&str]) -> Vec<u8> {
    let rn = &rig.name;
    let mut chunks = vec![chunk(
        b"CHNM",
        [
            3_u32.to_be_bytes().into(),
            s0("pos.X"),
            s0("pos.Y"),
            s0("pos.Z"),
        ]
        .concat(),
        false,
    )];
    const ROOT: u32 = 2;
    chunks.push(lxo_item(
        "rs.root",
        &format!("{rn}__{rn} (Folder)"),
        ROOT,
        &[lxo_tag(b"RSIT", "rootitem"), lxo_tag(b"RSID", "")],
    ));
    for m in &rig.modules {
        chunks.push(lxo_item(
            "rs.module",
            &format!("{rn}__{} (Module)", m.name),
            m.item,
            &[
                lxo_tag(b"RSIT", "moduleroot"),
                lxo_tag(b"RSID", &m.kind),
                lxo_link("rs.modules", ROOT),
            ],
        ));
    }
    let mut next = 5000;
    for g in &rig.guides {
        let module = rig.modules.iter().find(|m| m.item == g.module).unwrap();
        chunks.push(lxo_item(
            "locator",
            &format!("{rn}__{}_{} (Guide) (Ctrl)", module.name, g.piece),
            g.item,
            &[lxo_tag(b"RSIT", "guide")],
        ));
        let at = g.world.w_axis.truncate();
        chunks.push(lxo_item(
            "translation",
            "",
            next,
            &[
                lxo_link("xfrmCore", g.item),
                lxo_float(0, at.x),
                lxo_float(1, at.y),
                lxo_float(2, at.z),
            ],
        ));
        next += 1;
    }
    for b in bind {
        chunks.push(lxo_item("locator", &format!("{rn}__{b} (Bind)"), next, &[]));
        next += 1;
    }
    chunks.push(lxo_item("groupLocator", "Prop", 9000, &[]));
    chunks.push(lxo_item(
        "cmLinearBlend",
        "",
        9001,
        &[lxo_link("chanMods", 1000), lxo_link("chanMods", 1001)],
    ));
    chunk(b"FORM", [&b"LXOB"[..], &chunks.concat()].concat(), false)
}

#[test]
fn a_scene_with_an_acs3_rig_imports_it_as_an_auto_rig() {
    let rig = biped_rig();
    let bytes = scene_file(
        &rig,
        &[
            "Right.Arm_ArmTwist1",
            "Right.Arm_ArmTwist2",
            "Right.Arm_ArmTwist3",
        ],
    );
    let c = lxo::parse(&bytes, &mut lxo::Control::new(&mut |_| true)).unwrap();
    let rigs = c.scene.character_rigs();
    assert_eq!(rigs.len(), 1, "{:?}", c.report.notes);
    let built = &rigs[0];
    assert_eq!(c.scene.item(built.root).unwrap().name, "Bob");
    assert_eq!(built.options.upper_arm_twist, 3);
    assert!(built.joint("arm.L.armTwist3").is_some());
    // ACS3's own items are gone; the user's locator stays.
    assert!(!c.scene.items.iter().any(|i| i.name.starts_with("Bob__")));
    assert!(c.scene.items.iter().any(|i| i.name == "Prop"));
    assert!(
        c.report.notes.iter().any(|n| n.contains("ACS3 rig items")),
        "{:?}",
        c.report.notes
    );
}

#[test]
fn a_scene_with_an_unknown_rig_keeps_it_as_plain_items() {
    let mut rig = biped_rig();
    for m in &mut rig.modules {
        if m.name.ends_with("Leg") {
            m.kind = "std.quadLeg".into();
        }
    }
    let c = lxo::parse(
        &scene_file(&rig, &[]),
        &mut lxo::Control::new(&mut |_| true),
    )
    .unwrap();
    assert!(c.scene.character_rigs().is_empty());
    assert!(c.scene.items.iter().any(|i| i.name.starts_with("Bob__")));
    assert!(c.report.notes.iter().any(|n| n.contains("std.quadLeg")));
}

fn kit_file(rel: &str) -> Option<Vec<u8>> {
    let kit = std::env::var_os("ACS3_KIT")?;
    std::fs::read(std::path::PathBuf::from(kit).join(rel)).ok()
}

#[test]
#[ignore = "probe: prints what the reader gives for an ACS3 file (set ACS3_KIT, ACS3_PROBE)"]
fn probe() {
    let rel = std::env::var("ACS3_PROBE").unwrap();
    let bytes = kit_file(&rel).expect("file");
    for rig in read(&bytes).unwrap() {
        println!(
            "RIG {} preset={:?} bind={:?} skipped={:?}",
            rig.name, rig.preset_id, rig.bind_meshes, rig.skipped
        );
        for m in &rig.modules {
            println!(
                "  M {} {} {:?} {:?} props={} plug={:?} parent={:?}",
                m.item, m.name, m.kind, m.side, m.props, m.plugged_into, m.parent_module
            );
            for g in rig.guides.iter().filter(|g| g.module == m.item) {
                let p = g.world.w_axis.truncate();
                println!(
                    "     G {:<16} {:>8.4} {:>8.4} {:>8.4} tied={:?} linked={:?}",
                    g.piece, p.x, p.y, p.z, g.tied_to, g.linked_to
                );
            }
            for pnl in rig.panels.iter().filter(|p| p.module == m.item) {
                println!("     P {:?}", pnl.channels);
            }
        }
    }
}

/// One rig read from ACS3's kit file `rel`.
fn kit_rig(rel: &str) -> Option<AcsRig> {
    let mut rigs = read(&kit_file(rel)?).unwrap();
    assert_eq!(rigs.len(), 1, "{rel}");
    rigs.pop()
}

/// The local names of rig `rig`'s bind joints in file bytes `bytes`
/// (`Left.Arm_ArmTwist1`), found by name as the importer finds them.
fn bind_names(bytes: &[u8], rig: &str) -> BTreeSet<String> {
    let prefix = format!("{rig}__");
    let mut out = BTreeSet::new();
    let mut at = 0;
    while let Some(i) = bytes[at..]
        .windows(prefix.len())
        .position(|w| w == prefix.as_bytes())
    {
        let start = at + i + prefix.len();
        let end = bytes[start..]
            .iter()
            .position(|b| *b == 0)
            .map_or(bytes.len(), |n| start + n);
        if let Some(name) = std::str::from_utf8(&bytes[start..end])
            .ok()
            .and_then(|n| n.strip_suffix(" (Bind)"))
        {
            out.insert(name.to_string());
        }
        at = end;
    }
    out
}

/// ACS3 sample `name`'s rig, mapped with its bind joints.
fn kit_sample(name: &str) -> Option<operandi_core::lxo::acs3_import::Mapped> {
    let bytes = kit_file(&format!("Samples/{name}"))?;
    let mut rigs = read(&bytes).unwrap();
    let rig = rigs.pop().unwrap();
    Some(map(&rig, &bind_names(&bytes, &rig.name)).unwrap())
}

#[test]
#[ignore = "requires the public ACS3 kit (set ACS3_KIT)"]
fn acs3s_biped_preset_gives_our_module_list() {
    let rig = kit_rig("Presets/Rigs/Biped.lxp").unwrap();
    let mapped = map(&rig, &BTreeSet::new()).unwrap();
    assert_eq!(mapped.modules, acs3_biped::module_list());
    assert!(mapped.notes.is_empty(), "{:?}", mapped.notes);
    let (scene, root) = built(&rig);
    let rig = scene.character_rig(root).unwrap();
    assert!(
        (rig.reference_size - ACS_SIZE).abs() < 1e-3,
        "{}",
        rig.reference_size
    );
}

#[test]
#[ignore = "requires the public ACS3 kit (set ACS3_KIT)"]
fn acs3s_retarget_biped_preset_builds_with_its_gaps_listed() {
    let rig = kit_rig("Presets/Rigs/Retarget_Biped.lxp").unwrap();
    let mapped = map(&rig, &BTreeSet::new()).unwrap();
    for gap in ["G1", "G2", "G3", "G4", "LAR-Q02"] {
        assert!(
            mapped.notes.iter().any(|n| n.contains(gap)),
            "{gap}: {:?}",
            mapped.notes
        );
    }
    assert_eq!(mapped.options.spine, 2);
    let (scene, root) = built(&rig);
    let rig = scene.character_rig(root).unwrap();
    for role in [
        "root.C.main",
        "spine.C.root",
        "spine.C.chest",
        "shoulder.L.base",
    ] {
        assert!(rig.joint(role).is_some(), "{role}");
    }
}

#[test]
#[ignore = "requires the public ACS3 kit (set ACS3_KIT)"]
fn bolo_builds_with_its_own_counts_and_modules() {
    let mapped = kit_sample("Bolo_Rigged.lxo").unwrap();
    let o = mapped.options;
    assert_eq!(
        (
            o.upper_arm_twist,
            o.forearm_twist,
            o.thigh_twist,
            o.shin_twist
        ),
        (2, 2, 2, 1)
    );
    // Bolo has no jaw or eyes.
    assert!(!mapped.modules.iter().any(|m| m.name == "jaw"));
    let mut scene = Scene::default();
    let root = build(&mut scene, &mapped).unwrap();
    assert!(
        scene
            .character_rig(root)
            .unwrap()
            .joint("jaw.C.main")
            .is_none()
    );
}

#[test]
#[ignore = "requires the public ACS3 kit (set ACS3_KIT)"]
fn bolo_retarget_builds_with_its_gaps_listed() {
    let mapped = kit_sample("Bolo_Retarget_Rigged.lxo").unwrap();
    println!("{}", mapped.notes.join("\n"));
    assert!(mapped.notes.iter().any(|n| n.contains("G4")));
    let mut scene = Scene::default();
    build(&mut scene, &mapped).unwrap();
}

#[test]
#[ignore = "requires the public ACS3 kit (set ACS3_KIT)"]
fn bolo_adv_lists_its_muscle_joints() {
    let mapped = kit_sample("Bolo_Adv_Rigged.lxo").unwrap();
    assert_eq!(
        mapped
            .notes
            .iter()
            .filter(|n| n.contains("std.muscleJoint"))
            .count(),
        4,
        "{:?}",
        mapped.notes
    );
}

#[test]
#[ignore = "requires the public ACS3 kit (set ACS3_KIT)"]
fn an_old_format_samples_rig_no_longer_blocks_its_import() {
    let Some(kit) = std::env::var_os("ACS3_KIT") else {
        return;
    };
    // ACS3's samples are format 4.1; the older reader still refuses
    // their meshes for reasons of its own, but not the rig's influences.
    let path = std::path::PathBuf::from(kit).join("Samples/Bolo_Rigged.lxo");
    let result = lxo::load(&path, &mut lxo::Control::new(&mut |_| true));
    if let Err(e) = result {
        assert!(!e.detail.contains("Influence"), "{}", e.detail);
    }
}

#[test]
#[ignore = "requires the public ACS3 kit (set ACS3_KIT)"]
fn a_quadruped_is_not_rebuilt_and_says_why() {
    let Some(rig) = kit_rig("Samples/Dog_Rigged.lxo") else {
        return;
    };
    let why = map(&rig, &BTreeSet::new()).unwrap_err();
    assert!(why.contains("std.quadLeg"), "{why}");
}
