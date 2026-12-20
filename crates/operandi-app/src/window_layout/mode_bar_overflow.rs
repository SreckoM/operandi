//! The mode bar's parts and its overflow menu (#445). When the window is
//! too narrow for the whole bar, the parts that don't fit leave the bar's
//! end and go into a "»" menu after the last part that fits, so every
//! button stays reachable at any window width (the same idea as the tab
//! overflow, UIC-155).
//!
//! Each part's width is measured as it draws and kept for the next frame;
//! the bar shows as many parts as fit in that order.

use crate::*;
use egui::containers::PopupCloseBehavior;

/// The mode bar's parts, left to right.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ModeBarPart {
    /// Vertices, Edges, Polygons (MB-01..15), then Items.
    Components,
    /// Materials (polygon tag) mode and its tag type (Note 04), then the
    /// nested Center / Pivot button to its right (Jason, 2026-12-14).
    Tags,
    ActionCenter,
    Falloff,
    Symmetry,
    /// MC-03.
    MeshConstraint,
    /// SN-01.
    Snapping,
    /// Issue #142.
    WorkPlane,
    /// DA-1.
    DropAction,
    /// Render (F9) and Preview (F8).
    Render,
    /// TK-70: the timeline's clock button.
    Timeline,
}

impl ModeBarPart {
    pub(crate) const ALL: [ModeBarPart; 11] = [
        ModeBarPart::Components,
        ModeBarPart::Tags,
        ModeBarPart::ActionCenter,
        ModeBarPart::Falloff,
        ModeBarPart::Symmetry,
        ModeBarPart::MeshConstraint,
        ModeBarPart::Snapping,
        ModeBarPart::WorkPlane,
        ModeBarPart::DropAction,
        ModeBarPart::Render,
        ModeBarPart::Timeline,
    ];

    /// The part's name in the overflow button's tooltip.
    pub(crate) fn name(self) -> &'static str {
        match self {
            ModeBarPart::Components => "Selection Modes",
            ModeBarPart::Tags => "Materials, Center and Pivot",
            ModeBarPart::ActionCenter => "Action Center",
            ModeBarPart::Falloff => "Falloff",
            ModeBarPart::Symmetry => "Symmetry",
            ModeBarPart::MeshConstraint => "Mesh Constraint",
            ModeBarPart::Snapping => "Snapping",
            ModeBarPart::WorkPlane => "Work Plane",
            ModeBarPart::DropAction => "Drop Action",
            ModeBarPart::Render => "Render and Preview",
            ModeBarPart::Timeline => "Timeline",
        }
    }

    /// Parts that start a group have a separator before them, as the bar
    /// always had: after the selection modes, after Materials and before
    /// the timeline button.
    fn starts_group(self) -> bool {
        matches!(
            self,
            ModeBarPart::Tags | ModeBarPart::ActionCenter | ModeBarPart::Timeline
        )
    }
}

/// The room kept at the bar's end for the overflow button: the "»" glyph
/// and egui's button padding, with a little to spare.
const OVERFLOW_BUTTON_WIDTH: f32 = 24.;

/// The overflow button's glyph.
pub(crate) const OVERFLOW_GLYPH: &str = "»";

/// Where each part's width from the last frame it was drawn is kept.
fn widths_id() -> Id {
    Id::new("mode-bar-part-widths")
}

/// How many of the parts, in order, fit in `available` points when they
/// are `widths` wide with `spacing` between them. When they don't all
/// fit, room for the overflow button (`overflow` wide, after one more
/// `spacing`) is kept at the end. A part never yet drawn has width 0, so
/// it is drawn (and measured) once before it can move into the menu.
pub(crate) fn shown_count(widths: &[f32], available: f32, spacing: f32, overflow: f32) -> usize {
    let total = widths.iter().sum::<f32>() + spacing * widths.len().saturating_sub(1) as f32;
    if total <= available {
        return widths.len();
    }
    let room = available - overflow - spacing;
    let mut used = 0.;
    for (count, width) in widths.iter().enumerate() {
        let gap = if count == 0 { 0. } else { spacing };
        used += gap + width;
        if used > room {
            return count;
        }
    }
    widths.len()
}

impl Operandi {
    /// The mode bar's parts that fit in `ui`'s row, then the overflow
    /// button with the rest.
    pub(crate) fn mode_bar_parts(&mut self, ui: &mut Ui) {
        let mut widths = ui
            .data(|d| d.get_temp::<[f32; ModeBarPart::ALL.len()]>(widths_id()))
            .unwrap_or_default();
        // The room up to the bar's visible edge. A wider row above it (the
        // tool set bar in a narrow window) can stretch the panel's own
        // width past the window, so the clip edge decides.
        let available = ui
            .available_width()
            .min(ui.clip_rect().right() - ui.cursor().min.x);
        let count = shown_count(
            &widths,
            available,
            ui.spacing().item_spacing.x,
            OVERFLOW_BUTTON_WIDTH,
        );
        for (k, &part) in ModeBarPart::ALL[..count].iter().enumerate() {
            let drawn = ui.scope(|ui| {
                if part.starts_group() {
                    ui.separator();
                }
                self.mode_bar_part(ui, part);
            });
            widths[k] = drawn.response.rect.width();
            #[cfg(test)]
            self.layouts
                .mode_bar_rects
                .insert(format!("part:{}", part.name()), drawn.response.rect);
        }
        ui.data_mut(|d| d.insert_temp(widths_id(), widths));
        let hidden = &ModeBarPart::ALL[count..];
        #[cfg(test)]
        {
            self.layouts.mode_bar_hidden = hidden.to_vec();
            self.layouts.mode_bar_overflow_rect = None;
        }
        if !hidden.is_empty() {
            self.mode_bar_overflow(ui, hidden);
        }
    }

    /// The "»" button at the bar's end; its menu holds the parts that
    /// didn't fit, every button on a line of its own, working as they do
    /// in the bar. It stays
    /// open while its own buttons are clicked (Snapping and other
    /// switches), so their drop-downs can open from it; a click outside
    /// it, or a choice in one of those drop-downs, closes it.
    fn mode_bar_overflow(&mut self, ui: &mut Ui, hidden: &[ModeBarPart]) {
        let names: Vec<&str> = hidden.iter().map(|p| p.name()).collect();
        let response = ui
            .button(OVERFLOW_GLYPH)
            .on_hover_text(format!("More: {}", names.join(", ")));
        #[cfg(test)]
        {
            self.layouts.mode_bar_overflow_rect = Some(response.rect);
        }
        Popup::menu(&response)
            .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| {
                #[cfg(test)]
                self.layouts.mode_bar_menu_parts.clear();
                for (k, &part) in hidden.iter().enumerate() {
                    if k > 0 && part.starts_group() {
                        ui.separator();
                    }
                    // UIC-323: one column. A part with several buttons
                    // (Render and Preview, the selection modes) stacks
                    // them too, instead of putting them side by side on
                    // its line (#445).
                    let drawn = ui.vertical(|ui| self.mode_bar_part(ui, part));
                    #[cfg(test)]
                    self.layouts
                        .mode_bar_menu_parts
                        .push((part, drawn.response.rect));
                    #[cfg(not(test))]
                    let _ = drawn;
                }
            });
    }

    /// Draws one part of the mode bar.
    fn mode_bar_part(&mut self, ui: &mut Ui, part: ModeBarPart) {
        match part {
            ModeBarPart::Components => {
                use crate::window_layout::button_variants::ButtonId;
                // SMB-01: the four selection switches come first.
                self.selection_toggles(ui);
                // MB-01..15: each mode button swaps to its variants while
                // Shift, Ctrl or Alt is held (button_variants.rs).
                for button in [
                    ButtonId::Vertices,
                    ButtonId::Edges,
                    ButtonId::Polygons,
                    ButtonId::Items,
                ] {
                    let response = self.component_button(ui, button);
                    self.variant_click(ui, button, &response);
                }
            }
            ModeBarPart::Tags => {
                self.tag_mode_controls(ui);
                self.center_pivot_button(ui);
            }
            ModeBarPart::ActionCenter => self.action_center_button(ui),
            ModeBarPart::Falloff => self.falloff_button(ui),
            ModeBarPart::Symmetry => self.symmetry_menu(ui),
            ModeBarPart::MeshConstraint => self.mesh_constraint_button(ui),
            ModeBarPart::Snapping => self.snapping_button(ui),
            ModeBarPart::WorkPlane => self.work_plane_button(ui),
            ModeBarPart::DropAction => self.drop_action_menu(ui),
            ModeBarPart::Render => self.render_buttons(ui),
            ModeBarPart::Timeline => self.timeline_toggle_button(ui),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SPACING: f32 = 4.;

    #[test]
    fn every_part_shows_when_the_bar_fits() {
        let widths = [100., 50., 80.];
        // 100 + 4 + 50 + 4 + 80 = 238.
        assert_eq!(shown_count(&widths, 238., SPACING, 24.), 3);
        assert_eq!(shown_count(&widths, 900., SPACING, 24.), 3);
    }

    #[test]
    fn a_narrow_bar_keeps_room_for_the_overflow_button() {
        let widths = [100., 50., 80.];
        // 237 is one short of all three; the button needs 24 + 4 after
        // the parts, so 100 + 4 + 50 = 154 fits under 237 - 28 = 209.
        assert_eq!(shown_count(&widths, 237., SPACING, 24.), 2);
        // 154 doesn't fit under 181 - 28 = 153: only the first part.
        assert_eq!(shown_count(&widths, 181., SPACING, 24.), 1);
        // Too narrow for even the first: everything is in the menu.
        assert_eq!(shown_count(&widths, 60., SPACING, 24.), 0);
    }

    #[test]
    fn parts_not_yet_measured_are_drawn_once() {
        // A part that was never drawn counts as 0 wide, so it is drawn
        // (and measured) before it can move into the menu.
        assert_eq!(shown_count(&[0., 0., 0.], 10., SPACING, 24.), 3);
    }

    #[test]
    fn every_part_has_a_name() {
        for part in ModeBarPart::ALL {
            assert!(!part.name().is_empty(), "{part:?}");
        }
    }
}
