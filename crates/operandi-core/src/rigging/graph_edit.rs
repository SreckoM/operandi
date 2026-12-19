//! Node graph 1.9b: the `graph.*` data and layout edits on the rig level
//! (spec page 06, sections 3.2 and 3.3; NG-350..356, NG-380).
//!
//! Each edit works out the rig commands it stands for ([`plan`]) and runs
//! them as **one undo step** named after the edit (NG-354). Today's rig
//! commands stay the rig's implementation (NG-380): `graph.connect` runs
//! `operandi.rig.modifierSet`, `graph.place` runs
//! `operandi.rig.schematicPlace`, and so on. In the app those lines run as
//! the edit's sub-commands: [`run`] leaves them in `History::ran_lines`,
//! and the app's recorder puts them under the edit's line, so the Command
//! History shows them (NG-353, UIC-227).
//!
//! A refused edit changes nothing (NG-355): it is refused before any line
//! runs, and if a line refuses half way the lines before it are undone.
//! Edits read only the scene and their arguments (NG-356), never the
//! canvas, its view or the graph selection.
//!
//! Positions: `along` is a node's x on the page and `across` its y, the
//! same as `graph.query`'s layout (pages store places as drawn).

use serde_json::Value;

use crate::Editor;
use crate::rig_schematic::{self, Schematic};
use crate::rigging::graph_query::{level_arg, nodes_arg, page_arg, split_port};
use crate::rigging::{graph_connect, graph_delete, graph_names, rig, schematic_elbows};
use crate::schematic_layout::Metrics;
use crate::schematic_pages::{self, PageId};
use crate::stack_level;

type Args = serde_json::Map<String, Value>;

/// The edits this module runs, by name.
pub const NAMES: &[&str] = &[
    "operandi.graph.add",
    "operandi.graph.arrange",
    "operandi.graph.connect",
    "operandi.graph.delete",
    "operandi.graph.disconnect",
    "operandi.graph.pageAdd",
    "operandi.graph.pageRemove",
    "operandi.graph.pageRename",
    "operandi.graph.place",
    "operandi.graph.removeFromPage",
    "operandi.graph.set",
    "operandi.graph.setting",
];

/// What an edit runs: its rig lines, as one undo step named `label`.
#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub label: String,
    pub lines: Vec<String>,
}

impl Plan {
    fn new(label: &str, lines: Vec<String>) -> Self {
        Self {
            label: label.into(),
            lines,
        }
    }
}

/// A text argument, trimmed; `None` when absent.
fn text<'a>(a: &'a Args, k: &str) -> Result<Option<&'a str>, String> {
    match a.get(k) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => Ok(Some(s.trim())),
        Some(_) => Err(format!("{k} is text")),
    }
}

/// A required text argument.
fn need<'a>(a: &'a Args, k: &str, what: &str) -> Result<&'a str, String> {
    text(a, k)?
        .filter(|s| !s.is_empty())
        .ok_or_else(|| format!("Give {k} ({what})"))
}

/// A number argument, given as a number or as text.
fn number(v: &Value, k: &str) -> Result<f64, String> {
    match v {
        Value::Number(n) => n.as_f64().ok_or_else(|| format!("{k} is a number")),
        Value::String(s) => s
            .trim()
            .parse()
            .map_err(|_| format!("{k} is a number, not {s}")),
        _ => Err(format!("{k} is a number")),
    }
}

/// A list of numbers: one number, or `{1,2,3}` / `1,2,3`.
fn numbers(a: &Args, k: &str) -> Result<Option<Vec<f64>>, String> {
    match a.get(k) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => s
            .trim_matches(|c| c == '{' || c == '}')
            .split(',')
            .map(|n| number(&Value::String(n.into()), k))
            .collect::<Result<_, _>>()
            .map(Some),
        Some(v) => Ok(Some(vec![number(v, k)?])),
    }
}

/// The page argument as a saved workspace: edits that change a page's
/// layout need one (the Unplaced page is worked out, not stored).
fn saved_page(e: &Editor, a: &Args) -> Result<u64, String> {
    match page_arg(e, a)? {
        Some((PageId::Saved(ws), _)) => Ok(ws),
        Some((_, name)) => Err(format!(
            "{name} isn't a saved page: give a page made with graph.pageAdd"
        )),
        None => Err("Give page (a page name, rig/<name> or its id)".into()),
    }
}

/// The whole rig level, as the canvas and the query see it.
fn level(e: &Editor) -> Schematic {
    rig_schematic::build_with_drivers(&e.scene, &e.eval.driver_catalog())
}

/// `{a,b,c}`: a key list as a line argument.
fn braced(keys: &[String]) -> String {
    format!("{{{}}}", keys.join(","))
}

/// The edit `name`'s lines, or why it is refused; `None` for a name this
/// module doesn't run.
pub fn plan(e: &Editor, name: &str, a: &Args) -> Option<Result<Plan, String>> {
    if !NAMES.contains(&name) {
        return None;
    }
    // Plan 4.1: a mesh item's Mesh Stack level.
    if let Some(item) = stack_level::level_of(a) {
        return Some(item.and_then(|item| stack_plan(e, name, a, item)));
    }
    if let Err(reason) = level_arg(a) {
        return Some(Err(reason));
    }
    // NG-362a: nodes written by name become their keys first.
    let resolved = match graph_names::resolve(e, a) {
        Ok(r) => r,
        Err(reason) => return Some(Err(reason)),
    };
    let a = resolved.as_ref().unwrap_or(a);
    Some(match name {
        "operandi.graph.add" => add(e, a),
        "operandi.graph.delete" => delete(e, a),
        "operandi.graph.connect" => connect(e, a),
        "operandi.graph.disconnect" => disconnect(e, a),
        "operandi.graph.set" => set(e, a),
        "operandi.graph.setting" => setting(e, a),
        _ => layout(e, name, a),
    })
}

/// An edit on a Mesh Stack level (`stack:<item>`): the stack's own lines.
fn stack_plan(e: &Editor, name: &str, a: &Args, item: u64) -> Result<Plan, String> {
    let port = |k: &str| text(a, k)?.ok_or_else(|| format!("Give {k} (<node>.<port>)"));
    let ends: Vec<&str> = ["from", "to", "nodes"]
        .iter()
        .filter_map(|k| a.get(*k).and_then(Value::as_str))
        .collect();
    let g = stack_level::build(e, item)?.with_item_ends(e, &ends);
    let (label, lines) = match name {
        "operandi.graph.connect" => stack_level::connect(&g, port("from")?, port("to")?)?,
        "operandi.graph.disconnect" => stack_level::disconnect(&g, text(a, "from")?, port("to")?)?,
        "operandi.graph.delete" => {
            let keys = nodes_arg(a).ok_or("Give nodes:{<key>,...}")?;
            stack_level::delete(&g, &keys)?
        }
        // Plan 4.6: a new step of an op type (NG-170, NG-457, NG-458).
        "operandi.graph.add" => {
            let kind = text(a, "kind")?.ok_or("Give kind:<op type> (graph.kinds lists them)")?;
            let at = match (a.get("along"), a.get("across")) {
                (Some(x), Some(y)) => {
                    Some([number(x, "along")? as f32, number(y, "across")? as f32])
                }
                (None, None) => None,
                _ => return Err("Give both along and across, or neither".into()),
            };
            let places = text(a, "place")?
                .map(|p| {
                    p.trim_matches(|c| c == '{' || c == '}')
                        .split(',')
                        .map(str::trim)
                        .filter(|k| !k.is_empty())
                        .map(String::from)
                        .collect()
                })
                .unwrap_or_default();
            let to = crate::stack_steps::AddAt {
                after: text(a, "after")?,
                at,
                places,
            };
            crate::stack_steps::add(&g, kind, to)?
        }
        // NG-459: places as drawn, saved with the stack.
        "operandi.graph.place" => stack_place(&g, a)?,
        _ => {
            return Err(format!(
                "{} isn't available on a Mesh Stack level yet: use the Mesh Stack list or meshop.* there",
                name.trim_start_matches("operandi.graph.")
            ));
        }
    };
    if lines.is_empty() {
        return Err("That changes nothing".into());
    }
    Ok(Plan::new(&label, lines))
}

/// `graph.place` on a stack level: one `key@x/y` per node.
fn stack_place(g: &stack_level::StackGraph, a: &Args) -> Result<(String, Vec<String>), String> {
    let nodes = nodes_arg(a).ok_or("Give nodes ({op:3,base})")?;
    let along = numbers(a, "along")?.ok_or("Give along (one per node)")?;
    let across = numbers(a, "across")?.ok_or("Give across (one per node)")?;
    if along.len() != nodes.len() || across.len() != nodes.len() {
        return Err("Give one along and one across per node".into());
    }
    if let Some(k) = nodes.iter().find(|k| g.node(k).is_none()) {
        return Err(format!("No node {k} on {}", stack_level::address(g.item)));
    }
    let places: Vec<String> = nodes
        .iter()
        .zip(along.iter().zip(&across))
        .filter(|(k, (x, y))| g.layout.get(k.as_str()) != Some(&[**x as f32, **y as f32]))
        .map(|(k, (x, y))| format!("{k}@{x}/{y}"))
        .collect();
    let line = format!(
        "operandi.meshStack.place item:{} place:{}",
        g.item,
        braced(&places)
    );
    let lines = if places.is_empty() {
        Vec::new()
    } else {
        vec![line]
    };
    Ok(("Place Nodes".into(), lines))
}

/// The page edits: place, arrange, removeFromPage and the page commands.
fn layout(e: &Editor, name: &str, a: &Args) -> Result<Plan, String> {
    match name {
        "operandi.graph.place" => place(e, a),
        "operandi.graph.arrange" => arrange(e, a),
        "operandi.graph.removeFromPage" => {
            let ws = saved_page(e, a)?;
            let nodes = nodes_arg(a).ok_or("Give nodes ({item:3,piece:7})")?;
            Ok(Plan::new(
                "Remove From Page",
                vec![format!(
                    "operandi.rig.schematicRemove workspace:{ws} nodes:{}",
                    braced(&nodes)
                )],
            ))
        }
        "operandi.graph.pageAdd" => {
            let name = text(a, "name")?
                .filter(|n| !n.is_empty())
                .unwrap_or("Workspace");
            Ok(Plan::new(
                "Add Page",
                vec![format!("operandi.rig.workspaceAdd name:{{{name}}}")],
            ))
        }
        "operandi.graph.pageRename" => {
            let ws = saved_page(e, a)?;
            let name = need(a, "name", "the new name")?;
            Ok(Plan::new(
                "Rename Page",
                vec![format!(
                    "operandi.rig.workspaceRename workspace:{ws} name:{{{name}}}"
                )],
            ))
        }
        _ => {
            let ws = saved_page(e, a)?;
            Ok(Plan::new(
                "Remove Page",
                vec![format!("operandi.rig.workspaceRemove workspace:{ws}")],
            ))
        }
    }
}

/// `graph.add kind:<modifier>` or `target:<key>` (NG-170..175, NG-12):
/// a new rig piece, or a reference node for an item, on `page` at
/// `along`/`across` when given.
fn add(e: &Editor, a: &Args) -> Result<Plan, String> {
    if text(a, "name")?.is_some() {
        return Err(
            "name isn't supported on rig nodes yet: rig pieces take their kind's name".into(),
        );
    }
    let (kind, target) = (text(a, "kind")?, text(a, "target")?);
    let mut lines = vec![];
    let key = match (kind, target) {
        (Some(kind), None) => {
            if !rig::MODIFIERS.contains(&format!("mod.{kind}").as_str()) {
                let kinds: Vec<&str> = rig::MODIFIERS.iter().map(|m| &m[4..]).collect();
                return Err(format!(
                    "{kind} isn't a rig node kind: {}",
                    kinds.join(", ")
                ));
            }
            // `item:0`: the piece belongs to no item, whatever is selected
            // (NG-356). A new piece takes the scene's next id.
            lines.push(format!("operandi.rig.modifierAdd kind:{kind} item:0"));
            format!("piece:{}", e.scene.next_id)
        }
        (None, Some(target)) => {
            let found = match target.strip_prefix("item:").and_then(|i| i.parse().ok()) {
                Some(id) => e.scene.item(id).is_some(),
                None => level(e).nodes.iter().any(|n| n.key == target),
            };
            if !found {
                return Err(format!("No node or item {target} on rig"));
            }
            target.to_owned()
        }
        _ => return Err("Give kind (a node kind, graph.kinds) or target (item:<id>)".into()),
    };
    let at = match (a.get("along"), a.get("across")) {
        (Some(x), Some(y)) => Some((number(x, "along")?, number(y, "across")?)),
        (None, None) => None,
        _ => return Err("Give both along and across, or neither".into()),
    };
    match (page_arg(e, a)?, at) {
        (Some(_), _) => {
            let ws = saved_page(e, a)?;
            lines.push(match at {
                Some((x, y)) => {
                    format!("operandi.rig.schematicPlace workspace:{ws} place:{{{key}@{x}/{y}}}")
                }
                None => format!("operandi.rig.schematicPlace workspace:{ws} nodes:{{{key}}}"),
            });
        }
        (None, Some(_)) => return Err("Give page to place the node at along/across".into()),
        (None, None) if target.is_some() => {
            return Err("Give page: a reference node lives on a page".into());
        }
        (None, None) => {}
    }
    Ok(Plan::new("Add Node", lines))
}

/// `graph.delete nodes:{…}` (NG-200, NG-203, NG-204, NG-12): the same
/// as Delete on the canvas. A reference node leaves `page` with its wires
/// and its item stays; a piece is deleted with its wires; a group goes
/// with everything inside it; a note is deleted.
fn delete(e: &Editor, a: &Args) -> Result<Plan, String> {
    let nodes = nodes_arg(a).ok_or("Give nodes ({item:3,piece:7})")?;
    let model = level(e);
    for k in &nodes {
        let known = model.nodes.iter().any(|n| n.key == *k)
            || crate::rigging::graph_groups::parse_key(k)
                .is_some_and(|g| crate::rigging::graph_groups::group(&e.scene, g).is_some())
            || crate::rigging::schematic_notes::parse_key(k).is_some();
        if !known {
            return Err(format!("No node {k} on rig"));
        }
    }
    let page = page_arg(e, a)?.map(|(id, _)| id);
    let plan = graph_delete::plan(&e.scene, page.unwrap_or(PageId::Unplaced), &nodes);
    let mut lines: Vec<String> = vec![];
    if let Some(page) = page {
        let catalog = e.eval.driver_catalog();
        let view =
            schematic_pages::page_with_drivers(&e.scene, page, &Metrics::default(), &catalog);
        let wires = graph_delete::item_wires(&plan, &view.schematic.wires);
        lines.extend(wires.iter().map(graph_delete::unwire_line));
        let mut gone = plan.items.clone();
        gone.extend(plan.pieces.iter().map(|p| format!("piece:{p}")));
        lines.extend(graph_delete::elbow_clears(
            &e.scene,
            page,
            &view,
            (&wires, &gone),
        ));
        if let (PageId::Saved(ws), false) = (page, plan.off_page.is_empty()) {
            lines.push(format!(
                "operandi.rig.schematicRemove workspace:{ws} nodes:{}",
                braced(&plan.off_page)
            ));
        }
    } else if !plan.items.is_empty() {
        return Err("Give page: an item's node leaves a page, and the item stays".into());
    }
    lines.extend(plan.lines());
    Ok(Plan::new("Delete", lines))
}

/// `graph.connect from:<node>.<port> to:<node>.<port>` (NG-180..187): the
/// same rules and refusals as a wire drawn on the canvas. A wire already
/// in that input is replaced (one wire per input).
fn connect(e: &Editor, a: &Args) -> Result<Plan, String> {
    let (from, from_port) = split_port(need(a, "from", "<node>.<port>")?)?;
    let (to, to_port) = split_port(need(a, "to", "<node>.<port>")?)?;
    let model = graph_connect::with_item_ends(level(e), &e.scene, &[from, to]);
    let line = graph_connect::connect_line(&model, from, from_port, to, to_port)?;
    let old = model
        .wires
        .iter()
        .find(|w| w.to == to && w.to_port == to_port && !w.locked);
    let mut lines = vec![];
    if let Some(w) = old {
        if w.from == from && w.from_port == from_port {
            return Err("Those ports are already wired".into());
        }
        if let Some(sel) = graph_delete::wire_selection(w) {
            lines.push(graph_delete::unwire_line(&sel));
        }
        lines.extend(elbows_of(e, w));
    }
    lines.push(line);
    Ok(Plan::new("Connect", lines))
}

/// Lines clearing wire `w`'s elbows on every page that has some.
fn elbows_of(e: &Editor, w: &rig_schematic::Wire) -> Vec<String> {
    let key = schematic_elbows::wire_key(&w.from, &w.from_port, &w.to, &w.to_port);
    e.scene
        .animation
        .rig
        .workspaces
        .iter()
        .filter(|ws| !schematic_elbows::elbows(&e.scene, ws.id, &key).is_empty())
        .map(|ws| schematic_elbows::elbows_line(ws.id, &key, &[]))
        .collect()
}

/// `graph.disconnect to:<node>.<port>` (NG-184): removes the wire into
/// that input.
fn disconnect(e: &Editor, a: &Args) -> Result<Plan, String> {
    let at = need(a, "to", "the input, <node>.<port>")?;
    let (to, to_port) = split_port(at)?;
    let model = level(e);
    let w = model
        .wires
        .iter()
        .find(|w| w.to == to && w.to_port == to_port)
        .ok_or_else(|| format!("Nothing is wired into {at}"))?;
    if w.locked {
        return Err(format!(
            "The wire into {at} is part of its piece: delete the piece instead"
        ));
    }
    let sel = graph_delete::wire_selection(w)
        .ok_or_else(|| format!("The wire into {at} belongs to a kit driver: edit it in its kit"))?;
    let mut lines = vec![graph_delete::unwire_line(&sel)];
    lines.extend(elbows_of(e, w));
    Ok(Plan::new("Disconnect", lines))
}

/// `graph.set port:<node>.<port> value:<number>` (NG-24, NG-220, NG-16):
/// an item channel's own value, by the same channel edit as Properties.
fn set(e: &Editor, a: &Args) -> Result<Plan, String> {
    let at = need(a, "port", "an input, <node>.<port>")?;
    let (node, port) = split_port(at)?;
    let value = number(a.get("value").ok_or("Give value (a number)")?, "value")?;
    let Some(item) = node
        .strip_prefix("item:")
        .and_then(|i| i.parse::<u64>().ok())
    else {
        return Err(format!(
            "{node} has no own values to set: wire its inputs, or use graph.setting"
        ));
    };
    if e.scene.item(item).is_none() {
        return Err(format!("No item {item}"));
    }
    Ok(Plan::new(
        "Set Value",
        vec![format!(
            "operandi.channel.setValues channels:{{{item}:{port}}} values:{value}"
        )],
    ))
}

/// `graph.setting node:piece:<id> name:<setting> value:<text>` (NG-221,
/// NG-223): a Math node's operation, an Expression node's formula.
fn setting(e: &Editor, a: &Args) -> Result<Plan, String> {
    let node = need(a, "node", "piece:<id>")?;
    let name = need(a, "name", "operation or expression")?;
    let value = match a.get("value") {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => n.to_string(),
        _ => return Err("Give value".into()),
    };
    let id: u64 = node
        .strip_prefix("piece:")
        .and_then(|i| i.parse().ok())
        .ok_or_else(|| format!("{node} has no settings: only rig pieces do"))?;
    let piece = e
        .scene
        .animation
        .rig
        .piece(id)
        .ok_or_else(|| format!("No rig piece {id}"))?;
    let line = match (piece.kind.as_str(), name) {
        ("mod.math", "operation" | "op") => {
            format!("operandi.rig.modifierSet piece:{id} op:{value}")
        }
        ("mod.expression", "expression" | "formula" | "expr") => {
            format!("operandi.rig.modifierSet piece:{id} expr:{{{value}}}")
        }
        ("mod.math", _) => return Err(format!("A Math node's setting is operation, not {name}")),
        ("mod.expression", _) => {
            return Err(format!(
                "An Expression node's setting is expression, not {name}"
            ));
        }
        (kind, _) => {
            return Err(format!("{node} ({kind}) has no setting {name}"));
        }
    };
    Ok(Plan::new("Node Setting", vec![line]))
}

/// `graph.place page nodes:{…} along:{…} across:{…}` (NG-210, NG-40a):
/// one place per node, the nodes coming onto the page if they aren't on
/// it.
fn place(e: &Editor, a: &Args) -> Result<Plan, String> {
    let ws = saved_page(e, a)?;
    let nodes = nodes_arg(a).ok_or("Give nodes ({item:3,piece:7})")?;
    let along = numbers(a, "along")?.ok_or("Give along (one per node)")?;
    let across = numbers(a, "across")?.ok_or("Give across (one per node)")?;
    if along.len() != nodes.len() || across.len() != nodes.len() {
        return Err(format!(
            "Give one along and one across per node: {} node(s), {} along, {} across",
            nodes.len(),
            along.len(),
            across.len()
        ));
    }
    let places: Vec<String> = nodes
        .iter()
        .zip(along.iter().zip(&across))
        .map(|(k, (x, y))| format!("{k}@{x}/{y}"))
        .collect();
    Ok(Plan::new(
        "Place Nodes",
        vec![format!(
            "operandi.rig.schematicPlace workspace:{ws} place:{}",
            braced(&places)
        )],
    ))
}

/// `graph.arrange page [nodes:{…}]` (NG-212..212d). How the page is
/// drawn (flow, compact nodes, safe zone) comes as arguments, never from
/// a canvas (NG-356).
fn arrange(e: &Editor, a: &Args) -> Result<Plan, String> {
    let ws = saved_page(e, a)?;
    let mut line = format!("operandi.rig.schematicArrange workspace:{ws}");
    if let Some(nodes) = nodes_arg(a) {
        line.push_str(&format!(" nodes:{}", braced(&nodes)));
    }
    for k in ["vertical", "compact"] {
        match a.get(k) {
            None | Some(Value::Null) => {}
            Some(Value::Bool(b)) => line.push_str(&format!(" {k}:{b}")),
            Some(Value::String(s)) if s == "true" || s == "false" => {
                line.push_str(&format!(" {k}:{s}"))
            }
            Some(_) => return Err(format!("{k} is true or false")),
        }
    }
    if let Some(v) = a.get("safeZone").filter(|v| !v.is_null()) {
        line.push_str(&format!(" safeZone:{}", number(v, "safeZone")?));
    }
    Ok(Plan::new("Arrange", vec![line]))
}

/// Where an edit starts: the history mark and serial [`roll_back`]
/// returns to.
#[derive(Clone, Copy, Debug)]
pub struct Start {
    mark: u64,
    serial: u64,
}

impl Start {
    pub fn of(e: &Editor) -> Self {
        Self {
            mark: e.history_mark(),
            serial: e.history.history_serial,
        }
    }

    /// The history mark, for folding the edit's steps.
    pub fn mark(&self) -> u64 {
        self.mark
    }
}

/// Undoes the steps recorded since `start` and forgets them, so a refused
/// edit leaves the scene and its history as they were (NG-355): nothing
/// to redo, and the history serial back where it was, so the app records
/// no step for it.
pub fn roll_back(e: &mut Editor, start: Start) {
    let steps = e.steps_since(start.mark);
    for _ in 0..steps {
        let _ = e.dispatch(crate::Command::Undo);
    }
    let keep = e.history.redo.len().saturating_sub(steps);
    e.history.redo.truncate(keep);
    e.history.history_serial = start.serial;
}

/// Runs an edit headless: its lines, then one undo step (NG-354).
pub fn run(e: &mut Editor, name: &str, a: &Args) -> Result<Option<crate::Command>, String> {
    let plan = plan(e, name, a).ok_or_else(|| format!("Unknown graph edit {name}"))??;
    e.history.ran_lines.clear();
    e.history.recorded_as = None;
    let start = Start::of(e);
    for line in &plan.lines {
        let ran = crate::command_line::run_line(e, line)
            .unwrap_or_else(|| Err(format!("Unknown command in {line}")));
        if let Err(reason) = ran {
            roll_back(e, start);
            return Err(reason);
        }
    }
    if e.steps_since(start.mark) > 0 {
        crate::command_exec::fold_steps(e, start.mark, &plan.label);
    }
    e.history.ran_lines.extend(plan.lines);
    // NG-362a: a line that named nodes is recorded with their keys.
    if let Ok(Some(keys)) = graph_names::resolve(e, a) {
        e.history.recorded_as = Some(graph_names::recorded_line(name, &keys));
    }
    Ok(None)
}
