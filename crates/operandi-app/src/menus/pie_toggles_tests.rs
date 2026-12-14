//! The Viewport Toggles pie (`pie.toggles`, Ctrl+1): its slots and the
//! Background Shading toggle (PF-08).
use crate::pie_menu::{self, Mark, Pie};
use crate::tests::box_app;
use crate::*;

fn pie() -> Pie {
    Operandi::empty()
        .pie_named(pie_menu::TOGGLES)
        .expect("the Viewport Toggles pie ships")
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

/// PF-08 / spec PIE-03 (PIE-T1): clockwise from the top, the full
/// "Toggle …" labels of Jason's screenshot; every slot runs a
/// command Operandi knows.
#[test]
fn toggles_pie_slots() {
    let pie = pie();
    let labels: Vec<Option<&str>> = (0..pie_menu::SLOTS)
        .map(|i| pie.slot(i).map(|e| e.label.as_str()))
        .collect();
    assert_eq!(
        labels,
        [
            Some("Toggle Lights"),
            Some("Toggle Cameras"),
            Some("Toggle Wireframe"),
            Some("Toggle Verts"),
            Some("Toggle Grid Work Plane"),
            Some("Toggle Background Shading"),
            Some("Toggle Texture Locators"),
            Some("Toggle Locators"),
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

/// PF-08 (Jason 2026-12-14): Toggle Background Shading flips Make
/// Inactive Same As Active and nothing else: the inactive meshes' own
/// style, the viewport's gradient backdrop and the undo stack stay put.
#[test]
fn background_shading_flips_inactive_same_as_active() {
    let mut a = box_app();
    let undo = a.editor.history.undo.len();
    let backdrop = a.display.settings.drawing.background;
    a.set_inactive_style(view_display::Style::Wireframe);
    let line = slot("Toggle Background Shading");
    let same = |a: &Operandi| a.display.settings.drawing.inactive_same_as_active;
    let before = same(&a);
    assert_eq!(a.pie_status(&line).mark, Mark::Toggle(before));
    a.execute(&line);
    assert_eq!(same(&a), !before, "{}", a.status);
    assert_eq!(a.pie_status(&line).mark, Mark::Toggle(!before));
    a.execute(&line);
    assert_eq!(same(&a), before, "{}", a.status);
    assert!(a.inactive_style_is(view_display::Style::Wireframe));
    assert_eq!(a.display.settings.drawing.background, backdrop);
    assert_eq!(a.editor.history.undo.len(), undo);
}

/// The two locator toggles flip their Viewport Properties settings.
#[test]
fn locator_toggles_flip_the_view_settings() {
    let mut a = box_app();
    let d = |a: &Operandi| {
        let d = a.display.settings.drawing;
        (d.texture_locators, d.locators)
    };
    let (tex, loc) = d(&a);
    a.execute(&slot("Toggle Texture Locators"));
    assert_eq!(d(&a), (!tex, loc));
    a.execute(&slot("Toggle Locators"));
    assert_eq!(d(&a), (!tex, !loc));
}
