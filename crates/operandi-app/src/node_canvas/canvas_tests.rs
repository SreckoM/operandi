//! The shared node canvas inside egui: real pointer events through
//! `canvas::show`, and drawing models that have odd or missing parts.
use super::canvas::{CanvasInput, CanvasOutput, show};
use super::events::{CancelReason, CanvasEvent, MoveEnd, WireDrop};
use super::geometry_tests::{node, port, wire};
use super::gesture::CanvasState;
use super::gesture_tests::{A_OUT, B_IN, EMPTY, accepts, editable};
use super::model::{BoxId, BoxLook, CanvasModel, Display, Interaction, PortRef, Side, Stub};
use super::nav::SimpleNav;
use super::style::{CanvasStyle, KeyFocus, StubStyle, WireWidth};
use super::view::CanvasView;
use crate::tests::pointer;
use eframe::egui::{
    self, CentralPanel, Color32, Context, Event, Frame, Modifiers, Pos2, Rect, pos2, vec2,
};
use std::time::{Duration, Instant};

const SIZE: egui::Vec2 = egui::vec2(800., 600.);

fn wired_grid(count: usize, display: Display) -> CanvasModel {
    let mut model = CanvasModel::default();
    for i in 0..count {
        let id = i.to_string();
        let mut b = node(
            &id,
            [(i % 32) as f32 * 120., (i / 32) as f32 * 80., 80., 40.],
            vec![port("in", Side::Input, 30.), port("out", Side::Output, 30.)],
        );
        b.display = display;
        model.boxes.push(b);
        for offset in [1, 2, 3, 32] {
            if let Some(from) = i.checked_sub(offset) {
                model.wires.push(wire(
                    &format!("{from}-{i}"),
                    (&from.to_string(), "out"),
                    (&id, "in"),
                ));
            }
        }
    }
    model
}

#[test]
fn large_wired_canvas_frames_scale_below_quadratic() {
    // Eight times as many boxes and wires takes about 64 times the work
    // when each port or wire scans the entire graph. Leave room for
    // allocator/cache effects and take the best of interleaved samples.
    // 24x failed on the Mac merge check at 31-34x (2026-12-17), where the
    // 2048-box canvas no longer fits the caches; 40x still sits well below
    // the 64x a quadratic scan costs.
    const SIZES: [usize; 2] = [256, 2048];
    const MAX_GROWTH: f64 = 40.;
    const SAMPLES: usize = 5;
    for display in [Display::Compact, Display::Expanded] {
        let mut levels = SIZES.map(|size| Level::new(wired_grid(size, display)));
        let contexts = SIZES.map(|_| Context::default());
        let pointer = pos2(790., 590.);
        for (level, ctx) in levels.iter_mut().zip(&contexts) {
            level.move_to(ctx, pointer).unwrap();
        }
        let mut best = [Duration::MAX; 2];
        for _ in 0..SAMPLES {
            for ((level, ctx), best) in levels.iter_mut().zip(&contexts).zip(&mut best) {
                let start = Instant::now();
                std::hint::black_box(level.move_to(ctx, pointer).unwrap());
                *best = (*best).min(start.elapsed());
            }
        }
        eprintln!("{display:?} frame times for {SIZES:?} boxes: {best:?}");
        assert!(
            best[1].as_secs_f64() <= best[0].as_secs_f64() * MAX_GROWTH,
            "{display:?} frame times for {SIZES:?} boxes: {best:?}"
        );
    }
}

/// A level that keeps one canvas and every event it reported.
struct Level {
    model: CanvasModel,
    style: CanvasStyle,
    state: CanvasState,
    view: CanvasView,
    events: Vec<CanvasEvent>,
    /// When false the frame shows something else instead of the canvas.
    shown: bool,
}

impl Level {
    fn new(model: CanvasModel) -> Self {
        Self {
            model,
            style: CanvasStyle::default(),
            state: CanvasState::default(),
            view: CanvasView::default(),
            events: vec![],
            shown: true,
        }
    }

    /// One frame with `input`; the canvas's output when it was shown.
    fn frame(&mut self, ctx: &Context, input: Vec<Event>) -> Option<CanvasOutput> {
        let raw = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SIZE)),
            events: input,
            ..Default::default()
        };
        let mut out = None;
        let _ = ctx.run(raw, |ctx| {
            CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
                if !self.shown {
                    ui.label("another view");
                    return;
                }
                let input = CanvasInput {
                    model: &self.model,
                    style: &self.style,
                    nav: &SimpleNav,
                    accepts: &accepts,
                    tool: None,
                    outside_wire: None,
                };
                out = Some(show(ui, &mut self.state, &mut self.view, &input));
            });
        });
        if let Some(o) = &out {
            self.events.extend(o.events.iter().cloned());
        }
        out
    }

    fn press(&mut self, ctx: &Context, at: Pos2) {
        self.frame(ctx, vec![Event::PointerMoved(at)]);
        self.frame(ctx, vec![pointer(at, true, Modifiers::NONE)]);
    }

    fn move_to(&mut self, ctx: &Context, at: Pos2) -> Option<CanvasOutput> {
        self.frame(ctx, vec![Event::PointerMoved(at)])
    }

    fn drag(&mut self, ctx: &Context, from: Pos2, to: Pos2) {
        self.press(ctx, from);
        for k in 1..=4 {
            self.move_to(ctx, from + (to - from) * (k as f32 / 4.));
        }
        self.frame(ctx, vec![pointer(to, false, Modifiers::NONE)]);
        self.frame(ctx, vec![]);
    }
}

#[test]
fn a_press_and_release_in_place_is_a_click_not_a_move() {
    let ctx = Context::default();
    let mut level = Level::new(editable());
    level.press(&ctx, pos2(50., 40.));
    level.frame(&ctx, vec![pointer(pos2(51., 40.), false, Modifiers::NONE)]);
    let [CanvasEvent::Clicked(hits)] = level.events.as_slice() else {
        panic!("{:?}", level.events);
    };
    assert_eq!(hits.node, Some(BoxId::new("a")));
}

#[test]
fn dragging_a_box_through_egui_moves_it_from_start_to_finish() {
    let ctx = Context::default();
    let mut level = Level::new(editable());
    level.drag(&ctx, pos2(50., 40.), pos2(130., 80.));
    let a = BoxId::new("a");
    assert_eq!(
        level.events.first(),
        Some(&CanvasEvent::MoveStarted {
            id: a.clone(),
            from: [0., 0.],
        })
    );
    assert_eq!(
        level.events.last(),
        Some(&CanvasEvent::MoveEnded {
            id: a,
            from: [0., 0.],
            to: [80., 40.],
            end: MoveEnd::Finished,
        })
    );
    assert!(level.state.is_idle());
}

#[test]
fn drawing_a_wire_through_egui_reports_the_drop_and_shows_the_loose_end() {
    let ctx = Context::default();
    let mut level = Level::new(editable());
    level.press(&ctx, A_OUT);
    level.move_to(&ctx, A_OUT + vec2(40., 20.));
    let out = level.move_to(&ctx, B_IN).unwrap();
    // The pointer is over the target port; nothing is dropped yet.
    assert_eq!(out.hover.port, Some(PortRef::new("b", "in", Side::Input)));
    assert!(level.events.is_empty());
    level.frame(&ctx, vec![pointer(B_IN, false, Modifiers::NONE)]);
    assert_eq!(
        level.events,
        [CanvasEvent::WireDropped {
            from: PortRef::new("a", "out", Side::Output),
            lifted: None,
            drop: WireDrop::Compatible {
                to: PortRef::new("b", "in", Side::Input),
            },
        }]
    );
}

#[test]
fn a_drag_survives_frames_without_the_canvas() {
    let ctx = Context::default();
    let mut level = Level::new(editable());
    level.press(&ctx, pos2(50., 40.));
    level.move_to(&ctx, pos2(70., 40.));
    level.shown = false;
    level.move_to(&ctx, pos2(80., 40.));
    level.shown = true;
    level.move_to(&ctx, pos2(90., 40.));
    assert!(!level.state.is_idle());
    assert!(matches!(
        level.events.last(),
        Some(CanvasEvent::BoxMoved { to: [40., 0.], .. })
    ));
}

#[test]
fn a_drag_released_while_the_canvas_was_not_drawn_is_cancelled() {
    let ctx = Context::default();
    let mut level = Level::new(editable());
    level.press(&ctx, pos2(50., 40.));
    level.move_to(&ctx, pos2(70., 40.));
    level.move_to(&ctx, pos2(90., 40.));
    level.shown = false;
    level.frame(&ctx, vec![pointer(pos2(95., 40.), false, Modifiers::NONE)]);
    level.frame(&ctx, vec![]);
    level.shown = true;
    level.move_to(&ctx, pos2(100., 40.));
    assert_eq!(
        level.events.last(),
        Some(&CanvasEvent::MoveEnded {
            id: BoxId::new("a"),
            from: [0., 0.],
            to: [40., 0.],
            end: MoveEnd::Cancelled(CancelReason::LostCapture),
        })
    );
    assert!(level.state.is_idle());
}

#[test]
fn eguis_escape_ends_a_drag_as_a_drop_unless_the_style_cancels() {
    for cancels in [false, true] {
        let ctx = Context::default();
        let mut level = Level::new(editable());
        level.style.escape_cancels = cancels;
        level.press(&ctx, A_OUT);
        level.move_to(&ctx, A_OUT + vec2(30., 0.));
        level.move_to(&ctx, EMPTY);
        level.frame(&ctx, vec![key(egui::Key::Escape)]);
        let want = if cancels {
            WireDrop::Cancelled(CancelReason::Escape)
        } else {
            WireDrop::Empty
        };
        assert_eq!(
            level.events,
            [CanvasEvent::WireDropped {
                from: PortRef::new("a", "out", Side::Output),
                lifted: None,
                drop: want,
            }]
        );
        assert!(level.state.is_idle());
    }
}

#[test]
fn a_canvas_whose_keys_follow_focus_takes_it_when_clicked() {
    for (keys, reaches) in [
        (KeyFocus::HoveredOrFocused, true),
        (KeyFocus::Hovered, false),
    ] {
        let ctx = Context::default();
        let mut level = Level::new(editable());
        level.style.keys = keys;
        level.press(&ctx, EMPTY);
        level.frame(&ctx, vec![pointer(EMPTY, false, Modifiers::NONE)]);
        level.events.clear();
        // The pointer leaves the window; Delete still reaches a focused canvas.
        level.frame(&ctx, vec![Event::PointerGone]);
        level.frame(&ctx, vec![key(egui::Key::Delete)]);
        let want = if reaches {
            vec![CanvasEvent::DeleteKey { backspace: false }]
        } else {
            vec![]
        };
        assert_eq!(level.events, want, "{keys:?}");
    }
}

fn key(key: egui::Key) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    }
}

#[test]
fn the_output_reports_the_transform_after_the_view_changed() {
    let ctx = Context::default();
    let mut level = Level::new(editable());
    level.drag(&ctx, EMPTY, EMPTY + vec2(30., 10.));
    let out = level.frame(&ctx, vec![]).unwrap();
    assert_eq!(out.transform.pan, level.view.pan);
    assert_eq!(level.view.pan, vec2(30., 10.));
    assert!(out.response.rect.contains(EMPTY));
    assert_eq!(out.hover, Default::default());
}

/// Boxes, ports, wires and stubs with missing or odd parts.
fn odd_model() -> CanvasModel {
    let mut m = editable();
    m.boxes[0].look = BoxLook {
        header: Some(Color32::DARK_BLUE),
        locked: true,
        ..BoxLook::default()
    };
    m.boxes[0].title = "a".into();
    m.boxes[0].header_h = 20.;
    m.boxes[0].selected = true;
    m.boxes[0].ports[0].label = Some("out".into());
    m.boxes[1].ports[0].label = Some("in".into());
    m.boxes[1].rect = [300., 100., 0., 0.];
    m.boxes[2].hidden = true;
    m.wires[0].selected = true;
    m.wires.push(super::geometry_tests::wire(
        "gone",
        ("a", "out"),
        ("nowhere", "in"),
    ));
    m.stubs = vec![
        Stub {
            id: "to c".into(),
            at: PortRef::new("a", "out", Side::Output),
        },
        Stub {
            id: "on hidden".into(),
            at: PortRef::new("c", "in", Side::Input),
        },
        Stub {
            id: "no box".into(),
            at: PortRef::new("nowhere", "in", Side::Input),
        },
    ];
    m
}

#[test]
fn drawing_odd_models_and_every_overlay_does_not_panic() {
    let styles = [CanvasStyle::default(), {
        let mut s = CanvasStyle {
            stub: StubStyle::Tail { length: 20. },
            preview_move: true,
            ..CanvasStyle::default()
        };
        s.paint.background = None;
        s.paint.drag_curve = false;
        s.paint.wire_width = WireWidth::Scaled { base: 2., min: 1. };
        s
    }];
    for model in [CanvasModel::default(), odd_model()] {
        for style in styles {
            for zoom in [0.1, 1., 3.] {
                let ctx = Context::default();
                let mut level = Level::new(model.clone());
                level.style = style;
                level.view.zoom = zoom;
                level.frame(&ctx, vec![]);
                // A box move, a wire drawn back to its port, a pan.
                level.drag(&ctx, pos2(50., 40.) * zoom, pos2(90., 60.) * zoom);
                level.drag(&ctx, A_OUT * zoom, A_OUT * zoom + vec2(30., 0.));
                level.drag(&ctx, EMPTY, EMPTY + vec2(-20., 5.));
            }
        }
    }
    let mut ro = odd_model();
    ro.interaction = Interaction::ReadOnly;
    let ctx = Context::default();
    let mut level = Level::new(ro);
    level.drag(&ctx, pos2(50., 40.), pos2(90., 60.));
    assert!(level.events.is_empty(), "{:?}", level.events);
}

// One Schematic step 2: the painter options the Node Material graph needs
// (text sizes, label colour, header corners) and fitting before a frame.

use super::canvas::show_fitting;
use super::model::{CanvasBox, Port};
use super::style::{HeaderCorners, SmallText, TextSize};
use eframe::egui::epaint::Shape;

/// One box with a header and one labelled input port.
fn labelled_box() -> CanvasModel {
    let text = Color32::from_rgb(200, 200, 200);
    CanvasModel {
        interaction: Interaction::ReadOnly,
        boxes: vec![CanvasBox {
            id: BoxId::new("a"),
            rect: [100., 100., 160., 60.],
            ports: vec![Port {
                name: "in".into(),
                side: Side::Input,
                y: 36.,
                label: Some("Scale".into()),
                colour: text,
                ..Port::default()
            }],
            title: "Noise".into(),
            header_h: 22.,
            look: BoxLook {
                strip: None,
                fill: Color32::from_gray(40),
                header: Some(Color32::from_rgb(90, 60, 20)),
                outline: Color32::from_gray(90),
                text,
                locked: false,
                pinned: false,
            },
            ..CanvasBox::default()
        }],
        ..CanvasModel::default()
    }
}

/// One frame of `model` at `zoom`; every shape it painted, flattened.
fn paint_once(model: &CanvasModel, style: &CanvasStyle, zoom: f32) -> Vec<Shape> {
    let ctx = Context::default();
    let mut view = CanvasView {
        zoom,
        ..CanvasView::default()
    };
    let raw = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SIZE)),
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
            show(ui, &mut CanvasState::default(), &mut view, &input);
        });
    });
    let mut shapes = vec![];
    let mut stack: Vec<Shape> = out.shapes.into_iter().map(|c| c.shape).collect();
    while let Some(s) = stack.pop() {
        match s {
            Shape::Vec(v) => stack.extend(v),
            s => shapes.push(s),
        }
    }
    shapes.reverse();
    shapes
}

/// The painted texts as (text, size, colour).
fn texts(shapes: &[Shape]) -> Vec<(String, f32, Color32)> {
    shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Text(t) => {
                let f = &t.galley.job.sections[0].format;
                Some((t.galley.text().to_string(), f.font_id.size, f.color))
            }
            _ => None,
        })
        .collect()
}

#[test]
fn text_size_clamps_or_hides() {
    let hide = TextSize {
        size: 10.,
        min: 5.,
        max: 14.,
        small: SmallText::Hide,
    };
    let clamp = TextSize {
        small: SmallText::Clamp,
        ..hide
    };
    assert_eq!(hide.at(1.), Some(10.));
    assert_eq!(hide.at(2.), Some(14.), "held at max");
    assert_eq!(hide.at(0.4), None, "4 points is below 5");
    assert_eq!(clamp.at(0.4), Some(5.), "held at min");
    assert_eq!(clamp.at(0.5), Some(5.));
}

#[test]
fn titles_and_labels_take_their_own_sizes_and_label_colour() {
    let model = labelled_box();
    let default = CanvasStyle::default();
    // Today's default: both 12 page units, the box's text colour, both
    // left out once they would be under 6 points.
    let shown = texts(&paint_once(&model, &default, 1.));
    assert_eq!(shown.len(), 2, "{shown:?}");
    assert!(
        shown
            .iter()
            .all(|(_, size, colour)| *size == 12. && *colour == Color32::from_rgb(200, 200, 200))
    );
    assert!(texts(&paint_once(&model, &default, 0.4)).is_empty());
    let mut style = default;
    style.paint.title = TextSize {
        size: 11.,
        min: 6.,
        max: 16.,
        small: SmallText::Clamp,
    };
    style.paint.label = TextSize {
        size: 10.,
        min: 5.,
        max: 14.,
        small: SmallText::Clamp,
    };
    style.paint.label_min_zoom = 0.;
    let dim = Color32::from_rgb(160, 160, 160);
    style.paint.label_colour = Some(dim);
    let small = texts(&paint_once(&model, &style, 0.2));
    assert_eq!(small[0].0, "Noise");
    assert_eq!((small[0].1, small[1].1), (6., 5.), "held at their minimums");
    assert_eq!(small[1].2, dim, "the label's own colour");
    assert_eq!(
        small[0].2,
        Color32::from_rgb(200, 200, 200),
        "the title keeps the box's"
    );
    let big = texts(&paint_once(&model, &style, 3.));
    assert_eq!((big[0].1, big[1].1), (16., 14.), "held at their maximums");
}

/// The header band's rounding, from the header fill's rect shape.
fn header_round(style: &CanvasStyle) -> egui::CornerRadius {
    let band = Color32::from_rgb(90, 60, 20);
    paint_once(&labelled_box(), style, 1.)
        .iter()
        .find_map(|s| match s {
            Shape::Rect(r) if r.fill == band => Some(r.corner_radius),
            _ => None,
        })
        .expect("a header band")
}

#[test]
fn header_corners_follow_the_style() {
    let mut style = CanvasStyle::default();
    let top = header_round(&style);
    assert_eq!((top.nw, top.ne, top.sw, top.se), (4, 4, 0, 0), "default");
    style.paint.header_corners = HeaderCorners::All;
    let all = header_round(&style);
    assert_eq!((all.nw, all.ne, all.sw, all.se), (4, 4, 4, 4));
}

#[test]
fn show_fitting_frames_before_the_frame() {
    let model = labelled_box();
    let style = CanvasStyle::default();
    let ctx = Context::default();
    let mut view = CanvasView::default();
    let bounds = model.page_bounds(|_| true);
    let mut first = None;
    let raw = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SIZE)),
        ..Default::default()
    };
    let _ = ctx.run(raw, |ctx| {
        CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
            let input = CanvasInput {
                model: &model,
                style: &style,
                nav: &SimpleNav,
                accepts: &accepts,
                tool: None,
                outside_wire: None,
            };
            let out = show_fitting(
                ui,
                &mut CanvasState::default(),
                &mut view,
                &input,
                Some(bounds),
            );
            first = Some(out.transform);
        });
    });
    assert!(view.fitted, "fitted");
    let mut want = CanvasView::default();
    want.fit(
        Rect::from_min_size(Pos2::ZERO, SIZE),
        style.anchor,
        bounds,
        style.fit,
    );
    assert_eq!(view, want);
    // The frame already drew with the fitted view.
    assert_eq!(first.map(|t| t.zoom), Some(want.zoom));
}

/// Sylvain's QA of #1441: on the frame a move is let go, the dropped
/// boxes are drawn where they landed, not at their old places (the page
/// saves the new places only after that frame is painted).
#[test]
fn a_dropped_move_is_drawn_where_it_landed_on_its_last_frame() {
    use super::canvas::with_dropped;
    use super::geometry::ScreenGeometry;
    use super::geometry_tests::{at, pair};
    let model = pair();
    let style = CanvasStyle::default();
    let events = vec![
        CanvasEvent::MovedWith {
            boxes: vec![(BoxId::new("b"), [300., 100.], [350., 140.])],
            end: MoveEnd::Finished,
        },
        CanvasEvent::MoveEnded {
            id: BoxId::new("a"),
            from: [0., 0.],
            to: [40., 20.],
            end: MoveEnd::Finished,
        },
    ];
    let geo = with_dropped(ScreenGeometry::new(&model, &style, &at(1.)), &events);
    assert_eq!(geo.rect(&BoxId::new("a")).unwrap().min, pos2(40., 20.));
    assert_eq!(geo.rect(&BoxId::new("b")).unwrap().min, pos2(350., 140.));
    // A cancelled move goes back: nothing is drawn moved.
    let cancelled = vec![CanvasEvent::MoveEnded {
        id: BoxId::new("a"),
        from: [0., 0.],
        to: [40., 20.],
        end: MoveEnd::Cancelled(CancelReason::Escape),
    }];
    let geo = with_dropped(ScreenGeometry::new(&model, &style, &at(1.)), &cancelled);
    assert_eq!(geo.rect(&BoxId::new("a")).unwrap().min, pos2(0., 0.));
}
