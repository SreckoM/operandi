use super::pointer_press::Press;
use crate::tests::box_app;
use crate::*;

#[test]
fn add_loop_repositions_until_shift_click() {
    let mut app = box_app();
    app.run(Command::Mode(Mode::Edge));
    app.toggle_edge_click(edge_panel::EdgeClick::AddLoop);
    let r = Rect::from_min_size(Pos2::ZERO, vec2(800., 600.));
    let mesh = app.editor.scene.active().unwrap().mesh.to_owned_value();
    let (a, b) = mesh.edges()[0];
    let project = |v: u32| app.camera.project(mesh.vertices[v as usize], r).unwrap().0;
    let (pa, pb) = (project(a), project(b));
    let point = |t| pa.lerp(pb, t);
    let points = |app: &Operandi| app.editor.scene.active().unwrap().mesh.vertices.len();
    let undo = app.editor.history.undo.len();

    let _ = Context::default().run(Default::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let press = |pos, modifiers| Press {
                pos,
                r,
                button: PointerButton::Primary,
                modifiers,
                press_time: 0.,
                double_click_delay: 0.,
            };
            let release = |app: &mut Operandi, pos| {
                app.pointer_released(ui, r, pos, PointerButton::Primary);
            };

            app.primary_press(ui, press(point(0.25), Modifiers::NONE));
            let mut gesture = app.navigation.take().expect("Add Loop slide");
            app.gesture_move(&gesture, point(0.35), r);
            gesture.last = point(0.35);
            app.navigation = Some(gesture);
            release(&mut app, point(0.35));
            assert_eq!(points(&app), mesh.vertices.len() + 4);
            let first_position = app.add_loop_settings.position;

            app.primary_press(ui, press(point(0.65), Modifiers::NONE));
            release(&mut app, point(0.65));
            assert_eq!(points(&app), mesh.vertices.len() + 4);
            assert_ne!(app.add_loop_settings.position, first_position);
            assert_eq!(app.editor.history.undo.len(), undo + 1);
            let moved = app.editor.scene.clone();

            app.primary_press(ui, press(point(0.85), Modifiers::SHIFT));
            release(&mut app, point(0.85));
            assert_eq!(points(&app), mesh.vertices.len() + 8);
            let second_position = app.editor.scene.clone();
            app.primary_press(ui, press(point(0.9), Modifiers::NONE));
            release(&mut app, point(0.9));
            assert_ne!(app.editor.scene, second_position);
            assert_eq!(points(&app), mesh.vertices.len() + 8);
            assert_eq!(app.editor.history.undo.len(), undo + 2);
            let two_loops = app.editor.scene.clone();
            app.run(Command::Undo);
            assert_eq!(app.editor.scene, moved);
            app.run(Command::Redo);
            assert_eq!(app.editor.scene, two_loops);

            app.run(Command::NewMesh);
            let new_mesh = app.editor.scene.clone();
            app.primary_press(ui, press(point(0.9), Modifiers::NONE));
            release(&mut app, point(0.9));
            assert_eq!(app.editor.scene, new_mesh);
            assert_eq!(app.editor.history.undo.len(), undo + 3);
        });
    });
}
