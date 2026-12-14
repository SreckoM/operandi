//! Radial Align's handles (PF-11a, behaviour-only probe 2026-12-14): a
//! click in the view places the centre handle; then a point at the centre
//! with a small three-axis move gizmo, and a point on the circle's edge at
//! Start Angle, joined to the centre by a thin line. The edge point
//! changes Radius only; the gizmo's arrows (and, provisionally, the centre
//! point itself, in the circle's plane) move the centre handle. The
//! centre steers only the handles: the result still circles each run's
//! own middle (TX-07: typing Center changed nothing in the reference).
//!
//! The centre is kept in world space (`HandsOnOptions::radial_center`);
//! the circle's plane and edge point come from the session's base mesh
//! (`deform_finish::radial_edge_handle`) through the item's world matrix.
use super::*;
use operandi_core::deform_finish::radial_edge_handle;

/// The centre point's handle id; clear of the plane (13..16), precision
/// (40..50) and Vertex Slide (60..93) handles.
pub(crate) const RADIAL_CENTER_HANDLE: usize = 100;
/// The centre gizmo's X arrow; Y and Z follow.
pub(crate) const RADIAL_CENTER_ARROW: usize = 101;
/// The point on the circle's edge (Radius).
pub(crate) const RADIAL_EDGE_HANDLE: usize = 104;
/// The centre gizmo's arrows are small (probe: "a small 3-axis move
/// gizmo"): this share of a normal arrow's length.
const GIZMO_SHARE: f32 = 0.5;
/// A normal arrow's on-screen length at the default handle size, as the
/// tools' other arrows.
const ARROW_POINTS: f32 = 72.;
/// Smallest Radius the edge point can set: a circle of radius 0 would
/// mean "measure it" (DP-11).
const MIN_RADIUS: f64 = 1e-4;

/// Whether `id` is one of Radial Align's handles.
pub(crate) fn is_radial_handle(id: usize) -> bool {
    (RADIAL_CENTER_HANDLE..=RADIAL_EDGE_HANDLE).contains(&id)
}

/// Whether `id` is one of the centre gizmo's arrows (drawn as arrows in
/// X red, Y green, Z blue).
pub(crate) fn radial_arrow_axis(id: usize) -> Option<usize> {
    (RADIAL_CENTER_ARROW..RADIAL_CENTER_ARROW + 3)
        .contains(&id)
        .then(|| id - RADIAL_CENTER_ARROW)
}

/// The circle in world space: centre, normal, edge point; and the item's
/// world matrix.
struct WorldCircle {
    center: DVec3,
    normal: DVec3,
    edge: DVec3,
    world: glam::DMat4,
}

impl Operandi {
    /// The circle Radial Align draws handles for, from the session's base
    /// mesh and `params`, once a click has placed its centre.
    fn radial_world_circle(&self, params: &Parameters) -> Option<WorldCircle> {
        let l = self.editor.session.live.as_ref()?;
        if l.tool != Tool::RadialAlign {
            return None;
        }
        let center = params.hands_on.radial_center?;
        let item = l.base.active()?;
        let world = l.base.world_matrix(item.id).ok()?;
        let local = world.inverse().transform_point3(center);
        let (edge, normal) =
            radial_edge_handle(&item.mesh, &l.base.selection, &params.radial_align, local)?;
        Some(WorldCircle {
            center,
            normal: world.transform_vector3(normal).normalize_or_zero(),
            edge: world.transform_point3(edge),
            world,
        })
    }

    /// The handles (id, from, to, label): the centre point, its three
    /// arrows and the edge point (drawn from the centre, so the line
    /// joins them). None before the first click.
    pub(super) fn radial_align_handles(&self, r: Rect) -> Vec<(usize, Pos2, Pos2, String)> {
        let Some(l) = self.editor.session.live.as_ref() else {
            return Vec::new();
        };
        let Some(c) = self.radial_world_circle(&l.params) else {
            return Vec::new();
        };
        let Some((center, _)) = self.camera.project(c.center, r) else {
            return Vec::new();
        };
        let mut out = vec![(RADIAL_CENTER_HANDLE, center, center, "Center".to_string())];
        let pixels = ARROW_POINTS * GIZMO_SHARE * self.handle_scale_at(c.center);
        for (axis, name) in ["Center X", "Center Y", "Center Z"].into_iter().enumerate() {
            if let Some((from, arrow)) = self.handle_arrow(c.center, DVec3::AXES[axis], pixels, r) {
                out.push((RADIAL_CENTER_ARROW + axis, from, from + arrow, name.into()));
            }
        }
        if let Some((edge, _)) = self.camera.project(c.edge, r) {
            out.push((RADIAL_EDGE_HANDLE, center, edge, "Radius".into()));
        }
        out
    }

    /// A still left click with Radial Align live: its centre handle goes
    /// where the click lands (on the mesh, else on the work plane).
    pub(super) fn radial_align_click(&mut self, pos: Pos2, r: Rect) {
        let Some(point) = self.click_point(pos, r) else {
            self.status = "The view is edge-on to the work plane; click on the mesh".into();
            return;
        };
        let Some(l) = self.editor.session.live.as_ref() else {
            return;
        };
        let mut params = l.params.clone();
        params.hands_on.radial_center = Some(point);
        self.publish_handle_params(Tool::RadialAlign, params);
    }

    /// One sample of a drag on Radial Align's handle `id`, from the values
    /// at the press (`base`).
    pub(super) fn update_radial_handle(
        &mut self,
        id: usize,
        base: Parameters,
        start: Pos2,
        p: Pos2,
        r: Rect,
    ) {
        let Some(c) = self.radial_world_circle(&base) else {
            return;
        };
        let mut params = base;
        if let Some(axis) = radial_arrow_axis(id) {
            let dir = DVec3::AXES[axis];
            let amount = self
                .camera
                .axis_drag(c.center, dir, start, p, r)
                .unwrap_or(0.);
            params.hands_on.radial_center = Some(c.center + dir * amount);
        } else if let Some(hit) = self.ray_on_plane(p, r, c.center, c.normal) {
            if id == RADIAL_EDGE_HANDLE {
                // The probe: the edge point changes Radius only, measured in
                // the mesh's own space.
                let inverse = c.world.inverse();
                let radius = inverse
                    .transform_point3(hit)
                    .distance(inverse.transform_point3(c.center));
                params.radial_align.radius = radius.max(MIN_RADIUS);
                params.hands_on.radial_handle = hit;
            } else if let Some(from) = self.ray_on_plane(start, r, c.center, c.normal) {
                // Provisional: the centre point slides in the circle's plane.
                params.hands_on.radial_center = Some(c.center + (hit - from));
            }
        }
        self.publish_handle_params(Tool::RadialAlign, params);
    }

    /// Where the pointer's ray at `p` meets the plane through `origin`
    /// with `normal`, or `None` when it runs along the plane.
    fn ray_on_plane(&self, p: Pos2, r: Rect, origin: DVec3, normal: DVec3) -> Option<DVec3> {
        let (eye, direction) = self.camera.ray(p, r);
        let along = direction.dot(normal);
        if along.abs() < 1e-9 {
            return None;
        }
        let t = (origin - eye).dot(normal) / along;
        (t > 0.).then(|| eye + direction * t)
    }
}
