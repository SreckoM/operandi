//! Navigating never does work that grows with how many copies an Instancer
//! shows: not on an orbit's first frame, not right after a click, a
//! selection or a move (Leo, 2026-12-18: the hitch at the start of an orbit
//! came back three times). Counted, not timed (copy_walks.rs), so the test
//! doesn't depend on the machine.
use crate::tests::{draw, draw_held};
use crate::view::copy_walks;
use crate::view_display::ReplicatorDisplay;
use crate::*;
use operandi_core::item_list::AddItemKind;
use operandi_core::replicator::Replicator;

const SIZE: egui::Vec2 = vec2(900., 600.);
/// Copies along each side.
const SIDE: usize = 30;
const COPIES: u64 = (SIDE * SIDE) as u64;

struct View {
    app: Operandi,
    ctx: Context,
    rep: u64,
}

impl View {
    /// 900 copies of a small cube, drawn on a graphics card; `None`
    /// without one.
    fn new(copies: ReplicatorDisplay) -> Option<Self> {
        let Some(state) = crate::performance_tests::headless_gpu() else {
            println!("no graphics device");
            return None;
        };
        let ctx = Context::default();
        crate::theme::install(&ctx);
        let mut app = Operandi::empty();
        app.viewport_gpu = Some(crate::gpu::ViewportGpu::new(state));
        app.run(Command::NewMesh);
        let cube = app.editor.scene.active_mut().unwrap();
        cube.mesh = operandi_core::cube_geometry(DVec3::ZERO, DVec3::splat(0.2))
            .unwrap()
            .into();
        let cube = cube.id;
        app.run(Command::NewMesh);
        let cloud = app.editor.scene.active_mut().unwrap();
        let along = |k: usize| k as f64 * 0.4 - SIDE as f64 * 0.2;
        cloud.mesh = operandi_core::Mesh {
            vertices: (0..SIDE * SIDE)
                .map(|k| DVec3::new(along(k % SIDE), 0., along(k / SIDE)))
                .collect(),
            ..Default::default()
        }
        .into();
        let cloud = cloud.id;
        app.run(Command::AddItem(AddItemKind::Replicator));
        let rep = app.editor.scene.selection.item.unwrap();
        app.run(Command::SetReplicator {
            item: rep,
            settings: Box::new(Replicator {
                point_source: cloud,
                prototype: cube,
                ..Default::default()
            }),
        });
        app.editor.scene.item_mut(cube).unwrap().visible = false;
        app.run(Command::Mode(Mode::Item));
        app.run(Command::SelectItem(None));
        app.display.settings.drawing.replicators = copies;
        app.camera.view = crate::camera::View::Perspective;
        app.camera.target = DVec3::ZERO;
        app.camera.distance = 12.;
        let mut view = Self { app, ctx, rep };
        // Hovering waits until the scene has held still (picking.rs
        // `WARM_AFTER`), then makes its surface once.
        view.settle();
        std::thread::sleep(std::time::Duration::from_millis(700));
        view.settle();
        Some(view)
    }

    fn settle(&mut self) {
        let at = self.app.viewport_rect.center();
        for _ in 0..4 {
            let _ = draw(
                &mut self.app,
                &self.ctx,
                SIZE,
                vec![Event::PointerMoved(at)],
            );
        }
    }

    /// One frame with Alt held: how many items and copies it went over.
    fn frame(&mut self, events: Vec<Event>) -> u64 {
        copy_walks::taken();
        let _ = draw_held(&mut self.app, &self.ctx, SIZE, events, Modifiers::ALT);
        copy_walks::taken()
    }

    /// An orbit over the copies, from the pointer's arrival to the first
    /// moves after it: how many items and copies each frame went over.
    fn orbit(&mut self) -> Vec<u64> {
        let at = self.app.viewport_rect.center();
        let button = |pos, pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::ALT,
        };
        let yaw = self.app.camera.yaw;
        let mut walked = vec![
            self.frame(vec![Event::PointerMoved(at + vec2(3., 0.))]),
            self.frame(vec![button(at, true)]),
        ];
        for k in 1..6 {
            let to = at + vec2(12. * k as f32, 4. * k as f32);
            walked.push(self.frame(vec![Event::PointerMoved(to)]));
        }
        assert!(self.app.navigation.is_some(), "orbiting");
        assert_ne!(self.app.camera.yaw, yaw, "the view turned");
        let end = at + vec2(60., 20.);
        walked.push(self.frame(vec![button(end, false)]));
        walked.push(self.frame(vec![Event::PointerMoved(at)]));
        walked
    }
}

/// The tests below in a process of their own: the copies are kept once per
/// process, and a test beside these that makes other ones would have the
/// view follow new lists, which is work over every copy.
#[test]
fn navigating_never_goes_over_the_copies() {
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["copy_walks_tests::alone_", "--ignored", "--test-threads=1"])
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success(), "{said}");
    assert!(said.contains("2 passed"), "both ran: {said}");
}

/// `before`, then an orbit none of whose frames may go over the copies.
fn never_walks(view: &mut View, what: &str, mut before: impl FnMut(&mut View)) {
    for _ in 0..2 {
        before(view);
        let walked = view.orbit();
        assert!(
            walked.iter().all(|&n| n < COPIES / 10),
            "{what}: an orbit's frames went over the copies: {walked:?}"
        );
    }
}

#[test]
#[ignore = "run by navigating_never_goes_over_the_copies, in its own process"]
fn alone_an_orbit_never_goes_over_the_copies() {
    for copies in [ReplicatorDisplay::None, ReplicatorDisplay::All] {
        let Some(mut view) = View::new(copies) else {
            return;
        };
        never_walks(&mut view, "nothing selected", |_| {});
        for mode in [Mode::Polygon, Mode::Vertex, Mode::Item] {
            never_walks(&mut view, "another mode", |view| {
                view.app.run(Command::Mode(mode));
                view.settle();
            });
        }
        // Selecting may work the lists out once, in its own frame; the
        // orbit that follows may not.
        never_walks(&mut view, "after a selection", |view| {
            let rep = view.rep;
            view.app.run(Command::SelectItem(Some(rep)));
            let _ = draw(&mut view.app, &view.ctx, SIZE, vec![]);
        });
        never_walks(&mut view, "after dropping the selection", |view| {
            view.app.run(Command::SelectItem(None));
            let _ = draw(&mut view.app, &view.ctx, SIZE, vec![]);
        });
        // Moving the Instancer carries the picking parts along once.
        never_walks(&mut view, "after a move", |view| {
            let item = view.app.editor.scene.item_mut(view.rep).unwrap();
            item.transform.translation.y += 0.1;
            let _ = draw(&mut view.app, &view.ctx, SIZE, vec![]);
        });
    }
}

/// The frame in which the pointer first moves after the Instancer moved
/// goes over the copies once, to carry their picking parts along, and builds
/// none of them again.
#[test]
#[ignore = "run by navigating_never_goes_over_the_copies, in its own process"]
fn alone_a_move_costs_the_next_frame_one_pass() {
    let Some(mut view) = View::new(ReplicatorDisplay::None) else {
        return;
    };
    for step in 0..4 {
        let cache = |view: &View| {
            let cache = &view.app.surface_cache;
            (cache.builds(), cache.part_builds())
        };
        let before = cache(&view);
        let item = view.app.editor.scene.item_mut(view.rep).unwrap();
        item.transform.translation.y += 0.1;
        let at = view.app.viewport_rect.center();
        let walked = view.frame(vec![Event::PointerMoved(at)]);
        let built = cache(&view);
        assert!(
            walked <= COPIES + 10 && built.1 == before.1,
            "step {step}: walked {walked}, built {before:?} to {built:?}"
        );
    }
}
