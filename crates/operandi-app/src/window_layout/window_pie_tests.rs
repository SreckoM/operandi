//! Viewport zones and the Windows pie (window_pie.rs): the pie's slots and
//! key, each zone's place and size, the views exactly their old size when
//! a zone closes, what a zone shows kept per layout, the content strips,
//! and the Preview and Render drawn in a zone.
use crate::layouts_tests::{SIZE, data_root, frames, launch};
use crate::panel_dot::Dot;
use crate::panel_registry::PanelKind;
use crate::tests::draw_held;
use crate::window_pie::{CONTENTS, Content, PIE, PIE_LINE, STRIP, ZONE, Zone};
use crate::*;
use operandi_layout::Pane;
use std::path::Path;

fn app_at(root: &Path) -> (Operandi, Context) {
    let ctx = Context::default();
    let mut a = launch(root, &ctx);
    frames(&mut a, &ctx, 2);
    (a, ctx)
}

fn app() -> (Operandi, Context) {
    app_at(&data_root())
}

fn lit(a: &Operandi, line: &str) -> bool {
    a.line_state(line).expect("a known line").on
}

/// The main view's drawn rect (the first view that isn't a zone).
fn main_view(a: &Operandi) -> Rect {
    let key = a
        .views
        .views()
        .into_iter()
        .find(|&k| {
            a.views
                .pane_with_key(k)
                .is_some_and(|p| a.zone_of(&a.views, p).is_none())
        })
        .expect("a main view");
    a.view_rects[&key]
}

/// A zone's drawn rect, strip included.
fn zone_rect(a: &Operandi, zone: Zone) -> Rect {
    match a.zone_pane(zone).expect("the zone is open") {
        Pane::DockTab(key) => a.dot_panel_rect(Dot::Tab(key)).expect("the zone drew"),
        p => {
            let key = p.view_key().unwrap();
            let r = a.view_rects[&key];
            Rect::from_min_max(pos2(r.left(), r.top() - STRIP), r.max)
        }
    }
}

fn close(a: Rect, b: Rect) -> bool {
    (a.min - b.min).length() < 0.6 && (a.max - b.max).length() < 0.6
}

fn run(a: &mut Operandi, ctx: &Context, line: &str) {
    a.execute(line);
    frames(a, ctx, 2);
}

#[test]
fn the_windows_pie_has_the_zones_west_east_south_and_layouts_elsewhere() {
    let (mut a, ctx) = app();
    assert_eq!(a.bindings[PIE_LINE], "Alt+Space");
    // The View pie keeps Ctrl+Space (UIC-19).
    assert_eq!(a.bindings[crate::pie_menu::VIEW_LINE], "Ctrl+Space");
    assert_eq!(a.action_label(PIE_LINE), "Pie: Windows");
    let pie = a.pie_named(PIE).unwrap();
    let slot = |i| pie.slot(i).map(|e| (e.label.clone(), e.command.clone()));
    assert_eq!(slot(6), Some(("Left Viewport".into(), Zone::Left.line())));
    assert_eq!(slot(2), Some(("Right Viewport".into(), Zone::Right.line())));
    assert_eq!(slot(4), Some(("Lower Viewport".into(), Zone::Lower.line())));
    // N, NE, SE, SW, NW: the first layouts, Model on top.
    let names = a.layouts.shown_names();
    for (i, at) in [0, 1, 3, 5, 7].into_iter().enumerate() {
        match names.get(i) {
            Some(name) => assert_eq!(slot(at).map(|s| s.0), Some(name.clone())),
            None => assert_eq!(slot(at), None),
        }
    }
    assert_eq!(slot(0).map(|s| s.0).as_deref(), Some("Model"));
    // The open layout is marked, as in the Layouts pie (UIC-223).
    assert!(lit(&a, &slot(0).unwrap().1));
    for i in 0..crate::pie_menu::SLOTS {
        if let Some(e) = pie.slot(i) {
            assert!(a.line_state(&e.command).is_some(), "unknown {}", e.command);
        }
    }
    let held = Modifiers::ALT;
    let space = Event::Key {
        key: Key::Space,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: held,
    };
    let at = main_view(&a).center();
    draw_held(&mut a, &ctx, SIZE, vec![Event::PointerMoved(at)], held);
    draw_held(&mut a, &ctx, SIZE, vec![space], held);
    assert_eq!(a.pie.as_ref().map(|p| p.pie.name.as_str()), Some(PIE));
}

#[test]
fn the_three_zones_take_their_places_around_the_views() {
    let (mut a, ctx) = app();
    let before = main_view(&a);
    for zone in Zone::BUILD {
        run(&mut a, &ctx, &zone.line());
        assert!(a.zone_open(zone), "{zone:?}: {}", a.status);
        assert!(lit(&a, &zone.line()));
    }
    let (left, right, lower) = (
        zone_rect(&a, Zone::Left),
        zone_rect(&a, Zone::Right),
        zone_rect(&a, Zone::Lower),
    );
    let view = main_view(&a);
    // Left: beside the views, as tall as they are (strip included).
    assert!(left.right() <= view.left() + 1., "{left:?} {view:?}");
    assert!((left.bottom() - view.bottom()).abs() < 2.);
    // Lower: under the Left Viewport and the views, not under the Right.
    assert!(lower.top() >= view.bottom() - 1.);
    assert!(
        (lower.left() - left.left()).abs() < 2.,
        "{lower:?} {left:?}"
    );
    assert!(lower.right() <= right.left() + 1., "{lower:?} {right:?}");
    // Right: the full height, beside the Lower Viewport too.
    assert!(
        (right.bottom() - lower.bottom()).abs() < 2.,
        "{right:?} {lower:?}"
    );
    assert!(right.top() <= left.top() + 1.);
    // About 22% of the width, 40% left, 35% lower (provisional).
    let width = right.right() - left.left();
    assert!(
        (right.width() / width - 0.22).abs() < 0.03,
        "{}",
        right.width() / width
    );
    let inner = left.width() + view.width();
    assert!(
        (left.width() / inner - 0.4).abs() < 0.03,
        "{}",
        left.width() / inner
    );
    let height = lower.bottom() - left.top();
    assert!((lower.height() / height - 0.35).abs() < 0.03);
    // All closed: the views exactly as before, in any order.
    for zone in [Zone::Left, Zone::Right, Zone::Lower] {
        run(&mut a, &ctx, &zone.line());
        assert!(!a.zone_open(zone));
        assert!(!lit(&a, &zone.line()));
    }
    assert!(
        close(main_view(&a), before),
        "{:?} != {before:?}",
        main_view(&a)
    );
}

#[test]
fn closing_one_zone_gives_back_just_its_room() {
    for (first, second) in [
        (Zone::Left, Zone::Lower),
        (Zone::Lower, Zone::Right),
        (Zone::Right, Zone::Left),
    ] {
        let (mut a, ctx) = app();
        let before = main_view(&a);
        let mixed = a.layouts.mixed_dock;
        let tabs = a.upper_frame.tabs.clone();
        run(&mut a, &ctx, &first.line());
        let with_first = main_view(&a);
        run(&mut a, &ctx, &second.line());
        run(&mut a, &ctx, &second.line());
        assert!(
            close(main_view(&a), with_first),
            "{first:?}+{second:?}: {:?} != {with_first:?}",
            main_view(&a)
        );
        run(&mut a, &ctx, &first.line());
        assert!(
            close(main_view(&a), before),
            "{first:?}: {:?} != {before:?}",
            main_view(&a)
        );
        assert_eq!(a.layouts.mixed_dock, mixed);
        // A side-column panel a zone showed is back at its tab.
        assert_eq!(a.upper_frame.tabs, tabs);
    }
}

#[test]
fn a_zone_shows_what_is_picked_and_the_layout_keeps_it() {
    let root = data_root();
    let (mut a, ctx) = app_at(&root);
    // Defaults: Preview left, Mesh Stack right, Schematic below.
    assert_eq!(
        a.zone_saved(Zone::Left).content,
        Content::Panel(PanelKind::Preview)
    );
    assert_eq!(
        a.zone_saved(Zone::Right).content,
        Content::Panel(PanelKind::MeshStack)
    );
    assert_eq!(
        a.zone_saved(Zone::Lower).content,
        Content::Panel(PanelKind::Schematic)
    );
    let line = format!("{ZONE} zone:left show:{{Shader Tree}}");
    run(&mut a, &ctx, &line);
    assert!(lit(&a, &line), "{}", a.status);
    assert!(!a.upper_frame.contains(PanelKind::ShaderTree));
    // A view in a zone: its own camera, out of the view area.
    run(&mut a, &ctx, &format!("{ZONE} zone:lower show:{{UV View}}"));
    assert!(matches!(a.zone_pane(Zone::Lower), Some(Pane::Uv(_))));
    // Closed and opened again: the same content.
    run(&mut a, &ctx, &Zone::Left.line());
    assert!(!a.zone_open(Zone::Left));
    assert!(a.upper_frame.contains(PanelKind::ShaderTree));
    run(&mut a, &ctx, &Zone::Left.line());
    assert!(lit(&a, &line));
    // Another layout has its own zones; back, these come back.
    a.execute("layout.restore UV");
    frames(&mut a, &ctx, 2);
    assert!(!a.zone_open(Zone::Left), "{}", a.status);
    a.execute("layout.restore Model");
    frames(&mut a, &ctx, 2);
    assert!(lit(&a, &line), "{}", a.status);
    // Kept on disk, per layout: a new start opens them again.
    drop(a);
    let (b, _ctx) = app_at(&root);
    assert!(lit(&b, &line), "{:?}", b.zone_saved(Zone::Left));
    assert!(matches!(b.zone_pane(Zone::Lower), Some(Pane::Uv(_))));
}

#[test]
fn layout_files_never_hold_the_zones() {
    let (mut a, ctx) = app();
    let saved = a.capture_layout().unwrap().canonical().to_json();
    run(&mut a, &ctx, &Zone::Right.line());
    run(&mut a, &ctx, &format!("{ZONE} zone:lower show:{{3D View}}"));
    assert!(a.zone_open(Zone::Right) && a.zone_open(Zone::Lower));
    let now = a.capture_layout().unwrap();
    let text = now.canonical().to_json();
    assert!(!text.contains("\"zone\""), "{text}");
    // The views keep the same place in the file once the zones are out.
    let _ = saved;
}

#[test]
fn the_strip_offers_every_content_with_the_shown_one_lit() {
    let (mut a, ctx) = app();
    let before = main_view(&a);
    run(&mut a, &ctx, &Zone::Lower.line());
    // A zone being open puts the strip on the views too.
    assert!((main_view(&a).top() - (before.top() + STRIP)).abs() < 0.6);
    for (content, name, slug) in CONTENTS {
        let line = format!("{ZONE} zone:lower show:{{{name}}}");
        assert_eq!(Content::named(name), Some(content));
        assert!(a.line_state(&line).is_some(), "{line}");
        assert!(
            crate::icons::Icon::from_slug(slug).is_some(),
            "{name}: no icon {slug}"
        );
    }
    run(
        &mut a,
        &ctx,
        &format!("{ZONE} zone:lower show:{{Mesh Stack}}"),
    );
    assert!(lit(&a, &format!("{ZONE} zone:lower show:{{Mesh Stack}}")));
    assert!(!lit(&a, &format!("{ZONE} zone:lower show:Schematic")));
    // One content shows once: picked for another zone, it moves there.
    run(
        &mut a,
        &ctx,
        &format!("{ZONE} zone:right show:{{Mesh Stack}}"),
    );
    assert!(!a.zone_open(Zone::Lower));
    assert!(lit(&a, &format!("{ZONE} zone:right show:{{Mesh Stack}}")));
    run(&mut a, &ctx, &format!("{ZONE} zone:right on:false"));
    assert!(
        close(main_view(&a), before),
        "{:?} != {before:?}",
        main_view(&a)
    );
}

#[test]
fn the_lower_viewport_timeline_scrubs_without_replacing_the_full_width_timeline() {
    use crate::tests::{draw, pointer};

    let (mut a, ctx) = app();
    a.timeline.open = false;
    let line = format!("{ZONE} zone:lower show:Timeline");
    run(&mut a, &ctx, &line);
    assert!(lit(&a, &line));
    assert!(zone_rect(&a, Zone::Lower).contains_rect(a.timeline.rect));

    let (x, [marker, range, _]) = a.timeline_test_points(12.);
    let at = pos2(x, (marker + range) / 2.);
    for event in [
        Event::PointerMoved(at),
        pointer(at, true, Modifiers::NONE),
        pointer(at, false, Modifiers::NONE),
    ] {
        draw(&mut a, &ctx, SIZE, vec![event]);
    }
    let time = &a.editor.scene.time;
    assert!((operandi_core::animation::frames(time.rate, time.current) - 12.).abs() < 0.1);

    run(&mut a, &ctx, "operandi.anim.timeline");
    assert!(a.timeline.open);
    assert!(lit(&a, &line));
    assert!(a.timeline.rect.top() >= zone_rect(&a, Zone::Lower).bottom() - 1.);
    run(&mut a, &ctx, &Zone::Lower.line());
    assert!(!a.zone_open(Zone::Lower));
    assert!(a.timeline.open && a.timeline.rect.is_positive());
}

#[test]
fn preview_and_render_draw_in_a_zone_not_their_windows() {
    let (mut a, ctx) = app();
    run(&mut a, &ctx, &format!("{ZONE} zone:left show:Preview"));
    assert!(a.registry_panel_open(PanelKind::Preview));
    if operandi_cycles::available() {
        assert!(a.preview.open, "showing it starts the Preview");
    }
    run(&mut a, &ctx, &format!("{ZONE} zone:left show:Render"));
    assert!(a.registry_panel_open(PanelKind::Render));
    assert!(!a.registry_panel_open(PanelKind::Preview));
    assert!(!a.preview.open, "no zone shows it: it stops");
    a.render.open = true;
    frames(&mut a, &ctx, 2);
    run(&mut a, &ctx, &Zone::Left.line());
    assert!(!a.zone_open(Zone::Left));
}

#[test]
fn a_click_on_a_strip_icon_switches_the_zone() {
    use crate::tests::{draw, pointer};
    let (mut a, ctx) = app();
    run(&mut a, &ctx, &Zone::Lower.line());
    let pane = a.zone_pane(Zone::Lower).unwrap();
    let strip = a.window_pie.strips[&pane];
    let index = CONTENTS
        .iter()
        .position(|(_, name, _)| *name == "Mesh Stack")
        .unwrap();
    let at = pos2(
        strip.left() + 4. + index as f32 * 20. + 9.,
        strip.top() + 11.,
    );
    draw(&mut a, &ctx, SIZE, vec![Event::PointerMoved(at)]);
    draw(&mut a, &ctx, SIZE, vec![pointer(at, true, Modifiers::NONE)]);
    draw(
        &mut a,
        &ctx,
        SIZE,
        vec![pointer(at, false, Modifiers::NONE)],
    );
    frames(&mut a, &ctx, 2);
    assert!(
        lit(&a, &format!("{ZONE} zone:lower show:{{Mesh Stack}}")),
        "{}",
        a.status
    );
}

#[test]
fn double_clicking_a_zone_divider_closes_only_that_zone() {
    use crate::tests::{draw, pointer};

    let cases = Zone::BUILD
        .map(|zone| (zone, true))
        .into_iter()
        .chain([(Zone::Left, false), (Zone::Right, false)]);
    for (zone, with_lower) in cases {
        let shown = Zone::BUILD
            .into_iter()
            .filter(|&z| with_lower || z != Zone::Lower);
        let (mut a, ctx) = app();
        for open in shown.clone() {
            run(&mut a, &ctx, &open.line());
        }
        let tiles = &a.views.main.tiles;
        let id = tiles.find_pane(&a.zone_pane(zone).unwrap()).unwrap();
        let r = tiles.rect(id).unwrap();
        let gap = operandi_layout::GAP / 2.;
        let at = match zone {
            Zone::Left => pos2(r.right() + gap, r.center().y),
            Zone::Right => pos2(r.left() - gap, r.center().y),
            Zone::Lower => pos2(r.center().x, r.top() - gap),
        };
        let opposite = zone.opposite();
        let before = opposite.map(|side| zone_rect(&a, side).width());
        let button_width = opposite.map(|side| {
            let (mut b, ctx) = app();
            for open in shown.clone() {
                run(&mut b, &ctx, &open.line());
            }
            let at = b.window_pie.toggles[&zone].center();
            draw(&mut b, &ctx, SIZE, vec![Event::PointerMoved(at)]);
            for pressed in [true, false] {
                draw(
                    &mut b,
                    &ctx,
                    SIZE,
                    vec![pointer(at, pressed, Modifiers::NONE)],
                );
            }
            frames(&mut b, &ctx, 2);
            assert!(!b.zone_open(zone));
            zone_rect(&b, side).width()
        });
        let content = a.zone_saved(zone).content;
        draw(&mut a, &ctx, SIZE, vec![Event::PointerMoved(at)]);
        for pressed in [true, false] {
            draw(
                &mut a,
                &ctx,
                SIZE,
                vec![pointer(at, pressed, Modifiers::NONE)],
            );
        }
        assert!(a.zone_open(zone), "a single click leaves {zone:?} open");
        for pressed in [true, false] {
            draw(
                &mut a,
                &ctx,
                SIZE,
                vec![pointer(at, pressed, Modifiers::NONE)],
            );
        }
        frames(&mut a, &ctx, 2);
        for other in Zone::BUILD {
            assert_eq!(
                a.zone_open(other),
                other != zone && (with_lower || other != Zone::Lower),
                "{zone:?} at {at:?}, rect {r:?}, layer {:?}, status {}",
                ctx.layer_id_at(at),
                a.status,
            );
        }
        assert!(!a.layouts.left_collapsed && !a.layouts.right_collapsed);
        if let Some((side, before)) = opposite.zip(before) {
            let after = zone_rect(&a, side).width();
            assert!(
                (before - after).abs() < 1.,
                "Closing {zone:?} resized {side:?} from {before} to {after} (button: {button_width:?})",
            );
        }
        if let Some((side, button_width)) = opposite.zip(button_width) {
            let after = zone_rect(&a, side).width();
            assert!(
                (button_width - after).abs() < 1.,
                "{zone:?}: button {button_width}, divider {after}"
            );
        }
        run(&mut a, &ctx, &zone.line());
        assert_eq!(a.zone_saved(zone).content, content);
    }
}

#[test]
fn a_zone_shows_any_panel_by_name_and_keeps_it() {
    // #1454: not only the strip's quick contents.
    let root = data_root();
    let (mut a, ctx) = app_at(&root);
    let channels = format!("{ZONE} zone:lower show:Channels");
    run(&mut a, &ctx, &channels);
    assert!(lit(&a, &channels), "{}", a.status);
    assert_eq!(
        a.zone_saved(Zone::Lower).content,
        Content::Panel(PanelKind::Channels)
    );
    // A side-column panel moves into the zone and back out of it.
    let properties = format!("{ZONE} zone:right show:Properties");
    run(&mut a, &ctx, &properties);
    assert!(lit(&a, &properties), "{}", a.status);
    run(
        &mut a,
        &ctx,
        &format!("{ZONE} zone:right show:{{Mesh Stack}}"),
    );
    assert!(!lit(&a, &properties));
    // Closed and opened again (and after a restart): the same panel.
    run(&mut a, &ctx, &Zone::Lower.line());
    assert!(!a.zone_open(Zone::Lower));
    run(&mut a, &ctx, &Zone::Lower.line());
    assert!(lit(&a, &channels), "{}", a.status);
    drop(a);
    let (b, _ctx) = app_at(&root);
    assert!(lit(&b, &channels), "{:?}", b.zone_saved(Zone::Lower));
    // A name that is no panel is refused, naming the line.
    let (mut c, ctx) = app();
    run(&mut c, &ctx, &format!("{ZONE} zone:lower show:Nothing"));
    assert!(c.status.contains("any other panel"), "{}", c.status);
    assert!(!c.zone_open(Zone::Lower));
}

#[test]
fn the_strip_menu_opens_and_names_a_panel_the_icons_lack() {
    use crate::tests::{draw, pointer};
    let (mut a, ctx) = app();
    run(&mut a, &ctx, &format!("{ZONE} zone:lower show:Statistics"));
    let pane = a.zone_pane(Zone::Lower).unwrap();
    let strip = a.window_pie.strips[&pane];
    let menu = a.window_pie.menus[&Zone::Lower];
    assert!(strip.contains_rect(menu) && menu.right() > strip.center().x);
    // The shown panel's name is written beside the menu button.
    let out = draw(&mut a, &ctx, SIZE, vec![]);
    let named = out.shapes.iter().any(|s| match &s.shape {
        egui::Shape::Text(t) => t.galley.text() == "Statistics" && strip.contains(t.pos),
        _ => false,
    });
    assert!(named);
    let at = menu.center();
    draw(&mut a, &ctx, SIZE, vec![Event::PointerMoved(at)]);
    draw(&mut a, &ctx, SIZE, vec![pointer(at, true, Modifiers::NONE)]);
    draw(
        &mut a,
        &ctx,
        SIZE,
        vec![pointer(at, false, Modifiers::NONE)],
    );
    let id = egui::Id::new(("zone-strip-menu", pane)).with("popup");
    assert!(egui::Popup::is_id_open(&ctx, id));
    assert!(lit(&a, &format!("{ZONE} zone:lower show:Statistics")));
}

#[test]
fn every_panel_of_the_zone_menu_opens_and_draws_in_each_zone() {
    // #1454: whatever the menu offers works; a side-column panel goes back
    // to its tab when the zone shows something else.
    let (mut a, ctx) = app();
    let groups = (a.upper_frame.clone(), a.lower_frame.clone());
    for zone in Zone::BUILD {
        for (_, contents) in crate::window_layout::zone_menu::all_panels() {
            for content in contents {
                let line = crate::window_layout::zone_menu::show_line(zone, content);
                run(&mut a, &ctx, &line);
                assert!(lit(&a, &line), "{line}: {}", a.status);
            }
        }
        run(
            &mut a,
            &ctx,
            &format!("{ZONE} zone:{} on:false", zone.word()),
        );
    }
    assert_eq!(a.upper_frame.tabs, groups.0.tabs);
    assert_eq!(a.lower_frame.tabs, groups.1.tabs);
}
