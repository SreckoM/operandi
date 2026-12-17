//! Groups on the rig level (node graph plan 1.3, #1385; NG-53..59).
//! A group holds nodes and other groups of the level; every node and
//! group has one parent, a group or the level itself (NG-53).
//!
//! Groups stay out of the rig's data (NG-57, NG-58): the rig keeps its
//! ordinary wires from source to input, and a group's ports are worked
//! out from the wires that cross its edge. A wire from outside into a
//! member goes through one input port per outside source, however many
//! members it feeds; a wire from a member to outside goes through one
//! output port per member output (NG-59). So grouping, ungrouping and
//! moving a node in or out never change a result, and reroute nothing:
//! the ports follow the wires.
//!
//! Whether a group is shown open (a frame round its members) or closed
//! (one node) is kept per Schematic workspace (NG-127a).
//!
//! A group also keeps the ports the user has made or changed (NG-217:
//! named, reordered, made with no wire yet, or holding an own value,
//! NG-56; `graph_group_ports.rs`). A kept port takes over the worked-out
//! port with the same source; the others stay worked out from the wires.

use crate::Editor;
use crate::Scene;
use crate::rig_schematic;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

/// One group (NG-53).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GraphGroup {
    pub id: u64,
    pub name: String,
    /// The group it sits in; none at the top of the level.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<u64>,
    /// Its own nodes (`item:<id>`, `piece:<id>`); groups inside it name it
    /// as their parent instead.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub members: Vec<String>,
    /// The workspaces where it is shown closed, as one node (NG-127a).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub closed: Vec<u64>,
    /// The ports the user made or changed, in their order (NG-217).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ports: Vec<GroupPort>,
}

/// A port the user made or changed (NG-54, NG-217).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GroupPort {
    /// Unique within its group, never reused there.
    pub id: u64,
    /// The name the user gave it; empty: named after what it's wired to
    /// (NG-127e, `port_label`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    pub input: bool,
    /// The rig output it carries, `node|channel`: for an input, the
    /// outside source wired to it; for an output, the member output that
    /// feeds it. None: nothing wired to it yet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    /// An input's member inputs, `node|channel`: the ones it feeds with
    /// its own value (NG-56) while nothing is wired to it from outside.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub feeds: Vec<String>,
    /// An output's outside inputs, `node|channel`: the ones it feeds once
    /// a member feeds it, kept while nothing does (Sylvain, 2026-12-16).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub targets: Vec<String>,
}

/// A group's key: `group:<id>` (NG-10).
pub fn group_key(id: u64) -> String {
    format!("group:{id}")
}

/// The group id in a group key.
pub fn parse_key(key: &str) -> Option<u64> {
    key.strip_prefix("group:")?.parse().ok()
}

/// The level's groups.
pub fn groups(scene: &Scene) -> &[GraphGroup] {
    &scene.animation.rig.graph_groups
}

pub fn group(scene: &Scene, id: u64) -> Option<&GraphGroup> {
    groups(scene).iter().find(|g| g.id == id)
}

/// The group a node or group sits in; none at the top.
pub fn parent_of(scene: &Scene, key: &str) -> Option<u64> {
    match parse_key(key) {
        Some(id) => group(scene, id).and_then(|g| g.parent),
        None => groups(scene)
            .iter()
            .find(|g| g.members.iter().any(|m| m == key))
            .map(|g| g.id),
    }
}

/// The groups round a node or group, innermost first.
pub fn ancestors(scene: &Scene, key: &str) -> Vec<u64> {
    let mut out = vec![];
    let mut at = parent_of(scene, key);
    while let Some(id) = at {
        if out.contains(&id) {
            break;
        }
        out.push(id);
        at = group(scene, id).and_then(|g| g.parent);
    }
    out
}

/// Whether `key` sits in group `id`, at any depth.
pub fn inside(scene: &Scene, key: &str, id: u64) -> bool {
    ancestors(scene, key).contains(&id)
}

/// One port of a group as it shows (NG-54).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PortView {
    /// `#<id>` for a kept port, else its source (`node|channel`).
    pub key: String,
    /// A kept port's id.
    pub kept: Option<u64>,
    /// The name the user gave it, if any.
    pub name: Option<String>,
    /// The name it shows (NG-127e): the user's, else the node it's wired
    /// to inside the group, else the one outside, else `none`.
    pub label: String,
    pub input: bool,
    /// The rig output it carries (`GroupPort::source`).
    pub source: Option<String>,
    /// An input's member inputs: the ones wired from its source, and a
    /// kept port's own `feeds`.
    pub feeds: Vec<String>,
    /// An output's outside inputs: the ones wired from its source, and a
    /// kept port's own `targets`.
    pub targets: Vec<String>,
    /// Something inside uses it (NG-128a): an input feeds a member, an
    /// output is fed by one.
    pub used: bool,
}

/// A group's ports (NG-54, NG-59): its kept ports in their order, then
/// one per source whose wires cross its edge and no kept port carries,
/// inward (inputs) and outward (outputs).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ports {
    pub inputs: Vec<PortView>,
    pub outputs: Vec<PortView>,
}

impl Ports {
    /// The port that carries `source` across the edge, inward or out.
    pub fn carrying(&self, input: bool, source: &str) -> Option<&PortView> {
        let list = if input { &self.inputs } else { &self.outputs };
        list.iter().find(|p| p.source.as_deref() == Some(source))
    }

    pub fn by_key(&self, key: &str) -> Option<&PortView> {
        self.inputs
            .iter()
            .chain(&self.outputs)
            .find(|p| p.key == key)
    }
}

/// The node in a `node|channel` end.
pub fn end_node(end: &str) -> &str {
    end.split_once('|').map_or(end, |(n, _)| n)
}

/// Group `id`'s ports, from its kept ports and the rig's wires.
pub fn ports(scene: &Scene, model: &rig_schematic::Schematic, id: u64) -> Ports {
    let mut out = Ports::default();
    let within = |end: &str| inside(scene, end_node(end), id);
    for p in group(scene, id).map_or(&[][..], |g| &g.ports) {
        let view = PortView {
            key: format!("#{}", p.id),
            kept: Some(p.id),
            name: (!p.name.is_empty()).then(|| p.name.clone()),
            label: String::new(),
            input: p.input,
            source: p.source.clone(),
            feeds: p.feeds.iter().filter(|f| within(f)).cloned().collect(),
            targets: p.targets.iter().filter(|t| !within(t)).cloned().collect(),
            used: false,
        };
        if p.input {
            out.inputs.push(view);
        } else {
            out.outputs.push(view);
        }
    }
    for w in &model.wires {
        let (from, to) = (inside(scene, &w.from, id), inside(scene, &w.to, id));
        let source = format!("{}|{}", w.from, w.from_port);
        let target = format!("{}|{}", w.to, w.to_port);
        let (list, input) = match (from, to) {
            (false, true) => (&mut out.inputs, true),
            (true, false) => (&mut out.outputs, false),
            _ => continue,
        };
        let i = match list
            .iter()
            .position(|p| p.source.as_deref() == Some(&source))
        {
            Some(i) => i,
            None => {
                list.push(PortView {
                    key: source.clone(),
                    input,
                    source: Some(source),
                    ..PortView::default()
                });
                list.len() - 1
            }
        };
        let ends = if input {
            &mut list[i].feeds
        } else {
            &mut list[i].targets
        };
        if !ends.contains(&target) {
            ends.push(target);
        }
    }
    for p in &mut out.inputs {
        p.used = !p.feeds.is_empty();
    }
    for p in &mut out.outputs {
        p.used = p.source.as_deref().is_some_and(within);
    }
    for p in out.inputs.iter_mut() {
        let outer: Vec<String> = p.source.iter().cloned().collect();
        p.label = port_label(model, p, &outer);
    }
    for p in out.outputs.iter_mut() {
        let outer = p.targets.clone();
        p.label = port_label(model, p, &outer);
    }
    distinct(&mut out.inputs);
    distinct(&mut out.outputs);
    out
}

/// What a port nothing names shows (Sylvain, 2026-12-16).
const UNWIRED_NAME: &str = "none";

/// A port's shown name (NG-127e): the user's; else the node it's wired to
/// inside the group; else, with only an outside node wired, that one's;
/// else `none`. `outer` is its outside ends.
fn port_label(model: &rig_schematic::Schematic, p: &PortView, outer: &[String]) -> String {
    if let Some(n) = &p.name {
        return n.clone();
    }
    let inner: Vec<&String> = if p.input {
        p.feeds.iter().collect()
    } else {
        p.source.iter().collect()
    };
    let node = |end: &str| {
        let key = end_node(end);
        model
            .nodes
            .iter()
            .find(|n| n.key == key)
            .map_or(key.to_owned(), |n| n.label.clone())
    };
    inner
        .first()
        .map(|s| s.as_str())
        .or(outer.first().map(String::as_str))
        .map_or(UNWIRED_NAME.to_owned(), node)
}

/// Two unnamed ports on one side that would show the same node's name
/// also show their channel (`Sphere pos.Z`).
fn distinct(list: &mut [PortView]) {
    let shown: Vec<String> = list.iter().map(|p| p.label.clone()).collect();
    for (i, p) in list.iter_mut().enumerate() {
        let twice = shown.iter().filter(|l| **l == shown[i]).count() > 1;
        if !twice || p.name.is_some() || p.label == UNWIRED_NAME {
            continue;
        }
        let end = if p.input {
            p.feeds.first().or(p.source.as_ref())
        } else {
            p.source.as_ref()
        };
        if let Some((_, ch)) = end.and_then(|e| e.split_once('|')) {
            p.label = format!("{} {ch}", p.label);
        }
    }
}

type Args = Map<String, Value>;

pub(super) fn text<'a>(a: &'a Args, name: &str) -> Result<Option<&'a str>, String> {
    match a.get(name) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => Ok(Some(s.trim())),
        Some(_) => Err(format!("{name} is text")),
    }
}

pub(super) fn id_arg(a: &Args, name: &str) -> Result<Option<u64>, String> {
    match a.get(name) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Number(n)) => n.as_u64().map(Some).ok_or(format!("{name} is an id")),
        Some(Value::String(s)) => {
            let s = s.trim();
            parse_key(s)
                .or_else(|| s.parse().ok())
                .map(Some)
                .ok_or(format!("{name} is an id"))
        }
        Some(_) => Err(format!("{name} is an id")),
    }
}

pub(super) fn group_arg(e: &Editor, a: &Args) -> Result<u64, String> {
    let id = id_arg(a, "group")?.ok_or("Give group (its id or group:<id>)")?;
    if group(&e.scene, id).is_some() {
        Ok(id)
    } else {
        Err(format!("No group {id}"))
    }
}

pub(super) fn group_mut(scene: &mut Scene, id: u64) -> &mut GraphGroup {
    scene
        .animation
        .rig
        .graph_groups
        .iter_mut()
        .find(|g| g.id == id)
        .expect("checked")
}

/// The longest group name, in bytes, as other names in the scene.
const MAX_NAME: usize = 1024;

pub(super) fn name_ok(name: &str) -> Result<(), String> {
    if name.is_empty() {
        Err("A group name can't be empty".into())
    } else if name.len() > MAX_NAME {
        Err(format!("A group name is at most {MAX_NAME} bytes"))
    } else {
        Ok(())
    }
}

/// `Group`, `Group 2`... the first name not used on the level.
fn default_name(scene: &Scene) -> String {
    let taken = |n: &str| groups(scene).iter().any(|g| g.name == n);
    (1..)
        .map(|i| {
            if i == 1 {
                "Group".to_owned()
            } else {
                format!("Group {i}")
            }
        })
        .find(|n| !taken(n))
        .expect("an unused number")
}

/// `nodes:`: two or more nodes or groups of the level, all with the same
/// parent (NG-215). Returns them and that parent.
fn nodes_arg(e: &Editor, a: &Args) -> Result<(Vec<String>, Option<u64>), String> {
    let list = text(a, "nodes")?.ok_or("Give nodes (keys, comma-separated)")?;
    let model = rig_schematic::build_with_drivers(&e.scene, &e.eval.driver_catalog());
    let mut keys: Vec<String> = vec![];
    for k in list.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        let known = match parse_key(k) {
            Some(id) => group(&e.scene, id).is_some(),
            None => model.nodes.iter().any(|n| n.key == k),
        };
        if !known {
            return Err(format!("No node {k} on the rig level"));
        }
        if !keys.iter().any(|x| x == k) {
            keys.push(k.to_owned());
        }
    }
    if keys.len() < 2 {
        return Err("Select two or more nodes to group".into());
    }
    let parent = parent_of(&e.scene, &keys[0]);
    if keys.iter().any(|k| parent_of(&e.scene, k) != parent) {
        return Err("The nodes to group must sit in the same group".into());
    }
    Ok((keys, parent))
}

/// `operandi.graph.group`, `ungroup`, `groupRename`, `groupOpen`.
pub fn run(e: &mut Editor, name: &str, a: &Args) -> Result<Option<crate::Command>, String> {
    match name {
        "operandi.graph.group" => make(e, a)?,
        "operandi.graph.ungroup" => {
            let id = group_arg(e, a)?;
            e.anim_step("Ungroup", |e| {
                let rig = &mut e.scene.animation.rig;
                let i = rig
                    .graph_groups
                    .iter()
                    .position(|g| g.id == id)
                    .expect("checked");
                let g = rig.graph_groups.remove(i);
                for c in rig.graph_groups.iter_mut().filter(|c| c.parent == Some(id)) {
                    c.parent = g.parent;
                }
                if let Some(p) = g.parent {
                    group_mut(&mut e.scene, p).members.extend(g.members);
                }
                Ok(true)
            })?;
        }
        "operandi.graph.groupRename" => {
            let id = group_arg(e, a)?;
            let to = text(a, "name")?.unwrap_or_default().to_owned();
            name_ok(&to)?;
            e.anim_step("Rename Group", |e| {
                let g = group_mut(&mut e.scene, id);
                let changed = g.name != to;
                g.name = to;
                Ok(changed)
            })?;
        }
        "operandi.graph.groupOpen" => {
            let id = group_arg(e, a)?;
            let ws = id_arg(a, "workspace")?.ok_or("Give workspace (its id)")?;
            if !e.scene.animation.rig.workspaces.iter().any(|w| w.id == ws) {
                return Err(format!("No workspace {ws}"));
            }
            let closed = group(&e.scene, id).expect("checked").closed.contains(&ws);
            let open = match text(a, "open")?.unwrap_or("toggle") {
                "true" | "1" => true,
                "false" | "0" => false,
                "toggle" => closed,
                s => return Err(format!("open is true, false or toggle, not {s}")),
            };
            let label = if open { "Open Group" } else { "Close Group" };
            e.anim_step(label, |e| {
                let g = group_mut(&mut e.scene, id);
                let before = g.closed.len();
                g.closed.retain(|w| *w != ws);
                if !open {
                    g.closed.push(ws);
                }
                Ok(g.closed.len() != before)
            })?;
        }
        "operandi.graph.groupMove" => move_nodes(e, a)?,
        _ => return super::graph_group_ports::run(e, name, a),
    }
    Ok(None)
}

/// `operandi.graph.groupMove nodes:{…} group:<id>|level` (NG-218): the
/// nodes and groups go into the group, or to the top of the level. The
/// wires never change (NG-57) and the ports follow them (NG-59b): kept
/// ports drop the ends that left, and a group left with nothing in it is
/// removed.
fn move_nodes(e: &mut Editor, a: &Args) -> Result<(), String> {
    let list = text(a, "nodes")?.ok_or("Give nodes (keys, comma-separated)")?;
    let target = match text(a, "group")? {
        None | Some("") | Some("level") | Some("0") => None,
        Some(_) => Some(group_arg(e, a)?),
    };
    let model = rig_schematic::build_with_drivers(&e.scene, &e.eval.driver_catalog());
    let mut keys: Vec<String> = vec![];
    for k in list.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        match parse_key(k) {
            Some(id) if group(&e.scene, id).is_none() => return Err(format!("No group {id}")),
            Some(id) => {
                if target.is_some_and(|t| t == id || inside(&e.scene, &group_key(t), id)) {
                    return Err("A group can't go inside itself".into());
                }
            }
            None if !model.nodes.iter().any(|n| n.key == k) => {
                return Err(format!("No node {k} on the rig level"));
            }
            None => {}
        }
        keys.push(k.to_owned());
    }
    if keys.is_empty() {
        return Err("Give nodes to move".into());
    }
    e.anim_step("Move to Group", |e| {
        let before = e.scene.animation.rig.graph_groups.clone();
        let rig = &mut e.scene.animation.rig;
        for k in &keys {
            match parse_key(k) {
                Some(id) => {
                    if let Some(g) = rig.graph_groups.iter_mut().find(|g| g.id == id) {
                        g.parent = target;
                    }
                }
                None => {
                    for g in &mut rig.graph_groups {
                        g.members.retain(|m| m != k);
                    }
                    if let Some(g) = rig.graph_groups.iter_mut().find(|g| Some(g.id) == target) {
                        g.members.push(k.clone());
                    }
                }
            }
        }
        tidy(&mut e.scene, target);
        Ok(e.scene.animation.rig.graph_groups != before)
    })
    .map(|_| ())
}

/// After members moved: kept ports forget the ends no longer inside, and
/// groups left empty (no node, no group) are removed, never `keep`.
fn tidy(scene: &mut Scene, keep: Option<u64>) {
    loop {
        let empty = groups(scene).iter().find(|g| {
            Some(g.id) != keep
                && g.members.is_empty()
                && !groups(scene).iter().any(|c| c.parent == Some(g.id))
        });
        let Some(id) = empty.map(|g| g.id) else {
            break;
        };
        scene.animation.rig.graph_groups.retain(|g| g.id != id);
    }
    let ids: Vec<u64> = groups(scene).iter().map(|g| g.id).collect();
    for id in ids {
        let (keep_feed, keep_source): (Vec<Vec<bool>>, Vec<bool>) = {
            let g = group(scene, id).expect("listed");
            let within = |end: &str| inside(scene, end_node(end), id);
            (
                g.ports
                    .iter()
                    .map(|p| p.feeds.iter().map(|f| within(f)).collect())
                    .collect(),
                g.ports
                    .iter()
                    .map(|p| p.source.as_deref().is_none_or(|s| within(s) != p.input))
                    .collect(),
            )
        };
        let g = group_mut(scene, id);
        for (k, p) in g.ports.iter_mut().enumerate() {
            let mut i = 0;
            p.feeds.retain(|_| {
                i += 1;
                keep_feed[k][i - 1]
            });
            if !keep_source[k] {
                p.source = None;
            }
        }
    }
}

/// `operandi.graph.group`: a new group round `nodes`, where they were
/// (NG-215). Its ports follow from the wires (NG-59).
fn make(e: &mut Editor, a: &Args) -> Result<(), String> {
    let (keys, parent) = nodes_arg(e, a)?;
    let label = match text(a, "name")?.filter(|s| !s.is_empty()) {
        Some(n) => n.to_owned(),
        None => default_name(&e.scene),
    };
    name_ok(&label)?;
    e.anim_step("Group", |e| {
        if e.scene.next_id >= u64::MAX - 1 {
            return Err("Scene item/identity budget exhausted".into());
        }
        let id = e.scene.next_id;
        e.scene.next_id += 1;
        let rig = &mut e.scene.animation.rig;
        let mut members = vec![];
        for k in keys {
            match parse_key(&k) {
                Some(child) => {
                    if let Some(c) = rig.graph_groups.iter_mut().find(|g| g.id == child) {
                        c.parent = Some(id);
                    }
                }
                None => members.push(k),
            }
        }
        if let Some(p) = parent
            && let Some(g) = rig.graph_groups.iter_mut().find(|g| g.id == p)
        {
            g.members.retain(|m| !members.contains(m));
        }
        rig.graph_groups.push(GraphGroup {
            id,
            name: label,
            parent,
            members,
            ..GraphGroup::default()
        });
        Ok(true)
    })
    .map(|_| ())
}

/// `operandi.graph.groups`: the level's groups and their ports as JSON.
pub fn answer(e: &Editor, name: &str, _: &Args) -> Option<Result<String, String>> {
    if name != "operandi.graph.groups" {
        return None;
    }
    let model = rig_schematic::build_with_drivers(&e.scene, &e.eval.driver_catalog());
    let list: Vec<Value> = groups(&e.scene)
        .iter()
        .map(|g| {
            let p = ports(&e.scene, &model, g.id);
            json!({
                "key": group_key(g.id),
                "name": g.name,
                "parent": g.parent.map(group_key),
                "members": g.members,
                "closed": g.closed,
                "inputs": p.inputs.iter().map(port_json).collect::<Vec<_>>(),
                "outputs": p.outputs.iter().map(port_json).collect::<Vec<_>>(),
            })
        })
        .collect();
    Some(serde_json::to_string(&list).map_err(|e| e.to_string()))
}

fn port_json(p: &PortView) -> Value {
    json!({
        "key": p.key,
        "name": p.label,
        "renamed": p.name.is_some(),
        "source": p.source,
        "feeds": p.feeds,
        "targets": p.targets,
        "used": p.used,
    })
}
