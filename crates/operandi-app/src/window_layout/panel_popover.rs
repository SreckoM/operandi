//! Panel popovers (Jason, 2026-11-28; the Panels pie): one panel, on its
//! own, as a popover near the pointer, as O opens Viewport Properties
//! (UIC-181). It is an extra copy: the docked panel stays where it is and
//! its tab group is untouched (UIC-184: the same panel, the same
//! settings). Unpinned, it closes on an outside click (UIC-181), on Esc, or
//! when it is opened again. Force Roll-Off also lets the pointer dismiss it; the circle in its title strip pins it
//! where it is, and a pinned one drags by the strip (UIC-185).
//!
//! `operandi.panel.popover panel:<id>` opens it, so any pie slot, button
//! or key can (the Form Editor's Panel popover slots write this line).
//! A kit's panel opens the same way, as `panel:kit.<kit>.<panel>`.
//! Opening another popover while one is pinned keeps the pinned one, so
//! several pinned popovers can float together (UIC-185).
//! Provisional: each panel's size, and that a pinned popover doesn't come
//! back after a relaunch.
use crate::command_handlers::Commands;
use crate::panel_registry::{self, PanelKind};
use crate::*;
use operandi_core::command_registry::{self as table, Area};
use std::sync::Arc;

/// The command that opens a panel popover.
pub(crate) const COMMAND: &str = "operandi.panel.popover";
/// An unpinned popover closes once the pointer is this far outside it.
const ROLL_OFF: f32 = 8.;
/// The popover's top-left sits this far up and left of the pointer, so the
/// pointer starts inside it.
const NEAR_POINTER: Vec2 = vec2(14., 12.);

/// What a panel popover shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum PopPanel {
    /// A registered panel kind (UIC-157) on its own, without its group.
    Kind(PanelKind),
    Toolbox,
    Timeline,
    GraphEditor,
    /// A kit's panel by its id (`<kit>.<panel>`).
    Kit(Arc<str>),
}

impl PopPanel {
    /// Every panel a popover can show, in the Form Editor's order.
    pub(crate) fn all() -> Vec<PopPanel> {
        let mut out = vec![PopPanel::Toolbox];
        out.extend(
            panel_registry::REGISTRY
                .iter()
                // It has its own window (preset_browser.rs).
                .filter(|t| t.kind != PanelKind::PresetBrowser)
                .map(|t| PopPanel::Kind(t.kind)),
        );
        out.extend([PopPanel::Timeline, PopPanel::GraphEditor]);
        out
    }

    /// The panel's name, on its title strip and in the Form Editor.
    pub(crate) fn name(&self) -> &str {
        match self {
            PopPanel::Kind(kind) => panel_registry::panel_type(*kind).name,
            PopPanel::Toolbox => "Toolbox",
            PopPanel::Timeline => "Timeline",
            PopPanel::GraphEditor => "Graph Editor",
            PopPanel::Kit(id) => id,
        }
    }

    /// Its title strip: a kit panel's own label.
    pub(crate) fn title(&self) -> String {
        match self {
            PopPanel::Kit(id) => {
                operandi_core::kit_panel::panel(id).map_or_else(|| id.to_string(), |p| p.decl.label)
            }
            _ => self.name().to_owned(),
        }
    }

    /// The id its command line names: the name in camel case
    /// ("Shader Tree" is shaderTree).
    pub(crate) fn id(&self) -> String {
        match self {
            PopPanel::Kit(id) => return format!("kit.{id}"),
            // Its tab reads "Scenes" since 2026-12-17 (UIC-150); saved pies
            // and keys still say `panel:items`.
            PopPanel::Kind(PanelKind::Items) => return "items".into(),
            _ => {}
        }
        let mut out = String::new();
        for (i, word) in self.name().split_whitespace().enumerate() {
            let mut chars = word.chars();
            if let Some(first) = chars.next() {
                if i == 0 {
                    out.extend(first.to_lowercase());
                } else {
                    out.extend(first.to_uppercase());
                }
                out.push_str(chars.as_str());
            }
        }
        out
    }

    /// The panel named `id` (any case).
    pub(crate) fn from_id(id: &str) -> Option<PopPanel> {
        let id = id.trim().trim_matches(|c| matches!(c, '"' | '{' | '}'));
        // A kit's panel, while its kit is on.
        if let Some(kit) = id.strip_prefix("kit.") {
            return operandi_core::kit_panel::panel(kit).map(|_| PopPanel::Kit(Arc::from(kit)));
        }
        Self::all()
            .into_iter()
            .find(|p| p.id().eq_ignore_ascii_case(id))
    }

    /// The line that opens it.
    pub(crate) fn line(&self) -> String {
        format!("{COMMAND} panel:{}", self.id())
    }

    /// Whether the docked copy stays live while the popover shows (Jason,
    /// 2026-11-28: both stay live). The rest keep one copy's state between
    /// them, so the docked one says it is in the popover instead.
    fn both_live(&self) -> bool {
        matches!(
            self,
            PopPanel::Kind(PanelKind::Items | PanelKind::Properties)
                | PopPanel::Toolbox
                | PopPanel::Timeline
                | PopPanel::GraphEditor
                | PopPanel::Kit(_)
        )
    }

    /// The panel stays available only while its kit declares it (UIC-65).
    fn available(&self) -> bool {
        match self {
            PopPanel::Kit(id) => operandi_core::kit_panel::panel(id).is_some(),
            _ => true,
        }
    }

    /// Its size (provisional): narrow lists, wide strips.
    fn size(&self) -> Vec2 {
        match self {
            PopPanel::Toolbox => vec2(260., 600.),
            PopPanel::Timeline => vec2(900., 200.),
            PopPanel::GraphEditor => vec2(900., 340.),
            PopPanel::Kind(PanelKind::Properties) => vec2(340., 560.),
            PopPanel::Kind(_) => vec2(320., 460.),
            PopPanel::Kit(_) => vec2(340., 520.),
        }
    }
}

/// The panel a line opens, when it is `operandi.panel.popover panel:<id>`
/// (or the id bare).
pub(crate) fn line_panel(line: &str) -> Option<PopPanel> {
    let line = line.trim();
    let (verb, rest) = line.split_once(char::is_whitespace)?;
    if !verb.eq_ignore_ascii_case(COMMAND) {
        return None;
    }
    let rest = rest.trim();
    let id = rest
        .get(..6)
        .filter(|h| h.eq_ignore_ascii_case("panel:"))
        .map_or(rest, |_| &rest[6..]);
    PopPanel::from_id(id)
}

/// The open popover.
#[derive(Clone, Debug)]
pub(crate) struct PanelPopover {
    pub panel: PopPanel,
    /// Its top-left; `None` until it first draws, near the pointer then.
    pub at: Option<Pos2>,
    pub pinned: bool,
    /// The pointer has been over it since it opened: rolling off closes it
    /// only after that.
    entered: bool,
    /// Where it drew last frame.
    pub rect: Option<Rect>,
}

const PANEL_ARGS: &[table::Arg] = &[table::arg("panel", table::ArgType::Text, table::Unit::None)];

/// `operandi.panel.popover panel:<id>`.
pub(crate) fn register(r: &mut Commands) {
    r.add_host_command(
        table::script(
            COMMAND,
            Area::View,
            "Opens panel: (items, properties, toolbox, timeline, graphEditor, shaderTree, groups, meshStack, …, or a kit's kit.<kit>.<panel>) on its own as a popover near the pointer, beside the docked one; again closes it (the Panels pie). A pinned popover stays when another opens.",
        )
        .args(PANEL_ARGS)
        .example("operandi.panel.popover panel:items")
        .operandi()
        .ui(),
        |a, c| {
            let rest = c.rest.trim();
            let id = rest
                .get(..6)
                .filter(|h| h.eq_ignore_ascii_case("panel:"))
                .map_or(rest, |_| &rest[6..]);
            match PopPanel::from_id(id) {
                Some(panel) => a.toggle_panel_popover(panel),
                None => {
                    a.status = format!(
                        "{COMMAND}: no panel {id}; Operandi has {}",
                        PopPanel::all()
                            .iter()
                            .map(|p| p.id())
                            .collect::<Vec<_>>()
                            .join(", ")
                    )
                }
            }
        },
    )
    .unwrap_or_else(|e| panic!("{e}"));
}

impl Operandi {
    /// Open `panel` as a popover near the pointer, or close it when it is
    /// the one open. UIC-181: one unpinned popover at a time.
    pub(crate) fn toggle_panel_popover(&mut self, panel: PopPanel) {
        if self
            .panel_popovers
            .active
            .as_ref()
            .is_some_and(|p| p.panel == panel)
        {
            self.panel_popovers.active = None;
            return;
        }
        if let Some(i) = self
            .panel_popovers
            .pinned
            .iter()
            .position(|p| p.panel == panel)
        {
            self.panel_popovers.pinned.remove(i);
            return;
        }
        if !self.corner.properties.pinned {
            self.close_view_properties();
        }
        // A pinned one stays where it is, beside the new one.
        if let Some(open) = self.panel_popovers.active.take().filter(|p| p.pinned) {
            self.panel_popovers.pinned.push(open);
        }
        self.panel_popovers.active = Some(PanelPopover {
            panel,
            at: None,
            pinned: false,
            entered: false,
            rect: None,
        });
    }

    /// Where a docked copy of `panel` would draw while its popover is
    /// open: a line saying so instead, for the panels that can't yet show
    /// twice (`both_live`). True when it drew the line.
    pub(crate) fn docked_while_popped(&self, ui: &mut Ui, rect: Rect, panel: PopPanel) -> bool {
        if !self.panel_popover_open(&panel) || panel.both_live() {
            return false;
        }
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            format!("{} is open in a popover", panel.name()),
            crate::typography::standard_font(),
            theme::disabled_text(),
        );
        true
    }

    /// Whether `panel`'s popover is open (a pie slot's tick).
    pub(crate) fn panel_popover_open(&self, panel: &PopPanel) -> bool {
        self.panel_popovers
            .active
            .as_ref()
            .is_some_and(|p| &p.panel == panel)
            || self.panel_popovers.pinned.iter().any(|p| &p.panel == panel)
    }

    /// Each frame: draw the pinned popovers and the open one, and close
    /// the open one on an outside click by default. Returns where they are, so
    /// the views leave their clicks alone.
    pub(crate) fn panel_popover_frame(&mut self, ctx: &Context) -> Vec<Rect> {
        self.panel_popovers.pinned.retain(|p| p.panel.available());
        if self
            .panel_popovers
            .active
            .as_ref()
            .is_some_and(|p| !p.panel.available())
        {
            self.panel_popovers.active = None;
        }
        let mut rects = self.pinned_popovers_frame(ctx);
        rects.extend(self.open_popover_frame(ctx));
        rects
    }

    /// The pinned popovers another one opened beside: the circle closes
    /// one, its strip drags it.
    fn pinned_popovers_frame(&mut self, ctx: &Context) -> Vec<Rect> {
        let mut rects = Vec::new();
        for open in self.panel_popovers.pinned.clone() {
            if !self
                .panel_popovers
                .pinned
                .iter()
                .any(|p| p.panel == open.panel)
            {
                continue;
            }
            let (rect, title) = self.draw_popover(ctx, &open);
            rects.push(rect);
            // A command in the body can close any popover and shift the list.
            let Some(i) = self
                .panel_popovers
                .pinned
                .iter()
                .position(|p| p.panel == open.panel)
            else {
                continue;
            };
            let p = &mut self.panel_popovers.pinned[i];
            p.rect = Some(rect);
            p.at = Some(rect.min);
            match title {
                crate::popup_title::TitleAction::Circle => {
                    self.panel_popovers.pinned.remove(i);
                }
                crate::popup_title::TitleAction::Drag(delta) => p.at = Some(rect.min + delta),
                crate::popup_title::TitleAction::None => {}
            }
        }
        rects
    }

    /// One popover's window: its title strip and the panel.
    fn draw_popover(
        &mut self,
        ctx: &Context,
        open: &PanelPopover,
    ) -> (Rect, crate::popup_title::TitleAction) {
        let screen = ctx.content_rect();
        let size = open.panel.size().min(screen.size() - vec2(16., 16.));
        let at = open.at.unwrap_or_else(|| {
            ctx.input(|i| i.pointer.latest_pos())
                .unwrap_or(screen.center())
                - NEAR_POINTER
        });
        let mut title = crate::popup_title::TitleAction::None;
        let area = Id::new(("panel-popover", open.panel.id()));
        let shown = egui::Area::new(area)
            .order(egui::Order::Foreground)
            .constrain_to(screen)
            .fixed_pos(at)
            .show(ctx, |ui| {
                let frame = egui::Frame::popup(ui.style()).fill(theme::popup_fill());
                let inner = size - frame.total_margin().sum();
                frame.show(ui, |ui| {
                    ui.set_min_size(inner);
                    ui.set_max_size(inner);
                    ui.set_clip_rect(ui.max_rect().intersect(ui.clip_rect()));
                    title = crate::popup_title::title_bar(ui, &open.panel.title(), open.pinned);
                    let body = ui.available_rect_before_wrap();
                    let salt = area;
                    let ctx = ui.ctx().clone();
                    crate::tree_list::as_copy(&ctx, salt, || {
                        ui.push_id(salt, |ui| match &open.panel {
                            // Its own tab ids, apart from the docked panel's.
                            PopPanel::Kind(PanelKind::Properties) => {
                                self.properties_body(ui, body, "popover-properties-category")
                            }
                            PopPanel::Kind(kind) => {
                                (panel_registry::panel_type(*kind).draw)(self, ui, body)
                            }
                            PopPanel::Toolbox => self.toolbox(ui),
                            PopPanel::Timeline => self.timeline_ui(ui),
                            PopPanel::GraphEditor => self.graph_editor_ui(ui),
                            PopPanel::Kit(id) => {
                                egui::ScrollArea::vertical()
                                    .auto_shrink([false, false])
                                    .show(ui, |ui| self.kit_panel_ui(ui, id));
                            }
                        })
                    });
                });
            });
        (shown.response.rect, title)
    }

    /// The open popover: pinning, dragging and closing it.
    fn open_popover_frame(&mut self, ctx: &Context) -> Option<Rect> {
        let open = self.panel_popovers.active.clone()?;
        let (rect, title) = self.draw_popover(ctx, &open);
        let Some(p) = self
            .panel_popovers
            .active
            .as_mut()
            .filter(|p| p.panel == open.panel)
        else {
            // A command in the body closed or replaced it.
            return Some(rect);
        };
        p.rect = Some(rect);
        p.at = Some(rect.min);
        match title {
            crate::popup_title::TitleAction::Circle if p.pinned => {
                self.panel_popovers.active = None;
                return Some(rect);
            }
            crate::popup_title::TitleAction::Circle => p.pinned = true,
            // UIC-185: a drag pins it, so it stays where it is dropped.
            crate::popup_title::TitleAction::Drag(delta) => {
                p.pinned = true;
                p.at = Some(rect.min + delta);
            }
            crate::popup_title::TitleAction::None => {}
        }
        let hover = ctx.input(|i| i.pointer.hover_pos());
        let near = |q: Pos2| rect.expand(ROLL_OFF).contains(q);
        if hover.is_some_and(near) {
            p.entered = true;
        }
        if p.pinned {
            return Some(rect);
        }
        // A pop-up opened from one of its fields (a dropdown, the colour
        // picker, a context menu) hangs outside it: that isn't leaving.
        if egui::Popup::is_any_open(ctx) || crate::colour_picker::is_open() {
            return Some(rect);
        }
        let entered = p.entered;
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            self.panel_popovers.active = None;
            return Some(rect);
        }
        let clicked_outside = ctx.input(|i| {
            i.pointer.any_click() && i.pointer.interact_pos().is_some_and(|q| !rect.contains(q))
        });
        // Force Roll-Off also closes on pointer movement after entry,
        // except during a drag.
        let rolled_off = !self.ui_preferences.click_off()
            && entered
            && !ctx.input(|i| i.pointer.any_down())
            && hover.is_some_and(|q| !near(q));
        if rolled_off || clicked_outside {
            self.panel_popovers.active = None;
        }
        Some(rect)
    }
}
