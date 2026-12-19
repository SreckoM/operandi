//! A mesh item's Mesh Stack as a node graph level, `stack:<item id>`
//! (node graph plan 4.1, #1403; spec page 05 section 4, NG-279..281,
//! NG-286, NG-360).
//!
//! The graph is a second view of the stack, never data of its own:
//!
//! - **Base Mesh** (`base`) and **Result** (`result`) are locked nodes;
//! - each step is a node (`op:<op id>`) with a `mesh` input and output, in
//!   stack order: the main chain **is** the stack order (NG-280);
//! - a step that reads other mesh items (Boolean's driver, Merge Meshes'
//!   sources...) has one more `mesh` input per item field, wired from a
//!   **linked item** node (`item:<id>`, NG-281);
//! - a step that picks elements has a `selection` input, and one that can
//!   be shaped a `falloff` input, fed by a **chain** of selection item
//!   (`sel:<id>`) or falloff item (`falloff:<id>`) nodes, bottom row first
//!   (NG-283, NG-284; `stack_chains.rs`);
//! - a tool pipe step (Symmetry, Set Work Plane) stays on the chain; the
//!   steps that use what it sets say so in their notes (NG-285; plan 4.3,
//!   #1405);
//! - a step turned off is a disabled node; a failed one is broken, with
//!   its reason (NG-286, page 05's Failure row).
//!
//! Every port is typed (NG-21a): `mesh`, `curve` (its own type, Q1d),
//! `selection` and `falloff` connect only to the same type. A `mesh` wire
//! carries one mesh; an input that reads several meshes is a `mesh`
//! array, one wire per mesh (Q1e, NG-31a).
//!
//! Edits become the Mesh Stack's own command lines, so undo, loop checks
//! and saving work as they do in the list: rewiring the chain moves a
//! step (`item.parent ... position:`), wiring a linked item sets the
//! step's item field (`item.channel`). A branch inside one stack, which
//! the list can't show, is refused for now (Sylvain, 2026-12-13, Q21;
//! NG-251).
//!
//! Nothing here depends on the rig's graph code: the `graph.*` commands
//! (`rigging/graph_query.rs`, `graph_edit.rs`) hand `stack:` levels here.

use crate::Editor;
use crate::meshops::mesh_stack::{MeshOp, OpStatus, op_labels};
use crate::meshops::meshop_types::FieldKind;
use crate::nodes::graph_model::PortType;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

type Args = serde_json::Map<String, Value>;

/// The domain word in a stack level's address (NG-360).
pub const STACK: &str = "stack";
/// The Base Mesh node's key.
pub const BASE: &str = "base";
/// The Result node's key.
pub const RESULT: &str = "result";
/// The main chain's port on every node (NG-280).
pub const MESH: &str = "mesh";
/// A linked item's curves (Q1d).
pub const CURVE: &str = "curve";
/// A step's Selection input and a selection item's output (NG-283).
pub const SELECTION: &str = "selection";
/// A step's Falloffs input and a falloff item's output (NG-284).
pub const FALLOFF: &str = "falloff";
/// Item fields whose key starts with this read curves, not a mesh
/// (*provisional*: the op table doesn't type its item links yet).
const CURVE_FIELD: &str = "curve";

/// Why a branch inside one stack is refused (NG-281, NG-251).
const NO_BRANCH: &str = "A step can't read another step of the same Mesh Stack: the list can't show a branch (NG-281). Wire in another mesh item instead";
/// Why a chain wire can't just be taken away.
const CHAIN_STAYS: &str =
    "The chain is the stack order: wire the step somewhere else to move it, or delete the step";

/// The item a `stack:<id>` level shows; `None` for another level.
pub fn level_item(level: &str) -> Option<Result<u64, String>> {
    let id = level.trim().strip_prefix(STACK)?.strip_prefix(':')?;
    Some(
        id.parse::<u64>()
            .map_err(|_| format!("\"{level}\" has no item id after stack:")),
    )
}

/// The level argument when it names a stack level.
pub fn level_of(a: &Args) -> Option<Result<u64, String>> {
    level_item(a.get("level")?.as_str()?)
}

/// `stack:<id>` for item `id`.
pub fn address(item: u64) -> String {
    format!("{STACK}:{item}")
}

/// A step node's key.
pub fn op_key(op: u64) -> String {
    format!("op:{op}")
}

/// A linked item node's key.
pub fn item_key(item: u64) -> String {
    format!("item:{item}")
}

/// A selection item node's key (selection items have their own ids).
pub fn sel_key(id: u64) -> String {
    format!("sel:{id}")
}

/// A falloff item node's key.
pub fn falloff_key(id: u64) -> String {
    format!("falloff:{id}")
}

/// One port of a stack node: its name, type, and whether it takes
/// several wires in order (NG-31a).
#[derive(Clone, Debug, PartialEq)]
pub struct StackPort {
    pub name: String,
    pub ty: PortType,
    pub array: bool,
}

impl StackPort {
    fn one(name: &str, ty: PortType) -> Self {
        Self {
            name: name.into(),
            ty,
            array: false,
        }
    }

    fn many(name: &str, ty: PortType) -> Self {
        Self {
            array: true,
            ..Self::one(name, ty)
        }
    }
}

use super::stack_chains;
pub use super::stack_chains::{StackChain, chain_key};

/// One node of a stack level.
#[derive(Clone, Debug, PartialEq)]
pub struct StackNode {
    pub key: String,
    pub label: String,
    /// `base`, `step`, `result`, `item`, `selection` or `falloff`.
    pub role: &'static str,
    /// A step's op type (`boolean.meshop.item`).
    pub kind: Option<String>,
    /// Base Mesh and Result can't be deleted or moved off the chain.
    pub locked: bool,
    /// False for a step turned off (NG-286).
    pub enabled: bool,
    /// A step off the chain: kept, not evaluated, no chain wires (NG-462).
    pub unplugged: bool,
    /// A failed step's reason (passed through).
    pub broken: Option<String>,
    /// What a tool pipe step below sets for this step ("mirrored X",
    /// "on Work Plane", NG-285).
    pub notes: Vec<String>,
    /// Inputs: `mesh`, one per item field, then `selection` and
    /// `falloff` when the step takes them.
    pub inputs: Vec<StackPort>,
    pub outputs: Vec<StackPort>,
}

impl StackNode {
    pub fn input(&self, name: &str) -> Option<&StackPort> {
        self.inputs.iter().find(|p| p.name == name)
    }

    pub fn output(&self, name: &str) -> Option<&StackPort> {
        self.outputs.iter().find(|p| p.name == name)
    }

    /// A reference node (linked mesh, selection or falloff item).
    fn reference(
        key: String,
        label: String,
        role: &'static str,
        inputs: Vec<StackPort>,
        outputs: Vec<StackPort>,
    ) -> Self {
        Self {
            key,
            label,
            role,
            kind: None,
            locked: false,
            enabled: true,
            unplugged: false,
            broken: None,
            notes: Vec::new(),
            inputs,
            outputs,
        }
    }
}

/// One wire: `from` node's port into `to` node's port.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StackWire {
    pub from: String,
    pub from_port: String,
    pub to: String,
    pub to_port: String,
}

/// A stack level: nodes in chain order (Base Mesh, steps, Result), then
/// the linked items, selection items and falloff items.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StackGraph {
    pub item: u64,
    pub nodes: Vec<StackNode>,
    pub wires: Vec<StackWire>,
    /// Each step's selection and falloff chains (NG-283, NG-284).
    pub chains: Vec<StackChain>,
    /// Where nodes were put, as drawn (NG-459); a node without a place
    /// is laid out by the canvas.
    pub layout: BTreeMap<String, [f32; 2]>,
    /// The id the stack's next step gets.
    pub next_id: u64,
}

/// The items mesh items with a Mesh Stack: the stack levels.
pub fn levels(e: &Editor) -> Vec<(u64, String)> {
    e.scene
        .items
        .iter()
        .filter(|i| i.mesh_stack.as_ref().is_some_and(|s| !s.ops.is_empty()))
        .map(|i| (i.id, i.name.clone()))
        .collect()
}

/// One item field of a step: its key, its port and the items wired in.
struct ItemField {
    port: StackPort,
    ids: Vec<u64>,
}

/// The type an item field reads: `curve` for a curve link, else `mesh`.
fn field_type(key: &str) -> PortType {
    if key.to_ascii_lowercase().starts_with(CURVE_FIELD) {
        PortType::Curve
    } else {
        PortType::Mesh
    }
}

/// A step's item fields: the ones that read another mesh (Item, Items).
fn item_fields(op: &MeshOp) -> Vec<ItemField> {
    let Some(def) = op.kind.def() else {
        return Vec::new();
    };
    let values = op.kind.values();
    def.fields()
        .iter()
        .filter_map(|f| {
            let v = &values[f.key.as_ref()];
            let key = f.key.as_ref();
            let (ids, port): (Vec<u64>, _) = match f.kind {
                FieldKind::Item => (
                    v.as_u64().into_iter().collect(),
                    StackPort::one(key, field_type(key)),
                ),
                FieldKind::Items => (
                    v.as_array()
                        .map(|a| a.iter().filter_map(Value::as_u64).collect())
                        .unwrap_or_default(),
                    StackPort::many(key, field_type(key)),
                ),
                _ => return None,
            };
            Some(ItemField {
                port,
                ids: ids.into_iter().filter(|&id| id != 0).collect(),
            })
        })
        .collect()
}

fn chain_node(key: &str, label: &str, role: &'static str, input: bool, output: bool) -> StackNode {
    let mesh = |on: bool| {
        on.then(|| StackPort::one(MESH, PortType::Mesh))
            .into_iter()
            .collect()
    };
    StackNode {
        key: key.into(),
        label: label.into(),
        role,
        kind: None,
        locked: true,
        enabled: true,
        unplugged: false,
        broken: None,
        notes: Vec::new(),
        inputs: mesh(input),
        outputs: mesh(output),
    }
}

/// The stack level of mesh item `item`.
pub fn build(e: &Editor, item: u64) -> Result<StackGraph, String> {
    let it = e
        .scene
        .item(item)
        .ok_or(format!("There is no item {item}"))?;
    let stack = it
        .mesh_stack
        .as_ref()
        .filter(|s| !s.ops.is_empty())
        .ok_or(format!("{} has no Mesh Stack", it.name))?;
    let statuses = e.stack_result(item).map(|r| r.statuses).unwrap_or_default();
    let labels = op_labels(&stack.ops);
    let mut g = StackGraph {
        item,
        layout: stack.layout.clone(),
        next_id: stack.next_id,
        ..Default::default()
    };
    let mut unplugged = Vec::new();
    g.nodes
        .push(chain_node(BASE, "Base Mesh", "base", false, true));
    let mut refs = Refs::default();
    let mut previous = BASE.to_owned();
    for (i, op) in stack.ops.iter().enumerate() {
        let key = op_key(op.id);
        let inputs = step_inputs(&mut g, &mut refs, op, &key);
        let node = StackNode {
            key: key.clone(),
            label: labels[i].clone(),
            role: "step",
            kind: Some(op.kind.type_id().to_owned()),
            locked: false,
            enabled: op.enabled,
            unplugged: op.unplugged,
            broken: match statuses.get(i) {
                Some(OpStatus::Failed(reason)) => Some(reason.clone()),
                _ => None,
            },
            notes: Vec::new(),
            inputs,
            outputs: vec![StackPort::one(MESH, PortType::Mesh)],
        };
        // Unplugged steps sit at the end of the op list (stack_layout.rs),
        // so drawing them after Result keeps the steps in op order.
        if op.unplugged {
            unplugged.push(node);
            continue;
        }
        g.nodes.push(node);
        g.wires.push(chain_wire(&previous, &key));
        previous = key;
    }
    g.nodes
        .push(chain_node(RESULT, "Result", "result", true, false));
    g.wires.push(chain_wire(&previous, RESULT));
    g.nodes.extend(unplugged);
    refs.add_loose(e, &g.layout);
    refs.add_nodes(e, &mut g);
    for (node, notes) in g
        .nodes
        .iter_mut()
        .filter(|n| n.role == "step")
        .zip(pipe_notes(&stack.ops))
    {
        node.notes = notes;
    }
    Ok(g)
}

/// Per step, what the tool pipe steps below it set for it (NG-285):
/// "mirrored X" for a step whose selection a Symmetry step mirrors, "on
/// Work Plane" for a step a Set Work Plane step places. A step turned off
/// sets nothing.
fn pipe_notes(ops: &[MeshOp]) -> Vec<Vec<String>> {
    use crate::meshops::meshop_tool_pipe::{Pipe, WORK_PLANE_ID, reaches};
    const AXES: [&str; 3] = ["X", "Y", "Z"];
    let mut pipe = Pipe::default();
    ops.iter()
        .map(|op| {
            let mut notes = Vec::new();
            if let Some(axis) = pipe.symmetry
                && op.kind.takes_selection()
                && op.selection.iter().any(|l| l.item != 0)
            {
                notes.push(format!("mirrored {}", AXES[axis]));
            }
            if pipe.work_plane.is_some_and(|m| m != glam::DMat4::IDENTITY)
                && reaches(WORK_PLANE_ID, &op.kind)
            {
                notes.push("on Work Plane".to_owned());
            }
            // NG-288a: a Stash step holding a mesh passes that copy on.
            if crate::meshop_stash::stored(op).is_some() {
                notes.push("stashed".to_owned());
            }
            pipe.after(op);
            notes
        })
        .collect()
}

/// The reference nodes a level needs, in first-use order.
#[derive(Default)]
struct Refs {
    items: Vec<u64>,
    selections: Vec<u64>,
    falloffs: Vec<u64>,
}

fn note(list: &mut Vec<u64>, id: u64) {
    if !list.contains(&id) {
        list.push(id);
    }
}

impl Refs {
    /// The reference nodes no step reads that keep a place on the level
    /// (a selection or falloff added on the canvas, NG-457).
    fn add_loose(&mut self, e: &Editor, layout: &BTreeMap<String, [f32; 2]>) {
        for key in layout.keys() {
            if let Some(id) = key_id(key, "item").filter(|&id| e.scene.item(id).is_some()) {
                note(&mut self.items, id);
            } else if let Some(id) =
                key_id(key, "sel").filter(|&id| e.scene.selection_items.get(id).is_some())
            {
                note(&mut self.selections, id);
            } else if let Some(id) = key_id(key, "falloff")
                .filter(|&id| e.scene.item(id).is_some_and(|i| i.is_falloff()))
            {
                note(&mut self.falloffs, id);
            }
        }
    }

    fn add_nodes(self, e: &Editor, g: &mut StackGraph) {
        for id in self.items {
            g.nodes.push(item_node(e, id));
        }
        for id in self.selections {
            g.nodes.push(selection_node(e, id));
        }
        for id in self.falloffs {
            g.nodes.push(falloff_node(e, id));
        }
    }
}

/// A linked mesh item: its result as a `mesh`, its curves as a `curve`.
fn item_node(e: &Editor, id: u64) -> StackNode {
    let label = e
        .scene
        .item(id)
        .map_or(format!("Item {id} (missing)"), |i| i.name.clone());
    StackNode::reference(
        item_key(id),
        label,
        "item",
        Vec::new(),
        vec![
            StackPort::one(MESH, PortType::Mesh),
            StackPort::one(CURVE, PortType::Curve),
        ],
    )
}

fn selection_node(e: &Editor, id: u64) -> StackNode {
    let label = e
        .scene
        .selection_items
        .get(id)
        .map_or(format!("Selection {id} (missing)"), |s| s.name.clone());
    StackNode::reference(
        sel_key(id),
        label,
        "selection",
        // The rows below it come in; the result goes up (NG-283).
        vec![StackPort::one(SELECTION, PortType::Selection)],
        vec![StackPort::one(SELECTION, PortType::Selection)],
    )
}

fn falloff_node(e: &Editor, id: u64) -> StackNode {
    let label = e
        .scene
        .item(id)
        .map_or(format!("Falloff {id} (missing)"), |i| i.name.clone());
    StackNode::reference(
        falloff_key(id),
        label,
        "falloff",
        vec![StackPort::one(FALLOFF, PortType::Falloff)],
        vec![StackPort::one(FALLOFF, PortType::Falloff)],
    )
}

/// Step `op`'s inputs, with the wires into its item, selection and
/// falloff inputs.
fn step_inputs(g: &mut StackGraph, refs: &mut Refs, op: &MeshOp, key: &str) -> Vec<StackPort> {
    let mut inputs = vec![StackPort::one(MESH, PortType::Mesh)];
    let mut wire = |from: String, from_port: &str, to_port: &str| {
        g.wires.push(StackWire {
            from,
            from_port: from_port.into(),
            to: key.into(),
            to_port: to_port.into(),
        });
    };
    for field in item_fields(op) {
        let from_port = if field.port.ty == PortType::Curve {
            CURVE
        } else {
            MESH
        };
        for id in &field.ids {
            note(&mut refs.items, *id);
            wire(item_key(*id), from_port, &field.port.name);
        }
        inputs.push(field.port);
    }
    if op.kind.takes_selection() {
        // Bottom row first, as the list keeps them (MSS-11).
        let ids: Vec<u64> = op
            .selection
            .iter()
            .map(|l| l.item)
            .filter(|&i| i != 0)
            .collect();
        ids.iter().for_each(|&i| note(&mut refs.selections, i));
        stack_chains::add_chain(g, op.id, SELECTION, ids);
        inputs.push(StackPort::one(SELECTION, PortType::Selection));
    }
    if op.kind.def().is_some_and(|d| d.takes_falloffs()) {
        let ids: Vec<u64> = op.falloffs.iter().map(|l| l.falloff).collect();
        ids.iter().for_each(|&i| note(&mut refs.falloffs, i));
        stack_chains::add_chain(g, op.id, FALLOFF, ids);
        inputs.push(StackPort::one(FALLOFF, PortType::Falloff));
    }
    inputs
}

fn chain_wire(from: &str, to: &str) -> StackWire {
    StackWire {
        from: from.into(),
        from_port: MESH.into(),
        to: to.into(),
        to_port: MESH.into(),
    }
}

impl StackGraph {
    /// With a reference node for each `item:<id>`, `sel:<id>` or
    /// `falloff:<id>` end that isn't on the level yet, so a wire can bring
    /// it in (NG-281, NG-283, NG-284).
    pub fn with_item_ends(mut self, e: &Editor, ends: &[&str]) -> Self {
        for end in ends {
            let node = end.rsplit_once('.').map_or(*end, |(n, _)| n);
            if self.node(node).is_some() {
                continue;
            }
            let Some((kind, id)) = node
                .split_once(':')
                .and_then(|(k, i)| Some((k, i.parse::<u64>().ok()?)))
            else {
                continue;
            };
            let added = match kind {
                "item" if e.scene.item(id).is_some() => item_node(e, id),
                "sel" if e.scene.selection_items.get(id).is_some() => selection_node(e, id),
                "falloff" if e.scene.item(id).is_some_and(|i| i.is_falloff()) => {
                    falloff_node(e, id)
                }
                _ => continue,
            };
            self.nodes.push(added);
        }
        self
    }

    pub fn node(&self, key: &str) -> Option<&StackNode> {
        self.nodes.iter().find(|n| n.key == key)
    }

    /// The wires into `node`'s input `port`, in order.
    fn into(&self, node: &str, port: &str) -> Vec<&StackWire> {
        self.wires
            .iter()
            .filter(|w| w.to == node && w.to_port == port)
            .collect()
    }

    /// The level as `operandi.graph.query` answers it.
    pub fn to_json(&self) -> Value {
        let ports = |list: &[StackPort]| -> Vec<Value> {
            list.iter()
                .map(|p| json!({ "name": p.name, "type": p.ty.name(), "array": p.array }))
                .collect()
        };
        let nodes: Vec<Value> = self
            .nodes
            .iter()
            .map(|n| {
                json!({
                    "key": n.key,
                    "label": n.label,
                    "role": n.role,
                    "kind": n.kind,
                    "locked": n.locked,
                    "enabled": n.enabled,
                    "unplugged": n.unplugged,
                    "broken": n.broken,
                    "notes": n.notes,
                    "inputs": ports(&n.inputs),
                    "outputs": ports(&n.outputs),
                })
            })
            .collect();
        let wires: Vec<Value> = self
            .wires
            .iter()
            .map(|w| json!({ "from": format!("{}.{}", w.from, w.from_port), "to": format!("{}.{}", w.to, w.to_port) }))
            .collect();
        let layout: Map<String, Value> = self
            .layout
            .iter()
            .map(|(k, [x, y])| (k.clone(), json!([x, y])))
            .collect();
        json!({ "level": address(self.item), "nodes": nodes, "wires": wires, "layout": layout })
    }
}

/// `node.port` split at the last dot.
fn port(text: &str) -> Result<(String, String), String> {
    text.trim()
        .rsplit_once('.')
        .map(|(n, p)| (n.to_owned(), p.to_owned()))
        .ok_or(format!("Write a port as node.port, not {text}"))
}

/// The id in `<prefix>:<id>`.
fn key_id(key: &str, prefix: &str) -> Option<u64> {
    key.strip_prefix(prefix)?.strip_prefix(':')?.parse().ok()
}

/// The step id in `op:<id>`.
fn op_id(key: &str) -> Option<u64> {
    key_id(key, "op")
}

/// A step's line target, `op:<item>:<op>`.
fn op_ref(item: u64, op: u64) -> String {
    format!("op:{item}:{op}")
}

type Edit = Result<(String, Vec<String>), String>;

/// What wiring `from` into `to` on the stack level does: the label and
/// command lines of one undo step, or why it's refused.
pub fn connect(g: &StackGraph, from: &str, to: &str) -> Edit {
    let (from_node, from_port) = port(from)?;
    let (to_node, to_port) = port(to)?;
    let source = g
        .node(&from_node)
        .ok_or(format!("No node {from_node} on {}", address(g.item)))?;
    let target = g
        .node(&to_node)
        .ok_or(format!("No node {to_node} on {}", address(g.item)))?;
    let out = source
        .output(&from_port)
        .ok_or(format!("{from_node} has no output {from_port}"))?;
    let input = target
        .input(&to_port)
        .ok_or(format!("{to_node} has no input {to_port}"))?;
    if from_node == to_node {
        return Err("A node can't feed itself".into());
    }
    // Data types connect only to the same type (NG-21a).
    if out.ty != input.ty {
        return Err(format!(
            "{} gives a {} and {}'s {} takes a {}: they don't connect",
            source.label,
            out.ty.name(),
            target.label,
            input.name,
            input.ty.name()
        ));
    }
    if input.array
        && g.into(&to_node, &to_port)
            .iter()
            .any(|w| w.from == from_node)
    {
        return Err(format!(
            "{} is already wired into {}'s {}",
            source.label, target.label, input.name
        ));
    }
    match to_port.as_str() {
        MESH => reorder(g, source, target),
        p if stack_chains::is_chain(p) => stack_chains::connect(g, source, target, p),
        // An item field: only another mesh item may feed it (NG-281).
        _ => {
            let linked = key_id(&from_node, "item").ok_or(NO_BRANCH)?;
            link(g, linked, target, &to_port)
        }
    }
}

/// The steps on the chain, bottom first (unplugged ones left out).
pub fn chain_steps(g: &StackGraph) -> Vec<u64> {
    g.nodes
        .iter()
        .filter(|n| !n.unplugged)
        .filter_map(|n| op_id(&n.key))
        .collect()
}

/// The line that takes step `op` off the chain, or puts it back.
pub fn unplug_line(item: u64, op: u64, unplugged: bool) -> String {
    format!(
        "operandi.meshStack.unplug deformer:{} unplugged:{unplugged}",
        op_ref(item, op)
    )
}

/// Wiring into or out of an unplugged step plugs it in: right above the
/// source when the source is on the chain, right below the target when
/// the step feeds it (NG-462).
fn plug(g: &StackGraph, source: &StackNode, target: &StackNode) -> Option<Edit> {
    let steps = chain_steps(g);
    let (op, position) = if target.unplugged && !source.unplugged {
        let op = op_id(&target.key)?;
        let position = match op_id(&source.key) {
            Some(s) => steps.iter().position(|&x| x == s)? + 1,
            None if source.role == "base" => 0,
            None => return None,
        };
        (op, position)
    } else if source.unplugged && !target.unplugged {
        let op = op_id(&source.key)?;
        let position = match op_id(&target.key) {
            Some(t) => steps.iter().position(|&x| x == t)?,
            None if target.role == "result" => steps.len(),
            None => return None,
        };
        (op, position)
    } else {
        return Some(Err(
            "Two unplugged steps don't make a chain: wire one into the Mesh Stack first".into(),
        ));
    };
    Some(Ok((
        "Plug In Mesh Operation".into(),
        vec![
            format!(
                "item.parent item:{} position:{position}",
                op_ref(g.item, op)
            ),
            unplug_line(g.item, op, false),
        ],
    )))
}

/// A chain node's place along the chain: Base Mesh 0, the steps from 1,
/// Result last; `None` off the chain.
fn chain_place(g: &StackGraph, node: &StackNode) -> Option<usize> {
    let steps = chain_steps(g);
    match node.role {
        "base" => Some(0),
        "result" => Some(steps.len() + 1),
        _ if node.unplugged => None,
        _ => steps
            .iter()
            .position(|&s| Some(s) == op_id(&node.key))
            .map(|i| i + 1),
    }
}

/// Rewiring the main chain (NG-280, NG-462): a wire that skips steps
/// leaves them unplugged where they are (A→B→C→D, wired B→D: C is
/// unplugged, A→B→D); a wire back down the chain moves the source step
/// right below the target.
fn reorder(g: &StackGraph, source: &StackNode, target: &StackNode) -> Edit {
    if (source.unplugged || target.unplugged)
        && let Some(edit) = plug(g, source, target)
    {
        return edit;
    }
    if source.role == "item" {
        return Err(format!(
            "{} feeds a step's item input, not the chain: wire it into one of the step's other inputs",
            source.label
        ));
    }
    let (Some(from), Some(to)) = (chain_place(g, source), chain_place(g, target)) else {
        return Err(CHAIN_STAYS.into());
    };
    let steps = chain_steps(g);
    if from < to {
        // Skipped steps come off the chain; already next: nothing.
        let lines = steps[from..to - 1]
            .iter()
            .map(|&op| unplug_line(g.item, op, true))
            .collect();
        return Ok(("Bypass Mesh Operations".into(), lines));
    }
    match op_id(&source.key) {
        Some(_) => move_before(g, &source.key, &target.key),
        None => Err(CHAIN_STAYS.into()),
    }
}

/// Moving step `key` into the chain right below `before` (a step or
/// Result), its old neighbours joining up; an unplugged step is plugged
/// in there (NG-461).
pub fn move_before(g: &StackGraph, key: &str, before: &str) -> Edit {
    let node = g.node(key).ok_or(format!("No node {key}"))?;
    let target = g.node(before).ok_or(format!("No node {before}"))?;
    let op = op_id(key).ok_or(format!("Only a step moves along the chain, not {key}"))?;
    if node.unplugged {
        return plug(g, node, target).unwrap_or_else(|| Err(CHAIN_STAYS.into()));
    }
    let rest: Vec<u64> = chain_steps(g).into_iter().filter(|&s| s != op).collect();
    let position = match op_id(before) {
        Some(t) => rest
            .iter()
            .position(|&s| s == t)
            .ok_or(format!("{before} isn't on the chain"))?,
        None if target.role == "result" => rest.len(),
        None => return Err(CHAIN_STAYS.into()),
    };
    Ok((
        "Move Mesh Operation".into(),
        vec![format!(
            "item.parent item:{} position:{position}",
            op_ref(g.item, op)
        )],
    ))
}

/// The ids wired into step `target`'s item field `field`.
fn wired(g: &StackGraph, target: &StackNode, field: &str) -> Vec<u64> {
    g.wires
        .iter()
        .filter(|w| w.to == target.key && w.to_port == field)
        .filter_map(|w| w.from.strip_prefix("item:")?.parse().ok())
        .collect()
}

/// The line that sets step `target`'s item field to `ids`.
fn field_line(g: &StackGraph, target: &StackNode, field: &str, ids: &[u64]) -> String {
    let op = op_id(&target.key).expect("a step");
    let value = if target.input(field).is_some_and(|p| p.array) {
        // Quoted, so the line keeps the list as one JSON value.
        format!("\"{}\"", serde_json::to_string(ids).expect("ids"))
    } else {
        ids.last().copied().unwrap_or(0).to_string()
    };
    format!(
        "item.channel name:{field} value:{value} item:{}",
        op_ref(g.item, op)
    )
}

/// Add linked item `linked` to step `target`'s item field.
fn link(g: &StackGraph, linked: u64, target: &StackNode, field: &str) -> Edit {
    if op_id(&target.key).is_none() {
        return Err(format!("{} has no item inputs", target.label));
    }
    if linked == g.item {
        return Err("A Mesh Stack can't read its own item".into());
    }
    let mut ids = wired(g, target, field);
    ids.retain(|&id| id != linked);
    ids.push(linked);
    Ok((
        "Link Mesh Item".into(),
        vec![field_line(g, target, field, &ids)],
    ))
}

/// What taking the wire into `to` away does; `from` picks one when the
/// input takes several (Merge Meshes' sources, a step's selections).
pub fn disconnect(g: &StackGraph, from: Option<&str>, to: &str) -> Edit {
    let (to_node, to_port) = port(to)?;
    let target = g
        .node(&to_node)
        .ok_or(format!("No node {to_node} on {}", address(g.item)))?;
    // Pulling a step's chain wire takes it off the chain (NG-462).
    if to_port == MESH {
        return match op_id(&to_node).filter(|_| !target.unplugged) {
            Some(op) => Ok((
                "Unplug Mesh Operation".into(),
                vec![unplug_line(g.item, op, true)],
            )),
            None => Err(CHAIN_STAYS.into()),
        };
    }
    let into = g.into(&to_node, &to_port);
    let from_node = match from {
        Some(f) => port(f)?.0,
        None if into.len() == 1 => into[0].from.clone(),
        None if into.is_empty() => return Err(format!("Nothing is wired into {to}")),
        None => return Err(format!("{to} takes several wires: give from to pick one")),
    };
    if !into.iter().any(|w| w.from == from_node) {
        return Err(format!("No wire from {from_node} to {to}"));
    }
    if stack_chains::is_chain(&to_port) {
        return stack_chains::disconnect(g, &from_node, target, &to_port);
    }
    let line = unlink(g, target, &to_port, &from_node)?;
    Ok(("Unlink Mesh Item".into(), vec![line]))
}

/// The line that takes linked item `from_node` out of step `target`'s
/// item field `input`.
fn unlink(
    g: &StackGraph,
    target: &StackNode,
    input: &str,
    from_node: &str,
) -> Result<String, String> {
    let id = key_id(from_node, "item").ok_or(format!("{from_node} isn't an item"))?;
    let mut ids = wired(g, target, input);
    ids.retain(|&i| i != id);
    Ok(field_line(g, target, input, &ids))
}

/// What deleting nodes `keys` does: steps are deleted from the stack;
/// Base Mesh and Result are locked; a reference node (linked mesh,
/// selection or falloff item) is unlinked from every step that reads it,
/// and the item itself stays (NG-12).
pub fn delete(g: &StackGraph, keys: &[String]) -> Edit {
    let mut steps = Vec::new();
    let mut refs: Vec<&str> = Vec::new();
    for key in keys {
        let node = g
            .node(key)
            .ok_or(format!("No node {key} on {}", address(g.item)))?;
        match node.role {
            "base" | "result" => {
                return Err(format!("{} is locked: it's the stack's own", node.label));
            }
            "step" => steps.push(op_id(key).expect("a step")),
            _ => refs.push(key.as_str()),
        }
    }
    let mut lines = Vec::new();
    // Unlinked first, from the steps that stay.
    for target in g.nodes.iter().filter(|n| n.role == "step") {
        if steps.contains(&op_id(&target.key).expect("a step")) {
            continue;
        }
        for input in target
            .inputs
            .iter()
            .filter(|p| p.name != MESH && !stack_chains::is_chain(&p.name))
        {
            lines.extend(unlink_refs(g, target, &input.name, &refs));
        }
    }
    lines.extend(stack_chains::unlink_all(g, &refs, &steps));
    lines.extend(
        steps
            .iter()
            .map(|op| format!("item.delete item:{}", op_ref(g.item, *op))),
    );
    // Deleted nodes lose their places, so a loose selection leaves too.
    let placed: Vec<&str> = keys
        .iter()
        .map(String::as_str)
        .filter(|k| g.layout.contains_key(*k))
        .collect();
    if !placed.is_empty() {
        lines.push(format!(
            "operandi.meshStack.place item:{} forget:{{{}}}",
            g.item,
            placed.join(",")
        ));
    }
    Ok(("Delete Mesh Operations".into(), lines))
}

/// The line that takes every item in `refs` out of `target`'s item
/// field `input`, if any is there.
fn unlink_refs(g: &StackGraph, target: &StackNode, input: &str, refs: &[&str]) -> Vec<String> {
    let into = g.into(&target.key, input);
    if !into.iter().any(|w| refs.contains(&w.from.as_str())) {
        return Vec::new();
    }
    let after: Vec<u64> = into
        .iter()
        .filter(|w| !refs.contains(&w.from.as_str()))
        .filter_map(|w| key_id(&w.from, "item"))
        .collect();
    vec![field_line(g, target, input, &after)]
}
