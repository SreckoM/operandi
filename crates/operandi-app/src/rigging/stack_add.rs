//! Adding and moving steps on the Mesh Stack level (node graph plan 4.6;
//! spec NG-170..173, NG-457..462). Every edit runs the Mesh Stack's own
//! lines through `operandi_core::stack_steps`, so each is one undo step
//! and the Mesh Stack list follows:
//!
//! - **add at a point**: a right-click on empty canvas (on release), or
//!   Tab with no wire selected, opens the Add Mesh Operation browser; the
//!   step picked lands where the click was, unplugged (NG-457);
//! - **add into a link**: a right-click on a chain wire, or Tab with one
//!   selected, puts the step between the wire's two nodes; when the gap
//!   is too small the far node and everything past it move along by the
//!   room needed, in the same undo step (NG-458);
//! - **add from a wire**: a chain wire dropped on empty space adds right
//!   after (or before) the node it came from (NG-173);
//! - **move**: a box let go stays where it was put, saved with the stack
//!   (NG-459); where it sits never changes the stack order (NG-460). A
//!   step let go on a chain wire goes into the chain there (NG-461).

use super::stack_canvas::StackLevel;
use crate::node_canvas::model::{PortRef, Side};
use crate::*;
use eframe::egui::{Pos2, Rect};
use operandi_core::stack_level::{MESH, StackGraph, StackWire};
use operandi_core::stack_steps;

/// The Add browser's key for the stack level.
const STACK_ADD: &str = "stack-add";

/// Where the step picked in the Add browser goes.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum AddTo {
    /// Right after a chain node (None: the top of the stack).
    After(Option<String>),
    /// Unplugged, at this page point (NG-457).
    At(Pos2),
    /// Into the chain wire with this id (NG-458).
    Into(String),
}

/// A wire's id on the level: `from.port>to.port`, which stays the same
/// from frame to frame (a selected wire keeps its selection).
pub(crate) fn wire_id(w: &StackWire) -> String {
    format!("{}.{}>{}.{}", w.from, w.from_port, w.to, w.to_port)
}

/// The wire with id `id`.
pub(super) fn wire<'a>(g: &'a StackGraph, id: &str) -> Option<&'a StackWire> {
    g.wires.iter().find(|w| wire_id(w) == id)
}

/// Whether wire `id` is one of the chain's `mesh` wires.
pub(super) fn chain_wire(g: &StackGraph, id: &str) -> bool {
    wire(g, id).is_some_and(|w| w.to_port == MESH && w.from_port == MESH)
}

/// Where a step added from a wire dragged from `from` goes: `Some(after)`
/// (`after` None = the top of the stack), or `None` when the wire isn't
/// the chain's (NG-173).
pub(super) fn after_for_wire(g: &StackGraph, from: &PortRef) -> Option<Option<String>> {
    if from.port != MESH {
        return None;
    }
    let node = g.node(&from.node.0)?;
    match (from.side, node.role) {
        (Side::Output, "base" | "step") if !node.unplugged => Some(Some(node.key.clone())),
        (Side::Input, "result") => Some(None),
        // Right before a step: right after what feeds it.
        (Side::Input, "step") => g
            .wires
            .iter()
            .find(|w| w.to == node.key && w.to_port == MESH)
            .map(|w| Some(w.from.clone())),
        _ => None,
    }
}

/// The `graph.add` arguments that put a new step into chain wire `id`
/// (NG-458): after the wire's source, between its two boxes, and the
/// places of the boxes that move along to make room. `at` is every
/// node's place (`places` order) and `step` the room one box takes.
pub(super) fn insert_args(
    g: &StackGraph,
    at: &[Pos2],
    id: &str,
    step: f32,
) -> Option<(String, Pos2, Vec<String>)> {
    let w = wire(g, id)?;
    let place = |key: &str| g.nodes.iter().position(|n| n.key == key).map(|i| at[i]);
    let (a, b) = (place(&w.from)?, place(&w.to)?);
    let new = Pos2::new(a.x + step, a.y);
    let need = new.x + step - b.x;
    let mut moved = Vec::new();
    if need > 0. {
        for (n, p) in g.nodes.iter().zip(at) {
            if n.key != w.from && p.x >= b.x - 0.5 {
                moved.push(format!("{}@{}/{}", n.key, p.x + need, p.y));
            }
        }
    }
    Some((w.from.clone(), new, moved))
}

impl StackLevel {
    /// Where Tab adds: into the selected chain wire, else at the pointer.
    pub(super) fn tab_target(&self, g: &StackGraph) -> AddTo {
        match &self.selected_wire {
            Some(id) if chain_wire(g, id) => AddTo::Into(id.clone()),
            _ => AddTo::At(self.pointer_page),
        }
    }
}

impl Operandi {
    /// Opens the Add Mesh Operation browser at `screen`; the step picked
    /// goes where `to` says.
    pub(super) fn stack_add_open(&mut self, to: AddTo, screen: Pos2) {
        let (state, anchor) = self
            .add_browsers
            .entry(STACK_ADD)
            .or_insert_with(|| (Default::default(), Rect::NOTHING));
        state.open = true;
        state.opened();
        *anchor = Rect::from_min_size(screen, egui::Vec2::ZERO);
        self.schematic.stack.add_to = Some(to);
    }

    /// Shows the open Add browser; returns the picked step's lines.
    pub(super) fn stack_add_browser(
        &mut self,
        ctx: &egui::Context,
        g: &StackGraph,
        at: &[Pos2],
        level: &str,
    ) -> Vec<String> {
        let Some(to) = self.schematic.stack.add_to.clone() else {
            return Vec::new();
        };
        let mut catalog = crate::items::mesh_stack_ui::operator_catalog();
        let kinds = stack_steps::kinds();
        let addable = |id: &str| {
            kinds
                .as_array()
                .is_some_and(|k| k.iter().any(|k| k["kind"] == id))
        };
        catalog.entries.retain(|e| addable(&e.id));
        let picked = self.show_add_browser(ctx, STACK_ADD, "Add Mesh Operation", catalog);
        let open = self
            .add_browsers
            .get(STACK_ADD)
            .is_some_and(|(s, _)| s.open);
        if picked.is_some() || !open {
            self.schematic.stack.add_to = None;
            if let Some((state, _)) = self.add_browsers.get_mut(STACK_ADD) {
                state.close();
            }
        }
        let Some(kind) = picked else {
            return Vec::new();
        };
        self.schematic.stack.selected.clear();
        self.schematic.stack.selected_wire = None;
        add_line(g, at, level, &kind, &to).into_iter().collect()
    }
}

/// The `graph.add` line adding a step of `kind` where `to` says.
pub(super) fn add_line(
    g: &StackGraph,
    at: &[Pos2],
    level: &str,
    kind: &str,
    to: &AddTo,
) -> Option<String> {
    let head = format!("operandi.graph.add level:{level} kind:{kind}");
    Some(match to {
        AddTo::After(None) => head,
        AddTo::After(Some(a)) => format!("{head} after:{a}"),
        AddTo::At(p) => format!("{head} along:{} across:{}", p.x, p.y),
        AddTo::Into(id) => {
            let (after, p, moved) = insert_args(g, at, id, super::stack_canvas::STEP_X)?;
            let mut line = format!("{head} after:{after} along:{} across:{}", p.x, p.y);
            if !moved.is_empty() {
                line.push_str(&format!(" place:{{{}}}", moved.join(",")));
            }
            line
        }
    })
}

/// The lines for box `key` let go at `to` (page): it stays there
/// (NG-459); a step let go on chain wire `onto` also goes into the chain
/// there (NG-461).
pub(super) fn drop_lines(
    g: &StackGraph,
    level: &str,
    key: &str,
    to: Pos2,
    onto: Option<&str>,
) -> Vec<String> {
    let mut lines = vec![format!(
        "operandi.graph.place level:{level} nodes:{{{key}}} along:{{{}}} across:{{{}}}",
        to.x, to.y
    )];
    let into = onto
        .and_then(|id| wire(g, id))
        .filter(|w| w.from != key && w.to != key && w.to_port == MESH)
        .filter(|_| g.node(key).is_some_and(|n| n.role == "step"));
    if let Some(w) = into
        && let Ok((_, more)) = operandi_core::stack_level::move_before(g, key, &w.to)
    {
        lines.extend(more);
    }
    lines
}
