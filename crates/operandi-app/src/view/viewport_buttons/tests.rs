//! Tests for the 3D view header's buttons.
use super::*;
use crate::tests::{box_app, draw, key, pointer};
use operandi_layout::Pane;

const SIZE: Vec2 = vec2(1440., 900.);

fn click(a: &mut Operandi, ctx: &Context, at: Pos2) {
    draw(a, ctx, SIZE, vec![Event::PointerMoved(at)]);
    draw(a, ctx, SIZE, vec![pointer(at, true, Modifiers::NONE)]);
    draw(a, ctx, SIZE, vec![pointer(at, false, Modifiers::NONE)]);
    draw(a, ctx, SIZE, vec![]);
}

fn click_held(a: &mut Operandi, ctx: &Context, at: Pos2, held: Modifiers) {
    crate::tests::draw_held(a, ctx, SIZE, vec![Event::PointerMoved(at)], held);
    crate::tests::draw_held(a, ctx, SIZE, vec![pointer(at, true, held)], held);
    crate::tests::draw_held(a, ctx, SIZE, vec![pointer(at, false, held)], held);
    draw(a, ctx, SIZE, vec![]);
}

fn transparency_rect(a: &Operandi, view: u32) -> Rect {
    a.corner.rects[&(view, Corner::Transparency)]
}

fn history_lines(a: &Operandi) -> Vec<String> {
    a.history
        .log
        .records
        .iter()
        .map(|r| r.line.clone())
        .collect()
}

fn toggle_rect(a: &Operandi, view: u32, toggle: ViewToggle) -> Rect {
    a.corner.rects[&(view, Corner::Toggle(toggle))]
}

fn active_mode(a: &Operandi) -> TransparencyMode {
    a.display.settings.active.transparency.mode
}

fn inactive_mode(a: &Operandi) -> TransparencyMode {
    a.display.settings.inactive.transparency.mode
}

/// Press at `at` and hold it (no movement) past the hold time.
fn hold(a: &mut Operandi, ctx: &Context, at: Pos2, held: Modifiers) {
    crate::tests::draw_held(a, ctx, SIZE, vec![Event::PointerMoved(at)], held);
    crate::tests::draw_held(a, ctx, SIZE, vec![pointer(at, true, held)], held);
    for _ in 0..30 {
        crate::tests::draw_held(a, ctx, SIZE, vec![], held);
    }
}

fn entry(a: &Operandi, mode: TransparencyMode) -> Rect {
    let list = a
        .corner
        .transparency_list
        .as_ref()
        .expect("the list is open");
    list.entries.iter().find(|(m, _)| *m == mode).unwrap().1
}

#[test]
fn ht01_one_transparency_button_a_separator_then_three_toggles() {
    let (a, _ctx) = one_view();
    let rects: Vec<Rect> = [transparency_rect(&a, 0)]
        .into_iter()
        .chain(ViewToggle::ALL.iter().map(|&t| toggle_rect(&a, 0, t)))
        .chain([a.corner.rects[&(0, Corner::Pan)]])
        .collect();
    assert!(rects.windows(2).all(|w| w[0].right() <= w[1].left()));
    // HT-2: the separator's gap is wider than the toggles' own.
    let separator = rects[1].left() - rects[0].right();
    let between = rects[2].left() - rects[1].right();
    assert!(separator >= 2. * SEPARATOR_GAP, "{separator}");
    assert!((between - GAP).abs() < 0.5, "{between}");
    // N17: at the left, beside the view and Display menus.
    assert!(rects[3].right() < SIZE.x / 2., "{rects:?}");
    // Fresh view: Normal, unlit; Locators on, the other two off.
    assert_eq!(active_mode(&a), TransparencyMode::Normal);
    assert!(a.line_state("view3d.showLocators").unwrap().on);
    assert!(!a.line_state("view3d.inactiveInvisible").unwrap().on);
    assert!(!a.line_state("view3d.sameAsActive").unwrap().on);
}

#[test]
fn ht02_quick_click_toggles_normal_and_x_ray() {
    // HT-02, and XR-01's X-Ray on the active meshes only.
    let (mut a, ctx) = one_view();
    a.display.settings.active.style = view_display::Style::Advanced;
    draw(&mut a, &ctx, SIZE, vec![]);
    let at = transparency_rect(&a, 0).center();
    click(&mut a, &ctx, at);
    assert_eq!(active_mode(&a), TransparencyMode::XRay);
    assert_eq!(inactive_mode(&a), TransparencyMode::Normal);
    assert!(
        a.corner.transparency_list.is_none(),
        "a click opens no list"
    );
    // Past a double-click's time, so the second is its own click.
    for _ in 0..30 {
        draw(&mut a, &ctx, SIZE, vec![]);
    }
    click(&mut a, &ctx, at);
    assert_eq!(active_mode(&a), TransparencyMode::Normal);
}

#[test]
fn ht03_hold_opens_the_list_and_the_click_remembers_the_pick() {
    let (mut a, ctx) = one_view();
    let at = transparency_rect(&a, 0).center();
    hold(&mut a, &ctx, at, Modifiers::NONE);
    assert!(
        a.corner.transparency_list.is_some(),
        "a hold opens the list"
    );
    // Letting go on the button keeps it open, changes nothing.
    draw(
        &mut a,
        &ctx,
        SIZE,
        vec![pointer(at, false, Modifiers::NONE)],
    );
    draw(&mut a, &ctx, SIZE, vec![]);
    assert!(a.corner.transparency_list.is_some());
    assert_eq!(active_mode(&a), TransparencyMode::Normal);
    let ghost = entry(&a, TransparencyMode::Ghost).center();
    click(&mut a, &ctx, ghost);
    assert_eq!(active_mode(&a), TransparencyMode::Ghost);
    assert!(a.corner.transparency_list.is_none(), "a pick closes it");
    for _ in 0..30 {
        draw(&mut a, &ctx, SIZE, vec![]);
    }
    click(&mut a, &ctx, at);
    assert_eq!(active_mode(&a), TransparencyMode::Normal);
    for _ in 0..30 {
        draw(&mut a, &ctx, SIZE, vec![]);
    }
    click(&mut a, &ctx, at);
    assert_eq!(active_mode(&a), TransparencyMode::Ghost, "it remembers");
}

#[test]
fn ht03_hold_slide_release_picks() {
    let (mut a, ctx) = one_view();
    let at = transparency_rect(&a, 0).center();
    hold(&mut a, &ctx, at, Modifiers::NONE);
    let xray = entry(&a, TransparencyMode::XRay).center();
    draw(&mut a, &ctx, SIZE, vec![Event::PointerMoved(xray)]);
    draw(
        &mut a,
        &ctx,
        SIZE,
        vec![pointer(xray, false, Modifiers::NONE)],
    );
    draw(&mut a, &ctx, SIZE, vec![]);
    assert_eq!(active_mode(&a), TransparencyMode::XRay);
    assert!(a.corner.transparency_list.is_none());
}

#[test]
fn ht04_right_click_opens_the_list_and_away_or_esc_closes_it() {
    let (mut a, ctx) = one_view();
    let at = transparency_rect(&a, 0).center();
    let right = |at: Pos2, pressed: bool| Event::PointerButton {
        pos: at,
        pressed,
        modifiers: Modifiers::NONE,
        button: PointerButton::Secondary,
    };
    draw(&mut a, &ctx, SIZE, vec![Event::PointerMoved(at)]);
    draw(&mut a, &ctx, SIZE, vec![right(at, true)]);
    draw(&mut a, &ctx, SIZE, vec![right(at, false)]);
    draw(&mut a, &ctx, SIZE, vec![]);
    assert!(a.corner.transparency_list.is_some());
    assert_eq!(active_mode(&a), TransparencyMode::Normal);
    draw(&mut a, &ctx, SIZE, vec![key(Key::Escape)]);
    assert!(a.corner.transparency_list.is_none(), "Esc closes it");
    draw(&mut a, &ctx, SIZE, vec![right(at, true)]);
    draw(&mut a, &ctx, SIZE, vec![right(at, false)]);
    draw(&mut a, &ctx, SIZE, vec![]);
    assert!(a.corner.transparency_list.is_some());
    let away = pos2(SIZE.x / 2., SIZE.y / 2.);
    click(&mut a, &ctx, away);
    assert!(
        a.corner.transparency_list.is_none(),
        "a press away closes it"
    );
    assert_eq!(active_mode(&a), TransparencyMode::Normal, "no change");
}

#[test]
fn ht05_alt_works_on_the_inactive_meshes() {
    // XR-02 / HT-05.
    let (mut a, ctx) = one_view();
    let at = transparency_rect(&a, 0).center();
    hold(&mut a, &ctx, at, Modifiers::ALT);
    crate::tests::draw_held(
        &mut a,
        &ctx,
        SIZE,
        vec![pointer(at, false, Modifiers::ALT)],
        Modifiers::ALT,
    );
    let xray = entry(&a, TransparencyMode::XRay).center();
    click_held(&mut a, &ctx, xray, Modifiers::ALT);
    assert_eq!(inactive_mode(&a), TransparencyMode::XRay);
    assert_eq!(
        active_mode(&a),
        TransparencyMode::Normal,
        "the glyph's mode"
    );
    assert!(a.status.contains("Inactive"), "{}", a.status);
    // Alt+click toggles the inactive meshes back to Normal.
    for _ in 0..30 {
        draw(&mut a, &ctx, SIZE, vec![]);
    }
    click_held(&mut a, &ctx, at, Modifiers::ALT);
    assert_eq!(inactive_mode(&a), TransparencyMode::Normal);
    assert_eq!(active_mode(&a), TransparencyMode::Normal);
}

#[test]
fn ht06_wireframe_greys_transparency_and_toggles_still_work() {
    // XR-03: a click changes nothing and says why.
    let (mut a, ctx) = one_view();
    a.display.settings.active.style = view_display::Style::Wireframe;
    draw(&mut a, &ctx, SIZE, vec![]);
    let at = transparency_rect(&a, 0).center();
    click(&mut a, &ctx, at);
    assert_eq!(active_mode(&a), TransparencyMode::Normal);
    assert!(a.status.contains("Wireframe"), "{}", a.status);
    // The list still opens; a greyed entry picks nothing.
    hold(&mut a, &ctx, at, Modifiers::NONE);
    draw(
        &mut a,
        &ctx,
        SIZE,
        vec![pointer(at, false, Modifiers::NONE)],
    );
    draw(&mut a, &ctx, SIZE, vec![]);
    let ghost = entry(&a, TransparencyMode::Ghost).center();
    click(&mut a, &ctx, ghost);
    assert_eq!(active_mode(&a), TransparencyMode::Normal);
    let locators = toggle_rect(&a, 0, ViewToggle::Locators).center();
    click(&mut a, &ctx, locators);
    assert!(!a.display.settings.drawing.locators, "toggles still work");
    // Alt+click still works when the inactive meshes aren't wireframe,
    // and not with Make Inactive Same as Active.
    for _ in 0..30 {
        draw(&mut a, &ctx, SIZE, vec![]);
    }
    click_held(&mut a, &ctx, at, Modifiers::ALT);
    assert_eq!(inactive_mode(&a), TransparencyMode::XRay);
    a.display.settings.drawing.inactive_same_as_active = true;
    for _ in 0..30 {
        draw(&mut a, &ctx, SIZE, vec![]);
    }
    click_held(&mut a, &ctx, at, Modifiers::ALT);
    assert_eq!(inactive_mode(&a), TransparencyMode::XRay);
    assert!(a.status.contains("Same as Active"), "{}", a.status);
}

#[test]
fn ht07_toggles_run_their_commands_and_follow_viewport_properties() {
    // HT-07, HT-11.
    let (mut a, ctx) = one_view();
    let before = history_lines(&a).len();
    for (toggle, initially) in [
        (ViewToggle::Locators, true),
        (ViewToggle::InactiveInvisible, false),
        (ViewToggle::SameAsActive, false),
    ] {
        let at = toggle_rect(&a, 0, toggle).center();
        assert_eq!(a.line_state(toggle.command()).unwrap().on, initially);
        click(&mut a, &ctx, at);
        assert_eq!(a.line_state(toggle.command()).unwrap().on, !initially);
        for _ in 0..30 {
            draw(&mut a, &ctx, SIZE, vec![]);
        }
    }
    let d = &a.display.settings.drawing;
    assert!(!d.locators && d.inactive_invisible && d.inactive_same_as_active);
    let lines = history_lines(&a);
    assert!(
        lines[before..]
            .iter()
            .any(|l| l.starts_with("view3d.showLocators") && l.ends_with("false")),
        "{lines:?}"
    );
    // The Viewport Properties row's command sets the same field: the
    // button follows it.
    a.execute("view3d.showLocators true");
    assert!(a.line_state("view3d.showLocators").unwrap().on);
    assert!(a.display.settings.drawing.locators);
}

#[test]
fn ht05_ht06_weightmaps_and_distortion_lead_the_toggles() {
    // Spec v1.1: Weightmaps, UV Distortion, Locators, Inactive
    // Invisible, Same As Active after the separator; both off.
    let (a, _ctx) = one_view();
    let order: Vec<f32> = ViewToggle::ALL
        .iter()
        .map(|&t| toggle_rect(&a, 0, t).left())
        .collect();
    assert!(order.windows(2).all(|w| w[0] < w[1]), "{order:?}");
    assert_eq!(ViewToggle::ALL[0], ViewToggle::Weights);
    assert_eq!(ViewToggle::ALL[1], ViewToggle::Distortion);
    assert!(!a.line_state("view3d.showweights").unwrap().on);
    assert!(!a.line_state("view3d.showDistortion").unwrap().on);
    let d = view_display::Drawing::default();
    assert!(!d.weights && !d.distortion, "off by default");
}

#[test]
fn ht20_weight_and_distortion_rows_follow_the_buttons_and_back() {
    let (mut a, ctx) = one_view();
    for (toggle, k) in [
        (
            ViewToggle::Weights,
            crate::viewport_properties::key::WEIGHTS,
        ),
        (
            ViewToggle::Distortion,
            crate::viewport_properties::key::DISTORTION,
        ),
    ] {
        let at = toggle_rect(&a, 0, toggle).center();
        click(&mut a, &ctx, at);
        assert!(a.line_state(toggle.command()).unwrap().on, "{toggle:?}");
        // The Viewport Properties row reads the same field.
        a.execute(&format!("{} ?", toggle.command()));
        assert_eq!(a.status, "true", "{toggle:?}");
        assert!(crate::viewport_properties::row_value_for_tests(&a, k));
        // The row's command (named argument) turns it back off.
        let arg = if toggle == ViewToggle::Weights {
            "state"
        } else {
            "enabled"
        };
        a.execute(&format!("{} {arg}:false", toggle.command()));
        assert!(!a.line_state(toggle.command()).unwrap().on, "{toggle:?}");
        assert!(!crate::viewport_properties::row_value_for_tests(&a, k));
        for _ in 0..30 {
            draw(&mut a, &ctx, SIZE, vec![]);
        }
    }
    // Saved with the view's settings; older settings load them off.
    a.display.settings.drawing.weights = true;
    let json = serde_json::to_string(&a.display.settings.drawing).unwrap();
    let back: view_display::Drawing = serde_json::from_str(&json).unwrap();
    assert!(back.weights && !back.distortion);
    let old = json
        .replace(",\"weights\":true", "")
        .replace(",\"distortion\":false", "");
    assert!(!old.contains("weights"), "{old}");
    let back: view_display::Drawing = serde_json::from_str(&old).unwrap();
    assert!(!back.weights && !back.distortion);
}

#[test]
fn ht18_weightmaps_and_distortion_grey_out_in_wireframe() {
    let (mut a, ctx) = one_view();
    a.display.settings.active.style = view_display::Style::Wireframe;
    for _ in 0..3 {
        draw(&mut a, &ctx, SIZE, vec![]);
    }
    for toggle in [ViewToggle::Weights, ViewToggle::Distortion] {
        assert_eq!(
            toggle.unavailable(&a.display.settings),
            Some("Not with the Wireframe style")
        );
        let at = toggle_rect(&a, 0, toggle).center();
        click(&mut a, &ctx, at);
        assert!(!a.line_state(toggle.command()).unwrap().on, "{toggle:?}");
    }
    // The other toggles stay usable.
    assert_eq!(ViewToggle::Locators.unavailable(&a.display.settings), None);
}

#[test]
fn each_view_keeps_its_own_transparency_and_toggles() {
    // XR-3 / HT-10: per view, like the other viewport properties. Two
    // views side by side: each is wide enough for the button (four in a
    // row leave only the first near that width, and views that hold
    // their minimum width, #445, take it under).
    let mut a = box_app();
    a.camera.view = View::Perspective;
    let ctx = Context::default();
    a.split_view();
    for _ in 0..3 {
        draw(&mut a, &ctx, SIZE, vec![]);
    }
    let other = *a
        .corner
        .areas
        .keys()
        .find(|v| **v != a.active_view && a.corner.rects.contains_key(&(**v, Corner::Transparency)))
        .expect("a second view with the button");
    let at = transparency_rect(&a, other).center();
    click(&mut a, &ctx, at);
    let mode = |a: &Operandi, v: u32| {
        if v == a.active_view {
            a.display.settings.active.transparency.mode
        } else {
            a.displays[&v].settings.active.transparency.mode
        }
    };
    assert_eq!(mode(&a, other), TransparencyMode::XRay);
    let rest: Vec<u32> = a
        .corner
        .areas
        .keys()
        .copied()
        .filter(|v| *v != other)
        .collect();
    for v in rest {
        assert_eq!(mode(&a, v), TransparencyMode::Normal, "view {v}");
    }
}

/// Four views: the main window split into a quad.
fn quad() -> (Operandi, Context) {
    let mut a = box_app();
    a.camera.view = View::Perspective;
    let ctx = Context::default();
    for _ in 0..3 {
        a.split_view();
    }
    for _ in 0..3 {
        draw(&mut a, &ctx, SIZE, vec![]);
    }
    (a, ctx)
}

#[test]
fn a_single_view_shows_an_orange_maximise_that_builds_a_quad() {
    // Jason, 2026-11-06 (VB-Q1): always visible; orange when one view
    // fills the frame; in a lone view it builds Top, Perspective /
    // Front, Right with the view in the slot matching its type.
    for (kind, slot) in [
        (View::Top, 0),
        (View::Perspective, 1),
        (View::Front, 2),
        (View::Right, 3),
        (View::Left, 1),
    ] {
        let mut a = box_app();
        a.camera.view = kind;
        a.camera.distance = 3.25;
        let ctx = Context::default();
        for _ in 0..2 {
            draw(&mut a, &ctx, SIZE, vec![]);
        }
        let button = a.corner.rects[&(0, Corner::Maximize)];
        assert_eq!(a.corner.groups[&0], (false, false), "alone: drawn orange");
        let height = a.viewport_rect.height();
        click(&mut a, &ctx, button.center());
        assert_eq!(a.views.viewports().len(), 4, "{kind:?}");
        assert!(a.views.in_group(0));
        assert_eq!(a.active_view, 0);
        assert_eq!(a.camera.view, kind, "the view keeps its type");
        // And its camera: the lens stays, the distance keeps the world
        // scale in the smaller view.
        assert_eq!(a.camera.lens, camera::DEFAULT_LENS, "{kind:?}");
        let scale = f64::from(a.viewport_rect.height() / height);
        assert!(
            (a.camera.distance - 3.25 * scale).abs() < 1e-3,
            "{kind:?}: {} {scale}",
            a.camera.distance
        );
        // Slots run top left, top right, bottom left, bottom right.
        let mut views: Vec<(u32, Rect)> = a.corner.areas.iter().map(|(&v, &r)| (v, r)).collect();
        views.sort_by(|x, y| {
            (x.1.top() as i32, x.1.left() as i32).cmp(&(y.1.top() as i32, y.1.left() as i32))
        });
        assert_eq!(views[slot].0, 0, "{kind:?} in slot {slot}");
        let types = [View::Top, View::Perspective, View::Front, View::Right];
        for (index, (view, _)) in views.iter().enumerate() {
            if index != slot {
                assert_eq!(a.cameras[view].view, types[index]);
            }
        }
        // Now a group: every button white, and Maximise works as usual.
        for view in a.views.viewports() {
            assert_eq!(a.corner.groups[&view], (true, false));
        }
        a.toggle_maximized(0);
        draw(&mut a, &ctx, SIZE, vec![]);
        assert!(a.views.is_maximized(0));
    }
}

#[test]
fn maximise_shows_one_view_and_restore_brings_the_group_back() {
    // VB-T1.
    let (mut a, ctx) = quad();
    let before: BTreeMap<u32, Rect> = a.corner.areas.clone();
    assert_eq!(before.len(), 4);
    for view in 0..4 {
        assert!(a.corner.rects.contains_key(&(view, Corner::Maximize)));
        assert!(!a.views.is_maximized(view));
    }
    a.cameras.get_mut(&2).unwrap().view = View::Front;
    let history = a.editor.history.undo.len();
    let button = a.corner.rects[&(2, Corner::Maximize)];
    click(&mut a, &ctx, button.center());
    assert!(a.views.is_maximized(2));
    assert_eq!(a.active_view, 2);
    assert_eq!(a.camera.view, View::Front, "the same view, enlarged");
    // Only it draws, filling the group's frame.
    assert_eq!(a.corner.areas.len(), 1);
    let frame = before
        .values()
        .fold(Rect::NOTHING, |r: Rect, a| r.union(*a));
    let area = a.corner.areas[&2];
    // (The group's tab bar goes too, so the view reaches its top.)
    assert!(area.contains_rect(frame), "{area:?} {frame:?}");
    assert!(area.height() - frame.height() < 30., "{area:?} {frame:?}");
    // The button now restores; clicking it brings every view back where
    // it was.
    let button = a.corner.rects[&(2, Corner::Maximize)];
    click(&mut a, &ctx, button.center());
    assert!(!a.views.is_maximized(2));
    draw(&mut a, &ctx, SIZE, vec![]);
    assert_eq!(a.corner.areas, before);
    assert_eq!(a.editor.history.undo.len(), history, "never an undo step");
}

#[test]
fn splitting_a_maximised_view_leaves_two_views_to_toggle_with() {
    // Maximise is one view versus the multiple-view layout: splitting
    // the maximised view drops out of Maximise into the two halves,
    // and they replace the quad Maximise would have restored.
    let (mut a, ctx) = quad();
    a.cameras.get_mut(&2).unwrap().view = View::Front;
    a.toggle_maximized(2);
    draw(&mut a, &ctx, SIZE, vec![]);
    assert!(a.views.is_maximized(2));
    a.split_view();
    draw(&mut a, &ctx, SIZE, vec![]);
    assert_eq!(a.views.maximized_in(None), None);
    let views = a.views.viewports();
    assert_eq!(views.len(), 2, "{views:?}");
    assert!(views.contains(&2));
    let copy = a.active_view;
    assert_ne!(copy, 2, "the new half is active");
    assert_eq!(a.camera.view, View::Front, "a copy of the split view");
    assert_eq!(a.corner.areas.len(), 2);
    // The hidden quad views are gone, cameras and all.
    for gone in [0, 1, 3] {
        assert!(!a.cameras.contains_key(&gone));
        assert!(!a.displays.contains_key(&gone));
    }
    // Maximise now toggles between one view and the two halves.
    let halves = a.corner.areas.clone();
    a.toggle_maximized(copy);
    draw(&mut a, &ctx, SIZE, vec![]);
    assert!(a.views.is_maximized(copy));
    assert_eq!(a.corner.areas.len(), 1);
    a.toggle_maximized(copy);
    draw(&mut a, &ctx, SIZE, vec![]);
    assert_eq!(a.corner.areas, halves);
}

#[test]
fn changes_made_while_maximised_stay_after_restore() {
    // VB-T2.
    let (mut a, ctx) = quad();
    a.cameras.get_mut(&1).unwrap().view = View::Perspective;
    a.toggle_maximized(1);
    draw(&mut a, &ctx, SIZE, vec![]);
    a.camera.yaw += 0.7;
    let yaw = a.camera.yaw;
    a.execute("wireframe view");
    draw(&mut a, &ctx, SIZE, vec![]);
    a.toggle_maximized(1);
    for _ in 0..2 {
        draw(&mut a, &ctx, SIZE, vec![]);
    }
    assert_eq!(a.cameras[&1].yaw, yaw);
    assert_eq!(
        a.displays[&1].settings.active.style,
        view_display::Style::Wireframe
    );
    // The hidden views kept theirs.
    assert_eq!(
        a.displays[&0].settings.active.style,
        view_display::Style::Default
    );
}

/// FK-4 (forum report 2026-12-02): the keypad's / sets the Wireframe
/// Overlay (plain: none, Shift: uniform, Cmd/Ctrl: coloured); the main
/// row's / stays Turn.
#[test]
fn keypad_slash_sets_the_wireframe_overlay() {
    use view_display::Overlay;
    let (mut a, ctx) = quad();
    let over = a.corner.areas[&3].center();
    let press = |a: &mut Operandi, keypad: Option<bool>, modifiers: Modifiers| {
        a.native_numbers = keypad
            .map(|keypad| native::NumberKey {
                digit: input::SLASH_DIGIT,
                keypad,
                pressed: true,
            })
            .into_iter()
            .collect();
        let key = |pressed| Event::Key {
            key: Key::Slash,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers,
        };
        draw(
            a,
            &ctx,
            SIZE,
            vec![Event::PointerMoved(over), key(true), key(false)],
        );
        draw(a, &ctx, SIZE, vec![]);
    };
    let overlay = |a: &Operandi| {
        if a.active_view == 3 {
            a.display.settings.active.overlay
        } else {
            a.displays[&3].settings.active.overlay
        }
    };
    let cmd = input::chord("Cmd+NumpadDivide").unwrap().0;
    press(&mut a, Some(true), cmd);
    assert_eq!(overlay(&a), Overlay::Colored, "{}", a.status);
    press(&mut a, Some(true), Modifiers::NONE);
    assert_eq!(overlay(&a), Overlay::None, "{}", a.status);
    press(&mut a, Some(true), Modifiers::SHIFT);
    assert_eq!(overlay(&a), Overlay::Uniform, "{}", a.status);
    // The main row's /, reported or not, doesn't touch the overlay.
    for keypad in [Some(false), None] {
        press(&mut a, keypad, Modifiers::NONE);
        assert_eq!(overlay(&a), Overlay::Uniform, "{keypad:?}");
    }
}

#[test]
fn numpad_zero_and_alt_zero_toggle_the_view_under_the_pointer() {
    // VB-T3.
    let (mut a, ctx) = quad();
    let over = a.corner.areas[&3].center();
    let press = |a: &mut Operandi, keypad: bool, modifiers: Modifiers| {
        a.native_numbers = vec![native::NumberKey {
            digit: 0,
            keypad,
            pressed: true,
        }];
        draw(
            a,
            &ctx,
            SIZE,
            vec![
                Event::PointerMoved(over),
                Event::Key {
                    key: Key::Num0,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers,
                },
                Event::Key {
                    key: Key::Num0,
                    physical_key: None,
                    pressed: false,
                    repeat: false,
                    modifiers,
                },
            ],
        );
        draw(a, &ctx, SIZE, vec![]);
    };
    press(&mut a, true, Modifiers::NONE);
    assert!(a.views.is_maximized(3));
    press(&mut a, true, Modifiers::NONE);
    assert!(!a.views.is_maximized(3));
    press(&mut a, false, Modifiers::ALT);
    assert!(a.views.is_maximized(3));
    press(&mut a, false, Modifiers::ALT);
    assert!(!a.views.is_maximized(3));
    // Plain main-keyboard 0 isn't Maximise.
    press(&mut a, false, Modifiers::NONE);
    assert!(!a.views.is_maximized(3));
    // Rebindable like any shortcut.
    a.bindings.insert(MAXIMIZE.into(), "Shift+M".into());
    draw(
        &mut a,
        &ctx,
        SIZE,
        vec![
            Event::PointerMoved(over),
            Event::Key {
                key: Key::M,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::SHIFT,
            },
        ],
    );
    assert!(a.views.is_maximized(3));
    let _ = key;
}

/// Press `key` (a keypad digit when `keypad`) with the pointer at
/// `over`, then let a frame settle.
fn press_over(a: &mut Operandi, ctx: &Context, over: Pos2, key: Key, keypad: bool) {
    let digit = if key == Key::Period {
        Some(10)
    } else {
        key.name().parse::<u8>().ok()
    };
    a.native_numbers = digit
        .map(|digit| native::NumberKey {
            digit,
            keypad,
            pressed: true,
        })
        .into_iter()
        .collect();
    draw(
        a,
        ctx,
        SIZE,
        vec![
            Event::PointerMoved(over),
            Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            },
            Event::Key {
                key,
                physical_key: None,
                pressed: false,
                repeat: false,
                modifiers: Modifiers::NONE,
            },
        ],
    );
    a.native_numbers.clear();
    draw(a, ctx, SIZE, vec![]);
}

#[test]
fn the_wheel_zooms_the_hovered_view_not_the_last_clicked() {
    // Jason, 2026-11-08: "now do it for the scroll wheel to zoom".
    let (mut a, ctx) = quad();
    a.activate_view(0);
    draw(&mut a, &ctx, SIZE, vec![]);
    let before0 = a.cameras[&0].distance;
    let before2 = a.cameras[&2].distance;
    let over = a.corner.areas[&2].center();
    draw(&mut a, &ctx, SIZE, vec![Event::PointerMoved(over)]);
    for _ in 0..3 {
        draw(
            &mut a,
            &ctx,
            SIZE,
            vec![Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: vec2(0., 40.),
                modifiers: Modifiers::NONE,
            }],
        );
    }
    draw(&mut a, &ctx, SIZE, vec![]);
    assert_eq!(a.active_view, 2);
    assert_ne!(a.cameras[&2].distance, before2);
    assert_eq!(a.cameras[&0].distance, before0);
}

#[test]
fn work_plane_settings_allow_viewport_input() {
    let (mut a, ctx) = one_view();
    a.run(Command::Mode(Mode::Polygon));
    a.editor.scene.selection.faces = vec![0].into();
    a.show_plane = true;
    let over = a.viewport_rect.center();
    draw(&mut a, &ctx, SIZE, vec![Event::PointerMoved(over)]);
    let before = a.camera.distance;
    for _ in 0..3 {
        draw(
            &mut a,
            &ctx,
            SIZE,
            vec![Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: vec2(0., 40.),
                modifiers: Modifiers::NONE,
            }],
        );
    }
    assert!(a.camera.distance < before, "the viewport still zooms");

    draw(&mut a, &ctx, SIZE, vec![key(Key::W)]);
    assert_eq!(
        a.editor.session.live.as_ref().map(|l| l.tool),
        Some(Tool::Move)
    );
    assert!(a.show_plane, "Work Plane Settings stays open");
}

#[test]
fn the_space_mouse_moves_the_hovered_view_and_stops_at_rest() {
    use crate::space_mouse::decode::{DeviceState, RawAxes};
    let (mut a, ctx) = quad();
    a.activate_view(0);
    draw(&mut a, &ctx, SIZE, vec![]);
    let before0 = a.cameras[&0].clone();
    let over = a.corner.areas[&2].center();
    draw(&mut a, &ctx, SIZE, vec![Event::PointerMoved(over)]);
    let before2 = a.cameras[&2].clone();
    // Twist and pull: orbit and zoom in.
    a.space_mouse.state = DeviceState {
        axes: RawAxes {
            t: [0, 300, 0],
            r: [0, 0, 300],
        },
        buttons: 0,
    };
    for _ in 0..3 {
        draw(&mut a, &ctx, SIZE, vec![]);
    }
    assert_eq!(a.active_view, 2, "the hovered view becomes active (UIC-70)");
    a.space_mouse.state = DeviceState::default();
    draw(&mut a, &ctx, SIZE, vec![]);
    let moved = a.cameras[&2].clone();
    assert_ne!(moved.yaw, before2.yaw);
    assert!(moved.distance < before2.distance);
    // Orbit keeps the centre; the pull takes it toward the surface at
    // the view centre (fix-stuck-zoom), never further than the eye
    // closes in: no jump.
    assert!(
        (moved.target - before2.target).length() <= before2.distance - moved.distance + 1e-9,
        "orbit and zoom keep the centre"
    );
    assert_eq!(a.cameras[&0].yaw, before0.yaw);
    assert_eq!(a.cameras[&0].distance, before0.distance);
    // At rest nothing moves.
    draw(&mut a, &ctx, SIZE, vec![]);
    assert_eq!(a.cameras[&2].yaw, moved.yaw);
    assert_eq!(a.cameras[&2].distance, moved.distance);
}

#[test]
fn a_space_mouse_button_presses_its_shortcut_on_the_hovered_view() {
    use crate::space_mouse::decode::DeviceState;
    use crate::space_mouse::source::Event as Puck;
    let (mut a, ctx) = quad();
    // A view's camera: the live one for the active view.
    let distance = |a: &Operandi, view: u32| {
        if a.active_view == view {
            a.camera.distance
        } else {
            a.cameras[&view].distance
        }
    };
    // View 2 far away, view 0 active.
    a.activate_view(2);
    a.camera.distance = 500.;
    a.activate_view(0);
    draw(&mut a, &ctx, SIZE, vec![]);
    let before0 = distance(&a, 0);
    // Button 2 presses A (Frame All).
    a.space_mouse.prefs.buttons.0[1] = "A".into();
    let over = a.corner.areas[&2].center();
    draw(&mut a, &ctx, SIZE, vec![Event::PointerMoved(over)]);
    let press = |buttons| {
        Puck::State(DeviceState {
            buttons,
            ..Default::default()
        })
    };
    // Button 1 has no shortcut: nothing happens.
    a.space_mouse.handle(press(0b01));
    a.space_mouse.handle(press(0));
    draw(&mut a, &ctx, SIZE, vec![]);
    draw(&mut a, &ctx, SIZE, vec![]);
    assert_eq!(distance(&a, 2), 500.);
    a.space_mouse.handle(press(0b10));
    draw(&mut a, &ctx, SIZE, vec![]);
    draw(&mut a, &ctx, SIZE, vec![]);
    assert_eq!(a.active_view, 2, "the hovered view, as the key does");
    assert_ne!(distance(&a, 2), 500., "framed");
    assert_eq!(distance(&a, 0), before0);
    // Held: no repeat.
    a.camera.distance = 500.;
    a.space_mouse.handle(press(0b10));
    draw(&mut a, &ctx, SIZE, vec![]);
    draw(&mut a, &ctx, SIZE, vec![]);
    assert_eq!(distance(&a, 2), 500., "still held");
    assert_eq!(a.space_mouse.seen_buttons, 2);
}

#[test]
fn numpad_zero_maximises_the_hovered_view_not_the_last_clicked() {
    // UIC-70: no click first (Jason, 2026-11-08).
    let (mut a, ctx) = quad();
    a.activate_view(0);
    draw(&mut a, &ctx, SIZE, vec![]);
    let over = a.corner.areas[&2].center();
    press_over(&mut a, &ctx, over, Key::Num0, true);
    assert!(a.views.is_maximized(2));
    assert_eq!(a.active_view, 2);
    press_over(&mut a, &ctx, over, Key::Num0, true);
    assert!(!a.views.is_maximized(2));
}

#[test]
fn view_keys_act_on_the_hovered_view_not_the_last_clicked() {
    // Jason, 2026-11-08: "pressing 'a' to frame all should also work
    // on whatever viewport the mouse is hovering over".
    let (mut a, ctx) = quad();
    a.activate_view(0);
    draw(&mut a, &ctx, SIZE, vec![]);
    let before0 = a.cameras[&0].clone();

    // Top View (keypad 1) over view 1.
    let over1 = a.corner.areas[&1].center();
    press_over(&mut a, &ctx, over1, Key::Num1, true);
    assert_eq!(a.active_view, 1);
    assert_eq!(a.cameras[&1].view, View::Top);
    assert_eq!(a.cameras[&0].view, before0.view);

    // Wireframe View (keypad 7) over view 3.
    let over3 = a.corner.areas[&3].center();
    press_over(&mut a, &ctx, over3, Key::Num7, true);
    assert_eq!(a.active_view, 3);
    assert_eq!(
        a.displays[&3].settings.active.style,
        view_display::Style::Wireframe
    );
    assert_ne!(
        a.displays[&1].settings.active.style,
        view_display::Style::Wireframe
    );

    // Frame All (A) and Zoom In (.) over view 2: its camera moves,
    // view 0's stays.
    let over2 = a.corner.areas[&2].center();
    let before2 = a.cameras[&2].clone();
    a.cameras.get_mut(&2).unwrap().distance *= 7.;
    press_over(&mut a, &ctx, over2, Key::A, false);
    assert_eq!(a.active_view, 2);
    assert_ne!(a.cameras[&2].distance, before2.distance * 7.);
    let framed = a.cameras[&2].distance;
    press_over(&mut a, &ctx, over2, Key::Period, false);
    assert!(a.cameras[&2].distance < framed);
    assert_eq!(a.cameras[&0].distance, before0.distance);
    assert_eq!(a.cameras[&0].view, before0.view);
}

#[test]
fn the_system_mouse_lands_in_main_window_points() {
    // Retina, no UI zoom: window at (100, 50) points.
    let p = screen_to_window([300., 250.], Pos2::new(100., 50.), 2., 2.);
    assert_eq!(p, Pos2::new(200., 200.));
    // UI zoomed 1.5x: egui points are bigger than screen points.
    let inner = Pos2::new(100. * 2. / 3., 50. * 2. / 3.);
    let p = screen_to_window([400., 350.], inner, 2., 3.);
    assert!((p - Pos2::new(200., 200.)).length() < 1e-3, "{p:?}");
}

#[test]
fn a_window_with_a_known_place_draws_and_notes_it() {
    // Regression: with the window's place known (always, in the app),
    // noting it locked the context and the app never showed.
    let mut a = box_app();
    let ctx = Context::default();
    let mut raw = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SIZE)),
        ..Default::default()
    };
    let info = raw.viewports.entry(egui::ViewportId::ROOT).or_default();
    info.inner_rect = Some(Rect::from_min_size(Pos2::new(100., 50.), SIZE));
    info.native_pixels_per_point = Some(2.);
    let _ = ctx.run(raw, |ctx| a.viewport(ctx));
    assert_eq!(
        a.corner.root_window.map(|(min, native, _)| (min, native)),
        Some((Pos2::new(100., 50.), 2.))
    );
}

#[test]
fn the_view_pie_acts_on_the_view_it_opens_over() {
    let (mut a, ctx) = quad();
    a.activate_view(0);
    draw(&mut a, &ctx, SIZE, vec![]);
    let over = a.corner.areas[&1].center();
    draw(&mut a, &ctx, SIZE, vec![Event::PointerMoved(over)]);
    draw(
        &mut a,
        &ctx,
        SIZE,
        vec![Event::Key {
            key: Key::Space,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::CTRL,
        }],
    );
    assert_eq!(
        a.pie.as_ref().map(|p| p.pie.name.as_str()),
        Some(crate::pie_menu::VIEW)
    );
    assert_eq!(a.active_view, 1);
}

#[test]
fn frame_all_with_the_pointer_off_the_views_still_frames_the_active_one() {
    let (mut a, ctx) = quad();
    a.activate_view(1);
    draw(&mut a, &ctx, SIZE, vec![]);
    a.camera.distance *= 7.;
    let far = a.camera.distance;
    // Over the left toolbox, not a view.
    let outside = Pos2::new(2., SIZE.y / 2.);
    assert!(!a.corner.areas.values().any(|r| r.contains(outside)));
    press_over(&mut a, &ctx, outside, Key::A, false);
    assert_eq!(a.active_view, 1);
    assert_ne!(a.camera.distance, far);
}

#[test]
fn maximised_state_survives_a_relaunch() {
    // VB-T10.
    let (mut a, ctx) = quad();
    a.toggle_maximized(1);
    let saved = a.views.to_json().unwrap();
    let reopened = operandi_layout::Layout::from_json(&saved).unwrap();
    assert_eq!(reopened.maximized_in(None), Some(1));
    let mut b = box_app();
    b.views = reopened;
    for _ in 0..2 {
        draw(&mut b, &ctx, SIZE, vec![]);
    }
    assert_eq!(b.corner.areas.keys().copied().collect::<Vec<_>>(), [1]);
    // Closing the maximised view restores the rest.
    b.close_view(1);
    draw(&mut b, &ctx, SIZE, vec![]);
    assert_eq!(b.corner.areas.len(), 3);
    assert!(b.views.panes().contains(&Pane::Viewport(0)));
}

/// Press `button` (mouse button `with`) on a corner button and drag by
/// `steps`, then release, with `escape` pressed after the drag if asked.
/// The app puts the pointer back on the icon after each move, so every
/// move is reported from the icon, as the window would.
fn drag_with(
    a: &mut Operandi,
    ctx: &Context,
    view: u32,
    button: Corner,
    with: PointerButton,
    steps: &[Vec2],
    escape: bool,
) {
    let start = a.corner.rects[&(view, button)].center();
    let press = |pos, pressed| Event::PointerButton {
        pos,
        button: with,
        pressed,
        modifiers: Modifiers::NONE,
    };
    draw(a, ctx, SIZE, vec![Event::PointerMoved(start)]);
    draw(a, ctx, SIZE, vec![press(start, true)]);
    for step in steps {
        let out = draw(a, ctx, SIZE, vec![Event::PointerMoved(start + *step)]);
        assert!(a.corner.drag.is_some(), "dragging");
        assert_eq!(out.platform_output.cursor_icon, CursorIcon::None, "hidden");
        draw(a, ctx, SIZE, vec![Event::PointerMoved(start)]);
    }
    if escape {
        draw(a, ctx, SIZE, vec![key(Key::Escape)]);
        draw(
            a,
            ctx,
            SIZE,
            vec![Event::PointerMoved(start + vec2(40., 40.))],
        );
    }
    draw(a, ctx, SIZE, vec![press(start, false)]);
    draw(a, ctx, SIZE, vec![]);
    assert!(a.corner.drag.is_none());
}

fn drag_button(
    a: &mut Operandi,
    ctx: &Context,
    view: u32,
    button: Corner,
    steps: &[Vec2],
    escape: bool,
) {
    drag_with(a, ctx, view, button, PointerButton::Primary, steps, escape);
}

/// One Perspective view (the box app starts in Top).
fn one_view() -> (Operandi, Context) {
    let mut a = box_app();
    a.camera.view = View::Perspective;
    let ctx = Context::default();
    for _ in 0..3 {
        draw(&mut a, &ctx, SIZE, vec![]);
    }
    (a, ctx)
}

#[test]
fn the_buttons_run_pan_rotate_zoom_maximise_left_to_right() {
    let (mut a, ctx) = quad();
    let rects: Vec<Rect> = [
        Corner::Pan,
        Corner::Rotate,
        Corner::Zoom,
        Corner::Maximize,
        Corner::Properties,
    ]
    .iter()
    .map(|&b| a.corner.rects[&(a.active_view, b)])
    .collect();
    assert!(rects.windows(2).all(|w| w[0].right() <= w[1].left()));
    // At the header's right end, above the view.
    let area = a.corner.areas[&a.active_view];
    // (Layouts stage 2: the content arrow keeps the far right.)
    assert!(area.right() - rects[4].right() < 12. + ARROW + GAP);
    // Floating inside the view along its top edge.
    let view = a.view_rects[&a.active_view];
    assert!(rects[0].top() >= view.top() && rects[0].bottom() <= view.top() + 26.);
    let _ = &mut a;
    let _ = ctx;
}

#[test]
fn ortho_views_have_no_rotate_and_perspective_adds_it() {
    // VB-T4.
    let (mut a, ctx) = one_view();
    for view in [
        View::Top,
        View::Bottom,
        View::Front,
        View::Back,
        View::Left,
        View::Right,
    ] {
        a.corner.rects.clear();
        a.camera.view = view;
        draw(&mut a, &ctx, SIZE, vec![]);
        assert!(
            !a.corner.rects.contains_key(&(0, Corner::Rotate)),
            "{view:?}"
        );
        assert!(a.corner.rects.contains_key(&(0, Corner::Pan)));
        assert!(a.corner.rects.contains_key(&(0, Corner::Zoom)));
    }
    a.execute("perspective view");
    draw(&mut a, &ctx, SIZE, vec![]);
    assert!(a.corner.rects.contains_key(&(0, Corner::Rotate)));
}

#[test]
fn pan_moves_the_view_and_the_preference_gives_grab_feel() {
    // VB-T5 (v1.1): drag right, the scene slides left at the button's
    // rate; drag down, it slides up.
    let (mut a, ctx) = one_view();
    a.camera.view = View::Front;
    draw(&mut a, &ctx, SIZE, vec![]);
    let history = a.editor.history.undo.len();
    let origin = |a: &Operandi| a.camera.project(DVec3::ZERO, a.viewport_rect).unwrap().0;
    let before = origin(&a);
    drag_button(
        &mut a,
        &ctx,
        0,
        Corner::Pan,
        &[vec2(10., 0.), vec2(10., 0.)],
        false,
    );
    let after = origin(&a);
    let travel = 20. * PAN_BUTTON_RATE;
    assert!(
        (before.x - after.x - travel).abs() < 1.,
        "{before:?} {after:?}"
    );
    assert!((after.y - before.y).abs() < 0.5);
    drag_button(&mut a, &ctx, 0, Corner::Pan, &[vec2(0., 10.)], false);
    assert!(
        (after.y - origin(&a).y - 10. * PAN_BUTTON_RATE).abs() < 1.,
        "down: up"
    );
    // Reverse Pan Widget Direction: grab feel, same rate.
    a.input_preferences.options.reverse_pan_widget = true;
    let before = origin(&a);
    drag_button(
        &mut a,
        &ctx,
        0,
        Corner::Pan,
        &[vec2(10., 0.), vec2(10., 0.)],
        false,
    );
    assert!(
        (origin(&a).x - before.x - travel).abs() < 1.,
        "reversed: scene moves right"
    );
    assert_eq!(a.editor.history.undo.len(), history, "never an undo step");
}

#[test]
fn right_and_middle_drags_act_like_left_and_clicks_do_nothing() {
    let (mut a, ctx) = quad();
    let view = a.active_view;
    let yaw = a.camera.yaw;
    drag_with(
        &mut a,
        &ctx,
        view,
        Corner::Rotate,
        PointerButton::Secondary,
        &[vec2(50., 0.)],
        false,
    );
    let by_right = a.camera.yaw;
    assert_ne!(by_right, yaw);
    drag_with(
        &mut a,
        &ctx,
        view,
        Corner::Rotate,
        PointerButton::Middle,
        &[vec2(50., 0.)],
        false,
    );
    assert!((a.camera.yaw - by_right - (by_right - yaw)).abs() < 1e-9);
    // A right-click (no drag) on any button does nothing and opens nothing.
    let camera = a.camera.clone();
    for button in [
        Corner::Pan,
        Corner::Rotate,
        Corner::Zoom,
        Corner::Maximize,
        Corner::Properties,
    ] {
        let at = a.corner.rects[&(view, button)].center();
        let right = |pressed| Event::PointerButton {
            pos: at,
            button: PointerButton::Secondary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        draw(&mut a, &ctx, SIZE, vec![Event::PointerMoved(at)]);
        draw(&mut a, &ctx, SIZE, vec![right(true)]);
        draw(&mut a, &ctx, SIZE, vec![right(false)]);
        draw(&mut a, &ctx, SIZE, vec![]);
        assert!(!egui::Popup::is_any_open(&ctx), "{button:?}");
        assert_eq!(a.corner.properties.view, None);
        assert!(!a.views.is_maximized(view));
    }
    assert_eq!(
        (a.camera.yaw, a.camera.distance),
        (camera.yaw, camera.distance)
    );
    assert_eq!(a.camera.target, camera.target);
}

#[test]
fn maximise_and_restore_keep_world_scale() {
    // v1.1: the same units per point before and after, in perspective
    // and ortho; the view just shows more around the geometry.
    for view_type in [View::Perspective, View::Front] {
        // Two views one above the other, so Maximise changes the height
        // (the projection's scale follows the height).
        let mut a = box_app();
        let ctx = Context::default();
        a.split_view();
        if let Some(root) = a.views.main.root
            && let Some(egui_tiles::Tile::Container(egui_tiles::Container::Linear(split))) =
                a.views.main.tiles.get_mut(root)
        {
            split.dir = egui_tiles::LinearDir::Vertical;
        }
        let view = a.active_view;
        a.camera.view = view_type;
        for _ in 0..3 {
            draw(&mut a, &ctx, SIZE, vec![]);
        }
        // A unit across the view at the orbit centre.
        let size = |a: &Operandi| {
            let (_, right, _, _) = a.camera.basis();
            let p = |x: f64| {
                a.camera
                    .project(a.camera.target + right * x, a.viewport_rect)
                    .unwrap()
                    .0
            };
            p(1.).x - p(0.).x
        };
        let before = size(&a);
        let lens = a.camera.lens;
        let small = a.viewport_rect;
        a.toggle_maximized(view);
        for _ in 0..2 {
            draw(&mut a, &ctx, SIZE, vec![]);
        }
        assert!(a.viewport_rect.height() > small.height() * 1.5);
        assert!(
            (size(&a) - before).abs() < 0.01,
            "{view_type:?}: {} {before}",
            size(&a)
        );
        // The field of view stays: the lens never takes the change.
        assert_eq!(a.camera.lens, lens, "{view_type:?}");
        a.toggle_maximized(view);
        for _ in 0..2 {
            draw(&mut a, &ctx, SIZE, vec![]);
        }
        assert_eq!(a.viewport_rect, small);
        assert!((size(&a) - before).abs() < 0.01, "{view_type:?} restored");
    }
    // Choosing another view type afterwards keeps the scale, and a
    // Perspective view chosen after a maximised Front view keeps the
    // normal lens (a maximised ortho view used to hand it a wide one).
    let mut a = box_app();
    let ctx = Context::default();
    a.split_view();
    if let Some(root) = a.views.main.root
        && let Some(egui_tiles::Tile::Container(egui_tiles::Container::Linear(split))) =
            a.views.main.tiles.get_mut(root)
    {
        split.dir = egui_tiles::LinearDir::Vertical;
    }
    for _ in 0..2 {
        draw(&mut a, &ctx, SIZE, vec![]);
    }
    a.camera.view = View::Front;
    a.toggle_maximized(a.active_view);
    for _ in 0..2 {
        draw(&mut a, &ctx, SIZE, vec![]);
    }
    let distance = a.camera.distance;
    assert_eq!(a.camera.lens, camera::DEFAULT_LENS);
    a.choose_view_type(Some(View::Top));
    assert_eq!(a.camera.distance, distance);
    a.choose_view_type(Some(View::Perspective));
    assert_eq!(a.camera.lens, camera::DEFAULT_LENS);
}

/// Sylvain's stretched Perspective view: Maximise and Restore, again
/// and again, with the window resized in between, never change the
/// field of view (the lens), only how far back the view sits.
#[test]
fn maximising_never_widens_the_perspective_lens() {
    let mut a = box_app();
    let ctx = Context::default();
    a.split_view();
    if let Some(root) = a.views.main.root
        && let Some(egui_tiles::Tile::Container(egui_tiles::Container::Linear(split))) =
            a.views.main.tiles.get_mut(root)
    {
        split.dir = egui_tiles::LinearDir::Vertical;
    }
    let view = a.active_view;
    a.camera.view = View::Perspective;
    for _ in 0..3 {
        draw(&mut a, &ctx, SIZE, vec![]);
    }
    let sizes = [
        SIZE,
        vec2(SIZE.x, SIZE.y * 0.6),
        vec2(SIZE.x * 1.3, SIZE.y * 1.4),
    ];
    for size in sizes.into_iter().cycle().take(12) {
        a.toggle_maximized(view);
        for _ in 0..2 {
            draw(&mut a, &ctx, size, vec![]);
        }
    }
    assert_eq!(a.camera.view, View::Perspective);
    assert_eq!(a.camera.lens, camera::DEFAULT_LENS);
}

#[test]
fn zoom_follows_the_zoom_drag_axis() {
    // VB-T6.
    use crate::navigation_preferences::ZoomDragAxis;
    let (mut a, ctx) = one_view();
    let start = a.camera.distance;
    let target = a.camera.target;
    drag_button(
        &mut a,
        &ctx,
        0,
        Corner::Zoom,
        &[vec2(40., 0.), vec2(40., 0.)],
        false,
    );
    assert!(a.camera.distance < start, "left to right zooms in");
    // About the view centre: the orbit centre only moves along the
    // view's axis (toward the surface there, fix-stuck-zoom).
    let (_, _, _, forward) = a.camera.basis();
    assert!(
        (a.camera.target - target).cross(forward).length() < 1e-9,
        "about the view centre"
    );
    // Only the chosen axis counts.
    let d = a.camera.distance;
    drag_button(
        &mut a,
        &ctx,
        0,
        Corner::Zoom,
        &[vec2(0., 40.), vec2(0., 40.)],
        false,
    );
    assert_eq!(a.camera.distance, d);
    a.input_preferences.options.zoom_drag_axis = ZoomDragAxis::BottomToTop;
    drag_button(
        &mut a,
        &ctx,
        0,
        Corner::Zoom,
        &[vec2(0., -40.), vec2(0., -40.)],
        false,
    );
    assert!(a.camera.distance < d, "bottom to top zooms in");
}

#[test]
fn rotate_turns_the_view_like_the_orbit_gesture() {
    // VB-T7: 200 points on the button = 200 points of in-view orbit.
    let (mut a, ctx) = one_view();
    let (yaw, pitch) = (a.camera.yaw, a.camera.pitch);
    drag_button(
        &mut a,
        &ctx,
        0,
        Corner::Rotate,
        &[vec2(100., 0.), vec2(100., 0.)],
        false,
    );
    let by_button = (a.camera.yaw, a.camera.pitch);
    assert_ne!(by_button.0, yaw);
    let (mut b, ctx_b) = one_view();
    assert_eq!((b.camera.yaw, b.camera.pitch), (yaw, pitch));
    let at = b.viewport_rect.center();
    draw(&mut b, &ctx_b, SIZE, vec![Event::PointerMoved(at)]);
    draw(
        &mut b,
        &ctx_b,
        SIZE,
        vec![pointer(at, true, Modifiers::ALT)],
    );
    for x in [100., 200.] {
        draw(
            &mut b,
            &ctx_b,
            SIZE,
            vec![Event::PointerMoved(at + vec2(x, 0.))],
        );
    }
    draw(
        &mut b,
        &ctx_b,
        SIZE,
        vec![pointer(at + vec2(200., 0.), false, Modifiers::ALT)],
    );
    assert!(
        (b.camera.yaw - by_button.0).abs() < 1e-9,
        "{} {}",
        b.camera.yaw,
        by_button.0
    );
    assert!((b.camera.pitch - by_button.1).abs() < 1e-9);
}

#[test]
fn escape_puts_the_view_back_and_a_click_does_nothing() {
    let (mut a, ctx) = one_view();
    let before = a.camera.clone();
    drag_button(
        &mut a,
        &ctx,
        0,
        Corner::Rotate,
        &[vec2(50., 20.), vec2(50., 0.)],
        true,
    );
    assert_eq!(a.camera.yaw, before.yaw);
    assert_eq!(a.camera.pitch, before.pitch);
    let pan = a.corner.rects[&(0, Corner::Pan)].center();
    click(&mut a, &ctx, pan);
    assert_eq!(a.camera.target, before.target);
    assert_eq!(a.camera.distance, before.distance);
}

/// The view menu's Light sub-menu: greyed with no lights; with one,
/// picking it by name looks through it.
#[test]
fn the_view_menu_light_entry_looks_through_a_light() {
    let (mut a, ctx) = one_view();
    let open = |a: &mut Operandi, ctx: &Context| {
        a.toolbox_rects
            .retain(|k, _| !k.starts_with("Light view") && !k.starts_with("View menu"));
        // The view type menu: the header's leftmost button.
        let combo = a.corner.header_hits[&0]
            .iter()
            .copied()
            .min_by(|x, y| x.left().total_cmp(&y.left()))
            .unwrap();
        click(a, ctx, combo.center());
        let light = a.toolbox_rects["View menu: Light"];
        for _ in 0..3 {
            draw(a, ctx, SIZE, vec![Event::PointerMoved(light.center())]);
        }
    };
    // box_app's scene has no lights: the entry is greyed.
    a.editor.scene.items.retain(|i| i.light.is_none());
    open(&mut a, &ctx);
    assert!(
        !a.toolbox_rects
            .contains_key("Light view: (Current Selection)")
    );
    egui::Popup::close_all(&ctx);
    a.add_item(operandi_core::item_list::AddItemKind::Light(
        operandi_core::camera_light::LightKind::Spot,
    ));
    let id = a.editor.scene.selection.item.unwrap();
    let name = a.editor.scene.item(id).unwrap().name.clone();
    draw(&mut a, &ctx, SIZE, vec![]);
    open(&mut a, &ctx);
    let entry = a.toolbox_rects[&format!("Light view: {name}")];
    let current = a.toolbox_rects["Light view: (Current Selection)"];
    assert!(
        current.bottom() <= entry.top() + 0.5,
        "(Current Selection) first"
    );
    click(&mut a, &ctx, entry.center());
    assert_eq!(a.through_light(), Some(id));
    assert!(!a.camera.light.unwrap().follow_selection);
    assert_eq!(a.view_title(), name);
}

/// The view menu's Camera sub-menu (#1011): (Current Selection) and
/// (Render Camera) first, then every camera by name; picking one by name
/// looks through it.
#[test]
fn the_view_menu_camera_entry_lists_every_camera() {
    let (mut a, ctx) = one_view();
    let open = |a: &mut Operandi, ctx: &Context| {
        a.toolbox_rects
            .retain(|k, _| !k.starts_with("Camera view") && !k.starts_with("View menu"));
        let combo = a.corner.header_hits[&0]
            .iter()
            .copied()
            .min_by(|x, y| x.left().total_cmp(&y.left()))
            .unwrap();
        click(a, ctx, combo.center());
        let camera = a.toolbox_rects["View menu: Camera"];
        for _ in 0..3 {
            draw(a, ctx, SIZE, vec![Event::PointerMoved(camera.center())]);
        }
    };
    a.editor.scene.items.retain(|i| i.camera.is_none());
    open(&mut a, &ctx);
    assert!(
        !a.toolbox_rects
            .contains_key("Camera view: (Current Selection)"),
        "greyed with no camera"
    );
    egui::Popup::close_all(&ctx);
    a.add_item(operandi_core::item_list::AddItemKind::Camera);
    let first = a.editor.scene.selection.item.unwrap();
    a.add_item(operandi_core::item_list::AddItemKind::Camera);
    let first_name = a.editor.scene.item(first).unwrap().name.clone();
    draw(&mut a, &ctx, SIZE, vec![]);
    open(&mut a, &ctx);
    let current = a.toolbox_rects["Camera view: (Current Selection)"];
    let render = a.toolbox_rects["Camera view: (Render Camera)"];
    let entry = a.toolbox_rects[&format!("Camera view: {first_name}")];
    assert!(
        current.bottom() <= render.top() + 0.5,
        "(Current Selection) first"
    );
    assert!(render.bottom() <= entry.top() + 0.5, "then (Render Camera)");
    click(&mut a, &ctx, entry.center());
    assert!(a.camera.through);
    assert_eq!(a.through_camera(), Some(first));
}

#[test]
fn the_header_floats_over_the_view_and_keeps_its_presses() {
    let (mut a, ctx) = one_view();
    let view = a.view_rects[&0];
    let pane = a.corner.areas[&0];
    assert!(
        view.top() - pane.top() < 1.,
        "no strip: the view starts at the top"
    );
    let hits = a.corner.header_hits[&0].clone();
    assert!(
        hits.len() >= 7,
        "view type, display, frame and corner buttons: {hits:?}"
    );
    for hit in &hits {
        assert!(view.contains_rect(*hit), "{hit:?} inside {view:?}");
        assert!(hit.height() <= HEADER_HEIGHT + 0.5, "{hit:?}");
    }
    // Buttons never overlap one another.
    for (i, x) in hits.iter().enumerate() {
        for y in &hits[i + 1..] {
            assert!(x.intersect(*y).area() < 1., "{x:?} {y:?}");
        }
    }
    // A press on a header button stays the button's: the view's
    // selection doesn't change, the Display menu opens.
    a.editor.scene.selection.mode = Mode::Polygon;
    let selection = a.editor.scene.selection.clone();
    let menu = a.corner.header_hits[&0]
        .iter()
        .copied()
        .find(|r| {
            r.left() > a.view_rects[&0].left() + 100. && r.left() < a.view_rects[&0].left() + 250.
        })
        .expect("the Display button");
    click(&mut a, &ctx, menu.center());
    assert_eq!(a.editor.scene.selection, selection);
    assert!(egui::Popup::is_any_open(&ctx), "the Display menu opened");
    // Show Viewport Controls and Information off hides the header.
    egui::Popup::close_all(&ctx);
    a.display.settings.drawing.controls = false;
    draw(&mut a, &ctx, SIZE, vec![]);
    assert!(!a.corner.header_hits.contains_key(&0));
    assert!(!a.corner.rects.keys().any(|(v, _)| *v == 0));
}

#[test]
fn a_narrow_view_drops_left_buttons_before_they_overlap() {
    for width in [1440., 1000., 860., 760.] {
        let mut a = box_app();
        a.camera.view = View::Perspective;
        let ctx = Context::default();
        for _ in 0..3 {
            a.split_view();
        }
        let size = vec2(width, 900.);
        for _ in 0..3 {
            draw(&mut a, &ctx, size, vec![]);
        }
        for (view, hits) in &a.corner.header_hits {
            let area = a.corner.areas[view];
            for (i, x) in hits.iter().enumerate() {
                assert!(x.right() <= area.right() + 0.5, "{width}: {x:?}");
                for y in &hits[i + 1..] {
                    assert!(x.intersect(*y).area() < 1., "{width}: {x:?} {y:?}");
                }
            }
            // The corner buttons always stay.
            assert!(
                a.corner.rects.contains_key(&(*view, Corner::Properties)),
                "{width}"
            );
        }
    }
}

#[test]
fn views_have_no_tab_bars_and_the_view_menu_has_their_commands() {
    use crate::app_menu::line_action;
    let (mut a, ctx) = quad();
    // No tab bar: each view's area starts where its view starts.
    for (view, area) in &a.corner.areas {
        assert!(
            (a.view_rects[view].top() - area.top()).abs() < 0.5,
            "{view}"
        );
    }
    // Only the view type and Display menus besides the corner buttons.
    // (Narrow views here may drop even those.)
    assert!(a.corner.header_hits[&a.active_view].len() <= 2 + 5);
    // The View menu: framing, split, tear off, close, navigation help.
    let view = a.active_view;
    a.camera.distance = 40.;
    a.menu_action(&ctx, line_action("Frame All"));
    assert!(a.camera.distance < 40.);
    a.menu_action(&ctx, line_action("operandi.help.navigation"));
    assert!(a.status.contains("Orbit Alt + Left drag"), "{}", a.status);
    // Split View refuses a view too narrow for two halves (VST-24):
    // the quad's last views are; the first is wide enough.
    a.menu_action(&ctx, line_action("viewport.split"));
    assert_eq!(a.views.viewports().len(), 4);
    a.activate_view(0);
    a.menu_action(&ctx, line_action("viewport.split"));
    assert_eq!(a.views.viewports().len(), 5);
    a.menu_action(&ctx, line_action("viewport.detach"));
    assert_eq!(a.views.windows.len(), 1);
    // Alone in its window the torn-off view can't be closed (the dot's
    // Delete rule); a main-window view can.
    a.menu_action(&ctx, line_action("operandi.viewport.close"));
    assert_eq!(a.views.viewports().len(), 5);
    a.activate_view(view);
    a.menu_action(&ctx, line_action("operandi.viewport.close"));
    assert_eq!(a.views.viewports().len(), 4);
    assert!(!a.views.viewports().contains(&view));
    draw(&mut a, &ctx, SIZE, vec![]);
}

#[test]
fn view_information_is_off_by_default_and_per_view() {
    let d = view_display::Drawing::default();
    assert!(!d.info);
    let (mut a, ctx) = one_view();
    let text = |out: &egui::FullOutput| {
        out.shapes.iter().any(|s| {
            matches!(&s.shape, egui::Shape::Text(t) if t.galley.job.text.contains("selected Polygon")
                || t.galley.job.text.contains("selected Item")
                || t.galley.job.text.contains("selected Vertex"))
        })
    };
    let out = draw(&mut a, &ctx, SIZE, vec![]);
    assert!(!text(&out), "hidden by default");
    a.display.settings.drawing.info = true;
    let out = draw(&mut a, &ctx, SIZE, vec![]);
    assert!(text(&out), "shown when on");
}

/// Front view, the origin's place on screen, and a Pan press at `at`.
fn pan_press(at: Vec2) -> (Operandi, Context, Pos2, Pos2) {
    let (mut a, ctx) = one_view();
    a.camera.view = View::Front;
    draw(&mut a, &ctx, SIZE, vec![]);
    let start = a.corner.rects[&(0, Corner::Pan)].center() + at;
    let origin = a.camera.project(DVec3::ZERO, a.viewport_rect).unwrap().0;
    draw(&mut a, &ctx, SIZE, vec![Event::PointerMoved(start)]);
    draw(
        &mut a,
        &ctx,
        SIZE,
        vec![pointer(start, true, Modifiers::NONE)],
    );
    (a, ctx, start, origin)
}

fn origin_now(a: &Operandi) -> Pos2 {
    a.camera.project(DVec3::ZERO, a.viewport_rect).unwrap().0
}

#[test]
fn the_mouse_movement_drives_the_drag_not_late_pointer_places() {
    // VBF-1: after the pointer is put back, a pointer place measured
    // from before the put-back (here 15 right and 4 down of home, for a
    // real move of 5 right) must not count; the mouse's own movement
    // does. No drift down, and no move counted twice.
    let (mut a, ctx, start, before) = pan_press(Vec2::ZERO);
    draw(
        &mut a,
        &ctx,
        SIZE,
        vec![Event::PointerMoved(start + vec2(10., 0.))],
    );
    for _ in 0..3 {
        draw(
            &mut a,
            &ctx,
            SIZE,
            vec![
                Event::MouseMoved(vec2(5., 0.)),
                Event::PointerMoved(start + vec2(15., 4.)),
            ],
        );
    }
    let after = origin_now(&a);
    let travel = 25. * PAN_BUTTON_RATE;
    assert!(
        (before.x - after.x - travel).abs() < 1.,
        "{before:?} {after:?}"
    );
    assert!((after.y - before.y).abs() < 0.5, "no sideways drift");
    draw(
        &mut a,
        &ctx,
        SIZE,
        vec![pointer(start, false, Modifiers::NONE)],
    );
    draw(&mut a, &ctx, SIZE, vec![]);
    assert!(a.corner.drag.is_none());
}

#[test]
fn the_first_frame_counts_from_the_press_not_the_icon_centre() {
    // A press 6 right and 6 down of the icon's centre, then 10 right:
    // the view moves 10 right only, and the release puts the pointer
    // back where it was pressed.
    let (mut a, ctx, start, before) = pan_press(vec2(6., 6.));
    draw(
        &mut a,
        &ctx,
        SIZE,
        vec![Event::PointerMoved(start + vec2(10., 0.))],
    );
    let after = origin_now(&a);
    assert!(
        (before.x - after.x - 10. * PAN_BUTTON_RATE).abs() < 1.,
        "{before:?} {after:?}"
    );
    assert!((after.y - before.y).abs() < 0.5, "no jump down");
    let out = draw(
        &mut a,
        &ctx,
        SIZE,
        vec![pointer(start, false, Modifiers::NONE)],
    );
    let back = out
        .viewport_output
        .values()
        .flat_map(|v| v.commands.iter())
        .any(|c| matches!(c, ViewportCommand::CursorPosition(p) if *p == start));
    assert!(back, "pointer back at the press");
}

#[test]
fn a_pointer_already_home_asks_for_no_put_back() {
    // Raw motion with no pointer move (the pointer is where it was put
    // back): the view moves, and no new put-back is sent.
    let (mut a, ctx, start, before) = pan_press(Vec2::ZERO);
    draw(
        &mut a,
        &ctx,
        SIZE,
        vec![Event::PointerMoved(start + vec2(10., 0.))],
    );
    draw(&mut a, &ctx, SIZE, vec![Event::MouseMoved(vec2(1., 0.))]);
    let out = draw(&mut a, &ctx, SIZE, vec![Event::MouseMoved(vec2(0., 2.))]);
    let warped = out
        .viewport_output
        .values()
        .flat_map(|v| v.commands.iter())
        .any(|c| matches!(c, ViewportCommand::CursorPosition(_)));
    assert!(!warped);
    let after = origin_now(&a);
    assert!((before.x - after.x - 11. * PAN_BUTTON_RATE).abs() < 1.);
    assert!((before.y - after.y - 2. * PAN_BUTTON_RATE).abs() < 1.);
}

fn commands(out: &egui::FullOutput) -> Vec<ViewportCommand> {
    out.viewport_output
        .values()
        .flat_map(|v| v.commands.iter().cloned())
        .collect()
}

#[test]
fn on_macos_the_pointer_is_locked_and_never_put_back_mid_drag() {
    // VBF-2: a put-back on macOS shows up in the mouse's own movement
    // as a move back, so the view shook in place. Locked: the first move
    // counts from the press, then only the mouse's own movement counts,
    // nothing is put back until the release, which unlocks and returns
    // the pointer to the press.
    let (mut a, ctx, start, before) = pan_press(Vec2::ZERO);
    a.corner.lock_pointer = Some(true);
    let out = draw(
        &mut a,
        &ctx,
        SIZE,
        vec![Event::PointerMoved(start + vec2(10., 0.))],
    );
    let cmds = commands(&out);
    assert!(cmds.contains(&ViewportCommand::CursorGrab(egui::CursorGrab::Locked)));
    assert!(
        !cmds
            .iter()
            .any(|c| matches!(c, ViewportCommand::CursorPosition(_)))
    );
    for _ in 0..4 {
        let out = draw(&mut a, &ctx, SIZE, vec![Event::MouseMoved(vec2(5., 0.))]);
        assert!(
            !commands(&out)
                .iter()
                .any(|c| matches!(c, ViewportCommand::CursorPosition(_))),
            "no put-back while locked"
        );
    }
    let after = origin_now(&a);
    assert!(
        (before.x - after.x - 30. * PAN_BUTTON_RATE).abs() < 1.,
        "{before:?} {after:?}"
    );
    assert!((after.y - before.y).abs() < 0.5);
    let out = draw(
        &mut a,
        &ctx,
        SIZE,
        vec![pointer(start + vec2(10., 0.), false, Modifiers::NONE)],
    );
    let cmds = commands(&out);
    let unlock = cmds
        .iter()
        .position(|c| *c == ViewportCommand::CursorGrab(egui::CursorGrab::None));
    let back = cmds
        .iter()
        .position(|c| *c == ViewportCommand::CursorPosition(start));
    assert!(
        unlock.is_some() && back.is_some() && unlock < back,
        "{cmds:?}"
    );
    assert!(a.corner.drag.is_none());
}

#[test]
fn esc_while_locked_unlocks_and_restores_the_view() {
    let (mut a, ctx, start, _) = pan_press(Vec2::ZERO);
    a.corner.lock_pointer = Some(true);
    let camera = a.camera.clone();
    draw(
        &mut a,
        &ctx,
        SIZE,
        vec![Event::PointerMoved(start + vec2(10., 0.))],
    );
    draw(&mut a, &ctx, SIZE, vec![Event::MouseMoved(vec2(5., 3.))]);
    let out = draw(&mut a, &ctx, SIZE, vec![key(Key::Escape)]);
    assert!(commands(&out).contains(&ViewportCommand::CursorGrab(egui::CursorGrab::None)));
    assert_eq!(a.camera.target, camera.target);
    assert!(a.corner.drag.is_none());
}
