//! The one Schematic editor (One Schematic step 5A, node graph spec
//! NG-80..83, NG-153): every Schematic panel draws a top bar (the
//! breadcrumb of the levels it went through, Follow selection, New Window,
//! "Read only") over its level's editor:
//!
//! - **Scene** (`rig`): the rig workspaces (`rigging/schematic_ui.rs`);
//! - **a Material Group** (`material:<id>`): its board, or "As rendered"
//!   read only (`node_edit_ui.rs`, `node_material_ui.rs`);
//! - **a node graph** (`mtlx:<id>`): read only (`node_material_ui.rs`).
//!
//! Going in is the go-in mark on a box that opens a level (double-click
//! it) or *Open* in its menu; going out is a breadcrumb part or the go-out
//! key (Cmd+Up; Ctrl+Up off macOS). Each level and page keeps its view
//! (NG-82). Which panel shows what: `schematic_instances.rs`.
//!
//! The level editors are unchanged: they read the current panel's state
//! from `Operandi::schematic` / `graph_window` as before. Commands (UI
//! class, never undo steps; `operandi.graph.*` per the maintainer,
//! 2026-12-13): `openLevel`, `levelUp`, `followSelection`, `newWindow`,
//! `panels`.
use super::schematic_instances::{Domain, FIRST, Host, InstanceId};
use super::schematic_path::{
    Crumb, DEFAULT_PAGE, GROUP, LevelAddress, LevelPath, MATERIAL, MTLX, RIG, SCENE, word_arg,
};
use crate::*;
use operandi_core::shader_tree::{NodeId, NodeKind, ShaderTree};

/// The go-out key's command (NG-153), bound over a Schematic panel
/// (`keymap.rs`, `command_handlers.rs`; a test checks they agree).
#[cfg(test)]
pub(crate) const LEVEL_UP: &str = "operandi.graph.levelUp";
/// The go-out key: Cmd+Up (Ctrl+Up on Windows and Linux; Jason on #1289).
/// The binding itself is a factory extra key in `keymap.rs`.
#[cfg(test)]
pub(crate) const LEVEL_UP_KEY: &str = "Cmd+ArrowUp";
/// The smallest size an extra Schematic window opens at, as F12's.
const WINDOW_MIN: [f32; 2] = [420., 260.];
/// An extra Schematic window's first size.
const WINDOW_SIZE: [f32; 2] = [900., 520.];

/// The Material Groups that hold `node`, outermost first (with `node`
/// itself when it is one).
fn groups_around(tree: &ShaderTree, node: NodeId) -> Vec<NodeId> {
    let mut groups = Vec::new();
    let mut at = tree.get(node);
    while let Some(n) = at {
        if matches!(n.kind, NodeKind::Group(_)) {
            groups.push(n.id);
        }
        at = n.parent.and_then(|p| tree.get(p));
    }
    groups.reverse();
    groups
}

/// The Node Material layer that shows graph `graph`, preferring one inside
/// Material Group `group`.
fn graph_layer(tree: &ShaderTree, graph: u64, group: Option<NodeId>) -> Option<NodeId> {
    let shows = |n: &&operandi_core::shader_tree::Node| matches!(&n.kind, NodeKind::NodeMaterial(m) if m.graph == Some(graph));
    let mut layers = tree.nodes.iter().filter(shows);
    let first = layers.clone().next().map(|n| n.id);
    group
        .and_then(|g| layers.find(|n| groups_around(tree, n.id).contains(&g)))
        .map(|n| n.id)
        .or(first)
}

impl Operandi {
    /// Draws the Schematic panel `host` shows: its bar, then its level.
    pub(crate) fn schematic_host(&mut self, host: Host, ui: &mut Ui) {
        let id = self.schematic_instance_for(host);
        let before = self.schematics.current();
        self.schematic_checkout(id);
        let area = ui.max_rect();
        self.note_schematic_panel_rect(ui.ctx(), area);
        if ui.ctx().viewport_id() != egui::ViewportId::ROOT && ui.rect_contains_pointer(area) {
            let rig = self.schematics.current_mut().domain == Domain::Rig;
            self.schematic_floating_frame_keys(ui.ctx(), rig);
        }
        let drawing = std::mem::replace(&mut self.schematics.drawing, true);
        if id == FIRST {
            self.schematic_panel_body(ui);
        } else {
            ui.push_id(("schematic-panel", id), |ui| self.schematic_panel_body(ui));
        }
        self.schematics.drawing = drawing;
        // The panel under the pointer becomes the one commands act on
        // (D5-2: last used); otherwise the current one stays.
        if ui.rect_contains_pointer(area) {
            self.schematics.touch(id);
        } else {
            self.schematic_checkout(before);
        }
    }

    fn schematic_panel_body(&mut self, ui: &mut Ui) {
        if self.schematics.current_mut().domain == Domain::Material && self.schematic_follows() {
            self.node_view_follow_selection();
        }
        let path = self.schematic_path();
        self.schematic_bar(ui, &path);
        match self.schematics.current_mut().domain {
            Domain::Rig => self.schematic_panel(ui),
            Domain::Material => {
                self.schematic_remember_view(&path);
                let rect = ui.available_rect_before_wrap();
                self.node_view_body(ui, rect);
            }
        }
    }

    /// An egui id for the current panel's `base` widget: today's id for
    /// the first panel, salted by panel for the others (two panels in one
    /// window would otherwise share it).
    pub(crate) fn schematic_salt(&self, base: &'static str) -> egui::Id {
        match self.schematics.current() {
            FIRST => egui::Id::new(base),
            id => egui::Id::new((base, id)),
        }
    }

    /// The current panel's breadcrumb (NG-80): Scene, then the Material
    /// Groups it is in, then the graph.
    pub(crate) fn schematic_path(&self) -> LevelPath {
        let mut crumbs = vec![Crumb {
            address: LevelAddress::rig(),
            label: SCENE.into(),
        }];
        let domain = self
            .schematics
            .get(self.schematics.current())
            .map_or(Domain::Rig, |i| i.domain);
        if domain == Domain::Rig {
            crumbs.extend(self.schematic_group_crumbs());
            return LevelPath(crumbs);
        }
        let tree = &self.editor.scene.shader_tree;
        let name = |id: NodeId| tree.get(id).map_or(String::new(), |n| n.name.clone());
        let w = &self.graph_window;
        let groups = match (w.group, w.layer) {
            (Some(g), _) => groups_around(tree, g),
            (None, Some(layer)) => groups_around(tree, layer),
            (None, None) => Vec::new(),
        };
        crumbs.extend(groups.into_iter().map(|g| Crumb {
            address: LevelAddress::of(MATERIAL, g),
            label: name(g),
        }));
        if w.group.is_none()
            && let Some(graph) = w.graph
        {
            let label = w
                .layer
                .map(name)
                .filter(|n| !n.is_empty())
                .or_else(|| tree.node_graphs.get(graph).map(|g| g.material.name.clone()));
            crumbs.push(Crumb {
                address: LevelAddress::of(MTLX, graph),
                label: label.unwrap_or_else(|| format!("Graph {graph}")),
            });
        }
        LevelPath(crumbs)
    }

    /// Whether the level shown is read only (NG-83): a node graph, or a
    /// Material Group "As rendered".
    fn schematic_read_only(&self, path: &LevelPath) -> bool {
        match path.here().map(|c| c.address.domain()) {
            Some(MTLX) => true,
            Some(MATERIAL) => self.graph_window.board.as_rendered,
            _ => false,
        }
    }

    /// The bar over every level (NG-80, NG-81, NG-83).
    fn schematic_bar(&mut self, ui: &mut Ui, path: &LevelPath) {
        let mut go = None;
        let read_only = self.schematic_read_only(path);
        ui.horizontal(|ui| {
            let last = path.0.len().saturating_sub(1);
            for (i, crumb) in path.0.iter().enumerate() {
                if i > 0 {
                    ui.weak("›");
                }
                if i == last {
                    ui.strong(&crumb.label);
                } else if ui
                    .add(egui::Button::new(&crumb.label).frame(false))
                    .on_hover_text(format!(
                        "Go back to this level\noperandi.graph.openLevel level:{}",
                        crumb.address
                    ))
                    .clicked()
                {
                    go = Some(crumb.address.clone());
                }
            }
            if read_only {
                ui.weak("Read only");
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                self.schematic_bar_buttons(ui);
            });
        });
        if let Some(address) = go
            && let Err(e) = self.schematic_open_level(&address, None)
        {
            self.status = e;
        }
    }

    fn schematic_bar_buttons(&mut self, ui: &mut Ui) {
        if ui
            .small_button("New Window")
            .on_hover_text("Open this level in another Schematic window, which keeps it\noperandi.graph.newWindow")
            .clicked()
        {
            self.schematic_new_window();
        }
        let mut follow = self.schematic_follows();
        if ui
            .checkbox(&mut follow, "Follow selection")
            .on_hover_text("On: this panel follows the Shader Tree selection, and Node View and Show as Nodes may show their material here. Off: it keeps its level\noperandi.graph.followSelection")
            .changed()
        {
            self.schematics.current_mut().follow = follow;
        }
    }

    /// Keeps the view of the level and page the panel leaves, and brings
    /// back the one it had on the level it shows now (NG-82). The rig keeps
    /// its pages' views itself (SC-68).
    fn schematic_remember_view(&mut self, path: &LevelPath) {
        let Some(here) = path.here() else {
            return;
        };
        let key = here.address.page(DEFAULT_PAGE);
        let w = &mut self.graph_window;
        let current = ([w.pan.x, w.pan.y], w.zoom);
        if let Some(([x, y], zoom)) = self.schematics.current_mut().views.show(&key, current) {
            w.pan = vec2(x, y);
            w.zoom = zoom;
        }
    }

    /// Shows `level` in the current panel (`operandi.graph.openLevel`,
    /// a breadcrumb part, the go-in mark).
    pub(crate) fn schematic_open_level(
        &mut self,
        level: &LevelAddress,
        page: Option<&str>,
    ) -> std::result::Result<(), String> {
        let tree = &self.editor.scene.shader_tree;
        match (level.domain(), level.number()) {
            (RIG, _) | (GROUP, _) if level.id().is_none() == (level.domain() == RIG) => {
                let inside = if level.domain() == GROUP {
                    let scene = &self.editor.scene;
                    let id = level
                        .number()
                        .filter(|id| {
                            operandi_core::rigging::graph_groups::group(scene, *id).is_some()
                        })
                        .ok_or_else(|| format!("There is no level {level}"))?;
                    Some(id)
                } else {
                    None
                };
                self.schematics.current_mut().domain = Domain::Rig;
                self.schematic_go_to_group(inside);
                if let Some(page) = page {
                    let pages = operandi_core::schematic_pages::pages(&self.editor.scene);
                    let found = pages.iter().find(|(_, name)| name == page);
                    let Some((id, _)) = found else {
                        return Err(format!("The rig has no page named {page}"));
                    };
                    self.schematic.page = Some(*id);
                }
            }
            (MATERIAL, Some(group))
                if matches!(tree.get(group).map(|n| &n.kind), Some(NodeKind::Group(_))) =>
            {
                self.schematics.current_mut().domain = Domain::Material;
                self.show_group_level(group);
            }
            (MTLX, Some(graph)) if tree.node_graphs.get(graph).is_some() => {
                let within = self.graph_window.group;
                let layer = graph_layer(tree, graph, within);
                self.schematics.current_mut().domain = Domain::Material;
                self.show_graph_level(graph, layer);
            }
            _ => return Err(format!("There is no level {level}")),
        }
        if let Some(page) = page
            && !matches!(level.domain(), RIG | GROUP)
            && page != DEFAULT_PAGE
        {
            return Err(format!("{level} has one page, {DEFAULT_PAGE}"));
        }
        Ok(())
    }

    /// `operandi.graph.openLevel level:<address> [page:<name>]`.
    pub(crate) fn schematic_open_level_command(&mut self, rest: &str) {
        let level = word_arg(rest, "level").unwrap_or_default();
        let page = word_arg(rest, "page");
        if let Err(e) =
            LevelAddress::parse(&level).and_then(|l| self.schematic_open_level(&l, page.as_deref()))
        {
            self.status = e;
        }
    }

    /// `operandi.graph.followSelection [on:true|false|toggle]`.
    pub(crate) fn schematic_follow_command(&mut self, rest: &str) {
        let word = word_arg(rest, "on").unwrap_or_else(|| "toggle".into());
        let i = self.schematics.current_mut();
        i.follow = match word.as_str() {
            "true" | "1" => true,
            "false" | "0" => false,
            _ => !i.follow,
        };
    }

    /// The go-out key and `operandi.graph.levelUp` (NG-153).
    pub(crate) fn schematic_level_up(&mut self) {
        let path = self.schematic_path();
        match path.up().cloned() {
            Some(up) => {
                if let Err(e) = self.schematic_open_level(&up.address, None) {
                    self.status = e;
                }
            }
            None => self.status = "The Schematic is at the top level (Scene)".into(),
        }
    }

    /// Goes into the level box `layer` opens on a Material Group's board
    /// (the go-in mark, *Open*, NG-153): a Node Material layer's graph or
    /// a Material Group inside this one.
    pub(crate) fn schematic_go_into_layer(&mut self, layer: NodeId) {
        let tree = &self.editor.scene.shader_tree;
        let level = match tree.get(layer).map(|n| &n.kind) {
            Some(NodeKind::NodeMaterial(m)) => m.graph.map(|g| LevelAddress::of(MTLX, g)),
            Some(NodeKind::Group(_)) => Some(LevelAddress::of(MATERIAL, layer)),
            _ => None,
        };
        let Some(level) = level else {
            self.status = "This box opens no level".into();
            return;
        };
        let result = if level.domain() == MTLX {
            self.show_graph_level(level.number().unwrap_or_default(), Some(layer));
            Ok(())
        } else {
            self.schematic_open_level(&level, None)
        };
        if let Err(e) = result {
            self.status = e;
        }
    }

    /// `operandi.graph.newWindow`: a window at the current panel's level
    /// and view, not following the selection.
    pub(crate) fn schematic_new_window(&mut self) {
        let from = self.schematics.current();
        let domain = self.schematics.current_mut().domain;
        let rig_page = self.schematic.page;
        let w = &self.graph_window;
        let level = (
            w.graph,
            w.layer,
            w.group,
            w.pan,
            w.zoom,
            w.board.as_rendered,
        );
        let n = self.schematics.new_window();
        let id = self.schematics.add(Some(Host::Window(n)), domain, false);
        if self.schematics.drawing {
            // Mid-draw the current panel stays checked out; the new one
            // takes its level next frame (`schematic_extra_windows`).
            self.schematics.copy_from.insert(id, from);
            return;
        }
        self.schematic_checkout(id);
        self.schematic.page = rig_page;
        let w = &mut self.graph_window;
        (
            w.graph,
            w.layer,
            w.group,
            w.pan,
            w.zoom,
            w.board.as_rendered,
        ) = level;
        w.followed = self.shading.selected.last().copied();
    }

    /// The extra Schematic windows (`operandi.graph.newWindow`): session
    /// only, each with its own panel; closing one ends its panel.
    pub(crate) fn schematic_extra_windows(&mut self, ctx: &Context) {
        for n in self.schematics.windows.clone() {
            let host = Host::Window(n);
            let Some(id) = self.schematics.with_host(host) else {
                self.schematics.close_window(n);
                continue;
            };
            self.schematic_copy_pending(id);
            let spec = crate::floating::OsWindow {
                id: egui::ViewportId::from_hash_of(("operandi-schematic", n)),
                title: format!("Schematic {}", n + 1),
                size: WINDOW_SIZE,
                position: None,
                min_size: WINDOW_MIN,
            };
            let shown = self.os_window(ctx, spec, |app, ctx| {
                egui::CentralPanel::default()
                    .frame(
                        egui::Frame::side_top_panel(&ctx.style())
                            .fill(ctx.style().visuals.panel_fill)
                            .inner_margin(4.),
                    )
                    .show(ctx, |ui| app.schematic_host(host, ui));
            });
            if !shown.open {
                if self.schematics.current() == id {
                    self.schematic_checkout(FIRST);
                }
                self.schematics.close_window(n);
            }
        }
    }

    /// A window opened mid-draw takes its source panel's level now.
    fn schematic_copy_pending(&mut self, id: InstanceId) {
        let Some(from) = self.schematics.copy_from.remove(&id) else {
            return;
        };
        let before = self.schematics.current();
        self.schematic_checkout(from);
        let page = self.schematic.page;
        let w = &self.graph_window;
        let level = (
            w.graph,
            w.layer,
            w.group,
            w.pan,
            w.zoom,
            w.board.as_rendered,
        );
        let followed = w.followed;
        self.schematic_checkout(id);
        self.schematic.page = page;
        let w = &mut self.graph_window;
        (
            w.graph,
            w.layer,
            w.group,
            w.pan,
            w.zoom,
            w.board.as_rendered,
        ) = level;
        w.followed = followed;
        self.schematic_checkout(before);
    }

    /// `operandi.graph.panels`: one line per panel.
    pub(crate) fn schematic_panels_text(&mut self) -> String {
        let before = self.schematics.current();
        let ids: Vec<InstanceId> = self.schematics.ids().collect();
        let mut lines = Vec::new();
        for id in ids {
            self.schematic_checkout(id);
            let i = self.schematics.current_mut();
            let (host, follow) = (i.host, i.follow);
            let path = self.schematic_path();
            let here = path
                .here()
                .map_or(RIG.to_string(), |c| c.address.to_string());
            let page = if here == RIG {
                operandi_core::schematic_pages::pages(&self.editor.scene)
                    .into_iter()
                    .find(|(p, _)| Some(*p) == self.schematic.page)
                    .map_or(DEFAULT_PAGE.to_string(), |(_, name)| name)
            } else {
                DEFAULT_PAGE.to_string()
            };
            lines.push(format!(
                "#{id} {}{}: {} [{}] follow {}{}",
                host.map_or("not shown".into(), Host::name),
                if host.is_some_and(|h| self.schematic_host_shown(h)) {
                    ""
                } else {
                    " (closed)"
                },
                path.text(),
                format_args!("{here}/{page}"),
                if follow { "on" } else { "off" },
                if id == before { " (last used)" } else { "" },
            ));
        }
        self.schematic_checkout(before);
        lines.join("; ")
    }
}

/// The hosts' entry points: each panel kind and window draws through
/// `schematic_host`, so every place a Schematic shows is the one editor.
impl Operandi {
    /// The docked Schematic panel's body (`PanelKind::Schematic`).
    pub(crate) fn schematic_docked_panel(&mut self, ui: &mut Ui) {
        self.schematic_host(Host::Panel, ui);
    }

    /// The Node View tab's body (`PanelKind::NodeView`): a Schematic panel
    /// that opens at a material level; the tab keeps its name so saved
    /// layouts open unchanged until step 6.
    pub(crate) fn node_view_tab(&mut self, ui: &mut Ui) {
        self.schematic_host(Host::NodeView, ui);
    }

    /// F12's window's body.
    pub(crate) fn schematic_window_panel(&mut self, ui: &mut Ui) {
        self.schematic_host(Host::Window(0), ui);
    }

    /// F12 opened the Schematic window: its panel becomes the one rig
    /// commands act on, and shows the rig when it follows the selection.
    pub(crate) fn schematic_window_opened(&mut self) {
        let id = self.schematic_instance_for(Host::Window(0));
        self.schematic_checkout(id);
        let i = self.schematics.current_mut();
        if i.follow {
            i.domain = Domain::Rig;
        }
    }

    /// The Windows pie's Node View zone: Material Group `group` in the Node
    /// View tab's panel.
    pub(crate) fn node_view_tab_show_group(&mut self, group: NodeId) {
        let id = self.schematic_instance_for(Host::NodeView);
        self.schematic_checkout(id);
        self.schematics.current_mut().domain = Domain::Material;
        if !self.schematics.reveal.contains(&Host::NodeView) {
            self.schematics.reveal.push(Host::NodeView);
        }
        self.show_group_level(group);
        self.graph_window.reveal = true;
    }

    /// Whether the current panel is the Node View tab's.
    pub(crate) fn schematic_in_node_view_tab(&self) -> bool {
        self.schematics
            .get(self.schematics.current())
            .and_then(|i| i.host)
            == Some(Host::NodeView)
    }

    /// Brings the panels material entry points chose to the front
    /// (`node_view_frame`); the Node View tab when none was chosen.
    pub(crate) fn schematic_reveal_chosen(&mut self) -> Result<()> {
        let mut hosts = std::mem::take(&mut self.schematics.reveal);
        if hosts.is_empty() {
            hosts.push(Host::NodeView);
        }
        for host in hosts {
            self.schematic_reveal_host(host)?;
        }
        Ok(())
    }

    fn schematic_reveal_host(&mut self, host: Host) -> Result<()> {
        use crate::panel_registry::PanelKind;
        match host {
            Host::Panel => self.reveal_registry_panel(PanelKind::Schematic),
            Host::Window(0) => {
                self.schematic.open = true;
                Ok(())
            }
            // An extra window is open while its panel exists.
            Host::Window(_) => Ok(()),
            Host::NodeView => self.reveal_registry_panel(PanelKind::NodeView),
        }
    }
}
