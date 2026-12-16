use super::*;

#[test]
fn lwo_link_manifest() {
    crate::kits::kit_manifest::KitManifest::parse(include_str!(
        "../../../../../kits/lwo_link/kit.toml"
    ))
    .unwrap();
}

#[test]
#[ignore = "Generated Rig.lws with Wired.lwo, OPERANDI_LINK_FIXTURE"]
fn lw_link_rig_probe() {
    let dir = PathBuf::from(std::env::var_os("OPERANDI_LINK_FIXTURE").unwrap());
    let mut e = Editor::default();
    e.lwo_link(
        "import",
        &dir.join("Wired.lwo"),
        Some(&dir.join("Rig.lws")),
        "geometry",
        false,
    )
    .unwrap();
    let id = e.scene.items.iter().find(|i| i.is_mesh()).unwrap().id;
    e.scene.select_item(Some(id));
    e.scene = crate::persistence::decode(&crate::persistence::encode(&e.scene).unwrap()).unwrap();
    for dx in [0.125, 0.25] {
        e.scene.item_mut(id).unwrap().mesh.vertices[0].x += dx;
        let report = e
            .lwo_link("send", Path::new(""), None, "geometry", false)
            .unwrap();
        eprintln!("{report}");
        assert!(report.contains("Sent geometry"));
        assert!(
            e.lwo_link("send", Path::new(""), None, "geometry", false)
                .unwrap()
                .contains("No changes")
        );
    }
}

#[test]
#[ignore = "Set OPERANDI_LAYOUT_PARENT and OPERANDI_LAYOUT_CHECKPOINT to generated shot paths"]
fn lw_link_return_probe() {
    let pair = |key: &str| {
        let shot = PathBuf::from(std::env::var_os(key).unwrap());
        let obj = shot
            .with_file_name(
                shot.file_name()
                    .unwrap()
                    .to_str()
                    .unwrap()
                    .replacen("Rig", "Wired", 1),
            )
            .with_extension("lwo");
        (obj, shot)
    };
    let (obj, shot) = pair("OPERANDI_LAYOUT_PARENT");
    let (copy, back) = pair("OPERANDI_LAYOUT_CHECKPOINT");
    let mut e = Editor::default();
    e.lwo_link("import", &obj, Some(&shot), "geometry", false)
        .unwrap();
    let id = e.scene.items.iter().find(|i| i.is_mesh()).unwrap().id;
    e.scene.select_item(Some(id));
    let note = e
        .lwo_link("checkpoint", &copy, Some(&back), "geometry", false)
        .unwrap();
    assert!(note.contains("materials (Layout)"), "{note}");
    let before = e.scene.clone();
    eprintln!(
        "{}",
        e.lwo_link("receive", Path::new(""), None, "materials", false)
            .unwrap()
    );
    assert_ne!(e.scene.shader_tree, before.shader_tree);
    assert_eq!(
        e.scene.item(id).unwrap().mesh,
        before.item(id).unwrap().mesh
    );
    let link = Link::selected(&e.scene).unwrap();
    let (data, _) = export(&e.scene, &link).unwrap();
    assert_eq!(
        lw_object::inspect(&data).unwrap()["materials"],
        link.remote["materials"]
    );
    e.dispatch(crate::Command::Undo).unwrap();
    assert_eq!(e.scene, before);
}
