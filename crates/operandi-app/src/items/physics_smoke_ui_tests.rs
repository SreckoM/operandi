//! The smoke and fire UI in the real app (physics_smoke_ui.rs, physics
//! stage 9): Make Fire Source gives the mesh its Smoke Source tab and the
//! scene a Smoke Domain with its tab, the rows and buttons map to the
//! commands, both tabs draw, and the simulated smoke reaches the drawn
//! volume. Core behaviour is in operandi-core/tests/physics_smoke.rs.
use crate::tests::draw;
use crate::*;

const SIZE: Vec2 = vec2(1440., 900.);

/// A small burner box made a fire source, in a coarse domain.
fn app_with_fire() -> (Operandi, Context, u64, u64) {
    let mut a = Operandi::empty();
    let ctx = Context::default();
    theme::install(&ctx);
    draw(&mut a, &ctx, SIZE, vec![]);
    a.run(Command::NewMesh);
    let burner = a.editor.scene.active().unwrap().id;
    a.editor.scene.active_mut().unwrap().mesh =
        operandi_core::cube_geometry(DVec3::new(0., 0.3, 0.), DVec3::splat(0.3))
            .unwrap()
            .into();
    a.run_command_line("operandi.physics.smoke.source type:fire");
    let domain = a.editor.scene.smoke_domains().next().unwrap().id;
    a.run_command_line(&format!(
        "operandi.physics.smoke.set item:{domain} attr:voxelSize value:0.1"
    ));
    a.run_command_line(&format!(
        "operandi.physics.smoke.set item:{domain} attr:size value:[1,1.5,1]"
    ));
    (a, ctx, burner, domain)
}

#[test]
fn make_fire_source_gives_both_items_their_tabs() {
    let (mut a, ctx, burner, domain) = app_with_fire();
    assert!(a.property_tabs().contains(&physics_smoke_ui::SOURCE_TAB));
    for label in ["Fuel", "Velocity X", "Thickness"] {
        assert_eq!(
            physics_ui::control_command(physics_smoke_ui::SOURCE_TAB, label),
            Some("operandi.physics.smoke.sourceSet")
        );
    }
    for label in ["Voxel Size", "Buoyancy", "Ignition"] {
        assert_eq!(
            physics_ui::control_command(physics_smoke_ui::DOMAIN_TAB, label),
            Some("operandi.physics.smoke.set")
        );
    }
    assert_eq!(
        physics_ui::control_command(physics_smoke_ui::DOMAIN_TAB, "Export VDB Sequence…"),
        Some("operandi.physics.smoke.export")
    );
    a.editor.scene.select_item(Some(domain));
    assert!(a.property_tabs().contains(&physics_smoke_ui::DOMAIN_TAB));
    for tab_owner in [burner, domain] {
        a.editor.scene.select_item(Some(tab_owner));
        let _ = Context::default().run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                a.smoke_domain_tab(ui);
                a.smoke_source_tab(ui);
            });
        });
    }
    draw(&mut a, &ctx, SIZE, vec![]);
}

#[test]
fn simulated_smoke_reaches_the_drawn_volume() {
    let (mut a, ctx, _, domain) = app_with_fire();
    a.run_command_line("operandi.physics.simulate frame:8");
    a.run_command_line("operandi.time.set frame:8");
    draw(&mut a, &ctx, SIZE, vec![]);
    let shown = a.editor.evaluated(operandi_core::evaluate::Purpose::Final);
    let file = shown
        .item(domain)
        .unwrap()
        .volume
        .as_deref()
        .unwrap()
        .file
        .clone();
    assert!(std::path::Path::new(&file).exists(), "{file}");
}

#[test]
fn simulated_smoke_stays_visible_while_the_next_playback_frame_loads() {
    let (mut app, _, _, domain) = app_with_fire();
    app.run_command_line("operandi.physics.simulate frame:9");
    app.run_command_line("operandi.time.set frame:8");
    app.editor.physics_show_current(false);
    let first = app
        .editor
        .evaluated(operandi_core::evaluate::Purpose::Final);
    let first_volume = first.item(domain).unwrap().volume.as_deref().unwrap();
    let mut cache = crate::volume_cache::VolumeCache::default();
    let Some(crate::volume_cache::VolumeState::Ready(bricks)) =
        cache.get_blocking(&first_volume.source_key())
    else {
        panic!("frame 8 did not load");
    };
    assert!(bricks.bricks > 0, "frame 8 contains smoke");
    drop(first);

    app.run_command_line("operandi.time.set frame:9");
    app.editor.physics_show_current(false);
    let shown = app
        .editor
        .evaluated(operandi_core::evaluate::Purpose::Final);
    let pending = shown.item(domain).unwrap().volume.as_deref().unwrap();
    assert!(pending.file.ends_with("smoke.0009.vdb"), "{}", pending.file);

    // Until the render loop polls the worker, frame 9 is still pending.
    // The current render pass should continue drawing frame 8.
    let drawn_bricks = |cache: &mut crate::volume_cache::VolumeCache| {
        crate::volume_ui::volume_draws(
            cache,
            &shown,
            &app.editor.scene,
            &app.editor.mesh_stack,
            shown.items.iter(),
        )
        .into_iter()
        .find(|draw| draw.item == domain)
        .and_then(|draw| {
            draw.payload
                .downcast_ref::<crate::volume_gpu::Payload>()
                .map(|p| p.bricks.clone())
        })
    };
    let held = drawn_bricks(&mut cache).expect("loading frame 9 dropped the plume");
    assert!(std::sync::Arc::ptr_eq(&held, &bricks));

    let Some(crate::volume_cache::VolumeState::Ready(current)) =
        cache.get_blocking(&pending.source_key())
    else {
        panic!("frame 9 did not load");
    };
    assert!(current.bricks > 0, "frame 9 contains smoke");
    assert!(!std::sync::Arc::ptr_eq(&held, &current));
    let drawn = drawn_bricks(&mut cache).expect("ready frame 9 must be visible");
    assert!(std::sync::Arc::ptr_eq(&drawn, &current));
}
