//! Motion blur rows in the app (Cycles options placement spec): the
//! camera's Motion Blur section on Camera Effects (CP-21..CP-25) and the
//! mesh item's folded Render section (CP-27, CP-28). The settings and
//! their Cycles defaults are in operandi-core motion_blur.rs; renders read
//! them in render_motion.rs. Rows follow the shared form (UIC-125):
//! dropdowns for choices (UIC-113), check boxes with their text on the
//! right (UIC-115), a tooltip on every row (UIC-119), greyed with a reason
//! while Enable is off (UIC-117).
use crate::Operandi;
use crate::unavailable::Gate;
use eframe::egui::Ui;
use operandi_core::Command;
use operandi_core::camera_light::{CameraEdit, CameraSettings};
use operandi_core::item_common::ItemCommonEdit;
use operandi_core::motion_blur::{
    ItemMotion, ItemMotionEdit, RollingShutter, STEPS_MAX, ShutterPosition,
};

/// Shutter's field top, frames: Cycles sets none, so the same open top as
/// the camera's other fields.
const SHUTTER_FIELD_MAX: f64 = 1e6;

impl Operandi {
    /// CP-21..CP-25: Enable, then the shutter rows, greyed while it's off.
    /// CP-26 Shutter Curve is left out until its curve editor exists
    /// (UIC-117).
    pub(crate) fn camera_motion_rows(&mut self, ui: &mut Ui, id: u64, c: &CameraSettings) {
        // UIC-115: each "Enable" checkbox needs its own click target.
        ui.push_id((id, "motion-blur"), |ui| {
            self.camera_check(
                ui,
                id,
                "Enable",
                |c| c.motion_blur.enable,
                CameraEdit::MotionBlur,
            )
            .on_hover_text(
                "Blur what moves while the shutter is open (final renders through this camera)",
            );
        });
        let off = crate::unavailable::unless(c.motion_blur.enable, "Turn on Motion Blur first");
        ui.gated_ui(off, |ui| {
            self.camera_number(
                ui,
                id,
                "shutter",
                "Shutter",
                |c| c.motion_blur.shutter,
                0.0..=SHUTTER_FIELD_MAX,
                " frames",
                1.,
                3,
                CameraEdit::Shutter,
            )
            .on_hover_text("How long the shutter stays open, in frames (0.5 is half a frame)");
            let positions: Vec<(ShutterPosition, &str)> = ShutterPosition::ALL
                .iter()
                .map(|p| (*p, p.label()))
                .collect();
            self.camera_choice(
                ui,
                id,
                "Shutter Position",
                |c| c.motion_blur.position,
                &positions,
                CameraEdit::ShutterPosition,
            )
            .on_hover_text("Where the open shutter sits around the frame");
            let rolling: Vec<(RollingShutter, &str)> = RollingShutter::ALL
                .iter()
                .map(|r| (*r, r.label()))
                .collect();
            self.camera_choice(
                ui,
                id,
                "Rolling Shutter",
                |c| c.motion_blur.rolling,
                &rolling,
                CameraEdit::RollingShutter,
            )
            .on_hover_text("A sensor read line by line from the top, so fast moves lean");
            let rolling_on = c.motion_blur.rolling != RollingShutter::None;
            ui.gated_ui(
                crate::unavailable::unless(
                    rolling_on,
                    "Set Rolling Shutter to Top to Bottom first",
                ),
                |ui| {
                    self.camera_number(
                        ui,
                        id,
                        "rolling-duration",
                        "Rolling Shutter Duration",
                        |c| c.motion_blur.rolling_duration,
                        0.0..=1.0,
                        "",
                        1.,
                        3,
                        CameraEdit::RollingShutterDuration,
                    )
                    .on_hover_text(
                        "How much of the shutter time each line is exposed for: 0 reads every \
                         line in an instant, 1 exposes each line the whole time",
                    );
                },
            );
        });
    }

    /// CP-27, CP-28: a mesh item's folded Render section.
    pub(crate) fn mesh_render_rows(&mut self, ui: &mut Ui, item: &operandi_core::Item) {
        let motion = item.common.motion.as_deref().cloned().unwrap_or_default();
        let defaults = ItemMotion::default();
        crate::form::rows::section(ui, "Render", true, |ui| {
            let mut steps = motion.steps;
            crate::form::rows::status(steps != defaults.steps);
            let r = ui
                .horizontal(|ui| {
                    crate::option_row::label(ui, "Motion Blur Steps");
                    crate::option_row::fill(ui, |ui| {
                        ui.add(
                            crate::numeric_tab::DragValue::new(&mut steps)
                                .range(1..=STEPS_MAX)
                                .speed(0.05),
                        )
                    })
                })
                .inner
                .on_hover_text(
                    "More steps follow fast turns and curved paths more closely in motion blur, \
                     using more memory",
                );
            if r.changed() && steps != motion.steps {
                self.mesh_motion_edit(item.id, ItemMotionEdit::Steps(steps));
            }
            let mut deform = motion.deformation;
            crate::form::rows::status(deform != defaults.deformation);
            if crate::option_row::check(ui, "Deformation Blur", &mut deform)
                .on_hover_text("Blur the mesh changing shape too, not only moving")
                .changed()
            {
                self.mesh_motion_edit(item.id, ItemMotionEdit::Deformation(deform));
            }
        });
    }

    fn mesh_motion_edit(&mut self, item: u64, edit: ItemMotionEdit) {
        self.run(Command::EditItemCommon {
            items: vec![item],
            edit: ItemCommonEdit::Motion(edit),
        });
    }
}
