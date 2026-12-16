//! UIC-160, UIC-162. Kit buttons and typed commands use the same path.
use crate::*;
use operandi_core::interchange::lw_link::command::Invocation;
mod progress;
use operandi_core::interchange::lw_link::sync::Paired;
pub(crate) use progress::BakeJob;
use std::path::Path;

mod notice;
mod shot;
pub(crate) use shot::ReviewedShot;

pub(crate) struct Observer {
    tab: u64,
    // A tab can be reused for a new document with identical link metadata.
    document: operandi_core::DocumentToken,
    pair: Paired,
    notice: notice::PanelNotice,
}

#[cfg(test)]
mod sync_tests;

impl Operandi {
    pub(super) fn lwo_link_command(&mut self, args: &[String]) -> std::result::Result<(), String> {
        let invocation = Invocation::bind(args)?;
        let result = self.run_lwo_link(&invocation);
        let panel = match invocation.action() {
            "create" => "create",
            "import" | "checkpoint" | "reconnect" => "connect",
            "sourceMaterialX" => "source",
            "bake" => "bake",
            "sampledRig" => "sampled",
            "sceneCopy" | "rigCopy" => "scene",
            _ if invocation.is_shot() => "shot",
            _ if invocation.manages_owners() => "owners",
            _ if invocation.is_observation() => "sync",
            _ => "transfer",
        };
        self.lwo_result(panel, result)
    }

    fn lwo_owners(&mut self, action: &str, channels: &str) -> Result<String> {
        let edit = action != "owners";
        if edit && channels.trim().is_empty() {
            return Err("List the channels to assign".into());
        }
        if edit
            && self.lwo_observer.as_ref().is_some_and(|observer| {
                observer.tab == self.scenes.active_tab().id
                    && observer.document == self.editor.identities.document_token()
                    && observer.pair.holds_link(&self.editor)
            })
        {
            return Err("Use Stop Sync before changing owners on the paired link".into());
        }
        let report = self
            .editor
            .lwo_link(action, Path::new(""), None, channels, false)?;
        if edit {
            let _ = operandi_core::kit_panel::set(
                "lwo_link.owners",
                "channels",
                &serde_json::json!(""),
            );
        }
        Ok(report)
    }

    fn lwo_result(&mut self, panel: &str, result: Result<String>) -> Result<()> {
        let message = match &result {
            Ok(s) | Err(s) => s,
        };
        let _ = operandi_core::kit_panel::set(
            &format!("lwo_link.{panel}"),
            "status",
            &serde_json::json!(message),
        );
        self.status = result?;
        Ok(())
    }

    fn lwo_observation(
        &mut self,
        action: &str,
        path: &Path,
        send: &str,
        receive: &str,
    ) -> Result<String> {
        let tab = self.scenes.active_tab().id;
        if action == "stop" {
            if let Some(observer) = self.lwo_observer.take() {
                observer
                    .pair
                    .stop()
                    .map_err(|e| format!("Stopped locally. Could not notify Layout. {e}"))?;
            }
            return Ok("Stopped. Original and published files kept.".into());
        }
        if action == "pair" {
            if self.lwo_observer.is_some() {
                return Err("Stop the previous observation before pairing again".into());
            }
            let pair = Paired::pair(&self.editor, path)?;
            self.lwo_observer = Some(Box::new(Observer {
                tab,
                document: self.editor.identities.document_token(),
                pair,
                notice: Default::default(),
            }));
            // A previous decision must not preselect a source for a new
            // observation. Typed command use does not require a palette.
            for field in ["send", "receive"] {
                let _ =
                    operandi_core::kit_panel::set("lwo_link.sync", field, &serde_json::json!(""));
            }
            return Ok("Paired. Edit in Layout, end observation, remove the Master, then make and share a checkpoint.".into());
        }
        let observer = self
            .lwo_observer
            .as_mut()
            .ok_or("Pair the selected link first")?;
        observer.notice.hide();
        if observer.tab != tab {
            return Err("Return to the paired scene or stop this observation".into());
        }
        if observer.document != self.editor.identities.document_token() {
            return Err(
                "The paired document was replaced. Use Stop Sync and pair a fresh observation."
                    .into(),
            );
        }
        match action {
            "check" => {
                observer
                    .pair
                    .check_notice(&self.editor, path, observer.notice.announced.as_ref())
            }
            "apply" | "resolve" => {
                observer
                    .pair
                    .apply(&mut self.editor, path, send, receive, action == "resolve")
            }
            "rollback" => {
                observer.pair.rollback(&mut self.editor)?;
                self.lwo_observer = None;
                Ok("Undid the paired transfer. Generated copies retained.".into())
            }
            _ => Err("Unknown observation action".into()),
        }
    }

    fn run_lwo_link(&mut self, invocation: &Invocation<'_>) -> std::result::Result<String, String> {
        if self.lwo_bake_job.is_some() && !matches!(invocation.action(), "status" | "stop") {
            return Err("Finish or cancel the material bake first".into());
        }
        if invocation.is_shot() {
            return self.lwo_shot_command(invocation);
        }
        if invocation.manages_owners() {
            return self.lwo_owners(invocation.action(), invocation.owner_channels()?);
        }
        if invocation.is_observation() {
            let (path, send, receive) = invocation.observation()?;
            return self.lwo_observation(invocation.action(), path, send, receive);
        }
        if let Some(task) = invocation.background(&self.editor)? {
            self.lwo_bake_job = Some(BakeJob::start(task)?);
            return Ok("Baking the selected material channel…".into());
        }
        invocation.execute(&mut self.editor, &mut |_| true)
    }
}

#[test]
fn lwo_link_command_handles_paths_and_rejects_overwrite() {
    let _turn = crate::render_kit_tests::TABLE
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let root = std::env::temp_dir().join(format!("LWO Link {}", std::process::id()));
    std::fs::create_dir(&root).unwrap();
    let mut app = Operandi::empty_at(root.join("data"));
    let kit = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../kits/lwo_link");
    app.execute(&format!("operandi.kit.install path:{{{}}}", kit.display()));
    assert!(
        app.status.contains("Installed kit lwo_link"),
        "{}",
        app.status
    );
    app.execute("operandi.kit.enable id:lwo_link");
    app.editor.scene.new_mesh().unwrap();
    let id = app.editor.scene.selected_items()[0];
    app.editor.scene.item_mut(id).unwrap().mesh =
        operandi_core::Mesh::box_mesh(glam::DVec3::ZERO, glam::DVec3::ONE, 1)
            .unwrap()
            .into();
    let file = root.join("Two Words.lwo");
    operandi_core::kit_panel::set("lwo_link.create", "file", &serde_json::json!(file)).unwrap();
    app.press_kit_panel_button("lwo_link.create", 0);
    assert!(file.is_file(), "{}", app.status);
    app.press_kit_panel_button("lwo_link.transfer", 0);
    assert!(app.status.contains("up to date"), "{}", app.status);
    app.execute("operandi.lwoLink action:detach");
    app.execute(&format!(
        "operandi.lwoLink action:create file:{{{}}}",
        file.display()
    ));
    assert!(app.status.contains("exists"), "{}", app.status);
    check_material_buttons(&mut app, id, &root);
    app.execute("operandi.kit.disable id:lwo_link");
    std::fs::remove_dir_all(root).unwrap();
}

#[cfg(test)]
fn check_material_buttons(app: &mut Operandi, id: u64, root: &Path) {
    use glam::DVec2;
    use operandi_core::kit_panel::set;
    use serde_json::json;

    app.editor.scene.select_item(Some(id));
    let mesh = &mut app.editor.scene.item_mut(id).unwrap().mesh;
    mesh.faces[0].material = "Blue Paint".into();
    let mut rows: Vec<_> = mesh
        .faces
        .iter()
        .map(|f| vec![None; f.vertices.len()])
        .collect();
    rows[0] = vec![
        Some(DVec2::ZERO),
        Some(DVec2::X),
        Some(DVec2::ONE),
        Some(DVec2::Y),
    ];
    mesh.uv_maps.insert("Map A".into(), rows);
    app.editor
        .scene
        .shader_tree
        .ensure_material("Blue Paint", &Default::default())
        .unwrap();
    let output = root.join("Paint Roughness.png");
    for (field, value) in [
        ("material", json!("Blue Paint")),
        ("uvMap", json!("Map A")),
        ("channel", json!(1)),
        ("udim", json!(1001)),
        ("width", json!(8)),
        ("height", json!(4)),
        ("file", json!(output)),
    ] {
        set("lwo_link.bake", field, &value).unwrap();
    }
    app.press_kit_panel_button("lwo_link.bake", 0);
    assert!(app.lwo_bake_job.is_some(), "{}", app.status);
    finish_bake(app);
    assert!(
        output.is_file() && app.status.contains("32 covered") && app.status.contains("tile 1001"),
        "{}",
        app.status
    );
    app.press_kit_panel_button("lwo_link.bake", 0);
    finish_bake(app);
    assert!(app.status.contains("exists"), "{}", app.status);
    let normal = root.join("No Normal.png");
    set("lwo_link.bake", "file", &json!(normal)).unwrap();
    set("lwo_link.bake", "channel", &json!(4)).unwrap();
    app.press_kit_panel_button("lwo_link.bake", 0);
    finish_bake(app);
    assert!(
        !normal.exists() && app.status.contains("normal map"),
        "{}",
        app.status
    );
    let source = root.join("Missing Source.mtlx");
    set("lwo_link.source", "material", &json!("Blue Paint")).unwrap();
    set("lwo_link.source", "file", &json!(source)).unwrap();
    app.press_kit_panel_button("lwo_link.source", 0);
    assert!(
        !source.exists() && app.status.contains("LWO3"),
        "{}",
        app.status
    );
}

#[cfg(test)]
fn finish_bake(app: &mut Operandi) {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
    while app.lwo_bake_job.is_some() {
        assert!(std::time::Instant::now() < deadline, "{}", app.status);
        app.poll_lwo_bake();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

#[test]
fn lwo_link_scene_copy_panel_only_saves_to_a_fresh_sibling() {
    use operandi_core::{interchange::lws, kit_panel};
    let _turn = crate::render_kit_tests::TABLE
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let root = std::env::temp_dir().join(format!("LWS Copy {}", std::process::id()));
    std::fs::create_dir(&root).unwrap();
    let original = root.join("Layout shot.lws");
    let copy = root.join("Moved goal.lws");
    let saved = root.join("Native shot.opscene");
    let bytes = "LWSC\n8\nCurrentFrame 6\nFramesPerSecond 24\nAddNullObject 10000008 Goal\nObjectMotion\nNumChannels 1\nChannel 0\n{ Envelope\n  1\n  Key 1 0 0 0 0 0 0 0 0\n  Behaviors 1 1\n}\nAddCamera 30000000\nCameraName First\nFrameSize 1920 1080\nAddCamera 3000000A\nCameraName Second\nFrameSize 1440 1080\nResolutionMultiplier 0.5\nPixelAspect 1.3333333333333333\nCurrentCamera 1\n";
    std::fs::write(&original, bytes).unwrap();
    let mut app = Operandi::empty_at(root.join("open"));
    app.request_open_path(original.clone());
    assert_eq!(app.editor.scene.render.frame, [960, 540], "{}", app.status);
    let camera = app.editor.scene.render_camera().unwrap();
    assert_eq!(
        lws::layout_item_id(app.editor.scene.item(camera).unwrap()),
        Some(0x3000000a)
    );
    assert_eq!(app.editor.scene.time.current_frame(), 6);
    app.import_message = None;
    let goal = app.editor.scene.items[0].id;
    app.editor.scene.select_item(Some(goal));
    app.execute(&format!(
        "operandi.channel.setValues channels:{goal}:pos.X values:3"
    ));
    assert_eq!(
        app.editor.scene.item(goal).unwrap().transform.translation.x,
        3.,
        "{}",
        app.status
    );
    app.execute(&format!("scene.saveAs filename:{{{}}}", saved.display()));
    assert!(saved.exists(), "{}", app.status);
    drop(app);

    // A second app instance proves this is a disk reopen, not a tab switch.
    let mut app = Operandi::empty_at(root.join("reopen"));
    app.request_open_path(saved.clone());
    assert_eq!(app.path.as_deref(), Some(saved.as_path()), "{}", app.status);
    assert_eq!(app.editor.scene.render.frame, [960, 540]);
    assert_eq!(
        lws::layout_item_id(app.editor.scene.item(goal).unwrap()),
        Some(0x10000008)
    );
    let kit = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../kits/lwo_link");
    app.execute(&format!("operandi.kit.install path:{{{}}}", kit.display()));
    app.execute("operandi.kit.enable id:lwo_link");
    let panel = "lwo_link.scene";
    kit_panel::set(panel, "shot", &serde_json::json!(original)).unwrap();
    kit_panel::set(panel, "file", &serde_json::json!(copy)).unwrap();
    app.editor.scene.select_item(None);
    app.press_kit_panel_button(panel, 0);
    assert!(!copy.exists());
    assert!(app.status.contains("Select original"), "{}", app.status);
    app.editor.scene.select_item(Some(goal));
    let before = app.editor.scene.clone();
    app.execute(&format!(
        "operandi.lwoLink action:sceneCopy shot:{{{}}} file:{{{}}} replace:true",
        original.display(),
        copy.display()
    ));
    assert!(!copy.exists());
    assert!(app.status.contains("new sibling"), "{}", app.status);
    app.execute(&format!(
        "operandi.lwoLink action:sceneCopy shot:{{{}}}",
        original.display()
    ));
    assert!(!copy.exists());
    assert_eq!(app.editor.scene, before);
    // UIC-116, UIC-160. The second action shares the destination, but
    // ordinary object motion cannot be mistaken for a rig transfer.
    app.press_kit_panel_button(panel, 1);
    assert!(!copy.exists());
    assert!(app.status.contains("original joint"), "{}", app.status);
    assert_eq!(kit_panel::get(panel, "status").unwrap(), app.status);
    app.press_kit_panel_button(panel, 0);
    assert!(copy.is_file(), "{}", app.status);
    assert_eq!(kit_panel::get(panel, "status").unwrap(), app.status);
    assert_eq!(app.editor.scene, before);
    assert_eq!(std::fs::read_to_string(&original).unwrap(), bytes);
    assert_eq!(
        std::fs::read_to_string(&copy).unwrap(),
        bytes.replace("Key 1", "Key 3")
    );
    app.execute(&format!(
        "operandi.lwoLink action:sceneCopy shot:{{{}}} file:{{{}}}",
        original.display(),
        copy.display()
    ));
    assert!(app.status.contains("exists"), "{}", app.status);
    app.execute("operandi.kit.disable id:lwo_link");
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn lwo_link_open_without_an_explicit_display_size_keeps_new_scene_settings() {
    let _turn = crate::render_kit_tests::TABLE
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let root = std::env::temp_dir().join(format!("LWS Display {}", std::process::id()));
    std::fs::create_dir(&root).unwrap();
    let original = root.join("No frame.lws");
    std::fs::write(&original, "LWSC\n8\nAddCamera 30000000\nCameraName Main\n").unwrap();
    let mut expected = Scene::default();
    expected.use_new_scene_render_settings();
    let mut app = Operandi::empty_at(root.join("data"));
    app.request_open_path(original);
    assert_eq!(app.editor.scene.render, expected.render);
    assert_eq!(app.editor.scene.items[0].name, "Main");
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn lwo_link_rig_copy_panel_turns_an_original_joint_only() {
    use operandi_core::{interchange::lws, kit_panel};
    let _turn = crate::render_kit_tests::TABLE
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let root = std::env::temp_dir().join(format!("LWS Rig {}", std::process::id()));
    std::fs::create_dir(&root).unwrap();
    let original = root.join("Original.lws");
    let target = root.join("Turned.lws");
    let keys: String = (0..9)
        .map(|index| {
            let v = usize::from(index >= 6);
            format!("Channel {index}\n{{ Envelope\n  1\n  Key {v} 0 3 0 0 0 0 0 0\n  Behaviors 1 1\n}}\n")
        })
        .collect();
    let text = format!(
        "LWSC\n8\nAddNullObject 10000001 Rig\nAddBone 40000001\nBoneName Test\nBoneType 0\nBoneActive 0\nBoneRestPosition 0 0 0\nBoneRestDirection 0 0 0\nBoneRestLength 1\nParentItem 10000001\nBoneMotion\nNumChannels 9\n{keys}RotationOrder 3\nEndBones\n"
    );
    std::fs::write(&original, &text).unwrap();
    let mut app = Operandi::empty_at(root.join("data"));
    app.request_open_path(original.clone());
    app.import_message = None;
    let joint = app
        .editor
        .scene
        .items
        .iter()
        .find(|i| i.is_joint())
        .unwrap()
        .id;
    app.editor.scene.select_item(Some(joint));
    app.editor
        .scene
        .item_mut(joint)
        .unwrap()
        .transform
        .rotation
        .y = -0.25;
    let kit = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../kits/lwo_link");
    app.execute(&format!("operandi.kit.install path:{{{}}}", kit.display()));
    app.execute("operandi.kit.enable id:lwo_link");
    let panel = "lwo_link.scene";
    kit_panel::set(panel, "shot", &serde_json::json!(original)).unwrap();
    kit_panel::set(panel, "file", &serde_json::json!(target)).unwrap();
    let before = app.editor.scene.clone();
    app.press_kit_panel_button(panel, 1);
    assert!(target.exists(), "{}", app.status);
    assert_eq!(app.editor.scene, before);
    assert_eq!(std::fs::read_to_string(&original).unwrap(), text);
    let raw = std::fs::read(&target).unwrap();
    let after = lws::read_layout_2025(&raw, &target).unwrap();
    assert_eq!(after.scene.item(joint).unwrap().transform.rotation.y, -0.25);
    assert!(app.status.contains("Saved selected rig edits"));
    assert_eq!(kit_panel::get(panel, "status").unwrap(), app.status);
    app.execute("operandi.kit.disable id:lwo_link");
    drop(app);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn lwo_link_sampled_panel_checks_both_paths_and_bakes_in_one_step() {
    use operandi_core::{
        interchange::{self, ExportFormat},
        kit_panel,
        kits::kit_get::sha256_hex,
    };
    use serde_json::json;
    let _turn = crate::render_kit_tests::TABLE
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let root = std::env::temp_dir().join(format!("LWS Samples {}", std::process::id()));
    std::fs::create_dir(&root).unwrap();
    let path = root.join("Shot Copy.lws");
    let samples = root.join("Rig Samples.json");
    let obj = root.join("Body.lwo");
    let mut scene = Scene::default();
    scene.new_mesh_named(Some("Body".into())).unwrap();
    scene.items[0].mesh = operandi_core::Mesh::box_mesh(glam::DVec3::ZERO, glam::DVec3::ONE, 1)
        .unwrap()
        .into();
    interchange::export(&obj, &scene, ExportFormat::Lwo).unwrap();
    let keys: String = (0..9)
        .map(|index| {
            let v = usize::from(index >= 6);
            format!("Channel {index}\n{{ Envelope\n  1\n  Key {v} 0 3 0 0 0 0 0 0\n  Behaviors 1 1\n}}\n")
        })
        .collect();
    let source = format!(
        "LWSC\n8\nFramesPerSecond 24\nFirstFrame 0\nLastFrame 1\nCurrentFrame 1\nLoadObjectLayer 1 10000000 Body.lwo\nAddBone 40000001\nBoneName Joint\nBoneType 0\nBoneActive 0\nBoneRestPosition 0 0 0\nBoneRestDirection 0 0 0\nBoneRestLength 1\nParentItem 10000000\nBoneMotion\nNumChannels 9\n{keys}RotationOrder 3\nHController 3\nEndBones\n"
    );
    std::fs::write(&path, &source).unwrap();
    let payload = json!({
        "version": 1, "scene_sha256": sha256_hex(source.as_bytes()),
        "objects": [{"id":0x10000000, "sha256":sha256_hex(&std::fs::read(&obj).unwrap())}],
        "owner":0x10000000, "fps":24, "first":0, "last":1,
        "joints":[{"id":0x40000001, "parent":0x10000000, "rest":[0,0,0,0,0,0,1],
            "keys":[[0,0,0,0,0,0,1,1,1],[0,0,0,0.5,0,0,1,1,1]]}]
    });
    std::fs::write(&samples, payload.to_string()).unwrap();
    let mut app = Operandi::empty_at(root.join("data"));
    let kit = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../kits/lwo_link");
    app.execute(&format!("operandi.kit.install path:{{{}}}", kit.display()));
    app.execute("operandi.kit.enable id:lwo_link");
    let panel = "lwo_link.sampled";
    kit_panel::set(panel, "shot", &json!(path)).unwrap();
    kit_panel::set(panel, "file", &json!(samples)).unwrap();
    let mut before = app.editor.scene.clone();
    std::fs::write(&path, format!("{source}\n")).unwrap();
    app.press_kit_panel_button(panel, 0);
    assert!(app.status.contains("do not match"), "{}", app.status);
    assert_eq!(app.editor.scene, before);
    std::fs::write(&path, &source).unwrap();
    app.press_kit_panel_button(panel, 0);
    assert!(app.status.contains("baked 1"), "{}", app.status);
    assert_eq!(kit_panel::get(panel, "status").unwrap(), app.status);
    let baked = app.editor.scene.clone();
    let joint = baked.items.iter().find(|i| i.is_joint()).unwrap();
    assert_eq!(joint.transform.rotation.y, -0.5);
    before.time.current = baked.time.current;
    app.editor.dispatch(operandi_core::Command::Undo).unwrap();
    assert_eq!(app.editor.scene, before);
    app.editor.dispatch(operandi_core::Command::Redo).unwrap();
    assert_eq!(app.editor.scene, baked);
    assert_eq!(
        std::fs::read_to_string(&samples).unwrap(),
        payload.to_string()
    );
    app.execute("operandi.kit.disable id:lwo_link");
    drop(app);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
#[ignore = "Set OPERANDI_LWS_SAMPLED to the captured lead-10 LWS with its matching JSON"]
fn lwo_link_sampled_panel_layout_recording_survives_native_disk_reopen() {
    use operandi_core::{evaluate::Purpose, kit_panel};
    use serde_json::json;
    let _turn = crate::render_kit_tests::TABLE
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let path = std::path::PathBuf::from(std::env::var_os("OPERANDI_LWS_SAMPLED").unwrap());
    let samples = path.with_extension("json");
    let raw = std::fs::read(&samples).unwrap();
    let recorded: serde_json::Value = serde_json::from_slice(&raw).unwrap();
    let root = std::env::temp_dir().join(format!("LWS Measured Bake {}", std::process::id()));
    std::fs::create_dir(&root).unwrap();
    let saved = root.join("Measured Rig.opscene");
    let mut app = Operandi::empty_at(root.join("import"));
    let kit = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../kits/lwo_link");
    app.execute(&format!("operandi.kit.install path:{{{}}}", kit.display()));
    app.execute("operandi.kit.enable id:lwo_link");
    let panel = "lwo_link.sampled";
    kit_panel::set(panel, "shot", &json!(path)).unwrap();
    kit_panel::set(panel, "file", &json!(samples)).unwrap();
    app.press_kit_panel_button(panel, 0);
    assert!(
        app.status.contains("baked 3 joints on frames 0 through 24"),
        "{}",
        app.status
    );
    assert_eq!(kit_panel::get(panel, "status").unwrap(), app.status);
    app.execute(&format!("scene.saveAs filename:{{{}}}", saved.display()));
    assert!(saved.is_file(), "{}", app.status);
    app.execute("operandi.kit.disable id:lwo_link");
    drop(app);

    let mut after = Operandi::empty_at(root.join("reopen"));
    after.request_open_path(saved.clone());
    assert_eq!(
        after.path.as_deref(),
        Some(saved.as_path()),
        "{}",
        after.status
    );
    after.import_message = None;
    assert!(after.editor.scene.animation.rig.pieces.is_empty());
    let joints = ["Upper", "Lower", "Tip"].map(|name| {
        after
            .editor
            .scene
            .items
            .iter()
            .find(|item| item.name == name && item.is_joint())
            .unwrap()
            .id
    });
    let mut worst: f64 = 0.;
    for frame in 0..=24 {
        after.execute(&format!("operandi.time.set frame:{frame}"));
        assert_eq!(after.editor.scene.time.current_frame(), frame);
        let shown = after.editor.evaluated(Purpose::Final);
        for (idx, id) in joints.into_iter().enumerate() {
            let expected = &recorded["joints"][idx]["keys"][frame as usize];
            let rotation = shown.item(id).unwrap().transform.rotation;
            for (v, slot) in [(-rotation.y, 3), (-rotation.x, 4), (rotation.z, 5)] {
                let delta = (v - expected[slot].as_f64().unwrap()).abs();
                worst = worst.max(delta);
            }
        }
        let mesh = shown
            .items
            .iter()
            .find(|i| i.is_mesh() && i.mesh_stack.is_some())
            .unwrap();
        assert_eq!(mesh.mesh.vertices.len(), 4);
        assert!(mesh.mesh.vertices.iter().all(|p| p.is_finite()));
    }
    // The native disk format retains double-precision Euler keys.
    assert!(worst < 1e-12, "{worst}");
    eprintln!("Native disk reopen measured 75 joint rotations, worst HPB difference {worst} rad");
    assert!(std::fs::read(samples).unwrap() == raw);
    drop(after);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
#[ignore = "Set OPERANDI_LWS_CONTROLS to the parent of the measured lead-09 folder"]
fn lwo_link_goal_key_edit_survives_disk_reopen_and_matches_layout_input() {
    use operandi_core::{evaluate::Purpose, interchange::lws, kit_panel};
    use serde_json::json;
    let _turn = crate::render_kit_tests::TABLE
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let dir = std::path::PathBuf::from(std::env::var_os("OPERANDI_LWS_CONTROLS").unwrap())
        .join("lead-09");
    let root = std::env::temp_dir().join(format!("LWS Measured Goal {}", std::process::id()));
    std::fs::create_dir(&root).unwrap();
    let source = root.join("Original.lws");
    let saved = root.join("Moved Goal.opscene");
    let copy = root.join("Selected Goal.lws");
    let raw = std::fs::read(dir.join("base.lws")).unwrap();
    std::fs::write(&source, &raw).unwrap();
    let mut app = Operandi::empty_at(root.join("open"));
    app.request_open_path(source.clone());
    app.import_message = None;
    let id = |lw| {
        app.editor
            .scene
            .items
            .iter()
            .find(|i| lws::layout_item_id(i) == Some(lw))
            .unwrap()
            .id
    };
    let (goal, tip) = (id(0x10000001), id(0x40020000));
    assert_eq!(app.editor.scene.animation.rig.pieces[0].targets, [goal]);
    app.editor.scene.select_item(Some(goal));
    let keys = [0, 12, 15, 24, 30]
        .map(|f| format!("{goal}:pos.X@{f}"))
        .join(",");
    app.execute(&format!("operandi.key.select keys:{keys}"));
    app.execute("operandi.key.offset value:0.05");
    let x = operandi_core::animation::ChannelKey::new(goal, "pos.X");
    let offsets = &app.editor.scene.animation.channels[&x].curve.keys;
    assert_eq!(offsets.len(), 5);
    assert_eq!(offsets[0].value, 0.2, "{}", app.status);
    app.execute(&format!("scene.saveAs filename:{{{}}}", saved.display()));
    assert!(saved.exists(), "{}", app.status);
    drop(app);

    let mut app = Operandi::empty_at(root.join("reopen"));
    app.request_open_path(saved.clone());
    assert_eq!(app.path.as_deref(), Some(saved.as_path()), "{}", app.status);
    app.import_message = None;
    let mut worst: f64 = 0.;
    for frame in 0..=24 {
        app.execute(&format!("operandi.time.set frame:{frame}"));
        assert_eq!(app.editor.scene.time.current_frame(), frame);
        let shown = app.editor.evaluated(Purpose::Final);
        let pos = |id| shown.world_matrix(id).unwrap().w_axis.truncate();
        worst = worst.max(pos(tip).distance(pos(goal)));
    }
    // The edited planar goal is reachable throughout this measured shot.
    assert!(worst < 1e-10, "{worst}");
    let kit = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../kits/lwo_link");
    app.execute(&format!("operandi.kit.install path:{{{}}}", kit.display()));
    app.execute("operandi.kit.enable id:lwo_link");
    let panel = "lwo_link.scene";
    kit_panel::set(panel, "shot", &json!(source)).unwrap();
    kit_panel::set(panel, "file", &json!(copy)).unwrap();
    app.editor.scene.select_item(Some(goal));
    app.press_kit_panel_button(panel, 0);
    assert!(copy.is_file(), "{}", app.status);
    assert!(std::fs::read(&copy).unwrap() == std::fs::read(dir.join("14-goal.lws")).unwrap());
    assert!(std::fs::read(source).unwrap() == raw);
    eprintln!(
        "Native goal edit matched 14-goal exactly. Worst tip distance across 25 frames {worst} m"
    );
    app.execute("operandi.kit.disable id:lwo_link");
    drop(app);
    std::fs::remove_dir_all(root).unwrap();
}
