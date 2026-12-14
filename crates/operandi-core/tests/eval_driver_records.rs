use operandi_core::animation::ChannelKey;
use operandi_core::camera_light::LightKind;
use operandi_core::editor::kit_edit::{
    DriverMix, DriverOutput, DriverRecord, DriverStack, Edit, EditPlan,
};
use operandi_core::eval_state::driver_nodes::Port;
use operandi_core::eval_state::driver_records::{Catalog, Declaration, NamedPort, resolve, wire};
use operandi_core::eval_state::drivers::{
    BatchId, Document, Host, KitGeneration, Request, Value, ValueKind,
};
use operandi_core::time_tick::Tick;
use operandi_core::{Command, Editor, persistence};
use operandi_kit_api::identity::ItemId;
use operandi_kit_api::value::ChannelAddress;

fn light(editor: &mut Editor) -> ItemId {
    editor
        .dispatch(Command::NewLight(LightKind::Point))
        .unwrap();
    ItemId(editor.scene.active().unwrap().id)
}

fn address(item: ItemId, key: &str) -> ChannelAddress {
    ChannelAddress {
        item,
        key: key.into(),
    }
}

fn driven(item: ItemId, kind: &str, inputs: Vec<ChannelAddress>, outputs: &[&str]) -> Edit {
    Edit::SetDrivers {
        item,
        drivers: DriverStack::new(vec![DriverRecord {
            kind: kind.into(),
            version: 1,
            settings: serde_json::json!({}),
            inputs: inputs.into_iter().map(Some).collect(),
            outputs: outputs
                .iter()
                .map(|channel| DriverOutput {
                    channel: (*channel).into(),
                    mix: DriverMix::Override,
                })
                .collect(),
        }])
        .unwrap(),
    }
}

fn declaration(label: &str, inputs: &[&str], outputs: &[&str]) -> Declaration {
    let named = |name: &&str| NamedPort {
        name: (*name).into(),
        kind: ValueKind::Number,
        default: None,
        repeat: false,
    };
    Declaration {
        label: label.into(),
        inputs: inputs.iter().map(named).collect(),
        outputs: outputs.iter().map(named).collect(),
    }
}

struct Callback(bool);

impl Host for Callback {
    fn generation(&self, _: &str, _: u32) -> Option<KitGeneration> {
        self.0.then_some(KitGeneration(1))
    }

    fn evaluate(&mut self, request: Request<'_>) -> Result<Vec<Value>, String> {
        match (request.batch.kind.as_str(), request.inputs) {
            ("test.split", [Value::Number(n)]) => {
                Ok(vec![Value::Number(*n), Value::Number(n * 2.0)])
            }
            ("test.sum", [Value::Number(a), Value::Number(b)]) => Ok(vec![Value::Number(a + b)]),
            _ => panic!("unexpected callback"),
        }
    }
}

fn sampled(editor: &mut Editor, catalog: &Catalog, dest: ItemId, installed: bool) -> Value {
    let resolved = resolve(&editor.scene, catalog).unwrap();
    let sampled = editor.eval.drivers().sample(
        Document(1),
        editor.scene.time.current,
        resolved.schematic.schedule(),
        &resolved.keyed,
        &mut Callback(installed),
    );
    let target = ChannelKey::new(dest.0, "intensity");
    sampled
        .values
        .get(&target)
        .unwrap_or(&resolved.keyed[&target])
        .clone()
}

#[test]
fn saved_two_output_wires_use_lane_c_commands_and_reopen_with_keys() {
    let mut editor = Editor::default();
    let source = light(&mut editor);
    let dest = light(&mut editor);
    EditPlan {
        operations: vec![
            Edit::SetKey {
                address: address(source, "intensity"),
                package_version: None,
                time: Tick::ZERO,
                value: Value::Number(2.0),
            },
            Edit::SetKey {
                address: address(source, "intensity"),
                package_version: None,
                time: Tick::from_seconds(2.0),
                value: Value::Number(6.0),
            },
            Edit::SetChannel {
                address: address(dest, "intensity"),
                package_version: None,
                value: Value::Number(4.0),
            },
            driven(
                source,
                "test.split",
                vec![address(source, "intensity")],
                &["pos.X", "pos.Y"],
            ),
            driven(
                dest,
                "test.sum",
                vec![address(source, "pos.Z"); 2],
                &["intensity"],
            ),
        ],
    }
    .replay(&mut editor)
    .unwrap();
    let catalog = Catalog::from([
        (
            ("test.split".into(), 1),
            declaration("Split", &["Source"], &["Once", "Twice"]),
        ),
        (
            ("test.sum".into(), 1),
            declaration("Sum", &["First", "Second"], &["Sum"]),
        ),
    ]);
    let port = |id: ItemId, name| Port {
        node: BatchId {
            item: id.0,
            slot: 0,
        },
        name,
    };
    let mark = editor.history.history_mark;
    wire(
        &editor.scene,
        &catalog,
        port(source, "Once"),
        port(dest, "First"),
    )
    .unwrap()
    .replay(&mut editor)
    .unwrap();
    let discarded = wire(
        &editor.scene,
        &catalog,
        port(source, "Twice"),
        port(dest, "Second"),
    )
    .unwrap();
    assert_eq!(
        sampled(&mut editor, &catalog, dest, true),
        Value::Number(2.0)
    );
    assert_eq!(editor.steps_since(mark), 1);
    discarded.replay(&mut editor).unwrap();
    assert_eq!(
        sampled(&mut editor, &catalog, dest, true),
        Value::Number(6.0)
    );
    assert_eq!(editor.steps_since(mark), 2);

    assert!(
        wire(
            &editor.scene,
            &catalog,
            port(dest, "Sum"),
            port(source, "Source")
        )
        .unwrap_err()
        .contains("intensity")
    );
    let before_cycle = editor.scene.clone();
    assert!(
        EditPlan {
            operations: vec![driven(
                source,
                "test.split",
                vec![address(dest, "intensity")],
                &["pos.X", "pos.Y"],
            )],
        }
        .replay(&mut editor)
        .unwrap_err()
        .contains("intensity")
    );
    assert_eq!(editor.scene, before_cycle);

    editor
        .set_current_time(Tick::from_seconds(1.0), false)
        .unwrap();
    assert_eq!(
        sampled(&mut editor, &catalog, dest, true),
        Value::Number(12.0)
    );
    editor.set_current_time(Tick::ZERO, false).unwrap();
    assert_eq!(editor.steps_since(mark), 2);
    editor.dispatch(Command::Undo).unwrap();
    assert_eq!(
        sampled(&mut editor, &catalog, dest, true),
        Value::Number(2.0)
    );
    editor.dispatch(Command::Redo).unwrap();
    assert_eq!(
        sampled(&mut editor, &catalog, dest, true),
        Value::Number(6.0)
    );

    let bytes = persistence::encode(&editor.scene).unwrap();
    let mut reopened = Editor {
        scene: persistence::decode(&bytes).unwrap(),
        ..Editor::default()
    };
    assert_eq!(
        sampled(&mut reopened, &Catalog::new(), dest, false),
        Value::Number(4.0)
    );
    assert_eq!(
        sampled(&mut reopened, &catalog, dest, true),
        Value::Number(6.0)
    );
}

struct RuntimeCallback {
    catalog: Catalog,
    generation: KitGeneration,
    invalid: bool,
    calls: std::sync::atomic::AtomicUsize,
}

impl operandi_core::eval_state::RuntimeHost for RuntimeCallback {
    fn catalog(&self) -> &Catalog {
        &self.catalog
    }

    fn generation(&self, kind: &str, version: u32) -> Option<KitGeneration> {
        self.catalog
            .contains_key(&(kind.into(), version))
            .then_some(self.generation)
    }

    fn evaluate(&self, request: Request<'_>) -> Result<Vec<Value>, String> {
        self.calls
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        match (request.batch.kind.as_str(), request.inputs) {
            ("sample.split", [Value::Number(n)]) if self.invalid => {
                Ok(vec![Value::Number(*n), Value::Bool(false)])
            }
            ("sample.split", [Value::Number(n)]) => {
                Ok(vec![Value::Number(*n), Value::Number(n * 2.0)])
            }
            ("sample.sum", [Value::Number(a), Value::Number(b)]) => Ok(vec![Value::Number(a + b)]),
            _ => panic!("Unexpected driver inputs"),
        }
    }
}

#[test]
fn installed_driver_pose_feeds_display_picking_and_final_without_editing_authored_scene() {
    use operandi_core::{command_exec, evaluate::Purpose, rig_schematic};
    use serde_json::{Map, Value as Json, json};
    use std::sync::{Arc, atomic::Ordering};

    let mut editor = Editor::default();
    let source = light(&mut editor);
    let dest = light(&mut editor);
    let mut split = declaration("Split", &["Source"], &["Straight", "Double"]);
    split.inputs[0].default = Some(Value::Number(3.0));
    let catalog = Catalog::from([
        (("sample.split".into(), 1), split),
        (
            ("sample.sum".into(), 1),
            declaration("Sum", &["First", "Second"], &["Sum"]),
        ),
    ]);
    let callback = Arc::new(RuntimeCallback {
        catalog: catalog.clone(),
        generation: KitGeneration(1),
        invalid: false,
        calls: Default::default(),
    });
    let document = editor.kit_callback_basis().document;
    editor
        .eval
        .set_driver_host(document, Some(callback.clone()));
    let stack = |editor: &mut Editor, id: ItemId, kind, inputs: Json, outputs| {
        let stack = json!([{ "kind": kind, "version": 1, "settings": {}, "inputs": inputs,
            "outputs": outputs }]);
        let command = format!("operandi.kit.driverStack item:{} stack:{{{stack}}}", id.0);
        assert_eq!(
            operandi_core::command_line::run_line(editor, &command),
            Some(Ok(None))
        );
    };
    let output = |channel| json!({"channel": channel, "mix": {"mode": "override"}});
    stack(
        &mut editor,
        source,
        "sample.split",
        json!([null]),
        vec![output("pos.X"), output("pos.Y")],
    );
    stack(
        &mut editor,
        dest,
        "sample.sum",
        json!([address(source, "pos.Z"), address(source, "pos.Z")]),
        vec![output("pos.Y")],
    );
    let mark = editor.history.history_mark;
    for port in 0..2 {
        command_exec::run(
            &mut editor,
            "operandi.kit.driverWire",
            json!({
                "source": source, "sourceSlot": 0, "output": port,
                "target": dest, "targetSlot": 0, "input": port,
            })
            .as_object()
            .unwrap(),
        )
        .unwrap();
    }
    let schematic: Json = serde_json::from_str(
        &rig_schematic::answer(&editor, "operandi.rig.schematic", &Map::new())
            .unwrap()
            .unwrap(),
    )
    .unwrap();
    assert!(
        schematic["wires"]
            .as_array()
            .unwrap()
            .iter()
            .any(|wire| { wire["from_port"] == "Double" && wire["to_port"] == "Second" })
    );
    assert_eq!(editor.steps_since(mark), 2);
    let authored = editor.scene.clone();
    let shown_height = |editor: &Editor, purpose| {
        editor
            .evaluated(purpose)
            .item(dest.0)
            .unwrap()
            .transform
            .translation[1]
    };
    for purpose in [
        Purpose::Pick,
        Purpose::Display { base_edit: None },
        Purpose::Final,
    ] {
        assert_eq!(shown_height(&editor, purpose), 9.0);
    }
    assert_eq!(callback.calls.load(Ordering::Relaxed), 2);
    assert_eq!(editor.scene, authored);
    assert_eq!(editor.steps_since(mark), 2);

    editor.dispatch(Command::Undo).unwrap();
    assert_eq!(shown_height(&editor, Purpose::Pick), 3.0);
    editor.dispatch(Command::Redo).unwrap();
    assert_eq!(shown_height(&editor, Purpose::Pick), 9.0);
    editor.eval.set_driver_host(document, None);
    assert_eq!(shown_height(&editor, Purpose::Pick), 0.0);

    let reopened = Editor {
        scene: persistence::decode(&persistence::encode(&editor.scene).unwrap()).unwrap(),
        ..Default::default()
    };
    assert_eq!(shown_height(&reopened, Purpose::Final), 0.0);
    let broken = Arc::new(RuntimeCallback {
        catalog,
        generation: KitGeneration(2),
        invalid: true,
        calls: Default::default(),
    });
    reopened.eval.set_driver_host(document, Some(broken));
    assert_eq!(shown_height(&reopened, Purpose::Final), 0.0);
    assert!(!reopened.eval.driver_diagnostics().1.is_empty());
    reopened.eval.set_driver_host(document, Some(callback));
    assert_eq!(shown_height(&reopened, Purpose::Final), 9.0);
}
