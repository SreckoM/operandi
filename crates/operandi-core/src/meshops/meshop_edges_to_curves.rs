//! Edges to Curves as a Mesh Stack op (`pmodel.edgeToCurve.item`, spec
//! edges-to-curves-types E2C-30..34): the chosen edges become curves of
//! one Curve Type (Polyline, Spline Curve, Bezier Curve, B-Spline Curve;
//! shapes in `edges_to_curves.rs`), joined into runs (Single Curve) or one
//! two-point curve per edge (Curve Per Edge). Bezier Tangent Weight sets
//! the Bezier handles (E2C-20..23); Bezier also works per edge (E2C-Q1:
//! "Bezier always works"). Delete Geometry removes the polygons the edges
//! belonged to (E2C-33). With no Selection every edge is used (E2C-34).
use crate::edges_to_curves::{EdgeCurveType, add_curves, edge_curves};
use crate::mesh_stack_builtin::{check, choice};
use crate::mesh_stack_tools::chosen_edges;
use crate::meshop_curve_common::drop_faces;
use crate::meshop_types::{Field, FieldKind, OpContext, OpDef, Typed, TypedOp};
use crate::{Mesh, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct EdgesToCurvesOp {
    /// 0 Polyline, 1 Spline Curve, 2 Bezier Curve, 3 B-Spline Curve.
    pub crv_type: u32,
    /// 0 Single Curve, 1 Curve Per Edge.
    pub mode: u32,
    pub bezier_weight: f64,
    pub remove: bool,
}
impl Default for EdgesToCurvesOp {
    fn default() -> Self {
        Self {
            crv_type: 0,
            mode: 0,
            bezier_weight: crate::edges_to_curves::DEFAULT_BEZIER_WEIGHT,
            remove: false,
        }
    }
}
impl TypedOp for EdgesToCurvesOp {
    /// Bezier Tangent Weight applies only to Bezier (E2C-30; UIC-117).
    fn field_unavailable(key: &str, values: &serde_json::Value) -> Option<String> {
        let bezier = values["crvType"].as_u64() == Some(u64::from(EdgeCurveType::Bezier.index()));
        (key == "bezierWeight" && !bezier).then(|| "Choose Bezier Curve".into())
    }
    fn run(&self, ctx: &OpContext) -> Result<Mesh> {
        let Some(kind) = EdgeCurveType::from_index(self.crv_type) else {
            return Err("Curve Type must be 0 (Polyline), 1 (Spline Curve), 2 (Bezier Curve) or 3 (B-Spline Curve)".into());
        };
        if self.mode > 1 {
            return Err("Curve Mode must be 0 (Single Curve) or 1 (Curve Per Edge)".into());
        }
        if !self.bezier_weight.is_finite() {
            return Err("Bezier Tangent Weight must be a number".into());
        }
        let mesh = ctx.input;
        let edges = chosen_edges(ctx);
        if edges.is_empty() {
            return Ok(mesh.clone());
        }
        let first = mesh.faces.len();
        let curves = edge_curves(mesh, &edges, kind, self.mode == 1, self.bezier_weight);
        let mut out = mesh.clone();
        add_curves(&mut out, &curves);
        if self.remove {
            let on: BTreeSet<(u32, u32)> =
                edges.iter().map(|&(a, b)| (a.min(b), a.max(b))).collect();
            let gone: BTreeSet<usize> = (0..first)
                .filter(|&f| {
                    !mesh.is_polyline(f)
                        && mesh
                            .element_spans(f)
                            .any(|(a, b)| on.contains(&(a.min(b), a.max(b))))
                })
                .collect();
            out = drop_faces(&out, &gone)?;
        }
        out.validate()?;
        Ok(out)
    }
}

pub(crate) fn entries() -> Vec<Arc<dyn OpDef>> {
    vec![Arc::new(Typed::<EdgesToCurvesOp>::new(
        "pmodel.edgeToCurve.item",
        "Edges to Curves",
        "Curves",
        true,
        vec![
            check("remove", "Delete Geometry"),
            choice(
                "crvType",
                "Curve Type",
                &["Polyline", "Spline Curve", "Bezier Curve", "B-Spline Curve"],
            ),
            choice("mode", "Curve Mode", &["Single Curve", "Curve Per Edge"]),
            Field::new("bezierWeight", "Bezier Tangent Weight", FieldKind::Percent),
        ],
    ))]
}
