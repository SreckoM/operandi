//! The Schematic's picture of the rig (RG-70..72, F12): nodes for rig
//! pieces and the items they touch, ports for the channels in use, wires
//! from outputs to inputs. Built from the scene each time it is asked for
//! (a view, not data); `operandi.rig.schematic` returns it as JSON and the
//! app's Schematic window draws it. Wiring, unwiring and deleting go
//! through the `operandi.rig.*` commands (RG-71/72).
pub mod driver_projection;

use crate::Scene;
use crate::eval_state::driver_records::Catalog;
use crate::rig::{self, Piece};
use serde::Serialize;
use std::collections::BTreeMap;

/// A node: an item or a rig piece.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Node {
    /// `item:<id>` or `piece:<id>`.
    pub key: String,
    pub label: String,
    /// The item or piece id.
    pub id: u64,
    pub piece: bool,
    /// Pieces: the kind (`position`, `link`, `mod.expression`...).
    pub kind: Option<String>,
    /// A second header line saying what this node does when its kind
    /// alone doesn't: an expression's formula, a Math node's operation.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    /// Input ports (channels for items; inputs for pieces).
    pub inputs: Vec<String>,
    /// Output ports.
    pub outputs: Vec<String>,
    /// A loop broke it (RG-02: red).
    pub broken: bool,
    /// The column it lays out in: 0 drivers, 1 pieces, 2 driven.
    pub column: u8,
}

/// A wire from an output port to an input port.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Wire {
    pub from: String,
    pub from_port: String,
    pub to: String,
    pub to_port: String,
    /// The piece the wire belongs to (deleting the wire edits it).
    pub piece: u64,
    /// Made by the piece itself, not by the user: a constraint's or dynamic
    /// parent's output to its own item's world (Q5; Sylvain 2026-12-14,
    /// #1393). Drawn locked, and Delete refuses it with the reason. Target
    /// wires stay deletable (RG-72).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub locked: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Schematic {
    pub nodes: Vec<Node>,
    pub wires: Vec<Wire>,
}

/// The port name for an item's world (constraints read and write it).
pub const WORLD: &str = "world";

fn item_key(id: u64) -> String {
    format!("item:{id}")
}
fn piece_key(id: u64) -> String {
    format!("piece:{id}")
}

/// What a piece reads: (input port, item, item port).
fn piece_inputs(p: &Piece) -> Vec<(String, u64, String)> {
    match p.kind.as_str() {
        "link" => match (p.targets.first(), p.names.get("driver")) {
            (Some(&i), Some(c)) => vec![("driver".into(), i, c.clone())],
            _ => Vec::new(),
        },
        k if k.starts_with("mod.") => rig::modifier_inputs(p)
            .into_iter()
            .map(|(n, k)| (n, k.item, k.channel))
            .collect(),
        "dynamicParent" => p
            .targets
            .iter()
            .enumerate()
            .map(|(i, t)| (format!("parent {}", i + 1), *t, WORLD.to_owned()))
            .collect(),
        _ => {
            let mut out: Vec<(String, u64, String)> = p
                .targets
                .iter()
                .enumerate()
                .map(|(i, t)| (format!("target {}", i + 1), *t, WORLD.to_owned()))
                .collect();
            for (name, item) in &p.refs {
                out.push((name.clone(), *item, WORLD.to_owned()));
            }
            out
        }
    }
}

/// What a piece writes: (item, item port); `None` for an unwired modifier.
fn piece_output(p: &Piece) -> Option<(u64, String)> {
    if crate::rig_eval::channel_piece(p) {
        return p.names.get("driven").map(|c| (p.item, c.clone()));
    }
    Some((p.item, WORLD.to_owned()))
}

/// A direct link with both ends: (driver item, driver channel, driven
/// channel). The Schematic draws it as a plain wire, not a node. A
/// relationship link keeps its node (it holds a curve), and so does a
/// link missing an end or broken by a loop, so it can be found and fixed.
fn plain_link(p: &Piece) -> Option<(u64, String, String)> {
    plain_link_ends(p)
}

/// Whether the Schematic draws piece `p` as a wire, with no node of its
/// own (a plain link not broken by a loop). `broken` is
/// [`crate::rig_eval::broken_pieces`].
pub fn drawn_as_wire(p: &Piece, broken: &std::collections::BTreeSet<u64>) -> bool {
    plain_link_ends(p).is_some() && !broken.contains(&p.id)
}

fn plain_link_ends(p: &Piece) -> Option<(u64, String, String)> {
    if p.kind != "link" || p.names.get("mode").is_some_and(|m| m != "direct") || p.is_missing() {
        return None;
    }
    Some((
        *p.targets.first()?,
        p.names.get("driver")?.clone(),
        p.names.get("driven")?.clone(),
    ))
}

/// The rig as nodes and wires (RG-70): every piece, every item a piece
/// reads or writes, and on items the ports in use plus the channels
/// mapped on their nodes (rig_node_maps.rs, NG-17).
pub fn build(scene: &Scene) -> Schematic {
    build_with_drivers(scene, &Catalog::new())
}

pub fn build_with_drivers(scene: &Scene, catalog: &Catalog) -> Schematic {
    let mut out = build_rig(scene);
    if scene
        .items
        .iter()
        .any(|item| !item.common.kit_drivers.is_empty())
    {
        driver_projection::extend(&mut out, scene, catalog);
    }
    crate::rigging::rig_node_maps::extend(&mut out, scene);
    out
}

/// A piece node's second header line (`Node::detail`).
fn piece_detail(p: &Piece) -> Option<String> {
    match p.kind.as_str() {
        "mod.expression" => p
            .names
            .get("expr")
            .map(|x| x.trim().to_owned())
            .filter(|x| !x.is_empty()),
        // #1193: which operation, so a Math node doesn't read as "+" only.
        "mod.math" => Some(rig::math_formula(rig::math_op(p)).to_owned()),
        _ => None,
    }
}

fn build_rig(scene: &Scene) -> Schematic {
    let broken = crate::rig_eval::broken_pieces(scene);
    let mut item_ports: BTreeMap<u64, (Vec<String>, Vec<String>, bool, bool)> = BTreeMap::new();
    let mut out = Schematic::default();
    let add_port = |list: &mut Vec<String>, port: &str| {
        if !list.iter().any(|p| p == port) {
            list.push(port.to_owned());
        }
    };
    for p in &scene.animation.rig.pieces {
        if let Some((driver, port, driven)) = plain_link(p).filter(|_| !broken.contains(&p.id)) {
            // A plain link is just a wire between the two items (Sylvain
            // 2026-12-16): no node of its own. Deleting the wire removes
            // the link, as before (RG-72).
            let d = item_ports.entry(driver).or_default();
            add_port(&mut d.1, &port);
            d.2 = true;
            let e = item_ports.entry(p.item).or_default();
            add_port(&mut e.0, &driven);
            e.3 = true;
            out.wires.push(Wire {
                from: item_key(driver),
                from_port: port,
                to: item_key(p.item),
                to_port: driven,
                piece: p.id,
                locked: false,
            });
            continue;
        }
        let inputs = piece_inputs(p);
        let mut node = Node {
            key: piece_key(p.id),
            label: crate::rig_list::name(p),
            id: p.id,
            piece: true,
            kind: Some(p.kind.clone()),
            detail: piece_detail(p),
            inputs: Vec::new(),
            outputs: vec!["out".into()],
            broken: broken.contains(&p.id) || p.is_missing(),
            column: 1,
        };
        if p.kind.starts_with("mod.") {
            // Unwired inputs a modifier names (A, B...) as ports too; an
            // expression's are its formula's variables (#1194).
            let named: Vec<String> = match p.kind.as_str() {
                "mod.blend" => vec!["A".into(), "B".into(), "Blend".into()],
                "mod.math" => vec!["A".into(), "B".into()],
                "mod.clamp" => vec!["A".into(), "Min".into(), "Max".into()],
                "mod.switch" => vec!["Index".into(), "A".into(), "B".into()],
                "mod.expression" => rig::expression_inputs(p),
                _ => Vec::new(),
            };
            for n in &named {
                add_port(&mut node.inputs, n);
            }
        }
        for (port, item, item_port) in &inputs {
            add_port(&mut node.inputs, port);
            let e = item_ports.entry(*item).or_default();
            add_port(&mut e.1, item_port);
            e.2 = true;
            out.wires.push(Wire {
                from: item_key(*item),
                from_port: item_port.clone(),
                to: piece_key(p.id),
                to_port: port.clone(),
                piece: p.id,
                locked: false,
            });
        }
        if let Some((item, port)) = piece_output(p) {
            let e = item_ports.entry(item).or_default();
            add_port(&mut e.0, &port);
            e.3 = true;
            out.wires.push(Wire {
                from: piece_key(p.id),
                from_port: "out".into(),
                to: item_key(item),
                to_port: port,
                piece: p.id,
                locked: !crate::rig_eval::channel_piece(p),
            });
        } else if p.item != rig::UNBOUND_MODIFIER_ITEM {
            item_ports.entry(p.item).or_default();
        }
        out.nodes.push(node);
    }
    for (item, (inputs, outputs, drives, driven)) in item_ports {
        let label = scene
            .item(item)
            .map_or_else(|| format!("item {item} (missing)"), |i| i.name.clone());
        out.nodes.push(Node {
            key: item_key(item),
            label,
            id: item,
            piece: false,
            kind: None,
            detail: None,
            inputs,
            outputs,
            broken: scene.item(item).is_none(),
            column: match (drives, driven) {
                (true, false) => 0,
                _ => 2,
            },
        });
    }
    out
}

/// `operandi.rig.schematic`: the model as JSON (UIC-163).
pub fn answer(
    e: &crate::Editor,
    name: &str,
    _: &serde_json::Map<String, serde_json::Value>,
) -> Option<Result<String, String>> {
    (name == "operandi.rig.schematic").then(|| {
        let catalog = e.eval.driver_catalog();
        let mut model = build_with_drivers(&e.scene, &catalog);
        driver_projection::mark_problems(&mut model, &e.eval.driver_diagnostics().1);
        let mut json = serde_json::to_value(&model).map_err(|e| e.to_string())?;
        json["types"] = port_types_json(&e.scene, &catalog, &model);
        serde_json::to_string(&json).map_err(|e| e.to_string())
    })
}

/// The type of a port on one of the model's nodes (NG-21; #1393). Item
/// ports take their channel's type, piece ports their piece's, kit driver
/// ports their declared kind (needs the driver catalog).
pub fn port_type(
    scene: &Scene,
    catalog: &Catalog,
    node: &Node,
    port: &str,
    direction: crate::nodes::graph_model::Direction,
) -> crate::nodes::graph_model::PortType {
    use crate::nodes::graph_model::PortType;
    use crate::rigging::rig_port_types as types;
    if let Some(id) = driver_projection::parse(&node.key) {
        return driver_projection::port_kind(scene, catalog, id, port, direction)
            .map_or(PortType::Number, types::value_kind_type);
    }
    if node.piece {
        return scene
            .animation
            .rig
            .piece(node.id)
            .map_or(PortType::Number, |p| {
                types::piece_port_type(p, port, direction)
            });
    }
    types::item_channel_type(scene, node.id, port)
}

/// `{ node key: { "in": { port: type }, "out": { port: type } } }` for the
/// JSON answer.
fn port_types_json(scene: &Scene, catalog: &Catalog, model: &Schematic) -> serde_json::Value {
    use crate::nodes::graph_model::Direction;
    let side = |node: &Node, ports: &[String], direction: Direction| -> serde_json::Value {
        ports
            .iter()
            .map(|p| {
                let ty = port_type(scene, catalog, node, p, direction);
                (p.clone(), serde_json::Value::from(ty.name()))
            })
            .collect::<serde_json::Map<_, _>>()
            .into()
    };
    model
        .nodes
        .iter()
        .map(|n| {
            let sides = serde_json::json!({
                "in": side(n, &n.inputs, Direction::Input),
                "out": side(n, &n.outputs, Direction::Output),
            });
            (n.key.clone(), sides)
        })
        .collect::<serde_json::Map<_, _>>()
        .into()
}
