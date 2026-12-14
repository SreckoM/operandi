//! UIC-326 (FreeHaul stage 2): the haul icon at the left edge of each
//! haulable number field in Tool Properties and Mini Properties.
//!
//! - The icon's column is kept on every row of a panel whose tool can be
//!   hauled, so rows never shift when an icon appears.
//! - Empty until hovered (the faint mouse); a field some button and
//!   direction drives shows the lit mouse and its arrow. Several show the
//!   first; the tooltip lists them all (provisional, OH-Q12).
//! - Dragging on it with a button, sideways or up and down: that button and
//!   direction also drive this value (OH-02); with Ctrl it drives only this
//!   value (replace). A click opens Clear This / Clear All (OH-03).
//!
//! The choices live in `Operandi::haul_overrides` (core
//! `haul::overrides`), per tool, for this session; the 3D view's drag reads
//! them in `view/haul_view.rs`. The drawing and the drag pick are the
//! Channels panel's Haul column's (`anim/channels_list_haul.rs`).
use crate::anim::channels_list_haul::{button_index, pick_slot};
use crate::anim::channels_list_icons::paint_haul;
use crate::form::Kind;
use crate::haul_view::Owner;
use crate::tool_form::{Bind, Field, ToolFields, ToolForm};
use crate::unavailable::Gate;
use crate::*;
use operandi_core::haul::{Axis, Button, Slot};

/// The haul icon's column at the left of a haulable panel, points: the
/// Channels panel's Haul mark fits in it (`channel_haul_ui::MARK_WIDTH`).
pub(crate) const GUTTER: f32 = 34.;

/// What a haul icon asked for this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum CellAsk {
    None,
    /// The slot also drives the value; `replace`: only the value.
    Assign {
        slot: Slot,
        replace: bool,
    },
    ClearThis,
    ClearAll,
}

/// Where a test finds field `key`'s haul icon.
#[cfg(test)]
pub(crate) fn cell_rect_id(key: &str) -> Id {
    Id::new(("haul-cell-rect", key))
}

/// "Right drag sideways" and the like.
pub(crate) fn slot_words(slot: Slot) -> String {
    let button = match slot.button {
        Button::Left => "Left",
        Button::Middle => "Middle",
        Button::Right => "Right",
    };
    let axis = match slot.axis {
        Axis::Sideways => "sideways",
        Axis::Up => "up and down",
    };
    format!("{button} drag {axis}")
}

/// Whether `field` can carry a haul icon: a number the haul can read and
/// write through its own setter (`haul_view::field_info`).
pub(crate) fn haulable<P>(field: &Field<P>) -> bool {
    matches!(
        (&field.bind, &field.row.kind),
        (Bind::Number { .. }, Kind::Number { .. })
    )
}

/// The tool's own left drag in the view (off the handles), which the haul
/// table doesn't list: `(tool, field key, axis)`. Their icons show that
/// drag too (Jason, 2026-12-13: Bevel's Shift and Inset and Smooth
/// Shift's Offset had none). Kept in step with `update_off_handle` in
/// `viewport/handle_drag.rs`, whose comments give the sources (DT-02,
/// DT-12, DT-17, DT-18 ...).
const OWN_DRAGS: &[(Tool, &str, Axis)] = &[
    (Tool::Bevel, "inset", Axis::Sideways),
    (Tool::Bevel, "shift", Axis::Up),
    (Tool::Chamfer, "chamfer_offset", Axis::Sideways),
    (Tool::EdgeBevel, "chamfer_offset", Axis::Sideways),
    (Tool::EdgeBevel, "ebc_mitering", Axis::Up),
    (Tool::EdgeChamfer, "chamfer_offset", Axis::Sideways),
    (Tool::EdgeCrease, "edge_weight", Axis::Sideways),
    (Tool::EdgeExtrude, "inset", Axis::Sideways),
    (Tool::EdgeExtrude, "shift", Axis::Up),
    (Tool::EdgeRelax, "shift", Axis::Sideways),
    (Tool::Inset, "inset", Axis::Sideways),
    (Tool::Jitter, "jitter_range", Axis::Sideways),
    (Tool::LinearAlign, "linear_weight", Axis::Sideways),
    (Tool::Push, "shift", Axis::Up),
    (Tool::Quantize, "quantize_step", Axis::Sideways),
    (Tool::RadialAlign, "radial_radius", Axis::Sideways),
    (Tool::RadialAlign, "radial_start", Axis::Up),
    (Tool::Shift, "shift", Axis::Up),
    (Tool::SmartInset, "smart_inset_offset", Axis::Sideways),
    (Tool::Smooth, "smooth_strength", Axis::Sideways),
    (Tool::SmoothShift, "sst_offset", Axis::Sideways),
    (Tool::SymmetryTool, "symmetry_threshold", Axis::Sideways),
    (Tool::Thicken, "sst_offset", Axis::Sideways),
    (Tool::TwistBevel, "shift", Axis::Up),
    (Tool::VertexExtrude, "inset", Axis::Sideways),
    (Tool::VertexExtrude, "shift", Axis::Up),
    (Tool::VertexMerge, "shift", Axis::Sideways),
];

/// The slots the tool's own left drag drives `key` with (`OWN_DRAGS`).
pub(crate) fn own_drag_slots(owner: Owner, key: &str) -> Vec<Slot> {
    let Owner::Tool(tool) = owner else {
        return Vec::new();
    };
    OWN_DRAGS
        .iter()
        .filter(|(t, k, _)| *t == tool && *k == key)
        .map(|&(_, _, axis)| Slot {
            button: Button::Left,
            axis,
        })
        .collect()
}

/// Draws `add` with the haul icons' column at its left when `on`.
pub(crate) fn with_gutter<R>(ui: &mut Ui, on: bool, add: impl FnOnce(&mut Ui) -> R) -> R {
    if !on {
        return add(ui);
    }
    egui::Frame::NONE
        .inner_margin(egui::Margin {
            left: GUTTER as i8,
            ..egui::Margin::same(0)
        })
        .show(ui, add)
        .inner
}

impl Operandi {
    /// The haul owner of panel `T` while it shows: the live tool or create
    /// session, when `T` is the panel the haul writes through.
    pub(crate) fn haul_cell_owner<T: ToolFields>(&self, form: &ToolForm<T::P>) -> Option<Owner> {
        let panel = T::HAUL_PANEL?;
        let owner = self.haul_panel_owner()?;
        (crate::haul_view::panel(owner) == panel && form.fields().iter().any(|f| haulable(f)))
            .then_some(owner)
    }

    /// The haul icon for field `key` (labelled `label`) on the row drawn
    /// at `row`, in the column left of it.
    pub(crate) fn field_haul_cell(
        &mut self,
        ui: &mut Ui,
        owner: Owner,
        key: &str,
        label: &str,
        row: Rect,
    ) {
        let rect = Rect::from_min_size(
            pos2(row.left() - GUTTER, row.top()),
            vec2(GUTTER, crate::option_row::ROW_HEIGHT),
        );
        // Where tests find the icon (not in `field_rects`, which lists
        // the fields themselves).
        #[cfg(test)]
        ui.ctx()
            .data_mut(|d| d.insert_temp(cell_rect_id(key), rect));
        let id = ui.id().with(("haul-cell", key));
        let (owner_id, factory) = (owner.id(), owner.row());
        let mut slots = self.haul_overrides.slots_of(&owner_id, factory, key);
        for own in own_drag_slots(owner, key) {
            if !slots.contains(&own) {
                slots.push(own);
            }
        }
        let any = operandi_core::haul::overrides::SLOTS.into_iter().any(|s| {
            !self
                .haul_overrides
                .targets(&owner_id, factory, s)
                .is_empty()
        });
        let ask = cell(ui, id, rect, &slots, any);
        let mut changed = None;
        match ask {
            CellAsk::None => return,
            CellAsk::Assign { slot, replace } => {
                self.haul_overrides
                    .assign(&owner_id, factory, slot, key, replace);
                changed = Some(slot);
            }
            CellAsk::ClearThis => {
                self.haul_overrides.clear_value(&owner_id, factory, key);
                self.status = format!("{label}: no drag hauls it now");
            }
            CellAsk::ClearAll => {
                self.haul_overrides.clear_all(&owner_id);
                self.status = "No drag hauls this tool's values now".into();
            }
        }
        if let Some(slot) = changed {
            let labels: Vec<String> = self
                .haul_targets(owner, slot)
                .iter()
                .map(|k| self.haul_label(owner, k))
                .collect();
            self.status = format!("{} hauls {}", slot_words(slot), labels.join(", "));
        }
    }
}

/// Draws one haul icon showing `slots` (the slots that drive its value;
/// `any`: the tool has some haul, for Clear All) and answers what it asked.
fn cell(ui: &mut Ui, id: Id, rect: Rect, slots: &[Slot], any: bool) -> CellAsk {
    let hit = ui.interact(rect, id, Sense::click_and_drag());
    match slots.first() {
        Some(slot) => paint_haul(
            ui,
            rect,
            Some(button_index(slot.button)),
            Some(slot.axis == Axis::Up),
            false,
        ),
        None if hit.hovered() => paint_haul(ui, rect, None, None, true),
        None => {}
    }
    let hauled = if slots.is_empty() {
        String::new()
    } else {
        let words: Vec<String> = slots.iter().map(|s| slot_words(*s)).collect();
        format!("Hauled by: {}\n", words.join(", "))
    };
    let hit = hit.on_hover_text(format!(
        "{hauled}Drag here with a mouse button, sideways or up and down, to haul this value with \
         that button and direction (Ctrl: only this value); click for the clear menu"
    ));
    let mut ask = match pick_slot(ui, id, &hit) {
        Some((slot, replace)) => CellAsk::Assign { slot, replace },
        None => CellAsk::None,
    };
    egui::Popup::menu(&hit).show(|ui| {
        if ui
            .gated(
                crate::unavailable::unless(!slots.is_empty(), "No drag hauls this value"),
                egui::Button::new("Clear This Hauling Assignment"),
            )
            .clicked()
        {
            ask = CellAsk::ClearThis;
            ui.close();
        }
        if ui
            .gated(
                crate::unavailable::unless(any, "No drag hauls this tool's values"),
                egui::Button::new("Clear All Hauling Assignments"),
            )
            .clicked()
        {
            ask = CellAsk::ClearAll;
            ui.close();
        }
    });
    ask
}
