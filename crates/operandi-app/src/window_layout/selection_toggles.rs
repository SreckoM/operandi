//! The four selection switches left of Vertices in the mode bar (spec
//! selection-mode-buttons 2026-12-20, SMB-01..07): Select Through, Lasso
//! Partial, Shortest Path and Auto Select. Small icon-only toggles, lit
//! while on (UIC-04 tooltips, UIC-323 overflow with the rest of the
//! Components part). Each runs its existing command, so the button, the
//! command, menus and keys always show one state (SMB-06).
use crate::unavailable::Gate;
use crate::*;

/// One switch: its command line, icon and tooltip (our own words, SMB-05).
pub(crate) struct SelectionToggle {
    pub(crate) line: &'static str,
    pub(crate) icon: icons::Icon,
    pub(crate) tooltip: &'static str,
}

/// SMB-01 order, left to right.
pub(crate) const SELECTION_TOGGLES: [SelectionToggle; 4] = [
    SelectionToggle {
        line: "Select Through",
        icon: icons::Icon::SelectThrough,
        tooltip: "Select Through: with Move, Rotate, Scale or Transform on, press on \
                  something unselected to select it and drag it",
    },
    SelectionToggle {
        line: "operandi.lasso.partial",
        icon: icons::Icon::LassoPartial,
        tooltip: "Lasso Partial: the lasso also takes edges and polygons it only \
                  partly covers. Hold 8 while lassoing for one lasso",
    },
    SelectionToggle {
        line: "Shortest Path Mode",
        icon: icons::Icon::ShortestPathMode,
        tooltip: "Shortest Path: Shift+click adds the element and the shortest path \
                  to it from the last selected one",
    },
    SelectionToggle {
        line: "componentMode.autoSelect",
        icon: icons::Icon::AutoSelect,
        tooltip: "Auto Select: with nothing selected, a click on a vertex, edge or \
                  polygon switches to that mode and selects it",
    },
];

impl Operandi {
    /// SMB-01..04: the four switches, one group with no divider, drawn
    /// before the Vertices button.
    pub(crate) fn selection_toggles(&mut self, ui: &mut Ui) {
        for toggle in &SELECTION_TOGGLES {
            self.selection_toggle(ui, toggle);
        }
    }

    fn selection_toggle(&mut self, ui: &mut Ui, toggle: &SelectionToggle) {
        let state = self.line_state(toggle.line).unwrap_or_default();
        let why = state.unavailable.clone();
        let response = ui
            .gated_ui(why.as_deref(), |ui| {
                ui.add(icons::button(ui, toggle.icon, "").selected(state.on))
            })
            .inner;
        #[cfg(test)]
        self.layouts
            .mode_bar_rects
            .insert(format!("toggle:{}", toggle.line), response.rect);
        let response = crate::unavailable::explain(response, why.as_deref());
        if response.on_hover_text(toggle.tooltip).clicked() {
            self.execute(toggle.line);
        }
    }
}
