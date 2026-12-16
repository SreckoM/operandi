//! The canvas options the rig Schematic needs (One Schematic step 4, gaps
//! G2-G8 in its plan): each is off by default, so the Node Material graph
//! and the Node View board don't change, and each is tested on and off.
use super::canvas::{CanvasInput, show};
use super::events::CanvasEvent;
use super::geometry::{ScreenGeometry, wire_distance, wire_distance_to_samples};
use super::geometry_tests::{node, pair, port, wire};
use super::gesture::{CanvasState, PointerFrame, StepInput};
use super::gesture_tests::{accepts, editable};
use super::model::{CanvasModel, PortRef, Side, Stub};
use super::nav::{CanvasNav, NavKind, SimpleNav};
use super::style::{CanvasStyle, PanAnchor, PortPick, StubRing, TitleAt, WirePick, WireWidth};
use super::view::{CanvasView, Transform};
use eframe::egui::epaint::{ClippedShape, Shape};
use eframe::egui::{
    self, CentralPanel, Color32, Context, Frame, Modifiers, PointerButton, Pos2, Rect, Vec2, pos2,
    vec2,
};

const PANEL: Rect = Rect::from_min_max(Pos2::ZERO, pos2(800., 600.));

/// Page coordinates equal screen coordinates.
fn unit() -> Transform {
    CanvasView::default().transform(PANEL, PanAnchor::Panel { inset: [0., 0.] })
}

/// A navigation whose primary drags are all `Claim` (the Schematic's Roll
/// binding).
struct ClaimPrimary;

impl CanvasNav for ClaimPrimary {
    fn drag_kind(&self, button: PointerButton, _mods: Modifiers) -> Option<NavKind> {
        (button == PointerButton::Primary).then_some(NavKind::Claim)
    }

    fn wheel_factor(&self, _scroll_y: f32, _pinch: f32) -> f32 {
        1.
    }

    fn drag_zoom_factor(&self, _delta: Vec2) -> f32 {
        1.
    }
}

/// One primary drag on `editable()` from inside box `a`: every event and
/// how far the view panned and zoomed.
fn drag_on_a(nav: &dyn CanvasNav) -> (Vec<CanvasEvent>, Vec2, f32) {
    let model = editable();
    let style = CanvasStyle::default();
    let mut state = CanvasState::default();
    let mut view = CanvasView::default();
    let cx = StepInput {
        fan: &super::gesture::NO_FAN,
        model: &model,
        style: &style,
        nav,
        accepts: &accepts,
        tool: None,
        panel: PANEL,
    };
    let (from, to) = (pos2(40., 40.), pos2(90., 70.));
    let frame = |pos: Pos2, delta: Vec2| PointerFrame {
        pos: Some(pos),
        hovered: true,
        press_origin: Some(from),
        dragging: true,
        delta,
        ..PointerFrame::default()
    };
    let start = PointerFrame {
        drag_started: Some(PointerButton::Primary),
        ..frame(from + vec2(7., 0.), vec2(7., 0.))
    };
    let mut events = state.step(&mut view, &cx, &start);
    events.extend(state.step(&mut view, &cx, &frame(to, to - from)));
    let end = PointerFrame {
        dragging: false,
        drag_stopped: true,
        ..frame(to, Vec2::ZERO)
    };
    events.extend(state.step(&mut view, &cx, &end));
    (events, view.pan, view.zoom)
}

#[test]
fn a_claimed_drag_neither_moves_the_box_nor_pans() {
    let (events, pan, zoom) = drag_on_a(&ClaimPrimary);
    assert!(events.is_empty(), "{events:?}");
    assert_eq!((pan, zoom), (Vec2::ZERO, 1.));
    // Without the claim the same drag moves the box.
    let (events, _, _) = drag_on_a(&SimpleNav);
    assert!(
        events
            .iter()
            .any(|e| matches!(e, CanvasEvent::MoveStarted { .. })),
        "{events:?}"
    );
}

#[test]
fn a_clamped_wire_width_scales_between_its_limits() {
    let w = WireWidth::Clamped {
        base: 1.5,
        min: 0.6,
        max: 2.5,
    };
    assert_eq!([w.at(0.1), w.at(1.), w.at(4.)], [0.6, 1.5, 2.5]);
    // Scaled has no top: it keeps growing.
    let scaled = WireWidth::Scaled {
        base: 1.5,
        min: 0.6,
    };
    assert_eq!(scaled.at(4.), 6.);
}

/// One box with two outputs 4 units apart, both within a 7-point reach
/// of a point 1 unit below the first.
fn two_close_outputs() -> (CanvasModel, Pos2) {
    let model = CanvasModel {
        boxes: vec![node(
            "a",
            [0., 0., 100., 60.],
            vec![
                port("first", Side::Output, 20.),
                port("second", Side::Output, 24.),
            ],
        )],
        ..CanvasModel::default()
    };
    (model, pos2(100., 21.))
}

#[test]
fn last_in_reach_picks_the_later_port_even_when_farther() {
    let (model, p) = two_close_outputs();
    let pick = |port_pick| {
        let style = CanvasStyle {
            port_pick,
            ..CanvasStyle::default()
        };
        let t = unit();
        let geo = ScreenGeometry::new(&model, &style, &t);
        geo.port_at(p).map(|r| r.port)
    };
    assert_eq!(pick(PortPick::Nearest).as_deref(), Some("first"));
    assert_eq!(pick(PortPick::LastInReach).as_deref(), Some("second"));
}

/// A long straight wire from (0, 0) to (1600, 0), its handles on the line.
const LONG: [Pos2; 4] = [
    pos2(0., 0.),
    pos2(400., 0.),
    pos2(1200., 0.),
    pos2(1600., 0.),
];

#[test]
fn sample_distance_only_counts_the_sample_points() {
    // Between the first two samples, on the line itself.
    let between = pos2(20., 0.);
    assert_eq!(wire_distance(LONG, between), 0.);
    assert!(wire_distance_to_samples(LONG, between) > 6.);
    // On a sample point both agree.
    assert_eq!(wire_distance_to_samples(LONG, pos2(0., 3.)), 3.);
}

#[test]
fn wire_pick_samples_misses_between_far_samples_where_segments_hit() {
    let mut model = pair();
    // Stretch the wire: b far to the right on a's row.
    model.boxes[1].rect = [3000., 0., 100., 60.];
    let between = pos2(130., 30.);
    let hit = |wire_pick| {
        let style = CanvasStyle {
            wire_pick,
            ..CanvasStyle::default()
        };
        let t = unit();
        ScreenGeometry::new(&model, &style, &t).wire_at(between)
    };
    assert_eq!(hit(WirePick::Segments).as_deref(), Some("w"));
    assert_eq!(hit(WirePick::Samples), None);
}

#[test]
fn a_wire_that_ignores_the_pointer_is_never_picked() {
    let mut model = pair();
    model.wires.push(wire("kit", ("a", "out"), ("b", "in")));
    model.wires[0].ignores_pointer = true;
    let style = CanvasStyle::default();
    let t = unit();
    let geo = ScreenGeometry::new(&model, &style, &t);
    let on_wire = geo.wire_curve("w").expect("shown")[0] + vec2(1., 0.);
    // The pickable twin underneath is found instead.
    assert_eq!(geo.wire_at(on_wire).as_deref(), Some("kit"));
    model.wires.truncate(1);
    let geo = ScreenGeometry::new(&model, &style, &t);
    assert_eq!(geo.wire_at(on_wire), None);
}

/// One frame of `model` drawn with `style` at `zoom`; the shapes in paint
/// order.
fn painted(model: &CanvasModel, style: &CanvasStyle, zoom: f32) -> Vec<Shape> {
    let ctx = Context::default();
    let mut state = CanvasState::default();
    let mut view = CanvasView {
        zoom,
        ..CanvasView::default()
    };
    let raw = egui::RawInput {
        screen_rect: Some(PANEL),
        ..Default::default()
    };
    let out = ctx.run(raw, |ctx| {
        CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
            let input = CanvasInput {
                model,
                style,
                nav: &SimpleNav,
                accepts: &accepts,
                tool: None,
                outside_wire: None,
            };
            show(ui, &mut state, &mut view, &input);
        });
    });
    let mut shapes = vec![];
    for ClippedShape { shape, .. } in out.shapes {
        flatten(shape, &mut shapes);
    }
    shapes
}

fn flatten(shape: Shape, out: &mut Vec<Shape>) {
    match shape {
        Shape::Vec(v) => v.into_iter().for_each(|s| flatten(s, out)),
        Shape::Noop => {}
        s => out.push(s),
    }
}

#[test]
fn a_top_left_title_sits_at_the_corner_plus_its_inset_times_the_zoom() {
    let mut model = pair();
    model.boxes[0].title = "Math".into();
    let mut style = CanvasStyle::default();
    style.paint.title_at = TitleAt::TopLeft { inset: [6., 4.] };
    let title_pos = |style: &CanvasStyle| {
        painted(&model, style, 2.).iter().find_map(|s| match s {
            Shape::Text(t) if t.galley.text() == "Math" => Some(t.pos),
            _ => None,
        })
    };
    let t = CanvasView {
        zoom: 2.,
        ..CanvasView::default()
    }
    .transform(PANEL, style.anchor);
    let corner = t.to_screen(pos2(0., 0.));
    assert_eq!(title_pos(&style), Some(corner + vec2(12., 8.)));
    // The default centres it on the header band instead.
    assert_ne!(
        title_pos(&CanvasStyle::default()),
        Some(corner + vec2(12., 8.))
    );
}

#[test]
fn a_ring_around_its_port_is_drawn_after_the_box_and_just_before_the_dot() {
    let mut model = pair();
    let fill = Color32::from_rgb(9, 9, 9);
    let dot = Color32::from_rgb(200, 100, 0);
    model.boxes[0].look.fill = fill;
    model.boxes[0].ports[0].colour = dot;
    model.wires.clear();
    model.stubs.push(Stub {
        id: "far".into(),
        at: PortRef::new("a", "out", Side::Output),
    });
    let mut style = CanvasStyle::default();
    style.paint.stub_ring = StubRing::AroundPort { extra: 2. };
    let shapes = painted(&model, &style, 1.);
    let fill_at = shapes
        .iter()
        .position(|s| matches!(s, Shape::Rect(r) if r.fill == fill))
        .expect("box fill");
    let dot_at = shapes
        .iter()
        .position(|s| matches!(s, Shape::Circle(c) if c.fill == dot))
        .expect("port dot");
    let Shape::Circle(ring) = &shapes[dot_at - 1] else {
        panic!("{:?}", shapes[dot_at - 1]);
    };
    let port_radius = style.paint.port_radius.max(style.paint.port_min);
    assert!(fill_at < dot_at - 1);
    assert_eq!(ring.radius, port_radius + 2.);
    assert_eq!(ring.fill, Color32::TRANSPARENT);
    // With a fixed ring the stub is drawn before every box instead.
    style.paint.stub_ring = StubRing::Fixed(5.);
    let shapes = painted(&model, &style, 1.);
    let ring_at = shapes
        .iter()
        .position(|s| matches!(s, Shape::Circle(c) if c.radius == 5.))
        .expect("fixed ring");
    let fill_at = shapes
        .iter()
        .position(|s| matches!(s, Shape::Rect(r) if r.fill == fill))
        .expect("box fill");
    assert!(ring_at < fill_at);
}
