//! The node graph's reading commands (node graph 1.9, page 06 section
//! 3.1 and section 4, NG-370..373): `operandi.graph.levels`, `query`,
//! `kinds`, `types` and `canConnect`. All quiet: they read the scene and
//! change nothing.
//!
//! The rig level (`rig`) and the material levels (`material:<group id>`,
//! answered by `nodes::material_graph_query`, #1398) are on the graph
//! model; the mesh and tool levels join in steps 4 and 5 and are refused
//! with that reason until then. The query is built from the same page
//! view the Schematic draws from (`schematic_pages::page_with_drivers`),
//! so a script sees what the user sees (NG-370).

use serde_json::{Value, json};

use crate::Editor;
use crate::animation::ChannelKey;
use crate::eval_state::driver_records::Catalog;
use crate::nodes::graph_model::{Direction, PortType};
use crate::nodes::value_nodes;
use crate::rig_schematic::{self, Node, Schematic, Wire, driver_projection};
use crate::rigging::{graph_connect, graph_groups, graph_ports, schematic_values};
use crate::schematic_layout::Metrics;
use crate::schematic_pages::{self, PageId, PageView};
use crate::stack_level;

type Args = serde_json::Map<String, Value>;

/// The rig level's address (NG-360).
pub const RIG: &str = "rig";
/// The name every level's first page has (NG-361, Q31).
const DEFAULT_PAGE: &str = "Workspace";

/// The level argument: only `rig` so far. Absent means the rig.
pub(crate) fn level_arg(a: &Args) -> Result<(), String> {
    match a.get("level").and_then(Value::as_str).map(str::trim) {
        None | Some(RIG) => Ok(()),
        Some(other) => Err(format!(
            "Level {other} isn't on the node graph model yet: only rig and material:<group id> are (mesh stacks and tool presets join later)"
        )),
    }
}

/// A page's address: `rig/<page name>` (NG-361).
fn page_address(name: &str) -> String {
    format!("{RIG}/{name}")
}

/// The page argument: a workspace id, its name, or `rig/<name>`; `None`
/// when absent (the whole level, no layout).
pub(crate) fn page_arg(e: &Editor, a: &Args) -> Result<Option<(PageId, String)>, String> {
    let text = match a.get("page") {
        None | Some(Value::Null) => return Ok(None),
        Some(Value::Number(n)) => n.to_string(),
        Some(Value::String(s)) => s.trim().to_owned(),
        Some(_) => return Err("page is a workspace id or a page name".into()),
    };
    let name = text.strip_prefix("rig/").unwrap_or(&text);
    let pages = schematic_pages::pages(&e.scene);
    let found = pages.iter().find(|(id, n)| {
        n.eq_ignore_ascii_case(name) || matches!(id, PageId::Saved(ws) if ws.to_string() == name)
    });
    match found {
        Some((id, n)) => Ok(Some((*id, n.clone()))),
        None => Err(format!(
            "No page {text} on rig: {}",
            pages
                .iter()
                .map(|(_, n)| n.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        )),
    }
}

/// A port's channel address, `<node>.<port>` (NG-363).
fn port_address(node: &str, port: &str) -> String {
    format!("{node}.{port}")
}

/// Splits `<node>.<port>` at the first dot after the key (NG-363).
pub(crate) fn split_port(text: &str) -> Result<(&str, &str), String> {
    text.split_once('.')
        .filter(|(n, p)| !n.is_empty() && !p.is_empty())
        .ok_or_else(|| format!("A port is <node>.<port>, such as item:3.pos.X, not {text}"))
}

/// One port of a node, as the query lists it (NG-371a).
/// What the query reads ports with: the driver catalog, the level's
/// wires, and with `live:true` the scene posed at the current frame.
struct Ports<'a> {
    catalog: &'a Catalog,
    wires: &'a [Wire],
    posed: Option<std::borrow::Cow<'a, crate::Scene>>,
}

/// One port of a node, as the query lists it (NG-371a): its type, what
/// it is bound to, its own `value` (an item channel's stored value; a rig
/// piece's ports have none) and, when asked for, its `live` value (what
/// it carries at the current frame, as the Schematic's Show values reads
/// it, NG-137), never mixed with the own value (NG-18).
fn port_json(e: &Editor, ports: &Ports<'_>, n: &Node, port: &str, d: Direction) -> Value {
    let ty = rig_schematic::port_type(&e.scene, ports.catalog, n, port, d);
    let mut v = json!({
        "name": port,
        "type": ty.name(),
        "bind": "channel",
        "channel": port_address(&n.key, port),
    });
    let own = n
        .key
        .strip_prefix("item:")
        .and_then(|id| id.parse().ok())
        .and_then(|id| crate::animation::read(&e.scene, &ChannelKey::new(id, port)))
        .filter(|x| x.is_finite());
    if let Some(own) = own {
        v["value"] = json!(own);
    }
    if let Some(posed) = &ports.posed {
        let output = d == Direction::Output;
        v["live"] = json!(schematic_values::port_value(
            posed,
            ports.wires,
            &n.key,
            port,
            output
        ));
    }
    v
}

/// What a node stands for: the item or piece it references (NG-12).
fn kind_of(n: &Node) -> String {
    if driver_projection::parse(&n.key).is_some() {
        "kitDriver".into()
    } else if n.piece {
        n.kind.clone().unwrap_or_else(|| "piece".into())
    } else {
        "item".into()
    }
}

/// Where a node or group sits: `top` or its group's key.
fn parent_json(e: &Editor, key: &str) -> String {
    graph_groups::parent_of(&e.scene, key).map_or("top".into(), graph_groups::group_key)
}

/// The page's layout of node `key` (NG-371): where it is and whether it
/// is pinned.
fn layout_json(e: &Editor, page: PageId, view: &PageView, key: &str) -> Value {
    let at = view.positions.get(key).copied().unwrap_or_default();
    let pinned = match page {
        PageId::Saved(ws) => e
            .scene
            .animation
            .rig
            .workspaces
            .iter()
            .find(|w| w.id == ws)
            .and_then(|w| w.nodes.iter().find(|p| p.key == key))
            .is_some_and(|p| p.pin),
        _ => false,
    };
    json!({ "along": at[0], "across": at[1], "pinned": pinned })
}

fn node_json(e: &Editor, ctx: &Ports<'_>, n: &Node, layout: Option<Value>) -> Value {
    let ports = |list: &[String], d: Direction| -> Vec<Value> {
        list.iter().map(|p| port_json(e, ctx, n, p, d)).collect()
    };
    let mut v = json!({
        "key": n.key,
        "kind": kind_of(n),
        "name": n.label,
        "target": n.key,
        "state": if n.broken { vec!["broken"] } else { vec!["enabled"] },
        "inputs": ports(&n.inputs, Direction::Input),
        "outputs": ports(&n.outputs, Direction::Output),
        "parent": parent_json(e, &n.key),
    });
    if n.broken {
        v["reason"] = json!(n.detail.clone().unwrap_or_else(|| "Broken".into()));
    }
    if let Some(layout) = layout {
        v["layout"] = layout;
    }
    v
}

/// The wires among `keys` (all of them when `None`), each as its two
/// port addresses (NG-364).
fn wires_json(model: &Schematic, keys: Option<&[String]>) -> Vec<Value> {
    let shown = |k: &String| keys.is_none_or(|ks| ks.contains(k));
    model
        .wires
        .iter()
        .filter(|w| shown(&w.from) || shown(&w.to))
        .map(|w| {
            json!({
                "from": port_address(&w.from, &w.from_port),
                "to": port_address(&w.to, &w.to_port),
                "locked": w.locked,
            })
        })
        .collect()
}

/// `nodes:` as a list of keys (NG-372).
pub(crate) fn nodes_arg(a: &Args) -> Option<Vec<String>> {
    let text = a.get("nodes")?.as_str()?;
    let keys: Vec<String> = text
        .trim_matches(|c| c == '{' || c == '}')
        .split(',')
        .map(|k| k.trim().to_owned())
        .filter(|k| !k.is_empty())
        .collect();
    (!keys.is_empty()).then_some(keys)
}

/// `operandi.graph.query` (NG-370..373).
fn query(e: &Editor, a: &Args) -> Result<Value, String> {
    level_arg(a)?;
    let catalog = e.eval.driver_catalog();
    let page = page_arg(e, a)?;
    let (model, view) = match page {
        Some((id, _)) => {
            let mut view =
                schematic_pages::page_with_drivers(&e.scene, id, &Metrics::default(), &catalog);
            driver_projection::mark_problems(&mut view.schematic, &e.eval.driver_diagnostics().1);
            (view.schematic.clone(), Some((id, view)))
        }
        None => {
            let mut model = rig_schematic::build_with_drivers(&e.scene, &catalog);
            driver_projection::mark_problems(&mut model, &e.eval.driver_diagnostics().1);
            (model, None)
        }
    };
    let live = match a.get("live") {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::String(s)) if s == "true" || s == "false" => s == "true",
        Some(_) => return Err("live is true or false".into()),
    };
    let reader = Ports {
        catalog: &catalog,
        wires: &model.wires,
        posed: live.then(|| e.posed()),
    };
    let only = nodes_arg(a);
    let wanted = |k: &str| only.as_ref().is_none_or(|ks| ks.iter().any(|x| x == k));
    let nodes: Vec<Value> = model
        .nodes
        .iter()
        .filter(|n| wanted(&n.key))
        .map(|n| {
            let layout = view.as_ref().map(|(id, v)| layout_json(e, *id, v, &n.key));
            node_json(e, &reader, n, layout)
        })
        .collect();
    let groups: Vec<Value> = graph_groups::groups(&e.scene)
        .iter()
        .map(|g| {
            json!({
                "key": graph_groups::group_key(g.id),
                "name": g.name,
                "parent": g.parent.map_or("top".into(), graph_groups::group_key),
                "members": g.members,
            })
        })
        .collect();
    let ports: Vec<Value> = graph_ports::ports(&e.scene)
        .iter()
        .map(|p| json!({ "key": format!("port:{}", p.id), "name": p.name }))
        .collect();
    let mut out = json!({
        "level": RIG,
        "domain": "rigging",
        "readOnly": false,
        "nodes": nodes,
        "wires": wires_json(&model, only.as_deref()),
        "groups": groups,
        "nodegraphPorts": ports,
        "refusals": [],
    });
    if let (Some((_, name)), Some((_, v))) = (&page, &view) {
        out["page"] = json!(page_address(name));
        out["stubs"] = v
            .stubs
            .iter()
            .filter(|s| wanted(&s.node))
            .map(|s| {
                json!({
                    "port": port_address(&s.node, &s.port),
                    "output": s.output,
                    "other": s.other,
                })
            })
            .collect();
    }
    Ok(out)
}

/// `operandi.graph.levels` (NG-50): the levels and their pages.
fn levels(e: &Editor) -> Value {
    let mut pages: Vec<String> = schematic_pages::pages(&e.scene)
        .into_iter()
        .map(|(_, n)| page_address(&n))
        .collect();
    if pages.is_empty() {
        pages.push(page_address(DEFAULT_PAGE));
    }
    let mut out = vec![json!({ "level": RIG, "domain": "rigging", "name": "Rig", "pages": pages })];
    out.extend(crate::nodes::material_graph_query::levels(e));
    // Plan 4.1: one level per mesh item with a Mesh Stack (NG-360).
    for (item, name) in stack_level::levels(e) {
        let level = stack_level::address(item);
        out.push(json!({
            "level": level,
            "domain": "mesh",
            "name": format!("{name} Stack"),
            "pages": [format!("{level}/{DEFAULT_PAGE}")],
        }));
    }
    Value::Array(out)
}

/// `operandi.graph.kinds` (NG-170): what the rig's Add menu makes, with
/// the ports a new one has and their types. Each is built on a scratch
/// scene the way the menu builds it, so the ports are the real ones.
fn kinds(a: &Args) -> Result<Value, String> {
    level_arg(a)?;
    let mut list = vec![json!({
        "kind": "item",
        "name": "Item",
        "note": "A reference to a scene item: add it with target:item:<id> (NG-12). Its ports are the channels mapped on it.",
    })];
    for kind in crate::rig::MODIFIERS {
        let mut scratch = Editor::default();
        let made = crate::command_line::run_line(
            &mut scratch,
            &format!(
                "operandi.rig.modifierAdd kind:{} item:{}",
                &kind[4..],
                crate::rig::UNBOUND_MODIFIER_ITEM
            ),
        );
        let model = rig_schematic::build(&scratch.scene);
        let node = model.nodes.iter().find(|n| n.piece);
        let (inputs, outputs) = match (made, node) {
            (Some(Ok(_)), Some(n)) => {
                let catalog = Catalog::new();
                let ports = |list: &[String], d: Direction| -> Vec<Value> {
                    list.iter()
                        .map(|p| {
                            let ty = rig_schematic::port_type(&scratch.scene, &catalog, n, p, d);
                            json!({ "name": p, "type": ty.name() })
                        })
                        .collect()
                };
                (
                    ports(&n.inputs, Direction::Input),
                    ports(&n.outputs, Direction::Output),
                )
            }
            _ => (vec![], vec![]),
        };
        let mut entry = json!({
            "kind": kind,
            "name": crate::rig::label(kind),
            "inputs": inputs,
            "outputs": outputs,
        });
        if let Some(node) = crate::rig::modifier(kind) {
            entry
                .as_object_mut()
                .expect("an object")
                .extend(value_node_json(node));
        }
        list.push(entry);
    }
    Ok(Value::Array(list))
}

/// What the shared value node set says about a kind (NG-253): its family,
/// its id in every domain, its settings and what materials save it as.
fn value_node_json(node: &value_nodes::ValueNode) -> serde_json::Map<String, Value> {
    let settings: Vec<Value> = node
        .settings
        .iter()
        .map(|s| json!({ "name": s.name, "default": s.default }))
        .collect();
    let mut out = serde_json::Map::new();
    out.insert("family".into(), json!("value"));
    out.insert("valueNode".into(), json!(node.id));
    out.insert("settings".into(), Value::Array(settings));
    out.insert("materialx".into(), json!(node.materialx));
    if node.id == "math" {
        let ops: Vec<Value> = value_nodes::MATH_OPS
            .iter()
            .map(|m| json!({ "op": m.name, "formula": m.formula, "materialx": m.materialx }))
            .collect();
        out.insert("ops".into(), Value::Array(ops));
    }
    out
}

/// `operandi.graph.types` (NG-21, NG-21a/b): every port type, its
/// components and what it connects to.
fn types(a: &Args) -> Result<Value, String> {
    level_arg(a)?;
    let all: Vec<PortType> = PortType::built_in().collect();
    let list: Vec<Value> = all
        .iter()
        .map(|t| {
            json!({
                "type": t.name(),
                "data": t.is_data(),
                "components": t
                    .components()
                    .iter()
                    .map(|(n, c)| json!({ "name": n, "type": c.name() }))
                    .collect::<Vec<_>>(),
                "connectsTo": all
                    .iter()
                    .filter(|to| t.connects_to(to))
                    .map(PortType::name)
                    .collect::<Vec<_>>(),
            })
        })
        .collect();
    Ok(Value::Array(list))
}

/// `operandi.graph.canConnect` (NG-22, NG-34, NG-403): yes with the line
/// the wire would run and the wire it would replace, or the reason, in
/// the Schematic's own words.
fn can_connect(e: &Editor, a: &Args) -> Result<Value, String> {
    level_arg(a)?;
    let text = |k: &str| {
        a.get(k)
            .and_then(Value::as_str)
            .map(str::trim)
            .ok_or_else(|| format!("Give {k} (<node>.<port>)"))
    };
    let (from, from_port) = split_port(text("from")?)?;
    let (to, to_port) = split_port(text("to")?)?;
    let model = rig_schematic::build_with_drivers(&e.scene, &e.eval.driver_catalog());
    let model = graph_connect::with_item_ends(model, &e.scene, &[from, to]);
    Ok(
        match graph_connect::connect_line(&model, from, from_port, to, to_port) {
            Ok(line) => {
                let old = model
                    .wires
                    .iter()
                    .find(|w| w.to == to && w.to_port == to_port && !w.locked);
                let same = old.is_some_and(|w| w.from == from && w.from_port == from_port);
                json!({
                    "ok": !same,
                    "reason": same.then_some("Those ports are already wired"),
                    "line": (!same).then_some(line),
                    "replaces": old
                        .filter(|_| !same)
                        .map(|w| port_address(&w.from, &w.from_port)),
                })
            }
            Err(reason) => json!({ "ok": false, "reason": reason }),
        },
    )
}

/// `read` with nodes written by name turned into keys (NG-362a).
fn by_key(
    e: &Editor,
    a: &Args,
    read: fn(&Editor, &Args) -> Result<Value, String>,
) -> Result<Value, String> {
    match crate::rigging::graph_names::resolve(e, a)? {
        Some(keys) => read(e, &keys),
        None => read(e, a),
    }
}

/// The reading commands' answers.
pub fn answer(e: &Editor, name: &str, a: &Args) -> Option<Result<String, String>> {
    const READING: [&str; 5] = [
        "operandi.graph.canConnect",
        "operandi.graph.kinds",
        "operandi.graph.levels",
        "operandi.graph.query",
        "operandi.graph.types",
    ];
    if let Some(item) = stack_level::level_of(a).filter(|_| READING.contains(&name)) {
        return Some(
            stack_answer(e, name, a, item)
                .and_then(|v| serde_json::to_string(&v).map_err(|e| e.to_string())),
        );
    }
    let material = crate::nodes::material_graph_query::answer(e, name, a);
    let value = match (name, material) {
        (_, Some(value)) => value,
        // Port types are the same on every level (NG-21).
        ("operandi.graph.types", None)
            if crate::nodes::material_graph_query::level_group(e, a).is_some() =>
        {
            types(&Args::new())
        }
        _ => match name {
            "operandi.graph.levels" => Ok(levels(e)),
            "operandi.graph.query" => by_key(e, a, query),
            "operandi.graph.kinds" => kinds(a),
            "operandi.graph.types" => types(a),
            "operandi.graph.canConnect" => by_key(e, a, can_connect),
            _ => return None,
        },
    };
    Some(value.and_then(|v| serde_json::to_string(&v).map_err(|e| e.to_string())))
}

/// A reading command on a Mesh Stack level (plan 4.1).
fn stack_answer(
    e: &Editor,
    name: &str,
    a: &Args,
    item: Result<u64, String>,
) -> Result<Value, String> {
    let item = item?;
    match name {
        "operandi.graph.levels" => Ok(levels(e)),
        "operandi.graph.query" => Ok(stack_level::build(e, item)?.to_json()),
        "operandi.graph.types" => types(&Args::new()),
        "operandi.graph.kinds" => Ok(crate::stack_steps::kinds()),
        "operandi.graph.canConnect" => {
            let text = |k: &str| {
                a.get(k)
                    .and_then(Value::as_str)
                    .ok_or_else(|| format!("Give {k} (<node>.<port>)"))
            };
            let g = stack_level::build(e, item)?.with_item_ends(e, &[text("from")?, text("to")?]);
            Ok(match stack_level::connect(&g, text("from")?, text("to")?) {
                Ok((_, lines)) => json!({ "ok": true, "lines": lines }),
                Err(reason) => json!({ "ok": false, "reason": reason }),
            })
        }
        _ => Err(format!(
            "{} isn't available on a Mesh Stack level yet",
            name.trim_start_matches("operandi.graph.")
        )),
    }
}

/// The reading commands change nothing: their answers come from
/// [`answer`].
pub fn run(_: &mut Editor, _: &str, _: &Args) -> Result<Option<crate::Command>, String> {
    Ok(None)
}
