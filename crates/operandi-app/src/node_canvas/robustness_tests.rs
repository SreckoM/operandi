//! The shared node canvas under awkward input: overlapping boxes, models
//! with missing or duplicated parts, gestures interrupted in odd ways,
//! the zoom at its limits, and large synthetic graphs. Every model here is
//! made up for the test.
use super::canvas::{CanvasInput, show};
use super::events::{CancelReason, CanvasEvent, MoveEnd};
use super::geometry::{Primary, ScreenGeometry};
use super::geometry_tests::{node, pair, port, wire};
use super::gesture::{CanvasState, PointerFrame, StepInput};
use super::gesture_tests::{accepts, editable};
use super::model::{BoxId, CanvasModel, PortDrag, PortRef, Side, Stub};
use super::nav::{CanvasNav, NavKind, SimpleNav};
use super::style::CanvasStyle;
use super::view::CanvasView;
use eframe::egui::{
    self, CentralPanel, Context, Event, Frame, Modifiers, PointerButton, Pos2, Rect, Vec2, pos2,
    vec2,
};

fn panel() -> Rect {
    Rect::from_min_size(Pos2::ZERO, vec2(800., 600.))
}

/// One canvas stepped frame by frame without egui.
struct Rig {
    model: CanvasModel,
    style: CanvasStyle,
    state: CanvasState,
    view: CanvasView,
    events: Vec<CanvasEvent>,
}

impl Rig {
    fn new(model: CanvasModel) -> Self {
        Self {
            model,
            style: CanvasStyle::default(),
            state: CanvasState::default(),
            view: CanvasView::default(),
            events: vec![],
        }
    }

    fn step(&mut self, f: PointerFrame) {
        let cx = StepInput {
            fan: &super::gesture::NO_FAN,
            model: &self.model,
            style: &self.style,
            nav: &SimpleNav,
            accepts: &accepts,
            tool: None,
            panel: panel(),
        };
        let events = self.state.step(&mut self.view, &cx, &f);
        self.events.extend(events);
    }

    fn start(&mut self, button: PointerButton, from: Pos2, at: Pos2) {
        self.step(PointerFrame {
            press_origin: Some(from),
            drag_started: Some(button),
            dragging: true,
            delta: at - from,
            ..over(at)
        });
    }

    fn drag_to(&mut self, from: Pos2, to: Pos2) {
        self.step(PointerFrame {
            press_origin: Some(from),
            dragging: true,
            delta: to - from,
            ..over(to)
        });
    }

    fn release(&mut self, at: Pos2) {
        self.step(PointerFrame {
            drag_stopped: true,
            ..over(at)
        });
    }

    fn view_is_finite(&self) -> bool {
        self.view.pan.x.is_finite() && self.view.pan.y.is_finite() && self.view.zoom.is_finite()
    }

    /// Starts, ends and the ids they name, in order.
    fn move_log(&self) -> Vec<String> {
        self.events
            .iter()
            .filter_map(|e| match e {
                CanvasEvent::MoveStarted { id, .. } => Some(format!("start {}", id.0)),
                CanvasEvent::MoveEnded { id, end, .. } => Some(format!("end {} {end:?}", id.0)),
                _ => None,
            })
            .collect()
    }
}

fn over(p: Pos2) -> PointerFrame {
    PointerFrame {
        pos: Some(p),
        hovered: true,
        ..PointerFrame::default()
    }
}

fn hits_at(model: &CanvasModel, view: CanvasView, p: Pos2) -> super::geometry::Hits {
    let style = CanvasStyle::default();
    let t = view.transform(panel(), style.anchor);
    ScreenGeometry::new(model, &style, &t).hits(p)
}

// -- Overlapping boxes ----------------------------------------------------

/// Three movable boxes stacked over one another, `top` drawn last.
fn stack() -> CanvasModel {
    let mut m = CanvasModel {
        boxes: vec![
            node(
                "bottom",
                [0., 0., 200., 100.],
                vec![port("out", Side::Output, 50.)],
            ),
            node("middle", [50., 20., 200., 100.], vec![]),
            node("top", [100., 40., 200., 100.], vec![]),
        ],
        ..CanvasModel::default()
    };
    for b in &mut m.boxes {
        b.movable = true;
    }
    m
}

#[test]
fn a_drag_where_three_boxes_overlap_moves_only_the_topmost() {
    let mut rig = Rig::new(stack());
    let p = pos2(150., 80.);
    rig.start(PointerButton::Primary, p, p + vec2(10., 0.));
    rig.drag_to(p, p + vec2(30., 0.));
    rig.release(p + vec2(30., 0.));
    assert_eq!(rig.move_log(), ["start top", "end top Finished"]);
}

#[test]
fn a_port_covered_by_a_box_drawn_over_it_is_still_hit_first() {
    // Port before box (`Hits::primary`): the bottom box's output at
    // (200, 50) lies under `middle` and `top`, and still wins. Pinned as
    // it is; a level that wants covered ports hidden says so.
    let m = stack();
    let hits = hits_at(&m, CanvasView::default(), pos2(200., 50.));
    assert_eq!(hits.node, Some(BoxId::new("top")));
    assert_eq!(
        hits.primary(),
        Primary::Port(PortRef::new("bottom", "out", Side::Output))
    );
}

#[test]
fn boxes_with_the_same_id_do_not_panic_and_the_topmost_is_reported() {
    let mut m = stack();
    m.boxes[2].id = BoxId::new("bottom");
    let mut rig = Rig::new(m);
    let p = pos2(250., 120.);
    rig.step(PointerFrame {
        clicked: true,
        ..over(p)
    });
    rig.start(PointerButton::Primary, p, p + vec2(10., 0.));
    rig.release(p + vec2(10., 0.));
    let CanvasEvent::Clicked(hits) = &rig.events[0] else {
        panic!("{:?}", rig.events);
    };
    assert_eq!(hits.node, Some(BoxId::new("bottom")));
    assert_eq!(rig.move_log(), ["start bottom", "end bottom Finished"]);
}

// -- Missing parts --------------------------------------------------------

/// `pair()` plus wires and stubs that name ports or boxes not there.
fn broken() -> CanvasModel {
    let mut m = pair();
    m.wires.push(wire("no port", ("a", "missing"), ("b", "in")));
    m.wires.push(wire("no box", ("ghost", "out"), ("b", "in")));
    m.wires.push(wire("to itself", ("a", "out"), ("a", "out")));
    m.stubs.push(Stub {
        id: "no port".into(),
        at: PortRef::new("b", "missing", Side::Input),
    });
    m
}

#[test]
fn wires_and_stubs_naming_missing_ports_are_never_hit() {
    let m = broken();
    let style = CanvasStyle::default();
    let t = CanvasView::default().transform(panel(), style.anchor);
    let geo = ScreenGeometry::new(&m, &style, &t);
    let drawn: Vec<&str> = geo.wire_curves().map(|(w, _)| w.id.as_str()).collect();
    assert!(
        !drawn.contains(&"no port") && !drawn.contains(&"no box"),
        "{drawn:?}"
    );
    assert_eq!(
        geo.stub_pos(&PortRef::new("b", "missing", Side::Input)),
        None
    );
    // Sweep the whole panel: only real things are ever hit.
    for x in (0..800).step_by(5) {
        for y in (0..600).step_by(5) {
            let h = geo.hits(pos2(x as f32, y as f32));
            assert!(!matches!(h.wire.as_deref(), Some("no port" | "no box")));
            assert_ne!(h.stub.as_deref(), Some("no port"));
        }
    }
}

#[test]
fn a_model_with_missing_parts_draws_through_egui_without_panicking() {
    let ctx = Context::default();
    let mut state = CanvasState::default();
    let mut view = CanvasView::default();
    let model = broken();
    let style = CanvasStyle::default();
    for events in [
        vec![Event::PointerMoved(pos2(100., 30.))],
        vec![Event::PointerMoved(pos2(300., 130.))],
        vec![],
    ] {
        frame(&ctx, &model, &style, &mut state, &mut view, events);
    }
}

#[test]
fn an_empty_model_navigates_clicks_and_fits_nothing() {
    let mut rig = Rig::new(CanvasModel::default());
    let p = pos2(400., 300.);
    rig.step(PointerFrame {
        clicked: true,
        double_clicked: true,
        secondary_clicked: true,
        scroll_y: 120.,
        ..over(p)
    });
    rig.start(PointerButton::Primary, p, p + vec2(10., 10.));
    rig.release(p + vec2(10., 10.));
    assert!(rig.view_is_finite());
    assert!(rig.move_log().is_empty());
    let bounds = rig.model.page_bounds(|_| true);
    assert_eq!(bounds, Rect::NOTHING);
    let before = rig.view;
    assert!(
        !rig.view
            .fit(panel(), rig.style.anchor, bounds, rig.style.fit)
    );
    assert_eq!(rig.view, before);
}

// -- Interrupted gestures -------------------------------------------------

#[test]
fn a_release_with_no_drag_in_progress_does_nothing() {
    let mut rig = Rig::new(editable());
    rig.release(pos2(50., 40.));
    rig.step(PointerFrame {
        dragging: true,
        delta: vec2(30., 0.),
        ..over(pos2(80., 40.))
    });
    rig.release(pos2(80., 40.));
    assert!(rig.events.is_empty(), "{:?}", rig.events);
    assert!(rig.state.is_idle());
    assert_eq!(rig.view, CanvasView::default());
}

#[test]
fn a_drag_that_leaves_the_window_keeps_its_box_where_it_was_last_seen() {
    let mut rig = Rig::new(editable());
    let p = pos2(50., 40.);
    rig.start(PointerButton::Primary, p, p + vec2(10., 0.));
    rig.drag_to(p, p + vec2(40., 0.));
    // The pointer leaves the window: no position, still dragging.
    for _ in 0..3 {
        rig.step(PointerFrame {
            press_origin: Some(p),
            dragging: true,
            ..PointerFrame::default()
        });
    }
    rig.step(PointerFrame {
        drag_stopped: true,
        ..PointerFrame::default()
    });
    let last = rig.events.last().cloned();
    assert_eq!(
        last,
        Some(CanvasEvent::MoveEnded {
            id: BoxId::new("a"),
            from: [0., 0.],
            to: [40., 0.],
            end: MoveEnd::Finished,
        })
    );
    assert!(rig.state.is_idle());
}

#[test]
fn a_second_drag_start_without_a_release_ends_the_first_move_exactly_once() {
    let mut rig = Rig::new(stack());
    let p = pos2(250., 120.);
    rig.start(PointerButton::Primary, p, p + vec2(10., 0.));
    let q = pos2(20., 20.);
    rig.start(PointerButton::Primary, q, q + vec2(10., 0.));
    rig.release(q + vec2(10., 0.));
    let log = rig.move_log();
    let starts = log.iter().filter(|l| l.starts_with("start")).count();
    let ends = log.iter().filter(|l| l.starts_with("end")).count();
    assert_eq!(starts, ends, "{log:?}");
    assert!(rig.state.is_idle());
}

#[test]
fn a_model_emptied_in_the_middle_of_a_pan_or_wire_does_not_panic() {
    for from in [pos2(600., 500.), pos2(100., 30.)] {
        let mut rig = Rig::new(editable());
        rig.start(PointerButton::Primary, from, from + vec2(10., 0.));
        rig.model = CanvasModel::default();
        rig.drag_to(from, from + vec2(50., 20.));
        rig.release(from + vec2(50., 20.));
        assert!(rig.state.is_idle());
        assert!(rig.view_is_finite());
    }
}

#[test]
fn every_move_start_gets_one_end_through_a_seeded_storm_of_frames() {
    // A small seeded generator, so a failure replays.
    let mut seed: u32 = 0x5eed_1234;
    let mut next = move |n: u32| {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed % n
    };
    let mut rig = Rig::new(stack());
    let mut at = pos2(150., 80.);
    for _ in 0..2_000 {
        let to = pos2(next(800) as f32, next(600) as f32);
        let button = [PointerButton::Primary, PointerButton::Middle][next(2) as usize];
        let mut f = over(to);
        match next(6) {
            0 => {
                f.press_origin = Some(at);
                f.drag_started = Some(button);
                f.dragging = true;
            }
            1 | 2 => {
                f.dragging = true;
                f.press_origin = Some(at);
            }
            3 => f.drag_stopped = true,
            4 => f.pos = None,
            _ => f.clicked = true,
        }
        f.delta = to - at;
        at = to;
        rig.step(f);
        assert!(rig.view_is_finite());
    }
    rig.state
        .cancel(&mut rig.view, super::events::CancelReason::Caller);
    let log = rig.move_log();
    let starts = log.iter().filter(|l| l.starts_with("start")).count();
    let ends = log.iter().filter(|l| l.starts_with("end")).count();
    assert_eq!(starts, ends);
}

#[test]
fn a_box_that_stops_being_movable_mid_drag_ends_its_move_as_a_model_change() {
    let mut rig = Rig::new(editable());
    let p = pos2(50., 40.);
    rig.start(PointerButton::Primary, p, p + vec2(10., 0.));
    rig.model.boxes[0].movable = false;
    rig.drag_to(p, p + vec2(40., 0.));
    rig.release(p + vec2(40., 0.));
    assert_eq!(
        rig.move_log(),
        [
            "start a".to_string(),
            format!("end a {:?}", MoveEnd::Cancelled(CancelReason::ModelChanged)),
        ]
    );
    assert!(rig.state.is_idle());
}

#[test]
fn a_pointer_held_still_mid_move_reports_no_further_moves() {
    let mut rig = Rig::new(editable());
    let p = pos2(50., 40.);
    rig.start(PointerButton::Primary, p, p + vec2(10., 0.));
    rig.drag_to(p, p + vec2(20., 0.));
    let before = rig.events.len();
    for _ in 0..5 {
        rig.drag_to(p + vec2(20., 0.), p + vec2(20., 0.));
    }
    assert_eq!(rig.events.len(), before, "{:?}", rig.events);
}

#[test]
fn escape_with_nothing_in_progress_does_nothing() {
    let mut rig = Rig::new(editable());
    rig.style.escape_cancels = true;
    rig.step(PointerFrame {
        escape: true,
        ..over(pos2(50., 40.))
    });
    assert!(rig.events.is_empty());
    assert_eq!(rig.view, CanvasView::default());
}

#[test]
fn a_panel_that_moves_mid_drag_keeps_the_box_under_the_pointer() {
    // The level's panel shifts (a dock resized) while a box is held: the
    // box follows the pointer in the new panel's page space.
    let model = editable();
    let style = CanvasStyle::default();
    let mut state = CanvasState::default();
    let mut view = CanvasView::default();
    let step = |state: &mut CanvasState, view: &mut CanvasView, panel: Rect, f| {
        let cx = StepInput {
            fan: &super::gesture::NO_FAN,
            model: &model,
            style: &style,
            nav: &SimpleNav,
            accepts: &accepts,
            tool: None,
            panel,
        };
        state.step(view, &cx, &f)
    };
    let p = pos2(50., 40.);
    step(
        &mut state,
        &mut view,
        panel(),
        PointerFrame {
            press_origin: Some(p),
            drag_started: Some(PointerButton::Primary),
            dragging: true,
            ..over(p)
        },
    );
    let moved = panel().translate(vec2(100., 0.));
    let q = pos2(250., 40.);
    let events = step(
        &mut state,
        &mut view,
        moved,
        PointerFrame {
            press_origin: Some(p),
            dragging: true,
            delta: q - p,
            ..over(q)
        },
    );
    // Grabbed 50 in from the box's corner; the page's origin is now at
    // x = 100, so the corner lands at page x = 250 - 100 - 50.
    assert_eq!(
        events,
        [CanvasEvent::BoxMoved {
            id: BoxId::new("a"),
            to: [100., 0.],
        }]
    );
}

#[test]
fn wheel_zoom_after_the_drag_keeps_the_grabbed_point_under_a_panning_pointer() {
    // A pan and a wheel turn in the same frame. Applying the wheel after
    // the drag (`wheel_zoom_after_drag`) keeps the page point the pan
    // grabbed under the pointer; the default order does not.
    let run = |after: bool| {
        let mut rig = Rig::new(editable());
        rig.style.wheel_zoom_after_drag = after;
        let from = pos2(600., 500.);
        rig.start(PointerButton::Primary, from, from);
        let grabbed = rig.view.transform(panel(), rig.style.anchor).to_page(from);
        let to = from + vec2(-60., -40.);
        rig.step(PointerFrame {
            press_origin: Some(from),
            dragging: true,
            delta: to - from,
            scroll_y: 100.,
            ..over(to)
        });
        let t = rig.view.transform(panel(), rig.style.anchor);
        // Both orders zoom; only the order differs.
        assert!((rig.view.zoom - 1.).abs() > 0.1, "{}", rig.view.zoom);
        t.to_screen(grabbed).distance(to)
    };
    assert!(run(true) < 1e-3, "{}", run(true));
    assert!(run(false) > 1., "{}", run(false));
}

#[test]
fn a_box_zoom_whose_pointer_leaves_the_window_keeps_its_last_corner() {
    /// Alt + primary drags are box zooms.
    struct BoxZoomNav;
    impl CanvasNav for BoxZoomNav {
        fn drag_kind(&self, button: PointerButton, mods: Modifiers) -> Option<NavKind> {
            (mods.alt && button == PointerButton::Primary).then_some(NavKind::BoxZoom)
        }
        fn wheel_factor(&self, _scroll_y: f32, _pinch: f32) -> f32 {
            1.
        }
        fn drag_zoom_factor(&self, _delta: Vec2) -> f32 {
            1.
        }
    }
    let mut rig = Rig::new(editable());
    let alt = BoxZoomNav;
    let from = pos2(600., 450.);
    let at = pos2(700., 550.);
    let (model, style) = (rig.model.clone(), rig.style);
    let step = |rig: &mut Rig, f: PointerFrame| {
        let input = StepInput {
            fan: &super::gesture::NO_FAN,
            model: &model,
            style: &style,
            nav: &alt,
            accepts: &accepts,
            tool: None,
            panel: panel(),
        };
        rig.state.step(&mut rig.view, &input, &f)
    };
    step(
        &mut rig,
        PointerFrame {
            press_origin: Some(from),
            drag_started: Some(PointerButton::Primary),
            dragging: true,
            mods: Modifiers::ALT,
            ..over(from)
        },
    );
    step(
        &mut rig,
        PointerFrame {
            press_origin: Some(from),
            dragging: true,
            delta: at - from,
            ..over(at)
        },
    );
    step(
        &mut rig,
        PointerFrame {
            press_origin: Some(from),
            dragging: true,
            ..PointerFrame::default()
        },
    );
    assert_eq!(
        rig.state.preview(),
        super::gesture::Preview::BoxZoom(Rect::from_two_pos(from, at))
    );
}

#[test]
fn a_moved_preview_carries_its_ports_and_wires_and_ignores_unknown_boxes() {
    let m = pair();
    let style = CanvasStyle::default();
    let t = CanvasView::default().transform(panel(), style.anchor);
    let out = PortRef::new("a", "out", Side::Output);
    let still = ScreenGeometry::new(&m, &style, &t);
    let moved = ScreenGeometry::new(&m, &style, &t).with_moved(&BoxId::new("a"), [40., 50.]);
    assert_eq!(moved.port_pos(&out), Some(pos2(140., 80.)));
    assert_eq!(moved.wire_curve("w").map(|c| c[0]), Some(pos2(140., 80.)));
    assert_eq!(moved.box_at(pos2(20., 20.)), None, "the old place is empty");
    assert_eq!(moved.box_at(pos2(60., 70.)), Some(BoxId::new("a")));
    let unknown = ScreenGeometry::new(&m, &style, &t).with_moved(&BoxId::new("ghost"), [9., 9.]);
    assert_eq!(unknown.rect(&BoxId::new("a")), still.rect(&BoxId::new("a")));
    assert_eq!(unknown.rect(&BoxId::new("b")), still.rect(&BoxId::new("b")));
}

// -- Extreme coordinates and zoom -----------------------------------------

#[test]
fn boxes_ten_million_units_out_are_hit_and_moved_where_they_are_drawn() {
    let mut m = pair();
    for b in &mut m.boxes {
        b.rect[0] += 1e7;
        b.rect[1] -= 1e7;
        b.movable = true;
    }
    let style = CanvasStyle::default();
    let bounds = m.page_bounds(|_| true);
    for zoom in [style.zoom.min, 1., style.zoom.max] {
        // Centred on the boxes, as Fit would put them.
        let view = CanvasView {
            pan: panel().center().to_vec2() - bounds.center().to_vec2() * zoom,
            zoom,
            fitted: true,
        };
        let t = view.transform(panel(), style.anchor);
        let geo = ScreenGeometry::new(&m, &style, &t);
        let a = geo.rect(&BoxId::new("a")).expect("a");
        assert!(a.min.is_finite() && a.max.is_finite());
        assert_eq!(geo.box_at(a.center()), Some(BoxId::new("a")), "zoom {zoom}");
        let out = PortRef::new("a", "out", Side::Output);
        let at = geo.port_pos(&out).expect("a.out");
        assert_eq!(geo.port_at(at), Some(out), "zoom {zoom}");
    }
}

#[test]
fn a_huge_drag_delta_keeps_the_pan_finite() {
    let mut rig = Rig::new(editable());
    let p = pos2(600., 500.);
    rig.start(PointerButton::Middle, p, p);
    for _ in 0..100 {
        rig.drag_to(p, p + vec2(1e30, -1e30));
    }
    rig.release(p);
    // f32 holds 1e32; the pan stays a number, even if a silly one.
    assert!(rig.view_is_finite(), "{:?}", rig.view);
}

#[test]
fn ports_are_hit_where_they_are_drawn_at_both_zoom_limits() {
    let m = pair();
    let style = CanvasStyle::default();
    for zoom in [style.zoom.min, style.zoom.max] {
        for pan in [Vec2::ZERO, vec2(-5_000., 3_000.)] {
            let view = CanvasView {
                pan,
                zoom,
                fitted: true,
            };
            let t = view.transform(panel(), style.anchor);
            let geo = ScreenGeometry::new(&m, &style, &t);
            let out = PortRef::new("a", "out", Side::Output);
            let at = geo.port_pos(&out).expect("a.out");
            assert_eq!(geo.port_at(at), Some(out), "zoom {zoom} pan {pan:?}");
        }
    }
}

#[test]
fn a_thousand_huge_wheel_turns_keep_the_zoom_finite_and_inside_its_limits() {
    let mut rig = Rig::new(pair());
    for k in 0..1_000 {
        let scroll_y = if k % 2 == 0 { 1e6 } else { -3e5 };
        rig.step(PointerFrame {
            scroll_y,
            pinch: if k % 3 == 0 { 1e9 } else { 1. },
            ..over(pos2(400., 300.))
        });
        assert!(rig.view_is_finite(), "turn {k}: {:?}", rig.view);
        let z = rig.view.zoom;
        assert!(
            rig.style.zoom.min <= z && z <= rig.style.zoom.max,
            "turn {k}: {z}"
        );
    }
}

// -- Large graphs ---------------------------------------------------------

/// A grid of `n` boxes, each wired to the next one's input, with every
/// tenth wire leaving a stub instead.
fn grid(n: usize) -> CanvasModel {
    const COLUMNS: usize = 50;
    let mut m = CanvasModel::default();
    for k in 0..n {
        let (col, row) = ((k % COLUMNS) as f32, (k / COLUMNS) as f32);
        let mut b = node(
            &format!("n{k}"),
            [col * 160., row * 90., 120., 60.],
            vec![port("in", Side::Input, 30.), port("out", Side::Output, 30.)],
        );
        b.movable = true;
        b.ports[1].drag = PortDrag::StartWire;
        m.boxes.push(b);
        if k > 0 {
            let (from, to) = (format!("n{}", k - 1), format!("n{k}"));
            if k % 10 == 0 {
                m.stubs.push(Stub {
                    id: from,
                    at: PortRef::new(&to, "in", Side::Input),
                });
            } else {
                m.wires
                    .push(wire(&format!("w{k}"), (&from, "out"), (&to, "in")));
            }
        }
    }
    m
}

#[test]
fn a_large_graph_hits_its_last_box_and_moves_it() {
    let n = 2_000;
    let mut rig = Rig::new(grid(n));
    // Frame the whole graph, then find the last box on screen.
    let bounds = rig.model.page_bounds(|_| true);
    assert!(
        rig.view
            .fit(panel(), rig.style.anchor, bounds, rig.style.fit)
    );
    let last = BoxId::new(format!("n{}", n - 1));
    let t = rig.view.transform(panel(), rig.style.anchor);
    let rect = ScreenGeometry::new(&rig.model, &rig.style, &t)
        .rect(&last)
        .expect("the last box");
    let p = rect.center();
    assert_eq!(hits_at(&rig.model, rig.view, p).node, Some(last.clone()));
    rig.start(PointerButton::Primary, p, p + vec2(10., 0.));
    rig.release(p + vec2(10., 0.));
    assert_eq!(
        rig.move_log(),
        [
            format!("start {}", last.0),
            format!("end {} Finished", last.0)
        ]
    );
}

/// The large graph really draws, where the fit put it, and answers the
/// pointer: a box's rectangle and its incoming wire are in the frame's
/// shapes at their fitted screen positions, and hovering the box reports
/// it. (Before, the frame's output was thrown away, so an empty
/// frame passed; independent review, 2026-12-16.)
#[test]
fn a_large_graph_draws_through_egui() {
    let ctx = Context::default();
    let model = grid(1_000);
    let style = CanvasStyle::default();
    let mut state = CanvasState::default();
    let mut view = CanvasView::default();
    let bounds = model.page_bounds(|_| true);
    assert!(view.fit(panel(), style.anchor, bounds, style.fit));
    let t = view.transform(panel(), style.anchor);
    let geo = ScreenGeometry::new(&model, &style, &t);
    // The fit stops at the style's smallest zoom, so not every box is on
    // screen: take the last one that is, with a wire coming in (every
    // tenth box has a stub instead).
    let (last, rect) = (1..1_000usize)
        .rev()
        .filter(|k| k % 10 != 0)
        .map(|k| BoxId::new(format!("n{k}")))
        .find_map(|id| {
            let r = geo.rect(&id)?;
            panel().contains_rect(r).then_some((id, r))
        })
        .expect("a wired box on screen");
    let input = rect.left_top() + vec2(0., 30. * t.zoom);

    let (drawn, _) = frame(&ctx, &model, &style, &mut state, &mut view, vec![]);
    let shapes = flat_shapes(drawn.shapes);
    let near = |a: Pos2, b: Pos2| a.distance(b) < SCREEN_TOLERANCE;
    let boxes = shapes
        .iter()
        .filter(|s| matches!(s, egui::Shape::Rect(r) if near(r.rect.min, rect.min) && near(r.rect.max, rect.max)))
        .count();
    assert!(boxes > 0, "{last:?}'s rectangle at {rect:?}");
    let wire_in = shapes
        .iter()
        .any(|s| matches!(s, egui::Shape::CubicBezier(c) if near(c.points[3], input)));
    assert!(wire_in, "a wire ending at {last:?}'s input, {input:?}");

    // egui reports the hover on the frame after the pointer moves in.
    let to_box = vec![Event::PointerMoved(rect.center())];
    frame(&ctx, &model, &style, &mut state, &mut view, to_box);
    let (_, hover) = frame(&ctx, &model, &style, &mut state, &mut view, vec![]);
    assert_eq!(hover.node, Some(last));
}

/// How far, in screen points, a drawn shape may be from where the
/// geometry says it is (rounding to pixels and stroke alignment).
const SCREEN_TOLERANCE: f32 = 0.75;

/// The frame's shapes, nested groups opened.
fn flat_shapes(clipped: Vec<egui::epaint::ClippedShape>) -> Vec<egui::Shape> {
    fn open(s: egui::Shape, out: &mut Vec<egui::Shape>) {
        match s {
            egui::Shape::Vec(v) => v.into_iter().for_each(|s| open(s, out)),
            s => out.push(s),
        }
    }
    let mut out = Vec::new();
    for c in clipped {
        open(c.shape, &mut out);
    }
    out
}

/// One egui frame of the canvas filling an 800 x 600 window: what egui
/// drew, and what the canvas found under the pointer.
fn frame(
    ctx: &Context,
    model: &CanvasModel,
    style: &CanvasStyle,
    state: &mut CanvasState,
    view: &mut CanvasView,
    events: Vec<Event>,
) -> (egui::FullOutput, super::geometry::Hits) {
    let raw = egui::RawInput {
        screen_rect: Some(panel()),
        events,
        modifiers: Modifiers::NONE,
        ..Default::default()
    };
    let mut hover = super::geometry::Hits::default();
    let drawn = ctx.run(raw, |ctx| {
        CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
            let input = CanvasInput {
                model,
                style,
                nav: &SimpleNav,
                accepts: &accepts,
                tool: None,
                outside_wire: None,
            };
            hover = show(ui, state, view, &input).hover;
        });
    });
    (drawn, hover)
}
