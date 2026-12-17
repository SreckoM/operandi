//! Where each port's dot sits on screen (node graph spec NG-75..NG-79).
//!
//! An expanded box keeps one dot per port on its fixed side, at its row.
//! A compact box draws a port where it has wires, one dot per edge
//! its wires use, on the edge facing the node at the other end (free
//! sides, NG-77): inputs on the upstream edges (left or top), outputs on
//! the downstream ones (right or bottom), so the flow never reads
//! backwards. On each edge, dots are ordered by where their wires go, so
//! they don't cross (NG-78, 1). A declared port with no wire still shows, hollow, on its
//! default edge (Sylvain, 2026-12-15). The port fan (NG-78) of a hovered
//! compact box (and while a wire is dragged, of every box, for the ports
//! that can take it) labels the box's own dots, and shows its other ports
//! (the "+" affordances) as buttons under the box, or on its right when
//! the flow runs downward (Sylvain, 2026-12-15).
//!
//! Sides are chosen from the boxes' places in the model, not where a drag
//! shows them, so a dot never changes side during a drag (NG-79).
use super::model::{BoxId, CanvasBox, CanvasModel, Display, ModelIndex, PortRef, Side};
use eframe::egui::{Pos2, Rect, Vec2, pos2, vec2};
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// Which way data flows on a canvas (NG-44, NG-71).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Orientation {
    /// Left to right.
    #[default]
    Horizontal,
    /// Top to bottom.
    Vertical,
}

impl Orientation {
    /// Convert between layout (along, across) and canvas (x, y) axes.
    /// Swapping twice restores the original coordinates (NG-40a).
    pub(crate) fn orient_position(self, [a, b]: [f32; 2]) -> [f32; 2] {
        match self {
            Self::Horizontal => [a, b],
            Self::Vertical => [b, a],
        }
    }
}

/// The edge of a box a dot sits on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Edge {
    Left,
    Right,
    Top,
    Bottom,
}

impl Edge {
    /// The way out of the box through this edge: a wire leaves (or
    /// arrives) along it (NG-130).
    pub(crate) fn out(self) -> Vec2 {
        match self {
            Edge::Left => vec2(-1., 0.),
            Edge::Right => vec2(1., 0.),
            Edge::Top => vec2(0., -1.),
            Edge::Bottom => vec2(0., 1.),
        }
    }

    pub(crate) fn opposite(self) -> Edge {
        match self {
            Edge::Left => Edge::Right,
            Edge::Right => Edge::Left,
            Edge::Top => Edge::Bottom,
            Edge::Bottom => Edge::Top,
        }
    }

    /// The fixed side's edge on an expanded box, and a stub's on a
    /// compact one: inputs upstream, outputs downstream.
    pub(crate) fn default_for(side: Side, o: Orientation) -> Edge {
        match (side, o) {
            (Side::Input, Orientation::Horizontal) => Edge::Left,
            (Side::Input, Orientation::Vertical) => Edge::Top,
            (Side::Output, Orientation::Horizontal) => Edge::Right,
            (Side::Output, Orientation::Vertical) => Edge::Bottom,
        }
    }
}

/// Which boxes show their port fan this frame (NG-78).
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) enum Fan {
    #[default]
    None,
    /// The compact box the pointer is over or near.
    Box(BoxId),
    /// A wire is being drawn from this port: every other compact box
    /// shows the ports that can take it, and its own box shows the port.
    Accepting(PortRef),
}

/// One dot on screen.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Dot {
    pub port: PortRef,
    pub pos: Pos2,
    pub edge: Edge,
    /// A port fan dot: a label beside one of the box's own dots, or a
    /// button (`button`).
    pub fan: bool,
    /// A fan port the box has no dot for (a "+" affordance): drawn as a
    /// button under the box, or on its right in a downward flow.
    pub button: bool,
    /// Some wire or stub ends at the port (NG-111: filled, else hollow).
    pub wired: bool,
}

#[derive(Default)]
pub(super) struct DotLayout {
    dots: Vec<Dot>,
    by_port: HashMap<PortRef, PortDots>,
    own_by_box: HashMap<BoxId, Vec<usize>>,
}

struct PortDots {
    first: usize,
    own: [Option<usize>; 4],
}

impl PortDots {
    fn first_own(&self) -> Option<usize> {
        self.own.into_iter().flatten().min()
    }
}

impl DotLayout {
    fn push(&mut self, dot: Dot) {
        let i = self.dots.len();
        let port = self.by_port.entry(dot.port.clone()).or_insert(PortDots {
            first: i,
            own: [None; 4],
        });
        if !dot.fan {
            port.own[dot.edge as usize].get_or_insert(i);
            self.own_by_box
                .entry(dot.port.node.clone())
                .or_default()
                .push(i);
        }
        self.dots.push(dot);
    }

    pub(super) fn all(&self) -> &[Dot] {
        &self.dots
    }

    pub(super) fn own_for_box(&self, id: &BoxId) -> impl Iterator<Item = &Dot> + '_ {
        self.own_by_box
            .get(id)
            .into_iter()
            .flatten()
            .map(|&i| &self.dots[i])
    }

    fn first_own(&self, port: &PortRef) -> Option<&Dot> {
        self.by_port.get(port)?.first_own().map(|i| &self.dots[i])
    }

    pub(super) fn first_for_port(&self, port: &PortRef) -> Option<&Dot> {
        let port = self.by_port.get(port)?;
        Some(&self.dots[port.first_own().unwrap_or(port.first)])
    }

    pub(super) fn wire_end(&self, port: &PortRef, edge: Edge) -> Option<&Dot> {
        let port = self.by_port.get(port)?;
        port.own[edge as usize]
            .or_else(|| port.first_own())
            .map(|i| &self.dots[i])
    }
}

/// A fan button's centre: how far out from the box's bottom (or right)
/// edge, how far in from its corner, and the step between two buttons on
/// the same side, in page units (Sylvain's sketch, 2026-12-15).
const BUTTON_OUT: f32 = 13.;
const BUTTON_IN: f32 = 8.;
const BUTTON_STEP: f32 = 18.;
/// A button's radius in page units, to keep it inside an expanded box.
const BUTTON_RADIUS: f32 = 7.;
/// How far the pointer may leave a compact box and keep its fan up, in
/// page units (NG-78, provisional "about 56").
pub(crate) const FAN_REACH: f32 = 56.;
/// NG-79's margin of about 10° around the diagonal: the orientation's
/// side wins until the other way is past 55° (tan 55° ≈ 1.43).
const SIDE_MARGIN_TAN: f32 = 1.43;

/// The edge a port on `side` uses for a wire to a box centred at `to`
/// from its own box centred at `from` (NG-77, NG-79).
pub(crate) fn facing(side: Side, from: Pos2, to: Pos2, o: Orientation) -> Edge {
    let d = to - from;
    let across = match o {
        Orientation::Horizontal => d.y.abs() > d.x.abs() * SIDE_MARGIN_TAN,
        Orientation::Vertical => d.x.abs() <= d.y.abs() * SIDE_MARGIN_TAN,
    };
    match (side, across) {
        (Side::Input, false) => Edge::Left,
        (Side::Input, true) => Edge::Top,
        (Side::Output, false) => Edge::Right,
        (Side::Output, true) => Edge::Bottom,
    }
}

/// What the dot layout reads besides the model.
pub(super) struct DotInput<'a> {
    pub model: &'a CanvasModel,
    pub index: &'a ModelIndex<'a>,
    /// Each box on screen, index-aligned with `model.boxes`.
    pub rects: &'a [Rect],
    pub zoom: f32,
    pub orientation: Orientation,
    /// The boxes whose fan is up, with the ports each shows.
    pub fan: &'a BTreeMap<BoxId, Vec<PortRef>>,
}

/// Every dot of every shown box: the boxes' own dots first, then fan
/// dots, so a fan dot wins a hit over the dot it covers.
pub(super) fn layout(input: &DotInput) -> DotLayout {
    let mut dots = DotLayout::default();
    for (i, b) in input.model.boxes.iter().enumerate() {
        if b.hidden {
            continue;
        }
        let r = input.rects[i];
        match b.display {
            Display::Expanded => expanded_dots(input, b, r, &mut dots),
            Display::Compact => compact_dots(input, i, &mut dots),
            Display::Pin => pin_dots(input, b, r, &mut dots),
            Display::Frame => frame_dots(input, b, r, &mut dots),
        }
    }
    for (i, b) in input.model.boxes.iter().enumerate() {
        if let (false, Some(ports)) = (b.hidden, input.fan.get(&b.id)) {
            fan_dots(input, b, input.rects[i], ports, &mut dots);
        }
    }
    dots
}

fn expanded_dots(input: &DotInput, b: &CanvasBox, r: Rect, dots: &mut DotLayout) {
    let zoom = input.zoom;
    for port in &b.ports {
        let at = PortRef::new(b.id.0.clone(), port.name.clone(), port.side);
        let y = r.top() + port.y * zoom;
        // Its "+" buttons show under it while its fan is up, as on a
        // compact box (`fan_dots`; Sylvain, 2026-12-16).
        if port.button {
            continue;
        }
        let (x, edge) = match port.side {
            Side::Input => (r.left(), Edge::Left),
            Side::Output => (r.right(), Edge::Right),
        };
        dots.push(Dot {
            wired: input.index.wired(&at),
            port: at,
            pos: pos2(x, y),
            edge,
            fan: false,
            button: false,
        });
    }
}

/// A pin's dots: each centred on the edge the flow gives its side.
fn pin_dots(input: &DotInput, b: &CanvasBox, r: Rect, dots: &mut DotLayout) {
    for port in &b.ports {
        let at = PortRef::new(b.id.0.clone(), port.name.clone(), port.side);
        let edge = Edge::default_for(port.side, input.orientation);
        let pos = match edge {
            Edge::Left => r.left_center(),
            Edge::Right => r.right_center(),
            Edge::Top => r.center_top(),
            Edge::Bottom => r.center_bottom(),
        };
        dots.push(Dot {
            wired: input.index.wired(&at),
            port: at,
            pos,
            edge,
            fan: false,
            button: false,
        });
    }
}

/// The step between two ports along a group frame's edge when the box
/// sets no banks, in page units.
const FRAME_PORT_STEP: f32 = 20.;

/// A group frame's dots (NG-127, NG-127e): `in:` ports in the upstream
/// bank, `out:` ports in the downstream one, centred along it in the
/// order the box lists them. Each port has two dots: the outside half on
/// the frame's edge, the members' half on the bank's inner edge, facing
/// in, so their wires curve into the frame. The "+" buttons sit under
/// the frame: IN at its left corner, OUT at its right, whatever the flow
/// (Sylvain, 2026-12-16).
fn frame_dots(input: &DotInput, b: &CanvasBox, r: Rect, dots: &mut DotLayout) {
    let zoom = input.zoom;
    let banks = b.banks.unwrap_or_default();
    let step = if banks.step > 0. {
        banks.step
    } else {
        FRAME_PORT_STEP
    };
    // Each bank's port names, once each (a port has two halves).
    let mut names = [HashMap::new(), HashMap::new()];
    for port in b.ports.iter().filter(|p| !p.button) {
        let list = &mut names[usize::from(!port.name.starts_with("in:"))];
        let next = list.len();
        list.entry(port.name.as_str()).or_insert(next);
    }
    let body_top = r.top() + (b.header_h * zoom).min(r.height());
    for port in &b.ports {
        let at = PortRef::new(b.id.0.clone(), port.name.clone(), port.side);
        let upstream = port.name.starts_with("in:");
        if port.button {
            let inset = (BUTTON_IN + BUTTON_RADIUS) * zoom;
            let x = if upstream {
                r.left() + inset
            } else {
                r.right() - inset
            };
            dots.push(Dot {
                wired: false,
                port: at,
                pos: pos2(x, r.bottom() + BUTTON_OUT * zoom),
                edge: Edge::Bottom,
                fan: true,
                button: true,
            });
            continue;
        }
        let outer = if upstream { Side::Input } else { Side::Output };
        let edge = Edge::default_for(outer, input.orientation);
        let list = &names[usize::from(!upstream)];
        let k = list[port.name.as_str()] as f32;
        let off = (k - (list.len() as f32 - 1.) / 2.) * step * zoom;
        let depth = banks.depth[usize::from(!upstream)] * zoom;
        let inside = port.side != outer;
        // How far in from the frame's edge this half sits.
        let d = if inside { depth } else { 0. };
        let mid_y = (body_top + r.bottom()) / 2. + off;
        let mid_x = r.center().x + off;
        let pos = match edge {
            Edge::Left => pos2(r.left() + d, mid_y),
            Edge::Right => pos2(r.right() - d, mid_y),
            Edge::Top => pos2(mid_x, if inside { body_top + d } else { r.top() }),
            Edge::Bottom => pos2(mid_x, r.bottom() - d),
        };
        let other = PortRef::new(b.id.0.clone(), port.name.clone(), port.side.other());
        dots.push(Dot {
            wired: input.index.wired(&at) || input.index.wired(&other),
            port: at,
            pos,
            edge: if inside { edge.opposite() } else { edge },
            fan: false,
            button: false,
        });
    }
}

/// The page centre of box `i` as the model has it.
fn page_centre(model: &CanvasModel, i: usize) -> Pos2 {
    model.boxes[i].page_rect().center()
}

/// The edges compact box `i`'s port `at` has wires (or stubs) on.
fn port_edges(input: &DotInput, i: usize, at: &PortRef) -> BTreeSet<Edge> {
    let m = input.model;
    let mut edges = BTreeSet::new();
    for other in input.index.peers(at) {
        let edge = match input
            .index
            .box_index(&other.node)
            .filter(|&j| !m.boxes[j].hidden)
        {
            Some(j) => facing(
                at.side,
                page_centre(m, i),
                page_centre(m, j),
                input.orientation,
            ),
            // A wire to a hidden box shows as a stub on the default edge.
            None => Edge::default_for(at.side, input.orientation),
        };
        edges.insert(edge);
    }
    if input.index.stub(at).is_some() {
        edges.insert(Edge::default_for(at.side, input.orientation));
    }
    edges
}

/// Where port `at`'s wires go along `edge`, on average (the other ends' y
/// on a side edge, x on a top or bottom one); `None` without a shown wire.
/// A wire to a frame ends at the frame's dot, which is already laid out
/// (frames come first); any other box counts by its centre.
fn reach(input: &DotInput, at: &PortRef, edge: Edge, dots: &DotLayout) -> Option<f32> {
    let m = input.model;
    let mut sum = 0.;
    let mut n = 0.;
    for other in input.index.peers(at) {
        let Some(j) = input
            .index
            .box_index(&other.node)
            .filter(|&j| !m.boxes[j].hidden)
        else {
            continue;
        };
        let p = dots
            .first_own(other)
            .map_or(input.rects[j].center(), |d| d.pos);
        sum += match edge {
            Edge::Left | Edge::Right => p.y,
            Edge::Top | Edge::Bottom => p.x,
        };
        n += 1.;
    }
    (n > 0.).then(|| sum / n)
}

fn compact_dots(input: &DotInput, i: usize, dots: &mut DotLayout) {
    let b = &input.model.boxes[i];
    // Per edge, its ports in the port map's order (NG-78, 1), then sorted
    // by where their wires go so they don't cross (Sylvain's QA,
    // 2026-12-16); ports without a shown wire keep their place after.
    let mut per_edge: BTreeMap<Edge, Vec<PortRef>> = BTreeMap::new();
    for port in &b.ports {
        let at = PortRef::new(b.id.0.clone(), port.name.clone(), port.side);
        let mut edges = port_edges(input, i, &at);
        if edges.is_empty() && port.declared {
            edges.insert(Edge::default_for(port.side, input.orientation));
        }
        for edge in edges {
            per_edge.entry(edge).or_default().push(at.clone());
        }
    }
    let r = input.rects[i];
    for (edge, mut ports) in per_edge {
        let mut keyed: Vec<(Option<f32>, PortRef)> = ports
            .drain(..)
            .map(|at| (reach(input, &at, edge, dots), at))
            .collect();
        keyed.sort_by(|a, b| match (a.0, b.0) {
            (Some(x), Some(y)) => x.total_cmp(&y),
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => std::cmp::Ordering::Equal,
        });
        let ports: Vec<PortRef> = keyed.into_iter().map(|(_, at)| at).collect();
        let n = ports.len();
        for (k, at) in ports.into_iter().enumerate() {
            let t = (k + 1) as f32 / (n + 1) as f32;
            let pos = match edge {
                Edge::Left => pos2(r.left(), r.top() + r.height() * t),
                Edge::Right => pos2(r.right(), r.top() + r.height() * t),
                Edge::Top => pos2(r.left() + r.width() * t, r.top()),
                Edge::Bottom => pos2(r.left() + r.width() * t, r.bottom()),
            };
            dots.push(Dot {
                wired: input.index.wired(&at),
                port: at,
                pos,
                edge,
                fan: false,
                button: false,
            });
        }
    }
}

/// Box `b`'s fan: each port that already has a dot on the box gets a
/// fan dot on top of it (the painter labels it); the others become
/// buttons, inputs at the box's upstream corner and outputs at its
/// downstream one, under the box (on its right in a downward flow).
fn fan_dots(input: &DotInput, b: &CanvasBox, r: Rect, ports: &[PortRef], dots: &mut DotLayout) {
    let zoom = input.zoom;
    let mut buttons = [0usize; 2];
    for at in ports {
        if let Some(own) = dots.first_own(at).cloned() {
            dots.push(Dot {
                fan: true,
                button: false,
                ..own
            });
            continue;
        }
        let k = &mut buttons[usize::from(at.side == Side::Output)];
        let step = *k as f32 * BUTTON_STEP * zoom;
        *k += 1;
        let (out, inset) = (BUTTON_OUT * zoom, BUTTON_IN * zoom);
        // An expanded box's buttons are under it whatever the flow
        // (Sylvain, 2026-12-15).
        let flow = if b.display == Display::Expanded {
            Orientation::Horizontal
        } else {
            input.orientation
        };
        let (pos, edge) = match (flow, at.side) {
            (Orientation::Horizontal, Side::Input) => (
                pos2(r.left() + inset, r.bottom() + out + step),
                Edge::Bottom,
            ),
            (Orientation::Horizontal, Side::Output) => (
                pos2(r.right() - inset, r.bottom() + out + step),
                Edge::Bottom,
            ),
            (Orientation::Vertical, Side::Input) => {
                (pos2(r.right() + out, r.top() + inset + step), Edge::Right)
            }
            (Orientation::Vertical, Side::Output) => (
                pos2(r.right() + out, r.bottom() - inset - step),
                Edge::Right,
            ),
        };
        debug_assert_eq!(at.node, b.id);
        dots.push(Dot {
            wired: input.index.wired(at),
            port: at.clone(),
            pos,
            edge,
            fan: true,
            button: true,
        });
    }
}

/// The boxes whose fan is up and the ports each shows: a hovered compact
/// box shows all its ports; while a wire is drawn, every other compact
/// box shows the ports `accepts` lets it end on, and the source box shows
/// the source port, so the wire has somewhere to start from.
pub(crate) fn fan_ports(
    model: &CanvasModel,
    fan: &Fan,
    accepts: &dyn Fn(&PortRef, &PortRef) -> bool,
) -> BTreeMap<BoxId, Vec<PortRef>> {
    let mut out = BTreeMap::new();
    let refs = |b: &CanvasBox| -> Vec<PortRef> {
        b.ports
            .iter()
            .map(|p| PortRef::new(b.id.0.clone(), p.name.clone(), p.side))
            .collect()
    };
    // An expanded box's fan holds only its "+" buttons: its own dots
    // already show their names.
    let compact =
        |b: &&CanvasBox| !b.hidden && matches!(b.display, Display::Compact | Display::Expanded);
    let refs = |b: &CanvasBox| -> Vec<PortRef> {
        let all = refs(b);
        if b.display == Display::Expanded {
            all.into_iter()
                .filter(|p| b.port(&p.port, p.side).is_some_and(|q| q.button))
                .collect()
        } else {
            all
        }
    };
    match fan {
        Fan::None => {}
        Fan::Box(id) => {
            if let Some(b) = model.boxes.iter().filter(compact).find(|b| &b.id == id) {
                out.insert(b.id.clone(), refs(b));
            }
        }
        Fan::Accepting(from) => {
            for b in model.boxes.iter().filter(compact) {
                let ports: Vec<PortRef> = if b.id == from.node {
                    // A wire from outside the canvas (a menu) may start at
                    // a port the box doesn't have yet.
                    b.port(&from.port, from.side)
                        .filter(|q| b.display == Display::Compact || q.button)
                        .map(|_| from.clone())
                        .into_iter()
                        .collect()
                } else {
                    let takes = |p: &PortRef| p.side != from.side && accepts(from, p);
                    refs(b).into_iter().filter(takes).collect()
                };
                if !ports.is_empty() {
                    out.insert(b.id.clone(), ports);
                }
            }
        }
    }
    out
}
