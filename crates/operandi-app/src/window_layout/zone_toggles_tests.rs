//! The top bar's zone toggles (#809, zone_toggles.rs): always at the bar's
//! right end, a click opens and closes its zone, lit while it is open.
use crate::layouts_tests::{SIZE, data_root, frames, launch};
use crate::tests::{draw, key};
use crate::window_layout::zone_toggles::ORDER;
use crate::window_pie::{ZONE, Zone};
use crate::*;

fn app() -> (Operandi, Context) {
    let ctx = Context::default();
    let mut a = launch(&data_root(), &ctx);
    frames(&mut a, &ctx, 2);
    (a, ctx)
}

fn pointer(at: Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    }
}

/// Press and release at `at`, hovering first, as a hand would.
fn click_at(a: &mut Operandi, ctx: &Context, at: Pos2) {
    click_in(a, ctx, SIZE, at);
    frames(a, ctx, 2);
}

fn click_in(a: &mut Operandi, ctx: &Context, size: Vec2, at: Pos2) {
    draw(a, ctx, size, vec![Event::PointerMoved(at)]);
    draw(a, ctx, size, vec![pointer(at, true)]);
    draw(a, ctx, size, vec![pointer(at, false)]);
}

fn open(a: &Operandi, zone: Zone) -> bool {
    a.zone_pane(zone).is_some()
}

#[test]
fn the_toggles_sit_at_the_top_bars_right_end_in_zone_order() {
    let (a, _ctx) = app();
    let logo = a.layouts.logo_rect.expect("the top bar drew");
    let rects: Vec<Rect> = ORDER.iter().map(|z| a.window_pie.toggles[z]).collect();
    for pair in rects.windows(2) {
        assert!(pair[0].right() <= pair[1].left(), "{rects:?}");
    }
    for r in &rects {
        assert!(r.left() > logo.right());
        assert!(r.right() <= SIZE.x);
        assert!(
            (r.center().y - logo.center().y).abs() < 2.,
            "{r:?} {logo:?}"
        );
    }
    // The last one ends near the window's right edge.
    assert!(SIZE.x - rects[2].right() < 24., "{rects:?}");
}

#[test]
fn every_toggle_is_clickable_at_the_minimum_width_with_in_window_menus() {
    let (mut a, ctx) = app();
    a.menus_in_system_bar = false;
    // A long Undo label used to wrap the top bar and crowd out toolbox tabs.
    let mark = a.editor.history_mark();
    a.run(Command::NewMesh);
    let label = "Rebuild the front and side panels of the cabinet ".repeat(3);
    operandi_core::command_exec::fold_steps(&mut a.editor, mark, &label);
    a.run(Command::NewMesh);
    a.run(Command::Undo);
    assert_eq!(
        a.editor.history_eligibility(HistoryAction::Undo).label,
        Some(label.as_str())
    );
    assert!(
        a.editor
            .history_eligibility(HistoryAction::Redo)
            .is_available()
    );
    let size: Vec2 = crate::window_layout::window_state::MIN_SIZE.into();
    let screen = Rect::from_min_size(Pos2::ZERO, size);
    draw(&mut a, &ctx, size, vec![]);
    draw(&mut a, &ctx, size, vec![]);
    assert!(a.layouts.menu_bar_rect.is_some());
    for zone in ORDER {
        let rect = a.window_pie.toggles[&zone];
        assert!(screen.contains_rect(rect), "{zone:?}: {rect:?}");
        let was = open(&a, zone);
        click_in(&mut a, &ctx, size, rect.center());
        assert_eq!(open(&a, zone), !was, "{zone:?}");
    }
}

#[test]
fn a_toggle_restores_the_saved_zones_content_after_relaunch() {
    let root = data_root();
    let ctx = Context::default();
    let mut a = launch(&root, &ctx);
    let zone = Zone::Right;
    let show = format!("{} show:{{Shader Tree}}", zone.line());
    a.execute(&show);
    frames(&mut a, &ctx, 2);
    assert!(a.line_state(&show).unwrap().on);
    let at = a.window_pie.toggles[&zone].center();
    click_at(&mut a, &ctx, at);
    assert!(!open(&a, zone));
    drop(a);

    let ctx = Context::default();
    let mut a = launch(&root, &ctx);
    frames(&mut a, &ctx, 2);
    assert!(!open(&a, zone));
    let at = a.window_pie.toggles[&zone].center();
    click_at(&mut a, &ctx, at);
    assert!(a.line_state(&show).unwrap().on);
}

fn zone_tip_shape(shape: &egui::Shape) -> Option<&str> {
    match shape {
        egui::Shape::Text(text) if text.galley.text().contains("Shows or hides it") => {
            Some(text.galley.text())
        }
        egui::Shape::Vec(shapes) => shapes.iter().find_map(zone_tip_shape),
        _ => None,
    }
}

fn tooltip_text(a: &mut Operandi, ctx: &Context, zone: Zone) -> String {
    let at = a.window_pie.toggles[&zone].center();
    // Allow egui to lay out the tooltip before inspecting the painted text.
    let mut out = draw(a, ctx, SIZE, vec![Event::PointerMoved(at)]);
    for _ in 0..3 {
        out = draw(a, ctx, SIZE, vec![]);
    }
    out.shapes
        .iter()
        .find_map(|shape| zone_tip_shape(&shape.shape))
        .expect("zone tooltip")
        .to_owned()
}

#[test]
fn a_zone_tooltip_uses_the_live_extra_key_map_for_its_own_command() {
    let (mut a, ctx) = app();
    ctx.style_mut(|s| {
        s.interaction.tooltip_delay = 0.;
        s.interaction.show_tooltips_only_when_still = false;
    });
    a.input_preferences.options.tooltip_delay = 0.;
    let zone = Zone::Lower;
    let line = zone.line();
    let chord = "Ctrl+Alt+Shift+K";
    let shown = input::display_chord(chord);
    a.execute(&format!("operandi.key.bind key:{chord} command:{{{line}}}"));
    assert!(!a.bindings.contains_key(&line));
    assert!(a.global_keys.extras.iter().any(|b| b.command == line));
    let tip = tooltip_text(&mut a, &ctx, zone);
    assert!(tip.contains(zone.title()) && tip.contains(&shown), "{tip}");
    let other_tip = tooltip_text(&mut a, &ctx, Zone::Right);
    assert!(!other_tip.contains(&shown), "{other_tip}");
    a.execute(&format!(
        "operandi.key.unbind key:{chord} command:{{{line}}}"
    ));
    let tip = tooltip_text(&mut a, &ctx, zone);
    assert!(!tip.contains(&shown), "{tip}");
}

#[test]
fn f1_and_a_click_open_zone_help_without_toggling_the_zone() {
    let (mut a, ctx) = app();
    for zone in ORDER {
        let was = open(&a, zone);
        draw(&mut a, &ctx, SIZE, vec![key(Key::F1)]);
        let mut release = key(Key::F1);
        if let Event::Key { pressed, .. } = &mut release {
            *pressed = false;
        }
        draw(&mut a, &ctx, SIZE, vec![release]);
        assert!(a.help_mode.on);
        let at = a.window_pie.toggles[&zone].center();
        click_at(&mut a, &ctx, at);
        assert_eq!(a.opened_url.take(), Some(crate::help_mode::help_url(ZONE)));
        assert_eq!(open(&a, zone), was, "{zone:?}");
        assert!(!a.help_mode.on);
    }
}

#[test]
fn a_click_opens_and_closes_each_zone_and_the_toggles_stay() {
    let (mut a, ctx) = app();
    for zone in ORDER {
        let was = open(&a, zone);
        let at = a.window_pie.toggles[&zone].center();
        click_at(&mut a, &ctx, at);
        assert_eq!(open(&a, zone), !was, "{zone:?}");
        assert_eq!(a.line_state(&zone.line()).unwrap().on, !was);
        let at = a.window_pie.toggles[&zone].center();
        click_at(&mut a, &ctx, at);
        assert_eq!(open(&a, zone), was, "{zone:?}");
    }
    // Every zone hidden: the toggles are still drawn, and bring one back.
    for zone in ORDER {
        a.execute(&format!("{} on:false", zone.line()));
    }
    a.window_pie.toggles.clear();
    frames(&mut a, &ctx, 2);
    assert!(ORDER.iter().all(|z| !open(&a, *z)));
    assert_eq!(a.window_pie.toggles.len(), 3);
    let at = a.window_pie.toggles[&Zone::Right].center();
    click_at(&mut a, &ctx, at);
    assert!(open(&a, Zone::Right));
}

#[test]
fn the_toggles_need_no_undo_step() {
    let (mut a, ctx) = app();
    let history = a
        .editor
        .history_eligibility(HistoryAction::Undo)
        .label
        .map(|l| l.to_string());
    let at = a.window_pie.toggles[&Zone::Left].center();
    click_at(&mut a, &ctx, at);
    assert_eq!(
        a.editor
            .history_eligibility(HistoryAction::Undo)
            .label
            .map(|l| l.to_string()),
        history
    );
}

/// Press and release keypad (or main-row) `digit` with `modifiers`.
fn digit_press(a: &mut Operandi, ctx: &Context, digit: u8, keypad: bool, modifiers: Modifiers) {
    let key = Key::from_name(&digit.to_string()).unwrap();
    for pressed in [true, false] {
        a.native_numbers = vec![native::NumberKey {
            digit,
            keypad,
            pressed,
        }];
        let event = Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers,
        };
        draw(a, ctx, SIZE, vec![event]);
    }
    frames(a, ctx, 2);
}

/// Jason 2026-12-15: Cmd+keypad 4 / 2 / 6 (Ctrl off macOS) show and hide
/// the Left, Lower and Right zones like their buttons; the main row's
/// Cmd+4/2/6 keep their own jobs, and the tooltip names the key (UIC-04).
#[test]
fn cmd_keypad_4_2_6_toggle_the_left_lower_and_right_zones() {
    use crate::input_devices::key_dispatch::KeyPress;
    let (mut a, ctx) = app();
    let cmd = input::chord("Cmd+Numpad4").unwrap().0;
    for (zone, digit) in [(Zone::Left, 4), (Zone::Lower, 2), (Zone::Right, 6)] {
        // The main row's key (a pie off macOS) never runs the zone line.
        let scope = a.key_scope(&ctx);
        let main_row = KeyPress {
            key: Key::from_name(&digit.to_string()).unwrap(),
            modifiers: cmd,
            digit: true,
            location: Some(false),
        };
        let commands = a.key_event_commands(&scope, main_row);
        assert!(!commands.contains(&zone.line()), "{zone:?}: {commands:?}");
        let was = open(&a, zone);
        digit_press(&mut a, &ctx, digit, true, cmd);
        assert_eq!(open(&a, zone), !was, "{zone:?}: {}", a.status);
        digit_press(&mut a, &ctx, digit, true, cmd);
        assert_eq!(open(&a, zone), was, "{zone:?}: {}", a.status);
    }
    ctx.style_mut(|s| {
        s.interaction.tooltip_delay = 0.;
        s.interaction.show_tooltips_only_when_still = false;
    });
    a.input_preferences.options.tooltip_delay = 0.;
    let tip = tooltip_text(&mut a, &ctx, Zone::Left);
    assert!(tip.contains(&input::display_chord("Cmd+Numpad4")), "{tip}");
}

fn secondary(at: Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos: at,
        button: PointerButton::Secondary,
        pressed,
        modifiers: Modifiers::NONE,
    }
}

/// Where a menu entry reading `name` was painted this frame (the popup
/// paints last).
fn entry_at(out: &egui::FullOutput, name: &str) -> Option<Pos2> {
    out.shapes.iter().rev().find_map(|s| match &s.shape {
        egui::Shape::Text(t) if t.galley.text() == name => Some(t.visual_bounding_rect().center()),
        _ => None,
    })
}

#[test]
fn a_right_click_on_a_toggle_lists_what_its_zone_shows_and_a_pick_opens_it() {
    // #1454: the zone's content is picked from outside the zone (UIC-25).
    let (mut a, ctx) = app();
    let zone = Zone::Lower;
    let was = open(&a, zone);
    let at = a.window_pie.toggles[&zone].center();
    draw(&mut a, &ctx, SIZE, vec![Event::PointerMoved(at)]);
    draw(&mut a, &ctx, SIZE, vec![secondary(at, true)]);
    draw(&mut a, &ctx, SIZE, vec![secondary(at, false)]);
    let out = draw(&mut a, &ctx, SIZE, vec![]);
    // A right-click doesn't toggle the zone.
    assert_eq!(open(&a, zone), was);
    assert!(egui::Popup::is_id_open(
        &ctx,
        Id::new(("zone-toggle-list", zone.word()))
    ));
    assert!(entry_at(&out, "All Panels").is_some());
    let pick = entry_at(&out, "Mesh Stack").expect("the quick contents are listed");
    click_at(&mut a, &ctx, pick);
    let line = format!("{ZONE} zone:lower show:{{Mesh Stack}}");
    assert!(a.line_state(&line).unwrap().on, "{}", a.status);
}
