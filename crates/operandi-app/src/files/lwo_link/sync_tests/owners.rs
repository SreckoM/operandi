//! Verify the installed panel, selected-link scope and typed dispatch.
use super::*;

const OWNERS: &str = "lwo_link.owners";

fn channels(value: &str) {
    kit_panel::set(OWNERS, "channels", &json!(value)).unwrap();
}

fn owners(app: &mut Operandi, root: &Path) {
    let (_, invite) = invitation(root, app);
    let old = app.editor.scene.clone();
    let mark = app.editor.history_mark();
    app.press_kit_panel_button(OWNERS, 0);
    assert!(
        app.status.contains("geometry — Shared, revision 1"),
        "{}",
        app.status
    );
    for button in [1, 2, 3] {
        app.press_kit_panel_button(OWNERS, button);
        assert!(app.status.contains("List the channels"), "{}", app.status);
    }
    for extra in [
        "file:unrelated.lwo",
        "shot:unrelated.lws",
        "replace:false",
        "replace:true",
        "send:geometry",
        "receive:uv",
    ] {
        app.execute(&format!(
            "operandi.lwoLink action:ownLayout channels:geometry {extra}"
        ));
        assert!(
            app.status.contains("only the selected link"),
            "{}",
            app.status
        );
    }
    app.execute("operandi.lwoLink action:ownOperandi");
    assert!(app.status.contains("List the channels"), "{}", app.status);
    assert_eq!(app.editor.scene, old);
    assert_eq!(app.editor.history_mark(), mark);
    channels("geometry, uv");
    app.press_kit_panel_button(OWNERS, 2);
    assert!(
        app.status.contains("geometry — Layout, revision 2"),
        "{}",
        app.status
    );
    assert!(app.status.contains("uv — Layout, revision 2"));
    assert_eq!(kit_panel::get(OWNERS, "channels").unwrap(), json!(""));
    assert_eq!(app.editor.steps_since(mark), 1);
    let after = app.editor.scene.clone();
    app.editor.dispatch(operandi_core::Command::Undo).unwrap();
    assert_eq!(app.editor.scene, old);
    app.editor.dispatch(operandi_core::Command::Redo).unwrap();
    assert_eq!(app.editor.scene, after);
    app.press_kit_panel_button(PANEL, 0);
    assert!(app.status.contains("Paired"), "{}", app.status);
    channels("geometry");
    app.press_kit_panel_button(OWNERS, 1);
    assert!(app.status.contains("Stop Sync"), "{}", app.status);
    app.press_kit_panel_button(OWNERS, 0);
    assert!(app.status.contains("geometry — Layout, revision 2"));
    assert_eq!(app.editor.scene, after);
    app.press_kit_panel_button(PANEL, 2);
    assert!(invite.with_extension("lwstop").exists());
    channels("geometry");
    app.press_kit_panel_button(OWNERS, 1);
    assert!(app.status.contains("geometry — Operandi, revision 3"));
    channels("uv");
    app.press_kit_panel_button(OWNERS, 3);
    assert!(app.status.contains("uv — Shared, revision 3"));
    assert!(app.status.contains("geometry — Operandi, revision 3"));
    assert_eq!(app.editor.steps_since(mark), 3);
    app.execute("operandi.lwoLink action:owners");
    assert!(app.status.contains("geometry — Operandi, revision 3"));
    let path = root.join("Saved.opscene");
    operandi_core::persistence::save(&path, &app.editor.scene).unwrap();
    app.editor.scene = operandi_core::persistence::load(&path).unwrap();
    app.press_kit_panel_button(OWNERS, 0);
    assert!(app.status.contains("geometry — Operandi, revision 3"));
    assert!(app.status.contains("uv — Shared, revision 3"));
    app.new_scene_tab();
    channels("geometry");
    app.press_kit_panel_button(OWNERS, 2);
    assert!(
        app.status.contains("original linked mesh"),
        "{}",
        app.status
    );
    app.switch_scene_now(0);
    app.press_kit_panel_button(OWNERS, 0);
    assert!(app.status.contains("geometry — Operandi, revision 3"));
}

#[test]
fn installed_owner_controls_require_explicit_channels_and_respect_active_pairing() {
    let _turn = crate::render_kit_tests::TABLE
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let root = std::env::temp_dir().join(format!("Link owners {}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let mut app = install(&root);
    owners(&mut app, &root);
    app.execute("operandi.kit.disable id:lwo_link");
    drop(app);
    fs::remove_dir_all(root).unwrap();
}
