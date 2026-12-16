//! Small original IFF fixtures following the Layout 2025 surface structure.
mod bake;
mod clip_color;
mod image_background;
mod materialx_images;
mod procedural;
mod utility;
mod uv_strength;
use super::*;
use base64::{Engine, engine::general_purpose::STANDARD};

fn form(kind: &[u8; 4], body: B) -> B {
    B(body.form(kind))
}

fn param(name: &str, v: &[f64]) -> B {
    let kind = if v.len() == 3 { "vparam3" } else { "vparam" };
    let mut data = B::default().u32(v.len() as u32);
    for x in v {
        data = data.bytes(&x.to_be_bytes())
    }
    let value = form(b"VALU", B::default().chunk(b"    ", data));
    let value = form(
        b"VALU",
        B::default()
            .chunk(b"    ", B::default().s(kind))
            .bytes(&value.0),
    );
    form(
        b"ENTR",
        B::default()
            .chunk(b"NAME", B::default().s(name))
            .chunk(b"FLAG", B::default().u32(4))
            .bytes(&value.0),
    )
}

fn material(principled: bool) -> B {
    let mut attrs = param("Color", &[0.25, 0.5, 0.75]);
    let channels = if principled {
        [("Roughness", 0.2), ("Metallic", 0.7)]
    } else {
        [("Diffuse", 0.5), ("Glossiness", 0.7)]
    };
    for (name, v) in channels {
        attrs = attrs.bytes(&param(name, &[v]).0)
    }
    attributes(principled, attrs)
}

fn attributes(principled: bool, attrs: B) -> B {
    form(
        if principled { b"ATTR" } else { b"SATR" },
        form(
            b"META",
            B::default()
                .chunk(b"VERS", B::default().u32(1))
                .chunk(b"ENUM", B::default().u32(0))
                .bytes(&form(b"ADAT", attrs).0),
        ),
    )
}

fn node(server: &str, id: &str, data: B) -> B {
    let tag = B::default()
        .chunk(b"NRNM", B::default().s("Display label"))
        .chunk(b"NNME", B::default().s(id))
        .chunk(b"NCRD", B::default().u32(32).u32(64))
        .chunk(b"NMOD", B::default().u32(1))
        .chunk(b"NSEL", B::default().u32(0))
        .bytes(&form(b"NDTA", data).0)
        .chunk(b"NPRW", B::default().s(""))
        .chunk(b"NPLA", B::default().u32(3))
        .chunk(b"NCOL", B(vec![23, 45, 67]));
    B::default()
        .chunk(b"NSRV", B::default().s(server))
        .bytes(&form(b"NTAG", tag).0)
}

fn link(to: &str, input: &str, from: &str, output: &str) -> B {
    B::default()
        .chunk(b"INME", B::default().s(to))
        .chunk(b"IINM", B::default().s(input))
        .chunk(b"IINN", B::default().s(from))
        .chunk(b"IONM", B::default().s(output))
}

fn surface(active: &str, state: bool) -> B {
    network(active, state, None)
}

fn network(active: &str, state: bool, texture: Option<B>) -> B {
    let scalar = form(
        b"SCLR",
        form(
            b"VPRM",
            B::default()
                .chunk(b"    ", B::default().u32(3).u32(0))
                .bytes(
                    &form(
                        b"VPVL",
                        B::default().chunk(b"    ", B::default().f(0.8).u16(0)),
                    )
                    .0,
                ),
        ),
    );
    let nodes = node("Surface", "end", B::default())
        .bytes(&node("Input", "src", B::default()).0)
        .bytes(&node("Standard", "old", material(false)).0)
        .bytes(&node("Principled BSDF", "paint", material(true)).0)
        .bytes(&node("Scalar", "control", scalar).0);
    let nodes = if active == "plugin" {
        nodes.bytes(
            &node(
                "Unknown",
                "plugin",
                B::default().bytes(b"unreadable plug-in data"),
            )
            .0,
        )
    } else {
        nodes
    };
    let wires = link("end", "Material", active, "Material")
        .bytes(&link("paint", "Roughness", "control", "Scalar").0);
    let wires = if active == "shared" {
        link("end", "Material", "paint", "Material")
            .bytes(&link("paint", "Roughness", "control", "Scalar").0)
            .bytes(&link("paint", "Metallic", "control", "Scalar").0)
    } else {
        wires
    };
    let (nodes, wires) = if let Some(data) = texture {
        (
            nodes.bytes(&node("Image", "swatch", data).0),
            wires.bytes(&link("paint", "Color", "swatch", "Color").0),
        )
    } else {
        (nodes, wires)
    };
    let (nodes, wires) = if active == "maps" {
        let normal = crate::interchange::lwo_write::image::Still {
            color: Default::default(),
            settings: Default::default(),
            normal: true,
            path: "tile.png".into(),
            uv: "UVMap".into(),
        };
        (
            nodes.bytes(&node("NormalMap", "tangent", B(normal.encode())).0),
            link("end", "Material", "paint", "Material")
                .bytes(&link("paint", "Color", "swatch", "Color").0)
                .bytes(&link("paint", "Roughness", "swatch", "Green").0)
                .bytes(&link("paint", "Metallic", "swatch", "Blue").0)
                .bytes(&link("paint", "Bump", "swatch", "Bump").0)
                .bytes(&link("paint", "Normal", "tangent", "Normal").0),
        )
    } else {
        (nodes, wires)
    };
    let (nodes, wires) = if active.starts_with("proc") {
        procedural::fixture(active, nodes)
    } else {
        (nodes, wires)
    };
    graph_body(state, nodes, wires)
}

fn graph_body(state: bool, nodes: B, wires: B) -> B {
    let graph = form(
        b"NROT",
        B::default()
            .chunk(b"NLOC", B::default().u32(0).u32(0))
            .chunk(b"NZOM", B::default().f(1.))
            .chunk(b"NSTA", B::default().u16(u16::from(state))),
    )
    .chunk(b"NVER", B::default().u32(1))
    .bytes(&form(b"NNDS", nodes).0)
    .bytes(&form(b"NCON", wires).0)
    .bytes(&form(b"NFRS", B::default()).0);
    B::default()
        .chunk(b"    ", B::default().s("Red").s(""))
        .chunk(b"SMAN", B::default().f(0.7))
        .bytes(&form(b"NODS", graph).0)
}

fn object(body: &B) -> Vec<u8> {
    let normal = || B::default().id(b"NORM").u16(3).s("Normals");
    B::default()
        .chunk(b"TAGS", B::default().s("Red").s("Arm"))
        .chunk(b"LAYR", B::default().u16(0).u16(0).v(0., 0., 0.).s("Body"))
        .chunk(
            b"PNTS",
            B::default().v(0., 0., 0.).v(0., 1., 0.).v(1., 1., 0.),
        )
        .chunk(
            b"POLS",
            B::default().id(b"FACE").u16(3).u16(0).u16(1).u16(2),
        )
        .chunk(b"PTAG", B::default().id(b"SURF").u16(0).u16(0))
        .chunk(b"PTAG", B::default().id(b"PART").u16(0).u16(1))
        .chunk(b"VMAP", normal().u16(0).v(0., 1., 0.).u16(1).v(0., 0., 1.))
        .chunk(b"VMAD", normal().u16(0).u16(0).v(1., 0., 0.))
        .chunk(b"FORM", B::default().id(b"SURF").bytes(&body.0))
        .form(b"LWO3")
}

fn input(scene: &Scene, channel: Input) -> f64 {
    let id = item(scene, "Body").id;
    let ctx = Context {
        item: id,
        ancestors: &scene.item_ancestors(id),
        material: "Red",
        part: None,
        sets: &[],
        locators: &scene.locator_frames(id),
    };
    let material = scene.shading_tree().evaluate(&ctx).principled();
    let expr = &material
        .inputs
        .iter()
        .find(|(k, _)| *k == channel)
        .unwrap()
        .1;
    expr.eval(&|_, _| [0.; 4])[0]
}

#[test]
fn standard_linear_color_diffuse_and_smoothing() {
    let scene = import_bytes(&object(&surface("old", false)), "standard").scene;
    let body = item(&scene, "Body");
    assert!(body.mesh.faces[0].smooth);
    assert_eq!(body.mesh.faces[0].part.as_deref(), Some("Arm"));
    assert!(close(
        DVec3::from_array(base_colour(&scene, body.id, "Red")),
        DVec3::new(0.125, 0.25, 0.375)
    ));
    assert!((input(&scene, Input::Roughness) - 0.3).abs() < 1e-5);
}

#[test]
fn authored_normals_follow_corner_overrides_and_winding() {
    let scene = import_bytes(&object(&surface("old", false)), "normals").scene;
    let normals = &item(&scene, "Body").mesh.attributes.corner_normals["Normals"][0];
    assert_eq!(
        normals.normals().collect::<Vec<_>>(),
        [Some(DVec3::X), None, Some(-DVec3::Z)]
    );
}

#[test]
fn principled_follows_scalar_for_both_layout_2025_states() {
    for (state, expected) in [(false, 0.8), (true, 0.8)] {
        let scene = import_bytes(&object(&surface("paint", state)), "principled").scene;
        assert!((input(&scene, Input::Metallic) - 0.7).abs() < 1e-5);
        assert!((input(&scene, Input::Roughness) - expected).abs() < 1e-5);
    }
}

#[test]
fn unsupported_nodes_survive_native_reopen_with_diagnostic() {
    let raw = surface("plugin", false).chunk(b"DATA", B(vec![7; 65536]));
    let imported = import_bytes(&object(&raw), "opaque");
    assert!(
        imported
            .notes
            .iter()
            .any(|s| s.contains("Unsupported material node"))
    );
    let reopened =
        crate::persistence::decode(&crate::persistence::encode(&imported.scene).unwrap()).unwrap();
    let restored: Vec<u8> = reopened
        .shader_tree
        .nodes
        .iter()
        .flat_map(|n| n.extras.tags())
        .filter(|t| t.kind.starts_with("LWO3.SURF.v1."))
        .flat_map(|t| STANDARD.decode(&t.value).unwrap())
        .collect();
    assert_eq!(restored.len(), raw.0.len());
    assert_eq!(restored, raw.0);
    assert_eq!(item(&reopened, "Body").mesh.faces[0].material, "Red");
}

#[test]
fn dangling_material_keeps_geometry_and_truncated_surface_fails() {
    let mut surf = surface("missing", false);
    let imported = import_bytes(&object(&surf), "missing");
    assert!(
        imported
            .notes
            .iter()
            .any(|n| n.contains("Missing material node"))
    );
    assert_eq!(item(&imported.scene, "Body").mesh.faces.len(), 1);
    surf.0.truncate(surf.0.len() - 10);
    let path = scratch("broken").join("broken.lwo");
    fs::write(&path, object(&surf)).unwrap();
    assert!(import(&path).is_err());
}

#[test]
#[ignore = "Set OPERANDI_LWO3_PROBE to the generated Layout 2025 Wired.lwo fixture"]
fn layout_2025_connected_surface() {
    let path = PathBuf::from(std::env::var_os("OPERANDI_LWO3_PROBE").unwrap());
    let imported = import(&path).unwrap();
    let scene = &imported.scene;
    let body = item(scene, "Body");
    assert_eq!(body.mesh.attributes.point_weights["Weight"][&2], 0.5);
    assert!(body.mesh.attributes.relative_morphs.contains_key("Smile"));
    assert!(body.mesh.uv_maps.contains_key("UVMap"));
    assert!(body.mesh.faces[0].smooth);
    assert_eq!(body.mesh.faces[0].part.as_deref(), Some("Arm"));
    assert!(
        close(
            DVec3::from_array(base_colour(scene, body.id, "Red")),
            DVec3::splat(0.502)
        ),
        "{:?}",
        imported.notes
    );
    assert!(
        (input(scene, Input::Roughness) - 1.0).abs() < 1e-5,
        "{:?}",
        imported.notes
    );
    let reopened = crate::persistence::decode(&crate::persistence::encode(scene).unwrap()).unwrap();
    assert!((input(&reopened, Input::Roughness) - 1.0).abs() < 1e-5);
}

#[test]
fn explicit_export_keeps_source_and_writes_evaluated_material() {
    assert_eq!(script_export_format("LWO3"), Some(ExportFormat::Lwo3));
    assert_eq!(export_format_of_path("a.lwo"), Some(ExportFormat::Lwo));
    let scene = import_bytes(&object(&surface("paint", false)), "wired").scene;
    let before = crate::persistence::encode(&scene).unwrap();
    let path = scratch("modern").join("object.lwo");
    let report = export(&path, &scene, ExportFormat::Lwo3).unwrap();
    assert!(
        report
            .notes
            .iter()
            .any(|s| s.contains("preserved original")),
        "{:?}",
        report.notes
    );
    assert_eq!(&fs::read(&path).unwrap()[8..12], b"LWO3");
    assert_eq!(before, crate::persistence::encode(&scene).unwrap());
    let read = import(&path).unwrap().scene;
    assert!((input(&read, Input::Roughness) - 0.8).abs() < 1e-5);
    assert!((input(&read, Input::Metallic) - 0.7).abs() < 1e-5);
    assert!(item(&read, "Body").mesh.faces[0].smooth);
}

#[test]
fn mirrored_layer_keeps_sparse_corner_normals() {
    let mut scene = import_bytes(&object(&surface("paint", true)), "normals").scene;
    scene
        .items
        .iter_mut()
        .find(|i| i.name == "Body")
        .unwrap()
        .transform
        .scale
        .x = -2.;
    let path = scratch("normal-out").join("normals.lwo");
    export(&path, &scene, ExportFormat::Lwo3).unwrap();
    let read = import(&path).unwrap().scene;
    let row = &item(&read, "Body").mesh.attributes.corner_normals["Normals"][0];
    assert_eq!(
        row.normals().collect::<Vec<_>>(),
        [Some(-DVec3::X), Some(-DVec3::Z), None]
    );
}

#[test]
fn empty_export_preserves_existing_file() {
    let path = scratch("empty").join("existing.lwo");
    fs::write(&path, b"original").unwrap();
    assert!(export(&path, &Scene::default(), ExportFormat::Lwo3).is_err());
    assert_eq!(fs::read(path).unwrap(), b"original");
}

#[test]
#[ignore = "Set OPERANDI_LWO3_SCENE to a generated QA .opscene and OPERANDI_LWO3_OUT to a fresh output path for Layout 2025"]
fn layout_2025_export_probe() {
    let scene = crate::persistence::decode(
        &fs::read(std::env::var_os("OPERANDI_LWO3_SCENE").unwrap()).unwrap(),
    )
    .unwrap();
    let path = PathBuf::from(std::env::var_os("OPERANDI_LWO3_OUT").unwrap());
    assert!(!path.exists());
    export(&path, &scene, ExportFormat::Lwo3).unwrap();
    let read = import(&path).unwrap().scene;
    assert!((input(&read, Input::Roughness) - input(&scene, Input::Roughness)).abs() < 1e-5);
    let body = item(&read, "Body");
    assert_eq!(body.mesh.uv_maps, item(&scene, "Body").mesh.uv_maps);
    assert!(
        body.mesh
            .attributes
            .corner_normals
            .contains_key("TestNormals")
    );
}

#[test]
fn original_network_survives_geometry_edit_and_native_save() {
    for (active, state) in [("paint", true), ("old", false)] {
        let raw = surface(active, state);
        let mut scene = import_bytes(&object(&raw), "original").scene;
        scene
            .items
            .iter_mut()
            .find(|i| i.name == "Body")
            .unwrap()
            .transform
            .translation
            .x = 3.;
        let reopened =
            crate::persistence::decode(&crate::persistence::encode(&scene).unwrap()).unwrap();
        let dest = scratch("archived").join("result.lwo");
        let report = export(&dest, &reopened, ExportFormat::Lwo3).unwrap();
        let data = fs::read(&dest).unwrap();
        let graph = &raw.0[raw.0.windows(4).position(|w| w == b"NODS").unwrap()..];
        assert!(
            data.windows(graph.len()).any(|w| w == graph),
            "{:?}",
            report.notes
        );
        assert_eq!(
            item(&import(&dest).unwrap().scene, "Body")
                .transform
                .translation
                .x,
            3.
        );
    }
}

#[test]
fn edited_shader_takes_priority_over_archived_scalar() {
    let mut scene = import_bytes(&object(&surface("paint", true)), "edited").scene;
    edit_material(&mut scene, |m| m.roughness = 0.37);
    let dest = scratch("edited").join("result.lwo");
    let report = export(&dest, &scene, ExportFormat::Lwo3).unwrap();
    assert!(
        report
            .notes
            .iter()
            .any(|s| s.contains("preserved original")),
        "{:?}",
        report.notes
    );
    assert!((input(&import(&dest).unwrap().scene, Input::Roughness) - 0.37).abs() < 1e-5);
}

#[test]
fn unknown_disconnected_nodes_and_animated_scalars_fall_back() {
    for (key, offset, byte) in [
        (&b"Standard"[..], 0, b'X'),
        (b"VPVL", 17, 1),
        (b"NSEL", 0, b'X'),
    ] {
        let mut raw = surface("paint", false);
        let at = raw.0.windows(key.len()).position(|w| w == key).unwrap();
        raw.0[at + offset] = byte;
        let scene = import_bytes(&object(&raw), "unsafe").scene;
        let dest = scratch("fallback").join("result.lwo");
        let report = export(&dest, &scene, ExportFormat::Lwo3).unwrap();
        assert!(
            report.notes.iter().any(|s| s.contains("static Principled")),
            "{:?}",
            report.notes
        );
        assert!(!fs::read(dest).unwrap().windows(7).any(|w| w == b"control"));
    }
}

#[test]
#[ignore = "Set OPERANDI_LWO3_PROBE to a generated Layout 2025 connected Scalar object and OPERANDI_LWO3_OUT to a fresh file"]
fn layout_2025_preservation_probe() {
    let src = PathBuf::from(std::env::var_os("OPERANDI_LWO3_PROBE").unwrap());
    let dest = PathBuf::from(std::env::var_os("OPERANDI_LWO3_OUT").unwrap());
    assert!(!dest.exists());
    let scene = import(&src).unwrap().scene;
    let mut native =
        crate::persistence::decode(&crate::persistence::encode(&scene).unwrap()).unwrap();
    if std::env::var_os("OPERANDI_LWO3_EDIT").is_some() {
        assert_eq!(native.images.len(), 1);
        edit_material(&mut native, |m| m.roughness = 0.37);
    }
    if let Ok(mode) = std::env::var("OPERANDI_LWO3_ROUTE") {
        match mode.as_str() {
            "rotate" => uv_strength::locator(&mut native, Effect::Roughness).uv_rotation = 45.,
            "strength" => {
                let locator = uv_strength::locator(&mut native, Effect::Roughness);
                locator.repeat = [2.5, 3.5];
                locator.tiling = [
                    crate::texture_locator::Tiling::Mirror,
                    crate::texture_locator::Tiling::Edge,
                ];
                *uv_strength::opacity(&mut native, Effect::Roughness) = 0.35;
                *uv_strength::opacity(&mut native, Effect::Normal) = 0.5;
                edit_material(&mut native, |m| m.bump_amplitude *= 0.4);
            }
            _ => change_maps(&mut native, &mode),
        }
    }
    if std::env::var_os("OPERANDI_LWO3_CONSTANT").is_some() {
        edit_material(&mut native, |m| m.diffuse_color = [0.125, 0.5, 0.25]);
    }
    let report = export(&dest, &native, ExportFormat::Lwo3).unwrap();
    eprintln!("{:?}", report.notes);
    assert!(
        report
            .notes
            .iter()
            .any(|s| s.starts_with("Red: preserved original")),
        "{:?}",
        report.notes
    );
}

#[test]
fn corrupted_or_mismatched_source_cannot_replace_the_current_shader() {
    for bad in [
        "invalid base64".to_owned(),
        STANDARD.encode(surface("old", false).0),
    ] {
        let mut scene = import_bytes(&object(&surface("paint", false)), "corrupt").scene;
        let group = scene
            .shader_tree
            .nodes
            .iter_mut()
            .find(|n| !n.extras.tags().is_empty())
            .unwrap();
        group.extras.edit_tags(|tags| tags[0].value = bad);
        let dest = scratch("corrupt").join("result.lwo");
        let report = export(&dest, &scene, ExportFormat::Lwo3).unwrap();
        assert!(report.notes.iter().any(|s| s.contains("static Principled")));
        assert!((input(&import(&dest).unwrap().scene, Input::Roughness) - 0.8).abs() < 1e-5);
    }
}

fn edit_material(scene: &mut Scene, edit: impl FnOnce(&mut crate::shader_tree::MaterialChannels)) {
    let id = scene.shader_tree.material_for_tag("Red").unwrap();
    let node = scene
        .shader_tree
        .nodes
        .iter_mut()
        .find(|n| n.id == id)
        .unwrap();
    let crate::shader_tree::NodeKind::Material(m) = &mut node.kind else {
        panic!("missing material")
    };
    edit(m);
}

fn image_data() -> Vec<u8> {
    crate::interchange::lwo_write::image::Still {
        color: Default::default(),
        settings: Default::default(),
        normal: false,
        path: "tile.png".into(),
        uv: "UVMap".into(),
    }
    .encode()
}

#[test]
fn uv_still_relinks_and_preserves_unrelated_nodes_after_native_save() {
    let source = object(&network("paint", true, Some(B(image_data()))));
    let loaded = import_bytes(&source, "still");
    assert!(
        loaded
            .notes
            .iter()
            .any(|s| s.contains("Missing LWO3 image")),
        "{:?}",
        loaded.notes
    );
    let mut scene =
        crate::persistence::decode(&crate::persistence::encode(&loaded.scene).unwrap()).unwrap();
    assert_eq!(scene.images.len(), 1);
    let folder = scratch("relink");
    let path = folder.join("result.lwo");
    let new = folder.join("replacement tile.png");
    fs::write(&new, b"").unwrap();
    scene.images[0].path = new.to_string_lossy().into_owned();
    edit_material(&mut scene, |m| m.metallic = 0.4);
    let report = export(&path, &scene, ExportFormat::Lwo3).unwrap();
    assert!(
        report
            .notes
            .iter()
            .any(|s| s.contains("preserved original")),
        "{:?}",
        report.notes
    );
    let bytes = fs::read(&path).unwrap();
    assert_eq!(bytes.windows(4).filter(|w| *w == b"CLIP").count(), 2);
    assert!(bytes.windows(6).any(|w| w == b"swatch"));
    assert!(bytes.windows(5).any(|w| w == b"UVMap"));
    let back = import(&path).unwrap().scene;
    assert_eq!(back.images[0].path, scene.images[0].path);
    assert!((input(&back, Input::Metallic) - 0.4).abs() < 1e-5);
    assert!((input(&back, Input::Roughness) - 0.8).abs() < 1e-5);
}

#[test]
fn new_principled_graph_can_carry_a_uv_still() {
    let mut scene = import_bytes(
        &object(&network("paint", true, Some(B(image_data())))),
        "fresh",
    )
    .scene;
    for node in &mut scene.shader_tree.nodes {
        node.extras.edit_tags(|tags| tags.clear());
    }
    let path = scratch("fresh").join("result.lwo");
    let report = export(&path, &scene, ExportFormat::Lwo3).unwrap();
    assert!(
        report.notes.iter().any(|s| s.contains("UVMap")),
        "{:?}",
        report.notes
    );
    assert_eq!(import(&path).unwrap().scene.images.len(), 1);
}

#[test]
fn non_uv_image_is_reported_and_never_replayed() {
    let mut data = image_data();
    let pos = data.windows(4).position(|w| w == b"IMAP").unwrap();
    data[pos + 11] = 0;
    let loaded = import_bytes(&object(&network("paint", true, Some(B(data)))), "planar");
    assert!(loaded.scene.images.is_empty());
    let path = scratch("planar").join("result.lwo");
    let report = export(&path, &loaded.scene, ExportFormat::Lwo3).unwrap();
    assert!(report.notes.iter().any(|s| s.contains("static Principled")));
    assert!(!fs::read(path).unwrap().windows(4).any(|w| w == b"IIMG"));
}

#[test]
fn shared_scalar_does_not_change_the_other_input() {
    let mut scene = import_bytes(&object(&surface("shared", true)), "shared").scene;
    edit_material(&mut scene, |m| m.roughness = 0.37);
    let path = scratch("shared").join("result.lwo");
    let report = export(&path, &scene, ExportFormat::Lwo3).unwrap();
    assert!(
        report
            .notes
            .iter()
            .any(|s| s.contains("preserved original")),
        "{:?}",
        report.notes
    );
    let back = import(&path).unwrap().scene;
    assert!((input(&back, Input::Roughness) - 0.37).abs() < 1e-5);
    assert!((input(&back, Input::Metallic) - 0.8).abs() < 1e-5);
}

#[test]
fn direct_colour_edit_changes_only_the_active_material_values() {
    let mut scene = import_bytes(&object(&surface("paint", true)), "colour").scene;
    edit_material(&mut scene, |m| m.diffuse_color = [0.1, 0.2, 0.3]);
    let path = scratch("colour").join("result.lwo");
    let report = export(&path, &scene, ExportFormat::Lwo3).unwrap();
    assert!(
        report
            .notes
            .iter()
            .any(|s| s.contains("preserved original")),
        "{:?}",
        report.notes
    );
    let back = import(&path).unwrap().scene;
    assert!((input(&back, Input::BaseColor) - 0.1).abs() < 1e-5);
    assert!((input(&back, Input::Roughness) - 0.8).abs() < 1e-5);
}

use crate::shader_tree::{NodeKind, Swizzle, TextureEffect as Effect, TextureSource};

fn change_maps(scene: &mut Scene, mode: &str) {
    let replacement = if mode == "split" {
        let path = PathBuf::from(&scene.images[0].path).with_file_name("black.png");
        Some(scene.image_for_path(&path.to_string_lossy(), 1, 1).unwrap())
    } else {
        None
    };
    for n in &mut scene.shader_tree.nodes {
        let NodeKind::Texture(t) = &mut n.kind else {
            continue;
        };
        let TextureSource::ImageMap { image, settings } = &mut t.source else {
            continue;
        };
        match (mode, t.effect) {
            ("rgba", Effect::Roughness) => {
                t.effect = Effect::DiffuseColor;
                settings.swizzle = Swizzle::Rgba;
                settings.alpha = crate::shader_tree::ImageAlpha::Use;
            }
            ("color", Effect::Roughness) => {
                t.effect = Effect::DiffuseColor;
                settings.swizzle = Swizzle::Rgb;
            }
            ("move", Effect::Roughness) => t.effect = Effect::Metallic,
            ("move", Effect::Metallic) => n.layer.enable = false,
            ("swap", Effect::Roughness) => settings.swizzle = Swizzle::Blue,
            ("swap", Effect::Metallic) => settings.swizzle = Swizzle::Green,
            ("split", Effect::Roughness) => *image = replacement,
            ("off", Effect::Metallic | Effect::Normal) => n.layer.enable = false,
            ("luma", Effect::Roughness) => settings.swizzle = Swizzle::Rgb,
            ("alpha", Effect::Roughness) => settings.swizzle = Swizzle::Alpha,
            _ => {}
        }
    }
}

fn maps_scene() -> Scene {
    let imported = import_bytes(
        &object(&network("maps", true, Some(B(image_data())))),
        "maps",
    );
    assert_eq!(imported.scene.images.len(), 1);
    crate::persistence::decode(&crate::persistence::encode(&imported.scene).unwrap()).unwrap()
}

fn exported_maps(scene: &Scene, keep: bool) -> Vec<u8> {
    let dest = scratch("routes").join("copy.lwo");
    let report = export(&dest, scene, ExportFormat::Lwo3).unwrap();
    assert_eq!(
        report
            .notes
            .iter()
            .any(|n| n.contains("preserved original")),
        keep,
        "{:?}",
        report.notes
    );
    fs::read(dest).unwrap()
}

fn has_link(raw: &[u8], input: &str, from: &str, output: &str) -> bool {
    let bytes = link("paint", input, from, output).0;
    raw.windows(bytes.len()).any(|w| w == bytes)
}

#[test]
fn packed_channels_and_both_relief_maps_survive_native_reopen() {
    let mut scene = maps_scene();
    let raw = exported_maps(&scene, true);
    for (input, src, out) in [
        ("Roughness", "swatch", "Green"),
        ("Metallic", "swatch", "Blue"),
        ("Bump", "swatch", "Bump"),
        ("Normal", "tangent", "Normal"),
    ] {
        assert!(has_link(&raw, input, src, out), "{input}");
    }
    for n in &mut scene.shader_tree.nodes {
        n.extras.edit_tags(|tags| tags.clear());
    }
    let fresh = exported_maps(&scene, false);
    let back = import_bytes(&fresh, "rebuilt");
    assert_eq!(
        back.scene
            .shader_tree
            .nodes
            .iter()
            .filter(|n| matches!(n.kind, NodeKind::Texture(_)))
            .count(),
        5,
        "{:?}",
        back.notes
    );
    assert_eq!(fresh.windows(4).filter(|w| *w == b"CLIP").count(), 3);
}

#[test]
fn editing_packed_channels_rewrites_only_selected_wires() {
    for (mode, channel) in [("swap", "Blue"), ("luma", "Luma"), ("alpha", "Alpha")] {
        let mut scene = maps_scene();
        let before = exported_maps(&scene, true);
        change_maps(&mut scene, mode);
        let after = exported_maps(&scene, true);
        assert!(has_link(&after, "Roughness", "swatch", channel), "{mode}");
        assert!(has_link(
            &after,
            "Metallic",
            "swatch",
            if mode == "swap" { "Green" } else { "Blue" }
        ));
        let list = |raw: &[u8]| {
            let start = raw.windows(4).position(|w| w == b"NNDS").unwrap();
            let end = raw.windows(4).position(|w| w == b"NCON").unwrap();
            raw[start..end].to_vec()
        };
        assert_eq!(list(&before), list(&after));
    }
}

#[test]
fn disconnect_leaves_other_outputs_and_unused_nodes_intact() {
    let mut scene = maps_scene();
    change_maps(&mut scene, "off");
    let raw = exported_maps(&scene, true);
    assert!(raw.windows(7).any(|w| w == b"tangent"));
    assert!(!has_link(&raw, "Metallic", "swatch", "Blue"));
    assert!(!has_link(&raw, "Normal", "tangent", "Normal"));
    assert!(has_link(&raw, "Roughness", "swatch", "Green"));
    assert!(has_link(&raw, "Bump", "swatch", "Bump"));
    assert!((input(&import_bytes(&raw, "removed").scene, Input::Metallic) - 0.7).abs() < 1e-5);
}

#[test]
fn one_new_picture_splits_a_shared_driver() {
    let mut scene = maps_scene();
    change_maps(&mut scene, "split");
    let raw = exported_maps(&scene, true);
    assert!(has_link(&raw, "Metallic", "swatch", "Blue"));
    assert!(has_link(&raw, "Roughness", "Image (1)", "Green"));
    assert_eq!(import_bytes(&raw, "split").scene.images.len(), 2);
}

#[test]
fn moving_a_texture_effect_keeps_the_other_sockets() {
    let mut scene = maps_scene();
    change_maps(&mut scene, "move");
    let raw = exported_maps(&scene, true);
    assert!(has_link(&raw, "Metallic", "swatch", "Green"));
    assert!(!has_link(&raw, "Roughness", "swatch", "Green"));
    assert!(has_link(&raw, "Normal", "tangent", "Normal"));
    assert!(has_link(&raw, "Bump", "swatch", "Bump"));
    assert!((input(&import_bytes(&raw, "moved").scene, Input::Roughness) - 0.2).abs() < 1e-5);
}
