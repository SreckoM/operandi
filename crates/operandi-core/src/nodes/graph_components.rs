//! Composed ports and component wires (docs/design/node-graph, page 02,
//! NG-27..29c; issue #1384, plan item 1.2).
//!
//! A composed port (a vector, a colour, a matrix) can be wired whole or one
//! component at a time (`pos.x`, `world.translation.y`). An input is driven
//! either whole or per component, never both (NG-29a): the connect check
//! in `graph_model.rs` replaces the other kind in the same undo step.
//! Whether a port is *shown* composed or decomposed is layout (NG-28), so
//! it isn't stored here; [`Graph::default_display`] gives the starting
//! choice (NG-29c).

use super::graph_model::{
    Direction, Graph, Node, Port, PortRef, PortType, Refusal, no_node, no_port,
};

/// How a composed port is shown on the canvas (NG-28). A per-node,
/// per-port layout choice: it never changes a result or a wire.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PortDisplay {
    /// One connection point for the whole value.
    Composed,
    /// One connection point per component.
    Decomposed,
}

/// How an input is driven right now (NG-29a, NG-29b).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Drive {
    /// No wire: it uses its own value (NG-24).
    Free,
    /// One wire drives the whole port.
    Whole,
    /// Wires drive some components, listed in canonical form and sorted;
    /// the others keep their own values.
    Parts(Vec<String>),
}

/// A wire end checked against the graph: its node, its port, the type at
/// that end (the component's type for a component end), and the end itself
/// with its component path in canonical form.
pub(super) struct ResolvedEnd<'g> {
    pub node: &'g Node,
    pub ty: PortType,
    pub end: PortRef,
}

impl PortRef {
    /// The end without its node, for messages: `pos` or `pos.x`.
    pub(super) fn port_text(&self) -> String {
        match &self.component {
            Some(c) => format!("{}.{c}", self.port),
            None => self.port.clone(),
        }
    }
}

impl Graph {
    /// Finds a wire end's node, port and type (NG-27, NG-29). Refused when
    /// the node or port is missing or the port has no such component.
    pub(super) fn resolve_end(
        &self,
        end: &PortRef,
        direction: Direction,
    ) -> Result<ResolvedEnd<'_>, Refusal> {
        let node = self.node(&end.node).ok_or_else(|| no_node(&end.node))?;
        let port = node
            .port(direction, &end.port)
            .ok_or_else(|| no_port(node, direction, &end.port))?;
        let Some(path) = &end.component else {
            return Ok(ResolvedEnd {
                node,
                ty: port.ty.clone(),
                end: end.clone(),
            });
        };
        let (ty, canonical) = component_of(port, path).ok_or_else(|| no_component(port, path))?;
        Ok(ResolvedEnd {
            node,
            ty,
            end: PortRef::part(end.node.clone(), end.port.clone(), canonical),
        })
    }

    /// How an input port is driven: free, whole, or part by part (NG-29a).
    /// The canvas draws part-by-part wires gathered on a composed port with
    /// a mark (NG-29b).
    pub fn input_drive(&self, input: &PortRef) -> Drive {
        let whole = input.whole();
        let mut parts: Vec<String> = Vec::new();
        for w in self.wires.iter().filter(|w| w.to.whole() == whole) {
            match &w.to.component {
                None => return Drive::Whole,
                Some(c) => parts.push(c.clone()),
            }
        }
        if parts.is_empty() {
            return Drive::Free;
        }
        parts.sort();
        parts.dedup();
        Drive::Parts(parts)
    }

    /// The display a port starts with (NG-29c, *provisional*): decomposed
    /// when one of its components already has a wire, composed otherwise.
    /// Ports that aren't composed are always shown composed.
    pub fn default_display(&self, port: &PortRef, direction: Direction) -> PortDisplay {
        let composed = self
            .node(&port.node)
            .and_then(|n| n.port(direction, &port.port))
            .is_some_and(|p| !p.ty.components().is_empty());
        let whole = port.whole();
        let wired_part = self.wires.iter().any(|w| {
            let end = match direction {
                Direction::Input => &w.to,
                Direction::Output => &w.from,
            };
            end.component.is_some() && end.whole() == whole
        });
        if composed && wired_part {
            PortDisplay::Decomposed
        } else {
            PortDisplay::Composed
        }
    }
}

/// A component's type and canonical path on a port.
fn component_of(port: &Port, path: &str) -> Option<(PortType, String)> {
    Some((port.ty.component(path)?, port.ty.canonical_component(path)?))
}

fn no_component(port: &Port, path: &str) -> Refusal {
    let names: Vec<&str> = port.ty.components().iter().map(|(n, _)| *n).collect();
    Refusal(if names.is_empty() {
        format!("{} is a {} and has no parts to wire", port.name, port.ty)
    } else {
        format!(
            "{} has no part named {path} (its parts are {})",
            port.name,
            names.join(", ")
        )
    })
}

#[cfg(test)]
#[path = "graph_components_tests.rs"]
mod tests;
