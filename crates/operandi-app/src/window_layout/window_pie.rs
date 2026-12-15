//! Viewport zones and the Windows pie (`pie.windows`, "Pie: Windows" in
//! the Input Map, on Option+Space / Alt+Space).
//!
//! Three fixed zones sit around the view area, each on or off, each
//! showing a content the user picks (Leo, 2026-11-29; sizes provisional,
//! WIN-PIE-Q1):
//!
//! - **Left Viewport**: about 40% of the views' width, as tall as the
//!   views (down to the Lower Viewport). Preview by default.
//! - **Right Viewport**: about 22% of the width, the full height, beside
//!   the Lower Viewport too. Mesh Stack by default.
//! - **Lower Viewport**: about 35% of the height, under the Left Viewport
//!   and the views, not under the Right Viewport. Schematic by default.
//!
//! A zone is a pane of the main window's dock tree beside the view area,
//! never inside its frame tree (LAY-Q11): any registry panel (#1454; the
//! strip's quick ones are Preview, Render, Mesh Stack, Schematic, Node
//! View, Shader Tree, Items and Timeline, the rest come from the strip's
//! ⏷ menu, zone_menu.rs) as a dock tab whose slot says which zone it is,
//! or a 3D or UV view. Every change
//! takes the zones out (each one's room going back to what it was taken
//! from, operandi-layout `edge_dock.rs`) and puts the open ones back in
//! the order Lower, Left, Right, so the views are exactly their old size
//! once a zone closes and the geometry above always holds. Sizes a divider
//! drag gave the other zones go back to their defaults then (provisional).
//!
//! Each zone, and each view while a zone is open, wears a strip of content
//! icons on top: a click is a command line (UIC-220), the zone's content is
//! lit in the accent colour (UIC-23). On the views only 3D View and UV View
//! can be chosen (in place); the side-column kinds are greyed there
//! (LAY-Q11). What each zone shows and whether it is open is kept per
//! layout (window-zones.json in the data folder) and comes back when the
//! layout opens again; layout files never hold the zones.
//!
//! Preview and Render in a zone are their windows' own state and
//! controls, drawn in the zone; the window stays shut while a zone shows
//! it (never both). Showing the Preview starts it; when no zone shows it
//! any more it stops, as closing its window does.
//!
//! The pie: W, E and S toggle the Left, Right and Lower Viewport (lit
//! while open); N, NE, SE, SW and NW are the first five layouts (as the
//! Layouts pie; the open one marked). It is made at run time, like the
//! Layouts pie, since its slots are the layouts.
//!
//! Default key Option+Space (Alt+Space), as Leo asked (2026-11-29). This
//! deviates from UIC-63, which gives Alt+Space to the quick-access popover
//! (not built yet), so that popover needs another key: WIN-PIE-Q2 asks
//! the maintainer. Ctrl+Space stays the View pie (UIC-19).
//!
//! None of this is an undo step: it is layout, not scene.
use crate::command_handlers::Commands;
use crate::floating::Panel;
use crate::panel_registry::{self, PanelKind};
use crate::prefs_file::PrefsFile;
use crate::*;
use operandi_core::command_registry::{self as table, Area};
use operandi_core::command_runtime::CommandState;
use operandi_layout::{Layout, Pane, Side, Slot};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The pie's id and the Input Map line that opens it.
pub const PIE: &str = "pie.windows";
pub const PIE_LINE: &str = "operandi.pie.open pie.windows";
/// The zone command.
pub const ZONE: &str = "operandi.layout.zone";
/// The key in a zone's dock-tab slot settings naming its zone.
const ZONE_KEY: &str = "zone";
/// The content strip's height.
pub(crate) const STRIP: f32 = 22.;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Zone {
    Left,
    Right,
    Lower,
}

type ZonePanes = BTreeMap<Zone, Pane>;
type RemovedZones = Vec<(Zone, Pane)>;

impl Zone {
    /// The order zones go in: the Lower one under the views, the Left one
    /// beside the views above it, the Right one beside both.
    pub const BUILD: [Zone; 3] = [Zone::Lower, Zone::Left, Zone::Right];

    pub(crate) fn opposite(self) -> Option<Self> {
        match self {
            Zone::Left => Some(Zone::Right),
            Zone::Right => Some(Zone::Left),
            Zone::Lower => None,
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            Zone::Left => "left",
            Zone::Right => "right",
            Zone::Lower => "lower",
        }
    }
    pub fn named(word: &str) -> Option<Zone> {
        match word.trim().to_ascii_lowercase().as_str() {
            "left" => Some(Zone::Left),
            "right" => Some(Zone::Right),
            "lower" | "bottom" => Some(Zone::Lower),
            _ => None,
        }
    }
    pub fn title(self) -> &'static str {
        match self {
            Zone::Left => "Left Viewport",
            Zone::Right => "Right Viewport",
            Zone::Lower => "Lower Viewport",
        }
    }
    fn side(self) -> Side {
        match self {
            Zone::Left => Side::Left,
            Zone::Right => Side::Right,
            Zone::Lower => Side::Bottom,
        }
    }
    /// Its share of the room it docks beside (provisional, WIN-PIE-Q1).
    fn share(self) -> f32 {
        match self {
            Zone::Left => 0.4,
            Zone::Right => 0.22,
            Zone::Lower => 0.35,
        }
    }
    /// What it shows until the user picks something (Leo, 2026-11-29).
    fn default_content(self) -> Content {
        match self {
            Zone::Left => Content::Panel(PanelKind::Preview),
            Zone::Right => Content::Panel(PanelKind::MeshStack),
            Zone::Lower => Content::Panel(PanelKind::Schematic),
        }
    }
    /// The zone's toggle line (the pie's slot).
    pub fn line(self) -> String {
        format!("{ZONE} zone:{}", self.word())
    }
}

/// What a zone shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Content {
    View3d,
    Uv,
    Panel(PanelKind),
}

/// The contents a zone offers, in strip order: name and icon slug.
pub const CONTENTS: [(Content, &str, &str); 10] = [
    (Content::View3d, "3D View", "cube"),
    (Content::Uv, "UV View", "uv-unwrap"),
    (Content::Panel(PanelKind::Preview), "Preview", "eye"),
    (Content::Panel(PanelKind::Render), "Render", "render"),
    (
        Content::Panel(PanelKind::MeshStack),
        "Mesh Stack",
        "stacked",
    ),
    (
        Content::Panel(PanelKind::Schematic),
        "Schematic",
        "schematic",
    ),
    (
        Content::Panel(PanelKind::NodeView),
        "Node View",
        "tree-node-material",
    ),
    (
        Content::Panel(PanelKind::ShaderTree),
        "Shader Tree",
        "tree-shader",
    ),
    (Content::Panel(PanelKind::Items), "Items", "hierarchy"),
    (
        Content::Panel(PanelKind::Timeline),
        "Timeline",
        "timeline-clock",
    ),
];

impl Content {
    pub(crate) fn offered_in(self, zone: Option<Zone>) -> bool {
        self != Content::Panel(PanelKind::Timeline)
            || (zone == Some(Zone::Lower) && crate::anim_switch::enabled())
    }

    /// Its name: the strip's, or the panel registry's for a panel that
    /// isn't on the strip (#1454).
    pub fn name(self) -> &'static str {
        match CONTENTS.iter().find(|(c, _, _)| *c == self) {
            Some((_, name, _)) => name,
            None => match self {
                Content::Panel(kind) => panel_registry::panel_type(kind).name,
                _ => "",
            },
        }
    }
    /// The content called `name`: one of the strip's, or any registered
    /// panel (#1454: a zone shows any panel, as a normal viewport does).
    pub fn named(name: &str) -> Option<Content> {
        let name = name.trim();
        CONTENTS
            .iter()
            .find(|(_, n, _)| n.eq_ignore_ascii_case(name))
            .map(|(c, _, _)| *c)
            .or_else(|| {
                panel_registry::REGISTRY
                    .iter()
                    .find(|t| t.name.eq_ignore_ascii_case(name))
                    .map(|t| Content::Panel(t.kind))
            })
    }
    /// One of the strip's quick contents (the zone's presets).
    pub fn quick(self) -> bool {
        CONTENTS.iter().any(|(c, _, _)| *c == self)
    }
}

/// One zone of one layout as saved.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Saved {
    pub open: bool,
    pub content: Content,
}

/// window-zones.json: each layout's zones.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ZonePrefs {
    pub layouts: BTreeMap<String, BTreeMap<Zone, Saved>>,
}

impl PrefsFile for ZonePrefs {
    const INVALID: &'static str = "Invalid viewport zones";
    fn valid(&self) -> bool {
        true
    }
}

/// The zones' state on the app.
#[derive(Default)]
pub(crate) struct WindowPie {
    prefs: Option<ZonePrefs>,
    /// Zone 3D and UV views, by view key.
    views: BTreeMap<u32, Zone>,
    /// The layout as it was before the first zone put the side columns
    /// into the dock tree; closing the last zone puts it back.
    before: Option<(Layout, Option<String>)>,
    /// Where a side-column panel shown in a zone came from: its group,
    /// the group's tab order before any panel left it for a zone (it goes
    /// back before the first tab that followed it there, so the order
    /// holds however many panels left and came back meanwhile) and
    /// whether it was in front.
    from: BTreeMap<PanelKind, (Panel, Vec<PanelKind>, bool)>,
    /// The layout the zones were last brought in line with.
    synced: Option<String>,
    /// Zone lines asked for while the dock tree was out drawing.
    queued: Vec<String>,
    /// A zone showed the Preview after the last change.
    preview_shown: bool,
    /// Each strip's rect as last drawn (tests).
    #[cfg(test)]
    pub(crate) strips: BTreeMap<Pane, Rect>,
    /// The top bar's zone toggles as last drawn (tests, zone_toggles.rs).
    #[cfg(test)]
    pub(crate) toggles: BTreeMap<Zone, Rect>,
    /// Each zone strip's panel menu button as last drawn (tests,
    /// zone_menu.rs).
    #[cfg(test)]
    pub(crate) menus: BTreeMap<Zone, Rect>,
}

impl WindowPie {
    /// Run `line` after the frame (the dock tree is out drawing).
    pub(crate) fn queue(&mut self, line: String) {
        self.queued.push(line);
    }
}

fn bound(command: &str, rest: &str, names: &[&str]) -> Result<Vec<Option<String>>> {
    let words = command::tokens(rest).map_err(str::to_owned)?;
    let b = operandi_core::command_args::bind(command, &words, names).map_err(|e| e.to_string())?;
    Ok(b.into_iter().map(|v| v.map(str::to_owned)).collect())
}

fn same_panes(a: &Layout, b: &Layout) -> bool {
    let sorted = |l: &Layout| {
        let mut p = l.panes();
        p.sort();
        p
    };
    sorted(a) == sorted(b)
        && a.dock_tabs.keys().eq(b.dock_tabs.keys())
        && a.windows.len() == b.windows.len()
}

/// The zone a dock-tab slot belongs to.
fn slot_zone(slot: &Slot) -> Option<Zone> {
    slot.settings
        .get(ZONE_KEY)
        .and_then(|v| v.as_str())
        .and_then(Zone::named)
}

impl Operandi {
    fn zone_prefs_path(&self) -> std::path::PathBuf {
        self.environment
            .paths()
            .data_root()
            .join("window-zones.json")
    }

    fn zone_prefs(&mut self) -> &mut ZonePrefs {
        if self.window_pie.prefs.is_none() {
            let prefs = ZonePrefs::load(&self.zone_prefs_path());
            self.window_pie.prefs = Some(prefs);
        }
        self.window_pie.prefs.get_or_insert_with(Default::default)
    }

    /// Zone `zone` of the current layout as saved (its defaults if never).
    pub(crate) fn zone_saved(&self, zone: Zone) -> Saved {
        self.window_pie
            .prefs
            .as_ref()
            .and_then(|p| p.layouts.get(&self.layouts.current))
            .and_then(|z| z.get(&zone))
            .copied()
            .unwrap_or(Saved {
                open: false,
                content: zone.default_content(),
            })
    }

    fn save_zone(&mut self, zone: Zone, saved: Saved) {
        let layout = self.layouts.current.clone();
        self.zone_prefs()
            .layouts
            .entry(layout)
            .or_default()
            .insert(zone, saved);
        let path = self.zone_prefs_path();
        if let Some(prefs) = &self.window_pie.prefs
            && let Err(e) = prefs.save(&path)
        {
            self.status = format!("Couldn't save the viewport zones: {e}");
        }
    }

    /// The zone `pane` is, if it is one.
    pub(crate) fn zone_of(&self, layout: &Layout, pane: Pane) -> Option<Zone> {
        match pane {
            Pane::DockTab(key) => layout.dock_tabs.get(&key).and_then(slot_zone),
            Pane::Viewport(key) | Pane::Uv(key) => self.window_pie.views.get(&key).copied(),
            _ => None,
        }
    }

    /// Each open zone's pane in `layout`'s main window.
    fn zone_panes(&self, layout: &Layout) -> ZonePanes {
        layout
            .panes()
            .into_iter()
            .filter(|&p| layout.window_of(p).is_none())
            .filter_map(|p| self.zone_of(layout, p).map(|z| (z, p)))
            .collect()
    }

    /// Whether `zone` is open.
    #[cfg(test)]
    pub(crate) fn zone_open(&self, zone: Zone) -> bool {
        self.zone_panes(&self.views).contains_key(&zone)
    }

    /// The pane `zone` shows, if open.
    pub(crate) fn zone_pane(&self, zone: Zone) -> Option<Pane> {
        self.zone_panes(&self.views).get(&zone).copied()
    }

    /// UIC-41: dragging the split still resizes. A double-click on the
    /// zone's inside divider closes it through the same path as its button.
    pub(crate) fn collapse_zone_at_divider(&mut self, ui: &Ui) -> bool {
        let at = ui.input(|i| {
            i.pointer
                .button_double_clicked(egui::PointerButton::Primary)
                .then(|| i.pointer.interact_pos())
                .flatten()
        });
        let Some(at) = at.filter(|&at| ui.ctx().layer_id_at(at) == Some(ui.layer_id())) else {
            return false;
        };
        if self.layout_blocked(ui.ctx()) {
            return false;
        }
        let gap = operandi_layout::GAP / 2.;
        let reach = ui.style().interaction.resize_grab_radius_side;
        let tiles = &self.views.main.tiles;
        for (zone, pane) in self.zone_panes(&self.views) {
            let Some(rect) = tiles.find_pane(&pane).and_then(|id| tiles.rect(id)) else {
                continue;
            };
            let edge = match zone {
                Zone::Left => Rect::from_center_size(
                    pos2(rect.right() + gap, rect.center().y),
                    vec2(2. * reach, rect.height()),
                ),
                Zone::Right => Rect::from_center_size(
                    pos2(rect.left() - gap, rect.center().y),
                    vec2(2. * reach, rect.height()),
                ),
                Zone::Lower => Rect::from_center_size(
                    pos2(rect.center().x, rect.top() - gap),
                    vec2(rect.width(), 2. * reach),
                ),
            };
            if edge.contains(at) {
                self.execute(&zone.line());
                return true;
            }
        }
        false
    }

    /// What zone pane `pane` shows.
    pub(crate) fn pane_content(layout: &Layout, pane: Pane) -> Option<Content> {
        match pane {
            Pane::Viewport(_) => Some(Content::View3d),
            Pane::Uv(_) => Some(Content::Uv),
            Pane::DockTab(key) => layout
                .dock_tabs
                .get(&key)
                .and_then(|s| crate::layouts::kind_named(&s.kind))
                .map(Content::Panel),
            _ => None,
        }
    }

    /// The views of the view area: every view of the main window that
    /// isn't a zone.
    fn main_views(&self, layout: &Layout) -> Vec<Pane> {
        layout
            .panes()
            .into_iter()
            .filter(|&p| p.view_key().is_some() && layout.window_of(p).is_none())
            .filter(|&p| self.zone_of(layout, p).is_none())
            .collect()
    }

    /// Take every zone out of `layout`, each one's room going back to what
    /// it was taken from (the last one put in comes out first).
    pub(crate) fn strip_zones(&self, layout: &mut Layout) -> RemovedZones {
        let zones = self.zone_panes(layout);
        let mut removed = Vec::new();
        for zone in Zone::BUILD.into_iter().rev() {
            let Some(&pane) = zones.get(&zone) else {
                continue;
            };
            let mut heirs = self.main_views(layout);
            heirs.extend(
                zones
                    .iter()
                    .filter(|&(z, p)| *z != zone && layout.panes().contains(p))
                    .map(|(_, p)| *p),
            );
            if layout.remove_giving_room_to(pane, &heirs).is_ok() {
                removed.push((zone, pane));
            }
        }
        removed
    }

    /// Show exactly the zones in `want` (zone, content), as one change.
    fn set_zones(&mut self, want: &BTreeMap<Zone, Content>) -> Result<()> {
        // Side-column panels a zone shows leave their group (and any dock
        // of their own) first.
        for content in want.values() {
            let Content::Panel(kind) = *content else {
                continue;
            };
            let shown = self
                .zone_panes(&self.views)
                .values()
                .any(|&p| Self::pane_content(&self.views, p) == Some(*content));
            if !shown && self.registry_dock_pane(kind).is_some() {
                self.close_registry_panel(kind)?;
            }
            for row in [Panel::Items, Panel::Properties] {
                let group = self.sidebar_group(row);
                if group.tabs.contains(&kind) {
                    if group.tabs.len() < 2 {
                        return Err(format!(
                            "{} is its group's only tab",
                            panel_registry::panel_type(kind).name
                        ));
                    }
                    let front = group.front() == Some(kind);
                    // The group's order before any panel left it for a
                    // zone: the panels still out are in it too.
                    let home = self
                        .window_pie
                        .from
                        .values()
                        .find(|(r, _, _)| *r == row)
                        .map(|(_, home, _)| home.clone())
                        .filter(|home| home.contains(&kind))
                        .unwrap_or_else(|| group.tabs.clone());
                    self.sidebar_group_mut(row).remove(kind);
                    self.window_pie.from.insert(kind, (row, home, front));
                }
            }
        }
        let mut next = self.views.clone();
        if !self.layouts.mixed_dock && self.window_pie.before.is_none() {
            self.window_pie.before = Some((self.views.clone(), self.layouts.group_piece.clone()));
        }
        self.attach_dock_columns(&mut next)?;
        let (removed, placed) = self.place_zones(&mut next, want)?;
        // Panes of zones that closed or changed go.
        for (_, pane) in removed {
            if placed.values().any(|&p| p == pane) {
                continue;
            }
            match pane {
                Pane::DockTab(key) => {
                    next.dock_tabs.remove(&key);
                }
                Pane::Viewport(key) | Pane::Uv(key) => {
                    self.window_pie.views.remove(&key);
                    self.uv_views.remove(&key);
                }
                _ => {}
            }
        }
        let restore = (placed.is_empty())
            .then(|| self.window_pie.before.take())
            .flatten()
            .filter(|(before, _)| same_panes(&next, before));
        match restore {
            Some((mut before, piece)) => {
                before.reserve_viewport_keys(next.peek_viewport_key());
                self.views = before;
                self.layouts.mixed_dock = false;
                self.layouts.group_piece = piece;
            }
            None => self.install_dock_tree(next),
        }
        if placed.is_empty() {
            self.window_pie.before = None;
        }
        self.forget_unlisted_views();
        // Side-column panels no zone shows any more go back to their tab.
        let shown: Vec<Content> = want.values().copied().collect();
        let back: Vec<PanelKind> = self
            .window_pie
            .from
            .keys()
            .copied()
            .filter(|k| !shown.contains(&Content::Panel(*k)))
            .collect();
        for kind in back {
            if let Some((row, home, front)) = self.window_pie.from.remove(&kind) {
                let after = home.iter().skip_while(|&&k| k != kind).skip(1);
                let after: Vec<PanelKind> = after.copied().collect();
                self.put_back_in_group(kind, row, &after, front);
            }
        }
        for content in want.values() {
            match content {
                Content::Panel(PanelKind::Schematic) => self.schematic.open = false,
                Content::Panel(PanelKind::NodeView) => {
                    if let Some(group) = self.node_view_group() {
                        self.node_view_tab_show_group(group);
                    }
                }
                _ => {}
            }
        }
        // The Preview runs while a zone shows it, and stops when none does
        // (as closing its window), unless its window is open.
        let preview = shown.contains(&Content::Panel(PanelKind::Preview));
        if self.window_pie.preview_shown && !preview && self.preview.open {
            self.close_preview();
        }
        self.window_pie.preview_shown = preview;
        Ok(())
    }

    fn place_zones(
        &mut self,
        next: &mut Layout,
        want: &BTreeMap<Zone, Content>,
    ) -> Result<(RemovedZones, ZonePanes)> {
        let mut panes = self.zone_panes(next);
        if want.iter().all(|(zone, &content)| {
            panes
                .get(zone)
                .and_then(|&pane| Self::pane_content(next, pane))
                == Some(content)
        }) {
            // Closing a zone should leave its surviving neighbours at the
            // sizes the user dragged them to.
            let mut removed = Vec::new();
            for zone in Zone::BUILD.into_iter().rev() {
                if want.contains_key(&zone) {
                    continue;
                }
                if let Some(pane) = panes.remove(&zone) {
                    let mut heirs = self.main_views(next);
                    if zone == Zone::Right {
                        heirs.extend(panes.get(&Zone::Lower).copied());
                    }
                    let opposite = zone
                        .opposite()
                        .filter(|side| want.contains_key(side))
                        .and_then(|side| panes.get(&side).copied())
                        .and_then(|pane| {
                            let tree = &next.main;
                            let outer = tree.tiles.rect(tree.root?)?.width();
                            let width = tree.tiles.rect(tree.tiles.find_pane(&pane)?)?.width();
                            Some((pane, outer, width))
                        });
                    next.remove_giving_room_to(pane, &heirs)?;
                    // A horizontal split can grow inside the space freed
                    // by a parent split. Give that width to its views.
                    if let Some((opposite, outer, width)) = opposite {
                        next.set_edge_dock_width(opposite, &heirs, outer, width);
                    }
                    removed.push((zone, pane));
                }
            }
            return Ok((removed, panes));
        }
        let removed = self.strip_zones(next);
        let mut placed: BTreeMap<Zone, Pane> = BTreeMap::new();
        // Without a lower split to hold both areas, carve out the right
        // zone before dividing the remaining width between the left and views.
        let order = if want.contains_key(&Zone::Lower) {
            Zone::BUILD
        } else {
            [Zone::Right, Zone::Left, Zone::Lower]
        };
        for zone in order {
            let Some(&content) = want.get(&zone) else {
                continue;
            };
            // The same content keeps its pane (a view keeps its camera).
            let pane = removed
                .iter()
                .find(|(z, p)| *z == zone && Self::pane_content(next, *p) == Some(content))
                .map(|(_, p)| *p)
                .unwrap_or_else(|| self.new_zone_pane(next, zone, content));
            let source = next.main.tiles.insert_pane(pane);
            let mut targets = self.main_views(next);
            if targets.is_empty() {
                return Err("No view in the main window to put a zone beside".into());
            }
            if zone == Zone::Right
                && let Some(&lower) = placed.get(&Zone::Lower)
            {
                targets.push(lower);
            }
            next.dock_tile_beside(source, &targets, zone.side(), zone.share())?;
            placed.insert(zone, pane);
        }
        Ok((removed, placed))
    }

    /// A pane for `content` in zone `zone` of `next`.
    fn new_zone_pane(&mut self, next: &mut Layout, zone: Zone, content: Content) -> Pane {
        match content {
            Content::Panel(kind) => {
                let key = next.new_viewport_key();
                let mut slot = Slot::new(panel_registry::panel_type(kind).name);
                slot.settings = serde_json::json!({ ZONE_KEY: zone.word() });
                next.dock_tabs.insert(key, slot);
                Pane::DockTab(key)
            }
            Content::View3d | Content::Uv => {
                let key = next.new_viewport_key();
                self.cameras.insert(key, self.camera.clone());
                self.displays.insert(key, self.display.clone());
                self.window_pie.views.insert(key, zone);
                if content == Content::Uv {
                    self.uv_views.entry(key).or_default();
                    Pane::Uv(key)
                } else {
                    Pane::Viewport(key)
                }
            }
        }
    }

    fn put_back_in_group(&mut self, kind: PanelKind, row: Panel, after: &[PanelKind], front: bool) {
        let group = self.sidebar_group_mut(row);
        if group.contains(kind) {
            return;
        }
        let at = group
            .tabs
            .iter()
            .position(|k| after.contains(k))
            .unwrap_or(group.tabs.len());
        group.tabs.insert(at, kind);
        if front {
            group.active = at;
        } else if group.active >= at && group.tabs.len() > 1 {
            group.active += 1;
        }
    }

    /// The zones that are open now, with what they show.
    fn open_zones(&self) -> BTreeMap<Zone, Content> {
        self.zone_panes(&self.views)
            .into_iter()
            .filter_map(|(z, p)| Self::pane_content(&self.views, p).map(|c| (z, c)))
            .collect()
    }

    /// `operandi.layout.zone zone: show: on:`.
    fn zone_command(&mut self, rest: &str) -> Result<()> {
        // Asked while the dock tree is out drawing: after the frame.
        if self.views.main.root.is_none() {
            self.window_pie.queued.push(format!("{ZONE} {rest}"));
            return Ok(());
        }
        let b = bound(ZONE, rest, &["zone", "show", "on"])?;
        let word = b[0].clone().unwrap_or_default();
        let zone = Zone::named(&word)
            .ok_or_else(|| format!("{ZONE}: zone is left, right or lower, not {word}"))?;
        let content = match b[1].as_deref() {
            Some(name) => Some(Content::named(name).ok_or_else(|| {
                format!(
                    "{ZONE}: a zone shows {} or any other panel by name, not {name}",
                    CONTENTS.map(|(_, n, _)| n).join(", ")
                )
            })?),
            None => None,
        };
        self.zone_prefs();
        let mut want = self.open_zones();
        let open = want.contains_key(&zone);
        // Picking a content opens the zone with it; bare toggles.
        let on = crate::workbench::on_arg(b[2].as_deref())?.unwrap_or(content.is_some() || !open);
        let content = content.unwrap_or_else(|| {
            want.get(&zone)
                .copied()
                .unwrap_or(self.zone_saved(zone).content)
        });
        if on && !content.offered_in(Some(zone)) {
            return Err(
                "Timeline is available in the Lower Viewport when animation is enabled".into(),
            );
        }
        // One content shows once: another zone showing it lets it go.
        if on {
            want.retain(|_, c| *c != content || matches!(c, Content::View3d | Content::Uv));
            want.insert(zone, content);
        } else {
            want.remove(&zone);
        }
        if want == self.open_zones() {
            return Ok(());
        }
        self.set_zones(&want)?;
        for z in Zone::BUILD {
            let saved = match want.get(&z) {
                Some(&c) => Saved {
                    open: true,
                    content: c,
                },
                None => Saved {
                    open: false,
                    content: if z == zone {
                        content
                    } else {
                        self.zone_saved(z).content
                    },
                },
            };
            if saved != self.zone_saved(z) {
                self.save_zone(z, saved);
            }
        }
        self.status = if on {
            format!("{} shows {}", zone.title(), content.name())
        } else {
            format!("{} closed", zone.title())
        };
        Ok(())
    }

    /// After the frame's panels drew: zone lines asked for meanwhile, and
    /// the zones of a layout just opened brought back as it keeps them.
    pub(crate) fn zone_requests(&mut self) {
        for line in std::mem::take(&mut self.window_pie.queued) {
            self.execute(&line);
        }
        if self.window_pie.synced.as_deref() == Some(self.layouts.current.as_str())
            || self.views.main.root.is_none()
        {
            return;
        }
        self.window_pie.synced = Some(self.layouts.current.clone());
        self.zone_prefs();
        let want: BTreeMap<Zone, Content> = Zone::BUILD
            .into_iter()
            .map(|z| (z, self.zone_saved(z)))
            .filter(|(_, s)| s.open)
            .map(|(z, s)| (z, s.content))
            .collect();
        if want != self.open_zones()
            && let Err(e) = self.set_zones(&want)
        {
            self.status = e;
        }
    }

    // ------------------------------------------------------ the strip

    /// The content strip on a zone, or on a view of the view area while a
    /// zone is open: drawn at the top of `ui`; returns the rect left for
    /// the panel. `None`: no strip on `pane`.
    pub(crate) fn zone_strip(&mut self, ui: &mut Ui, pane: Pane) -> Option<Rect> {
        if ui.ctx().viewport_id() != egui::ViewportId::ROOT {
            return None;
        }
        let zone = self.zone_of(&self.views, pane);
        let view = pane.view_key().filter(|_| zone.is_none());
        if zone.is_none() && (view.is_none() || !self.any_zone_drawn()) {
            return None;
        }
        let rect = ui.max_rect();
        let strip = Rect::from_min_size(rect.min, vec2(rect.width(), STRIP));
        #[cfg(test)]
        self.window_pie.strips.insert(pane, strip);
        ui.painter()
            .rect_filled(strip, 0., theme::chrome::background());
        let current = match pane {
            Pane::Viewport(_) => Some(Content::View3d),
            Pane::Uv(_) => Some(Content::Uv),
            Pane::DockTab(key) => self.dock_tab_kind(key).map(Content::Panel),
            _ => None,
        };
        // #1454: a zone's own panel menu sits at the strip's right end.
        let end = match zone {
            Some(zone) => self.zone_strip_menu(ui, pane, zone, strip, current),
            None => strip.right(),
        };
        let mut x = strip.left() + 4.;
        for (content, name, slug) in CONTENTS {
            if !content.offered_in(zone) {
                continue;
            }
            let button = Rect::from_min_size(pos2(x, strip.top() + 2.), vec2(18., 18.));
            x += 20.;
            if button.right() > end {
                break;
            }
            let (line, why) = match (zone, view) {
                (Some(zone), _) => (format!("{ZONE} zone:{} show:{{{name}}}", zone.word()), None),
                (None, Some(key)) => match content {
                    Content::View3d | Content::Uv => {
                        (format!("operandi.panel.kind {{{name}}} panel:{key}"), None)
                    }
                    _ => (
                        String::new(),
                        Some("Opens in a viewport zone, not in the view area (LAY-Q11)"),
                    ),
                },
                _ => continue,
            };
            let id = egui::Id::new(("zone-strip", pane, name));
            let response = ui
                .interact(button, id, egui::Sense::click())
                .on_hover_text(match why {
                    Some(why) => format!("{name}: {why}"),
                    None => name.to_owned(),
                });
            let lit = current == Some(content);
            if lit {
                ui.painter()
                    .rect_filled(button, 3., ui.visuals().selection.bg_fill);
            } else if response.hovered() && why.is_none() {
                ui.painter().rect_filled(button, 3., theme::hover());
            }
            let art = button.shrink(1.);
            match crate::icons::Icon::from_slug(slug) {
                Some(icon) if why.is_some() => crate::icons::paint_faded(ui, art, icon),
                Some(icon) => crate::icons::paint(ui, art, icon),
                None => {
                    ui.painter().text(
                        art.center(),
                        Align2::CENTER_CENTER,
                        &name[..1],
                        crate::typography::standard_font(),
                        theme::text(),
                    );
                }
            }
            if response.clicked() && why.is_none() && !lit {
                self.window_pie.queued.push(line);
            }
        }
        Some(Rect::from_min_max(
            pos2(rect.left(), strip.bottom()),
            rect.max,
        ))
    }

    fn any_zone_drawn(&self) -> bool {
        self.views
            .dock_tabs
            .values()
            .any(|s| slot_zone(s).is_some())
            || !self.window_pie.views.is_empty()
    }

    fn dock_tab_kind(&self, key: u32) -> Option<PanelKind> {
        self.views
            .dock_tabs
            .get(&key)
            .and_then(|s| crate::layouts::kind_named(&s.kind))
    }

    // ------------------------------------------------------ the pie

    /// The Windows pie: the zones on W, E and S, the first five layouts
    /// on the other slots.
    pub(crate) fn windows_pie(&self) -> crate::pie_menu::Pie {
        let names = self.layouts.shown_names();
        let layout = |i: usize| names.get(i).map(|n| (n.clone(), Self::restore_line(n)));
        let zone = |z: Zone| Some((z.title().to_owned(), z.line()));
        let slots: [Option<(String, String)>; 8] = [
            layout(0),
            layout(1),
            zone(Zone::Right),
            layout(2),
            zone(Zone::Lower),
            layout(3),
            zone(Zone::Left),
            layout(4),
        ];
        let entries: Vec<Option<(&str, &str)>> = slots
            .iter()
            .map(|s| s.as_ref().map(|(l, c)| (l.as_str(), c.as_str())))
            .collect();
        crate::pie_menu::Pie::new(PIE, "Windows", &entries)
    }
}

const ZONE_ARGS: &[table::Arg] = &[
    table::arg("zone", table::ArgType::Text, table::Unit::None),
    table::opt("show", table::ArgType::Text, table::Unit::None, None),
    table::opt("on", table::ArgType::Bool, table::Unit::None, None),
];

/// The zone command and its answer.
pub(crate) fn register(r: &mut Commands) {
    r.add_host_command(
        table::script(
            ZONE,
            Area::View,
            "Opens or closes viewport zone: (left, right or lower) around the view area, or with show: makes it show that (3D View, UV View, Preview, Render, Mesh Stack, Schematic, Node View, Shader Tree, Items, or any other panel by name, such as Properties or Channels) and opens it. Closing gives the views exactly their room back; each layout keeps its zones. Bare: toggles.",
        )
        .args(ZONE_ARGS)
        .example("operandi.layout.zone zone:left show:Preview")
        .operandi()
        .ui(),
        |a, c| {
            if let Err(e) = a.zone_command(c.rest) {
                a.status = e;
            }
        },
    )
    .unwrap_or_else(|e| panic!("{e}"));
    r.answer(ZONE, |a, c| {
        let Ok(b) = bound(ZONE, c.rest, &["zone", "show", "on"]) else {
            return CommandState::unless(Some("Not a zone line"));
        };
        let Some(zone) = b[0].as_deref().and_then(Zone::named) else {
            return CommandState::unless(Some("No such zone"));
        };
        let Some(pane) = a.zone_pane(zone) else {
            return CommandState::lit(false);
        };
        // With show:, lit while the zone shows that.
        let on = match b[1].as_deref().and_then(Content::named) {
            Some(content) => Operandi::pane_content(&a.views, pane) == Some(content),
            None => true,
        };
        CommandState::lit(on)
    })
    .unwrap_or_else(|e| panic!("{e}"));
}
