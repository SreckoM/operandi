//! The two weight map pop-ups Steve reported on 12-14: the New Weight Map
//! form closed on a click in its Name field (#1378), and the Falloff
//! menu's Weight Map choice did nothing when clicked (#1377).
use crate::tests::{draw, pointer};
use crate::*;

const SIZE: Vec2 = vec2(2560., 1600.);

/// An app with a cube holding two weight maps, "Mask" selected last
/// ("Bend" made first), and the Sculpt toolbox showing.
fn app(ctx: &Context) -> Operandi {
    theme::install(ctx);
    let mut a = Operandi::empty();
    a.run(Command::NewMesh);
    let i = a
        .editor
        .scene
        .item_index(a.editor.scene.selection.item.unwrap())
        .unwrap();
    a.editor.scene.items[i].mesh = operandi_core::cube_geometry(DVec3::ZERO, DVec3::ONE)
        .unwrap()
        .into();
    for name in ["Bend", "Mask"] {
        a.run(Command::NewWeightMap {
            name: name.into(),
            value: Some(0.5),
        });
    }
    a.category = toolbox::Category::Sculpt;
    for _ in 0..3 {
        draw(&mut a, ctx, SIZE, vec![]);
    }
    a
}

/// A click (press and release in one frame, then a quiet frame).
fn click(a: &mut Operandi, ctx: &Context, at: Pos2) {
    draw(a, ctx, SIZE, vec![Event::PointerMoved(at)]);
    draw(
        a,
        ctx,
        SIZE,
        vec![
            pointer(at, true, Modifiers::NONE),
            pointer(at, false, Modifiers::NONE),
        ],
    );
    draw(a, ctx, SIZE, vec![]);
}

fn rect(a: &Operandi, key: &str) -> Rect {
    let rects = &a.toolbox_rects;
    rects
        .get(key)
        .or_else(|| a.layouts.mode_bar_rects.get(key))
        .copied()
        .unwrap_or_else(|| panic!("{key} is drawn; drawn: {:?}", rects.keys()))
}

#[test]
fn clicking_the_new_weight_map_name_keeps_the_form_open() {
    let ctx = Context::default();
    let mut a = app(&ctx);
    let button = rect(&a, "New Weight Map").center();
    click(&mut a, &ctx, button);
    let name = rect(&a, "New Weight Map Name").center();
    click(&mut a, &ctx, name);
    assert!(
        a.toolbox_rects.contains_key("New Weight Map Name"),
        "#1378: the form closed on a click in its Name field"
    );
    // The field takes typing, and OK still makes the map.
    draw(&mut a, &ctx, SIZE, vec![Event::Text("X".into())]);
    assert!(
        a.sculpt.new_map.name.ends_with('X'),
        "{}",
        a.sculpt.new_map.name
    );
}

#[test]
fn the_falloff_menu_weight_map_choice_picks_a_map() {
    let ctx = Context::default();
    let mut a = app(&ctx);
    assert_eq!(a.editor.selected_weight_map.as_deref(), Some("Mask"));
    let falloff = rect(&a, "Falloff").center();
    click(&mut a, &ctx, falloff);
    let row = rect(&a, "Falloff Weight Map").center();
    // A submenu opens on hover or click.
    click(&mut a, &ctx, row);
    let bend = rect(&a, "Weight Map: Bend").center();
    click(&mut a, &ctx, bend);
    assert_eq!(
        a.editor.selected_weight_map.as_deref(),
        Some("Bend"),
        "#1377: {}",
        a.status
    );
    // (none) clears it.
    click(&mut a, &ctx, falloff);
    let row = rect(&a, "Falloff Weight Map").center();
    click(&mut a, &ctx, row);
    let none = rect(&a, "Weight Map: (none)").center();
    click(&mut a, &ctx, none);
    assert_eq!(a.editor.selected_weight_map, None, "{}", a.status);
}
