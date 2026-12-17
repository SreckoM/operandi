//! How the rig Schematic draws its nodes (node graph plan 1.5, #1387;
//! spec NG-44, NG-75..79, NG-92, NG-110): compact or expanded nodes,
//! double-click to expand one node at a time, the flow's orientation,
//! port types' dot colours and shapes, and node families' header strips.
//!
//! The page's display and the orientation are user preferences for now
//! (*provisional*: the spec saves a page's display with its layout and a
//! level's orientation override in the scene, which needs saved data);
//! which node is expanded lasts for the session.
use crate::node_canvas::dots::Orientation;
use crate::node_canvas::model::DotShape;
use crate::node_canvas::port_looks::port_look;
use crate::*;
use operandi_core::nodes::graph_model::{Direction, PortType};
use operandi_core::rig_schematic::Node;
use operandi_core::rigging::rig_port_types::{item_channel_type, piece_port_type};
use operandi_core::schematic_layout::{ADD, Metrics};

pub(super) use operandi_core::schematic_layout::COMPACT_H;

/// Family colours for the header strip (NG-92; Q8: a short fixed list).
/// Placeholders until the theme has tokens (NG-138), never the accent.
const ITEM_FAMILY: Color32 = Color32::from_rgb(110, 150, 200);
const CONSTRAINT_FAMILY: Color32 = Color32::from_rgb(200, 120, 90);
const LINK_FAMILY: Color32 = Color32::from_rgb(120, 180, 120);
const MATH_FAMILY: Color32 = Color32::from_rgb(170, 140, 210);

/// What the model needs to know about how nodes are drawn this frame.
pub(super) struct NodeLook<'a> {
    pub scene: &'a Scene,
    /// The page shows nodes compact (NG-75).
    pub compact: bool,
    /// The node expanded on a compact page (NG-76a).
    pub expanded: Option<&'a str>,
    pub metrics: &'a Metrics,
    /// The flow runs down the page: compact nodes grow sideways with
    /// their ports, not down.
    pub vertical: bool,
}

/// Where and how one node is drawn.
pub(super) struct NodePlace {
    /// `[x, y, w, h]` in page units.
    pub rect: [f32; 4],
    pub compact: bool,
    /// Expanded on a compact page: drawn on top with a shadow (NG-76a).
    pub raised: bool,
}

impl NodeLook<'_> {
    /// A compact node's size: its ports set the side across the flow.
    fn compact_size(&self, n: &Node) -> [f32; 2] {
        operandi_core::schematic_layout::compact_size(n, self.vertical)
    }

    /// The node `n` saved (or shown) with its top-left at `at`: compact on
    /// a compact page; expanded around the compact box's centre when it's
    /// the expanded node, so it grows in every direction (NG-76a).
    pub fn place(&self, n: &Node, at: [f32; 2]) -> NodePlace {
        let full = [self.metrics.node_w, self.metrics.height(n)];
        if !self.compact {
            return NodePlace {
                rect: [at[0], at[1], full[0], full[1]],
                compact: false,
                raised: false,
            };
        }
        let small = self.compact_size(n);
        if self.expanded != Some(n.key.as_str()) {
            return NodePlace {
                rect: [at[0], at[1], small[0], small[1]],
                compact: true,
                raised: false,
            };
        }
        let x = at[0] + (small[0] - full[0]) / 2.;
        let y = at[1] + (small[1] - full[1]) / 2.;
        NodePlace {
            rect: [x, y, full[0], full[1]],
            compact: false,
            raised: true,
        }
    }

    /// A port's type (NG-21): an item node's channel, or a piece's port.
    pub fn port_type(&self, n: &Node, port: &str, output: bool) -> PortType {
        if port == ADD {
            return PortType::Number;
        }
        if !n.piece {
            return item_channel_type(self.scene, n.id, port);
        }
        let direction = if output {
            Direction::Output
        } else {
            Direction::Input
        };
        match self.scene.animation.rig.piece(n.id) {
            Some(piece) => piece_port_type(piece, port, direction),
            None => PortType::Number,
        }
    }

    /// A port's dot colour and shape.
    pub fn port_dot(&self, n: &Node, port: &str, output: bool) -> (Color32, DotShape) {
        port_look(&self.port_type(n, port, output))
    }

    /// The node's family strip (NG-92): items, constraints, links and
    /// modifiers, Math.
    pub fn family(&self, n: &Node) -> Color32 {
        if !n.piece {
            return ITEM_FAMILY;
        }
        match self.scene.animation.rig.piece(n.id) {
            Some(p) if p.kind == "mod.math" => MATH_FAMILY,
            Some(p) if operandi_core::rig_eval::channel_piece(p) => LINK_FAMILY,
            _ => CONSTRAINT_FAMILY,
        }
    }
}

impl Operandi {
    /// The flow's orientation on the rig Schematic (NG-44: the rigging
    /// domain's preference).
    pub(super) fn schematic_orientation(&self) -> Orientation {
        if self.ui_preferences.rig_vertical {
            Orientation::Vertical
        } else {
            Orientation::Horizontal
        }
    }

    /// `operandi.graph.display display:compact|expanded|toggle
    /// [node:<key>]` (NG-75, NG-76a): without `node`, the page shows
    /// nodes compact or expanded; with it, that node is expanded or
    /// shrunk on a compact page, one at a time.
    pub(crate) fn graph_display_command(&mut self, rest: &str) {
        let mut display = None;
        let mut node = None;
        for word in rest.split_whitespace() {
            if let Some(v) = word.strip_prefix("display:") {
                display = Some(v);
            } else if let Some(v) = word.strip_prefix("node:") {
                node = Some(v);
            }
        }
        let Some(display) = display.filter(|d| ["compact", "expanded", "toggle"].contains(d))
        else {
            return self.graph_refuse(
                "operandi.graph.display: display is compact, expanded or toggle".into(),
            );
        };
        match node {
            Some(key) => self.schematic_expand(key, display),
            None => {
                let compact = match display {
                    "compact" => true,
                    "expanded" => false,
                    _ => !self.ui_preferences.graph_compact,
                };
                self.ui_preferences.graph_compact = compact;
                self.save_ui_preferences();
                self.schematic.expanded = None;
                self.status = format!(
                    "Schematic nodes: {}",
                    if compact { "compact" } else { "expanded" }
                );
            }
        }
    }

    /// Expands or shrinks the node `key` (NG-76a): one node is expanded
    /// at a time, and the status bar says when another shrinks back.
    fn schematic_expand(&mut self, key: &str, display: &str) {
        if !self.ui_preferences.graph_compact {
            self.status = "Every node is already expanded on this page".into();
            return;
        }
        let open = self.schematic.expanded.as_deref() == Some(key);
        let expand = match display {
            "expanded" => true,
            "compact" => false,
            _ => !open,
        };
        let label = |a: &Operandi, k: &str| a.schematic_node_label(k);
        if !expand {
            if open {
                self.schematic.expanded = None;
            }
            self.status = format!("{} shrinks back", label(self, key));
            return;
        }
        let before = self.schematic.expanded.replace(key.to_owned());
        self.status = match before.filter(|b| b != key) {
            Some(b) => format!(
                "{} expanded; {} shrinks back",
                label(self, key),
                label(self, &b)
            ),
            None => format!("{} expanded", label(self, key)),
        };
    }

    /// A node's label on the shown page, else its key.
    fn schematic_node_label(&self, key: &str) -> String {
        self.schematic
            .shown_page_view()
            .and_then(|v| v.schematic.nodes.iter().find(|n| n.key == key))
            .map_or_else(|| key.to_owned(), |n| n.label.clone())
    }

    /// `operandi.graph.orientation value:horizontal|vertical|toggle`
    /// (NG-44): the rigging domain's flow, a user preference.
    pub(crate) fn graph_orientation_command(&mut self, rest: &str) {
        let value = rest.trim().trim_start_matches("value:").trim();
        let vertical = match value {
            "horizontal" => false,
            "vertical" => true,
            "toggle" => !self.ui_preferences.rig_vertical,
            other => {
                return self.graph_refuse(format!(
                    "operandi.graph.orientation: value is horizontal, vertical or toggle, not \"{other}\""
                ));
            }
        };
        if vertical != self.ui_preferences.rig_vertical {
            // Turn every page once, so positions stay as drawn (NG-44).
            let lines = super::schematic_flow_turn::turn_lines(&self.editor.scene);
            self.schematic_run(lines);
            self.schematic.turn_views();
        }
        self.ui_preferences.rig_vertical = vertical;
        self.save_ui_preferences();
        self.status = format!(
            "Schematic flow: {}",
            if vertical {
                "top to bottom"
            } else {
                "left to right"
            }
        );
    }

    /// `operandi.graph.portLinks value:on|off|toggle` (NG-127d): a view
    /// setting, saved with the user's preferences.
    pub(crate) fn graph_port_links_command(&mut self, rest: &str) {
        let value = rest.trim().trim_start_matches("value:").trim();
        let on = match value {
            "on" => true,
            "off" => false,
            "toggle" => !self.ui_preferences.graph_port_links,
            other => {
                return self.graph_refuse(format!(
                    "operandi.graph.portLinks: value is on, off or toggle, not \"{other}\""
                ));
            }
        };
        self.ui_preferences.graph_port_links = on;
        self.save_ui_preferences();
        self.status = format!("Port links {}", if on { "shown" } else { "hidden" });
    }

    fn graph_refuse(&mut self, why: String) {
        self.status = why;
        self.last_failure = Some(self.status.clone());
    }

    /// The toolbar's Nodes and Flow switches (NG-75, NG-44); each runs
    /// its command (every button is a command, NG-350).
    pub(super) fn schematic_display_buttons(&mut self, ui: &mut Ui, lines: &mut Vec<String>) {
        ui.separator();
        ui.label("Nodes:");
        let compact = self.ui_preferences.graph_compact;
        for (on, name, value) in [
            (compact, "Compact", "compact"),
            (!compact, "Expanded", "expanded"),
        ] {
            let tip = format!(
                "Draw nodes {value} (double-click a compact node to expand it)\noperandi.graph.display display:{value}"
            );
            if ui.selectable_label(on, name).on_hover_text(tip).clicked() {
                lines.push(format!("operandi.graph.display display:{value}"));
            }
        }
        ui.label("Flow:");
        let vertical = self.ui_preferences.rig_vertical;
        for (on, name, value) in [(!vertical, "→", "horizontal"), (vertical, "↓", "vertical")] {
            let tip = format!(
                "Data flows {}\noperandi.graph.orientation value:{value}",
                if value == "vertical" {
                    "top to bottom"
                } else {
                    "left to right"
                }
            );
            if ui.selectable_label(on, name).on_hover_text(tip).clicked() {
                lines.push(format!("operandi.graph.orientation value:{value}"));
            }
        }
    }
}
