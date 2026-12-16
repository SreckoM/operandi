//! The toolbar's Arrange (NG-212d): the selected nodes, or the whole page
//! when nothing is selected. It names the nodes, so nodes placed by hand
//! are arranged too (they only stay put once pins exist, NG-212e).

use operandi_core::rigging::schematic_pages::PageView;

use crate::*;

impl Operandi {
    /// The nodes Arrange lays out on `view`, or why it can't.
    pub(super) fn schematic_arrange_keys(
        &self,
        view: &PageView,
    ) -> std::result::Result<Vec<String>, String> {
        let items = self.editor.scene.selected_items();
        let selected: Vec<String> = view
            .positions
            .keys()
            .filter(|k| {
                self.schematic.selected_nodes.contains(*k)
                    || k.strip_prefix("item:")
                        .and_then(|id| id.parse().ok())
                        .is_some_and(|id| items.contains(&id))
            })
            .cloned()
            .collect();
        match selected.len() {
            0 => Ok(view.positions.keys().cloned().collect()),
            1 => Err("Select two or more nodes to arrange them, or none for the whole page".into()),
            _ => Ok(selected),
        }
    }

    /// The Arrange line for `view`, or a note saying why there is none.
    pub(super) fn schematic_arrange_line(&mut self, view: &PageView) -> Option<String> {
        match self.schematic_arrange_keys(view) {
            Ok(keys) if keys.len() > 1 => Some(format!(
                "operandi.rig.schematicArrange workspace:{{ws}} nodes:{{{}}}",
                keys.join(",")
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
