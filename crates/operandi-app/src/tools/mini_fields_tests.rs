//! PF-03: every tool has a Mini Properties short view (`mini_fields.rs`).
use crate::panels::ToolPanel;
use crate::tests::box_app;
use crate::tool_form::ToolFields;
use crate::*;
use std::collections::{BTreeMap, BTreeSet};

/// Tools whose Tool Properties has no fields at all, so their short view
/// has nothing to show.
const NO_FIELDS: &[Tool] = &[Tool::VertexCreate];

/// Every key of the active `T` tool's form, and the short view's keys.
fn keys_of<T: ToolFields>(a: &Operandi) -> (Vec<String>, Vec<String>) {
    let p = T::params(a).expect("the panel's tool is on");
    let all = T::form(a, &p)
        .fields()
        .iter()
        .map(|f| f.row.key.clone())
        .collect();
    (all, a.tool_mini_keys::<T>())
}

/// The active tool panel's keys and short-view keys.
fn keys(a: &Operandi) -> (Vec<String>, Vec<String>) {
    match a.tool_panel_kind() {
        ToolPanel::Live => keys_of::<live_fields::LiveFields>(a),
        ToolPanel::Surface => keys_of::<smooth_shift_panel::SurfaceFields>(a),
        ToolPanel::Primitive => keys_of::<primitive_panel::PrimitiveFields>(a),
        other => panic!("not an editor tool panel: {other:?}"),
    }
}

/// A box in `mode` with a selection every editor tool can start on.
fn setups() -> Vec<Operandi> {
    let polygon = || {
        let mut a = box_app();
        a.run(Command::Mode(Mode::Polygon));
        a.editor.scene.selection.faces = vec![0].into();
        a
    };
    let mut edge = box_app();
    edge.run(Command::Mode(Mode::Edge));
    edge.editor.scene.selection.edges = vec![(0, 1)].into();
    let mut vertex = box_app();
    vertex.run(Command::Mode(Mode::Vertex));
    vertex.editor.scene.selection.vertices = vec![0, 1].into();
    let mut item = box_app();
    item.run(Command::Mode(Mode::Item));
    // Tear: a selected polygon and a selected point it shares with an
    // unselected one.
    let mut tear = polygon();
    tear.run(Command::Mode(Mode::Vertex));
    tear.editor.scene.selection.vertices = vec![tear_point(&tear)].into();
    // The Symmetry Tool needs symmetry on.
    let mut symmetry = box_app();
    symmetry.execute("symmetry x");
    symmetry.run(Command::Mode(Mode::Vertex));
    symmetry.editor.scene.selection.vertices = vec![1].into();
    vec![polygon(), edge, vertex, item, tear, symmetry]
}

/// The first point of the box's polygon 0.
fn tear_point(a: &Operandi) -> u32 {
    a.editor.scene.active().unwrap().mesh.faces[0].vertices[0]
}

/// Starts `start` on the first setup it takes; `None` when none does.
fn started(start: impl Fn(&mut Operandi)) -> Option<Operandi> {
    setups().into_iter().find_map(|mut a| {
        start(&mut a);
        let on = a.editor.session.live.is_some()
            && matches!(
                a.tool_panel_kind(),
                ToolPanel::Live | ToolPanel::Surface | ToolPanel::Primitive
            );
        on.then_some(a)
    })
}

/// PF-03: every editor tool shows at least one field in Mini Properties,
/// so Space never falls back to the item's Name and Transform with a
/// tool on. The tool's presets (Soft Drag, Axis Rotate, Pen Extrude ...)
/// are walked too, since some change the form.
#[test]
fn every_tool_has_mini_properties() {
    let mut forms: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut missing = Vec::new();
    let mut check = |name: String, a: &Operandi| {
        let tool = a.editor.session.live.as_ref().unwrap().tool;
        let (all, mini) = keys(a);
        forms
            .entry(format!("{tool:?}"))
            .or_default()
            .extend(all.iter().cloned());
        if all.is_empty() {
            assert!(NO_FIELDS.contains(&tool), "{name}: no fields at all");
        } else if mini.is_empty() {
            missing.push(name);
        }
    };
    for tool in Tool::ALL {
        let a = started(|a| a.activate(tool)).unwrap_or_else(|| panic!("{tool:?} didn't start"));
        check(format!("{tool:?}"), &a);
    }
    for (id, _) in operandi_core::command_registry::TOOL_PHRASES {
        if let Some(a) = started(|a| a.execute(&format!("tool.set {{{id}}} on"))) {
            check((*id).to_owned(), &a);
        }
    }
    assert!(missing.is_empty(), "no Mini Properties: {missing:?}");
    // Every listed key names a field of its tool (in some variant), so a
    // renamed field can't drop out of the short view unnoticed.
    for (tool, picks) in crate::tools::mini_fields::live_table() {
        let form = &forms[&format!("{tool:?}")];
        for key in *picks {
            assert!(form.contains(*key), "{tool:?} has no field {key}");
        }
    }
}

/// The spec's examples: Loop Slice shows Mode, Current, Count and
/// Position; Bevel shows Inset, Shift and Group.
#[test]
fn loop_slice_and_bevel_short_views() {
    let a = started(|a| a.activate(Tool::LoopSlice)).unwrap();
    let (_, mini) = keys(&a);
    for key in [
        "loop-slice-mode",
        "loop_slice_current",
        "loop_slice_count",
        "loop_slice_position",
    ] {
        assert!(
            mini.iter().any(|k| k == key),
            "Loop Slice: {key} in {mini:?}"
        );
    }
    let a = started(|a| a.activate(Tool::Bevel)).unwrap();
    let (_, mini) = keys(&a);
    for key in ["inset", "shift", "bevel_group"] {
        assert!(mini.iter().any(|k| k == key), "Bevel: {key} in {mini:?}");
    }
}
