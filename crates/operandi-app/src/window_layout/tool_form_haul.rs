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
//!   value (replace). A left or right click opens the haul menu: the six
//!   buttons and directions, ticked where they drive the value (picking an
//!   unticked one moves the value to it, a ticked one takes it off; Jason
//!   2026-12-14, provisional OH-Q13), then Clear This / Clear All (OH-03).
//!
//! The choices live in `Operandi::haul_overrides` (core
//! `haul::overrides`), per tool, for this session; the 3D view's drag reads
//! them in `view/haul_view.rs`. The drawing and the drag pick are the
//! Channels panel's Haul column's (`anim/channels_list_haul.rs`).
use crate::anim::channels_list_haul::{
    BLOCKED_LEFT, SlotTick, button_index, haul_menu, pick_slot, slot_entries,
};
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
    /// The menu's unticked `slot`: it alone drives the value now.
    Reassign(Slot),
    /// The menu's ticked `slot`: it stops driving the value.
    Unassign(Slot),
    ClearThis,
    ClearAll,
    /// Save Hauling as Default (FreeHaul stage 4, OH-20).
    SaveDefault,
    /// Load Default Hauling: back to the saved default, else the factory.
    LoadDefault,
    /// Restore Factory Hauling: forget the saved default.
    RestoreFactory,
}

/// What one haul icon shows and offers.
struct CellState<'a> {
    /// The slots that drive its value.
    slots: &'a [Slot],
    /// Those the tool's own drag drives it with (the menu can't change them).
    own: &'a [Slot],
    /// The tool has some haul (Clear All).
    any: bool,
    /// The left button can take a haul (`left_hauls`).
    left: bool,
    /// The pointer is over the icon's row: an empty icon shows faintly
    /// (Jason 2026-12-14: a value with no haul shows the icon on hover).
    row_hot: bool,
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
        // The falloff and Constrain to Background sections own their
        // values whatever tool is on (Jason 2026-12-14, provisional).
        let owner = if panel.is_section() {
            Owner::Panel(panel)
        } else {
            self.haul_panel_owner()?
        };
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
        let own = own_drag_slots(owner, key);
        for own in &own {
            if !slots.contains(own) {
                slots.push(*own);
            }
        }
        let any = operandi_core::haul::overrides::SLOTS.into_iter().any(|s| {
            !self
                .haul_overrides
                .targets(&owner_id, factory, s)
                .is_empty()
        });
        let row_hot = ui.rect_contains_pointer(rect.union(row));
        let state = CellState {
            slots: &slots,
            own: &own,
            any,
            left: self.left_hauls(owner),
            row_hot,
        };
        let ask = cell(ui, id, rect, &state);
        self.do_cell_ask(owner, key, label, ask);
    }

    /// Whether a left drag in the 3D view can haul `owner`'s values: the
    /// editor tools' left press checks the user's hauls after their
    /// handles; the tools with a panel of their own (Bridge, Spike, the
    /// brushes, Pen ...) keep every left click and drag for themselves
    /// (provisional, Jason 2026-12-14 "any number on a tool").
    fn left_hauls(&self, owner: Owner) -> bool {
        match owner {
            Owner::Panel(p) if p.is_section() => self.editor.session.live.is_some(),
            Owner::Panel(_) => false,
            _ => true,
        }
    }

    /// Does what a haul icon asked (`ask`) for field `key` of `owner`.
    fn do_cell_ask(&mut self, owner: Owner, key: &str, label: &str, ask: CellAsk) {
        if let CellAsk::Assign { slot, .. } | CellAsk::Reassign(slot) = ask
            && slot.button == operandi_core::haul::Button::Left
            && !self.left_hauls(owner)
        {
            self.status = BLOCKED_LEFT.into();
            return;
        }
        let (owner_id, factory) = (owner.id(), owner.row());
        let changed = match ask {
            CellAsk::None => return,
            CellAsk::Assign { slot, replace } => {
                self.haul_overrides
                    .assign(&owner_id, factory, slot, key, replace);
                Some(slot)
            }
            CellAsk::Reassign(slot) => {
                self.haul_overrides.reassign(&owner_id, factory, slot, key);
                Some(slot)
            }
            CellAsk::Unassign(slot) => {
                self.haul_overrides.unassign(&owner_id, factory, slot, key);
                self.status = format!("{label}: {} no longer hauls it", slot_words(slot));
                None
            }
            CellAsk::ClearThis => {
                self.haul_overrides.clear_value(&owner_id, factory, key);
                self.status = format!("{label}: no drag hauls it now");
                None
            }
            CellAsk::ClearAll => {
                self.haul_overrides.clear_all(&owner_id);
                self.status = "No drag hauls this tool's values now".into();
                None
            }
            CellAsk::SaveDefault | CellAsk::LoadDefault | CellAsk::RestoreFactory => {
                self.haul_defaults(owner, ask);
                None
            }
        };
        if let Some(slot) = changed {
            let labels: Vec<String> = self
                .haul_targets(owner, slot)
                .iter()
                .map(|k| self.haul_label(owner, k))
                .collect();
            self.status = format!("{} hauls {}", slot_words(slot), labels.join(", "));
        }
    }

    /// FreeHaul stage 4 (OH-20): Save Hauling as Default, Load Default
    /// Hauling and Restore Factory Hauling for `owner`. Saving and
    /// restoring write `hauling.json` in the data folder.
    fn haul_defaults(&mut self, owner: Owner, ask: CellAsk) {
        let (owner_id, factory) = (owner.id(), owner.row());
        let write = match ask {
            CellAsk::SaveDefault => {
                self.haul_saved
                    .store(&owner_id, &self.haul_overrides, factory);
                self.status = "Saved this tool's hauling as its default".into();
                true
            }
            CellAsk::LoadDefault => {
                self.haul_saved
                    .load_into(&owner_id, &mut self.haul_overrides);
                self.status = if self.haul_saved.has(&owner_id) {
                    "This tool's saved hauling is back".into()
                } else {
                    "This tool's factory hauling is back (nothing saved)".into()
                };
                false
            }
            CellAsk::RestoreFactory => {
                self.haul_saved.forget(&owner_id);
                self.haul_overrides.restore(&owner_id);
                self.status = "This tool's factory hauling is back".into();
                true
            }
            _ => false,
        };
        if write {
            let path = self.environment.paths().hauling();
            let saved = path
                .parent()
                .map_or(Ok(()), std::fs::create_dir_all)
                .and_then(|()| std::fs::write(&path, self.haul_saved.to_json()));
            if let Err(e) = saved {
                self.status = format!("Couldn't save hauling defaults: {e}");
            }
        }
    }

    /// At start: each tool's saved hauling replaces its factory hauling.
    pub(crate) fn load_saved_hauls(&mut self) {
        let path = self.environment.paths().hauling();
        let bytes = std::fs::read(path).unwrap_or_default();
        self.haul_saved = operandi_core::haul::saved::Saved::from_json(&bytes);
        self.haul_saved.load_all(&mut self.haul_overrides);
    }
}

/// Draws one haul icon for `state` and answers what it asked.
fn cell(ui: &mut Ui, id: Id, rect: Rect, state: &CellState) -> CellAsk {
    let hit = ui.interact(rect, id, Sense::click_and_drag());
    match state.slots.first() {
        Some(slot) => paint_haul(
            ui,
            rect,
            Some(button_index(slot.button)),
            Some(slot.axis == Axis::Up),
            false,
        ),
        None if hit.hovered() || state.row_hot => paint_haul(ui, rect, None, None, true),
        None => {}
    }
    let hauled = if state.slots.is_empty() {
        String::new()
    } else {
        let words: Vec<String> = state.slots.iter().map(|s| slot_words(*s)).collect();
        format!("Hauled by: {}\n", words.join(", "))
    };
    let hit = hit.on_hover_text(format!(
        "{hauled}Drag here with a mouse button, sideways or up and down, to haul this value with \
         that button and direction (Ctrl: only this value); click to change or clear it"
    ));
    let mut ask = match pick_slot(ui, id, &hit) {
        Some((slot, replace)) => CellAsk::Assign { slot, replace },
        None => CellAsk::None,
    };
    haul_menu(&hit).show(|ui| {
        if let Some(menu) = menu_entries(ui, state) {
            ask = menu;
        }
    });
    ask
}

/// The haul icon's menu (UIC-326): the six slots, the clear entries and
/// the tool's saved default (FreeHaul stage 4).
fn menu_entries(ui: &mut Ui, state: &CellState) -> Option<CellAsk> {
    let tick = |slot: Slot| {
        if !state.left && slot.button == operandi_core::haul::Button::Left {
            SlotTick::Blocked
        } else {
            tick_of(state.slots, state.own, slot)
        }
    };
    if let Some(slot) = slot_entries(ui, tick) {
        return Some(match tick(slot) {
            SlotTick::Off | SlotTick::Blocked => CellAsk::Reassign(slot),
            _ => CellAsk::Unassign(slot),
        });
    }
    let entries = [
        (
            "Clear This Hauling Assignment",
            crate::unavailable::unless(!state.slots.is_empty(), "No drag hauls this value"),
            CellAsk::ClearThis,
        ),
        (
            "Clear All Hauling Assignments",
            crate::unavailable::unless(state.any, "No drag hauls this tool's values"),
            CellAsk::ClearAll,
        ),
    ];
    let defaults = [
        ("Save Hauling as Default", CellAsk::SaveDefault),
        ("Load Default Hauling", CellAsk::LoadDefault),
        ("Restore Factory Hauling", CellAsk::RestoreFactory),
    ];
    let mut picked = None;
    for (text, why, ask) in entries {
        if ui.gated(why, egui::Button::new(text)).clicked() {
            picked = Some(ask);
        }
    }
    ui.separator();
    for (text, ask) in defaults {
        if ui.button(text).clicked() {
            picked = Some(ask);
        }
    }
    if picked.is_some() {
        ui.close();
    }
    picked
}

/// How the haul menu shows `slot` for a value driven by `slots`, `own`
/// of them by the tool's own drag.
fn tick_of(slots: &[Slot], own: &[Slot], slot: Slot) -> SlotTick {
    if own.contains(&slot) {
        SlotTick::Fixed
    } else if slots.contains(&slot) {
        SlotTick::On
    } else {
        SlotTick::Off
    }
}
