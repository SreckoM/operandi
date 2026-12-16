//! Generated Editor-level round trips. Remote edits replace only a test
//! fixture, standing in for the other application's Save Object command.
use super::*;
use crate::{Command, Mesh, shader_tree::NodeKind};
use glam::{DVec2, DVec3};
use std::fs;

mod sync_tests;

fn editor() -> Editor {
    let mut e = Editor::default();
    e.scene.new_mesh_named(Some("Leave alone".into())).unwrap();
    e.scene.items[0].mesh = Mesh::box_mesh(DVec3::ZERO, DVec3::splat(2.), 1)
        .unwrap()
        .into();
    e.scene.new_mesh_named(Some("Link me".into())).unwrap();
    let mut m = Mesh::box_mesh(DVec3::ZERO, DVec3::ONE, 1).unwrap();
    for face in m.faces.iter_mut() {
        face.material = "Copper".into();
    }
    let rows = m
        .faces
        .iter()
        .map(|f| vec![Some(DVec2::ONE); f.vertices.len()])
        .collect();
    m.uv_maps.insert("UVMap".into(), rows);
    e.scene.items[1].mesh = m.into();
    e.scene
        .shader_tree
        .ensure_material("Copper", &crate::Material::default())
        .unwrap();
    e
}

fn linked() -> (tempfile::TempDir, Editor) {
    let dir = tempfile::tempdir().unwrap();
    let mut e = editor();
    let path = dir.path().join("Object.lwo");
    e.lwo_link("create", &path, None, "geometry", false)
        .unwrap();
    let imported = super::super::import(&path).unwrap();
    assert_eq!(
        imported.scene.items.iter().filter(|i| i.is_mesh()).count(),
        1
    );
    (dir, e)
}

fn request(e: &mut Editor, action: &str, channels: &str) -> Result<String> {
    e.lwo_link(action, Path::new(""), None, channels, false)
}

fn status(e: &mut Editor) -> String {
    let n = e.history.undo.len();
    let result = request(e, "status", "geometry").unwrap();
    assert_eq!(e.history.undo.len(), n);
    result
}

fn save_remote(e: &Editor) {
    let link = Link::selected(&e.scene).unwrap();
    let (bytes, _) = export(&e.scene, &link).unwrap();
    fs::write(link.object, bytes).unwrap();
}

fn move_uv(e: &mut Editor, x: f64) {
    e.scene.items[1].mesh.uv_maps.get_mut("UVMap").unwrap()[0][1] = Some(DVec2::splat(x));
}

fn offset(e: &mut Editor, x: f64) {
    e.scene.items[1].mesh.vertices[0].x += x;
}

#[test]
fn selective_send_and_receive_keep_pending_edits_and_undo_as_one_step() {
    let (_dir, mut e) = linked();
    let before = Link::selected(&e.scene).unwrap();
    let untouched = e.scene.items[0].clone();
    let mut other = e.clone();
    move_uv(&mut other, 0.375);
    save_remote(&other);
    let saved = fs::read(&before.object).unwrap();
    offset(&mut e, 0.125);
    let report = status(&mut e);
    assert!(
        report.contains("geometry (Operandi)") && report.contains("uv (Layout)"),
        "{report}"
    );
    request(&mut e, "send", "geometry").unwrap();
    let after = Link::selected(&e.scene).unwrap();
    assert_ne!(after.object, before.object);
    assert_eq!(fs::read(&before.object).unwrap(), saved);
    let received = super::super::import(&after.object).unwrap();
    let mesh = &received
        .scene
        .items
        .iter()
        .find(|i| i.is_mesh())
        .unwrap()
        .mesh;
    assert_eq!(mesh.vertices, e.scene.items[1].mesh.vertices);
    assert_eq!(mesh.uv_maps, other.scene.items[1].mesh.uv_maps);
    assert!(status(&mut e).contains("uv (Layout)"));
    let sent = e.scene.clone();
    request(&mut e, "receive", "uv").unwrap();
    assert_eq!(e.scene.items[1].mesh.uv_maps, mesh.uv_maps);
    assert_eq!(e.scene.items[0], untouched);
    let current = e.scene.clone();
    e.dispatch(Command::Undo).unwrap();
    assert_eq!(e.scene, sent);
    e.dispatch(Command::Redo).unwrap();
    assert_eq!(e.scene, current);
    assert!(status(&mut e).contains("up to date"));
    let n = e.history.undo.len();
    request(&mut e, "send", "geometry,uv").unwrap();
    assert_eq!(e.history.undo.len(), n);
    assert_eq!(e.scene, current);
}

#[test]
fn receive_geometry_send_uv_and_keep_shot_and_previous_object() {
    let (dir, mut e) = linked();
    let mut other = e.clone();
    offset(&mut other, 0.125);
    save_remote(&other);
    move_uv(&mut e, 0.75);
    request(&mut e, "receive", "geometry").unwrap();
    assert_eq!(
        e.scene.items[1].mesh.vertices,
        other.scene.items[1].mesh.vertices
    );
    let shot = dir.path().join("Shot.lws");
    let make = |file: &str| {
        format!(
            "LWSC\n8\nLoadObjectLayer 1 10000000 {file}\nAddBone 40000000\nLoadObjectLayer 1 10000001 unlinked.lwo\n"
        )
    };
    let source = make("Object.lwo");
    fs::write(&shot, &source).unwrap();
    let previous = e.scene.clone();
    e.lwo_link("send", Path::new(""), Some(&shot), "uv", false)
        .unwrap();
    let link = Link::selected(&e.scene).unwrap();
    assert_eq!(fs::read_to_string(&shot).unwrap(), source);
    let staged = link.shot.unwrap();
    assert_ne!(shot, staged);
    assert_eq!(
        fs::read_to_string(&staged).unwrap(),
        make(&link.object.to_str().unwrap().replace('\\', "/"))
    );
    let back = super::super::import(&link.object).unwrap();
    let mesh = &back.scene.items.iter().find(|i| i.is_mesh()).unwrap().mesh;
    assert_eq!(mesh.uv_maps, e.scene.items[1].mesh.uv_maps);
    e.dispatch(Command::Undo).unwrap();
    assert_eq!(e.scene, previous);
    assert!(staged.is_file() && link.object.is_file());
}

#[test]
fn simultaneous_edits_need_explicit_replacement_and_topology_never_overrides() {
    let (_dir, mut e) = linked();
    let mut other = e.clone();
    offset(&mut other, 0.25);
    save_remote(&other);
    offset(&mut e, 0.125);
    let before = e.scene.clone();
    assert!(status(&mut e).contains("geometry (conflict)"));
    for action in ["send", "receive"] {
        assert!(request(&mut e, action, "geometry").is_err());
        assert_eq!(e.scene, before);
    }
    e.lwo_link("receive", Path::new(""), None, "geometry", true)
        .unwrap();
    assert_eq!(
        e.scene.items[1].mesh.vertices,
        other.scene.items[1].mesh.vertices
    );
    other.scene.items[1].mesh.faces.swap(0, 1);
    save_remote(&other);
    let before = e.scene.clone();
    for action in ["send", "receive"] {
        assert!(
            e.lwo_link(action, Path::new(""), None, "geometry", true)
                .is_err()
        );
        assert_eq!(e.scene, before);
    }
}

#[test]
fn identity_survives_rename_reopen_and_detach_but_does_not_follow_duplicates() {
    let (_dir, mut e) = linked();
    let link = Link::selected(&e.scene).unwrap();
    e.scene.items[1].name = "Renamed".into();
    e.scene = crate::persistence::decode(&crate::persistence::encode(&e.scene).unwrap()).unwrap();
    assert_eq!(Link::selected(&e.scene).unwrap().token, link.token);
    assert!(status(&mut e).contains("up to date"));
    e.dispatch(Command::DuplicateItem).unwrap();
    assert!(request(&mut e, "send", "geometry").is_err());
    e.scene.select_item(Some(link.ids[0]));
    assert_eq!(Link::selected(&e.scene).unwrap().token, link.token);
    request(&mut e, "detach", "geometry").unwrap();
    assert!(request(&mut e, "status", "geometry").is_err());
    assert!(link.object.is_file());
    e.dispatch(Command::Undo).unwrap();
    assert_eq!(Link::selected(&e.scene).unwrap().token, link.token);
}

#[test]
fn refuse_overwrite_and_reconnect_only_a_matching_file() {
    let (dir, mut e) = linked();
    let original = Link::selected(&e.scene).unwrap().object;
    let bytes = fs::read(&original).unwrap();
    let mut other = editor();
    let before = other.scene.clone();
    assert!(
        other
            .lwo_link("create", &original, None, "geometry", false)
            .is_err()
    );
    assert_eq!(other.scene, before);
    assert_eq!(fs::read(&original).unwrap(), bytes);
    let copy = dir.path().join("Moved.lwo");
    fs::rename(&original, &copy).unwrap();
    assert!(request(&mut e, "send", "geometry").is_err());
    assert!(request(&mut e, "receive", "geometry").is_err());
    let mut different = e.clone();
    offset(&mut different, 0.125);
    save_remote(&different);
    assert!(
        e.lwo_link("reconnect", &original, None, "geometry", false)
            .is_err()
    );
    e.lwo_link("reconnect", &copy, None, "geometry", false)
        .unwrap();
    assert_eq!(Link::selected(&e.scene).unwrap().object, copy);
    assert!(status(&mut e).contains("up to date"));
}

#[test]
fn import_existing_preserves_selection_and_updates_material_in_place() {
    let (_dir, mut other) = linked();
    let path = Link::selected(&other.scene).unwrap().object;
    let mut e = Editor::default();
    e.scene.new_mesh().unwrap();
    let selection = e.scene.selection.clone();
    e.lwo_link("import", &path, None, "materials", false)
        .unwrap();
    assert_eq!(e.scene.selection, selection);
    let item = e
        .scene
        .items
        .iter()
        .find(|i| i.name == "Link me")
        .unwrap()
        .id;
    e.scene.select_item(Some(item));
    let id = e.scene.shader_tree.material_for_tag("Copper").unwrap();
    let mat = other.scene.shader_tree.material_for_tag("Copper").unwrap();
    let index = other.scene.shader_tree.index(mat).unwrap();
    let NodeKind::Material(m) = &mut other.scene.shader_tree.nodes[index].kind else {
        panic!()
    };
    m.roughness = 0.625;
    save_remote(&other);
    request(&mut e, "receive", "materials").unwrap();
    let NodeKind::Material(m) = &e.scene.shader_tree.get(id).unwrap().kind else {
        panic!()
    };
    assert_eq!(m.roughness, 0.625);
    assert!(status(&mut e).contains("up to date"));
}

fn set_maps(e: &mut Editor, weight: f64, morph: f64) {
    let maps = &mut e.scene.items[1].mesh.attributes;
    maps.point_weights
        .insert("Arm".into(), [(1, weight)].into());
    maps.relative_morphs
        .insert("Smile".into(), [(2, DVec3::Z * morph)].into());
}

#[test]
fn sparse_weight_and_morph_changes_move_independently_in_both_directions() {
    let dir = tempfile::tempdir().unwrap();
    let mut e = editor();
    set_maps(&mut e, 0.125, 0.25);
    e.lwo_link(
        "create",
        &dir.path().join("Body.lwo"),
        None,
        "geometry",
        false,
    )
    .unwrap();
    let mut other = e.clone();
    set_maps(&mut other, 0.5, 0.25);
    save_remote(&other);
    set_maps(&mut e, 0.125, 0.375);
    request(&mut e, "receive", "weights").unwrap();
    assert_eq!(
        e.scene.items[1].mesh.attributes.point_weights["Arm"][&1],
        0.5
    );
    request(&mut e, "send", "morphs").unwrap();
    let link = Link::selected(&e.scene).unwrap();
    let received = super::super::import(&link.object).unwrap();
    let attrs = &received
        .scene
        .items
        .iter()
        .find(|i| i.is_mesh())
        .unwrap()
        .mesh
        .attributes;
    assert_eq!(attrs.relative_morphs["Smile"][&2], DVec3::Z * 0.375);
    assert_eq!(attrs.point_weights["Arm"][&1], 0.5);
    let mut other = e.clone();
    set_maps(&mut other, 0.5, 0.75);
    save_remote(&other);
    set_maps(&mut e, 0.625, 0.375);
    request(&mut e, "send", "weights").unwrap();
    request(&mut e, "receive", "morphs").unwrap();
    let attrs = &e.scene.items[1].mesh.attributes;
    assert_eq!(attrs.point_weights["Arm"][&1], 0.625);
    assert_eq!(attrs.relative_morphs["Smile"][&2], DVec3::Z * 0.75);
    assert!(status(&mut e).contains("up to date"));
}

#[test]
fn no_selection_and_incomplete_multilayer_links_cannot_publish() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("Pair.lwo");
    let mut e = editor();
    e.scene.select_item(None);
    assert!(
        e.lwo_link("create", &path, None, "geometry", false)
            .is_err()
    );
    assert!(!path.exists());
    let a = e.scene.items[0].id;
    let b = e.scene.items[1].id;
    e.scene.select_item(Some(b));
    e.scene.toggle_item(a);
    e.lwo_link("create", &path, None, "geometry", false)
        .unwrap();
    assert_eq!(Link::selected(&e.scene).unwrap().ids, [b, a]);
    e.scene.select_item(Some(a));
    e.scene.items.retain(|item| item.id != b);
    let before = e.scene.clone();
    assert!(request(&mut e, "send", "geometry").is_err());
    assert_eq!(e.scene, before);
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
}

#[test]
fn unexported_native_settings_are_protected_on_receive() {
    let (_dir, mut e) = linked();
    let id = e.scene.shader_tree.material_for_tag("Copper").unwrap();
    let index = e.scene.shader_tree.index(id).unwrap();
    let mut other = e.clone();
    let NodeKind::Material(m) = &mut other.scene.shader_tree.nodes[index].kind else {
        panic!()
    };
    m.roughness = 0.42;
    save_remote(&other);
    let NodeKind::Material(m) = &mut e.scene.shader_tree.nodes[index].kind else {
        panic!()
    };
    m.clearcoat_amount = 0.375;
    assert!(status(&mut e).contains("materials (conflict)"));
    assert!(request(&mut e, "receive", "materials").is_err());
    e.lwo_link("receive", Path::new(""), None, "materials", true)
        .unwrap();
    let NodeKind::Material(m) = &e.scene.shader_tree.nodes[index].kind else {
        panic!()
    };
    assert_eq!(m.clearcoat_amount, 0.375);
}

#[test]
fn invalid_checkpoint_pair_cannot_redirect_a_link() {
    let (_dir, mut e) = linked();
    let original = Link::selected(&e.scene).unwrap();
    let shot = original.object.with_extension("lws");
    let scene = |p: &Path| {
        format!(
            "LWSC\n8\nLoadObjectLayer 1 10000000 {}\n",
            p.to_str().unwrap().replace('\\', "/")
        )
    };
    fs::write(&shot, scene(&original.object)).unwrap();
    e.lwo_link(
        "reconnect",
        &original.object,
        Some(&shot),
        "geometry",
        false,
    )
    .unwrap();
    let obj = shot.with_file_name("Object-checkpoint-0123456789abcdef0123456789abcdef.lwo");
    let mismatch = shot.with_file_name("Object-checkpoint-0123456789abcdef0123456789abcdee.lws");
    fs::copy(&original.object, &obj).unwrap();
    fs::write(&mismatch, scene(&obj)).unwrap();
    let old = e.scene.clone();
    assert!(
        e.lwo_link("checkpoint", &obj, Some(&mismatch), "geometry", false)
            .is_err()
    );
    assert_eq!(old, e.scene);
    let matched = obj.with_extension("lws");
    fs::rename(mismatch, &matched).unwrap();
    e.lwo_link("checkpoint", &obj, Some(&matched), "geometry", false)
        .unwrap();
    assert_eq!(Link::selected(&e.scene).unwrap().object, obj);
}
