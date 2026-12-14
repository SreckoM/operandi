//! Pie fill-out part B (spec PIE-06, 07, 09, 11, 12, 14, 15, 22; PIE-E2,
//! PIE-T3..T6): the new pies, their keys, the Topology Pen option slots
//! and the Brushes pie's tool-scoped B.
use crate::pie_menu::{self, Mark, Pie};
use crate::tests::{box_app, draw};
use crate::*;
use operandi_core::PenMode;

const SIZE: Vec2 = vec2(1200., 800.);
const AT: Pos2 = pos2(600., 400.);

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

/// The command of the slot labelled `label` in pie `id`.
fn line(id: &str, label: &str) -> String {
    let pie = pie(id);
    (0..pie_menu::SLOTS)
        .find_map(|i| pie.slot(i).filter(|e| e.label == label))
        .unwrap_or_else(|| panic!("{id}: no slot {label}"))
        .command
        .clone()
}

/// A 4 x 4 grid in Vertex mode, for the Topology Pen.
fn grid_app() -> Operandi {
    let mut a = Operandi::empty();
    a.run(Command::NewMesh);
    let mut mesh = operandi_core::Mesh::default();
    for j in 0..5 {
        for i in 0..5 {
            mesh.vertices
                .push(DVec3::new(i as f64 - 2., j as f64 - 2., 0.));
        }
    }
    for j in 0..4u32 {
        for i in 0..4u32 {
            let a = j * 5 + i;
            mesh.faces
                .push(crate::tests::face(vec![a, a + 1, a + 6, a + 5]));
        }
    }
    a.editor.scene.active_mut().unwrap().mesh = mesh.into();
    a.run(Command::Mode(Mode::Vertex));
    a
}

fn pen(a: &Operandi) -> operandi_core::TopologyPenOptions {
    a.editor
        .session
        .live
        .as_ref()
        .expect("the pen is live")
        .params
        .topology_pen
}

/// Spec section 5: the new default keys.
#[test]
fn new_pies_have_their_keys() {
    let keys = input::default_bindings();
    for (line, key) in [
        (pie_menu::TOPOLOGY_LINE, "Ctrl+4"),
        (pie_menu::TOPOLOGY_PEN_LINE, "Ctrl+5"),
        (pie_menu::VIEWPORT_RESTORE_LINE, "Ctrl+Shift+`"),
        (pie_menu::PALETTES_LINE, "Alt+`"),
        (pie_menu::TOOL_PALETTES_LINE, "Shift+`"),
        (crate::pie_menu::BRUSHES_LINE, "B"),
        (pie_menu::ANIMATE_LINE, ""),
        (pie_menu::VIEWPORT_RESTORE_MORE_LINE, ""),
    ] {
        assert_eq!(keys[line], key, "{line}");
    }
    assert!(
        input::bindings_valid(&keys),
        "no clashes in the factory map"
    );
    assert!(!input::keys_clash(crate::pie_menu::BRUSHES_LINE, "Bevel"));
    assert!(!input::keys_clash(
        crate::pie_menu::BRUSHES_LINE,
        "Edge Bevel"
    ));
}

/// PIE-06..15, 22: every new pie's slots in the reference places.
#[test]
fn new_pies_slots() {
    assert_eq!(
        labels(pie_menu::TOPOLOGY),
        some(&[
            "Topo Pen",
            "Pen",
            "Topology Sketch",
            "Toggle Verts",
            "Topology Mode",
            "Soft Selection",
            "Lazy Selection",
            "Bridge"
        ])
    );
    assert_eq!(
        labels(pie_menu::TOPOLOGY_PEN),
        some(&[
            "Backface",
            "Edge Loop",
            "Edge Slide",
            "",
            "Mode",
            "",
            "Slip UVs",
            "Inner Snap"
        ])
    );
    assert_eq!(
        pie(pie_menu::TOPOLOGY_PEN).slot(4).unwrap().sub.as_deref(),
        Some(pie_menu::TOPOLOGY_PEN_MODE),
        "Mode opens its chooser as a sub-pie (PIE-E1 fallback)"
    );
    assert_eq!(
        labels(pie_menu::VIEWPORT_RESTORE),
        some(&[
            "Split Vertical",
            "UV",
            "Split Horizontal",
            "Preview",
            "Remove",
            "Preset Browser",
            "Graph Editor",
            "3D Model"
        ])
    );
    assert_eq!(
        labels(pie_menu::PALETTES),
        some(&[
            "Items",
            "Shading",
            "Channel Links",
            "Channels",
            "Graph Editor",
            "3D View",
            "Groups",
            "Camera View"
        ])
    );
    assert_eq!(
        labels(pie_menu::TOOL_PALETTES),
        some(&[
            "Model Toolbar",
            "Sculpt & Paint Toolbar",
            "Animate Toolbar",
            "Tool Properties",
            "Item Properties",
            "Display & Assembly Properties",
            "Curves",
            "Snaps"
        ])
    );
    assert_eq!(
        labels(pie_menu::ANIMATE),
        some(&[
            "Key Animated Items",
            "Apply Changes",
            "Next Key",
            "Preview GL 1/2",
            "Play",
            "Camera View",
            "Previous Key",
            "Discard Changes"
        ])
    );
    assert_eq!(
        labels(crate::pie_menu::BRUSHES),
        some(&[
            "Hard",
            "Smooth",
            "Sphere",
            "Procedural",
            "Texture",
            "Stamp",
            "Browse",
            ""
        ])
    );
    assert_eq!(
        labels(pie_menu::VIEWPORT_RESTORE_MORE),
        some(&[
            "UV",
            "3D Ani",
            "Preview",
            "Preset Browser",
            "Remove",
            "Graph Editor",
            "New Palette",
            "3D Model"
        ])
    );
}

/// PIE-T6: every slot of the new pies runs a command Operandi knows (no
/// red slot); missing commands are greyed "Not built yet" in place.
#[test]
fn new_pies_have_no_unknown_slots() {
    let a = box_app();
    for id in [
        pie_menu::TOPOLOGY,
        pie_menu::TOPOLOGY_PEN,
        pie_menu::TOPOLOGY_PEN_MODE,
        pie_menu::VIEWPORT_RESTORE,
        pie_menu::VIEWPORT_RESTORE_MORE,
        pie_menu::PALETTES,
        pie_menu::TOOL_PALETTES,
        pie_menu::ANIMATE,
        crate::pie_menu::BRUSHES,
    ] {
        let pie = pie(id);
        for i in 0..pie_menu::SLOTS {
            let Some(e) = pie.slot(i) else { continue };
            if e.sub.is_some() {
                continue;
            }
            let status = a.pie_status(&e.command);
            assert!(!status.unknown, "{id}: {} is red", e.label);
        }
    }
    let why = a
        .pie_unavailable(&line(pie_menu::VIEWPORT_RESTORE, "Split Horizontal"))
        .expect("greyed");
    assert!(why.starts_with("Not built yet"), "{why}");
}

/// PIE-T3: the Topo Pen slot starts the Topology Pen the way the Topology
/// tab's button does (background constraint, TB-11).
#[test]
fn topo_pen_slot_starts_the_pen() {
    let mut a = grid_app();
    a.execute(&line(pie_menu::TOPOLOGY, "Topo Pen"));
    assert!(a.topology_pen_open(), "{}", a.status);
}

/// PIE-T4: with the Topology Pen off, its option slots are greyed with a
/// reason; with it on, Edge Loop shows and flips its setting, and the
/// Mode chooser lights the current mode and changes it.
#[test]
fn topology_pen_option_slots() {
    let mut a = grid_app();
    let edge_loop = line(pie_menu::TOPOLOGY_PEN, "Edge Loop");
    for id in [pie_menu::TOPOLOGY_PEN, pie_menu::TOPOLOGY_PEN_MODE] {
        let pie = pie(id);
        for i in 0..pie_menu::SLOTS {
            let Some(e) = pie.slot(i).filter(|e| e.sub.is_none()) else {
                continue;
            };
            assert!(a.pie_unavailable(&e.command).is_some(), "{id}: {}", e.label);
        }
    }
    assert_eq!(
        a.pie_unavailable(&edge_loop).as_deref(),
        Some("Start Topology Pen first")
    );
    a.execute("operandi.topology.tool \"Topology Pen\"");
    assert!(a.topology_pen_open(), "{}", a.status);
    let before = pen(&a).edge_loop;
    assert_eq!(a.pie_status(&edge_loop).mark, Mark::Toggle(before));
    a.execute(&edge_loop);
    assert_eq!(pen(&a).edge_loop, !before, "{}", a.status);
    assert_eq!(a.pie_status(&edge_loop).mark, Mark::Toggle(!before));
    // The Mode chooser.
    let mode = |label: &str| line(pie_menu::TOPOLOGY_PEN_MODE, label);
    a.execute(&mode("Move"));
    assert_eq!(pen(&a).mode, PenMode::Move, "{}", a.status);
    assert_eq!(a.pie_status(&mode("Move")).mark, Mark::Choice(true));
    assert_eq!(a.pie_status(&mode("Remove")).mark, Mark::Choice(false));
    a.execute(&mode("Remove"));
    assert_eq!(pen(&a).mode, PenMode::Remove, "{}", a.status);
    a.execute(&mode("Add Loop"));
    assert_eq!(pen(&a).mode, PenMode::AddLoop, "{}", a.status);
    assert_eq!(a.pie_status(&mode("Add Loop")).mark, Mark::Choice(true));
}

fn press_b(a: &mut Operandi, ctx: &Context) {
    draw(a, ctx, SIZE, vec![Event::PointerMoved(AT)]);
    draw(
        a,
        ctx,
        SIZE,
        vec![Event::Key {
            key: Key::B,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        }],
    );
}

/// PIE-T5: B with no brush is Bevel's (no pie); with a paint brush active
/// it opens the Brushes pie, and a tip slot sets the brush's tip.
#[test]
fn b_opens_brushes_only_with_a_brush() {
    let ctx = Context::default();
    let mut a = box_app();
    press_b(&mut a, &ctx);
    assert!(
        a.pie
            .as_ref()
            .is_none_or(|p| p.pie.name != crate::pie_menu::BRUSHES),
        "no brush: B stays Bevel"
    );
    // A fresh context: the first one still holds B down, so a second
    // press would arrive as a repeat.
    let ctx = Context::default();
    let mut a = box_app();
    a.execute("operandi.paint.airbrush");
    assert!(a.brush_active(), "{}", a.status);
    assert_eq!(a.bindings[crate::pie_menu::BRUSHES_LINE], "B");
    press_b(&mut a, &ctx);
    assert_eq!(
        a.pie.as_ref().map(|p| p.pie.name.as_str()),
        Some(crate::pie_menu::BRUSHES),
        "{}",
        a.status
    );
    a.pie = None;
    let sphere = line(crate::pie_menu::BRUSHES, "Sphere");
    a.execute(&sphere);
    assert_eq!(
        a.painting.brush.tips.choice,
        operandi_core::paint_tips::TipChoice::Sphere,
        "{}",
        a.status
    );
    assert_eq!(a.pie_status(&sphere).mark, Mark::Choice(true));
}

/// PIE-14: the Animate layout binds Alt+Space to the Animate pie, over
/// the Windows pie's global key.
#[test]
fn animate_layout_binds_the_animate_pie() {
    let animate = include_str!("../../assets/layouts/animate.json");
    assert!(animate.contains(&format!("\"{}\": \"Alt+Space\"", pie_menu::ANIMATE_LINE)));
}
