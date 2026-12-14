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
        ToolPanel::Utility => keys_of::<create_utility::UtilityFields>(a),
        ToolPanel::Sculpt => keys_of::<sculpt_ui::SculptFields>(a),
        ToolPanel::Draw => keys_of::<draw_tools::DrawFields>(a),
        ToolPanel::Pen => keys_of::<pen_interactive_ui::PenFields>(a),
        ToolPanel::SolidSketch => keys_of::<solid_sketch_ui::SolidSketchFields>(a),
        ToolPanel::Reduction => keys_of::<reduction_panel::ReductionFields>(a),
        ToolPanel::Bridge => keys_of::<bridge_panel::BridgeFields>(a),
        ToolPanel::Spike => keys_of::<spike_panel::SpikeFields>(a),
        ToolPanel::Ellipsoid => keys_of::<ellipsoid_panel::EllipsoidFields>(a),
        ToolPanel::Shape => keys_of::<shape_panel::ShapeFields>(a),
        ToolPanel::Cone => keys_of::<cone_panel::ConeFields>(a),
        ToolPanel::EdgeInsert => keys_of::<edge_panel::EdgeInsertFields>(a),
        ToolPanel::ChannelHaul | ToolPanel::None => panic!("no tool form"),
    }
}

/// A box in `mode` with a selection every editor tool can start on.
fn setups() -> Vec<Box<Operandi>> {
    let polygon = || {
        let mut a = Box::new(box_app());
        a.run(Command::Mode(Mode::Polygon));
        a.editor.scene.selection.faces = vec![0].into();
        a
    };
    let mut edge = Box::new(box_app());
    edge.run(Command::Mode(Mode::Edge));
    edge.editor.scene.selection.edges = vec![(0, 1)].into();
    let mut vertex = Box::new(box_app());
    vertex.run(Command::Mode(Mode::Vertex));
    vertex.editor.scene.selection.vertices = vec![0, 1].into();
    let mut item = Box::new(box_app());
    item.run(Command::Mode(Mode::Item));
    // Tear: a selected polygon and a selected point it shares with an
    // unselected one.
    let mut tear = polygon();
    tear.run(Command::Mode(Mode::Vertex));
    tear.editor.scene.selection.vertices = vec![tear_point(&tear)].into();
    // The Symmetry Tool needs symmetry on.
    let mut symmetry = Box::new(box_app());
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
fn started(start: impl Fn(&mut Operandi)) -> Option<Box<Operandi>> {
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

/// Utilities with no Tool Properties fields (their short view is a note).
const NO_FIELDS_UTILITIES: &[&str] = &["Retopo Sketch"];

/// The create, sculpt, utility and other tools' panels (every tool id
/// and phrase that opens one, plus the utilities no id starts here).
fn panel_tools() -> Vec<(String, Box<Operandi>)> {
    use create_utility::Utility;
    let ids = operandi_core::command_registry::TOOL_IDS.iter().copied();
    let phrases = operandi_core::command_registry::TOOL_PHRASES
        .iter()
        .map(|(id, _)| *id);
    let mut out: Vec<(String, Box<Operandi>)> = ids
        .chain(phrases)
        .chain(["Teapot"])
        .filter_map(|id| {
            let line = match id {
                "Teapot" => id.to_owned(),
                _ => format!("tool.set {{{id}}} on"),
            };
            let a = setups().into_iter().find_map(|mut a| {
                a.execute(&line);
                let panel = a.tool_panel_kind();
                let other = !matches!(
                    panel,
                    ToolPanel::Live
                        | ToolPanel::Surface
                        | ToolPanel::Primitive
                        | ToolPanel::ChannelHaul
                        | ToolPanel::None
                );
                other.then_some(a)
            })?;
            Some((id.to_owned(), a))
        })
        .collect();
    let utilities = [
        Utility::Tack(Default::default()),
        Utility::RetopoSketch,
        Utility::MeshPaint(Default::default()),
        Utility::PasteTool(Default::default()),
    ];
    for u in utilities {
        let mut a = Box::new(box_app());
        a.utility = Some(u);
        out.push((u.label().to_owned(), a));
    }
    let mut a = Box::new(box_app());
    a.utility = Some(a.guides_utility());
    out.push(("Guides".into(), a));
    out
}

/// PF-03: the other tool panels have a short view too, and with any tool
/// on Mini Properties is the tool's (a note when it has no fields),
/// never the item's Name and Transform.
#[test]
fn every_panel_tool_has_mini_properties() {
    let mut forms: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut missing = Vec::new();
    let tools = panel_tools();
    assert!(tools.len() > 40, "only {} panel tools started", tools.len());
    for (name, a) in &tools {
        let panel = a.tool_panel_kind();
        assert!(
            a.mini_shows_tool(),
            "{name}: Mini Properties shows the item"
        );
        let (all, mini) = keys(a);
        forms
            .entry(format!("{panel:?}"))
            .or_default()
            .extend(all.iter().cloned());
        if all.is_empty() {
            assert!(
                NO_FIELDS_UTILITIES.contains(&name.as_str()),
                "{name}: no fields at all"
            );
        } else if mini.is_empty() {
            missing.push(name.clone());
        }
    }
    assert!(missing.is_empty(), "no Mini Properties: {missing:?}");
    for (panel, picks) in crate::tools::mini_fields::panel_table() {
        let form = &forms[&format!("{panel:?}")];
        for key in *picks {
            assert!(form.contains(*key), "{panel:?} has no field {key}");
        }
    }
}
