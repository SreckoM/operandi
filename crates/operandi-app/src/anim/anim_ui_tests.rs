//! Animation in the app (BEHAVIOR-TIME-KEYS, BEHAVIOR-TIMELINE): the
//! Items-mode keys, the status light, playback, the timeline strip, the
//! Animate layout, and per-document keys and undo.
use crate::tests::{box_app, draw, draw_held};
use crate::*;
use operandi_core::animation::{self, ChannelKey};

const SIZE: egui::Vec2 = egui::vec2(1400., 900.);

fn frames(a: &mut Operandi, ctx: &Context, n: usize) {
    for _ in 0..n {
        let _ = draw(a, ctx, SIZE, vec![]);
    }
}

fn key(a: &mut Operandi, ctx: &Context, key: Key, modifiers: Modifiers) {
    let at = a.viewport_rect.center();
    let events = vec![
        Event::PointerMoved(at),
        Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        },
    ];
    let _ = draw_held(a, ctx, SIZE, events, modifiers);
    frames(a, ctx, 1);
}

/// The box item in Items mode, the box selected.
fn items_app() -> (Operandi, u64) {
    let mut a = box_app();
    a.run(Command::Mode(Mode::Item));
    let id = a.editor.scene.active().unwrap().id;
    (a, id)
}

#[test]
fn animation_keys_are_items_mode_only_and_the_map_is_valid() {
    assert!(input::bindings_valid(&input::default_bindings()));
    for (action, _, _) in crate::anim_keys::ACTIONS {
        if *action == "Graph Editor" {
            continue; // F7 works in every mode (#1204)
        }
        assert!(input::available(action, Mode::Item, false), "{action}");
        assert!(!input::available(action, Mode::Edge, false), "{action}");
    }
    // S keeps Slide in Edge mode (TK-65).
    assert!(input::available("Slide", Mode::Edge, false));
}

/// #1204: F7 opens and closes the Graph Editor in any mode, as the
/// timeline's Graph Editor button does.
#[test]
fn f7_toggles_the_graph_editor_in_every_mode() {
    for mode in [Mode::Edge, Mode::Item] {
        // A fresh app and context each time: the press must not be a repeat.
        let ctx = Context::default();
        let (mut a, _) = items_app();
        frames(&mut a, &ctx, 2);
        a.run(Command::Mode(mode));
        assert!(input::available("Graph Editor", mode, false));
        assert!(!a.graph.open);
        key(&mut a, &ctx, Key::F7, Modifiers::NONE);
        assert!(a.graph.open, "{mode:?}: {}", a.status);
        // The same key's action closes it again.
        a.execute("Graph Editor");
        assert!(!a.graph.open, "{mode:?}");
    }
}

#[test]
fn shift_w_keys_position_and_shift_right_steps_a_frame() {
    let ctx = Context::default();
    let (mut a, id) = items_app();
    frames(&mut a, &ctx, 2);
    let steps = a.editor.history.undo.len();
    key(&mut a, &ctx, Key::W, Modifiers::SHIFT);
    assert!(
        a.editor
            .scene
            .animation
            .is_animated(&ChannelKey::new(id, "pos.X")),
        "{}",
        a.status
    );
    assert_eq!(a.editor.history.undo.len(), steps + 1, "one undo step");
    key(&mut a, &ctx, Key::ArrowRight, Modifiers::SHIFT);
    assert_eq!(a.editor.scene.time.current_frame(), 1);
    assert_eq!(
        a.editor.history.undo.len(),
        steps + 1,
        "time is no undo step"
    );
    // In Edge mode the same key doesn't step time.
    a.run(Command::Mode(Mode::Edge));
    key(&mut a, &ctx, Key::ArrowRight, Modifiers::SHIFT);
    assert_eq!(a.editor.scene.time.current_frame(), 1);
}

#[test]
fn status_light_click_keys_and_the_row_shows_key_then_animated() {
    let ctx = Context::default();
    let (mut a, id) = items_app();
    frames(&mut a, &ctx, 2);
    // What a light click asks for, run as the app runs it.
    a.execute(&format!("operandi.key.toggle channels:{id}:pos.Y"));
    let k = ChannelKey::new(id, "pos.Y");
    assert!(a.editor.scene.animation.is_animated(&k));
    a.anim_row("pos.Y", false);
    let row = crate::form::rows::take_anim_requests();
    assert!(row.is_empty());
    a.execute("operandi.time.set frame:10");
    assert!(!animation::is_pending(&a.editor.scene, &k));
    frames(&mut a, &ctx, 2);
}

#[test]
fn playback_advances_and_stops_with_one_history_line() {
    let ctx = Context::default();
    let (mut a, _) = items_app();
    a.execute("operandi.time.settings realTime:false");
    let start = a.editor.scene.time.current_frame();
    a.execute("operandi.time.play");
    frames(&mut a, &ctx, 5);
    // Playback can leave redraws free under load. The clock tests cover pacing.
    let f = a.editor.scene.time.current_frame();
    assert!(f > start, "playback stayed at frame {f}");
    a.execute("operandi.time.play");
    frames(&mut a, &ctx, 2);
    let stopped = a.editor.scene.time.current_frame();
    frames(&mut a, &ctx, 3);
    assert_eq!(a.editor.scene.time.current_frame(), stopped);
    assert!(
        a.editor
            .history
            .undo
            .iter()
            .all(|c| c.label == "Time Settings" || !c.label.contains("Time"))
    );
}

#[test]
fn the_animate_layout_opens_the_tall_timeline_and_its_keys() {
    let ctx = Context::default();
    let (mut a, id) = items_app();
    frames(&mut a, &ctx, 2);
    a.execute("layout.restore Animate");
    frames(&mut a, &ctx, 3);
    assert_eq!(a.layouts.current, "Animate", "{}", a.status);
    assert!(a.timeline.open);
    assert!(a.timeline.rect.height() > 100., "{:?}", a.timeline.rect);
    assert_eq!(a.bindings["Play/Stop"], "Slash");
    // Draw the strip with keys, markers and a selected key.
    a.execute("operandi.key.transforms type:all");
    a.execute("operandi.time.set frame:12");
    a.execute("operandi.key.transforms type:position");
    a.execute("operandi.marker.add frame:6");
    a.execute(&format!("operandi.key.select keys:{id}:pos.X@12"));
    frames(&mut a, &ctx, 3);
    // `/` plays in the Animate layout.
    key(&mut a, &ctx, Key::Slash, Modifiers::NONE);
    assert!(a.editor.anim.playing.is_some(), "{}", a.status);
    a.execute("operandi.time.play stop:true");
    // The clock button's command hides the strip.
    a.execute("operandi.anim.timeline");
    frames(&mut a, &ctx, 1);
    assert!(!a.timeline.open);
}

#[test]
fn every_animate_menu_entry_runs_a_known_command() {
    let ctx = Context::default();
    let (mut a, _) = items_app();
    frames(&mut a, &ctx, 1);
    for kind in ["ranges", "settings", "render", "playblast"] {
        a.execute(&format!("operandi.anim.dialog kind:{kind}"));
        assert!(a.anim_ui.dialog.is_some(), "{kind}: {}", a.status);
        frames(&mut a, &ctx, 1);
        a.anim_ui.dialog = None;
    }
}

/// #50: Time Ranges, Render Frame Range and Playblast use the shared
/// command dialog (UIC-81..85: button column on the right, OK and Cancel
/// with their keys, no close box), and OK still runs one command line
/// built from the fields.
#[test]
fn animate_dialogs_use_the_shared_command_dialog() {
    let ctx = Context::default();
    let (mut a, _) = items_app();
    frames(&mut a, &ctx, 1);
    for (kind, title, line) in [
        ("ranges", "Time Ranges", "operandi.time.settings"),
        ("render", "Render Frame Range", "operandi.render.frameRange"),
        ("playblast", "Playblast", "operandi.view.playblast"),
    ] {
        a.execute(&format!("operandi.anim.dialog kind:{kind}"));
        let d = a.anim_ui.dialog.as_ref().expect(kind);
        let form = d
            .form
            .as_ref()
            .unwrap_or_else(|| panic!("{kind}: a shared dialog"));
        assert_eq!(form.title, title);
        let built = d.command_line();
        assert!(built.starts_with(line), "{kind}: {built}");
        assert!(
            built.contains(" start:"),
            "{kind}: the fields go into the line: {built}"
        );
        // Field sweep 2026-12-14: frame rows are whole-number fields, so
        // they drag; the line still carries plain frame numbers.
        let start = form.rows.iter().find(|r| r.key == "start").unwrap();
        assert!(
            matches!(
                start.kind,
                crate::form::Kind::Number {
                    unit: crate::form::Unit::Count,
                    ..
                }
            ),
            "{kind}: {:?}",
            start.kind
        );
        assert!(!built.contains(" start:0."), "{kind}: {built}");
        a.anim_ui.dialog = None;
    }
    // Time Settings edits live (its rows apply at once), so it keeps its own panel.
    a.execute("operandi.anim.dialog kind:settings");
    assert!(a.anim_ui.dialog.as_ref().unwrap().form.is_none());
}

/// PLAN "per-document" rule: key in scene A, switch to B, undo in B, A's
/// keys untouched; each tab keeps its own time (audit risk P2-001 is about
/// undo following the wrong document; this checks the animation side).
#[test]
fn keys_and_undo_stay_with_their_own_scene_tab() {
    let ctx = Context::default();
    let (mut a, id) = items_app();
    frames(&mut a, &ctx, 1);
    a.execute("operandi.key.transforms type:position");
    a.execute("operandi.time.set frame:30");
    let keys_a = a.editor.scene.animation.clone();
    a.new_scene_tab();
    frames(&mut a, &ctx, 1);
    assert_eq!(a.scenes.active, 1);
    assert!(a.editor.scene.animation.channels.is_empty());
    assert_eq!(a.editor.scene.time.current_frame(), 0);
    a.run(Command::Undo);
    a.run(Command::Undo);
    assert!(a.switch_scene(0));
    frames(&mut a, &ctx, 1);
    assert_eq!(a.editor.scene.animation, keys_a);
    assert!(
        a.editor
            .scene
            .animation
            .is_animated(&ChannelKey::new(id, "pos.X"))
    );
    assert_eq!(a.editor.scene.time.current_frame(), 30);
}

#[test]
fn render_frame_range_and_playblast_queue_their_jobs() {
    let ctx = Context::default();
    let (mut a, _) = items_app();
    let dir = std::env::temp_dir().join(format!("operandi-playblast-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    a.execute(&format!(
        "operandi.view.playblast start:0 end:2 scale:0.5 open:false folder:{{{}}}",
        dir.display()
    ));
    frames(&mut a, &ctx, 1);
    assert!(a.anim_ui.job.is_some(), "{}", a.status);
    assert_eq!(a.editor.anim.progress.as_ref().map(|p| p.1), Some(3));
    a.execute("operandi.render.cancelRange");
    frames(&mut a, &ctx, 1);
    assert!(a.anim_ui.job.is_none());
    assert!(a.editor.anim.progress.is_none());
}

/// TL-71: a playblast's frames (numbered from 0, whatever the start
/// frame) become an .mp4 through ffmpeg with the best encoder it has
/// (skipped when ffmpeg isn't installed); the frames folder goes, and
/// ffmpeg's log is beside the movie.
#[test]
fn playblast_frames_encode_to_a_movie() {
    let Some(ffmpeg) = crate::anim_ui::ffmpeg() else {
        eprintln!("no ffmpeg here; movie encode skipped");
        return;
    };
    let dir = std::env::temp_dir().join(format!("operandi-movie-{}", std::process::id()));
    let frames = dir.join(".Ball_v001-frames");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&frames).unwrap();
    for f in 0..4u8 {
        let img = image::RgbaImage::from_pixel(33, 21, image::Rgba([f * 60, 100, 200, 255]));
        img.save(frames.join(format!("Ball_v001_{f:05}.png")))
            .unwrap();
    }
    let movie = dir.join("Ball_v001.mp4");
    let (out, codec) = crate::playblast_output::encode(
        &ffmpeg,
        &frames,
        "Ball_v001",
        24.,
        &movie,
        crate::playblast_output::EncodeOptions {
            size: [33, 21],
            keep: false,
            burn_in: Some(crate::playblast_output::BurnIn { first: 10, step: 2 }),
            alpha: false,
        },
    )
    .unwrap();
    assert!(std::fs::metadata(&out).unwrap().len() > 0, "{codec}");
    assert!(!frames.exists(), "the frames folder goes");
    assert!(dir.join("Ball_v001.ffmpeg.log").is_file());
    // The next playblast of the same name doesn't overwrite it.
    assert_eq!(
        crate::playblast_output::resolve_name(&dir, "Ball_v<v>", "s", "c"),
        "Ball_v002"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// Playblast+ in Operandi: through the render camera at an exact size,
/// from a negative start frame, into a versioned frames folder; Cancel
/// puts the view's camera back.
#[test]
fn playblast_looks_through_a_camera_at_an_exact_size() {
    let ctx = Context::default();
    let (mut a, _) = items_app();
    a.execute("item.add camera");
    assert!(a.editor.scene.render_camera().is_some(), "{}", a.status);
    frames(&mut a, &ctx, 1);
    let dir = std::env::temp_dir().join(format!("operandi-pb-cam-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    assert!(!a.camera.through);
    a.execute(&format!(
        "operandi.view.playblast start:-3 end:2 camera:render width:640 height:360 scale:0.5 format:images open:false folder:{{{}}}",
        dir.display()
    ));
    frames(&mut a, &ctx, 1);
    let job = a
        .anim_ui
        .job
        .as_ref()
        .unwrap_or_else(|| panic!("{}", a.status));
    assert_eq!(job.target, Some([320, 180]));
    assert_eq!(job.aspect, Some(640. / 360.));
    assert_eq!(job.frames.len(), 6);
    assert!(
        job.folder.ends_with("untitled_Camera_v001_frames"),
        "{}",
        job.folder.display()
    );
    assert!(job.folder.is_dir());
    assert!(
        a.camera.through,
        "the view looks through the camera meanwhile"
    );
    a.execute("operandi.render.cancelRange");
    frames(&mut a, &ctx, 1);
    assert!(a.anim_ui.job.is_none());
    assert!(!a.camera.through, "the view's own camera is back");
    // A second playblast takes the next version.
    a.execute(&format!(
        "operandi.view.playblast camera:render format:images open:false folder:{{{}}}",
        dir.display()
    ));
    frames(&mut a, &ctx, 1);
    let job = a.anim_ui.job.as_ref().unwrap();
    assert!(
        job.folder.ends_with("untitled_Camera_v002_frames"),
        "{}",
        job.folder.display()
    );
    a.execute("operandi.render.cancelRange");
    frames(&mut a, &ctx, 1);
    // Playblast+'s frame step: every third frame, the movie's rate a third.
    a.execute(&format!(
        "operandi.view.playblast start:-3 end:4 step:3 burnIn:true format:images open:false folder:{{{}}}",
        dir.display()
    ));
    frames(&mut a, &ctx, 1);
    let job = a
        .anim_ui
        .job
        .as_ref()
        .unwrap_or_else(|| panic!("{}", a.status));
    assert_eq!(job.frames, vec![-3, 0, 3]);
    assert_eq!(job.step, 3);
    assert!(job.burn_in);
    let rate = a.editor.scene.time.rate.as_f64();
    assert!((job.fps - rate / 3.).abs() < 1e-9, "{}", job.fps);
    a.execute("operandi.render.cancelRange");
    frames(&mut a, &ctx, 1);
    // Bad arguments are refused before anything changes.
    for bad in [
        "camera:99999",
        "width:100",
        "scale:9",
        "format:gif",
        "step:0",
        "step:101",
    ] {
        a.execute(&format!("operandi.view.playblast open:false {bad}"));
        frames(&mut a, &ctx, 1);
        assert!(a.anim_ui.job.is_none(), "{bad}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// The view's own crop: the Camera view's render frame without the
/// dimmed band, scaled to the exact size asked for.
#[test]
fn playblast_frames_are_cropped_and_sized_exactly() {
    let img = egui::ColorImage::new([200, 100], vec![egui::Color32::RED; 200 * 100]);
    let dir = std::env::temp_dir().join(format!("operandi-pb-crop-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("f.png");
    let rect = crate::camera_props_ui::frame_rect_for(
        Rect::from_min_size(Pos2::ZERO, egui::vec2(200., 100.)),
        1.,
    );
    let size = crate::anim_ui::save_view(&img, false, rect, 1., 1., Some([64, 64]), &path).unwrap();
    assert_eq!(size, [64, 64]);
    assert_eq!(image::image_dimensions(&path).unwrap(), (64, 64));
    let size = crate::anim_ui::save_view(&img, false, rect, 1., 0.5, None, &path).unwrap();
    assert_eq!(size, [50, 50]);
    let _ = std::fs::remove_dir_all(&dir);
}

/// GE-01..93 in the app: the graph editor opens from its command, draws
/// the ball's curve, its keys select the same keys as the track row, a
/// drag is one undo step, and its view lines work.
#[test]
fn graph_editor_opens_draws_and_shares_the_selection() {
    let ctx = Context::default();
    let (mut a, id) = items_app();
    frames(&mut a, &ctx, 1);
    let y = format!("{id}:pos.Y");
    for (f, v) in [(0, 2.), (12, 0.), (24, 2.)] {
        a.execute(&format!("operandi.key.add channel:{y} frame:{f} value:{v}"));
    }
    a.execute("operandi.graph.open");
    a.execute(&format!("operandi.channel.select channel:{y}"));
    frames(&mut a, &ctx, 3);
    assert!(a.graph.open);
    let rect = a.graph.graph_rect.expect("the graph drew");
    assert!(rect.width() > 100.);
    // GE-91: the selection is the track row's.
    a.execute(&format!("operandi.key.select keys:{y}@12"));
    a.execute("operandi.anim.timeline open:tall");
    frames(&mut a, &ctx, 2);
    assert_eq!(a.editor.live_selected_keys().len(), 1);
    // A drag's result is one command, one undo step (GE-45).
    let steps = a.editor.history.undo.len();
    a.execute("operandi.key.offset frames:1 value:0.5");
    assert_eq!(a.editor.history.undo.len(), steps + 1);
    for line in [
        "operandi.graph.view fit:all",
        "operandi.graph.view normalise:toggle stacked:toggle isolate:toggle",
        "operandi.graph.view velocity:true shadow:true",
        "operandi.curve.shadow action:copy",
        "operandi.curve.behavior post:repeat",
    ] {
        a.execute(line);
        frames(&mut a, &ctx, 1);
    }
    assert!(a.graph.normalised && a.graph.stacked && a.graph.isolate);
    a.execute("operandi.graph.open open:false");
    frames(&mut a, &ctx, 1);
    assert!(a.graph.graph_rect.is_none());
}

#[test]
fn graph_keys_go_through_the_routing_seam() {
    let lines: Vec<&str> = crate::anim_keys::GRAPH_KEYS
        .iter()
        .map(|(_, _, l)| *l)
        .collect();
    assert!(lines.contains(&"operandi.graph.view fit:all"));
    assert!(lines.contains(&"operandi.graph.view normalise:toggle"));
}

/// The graph editor window keeps its size frame after frame (it used to
/// grow taller every frame), and opens at the size it was left at.
#[test]
fn graph_editor_window_keeps_its_size() {
    let ctx = Context::default();
    let (mut a, id) = items_app();
    let y = format!("{id}:pos.Y");
    for (f, v) in [(0, 2.), (12, 0.), (24, 2.)] {
        a.execute(&format!("operandi.key.add channel:{y} frame:{f} value:{v}"));
    }
    a.execute("operandi.graph.open");
    frames(&mut a, &ctx, 3);
    let first = a.graph.graph_rect.expect("the graph drew");
    frames(&mut a, &ctx, 20);
    let later = a.graph.graph_rect.unwrap();
    assert!(
        (later.height() - first.height()).abs() < 0.5,
        "grew from {first:?} to {later:?}"
    );
    // (Tests draw OS windows inside the main one, so the window's own
    // shape, a wide short strip, is a GUI-checklist item.)
    // Reopened at a remembered (resized) place, it keeps that size.
    a.execute("operandi.graph.open open:false");
    frames(&mut a, &ctx, 1);
    a.palettes.places.insert(
        "graphEditor".into(),
        crate::palettes::Place {
            size: [700., 300.],
            position: Some([10., 10.]),
        },
    );
    a.execute("operandi.graph.open open:true");
    frames(&mut a, &ctx, 3);
    let a1 = a.graph.graph_rect.unwrap();
    frames(&mut a, &ctx, 10);
    let a2 = a.graph.graph_rect.unwrap();
    assert!((a1.height() - a2.height()).abs() < 0.5, "{a1:?} {a2:?}");
    // Its place is remembered as the window reports it.
    assert!(a.palettes.places.contains_key("graphEditor"));
}

/// The animation switch (anim_switch.rs) off: no Animate layout, menu,
/// timeline, graph editor or animation keys; keys in a scene still play
/// and save, and the commands still run.
#[test]
fn the_animation_switch_off_hides_the_ui_but_keeps_the_data() {
    crate::anim_switch::set_for_test(false);
    let ctx = Context::default();
    let (mut a, id) = items_app();
    frames(&mut a, &ctx, 2);
    assert!(!a.layouts.names().iter().any(|n| n == "Animate"));
    assert!(!a.menu_model(&ctx).iter().any(|m| m.title == "Animate"));
    // Shift+W keeps no animation meaning.
    key(&mut a, &ctx, Key::W, Modifiers::SHIFT);
    assert!(a.editor.scene.animation.channels.is_empty());
    // The strip and the graph editor don't draw, even asked for.
    a.execute("operandi.anim.timeline open:tall");
    a.execute("operandi.graph.open");
    frames(&mut a, &ctx, 2);
    assert_eq!(a.timeline.rect, Rect::NOTHING);
    assert!(a.graph.graph_rect.is_none());
    // Commands (scripts, the MCP bridge) still animate, and the pose plays.
    let y = format!("{id}:pos.Y");
    a.execute(&format!("operandi.key.add channel:{y} frame:0 value:0"));
    a.execute(&format!("operandi.key.add channel:{y} frame:10 value:5"));
    a.execute("operandi.time.set frame:10");
    assert!((a.editor.scene.items[0].transform.translation.y - 5.).abs() < 1e-9);
    // Saved and reopened with the switch off, the keys are all there.
    let bytes = operandi_core::persistence::encode(&a.editor.scene).unwrap();
    let back = operandi_core::persistence::decode(&bytes).unwrap();
    assert_eq!(back.animation, a.editor.scene.animation);
    crate::anim_switch::set_for_test(true);
}

#[test]
fn the_animation_switch_on_shows_the_ui() {
    crate::anim_switch::set_for_test(true);
    let ctx = Context::default();
    let (mut a, _) = items_app();
    frames(&mut a, &ctx, 2);
    assert!(a.layouts.names().iter().any(|n| n == "Animate"));
    assert!(a.menu_model(&ctx).iter().any(|m| m.title == "Animate"));
    key(&mut a, &ctx, Key::W, Modifiers::SHIFT);
    assert!(!a.editor.scene.animation.channels.is_empty());
}

/// GE-01/44/81/82/X4/X5/83: the graph editor's tools draw and their
/// lines run.
#[test]
fn graph_editor_gap_tools_draw_and_run() {
    let ctx = Context::default();
    let (mut a, id) = items_app();
    let y = format!("{id}:pos.Y");
    for (f, v) in [(0, 2.), (12, 0.), (24, 2.)] {
        a.execute(&format!("operandi.key.add channel:{y} frame:{f} value:{v}"));
    }
    a.execute("operandi.anim.editors");
    frames(&mut a, &ctx, 2);
    assert!(
        a.graph.open && a.timeline.open,
        "Animation Editors opens both"
    );
    a.execute(&format!("operandi.key.select keys:{y}@0,{y}@12"));
    a.execute("operandi.key.slope type:auto");
    for line in [
        "operandi.graph.view boxScale:true speed:true",
        "operandi.graph.view stacked:true rows:2 rowOffset:0",
        "operandi.graph.view retime:true",
    ] {
        a.execute(line);
        frames(&mut a, &ctx, 2);
    }
    assert!(a.graph.box_scale && a.graph.speed && a.graph.retime);
    assert_eq!(a.graph.rows, 2);
    // The box drag's result: one transform line, one undo step.
    let steps = a.editor.history.undo.len();
    a.execute("operandi.key.transform timeFactor:2 timePivot:0");
    assert_eq!(a.editor.history.undo.len(), steps + 1);
    // Envelope presets land in Presets/Envelopes.
    let folder = a.envelope_folder();
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join("bounce.openvelope");
    a.execute(&format!(
        "operandi.curve.saveEnvelope channels:{y} path:{{{}}}",
        path.display()
    ));
    assert!(path.is_file(), "{}", a.status);
    a.graph.retime_marks = vec![6., 12.];
    frames(&mut a, &ctx, 2);
}

/// GE-X7 probe: frame time with 100 curves of 1,000 keys shown, panning
/// every frame. Opt-in (timing):
/// `cargo test --profile qa -p operandi-app graph_editor_speed_probe -- --ignored --nocapture`.
#[test]
#[ignore = "timing probe; run with --ignored --nocapture"]
fn graph_editor_speed_probe() {
    use operandi_core::anim_curve::{Curve, Key};
    use operandi_core::animation::AnimChannel;
    let ctx = Context::default();
    let (mut a, _) = items_app();
    for _ in 0..33 {
        a.run(Command::NewMesh);
    }
    let rate = a.editor.scene.time.rate;
    let ids: Vec<u64> = a.editor.scene.items.iter().map(|i| i.id).collect();
    let mut n = 0;
    'fill: for id in &ids {
        for ch in ["pos.X", "pos.Y", "pos.Z"] {
            let keys = (0..1000)
                .map(|f| Key::new(rate.tick_of(f), ((f as f64) * 0.1 + n as f64).sin()))
                .collect();
            let k = ChannelKey::new(*id, ch);
            a.editor.scene.animation.channels.insert(
                k.clone(),
                AnimChannel {
                    curve: Curve {
                        keys,
                        ..Default::default()
                    },
                    rest: 0.,
                },
            );
            a.editor.anim.selected_channels.insert(k);
            n += 1;
            if n == 100 {
                break 'fill;
            }
        }
    }
    a.editor.scene.selection.also = ids.clone().into();
    a.graph.open = true;
    frames(&mut a, &ctx, 3);
    let shown = a.graph.graph_rect.is_some();
    let started = std::time::Instant::now();
    let count = 60;
    for i in 0..count {
        // Pan a little every frame.
        a.execute("operandi.graph.view fit:all");
        let _ = i;
        frames(&mut a, &ctx, 1);
    }
    let per = started.elapsed().as_secs_f64() * 1000. / count as f64;
    println!("GE-X7: {n} curves x 1000 keys, graph shown {shown}: {per:.2} ms per frame");
}

/// #133: with the pointer over Properties' channel rows, Cmd+C copies the
/// selected channels' values and Cmd+V pastes them onto the item selected
/// since.
#[test]
fn cmd_c_and_cmd_v_over_properties_copy_and_paste_channels() {
    let ctx = Context::default();
    theme::install(&ctx);
    let (mut a, id) = items_app();
    a.editor.scene.item_mut(id).unwrap().transform.translation = glam::DVec3::new(1., 2., 3.);
    crate::ui_inventory::take_rects();
    frames(&mut a, &ctx, 3);
    let rects = crate::ui_inventory::take_rects();
    let row = *rects
        .get("Rotation Order")
        .unwrap_or_else(|| panic!("the item's Properties rows: {:?}", rects.keys()));
    a.execute(&format!(
        "operandi.channel.select channels:{id}:pos.X,{id}:pos.Y,{id}:pos.Z"
    ));
    let _ = draw(&mut a, &ctx, SIZE, vec![Event::PointerMoved(row.center())]);
    assert!(crate::form::rows::pointer_over_channels(&ctx));
    let _ = draw(&mut a, &ctx, SIZE, vec![Event::Copy]);
    assert_eq!(a.editor.anim.channel_clipboard.len(), 3, "{}", a.status);
    assert!(a.editor.clipboard.is_none(), "no geometry copied");
    // Another item, then Cmd+V over Properties.
    a.run(Command::NewMesh);
    a.run(Command::Mode(Mode::Item));
    let b = a.editor.scene.active().unwrap().id;
    assert_ne!(b, id);
    frames(&mut a, &ctx, 2);
    let _ = draw(
        &mut a,
        &ctx,
        SIZE,
        vec![
            Event::PointerMoved(row.center()),
            Event::Paste(String::new()),
        ],
    );
    let read = |n: &str| animation::read(&a.editor.scene, &ChannelKey::new(b, n)).unwrap();
    assert_eq!(
        [read("pos.X"), read("pos.Y"), read("pos.Z")],
        [1., 2., 3.],
        "{}",
        a.status
    );
}

/// Presses on `from`'s label and drags to each of `to` in turn, then lets go.
fn sweep_labels(a: &mut Operandi, ctx: &Context, from: Pos2, to: &[Pos2], modifiers: Modifiers) {
    let button = |pos, pressed| Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers,
    };
    let _ = draw_held(a, ctx, SIZE, vec![Event::PointerMoved(from)], modifiers);
    let _ = draw_held(a, ctx, SIZE, vec![button(from, true)], modifiers);
    for &p in to {
        // In small steps, as a real drag sends them.
        for t in [0.5, 1.] {
            let at = from + (p - from) * t;
            let _ = draw_held(a, ctx, SIZE, vec![Event::PointerMoved(at)], modifiers);
        }
    }
    let end = *to.last().unwrap_or(&from);
    let _ = draw_held(a, ctx, SIZE, vec![button(end, false)], modifiers);
    frames(a, ctx, 2);
}

/// #133 follow-up (Leo): press a channel label in Item Transform and drag
/// over the rows: the rows from the press to the pointer are selected,
/// dragging back lets go of the rows left, a drag from a selected label
/// sweeps once it reaches another row, and Cmd adds to the selection.
#[test]
fn dragging_over_channel_labels_selects_the_rows_passed() {
    let ctx = Context::default();
    theme::install(&ctx);
    let (mut a, id) = items_app();
    crate::ui_inventory::take_rects();
    frames(&mut a, &ctx, 3);
    let rects = crate::ui_inventory::take_rects();
    let at = |n: &str| {
        rects
            .get(&format!("channel {id}:{n}"))
            .unwrap_or_else(|| panic!("{n}: {:?}", rects.keys()))
            .center()
    };
    let names = |a: &Operandi| {
        let mut v: Vec<String> = a
            .editor
            .anim
            .selected_channels
            .iter()
            .map(|k| k.channel.clone())
            .collect();
        v.sort();
        v
    };
    sweep_labels(&mut a, &ctx, at("pos.X"), &[at("pos.Z")], Modifiers::NONE);
    assert_eq!(names(&a), ["pos.X", "pos.Y", "pos.Z"], "{}", a.status);
    // From the selected Position X down to Rotation X, then back to Y.
    sweep_labels(
        &mut a,
        &ctx,
        at("pos.X"),
        &[at("rot.X"), at("pos.Y")],
        Modifiers::NONE,
    );
    assert_eq!(names(&a), ["pos.X", "pos.Y"]);
    // Cmd adds the Scale rows to it.
    sweep_labels(
        &mut a,
        &ctx,
        at("scl.X"),
        &[at("scl.Z"), at("scl.Y")],
        Modifiers::COMMAND,
    );
    assert_eq!(names(&a), ["pos.X", "pos.Y", "scl.X", "scl.Y"]);
}

/// #133 (Leo): after the first channel, clicks on the other Item Transform
/// labels did nothing (the "Y" and "Z" labels shared one widget id). Click,
/// Shift-click, Cmd-click and a drag each change the selection.
#[test]
fn clicks_on_every_item_transform_label_select_channels() {
    let ctx = Context::default();
    theme::install(&ctx);
    let (mut a, id) = items_app();
    crate::ui_inventory::take_rects();
    frames(&mut a, &ctx, 3);
    let rects = crate::ui_inventory::take_rects();
    let at = |n: &str| {
        rects
            .get(&format!("channel {id}:{n}"))
            .unwrap_or_else(|| panic!("{n}: {:?}", rects.keys()))
            .center()
    };
    let names = |a: &Operandi| {
        let mut v: Vec<String> = a
            .editor
            .anim
            .selected_channels
            .iter()
            .map(|k| k.channel.clone())
            .collect();
        v.sort();
        v
    };
    let click = |a: &mut Operandi, p: Pos2, modifiers: Modifiers| {
        let button = |pressed| Event::PointerButton {
            pos: p,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers,
        };
        let _ = draw_held(a, &ctx, SIZE, vec![Event::PointerMoved(p)], modifiers);
        let _ = draw_held(a, &ctx, SIZE, vec![button(true)], modifiers);
        let _ = draw_held(a, &ctx, SIZE, vec![button(false)], modifiers);
        frames(a, &ctx, 2);
    };
    click(&mut a, at("pos.X"), Modifiers::NONE);
    assert_eq!(names(&a), ["pos.X"], "{}", a.status);
    click(&mut a, at("pos.Z"), Modifiers::SHIFT);
    assert_eq!(names(&a), ["pos.X", "pos.Y", "pos.Z"], "{}", a.status);
    click(&mut a, at("pos.Y"), Modifiers::COMMAND);
    assert_eq!(names(&a), ["pos.X", "pos.Z"], "{}", a.status);
    click(&mut a, at("pos.Y"), Modifiers::NONE);
    assert_eq!(names(&a), ["pos.Y"], "{}", a.status);
    sweep_labels(&mut a, &ctx, at("pos.X"), &[at("pos.Z")], Modifiers::NONE);
    assert_eq!(names(&a), ["pos.X", "pos.Y", "pos.Z"], "{}", a.status);
}

/// Jason 2026-12-17 (test build 4e8d0e941): a channel row took clicks only
/// on its label text, so the one-letter "Y" and "Z" rows were hard to hit.
/// Clicks anywhere in the label box (the area the selection highlight
/// fills) select, with Shift and Cmd as before (UIC-119).
#[test]
fn clicks_anywhere_in_a_channel_label_box_select_it() {
    let ctx = Context::default();
    theme::install(&ctx);
    let (mut a, id) = items_app();
    crate::ui_inventory::take_rects();
    frames(&mut a, &ctx, 3);
    let rects = crate::ui_inventory::take_rects();
    // Near the box's left end: well clear of the right-aligned letter.
    let left = |n: &str| {
        let r = rects
            .get(&format!("label box {id}:{n}"))
            .unwrap_or_else(|| panic!("{n}: {:?}", rects.keys()));
        assert!(r.width() > 20., "{n}: the box is wider than a letter");
        Pos2::new(r.left() + 3., r.center().y)
    };
    let names = |a: &Operandi| {
        let mut v: Vec<String> = a
            .editor
            .anim
            .selected_channels
            .iter()
            .map(|k| k.channel.clone())
            .collect();
        v.sort();
        v
    };
    let click = |a: &mut Operandi, p: Pos2, modifiers: Modifiers| {
        let button = |pressed| Event::PointerButton {
            pos: p,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers,
        };
        let _ = draw_held(a, &ctx, SIZE, vec![Event::PointerMoved(p)], modifiers);
        let _ = draw_held(a, &ctx, SIZE, vec![button(true)], modifiers);
        let _ = draw_held(a, &ctx, SIZE, vec![button(false)], modifiers);
        frames(a, &ctx, 2);
    };
    click(&mut a, left("pos.Y"), Modifiers::NONE);
    assert_eq!(names(&a), ["pos.Y"], "{}", a.status);
    click(&mut a, left("rot.Z"), Modifiers::COMMAND);
    assert_eq!(names(&a), ["pos.Y", "rot.Z"], "{}", a.status);
    click(&mut a, left("pos.X"), Modifiers::NONE);
    click(&mut a, left("pos.Z"), Modifiers::SHIFT);
    assert_eq!(names(&a), ["pos.X", "pos.Y", "pos.Z"], "{}", a.status);
}

/// #705: Playblast's Camera, Size and Format are dropdowns, Frame Numbers
/// a checkbox and Folder has Browse… under it; OK turns the choices into
/// the command's argument values.
#[test]
fn playblast_dialog_offers_dropdowns_and_builds_its_line() {
    let ctx = Context::default();
    let (mut a, _) = items_app();
    a.execute("item.add camera");
    let cam = a.editor.scene.render_camera().expect("a render camera");
    frames(&mut a, &ctx, 1);
    a.execute("operandi.anim.dialog kind:playblast");
    let d = a.anim_ui.dialog.as_mut().expect("the dialog");
    let form = d.form.as_mut().unwrap();
    let kind = |key: &str| {
        form.rows
            .iter()
            .find(|r| r.key == key)
            .unwrap_or_else(|| panic!("{key}"))
            .kind
            .clone()
    };
    let form::Kind::Choice(cameras) = kind("camera") else {
        panic!("Camera is a dropdown")
    };
    assert_eq!(cameras[0], "Active View");
    assert!(cameras[1].starts_with("Render Camera"), "{cameras:?}");
    assert_eq!(cameras.len(), 3, "the view, the render camera, the camera");
    assert!(matches!(kind("scale"), form::Kind::Choice(_)));
    assert!(matches!(kind("format"), form::Kind::Choice(_)));
    assert_eq!(kind("burnIn"), form::Kind::Check);
    assert_eq!(kind("browse"), form::Kind::Button);
    let keys: Vec<&str> = form.rows.iter().map(|r| r.key.as_str()).collect();
    let at = |k: &str| keys.iter().position(|x| *x == k).unwrap();
    assert_eq!(
        at("browse"),
        at("folder") + 1,
        "UIC-116: right under Folder"
    );
    // The defaults: the view, full size, an .mp4.
    let line = d.command_line();
    assert!(
        line.contains(" camera:view") && line.contains(" scale:1") && line.contains(" format:mp4"),
        "{line}"
    );
    assert!(
        line.contains(" burnIn:false") && line.contains(" step:1"),
        "{line}"
    );
    assert!(!line.contains("browse"), "{line}");
    let form = d.form.as_mut().unwrap();
    form.values.set("camera", form::Value::Choice(2));
    form.values.set("scale", form::Value::Choice(1));
    form.values.set("format", form::Value::Choice(2));
    form.values.set("burnIn", form::Value::Bool(true));
    let line = d.command_line();
    assert!(line.contains(&format!(" camera:{cam}")), "{line}");
    assert!(line.contains(" scale:0.5"), "{line}");
    assert!(line.contains(" format:images"), "{line}");
    assert!(line.contains(" burnIn:true"), "{line}");
    // The built line is one the command takes.
    let dir = std::env::temp_dir().join(format!("operandi-pb-dialog-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let form = d.form.as_mut().unwrap();
    form.values
        .set("folder", form::Value::Text(dir.display().to_string()));
    let line = d.command_line();
    a.anim_ui.dialog = None;
    a.execute(&line.replace(" burnIn:true", " burnIn:true open:false"));
    frames(&mut a, &ctx, 1);
    let job = a
        .anim_ui
        .job
        .as_ref()
        .unwrap_or_else(|| panic!("{line}: {}", a.status));
    assert!(job.burn_in);
    a.execute("operandi.render.cancelRange");
    frames(&mut a, &ctx, 1);
    let _ = std::fs::remove_dir_all(&dir);
}

/// #705: the folder chosen in Browse…'s panel goes into the Folder field.
#[test]
fn playblast_browse_fills_the_folder() {
    let ctx = Context::default();
    let (mut a, _) = items_app();
    frames(&mut a, &ctx, 1);
    a.execute("operandi.anim.dialog kind:playblast");
    let answer: crate::file_chooser::HeldAnswer = Default::default();
    a.held_panel = Some(answer.clone());
    a.choose(
        crate::file_chooser::Choose::Folder {
            folder: std::env::temp_dir(),
            title: "Choose the output folder",
        },
        crate::file_chooser::Purpose::AnimFolder,
    );
    *answer.borrow_mut() = Some(Some(PathBuf::from("/tmp/Shots")));
    a.poll_choice(&ctx);
    let d = a.anim_ui.dialog.as_ref().expect("the dialog stays open");
    assert_eq!(d.form.as_ref().unwrap().values.text("folder"), "/tmp/Shots");
    assert!(d.command_line().contains(" folder:/tmp/Shots"));
}

/// #706: while a playblast records, posing its frames doesn't count as a
/// scrub, so every frame draws the way the recorded ones do and the view
/// holds still instead of flipping between two ways of drawing.
#[test]
fn playblast_frames_are_not_drawn_as_a_scrub() {
    let ctx = Context::default();
    let (mut a, _) = items_app();
    frames(&mut a, &ctx, 1);
    // A scrub outside a playblast still counts.
    a.execute("operandi.time.set frame:5");
    frames(&mut a, &ctx, 1);
    assert!(a.anim_ui.time_moved, "a time change is a scrub");
    let dir = std::env::temp_dir().join(format!("operandi-pb-still-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    a.execute(&format!(
        "operandi.view.playblast start:0 end:6 format:images open:false folder:{{{}}}",
        dir.display()
    ));
    for _ in 0..8 {
        frames(&mut a, &ctx, 1);
        assert!(a.playblasting(), "{}", a.status);
        assert!(
            !a.anim_ui.time_moved,
            "frame {}",
            a.editor.scene.time.current_frame()
        );
    }
    a.execute("operandi.render.cancelRange");
    frames(&mut a, &ctx, 1);
    let _ = std::fs::remove_dir_all(&dir);
}

/// #807: MP4 has no alpha channel, so the command refuses it, and the
/// dialog greys Transparent Background unless MOV or PNG is chosen.
#[test]
fn transparent_background_needs_mov_or_png() {
    let ctx = Context::default();
    let (mut a, _) = items_app();
    frames(&mut a, &ctx, 1);
    a.execute("operandi.view.playblast format:mp4 alpha:true open:false");
    frames(&mut a, &ctx, 1);
    assert!(a.anim_ui.job.is_none());
    assert!(a.status.contains("no alpha"), "{}", a.status);
    a.execute("operandi.anim.dialog kind:playblast");
    let d = a.anim_ui.dialog.as_mut().expect("the dialog");
    let form = d.form.as_mut().unwrap();
    form.values.set("alpha", form::Value::Bool(true));
    let row = form.rows.iter().find(|r| r.key == "alpha").unwrap().clone();
    assert!(!row.when.holds(&form.values), "greyed with MP4");
    assert!(!d.command_line().contains("alpha"), "{}", d.command_line());
    let form = d.form.as_mut().unwrap();
    form.values.set("format", form::Value::Choice(1));
    assert!(row.when.holds(&form.values), "on with MOV");
    let line = d.command_line();
    assert!(
        line.contains(" format:mov") && line.contains(" alpha:true"),
        "{line}"
    );
    d.form
        .as_mut()
        .unwrap()
        .values
        .set("format", form::Value::Choice(2));
    let line = d.command_line();
    assert!(
        line.contains(" format:images") && line.contains(" alpha:true"),
        "{line}"
    );
    a.anim_ui.dialog = None;
}

#[test]
fn transparent_playblast_without_gpu_reports_why_and_writes_nothing() {
    let ctx = Context::default();
    let (mut a, _) = items_app();
    let dir = std::env::temp_dir().join(format!("operandi-pb-no-gpu-{}", std::process::id()));
    assert!(!dir.exists());
    a.execute(&format!(
        "operandi.view.playblast start:5 end:5 format:images alpha:true open:false folder:{{{}}}",
        dir.display()
    ));
    frames(&mut a, &ctx, 3);
    assert!(a.status.contains("needs the graphics card"), "{}", a.status);
    assert!(!a.playblasting());
    assert!(!dir.exists());
}

#[test]
fn transparent_playblast_readback_error_restores_time_and_camera() {
    let ctx = Context::default();
    let (mut a, _) = items_app();
    a.execute("item.add camera");
    frames(&mut a, &ctx, 1);
    let restore = a.editor.scene.time.current;
    let dir = std::env::temp_dir().join(format!("operandi-pb-readback-{}", std::process::id()));
    a.execute(&format!(
        "operandi.view.playblast start:5 end:5 format:images camera:render open:false name:Failed folder:{{{}}}",
        dir.display()
    ));
    frames(&mut a, &ctx, 1);
    assert!(a.camera.through);
    assert_ne!(a.editor.scene.time.current, restore);
    // Simulate a transparent job that had a GPU at setup but lost it
    // before readback, without requiring a graphics device in this test.
    a.anim_ui.job.as_mut().unwrap().alpha = Some(super::playblast_alpha::AlphaCapture {
        view: a.active_view,
        drawn: Some((a.viewport_rect, ctx.pixels_per_point())),
    });
    frames(&mut a, &ctx, 1);
    assert!(a.status.contains("needs the graphics card"), "{}", a.status);
    assert!(!a.playblasting());
    assert!(!a.camera.through);
    assert_eq!(a.editor.scene.time.current, restore);
    assert!(a.editor.anim.progress.is_none());
    assert_eq!(
        std::fs::read_dir(dir.join("Failed_frames"))
            .unwrap()
            .count(),
        0
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn transparent_playblast_does_not_read_a_stale_picture() {
    let Some(state) = crate::performance_tests::headless_gpu() else {
        eprintln!("no graphics device here; skipped");
        return;
    };
    let ctx = Context::default();
    let (mut a, _) = items_app();
    a.viewport_gpu = Some(gpu::ViewportGpu::new(state));
    frames(&mut a, &ctx, 2);
    let view = a.active_view;
    let gpu = a.viewport_gpu.as_ref().unwrap();
    assert!(gpu.read_view(view).is_ok(), "a stale target is available");
    assert!(
        gpu.read_view(u32::MAX).is_err(),
        "a missing target is an error"
    );
    let restore = a.editor.scene.time.current;
    let dir = std::env::temp_dir().join(format!("operandi-pb-stale-{}", std::process::id()));
    a.execute(&format!(
        "operandi.view.playblast start:5 end:5 format:images alpha:true open:false name:Stale folder:{{{}}}",
        dir.display()
    ));
    // Advance the job without painting a view, as when its pane is hidden.
    let _ = ctx.run(RawInput::default(), |ctx| a.anim_frame(ctx));
    assert!(a.playblasting(), "{}", a.status);
    assert_ne!(a.editor.scene.time.current, restore);
    let _ = ctx.run(RawInput::default(), |ctx| a.anim_frame(ctx));
    assert!(a.status.contains("did not draw the frame"), "{}", a.status);
    assert_eq!(a.editor.scene.time.current, restore);
    assert!(!a.playblasting());
    assert!(a.editor.anim.progress.is_none());
    let recorded = dir.join("Stale_frames");
    assert_eq!(std::fs::read_dir(recorded).unwrap().count(), 0);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn transparent_playblast_keeps_its_view_and_restores_its_camera() {
    let Some(state) = crate::performance_tests::headless_gpu() else {
        eprintln!("no graphics device here; skipped");
        return;
    };
    let ctx = Context::default();
    let (mut a, _) = items_app();
    a.viewport_gpu = Some(gpu::ViewportGpu::new(state));
    a.execute("item.add camera");
    let first_view = a.active_view;
    a.split_view();
    let other_view = a.active_view;
    assert_ne!(first_view, other_view);
    a.activate_view(first_view);
    frames(&mut a, &ctx, 2);
    let dir = std::env::temp_dir().join(format!("operandi-pb-split-{}", std::process::id()));
    a.execute(&format!(
        "operandi.view.playblast start:0 end:1 format:images camera:render width:64 height:32 alpha:true open:false name:Split folder:{{{}}}",
        dir.display()
    ));
    frames(&mut a, &ctx, 1);
    assert!(a.camera.through, "{}", a.status);
    a.activate_view(other_view);
    a.camera.view = View::Front;
    frames(&mut a, &ctx, 5);
    assert!(!a.playblasting(), "{}", a.status);
    assert_eq!(a.camera.view, View::Front);
    assert!(!a.cameras[&first_view].through);
    let first = image::open(dir.join("Split_frames/Split_0000.png")).unwrap();
    let last = image::open(dir.join("Split_frames/Split_0001.png")).unwrap();
    assert_eq!((first.width(), first.height()), (64, 32));
    assert_eq!(
        first.to_rgba8(),
        last.to_rgba8(),
        "both frames use the original view"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// #807 on a real graphics device: a transparent playblast reads the
/// view's own picture, so the box is opaque and the background and grid
/// are clear, and nothing is shot twice. Skipped without a device.
#[test]
fn transparent_playblast_reads_the_views_own_alpha() {
    let Some(state) = crate::performance_tests::headless_gpu() else {
        eprintln!("no graphics device here; skipped");
        return;
    };
    let ctx = Context::default();
    let (mut a, _) = items_app();
    a.viewport_gpu = Some(gpu::ViewportGpu::new(state));
    frames(&mut a, &ctx, 3);
    let dir = std::env::temp_dir().join(format!("operandi-pb-alpha-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    a.execute(&format!(
        "operandi.view.playblast start:0 end:1 format:images alpha:true open:false name:Clear folder:{{{}}}",
        dir.display()
    ));
    for _ in 0..8 {
        frames(&mut a, &ctx, 1);
    }
    assert!(!a.playblasting(), "{}", a.status);
    let mut pngs: Vec<_> = std::fs::read_dir(dir.join("Clear_frames"))
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .collect();
    pngs.sort();
    assert_eq!(pngs.len(), 2, "{pngs:?}");
    let picture = image::open(&pngs[0]).unwrap().to_rgba8();
    let (w, h) = picture.dimensions();
    assert_eq!(picture.get_pixel(2, 2).0[3], 0, "the corner is clear");
    assert_eq!(
        picture.get_pixel(w - 3, h - 3).0[3],
        0,
        "no grid, no background"
    );
    assert_eq!(
        picture.get_pixel(w / 2, h / 2).0[3],
        255,
        "the box in the middle is opaque"
    );
    let clear = picture.pixels().filter(|p| p.0[3] == 0).count();
    assert!(
        clear > (w * h / 4) as usize,
        "mostly clear: {clear} of {}",
        w * h
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// Releases `key` (a tap: the tool stays on, MN-02.3).
fn release(a: &mut Operandi, ctx: &Context, key: Key) {
    let events = vec![Event::Key {
        key,
        physical_key: None,
        pressed: false,
        repeat: false,
        modifiers: Modifiers::NONE,
    }];
    let _ = draw(a, ctx, SIZE, events);
}

/// Creating keys is always possible: Shift+W, Shift+E and a typed key line
/// key the item while Move or Rotate is live, and the tool stays on.
#[test]
fn keys_are_made_while_a_transform_tool_is_live() {
    let ctx = Context::default();
    let (mut a, id) = items_app();
    frames(&mut a, &ctx, 2);
    let animated = |a: &Operandi, channel: &str| {
        a.editor
            .scene
            .animation
            .is_animated(&ChannelKey::new(id, channel))
    };
    let live = |a: &Operandi| a.editor.session.live.as_ref().map(|l| l.tool);
    key(&mut a, &ctx, Key::W, Modifiers::NONE);
    release(&mut a, &ctx, Key::W);
    assert_eq!(live(&a), Some(Tool::Move));
    key(&mut a, &ctx, Key::W, Modifiers::SHIFT);
    assert!(animated(&a, "pos.X"), "{}", a.status);
    assert_eq!(live(&a), Some(Tool::Move), "the tool stays on");
    key(&mut a, &ctx, Key::E, Modifiers::NONE);
    release(&mut a, &ctx, Key::E);
    assert_eq!(live(&a), Some(Tool::Rotate));
    key(&mut a, &ctx, Key::E, Modifiers::SHIFT);
    assert!(animated(&a, "rot.X"), "{}", a.status);
    assert_eq!(live(&a), Some(Tool::Rotate));
    a.execute("operandi.key.transforms type:scale");
    assert!(animated(&a, "scl.X"), "{}", a.status);
    assert_eq!(live(&a), Some(Tool::Rotate));
}
