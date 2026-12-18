//! Kit items drawn as ray marched surfaces (kit_raymarch_gpu.rs), on a
//! real graphics adapter (skipped without one).
use crate::*;
use operandi_core::kits::kit_drawings::{self, KitDrawing};

const MANIFEST: &str = r#"
[kit]
id = "toy_march"
name = "Toy March"
version = "0.1.0"
api_version = 3
licence = "MIT"

[[item]]
name = "blob"
label = "Blob"
"#;

/// A red sphere of radius params[0].x at the item's origin.
const SPHERE: &str = "fn kit_map(p: vec3<f32>) -> vec4<f32> { return vec4<f32>(length(p) - kit_params[0].x, 0.9, 0.05, 0.05); }\nfn kit_dist(p: vec3<f32>) -> f32 { return kit_map(p).x; }";

fn app_with_blob() -> Option<(Operandi, Context, u64)> {
    let state = crate::performance_tests::headless_gpu()?;
    let ctx = Context::default();
    crate::theme::install(&ctx);
    let mut app = Operandi::empty();
    app.viewport_gpu = Some(crate::gpu::ViewportGpu::new(state));
    let m = operandi_core::kits::kit_manifest::KitManifest::parse(MANIFEST).unwrap();
    let kind =
        operandi_core::kits::kit_items::KitItemKind::new("toy_march", "Toy March", &m.items[0]);
    let id = app.editor.scene.add_kit_item(&kind).unwrap();
    app.editor.scene.select_item(None);
    app.display.settings.drawing.grid = false;
    app.camera.view = View::Perspective;
    app.frame(false);
    Some((app, ctx, id))
}

fn picture(app: &mut Operandi, ctx: &Context) -> image::RgbaImage {
    for _ in 0..3 {
        let _ = crate::tests::draw(app, ctx, vec2(640., 480.), vec![]);
    }
    let ([w, h], pixels) = app
        .viewport_gpu
        .as_ref()
        .unwrap()
        .read_view(app.active_view)
        .unwrap();
    image::RgbaImage::from_raw(w, h, pixels).unwrap()
}

/// How many pixels are clearly red (the sphere's colour).
fn red_pixels(img: &image::RgbaImage) -> usize {
    img.pixels()
        .filter(|p| p[0] > 120 && u32::from(p[0]) > u32::from(p[1]) * 2 + 20)
        .count()
}

fn draw(app: &mut Operandi, id: u64, shader: &str, radius: f32) {
    let d = KitDrawing::new(shader, vec![radius, 0., 0., 0.], [[-1.; 3], [1.; 3]], true).unwrap();
    app.editor.scene.kit_drawings.set(id, Some(d));
}

#[test]
fn a_kit_item_draws_its_marched_surface_and_follows_its_params() {
    let Some((mut app, ctx, id)) = app_with_blob() else {
        eprintln!("kit ray march test skipped: no graphics adapter");
        return;
    };
    let none = red_pixels(&picture(&mut app, &ctx));
    assert_eq!(none, 0, "no drawing, no surface");
    draw(&mut app, id, SPHERE, 0.5);
    let small = picture(&mut app, &ctx);
    if let Some(folder) = std::env::var_os("OPERANDI_KIT_MARCH_CAPTURE_DIR") {
        small
            .save(std::path::Path::new(&folder).join("kit-march.png"))
            .unwrap();
    }
    let small = red_pixels(&small);
    assert!(small > 100, "the sphere shows ({small} red pixels)");
    app.editor
        .scene
        .kit_drawings
        .set_params(id, vec![0.9, 0., 0., 0.])
        .unwrap();
    let big = red_pixels(&picture(&mut app, &ctx));
    assert!(
        big > small * 2,
        "a bigger radius covers more ({small} -> {big})"
    );
    app.editor.scene.kit_drawings.set(id, None);
    assert_eq!(red_pixels(&picture(&mut app, &ctx)), 0, "cleared");
}

#[test]
fn a_mesh_in_front_covers_the_marched_surface() {
    let Some((mut app, ctx, id)) = app_with_blob() else {
        eprintln!("kit ray march test skipped: no graphics adapter");
        return;
    };
    draw(&mut app, id, SPHERE, 0.5);
    let alone = red_pixels(&picture(&mut app, &ctx));
    // A big cube around the sphere hides it completely.
    operandi_core::command_line::run_line(&mut app.editor, "mesh.new")
        .unwrap()
        .unwrap();
    let h = 2.0;
    app.editor
        .set_mesh_data(
            None,
            vec![
                [-h, -h, -h],
                [h, -h, -h],
                [h, h, -h],
                [-h, h, -h],
                [-h, -h, h],
                [h, -h, h],
                [h, h, h],
                [-h, h, h],
            ],
            Some(vec![
                vec![0, 3, 2, 1],
                vec![4, 5, 6, 7],
                vec![0, 1, 5, 4],
                vec![2, 3, 7, 6],
                vec![1, 2, 6, 5],
                vec![0, 4, 7, 3],
            ]),
        )
        .unwrap();
    app.editor.scene.select_item(None);
    app.frame(false);
    let covered = red_pixels(&picture(&mut app, &ctx));
    assert!(
        alone > 100 && covered < alone / 20,
        "{alone} red pixels alone, {covered} behind the cube"
    );
}

#[test]
fn a_changed_surface_draws_at_half_resolution_until_it_rests() {
    let Some((mut app, ctx, id)) = app_with_blob() else {
        eprintln!("kit ray march test skipped: no graphics adapter");
        return;
    };
    let settle = std::time::Duration::from_millis(200);
    // A new drawing shows sharp; a change to it marches at half resolution.
    draw(&mut app, id, SPHERE, 0.6);
    let _ = picture(&mut app, &ctx);
    app.editor
        .scene
        .kit_drawings
        .set_params(id, vec![0.7, 0., 0., 0.])
        .unwrap();
    let moving = picture(&mut app, &ctx);
    std::thread::sleep(settle);
    let rested = picture(&mut app, &ctx);
    let (a, b) = (red_pixels(&moving), red_pixels(&rested));
    assert!(
        b > 100 && a.abs_diff(b) < b / 10,
        "the same surface ({a} vs {b} red pixels)"
    );
    // Half resolution repeats every pixel in 2 x 2 blocks; the rested
    // picture doesn't.
    let blocky = |img: &image::RgbaImage| {
        let (mut same, mut all) = (0, 0);
        for y in (0..img.height() - 1).step_by(2) {
            for x in (0..img.width() - 1).step_by(2) {
                let p = img.get_pixel(x, y);
                if red_pixels(&image::RgbaImage::from_pixel(1, 1, *p)) == 0 {
                    continue;
                }
                all += 1;
                same += usize::from(img.get_pixel(x + 1, y) == p && img.get_pixel(x, y + 1) == p);
            }
        }
        same as f64 / all.max(1) as f64
    };
    assert!(blocky(&moving) > 0.9, "moving: {}", blocky(&moving));
    assert!(
        blocky(&rested) < blocky(&moving) - 0.2,
        "rested: {}",
        blocky(&rested)
    );
    // With the preference off, a change draws sharp at once.
    app.viewport_preferences.kit_half_res_moving = false;
    app.editor
        .scene
        .kit_drawings
        .set_params(id, vec![0.65, 0., 0., 0.])
        .unwrap();
    let sharp = picture(&mut app, &ctx);
    assert!(
        blocky(&sharp) < blocky(&moving) - 0.2,
        "preference off: {}",
        blocky(&sharp)
    );
}

#[test]
fn a_broken_kit_shader_draws_nothing_and_reports_why() {
    let Some((mut app, ctx, id)) = app_with_blob() else {
        eprintln!("kit ray march test skipped: no graphics adapter");
        return;
    };
    let broken = "fn kit_map(p: vec3<f32>) -> vec4<f32> { return 1.0; }\nfn kit_dist(p: vec3<f32>) -> f32 { return 0.0; }";
    draw(&mut app, id, broken, 0.5);
    assert_eq!(red_pixels(&picture(&mut app, &ctx)), 0);
    assert!(kit_drawings::problem(broken).is_some_and(|m| !m.is_empty()));
}
