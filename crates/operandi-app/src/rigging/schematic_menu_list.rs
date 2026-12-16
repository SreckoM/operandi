//! The look of the channel menu on an item node's "+" (Sylvain's sketch,
//! 2026-12-15): a dark rounded panel with a plain "Search" field over a
//! line, then compact rows, each a channel name against its port dot. The
//! dot sits on the right in the OUT menu and on the left in the IN menu, as
//! on a node, and the names line up against it. Channels that are taken or
//! don't fit are grey, dot included. There is no scroll bar: a small arrow
//! above or below shows there are more channels that way, and resting the
//! pointer on it scrolls.

use super::schematic_channel_pick::PickRow;
use crate::*;

/// One row's height, in points: compact, as in the sketch.
pub(super) const ROW_H: f32 = 18.;
/// The menu's width, so it doesn't change as the search narrows it.
pub(super) const MENU_W: f32 = 110.;
/// Rows shown before the list scrolls.
pub(super) const MENU_ROWS: usize = 12;
/// How far the menu opens beside the "+" it belongs to, in points.
pub(super) const MENU_BESIDE: f32 = 10.;
/// The scroll arrows' strip height, in points.
const ARROW_H: f32 = 10.;
/// How far resting on a scroll arrow moves the list each frame, in points.
const ARROW_SPEED: f32 = 4.;
/// Half the arrow's width and height, in points.
const ARROW_SIZE: Vec2 = vec2(4., 2.5);
/// The width kept for a row's port dot, in points.
const DOT_W: f32 = 16.;
/// A row's port dot radius, and how much it grows under the pointer.
const DOT_RADIUS: f32 = 4.5;
const DOT_GROW: f32 = 1.5;
/// The grey of a dot that can't be dragged (its channel is taken).
const GREY_DOT: Color32 = Color32::from_gray(95);
/// Gap between a row's name and its dot, in points.
const TEXT_GAP: f32 = 2.;
/// The rows' text size, in points: smaller than a button's, as sketched.
const TEXT_SIZE: f32 = 12.;
/// The panel's corner radius and inner margin, in points.
const RADIUS: u8 = 8;
const MARGIN: i8 = 6;
/// The same margin as a length, for working out where the menu fits.
pub(super) const MENU_MARGIN: f32 = MARGIN as f32;
/// A lit row's corner radius, in points.
const ROW_RADIUS: f32 = 4.;

/// The panel: darkest background, rounded, thin border.
pub(super) fn menu_frame(ui: &Ui) -> egui::Frame {
    let v = ui.visuals();
    egui::Frame::new()
        .fill(v.extreme_bg_color)
        .stroke(v.window_stroke)
        .corner_radius(RADIUS)
        .inner_margin(MARGIN)
        .shadow(v.popup_shadow)
}

/// How a row is drawn this frame.
pub(super) struct RowLook {
    /// The IN menu: dot on the left, names left-aligned.
    pub(super) input: bool,
    /// A press is held: the row under the pointer lights up.
    pub(super) held: bool,
    pub(super) pointer: Option<Pos2>,
    /// The dot's colour, when the row has one to drag a wire from.
    pub(super) dot: Option<Color32>,
}

/// What a row did this frame.
pub(super) struct RowHit {
    pub(super) clicked: bool,
    /// The held press is over it: letting go picks it.
    pub(super) under_pointer: bool,
    /// A wire started from its dot, here on screen.
    pub(super) wire_from: Option<Pos2>,
}

/// One row: its name against its dot, lit under the pointer, grey with
/// its reason on hover when it can't be picked (NG-179, UIC-92).
pub(super) fn menu_row(ui: &mut Ui, row: &PickRow, look: &RowLook) -> RowHit {
    let fits = row.refused.is_none();
    let sense = if fits { Sense::click() } else { Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_H), sense);
    let dot_rect = if look.input {
        Rect::from_min_size(rect.min, vec2(DOT_W, ROW_H))
    } else {
        Rect::from_min_size(pos2(rect.right() - DOT_W, rect.top()), vec2(DOT_W, ROW_H))
    };
    let dot = look.dot.map(|colour| {
        let sense = if fits { Sense::drag() } else { Sense::hover() };
        (
            colour,
            ui.interact(dot_rect, response.id.with("dot"), sense),
        )
    });
    let under_pointer = look.held && look.pointer.is_some_and(|p| rect.contains(p));
    let v = ui.visuals();
    let painter = ui.painter();
    if fits && (response.hovered() || under_pointer) {
        painter.rect_filled(rect, ROW_RADIUS, v.widgets.hovered.weak_bg_fill);
    }
    let text = if fits {
        v.text_color()
    } else {
        v.weak_text_color()
    };
    let (at, align) = if look.input {
        (
            pos2(dot_rect.right() + TEXT_GAP, rect.center().y),
            Align2::LEFT_CENTER,
        )
    } else {
        (
            pos2(dot_rect.left() - TEXT_GAP, rect.center().y),
            Align2::RIGHT_CENTER,
        )
    };
    painter.text(at, align, &row.name, FontId::proportional(TEXT_SIZE), text);
    let mut wire_from = None;
    if let Some((colour, d)) = dot {
        let grow = if fits && (d.hovered() || d.dragged()) {
            DOT_GROW
        } else {
            0.
        };
        let fill = if fits { colour } else { GREY_DOT };
        painter.circle_filled(dot_rect.center(), DOT_RADIUS + grow, fill);
        if d.drag_started() {
            wire_from = Some(dot_rect.center());
        }
        if fits {
            d.on_hover_text("Drag to a port to link this channel to it");
        }
    }
    let response = match &row.refused {
        Some(reason) => response.on_hover_text(reason.as_str()),
        None => response,
    };
    RowHit {
        clicked: response.clicked(),
        under_pointer,
        wire_from,
    }
}

/// The rows in a list `rows` high, with no scroll bar. When there are more
/// than fit, an arrow strip above and below shows which way there are more;
/// resting the pointer on one scrolls that way.
pub(super) fn scrolled_rows<R>(ui: &mut Ui, rows: usize, add: impl FnOnce(&mut Ui) -> R) -> R {
    let shown = rows.clamp(1, MENU_ROWS);
    let list_h = ROW_H * shown as f32;
    let list = |ui: &mut Ui| {
        egui::ScrollArea::vertical()
            .id_salt("schematic-pick-rows")
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
            .auto_shrink([false, false])
            .min_scrolled_height(list_h)
            .max_height(list_h)
            .show(ui, add)
    };
    if rows <= MENU_ROWS {
        return list(ui).inner;
    }
    let w = ui.available_width();
    let (up, _) = ui.allocate_exact_size(vec2(w, ARROW_H), Sense::hover());
    let out = list(ui);
    let (down, _) = ui.allocate_exact_size(vec2(w, ARROW_H), Sense::hover());
    let offset = out.state.offset.y;
    let end = (out.content_size.y - out.inner_rect.height()).max(0.);
    let pointer = ui.input(|i| i.pointer.latest_pos());
    let mut to = offset;
    for (rect, upward) in [(up, true), (down, false)] {
        let more = if upward {
            offset > 0.5
        } else {
            offset < end - 0.5
        };
        let colour = if more {
            ui.visuals().text_color()
        } else {
            ui.visuals().weak_text_color().gamma_multiply(0.4)
        };
        paint_arrow(ui, rect.center(), upward, colour);
        if more && pointer.is_some_and(|p| rect.contains(p)) {
            to = if upward {
                offset - ARROW_SPEED
            } else {
                offset + ARROW_SPEED
            };
            ui.ctx().request_repaint();
        }
    }
    if to != offset {
        let mut state = out.state;
        state.offset.y = to.clamp(0., end);
        state.store(ui.ctx(), out.id);
    }
    out.inner
}

/// A small filled triangle pointing up or down.
fn paint_arrow(ui: &Ui, c: Pos2, up: bool, colour: Color32) {
    let (w, h) = (ARROW_SIZE.x, ARROW_SIZE.y);
    let points = if up {
        vec![c + vec2(0., -h), c + vec2(w, h), c + vec2(-w, h)]
    } else {
        vec![c + vec2(0., h), c + vec2(-w, -h), c + vec2(w, -h)]
    };
    ui.painter()
        .add(egui::Shape::convex_polygon(points, colour, Stroke::NONE));
}
