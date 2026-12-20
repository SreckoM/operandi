//! Motion blur rows (Cycles options placement spec CP-21..CP-28): the
//! camera's Motion Blur section and a mesh's Render section start at
//! Cycles' defaults, each edit is one undo step named after the row, bad
//! values change nothing, they save and reopen at native version 166 (and
//! an older version refuses them), the rows are scriptable channels, and
//! the scene can be read at any time across the shutter.
use operandi_core::camera_light::*;
use operandi_core::item_common::ItemCommonEdit;
use operandi_core::motion_blur::*;
use operandi_core::*;

fn new_scene() -> Editor {
    let mut e = Editor::default();
    e.scene.new_mesh().unwrap();
    e.scene.add_default_camera_and_light().unwrap();
    e.next_item_id = e.scene.next_id;
    e
}

fn camera_id(e: &Editor) -> u64 {
    e.scene
        .items
        .iter()
        .find(|i| i.camera.is_some())
        .unwrap()
        .id
}

fn mesh_id(e: &Editor) -> u64 {
    e.scene.items.iter().find(|i| i.is_mesh()).unwrap().id
}

fn camera(e: &Editor) -> &MotionBlur {
    let id = camera_id(e);
    &e.scene
        .item(id)
        .unwrap()
        .camera
        .as_ref()
        .unwrap()
        .motion_blur
}

fn ok(e: &mut Editor, text: &str) {
    if let Some(Err(err)) = command_line::run_line(e, text) {
        panic!("{text}: {err}");
    }
}

#[test]
fn rows_start_at_cycles_defaults() {
    let e = new_scene();
    let m = camera(&e);
    assert!(!m.enable);
    assert_eq!(m.shutter, 0.5, "CP-22: half a frame");
    assert_eq!(m.position, ShutterPosition::Center);
    assert_eq!(m.rolling, RollingShutter::None);
    assert_eq!(m.rolling_duration, 0.1);
    let mesh = e.scene.item(mesh_id(&e)).unwrap();
    assert!(mesh.common.motion.is_none());
    assert_eq!(ItemMotion::default().steps, 1);
    assert!(ItemMotion::default().deformation);
    assert_eq!(ItemMotion::default().samples(), 3);
}

#[test]
fn edits_are_one_named_undo_step_and_bad_values_change_nothing() {
    let mut e = new_scene();
    let cam = camera_id(&e);
    for (change, name) in [
        (CameraEdit::MotionBlur(true), "Motion Blur"),
        (CameraEdit::Shutter(1.0), "Shutter"),
        (
            CameraEdit::ShutterPosition(ShutterPosition::Start),
            "Shutter Position",
        ),
        (
            CameraEdit::RollingShutter(RollingShutter::TopToBottom),
            "Rolling Shutter",
        ),
        (
            CameraEdit::RollingShutterDuration(0.3),
            "Rolling Shutter Duration",
        ),
    ] {
        let undo = e.history.undo.len();
        e.dispatch(Command::EditCamera {
            item: cam,
            edit: change,
        })
        .unwrap();
        assert_eq!(e.history.undo.len(), undo + 1);
        assert_eq!(e.history.undo.last().unwrap().label, name);
    }
    let before = camera(&e).clone();
    for bad in [
        CameraEdit::Shutter(-1.0),
        CameraEdit::Shutter(f64::NAN),
        CameraEdit::RollingShutterDuration(1.5),
    ] {
        assert!(
            e.dispatch(Command::EditCamera {
                item: cam,
                edit: bad
            })
            .is_err()
        );
    }
    assert_eq!(*camera(&e), before);
    let mesh = mesh_id(&e);
    let steps = Command::EditItemCommon {
        items: vec![mesh],
        edit: ItemCommonEdit::Motion(ItemMotionEdit::Steps(3)),
    };
    e.dispatch(steps).unwrap();
    assert_eq!(e.history.undo.last().unwrap().label, "Motion Blur Steps");
    for bad in [0, 8] {
        assert!(
            e.dispatch(Command::EditItemCommon {
                items: vec![mesh],
                edit: ItemCommonEdit::Motion(ItemMotionEdit::Steps(bad)),
            })
            .is_err()
        );
    }
    // A mesh's rows are for meshes only.
    assert!(
        e.dispatch(Command::EditItemCommon {
            items: vec![cam],
            edit: ItemCommonEdit::Motion(ItemMotionEdit::Deformation(false)),
        })
        .is_err()
    );
    e.dispatch(Command::Undo).unwrap();
    assert!(e.scene.item(mesh).unwrap().common.motion.is_none());
}

#[test]
fn save_and_reopen_at_version_166() {
    let mut e = new_scene();
    let plain = persistence::encode(&e.scene).unwrap();
    assert!(!String::from_utf8_lossy(&plain).contains("motion"));
    let cam = camera_id(&e);
    let mesh = mesh_id(&e);
    ok(&mut e, &format!("item.channel motionBlur true item:{cam}"));
    ok(&mut e, &format!("item.channel shutter 0.25 item:{cam}"));
    ok(
        &mut e,
        &format!("item.channel shutterPosition \"End on Frame\" item:{cam}"),
    );
    ok(
        &mut e,
        &format!("item.channel motionBlurSteps 2 item:{mesh}"),
    );
    ok(
        &mut e,
        &format!("item.channel deformationBlur false item:{mesh}"),
    );
    assert!(camera(&e).enable);
    assert_eq!(camera(&e).position, ShutterPosition::End);
    let bytes = persistence::encode(&e.scene).unwrap();
    let text = String::from_utf8_lossy(&bytes).into_owned();
    assert!(text.contains("\"version\": 166"), "motion blur needs 166");
    assert_eq!(persistence::decode(&bytes).unwrap(), e.scene);
    let old = text.replace("\"version\": 166", "\"version\": 159");
    let refused = persistence::decode(old.as_bytes()).unwrap_err();
    assert!(refused.contains("Motion Blur rows"), "{refused}");
}

#[test]
fn the_scene_reads_at_any_time_across_the_shutter() {
    let mut e = new_scene();
    let mesh = mesh_id(&e);
    ok(
        &mut e,
        &format!("transform.channel name:pos.X value:0 item:{mesh}"),
    );
    ok(&mut e, &format!("operandi.key.set channels:{mesh}:pos.X"));
    ok(&mut e, "operandi.time.set frame:24");
    ok(
        &mut e,
        &format!("transform.channel name:pos.X value:24 item:{mesh}"),
    );
    ok(&mut e, "operandi.time.set frame:12");
    let rate = e.scene.time.rate;
    let blur = MotionBlur {
        enable: true,
        shutter: 1.0,
        ..Default::default()
    };
    let now = e.scene.time.current;
    let x_at = |e: &Editor, k| {
        let t = blur.sample_time(now, rate, k, 3);
        let at = e.evaluated_at(t, evaluate::Purpose::Final);
        at.item(mesh).unwrap().transform.translation.x
    };
    let (open, middle, close) = (x_at(&e, 0), x_at(&e, 1), x_at(&e, 2));
    assert!(open < middle && middle < close, "{open} {middle} {close}");
    // The document itself stays at the current time.
    assert_eq!(e.scene.time.current, now);
}
