//! What the shared node canvas draws for each paint option, checked on
//! the shapes `paint` hands egui: the drawing order, the wire being drawn,
//! stubs, port dots, badges and selection. Tests only; nothing here
//! changes what any editor draws.
use super::dots::Edge;
use super::geometry::{ScreenGeometry, go_in_mark};
use super::geometry_tests::{node, pair, port, wire};
use super::model::{BoxId, CanvasModel, PortRef, Side, Stub};
use super::paint::{Overlay, paint};
use super::style::{CanvasStyle, StubColour, StubRing, StubStyle, WireWidth};
use super::view::CanvasView;
use eframe::egui::epaint::{ClippedShape, ColorMode, Shape};
use eframe::egui::{self, CentralPanel, Color32, Context, Frame, Pos2, Rect, pos2, vec2};

const PANEL: Rect = Rect::from_min_max(Pos2::ZERO, pos2(800., 600.));
/// A colour nothing else in these tests uses, to find one shape.
const MARK: Color32 = Color32::from_rgb(1, 2, 3);
/// The wire colour of `pair()`'s wire in these tests.
const WIRE: Color32 = Color32::from_rgb(10, 200, 30);

/// `model` drawn once by `paint` at `zoom` with `overlay`: the shapes in
/// paint order, and the boxes `after_box` was called with, in order.
fn painted(
    model: &CanvasModel,
    style: &CanvasStyle,
    overlay: &Overlay,
    zoom: f32,
) -> (Vec<Shape>, Vec<BoxId>) {
    let ctx = Context::default();
    let view = CanvasView {
        zoom,
        ..CanvasView::default()
    };
    let mut after = vec![];
    let raw = egui::RawInput {
        screen_rect: Some(PANEL),
        ..Default::default()
    };
    let out = ctx.run(raw, |ctx| {
        CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
            let t = view.transform(PANEL, style.anchor);
            let geo = ScreenGeometry::new(model, style, &t);
            let painter = ui.painter_at(PANEL);
            paint(&painter, &geo, style, overlay, &mut |b, _| {
                after.push(b.id.clone());
            });
        });
    });
    let mut shapes = vec![];
    for ClippedShape { shape, .. } in out.shapes {
        flatten(shape, &mut shapes);
    }
    (shapes, after)
}

fn flatten(shape: Shape, out: &mut Vec<Shape>) {
    match shape {
        Shape::Vec(v) => v.into_iter().for_each(|s| flatten(s, out)),
        Shape::Noop => {}
        s => out.push(s),
    }
}

fn shapes(model: &CanvasModel, style: &CanvasStyle, zoom: f32) -> Vec<Shape> {
    painted(model, style, &Overlay::None, zoom).0
}

/// The colour and width of every bezier drawn, in order.
fn curves(shapes: &[Shape]) -> Vec<(Color32, f32)> {
    shapes
        .iter()
        .filter_map(|s| match s {
            Shape::CubicBezier(c) => match c.stroke.color {
                ColorMode::Solid(colour) => Some((colour, c.stroke.width)),
                _ => None,
            },
            _ => None,
        })
        .collect()
}

/// `pair()` with a coloured wire and coloured boxes.
fn coloured_pair() -> CanvasModel {
    let mut m = pair();
    m.wires[0].colour = WIRE;
    for b in &mut m.boxes {
        b.look.fill = Color32::from_gray(50);
    }
    m
}

/// The index of the first shape `is` accepts.
fn first(shapes: &[Shape], is: impl Fn(&Shape) -> bool) -> usize {
    shapes.iter().position(is).expect("the shape is drawn")
}

fn is_box_fill(s: &Shape) -> bool {
    matches!(s, Shape::Rect(r) if r.fill == Color32::from_gray(50))
}

/// A wire being drawn from `a.out` towards the empty middle of the panel.
fn drawing() -> Overlay {
    Overlay::Wire {
        from: pos2(100., 30.),
        side: Side::Output,
        edge: Edge::Right,
        to: pos2(400., 400.),
        refused: false,
    }
}

#[test]
fn the_background_wires_and_boxes_come_in_that_order() {
    let model = coloured_pair();
    let mut style = CanvasStyle::default();
    style.paint.background = Some(MARK);
    let s = shapes(&model, &style, 1.);
    let bg = first(&s, |s| matches!(s, Shape::Rect(r) if r.fill == MARK));
    let wire = first(&s, |s| matches!(s, Shape::CubicBezier(_)));
    let fill = first(&s, is_box_fill);
    assert!(bg < wire && wire < fill, "{bg} {wire} {fill}");
    // No background leaves the panel's own.
    style.paint.background = None;
    let s = shapes(&model, &style, 1.);
    assert!(
        !s.iter()
            .any(|s| matches!(s, Shape::Rect(r) if r.fill == MARK))
    );
}

#[test]
fn after_box_runs_once_per_shown_box_in_drawing_order() {
    let mut model = coloured_pair();
    model.boxes.push(node("c", [500., 0., 50., 50.], vec![]));
    model.boxes[1].hidden = true;
    let (_, after) = painted(&model, &CanvasStyle::default(), &Overlay::None, 1.);
    assert_eq!(after, [BoxId::new("a"), BoxId::new("c")]);
}

#[test]
fn the_wire_being_drawn_goes_on_top_unless_the_style_puts_it_under() {
    let model = coloured_pair();
    let mut style = CanvasStyle::default();
    let accent = style.paint.accent;
    let order = |style: &CanvasStyle| {
        let (s, _) = painted(&model, style, &drawing(), 1.);
        let dragged = first(
            &s,
            |s| matches!(s, Shape::CubicBezier(c) if c.stroke.color == ColorMode::Solid(accent)),
        );
        let wire = first(
            &s,
            |s| matches!(s, Shape::CubicBezier(c) if c.stroke.color == ColorMode::Solid(WIRE)),
        );
        let fill = first(&s, is_box_fill);
        (dragged, wire, fill)
    };
    let (dragged, wire, fill) = order(&style);
    assert!(wire < fill && fill < dragged, "on top by default");
    style.paint.drag_under = true;
    let (dragged, wire, fill) = order(&style);
    assert!(dragged < wire && wire < fill, "under the wires and boxes");
}

#[test]
fn the_wire_being_drawn_is_a_curve_or_a_line_in_its_own_width_and_colour() {
    let model = CanvasModel::default();
    let mut style = CanvasStyle::default();
    let (s, _) = painted(&model, &style, &drawing(), 2.);
    assert_eq!(curves(&s), [(style.paint.accent, 2.)], "the wire's width");
    let refused = Overlay::Wire {
        from: pos2(100., 30.),
        side: Side::Output,
        edge: Edge::Right,
        to: pos2(400., 400.),
        refused: true,
    };
    let (s, _) = painted(&model, &style, &refused, 2.);
    assert_eq!(curves(&s), [(style.paint.refused, 2.)], "refused colour");
    style.paint.drag_width = Some(WireWidth::Scaled { base: 3., min: 1. });
    let (s, _) = painted(&model, &style, &drawing(), 2.);
    assert_eq!(curves(&s), [(style.paint.accent, 6.)], "its own width");
    style.paint.drag_curve = false;
    let (s, _) = painted(&model, &style, &drawing(), 2.);
    assert!(curves(&s).is_empty());
    let line = s.iter().find_map(|s| match s {
        Shape::LineSegment { points, stroke } => Some((*points, stroke.width)),
        _ => None,
    });
    assert_eq!(line, Some(([pos2(100., 30.), pos2(400., 400.)], 6.)));
}

#[test]
fn a_wire_drawn_from_an_input_curves_as_if_it_ended_there() {
    let model = CanvasModel::default();
    let style = CanvasStyle::default();
    let (from, to) = (pos2(300., 130.), pos2(100., 30.));
    let overlay = Overlay::Wire {
        from,
        side: Side::Input,
        edge: Edge::Left,
        to,
        refused: false,
    };
    let (s, _) = painted(&model, &style, &overlay, 1.);
    let pts = s.iter().find_map(|s| match s {
        Shape::CubicBezier(c) => Some(c.points),
        _ => None,
    });
    // The curve runs from the pointer to the input, leaving each end
    // horizontally (SC-33).
    let pts = pts.expect("a curve");
    assert_eq!((pts[0], pts[3]), (to, from));
    assert!(pts[1].x > pts[0].x && pts[2].x < pts[3].x);
}

#[test]
fn box_zoom_draws_its_rectangle_in_the_accent() {
    let style = CanvasStyle::default();
    let r = Rect::from_min_max(pos2(10., 20.), pos2(110., 90.));
    let (s, _) = painted(&CanvasModel::default(), &style, &Overlay::BoxZoom(r), 1.);
    let drawn = s.iter().any(|s| {
        matches!(s, Shape::Rect(shape)
            if shape.rect == r && shape.stroke.color == style.paint.accent
                && shape.fill == Color32::TRANSPARENT)
    });
    assert!(drawn, "{s:?}");
}

#[test]
fn a_selected_wire_and_box_are_drawn_wider_in_the_accent() {
    let mut model = coloured_pair();
    let style = CanvasStyle::default();
    let accent = style.paint.accent;
    assert_eq!(curves(&shapes(&model, &style, 1.)), [(WIRE, 2.)]);
    model.wires[0].selected = true;
    model.boxes[0].selected = true;
    let s = shapes(&model, &style, 1.);
    assert_eq!(curves(&s), [(accent, 3.)]);
    let outlines: Vec<f32> = s
        .iter()
        .filter_map(|s| match s {
            Shape::Rect(r) if r.stroke.color == accent => Some(r.stroke.width),
            _ => None,
        })
        .collect();
    assert_eq!(outlines, [2.], "only box a's outline");
}

/// `a.out` with a stub naming box `b`, which is hidden.
fn stub_on_a() -> CanvasModel {
    let mut m = coloured_pair();
    m.boxes[1].hidden = true;
    m.stubs.push(Stub {
        id: "b".into(),
        at: PortRef::new("a", "out", Side::Output),
    });
    m
}

/// The rings drawn: circles with a stroke and no fill (a port dot of the
/// default, transparent colour has no stroke).
fn rings(shapes: &[Shape]) -> Vec<(Pos2, f32, Color32)> {
    shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Circle(c) if c.fill == Color32::TRANSPARENT && c.stroke.width > 0. => {
                Some((c.center, c.radius, c.stroke.color))
            }
            _ => None,
        })
        .collect()
}

#[test]
fn a_stub_takes_the_styles_colour_or_its_wires() {
    let model = stub_on_a();
    let mut style = CanvasStyle::default();
    let stub = style.paint.stub;
    assert_eq!(
        rings(&shapes(&model, &style, 1.)),
        [(pos2(100., 30.), 5., stub)]
    );
    style.paint.stub_colour = StubColour::Wire;
    assert_eq!(
        rings(&shapes(&model, &style, 1.)),
        [(pos2(100., 30.), 5., WIRE)]
    );
    // A stub with no wire to the box it names keeps the style's colour.
    let mut lonely = model;
    lonely.wires.clear();
    assert_eq!(
        rings(&shapes(&lonely, &style, 1.)),
        [(pos2(100., 30.), 5., stub)]
    );
}

#[test]
fn a_scaled_stub_ring_and_its_dot_grow_with_the_zoom() {
    let model = stub_on_a();
    let mut style = CanvasStyle::default();
    style.paint.stub_ring = StubRing::Scaled {
        radius: 4.,
        dot: 1.5,
    };
    let s = shapes(&model, &style, 2.);
    let at = pos2(200., 60.);
    assert_eq!(rings(&s), [(at, 8., style.paint.stub)]);
    let dot = s.iter().any(|s| {
        matches!(s, Shape::Circle(c) if c.center == at && c.radius == 3. && c.fill == style.paint.stub)
    });
    assert!(dot, "a filled dot of 1.5 units at zoom 2");
}

#[test]
fn a_tail_stub_draws_a_line_out_of_its_port_to_its_ring() {
    let model = stub_on_a();
    let style = CanvasStyle {
        stub: StubStyle::Tail { length: 20. },
        ..CanvasStyle::default()
    };
    let s = shapes(&model, &style, 1.);
    let tail = s.iter().find_map(|s| match s {
        Shape::LineSegment { points, .. } => Some(*points),
        _ => None,
    });
    assert_eq!(tail, Some([pos2(100., 30.), pos2(120., 30.)]));
    // One ring, at the tail's end and no longer at the port.
    assert_eq!(rings(&s), [(pos2(120., 30.), 5., style.paint.stub)]);
}

#[test]
fn a_stub_on_a_hidden_box_is_not_drawn() {
    let mut model = stub_on_a();
    model.boxes[0].hidden = true;
    assert!(rings(&shapes(&model, &CanvasStyle::default(), 1.)).is_empty());
}

/// The centre and radius of each filled port dot of colour `MARK`. The
/// centre ties each radius to its port, so swapped ports can't pass on
/// radii alone (independent review, 2026-12-16).
fn dots(shapes: &[Shape]) -> Vec<(Pos2, f32)> {
    shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Circle(c) if c.fill == MARK => Some((c.center, c.radius)),
            _ => None,
        })
        .collect()
}

#[test]
fn output_dots_take_their_own_radius_and_every_dot_keeps_its_minimum() {
    let mut model = CanvasModel {
        boxes: vec![node(
            "a",
            [0., 0., 100., 60.],
            vec![port("in", Side::Input, 20.), port("out", Side::Output, 40.)],
        )],
        ..CanvasModel::default()
    };
    for p in &mut model.boxes[0].ports {
        p.colour = MARK;
    }
    // The input on the left edge at its offset, the output on the right.
    let (input, output) = (pos2(0., 20.), pos2(100., 40.));
    let mut style = CanvasStyle::default();
    assert_eq!(
        dots(&shapes(&model, &style, 1.)),
        [(input, 4.), (output, 4.)]
    );
    style.paint.output_radius = Some(6.);
    assert_eq!(
        dots(&shapes(&model, &style, 1.)),
        [(input, 4.), (output, 6.)]
    );
    let twice = |p: Pos2| pos2(p.x * 2., p.y * 2.);
    assert_eq!(
        dots(&shapes(&model, &style, 2.)),
        [(twice(input), 8.), (twice(output), 12.)]
    );
    // At a tenth both fall to the 2-point floor.
    let tenth = |p: Pos2| pos2(p.x * 0.1, p.y * 0.1);
    assert_eq!(
        dots(&shapes(&model, &style, 0.1)),
        [(tenth(input), 2.), (tenth(output), 2.)]
    );
}

#[test]
fn port_labels_are_left_out_below_their_zoom_even_when_big_enough() {
    let mut model = CanvasModel {
        boxes: vec![node(
            "a",
            [0., 0., 100., 60.],
            vec![port("in", Side::Input, 20.)],
        )],
        ..CanvasModel::default()
    };
    model.boxes[0].ports[0].label = Some("Colour".into());
    let mut style = CanvasStyle::default();
    let labelled = |style: &CanvasStyle, zoom| {
        shapes(&model, style, zoom)
            .iter()
            .any(|s| matches!(s, Shape::Text(t) if t.galley.text() == "Colour"))
    };
    assert!(labelled(&style, 1.));
    style.paint.label_min_zoom = 1.5;
    assert!(!labelled(&style, 1.), "12 points, but under the zoom");
    assert!(labelled(&style, 1.5));
}

#[test]
fn a_locked_box_draws_a_padlock_in_its_text_colour_at_the_header_end() {
    let mut model = CanvasModel {
        boxes: vec![node("a", [0., 0., 100., 60.], vec![])],
        ..CanvasModel::default()
    };
    model.boxes[0].header_h = 20.;
    model.boxes[0].look.text = MARK;
    let style = CanvasStyle::default();
    let lock_body = |s: &[Shape]| {
        s.iter()
            .filter(|s| matches!(s, Shape::Rect(r) if r.fill == MARK))
            .count()
    };
    assert_eq!(lock_body(&shapes(&model, &style, 1.)), 0);
    model.boxes[0].look.locked = true;
    let s = shapes(&model, &style, 1.);
    assert_eq!(lock_body(&s), 1);
    let body = s
        .iter()
        .find_map(|s| match s {
            Shape::Rect(r) if r.fill == MARK => Some(r.rect),
            _ => None,
        })
        .expect("a body");
    // Inside the header band's right end.
    assert!(body.right() <= 100. && body.left() > 50., "{body:?}");
    assert!(body.top() >= 0. && body.bottom() <= 20., "{body:?}");
}

#[test]
fn only_a_box_that_opens_a_level_draws_the_go_in_mark() {
    let mut model = CanvasModel {
        boxes: vec![node("a", [10., 10., 120., 60.], vec![])],
        ..CanvasModel::default()
    };
    model.boxes[0].header_h = 20.;
    model.boxes[0].look.text = MARK;
    let style = CanvasStyle::default();
    let marks = |s: &[Shape], zoom: f32| {
        let want = go_in_mark(
            Rect::from_min_size(pos2(10., 10.), vec2(120., 60.)) * zoom,
            20. * zoom,
        );
        s.iter()
            .filter(|s| matches!(s, Shape::Rect(r) if r.rect == want && r.stroke.color == MARK))
            .count()
    };
    assert_eq!(marks(&shapes(&model, &style, 1.), 1.), 0);
    model.boxes[0].opens = true;
    assert_eq!(marks(&shapes(&model, &style, 1.), 1.), 1);
    assert_eq!(
        marks(&shapes(&model, &style, 2.), 2.),
        1,
        "scales with zoom"
    );
}

#[test]
fn a_wire_to_a_missing_port_draws_nothing_and_the_rest_still_draws() {
    let mut model = coloured_pair();
    model.wires.push(wire("ghost", ("a", "nope"), ("b", "in")));
    let s = shapes(&model, &CanvasStyle::default(), 1.);
    assert_eq!(curves(&s), [(WIRE, 2.)]);
}
