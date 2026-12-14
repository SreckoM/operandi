//! The gizmo's move cross (UIC-328, Jason 2026-12-14): a small cyan 3D
//! cross centred on the transform handle's centre square, on Move,
//! Rotate, Scale and Transform, shown only under the Action Centers whose
//! centre the user can move (Automatic and (none)). Each arm lies along
//! one of the handle's axes, starting just outside the square and
//! sticking out a little both ways; dragging an arm moves the handle
//! itself (the action centre) along that axis, never the geometry. Cyan
//! sets it apart from the rest of the handle (Jason).
//!
//! Grab order (Jason chose 2026-12-14): the centre square keeps its own
//! job (free move, free rotate, uniform scale); the cross's arms come
//! next and win over the inner stretch of the axis lines they lie on; the
//! rest of each axis line and its arrowhead still work the tool.
//!
//! With Snapping on, the centre snaps as it would under the pointer and
//! then stays on the arm's axis (the snap target's spot along it), so the
//! handle can be lined up with a point. Without a target it follows the
//! pointer exactly. Every move is the same `SetActionCenter` every other
//! centre placement uses, so it lasts, resets and undoes exactly like a
//! press-placed centre (UIC-318, UIC-320).
use super::*;

/// The gap between the centre square's grab area and where each arm
/// starts, in pixels: the arms start just outside the square, which keeps
/// its own press.
const ARM_GAP_PIXELS: f32 = 1.;
/// Each arm's length past the square, in pixels at Handle Scale 1, when
/// its axis is seen side-on (UIC-328: "just a tiny bit", but long enough
/// to grab). Arms shorten as their axis turns toward the camera, like the
/// arrows.
const ARM_PIXELS: f32 = 9.;
/// The Move, Rotate and Transform centre square's grab area, half its
/// side (`handle_hit_axes` grabs a 12 px square).
const FREE_SQUARE_REACH: f32 = 6.;
/// An arm whose length on screen is shorter than this points nearly at
/// the camera: it isn't drawn and can't be grabbed.
const SHORTEST_ARM_PIXELS: f32 = 3.;
/// The arms' line width.
const ARM_STROKE: f32 = 2.;
/// How far from an arm a press still grabs it: generous for so small a
/// cross (Jason: easier to grab than the reference).
const ARM_HIT_PIXELS: f32 = 5.;

/// A drag on one arm of the move cross, fixed at the press.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct GripDrag {
    /// The handle axis the arm lies on (0 X, 1 Y, 2 Z).
    pub(crate) axis: usize,
    /// That axis in world space (unit length).
    pub(crate) direction: DVec3,
    /// Where the press was.
    pub(crate) press: Pos2,
    /// The handle's centre at the press.
    pub(crate) from: DVec3,
}

/// One arm on screen, as two pieces either side of the centre square.
struct Arm {
    axis: usize,
    pieces: [[Pos2; 2]; 2],
}

impl Operandi {
    /// The handle's centre and axes when the cross shows: Move, Rotate,
    /// Scale or Transform live in a 3D view with its handles drawn (not
    /// armed, not on a locked item, handles not switched off), under an
    /// Action Center whose press places the centre (Automatic, (none);
    /// UIC-318). Screen keeps its centre on screen and the others put it
    /// by their own rule, so they show no cross.
    fn center_grip_frame(&self, r: Rect) -> Option<(DVec3, [DVec3; 3])> {
        let live = self.editor.session.live.as_ref()?;
        let movable = self.editor.action_context.press()
            == operandi_core::CenterPress::Place { snapped: true };
        let shown = movable
            && matches!(
                live.tool,
                Tool::Move | Tool::Rotate | Tool::Scale | Tool::Transform
            )
            && live.params.uv.is_none()
            && !self.editor.is_armed()
            && !self.handles(r).is_empty();
        if !shown {
            return None;
        }
        let frame = self.transform_handle_frame()?;
        let axes = [0, 1, 2].map(|k| frame.basis.col(k).normalize_or_zero());
        Some((self.transform_handle_center(), axes))
    }

    /// Handle Scale (and A1's zoom) at the handle's centre, as the rest
    /// of the handle is sized.
    fn center_grip_scale(&self) -> f32 {
        self.handle_scale_at(self.transform_handle_center())
    }

    /// The arms on screen, each along its axis as seen at the handle's
    /// centre, foreshortened like the handle's own arrows.
    fn center_grip_arms(&self, r: Rect) -> Vec<Arm> {
        let Some((centre, axes)) = self.center_grip_frame(r) else {
            return Vec::new();
        };
        let first = self.center_square_reach() + ARM_GAP_PIXELS;
        let last = first + ARM_PIXELS * self.center_grip_scale();
        (0..3)
            .filter_map(|axis| {
                let (middle, v) = self.handle_arrow(centre, axes[axis], last, r)?;
                let start = v * (first / last);
                (v.length() - start.length() >= SHORTEST_ARM_PIXELS).then_some(Arm {
                    axis,
                    pieces: [[middle + start, middle + v], [middle - start, middle - v]],
                })
            })
            .collect()
    }

    /// How far from the centre the centre square (Scale: its centre
    /// circle) grabs, on screen: the arms start past it.
    fn center_square_reach(&self) -> f32 {
        let scale_tool = self
            .editor
            .session
            .live
            .as_ref()
            .is_some_and(|l| l.tool == Tool::Scale);
        if scale_tool {
            self.scale_center_size() / 2. + plane_handles::PLANE_HANDLE_PICK_SLACK
        } else {
            let drawn = self.handle_preferences.plane_point_size() * self.handle_zoom.get() / 2.;
            drawn.max(FREE_SQUARE_REACH)
        }
    }

    /// The arm under `pos`, if any: the nearest within reach.
    pub(crate) fn center_grip_hit(&self, pos: Pos2, r: Rect) -> Option<usize> {
        let reach = ARM_HIT_PIXELS * self.center_grip_scale();
        self.center_grip_arms(r)
            .into_iter()
            .map(|arm| {
                let d = arm
                    .pieces
                    .iter()
                    .map(|[a, b]| input::segment_distance(pos, *a, *b))
                    .fold(f32::INFINITY, f32::min);
                (d, arm.axis)
            })
            .filter(|&(d, _)| d <= reach)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, axis)| axis)
    }

    /// The arm being dragged, if the cross is.
    fn center_grip_dragged(&self) -> Option<usize> {
        match self.navigation.as_ref()?.kind {
            input::GestureKind::CenterGrip(drag) => Some(drag.axis),
            _ => None,
        }
    }

    /// Draws the cross, the arm under the pointer (or being dragged) in
    /// the active handle colour. Returns its tooltip (UIC-05) when the
    /// pointer is on an arm.
    pub(super) fn draw_center_grip(
        &self,
        painter: &Painter,
        r: Rect,
        hover: Option<Pos2>,
    ) -> Option<String> {
        let dragged = self.center_grip_dragged();
        let hovered = hover.and_then(|p| self.center_grip_hit(p, r));
        let hot = dragged.or(hovered);
        for arm in self.center_grip_arms(r) {
            let colour = if hot == Some(arm.axis) {
                palette::handle_active()
            } else {
                theme::cyan()
            };
            for piece in arm.pieces {
                painter.line_segment(piece, Stroke::new(ARM_STROKE, colour));
            }
        }
        let axis = hovered.filter(|_| dragged.is_none())?;
        Some(format!(
            "Drag to move the handle itself along {}; the model stays put",
            ["X", "Y", "Z"][axis]
        ))
    }

    /// A press on arm `axis`: what was done before it is kept as its own
    /// step (as a press-placed centre does), then the drag begins.
    pub(super) fn begin_center_grip(
        &mut self,
        axis: usize,
        pos: Pos2,
        r: Rect,
    ) -> input::GestureKind {
        if let Some(l) = self.editor.session.live.as_ref().filter(|l| l.applied) {
            let tool = l.tool;
            self.run(Command::Drop);
            self.activate(tool);
        }
        let Some((from, axes)) = self.center_grip_frame(r) else {
            return input::GestureKind::Blocked;
        };
        // One snap search for the whole drag, built at the press.
        self.snap_session = Default::default();
        input::GestureKind::CenterGrip(GripDrag {
            axis,
            direction: axes[axis],
            press: pos,
            from,
        })
    }

    /// The pointer moved to `pos` while an arm is dragged.
    pub(super) fn center_grip_move(&mut self, drag: GripDrag, pos: Pos2, r: Rect) {
        let Some(point) = self.center_grip_point(drag, pos, r) else {
            return;
        };
        if self.run_ok(Command::SetActionCenter(point)) {
            self.placed_status();
        }
    }

    /// Where the centre goes with the pointer at `pos`: along the axis by
    /// the pointer's movement along the arm on screen, or, with a snap
    /// target, to that target's spot along the axis.
    fn center_grip_point(&mut self, drag: GripDrag, pos: Pos2, r: Rect) -> Option<DVec3> {
        let (per_unit, end_on) = self.axis_per_unit(drag.from, drag.direction, r)?;
        if end_on {
            return None;
        }
        let moved = pos - drag.press;
        let along = moved.dot(per_unit) / per_unit.length_sq();
        let point = drag.from + drag.direction * f64::from(along);
        // The centre square sits where the pointer has taken it on screen.
        let centre_on_screen = self.camera.project(drag.from, r)?.0 + moved;
        let point = match self.snap_dragged_center(point, centre_on_screen, r) {
            Some(target) => drag.from + drag.direction * (target - drag.from).dot(drag.direction),
            None => point,
        };
        point.is_finite().then_some(point)
    }

    /// The release: the centre stays where it is; the snap search and its
    /// markers go.
    pub(super) fn end_center_grip(&mut self, drag: GripDrag, pos: Pos2, r: Rect) {
        self.center_grip_move(drag, pos, r);
        self.end_center_drag();
    }
}

impl Operandi {
    /// Whether a press at `pos` lands on the centre square, which keeps
    /// its own job over the cross (free move, free rotate, uniform scale).
    pub(crate) fn free_handle_hit(&self, pos: Pos2, r: Rect) -> bool {
        matches!(
            self.handle_hit(pos, r),
            Some(FREE_HANDLE | SCALE_UNIFORM_HANDLE)
        )
    }
}
