//! Exercise the kit command binding, document guard, one-step history
//! and a second launch on a native save. No window or source application.
use super::*;
use operandi_core::{Command, kit_panel};
use serde_json::json;
use std::fs;

fn install(root: &Path) -> Operandi {
    let mut app = Operandi::empty_at(root.join("data"));
    let kit = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../kits/lwo_link");
    app.execute(&format!("operandi.kit.install path:{{{}}}", kit.display()));
    assert!(
        app.status.contains("Installed kit lwo_link"),
        "{}",
        app.status
    );
    app.execute("operandi.kit.enable id:lwo_link");
    let entries: Vec<_> = app
        .kit_ui
        .menus
        .iter()
        .filter(|entry| entry.kit == "lwo_link")
        .collect();
    assert_eq!(entries.len(), 10);
    let mut panels = std::collections::BTreeSet::new();
    for entry in entries {
        let id = entry
            .decl
            .command
            .strip_prefix("layout.window hash:kit.")
            .unwrap();
        assert!(panels.insert(id));
        assert!(kit_panel::panel(id).is_some(), "{id}");
    }
    assert!(panels.contains(PANEL));
    assert_eq!(kit_panel::panel(PANEL).unwrap().decl.buttons.len(), 6);
    app
}

fn set(key: &str, value: &str) {
    kit_panel::set(PANEL, key, &json!(value)).unwrap();
}

fn check(app: &mut Operandi, text: &str) {
    app.press_kit_panel_button(PANEL, 0);
    assert!(app.status.contains(text), "{}", app.status);
    assert_eq!(kit_panel::get(PANEL, "status").unwrap(), app.status);
    for key in ["channels", "send", "receive"] {
        assert_eq!(kit_panel::get(PANEL, key).unwrap(), json!(""));
    }
}

#[test]
fn installed_shot_review_requires_a_current_choice_and_saved_ownership() {
    let _turn = crate::render_kit_tests::TABLE
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let root = std::env::temp_dir().join(format!("Shot review {}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let original = root.join("Original shot.lws");
    let other = root.join("Layout edits.lws");
    let native = root.join("Selected.opscene");
    let bytes = "LWSC\n8\nAddNullObject 10000001 Goal\nObjectMotion\nNumChannels 1\nChannel 0\n{ Envelope\n  1\n  Key 1 0 3 0 0 0 0 0 0\n  Behaviors 1 1\n}\n";
    fs::write(&original, bytes).unwrap();
    fs::write(&other, bytes.replace("Key 1", "Key 7")).unwrap();
    let mut app = install(&root);
    app.request_open_path(original.clone());
    app.import_message = None;
    let id = app.editor.scene.items[0].id;
    app.execute(&format!("select.item item:{id}"));
    set("shot", original.to_str().unwrap());
    check(&mut app, "transforms — Shared, revision 1");
    for (button, message) in [
        (4, "Layout owns"),
        (5, "Either app owns"),
        (3, "Operandi owns"),
    ] {
        set("channels", "transforms");
        app.press_kit_panel_button(PANEL, button);
        assert!(app.status.contains(message), "{}", app.status);
        check(&mut app, "up to date");
    }
    app.execute(&format!("scene.saveAs filename:{{{}}}", native.display()));
    assert!(native.is_file(), "{}", app.status);
    app.execute("operandi.kit.disable id:lwo_link");
    drop(app);

    let mut app = install(&root.join("reopen"));
    app.request_open_path(native.clone());
    app.execute(&format!("select.item item:{id}"));
    let before = app.editor.scene.clone();
    set("shot", other.to_str().unwrap());
    check(&mut app, "transforms — Operandi, revision 4 — conflict");
    set("receive", "transforms");
    app.press_kit_panel_button(PANEL, 1);
    assert!(app.status.contains("Resolve Conflicts"), "{}", app.status);
    assert_eq!(app.editor.scene, before);
    app.press_kit_panel_button(PANEL, 2);
    assert!(app.status.contains("Check Shot Changes"), "{}", app.status);
    check(&mut app, "conflict");
    app.new_scene_tab();
    set("receive", "transforms");
    app.press_kit_panel_button(PANEL, 2);
    assert!(app.status.contains("Check Shot Changes"), "{}", app.status);
    app.switch_scene_now(0);
    app.execute(&format!(
        "operandi.lwoLink action:shotCheck shot:{{{}}}",
        other.display()
    ));
    assert!(app.status.contains("conflict"), "{}", app.status);
    let mark = app.editor.history_mark();
    set("receive", "transforms");
    app.press_kit_panel_button(PANEL, 2);
    assert!(app.status.contains("Received transforms"), "{}", app.status);
    assert_eq!(app.editor.steps_since(mark), 1);
    assert_eq!(
        app.editor.scene.item(id).unwrap().transform.translation.x,
        7.
    );
    app.editor.dispatch(Command::Undo).unwrap();
    assert_eq!(app.editor.scene, before);
    app.editor.dispatch(Command::Redo).unwrap();
    check(&mut app, "transforms — Operandi, revision 5 — up to date");
    app.execute(&format!(
        "operandi.channel.setValues channels:{id}:pos.X values:3"
    ));
    check(&mut app, "Operandi edited");
    set("send", "transforms");
    app.press_kit_panel_button(PANEL, 1);
    assert!(app.status.contains("-op-"), "{}", app.status);
    let copy = fs::read_dir(&root)
        .unwrap()
        .flatten()
        .find(|e| e.file_name().to_string_lossy().contains("-op-"))
        .unwrap()
        .path();
    assert_eq!(
        fs::read_to_string(copy).unwrap(),
        bytes.replace("Key 1", "Key 3")
    );
    assert_eq!(fs::read_to_string(&original).unwrap(), bytes);
    assert_eq!(
        fs::read_to_string(&other).unwrap(),
        bytes.replace("Key 1", "Key 7")
    );
    app.execute("operandi.kit.disable id:lwo_link");
    drop(app);
    fs::remove_dir_all(root).unwrap();
}
