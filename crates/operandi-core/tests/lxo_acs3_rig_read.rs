use glam::DVec3;
use operandi_core::character_rig::Side;
use operandi_core::lxo::acs3_rig_read::{AcsRig, read};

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

fn item(kind: &str, name: &str, id: u32, records: &[Vec<u8>]) -> Vec<u8> {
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

fn tag(key: &[u8; 4], value: &str) -> Vec<u8> {
    chunk(b"ITAG", [&key[..], &s0(value)].concat(), true)
}

fn link(graph: &str, target: u32) -> Vec<u8> {
    chunk(
        b"LINK",
        [s0(graph), target.to_be_bytes().into(), vec![0; 4]].concat(),
        true,
    )
}

fn tie(target: u32) -> Vec<u8> {
    chunk(
        b"CLNK",
        [
            s0("chanLinks"),
            s0("wposMatrix"),
            target.to_be_bytes().into(),
            s0("wposMatrix"),
        ]
        .concat(),
        true,
    )
}

fn indexed_float(channel: u16, value: f32, setup: bool) -> Vec<u8> {
    let mut data = channel.to_be_bytes().to_vec();
    data.extend(2_u16.to_be_bytes());
    if setup {
        data.extend([0, 0]);
    }
    data.extend(value.to_be_bytes());
    chunk(b"CHAN", data, true)
}

fn action(name: &str, records: &[Vec<u8>]) -> Vec<u8> {
    chunk(
        b"ACTN",
        [s0(name), s0(name), vec![0; 4], records.concat()].concat(),
        false,
    )
}

fn select_item(id: u32) -> Vec<u8> {
    chunk(b"ITEM", id.to_be_bytes().into(), true)
}

fn form(kind: &[u8; 4], chunks: &[Vec<u8>]) -> Vec<u8> {
    chunk(b"FORM", [&kind[..], &chunks.concat()].concat(), false)
}

fn root(name: &str, id: u32) -> Vec<u8> {
    item(
        "rs.root",
        name,
        id,
        &[tag(b"RSIT", "rootitem"), tag(b"RSID", "test.rig")],
    )
}

fn module(name: &str, id: u32, root: u32, mut extra: Vec<Vec<u8>>) -> Vec<u8> {
    extra.extend([
        tag(b"RSIT", "moduleroot"),
        tag(b"RSID", "std.arm.v2"),
        link("rs.modules", root),
    ]);
    item("rs.module", name, id, &extra)
}

fn guide(name: &str, id: u32, mut links: Vec<Vec<u8>>) -> Vec<u8> {
    links.push(tag(b"RSIT", "guide"));
    item("locator", name, id, &links)
}

fn translation(id: u32, owner: u32, x: f32) -> Vec<u8> {
    item(
        "translation",
        "",
        id,
        &[link("xfrmCore", owner), indexed_float(0, x, false)],
    )
}

fn scene_fixture() -> Vec<u8> {
    form(
        b"LXOB",
        &[
            root("Hero__Rig (Folder)", 1),
            root("Other__Rig (Folder)", 2),
            module(
                "Hero__Left.Arm (Module)",
                3,
                1,
                vec![
                    tag(b"RSIS", r#"{"variant":"stretch"}"#),
                    tag(b"RSIG", r#"{"props":{"seg":3}}"#),
                    link("rs.submodules", 4),
                    link("rs.symmetricModule", 5),
                    link("rs.identifier", 20),
                ],
            ),
            module("Hero__Left.Shoulder (Module)", 4, 1, vec![]),
            module("Hero__Right.Arm (Module)", 5, 1, vec![]),
            module("Other__Left.Arm (Module)", 6, 2, vec![]),
            guide(
                "Hero__Left.Arm_Arm (Guide) (Ctrl)",
                20,
                vec![link("parent", 10), tie(21)],
            ),
            guide("Hero__Left.Shoulder_Tip (Guide) (Ctrl)", 21, vec![]),
            guide(
                "Hero__Left.Arm_Digit (Guide) (Ctrl)",
                22,
                vec![link("parent", 23), link("rs.xfrmLink", 20)],
            ),
            guide(
                "Hero__Left.Arm_DigitParent (Guide) (Ctrl)",
                23,
                vec![link("parent", 10)],
            ),
            guide(
                "Hero__Left.Arm_Cycle (Guide) (Ctrl)",
                24,
                vec![link("parent", 24)],
            ),
            item("locator", "Guide folder", 10, &[]),
            translation(30, 10, 10.),
            translation(31, 20, 1.),
            translation(32, 22, 3.),
            translation(33, 23, 4.),
            chunk(
                b"CHNM",
                [2_u32.to_be_bytes().into(), s0("pos.X"), s0("Blend")].concat(),
                false,
            ),
            action(
                "setup",
                &[
                    select_item(31),
                    indexed_float(0, 2., true),
                    select_item(50),
                    indexed_float(1, 0.75, true),
                ],
            ),
            action("scene", &[select_item(31), indexed_float(0, 99., true)]),
            item(
                "locator",
                "Hero__Left.Arm_Primary (Plug)",
                40,
                &[tag(b"RSIT", "plug"), link("rs.xfrmLink", 41)],
            ),
            item(
                "locator",
                "Hero__Left.Shoulder_Arm (Socket)",
                41,
                &[tag(b"RSIT", "socket")],
            ),
            item(
                "locator",
                "Hero__Left.Arm_Panel (Ctrl)",
                50,
                &[
                    chunk(b"UCHN", [s0("Blend"), s0("float")].concat(), true),
                    chunk(b"UCHN", [s0("String"), s0("string")].concat(), true),
                    indexed_float(1, 0.25, false),
                ],
            ),
            item(
                "group",
                "Bind Meshes",
                60,
                &[
                    tag(b"RSMG", "bmmesh"),
                    link("rs.metaRig", 1),
                    link("itemGroups", 61),
                    link("itemGroups", 24),
                ],
            ),
            item("mesh", "Body", 61, &[]),
            item("group", "Other__RootAssembly", 62, &[tag(b"RSST", "rig")]),
        ],
    )
}

#[test]
fn scene_reads_modules_guides_panels_and_bound_meshes() {
    let rigs = read(&scene_fixture()).unwrap();
    assert_eq!(rigs.len(), 2);
    let hero = &rigs[0];
    assert_eq!((&*hero.name, &*hero.preset_id), ("Hero", "test.rig"));
    let arm = &hero.modules[0];
    assert_eq!((&*arm.name, arm.side), ("Left.Arm", Side::Left));
    assert_eq!(arm.parent_module, Some(4));
    assert_eq!(arm.twin, Some(5));
    assert_eq!(hero.modules[2].twin, Some(3));
    assert_eq!(arm.variant.as_deref(), Some("stretch"));
    assert_eq!(arm.props["props"]["seg"], 3);
    assert_eq!(arm.plugged_into, Some((4, "Arm".into())));
    assert_eq!(hero.bind_meshes, [61]);
    assert_eq!(rigs[1].modules.len(), 1);
    assert!(rigs[1].bind_meshes.is_empty());
    assert!(
        rigs[1]
            .skipped
            .iter()
            .any(|message| message.contains("RootAssembly"))
    );

    let arm_guide = &hero.guides[0];
    assert_eq!(arm_guide.module, 3);
    assert_eq!(arm_guide.piece, "Arm");
    assert_eq!(arm_guide.world.w_axis.truncate(), DVec3::new(12., 0., 0.));
    assert_eq!(hero.guides[1].tied_to, Some(20));
    assert_eq!(hero.guides[1].world, arm_guide.world);
    assert_eq!(hero.guides[2].linked_to, Some(20));
    assert_eq!(
        hero.guides[2].world.w_axis.truncate(),
        DVec3::new(19., 0., 0.)
    );
    assert_eq!(
        hero.guides[3].world.w_axis.truncate(),
        DVec3::new(14., 0., 0.)
    );
    assert!(hero.skipped.iter().any(|message| message.contains("Cycle")));
    let panel = &hero.panels[0];
    assert_eq!(panel.module, 3);
    assert_eq!(panel.channels, [("Blend".to_owned(), 0.75)]);
}

#[test]
fn setup_string_overrides_rotation_order_and_world_uses_trs() {
    let inline = |name: &str, value: f32| {
        chunk(
            b"CHNL",
            [
                s0(name),
                2_u16.to_be_bytes().into(),
                value.to_be_bytes().into(),
            ]
            .concat(),
            true,
        )
    };
    let order = |index: u32| {
        chunk(
            b"CHNL",
            [
                s0("order"),
                1_u16.to_be_bytes().into(),
                index.to_be_bytes().into(),
            ]
            .concat(),
            true,
        )
    };
    let vector = chunk(
        b"CHNV",
        [
            s0("scl"),
            2_u16.to_be_bytes().into(),
            1_u16.to_be_bytes().into(),
            s0("X"),
            2_f32.to_be_bytes().into(),
        ]
        .concat(),
        true,
    );
    let quarter_turn = std::f32::consts::FRAC_PI_2;
    let bytes = form(
        b"LXOB",
        &[
            root("Rig__Rig (Folder)", 1),
            module("Rig__Arm (Module)", 2, 1, vec![]),
            guide("Rig__Arm_A (Guide) (Ctrl)", 3, vec![]),
            guide("Rig__Arm_B (Guide) (Ctrl)", 4, vec![]),
            item(
                "translation",
                "",
                5,
                &[link("xfrmCore", 3), inline("pos.X", 3.)],
            ),
            item("scale", "", 6, &[link("xfrmCore", 3), vector]),
            item(
                "rotation",
                "",
                7,
                &[
                    link("xfrmCore", 3),
                    inline("rot.X", quarter_turn),
                    inline("rot.Z", quarter_turn),
                    order(5),
                ],
            ),
            item(
                "rotation",
                "",
                8,
                &[
                    link("xfrmCore", 4),
                    inline("rot.X", quarter_turn),
                    inline("rot.Z", quarter_turn),
                    order(5),
                ],
            ),
            chunk(
                b"CHNM",
                [1_u32.to_be_bytes().into(), s0("order")].concat(),
                false,
            ),
            action(
                "setup",
                &[
                    select_item(7),
                    chunk(
                        b"CHNS",
                        [0_u32.to_be_bytes().into(), s0("xyz")].concat(),
                        true,
                    ),
                ],
            ),
        ],
    );
    let rigs = read(&bytes).unwrap();
    let guides = &rigs[0].guides;
    // XYZ sends X through the Z rotation last; ZYX then turns the rotated X about X.
    assert!(
        guides[0]
            .world
            .transform_point3(DVec3::X)
            .abs_diff_eq(DVec3::new(3., 2., 0.), 1e-6)
    );
    assert!(
        guides[1]
            .world
            .transform_point3(DVec3::X)
            .abs_diff_eq(DVec3::Z, 1e-6)
    );
}

#[test]
fn no_roots_and_bad_framing() {
    let empty = form(b"LXOB", &[]);
    assert!(read(&empty).unwrap().is_empty());
    assert!(read(&empty[..11]).is_err());
    assert!(read(&form(b"LXPM", &[])).is_err());
}

fn preset(name: &str) -> AcsRig {
    let kit = std::env::var_os("ACS3_KIT").expect("set ACS3_KIT to Kit/AutoCharacterSystem");
    let path = std::path::PathBuf::from(kit)
        .join("Presets/Rigs")
        .join(format!("{name}.lxp"));
    let bytes = std::fs::read(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    let mut rigs = read(&bytes).unwrap_or_else(|error| panic!("{name}: {error}"));
    assert_eq!(rigs.len(), 1, "{name}");
    let rig = rigs.pop().unwrap();
    assert!(!rig.guides.is_empty(), "{name}");
    assert!(
        rig.guides.iter().all(|guide| guide.world.is_finite()),
        "{name}"
    );
    rig
}

#[test]
#[ignore = "requires the public ACS3 presets (set ACS3_KIT)"]
fn biped_preset_has_the_arm_connection_and_mirrored_guides() {
    let rig = preset("Biped");
    // ACS3 6805cdf has 26 rs.module records and a separate rs.root.
    assert_eq!(rig.modules.len(), 26);
    assert_eq!(
        rig.guides
            .iter()
            .filter(|guide| guide.piece == "EyeballSpace")
            .count(),
        2
    );
    assert!(rig.skipped.is_empty(), "{:?}", rig.skipped);
    let arm = rig
        .modules
        .iter()
        .find(|module| module.name == "Left.Arm")
        .unwrap();
    let shoulder = rig
        .modules
        .iter()
        .find(|module| module.name == "Left.Shoulder")
        .unwrap();
    assert_eq!(arm.side, Side::Left);
    assert_eq!(arm.kind, "std.arm.v2");
    assert_eq!(arm.plugged_into, Some((shoulder.item, "Socket".into())));
    let guide = rig
        .guides
        .iter()
        .find(|guide| guide.module == arm.item && guide.piece == "Arm")
        .unwrap();
    assert!(guide.world.w_axis.x > 0.);

    let mut pairs = 0;
    for module in rig
        .modules
        .iter()
        .filter(|module| module.side == Side::Left)
    {
        let Some(twin) = module.twin else { continue };
        for left in rig
            .guides
            .iter()
            .filter(|guide| guide.module == module.item)
        {
            let Some(right) = rig
                .guides
                .iter()
                .find(|guide| guide.module == twin && guide.piece == left.piece)
            else {
                continue;
            };
            let left_pos = left.world.w_axis.truncate();
            let right_pos = right.world.w_axis.truncate();
            assert!(
                (left_pos.x + right_pos.x).abs() < 1e-3,
                "{} {}: {left_pos} vs {right_pos}",
                module.name,
                left.piece
            );
            pairs += 1;
        }
    }
    assert!(pairs > 20);
}

#[test]
#[ignore = "requires the public ACS3 presets (set ACS3_KIT)"]
fn retarget_biped_preset_has_a_retarget_root() {
    let rig = preset("Retarget_Biped");
    assert_eq!(rig.preset_id, "std.bipedRetarget");
    assert_eq!(rig.modules.len(), 28);
    assert!(
        rig.modules
            .iter()
            .any(|module| module.kind == "std.bpdRetargetRoot")
    );
}

#[test]
#[ignore = "requires the public ACS3 presets (set ACS3_KIT)"]
fn quadruped_and_car_presets_keep_their_module_kinds() {
    let quad = preset("Quadruped");
    assert_eq!(
        quad.modules
            .iter()
            .filter(|module| module.kind == "std.quadLeg")
            .count(),
        4
    );
    let car = preset("Car");
    assert_eq!(car.guides.len(), 4);
    assert!(
        car.modules
            .iter()
            .any(|module| module.kind == "std.pathCarBody")
    );
}
