//! Arrange with groups (NG-212c, NG-212d): each group is laid out inside
//! first, its inputs upstream and outputs downstream, then placed as one
//! block the size of its frame. Nested groups do the same, innermost
//! first. Members never leave their group.
//!
//! A frame's room round its members is worked out here, with the sizes
//! the Schematic draws it with, so a block is exactly as big as the
//! frame that will be drawn round it.

use crate::Scene;
use crate::rig_schematic::{Node, Schematic, Wire};
use crate::rigging::graph_groups::{self, PortView};
use crate::schematic_layout::{self, Metrics};
use std::collections::{BTreeMap, BTreeSet};

/// A frame's title band, in page units.
pub const HEADER_H: f32 = 22.;
/// The room round the members on the sides without ports, in page units.
pub const MARGIN: f32 = 14.;
/// The room between a bank and the members (Sylvain, 2026-12-16): twice
/// a wire's least reach out of a port (the Schematic's wire spread, 40),
/// so a wire from a bank to a member beside it bends once instead of
/// folding into a Z.
pub const BANK_ROOM: f32 = 80.;
/// A port bank's room (NG-127e): beside the name, on each side, for its
/// dot; an average character's width; in a downward flow the bank's
/// height and the gap between two names. In page units.
pub const BANK_PAD: f32 = 14.;
pub const CHAR_W: f32 = 6.5;
pub const BANK_ROW: f32 = 34.;
pub const BANK_GAP: f32 = 12.;
/// The step between two ports along a side bank, in page units.
pub const PORT_STEP: f32 = 20.;
/// A bank's least depth, so a frame with no ports on a side still has
/// one to drop a wire on (Sylvain, 2026-12-16), in page units.
pub const BANK_MIN: f32 = 20.;

/// The room an open frame takes round its members' box, in page units,
/// laid along the flow: `left` and `right` upstream and downstream,
/// `top` and `bottom` across it (on the page when the flow runs down,
/// `left` is the room above the members).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Room {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
    /// The frame's least size across the flow, for the busier bank's
    /// ports.
    pub min_h: f32,
}

fn widest(set: &[PortView]) -> f32 {
    set.iter()
        .map(|q| q.label.chars().count() as f32 * CHAR_W)
        .fold(0., f32::max)
}

/// A bank's depth (NG-127e): the longest name with a dot on each side.
pub fn bank_depth(set: &[PortView], vertical: bool) -> f32 {
    match (set.is_empty(), vertical) {
        (true, _) => BANK_MIN,
        (false, false) => widest(set) + 2. * BANK_PAD,
        (false, true) => BANK_ROW,
    }
}

/// The step between two ports along a bank.
pub fn bank_step(p: &graph_groups::Ports, vertical: bool) -> f32 {
    if vertical {
        widest(&p.inputs).max(widest(&p.outputs)) + BANK_GAP
    } else {
        PORT_STEP
    }
}

/// The room between a bank and the members: a wire's bend when it has
/// ports, else the plain margin.
pub fn bank_room(set: &[PortView]) -> f32 {
    if set.is_empty() { MARGIN } else { BANK_ROOM }
}

/// Group `id`'s open frame room along the flow (NG-127e): left to right,
/// or top to bottom when `vertical` (the title band then sits upstream).
pub fn room(scene: &Scene, model: &Schematic, id: u64, vertical: bool) -> Room {
    let p = graph_groups::ports(scene, model, id);
    let need = p.inputs.len().max(p.outputs.len()) as f32 * bank_step(&p, vertical);
    let (din, dout) = (
        bank_depth(&p.inputs, vertical) + bank_room(&p.inputs),
        bank_depth(&p.outputs, vertical) + bank_room(&p.outputs),
    );
    if vertical {
        Room {
            left: HEADER_H + din,
            top: MARGIN,
            right: dout,
            bottom: MARGIN,
            min_h: need,
        }
    } else {
        Room {
            left: din,
            top: HEADER_H + MARGIN,
            right: dout,
            bottom: MARGIN,
            min_h: HEADER_H + need + 2. * MARGIN,
        }
    }
}

/// What Arrange works from.
struct Ctx<'a> {
    scene: &'a Scene,
    model: &'a Schematic,
    m: &'a Metrics,
    /// Every node on the page being arranged.
    keys: &'a BTreeSet<String>,
    /// How the page draws its nodes.
    shape: Shape,
}

/// How the page being arranged draws its nodes (NG-212a: Arrange follows
/// their real sizes).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Shape {
    /// The flow runs down the page: laid out along it, then turned.
    pub vertical: bool,
    /// Nodes are drawn compact (NG-75).
    pub compact: bool,
    /// The smallest gap between two nodes (NG-212f), in page units;
    /// `None` is [`SAFE_ZONE`].
    pub safe: Option<f32>,
}

/// The safe zone's default, in page units (NG-212f, Sylvain 2026-12-13).
pub const SAFE_ZONE: f32 = 24.;
/// The extra room between columns, past twice the safe zone, for the
/// wires' curves, in page units (NG-212f).
const CURVE_ROOM: f32 = 8.;

impl Ctx<'_> {
    /// Node `key`'s size along the flow and across it.
    fn node_size(&self, key: &str) -> [f32; 2] {
        let node = self.model.nodes.iter().find(|n| n.key == key);
        let size = match node {
            Some(n) if self.shape.compact => schematic_layout::compact_size(n, self.shape.vertical),
            Some(n) => [self.m.node_w, self.m.height(n)],
            None => [self.m.node_w, self.m.head_h + self.m.row_h + 6.],
        };
        if self.shape.vertical {
            [size[1], size[0]]
        } else {
            size
        }
    }
}

/// A laid-out inside: each node's place from the box's top-left, and the
/// box's size.
struct Inside {
    places: BTreeMap<String, [f32; 2]>,
    size: [f32; 2],
}

/// The page's nodes inside group `id`, at any depth.
fn members_of<'a>(c: &'a Ctx<'a>, id: u64) -> impl Iterator<Item = &'a String> + 'a {
    c.keys
        .iter()
        .filter(move |k| graph_groups::inside(c.scene, k, id))
}

/// Whether every node of group `id` on the page is in `chosen`, and it
/// has at least one.
fn whole(c: &Ctx, id: u64, chosen: &BTreeSet<String>) -> bool {
    let mut any = false;
    for k in members_of(c, id) {
        if !chosen.contains(k) {
            return false;
        }
        any = true;
    }
    any
}

/// Where `key` is arranged: its outermost group that is wholly chosen
/// (`group:<id>`, placed as one block), or itself; and the group that
/// thing sits in.
fn unit_of(c: &Ctx, key: &str, chosen: &BTreeSet<String>) -> (String, Option<u64>) {
    let chain = graph_groups::ancestors(c.scene, key);
    match chain.iter().rev().find(|g| whole(c, **g, chosen)) {
        Some(g) => (
            graph_groups::group_key(*g),
            graph_groups::group(c.scene, *g).and_then(|x| x.parent),
        ),
        None => (key.to_owned(), chain.first().copied()),
    }
}

/// The thing `node` belongs to among `units` (itself, or a group round
/// it), if any.
fn unit_for<'u>(c: &Ctx, node: &str, units: &'u BTreeSet<String>) -> Option<&'u String> {
    if let Some(u) = units.get(node) {
        return Some(u);
    }
    graph_groups::ancestors(c.scene, node)
        .into_iter()
        .find_map(|g| units.get(&graph_groups::group_key(g)))
}

/// A stand-in node: a group's block, or the inside's way in or out.
fn stand_in(key: String) -> Node {
    Node {
        key,
        label: String::new(),
        id: 0,
        piece: false,
        kind: None,
        detail: None,
        inputs: vec![],
        outputs: vec![],
        broken: false,
        column: 1,
    }
}

/// The inside's way in and out (NG-212c): stand-ins wired to the members
/// fed from outside and to those feeding outside, so inputs land
/// upstream and outputs downstream. Dropped once laid out.
const WAY_IN: &str = "#in";
const WAY_OUT: &str = "#out";

/// `units` (nodes and group blocks, all in one group or at the top) laid
/// out by data flow; with `edges`, the inside of group `edges` connects
/// through its way in and out.
fn lay_out(c: &Ctx, units: &BTreeSet<String>, edges: bool) -> Inside {
    let mut s = Schematic::default();
    let mut sizes: BTreeMap<String, [f32; 2]> = BTreeMap::new();
    let mut insides: BTreeMap<String, (Inside, Room)> = BTreeMap::new();
    for u in units {
        match graph_groups::parse_key(u) {
            Some(id) => {
                let inner: BTreeSet<String> = direct_units(c, id);
                let inside = lay_out(c, &inner, true);
                let r = room(c.scene, c.model, id, c.shape.vertical);
                let h = (inside.size[1] + r.top + r.bottom).max(r.min_h);
                sizes.insert(u.clone(), [inside.size[0] + r.left + r.right, h]);
                s.nodes.push(stand_in(u.clone()));
                insides.insert(u.clone(), (inside, r));
            }
            None => {
                match c.model.nodes.iter().find(|n| &n.key == u) {
                    Some(n) => s.nodes.push(n.clone()),
                    None => s.nodes.push(stand_in(u.clone())),
                }
                // Its real size, turned along the flow; its wires leave
                // its middle.
                if c.shape.vertical || c.shape.compact {
                    sizes.insert(u.clone(), c.node_size(u));
                }
            }
        }
    }
    let way = |key: &str, s: &mut Schematic, sizes: &mut BTreeMap<String, [f32; 2]>| {
        s.nodes.push(stand_in(key.to_owned()));
        sizes.insert(key.to_owned(), [1., 1.]);
    };
    if edges {
        way(WAY_IN, &mut s, &mut sizes);
        way(WAY_OUT, &mut s, &mut sizes);
    }
    for w in &c.model.wires {
        let (a, b) = (unit_for(c, &w.from, units), unit_for(c, &w.to, units));
        let (from, to) = match (a, b) {
            (Some(a), Some(b)) if a != b => (a.clone(), b.clone()),
            (Some(a), None) if edges => (a.clone(), WAY_OUT.to_owned()),
            (None, Some(b)) if edges => (WAY_IN.to_owned(), b.clone()),
            _ => continue,
        };
        s.wires.push(Wire {
            from,
            to,
            ..w.clone()
        });
    }
    let l = schematic_layout::layout_sized(&s, c.m, &sizes);
    let mut places = BTreeMap::new();
    for (k, p) in l.positions {
        if k == WAY_IN || k == WAY_OUT {
            continue;
        }
        match insides.remove(&k) {
            Some((inside, r)) => {
                for (m, q) in inside.places {
                    places.insert(m, [p[0] + r.left + q[0], p[1] + r.top + q[1]]);
                }
                places.insert(k, p);
            }
            None => {
                places.insert(k, p);
            }
        }
    }
    let size = normalise(c, &mut places, &sizes);
    places.retain(|k, _| graph_groups::parse_key(k).is_none());
    Inside { places, size }
}

/// Moves `places` so their box starts at the origin; returns its size.
fn normalise(
    c: &Ctx,
    places: &mut BTreeMap<String, [f32; 2]>,
    sizes: &BTreeMap<String, [f32; 2]>,
) -> [f32; 2] {
    let size_of = |k: &str| sizes.get(k).copied().unwrap_or_else(|| c.node_size(k));
    let mut lo = [f32::MAX; 2];
    let mut hi = [f32::MIN; 2];
    for (k, p) in places.iter() {
        let s = size_of(k);
        for i in 0..2 {
            lo[i] = lo[i].min(p[i]);
            hi[i] = hi[i].max(p[i] + s[i]);
        }
    }
    if lo[0] == f32::MAX {
        return [0., 0.];
    }
    for p in places.values_mut() {
        *p = [p[0] - lo[0], p[1] - lo[1]];
    }
    [hi[0] - lo[0], hi[1] - lo[1]]
}

/// What sits directly in group `id` on the page: its own nodes and the
/// groups inside it that have nodes there.
fn direct_units(c: &Ctx, id: u64) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for k in members_of(c, id) {
        let chain = graph_groups::ancestors(c.scene, k);
        let at = chain.iter().position(|g| *g == id).unwrap_or(0);
        match at.checked_sub(1).map(|i| chain[i]) {
            Some(child) => out.insert(graph_groups::group_key(child)),
            None => out.insert(k.clone()),
        };
    }
    out
}

/// One lot laid out together: the group it sits in (none: the top of the
/// level) and what it holds.
pub struct Lot {
    pub group: Option<u64>,
    /// Each node's place, the lot's box starting at the origin.
    pub places: BTreeMap<String, [f32; 2]>,
}

/// `chosen` laid out with their groups as blocks (NG-212c). Groups whose
/// nodes on the page are all chosen go as blocks; chosen members of a
/// group that isn't are laid out inside it, as their own lot (NG-212d).
/// `page` is every node on the page, drawn as `shape` says.
pub fn lots(
    (scene, model): (&Scene, &Schematic),
    page: &BTreeSet<String>,
    chosen: &BTreeSet<String>,
    m: &Metrics,
    shape: Shape,
) -> Vec<Lot> {
    // Packed as close as the safe zone allows (NG-212f): columns two
    // safe zones and a little curve room apart, nodes one safe zone apart,
    // no gap wider than two.
    let safe = shape.safe.unwrap_or(SAFE_ZONE);
    let m = &Metrics {
        gap_x: 2. * safe + CURVE_ROOM,
        gap_y: safe,
        max_gap: Some(2. * safe),
        ..*m
    };
    let c = Ctx {
        scene,
        model,
        m,
        keys: page,
        shape,
    };
    let mut by_group: BTreeMap<Option<u64>, BTreeSet<String>> = BTreeMap::new();
    for k in chosen {
        let (unit, group) = unit_of(&c, k, chosen);
        by_group.entry(group).or_default().insert(unit);
    }
    by_group
        .into_iter()
        .map(|(group, units)| {
            let mut places = lay_out(&c, &units, group.is_some()).places;
            if shape.vertical {
                for p in places.values_mut() {
                    *p = [p[1], p[0]];
                }
            }
            Lot { group, places }
        })
        .collect()
}
