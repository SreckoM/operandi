//! #1301: switching component modes changes the highlight and tool target.
use super::*;
use crate::tests::draw;

fn quad() -> Operandi {
    let mut app = Operandi::empty();
    app.run(Command::NewMesh);
    app.editor.scene.active_mut().unwrap().mesh = operandi_core::Mesh {
        vertices: vec![
            DVec3::new(-1., -1., 0.),
            DVec3::new(1., -1., 0.),
            DVec3::new(1., 1., 0.),
            DVec3::new(-1., 1., 0.),
        ],
        faces: vec![Face {
            vertices: vec![0, 1, 2, 3],
            uv: None,
            material: String::new(),
            smooth: false,
            part: None,
            material_label: None,
        }]
        .into(),
        ..Default::default()
    }
    .into();
    app.camera.view = View::Front;
    app.frame(false);
    // Keep ordinary dots visible in Edge mode so their selection colour
    // and size can be tested separately from Show Vertices.
    app.display.settings.drawing.show_vertices = view_display::ShowVertices::Always;
    app
}

fn select(app: &mut Operandi, hit: Component) {
    assert!(
        app.run_ok(Command::Select {
            item: app.editor.scene.selection.item.unwrap(),
            hit,
            replace: false,
            remove: false,
        }),
        "{}",
        app.status
    );
}

fn select_vertices(app: &mut Operandi) {
    app.run(Command::Mode(Mode::Vertex));
    select(app, Component::Vertex(0));
    select(app, Component::Vertex(1));
}

fn select_edge(app: &mut Operandi) {
    app.run(Command::Mode(Mode::Edge));
    select(app, Component::Edge(2, 3));
}

fn assert_stored_selection(app: &Operandi) {
    let selection = &app.editor.scene.selection;
    assert_eq!(selection.vertices, vec![0, 1]);
    assert_eq!(selection.edges, vec![(2, 3)]);
}

fn point_dots(app: &mut Operandi, ctx: &Context) -> (usize, usize) {
    let output = draw(app, ctx, vec2(900., 600.), vec![]);
    let mut selected = 0;
    let mut plain = 0;
    for clipped in output.shapes {
        if let egui::Shape::Circle(circle) = clipped.shape {
            if circle.fill == palette::selection()
                && circle.radius == app.selection_preferences.selected_point_radius()
            {
                selected += 1;
            } else if circle.fill == palette::vertex()
                && circle.radius == app.selection_preferences.point_radius()
            {
                plain += 1;
            }
        }
    }
    (selected, plain)
}

#[test]
fn selection_highlight_follows_mode_in_projected_view() {
    let ctx = Context::default();
    theme::install(&ctx);
    let mut app = quad();
    select_vertices(&mut app);
    assert_eq!(point_dots(&mut app, &ctx), (2, 2));

    select_edge(&mut app);
    assert_stored_selection(&app);
    assert_eq!(point_dots(&mut app, &ctx), (0, 4));

    app.run(Command::Mode(Mode::Vertex));
    assert_stored_selection(&app);
    assert_eq!(point_dots(&mut app, &ctx), (2, 2));
}

fn gpu_picture(app: &mut Operandi, ctx: &Context) -> Vec<u8> {
    for _ in 0..3 {
        draw(app, ctx, vec2(900., 600.), vec![]);
    }
    app.viewport_gpu
        .as_ref()
        .unwrap()
        .read_view(app.active_view)
        .expect("active viewport readback")
        .1
}

#[test]
fn selection_highlight_follows_mode_on_gpu() {
    let Some(state) = crate::performance_tests::headless_gpu() else {
        println!("no graphics device");
        return;
    };
    let ctx = Context::default();
    theme::install(&ctx);
    let mut app = quad();
    app.viewport_gpu = Some(gpu::ViewportGpu::new(state));
    app.run(Command::Mode(Mode::Vertex));
    let plain_vertices = gpu_picture(&mut app, &ctx);

    select_vertices(&mut app);
    let selected_vertices = gpu_picture(&mut app, &ctx);
    assert!(
        selected_vertices != plain_vertices,
        "vertex selection should draw"
    );

    select_edge(&mut app);
    assert_stored_selection(&app);
    let with_remembered_vertices = gpu_picture(&mut app, &ctx);

    app.run(Command::Mode(Mode::Vertex));
    assert_stored_selection(&app);
    assert!(
        gpu_picture(&mut app, &ctx) == selected_vertices,
        "switching back should restore the vertex highlights and hide the edge highlight"
    );
    app.run(Command::ClearSelection);
    app.run(Command::Mode(Mode::Edge));
    assert!(
        gpu_picture(&mut app, &ctx) == with_remembered_vertices,
        "remembered vertices should make no difference to the Edge-mode picture"
    );
    app.run(Command::ClearSelection);
    assert!(
        gpu_picture(&mut app, &ctx) != with_remembered_vertices,
        "edge selection should draw"
    );
}

#[test]
fn selection_highlight_edge_mode_move_uses_only_selected_edge() {
    let mut app = quad();
    select_vertices(&mut app);
    select_edge(&mut app);
    let before = app.editor.scene.active().unwrap().mesh.vertices.clone();

    app.activate(Tool::Move);
    assert!(app.run_ok(Command::Preview(Parameters {
        delta: DVec3::X,
        ..app.editor.session.live.as_ref().unwrap().params.clone()
    })));
    assert!(app.run_ok(Command::Apply));
    app.run(Command::Drop);

    let after = &app.editor.scene.active().unwrap().mesh.vertices;
    assert_eq!(after[..2], before[..2]);
    assert_eq!(after[2], before[2] + DVec3::X);
    assert_eq!(after[3], before[3] + DVec3::X);
    assert_stored_selection(&app);
}
