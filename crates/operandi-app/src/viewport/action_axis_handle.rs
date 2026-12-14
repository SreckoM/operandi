//! Automatic's axis handle in the 3D view (spec ac-axis-fields-2026-12-12,
//! AAX-08/10/11/12; issue #1166): drawn from the action centre when the
//! Action Axis Handle setting is Single or Two, and dragged to turn the
//! frame every transform tool reads.
//!
//! Look (AAX-08): thin light-blue lines from the centre, each ending in a
//! small cyan square that turns the rollover colour under the pointer;
//! fixed size on screen. Single: one line along the negative main axis.
//! Two: one along each of the other two axes. Sizes are provisional
//! (AAX-Q5).
//!
//! Drag (AAX-10/11/12): the square follows the pointer across the plane
//! through the square square-on to the view. Single turns the whole frame
//! so the main axis points from the square through the centre; Two spins
//! the frame about the main axis only. No snapping. Not an undo step
//! (AAX-15, Jason 2026-12-12).
use super::*;
use glam::DMat3;
use operandi_core::PickedFrame;
use operandi_core::auto_axis::{spin_about_main, turn_main};

/// AAX-Q5 (provisional, research suggestion): the line's length on
/// screen, in pixels.
const LINE_PIXELS: f64 = 60.;
/// AAX-Q5 (provisional): the square's side, in pixels. 10 rather than
/// research's 8 so testers find it (PF-05, provisional).
const SQUARE_PIXELS: f32 = 10.;
/// The line's width, in pixels ("thin", AAX-08; 2 rather than 1.5 so it
/// reads over a shaded mesh, PF-05, provisional).
const LINE_WIDTH: f32 = 2.;
/// PF-05 (provisional): a dark rim round each square, so the cyan reads
/// over light and cyan surfaces alike.
const SQUARE_RIM: Stroke = Stroke {
    width: 1.,
    color: Color32::from_rgb(20, 24, 30),
};
/// AAX-08's light blue for the line (sRGB).
const LINE_COLOUR: Color32 = Color32::from_rgb(140, 190, 255);

/// One square of the axis handle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct AxisSquare {
    /// The frame axis the line stands for (0 X, 1 Y, 2 Z).
    pub(crate) axis: usize,
    /// The square's world position.
    pub(crate) at: DVec3,
}

impl Operandi {
    /// The live action centre and frame when the axis handle shows:
    /// Automatic's axes, a Handle setting other than None, a tool with an
    /// action frame, in the 3D view.
    fn axis_handle_frame(&self) -> Option<operandi_core::ActionFrame> {
        let live = self.editor.session.live.as_ref()?;
        (self.editor.has_action_axis()
            && live.params.uv.is_none()
            && live.tool != Tool::Bend
            && !self.editor.is_armed())
        .then_some(live.action_frame)
        .flatten()
    }

    /// The handle's squares, in world space (AAX-08).
    pub(crate) fn axis_handle_squares(&self, r: Rect) -> Vec<AxisSquare> {
        let Some(frame) = self.axis_handle_frame() else {
            return Vec::new();
        };
        let Some(mpp) = self.camera.metres_per_pixel(frame.center, r) else {
            return Vec::new();
        };
        self.editor
            .auto_axis
            .handle_lines(frame.basis)
            .into_iter()
            .map(|(axis, dir)| AxisSquare {
                axis,
                at: frame.center + dir.normalize_or_zero() * LINE_PIXELS * mpp,
            })
            .collect()
    }

    /// The square under `pos`, if any.
    pub(crate) fn axis_handle_hit(&self, pos: Pos2, r: Rect) -> Option<AxisSquare> {
        let reach = self.handle_preferences.small_point_hit / 2.;
        self.axis_handle_squares(r)
            .into_iter()
            .filter_map(|s| Some((s, self.camera.project(s.at, r)?.0.distance(pos))))
            .filter(|&(_, d)| d <= reach)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(s, _)| s)
    }

    /// Draws the handle (AAX-08), the square under `hover` in the
    /// rollover colour.
    pub(super) fn draw_axis_handle(&self, painter: &Painter, r: Rect, hover: Option<Pos2>) {
        let Some(frame) = self.axis_handle_frame() else {
            return;
        };
        let Some((centre, _)) = self.camera.project(frame.center, r) else {
            return;
        };
        let hot = hover.and_then(|p| self.axis_handle_hit(p, r));
        for square in self.axis_handle_squares(r) {
            let Some((end, _)) = self.camera.project(square.at, r) else {
                continue;
            };
            painter.line_segment([centre, end], Stroke::new(LINE_WIDTH, LINE_COLOUR));
            let fill = if hot == Some(square) {
                palette::rollover()
            } else {
                theme::cyan()
            };
            let square = Rect::from_center_size(end, Vec2::splat(SQUARE_PIXELS));
            painter.rect_filled(square, 0., fill);
            painter.rect_stroke(square, 0., SQUARE_RIM, egui::StrokeKind::Outside);
        }
    }

    /// One step of a drag on `square` from the press: the frame at the
    /// press, `base`, turned toward where the pointer is now (AAX-10/11).
    pub(super) fn drag_axis_handle(&mut self, square: AxisSquare, base: DMat3, pos: Pos2, r: Rect) {
        let Some(frame) = self.axis_handle_frame() else {
            return;
        };
        let Some(toward) = self.axis_handle_toward(square.at, pos, r) else {
            return;
        };
        let toward = toward - frame.center;
        let main = usize::from(self.editor.auto_axis.main.min(2));
        let turned = match self.editor.auto_axis.handle {
            operandi_core::auto_axis::AxisHandle::Single => turn_main(base, main, toward),
            operandi_core::auto_axis::AxisHandle::Two => {
                spin_about_main(base, main, square.axis, toward)
            }
            operandi_core::auto_axis::AxisHandle::None => None,
        };
        if let Some(turned) = turned {
            self.run(Command::TurnActionAxis(PickedFrame::from_basis(turned)));
        }
    }

    /// Where the pointer at `pos` lands on the plane through `at` square
    /// to the view (world).
    fn axis_handle_toward(&self, at: DVec3, pos: Pos2, r: Rect) -> Option<DVec3> {
        let (_, _, _, forward) = self.camera.basis();
        let (origin, direction) = self.camera.ray(pos, r);
        let along = direction.dot(forward);
        (along.abs() > f64::EPSILON)
            .then(|| origin + direction * ((at - origin).dot(forward) / along))
            .filter(|p| p.is_finite())
    }
}
