//! Edges to Curves as a Mesh Stack op (`pmodel.edgeToCurve.item`).
use crate::mesh_stack_tools::{add, cube, ok, quad, with_base};
use operandi_core::*;
use serde_json::json;

#[test]
fn edges_to_curves_traces_the_border_by_default() {
    let (mut e, id) = with_base(quad());
    add(&mut e, id, "pmodel.edgeToCurve.item", json!({}));
    let m = ok(&e, id);
    assert_eq!(m.faces.len(), 2);
    assert_eq!(m.faces[1].vertices.len(), 4);
    assert_eq!(
        m.attributes.representations[1],
        PolygonRepresentation::Polyline {
            closed: true,
            curve: CurveKind::Line
        }
    );
}

#[test]
fn edges_to_curves_types_modes_and_delete() {
    let (mut e, id) = with_base(quad());
    add(
        &mut e,
        id,
        "pmodel.edgeToCurve.item",
        json!({ "crvType": 1, "remove": true }),
    );
    let m = ok(&e, id);
    assert_eq!(m.faces.len(), 1, "the quad went");
    assert!(matches!(
        m.attributes.representations[0],
        PolygonRepresentation::Polyline {
            curve: CurveKind::Curve { .. },
            ..
        }
    ));
    let (mut e, id) = with_base(quad());
    add(&mut e, id, "pmodel.edgeToCurve.item", json!({ "mode": 1 }));
    let m = ok(&e, id);
    assert_eq!(m.faces.len(), 5, "one line per edge");
    let (mut e, id) = with_base(quad());
    add(
        &mut e,
        id,
        "pmodel.edgeToCurve.item",
        json!({ "crvType": 2 }),
    );
    let m = ok(&e, id);
    assert!(matches!(
        m.attributes.representations[1],
        PolygonRepresentation::Polyline {
            curve: CurveKind::Bezier,
            ..
        }
    ));
}

#[test]
fn e2c_34_no_selection_uses_every_edge() {
    // A cube's 12 edges, internal ones included, chained into runs.
    let (mut e, id) = with_base(cube());
    add(&mut e, id, "pmodel.edgeToCurve.item", json!({ "mode": 1 }));
    assert_eq!(ok(&e, id).faces.len(), cube().faces.len() + 12);
    let (mut e, id) = with_base(cube());
    add(&mut e, id, "pmodel.edgeToCurve.item", json!({}));
    let m = ok(&e, id);
    let spans: usize = (cube().faces.len()..m.faces.len())
        .map(|f| m.element_spans(f).count())
        .sum();
    assert_eq!(spans, 12, "every edge once");
}

#[test]
fn e2c_31_32_b_spline_and_bezier_per_edge_with_its_weight() {
    let (mut e, id) = with_base(quad());
    add(
        &mut e,
        id,
        "pmodel.edgeToCurve.item",
        json!({ "crvType": 3 }),
    );
    let m = ok(&e, id);
    // E2C-12: the loop A B C D A as B-Spline controls.
    assert_eq!(m.faces[1].vertices.len(), 5);
    assert_eq!(
        m.attributes.representations[1],
        PolygonRepresentation::Polyline {
            closed: false,
            curve: CurveKind::BSpline
        }
    );
    // Bezier always works per edge (E2C-Q1): one 2-knot Bezier per edge,
    // handles (w/2) along it.
    let (mut e, id) = with_base(quad());
    add(
        &mut e,
        id,
        "pmodel.edgeToCurve.item",
        json!({ "crvType": 2, "mode": 1, "bezierWeight": 1.0 }),
    );
    let m = ok(&e, id);
    assert_eq!(m.faces.len(), 5);
    let pts: Vec<_> = m.faces[1]
        .vertices
        .iter()
        .map(|&v| m.vertices[v as usize])
        .collect();
    assert_eq!(pts.len(), 4);
    assert!((pts[1] - (pts[0] + (pts[3] - pts[0]) * 0.5)).length() < 1e-12);
    assert!((pts[2] - (pts[3] + (pts[0] - pts[3]) * 0.5)).length() < 1e-12);
}

#[test]
fn bezier_tangent_weight_greys_out_unless_bezier() {
    let def = operandi_core::meshop_types::op_def("pmodel.edgeToCurve.item").unwrap();
    assert!(
        def.field_unavailable("bezierWeight", &json!({ "crvType": 1 }))
            .is_some()
    );
    assert!(
        def.field_unavailable("bezierWeight", &json!({ "crvType": 2 }))
            .is_none()
    );
}
