//! What Delete does to selected nodes (Sylvain, 2026-12-17): a node that
//! references an item leaves the current page only, with the wires it
//! has, and the item stays in the scene; any other node is deleted for
//! good with all it holds: a rig piece is removed from the rig, a group
//! goes with everything inside it (its pieces deleted, its groups
//! ungrouped, its items off the page).

use std::collections::BTreeSet;

use operandi_core::Scene;
use operandi_core::rig_schematic::{Wire, driver_projection};
use operandi_core::rigging::graph_groups;
use operandi_core::schematic_pages::PageId;

use super::schematic_ui::WireSelection;

/// The lines Delete runs for `nodes`, and what it did.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct NodeDelete {
    /// Item nodes to take off the current page (the items stay).
    pub off_page: Vec<String>,
    /// Every selected item node, whose wires Delete removes (on the
    /// Unplaced page too, where the node itself can't be taken off).
    pub items: Vec<String>,
    /// Groups to dissolve, innermost first.
    pub groups: Vec<u64>,
    /// Rig pieces to delete.
    pub pieces: Vec<u64>,
}

/// The groups `id` holds at any depth, and itself, innermost first.
fn nested(scene: &Scene, id: u64) -> Vec<u64> {
    let mut all: Vec<u64> = graph_groups::groups(scene)
        .iter()
        .filter(|g| {
            g.id == id
                || graph_groups::ancestors(scene, &graph_groups::group_key(g.id)).contains(&id)
        })
        .map(|g| g.id)
        .collect();
    let depth = |g: &u64| graph_groups::ancestors(scene, &graph_groups::group_key(*g)).len();
    all.sort_by_key(|g| std::cmp::Reverse(depth(g)));
    all
}

/// Sorts `nodes` into what Delete takes off the page and what it deletes.
pub(crate) fn plan(scene: &Scene, page: PageId, nodes: &[String]) -> NodeDelete {
    let mut out = NodeDelete::default();
    let mut keys: Vec<String> = vec![];
    for k in nodes {
        match graph_groups::parse_key(k) {
            Some(id) => {
                for g in nested(scene, id) {
                    if !out.groups.contains(&g) {
                        out.groups.push(g);
                        if let Some(group) = graph_groups::group(scene, g) {
                            keys.extend(group.members.iter().cloned());
                        }
                    }
                }
            }
            None => keys.push(k.clone()),
        }
    }
    let mut seen = BTreeSet::new();
    for k in keys.into_iter().filter(|k| seen.insert(k.clone())) {
        if let Some(id) = k.strip_prefix("piece:").and_then(|id| id.parse().ok()) {
            out.pieces.push(id);
            continue;
        }
        out.items.push(k.clone());
        // The Unplaced page shows pieces with their items; taking an item
        // off it would only save it as a new page.
        if page != PageId::Unplaced {
            out.off_page.push(k);
        }
    }
    out
}

/// The wires Delete removes with the item nodes in `plan`: every wire to
/// or from them on the page, except locked ones (Q5) and those of pieces
/// deleted anyway.
pub(crate) fn item_wires(plan: &NodeDelete, wires: &[Wire]) -> Vec<WireSelection> {
    let mut out: Vec<WireSelection> = vec![];
    for w in wires {
        let touches = plan.items.iter().any(|k| *k == w.from || *k == w.to);
        if !touches || w.locked || plan.pieces.contains(&w.piece) {
            continue;
        }
        if let Some(key) = wire_selection(w)
            && !out.contains(&key)
        {
            out.push(key);
        }
    }
    out
}

/// What selecting rig wire `w` selects: its piece and the port deleting
/// it edits; `None` for a kit driver's wire, which selects nothing.
pub(crate) fn wire_selection(w: &Wire) -> Option<WireSelection> {
    let kit =
        driver_projection::parse(&w.from).is_some() || driver_projection::parse(&w.to).is_some();
    let port = if w.from.starts_with("piece:") {
        "out".to_owned()
    } else {
        w.to_port.clone()
    };
    (!kit).then_some((w.piece, port))
}

impl NodeDelete {
    /// The command lines, groups first so no group names a deleted piece;
    /// the page removal comes back separately (it needs the page saved).
    pub(crate) fn lines(&self) -> Vec<String> {
        let mut out: Vec<String> = self
            .groups
            .iter()
            .map(|g| format!("operandi.graph.ungroup group:{g}"))
            .collect();
        out.extend(
            self.pieces
                .iter()
                .map(|p| format!("operandi.rig.remove piece:{p}")),
        );
        out
    }
}
