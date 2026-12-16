//! Generated LWO3 surface -> editable tree -> numerical PNG samples.
use super::materialx_images::{FILE, UV, packed, picture};
use super::*;
use crate::interchange::lw_link::command::Invocation;
use crate::interchange::lw_material::{Bake, Channel, Stage, bake, bake_tile};

fn quad(scene: &mut Scene) -> u64 {
    let id = item(scene, "Body").id;
    let mesh = &mut scene.item_mut(id).unwrap().mesh;
    let mut face = mesh.faces[0].clone();
    face.vertices = vec![0, 1, 2, 3];
    let mut geo = Mesh {
        vertices: vec![DVec3::ZERO, DVec3::X, DVec3::X + DVec3::Y, DVec3::Y],
        faces: vec![face].into(),
        ..Default::default()
    };
    geo.uv_maps.insert(
        UV.into(),
        vec![vec![
            Some(DVec2::ZERO),
            Some(DVec2::X),
            Some(DVec2::ONE),
            Some(DVec2::Y),
        ]],
    );
    *mesh = geo.into();
    id
}

fn model() -> (Scene, u64) {
    let mut scene = import_bytes(&object(&utility::fixture("ok")), "bake").scene;
    let id = quad(&mut scene);
    (scene, id)
}

#[test]
fn command_distinguishes_source_and_edited_outputs_without_editing_the_document() {
    let (mut scene, id) = model();
    scene.select_item(Some(id));
    edit_material(&mut scene, |m| m.roughness = 0.75);
    let mut editor = crate::Editor {
        scene,
        ..Default::default()
    };
    let before = crate::persistence::encode(&editor.scene).unwrap();
    let folder = tempfile::tempdir().unwrap();
    let source = folder.path().join("Red Original.mtlx");
    let output = folder.path().join("Red Edited.png");
    let args = vec![
        "action:sourceMaterialX".into(),
        "material:Red".into(),
        format!("file:{}", source.display()),
    ];
    let cmd = Invocation::bind(&args).unwrap();
    assert!(
        cmd.execute(&mut editor, &mut |_| true)
            .unwrap()
            .contains("archived")
    );
    let xml = fs::read_to_string(&source).unwrap();
    let doc = crate::materialx::doc::parse(&xml).unwrap();
    let (_, surface) = crate::materialx::import::surface(&doc, None, folder.path()).unwrap();
    assert_eq!(
        surface
            .values
            .get(crate::openpbr::Param::SpecularRoughness)
            .float(),
        0.25
    );
    assert!(cmd.execute(&mut editor, &mut |_| true).is_err());
    assert_eq!(xml, fs::read_to_string(&source).unwrap());
    let mut args = vec![
        "action:bake".into(),
        format!("file:{}", output.display()),
        "material:Red".into(),
        format!("uvMap:{UV}"),
        "channel:1".into(),
        "width:4".into(),
        "height:3".into(),
    ];
    let cmd = Invocation::bind(&args).unwrap();
    assert!(
        cmd.execute(&mut editor, &mut |s| s != Stage::Publish)
            .is_err()
    );
    assert!(!output.exists());
    assert!(
        cmd.execute(&mut editor, &mut |_| true)
            .unwrap()
            .contains("12 covered")
    );
    let image = image::open(&output).unwrap().into_luma16();
    assert!(image.pixels().all(|p| p[0] == 49151));
    args.push("replace:true".into());
    assert!(
        Invocation::bind(&args)
            .unwrap()
            .execute(&mut editor, &mut |_| true)
            .is_err()
    );
    assert_eq!(before, crate::persistence::encode(&editor.scene).unwrap());
}

#[test]
fn queued_bake_owns_its_scene_and_cannot_replace_a_late_file() {
    let (mut scene, id) = model();
    scene.select_item(Some(id));
    let mut editor = crate::Editor {
        scene,
        ..Default::default()
    };
    let folder = tempfile::tempdir().unwrap();
    let output = folder.path().join("snapshot.png");
    let mut args = vec![
        "action:bake".into(),
        format!("file:{}", output.display()),
        "material:Red".into(),
        format!("uvMap:{UV}"),
        "channel:roughness".into(),
        "width:3".into(),
        "height:2".into(),
    ];
    assert!(
        Invocation::bind(&args)
            .unwrap()
            .background(&editor)
            .unwrap()
            .is_none()
    );
    args.push("background:true".into());
    let command = Invocation::bind(&args).unwrap();
    let pending = || command.background(&editor).unwrap().unwrap();
    let (one, two, three) = (pending(), pending(), pending());
    editor.scene = Scene::default();
    assert!(
        one.run(&mut |s| s != Stage::Publish)
            .unwrap_err()
            .contains("cancelled")
    );
    assert!(!output.exists());
    let result = std::thread::spawn(move || two.run(&mut |_| true))
        .join()
        .unwrap()
        .unwrap();
    assert!(result.contains("6 covered"));
    let image = image::open(&output).unwrap().into_luma16();
    assert!(image.pixels().all(|p| p[0] == 16384));
    assert!(three.run(&mut |_| true).unwrap_err().contains("exists"));
    assert!(editor.scene.items.is_empty());
}

pub(super) fn graph_model(source: &Scene, folder: &Path) -> (Scene, u64) {
    let (doc, _) = lwo3_source_materialx(source, "Red").unwrap();
    let (preset, _) = crate::materialx::graph::preset(&doc, None, folder).unwrap();
    model_with(source, &preset)
}

fn model_with(source: &Scene, preset: &crate::preset::Preset) -> (Scene, u64) {
    let mut scene = Scene::default();
    scene.new_mesh_named(Some("Body".into())).unwrap();
    scene.items[0].mesh = item(source, "Body").mesh.clone();
    crate::preset::add_material_group(&mut scene, &preset.scene, "Red").unwrap();
    let id = quad(&mut scene);
    (scene, id)
}

#[test]
fn materialx_graph_uses_shared_arithmetic_and_reports_missing_nodes() {
    let folder = tempfile::tempdir().unwrap();
    let (mut scene, id) = graph_model(&model().0, folder.path());
    let path = folder.path().join("graph.png");
    let job = job(id, &path);
    let report = bake(&scene, &job, &mut |_| true).unwrap();
    assert_eq!(report.covered, 16);
    let pic = image::open(&path).unwrap().into_luma16();
    assert!(pic.pixels().all(|p| p[0] == 16384));
    let second = folder.path().join("missing.png");
    scene.shader_tree.node_graphs.graphs.clear();
    assert!(
        bake(
            &scene,
            &Bake {
                output: &second,
                ..job
            },
            &mut |_| true
        )
        .is_err()
    );
    assert!(!second.exists());
}

fn job(id: u64, path: &Path) -> Bake<'_> {
    Bake {
        item: id,
        material: "Red",
        uv_map: UV,
        channel: Channel::Roughness,
        size: [4, 4],
        padding: 0,
        image_root: None,
        output: path,
    }
}

#[test]
fn edited_tree_bakes_to_srgb_or_linear_data_and_preserves_the_source() {
    let (mut scene, id) = model();
    let folder = tempfile::tempdir().unwrap();
    edit_material(&mut scene, |m| m.roughness = 0.625);
    let before = crate::persistence::encode(&scene).unwrap();
    for (channel, v) in [
        (Channel::Roughness, 0.625),
        (Channel::Metallic, 0.5),
        (Channel::Opacity, 1.),
    ] {
        let path = folder.path().join(format!("{channel:?}.png"));
        let mut options = job(id, &path);
        options.channel = channel;
        let report = bake(&scene, &options, &mut |_| true).unwrap();
        assert_eq!(report.covered, 16);
        assert_eq!(report.clipped, 0);
        assert_eq!(report.images, 0);
        let pic = image::open(&path).unwrap().into_luma16();
        assert!(pic.pixels().all(|p| p[0] == (v * 65535_f64).round() as u16));
    }
    let path = folder.path().join("base.png");
    let mut options = job(id, &path);
    options.channel = Channel::BaseColor;
    bake(&scene, &options, &mut |_| true).unwrap();
    let pic = image::open(&path).unwrap().into_rgb16();
    let expected = [0.34375, 0.4375, 0.625]
        .map(|v| (crate::colour_math::linear_to_srgb(v) * 65535.).round() as u16);
    assert!(pic.pixels().all(|p| p.0 == expected));
    assert_eq!(before, crate::persistence::encode(&scene).unwrap());
}

#[test]
fn cancel_at_each_checkpoint_and_raced_destination_leave_no_partial_files() {
    let (scene, id) = model();
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("map.png");
    let mut options = job(id, &file);
    options.padding = 1;
    let before = crate::persistence::encode(&scene).unwrap();
    for at in [
        Stage::Prepare,
        Stage::Sample,
        Stage::Pad,
        Stage::Encode,
        Stage::Publish,
    ] {
        let mut rows = 0;
        let err = bake(&scene, &options, &mut |stage| {
            rows += usize::from(stage == Stage::Sample);
            stage != at || at == Stage::Sample && rows < 3
        })
        .unwrap_err();
        assert!(err.contains("cancelled"));
        assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 0);
    }
    // The first check precedes the pass. Stop inside the operation,
    // including after the encoder has already accepted a row of pixels.
    for at in [Stage::Pad, Stage::Encode] {
        let mut count = 0;
        let error = bake(&scene, &options, &mut |stage| {
            count += usize::from(stage == at);
            if stage == Stage::Encode && at == stage && count == 3 {
                assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 1);
                assert!(!file.exists());
            }
            count < 3
        })
        .unwrap_err();
        assert_eq!(count, 3);
        assert!(error.contains("cancelled"));
        assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 0);
    }
    let err = bake(&scene, &options, &mut |stage| {
        if stage == Stage::Publish {
            fs::write(&file, b"winner").unwrap();
        }
        true
    })
    .unwrap_err();
    assert!(err.contains("publish"));
    assert!(bake(&scene, &options, &mut |_| true).is_err());
    assert_eq!(fs::read(&file).unwrap(), b"winner");
    assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 1);
    assert_eq!(before, crate::persistence::encode(&scene).unwrap());
}

#[test]
fn packed_green_layer_samples_the_correct_rows_only_with_explicit_inputs() {
    let folder = tempfile::tempdir().unwrap();
    let source = folder.path().join("source.lwo");
    let image = folder.path().join(FILE);
    fs::create_dir(image.parent().unwrap()).unwrap();
    let greens = [20u8, 80, 160, 240];
    let rgba: Vec<u8> = greens.into_iter().flat_map(|v| [2, v, 1, 32]).collect();
    image::save_buffer(&image, &rgba, 2, 2, image::ColorType::Rgba8).unwrap();
    let original = fs::read(&image).unwrap();
    let mut pic = picture();
    pic.settings.repeat = [1., 1.];
    fs::write(&source, packed(&pic, "Blue")).unwrap();
    let mut scene = import(&source).unwrap().scene;
    let id = quad(&mut scene);
    let file = folder.path().join("roughness.png");
    let mut options = job(id, &file);
    options.size = [2, 2];
    assert!(bake(&scene, &options, &mut |_| true).is_err());
    let elsewhere = tempfile::tempdir().unwrap();
    options.image_root = Some(elsewhere.path());
    assert!(bake(&scene, &options, &mut |_| true).is_err());
    assert!(!file.exists());
    options.image_root = Some(folder.path());
    let result = bake(&scene, &options, &mut |_| true).unwrap();
    assert_eq!(result.images, 1);
    let texels = image::open(&file).unwrap().into_luma16();
    for (texel, green) in texels.pixels().zip(greens) {
        let amount = crate::colour_math::srgb_to_linear(32. / 255.) * 0.375;
        let expected = 0.25 * (1. - amount) + f64::from(green) / 255. * amount;
        assert!((f64::from(texel[0]) / 65535. - expected).abs() < 1e-5);
    }
    assert_eq!(fs::read(&image).unwrap(), original);
    let (graph, mesh) = graph_model(&scene, folder.path());
    let file = folder.path().join("graph.png");
    let result = bake(
        &graph,
        &Bake {
            output: &file,
            item: mesh,
            ..options
        },
        &mut |_| true,
    )
    .unwrap();
    assert_eq!(result.images, 1);
    assert!(result.notes.iter().any(|n| n.contains("wrap mode")));
    assert_eq!(image::open(&file).unwrap().into_luma16(), texels);
}

#[test]
fn named_graph_bake_uses_the_right_map_and_both_address_modes() {
    let folder = tempfile::tempdir().unwrap();
    let image = folder.path().join(FILE);
    fs::create_dir(image.parent().unwrap()).unwrap();
    let greens = [10, 50, 120, 244];
    let rgb: Vec<u8> = greens.into_iter().flat_map(|g| [0, g, 0]).collect();
    image::save_buffer(&image, &rgb, 2, 2, image::ColorType::Rgb8).unwrap();
    let mut pic = picture();
    pic.settings.repeat = [2., 2.];
    pic.settings.opacity = 1.;
    let source = folder.path().join("source.lwo");
    fs::write(&source, packed(&pic, "Blue")).unwrap();
    let mut scene = import(&source).unwrap().scene;
    let id = quad(&mut scene);
    let (mut graph, mesh) = graph_model(&scene, folder.path());
    for (tag, model, item) in [("graph", &mut graph, mesh), ("layers", &mut scene, id)] {
        let geo = &mut model.item_mut(item).unwrap().mesh;
        let other = "Another Map";
        let duplicate = geo.uv_maps[UV].clone();
        geo.uv_maps.insert(other.into(), duplicate);
        let before = crate::persistence::encode(model).unwrap();
        let file = folder.path().join(format!("{tag}.png"));
        let options = Bake {
            image_root: Some(folder.path()),
            ..job(item, &file)
        };
        let wrong = Bake {
            uv_map: other,
            ..options
        };
        let result = bake(model, &wrong, &mut |_| true);
        assert!(
            matches!(&result, Err(e) if e.contains("different UV map")),
            "{tag}: {result:?}"
        );
        assert!(!file.exists());
        let report = bake(model, &options, &mut |_| true).unwrap();
        assert_eq!(report.covered, 16);
        let data = image::open(&file).unwrap().into_luma16();
        // U mirrors. V clamps against the top row throughout the second repeat.
        let expected = [
            10u16, 50, 50, 10, 10, 50, 50, 10, 10, 50, 50, 10, 120, 244, 244, 120,
        ];
        assert_eq!(data.into_raw(), expected.map(|g| g * 257), "{tag}");
        assert_eq!(before, crate::persistence::encode(model).unwrap());
    }
}

#[test]
fn mixed_repeat_clamp_filters_across_only_the_periodic_seam() {
    use crate::texture_locator::Tiling;
    let folder = tempfile::tempdir().unwrap();
    let image = folder.path().join(FILE);
    fs::create_dir(image.parent().unwrap()).unwrap();
    let greens = [0, 200, 40, 120];
    let rgb: Vec<u8> = greens.into_iter().flat_map(|g| [0, g, 0]).collect();
    image::save_buffer(&image, &rgb, 2, 2, image::ColorType::Rgb8).unwrap();
    let mut pic = picture();
    pic.settings.repeat = [1., 1.];
    pic.settings.tiling = [Tiling::Repeat, Tiling::Edge];
    pic.settings.opacity = 1.;
    let source = folder.path().join("seams.lwo");
    fs::write(&source, packed(&pic, "Blue")).unwrap();
    let mut scene = import(&source).unwrap().scene;
    let id = quad(&mut scene);
    let (graph, mesh) = graph_model(&scene, folder.path());
    for (tag, model, item) in [("layers", &scene, id), ("graph", &graph, mesh)] {
        let file = folder.path().join(format!("{tag}.png"));
        let options = Bake {
            image_root: Some(folder.path()),
            ..job(item, &file)
        };
        bake(model, &options, &mut |_| true).unwrap();
        let data = image::open(&file).unwrap().into_luma16().into_raw();
        // Top and bottom rows clamp vertically. The horizontal neighbours
        // wrap, contributing one quarter of the opposite edge at the seam.
        assert_eq!(&data[..4], &[50u16, 50, 150, 150].map(|g| g * 257), "{tag}");
        assert_eq!(
            &data[12..],
            &[60u16, 60, 100, 100].map(|g| g * 257),
            "{tag}"
        );
    }
}

#[test]
fn reset_scalar_and_colour_layers_preserve_the_backdrop_on_either_axis() {
    use crate::colour_math::{linear_to_srgb, srgb_to_linear};
    use crate::materialx;
    use crate::texture_locator::Tiling;
    let mut mismatches = Vec::new();
    for axis in [0, 1] {
        for opacity in [0.375, 1.] {
            let folder = tempfile::tempdir().unwrap();
            let image = folder.path().join(FILE);
            fs::create_dir(image.parent().unwrap()).unwrap();
            let pixel = [23, 179, 92, 117];
            image::save_buffer(&image, &pixel, 1, 1, image::ColorType::Rgba8).unwrap();
            let original = fs::read(&image).unwrap();
            let mut pic = picture();
            pic.settings.tiling = [Tiling::Edge; 2];
            pic.settings.tiling[axis] = Tiling::Reset;
            pic.settings.repeat = [1.; 2];
            pic.settings.repeat[axis] = 2.;
            pic.settings.opacity = opacity;
            // The project default treats RGB as sRGB on colour and raw on data.
            pic.color.rgb = None;
            let source = folder.path().join("packed.lwo");
            let bytes = packed(&pic, "Alpha");
            fs::write(&source, &bytes).unwrap();
            let mut scene = import(&source).unwrap().scene;
            let id = quad(&mut scene);
            let (doc, _) = lwo3_source_materialx(&scene, "Red").unwrap();
            let xml = materialx::write::material(&doc, "Red");
            let doc = materialx::doc::parse(&xml).unwrap();
            let (graph, mesh) = graph_model(&scene, folder.path());
            let (preset, notes) =
                materialx::import::preset(&doc, None, folder.path(), &|_| Some((1, 1))).unwrap();
            assert!(
                preset.scene.shader_tree.node_graphs.graphs.is_empty(),
                "{notes:?}"
            );
            let (layers, item) = model_with(&scene, &preset);
            let mut rebuilt = import_bytes(&exported_maps(&graph, false), "reset-rebuilt").scene;
            let back = quad(&mut rebuilt);
            for (tag, mut model, item) in [
                ("original", scene, id),
                ("graph", graph, mesh),
                ("preset", layers, item),
                ("rebuilt", rebuilt, back),
            ] {
                let geo = &mut model.item_mut(item).unwrap().mesh;
                let coords = geo.uv_maps[UV].clone();
                geo.uv_maps.insert("Another map".into(), coords);
                let saved = crate::persistence::encode(&model).unwrap();
                let reopened = crate::persistence::decode(&saved).unwrap();
                for channel in [Channel::Roughness, Channel::Metallic, Channel::BaseColor] {
                    let file = folder.path().join(format!("{tag}-{channel:?}.png"));
                    let options = Bake {
                        channel,
                        size: [4, 2],
                        image_root: Some(folder.path()),
                        ..job(item, &file)
                    };
                    let report = bake(&reopened, &options, &mut |_| true).unwrap();
                    assert_eq!((report.images, report.covered), (1, 8));
                    let texels = image::open(&file).unwrap().into_rgb16();
                    for (x, y, value) in texels.enumerate_pixels() {
                        let inside = if axis == 0 { x < 2 } else { y == 1 };
                        let k = if inside { opacity } else { 0. };
                        let alpha = f64::from(pixel[3]) / 255.;
                        let expected = match channel {
                            Channel::Roughness => {
                                let bg = pic.settings.background[1];
                                let k = k * srgb_to_linear(alpha);
                                [bg * (1. - k) + f64::from(pixel[1]) / 255. * k; 3]
                            }
                            Channel::Metallic => {
                                let bg = if opacity < 1. { 0. } else { 0.7 };
                                [bg * (1. - k) + alpha.powf(2.2) * k; 3]
                            }
                            Channel::BaseColor => {
                                let bg = pic.settings.background;
                                std::array::from_fn(|i| {
                                    let rgb = srgb_to_linear(f64::from(pixel[i]) / 255.);
                                    linear_to_srgb(bg[i] * (1. - k * alpha) + rgb * k * alpha)
                                })
                            }
                            _ => unreachable!(),
                        };
                        let actual = value.0.map(|v| f64::from(v) / 65535.);
                        if actual
                            .iter()
                            .zip(expected)
                            .any(|(a, b)| (a - b).abs() > 1e-5)
                        {
                            mismatches.push(format!("{axis} {opacity} {tag} {channel:?} ({x},{y}): {actual:?} vs {expected:?}"));
                            break;
                        }
                    }
                }
                assert_eq!(saved, crate::persistence::encode(&reopened).unwrap());
            }
            assert_eq!(fs::read(&image).unwrap(), original);
            assert_eq!(fs::read(&source).unwrap(), bytes);
        }
    }
    assert!(mismatches.is_empty(), "{}", mismatches.join("\n"));
}

#[test]
fn scalar_luma_bakes_named_rgb_without_picture_alpha_or_channel_substitution() {
    let folder = tempfile::tempdir().unwrap();
    let source = folder.path().join("luma.lwo");
    let image = folder.path().join(FILE);
    fs::create_dir(image.parent().unwrap()).unwrap();
    let rgba = [
        255, 0, 0, 0, 0, 255, 0, 64, 0, 0, 255, 128, 255, 255, 255, 255,
    ];
    image::save_buffer(&image, &rgba, 2, 2, image::ColorType::Rgba8).unwrap();
    let mut pic = picture();
    pic.settings.repeat = [1., 1.];
    fs::write(&source, packed(&pic, "Luma")).unwrap();
    let mut scene = import(&source).unwrap().scene;
    let id = quad(&mut scene);
    let (graph, mesh) = graph_model(&scene, folder.path());
    let mut rebuilt = import_bytes(&exported_maps(&graph, false), "luma-rebuilt").scene;
    let back = quad(&mut rebuilt);
    for (tag, model, item) in [
        ("layers", &scene, id),
        ("graph", &graph, mesh),
        ("rebuilt", &rebuilt, back),
    ] {
        let file = folder.path().join(format!("{tag}.png"));
        let mut options = job(item, &file);
        options.channel = Channel::Metallic;
        options.size = [2, 2];
        options.image_root = Some(folder.path());
        let saved = crate::persistence::encode(model).unwrap();
        let result = bake(model, &options, &mut |_| true).unwrap();
        assert_eq!(result.images, 1);
        assert_eq!(result.covered, 4);
        let texels = image::open(&file).unwrap().into_luma16();
        let bg = 0.125 * 0.2126 + 0.25 * 0.7152 + 0.5 * 0.0722;
        for (texel, luma) in texels.pixels().zip([0.2126, 0.7152, 0.0722, 1.]) {
            let expected = bg * 0.625 + luma * 0.375;
            let actual = f64::from(texel[0]) / 65535.;
            assert!(
                (actual - expected).abs() < 1e-5,
                "{tag}: {actual} vs {expected}"
            );
        }
        assert_eq!(saved, crate::persistence::encode(model).unwrap());
    }
}

#[test]
fn floating_still_honours_explicit_srgb_and_keeps_linear_defaults() {
    use crate::colour_math::{linear_to_srgb, srgb_to_linear};
    use crate::interchange::lwo_write::image::color::Space;
    use crate::materialx;
    let mut mismatches = Vec::new();
    for profile in [None, Some(Space::Linear), Some(Space::Srgb)] {
        let folder = tempfile::tempdir().unwrap();
        let file = "float.exr";
        let pixels = [[0.125f32, 0., 0.75, 1.], [0.5, 1., 0.25, 1.]];
        image::ImageBuffer::<image::Rgba<f32>, _>::from_raw(2, 1, pixels.as_flattened().to_vec())
            .unwrap()
            .save(folder.path().join(file))
            .unwrap();
        let mut pic = picture();
        pic.path = file.into();
        pic.settings.repeat = [1.; 2];
        pic.settings.opacity = 1.;
        pic.color.rgb = profile;
        let source = folder.path().join("floating.lwo");
        let bytes = packed(&pic, "Luma");
        fs::write(&source, &bytes).unwrap();
        let mut scene = import(&source).unwrap().scene;
        let id = quad(&mut scene);
        let (doc, notes) = lwo3_source_materialx(&scene, "Red").unwrap();
        assert_eq!(
            notes
                .iter()
                .any(|n| n.contains("sRGB floating-point colour")),
            profile == Some(Space::Srgb)
        );
        let (graph, mesh) = graph_model(&scene, folder.path());
        let (preset, _) =
            materialx::import::preset(&doc, None, folder.path(), &|_| Some((2, 1))).unwrap();
        let (layers, item) = model_with(&scene, &preset);
        let mut rebuilt = import_bytes(&exported_maps(&graph, false), "float-rebuilt").scene;
        let back = quad(&mut rebuilt);
        for (tag, model, item) in [
            ("original", scene, id),
            ("graph", graph, mesh),
            ("preset", layers, item),
            ("rebuilt", rebuilt, back),
        ] {
            let saved = crate::persistence::encode(&model).unwrap();
            let reopened = crate::persistence::decode(&saved).unwrap();
            let file = folder.path().join(format!("{tag}.png"));
            let options = Bake {
                channel: Channel::BaseColor,
                size: [1, 1],
                image_root: Some(folder.path()),
                ..job(item, &file)
            };
            let report = bake(&reopened, &options, &mut |_| true).unwrap();
            assert_eq!(
                report
                    .notes
                    .iter()
                    .any(|n| n.contains("gamma 2.2 after filtering")),
                tag != "graph" && profile == Some(Space::Srgb)
            );
            let rgb = image::open(&file).unwrap().into_rgb16();
            for i in 0..3 {
                let [a, b] = pixels.map(|p| f64::from(p[i]));
                let linear = match (profile, tag) {
                    (Some(Space::Srgb), "graph") => (srgb_to_linear(a) + srgb_to_linear(b)) / 2.,
                    (Some(Space::Srgb), _) => ((a + b) / 2.).powf(2.2),
                    _ => (a + b) / 2.,
                };
                let actual = f64::from(rgb.get_pixel(0, 0)[i]) / 65535.;
                let expected = linear_to_srgb(linear);
                if (actual - expected).abs() > 1e-5 {
                    mismatches.push(format!("{profile:?} {tag} {i}: {actual} vs {expected}"));
                }
            }
            assert_eq!(saved, crate::persistence::encode(&reopened).unwrap());
        }
        assert_eq!(fs::read(source).unwrap(), bytes);
    }
    assert!(mismatches.is_empty(), "{}", mismatches.join("\n"));
}

#[test]
fn srgb_scalar_filtering_compares_layer_gamma_with_the_profiled_graph() {
    use crate::colour_math::srgb_to_linear;
    use crate::interchange::lwo_write::image::color::Space;
    use crate::materialx;
    let folder = tempfile::tempdir().unwrap();
    let image = folder.path().join(FILE);
    fs::create_dir(image.parent().unwrap()).unwrap();
    let pixels = [[34u8, 0, 224, 0], [88, 255, 48, 157]];
    image::save_buffer(&image, pixels.as_flattened(), 2, 1, image::ColorType::Rgba8).unwrap();
    for opacity in [0.375, 1.] {
        let mut pic = picture();
        pic.settings.repeat = [1., 1.];
        pic.settings.opacity = opacity;
        pic.color.rgb = Some(Space::Srgb);
        let source = folder.path().join(format!("{opacity}.lwo"));
        let original = packed(&pic, "Luma");
        fs::write(&source, &original).unwrap();
        let mut scene = import(&source).unwrap().scene;
        let id = quad(&mut scene);
        let (doc, _) = lwo3_source_materialx(&scene, "Red").unwrap();
        let (graph, mesh) = graph_model(&scene, folder.path());
        let (preset, notes) =
            materialx::import::preset(&doc, None, folder.path(), &|_| Some((2, 1))).unwrap();
        assert!(
            preset.scene.shader_tree.node_graphs.graphs.is_empty(),
            "{notes:?}"
        );
        let (layers, item) = model_with(&scene, &preset);
        let mut rebuilt = import_bytes(&exported_maps(&graph, false), "srgb-rebuilt").scene;
        let back = quad(&mut rebuilt);
        for model in [&scene, &rebuilt] {
            let (doc, report) = lwo3_source_materialx(model, "Red").unwrap();
            for label in ["Roughness", "Metallic"] {
                assert!(
                    report
                        .iter()
                        .any(|n| n.contains(label) && n.contains("gamma 2.2 after filtering")),
                    "{report:?}"
                );
            }
            assert!(doc.all("image").all(|image| {
                image.input("file").unwrap().colorspace.as_deref() == Some("srgb_texture")
            }));
        }
        for (tag, model, item) in [
            ("original", scene, id),
            ("graph", graph, mesh),
            ("preset", layers, item),
            ("rebuilt", rebuilt, back),
        ] {
            let saved = crate::persistence::encode(&model).unwrap();
            let reopened = crate::persistence::decode(&saved).unwrap();
            let sample = |i: usize| {
                let [a, b] = pixels.map(|p| f64::from(p[i]) / 255.);
                if tag == "graph" {
                    (srgb_to_linear(a) + srgb_to_linear(b)) / 2.
                } else {
                    ((a + b) / 2.).powf(2.2)
                }
            };
            let luma = |[r, g, b]: [f64; 3]| 0.2126 * r + 0.7152 * g + 0.0722 * b;
            for channel in [Channel::Roughness, Channel::Metallic] {
                let file = folder
                    .path()
                    .join(format!("{tag}-{opacity}-{channel:?}.png"));
                let options = Bake {
                    channel,
                    size: [1, 1],
                    image_root: Some(folder.path()),
                    ..job(item, &file)
                };
                let report = bake(&reopened, &options, &mut |_| true).unwrap();
                let transfer = if tag == "graph" {
                    "sRGB before filtering"
                } else {
                    "gamma 2.2 after filtering"
                };
                assert!(
                    report.notes.iter().any(|n| n.contains(transfer)),
                    "{tag} {channel:?}: {report:?}"
                );
                let actual =
                    f64::from(image::open(&file).unwrap().into_luma16().get_pixel(0, 0)[0])
                        / 65535.;
                let (background, value) = if channel == Channel::Roughness {
                    (0.25, sample(1))
                } else {
                    (
                        luma(pic.settings.background),
                        luma([sample(0), sample(1), sample(2)]),
                    )
                };
                let amount = if channel == Channel::Roughness {
                    opacity * srgb_to_linear(157. / 510.)
                } else {
                    opacity
                };
                let expected = background * (1. - amount) + value * amount;
                assert!(
                    (actual - expected).abs() < 1e-5,
                    "{opacity} {tag} {channel:?}: {actual} vs {expected}"
                );
            }
            assert_eq!(saved, crate::persistence::encode(&reopened).unwrap());
        }
        assert_eq!(fs::read(source).unwrap(), original);
    }
}

#[test]
fn packed_srgb_alpha_uses_the_layer_transfer_once_across_graph_and_rebuilt_lwo3() {
    use crate::interchange::lwo_write::image::color::Space;
    for (profile, power) in [
        (Some(Space::Srgb), 2.2),
        (Some(Space::Linear), 1.),
        (None, 1.),
    ] {
        for opacity in [0.375, 0.5, 1.] {
            let folder = tempfile::tempdir().unwrap();
            let source = folder.path().join("alpha.lwo");
            let image = folder.path().join(FILE);
            fs::create_dir(image.parent().unwrap()).unwrap();
            let pixels = [
                [81u8, 222, 16, 0],
                [54, 230, 99, 10],
                [62, 197, 47, 11],
                [201, 91, 1, 64],
                [88, 255, 48, 157],
                [128, 113, 180, 255],
            ];
            image::save_buffer(&image, pixels.as_flattened(), 3, 2, image::ColorType::Rgba8)
                .unwrap();
            let original = fs::read(&image).unwrap();
            let mut pic = picture();
            pic.settings.repeat = [1., 1.];
            pic.settings.opacity = opacity;
            pic.color.alpha = profile;
            let raw = packed(&pic, "Alpha");
            fs::write(&source, &raw).unwrap();
            let mut scene = import(&source).unwrap().scene;
            let id = quad(&mut scene);
            let (graph, mesh) = graph_model(&scene, folder.path());
            let graph =
                crate::persistence::decode(&crate::persistence::encode(&graph).unwrap()).unwrap();
            let mut rebuilt = import_bytes(&exported_maps(&graph, false), "alpha-rebuilt").scene;
            let back = quad(&mut rebuilt);
            let (doc, _) = lwo3_source_materialx(&scene, "Red").unwrap();
            let (preset, _) =
                crate::materialx::import::preset(&doc, None, folder.path(), &|_| Some((3, 2)))
                    .unwrap();
            assert!(preset.scene.shader_tree.node_graphs.graphs.is_empty());
            let (layers, preset_id) = model_with(&scene, &preset);
            for (tag, model, item) in [
                ("layers", &scene, id),
                ("preset", &layers, preset_id),
                ("graph", &graph, mesh),
                ("rebuilt", &rebuilt, back),
            ] {
                let before = crate::persistence::encode(model).unwrap();
                for channel in [Channel::Roughness, Channel::Metallic] {
                    let file = folder.path().join(format!("{tag}-{channel:?}.png"));
                    let options = Bake {
                        channel,
                        size: [3, 2],
                        image_root: Some(folder.path()),
                        ..job(item, &file)
                    };
                    let result = bake(model, &options, &mut |_| true).unwrap();
                    assert_eq!((result.images, result.covered), (1, 6));
                    let texels = image::open(&file).unwrap().into_luma16();
                    for (texel, [_, green, _, alpha]) in texels.pixels().zip(pixels) {
                        let expected = if channel == Channel::Metallic {
                            (f64::from(alpha) / 255.).powf(power) * opacity
                        } else {
                            let mask = f64::from(alpha) / 255.;
                            let coverage = if profile == Some(Space::Srgb) {
                                crate::colour_math::srgb_to_linear(mask)
                            } else {
                                mask
                            };
                            let amount = opacity * coverage;
                            f64::from(green) / 255. * amount + 0.25 * (1. - amount)
                        };
                        let actual = f64::from(texel[0]) / 65535.;
                        assert!(
                            (actual - expected).abs() < 1e-5,
                            "{tag} {channel:?} {profile:?} {opacity}: {actual} vs {expected}"
                        );
                    }
                }
                assert_eq!(before, crate::persistence::encode(model).unwrap());
            }
            assert_eq!(fs::read(&image).unwrap(), original);
            assert_eq!(fs::read(&source).unwrap(), raw);
        }
    }
}

#[test]
fn rgba_graph_uses_picture_alpha_and_layer_opacity_over_the_same_background() {
    use crate::colour_math::{linear_to_srgb, srgb_to_linear};
    use crate::interchange::lwo_write::image::color::Space;
    for opacity in [0.375, 1.] {
        let folder = tempfile::tempdir().unwrap();
        let image = folder.path().join(FILE);
        fs::create_dir(image.parent().unwrap()).unwrap();
        let pixels = [
            [81u8, 222, 16, 0],
            [201, 91, 1, 64],
            [2, 17, 130, 160],
            [128, 113, 180, 255],
        ];
        image::save_buffer(&image, pixels.as_flattened(), 2, 2, image::ColorType::Rgba8).unwrap();
        let mut pic = picture();
        pic.settings.repeat = [1., 1.];
        pic.settings.opacity = opacity;
        pic.color.rgb = Some(Space::Srgb);
        let source = folder.path().join("rgba.lwo");
        fs::write(&source, packed(&pic, "Alpha")).unwrap();
        let mut scene = import(&source).unwrap().scene;
        let id = quad(&mut scene);
        let (graph, mesh) = graph_model(&scene, folder.path());
        let graph =
            crate::persistence::decode(&crate::persistence::encode(&graph).unwrap()).unwrap();
        let mut rebuilt = import_bytes(&exported_maps(&graph, false), "rgba-rebuilt").scene;
        let back = quad(&mut rebuilt);
        let under = pic.settings.background;
        for (tag, model, item) in [
            ("layers", &scene, id),
            ("graph", &graph, mesh),
            ("rebuilt", &rebuilt, back),
        ] {
            let before = crate::persistence::encode(model).unwrap();
            let file = folder.path().join(format!("{tag}.png"));
            let options = Bake {
                channel: Channel::BaseColor,
                size: [2, 2],
                image_root: Some(folder.path()),
                ..job(item, &file)
            };
            let result = bake(model, &options, &mut |_| true).unwrap();
            assert_eq!((result.images, result.covered), (1, 4));
            let texels = image::open(&file).unwrap().into_rgb16();
            for (texel, pixel) in texels.pixels().zip(pixels) {
                let k = f64::from(pixel[3]) / 255. * opacity;
                for i in 0..3 {
                    let color = srgb_to_linear(f64::from(pixel[i]) / 255.);
                    let expected = linear_to_srgb(under[i] * (1. - k) + color * k);
                    let actual = f64::from(texel[i]) / 65535.;
                    assert!(
                        (actual - expected).abs() < 1e-5,
                        "{tag} {opacity} {pixel:?} {i}: {actual} vs {expected}"
                    );
                }
            }
            assert_eq!(before, crate::persistence::encode(model).unwrap());
        }
    }
}

#[test]
fn artist_reconnected_coverage_stays_raw_on_a_scalar_despite_srgb_rgb() {
    use crate::interchange::lwo_write::image::color::Space;
    use crate::materialx;
    let folder = tempfile::tempdir().unwrap();
    let image = folder.path().join(FILE);
    fs::create_dir(image.parent().unwrap()).unwrap();
    let pixels = [[240u8, 2, 171, 24], [6, 42, 105, 192]];
    image::save_buffer(&image, pixels.as_flattened(), 2, 1, image::ColorType::Rgba8).unwrap();
    for opacity in [0.375, 1.] {
        let mut pic = picture();
        pic.color.rgb = Some(Space::Srgb);
        pic.settings.repeat = [1., 1.];
        pic.settings.opacity = opacity;
        let source = import_bytes(&packed(&pic, "Alpha"), "rewired-alpha").scene;
        let (mut doc, _) = lwo3_source_materialx(&source, "Red").unwrap();
        let coverage = doc
            .all("multiply")
            .next()
            .unwrap()
            .input("in1")
            .unwrap()
            .nodename
            .clone()
            .unwrap();
        // Edit only the separate Alpha wire. The packed Green branch
        // also has a power operation for the high segment of sRGB.
        let power = doc
            .all("power")
            .find(|n| n.input("in2").unwrap().value.as_deref() == Some("2.2"))
            .unwrap()
            .name
            .clone();
        for input in doc.elements.iter_mut().flat_map(|n| &mut n.inputs) {
            if input.nodename.as_ref() == Some(&power) {
                input.nodename = Some(coverage.clone());
            }
        }
        let xml = materialx::write::material(&doc, "Red");
        let doc = materialx::doc::parse(&xml).unwrap();
        let (preset, _) = materialx::graph::preset(&doc, None, folder.path()).unwrap();
        let (graph, mesh) = model_with(&source, &preset);
        let (preset, notes) =
            materialx::import::preset(&doc, None, folder.path(), &|_| Some((2, 1))).unwrap();
        assert!(
            preset.scene.shader_tree.node_graphs.graphs.is_empty(),
            "{notes:?}"
        );
        let (layers, id) = model_with(&source, &preset);
        let mut rebuilt = import_bytes(&exported_maps(&graph, false), "coverage-rebuilt").scene;
        let back = quad(&mut rebuilt);
        for (tag, model, item) in [
            ("graph", &graph, mesh),
            ("layers", &layers, id),
            ("rebuilt", &rebuilt, back),
        ] {
            let file = folder.path().join(format!("{tag}-{opacity}.png"));
            let options = Bake {
                channel: Channel::Metallic,
                size: [1, 1],
                image_root: Some(folder.path()),
                ..job(item, &file)
            };
            let saved = crate::persistence::encode(model).unwrap();
            let reopened = crate::persistence::decode(&saved).unwrap();
            bake(&reopened, &options, &mut |_| true).unwrap();
            let actual =
                f64::from(image::open(&file).unwrap().into_luma16().get_pixel(0, 0)[0]) / 65535.;
            let expected = (24. + 192.) / (2. * 255.) * opacity;
            assert!(
                (actual - expected).abs() < 1e-5,
                "{tag} {opacity}: {actual} vs {expected}"
            );
            assert_eq!(saved, crate::persistence::encode(&reopened).unwrap());
        }
    }
}

fn normal_source(path: &str) -> Vec<u8> {
    normal_picture(path, false, true)
}

fn normal_picture(path: &str, reset: bool, bump: bool) -> Vec<u8> {
    let mut pic = picture();
    pic.path = path.into();
    pic.settings.repeat = [1., 1.];
    if reset {
        pic.settings.repeat[0] = 2.;
        pic.settings.tiling[0] = crate::texture_locator::Tiling::Reset;
    }
    pic.settings.amplitude = 0.5;
    pic.settings.opacity = 1.;
    pic.settings.background = [0.; 3];
    let nodes = node("Surface", "end", B::default())
        .bytes(&node("Input", "src", B::default()).0)
        .bytes(&node("Principled BSDF", "paint", material(true)).0)
        .bytes(&node("Image", "height", B(pic.encode())).0);
    pic.normal = true;
    let nodes = nodes.bytes(&node("NormalMap", "detail", B(pic.encode())).0);
    let mut links = link("end", "Material", "paint", "Material");
    if bump {
        links = links.bytes(&link("paint", "Bump", "height", "Bump").0);
    }
    links = links.bytes(&link("paint", "Normal", "detail", "Normal").0);
    object(&graph_body(true, nodes, links))
}

#[test]
fn reset_tangent_normal_outside_the_tile_is_flat_with_and_without_bump() {
    let folder = tempfile::tempdir().unwrap();
    let image = folder.path().join(FILE);
    fs::create_dir(image.parent().unwrap()).unwrap();
    let rgba = [18u8, 210, 167, 22];
    image::save_buffer(&image, &rgba, 1, 1, image::ColorType::Rgba8).unwrap();
    for bump in [false, true] {
        let source = folder.path().join(format!("normal-{bump}.lwo"));
        fs::write(&source, normal_picture(FILE, true, bump)).unwrap();
        let mut scene = import(&source).unwrap().scene;
        let id = quad(&mut scene);
        let (graph, mesh) = graph_model(&scene, folder.path());
        let mut rebuilt = import_bytes(&exported_maps(&graph, false), "reset-normal-back").scene;
        let back = quad(&mut rebuilt);
        for (tag, model, item) in [
            ("original", scene, id),
            ("graph", graph, mesh),
            ("rebuilt", rebuilt, back),
        ] {
            let saved = crate::persistence::encode(&model).unwrap();
            let reopened = crate::persistence::decode(&saved).unwrap();
            let file = folder.path().join(format!("{tag}-{bump}.png"));
            let options = Bake {
                channel: Channel::NormalMap,
                image_root: Some(folder.path()),
                size: [2, 1],
                ..job(item, &file)
            };
            let report = bake(&reopened, &options, &mut |_| true).unwrap();
            assert_eq!(
                report
                    .notes
                    .iter()
                    .any(|n| n.contains("excludes") && n.contains("bump")),
                bump
            );
            let texels = image::open(&file).unwrap().into_rgb16();
            for (x, _, pixel) in texels.enumerate_pixels() {
                for (i, flat) in [0.5, 0.5, 1.].into_iter().enumerate() {
                    let expected = if x == 0 {
                        0.5 * (flat + f64::from(rgba[i]) / 255.)
                    } else {
                        flat
                    };
                    let actual = f64::from(pixel[i]) / 65535.;
                    assert!(
                        (actual - expected).abs() < 1e-5,
                        "{tag} {bump} {x} {i}: {actual} vs {expected}"
                    );
                }
            }
            assert_eq!(saved, crate::persistence::encode(&reopened).unwrap());
        }
    }
}

#[test]
fn a_modified_reset_normal_stays_in_the_graph() {
    use crate::materialx;
    let source = import_bytes(&normal_picture(FILE, true, true), "reset-normal").scene;
    let (source, _) = lwo3_source_materialx(&source, "Red").unwrap();
    for edit in ["coloured", "cleared", "connected"] {
        let mut doc = source.clone();
        let normal = doc
            .elements
            .iter_mut()
            .find(|n| n.category == "image" && n.ty == "vector3")
            .unwrap();
        let outside = normal
            .inputs
            .iter_mut()
            .find(|p| p.name == "default")
            .unwrap();
        assert_eq!(outside.value.as_deref(), Some("0.5, 0.5, 1"));
        match edit {
            "coloured" => outside.value = Some("0.2, 0.5, 0.9".into()),
            "connected" => {
                outside.value = None;
                outside.nodename = Some("OtherNormal".into());
                doc.elements.push(materialx::doc::Element {
                    name: "OtherNormal".into(),
                    category: "constant".into(),
                    ty: "vector3".into(),
                    inputs: vec![materialx::doc::Port {
                        name: "value".into(),
                        ty: "vector3".into(),
                        value: Some("0.25, 0.75, 1".into()),
                        ..Default::default()
                    }],
                    ..Default::default()
                });
            }
            _ => normal.inputs.retain(|p| p.name != "default"),
        }
        let (preset, notes) =
            materialx::import::preset(&doc, None, Path::new(""), &|_| Some((1, 1))).unwrap();
        let graphs = &preset.scene.shader_tree.node_graphs.graphs;
        assert_eq!(graphs.len(), 1, "{edit}: {notes:?}");
        assert_eq!(
            graphs[0].materialx.as_ref().unwrap().text,
            materialx::write::material(&doc, "Red")
        );
    }
}

#[test]
fn tangent_normal_map_preserves_linear_rgb_strength_and_excludes_bump() {
    let folder = tempfile::tempdir().unwrap();
    let image = folder.path().join(FILE);
    fs::create_dir(image.parent().unwrap()).unwrap();
    let pixels = [[128u8, 240, 175, 0], [211, 40, 165, 255]];
    image::save_buffer(&image, pixels.as_flattened(), 2, 1, image::ColorType::Rgba8).unwrap();
    let original = fs::read(&image).unwrap();
    let source = folder.path().join("normals.lwo");
    fs::write(&source, normal_source(FILE)).unwrap();
    let mut scene = import(&source).unwrap().scene;
    let id = quad(&mut scene);
    let (graph, mesh) = graph_model(&scene, folder.path());
    for (tag, model, item) in [("layers", &scene, id), ("graph", &graph, mesh)] {
        let file = folder.path().join(format!("{tag}.png"));
        let mut options = job(item, &file);
        options.channel = Channel::NormalMap;
        options.size = [2, 1];
        let saved = crate::persistence::encode(model).unwrap();
        assert!(bake(model, &options, &mut |_| true).is_err());
        options.image_root = Some(folder.path());
        assert!(bake(model, &options, &mut |s| s != Stage::Publish).is_err());
        assert!(!file.exists());
        let report = bake(model, &options, &mut |_| true).unwrap();
        assert!(
            report
                .notes
                .iter()
                .any(|n| n.contains("excludes") && n.contains("bump"))
        );
        assert_eq!(report.covered, 2);
        assert_eq!(report.clipped, 0);
        let texels = image::open(&file).unwrap();
        assert_eq!(texels.color(), image::ColorType::Rgb16);
        for (texel, rgba) in texels.into_rgb16().pixels().zip(pixels) {
            for (i, flat) in [0.5, 0.5, 1.].into_iter().enumerate() {
                let expected = 0.5 * (flat + f64::from(rgba[i]) / 255.);
                let actual = f64::from(texel[i]) / 65535.;
                assert!(
                    (actual - expected).abs() < 1e-5,
                    "{tag}: {actual} vs {expected}"
                );
            }
        }
        assert_eq!(saved, crate::persistence::encode(model).unwrap());
    }
    assert_eq!(original, fs::read(image).unwrap());
    let (flat, id) = model();
    let file = folder.path().join("missing.png");
    let mut missing = job(id, &file);
    missing.channel = Channel::NormalMap;
    assert!(
        bake(&flat, &missing, &mut |_| true)
            .unwrap_err()
            .contains("normal map")
    );
    assert!(!file.exists());
}

#[test]
fn udim_clips_crossing_faces_but_samples_the_original_picture_coordinates() {
    use crate::texture_locator::Tiling;
    let folder = tempfile::tempdir().unwrap();
    let image = folder.path().join(FILE);
    fs::create_dir(image.parent().unwrap()).unwrap();
    image::save_buffer(&image, &[0, 10, 0, 0, 200, 0], 2, 1, image::ColorType::Rgb8).unwrap();
    let mut pic = picture();
    pic.settings.repeat = [1., 1.];
    pic.settings.tiling = [Tiling::Edge; 2];
    pic.settings.opacity = 1.;
    let source = folder.path().join("tiles.lwo");
    fs::write(&source, packed(&pic, "Luma")).unwrap();
    let mut scene = import(&source).unwrap().scene;
    let id = quad(&mut scene);
    let mesh = &mut scene.item_mut(id).unwrap().mesh;
    for uv in mesh.uv_maps.get_mut(UV).unwrap()[0].iter_mut().flatten() {
        uv.x *= 2.;
        uv.y += 1.;
    }
    let saved = crate::persistence::encode(&scene).unwrap();
    let path = folder.path().join("other.png");
    let options = Bake {
        size: [2, 1],
        image_root: Some(folder.path()),
        ..job(id, &path)
    };
    assert!(
        bake(&scene, &options, &mut |_| true)
            .unwrap_err()
            .contains("one 0")
    );
    for absent in [1000, 1001, 1013, 2000] {
        assert!(bake_tile(&scene, &options, absent, &mut |_| true).is_err());
    }
    assert!(bake_tile(&scene, &options, 1011, &mut |s| s != Stage::Publish).is_err());
    assert!(!path.exists());
    for (udim, expected) in [(1011, [10u16, 200]), (1012, [200, 200])] {
        let output = folder.path().join(format!("mask.{udim}.png"));
        let tile = Bake {
            output: &output,
            ..options
        };
        let report = bake_tile(&scene, &tile, udim, &mut |_| true).unwrap();
        assert_eq!(report.covered, 2);
        let data = image::open(&output).unwrap().into_luma16().into_raw();
        assert_eq!(data, expected.map(|v| v * 257));
        assert!(bake_tile(&scene, &tile, udim, &mut |_| true).is_err());
    }
    assert_eq!(saved, crate::persistence::encode(&scene).unwrap());
    // Overlap in tile 1012 must not prevent exporting its neighbour.
    let mesh = &mut scene.item_mut(id).unwrap().mesh;
    let duplicate = mesh.faces[0].clone();
    mesh.faces.push(duplicate);
    let uv = mesh.uv_maps.get_mut(UV).unwrap();
    uv.push(
        uv[0]
            .iter()
            .map(|p| p.map(|v| DVec2::new(1. + v.x / 2., v.y)))
            .collect(),
    );
    assert!(
        bake_tile(&scene, &options, 1012, &mut |_| true)
            .unwrap_err()
            .contains("Overlapping")
    );
    assert!(!path.exists());
    assert_eq!(
        bake_tile(&scene, &options, 1011, &mut |_| true)
            .unwrap()
            .covered,
        2
    );
}

#[test]
fn bad_job_missing_uvs_and_overlaps_never_publish() {
    let (mut scene, id) = model();
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("test.png");
    let options = job(id, &path);
    for other in [
        Bake {
            material: "wrong tag",
            ..options
        },
        Bake {
            uv_map: "missing",
            ..options
        },
        Bake {
            item: u64::MAX,
            ..options
        },
        Bake {
            size: [0, 4],
            ..options
        },
        Bake {
            size: [u32::MAX, u32::MAX],
            ..options
        },
        Bake {
            output: Path::new("relative.png"),
            ..options
        },
    ] {
        assert!(bake(&scene, &other, &mut |_| true).is_err());
    }
    let mesh = &mut scene.item_mut(id).unwrap().mesh;
    let face = mesh.faces[0].clone();
    mesh.faces.push(face);
    let uv = mesh.uv_maps.get_mut(UV).unwrap();
    uv.push(uv[0].clone());
    assert!(
        bake(&scene, &options, &mut |_| true)
            .unwrap_err()
            .contains("Overlapping")
    );
    scene
        .item_mut(id)
        .unwrap()
        .mesh
        .uv_maps
        .get_mut(UV)
        .unwrap()[0][1] = None;
    assert!(
        bake(&scene, &options, &mut |_| true)
            .unwrap_err()
            .contains("Missing UV")
    );
    assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 0);
}

#[test]
fn native_checker_bakes_the_evaluated_layer_and_pads_only_the_requested_border() {
    use crate::procedural::{Procedural, ProceduralKind};
    use crate::shader_eval::{Ch, ShadingPoint};
    let mut pic = picture();
    pic.settings.repeat = [1., 1.];
    let mut scene = import_bytes(&packed(&pic, "Blue"), "checker-bake").scene;
    let id = quad(&mut scene);
    let rows = scene
        .item_mut(id)
        .unwrap()
        .mesh
        .uv_maps
        .get_mut(UV)
        .unwrap();
    for uv in rows[0].iter_mut().flatten() {
        uv.x *= 0.5;
    }
    let layer = scene
        .shader_tree
        .nodes
        .iter_mut()
        .find_map(|node| match &mut node.kind {
            NodeKind::Texture(t) if t.effect == Effect::Roughness => Some(t),
            _ => None,
        })
        .unwrap();
    layer.source = TextureSource::Procedural(Box::new(Procedural::new(ProceduralKind::Checker)));
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("checker.png");
    let options = Bake {
        size: [8, 4],
        padding: 1,
        ..job(id, &path)
    };
    let report = bake(&scene, &options, &mut |_| true).unwrap();
    assert_eq!(report.covered, 16);
    assert_eq!(
        report.images, 0,
        "other channels must not load their missing pictures"
    );
    let pixels = image::open(&path).unwrap().into_luma16();
    let surface = scene.shading_tree().evaluate(&Context {
        item: id,
        material: "Red",
        part: Some("Arm"),
        sets: &[],
        ancestors: &scene.item_ancestors(id),
        locators: &scene.locator_frames(id),
    });
    let expected = surface.get(Ch::Roughness);
    let mut shades = BTreeSet::new();
    for y in 0..4 {
        for x in 0..4 {
            let uv = [(f64::from(x) + 0.5) / 8., 1. - (f64::from(y) + 0.5) / 4.];
            let point = ShadingPoint {
                uv,
                position: [uv[0] * 2., uv[1], 0.],
                normal: [0., 0., 1.],
            };
            let value = expected.eval_at(&point, &|_, _| panic!("unexpected picture"))[0];
            let actual = pixels.get_pixel(x, y)[0];
            assert_eq!(actual, (value * 65535.).round() as u16);
            shades.insert(actual);
        }
        // DilationMap uses eight neighbours. The diagonals can win
        // at a checker boundary when the frontier reaches it first.
        let from = y.saturating_sub(1)..=(y + 1).min(3);
        assert!(
            from.into_iter()
                .any(|row| pixels.get_pixel(3, row) == pixels.get_pixel(4, y))
        );
        for x in 5..8 {
            assert_eq!(pixels.get_pixel(x, y)[0], 0);
        }
    }
    assert!(shades.len() > 1);
}

/// The lead can open these generated cases without a private source file.
#[test]
#[ignore = "Set OPERANDI_LWO3_MATERIAL_CASE to a fresh, absolute QA folder"]
fn generated_material_handoff() {
    let root = PathBuf::from(std::env::var_os("OPERANDI_LWO3_MATERIAL_CASE").unwrap());
    assert!(root.is_absolute());
    fs::create_dir(&root).expect("choose a fresh QA folder");
    fs::create_dir(root.join("Images")).unwrap();
    let colours: Vec<u8> = [
        [240, 32, 8, 255],
        [8, 96, 240, 160],
        [64, 160, 16, 64],
        [240, 224, 128, 0],
    ]
    .into_iter()
    .flatten()
    .collect();
    image::save_buffer(root.join(FILE), &colours, 2, 2, image::ColorType::Rgba8).unwrap();
    let mut pic = picture();
    pic.settings.repeat = [1., 1.];
    let mut scene = import_bytes(&packed(&pic, "Blue"), "handoff-source").scene;
    quad(&mut scene);
    scene.images[0].path = FILE.into();
    let output = root.join("Tiles.lwo");
    export(&output, &scene, ExportFormat::Lwo3).unwrap();
    let scene = import(&output).unwrap().scene;
    assert_eq!(Path::new(&scene.images[0].path), root.join(FILE));
    let (doc, _) = lwo3_source_materialx(&scene, "Red").unwrap();
    assert!(doc.all("image").next().is_some());
    for image in doc.all("image") {
        assert_eq!(
            image.input("file").unwrap().colorspace.as_deref(),
            Some("raw")
        );
    }
    let id = item(&scene, "Body").id;
    lw_material::write_source(&scene, "Red", &root.join("Original.mtlx")).unwrap();
    for channel in [Channel::Roughness, Channel::BaseColor] {
        let name = root.join(format!("Expected {channel:?}.png"));
        let options = Bake {
            channel,
            image_root: Some(&root),
            size: [64, 64],
            ..job(id, &name)
        };
        assert_eq!(bake(&scene, &options, &mut |_| true).unwrap().covered, 4096);
    }
    let (graph, _) = graph_model(&scene, &root);
    let target = root.join("Tiles Graph.opscene");
    crate::persistence::save(&target, &graph).unwrap();
    let reopened = crate::persistence::load(&target).unwrap();
    assert_eq!(reopened.shader_tree.node_graphs.graphs.len(), 1);
    let (utility, _) = graph_model(&model().0, &root);
    crate::persistence::save(&root.join("Utilities Graph.opscene"), &utility).unwrap();
    let sample = root.join("Utilities Rebuilt.lwo");
    export(&sample, &utility, ExportFormat::Lwo3).unwrap();
    assert_eq!(input(&import(&sample).unwrap().scene, Input::Metallic), 0.5);
    generated_channels(&root);
    generated_alpha(&root);
    generated_reset(&root);
}

fn generated_reset(root: &Path) {
    use crate::interchange::lwo_write::image::color::Space;
    use crate::texture_locator::Tiling;
    let mut pic = picture();
    pic.settings.repeat = [2., 1.];
    pic.settings.tiling = [Tiling::Reset, Tiling::Edge];
    pic.settings.opacity = 1.;
    pic.color.rgb = Some(Space::Srgb);
    pic.path = "Images/Reset Colour.png".into();
    let pixels = [[34u8, 0, 224, 0], [88, 255, 48, 157]];
    image::save_buffer(
        root.join(&pic.path),
        pixels.as_flattened(),
        2,
        1,
        image::ColorType::Rgba8,
    )
    .unwrap();
    let normal = "Images/Reset Normal.png";
    image::save_buffer(
        root.join(normal),
        &[18, 210, 167, 22],
        1,
        1,
        image::ColorType::Rgba8,
    )
    .unwrap();
    for (title, path, bytes, channels) in [
        (
            "Reset",
            pic.path.as_str(),
            packed(&pic, "Alpha"),
            &[Channel::BaseColor, Channel::Roughness, Channel::Metallic][..],
        ),
        (
            "Reset Normal",
            normal,
            normal_picture(normal, true, true),
            &[Channel::NormalMap][..],
        ),
    ] {
        let mut scene = import_bytes(&bytes, "reset-qa").scene;
        quad(&mut scene);
        scene.images[0].path = path.into();
        let target = |suffix| root.join(format!("{title} {suffix}"));
        let original = target("Control.lwo");
        export(&original, &scene, ExportFormat::Lwo3).unwrap();
        let scene = import(&original).unwrap().scene;
        let report = export(&target("Sibling.lwo"), &scene, ExportFormat::Lwo3).unwrap();
        assert!(
            report
                .notes
                .iter()
                .any(|n| n.contains("preserved original LWO3 node network unchanged")),
            "{:?}",
            report.notes
        );
        lw_material::write_source(&scene, "Red", &target("Original.mtlx")).unwrap();
        let (mut graph, mesh) = graph_model(&scene, root);
        graph.select_item(Some(mesh));
        let native = target("Graph.opscene");
        crate::persistence::save(&native, &graph).unwrap();
        let graph = crate::persistence::load(&native).unwrap();
        let converted = target("Rebuilt.lwo");
        export(&converted, &graph, ExportFormat::Lwo3).unwrap();
        let rebuilt = import(&converted).unwrap().scene;
        for (variant, scene) in [("Layer", &scene), ("Graph", &graph), ("Rebuilt", &rebuilt)] {
            let id = item(scene, "Body").id;
            for &channel in channels {
                let file = root.join(format!("{title} Expected {variant} {channel:?}.png"));
                let options = Bake {
                    channel,
                    image_root: Some(root),
                    size: [64, 64],
                    ..job(id, &file)
                };
                let result = bake(scene, &options, &mut |_| true).unwrap();
                assert_eq!((result.images, result.covered), (1, 4096));
            }
        }
    }
}

fn generated_alpha(root: &Path) {
    use crate::interchange::lwo_write::image::color::Space;
    let mut pic = picture();
    pic.settings.repeat = [1.; 2];
    pic.color.rgb = Some(Space::Srgb);
    pic.path = "Images/Packed Alpha.png".into();
    // A separate name avoids a previously loaded raw interpretation in the host.
    fs::copy(root.join(FILE), root.join(&pic.path)).unwrap();
    let mut scene = import_bytes(&packed(&pic, "Alpha"), "gamma-source").scene;
    quad(&mut scene);
    scene.images[0].path.clone_from(&pic.path);
    let original = root.join("Gamma Control.lwo");
    export(&original, &scene, ExportFormat::Lwo3).unwrap();
    let scene = import(&original).unwrap().scene;
    let sibling = root.join("Gamma Sibling.lwo");
    let report = export(&sibling, &scene, ExportFormat::Lwo3).unwrap();
    assert!(
        report
            .notes
            .iter()
            .any(|n| n.contains("preserved original LWO3 node network unchanged")),
        "{:?}",
        report.notes
    );
    lw_material::write_source(&scene, "Red", &root.join("Gamma Original.mtlx")).unwrap();
    let (mut graph, mesh) = graph_model(&scene, root);
    graph.select_item(Some(mesh));
    let native = root.join("Gamma Graph.opscene");
    crate::persistence::save(&native, &graph).unwrap();
    let graph = crate::persistence::load(&native).unwrap();
    let converted = root.join("Gamma Rebuilt.lwo");
    export(&converted, &graph, ExportFormat::Lwo3).unwrap();
    let back = import(&converted).unwrap().scene;
    for (label, source) in [("Layer", &scene), ("Graph", &graph), ("Rebuilt", &back)] {
        let id = item(source, "Body").id;
        for channel in [Channel::BaseColor, Channel::Metallic] {
            let file = root.join(format!("Expected {label} {channel:?}.png"));
            let options = Bake {
                channel,
                image_root: Some(root),
                size: [64, 64],
                ..job(id, &file)
            };
            let result = bake(source, &options, &mut |_| true).unwrap();
            assert_eq!((result.images, result.covered), (1, 4096));
        }
    }
}

fn generated_channels(root: &Path) {
    let normal = "Images/Normal.png";
    let pixels = [[128u8, 240, 175, 0], [211, 40, 165, 255]];
    image::save_buffer(
        root.join(normal),
        pixels.as_flattened(),
        2,
        1,
        image::ColorType::Rgba8,
    )
    .unwrap();
    let src = import_bytes(&normal_source(normal), "normal-source").scene;
    let (graph, id) = graph_model(&src, root);
    crate::persistence::save(&root.join("Normal Graph.opscene"), &graph).unwrap();
    export(&root.join("Normal Rebuilt.lwo"), &graph, ExportFormat::Lwo3).unwrap();
    let path = root.join("Expected Normal Map.png");
    let options = Bake {
        image_root: Some(root),
        channel: Channel::NormalMap,
        size: [64, 64],
        ..job(id, &path)
    };
    assert_eq!(bake(&graph, &options, &mut |_| true).unwrap().covered, 4096);
    let mut pic = picture();
    pic.settings.repeat = [1.; 2];
    let src = import_bytes(&packed(&pic, "Luma"), "tile-source").scene;
    let (mut graph, id) = graph_model(&src, root);
    let mesh = &mut graph.item_mut(id).unwrap().mesh;
    let other = mesh.uv_maps[UV].clone();
    mesh.uv_maps.insert("Another Map".into(), other);
    for uv in mesh.uv_maps.get_mut(UV).unwrap()[0].iter_mut().flatten() {
        uv.x *= 2.;
        uv.y += 1.;
    }
    graph.select_item(Some(id));
    crate::persistence::save(&root.join("Luma Tiles.opscene"), &graph).unwrap();
    let mut editor = crate::Editor {
        scene: graph,
        ..Default::default()
    };
    for udim in [1011, 1012] {
        let output = root.join(format!("Expected Metallic.{udim}.png"));
        let args = vec![
            "action:bake".into(),
            "material:Red".into(),
            format!("uvMap:{UV}"),
            "channel:metallic".into(),
            "width:64".into(),
            "height:64".into(),
            format!("file:{}", output.display()),
            format!("imageRoot:{}", root.display()),
            format!("udim:{udim}"),
        ];
        let cmd = Invocation::bind(&args).unwrap();
        let status = cmd.execute(&mut editor, &mut |_| true).unwrap();
        assert!(status.contains("4096 covered") && status.contains(&format!("tile {udim}")));
    }
}
