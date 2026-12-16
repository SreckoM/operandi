//! The rig Schematic (SC-01..SC-91), pinned before it moves onto the
//! shared node canvas (docs/ONE_SCHEMATIC_HANDOFF.md, step 4): what it
//! paints at three zooms, and what each gesture does, through real egui
//! input. Written against today's Schematic; step 4 must pass them
//! unchanged.
//!
//! Two recorded files hold the expectations; rerun with
//! `OPERANDI_RECORD_SCHEMATIC=1` to write them again, only when the
//! Schematic is meant to change:
//! - `schematic_canvas_shapes.txt`: the canvas's shapes, compared as a
//!   sorted list (the move may paint the same shapes in another order);
//! - `schematic_canvas_gestures.txt`: per scripted gesture, the command
//!   lines each frame ran, then the status, the selected item, which nodes
//!   and wires are lit, and where the piece node sits on screen.
use crate::Operandi;
use crate::tests::box_app;
use eframe::egui::epaint::{ClippedShape, Shape};
use eframe::egui::{
    self, CentralPanel, Context, Event, Frame, Key, Modifiers, MouseWheelUnit, PointerButton, Pos2,
    Rect, Vec2, pos2, vec2,
};
use operandi_core::schematic_layout::{ADD, Metrics};
use operandi_core::schematic_pages::PageId;

const SIZE: Vec2 = vec2(1000., 640.);

const SHAPES: &str = include_str!("schematic_canvas_shapes.txt");
const GESTURES: &str = include_str!("schematic_canvas_gestures.txt");
const SHAPES_PATH: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/src/rigging/schematic_canvas_shapes.txt"
);
const GESTURES_PATH: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/src/rigging/schematic_canvas_gestures.txt"
);

/// Where each node sits on the page (its top-left corner, page units).
const ITEM_A: [f32; 2] = [0., 0.];
const PIECE: [f32; 2] = [300., 0.];
const ITEM_B: [f32; 2] = [600., 0.];

/// The scene: three items; a Math modifier on the second, wired from the
/// first item's pos.X into its A and out to the third's rot.Y; a direct
/// link into the third's scl.Z from the second item, which isn't on the
/// page (a stub). One saved workspace holds the first item, the modifier
/// and the third item.
pub(super) struct Scene {
    pub(super) a: Operandi,
    pub(super) ids: [u64; 3],
    piece: u64,
}

fn scene() -> Scene {
    crate::anim_switch::set_for_test(true);
    let mut a = box_app();
    // These pin the expanded look (every port on its row); compact
    // nodes have their own tests (`schematic_display_tests.rs`).
    a.ui_preferences.graph_compact = false;
    a.editor.scene.new_mesh().unwrap();
    a.editor.scene.new_mesh().unwrap();
    let all: Vec<u64> = a.editor.scene.items.iter().map(|i| i.id).collect();
    let ids = [all[0], all[1], all[2]];
    let run = |a: &mut Operandi, line: String| {
        a.execute(&line);
        assert!(
            a.history.log.records.back().is_some_and(|r| r.ok),
            "{line}: {}",
            a.status
        );
    };
    run(
        &mut a,
        format!("operandi.rig.modifierAdd kind:math item:{}", ids[1]),
    );
    let piece = a.editor.scene.animation.rig.pieces[0].id;
    run(
        &mut a,
        format!(
            "operandi.rig.modifierSet piece:{piece} inputs:A={}:pos.X",
            ids[0]
        ),
    );
    run(
        &mut a,
        format!(
            "operandi.rig.modifierSet piece:{piece} output:{}:rot.Y",
            ids[2]
        ),
    );
    run(
        &mut a,
        format!(
            "operandi.rig.linkAdd driven:{}:scl.Z driver:{}:pos.X",
            ids[2], ids[1]
        ),
    );
    let place = |k: String, p: [f32; 2]| format!("{k}@{}/{}", p[0], p[1]);
    run(
        &mut a,
        format!(
            "operandi.rig.workspaceAdd name:W place:{{{},{},{}}}",
            place(format!("item:{}", ids[0]), ITEM_A),
            place(format!("piece:{piece}"), PIECE),
            place(format!("item:{}", ids[2]), ITEM_B),
        ),
    );
    Scene { a, ids, piece }
}

/// The Schematic docked in a window, and the history line count before
/// the last frame.
pub(super) struct Rig {
    pub(super) ctx: Context,
    pub(super) s: Scene,
    seen: usize,
    /// Modifier keys held in every frame (step 5B's Shift and Cmd drags).
    pub(super) mods: Modifiers,
}

impl Rig {
    pub(super) fn new() -> Self {
        let ctx = Context::default();
        crate::theme::install(&ctx);
        // Pin egui's own fonts: the theme installs the system face on
        // macOS (FONT-001) and egui's fallback elsewhere, so text widths
        // and heights (and with them where labels land) would differ per
        // machine. The Schematic's layout itself doesn't depend on that.
        ctx.set_fonts(egui::FontDefinitions::default());
        let s = scene();
        let seen = s.a.history.log.records.len();
        let mut rig = Self {
            ctx,
            s,
            seen,
            mods: Modifiers::NONE,
        };
        rig.frame(vec![]);
        rig.frame(vec![]);
        let ws = rig.s.a.editor.scene.animation.rig.workspaces[0].id;
        assert_eq!(rig.s.a.schematic.page, Some(PageId::Saved(ws)));
        rig
    }

    /// One frame of the Schematic filling the window: its shapes, and the
    /// lines it ran.
    pub(super) fn frame(&mut self, events: Vec<Event>) -> (Vec<Shape>, Vec<String>) {
        let raw = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SIZE)),
            events,
            modifiers: self.mods,
            ..Default::default()
        };
        let a = &mut self.s.a;
        let out = self.ctx.run(raw, |ctx| {
            CentralPanel::default()
                .frame(Frame::NONE)
                .show(ctx, |ui| a.schematic_panel(ui));
        });
        let records = &self.s.a.history.log.records;
        let lines = records
            .iter()
            .skip(self.seen)
            .map(|r| format!("{}{}", r.line, if r.ok { "" } else { " (refused)" }))
            .collect();
        self.seen = records.len();
        let mut shapes = vec![];
        for ClippedShape { shape, .. } in out.shapes {
            flatten(shape, &mut shapes);
        }
        (shapes, lines)
    }

    /// A frame where the Schematic isn't drawn (its panel closed).
    fn blank(&mut self, events: Vec<Event>) {
        let raw = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SIZE)),
            events,
            ..Default::default()
        };
        let _ = self.ctx.run(raw, |ctx| {
            CentralPanel::default().show(ctx, |_| {});
        });
    }

    /// The canvas's rectangle: the largest rect filled with the extreme
    /// background colour.
    pub(super) fn canvas(&mut self) -> Rect {
        let bg = self.ctx.style().visuals.extreme_bg_color;
        let (shapes, _) = self.frame(vec![]);
        shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Rect(r) if r.fill == bg => Some(r.rect),
                _ => None,
            })
            .max_by(|a, b| a.area().total_cmp(&b.area()))
            .expect("the canvas background")
    }

    /// A node's key on the page.
    pub(super) fn item(&self, k: usize) -> String {
        format!("item:{}", self.s.ids[k])
    }

    pub(super) fn piece_key(&self) -> String {
        format!("piece:{}", self.s.piece)
    }

    /// The channel link's node, which the page shows for the direct link.
    fn link_key(&mut self) -> String {
        let page = self.s.a.schematic.page.expect("a page");
        let view = self.s.a.schematic_page(page);
        let n = view
            .schematic
            .nodes
            .iter()
            .find(|n| n.label == "Channel Link");
        n.expect("the channel link node").key.clone()
    }
}

fn flatten(shape: Shape, out: &mut Vec<Shape>) {
    match shape {
        Shape::Vec(v) => v.into_iter().for_each(|s| flatten(s, out)),
        Shape::Noop => {}
        s => out.push(s),
    }
}

/// A shape as one line of text, numbers to a tenth of a point.
fn describe(shape: &Shape) -> String {
    let p = |p: Pos2| format!("({:.1},{:.1})", p.x, p.y);
    match shape {
        Shape::Rect(r) => format!(
            "rect {}-{} round {:?} fill {:?} stroke {:.1} {:?} {:?}",
            p(r.rect.min),
            p(r.rect.max),
            r.corner_radius,
            r.fill,
            r.stroke.width,
            r.stroke.color,
            r.stroke_kind
        ),
        Shape::Circle(c) => format!(
            "circle {} r {:.2} fill {:?} stroke {:.1} {:?}",
            p(c.center),
            c.radius,
            c.fill,
            c.stroke.width,
            c.stroke.color
        ),
        Shape::LineSegment { points, stroke } => format!(
            "line {} {} stroke {:.2} {:?}",
            p(points[0]),
            p(points[1]),
            stroke.width,
            stroke.color
        ),
        Shape::Text(t) => {
            let format = &t.galley.job.sections[0].format;
            format!(
                "text {} {:?} size {:.2} {:?}",
                p(t.pos),
                t.galley.text(),
                format.font_id.size,
                format.color
            )
        }
        Shape::CubicBezier(b) => format!(
            "bezier {} {} {} {} stroke {:.2} {:?}",
            p(b.points[0]),
            p(b.points[1]),
            p(b.points[2]),
            p(b.points[3]),
            b.stroke.width,
            b.stroke.color
        ),
        Shape::Path(path) => format!(
            "path {} points from {} closed {} fill {:?} stroke {:?}",
            path.points.len(),
            path.points.first().map_or(String::new(), |q| p(*q)),
            path.closed,
            path.fill,
            path.stroke
        ),
        other => format!("other {other:?}"),
    }
}

/// Compares `now` with a recorded file, or writes it when recording.
fn check_recorded(now: &str, recorded: &str, path: &str, sorted: bool) {
    if std::env::var_os("OPERANDI_RECORD_SCHEMATIC").is_some() {
        std::fs::write(path, now).expect("write the recording");
        return;
    }
    let want = recorded.replace("\r\n", "\n");
    let (mut a, mut b): (Vec<&str>, Vec<&str>) = (now.lines().collect(), want.lines().collect());
    if sorted {
        a.sort_unstable();
        b.sort_unstable();
    }
    for (i, (x, y)) in a.iter().zip(&b).enumerate() {
        assert_eq!(x, y, "line {} differs ({path})", i + 1);
    }
    assert_eq!(a.len(), b.len(), "line count ({path})");
}

/// The shapes inside the canvas at `zoom`, with the piece node selected.
fn painted_at(zoom: f32) -> Vec<String> {
    let mut rig = Rig::new();
    let canvas = rig.canvas();
    // Zoom about the canvas's origin with the wheel is not exact; set the
    // view by pinching about the page origin instead.
    let origin = canvas.min + vec2(20., 20.);
    rig.frame(vec![Event::PointerMoved(origin), Event::Zoom(zoom)]);
    let piece = rig.piece_key();
    let at = rig.node_screen(&piece).expect("the piece node");
    click(
        &mut rig,
        &mut Log(vec![]),
        PointerButton::Primary,
        at + vec2(80., 8.) * zoom,
    );
    rig.frame(vec![Event::PointerMoved(pos2(1., 1.))]);
    let (shapes, _) = rig.frame(vec![]);
    shapes
        .iter()
        .filter(|s| canvas.contains(s.visual_bounding_rect().center()))
        .map(|s| format!("zoom {zoom}: {}", describe(s)))
        .collect()
}

#[test]
fn the_schematic_paints_the_same_shapes_at_three_zooms() {
    let lines: Vec<String> = [1., 0.5, 2.].into_iter().flat_map(painted_at).collect();
    let now = lines.join("\n") + "\n";
    check_recorded(&now, SHAPES, SHAPES_PATH, true);
}

// -- Scripted gestures --------------------------------------------------

impl Rig {
    /// Where a node's top-left corner is on screen now, read from its
    /// label (drawn at the corner plus (6, 4) times the zoom, 13 points
    /// times the zoom tall).
    pub(super) fn node_screen(&mut self, key: &str) -> Option<Pos2> {
        let label = self
            .s
            .a
            .schematic_page(self.s.a.schematic.page?)
            .schematic
            .nodes
            .iter()
            .find(|n| n.key == key)?
            .label
            .clone();
        let (shapes, _) = self.frame(vec![]);
        shapes.iter().find_map(|s| match s {
            Shape::Text(t) if t.galley.text() == label => {
                let zoom = t.galley.job.sections[0].format.font_id.size / 13.;
                Some(t.pos - vec2(6., 4.) * zoom)
            }
            _ => None,
        })
    }

    /// A port on screen at zoom 1 with the view as it starts.
    pub(super) fn port(&mut self, key: &str, port: &str, output: bool) -> Pos2 {
        let page = self.s.a.schematic.page.expect("a page");
        let view = self.s.a.schematic_page(page);
        let n = view
            .schematic
            .nodes
            .iter()
            .find(|n| n.key == key)
            .expect(key);
        let m = Metrics::default();
        let y = m.port_y(n, port, output).expect(port);
        let corner = self.node_screen(key).expect(key);
        if port == ADD {
            // The IN / OUT "+" buttons sit in the bottom row, inset from
            // the corners by `BUTTON_IN` plus their radius (dots.rs).
            let inset = 8. + 7.;
            return corner + vec2(if output { m.node_w - inset } else { inset }, y);
        }
        corner + vec2(if output { m.node_w } else { 0. }, y)
    }

    /// Inside a node's title row.
    pub(super) fn on_node(&mut self, key: &str) -> Pos2 {
        self.node_screen(key).expect(key) + vec2(80., 8.)
    }
}

pub(super) fn button(
    at: Pos2,
    button: PointerButton,
    pressed: bool,
    modifiers: Modifiers,
) -> Event {
    Event::PointerButton {
        pos: at,
        button,
        pressed,
        modifiers,
    }
}

pub(super) fn key(key: Key) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    }
}

/// What a script recorded: one line per frame that ran lines, then the
/// end state.
struct Log(Vec<String>);

impl Log {
    fn frame(&mut self, rig: &mut Rig, events: Vec<Event>) {
        let (_, lines) = rig.frame(events);
        let n = self.0.len();
        for l in &lines {
            self.0.push(format!("  frame {n}: {l}"));
        }
        if lines.is_empty() {
            self.0.push(format!("  frame {n}: -"));
        }
    }

    fn end(mut self, rig: &mut Rig) -> Vec<String> {
        let (shapes, _) = rig.frame(vec![Event::PointerMoved(pos2(1., 1.))]);
        let accent = crate::theme::orange();
        let lit = shapes
            .iter()
            .filter(
                |s| matches!(s, Shape::Rect(r) if r.stroke.width == 2. && r.stroke.color == accent),
            )
            .count();
        let wire_accent = egui::epaint::ColorMode::Solid(accent);
        let lit_wires = shapes
            .iter()
            .filter(|s| matches!(s, Shape::CubicBezier(b) if b.stroke.color == wire_accent))
            .count();
        let delete_wire = shapes
            .iter()
            // Step 5B: the toolbar's Delete covers every selected wire and
            // node (it was "Delete Wire" for the one picked wire).
            .any(|s| matches!(s, Shape::Text(t) if t.galley.text() == "Delete"));
        let piece = rig.piece_key();
        let at = rig.node_screen(&piece);
        let zoom = shapes.iter().find_map(|s| match s {
            Shape::Text(t) if t.galley.text() == "Math" => {
                Some(t.galley.job.sections[0].format.font_id.size / 13.)
            }
            _ => None,
        });
        let a = &rig.s.a;
        self.0.push(format!(
            "  status {:?}, item {:?}, lit nodes {lit}, lit wires {lit_wires}, Delete Wire {delete_wire}",
            a.status, a.editor.scene.selection.item
        ));
        self.0.push(format!(
            "  piece at {:?}, zoom {:?}",
            at.map(|p| (format!("{:.2}", p.x), format!("{:.2}", p.y))),
            zoom.map(|z| format!("{z:.4}"))
        ));
        // A drop on "+" waits in the channel picker for the channel.
        let picker = egui::LayerId::new(egui::Order::Foreground, egui::Id::new("schematic-pick"));
        if rig.ctx.memory(|m| m.areas().is_visible(&picker)) {
            self.0.push("  the channel picker is open".into());
        }
        self.0
    }
}

/// How far the first move of a scripted drag goes: just past egui's
/// 6-point click distance, so the drag starts there, still inside the
/// 7-point port radius (the Schematic hit-tests where the drag starts).
pub(super) const FIRST_STEP: f32 = 6.5;

fn drag_with(
    rig: &mut Rig,
    log: &mut Log,
    which: PointerButton,
    mods: Modifiers,
    from: Pos2,
    to: Pos2,
) {
    let first = from + (to - from).normalized() * FIRST_STEP;
    log.frame(rig, vec![Event::PointerMoved(from)]);
    log.frame(rig, vec![button(from, which, true, mods)]);
    log.frame(rig, vec![Event::PointerMoved(first)]);
    log.frame(rig, vec![Event::PointerMoved(to)]);
    log.frame(rig, vec![button(to, which, false, mods)]);
    log.frame(rig, vec![]);
}

fn drag(rig: &mut Rig, log: &mut Log, which: PointerButton, from: Pos2, to: Pos2) {
    drag_with(rig, log, which, Modifiers::NONE, from, to);
}

fn click(rig: &mut Rig, log: &mut Log, which: PointerButton, p: Pos2) {
    log.frame(rig, vec![Event::PointerMoved(p)]);
    log.frame(rig, vec![button(p, which, true, Modifiers::NONE)]);
    log.frame(rig, vec![button(p, which, false, Modifiers::NONE)]);
}

fn double_click(rig: &mut Rig, log: &mut Log, p: Pos2) {
    click(rig, log, PointerButton::Primary, p);
    log.frame(
        rig,
        vec![button(p, PointerButton::Primary, true, Modifiers::NONE)],
    );
    log.frame(
        rig,
        vec![button(p, PointerButton::Primary, false, Modifiers::NONE)],
    );
}

/// Empty canvas, far from the nodes.
fn empty(rig: &mut Rig) -> Pos2 {
    let c = rig.canvas();
    c.max - vec2(60., 60.)
}

type Script = (&'static str, fn(&mut Rig, &mut Log));

fn scripts() -> Vec<Script> {
    vec![
        ("click a piece node selects it", |r, l| {
            let p = r.on_node(&r.piece_key());
            click(r, l, PointerButton::Primary, p);
        }),
        ("click an item node selects the item (SC-70)", |r, l| {
            let p = r.on_node(&r.item(2));
            click(r, l, PointerButton::Primary, p);
        }),
        ("click empty space clears the node and wire", |r, l| {
            let p = r.on_node(&r.piece_key());
            click(r, l, PointerButton::Primary, p);
            let e = empty(r);
            click(r, l, PointerButton::Primary, e);
        }),
        ("click a wire selects it", |r, l| {
            let a = r.port(&r.piece_key(), "out", true);
            let b = r.port(&r.item(2), "rot.Y", false);
            let mid = a + (b - a) * 0.5;
            click(r, l, PointerButton::Primary, mid);
        }),
        ("Delete deletes the selected wire", |r, l| {
            let a = r.port(&r.piece_key(), "out", true);
            let b = r.port(&r.item(2), "rot.Y", false);
            let mid = a + (b - a) * 0.5;
            click(r, l, PointerButton::Primary, mid);
            l.frame(r, vec![key(Key::Delete)]);
        }),
        (
            "Backspace takes the selected node off the page (SC-41)",
            |r, l| {
                let p = r.on_node(&r.piece_key());
                click(r, l, PointerButton::Primary, p);
                l.frame(r, vec![key(Key::Backspace)]);
            },
        ),
        (
            "Delete with the pointer off the canvas does nothing",
            |r, l| {
                let p = r.on_node(&r.piece_key());
                click(r, l, PointerButton::Primary, p);
                l.frame(r, vec![Event::PointerGone]);
                l.frame(r, vec![key(Key::Delete)]);
            },
        ),
        ("drag a node saves its place once, on release", |r, l| {
            let p = r.on_node(&r.piece_key());
            drag(r, l, PointerButton::Primary, p, p + vec2(40., 60.));
        }),
        ("drag a node out and back", |r, l| {
            let p = r.on_node(&r.piece_key());
            l.frame(r, vec![Event::PointerMoved(p)]);
            l.frame(
                r,
                vec![button(p, PointerButton::Primary, true, Modifiers::NONE)],
            );
            l.frame(r, vec![Event::PointerMoved(p + vec2(FIRST_STEP, 0.))]);
            l.frame(r, vec![Event::PointerMoved(p + vec2(80., 0.))]);
            l.frame(r, vec![Event::PointerMoved(p)]);
            l.frame(
                r,
                vec![button(p, PointerButton::Primary, false, Modifiers::NONE)],
            );
        }),
        (
            "middle-drag a node cuts, never moves it (NG-184a)",
            |r, l| {
                let p = r.on_node(&r.piece_key());
                drag(r, l, PointerButton::Middle, p, p + vec2(40., 60.));
            },
        ),
        ("right-drag a node pans", |r, l| {
            let p = r.on_node(&r.piece_key());
            drag(r, l, PointerButton::Secondary, p, p + vec2(40., 60.));
        }),
        ("drag empty space selects (NG-162)", |r, l| {
            let e = empty(r);
            drag(r, l, PointerButton::Primary, e, e - vec2(50., 30.));
        }),
        (
            "drag from an output onto + opens the channel picker",
            |r, l| {
                let a = r.port(&r.item(0), "pos.X", true);
                let b = r.port(&r.item(2), ADD, false);
                drag(r, l, PointerButton::Primary, a, b);
            },
        ),
        (
            "drag from an output onto a node's input wires a link",
            |r, l| {
                let a = r.port(&r.item(0), "pos.X", true);
                let b = r.port(&r.item(2), "scl.Z", false);
                drag(r, l, PointerButton::Primary, a, b);
            },
        ),
        (
            "drag from an output onto another output does nothing",
            |r, l| {
                let a = r.port(&r.item(0), "pos.X", true);
                let b = r.port(&r.piece_key(), "out", true);
                drag(r, l, PointerButton::Primary, a, b);
            },
        ),
        (
            "drag from an output onto empty space does nothing",
            |r, l| {
                let a = r.port(&r.item(0), "pos.X", true);
                let e = empty(r);
                drag(r, l, PointerButton::Primary, a, e);
            },
        ),
        // Inputs draw wires too (Sylvain, 2026-12-16): the node stays.
        ("drag from an input draws a wire, not a move", |r, l| {
            let a = r.port(&r.piece_key(), "A", false) + vec2(3., 0.);
            drag(r, l, PointerButton::Primary, a, a + vec2(30., 40.));
        }),
        ("drag from an input onto an output wires a link", |r, l| {
            let a = r.port(&r.piece_key(), "A", false);
            let b = r.port(&r.item(0), "pos.X", true);
            drag(r, l, PointerButton::Primary, a, b);
        }),
        ("a drag pressed on a port but started off it", |r, l| {
            // Pressed on the output, moving left into the node: the drag
            // starts 9 points away, off the port's 7-point radius.
            let a = r.port(&r.item(0), "pos.X", true);
            let to = a - vec2(60., 0.);
            l.frame(r, vec![Event::PointerMoved(a)]);
            l.frame(
                r,
                vec![button(a, PointerButton::Primary, true, Modifiers::NONE)],
            );
            l.frame(r, vec![Event::PointerMoved(a - vec2(9., 0.))]);
            l.frame(r, vec![Event::PointerMoved(to)]);
            l.frame(
                r,
                vec![button(to, PointerButton::Primary, false, Modifiers::NONE)],
            );
        }),
        (
            "double-click a stub brings its node beside (SC-14)",
            |r, l| {
                // The channel link's driver input: its driver item isn't
                // on the page.
                let link = r.link_key();
                let p = r.port(&link, "driver", false);
                double_click(r, l, p);
            },
        ),
        ("right-click a node opens its menu", |r, l| {
            let p = r.on_node(&r.piece_key());
            click(r, l, PointerButton::Secondary, p);
            l.frame(r, vec![]);
        }),
        ("wheel zooms about the pointer", |r, l| {
            let p = r.on_node(&r.piece_key());
            l.frame(r, vec![Event::PointerMoved(p)]);
            l.frame(
                r,
                vec![Event::MouseWheel {
                    unit: MouseWheelUnit::Point,
                    delta: vec2(0., 100.),
                    modifiers: Modifiers::NONE,
                }],
            );
            l.frame(r, vec![]);
        }),
        ("pinch zooms, held at 0.1", |r, l| {
            let p = r.on_node(&r.piece_key());
            l.frame(r, vec![Event::PointerMoved(p)]);
            l.frame(r, vec![Event::Zoom(100.)]);
            l.frame(r, vec![Event::Zoom(0.0001)]);
        }),
        ("Fit frames the page (SC-66)", |r, l| {
            r.s.a.execute("operandi.rig.schematicFit");
            l.frame(r, vec![]);
            l.frame(r, vec![]);
        }),
        ("Fit selected frames the selected node", |r, l| {
            let p = r.on_node(&r.piece_key());
            click(r, l, PointerButton::Primary, p);
            r.s.a.execute("operandi.rig.schematicFit selected:true");
            l.frame(r, vec![]);
            l.frame(r, vec![]);
        }),
        ("a node drag interrupted by the panel closing", |r, l| {
            let p = r.on_node(&r.piece_key());
            l.frame(r, vec![Event::PointerMoved(p)]);
            l.frame(
                r,
                vec![button(p, PointerButton::Primary, true, Modifiers::NONE)],
            );
            l.frame(r, vec![Event::PointerMoved(p + vec2(FIRST_STEP, 0.))]);
            l.frame(r, vec![Event::PointerMoved(p + vec2(40., 0.))]);
            r.blank(vec![Event::PointerMoved(p + vec2(60., 0.))]);
            r.blank(vec![button(
                p + vec2(60., 0.),
                PointerButton::Primary,
                false,
                Modifiers::NONE,
            )]);
            r.blank(vec![]);
            l.0.push("  (panel not drawn for three frames; released)".into());
            l.frame(r, vec![Event::PointerMoved(p + vec2(60., 0.))]);
            l.frame(r, vec![]);
            // A later, unrelated drag on empty space pans: the lost node
            // drag was dropped, so the node stays at its saved place.
            // (Before the fix, the stale move carried on here and moved
            // the node.)
            let e = empty(r);
            drag(r, l, PointerButton::Primary, e, e - vec2(20., 0.));
        }),
        ("a wire drag interrupted by the panel closing", |r, l| {
            let a = r.port(&r.item(0), "pos.X", true);
            l.frame(r, vec![Event::PointerMoved(a)]);
            l.frame(
                r,
                vec![button(a, PointerButton::Primary, true, Modifiers::NONE)],
            );
            l.frame(r, vec![Event::PointerMoved(a + vec2(FIRST_STEP, 0.))]);
            r.blank(vec![Event::PointerMoved(a + vec2(60., 0.))]);
            r.blank(vec![button(
                a + vec2(60., 0.),
                PointerButton::Primary,
                false,
                Modifiers::NONE,
            )]);
            r.blank(vec![]);
            l.0.push("  (panel not drawn for three frames; released)".into());
            l.frame(r, vec![]);
        }),
    ]
}

#[test]
fn every_schematic_gesture_does_what_it_did() {
    let mut out = vec![];
    for (name, script) in scripts() {
        let mut rig = Rig::new();
        let mut log = Log(vec![]);
        script(&mut rig, &mut log);
        out.push(format!("## {name}"));
        // Frames that ran nothing are left out: only what changed shows.
        out.extend(
            log.end(&mut rig)
                .into_iter()
                .filter(|l| !l.ends_with(": -")),
        );
    }
    let now = out.join("\n") + "\n";
    check_recorded(&now, GESTURES, GESTURES_PATH, false);
}
