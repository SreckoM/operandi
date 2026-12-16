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
//! Provisional: own values on group inputs (NG-56), ports the user made
//! with no wire (NG-217), port names, and refusing wires that break scope
//! (NG-55) come next.

use crate::Editor;
use crate::Scene;
use crate::rig_schematic;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;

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

/// A group's ports (NG-54, NG-59): the sources whose wires cross its
/// edge, as `node|channel`, inward (inputs) and outward (outputs).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ports {
    pub inputs: BTreeSet<String>,
    pub outputs: BTreeSet<String>,
}

/// Group `id`'s ports, from the rig's wires.
pub fn ports(scene: &Scene, model: &rig_schematic::Schematic, id: u64) -> Ports {
    let mut out = Ports::default();
    for w in &model.wires {
        let (from, to) = (inside(scene, &w.from, id), inside(scene, &w.to, id));
        let source = format!("{}|{}", w.from, w.from_port);
        match (from, to) {
            (false, true) => {
                out.inputs.insert(source);
            }
            (true, false) => {
                out.outputs.insert(source);
            }
            _ => {}
        }
    }
    out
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

fn group_arg(e: &Editor, a: &Args) -> Result<u64, String> {
    let id = id_arg(a, "group")?.ok_or("Give group (its id or group:<id>)")?;
    if group(&e.scene, id).is_some() {
        Ok(id)
    } else {
        Err(format!("No group {id}"))
    }
}

fn group_mut(scene: &mut Scene, id: u64) -> &mut GraphGroup {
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

fn name_ok(name: &str) -> Result<(), String> {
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
        _ => return Err(format!("Unknown command {name}")),
    }
    Ok(None)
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
            closed: vec![],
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
                "inputs": p.inputs,
                "outputs": p.outputs,
            })
        })
        .collect();
    Some(serde_json::to_string(&list).map_err(|e| e.to_string()))
}
