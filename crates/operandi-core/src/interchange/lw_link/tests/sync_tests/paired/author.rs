//! A captured Layout checkpoint on a separate, newly staged branch.
//! Neither the original pair nor the original enrollment is reused.
use super::*;

const CAPTURE: &str = "AuthorBox-checkpoint-0b37b16177e54131bad056e98aa015a9";
const SOURCE: &str = "e26d5016ae1b37609d81b8aad76a6ae256ad8a48d6110652c5003b8c2e8848db";
const SHOT: &str = "cb56d973cb8cf8bb86af7000e5fcf73b8ef756f3be0db5e3c8a6686734644dc2";
const OBJECT: &str = "f6ec7662f14b69dc1a8ddfe8969e7358988a83f1d24589bf4249e22db60de788";
const AUTHORED: &str = "44aa7a9eb69294b51ea39ace18e6243ce3a1e0f6247daa7631552c13c054538a";

fn copy(root: &Path, dir: &Path, capture: bool, suffix: &str) -> (PathBuf, PathBuf) {
    let (stem, obj_sha, shot_sha) = if capture {
        (CAPTURE, OBJECT, AUTHORED)
    } else {
        ("AuthorBox", SOURCE, SHOT)
    };
    let raw = root.join(format!("{stem}.lwo"));
    let scene = root.join(format!("{stem}.lws"));
    assert!(!raw.is_symlink() && !scene.is_symlink());
    assert_eq!(stored(&raw), obj_sha);
    assert_eq!(stored(&scene), shot_sha);
    let object = dir.join(format!("Object{suffix}.lwo"));
    let shot = dir.join(format!("Shot{suffix}.lws"));
    let bytes = lw_stage::stage(&fs::read(&scene).unwrap(), &raw, &object, root).unwrap();
    let mut batch = disk::Batch::default();
    batch.add(object.clone(), fs::read(&raw).unwrap()).unwrap();
    batch.add(shot.clone(), bytes).unwrap();
    batch.publish().unwrap();
    (object, shot)
}

fn native(e: &mut Editor, id: u64) {
    let before = e.scene.clone();
    let node = e.scene.shader_tree.material_for_tag("Copper").unwrap();
    let idx = e.scene.shader_tree.index(node).unwrap();
    let NodeKind::Material(m) = &mut e.scene.shader_tree.nodes[idx].kind else {
        panic!()
    };
    m.diffuse_color = [0.1, 0.3, 0.6];
    let mesh = &mut e.scene.item_mut(id).unwrap().mesh;
    let corner = &mut mesh.uv_maps.get_mut("UVMap").unwrap()[0][1];
    *corner = Some(corner.unwrap() + DVec2::new(0.25, 0.0));
    e.record("Generated independent Copper and UV edits".into(), before);
}

fn verify_outputs(e: &Editor, incoming: &Path, scene: &Path) -> Link {
    let link = Link::selected(&e.scene).unwrap();
    assert_eq!(link.targets, ["10000000:1"]);
    assert_eq!(link.revision, 4);
    let expected = lw_object::inspect(&fs::read(incoming).unwrap()).unwrap();
    let actual = lw_object::inspect(&fs::read(&link.object).unwrap()).unwrap();
    assert_ne!(actual["uv"], expected["uv"]);
    for key in ["materials", "geometry", "weights", "morphs", "topology"] {
        assert_eq!(actual[key], expected[key]);
    }
    let path = |p: &Path| p.to_str().unwrap().replace('\\', "/");
    let before = fs::read_to_string(scene).unwrap();
    assert_eq!(before.matches(&path(incoming)).count(), 1);
    assert_eq!(before.matches("AddNullObject ").count(), 99);
    assert!(!before.contains("OperandiSyncWatch"));
    assert_eq!(
        fs::read_to_string(link.shot.as_ref().unwrap()).unwrap(),
        before.replace(&path(incoming), &path(&link.object))
    );
    let node = e.scene.shader_tree.material_for_tag("Copper").unwrap();
    let NodeKind::Material(m) = &e.scene.shader_tree.get(node).unwrap().kind else {
        panic!()
    };
    assert_eq!(m.diffuse_color, [0.7490196228027344, 0.0, 0.0]);
    link
}

#[test]
#[ignore = "Requires the immutable BF0000 Layout QA capture and a fresh return folder"]
fn copied_layout_checkpoint_with_conflict_and_uv_return() {
    assert_eq!(
        std::env::var("OPERANDI_LW_RETURN_QA").as_deref(),
        Ok("authorbox-copper-v1")
    );
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("development/phase9-app");
    assert!(root.is_dir() && !root.is_symlink());
    let dir = root.join(format!("return-{}", identity::unique()));
    fs::create_dir(&dir).unwrap();
    let (original, base) = copy(&root, &dir, false, "");
    let mut e = Editor::default();
    e.lwo_link("import", &original, Some(&base), "geometry", false)
        .unwrap();
    let id = e.scene.items.iter().find(|i| i.is_mesh()).unwrap().id;
    e.scene.select_item(Some(id));
    let file = invitation(&e);
    let mut pair = Paired::pair(&e, &file).unwrap();
    let suffix = identity::unique();
    let (obj, shot) = copy(&root, &dir, true, &format!("-checkpoint-{suffix}"));
    let sources = [&original, &base, &obj, &shot];
    let hashes = sources.map(|p| stored(p));
    save(
        &file.with_extension("lwnote"),
        &json!({
            "peer":load(&file.with_extension("lwack")), "events": 424, "checkpoint":suffix,
            "object_sha":stored(&obj), "shot_sha":stored(&shot)
        }),
    );
    native(&mut e, id);
    let before = e.scene.clone();
    let mark = e.history_mark();
    let message = pair.check(&e, &file).unwrap();
    assert!(
        message.contains("materials conflict") && message.contains("uv from Operandi"),
        "{message}"
    );
    assert!(pair.apply(&mut e, &file, "uv", "materials", false).is_err());
    assert_eq!(e.history_mark(), mark);
    assert_eq!(e.scene, before);
    pair.apply(&mut e, &file, "uv", "materials", true).unwrap();
    assert_eq!(e.steps_since(mark), 1);
    assert_eq!(
        before.item(id).unwrap().mesh,
        e.scene.item(id).unwrap().mesh
    );
    let link = verify_outputs(&e, &obj, &shot);
    let after = e.scene.clone();
    let path = dir.join("Return.opscene");
    crate::persistence::save(&path, &after).unwrap();
    let saved = crate::persistence::load(&path).unwrap();
    assert_eq!(saved.shader_tree, after.shader_tree);
    assert_eq!(saved.item(id).unwrap().mesh, after.item(id).unwrap().mesh);
    pair.rollback(&mut e).unwrap();
    assert_eq!(e.scene, before);
    e.dispatch(Command::Redo).unwrap();
    assert_eq!(e.scene, after);
    assert_eq!(sources.map(|p| stored(p)), hashes);
    let result = json!({"review":message,"steps":1,"history":true,"targets":link.targets,
        "object":link.object,"shot":link.shot,"checkpoint":obj,"checkpoint_shot":shot});
    save(&dir.join("Verified.json"), &result);
    println!("{result}");
}
