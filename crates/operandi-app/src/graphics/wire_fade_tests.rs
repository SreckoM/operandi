//! Fade Wireframe on Small Polygons on paving (Leo, 2026-12-18): sharp
//! edges crowded on screen fade, wherever on the mesh that is; near ones
//! and a lone block's stay (wire_crowd.rs, gpu.rs).
use crate::tests::draw;
use crate::*;
use operandi_core::Mesh;

/// `n` × `n` loose cobbles of 10 cm, seen square from above at `distance`.
fn view(n: u32, distance: f64, fade: bool) -> Option<Vec<u8>> {
    let state = crate::performance_tests::headless_gpu()?;
    let ctx = Context::default();
    crate::theme::install(&ctx);
    let mut a = Operandi::empty();
    a.viewport_gpu = Some(gpu::ViewportGpu::new(state));
    a.viewport_preferences.fade_small_wire = fade;
    a.run(Command::NewMesh);
    let mut paving = Mesh::default();
    for k in 0..n * n {
        let at = |k: u32| (f64::from(k) - f64::from(n) / 2. + 0.5) * 0.11;
        let stone =
            operandi_core::cube_geometry(DVec3::new(at(k % n), at(k / n), 0.), DVec3::splat(0.05))
                .unwrap();
        let first = paving.vertices.len() as u32;
        paving.vertices.extend(&stone.vertices);
        paving.faces.extend(stone.faces.iter().map(|f| {
            let mut f = f.clone();
            f.vertices.iter_mut().for_each(|v| *v += first);
            f
        }));
    }
    a.editor.scene.active_mut().unwrap().mesh = paving.into();
    a.run(Command::Mode(Mode::Polygon));
    a.camera.view = crate::camera::View::Front;
    a.frame(false);
    a.camera.distance = distance;
    for _ in 0..3 {
        draw(&mut a, &ctx, vec2(900., 600.), vec![]);
    }
    let gpu = a.viewport_gpu.as_ref().unwrap();
    Some(gpu.read_views().remove(0).2)
}

/// How many pixels the fade changes, of `n` × `n` cobbles at `distance`.
fn faded(n: u32, distance: f64) -> Option<usize> {
    let (on, off) = (view(n, distance, true)?, view(n, distance, false)?);
    let pairs = on.chunks(4).zip(off.chunks(4));
    Some(pairs.filter(|(a, b)| a != b).count())
}

#[test]
fn paving_fades_far_away_and_not_up_close() {
    let Some(near) = faded(40, 1.) else {
        println!("no graphics device");
        return;
    };
    assert_eq!(near, 0, "cobbles as large as a hand keep their wire");
    let far = faded(40, 40.).unwrap();
    assert!(far > 1000, "cobbles a few pixels wide fade: {far}");
    // In between the fade is partial: no step from all to nothing.
    let steps: Vec<u8> = [1.5, 2., 2.5, 3., 3.5, 4., 20.]
        .map(|d| strongest(&view(40, d, true).unwrap(), &view(40, d, false).unwrap()))
        .into();
    println!("{steps:?}");
    let full = *steps.last().unwrap();
    let partly = steps
        .iter()
        .filter(|s| (full / 8..full - full / 8).contains(s));
    assert!(partly.count() >= 2, "{steps:?}");
}

/// The most any pixel's brightness changes.
fn strongest(on: &[u8], off: &[u8]) -> u8 {
    let steps = on.iter().zip(off).map(|(a, b)| a.abs_diff(*b));
    steps.max().unwrap_or(0)
}

#[test]
fn a_lone_small_block_keeps_its_outline() {
    let Some(changed) = faded(1, 40.) else {
        println!("no graphics device");
        return;
    };
    assert_eq!(changed, 0);
}
