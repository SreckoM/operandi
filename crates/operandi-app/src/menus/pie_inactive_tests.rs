//! The Inactive Meshes pie (pie_inactive.rs, Ctrl+6): its slots, its key,
//! the toggles and the inactive shading styles.
use crate::pie_menu::{self, Mark, Pie};
use crate::tests::{box_app, draw};
use crate::*;

const SIZE: Vec2 = vec2(1200., 800.);
const AT: Pos2 = pos2(600., 400.);

fn pie() -> Pie {
    Operandi::empty()
        .pie_named(pie_menu::INACTIVE)
        .expect("the Inactive Meshes pie ships")
}

fn ctrl_6(pressed: bool) -> Event {
    Event::Key {
        key: Key::Num6,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: Modifiers::CTRL,
    }
}

/// The pie's slot whose label is `label`.
fn slot(label: &str) -> String {
    let pie = pie();
    (0..pie_menu::SLOTS)
        .find_map(|i| pie.slot(i).filter(|e| e.label == label))
        .unwrap_or_else(|| panic!("no slot {label}"))
        .command
        .clone()
}

/// Ctrl+6 by default; spec PIE-08 / PIE-T2: Invisible at the top,
/// Wireframe top right, Flat Shaded on the right, Show Weightmaps at the
/// bottom and Same as Active top left. Every slot runs a command Operandi
/// knows.
#[test]
fn inactive_pie_slots_and_key() {
    assert_eq!(input::default_bindings()[pie_menu::INACTIVE_LINE], "Ctrl+6");
    let pie = pie();
    assert_eq!(pie.title, "Background Mesh Display");
    let labels: Vec<Option<&str>> = (0..pie_menu::SLOTS)
        .map(|i| pie.slot(i).map(|e| e.label.as_str()))
        .collect();
    assert_eq!(
        labels,
        [
            Some("Invisible"),
            Some("Wireframe"),
            Some("Flat Shaded"),
            None,
            Some("Show Weightmaps"),
            None,
            None,
            Some("Same as Active"),
        ]
    );
    let a = box_app();
    for i in 0..pie_menu::SLOTS {
        if let Some(e) = pie.slot(i) {
            let status = a.pie_status(&e.command);
            assert!(!status.unknown && status.enabled, "{}", e.label);
        }
    }
}

/// Hold Ctrl+6 over the view, point up, let go: the inactive meshes are
/// hidden, the slot shows ticked, and nothing goes on the undo stack.
#[test]
fn ctrl_6_flick_up_makes_inactive_invisible() {
    let mut a = box_app();
    let ctx = Context::default();
    let undo = a.editor.history.undo.len();
    assert!(!a.display.settings.drawing.inactive_invisible);
    draw(&mut a, &ctx, SIZE, vec![Event::PointerMoved(AT)]);
    a.native_numbers = vec![crate::native::NumberKey {
        digit: 6,
        keypad: false,
        pressed: true,
    }];
    draw(&mut a, &ctx, SIZE, vec![ctrl_6(true)]);
    assert_eq!(
        a.pie.as_ref().map(|p| p.pie.name.as_str()),
        Some(pie_menu::INACTIVE),
        "{}",
        a.status
    );
    let top = a.pie.as_ref().unwrap().rect(0).center();
    draw(&mut a, &ctx, SIZE, vec![Event::PointerMoved(top)]);
    draw(&mut a, &ctx, SIZE, vec![ctrl_6(false)]);
    assert!(a.pie.is_none());
    assert!(
        a.display.settings.drawing.inactive_invisible,
        "{}",
        a.status
    );
    assert_eq!(a.pie_status(&slot("Invisible")).mark, Mark::Toggle(true));
    assert_eq!(a.editor.history.undo.len(), undo);
}

/// Invisible, Same as Active and Show Weightmaps each flip their Viewport
/// Properties setting and back, as the view header's buttons do.
#[test]
fn inactive_toggles_flip_the_view_settings() {
    let mut a = box_app();
    let d = |a: &Operandi| {
        let d = a.display.settings.drawing;
        (d.inactive_invisible, d.inactive_same_as_active, d.weights)
    };
    for (label, after) in [
        ("Invisible", (true, false, false)),
        ("Same as Active", (false, true, false)),
        ("Show Weightmaps", (false, false, true)),
    ] {
        let line = slot(label);
        assert_eq!(a.pie_status(&line).mark, Mark::Toggle(false), "{label}");
        a.execute(&line);
        assert_eq!(d(&a), after, "{label}: {}", a.status);
        assert_eq!(a.pie_status(&line).mark, Mark::Toggle(true), "{label}");
        // The header's lit state reads the same field (UIC-223).
        a.execute(&line);
        assert_eq!(d(&a), (false, false, false), "{label}");
    }
    a.execute(&slot("Invisible"));
    assert!(a.line_state("view3d.inactiveInvisible").unwrap().on);
}

/// Wireframe and Flat Shaded set the inactive meshes' style (Flat Shaded
/// is the flat, unlit Solid style), leave the active meshes alone and
/// turn the overrides that would hide it off. Each shows its dot only
/// while the inactive meshes really draw that way.
#[test]
fn inactive_styles_set_the_inactive_group() {
    use view_display::Style;
    let mut a = box_app();
    let active = a.display.settings.active.style;
    let (wire, flat) = (slot("Wireframe"), slot("Flat Shaded"));
    a.display.settings.drawing.inactive_invisible = true;
    a.display.settings.drawing.inactive_same_as_active = true;
    assert_eq!(a.pie_status(&wire).mark, Mark::Choice(false));

    a.execute(&wire);
    let s = a.display.settings;
    assert_eq!(s.inactive.style, Style::Wireframe, "{}", a.status);
    assert_eq!(s.active.style, active);
    assert!(!s.drawing.inactive_invisible && !s.drawing.inactive_same_as_active);
    assert_eq!(a.pie_status(&wire).mark, Mark::Choice(true));
    assert_eq!(a.pie_status(&flat).mark, Mark::Choice(false));
    assert_eq!(a.status, "Inactive meshes: Wireframe");

    a.execute(&flat);
    assert_eq!(a.display.settings.inactive.style, Style::Solid);
    assert_eq!(a.pie_status(&flat).mark, Mark::Choice(true));
    assert_eq!(a.pie_status(&wire).mark, Mark::Choice(false));
    // Invisible on again: no style is what they draw with.
    a.execute(&slot("Invisible"));
    assert_eq!(a.pie_status(&flat).mark, Mark::Choice(false));
    // Typed, like any other phrase.
    a.execute("inactive shading gooch");
    assert_eq!(a.display.settings.inactive.style, Style::Gooch);
    assert!(!a.display.settings.drawing.inactive_invisible);
}

/// A saved input map that already gives Ctrl+6 to another action keeps
/// it; the pie then starts with no key.
#[test]
fn a_saved_ctrl_6_keeps_its_action() {
    let dir = std::env::temp_dir().join(format!("operandi-pie-inactive-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("input_map.json");
    std::fs::write(&path, r#"{"Top View":"Ctrl+6"}"#).unwrap();
    let loaded = input::load_bindings(&path);
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(loaded["Top View"], "Ctrl+6");
    assert_eq!(loaded[pie_menu::INACTIVE_LINE], "");
}
