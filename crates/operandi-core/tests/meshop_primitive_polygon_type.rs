//! Polygon Type on the Sphere, Cylinder, Capsule and Torus steps, and the
//! Cylinder step's Edge Weight (mesh-op gap lane 4, 2026-12-16).
use operandi_core::mesh_stack_editor::OpRef;
use operandi_core::{Command, Editor, Mesh, PolygonRepresentation};
use serde_json::{Value, json};

fn top(e: &Editor, item: u64) -> OpRef {
    let stack = e.scene.item(item).unwrap().mesh_stack.as_ref().unwrap();
    OpRef {
        item,
        op: stack.ops.last().unwrap().id,
    }
}

/// An empty mesh with one `id` step set to `values`; the step's result,
/// or the error setting the values gave.
fn step(id: &str, values: Value) -> Result<Mesh, String> {
    let mut e = Editor::default();
    e.scene.new_mesh().unwrap();
    let item = e.scene.items[0].id;
    e.scene.select_item(Some(item));
    e.dispatch(Command::MeshOpCreate(id.into())).unwrap();
    let Value::Object(v) = values else {
        panic!("values must be an object")
    };
    e.dispatch(Command::MeshOpSet {
        op: top(&e, item),
        values: v,
    })?;
    Ok((*e
        .mesh_stack
        .current(&e.scene, e.scene.item(item).unwrap())
        .unwrap()
        .mesh)
        .clone())
}

/// Refused when set, or the step fails and passes its (empty) input on.
fn refused(r: Result<Mesh, String>) -> bool {
    r.map_or(true, |m| m.faces.is_empty())
}

fn kinds(m: &Mesh) -> Vec<PolygonRepresentation> {
    (0..m.faces.len())
        .map(|f| {
            m.attributes
                .representations
                .get(f)
                .copied()
                .unwrap_or(PolygonRepresentation::Face)
        })
        .collect()
}

const STEPS: [&str; 4] = [
    "prim.sphere.item",
    "prim.cylinder.item",
    "prim.capsule.item",
    "prim.toroid.item",
];

#[test]
fn polygon_type_makes_every_polygon_that_kind() {
    for id in STEPS {
        let open = step(
            "prim.cylinder.item",
            json!({"polType": 2, "edgeWeight": 0.5, "capTop": 0, "capBottom": 0}),
        )
        .unwrap();
        assert!(open.attributes.creases.is_empty(), "no caps, no rims");
        let face = step(id, json!({"polType": 0})).unwrap();
        assert!(
            kinds(&face)
                .iter()
                .all(|k| *k == PolygonRepresentation::Face),
            "{id}"
        );
        for (index, kind) in [
            (1, PolygonRepresentation::Subdivs),
            (2, PolygonRepresentation::CatmullClark),
        ] {
            let m = step(id, json!({"polType": index})).unwrap();
            assert_eq!(m.faces.len(), face.faces.len(), "{id}");
            assert_eq!(m.vertices, face.vertices, "{id}: same points");
            assert!(kinds(&m).iter().all(|k| *k == kind), "{id} {index}");
        }
        assert!(refused(step(id, json!({"polType": 3}))), "{id}");
    }
}

#[test]
fn cylinder_edge_weight_creases_both_rims() {
    let sides = 8;
    // Measured 2026-12-16: Single, Quads and Radial caps weight both
    // outer rims and nothing else; the middle ring doesn't.
    for (cap, label) in [(1, "single"), (2, "quads"), (3, "radial")] {
        let m = step(
            "prim.cylinder.item",
            json!({"polType": 2, "edgeWeight": 0.5, "sides": sides, "segments": 3,
                   "capTop": cap, "capBottom": cap}),
        )
        .unwrap();
        let creases = &m.attributes.creases;
        assert_eq!(creases.len(), 2 * sides, "{label}");
        assert!(creases.iter().all(|c| c.weight == 0.5), "{label}");
        // Each crease is a rim edge: both points at the same end.
        for c in creases {
            let (a, b) = (m.vertices[c.a as usize], m.vertices[c.b as usize]);
            assert!((a.y - b.y).abs() < 1e-12 && (a.y.abs() - 0.75).abs() < 1e-9);
        }
    }
    let face = step(
        "prim.cylinder.item",
        json!({"edgeWeight": 0.5, "polType": 0}),
    )
    .unwrap();
    assert!(
        face.attributes.creases.is_empty(),
        "Face polygons have no weight"
    );
    // Over 100% is refused, or the step fails: never a weight past 100%.
    let over = step(
        "prim.cylinder.item",
        json!({"polType": 1, "edgeWeight": 1.5}),
    );
    assert!(over.map_or(true, |m| {
        m.attributes.creases.iter().all(|c| c.weight <= 1.)
    }));
}
