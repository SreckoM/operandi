//! The Graph Editor driven by the mouse, as a tester uses it (GE-30..45):
//! click a key, drag keys, box-select. The command-level tests live in
//! anim_ui_tests.rs; these check the pointer handling on top.
use crate::tests::{box_app, pointer};
use crate::*;
use operandi_core::animation::{self, ChannelKey};

/// The Graph Editor window's size when it first opens.
const SIZE: egui::Vec2 = egui::vec2(1200., 340.);

/// One frame of the Graph Editor's own window (as on a desktop, where it
/// is a native window of its own), with `events`.
fn draw(a: &mut Operandi, ctx: &Context, events: Vec<Event>) -> egui::FullOutput {
    let raw = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SIZE)),
        events,
        ..Default::default()
    };
    ctx.run(raw, |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| a.graph_editor_ui(ui));
    })
}

fn frames(a: &mut Operandi, ctx: &Context, n: usize) {
    for _ in 0..n {
        draw(a, ctx, vec![]);
    }
}

/// The box in Items mode with a three-key bounce on pos.Y, the Graph
/// Editor open and the channel picked.
fn bounce_app() -> (Operandi, Context, ChannelKey) {
    let ctx = Context::default();
    let mut a = box_app();
    a.run(Command::Mode(Mode::Item));
    let id = a.editor.scene.active().unwrap().id;
    let y = ChannelKey::new(id, "pos.Y");
    for (f, v) in [(0, 2.), (12, 0.), (24, 2.)] {
        a.execute(&format!(
            "operandi.key.add channel:{} frame:{f} value:{v}",
            y.text()
        ));
    }
    a.execute("operandi.key.select mode:clear");
    a.execute("operandi.graph.open");
    frames(&mut a, &ctx, 3);
    (a, ctx, y)
}

fn click(a: &mut Operandi, ctx: &Context, at: Pos2) {
    draw(a, ctx, vec![Event::PointerMoved(at)]);
    draw(a, ctx, vec![pointer(at, true, Modifiers::NONE)]);
    draw(a, ctx, vec![pointer(at, false, Modifiers::NONE)]);
    frames(a, ctx, 1);
}

/// Press at `from`, move to `to` in `steps` frames, release.
fn drag(a: &mut Operandi, ctx: &Context, from: Pos2, to: Pos2, steps: usize) {
    draw(a, ctx, vec![Event::PointerMoved(from)]);
    draw(a, ctx, vec![pointer(from, true, Modifiers::NONE)]);
    for k in 1..=steps {
        let p = from + (to - from) * (k as f32 / steps as f32);
        draw(a, ctx, vec![Event::PointerMoved(p)]);
    }
    draw(a, ctx, vec![pointer(to, false, Modifiers::NONE)]);
    frames(a, ctx, 1);
}

fn key_value(a: &Operandi, k: &ChannelKey, frame: f64) -> Option<f64> {
    let rate = a.editor.scene.time.rate;
    let c = &a.editor.scene.animation.channels.get(k)?.curve;
    c.keys
        .iter()
        .find(|key| (animation::frames(rate, key.time) - frame).abs() < 1e-6)
        .map(|key| key.value)
}

#[test]
fn graph_editor_shows_the_curve_with_the_item_selected() {
    let (a, _, y) = bounce_app();
    assert!(a.graph.graph_rect.is_some(), "the graph drew");
    let p = a.graph_key_screen_pos(&y, 12.).expect("key on screen");
    assert!(a.graph.graph_rect.unwrap().contains(p), "{p:?}");
}

#[test]
fn clicking_a_key_selects_it() {
    let (mut a, ctx, y) = bounce_app();
    let p = a.graph_key_screen_pos(&y, 12.).unwrap();
    click(&mut a, &ctx, p);
    let sel = a.editor.live_selected_keys();
    assert_eq!(sel.len(), 1, "{sel:?} status {}", a.status);
}

#[test]
fn dragging_a_key_moves_it_slowly() {
    let (mut a, ctx, y) = bounce_app();
    let p = a.graph_key_screen_pos(&y, 12.).unwrap();
    drag(&mut a, &ctx, p, p + vec2(0., -60.), 12);
    let v = key_value(&a, &y, 12.).expect("key still at 12");
    assert!(v > 0.1, "value {v}, status {}", a.status);
}

#[test]
fn dragging_a_key_moves_it_quickly() {
    let (mut a, ctx, y) = bounce_app();
    let p = a.graph_key_screen_pos(&y, 12.).unwrap();
    drag(&mut a, &ctx, p, p + vec2(0., -60.), 2);
    let v = key_value(&a, &y, 12.).expect("key still at 12");
    assert!(v > 0.1, "value {v}, status {}", a.status);
}

#[test]
fn dragging_a_key_sideways_moves_it_in_time() {
    let (mut a, ctx, y) = bounce_app();
    let p = a.graph_key_screen_pos(&y, 12.).unwrap();
    let q = a.graph_key_screen_pos(&y, 24.).unwrap();
    let per_frame = (q.x - p.x) / 12.;
    drag(&mut a, &ctx, p, p + vec2(per_frame * 3., 0.), 8);
    assert!(key_value(&a, &y, 12.).is_none(), "still at 12");
    assert!(key_value(&a, &y, 15.).is_some(), "moved to 15");
}

#[test]
fn box_dragging_selects_keys() {
    let (mut a, ctx, y) = bounce_app();
    let p0 = a.graph_key_screen_pos(&y, 0.).unwrap();
    let p12 = a.graph_key_screen_pos(&y, 12.).unwrap();
    let from = pos2(p0.x - 15., p0.y.min(p12.y) - 15.);
    let to = pos2(p12.x + 15., p0.y.max(p12.y) + 15.);
    drag(&mut a, &ctx, from, to, 8);
    assert_eq!(a.editor.live_selected_keys().len(), 2);
}

#[test]
fn a_key_drag_is_one_undo_step() {
    let (mut a, ctx, y) = bounce_app();
    let steps = a.editor.history.undo.len();
    let p = a.graph_key_screen_pos(&y, 12.).unwrap();
    drag(&mut a, &ctx, p, p + vec2(0., -60.), 6);
    // Selecting the grabbed key is no undo step; the move is one.
    assert_eq!(a.editor.history.undo.len(), steps + 1);
}

#[test]
fn dragging_a_retime_marker_stretches_the_timing() {
    let (mut a, ctx, y) = bounce_app();
    a.execute("operandi.graph.view retime:true");
    a.graph.retime_marks = vec![12.];
    frames(&mut a, &ctx, 2);
    let p12 = a.graph_key_screen_pos(&y, 12.).unwrap();
    let p24 = a.graph_key_screen_pos(&y, 24.).unwrap();
    let per_frame = (p24.x - p12.x) / 12.;
    let strip_y = a.graph.graph_rect.unwrap().bottom() + 11.;
    let at = pos2(p12.x, strip_y);
    drag(&mut a, &ctx, at, at - vec2(per_frame * 3., 0.), 2);
    assert!(key_value(&a, &y, 12.).is_none(), "key still at 12");
    assert!(key_value(&a, &y, 9.).is_some(), "key moved to 9");
}

/// Press and move without giving the painter an extra idle frame.
fn press_and_move(a: &mut Operandi, ctx: &Context, from: Pos2, to: Pos2, steps: usize) {
    draw(a, ctx, vec![Event::PointerMoved(from)]);
    draw(a, ctx, vec![pointer(from, true, Modifiers::NONE)]);
    for k in 1..=steps {
        let p = from + (to - from) * (k as f32 / steps as f32);
        draw(a, ctx, vec![Event::PointerMoved(p)]);
    }
}

/// The curve the graph drew for `k` this frame: the drag's preview if
/// there is one, else the scene's.
fn drawn_curve(a: &Operandi, k: &ChannelKey) -> operandi_core::anim_curve::Curve {
    a.graph
        .preview
        .iter()
        .find(|p| p.channel == *k)
        .map(|p| p.curve.clone())
        .unwrap_or_else(|| a.editor.scene.animation.channels[k].curve.clone())
}

/// #716: while a key is dragged the curve follows it, not only the key's
/// dot; let go, the scene keeps exactly the curve that was drawn.
#[test]
fn the_curve_follows_a_dragged_key_before_it_is_let_go() {
    let (mut a, ctx, y) = bounce_app();
    let before = a.editor.scene.animation.channels[&y].curve.clone();
    let p = a.graph_key_screen_pos(&y, 12.).unwrap();
    let to = p + vec2(0., -60.);
    press_and_move(&mut a, &ctx, p, to, 6);
    let during = drawn_curve(&a, &y);
    assert_eq!(
        a.editor.scene.animation.channels[&y].curve, before,
        "not kept yet"
    );
    let rate = a.editor.scene.time.rate;
    let mid = animation::at_frames(rate, 12.);
    let key = during.key_at(mid).expect("the key stays at frame 12");
    assert!(during.keys[key].value > 0.1, "{:?}", during.keys[key]);
    // Between the keys too, not only at the dragged one.
    let at6 = animation::at_frames(rate, 6.);
    assert!((during.value_at(at6) - before.value_at(at6)).abs() > 1e-3);
    draw(&mut a, &ctx, vec![pointer(to, false, Modifiers::NONE)]);
    frames(&mut a, &ctx, 1);
    assert_eq!(a.editor.scene.animation.channels[&y].curve, during);
    assert!(a.graph.preview.is_empty(), "no preview once dropped");
}

/// #716: in Normalised view a drag moves keys in time only; the drawn
/// curve agrees (the key's dot used to follow the pointer up anyway).
#[test]
fn a_normalised_drag_previews_no_value_change() {
    let (mut a, ctx, y) = bounce_app();
    a.graph.normalised = true;
    frames(&mut a, &ctx, 2);
    let before = a.editor.scene.animation.channels[&y].curve.clone();
    let p = a.graph_key_screen_pos(&y, 12.).unwrap();
    press_and_move(&mut a, &ctx, p, p + vec2(0., -40.), 4);
    assert_eq!(drawn_curve(&a, &y), before);
    assert_eq!(
        a.editor.live_selected_keys().len(),
        1,
        "the pointer hit the key"
    );
    let to = p + vec2(50., -40.);
    draw(&mut a, &ctx, vec![Event::PointerMoved(to)]);
    let moved = drawn_curve(&a, &y);
    assert_ne!(moved.keys[1].time, before.keys[1].time);
    assert_eq!(moved.keys[1].value, before.keys[1].value);
    draw(&mut a, &ctx, vec![pointer(to, false, Modifiers::NONE)]);
    assert_eq!(a.editor.scene.animation.channels[&y].curve, moved);
}

/// #714/#716: a selected key's slope handle drags (GE-50), the curve
/// follows it while dragging, and the drop keeps what was drawn.
#[test]
fn dragging_a_slope_handle_reshapes_the_curve_as_it_moves() {
    let (mut a, ctx, y) = bounce_app();
    let p = a.graph_key_screen_pos(&y, 12.).unwrap();
    click(&mut a, &ctx, p);
    let before = a.editor.scene.animation.channels[&y].curve.clone();
    let end = a
        .graph_handle_screen_pos(&y, 12., false)
        .expect("the out handle shows on the selected key");
    let to = end + vec2(0., -50.);
    press_and_move(&mut a, &ctx, end, to, 6);
    let during = drawn_curve(&a, &y);
    assert_ne!(during, before, "the curve follows the handle");
    draw(&mut a, &ctx, vec![pointer(to, false, Modifiers::NONE)]);
    frames(&mut a, &ctx, 1);
    let after = &a.editor.scene.animation.channels[&y].curve;
    assert_eq!(*after, during, "status {}", a.status);
}

/// #719 review: a handle dragged across as well as up changes its weight
/// too; the curve drawn while dragging is still exactly the one kept
/// (the weight isn't rounded only on the way to the command).
#[test]
fn a_handle_drag_that_changes_the_weight_keeps_the_drawn_curve() {
    let (mut a, ctx, y) = bounce_app();
    let p = a.graph_key_screen_pos(&y, 12.).unwrap();
    click(&mut a, &ctx, p);
    let end = a.graph_handle_screen_pos(&y, 12., false).unwrap();
    // Further out in time and up: a longer handle at a new angle.
    let to = end + vec2((end.x - p.x) * 0.73, -37.);
    press_and_move(&mut a, &ctx, end, to, 5);
    let during = drawn_curve(&a, &y);
    let rate = a.editor.scene.time.rate;
    let j = during.key_at(animation::at_frames(rate, 12.)).unwrap();
    assert!(
        (during.keys[j].weight_out - 1.).abs() > 0.05,
        "the drag changes the weight: {:?}",
        during.keys[j]
    );
    draw(&mut a, &ctx, vec![pointer(to, false, Modifiers::NONE)]);
    frames(&mut a, &ctx, 1);
    assert_eq!(
        a.editor.scene.animation.channels[&y].curve, during,
        "status {}",
        a.status
    );
}

#[test]
fn dragging_either_handle_can_match_the_opposite_weight() {
    for incoming in [true, false] {
        let (mut a, ctx, y) = bounce_app();
        let p = a.graph_key_screen_pos(&y, 12.).unwrap();
        click(&mut a, &ctx, p);
        let side = if incoming { "in" } else { "out" };
        a.execute(&format!("operandi.key.handle side:{side} weight:0.5"));
        let end = a.graph_handle_screen_pos(&y, 12., incoming).unwrap();
        let to = end + vec2(end.x - p.x, -12.);
        press_and_move(&mut a, &ctx, end, to, 2);
        let preview = drawn_curve(&a, &y);
        let key = &preview.keys[1];
        assert_eq!((key.weight_in, key.weight_out), (1., 1.));
        draw(&mut a, &ctx, vec![pointer(to, false, Modifiers::NONE)]);
        assert_eq!(a.editor.scene.animation.channels[&y].curve, preview);
    }
}

#[test]
fn a_subframe_handle_drop_survives_undo_redo_and_reopen() {
    let (mut a, ctx, y) = bounce_app();
    let rate = a.editor.scene.time.rate;
    let frame = 12.12345678;
    let tick = animation::at_frames(rate, frame);
    a.editor
        .scene
        .animation
        .channels
        .get_mut(&y)
        .unwrap()
        .curve
        .keys[1]
        .time = tick;
    frames(&mut a, &ctx, 1);
    let p = a.graph_key_screen_pos(&y, frame).unwrap();
    click(&mut a, &ctx, p);
    assert_eq!(a.editor.live_selected_keys(), [(y.clone(), tick)]);
    let before = drawn_curve(&a, &y);
    let steps = a.editor.history.undo.len();
    let end = a.graph_handle_screen_pos(&y, frame, true).unwrap();
    let to = end + vec2(5., -25.);
    press_and_move(&mut a, &ctx, end, to, 2);
    let preview = drawn_curve(&a, &y);
    assert_ne!(preview, before);
    draw(&mut a, &ctx, vec![pointer(to, false, Modifiers::NONE)]);
    assert_eq!(drawn_curve(&a, &y), preview);
    assert_eq!(a.editor.history.undo.len(), steps + 1);
    a.run(Command::Undo);
    assert_eq!(drawn_curve(&a, &y), before);
    a.run(Command::Redo);
    assert_eq!(drawn_curve(&a, &y), preview);
    let path = std::env::temp_dir().join(format!(
        "operandi-subframe-handle-{}.opscene",
        std::process::id()
    ));
    operandi_core::persistence::save(&path, &a.editor.scene).unwrap();
    let reopened = operandi_core::persistence::load(&path).unwrap();
    std::fs::remove_file(path).unwrap();
    assert_eq!(reopened.animation.channels[&y].curve, preview);
}

#[test]
fn a_key_drag_draws_the_current_move_and_commits_the_release_position() {
    let (mut a, ctx, y) = bounce_app();
    let p = a.graph_key_screen_pos(&y, 12.).unwrap();
    let q = a.graph_key_screen_pos(&y, 24.).unwrap();
    let step = vec2((q.x - p.x) / 4., 0.);
    press_and_move(&mut a, &ctx, p, p + step, 1);
    let rate = a.editor.scene.time.rate;
    assert_eq!(
        drawn_curve(&a, &y).keys[1].time,
        animation::at_frames(rate, 15.)
    );
    let end = p + step * 2.;
    draw(&mut a, &ctx, vec![pointer(end, false, Modifiers::NONE)]);
    assert!(a.graph.preview.is_empty());
    assert!(key_value(&a, &y, 18.).is_some());
}

#[test]
fn escape_discards_key_and_handle_previews() {
    for handle in [false, true] {
        let (mut a, ctx, y) = bounce_app();
        let p = a.graph_key_screen_pos(&y, 12.).unwrap();
        click(&mut a, &ctx, p);
        let from = if handle {
            a.graph_handle_screen_pos(&y, 12., false).unwrap()
        } else {
            p
        };
        let to = from + vec2(0., -32.);
        let before = drawn_curve(&a, &y);
        let steps = a.editor.history.undo.len();
        press_and_move(&mut a, &ctx, from, to, 3);
        assert_ne!(drawn_curve(&a, &y), before);
        draw(&mut a, &ctx, vec![crate::tests::key(Key::Escape)]);
        assert!(a.graph.preview.is_empty());
        draw(&mut a, &ctx, vec![pointer(to, false, Modifiers::NONE)]);
        assert_eq!(a.editor.scene.animation.channels[&y].curve, before);
        assert_eq!(a.editor.history.undo.len(), steps);
    }
}

fn speed_line(a: &mut Operandi, ctx: &Context) -> Vec<Pos2> {
    let output = draw(a, ctx, vec![]);
    output
        .shapes
        .into_iter()
        .find_map(|s| match s.shape {
            egui::Shape::Path(p)
                if p.stroke == egui::epaint::PathStroke::new(1.2_f32, theme::cyan()) =>
            {
                Some(p.points)
            }
            _ => None,
        })
        .expect("painted Speed curve")
}

#[test]
fn speed_previews_a_linked_drag_including_hidden_position_channels() {
    let (mut a, ctx, y) = bounce_app();
    let x = ChannelKey::new(y.item, "pos.X");
    for (f, v) in [(0, 0), (12, 20), (24, 0)] {
        a.execute(&format!(
            "operandi.key.add channel:{} frame:{f} value:{v}",
            x.text()
        ));
    }
    a.execute(&format!("operandi.channel.select channel:{}", y.text()));
    a.execute("operandi.key.select mode:clear");
    // Freeze the axes so the sampled screen positions compare across the drop.
    a.execute("operandi.graph.view fit:all");
    a.graph.speed = true;
    a.graph.link = true;
    let before = speed_line(&mut a, &ctx);
    let p = a.graph_key_screen_pos(&y, 12.).unwrap();
    let q = a.graph_key_screen_pos(&y, 24.).unwrap();
    let to = p + vec2((q.x - p.x) / 4., -20.);
    press_and_move(&mut a, &ctx, p, to, 3);
    let during = speed_line(&mut a, &ctx);
    assert_ne!(during, before);
    let hidden = drawn_curve(&a, &x);
    assert_eq!(hidden.keys[1].value, 20.);
    assert_ne!(
        hidden.keys[1].time,
        a.editor.scene.animation.channels[&x].curve.keys[1].time
    );
    draw(&mut a, &ctx, vec![pointer(to, false, Modifiers::NONE)]);
    assert_eq!(a.editor.scene.animation.channels[&x].curve, hidden);
    assert_eq!(speed_line(&mut a, &ctx), during);
}

#[test]
fn dragged_keys_replace_collisions_in_original_order() {
    let (mut a, ctx, y) = bounce_app();
    let p = a.graph_key_screen_pos(&y, 0.).unwrap();
    let q = a.graph_key_screen_pos(&y, 12.).unwrap();
    a.execute(&format!(
        "operandi.key.select keys:{}@0,{}@12",
        y.text(),
        y.text()
    ));
    let to = pos2(q.x, p.y);
    press_and_move(&mut a, &ctx, p, to, 4);
    let preview = drawn_curve(&a, &y);
    assert_eq!(preview.keys.len(), 2);
    assert_eq!(preview.keys[0].value, 2.);
    assert_eq!(preview.keys[1].value, 0.);
    draw(&mut a, &ctx, vec![pointer(to, false, Modifiers::NONE)]);
    assert_eq!(a.editor.scene.animation.channels[&y].curve, preview);
    assert_eq!(a.editor.live_selected_keys().len(), 2);
}

#[test]
fn a_late_subframe_key_keeps_its_exact_tick_when_picked() {
    let (mut a, ctx, y) = bounce_app();
    let rate = a.editor.scene.time.rate;
    let epoch = operandi_core::time_tick::Tick(1_i64 << 57);
    let curve = &mut a.editor.scene.animation.channels.get_mut(&y).unwrap().curve;
    for k in &mut curve.keys {
        k.time = k.time + epoch + operandi_core::time_tick::Tick(1);
    }
    let tick = curve.keys[1].time;
    let frame = animation::frames(rate, tick);
    assert_ne!(animation::at_frames(rate, frame), tick);
    frames(&mut a, &ctx, 1);
    let p = a.graph_key_screen_pos(&y, frame).unwrap();
    click(&mut a, &ctx, p);
    assert_eq!(a.editor.live_selected_keys(), [(y, tick)]);
}

#[test]
fn a_rejected_hidden_key_move_discards_every_preview() {
    let (mut a, ctx, y) = bounce_app();
    let z = ChannelKey::new(y.item, "pos.Z");
    a.execute(&format!(
        "operandi.key.add channel:{} frame:12 value:0",
        z.text()
    ));
    a.execute(&format!("operandi.channel.select channel:{}", y.text()));
    a.execute(&format!(
        "operandi.key.select keys:{}@12,{}@12",
        y.text(),
        z.text()
    ));
    let channels = &mut a.editor.scene.animation.channels;
    channels.get_mut(&z).unwrap().curve.keys[0].value = f64::MAX;
    // A finite drag on the visible Y curve overflows the hidden Z key.
    channels.get_mut(&y).unwrap().curve.keys[0].value = 1e300;
    let before = channels.clone();
    frames(&mut a, &ctx, 1);
    let p = a.graph_key_screen_pos(&y, 12.).unwrap();
    let to = p + vec2(0., -40.);
    press_and_move(&mut a, &ctx, p, to, 3);
    assert!(a.graph.preview.is_empty());
    draw(&mut a, &ctx, vec![pointer(to, false, Modifiers::NONE)]);
    assert_eq!(a.editor.scene.animation.channels, before);
    assert!(a.status.contains("isn't a number"), "{}", a.status);
}

/// #1208: with a tool open, clicks and drags in the Graph Editor still
/// select and move keys, and the tool stays open.
#[test]
fn keys_select_and_drag_with_a_tool_active() {
    let (mut a, ctx, y) = bounce_app();
    a.run(Command::Activate(Tool::Move));
    assert!(a.editor.session.has_active_task(), "the tool is open");
    let p = a.graph_key_screen_pos(&y, 12.).unwrap();
    click(&mut a, &ctx, p);
    assert_eq!(
        a.editor.live_selected_keys().len(),
        1,
        "status {}",
        a.status
    );
    assert!(a.editor.session.has_active_task(), "the tool is still open");
    drag(&mut a, &ctx, p, p + vec2(0., -60.), 8);
    let v = key_value(&a, &y, 12.).expect("key still at 12");
    assert!(v > 0.1, "value {v}, status {}", a.status);
    assert!(a.editor.session.has_active_task(), "the tool is still open");
}

/// Press at `from`, move to `to` and release, holding `mods` all along.
fn drag_holding(a: &mut Operandi, ctx: &Context, from: Pos2, to: Pos2, mods: Modifiers) {
    let frame = |a: &mut Operandi, events: Vec<Event>| {
        let raw = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SIZE)),
            modifiers: mods,
            events,
            ..Default::default()
        };
        let _ = ctx.run(raw, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| a.graph_editor_ui(ui));
        });
    };
    frame(a, vec![Event::PointerMoved(from)]);
    frame(a, vec![pointer(from, true, mods)]);
    for k in 1..=6 {
        let p = from + (to - from) * (k as f32 / 6.);
        frame(a, vec![Event::PointerMoved(p)]);
    }
    frame(a, vec![pointer(to, false, mods)]);
    frames(a, ctx, 1);
}

/// An empty spot of the graph, away from the bounce's keys.
fn empty_spot(a: &Operandi, y: &ChannelKey) -> Pos2 {
    let p6 = a.graph_key_screen_pos(y, 0.).unwrap();
    let p12 = a.graph_key_screen_pos(y, 12.).unwrap();
    pos2((p6.x + p12.x) / 2., (p6.y + p12.y) / 2. + 40.)
}

#[test]
fn the_native_preset_pans_the_graph_with_alt_shift_left_drag() {
    // #1015: "Operandi (native)" pans the 3D view with Alt+Shift+left.
    let (mut a, ctx, y) = bounce_app();
    a.input_preferences.navigation = crate::preferences::NavigationPreset::Operandi;
    let before = a.graph_key_screen_pos(&y, 12.).unwrap();
    let keys = a.editor.scene.animation.clone();
    let from = empty_spot(&a, &y);
    let mods = Modifiers {
        alt: true,
        shift: true,
        ..Modifiers::NONE
    };
    drag_holding(&mut a, &ctx, from, from + vec2(80., 30.), mods);
    let after = a.graph_key_screen_pos(&y, 12.).unwrap();
    assert!(
        (after.x - before.x - 80.).abs() < 2.,
        "{before:?} -> {after:?}"
    );
    assert!(
        (after.y - before.y - 30.).abs() < 2.,
        "{before:?} -> {after:?}"
    );
    assert_eq!(a.editor.scene.animation, keys, "a pan edits no keys");
    assert!(a.editor.live_selected_keys().is_empty(), "no box select");
}

#[test]
fn the_native_preset_zooms_the_graph_with_alt_ctrl_left_drag() {
    let (mut a, ctx, y) = bounce_app();
    a.input_preferences.navigation = crate::preferences::NavigationPreset::Operandi;
    let gap = |a: &Operandi| {
        let p0 = a.graph_key_screen_pos(&y, 0.).unwrap();
        let p12 = a.graph_key_screen_pos(&y, 12.).unwrap();
        (p12.x - p0.x, (p12.y - p0.y).abs())
    };
    let before = gap(&a);
    let from = empty_spot(&a, &y);
    let mods = Modifiers {
        alt: true,
        ctrl: true,
        ..Modifiers::NONE
    };
    // Dragging right zooms in, as the graph's own Alt+Shift zooms do.
    drag_holding(&mut a, &ctx, from, from + vec2(60., 0.), mods);
    let after = gap(&a);
    assert!(
        after.0 > before.0 * 1.1,
        "time zoomed in: {before:?} -> {after:?}"
    );
    assert!(
        after.1 > before.1 * 1.1,
        "values zoomed in: {before:?} -> {after:?}"
    );
}
