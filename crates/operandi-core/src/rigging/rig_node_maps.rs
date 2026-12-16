//! Item nodes' channel maps on the rig level (node graph 2.2a, #1394;
//! NG-16, NG-17..17d). An item node shows the channels its item has wired
//! plus the ones the user mapped, each as an input (the graph writes it)
//! or an output (the graph reads it). The mapping is node data, not page
//! layout (NG-17a): it is saved on the rig (`Rig::node_maps`, native
//! v134), the same on every Schematic page, and every change is one undo
//! step through `operandi.graph.map`.
//!
//! Channels dragged onto a page (#54) map as outputs (NG-177), and old
//! files' per-page channels (`Placement::channels`) become mapped outputs
//! when the file is read (`adopt_page_channels`).

use crate::Editor;
use crate::Scene;
use crate::nodes::graph_model::channels_overlap;
use crate::rig_schematic::{self, Schematic};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// One item node's mapped channels, in the order mapped.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NodeMap {
    /// The item the node references.
    pub item: u64,
    /// Channels shown as inputs (the graph can drive them).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub inputs: Vec<String>,
    /// Channels shown as outputs (the graph can read them).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub outputs: Vec<String>,
}

/// What `as:` asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MapAs {
    Input,
    Output,
    /// Unmap: the port goes, with its wires (NG-17a).
    None,
}

impl MapAs {
    pub fn parse(s: &str) -> Result<Self, String> {
        match s.trim().to_ascii_lowercase().as_str() {
            "input" | "in" => Ok(MapAs::Input),
            "output" | "out" => Ok(MapAs::Output),
            "none" => Ok(MapAs::None),
            _ => Err(format!("as is input, output or none, not {s}")),
        }
    }
}

/// Composed ports every item has (NG-17d): its world matrix and its
/// transform groups.
const GROUP_PORTS: [&str; 4] = [rig_schematic::WORLD, "pos", "rot", "scl"];

/// A wire on one of the item's channels, as the piece end that removes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WireEnd {
    pub piece: u64,
    pub port: String,
    pub locked: bool,
}

/// What a mapping change does, worked out before anything changes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MapPlan {
    pub item: u64,
    pub channel: String,
    pub to: MapAs,
    /// Wires that go with an unmapped channel.
    pub unwire: Vec<WireEnd>,
}

/// The item's saved map, if any.
pub fn map_of(scene: &Scene, item: u64) -> Option<&NodeMap> {
    scene
        .animation
        .rig
        .node_maps
        .iter()
        .find(|m| m.item == item)
}

/// Whether `channel` names something on the item a node can map.
fn is_channel(scene: &Scene, item: u64, channel: &str) -> bool {
    if GROUP_PORTS.contains(&channel) {
        return scene.item(item).is_some_and(|i| i.environment.is_none());
    }
    crate::animation::read(scene, &crate::animation::ChannelKey::new(item, channel)).is_some()
}

/// The model's wires on the item's channels that overlap `channel`:
/// (into the item, out of the item).
fn wires_on(model: &Schematic, item: u64, channel: &str) -> (Vec<WireEnd>, Vec<WireEnd>) {
    let key = format!("item:{item}");
    let mut ins = Vec::new();
    let mut outs = Vec::new();
    for w in &model.wires {
        if w.to == key && channels_overlap(&w.to_port, channel) {
            ins.push((w, w.from.as_str(), w.from_port.clone()));
        } else if w.from == key && channels_overlap(&w.from_port, channel) {
            outs.push((w, w.to.as_str(), w.to_port.clone()));
        }
    }
    let end = |(w, node, port): (&rig_schematic::Wire, &str, String)| WireEnd {
        // Kit driver wires aren't pieces: `piece` is 0 there and unmapping
        // refuses them below. An item-to-item wire is a plain link.
        piece: if node.starts_with("piece:") || node.starts_with("item:") {
            w.piece
        } else {
            0
        },
        port,
        locked: w.locked,
    };
    (
        ins.into_iter().map(end).collect(),
        outs.into_iter().map(end).collect(),
    )
}

fn mapped(list: &[String], channel: &str) -> bool {
    list.iter().any(|c| channels_overlap(c, channel))
}

/// Works out a mapping change, or why it's refused (NG-34). Refusals
/// change nothing.
pub fn plan(
    scene: &Scene,
    model: &Schematic,
    item: u64,
    channel: &str,
    to: MapAs,
) -> Result<MapPlan, String> {
    let name = scene
        .item(item)
        .map(|i| i.name.clone())
        .ok_or(format!("No item {item}"))?;
    if !is_channel(scene, item, channel) {
        return Err(format!("{name} has no channel {channel}"));
    }
    let (ins, outs) = wires_on(model, item, channel);
    let saved = map_of(scene, item).cloned().unwrap_or_default();
    let is_in = !ins.is_empty() || mapped(&saved.inputs, channel);
    let is_out = !outs.is_empty() || mapped(&saved.outputs, channel);
    let loop_refusal = |was: &str| {
        format!("{channel} is already an {was} here: reading it back would make a loop")
    };
    let mut unwire = Vec::new();
    match to {
        MapAs::Input if is_in => return Err(format!("{channel} is already mapped here")),
        MapAs::Output if is_out => return Err(format!("{channel} is already mapped here")),
        // An unwired mapping just changes side; a wired one would loop.
        MapAs::Input if !outs.is_empty() => return Err(loop_refusal("output")),
        MapAs::Output if !ins.is_empty() => return Err(loop_refusal("input")),
        MapAs::Input | MapAs::Output => {}
        MapAs::None if !is_in && !is_out => {
            return Err(format!("{channel} isn't mapped on {name}"));
        }
        MapAs::None => {
            for w in ins.into_iter().chain(outs) {
                if w.locked {
                    return Err(format!(
                        "{channel} has a wire its constraint makes itself: delete the constraint to remove it"
                    ));
                }
                if w.piece == 0 {
                    return Err(format!(
                        "{channel} is wired to a kit driver: change the driver to remove it"
                    ));
                }
                unwire.push(w);
            }
        }
    }
    Ok(MapPlan {
        item,
        channel: channel.to_owned(),
        to,
        unwire,
    })
}

/// Applies a plan: one map entry changes and the unmapped channel's wires
/// go. Constraint targets are removed last first, so earlier target
/// numbers stay right.
pub fn apply(scene: &mut Scene, plan: &MapPlan) -> Result<(), String> {
    let mut ends = plan.unwire.clone();
    ends.sort_by(|a, b| b.port.cmp(&a.port));
    for w in &ends {
        if scene.animation.rig.piece(w.piece).is_some() {
            crate::rigging::rig_commands::unwire(scene, w.piece, &w.port)?;
        }
    }
    let maps = &mut scene.animation.rig.node_maps;
    let at = match maps.iter().position(|m| m.item == plan.item) {
        Some(at) => at,
        None => {
            maps.push(NodeMap {
                item: plan.item,
                ..NodeMap::default()
            });
            maps.len() - 1
        }
    };
    let m = &mut maps[at];
    m.inputs.retain(|c| !channels_overlap(c, &plan.channel));
    m.outputs.retain(|c| !channels_overlap(c, &plan.channel));
    match plan.to {
        MapAs::Input => m.inputs.push(plan.channel.clone()),
        MapAs::Output => m.outputs.push(plan.channel.clone()),
        MapAs::None => {}
    }
    if m.inputs.is_empty() && m.outputs.is_empty() {
        maps.remove(at);
    }
    Ok(())
}

/// Maps each of `channels` on `item`'s node as `to`, one after another,
/// skipping any already shown there (mapped or wired) or refused
/// (NG-177: a drop never fails for a channel that is already in place).
/// True when one was mapped.
pub fn map_quietly(
    scene: &mut Scene,
    model: &Schematic,
    item: u64,
    channels: &[String],
    to: MapAs,
) -> bool {
    let mut changed = false;
    for c in channels {
        // Already mapped on either side: left as it is (plan would move an
        // unwired one to the other side, which a drop doesn't ask for).
        let shown =
            map_of(scene, item).is_some_and(|m| mapped(&m.inputs, c) || mapped(&m.outputs, c));
        if shown {
            continue;
        }
        if let Ok(p) = plan(scene, model, item, c, to)
            && apply(scene, &p).is_ok()
        {
            changed = true;
        }
    }
    changed
}

/// Old files (#54, before node graph 2.2b) kept the channels dragged onto
/// each Schematic page as page data, shown on both sides. They become the
/// item node's mapped outputs (NG-177; a wired channel is shown by its
/// wire already) and leave the pages, so the mapping is the same on every
/// page (NG-17a). Runs once, when the file is read.
pub fn adopt_page_channels(scene: &mut Scene) {
    let mut found: Vec<(u64, Vec<String>)> = Vec::new();
    for w in &mut scene.animation.rig.workspaces {
        for p in &mut w.nodes {
            let channels = std::mem::take(&mut p.channels);
            let Some(item) = p.key.strip_prefix("item:").and_then(|i| i.parse().ok()) else {
                continue;
            };
            match found.iter_mut().find(|(i, _)| *i == item) {
                Some((_, list)) => list.extend(channels),
                None if !channels.is_empty() => found.push((item, channels)),
                None => {}
            }
        }
    }
    if found.is_empty() {
        return;
    }
    let model = rig_schematic::build(scene);
    for (item, channels) in found {
        map_quietly(scene, &model, item, &channels, MapAs::Output);
    }
}

/// Adds the saved maps' channels to the model's item nodes, bringing in
/// items that have a map but no wires (rig_schematic::build).
pub fn extend(model: &mut Schematic, scene: &Scene) {
    for m in &scene.animation.rig.node_maps {
        let key = format!("item:{}", m.item);
        let at = match model.nodes.iter().position(|n| n.key == key) {
            Some(at) => at,
            None => {
                model.nodes.push(rig_schematic::Node {
                    key,
                    label: scene
                        .item(m.item)
                        .map_or_else(|| format!("item {} (missing)", m.item), |i| i.name.clone()),
                    id: m.item,
                    piece: false,
                    kind: None,
                    detail: None,
                    inputs: Vec::new(),
                    outputs: Vec::new(),
                    broken: scene.item(m.item).is_none(),
                    column: 2,
                });
                model.nodes.len() - 1
            }
        };
        let node = &mut model.nodes[at];
        for c in &m.inputs {
            if !node.inputs.contains(c) {
                node.inputs.push(c.clone());
            }
        }
        for c in &m.outputs {
            if !node.outputs.contains(c) {
                node.outputs.push(c.clone());
            }
        }
    }
}

type Args = Map<String, Value>;

fn text<'a>(a: &'a Args, name: &str) -> Result<Option<&'a str>, String> {
    match a.get(name) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => Ok(Some(s.as_str())),
        Some(_) => Err(format!("{name} must be text")),
    }
}

/// The item a `node:` argument names: `item:<id>` (or a bare id).
/// Pieces' ports are fixed by their kind (NG-17), so they can't be mapped.
fn node_item(node: &str) -> Result<u64, String> {
    let node = node.trim();
    if let Some(rest) = node.strip_prefix("piece:") {
        return Err(format!(
            "piece:{rest} has fixed ports: only item nodes map channels"
        ));
    }
    if node.contains('#') {
        return Err("One node per item for now: give item:<id> without #".into());
    }
    node.strip_prefix("item:")
        .unwrap_or(node)
        .parse()
        .map_err(|_| format!("node is item:<id>, not {node}"))
}

/// `operandi.graph.map`: map a channel on an item node as an input or an
/// output, or unmap it (as:none, which removes its wires). One undo step.
pub fn run(e: &mut Editor, name: &str, a: &Args) -> Result<Option<crate::Command>, String> {
    if name != "operandi.graph.map" {
        return Err(format!("{name} isn't a mapping command"));
    }
    if let Some(level) = text(a, "level")?
        && !level.trim().eq_ignore_ascii_case("rig")
    {
        return Err(format!(
            "Only the rig level maps channels for now, not {level}"
        ));
    }
    let item = node_item(text(a, "node")?.ok_or("Give node:item:<id>")?)?;
    let channel = text(a, "channel")?
        .map(str::trim)
        .filter(|c| !c.is_empty())
        .ok_or("Give channel")?
        .to_owned();
    let to = MapAs::parse(text(a, "as")?.ok_or("Give as:input, output or none")?)?;
    let model = rig_schematic::build_with_drivers(&e.scene, &e.eval.driver_catalog());
    let plan = plan(&e.scene, &model, item, &channel, to)?;
    let label = match to {
        MapAs::None => "Unmap Channel",
        _ => "Map Channel",
    };
    e.anim_step(label, |e| apply(&mut e.scene, &plan).map(|()| true))?;
    Ok(None)
}
