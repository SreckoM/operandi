//! A Schematic drag that ends while the Schematic isn't drawn (its panel
//! closed, or another tab in front) never sees its own release. Whatever
//! it left behind must not carry on into the next, unrelated drag: before
//! the fix, a later drag on empty space moved the lost node and saved a
//! `schematicPlace` line for it (One Schematic step 4, decision D-A).
use crate::Operandi;
use crate::tests::box_app;
use eframe::egui::epaint::Shape;
use eframe::egui::{
    self, CentralPanel, Context, Event, Frame, Modifiers, PointerButton, Pos2, Rect, Vec2, vec2,
};
use operandi_core::schematic_layout::Metrics;

const SIZE: Vec2 = vec2(1000., 640.);

/// Where each node sits on the page (its top-left corner, page units).
const ITEM_A: [f32; 2] = [0., 0.];
const PIECE: [f32; 2] = [300., 0.];

/// Just past egui's 6-point click distance, so a drag starts on the first
/// move, still inside the 7-point port radius.
const FIRST_STEP: f32 = 6.5;

/// Two items, a Math modifier on the second wired from the first's pos.X,
/// and one saved workspace showing the first item and the modifier.
struct Rig {
    ctx: Context,
    a: Operandi,
    item: u64,
    piece: u64,
}

impl Rig {
    fn new() -> Self {
        crate::anim_switch::set_for_test(true);
        let mut a = box_app();
        // Its empty drag lands where the minimap sits (it has its own tests).
        a.ui_preferences.graph_minimap = false;
        a.editor.scene.new_mesh().unwrap();
        let ids: Vec<u64> = a.editor.scene.items.iter().map(|i| i.id).collect();
        let (item, owner) = (ids[0], ids[1]);
        a.execute(&format!("operandi.rig.modifierAdd kind:math item:{owner}"));
        let piece = a.editor.scene.animation.rig.pieces[0].id;
        let place = |k: String, p: [f32; 2]| format!("{k}@{}/{}", p[0], p[1]);
        for line in [
            format!("operandi.rig.modifierSet piece:{piece} inputs:A={item}:pos.X"),
            format!(
                "operandi.rig.workspaceAdd name:W place:{{{},{}}}",
                place(format!("item:{item}"), ITEM_A),
                place(format!("piece:{piece}"), PIECE),
            ),
        ] {
            a.execute(&line);
            assert!(
                a.history.log.records.back().is_some_and(|r| r.ok),
                "{line}: {}",
                a.status
            );
        }
        let ctx = Context::default();
        crate::theme::install(&ctx);
        let mut rig = Self {
            ctx,
            a,
            item,
            piece,
        };
        rig.frame(vec![]);
        rig.frame(vec![]);
        rig
    }

    fn raw(events: Vec<Event>) -> egui::RawInput {
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SIZE)),
            events,
            ..Default::default()
        }
    }

    /// One frame of the Schematic filling the window: its shapes.
    fn frame(&mut self, events: Vec<Event>) -> Vec<Shape> {
        let a = &mut self.a;
        let out = self.ctx.run(Self::raw(events), |ctx| {
            CentralPanel::default()
                .frame(Frame::NONE)
                .show(ctx, |ui| a.schematic_panel(ui));
        });
        out.shapes.into_iter().map(|c| c.shape).collect()
    }

    /// A frame where the Schematic isn't drawn (its panel closed).
    fn blank(&mut self, events: Vec<Event>) {
        let _ = self.ctx.run(Self::raw(events), |ctx| {
            CentralPanel::default().show(ctx, |_| {});
        });
    }

    /// Where a node's top-left corner is on screen, read from its title
    /// (drawn at the corner plus (6, 4) at zoom 1).
    fn corner(&mut self, key: &str) -> Pos2 {
        let page = self.a.schematic.page.expect("a page");
        let view = self.a.schematic_page(page);
        let node = view.schematic.nodes.iter().find(|n| n.key == key);
        let label = node.expect(key).label.clone();
        let shapes = self.frame(vec![]);
        let pos = shapes.iter().find_map(|s| match s {
            Shape::Text(t) if t.galley.text() == label => Some(t.pos),
            _ => None,
        });
        pos.expect(key) - vec2(6., 4.)
    }

    fn piece_key(&self) -> String {
        format!("piece:{}", self.piece)
    }

    /// The modifier's saved place on the workspace.
    fn saved_piece_place(&self) -> [f32; 2] {
        let ws = &self.a.editor.scene.animation.rig.workspaces[0];
        let key = self.piece_key();
        let p = ws.nodes.iter().find(|p| p.key == key).expect("placed");
        [p.x, p.y]
    }

    /// Empty canvas, far from the nodes.
    fn empty(&self) -> Pos2 {
        SIZE.to_pos2() - vec2(60., 60.)
    }

    /// Lines the history ran since `from`.
    fn lines_since(&self, from: usize) -> Vec<String> {
        let records = self.a.history.log.records.iter().skip(from);
        records.map(|r| r.line.clone()).collect()
    }

    /// Press at `from`, start dragging toward `to`, then lose the release:
    /// the Schematic isn't drawn for three frames, while the button comes
    /// up somewhere else.
    fn lose_drag(&mut self, from: Pos2, to: Pos2) {
        let first = from + (to - from).normalized() * FIRST_STEP;
        self.frame(vec![Event::PointerMoved(from)]);
        self.frame(vec![button(from, true)]);
        self.frame(vec![Event::PointerMoved(first)]);
        self.frame(vec![Event::PointerMoved(to)]);
        self.blank(vec![Event::PointerMoved(to + vec2(20., 0.))]);
        self.blank(vec![button(to + vec2(20., 0.), false)]);
        self.blank(vec![]);
        self.frame(vec![Event::PointerMoved(to + vec2(20., 0.))]);
        self.frame(vec![]);
    }

    /// A whole primary drag on empty space.
    fn drag_empty(&mut self) {
        let from = self.empty();
        let to = from - vec2(20., 0.);
        self.frame(vec![Event::PointerMoved(from)]);
        self.frame(vec![button(from, true)]);
        self.frame(vec![Event::PointerMoved(from - vec2(FIRST_STEP, 0.))]);
        self.frame(vec![Event::PointerMoved(to)]);
        self.frame(vec![button(to, false)]);
        self.frame(vec![]);
    }
}

fn button(at: Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    }
}

#[test]
fn a_node_drag_lost_while_hidden_does_not_move_the_node_on_the_next_drag() {
    let mut rig = Rig::new();
    let piece = rig.piece_key();
    let before = rig.corner(&piece);
    let seen = rig.a.history.log.records.len();
    let grab = before + vec2(80., 8.);
    rig.lose_drag(grab, grab + vec2(40., 0.));
    rig.drag_empty();
    let ran = rig.lines_since(seen);
    assert!(
        !ran.iter().any(|l| l.contains("schematicPlace")),
        "no place is saved for the lost drag: {ran:?}"
    );
    assert_eq!(rig.saved_piece_place(), PIECE);
    // The empty drag is a selection drag now (NG-162, One Schematic step
    // 5B; it panned before): the page and the node stay put.
    let after = rig.corner(&piece);
    assert_eq!(after, before);
}

#[test]
fn a_wire_drag_lost_while_hidden_does_not_wire_on_the_next_drag() {
    let mut rig = Rig::new();
    let item = format!("item:{}", rig.item);
    let m = Metrics::default();
    let node = {
        let page = rig.a.schematic.page.expect("a page");
        let view = rig.a.schematic_page(page);
        let n = view.schematic.nodes.iter().find(|n| n.key == item);
        n.expect("item node").clone()
    };
    let y = m.port_y(&node, "pos.X", true).expect("pos.X output");
    let out = rig.corner(&item) + vec2(m.node_w, y);
    let wires = operandi_core::rig_schematic::build(&rig.a.editor.scene)
        .wires
        .len();
    let seen = rig.a.history.log.records.len();
    rig.lose_drag(out, out + vec2(120., 40.));
    rig.drag_empty();
    let ran = rig.lines_since(seen);
    assert!(ran.is_empty(), "nothing runs: {ran:?}");
    let now = operandi_core::rig_schematic::build(&rig.a.editor.scene);
    assert_eq!(now.wires.len(), wires);
}
