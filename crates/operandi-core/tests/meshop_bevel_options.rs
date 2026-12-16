//! Polygon Bevel steps take every option of the Bevel tool (mesh-op gap
//! lane 4, 2026-12-16): each one shapes the step's result exactly as the
//! tool's option shapes the tool's.
use operandi_core::mesh_stack_editor::OpRef;
use operandi_core::{
    BevelEdges, BevelFalloff, BevelOptions, BevelUvs, Command, Editor, Mesh, bevel_geometry_applied,
};
use serde_json::{Value, json};

fn top(e: &Editor, item: u64) -> OpRef {
    let stack = e.scene.item(item).unwrap().mesh_stack.as_ref().unwrap();
    OpRef {
        item,
        op: stack.ops.last().unwrap().id,
    }
}

/// A 2x1x1-segment cube op, then a Polygon Bevel step with `values`.
/// Returns the cube and the bevelled result.
fn stepped(values: Value) -> (Mesh, Mesh) {
    let mut e = Editor::default();
    e.scene.new_mesh().unwrap();
    let id = e.scene.items[0].id;
    e.scene.select_item(Some(id));
    e.dispatch(Command::MeshOpCreate("prim.cube.item".into()))
        .unwrap();
    let mut v = serde_json::Map::new();
    v.insert("segmentsX".into(), 2.into());
    e.dispatch(Command::MeshOpSet {
        op: top(&e, id),
        values: v,
    })
    .unwrap();
    let cube = current(&e, id);
    e.dispatch(Command::MeshOpCreate("poly.bevel.item".into()))
        .unwrap();
    let Value::Object(v) = values else {
        panic!("values must be an object")
    };
    e.dispatch(Command::MeshOpSet {
        op: top(&e, id),
        values: v,
    })
    .unwrap();
    (cube, current(&e, id))
}
fn current(e: &Editor, id: u64) -> Mesh {
    (*e.mesh_stack
        .current(&e.scene, e.scene.item(id).unwrap())
        .unwrap()
        .mesh)
        .clone()
}

/// The tool's bevel of every polygon of `cube`, one by one.
fn tool(cube: &Mesh, options: &BevelOptions) -> Mesh {
    let all: Vec<u32> = (0..cube.faces.len() as u32).collect();
    bevel_geometry_applied(cube, &all, 0.1, 0.05, false, options, None, None)
        .unwrap()
        .mesh
}

fn same_shape(a: &Mesh, b: &Mesh) {
    assert_eq!(a.faces.len(), b.faces.len());
    assert_eq!(a.vertices.len(), b.vertices.len());
    for (p, q) in a.vertices.iter().zip(&b.vertices) {
        assert!(p.distance(*q) < 1e-9, "{p} vs {q}");
    }
}

fn base() -> Value {
    json!({"shift": 0.1, "inset": 0.05, "group": false})
}
fn with(extra: Value) -> Value {
    let mut v = base();
    v.as_object_mut()
        .unwrap()
        .extend(extra.as_object().unwrap().clone());
    v
}

#[test]
fn defaults_match_the_tool() {
    let (cube, step) = stepped(base());
    same_shape(&step, &tool(&cube, &BevelOptions::default()));
}

#[test]
fn each_option_matches_the_tool() {
    let d = BevelOptions::default;
    let cases: Vec<(Value, BevelOptions)> = vec![
        (
            json!({"edges": 1}),
            BevelOptions {
                edges: BevelEdges::Outer,
                ..d()
            },
        ),
        (
            json!({"srand": 0.03, "irand": 0.01}),
            BevelOptions {
                shift_range: 0.03,
                inset_range: 0.01,
                ..d()
            },
        ),
        (
            json!({"thicken": true}),
            BevelOptions {
                thicken: true,
                ..d()
            },
        ),
        (
            json!({"square": true, "segments": 3}),
            BevelOptions {
                square: true,
                segments: 3,
                ..d()
            },
        ),
        (
            json!({"offsetEven": false}),
            BevelOptions {
                offset_even: false,
                ..d()
            },
        ),
        (
            json!({"maxAngle": 30f64.to_radians()}),
            BevelOptions {
                max_angle: 30.,
                ..d()
            },
        ),
        (
            json!({"uvs": 2}),
            BevelOptions {
                uvs: BevelUvs::V,
                ..d()
            },
        ),
        (
            json!({"falloffAveraged": 1}),
            BevelOptions {
                falloff: BevelFalloff::Polygon,
                ..d()
            },
        ),
    ];
    for (values, options) in cases {
        let (cube, step) = stepped(with(values.clone()));
        let want = tool(&cube, &options);
        assert_eq!(step.faces.len(), want.faces.len(), "{values}");
        for (p, q) in step.vertices.iter().zip(&want.vertices) {
            assert!(p.distance(*q) < 1e-9, "{values}: {p} vs {q}");
        }
    }
}

#[test]
fn use_material_tags_the_sides() {
    let (cube, step) = stepped(with(json!({"useMat": true, "matName": "Rim"})));
    let options = BevelOptions {
        use_material: true,
        material: "Rim".into(),
        ..BevelOptions::default()
    };
    let want = tool(&cube, &options);
    let materials = |m: &Mesh| {
        m.faces
            .iter()
            .map(|f| f.material.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(materials(&step), materials(&want));
    assert!(materials(&step).iter().any(|m| m == "Rim"));
}

#[test]
fn out_of_range_choices_are_refused() {
    for bad in [
        json!({"edges": 2}),
        json!({"uvs": 3}),
        json!({"falloffAveraged": 3}),
        json!({"profRotate": 5000}),
    ] {
        let mut e = Editor::default();
        e.scene.new_mesh().unwrap();
        let id = e.scene.items[0].id;
        e.scene.select_item(Some(id));
        e.dispatch(Command::MeshOpCreate("poly.bevel.item".into()))
            .unwrap();
        let Value::Object(v) = bad.clone() else {
            unreachable!()
        };
        assert!(
            e.dispatch(Command::MeshOpSet {
                op: top(&e, id),
                values: v,
            })
            .is_err(),
            "{bad} was taken"
        );
    }
}
