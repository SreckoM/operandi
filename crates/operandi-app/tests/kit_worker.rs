use operandi_core::kits::kit_folder;
#[cfg(any(feature = "python", unix))]
use operandi_core::kits::kit_get::sha256_hex;
#[cfg(any(feature = "python", unix))]
use operandi_core::kits::kit_manifest::this_platform;
#[cfg(any(feature = "python", unix))]
use operandi_core::kits::kit_worker_package::LOCK_FILE;
use operandi_core::kits::kit_worker_package::WorkerPackage;
use operandi_kit_worker::api::fixture::{Recording, Reply};
use operandi_kit_worker::api::identity::{Sequence, SnapshotBasis};
use operandi_kit_worker::{Event, WORKER_ARG, Worker};
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::time::{Duration, Instant};

const CONTRACT: &str = include_str!("../../../fixtures/kit-api/v1/contract.toml");
const RECORDING: &str = include_str!("../../../fixtures/kit-api/v1/exchanges.json");
const WAIT: Duration = Duration::from_secs(10);
// The full suite may launch a newly linked debug app cold while other test
// programs start. Production uses the already-running host executable.
const COLD_APP_START: Duration = Duration::from_secs(30);

struct Scratch(PathBuf);

impl Scratch {
    fn new(tag: &str) -> Self {
        let path =
            std::env::temp_dir().join(format!("operandi-worker-{tag}-{}", std::process::id()));
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn wait(worker: &mut Worker, basis: Option<SnapshotBasis>) -> Event {
    let timeout = if basis.is_none() {
        COLD_APP_START
    } else {
        WAIT
    };
    let end = Instant::now() + timeout;
    loop {
        if let Some(event) = worker.poll(basis).unwrap() {
            return event;
        }
        assert!(Instant::now() < end, "worker delivered no event");
        std::thread::sleep(Duration::from_millis(1));
    }
}

fn start(package: WorkerPackage) -> Worker {
    let stage = package.stage().unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_operandi-app"));
    command.arg(WORKER_ARG).arg(stage.directory());
    let mut worker = Worker::spawn(&mut command, COLD_APP_START).unwrap();
    worker.keep_alive(stage);
    assert!(matches!(wait(&mut worker, None), Event::Ready));
    worker
}

fn expect_echo(worker: &mut Worker, sequence: u64, bulk: Option<&[u8]>) {
    let recording: Recording = serde_json::from_str(RECORDING).unwrap();
    let mut request = recording.exchanges[0].request.clone();
    request.stamp.generation = worker.generation();
    request.stamp.sequence = Sequence(sequence);
    let input = bulk.map(|bytes| worker.pages().publish(bytes).unwrap());
    worker.submit_bulk(request.clone(), input, WAIT).unwrap();
    let reply = match wait(worker, Some(request.basis)) {
        Event::Reply(reply) if bulk.is_none() => reply,
        Event::BulkReply(reply, range) => {
            assert_eq!(worker.pages().read(range).unwrap().as_ref(), bulk.unwrap());
            worker.pages().release(range);
            reply
        }
        event => panic!("unexpected event {event:?}"),
    };
    assert_eq!(reply.stamp, request.stamp);
    assert_eq!(reply.body, Reply::Echo { value: request });
}

#[test]
fn kit_worker_app_executable_starts_an_installed_echo_without_a_window() {
    let root = Scratch::new("app-echo");
    fs::write(root.0.join("kit.toml"), CONTRACT).unwrap();
    let kits = root.0.join("installed");
    // Put the source and the destination beside one another.
    let source = root.0.join("source");
    fs::create_dir(&source).unwrap();
    fs::rename(root.0.join("kit.toml"), source.join("kit.toml")).unwrap();
    kit_folder::install(&source, &kits, false).unwrap();
    let mut worker = start(WorkerPackage::read(&kits.join("loom")).unwrap());
    expect_echo(&mut worker, 1, Some(b"fixture bytes"));
}

#[cfg(any(feature = "python", unix))]
fn lock_entry(path: &str, bytes: &[u8], version: &str) -> String {
    format!(
        "\n[[file]]\npath = {path:?}\nsha256 = {:?}\nversion = {version:?}\nlicence = \"GPL-3.0-or-later\"\n",
        sha256_hex(bytes)
    )
}

#[cfg(feature = "python")]
fn python_package(root: &std::path::Path, version: u32) -> WorkerPackage {
    let entry = format!(
        r#"import json
from pathlib import Path
import worker_number
import operandi_kit

assert worker_number.VERSION == {version}
assert operandi_kit.has_dependency('worker-number')
assert operandi_kit.capability('fixture.echo', 1) is not None
assert operandi_kit.capability('scene.raycast', 1) is None
assert 'site' not in __import__('sys').modules
with Path(__file__).with_name('fixture.json').open(encoding='utf-8') as file:
    replies = {{x['request']['target']['kind']: x['reply']['body'] for x in json.load(file)['exchanges']}}

def callback(request):
    kind = request['target']['kind']
    if kind == 'echo':
        return {{'kind': 'echo', 'value': request}}
    return replies[kind]

def callback_bulk(request, data):
    return callback(request), data
"#
    );
    let (wheel, bytes): (&str, &[u8]) = match version {
        1 => (
            "worker_number-1.0-py3-none-any.whl",
            include_bytes!("../../../fixtures/kit-worker/worker_number-1.0-py3-none-any.whl"),
        ),
        2 => (
            "worker_number-2.0-py3-none-any.whl",
            include_bytes!("../../../fixtures/kit-worker/worker_number-2.0-py3-none-any.whl"),
        ),
        _ => unreachable!("wheel version fixture"),
    };
    let version_num = operandi_python::version().expect("this build links Python");
    let minor = version_num.split('.').nth(1).unwrap();
    let mut lock = format!(
        "target = {:?}\npython_tag = \"cpython-3{minor}\"\n",
        this_platform()
    );
    lock.push_str(&lock_entry("entry.py", entry.as_bytes(), "1"));
    lock.push_str(&lock_entry(wheel, bytes, &format!("{version}.0")));
    lock.push_str(&lock_entry("fixture.json", RECORDING.as_bytes(), "1"));
    fs::create_dir_all(root).unwrap();
    fs::write(
        root.join("kit.toml"),
        format!("{CONTRACT}\n[runtime]\npython = \"entry.py\"\n"),
    )
    .unwrap();
    fs::write(root.join(LOCK_FILE), lock).unwrap();
    fs::write(root.join("entry.py"), entry).unwrap();
    fs::write(root.join("fixture.json"), RECORDING).unwrap();
    fs::write(root.join(wheel), bytes).unwrap();
    WorkerPackage::read(root).unwrap()
}

#[cfg(feature = "python")]
#[test]
fn kit_worker_python_children_keep_private_imports_and_run_the_same_fixture() {
    let root = Scratch::new("app-python");
    let mut first = start(python_package(&root.0.join("first"), 1));
    let mut second = start(python_package(&root.0.join("second"), 2));
    expect_echo(&mut first, 1, None);
    let recording: Recording = serde_json::from_str(RECORDING).unwrap();
    for exchange in recording.exchanges.into_iter().skip(1) {
        let mut request = exchange.request;
        request.stamp.generation = first.generation();
        first.submit(request.clone(), WAIT).unwrap();
        let Event::Reply(reply) = wait(&mut first, Some(request.basis)) else {
            panic!("expected a typed reply");
        };
        assert_eq!(reply.stamp, request.stamp);
        assert_eq!(reply.body, exchange.reply.body);
    }
    expect_echo(&mut second, 1, Some(b"copied Python bytes"));
    first.stop();
    expect_echo(&mut second, 2, None);
}

#[cfg(unix)]
#[test]
fn kit_worker_native_child_loads_lane_a_frozen_binary() {
    let root = Scratch::new("native");
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/kit-api/v1");
    let library = format!("fixture{}", std::env::consts::DLL_SUFFIX);
    assert!(
        Command::new("cc")
            .args(["-shared", "-fPIC"])
            .arg(fixtures.join("old_kit.c"))
            .arg("-o")
            .arg(root.0.join(&library))
            .status()
            .unwrap()
            .success()
    );
    let bytes = fs::read(root.0.join(&library)).unwrap();
    let target = this_platform();
    fs::write(
        root.0.join("kit.toml"),
        format!("{CONTRACT}\n[runtime.native]\n{target} = {library:?}\n"),
    )
    .unwrap();
    fs::write(
        root.0.join(LOCK_FILE),
        format!(
            "target = {target:?}\n{}",
            lock_entry(&library, &bytes, "4.0")
        ),
    )
    .unwrap();
    expect_echo(&mut start(WorkerPackage::read(&root.0).unwrap()), 1, None);
}

#[cfg(feature = "python")]
mod live_sample {
    use super::*;
    use operandi_core::editor::kit_edit::{Unit, describe};
    use operandi_core::editor::kit_events::EventKind;
    use operandi_core::editor::kit_request::{EditGrant, EditRequest};
    use operandi_core::{Command as EditCommand, Editor, persistence};
    use operandi_kit_api::fixture::{Request, Response, Target};
    use operandi_kit_api::identity::{
        Element, ElementBasis, ElementKind, ItemId, RequestStamp, SurfaceId, ToolSession,
        TopologyGeneration, ViewInstance, WidgetId,
    };
    use operandi_kit_api::interaction::{Button, Input, Modifiers, Pick};
    use operandi_kit_api::value::{ChannelAddress, Value};

    const ENTRY: &str = include_str!("../../../examples/kits/loom/worker/entry.py");
    const MANIFEST: &str = include_str!("../../../examples/kits/loom/worker/kit.toml");

    fn install(root: &std::path::Path) -> WorkerPackage {
        let source = root.join("source");
        fs::create_dir(&source).unwrap();
        fs::write(source.join("kit.toml"), MANIFEST).unwrap();
        fs::write(source.join("entry.py"), ENTRY).unwrap();
        let python = operandi_python::version().unwrap();
        let minor = python.split('.').nth(1).unwrap();
        let lock = format!(
            "target = {:?}\npython_tag = \"cpython-3{minor}\"\n{}",
            this_platform(),
            lock_entry("entry.py", ENTRY.as_bytes(), "0.1.0"),
        );
        fs::write(source.join(LOCK_FILE), lock).unwrap();
        let kits = root.join("installed");
        kit_folder::install(&source, &kits, false).unwrap();
        WorkerPackage::read(&kits.join("loom_worker")).unwrap()
    }

    fn exchange(
        worker: &mut Worker,
        basis: SnapshotBasis,
        sequence: u64,
        target: Target,
        input: Input,
    ) -> (Request, Response) {
        let request = Request {
            stamp: RequestStamp {
                generation: worker.generation(),
                document: basis.document,
                sequence: Sequence(sequence),
            },
            basis,
            target,
            modifiers: Modifiers::default(),
            input,
        };
        worker.submit(request.clone(), WAIT).unwrap();
        let Event::Reply(response) = wait(worker, Some(basis)) else {
            panic!("worker must return a regular callback reply");
        };
        (request, *response)
    }

    fn apply(editor: &mut Editor, request: &Request, response: Response, grant: &EditGrant) {
        let edit = EditRequest::from_callback(editor, request).unwrap();
        let plan = edit.resolve(response, grant).unwrap().unwrap();
        edit.commit(editor, grant, plan).unwrap();
    }

    fn height(editor: &Editor, id: ItemId) -> f64 {
        let channel = describe(
            &editor.scene,
            ChannelAddress {
                item: id,
                key: "pos.Y".into(),
            },
        )
        .unwrap();
        assert_eq!(channel.unit, Unit::Metres);
        let Value::Number(value) = channel.value else {
            panic!("expected numeric height")
        };
        value
    }

    #[test]
    fn kit_worker_live_sample_edits_notifies_undoes_and_reopens() {
        let root = Scratch::new("live-sample");
        let package = install(&root.0);
        assert!(package.interaction.events);
        let mut worker = start(package);
        let grant = EditGrant {
            generation: worker.generation(),
            packages: Default::default(),
            package_fields: Default::default(),
            builtin_channels: true,
        };
        let mut editor = Editor::default();
        let sub = editor
            .subscribe_kit_events(worker.generation(), &[EventKind::SceneLoaded])
            .unwrap();
        editor.kit_scene_loaded();
        let event = editor
            .take_kit_events(worker.generation(), sub)
            .unwrap()
            .batch;
        let (_, reply) = exchange(
            &mut worker,
            editor.kit_callback_basis(),
            1,
            Target::Observe,
            Input::Events { batch: event },
        );
        assert_eq!(reply.body, Reply::Observed);
        editor.dispatch(EditCommand::NewMesh).unwrap();
        let item = editor.scene.active().unwrap();
        let id = ItemId(item.id);
        let element = Element {
            basis: ElementBasis {
                item: id,
                surface: SurfaceId(1),
                topology: TopologyGeneration(item.mesh.stamp()),
            },
            kind: ElementKind::Polygon,
            index: 0,
        };
        let tool = Target::Tool {
            session: ToolSession(1),
            view: ViewInstance(1),
            handle: None,
        };
        let press = Input::PickedPress {
            point: [0.0, 120.0],
            button: Button::Primary,
            pick: Pick::Hit {
                position: [0.0; 3],
                normal: [0.0, 1.0, 0.0],
                distance: 2.0,
                item: id,
                element: Some(element),
                source: Some(element),
            },
        };
        let (_, reply) = exchange(
            &mut worker,
            editor.kit_callback_basis(),
            2,
            tool.clone(),
            press,
        );
        assert!(matches!(reply.body, Reply::Tool { ref draw, edit: None, .. } if !draw.is_empty()));
        let release = |y| Input::Release {
            point: [0.0, y],
            button: Button::Primary,
        };
        let (request, response) = exchange(
            &mut worker,
            editor.kit_callback_basis(),
            3,
            tool,
            release(60.0),
        );
        apply(&mut editor, &request, response, &grant);
        assert_eq!(height(&editor, id), 0.5);

        let widget = Target::Widget {
            view: ViewInstance(2),
            widget: WidgetId(1),
        };
        let (request, response) = exchange(
            &mut worker,
            editor.kit_callback_basis(),
            4,
            widget,
            release(0.0),
        );
        apply(&mut editor, &request, response, &grant);
        assert_eq!(height(&editor, id), 1.0);
        assert!(EditRequest::from_callback(&mut editor, &request).is_err());
        editor.dispatch(EditCommand::Undo).unwrap();
        assert_eq!(height(&editor, id), 0.5);
        editor.dispatch(EditCommand::Redo).unwrap();
        assert_eq!(height(&editor, id), 1.0);

        let scene_file = root.0.join("live.opscene");
        persistence::save(&scene_file, &editor.scene).unwrap();
        drop(worker);
        let reopened = Editor {
            scene: persistence::load(&scene_file).unwrap(),
            ..Default::default()
        };
        assert_eq!(height(&reopened, id), 1.0);
    }
}

#[cfg(feature = "python")]
#[test]
fn kit_worker_runs_the_named_python_mesh_positions_callback() {
    let root = Scratch::new("mesh-positions");
    let path = &root.0;
    let manifest = lift_manifest();
    let entry = include_bytes!("../../../fixtures/kit-api/lift/lift.py");
    fs::write(path.join("lift.py"), entry).unwrap();
    fs::write(
        path.join("kit.toml"),
        format!("{manifest}\n[runtime]\npython = \"lift.py\"\n"),
    )
    .unwrap();
    let version = operandi_python::version().unwrap();
    let minor = version.split('.').nth(1).unwrap();
    fs::write(
        path.join(LOCK_FILE),
        format!(
            "target = {:?}\npython_tag = \"cpython-3{minor}\"\n{}",
            this_platform(),
            lock_entry("lift.py", entry, "0.2.0"),
        ),
    )
    .unwrap();
    expect_lift(start(WorkerPackage::read(path).unwrap()));
}

#[cfg(unix)]
#[test]
fn kit_worker_runs_the_named_native_mesh_positions_callback() {
    let root = Scratch::new("native-mesh-positions");
    let path = &root.0;
    let manifest = lift_manifest();
    let crate_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let library = format!("lift{}", std::env::consts::DLL_SUFFIX);
    let compiled = Command::new("cc")
        .args(["-std=c11", "-shared", "-fPIC"])
        .arg("-I")
        .arg(crate_path.join("../operandi-kit-api/include"))
        .arg(crate_path.join("../../fixtures/kit-api/lift/lift_worker.c"))
        .arg("-o")
        .arg(path.join(&library))
        .status()
        .unwrap();
    assert!(compiled.success());
    let target = this_platform();
    let bytes = fs::read(path.join(&library)).unwrap();
    fs::write(
        path.join("kit.toml"),
        format!("{manifest}\n[runtime.native]\n{target} = {library:?}\n"),
    )
    .unwrap();
    fs::write(
        path.join(LOCK_FILE),
        format!(
            "target = {target:?}\n{}",
            lock_entry(&library, &bytes, "0.2.0")
        ),
    )
    .unwrap();
    expect_lift(start(WorkerPackage::read(path).unwrap()));
}

#[cfg(any(feature = "python", unix))]
fn lift_manifest() -> String {
    include_str!("../../../fixtures/kit-api/lift/kit.toml")
        .replace(
            "api_version = 4",
            "api_version = 4\nrequired_capabilities = [\"mesh.positions@1\"]",
        )
        .replace("callback = \"lift\"", "callback = \"lift_worker\"")
}

#[cfg(any(feature = "python", unix))]
fn expect_lift(mut worker: Worker) {
    use operandi_kit_api::fixture::{EvaluationKind, Target};
    use operandi_kit_api::interaction::Input;
    use serde_json::json;

    expect_echo(&mut worker, 1, None);
    let mut request = serde_json::from_str::<Recording>(RECORDING)
        .unwrap()
        .exchanges
        .remove(0)
        .request;
    request.stamp.generation = worker.generation();
    request.stamp.sequence = Sequence(2);
    request.target = Target::Evaluate {
        callback: "lift_worker".into(),
        kind: EvaluationKind::MeshPositions,
    };
    request.input = Input::Evaluate {
        arguments: json!({ "mesh": { "points": 1 }, "values": { "height": 2.0 } }),
    };
    let packet: Vec<u8> = [1.0f64, 2.0, 3.0, 0.25]
        .into_iter()
        .flat_map(f64::to_le_bytes)
        .collect();
    let page = worker.pages().publish(&packet).unwrap();
    worker
        .submit_bulk(request.clone(), Some(page), WAIT)
        .unwrap();
    worker.pages().release(page);
    let Event::BulkReply(reply, page) = wait(&mut worker, Some(request.basis)) else {
        panic!("expected a Mesh Stack position packet");
    };
    assert_eq!(reply.stamp, request.stamp);
    assert_eq!(
        reply.body,
        Reply::Evaluated {
            basis: request.basis,
            values: Vec::new()
        }
    );
    let output: Vec<u8> = [1.0f64, 2.5, 3.0]
        .into_iter()
        .flat_map(f64::to_le_bytes)
        .collect();
    assert_eq!(worker.pages().read(page).unwrap().as_ref(), output);
    worker.pages().release(page);
}

#[cfg(feature = "python")]
#[test]
fn kit_worker_runs_a_typed_channel_driver_as_one_batch() {
    use operandi_kit_api::fixture::{EvaluationKind, Target};
    use operandi_kit_api::interaction::Input;
    use operandi_kit_api::value::Value;
    use serde_json::json;

    let scratch = Scratch::new("channel-drivers");
    let root = &scratch.0;
    let manifest = include_str!("../../../fixtures/kit-api/channel-drivers/kit.toml");
    let source = include_bytes!("../../../fixtures/kit-api/channel-drivers/drivers.py");
    let python = operandi_python::version().unwrap();
    let minor = python.split('.').nth(1).unwrap();
    fs::write(root.join("drivers.py"), source).unwrap();
    fs::write(
        root.join(LOCK_FILE),
        format!(
            "target = {:?}\npython_tag = \"cpython-3{minor}\"\n{}",
            this_platform(),
            lock_entry("drivers.py", source, "0.1.0")
        ),
    )
    .unwrap();
    let path = root.join("kit.toml");
    fs::write(
        &path,
        manifest.replace("kind = \"number\"", "kind = \"bool\""),
    )
    .unwrap();
    assert!(
        WorkerPackage::read(root).is_err(),
        "reject a wrongly typed port default"
    );
    fs::write(&path, manifest).unwrap();
    let package = WorkerPackage::read(root).unwrap();
    assert_eq!(package.drivers()[0].outputs.len(), 2);
    assert!(package.drivers()[2].inputs[0].repeat);
    let mut worker = start(package);
    let mut request = serde_json::from_str::<Recording>(RECORDING)
        .unwrap()
        .exchanges
        .remove(0)
        .request;
    request.stamp.generation = worker.generation();
    request.stamp.sequence = Sequence(1);
    request.target = Target::Evaluate {
        callback: "split".into(),
        kind: EvaluationKind::ChannelDriver,
    };
    request.input = Input::Evaluate {
        arguments: json!({ "inputs": [{ "type": "number", "value": 3.0 }] }),
    };
    worker.submit(request.clone(), WAIT).unwrap();
    let Event::Reply(reply) = wait(&mut worker, Some(request.basis)) else {
        panic!("expected a typed channel reply");
    };
    assert_eq!(reply.stamp, request.stamp);
    assert_eq!(
        reply.body,
        Reply::Evaluated {
            basis: request.basis,
            values: vec![Value::Number(3.0), Value::Number(6.0)]
        }
    );
}
