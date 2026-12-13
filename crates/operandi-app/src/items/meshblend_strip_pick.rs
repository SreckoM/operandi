//! MeshBlend strip picking (#114, MeshBlend brief Part A): with **Pick
//! Strips** on, the pointer picks whole strips of the selected MeshBlend
//! Item's result in any 3D view, and the **MeshBlend Strips** list and
//! the viewport share one strip selection.
//!
//! The selection is UI state (Q3): kept by stable strip id, not saved and
//! not undone. It belongs to one MeshBlend Item and is dropped, with Pick
//! Strips, when that item stops being the selected one (Q1).
//!
//! Picking reads the drawn result, not the document's Base Mesh (which is
//! empty for a MeshBlend Item), through a small surface of that one item.
//! A result polygon becomes a strip through the op's last run
//! (`meshblend::op::last_polygon_strips`); while the drawn result and that
//! run disagree (a rebuild in flight, or ops above that change the
//! polygons) nothing picks, rather than the wrong strip.
use crate::camera::Camera;
use crate::picking::Surface;
use crate::tree_list::ClickHow;
use eframe::egui::{Color32, Modifiers, Pos2, Rect};
use operandi_core::Scene;
use operandi_core::meshblend::op::{last_corner_strips, last_polygon_strips, last_strips};
use std::sync::Arc;

/// How far apart (points) two presses may be and still double-click.
const DOUBLE_CLICK_DISTANCE: f32 = 6.;

#[derive(Default)]
pub(crate) struct StripPick {
    /// The MeshBlend Item this selection belongs to: the selected one.
    item: Option<u64>,
    /// Pick Strips (Q1): clicks in the viewport pick strips.
    pub(crate) picking: bool,
    /// Selected strip ids in the order picked; the first is the primary
    /// (UIC-34).
    pub(crate) selected: Vec<String>,
    /// The list's Shift+click anchor (UIC-31).
    anchor: Option<String>,
    /// A strip picked in the viewport whose list row should scroll into
    /// view (A-2); taken by the panel.
    pub(crate) reveal: Option<String>,
    /// The last viewport press, for a double-click (A-4).
    last_press: Option<(f64, Pos2)>,
    /// The picking surface of the drawn result, kept while it is the same.
    surface: std::cell::RefCell<Option<(operandi_core::Item, glam::DMat4, Arc<Surface>)>>,
}

/// The op values of `item`'s MeshBlend op, if it is a MeshBlend Item.
fn values(scene: &Scene, item: u64) -> Option<serde_json::Value> {
    operandi_core::meshblend::recipe_of(scene, item)?;
    let op = scene.item(item)?.mesh_stack.as_ref()?.ops.first()?;
    Some(op.kind.values())
}

impl StripPick {
    /// Once a frame: follows the selected item (Q1) and drops strips that
    /// are gone (A-8). An id that comes back later isn't reselected.
    pub(crate) fn sync(&mut self, scene: &Scene) {
        let now = scene.selection.item.filter(|&i| values(scene, i).is_some());
        if now != self.item {
            *self = Self {
                item: now,
                ..Default::default()
            };
            return;
        }
        let Some(item) = now else {
            return;
        };
        // Only against a finished run of these values: while a strip edit
        // is still rebuilding, its strips aren't known yet.
        if let Some(v) = values(scene, item)
            && last_polygon_strips(&v).is_some()
        {
            let ids: Vec<String> = last_strips(&v).into_iter().map(|s| s.id).collect();
            self.selected.retain(|s| ids.contains(s));
            if self.anchor.as_ref().is_some_and(|a| !ids.contains(a)) {
                self.anchor = None;
            }
        }
    }

    /// The MeshBlend Item strip picking works on.
    pub(crate) fn item(&self) -> Option<u64> {
        self.item
    }

    pub(crate) fn is_selected(&self, id: &str) -> bool {
        self.selected.iter().any(|s| s == id)
    }

    /// The strip of `display`'s MeshBlend Item under `p`, by id. Corner
    /// patches and surface polygons are no strip (A-9, A-10).
    pub(crate) fn strip_at(
        &self,
        display: &Scene,
        document: &Scene,
        camera: &Camera,
        p: Pos2,
        r: Rect,
    ) -> Option<String> {
        let item = self.item?;
        let shown = display.item(item)?;
        let matrix = display.world_matrix(item).ok()?;
        let surface = {
            let mut cache = self.surface.borrow_mut();
            match &*cache {
                Some((i, m, s)) if i == shown && *m == matrix => s.clone(),
                _ => {
                    let s = Arc::new(Surface::of_item(display, item));
                    *cache = Some((shown.clone(), matrix, s.clone()));
                    s
                }
            }
        };
        let (_, face, _) = surface.pick(camera, p, r)?;
        strip_of(document, shown.mesh.faces.len(), item, face as usize)
    }

    /// A viewport click on `hit` (A-2, A-3, A-5): Shift adds, Ctrl (or
    /// Cmd) toggles, a plain click picks it alone; on nothing, a plain
    /// click clears.
    pub(crate) fn click(&mut self, hit: Option<String>, mods: Modifiers) {
        let toggle = mods.ctrl || mods.command || mods.mac_cmd;
        match hit {
            Some(id) if toggle => {
                if let Some(i) = self.selected.iter().position(|s| *s == id) {
                    self.selected.remove(i);
                } else {
                    self.selected.push(id.clone());
                }
                self.anchor = Some(id);
            }
            Some(id) if mods.shift => {
                if !self.is_selected(&id) {
                    self.selected.push(id.clone());
                }
                self.anchor = Some(id);
            }
            Some(id) => {
                self.selected = vec![id.clone()];
                self.anchor = Some(id);
            }
            None if !(toggle || mods.shift) => {
                self.selected.clear();
                self.anchor = None;
            }
            None => {}
        }
    }

    /// A click on a strip row in the list (A-6; UIC-30..32), `order` being
    /// the rows as shown.
    pub(crate) fn click_row(&mut self, order: &[String], id: &str, how: ClickHow) {
        match how {
            ClickHow::Range => {
                let from = self
                    .anchor
                    .as_ref()
                    .and_then(|a| order.iter().position(|k| k == a));
                let to = order.iter().position(|k| k == id);
                if let (Some(a), Some(b)) = (from, to) {
                    self.selected = if a <= b {
                        order[a..=b].to_vec()
                    } else {
                        order[b..=a].iter().rev().cloned().collect()
                    };
                    return;
                }
                self.selected = vec![id.to_string()];
                self.anchor = Some(id.to_string());
            }
            ClickHow::Toggle => self.click(Some(id.to_string()), Modifiers::CTRL),
            ClickHow::Only => self.click(Some(id.to_string()), Modifiers::NONE),
        }
    }

    /// Every strip of the item (A-4), in list order.
    pub(crate) fn select_all(&mut self, scene: &Scene) {
        if let Some(v) = self.item.and_then(|i| values(scene, i)) {
            self.selected = last_strips(&v).into_iter().map(|s| s.id).collect();
            self.anchor = self.selected.first().cloned();
        }
    }

    /// Whether a press at `p` at `time` is the second of a double-click;
    /// records it as a possible first otherwise.
    pub(crate) fn double_click(&mut self, p: Pos2, time: f64, delay: f64) -> bool {
        match self.last_press.take() {
            Some((t, at)) if time - t <= delay && at.distance(p) <= DOUBLE_CLICK_DISTANCE => true,
            _ => {
                self.last_press = Some((time, p));
                false
            }
        }
    }

    /// The result polygons to highlight, with their colours: the selected
    /// strips in the selection colour, the hovered one in the rollover
    /// colour (A-1, A-6), and a corner patch in the selection colour when
    /// every strip it joins is selected. Empty when the drawn result and
    /// the last run disagree.
    pub(crate) fn marks(
        &self,
        display: &Scene,
        document: &Scene,
        hover: Option<&str>,
    ) -> Vec<(usize, Color32)> {
        let Some(item) = self.item else {
            return Vec::new();
        };
        if self.selected.is_empty() && hover.is_none() {
            return Vec::new();
        }
        let Some(shown) = display.item(item) else {
            return Vec::new();
        };
        let Some(v) = values(document, item) else {
            return Vec::new();
        };
        let Some(per) = last_polygon_strips(&v).filter(|p| p.len() == shown.mesh.faces.len())
        else {
            return Vec::new();
        };
        let strips = last_strips(&v);
        // A corner patch shows selected once every strip it joins is
        // selected (Sylvain, 2026-11-30); it never shows the hover, and
        // picking still passes over it (A-10).
        let corners = last_corner_strips(&v, &shown.mesh);
        let all_selected = |joins: &[u32]| {
            !joins.is_empty()
                && joins.iter().all(|&j| {
                    strips
                        .get(j as usize)
                        .is_some_and(|s| self.is_selected(&s.id))
                })
        };
        let mut out = Vec::new();
        for (face, s) in per.iter().enumerate() {
            let Some(id) = s.and_then(|s| strips.get(s as usize)).map(|s| &s.id) else {
                if corners.as_ref().is_some_and(|c| all_selected(&c[face])) {
                    out.push((face, crate::theme::viewport::selection()));
                }
                continue;
            };
            if hover == Some(id.as_str()) {
                out.push((face, crate::theme::viewport::rollover()));
            } else if self.is_selected(id) {
                out.push((face, crate::theme::viewport::selection()));
            }
        }
        out
    }
}

/// The strip id of polygon `face` of item `item`'s drawn result, which has
/// `faces` polygons; `None` unless the op's last run made that result.
fn strip_of(document: &Scene, faces: usize, item: u64, face: usize) -> Option<String> {
    let v = values(document, item)?;
    let per = last_polygon_strips(&v).filter(|p| p.len() == faces)?;
    let index = (*per.get(face)?)? as usize;
    last_strips(&v).get(index).map(|s| s.id.clone())
}

/// One frame's strip highlights in a view: the item Pick Strips works on
/// and its result polygons' colours (selected strips, and the hovered one).
#[derive(Default)]
pub(crate) struct StripMarks {
    pub item: Option<u64>,
    pub marks: std::collections::HashMap<usize, Color32>,
    /// A Rig Clay region may span several meshes.
    pub clay: std::collections::BTreeMap<u64, std::collections::HashMap<usize, Color32>>,
    /// MSS-90: a picked selection row's edges (point pairs) and points on
    /// `item`, drawn in `line_colour`; its polygons are in `marks`.
    pub edges: Vec<(u32, u32)>,
    pub points: Vec<u32>,
    pub line_colour: Color32,
}

impl StripMarks {
    /// The marked polygons on this mesh.
    pub(crate) fn faces(&self, item: u64) -> Option<&std::collections::HashMap<usize, Color32>> {
        if self.item == Some(item) && !self.marks.is_empty() {
            Some(&self.marks)
        } else {
            self.clay.get(&item)
        }
    }

    /// The colour of `face` of `item`, if it is marked.
    pub(crate) fn of(&self, item: u64, face: usize) -> Option<Color32> {
        self.faces(item)?.get(&face).copied()
    }
}

impl crate::Operandi {
    /// The strips a view highlights this frame: the selected strips, and
    /// with Pick Strips on the whole strip under the pointer (A-1, A-6).
    pub(crate) fn view_strip_marks(
        &self,
        display_scene: &Scene,
        hover: Option<Pos2>,
        r: Rect,
    ) -> StripMarks {
        let picking = self.strip_pick.picking
            && self.navigation.is_none()
            && self.editor.session.live.is_none();
        let hovered = hover.filter(|_| picking).and_then(|p| {
            self.strip_pick
                .strip_at(display_scene, &self.editor.scene, &self.camera, p, r)
        });
        let marks = self
            .strip_pick
            .marks(display_scene, &self.editor.scene, hovered.as_deref())
            .into_iter()
            .collect();
        if self.strip_pick.item().is_none()
            && let Some(rows) = self.sel_row_marks(display_scene)
        {
            return rows;
        }
        StripMarks {
            item: self.strip_pick.item(),
            marks,
            ..Default::default()
        }
    }

    /// MSS-90..93: while a Mesh Stack selection row is picked, in a
    /// component mode, the combined result of the rows up to it, on the
    /// op's input the view shows, in the Selection Operations colour.
    fn sel_row_marks(&self, display_scene: &Scene) -> Option<StripMarks> {
        use operandi_core::meshop_types::SelElement;
        if self.editor.scene.selection.mode == operandi_core::Mode::Item {
            return None;
        }
        let (item, element, picked) = self.editor.sel_row_result()?;
        let mesh = &display_scene.item(item)?.mesh;
        let colour = crate::theme::viewport::selection_ops();
        let mut out = StripMarks {
            item: Some(item),
            line_colour: colour,
            ..Default::default()
        };
        match element {
            SelElement::Polygon => {
                out.marks = picked
                    .iter()
                    .filter(|&&f| (f as usize) < mesh.faces.len())
                    .map(|&f| (f as usize, colour))
                    .collect();
            }
            SelElement::Edge => {
                let edges = mesh.edges();
                out.edges = picked
                    .iter()
                    .filter_map(|&e| edges.get(e as usize).copied())
                    .collect();
            }
            SelElement::Point => {
                let count = mesh.vertices.len() as u32;
                out.points = picked.into_iter().filter(|&v| v < count).collect();
            }
        }
        Some(out)
    }

    /// A viewport press while Pick Strips is on: it picks strips and
    /// nothing else (A-9: result polygons are never selected for
    /// editing). `None` when strip picking is off, so the press goes on to
    /// ordinary selection.
    pub(crate) fn strip_press(
        &mut self,
        pos: Pos2,
        r: Rect,
        mods: Modifiers,
        time: f64,
        delay: f64,
    ) -> Option<crate::input::GestureKind> {
        if !self.strip_pick.picking || self.strip_pick.item().is_none() {
            return None;
        }
        // What the viewport draws (the result, not the empty Base Mesh).
        let hit = {
            let display = self
                .editor
                .evaluated(operandi_core::evaluate::Purpose::Display { base_edit: None });
            self.strip_pick
                .strip_at(&display, &self.editor.scene, &self.camera, pos, r)
        };
        if self.strip_pick.double_click(pos, time, delay) && hit.is_some() {
            self.strip_pick.select_all(&self.editor.scene);
        } else {
            self.strip_pick.click(hit.clone(), mods);
        }
        self.strip_pick.reveal = hit.filter(|id| self.strip_pick.is_selected(id));
        let n = self.strip_pick.selected.len();
        self.status = format!("{n} selected Strip{}", if n == 1 { "" } else { "s" });
        Some(crate::input::GestureKind::Blocked)
    }
}
