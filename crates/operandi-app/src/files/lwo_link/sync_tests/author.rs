//! Opt-in isolated handoff from Layout. Requires a fresh, locally reviewed
//! material choice. No host processes, filesystem watchers or network.
use super::*;
use std::io::Write;
use std::time::{Duration, Instant};

mod again;

const ORIGINAL: &str = "e26d5016ae1b37609d81b8aad76a6ae256ad8a48d6110652c5003b8c2e8848db";
const GRID: &str = "cb56d973cb8cf8bb86af7000e5fcf73b8ef756f3be0db5e3c8a6686734644dc2";

fn folder() -> PathBuf {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap();
    let root = repo.join("development/phase9-app");
    assert_eq!(
        std::env::var_os("CARGO_TARGET_DIR").map(PathBuf::from),
        Some(repo.join("target"))
    );
    assert!(root.is_dir() && !root.is_symlink());
    for (ext, hash) in [("lwo", ORIGINAL), ("lws", GRID)] {
        let p = root.join(format!("AuthorBox.{ext}"));
        assert!(p.is_file() && !p.is_symlink());
        assert_eq!(file_hash(&p), hash);
    }
    root
}

fn fresh(path: &Path, data: &[u8]) {
    let mut out = fs::File::create_new(path).unwrap();
    out.write_all(data).unwrap();
    out.sync_all().unwrap();
}

fn wait(path: &Path, invite: &Path) {
    let start = Instant::now();
    while !path.try_exists().unwrap() {
        assert!(
            !invite.with_extension("lwstop").try_exists().unwrap(),
            "Cancelled"
        );
        assert!(start.elapsed() < Duration::from_secs(300), "Timed out");
        std::thread::sleep(Duration::from_millis(200));
    }
    assert!(path.is_file() && !path.is_symlink() && fs::metadata(path).unwrap().len() <= 4096);
}

fn load(app: &mut Operandi, root: &Path, invite: &Path) -> u64 {
    app.execute(&format!(
        "operandi.lwoLink action:import file:{{{}}} shot:{{{}}}",
        root.join("AuthorBox.lwo").display(),
        root.join("AuthorBox.lws").display()
    ));
    let meshes: Vec<_> = app
        .editor
        .scene
        .items
        .iter()
        .filter(|i| i.is_mesh())
        .map(|i| i.id)
        .collect();
    assert_eq!(meshes.len(), 1, "{}", app.status);
    app.editor.scene.select_item(Some(meshes[0]));
    set("file", json!(invite));
    app.press_kit_panel_button(PANEL, 0);
    assert!(app.status.contains("Paired"), "{}", app.status);
    println!("Paired. Share the new Layout checkpoint within 300 s.");
    meshes[0]
}

fn review(app: &mut Operandi, invite: &Path, run: &Path) -> Value {
    let note = invite.with_extension("lwnote");
    wait(&note, invite);
    let bytes = fs::read(&note).unwrap();
    let digest = sha256_hex(&bytes);
    let start = Instant::now();
    app.press_kit_panel_button(PANEL, 1);
    let time = start.elapsed().as_micros();
    let result = json!({"status": app.status, "review_us":time, "notice":digest});
    fresh(
        &run.join("Review.json"),
        &serde_json::to_vec_pretty(&result).unwrap(),
    );
    println!("{}", result);
    assert!(
        app.status.contains("materials from Layout"),
        "{}",
        app.status
    );
    assert!(!app.status.contains("conflict"));
    let approve = run.join("Approve.txt");
    assert!(!approve.try_exists().unwrap());
    println!(
        "Review the changes. To accept only the new material, write 'materials {digest}' to {} within 300 s.",
        approve.display()
    );
    wait(&approve, invite);
    assert_eq!(
        fs::read_to_string(approve).unwrap().trim(),
        format!("materials {digest}")
    );
    assert_eq!(file_hash(&note), digest);
    result
}

fn accept(app: &mut Operandi, id: u64, invite: &Path, run: &Path) {
    let before = app.editor.scene.clone();
    let mark = app.editor.history_mark();
    let mut result = review(app, invite, run);
    assert_eq!(before, app.editor.scene);
    set("send", json!(""));
    set("receive", json!("materials"));
    let start = Instant::now();
    app.press_kit_panel_button(PANEL, 3);
    result["apply_us"] = json!(start.elapsed().as_micros());
    result["applied"] = json!(app.status);
    assert!(app.status.contains("Received materials"), "{}", app.status);
    assert_eq!(app.editor.steps_since(mark), 1);
    let after = app.editor.scene.clone();
    assert_ne!(before.shader_tree, after.shader_tree);
    assert_eq!(before.item(id).unwrap().mesh, after.item(id).unwrap().mesh);
    let path = run.join("Accepted.opscene");
    assert!(!path.try_exists().unwrap());
    operandi_core::persistence::save(&path, &after).unwrap();
    let loaded = operandi_core::persistence::load(&path).unwrap();
    assert_eq!(loaded.shader_tree, after.shader_tree);
    assert_eq!(loaded.item(id).unwrap().mesh, after.item(id).unwrap().mesh);
    let copper = |scene: &operandi_core::Scene| {
        let tree = &scene.shader_tree;
        let id = tree.material_for_tag("Copper").unwrap();
        let operandi_core::shader_tree::NodeKind::Material(m) = &tree.get(id).unwrap().kind else {
            panic!("Missing Copper material");
        };
        m.diffuse_color
    };
    result["before_color"] = json!(copper(&before));
    result["reopened_color"] = json!(copper(&loaded));
    assert_ne!(copper(&before), copper(&loaded));
    app.press_kit_panel_button(PANEL, 5);
    assert_eq!(app.editor.scene, before, "{}", app.status);
    app.editor.dispatch(operandi_core::Command::Redo).unwrap();
    assert_eq!(app.editor.scene, after);
    assert_eq!(folder(), run.parent().unwrap());
    result["steps"] = json!(1);
    result["reopened_undo_redo"] = json!(true);
    fresh(
        &run.join("Accepted.json"),
        &serde_json::to_vec_pretty(&result).unwrap(),
    );
    println!("{result}");
}

#[test]
#[ignore = "requires the isolated AuthorBox pair, real observation and explicit approval"]
fn real_authorbox_checkpoint() {
    let _turn = crate::render_kit_tests::TABLE
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let root = folder();
    let token = std::env::var("OPERANDI_PHASE9_AUTHOR").unwrap();
    assert_eq!(token.len(), 32);
    assert!(
        token
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
    );
    let invite = root.join(format!("AuthorBox-watch-{token}.lwobs"));
    assert!(invite.is_file() && !invite.is_symlink());
    let run = root.join(token);
    fs::create_dir(&run).unwrap();
    let mut app = install(&run);
    let id = load(&mut app, &root, &invite);
    accept(&mut app, id, &invite, &run);
    app.execute("operandi.kit.disable id:lwo_link");
}
