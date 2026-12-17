//! Wiring through group ports on the rig Schematic (node graph plan 1.3,
//! #1385; NG-54, NG-55, NG-217).
//!
//! Two nodes can always be wired, in any groups: the rig wire is made
//! and every group edge it crosses shows a port for it (Sylvain,
//! 2026-12-16). A group port's ends must see each other (NG-55): a member
//! and its group's ports from inside, a group's ports and its siblings
//! from outside; anything else is refused with the reason. A drop on a group port becomes the rig
//! wires it stands for: an outside output on an input port feeds every
//! member that port feeds; a member's output on an output port feeds
//! every outside input that port feeds. A drop on a frame's empty slot
//! ("+ input", "+ output") makes a new port (NG-217). Each is one undo
//! step.

use super::schematic_select::folded;
use super::schematic_ui::connect_line;
use crate::node_canvas::geometry::Hits;
use crate::node_canvas::model::{PortRef, Side};
use crate::*;
use operandi_core::Scene;
use operandi_core::rig_schematic::Schematic;
use operandi_core::rigging::graph_groups::{self, PortView, Ports};

/// The empty slot's port key on each edge (NG-217).
pub(super) const SLOT: &str = "+";

/// A group's slot port name on its input or output edge.
pub(super) fn slot_name(input: bool) -> String {
    format!("{}{SLOT}", if input { "in:" } else { "out:" })
}

/// A click on a group's IN or OUT (NG-127e; Sylvain, 2026-12-16): a new
/// port on that side with nothing wired to it, shown as `none` until it
/// is.
pub(super) fn slot_click(hits: &Hits) -> Option<String> {
    let port = hits.port.as_ref()?;
    let group = graph_groups::parse_key(&port.node.0)?;
    let input = [true, false]
        .into_iter()
        .find(|&input| port.port == slot_name(input))?;
    let side = if input { "input" } else { "output" };
    Some(format!(
        "operandi.graph.groupPortAdd group:{group} side:{side}"
    ))
}

/// What one end of a dropped wire is.
enum End {
    /// A rig node's port: `node|channel`.
    Node(String),
    /// A port of group `g` seen from inside (`inner`) or outside.
    Port { g: u64, port: PortView, inner: bool },
    /// Group `g`'s empty slot, inward (`input`) or outward.
    Slot { g: u64, input: bool, inner: bool },
}

impl End {
    /// The group (or the top, `None`) whose inside this end is part of.
    fn scope(&self, scene: &Scene) -> Option<u64> {
        match self {
            End::Node(end) => graph_groups::parent_of(scene, graph_groups::end_node(end)),
            End::Port { g, inner, .. } | End::Slot { g, inner, .. } => {
                if *inner {
                    Some(*g)
                } else {
                    graph_groups::parent_of(scene, &graph_groups::group_key(*g))
                }
            }
        }
    }
}

/// Reads a canvas end. Group ports are named `in:<key>` / `out:<key>`;
/// a frame's inner half has the side opposite to the port's outside one.
fn end(ports: &std::collections::BTreeMap<u64, Ports>, at: &PortRef, closed: bool) -> Option<End> {
    let Some(g) = graph_groups::parse_key(&at.node.0) else {
        return Some(End::Node(format!("{}|{}", at.node.0, at.port)));
    };
    let (input, key) = if let Some(k) = at.port.strip_prefix("in:") {
        (true, k)
    } else {
        (false, at.port.strip_prefix("out:")?)
    };
    let outer_side = if input { Side::Input } else { Side::Output };
    let inner = !closed && at.side != outer_side;
    if key == SLOT {
        return Some(End::Slot { g, input, inner });
    }
    let port = ports.get(&g)?.by_key(key)?.clone();
    Some(End::Port { g, port, inner })
}

/// A node's or group's name, for the reason a wire is refused.
fn name_of(scene: &Scene, model: &Schematic, key: &str) -> String {
    match graph_groups::parse_key(key) {
        Some(g) => graph_groups::group(scene, g).map_or(key.to_owned(), |g| g.name.clone()),
        None => model
            .nodes
            .iter()
            .find(|n| n.key == key)
            .map_or(key.to_owned(), |n| n.label.clone()),
    }
}

/// The node or group an end stands for on the canvas.
fn end_key(e: &End) -> String {
    match e {
        End::Node(end) => graph_groups::end_node(end).to_owned(),
        End::Port { g, .. } | End::Slot { g, .. } => graph_groups::group_key(*g),
    }
}

/// NG-55's reason, naming the end that sits deeper.
fn scope_reason(scene: &Scene, model: &Schematic, a: &End, b: &End) -> String {
    let (sa, sb) = (a.scope(scene), b.scope(scene));
    let deeper_b = sb.is_some_and(|g| {
        sa.is_none_or(|s| graph_groups::inside(scene, &graph_groups::group_key(g), s))
    });
    let (end, group) = if deeper_b { (b, sb) } else { (a, sa) };
    let group = group.map_or("the level".to_owned(), |g| {
        name_of(scene, model, &graph_groups::group_key(g))
    });
    format!(
        "Wire through the group's ports: {} is inside {group}",
        name_of(scene, model, &end_key(end))
    )
}

/// The lines a wire dropped from output end `out` to input end `inp`
/// stands for, or the reason it's refused. `None`: two plain nodes that
/// see each other; the ordinary drop handles it.
pub(super) fn drop_lines(
    scene: &Scene,
    model: &Schematic,
    (out, inp): (&PortRef, &PortRef),
    closed: &dyn Fn(u64) -> bool,
) -> Option<std::result::Result<Vec<String>, String>> {
    let ng_port = |r: &PortRef| operandi_core::rigging::graph_ports::parse_key(&r.node.0).is_some();
    if graph_groups::groups(scene).is_empty() || ng_port(out) || ng_port(inp) {
        return None;
    }
    let ports: std::collections::BTreeMap<u64, Ports> = graph_groups::groups(scene)
        .iter()
        .map(|g| (g.id, graph_groups::ports(scene, model, g.id)))
        .collect();
    let is_closed = |r: &PortRef| graph_groups::parse_key(&r.node.0).is_some_and(closed);
    let a = end(&ports, out, is_closed(out))?;
    let b = end(&ports, inp, is_closed(inp))?;
    if a.scope(scene) != b.scope(scene) {
        // Two nodes in different groups: the rig wire between them is
        // made as it is, and every group edge it crosses shows a port
        // for it (Sylvain, 2026-12-16, replacing NG-55's refusal).
        if let (End::Node(_), End::Node(_)) = (&a, &b) {
            return None;
        }
        return Some(Err(scope_reason(scene, model, &a, &b)));
    }
    if let (End::Node(_), End::Node(_)) = (&a, &b) {
        return None;
    }
    Some(lines(model, &a, &b).map(|l| folded("Wire", l)))
}

/// The rig line wiring output `source` into input `target` (node|port).
fn connect(model: &Schematic, source: &str, target: &str) -> std::result::Result<String, String> {
    let (f, fp) = source.split_once('|').ok_or("bad source")?;
    let (t, tp) = target.split_once('|').ok_or("bad target")?;
    connect_line(model, f, fp, t, tp)
}

/// The rig lines removing every wire from `source` into `targets`.
pub(super) fn unwire(model: &Schematic, source: &str, targets: &[String]) -> Vec<String> {
    model
        .wires
        .iter()
        .filter(|w| format!("{}|{}", w.from, w.from_port) == source)
        .filter(|w| targets.contains(&format!("{}|{}", w.to, w.to_port)))
        .map(|w| {
            let port = if w.from.starts_with("piece:") {
                "out".to_owned()
            } else {
                w.to_port.clone()
            };
            format!("operandi.rig.unwire piece:{} port:{{{port}}}", w.piece)
        })
        .collect()
}

/// The outside inputs output port `port` of group `g` feeds.
pub(super) fn fed_outside(
    scene: &Scene,
    model: &Schematic,
    g: u64,
    port: &PortView,
) -> Vec<String> {
    let Some(source) = &port.source else {
        return vec![];
    };
    model
        .wires
        .iter()
        .filter(|w| &format!("{}|{}", w.from, w.from_port) == source)
        .filter(|w| !graph_groups::inside(scene, &w.to, g))
        .map(|w| format!("{}|{}", w.to, w.to_port))
        .collect()
}

/// A wire from `from` let go on group `g`'s input bank (`input`) or
/// output bank (NG-127e; Sylvain, 2026-12-16): a new port, wired to it.
/// From outside, an output makes an input port and an input makes an
/// output port; from a member, the other way round.
pub(super) fn bank_drop(
    scene: &Scene,
    model: &Schematic,
    (from, g, input): (&PortRef, u64, bool),
    closed: &dyn Fn(u64) -> bool,
) -> std::result::Result<Vec<String>, String> {
    let ports: std::collections::BTreeMap<u64, Ports> = graph_groups::groups(scene)
        .iter()
        .map(|g| (g.id, graph_groups::ports(scene, model, g.id)))
        .collect();
    let shut = graph_groups::parse_key(&from.node.0).is_some_and(closed);
    let a = end(&ports, from, shut).ok_or("Those two ports can't be wired")?;
    let inner = a.scope(scene) == Some(g);
    let slot = End::Slot {
        g,
        input,
        inner: false,
    };
    if !inner && a.scope(scene) != slot.scope(scene) {
        return Err(scope_reason(scene, model, &a, &slot));
    }
    let output = from.side == Side::Output;
    // An outside output or a member input goes in by an input port.
    let want = output != inner;
    if want != input {
        let bank = if want { "input" } else { "output" };
        return Err(format!("Let go on the group's {bank} bank"));
    }
    let slot = End::Slot { g, input, inner };
    let l = if output {
        lines(model, &a, &slot)
    } else {
        lines(model, &slot, &a)
    };
    l.map(|l| folded("Wire", l))
}

/// A kept port's `groupPortSet` (a worked-out one is named by its source).
pub(super) fn set_line(g: u64, port: &PortView, args: &str) -> String {
    format!(
        "operandi.graph.groupPortSet group:{g} port:{{{}}} {args}",
        port.key
    )
}

/// The rig output an output end carries, if anything feeds it yet.
fn source_of(a: &End) -> std::result::Result<String, String> {
    match a {
        End::Node(s) => Ok(s.clone()),
        End::Port { port, inner, .. } if port.input == *inner => port
            .source
            .clone()
            .ok_or_else(|| "Nothing feeds this port yet".to_owned()),
        _ => Err("Those two ports can't be wired".into()),
    }
}

fn lines(model: &Schematic, a: &End, b: &End) -> std::result::Result<Vec<String>, String> {
    let mut out = vec![];
    // A new input port from a member's input (the wire is drawn from the
    // input, so the slot is the output end), NG-217.
    if let (
        End::Slot {
            g,
            input: true,
            inner: true,
        },
        End::Node(target),
    ) = (a, b)
    {
        out.push(format!(
            "operandi.graph.groupPortAdd group:{g} side:input feeds:{{{target}}}"
        ));
        return Ok(out);
    }
    // An input port with nothing wired to it feeds one more member with
    // its own value (NG-56).
    if let (
        End::Port {
            g,
            port,
            inner: true,
        },
        End::Node(target),
    ) = (a, b)
        && port.input
        && port.source.is_none()
    {
        let mut feeds = port.feeds.clone();
        feeds.push(target.clone());
        out.push(set_line(
            *g,
            port,
            &format!("feeds:{{{}}}", feeds.join(",")),
        ));
        return Ok(out);
    }
    // An outside input onto a closed group's OUT, or an open group's
    // output bank: an output port that will feed it, with nothing inside
    // feeding it yet (Sylvain, 2026-12-16).
    if let (
        End::Slot {
            g,
            input: false,
            inner: false,
        },
        End::Node(target),
    ) = (a, b)
    {
        out.push(format!(
            "operandi.graph.groupPortAdd group:{g} side:output targets:{{{target}}}"
        ));
        return Ok(out);
    }
    // An output port nothing inside feeds yet takes one more outside
    // input.
    if let (
        End::Port {
            g,
            port,
            inner: false,
        },
        End::Node(target),
    ) = (a, b)
        && !port.input
        && port.source.is_none()
    {
        let mut targets = port.targets.clone();
        targets.push(target.clone());
        out.push(set_line(
            *g,
            port,
            &format!("targets:{{{}}}", targets.join(",")),
        ));
        return Ok(out);
    }
    let source = source_of(a)?;
    match b {
        End::Node(target) => out.push(connect(model, &source, target)?),
        // Into an input port from outside: its source becomes `source`,
        // for every member it feeds.
        End::Port {
            g,
            port,
            inner: false,
        } if port.input => {
            if let Some(old) = &port.source {
                out.extend(unwire(model, old, &port.feeds));
            }
            for f in &port.feeds {
                out.push(connect(model, &source, f)?);
            }
            if port.kept.is_some() || port.feeds.is_empty() {
                out.push(set_line(*g, port, &format!("source:{{{source}}}")));
            }
        }
        // Into an output port from inside: it now carries `source` to
        // every outside input it fed.
        End::Port {
            g,
            port,
            inner: true,
        } if !port.input => {
            let targets = &port.targets;
            if let Some(old) = &port.source {
                out.extend(unwire(model, old, targets));
            }
            for t in targets {
                out.push(connect(model, &source, t)?);
            }
            if port.kept.is_some() || targets.is_empty() {
                out.push(set_line(*g, port, &format!("source:{{{source}}}")));
            }
        }
        // A new output port from a member's output, or a new input port
        // from outside onto a closed group (NG-217).
        End::Slot {
            g,
            input: false,
            inner: true,
        } => {
            out.push(format!(
                "operandi.graph.groupPortAdd group:{g} side:output source:{{{source}}}"
            ));
        }
        End::Slot {
            g,
            input: true,
            inner: false,
        } => {
            out.push(format!(
                "operandi.graph.groupPortAdd group:{g} side:input source:{{{source}}}"
            ));
        }
        _ => return Err("Those two ports can't be wired".into()),
    }
    Ok(out)
}

impl Operandi {
    /// A wire from `from` let go on group `g`'s input or output bank
    /// (`bank_drop`).
    pub(super) fn schematic_bank_drop(
        &self,
        page: operandi_core::schematic_pages::PageId,
        view: &operandi_core::schematic_pages::PageView,
        (from, g, input): (&PortRef, u64, bool),
    ) -> std::result::Result<Vec<String>, String> {
        let scene = &self.editor.scene;
        let closed = |g: u64| match page {
            operandi_core::schematic_pages::PageId::Saved(ws) => {
                graph_groups::group(scene, g).is_some_and(|g| g.closed.contains(&ws))
            }
            _ => false,
        };
        bank_drop(scene, &view.schematic, (from, g, input), &closed)
    }

    /// A wire dropped between `out` and `inp` on `page`, when groups are
    /// involved (`drop_lines`).
    pub(super) fn schematic_group_wire(
        &self,
        page: operandi_core::schematic_pages::PageId,
        view: &operandi_core::schematic_pages::PageView,
        out: &PortRef,
        inp: &PortRef,
    ) -> Option<std::result::Result<Vec<String>, String>> {
        let scene = &self.editor.scene;
        let closed = |g: u64| match page {
            operandi_core::schematic_pages::PageId::Saved(ws) => {
                graph_groups::group(scene, g).is_some_and(|g| g.closed.contains(&ws))
            }
            _ => false,
        };
        drop_lines(scene, &view.schematic, (out, inp), &closed)
    }
}
