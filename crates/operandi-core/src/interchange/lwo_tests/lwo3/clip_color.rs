//! Explicit 2025 RGB and alpha overrides are present both in the object
//! clip table and in each image node referencing the file.
use super::*;
use crate::interchange::lwo_write::image::{
    Still,
    color::{Color, Space},
};

fn gamma(scene: &Scene) -> f64 {
    scene
        .shader_tree
        .nodes
        .iter()
        .find_map(|node| {
            if let NodeKind::Texture(layer) = &node.kind
                && let TextureSource::ImageMap { settings, .. } = &layer.source
            {
                return Some(settings.gamma);
            }
            None
        })
        .expect("image layer")
}

#[test]
fn explicit_linear_and_srgb_survive_native_reopen() {
    for (rgb, alpha, value) in [
        (Space::Linear, Space::Srgb, 2.2),
        (Space::Srgb, Space::Linear, 1.),
    ] {
        let pic = Still {
            normal: false,
            settings: Default::default(),
            path: "swatch.png".into(),
            uv: "UVMap".into(),
            color: Color {
                rgb: Some(rgb),
                alpha: Some(alpha),
            },
        };
        let scene = import_bytes(
            &object(&network("paint", true, Some(B(pic.encode())))),
            "explicit",
        )
        .scene;
        let native =
            crate::persistence::decode(&crate::persistence::encode(&scene).unwrap()).unwrap();
        assert_eq!(gamma(&native), value);
        let bytes = exported_maps(&native, true);
        for id in [b"CLRS", b"CLRA"] {
            assert_eq!(bytes.windows(4).filter(|w| *w == id).count(), 2);
        }
        assert_eq!(gamma(&import_bytes(&bytes, "again").scene), value);
    }
}

#[test]
fn old_floating_colour_previews_do_not_look_like_intentional_gamma_resets() {
    let folder = tempfile::tempdir().unwrap();
    let mut pic = materialx_images::picture();
    pic.path = "preview.exr".into();
    pic.color.rgb = Some(Space::Srgb);
    image::ImageBuffer::from_pixel(1, 1, image::Rgba([0.5f32; 4]))
        .save(folder.path().join(&pic.path))
        .unwrap();
    let original = object(&network("paint", true, Some(B(pic.encode()))));
    let path = folder.path().join("original.lwo");
    fs::write(&path, &original).unwrap();
    let mut old = import(&path).unwrap().scene;
    assert_eq!(gamma(&old), 1. / 2.2);
    // Reproduce the old preview. The file always requested sRGB, but
    // the old layer importer left floating-point colour uncorrected.
    for node in &mut old.shader_tree.nodes {
        node.extras
            .edit_tags(|tags| tags.retain(|t| t.kind != lwo::lwo3::PREVIEW_TAG));
        if let NodeKind::Texture(t) = &mut node.kind
            && let TextureSource::ImageMap { settings, .. } = &mut t.source
        {
            settings.gamma = 1.;
        }
    }
    for marker in [false, true] {
        let mut old = old.clone();
        if marker {
            for node in &mut old.shader_tree.nodes {
                node.extras.edit_tags(|tags| {
                    if tags.iter().any(|t| t.kind.starts_with("LWO3.SURF.v1.")) {
                        crate::item_extras::set_tag(tags, lwo::lwo3::PREVIEW_TAG, "utilities-v1")
                            .unwrap();
                    }
                });
            }
        }
        for edited in [false, true] {
            if edited {
                edit_material(&mut old, |m| m.metallic = 0.8125);
            }
            let saved = crate::persistence::encode(&old).unwrap();
            let reopened = crate::persistence::decode(&saved).unwrap();
            let out = folder.path().join(format!("copy-{marker}-{edited}.lwo"));
            let report = export(&out, &reopened, ExportFormat::Lwo3).unwrap();
            assert!(
                report
                    .notes
                    .iter()
                    .any(|s| s.contains("preserved original")),
                "{:?}",
                report.notes
            );
            let mut expected =
                original[original.windows(4).position(|w| w == b"NODS").unwrap()..].to_vec();
            if edited {
                let before = param("Metallic", &[0.7]).0;
                let pos = expected
                    .windows(before.len())
                    .position(|w| w == before)
                    .unwrap();
                expected[pos..pos + before.len()].copy_from_slice(&param("Metallic", &[0.8125]).0);
            }
            let data = fs::read(&out).unwrap();
            assert!(
                data.windows(expected.len()).any(|w| w == expected),
                "{marker} {edited}"
            );
            assert_eq!(gamma(&import(&out).unwrap().scene), 1. / 2.2);
            let moved = tempfile::tempdir().unwrap();
            let copy = moved.path().join("moved.lwo");
            export(&copy, &reopened, ExportFormat::Lwo3).unwrap();
            let moved = import(&copy).unwrap().scene;
            assert_eq!(
                Path::new(&moved.images[0].path),
                folder.path().join(&pic.path)
            );
            assert_eq!(gamma(&moved), 1. / 2.2);
            assert_eq!(saved, crate::persistence::encode(&reopened).unwrap());
        }
    }
    assert_eq!(original, fs::read(path).unwrap());
}

#[test]
fn resetting_colour_gamma_keeps_unused_nodes_and_a_shared_alpha_profile() {
    let encoded = |pic: &Still, shared| {
        if shared {
            materialx_images::packed(pic, "Alpha")
        } else {
            object(&network("paint", true, Some(B(pic.encode()))))
        }
    };
    let mut mismatches = Vec::new();
    for (ext, old, wanted) in [
        ("png", Space::Linear, Space::Srgb),
        ("exr", Space::Srgb, Space::Linear),
    ] {
        for shared in [false, true] {
            let folder = tempfile::tempdir().unwrap();
            let mut pic = materialx_images::picture();
            pic.path = format!("colour.{ext}");
            pic.color.rgb = Some(old);
            let path = folder.path().join(&pic.path);
            if ext == "exr" {
                image::ImageBuffer::from_pixel(1, 1, image::Rgba([0.5f32; 4]))
                    .save(path)
                    .unwrap();
            } else {
                image::save_buffer(path, &[128; 4], 1, 1, image::ColorType::Rgba8).unwrap();
            }
            let original = encoded(&pic, shared);
            let source = folder.path().join("original.lwo");
            fs::write(&source, &original).unwrap();
            let mut scene = import(&source).unwrap().scene;
            for node in &mut scene.shader_tree.nodes {
                if let NodeKind::Texture(t) = &mut node.kind
                    && let TextureSource::ImageMap { settings, .. } = &mut t.source
                {
                    match t.effect {
                        Effect::DiffuseColor => settings.gamma = 1.,
                        Effect::Roughness => {
                            settings.gamma = if wanted == Space::Srgb { 1. / 2.2 } else { 1. }
                        }
                        _ => {}
                    }
                }
            }
            let saved = crate::persistence::encode(&scene).unwrap();
            let scene = crate::persistence::decode(&saved).unwrap();
            let output = folder.path().join("sibling.lwo");
            let report = export(&output, &scene, ExportFormat::Lwo3).unwrap();
            pic.color.rgb = Some(wanted);
            let expected = encoded(&pic, shared);
            let graph = &expected[expected.windows(4).position(|w| w == b"NODS").unwrap()..];
            let bytes = fs::read(&output).unwrap();
            if !bytes.windows(graph.len()).any(|w| w == graph) {
                mismatches.push(format!("{ext} shared {shared}: {:?}", report.notes));
            }
            assert_eq!(saved, crate::persistence::encode(&scene).unwrap());
            assert_eq!(fs::read(source).unwrap(), original);
        }
    }
    assert!(mismatches.is_empty(), "{}", mismatches.join("\n"));
}

#[test]
fn unrelated_gamma_edits_do_not_turn_into_colour_space_overrides() {
    for (ext, gamma) in [("png", 1. / 2.2), ("exr", 2.2), ("hdr", 1.8)] {
        let pic = Still {
            normal: false,
            settings: Default::default(),
            path: format!("edit.{ext}"),
            uv: "UVMap".into(),
            color: Default::default(),
        };
        let mut scene = import_bytes(
            &object(&network("paint", true, Some(B(pic.encode())))),
            "gamma",
        )
        .scene;
        let mut edited = false;
        for n in &mut scene.shader_tree.nodes {
            if let NodeKind::Texture(t) = &mut n.kind
                && let TextureSource::ImageMap { settings, .. } = &mut t.source
            {
                settings.gamma = gamma;
                edited = true;
            }
        }
        assert!(edited);
        let path = scratch("gamma-unsupported").join("copy.lwo");
        let report = export(&path, &scene, ExportFormat::Lwo3).unwrap();
        assert!(
            report.notes.iter().any(|n| n.contains("unsupported Color")),
            "{ext} {gamma}: {:?}",
            report.notes
        );
        let data = fs::read(path).unwrap();
        assert!(!data.windows(4).any(|w| w == b"CLRS"));
    }
}

#[test]
fn numbered_clip_can_override_the_inline_rgb() {
    let scene = import_bytes(
        &object(&network("paint", true, Some(B(image_data())))),
        "defaults",
    )
    .scene;
    let mut bytes = exported_maps(&scene, true);
    let settings = B::default().chunk(b"CLRS", B::default().u32(0)).0;
    let start = bytes.windows(4).position(|w| w == b"CLIP").unwrap();
    let count = u32::from_be_bytes(bytes[start - 4..start].try_into().unwrap());
    let end = start + count as usize;
    for pos in [4, start - 4] {
        let n = u32::from_be_bytes(bytes[pos..pos + 4].try_into().unwrap());
        bytes[pos..pos + 4].copy_from_slice(&(n + settings.len() as u32).to_be_bytes());
    }
    bytes.splice(end..end, settings);
    let scene = import_bytes(&bytes, "override").scene;
    assert_eq!(gamma(&scene), 2.2);
    let native = crate::persistence::decode(&crate::persistence::encode(&scene).unwrap()).unwrap();
    let (doc, _) = lwo3_source_materialx(&native, "Red").unwrap();
    let file = doc.all("image").next().unwrap().input("file").unwrap();
    assert_eq!(file.colorspace.as_deref(), Some("raw"));
    let synced = exported_maps(&native, true);
    assert_eq!(synced.windows(4).filter(|w| *w == b"CLRS").count(), 2);
    assert_eq!(gamma(&import_bytes(&synced, "synced").scene), 2.2);
}

fn numbered(profiles: &[&[([u8; 4], u32)]]) -> Vec<u8> {
    let mut raw = object(&network("paint", true, Some(B(image_data()))));
    for (index, settings) in profiles.iter().enumerate() {
        let name = B::default().chunk(b"    ", B::default().s("tile.png"));
        let mut clip = B::default()
            .chunk(b"    ", B::default().u32(index as u32 + 1))
            .bytes(&name.form(b"STIL"));
        for (id, value) in *settings {
            clip = clip.chunk(id, B::default().u32(*value));
        }
        raw.extend(clip.form(b"CLIP"));
    }
    let length = raw.len() as u32 - 8;
    raw[4..8].copy_from_slice(&length.to_be_bytes());
    raw
}

#[test]
fn invalid_numbered_overrides_name_the_picture_and_do_not_displace_the_inline_profile() {
    for fields in [
        vec![(*b"CLRS", 8)],
        vec![(*b"CLRS", 0), (*b"CLRS", 1)],
        vec![(*b"CLRS", 0), (*b"CLRA", 1), (*b"CLRA", 0)],
    ] {
        let bytes = numbered(&[&fields]);
        let import = import_bytes(&bytes, "invalid-profile");
        assert!(
            import
                .notes
                .iter()
                .any(|s| s.contains("ignored") && s.contains("tile.png")),
            "{fields:?}: {:?}",
            import.notes
        );
        assert_eq!(gamma(&import.scene), 1.);
        let saved = crate::persistence::encode(&import.scene).unwrap();
        let reopened = crate::persistence::decode(&saved).unwrap();
        let (doc, _) = lwo3_source_materialx(&reopened, "Red").unwrap();
        let file = doc.all("image").next().unwrap().input("file").unwrap();
        assert_eq!(file.colorspace.as_deref(), Some("srgb_texture"));
        assert_eq!(file.value.as_deref(), Some("tile.png"));
        assert_eq!(saved, crate::persistence::encode(&reopened).unwrap());
    }
}

#[test]
fn competing_numbered_profiles_report_the_first_valid_choice_only_on_conflict() {
    let first = [(*b"CLRS", 0), (*b"CLRA", 1)];
    for second in [
        first,
        [(*b"CLRS", 1), (*b"CLRA", 1)],
        [(*b"CLRS", 0), (*b"CLRA", 0)],
    ] {
        let import = import_bytes(&numbered(&[&first, &second]), "multiple-profiles");
        assert_eq!(
            import
                .notes
                .iter()
                .any(|s| s.contains("first valid") && s.contains("tile.png")),
            first != second,
            "{:?}",
            import.notes
        );
        let scene = crate::persistence::decode(&crate::persistence::encode(&import.scene).unwrap())
            .unwrap();
        assert_eq!(gamma(&scene), 2.2);
        let bytes = exported_maps(&scene, true);
        for id in [b"CLIP", b"CLRS", b"CLRA"] {
            assert_eq!(bytes.windows(4).filter(|w| *w == id).count(), 2);
        }
        assert_eq!(gamma(&import_bytes(&bytes, "profiles-back").scene), 2.2);
    }
}
