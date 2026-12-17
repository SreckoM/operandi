//! The toolbar's Arrange (NG-212d): the selected nodes (a selected group
//! stands for its nodes), or the whole page when nothing is selected.
//! Groups go as blocks (NG-212c). It names the nodes, so nodes placed by hand
//! are arranged too (they only stay put once pins exist, NG-212e).

use operandi_core::rigging::graph_groups;
use operandi_core::rigging::schematic_pages::PageView;

use crate::*;

impl Operandi {
    /// The nodes Arrange lays out on `view`, or why it can't.
    pub(super) fn schematic_arrange_keys(
        &self,
        view: &PageView,
    ) -> std::result::Result<Vec<String>, String> {
        let scene = &self.editor.scene;
        // A selected group stands for every node in it (NG-212d).
        let groups: Vec<u64> = self
            .schematic
            .selected_nodes
            .iter()
            .filter_map(|k| graph_groups::parse_key(k))
            .collect();
        // Inside a group, its nodes are the whole page (NG-216).
        let inside = self.schematic.inside;
        let here: Vec<String> = view
            .positions
            .keys()
            .filter(|k| inside.is_none_or(|g| graph_groups::inside(scene, k, g)))
            .cloned()
            .collect();
        let selected: Vec<String> = here
            .iter()
            .filter(|k| {
                // Only nodes picked on the canvas: items selected elsewhere
                // don't count (Sylvain, 2026-12-17).
                self.schematic.selected_nodes.contains(*k)
                    || groups.iter().any(|g| graph_groups::inside(scene, k, *g))
            })
            .cloned()
            .collect();
        match selected.len() {
            // A group on its own arranges its inside (NG-212d).
            1 if !groups.is_empty() => Ok(selected),
            0 => Ok(here),
            1 => Err("Select two or more nodes to arrange them, or none for the whole page".into()),
            _ => Ok(selected),
        }
    }

    /// The Arrange line for `view`, or a note saying why there is none.
    pub(super) fn schematic_arrange_line(&mut self, view: &PageView) -> Option<String> {
        match self.schematic_arrange_keys(view) {
            Ok(keys) if keys.len() > 1 => Some(format!(
                "operandi.rig.schematicArrange workspace:{{ws}} nodes:{{{}}}{}{}{}",
                keys.join(","),
                // Down the page when the flow runs down (NG-212), at the
                // nodes' drawn size (NG-212a).
                if self.ui_preferences.rig_vertical {
                    " vertical:true"
                } else {
                    ""
                },
                if self.ui_preferences.graph_compact {
                    " compact:true"
                } else {
                    ""
                },
                // The user's safe zone, when it isn't the default (NG-212f).
                if self.ui_preferences.arrange_safe_zone
                    == super::schematic_pin_ui::DEFAULT_SAFE_ZONE
                {
                    String::new()
                } else {
                    format!(" safeZone:{}", self.ui_preferences.arrange_safe_zone)
                }
            )),
            Ok(_) => {
                self.schematic.note = Some("Nothing to arrange on this page".into());
                None
            }
            Err(why) => {
                self.schematic.note = Some(why);
                None
            }
        }
    }
}
