//! A mesh item's Mesh Stack on the Schematic panel, the level
//! `stack:<item>` (node graph plan 4.1 part B, #1403; spec page 05
//! section 4). The graph is a second view of the stack (UIC-244): each
//! frame it is built from the stack (`operandi_core::stack_level`), and
//! every edit runs a `graph.*` line, which runs the Mesh Stack's own
//! commands, so undo and the Mesh Stack list agree.
//!
//! - Base Mesh → steps → Result, the order the chain's wires give
//!   (NG-460), with the other meshes a step reads above it (NG-280,
//!   NG-281) and unplugged steps off the chain (NG-462);
//! - drag a wire to rewire the chain (moves the step) or to link another
//!   mesh into a step's item input; drag a linked wire off to unlink;
//!   pull a step's chain wire off to unplug it, wire an unplugged step to
//!   plug it back in;
//! - click a wire to select it (NG-456); a hovered wire lights up;
//! - click a step to select its row: the 3D view shows the mesh at that
//!   step, as in the list (NG-287); click Base Mesh for its row;
//! - right-click on empty canvas or a wire, Tab, or a chain wire let go
//!   on empty space adds a step from the Add Operator list; any box
//!   moves freely and stays put (plan 4.6, `stack_add.rs`);
//! - Delete deletes the selected steps, or unlinks the selected items,
//!   or takes the selected wire away;
//! - double-click a linked item that has a stack to go into its level
//!   (NG-153); the breadcrumb or the go-out key comes back;
//! - right-click a step to Freeze it into the Base Mesh (NG-288,
//!   `stack_menu.rs`); a stack frozen or deleted away goes back out.
//!
//! Places are saved with the stack (NG-459); a node without one is laid
//! out from the chain.

use super::schematic_canvas::{PresetNav, rig_style};
use crate::node_canvas::canvas::{CanvasInput, show_fitting};
use crate::node_canvas::events::{CanvasEvent, WireDrop};
use crate::node_canvas::gesture::CanvasState;
use crate::node_canvas::model::{
    BoxId, BoxLook, CanvasBox, CanvasModel, Display, Interaction, Port, PortDrag, PortRef, Side,
    Wire,
};
use crate::node_canvas::port_looks::{port_look, wire_colour};
use crate::node_canvas::view::CanvasView;
use crate::*;
use eframe::egui::{Pos2, Rect};
use operandi_core::nodes::graph_model::PortType;
use operandi_core::stack_level::{self, MESH, StackGraph, StackNode, StackPort, StackWire};
use std::collections::BTreeSet;

use super::stack_add::{AddTo, wire_id};

/// A box's width, in page units.
const BOX_W: f32 = 150.;
/// The header's height, and each port row's, in page units.
const HEADER_H: f32 = 24.;
const ROW_H: f32 = 18.;
/// From one chain node's left edge to the next one's.
pub(super) const STEP_X: f32 = 210.;
/// How far above the chain linked items sit, one row each.
const LINK_Y: f32 = 90.;
/// Below the chain: the gap to the first selection or falloff row, and
/// from one row to the next one down (NG-283).
const CHAIN_GAP: f32 = 40.;
const CHAIN_Y: f32 = 70.;
/// The gap between a row's right edge and the input it feeds: each row
/// sits one box plus this further left than the one above it, so every
/// wire runs left to right into the next input.
const CHAIN_X: f32 = 40.;
/// How strongly a step turned off is drawn (NG-286).
const OFF_TINT: f32 = 0.45;

/// One Schematic panel's stack level state (parked with the panel).
#[derive(Default)]
pub(crate) struct StackLevel {
    /// The mesh item whose stack is shown.
    pub(crate) item: Option<u64>,
    canvas: CanvasState,
    view: CanvasView,
    /// Selected nodes, by key (`op:5`, `item:9`).
    pub(super) selected: BTreeSet<String>,
    /// The open right-click menu: the node under it (None on the
    /// background) and where it opened, on screen (NG-288).
    pub(super) menu: Option<(Option<String>, Pos2)>,
    /// The box being dragged and its top-left corner, in page units.
    pub(super) drag: Option<(String, Pos2)>,
    /// The chain wire a dragged step is over: lit, and where it goes in
    /// when let go (NG-461).
    pub(super) drop_wire: Option<String>,
    /// The selected wire, by `stack_add::wire_id` (NG-456).
    pub(super) selected_wire: Option<String>,
    /// The open Add browser: where the picked step goes (NG-170, NG-457,
    /// NG-458).
    pub(super) add_to: Option<AddTo>,
    /// The pointer on screen this frame: where a menu opens.
    pub(super) pointer: Pos2,
    /// The pointer on the page this frame: where Tab adds (NG-457).
    pub(super) pointer_page: Pos2,
}

impl StackLevel {
    /// Show item `item`'s stack: a fresh view, fitted on first show.
    pub(crate) fn open(&mut self, item: u64) {
        if self.item != Some(item) {
            *self = Self {
                item: Some(item),
                ..Self::default()
            };
        }
    }
}

/// Where each node sits: chain nodes along a row, linked meshes above the
/// first step that reads them, and each step's selection and falloff
/// chains below it, top row first, each lower row a box further down and
/// left.
pub(super) fn places(g: &StackGraph) -> Vec<Pos2> {
    laid_out(g)
        .into_iter()
        .zip(&g.nodes)
        .map(|(p, n)| g.layout.get(&n.key).map_or(p, |[x, y]| Pos2::new(*x, *y)))
        .collect()
}

/// Where each node sits when it has no saved place.
fn laid_out(g: &StackGraph) -> Vec<Pos2> {
    let on_chain = |n: &&StackNode| matches!(n.role, "base" | "step" | "result") && !n.unplugged;
    let chain_len = g.nodes.iter().filter(on_chain).count();
    let chain_x = |key: &str| {
        g.nodes
            .iter()
            .filter(on_chain)
            .position(|n| n.key == key)
            .unwrap_or(0) as f32
            * STEP_X
    };
    let mut off_chain = 0;
    let below = g
        .nodes
        .iter()
        .filter(|n| matches!(n.role, "base" | "step" | "result"))
        .map(box_height)
        .fold(0., f32::max)
        + CHAIN_GAP;
    let mut taken: Vec<String> = Vec::new();
    let mut chained: Vec<(String, Pos2)> = Vec::new();
    // Falloffs sit under the step's selections.
    let mut depth_at: Vec<(String, usize)> = Vec::new();
    for c in &g.chains {
        let start = depth_at
            .iter()
            .find(|(s, _)| *s == c.step)
            .map_or(0, |(_, d)| *d);
        for (k, id) in c.ids.iter().rev().enumerate() {
            let key = stack_level::chain_key(c.port, *id);
            if taken.contains(&key) {
                continue;
            }
            let depth = start + k;
            let at = Pos2::new(
                chain_x(&c.step) - (BOX_W + CHAIN_X) * (depth + 1) as f32,
                below + CHAIN_Y * depth as f32,
            );
            taken.push(key.clone());
            chained.push((key, at));
        }
        let end = start + c.ids.len();
        match depth_at.iter_mut().find(|(s, _)| *s == c.step) {
            Some((_, d)) => *d = end,
            None => depth_at.push((c.step.clone(), end)),
        }
    }
    let mut above: Vec<(f32, u32)> = Vec::new();
    g.nodes
        .iter()
        .map(|n| match n.role {
            // Unplugged steps past Result, a row up (NG-462).
            "step" if n.unplugged => {
                off_chain += 1;
                Pos2::new((chain_len + off_chain - 1) as f32 * STEP_X, -LINK_Y)
            }
            "base" | "step" | "result" => Pos2::new(chain_x(&n.key), 0.),
            "item" => {
                let reader = g
                    .wires
                    .iter()
                    .find(|w| w.from == n.key)
                    .map_or(0., |w| chain_x(&w.to));
                let x = reader - STEP_X * 0.5;
                let row = above.iter().filter(|(ax, _)| (*ax - x).abs() < 1.).count() as u32;
                above.push((x, row));
                Pos2::new(x, -LINK_Y * (row + 1) as f32)
            }
            _ => chained
                .iter()
                .find(|(k, _)| *k == n.key)
                .map_or(Pos2::new(0., below), |(_, p)| *p),
        })
        .collect()
}

fn port(p: &StackPort, side: Side, row: usize, drag: PortDrag) -> Port {
    let (colour, shape) = port_look(&p.ty);
    Port {
        name: p.name.clone(),
        side,
        y: HEADER_H + ROW_H * (row as f32 + 0.5),
        label: Some(if p.array {
            format!("{} []", p.name)
        } else {
            p.name.clone()
        }),
        colour,
        shape,
        drag,
        declared: true,
        ..Port::default()
    }
}

/// A node's box height, in page units: its header and a row per port.
fn box_height(n: &StackNode) -> f32 {
    HEADER_H + ROW_H * n.inputs.len().max(n.outputs.len()).max(1) as f32
}

fn stack_box(ui: &Ui, g: &StackGraph, n: &StackNode, at: Pos2, selected: bool) -> CanvasBox {
    let number = stack_level::chain_steps(g)
        .iter()
        .position(|op| n.key == stack_level::op_key(*op));
    let visuals = ui.visuals();
    let mut ports: Vec<Port> = n
        .inputs
        .iter()
        .enumerate()
        .map(|(i, p)| {
            // A wired input lifts its wire (to rewire or unlink it); an
            // array input only while it holds one, else it adds a wire.
            let into: Vec<_> = g
                .wires
                .iter()
                .filter(|w| w.to == n.key && w.to_port == p.name)
                .collect();
            let drag = match into.as_slice() {
                [w] => PortDrag::LiftWire {
                    from: PortRef::new(&w.from, &w.from_port, Side::Output),
                },
                [w, ..] if !p.array => PortDrag::LiftWire {
                    from: PortRef::new(&w.from, &w.from_port, Side::Output),
                },
                _ => PortDrag::StartWire,
            };
            port(p, Side::Input, i, drag)
        })
        .collect();
    ports.extend(
        n.outputs
            .iter()
            .enumerate()
            .map(|(i, p)| port(p, Side::Output, i, PortDrag::StartWire)),
    );
    let mut fill = visuals.widgets.noninteractive.bg_fill;
    let mut text = visuals.text_color();
    if n.broken.is_some() {
        fill = crate::theme::error().gamma_multiply(0.35);
    }
    if !n.enabled || n.unplugged {
        text = text.gamma_multiply(OFF_TINT);
    }
    let mut title = match (&n.broken, n.enabled) {
        (Some(_), _) => format!("{} (failed)", n.label),
        (None, false) => format!("{} (off)", n.label),
        _ => n.label.clone(),
    };
    // Each step's place in the chain; "–" off it (NG-460, NG-462).
    match number {
        Some(i) => title = format!("{} · {title}", i + 1),
        None if n.unplugged => title = format!("– · {title}"),
        None => {}
    }
    // What a Symmetry or Work Plane step below sets for it (NG-285).
    for note in &n.notes {
        title.push_str(&format!(" · {note}"));
    }
    // A linked mesh opens its own stack (NG-153).
    let opens = n.role == "item";
    CanvasBox {
        id: BoxId::new(&n.key),
        rect: [at.x, at.y, BOX_W, box_height(n)],
        ports,
        hidden: false,
        title,
        header_h: HEADER_H,
        look: BoxLook {
            fill,
            header: None,
            outline: visuals.widgets.noninteractive.bg_stroke.color,
            text,
            locked: n.locked,
            pinned: false,
            strip: Some(crate::theme::orange().gamma_multiply(if n.role == "step" {
                0.8
            } else {
                0.3
            })),
        },
        selected,
        // Every node moves freely; where it sits isn't the order (NG-459).
        movable: true,
        opens,
        display: Display::Expanded,
        raised: false,
        banks: None,
        resize_min: None,
    }
}

/// The level as the canvas shows it.
pub(crate) fn stack_model(
    ui: &Ui,
    g: &StackGraph,
    selected: &BTreeSet<String>,
    row: Option<&str>,
    drag: Option<&(String, Pos2)>,
    lit: &[&str],
) -> CanvasModel {
    let mut at = places(g);
    // The dragged step follows the pointer until it's let go.
    if let Some((key, to)) = drag
        && let Some(i) = g.nodes.iter().position(|n| n.key == *key)
    {
        at[i] = *to;
    }
    let boxes = g
        .nodes
        .iter()
        .zip(&at)
        .map(|(n, p)| {
            stack_box(
                ui,
                g,
                n,
                *p,
                selected.contains(&n.key) || row == Some(n.key.as_str()),
            )
        })
        .collect();
    let wires = g
        .wires
        .iter()
        .map(|w| {
            let id = wire_id(w);
            Wire {
                selected: lit.contains(&id.as_str()),
                id,
                from: PortRef::new(&w.from, &w.from_port, Side::Output),
                to: PortRef::new(&w.to, &w.to_port, Side::Input),
                colour: wire_colour(&wire_type(g, w)),
                ..Wire::default()
            }
        })
        .collect();
    CanvasModel {
        interaction: Interaction::Edit,
        boxes,
        wires,
        ..CanvasModel::default()
    }
}

/// The type a wire carries: its source port's.
fn wire_type(g: &StackGraph, w: &StackWire) -> PortType {
    g.node(&w.from)
        .and_then(|n| n.output(&w.from_port))
        .map_or(PortType::Mesh, |p| p.ty.clone())
}

/// `node.port`.
fn address(p: &PortRef) -> String {
    format!("{}.{}", p.node.0, p.port)
}

impl Operandi {
    /// The stack level's body on the current Schematic panel.
    pub(crate) fn stack_level_body(&mut self, ui: &mut Ui) {
        let Some(item) = self.schematic.stack.item else {
            return;
        };
        let g = match stack_level::build(&self.editor, item) {
            Ok(g) => g,
            Err(reason) => {
                ui.weak(reason);
                self.stack_leave_if_gone();
                return;
            }
        };
        let level = stack_level::address(item);
        let row = self.stack_selected_row(item);
        let state = &self.schematic.stack;
        let lit: Vec<&str> = [&state.selected_wire, &state.drop_wire]
            .into_iter()
            .flatten()
            .map(String::as_str)
            .collect();
        let model = stack_model(
            ui,
            &g,
            &state.selected,
            row.as_deref(),
            state.drag.as_ref(),
            &lit,
        );
        let mut style = rig_style(ui);
        // Only the box under the pointer moves: its place is what's saved.
        style.group_moves = false;
        let accepts = |from: &PortRef, to: &PortRef| {
            let (a, b) = if from.side == Side::Input {
                (to, from)
            } else {
                (from, to)
            };
            stack_level::connect(&g, &address(a), &address(b)).is_ok()
        };
        let input = CanvasInput {
            model: &model,
            style: &style,
            nav: &PresetNav(&self.input_preferences),
            accepts: &accepts,
            tool: None,
            outside_wire: None,
        };
        let state = &mut self.schematic.stack;
        let fit = (!state.view.fitted).then(|| fit_bounds(&model));
        let out = show_fitting(ui, &mut state.canvas, &mut state.view, &input, fit);
        state.view.fitted = true;
        if let Some(key) = out.hover.node.as_ref()
            && let Some(n) = g.node(&key.0)
            && let Some(reason) = &n.broken
        {
            out.response
                .clone()
                .on_hover_text(format!("Failed, passed through: {reason}"));
        }
        let over = ui.rect_contains_pointer(out.response.rect);
        if let Some(p) = ui.ctx().pointer_latest_pos() {
            self.schematic.stack.pointer = p;
            self.schematic.stack.pointer_page = out.transform.to_page(p);
        }
        // The chain wire under a dragged step lights up (NG-461).
        self.schematic.stack.drop_wire = self
            .schematic
            .stack
            .drag
            .as_ref()
            .and(out.hover.wire.clone())
            .filter(|w| super::stack_add::chain_wire(&g, w));
        let at = places(&g);
        for event in out.events {
            let mut lines = Vec::new();
            self.stack_event(&g, &level, item, event, &mut lines);
            self.stack_run(lines);
        }
        // NG-170, NG-456: Tab over the canvas opens the Add browser, into
        // the selected wire or at the pointer. Taken before egui's focus
        // moves with it.
        if over
            && self.schematic.stack.add_to.is_none()
            && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Tab))
        {
            let to = self.schematic.stack.tab_target(&g);
            self.stack_add_open(to, self.schematic.stack.pointer);
        }
        let lines = self.stack_menu(ui, &g, &level, item);
        self.stack_run(lines);
        let lines = self.stack_add_browser(ui.ctx(), &g, &at, &level);
        self.stack_run(lines);
    }

    /// Runs one gesture's lines as one undo step (a linked wire moved to
    /// another input unlinks it there and links it here).
    pub(super) fn stack_run(&mut self, lines: Vec<String>) {
        let mark = self.editor.history_mark();
        for line in &lines {
            self.execute(line);
            if self.last_failure.is_some() {
                break;
            }
        }
        if self.editor.steps_since(mark) > 1 {
            operandi_core::command_exec::fold_steps(&mut self.editor, mark, "Move Mesh Link");
        }
        self.stack_leave_if_gone();
    }

    /// A level whose stack is gone (all of it frozen or deleted, here or
    /// in the list, or the item deleted) goes back out to the page it
    /// came from: there is nothing left to show (Sylvain, 2026-12-19).
    fn stack_leave_if_gone(&mut self) {
        let Some(item) = self.schematic.stack.item else {
            return;
        };
        let current = self.schematics.current();
        let on_level = self
            .schematics
            .get(current)
            .is_some_and(|s| s.domain == crate::nodes::schematic_instances::Domain::Stack);
        if on_level && stack_level::build(&self.editor, item).is_err() {
            self.schematic.stack.menu = None;
            self.execute(crate::nodes::schematic_editor::LEVEL_UP);
        }
    }

    pub(super) fn stack_event(
        &mut self,
        g: &StackGraph,
        level: &str,
        item: u64,
        event: CanvasEvent,
        lines: &mut Vec<String>,
    ) {
        match event {
            CanvasEvent::WireDropped { from, lifted, drop } => match (drop, lifted) {
                (WireDrop::Compatible { to } | WireDrop::Incompatible { to }, lifted) => {
                    // A linked wire taken off one item input and let go on
                    // another leaves the first (the chain just moves).
                    if let Some(old) = lifted.filter(|l| l.port != MESH && *l != to) {
                        lines.push(format!(
                            "operandi.graph.disconnect level:{level} from:{} to:{}",
                            address(&from),
                            address(&old)
                        ));
                    }
                    // A wire drawn from an input runs the other way.
                    let (a, b) = if from.side == Side::Input {
                        (to, from)
                    } else {
                        (from, to)
                    };
                    lines.push(format!(
                        "operandi.graph.connect level:{level} from:{} to:{}",
                        address(&a),
                        address(&b)
                    ));
                }
                (WireDrop::Empty, Some(at)) => lines.push(format!(
                    "operandi.graph.disconnect level:{level} from:{} to:{}",
                    address(&from),
                    address(&at)
                )),
                // NG-173: a chain wire let go on empty space adds a step
                // there.
                (WireDrop::Empty, None) => {
                    if let Some(after) = super::stack_add::after_for_wire(g, &from) {
                        self.stack_add_open(AddTo::After(after), self.schematic.stack.pointer);
                    }
                }
                _ => {}
            },
            CanvasEvent::BoxMoved { id, to } => {
                self.schematic.stack.drag = Some((id.0, Pos2::new(to[0], to[1])));
            }
            CanvasEvent::MoveEnded { id, to, end, .. } => {
                self.schematic.stack.drag = None;
                let onto = self.schematic.stack.drop_wire.take();
                if end == crate::node_canvas::events::MoveEnd::Finished {
                    lines.extend(super::stack_add::drop_lines(
                        g,
                        level,
                        &id.0,
                        Pos2::new(to[0], to[1]),
                        onto.as_deref(),
                    ));
                }
            }
            CanvasEvent::Clicked(hits) => {
                let state = &mut self.schematic.stack;
                state.selected.clear();
                // A wire alone under the click selects it (NG-456).
                state.selected_wire = hits.wire.filter(|_| hits.node.is_none());
                let Some(node) = hits.node else {
                    return;
                };
                let selected = &mut state.selected;
                selected.insert(node.0.clone());
                // NG-287: a step's row shows the mesh at that step.
                let row = match g.node(&node.0).map(|n| n.role) {
                    Some("step") => Some(format!("op:{item}:{}", &node.0[3..])),
                    Some("base") => Some(format!("op:{item}:base")),
                    _ => None,
                };
                if let Some(row) = row {
                    lines.push(format!("select.item item:{row}"));
                }
            }
            CanvasEvent::OpenLevel(id)
            | CanvasEvent::DoubleClicked(crate::node_canvas::geometry::Hits {
                node: Some(id),
                ..
            }) => {
                if let Some(other) =
                    id.0.strip_prefix("item:")
                        .and_then(|i| i.parse::<u64>().ok())
                {
                    lines.push(format!("operandi.graph.openLevel level:stack:{other}"));
                }
            }
            CanvasEvent::DeleteKey { .. } => {
                if let Some(w) = self
                    .schematic
                    .stack
                    .selected_wire
                    .take()
                    .and_then(|id| super::stack_add::wire(g, &id))
                {
                    lines.push(format!(
                        "operandi.graph.disconnect level:{level} from:{}.{} to:{}.{}",
                        w.from, w.from_port, w.to, w.to_port
                    ));
                }
                let keys: Vec<String> = self.schematic.stack.selected.iter().cloned().collect();
                if !keys.is_empty() {
                    lines.push(format!(
                        "operandi.graph.delete level:{level} nodes:{{{}}}",
                        keys.join(",")
                    ));
                    self.schematic.stack.selected.clear();
                }
            }
            // A node's menu on a node; on a chain wire or empty canvas the
            // Add browser opens straight away (NG-457, NG-458).
            CanvasEvent::ContextMenu { hits, page, screen } => match (hits.node, hits.wire) {
                (Some(n), _) => self.schematic.stack.menu = Some((Some(n.0), screen)),
                (None, Some(w)) if super::stack_add::chain_wire(g, &w) => {
                    self.stack_add_open(AddTo::Into(w), screen);
                }
                _ => self.stack_add_open(AddTo::At(page), screen),
            },
            _ => {}
        }
    }

    /// The Mesh Stack panel's Graph button: the Schematic, showing
    /// `item`'s stack level.
    pub(crate) fn stack_open_graph(&mut self, item: u64) {
        let docked = self.registry_panel_open(crate::panel_registry::PanelKind::Schematic);
        if !docked && !self.schematic.open {
            self.execute("operandi.rig.schematicView");
        }
        self.execute(&format!("operandi.graph.openLevel level:stack:{item}"));
    }

    /// The node of the Mesh Stack row selected on `item`, by key.
    fn stack_selected_row(&self, item: u64) -> Option<String> {
        let row = self.editor.meshop_row.filter(|r| r.item == item)?;
        Some(match row.op {
            Some(op) => stack_level::op_key(op),
            None => stack_level::BASE.to_owned(),
        })
    }
}

/// The page area Fit frames.
fn fit_bounds(model: &CanvasModel) -> Rect {
    let bounds = model.page_bounds(|_| true);
    if bounds.is_negative() {
        Rect::from_min_max(Pos2::ZERO, Pos2::ZERO)
    } else {
        bounds
    }
}
