//! Selecting on the rig Schematic (node graph 1.6, One Schematic step 5B;
//! spec NG-160..165, NG-184a, NG-200, NG-210, NG-210a): several nodes and
//! wires at once, box or lasso drags, the cut line, and moving or deleting
//! a whole selection as one undo step.
//!
//! Graph selection is the Schematic's own, kept for the session (NG-165).
//! An item's node also follows the scene: it is drawn selected while its
//! item is selected, and selecting it selects the item (SC-70, NG-164).
//! Selecting a rig piece changes nothing in the scene (NG-164, Q16).
use super::schematic_canvas::RigModel;
use super::schematic_ui::WireSelection;
use crate::node_canvas::events::{CanvasEvent, MoveEnd};
use crate::node_canvas::geometry::Hits;
use crate::node_canvas::marking::{CanvasTool, SelectOp};
use crate::node_canvas::model::BoxId;
use crate::*;
use operandi_core::schematic_pages::{PageId, PageView};

/// Marks the start of lines that run as one undo step; the text after it
/// names the step. Only `schematic_run` reads it.
pub(super) const FOLD_BEGIN: &str = "\u{1}fold:";
/// Marks the end of the lines `FOLD_BEGIN` started.
pub(super) const FOLD_END: &str = "\u{1}end";

/// `lines` as one undo step named `label` when there is more than one.
pub(super) fn folded(label: &str, lines: Vec<String>) -> Vec<String> {
    if lines.len() < 2 {
        return lines;
    }
    let mut out = Vec::with_capacity(lines.len() + 2);
    out.push(format!("{FOLD_BEGIN}{label}"));
    out.extend(lines);
    out.push(FOLD_END.into());
    out
}

/// The item a node key names (`item:<id>`).
fn item_of(key: &str) -> Option<u64> {
    key.strip_prefix("item:")?.parse().ok()
}

/// The `select.item` lines that apply `op` with `keys` to the scene's item
/// selection; none when no key is an item's (NG-164: pieces select nothing
/// in the scene).
fn item_lines(op: SelectOp, keys: &[String]) -> Vec<String> {
    let items: Vec<u64> = keys.iter().filter_map(|k| item_of(k)).collect();
    items
        .iter()
        .enumerate()
        .map(|(i, id)| match op {
            SelectOp::Replace if i == 0 => format!("select.item {id}"),
            SelectOp::Replace | SelectOp::Add => format!("select.item {id} mode:add"),
            SelectOp::Toggle => format!("select.item {id} mode:toggle"),
        })
        .collect()
}

impl Operandi {
    /// A replacing click or drag that picked no item: the scene items
    /// whose nodes are on this graph and still selected are dropped, so a
    /// click on empty space clears both the nodes and their items
    /// (NG-164). Items elsewhere in the scene keep their selection.
    fn schematic_drop_items(&self, built: &RigModel, op: SelectOp, keys: &[String]) -> Vec<String> {
        if op != SelectOp::Replace || keys.iter().any(|k| item_of(k).is_some()) {
            return vec![];
        }
        let selected = self.editor.scene.selected_items();
        built
            .model
            .boxes
            .iter()
            .filter_map(|b| item_of(&b.id.0))
            .filter(|id| selected.contains(id))
            .map(|id| format!("select.item {id} mode:remove"))
            .collect()
    }

    /// What a left-drag on empty space does on the Schematic now: the cut
    /// line once X was pressed (NG-184a), else Box or Lasso (NG-162).
    pub(super) fn schematic_tool(&self) -> CanvasTool {
        if self.schematic.cut_armed {
            CanvasTool::Cut
        } else if self.ui_preferences.graph_lasso {
            CanvasTool::Lasso
        } else {
            CanvasTool::Box
        }
    }

    /// `operandi.graph.tool value:box|lasso|cut`: Box and Lasso are the
    /// user's preference (NG-162); Cut arms the cut line for the next
    /// left-drag, and a second Cut disarms it (NG-184a).
    pub(crate) fn graph_tool_command(&mut self, rest: &str) {
        let value = rest.trim().trim_start_matches("value:").trim();
        match value {
            "box" | "lasso" => {
                self.schematic.cut_armed = false;
                self.ui_preferences.graph_lasso = value == "lasso";
                self.save_ui_preferences();
                self.status = format!("Schematic selection: {value}");
            }
            "cut" => {
                self.schematic.cut_armed = !self.schematic.cut_armed;
                self.status = if self.schematic.cut_armed {
                    "Drag across wires to cut them (X or Esc cancels)".into()
                } else {
                    "Cut cancelled".into()
                };
            }
            other => {
                self.status =
                    format!("operandi.graph.tool: value is box, lasso or cut, not \"{other}\"");
                self.last_failure = Some(self.status.clone());
            }
        }
    }

    /// The wire keys of canvas wire ids (kit driver wires have none).
    fn schematic_wire_keys(built: &RigModel, ids: &[String]) -> Vec<WireSelection> {
        ids.iter()
            .filter_map(|id| id.parse::<usize>().ok())
            .filter_map(|i| built.wire_key(i))
            .collect()
    }

    /// A click (NG-160): on its own it selects only what is under the
    /// pointer; Shift or Cmd adds or takes out the node and wire under it.
    pub(super) fn schematic_clicked(
        &mut self,
        hits: &Hits,
        built: &RigModel,
        mods: Modifiers,
        lines: &mut Vec<String>,
    ) {
        let node: Vec<String> = hits.node.iter().map(|b| b.0.clone()).collect();
        let wire = Self::schematic_wire_keys(built, &hits.wire.iter().cloned().collect::<Vec<_>>());
        // A click that adds toggles: Shift-click on a selected node takes
        // it out (NG-160).
        let op = match SelectOp::from_mods(mods) {
            SelectOp::Replace => SelectOp::Replace,
            _ => SelectOp::Toggle,
        };
        op.apply(&mut self.schematic.selected_nodes, &node);
        op.apply(&mut self.schematic.selected_wires, &wire);
        // Only a click on empty space drops the items (a click on a wire
        // or a piece keeps the scene as it is).
        let empty = hits.node.is_none() && hits.wire.is_none() && hits.port.is_none();
        let mut out = if empty {
            self.schematic_drop_items(built, op, &node)
        } else {
            vec![]
        };
        out.extend(item_lines(op, &node));
        lines.extend(folded("Select", out));
    }

    /// A box or lasso drag ended (NG-162).
    fn schematic_marked(
        &mut self,
        boxes: &[BoxId],
        wires: &[String],
        op: SelectOp,
        built: &RigModel,
        lines: &mut Vec<String>,
    ) {
        let keys: Vec<String> = boxes.iter().map(|b| b.0.clone()).collect();
        let wires = Self::schematic_wire_keys(built, wires);
        op.apply(&mut self.schematic.selected_nodes, &keys);
        op.apply(&mut self.schematic.selected_wires, &wires);
        let mut out = self.schematic_drop_items(built, op, &keys);
        out.extend(item_lines(op, &keys));
        lines.extend(folded("Select", out));
        let n = self.schematic.selected_nodes.len();
        let w = self.schematic.selected_wires.len();
        self.status = format!("Schematic: {n} node(s), {w} wire(s) selected");
    }

    /// The cut line ended (NG-184a): every wire it crossed is disconnected
    /// as one undo step, and the tool goes back to selecting.
    fn schematic_cut(&mut self, wires: &[String], built: &RigModel, lines: &mut Vec<String>) {
        self.schematic.cut_armed = false;
        let ids: Vec<usize> = wires.iter().filter_map(|id| id.parse().ok()).collect();
        // A stretch beside a group port keeps the port with its other side
        // (NG-127e): its own lines; the rest unwire their rig wire.
        let mut out: Vec<String> = vec![];
        let mut ported = 0;
        for i in &ids {
            if let Some(cut) = built.cut_lines(*i) {
                ported += 1;
                out.extend(cut.iter().cloned());
            }
        }
        let keys: Vec<WireSelection> = ids
            .iter()
            .filter(|i| built.cut_lines(**i).is_none())
            .filter_map(|i| built.wire_key(*i))
            .collect();
        if keys.is_empty() && ported == 0 {
            return;
        }
        for k in &keys {
            self.schematic.selected_wires.remove(k);
        }
        out.extend(keys.iter().map(unwire_line));
        let out = super::schematic_group_cuts::tidy(out);
        let n = keys.len() + ported;
        lines.extend(folded("Cut Wires", out));
        self.status = format!("Cut {n} wire{}", if n == 1 { "" } else { "s" });
    }

    /// Delete or Backspace (NG-200): the selected wires are disconnected;
    /// selected item nodes leave this page with their wires (the items
    /// stay) and every
    /// other selected node is deleted for good with all it holds
    /// (`schematic_delete.rs`), all as one undo step.
    pub(super) fn schematic_delete(
        &mut self,
        page: PageId,
        view: &PageView,
        lines: &mut Vec<String>,
    ) {
        let mut wires = std::mem::take(&mut self.schematic.selected_wires);
        let picked = std::mem::take(&mut self.schematic.selected_nodes);
        // Selected nodegraph port instances (NG-69, NG-189).
        let port_keys: Vec<String> = picked
            .iter()
            .filter(|k| operandi_core::rigging::graph_ports::parse_key(k).is_some())
            .cloned()
            .collect();
        let ports = self.schematic_port_delete_lines(view, &port_keys);
        let nodes: Vec<String> = picked
            .into_iter()
            .filter(|k| view.positions.contains_key(k))
            .collect();
        let plan = super::schematic_delete::plan(&self.editor.scene, page, &nodes);
        wires.extend(super::schematic_delete::item_wires(
            &plan,
            &view.schematic.wires,
        ));
        let mut out: Vec<String> = wires.iter().map(unwire_line).collect();
        let mut status = vec![];
        if !ports.is_empty() {
            out.extend(ports);
            status.push(format!(
                "deleted {} nodegraph port instance(s)",
                port_keys.len()
            ));
        }
        if !wires.is_empty() {
            status.push(format!("deleted {} wire(s)", wires.len()));
        }
        if !plan.off_page.is_empty() {
            let remove = format!(
                "operandi.rig.schematicRemove workspace:{{ws}} nodes:{{{}}}",
                plan.off_page.join(",")
            );
            self.schematic_on_page(page, view, remove, &mut out);
        }
        if !plan.off_page.is_empty() {
            status.push(format!(
                "took {} item node(s) off this page; the items stay in the scene",
                plan.off_page.len()
            ));
        }
        out.extend(plan.lines());
        if !plan.pieces.is_empty() {
            status.push(format!("deleted {} rig piece(s)", plan.pieces.len()));
        }
        if !plan.groups.is_empty() {
            status.push(format!("deleted {} group(s)", plan.groups.len()));
        }
        if status.is_empty() {
            return;
        }
        let mut text = status.join("; ");
        text[..1].make_ascii_uppercase();
        self.status = text;
        lines.extend(folded("Delete", out));
    }

    /// Selection, cut and group-move events; true for an event handled
    /// here.
    pub(super) fn schematic_select_event(
        &mut self,
        event: &CanvasEvent,
        built: &RigModel,
        moved_with: &mut Vec<(String, [f32; 2])>,
        lines: &mut Vec<String>,
    ) -> bool {
        match event {
            CanvasEvent::Marked { boxes, wires, op } => {
                self.schematic_marked(boxes, wires, *op, built, lines);
            }
            CanvasEvent::Cut { wires } => self.schematic_cut(wires, built, lines),
            CanvasEvent::MovedWith {
                boxes,
                end: MoveEnd::Finished,
            } => {
                moved_with.extend(boxes.iter().map(|(id, _, to)| (id.0.clone(), *to)));
            }
            CanvasEvent::MovedWith { .. } => {}
            _ => return false,
        }
        true
    }
}

pub(super) fn unwire_line((piece, port): &WireSelection) -> String {
    format!("operandi.rig.unwire piece:{piece} port:{{{port}}}")
}

impl Operandi {
    /// The toolbar's selection controls (NG-162, NG-184a, NG-200): the
    /// Box / Lasso switch, Cut, and Delete when something is selected.
    pub(super) fn schematic_select_buttons(&mut self, ui: &mut Ui, lines: &mut Vec<String>) {
        let lasso = self.ui_preferences.graph_lasso;
        ui.label("Select:");
        for (on, name, value) in [(!lasso, "Box", "box"), (lasso, "Lasso", "lasso")] {
            if ui
                .selectable_label(on, name)
                .on_hover_text(format!(
                    "Left-drag on empty space selects with a {value}\noperandi.graph.tool value:{value}"
                ))
                .clicked()
            {
                lines.push(format!("operandi.graph.tool value:{value}"));
            }
        }
        if ui
            .selectable_label(self.schematic.cut_armed, "Cut")
            .on_hover_text(
                "Drag across wires to cut them (X; middle-drag cuts too)\noperandi.graph.tool value:cut",
            )
            .clicked()
        {
            lines.push("operandi.graph.tool value:cut".into());
        }
        let selected = self.schematic.selected_nodes.len() + self.schematic.selected_wires.len();
        if selected > 0
            && ui
                .button("Delete")
                .on_hover_text(
                    "Disconnect the selected wires and take the selected nodes off this page (Delete)",
                )
                .clicked()
        {
            self.schematic.delete_requested = true;
        }
    }
}
