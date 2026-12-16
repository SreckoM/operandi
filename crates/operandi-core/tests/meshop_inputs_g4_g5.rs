//! Mesh op inputs from the meshops full pass (2026-12-16, GAPS G4/G5,
//! MFP-11/12): Thicken and Primitive Slice take falloffs; Symmetrize and
//! Hard Edge Convert take a Selection; the curve ops, Transform UV Map and
//! Set Vertex Normals don't.
use crate::mesh_stack_tools::{add, add_falloff, cube, ok, only, quad, with_base};
use glam::DVec3;
use operandi_core::mesh_stack::OpStatus;
use operandi_core::mesh_stack_editor::SelOpEdit;
use operandi_core::meshop_selection::{SelKind, SelOp};
use operandi_core::meshop_tool_chain::takes_falloff;
use operandi_core::meshop_types::op_def;
use operandi_core::vertex_normals::hard_edges;
use operandi_core::{Command, Editor, LinearFalloff, Mesh};
use serde_json::json;

fn statuses(e: &Editor, item: u64) -> Vec<OpStatus> {
    e.mesh_stack
        .current(&e.scene, e.scene.item(item).unwrap())
        .unwrap()
        .statuses
}

fn note_says(status: &OpStatus, words: &str) -> bool {
    matches!(status, OpStatus::Noted(n) if n.iter().any(|n| n.text.contains(words)))
}

/// A falloff full at +Z and none at -Z, across the cube.
fn up_falloff() -> operandi_core::Falloff {
    LinearFalloff {
        start: DVec3::new(0., 0., 0.5),
        end: DVec3::new(0., 0., -0.5),
        ..Default::default()
    }
    .into()
}

#[test]
fn g4_thicken_and_primitive_slice_have_a_falloffs_slot() {
    assert!(takes_falloff("poly.thicken.item"));
    assert!(takes_falloff("prim.slice.item"));
}

#[test]
fn g4_a_falloff_weighs_thickens_shift() {
    let (mut e, id) = with_base(cube());
    let op = add(&mut e, id, "poly.thicken.item", json!({ "shift": 0.2 }));
    let plain: Mesh = ok(&e, id);
    add_falloff(&mut e, op, up_falloff());
    let weighed = ok(&e, id);
    // Where the weight is 0 the shift is 0, so those points don't move
    // (and the walls there close up).
    assert_ne!(
        weighed.vertices, plain.vertices,
        "the falloff changes the shift"
    );
    let top = |m: &Mesh| m.vertices.iter().map(|p| p.z).fold(f64::MIN, f64::max);
    assert!(top(&weighed) > 0.5 + 1e-6, "full weight at +Z: shifted up");
}

#[test]
fn g4_primitive_slice_says_its_falloff_doesnt_shape_it_yet() {
    let (mut e, id) = with_base(quad());
    let op = add(
        &mut e,
        id,
        "prim.slice.item",
        json!({ "vecY": 1., "vecZ": 0., "sizeX": 0.25, "sizeY": 0.25 }),
    );
    add_falloff(&mut e, op, up_falloff());
    let s = statuses(&e, id);
    assert!(note_says(&s[0], "Not shaped by falloffs yet"), "{s:?}");
}

#[test]
fn g5_selection_inputs_match_the_reference() {
    for id in ["symmetrize.meshop.item", "hardedgeconvert.meshop.item"] {
        assert!(op_def(id).unwrap().takes_selection(), "{id} takes one");
    }
    for id in [
        "curve.sweep",
        "curvefill",
        "cRebuild.mOp",
        "pmodel.transformMap",
        "setvmap.vnorm.item",
    ] {
        assert!(!op_def(id).unwrap().takes_selection(), "{id} takes none");
    }
    // MFP-Q7 (provisional): kept, it has no other start points.
    assert!(op_def("pmodel.geodesic.mOp").unwrap().takes_selection());
}

#[test]
fn g5_symmetrize_works_on_its_selected_polygons() {
    // A cube on the +X side: whole, every polygon gets a copy (12); with
    // one polygon chosen, only that one does (DX-43c/d).
    let shifted = || {
        let mut m = cube();
        for p in &mut m.vertices {
            p.x += 1.0;
        }
        m
    };
    let (mut e, id) = with_base(shifted());
    add(&mut e, id, "symmetrize.meshop.item", json!({}));
    assert_eq!(ok(&e, id).faces.len(), 12);
    let (mut e, id) = with_base(shifted());
    let op = add(&mut e, id, "symmetrize.meshop.item", json!({}));
    only(&mut e, op, "0");
    assert_eq!(ok(&e, id).faces.len(), 7);
}

#[test]
fn g5_hard_edge_convert_hardens_only_its_chosen_edges() {
    let (mut e, id) = with_base(cube());
    let op = add(&mut e, id, "hardedgeconvert.meshop.item", json!({}));
    assert_eq!(hard_edges(&ok(&e, id)).len(), 12);
    only(&mut e, op, "0");
    assert_eq!(hard_edges(&ok(&e, id)).len(), 1);
}

#[test]
fn g5_an_op_without_a_selection_input_refuses_one() {
    let (mut e, id) = with_base(quad());
    let op = add(&mut e, id, "cRebuild.mOp", json!({}));
    let r = e.dispatch(Command::MeshOpSelOp {
        op,
        edit: SelOpEdit::Add(SelOp::new(SelKind::Index {
            index: "0".into(),
            made_on: None,
        })),
    });
    assert!(r.is_err());
}

#[test]
fn g5_a_left_over_selection_link_is_unused_and_said() {
    // An older file can keep a Selection link on an op that lost its
    // input: it's kept, not used, and the row says so.
    let (mut e, id) = with_base(quad());
    let donor = add(&mut e, id, "hardedgeconvert.meshop.item", json!({}));
    only(&mut e, donor, "0");
    add(&mut e, id, "cRebuild.mOp", json!({}));
    let item = e.scene.item_mut(id).unwrap();
    let ops = &mut item.mesh_stack.as_mut().unwrap().ops;
    let link = ops[0].selection.clone();
    ops[1].selection = link;
    let s = statuses(&e, id);
    assert!(note_says(&s[1], "Selection isn't used"), "{s:?}");
}
