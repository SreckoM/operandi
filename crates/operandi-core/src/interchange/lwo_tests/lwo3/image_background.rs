//! Layout 2025.0.5 Image Color uses IBGC at full opacity. Keep the
//! material Color distinct and compare the actual exported node bytes.
use super::materialx_images::{FILE, packed, picture};
use super::*;
use crate::interchange::lwo_write::image::Still;
use crate::texture_locator::Tiling;

const STORED: [f64; 3] = [0.25, 0.5, 0.75];
const EDIT: [f64; 3] = [0.375, 0.625, 0.875];

fn reset() -> Still {
    let mut pic = picture();
    pic.settings.opacity = 1.;
    pic.settings.tiling = [Tiling::Reset, Tiling::Edge];
    pic
}

fn load(folder: &Path, bytes: &[u8]) -> Scene {
    let file = folder.join(FILE);
    fs::create_dir(file.parent().unwrap()).unwrap();
    image::save_buffer(file, &[32, 255, 78, 0], 1, 1, image::ColorType::Rgba8).unwrap();
    let path = folder.join("source.lwo");
    fs::write(&path, bytes).unwrap();
    import(&path).unwrap().scene
}

fn sibling(scene: &Scene, path: &Path) -> Vec<u8> {
    let saved = crate::persistence::encode(scene).unwrap();
    let reopened = crate::persistence::decode(&saved).unwrap();
    let report = export(path, &reopened, ExportFormat::Lwo3).unwrap();
    assert!(
        report
            .notes
            .iter()
            .any(|n| n.contains("preserved original")),
        "{:?}",
        report.notes
    );
    assert_eq!(saved, crate::persistence::encode(&reopened).unwrap());
    fs::read(path).unwrap()
}

fn nods(bytes: &[u8]) -> &[u8] {
    let pos = bytes.windows(4).position(|w| w == b"NODS").unwrap();
    let size = u32::from_be_bytes(bytes[pos - 4..pos].try_into().unwrap()) as usize;
    &bytes[pos..pos + size]
}

fn source_bg(scene: &Scene) -> String {
    let (doc, _) = lwo3_source_materialx(scene, "Red").unwrap();
    let shader = doc.all("open_pbr_surface").next().unwrap();
    let name = shader
        .input("base_color")
        .unwrap()
        .nodename
        .as_ref()
        .unwrap();
    let bg = doc.element(name).unwrap().input("bg").unwrap();
    bg.value.clone().unwrap()
}

fn single(pic: &Still) -> Vec<u8> {
    object(&network("paint", true, Some(B(pic.encode()))))
}

#[test]
fn packed_profiles_without_an_alpha_wire_survive_every_address_mode() {
    use crate::interchange::lwo_write::image::color::Space;
    use crate::shader_tree::ImageAlpha;
    for address in [Tiling::Edge, Tiling::Repeat, Tiling::Mirror, Tiling::Reset] {
        for profile in [None, Some(Space::Linear), Some(Space::Srgb)] {
            let folder = tempfile::tempdir().unwrap();
            let mut pic = reset();
            pic.settings.tiling = [address, Tiling::Edge];
            pic.color.alpha = profile;
            let original = packed(&pic, "Red");
            let source = load(folder.path(), &original);
            let copy = sibling(&source, &folder.path().join("again.lwo"));
            assert_eq!(nods(&original), nods(&copy));
            let (graph, _) = bake::graph_model(&source, folder.path());
            let out = exported_maps(&graph, false);
            assert_eq!(out.windows(4).filter(|w| *w == b"IBGC").count(), 1);
            let mut fresh = import_bytes(&out, "profiles").scene;
            edit_material(&mut fresh, |m| {
                assert_eq!(m.diffuse_color, pic.settings.background);
                assert_eq!(m.roughness, 0.25);
                assert_eq!(m.metallic, 0.125);
            });
            for fx in [Effect::Roughness, Effect::Metallic] {
                let texture = fresh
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
                        (t.effect == fx).then_some(settings)
                    })
                    .unwrap();
                assert_eq!(
                    texture.alpha,
                    if profile == Some(Space::Srgb) {
                        ImageAlpha::PackedSrgb
                    } else {
                        ImageAlpha::PackedLinear
                    }
                );
                assert_eq!(
                    uv_strength::locator(&mut fresh, fx).tiling,
                    pic.settings.tiling
                );
            }
        }
    }
}

#[test]
fn edited_alpha_math_and_foreign_masks_remain_graphs() {
    use crate::materialx;
    let scene = import_bytes(&packed(&reset(), "Alpha"), "mask").scene;
    let (doc, _) = lwo3_source_materialx(&scene, "Red").unwrap();
    let branch = doc.all("ifgreater").next().unwrap();
    let alpha = branch.input("value1").unwrap().nodename.as_deref().unwrap();
    let alpha = doc.element(alpha).unwrap();
    let other = doc
        .all("image")
        .find(|img| img.input("default").is_some())
        .unwrap();
    for (name, port, value) in [
        (&branch.name, "value2", Some("0.04")),
        (&alpha.name, "index", Some("1")),
        (&alpha.name, "in", None),
    ] {
        let mut edited = doc.clone();
        let node = edited
            .elements
            .iter_mut()
            .find(|n| n.name == *name)
            .unwrap();
        let input = node.inputs.iter_mut().find(|p| p.name == port).unwrap();
        if let Some(value) = value {
            input.value = Some(value.into());
        } else {
            input.nodename = Some(other.name.clone());
        }
        let (preset, _) =
            materialx::import::preset(&edited, None, Path::new(""), &|_| Some((2, 1))).unwrap();
        let graphs = &preset.scene.shader_tree.node_graphs.graphs;
        assert_eq!(graphs.len(), 1);
        assert_eq!(
            graphs[0].materialx.as_ref().unwrap().text,
            materialx::write::material(&edited, "Red")
        );
    }
}

#[test]
fn old_unclipped_packed_layers_preserve_hidden_backgrounds_without_a_spurious_edit() {
    for version in [
        None,
        Some("utilities-v1"),
        Some("floating-colour-v1"),
        Some("image-background-v1"),
    ] {
        let folder = tempfile::tempdir().unwrap();
        let mut pic = reset();
        pic.settings.tiling = [Tiling::Edge; 2];
        let original = packed(&pic, "Blue");
        let mut scene = load(folder.path(), &original);
        set_marker(&mut scene, version);
        for n in &mut scene.shader_tree.nodes {
            if let NodeKind::Texture(t) = &mut n.kind
                && matches!(t.effect, Effect::Metallic | Effect::Roughness)
                && let TextureSource::ImageMap { settings, .. } = &mut t.source
            {
                settings.alpha = crate::shader_tree::ImageAlpha::Ignore;
            }
        }
        edit_material(&mut scene, |m| {
            if version != Some("image-background-v1") {
                m.diffuse_color = STORED;
            }
            m.roughness = 0.2;
            m.metallic = 0.7;
        });
        let copy = sibling(&scene, &folder.path().join("again.lwo"));
        assert_eq!(nods(&original), nods(&copy));
        edit_material(&mut scene, |m| m.diffuse_color = EDIT);
        let out = sibling(&scene, &folder.path().join("changed.lwo"));
        assert!(has_link(&out, "Roughness", "tex", "Green"));
        assert!(has_link(&out, "Metallic", "tex", "Blue"));
        let data = pic.encode();
        assert!(out.windows(data.len()).any(|w| w == data));
    }
}

#[test]
fn older_faded_layers_have_no_packed_coverage_until_reimported() {
    use crate::shader_tree::ImageAlpha;
    let folder = tempfile::tempdir().unwrap();
    let original = packed(&picture(), "Alpha");
    let mut scene = load(folder.path(), &original);
    for n in &mut scene.shader_tree.nodes {
        if let NodeKind::Texture(t) = &mut n.kind
            && t.effect == Effect::Roughness
            && let TextureSource::ImageMap { settings, .. } = &mut t.source
        {
            assert_eq!(settings.alpha, ImageAlpha::PackedSrgb);
            settings.alpha = ImageAlpha::Ignore;
        }
    }
    set_marker(&mut scene, None);
    let copy = sibling(&scene, &folder.path().join("old.lwo"));
    assert_eq!(nods(&copy), nods(&original));
    *uv_strength::opacity(&mut scene, Effect::Roughness) = 0.5;
    let path = folder.path().join("less-faded.lwo");
    let out = sibling(&scene, &path);
    assert!(has_link(&out, "Color", "tex", "Color"));
    assert!(has_link(&out, "Metallic", "tex", "Alpha"));
    let mut back = import(&path).unwrap().scene;
    assert_eq!(*uv_strength::opacity(&mut back, Effect::Roughness), 0.5);
}

#[test]
fn disconnecting_a_packed_channel_protects_an_explicit_replacement() {
    for edit in [None, Some(0.9375)] {
        let folder = tempfile::tempdir().unwrap();
        let pic = reset();
        let original = packed(&pic, "Red");
        let mut scene = load(folder.path(), &original);
        change_maps(&mut scene, "off");
        if let Some(value) = edit {
            edit_material(&mut scene, |m| m.metallic = value);
        }
        let path = folder.path().join("disconnect.lwo");
        let out = sibling(&scene, &path);
        assert!(has_link(&out, "Roughness", "tex", "Green"));
        assert!(!has_link(&out, "Metallic", "tex", "Red"));
        let mut back = import(&path).unwrap().scene;
        edit_material(&mut back, |m| {
            assert_eq!(m.roughness, pic.settings.background[1]);
            assert_eq!(m.metallic, edit.unwrap_or(0.7));
        });
    }
}

#[test]
fn a_background_edit_changes_only_ibgc_even_when_set_to_the_stored_material_color() {
    for value in [STORED, EDIT, [0.; 3], [0.12, 0.23, 0.34]] {
        let folder = tempfile::tempdir().unwrap();
        let mut pic = reset();
        let original = single(&pic);
        let mut scene = load(folder.path(), &original);
        let out = sibling(&scene, &folder.path().join("unchanged.lwo"));
        assert_eq!(nods(&out), nods(&original));
        edit_material(&mut scene, |m| {
            assert_eq!(m.diffuse_color, pic.settings.background);
            m.diffuse_color = value;
        });
        let path = folder.path().join("edited.lwo");
        let out = sibling(&scene, &path);
        pic.settings.background = value;
        assert_eq!(nods(&out), nods(&single(&pic)));
        let mut back = import(&path).unwrap().scene;
        edit_material(&mut back, |m| {
            assert_eq!(m.diffuse_color, value.map(|v| f64::from(v as f32)))
        });
        assert_eq!(source_bg(&scene), "0.125, 0.25, 0.5");
        assert_eq!(
            fs::read(folder.path().join("source.lwo")).unwrap(),
            original
        );
    }
}

#[test]
fn changing_a_shared_color_background_leaves_the_other_consumers_on_the_original_image() {
    let folder = tempfile::tempdir().unwrap();
    let mut pic = reset();
    let mut scene = load(folder.path(), &packed(&pic, "Alpha"));
    edit_material(&mut scene, |m| m.diffuse_color = EDIT);
    let path = folder.path().join("edited.lwo");
    let out = sibling(&scene, &path);
    for (input, output) in [("Roughness", "Green"), ("Metallic", "Alpha")] {
        assert!(has_link(&out, input, "tex", output));
    }
    assert!(has_link(&out, "Color", "Image (1)", "Color"));
    for bg in [pic.settings.background, EDIT] {
        pic.settings.background = bg;
        let data = pic.encode();
        assert!(out.windows(data.len()).any(|w| w == data));
    }
    let material_color = param("Color", &STORED).0;
    assert!(
        out.windows(material_color.len())
            .any(|w| w == material_color)
    );
    let mut back = import(&path).unwrap().scene;
    edit_material(&mut back, |m| {
        assert_eq!(m.diffuse_color, EDIT);
        assert_eq!(m.roughness, 0.25);
        assert_eq!(m.metallic, 0.7);
    });
    let copy = sibling(&back, &folder.path().join("again.lwo"));
    assert_eq!(nods(&copy), nods(&out));
}

#[test]
fn new_graph_and_layer_exports_keep_the_actual_ibgc_record() {
    for bg in [[0.; 3], [0.125, 0.25, 0.5], EDIT] {
        let mut pic = reset();
        pic.settings.background = bg;
        let mut scene = import_bytes(&single(&pic), "color-source").scene;
        let (graph, _) = bake::graph_model(&scene, Path::new(""));
        for node in &mut scene.shader_tree.nodes {
            node.extras.edit_tags(|tags| tags.clear());
        }
        for source in [&scene, &graph] {
            let saved = crate::persistence::encode(source).unwrap();
            let reopened = crate::persistence::decode(&saved).unwrap();
            let bytes = exported_maps(&reopened, false);
            assert_eq!(bytes.windows(4).filter(|w| *w == b"IBGC").count(), 1);
            let start = bytes.windows(4).position(|w| w == b"IBGC").unwrap();
            let field = &bytes[start..];
            let pos = field.windows(4).position(|w| w == b"VPVL").unwrap() + 12;
            let expected = bg.map(|v| (v as f32).to_be_bytes());
            assert_eq!(&field[pos..pos + 12], expected.as_flattened());
            assert_eq!(saved, crate::persistence::encode(&reopened).unwrap());
        }
    }
}

#[test]
fn a_full_reset_rgb_channel_uses_its_image_component_without_changing_other_sockets() {
    for (output, value, index) in [
        ("Red", 0.125, Some(0)),
        ("Blue", 0.5, Some(2)),
        ("Luma", 0.125 * 0.2126 + 0.25 * 0.7152 + 0.5 * 0.0722, None),
    ] {
        let folder = tempfile::tempdir().unwrap();
        let mut pic = reset();
        let original = packed(&pic, output);
        let mut scene = load(folder.path(), &original);
        let copy = sibling(&scene, &folder.path().join("same.lwo"));
        assert_eq!(nods(&original), nods(&copy));
        edit_material(&mut scene, |m| {
            assert_eq!(m.roughness, 0.25);
            assert!((m.metallic - value).abs() < 1e-8);
            m.metallic = 0.625;
        });
        let path = folder.path().join("edit.lwo");
        let out = sibling(&scene, &path);
        assert!(has_link(&out, "Color", "tex", "Color"));
        assert!(has_link(&out, "Roughness", "tex", "Green"));
        assert!(has_link(&out, "Metallic", "Image (1)", output));
        if let Some(i) = index {
            pic.settings.background[i] = 0.625;
        } else {
            pic.settings.background = [0.625; 3];
        }
        let data = pic.encode();
        assert!(out.windows(data.len()).any(|w| w == data));
        let mut back = import(&path).unwrap().scene;
        edit_material(&mut back, |m| {
            assert_eq!(m.diffuse_color, reset().settings.background);
            assert_eq!(m.roughness, 0.25);
            assert!((m.metallic - 0.625).abs() < 1e-8);
        });
    }
}

#[test]
fn old_packed_reset_and_new_shared_graph_keep_the_active_image() {
    let folder = tempfile::tempdir().unwrap();
    let pic = reset();
    let original = packed(&pic, "Alpha");
    let mut scene = load(folder.path(), &original);
    set_marker(&mut scene, None);
    for node in &mut scene.shader_tree.nodes {
        if let NodeKind::Texture(layer) = &mut node.kind
            && layer.effect == Effect::Roughness
            && let TextureSource::ImageMap { settings, .. } = &mut layer.source
        {
            settings.alpha = crate::shader_tree::ImageAlpha::Ignore;
        }
    }
    edit_material(&mut scene, |m| {
        m.diffuse_color = STORED;
        m.roughness = 0.2;
    });
    let copy = sibling(&scene, &folder.path().join("unchanged.lwo"));
    assert_eq!(nods(&original), nods(&copy));
    let (graph, _) = bake::graph_model(&scene, folder.path());
    let out = exported_maps(&graph, false);
    assert_eq!(out.windows(4).filter(|w| *w == b"IBGC").count(), 1);
    let mut back = import_bytes(&out, "packed-reset-graph").scene;
    edit_material(&mut back, |m| {
        assert_eq!(m.diffuse_color, pic.settings.background);
        assert_eq!(m.roughness, 0.25);
        assert!((m.metallic - 0.7).abs() < 1e-12);
    });
    edit_material(&mut scene, |m| m.roughness = 0.9375);
    let path = folder.path().join("green-only.lwo");
    let out = sibling(&scene, &path);
    assert!(has_link(&out, "Color", "tex", "Color"));
    assert!(has_link(&out, "Metallic", "tex", "Alpha"));
    assert!(has_link(&out, "Roughness", "Image (1)", "Green"));
    let mut back = import(&path).unwrap().scene;
    edit_material(&mut back, |m| {
        assert_eq!(m.roughness, 0.9375);
        assert_eq!(m.diffuse_color, pic.settings.background);
    });
}

fn set_marker(scene: &mut Scene, marker: Option<&str>) {
    for node in &mut scene.shader_tree.nodes {
        node.extras.edit_tags(|tags| {
            tags.retain(|tag| tag.kind != lwo::lwo3::PREVIEW_TAG);
            if let Some(marker) = marker
                && tags.iter().any(|tag| tag.kind.starts_with("LWO3.SURF.v1."))
            {
                crate::item_extras::set_tag(tags, lwo::lwo3::PREVIEW_TAG, marker).unwrap();
            }
        });
    }
}

#[test]
fn old_preview_preserves_background_through_independent_edits_and_relocation() {
    for marker in [None, Some("utilities-v1"), Some("floating-colour-v1")] {
        let folder = tempfile::tempdir().unwrap();
        let pic = reset();
        let original = single(&pic);
        let mut scene = load(folder.path(), &original);
        set_marker(&mut scene, marker);
        edit_material(&mut scene, |m| m.diffuse_color = STORED);
        for edited in [false, true] {
            if edited {
                edit_material(&mut scene, |m| m.metallic = 0.8125);
            }
            let path = folder.path().join(format!("same-{edited}.lwo"));
            let copy = sibling(&scene, &path);
            let mut expected = nods(&original).to_vec();
            if edited {
                let before = param("Metallic", &[0.7]).0;
                let pos = expected
                    .windows(before.len())
                    .position(|w| w == before)
                    .unwrap();
                expected[pos..pos + before.len()].copy_from_slice(&param("Metallic", &[0.8125]).0);
            }
            assert_eq!(nods(&copy), expected);
            let moved = tempfile::tempdir().unwrap();
            let path = moved.path().join("copy.lwo");
            sibling(&scene, &path);
            let mut back = import(&path).unwrap().scene;
            edit_material(&mut back, |m| {
                assert_eq!(m.diffuse_color, pic.settings.background);
                assert_eq!(m.metallic, if edited { 0.8125 } else { 0.7 });
            });
            assert_eq!(source_bg(&scene), "0.125, 0.25, 0.5");
        }
        edit_material(&mut scene, |m| m.diffuse_color = EDIT);
        let path = folder.path().join("color.lwo");
        sibling(&scene, &path);
        let mut back = import(&path).unwrap().scene;
        edit_material(&mut back, |m| assert_eq!(m.diffuse_color, EDIT));
    }
}

#[test]
fn geometry_receive_keeps_an_old_preview_and_materials_receive_upgrades_it() {
    let folder = tempfile::tempdir().unwrap();
    let pic = reset();
    let bytes = single(&pic);
    let mut scene = load(folder.path(), &bytes);
    let path = folder.path().join("source.lwo");
    let ids = [item(&scene, "Body").id];
    set_marker(&mut scene, None);
    edit_material(&mut scene, |m| m.diffuse_color = STORED);
    let before = lw_receive::fingerprint(&scene, &ids).unwrap();
    lw_receive::apply(&mut scene, &ids, &path, &["geometry".into()], &bytes).unwrap();
    assert_eq!(before, lw_receive::fingerprint(&scene, &ids).unwrap());
    lw_receive::apply(&mut scene, &ids, &path, &["materials".into()], &bytes).unwrap();
    let after = lw_receive::fingerprint(&scene, &ids).unwrap();
    assert_ne!(before, after);
    edit_material(&mut scene, |m| {
        assert_eq!(m.diffuse_color, pic.settings.background);
        m.diffuse_color = STORED;
    });
    let mut desired = pic;
    desired.settings.background = STORED;
    let copy = sibling(&scene, &folder.path().join("changed.lwo"));
    assert_eq!(nods(&copy), nods(&single(&desired)));
}

#[test]
fn unsupported_background_version_does_not_authorize_archive_reuse() {
    let folder = tempfile::tempdir().unwrap();
    let mut scene = load(folder.path(), &single(&reset()));
    set_marker(&mut scene, Some("image-background-v999"));
    let saved = crate::persistence::encode(&scene).unwrap();
    assert!(lwo3_source_materialx(&scene, "Red").is_err());
    let out = exported_maps(&scene, false);
    let mut back = import_bytes(&out, "fallback").scene;
    edit_material(&mut back, |m| {
        assert_eq!(m.diffuse_color, reset().settings.background)
    });
    assert_eq!(saved, crate::persistence::encode(&scene).unwrap());
}

#[test]
fn clamped_preview_keeps_the_original_background_bytes() {
    for opacity in [1., 0.375] {
        let folder = tempfile::tempdir().unwrap();
        let mut pic = reset();
        pic.settings.background = [-0.25, 0.5, 1.25];
        pic.settings.opacity = opacity;
        let original = single(&pic);
        let mut scene = load(folder.path(), &original);
        edit_material(&mut scene, |m| assert_eq!(m.diffuse_color, [0., 0.5, 1.]));
        let out = sibling(&scene, &folder.path().join("clamped.lwo"));
        assert_eq!(nods(&out), nods(&original));
        assert_eq!(source_bg(&scene), "-0.25, 0.5, 1.25");
    }
}

#[test]
fn animated_or_non_finite_ibgc_is_never_reused() {
    for animated in [false, true] {
        let mut bytes = single(&reset());
        let start = bytes.windows(4).position(|w| w == b"IBGC").unwrap();
        let pos = start
            + bytes[start..]
                .windows(4)
                .position(|w| w == b"VPVL")
                .unwrap()
            + 12;
        if animated {
            bytes[pos + 13] = 1;
        } else {
            bytes[pos + 4..pos + 8].copy_from_slice(&f32::INFINITY.to_be_bytes());
        }
        let scene = import_bytes(&bytes, "bad-background").scene;
        assert!(scene.images.is_empty());
        let (doc, _) = lwo3_source_materialx(&scene, "Red").unwrap();
        assert_eq!(doc.all("image").count(), 0);
        let fresh = exported_maps(&scene, false);
        assert!(!fresh.windows(4).any(|w| w == b"IBGC"));
    }
}

#[test]
fn linked_color_background_has_one_undoable_revision_after_reopen() {
    use crate::{Command, Editor};
    for legacy in [false, true] {
        let folder = tempfile::tempdir().unwrap();
        let mut scene = load(folder.path(), &single(&reset()));
        if legacy {
            set_marker(&mut scene, None);
            edit_material(&mut scene, |m| m.diffuse_color = STORED);
        }
        scene.select_item(Some(item(&scene, "Body").id));
        let mut editor = Editor {
            scene,
            ..Default::default()
        };
        let path = folder.path().join("linked.lwo");
        editor
            .lwo_link("create", &path, None, "materials", false)
            .unwrap();
        let bytes = fs::read(&path).unwrap();
        assert_eq!(source_bg(&import(&path).unwrap().scene), "0.125, 0.25, 0.5");
        let send = |e: &mut Editor| {
            e.lwo_link("send", Path::new(""), None, "materials", false)
                .unwrap()
        };
        let saved = crate::persistence::encode(&editor.scene).unwrap();
        editor.scene = crate::persistence::decode(&saved).unwrap();
        let n = editor.history.undo.len();
        assert!(send(&mut editor).contains("No changes"));
        assert_eq!(editor.history.undo.len(), n);
        assert_eq!(saved, crate::persistence::encode(&editor.scene).unwrap());
        edit_material(&mut editor.scene, |m| m.diffuse_color = EDIT);
        let before = editor.scene.clone();
        assert!(send(&mut editor).contains("Sent materials"));
        assert_eq!(editor.history.undo.len(), n + 1);
        let after = editor.scene.clone();
        assert!(send(&mut editor).contains("No changes"));
        assert_eq!(editor.scene, after);
        editor.dispatch(Command::Undo).unwrap();
        assert_eq!(editor.scene, before);
        editor.dispatch(Command::Redo).unwrap();
        assert_eq!(editor.scene, after);
        let revision = fs::read_dir(folder.path())
            .unwrap()
            .map(|p| p.unwrap().path())
            .find(|p| {
                p.file_name()
                    .unwrap()
                    .to_string_lossy()
                    .starts_with("linked-op-")
            })
            .unwrap();
        assert_eq!(
            source_bg(&import(&revision).unwrap().scene),
            "0.375, 0.625, 0.875"
        );
        assert_eq!(fs::read(path).unwrap(), bytes);
    }
}
