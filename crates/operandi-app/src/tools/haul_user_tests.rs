//! FreeHaul stage 2 (UIC-326): the user's own hauls, set on the haul icon
//! beside a Tool Properties number field, and how a drag in the 3D view
//! then drives them (several values at once, ahead of the tool's own drag,
//! a click keeping its old job).
use crate::tests::draw;
use crate::tool_form::ToolFields;
use crate::tools::haul_tests::{SIZE, haul, open_space, strip_app};
use crate::*;
use operandi_core::haul::{Axis, Button, Slot, feel};

const BEVEL: &str = "Tool:Bevel";
const RIGHT_SIDEWAYS: Slot = Slot {
    button: Button::Right,
    axis: Axis::Sideways,
};
const LEFT_SIDEWAYS: Slot = Slot {
    button: Button::Left,
    axis: Axis::Sideways,
};

/// Polygon Bevel live on the middle quad of the strip.
fn bevel_app(ctx: &Context) -> Operandi {
    let mut a = strip_app(ctx);
    a.run(Command::Mode(Mode::Polygon));
    a.editor.scene.selection.faces = vec![1].into();
    draw(&mut a, ctx, SIZE, vec![]);
    a.activate(Tool::Bevel);
    draw(&mut a, ctx, SIZE, vec![]);
    a
}

fn bevel(a: &Operandi) -> (u32, f64, f64) {
    let p = &a.editor.session.live.as_ref().unwrap().params;
    (p.bevel.segments, p.inset, p.shift)
}

fn assign(a: &mut Operandi, slot: Slot, key: &str, replace: bool) {
    let row = operandi_core::haul::row(Tool::Bevel);
    a.haul_overrides.assign(BEVEL, row, slot, key, replace);
}

#[test]
fn a_right_drag_drives_every_value_given_to_it_at_once() {
    let ctx = Context::default();
    let mut a = bevel_app(&ctx);
    // Right sideways is Segments from the factory; add Inset to it.
    assign(&mut a, RIGHT_SIDEWAYS, "inset", false);
    let (segments, inset, _) = bevel(&a);
    let from = open_space(&a);
    haul(
        &mut a,
        &ctx,
        PointerButton::Secondary,
        from,
        from + vec2(feel::WHOLE_STEP_PX * 2. + 1., 0.),
        Modifiers::NONE,
    );
    let (after_segments, after_inset, _) = bevel(&a);
    assert_eq!(after_segments, segments + 2, "{}", a.status);
    assert!(
        after_inset > inset,
        "{} -> {after_inset}: {}",
        inset,
        a.status
    );
    assert!(a.status.contains("Inset"), "{}", a.status);
}

#[test]
fn ctrl_replaces_and_clear_this_stops_a_value() {
    let ctx = Context::default();
    let mut a = bevel_app(&ctx);
    assign(&mut a, RIGHT_SIDEWAYS, "inset", true);
    let (segments, inset, _) = bevel(&a);
    let from = open_space(&a);
    let to = from + vec2(feel::WHOLE_STEP_PX * 2. + 1., 0.);
    haul(
        &mut a,
        &ctx,
        PointerButton::Secondary,
        from,
        to,
        Modifiers::NONE,
    );
    let (s1, i1, _) = bevel(&a);
    assert_eq!(s1, segments, "Segments no longer hauled");
    assert!(i1 > inset);
    // Clear This on Inset: the right drag drives nothing, so it falls
    // back to the tool's own right drag (DL-09) and Inset stays.
    let row = operandi_core::haul::row(Tool::Bevel);
    a.haul_overrides.clear_value(BEVEL, row, "inset");
    assert!(a.haul_tool(Button::Right).is_none());
    haul(
        &mut a,
        &ctx,
        PointerButton::Secondary,
        from,
        to,
        Modifiers::NONE,
    );
    assert_eq!(bevel(&a).1, i1, "{}", a.status);
}

#[test]
fn a_left_assignment_beats_the_tools_own_drag_off_the_handles() {
    let ctx = Context::default();
    let mut a = bevel_app(&ctx);
    assert!(a.haul_user_owner(Button::Left).is_none());
    assign(&mut a, LEFT_SIDEWAYS, "shift", false);
    assert!(a.haul_user_owner(Button::Left).is_some());
    let (_, inset, shift) = bevel(&a);
    let from = open_space(&a);
    haul(
        &mut a,
        &ctx,
        PointerButton::Primary,
        from,
        from + vec2(60., 0.),
        Modifiers::NONE,
    );
    let (_, after_inset, after_shift) = bevel(&a);
    assert!(
        after_shift > shift,
        "{shift} -> {after_shift}: {}",
        a.status
    );
    // The tool's own off-handle drag (Inset with Shift) didn't run.
    assert_eq!(after_inset, inset);
}

#[test]
fn one_drag_is_one_undo_step() {
    let ctx = Context::default();
    let mut a = bevel_app(&ctx);
    assign(&mut a, RIGHT_SIDEWAYS, "inset", false);
    let start = bevel(&a);
    let from = open_space(&a);
    haul(
        &mut a,
        &ctx,
        PointerButton::Secondary,
        from,
        from + vec2(feel::WHOLE_STEP_PX * 3. + 1., 0.),
        Modifiers::NONE,
    );
    assert_ne!(bevel(&a), start);
    a.run(Command::Undo);
    assert_eq!(bevel(&a), start, "{}", a.status);
}

#[test]
fn a_transform_tools_click_keeps_placing_the_action_center() {
    let ctx = Context::default();
    let mut a = strip_app(&ctx);
    a.run(Command::Mode(Mode::Polygon));
    a.editor.scene.selection.faces = vec![1].into();
    draw(&mut a, &ctx, SIZE, vec![]);
    a.activate(Tool::Move);
    draw(&mut a, &ctx, SIZE, vec![]);
    let owner = a.haul_panel_owner().expect("Move is live");
    let key = {
        // Any haulable number field of Move's panel.
        let p =
            <crate::live_fields::LiveFields as crate::tool_form::ToolFields>::params(&a).unwrap();
        let form = <crate::live_fields::LiveFields as crate::tool_form::ToolFields>::form(&a, &p);
        form.fields()
            .into_iter()
            .find(|f| crate::window_layout::tool_form_haul::haulable(f))
            .map(|f| f.row.key.clone())
            .expect("Move has a number field")
    };
    a.haul_overrides
        .assign(&owner.id(), owner.row(), RIGHT_SIDEWAYS, &key, false);
    let from = open_space(&a);
    let kind = a
        .begin_user_haul(Button::Right, from, a.viewport_rect, Modifiers::NONE)
        .expect("the user's right haul takes the press");
    match kind {
        input::GestureKind::Haul(drag) => assert_eq!(
            drag.click,
            crate::haul_view::HaulClick::PlaceCenter(Tool::Move),
            "UIC-320: a right click still places the Action Center"
        ),
        _ => panic!("not a haul"),
    }
}

#[test]
fn a_drag_on_a_fields_haul_icon_assigns_and_a_click_offers_clear() {
    let ctx = Context::default();
    let mut a = bevel_app(&ctx);
    draw(&mut a, &ctx, SIZE, vec![]);
    let cell = ctx
        .data(|d| d.get_temp::<Rect>(crate::window_layout::tool_form_haul::cell_rect_id("inset")))
        .expect("Inset has a haul icon in Tool Properties");
    let field = a.field_rects["inset"];
    assert!(
        cell.right() <= field.left(),
        "the icon is left of the field"
    );
    // Right button, dragged up: Right up now hauls Inset.
    let from = cell.center();
    draw(&mut a, &ctx, SIZE, vec![Event::PointerMoved(from)]);
    draw(
        &mut a,
        &ctx,
        SIZE,
        vec![Event::PointerButton {
            pos: from,
            button: PointerButton::Secondary,
            pressed: true,
            modifiers: Modifiers::NONE,
        }],
    );
    for k in 1..=4 {
        draw(
            &mut a,
            &ctx,
            SIZE,
            vec![Event::PointerMoved(from - vec2(0., 3. * k as f32))],
        );
    }
    draw(
        &mut a,
        &ctx,
        SIZE,
        vec![Event::PointerButton {
            pos: from - vec2(0., 12.),
            button: PointerButton::Secondary,
            pressed: false,
            modifiers: Modifiers::NONE,
        }],
    );
    let right_up = Slot {
        button: Button::Right,
        axis: Axis::Up,
    };
    let row = operandi_core::haul::row(Tool::Bevel);
    assert_eq!(
        a.haul_overrides.slots_of(BEVEL, row, "inset"),
        vec![right_up],
        "{}",
        a.status
    );
    assert!(a.status.contains("Inset"), "{}", a.status);
    // The factory's Right sideways (Segments) is untouched.
    assert_eq!(
        a.haul_overrides.targets(BEVEL, row, RIGHT_SIDEWAYS),
        vec!["bevel_segments"]
    );
}

/// Jason, 2026-12-13: the bevel family's own drag shows on its fields'
/// haul icons (Polygon Bevel Shift and Inset had none).
#[test]
fn bevel_fields_show_their_own_drag() {
    use crate::haul_view::Owner;
    use crate::window_layout::tool_form_haul::own_drag_slots;
    let left = |axis| {
        vec![Slot {
            button: Button::Left,
            axis,
        }]
    };
    assert_eq!(
        own_drag_slots(Owner::Tool(Tool::Bevel), "shift"),
        left(Axis::Up)
    );
    assert_eq!(
        own_drag_slots(Owner::Tool(Tool::Bevel), "inset"),
        left(Axis::Sideways)
    );
    assert_eq!(
        own_drag_slots(Owner::Tool(Tool::EdgeBevel), "chamfer_offset"),
        left(Axis::Sideways)
    );
    assert_eq!(
        own_drag_slots(Owner::Tool(Tool::EdgeBevel), "ebc_mitering"),
        left(Axis::Up)
    );
    assert_eq!(
        own_drag_slots(Owner::Tool(Tool::SmoothShift), "sst_offset"),
        left(Axis::Sideways)
    );
    assert!(own_drag_slots(Owner::Tool(Tool::Move), "shift").is_empty());
}

/// Where `want` was drawn this frame (its centre), to click it.
fn find_text(out: &egui::FullOutput, want: &str) -> Option<Pos2> {
    fn walk(shape: &egui::Shape, want: &str, found: &mut Option<Pos2>) {
        match shape {
            egui::Shape::Text(t) if t.galley.text() == want => {
                *found = Some(t.pos + t.galley.rect.center().to_vec2())
            }
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, want, found)),
            _ => {}
        }
    }
    let mut found = None;
    for c in &out.shapes {
        walk(&c.shape, want, &mut found);
    }
    found
}

/// A press and release of `button` at `at`, then a settled frame.
fn click_at(a: &mut Operandi, ctx: &Context, at: Pos2, button: PointerButton) -> egui::FullOutput {
    let press = |pressed| Event::PointerButton {
        pos: at,
        button,
        pressed,
        modifiers: Modifiers::NONE,
    };
    draw(a, ctx, SIZE, vec![Event::PointerMoved(at)]);
    draw(a, ctx, SIZE, vec![press(true)]);
    draw(a, ctx, SIZE, vec![press(false)]);
    draw(a, ctx, SIZE, vec![])
}

/// Right-clicks Inset's haul icon and picks `entry` from its menu.
fn pick_from_inset_menu(a: &mut Operandi, ctx: &Context, entry: &str) {
    pick_from_menu(a, ctx, "inset", entry);
}

/// Right-clicks field `key`'s haul icon and picks `entry` from its menu.
fn pick_from_menu(a: &mut Operandi, ctx: &Context, key: &str, entry: &str) {
    draw(a, ctx, SIZE, vec![]);
    let cell = ctx
        .data(|d| d.get_temp::<Rect>(crate::window_layout::tool_form_haul::cell_rect_id(key)))
        .unwrap_or_else(|| panic!("{key} has a haul icon"));
    let out = click_at(a, ctx, cell.center(), PointerButton::Secondary);
    let at = find_text(&out, entry).unwrap_or_else(|| panic!("the menu lists {entry}"));
    assert!(
        find_text(&out, "Clear This Hauling Assignment").is_some(),
        "the clear entries stay"
    );
    click_at(a, ctx, at, PointerButton::Primary);
}

/// Jason, 2026-12-14: right-click a haul icon to change its assignment
/// (UIC-326, provisional OH-Q13).
#[test]
fn the_haul_icons_menu_changes_and_removes_an_assignment() {
    let ctx = Context::default();
    let mut a = bevel_app(&ctx);
    let row = operandi_core::haul::row(Tool::Bevel);
    let middle_up = Slot {
        button: Button::Middle,
        axis: Axis::Up,
    };
    let right_up = Slot {
        button: Button::Right,
        axis: Axis::Up,
    };
    assign(&mut a, middle_up, "inset", false);
    // An unticked entry moves Inset to that button and direction.
    pick_from_inset_menu(&mut a, &ctx, "Right Drag Up and Down");
    assert_eq!(
        a.haul_overrides.slots_of(BEVEL, row, "inset"),
        vec![right_up],
        "{}",
        a.status
    );
    assert!(a.status.contains("Inset"), "{}", a.status);
    // Segments keeps the factory's Right sideways.
    assert_eq!(
        a.haul_overrides.targets(BEVEL, row, RIGHT_SIDEWAYS),
        vec!["bevel_segments"]
    );
    // The ticked entry takes it off again.
    pick_from_inset_menu(&mut a, &ctx, "Right Drag Up and Down");
    assert!(
        a.haul_overrides.slots_of(BEVEL, row, "inset").is_empty(),
        "{}",
        a.status
    );
    // The tool's own left drag still hauls Inset, so its entry is greyed
    // and the click changes nothing.
    pick_from_inset_menu(&mut a, &ctx, "Left Drag Sideways");
    assert!(a.haul_overrides.slots_of(BEVEL, row, "inset").is_empty());
    assert_eq!(
        crate::window_layout::tool_form_haul::own_drag_slots(
            crate::haul_view::Owner::Tool(Tool::Bevel),
            "inset"
        ),
        vec![LEFT_SIDEWAYS]
    );
}

/// FreeHaul stage 4 (Jason 2026-12-14): Save Hauling as Default writes
/// the tool's hauls to the data folder and a new session starts with
/// them; Restore Factory Hauling forgets them.
#[test]
fn saved_haul_defaults_come_back_in_the_next_session() {
    let ctx = Context::default();
    let mut a = bevel_app(&ctx);
    let row = operandi_core::haul::row(Tool::Bevel);
    let middle_up = Slot {
        button: Button::Middle,
        axis: Axis::Up,
    };
    a.haul_overrides
        .reassign(BEVEL, row, middle_up, "bevel_segments");
    pick_from_inset_menu(&mut a, &ctx, "Save Hauling as Default");
    assert!(a.environment.paths().hauling().exists(), "{}", a.status);
    // Changed again this session, then Load Default brings back the save.
    a.haul_overrides.clear_all(BEVEL);
    pick_from_inset_menu(&mut a, &ctx, "Load Default Hauling");
    assert_eq!(
        a.haul_overrides.slots_of(BEVEL, row, "bevel_segments"),
        vec![middle_up]
    );
    // A fresh session reading the same data folder starts with it.
    a.haul_overrides = Default::default();
    a.load_saved_hauls();
    assert_eq!(
        a.haul_overrides.slots_of(BEVEL, row, "bevel_segments"),
        vec![middle_up]
    );
    pick_from_inset_menu(&mut a, &ctx, "Restore Factory Hauling");
    assert_eq!(
        a.haul_overrides.slots_of(BEVEL, row, "bevel_segments"),
        vec![RIGHT_SIDEWAYS]
    );
    a.haul_overrides = Default::default();
    a.load_saved_hauls();
    assert!(!a.haul_overrides.touched(BEVEL), "nothing saved any more");
}

/// Jason 2026-12-14: pointing at a value with no haul shows its empty
/// icon, so any number can be given one.
#[test]
fn pointing_at_a_row_shows_its_empty_haul_icon() {
    let ctx = Context::default();
    let mut a = bevel_app(&ctx);
    a.haul_overrides.clear_all(BEVEL);
    draw(&mut a, &ctx, SIZE, vec![]);
    // A number with a haul icon whose own drag doesn't haul it either.
    let own = |k: &str| {
        crate::window_layout::tool_form_haul::own_drag_slots(
            crate::haul_view::Owner::Tool(Tool::Bevel),
            k,
        )
    };
    let key = a
        .field_rects
        .keys()
        .find(|k| {
            own(k).is_empty()
                && ctx
                    .data(|d| {
                        d.get_temp::<Rect>(crate::window_layout::tool_form_haul::cell_rect_id(k))
                    })
                    .is_some()
        })
        .cloned()
        .expect("Bevel has a number with no haul");
    let field = a.field_rects[&key];
    let painted = |out: &egui::FullOutput| out.shapes.len();
    draw(&mut a, &ctx, SIZE, vec![Event::PointerMoved(pos2(5., 5.))]);
    let away = painted(&draw(&mut a, &ctx, SIZE, vec![]));
    draw(
        &mut a,
        &ctx,
        SIZE,
        vec![Event::PointerMoved(field.center())],
    );
    let over = painted(&draw(&mut a, &ctx, SIZE, vec![]));
    assert!(over > away, "the faint mouse is drawn: {away} -> {over}");
}

/// Jason 2026-12-14: any number on a tool takes a haul, Spike's included
/// (its own panel, no editor tool). Its left button stays the tool's.
#[test]
fn spikes_strength_takes_a_right_haul_but_not_a_left_one() {
    let ctx = Context::default();
    let mut a = strip_app(&ctx);
    a.run(Command::Mode(Mode::Polygon));
    a.editor.scene.selection.faces = vec![1].into();
    a.execute("Spike");
    draw(&mut a, &ctx, SIZE, vec![]);
    let spike = "Panel:Spike";
    let strength = |a: &Operandi| {
        crate::polygons::spike_panel::SpikeFields::params(a)
            .map(|p| {
                let form = crate::polygons::spike_panel::SpikeFields::form(a, &p);
                form.fields()
                    .into_iter()
                    .find(|f| f.row.key == "spi_strength")
                    .map(|f| match &f.bind {
                        crate::tool_form::Bind::Number { get, .. } => get(&p),
                        _ => f64::NAN,
                    })
                    .unwrap()
            })
            .expect("Spike is on")
    };
    // The menu greys the left button and moves the value to the right.
    pick_from_menu(&mut a, &ctx, "spi_strength", "Left Drag Sideways");
    assert!(
        a.haul_overrides
            .slots_of(spike, None, "spi_strength")
            .is_empty()
    );
    pick_from_menu(&mut a, &ctx, "spi_strength", "Right Drag Sideways");
    assert_eq!(
        a.haul_overrides.slots_of(spike, None, "spi_strength"),
        vec![RIGHT_SIDEWAYS],
        "{}",
        a.status
    );
    let before = strength(&a);
    let from = open_space(&a);
    haul(
        &mut a,
        &ctx,
        PointerButton::Secondary,
        from,
        from + vec2(80., 0.),
        Modifiers::NONE,
    );
    assert!(
        strength(&a) > before,
        "{before} -> {}: {}",
        strength(&a),
        a.status
    );
}
