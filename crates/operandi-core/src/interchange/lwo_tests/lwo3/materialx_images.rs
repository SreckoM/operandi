use super::*;
use crate::interchange::lwo_write::image::{
    Sampling, Still,
    color::{Color, Space},
};
use crate::materialx;
use crate::shader_tree::ImageAlpha;
use crate::texture_locator::Tiling;

pub(super) const UV: &str = "Unwrap <A> & B";
pub(super) const FILE: &str = "Images/RGB & masks.png";

pub(super) fn picture() -> Still {
    Still {
        color: Color {
            rgb: Some(Space::Linear),
            alpha: Some(Space::Srgb),
        },
        normal: false,
        path: FILE.into(),
        uv: UV.into(),
        settings: Sampling {
            repeat: [2., 4.],
            tiling: [Tiling::Mirror, Tiling::Edge],
            background: [0.125, 0.25, 0.5],
            opacity: 0.375,
            ..Default::default()
        },
    }
}

#[test]
fn image_with_driven_coordinates_is_never_relabelled_as_a_direct_still() {
    let nodes = node("Surface", "end", B::default())
        .bytes(&node("Input", "src", B::default()).0)
        .bytes(&node("Principled BSDF", "paint", material(true)).0)
        .bytes(&node("Image", "tex", B(picture().encode())).0);
    let links = link("end", "Material", "paint", "Material")
        .bytes(&link("paint", "Color", "tex", "Color").0)
        .bytes(&link("tex", "Position", "src", "World Position").0);
    let imported = import_bytes(&object(&graph_body(true, nodes, links)), "driven-still");
    assert!(imported.scene.images.is_empty());
    let saved = crate::persistence::encode(&imported.scene).unwrap();
    let scene = crate::persistence::decode(&saved).unwrap();
    let (doc, notes) = lwo3_source_materialx(&scene, "Red").unwrap();
    assert_eq!(doc.all("image").count(), 0);
    assert!(notes.iter().any(|n| n.contains("driven image")));
    assert_eq!(
        base_colour(&scene, item(&scene, "Body").id, "Red"),
        [0.25, 0.5, 0.75]
    );
    assert_eq!(saved, crate::persistence::encode(&scene).unwrap());
}

pub(super) fn packed(pic: &Still, channel: &str) -> Vec<u8> {
    let nodes = node("Surface", "end", B::default())
        .bytes(&node("Input", "src", B::default()).0)
        .bytes(&node("Principled BSDF", "paint", material(true)).0)
        .bytes(&node("Image", "tex", B(pic.encode())).0);
    let links = link("end", "Material", "paint", "Material")
        .bytes(&link("paint", "Color", "tex", "Color").0)
        .bytes(&link("paint", "Roughness", "tex", "Green").0)
        .bytes(&link("paint", "Metallic", "tex", channel).0);
    object(&graph_body(true, nodes, links))
}

fn check_packed(scene: &mut Scene) {
    for (effect, expected) in [
        (Effect::DiffuseColor, Swizzle::Rgba),
        (Effect::Roughness, Swizzle::Green),
        (Effect::Metallic, Swizzle::Blue),
    ] {
        let l = uv_strength::locator(scene, effect);
        assert_eq!(l.uv_map.as_deref(), Some(UV));
        assert_eq!(l.repeat, [2., 4.]);
        assert_eq!(l.tiling, [Tiling::Mirror, Tiling::Edge]);
        assert_eq!(*uv_strength::opacity(scene, effect), 0.375);
        let settings = scene
            .shader_tree
            .nodes
            .iter()
            .find_map(|node| {
                let NodeKind::Texture(t) = &node.kind else {
                    return None;
                };
                let TextureSource::ImageMap { settings, .. } = &t.source else {
                    return None;
                };
                (t.effect == effect).then_some(settings)
            })
            .unwrap();
        assert_eq!(settings.swizzle, expected);
        assert_eq!(
            settings.gamma,
            if effect == Effect::DiffuseColor {
                2.2
            } else {
                1.
            }
        );
        if effect != Effect::DiffuseColor {
            assert_eq!(settings.alpha, ImageAlpha::PackedSrgb);
        }
    }
    edit_material(scene, |m| {
        assert_eq!(m.diffuse_color, [0.125, 0.25, 0.5]);
        assert_eq!(m.roughness, 0.25);
        assert_eq!(m.metallic, 0.5);
    });
}

fn relative_source(folder: &Path, value: u8) -> PathBuf {
    let image = folder.join(FILE);
    fs::create_dir_all(image.parent().unwrap()).unwrap();
    image::save_buffer(&image, &[value, 16, 32, 128], 1, 1, image::ColorType::Rgba8).unwrap();
    let source = folder.join("source.lwo");
    fs::write(&source, packed(&picture(), "Luma")).unwrap();
    source
}

fn check_destination(scene: &Scene, path: &Path, image: &Path) -> Vec<u8> {
    let before = crate::persistence::encode(scene).unwrap();
    let report = export(path, scene, ExportFormat::Lwo3).unwrap();
    assert!(
        report
            .notes
            .iter()
            .any(|n| n.contains("preserved original")),
        "{:?}",
        report.notes
    );
    assert_eq!(before, crate::persistence::encode(scene).unwrap());
    let bytes = fs::read(path).unwrap();
    for (input, output) in [
        ("Metallic", "Luma"),
        ("Roughness", "Green"),
        ("Color", "Color"),
    ] {
        assert!(has_link(&bytes, input, "tex", output));
    }
    let back = import(path).unwrap().scene;
    assert_eq!(back.images.len(), 1);
    assert_eq!(Path::new(&back.images[0].path), image);
    bytes
}

#[test]
fn relative_picture_keeps_the_original_graph_beside_the_source_after_reopen() {
    let folder = tempfile::tempdir().unwrap();
    let source = relative_source(folder.path(), 128);
    let image = folder.path().join(FILE);
    let original = fs::read(&source).unwrap();
    let pixels = fs::read(&image).unwrap();
    let saved = crate::persistence::encode(&import(&source).unwrap().scene).unwrap();
    let mut scene = crate::persistence::decode(&saved).unwrap();
    let copy = check_destination(&scene, &folder.path().join("sibling.lwo"), &image);
    let graph = &original[original.windows(4).position(|w| w == b"NODS").unwrap()..];
    assert!(copy.windows(graph.len()).any(|w| w == graph));
    let relative = B::default().s(FILE).0;
    assert_eq!(
        copy.windows(relative.len())
            .filter(|w| *w == relative)
            .count(),
        2
    );
    *uv_strength::opacity(&mut scene, Effect::Roughness) = 0.625;
    let edited = folder.path().join("changed.lwo");
    export(&edited, &scene, ExportFormat::Lwo3).unwrap();
    let bytes = fs::read(&edited).unwrap();
    let payload = picture().encode();
    assert!(bytes.windows(payload.len()).any(|w| w == payload));
    assert!(has_link(&bytes, "Metallic", "tex", "Luma"));
    let mut back = import(&edited).unwrap().scene;
    assert_eq!(back.images.len(), 1);
    assert_eq!(*uv_strength::opacity(&mut back, Effect::Roughness), 0.625);
    assert_eq!(fs::read(&source).unwrap(), original);
    assert_eq!(fs::read(&image).unwrap(), pixels);
}

#[test]
fn relative_picture_export_respects_relocation_and_real_same_name_relinks() {
    let folder = tempfile::tempdir().unwrap();
    let other = folder.path().join("elsewhere");
    let source = relative_source(folder.path(), 128);
    relative_source(&other, 192);
    let saved = crate::persistence::encode(&import(&source).unwrap().scene).unwrap();
    let mut scene = crate::persistence::decode(&saved).unwrap();
    let original = folder.path().join(FILE);
    let moved = check_destination(&scene, &other.join("moved.lwo"), &original);
    let new = other.join(FILE);
    scene.images[0].path = new.to_str().unwrap().into();
    let relink = check_destination(&scene, &folder.path().join("relinked.lwo"), &new);
    for bytes in [moved, relink] {
        let payload = picture().encode();
        assert!(!bytes.windows(payload.len()).any(|w| w == payload));
    }
}

#[test]
fn relative_picture_requires_an_existing_direct_match_and_preserves_separators() {
    let folder = tempfile::tempdir().unwrap();
    let source = relative_source(folder.path(), 128);
    let mut pic = picture();
    pic.path = FILE.replace('/', "\\");
    let raw = packed(&pic, "Luma");
    let source = source.with_file_name("slashes.lwo");
    fs::write(&source, &raw).unwrap();
    let scene = import(&source).unwrap().scene;
    let image = folder.path().join(FILE);
    let out = check_destination(&scene, &folder.path().join("first.lwo"), &image);
    let graph = &raw[raw.windows(4).position(|w| w == b"NODS").unwrap()..];
    assert!(out.windows(graph.len()).any(|w| w == graph));
    fs::rename(&image, image.with_file_name("away.png")).unwrap();
    let gone = check_destination(&scene, &folder.path().join("missing.lwo"), &image);
    assert!(!gone.windows(graph.len()).any(|w| w == graph));
    let explicit = image.to_string_lossy().replace('\\', "/");
    let explicit = explicit
        .strip_prefix('/')
        .map_or_else(|| explicit.clone(), |p| format!(":{p}"));
    let encoded = B::default().s(&explicit).0;
    assert_eq!(
        gone.windows(encoded.len())
            .filter(|w| *w == encoded)
            .count(),
        2
    );
}

#[test]
fn missing_absolute_picture_never_rebinds_to_an_unrelated_destination_namesake() {
    let folder = tempfile::tempdir().unwrap();
    let source = relative_source(folder.path(), 24);
    let intended = folder.path().join(FILE);
    let scene = import(&source).unwrap().scene;
    let destination = folder.path().join("destination");
    relative_source(&destination, 221);
    let decoy = destination.join(FILE);
    let original = fs::read(&decoy).unwrap();
    fs::rename(&intended, intended.with_file_name("unavailable.png")).unwrap();
    let moved = destination.join("moved.lwo");
    export(&moved, &scene, ExportFormat::Lwo3).unwrap();
    let back = import(&moved).unwrap();
    assert_eq!(Path::new(&back.scene.images[0].path), intended);
    assert!(back.notes.iter().any(|n| n.contains("Missing LWO3 image")));
    assert_eq!(fs::read(&decoy).unwrap(), original);
}

#[test]
fn missing_qualified_picture_keeps_its_name_until_the_folder_is_repaired() {
    let folder = tempfile::tempdir().unwrap();
    let source = relative_source(folder.path(), 63);
    let bytes = fs::read(&source).unwrap();
    let intended = folder.path().join(FILE);
    let decoy = folder.path().join(intended.file_name().unwrap());
    fs::rename(&intended, &decoy).unwrap();
    let missing = import(&source).unwrap();
    assert!(
        missing
            .notes
            .iter()
            .any(|n| n.contains("Missing LWO3 image"))
    );
    let scene =
        crate::persistence::decode(&crate::persistence::encode(&missing.scene).unwrap()).unwrap();
    assert_eq!(Path::new(&scene.images[0].path), intended);
    fs::rename(&decoy, &intended).unwrap();
    check_destination(&scene, &folder.path().join("repaired.lwo"), &intended);
    let objects = folder.path().join("Objects");
    fs::create_dir(&objects).unwrap();
    let alternate = objects.join("nested.lwo");
    fs::write(&alternate, &bytes).unwrap();
    let loaded = import(&alternate).unwrap();
    assert!(
        !loaded
            .notes
            .iter()
            .any(|n| n.contains("Missing LWO3 image"))
    );
    assert_eq!(Path::new(&loaded.scene.images[0].path), intended);
    assert_eq!(fs::read(&source).unwrap(), bytes);
}

#[test]
fn sibling_preserves_an_inactive_material_sharing_the_active_picture() {
    let folder = tempfile::tempdir().unwrap();
    let source = relative_source(folder.path(), 93).with_file_name("alternative.lwo");
    let pic = picture();
    let nodes = node("Surface", "end", B::default())
        .bytes(&node("Input", "src", B::default()).0)
        .bytes(&node("Standard", "old", material(false)).0)
        .bytes(&node("Principled BSDF", "paint", material(true)).0)
        .bytes(&node("Image", "tex", B(pic.encode())).0);
    let inactive = link("old", "Color", "tex", "Color").0;
    let links = link("end", "Material", "paint", "Material")
        .bytes(&inactive)
        .bytes(&link("paint", "Color", "tex", "Color").0)
        .bytes(&link("paint", "Roughness", "tex", "Green").0)
        .bytes(&link("paint", "Metallic", "tex", "Luma").0);
    let raw = object(&graph_body(true, nodes, links));
    fs::write(&source, &raw).unwrap();
    let mut scene = import(&source).unwrap().scene;
    let out = check_destination(
        &scene,
        &folder.path().join("copy.lwo"),
        &folder.path().join(FILE),
    );
    let graph = &raw[raw.windows(4).position(|w| w == b"NODS").unwrap()..];
    assert!(out.windows(graph.len()).any(|w| w == graph));
    *uv_strength::opacity(&mut scene, Effect::Roughness) = 0.625;
    let changed = folder.path().join("edited.lwo");
    export(&changed, &scene, ExportFormat::Lwo3).unwrap();
    let bytes = fs::read(changed).unwrap();
    assert!(bytes.windows(inactive.len()).any(|w| w == inactive));
    assert!(has_link(&bytes, "Color", "tex", "Color"));
    assert!(has_link(&bytes, "Metallic", "tex", "Luma"));
    assert!(!has_link(&bytes, "Roughness", "tex", "Green"));
    assert_eq!(fs::read(&source).unwrap(), raw);
}

fn alpha_gamma(scene: &mut Scene) -> &mut f64 {
    scene
        .shader_tree
        .nodes
        .iter_mut()
        .find_map(|node| {
            let NodeKind::Texture(t) = &mut node.kind else {
                return None;
            };
            let TextureSource::ImageMap { settings, .. } = &mut t.source else {
                return None;
            };
            (t.effect == Effect::Metallic).then_some(&mut settings.gamma)
        })
        .unwrap()
}

#[test]
fn conflicting_rgb_overrides_leave_the_shared_alpha_wire_correct() {
    let folder = tempfile::tempdir().unwrap();
    let path = relative_source(folder.path(), 96).with_file_name("profiles.lwo");
    let original = packed(&picture(), "Alpha");
    fs::write(&path, &original).unwrap();
    let mut scene = import(&path).unwrap().scene;
    for node in &mut scene.shader_tree.nodes {
        if let NodeKind::Texture(layer) = &mut node.kind
            && layer.effect == Effect::DiffuseColor
            && let TextureSource::ImageMap { settings, .. } = &mut layer.source
        {
            // Colour now requests sRGB, Roughness still requests linear.
            settings.gamma = 1.;
        }
    }
    let saved = crate::persistence::encode(&scene).unwrap();
    let output = folder.path().join("sibling.lwo");
    let report = export(&output, &scene, ExportFormat::Lwo3).unwrap();
    assert!(
        report
            .notes
            .iter()
            .any(|n| n.contains("Conflicting colour")),
        "{:?}",
        report.notes
    );
    let mut back = import(&output).unwrap().scene;
    assert_eq!(*alpha_gamma(&mut back), 1. / 2.2);
    let (doc, _) = lwo3_source_materialx(&back, "Red").unwrap();
    for exponent in ["2.2", "2.4"] {
        assert_eq!(
            doc.all("power")
                .filter(|n| n.input("in2").unwrap().value.as_deref() == Some(exponent))
                .count(),
            1
        );
    }
    assert_eq!(saved, crate::persistence::encode(&scene).unwrap());
    assert_eq!(fs::read(path).unwrap(), original);
}

#[test]
fn conflicting_alpha_output_and_coverage_profiles_are_reported() {
    let folder = tempfile::tempdir().unwrap();
    let path = relative_source(folder.path(), 96).with_file_name("conflict.lwo");
    let original = packed(&picture(), "Alpha");
    fs::write(&path, &original).unwrap();
    let mut scene = import(&path).unwrap().scene;
    *alpha_gamma(&mut scene) = 1.;
    let saved = crate::persistence::encode(&scene).unwrap();
    let file = folder.path().join("copy.lwo");
    let report = export(&file, &scene, ExportFormat::Lwo3).unwrap();
    assert!(
        report
            .notes
            .iter()
            .any(|n| n.contains("Conflicting colour") && n.contains("alpha")),
        "{:?}",
        report.notes
    );
    assert_eq!(saved, crate::persistence::encode(&scene).unwrap());
    assert_eq!(original, fs::read(path).unwrap());
}

#[test]
fn srgb_picture_keeps_one_clip_and_its_independent_alpha_profile_when_edited() {
    for alpha in [Some(Space::Srgb), Some(Space::Linear), None] {
        let folder = tempfile::tempdir().unwrap();
        let source = relative_source(folder.path(), 96).with_file_name("gamma.lwo");
        let mut pic = picture();
        pic.color = Color {
            rgb: Some(Space::Srgb),
            alpha,
        };
        let original = packed(&pic, "Alpha");
        let graph = &original[original.windows(4).position(|w| w == b"NODS").unwrap()..];
        fs::write(&source, &original).unwrap();
        let saved = crate::persistence::encode(&import(&source).unwrap().scene).unwrap();
        let mut scene = crate::persistence::decode(&saved).unwrap();
        for edited in [false, true] {
            if edited {
                // The clip has one alpha profile for the separate
                // Alpha output and the packed Green coverage.
                for node in &mut scene.shader_tree.nodes {
                    if let NodeKind::Texture(layer) = &mut node.kind
                        && layer.effect == Effect::Roughness
                        && let TextureSource::ImageMap { settings, .. } = &mut layer.source
                    {
                        settings.alpha = if alpha == Some(Space::Srgb) {
                            ImageAlpha::PackedLinear
                        } else {
                            ImageAlpha::PackedSrgb
                        };
                    }
                }
                *alpha_gamma(&mut scene) = if alpha == Some(Space::Srgb) {
                    1.
                } else {
                    1. / 2.2
                };
            }
            let file = folder.path().join(format!("copy-{edited}.lwo"));
            let report = export(&file, &scene, ExportFormat::Lwo3).unwrap();
            assert!(
                report
                    .notes
                    .iter()
                    .any(|n| n.contains("preserved original")),
                "{alpha:?} {edited}: {:?}",
                report.notes
            );
            assert!(
                !report
                    .notes
                    .iter()
                    .any(|n| n.contains("Conflicting colour")),
                "{alpha:?} {edited}: {:?}",
                report.notes
            );
            let bytes = fs::read(&file).unwrap();
            assert_eq!(bytes.windows(4).filter(|w| *w == b"CLIP").count(), 2);
            assert_eq!(bytes.windows(4).filter(|w| *w == b"CLRS").count(), 2);
            assert_eq!(bytes.windows(graph.len()).any(|w| w == graph), !edited);
            for (input, output) in [
                ("Color", "Color"),
                ("Roughness", "Green"),
                ("Metallic", "Alpha"),
            ] {
                assert!(has_link(&bytes, input, "tex", output));
            }
            let mut back = import(&file).unwrap().scene;
            assert_eq!(*alpha_gamma(&mut back), *alpha_gamma(&mut scene));
            let (doc, _) = lwo3_source_materialx(&back, "Red").unwrap();
            assert_eq!(
                doc.all("power")
                    .filter(|n| n.input("in2").unwrap().value.as_deref() == Some("2.2"))
                    .count(),
                usize::from(*alpha_gamma(&mut scene) != 1.)
            );
            assert!(doc.all("image").any(|n| n.input("file").unwrap().colorspace.as_deref() == Some("srgb_texture")));
        }
        assert_eq!(fs::read(&source).unwrap(), original);
    }
}

#[test]
fn a_shared_faded_picture_keeps_its_full_rgb_background_and_original_node() {
    let folder = tempfile::tempdir().unwrap();
    let mut pic = picture();
    pic.path = folder
        .path()
        .join(FILE)
        .to_string_lossy()
        .replace('\\', "/");
    if let Some(path) = pic.path.strip_prefix('/') {
        pic.path = format!(":{path}");
    }
    for channel in ["Blue", "Red", "Alpha", "Luma"] {
        let original = packed(&pic, channel);
        let graph = &original[original.windows(4).position(|w| w == b"NODS").unwrap()..];
        let scene = import_bytes(&original, "faded-shared").scene;
        let saved = crate::persistence::encode(&scene).unwrap();
        let mut reopened = crate::persistence::decode(&saved).unwrap();
        let raw = exported_maps(&reopened, true);
        assert!(raw.windows(graph.len()).any(|w| w == graph), "{channel}");
        assert_eq!(saved, crate::persistence::encode(&reopened).unwrap());
        *uv_strength::opacity(&mut reopened, Effect::Roughness) = 0.625;
        let edited = exported_maps(&reopened, true);
        assert!(has_link(&edited, "Metallic", "tex", channel));
        assert!(has_link(&edited, "Color", "tex", "Color"));
        let mut back = import_bytes(&edited, "faded-shared-edit").scene;
        assert_eq!(*uv_strength::opacity(&mut back, Effect::Roughness), 0.625);
        assert_eq!(*uv_strength::opacity(&mut back, Effect::Metallic), 0.375);
    }
}

#[test]
fn luma_survives_a_saved_materialx_graph_and_a_fresh_lwo3() {
    for opacity in [0.375, 1.] {
        let mut pic = picture();
        pic.settings.opacity = opacity;
        let source = import_bytes(&packed(&pic, "Luma"), "luma").scene;
        let (graph, _) = bake::graph_model(&source, Path::new(""));
        let saved = crate::persistence::encode(&graph).unwrap();
        let graph = crate::persistence::decode(&saved).unwrap();
        let raw = exported_maps(&graph, false);
        assert_eq!(saved, crate::persistence::encode(&graph).unwrap());
        let mut back = import_bytes(&raw, "luma-back").scene;
        let (doc, _) = lwo3_source_materialx(&back, "Red").unwrap();
        let shader = doc.all("open_pbr_surface").next().unwrap();
        let driver = |n: &materialx::doc::Element, name: &str| {
            doc.element(n.input(name).unwrap().nodename.as_deref().unwrap())
                .unwrap()
        };
        let mut extract = driver(shader, "base_metalness");
        if opacity < 1. {
            assert_eq!(extract.category, "mix");
            assert_eq!(
                extract.input("mix").unwrap().value.as_deref(),
                Some("0.375")
            );
            extract = driver(extract, "fg");
        }
        assert_eq!(extract.category, "extract");
        assert_eq!(extract.input("index").unwrap().value.as_deref(), Some("0"));
        let luma = driver(extract, "in");
        assert_eq!(luma.category, "luminance");
        let mut image = driver(luma, "in");
        if image.category == "convert" {
            assert_eq!(image.ty, "color3");
            image = driver(image, "in");
            assert_eq!(image.ty, "color4");
        }
        assert_eq!(image.category, "image");
        assert_eq!(
            uv_strength::locator(&mut back, Effect::Metallic)
                .uv_map
                .as_deref(),
            Some(UV)
        );
        assert_eq!(*uv_strength::opacity(&mut back, Effect::Metallic), opacity);
        let (layers, notes) =
            materialx::import::preset(&doc, None, Path::new(""), &|_| Some((2, 2))).unwrap();
        assert!(
            layers.scene.shader_tree.node_graphs.graphs.is_empty(),
            "{notes:?}"
        );
        for scene in [&back, &layers.scene] {
            let settings = scene
                .shader_tree
                .nodes
                .iter()
                .find_map(|n| {
                    let NodeKind::Texture(t) = &n.kind else {
                        return None;
                    };
                    let TextureSource::ImageMap { settings, .. } = &t.source else {
                        return None;
                    };
                    (t.effect == Effect::Metallic).then_some(settings)
                })
                .unwrap();
            assert_eq!(settings.alpha, ImageAlpha::Ignore);
            assert_eq!(settings.swizzle, Swizzle::Rgba);
        }
    }
}

#[test]
fn luma_with_other_weights_or_placement_stays_in_the_materialx_graph() {
    use materialx::doc::Port;
    let source = import_bytes(&packed(&picture(), "Luma"), "luma-controls").scene;
    let (doc, _) = lwo3_source_materialx(&source, "Red").unwrap();
    let shader = doc.all("open_pbr_surface").next().unwrap();
    let name = |socket| shader.input(socket).unwrap().nodename.clone().unwrap();
    let metallic = name("base_metalness");
    let roughness = name("specular_roughness");
    for change in ["coefficients", "opacity", "offset", "roughness"] {
        let mut modified = doc.clone();
        for node in &mut modified.elements {
            match change {
                "coefficients" if node.category == "luminance" => {
                    let p = node
                        .inputs
                        .iter_mut()
                        .find(|p| p.name == "lumacoeffs")
                        .unwrap();
                    p.value = Some("1, 0, 0".into());
                }
                "opacity" if node.name == metallic => {
                    let p = node.inputs.iter_mut().find(|p| p.name == "mix").unwrap();
                    p.value = None;
                    p.nodename = Some(roughness.clone());
                }
                "offset" if node.category == "place2d" => {
                    node.inputs.push(Port {
                        name: "offset".into(),
                        ty: "vector2".into(),
                        value: Some("0.25, 0".into()),
                        ..Default::default()
                    });
                }
                "roughness" if node.category == "open_pbr_surface" => {
                    let p = node
                        .inputs
                        .iter_mut()
                        .find(|p| p.name == "specular_roughness")
                        .unwrap();
                    p.nodename = Some(metallic.clone());
                }
                _ => {}
            }
        }
        let (preset, notes) =
            materialx::import::preset(&modified, None, Path::new(""), &|_| Some((2, 2))).unwrap();
        let tree = &preset.scene.shader_tree;
        if change == "roughness" {
            assert!(tree.node_graphs.graphs.is_empty());
            assert!(tree.nodes.iter().any(|n| {
                matches!(&n.kind, NodeKind::Texture(t) if t.effect == Effect::Roughness)
                    && n.layer.opacity == 0.375
            }));
            continue;
        }
        assert_eq!(tree.node_graphs.graphs.len(), 1, "{change}");
        assert!(
            notes.iter().any(|n| n.contains(if change == "offset" {
                "(mix)"
            } else {
                "luminance"
            })),
            "{change}: {notes:?}"
        );
        // An offset now also rejects the shared RGBA mix first. Check
        // the scalar's own refusal through the per-input reader.
        let (_, partial) =
            materialx::import::surface_partial(&modified, None, Path::new("")).unwrap();
        assert!(
            partial.notes.iter().any(|n| n.contains("base_metalness")),
            "{change}: {:?}",
            partial.notes
        );
        let scene = crate::persistence::decode(&crate::persistence::encode(&preset.scene).unwrap())
            .unwrap();
        let graph = scene.shader_tree.node_graphs.graphs[0]
            .materialx
            .as_ref()
            .unwrap();
        assert_eq!(graph.text, materialx::write::material(&modified, "Red"));
    }
}

#[test]
fn a_partial_graph_reader_keeps_the_independent_luma_picture() {
    let scene = import_bytes(&packed(&picture(), "Luma"), "partial-luma").scene;
    let (mut doc, _) = lwo3_source_materialx(&scene, "Red").unwrap();
    doc.elements.push(materialx::doc::Element {
        name: "Noise".into(),
        category: "noise3d".into(),
        ty: "float".into(),
        ..Default::default()
    });
    let shader = doc
        .elements
        .iter_mut()
        .find(|n| n.category == "open_pbr_surface")
        .unwrap();
    let roughness = shader
        .inputs
        .iter_mut()
        .find(|p| p.name == "specular_roughness")
        .unwrap();
    roughness.nodename = Some("Noise".into());
    let (_, partial) = materialx::import::surface_partial(&doc, None, Path::new("")).unwrap();
    assert!(
        partial
            .images
            .iter()
            .any(|(p, _)| *p == crate::openpbr::Param::BaseMetalness)
    );
    assert!(
        partial
            .notes
            .iter()
            .any(|n| n.contains("specular_roughness") && !n.contains("base_metalness"))
    );
    let (preset, _) =
        materialx::import::preset(&doc, None, Path::new(""), &|_| Some((2, 2))).unwrap();
    assert_eq!(preset.scene.shader_tree.node_graphs.graphs.len(), 1);
}

#[test]
fn a_single_hdr_colour_image_keeps_its_profile_in_a_rebuilt_graph() {
    for ext in ["EXR", "hdr"] {
        for profile in [Some(Space::Srgb), Some(Space::Linear), None] {
            let mut pic = picture();
            pic.color.rgb = profile;
            pic.path = format!("Images/Color.{ext}");
            let nodes = node("Surface", "end", B::default())
                .bytes(&node("Input", "src", B::default()).0)
                .bytes(&node("Principled BSDF", "paint", material(true)).0)
                .bytes(&node("Image", "tex", B(pic.encode())).0);
            let links = link("end", "Material", "paint", "Material")
                .bytes(&link("paint", "Color", "tex", "Color").0);
            let scene = import_bytes(&object(&graph_body(true, nodes, links)), "hdr-source").scene;
            let (graph, _) = bake::graph_model(&scene, Path::new(""));
            let back = import_bytes(&exported_maps(&graph, false), "hdr-return").scene;
            let (doc, _) = lwo3_source_materialx(&back, "Red").unwrap();
            let image = doc.all("image").next().unwrap();
            let expected = if profile == Some(Space::Srgb) {
                "srgb_texture"
            } else {
                "raw"
            };
            assert_eq!(
                image.input("file").unwrap().colorspace.as_deref(),
                Some(expected),
                "{ext} {profile:?}"
            );
        }
    }
}

#[test]
fn floating_picture_defaults_to_linear_and_keeps_explicit_overrides() {
    for (rgb, expected) in [(None, "lin_rec709"), (Some(Space::Srgb), "srgb_texture")] {
        let mut pic = picture();
        pic.path = "Images/HDR.EXR".into();
        pic.color.rgb = rgb;
        let scene = import_bytes(&packed(&pic, "Blue"), "floating-profile").scene;
        let (doc, _) = lwo3_source_materialx(&scene, "Red").unwrap();
        let shader = doc.all("open_pbr_surface").next().unwrap();
        let mix = doc
            .element(
                shader
                    .input("base_color")
                    .unwrap()
                    .nodename
                    .as_deref()
                    .unwrap(),
            )
            .unwrap();
        let convert = doc
            .element(mix.input("fg").unwrap().nodename.as_deref().unwrap())
            .unwrap();
        assert_eq!(
            doc.element(convert.input("in").unwrap().nodename.as_deref().unwrap())
                .unwrap()
                .input("file")
                .unwrap()
                .colorspace
                .as_deref(),
            Some(expected)
        );
    }
}

fn assert_alpha_power(doc: &materialx::doc::Document) {
    let driver = |n: &materialx::doc::Element, name: &str| {
        doc.element(n.input(name).unwrap().nodename.as_deref().unwrap())
            .unwrap()
    };
    let shader = doc.all("open_pbr_surface").next().unwrap();
    let mix = driver(shader, "base_metalness");
    let power = driver(mix, "fg");
    assert_eq!(power.category, "power");
    assert_eq!(power.input("in2").unwrap().value.as_deref(), Some("2.2"));
    let extract = driver(power, "in1");
    assert_eq!(extract.category, "extract");
    assert_eq!(extract.input("index").unwrap().value.as_deref(), Some("3"));
    assert_eq!(driver(extract, "in").ty, "color4");
    assert!(
        doc.all("image")
            .all(|i| i.input("file").unwrap().colorspace.as_deref() == Some("raw"))
    );
}

#[test]
fn fresh_graph_export_combines_linear_rgb_with_an_independent_srgb_alpha() {
    let scene = import_bytes(&packed(&picture(), "Alpha"), "packed-profile").scene;
    let (as_graph, _) = bake::graph_model(&scene, Path::new(""));
    let bytes = exported_maps(&as_graph, false);
    let back = import_bytes(&bytes, "profile-rebuilt").scene;
    let (doc, _) = lwo3_source_materialx(&back, "Red").unwrap();
    // A rebuilt image may split into separate nodes for each background.
    // Check both interpretations of the shared numbered clip.
    assert!(doc.all("convert").any(|i| i.ty == "color3"));
    assert!(doc.all("image").any(|i| i.ty == "color4"));
    assert_alpha_power(&doc);
}

#[test]
fn other_alpha_exponents_and_components_stay_editable_as_materialx_graphs() {
    let scene = import_bytes(&packed(&picture(), "Alpha"), "alpha-edits").scene;
    let (doc, notes) = lwo3_source_materialx(&scene, "Red").unwrap();
    assert!(
        notes
            .iter()
            .any(|note| note.contains("sRGB alpha") && note.contains("2.2"))
    );
    let power = doc
        .all("power")
        .find(|n| n.input("in2").unwrap().value.as_deref() == Some("2.2"))
        .unwrap();
    let extract = power.input("in1").unwrap().nodename.as_ref().unwrap();
    for (name, input, value) in [(&power.name, "in2", "1.8"), (extract, "index", "2")] {
        let mut edited = doc.clone();
        let node = edited
            .elements
            .iter_mut()
            .find(|n| n.name == *name)
            .unwrap();
        node.inputs
            .iter_mut()
            .find(|p| p.name == input)
            .unwrap()
            .value = Some(value.into());
        let (preset, notes) =
            materialx::import::preset(&edited, None, Path::new(""), &|_| Some((2, 2))).unwrap();
        assert!(notes.iter().any(|note| note.contains("power")), "{notes:?}");
        let graphs = &preset.scene.shader_tree.node_graphs.graphs;
        assert_eq!(graphs.len(), 1);
        assert_eq!(
            graphs[0].materialx.as_ref().unwrap().text,
            materialx::write::material(&edited, "Red")
        );
    }
}

#[test]
fn source_picture_round_trip_preserves_uv_channels_and_opacity_on_new_material() {
    let folder = scratch("mx-picture");
    fs::create_dir(folder.join("Images")).unwrap();
    let image = folder.join(FILE);
    let mut encoder = png::Encoder::new(fs::File::create_new(&image).unwrap(), 1, 1);
    encoder.set_color(png::ColorType::Rgba);
    encoder
        .write_header()
        .unwrap()
        .write_image_data(&[64, 128, 192, 255])
        .unwrap();
    let object = folder.join("input.lwo");
    fs::write(&object, packed(&picture(), "Blue")).unwrap();
    let mut source = import(&object).unwrap().scene;
    check_packed(&mut source);
    let before = crate::persistence::encode(&source).unwrap();
    let (doc, notes) = lwo3_source_materialx(&source, "Red").unwrap();
    assert!(notes.iter().any(|s| s.contains("original LWO")));
    assert_eq!(doc.all("image").count(), 1);
    assert_eq!(doc.all("extract").count(), 5);
    let xml = materialx::write::material(&doc, "Red");
    assert!(xml.contains("RGB &amp; masks.png"));
    let path = folder.join("test.mtlx");
    fs::write(&path, &xml).unwrap();
    assert_eq!(before, crate::persistence::encode(&source).unwrap());
    let (preset, _) =
        materialx::material_preset(&path, None, &|p| crate::node_graph::picture_size(p).ok())
            .unwrap();
    let mut scene = Scene::default();
    scene.new_mesh_named(Some("Body".into())).unwrap();
    scene.items[0].mesh = item(&source, "Body").mesh.clone();
    crate::preset::add_material_group(&mut scene, &preset.scene, "Red").unwrap();
    assert_eq!(scene.images.len(), 1);
    assert_eq!(Path::new(&scene.images[0].path), image);
    check_packed(&mut scene);
    let out = exported_maps(&scene, false);
    let mut back = import_bytes(&out, "mx-to-lwo").scene;
    check_packed(&mut back);
    assert_eq!(Path::new(&back.images[0].path), image);
    // The stored graph path must translate even when no picture is
    // registered in Scene::images and the editable layer preset is absent.
    let (graph, _) = bake::graph_model(&source, &folder);
    assert!(graph.images.is_empty());
    let before = crate::persistence::encode(&graph).unwrap();
    let mut back = import_bytes(&exported_maps(&graph, false), "graph-to-lwo").scene;
    check_packed(&mut back);
    assert_eq!(Path::new(&back.images[0].path), image);
    assert_eq!(before, crate::persistence::encode(&graph).unwrap());
}

#[test]
fn a_separate_mask_or_connected_opacity_does_not_become_picture_alpha() {
    let source = import_bytes(&packed(&picture(), "Blue"), "coverage").scene;
    let (doc, _) = lwo3_source_materialx(&source, "Red").unwrap();
    let coverage = doc.all("multiply").next().unwrap();
    let alpha = coverage.input("in1").unwrap().nodename.clone().unwrap();
    for change in ["mask", "opacity", "channel"] {
        let mut edited = doc.clone();
        let mut mask = doc.all("image").next().unwrap().clone();
        mask.name = "SeparateMask".into();
        mask.inputs
            .iter_mut()
            .find(|p| p.name == "file")
            .unwrap()
            .value = Some("another.png".into());
        for node in &mut edited.elements {
            match change {
                "mask" if node.name == alpha => {
                    node.inputs
                        .iter_mut()
                        .find(|p| p.name == "in")
                        .unwrap()
                        .nodename = Some(mask.name.clone());
                }
                "opacity" if node.name == coverage.name => {
                    let input = node.inputs.iter_mut().find(|p| p.name == "in2").unwrap();
                    input.nodename = Some(alpha.clone());
                    input.value = None;
                }
                "channel" if node.name == alpha => {
                    node.inputs
                        .iter_mut()
                        .find(|p| p.name == "index")
                        .unwrap()
                        .value = Some("1".into());
                }
                _ => {}
            }
        }
        if change == "mask" {
            edited.elements.push(mask);
        }
        let (preset, notes) =
            materialx::import::preset(&edited, None, Path::new(""), &|_| Some((2, 2))).unwrap();
        let graphs = &preset.scene.shader_tree.node_graphs.graphs;
        assert_eq!(graphs.len(), 1, "{change}: {notes:?}");
        assert_eq!(
            graphs[0].materialx.as_ref().unwrap().text,
            materialx::write::material(&edited, "Red")
        );
    }
}

#[test]
fn editing_a_full_reset_alpha_backdrop_preserves_the_picture_and_all_original_links() {
    let folder = tempfile::tempdir().unwrap();
    let path = relative_source(folder.path(), 96).with_file_name("constant.lwo");
    let mut pic = picture();
    pic.settings.opacity = 1.;
    pic.settings.tiling = [Tiling::Reset, Tiling::Edge];
    let original = packed(&pic, "Alpha");
    fs::write(&path, &original).unwrap();
    let saved = crate::persistence::encode(&import(&path).unwrap().scene).unwrap();
    let mut scene = crate::persistence::decode(&saved).unwrap();
    edit_material(&mut scene, |m| m.metallic = 0.0625);
    let name = folder.path().join("edit-alpha.lwo");
    let before = crate::persistence::encode(&scene).unwrap();
    let report = export(&name, &scene, ExportFormat::Lwo3).unwrap();
    assert!(
        report
            .notes
            .iter()
            .any(|n| n.contains("preserved original"))
    );
    assert_eq!(before, crate::persistence::encode(&scene).unwrap());
    let mut graph = original[original.windows(4).position(|w| w == b"NODS").unwrap()..].to_vec();
    let before = param("Metallic", &[0.7]).0;
    let pos = graph
        .windows(before.len())
        .position(|w| w == before)
        .unwrap();
    graph[pos..pos + before.len()].copy_from_slice(&param("Metallic", &[0.0625]).0);
    assert!(
        fs::read(&name)
            .unwrap()
            .windows(graph.len())
            .any(|w| w == graph)
    );
    let mut back = import(&name).unwrap().scene;
    edit_material(&mut back, |m| {
        assert_eq!(m.diffuse_color, pic.settings.background);
        assert_eq!(m.roughness, pic.settings.background[1]);
        assert_eq!(m.metallic, 0.0625);
    });
    assert_eq!(fs::read(path).unwrap(), original);
}

#[test]
fn clearing_reset_defaults_uses_black_only_where_a_layer_can_represent_it() {
    for opacity in [0.375, 1.] {
        let mut pic = picture();
        pic.settings.opacity = opacity;
        pic.settings.tiling = [Tiling::Reset, Tiling::Edge];
        let source = import_bytes(&packed(&pic, "Luma"), "implicit-default").scene;
        let (mut doc, _) = lwo3_source_materialx(&source, "Red").unwrap();
        for image in doc.elements.iter_mut().filter(|n| n.category == "image") {
            image.inputs.retain(|p| p.name != "default");
        }
        let (preset, notes) =
            materialx::import::preset(&doc, None, Path::new(""), &|_| Some((1, 1))).unwrap();
        let graphs = &preset.scene.shader_tree.node_graphs.graphs;
        if opacity == 1. {
            assert!(graphs.is_empty(), "{notes:?}");
            // A preset has no material tag until it is installed.
            let material = preset
                .scene
                .shader_tree
                .nodes
                .iter()
                .find_map(|node| match &node.kind {
                    NodeKind::Material(m) => Some(m),
                    _ => None,
                })
                .unwrap();
            // Green uses the explicit mix backdrop even without a
            // separate image default. Luma still uses its own default.
            assert_eq!(material.roughness, 0.25);
            assert_eq!(material.metallic, 0.);
        } else {
            assert_eq!(graphs.len(), 1, "{notes:?}");
            assert_eq!(
                graphs[0].materialx.as_ref().unwrap().text,
                materialx::write::material(&doc, "Red")
            );
        }
    }
}

#[test]
fn reset_overrides_require_one_representable_scalar_background() {
    let mut pic = picture();
    pic.settings.tiling = [Tiling::Reset; 2];
    let original = packed(&pic, "Luma");
    let folder = tempfile::tempdir().unwrap();
    let path = relative_source(folder.path(), 96).with_file_name("reset.lwo");
    fs::write(&path, &original).unwrap();
    let source = import(&path).unwrap().scene;
    let before = crate::persistence::encode(&source).unwrap();
    let reopened = crate::persistence::decode(&before).unwrap();
    let (doc, report) = lwo3_source_materialx(&reopened, "Red").unwrap();
    assert!(report.iter().any(|n| n.contains("Reset")));
    let xml = materialx::write::material(&doc, "Red");
    let doc = materialx::doc::parse(&xml).unwrap();
    let (layers, notes) =
        materialx::import::preset(&doc, None, Path::new(""), &|_| Some((2, 2))).unwrap();
    assert!(
        layers.scene.shader_tree.node_graphs.graphs.is_empty(),
        "{notes:?}"
    );
    let (graph, _) = bake::graph_model(&reopened, Path::new(""));
    let mut rebuilt = import_bytes(&exported_maps(&graph, false), "reset-luma").scene;
    let luminance = 0.125 * 0.2126 + 0.25 * 0.7152 + 0.5 * 0.0722;
    edit_material(&mut rebuilt, |m| {
        assert!((m.metallic - luminance).abs() < 1e-6);
        assert_eq!(m.roughness, 0.25);
    });
    let image = doc
        .all("image")
        .find(|i| i.ty == "color3" && i.input("default").is_some())
        .unwrap();
    for edit in ["outside", "connected", "placement"] {
        let mut changed = doc.clone();
        let target = changed
            .elements
            .iter_mut()
            .find(|n| n.name == image.name)
            .unwrap();
        match edit {
            "outside" => {
                target
                    .inputs
                    .iter_mut()
                    .find(|p| p.name == "default")
                    .unwrap()
                    .value = Some("0, 1, 0".into())
            }
            "connected" => {
                let p = target
                    .inputs
                    .iter_mut()
                    .find(|p| p.name == "default")
                    .unwrap();
                p.value = None;
                p.nodename = Some(doc.all("convert").next().unwrap().name.clone());
            }
            _ => target.inputs.push(materialx::doc::Port {
                name: "filtertype".into(),
                ty: "string".into(),
                value: Some("closest".into()),
                ..Default::default()
            }),
        }
        let (preset, notes) =
            materialx::import::preset(&changed, None, Path::new(""), &|_| Some((2, 2))).unwrap();
        let graphs = &preset.scene.shader_tree.node_graphs.graphs;
        assert_eq!(graphs.len(), 1, "{edit}: {notes:?}");
        assert_eq!(
            graphs[0].materialx.as_ref().unwrap().text,
            materialx::write::material(&changed, "Red")
        );
        let image = changed.element(&image.name).unwrap();
        let sample = materialx::import::named_uv_sample(&changed, image);
        if edit == "outside" {
            assert_eq!(sample.unwrap().unwrap().outside, [0., 1., 0., 0.]);
        } else {
            assert!(sample.is_err());
        }
    }
    let graph = &original[original.windows(4).position(|w| w == b"NODS").unwrap()..];
    let sibling = check_destination(
        &reopened,
        &folder.path().join("sibling.lwo"),
        &folder.path().join(FILE),
    );
    assert!(sibling.windows(graph.len()).any(|w| w == graph));
    assert_eq!(before, crate::persistence::encode(&reopened).unwrap());
}

#[test]
fn archive_uses_original_reference_and_separate_alpha_interpretation() {
    let mut pic = picture();
    pic.path = "Images\\RGB & masks.png".into();
    let mut scene = import_bytes(&packed(&pic, "Alpha"), "mx-alpha").scene;
    scene.images[0].path = "unrelated-relink.png".into();
    let (doc, _) = lwo3_source_materialx(&scene, "Red").unwrap();
    let doc = materialx::doc::parse(&materialx::write::material(&doc, "Red")).unwrap();
    assert_eq!(doc.all("image").count(), 1);
    for img in doc.all("image") {
        let file = img.input("file").unwrap();
        assert_eq!(file.value.as_deref(), Some(FILE));
    }
    assert_alpha_power(&doc);
    let (_, back) = materialx::import::surface(&doc, None, Path::new("")).unwrap();
    let (_, src) = back
        .images
        .iter()
        .find(|(p, _)| *p == crate::openpbr::Param::BaseMetalness)
        .unwrap();
    let materialx::import::Src::Layers { under, layers } = src else {
        panic!("missing alpha layer")
    };
    assert_eq!(layers[0].0.channel, Some(3));
    assert_eq!(layers[0].0.colorspace.as_deref(), Some("srgb_texture"));
    assert_eq!(under.as_deref(), Some(&[0.][..]));
}

#[test]
fn packed_relief_becomes_one_bump_over_the_tangent_normal_and_survives_the_graph() {
    let source = maps_scene();
    let (doc, notes) = lwo3_source_materialx(&source, "Red").unwrap();
    assert!(notes.iter().any(|s| s.contains("Bump approximated")));
    let doc = materialx::doc::parse(&materialx::write::material(&doc, "Red")).unwrap();
    let normal = doc.all("normalmap").next().unwrap();
    let bump = doc.all("bump").next().unwrap();
    assert_eq!(
        bump.input("normal").unwrap().nodename.as_ref(),
        Some(&normal.name)
    );
    assert_eq!(doc.all("luminance").count(), 1);
    let (preset, _) = materialx::graph::preset(&doc, None, Path::new("")).unwrap();
    let scene =
        crate::persistence::decode(&crate::persistence::encode(&preset.scene).unwrap()).unwrap();
    assert!(
        scene
            .shader_tree
            .nodes
            .iter()
            .any(|n| matches!(n.kind, NodeKind::NodeMaterial(_)))
    );
    let (layers, notes) =
        materialx::import::preset(&doc, None, Path::new(""), &|_| Some((2, 2))).unwrap();
    assert!(notes.iter().any(|n| n.contains("Bump layer")), "{notes:?}");
    assert!(layers.scene.shader_tree.node_graphs.graphs.is_empty());
    let (as_graph, _) = bake::graph_model(&source, Path::new(""));
    let mut back = import_bytes(&exported_maps(&as_graph, false), "relief-back").scene;
    for effect in [Effect::Normal, Effect::Bump] {
        assert_eq!(
            uv_strength::locator(&mut back, effect).uv_map.as_deref(),
            Some("UVMap")
        );
    }
    edit_material(&mut back, |m| {
        assert_eq!(
            m.bump_amplitude,
            crate::shader_tree::MaterialChannels::default().bump_amplitude
        );
        assert_eq!(m.displacement_distance, 0.);
    });
    let mut unusual = doc.clone();
    let luma = unusual
        .elements
        .iter_mut()
        .find(|n| n.category == "luminance")
        .unwrap();
    luma.inputs
        .iter_mut()
        .find(|p| p.name == "lumacoeffs")
        .unwrap()
        .value = Some("1, 0, 0".into());
    let (whole, _) =
        materialx::import::preset(&unusual, None, Path::new(""), &|_| Some((2, 2))).unwrap();
    assert_eq!(whole.scene.shader_tree.node_graphs.graphs.len(), 1);
}

#[test]
fn literal_tile_tokens_and_zero_repeats_refuse_without_changing_the_archive() {
    let mut tile = picture();
    tile.path = "tile.<UDIM>.png".into();
    let mut zero = picture();
    zero.settings.repeat[1] = 0.;
    for pic in [tile, zero] {
        let scene = import_bytes(&packed(&pic, "Blue"), "mx-refuse").scene;
        let before = crate::persistence::encode(&scene).unwrap();
        assert!(lwo3_source_materialx(&scene, "Red").is_err());
        assert_eq!(before, crate::persistence::encode(&scene).unwrap());
    }
}
