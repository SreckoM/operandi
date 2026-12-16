use super::{Workspace, fixture, fs, open};
use operandi_core::interchange::lw_link::command::Invocation;
use operandi_core::{Editor, command_line, command_registry, kit_folder, kit_panel, persistence};
use std::path::Path;

const KIT: &str = "lwo_link";

fn stage_kit(source: &Path, stage: &Path) -> Vec<String> {
    fs::create_dir_all(stage.join("layout")).unwrap();
    let mut paths = vec![
        "kit.toml".to_owned(),
        "README.md".to_owned(),
        "layout/README.md".to_owned(),
    ];
    for entry in fs::read_dir(source.join("layout")).unwrap() {
        let name = entry.unwrap().file_name().into_string().unwrap();
        if name.starts_with("Operandi") && name.ends_with(".py") {
            paths.push(format!("layout/{name}"));
        }
    }
    paths.sort();
    assert!(paths.iter().any(|p| p == "layout/OperandiCheckpoint.py"));
    assert!(paths.iter().any(|p| p == "layout/OperandiSampleRig.py"));
    for path in &paths {
        fixture::write(&stage.join(path), &fs::read(source.join(path)).unwrap());
    }
    paths
}

fn require_registered_once(name: &str) {
    let matching = command_registry::COMMANDS
        .iter()
        .flat_map(|entry| entry.names())
        .filter(|declared| declared.eq_ignore_ascii_case(name))
        .count();
    assert_eq!(matching, 1, "registration count for {name}");
}

fn check_commands(manifest: &operandi_core::kit_manifest::KitManifest) {
    for command in [
        "operandi.mdd.attach",
        "operandi.mdd.relink",
        "operandi.mdd.export",
    ] {
        require_registered_once(command);
    }
    let mut hashes = std::collections::BTreeSet::new();
    for menu in &manifest.menus {
        let words = command_line::tokens(&menu.command).unwrap();
        assert_eq!(words[0], "layout.window");
        let hash = words[1].strip_prefix("hash:kit.lwo_link.").unwrap();
        assert!(
            hashes.insert(hash.to_owned()),
            "duplicate panel menu: {hash}"
        );
        assert!(manifest.panels.iter().any(|p| p.id == hash), "{hash}");
    }
    assert_eq!(manifest.menus.len(), manifest.panels.len());
    for panel in &manifest.panels {
        for button in &panel.buttons {
            let words = command_line::tokens(&button.command).unwrap();
            let name = &words[0];
            require_registered_once(name);
            if name == "operandi.lwoLink" {
                Invocation::bind(&words[1..]).unwrap();
            }
        }
    }
}

fn run_button(editor: &mut Editor, panel: &str, label: &str, extra: &[String]) -> String {
    let panel = kit_panel::panel(panel).unwrap();
    let button = panel
        .decl
        .buttons
        .iter()
        .find(|button| button.label == label)
        .unwrap();
    let words = command_line::tokens(&button.command).unwrap();
    let arguments = [&words[1..], extra].concat();
    Invocation::bind(&arguments)
        .unwrap()
        .execute(editor, &mut |_| true)
        .unwrap()
}

fn smoke_installed_transfer(dir: &Path) {
    let mut editor = Editor {
        scene: fixture::author(2),
        ..Editor::default()
    };
    let original = fixture::named(&editor.scene, "Body").id;
    editor.scene.select_item(Some(original));
    let object = dir.join("Installed.lwo");
    let create = run_button(
        &mut editor,
        "lwo_link.create",
        "Create Link from Selection",
        &[format!("file:{}", object.display())],
    );
    assert!(create.contains("Linked 1 layers"), "{create}");
    let original_bytes = fs::read(&object).unwrap();
    fixture::edit(&mut editor.scene, super::Channel::Geometry, 1);
    let send = run_button(
        &mut editor,
        "lwo_link.transfer",
        "Send to New Revision",
        &["channels:geometry".into()],
    );
    assert!(send.contains("Sent geometry"), "{send}");
    let native = dir.join("Installed.opscene");
    persistence::save(&native, &editor.scene).unwrap();
    open(&mut editor, &native);
    assert_eq!(editor.scene.selection.item, Some(original));
    let status = run_button(&mut editor, "lwo_link.transfer", "Check Changes", &[]);
    assert!(status.contains("up to date"), "{status}");
    assert_eq!(fs::read(&object).unwrap(), original_bytes);
}

#[test]
fn deterministic_package_and_clean_install_smoke() {
    let work = Workspace::new("clean-install");
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../kits/lwo_link");
    let stage = work.path.join("source");
    let paths = stage_kit(&root, &stage);
    let package = work.path.join("lwo_link-0.1.0-windows-x86_64.opkit");
    let repeat = work.path.join("rebuild.opkit");
    kit_folder::write_package(&stage, &package).unwrap();
    kit_folder::write_package(&stage, &repeat).unwrap();
    assert_eq!(fs::read(&package).unwrap(), fs::read(repeat).unwrap());

    let kits = work.path.join("Kits");
    let state_path = work.path.join("kits.toml");
    assert!(kit_folder::discover_all(&kits, None).is_empty());
    assert_eq!(kit_folder::install(&package, &kits, false).unwrap(), KIT);
    let mut entries = kit_folder::discover_all(&kits, None);
    assert_eq!(entries.len(), 1);
    let installed = entries.pop().unwrap();
    let mut state = kit_folder::KitState::read(&state_path);
    assert!(!state.is_on(&installed));
    assert!(state.set_on(&installed, true));
    state.write(&state_path).unwrap();
    assert!(kit_folder::KitState::read(&state_path).is_on(&installed));
    let manifest = installed.manifest.unwrap();
    assert_eq!(manifest.kit.api_version, 2);
    check_commands(&manifest);
    assert!(
        kit_folder::install(&package, &kits, false)
            .unwrap_err()
            .contains("already installed")
    );
    for path in &paths {
        assert_eq!(
            fs::read(root.join(path)).unwrap(),
            fs::read(kits.join(KIT).join(path)).unwrap()
        );
    }
    println!(
        "clean kit install verified {} files, {} menus and {} panels",
        paths.len(),
        manifest.menus.len(),
        manifest.panels.len()
    );
    kit_panel::set_kit_panels(KIT, &manifest.kit.name, &manifest.panels);
    smoke_installed_transfer(&work.path);
    kit_panel::forget_kit(KIT);
}
