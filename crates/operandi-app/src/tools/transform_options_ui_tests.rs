//! Parity batch 4 transform rows in the live panel (spec
//! transform-parity-2026-12-03 TX-01..TX-07).
use crate::live_fields::{LiveFields, LiveP};
use crate::tool_form::{Bind, Item, ToolFields};
use crate::*;

fn live(tool: Tool, mode: Mode) -> Operandi {
    let mut a = Operandi::empty();
    a.run(Command::NewMesh);
    a.editor.scene.active_mut().unwrap().mesh =
        operandi_core::CubeShape::default().mesh().unwrap().into();
    a.run(Command::Mode(mode));
    let s = &mut a.editor.scene.selection;
    s.vertices = (0..8).collect();
    s.faces = (0..6).collect();
    a.activate(tool);
    assert!(
        a.editor.session.live.is_some(),
        "{tool:?} {mode:?}: {}",
        a.status
    );
    a
}

/// Each row by key: its label and greyed reason.
fn rows(a: &Operandi) -> Vec<(String, String, Option<String>)> {
    let p = LiveFields::params(a).unwrap();
    LiveFields::form(a, &p)
        .items
        .iter()
        .filter_map(|item| match item {
            Item::Field(f) => Some((
                f.row.key.clone(),
                f.row.label.clone(),
                f.disabled_tip.clone(),
            )),
            _ => None,
        })
        .collect()
}
fn row(a: &Operandi, key: &str) -> Option<Option<String>> {
    rows(a).into_iter().find(|r| r.0 == key).map(|r| r.2)
}
fn toggle(a: &mut Operandi, key: &str) {
    let mut p: LiveP = LiveFields::params(a).unwrap();
    let form = LiveFields::form(a, &p);
    let field = form
        .fields()
        .into_iter()
        .find(|f| f.row.key == key)
        .unwrap();
    let Bind::Check { get, set } = &field.bind else {
        panic!("{key} is a checkbox");
    };
    let on = get(&p);
    set(&mut p, !on);
    LiveFields::publish(a, p).unwrap();
}

#[test]
fn transform_switches_sit_above_and_grey_the_rows_they_guard() {
    let mut a = live(Tool::Transform, Mode::Vertex);
    let keys: Vec<String> = rows(&a).into_iter().map(|r| r.0).collect();
    let at = |k: &str| keys.iter().position(|x| x == k).unwrap();
    assert!(at("transform_translate") < at("delta0"));
    assert_eq!(row(&a, "delta0"), Some(None));
    toggle(&mut a, "transform_translate");
    let p = &a.editor.session.live.as_ref().unwrap().params;
    assert!(!p.transform_parts.translate);
    for k in ["delta0", "delta1", "delta2"] {
        assert_eq!(
            row(&a, k),
            Some(Some("Turn on Translate first".into())),
            "{k}"
        );
    }
    assert_eq!(row(&a, "rotation_delta0"), Some(None));
    toggle(&mut a, "transform_scale");
    assert_eq!(
        row(&a, "scale_delta2"),
        Some(Some("Turn on Scale first".into()))
    );
}

#[test]
fn slip_uvs_and_negative_scale_show_in_component_modes() {
    for tool in [
        Tool::Move,
        Tool::Rotate,
        Tool::Scale,
        Tool::Transform,
        Tool::Jitter,
    ] {
        let a = live(tool, Mode::Vertex);
        assert_eq!(row(&a, "slip_uvs"), Some(None), "{tool:?}");
        assert!(
            row(&a, "transform_morph").unwrap().is_some(),
            "Morph is greyed"
        );
    }
    let mut a = live(Tool::Scale, Mode::Polygon);
    assert_eq!(row(&a, "negative_scale"), Some(None));
    toggle(&mut a, "slip_uvs");
    assert!(a.editor.session.live.as_ref().unwrap().params.slip_uvs);
    let a = live(Tool::Move, Mode::Item);
    assert_eq!(row(&a, "slip_uvs"), None, "no Slip UVs on items");
}

#[test]
fn smooth_has_slip_uvs_but_no_morph() {
    // LO-06: Smooth's Slip UVs row, without the transform tools' Morph.
    let a = live(Tool::Smooth, Mode::Vertex);
    assert_eq!(row(&a, "slip_uvs"), Some(None));
    assert_eq!(row(&a, "transform_morph"), None);
}

#[test]
fn hands_on_rows_are_stored_and_greyed() {
    let a = live(Tool::Transform, Mode::Vertex);
    assert_eq!(
        row(&a, "transform_pivot"),
        Some(Some("Only applies to items".into()))
    );
    for key in [
        "transform_haul",
        "transform_absolute_handle",
        "transform_normal_maps",
    ] {
        assert!(row(&a, key).unwrap().is_some(), "{key}");
    }
    let a = live(Tool::Transform, Mode::Item);
    assert!(
        row(&a, "transform_pivot")
            .unwrap()
            .is_some_and(|why| why.starts_with("Not measured yet"))
    );
    let a = live(Tool::Jitter, Mode::Vertex);
    assert!(row(&a, "jitter_lock_stacked").unwrap().is_some());
}

#[test]
fn radial_align_handle_positions_are_stored_and_greyed() {
    // TX-07: Center X/Y/Z and Radial Handle X/Y/Z, stored only.
    // One polygon of the cube: its border is the loop Radial Align needs.
    let mut a = live(Tool::Transform, Mode::Polygon);
    a.editor.scene.selection.faces = vec![0].into();
    a.activate(Tool::RadialAlign);
    assert!(a.editor.session.live.is_some(), "{}", a.status);
    let rows = rows(&a);
    // PF-11a: Center waits for the click that places the handles.
    for (key, label, why) in [
        ("radial_center0", "Center X", "Click in the view"),
        // A vector names its field on the X row only.
        ("radial_center2", "Z", "Click in the view"),
        ("radial_handle0", "Radial Handle X", "Not measured yet"),
        ("radial_handle1", "Y", "Not measured yet"),
    ] {
        let r = rows.iter().find(|r| r.0 == key).expect(key);
        assert_eq!(r.1, label);
        assert!(r.2.as_deref().is_some_and(|w| w.starts_with(why)), "{key}");
    }
    let p = &a.editor.session.live.as_ref().unwrap().params.hands_on;
    assert_eq!(p.radial_center, None);
    assert_eq!(p.radial_handle, DVec3::ZERO);
    // Only Radial Align has them.
    let a = live(Tool::Jitter, Mode::Vertex);
    assert_eq!(row(&a, "radial_center0"), None);
}

#[test]
fn negative_scale_greys_with_scale_off() {
    // Jason 2026-12-05: a switched-off part's rows grey (UIC-117), as the
    // reference hides them.
    let mut a = live(Tool::Transform, Mode::Vertex);
    assert_eq!(row(&a, "negative_scale"), Some(None));
    toggle(&mut a, "transform_scale");
    assert_eq!(
        row(&a, "negative_scale"),
        Some(Some("Turn on Scale first".into()))
    );
}
