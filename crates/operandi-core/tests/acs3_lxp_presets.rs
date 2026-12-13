//! ACS3's own pose and action presets (`assets/acs3`, MIT) load onto the
//! matching Auto Rig (lane 3d).
use operandi_core::character_rig::CharacterRig;
use operandi_core::lxo::acs3_lxp_presets;
use operandi_core::*;
use std::path::PathBuf;

fn run(e: &mut Editor, line: &str) {
    command_line::run_line(e, line)
        .expect("headless command")
        .unwrap_or_else(|err| panic!("{line}: {err}"));
}

fn rig(e: &Editor) -> CharacterRig {
    e.scene.character_rigs()[0].clone()
}

fn built(preset: &str) -> Editor {
    let mut e = Editor::default();
    run(&mut e, &format!("operandi.acs.rigAdd preset:{preset}"));
    run(&mut e, "operandi.acs.build");
    e
}

fn asset(rel: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/acs3")
        .join(rel)
}

#[test]
fn controller_keys_follow_acs3_standard_names() {
    for (name, key) in [
        ("Left.Arm_FKMain (Ctrl)", Some("LArmxFKMain")),
        (
            "Bolo__Right.BackLeg_RevFoot (Ctrl)",
            Some("RBackLegxRevFoot"),
        ),
        ("Spine_Lower (Ctrl)", Some("CSpinexLower")),
        ("Spine_Lower (Guide)", None),
    ] {
        assert_eq!(
            acs3_lxp_presets::controller_key(name).as_deref(),
            key,
            "{name}"
        );
    }
}

#[test]
#[ignore = "diagnostic: cargo test --workspace -- acs3_lxp_presets::report --ignored --nocapture"]
fn report() {
    for (preset, folder) in [
        ("biped", "Poses/Biped"),
        ("retargetBiped", "Poses/Biped"),
        ("rex", "Poses/Rex"),
        ("quadruped", "Poses/Dog"),
        ("biped", "Poses/Bolo"),
        ("bipedAdv", "Poses/Bolo/Advanced"),
        ("biped", "Poses/Bolo/Hands"),
        ("car", "Actions/Car"),
    ] {
        let e = built(preset);
        let r = rig(&e);
        for f in std::fs::read_dir(asset(folder)).unwrap() {
            let p = f.unwrap().path();
            if p.extension().is_none_or(|x| x != "lxp") {
                continue;
            }
            let l = acs3_lxp_presets::load(&e.scene, &r, &std::fs::read(&p).unwrap()).unwrap();
            let mut sk: Vec<_> = l
                .skipped
                .iter()
                .map(|s| s.chars().take(28).collect::<String>())
                .collect();
            sk.sort();
            sk.dedup();
            println!(
                "{preset} {}: {} values, {} curves, {} skipped {:?}",
                p.file_name().unwrap().to_string_lossy(),
                l.preset.values.len(),
                l.preset.curves.len(),
                l.skipped.len(),
                &sk[..sk.len().min(12)]
            );
        }
    }
}

fn value(e: &Editor, role: &str, channel: &str) -> f64 {
    let item = rig(e).controller(role).unwrap();
    animation::read(&e.scene, &animation::ChannelKey::new(item, channel)).unwrap()
}

#[test]
fn an_acs3_pose_loads_onto_the_matching_rig_in_one_undo_step() {
    let mut e = built("rex");
    let path = asset("Poses/Rex/Walk.lxp");
    let loaded =
        acs3_lxp_presets::load(&e.scene, &rig(&e), &std::fs::read(&path).unwrap()).unwrap();
    // Most of the pose finds its controllers; space switchers and the
    // arms' space offsets don't exist on our rig and are skipped.
    assert!(
        loaded.preset.values.len() > 250,
        "{}",
        loaded.preset.values.len()
    );
    assert!(loaded.skipped.len() < 20, "{:?}", loaded.skipped);
    let (id, want) = loaded
        .preset
        .values
        .iter()
        .find(|(k, v)| k.ends_with(":rot.X") && v.abs() > 0.05)
        .map(|(k, v)| (k.clone(), *v))
        .expect("a turned controller");
    let (role, channel) = id.split_once(':').unwrap();
    let before = value(&e, role, channel);
    run(
        &mut e,
        &format!("operandi.acs.presetLoad filename:{}", path.display()),
    );
    assert!((value(&e, role, channel) - want).abs() < 1e-5);
    e.dispatch(Command::Undo).unwrap();
    assert!((value(&e, role, channel) - before).abs() < 1e-9);
}

#[test]
fn an_acs3_action_puts_its_curves_on_the_car() {
    let mut e = built("car");
    let path = asset("Actions/Car/SampleRide.lxp");
    run(
        &mut e,
        &format!("operandi.acs.presetLoad filename:{}", path.display()),
    );
    let r = rig(&e);
    let keyed = r
        .controllers
        .iter()
        .filter(|p| {
            e.scene
                .animation
                .channels
                .iter()
                .any(|(k, c)| k.item == p.item && c.curve.keys.len() > 1)
        })
        .count();
    assert!(keyed >= 1, "no controller took the action's curves");
}

#[test]
fn a_pose_for_another_rig_is_refused() {
    let mut e = built("car");
    let path = asset("Poses/Dog/Sniff.lxp");
    let err = command_line::run_line(
        &mut e,
        &format!("operandi.acs.presetLoad filename:{}", path.display()),
    )
    .unwrap()
    .unwrap_err();
    assert!(err.contains("match this rig"), "{err}");
}

#[test]
fn the_samples_install_once_into_the_rig_presets_folder() {
    use operandi_core::character_rig::acs3_samples;
    let dir = std::env::temp_dir().join(format!("acs3-samples-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(
        acs3_samples::install(&dir).unwrap(),
        acs3_samples::FILES.len()
    );
    assert!(
        dir.join(acs3_samples::FOLDER)
            .join("Poses/Rex/Walk.lxp")
            .is_file()
    );
    assert_eq!(acs3_samples::install(&dir).unwrap(), 0);
    let _ = std::fs::remove_dir_all(&dir);
}
