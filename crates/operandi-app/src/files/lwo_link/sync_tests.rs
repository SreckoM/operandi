//! Generated observations through the installed kit's actual command buttons.
use super::*;
use operandi_core::{kit_panel, kits::kit_get::sha256_hex};
use serde_json::{Value, json};
use std::fs;
use std::path::PathBuf;

mod author;
mod owners;

const PANEL: &str = "lwo_link.sync";
const WATCH: &str = "0123456789abcdef0123456789abcdef";
const SUFFIX: &str = "9876543210abcdef9876543210abcdef";

fn set(key: &str, value: Value) {
    kit_panel::set(PANEL, key, &value).unwrap();
}

fn file_hash(p: &Path) -> String {
    sha256_hex(&fs::read(p).unwrap())
}

fn key(p: &Path) -> String {
    let mut name = p.to_str().unwrap().to_owned();
    if cfg!(windows) {
        name = name.replace('\\', "/").to_ascii_lowercase();
    }
    sha256_hex(name.as_bytes())
}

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
    app
}

fn invitation(root: &Path, app: &mut Operandi) -> (u64, PathBuf) {
    let obj = root.join("Box.lwo");
    let shot = root.join("Test Shot.lws");
    app.editor.scene.new_mesh().unwrap();
    let id = app.editor.scene.selected_items()[0];
    app.editor.scene.item_mut(id).unwrap().mesh =
        operandi_core::Mesh::box_mesh(glam::DVec3::ZERO, glam::DVec3::ONE, 1)
            .unwrap()
            .into();
    app.execute(&format!(
        "operandi.lwoLink action:create file:{{{}}}",
        obj.display()
    ));
    fs::write(&shot, b"LWSC\n8\nLoadObjectLayer 1 10000000 Box.lwo\n").unwrap();
    app.execute(&format!(
        "operandi.lwoLink action:reconnect file:{{{}}} shot:{{{}}}",
        obj.display(),
        shot.display()
    ));
    assert!(app.status.contains("Reconnected"), "{}", app.status);
    let invite = root.join(format!("Test Shot-watch-{WATCH}.lwobs"));
    let value = json!({
        "version":1, "watch":WATCH, "target":"10000000",
        "object_key":key(&obj), "shot_key":key(&shot),
        "object_sha":file_hash(&obj), "shot_sha":file_hash(&shot),
    });
    fs::write(&invite, serde_json::to_vec(&value).unwrap()).unwrap();
    set("file", json!(invite));
    (id, invite)
}

fn checkpoint(app: &Operandi, id: u64, invite: &Path, suffix: &str) {
    let mut other = app.editor.clone();
    other
        .lwo_link("detach", Path::new(""), None, "geometry", false)
        .unwrap();
    other.scene.item_mut(id).unwrap().mesh.vertices[0].x += 0.375;
    let obj = invite.with_file_name(format!("Box-checkpoint-{suffix}.lwo"));
    let shot = invite.with_file_name(format!("Test Shot-checkpoint-{suffix}.lws"));
    other
        .lwo_link("create", &obj, None, "geometry", false)
        .unwrap();
    fs::write(
        &shot,
        format!("LWSC\n8\nLoadObjectLayer 1 10000000 Box-checkpoint-{suffix}.lwo\n"),
    )
    .unwrap();
    let peer: Value =
        serde_json::from_slice(&fs::read(invite.with_extension("lwack")).unwrap()).unwrap();
    let note = json!({"peer":peer, "events":40650, "checkpoint":suffix,
        "object_sha":file_hash(&obj), "shot_sha":file_hash(&shot)});
    fs::write(
        invite.with_extension("lwnote"),
        serde_json::to_vec(&note).unwrap(),
    )
    .unwrap();
}

fn draw(app: &mut Operandi, ctx: &egui::Context) {
    let _ = ctx.run(Default::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| app.kit_panel_ui(ui, PANEL));
    });
}

fn shared(app: &Operandi) -> bool {
    app.lwo_observer.as_ref().is_some_and(|observer| {
        observer
            .notice
            .message()
            .is_some_and(|text| text.contains("40650 callbacks"))
    })
}

fn wait_for_notice(app: &mut Operandi, ctx: &egui::Context) {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    loop {
        draw(app, ctx);
        if shared(app) {
            return;
        }
        assert!(std::time::Instant::now() < deadline, "{}", app.status);
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

#[test]
fn replacement_in_the_same_tab_requires_stop_and_a_fresh_pair() {
    let _turn = crate::render_kit_tests::TABLE
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let root = std::env::temp_dir().join(format!("Replaced Link {}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let mut app = install(&root);
    let (id, invite) = invitation(&root, &mut app);
    let tab = app.scenes.active_tab().id;
    let original = app.editor.identities.document_token();
    let ctx = egui::Context::default();
    app.press_kit_panel_button(PANEL, 0);
    assert!(app.status.contains("Paired"), "{}", app.status);
    checkpoint(&app, id, &invite, SUFFIX);
    wait_for_notice(&mut app, &ctx);

    // Preserve even the runtime item stamp. The document owner alone changes.
    let scene = app.editor.scene.clone();
    app.editor = operandi_core::Editor::default();
    app.editor.scene = scene.clone();
    assert_eq!(tab, app.scenes.active_tab().id);
    assert_eq!(scene.items.stamp(), app.editor.scene.items.stamp());
    let replacement = app.editor.identities.document_token();
    assert_ne!(original, replacement);
    let mark = app.editor.history_mark();
    draw(&mut app, &ctx);
    assert!(!shared(&app));
    set("receive", json!("geometry"));
    for button in [1, 3, 4, 5] {
        app.press_kit_panel_button(PANEL, button);
        assert!(
            app.status.contains("paired document was replaced"),
            "{}",
            app.status
        );
        assert_eq!(app.editor.scene, scene);
        assert_eq!(app.editor.history_mark(), mark);
    }

    app.press_kit_panel_button(PANEL, 2);
    assert!(app.lwo_observer.is_none());
    assert!(invite.with_extension("lwstop").is_file());
    app.press_kit_panel_button(PANEL, 0);
    assert!(app.status.contains("already used"), "{}", app.status);
    let watch = "00112233445566778899aabbccddeeff";
    let fresh = root.join(format!("Test Shot-watch-{watch}.lwobs"));
    let mut record: Value = serde_json::from_slice(&fs::read(&invite).unwrap()).unwrap();
    record["watch"] = json!(watch);
    fs::write(&fresh, serde_json::to_vec(&record).unwrap()).unwrap();
    set("file", json!(fresh));
    app.press_kit_panel_button(PANEL, 0);
    assert!(app.status.contains("Paired"), "{}", app.status);
    checkpoint(&app, id, &fresh, "ffeeddccbbaa99887766554433221100");

    // An ordinary mesh edit changes the item stamp but preserves the document.
    app.editor.scene.item_mut(id).unwrap().mesh.vertices[0].x += 0.125;
    let edited = app.editor.scene.clone();
    assert_ne!(scene.items.stamp(), edited.items.stamp());
    wait_for_notice(&mut app, &ctx);
    app.press_kit_panel_button(PANEL, 1);
    assert!(app.status.contains("geometry conflict"), "{}", app.status);
    set("receive", json!("geometry"));
    app.press_kit_panel_button(PANEL, 4);
    assert!(app.status.contains("Received geometry"), "{}", app.status);
    assert_eq!(app.editor.identities.document_token(), replacement);
    app.press_kit_panel_button(PANEL, 5);
    assert_eq!(app.editor.scene, edited);
    assert!(app.lwo_observer.is_none());
    app.execute("operandi.kit.disable id:lwo_link");
    drop(app);
    fs::remove_dir_all(root).unwrap();
}

fn exercise(app: &mut Operandi, root: &Path) {
    let (id, invite) = invitation(root, app);
    let raw = fs::read(root.join("Box.lwo")).unwrap();
    let mark = app.editor.history_mark();
    let before = app.editor.scene.clone();
    set("send", json!("uv"));
    set("receive", json!("geometry"));
    app.press_kit_panel_button(PANEL, 0);
    assert!(app.status.contains("Paired"), "{}", app.status);
    for field in ["send", "receive"] {
        assert_eq!(kit_panel::get(PANEL, field).unwrap(), json!(""));
    }
    app.new_scene_tab();
    app.press_kit_panel_button(PANEL, 1);
    assert!(
        app.status.contains("Return to the paired scene"),
        "{}",
        app.status
    );
    app.switch_scene_now(0);
    app.press_kit_panel_button(PANEL, 1);
    assert!(app.status.contains("Waiting for Layout"), "{}", app.status);
    checkpoint(app, id, &invite, SUFFIX);
    let ctx = egui::Context::default();
    wait_for_notice(app, &ctx);
    assert!(app.status.contains("Waiting for Layout"));
    assert_eq!(app.editor.scene, before);
    assert_eq!(app.editor.history_mark(), mark);
    set("file", json!(root.join("different.lwobs")));
    draw(app, &ctx);
    assert!(!shared(app));
    set("file", json!(invite));
    wait_for_notice(app, &ctx);
    let note = invite.with_extension("lwnote");
    let bytes = fs::read(&note).unwrap();
    let mut value: Value = serde_json::from_slice(&bytes).unwrap();
    value["events"] = json!(40_649);
    fs::write(&note, serde_json::to_vec(&value).unwrap()).unwrap();
    app.press_kit_panel_button(PANEL, 1);
    assert!(!shared(app));
    assert!(app.status.contains("does not match"), "{}", app.status);
    assert_eq!(app.editor.history_mark(), mark);
    fs::write(&note, bytes).unwrap();
    app.press_kit_panel_button(PANEL, 1);
    assert!(
        app.status.contains("geometry from Layout"),
        "{}",
        app.status
    );
    assert_eq!(app.editor.scene, before);
    assert_eq!(app.editor.history_mark(), mark);
    app.press_kit_panel_button(PANEL, 3);
    assert!(
        app.status.contains("List at least one changed channel"),
        "{}",
        app.status
    );
    assert_eq!(app.editor.history_mark(), mark);
    set("send", json!("geometry"));
    app.press_kit_panel_button(PANEL, 3);
    assert!(app.status.contains("side that edited"), "{}", app.status);
    set("send", json!(""));
    set("receive", json!("geometry"));
    app.press_kit_panel_button(PANEL, 3);
    assert!(app.status.contains("Received geometry"), "{}", app.status);
    assert!(app.status.contains("Stop Sync"));
    assert_eq!(app.status.matches(".lwo").count(), 1);
    assert_eq!(app.status.matches(".lws").count(), 1);
    assert_eq!(app.editor.steps_since(mark), 1);
    let x = app.editor.scene.item(id).unwrap().mesh.vertices[0].x;
    assert_eq!(x - before.item(id).unwrap().mesh.vertices[0].x, 0.375);
    let scene = root.join("Accepted.opscene");
    operandi_core::persistence::save(&scene, &app.editor.scene).unwrap();
    let restored = operandi_core::persistence::load(&scene).unwrap();
    assert_eq!(restored.item(id).unwrap().mesh.vertices[0].x, x);
    app.press_kit_panel_button(PANEL, 5);
    assert!(app.status.contains("Undid the paired"), "{}", app.status);
    assert_eq!(app.editor.scene, before);
    app.press_kit_panel_button(PANEL, 0);
    assert!(app.status.contains("already used"), "{}", app.status);
    assert_eq!(fs::read(root.join("Box.lwo")).unwrap(), raw);
    app.press_kit_panel_button(PANEL, 2);
    assert!(app.status.contains("Stopped"));
}

#[test]
fn installed_panel_checks_applies_reopens_and_rolls_back_one_step() {
    let _turn = crate::render_kit_tests::TABLE
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let root = std::env::temp_dir().join(format!("Paired Link {}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let mut app = install(&root);
    exercise(&mut app, &root);
    app.execute("operandi.kit.disable id:lwo_link");
    drop(app);
    fs::remove_dir_all(root).unwrap();
}
