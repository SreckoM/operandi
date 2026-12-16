//! Opt-in package smoke through the host's command and panel dispatch.
use crate::Operandi;
use glam::DVec3;
use operandi_core::{Mesh, interchange, kit_folder, kit_panel};
use serde_json::json;
use std::fs;
use std::path::{Path, PathBuf};

const KIT: &str = "lwo_link";
const CREATE: &str = "lwo_link.create";
const TRANSFER: &str = "lwo_link.transfer";
const SYNC: &str = "lwo_link.sync";

fn press(app: &mut Operandi, panel: &str, label: &str) {
    let form = kit_panel::panel(panel).expect("enabled kit should register the panel");
    let index = form
        .decl
        .buttons
        .iter()
        .position(|b| b.label == label)
        .unwrap_or_else(|| panic!("missing {label} on {panel}"));
    app.press_kit_panel_button(panel, index);
}

fn lightwave_menus(app: &Operandi) -> usize {
    app.kit_ui
        .menus
        .iter()
        .filter(|menu| menu.kit == KIT)
        .count()
}

fn install(app: &mut Operandi, package: &Path) -> usize {
    assert!(kit_folder::is_package(package));
    let manifest = kit_folder::Package::read(package).unwrap().manifest;
    assert_eq!(manifest.kit.id, KIT);
    let menu_count = manifest.menus.len();
    app.execute("operandi.kit.list");
    assert!(!app.status.contains(KIT), "{}", app.status);
    app.execute(&format!(
        "operandi.kit.install path:{{{}}}",
        package.display()
    ));
    assert!(
        app.status.contains("Installed kit lwo_link, off"),
        "{}",
        app.status
    );
    assert!(kit_panel::panel(CREATE).is_none());
    assert_eq!(lightwave_menus(app), 0);
    app.execute("operandi.kit.enable id:lwo_link");
    assert_eq!(lightwave_menus(app), menu_count, "{}", app.status);
    for panel in manifest.panels {
        let registered = kit_panel::panel(&format!("{KIT}.{}", panel.id)).unwrap();
        assert_eq!(registered.decl, panel);
    }
    menu_count
}

fn edited_geometry(app: &mut Operandi, root: &Path) -> u64 {
    app.run(operandi_core::Command::NewMesh);
    let item = app.editor.scene.selection.item.unwrap();
    assert_eq!(app.name, app.editor.scene.item(item).unwrap().name);
    app.editor.scene.item_mut(item).unwrap().mesh =
        Mesh::box_mesh(DVec3::ZERO, DVec3::ONE, 1).unwrap().into();
    let original = root.join("Installed Object.lwo");
    kit_panel::set(CREATE, "file", &json!(original)).unwrap();
    press(app, CREATE, "Create Link from Selection");
    assert!(app.status.contains("Linked 1 layers"), "{}", app.status);
    let source = fs::read(&original).unwrap();

    let mesh = &mut app.editor.scene.item_mut(item).unwrap().mesh;
    mesh.vertices[0].x += 0.125;
    let points = mesh.vertices.clone();
    press(app, TRANSFER, "Send to New Revision");
    assert!(app.status.contains("Sent geometry"), "{}", app.status);
    assert_eq!(fs::read(&original).unwrap(), source);
    let outputs: Vec<_> = fs::read_dir(root)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "lwo") && path != &original)
        .collect();
    assert_eq!(outputs.len(), 1);
    let sent = interchange::import(&outputs[0]).unwrap();
    assert_eq!(
        sent.scene
            .items
            .iter()
            .find(|i| i.is_mesh())
            .unwrap()
            .mesh
            .vertices,
        points
    );
    item
}

fn check_idle_sync(app: &mut Operandi) {
    if kit_panel::panel(SYNC).is_none() {
        return;
    }
    press(app, SYNC, "Check for Updates");
    let status = kit_panel::get(SYNC, "status").unwrap();
    assert_eq!(status, json!("Pair the selected link first"));
    press(app, SYNC, "Stop Sync");
    assert!(app.status.starts_with("Stopped."), "{}", app.status);
}

#[test]
#[ignore = "set OPERANDI_PHASE10_OPKIT and a new OPERANDI_PHASE10_HOST_OUTPUT"]
fn installed_lightwave_package_dispatches_host_panel_actions() {
    let _turn = crate::render_kit_tests::TABLE
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let package = PathBuf::from(std::env::var_os("OPERANDI_PHASE10_OPKIT").unwrap());
    let root = PathBuf::from(std::env::var_os("OPERANDI_PHASE10_HOST_OUTPUT").unwrap());
    assert!(package.is_absolute() && root.is_absolute());
    fs::create_dir(&root).expect("use a new directory for the host smoke");
    let profile = root.join("profile");
    fs::create_dir(&profile).unwrap();
    let mut app = Operandi::empty_at(profile.clone());
    let menus = install(&mut app, &package);
    let selected = edited_geometry(&mut app, &root);
    check_idle_sync(&mut app);
    let native = root.join("Installed Scene.opscene");
    app.execute(&format!("scene.saveAs filename:{{{}}}", native.display()));
    assert!(native.is_file(), "{}", app.status);
    drop(app);

    kit_panel::forget_kit(KIT);
    let mut reopened = Operandi::empty_at(profile);
    reopened.load_kits();
    assert_eq!(lightwave_menus(&reopened), menus);
    reopened.request_open_path(native.clone());
    assert_eq!(
        reopened.path.as_deref(),
        Some(native.as_path()),
        "{}",
        reopened.status
    );
    assert_eq!(reopened.editor.scene.selection.item, Some(selected));
    press(&mut reopened, TRANSFER, "Check Changes");
    assert!(
        reopened.status.contains("up to date"),
        "{}",
        reopened.status
    );
    assert_eq!(
        kit_panel::get(TRANSFER, "status").unwrap(),
        json!(reopened.status)
    );
    reopened.execute("operandi.kit.disable id:lwo_link");
    assert!(kit_panel::panel(TRANSFER).is_none());
    assert_eq!(lightwave_menus(&reopened), 0);
}
