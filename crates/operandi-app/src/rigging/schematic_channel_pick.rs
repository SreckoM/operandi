//! The channel menu on an item node's "+" (node graph plan 2.2b, #1394;
//! NG-178, NG-178a, NG-179). A wire dropped on "+", or a press on it,
//! opens a menu under the pointer. Pressed, the button can stay down: the
//! row under the pointer lights up and letting go on it picks it
//! (Sylvain, 2026-12-15); let go where it was pressed and the menu stays
//! open for a click. The menu has a focused search field, then the item's
//! channels (those already on that side greyed), in Properties order. With a
//! wire, channels whose type doesn't fit it (NG-22) are listed faded with
//! the reason. Picking one connects the wire (one undo step), or with no
//! wire maps the channel on that side (`operandi.graph.map`, one undo
//! step). Esc or a click outside cancels and changes nothing.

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
    /// Channels already on that side of the node: listed greyed.
    pub(crate) taken: Vec<String>,
    /// Kit driver wires also take the world matrix channels.
    pub(crate) matrix: bool,
    /// Where the menu opens, on screen.
    pub(crate) at: Pos2,
    /// The search text.
    pub(crate) search: String,
    /// Opened by a press that is still down: letting go over a row picks
    /// it.
    pub(crate) held: bool,
}

/// One row of the menu: a channel, and why it can't take the wire.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PickRow {
    pub(crate) name: String,
    pub(crate) refused: Option<String>,
}

/// How far a held press may move and still count as a click, in points:
/// letting go there leaves the menu open.
const CLICK_SLOP: f32 = 4.;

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
        .filter(|n| search.is_empty() || n.to_lowercase().contains(&search))
        .map(|name| {
            // Already on that side: listed greyed (Sylvain's sketch,
            // 2026-12-15); its dot still starts a wire.
            if pick.taken.iter().any(|t| t.eq_ignore_ascii_case(&name)) {
                let refused = Some("Already on this side of the node".to_owned());
                return PickRow { name, refused };
            }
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
        // Already open: the press opened it (schematic_add_pressed).
        if self.schematic.pick.is_some() {
            return true;
        }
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
            held: false,
        });
        true
    }

    /// A press on an item node's "+" opens its channel menu right away,
    /// under the pointer, with the button still down (Sylvain,
    /// 2026-12-15). The click that follows doesn't open it again.
    pub(super) fn schematic_add_pressed(
        &mut self,
        shown: &crate::node_canvas::canvas::CanvasOutput,
        model: &Schematic,
    ) {
        let pressed = shown.response.ctx.input(|i| {
            i.pointer
                .primary_pressed()
                .then(|| i.pointer.press_origin())
                .flatten()
        });
        let Some(at) = pressed.filter(|p| shown.response.rect.contains(*p)) else {
            return;
        };
        if self.schematic.pick.is_none()
            && self.schematic_add_clicked(&shown.hover, model, Some(at))
            && let Some(pick) = &mut self.schematic.pick
        {
            pick.held = true;
        }
    }

    /// Draws the open channel menu; a pick or a cancel closes it.
    pub(super) fn schematic_channel_menu(
        &mut self,
        ui: &Ui,
        model: &Schematic,
        lines: &mut Vec<String>,
    ) {
        let Some(mut pick) = self.schematic.pick.take() else {
            return;
        };
        let rows = pick_rows(&self.editor.scene, &pick);
        let pointer = ui.input(|i| i.pointer.latest_pos());
        let mut chosen = None;
        let mut released_on = None;
        let mut wire_from = None;
        // Each channel has a port dot to drag a wire from, unless the menu
        // finishes a wire already (NG-178).
        let dots = pick.line.is_none();
        let scene = &self.editor.scene;
        let colour = |name: &str| {
            crate::node_canvas::port_looks::port_look(&item_channel_type(scene, pick.item, name)).0
        };
        use super::schematic_menu_list::{
            MENU_BESIDE, MENU_MARGIN, MENU_W, RowLook, menu_frame, menu_row, scrolled_rows,
        };
        // Beside the "+": the OUT menu to its right, the IN menu to its
        // left, centred on it (Sylvain's sketch, 2026-12-15).
        // Flipped to the other side when it wouldn't fit on screen, so it
        // never lands on the pointer that opened it.
        let room = MENU_W + MENU_BESIDE + 2. * MENU_MARGIN;
        let screen = ui.ctx().content_rect();
        let left = if pick.input {
            pick.at.x - room >= screen.left()
        } else {
            pick.at.x + room > screen.right()
        };
        let (pivot, beside) = if left {
            (Align2::RIGHT_CENTER, -MENU_BESIDE)
        } else {
            (Align2::LEFT_CENTER, MENU_BESIDE)
        };
        // The list keeps the height of the unfiltered menu, so it doesn't
        // move while typing.
        let all = pick_rows(
            &self.editor.scene,
            &ChannelPick {
                search: String::new(),
                ..pick.clone()
            },
        )
        .len();
        let shown = egui::Area::new(egui::Id::new("schematic-pick"))
            .pivot(pivot)
            .fixed_pos(pick.at + vec2(beside, 0.))
            .order(egui::Order::Foreground)
            .show(ui.ctx(), |ui| {
                menu_frame(ui).show(ui, |ui| {
                    ui.set_width(MENU_W);
                    let field = ui.add(
                        egui::TextEdit::singleline(&mut pick.search)
                            .hint_text("Search")
                            .frame(false)
                            .desired_width(f32::INFINITY),
                    );
                    crate::controls::numeric_tab::register(ui, &field, Some(&pick.search));
                    field.request_focus();
                    ui.separator();
                    // Enter takes the first channel that fits.
                    if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        chosen = rows.iter().find(|r| r.refused.is_none()).cloned();
                    }
                    scrolled_rows(ui, all, |ui| {
                        ui.spacing_mut().item_spacing.y = 0.;
                        if rows.is_empty() {
                            ui.weak("No channels to add");
                        }
                        for row in &rows {
                            let look = RowLook {
                                input: pick.input,
                                held: pick.held,
                                pointer,
                                dot: dots.then(|| colour(&row.name)),
                            };
                            let hit = menu_row(ui, row, &look);
                            if hit.clicked {
                                chosen = Some(row.clone());
                            }
                            if hit.under_pointer {
                                released_on = Some(row.clone());
                            }
                            if let Some(start) = hit.wire_from {
                                wire_from = Some((row.name.clone(), start));
                            }
                        }
                    });
                });
            });
        let menu = shown.response.rect;
        if let Some((channel, start)) = wire_from {
            let side = if pick.input {
                Side::Input
            } else {
                Side::Output
            };
            self.schematic.menu_wire = Some(super::schematic_menu_wire::MenuWire {
                from: crate::node_canvas::model::PortRef::new(
                    format!("item:{}", pick.item),
                    channel,
                    side,
                ),
                start,
            });
        }
        if self.schematic.menu_wire.is_some() {
            self.schematic_paint_menu_wire(ui);
            if ui.input(|i| i.pointer.primary_released()) {
                let over_menu = pointer.is_some_and(|p| menu.contains(p));
                if self.schematic_drop_menu_wire(model, over_menu, pointer, lines) {
                    // Linked, or the other node's menu took over.
                    return;
                }
            }
            self.schematic.pick = Some(pick);
            return;
        }
        let close = self.schematic_menu_settle(ui, &mut pick, menu, released_on, &mut chosen);
        if let Some(row) = chosen {
            lines.push(pick_line(&pick, &row.name));
        } else if !close {
            self.schematic.pick = Some(pick);
        }
    }

    /// What this frame's input does to the open menu: a held press let go
    /// over a fitting row picks it, let go where it was pressed leaves the
    /// menu open for a click, let go elsewhere closes it; Esc, or a new
    /// press outside the menu, cancels (NG-178). Returns whether it
    /// closes.
    fn schematic_menu_settle(
        &self,
        ui: &Ui,
        pick: &mut ChannelPick,
        menu: Rect,
        released_on: Option<PickRow>,
        chosen: &mut Option<PickRow>,
    ) -> bool {
        let (released, pointer, escape) = ui.input(|i| {
            (
                i.pointer.primary_released(),
                i.pointer.latest_pos(),
                i.key_pressed(egui::Key::Escape),
            )
        });
        if escape {
            return true;
        }
        if pick.held {
            if !released {
                return false;
            }
            pick.held = false;
            if let Some(row) = released_on.filter(|r| r.refused.is_none()) {
                *chosen = Some(row);
                return false;
            }
            let still = pointer.is_some_and(|p| p.distance(pick.at) <= CLICK_SLOP);
            return !(still || pointer.is_some_and(|p| menu.contains(p)));
        }
        ui.input(|i| {
            i.pointer.any_pressed() && i.pointer.press_origin().is_some_and(|p| !menu.contains(p))
        })
    }
}
