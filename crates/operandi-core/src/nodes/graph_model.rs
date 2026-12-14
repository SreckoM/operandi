//! The node graph model shared by every domain (docs/design/node-graph,
//! page 02; issue #1383, plan item 1.1).
//!
//! A [`Graph`] is a **view of backing data, never a copy** (NG-01): a domain
//! (the rig, a material, a Mesh Stack, a tool preset) builds one from its
//! own data whenever the graph is drawn or queried, and changes its data
//! only through its own commands (NG-02). This module holds the shapes the
//! domains fill in and the rules every domain shares: keys (NG-13, NG-14a),
//! node roles (NG-12), port maps with a direction per channel (NG-15..17d),
//! typed ports (NG-20, NG-21), and the checks that refuse a mapping or a
//! wire with a reason the user can read (NG-17b, NG-14a, NG-22, NG-31,
//! NG-32, NG-34). A refusal changes nothing.
//!
//! Plain data with no UI and no scene access: composed ports and component
//! wires (NG-27..29c), groups (NG-53..58a) and nodegraph ports (NG-64..69)
//! build on it in later items of the plan.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::fmt;

pub use super::graph_keys::{KeyError, NodeKey, TargetRef, channels_overlap};
pub use super::graph_types::PortType;

/// Which way a port faces (NG-17, NG-20).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Direction {
    /// Wires drive it; a driven channel takes its value from the graph.
    Input,
    /// Its value feeds other nodes.
    Output,
}

impl Direction {
    /// The word used in messages and queries.
    pub fn word(self) -> &'static str {
        match self {
            Direction::Input => "input",
            Direction::Output => "output",
        }
    }
}

/// What a node owns (NG-12).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum NodeRole {
    /// Owns its target: adding it creates the target, deleting it deletes
    /// the target (a rig piece, a stack step, a free node).
    Stored,
    /// Points at a target that exists on its own (an item, a layer).
    /// Deleting it removes only the node, its mapping and its wires.
    Reference,
    /// Belongs to the level itself and can't be added or deleted (a
    /// material's Output, a stack's Base Mesh and Result).
    Locked,
}

/// What a port is bound to in its node's port map (NG-15).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Binding {
    /// One channel of the target (`pos.X`), or a composed group of
    /// channels shown as one port (`pos`, NG-17d).
    Channel(String),
    /// Something that isn't a channel (a step's mesh, a shader output); the
    /// domain says what it carries and how it's stored.
    Domain(String),
}

/// One entry of a node's port map (NG-15, NG-20).
#[derive(Clone, Debug, PartialEq)]
pub struct Port {
    /// Stable name, unique among the node's inputs (or outputs); used in
    /// commands and saved data.
    pub name: String,
    /// Shown on the canvas; may differ from the name.
    pub label: String,
    /// Input or output.
    pub direction: Direction,
    /// Exactly one type, never "any" (NG-21).
    pub ty: PortType,
    /// What the port is bound to.
    pub binding: Binding,
    /// Set by the node kind (a Math node's `a`, `b`, `out`) rather than
    /// chosen by the user (NG-17).
    pub fixed: bool,
}

impl Port {
    /// A channel port the user mapped (NG-16, NG-17). Its name and binding
    /// are the channel's name; its label and type come from the channel.
    pub fn mapped_channel(
        channel: impl Into<String>,
        label: impl Into<String>,
        ty: PortType,
        direction: Direction,
    ) -> Self {
        let channel = channel.into();
        Port {
            name: channel.clone(),
            label: label.into(),
            direction,
            ty,
            binding: Binding::Channel(channel),
            fixed: false,
        }
    }

    /// The channel this port is bound to, if it's a channel port.
    pub fn channel(&self) -> Option<&str> {
        match &self.binding {
            Binding::Channel(c) => Some(c),
            Binding::Domain(_) => None,
        }
    }
}

/// A node (NG-10).
#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    /// Stable key, unique within the level (NG-13, NG-14a).
    pub key: NodeKey,
    /// The node kind's name, from the domain (NG-11).
    pub kind: String,
    /// Stored, reference or locked (NG-12).
    pub role: NodeRole,
    /// The header text; by default the target's name.
    pub label: String,
    /// An optional one-line detail (a formula, an operation, a problem).
    pub detail: Option<String>,
    /// The port map, in order (NG-15).
    pub ports: Vec<Port>,
    /// Its kind is unknown, its target is gone, or it sits in a loop
    /// (NG-11, NG-12, NG-32). Kept and shown, never dropped.
    pub broken: bool,
}

impl Node {
    /// The node's target (NG-14).
    pub fn target(&self) -> &TargetRef {
        &self.key.target
    }

    /// A port by direction and name.
    pub fn port(&self, direction: Direction, name: &str) -> Option<&Port> {
        self.ports
            .iter()
            .find(|p| p.direction == direction && p.name == name)
    }

    /// The channel port overlapping `channel` (the same channel, or its
    /// composed group or a component of it), if any (NG-17b, NG-17d).
    pub fn port_on_channel(&self, channel: &str) -> Option<&Port> {
        self.ports
            .iter()
            .find(|p| p.channel().is_some_and(|c| channels_overlap(c, channel)))
    }
}

/// One end of a wire: a node and one of its ports (NG-30).
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PortRef {
    /// The node.
    pub node: NodeKey,
    /// The port's name.
    pub port: String,
}

impl PortRef {
    /// A port end from a node key and a port name.
    pub fn new(node: NodeKey, port: impl Into<String>) -> Self {
        PortRef {
            node,
            port: port.into(),
        }
    }
}

impl fmt::Display for PortRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}", self.node, self.port)
    }
}

/// A wire from an output to an input (NG-30). Its identity is its input
/// end: an input has at most one wire (NG-23).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Wire {
    /// The output end.
    pub from: PortRef,
    /// The input end.
    pub to: PortRef,
}

/// Why a mapping or a wire was refused (NG-34), in words the user can read.
/// A refusal changes nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refusal(pub String);

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Refusal {}

/// What an accepted connect does: the new wire and the one it replaces on
/// the same input, if any (NG-31), both in one undo step.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Connect {
    /// The wire to make.
    pub wire: Wire,
    /// The wire it replaces.
    pub replaces: Option<Wire>,
}

/// One level's graph, built by its domain from the backing data (NG-01).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Graph {
    /// The domain that provides the graph (NG-02): `rig`, `material`…
    pub domain: String,
    /// The level's own key within the domain.
    pub level: String,
    /// Its nodes.
    pub nodes: Vec<Node>,
    /// Its wires, read from the backing data (NG-33).
    pub wires: Vec<Wire>,
}

impl Graph {
    /// A node by key.
    pub fn node(&self, key: &NodeKey) -> Option<&Node> {
        self.nodes.iter().find(|n| &n.key == key)
    }

    /// The nodes standing for one target, in key order (NG-14a).
    pub fn nodes_of(&self, target: &TargetRef) -> Vec<&Node> {
        let mut nodes: Vec<&Node> = self.nodes.iter().filter(|n| n.target() == target).collect();
        nodes.sort_by_key(|n| n.key.instance);
        nodes
    }

    /// The header text: the label, plus the instance number when the
    /// target has more than one node on the level ("Camera 1 (2)", NG-14a).
    pub fn header(&self, key: &NodeKey) -> Option<String> {
        let node = self.node(key)?;
        Some(if self.nodes_of(node.target()).len() > 1 {
            format!("{} ({})", node.label, key.instance)
        } else {
            node.label.clone()
        })
    }

    /// The key for a new node of `target` (NG-14a). The first node takes
    /// the target's key; later ones take the next instance number above
    /// both the level's nodes and `highest_used`, the highest number the
    /// domain ever gave this target, so numbers are never reused (NG-13).
    pub fn new_node_key(&self, target: &TargetRef, highest_used: u32) -> NodeKey {
        let on_level = self.nodes_of(target);
        if on_level.is_empty() {
            return NodeKey::first(target.clone());
        }
        let top = on_level
            .iter()
            .map(|n| n.key.instance)
            .chain([highest_used])
            .max()
            .unwrap_or(1);
        NodeKey::instance(target.clone(), top + 1)
    }

    /// Checks mapping `channel` on a node as a new port facing `direction`
    /// (NG-17..17d, NG-14a). Refused when the node already maps it (or its
    /// group, or one of its components), in either direction (NG-17b), and
    /// when it would be an input while another node of the same target
    /// already drives it (NG-14a). A channel can be an output on any number
    /// of nodes.
    pub fn check_map(
        &self,
        key: &NodeKey,
        channel: &str,
        direction: Direction,
    ) -> Result<(), Refusal> {
        let node = self.node(key).ok_or_else(|| no_node(key))?;
        if let Some(port) = node.port_on_channel(channel) {
            return Err(Refusal(if port.direction == direction {
                format!("{} is already mapped here", port.name)
            } else {
                format!(
                    "{} is already an {} here: reading it back would make a loop",
                    port.name,
                    port.direction.word()
                )
            }));
        }
        if direction == Direction::Input {
            self.check_single_driver(node, channel)?;
        }
        Ok(())
    }

    fn check_single_driver(&self, node: &Node, channel: &str) -> Result<(), Refusal> {
        let other = self.nodes_of(node.target()).into_iter().find_map(|n| {
            (n.key != node.key)
                .then(|| n.port_on_channel(channel))
                .flatten()
                .filter(|p| p.direction == Direction::Input)
                .map(|p| (n, p))
        });
        match other {
            Some((n, p)) => Err(Refusal(format!(
                "{} · {} is already an input on {}",
                node.label,
                p.name,
                self.header(&n.key).unwrap_or_else(|| n.label.clone())
            ))),
            None => Ok(()),
        }
    }

    /// The wires that unmapping a port would remove with it, in the same
    /// undo step (NG-17c). Empty means the port is unused and can go alone.
    pub fn wires_on(&self, port: &PortRef) -> Vec<&Wire> {
        self.wires
            .iter()
            .filter(|w| &w.from == port || &w.to == port)
            .collect()
    }

    /// Checks a wire from an output to an input (NG-22, NG-23, NG-30..32,
    /// NG-34). Accepted, it says which wire on the input it replaces.
    pub fn check_connect(&self, from: &PortRef, to: &PortRef) -> Result<Connect, Refusal> {
        let out_node = self.node(&from.node).ok_or_else(|| no_node(&from.node))?;
        let in_node = self.node(&to.node).ok_or_else(|| no_node(&to.node))?;
        let out = out_node
            .port(Direction::Output, &from.port)
            .ok_or_else(|| no_port(out_node, Direction::Output, &from.port))?;
        let input = in_node
            .port(Direction::Input, &to.port)
            .ok_or_else(|| no_port(in_node, Direction::Input, &to.port))?;
        if !out.ty.connects_to(&input.ty) {
            return Err(Refusal(format!(
                "Those types don't fit: {} gives {}, {} takes {}",
                out.name, out.ty, input.name, input.ty
            )));
        }
        let replaces = self.wires.iter().find(|w| &w.to == to).cloned();
        if let Some(path) = self.path(&to.node, &from.node, replaces.as_ref()) {
            return Err(Refusal(format!(
                "That would make {} depend on itself ({})",
                out_node.label,
                self.loop_names(&path)
            )));
        }
        Ok(Connect {
            wire: Wire {
                from: from.clone(),
                to: to.clone(),
            },
            replaces,
        })
    }

    /// A chain of wires from `start` to `goal` (each node feeding the
    /// next), ignoring `skip`; `start` alone when they're the same node.
    fn path(&self, start: &NodeKey, goal: &NodeKey, skip: Option<&Wire>) -> Option<Vec<NodeKey>> {
        let feeds = self.feeds(skip);
        let mut came_from: HashMap<&NodeKey, &NodeKey> = HashMap::new();
        let mut seen: HashSet<&NodeKey> = HashSet::from([start]);
        let mut queue = std::collections::VecDeque::from([start]);
        while let Some(at) = queue.pop_front() {
            if at == goal {
                let mut chain = vec![at.clone()];
                let mut step = at;
                while let Some(prev) = came_from.get(step) {
                    chain.push((*prev).clone());
                    step = prev;
                }
                chain.reverse();
                return Some(chain);
            }
            for next in feeds.get(at).into_iter().flatten() {
                if seen.insert(next) {
                    came_from.insert(next, at);
                    queue.push_back(next);
                }
            }
        }
        None
    }

    /// Which nodes each node feeds, by its outputs' wires.
    fn feeds(&self, skip: Option<&Wire>) -> HashMap<&NodeKey, BTreeSet<&NodeKey>> {
        let mut feeds: HashMap<&NodeKey, BTreeSet<&NodeKey>> = HashMap::new();
        for w in self.wires.iter().filter(|w| Some(*w) != skip) {
            feeds.entry(&w.from.node).or_default().insert(&w.to.node);
        }
        feeds
    }

    fn loop_names(&self, path: &[NodeKey]) -> String {
        let mut names: Vec<String> = path
            .iter()
            .map(|k| self.header(k).unwrap_or_else(|| k.to_string()))
            .collect();
        if let Some(first) = names.first().cloned() {
            names.push(first);
        }
        names.join(" → ")
    }

    /// The nodes that sit in a loop (NG-32). A connect never makes one, but
    /// a file can bring one in: those nodes are shown broken and evaluate as
    /// disabled. Sorted by key.
    pub fn nodes_in_loops(&self) -> Vec<NodeKey> {
        let feeds = self.feeds(None);
        let mut looped: Vec<NodeKey> = self
            .nodes
            .iter()
            .filter(|n| {
                feeds
                    .get(&n.key)
                    .into_iter()
                    .flatten()
                    .any(|next| self.path(next, &n.key, None).is_some())
            })
            .map(|n| n.key.clone())
            .collect();
        looped.sort();
        looped
    }
}

fn no_node(key: &NodeKey) -> Refusal {
    Refusal(format!("There's no node {key} on this level"))
}

fn no_port(node: &Node, direction: Direction, name: &str) -> Refusal {
    Refusal(format!(
        "{} has no {} named {name}",
        node.label,
        direction.word()
    ))
}

#[cfg(test)]
#[path = "graph_model_tests.rs"]
mod tests;
