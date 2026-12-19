//! Falloffs on Mesh Stack operations (BEHAVIOR-MESHOP-FALLOFFS, GitHub #43;
//! meshop_tool_chain.rs). A falloff is an item linked into an op's Tool
//! Chain and shapes only the ops it is linked to. (This file held the
//! retired stack-wide Falloff step's tests, batch 7.)
use crate::mesh_stack_tools::{add, add_effector, add_falloff, cube, ok, with_base};
use glam::DVec3;
use operandi_core::mesh_stack::OpStatus;
use operandi_core::mesh_stack_editor::OpRef;
use operandi_core::meshop_tool_chain::{ChainLink, FalloffBlend, FalloffEdit, FalloffKind};
use operandi_core::*;
use serde_json::json;

/// Full at the cube's top (y = 0.5), nothing at its bottom (y = -0.5).
fn ramp() -> Falloff {
    Falloff::Linear(LinearFalloff {
        start: DVec3::new(0., 0.5, 0.),
        end: DVec3::new(0., -0.5, 0.),
        ..Default::default()
    })
}
/// Pushing 0.1·√3 along the averaged normals moves every cube corner
/// from ±0.5 to ±0.6.
fn grow() -> serde_json::Value {
    json!({ "dist": 0.1 * 3f64.sqrt() })
}
fn edit(e: &mut Editor, edit: FalloffEdit) -> Result<()> {
    e.dispatch(Command::MeshOpFalloff(Box::new(edit)))
}
fn chain(e: &Editor, op: OpRef) -> Vec<u64> {
    let s = e.scene.item(op.item).unwrap().mesh_stack.as_ref().unwrap();
    s.ops[s.index_of(op.op).unwrap()]
        .falloffs
        .iter()
        .map(|l| l.falloff)
        .collect()
}
/// Checks which cube points moved in full (top half, bottom half).
fn snapped_where(c: &Mesh, m: &Mesh, top: bool, bottom: bool) {
    for (p, was) in m.vertices.iter().zip(&c.vertices) {
        let want = if was.y > 0. { top } else { bottom };
        if want {
            assert!(p.distance(*was * 1.2) < 1e-9, "moved in full: {p}");
        } else {
            assert_eq!(p, was, "not moved");
        }
    }
}

/// MSF-10: an op that moves points moves them by its falloff's weight.
#[test]
fn a_falloff_shapes_the_point_moves_of_its_op() {
    let c = cube();
    let (mut e, id) = with_base(c.clone());
    let op = add(&mut e, id, "xfrm.push.item", grow());
    add_falloff(&mut e, op, ramp());
    snapped_where(&c, &ok(&e, id), true, false);
}

/// #843, FAL-L-04: a Push reads the mirrored ramp beyond either endpoint,
/// including after reopening the scene. The cube's corners lie half a ramp
/// length before Start or beyond End.
#[test]
fn mesh_stack_linear_falloff_symmetric_push_survives_reopen() {
    let c = cube();
    let (mut e, id) = with_base(c.clone());
    let op = add(&mut e, id, "xfrm.push.item", grow());
    let f = add_falloff(&mut e, op, ramp());
    for (mode, below, above) in [
        (FalloffSymmetric::None, 1., 0.),
        (FalloffSymmetric::Start, 1., 0.5),
        (FalloffSymmetric::End, 0.5, 0.),
    ] {
        let linear = LinearFalloff {
            start: -0.25 * DVec3::Y,
            end: 0.25 * DVec3::Y,
            symmetric: mode,
            ..Default::default()
        };
        let layers = ShapeWeights::new(Falloff::Linear(linear), vec![]).unwrap();
        edit(&mut e, FalloffEdit::Set { falloff: f, layers }).unwrap();
        let pushed = ok(&e, id);
        for (&p, &was) in pushed.vertices.iter().zip(&c.vertices) {
            let weight = if was.y < 0. { below } else { above };
            assert!(
                p.distance(was * (1. + 0.2 * weight)) < 1e-9,
                "{mode:?} at {was}"
            );
        }
        let reopened = Editor {
            scene: persistence::decode(&persistence::encode(&e.scene).unwrap()).unwrap(),
            ..Default::default()
        };
        assert_eq!(ok(&reopened, id), pushed, "reopened {mode:?}");
    }
}

/// MSF-01: only the op it's linked to; a step without one moves in full.
#[test]
fn a_falloff_shapes_only_its_own_op() {
    let c = cube();
    let (mut e, id) = with_base(c.clone());
    let below = add(&mut e, id, "xfrm.push.item", grow());
    add_falloff(&mut e, below, ramp());
    let once = ok(&e, id);
    snapped_where(&c, &once, true, false);
    // A second Push above, without a falloff, moves every point.
    add(&mut e, id, "xfrm.push.item", grow());
    let twice = ok(&e, id);
    for (p, was) in twice.vertices.iter().zip(&once.vertices) {
        assert!(p.distance(*was) > 0.1, "moved in full: {was} -> {p}");
    }
}

/// MSF-20 (Operandi's own): a new falloff is fitted to its op, and is an
/// item in the scene (MSF-03); undo takes both away, redo brings them back.
#[test]
fn adding_a_falloff_makes_a_fitted_item_and_undoes_in_one_step() {
    let (mut e, id) = with_base(Mesh::default());
    let op = add(&mut e, id, "prim.cylinder.item", json!({}));
    let items = e.scene.items.len();
    let undo = e.history.undo.len();
    edit(
        &mut e,
        FalloffEdit::Add {
            op,
            kind: FalloffKind::Linear,
        },
    )
    .unwrap();
    assert_eq!(e.history.undo.len(), undo + 1);
    let f = e.scene.items.last().unwrap().clone();
    assert!(f.is_falloff() && !f.is_mesh());
    assert_eq!(f.name, "Linear Falloff");
    assert_eq!(chain(&e, op), [f.id]);
    // Along the cylinder's Y axis, from its top to its base.
    let Falloff::Linear(l) = f.falloff.as_ref().unwrap().layers.first else {
        panic!()
    };
    assert!(l.start.y > 0. && l.end.y < 0. && (l.start.y + l.end.y).abs() < 1e-9);
    e.dispatch(Command::Undo).unwrap();
    assert_eq!(e.scene.items.len(), items);
    assert!(chain(&e, op).is_empty());
    e.dispatch(Command::Redo).unwrap();
    assert_eq!(e.scene.items.len(), items + 1);
    assert_eq!(chain(&e, op).len(), 1);
}

/// MSF-21: one falloff item feeds two ops; #118 F-1: adding another puts
/// a new row on top of the op's Falloffs (meshop_falloff_stack.rs has the
/// rest of stacking).
#[test]
fn one_falloff_feeds_two_ops_and_adding_stacks() {
    let c = cube();
    let (mut e, id) = with_base(c.clone());
    let a = add(&mut e, id, "xfrm.push.item", grow());
    let f = add_falloff(&mut e, a, ramp());
    let b = add(&mut e, id, "xfrm.push.item", grow());
    edit(&mut e, FalloffEdit::Link { op: b, falloff: f }).unwrap();
    assert_eq!(chain(&e, b), [f]);
    assert_eq!(e.scene.falloff_users(f), [a, b]);
    // Both ops leave the bottom where it was.
    for (p, was) in ok(&e, id).vertices.iter().zip(&c.vertices) {
        if was.y < 0. {
            assert_eq!(p, was);
        } else {
            assert_ne!(p, was);
        }
    }
    edit(
        &mut e,
        FalloffEdit::Add {
            op: b,
            kind: FalloffKind::Radial,
        },
    )
    .unwrap();
    let rows = chain(&e, b);
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0], f, "the shared falloff stays the bottom row");
    assert_eq!(chain(&e, a), [f]);
}

/// Moving the falloff item re-evaluates the op (its place is the item's
/// transform, MSF-03).
#[test]
fn moving_the_falloff_item_changes_the_result() {
    let c = cube();
    let (mut e, id) = with_base(c.clone());
    let op = add(&mut e, id, "xfrm.push.item", grow());
    let f = add_falloff(&mut e, op, ramp());
    snapped_where(&c, &ok(&e, id), true, false);
    // Down by 2 m: the whole cube sits above the ramp's start, full weight.
    e.scene.item_mut(f).unwrap().transform.translation.y = -2.;
    snapped_where(&c, &ok(&e, id), true, true);
}

/// MSF-23: Unlink keeps the item; deleting the item drops the links.
#[test]
fn unlinking_keeps_the_item_and_deleting_drops_the_link() {
    let c = cube();
    let (mut e, id) = with_base(c.clone());
    let op = add(&mut e, id, "xfrm.push.item", grow());
    let f = add_falloff(&mut e, op, ramp());
    edit(&mut e, FalloffEdit::Unlink { op, falloff: f }).unwrap();
    assert!(chain(&e, op).is_empty());
    assert!(e.scene.item(f).is_some());
    snapped_where(&c, &ok(&e, id), true, true);
    edit(&mut e, FalloffEdit::Link { op, falloff: f }).unwrap();
    e.scene
        .delete_items(&[f], operandi_core::item_delete::ChildrenOnDelete::Delete)
        .unwrap();
    assert!(chain(&e, op).is_empty());
}

/// Refusals change nothing: a non-falloff item, an op without a Tool
/// Chain, a falloff that isn't linked; layers that can't weigh positions;
/// the retired Falloff step.
#[test]
fn bad_falloff_edits_are_refused() {
    let (mut e, id) = with_base(cube());
    let op = add(&mut e, id, "xfrm.push.item", grow());
    let sym = add(&mut e, id, "symmetry.tool.item", json!({}));
    let boolean = add(&mut e, id, "boolean.meshop.item", json!({}));
    let before = e.scene.clone();
    assert!(edit(&mut e, FalloffEdit::Link { op, falloff: id }).is_err());
    assert!(
        edit(
            &mut e,
            FalloffEdit::Add {
                op: sym,
                kind: FalloffKind::Linear
            }
        )
        .is_err()
    );
    // MSF-07: only the listed op types have a Falloffs slot.
    assert!(
        edit(
            &mut e,
            FalloffEdit::Add {
                op: boolean,
                kind: FalloffKind::Linear
            }
        )
        .is_err()
    );
    assert!(edit(&mut e, FalloffEdit::Unlink { op, falloff: 99 }).is_err());
    assert_eq!(e.scene, before);
    let f = add_falloff(&mut e, op, ramp());
    let bad = ShapeWeights {
        first: Falloff::Selection(Default::default()),
        added: Vec::new(),
    };
    assert!(
        edit(
            &mut e,
            FalloffEdit::Set {
                falloff: f,
                layers: bad
            }
        )
        .is_err()
    );
    e.scene.select_item(Some(id));
    assert!(
        e.dispatch(Command::MeshOpCreate("falloff.meshop.item".into()))
            .is_err()
    );
}

/// Save and reopen keep the falloff items and the links (native v69).
#[test]
fn falloffs_save_and_reopen() {
    let c = cube();
    let (mut e, id) = with_base(c.clone());
    let op = add(&mut e, id, "xfrm.push.item", grow());
    let f = add_falloff(&mut e, op, ramp());
    let before = ok(&e, id);
    let bytes = persistence::encode(&e.scene).unwrap();
    let reopened = persistence::decode(&bytes).unwrap();
    assert_eq!(reopened.item(f), e.scene.item(f));
    let e2 = Editor {
        scene: reopened,
        ..Default::default()
    };
    assert_eq!(chain(&e2, op), [f]);
    assert_eq!(ok(&e2, id), before);
}

/// A scene saved with a Falloff step opens with it turned into a falloff
/// item linked to the step above it, which is shaped as before (MSF-01).
#[test]
fn an_old_falloff_step_opens_as_a_linked_falloff_item() {
    let c = cube();
    let (mut e, id) = with_base(c.clone());
    add(&mut e, id, "xfrm.push.item", grow());
    // An old-style Falloff step below the Quantize, as v68 saved it.
    let layers = ShapeWeights::new(ramp(), Vec::new()).unwrap();
    let stack = e.scene.item_mut(id).unwrap().mesh_stack.as_mut().unwrap();
    let step_id = stack.next_id;
    stack.next_id += 1;
    stack.ops.insert(
        0,
        mesh_stack::MeshOp {
            name: None,
            id: step_id,
            enabled: true,
            kind: mesh_stack::OpKind::Op {
                type_id: "falloff.meshop.item".into(),
                values: json!({ "falloff": layers }),
            },
            selection: Vec::new(),
            falloffs: Vec::new(),
            stash: None,
            unplugged: false,
        },
    );
    let bytes = persistence::encode(&e.scene).unwrap();
    let reopened = persistence::decode(&bytes).unwrap();
    let ops = &reopened.item(id).unwrap().mesh_stack.as_ref().unwrap().ops;
    assert_eq!(ops.len(), 1, "the step is gone");
    let f = reopened.items.iter().find(|i| i.is_falloff()).unwrap();
    assert_eq!(f.falloff.as_ref().unwrap().layers, layers);
    assert_eq!(ops[0].falloffs, [ChainLink::new(f.id)]);
    let e2 = Editor {
        scene: reopened,
        ..Default::default()
    };
    snapped_where(&c, &ok(&e2, id), true, false);
}

/// MSF-22 (Operandi's own, saved ready for stacking): each later falloff
/// blends with the weight so far, clamped to 0..1.
#[test]
fn later_falloffs_blend_with_the_weight_so_far() {
    assert_eq!(FalloffBlend::Add.apply(0.7, 0.6), 1.);
    assert_eq!(FalloffBlend::Subtract.apply(0.3, 0.6), 0.);
    assert!((FalloffBlend::Multiply.apply(0.5, 0.5) - 0.25).abs() < 1e-12);
    assert_eq!(FalloffBlend::Min.apply(0.2, 0.6), 0.2);
    assert_eq!(FalloffBlend::Max.apply(0.2, 0.6), 0.6);
    // A link saves its Blend only when it isn't Add.
    assert_eq!(
        serde_json::to_value(ChainLink::new(3)).unwrap(),
        json!({ "falloff": 3 })
    );
    let min = ChainLink::with_blend(3, FalloffBlend::Min);
    assert_eq!(
        serde_json::to_value(min).unwrap(),
        json!({ "falloff": 3, "blend": "min" })
    );
}

#[test]
fn slotted_steps_that_add_points_are_not_shaped_and_say_so() {
    let (mut e, id) = with_base(cube());
    let op = add(&mut e, id, "subdivide.tool.item", json!({}));
    add_falloff(&mut e, op, ramp());
    let r = e
        .mesh_stack
        .current(&e.scene, e.scene.item(id).unwrap())
        .unwrap();
    let OpStatus::Noted(notes) = &r.statuses[0] else {
        panic!("{:?}", r.statuses)
    };
    assert!(notes[0].text.contains("Not shaped by falloffs yet"));
    assert!(r.mesh.vertices.len() > cube().vertices.len());
}

/// #43: Polygon Bevel and Smooth Shift weigh their shift by their own
/// falloff (their tools do): on the cube, the top's bevel shifts by the
/// full amount and the bottom's by none.
#[test]
fn bevel_and_smooth_shift_follow_their_falloff() {
    for (id, values) in [
        ("poly.bevel.item", json!({ "shift": 0.2, "inset": 0.0 })),
        ("poly.smshift.item", json!({ "shift": 0.2 })),
    ] {
        let c = cube();
        let (mut e, item) = with_base(c.clone());
        let op = add(&mut e, item, id, values.clone());
        add_falloff(&mut e, op, ramp());
        let m = ok(&e, item);
        let top = m.vertices.iter().map(|p| p.y).fold(f64::MIN, f64::max);
        let bottom = m.vertices.iter().map(|p| p.y).fold(f64::MAX, f64::min);
        assert!(
            (top - 0.7).abs() < 1e-6,
            "{id}: the top shifts in full: {top}"
        );
        assert!(
            (bottom + 0.5).abs() < 1e-6,
            "{id}: the bottom doesn't move: {bottom}"
        );
        let (mut e, item) = with_base(c.clone());
        add(&mut e, item, id, values);
        let plain = ok(&e, item);
        let bottom = plain.vertices.iter().map(|p| p.y).fold(f64::MAX, f64::min);
        assert!(
            (bottom + 0.7).abs() < 1e-6,
            "{id}: full shift without it: {bottom}"
        );
    }
}

/// MSF-07/08: the 50 listed op types and the 12 deformers (Vortex and
/// Weight Influence retired, DI-06/08) have a
/// Falloffs slot, the list is sorted
/// and names real ops; the Symmetry and Set Work Plane steps have none.
#[test]
fn the_falloffs_slot_list_is_the_specs() {
    use operandi_core::meshop_tool_chain::{FALLOFF_OPS, takes_falloff};
    // The spec's 64 less the two retired deformers, plus TypeOp's Rich
    // Text and Text Modifier, plus Thicken and Primitive Slice (G4, MFP-12),
    // plus the nine clone-family ops (MFP-12, G4), plus Grow, Jitter, Remap
    // and Smooth Weight (meshops-full-pass 2026-12-16).
    assert_eq!(FALLOFF_OPS.len(), 79);
    assert!(FALLOFF_OPS.windows(2).all(|w| w[0] < w[1]), "sorted");
    for id in FALLOFF_OPS {
        assert!(meshop_types::op_def(id).is_some(), "{id} is an op");
        assert!(takes_falloff(id), "{id}");
    }
    for id in [
        "symmetry.tool.item",
        "pmodel.workplane.item",
        "boolean.meshop.item",
    ] {
        assert!(!takes_falloff(id), "{id}");
    }
}

/// MSF-08: a deformer's falloff weights each point's move, times its
/// Strength.
#[test]
fn a_deformers_falloff_weights_its_move_times_strength() {
    let c = cube();
    let (mut e, id) = with_base(c.clone());
    let op = add_effector(
        &mut e,
        id,
        "deform.transform.item",
        json!({ "posY": 1.0, "strength": 0.5 }),
    );
    add_falloff(&mut e, op, ramp());
    for (p, was) in ok(&e, id).vertices.iter().zip(&c.vertices) {
        let want = if was.y > 0. { 0.5 } else { 0. };
        assert!((p.y - was.y - want).abs() < 1e-9, "{was} -> {p}");
    }
}

#[test]
fn polygon_bevel_shift_and_inset_falloffs_are_independent() {
    let base = cube();
    let (mut e, item) = with_base(base.clone());
    let op = add(
        &mut e,
        item,
        "poly.bevel.item",
        json!({ "shift": 0.2, "inset": 0.1 }),
    );
    let bottom = (0..base.faces.len())
        .find(|&f| base.normal(f).y < -0.99)
        .unwrap() as u32;
    crate::mesh_stack_tools::only(&mut e, op, &bottom.to_string());
    let falloff = add_falloff(&mut e, op, ramp());
    let chain = operandi_core::meshop_tool_chain::resolve(
        &e.scene,
        item,
        &[operandi_core::meshop_tool_chain::ChainLink::new(falloff)],
    );
    let weigh = chain.weigher();
    let weights: Vec<_> = base.vertices.iter().copied().map(weigh).collect();
    let mut meshes = Vec::new();
    for (shift, inset) in [(true, true), (false, true), (true, false), (false, false)] {
        let values = json!({ "falloffShift": shift, "falloffInset": inset });
        e.dispatch(Command::MeshOpSet {
            op,
            values: values.as_object().unwrap().clone(),
        })
        .unwrap();
        let options = BevelOptions {
            falloff_shift: shift,
            falloff_inset: inset,
            ..Default::default()
        };
        let direct = bevel_geometry_applied(
            &base,
            &[bottom],
            0.2,
            0.1,
            true,
            &options,
            Some(&weights),
            None,
        )
        .unwrap()
        .mesh;
        let stack = ok(&e, item);
        assert_eq!(stack, direct);
        assert!(meshes.iter().all(|old| old != &stack));
        meshes.push(stack);
    }
}
