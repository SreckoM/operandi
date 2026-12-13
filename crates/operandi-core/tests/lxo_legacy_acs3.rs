use operandi_core::lxo::{self, Candidate, Control};
use std::path::PathBuf;

fn parse(bytes: &[u8]) -> lxo::Result<Candidate> {
    lxo::parse(bytes, &mut Control::new(&mut |_| true))
}

const TAGS: &[u8] = include_bytes!("fixtures/lxo-legacy-acs3/proxy-tags.lxo");

#[test]
fn legacy_acs3_tags_and_layer_settings_keep_the_cage() {
    let candidate = parse(TAGS).unwrap();
    assert_eq!(candidate.report.meshes, 1);
    assert_eq!(candidate.report.points, 8);
    assert_eq!(candidate.report.polygons, 6);
    assert!(
        candidate
            .report
            .omissions
            .contains_key("ACS3 item metadata tags not imported")
    );
}

#[test]
fn legacy_acs3_layer_settings_do_not_admit_a_nonidentity_matrix() {
    let mut bytes = TAGS.to_vec();
    let layr = bytes.windows(4).position(|b| b == b"LAYR").unwrap();
    let matrix = bytes[layr + 8..]
        .windows(4)
        .position(|b| b == [0x3f, 0x80, 0, 0])
        .unwrap();
    bytes[layr + 8 + matrix] = 0x40;
    assert!(
        parse(&bytes)
            .unwrap_err()
            .detail
            .contains("unsupported layer")
    );
}

#[test]
fn legacy_acs3_locator_keeps_placement_and_hides_its_children() {
    let candidate = parse(include_bytes!("fixtures/lxo-legacy-acs3/proxy-parent.lxo")).unwrap();
    let scene = candidate.scene;
    let mesh = scene.items.iter().find(|i| i.is_mesh()).unwrap();
    let parent = scene.item(mesh.parent.unwrap()).unwrap();
    assert!(parent.locator.is_some());
    assert!(mesh.visible);
    assert!(!scene.shows(mesh));
    assert_eq!(scene.world_matrix(mesh.id).unwrap().w_axis.x, 2.0);
}

#[test]
fn legacy_acs3_unhandled_modifier_and_instance_leave_the_mesh() {
    for (bytes, omission) in [
        (
            &include_bytes!("fixtures/lxo-legacy-acs3/proxy-modifier.lxo")[..],
            "legacy chanMods links not imported",
        ),
        (
            &include_bytes!("fixtures/lxo-legacy-acs3/proxy-instance.lxo")[..],
            "legacy mesh instances (source meshes imported where possible)",
        ),
    ] {
        let candidate = parse(bytes).unwrap();
        assert_eq!(candidate.report.meshes, 1);
        assert!(candidate.report.omissions.contains_key(omission));
    }
}

#[test]
fn legacy_acs3_character_preset_reads_inline_setup_channels() {
    let candidate = parse(include_bytes!("fixtures/lxo-legacy-acs3/proxy-inline.lxp")).unwrap();
    let mesh = candidate.scene.items.iter().find(|i| i.is_mesh()).unwrap();
    assert_eq!(mesh.transform.translation.x, 3.0);
}

#[test]
fn legacy_acs3_bindings_and_attachments_survive_native_reopen() {
    use operandi_core::persistence;
    let proxy = parse(include_bytes!("fixtures/lxo-legacy-acs3/proxy-rig.lxp")).unwrap();
    let bound = parse(include_bytes!("fixtures/lxo-legacy-acs3/bound-cage.lxp")).unwrap();
    let reopen = |candidate: Candidate| {
        persistence::decode(&persistence::encode(&candidate.scene).unwrap()).unwrap()
    };
    let proxy = reopen(proxy);
    let rig = &proxy.character_rigs()[0];
    assert_eq!(rig.attachments.len(), 1);
    assert_eq!(
        Some(rig.attachments[0].joint),
        rig.joint("frontLeg.L.upLeg")
    );

    let bound = reopen(bound);
    let rig = &bound.character_rigs()[0];
    let mesh = bound.item(rig.bind_meshes[0]).unwrap();
    assert!(mesh.mesh_stack.is_some());
    assert_eq!(mesh.mesh.attributes.point_weights["bkp__Chest"].len(), 8);
}

#[test]
fn acs3_kit_samples_open() {
    let Some(kit) = std::env::var_os("ACS3_KIT") else {
        return;
    };
    let kit = PathBuf::from(kit);
    let kit = if kit.join("Samples").is_dir() {
        kit
    } else {
        kit.join("Kit/AutoCharacterSystem")
    };
    let mut files: Vec<_> = std::fs::read_dir(kit.join("Samples"))
        .unwrap()
        .map(|file| file.unwrap().path())
        .filter(|file| file.extension().is_some_and(|ext| ext == "lxo"))
        .collect();
    assert_eq!(files.len(), 14);
    files.extend(["Bolo", "Dog"].map(|name| kit.join(format!("Presets/Characters/{name}.lxp"))));
    files.sort();
    let mut problems = Vec::new();
    for file in files {
        let name = file.file_name().unwrap().to_string_lossy();
        match parse(&std::fs::read(&file).unwrap()) {
            Ok(c) => {
                eprintln!(
                    "{name}: {} meshes, {} rejected groups",
                    c.report.meshes,
                    c.report.rejected_groups.len()
                );
                eprintln!("{}", c.report.rejected_groups.join("\n"));
                eprintln!(
                    "{}",
                    c.report
                        .notes
                        .iter()
                        .filter(|n| n.contains("not rebuilt")
                            || n.contains("skin")
                            || n.contains("attachment"))
                        .cloned()
                        .collect::<Vec<_>>()
                        .join("\n")
                );
                let meshes = match name.as_ref() {
                    "Bolo.lxp" => 1,
                    name if name.contains("SpaceSwitching") => 3,
                    name if name.starts_with("Bolo_") => 2,
                    "Car_Start.lxo" => 5,
                    "Car_Rigged.lxo" => 6,
                    "Dog.lxp" => 52,
                    name if name.starts_with("Dog_") => 53,
                    _ => 45,
                };
                if c.report.meshes != meshes || c.report.polygons == 0 {
                    problems.push(format!(
                        "{name}: expected {meshes} meshes, got {}",
                        c.report.meshes
                    ));
                }
                let preset = match name.as_ref() {
                    "Bolo_Retarget_Rigged.lxo" => Some("acs3RetargetBiped"),
                    "Car_Rigged.lxo" => Some("acs3Car"),
                    "Dog.lxp" | "Dog_Rigged.lxo" => Some("quadruped"),
                    "Rex_Rigged.lxo" => Some("rex"),
                    "Bolo.lxp" => Some("acs3Biped"),
                    name if name.contains("_Rigged") || name.contains("SpaceSwitching") => {
                        Some("acs3Biped")
                    }
                    _ => None,
                };
                if let Some(preset) = preset
                    && !c
                        .scene
                        .character_rigs()
                        .iter()
                        .any(|rig| rig.preset == preset)
                {
                    problems.push(format!("{name}: no rebuilt {preset} Auto Rig"));
                }
                if matches!(name.as_ref(), "Bolo.lxp" | "Bolo_Rigged.lxo") {
                    let bound = c.scene.character_rigs().iter().any(|rig| {
                        rig.bind_meshes.iter().any(|&id| {
                            c.scene
                                .item(id)
                                .is_some_and(|mesh| mesh.mesh_stack.is_some())
                        })
                    });
                    if !bound {
                        problems.push(format!("{name}: missing skin on Bolo"));
                    }
                }
                if matches!(name.as_ref(), "Dog.lxp" | "Dog_Rigged.lxo") {
                    let proxies = c
                        .scene
                        .character_rigs()
                        .iter()
                        .flat_map(|rig| &rig.attachments)
                        .count();
                    if proxies != 52 {
                        problems.push(format!(
                            "{name}: expected 52 attached proxies, got {proxies}"
                        ));
                    }
                }
            }
            Err(e) => problems.push(format!("{name}: {e}")),
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}
