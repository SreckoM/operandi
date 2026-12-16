use super::*;

fn add(s: &mut Scene, path: &Path) -> Result<Vec<u64>> {
    super::add(s, path, &std::fs::read(path).unwrap())
}
fn apply(s: &mut Scene, ids: &[u64], path: &Path, channels: &[String]) -> Result<()> {
    super::apply(s, ids, path, channels, &std::fs::read(path).unwrap())
}
use crate::interchange::{ExportFormat, export};
use glam::{DVec2, DVec3};

fn fixture(path: &Path, amount: f64) -> Scene {
    let mut scene = Scene::default();
    scene.new_mesh_named(Some("Source".into())).unwrap();
    let mut mesh = Mesh::box_mesh(DVec3::ZERO, DVec3::ONE, 1).unwrap();
    for face in mesh.faces.iter_mut() {
        face.material = "Paint".into();
    }
    mesh.vertices[0].x += amount;
    let mut rows: Vec<_> = mesh
        .faces
        .iter()
        .map(|f| vec![Some(DVec2::ONE); f.vertices.len()])
        .collect();
    rows[0][1] = Some(DVec2::splat(amount));
    mesh.uv_maps.insert("Wrap".into(), rows);
    mesh.attributes
        .point_weights
        .insert("Bone".into(), [(1, amount)].into());
    mesh.attributes
        .relative_morphs
        .insert("Shape".into(), [(2, DVec3::Y * amount)].into());
    scene.items[0].mesh = mesh.into();
    scene.items[0].transform.translation = DVec3::X;
    let id = scene
        .shader_tree
        .ensure_material("Paint", &crate::Material::default())
        .unwrap();
    let index = scene.shader_tree.index(id).unwrap();
    let NodeKind::Material(m) = &mut scene.shader_tree.nodes[index].kind else {
        panic!()
    };
    m.roughness = amount;
    export(path, &scene, ExportFormat::Lwo3).unwrap();
    scene
}

#[test]
fn add_then_receive_preserves_selection_local_space_and_unrequested_maps() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("linked.lwo");
    fixture(&path, 0.125);
    let mut scene = Scene::default();
    scene.new_mesh().unwrap();
    let before = scene.clone();
    let ids = add(&mut scene, &path).unwrap();
    assert_eq!(scene.selection, before.selection);
    assert_eq!(scene.items[0], before.items[0]);
    let id = ids[0];
    let item = scene.item_mut(id).unwrap();
    item.name = "After".into();
    item.transform.translation = DVec3::Z;
    let previous = item.mesh.clone();
    fixture(&path, 0.25);
    apply(&mut scene, &ids, &path, &["geometry".into()]).unwrap();
    let item = scene.item(id).unwrap();
    assert_eq!(item.name, "After");
    assert_eq!(item.transform.translation, DVec3::Z);
    assert_eq!(
        item.mesh.vertices[0] - previous.vertices[0],
        DVec3::X * 0.125
    );
    assert_eq!(item.mesh.uv_maps, previous.uv_maps);
    assert_eq!(item.mesh.attributes, previous.attributes);
    apply(&mut scene, &ids, &path, &["uv".into(), "weights".into()]).unwrap();
    let item = scene.item(id).unwrap();
    assert_eq!(item.mesh.uv_maps["Wrap"][0][1], Some(DVec2::splat(0.25)));
    assert_eq!(item.mesh.attributes.point_weights["Bone"][&1], 0.25);
    assert_eq!(
        item.mesh.attributes.relative_morphs["Shape"][&2],
        DVec3::Y * 0.125
    );
    apply(&mut scene, &ids, &path, &["morphs".into()]).unwrap();
    assert_eq!(
        scene.item(id).unwrap().mesh.attributes.relative_morphs["Shape"][&2],
        DVec3::Y * 0.25
    );
    assert_eq!(scene.selection, before.selection);
}

#[test]
fn receive_keeps_layer_ids_and_rejects_shared_materials_atomically() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("linked.lwo");
    fixture(&path, 0.125);
    let mut s = Scene::default();
    let ids = add(&mut s, &path).unwrap();
    let mut scene = crate::persistence::decode(&crate::persistence::encode(&s).unwrap()).unwrap();
    let material = scene.shader_tree.material_for_tag("Paint").unwrap();
    fixture(&path, 0.25);
    apply(&mut scene, &ids, &path, &["materials".into()]).unwrap();
    let NodeKind::Material(m) = &scene.shader_tree.get(material).unwrap().kind else {
        panic!()
    };
    assert_eq!(m.roughness, 0.25);
    let copy = scene.item(ids[0]).unwrap().mesh.clone();
    scene.new_mesh().unwrap();
    scene.items.last_mut().unwrap().mesh = copy;
    let before = scene.clone();
    assert!(
        apply(
            &mut scene,
            &ids,
            &path,
            &["geometry".into(), "materials".into()]
        )
        .is_err()
    );
    assert_eq!(scene, before);
    assert!(add(&mut scene, &path).is_err());
    assert_eq!(scene, before);
}

#[test]
fn refuse_missing_duplicate_or_reordered_targets() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("linked.lwo");
    fixture(&path, 0.125);
    let mut scene = Scene::default();
    let ids = add(&mut scene, &path).unwrap();
    scene.item_mut(ids[0]).unwrap().mesh.faces.swap(0, 1);
    let before = scene.clone();
    for target in [vec![], vec![u64::MAX], vec![ids[0], ids[0]], ids] {
        assert!(apply(&mut scene, &target, &path, &["geometry".into()]).is_err());
        assert_eq!(scene, before);
    }
}

#[test]
fn simple_private_group_keeps_native_settings() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("linked.lwo");
    let mut scene = fixture(&path, 0.125);
    let id = scene.items[0].id;
    let material = scene.shader_tree.material_for_tag("Paint").unwrap();
    let index = scene.shader_tree.index(material).unwrap();
    let NodeKind::Material(m) = &mut scene.shader_tree.nodes[index].kind else {
        panic!()
    };
    m.double_sided = true;
    fixture(&path, 0.25);
    apply(&mut scene, &[id], &path, &["materials".into()]).unwrap();
    let NodeKind::Material(m) = &scene.shader_tree.get(material).unwrap().kind else {
        panic!()
    };
    assert!(m.double_sided);
    assert_eq!(m.roughness, 0.25);
}
