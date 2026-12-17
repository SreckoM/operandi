//! The Material Node View's editable board on the shared node canvas
//! (One Schematic step 3). Each frame it builds a `CanvasModel` from the
//! group's `Board` (UIC-244: drawn from the scene, never a copy), shows
//! it with the board's own style preset, draws the value cells and
//! padlocks the canvas doesn't know about, and turns the canvas's events
//! into the same `BoardAction`s the board made before (NE-01..NE-17).
//! The gestures, menus and commands are unchanged; the step 3 plan's
//! decisions D1-D8 name the canvas options that keep them so.
use crate::node_canvas::canvas::{BoxFrame, CanvasInput, CanvasOutput, show_with_box_extras};
use crate::node_canvas::events::{CanvasEvent, WireDrop};
use crate::node_canvas::model::{
    BoxId, BoxLook, CanvasBox, CanvasModel, Interaction, Port, PortDrag, PortRef, Side, Stub, Wire,
};
use crate::node_canvas::nav::SimpleNav;
use crate::node_canvas::style::{
    CanvasStyle, DragHit, FitMargin, FitStyle, HeaderCorners, HitRadius, KeyFocus, PanAnchor,
    PortPick, SmallText, StubColour, StubRing, StubStyle, TextSize, WireWidth, ZoomLimits,
};
use crate::node_canvas::view::{CanvasView, Transform};
use crate::nodes::node_edit_ui::{BoardAction, BoardState, board_menu, box_value};
use crate::nodes::node_material_ui::GraphWindow;
use crate::theme;
use eframe::egui::{Align2, FontId, Key, Modifiers, Painter, Pos2, Rect, Stroke, Ui, pos2, vec2};
use operandi_core::node_view::{self, NodeEdit, Target};
use operandi_core::node_view_board::{Board, NodeBox, Role, Socket, Value};
use operandi_core::shader_tree::{NodeId, NodeKind, ShaderTree};

/// A box's width, in page units.
const NODE_W: f32 = 190.;
/// Each port row's height, and where the rows start below a box's top,
/// in page units. A port sits in the middle of its row.
const ROW: f32 = 18.;
const HEAD: f32 = 26.;
/// Space below the last row, in page units.
const FOOT: f32 = 6.;
/// The header band's height, in page units.
const HEADER_H: f32 = 22.;
/// Unplaced boxes: the gap between a column's boxes and between columns,
/// in page units.
const ROW_GAP: f32 = 30.;
const COLUMN_GAP: f32 = 70.;
/// Port dots' radius, in page units.
const INPUT_RADIUS: f32 = 3.;
const OUTPUT_RADIUS: f32 = 3.5;
/// Space between a box's edge and a port label or value, in page units.
const TEXT_PAD: f32 = 7.;
/// Hit radii in points: `base * max(zoom, 0.6)`.
const HIT_MIN_ZOOM: f32 = 0.6;
const INPUT_HIT: f32 = 9.;
const OUTPUT_HIT: f32 = 8.;
const STUB_HIT: f32 = 8.;
/// A stub's tail, ring and dot, in page units (NE-07).
const STUB_TAIL: f32 = 24.;
const STUB_RADIUS: f32 = 4.;
const STUB_DOT: f32 = 1.5;
/// Box corner rounding, in page units.
const CORNER: f32 = 4.;
/// Links' width, and the wire being drawn's, in points.
const WIRE_WIDTH: f32 = 1.5;
const DRAG_WIDTH: f32 = 2.;
/// Wheel and pinch stay inside these; a first-show fit inside its own.
const ZOOM: ZoomLimits = ZoomLimits { min: 0.1, max: 3. };
const FIT: FitStyle = FitStyle {
    margin: FitMargin::PadBounds(80.),
    zoom: ZoomLimits { min: 0.2, max: 1.3 },
};
/// Titles: 11 page units, held to 6-16 points.
const TITLE: TextSize = TextSize {
    size: 11.,
    min: 6.,
    max: 16.,
    small: SmallText::Clamp,
};
/// Port labels and values: 10 page units, held to 5-14 points.
const LABEL: TextSize = TextSize {
    size: 10.,
    min: 5.,
    max: 14.,
    small: SmallText::Clamp,
};
/// Value cells are edited on the box only from this zoom (NE-01).
const VALUE_MIN_ZOOM: f32 = 0.6;
/// A value cell: from this share of the box's width, this share of a
/// row tall above and below the port, and `VALUE_PAD` short of the edge.
const VALUE_LEFT: f32 = 0.48;
const VALUE_HALF_HEIGHT: f32 = 0.45;
const VALUE_PAD: f32 = 6.;
/// A dimmed box's fade (NE-14), and the least its fill fades.
const DIM: f32 = 0.45;
const FILL_MIN: f32 = 0.8;
/// Theme tints (gamma multipliers).
const FREE_HEADER: f32 = 0.45;
const MIX_HEADER: f32 = 0.18;
const LAYER_HEADER: f32 = 0.28;
const OUTLINE_TINT: f32 = 0.3;
const UNTARGETED_PORT: f32 = 0.4;
const INPUT_LABEL: f32 = 0.85;
const OUTPUT_LABEL: f32 = 0.6;
const VALUE_TEXT: f32 = 0.6;
const DRIVEN_TEXT: f32 = 0.4;
const LOCKED_WIRE: f32 = 0.35;
const FREE_WIRE: f32 = 0.85;
const PADLOCK: f32 = 0.7;
/// The padlock (NE-05), in page units: its place left of the header's
/// right end, its shackle radius and its body; in points its stroke and
/// rounding.
const PADLOCK_INSET: f32 = 10.;
const SHACKLE: f32 = 2.5;
const PADLOCK_BODY: [f32; 2] = [8., 6.];
const PADLOCK_STROKE: f32 = 1.2;
const PADLOCK_ROUND: f32 = 1.;
/// What the board says when a gesture can't do what was asked.
const ONLY_FREE_OUTPUTS: &str =
    "Only free nodes' outputs take new wires; the layers stack in the Shader Tree";
const MIXING_LOCKED: &str = "Mixing nodes are locked: reorder layers in the Shader Tree";
const TYPES_DONT_FIT: &str = "Those types don't fit: nothing was wired";
/// The one output a free node's wires leave from.
const OUT: &str = "out";

/// The canvas: boxes, rows, wires and stubs; drag to move, wire, pan.
pub(crate) fn board_canvas(
    ui: &mut Ui,
    board: &Board,
    tree: &ShaderTree,
    group: NodeId,
    w: &mut GraphWindow,
    out: &mut Vec<BoardAction>,
) {
    let mut model = board_model(board, w.board.selected.as_deref());
    for b in &mut model.boxes {
        b.opens = opens_level(tree, &b.id.0).is_some();
    }
    let style = board_style();
    // `zoom` 0 means "not framed yet" (opening another group resets it).
    let mut view = CanvasView {
        pan: w.pan,
        zoom: w.zoom,
        fitted: w.zoom > 0.,
    };
    let fit = (!view.fitted).then(|| fit_bounds(&model));
    let accepts = |from: &PortRef, to: &PortRef| accepts(board, tree, group, from, to);
    let input = CanvasInput {
        model: &model,
        style: &style,
        nav: &SimpleNav,
        accepts: &accepts,
        tool: None,
        outside_wire: None,
    };
    // Value cells and padlocks are drawn with each box, so a box above
    // covers them as it covers the box (as the board did before the move).
    // Their actions still follow the gesture's, as before.
    let mut cell_actions = Vec::new();
    let mut extras = |ui: &mut Ui, f: BoxFrame| box_extras(ui, board, tree, &f, &mut cell_actions);
    let shown = show_with_box_extras(ui, &mut w.canvas, &mut view, &input, fit, &mut extras);
    w.pan = view.pan;
    w.zoom = view.zoom;
    let moving = moving_box(&w.canvas, &shown);
    act_on_events(board, &mut w.board, &shown.events, out);
    if let Some((name, at)) = moving {
        out.push(BoardAction::Edit(NodeEdit::Move {
            places: vec![(name, [f64::from(at[0]), f64::from(at[1])])],
            continuing: w.board.moved,
        }));
        w.board.moved = true;
    }
    out.append(&mut cell_actions);
    keys(ui, &style, &shown, &w.board, out);
    board_menu(&shown.response, board, tree, &w.board, out);
}

/// The layer a box goes into as a level (NG-81, One Schematic 5A): a Node
/// Material layer's graph, or a Material Group inside this one.
pub(crate) fn opens_level(tree: &ShaderTree, name: &str) -> Option<NodeId> {
    let (id, false) = node_view::layer_of(name)? else {
        return None;
    };
    match tree.get(id).map(|n| &n.kind) {
        Some(NodeKind::NodeMaterial(m)) if m.graph.is_some() => Some(id),
        Some(NodeKind::Group(_)) => Some(id),
        _ => None,
    }
}

/// The box being moved and where to, while the drag is held: the board
/// moves it every frame (later frames fold into the first, NE-16). A
/// move the canvas loses (the board closed mid-drag) stops where it was
/// last moved, as before (D6).
fn moving_box(
    state: &crate::node_canvas::gesture::CanvasState,
    shown: &CanvasOutput,
) -> Option<(String, [f32; 2])> {
    match state.preview() {
        crate::node_canvas::gesture::Preview::Move { id, to } if shown.response.dragged() => {
            Some((id.0, to))
        }
        _ => None,
    }
}

/// The page area a first show frames: every box, hidden ones too. An
/// empty board frames the page origin.
fn fit_bounds(model: &CanvasModel) -> Rect {
    let bounds = model.page_bounds(|_| true);
    if bounds.is_negative() {
        Rect::from_min_max(Pos2::ZERO, Pos2::ZERO)
    } else {
        bounds
    }
}

/// The board's look and feel on the canvas. Built each frame, since the
/// theme's colours are live.
pub(crate) fn board_style() -> CanvasStyle {
    let scaled = |base| HitRadius::Scaled {
        base,
        min_zoom: HIT_MIN_ZOOM,
    };
    let mut style = CanvasStyle {
        zoom: ZOOM,
        fit: FIT,
        // `screen = page * zoom + pan`: the pan includes the panel's place.
        anchor: PanAnchor::Screen,
        input_hit: scaled(INPUT_HIT),
        output_hit: scaled(OUTPUT_HIT),
        port_pick: PortPick::OutputsFirst,
        drag_hit: DragHit::Started,
        edit_any_button: true,
        stub: StubStyle::Tail { length: STUB_TAIL },
        stub_hit: scaled(STUB_HIT),
        keys: KeyFocus::HoveredOrFocusedOffAreas,
        ..CanvasStyle::default()
    };
    let p = &mut style.paint;
    p.background = Some(theme::workspace::list());
    p.wire_width = WireWidth::Fixed(WIRE_WIDTH);
    p.drag_width = Some(WireWidth::Fixed(DRAG_WIDTH));
    p.drag_under = true;
    p.accent = theme::orange();
    p.refused = theme::error();
    p.stub_ring = StubRing::Scaled {
        radius: STUB_RADIUS,
        dot: STUB_DOT,
    };
    p.stub_colour = StubColour::Wire;
    p.port_radius = INPUT_RADIUS;
    p.output_radius = Some(OUTPUT_RADIUS);
    p.port_min = 0.;
    p.label_pad = TEXT_PAD;
    p.label_min_zoom = 0.;
    p.title = TITLE;
    p.label = LABEL;
    p.corner = CORNER;
    p.header_corners = HeaderCorners::All;
    style
}

fn box_height(b: &NodeBox) -> f32 {
    HEAD + ROW * b.inputs.len().max(b.outputs.len()).max(1) as f32 + FOOT
}

/// Places for boxes the user hasn't placed: columns by distance from the
/// Material Output, rows in list order.
fn places(board: &Board) -> Vec<Pos2> {
    let n = board.boxes.len();
    let index = |name: &str| board.boxes.iter().position(|b| b.name == name);
    let mut depth = vec![0usize; n];
    for _ in 0..n {
        let mut moved = false;
        for l in &board.links {
            if let (Some(a), Some(b)) = (index(&l.from), index(&l.to))
                && depth[a] < depth[b] + 1
            {
                depth[a] = depth[b] + 1;
                moved = true;
            }
        }
        if !moved {
            break;
        }
    }
    let deepest = depth.iter().copied().max().unwrap_or(0);
    let mut rows = vec![0f32; deepest + 1];
    board
        .boxes
        .iter()
        .zip(&depth)
        .map(|(b, &d)| {
            if let Some([x, y]) = b.at {
                return pos2(x as f32, y as f32);
            }
            let y = rows[d];
            rows[d] += box_height(b) + ROW_GAP;
            pos2((deepest - d) as f32 * (NODE_W + COLUMN_GAP), y)
        })
        .collect()
}

/// The board as the canvas shows it: a box per board box where `places`
/// puts it, a wire per link (a wire to a hidden box is a stub on the
/// shown end, NE-07).
pub(crate) fn board_model(board: &Board, selected: Option<&str>) -> CanvasModel {
    let boxes = board
        .boxes
        .iter()
        .zip(places(board))
        .map(|(b, at)| board_box(board, b, at, selected == Some(b.name.as_str())))
        .collect();
    let (wires, stubs) = board_wires(board);
    CanvasModel {
        interaction: Interaction::Edit,
        boxes,
        wires,
        stubs,
        links: vec![],
        carries: Default::default(),
    }
}

/// How much a box shows: dimmed ones fade (NE-14).
fn fade(b: &NodeBox) -> f32 {
    if b.dimmed { DIM } else { 1. }
}

fn board_box(board: &Board, b: &NodeBox, at: Pos2, selected: bool) -> CanvasBox {
    let fade = fade(b);
    let header = match b.role {
        Role::Free => theme::orange().gamma_multiply(FREE_HEADER * fade),
        Role::Mix(_) => theme::text().gamma_multiply(MIX_HEADER),
        _ => theme::text().gamma_multiply(LAYER_HEADER * fade),
    };
    let inputs = b
        .inputs
        .iter()
        .enumerate()
        .map(|(k, s)| input_port(board, b, k, s));
    let outputs = b
        .outputs
        .iter()
        .enumerate()
        .map(|(k, name)| output_port(b, k, name));
    CanvasBox {
        display: Default::default(),
        raised: false,
        banks: None,
        id: BoxId::new(b.name.clone()),
        rect: [at.x, at.y, NODE_W, box_height(b)],
        ports: inputs.chain(outputs).collect(),
        hidden: b.hidden,
        title: b.title.clone(),
        header_h: HEADER_H,
        look: BoxLook {
            strip: None,
            fill: theme::panel().gamma_multiply(fade.max(FILL_MIN)),
            header: Some(header),
            outline: theme::text().gamma_multiply(OUTLINE_TINT),
            text: theme::text().gamma_multiply(fade),
            // The board draws its own padlock (`paint_extras`).
            locked: false,
            pinned: false,
        },
        selected,
        movable: true,
        // Set by `board_canvas`, which has the Shader Tree.
        opens: false,
    }
}

/// A port's centre below its box's top, in page units.
fn row_y(k: usize) -> f32 {
    HEAD + ROW * k as f32 + ROW * 0.5
}

/// An input row. Dragging it lifts its wire when the wire may move,
/// refuses on a locked one or a row that takes no wires (NE-05), and
/// pans on an empty row (D3). A row that takes no wires ignores drops
/// (D2).
fn input_port(board: &Board, b: &NodeBox, k: usize, s: &Socket) -> Port {
    let link = board
        .links
        .iter()
        .find(|l| l.to == b.name && l.input == s.name);
    let drag = match (link, &s.target) {
        (Some(l), Some(_)) if !l.locked => PortDrag::LiftWire {
            from: PortRef::new(l.from.clone(), l.output.clone(), Side::Output),
        },
        (Some(_), _) | (None, None) => PortDrag::Refuse(MIXING_LOCKED.into()),
        (None, Some(_)) => PortDrag::Pan,
    };
    let colour = if s.driven {
        theme::orange()
    } else if s.target.is_some() {
        theme::text()
    } else {
        theme::text().gamma_multiply(UNTARGETED_PORT)
    };
    Port {
        shape: Default::default(),
        name: s.name.clone(),
        side: Side::Input,
        y: row_y(k),
        label: Some(s.label.clone()),
        label_colour: Some(theme::text().gamma_multiply(INPUT_LABEL * fade(b))),
        colour,
        drag,
        drops_ignored: s.target.is_none(),
        removable: false,
        declared: false,
        button: false,
        value: None,
    }
}

/// An output row: named only on a box with no inputs. Only a free node's
/// `out` starts wires; a layer's refuses. Wires are never let go on an
/// output (D2).
fn output_port(b: &NodeBox, k: usize, name: &str) -> Port {
    let drag = match (name, &b.role) {
        (OUT, Role::Free) => PortDrag::StartWire,
        (OUT, _) => PortDrag::Refuse(ONLY_FREE_OUTPUTS.into()),
        _ => PortDrag::None,
    };
    Port {
        shape: Default::default(),
        name: name.to_string(),
        side: Side::Output,
        y: row_y(k),
        label: b.inputs.is_empty().then(|| name.to_string()),
        label_colour: Some(theme::text().gamma_multiply(OUTPUT_LABEL * fade(b))),
        colour: theme::text(),
        drag,
        drops_ignored: true,
        removable: false,
        declared: false,
        button: false,
        value: None,
    }
}

/// A wire per link between boxes that exist, and a stub at the shown end
/// of each link to a hidden box (named by the hidden box).
fn board_wires(board: &Board) -> (Vec<Wire>, Vec<Stub>) {
    let hidden = |name: &str| board.get(name).map(|b| b.hidden);
    let mut wires = Vec::new();
    let mut stubs = Vec::new();
    for (i, l) in board.links.iter().enumerate() {
        let (Some(from_hidden), Some(to_hidden)) = (hidden(&l.from), hidden(&l.to)) else {
            continue;
        };
        let from = PortRef::new(l.from.clone(), l.output.clone(), Side::Output);
        let to = PortRef::new(l.to.clone(), l.input.clone(), Side::Input);
        match (from_hidden, to_hidden) {
            (true, false) => stubs.push(Stub {
                id: l.from.clone(),
                at: to.clone(),
            }),
            (false, true) => stubs.push(Stub {
                id: l.to.clone(),
                at: from.clone(),
            }),
            _ => {}
        }
        let colour = if l.locked {
            theme::text().gamma_multiply(LOCKED_WIRE)
        } else {
            theme::orange().gamma_multiply(FREE_WIRE)
        };
        wires.push(Wire {
            id: i.to_string(),
            from,
            to,
            colour,
            selected: false,
            ignores_pointer: false,
        });
    }
    (wires, stubs)
}

/// The type a box's output carries (`color3`, `float`), for NE-08.
fn output_type(tree: &ShaderTree, group: NodeId, name: &str) -> Option<String> {
    tree.group_nodes(group)?.node(name).map(|n| n.ty.clone())
}

/// The input row a port names.
fn socket<'b>(board: &'b Board, r: &PortRef) -> Option<&'b Socket> {
    board.get(&r.node.0)?.input(&r.port)
}

/// Whether a wire from output `from` may drive input `to` (NE-08): the
/// types fit and the input isn't on the wire's own node.
fn accepts(board: &Board, tree: &ShaderTree, group: NodeId, from: &PortRef, to: &PortRef) -> bool {
    let Some(target) = socket(board, to).and_then(|s| s.target.as_ref()) else {
        return false;
    };
    let ty = output_type(tree, group, &from.node.0).unwrap_or_default();
    let want = match target {
        Target::Free { node, input } => tree
            .group_nodes(group)
            .and_then(|g| g.node(node))
            .and_then(|n| n.input_type(input)),
        Target::Layer { channel, .. } => {
            node_view::channel(channel).map(|c| node_view::channel_type(c).to_string())
        }
    };
    want.is_some_and(|want| node_view::compatible(&ty, &want))
        && !matches!(target, Target::Free { node, .. } if *node == from.node.0)
}

/// The board's actions for this frame's canvas events.
fn act_on_events(
    board: &Board,
    state: &mut BoardState,
    events: &[CanvasEvent],
    out: &mut Vec<BoardAction>,
) {
    for event in events {
        match event {
            CanvasEvent::MoveStarted { id, .. } => {
                state.selected = Some(id.0.clone());
                state.moved = false;
            }
            CanvasEvent::WireDropped { from, lifted, drop } => {
                out.extend(wire_action(board, from, lifted.as_ref(), drop));
            }
            CanvasEvent::Clicked(hits) => state.selected = hits.node.as_ref().map(|n| n.0.clone()),
            CanvasEvent::DoubleClicked(hits) => {
                if let Some(name) = &hits.stub {
                    out.push(BoardAction::Edit(NodeEdit::Show(vec![name.clone()])));
                }
            }
            // The canvas reports this only for boxes that open a level.
            CanvasEvent::OpenLevel(id) => {
                if let Some((layer, false)) = node_view::layer_of(&id.0) {
                    out.push(BoardAction::Open(layer));
                }
            }
            CanvasEvent::ContextMenu { hits, page, .. } => {
                let on = hits.node.as_ref().map(|n| n.0.clone());
                if let Some(n) = &on {
                    state.selected = Some(n.clone());
                }
                state.menu = Some((on, *page));
            }
            CanvasEvent::Refused(message) => out.push(BoardAction::Refused(message.clone())),
            // Moves are made every frame by `moving_box`; keys are taken
            // after the value cells by `keys`.
            CanvasEvent::BoxMoved { .. }
            | CanvasEvent::MoveEnded { .. }
            | CanvasEvent::DeleteKey { .. } => {}
            // The board has no selection tool or group moves yet (node
            // graph 1.6, One Schematic step 5B: the rig level first).
            CanvasEvent::Marked { .. }
            | CanvasEvent::Cut { .. }
            | CanvasEvent::MovedWith { .. } => {}
            // The board's ports aren't removable (NG-128b is the rig's).
            CanvasEvent::RemovePort(_) => {}
        }
    }
}

/// What letting go of a wire does: wire it, refuse a misfit, disconnect a
/// lifted wire let go elsewhere; back where it was, nothing.
fn wire_action(
    board: &Board,
    from: &PortRef,
    lifted: Option<&PortRef>,
    drop: &WireDrop,
) -> Option<BoardAction> {
    let target = |r: &PortRef| socket(board, r).and_then(|s| s.target.clone());
    match drop {
        WireDrop::Compatible { to } => Some(BoardAction::Edit(NodeEdit::Connect {
            from: from.node.0.clone(),
            output: from.port.clone(),
            to: target(to)?,
        })),
        WireDrop::Incompatible { .. } => Some(BoardAction::Refused(TYPES_DONT_FIT.into())),
        WireDrop::Empty => Some(BoardAction::Edit(NodeEdit::Disconnect(target(lifted?)?))),
        WireDrop::Unchanged | WireDrop::Cancelled(_) => None,
    }
}

/// Delete deletes and Backspace hides the selected box (NE-12), taken
/// after the value cells so a field being typed in keeps its keys. The
/// pointer picks who gets them (MN-08.2): over a 3D view they delete its
/// selection, even while the board keeps keyboard focus.
fn keys(
    ui: &mut Ui,
    style: &CanvasStyle,
    shown: &CanvasOutput,
    state: &BoardState,
    out: &mut Vec<BoardAction>,
) {
    let r = &shown.response;
    if !style
        .keys
        .applies(r.hovered(), r.has_focus(), ui.ctx().is_pointer_over_area())
    {
        return;
    }
    let (delete, hide) = ui.input_mut(|i| {
        (
            i.consume_key(Modifiers::NONE, Key::Delete),
            i.consume_key(Modifiers::NONE, Key::Backspace),
        )
    });
    if let Some(name) = state.selected.clone() {
        if delete {
            out.push(BoardAction::Edit(NodeEdit::Delete(vec![name])));
        } else if hide {
            out.push(BoardAction::Edit(NodeEdit::Hide(vec![name])));
        }
    }
}

/// What the canvas doesn't draw: padlocks on mixing nodes (NE-05) and
/// each row's value, as an editable cell or as text (NE-01).
fn box_extras(
    ui: &mut Ui,
    board: &Board,
    tree: &ShaderTree,
    f: &BoxFrame,
    out: &mut Vec<BoardAction>,
) {
    let Some(b) = board.get(&f.canvas_box.id.0) else {
        return;
    };
    let (r, t) = (f.rect, *f.transform);
    if b.locked {
        paint_padlock(f.painter, r, t.zoom);
    }
    for (k, s) in b.inputs.iter().enumerate() {
        let y = r.top() + row_y(k) * t.zoom;
        if let Some(a) = value(ui, f.painter, f.panel, (r, y, t), b, s, tree) {
            out.push(a);
        }
    }
}

/// NE-05: a padlock on the header's right.
fn paint_padlock(painter: &Painter, r: Rect, zoom: f32) {
    let header = Rect::from_min_size(r.min, vec2(r.width(), HEADER_H * zoom));
    let c = header.right_center() - vec2(PADLOCK_INSET * zoom, -zoom);
    let [w, h] = PADLOCK_BODY;
    let body = Rect::from_center_size(c + vec2(0., 2. * zoom), vec2(w, h) * zoom);
    let colour = theme::text().gamma_multiply(PADLOCK);
    painter.circle_stroke(
        c - vec2(0., 2. * zoom),
        SHACKLE * zoom,
        Stroke::new(PADLOCK_STROKE, colour),
    );
    painter.rect_filled(body, PADLOCK_ROUND, colour);
}

fn value_text(v: &Value) -> String {
    match v {
        Value::None => String::new(),
        Value::Numbers(n) => n
            .iter()
            .map(|x| format!("{x:.2}"))
            .collect::<Vec<_>>()
            .join(", "),
        Value::Choice(options, i) => options.get(*i).copied().unwrap_or_default().to_string(),
    }
}

/// One row's value. Values edit on the box itself (a drag folds into one
/// undo step on release, UIC-224/226); mixing nodes edit only their
/// opacity and blend (NE-05). Zoomed far out, or off the panel, the
/// values only show; a driven one stays in place, greyed (UIC-92).
fn value(
    ui: &mut Ui,
    painter: &Painter,
    panel: Rect,
    (r, y, t): (Rect, f32, Transform),
    b: &NodeBox,
    s: &Socket,
    tree: &ShaderTree,
) -> Option<BoardAction> {
    let zoom = t.zoom;
    let cell = Rect::from_min_max(
        pos2(
            r.left() + r.width() * VALUE_LEFT,
            y - ROW * zoom * VALUE_HALF_HEIGHT,
        ),
        pos2(
            r.right() - VALUE_PAD * zoom,
            y + ROW * zoom * VALUE_HALF_HEIGHT,
        ),
    );
    let editable = !s.driven
        && (s.target.is_some() || matches!(b.role, Role::Mix(_)))
        && !matches!(s.value, Value::None);
    if editable && zoom >= VALUE_MIN_ZOOM && panel.contains_rect(cell) {
        return box_value(ui, cell, b, s, tree);
    }
    let shown = if s.driven {
        format!("{} (driven)", value_text(&s.value))
    } else {
        value_text(&s.value)
    };
    if !shown.is_empty() {
        let tint = if s.driven { DRIVEN_TEXT } else { VALUE_TEXT };
        let size = LABEL.at(zoom).unwrap_or(LABEL.min);
        painter.text(
            pos2(r.right() - TEXT_PAD * zoom, y),
            Align2::RIGHT_CENTER,
            shown,
            FontId::proportional(size),
            theme::text().gamma_multiply(tint * fade(b)),
        );
    }
    None
}
