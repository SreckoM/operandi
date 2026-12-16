//! A wire dragged out of the "+" channel menu (Sylvain, 2026-12-15): each
//! channel in the menu has its own port dot; dragging from it draws a
//! wire, the canvas lights up the ports that can take it, and letting go
//! on one links the channel to it in one undo step. Let go on another
//! node's "+" and that node's menu opens to pick the other end.

use crate::node_canvas::model::{PortRef, Side};
use crate::*;
use operandi_core::rig_schematic::Schematic;

/// The wire being dragged from a menu channel.
#[derive(Clone, Debug)]
pub(crate) struct MenuWire {
    /// The channel as a port of its item's node (it may not be on the
    /// node yet): an output from the OUT menu, an input from the IN menu.
    pub(crate) from: PortRef,
    /// Its dot in the menu, on screen.
    pub(crate) start: Pos2,
}

/// How far a wire's ends bend out along the flow, in points.
const WIRE_BEND: f32 = 60.;
/// The dragged wire's width, in points.
const WIRE_WIDTH: f32 = 2.;

impl Operandi {
    /// Draws the wire from its menu dot to the pointer, over everything.
    pub(super) fn schematic_paint_menu_wire(&self, ui: &Ui) {
        let (Some(wire), Some(to)) = (
            &self.schematic.menu_wire,
            ui.input(|i| i.pointer.latest_pos()),
        ) else {
            return;
        };
        let out = if wire.from.side == Side::Output {
            1.
        } else {
            -1.
        };
        let bend = vec2(WIRE_BEND * out, 0.);
        let painter = ui.ctx().layer_painter(egui::LayerId::new(
            egui::Order::Tooltip,
            egui::Id::new("schematic-menu-wire"),
        ));
        painter.add(egui::epaint::CubicBezierShape::from_points_stroke(
            [wire.start, wire.start + bend, to - bend, to],
            false,
            Color32::TRANSPARENT,
            egui::Stroke::new(WIRE_WIDTH, ui.visuals().strong_text_color()),
        ));
    }

    /// The wire was let go: on a port that can take it, the link is made
    /// (or, on "+", that node's menu opens). Returns whether something was
    /// done, so the menu it came from closes.
    pub(super) fn schematic_drop_menu_wire(
        &mut self,
        model: &Schematic,
        over_menu: bool,
        pointer: Option<Pos2>,
        lines: &mut Vec<String>,
    ) -> bool {
        let wire = self.schematic.menu_wire.take();
        let target = self.schematic.wire_target.take();
        // An output's wire let go on empty background offers a new
        // nodegraph port (NG-188).
        if let (Some(w), None, false, Some(at), Some(t)) =
            (&wire, &target, over_menu, pointer, self.schematic.transform)
        {
            // An input's wire lists the ports it can use instead (NG-189).
            if w.from.side == Side::Output {
                self.schematic_port_draft(&w.from, at, t);
            } else {
                self.schematic_port_choice_open(&w.from, at, t);
            }
            return true;
        }
        let (Some(wire), Some(to), false) = (wire, target, over_menu) else {
            return false;
        };
        let (a, b) = (&wire.from, &to);
        if wire.from.side == Side::Output {
            self.schematic_drop(
                model, &a.node.0, &a.port, &b.node.0, &b.port, pointer, lines,
            );
        } else {
            self.schematic_drop(
                model, &b.node.0, &b.port, &a.node.0, &a.port, pointer, lines,
            );
        }
        true
    }
}

/// The port the dragged wire would end on: one on the other side, on
/// another node.
pub(super) fn wire_target(wire: &MenuWire, hover: Option<&PortRef>) -> Option<PortRef> {
    hover
        .filter(|t| t.side != wire.from.side && t.node != wire.from.node)
        .cloned()
}
