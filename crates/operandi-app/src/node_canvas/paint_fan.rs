//! What the canvas draws over its boxes: the port fan's label pills beside
//! the box's own dots and its "+" buttons (NG-78, NG-94; Sylvain,
//! 2026-12-15), the ✕ that removes an unwired mapped
//! port (NG-128b), and the drop shadow under a raised box (NG-76a).
use super::geometry::ScreenGeometry;
use super::model::{BoxId, Display, PortRef};
use super::style::PaintStyle;
use eframe::egui::epaint::{CornerRadius, Shadow};
use eframe::egui::{Align2, Color32, FontId, Painter, Pos2, Rect, Stroke, StrokeKind, vec2};

/// The pill around a fan label: padding either side of the text and its
/// border width, in points (NG-94).
const PILL_PAD_X: f32 = 5.;
const PILL_PAD_Y: f32 = 1.5;
const PILL_BORDER: f32 = 1.;
/// Space between a fan dot and its pill, in points.
const PILL_GAP: f32 = 5.;
/// The fan's label size, in points: readable at any zoom (NG-78).
const FAN_TEXT: f32 = 11.;
/// The raised box's shadow: its offset, blur and how dark it is
/// (NG-76a, "a deep drop shadow").
const SHADOW_OFFSET: [i8; 2] = [0, 6];
const SHADOW_BLUR: u8 = 18;
const SHADOW_SPREAD: u8 = 2;
const SHADOW_ALPHA: u8 = 170;
/// A fan button's circled "+": its radius and line width, and the space
/// between it and its word, in points.
const BUTTON_RADIUS: f32 = 7.;
const BUTTON_STROKE: f32 = 1.5;
const BUTTON_TEXT_GAP: f32 = 4.;
/// The remove mark's radius and the space before it, in points (NG-128b:
/// "a small round ✕").
const REMOVE_RADIUS: f32 = 6.;
const REMOVE_GAP: f32 = 4.;
/// The ✕'s line width, in points.
const REMOVE_STROKE: f32 = 1.4;

/// Where this frame's fan pills and remove marks landed on screen, for
/// the next frame: a click on a mark removes its port, and the pointer on
/// a pill keeps its fan up.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct FanMarks {
    /// Per fanned box, the screen area of each dot, pill and mark.
    pub hulls: Vec<(BoxId, Rect)>,
    pub removes: Vec<(PortRef, Rect)>,
}

impl FanMarks {
    /// The port whose remove mark is at `p`.
    pub(crate) fn remove_at(&self, p: Pos2) -> Option<&PortRef> {
        self.removes
            .iter()
            .find(|(_, r)| r.contains(p))
            .map(|(port, _)| port)
    }

    /// Whether `p` is on one of `id`'s pills or marks.
    pub(crate) fn holds(&self, id: &BoxId, p: Pos2) -> bool {
        self.hulls.iter().any(|(b, r)| b == id && r.contains(p))
    }
}

/// Every port fan that's up: each of the box's own dots gets its port's
/// name in a pill beside it, away from the box; a port with no dot (a
/// "+") is a button.
/// An unwired removable port gets a ✕ past its pill, or past its dot on
/// an expanded box (NG-128b), unless `removes` is off (a wire is drawn).
pub(crate) fn paint_fans(
    painter: &Painter,
    geo: &ScreenGeometry,
    p: &PaintStyle,
    removes: bool,
) -> FanMarks {
    let zoom = geo.transform().zoom;
    let radius = (p.port_radius * zoom).max(p.port_min);
    let mut marks = FanMarks::default();
    for dot in geo.dots().iter() {
        if !dot.fan && (!removes || dot.wired) {
            continue;
        }
        let Some(b) = geo.box_by_id(&dot.port.node) else {
            continue;
        };
        let Some(port) = b.port(&dot.port.port, dot.port.side) else {
            continue;
        };
        let away = dot.edge.out();
        let mark = removes && port.removable && !dot.wired;
        if !dot.fan {
            // An expanded box's names sit inside it, and a frame's fill
            // its bank, so the ✕ goes past the dot, inward (NG-128a).
            if mark && matches!(b.display, Display::Expanded | Display::Frame) {
                let c = dot.pos + away * (radius + REMOVE_GAP + REMOVE_RADIUS);
                marks
                    .removes
                    .push((dot.port.clone(), paint_remove(painter, p, c)));
            }
            continue;
        }
        let label = port.label.as_deref().unwrap_or(&port.name);
        if dot.button {
            // IN reads after its "+", OUT before it, so both face inward;
            // a frame's IN is its members' half, an output (NG-127e).
            let after = if b.display == Display::Frame {
                dot.port.port.starts_with("in:")
            } else {
                dot.port.side == super::model::Side::Input
            };
            let r = paint_button(painter, p, dot.pos, after, label);
            marks
                .hulls
                .push((dot.port.node.clone(), r.expand(REMOVE_GAP)));
            continue;
        }
        let anchor = dot.pos + away * (radius + PILL_GAP);
        let align = match (away.x, away.y) {
            (x, _) if x < 0. => Align2::RIGHT_CENTER,
            (x, _) if x > 0. => Align2::LEFT_CENTER,
            (_, y) if y < 0. => Align2::CENTER_BOTTOM,
            _ => Align2::CENTER_TOP,
        };
        let pill = paint_pill(painter, p, anchor, align, label);
        let mut hull = pill.union(Rect::from_center_size(dot.pos, vec2(radius, radius) * 2.));
        if mark {
            // Past the pill's far edge, along the same way out.
            let edge = pill.center() + away * (pill.size() / 2.).dot(away.abs());
            let c = edge + away * (REMOVE_GAP + REMOVE_RADIUS);
            let r = paint_remove(painter, p, c);
            hull = hull.union(r);
            marks.removes.push((dot.port.clone(), r));
        }
        marks
            .hulls
            .push((dot.port.node.clone(), hull.expand(REMOVE_GAP)));
    }
    marks
}

/// A "+" button: a circled plus at `c`, its word after it or before it;
/// its screen rect.
fn paint_button(painter: &Painter, p: &PaintStyle, c: Pos2, after: bool, word: &str) -> Rect {
    let stroke = Stroke::new(BUTTON_STROKE, p.pill_border.gamma_multiply(2.));
    painter.circle(c, BUTTON_RADIUS, p.pill_fill, stroke);
    let arm = BUTTON_RADIUS * 0.55;
    painter.line_segment([c - vec2(arm, 0.), c + vec2(arm, 0.)], stroke);
    painter.line_segment([c - vec2(0., arm), c + vec2(0., arm)], stroke);
    let gap = BUTTON_RADIUS + BUTTON_TEXT_GAP;
    let (at, align) = if after {
        (c + vec2(gap, 0.), Align2::LEFT_CENTER)
    } else {
        (c - vec2(gap, 0.), Align2::RIGHT_CENTER)
    };
    let text = painter.text(
        at,
        align,
        word,
        FontId::proportional(FAN_TEXT),
        stroke.color,
    );
    text.union(Rect::from_center_size(
        c,
        vec2(BUTTON_RADIUS, BUTTON_RADIUS) * 2.,
    ))
}

/// The small round ✕ centred at `c`; its screen rect.
fn paint_remove(painter: &Painter, p: &PaintStyle, c: Pos2) -> Rect {
    painter.circle(
        c,
        REMOVE_RADIUS,
        p.pill_fill,
        Stroke::new(PILL_BORDER, p.pill_border),
    );
    let arm = REMOVE_RADIUS * 0.45;
    let stroke = Stroke::new(REMOVE_STROKE, p.pill_border.gamma_multiply(2.));
    for d in [vec2(arm, arm), vec2(arm, -arm)] {
        painter.line_segment([c - d, c + d], stroke);
    }
    Rect::from_center_size(c, vec2(REMOVE_RADIUS, REMOVE_RADIUS) * 2.)
}

/// A label in a rounded pill with a thin border (NG-94), anchored by
/// `align` at `at`.
pub(crate) fn paint_pill(
    painter: &Painter,
    p: &PaintStyle,
    at: Pos2,
    align: Align2,
    text: &str,
) -> Rect {
    let galley = painter.layout_no_wrap(
        text.to_owned(),
        FontId::proportional(FAN_TEXT),
        Color32::PLACEHOLDER,
    );
    let size = galley.size() + vec2(PILL_PAD_X, PILL_PAD_Y) * 2.;
    let pill = align.anchor_size(at, size);
    let round = CornerRadius::from(size.y / 2.);
    painter.rect(
        pill,
        round,
        p.pill_fill,
        Stroke::new(PILL_BORDER, p.pill_border),
        StrokeKind::Inside,
    );
    let text_colour = p.label_colour.unwrap_or(p.pill_border.gamma_multiply(2.));
    painter.galley(pill.min + vec2(PILL_PAD_X, PILL_PAD_Y), galley, text_colour);
    pill
}

/// The deep drop shadow under a raised box (NG-76a).
pub(crate) fn paint_shadow(painter: &Painter, r: Rect, corner: CornerRadius) {
    let shadow = Shadow {
        offset: SHADOW_OFFSET,
        blur: SHADOW_BLUR,
        spread: SHADOW_SPREAD,
        color: Color32::from_black_alpha(SHADOW_ALPHA),
    };
    painter.add(shadow.as_shape(r, corner));
}

/// How much bigger than its dot the hover ring around a port is, in
/// points, and its stroke (Sylvain, 2026-12-15: ports light up under the
/// pointer, so it is clear what a press will grab).
const HOVER_RING_GROW: f32 = 3.;
const HOVER_RING_STROKE: f32 = 1.6;
/// The hover glow's opacity inside the ring.
const HOVER_GLOW: f32 = 0.35;

/// The port under the pointer lights up: a soft accent glow and ring
/// around its dot, drawn over everything else.
pub(crate) fn paint_port_hover(
    painter: &Painter,
    geo: &ScreenGeometry,
    p: &PaintStyle,
    port: &PortRef,
) {
    let Some(at) = geo.port_pos(port) else {
        return;
    };
    let zoom = geo.transform().zoom;
    let r = (p.port_radius * zoom).max(p.port_min) + HOVER_RING_GROW;
    painter.circle_filled(at, r, p.accent.gamma_multiply(HOVER_GLOW));
    painter.circle_stroke(at, r, Stroke::new(HOVER_RING_STROKE, p.accent));
}
