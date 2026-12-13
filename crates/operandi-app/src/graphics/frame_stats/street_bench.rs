//! Run the command-line orbit benchmark on the generated #1286 fixture with
//! an offscreen card. OPERANDI_TEST_GPU=off measures the resident CPU drawing
//! path alone, on machines without a graphics device.
use super::*;

#[test]
#[ignore = "generate the scene with scripts/orbit-street-scene.py and set OPERANDI_STREET_SCENE and OPERANDI_STREET_REPORT"]
fn orbit_street_sixty_frames() {
    let mut app = Operandi::empty();
    let path = std::env::var_os("OPERANDI_STREET_SCENE").expect("generated street scene");
    let report = PathBuf::from(std::env::var_os("OPERANDI_STREET_REPORT").expect("report path"));
    app.editor.scene = operandi_core::persistence::load(std::path::Path::new(&path)).unwrap();
    assert_eq!(app.editor.scene.items.len(), 147);
    let cpu_only = std::env::var_os("OPERANDI_TEST_GPU").is_some_and(|v| v == "off");
    if cpu_only {
        app.force_resident = true;
    } else {
        let card = crate::performance_tests::headless_gpu().expect("offscreen graphics device");
        app.viewport_gpu = Some(crate::gpu::ViewportGpu::new(card));
    }
    let ctx = Context::default();
    theme::install(&ctx);
    app.camera.view = crate::camera::View::Perspective;
    let draw = |app: &mut Operandi| {
        crate::tests::draw(app, &ctx, vec2(1440., 900.), vec![]);
    };
    draw(&mut app);
    app.frame(false);
    draw(&mut app);
    app.execute("operandi.bench.orbit 60");
    app.orbit_bench.as_mut().expect("orbit started").output = Some(report.clone());
    for _ in 0..=60 {
        app.frame_stats.begin();
        draw(&mut app);
        app.end_frame(&ctx);
    }
    assert!(app.orbit_bench.is_none());
    let result: serde_json::Value =
        serde_json::from_slice(&std::fs::read(report).unwrap()).unwrap();
    assert_eq!(result["frames"], 60);
    assert_eq!(result["polygons"], 473481);
    println!("street orbit cpu_only={cpu_only} {result}");
}
