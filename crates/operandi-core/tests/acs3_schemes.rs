//! Naming and viewport palettes for ACS3 Auto Rig.
use std::collections::BTreeMap;

use operandi_core::{Command, Editor, Scene, command_line, lxo, persistence};

fn run(editor: &mut Editor, line: &str) -> Result<(), String> {
    command_line::run_line(editor, line)
        .expect("headless command")
        .map(|_| ())
}

fn ok(editor: &mut Editor, line: &str) {
    run(editor, line).unwrap_or_else(|error| panic!("{line}: {error}"));
}

fn biped() -> Editor {
    let mut editor = Editor::default();
    ok(&mut editor, "operandi.acs.rigAdd name:Hero");
    ok(&mut editor, "operandi.acs.build");
    editor
}

fn names(scene: &Scene) -> BTreeMap<u64, String> {
    scene
        .items
        .iter()
        .map(|item| (item.id, item.name.clone()))
        .collect()
}

#[test]
fn name_change_preserves_roles_and_restores_every_standard_name() {
    let mut editor = biped();
    let original = names(&editor.scene);
    let rig = editor.scene.character_rigs()[0].clone();
    let guide = rig.guide("arm.L.forearm").unwrap();
    ok(&mut editor, "operandi.acs.namingScheme scheme:alternate");
    let changed = names(&editor.scene);
    assert_eq!(changed[&rig.root], "Hero_FOLDER_Rig");
    assert_eq!(changed[&guide], "Hero_GUIDE_LEFT_Arm_Forearm");
    assert_eq!(changed.len(), original.len());
    assert!(
        original
            .iter()
            .filter(|(id, _)| rig.owns(**id))
            .all(|(id, name)| changed[id] != *name)
    );
    assert_eq!(editor.scene.character_rigs()[0].guides, rig.guides);
    editor.dispatch(Command::Undo).unwrap();
    assert_eq!(names(&editor.scene), original);
    editor.dispatch(Command::Redo).unwrap();
    assert_eq!(names(&editor.scene), changed);
    ok(&mut editor, "operandi.acs.namingScheme scheme:standard");
    assert_eq!(names(&editor.scene), original);
}

#[test]
fn alternate_names_survive_build_and_native_reopen() {
    let mut editor = biped();
    let original = names(&editor.scene);
    ok(&mut editor, "operandi.acs.namingScheme scheme:alternate");
    let changed = names(&editor.scene);
    let root = editor.scene.character_rigs()[0].root;
    operandi_core::character_rig::build_skeleton(&mut editor.scene, root).unwrap();
    assert_eq!(names(&editor.scene), changed);
    let saved = persistence::encode(&editor.scene).unwrap();
    let text = std::str::from_utf8(&saved).unwrap();
    assert!(text.contains("\"version\": 129"));
    let older = text.replacen("\"version\": 129", "\"version\": 128", 1);
    assert!(persistence::decode(older.as_bytes()).is_err());
    editor.scene = persistence::decode(&saved).unwrap();
    assert_eq!(names(&editor.scene), changed);
    ok(&mut editor, "operandi.acs.namingScheme scheme:standard");
    assert_eq!(names(&editor.scene), original);
    let standard = String::from_utf8(persistence::encode(&editor.scene).unwrap()).unwrap();
    assert!(!standard.contains("\"version\": 129"));
}

#[test]
fn changing_module_side_replaces_the_alternate_side_token() {
    let mut editor = biped();
    ok(
        &mut editor,
        "operandi.acs.moduleAdd kind:std.fkChain name:tail plug:spine.C socket:root count:3",
    );
    ok(&mut editor, "operandi.acs.build");
    let joint = editor.scene.character_rigs()[0]
        .joint("tail.C.seg1")
        .unwrap();
    let original = editor.scene.item(joint).unwrap().name.clone();
    ok(&mut editor, "operandi.acs.namingScheme scheme:alternate");
    let centre = editor.scene.item(joint).unwrap().name.clone();
    assert!(centre.starts_with("Hero_BIND_CNTR_"));
    ok(
        &mut editor,
        "operandi.acs.moduleSet module:tail.C side:right",
    );
    assert_eq!(
        editor.scene.item(joint).unwrap().name,
        centre.replacen("CNTR_", "RIGHT_", 1)
    );
    ok(&mut editor, "operandi.acs.namingScheme scheme:standard");
    assert_eq!(editor.scene.item(joint).unwrap().name, original);
}

#[test]
fn palette_changes_colours_by_kind_and_side_and_overrides_follow_palette() {
    let mut editor = biped();
    let rig = &editor.scene.character_rigs()[0];
    let left = rig.controller("arm.L.forearm").unwrap();
    let right = rig.controller("arm.R.forearm").unwrap();
    let guide = rig.guide("arm.L.forearm").unwrap();
    assert_eq!(editor.scene.rig_item_rgb(left), None);
    ok(&mut editor, "operandi.acs.colorScheme scheme:rbstd");
    assert_eq!(editor.scene.rig_item_rgb(left), Some([0.4, 0.57, 0.91]));
    assert_eq!(editor.scene.rig_item_rgb(right), Some([0.9, 0.4, 0.49]));
    assert_eq!(editor.scene.rig_item_rgb(guide), Some([0.75, 0.35, 0.98]));
    ok(
        &mut editor,
        &format!("operandi.acs.itemColor item:{left} color:ctrl1Wire"),
    );
    assert_eq!(editor.scene.rig_item_rgb(left), Some([0.7; 3]));
    ok(&mut editor, "operandi.acs.colorScheme scheme:rbvvd");
    assert_eq!(editor.scene.rig_item_rgb(left), Some([0.2, 0.64, 0.17]));
    editor.dispatch(Command::Undo).unwrap();
    assert_eq!(editor.scene.rig_item_rgb(left), Some([0.7; 3]));
    editor.dispatch(Command::Redo).unwrap();
    let bytes = persistence::encode(&editor.scene).unwrap();
    editor.scene = persistence::decode(&bytes).unwrap();
    assert_eq!(editor.scene.rig_item_rgb(left), Some([0.2, 0.64, 0.17]));
    ok(
        &mut editor,
        &format!("operandi.acs.itemColor item:{left} color:none"),
    );
    assert_eq!(editor.scene.rig_item_rgb(left), Some([0.0, 0.71, 0.98]));
}

#[test]
fn invalid_arguments_leave_the_scene_unchanged() {
    let mut editor = Editor::default();
    assert!(run(&mut editor, "operandi.acs.itemColor color:guide1").is_err());
    let mut editor = biped();
    let saved = persistence::encode(&editor.scene).unwrap();
    let root = editor.scene.character_rigs()[0].root;
    for line in [
        "operandi.acs.namingScheme scheme:missing".into(),
        "operandi.acs.colorScheme scheme:missing".into(),
        format!("operandi.acs.itemColor item:{root} color:guide1"),
        "operandi.acs.itemColor item:999999 color:guide1".into(),
    ] {
        assert!(run(&mut editor, &line).is_err(), "{line}");
        assert_eq!(persistence::encode(&editor.scene).unwrap(), saved);
    }
}

/// Original LXO records with ACS3 root channels and Alternate module names.
#[test]
fn lxo_reader_reads_scheme_channels_and_normalizes_alternate_module_names() {
    fn string(s: &str) -> Vec<u8> {
        let mut bytes = s.as_bytes().to_vec();
        bytes.resize((bytes.len() + 1).next_multiple_of(2), 0);
        bytes
    }
    fn chunk(tag: &[u8; 4], bytes: Vec<u8>, sub: bool) -> Vec<u8> {
        let length = (bytes.len() as u32).to_be_bytes();
        [
            tag.as_slice(),
            if sub { &length[2..] } else { &length },
            &bytes,
        ]
        .concat()
    }
    fn item(kind: &str, name: &str, id: u32, records: &[Vec<u8>]) -> Vec<u8> {
        chunk(
            b"ITEM",
            [
                string(kind),
                string(name),
                id.to_be_bytes().to_vec(),
                records.concat(),
            ]
            .concat(),
            false,
        )
    }
    let root = item(
        "rs.root",
        "Hero_FOLDER_Rig",
        1,
        &[
            chunk(
                b"ITAG",
                [b"RSIT".to_vec(), string("rootitem")].concat(),
                true,
            ),
            chunk(
                b"CHNS",
                [string("rsNamingScheme"), string("alternate")].concat(),
                true,
            ),
            chunk(
                b"CHNS",
                [string("rsColorScheme"), string("ymono")].concat(),
                true,
            ),
        ],
    );
    let module = |name: &str, kind: &str, id| {
        item(
            "rs.module",
            name,
            id,
            &[
                chunk(
                    b"ITAG",
                    [b"RSIT".to_vec(), string("moduleroot")].concat(),
                    true,
                ),
                chunk(b"ITAG", [b"RSID".to_vec(), string(kind)].concat(), true),
                chunk(
                    b"LINK",
                    [
                        string("rs.modules"),
                        1_u32.to_be_bytes().to_vec(),
                        vec![0; 4],
                    ]
                    .concat(),
                    true,
                ),
            ],
        )
    };
    let guide = item(
        "locator",
        "Hero_GUIDE_CTRL_LEFT_Arm_Forearm",
        6,
        &[chunk(
            b"ITAG",
            [b"RSIT".to_vec(), string("guide")].concat(),
            true,
        )],
    );
    let bytes = chunk(
        b"FORM",
        [
            b"LXOB".to_vec(),
            root,
            module("Hero_MODULE_LEFT_Arm", "std.arm.v2", 2),
            module("Hero_MODULE_CNTR_Spine", "std.spine", 3),
            module("Hero_MODULE_LEFT_Leg", "std.bipedLeg.v2", 4),
            module("Hero_MODULE_CNTR_Root", "std.joint", 5),
            module("Hero_MODULE_LEFT_Shoulder", "std.aimAtJoint", 7),
            guide,
        ]
        .concat(),
        false,
    );
    let rigs = lxo::acs3_rig_read::read(&bytes).unwrap();
    assert_eq!(rigs.len(), 1);
    assert_eq!(rigs[0].name, "Hero");
    assert!(rigs[0].alternate_names);
    assert_eq!(
        serde_json::to_value(rigs[0].colour_scheme).unwrap(),
        "ymono"
    );
    assert_eq!(rigs[0].modules[0].name, "Left.Arm");
    assert_eq!(rigs[0].guides[0].piece, "Forearm");

    let mapped = lxo::acs3_import::map(&rigs[0], &Default::default()).unwrap();
    let mut scene = Scene::default();
    let id = lxo::acs3_import::build(&mut scene, &mapped).unwrap();
    assert_eq!(scene.item(id).unwrap().name, "Hero_FOLDER_Rig");
    let rig = scene.character_rig(id).unwrap();
    let controller = rig.controller("arm.L.forearm").unwrap();
    assert_eq!(scene.rig_item_rgb(controller), Some([0.88, 0.8, 0.18]));
}
