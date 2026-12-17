//! Group ports wired on one side only, on the rig Schematic (NG-127e;
//! Sylvain, 2026-12-16).
//!
//! A port can hold an outside end, inside ends, or both; the rig has a
//! wire only when both are there. The wires to a one-sided port are drawn
//! from its record, and cutting a stretch beside a port takes away only
//! that side: the port stays, with the other side, until the user
//! removes it.

use super::schematic_canvas::RigModel;
use super::schematic_group_wire::{set_line, unwire};
use crate::node_canvas::model::{BoxId, PortRef, Side, Wire};
use crate::*;
use operandi_core::rig_schematic::Schematic;
use operandi_core::rigging::graph_groups::{self, PortView, Ports};
use std::collections::BTreeSet;

/// One shown group, for drawing its ports' one-sided wires.
pub(super) struct ShownGroup<'a> {
    pub id: u64,
    pub closed: bool,
    pub ports: &'a Ports,
}

/// A group port's end on the canvas: its key and whether it's an input,
/// from `in:<key>` / `out:<key>`.
fn port_end(at: &PortRef) -> Option<(u64, bool, &str)> {
    let g = graph_groups::parse_key(&at.node.0)?;
    if let Some(k) = at.port.strip_prefix("in:") {
        return Some((g, true, k));
    }
    Some((g, false, at.port.strip_prefix("out:")?))
}

/// `a,b,c` without `drop`.
fn without(list: &[String], drop: &str) -> String {
    list.iter()
        .filter(|e| *e != drop)
        .cloned()
        .collect::<Vec<_>>()
        .join(",")
}

/// What cutting the stretch `from` → `to` of the rig wire `source` →
/// `target` runs, when either end is a group port: the port keeps the
/// side across from the cut, and the rig wires the cut side carried go.
/// Empty when neither end is a group port.
pub(super) fn cut_plan(
    model: &Schematic,
    ports: &dyn Fn(u64) -> Option<Ports>,
    (from, to): (&PortRef, &PortRef),
    (source, target): (&str, &str),
) -> Vec<String> {
    let mut sets = vec![];
    let mut gone = vec![];
    for (end, arriving) in [(to, true), (from, false)] {
        let Some((g, input, key)) = port_end(end) else {
            continue;
        };
        let Some(p) = ports(g).and_then(|p| p.by_key(key).cloned()) else {
            continue;
        };
        // Its outside half: an input's Input side, an output's Output.
        let outer = (end.side == Side::Input) == input;
        match (input, arriving, outer) {
            // Into an input port from outside: it keeps its members.
            (true, true, true) => {
                sets.push(set_line(
                    g,
                    &p,
                    &format!("source:{{}} feeds:{{{}}}", p.feeds.join(",")),
                ));
                gone.extend(unwire(model, source, &p.feeds));
            }
            // Out of an input port to a member: it keeps its source.
            (true, false, false) => {
                let rest = without(&p.feeds, target);
                sets.push(set_line(
                    g,
                    &p,
                    &format!("source:{{{source}}} feeds:{{{rest}}}"),
                ));
                gone.extend(unwire(model, source, &[target.to_owned()]));
            }
            // Out of an output port, outside: it keeps its member.
            (false, false, true) => {
                let rest = without(&p.targets, target);
                sets.push(set_line(
                    g,
                    &p,
                    &format!("source:{{{source}}} targets:{{{rest}}}"),
                ));
                gone.extend(unwire(model, source, &[target.to_owned()]));
            }
            // Into an output port from a member: it keeps its outside
            // inputs.
            (false, true, false) => {
                sets.push(set_line(
                    g,
                    &p,
                    &format!("source:{{}} targets:{{{}}}", p.targets.join(",")),
                ));
                gone.extend(unwire(model, source, &p.targets));
            }
            _ => {}
        }
    }
    if sets.is_empty() {
        return vec![];
    }
    sets.extend(gone);
    sets
}

/// Cut lines without repeats; a port is changed by the first line that
/// names it (two cuts beside one port would otherwise name a worked-out
/// port after the first made it kept).
pub(super) fn tidy(lines: Vec<String>) -> Vec<String> {
    let mut seen = BTreeSet::new();
    let mut ports = BTreeSet::new();
    let mut out = vec![];
    for l in lines {
        if l.starts_with("operandi.graph.groupPortSet") {
            let who: String = l.split(' ').take(3).collect::<Vec<_>>().join(" ");
            if !ports.insert(who) {
                continue;
            }
        }
        if seen.insert(l.clone()) {
            out.push(l);
        }
    }
    out
}

/// A node's port, when its node is drawn.
fn node_end(built: &RigModel, end: &str, side: Side) -> Option<PortRef> {
    let (node, channel) = end.split_once('|')?;
    let id = BoxId::new(node);
    let i = built.model.index_of(&id)?;
    (!built.model.boxes[i].hidden).then(|| PortRef::new(node, channel, side))
}

/// One wire drawn from a port's record, with the line cutting it runs.
fn record_wire(
    built: &mut RigModel,
    (from, to): (Option<PortRef>, Option<PortRef>),
    colour: Color32,
    cut: String,
) {
    let (Some(from), Some(to)) = (from, to) else {
        return;
    };
    let wire = Wire {
        id: String::new(),
        from,
        to,
        colour,
        selected: false,
        ignores_pointer: false,
    };
    built.push_cut(wire, None, vec![cut]);
}

/// The wires of one-sided ports, drawn from their records: an input's
/// member inputs while nothing outside feeds it, its outside source while
/// it feeds no member; an output's member source while it feeds nothing
/// outside, its outside inputs while no member feeds it. A closed group
/// shows only the outside ones.
pub(super) fn port_wires(built: &mut RigModel, groups: &[ShownGroup], colour: Color32) {
    for sg in groups {
        let key = graph_groups::group_key(sg.id);
        let half = |p: &PortView, side: Side| {
            let name = format!("{}{}", if p.input { "in:" } else { "out:" }, p.key);
            Some(PortRef::new(key.clone(), name, side))
        };
        for p in &sg.ports.inputs {
            match &p.source {
                None if !sg.closed => {
                    for f in &p.feeds {
                        let cut =
                            set_line(sg.id, p, &format!("feeds:{{{}}}", without(&p.feeds, f)));
                        let ends = (half(p, Side::Output), node_end(built, f, Side::Input));
                        record_wire(built, ends, colour, cut);
                    }
                }
                Some(src) if p.feeds.is_empty() => {
                    let ends = (node_end(built, src, Side::Output), half(p, Side::Input));
                    record_wire(built, ends, colour, set_line(sg.id, p, "source:{}"));
                }
                _ => {}
            }
        }
        for p in &sg.ports.outputs {
            match &p.source {
                None => {
                    for t in &p.targets {
                        let cut =
                            set_line(sg.id, p, &format!("targets:{{{}}}", without(&p.targets, t)));
                        let ends = (half(p, Side::Output), node_end(built, t, Side::Input));
                        record_wire(built, ends, colour, cut);
                    }
                }
                Some(src) if p.targets.is_empty() && !sg.closed => {
                    let ends = (node_end(built, src, Side::Output), half(p, Side::Input));
                    record_wire(built, ends, colour, set_line(sg.id, p, "source:{}"));
                }
                _ => {}
            }
        }
    }
}
