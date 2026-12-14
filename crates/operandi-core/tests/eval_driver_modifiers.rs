//! Kit API 4 lane H, Schematic channel modifiers: a two-output driver
//! feeds a formula-style driver with a repeating input, whose output
//! shapes a Mesh Stack deformer through its falloff item. Wires are
//! undoable, a cycle is refused, an unrelated edit reuses the cached
//! batches, and a repeating port saves any number of copies.
use crate::mesh_stack_tools::{add, add_falloff, cube, with_base};
use glam::DVec3;
use operandi_core::camera_light::LightKind;
use operandi_core::eval_state::RuntimeHost;
use operandi_core::eval_state::driver_records::{Catalog, Declaration, NamedPort, resolve};
use operandi_core::eval_state::drivers::{KitGeneration, Request, Value, ValueKind};
use operandi_core::{Command, Editor, Falloff, RadialFalloff, command_exec, command_line};
use serde_json::{Value as Json, json};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

const SPLIT: &str = "test.split";
const FORMULA: &str = "test.formula";
/// The formula's saved setting, added to the sum of its inputs.
const BASE: f64 = 2.0;
/// Split's unbound Source input.
const SOURCE_DEFAULT: f64 = 2.0;

fn port(name: &str, default: Option<f64>, repeat: bool) -> NamedPort {
    NamedPort {
        name: name.into(),
        kind: ValueKind::Number,
        default: default.map(Value::Number),
        repeat,
    }
}

fn catalog() -> Catalog {
    Catalog::from([
        (
            (SPLIT.into(), 1),
            Declaration {
                label: "Split".into(),
                inputs: vec![port("Source", Some(SOURCE_DEFAULT), false)],
                outputs: vec![port("Straight", None, false), port("Double", None, false)],
            },
        ),
        (
            (FORMULA.into(), 1),
            Declaration {
                label: "Formula".into(),
                inputs: vec![port("Value", Some(0.0), true)],
                outputs: vec![port("Result", None, false)],
            },
        ),
    ])
}

/// Split returns its input and twice it; Formula returns the saved base
/// plus every input, however many the record carries.
struct Kit {
    catalog: Catalog,
    calls: AtomicUsize,
}

impl RuntimeHost for Kit {
    fn catalog(&self) -> &Catalog {
        &self.catalog
    }

    fn generation(&self, kind: &str, version: u32) -> Option<KitGeneration> {
        self.catalog
            .contains_key(&(kind.into(), version))
            .then_some(KitGeneration(1))
    }

    fn evaluate(&self, request: Request<'_>) -> Result<Vec<Value>, String> {
        self.calls.fetch_add(1, Ordering::Relaxed);
        let numbers: Vec<f64> = request
            .inputs
            .iter()
            .map(|value| match value {
                Value::Number(n) => *n,
                other => panic!("Unexpected input {other:?}"),
            })
            .collect();
        match request.batch.kind.as_str() {
            SPLIT => Ok(vec![
                Value::Number(numbers[0]),
                Value::Number(numbers[0] * 2.0),
            ]),
            FORMULA => {
                let base = request.batch.settings["base"].as_f64().unwrap();
                Ok(vec![Value::Number(base + numbers.iter().sum::<f64>())])
            }
            other => panic!("Unexpected driver {other}"),
        }
    }
}

fn run(editor: &mut Editor, line: &str) {
    assert_eq!(
        command_line::run_line(editor, line),
        Some(Ok(None)),
        "{line}"
    );
}

fn stack(
    editor: &mut Editor,
    item: u64,
    kind: &str,
    settings: Json,
    inputs: Json,
    outputs: &[&str],
) {
    let outputs: Vec<Json> = outputs
        .iter()
        .map(|channel| json!({"channel": channel, "mix": {"mode": "override"}}))
        .collect();
    let stack = json!([{ "kind": kind, "version": 1, "settings": settings,
        "inputs": inputs, "outputs": outputs }]);
    run(
        editor,
        &format!("operandi.kit.driverStack item:{item} stack:{{{stack}}}"),
    );
}

fn wire(editor: &mut Editor, source: u64, output: usize, target: u64, input: usize) -> bool {
    command_exec::run(
        editor,
        "operandi.kit.driverWire",
        json!({
            "source": source, "sourceSlot": 0, "output": output,
            "target": target, "targetSlot": 0, "input": input,
        })
        .as_object()
        .unwrap(),
    )
    .is_ok()
}

/// A cube with a Push shaped by a Radial falloff item, plus a light.
/// Returns the editor, the mesh, the falloff item and the light.
fn scene() -> (Editor, u64, u64, u64) {
    let (mut editor, mesh) = with_base(cube());
    let op = add(
        &mut editor,
        mesh,
        "xfrm.push.item",
        json!({ "dist": 0.1 * 3f64.sqrt() }),
    );
    let falloff = add_falloff(
        &mut editor,
        op,
        Falloff::Radial(RadialFalloff {
            center: DVec3::ZERO,
            size: DVec3::splat(BASE),
            ..Default::default()
        }),
    );
    editor
        .dispatch(Command::NewLight(LightKind::Point))
        .unwrap();
    let light = editor.scene.active().unwrap().id;
    (editor, mesh, falloff, light)
}

/// How far the Push moved the cube's first corner in the shown scene.
fn moved(editor: &Editor, mesh: u64) -> f64 {
    let scene = editor.stack_scene();
    let result = editor
        .mesh_stack
        .current(&scene, scene.item(mesh).unwrap())
        .unwrap();
    (result.mesh.vertices[0] - cube().vertices[0]).length()
}

/// The falloff's size as the drivers pose it.
fn driven_size(editor: &Editor, falloff: u64) -> f64 {
    match &editor
        .stack_scene()
        .item(falloff)
        .unwrap()
        .falloff
        .as_ref()
        .unwrap()
        .layers
        .first
    {
        Falloff::Radial(radial) => radial.size.x,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_two_output_modifier_feeds_a_formula_that_shapes_a_deformer() {
    let (mut editor, mesh, falloff, light) = scene();
    let undriven = moved(&editor, mesh);
    let kit = Arc::new(Kit {
        catalog: catalog(),
        calls: AtomicUsize::new(0),
    });
    let document = editor.kit_callback_basis().document;
    editor.eval.set_driver_host(document, Some(kit.clone()));
    stack(
        &mut editor,
        light,
        SPLIT,
        json!({}),
        json!([null]),
        &["pos.X", "pos.Y"],
    );
    // Three copies of the repeating Value input, all unbound (default 0).
    stack(
        &mut editor,
        falloff,
        FORMULA,
        json!({ "base": BASE }),
        json!([null, null, null]),
        &["sizeX"],
    );
    let resolved = resolve(&editor.scene, &catalog()).unwrap();
    let node = resolved
        .schematic
        .nodes()
        .values()
        .find(|node| node.label == "Formula")
        .unwrap();
    assert_eq!(node.inputs, ["Value 1", "Value 2", "Value 3"]);
    assert!(resolved.diagnostics.is_empty());
    assert_eq!(driven_size(&editor, falloff), BASE);
    assert_eq!(moved(&editor, mesh), undriven);

    // Straight -> Value 1 and Double -> Value 2: 2 + 2 + 4.
    let mark = editor.history.history_mark;
    assert!(wire(&mut editor, light, 0, falloff, 0));
    assert!(wire(&mut editor, light, 1, falloff, 1));
    assert_eq!(editor.steps_since(mark), 2);
    let wired = BASE + SOURCE_DEFAULT * 3.0;
    assert_eq!(driven_size(&editor, falloff), wired);
    let shaped = moved(&editor, mesh);
    assert!(
        shaped > undriven,
        "a wider falloff pushes the corner further"
    );

    // An unrelated edit reuses both cached batches.
    let calls = kit.calls.load(Ordering::Relaxed);
    editor
        .dispatch(Command::NewLight(LightKind::Point))
        .unwrap();
    assert_eq!(moved(&editor, mesh), shaped);
    assert_eq!(kit.calls.load(Ordering::Relaxed), calls);

    // Feeding the formula's result back into Split closes a loop.
    let steps = editor.steps_since(mark);
    assert!(!wire(&mut editor, falloff, 0, light, 0));
    assert_eq!(editor.steps_since(mark), steps);

    // Undo the last wire: Value 2 falls back to its default.
    editor.dispatch(Command::Undo).unwrap(); // the new light
    editor.dispatch(Command::Undo).unwrap();
    assert_eq!(driven_size(&editor, falloff), BASE + SOURCE_DEFAULT);
    let between = moved(&editor, mesh);
    assert!(undriven < between && between < shaped);
    editor.dispatch(Command::Redo).unwrap();
    assert_eq!(driven_size(&editor, falloff), wired);

    // With the kit gone the falloff keeps its authored size.
    editor.eval.set_driver_host(document, None);
    assert_eq!(moved(&editor, mesh), undriven);
}

#[test]
fn a_repeating_port_saves_any_count_and_a_fixed_port_count_must_match() {
    let (mut editor, _, falloff, light) = scene();
    stack(
        &mut editor,
        falloff,
        FORMULA,
        json!({ "base": BASE }),
        json!([]),
        &["sizeX"],
    );
    stack(
        &mut editor,
        light,
        SPLIT,
        json!({}),
        json!([null, null]),
        &["pos.X", "pos.Y"],
    );
    let resolved = resolve(&editor.scene, &catalog()).unwrap();
    let ids: Vec<_> = resolved.schematic.nodes().keys().copied().collect();
    let formula = ids.iter().find(|id| id.item == falloff).unwrap();
    let split = ids.iter().find(|id| id.item == light).unwrap();
    assert!(resolved.schematic.nodes()[formula].inputs.is_empty());
    assert!(!resolved.diagnostics.contains_key(formula));
    assert!(resolved.diagnostics[split].contains("Saved ports differ"));
}
