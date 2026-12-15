//! The channel menu on an item node's "+" (node graph plan 2.2b, #1394;
//! NG-178, NG-178a, NG-179). A wire dropped on "+" or a click on it opens
//! a menu at the pointer: a focused search field, then the item's
//! channels not yet on that side of the node, in Properties order. With a
//! wire, channels whose type doesn't fit it (NG-22) are listed faded with
//! the reason. Picking one connects the wire (one undo step), or with no
//! wire maps the channel on that side (`operandi.graph.map`, one undo
//! step). Esc or a click outside cancels and changes nothing.

use crate::controls::unavailable::Gate;
use crate::node_canvas::geometry::Hits;
use crate::node_canvas::model::Side;
use crate::*;
use operandi_core::nodes::graph_model::{Direction, PortType};
use operandi_core::rig_schematic::{self, Schematic, driver_projection};
use operandi_core::rigging::rig_port_types::item_channel_type;
use operandi_core::schematic_layout::ADD;

/// An open channel menu.
#[derive(Clone, Debug)]
pub(crate) struct ChannelPick {
    /// The item whose channel is picked.
    pub(crate) item: u64,
    /// The channel goes on the node's input side (else its output side).
    pub(crate) input: bool,
    /// The wire's line with `{}` for the channel; `None` maps the channel
    /// without a wire (NG-178a).
    pub(crate) line: Option<String>,
    /// The type at the wire's other end.
    pub(crate) wire: Option<PortType>,
    /// Channels already on that side of the node: not offered again.
    pub(crate) taken: Vec<String>,
    /// Kit driver wires also take the world matrix channels.
    pub(crate) matrix: bool,
    /// Where the menu opens, on screen.
    pub(crate) at: Pos2,
    /// The search text.
    pub(crate) search: String,
}

/// One row of the menu: a channel, and why it can't take the wire.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PickRow {
    pub(crate) name: String,
    pub(crate) refused: Option<String>,
}

/// Most rows the menu shows before it scrolls, in points.
const MENU_HEIGHT: f32 = 260.;
/// The menu's width, so it doesn't jump as the search narrows it.
const MENU_WIDTH: f32 = 200.;

/// The menu's rows for the current search (case-insensitive, anywhere in
/// the name).
pub(crate) fn pick_rows(scene: &Scene, pick: &ChannelPick) -> Vec<PickRow> {
    let mut names = operandi_core::animation::keyable_channels(scene, pick.item);
    if pick.matrix {
        names.extend(operandi_core::rig::matrix_channel_names());
    }
    let search = pick.search.trim().to_lowercase();
    names
        .into_iter()
        .filter(|n| !pick.taken.iter().any(|t| t.eq_ignore_ascii_case(n)))
        .filter(|n| search.is_empty() || n.to_lowercase().contains(&search))
        .map(|name| {
            let refused = pick.wire.as_ref().and_then(|wire| {
                let ty = item_channel_type(scene, pick.item, &name);
                // The wire drives the channel (input) or the channel
                // drives the wire (output).
                let fits = if pick.input {
                    wire.connects_to(&ty)
                } else {
                    ty.connects_to(wire)
                };
                (!fits).then(|| format!("A {ty} channel doesn't fit a {wire} wire"))
            });
            PickRow { name, refused }
        })
        .collect()
}

/// The line a picked channel runs.
pub(crate) fn pick_line(pick: &ChannelPick, channel: &str) -> String {
    match &pick.line {
        Some(line) => line.replace("{}", channel),
        None => format!(
            "operandi.graph.map node:item:{} channel:{{{channel}}} as:{}",
            pick.item,
            if pick.input { "input" } else { "output" }
        ),
    }
}

/// The ports already on one side of a node, so the menu doesn't offer
/// them again.
pub(crate) fn side_ports(model: &Schematic, key: &str, input: bool) -> Vec<String> {
    let node = model.nodes.iter().find(|n| n.key == key);
    node.map(|n| if input { &n.inputs } else { &n.outputs })
        .into_iter()
        .flatten()
        .filter(|p| *p != ADD)
        .cloned()
        .collect()
}

impl Operandi {
    /// The type of a port on the page, for checking a wire's fit.
    pub(super) fn schematic_port_type(
        &self,
        model: &Schematic,
        key: &str,
        port: &str,
        output: bool,
    ) -> Option<PortType> {
        let node = model.nodes.iter().find(|n| n.key == key)?;
        let catalog = self.editor.eval.driver_catalog();
        let direction = if output {
            Direction::Output
        } else {
            Direction::Input
        };
        let scene = &self.editor.scene;
        Some(rig_schematic::port_type(
            scene, &catalog, node, port, direction,
        ))
    }

    /// A click on an item node's "+" opens the channel menu for that side,
    /// with no wire (NG-178a). Returns whether it did.
    pub(super) fn schematic_add_clicked(
        &mut self,
        hits: &Hits,
        model: &Schematic,
        at: Option<Pos2>,
    ) -> bool {
        let Some(port) = hits.port.as_ref().filter(|p| p.port == ADD) else {
            return false;
        };
        let key = &port.node.0;
        let item = key
            .strip_prefix("item:")
            .and_then(|i| i.parse::<u64>().ok());
        let Some(item) = item.filter(|_| driver_projection::parse(key).is_none()) else {
            return false;
        };
        let input = port.side == Side::Input;
        self.schematic.pick = Some(ChannelPick {
            item,
            input,
            line: None,
            wire: None,
            taken: side_ports(model, key, input),
            matrix: false,
            at: at.unwrap_or_default(),
            search: String::new(),
        });
        true
    }

    /// Draws the open channel menu; a pick or a cancel closes it.
    pub(super) fn schematic_channel_menu(&mut self, ui: &Ui, lines: &mut Vec<String>) {
        let Some(mut pick) = self.schematic.pick.take() else {
            return;
        };
        let rows = pick_rows(&self.editor.scene, &pick);
        let mut chosen = None;
        let mut close = false;
        let shown = egui::Area::new(egui::Id::new("schematic-pick"))
            .fixed_pos(pick.at)
            .order(egui::Order::Foreground)
            .show(ui.ctx(), |ui| {
                egui::Frame::menu(ui.style()).show(ui, |ui| {
                    ui.set_width(MENU_WIDTH);
                    ui.label(if pick.input {
                        "Add Input"
                    } else {
                        "Add Output"
                    });
                    let field = ui.add(
                        egui::TextEdit::singleline(&mut pick.search)
                            .hint_text("Search channels")
                            .desired_width(f32::INFINITY),
                    );
                    crate::controls::numeric_tab::register(ui, &field, Some(&pick.search));
                    field.request_focus();
                    // Enter takes the first channel that fits.
                    if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        chosen = rows.iter().find(|r| r.refused.is_none()).cloned();
                    }
                    egui::ScrollArea::vertical()
                        .max_height(MENU_HEIGHT)
                        .show(ui, |ui| {
                            if rows.is_empty() {
                                ui.weak("No channels to add");
                            }
                            for row in &rows {
                                // Greyed with its reason (NG-179, UIC-92).
                                let button = ui.gated(
                                    row.refused.as_deref(),
                                    egui::Button::new(&row.name).frame(false),
                                );
                                if button.clicked() {
                                    chosen = Some(row.clone());
                                }
                            }
                        });
                });
            });
        // Esc, or a press outside the menu, cancels (NG-178).
        let outside = ui.input(|i| {
            i.pointer.any_pressed()
                && i.pointer
                    .press_origin()
                    .is_some_and(|p| !shown.response.rect.contains(p))
        });
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) || outside {
            close = true;
        }
        if let Some(row) = chosen {
            lines.push(pick_line(&pick, &row.name));
            close = true;
        }
        if !close {
            self.schematic.pick = Some(pick);
        }
    }
}
