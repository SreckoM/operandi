//! Generated 2025 node records, with deliberately shuffled node and wire order.
use super::*;
use crate::materialx;
use crate::openpbr::Param;

fn parameter(id: &[u8; 4], data: B, envelope: u16) -> B {
    let v = form(b"VPVL", B::default().chunk(b"    ", data.u16(envelope)));
    form(
        id,
        form(
            b"VPRM",
            B::default()
                .chunk(b"    ", B::default().u32(3).u32(0))
                .bytes(&v.0),
        ),
    )
}

fn add(id: &str, a: f64, b: f64) -> B {
    node(
        "Add",
        id,
        attributes(true, param("A", &[a]).bytes(&param("B", &[b]).0)),
    )
}

pub(super) fn fixture(case: &str) -> B {
    let mixer = parameter(b"MBGC", B::default().v(0., 0., 0.), 0)
        .bytes(&parameter(b"MFGC", B::default().v(1., 1., 1.), 0).0)
        .bytes(&parameter(b"MOPC", B::default().f(0.5), 0).0)
        .chunk(b"MMOD", B::default().u32(u32::from(case == "blend")))
        .chunk(b"MINV", B::default().u32(u32::from(case == "invert")));
    let red = if case == "invalid" { f32::NAN } else { 0.125 };
    let color = parameter(
        b"COLR",
        B::default().v(red, 0.25, 0.5),
        u16::from(case == "envelope"),
    );
    let scalar = parameter(b"SCLR", B::default().f(0.125), 0);
    let mut nodes = node("Surface", "end", B::default())
        .bytes(&node("Input", "src", B::default()).0)
        .bytes(&node("Principled BSDF", "paint", material(true)).0)
        .bytes(&node("Mixer", "mix", mixer).0)
        .bytes(&add("double", 0.1, 0.2).0)
        .bytes(&add("sum", 0.375, 0.125).0)
        .bytes(&node("Scalar", "control", scalar).0)
        .bytes(&node("Color", "tint", color).0)
        .bytes(&add("idle", 0., 0.).0);
    if case == "plugin" {
        nodes = nodes.bytes(&node("Unknown", "plugin", B(vec![1, 2, 3])).0);
    }
    let (from, output) = match case {
        "cyclic" => ("mix", "Color"),
        "missing" => ("missing", "Color"),
        "plugin" => ("plugin", "Color"),
        "wrong-type" => ("sum", "Result"),
        "wrong-output" => ("tint", "Alpha"),
        _ => ("tint", "Color"),
    };
    let mut wires = link("end", "Material", "paint", "Material")
        .bytes(&link("paint", "Color", "mix", "Color").0)
        .bytes(&link("paint", "Roughness", "sum", "Result").0)
        .bytes(&link("paint", "Metallic", "double", "Result").0)
        .bytes(&link("mix", "Opacity", "sum", "Result").0)
        .bytes(&link("mix", "Bg Color", from, output).0)
        .bytes(&link("double", "A", "sum", "Result").0)
        .bytes(&link("double", "B", "sum", "Result").0)
        .bytes(&link("sum", "A", "control", "Scalar").0);
    if case == "duplicate" {
        wires = wires.bytes(&link("mix", "Opacity", "control", "Scalar").0);
    }
    if case == "ambiguous" {
        wires = wires.bytes(&link("paint", "Color", "tint", "Color").0);
    }
    graph_body(true, nodes, wires)
}

fn round_trip(scene: &Scene) -> Scene {
    crate::persistence::decode(&crate::persistence::encode(scene).unwrap()).unwrap()
}

fn marked(scene: &Scene) -> bool {
    scene.shader_tree.nodes.iter().any(|n| {
        n.extras
            .tags()
            .iter()
            .any(|tag| tag.kind == lwo::lwo3::PREVIEW_TAG)
    })
}

fn legacy_scene(body: &B) -> Scene {
    // Model the saved Phase 3 state: the SURF tag was already present,
    // but Add and Mixer used the three stored material defaults.
    let mut scene = import_bytes(&object(body), "legacy-utility").scene;
    assert!(marked(&scene));
    for n in &mut scene.shader_tree.nodes {
        n.extras
            .edit_tags(|tags| tags.retain(|t| t.kind != lwo::lwo3::PREVIEW_TAG));
    }
    edit_material(&mut scene, |m| {
        m.diffuse_color = [0.25, 0.5, 0.75];
        m.roughness = 0.2;
        m.refraction_roughness = 0.2;
        m.metallic = 0.7;
    });
    round_trip(&scene)
}

#[test]
fn a_legacy_preview_is_not_an_edit_to_any_source_connection() {
    let body = fixture("ok");
    let mut scene = legacy_scene(&body);
    let before = crate::persistence::encode(&scene).unwrap();
    let graph = &body.0[body.0.windows(4).position(|w| w == b"NODS").unwrap()..];
    assert!(
        exported_maps(&scene, true)
            .windows(graph.len())
            .any(|w| w == graph)
    );
    assert_eq!(before, crate::persistence::encode(&scene).unwrap());
    let (doc, _) = lwo3_source_materialx(&scene, "Red").unwrap();
    assert_eq!(doc.all("mix").count(), 1);
    edit_material(&mut scene, |m| m.roughness = 0.625);
    let out = exported_maps(&scene, true);
    assert!(!has_link(&out, "Roughness", "sum", "Result"));
    assert!(has_link(&out, "Metallic", "double", "Result"));
    assert!(has_link(&out, "Color", "mix", "Color"));
    assert_eq!(
        input(&import_bytes(&out, "legacy-edit").scene, Input::Roughness),
        0.625
    );
}

#[test]
fn linked_receive_replaces_the_preview_marker_only_with_materials() {
    let body = fixture("ok");
    let mut scene = legacy_scene(&body);
    let ids = [item(&scene, "Body").id];
    let path = scratch("linked-utility").join("new.lwo");
    let bytes = object(&body);
    lw_receive::apply(&mut scene, &ids, &path, &["geometry".into()], &bytes).unwrap();
    assert!(!marked(&scene));
    assert_eq!(input(&scene, Input::Roughness), 0.2);
    lw_receive::apply(&mut scene, &ids, &path, &["materials".into()], &bytes).unwrap();
    let mut scene = round_trip(&scene);
    assert!(marked(&scene));
    assert_eq!(input(&scene, Input::Roughness), 0.25);
    let graph = &body.0[body.0.windows(4).position(|w| w == b"NODS").unwrap()..];
    assert!(
        exported_maps(&scene, true)
            .windows(graph.len())
            .any(|w| w == graph)
    );
    let plain = object(&surface("paint", true));
    lw_receive::apply(&mut scene, &ids, &path, &["materials".into()], &plain).unwrap();
    assert!(!marked(&scene));
}

#[test]
fn constants_and_shared_add_feed_the_native_material_and_keep_nods() {
    let body = fixture("ok");
    let imported = import_bytes(&object(&body), "utility");
    assert!(
        imported
            .notes
            .iter()
            .any(|n| n.contains("Mixer 'mix' approximated"))
    );
    assert!(
        imported
            .notes
            .iter()
            .any(|n| n.contains("Add 'sum' converted"))
    );
    let scene = round_trip(&imported.scene);
    let id = item(&scene, "Body").id;
    assert!(close(
        DVec3::from_array(base_colour(&scene, id, "Red")),
        DVec3::new(0.34375, 0.4375, 0.625)
    ));
    assert_eq!(input(&scene, Input::Roughness), 0.25);
    assert_eq!(input(&scene, Input::Metallic), 0.5);
    let out = exported_maps(&scene, true);
    let graph = &body.0[body.0.windows(4).position(|w| w == b"NODS").unwrap()..];
    assert!(out.windows(graph.len()).any(|w| w == graph));
}

#[test]
fn materialx_keeps_shared_nodes_and_loads_as_layers_or_as_a_graph() {
    let scene = round_trip(&import_bytes(&object(&fixture("ok")), "materialx").scene);
    let (doc, _) = lwo3_source_materialx(&scene, "Red").unwrap();
    let xml = materialx::write::material(&doc, "Red");
    let doc = materialx::doc::parse(&xml).unwrap();
    assert_eq!(doc.all("constant").count(), 2);
    assert_eq!(doc.all("add").count(), 2);
    let mix = doc.all("mix").next().unwrap();
    let surface = doc.all("open_pbr_surface").next().unwrap();
    assert_eq!(
        mix.input("mix").unwrap().nodename,
        surface.input("specular_roughness").unwrap().nodename
    );
    let folder = Path::new("");
    let (_, back) = materialx::import::surface(&doc, None, folder).unwrap();
    assert_eq!(
        back.values.get(Param::BaseColor).color(),
        [0.34375, 0.4375, 0.625]
    );
    assert_eq!(back.values.get(Param::SpecularRoughness).float(), 0.25);
    assert_eq!(back.values.get(Param::BaseMetalness).float(), 0.5);
    let (preset, _) = materialx::graph::preset(&doc, None, folder).unwrap();
    assert!(
        round_trip(&preset.scene)
            .shader_tree
            .nodes
            .iter()
            .any(|n| matches!(n.kind, NodeKind::NodeMaterial(_)))
    );
}

#[test]
fn materialx_graph_exports_its_active_values_and_reports_partial_coverage() {
    let original = import_bytes(&object(&fixture("ok")), "graph-source").scene;
    let (mut scene, id) = bake::graph_model(&original, Path::new(""));
    let folder = tempfile::tempdir().unwrap();
    let target = folder.path().join("converted.lwo");
    let report = export(&target, &scene, ExportFormat::Lwo3).unwrap();
    assert!(
        report
            .notes
            .iter()
            .any(|n| n.contains("Converted MaterialX")),
        "{:?}",
        report.notes
    );
    let imported = import(&target).unwrap().scene;
    assert!(
        report
            .notes
            .iter()
            .any(|n| n.contains("rebuilt 5 MaterialX utility nodes on 3 inputs")),
        "{:?}",
        report.notes
    );
    let (rebuilt, _) = lwo3_source_materialx(&imported, "Red").unwrap();
    assert_eq!(rebuilt.all("add").count(), 2);
    assert_eq!(rebuilt.all("constant").count(), 2);
    let shader = rebuilt.all("open_pbr_surface").next().unwrap();
    let mix = rebuilt.all("mix").next().unwrap();
    assert_eq!(
        mix.input("mix").unwrap().nodename,
        shader.input("specular_roughness").unwrap().nodename
    );
    let again = exported_maps(&round_trip(&imported), true);
    let back = import_bytes(&again, "graph-repeat").scene;
    assert_eq!(lwo3_source_materialx(&back, "Red").unwrap().0, rebuilt);
    assert_eq!(input(&imported, Input::Roughness), 0.25);
    assert_eq!(input(&imported, Input::Metallic), 0.5);
    assert_eq!(
        base_colour(&imported, item(&imported, "Body").id, "Red"),
        [0.34375, 0.4375, 0.625]
    );
    assert!(scene.item(id).is_some());
    let layer = scene
        .shader_tree
        .nodes
        .iter_mut()
        .find(|n| matches!(n.kind, NodeKind::NodeMaterial(_)))
        .unwrap();
    layer.layer.opacity = 0.5;
    let before = crate::persistence::encode(&scene).unwrap();
    let report = export(&folder.path().join("mixed.lwo"), &scene, ExportFormat::Lwo3).unwrap();
    assert!(
        report
            .notes
            .iter()
            .any(|n| n.contains("Node Material omitted") && n.contains("mixed"))
    );
    assert_eq!(before, crate::persistence::encode(&scene).unwrap());
}

#[test]
fn changing_one_consumer_keeps_shared_nodes_and_the_original_archive() {
    let mut scene = import_bytes(&object(&fixture("ok")), "shared-add").scene;
    let (original, _) = lwo3_source_materialx(&scene, "Red").unwrap();
    edit_material(&mut scene, |m| m.roughness = 0.75);
    let out = exported_maps(&scene, true);
    assert!(!has_link(&out, "Roughness", "sum", "Result"));
    assert!(has_link(&out, "Metallic", "double", "Result"));
    assert!(has_link(&out, "Color", "mix", "Color"));
    let back = import_bytes(&out, "edited-utility").scene;
    assert_eq!(input(&back, Input::Roughness), 0.75);
    assert_eq!(input(&back, Input::Metallic), 0.5);
    assert_eq!(input(&back, Input::BaseColor), 0.34375);
    assert_eq!(
        original,
        lwo3_source_materialx(&round_trip(&scene), "Red").unwrap().0
    );
}

#[test]
fn unsupported_or_ambiguous_branches_fall_back_independently() {
    for case in [
        "cyclic",
        "invalid",
        "missing",
        "envelope",
        "wrong-type",
        "wrong-output",
        "plugin",
        "duplicate",
        "ambiguous",
        "blend",
        "invert",
    ] {
        let body = fixture(case);
        let imported = import_bytes(&object(&body), case);
        assert!(
            imported
                .notes
                .iter()
                .any(|n| n.contains("Color:") && n.contains("stored material setting")),
            "{case}: {:?}",
            imported.notes
        );
        let scene = round_trip(&imported.scene);
        assert_eq!(input(&scene, Input::BaseColor), 0.25, "{case}");
        assert_eq!(input(&scene, Input::Roughness), 0.25, "{case}");
        assert_eq!(input(&scene, Input::Metallic), 0.5, "{case}");
        let (doc, _) = lwo3_source_materialx(&scene, "Red").unwrap();
        assert_eq!(doc.all("mix").count(), 0);
        assert_eq!(doc.all("add").count(), 2);
        let restored: Vec<_> = scene
            .shader_tree
            .nodes
            .iter()
            .flat_map(|n| n.extras.tags())
            .filter(|t| t.kind.starts_with("LWO3.SURF.v1."))
            .flat_map(|t| STANDARD.decode(&t.value).unwrap())
            .collect();
        assert_eq!(restored, body.0);
        let trusted = matches!(case, "blend" | "invert");
        let out = exported_maps(&scene, trusted);
        assert_eq!(has_link(&out, "Color", "mix", "Color"), trusted, "{case}");
    }
}

#[test]
fn direct_color_and_add_on_standard_keep_diffuse_and_inverse_gloss() {
    let color = parameter(b"COLR", B::default().v(0.25, 0.5, 0.125), 0);
    let nodes = node("Surface", "end", B::default())
        .bytes(&node("Input", "src", B::default()).0)
        .bytes(&node("Standard", "old", material(false)).0)
        .bytes(&node("Color", "pigment", color).0)
        .bytes(&add("sum", 0.125, 0.25).0);
    let links = link("end", "Material", "old", "Material")
        .bytes(&link("old", "Color", "pigment", "Color").0)
        .bytes(&link("old", "Glossiness", "sum", "Result").0);
    let body = graph_body(false, nodes, links);
    let scene = import_bytes(&object(&body), "standard-utility").scene;
    assert_eq!(input(&scene, Input::Roughness), 0.625);
    assert_eq!(input(&scene, Input::BaseColor), 0.125);
    let (doc, notes) = lwo3_source_materialx(&scene, "Red").unwrap();
    assert!(notes.iter().any(|n| n.contains("gloss conversion")));
    assert_eq!(doc.all("add").count(), 1);
    assert_eq!(doc.all("clamp").count(), 1);
    assert_eq!(doc.all("invert").count(), 1);
    let (_, back) = materialx::import::surface(&doc, None, Path::new("")).unwrap();
    assert_eq!(back.values.get(Param::BaseWeight).float(), 0.5);
    assert_eq!(
        back.values.get(Param::BaseColor).color(),
        [0.25, 0.5, 0.125]
    );
    assert_eq!(
        back.values.get(Param::EmissionColor),
        back.values.get(Param::BaseColor)
    );
    assert_eq!(back.values.get(Param::SpecularRoughness).float(), 0.625);
}

#[test]
fn source_materialx_keeps_one_scalar_through_gloss_and_length_conversions() {
    let scalar = parameter(b"SCLR", B::default().f(0.125), 0);
    let mut attrs = param("Color", &[0.125, 0.25, 0.5]);
    let mut links = link("end", "Material", "old", "Material");
    for input in [
        "Diffuse",
        "Glossiness",
        "Clearcoat Gloss",
        "Transmittance Distance",
        "Distance",
    ] {
        attrs = attrs.bytes(&param(input, &[0.7]).0);
        links = links.bytes(&link("old", input, "control", "Scalar").0);
    }
    let nodes = node("Surface", "end", B::default())
        .bytes(&node("Input", "src", B::default()).0)
        .bytes(&node("Standard", "old", attributes(false, attrs)).0)
        .bytes(&node("Scalar", "control", scalar).0);
    let body = graph_body(true, nodes, links);
    let scene = round_trip(&import_bytes(&object(&body), "shared-units").scene);
    let before = crate::persistence::encode(&scene).unwrap();
    let (doc, notes) = lwo3_source_materialx(&scene, "Red").unwrap();
    assert!(notes.iter().any(|n| n.contains("metres to centimetres")));
    let xml = materialx::write::material(&doc, "Red");
    let mut doc = materialx::doc::parse(&xml).unwrap();
    assert_eq!(doc.all("constant").count(), 1);
    assert_eq!(doc.all("multiply").count(), 2);
    assert_eq!(doc.all("invert").count(), 2);
    for value in [0.125f64, 1.25, -0.125] {
        let control = doc
            .elements
            .iter_mut()
            .find(|e| e.category == "constant")
            .unwrap();
        control.inputs[0].value = Some(value.to_string());
        let (_, back) = materialx::import::surface(&doc, None, Path::new("")).unwrap();
        for p in [Param::SpecularRoughness, Param::CoatRoughness] {
            assert_eq!(back.values.get(p).float(), 1. - value.clamp(0., 1.));
        }
        for p in [
            Param::BaseWeight,
            Param::TransmissionDepth,
            Param::SubsurfaceRadius,
        ] {
            assert_eq!(back.values.get(p).float(), value);
        }
        let (graph, _) = materialx::graph::preset(&doc, None, Path::new("")).unwrap();
        let saved = round_trip(&graph.scene);
        let source = saved.shader_tree.node_graphs.graphs[0]
            .materialx
            .as_ref()
            .unwrap();
        assert_eq!(source.text, materialx::write::material(&doc, "Red"));
    }
    assert_eq!(before, crate::persistence::encode(&scene).unwrap());
    let raw = exported_maps(&scene, true);
    let graph = &body.0[body.0.windows(4).position(|w| w == b"NODS").unwrap()..];
    assert!(raw.windows(graph.len()).any(|w| w == graph));
}

#[test]
fn shared_add_chain_survives_materialx_layer_and_node_routes() {
    // Every Add reads the same prior result twice. Ten shared nodes,
    // not a separate branch of duplicated driver nodes per consumer.
    const LEVELS: i32 = 10;
    let start = parameter(b"SCLR", B::default().f(0.5 * 2f32.powi(-LEVELS)), 0);
    let mut nodes = node("Surface", "end", B::default())
        .bytes(&node("Input", "src", B::default()).0)
        .bytes(&node("Principled BSDF", "paint", material(true)).0)
        .bytes(&node("Scalar", "control", start).0);
    let mut links = link("end", "Material", "paint", "Material");
    let mut previous = "control".to_string();
    let mut output = "Scalar";
    for i in 0..LEVELS {
        let name = format!("sum{i}");
        nodes = nodes.bytes(&add(&name, 0., 0.).0);
        for socket in ["A", "B"] {
            links = links.bytes(&link(&name, socket, &previous, output).0);
        }
        previous = name;
        output = "Result";
    }
    for socket in ["Metallic", "Roughness"] {
        links = links.bytes(&link("paint", socket, &previous, output).0);
    }
    let original = import_bytes(&object(&graph_body(true, nodes, links)), "shared-chain").scene;
    let (doc, _) = lwo3_source_materialx(&original, "Red").unwrap();
    let (_, read) = materialx::import::surface(&doc, None, Path::new("")).unwrap();
    for p in [Param::BaseMetalness, Param::SpecularRoughness] {
        assert_eq!(read.values.get(p).float(), 0.5);
    }
    let (graph, _) = bake::graph_model(&original, Path::new(""));
    let raw = exported_maps(&round_trip(&graph), false);
    let back = import_bytes(&raw, "chain-return").scene;
    let (doc, _) = lwo3_source_materialx(&back, "Red").unwrap();
    assert_eq!(doc.all("add").count(), LEVELS as usize);
    assert_eq!(doc.all("constant").count(), 1);
    for input_name in [Input::Metallic, Input::Roughness] {
        assert_eq!(input(&back, input_name), 0.5);
    }
}

#[test]
fn source_conversion_refuses_missing_archives_without_changes() {
    let scene = maps_scene();
    let before = crate::persistence::encode(&scene).unwrap();
    assert!(lwo3_source_materialx(&scene, "Blue").is_err());
    assert_eq!(before, crate::persistence::encode(&scene).unwrap());
}
