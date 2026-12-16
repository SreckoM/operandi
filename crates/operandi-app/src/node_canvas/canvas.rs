//! The egui side: `show` takes the rest of the panel, turns this frame's
//! input into a `PointerFrame`, steps the gesture and draws.
use super::dots::fan_ports;
use super::events::{CanvasEvent, MoveEnd};
use super::geometry::{Hits, ScreenGeometry};
use super::gesture::{CanvasState, PointerFrame, Preview, StepInput};
use super::marking::CanvasTool;
use super::model::{CanvasBox, CanvasModel, PortRef};
use super::nav::CanvasNav;
use super::paint::{Overlay, paint};
use super::style::{CanvasStyle, KeyFocus};
use super::view::{CanvasView, Transform};
use eframe::egui::{Key, Painter, PointerButton, Pos2, Rect, Response, Sense, Ui};

/// What a level hands the canvas each frame.
pub(crate) struct CanvasInput<'a> {
    pub model: &'a CanvasModel,
    pub style: &'a CanvasStyle,
    pub nav: &'a dyn CanvasNav,
    /// Whether a wire from the first port may end on the second (NE-08).
    pub accepts: &'a dyn Fn(&PortRef, &PortRef) -> bool,
    /// What a primary drag on empty space does: `None` pans; a tool
    /// selects or cuts (NG-162, NG-184a).
    pub tool: Option<CanvasTool>,
    /// A wire the level is drawing from outside the canvas (a channel
    /// dragged out of the "+" menu), from this port: every box fans out
    /// the ports that can take it, and `hover` follows the pointer over
    /// the canvas although the drag isn't the canvas's own.
    pub outside_wire: Option<PortRef>,
}

/// What the canvas reports back.
pub(crate) struct CanvasOutput {
    pub response: Response,
    pub events: Vec<CanvasEvent>,
    /// Everything under the pointer, for the level's hover highlight and
    /// tooltips; empty when the pointer is elsewhere.
    pub hover: Hits,
    /// This frame's page-to-screen transform, after the view changed.
    pub transform: Transform,
}

/// Shows the canvas in the rest of `ui`.
pub(crate) fn show(
    ui: &mut Ui,
    state: &mut CanvasState,
    view: &mut CanvasView,
    input: &CanvasInput,
) -> CanvasOutput {
    show_fitting(ui, state, view, input, None)
}

/// `show`, first framing the page bounds `fit` (with the style's `fit`)
/// in the panel, before this frame's input. A level that fits on first
/// show (the Node View) passes its bounds while its view isn't fitted:
/// only the canvas knows the panel's rectangle before it draws.
pub(crate) fn show_fitting(
    ui: &mut Ui,
    state: &mut CanvasState,
    view: &mut CanvasView,
    input: &CanvasInput,
    fit: Option<Rect>,
) -> CanvasOutput {
    show_with_box_extras(ui, state, view, input, fit, &mut |_, _| {})
}

/// Where a shown box landed this frame, for a level's `extras`.
pub(crate) struct BoxFrame<'a> {
    pub canvas_box: &'a CanvasBox,
    /// The box on screen.
    pub rect: Rect,
    /// The canvas's own rectangle; draw inside it.
    pub panel: Rect,
    pub painter: &'a Painter,
    pub transform: &'a Transform,
}

/// `show_fitting`, calling `extras` right after each shown box is drawn.
/// What it draws or adds as widgets then sits under the boxes above, as
/// the box's own text does (the board's value cells and padlocks).
pub(crate) fn show_with_box_extras(
    ui: &mut Ui,
    state: &mut CanvasState,
    view: &mut CanvasView,
    input: &CanvasInput,
    fit: Option<Rect>,
    extras: &mut dyn FnMut(&mut Ui, BoxFrame),
) -> CanvasOutput {
    let (panel, response) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
    if let Some(bounds) = fit {
        view.fit(panel, input.style.anchor, bounds, input.style.fit);
    }
    let takes_focus = input.style.keys == KeyFocus::HoveredOrFocused;
    if takes_focus && (response.clicked() || response.drag_started()) {
        // Keys follow the canvas the user last touched (the Schematic).
        response.request_focus();
    }
    let frame = pointer_frame(ui, &response);
    // A press that began on the canvas and is still down keeps the fan it
    // was made on, even when the pointer leaves for a menu the press
    // opened (the "+" channel menu), until its drag starts.
    let held = ui.input(|i| i.pointer.primary_down())
        && frame.press_origin.is_some_and(|p| panel.contains(p));
    let fan_pointer = if held {
        frame.press_origin
    } else {
        frame.pos.filter(|_| frame.hovered)
    };
    let fan = {
        let t = view.transform(panel, input.style.anchor);
        let base = ScreenGeometry::new(input.model, input.style, &t);
        fan_now(state, &base, fan_pointer, input)
    };
    let cx = StepInput {
        model: input.model,
        style: input.style,
        nav: input.nav,
        accepts: input.accepts,
        tool: input.tool,
        panel,
        fan: &fan,
    };
    let mut events = state.step(view, &cx, &frame);
    // A click on a ✕ drawn last frame removes its port (NG-128b).
    if let Some(p) = frame.pos {
        for e in &mut events {
            if let CanvasEvent::Clicked(_) = e
                && let Some(port) = state.marks.remove_at(p)
            {
                *e = CanvasEvent::RemovePort(port.clone());
            }
        }
    }
    let transform = view.transform(panel, input.style.anchor);
    // A gesture that started this frame takes the fan down (a move) or
    // swaps it for the boxes that can take its wire.
    let fan = {
        let base = ScreenGeometry::new(input.model, input.style, &transform);
        fan_now(state, &base, fan_pointer, input)
    };
    // NG-127b: a Cmd (Ctrl) drag moves a node in or out of a group, so
    // the frames stay put for it to cross their edge (and on the drop).
    let held = input.style.group_moves && ui.input(|i| i.modifiers.command && !i.modifiers.shift);
    let mut geo = ScreenGeometry::new(input.model, input.style, &transform)
        .with_fan(fan)
        .with_frames_held(held);
    let preview = state.preview();
    if let (Preview::Move { id, to }, true) = (&preview, input.style.preview_move) {
        geo = geo.with_moved(id, *to);
        for (other, at) in state.followers() {
            geo = geo.with_moved(&other, at);
        }
    }
    if input.style.preview_move {
        geo = with_dropped(geo, &events);
    }
    let over = |p: &Pos2| frame.hovered || (input.outside_wire.is_some() && panel.contains(*p));
    let hover = frame
        .pos
        .filter(over)
        .map(|p| geo.hits(p))
        .unwrap_or_default();
    let overlay = overlay(&geo, input, &preview, &hover);
    let painter = ui.painter_at(panel);
    state.marks = paint(&painter, &geo, input.style, &overlay, &mut |b, r| {
        let frame = BoxFrame {
            canvas_box: b,
            rect: r,
            panel,
            painter: &painter,
            transform: &transform,
        };
        extras(ui, frame);
    });
    if let Some(port) = &hover.port {
        super::paint_fan::paint_port_hover(&painter, &geo, &input.style.paint, port);
    }
    CanvasOutput {
        response,
        events,
        hover,
        transform,
    }
}

/// The fans up this frame: the boxes that can take a wire drawn from
/// outside the canvas, else what the gesture state says.
fn fan_now(
    state: &mut CanvasState,
    base: &ScreenGeometry,
    pointer: Option<Pos2>,
    input: &CanvasInput,
) -> std::collections::BTreeMap<super::model::BoxId, Vec<PortRef>> {
    let fan = match &input.outside_wire {
        Some(from) => super::dots::Fan::Accepting(from.clone()),
        None => state.next_fan(base, pointer),
    };
    fan_ports(input.model, &fan, input.accepts)
}

/// This frame's input as the gesture sees it. egui ends a drag as
/// stopped both on release and on its own Escape; today's editors treat
/// both as letting go, and so does the canvas (Escape cancelling instead
/// waits for the maintainer: style `escape_cancels`). egui keeps a drag
/// while its widget is missing for a few frames; a drag that stopped
/// while the canvas wasn't drawn is cancelled as lost capture.
fn pointer_frame(ui: &Ui, response: &Response) -> PointerFrame {
    let button = [
        PointerButton::Primary,
        PointerButton::Secondary,
        PointerButton::Middle,
    ]
    .into_iter()
    .find(|b| response.drag_started_by(*b));
    // Read the response first: its methods lock the context, which
    // `ui.input` already holds inside its closure.
    let frame = PointerFrame {
        drag_started: button,
        dragging: response.dragged(),
        delta: response.drag_delta(),
        drag_stopped: response.drag_stopped(),
        clicked: response.clicked(),
        double_clicked: response.double_clicked(),
        secondary_clicked: response.secondary_clicked(),
        hovered: response.hovered(),
        focused: response.has_focus(),
        over_area: ui.ctx().is_pointer_over_area(),
        ..PointerFrame::default()
    };
    ui.input(|i| PointerFrame {
        pos: i.pointer.latest_pos(),
        press_origin: i.pointer.press_origin(),
        mods: i.modifiers,
        scroll_y: i.smooth_scroll_delta.y,
        pinch: i.zoom_delta(),
        delete: i.key_pressed(Key::Delete),
        backspace: i.key_pressed(Key::Backspace),
        escape: i.key_pressed(Key::Escape),
        ..frame
    })
}

/// What the gesture in progress draws on top, in screen terms.
fn overlay(geo: &ScreenGeometry, input: &CanvasInput, preview: &Preview, hover: &Hits) -> Overlay {
    match preview {
        Preview::Wire { from, at } => {
            let Some(start) = geo.port_dot(from) else {
                return Overlay::None;
            };
            // Only while the pointer is over the canvas (`hover` is empty
            // otherwise), and never over a port that ignores drops (D2).
            let refused = hover.port.is_some()
                && geo
                    .drop_port_at(*at)
                    .is_some_and(|to| &to != from && !(input.accepts)(from, &to));
            Overlay::Wire {
                from: start.pos,
                side: from.side,
                edge: start.edge,
                to: *at,
                refused,
            }
        }
        Preview::BoxZoom(r) => Overlay::BoxZoom(*r),
        Preview::Mark { lasso, points } => Overlay::Mark {
            lasso: *lasso,
            points: points.clone(),
        },
        Preview::Cut { from, at } => Overlay::Cut {
            from: *from,
            to: *at,
        },
        Preview::Move { .. } | Preview::None => Overlay::None,
    }
}

/// On the frame a move is let go, its boxes are drawn where they were
/// dropped: the page saves the new places only after this frame is
/// painted, so drawing the model as it is would show them back at their
/// old places for one frame before they jump (Sylvain's QA of #1441).
pub(super) fn with_dropped<'a>(
    mut geo: ScreenGeometry<'a>,
    events: &[CanvasEvent],
) -> ScreenGeometry<'a> {
    for event in events {
        match event {
            CanvasEvent::MoveEnded {
                id,
                to,
                end: MoveEnd::Finished,
                ..
            } => geo = geo.with_moved(id, *to),
            CanvasEvent::MovedWith {
                boxes,
                end: MoveEnd::Finished,
            } => {
                for (id, _, to) in boxes {
                    geo = geo.with_moved(id, *to);
                }
            }
            _ => {}
        }
    }
    geo
}
