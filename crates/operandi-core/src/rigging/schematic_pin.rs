//! Pinned nodes (NG-212e): `operandi.graph.pin` marks nodes on a page so
//! Arrange never moves them, and [`hold`] keeps them in place after
//! Arrange has laid the rest out.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Map, Value};

use crate::Editor;
use crate::rigging::graph_groups;
use crate::rigging::schematic_layout::Metrics;
use crate::rigging::schematic_pages::{self, PageId, Placement};

type Args = Map<String, Value>;
/// Nodes' top-left corners, by key.
type Places = BTreeMap<String, [f32; 2]>;

/// `operandi.graph.pin`: pins, unpins or toggles the named nodes on a
/// page, one undo step. Toggle pins them all unless they all are pinned.
pub fn run(e: &mut Editor, _: &str, a: &Args) -> Result<Option<crate::Command>, String> {
    let ws = schematic_pages::workspace_arg(e, a)?;
    let keys = schematic_pages::node_keys(e, a)?
        .filter(|k| !k.is_empty())
        .ok_or("Give nodes (node keys, comma-separated: item:3,piece:7)")?;
    let view = schematic_pages::page(&e.scene, PageId::Saved(ws), &Metrics::default());
    if let Some(k) = keys.iter().find(|k| !view.positions.contains_key(*k)) {
        return Err(format!("{k} isn't on workspace {ws}"));
    }
    let w = e
        .scene
        .animation
        .rig
        .workspaces
        .iter()
        .find(|w| w.id == ws)
        .expect("checked");
    let pinned = |k: &String| w.nodes.iter().any(|n| &n.key == k && n.pin);
    let on = match a.get("on").and_then(Value::as_str).unwrap_or("toggle") {
        "true" => true,
        "false" => false,
        "toggle" => !keys.iter().all(pinned),
        other => return Err(format!("on is true, false or toggle, not \"{other}\"")),
    };
    let label = if on { "Pin" } else { "Unpin" };
    e.anim_step(label, |e| {
        let w = schematic_pages::workspace_mut(&mut e.scene, ws);
        let mut changed = false;
        for k in &keys {
            match w.nodes.iter_mut().find(|n| &n.key == k) {
                Some(n) if n.pin == on => {}
                Some(n) => {
                    n.pin = on;
                    changed = true;
                }
                // A node laid out but never saved gets its place now, so
                // the pin holds it there.
                None => {
                    let [x, y] = view.positions[k];
                    w.nodes.push(Placement {
                        key: k.clone(),
                        x,
                        y,
                        pin: on,
                        ..Default::default()
                    });
                    changed = true;
                }
            }
        }
        Ok(changed)
    })?;
    Ok(None)
}

/// What [`hold`] needs to know about the page.
pub struct Hold<'a> {
    pub scene: &'a crate::Scene,
    /// The pinned nodes Arrange was given, where they are now.
    pub pins: &'a Places,
    /// A node's `[width, height]` on the page.
    pub size: &'a dyn Fn(&str) -> [f32; 2],
    /// The flow runs down the page.
    pub vertical: bool,
    /// The smallest gap between two nodes (NG-212f).
    pub gap: f32,
}

/// Keeps the pins where they are after Arrange (NG-212e): shifts the
/// result so it lines up with the pins on average, moves each group with
/// a pinned member so that member is back on its pin, puts every pin back,
/// then slides the other nodes across the flow past any pin in their way.
pub fn hold(h: &Hold, arranged: &mut [(String, [f32; 2])]) {
    let laid: Places = arranged.iter().cloned().collect();
    let Some(d) = mean_offset(h.pins, &laid) else {
        return;
    };
    let shift = |p: &mut [f32; 2], d: [f32; 2]| *p = [p[0] + d[0], p[1] + d[1]];
    for (_, p) in arranged.iter_mut() {
        shift(p, d);
    }
    // A group with a pinned member goes where that member's pin puts it.
    let block = |k: &str| graph_groups::ancestors(h.scene, k).last().copied();
    let mut by_group: BTreeMap<u64, Places> = BTreeMap::new();
    for (k, p) in arranged.iter() {
        if let Some(g) = block(k) {
            by_group.entry(g).or_default().insert(k.clone(), *p);
        }
    }
    let mut held_groups = BTreeSet::new();
    for (g, places) in &by_group {
        if let Some(d) = mean_offset(h.pins, places) {
            held_groups.insert(*g);
            for (k, p) in arranged.iter_mut() {
                if block(k) == Some(*g) {
                    shift(p, d);
                }
            }
        }
    }
    for (k, p) in arranged.iter_mut() {
        if let Some(pin) = h.pins.get(k) {
            *p = *pin;
        }
    }
    let fixed =
        |k: &str| h.pins.contains_key(k) || block(k).is_some_and(|g| held_groups.contains(&g));
    slide_past(h, arranged, &fixed);
}

/// The mean of `pins - laid` over the pins `laid` has; `None` without one.
fn mean_offset(pins: &Places, laid: &Places) -> Option<[f32; 2]> {
    let mut sum = [0f32; 2];
    let mut n = 0.;
    for (k, pin) in pins {
        if let Some(p) = laid.get(k) {
            sum = [sum[0] + pin[0] - p[0], sum[1] + pin[1] - p[1]];
            n += 1.;
        }
    }
    (n > 0.).then(|| [sum[0] / n, sum[1] / n])
}

/// How far apart two columns may sit along the flow and still count as
/// one, in page units.
const SAME_COLUMN: f32 = 0.5;

/// Moves every node `fixed` says may move across the flow, keeping its
/// column's order, past the fixed nodes it would overlap.
fn slide_past(h: &Hold, arranged: &mut [(String, [f32; 2])], fixed: &dyn Fn(&str) -> bool) {
    // Along the flow (a), across it (c).
    let (a, c) = if h.vertical { (1, 0) } else { (0, 1) };
    let rect = |k: &str, p: [f32; 2]| {
        let s = (h.size)(k);
        (p, [p[0] + s[0], p[1] + s[1]])
    };
    let obstacles: Vec<([f32; 2], [f32; 2])> = arranged
        .iter()
        .filter(|(k, _)| fixed(k))
        .map(|(k, p)| rect(k, *p))
        .collect();
    let mut free: Vec<usize> = (0..arranged.len())
        .filter(|&i| !fixed(&arranged[i].0))
        .collect();
    free.sort_by(|&i, &j| {
        let (p, q) = (arranged[i].1, arranged[j].1);
        p[a].total_cmp(&q[a]).then(p[c].total_cmp(&q[c]))
    });
    // The furthest edge used so far in each column, across the flow.
    let mut reached: Vec<(f32, f32)> = vec![];
    for i in free {
        let (key, p) = arranged[i].clone();
        let size = (h.size)(&key);
        let mut at = p[c];
        if let Some((_, end)) = reached
            .iter()
            .find(|(col, _)| (col - p[a]).abs() < SAME_COLUMN)
        {
            at = at.max(end + h.gap);
        }
        // Past every pin in the way, again until nothing is.
        loop {
            let hit = obstacles.iter().find(|(lo, hi)| {
                p[a] < hi[a] + h.gap
                    && p[a] + size[a] + h.gap > lo[a]
                    && at < hi[c] + h.gap
                    && at + size[c] + h.gap > lo[c]
            });
            match hit {
                Some((_, hi)) => at = hi[c] + h.gap,
                None => break,
            }
        }
        arranged[i].1[c] = at;
        let end = at + size[c];
        match reached
            .iter_mut()
            .find(|(col, _)| (*col - p[a]).abs() < SAME_COLUMN)
        {
            Some(r) => r.1 = end,
            None => reached.push((p[a], end)),
        }
    }
}

/// How many pairs of wires on `view` cross, each drawn straight between
/// its nodes' middles (NG-212b: the status bar's before and after). Wires
/// that share a node don't count.
pub fn crossings(view: &schematic_pages::PageView, size: &dyn Fn(&str) -> [f32; 2]) -> usize {
    let middle = |k: &str| {
        let p = view.positions.get(k)?;
        let s = size(k);
        Some([p[0] + s[0] / 2., p[1] + s[1] / 2.])
    };
    let lines: Vec<(&str, &str, [f32; 2], [f32; 2])> = view
        .schematic
        .wires
        .iter()
        .filter_map(|w| {
            Some((
                w.from.as_str(),
                w.to.as_str(),
                middle(&w.from)?,
                middle(&w.to)?,
            ))
        })
        .collect();
    let mut n = 0;
    for (i, a) in lines.iter().enumerate() {
        for b in &lines[i + 1..] {
            let shared = [a.0, a.1].iter().any(|k| *k == b.0 || *k == b.1);
            if !shared && cross(a.2, a.3, b.2, b.3) {
                n += 1;
            }
        }
    }
    n
}

/// Whether segments `p1-p2` and `q1-q2` cross at a point inside both.
fn cross(p1: [f32; 2], p2: [f32; 2], q1: [f32; 2], q2: [f32; 2]) -> bool {
    let side = |a: [f32; 2], b: [f32; 2], c: [f32; 2]| {
        (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
    };
    let (d1, d2) = (side(q1, q2, p1), side(q1, q2, p2));
    let (d3, d4) = (side(p1, p2, q1), side(p1, p2, q2));
    d1 * d2 < 0. && d3 * d4 < 0.
}
