//! Pin and the safe zone on the Schematic's toolbar (node graph 1.7,
//! NG-212e, NG-212f), P over a Schematic, and the status line after
//! Arrange: how many wires crossed before and after, and how many pinned
//! nodes stayed (NG-212b, NG-212e).

use std::collections::BTreeSet;

use eframe::egui::{self, Ui};
use operandi_core::rigging::graph_group_arrange::SAFE_ZONE;
use operandi_core::rigging::schematic_layout::{self, Metrics};
use operandi_core::rigging::schematic_pages::{self, PageId, PageView};
use operandi_core::rigging::schematic_pin;

use crate::controls::unavailable::Gate;
use crate::*;

/// The safe zone's range in the toolbar, in page units (NG-212f).
const SAFE_ZONE_RANGE: std::ops::RangeInclusive<u16> = 4..=200;

/// The nodes pinned on `page` (NG-212e).
pub(super) fn pinned_keys(scene: &operandi_core::Scene, page: PageId) -> BTreeSet<String> {
    let PageId::Saved(ws) = page else {
        return BTreeSet::new();
    };
    scene
        .animation
        .rig
        .workspaces
        .iter()
        .filter(|w| w.id == ws)
        .flat_map(|w| &w.nodes)
        .filter(|n| n.pin)
        .map(|n| n.key.clone())
        .collect()
}

/// A page's crossings and the pins among `named`, before or after
/// Arrange.
struct ArrangeCount {
    crossings: usize,
    pins: usize,
}

impl Operandi {
    /// `operandi.graph.pinSelection`: P over a Schematic. The canvas pins
    /// or unpins the selected nodes on its next frame, where it knows the
    /// page.
    pub(crate) fn graph_pin_selection_command(&mut self) {
        self.schematic.pin_requested = true;
    }

    /// `operandi.graph.arrangeSafeZone value:<units>` (NG-212f): a user
    /// preference, never saved in the scene, never an undo step.
    pub(crate) fn graph_arrange_safe_zone_command(&mut self, rest: &str) {
        let value = rest.trim().trim_start_matches("value:").trim();
        match value.parse::<u16>() {
            Ok(v) if SAFE_ZONE_RANGE.contains(&v) => {
                self.ui_preferences.arrange_safe_zone = v;
                self.save_ui_preferences();
                self.status = format!("Arrange safe zone {v}");
            }
            _ => {
                self.status = format!(
                    "operandi.graph.arrangeSafeZone: value is a number from {} to {}, not \"{value}\"",
                    SAFE_ZONE_RANGE.start(),
                    SAFE_ZONE_RANGE.end()
                );
                self.last_failure = Some(self.status.clone());
            }
        }
    }

    /// The Pin button and the safe zone, next to Arrange.
    pub(super) fn schematic_pin_buttons(
        &mut self,
        ui: &mut Ui,
        page: PageId,
        view: &PageView,
        lines: &mut Vec<String>,
    ) {
        let selected: Vec<String> = view
            .positions
            .keys()
            .filter(|k| self.schematic.selected_nodes.contains(*k))
            .cloned()
            .collect();
        let requested = std::mem::take(&mut self.schematic.pin_requested);
        let why = selected
            .is_empty()
            .then_some("Select nodes to pin them (NG-212e)");
        let clicked = ui
            .gated(why, egui::Button::new("Pin"))
            .on_hover_text("Pin or unpin the selected nodes: Arrange leaves pinned nodes where they are (P, NG-212e)\noperandi.graph.pin")
            .clicked();
        if requested || clicked {
            if selected.is_empty() {
                self.schematic.note = Some("Select nodes to pin them".into());
            } else {
                let line = format!(
                    "operandi.graph.pin workspace:{{ws}} nodes:{} on:toggle",
                    selected.join(",")
                );
                self.schematic_on_page(page, view, line, lines);
            }
        }
        let mut safe = self.ui_preferences.arrange_safe_zone;
        let field = ui
            .add(
                egui::DragValue::new(&mut safe)
                    .range(SAFE_ZONE_RANGE)
                    .speed(1.0)
                    .prefix("Gap "),
            )
            .on_hover_text("The safe zone: the smallest gap Arrange leaves between nodes (NG-212f)\noperandi.graph.arrangeSafeZone");
        if field.changed() {
            lines.push(format!("operandi.graph.arrangeSafeZone value:{safe}"));
        }
    }

    /// Before an Arrange line runs: the page's crossings and the pins it
    /// names.
    fn arrange_count(&self, line: &str) -> Option<ArrangeCount> {
        let rest = line.strip_prefix("operandi.rig.schematicArrange ")?;
        let ws: u64 = rest
            .split_whitespace()
            .find_map(|w| w.strip_prefix("workspace:"))?
            .parse()
            .ok()?;
        let m = Metrics::default();
        let view = schematic_pages::page(&self.editor.scene, PageId::Saved(ws), &m);
        let compact = self.ui_preferences.graph_compact;
        let vertical = self.ui_preferences.rig_vertical;
        let size = |k: &str| match view.schematic.nodes.iter().find(|n| n.key == k) {
            Some(n) if compact => schematic_layout::compact_size(n, vertical),
            Some(n) => [m.node_w, m.height(n)],
            None => [m.node_w, m.head_h],
        };
        let pins = pinned_keys(&self.editor.scene, PageId::Saved(ws));
        let named = |k: &String| rest.contains(k.as_str());
        Some(ArrangeCount {
            crossings: schematic_pin::crossings(&view, &size),
            pins: pins.iter().filter(|k| named(k)).count(),
        })
    }

    /// Runs `line`; when it's an Arrange, says in the status bar how many
    /// wires crossed before and after and how many pinned nodes stayed
    /// (NG-212b, NG-212e).
    pub(super) fn schematic_execute_counted(&mut self, line: &str) {
        let before = self.arrange_count(line);
        self.execute(line);
        let (Some(before), Some(after)) = (before, self.arrange_count(line)) else {
            return;
        };
        if self.last_failure.is_some() {
            return;
        }
        let pins = match before.pins {
            0 => String::new(),
            1 => "; 1 pinned node stayed".into(),
            n => format!("; {n} pinned nodes stayed"),
        };
        self.schematic.note = Some(format!(
            "Arrange: {} crossings before, {} after{pins}",
            before.crossings, after.crossings
        ));
    }
}

/// The default safe zone, for the preferences' default (NG-212f).
pub(crate) const DEFAULT_SAFE_ZONE: u16 = SAFE_ZONE as u16;
