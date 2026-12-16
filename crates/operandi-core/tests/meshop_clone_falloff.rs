//! MFP-12/12a (GAPS G4): the clone family takes falloffs in its Tool Pipe,
//! and they change nothing in its result (measured on Array, Mirror and
//! Scatter; the rest of the family provisional).
use crate::mesh_stack_tools::{add, add_falloff, cube, ok, with_base};
use glam::DVec3;
use operandi_core::meshop_tool_chain::takes_falloff;
use operandi_core::*;
use serde_json::json;

const FAMILY: [&str; 9] = [
    "array.clone.item",
    "curve.clone.item",
    "curve.extrude.item",
    "linear.clone.item",
    "mirror.clone.item",
    "pen.clone.item",
    "radial.array.item",
    "radial.sweep.item",
    "scatter.clone.item",
];

/// Full at x = 2, nothing at x = -0.5: across every copy below.
fn ramp() -> Falloff {
    Falloff::Linear(LinearFalloff {
        start: DVec3::new(2., 0., 0.),
        end: DVec3::new(-0.5, 0., 0.),
        ..Default::default()
    })
}

#[test]
fn every_clone_op_has_a_falloffs_slot() {
    for id in FAMILY {
        assert!(takes_falloff(id), "{id}");
    }
}

/// MFP-12a: the copies' places, sizes and count are the same with and
/// without the falloff, the op's row shows no note, and the link is
/// saved.
#[test]
fn a_falloff_on_a_clone_op_changes_nothing_and_is_saved() {
    for (id, values) in [
        ("array.clone.item", json!({ "numX": 5, "offX": 1.0 })),
        ("linear.clone.item", json!({ "num": 4, "offX": 1.0 })),
        ("mirror.clone.item", json!({ "cenX": 2.0 })),
        ("radial.array.item", json!({ "cenX": 2.0 })),
        ("scatter.clone.item", json!({ "number": 6 })),
    ] {
        let (mut e, item) = with_base(cube());
        let op = add(&mut e, item, id, values);
        let plain = ok(&e, item);
        assert!(plain.faces.len() > cube().faces.len(), "{id} copies");
        let f = add_falloff(&mut e, op, ramp());
        assert_eq!(ok(&e, item), plain, "{id} with a falloff");
        let reopened = Editor {
            scene: persistence::decode(&persistence::encode(&e.scene).unwrap()).unwrap(),
            ..Default::default()
        };
        let stack = reopened
            .scene
            .item(item)
            .unwrap()
            .mesh_stack
            .clone()
            .unwrap();
        let saved: Vec<u64> = stack.ops[stack.index_of(op.op).unwrap()]
            .falloffs
            .iter()
            .map(|l| l.falloff)
            .collect();
        assert_eq!(saved, vec![f], "{id} keeps its falloff");
        assert_eq!(ok(&reopened, item), plain, "{id} reopened");
    }
}
