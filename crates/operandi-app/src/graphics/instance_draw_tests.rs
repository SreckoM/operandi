//! Instancer copies drawn by instancing (issue #790, instance_draw.rs)
//! make the same pictures as copies drawn one by one. Acceptance criteria:
//!
//! 1. Turned and unevenly scaled copies, shaded with their wire: the same
//!    picture both ways (normals through the copies' normal matrices).
//! 2. The same in the Advanced style with shadows (the shadow pass draws
//!    the copies by instancing too, and its bounds take them in).
//! 3. A prototype big enough for its wire to be kept per stroke.
//! 4. A see-through inactive look (Transparency Overrides) draws its
//!    copies one by one, as before.
//! 5. The copies are one batch: their geometry is built once, not per
//!    copy.
use crate::*;
use operandi_core::item_list::AddItemKind;
use operandi_core::replicator::Replicator;

/// A 3 × 3 square of points 1.5 m apart and an Instancer copying a
/// `side` × `side` wavy grid onto them, turned and scaled at random.
fn instancer(a: &mut Operandi, side: u32) -> u64 {
    a.run(Command::NewMesh);
    let cloud = a.editor.scene.active().unwrap().id;
    a.editor.scene.item_mut(cloud).unwrap().mesh = operandi_core::Mesh {
        vertices: (0..9)
            .map(|k| DVec3::new((k % 3) as f64 * 1.5, 0., (k / 3) as f64 * 1.5))
            .collect(),
        ..Default::default()
    }
    .into();
    a.run(Command::NewMesh);
    let proto = a.editor.scene.active().unwrap().id;
    a.editor.scene.item_mut(proto).unwrap().mesh =
        crate::graphics::drawing_equivalence_tests::wavy(side).into();
    a.run(Command::AddItem(AddItemKind::Replicator));
    let rep = a.editor.scene.selection.item.unwrap();
    a.run(Command::SetReplicator {
        item: rep,
        settings: Box::new(Replicator {
            point_source: cloud,
            prototype: proto,
            random_rotation: DVec3::new(40., 180., 25.),
            random_scale: DVec3::new(0.5, 0.3, 0.4),
            seed: 7,
            ..Default::default()
        }),
    });
    // The prototype and the cloud out of the way: only copies show.
    for id in [cloud, proto] {
        a.editor.scene.item_mut(id).unwrap().visible = false;
    }
    a.run(Command::SelectItem(None));
    rep
}

/// The first view's picture after a few frames, with instancing on or
/// off; and how many items the resident cache built.
fn picture(side: u32, instancing: bool, setup: &dyn Fn(&mut Operandi)) -> Option<(Vec<u8>, usize)> {
    let state = crate::performance_tests::headless_gpu()?;
    let ctx = Context::default();
    theme::install(&ctx);
    let mut a = Operandi::empty();
    a.viewport_gpu = Some(gpu::ViewportGpu::new(state));
    a.camera.view = crate::camera::View::Perspective;
    instancer(&mut a, side);
    a.display.settings.drawing.replicators = crate::view_display::ReplicatorDisplay::All;
    a.camera.target = DVec3::new(1.5, 0., 1.5);
    a.camera.distance = 7.;
    a.camera.pitch = 0.7;
    a.camera.yaw = 0.5;
    setup(&mut a);
    // (A batch's whole wire fades, an item's keeps its sharp edges.)
    a.viewport_preferences.fade_small_wire = false;
    crate::viewport::instance_batches::OFF.with(|off| off.set(!instancing));
    for _ in 0..3 {
        crate::tests::draw(&mut a, &ctx, vec2(600., 400.), vec![]);
    }
    crate::viewport::instance_batches::OFF.with(|off| off.set(false));
    let built = a.resident_cache.held_count();
    let views = a.viewport_gpu.as_ref().unwrap().read_views();
    views.into_iter().next().map(|(_, _, rgba)| (rgba, built))
}

/// How many bytes differ by more than `steps` of 255, and the most.
fn differences(a: &[u8], b: &[u8], steps: u8) -> (usize, u8) {
    assert_eq!(a.len(), b.len());
    let most = a
        .iter()
        .zip(b)
        .map(|(x, y)| x.abs_diff(*y))
        .max()
        .unwrap_or(0);
    let count = a
        .iter()
        .zip(b)
        .filter(|(x, y)| x.abs_diff(**y) > steps)
        .count();
    (count, most)
}

fn same_both_ways(name: &str, side: u32, setup: &dyn Fn(&mut Operandi)) -> Option<usize> {
    let (instanced, built) = picture(side, true, setup)?;
    let (one_by_one, built_before) = picture(side, false, setup)?;
    // Rounding: a corner put through two matrices instead of one product
    // lands a hair away, now and then a pixel's edge over.
    let (count, most) = differences(&instanced, &one_by_one, 2);
    let share = count as f64 / instanced.len() as f64;
    assert!(
        share < 0.002,
        "{name}: {count} bytes differ (most by {most}) of {}",
        instanced.len()
    );
    // Something drawn: many colours, not one background.
    let colours: std::collections::BTreeSet<&[u8]> = instanced.chunks(4).collect();
    assert!(colours.len() > 200, "{name}: {} colours", colours.len());
    assert!(
        built < built_before,
        "{name}: {built} built vs {built_before}"
    );
    Some(built_before - built)
}

#[test]
fn instanced_copies_make_the_same_pictures() {
    let Some(saved) = same_both_ways("shaded", 8, &|_| {}) else {
        println!("no graphics device");
        return;
    };
    // The prototype once, not nine copies.
    assert_eq!(saved, 8, "one batch for nine copies");
    same_both_ways("advanced with shadows", 8, &|a| {
        a.display.settings.inactive.style = crate::view_display::Style::Advanced;
        a.display.settings.drawing.shadows = true;
    });
    // 40 × 40 = 1,600 polygons: the wire is kept per stroke.
    same_both_ways("wire per stroke", 40, &|_| {});
}

#[test]
fn a_see_through_inactive_look_draws_copies_one_by_one() {
    let ghost = |a: &mut Operandi| {
        a.display.settings.inactive.transparency = crate::view_display::Transparency {
            mode: crate::view_display::TransparencyMode::Ghost,
            ..Default::default()
        };
    };
    let Some((pixels, built)) = picture(8, true, &ghost) else {
        return;
    };
    let (before, built_before) = picture(8, false, &ghost).unwrap();
    assert_eq!(built, built_before, "every copy on its own");
    assert_eq!(pixels, before);
}
