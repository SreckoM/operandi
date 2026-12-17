//! Where a frame's boxes, ports, wires and stubs land on screen, and what
//! is under a point. Pure: no egui context, so all of it is unit-tested.
use super::dots::{self, Dot, DotInput, DotLayout, Edge};
use super::model::{
    BoxId, CanvasBox, CanvasModel, Display, ModelIndex, Port, PortRef, Side, Stub, Wire,
};
use super::style::{CanvasStyle, PortPick, StubStyle, WirePick};
use super::view::Transform;
use eframe::egui::{Pos2, Rect, Vec2, pos2, vec2};
use std::collections::BTreeMap;

/// Points sampled along a wire's curve when measuring how far the pointer
/// is from it (the Schematic's wire hover).
const WIRE_SAMPLES: usize = 16;

/// One frame's screen positions, for hit tests now and drawing later.
pub(crate) struct ScreenGeometry<'a> {
    model: &'a CanvasModel,
    index: ModelIndex<'a>,
    style: &'a CanvasStyle,
    t: Transform,
    zoom: f32,
    /// Index-aligned with `model.boxes`.
    rects: Vec<Rect>,
    /// The boxes whose port fan is up, with the ports each shows (NG-78).
    fan: BTreeMap<BoxId, Vec<PortRef>>,
    /// Every dot on screen (`dots::layout`), redone when a box moves or
    /// the fan changes.
    dots: DotLayout,
    /// Each frame's room round what it carries (left, top, right,
    /// bottom, on screen), so it refits round them live while they move
    /// (NG-127, Sylvain's QA 2026-12-16). Stored with its rectangle index.
    insets: Vec<(usize, [f32; 4])>,
    /// Frames stay where the model has them (NG-127b: while a node is
    /// dragged in or out of a group).
    frames_held: bool,
}

/// Everything under one point. A click reports all of it (the Schematic
/// selects the wire and the node under one click independently);
/// gestures use `primary()`.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Hits {
    pub port: Option<PortRef>,
    /// A stub: at the hit port (ring stubs) or at its tail's end.
    pub stub: Option<String>,
    /// The topmost box.
    pub node: Option<BoxId>,
    /// The nearest wire.
    pub wire: Option<String>,
    /// A frame's port name in its bank (NG-127e), and where it's drawn.
    pub label: Option<LabelHit>,
    /// A frame's bank (NG-127e): the frame, and whether it's its input
    /// bank.
    pub bank: Option<(BoxId, bool)>,
}

/// A bank name under the pointer (NG-127e): the half that carries it,
/// its row and the middle it's drawn about, on screen, and its text
/// size, so a field typed over it can sit exactly where it is.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct LabelHit {
    pub port: PortRef,
    pub row: Rect,
    pub centre: Pos2,
    pub size: f32,
}

/// The one thing a gesture acts on, in order of precedence.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Primary {
    Port(PortRef),
    Stub(String),
    Box(BoxId),
    Wire(String),
    Empty,
}

impl Hits {
    /// Port over stub over box over wire.
    pub(crate) fn primary(&self) -> Primary {
        if let Some(p) = &self.port {
            Primary::Port(p.clone())
        } else if let Some(s) = &self.stub {
            Primary::Stub(s.clone())
        } else if let Some(n) = &self.node {
            Primary::Box(n.clone())
        } else if let Some(w) = &self.wire {
            Primary::Wire(w.clone())
        } else {
            Primary::Empty
        }
    }
}

/// The cubic bezier's distance from `p`: the nearest of the straight
/// pieces between `WIRE_SAMPLES + 1` points along it. Measuring to the
/// pieces, not just the points, keeps a press between two samples of a
/// long wire from missing it.
pub(crate) fn wire_distance(pts: [Pos2; 4], p: Pos2) -> f32 {
    let at = |i: usize| {
        let t = i as f32 / WIRE_SAMPLES as f32;
        let u = 1. - t;
        pts[0].to_vec2() * u * u * u
            + pts[1].to_vec2() * 3. * u * u * t
            + pts[2].to_vec2() * 3. * u * t * t
            + pts[3].to_vec2() * t * t * t
    };
    (0..WIRE_SAMPLES)
        .map(|i| segment_distance(at(i), at(i + 1), p.to_vec2()))
        .fold(f32::MAX, f32::min)
}

/// The cubic bezier's distance from `p` measured to its `WIRE_SAMPLES + 1`
/// sample points only, not the pieces between them: the rig Schematic's
/// wire hover before step 4 (`WirePick::Samples`, G8).
pub(crate) fn wire_distance_to_samples(pts: [Pos2; 4], p: Pos2) -> f32 {
    (0..=WIRE_SAMPLES)
        .map(|i| {
            let t = i as f32 / WIRE_SAMPLES as f32;
            let u = 1. - t;
            let q = pts[0].to_vec2() * u * u * u
                + pts[1].to_vec2() * 3. * u * u * t
                + pts[2].to_vec2() * 3. * u * t * t
                + pts[3].to_vec2() * t * t * t;
            (q - p.to_vec2()).length()
        })
        .fold(f32::MAX, f32::min)
}

/// The distance from `p` to the straight piece from `a` to `b`.
fn segment_distance(a: Vec2, b: Vec2, p: Vec2) -> f32 {
    let ab = b - a;
    let len2 = ab.length_sq();
    let t = if len2 > 0. {
        ((p - a).dot(ab) / len2).clamp(0., 1.)
    } else {
        0.
    };
    (a + ab * t - p).length()
}

impl<'a> ScreenGeometry<'a> {
    pub(crate) fn new(model: &'a CanvasModel, style: &'a CanvasStyle, t: &Transform) -> Self {
        let rects = model
            .boxes
            .iter()
            .map(|b| t.rect_to_screen(b.page_rect()))
            .collect();
        let mut geo = Self {
            model,
            index: ModelIndex::new(model),
            style,
            t: *t,
            zoom: t.zoom,
            rects,
            fan: BTreeMap::new(),
            dots: DotLayout::default(),
            insets: Vec::new(),
            frames_held: false,
        };
        geo.insets = (0..model.boxes.len())
            .filter_map(|i| {
                let (r, c) = (geo.rects[i], geo.carried_rect(i)?);
                Some((
                    i,
                    [
                        c.left() - r.left(),
                        c.top() - r.top(),
                        r.right() - c.right(),
                        r.bottom() - c.bottom(),
                    ],
                ))
            })
            .collect();
        geo.lay_out_dots();
        geo
    }

    /// Shows the port fan of these boxes (`dots::fan_ports`).
    pub(crate) fn with_fan(mut self, fan: BTreeMap<BoxId, Vec<PortRef>>) -> Self {
        if self.fan != fan {
            self.fan = fan;
            self.lay_out_dots();
        }
        self
    }

    fn lay_out_dots(&mut self) {
        self.dots = dots::layout(&DotInput {
            model: self.model,
            index: &self.index,
            rects: &self.rects,
            zoom: self.zoom,
            orientation: self.style.orientation,
            fan: &self.fan,
        });
    }

    /// Every dot, the boxes' own first, then fan dots.
    pub(crate) fn dots(&self) -> &[Dot] {
        self.dots.all()
    }

    pub(super) fn own_dots(&self, id: &BoxId) -> impl Iterator<Item = &Dot> + '_ {
        self.dots.own_for_box(id)
    }

    /// Whether box `id`'s port fan is up.
    pub(crate) fn fan_up(&self, id: &BoxId) -> bool {
        self.fan.contains_key(id)
    }

    /// Places box `id` with its top-left at the page point `to` instead of
    /// where the model has it: a box being dragged (style `preview_move`).
    #[cfg(test)]
    pub(crate) fn with_moved(self, id: &BoxId, to: [f32; 2]) -> Self {
        self.with_moves([(id, to)])
    }

    pub(super) fn with_moves<'b>(
        mut self,
        moves: impl IntoIterator<Item = (&'b BoxId, [f32; 2])>,
    ) -> Self {
        let mut changed = false;
        for (id, to) in moves {
            let Some(i) = self.index.box_index(id) else {
                continue;
            };
            let [_, _, w, h] = self.model.boxes[i].rect;
            let page = Rect::from_min_size(pos2(to[0], to[1]), vec2(w, h));
            self.rects[i] = self.t.rect_to_screen(page);
            self.fit_frames();
            changed = true;
        }
        if changed {
            self.lay_out_dots();
        }
        self
    }

    /// The union of what frame `i` carries on screen, when it's a frame
    /// that carries shown boxes.
    fn carried_rect(&self, i: usize) -> Option<Rect> {
        let b = &self.model.boxes[i];
        if b.display != Display::Frame {
            return None;
        }
        let mut u = Rect::NOTHING;
        for c in self.model.carries.get(&b.id)? {
            if let Some(j) = self
                .index
                .box_index(c)
                .filter(|&j| !self.model.boxes[j].hidden)
            {
                u = u.union(self.rects[j]);
            }
        }
        (u != Rect::NOTHING).then_some(u)
    }

    /// Refits every frame round what it carries, inner frames first (they
    /// come after their outer ones in the model).
    fn fit_frames(&mut self) {
        if self.frames_held {
            return;
        }
        for &(i, inset) in self.insets.iter().rev() {
            let Some(c) = self.carried_rect(i) else {
                continue;
            };
            self.rects[i] = Rect::from_min_max(
                pos2(c.left() - inset[0], c.top() - inset[1]),
                pos2(c.right() + inset[2], c.bottom() + inset[3]),
            );
        }
    }

    /// Keeps frames where the model has them while boxes move (NG-127b).
    pub(crate) fn with_frames_held(mut self, held: bool) -> Self {
        self.frames_held = held;
        self
    }

    pub(crate) fn model(&self) -> &'a CanvasModel {
        self.model
    }

    pub(crate) fn style(&self) -> &'a CanvasStyle {
        self.style
    }

    pub(crate) fn transform(&self) -> Transform {
        self.t
    }

    /// Each box with its rectangle on screen, in drawing order.
    pub(crate) fn boxes(&self) -> impl Iterator<Item = (&'a CanvasBox, Rect)> + '_ {
        self.model.boxes.iter().zip(self.rects.iter().copied())
    }

    /// Each shown wire with its curve.
    pub(crate) fn wire_curves(&self) -> impl Iterator<Item = (&'a Wire, [Pos2; 4])> + '_ {
        self.model
            .wires
            .iter()
            .filter_map(|w| Some((w, self.curve_of(w)?)))
    }

    /// A box's rectangle on screen.
    pub(crate) fn rect(&self, id: &BoxId) -> Option<Rect> {
        self.index.box_index(id).map(|i| self.rects[i])
    }

    pub(super) fn box_by_id(&self, id: &BoxId) -> Option<&'a CanvasBox> {
        self.index.box_index(id).map(|i| &self.model.boxes[i])
    }

    /// Where a port sits on screen: on an expanded box, its fixed side at
    /// its row; on a compact one, its first dot, else its fan dot.
    /// `None` when the box or the port is missing, or a compact box's
    /// port has no dot this frame.
    pub(crate) fn port_pos(&self, port: &PortRef) -> Option<Pos2> {
        self.port_dot(port).map(|d| d.pos)
    }

    /// A port's dot: its box's own first, else its fan dot.
    pub(crate) fn port_dot(&self, port: &PortRef) -> Option<&Dot> {
        self.dots.first_for_port(port)
    }

    /// The dot a wire from `port` to box `other` ends on: on a compact
    /// box, the one on the edge facing `other` (NG-77).
    fn end_dot(&self, port: &PortRef, from: &CanvasBox, other: &CanvasBox) -> Option<&Dot> {
        let want = dots::facing(
            port.side,
            from.page_rect().center(),
            other.page_rect().center(),
            self.style.orientation,
        );
        self.dots.wire_end(port, want)
    }

    fn visible(&self, id: &BoxId) -> bool {
        self.box_by_id(id).is_some_and(|b| !b.hidden)
    }

    /// The four control points of a wire's curve from `from` to `to`,
    /// leaving each port horizontally (SC-33).
    pub(crate) fn curve(&self, from: Pos2, to: Pos2) -> [Pos2; 4] {
        self.curve_between(from, Edge::Right, to, Edge::Left)
    }

    /// A wire's curve leaving `from` straight out of `from_edge` and
    /// arriving at `to` straight into `to_edge` (NG-130).
    pub(crate) fn curve_between(
        &self,
        from: Pos2,
        from_edge: Edge,
        to: Pos2,
        to_edge: Edge,
    ) -> [Pos2; 4] {
        let d = to - from;
        let along = |e: Edge| {
            let reach = if e.out().x != 0. {
                d.x.abs()
            } else {
                d.y.abs()
            };
            (reach * 0.5).max(self.style.wire_spread * self.zoom)
        };
        [
            from,
            from + from_edge.out() * along(from_edge),
            to + to_edge.out() * along(to_edge),
            to,
        ]
    }

    /// The curve of the wire `id`, when both ends exist and are shown.
    pub(crate) fn wire_curve(&self, id: &str) -> Option<[Pos2; 4]> {
        self.curve_of(self.model.wires.iter().find(|w| w.id == id)?)
    }

    /// A wire's curve, when both ends exist and are shown (a wire to a
    /// hidden box is drawn as a stub instead, NE-07).
    fn curve_of(&self, w: &Wire) -> Option<[Pos2; 4]> {
        let from_box = self.box_by_id(&w.from.node).filter(|b| !b.hidden)?;
        let to_box = self.box_by_id(&w.to.node).filter(|b| !b.hidden)?;
        let from = self.end_dot(&w.from, from_box, to_box)?;
        let to = self.end_dot(&w.to, to_box, from_box)?;
        Some(self.curve_between(from.pos, from.edge, to.pos, to.edge))
    }

    /// Where a stub is drawn and hit.
    pub(crate) fn stub_pos(&self, at: &PortRef) -> Option<Pos2> {
        let p = self.port_pos(at)?;
        Some(match self.style.stub {
            StubStyle::Ring => p,
            StubStyle::Tail { length } => {
                let dir = match at.side {
                    Side::Input => -1.,
                    Side::Output => 1.,
                };
                p + vec2(dir * length * self.zoom, 0.)
            }
        })
    }

    pub(super) fn stub(&self, at: &PortRef) -> Option<&'a Stub> {
        self.index.stub(at)
    }

    pub(super) fn stub_colour(&self, s: &Stub) -> Option<eframe::egui::Color32> {
        self.index.stub_colour(s)
    }

    /// Everything under `p`.
    pub(crate) fn hits(&self, p: Pos2) -> Hits {
        let port = self.port_at(p);
        Hits {
            stub: self.stub_at(p, port.as_ref()),
            port,
            node: self.box_at(p),
            wire: self.wire_at(p),
            label: self.bank_label_at(p),
            bank: self.bank_at(p),
        }
    }

    /// The bank name under `p` (NG-127e), on the topmost frame that has
    /// one there.
    pub(crate) fn bank_label_at(&self, p: Pos2) -> Option<LabelHit> {
        // Names aren't drawn (so can't be hit) when too small to read.
        let paint = &self.style.paint;
        let size = paint
            .label
            .at(self.zoom)
            .filter(|_| self.zoom >= paint.label_min_zoom)?;
        self.model
            .boxes
            .iter()
            .zip(&self.rects)
            .rev()
            .filter(|(b, _)| !b.hidden && b.banks.is_some())
            .flat_map(|(b, r)| super::paint_banks::labels(self, b, *r))
            .find(|l| l.hit.contains(p))
            .map(|l| LabelHit {
                port: l.port,
                row: l.hit,
                centre: l.at,
                size,
            })
    }

    /// The bank under `p` (NG-127e), on the innermost frame that has one
    /// there: the frame, and whether it's the input bank.
    pub(crate) fn bank_at(&self, p: Pos2) -> Option<(BoxId, bool)> {
        self.model
            .boxes
            .iter()
            .zip(&self.rects)
            .rev()
            .filter(|(b, _)| !b.hidden && b.banks.is_some())
            .find_map(|(b, r)| {
                (0..2)
                    .find(|&k| {
                        super::paint_banks::bank_rect(self, b, *r, k).is_some_and(|x| x.contains(p))
                    })
                    .map(|k| (b.id.clone(), k == 0))
            })
    }

    /// The box whose go-in mark (NG-81) is under `p`, when the topmost box
    /// there opens a level.
    pub(crate) fn go_in_at(&self, p: Pos2) -> Option<BoxId> {
        let id = self.box_at(p)?;
        let i = self.index.box_index(&id)?;
        let b = &self.model.boxes[i];
        (b.opens && go_in_mark(self.rects[i], b.header_h * self.zoom).contains(p)).then_some(id)
    }

    /// The topmost shown box containing `p`. A frame counts only by its
    /// title band: its inside is canvas, so a box or lasso can start
    /// there (Sylvain's QA, 2026-12-16).
    pub(crate) fn box_at(&self, p: Pos2) -> Option<BoxId> {
        self.model
            .boxes
            .iter()
            .zip(&self.rects)
            .rev()
            .find(|(b, r)| {
                let hit = if b.display == Display::Frame {
                    Rect::from_min_size(r.min, vec2(r.width(), b.header_h * self.zoom))
                } else {
                    **r
                };
                !b.hidden && hit.contains(p)
            })
            .map(|(b, _)| b.id.clone())
    }

    /// The port of a shown box under `p`, within its side's hit radius:
    /// with `PortPick::Nearest` the nearest (the later one on a tie), with
    /// `PortPick::OutputsFirst` the first output, else the first input,
    /// with `PortPick::LastInReach` the last in box and port order.
    pub(crate) fn port_at(&self, p: Pos2) -> Option<PortRef> {
        self.pick_port(p, |_| true)
    }

    /// The port a wire let go at `p` lands on: `port_at` among the ports
    /// that don't ignore drops (D2), so an output beside an input doesn't
    /// hide it.
    pub(crate) fn drop_port_at(&self, p: Pos2) -> Option<PortRef> {
        self.pick_port(p, |port| !port.drops_ignored)
    }

    fn pick_port(&self, p: Pos2, keep: impl Fn(&Port) -> bool) -> Option<PortRef> {
        let near = || self.ports_near(p).filter(|(_, _, port)| keep(port));
        match self.style.port_pick {
            PortPick::Nearest => near()
                .map(|(d, r, _)| (d, r))
                .fold(None, |best: Option<(f32, PortRef)>, (d, r)| match best {
                    Some((bd, _)) if d > bd => best,
                    _ => Some((d, r)),
                })
                .map(|(_, r)| r),
            PortPick::OutputsFirst => {
                let first = |side| near().find(|(_, r, _)| r.side == side);
                first(Side::Output)
                    .or_else(|| first(Side::Input))
                    .map(|(_, r, _)| r)
            }
            PortPick::LastInReach => near().last().map(|(_, r, _)| r),
        }
    }

    /// Every dot of a shown box within its side's hit radius of `p`,
    /// with its distance: the boxes' own dots in box and port order, then
    /// fan dots (which win a `LastInReach` pick over a dot they cover).
    fn ports_near(&self, p: Pos2) -> impl Iterator<Item = (f32, PortRef, &'a Port)> + '_ {
        self.dots().iter().filter_map(move |dot| {
            let radius = match dot.port.side {
                Side::Input => self.style.input_hit,
                Side::Output => self.style.output_hit,
            }
            .at(self.zoom);
            let d = dot.pos.distance(p);
            if d < radius {
                let port = self
                    .box_by_id(&dot.port.node)?
                    .port(&dot.port.port, dot.port.side)?;
                Some((d, dot.port.clone(), port))
            } else {
                None
            }
        })
    }

    /// A ring belongs to the port that won the hit. A tail has its own target.
    fn stub_at(&self, p: Pos2, port: Option<&PortRef>) -> Option<String> {
        if self.style.stub == StubStyle::Ring {
            let port = port?;
            return self.stub(port).map(|stub| stub.id.clone());
        }
        let radius = self.style.stub_hit.at(self.zoom);
        self.model
            .stubs
            .iter()
            .filter(|s| self.visible(&s.at.node))
            .find(|s| self.stub_pos(&s.at).is_some_and(|q| q.distance(p) < radius))
            .map(|s| s.id.clone())
    }

    /// The nearest wire whose curve passes within the style's distance,
    /// among those that don't ignore the pointer.
    pub(crate) fn wire_at(&self, p: Pos2) -> Option<String> {
        let mut best: Option<(f32, &str)> = None;
        for w in self.model.wires.iter().filter(|w| !w.ignores_pointer) {
            let Some(pts) = self.curve_of(w) else {
                continue;
            };
            let d = match self.style.wire_pick {
                WirePick::Segments => wire_distance(pts, p),
                WirePick::Samples => wire_distance_to_samples(pts, p),
            };
            if d < self.style.wire_hit && best.is_none_or(|(bd, _)| d < bd) {
                best = Some((d, &w.id));
            }
        }
        best.map(|(_, id)| id.to_owned())
    }
}

/// How big the go-in mark is next to its header's height (NG-81).
const GO_IN_SHARE: f32 = 0.7;

/// The go-in mark's square at the right end of a box's header (screen
/// rect `r`, header `header_h` points high), NG-81.
pub(crate) fn go_in_mark(r: Rect, header_h: f32) -> Rect {
    let side = header_h * GO_IN_SHARE;
    let centre = pos2(r.right() - header_h / 2., r.top() + header_h / 2.);
    Rect::from_center_size(centre, vec2(side, side))
}
