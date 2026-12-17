//! Screen-space Center and Pivot markers (CP-11/12, UIC-01).
use super::*;

const MARKER_RADIUS: f32 = 5.;
const MARKER_PICK_RADIUS: f32 = 10.;
const MARKER_STROKE: f32 = 1.5;

impl Operandi {
    fn item_frame_markers<'a>(
        &'a self,
        scene: &'a operandi_core::Scene,
        r: Rect,
    ) -> impl Iterator<Item = (u64, Pos2, f64)> + 'a {
        let mode = scene.selection.mode;
        scene.items.iter().filter_map(move |item| {
            if !mode.edits_item_frame() || !scene.shows(item) || item.environment.is_some() {
                return None;
            }
            let frame = scene.item_frame(item.id, mode).ok()?;
            let (point, depth) = self.camera.project(frame.w_axis.truncate(), r)?;
            r.contains(point).then_some((item.id, point, depth))
        })
    }

    pub(super) fn pick_item_frame_marker(&self, point: Pos2, r: Rect) -> Option<u64> {
        let scene = self
            .editor
            .before_replicators(operandi_core::evaluate::Purpose::Pick);
        self.pick_item_frame_marker_on(&scene, point, r)
    }

    fn pick_item_frame_marker_on(
        &self,
        scene: &operandi_core::Scene,
        point: Pos2,
        r: Rect,
    ) -> Option<u64> {
        self.item_frame_markers(scene, r)
            .filter(|&(id, at, _)| {
                point.distance(at) <= MARKER_PICK_RADIUS
                    && scene
                        .item(id)
                        .is_some_and(|item| item.is_viewport_selectable())
            })
            .min_by(|a, b| {
                point
                    .distance_sq(a.1)
                    .total_cmp(&point.distance_sq(b.1))
                    .then_with(|| a.2.total_cmp(&b.2))
            })
            .map(|(id, _, _)| id)
    }

    pub(super) fn draw_item_frame_markers(&self, painter: &Painter, r: Rect, hover: Option<Pos2>) {
        if !self.editor.scene.selection.mode.edits_item_frame() || self.playblasting() {
            return;
        }
        let scene = self
            .editor
            .before_replicators(operandi_core::evaluate::Purpose::Pick);
        let hovered = hover
            .filter(|_| self.editor.session.live.is_none())
            .and_then(|p| self.pick_item_frame_marker_on(&scene, p, r));
        let selected: std::collections::BTreeSet<_> = scene.selected_items().into_iter().collect();
        for (id, point, _) in self.item_frame_markers(&scene, r) {
            let color = if selected.contains(&id) || hovered == Some(id) {
                theme::chrome::active()
            } else {
                theme::text()
            };
            let stroke = Stroke::new(MARKER_STROKE, color);
            if scene.selection.mode == Mode::Pivot {
                if let Ok(center) = scene.item_frame(id, Mode::Center)
                    && let Some((at, _)) = self.camera.project(center.w_axis.truncate(), r)
                {
                    painter.line_segment([at, point], stroke);
                }
                let offsets = [
                    vec2(0., -MARKER_RADIUS),
                    vec2(MARKER_RADIUS, 0.),
                    vec2(0., MARKER_RADIUS),
                    vec2(-MARKER_RADIUS, 0.),
                ];
                painter.add(Shape::closed_line(
                    offsets.map(|offset| point + offset).to_vec(),
                    stroke,
                ));
            } else {
                painter.circle_stroke(point, MARKER_RADIUS, stroke);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn center_and_pivot_markers_pick_items_and_setup_opens_the_shared_dialog() {
        let mut app = Operandi::empty();
        app.run(Command::NewMesh);
        let id = app.editor.scene.active().unwrap().id;
        app.execute("Center");
        assert_eq!(
            app.editor.scene.selection.mode,
            Mode::Center,
            "{}",
            app.status
        );
        let r = Rect::from_min_size(Pos2::ZERO, vec2(640., 480.));
        let p = app.camera.project(DVec3::ZERO, r).unwrap().0;
        assert_eq!(app.pick_item_frame_marker(p, r), Some(id));
        assert_eq!(app.pick_component(p, r), Some((id, Component::Item)));
        app.execute("Pivot");
        assert_eq!(
            app.editor.scene.selection.mode,
            Mode::Pivot,
            "{}",
            app.status
        );
        app.execute("operandi.transform.setPosition");
        assert!(
            matches!(
                app.set_position,
                Some(crate::set_position_dialog::PositionDialog::Frame(_))
            ),
            "{}",
            app.status
        );
    }
}
