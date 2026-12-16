//! Moving nodes in and out of groups on the rig Schematic (node graph
//! plan 1.3, #1385; NG-218, NG-127b).
//!
//! A plain drag only moves a node: its frame grows to keep it. A Cmd
//! (Ctrl) drag takes it into the innermost open frame under its centre
//! when it's let go, or out to the top of the level, and straight across
//! from one group to another (Q47), in one undo step with the move. While
//! it's held the frames stay put, the frame it would enter gets an accent
//! border and "drop to move in", and the one it would leave a dashed
//! border and "drop to move out".

use super::schematic_canvas::RigModel;
use crate::node_canvas::canvas::BoxFrame;
use crate::node_canvas::gesture::Preview;
use crate::node_canvas::model::Display;
use crate::*;
use operandi_core::rigging::{graph_groups, graph_ports};

/// How far outside a frame its drop note sits, and its border widths, in
/// points.
const NOTE_GAP: f32 = 4.;
const ENTER_WIDTH: f32 = 2.;
const LEAVE_WIDTH: f32 = 1.5;
/// A dash and its gap on the leaving frame's border, in points.
const DASH: f32 = 6.;
const DASH_GAP: f32 = 4.;
/// The drop note's text size, in points (as the canvas's small labels).
const NOTE_SIZE: f32 = 12.;

/// Where node or group `key` goes when let go with its centre at `centre`
/// (page units): `Some(Some(g))` into group `g`, `Some(None)` to the top,
/// `None` when it stays in its group. Only open frames on the page count,
/// never `key`'s own frame or one inside it.
pub(super) fn drop_target(
    scene: &operandi_core::Scene,
    built: &RigModel,
    key: &str,
    centre: Pos2,
) -> Option<Option<u64>> {
    // Frames come outer first, so the last one holding the centre is the
    // innermost.
    let target = built
        .model
        .boxes
        .iter()
        .filter(|b| b.display == Display::Frame && !b.hidden)
        .filter(|b| b.page_rect().contains(centre))
        .filter_map(|b| graph_groups::parse_key(&b.id.0))
        .rfind(|g| {
            let own = graph_groups::group_key(*g) == key;
            let within = graph_groups::parse_key(key)
                .is_some_and(|me| graph_groups::inside(scene, &graph_groups::group_key(*g), me));
            !own && !within
        });
    (target != graph_groups::parent_of(scene, key)).then_some(target)
}

/// The nodes a drop moves: the dragged one and those that moved with it,
/// leaving out nodegraph port instances and what a moved group carries.
fn moved_keys(scene: &operandi_core::Scene, keys: &[String]) -> Vec<String> {
    let groups: Vec<u64> = keys
        .iter()
        .filter_map(|k| graph_groups::parse_key(k))
        .collect();
    keys.iter()
        .filter(|k| graph_ports::parse_key(k).is_none())
        .filter(|k| {
            !graph_groups::ancestors(scene, k)
                .iter()
                .any(|g| groups.contains(g))
        })
        .cloned()
        .collect()
}

/// The `groupMove` line for a Cmd-drop of `key` at `to` (its top-left
/// corner, page units) with `others` moving along, and the status.
pub(super) fn drop_line(
    scene: &operandi_core::Scene,
    built: &RigModel,
    key: &str,
    to: [f32; 2],
    others: &[String],
) -> Option<(String, String)> {
    let b = built.model.boxes.iter().find(|b| b.id.0 == key)?;
    let centre = pos2(to[0] + b.rect[2] / 2., to[1] + b.rect[3] / 2.);
    let target = drop_target(scene, built, key, centre)?;
    let mut keys = vec![key.to_owned()];
    keys.extend(others.iter().cloned());
    let keys = moved_keys(scene, &keys);
    if keys.is_empty() {
        return None;
    }
    let name = |g: u64| graph_groups::group(scene, g).map_or(String::new(), |g| g.name.clone());
    let (arg, status) = match target {
        Some(g) => (
            graph_groups::group_key(g),
            format!("Moved into {}", name(g)),
        ),
        None => {
            let from = graph_groups::parent_of(scene, key)
                .map(name)
                .unwrap_or_default();
            ("level".to_owned(), format!("Moved out of {from}"))
        }
    };
    let line = format!(
        "operandi.graph.groupMove nodes:{{{}}} group:{arg}",
        keys.join(",")
    );
    Some((line, status))
}

impl Operandi {
    /// NG-127b: the frames to light while a node is Cmd-dragged, from the
    /// canvas's drag as it was last frame.
    pub(super) fn schematic_group_feedback(&mut self, ui: &Ui, built: &RigModel) {
        let held = ui.input(|i| i.modifiers.command && !i.modifiers.shift);
        self.schematic.group_drop = None;
        let (true, Preview::Move { id, to }) = (held, self.schematic.canvas.preview()) else {
            return;
        };
        let scene = &self.editor.scene;
        let Some(b) = built.model.boxes.iter().find(|b| b.id == id) else {
            return;
        };
        let centre = pos2(to[0] + b.rect[2] / 2., to[1] + b.rect[3] / 2.);
        if let Some(target) = drop_target(scene, built, &id.0, centre) {
            self.schematic.group_drop = Some((target, graph_groups::parent_of(scene, &id.0)));
        }
    }
}

/// Lights frame `f` when a Cmd-drag would move a node into it (`enter`)
/// or out of it.
pub(super) fn paint_drop(ui: &Ui, f: &BoxFrame, enter: bool) {
    let visuals = ui.visuals();
    let r = f.rect;
    let (colour, note) = if enter {
        (visuals.selection.stroke.color, "drop to move in")
    } else {
        (visuals.warn_fg_color, "drop to move out")
    };
    if enter {
        f.painter
            .rect_stroke(r, 0., Stroke::new(ENTER_WIDTH, colour), StrokeKind::Middle);
    } else {
        let corners = [
            r.left_top(),
            r.right_top(),
            r.right_bottom(),
            r.left_bottom(),
            r.left_top(),
        ];
        f.painter.extend(egui::Shape::dashed_line(
            &corners,
            Stroke::new(LEAVE_WIDTH, colour),
            DASH,
            DASH_GAP,
        ));
    }
    f.painter.text(
        pos2(r.right(), r.top() - NOTE_GAP),
        Align2::RIGHT_BOTTOM,
        note,
        egui::FontId::proportional(NOTE_SIZE),
        colour,
    );
}
