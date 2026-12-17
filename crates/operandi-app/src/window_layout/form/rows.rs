//! Panel mode for panels that draw their rows themselves (UIC-100..124).
//!
//! `panel::show` draws a whole panel from a list of `Row`s. Most property
//! panels in Operandi read and write their values directly (a tool's
//! parameters, an item's channels), so this module gives them the same
//! look one row at a time: the same column maths (`layout::panel_layout`),
//! the same label, status circle, section bar and fields.
//!
//! - `scope` wraps one tab of a panel. Every row inside it shares one label
//!   edge: the label column is the longest label drawn in the scope last
//!   frame (UIC-111), so a label that appears re-lays the tab once.
//! - `status` before a row marks it as a channel and gives it a status
//!   light (UIC-110/112): a plain ring at the default, "Constant" (filled)
//!   once changed. Rows without one keep the light's space empty so every
//!   field edge lines up.
//! - Right-clicking a channel row's label or light offers Reset to Default
//!   (CH-Q1): the `*_d` rows put their default back themselves; rows drawn
//!   with `status` + `frame` read `take_reset` after drawing.
//! - `section` draws a darker foldable bar (UIC-105..107). Fold state is
//!   kept per section name across restarts (in the form memory).
//! - `row`, `check`, `number`, `choice`, `button` and `value` draw rows.
//!
//! `option_row` forwards to these, so every older panel picks up the same
//! layout without each row being rewritten.
use super::layout::{self, panel::*};
use super::status::ChannelStatus;
use super::widgets::{self, Fields};
use super::{Row, Unit, Value};
use crate::theme;
use crate::unavailable::Gate;
use eframe::egui::{
    self, Align, Align2, CornerRadius, Id, InnerResponse, Layout, Pos2, Rect, Response, Sense,
    Shape, Stroke, TextStyle, Ui, UiBuilder, pos2, vec2,
};
use std::cell::RefCell;
use std::collections::BTreeSet;

/// One open scope: the label column it measured last frame and what it
/// measures this frame.
struct Scope {
    id: Id,
    last: f32,
    measured: f32,
    /// A channel row was drawn in it this frame (#133: Cmd+C/V over it
    /// copy and paste channels).
    channels: bool,
}

#[derive(Default)]
struct State {
    scopes: Vec<Scope>,
    /// The next row's status light (UIC-112).
    status: Option<ChannelStatus>,
    /// The next row is this much taller, for its field's min/max labels.
    extra: f32,
    /// The last channel row's Reset to Default was chosen (CH-Q1).
    reset: bool,
    /// Inside `plain`: rows are settings, not channels, so none shows a
    /// status light (UIC-112).
    plain: usize,
    /// Sections whose fold differs from their default, by name.
    flipped: BTreeSet<String>,
    /// Labels of settings an instance overrides (shader layer menu §3):
    /// drawn in italics, with Revert to Source on right-click.
    overridden: BTreeSet<String>,
    /// The overridden label whose Revert to Source was picked.
    revert: Option<String>,
    /// `flipped` changed since the app last saved it.
    dirty: bool,
    /// The next row's channels for keying (UIC-112/119, TK-20/24): its
    /// light keys them, its label selects them, right-click has the key
    /// commands. Each entry is `item:name`.
    anim: Option<AnimRow>,
    /// Command lines the rows asked for this frame (the app runs them).
    requests: Vec<String>,
    /// #133: the channel rows (first `item:name` of each) in the order
    /// drawn this pass and the last, for Shift-click ranges.
    order: Vec<String>,
    last_order: Vec<String>,
    order_pass: u64,
    /// #133: the row last clicked without Shift, where a range starts.
    anchor: Option<String>,
    /// #133: the rows drawn selected this pass and the last (what a
    /// Cmd-sweep keeps when it moves back off a row).
    selected_rows: BTreeSet<String>,
    last_selected_rows: BTreeSet<String>,
    /// #133: a drag over the labels that selects the rows it spans.
    sweep: Option<Sweep>,
    /// #133: the pass in which the pointer was last over a scope with
    /// channel rows.
    over_channels_pass: Option<u64>,
    /// Panel presets: while `Some`, every keyable row drawn adds its
    /// channels here (`capture_channels`).
    capture: Option<Vec<String>>,
}

/// #133: a press on a channel label dragged over the rows: the rows from
/// `start` to the one under the pointer are selected, following the
/// pointer back as well as on.
struct Sweep {
    start: String,
    /// The row under the pointer the sweep last selected up to; `None`
    /// until the pointer reaches another row when the drag began on a
    /// selected label (that drag may still carry the selection to the
    /// Schematic, #54).
    current: Option<String>,
    /// Cmd held: the sweep adds to the selection instead of replacing it.
    add: bool,
    /// The rows that were selected when it began (a Cmd-sweep leaves them).
    before: BTreeSet<String>,
    /// The rows it has selected so far.
    swept: BTreeSet<String>,
}

/// A row that is a keyable channel (anim_ui.rs builds it).
#[derive(Clone, Debug, Default)]
pub(crate) struct AnimRow {
    /// `item:name` of each selected item's channel.
    pub channels: Vec<String>,
    /// Its label is selected for `S` (UIC-119).
    pub selected: bool,
    /// Its haul cell at the row's left edge (UIC-326), when its channels
    /// are numbers.
    pub haul: Option<crate::anim::properties_haul::RowHaul>,
}

/// Channels dragged from a row's label (#54): let go over the Schematic,
/// they show there as ports of their items. `selected`: the label was one
/// of the selected channels, so every selected channel goes.
#[derive(Clone, Debug)]
pub(crate) struct ChannelDrag {
    pub(crate) channels: Vec<String>,
    pub(crate) selected: bool,
}

/// Marks the next row as keyable channels `row` (after `set_status`).
pub(crate) fn anim_channel(row: AnimRow) {
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        if let Some(seen) = s.capture.as_mut() {
            for key in &row.channels {
                if !seen.contains(key) {
                    seen.push(key.clone());
                }
            }
        }
        s.anim = Some(row);
    });
}

/// Panel presets: runs `draw` and returns the channels (`item:name`, every
/// selected item's) of the keyable rows it drew, in order.
pub(crate) fn capture_channels(draw: impl FnOnce()) -> Vec<String> {
    let outer = STATE.with(|s| s.borrow_mut().capture.replace(Vec::new()));
    draw();
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        let seen = s.capture.take().unwrap_or_default();
        s.capture = outer;
        seen
    })
}

/// Whether rows are being drawn for `capture_channels`.
pub(crate) fn capturing() -> bool {
    STATE.with(|s| s.borrow().capture.is_some())
}

/// The lines rows asked for since the last call.
pub(crate) fn take_anim_requests() -> Vec<String> {
    STATE.with(|s| std::mem::take(&mut s.borrow_mut().requests))
}

fn take_anim() -> Option<AnimRow> {
    STATE.with(|s| s.borrow_mut().anim.take())
}

fn request(line: String) {
    STATE.with(|s| s.borrow_mut().requests.push(line));
}

/// #133: whether the pointer was over a panel scope showing channel rows
/// this frame or the last (so Cmd+C / Cmd+V there copy and paste channels).
pub(crate) fn pointer_over_channels(ctx: &egui::Context) -> bool {
    let now = ctx.cumulative_pass_nr();
    STATE.with(|s| s.borrow().over_channels_pass.is_some_and(|p| p + 1 >= now))
}

/// #133: the rows from the Shift-click anchor to `to`, in the order last
/// drawn (both ends included). `None` without an anchor, or when either
/// end isn't showing.
fn range_to(to: &str) -> Option<Vec<String>> {
    STATE.with(|s| {
        let s = s.borrow();
        let order = if s.last_order.is_empty() {
            &s.order
        } else {
            &s.last_order
        };
        range_in(order, s.anchor.as_deref()?, to)
    })
}

/// The rows of `order` from `from` to `to`, either way round.
fn range_in(order: &[String], from: &str, to: &str) -> Option<Vec<String>> {
    let a = order.iter().position(|r| r == from)?;
    let b = order.iter().position(|r| r == to)?;
    Some(order[a.min(b)..=a.max(b)].to_vec())
}

/// #133: notes a channel row `first` in this pass's row order, and that
/// the innermost scope shows channels.
fn note_channel_row(ui: &Ui, first: &str, selected: bool) {
    let pass = ui.ctx().cumulative_pass_nr();
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        if s.order_pass != pass {
            s.last_order = std::mem::take(&mut s.order);
            s.last_selected_rows = std::mem::take(&mut s.selected_rows);
            s.order_pass = pass;
        }
        s.order.push(first.to_owned());
        if selected {
            s.selected_rows.insert(first.to_owned());
        }
        if let Some(scope) = s.scopes.last_mut() {
            scope.channels = true;
        }
    });
}

/// #133: marks a selected channel row the way a selection reads: a solid
/// orange bar behind its status light (rows next to each other join into
/// one bar) and a tint behind its label. Drawn before the light.
fn paint_selected(ui: &Ui, label: Rect, circle: Pos2) {
    let bar = Rect::from_center_size(circle, vec2(CIRCLE + 6., ROW_HEIGHT + ROW_GAP));
    ui.painter()
        .rect_filled(bar, CornerRadius::ZERO, theme::orange());
    ui.painter().rect_filled(
        highlight_box(label),
        CornerRadius::same(2),
        theme::orange().gamma_multiply(0.25),
    );
}

/// How far a selected channel's highlight reaches past its label cell on
/// each side, points.
const HIGHLIGHT_SPILL: f32 = 2.;

/// The box a selected channel row's label highlight fills. The label
/// takes clicks over all of it, selected or not (Jason, 2026-12-17).
fn highlight_box(label: Rect) -> Rect {
    label.expand2(vec2(HIGHLIGHT_SPILL, 0.))
}

/// Tests find a channel row's whole label cell as "label box <channel>".
#[cfg_attr(not(test), allow(unused_variables))]
fn note_label_box(row: &AnimRow, cell: Rect) {
    #[cfg(test)]
    if let Some(first) = row.channels.first() {
        crate::ui_inventory::row_rect(&format!("label box {first}"), cell);
    }
}

/// The haul cell's width at a channel row's left edge (UIC-326), points:
/// the Haul mark's mouse and arrow (`channels_list_icons::haul_rects`).
const HAUL_CELL: f32 = 34.;
/// How much wider a channel row's label counts for the label column: the
/// cell, less the panel's left margin it sits in.
const HAUL_ROOM: f32 = HAUL_CELL - LEFT_MARGIN;

/// Whether the next row is a channel row with a haul cell.
fn next_row_hauls() -> bool {
    STATE.with(|s| s.borrow().anim.as_ref().is_some_and(|a| a.haul.is_some()))
}

/// Keeps the haul cell's room at the left of a channel row's label column
/// (UIC-326): a label that would run into it starts after it instead
/// (and is cut with "…" if it then doesn't fit, UIC-111).
fn haul_room(mut rects: RowRects) -> RowRects {
    let short = rects.row.left() + HAUL_CELL - rects.label.min.x;
    if !next_row_hauls() || short <= 0. {
        return rects;
    }
    if rects.label.height() < ROW_HEIGHT {
        // A label on its own line above its field (UIC-319) moves over.
        rects.label = rects.label.translate(vec2(short, 0.));
    } else {
        rects.label.min.x += short;
        rects.label.max.x = rects.label.max.x.max(rects.label.min.x);
    }
    rects
}

/// UIC-326: the haul cell of a channel row, at the row's left edge.
fn haul_controls(ui: &mut Ui, row_rect: Rect, row: &AnimRow) {
    let Some(haul) = &row.haul else {
        return;
    };
    // CC-30 (provisional, pending Jason's UIC-326 OK): only a selected
    // channel's row (or one with its own assignment) shows the haul
    // button; the column stays reserved so rows don't shift.
    if !row.selected && !haul.own {
        return;
    }
    let rect = Rect::from_min_size(row_rect.min, vec2(HAUL_CELL, ROW_HEIGHT));
    let id = ui.id().with(("row-haul", &row.channels));
    // Where tests find the cell.
    #[cfg(test)]
    ui.ctx()
        .data_mut(|d| d.insert_temp(Id::new(("row-haul", haul.channels.as_str())), rect));
    let ask =
        crate::anim::channels_list_haul::cell_with(ui, id, rect, haul.mark, haul.own, haul.any);
    for line in crate::anim::properties_haul::haul_lines(ask, haul) {
        request(line);
    }
}

/// CC-22 (Jason 2026-12-16): Ctrl-click toggles a channel on every system,
/// and so does Cmd-click on a Mac (egui's `command`), so a Mac user's Ctrl
/// habit from other apps also works.
fn toggles(m: &egui::Modifiers) -> bool {
    m.command || m.ctrl
}

/// TK-20/24, UIC-119: a keyable row's light, label and right-click menu.
fn anim_controls(ui: &mut Ui, label: &Response, circle: Pos2, row: &AnimRow) {
    if row.channels.is_empty() {
        return;
    }
    let list = row.channels.join(",");
    let first = &row.channels[0];
    note_channel_row(ui, first, row.selected);
    #[cfg(test)]
    crate::ui_inventory::row_rect(&format!("channel {first}"), label.rect);
    sweep_over(ui, label, circle, first);
    let light = ui.interact(
        Rect::from_center_size(circle, vec2(CIRCLE + 4., ROW_HEIGHT)),
        ui.id().with(("anim-light", circle.y as i32)),
        Sense::click(),
    );
    if light.clicked() {
        request(format!("operandi.key.toggle channels:{list}"));
    }
    let light = light.on_hover_text("Click to set a key here, or remove the key on this frame");
    if label.drag_started() {
        // #133: a drag over the labels selects the rows from here to the
        // one under the pointer, down or up; Cmd adds them to the
        // selection there was.
        let add = ui.input(|i| toggles(&i.modifiers));
        let current = if row.selected {
            // #54: a selected label carries the selection into the
            // Schematic, until the pointer reaches another row and makes
            // it a sweep.
            label.dnd_set_drag_payload(ChannelDrag {
                channels: row.channels.clone(),
                selected: row.selected,
            });
            None
        } else {
            request(format!(
                "operandi.channel.select channels:{first} add:{add}"
            ));
            Some(first.clone())
        };
        STATE.with(|s| {
            let mut s = s.borrow_mut();
            let before = if s.last_selected_rows.is_empty() {
                s.selected_rows.clone()
            } else {
                s.last_selected_rows.clone()
            };
            s.sweep = Some(Sweep {
                start: first.clone(),
                swept: current.iter().cloned().collect(),
                current,
                add,
                before,
            });
            s.anchor = Some(first.clone());
        });
    }
    if label.clicked() {
        // #133: Cmd/Ctrl-click toggles one row, Shift-click selects the
        // rows from the last one clicked (Cmd+Shift adds them).
        let (shift, command) = ui.input(|i| (i.modifiers.shift, toggles(&i.modifiers)));
        match range_to(first).filter(|_| shift) {
            Some(range) => request(format!(
                "operandi.channel.select channels:{} add:{command}",
                range.join(",")
            )),
            None => {
                let add = shift || command;
                request(format!("operandi.channel.select channel:{first} add:{add}"));
                STATE.with(|s| s.borrow_mut().anchor = Some(first.clone()));
            }
        }
    }
    for r in [&light, label] {
        r.context_menu(|ui| {
            for (text, line) in channel_menu(&list, row.selected) {
                if ui.button(text).clicked() {
                    // Key jumps follow this channel (UIC-119 selects it).
                    if text.ends_with("Key") && !text.contains("Add") && !text.contains("Remove") {
                        request(format!(
                            "operandi.channel.select channel:{}",
                            row.channels[0]
                        ));
                    }
                    request(line);
                    ui.close();
                }
            }
        });
    }
}

/// A channel row's right-click menu: label and line. #54, #670: when the
/// row is one of the selected channels, every channel command acts on the
/// whole selection (the commands' default), else on this row's channels.
fn channel_menu(list: &str, selected: bool) -> [(&'static str, String); 12] {
    let picked = if selected {
        String::new()
    } else {
        format!(" channels:{list}")
    };
    [
        ("Copy", format!("operandi.channel.copy{picked}")),
        ("Paste", format!("operandi.channel.paste{picked}")),
        ("Add Key", format!("operandi.key.set{picked}")),
        ("Remove Key", format!("operandi.key.remove{picked}")),
        ("Next Key", "operandi.time.go to:nextKey".into()),
        ("Previous Key", "operandi.time.go to:prevKey".into()),
        ("First Key", "operandi.time.go to:firstKey".into()),
        ("Last Key", "operandi.time.go to:lastKey".into()),
        (
            "Remove Animation",
            format!("operandi.key.removeAnimation{picked}"),
        ),
        ("Reset", format!("operandi.key.reset{picked}")),
        ("Bake", format!("operandi.key.bake{picked}")),
        // CP-20: into the channel panel's current set.
        (
            "Add to Channel Set",
            format!("operandi.channelSet.add{picked}"),
        ),
    ]
}

/// #133: while a label sweep is on and the pointer is level with this
/// row's label (left of the field column), selects the rows from where the
/// sweep began to this one and lets go of the rows it no longer spans;
/// ends the sweep when the button comes up.
fn sweep_over(ui: &Ui, label: &Response, circle: Pos2, first: &str) {
    let (down, at) = ui.input(|i| (i.pointer.primary_down(), i.pointer.interact_pos()));
    let rows = label.rect.y_range().expand(ROW_GAP / 2.);
    let level = at.is_some_and(|p| rows.contains(p.y) && p.x <= circle.x + CIRCLE);
    let lines = STATE.with(|s| {
        let mut s = s.borrow_mut();
        if !down {
            s.sweep = None;
            return Vec::new();
        }
        let order = if s.last_order.is_empty() {
            s.order.clone()
        } else {
            s.last_order.clone()
        };
        let Some(sweep) = s.sweep.as_mut() else {
            return Vec::new();
        };
        if !level || sweep.current.as_deref() == Some(first) {
            return Vec::new();
        }
        if sweep.current.is_none() && sweep.start == first {
            // Still on the selected label the drag began on.
            return Vec::new();
        }
        let Some(range) = range_in(&order, &sweep.start, first) else {
            return Vec::new();
        };
        let lines = sweep_lines(sweep, range);
        sweep.current = Some(first.to_owned());
        lines
    });
    if !lines.is_empty() {
        // A sweep, not a drag into the Schematic.
        egui::DragAndDrop::clear_payload(ui.ctx());
    }
    for line in lines {
        request(line);
    }
}

/// #133: the selection commands that take a sweep to `range` from what it
/// selected so far, and notes the rows it now has.
fn sweep_lines(sweep: &mut Sweep, range: Vec<String>) -> Vec<String> {
    let range: BTreeSet<String> = range.into_iter().collect();
    let mut lines = Vec::new();
    if sweep.add {
        let new: Vec<&str> = range.difference(&sweep.swept).map(|r| r.as_str()).collect();
        if !new.is_empty() {
            lines.push(format!(
                "operandi.channel.select channels:{} add:true",
                new.join(",")
            ));
        }
        // Rows left behind go back off, unless they were selected before.
        for row in sweep.swept.difference(&range) {
            if !sweep.before.contains(row) {
                lines.push(format!("operandi.channel.select channel:{row} add:true"));
            }
        }
    } else if range != sweep.swept {
        let list: Vec<&str> = range.iter().map(|r| r.as_str()).collect();
        lines.push(format!(
            "operandi.channel.select channels:{} add:false",
            list.join(",")
        ));
    }
    sweep.swept = range;
    lines
}

// The UI runs on one thread per app (and one per test), so the row state
// lives with the thread rather than being threaded through every panel.
thread_local! {
    static STATE: RefCell<State> = RefCell::new(State::default());
}

/// The form memory's entry for section folds.
pub(crate) const FOLDS: &str = "Panel Sections";

/// The scope used when a row is drawn outside any `scope`.
const LOOSE: &str = "form-rows-loose";

/// Runs `add` as one tab of a panel named `id`: its rows share one label
/// column (UIC-111) and are spaced `ROW_GAP` apart (UIC-120).
pub(crate) fn scope<R>(ui: &mut Ui, id: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    let key = Id::new(("form-rows", id));
    let last: f32 = ui.data(|d| d.get_temp(key)).unwrap_or(0.);
    // A "(mixed)" flag never crosses into another panel.
    take_mixed();
    #[cfg(test)]
    crate::ui_inventory::push_scope(id);
    STATE.with(|s| {
        s.borrow_mut().scopes.push(Scope {
            id: key,
            last,
            measured: 0.,
            channels: false,
        })
    });
    let shown = ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = ROW_GAP;
        add(ui)
    });
    let r = shown.inner;
    take_mixed();
    #[cfg(test)]
    crate::ui_inventory::pop_scope();
    let hovered = ui
        .ctx()
        .pointer_hover_pos()
        .is_some_and(|p| shown.response.rect.contains(p));
    let pass = ui.ctx().cumulative_pass_nr();
    let measured = STATE.with(|s| {
        let mut s = s.borrow_mut();
        let scope = s.scopes.pop();
        if hovered && scope.as_ref().is_some_and(|f| f.channels) {
            s.over_channels_pass = Some(pass);
            // A nested scope's channels count for the one around it.
            if let Some(outer) = s.scopes.last_mut() {
                outer.channels = true;
            }
        }
        scope.map_or(0., |f| f.measured)
    });
    if (measured - last).abs() > 0.5 {
        ui.data_mut(|d| d.insert_temp(key, measured));
        ui.ctx().request_repaint();
    }
    r
}

/// Runs `add` with rows that are settings, not channels: no status light
/// on any row, while fields still start at the shared field column
/// (UIC-112). Preferences and popovers of settings use it.
pub(crate) fn plain<R>(add: impl FnOnce() -> R) -> R {
    STATE.with(|s| s.borrow_mut().plain += 1);
    let r = add();
    STATE.with(|s| s.borrow_mut().plain -= 1);
    r
}

/// Gives the next row a status light (UIC-110/112): "Constant" when
/// `non_default`, else "None" (a plain ring).
pub(crate) fn status(non_default: bool) {
    set_status(ChannelStatus::from_non_default(non_default));
}

/// Gives the next row the status light `status` (UIC-112).
pub(crate) fn set_status(status: ChannelStatus) {
    STATE.with(|s| s.borrow_mut().status = Some(status));
}

/// Takes the next row's status light. A "(mixed)" row's values differ, so
/// at least one is non-default: it shows "Constant" (a true "Mixed" light
/// comes with animation and links).
fn take_status() -> Option<ChannelStatus> {
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        if s.plain > 0 {
            s.status = None;
            return None;
        }
        let mixed = crate::value_display::is_mixed();
        s.status.take().map(|status| {
            if mixed && status == ChannelStatus::None {
                ChannelStatus::Constant
            } else {
                status
            }
        })
    })
}

/// Mark these row labels as an instance's overrides until
/// `clear_overridden` (shader layer menu §3).
pub(crate) fn mark_overridden(labels: impl IntoIterator<Item = String>) {
    STATE.with(|s| s.borrow_mut().overridden = labels.into_iter().collect());
}
pub(crate) fn clear_overridden() {
    STATE.with(|s| s.borrow_mut().overridden.clear());
}
/// Whether `label` is marked as overridden.
pub(crate) fn is_overridden(label: &str) -> bool {
    STATE.with(|s| s.borrow().overridden.contains(label))
}
/// The label whose Revert to Source was picked, once.
pub(crate) fn take_revert() -> Option<String> {
    STATE.with(|s| s.borrow_mut().revert.take())
}
/// An overridden row's right-click menu.
fn revert_menu(response: &Response, label: &str) {
    if !is_overridden(label) {
        return;
    }
    response.context_menu(|ui| {
        if ui
            .button("Revert to Source")
            .on_hover_text("Follow the source layer's value again")
            .clicked()
        {
            STATE.with(|s| s.borrow_mut().revert = Some(label.to_owned()));
            ui.close();
        }
    });
}
const OVERRIDDEN_TIP: &str = "Overridden on this instance · right-click: Revert to Source";

// The "(mixed)" flag (UIC-118) lives with the value fields that read it.
pub(crate) use crate::value_display::{MIXED, mixed, take_mixed};

/// The label column for a row whose label is `width` wide, recording it
/// for the scope's next frame. A label wider than `cap` goes above its
/// field (UIC-319), so it neither widens the column nor is recorded.
fn label_column(width: f32, available: f32, cap: f32) -> (f32, Id) {
    let width = if width > cap { 0. } else { width };
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        if s.scopes.is_empty() {
            // A row outside any scope can't know its neighbours' labels, so
            // it uses a fixed share of the width; rows side by side still
            // line up. Panels wrap their tabs in `scope` instead.
            return ((available * 0.4).clamp(78., 150.), Id::new(LOOSE));
        }
        let top = s.scopes.last_mut().unwrap();
        top.measured = top.measured.max(width);
        (top.last.max(width), top.id)
    })
}

/// Where a row's parts go.
#[derive(Clone, Copy, Debug)]
pub(crate) struct RowRects {
    pub(crate) row: Rect,
    pub(crate) label: Rect,
    pub(crate) circle: Pos2,
    pub(crate) field: Rect,
}

/// Allocates one row in `ui` for a label `label_width` wide.
/// The row is `take_extra()` taller (min/max labels under its field); the
/// label, light and field keep the top `ROW_HEIGHT`. A label the column
/// would cut off goes on its own line above the field, which then spans
/// the row (UIC-319); the label rect is then exactly the label's width,
/// so the right-aligned label reads left-aligned. `status` makes room for
/// the light before such a label.
fn allocate(ui: &mut Ui, label_width: f32, status: bool) -> (RowRects, Id) {
    let width = ui.available_width().max(0.);
    let (longest, scope) = label_column(label_width, width, layout::label_cap(width));
    let cols = layout::panel_layout(width, longest, false, 0.);
    if cols.label_above(label_width) {
        let s = layout::stacked_row(&cols, label_width, status);
        let height = s.height + take_extra();
        let (row, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
        let x = row.left();
        let rects = RowRects {
            row,
            label: Rect::from_min_size(
                pos2(x + s.label_x, row.top()),
                vec2(s.label_width, LABEL_LINE),
            ),
            circle: pos2(x + s.circle_x, row.top() + LABEL_LINE / 2.),
            field: Rect::from_min_size(
                pos2(x + s.field_x, row.top() + s.field_top),
                vec2(s.field_width, ROW_HEIGHT),
            ),
        };
        return (rects, scope);
    }
    let height = ROW_HEIGHT + take_extra();
    let (row, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    let x = row.left();
    let rects = RowRects {
        row,
        label: Rect::from_min_size(
            pos2(x + cols.label_x, row.top()),
            vec2(cols.label_width, ROW_HEIGHT),
        ),
        circle: pos2(x + cols.circle_x, row.top() + ROW_HEIGHT / 2.),
        field: Rect::from_min_size(
            pos2(x + cols.field_x, row.top()),
            vec2(cols.field_width, ROW_HEIGHT),
        ),
    };
    (rects, scope)
}

/// #611: the first row of a vector ("Rotation (degrees) X", UIC-114) as
/// its name and axis letter, when the whole label is too wide for the
/// label column.
fn vector_head(label: &str) -> Option<(&str, &str)> {
    let name = label.strip_suffix(" X")?;
    (!name.trim().is_empty()).then_some((name, "X"))
}

/// Allocates the first row of a vector whose full label (`full` wide)
/// would go above its field (UIC-319): only the name (`name` wide) goes on
/// the line above, and the axis letter stays in the label column beside
/// the field, so every component keeps its letter (UIC-114) and the three
/// fields line up. The status light keeps its place beside the field.
/// `None` when the full label fits the column.
fn allocate_vector_head(ui: &mut Ui, full: f32, name: f32, axis: f32) -> Option<(RowRects, Rect)> {
    let width = ui.available_width().max(0.);
    let cap = layout::label_cap(width);
    if full <= cap {
        return None;
    }
    let (longest, _) = label_column(axis, width, cap);
    let cols = layout::panel_layout(width, longest, false, 0.);
    let height = LABEL_LINE + ROW_HEIGHT + take_extra();
    let (row, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    let x = row.left();
    let right = (cols.content_width - RIGHT_MARGIN).max(cols.label_x);
    // Drawn right-aligned in a rect its own width, so it reads left-aligned.
    let name_rect = Rect::from_min_size(
        pos2(x + cols.label_x, row.top()),
        vec2(name.min(right - cols.label_x), LABEL_LINE),
    );
    let top = row.top() + LABEL_LINE;
    let rects = RowRects {
        row,
        label: Rect::from_min_size(
            pos2(x + cols.label_x, top),
            vec2(cols.label_width, ROW_HEIGHT),
        ),
        circle: pos2(x + cols.circle_x, top + ROW_HEIGHT / 2.),
        field: Rect::from_min_size(
            pos2(x + cols.field_x, top),
            vec2(cols.field_width, ROW_HEIGHT),
        ),
    };
    Some((rects, name_rect))
}

/// Paints the status light, if the row is a channel (UIC-110/112).
fn paint_status(ui: &Ui, at: Pos2, status: Option<ChannelStatus>) {
    if let Some(status) = status {
        super::status::paint(ui.painter(), at, status, ui.is_enabled());
    }
}

/// Lays out a row's label, circle and field rect. `label` is `None` for
/// rows with no left label (checkboxes, buttons; UIC-115/116).
pub(crate) fn frame(ui: &mut Ui, label: Option<&str>, tooltip: &str) -> (RowRects, Response) {
    let status = take_status();
    let width = label.map_or(0., |l| widgets::text_width(ui, l).ceil());
    // #611: a vector's first row keeps its axis letter beside its field.
    let head = label
        .filter(|l| !is_overridden(l))
        .and_then(vector_head)
        .and_then(|(name, axis)| {
            let name_width = widgets::text_width(ui, name).ceil();
            let axis_width = widgets::text_width(ui, axis).ceil();
            allocate_vector_head(ui, width, name_width, axis_width)
                .map(|(rects, name_rect)| (rects, name_rect, name, axis))
        });
    let (rects, label) = match head {
        Some((rects, name_rect, name, axis)) => {
            widgets::label(ui, name_rect, name, tooltip);
            (rects, Some(axis))
        }
        None => {
            // UIC-326: a channel row's label column also holds its haul
            // cell, so the column grows by the cell for the whole panel.
            let room = if next_row_hauls() { HAUL_ROOM } else { 0. };
            (
                haul_room(allocate(ui, width + room, status.is_some()).0),
                label,
            )
        }
    };
    let anim = take_anim();
    // UIC-119: a channel row's whole label box selects it, not just the text.
    let area = anim.as_ref().map(|_| highlight_box(rects.label));
    let response = match label {
        Some(text) if is_overridden(text) => {
            let tip = if tooltip.is_empty() {
                OVERRIDDEN_TIP.to_owned()
            } else {
                format!("{tooltip}\n{OVERRIDDEN_TIP}")
            };
            let r = widgets::label_over(ui, rects.label, text, &tip, area);
            revert_menu(&r, text);
            r
        }
        Some(text) => widgets::label_over(ui, rects.label, text, tooltip, area),
        None => ui.interact(
            rects.label,
            ui.id().with(("no-label", rects.row.top() as i32)),
            Sense::hover(),
        ),
    };
    if anim.as_ref().is_some_and(|r| r.selected) {
        paint_selected(ui, rects.label, rects.circle);
    }
    paint_status(ui, rects.circle, status);
    if let Some(row) = anim {
        // Click selects (UIC-119); a drag carries the channels (#54) or
        // sweeps a selection (#133).
        let response = response.interact(Sense::click_and_drag());
        note_label_box(&row, rects.label);
        anim_controls(ui, &response, rects.circle, &row);
        haul_controls(ui, rects.row, &row);
        return (rects, response);
    }
    if let Some(status) = status {
        reset_menu(ui, rects, status);
    }
    (rects, response)
}

/// CH-Q1: right-click a channel row's label or status light for Reset to
/// Default (enabled once the value differs). The row reads the choice with
/// `take_reset`; the `*_d` rows do so themselves.
fn reset_menu(ui: &mut Ui, rects: RowRects, status: ChannelStatus) {
    let area = rects.label.union(Rect::from_center_size(
        rects.circle,
        vec2(CIRCLE + 4., ROW_HEIGHT),
    ));
    let hit = ui.interact(
        area,
        ui.id().with(("channel-reset", rects.row.top() as i32)),
        Sense::click(),
    );
    hit.context_menu(|ui| {
        if ui
            .gated(
                crate::unavailable::unless(
                    status != ChannelStatus::None,
                    "Already the default value",
                ),
                egui::Button::new("Reset to Default"),
            )
            .clicked()
        {
            STATE.with(|s| s.borrow_mut().reset = true);
            ui.close();
        }
    });
}

/// Makes the next row `extra` taller (min/max labels under its field).
fn set_extra(extra: f32) {
    STATE.with(|s| s.borrow_mut().extra = extra);
}

fn take_extra() -> f32 {
    STATE.with(|s| std::mem::take(&mut s.borrow_mut().extra))
}

/// Whether the row just drawn had Reset to Default chosen (taken).
pub(crate) fn take_reset() -> bool {
    STATE.with(|s| std::mem::take(&mut s.borrow_mut().reset))
}

/// A row whose field the caller draws: `add` gets a child `Ui` exactly the
/// field column's rect (UIC-113), laid out right to left so a number or
/// dropdown fills it. The response is the label's.
pub(crate) fn row<R>(ui: &mut Ui, label: &str, add: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
    #[cfg(test)]
    crate::ui_inventory::row(label);
    let (rects, response) = frame(ui, Some(label), "");
    #[cfg(test)]
    crate::ui_inventory::row_rect(label, rects.field);
    let (inner, bottom) = in_field(ui, rects.field, add);
    // A value box with min/max labels draws them under the field
    // (range_labels::reserve); the row grows to hold them.
    let below = bottom - rects.row.bottom();
    if below > 0.5 {
        ui.add_space(below);
    }
    InnerResponse::new(inner, response)
}

/// Just the label cell and status circle, for a row the caller lays out
/// itself inside `ui.horizontal`: allocates up to the field column's left
/// edge so whatever follows starts in the field column (UIC-111/112).
pub(crate) fn label_cell(ui: &mut Ui, label: &str) -> Response {
    let status = take_status();
    let width = widgets::text_width(ui, label).ceil();
    // A caller-laid row can't stack its label (UIC-319), so a long one
    // widens the column to the UIC-111 cap and is cut there.
    let (longest, _) = label_column(
        if label.is_empty() { 0. } else { width },
        ui.available_width(),
        f32::INFINITY,
    );
    let cols = layout::panel_layout(ui.available_width().max(0.), longest, false, 0.);
    let (cell, _) = ui.allocate_exact_size(
        vec2(cols.field_x - ui.spacing().item_spacing.x, ROW_HEIGHT),
        Sense::hover(),
    );
    let label_rect = Rect::from_min_size(
        pos2(cell.left() + cols.label_x, cell.top()),
        vec2(cols.label_width, ROW_HEIGHT),
    );
    let circle = pos2(cell.left() + cols.circle_x, cell.center().y);
    let anim = take_anim();
    if anim.as_ref().is_some_and(|r| r.selected) {
        paint_selected(ui, label_rect, circle);
    }
    paint_status(ui, circle, status);
    // UIC-119: a channel row's whole label box selects it, not just the
    // text, so the one-letter "Y" and "Z" rows are easy to hit.
    let area = anim.as_ref().map(|_| highlight_box(label_rect));
    let response = widgets::label_over(ui, label_rect, label, "", area);
    if let Some(row) = anim {
        // #133: a drag over the labels selects rows (Item Transform's
        // rows are drawn this way).
        let response = response.interact(Sense::click_and_drag());
        note_label_box(&row, label_rect);
        anim_controls(ui, &response, circle, &row);
        return response;
    }
    response
}

/// The width left for a field after `label_cell`, keeping the right
/// margin (UIC-120).
pub(crate) fn rest_width(ui: &Ui) -> f32 {
    (ui.available_width() - RIGHT_MARGIN).max(0.)
}

/// Runs `add` in a child `Ui` filling `field`.
/// Also gives the bottom of what `add` drew.
fn in_field<R>(ui: &mut Ui, field: Rect, add: impl FnOnce(&mut Ui) -> R) -> (R, f32) {
    let mut child = ui.new_child(
        UiBuilder::new()
            .max_rect(field)
            .layout(Layout::left_to_right(Align::Center)),
    );
    child.spacing_mut().interact_size = vec2(field.width(), ROW_HEIGHT);
    child.spacing_mut().combo_width = field.width();
    child.spacing_mut().item_spacing.x = 2.;
    let r = add(&mut child);
    (r, child.min_rect().bottom())
}

/// Draws `row`'s field in `rect` with the shared form fields. Returns the
/// field's response, marked changed when the value changed.
pub(crate) fn field(
    ui: &mut Ui,
    rect: Rect,
    row: &Row,
    value: &mut Value,
    mixed: bool,
) -> Response {
    #[cfg(test)]
    {
        crate::ui_inventory::row(&row.label);
        crate::ui_inventory::row_rect(&row.label, rect);
        // Rows with a repeated label ("Y") are found by their key too.
        if row.key != row.label {
            crate::ui_inventory::row_rect(&row.key, rect);
        }
    }
    let scope = STATE.with(|s| s.borrow().scopes.last().map_or(Id::new(LOOSE), |f| f.id));
    let id = ui.id().with(("form-row", &row.key));
    let key = scope.with("fields");
    let mut fields: Fields = ui.data_mut(|d| d.get_temp(key)).unwrap_or_default();
    let out = widgets::field(ui, rect, id, row, value, &mut fields, mixed);
    ui.data_mut(|d| d.insert_temp(key, fields));
    let tip = crate::ui_text::with_cut_text(&out.response, &row.tooltip);
    let response = widgets::hover(out.response, &tip);
    if out.changed {
        let mut r = response;
        r.mark_changed();
        r
    } else {
        response
    }
}

/// A checkbox row: no left label, the box at the field column's start and
/// its text to the right (UIC-115). Clicking either toggles it.
pub(crate) fn check(ui: &mut Ui, label: &str, value: &mut bool) -> Response {
    let (rects, _) = frame(ui, None, "");
    let row = Row::check(label, label, false);
    let mut v = Value::Bool(*value);
    let mixed = take_mixed();
    let mut response = field(ui, rects.field, &row, &mut v, mixed);
    if let Value::Bool(on) = v {
        *value = on;
    }
    if is_overridden(label) {
        response = widgets::hover(response, OVERRIDDEN_TIP);
        revert_menu(&response, label);
    }
    response
}

/// A full-width button with no left label (UIC-116). A trailing "▾" in
/// `label` marks a pop-up button.
pub(crate) fn button(ui: &mut Ui, label: &str) -> Response {
    let (rects, _) = frame(ui, None, "");
    let row = Row::button(label, label);
    let mut v = Value::None;
    field(ui, rects.field, &row, &mut v, false)
}

/// A full-width toggle button (UIC-116) that stays lit in the accent
/// colour while `on` (UIC-23). The caller flips the state on a click.
pub(crate) fn toggle_button(ui: &mut Ui, label: &str, on: bool) -> Response {
    let (rects, _) = frame(ui, None, "");
    let response = ui.interact(
        rects.field,
        ui.id().with(("toggle-button", label)),
        Sense::click(),
    );
    widgets::paint_button_lit(ui, rects.field, &response, label, None, false, on);
    response
}

/// A pop-up button (UIC-116, UIC-25): no left label, `shown` across the
/// field column with ▾ at its right end; `contents` draws its list. The
/// inner value is `contents`' result, or `R::default()` while closed.
pub(crate) fn popup_button<R: Default>(
    ui: &mut Ui,
    id: &str,
    shown: &str,
    contents: impl FnOnce(&mut Ui) -> R,
) -> InnerResponse<R> {
    #[cfg(test)]
    crate::ui_inventory::row(shown);
    let (rects, _) = frame(ui, None, "");
    let (inner, _) = in_field(ui, rects.field, |ui| {
        let combo = eframe::egui::ComboBox::from_id_salt(id)
            .width(ui.available_width().max(40.))
            .height(320.)
            .truncate()
            .selected_text(shown)
            .show_ui(ui, contents);
        InnerResponse::new(combo.inner.unwrap_or_default(), combo.response)
    });
    inner
}

/// Joined segments filling the field column (UIC-89; tool properties
/// only, panels use dropdowns, UIC-113). Returns true when it changed.
pub(crate) fn segments(ui: &mut Ui, label: &str, index: &mut usize, options: &[&str]) -> bool {
    let (rects, _) = frame(ui, Some(label), "");
    let row = Row::segments(label, label, options, 0);
    let mut v = Value::Choice(*index);
    field(ui, rects.field, &row, &mut v, false);
    match v {
        Value::Choice(i) if i != *index => {
            *index = i;
            true
        }
        _ => false,
    }
}

/// A read-only value: plain text in the field column (UIC-113).
pub(crate) fn value(ui: &mut Ui, label: &str, text: &str) -> Response {
    let (rects, response) = frame(ui, Some(label), "");
    let colour = if ui.is_enabled() {
        theme::text()
    } else {
        theme::disabled_text()
    };
    let (galley, cut) = widgets::fitted(ui, text, rects.field.width(), colour);
    let at = pos2(
        rects.field.left(),
        rects.field.center().y - galley.size().y / 2.,
    );
    ui.painter().galley(at, galley, colour);
    let field = ui.interact(rects.field, ui.id().with(("value", label)), Sense::hover());
    let field = if cut {
        field.on_hover_text(text)
    } else {
        field
    };
    response | field
}

/// A read-only value row that is also a list row: a click selects it
/// (the caller reads the modifiers, UIC-30..32). Selected, it draws a
/// darker band with its text in the accent colour (UIC-33), the primary a
/// shade darker still (UIC-34).
pub(crate) fn selectable_value(
    ui: &mut Ui,
    label: &str,
    text: &str,
    selected: bool,
    primary: bool,
    tooltip: &str,
) -> Response {
    // The band goes under the row, which isn't laid out yet.
    let band = ui.painter().add(egui::Shape::Noop);
    let (rects, label_response) = frame(ui, Some(label), tooltip);
    if selected {
        let fill = if primary {
            theme::workspace::primary()
        } else {
            theme::workspace::selected()
        };
        ui.painter()
            .set(band, egui::Shape::rect_filled(rects.row, 0., fill));
    }
    let colour = if !ui.is_enabled() {
        theme::disabled_text()
    } else if selected {
        theme::workspace::selected_text()
    } else {
        theme::text()
    };
    let (galley, _) = widgets::fitted(ui, text, rects.field.width(), colour);
    let at = pos2(
        rects.field.left(),
        rects.field.center().y - galley.size().y / 2.,
    );
    ui.painter().galley(at, galley, colour);
    let row = ui
        .interact(
            rects.row,
            ui.id().with(("selectable-value", label, text)),
            Sense::click(),
        )
        .on_hover_text(tooltip);
    row | label_response
}

/// A checkbox row with its status circle against `default` (UIC-110,
/// UIC-115) and tooltip (UIC-119).
pub(crate) fn check_d(
    ui: &mut Ui,
    label: &str,
    value: &mut bool,
    default: bool,
    tip: &str,
) -> Response {
    status(*value != default);
    let (rects, _) = frame(ui, None, "");
    let row = Row::check(label, label, false).tip(tip);
    let mut v = Value::Bool(*value);
    let mut response = field(ui, rects.field, &row, &mut v, false);
    if let Value::Bool(on) = v {
        *value = on;
    }
    if take_reset() {
        *value = default;
        response.mark_changed();
    }
    response
}

/// A number row with its unit, mini-slider arrows (UIC-53), status circle
/// against `default` and tooltip. Whole-number types step whole numbers.
pub(crate) fn number_d<T: egui::emath::Numeric>(
    ui: &mut Ui,
    label: &str,
    value: &mut T,
    default: T,
    unit: Unit,
    range: std::ops::RangeInclusive<T>,
    tip: &str,
) -> Response {
    number_keyed_d(ui, label, label, value, default, unit, range, tip)
}

/// `number_d` with its own `key`, for rows whose short label repeats in
/// one form ("Y" under both "Position X" and "Normal X"): the key keeps
/// their typed text and focus apart (GitHub #21).
#[allow(clippy::too_many_arguments)]
pub(crate) fn number_keyed_d<T: egui::emath::Numeric>(
    ui: &mut Ui,
    key: &str,
    label: &str,
    value: &mut T,
    default: T,
    unit: Unit,
    range: std::ops::RangeInclusive<T>,
    tip: &str,
) -> Response {
    status(value.to_f64() != default.to_f64());
    set_extra(super::range_labels::extra(
        range.start().to_f64(),
        range.end().to_f64(),
    ));
    let (rects, label_response) = frame(ui, Some(label), tip);
    let unit = if T::INTEGRAL && unit == Unit::Scalar {
        Unit::Count
    } else {
        unit
    };
    let row = Row::number(key, label, unit, default.to_f64())
        .range(range.start().to_f64(), range.end().to_f64())
        .tip(tip);
    let mut v = Value::Number(value.to_f64());
    let mut response = field(ui, rects.field, &row, &mut v, false);
    // The field's text box is placed with `ui.put`, which leaves the
    // cursor under the field; step back below the whole (taller) row.
    let short = rects.row.bottom() + ui.spacing().item_spacing.y - ui.cursor().top();
    if short > 0.5 {
        ui.add_space(short);
    }
    if let Value::Number(n) = v {
        let n = if T::INTEGRAL { n.round() } else { n };
        if n != value.to_f64() {
            *value = T::from_f64(n);
        }
    }
    if take_reset() {
        *value = default;
        response.mark_changed();
    }
    let _ = label_response;
    response
}

/// A dropdown row (UIC-113) with its status circle against `default` and
/// tooltip.
pub(crate) fn choice_d<T: PartialEq + Clone>(
    ui: &mut Ui,
    label: &str,
    value: &mut T,
    default: &T,
    options: &[(T, &str)],
    tip: &str,
) -> Response {
    status(value != default);
    let (rects, _) = frame(ui, Some(label), tip);
    let names: Vec<&str> = options.iter().map(|(_, n)| *n).collect();
    let index = options.iter().position(|(o, _)| o == value).unwrap_or(0);
    let row = Row::choice(label, label, &names, 0).tip(tip);
    let mut v = Value::Choice(index);
    let mut response = field(ui, rects.field, &row, &mut v, false);
    if let Value::Choice(i) = v
        && i != index
        && let Some((o, _)) = options.get(i)
    {
        *value = o.clone();
    }
    if take_reset() {
        *value = default.clone();
        response.mark_changed();
    }
    response
}

/// A plain text row (UIC-113) with its status circle against `default`.
pub(crate) fn text_d(
    ui: &mut Ui,
    label: &str,
    value: &mut String,
    default: &str,
    tip: &str,
) -> Response {
    status(value != default);
    let (rects, _) = frame(ui, Some(label), tip);
    let row = Row::text(label, label, default).tip(tip);
    let mut v = Value::Text(value.clone());
    let mut response = field(ui, rects.field, &row, &mut v, false);
    if let Value::Text(t) = v
        && t != *value
    {
        *value = t;
    }
    if take_reset() {
        *value = default.to_owned();
        response.mark_changed();
    }
    response
}

/// A note under a page's rows: weak, wrapped text across the panel (not a
/// row; used for what a page leaves out and why).
pub(crate) fn note(ui: &mut Ui, text: &str) {
    ui.add_space(ROW_GAP);
    let text = crate::ui_text::without_spec_codes(text);
    ui.add(egui::Label::new(egui::RichText::new(text).weak()).wrap());
}

/// Is the section `name` folded? `folded_by_default` sections (rarely used
/// ones, like Notes) start folded (UIC-106).
pub(crate) fn is_folded(name: &str, folded_by_default: bool) -> bool {
    STATE.with(|s| s.borrow().flipped.contains(name)) != folded_by_default
}

fn flip(name: &str) {
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        if !s.flipped.remove(name) {
            s.flipped.insert(name.to_owned());
        }
        s.dirty = true;
    });
}

/// A section: a darker bar with a fold triangle, the whole bar clickable
/// (UIC-105/106), then `add`'s rows while open. Fold state is kept per
/// section name across restarts (UIC-107). No gap or box around it.
pub(crate) fn section<R>(
    ui: &mut Ui,
    name: &str,
    folded_by_default: bool,
    add: impl FnOnce(&mut Ui) -> R,
) -> Option<R> {
    let folded = is_folded(name, folded_by_default);
    let width = ui.available_width();
    if section_bar(ui, width, name, !folded).clicked() {
        flip(name);
    }
    (!folded).then(|| add(ui))
}

/// A section's bar with its fold triangle (UIC-105/106, UIC-120: 18 high).
/// Returns true when clicked.
pub(crate) fn section_bar(ui: &mut Ui, width: f32, name: &str, open: bool) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(width, SECTION_HEIGHT), Sense::click());
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::ZERO, theme::pressed());
    let c = pos2(rect.left() + LEFT_MARGIN + 4., rect.center().y);
    let color = theme::weak_text();
    let points = if open {
        vec![
            pos2(c.x - 4., c.y - 2.),
            pos2(c.x + 4., c.y - 2.),
            pos2(c.x, c.y + 3.),
        ]
    } else {
        vec![
            pos2(c.x - 2., c.y - 4.),
            pos2(c.x + 3., c.y),
            pos2(c.x - 2., c.y + 4.),
        ]
    };
    painter.add(Shape::convex_polygon(points, color, Stroke::NONE));
    painter.text(
        pos2(c.x + 9., rect.center().y),
        Align2::LEFT_CENTER,
        name,
        TextStyle::Body.resolve(ui.style()),
        theme::text(),
    );
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::CollapsingHeader, true, open, name)
    });
    response
}

/// The sections whose fold differs from their default, for saving.
pub(crate) fn folds() -> BTreeSet<String> {
    STATE.with(|s| s.borrow().flipped.clone())
}

/// Restores saved folds (at startup).
pub(crate) fn set_folds(flipped: BTreeSet<String>) {
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        s.flipped = flipped;
        s.dirty = false;
    });
}

/// True once after a fold changed: the app saves the folds then.
pub(crate) fn take_folds_dirty() -> bool {
    STATE.with(|s| std::mem::take(&mut s.borrow_mut().dirty))
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{Context, RawInput};

    /// #670: on a selected row the channel commands take the selection,
    /// on any other row only that row's channels.
    #[test]
    fn the_channel_menu_acts_on_the_selection_from_a_selected_row() {
        let line = |selected, text| {
            channel_menu("1:pos.X", selected)
                .into_iter()
                .find(|(t, _)| *t == text)
                .unwrap()
                .1
        };
        for text in ["Remove Animation", "Reset", "Bake", "Add Key", "Remove Key"] {
            assert!(!line(true, text).contains("channels:"), "{text}");
            assert!(line(false, text).ends_with(" channels:1:pos.X"), "{text}");
        }
    }

    /// #133: a Shift-click range runs from the anchor either way round.
    #[test]
    fn a_shift_click_range_runs_between_anchor_and_row() {
        let order: Vec<String> = ["1:pos.X", "1:pos.Y", "1:pos.Z", "1:rot.X"]
            .map(String::from)
            .to_vec();
        assert_eq!(
            range_in(&order, "1:pos.X", "1:pos.Z").unwrap(),
            ["1:pos.X", "1:pos.Y", "1:pos.Z"]
        );
        assert_eq!(
            range_in(&order, "1:rot.X", "1:pos.Y").unwrap(),
            ["1:pos.Y", "1:pos.Z", "1:rot.X"]
        );
        assert!(range_in(&order, "1:pos.X", "2:pos.X").is_none());
    }

    /// CH-Q1: right-click a changed number row's label, choose Reset to
    /// Default: the value goes back and the row reports one change.
    #[test]
    fn right_click_resets_a_changed_row_to_its_default() {
        use eframe::egui::{Event, Modifiers, PointerButton};
        let ctx = Context::default();
        ctx.enable_accesskit();
        let mut value = 5.0_f64;
        let mut changes = 0;
        let step = |events: Vec<Event>, value: &mut f64, changes: &mut i32| {
            let out = ctx.run(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(300., 400.))),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        scope(ui, "reset", |ui| {
                            let r = number_d(ui, "Size", value, 1.0, Unit::Scalar, 0.0..=10.0, "");
                            if r.changed() {
                                *changes += 1;
                            }
                        });
                    });
                },
            );
            out.platform_output
                .accesskit_update
                .expect("AccessKit on")
                .nodes
                .into_iter()
                .map(|(_, n)| n)
                .collect::<Vec<_>>()
        };
        let click = |at: Pos2, button: PointerButton| {
            [true, false].map(|pressed| Event::PointerButton {
                pos: at,
                button,
                pressed,
                modifiers: Modifiers::NONE,
            })
        };
        step(vec![], &mut value, &mut changes);
        let nodes = step(vec![], &mut value, &mut changes);
        let named = |n: &egui::accesskit::Node, text: &str| n.label().or(n.value()) == Some(text);
        let label = nodes
            .iter()
            .find(|n| named(n, "Size"))
            .and_then(|n| n.bounds())
            .expect("label");
        let at = pos2(
            ((label.x0 + label.x1) / 2.) as f32,
            ((label.y0 + label.y1) / 2.) as f32,
        );
        let mut events = vec![Event::PointerMoved(at)];
        events.extend(click(at, PointerButton::Secondary));
        step(events, &mut value, &mut changes);
        let nodes = step(vec![], &mut value, &mut changes);
        let reset = nodes
            .iter()
            .find(|n| named(n, "Reset to Default"))
            .and_then(|n| n.bounds())
            .expect("the row's menu offers Reset to Default");
        let at = pos2(
            ((reset.x0 + reset.x1) / 2.) as f32,
            ((reset.y0 + reset.y1) / 2.) as f32,
        );
        let mut events = vec![Event::PointerMoved(at)];
        events.extend(click(at, PointerButton::Primary));
        step(events, &mut value, &mut changes);
        assert_eq!(value, 1.0);
        assert_eq!(changes, 1, "one change, so one undo step for the caller");
        assert!(!take_reset(), "the choice is used once");
    }

    #[test]
    fn every_default_row_helper_takes_a_reset() {
        let ctx = Context::default();
        let (mut n, mut b, mut c, mut t) = (5.0_f64, true, 2_usize, "x".to_owned());
        let mut changed = Vec::new();
        run(&ctx, |ui| {
            STATE.with(|s| s.borrow_mut().reset = true);
            changed.push(number_d(ui, "N", &mut n, 1.0, Unit::Scalar, 0.0..=9.0, "").changed());
            STATE.with(|s| s.borrow_mut().reset = true);
            changed.push(check_d(ui, "B", &mut b, false, "").changed());
            STATE.with(|s| s.borrow_mut().reset = true);
            changed.push(choice_d(ui, "C", &mut c, &0, &[(0, "a"), (2, "b")], "").changed());
            STATE.with(|s| s.borrow_mut().reset = true);
            changed.push(text_d(ui, "T", &mut t, "", "").changed());
        });
        assert_eq!((n, b, c, t.as_str()), (1.0, false, 0, ""));
        assert!(changed.iter().all(|&c| c), "{changed:?}");
    }

    fn run(ctx: &Context, mut draw: impl FnMut(&mut Ui)) {
        let _ = ctx.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(300., 400.))),
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| draw(ui));
            },
        );
    }

    #[test]
    fn labels_in_a_scope_share_the_longest_labels_edge() {
        // UIC-111: one right edge for every label in the tab, even across
        // sections, sized to the longest label.
        // The second frame lays every row out with the longest label.
        let ctx2 = Context::default();
        let mut lefts = Vec::new();
        for _ in 0..2 {
            run(&ctx2, |ui| {
                lefts.clear();
                scope(ui, "t", |ui| {
                    let (a, _) = frame(ui, Some("Size"), "");
                    let (b, _) = frame(ui, Some("A Much Longer Label"), "");
                    let (c, _) = frame(ui, None, "");
                    lefts.extend([a.field.left(), b.field.left(), c.field.left()]);
                });
            });
        }
        assert!(
            lefts.iter().all(|x| (x - lefts[0]).abs() < 0.5),
            "{lefts:?}"
        );
    }

    #[test]
    fn a_narrow_scope_puts_a_long_label_above_and_keeps_a_short_one_inline() {
        // UIC-319: "Foreground Opacity" doesn't fit 45% of a 160 wide
        // panel, so it sits on its own line, left-aligned, with its field
        // spanning the row; "Size" stays on the three columns, and the
        // long label doesn't widen their label column.
        let ctx = Context::default();
        let mut got = None;
        for _ in 0..2 {
            run(&ctx, |ui| {
                ui.allocate_ui(vec2(160., 300.), |ui| {
                    scope(ui, "narrow", |ui| {
                        let (short, _) = frame(ui, Some("Size"), "");
                        status(false);
                        let (long, _) = frame(ui, Some("Foreground Opacity"), "");
                        got = Some((short, long, ui.min_rect().left()));
                    });
                });
            });
        }
        let (short, long, left) = got.unwrap();
        assert_eq!(short.row.height(), ROW_HEIGHT);
        assert!(short.label.bottom() <= short.field.bottom());
        assert!(
            (short.label.top() - short.field.top()).abs() < 0.5,
            "short label inline"
        );
        assert!(short.field.left() < left + 70., "{short:?}");
        assert_eq!(long.row.height(), LABEL_LINE + ROW_HEIGHT);
        assert!(long.label.bottom() <= long.field.top() + 0.5, "{long:?}");
        assert!((long.field.left() - (left + LEFT_MARGIN)).abs() < 0.5);
        assert!((long.field.right() - (left + 160. - RIGHT_MARGIN)).abs() < 0.5);
        // Left-aligned after its status light.
        assert!((long.label.left() - (left + LEFT_MARGIN + CIRCLE + GAP)).abs() < 0.5);
        assert!(long.circle.x < long.label.left());
    }

    #[test]
    fn sections_fold_and_remember_their_state() {
        set_folds(BTreeSet::new());
        assert!(!is_folded("Transform", false));
        assert!(is_folded("Notes", true));
        flip("Transform");
        flip("Notes");
        assert!(is_folded("Transform", false));
        assert!(!is_folded("Notes", true));
        assert!(take_folds_dirty());
        assert!(!take_folds_dirty());
        let saved = folds();
        set_folds(BTreeSet::new());
        set_folds(saved);
        assert!(is_folded("Transform", false));
    }

    #[test]
    fn rows_are_twenty_high_with_two_between() {
        // UIC-120.
        let ctx = Context::default();
        let mut tops = Vec::new();
        run(&ctx, |ui| {
            tops.clear();
            scope(ui, "h", |ui| {
                for _ in 0..3 {
                    let (r, _) = frame(ui, Some("Row"), "");
                    tops.push((r.row.top(), r.row.height()));
                }
            });
        });
        assert_eq!(tops[0].1, ROW_HEIGHT);
        assert!(
            (tops[1].0 - tops[0].0 - ROW_HEIGHT - ROW_GAP).abs() < 0.01,
            "{tops:?}"
        );
    }
}
