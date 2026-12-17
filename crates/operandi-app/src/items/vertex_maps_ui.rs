//! The Vertex Maps panel (#147): every vertex map of the active mesh as a
//! list, one group per kind (Weight, UV, Morph, Color, Normal, Other),
//! built on the shared tree list (UI bible §10, UIC-130).
//!
//! - A click selects a map. A weight map becomes the selected weight map
//!   (`SelectWeightMap`, what Vertex Map falloffs and weight tools read); a
//!   UV map becomes the current UV map, as in the UV Maps panel.
//! - A double-click on a UV map opens the UV Editor on it (UIC-207).
//! - Rename (click-pause-click or the menu, UIC-39) and Delete run the
//!   Statistics panel's commands (`operandi.statistics.rename` / `.delete`
//!   with a `vertices.map:` row), so the History, macros and scripts see
//!   the same lines.
//! - Maps list in their kept order (VMO-01: the file's order, or where a
//!   person moved them). Dragging a map up or down within its group, or
//!   the menu's Move Up / Move Down, runs `operandi.statistics.move`
//!   (VMO-04, UIC-143); the order is undoable and saved with the scene.
use crate::controls::unavailable::Gate;
use crate::tree_list::{self, Cell, ClickHow, Column, RowIcon, Selected, TreeEvent, TreeHooks};
use crate::tree_list::{DropAt, TreeRow, TreeSpec};
use crate::*;
use operandi_core::statistics::{MapKind, Row};
use operandi_core::uv_maps::{UvMapEdit, current_map};
use operandi_core::vertex_map_order::ordered_map_names;
use std::collections::BTreeSet;

/// The panel's view state (not part of the document, not undone).
#[derive(Default)]
pub(crate) struct VertexMapsPanel {
    pub tree: tree_list::TreeState<usize>,
    /// Kinds whose group is closed.
    pub closed: BTreeSet<MapKind>,
    /// Maps picked in the list, beyond the selected weight and UV maps.
    pub picked: Vec<(MapKind, String)>,
}

/// One line of the list: a kind's group, or a map in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Entry {
    Group(MapKind),
    Map(MapKind, String),
}

/// A kind's group name.
pub(crate) fn group_name(kind: MapKind) -> String {
    format!("{} Maps", kind.label())
}

/// The list's lines for `mesh`, in kind order (MapKind::ALL) and kept
/// order within a kind (VMO-01); a closed group shows no maps. Kinds the mesh has
/// no map of are left out.
pub(crate) fn entries(
    mesh: Option<&operandi_core::Mesh>,
    closed: &BTreeSet<MapKind>,
) -> Vec<Entry> {
    let Some(mesh) = mesh else {
        return Vec::new();
    };
    let maps = ordered_map_names(mesh);
    let mut out = Vec::new();
    for kind in MapKind::ALL {
        let names: Vec<&String> = maps
            .iter()
            .filter(|(k, _)| *k == kind)
            .map(|(_, n)| n)
            .collect();
        if names.is_empty() {
            continue;
        }
        out.push(Entry::Group(kind));
        if !closed.contains(&kind) {
            out.extend(names.into_iter().map(|n| Entry::Map(kind, n.clone())));
        }
    }
    out
}

fn spec() -> TreeSpec {
    TreeSpec {
        id: "vertex-maps-tree",
        columns: vec![Column::name()],
        own_search: false,
        last_fills: false,
    }
}

/// The list's right-click menu: Rename and Delete on a map.
struct Hooks<'a> {
    app: &'a mut Operandi,
    entries: Vec<Entry>,
}

impl TreeHooks<usize> for Hooks<'_> {
    fn has_row_menu(&self, key: usize) -> bool {
        self.app.editor.session.live.is_none()
            && matches!(self.entries.get(key), Some(Entry::Map(..)))
    }
    fn row_menu(&mut self, ui: &mut Ui, key: usize, rename: &mut dyn FnMut()) {
        self.app.menu_owned_input = true;
        let Some(Entry::Map(kind, name)) = self.entries.get(key).cloned() else {
            return;
        };
        if ui.button("Rename…").clicked() {
            rename();
            ui.close();
        }
        // VMO-04: one place up or down among the kind's maps; greyed with
        // the reason at either end (UIC-07 via unavailable::Gate).
        let (place, count) = place_in_kind(&self.entries, key);
        let up = place.checked_sub(1);
        let down = Some(place + 1).filter(|&p| p < count);
        for (label, tip, to, why) in [
            (
                "Move Up",
                "Move this map one place up in its list",
                up,
                "Already first",
            ),
            (
                "Move Down",
                "Move this map one place down in its list",
                down,
                "Already last",
            ),
        ] {
            let gate = crate::controls::unavailable::unless(to.is_some(), why);
            if ui
                .gated(gate, egui::Button::new(label))
                .on_hover_text(tip)
                .clicked()
            {
                if let Some(to) = to {
                    self.app.move_vertex_map(kind, &name, to);
                }
                ui.close();
            }
        }
        if ui
            .button("Delete")
            .on_hover_text("Remove this map from the mesh; its points stay")
            .clicked()
        {
            let row = Row::VertexMap(kind, name);
            self.app
                .execute(&format!("operandi.statistics.delete row:{{{row}}}"));
            ui.close();
        }
    }
}

impl Operandi {
    /// The Vertex Maps panel's body.
    pub(crate) fn vertex_maps_panel(&mut self, ui: &mut Ui, _area: Rect) {
        let idle = self.editor.session.live.is_none();
        let mut panel = std::mem::take(&mut self.vertex_maps);
        let mesh = self.editor.scene.active().filter(|i| i.is_mesh());
        let list = entries(mesh.map(|i| &*i.mesh), &panel.closed);
        // Picks of maps that are gone (deleted, renamed, another mesh)
        // drop out; a closed group's picks stay.
        let all = entries(mesh.map(|i| &*i.mesh), &BTreeSet::new());
        panel
            .picked
            .retain(|p| all.contains(&Entry::Map(p.0, p.1.clone())));
        let current_uv = mesh.and_then(|i| current_map(&i.mesh));
        let weight = self.editor.selected_weight_map.clone();
        if mesh.is_none() {
            ui.weak("Select a mesh to see its vertex maps");
        } else if list.is_empty() {
            ui.weak("This mesh has no vertex maps");
        }
        tree_list::tool_row(ui, &mut panel.tree, true, |_, _| {});
        let rows: Vec<TreeRow<usize>> = list
            .iter()
            .enumerate()
            .map(|(k, entry)| match entry {
                Entry::Group(kind) => {
                    let mut row = TreeRow::new(k, 0, group_name(*kind), 1);
                    row.icon = RowIcon::Icon(crate::icons::Icon::TreeFolder);
                    row.disclosure = Some(!panel.closed.contains(kind));
                    row.draggable = false;
                    row.cells = vec![Cell::Empty];
                    row
                }
                Entry::Map(kind, name) => {
                    let mut row = TreeRow::new(k, 1, name.clone(), 1);
                    if *kind == MapKind::Uv {
                        row.icon = RowIcon::Icon(crate::icons::Icon::TreeUvMap);
                    }
                    let current = match kind {
                        MapKind::Weight => weight.as_deref() == Some(name.as_str()),
                        MapKind::Uv => current_uv.as_deref() == Some(name.as_str()),
                        _ => false,
                    };
                    row.selected = if current {
                        Selected::Primary
                    } else if panel.picked.contains(&(*kind, name.clone())) {
                        Selected::Yes
                    } else {
                        Selected::No
                    };
                    row.renamable = idle;
                    // VMO-04 / UIC-143: drag within the group to reorder.
                    row.draggable = idle;
                    row.tip = Some(format!("{} map {name}", kind.label()));
                    row.cells = vec![Cell::Empty];
                    row
                }
            })
            .collect();
        let mut editors = std::mem::take(&mut self.text_editors);
        let mut hooks = Hooks {
            app: self,
            entries: list.clone(),
        };
        let events = tree_list::show(
            ui,
            &spec(),
            &mut panel.tree,
            &rows,
            &mut hooks,
            &mut editors,
        );
        self.text_editors = editors;
        for event in events {
            self.vertex_maps_event(&mut panel, &list, event);
        }
        self.vertex_maps = panel;
    }

    pub(crate) fn vertex_maps_event(
        &mut self,
        panel: &mut VertexMapsPanel,
        list: &[Entry],
        event: TreeEvent<usize>,
    ) {
        match event {
            TreeEvent::Disclosure { key, .. } => {
                if let Some(Entry::Group(kind)) = list.get(key)
                    && !panel.closed.remove(kind)
                {
                    panel.closed.insert(*kind);
                }
            }
            TreeEvent::Click { key, how } => {
                let Some(Entry::Map(kind, name)) = list.get(key).cloned() else {
                    return;
                };
                let picked = (kind, name.clone());
                match how {
                    ClickHow::Toggle => {
                        if !panel.picked.contains(&picked) {
                            panel.picked.push(picked);
                        } else {
                            panel.picked.retain(|p| *p != picked);
                            return;
                        }
                    }
                    ClickHow::Range => {
                        if !panel.picked.contains(&picked) {
                            panel.picked.push(picked);
                        }
                    }
                    ClickHow::Only => panel.picked = vec![picked],
                }
                self.select_vertex_map(kind, &name);
            }
            // UIC-207: a double-click on a UV map opens the UV Editor on it.
            TreeEvent::DoubleClick(key) => {
                if let Some(Entry::Map(MapKind::Uv, name)) = list.get(key) {
                    self.select_vertex_map(MapKind::Uv, name);
                    self.open_uv_editor();
                }
            }
            TreeEvent::Rename { key, name } => {
                let Some(Entry::Map(kind, from)) = list.get(key).cloned() else {
                    return;
                };
                let name = name.trim();
                if name.is_empty() || name == from {
                    return;
                }
                let row = Row::VertexMap(kind, from);
                self.execute(&format!(
                    "operandi.statistics.rename row:{{{row}}} name:{{{name}}}"
                ));
            }
            TreeEvent::Drop { keys, at, .. } => {
                if let [key] = keys[..]
                    && let Some((kind, name, to)) = drop_place(list, key, &at)
                {
                    self.move_vertex_map(kind, &name, to);
                }
            }
            _ => {}
        }
    }

    /// Runs `operandi.statistics.move` for one map (VMO-04).
    pub(crate) fn move_vertex_map(&mut self, kind: MapKind, name: &str, to: usize) {
        let row = Row::VertexMap(kind, name.to_owned());
        self.execute(&format!(
            "operandi.statistics.move row:{{{row}}} index:{to}"
        ));
    }

    /// Makes a weight map the selected one, or a UV map the current one;
    /// other kinds have no editor-wide choice and are only picked.
    pub(crate) fn select_vertex_map(&mut self, kind: MapKind, name: &str) {
        match kind {
            MapKind::Weight => self.run(Command::SelectWeightMap(Some(name.to_owned()))),
            MapKind::Uv => self.run(Command::UvMap(UvMapEdit::Select(name.to_owned()))),
            _ => {}
        }
    }
}

/// The map at `key`'s place among its kind's maps, and how many there are.
fn place_in_kind(list: &[Entry], key: usize) -> (usize, usize) {
    let Some(Entry::Map(kind, _)) = list.get(key) else {
        return (0, 0);
    };
    let same = |e: &Entry| matches!(e, Entry::Map(k, _) if k == kind);
    let place = list[..key].iter().filter(|e| same(e)).count();
    (place, list.iter().filter(|e| same(e)).count())
}

/// Where a map dragged from `key` lands: its kind, name and new place
/// among its kind's maps (`operandi.statistics.move`'s index). `None` for
/// a drop outside its own group or one that leaves it where it was.
pub(crate) fn drop_place(
    list: &[Entry],
    key: usize,
    at: &DropAt<usize>,
) -> Option<(MapKind, String, usize)> {
    let Some(Entry::Map(kind, name)) = list.get(key) else {
        return None;
    };
    let (target, after) = match at {
        DropAt::Before(k) => (*k, false),
        DropAt::After(k) | DropAt::On(k) => (*k, true),
        DropAt::End => return None,
    };
    if !matches!(list.get(target), Some(Entry::Map(k, _)) if k == kind) {
        return None;
    }
    let (from, _) = place_in_kind(list, key);
    let (onto, _) = place_in_kind(list, target);
    // The move takes the map out first, so places after it shift up.
    let to = match (after, from < onto) {
        (false, true) => onto - 1,
        (false, false) => onto,
        (true, true) => onto,
        (true, false) => onto + 1,
    };
    (to != from).then(|| (*kind, name.clone(), to))
}
