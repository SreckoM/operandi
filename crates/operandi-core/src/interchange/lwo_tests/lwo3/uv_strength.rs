//! Round trips of the static UV controls and material strength.
use super::*;
use crate::texture_locator::{TextureItem, Tiling};

pub(super) fn locator(
    scene: &mut Scene,
    effect: Effect,
) -> &mut crate::texture_locator::TextureLocator {
    let id = scene
        .shader_tree
        .nodes
        .iter()
        .find_map(|n| match &n.kind {
            NodeKind::Texture(t) if t.effect == effect => t.locator,
            _ => None,
        })
        .unwrap();
    let item = scene.items.iter_mut().find(|i| i.id == id).unwrap();
    let Some(TextureItem::Locator(l)) = &mut item.texture else {
        panic!("missing locator")
    };
    l
}

pub(super) fn opacity(scene: &mut Scene, effect: Effect) -> &mut f64 {
    let n = scene
        .shader_tree
        .nodes
        .iter_mut()
        .find(|n| matches!(&n.kind,NodeKind::Texture(t) if t.effect==effect))
        .unwrap();
    &mut n.layer.opacity
}

fn copy(scene: &Scene) -> Scene {
    let scene = crate::persistence::decode(&crate::persistence::encode(scene).unwrap()).unwrap();
    let bytes = exported_maps(&scene, true);
    import_bytes(&bytes, "uvstrength").scene
}

#[test]
fn changes_one_locator_without_changing_a_shared_image() {
    let mut s = maps_scene();
    let l = locator(&mut s, Effect::Roughness);
    l.repeat = [2.35, 3.5];
    l.tiling = [Tiling::Mirror, Tiling::Edge];
    let mut back = copy(&s);
    let l = locator(&mut back, Effect::Roughness);
    assert_eq!(l.repeat, [f64::from(2.35f32), 3.5]);
    assert_eq!(l.tiling, [Tiling::Mirror, Tiling::Edge]);
    assert_eq!(locator(&mut back, Effect::Metallic).repeat, [1.; 2]);
}

#[test]
fn normal_opacity_and_bump_strength_are_independent() {
    let mut s = maps_scene();
    let default = crate::shader_tree::MaterialChannels::default().bump_amplitude;
    edit_material(&mut s, |m| m.bump_amplitude = default * 1.75);
    *opacity(&mut s, Effect::Normal) = 0.3;
    let mut back = copy(&s);
    edit_material(&mut back, |m| assert_eq!(m.bump_amplitude, default * 1.75));
    assert_eq!(*opacity(&mut back, Effect::Normal), f64::from(0.3f32));
}

#[test]
fn image_opacity_restores_constant_under_the_map() {
    for value in [0., 0.2] {
        let mut s = maps_scene();
        edit_material(&mut s, |m| {
            assert_eq!(m.roughness, 0.); // the original IBGC Green
            m.roughness = value;
        });
        *opacity(&mut s, Effect::Roughness) = 0.4;
        let mut back = copy(&s);
        assert_eq!(*opacity(&mut back, Effect::Roughness), f64::from(0.4f32));
        edit_material(&mut back, |m| {
            assert_eq!(m.roughness, f64::from(value as f32))
        });
        assert_eq!(*opacity(&mut back, Effect::Metallic), 1.);
    }
}

#[test]
fn rotated_uv_is_reported_instead_of_reusing_old_coordinates() {
    let mut s = maps_scene();
    locator(&mut s, Effect::Roughness).uv_rotation = 45.;
    let path = scratch("rotated").join("out.lwo");
    let report = export(&path, &s, ExportFormat::Lwo3).unwrap();
    assert!(
        report
            .notes
            .iter()
            .any(|s| s.contains("unsupported Roughness"))
    );
    assert!(!has_link(
        &fs::read(path).unwrap(),
        "Roughness",
        "swatch",
        "Green"
    ));
}

#[test]
fn reset_coverage_and_color_fade_preserve_the_named_uv_lookup() {
    let mut s = maps_scene();
    locator(&mut s, Effect::DiffuseColor).tiling = [Tiling::Reset, Tiling::Repeat];
    *opacity(&mut s, Effect::DiffuseColor) = 0.5;
    let mut back = copy(&s);
    assert_eq!(
        locator(&mut back, Effect::DiffuseColor).tiling,
        [Tiling::Reset, Tiling::Repeat]
    );
    assert_eq!(*opacity(&mut back, Effect::DiffuseColor), 0.5);
}

#[test]
fn animated_or_damaged_tile_counts_are_never_replayed() {
    for kind in ["envelope", "nonfinite"] {
        let mut data = image_data();
        let pos = data.windows(4).position(|w| w == b"IUTD").unwrap();
        let value = pos + data[pos..].windows(4).position(|w| w == b"VPVL").unwrap() + 12;
        if kind == "envelope" {
            data[value + 5] = 1;
        } else {
            data[value..value + 4].copy_from_slice(&f32::NAN.to_be_bytes());
        }
        let raw = object(&network("paint", true, Some(B(data))));
        let scene = import_bytes(&raw, kind).scene;
        assert!(scene.images.is_empty());
        let bytes = exported_maps(&scene, false);
        assert!(!bytes.windows(4).any(|w| w == b"IUTD"));
    }
}

#[test]
fn rotation_bakes_after_repeat_and_keeps_original_uv_sets() {
    let mut s = maps_scene();
    let row = vec![Some(DVec2::new(1., 0.)), Some(DVec2::new(0., 1.)), None];
    let mesh = &mut s.items.iter_mut().find(|i| i.name == "Body").unwrap().mesh;
    for name in ["UVMap", "Operandi UV 1"] {
        mesh.uv_maps.insert(name.into(), vec![row.clone()]);
    }
    for effect in [Effect::Roughness, Effect::Metallic] {
        let l = locator(&mut s, effect);
        l.repeat = [2., 3.];
        l.uv_rotation = 90.;
    }
    let before = crate::persistence::encode(&s).unwrap();
    let mut back = copy(&s);
    assert_eq!(before, crate::persistence::encode(&s).unwrap());
    let maps = &item(&back, "Body").mesh.uv_maps;
    assert_eq!(maps.len(), 3);
    assert_eq!(maps["UVMap"][0], row);
    assert_eq!(maps["Operandi UV 1"][0], row);
    let baked = &maps["Operandi UV 2"][0];
    assert!(baked[0].unwrap().distance(DVec2::new(0., 2.)) < 1e-6);
    assert!(baked[1].unwrap().distance(DVec2::new(-3., 0.)) < 1e-6);
    assert_eq!(baked[2], None);
    for effect in [Effect::Roughness, Effect::Metallic] {
        let l = locator(&mut back, effect);
        assert_eq!(l.uv_map.as_deref(), Some("Operandi UV 2"));
        assert_eq!(l.repeat, [1.; 2]);
        assert_eq!(l.uv_rotation, 0.);
    }
    assert_eq!(
        locator(&mut back, Effect::DiffuseColor).uv_map.as_deref(),
        Some("UVMap")
    );
}
