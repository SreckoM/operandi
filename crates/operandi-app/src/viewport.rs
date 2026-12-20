use super::*;
use theme::viewport as palette;
pub(crate) mod action_axis_handle;
mod auto_select;
mod base_memo;
mod center_drag;
pub(crate) mod center_grip;
pub(crate) mod creation_repeat;
mod ctrl_shift_drags;
mod dense_box;
mod drag_feel;
mod extend_handles;
mod falloff_drag;
mod frozen_view;
mod gesture;
mod handle_drag;
mod handles;
pub(crate) mod instance_batches;
mod item_frame_markers;
pub(crate) mod kit_tool;
mod lasso_select;
pub(crate) mod nav_cursor;
mod numeric_drag;
pub(crate) mod orbit_items;
pub(crate) mod out_of_view;
pub(crate) mod pen_merge;
mod pick;
mod pick_glyphs;
pub(super) mod plane_handles;
mod pointer_input;
mod pointer_press;
mod pointer_press_gesture;
mod pointer_release;
pub(crate) mod precision_handles;
pub(crate) mod replica_boxes;
mod select_click;
mod select_through;
pub(crate) mod shift_new_step;
mod sketch_pen;
mod stack_ghost;
mod view_components;
mod view_counts;
mod view_grids;
mod view_item_sets;
mod view_overlays;
mod view_pen_draft;
mod view_projected;
mod view_tool_handles;
mod view_ui;
mod view_world;
mod within_lasso;
mod work_plane;
mod work_plane_moves;
pub(crate) use crate::picking::PickCandidates;
pub(crate) use base_memo::{BaseMemo, SymmetryMemo, VertexFrameMemo};
use dense_box::{
    DENSE_BOX_POLYGONS, box_colour, box_corner_strokes, box_strokes, muscle_wire_color,
    too_dense_for_wire, wire_strokes,
};
use operandi_core::click_select::{self, Click, ClickHow};
use operandi_core::tool_card::{HandleAnchor, HandleAxes, HandleKind};
use plane_handles::is_plane_handle;
#[cfg(test)]
pub(crate) use view_tool_handles::scale_look_handle;
#[cfg(test)]
mod add_loop_gesture_tests;
#[cfg(test)]
mod auto_select_tests;
pub(crate) mod bend_view;
pub(crate) mod click_start_view;
#[cfg(test)]
mod copy_walks_tests;
pub(crate) mod falloff_screen_view;
pub(crate) mod falloff_view;
#[cfg(test)]
pub(crate) mod handle_tracking_tests;
#[cfg(test)]
mod instancer_move_tests;
#[cfg(test)]
pub(crate) mod item_outline_tests;
#[cfg(test)]
pub(crate) mod item_rollover_tests;
pub(crate) mod meshop_handles;
#[cfg(test)]
pub(crate) mod meshop_handles_tests;
#[cfg(test)]
pub(crate) mod pick_glyphs_tests;
pub(crate) mod press_placement;
pub(crate) mod radial_align_handles;
pub(crate) mod right_press_center;
pub(crate) mod ring_depth;
#[cfg(test)]
mod select_through_tests;
#[cfg(test)]
mod selection_highlight_tests;
#[cfg(test)]
pub(crate) mod transform_switch_handles_tests;
pub(crate) mod tweak_view;
pub(crate) mod twist_bevel_handles;
pub(crate) mod vertex_slide_drag;
#[cfg(test)]
pub(crate) mod vertex_slide_drag_tests;
#[cfg(test)]
pub(crate) mod work_plane_tests;

#[cfg(test)]
thread_local! {
    pub(crate) static PROJECTED_VERTEX_COUNTS: std::cell::Cell<Option<[usize; 2]>> =
        const { std::cell::Cell::new(None) };
}

/// Smallest half-width of the Linear falloff wedge's open end, in points,
/// so the wedge stays visible when the falloff points at the camera.
const FALLOFF_WEDGE_MIN_HALF_WIDTH: f32 = 6.;
/// The wedge's nominal half-width as a fraction of its world length.
const FALLOFF_WEDGE_HALF_WIDTH_RATIO: f64 = 0.125;
/// Original-compatible A1: handles have a size in the scene.
const WORLD_SIZE_HANDLES: &str = "A1";

/// Screen outline of a Linear falloff, wide at Start where the effect is
/// strongest and tapering to a point at End. Returns `[tip, left, right]`.
fn linear_falloff_wedge(start: Pos2, end: Pos2, half_width: f32) -> [Pos2; 3] {
    // Below this screen length in points, use a fixed direction for the end-on view.
    const MIN_PROJECTED_LENGTH: f32 = 1e-3;
    let axis = start - end;
    let length = axis.length();
    let across = if length > MIN_PROJECTED_LENGTH {
        vec2(-axis.y, axis.x) / length
    } else {
        vec2(1., 0.)
    };
    let half = half_width.max(FALLOFF_WEDGE_MIN_HALF_WIDTH);
    [end, start + across * half, start - across * half]
}

/// Filled arrowhead ending at `tip`, pointing from `from`.
fn handle_arrow_head(painter: &egui::Painter, from: Pos2, tip: Pos2, color: Color32) {
    let d = tip - from;
    if d.length() < 1e-3 {
        return;
    }
    let dir = d.normalized();
    let side = vec2(-dir.y, dir.x) * 4.5;
    let base = tip - dir * 11.;
    painter.add(Shape::convex_polygon(
        vec![tip, base + side, base - side],
        color,
        Stroke::NONE,
    ));
}

pub(crate) const SCALE_UNIFORM_HANDLE: usize = 3;
/// Pseudo-handle id for dragging an Extrude off its gizmo (free movement).
const EXTRUDE_FREE_HANDLE: usize = 9;
/// Pseudo-handle id for dragging Vertex Bevel anywhere in the viewport.
const VERTEX_BEVEL_FREE_HANDLE: usize = 10;
/// The center handle of Move, Rotate and Transform: free movement in the
/// view plane, or free rotation (Jason, 2026-11-03; provisional).
pub(super) const FREE_HANDLE: usize = 11;
/// How far (points) the second press of an edge double-click may land from
/// the first; egui's own click tolerance.
pub(super) const EDGE_DOUBLE_CLICK_DISTANCE: f32 = 6.;
/// Pseudo-handle id for a drag anywhere off the handles (Jason, 2026-11-04):
/// up/down acts like the tool's move arrow (its first handle), left/right
/// like its scale widget (its second handle). See `update_off_handle`.
pub(super) const OFF_HANDLE: usize = 12;
/// The same drag off the handles after Shift kept the last step and
/// started a new one from zero: the haul runs ten times faster (DT-10,
/// measured on Polygon Bevel, provisional: one case).
pub(super) const OFF_HANDLE_NEW_STEP: usize = 30;
/// The same drag off the handles after a middle press repeated the last
/// step: it adds to the repeat's values at `REPEAT_HAUL_SPEED` (DT-07).
pub(super) const OFF_HANDLE_REPEAT: usize = 31;
/// Whether `axis` is one of the drags off the handles.
pub(super) fn is_off_handle(axis: usize) -> bool {
    matches!(axis, OFF_HANDLE | OFF_HANDLE_NEW_STEP | OFF_HANDLE_REPEAT)
}
/// DT-03 (measured): the bevel family's distance hauls (Polygon Bevel
/// Inset and Shift, Edge Bevel Width and Mitering Offset) move 0.28 of the
/// pointer's travel at the view's scale: exact at a fitted framing, about
/// 25 % high far zoomed out (DT-Q1).
pub(super) const BEVEL_HAUL_RATE: f64 = 0.28;
/// DT-20 (measured, one case; DT-Q18): Rotate's free drag (off the handles
/// or its centre) turns 30 degrees per 100 px.
pub(super) const FREE_ROTATE_DEG_PER_PX: f64 = 0.3;
/// DT-20 (measured, one case; DT-Q18): Scale's uniform drag (off the
/// handles or its centre) grows 32 % per 100 px (100 % -> 132 %).
pub(super) const FREE_SCALE_PER_PX: f64 = 0.0032;
/// DT-09 (measured): Ctrl makes a drag off the handles ten times finer.
pub(super) const FINE_HAUL_SPEED: f32 = 0.1;
/// DT-10 (measured, one case): Shift's new step hauls ten times faster.
pub(super) const NEW_STEP_HAUL_SPEED: f32 = 10.;
/// DT-07 (measured, one case per direction; provisional DT-Q2): a middle
/// drag after a Polygon Bevel step adds at 0.64 of the plain rate.
pub(super) const REPEAT_HAUL_SPEED: f32 = 0.64;
/// Edge Extend's Local handles (Inset, Shift); only Edge Extend uses these
/// ids, as Extrude and Vertex Bevel use 9 and 10 for theirs.
pub(super) const EXTEND_INSET_HANDLE: usize = 9;
pub(super) const EXTEND_SHIFT_HANDLE: usize = 10;
/// Tools with Transform's handle layout: 0..3 move, 3..6 rotate rings,
/// 6..9 scale (Edge Extend shows the sets its Handles option picks).
pub(super) fn combined_handles(tool: Tool) -> bool {
    tool.card().handles.kind == HandleKind::Combined
}
/// Pointer travel (points) before a Ctrl haul picks its axis (HM-12).
const HAUL_AXIS_PICK_PIXELS: f32 = 4.;

/// The one affine map taking every point of `from` to the same point of
/// `to`, if there is one: solved from four spread-out points, then checked
/// against all of them (a cheap pass over the points, once per frame).
/// `None` when the points don't span a volume or any point moved
/// differently. A mirroring map is refused too (the cached triangles would
/// face the wrong way).
#[cfg(test)]
pub(super) fn whole_mesh_map(from: &[DVec3], to: &[DVec3]) -> Option<glam::DMat4> {
    whole_mesh_map_from(from, to, whole_mesh_basis(from)?)
}

/// Three points of `from` that span its volume with the first point, for
/// `whole_mesh_map_from`; `None` when the points don't span one. Depends only
/// on `from`, so a drag finds them once (`BaseMemo`).
pub(super) fn whole_mesh_basis(from: &[DVec3]) -> Option<[usize; 3]> {
    if from.len() < 4 {
        return None;
    }
    let farthest = |score: &dyn Fn(DVec3) -> f64| {
        (0..from.len()).max_by(|&a, &b| score(from[a]).total_cmp(&score(from[b])))
    };
    let p0 = from[0];
    let i1 = farthest(&|p| p.distance_squared(p0))?;
    let e1 = (from[i1] - p0).normalize_or_zero();
    let i2 = farthest(&|p| (p - p0).reject_from_normalized(e1).length_squared())?;
    let e2 = (from[i2] - p0).cross(e1).normalize_or_zero();
    let i3 = farthest(&|p| (p - p0).dot(e2).abs())?;
    let basis = glam::DMat3::from_cols(from[i1] - p0, from[i2] - p0, from[i3] - p0);
    let size = from[i1].distance(p0);
    (size > 0. && basis.determinant().abs() > 1e-9 * size * size * size).then_some([i1, i2, i3])
}

/// `whole_mesh_map` with the spanning points already found.
pub(super) fn whole_mesh_map_from(
    from: &[DVec3],
    to: &[DVec3],
    [i1, i2, i3]: [usize; 3],
) -> Option<glam::DMat4> {
    if from.len() != to.len() || from.len() <= i1.max(i2).max(i3) {
        return None;
    }
    let p0 = from[0];
    let basis = glam::DMat3::from_cols(from[i1] - p0, from[i2] - p0, from[i3] - p0);
    let size = from[i1].distance(p0);
    let q0 = to[0];
    let moved = glam::DMat3::from_cols(to[i1] - q0, to[i2] - q0, to[i3] - q0);
    let linear = moved * basis.inverse();
    if !linear.is_finite() || linear.determinant() <= 0. {
        return None;
    }
    let map = glam::DMat4::from_mat3_translation(linear, q0 - linear * p0);
    let tolerance = 1e-9 * size.max(1.);
    let close = |p: DVec3, q: DVec3| p.distance_squared(q) <= tolerance * tolerance;
    // The four spanning points stayed put: either nothing moved (no map
    // needed) or only some points did, which the full pass below would find
    // at the cost of reading every point each frame. Drawing the live mesh
    // itself is right in both cases, and patches only what moved.
    if [0, i1, i2, i3].iter().all(|&i| close(from[i], to[i])) {
        return None;
    }
    from.iter()
        .zip(to)
        .all(|(&p, &q)| close(map.transform_point3(p), q))
        .then_some(map)
}

/// Pixels of right-drag per Selection falloff Step.
pub(crate) const FALLOFF_STEP_PIXELS: f32 = 20.;
/// A right-press that moves less than this is a click (adds one Step).
pub(crate) const FALLOFF_CLICK_PIXELS: f32 = 4.;

/// Tools whose plain drag away from the handles goes through `OFF_HANDLE`
/// (`Handles::drag_anywhere` on the tool's card). The others have a gesture
/// of their own (transforms, primitives, Extrude, Vertex Bevel, Tweak, Poly
/// Haul, Sketch Extrude) or place points by clicking (Create).
pub(super) fn off_handle_drag(tool: Tool) -> bool {
    // #586 (VS-EDGE-17): Vertex Slide slides only from its edge arrows; a
    // press off them doesn't slide.
    tool.card().handles.drag_anywhere && tool != Tool::VertexSlide
}

fn selected_vertex_mask(count: usize, selected: &[u32]) -> Vec<bool> {
    let mut mask = vec![false; count];
    for &index in selected {
        if let Some(value) = mask.get_mut(index as usize) {
            *value = true;
        }
    }
    mask
}

#[cfg(test)]
mod falloff_wedge_tests {
    use super::{FALLOFF_WEDGE_MIN_HALF_WIDTH, linear_falloff_wedge};
    use crate::egui::pos2;

    // Rounding tolerance for screen-space geometry in points.
    const SCREEN_TOLERANCE: f32 = 1e-4;

    #[test]
    fn wedge_tapers_from_the_requested_width_to_the_end_tip() {
        let (start, end) = (pos2(10., 20.), pos2(110., 20.));
        let [tip, left, right] = linear_falloff_wedge(start, end, 12.5);
        assert_eq!(tip, end);
        assert_eq!((left + (right - left) / 2.), start);
        assert!((left - right).dot(end - start).abs() < SCREEN_TOLERANCE);
        assert!(((left - right).length() - 25.).abs() < SCREEN_TOLERANCE);
    }
    #[test]
    fn wedge_stays_visible_when_short_or_seen_end_on() {
        let start = pos2(10., 20.);
        for end in [pos2(13., 20.), start] {
            let [tip, left, right] = linear_falloff_wedge(start, end, 0.5);
            assert_eq!(tip, end);
            assert_eq!((left + (right - left) / 2.), start);
            let width = (left - right).length();
            assert!((width - 2. * FALLOFF_WEDGE_MIN_HALF_WIDTH).abs() < SCREEN_TOLERANCE);
            assert!(left.is_finite() && right.is_finite());
        }
    }
}

#[cfg(test)]
mod pen_review_tests {
    use super::selected_vertex_mask;
    #[test]
    fn pen_rev03_point_membership_is_linear_and_preserves_mixed_selection() {
        for n in [1_000, 10_000, 100_000] {
            let selected: Vec<u32> = (0..n as u32).step_by(2).rev().collect();
            let mask = selected_vertex_mask(n, &selected);
            assert_eq!(mask.len(), n);
            assert!(
                mask.iter()
                    .enumerate()
                    .all(|(i, &value)| value == (i % 2 == 0))
            );
            assert_eq!(selected[0], n as u32 - 2);
        }
    }
}

/// VMT-30's colours at 0, +1 and −1 (gamma-encoded 0–255); the 3D
/// view's weight tint uses the same (gpu_scene.rs `tint_wgsl`).
pub(crate) const WEIGHT_ZERO: [f64; 3] = [128., 140., 128.];
pub(crate) const WEIGHT_POSITIVE: [f64; 3] = [255., 0., 0.];
pub(crate) const WEIGHT_NEGATIVE: [f64; 3] = [0., 0., 255.];

/// VMT-30 weight shading: grey-green at 0, blending to red at +1 and blue
/// at −1, clamped beyond ±1 (measured, VM-CASE-16).
#[cfg(test)]
pub(crate) fn weight_colour(w: f64) -> Color32 {
    let zero = WEIGHT_ZERO;
    let end = if w >= 0. {
        WEIGHT_POSITIVE
    } else {
        WEIGHT_NEGATIVE
    };
    let t = if w.is_finite() { w.abs().min(1.) } else { 0. };
    let c = |i: usize| (zero[i] + (end[i] - zero[i]) * t) as u8;
    Color32::from_rgb(c(0), c(1), c(2))
}
