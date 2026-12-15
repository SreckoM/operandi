//! Kit driver wires in the rig Schematic: drawn like other wires, but a
//! click never picks one (they belong to the kit's driver stack, not to a
//! rig piece). Pinned before One Schematic step 4 moves the Schematic onto
//! the shared canvas (`Wire::ignores_pointer`, G4). The driver is a
//! synthetic, unregistered kind, so no kit has to be installed: the
//! Schematic shows it as "Driver unavailable" with its saved wiring.
use crate::Operandi;
use crate::tests::box_app;
use eframe::egui::epaint::Shape;
use eframe::egui::{
    self, CentralPanel, Context, Event, Frame, Modifiers, PointerButton, Pos2, Rect, Vec2, vec2,
};
use operandi_core::editor::kit_edit::EditPlan;
use operandi_core::schematic_layout::Metrics;

const SIZE: Vec2 = vec2(1000., 640.);

/// The synthetic driver's kind, which no kit registers.
const KIND: &str = "test.synthetic";

/// Two items; a kit driver on the second reads the first's pos.X and
/// drives its own rot.Z. One workspace shows the first item, the driver
/// and the second item side by side.
struct Rig {
    ctx: Context,
    a: Operandi,
    source: u64,
    owner: u64,
}

impl Rig {
    fn new() -> Self {
        crate::anim_switch::set_for_test(true);
        let mut a = box_app();
        a.ui_preferences.graph_compact = false;
        a.editor.scene.new_mesh().unwrap();
        let ids: Vec<u64> = a.editor.scene.items.iter().map(|i| i.id).collect();
        let (source, owner) = (ids[0], ids[1]);
        // The same saved form `operandi.kit.driverStack` takes, replayed as
        // the plan that command builds (a typed line can't carry the JSON).
        let plan: EditPlan = serde_json::from_value(serde_json::json!({
            "operations": [{
                "kind": "set_drivers",
                "item": owner,
                "drivers": [{
                    "kind": KIND,
                    "version": 1,
                    "settings": {},
                    "inputs": [{"item": source, "key": "pos.X"}],
                    "outputs": [{"channel": "rot.Z", "mix": {"mode": "override"}}],
                }],
            }],
        }))
        .unwrap();
        plan.replay(&mut a.editor).unwrap();
        let line = format!(
            "operandi.rig.workspaceAdd name:K place:{{item:{source}@0/0,driver:{owner}:0@300/0,item:{owner}@600/0}}"
        );
        a.execute(&line);
        assert!(
            a.history.log.records.back().is_some_and(|r| r.ok),
            "{line}: {}",
            a.status
        );
        let ctx = Context::default();
        crate::theme::install(&ctx);
        let mut rig = Self {
            ctx,
            a,
            source,
            owner,
        };
        rig.frame(vec![]);
        rig.frame(vec![]);
        rig
    }

    /// One frame of the Schematic filling the window: its shapes.
    fn frame(&mut self, events: Vec<Event>) -> Vec<Shape> {
        let raw = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SIZE)),
            events,
            ..Default::default()
        };
        let a = &mut self.a;
        let out = self.ctx.run(raw, |ctx| {
            CentralPanel::default()
                .frame(Frame::NONE)
                .show(ctx, |ui| a.schematic_panel(ui));
        });
        let mut shapes = vec![];
        for c in out.shapes {
            flatten(c.shape, &mut shapes);
        }
        shapes
    }

    /// A node's top-left corner on screen, read from its title (drawn at
    /// the corner plus (6, 4) at zoom 1), and the node.
    fn node(&mut self, key: &str) -> (Pos2, operandi_core::rig_schematic::Node) {
        let page = self.a.schematic.page.expect("a page");
        let view = self.a.schematic_page(page);
        let node = view.schematic.nodes.iter().find(|n| n.key == key);
        let node = node.expect(key).clone();
        let shapes = self.frame(vec![]);
        let at = shapes.iter().find_map(|s| match s {
            Shape::Text(t) if t.galley.text() == node.label => Some(t.pos),
            _ => None,
        });
        (at.expect(key) - vec2(6., 4.), node)
    }

    /// A port on screen.
    fn port(&mut self, key: &str, port: &str, output: bool) -> Pos2 {
        let (corner, node) = self.node(key);
        let m = Metrics::default();
        let y = m.port_y(&node, port, output).expect(port);
        corner + vec2(if output { m.node_w } else { 0. }, y)
    }

    /// The middle of the wire from the source's pos.X into the driver: a
    /// wire's handles leave both ends level and equally far, so its curve
    /// passes through the middle of its ends.
    fn kit_wire_middle(&mut self) -> Pos2 {
        let from = self.port(&format!("item:{}", self.source), "pos.X", true);
        let to = self.port(&format!("driver:{}:0", self.owner), "Input 1", false);
        from + (to - from) * 0.5
    }
}

fn flatten(shape: Shape, out: &mut Vec<Shape>) {
    match shape {
        Shape::Vec(v) => v.into_iter().for_each(|s| flatten(s, out)),
        Shape::Noop => {}
        s => out.push(s),
    }
}

fn click(at: Pos2) -> [Vec<Event>; 3] {
    let button = |pressed| Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    [
        vec![Event::PointerMoved(at)],
        vec![button(true)],
        vec![button(false)],
    ]
}

fn wires(shapes: &[Shape]) -> Vec<&egui::epaint::CubicBezierShape> {
    shapes
        .iter()
        .filter_map(|s| match s {
            Shape::CubicBezier(b) => Some(b),
            _ => None,
        })
        .collect()
}

#[test]
fn kit_driver_wires_are_drawn_on_the_page() {
    let mut rig = Rig::new();
    let shapes = rig.frame(vec![]);
    // Into the driver and out of it to the second item.
    assert_eq!(wires(&shapes).len(), 2);
    let from = rig.port(&format!("item:{}", rig.source), "pos.X", true);
    let shapes = rig.frame(vec![]);
    assert!(
        wires(&shapes)
            .iter()
            .any(|b| b.points[0].distance(from) < 0.5),
        "a wire leaves the source's pos.X"
    );
}

#[test]
fn a_click_on_a_kit_driver_wire_selects_nothing() {
    let mut rig = Rig::new();
    let middle = rig.kit_wire_middle();
    let seen = rig.a.history.log.records.len();
    for events in click(middle) {
        rig.frame(events);
    }
    let shapes = rig.frame(vec![Event::PointerMoved(middle)]);
    let accent = egui::epaint::ColorMode::Solid(crate::theme::orange());
    assert!(
        wires(&shapes).iter().all(|b| b.stroke.color != accent),
        "no wire is lit"
    );
    assert!(
        !shapes
            .iter()
            .any(|s| matches!(s, Shape::Text(t) if t.galley.text() == "Delete")),
        "no Delete button"
    );
    let ran: Vec<&str> = rig
        .a
        .history
        .log
        .records
        .iter()
        .skip(seen)
        .map(|r| r.line.as_str())
        .collect();
    // Kit driver wires ignore the pointer: the click lands on empty
    // space, which only drops the graph's items from the selection
    // (NG-164).
    assert!(ran.iter().all(|l| l.ends_with("mode:remove")), "{ran:?}");
    // The driver node shows its saved wiring though its kind isn't
    // installed.
    let (_, driver) = rig.node(&format!("driver:{}:0", rig.owner));
    assert_eq!(driver.kind.as_deref(), Some(KIND));
    assert!(driver.broken);
}
