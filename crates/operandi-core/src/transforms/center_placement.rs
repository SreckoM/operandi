//! The placement press (AC rule sheet, C-AUTO's and C-SCREEN's "Viewport
//! press off the handle"; AC rewrite step 7). One rule for the left press
//! and the right press (UIC-320):
//!
//! - the press ray meets the work plane the view draws on; the two
//!   coordinates in the plane come from the hit and the third from a
//!   reference centre ([`PressView::point`]);
//! - RBQ-1: that reference is the centre in force in a Perspective view,
//!   and the selection's own centre (C-AUTO before any press) in a view
//!   without perspective ([`PressView::depth_from`]);
//! - RBQ-2: in a Perspective view Automatic's main axis becomes the axis
//!   of its frame that points most along the view
//!   ([`PressView::main_axis`], ACR-Q46);
//! - RBQ-3: Automatic's placed centre is stored on a 5 mm step unless a
//!   snap put it somewhere; Screen's is exact
//!   ([`ActionContext::stored_press`], ACR-Q47).
use crate::{ActionContext, AxisOrientation, CenterMode, Result};
use glam::{DMat3, DVec3};

/// RBQ-3: the step C-AUTO's placed centres are stored on, in metres along
/// each world axis (5 mm; the step-7 brief, 2026-12-05).
pub const PLACED_CENTRE_STEP: f64 = 0.005;

/// How far a press ray must run along a direction to meet a plane square
/// to it; below this the plane is seen edge-on.
const EDGE_ON: f64 = 1e-9;

/// The names of a frame's axes, by index.
pub const AXIS_NAMES: [&str; 3] = ["X", "Y", "Z"];

/// The view a placement press was made in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PressView {
    /// The press ray: where it starts and its unit direction.
    pub origin: DVec3,
    pub direction: DVec3,
    /// The view direction, into the screen.
    pub forward: DVec3,
    /// A view without perspective: Top, Front, Right and their opposites,
    /// and the free Orthographic view.
    pub orthographic: bool,
}

/// The work plane a view draws on: square to world axis `normal` (0 X,
/// 1 Y, 2 Z), at `height` along it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PressPlane {
    pub normal: usize,
    pub height: f64,
}

impl PressView {
    /// RBQ-1: the centre a placed centre keeps its depth from. In a view
    /// without perspective that is `selection`, the selection's own centre
    /// (where C-AUTO puts it before any press), so a centre that was
    /// placed or snapped off in depth comes back to the selection's depth.
    /// In a Perspective view it is `current`, the centre in force, as the
    /// rule sheet has it.
    pub fn depth_from(&self, selection: DVec3, current: DVec3) -> DVec3 {
        if self.orthographic {
            selection
        } else {
            current
        }
    }

    /// Where the press puts the centre, before any snap or step: the ray's
    /// hit on `plane`, with the coordinate square to the plane taken from
    /// `depth_from`. A press that never meets the plane (seen edge-on, or
    /// behind the view) lands at `depth_from`'s own depth along the view
    /// instead. `None` when it meets neither.
    pub fn point(&self, plane: PressPlane, depth_from: DVec3) -> Option<DVec3> {
        let normal = plane.normal.min(2);
        let along = self.direction[normal];
        let hit = (along.abs() > EDGE_ON)
            .then(|| (plane.height - self.origin[normal]) / along)
            .filter(|t| t.is_finite() && *t > 0.)
            .map(|t| self.origin + self.direction * t);
        match hit {
            Some(mut hit) => {
                hit[normal] = depth_from[normal];
                Some(hit)
            }
            None => {
                let along = self.direction.dot(self.forward);
                (along.abs() >= EDGE_ON).then(|| {
                    self.origin
                        + self.direction * ((depth_from - self.origin).dot(self.forward) / along)
                })
            }
        }
    }

    /// RBQ-2: the main axis a press in this view gives Automatic: of the
    /// three `axes` of its frame (the work plane's axes, the World's while
    /// the work plane is on the ground), the one that points most along
    /// the view, either way. A tie goes to the earlier of X, Y, Z.
    /// `None` in a view without perspective, where the press leaves the
    /// main axis as it is.
    pub fn main_axis(&self, axes: DMat3) -> Option<usize> {
        if self.orthographic {
            return None;
        }
        let along = |axis: usize| axes.col(axis).dot(self.forward).abs();
        let mut best = 0;
        for axis in 1..3 {
            if along(axis) > along(best) {
                best = axis;
            }
        }
        along(best).is_finite().then_some(best)
    }
}

/// `point` on the step placed centres are stored on (RBQ-3): each world
/// coordinate goes to the nearest multiple of [`PLACED_CENTRE_STEP`].
pub fn on_placed_step(point: DVec3) -> DVec3 {
    (point / PLACED_CENTRE_STEP).round() * PLACED_CENTRE_STEP
}

impl ActionContext {
    /// RBQ-3: the centre a placement press stores. A real snap hit
    /// (`snap`) wins and is kept exactly as it is (ACR-Q47, provisional);
    /// otherwise C-AUTO's centre (Automatic and None) goes onto the 5 mm
    /// step, and Screen's stays exactly where the press landed.
    pub fn stored_press(self, point: DVec3, snap: Option<DVec3>) -> DVec3 {
        match (snap, self.center) {
            (Some(hit), _) => hit,
            (None, CenterMode::Automatic | CenterMode::None) => on_placed_step(point),
            (None, _) => point,
        }
    }

    /// Whether this Action Center has a main axis for a press to set
    /// (RBQ-2): Automatic with its own axes (A-AUTO). None's axes are the
    /// same frame without the choice (A-NONE).
    pub fn has_main_axis(self) -> bool {
        self.center == CenterMode::Automatic && self.axis == AxisOrientation::World
    }
}

impl crate::Editor {
    /// Where C-AUTO puts the live tool's centre before any press: the
    /// middle of the box round what the tool moves as it is now (each
    /// item's own pivot in Item mode; the + half under Symmetry, S-01).
    /// The placement press keeps its depth from it in a view without
    /// perspective (RBQ-1). `None` without a live tool or when the
    /// selection gives no centre.
    pub fn selection_centre(&self) -> Option<DVec3> {
        let live = self.session.live.as_ref()?;
        let scene = self.component_pivot_scene(&self.scene, live.tool);
        let request = crate::pivot_service::PivotRequest {
            context: ActionContext {
                center: CenterMode::Automatic,
                axis: self.action_context.axis,
            },
            ..self.pivot_request(&scene, live.tool)
        };
        request.frame().ok().map(|frame| frame.center)
    }

    /// Automatic's main axis as the last placement press set it (RBQ-2):
    /// 0 X, 1 Y, 2 Z of the handle's frame. `None` until a press in a
    /// Perspective view sets it, and under every other Action Center. It
    /// lasts as long as the placed centre does.
    pub fn main_axis(&self) -> Option<usize> {
        let live = self.session.live.as_ref()?;
        self.action_context
            .has_main_axis()
            .then_some(live.main_axis?)
            .map(usize::from)
    }

    /// `Command::SetActionMainAxis`: Automatic's main axis becomes `axis`
    /// for the live transform tool.
    pub(crate) fn set_main_axis(&mut self, axis: u8) -> Result<()> {
        if axis > 2 {
            return Err("The main axis must be 0 (X), 1 (Y) or 2 (Z)".into());
        }
        if !self.action_context.has_main_axis() {
            return Err("Only the Automatic Action Center has a main axis".into());
        }
        let live = self
            .session
            .live
            .as_mut()
            .filter(|live| live.action_frame.is_some())
            .ok_or("No active transform tool")?;
        live.main_axis = Some(axis);
        // ACR-Q46 reading (a): the press sets the X / Y / Z choice (AAX).
        self.auto_axis.main = axis;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::dvec3;

    const GROUND: PressPlane = PressPlane {
        normal: 1,
        height: 0.,
    };

    fn looking(origin: DVec3, direction: DVec3, orthographic: bool) -> PressView {
        PressView {
            origin,
            direction: direction.normalize(),
            forward: direction.normalize(),
            orthographic,
        }
    }

    #[test]
    fn the_hit_gives_the_plane_coordinates_and_the_reference_the_third() {
        let view = looking(dvec3(3., 10., -2.), dvec3(0., -1., 0.), true);
        assert_eq!(
            view.point(GROUND, dvec3(7., 4., 7.)),
            Some(dvec3(3., 4., -2.))
        );
    }

    #[test]
    fn a_press_along_the_plane_lands_at_the_references_depth() {
        // A Front view: the ground is seen edge-on.
        let view = looking(dvec3(3., 2., 10.), dvec3(0., 0., -1.), true);
        assert_eq!(
            view.point(GROUND, dvec3(7., 7., 1.5)),
            Some(dvec3(3., 2., 1.5))
        );
    }

    #[test]
    fn the_step_is_five_millimetres_on_every_axis() {
        let stored = on_placed_step(dvec3(1.2345, -0.0024, 0.0026));
        assert!(
            stored.abs_diff_eq(dvec3(1.235, 0., 0.005), 1e-12),
            "{stored}"
        );
    }
}
