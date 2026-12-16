use super::*;
use crate::animation::{self, ChannelKey};
use crate::interchange::{self, ExportFormat, lws::layout_item_id};
use crate::{Command, Mesh, evaluate::Purpose, time_tick::Tick};
use glam::DVec3;
use serde_json::{Value, json};
use std::fs;
use std::path::PathBuf;

const BODY: u32 = 0x10000000;
const ROOT: u32 = 0x40000000;
const MID: u32 = 0x40010000;
const END: u32 = 0x40020000;
// Double-precision angle wrapping and linear interpolation.
const EPS: f64 = 1e-10;

struct Fixture {
    _dir: tempfile::TempDir,
    shot: PathBuf,
    object: PathBuf,
    sidecar: PathBuf,
    source: String,
    samples: Value,
}

fn fixture() -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    let shot = dir.path().join("Test Shot.lws");
    let sidecar = shot.with_extension("json");
    let object = dir.path().join("Box.lwo");
    let source = super::super::solvers::chain(false)
        .replace("FirstFrame 0", "FirstFrame -2")
        .replace("LastFrame 24", "LastFrame 2")
        .replace("CurrentFrame 6", "CurrentFrame 0")
        .replace(
            "AddNullObject 10000000 Root",
            "LoadObjectLayer 1 10000000 Box.lwo",
        );
    let mut scene = Scene::default();
    scene.new_mesh_named(Some("Body".into())).unwrap();
    scene.items[0].mesh = Mesh::box_mesh(DVec3::ZERO, DVec3::ONE, 1).unwrap().into();
    interchange::export(&object, &scene, ExportFormat::Lwo).unwrap();
    fs::write(&shot, &source).unwrap();
    let joint = |id, parent, z| {
        let keys: Vec<_> = [3.1, -3.1, -3., -2.9, -2.8]
            .map(|h| {
                let angle = if id == ROOT { h } else { 0. };
                [0., 0., z, angle, 0., 0., 1., 1., 1.]
            })
            .to_vec();
        json!({"id":id,"parent":parent,"rest":[0.,0.,z,0.,0.,0.,0.5],"keys":keys})
    };
    let samples = json!({
        "version":1, "scene_sha256":digest(source.as_bytes()), "owner":BODY,
        "first":-2, "last":2, "fps":24.,
        "objects":[{"id":BODY, "sha256":digest(&fs::read(&object).unwrap())}],
        "joints":[joint(MID,ROOT,0.5),joint(ROOT,BODY,0.),joint(END,MID,0.5)]
    });
    fs::write(&sidecar, samples.to_string()).unwrap();
    Fixture {
        _dir: dir,
        shot,
        object,
        sidecar,
        source,
        samples,
    }
}

impl Fixture {
    fn run(&self, editor: &mut Editor) -> Result<String> {
        editor.lwo_link("sampledRig", &self.sidecar, Some(&self.shot), "", false)
    }
}

#[test]
fn explicit_bake_preserves_controls_scales_selection_setup_and_undo() {
    let f = fixture();
    // A nearby JSON file never changes the ordinary shot import.
    let live = read_layout_2025(f.source.as_bytes(), &f.shot).unwrap();
    assert_eq!(live.scene.animation.rig.pieces.len(), 1);
    let mut editor = Editor::default();
    let old = editor
        .scene
        .add_group_locator_named(Some("Old".into()))
        .unwrap();
    editor.scene.select_item(Some(old));
    let mut before = editor.scene.clone();
    let message = f.run(&mut editor).unwrap();
    assert!(message.contains("baked 3 joints on frames -2 through 2"));
    assert!(!message.contains("editable two-bone"));
    let after = editor.scene.clone();
    assert_eq!(after.selected_items(), [old]);
    assert!(after.animation.rig.pieces.is_empty());
    assert!(
        after
            .items
            .iter()
            .all(|item| layout_item_id(item).is_none())
    );
    let root = after.items.iter().find(|i| i.name == "Upper").unwrap().id;
    let goal = after.items.iter().find(|i| i.name == "Goal").unwrap().id;
    assert_eq!(
        after.animation.channels[&ChannelKey::new(goal, "pos.X")]
            .curve
            .keys
            .len(),
        2
    );
    for joint in after.items.iter().filter(|i| i.is_joint()) {
        for name in TRANSFORM_CHANNELS {
            let channel = &after.animation.channels[&ChannelKey::new(joint.id, name)];
            assert_eq!(channel.curve.keys.len(), 5);
            assert_eq!(channel.curve.keys[0].time, after.time.rate.tick_of(-2));
            assert_eq!(channel.curve.keys[4].time, after.time.rate.tick_of(2));
        }
    }
    let mut reopened = super::super::tests::reopen(&after);
    let mid = animation::evaluate_at(&reopened, Tick::from_seconds(-1.5 / 24.));
    assert!((mid.item(root).unwrap().transform.rotation.y + std::f64::consts::PI).abs() < EPS);
    reopened.animation.setup = true;
    animation::repose(&mut reopened);
    assert_eq!(reopened.item(root).unwrap().transform.rotation, DVec3::ZERO);
    assert_eq!(reopened.item(root).unwrap().transform.scale, DVec3::ONE);
    let shown = editor.evaluated(Purpose::Final);
    assert!(shown.world_matrix(root).unwrap().is_finite());
    before.time.current = after.time.current;
    editor.dispatch(Command::Undo).unwrap();
    assert_eq!(editor.scene, before);
    editor.dispatch(Command::Redo).unwrap();
    assert_eq!(editor.scene, after);
    assert_eq!(fs::read_to_string(&f.shot).unwrap(), f.source);
    assert_eq!(
        fs::read_to_string(&f.sidecar).unwrap(),
        f.samples.to_string()
    );
}

#[test]
fn reject_stale_ambiguous_incomplete_or_unbounded_data_atomically() {
    let f = fixture();
    let mut editor = Editor::default();
    editor.scene.new_mesh().unwrap();
    let before = editor.scene.clone();
    let refuse = |editor: &mut Editor, path: &str, replacement: Value| {
        let mut data = f.samples.clone();
        *data.pointer_mut(path).unwrap() = replacement;
        fs::write(&f.sidecar, data.to_string()).unwrap();
        assert!(f.run(editor).is_err(), "{path}");
        assert_eq!(editor.scene, before);
    };
    for (path, value) in [
        ("/version", json!(2)),
        ("/first", json!(i64::MIN)),
        ("/last", json!(10_000)),
        ("/last", json!(-3)),
        ("/fps", json!(30)),
        ("/fps", json!(24.001)),
        ("/owner", json!(BODY + 1)),
        ("/scene_sha256", json!("wrong")),
        ("/objects", json!([])),
        ("/objects/0/id", json!(BODY + 1)),
        ("/objects/0/sha256", json!("different")),
        (
            "/objects",
            json!([f.samples["objects"][0], f.samples["objects"][0]]),
        ),
        ("/joints", json!([])),
        ("/joints", json!([f.samples["joints"][0]])),
        ("/joints/1/id", json!(MID)),
        ("/joints/0/parent", json!(BODY)),
        ("/joints/1/rest/4", json!(1.5)),
        ("/joints/2/rest/6", json!(3.)),
        ("/joints/0/keys", json!([])),
        ("/joints/1/keys/0", json!([0., 0., 0.])),
        ("/joints/1/keys/0/6", json!(0)),
        ("/joints/1/keys/0/7", json!(-1)),
        ("/joints/1/keys/0/4", json!(1e300)),
    ] {
        refuse(&mut editor, path, value);
    }
    let mut unknown = f.samples.clone();
    unknown["path"] = json!("ignored.lws");
    for text in [
        unknown.to_string(),
        "{}".to_owned(),
        f.samples.to_string().replacen('{', "{\"owner\":0,", 1),
    ] {
        fs::write(&f.sidecar, text).unwrap();
        assert!(f.run(&mut editor).is_err());
        assert_eq!(editor.scene, before);
    }
    assert!(
        editor
            .lwo_link("sampledRig", &f.sidecar, Some(&f.shot), "", true)
            .is_err()
    );
    assert!(
        editor
            .lwo_link("sampledRig", &f.sidecar, None, "", false)
            .is_err()
    );
    assert_eq!(editor.scene, before);
    assert!(editor.history.undo.is_empty());
}

#[test]
fn changed_shot_or_dependency_never_commits_partial_import() {
    let f = fixture();
    let mut editor = Editor::default();
    let before = editor.scene.clone();
    fs::write(&f.shot, format!("{}\n", f.source)).unwrap();
    assert!(f.run(&mut editor).unwrap_err().contains("do not match"));
    for timing in ["FirstFrame -2", "LastFrame 2", "FramesPerSecond 24"] {
        let missing = f.source.replace(timing, "");
        let mut samples = f.samples.clone();
        samples["scene_sha256"] = json!(digest(missing.as_bytes()));
        fs::write(&f.shot, missing).unwrap();
        fs::write(&f.sidecar, samples.to_string()).unwrap();
        assert!(
            f.run(&mut editor)
                .unwrap_err()
                .contains("Missing shot timing")
        );
        assert_eq!(editor.scene, before);
    }
    fs::write(&f.shot, &f.source).unwrap();
    fs::write(&f.sidecar, f.samples.to_string()).unwrap();
    let mut changed = Scene::default();
    changed.new_mesh_named(Some("Different".into())).unwrap();
    changed.items[0].mesh = Mesh::box_mesh(DVec3::ZERO, DVec3::splat(2.), 1)
        .unwrap()
        .into();
    let original = fs::read(&f.object).unwrap();
    interchange::export(&f.object, &changed, ExportFormat::Lwo).unwrap();
    assert!(f.run(&mut editor).unwrap_err().contains("do not match"));
    fs::write(&f.object, original).unwrap();
    let mut staged = before.clone();
    let mut batch = disk::Batch::default();
    import(&editor, &mut staged, &f.shot, &f.sidecar, &mut batch).unwrap();
    fs::write(&f.sidecar, b"{}").unwrap();
    assert!(batch.publish().unwrap_err().contains("changed"));
    assert_eq!(editor.scene, before);
}

#[test]
fn enforce_file_and_pose_limits_before_native_key_allocation() {
    let f = fixture();
    let mut data = f.samples.clone();
    let raw = f.source.as_bytes();
    data["joints"] = json!(vec![&f.samples["joints"][0]; MAX_JOINTS + 1]);
    assert!(Capture::parse(data.to_string().as_bytes(), raw).is_err());
    data["joints"] = json!(vec![&f.samples["joints"][0]; MAX_JOINTS]);
    data["last"] = json!(150);
    assert!(Capture::parse(data.to_string().as_bytes(), raw).is_err());
    let file = fs::OpenOptions::new().write(true).open(&f.sidecar).unwrap();
    file.set_len(MAX_JSON + 1).unwrap();
    let mut editor = Editor::default();
    assert!(f.run(&mut editor).is_err());
    assert!(editor.scene.items.is_empty());
}

#[test]
fn imported_keys_keep_source_seconds_in_a_differently_timed_document() {
    use crate::time_tick::FrameRate;
    let f = fixture();
    let mut editor = Editor::default();
    let old = editor
        .scene
        .add_group_locator_named(Some("Old".into()))
        .unwrap();
    let old_x = ChannelKey::new(old, "pos.X");
    editor.scene.animation.channels.insert(
        old_x.clone(),
        animation::AnimChannel {
            rest: 0.,
            curve: {
                let mut c = Curve::default();
                c.set(Tick::ZERO, 0.);
                c.set(FrameRate::FPS_30.tick_of(6), 1.);
                c
            },
        },
    );
    editor.scene.time.rate = FrameRate::FPS_30;
    let before = editor.scene.clone();
    let message = f.run(&mut editor).unwrap();
    assert!(message.contains("timeline"), "{message}");
    let after = super::super::tests::reopen(&editor.scene);
    assert_eq!(after.time, before.time);
    assert_eq!(
        after.animation.channels[&old_x],
        before.animation.channels[&old_x]
    );
    let root = after.items.iter().find(|i| i.name == "Upper").unwrap().id;
    let y = &after.animation.channels[&ChannelKey::new(root, "rot.Y")];
    assert_eq!(y.curve.keys[1].time, FrameRate::FPS_24.tick_of(-1));
    assert_eq!(y.curve.keys[3].time, FrameRate::FPS_24.tick_of(1));
    let halfway = animation::evaluate_at(&after, Tick::from_seconds(-1.5 / 24.));
    assert!((halfway.item(root).unwrap().transform.rotation.y + std::f64::consts::PI).abs() < EPS);
}

#[test]
fn refuses_cumulative_scale_overflow_even_away_from_the_current_frame() {
    let f = fixture();
    let mut editor = Editor::default();
    let before = editor.scene.clone();
    for scale in [1e25, 1e-25] {
        let mut data = f.samples.clone();
        for i in [0, 1] {
            data["joints"][i]["keys"][4][6] = json!(scale);
        }
        fs::write(&f.sidecar, data.to_string()).unwrap();
        assert!(
            f.run(&mut editor)
                .unwrap_err()
                .contains("out of range in mesh space")
        );
        assert_eq!(editor.scene, before);
        assert!(editor.history.undo.is_empty());
    }
}

#[test]
fn bake_only_the_recorded_owner_and_retain_other_goals() {
    let f = fixture();
    let generated = super::super::solvers::chain(false);
    let second = generated[generated.find("AddNullObject").unwrap()..]
        .replace("10000000", "10000002")
        .replace("10000001", "10000003")
        .replace("40000000", "40000002")
        .replace("40010000", "40010002")
        .replace("40020000", "40020002")
        .replace("Upper", "Other Upper")
        .replace("10000003 Goal", "10000003 Other Goal");
    let source = f.source.clone() + &second;
    fs::write(&f.shot, &source).unwrap();
    let mut data = f.samples.clone();
    data["scene_sha256"] = json!(digest(source.as_bytes()));
    data["joints"][1]["keys"][2] = json!([0.1, 0.2, 0.3, 3.2, 0.4, -0.5, 1.1, 1.2, 1.3]);
    fs::write(&f.sidecar, data.to_string()).unwrap();
    let original = read_layout_2025(source.as_bytes(), &f.shot).unwrap();
    assert_eq!(original.scene.animation.rig.pieces.len(), 2);
    let mut editor = Editor::default();
    editor.scene.new_mesh().unwrap();
    let note = f.run(&mut editor).unwrap();
    assert!(!note.contains("Skeleton 10000000"));
    assert!(note.contains("Skeleton 10000002"), "{note}");
    let after = super::super::tests::reopen(&editor.scene);
    assert_eq!(after.animation.rig.pieces.len(), 1);
    let live = &after.animation.rig.pieces[0];
    assert_eq!(after.item(live.item).unwrap().name, "Other Upper");
    assert_eq!(after.item(live.targets[0]).unwrap().name, "Other Goal");
    assert!(
        after
            .animation
            .channels
            .contains_key(&ChannelKey::new(live.id, "blend"))
    );
    let root = after.items.iter().find(|i| i.name == "Upper").unwrap();
    let file = DMat4::from_scale_rotation_translation(
        DVec3::new(1.1, 1.2, 1.3),
        DQuat::from_euler(EulerRot::YXZ, 3.2, 0.4, -0.5),
        DVec3::new(0.1, 0.2, 0.3),
    );
    let mirror = DMat4::from_scale(DVec3::new(1., 1., -1.));
    assert!(
        after
            .world_matrix(root.id)
            .unwrap()
            .abs_diff_eq(mirror * file * mirror, EPS)
    );
}
