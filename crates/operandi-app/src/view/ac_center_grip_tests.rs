//! The gizmo's move cross (UIC-328, Jason 2026-12-14) through the real
//! pointer path: a cyan cross on the centre square of every transform
//! tool under Automatic and (none); an arm moves the centre along its
//! axis, the square keeps its own job, and the model never moves.
use crate::tests::draw;
use crate::*;
use operandi_core::{ActionContext, AxisOrientation, CenterMode};

const SIZE: Vec2 = vec2(1440., 900.);

struct Rig {
    a: Operandi,
    ctx: Context,
}

impl Rig {
    /// A unit cube, one polygon selected, `tool` live under `center`,
    /// Front view.
    fn new(tool: Tool, center: CenterMode) -> Self {
        let ctx = Context::default();
        theme::install(&ctx);
        let mut a = Operandi::empty();
        a.run(Command::NewMesh);
        a.editor.scene.active_mut().unwrap().mesh =
            operandi_core::CubeShape::default().mesh().unwrap().into();
        a.camera.view = View::Front;
        a.camera.target = DVec3::ZERO;
        a.camera.distance = 10.;
        a.run(Command::Mode(Mode::Polygon));
        a.editor.scene.selection.faces = vec![0].into();
        assert!(a.run_ok(Command::ActionContext(ActionContext {
            center,
            axis: AxisOrientation::World,
        })));
        let mut rig = Self { a, ctx };
        rig.frame(vec![]);
        rig.a.activate(tool);
        rig.frame(vec![]);
        rig
    }
    fn frame(&mut self, events: Vec<Event>) {
        draw(&mut self.a, &self.ctx, SIZE, events);
    }
    fn r(&self) -> Rect {
        self.a.viewport_rect
    }
    fn screen(&self, p: DVec3) -> Pos2 {
        self.a.camera.project(p, self.r()).unwrap().0
    }
    fn centre(&self) -> DVec3 {
        let live = self.a.editor.session.live.as_ref().unwrap();
        live.action_frame.unwrap().center
    }
    fn drag(&mut self, from: Pos2, to: Pos2) {
        let button = |pos, pressed| Event::PointerButton {
            pos,
            pressed,
            modifiers: Modifiers::NONE,
            button: PointerButton::Primary,
        };
        self.frame(vec![Event::PointerMoved(from)]);
        self.frame(vec![button(from, true)]);
        let mid = from + (to - from) * 0.5;
        self.frame(vec![Event::PointerMoved(mid)]);
        self.frame(vec![Event::PointerMoved(to)]);
        self.frame(vec![button(to, false)]);
        self.frame(vec![]);
    }
}

const TOOLS: [Tool; 4] = [Tool::Move, Tool::Rotate, Tool::Scale, Tool::Transform];

impl Rig {
    /// A point on screen on the arm of `axis`: the middle of its stretch
    /// along the axis that grabs it.
    fn on_arm(&self, axis: usize) -> Pos2 {
        let centre = self.screen(self.centre());
        // Front view: X runs right, Y up.
        let step = match axis {
            0 => vec2(1., 0.),
            1 => vec2(0., -1.),
            _ => unreachable!("Z is end-on in the Front view"),
        };
        let hits: Vec<f32> = (0..60)
            .map(|i| i as f32 * 0.5)
            .filter(|&d| self.a.center_grip_hit(centre + step * d, self.r()) == Some(axis))
            .collect();
        assert!(!hits.is_empty(), "no arm along {axis}");
        let d = (hits[0] + hits[hits.len() - 1]) / 2.;
        let p = centre + step * d;
        assert!(
            !self.a.free_handle_hit(p, self.r()),
            "arm clear of the square"
        );
        p
    }
}

/// The cross shows on Move, Rotate, Scale and Transform under Automatic
/// and (none), and not under an Action Center that puts the centre by its
/// own rule, nor on other tools. Z is seen end-on in the Front view, so
/// it has no arm there.
#[test]
fn the_cross_shows_where_the_centre_can_move() {
    for center in [CenterMode::Automatic, CenterMode::None] {
        for tool in TOOLS {
            let rig = Rig::new(tool, center);
            for axis in [0, 1] {
                rig.on_arm(axis);
            }
        }
    }
    for tool in TOOLS {
        let rig = Rig::new(tool, CenterMode::Selection);
        let centre = rig.screen(rig.centre());
        assert!(
            (0..60).all(|i| rig
                .a
                .center_grip_hit(centre + vec2(i as f32 * 0.5, 0.), rig.r())
                .is_none()),
            "{tool:?}: no cross under Selection"
        );
    }
    let rig = Rig::new(Tool::Bend, CenterMode::Automatic);
    let centre = rig.screen(rig.centre());
    assert!((0..60).all(|i| {
        rig.a
            .center_grip_hit(centre + vec2(i as f32 * 0.5, 0.), rig.r())
            .is_none()
    }));
}

/// An arm moves the centre along its axis only, by as far as the pointer
/// goes along it, and the model stays put.
#[test]
fn an_arm_moves_the_centre_along_its_axis() {
    for tool in TOOLS {
        let mut rig = Rig::new(tool, CenterMode::None);
        let before = rig.centre();
        let points = rig.a.editor.scene.active().unwrap().mesh.vertices.clone();
        let from = rig.on_arm(0);
        // One metre right and half a metre up on screen: only X counts.
        let right = rig.screen(before + DVec3::X) - rig.screen(before);
        let up = rig.screen(before + DVec3::Y * 0.5) - rig.screen(before);
        rig.drag(from, from + right + up);
        let moved = rig.centre() - before;
        assert!(
            moved.abs_diff_eq(DVec3::X, 1e-3),
            "{tool:?}: centre moved by {moved}"
        );
        assert_eq!(
            rig.a.editor.scene.active().unwrap().mesh.vertices,
            points,
            "{tool:?}: the model stays put"
        );
    }
}

/// The centre square keeps its own job: a Move drag there moves the
/// model, not just the centre.
#[test]
fn the_centre_square_still_works_the_tool() {
    let mut rig = Rig::new(Tool::Move, CenterMode::Automatic);
    let centre = rig.screen(rig.centre());
    assert_eq!(rig.a.center_grip_hit(centre, rig.r()), None);
    let points = rig.a.editor.scene.active().unwrap().mesh.vertices.clone();
    rig.drag(centre, centre + vec2(40., 0.));
    rig.a.run(Command::Drop);
    assert_ne!(rig.a.editor.scene.active().unwrap().mesh.vertices, points);
}

/// The moved centre is a placed centre like any other: Reset brings it
/// back.
#[test]
fn reset_brings_the_moved_centre_back() {
    let mut rig = Rig::new(Tool::Rotate, CenterMode::Automatic);
    let before = rig.centre();
    let from = rig.on_arm(1);
    let up = rig.screen(before + DVec3::Y * 2.) - rig.screen(before);
    rig.drag(from, from + up);
    assert!(rig.centre().abs_diff_eq(before + DVec3::Y * 2., 1e-3));
    assert!(rig.a.run_ok(Command::ResetActionCenter));
    assert!(rig.centre().abs_diff_eq(before, 1e-9));
}
