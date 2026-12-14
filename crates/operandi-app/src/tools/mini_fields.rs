//! PF-03 (provisional): which Tool Properties fields Mini Properties
//! shows for each tool (its short view, MP-02, UIC-66).
//!
//! A field is in the short view when its form marks it `mini`, when one
//! of the tool's factory hauls drives it (the FreeHaul defaults:
//! `presets/factory-hauls.toml` plus the tool's own left drag,
//! `tool_form_haul::OWN_DRAGS`), or when the lists below name it: the
//! tool's main mode pick and its main values. Keys a tool's form doesn't
//! have (another variant of the tool shows them) are skipped.
//!
//! Every tool has at least one short-view field
//! (`every_tool_has_mini_properties` in `mini_fields_tests.rs`); a tool
//! whose Tool Properties has no fields at all is the only exception.
use crate::haul_view::Owner;
use crate::panels::ToolPanel;
use crate::*;
use operandi_core::haul::overrides::SLOTS;

/// Editor tools' mode picks and main values, beyond their hauls. One
/// sorted line per tool.
const LIVE: &[(Tool, &[&str])] = &[
    (
        Tool::Array,
        &[
            "array_count0",
            "array_count1",
            "array_count2",
            "array_offset0",
            "array_offset1",
            "array_offset2",
        ],
    ),
    (
        Tool::AxisSlice,
        &[
            "axis-slice-mode",
            "axis_slice_number0",
            "axis_slice_number1",
            "axis_slice_number2",
        ],
    ),
    (Tool::Bend, &["angle", "bothSides"]),
    (Tool::Bevel, &["bevel_group"]),
    (
        Tool::Box,
        &[
            "size0",
            "size1",
            "size2",
            "segments0",
            "segments1",
            "segments2",
            "cube_radius",
        ],
    ),
    (Tool::Chamfer, &["chamfer-edit-mode"]),
    (
        Tool::Clone,
        &[
            "clone_count",
            "clone_offset0",
            "clone_offset1",
            "clone_offset2",
        ],
    ),
    (Tool::Contour, &["contour-type", "contour_segments"]),
    (
        Tool::CurveClone,
        &["path_steps", "path_bank", "path_twist", "clone_size"],
    ),
    (
        Tool::CurveExtrude,
        &["path_steps", "path_bank", "path_twist", "sweep_size"],
    ),
    (
        Tool::CurveSlice,
        &[
            "curve_slice-operation",
            "curve_slice-axis",
            "curve_slice_steps",
        ],
    ),
    (Tool::Cylinder, &["radius0", "radius1", "radius2", "axis"]),
    (Tool::EdgeBevel, &["edge-bevel-mode"]),
    (Tool::EdgeChamfer, &["edge-bevel-mode"]),
    (
        Tool::EdgeExtend,
        &["delta0", "delta1", "delta2", "inset", "shift", "segments0"],
    ),
    (Tool::EdgeRelax, &["tension"]),
    (
        Tool::EdgeSlice,
        &["edge_slice_middle", "edge_slice_split", "edge_slice_snap"],
    ),
    (
        Tool::EdgeSlide,
        &["edge-slide-interpolation", "shift", "edge_slide_distance"],
    ),
    (Tool::Extrude, &["extent0", "extent1", "extent2"]),
    (
        Tool::Jitter,
        &[
            "jitter_range0",
            "jitter_range1",
            "jitter_range2",
            "jitter_seed",
        ],
    ),
    (
        Tool::Lathe,
        &["circle_count", "axis", "circle_start", "circle_end"],
    ),
    (Tool::LinearAlign, &["linear_mode", "linear_smoothing"]),
    (Tool::LoopSlice, &["loop-slice-mode"]),
    (Tool::Mirror, &["axis", "mirror-mode", "mirror_angle"]),
    (Tool::Move, &["delta0", "delta1", "delta2"]),
    (
        Tool::PenSlice,
        &["pen-slice-type", "pen_slice-operation", "pen_slice-axis"],
    ),
    (
        Tool::PolygonSlice,
        &["polygon-slice-axis", "polygon_slice_angle"],
    ),
    (Tool::PolyHaul, &["poly-haul-mode", "poly_haul_offset"]),
    (
        Tool::PrimitiveSlice,
        &[
            "primitive-slice-type",
            "primitive_slice_half_x",
            "primitive_slice_half_y",
            "primitive_slice-operation",
        ],
    ),
    (Tool::Push, &["push_distance", "push-normals"]),
    (
        Tool::Quantize,
        &["quantize_step0", "quantize_step1", "quantize_step2"],
    ),
    // PF-04: left sideways Radius, left up/down Start Angle, middle
    // Weight, right Iterations.
    (
        Tool::RadialAlign,
        &[
            "radial_mode",
            "radial_radius",
            "radial_start",
            "radial_smoothing",
        ],
    ),
    (
        Tool::RadialArray,
        &["circle_count", "axis", "circle_start", "circle_end"],
    ),
    // "delta" is Rotate's single Angle row about a picked axis (AxisRotate).
    (Tool::Rotate, &["delta", "delta0", "delta1", "delta2"]),
    (Tool::Scale, &["delta0", "delta1", "delta2"]),
    (
        Tool::ScatterClone,
        &[
            "scatter_count",
            "scatter_range0",
            "scatter_range1",
            "scatter_range2",
            "scatter_seed",
        ],
    ),
    (Tool::SketchExtrude, &["sketch_precision"]),
    (Tool::SmartInset, &["smart_inset_mode"]),
    (Tool::Smooth, &["smooth_method", "smooth_iterations"]),
    (
        Tool::Sphere,
        &["sphere_mode", "radius0", "radius1", "radius2"],
    ),
    (
        Tool::Symmetrize,
        &["axis", "symmetrize-direction", "symmetrize_offset"],
    ),
    (Tool::SymmetryTool, &["symmetry_topology"]),
    (
        Tool::Transform,
        &[
            "delta0",
            "delta1",
            "delta2",
            "rotation_delta0",
            "rotation_delta1",
            "rotation_delta2",
            "scale_delta0",
            "scale_delta1",
            "scale_delta2",
        ],
    ),
    // The Topology Pen runs as Tweak with its own form (pen_*).
    (
        Tool::Tweak,
        &["tweak-mode", "tweak_range", "pen_mode", "pen_strength"],
    ),
    (Tool::TwistBevel, &["inset", "segments", "rotation"]),
    (Tool::UvBoxTransform, &["offsetU", "offsetV", "angle"]),
    (Tool::UvPeeler, &["uniformity"]),
    (Tool::UvPelt, &["iter", "relaxiter", "gaps"]),
    (Tool::UvProject, &["proj", "axis"]),
    (Tool::UvRelax, &["relaxmode", "iter"]),
    (Tool::UvUnwrap, &["mode", "iter", "gaps"]),
    (Tool::UvViewProject, &["uvmap", "autoScale"]),
    (Tool::VertexBevel, &["inset"]),
    (
        Tool::VertexSlide,
        &["vertex-slide-interpolation", "vertex_slide_percent"],
    ),
    (Tool::VertexTear, &["delta0", "delta1", "delta2"]),
];

/// The live tool's picks above, when its panel is the editor tool's.
fn live_picks(tool: Tool) -> &'static [&'static str] {
    LIVE.iter()
        .find(|(t, _)| *t == tool)
        .map_or(&[], |(_, keys)| *keys)
}

/// Whether one of `owner`'s factory hauls drives `key`.
fn haul_driven(owner: Owner, key: &str) -> bool {
    let factory = owner.row().is_some_and(|row| {
        SLOTS
            .into_iter()
            .any(|s| row.pair(s.button).get(s.axis) == Some(key))
    });
    factory || !crate::window_layout::tool_form_haul::own_drag_slots(owner, key).is_empty()
}

impl Operandi {
    /// PF-03: whether the active tool's field `key` is in its short view
    /// (besides fields its form marks `mini`).
    pub(crate) fn mini_lists(&self, key: &str) -> bool {
        let live = matches!(
            self.tool_panel_kind(),
            ToolPanel::Live | ToolPanel::Surface | ToolPanel::Primitive
        );
        let Some(live) = self.editor.session.live.as_ref().filter(|_| live) else {
            return false;
        };
        live_picks(live.tool).contains(&key) || haul_driven(Owner::Tool(live.tool), key)
    }
}

#[cfg(test)]
pub(crate) fn live_table() -> &'static [(Tool, &'static [&'static str])] {
    LIVE
}
