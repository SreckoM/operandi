//! Pie fill-out part A (spec PIE-xx, 2026-12-14): the content fixes to
//! the shipped pies, the unbound extra pies, greyed "not built yet"
//! slots, icon sizes and the Layouts pie's starred layouts.
use crate::form::command_form::{IconMode, IconSize};
use crate::pie_menu::{self, Mark, Pie};
use crate::tests::box_app;
use crate::*;

fn pie(id: &str) -> Pie {
    Operandi::empty()
        .pie_named(id)
        .unwrap_or_else(|| panic!("{id} ships"))
}

fn labels(id: &str) -> Vec<Option<String>> {
    let pie = pie(id);
    (0..pie_menu::SLOTS)
        .map(|i| pie.slot(i).map(|e| e.label.clone()))
        .collect()
}

fn some(names: &[&str]) -> Vec<Option<String>> {
    names
        .iter()
        .map(|n| (!n.is_empty()).then(|| (*n).to_owned()))
        .collect()
}

/// PIE-T7: Modeling has Edge Knife (Edge Slice) at SE and Soft Drag at
/// NW; Action Centers has Pivot at NW; both run real commands.
#[test]
fn modeling_and_action_center_blanks_filled() {
    let modeling = pie(pie_menu::MODELING);
    let se = modeling.slot(3).expect("SE");
    assert_eq!(
        (se.label.as_str(), se.command.as_str()),
        ("Edge Knife", "Edge Slice")
    );
    let nw = modeling.slot(7).expect("NW");
    assert_eq!(
        (nw.label.as_str(), nw.command.as_str()),
        ("Soft Drag", "Soft Drag")
    );
    let ac = pie(pie_menu::ACTION_CENTERS);
    let nw = ac.slot(7).expect("NW");
    assert_eq!(
        (nw.label.as_str(), nw.command.as_str()),
        ("Pivot", "Action Center Pivot")
    );
    let a = box_app();
    for e in [se, nw] {
        assert!(!a.pie_status(&e.command).unknown, "{}", e.label);
    }
    assert!(!a.pie_status("Soft Drag").unknown);
}

/// PIE-04, PIE-17: the reference labels.
#[test]
fn shading_and_falloff_labels() {
    let shading = labels(pie_menu::SHADING);
    assert_eq!(shading[6].as_deref(), Some("VMap"));
    assert_eq!(shading[7].as_deref(), Some("Reflection"));
    assert_eq!(
        labels(pie_menu::FALLOFFS)[0].as_deref(),
        Some("Clear Falloffs")
    );
}

/// PIE-02, PIE-16 (PIE-E3): icon and label, large icons; a large icon
/// widens its button more than a normal one.
#[test]
fn selection_and_modeling_show_large_icons() {
    for id in [pie_menu::SELECTION, pie_menu::MODELING] {
        let pie = pie(id);
        assert_eq!(pie.icons, IconMode::Both, "{id}");
        assert_eq!(pie.icon_size, IconSize::Large, "{id}");
        let (icon, label) = pie.shows(1);
        assert!(icon.is_some() && label, "{id}: slot 1 shows icon and label");
    }
    assert!(pie_menu::icon_side(IconSize::Large) > pie_menu::icon_side(IconSize::Normal));
    assert!(pie_menu::icon_side(IconSize::Small) < pie_menu::icon_side(IconSize::Normal));
    let large = pie_menu::slot_width_sized(Some(100.), Some(28.), false, false);
    let normal = pie_menu::slot_width(Some(100.), true, false, false);
    assert!(large > normal);
}

/// PIE-19..21, PIE-23: the extra pies ship unbound, with their slots in
/// the reference places.
#[test]
fn unbound_extra_pies_ship() {
    let keys = input::default_bindings();
    for line in [
        pie_menu::SHADING_STYLES_LINE,
        pie_menu::VIEWPORT_LINE,
        pie_menu::VIEWPORTS_LINE,
        pie_menu::QUICK_LAUNCH_LINE,
    ] {
        assert_eq!(keys[line], "", "{line} ships with no key");
    }
    assert_eq!(
        labels(pie_menu::SHADING_STYLES),
        some(&[
            "Toggle Verts",
            "Wireframe",
            "Vertex Map",
            "Shaded",
            "Texture",
            "Default",
            "Gooch Tone",
            "Reflection"
        ])
    );
    assert_eq!(
        labels(pie_menu::VIEWPORT),
        some(&[
            "Top",
            "Perspective",
            "Right",
            "Front",
            "Bottom",
            "Back",
            "Left",
            "Maximize"
        ])
    );
    assert_eq!(
        labels(pie_menu::VIEWPORTS),
        some(&[
            "",
            "Color",
            "Tools",
            "Scenes",
            "",
            "UV Editor",
            "Info & Stats",
            "Graph Editor"
        ])
    );
    assert_eq!(
        labels(pie_menu::QUICK_LAUNCH),
        some(&["Tools", "", "Lists", "", "Shader Tree", "", "Presets", ""])
    );
}

/// PIE-T6: a slot whose command isn't built yet is greyed with "Not built
/// yet", keeps its place, and running it changes nothing.
#[test]
fn not_built_slots_are_greyed_in_place() {
    let mut a = box_app();
    let color = pie(pie_menu::VIEWPORTS).slot(1).expect("NE").clone();
    let status = a.pie_status(&color.command);
    assert!(!status.enabled && !status.unknown, "greyed, not red");
    assert_eq!(status.mark, Mark::Plain);
    let why = a.pie_unavailable(&color.command).expect("a reason");
    assert_eq!(why, "Not built yet: a stand-alone colour picker popover");
    let undo = a.editor.history.undo.len();
    a.execute(&color.command);
    assert!(a.status.starts_with("Not built yet"), "{}", a.status);
    assert_eq!(a.editor.history.undo.len(), undo);
}

/// PIE-10: the Layouts pie shows the starred layouts in switcher order;
/// with none starred, every layout.
#[test]
fn layouts_pie_shows_starred_layouts() {
    let mut a = box_app();
    let names = a.layouts.names();
    assert!(names.len() >= 2, "{names:?}");
    let commands = |a: &Operandi| -> Vec<String> {
        a.layouts_pie()
            .entries
            .iter()
            .flatten()
            .map(|e| e.command.clone())
            .collect()
    };
    a.layouts.stars = [names[1].clone()].into_iter().collect();
    assert_eq!(commands(&a), [format!("layout.restore {}", names[1])]);
    a.layouts.stars.clear();
    assert_eq!(commands(&a).len(), names.len().min(pie_menu::SLOTS));
}
