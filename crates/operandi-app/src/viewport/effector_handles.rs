//! Move, rotate and scale handles for a picked Transform Effector step
//! (Jason, 2026-12-16: "if I have the transform effector selected and I
//! press the R key I should get a scale widget in the viewport").
//!
//! The reference's effector is an item placed in the scene; moving,
//! turning or scaling it deforms the mesh (DVM-01..03, deformers spec
//! 2026-12-11). Operandi's Transform Effector is still a Mesh Stack step
//! whose Position, Rotation and Scale say where the effector is, so these
//! handles stand in for the item's: with the step picked, W, E and R show
//! a Move, Rotate or Scale handle at the effector (Center + Position),
//! and dragging one edits those values live, one undo step per drag
//! (SAFE-13). Space, Q or Esc put the handles away; picking anything else
//! does too.
//!
//! The handles use the transform tools' look (UIC section 7): axis colours,
//! arrows for Move, rings for Rotate, square ends and plane squares for
//! Scale. Move and Rotate follow the mesh's axes; Scale follows the
//! effector's turn, since its Scale is applied before its Rotation.
//!
//! Provisional (docs/SPECIFICATION_QUESTIONS.md, TEH-Q1): the effector as
//! its own item in the Items list (DVM-01, DVM-14) is not built.
use super::*;
use crate::viewport::meshop_handles::{OpGrab, OpHandle};
use glam::{DQuat, EulerRot};
use operandi_core::mesh_stack_editor::OpRef;
use operandi_core::meshop_transform_effector::TRANSFORM_EFFECTOR_ID;

/// Which handles the picked effector shows, set by W, E or R.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum EffectorTool {
    Move,
    Rotate,
    Scale,
}

/// One handle of the picked Transform Effector.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum EffectorHandle {
    /// The effector's place: moves it freely in the view (Scale: scales
    /// it evenly).
    Centre,
    /// Moves it along one axis.
    Move(usize),
    /// Moves it in the plane facing one axis.
    Plane(usize),
    /// Turns it about one axis.
    Ring(usize),
    /// Scales it along one of its axes.
    Scale(usize),
    /// Scales it in the plane facing one of its axes.
    ScalePlane(usize),
}

/// A Transform Effector step's values, in its mesh's space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Effector {
    centre: DVec3,
    pos: DVec3,
    /// Radians, applied X, then Y, then Z (meshop_transform_effector.rs).
    rot: DVec3,
    scale: DVec3,
}
impl Effector {
    pub(crate) fn of(values: &serde_json::Value) -> Option<Self> {
        let v = |prefix: &str| {
            let c = |a: &str| values.get(format!("{prefix}{a}"))?.as_f64();
            Some(DVec3::new(c("X")?, c("Y")?, c("Z")?))
        };
        Some(Self {
            centre: v("center")?,
            pos: v("pos")?,
            rot: v("rot")?,
            scale: v("scl")?,
        })
    }
    /// Where the effector is: its rest place (Center) moved by Position.
    fn at(&self) -> DVec3 {
        self.centre + self.pos
    }
    fn turn(&self) -> DQuat {
        DQuat::from_euler(EulerRot::ZYX, self.rot.z, self.rot.y, self.rot.x)
    }
}

const AXES: [&str; 3] = ["X", "Y", "Z"];
/// The handles' length on screen, as the tool's Move handles.
const HANDLE_PIXELS: f64 = 72.;
/// Where a plane square sits, as a share of the handle length (as the
/// primitive ops' plane squares).
const PLANE_SHARE: f64 = 0.3;
/// Straight pieces drawn per rotation ring.
const RING_SEGMENTS: usize = 64;

/// The changes that write `v` under `prefix` (`posX`, `posY`, `posZ` ...).
fn put(changes: &mut serde_json::Map<String, serde_json::Value>, prefix: &str, v: DVec3) {
    for (a, name) in AXES.iter().enumerate() {
        changes.insert(format!("{prefix}{name}"), v[a].into());
    }
}

/// The signed angle from `a` to `b` about `c`, counter-clockwise on screen.
fn screen_turn(c: Pos2, a: Pos2, b: Pos2) -> f64 {
    let angle = |p: Pos2| f64::from(-(p.y - c.y)).atan2(f64::from(p.x - c.x));
    let mut d = angle(b) - angle(a);
    while d > std::f64::consts::PI {
        d -= std::f64::consts::TAU;
    }
    while d < -std::f64::consts::PI {
        d += std::f64::consts::TAU;
    }
    d
}

/// How far `p` is from the screen segment `a`-`b`.
fn segment_distance(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let ab = b - a;
    let t = if ab.length_sq() > 0. {
        ((p - a).dot(ab) / ab.length_sq()).clamp(0., 1.)
    } else {
        0.
    };
    p.distance(a + ab * t)
}

impl Operandi {
    /// Whether `op` (as picked) is a Transform Effector step.
    pub(crate) fn is_effector_step(&self, op: OpRef) -> bool {
        self.editor
            .scene
            .item(op.item)
            .and_then(|i| i.mesh_stack.as_ref())
            .and_then(|s| s.ops.iter().find(|o| o.id == op.op))
            .and_then(|o| o.kind.def())
            .is_some_and(|d| d.id() == TRANSFORM_EFFECTOR_ID)
    }

    /// The picked Transform Effector step and its values, when no tool is
    /// on.
    fn picked_effector(&self) -> Option<(OpRef, Effector)> {
        let (op, values) = self.selected_primitive_op()?;
        self.is_effector_step(op).then_some(())?;
        Some((op, Effector::of(&values)?))
    }

    /// The handles the picked effector shows: W, E or R's, while that
    /// step stays picked.
    pub(crate) fn effector_tool(&self) -> Option<EffectorTool> {
        let (op, tool) = self.effector_tool?;
        let (picked, _) = self.picked_effector()?;
        (picked == op).then_some(tool)
    }

    /// W, E or R (or their menu entries and buttons) with a Transform
    /// Effector step picked and no tool on: show that handle on the
    /// effector instead of starting the tool on the mesh. True when it
    /// did. Drop and Cancel (Space, Q, Esc) put the handles away.
    pub(crate) fn effector_command(&mut self, c: &Command) -> bool {
        let tool = match c {
            Command::Activate(Tool::Move) => EffectorTool::Move,
            Command::Activate(Tool::Rotate) => EffectorTool::Rotate,
            Command::Activate(Tool::Scale) => EffectorTool::Scale,
            Command::Drop | Command::Cancel if self.effector_tool().is_some() => {
                self.effector_tool = None;
                self.status = "Ready".into();
                return true;
            }
            _ => return false,
        };
        let Some((op, _)) = self.picked_effector() else {
            return false;
        };
        self.effector_tool = Some((op, tool));
        let what = match tool {
            EffectorTool::Move => "move",
            EffectorTool::Rotate => "turn",
            EffectorTool::Scale => "scale",
        };
        self.status =
            format!("Transform Effector: drag a handle to {what} it · Space puts it away");
        true
    }

    /// The picked effector's handles in world space, its place first.
    pub(crate) fn effector_handles(&self, r: Rect) -> Vec<(DVec3, EffectorHandle)> {
        let Some((op, e)) = self.picked_effector() else {
            return Vec::new();
        };
        let Ok(world) = self.editor.scene.world_matrix(op.item) else {
            return Vec::new();
        };
        let at = world.transform_point3(e.at());
        let mut out = vec![(at, EffectorHandle::Centre)];
        let Some(mpp) = self.camera.metres_per_pixel(at, r) else {
            return out;
        };
        let len = HANDLE_PIXELS * mpp * self.handle_scale_at(at) as f64;
        let mesh_axis = |a: usize| world.transform_vector3(DVec3::AXES[a]).normalize_or_zero();
        let own_axis = |a: usize| {
            world
                .transform_vector3(e.turn() * DVec3::AXES[a])
                .normalize_or_zero()
        };
        let plane = |n: usize, axis: &dyn Fn(usize) -> DVec3| {
            let (u, v) = ((n + 1) % 3, (n + 2) % 3);
            at + (axis(u) + axis(v)) * len * PLANE_SHARE
        };
        match self.effector_tool() {
            None => {}
            Some(EffectorTool::Move) => {
                out.extend((0..3).map(|a| (at + mesh_axis(a) * len, EffectorHandle::Move(a))));
                out.extend((0..3).map(|n| (plane(n, &mesh_axis), EffectorHandle::Plane(n))));
            }
            Some(EffectorTool::Rotate) => {
                // A ring's handle point is where it is nearest the viewer's
                // right; the ring itself is drawn and hit in full.
                out.extend((0..3).map(|a| (at, EffectorHandle::Ring(a))));
            }
            Some(EffectorTool::Scale) => {
                out.extend((0..3).map(|a| (at + own_axis(a) * len, EffectorHandle::Scale(a))));
                out.extend((0..3).map(|n| (plane(n, &own_axis), EffectorHandle::ScalePlane(n))));
            }
        }
        out
    }

    /// Ring `axis` of the effector at `at` (world), as screen points.
    fn effector_ring(&self, op: OpRef, at: DVec3, axis: usize, r: Rect) -> Vec<Pos2> {
        let Ok(world) = self.editor.scene.world_matrix(op.item) else {
            return Vec::new();
        };
        let Some(mpp) = self.camera.metres_per_pixel(at, r) else {
            return Vec::new();
        };
        let radius = HANDLE_PIXELS * mpp * self.handle_scale_at(at) as f64;
        let dir = |a: usize| world.transform_vector3(DVec3::AXES[a]).normalize_or_zero();
        let (u, v) = (dir((axis + 1) % 3), dir((axis + 2) % 3));
        (0..=RING_SEGMENTS)
            .filter_map(|i| {
                let t = i as f64 / RING_SEGMENTS as f64 * std::f64::consts::TAU;
                let p = at + (u * t.cos() + v * t.sin()) * radius;
                self.camera.project(p, r).map(|(q, _)| q)
            })
            .collect()
    }

    /// UIC-76: the effector's handle under `pos` claims the press.
    pub(crate) fn effector_handle_hit(&self, pos: Pos2, r: Rect) -> Option<OpGrab> {
        let (op, values) = self.selected_primitive_op()?;
        if !self.is_effector_step(op) {
            return None;
        }
        let reach = self.handle_preferences.small_point_hit;
        let handles = self.effector_handles(r);
        let &(at, _) = handles.first()?;
        let c = self.camera.project(at, r)?.0;
        // (on a line?, distance): a point target (the centre, a tip, a
        // square) beats an arrow's shaft or a ring within reach, so the
        // shafts meeting at the centre don't take it (as the tool's
        // handles, meshop_handles.rs).
        let distance = |p: DVec3, h: EffectorHandle| -> Option<(bool, f32)> {
            let q = self.camera.project(p, r)?.0;
            let tip = q.distance(pos);
            Some(match h {
                EffectorHandle::Move(_) | EffectorHandle::Scale(_) if tip > reach => {
                    (true, segment_distance(pos, c, q))
                }
                EffectorHandle::Ring(a) => (
                    true,
                    self.effector_ring(op, at, a, r)
                        .windows(2)
                        .map(|w| segment_distance(pos, w[0], w[1]))
                        .fold(f32::INFINITY, f32::min),
                ),
                _ => (false, tip),
            })
        };
        let handle = handles
            .iter()
            .filter_map(|&(p, h)| Some((distance(p, h)?, h)))
            .filter(|&((_, d), _)| d <= reach)
            .min_by(|a, b| a.0.0.cmp(&b.0.0).then(a.0.1.total_cmp(&b.0.1)))?
            .1;
        Some(OpGrab {
            op,
            handle: OpHandle::Effector(handle),
            start: values,
            gesture: crate::colour_field::next_gesture(),
            falloff: None,
        })
    }

    /// A drag on effector handle `h` from `from` to `to`: the step's
    /// values from the press, changed. One undo step per drag.
    pub(crate) fn drag_effector_handle(
        &mut self,
        grab: &OpGrab,
        h: EffectorHandle,
        from: Pos2,
        to: Pos2,
        r: Rect,
    ) {
        let Some(e) = Effector::of(&grab.start) else {
            return;
        };
        let Some(changes) = self.effector_changes(grab.op, e, h, from, to, r) else {
            return;
        };
        let previous = self.editor.history.undo_fold.replace(grab.gesture);
        self.run(Command::MeshOpSet {
            op: grab.op,
            values: changes,
        });
        self.editor.history.undo_fold = previous;
    }

    /// The values a drag on `h` writes, worked out from the effector `e`
    /// as it was at the press.
    fn effector_changes(
        &self,
        op: OpRef,
        e: Effector,
        h: EffectorHandle,
        from: Pos2,
        to: Pos2,
        r: Rect,
    ) -> Option<serde_json::Map<String, serde_json::Value>> {
        let world = self.editor.scene.world_matrix(op.item).ok()?;
        let at = world.transform_point3(e.at());
        let c = self.camera.project(at, r)?.0;
        let d = to - from;
        // The drag in the mesh's space, as the primitive ops' handles.
        let (_, right, up, forward) = self.camera.basis();
        let metres = self.camera.distance / (r.height() as f64 * 0.9);
        let world_delta = (right * d.x as f64 - up * d.y as f64) * metres;
        let delta = world.inverse().transform_vector3(world_delta);
        let mpp = self.camera.metres_per_pixel(at, r)?;
        let len_px = HANDLE_PIXELS * self.handle_scale_at(at) as f64;
        let mut changes = serde_json::Map::new();
        let scaled = |axes: &[usize], factor: f64| {
            let mut s = e.scale;
            for &a in axes {
                s[a] *= factor;
            }
            s
        };
        // How far the pointer went along the screen direction from the
        // effector's place to `p`, in handle lengths.
        let along = |p: DVec3| -> Option<f64> {
            let q = self.camera.project(p, r)?.0;
            let s = q - c;
            (s.length() > 1.).then(|| f64::from(d.dot(s.normalized())) / len_px)
        };
        let own_axis = |a: usize| world.transform_vector3(e.turn() * DVec3::AXES[a]);
        let tool = self.effector_tool();
        match h {
            EffectorHandle::Centre if tool == Some(EffectorTool::Scale) => {
                let factor = 1. + f64::from(d.x) / len_px;
                put(&mut changes, "scl", scaled(&[0, 1, 2], factor));
            }
            EffectorHandle::Centre => put(&mut changes, "pos", e.pos + delta),
            EffectorHandle::Move(a) => {
                let mut m = DVec3::ZERO;
                m[a] = delta[a];
                put(&mut changes, "pos", e.pos + m);
            }
            EffectorHandle::Plane(n) => {
                let mut m = delta;
                m[n] = 0.;
                put(&mut changes, "pos", e.pos + m);
            }
            EffectorHandle::Ring(a) => {
                let axis_world = world.transform_vector3(DVec3::AXES[a]);
                // Counter-clockwise on screen is a positive turn about an
                // axis that points at the viewer.
                let sign = if axis_world.dot(forward) < 0. {
                    1.
                } else {
                    -1.
                };
                let angle = sign * screen_turn(c, from, to);
                let q = DQuat::from_axis_angle(DVec3::AXES[a], angle) * e.turn();
                let (z, y, x) = q.to_euler(EulerRot::ZYX);
                put(&mut changes, "rot", DVec3::new(x, y, z));
            }
            EffectorHandle::Scale(a) => {
                let t = along(at + own_axis(a).normalize_or_zero() * len_px * mpp)?;
                put(&mut changes, "scl", scaled(&[a], 1. + t));
            }
            EffectorHandle::ScalePlane(n) => {
                let (u, v) = ((n + 1) % 3, (n + 2) % 3);
                let diagonal = (own_axis(u).normalize_or_zero() + own_axis(v).normalize_or_zero())
                    * len_px
                    * mpp;
                let t = along(at + diagonal)?;
                put(&mut changes, "scl", scaled(&[u, v], 1. + t));
            }
        }
        changes
            .values()
            .all(|v| v.as_f64().is_some_and(f64::is_finite))
            .then_some(changes)
    }

    /// Draws the picked effector's handles.
    pub(super) fn draw_effector_handles(&self, painter: &egui::Painter, r: Rect) {
        let handles = self.effector_handles(r);
        let Some(&(at, _)) = handles.first() else {
            return;
        };
        let Some((op, _)) = self.picked_effector() else {
            return;
        };
        let Some((c, _)) = self.camera.project(at, r) else {
            return;
        };
        let line = self.handle_preferences.line_width;
        let side = self.handle_preferences.small_point_size() * self.handle_zoom_at(at);
        for &(p, h) in &handles {
            let Some((q, _)) = self.camera.project(p, r) else {
                continue;
            };
            match h {
                EffectorHandle::Centre => {
                    if self.effector_tool() == Some(EffectorTool::Scale) {
                        let rect = Rect::from_center_size(q, vec2(side, side) * 1.2);
                        painter.rect_filled(rect, 0., palette::selection());
                    } else {
                        painter.circle_filled(q, side * 0.6, palette::selection());
                    }
                }
                EffectorHandle::Move(a) => {
                    let color = palette::handles()[a];
                    painter.line_segment([c, q], Stroke::new(line, color));
                    handle_arrow_head(painter, c, q, color);
                }
                EffectorHandle::Plane(n) | EffectorHandle::ScalePlane(n) => {
                    let color = palette::handles()[n].gamma_multiply(0.7);
                    let rect = Rect::from_center_size(q, vec2(side, side) * 1.2);
                    painter.rect_filled(rect, 0., color);
                }
                EffectorHandle::Ring(a) => {
                    let ring = self.effector_ring(op, at, a, r);
                    let color = palette::handles()[a];
                    painter.add(egui::Shape::line(ring, Stroke::new(line, color)));
                }
                EffectorHandle::Scale(a) => {
                    let color = palette::handles()[a];
                    painter.line_segment([c, q], Stroke::new(line, color));
                    painter.rect_filled(Rect::from_center_size(q, vec2(side, side)), 0., color);
                }
            }
        }
    }
}
