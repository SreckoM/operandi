//! Nodegraph ports on the rig level (node graph plan 1.4, #1386; NG-64..69).
//! A nodegraph port is a named connection point on the graph's surface
//! that carries the value of one output (its source), so it can be picked
//! up elsewhere without a wire running across the graph.
//!
//! This first part makes a port and places its receiving instance:
//! dropping a wire from an output on empty background asks for a name and
//! a scope (local or global; Sylvain, 2026-12-15), then
//! `operandi.graph.ngPortAdd` saves the port on the rig (`Rig::graph_ports`,
//! native v135) in one undo step. `operandi.graph.ngPortMove` moves an
//! instance, `operandi.graph.ngPortRemove` deletes the port. The port is
//! graph data: it never changes a result (NG-67).
//!
//! Giving instances (NG-189): `operandi.graph.ngPortPlace` puts one on a
//! page feeding inputs, `ngPortFeed` adds inputs to it, `ngPortUnplace`
//! removes it. The wires themselves are ordinary rig wires from the
//! source (NG-67), made by the same command line in one undo step.
//!
//! Unbound ports (NG-69): `ngPortUnbind` drops the source and the
//! receiving instance (the app removes the source's wires to the fed
//! inputs in the same undo step); the giving instances stay, with their
//! inputs, so `ngPortBind` can give the port a new source and the app
//! wires it to them again. A port whose source node was deleted counts as
//! unbound too.
//!
//! Provisional: groups' scope (NG-66, NG-68) comes with groups (1.3).

use crate::Editor;
use crate::Scene;
use crate::rig_schematic;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// One nodegraph port (NG-64).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GraphPort {
    pub id: u64,
    /// Unique on the level.
    pub name: String,
    /// Global ports are also usable inside groups (NG-66); local is the
    /// default.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub global: bool,
    /// The source: the node key and output channel it was made from;
    /// both empty while the port is unbound (NG-69).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub node: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub channel: String,
    /// Where it is drawn (NG-65).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub instances: Vec<PortInstance>,
}

/// One drawn instance of a port, on one Schematic page.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PortInstance {
    /// The workspace (page) it's on.
    pub workspace: u64,
    pub x: f32,
    pub y: f32,
    /// The one instance wired from the source (NG-65).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub receiving: bool,
    /// A giving instance's inputs, as `node|channel` (NG-65). Each also
    /// has an ordinary wire from the source in the rig (NG-67); the
    /// instance only stands for it on the page.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub feeds: Vec<String>,
}

impl GraphPort {
    /// Whether the port has a source that is still on the rig level
    /// (NG-69): not unbound, and its node and output still exist.
    pub fn is_bound(&self, model: &rig_schematic::Schematic) -> bool {
        !self.node.is_empty()
            && model
                .nodes
                .iter()
                .any(|n| n.key == self.node && n.outputs.contains(&self.channel))
    }
}

/// The canvas key of a port's instance: `ngport:<id>.<index>`.
pub fn instance_key(port: u64, instance: usize) -> String {
    format!("ngport:{port}.{instance}")
}

/// The port id and instance index in an instance key.
pub fn parse_key(key: &str) -> Option<(u64, usize)> {
    let (port, i) = key.strip_prefix("ngport:")?.split_once('.')?;
    Some((port.parse().ok()?, i.parse().ok()?))
}

/// A feed's `node|channel` text.
pub fn feed(node: &str, channel: &str) -> String {
    format!("{node}|{channel}")
}

/// The longest port name, in bytes, as other names in the scene.
const MAX_NAME: usize = 1024;

/// A port's default name: its source node's label and channel ("Camera 1
/// pos.X"; NG-64).
pub fn default_name(scene: &Scene, node: &str, channel: &str) -> String {
    let model = rig_schematic::build(scene);
    let label = model
        .nodes
        .iter()
        .find(|n| n.key == node)
        .map_or(node, |n| n.label.as_str());
    let base = format!("{label} {channel}");
    unique_name(scene, &base)
}

/// `base`, or `base 2`, `base 3`... the first not used on the level.
pub fn unique_name(scene: &Scene, base: &str) -> String {
    let taken = |n: &str| ports(scene).iter().any(|p| p.name == n);
    if !taken(base) {
        return base.to_owned();
    }
    (2..)
        .map(|i| format!("{base} {i}"))
        .find(|n| !taken(n))
        .expect("an unused number")
}

/// The level's ports.
pub fn ports(scene: &Scene) -> &[GraphPort] {
    &scene.animation.rig.graph_ports
}

/// The port made from this output, if there is one.
pub fn port_from<'a>(scene: &'a Scene, node: &str, channel: &str) -> Option<&'a GraphPort> {
    ports(scene)
        .iter()
        .find(|p| !p.node.is_empty() && p.node == node && p.channel == channel)
}

type Args = Map<String, Value>;

fn text<'a>(a: &'a Args, name: &str) -> Result<Option<&'a str>, String> {
    match a.get(name) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => Ok(Some(s.trim())),
        Some(_) => Err(format!("{name} is text")),
    }
}

fn id_arg(a: &Args, name: &str) -> Result<Option<u64>, String> {
    match a.get(name) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Number(n)) => n.as_u64().map(Some).ok_or(format!("{name} is an id")),
        Some(Value::String(s)) => s
            .trim()
            .parse()
            .map(Some)
            .map_err(|_| format!("{name} is an id")),
        Some(_) => Err(format!("{name} is an id")),
    }
}

/// `at:x/y`, a place on the page.
fn at_arg(a: &Args) -> Result<[f32; 2], String> {
    let at = text(a, "at")?.ok_or("Give at:x/y")?;
    let bad = || format!("at is x/y, such as 40/60, not {at}");
    let (x, y) = at.split_once('/').ok_or_else(bad)?;
    let (x, y): (f32, f32) = (
        x.trim().parse().map_err(|_| bad())?,
        y.trim().parse().map_err(|_| bad())?,
    );
    if x.is_finite() && y.is_finite() {
        Ok([x, y])
    } else {
        Err(bad())
    }
}

fn scope_arg(a: &Args) -> Result<bool, String> {
    match text(a, "scope")?.map(str::to_ascii_lowercase).as_deref() {
        None | Some("local") => Ok(false),
        Some("global") => Ok(true),
        Some(s) => Err(format!("scope is local or global, not {s}")),
    }
}

fn port_arg(e: &Editor, a: &Args) -> Result<u64, String> {
    let id = id_arg(a, "port")?.ok_or("Give port (its id)")?;
    if ports(&e.scene).iter().any(|p| p.id == id) {
        Ok(id)
    } else {
        Err(format!("No nodegraph port {id}"))
    }
}

fn port_ref(scene: &Scene, id: u64) -> &GraphPort {
    ports(scene).iter().find(|p| p.id == id).expect("checked")
}

/// `port:` and `instance:` (an index, 0 when not given).
fn instance_arg(e: &Editor, a: &Args) -> Result<(u64, usize), String> {
    let id = port_arg(e, a)?;
    let n = id_arg(a, "instance")?.unwrap_or(0) as usize;
    if n < port_ref(&e.scene, id).instances.len() {
        Ok((id, n))
    } else {
        Err(format!("Nodegraph port {id} has no instance {n}"))
    }
}

/// `feeds:node|channel,...`: inputs on the rig level, never the port's
/// own source node (it would read itself back).
fn feeds_arg(e: &Editor, a: &Args, id: u64) -> Result<Vec<String>, String> {
    let Some(list) = text(a, "feeds")? else {
        return Ok(Vec::new());
    };
    let source = port_ref(&e.scene, id).node.clone();
    let model = rig_schematic::build_with_drivers(&e.scene, &e.eval.driver_catalog());
    let mut out = Vec::new();
    for part in list.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        let (node, channel) = part
            .split_once('|')
            .ok_or_else(|| format!("Feeds are node|channel, such as piece:7|A, not {part}"))?;
        if node == source {
            return Err("A port can't feed the node it comes from".into());
        }
        let n = model
            .nodes
            .iter()
            .find(|n| n.key == node)
            .ok_or_else(|| format!("No node {node} on the rig level"))?;
        if !n.inputs.iter().any(|i| i == channel) {
            return Err(format!("{} has no input {channel}", n.label));
        }
        out.push(feed(node, channel));
    }
    Ok(out)
}

fn port_mut(scene: &mut Scene, id: u64) -> &mut GraphPort {
    scene
        .animation
        .rig
        .graph_ports
        .iter_mut()
        .find(|p| p.id == id)
        .expect("checked")
}

/// A new port's name: given, or the default; never empty, too long or
/// already used.
fn name_arg(e: &Editor, a: &Args, node: &str, channel: &str) -> Result<String, String> {
    let name = match text(a, "name")?.filter(|s| !s.is_empty()) {
        Some(n) => n.to_owned(),
        None => default_name(&e.scene, node, channel),
    };
    if name.len() > MAX_NAME {
        return Err(format!("A port name is at most {MAX_NAME} bytes"));
    }
    if ports(&e.scene).iter().any(|p| p.name == name) {
        return Err(format!(
            "There is already a nodegraph port named \"{name}\""
        ));
    }
    Ok(name)
}

/// The new port's source: an output that exists on the rig level and
/// isn't already a port's source (NG-188 places another instance of
/// that one instead).
fn source_args(e: &Editor, a: &Args) -> Result<(String, String), String> {
    let node = text(a, "node")?.ok_or("Give node (item:<id> or piece:<id>)")?;
    let channel = text(a, "channel")?
        .filter(|c| !c.is_empty())
        .ok_or("Give channel")?;
    let model = rig_schematic::build_with_drivers(&e.scene, &e.eval.driver_catalog());
    let found = model.nodes.iter().find(|n| n.key == node);
    let Some(n) = found else {
        return Err(format!("No node {node} on the rig level"));
    };
    if !n.outputs.iter().any(|o| o == channel) {
        return Err(format!("{} has no output {channel}", n.label));
    }
    if let Some(p) = port_from(&e.scene, node, channel) {
        return Err(format!(
            "{} {channel} already feeds the nodegraph port \"{}\"",
            n.label, p.name
        ));
    }
    Ok((node.to_owned(), channel.to_owned()))
}

fn workspace_arg(e: &Editor, a: &Args) -> Result<u64, String> {
    let id = id_arg(a, "workspace")?.ok_or("Give workspace (its id)")?;
    if e.scene.animation.rig.workspaces.iter().any(|w| w.id == id) {
        Ok(id)
    } else {
        Err(format!("No workspace {id}"))
    }
}

/// `operandi.graph.ngPortAdd`, `ngPortPlace`, `ngPortFeed`, `ngPortMove`,
/// `ngPortUnplace`, `ngPortRemove`, `ngPortSet`, `ngPortUnbind`,
/// `ngPortBind`.
pub fn run(e: &mut Editor, name: &str, a: &Args) -> Result<Option<crate::Command>, String> {
    match name {
        "operandi.graph.ngPortAdd" => {
            let ws = workspace_arg(e, a)?;
            let (node, channel) = source_args(e, a)?;
            let label = name_arg(e, a, &node, &channel)?;
            let global = scope_arg(a)?;
            let [x, y] = at_arg(a)?;
            e.anim_step("New Nodegraph Port", |e| {
                if e.scene.next_id >= u64::MAX - 1 {
                    return Err("Scene item/identity budget exhausted".into());
                }
                let id = e.scene.next_id;
                e.scene.next_id += 1;
                e.scene.animation.rig.graph_ports.push(GraphPort {
                    id,
                    name: label,
                    global,
                    node,
                    channel,
                    instances: vec![PortInstance {
                        workspace: ws,
                        x,
                        y,
                        receiving: true,
                        feeds: Vec::new(),
                    }],
                });
                Ok(true)
            })?;
        }
        "operandi.graph.ngPortMove" => {
            let (id, n) = instance_arg(e, a)?;
            let [x, y] = at_arg(a)?;
            e.anim_step("Move Nodegraph Port", |e| {
                let i = &mut port_mut(&mut e.scene, id).instances[n];
                let changed = i.x != x || i.y != y;
                (i.x, i.y) = (x, y);
                Ok(changed)
            })?;
        }
        "operandi.graph.ngPortPlace" => {
            let id = port_arg(e, a)?;
            let ws = workspace_arg(e, a)?;
            let [x, y] = at_arg(a)?;
            let feeds = feeds_arg(e, a, id)?;
            e.anim_step("Place Nodegraph Port", |e| {
                port_mut(&mut e.scene, id).instances.push(PortInstance {
                    workspace: ws,
                    x,
                    y,
                    receiving: false,
                    feeds,
                });
                Ok(true)
            })?;
        }
        "operandi.graph.ngPortFeed" => {
            let (id, n) = instance_arg(e, a)?;
            let feeds = feeds_arg(e, a, id)?;
            if port_ref(&e.scene, id).instances[n].receiving {
                return Err(
                    "The receiving instance takes the source; feed inputs from another instance"
                        .into(),
                );
            }
            e.anim_step("Feed from Nodegraph Port", |e| {
                let i = &mut port_mut(&mut e.scene, id).instances[n];
                let before = i.feeds.len();
                for f in feeds {
                    if !i.feeds.contains(&f) {
                        i.feeds.push(f);
                    }
                }
                Ok(i.feeds.len() != before)
            })?;
        }
        "operandi.graph.ngPortUnplace" => {
            let (id, n) = instance_arg(e, a)?;
            if port_ref(&e.scene, id).instances[n].receiving {
                return Err("That is the receiving instance: delete the port instead".into());
            }
            e.anim_step("Remove Nodegraph Port Instance", |e| {
                port_mut(&mut e.scene, id).instances.remove(n);
                Ok(true)
            })?;
        }
        "operandi.graph.ngPortSet" => {
            let id = port_arg(e, a)?;
            let rename = match text(a, "name")? {
                Some("") => return Err("A port name can't be empty".into()),
                Some(n) if n.len() > MAX_NAME => {
                    return Err(format!("A port name is at most {MAX_NAME} bytes"));
                }
                Some(n) if ports(&e.scene).iter().any(|p| p.name == n && p.id != id) => {
                    return Err(format!("There is already a nodegraph port named \"{n}\""));
                }
                other => other.map(str::to_owned),
            };
            let scope = a.contains_key("scope").then(|| scope_arg(a)).transpose()?;
            e.anim_step("Edit Nodegraph Port", |e| {
                let p = port_mut(&mut e.scene, id);
                let before = p.clone();
                if let Some(n) = rename {
                    p.name = n;
                }
                if let Some(g) = scope {
                    p.global = g;
                }
                Ok(*p != before)
            })?;
        }
        "operandi.graph.ngPortUnbind" => unbind(e, a)?,
        "operandi.graph.ngPortBind" => bind(e, a)?,
        "operandi.graph.ngPortRemove" => {
            let id = port_arg(e, a)?;
            e.anim_step("Delete Nodegraph Port", |e| {
                e.scene.animation.rig.graph_ports.retain(|p| p.id != id);
                Ok(true)
            })?;
        }
        _ => return Err(format!("Unknown command {name}")),
    }
    Ok(None)
}

/// `operandi.graph.ngPortUnbind` (NG-69): the source and the receiving
/// instance go; the giving instances stay with their inputs.
fn unbind(e: &mut Editor, a: &Args) -> Result<(), String> {
    let id = port_arg(e, a)?;
    e.anim_step("Unbind Nodegraph Port", |e| {
        let p = port_mut(&mut e.scene, id);
        let before = p.clone();
        p.node.clear();
        p.channel.clear();
        p.instances.retain(|i| !i.receiving);
        Ok(*p != before)
    })?;
    Ok(())
}

/// `operandi.graph.ngPortBind` (NG-69): an unbound port takes a new source
/// and its receiving instance is placed.
fn bind(e: &mut Editor, a: &Args) -> Result<(), String> {
    let id = port_arg(e, a)?;
    let model = rig_schematic::build_with_drivers(&e.scene, &e.eval.driver_catalog());
    if port_ref(&e.scene, id).is_bound(&model) {
        return Err(format!(
            "\"{}\" already has a source: unbind it first",
            port_ref(&e.scene, id).name
        ));
    }
    let ws = workspace_arg(e, a)?;
    let (node, channel) = source_args(e, a)?;
    if port_ref(&e.scene, id).instances.iter().any(|i| {
        i.feeds
            .iter()
            .any(|f| f.split('|').next() == Some(node.as_str()))
    }) {
        return Err("A port can't feed the node it comes from".into());
    }
    let [x, y] = at_arg(a)?;
    e.anim_step("Bind Nodegraph Port", |e| {
        let p = port_mut(&mut e.scene, id);
        (p.node, p.channel) = (node, channel);
        p.instances.retain(|i| !i.receiving);
        p.instances.insert(
            0,
            PortInstance {
                workspace: ws,
                x,
                y,
                receiving: true,
                feeds: Vec::new(),
            },
        );
        Ok(true)
    })?;
    Ok(())
}

/// `operandi.graph.ngPorts`: the level's nodegraph ports as JSON.
pub fn answer(e: &Editor, name: &str, _: &Args) -> Option<Result<String, String>> {
    (name == "operandi.graph.ngPorts")
        .then(|| serde_json::to_string(ports(&e.scene)).map_err(|e| e.to_string()))
}
