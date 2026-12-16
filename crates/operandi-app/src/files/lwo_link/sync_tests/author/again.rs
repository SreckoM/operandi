//! Explicitly paired second cycle on a fresh native document. Only the
//! generated mixed return and the known application material command.
use super::*;
use operandi_core::{Command, Editor, Scene, ShaderTreeEdit, shader_tree::NodeKind};

const RETURN: &str = "return-309dfdebd028e9ab5f4d272ad941eb40";
const SUFFIX: &str = "65516fc0c4d6da60dfe80d473d97482f";
const NATIVE: &str = "417e625062d5c65692dfcecaf848aded1e96894338d4ebc4f3a945c99a741c85";
const OBJECT: &str = "6ccbec45610a93cda1315d1866ff9fd2d0be950ddd22d60c57e701a429a21ea0";
const SHOT: &str = "0a82c76ca3865f7cfdf001e760d54d21b5994a87336c966048beec358a35acf4";
const LOCAL: [f64; 3] = [0.2, 0.4, 0.8];

fn root() -> PathBuf {
    let dir = folder().join(RETURN);
    assert!(dir.is_dir() && !dir.is_symlink());
    for (name, expected) in [
        (format!("Shot-op-{SUFFIX}.lws"), SHOT),
        (format!("Object-op-{SUFFIX}.lwo"), OBJECT),
        ("Return.opscene".to_owned(), NATIVE),
    ] {
        let p = dir.join(name);
        assert!(p.is_file() && !p.is_symlink());
        assert_eq!(file_hash(&p), expected);
    }
    dir
}

fn copper(scene: &Scene) -> [f64; 3] {
    let tree = &scene.shader_tree;
    let id = tree.material_for_tag("Copper").unwrap();
    let NodeKind::Material(m) = &tree.get(id).unwrap().kind else {
        panic!("Missing Copper");
    };
    m.diffuse_color
}

fn open(app: &mut Operandi, root: &Path, invite: &Path) {
    let mut scene = operandi_core::persistence::load(&root.join("Return.opscene")).unwrap();
    assert_eq!(scene.items.len(), 1);
    assert_eq!(copper(&scene), [0.7490196228027344, 0., 0.]);
    assert_eq!(
        scene.item(1).unwrap().mesh.uv_maps["UVMap"][0][1]
            .unwrap()
            .x,
        1.25
    );
    scene.select_item(Some(1));
    app.editor = Editor {
        next_item_id: scene.next_id,
        scene,
        ..Default::default()
    };
    set("file", json!(invite));
    app.press_kit_panel_button(PANEL, 0);
    assert!(app.status.contains("Paired"), "{}", app.status);
    let ack: Value =
        serde_json::from_slice(&fs::read(invite.with_extension("lwack")).unwrap()).unwrap();
    assert_eq!(ack["revision"], 4);
    let tree = &app.editor.scene.shader_tree;
    let mut node = tree
        .get(tree.material_for_tag("Copper").unwrap())
        .unwrap()
        .clone();
    let NodeKind::Material(m) = &mut node.kind else {
        panic!("Missing Copper")
    };
    m.diffuse_color = LOCAL;
    let mark = app.editor.history_mark();
    app.editor
        .dispatch(Command::ShaderTree(ShaderTreeEdit::Replace {
            node,
            continuing: false,
        }))
        .unwrap();
    assert_eq!(app.editor.steps_since(mark), 1);
    assert_eq!(copper(&app.editor.scene), LOCAL);
    println!(
        "Paired revision 4. Native Copper changed. Share the new Layout checkpoint within 300 s."
    );
}

fn offer(app: &mut Operandi, invite: &Path, run: &Path) -> Value {
    let note = invite.with_extension("lwnote");
    wait(&note, invite);
    let digest = file_hash(&note);
    let start = Instant::now();
    app.press_kit_panel_button(PANEL, 1);
    let mut result = json!({"status":app.status, "review_us":start.elapsed().as_micros(),
        "notice":digest, "local_color":LOCAL});
    if app.status.contains("materials conflict") {
        // A plain Apply must refuse even a correctly named channel.
        set("send", json!("materials"));
        set("receive", json!(""));
        app.press_kit_panel_button(PANEL, 3);
        assert!(
            app.status
                .contains("Resolve the materials conflict explicitly"),
            "{}",
            app.status
        );
        result["ordinary_apply_refused"] = json!(true);
    }
    let decision = run.join("Resolve.txt");
    assert!(!decision.try_exists().unwrap());
    fresh(
        &run.join("Review.json"),
        &serde_json::to_vec_pretty(&result).unwrap(),
    );
    println!("{result}");
    assert_eq!(result["ordinary_apply_refused"], true);
    println!(
        "After review, choose the material source operandi or layout with digest {digest} within 300 s."
    );
    wait(&decision, invite);
    let choice = fs::read_to_string(decision).unwrap();
    let chosen = choice.trim().split_once(' ').unwrap();
    assert!(matches!(chosen.0, "layout" | "operandi"));
    assert_eq!(chosen.1, digest);
    assert_eq!(file_hash(&note), digest);
    result["winner"] = json!(chosen.0);
    result
}

fn apply(app: &mut Operandi, invite: &Path, run: &Path) {
    let before = app.editor.scene.clone();
    let mark = app.editor.history_mark();
    let mut result = offer(app, invite, run);
    assert_eq!(before, app.editor.scene);
    assert_eq!(app.editor.history_mark(), mark);
    let sending = result["winner"] == "operandi";
    set("send", json!(if sending { "materials" } else { "" }));
    set("receive", json!(if sending { "" } else { "materials" }));
    let start = Instant::now();
    app.press_kit_panel_button(PANEL, 4);
    result["apply_us"] = json!(start.elapsed().as_micros());
    result["applied"] = json!(app.status);
    assert!(
        app.status.contains(if sending {
            "Sent materials"
        } else {
            "Received materials"
        }),
        "{}",
        app.status
    );
    assert_eq!(app.editor.steps_since(mark), 1);
    let after = app.editor.scene.clone();
    assert_eq!(before.item(1).unwrap().mesh, after.item(1).unwrap().mesh);
    let path = run.join("Accepted.opscene");
    assert!(!path.try_exists().unwrap());
    operandi_core::persistence::save(&path, &after).unwrap();
    let loaded = operandi_core::persistence::load(&path).unwrap();
    assert_eq!(loaded.item(1).unwrap().mesh, after.item(1).unwrap().mesh);
    assert_eq!(loaded.shader_tree, after.shader_tree);
    assert_eq!(copper(&loaded) == LOCAL, sending);
    result["reopened_color"] = json!(copper(&loaded));
    app.press_kit_panel_button(PANEL, 5);
    assert_eq!(app.editor.scene, before, "{}", app.status);
    app.editor.dispatch(Command::Redo).unwrap();
    assert_eq!(app.editor.scene, after);
    assert_eq!(root(), run.parent().unwrap());
    result["steps"] = json!(1);
    result["reopened_undo_redo"] = json!(true);
    fresh(
        &run.join("Accepted.json"),
        &serde_json::to_vec_pretty(&result).unwrap(),
    );
    println!("{result}");
}

#[test]
#[ignore = "isolated returned AuthorBox, fresh enrollment and explicit resolution"]
fn reopen_return_and_resolve_material_conflict() {
    let _turn = crate::render_kit_tests::TABLE
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let dir = root();
    let token = std::env::var("OPERANDI_PHASE9_RETURN").unwrap();
    assert!(
        token.len() == 32
            && token
                .bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
    );
    let run = dir.join(&token);
    let invite = dir.join(format!("Shot-op-{SUFFIX}-watch-{token}.lwobs"));
    assert!(invite.is_file() && !invite.is_symlink());
    fs::create_dir(&run).unwrap();
    let mut app = install(&run);
    open(&mut app, &dir, &invite);
    apply(&mut app, &invite, &run);
    app.execute("operandi.kit.disable id:lwo_link");
}
