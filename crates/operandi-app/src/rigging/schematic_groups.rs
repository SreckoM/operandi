//! Groups on the rig Schematic (node graph plan 1.3, #1385; NG-53..59,
//! NG-127, NG-127a, NG-215).
//!
//! An open group is a frame round its members, drawn behind them, with its
//! ports on its edges: inputs on the upstream edge, outputs on the
//! downstream one (NG-127). A closed group is one node at the frame's
//! top-left corner, its members hidden (NG-127a). The ports follow from
//! the wires that cross the group's edge (NG-59, `graph_groups::ports`),
//! and each such wire is drawn through them: outside to the port, then the
//! port to the member. The rig's wires never change (NG-57).
//!
//! Dragging a frame moves its members with it; Cmd+G (Ctrl+G) groups the
//! selected nodes, Cmd+Shift+G ungroups a selected group, and a
//! double-click on a frame's title or a closed group opens or closes it.

use super::schematic_canvas::RigModel;
use crate::node_canvas::model::{
    Banks, BoxId, BoxLook, CanvasBox, Display, Port, PortDrag, PortRef, Side, Wire,
};
use crate::*;
use operandi_core::rigging::graph_groups::{self, GraphGroup};
use operandi_core::schematic_pages::{PageId, PageView};
use std::collections::{BTreeMap, BTreeSet};

// A frame's sizes come from core, so Arrange's blocks are as big as the
// frames drawn round them (NG-212c).
use operandi_core::rigging::graph_group_arrange::{
    CHAR_W, HEADER_H, MARGIN, bank_depth, bank_room, bank_step,
};
/// A closed group's height for each port on its busier side, and its
/// least size, in page units.
const CLOSED_STEP: f32 = 14.;
const CLOSED_MIN: [f32; 2] = [90., 28.];
/// The ▾ / ▸ mark's text size, in page units (NG-127a).
const MARK_SIZE: f32 = 14.;
/// How strongly a frame's fill shows, over the canvas.
const FRAME_FILL: f32 = 0.35;

/// One port's name on a box: `in:<node>|<channel>` or `out:<…>`.
fn port_name(input: bool, source: &str) -> String {
    format!("{}{source}", if input { "in:" } else { "out:" })
}

/// A group port's shown name (NG-127e): the user's, else the node it's
/// wired to (`graph_groups::ports` works it out).
pub(super) fn port_label(p: &graph_groups::PortView) -> String {
    p.label.clone()
}

/// What the page shows of the level's groups.
struct Shown<'a> {
    scene: &'a operandi_core::Scene,
    ws: u64,
    /// The flow runs downward: banks are rows.
    vertical: bool,
    /// Each group's ports.
    ports: BTreeMap<u64, graph_groups::Ports>,
    /// The group the canvas is inside (NG-216).
    inside: Option<u64>,
}

impl Shown<'_> {
    /// The canvas name of group `g`'s port carrying `source` inward or
    /// out: the port's key, or the source itself when no port shows it.
    fn port_name(&self, g: u64, input: bool, source: &str) -> String {
        let key = self
            .ports
            .get(&g)
            .and_then(|p| p.carrying(input, source))
            .map_or(source, |p| p.key.as_str());
        port_name(input, key)
    }

    fn group(&self, id: u64) -> Option<&GraphGroup> {
        graph_groups::group(self.scene, id)
    }

    fn closed(&self, id: u64) -> bool {
        self.inside != Some(id) && self.group(id).is_some_and(|g| g.closed.contains(&self.ws))
    }

    /// Inside a closed group, or outside the group gone into (so not
    /// drawn).
    fn hidden(&self, key: &str) -> bool {
        let outside = self.inside.is_some_and(|g| {
            key != graph_groups::group_key(g) && !graph_groups::inside(self.scene, key, g)
        });
        outside
            || graph_groups::ancestors(self.scene, key)
                .iter()
                .any(|g| self.closed(*g))
    }

    /// Group `g` holds the group gone into, so its ports aren't on the
    /// way of a wire drawn inside (NG-216).
    fn above(&self, g: u64) -> bool {
        self.inside
            .is_some_and(|i| graph_groups::inside(self.scene, &graph_groups::group_key(i), g))
    }
}

/// Each shown group's outer rect on the page, deepest first: a closed
/// group's node, or an open group's frame round its members.
fn rects(
    s: &Shown,
    view: &PageView,
    built: &RigModel,
    ports: &BTreeMap<u64, graph_groups::Ports>,
) -> BTreeMap<u64, Rect> {
    let mut order: Vec<&GraphGroup> = graph_groups::groups(s.scene).iter().collect();
    order.sort_by_key(|g| {
        std::cmp::Reverse(graph_groups::ancestors(s.scene, &graph_groups::group_key(g.id)).len())
    });
    let mut out: BTreeMap<u64, Rect> = BTreeMap::new();
    for g in order {
        let mut content = Rect::NOTHING;
        for m in &g.members {
            if let Some(b) = built.model.boxes.iter().find(|b| &b.id.0 == m)
                && view.positions.contains_key(m)
            {
                content = content.union(b.page_rect());
            }
        }
        for c in graph_groups::groups(s.scene)
            .iter()
            .filter(|c| c.parent == Some(g.id))
        {
            if let Some(r) = out.get(&c.id) {
                content = content.union(*r);
            }
        }
        if content == Rect::NOTHING {
            continue;
        }
        let p = ports.get(&g.id).cloned().unwrap_or_default();
        let rect = if s.closed(g.id) {
            let busy = p.inputs.len().max(p.outputs.len()) as f32;
            let w = (g.name.chars().count() as f32 * CHAR_W + 2. * MARGIN).max(CLOSED_MIN[0]);
            let h = ((busy + 1.) * CLOSED_STEP).max(CLOSED_MIN[1]);
            Rect::from_min_size(content.min, vec2(w, h))
        } else {
            frame_rect(content, &banks(&p, s.vertical), &p, s.vertical)
        };
        out.insert(g.id, rect);
    }
    out
}

/// A frame's banks (NG-127e): deep enough for the longest name with a dot
/// on each side of it (a row high enough for a name in a downward flow),
/// none on a side without ports.
fn banks(p: &graph_groups::Ports, vertical: bool) -> Banks {
    Banks {
        depth: [
            bank_depth(&p.inputs, vertical),
            bank_depth(&p.outputs, vertical),
        ],
        step: bank_step(p, vertical),
    }
}

/// An open group's frame round its members' `content`: the title band
/// and a bank on each side, long enough for the busier bank's ports.
fn frame_rect(content: Rect, banks: &Banks, p: &graph_groups::Ports, vertical: bool) -> Rect {
    let [din, dout] = banks.depth;
    // A bank with ports keeps the members a wire's bend away from it.
    let (rin, rout) = (bank_room(&p.inputs), bank_room(&p.outputs));
    let need = p.inputs.len().max(p.outputs.len()) as f32 * banks.step;
    if vertical {
        let r = Rect::from_min_max(
            content.min - vec2(MARGIN, HEADER_H + din + rin),
            content.max + vec2(MARGIN, dout + rout),
        );
        r.expand2(vec2(((need - r.width()) / 2.).max(0.), 0.))
    } else {
        let mut r = Rect::from_min_max(
            content.min - vec2(din + rin, HEADER_H + MARGIN),
            content.max + vec2(dout + rout, MARGIN),
        );
        r.max.y = r.max.y.max(r.min.y + HEADER_H + need + 2. * MARGIN);
        r
    }
}

/// A port of a group's box: on a frame, its outside half (`outer`) or the
/// half its members use; on a closed group, its only half.
fn group_port(name: String, side: Side, y: f32, label: Option<String>, colour: Color32) -> Port {
    Port {
        shape: Default::default(),
        name,
        side,
        y,
        label,
        label_colour: None,
        colour,
        drag: PortDrag::StartWire,
        drops_ignored: false,
        removable: false,
        declared: true,
        button: false,
    }
}

/// The page's groups as boxes: frames behind everything (outer before
/// inner), closed groups as nodes.
fn group_box(
    ui: &Ui,
    s: &Shown,
    g: &GraphGroup,
    rect: Rect,
    (ports, selected): (&graph_groups::Ports, bool),
) -> CanvasBox {
    let visuals = ui.visuals();
    let colour = visuals.text_color();
    let closed = s.closed(g.id);
    let mut list = vec![];
    for (input, set) in [(true, &ports.inputs), (false, &ports.outputs)] {
        for (k, p) in set.iter().enumerate() {
            let name = port_name(input, &p.key);
            let text = port_label(p);
            if closed {
                let side = if input { Side::Input } else { Side::Output };
                let y = (k as f32 + 1.) * CLOSED_STEP;
                list.push(group_port(name, side, y, None, colour));
                continue;
            }
            // The canvas places a frame's ports (centred on their edge).
            let along = 0.;
            // The inside half carries the label, so it reads inside the
            // frame.
            let (outer, inner) = if input {
                (Side::Input, Side::Output)
            } else {
                (Side::Output, Side::Input)
            };
            list.push(group_port(name.clone(), outer, along, None, colour));
            let mut half = group_port(name, inner, along, Some(text), colour);
            // NG-128a: a kept port nothing inside uses can be removed.
            half.removable = p.kept.is_some() && !p.used;
            list.push(half);
        }
    }
    // NG-127e: a closed group has IN and OUT "+" buttons under it while
    // its fan is up; a wire dropped on one makes a port and wires it, as
    // on an open group's bank (Sylvain, 2026-12-16), and a click makes
    // one with nothing wired.
    let slot = |input: bool| super::schematic_group_wire::slot_name(input);
    for (input, word) in [(true, "IN"), (false, "OUT")]
        .into_iter()
        .filter(|_| closed)
    {
        let side = if input { Side::Input } else { Side::Output };
        let mut s = group_port(slot(input), side, 0., Some(word.into()), colour);
        s.button = true;
        s.declared = false;
        list.push(s);
    }
    let fill = visuals.widgets.noninteractive.bg_fill;
    CanvasBox {
        display: if closed {
            Display::Compact
        } else {
            Display::Frame
        },
        raised: false,
        id: BoxId::new(graph_groups::group_key(g.id)),
        rect: [rect.min.x, rect.min.y, rect.width(), rect.height()],
        ports: list,
        hidden: false,
        title: g.name.clone(),
        header_h: if closed { rect.height() } else { HEADER_H },
        look: BoxLook {
            strip: None,
            fill: if closed {
                fill
            } else {
                fill.gamma_multiply(FRAME_FILL)
            },
            header: (!closed).then(|| visuals.widgets.inactive.bg_fill.gamma_multiply(FRAME_FILL)),
            outline: visuals.widgets.noninteractive.bg_stroke.color,
            text: colour,
            locked: false,
        },
        selected,
        movable: true,
        opens: false,
        banks: (!closed).then(|| banks(ports, s.vertical)),
    }
}

/// The ends a rig wire passes through on the page, in order: from its
/// source out through the groups round it, then in through the groups
/// round its input. `None` stands for a stretch that isn't drawn (inside
/// a closed group).
fn route(s: &Shown, from: &PortRef, to: &PortRef) -> Vec<Option<PortRef>> {
    let source = format!("{}|{}", from.node.0, from.port);
    let source = source.as_str();
    let up = graph_groups::ancestors(s.scene, &from.node.0);
    let down = graph_groups::ancestors(s.scene, &to.node.0);
    let key = |id: u64| graph_groups::group_key(id);
    let mut ends = vec![(!s.hidden(&from.node.0)).then(|| from.clone())];
    for g in up.iter().filter(|g| !down.contains(g)) {
        let name = s.port_name(*g, false, source);
        if s.hidden(&key(*g)) {
            continue;
        }
        if s.closed(*g) {
            ends = vec![Some(PortRef::new(key(*g), name, Side::Output))];
        } else {
            ends.push(Some(PortRef::new(key(*g), name.clone(), Side::Input)));
            ends.push(Some(PortRef::new(key(*g), name, Side::Output)));
        }
    }
    for g in down.iter().rev().filter(|g| !up.contains(g)) {
        let name = s.port_name(*g, true, source);
        if s.above(*g) {
            continue;
        }
        if s.hidden(&key(*g)) {
            return ends;
        }
        if s.closed(*g) {
            ends.push(Some(PortRef::new(key(*g), name, Side::Input)));
            return ends;
        }
        ends.push(Some(PortRef::new(key(*g), name.clone(), Side::Input)));
        ends.push(Some(PortRef::new(key(*g), name, Side::Output)));
    }
    if !s.hidden(&to.node.0) {
        ends.push(Some(to.clone()));
    }
    ends
}

/// Adds the page's groups (NG-127): frames and closed groups, members of
/// closed groups hidden, and every wire that crosses a group's edge drawn
/// through its ports.
pub(super) fn add_groups(
    ui: &Ui,
    scene: &operandi_core::Scene,
    view: &PageView,
    page: PageId,
    (selected, vertical, inside): (&BTreeSet<String>, bool, Option<(u64, Rect)>),
    built: &mut RigModel,
) {
    let PageId::Saved(ws) = page else {
        return;
    };
    if graph_groups::groups(scene).is_empty() {
        return;
    }
    let ports: BTreeMap<u64, graph_groups::Ports> = graph_groups::groups(scene)
        .iter()
        .map(|g| (g.id, graph_groups::ports(scene, &view.schematic, g.id)))
        .collect();
    let s = Shown {
        scene,
        ws,
        vertical,
        ports,
        inside: inside.map(|(id, _)| id),
    };
    let ports = &s.ports;
    let mut rects = rects(&s, view, built, ports);
    // Inside a group, its frame is the visible canvas: its banks are the
    // port bars along the edges (NG-126).
    if let Some((id, area)) = inside {
        rects.insert(id, area);
    }
    // Members of closed groups aren't drawn.
    for b in &mut built.model.boxes {
        if s.hidden(&b.id.0) {
            b.hidden = true;
        }
    }
    built.model.stubs.retain(|st| !s.hidden(&st.at.node.0));
    reroute(&s, &view.schematic, built);
    // Frames go first, outer before inner, so members win hits; closed
    // groups after them, like nodes.
    let mut shown: Vec<&GraphGroup> = graph_groups::groups(scene)
        .iter()
        .filter(|g| rects.contains_key(&g.id) && !s.hidden(&graph_groups::group_key(g.id)))
        .collect();
    shown.sort_by_key(|g| graph_groups::ancestors(scene, &graph_groups::group_key(g.id)).len());
    let mut frames = vec![];
    for g in shown {
        let key = graph_groups::group_key(g.id);
        let mut b = group_box(
            ui,
            &s,
            g,
            rects[&g.id],
            (&ports[&g.id], selected.contains(&key)),
        );
        if s.inside == Some(g.id) {
            bars(&mut b);
        } else {
            built
                .model
                .carries
                .insert(b.id.clone(), carried(&s, view, g));
        }
        if b.display == Display::Frame {
            frames.push(b);
        } else {
            built.model.boxes.push(b);
        }
    }
    frames.append(&mut built.model.boxes);
    built.model.boxes = frames;
    // Wires of ports wired on one side only, from their records.
    let shown: Vec<super::schematic_group_cuts::ShownGroup> = graph_groups::groups(scene)
        .iter()
        .filter(|g| rects.contains_key(&g.id) && !s.hidden(&graph_groups::group_key(g.id)))
        .map(|g| super::schematic_group_cuts::ShownGroup {
            id: g.id,
            closed: s.closed(g.id),
            ports: &ports[&g.id],
        })
        .collect();
    let colour = ui.visuals().weak_text_color();
    super::schematic_group_cuts::port_wires(built, &shown, colour);
    // Nothing reaches a node that isn't drawn.
    built
        .model
        .wires
        .retain(|w| !s.hidden(&w.from.node.0) && !s.hidden(&w.to.node.0));
}

/// The group gone into as its inside's port bars (NG-126): no title,
/// fill or outline of its own, and it can't be picked or moved.
fn bars(b: &mut CanvasBox) {
    b.title.clear();
    b.header_h = 0.;
    b.look.fill = Color32::TRANSPARENT;
    b.look.header = None;
    b.look.outline = Color32::TRANSPARENT;
    b.selected = false;
    b.movable = false;
}

/// What a group's box moves along with it: its members on the page and
/// its inner groups.
fn carried(s: &Shown, view: &PageView, g: &GraphGroup) -> Vec<BoxId> {
    let nodes = g
        .members
        .iter()
        .filter(|m| view.positions.contains_key(*m))
        .map(|m| BoxId::new(m.clone()));
    let inner = graph_groups::groups(s.scene)
        .iter()
        .filter(|c| c.parent == Some(g.id))
        .map(|c| BoxId::new(graph_groups::group_key(c.id)));
    nodes.chain(inner).collect()
}

/// Every rig wire that crosses a group's edge, or ends inside a closed
/// group, is drawn as its stretches between the ports it passes.
fn reroute(s: &Shown, model: &operandi_core::rig_schematic::Schematic, built: &mut RigModel) {
    let old = std::mem::take(&mut built.model.wires);
    for w in old {
        let Ok(i) = w.id.parse::<usize>() else {
            built.model.wires.push(w);
            continue;
        };
        let ends = route(s, &w.from, &w.to);
        let plain =
            ends.len() == 2 && ends[0].as_ref() == Some(&w.from) && ends[1].as_ref() == Some(&w.to);
        if plain {
            built.model.wires.push(w);
            continue;
        }
        let key = built.wire_key(i);
        let source = format!("{}|{}", w.from.node.0, w.from.port);
        let target = format!("{}|{}", w.to.node.0, w.to.port);
        let ports = |g: u64| s.ports.get(&g).cloned();
        for pair in ends.windows(2) {
            let (Some(from), Some(to)) = (&pair[0], &pair[1]) else {
                continue;
            };
            // Across a bank, from a port's outside dot to its inside one:
            // the name sits there, so no line is drawn (Sylvain,
            // 2026-12-16).
            if from.node == to.node && from.port == to.port {
                continue;
            }
            let stretch = Wire {
                id: String::new(),
                from: from.clone(),
                to: to.clone(),
                ..w.clone()
            };
            // Cut beside a group port, the port keeps its other side
            // (NG-127e).
            let cut = super::schematic_group_cuts::cut_plan(
                model,
                &ports,
                (from, to),
                (&source, &target),
            );
            if cut.is_empty() {
                built.push_segment(stretch, key.clone());
            } else {
                built.push_cut(stretch, key.clone(), cut);
            }
        }
    }
}

impl Operandi {
    /// Cmd+G (Ctrl+G): group the selected nodes; Cmd+Shift+G: ungroup the
    /// selected groups (NG-215). With fewer than two nodes nothing
    /// happens and the status bar says why.
    pub(super) fn schematic_group_keys(&mut self, ui: &Ui, lines: &mut Vec<String>) {
        let (group, ungroup) = ui.input(|i| {
            let g = i.modifiers.command && i.key_pressed(egui::Key::G);
            (g && !i.modifiers.shift, g && i.modifiers.shift)
        });
        let picked: Vec<String> = self
            .schematic
            .selected_nodes
            .iter()
            .filter(|k| operandi_core::rigging::graph_ports::parse_key(k).is_none())
            .cloned()
            .collect();
        if group {
            // Only the outermost of what is picked: a group's members
            // come with it.
            let scene = &self.editor.scene;
            let top: Vec<String> = picked
                .iter()
                .filter(|k| {
                    !graph_groups::ancestors(scene, k)
                        .iter()
                        .any(|g| picked.contains(&graph_groups::group_key(*g)))
                })
                .cloned()
                .collect();
            if top.len() < 2 {
                self.status = "Select two or more nodes to group".into();
                return;
            }
            lines.push(format!("operandi.graph.group nodes:{{{}}}", top.join(",")));
        }
        if ungroup {
            let groups: Vec<u64> = picked
                .iter()
                .filter_map(|k| graph_groups::parse_key(k))
                .collect();
            if groups.is_empty() {
                self.status = "Select a group to ungroup".into();
                return;
            }
            lines.extend(super::schematic_select::folded(
                "Ungroup",
                groups
                    .iter()
                    .map(|g| format!("operandi.graph.ungroup group:{g}"))
                    .collect(),
            ));
        }
    }

    /// A double-click on a group opens or closes it (NG-127a). True when
    /// it was on a group.
    pub(super) fn schematic_group_toggle(
        &self,
        page: PageId,
        node: &BoxId,
        lines: &mut Vec<String>,
    ) -> bool {
        let (Some(id), PageId::Saved(ws)) = (graph_groups::parse_key(&node.0), page) else {
            return false;
        };
        lines.push(format!(
            "operandi.graph.groupOpen group:{id} workspace:{ws} open:toggle"
        ));
        true
    }

    /// A moved group's place isn't saved: its members' are. A closed
    /// group's hidden members move by the same amount as its node.
    pub(super) fn schematic_group_moves(
        &self,
        built: &RigModel,
        view: &PageView,
        places: &mut Vec<(String, [f32; 2])>,
    ) {
        let scene = &self.editor.scene;
        let orientation = self.schematic_orientation();
        let mut extra = vec![];
        for (key, at) in places.iter() {
            let Some(id) = graph_groups::parse_key(key) else {
                continue;
            };
            let Some(b) = built.model.boxes.iter().find(|b| &b.id.0 == key) else {
                continue;
            };
            let d = [at[0] - b.rect[0], at[1] - b.rect[1]];
            for (k, p) in &view.positions {
                let inside = graph_groups::inside(scene, k, id);
                let listed =
                    places.iter().any(|(m, _)| m == k) || extra.iter().any(|(m, _)| m == k);
                if inside && !listed {
                    let p = orientation.orient_position(*p);
                    extra.push((k.clone(), [p[0] + d[0], p[1] + d[1]]));
                }
            }
        }
        places.retain(|(k, _)| graph_groups::parse_key(k).is_none());
        places.extend(extra);
    }
}

/// NG-127a's mark on a group's box (screen rect `r`): the square at the
/// right end of an open frame's title band, or of a closed group's node.
fn mark_rect(r: Rect, zoom: f32) -> Rect {
    let side = (HEADER_H * zoom).min(r.height());
    Rect::from_min_size(pos2(r.right() - side, r.top()), vec2(side, side))
}

/// NG-81's go-in mark on a group's box (screen rect `r`): left of its
/// ▾ / ▸ mark, a little smaller.
fn go_in_rect(r: Rect, zoom: f32) -> Rect {
    let m = mark_rect(r, zoom);
    Rect::from_center_size(m.center() - vec2(m.width(), 0.), m.size() * 0.6)
}

/// Draws ▾ on an open group's title band, ▸ on a closed group, and the
/// go-in mark beside it (NG-216).
pub(super) fn paint_mark(f: &crate::node_canvas::canvas::BoxFrame) {
    // The port bars inside a group have no marks (NG-126).
    if graph_groups::parse_key(&f.canvas_box.id.0).is_none() || !f.canvas_box.movable {
        return;
    }
    let zoom = f.transform.zoom;
    let open = f.canvas_box.display == Display::Frame;
    let m = mark_rect(f.rect, zoom);
    f.painter.text(
        m.center(),
        egui::Align2::CENTER_CENTER,
        if open { "▾" } else { "▸" },
        egui::FontId::proportional(MARK_SIZE * zoom),
        f.canvas_box.look.text,
    );
    crate::node_canvas::paint::paint_go_in(
        f.painter,
        go_in_rect(f.rect, zoom),
        f.canvas_box.look.text,
    );
}

/// The group whose go-in mark is at screen point `at`, if any (NG-216).
pub(super) fn on_go_in(
    built: &RigModel,
    node: &BoxId,
    t: crate::node_canvas::view::Transform,
    at: Pos2,
) -> Option<u64> {
    let id = graph_groups::parse_key(&node.0)?;
    let b = built
        .model
        .boxes
        .iter()
        .find(|b| &b.id == node && b.movable)?;
    go_in_rect(t.rect_to_screen(b.page_rect()), t.zoom)
        .expand(2.)
        .contains(at)
        .then_some(id)
}

/// Whether screen point `at` is on group box `node`'s ▾ / ▸ mark.
pub(super) fn on_mark(
    built: &RigModel,
    node: &BoxId,
    t: crate::node_canvas::view::Transform,
    at: Pos2,
) -> bool {
    if graph_groups::parse_key(&node.0).is_none() {
        return false;
    }
    let Some(b) = built.model.boxes.iter().find(|b| &b.id == node) else {
        return false;
    };
    mark_rect(t.rect_to_screen(b.page_rect()), t.zoom).contains(at)
}
