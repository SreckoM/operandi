//! The Schematic window (RG-70..72, BEHAVIOR-SCHEMATIC, F12): one
//! workspace page at a time (SC-01, SC-75), its nodes at their saved
//! places (SC-91), wires between them and marked stubs for wires leaving
//! the page (SC-14). Pages, places, wiring, unwiring, adding modifiers
//! and deleting pieces each run one `operandi.rig.*` line (UIC-160), so
//! undo, scripts and the bridge agree. Pan and zoom are the view's own,
//! per page, for the session (SC-68). A floating window (UIC-183),
//! hidden with the animation switch.
use super::schematic_channel_pick::side_ports;
use crate::command_handlers::Commands;
use crate::*;
use operandi_core::command_registry::{self as table, Area};
use operandi_core::rig_schematic::{self, Schematic, WORLD, driver_projection};
use operandi_core::schematic_layout::{ADD, Metrics};
use operandi_core::schematic_pages::{self, PageId, PageView};
use std::collections::{BTreeMap, BTreeSet};

/// A wire's selection: the piece it belongs to and its port ("out" for
/// a piece's output).
pub(super) type WireSelection = (u64, String);

/// The empty Schematic's area (no page yet).
struct CanvasArea {
    rect: Rect,
    response: egui::Response,
    painter: egui::Painter,
}

/// The Edit Expression prompt (#1194): which piece, the text, and why the
/// last OK was refused.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct ExpressionEdit {
    pub(crate) piece: u64,
    pub(crate) text: String,
    pub(crate) error: Option<String>,
}

/// The line that sets Expression piece `piece`'s formula to `text`, or
/// why `text` can't be one (#1194).
pub(crate) fn expression_line(piece: u64, text: &str) -> std::result::Result<String, String> {
    let text = text.trim();
    if text.is_empty() {
        return Err("Type a formula, like a * 2".into());
    }
    // The command line quotes the formula in braces.
    if text.contains(['{', '}']) {
        return Err("A formula can't contain { or }".into());
    }
    operandi_core::rig_expression::Expr::parse(text)
        .map_err(|e| format!("Error at {}: {}", e.position + 1, e.message))?;
    Ok(format!(
        "operandi.rig.modifierSet piece:{piece} expr:{{{text}}}"
    ))
}

#[derive(Default)]
pub(crate) struct SchematicView {
    pub(crate) open: bool,
    /// The page shown; `None` until one is picked (then the first, SC-75).
    pub(crate) page: Option<PageId>,
    /// Pan (points) and zoom per page, for the session (SC-68).
    views: BTreeMap<PageId, (Vec2, f32)>,
    /// The shown page and the scene state it was worked out for (a hash).
    cache: Option<(u64, PageId, PageView)>,
    /// The canvas's gesture in progress (a node or wire drag, a pan).
    pub(super) canvas: crate::node_canvas::gesture::CanvasState,
    /// The nodes and wires selected on the canvas, for the session
    /// (NG-160..165; Delete deletes the nodes, NG-200).
    pub(super) selected_nodes: BTreeSet<String>,
    pub(super) selected_wires: BTreeSet<WireSelection>,
    /// X was pressed: the next left-drag draws the cut line (NG-184a).
    pub(crate) cut_armed: bool,
    /// The toolbar's Delete was pressed: the canvas deletes the selection
    /// on its next frame, where it knows the page.
    pub(super) delete_requested: bool,
    /// P was pressed over a Schematic: the toolbar pins or unpins the
    /// selected nodes on its next frame, where it knows the page (NG-212e).
    pub(super) pin_requested: bool,
    /// `operandi.graph.view` or a minimap click (NG-152a): the page
    /// point the canvas centres on its next frame, where it knows its size.
    pub(crate) view_center: Option<[f32; 2]>,
    /// Where the minimap was drawn last frame, in points (NG-135a).
    pub(crate) minimap_rect: Option<eframe::egui::Rect>,
    /// The minimap's saved place when a move or resize started, to tell
    /// a real move from a click.
    pub(super) minimap_start: Option<Option<[i32; 4]>>,
    /// While a press in the minimap is held: the map's fit when it
    /// started (kept, so the map doesn't rescale under the pointer as the
    /// view moves) and where the pointer grabbed the visible area,
    /// relative to its centre, in page units.
    pub(super) minimap_hold: Option<(super::schematic_minimap::MapFit, eframe::egui::Vec2)>,
    /// The channel menu of an item's "+" (NG-178), open until a pick or
    /// a cancel.
    pub(super) pick: Option<super::schematic_channel_pick::ChannelPick>,
    /// A wire let go on an input that already has one, waiting for the
    /// Replace Wire answer (Sylvain, 2026-12-17).
    pub(super) replace: Option<super::schematic_replace_wire::ReplaceWire>,
    /// A wire dragged out of the channel menu, and the port under it on
    /// the canvas last frame.
    pub(super) menu_wire: Option<super::schematic_menu_wire::MenuWire>,
    pub(super) wire_target: Option<crate::node_canvas::model::PortRef>,
    /// A nodegraph port being named (NG-188), and the canvas's last
    /// page-to-screen transform, to place one from a menu wire.
    pub(super) port_draft: Option<super::schematic_ng_ports::PortDraft>,
    /// An input's list of nodegraph ports to use (NG-189).
    pub(super) port_choice: Option<super::schematic_ng_ports::PortChoice>,
    /// The nodegraph port under the pointer last frame: its instances
    /// and source are lit (NG-127c).
    pub(super) port_hover: Option<u64>,
    /// NG-127b: while a node is Cmd-dragged, the group it would enter
    /// and the one it would leave (none for the top of the level).
    pub(super) group_drop: Option<(Option<u64>, Option<u64>)>,
    /// A group's or group port's name being typed (NG-217).
    pub(super) group_typing: Option<super::schematic_group_props::Typing>,
    /// The group the canvas is inside (NG-216; none: the top of the
    /// level), and the views of the levels above it, brought back on the
    /// way out (NG-82).
    pub(crate) inside: Option<u64>,
    pub(super) outer_views: Vec<(Vec2, f32)>,
    /// A group port's name being typed in its bank (NG-127e).
    pub(super) bank_typing: Option<super::schematic_group_props::BankTyping>,
    /// A group input's own value while it's dragged or typed (NG-56).
    pub(super) group_value: Option<f64>,
    /// A selected port's name being typed in its properties (NG-189).
    pub(super) port_name: Option<(u64, String)>,
    pub(super) transform: Option<crate::node_canvas::view::Transform>,
    /// What the right-click menu is for (a node key, or "" for the page).
    pub(super) menu: Option<(String, Pos2)>,
    /// A workspace name being typed: (renaming which, the text).
    naming: Option<(Option<u64>, String)>,
    /// An Expression modifier's formula being typed (#1194).
    pub(crate) expression_edit: Option<ExpressionEdit>,
    /// Lines that need the workspace a page save just made: `{ws}` in
    /// them is replaced by its id.
    pub(crate) after_save: Vec<String>,
    /// Fit on the next frame: all nodes, or only the selected (SC-66).
    pub(crate) fit: Option<bool>,
    pub(crate) frame_target: bool,
    /// The middle of the view last frame, in page units: where added
    /// nodes land (SC-13).
    pub(super) centre: [f32; 2],
    /// What the last Add did, shown on the page (Jason, 2026-11-25: the
    /// Add buttons gave no sign they had worked).
    pub(crate) note: Option<String>,
    /// A modifier just added from Add ▾: it is put on the page in the
    /// middle of the view once it exists.
    place_new_piece: bool,
    /// Lines being folded into one undo step: the history mark before
    /// the first and the step's name (`schematic_select::folded`).
    fold: Option<(u64, String)>,
    /// The node expanded on a compact page (NG-76a), for the session.
    pub(crate) expanded: Option<String>,
}

/// `operandi.rig.schematicFit`'s argument.
const FIT_ARGS: &[table::Arg] = &[table::opt(
    "selected",
    table::ArgType::Bool,
    table::Unit::None,
    Some("false"),
)];

pub(crate) fn register(r: &mut Commands) {
    r.add_host_command(
        table::script(
            "operandi.rig.schematicView",
            Area::Items,
            "Shows or hides the Schematic (RG-70): workspace pages of rig pieces and items as nodes and wires.",
        )
        .operandi()
        .ui(),
        |a, _| {
            if !crate::anim_switch::enabled() {
                a.status = "Animation is off (OPERANDI_ANIMATION=0 in the environment)".into();
                return;
            }
            // Docked (the Windows pie): it shows there, not in a window.
            if a.registry_panel_open(crate::panel_registry::PanelKind::Schematic) {
                a.status = "The Schematic is docked in the main window".into();
                return;
            }
            a.schematic.open = !a.schematic.open;
            if a.schematic.open {
                // One Schematic 5A: the window's panel shows the rig
                // unless its Follow selection is off.
                a.schematic_window_opened();
            }
        },
    )
    .unwrap_or_else(|e| panic!("{e}"));
    r.add_host_command(
        table::script(
            "operandi.rig.schematicFit",
            Area::Items,
            "Frames the Schematic page's nodes (SC-66): all of them, or with selected:true only the selected nodes.",
        )
        .args(FIT_ARGS)
        .operandi()
        .ui(),
        |a, args| {
            let rest = args.rest.to_lowercase();
            let selected = rest.contains("selected:true") || rest.contains("selected:1");
            a.schematic_route_rig();
            a.schematic.fit = Some(selected);
        },
    )
    .unwrap_or_else(|e| panic!("{e}"));
}

impl SchematicView {
    /// The page view last worked out for the shown page.
    pub(crate) fn shown_page_view(&self) -> Option<&PageView> {
        self.cache.as_ref().map(|(_, _, v)| v)
    }

    pub(super) fn view(&self, page: PageId) -> (Vec2, f32) {
        self.views.get(&page).copied().unwrap_or((Vec2::ZERO, 1.))
    }

    pub(super) fn set_view(&mut self, page: PageId, pan: Vec2, zoom: f32) {
        self.views.insert(page, (pan, zoom));
    }

    /// Turns each page's pan with its layout when the flow switches, so
    /// the view keeps looking at the same nodes (NG-44).
    pub(super) fn turn_views(&mut self) {
        let turn = |pan: &mut Vec2| *pan = Vec2::new(pan.y, pan.x);
        self.views.values_mut().for_each(|(pan, _)| turn(pan));
        self.outer_views.iter_mut().for_each(|(pan, _)| turn(pan));
        self.centre = [self.centre[1], self.centre[0]];
        // A drag started in the old axes can't commit in the new ones.
        self.canvas = Default::default();
    }
}

/// The line that joins an output port to an input port, or why not.
pub(crate) fn connect_line(
    s: &Schematic,
    from: &str,
    from_port: &str,
    to: &str,
    to_port: &str,
) -> std::result::Result<String, String> {
    let node = |k: &str| s.nodes.iter().find(|n| n.key == k);
    let (Some(a), Some(b)) = (node(from), node(to)) else {
        return Err("That node is gone".into());
    };
    if driver_projection::parse(from).is_some() || driver_projection::parse(to).is_some() {
        return kit_driver_line(a, from_port, b, to_port);
    }
    match (a.piece, b.piece) {
        // A channel into a modifier input (or a link's driver).
        (false, true) => {
            if from_port == WORLD || from_port == ADD {
                return Err("Pick one of the item's channels to wire".into());
            }
            if b.kind.as_deref().is_some_and(|k| k.starts_with("mod.")) {
                Ok(format!(
                    "operandi.rig.modifierSet piece:{} inputs:{to_port}={}:{from_port}",
                    b.id, a.id
                ))
            } else {
                Err("Wire constraints from the Rig menu (Animate > Constrain)".into())
            }
        }
        // A modifier's output into an item channel.
        (true, false) => {
            if !a.kind.as_deref().is_some_and(|k| k.starts_with("mod.")) {
                return Err("That piece's output is its item's world".into());
            }
            if to_port == WORLD {
                return Err("Pick a channel to drive".into());
            }
            Ok(format!(
                "operandi.rig.modifierSet piece:{} output:{}:{to_port}",
                a.id, b.id
            ))
        }
        // Channel to channel: a direct link (RG-50).
        (false, false) => {
            if [from_port, to_port].contains(&WORLD) {
                return Err("Link channels, not worlds".into());
            }
            Ok(format!(
                "operandi.rig.linkAdd driven:{}:{to_port} driver:{}:{from_port}",
                b.id, a.id
            ))
        }
        (true, true) => Err("Wire pieces through an item's channels".into()),
    }
}

// UIC-160: releasing a wire records the same command as scripts.
fn kit_driver_line(
    from: &rig_schematic::Node,
    from_port: &str,
    to: &rig_schematic::Node,
    to_port: &str,
) -> Result<String> {
    let source = driver_projection::parse(&from.key).ok_or("Start at a kit driver output")?;
    let target = driver_projection::parse(&to.key).ok_or("Drop on a kit driver input")?;
    let output = from
        .outputs
        .iter()
        .position(|port| port == from_port)
        .ok_or("Driver output is gone")?;
    let input = to
        .inputs
        .iter()
        .position(|port| port == to_port)
        .ok_or("Driver input is gone")?;
    Ok(format!(
        "operandi.kit.driverWire source:{} sourceSlot:{} output:{output} target:{} targetSlot:{} input:{input}",
        source.item, source.slot, target.item, target.slot,
    ))
}

/// `key@x/y` pairs for `schematicPlace` / `workspaceAdd`.
pub(super) fn place_arg<'a>(
    places: impl IntoIterator<Item = (&'a String, &'a [f32; 2])>,
) -> String {
    let list: Vec<String> = places
        .into_iter()
        .map(|(k, p)| format!("{k}@{}/{}", p[0].round(), p[1].round()))
        .collect();
    format!("{{{}}}", list.join(","))
}

/// The name an unsaved page is saved under.
/// How wide the Edit Expression field is, in points: room for a typical
/// formula without the prompt filling the page.
const EXPRESSION_FIELD_WIDTH: f32 = 320.;

/// A Math operation's name in the Schematic's menu (#1193).
fn math_op_label(op: &str) -> &'static str {
    match op {
        "subtract" => "Subtract",
        "multiply" => "Multiply",
        "divide" => "Divide",
        "min" => "Minimum",
        "max" => "Maximum",
        "power" => "Power",
        _ => "Add",
    }
}

/// The line that sets Math piece `id`'s operation to `op` (#1193).
pub(crate) fn math_op_line(id: &str, op: &str) -> String {
    format!("operandi.rig.modifierSet piece:{id} op:{op}")
}

fn page_name(page: PageId) -> &'static str {
    match page {
        PageId::Unplaced => "Unplaced",
        _ => "Workspace",
    }
}

impl Operandi {
    pub(crate) fn schematic_window(&mut self, ctx: &Context) {
        if !self.schematic.open || !crate::anim_switch::enabled() {
            return;
        }
        // Docked in the main window: shown there instead (window_pie.rs).
        if self.registry_panel_open(crate::panel_registry::PanelKind::Schematic) {
            self.schematic.open = false;
            return;
        }
        const PLACE: &str = "schematic";
        let place = self.palettes.places.get(PLACE).copied();
        let size = place.map_or([900., 520.], |p| p.size);
        let spec = crate::floating::OsWindow {
            id: egui::ViewportId::from_hash_of("operandi-schematic"),
            title: "Schematic".into(),
            size,
            position: place.and_then(|p| p.position),
            min_size: [420., 260.],
        };
        let shown = self.os_window(ctx, spec, |app, ctx| {
            egui::CentralPanel::default()
                .frame(
                    egui::Frame::side_top_panel(&ctx.style())
                        .fill(ctx.style().visuals.panel_fill)
                        .inner_margin(4.),
                )
                .show(ctx, |ui| app.schematic_window_panel(ui));
        });
        let mut place = place.unwrap_or(crate::palettes::Place {
            size,
            position: None,
        });
        if let Some(s) = shown.size
            && s.iter().all(|v| *v >= 100.)
        {
            place.size = s;
        }
        if let Some(at) = shown.position {
            place.position = Some(at);
        }
        self.palettes.places.insert(PLACE.into(), place);
        if !shown.open {
            self.schematic.open = false;
        }
    }

    /// The Schematic as a docked panel (`PanelKind::Schematic`).
    pub(crate) fn schematic_panel(&mut self, ui: &mut Ui) {
        if crate::anim_switch::enabled() {
            self.schematic_ui(ui);
        } else {
            ui.label("Animation is off (OPERANDI_ANIMATION=0 in the environment)");
        }
    }

    /// What the shown page holds, worked out again only when the rig or
    /// the item names change.
    pub(crate) fn schematic_page(&mut self, page: PageId) -> PageView {
        use std::hash::{Hash, Hasher};
        let scene = &self.editor.scene;
        let catalog = self.editor.eval.driver_catalog();
        let mut h = std::collections::hash_map::DefaultHasher::new();
        serde_json::to_string(&scene.animation.rig)
            .unwrap_or_default()
            .hash(&mut h);
        for i in &scene.items {
            (i.id, &i.name).hash(&mut h);
            if !i.common.kit_drivers.is_empty() {
                serde_json::to_string(&i.common.kit_drivers)
                    .unwrap_or_default()
                    .hash(&mut h);
            }
        }
        format!("{catalog:?}").hash(&mut h);
        let (_, problems) = self.editor.eval.driver_diagnostics();
        problems.hash(&mut h);
        let hash = h.finish();
        if let Some((k, p, view)) = &self.schematic.cache
            && *k == hash
            && *p == page
        {
            return view.clone();
        }
        let mut view =
            schematic_pages::page_with_drivers(scene, page, &Metrics::default(), &catalog);
        driver_projection::mark_problems(&mut view.schematic, &problems);
        self.schematic.cache = Some((hash, page, view.clone()));
        view
    }

    /// The line that saves `places` on the page: a move on a saved page,
    /// or, on a page not saved yet, the whole page as a new workspace
    /// (the moved places included), so it is never re-arranged after.
    pub(super) fn schematic_save_line(
        &mut self,
        page: PageId,
        view: &PageView,
        places: &[(String, [f32; 2])],
    ) -> String {
        match page {
            PageId::Saved(ws) => format!(
                "operandi.rig.schematicPlace workspace:{ws} place:{}",
                place_arg(places.iter().map(|(k, p)| (k, p)))
            ),
            _ => {
                let mut all = view.positions.clone();
                for (k, p) in places {
                    all.insert(k.clone(), *p);
                }
                format!(
                    "operandi.rig.workspaceAdd name:{{{}}} place:{}",
                    page_name(page),
                    place_arg(all.iter())
                )
            }
        }
    }

    /// `operandi.rig.schematicChannels` for a channel drop at page point
    /// `at` (#54), on the page's workspace (`{ws}`). The label's own
    /// channels, or every selected channel when it was one of them.
    pub(crate) fn schematic_channels_line(
        &mut self,
        drag: &crate::form::rows::ChannelDrag,
        at: Pos2,
    ) -> Option<String> {
        self.schematic_channels_line_as(drag, at, false)
    }

    /// [`Self::schematic_channels_line`], mapping the channels as inputs
    /// when `input` (NG-177: dropped on the upstream half of their node).
    pub(crate) fn schematic_channels_line_as(
        &mut self,
        drag: &crate::form::rows::ChannelDrag,
        at: Pos2,
        input: bool,
    ) -> Option<String> {
        let channels: Vec<String> = if drag.selected {
            self.editor
                .anim
                .selected_channels
                .iter()
                .map(|k| k.text())
                .collect()
        } else {
            drag.channels.clone()
        };
        if channels.is_empty() {
            return None;
        }
        self.schematic.note = Some(format!(
            "Mapped {} channel{} as {}",
            channels.len(),
            if channels.len() == 1 { "" } else { "s" },
            if input { "inputs" } else { "outputs" }
        ));
        Some(format!(
            "operandi.rig.schematicChannels workspace:{{ws}} channels:{} at:{}/{}{}",
            channels.join(","),
            at.x.round(),
            at.y.round(),
            if input { " as:input" } else { "" }
        ))
    }

    /// Runs `line` on the page's workspace (`{ws}`), saving an unsaved
    /// page first.
    pub(super) fn schematic_on_page(
        &mut self,
        page: PageId,
        view: &PageView,
        line: String,
        lines: &mut Vec<String>,
    ) {
        match page {
            PageId::Saved(ws) => lines.push(line.replace("{ws}", &ws.to_string())),
            _ => {
                lines.push(self.schematic_save_line(page, view, &[]));
                self.schematic.after_save.push(line);
            }
        }
    }

    pub(crate) fn schematic_ui(&mut self, ui: &mut Ui) {
        let mut lines: Vec<String> = Vec::new();
        let pages = schematic_pages::pages(&self.editor.scene);
        let page = self
            .schematic
            .page
            .filter(|p| pages.iter().any(|(q, _)| q == p))
            .or(pages.first().map(|p| p.0));
        self.schematic.page = page;
        let view = page.map(|p| self.schematic_page(p)).unwrap_or_default();
        self.schematic_toolbar(ui, &pages, page, &view, &mut lines);
        // The canvas takes the rest of the panel.
        let area = ui.available_rect_before_wrap();
        crate::input_devices::key_dispatch::note_schematic_rect(ui.ctx(), area);
        if let Some(page) = page {
            self.schematic_canvas(ui, page, &view, &mut lines);
        } else {
            self.schematic.fit = None;
            let (rect, response) =
                ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
            let painter = ui.painter_at(rect);
            painter.rect_filled(rect, 0., ui.visuals().extreme_bg_color);
            let canvas = CanvasArea {
                rect,
                response,
                painter,
            };
            self.schematic_empty(ui, &canvas, &mut lines);
        }
        self.schematic_popups(ui, &view, page, &mut lines);
        self.schematic_replace_dialog(&ui.ctx().clone(), &mut lines);
        // The lines run after the panel was drawn: draw it again with
        // what they changed, not at the next pointer move.
        if !lines.is_empty() {
            ui.ctx().request_repaint();
        }
        self.schematic_run(lines);
    }

    fn schematic_frame_hint(&self, action: &str) -> String {
        match self.bindings.get(action).filter(|key| !key.is_empty()) {
            Some(chord) => format!("{action} · {chord}"),
            None => action.to_owned(),
        }
    }

    /// UIC-70/160: the floating canvas shares the docked canvas's key map:
    /// the Frame keys at the rig level (`rig`), and the go-out key at every
    /// level (One Schematic 5A).
    pub(crate) fn schematic_floating_frame_keys(&mut self, ctx: &Context, rig: bool) {
        if self.text_editor_focused(ctx) || egui::Popup::is_any_open(ctx) {
            return;
        }
        let targets = (
            self.schematic.frame_target,
            self.panel_target,
            self.corner.target,
            self.corner.target_pointer,
        );
        let scope = self.key_scope(ctx);
        (
            self.schematic.frame_target,
            self.panel_target,
            self.corner.target,
            self.corner.target_pointer,
        ) = targets;
        let lines = ctx.input(|i| {
            i.events
                .iter()
                .filter_map(|event| {
                    let egui::Event::Key {
                        key,
                        modifiers,
                        pressed: true,
                        repeat: false,
                        ..
                    } = event
                    else {
                        return None;
                    };
                    let digit = crate::input_devices::input::physical_digit(*key);
                    let press = crate::input_devices::key_dispatch::KeyPress {
                        key: *key,
                        modifiers: *modifiers,
                        digit: digit.is_some(),
                        location: crate::input_devices::input::key_location(digit, None),
                    };
                    let commands = self.key_event_commands(&scope, press);
                    match commands.as_slice() {
                        [line] if rig && line.starts_with("operandi.rig.schematicFit ") => {
                            Some(line.clone())
                        }
                        [line] if line == "operandi.graph.levelUp" => Some(line.clone()),
                        _ => None,
                    }
                })
                .collect::<Vec<_>>()
        });
        for line in lines {
            self.execute_from(operandi_core::Source::Key, &line);
        }
    }

    fn schematic_toolbar(
        &mut self,
        ui: &mut Ui,
        pages: &[(PageId, String)],
        page: Option<PageId>,
        view: &PageView,
        lines: &mut Vec<String>,
    ) {
        // The top row: page selector, New Workspace…, Add, Add Selected,
        // Add Rig, Arrange, Fit (SC-02, SC-10, SC-12, SC-17, SC-60, SC-66).
        ui.horizontal(|ui| {
            let name = page
                .and_then(|p| pages.iter().find(|q| q.0 == p))
                .map_or("No workspace", |p| p.1.as_str());
            egui::ComboBox::from_id_salt("schematic-page")
                .selected_text(name)
                .show_ui(ui, |ui| {
                    for (id, label) in pages {
                        if ui.selectable_label(page == Some(*id), label).clicked() {
                            self.schematic.page = Some(*id);
                        }
                    }
                })
                .response
                .on_hover_text("The workspace shown (SC-02): each page shows only the nodes put on it");
            if ui
                .button("New Workspace…")
                .on_hover_text("Add an empty workspace page, asking for its name\noperandi.rig.workspaceAdd")
                .clicked()
            {
                self.schematic.naming = Some((None, "Workspace".into()));
            }
            use crate::unavailable::{Gate, unless};
            let item = self.editor.scene.selection.item
                .unwrap_or(operandi_core::rig::UNBOUND_MODIFIER_ITEM);
            // UIC-04, UIC-160: explain how to wire the new node and record
            // its owner explicitly, even when there is no selected item.
            let r = ui
                .button("Add ▾")
                .on_hover_text("Add a modifier to this page. Wire it by dragging from port to port (RG-71)\noperandi.rig.modifierAdd");
            egui::Popup::menu(&r).show(|ui| {
                for kind in operandi_core::rig::MODIFIERS {
                    if ui.button(operandi_core::rig::label(kind)).clicked() {
                        lines.push(format!(
                            "operandi.rig.modifierAdd kind:{} item:{item}",
                            &kind[4..]
                        ));
                        self.schematic.place_new_piece = true;
                        ui.close();
                    }
                }
            });
            let selected: Vec<String> = self
                .editor
                .scene
                .selected_items()
                .into_iter()
                .map(|id| format!("item:{id}"))
                .collect();
            let none_selected =
                unless(!selected.is_empty(), "Select items in a 3D view or the Items list first");
            if ui
                .gated(none_selected, egui::Button::new("Add Selected"))
                .on_hover_text("Put the selected items on this page, in the middle of the view (SC-10)\noperandi.rig.schematicPlace")
                .clicked()
            {
                self.schematic_add(page, view, &selected, lines);
            }
            if ui
                .gated(none_selected, egui::Button::new("Add Rig"))
                .on_hover_text("Put the selected items' rig pieces on this page with the items they use, arranged (SC-17)\noperandi.rig.schematicPlace")
                .clicked()
            {
                let full = rig_schematic::build(&self.editor.scene);
                let mut keys = selected.clone();
                for w in &full.wires {
                    let piece = if selected.contains(&w.from) {
                        &w.to
                    } else if selected.contains(&w.to) {
                        &w.from
                    } else {
                        continue;
                    };
                    for x in full.wires.iter().filter(|x| &x.from == piece || &x.to == piece) {
                        for k in [&x.from, &x.to] {
                            if !keys.contains(k) {
                                keys.push(k.clone());
                            }
                        }
                    }
                }
                self.schematic_add(page, view, &keys, lines);
            }
            if let Some(p) = page
                && ui
                    .button("Arrange")
                    .on_hover_text("Lay out the selected nodes by data flow, or the whole page when nothing is selected (NG-212d)\noperandi.rig.schematicArrange")
                    .clicked()
                && let Some(line) = self.schematic_arrange_line(view)
            {
                self.schematic_on_page(p, view, line, lines);
            }
            if let Some(p) = page {
                self.schematic_pin_buttons(ui, p, view, lines);
            }
            if ui
                .button("Fit")
                .on_hover_text(format!(
                    "{}\n{}\noperandi.rig.schematicFit",
                    self.schematic_frame_hint("Frame All"),
                    self.schematic_frame_hint("Frame Selection"),
                ))
                .clicked()
            {
                let only = ui.input(|i| i.modifiers.shift);
                lines.push(format!("operandi.rig.schematicFit selected:{only}"));
            }
            self.schematic_select_buttons(ui, lines);
            self.schematic_display_buttons(ui, lines);
            self.schematic_show_menu(ui, page, view, lines);
        });
    }

    fn schematic_empty(&mut self, ui: &Ui, canvas: &CanvasArea, lines: &mut Vec<String>) {
        // #54: channels dropped on an empty Schematic start a workspace.
        if let Some(drag) = canvas
            .response
            .dnd_release_payload::<crate::form::rows::ChannelDrag>()
            && let Some(line) = self.schematic_channels_line(&drag, Pos2::ZERO)
        {
            lines.push("operandi.rig.workspaceAdd name:Workspace".into());
            self.schematic.after_save.push(line);
        }
        canvas.painter.text(
            canvas.rect.center(),
            egui::Align2::CENTER_CENTER,
            "No rig yet. Select items and use Add Selected, or New Workspace…",
            egui::FontId::proportional(13.),
            ui.visuals().weak_text_color(),
        );
    }

    /// Puts `keys` on the page, arranged (SC-10, SC-17); with no page yet,
    /// a new workspace holding them.
    pub(crate) fn schematic_add(
        &mut self,
        page: Option<PageId>,
        view: &PageView,
        keys: &[String],
        lines: &mut Vec<String>,
    ) {
        // Only what isn't on the page yet; it lands in the middle of the
        // view (SC-13), laid out together (SC-60).
        let new: Vec<String> = keys
            .iter()
            .filter(|k| !view.positions.contains_key(*k))
            .cloned()
            .collect();
        if new.is_empty() {
            self.schematic.note = Some(if keys.is_empty() {
                "Nothing to add: select items first".into()
            } else {
                "Already on this page".into()
            });
            return;
        }
        let c = self.schematic.centre;
        let places: Vec<(String, [f32; 2])> =
            schematic_pages::arranged(&self.editor.scene, &new, &Metrics::default())
                .into_iter()
                .map(|(k, p)| (k, [p[0] + c[0] - 100., p[1] + c[1] - 60.]))
                .collect();
        let place = place_arg(places.iter().map(|(k, p)| (k, p)));
        self.schematic.note = Some(format!(
            "Added {} node{} to this page",
            new.len(),
            if new.len() == 1 { "" } else { "s" }
        ));
        match page {
            Some(p) => self.schematic_on_page(
                p,
                view,
                format!("operandi.rig.schematicPlace workspace:{{ws}} place:{place} pinned:false"),
                lines,
            ),
            None => lines.push(format!(
                "operandi.rig.workspaceAdd name:Workspace place:{place}"
            )),
        }
    }

    /// Runs the frame's lines; a line that made a workspace shows it and
    /// runs what was waiting for it.
    pub(crate) fn schematic_run(&mut self, lines: Vec<String>) {
        for l in lines {
            self.schematic_run_one(&l);
        }
        self.schematic.after_save.clear();
    }

    fn schematic_run_one(&mut self, l: &str) {
        // Lines between the fold marks are one undo step (step 5B).
        if let Some(label) = l.strip_prefix(super::schematic_select::FOLD_BEGIN) {
            self.schematic.fold = Some((self.editor.history_mark(), label.to_owned()));
            return;
        }
        if l == super::schematic_select::FOLD_END {
            if let Some((mark, label)) = self.schematic.fold.take()
                && self.editor.steps_since(mark) > 0
            {
                operandi_core::command_exec::fold_steps(&mut self.editor, mark, &label);
            }
            return;
        }
        let before = self.editor.scene.animation.rig.workspaces.len();
        let pieces = self.editor.scene.animation.rig.pieces.len();
        self.schematic_execute_counted(l);
        // A modifier from Add ▾: onto this page, mid-view.
        if l.starts_with("operandi.rig.modifierAdd")
            && std::mem::take(&mut self.schematic.place_new_piece)
            && self.editor.scene.animation.rig.pieces.len() > pieces
            && let Some(p) = self.editor.scene.animation.rig.pieces.last()
        {
            let key = format!("piece:{}", p.id);
            let new_expression = (p.kind == "mod.expression").then_some(p.id);
            let page = self.schematic.page;
            let view = page.map(|p| self.schematic_page(p)).unwrap_or_default();
            let mut more = Vec::new();
            self.schematic_add(page, &view, &[key], &mut more);
            self.schematic.note = Some("Added the modifier; drag from a port to wire it".into());
            // #1194: a new Expression asks for its formula straight away.
            if let Some(id) = new_expression {
                self.open_expression_edit(id);
            }
            for m in more {
                self.schematic_run_one(&m);
            }
            return;
        }
        let rig = &self.editor.scene.animation.rig;
        if l.starts_with("operandi.rig.workspaceAdd") && rig.workspaces.len() > before {
            let ws = rig.workspaces.last().expect("added").id;
            self.schematic.page = Some(PageId::Saved(ws));
            for waiting in std::mem::take(&mut self.schematic.after_save) {
                self.execute(&waiting.replace("{ws}", &ws.to_string()));
            }
        }
    }

    /// The right-click menu, the channel pick and the name prompt.
    fn schematic_popups(
        &mut self,
        ui: &mut Ui,
        view: &PageView,
        page: Option<PageId>,
        lines: &mut Vec<String>,
    ) {
        self.schematic_context_menu(ui, view, page, lines);
        self.schematic_channel_menu(ui, &view.schematic, lines);
        self.schematic_port_dialog(ui, view, page, lines);
        self.schematic_port_choice(ui, view, page, lines);
        self.schematic_workspace_prompt(ui, lines);
        self.schematic_expression_prompt(ui, lines);
    }

    fn schematic_context_menu(
        &mut self,
        ui: &Ui,
        view: &PageView,
        page: Option<PageId>,
        lines: &mut Vec<String>,
    ) {
        // The right-click menu (never empty, UIC-07).
        if let Some((key, at_pos)) = self.schematic.menu.clone() {
            let mut close = false;
            let saved = match page {
                Some(PageId::Saved(ws)) => Some(ws),
                _ => None,
            };
            egui::Area::new(egui::Id::new("schematic-menu"))
                .fixed_pos(at_pos)
                .order(egui::Order::Foreground)
                .show(ui.ctx(), |ui| {
                    egui::Frame::menu(ui.style()).show(ui, |ui| {
                        if let Some(id) = key.strip_prefix("piece:") {
                            if self.schematic_math_menu(ui, id, lines)
                                || self.schematic_expression_menu(ui, id)
                            {
                                close = true;
                            }
                            if ui
                                .button("Delete Piece")
                                .on_hover_text("Delete the rig piece and its wires from the scene\noperandi.rig.remove")
                                .clicked()
                            {
                                lines.push(format!("operandi.rig.remove piece:{id}"));
                                close = true;
                            }
                        } else if let Some(id) = key.strip_prefix("item:")
                            && ui.button("Select").clicked()
                        {
                            lines.push(format!("select.item {id}"));
                            close = true;
                        }
                        if !key.is_empty()
                            && let Some(p) = page
                            && ui
                                .button("Remove from Page")
                                .on_hover_text("Take the node off this page only; the scene keeps it (NG-201)\noperandi.rig.schematicRemove")
                                .clicked()
                        {
                            self.schematic_on_page(
                                p,
                                view,
                                format!("operandi.rig.schematicRemove workspace:{{ws}} nodes:{{{key}}}"),
                                lines,
                            );
                            close = true;
                        }
                        if key.is_empty()
                            && let Some(ws) = saved
                        {
                            if ui
                                .button("Rename Workspace…")
                                .on_hover_text("operandi.rig.workspaceRename")
                                .clicked()
                            {
                                let name = self
                                    .editor
                                    .scene
                                    .animation
                                    .rig
                                    .workspaces
                                    .iter()
                                    .find(|w| w.id == ws)
                                    .map(|w| w.name.clone())
                                    .unwrap_or_default();
                                self.schematic.naming = Some((Some(ws), name));
                                close = true;
                            }
                            if ui
                                .button("Clear Workspace")
                                .on_hover_text("Take every node off this page; the scene keeps them (SC-06)\noperandi.rig.workspaceClear")
                                .clicked()
                            {
                                lines.push(format!("operandi.rig.workspaceClear workspace:{ws}"));
                                close = true;
                            }
                            if ui
                                .button("Delete Workspace")
                                .on_hover_text("Delete this page; the scene keeps everything on it\noperandi.rig.workspaceRemove")
                                .clicked()
                            {
                                lines.push(format!("operandi.rig.workspaceRemove workspace:{ws}"));
                                close = true;
                            }
                        }
                        if ui.button("Cancel").clicked() {
                            close = true;
                        }
                    });
                });
            if close {
                self.schematic.menu = None;
            }
        }
    }

    /// #1193: a Math node's operations at the top of its right-click
    /// menu, the current one ticked (UIC-07). Picking one runs
    /// `operandi.rig.modifierSet op:` (one undo step). Returns whether
    /// one was picked; other pieces show nothing here.
    pub(crate) fn schematic_math_menu(
        &self,
        ui: &mut Ui,
        id: &str,
        lines: &mut Vec<String>,
    ) -> bool {
        let Some(piece) = id
            .parse::<u64>()
            .ok()
            .and_then(|id| self.editor.scene.animation.rig.piece(id))
            .filter(|p| p.kind == "mod.math")
        else {
            return false;
        };
        let current = operandi_core::rig::math_op(piece);
        let mut picked = false;
        ui.label(egui::RichText::new("Operation").weak());
        for &op in operandi_core::rig::MATH_OPS {
            // UIC-04: every entry has a tooltip (with its command line).
            if ui
                .selectable_label(op == current, math_op_label(op))
                .on_hover_text(format!(
                    "Out = {}\noperandi.rig.modifierSet piece:{id} op:{op}",
                    operandi_core::rig::math_formula(op)
                ))
                .clicked()
            {
                if op != current {
                    lines.push(math_op_line(id, op));
                }
                picked = true;
            }
        }
        ui.separator();
        picked
    }

    /// #1194: an Expression node's menu starts with Edit Expression…,
    /// which opens the formula prompt. Returns whether it was picked.
    fn schematic_expression_menu(&mut self, ui: &mut Ui, id: &str) -> bool {
        let Some(piece) = id.parse::<u64>().ok().filter(|&id| {
            self.editor
                .scene
                .animation
                .rig
                .piece(id)
                .is_some_and(|p| p.kind == "mod.expression")
        }) else {
            return false;
        };
        let picked = ui
            .button("Edit Expression…")
            .on_hover_text(
                "Type the formula; each name in it (other than time and frame) becomes an input port\noperandi.rig.modifierSet expr:",
            )
            .clicked();
        if picked {
            self.open_expression_edit(piece);
        }
        ui.separator();
        picked
    }

    /// Opens the formula prompt for Expression piece `piece`, with its
    /// formula so far.
    pub(crate) fn open_expression_edit(&mut self, piece: u64) {
        let text = self
            .editor
            .scene
            .animation
            .rig
            .piece(piece)
            .and_then(|p| p.names.get("expr").cloned())
            .unwrap_or_default();
        self.schematic.expression_edit = Some(ExpressionEdit {
            piece,
            text,
            error: None,
        });
    }

    /// The Edit Expression prompt (UIC-03): OK (or Enter) sets the formula
    /// in one undo step; a formula that doesn't parse keeps the prompt
    /// open with the reason.
    fn schematic_expression_prompt(&mut self, ui: &Ui, lines: &mut Vec<String>) {
        let Some(mut edit) = self.schematic.expression_edit.clone() else {
            return;
        };
        let mut close = false;
        egui::Area::new(egui::Id::new("schematic-expression"))
            .anchor(egui::Align2::CENTER_TOP, vec2(0., 40.))
            .order(egui::Order::Foreground)
            .show(ui.ctx(), |ui| {
                egui::Frame::menu(ui.style()).show(ui, |ui| {
                    ui.label("Edit Expression");
                    let field = ui.add(
                        crate::controls::field_edit::singleline(&mut edit.text)
                            .font(egui::TextStyle::Monospace)
                            .desired_width(EXPRESSION_FIELD_WIDTH)
                            .hint_text("a * 2 + sin(time)"),
                    );
                    crate::numeric_tab::register(ui, &field, Some(&edit.text));
                    field.request_focus();
                    if let Some(error) = &edit.error {
                        ui.colored_label(ui.visuals().error_fg_color, error);
                    }
                    let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    ui.horizontal(|ui| {
                        if ui.button("OK").clicked() || enter {
                            match expression_line(edit.piece, &edit.text) {
                                Ok(line) => {
                                    lines.push(line);
                                    close = true;
                                }
                                Err(why) => edit.error = Some(why),
                            }
                        }
                        if ui.button("Cancel").clicked() {
                            close = true;
                        }
                    });
                });
            });
        self.schematic.expression_edit = (!close).then_some(edit);
    }

    fn schematic_workspace_prompt(&mut self, ui: &Ui, lines: &mut Vec<String>) {
        // New Workspace… / Rename Workspace…: the name (UIC-03).
        if let Some((renaming, mut name)) = self.schematic.naming.clone() {
            let mut close = false;
            egui::Area::new(egui::Id::new("schematic-name"))
                .anchor(egui::Align2::CENTER_TOP, vec2(0., 40.))
                .order(egui::Order::Foreground)
                .show(ui.ctx(), |ui| {
                    egui::Frame::menu(ui.style()).show(ui, |ui| {
                        ui.label(if renaming.is_some() {
                            "Rename Workspace"
                        } else {
                            "New Workspace"
                        });
                        let edit = crate::controls::field_edit::add_singleline(ui, &mut name);
                        edit.request_focus();
                        let enter =
                            edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                        ui.horizontal(|ui| {
                            if (ui.button("OK").clicked() || enter) && !name.trim().is_empty() {
                                lines.push(match renaming {
                                    Some(ws) => format!(
                                        "operandi.rig.workspaceRename workspace:{ws} name:{{{}}}",
                                        name.trim()
                                    ),
                                    None => format!(
                                        "operandi.rig.workspaceAdd name:{{{}}}",
                                        name.trim()
                                    ),
                                });
                                close = true;
                            }
                            if ui.button("Cancel").clicked() {
                                close = true;
                            }
                        });
                    });
                });
            self.schematic.naming = (!close).then_some((renaming, name));
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn schematic_drop(
        &mut self,
        model: &Schematic,
        from: &str,
        from_port: &str,
        to: &str,
        to_port: &str,
        pointer: Option<Pos2>,
        lines: &mut Vec<String>,
    ) {
        let id_of = |k: &str| k.split_once(':').and_then(|(_, i)| i.parse::<u64>().ok());
        // "+" on built-in item nodes opens the channel picker.
        if (from_port == ADD || to_port == ADD)
            && driver_projection::parse(from).is_none()
            && driver_projection::parse(to).is_none()
        {
            let placeholder = "{}";
            let (fp, tp, item) = if from_port == ADD {
                (placeholder, to_port, id_of(from))
            } else {
                (from_port, placeholder, id_of(to))
            };
            // The channel goes on the item's input side when the wire
            // arrives at its "+" (the wire's other end is an output).
            let input = to_port == ADD;
            let (other, other_port) = if input {
                (from, from_port)
            } else {
                (to, to_port)
            };
            if let Some(item) = item {
                match connect_line(model, from, fp, to, tp) {
                    Ok(line) => {
                        let wire = self.schematic_port_type(model, other, other_port, input);
                        let matrix = line.contains("driver:{}") || line.contains("={}");
                        let node = if input { to } else { from };
                        self.schematic.pick = Some(super::schematic_channel_pick::ChannelPick {
                            item,
                            input,
                            line: Some(line),
                            wire,
                            taken: side_ports(model, node, input),
                            matrix,
                            at: pointer.unwrap_or_default(),
                            search: String::new(),
                            held: false,
                        });
                    }
                    Err(e) => self.status = e,
                }
            }
            return;
        }
        match connect_line(model, from, from_port, to, to_port) {
            Ok(line) => {
                self.schematic_connect_checked((from, from_port), (to, to_port), line, lines)
            }
            Err(e) => self.status = e,
        }
    }
}
