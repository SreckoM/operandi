//! Min and Max on the primitive steps (mesh-op gap lane 4, 2026-12-16,
//! measured rule PRIM-OP-Q09): a side whose Min (Max) differs from its
//! default sits there; a side at its default follows Position and Size.
//! Nothing is written back between them.
use operandi_core::mesh_stack::OpKind;
use operandi_core::mesh_stack_editor::OpRef;
use operandi_core::{Command, Editor, Mesh};
use serde_json::{Value, json};

/// (step, whether Size is the full size rather than a radius).
const STEPS: [(&str, bool); 6] = [
    ("prim.cube.item", true),
    ("prim.sphere.item", false),
    ("prim.cylinder.item", false),
    ("prim.cone.item", false),
    ("prim.capsule.item", false),
    ("prim.ellipsoid.item", false),
];

struct Step {
    e: Editor,
    item: u64,
}
impl Step {
    fn new(id: &str) -> Self {
        let mut e = Editor::default();
        e.scene.new_mesh().unwrap();
        let item = e.scene.items[0].id;
        e.scene.select_item(Some(item));
        e.dispatch(Command::MeshOpCreate(id.into())).unwrap();
        Self { e, item }
    }
    fn op(&self) -> OpRef {
        let stack = self
            .e
            .scene
            .item(self.item)
            .unwrap()
            .mesh_stack
            .as_ref()
            .unwrap();
        OpRef {
            item: self.item,
            op: stack.ops[0].id,
        }
    }
    fn set(&mut self, v: Value) {
        let Value::Object(values) = v else {
            panic!("an object")
        };
        let op = self.op();
        self.e.dispatch(Command::MeshOpSet { op, values }).unwrap();
    }
    fn values(&self) -> Value {
        let stack = self
            .e
            .scene
            .item(self.item)
            .unwrap()
            .mesh_stack
            .as_ref()
            .unwrap();
        stack.ops[0].kind.values()
    }
    fn mesh(&self) -> Mesh {
        (*self
            .e
            .mesh_stack
            .current(&self.e.scene, self.e.scene.item(self.item).unwrap())
            .unwrap()
            .mesh)
            .clone()
    }
}

fn n(v: &Value, k: &str) -> f64 {
    v[k].as_f64().unwrap_or_else(|| panic!("no {k}"))
}
fn half(v: &Value, a: &str, full: bool) -> f64 {
    let s = n(v, &format!("size{a}"));
    if full { s / 2. } else { s }
}
/// The mesh's lowest and highest X.
fn x_span(m: &Mesh) -> (f64, f64) {
    let xs = m.vertices.iter().map(|p| p.x);
    (
        xs.clone().fold(f64::INFINITY, f64::min),
        xs.fold(f64::NEG_INFINITY, f64::max),
    )
}
fn spans(s: &Step, lo: f64, hi: f64, what: &str) {
    let (l, h) = x_span(&s.mesh());
    assert!(
        (l - lo).abs() < 1e-6 && (h - hi).abs() < 1e-6,
        "{what}: X {l}..{h}, want {lo}..{hi}"
    );
}

#[test]
fn new_steps_start_at_their_default_corners() {
    for (id, full) in STEPS {
        let v = Step::new(id).values();
        for a in ["X", "Y", "Z"] {
            let (c, h) = (n(&v, &format!("cen{a}")), half(&v, a, full));
            assert_eq!(n(&v, &format!("min{a}")), c - h, "{id} min{a}");
            assert_eq!(n(&v, &format!("max{a}")), c + h, "{id} max{a}");
        }
    }
}

#[test]
fn a_set_side_places_only_that_side() {
    for (id, full) in STEPS {
        let mut s = Step::new(id);
        let h = half(&s.values(), "X", full);
        s.set(json!({"minX": -1.0}));
        spans(&s, -1., h, id);
        // The other side still follows Position.
        s.set(json!({"cenX": 1.0}));
        spans(&s, -1., 1. + h, id);
        // Both sides set: Position no longer matters.
        s.set(json!({"maxX": -0.6}));
        spans(&s, -1., -0.6, id);
    }
}

#[test]
fn a_side_at_its_default_follows_position_and_size() {
    for (id, full) in STEPS {
        let mut s = Step::new(id);
        let v = s.values();
        let (h, min_x) = (half(&v, "X", full), n(&v, "minX"));
        // Typing the default Min in again changes nothing.
        s.set(json!({"cenX": 1.0, "minX": min_x}));
        spans(&s, 1. - h, 1. + h, id);
    }
}

#[test]
fn size_moves_the_unset_side() {
    // Measured: Min X -0.2 with Size X 0.25 spans -0.2..0.25 on a
    // sphere and -0.2..0.125 on a cube (whose Size is its full size).
    for (id, full) in STEPS {
        let mut s = Step::new(id);
        s.set(json!({"minX": -0.2, "sizeX": 0.25}));
        spans(&s, -0.2, if full { 0.125 } else { 0.25 }, id);
    }
}

#[test]
fn nothing_writes_back() {
    for (id, _) in STEPS {
        let mut s = Step::new(id);
        let before = s.values();
        s.set(json!({"minX": -1.0, "maxY": 3.0}));
        s.set(json!({"cenZ": 2.0, "sizeX": 0.75}));
        let v = s.values();
        for (k, want) in [
            ("minX", -1.0),
            ("maxY", 3.0),
            ("cenZ", 2.0),
            ("sizeX", 0.75),
        ] {
            assert_eq!(n(&v, k), want, "{id} {k}");
        }
        for k in [
            "cenX", "cenY", "sizeY", "sizeZ", "minY", "minZ", "maxX", "maxZ",
        ] {
            assert_eq!(n(&v, k), n(&before, k), "{id} {k}");
        }
        s.e.dispatch(Command::Undo).unwrap();
        s.e.dispatch(Command::Undo).unwrap();
        assert_eq!(s.values(), before, "{id} undo");
    }
}

#[test]
fn older_steps_read_their_default_corners() {
    for (id, full) in STEPS {
        let fresh = Step::new(id).values();
        let mut v = fresh.clone();
        let map = v.as_object_mut().unwrap();
        for k in ["minX", "minY", "minZ", "maxX", "maxY", "maxZ"] {
            map.remove(k);
        }
        map.insert("cenX".into(), 1.5.into());
        let old = OpKind::from_raw(id, 2, v).values();
        for k in ["minX", "minY", "minZ", "maxX", "maxY", "maxZ"] {
            assert_eq!(n(&old, k), n(&fresh, k), "{id} {k}");
        }
        // So an old step still builds from Position and Size alone.
        let h = half(&old, "X", full);
        let mut s = Step::new(id);
        s.set(json!({"cenX": 1.5}));
        spans(&s, 1.5 - h, 1.5 + h, id);
    }
}
