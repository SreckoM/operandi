//! A group frame's port banks (NG-127e; Sylvain, 2026-12-16): a darker
//! column on each side with ports (a row in a downward flow), each port's
//! name in it between the port's two dots. The dots themselves are laid
//! out by `dots::frame_dots` and drawn with the box's other ports.
use super::dots::Orientation;
use super::geometry::ScreenGeometry;
use super::model::{CanvasBox, PortRef};
use super::style::PaintStyle;
use eframe::egui::epaint::CornerRadius;
use eframe::egui::{Align2, Color32, FontId, Painter, Pos2, Rect, pos2};

/// How dark a bank is over the frame's fill (Sylvain's sketch: a clearly
/// darker column).
const BANK_SHADE: u8 = 70;
/// How much an unused port's name fades (the sketch's greyed row).
const UNUSED_FADE: f32 = 0.45;

/// Bank `k` (0 inputs, 1 outputs) of frame `b` drawn at `r`, on screen;
/// `None` when it has no depth.
pub(crate) fn bank_rect(geo: &ScreenGeometry, b: &CanvasBox, r: Rect, k: usize) -> Option<Rect> {
    let zoom = geo.transform().zoom;
    let depth = b.banks?.depth[k] * zoom;
    if depth <= 0. {
        return None;
    }
    let top = r.top() + (b.header_h * zoom).min(r.height());
    Some(match (geo.style().orientation, k) {
        (Orientation::Horizontal, 0) => {
            Rect::from_min_max(pos2(r.left(), top), pos2(r.left() + depth, r.bottom()))
        }
        (Orientation::Horizontal, _) => Rect::from_min_max(pos2(r.right() - depth, top), r.max),
        (Orientation::Vertical, 0) => {
            Rect::from_min_max(pos2(r.left(), top), pos2(r.right(), top + depth))
        }
        (Orientation::Vertical, _) => Rect::from_min_max(pos2(r.left(), r.bottom() - depth), r.max),
    })
}

/// The banks' darker fill, under the frame's outline. Only the corners
/// on the frame's own bottom corners are rounded.
pub(crate) fn paint_bank_fills(
    painter: &Painter,
    geo: &ScreenGeometry,
    b: &CanvasBox,
    r: Rect,
    corner: CornerRadius,
) {
    let shade = Color32::from_black_alpha(BANK_SHADE);
    for k in 0..2 {
        let Some(bank) = bank_rect(geo, b, r, k) else {
            continue;
        };
        let at_bottom = (bank.bottom() - r.bottom()).abs() < 0.5;
        let round = CornerRadius {
            nw: 0,
            ne: 0,
            sw: if at_bottom && (bank.left() - r.left()).abs() < 0.5 {
                corner.sw
            } else {
                0
            },
            se: if at_bottom && (bank.right() - r.right()).abs() < 0.5 {
                corner.se
            } else {
                0
            },
        };
        painter.rect_filled(bank, round, shade);
    }
}

/// One port's name in a bank.
pub(crate) struct BankLabel<'b> {
    /// The half that carries the name.
    pub port: PortRef,
    pub text: &'b str,
    pub colour: Option<Color32>,
    /// Where its middle is, on screen.
    pub at: Pos2,
    /// Its row (a column's slice in a downward flow), for double-clicks.
    pub hit: Rect,
    /// Either half has a wire.
    pub used: bool,
}

/// Frame `b`'s bank names, drawn at `r` on screen: each across from its
/// dots, in the middle of its bank.
pub(crate) fn labels<'b>(geo: &ScreenGeometry, b: &'b CanvasBox, r: Rect) -> Vec<BankLabel<'b>> {
    let zoom = geo.transform().zoom;
    let half = b.banks.map_or(0., |k| k.step) * zoom / 2.;
    let mut out = vec![];
    for port in b.ports.iter().filter(|q| !q.button) {
        let Some(text) = &port.label else {
            continue;
        };
        let k = usize::from(!port.name.starts_with("in:"));
        let at = PortRef::new(b.id.0.clone(), port.name.clone(), port.side);
        let (Some(bank), Some(dot)) = (bank_rect(geo, b, r, k), geo.port_dot(&at)) else {
            continue;
        };
        let (centre, hit) = match geo.style().orientation {
            Orientation::Horizontal => (
                pos2(bank.center().x, dot.pos.y),
                Rect::from_x_y_ranges(bank.x_range(), dot.pos.y - half..=dot.pos.y + half),
            ),
            Orientation::Vertical => (
                pos2(dot.pos.x, bank.center().y),
                Rect::from_x_y_ranges(dot.pos.x - half..=dot.pos.x + half, bank.y_range()),
            ),
        };
        let other = PortRef::new(b.id.0.clone(), port.name.clone(), port.side.other());
        out.push(BankLabel {
            port: at,
            text,
            colour: port.label_colour,
            at: centre,
            hit,
            used: dot.wired || geo.port_dot(&other).is_some_and(|d| d.wired),
        });
    }
    out
}

/// Each port's name in its bank, across from its dots; faded while
/// neither half has a wire.
pub(crate) fn paint_bank_labels(
    painter: &Painter,
    geo: &ScreenGeometry,
    p: &PaintStyle,
    b: &CanvasBox,
    r: Rect,
) {
    let zoom = geo.transform().zoom;
    let Some(size) = p.label.at(zoom).filter(|_| zoom >= p.label_min_zoom) else {
        return;
    };
    let base = p.label_colour.unwrap_or(b.look.text);
    for l in labels(geo, b, r) {
        let colour = l.colour.unwrap_or(base);
        let colour = if l.used {
            colour
        } else {
            colour.gamma_multiply(UNUSED_FADE)
        };
        painter.text(
            l.at,
            Align2::CENTER_CENTER,
            l.text,
            FontId::proportional(size),
            colour,
        );
    }
}
