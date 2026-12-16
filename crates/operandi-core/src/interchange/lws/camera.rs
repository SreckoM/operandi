//! A Layout camera's lens and display are related. ResolutionMultiplier
//! scales both dimensions. PixelAspect changes the display width only.
use crate::Result;
use crate::camera_light::{CameraSettings, FilmFit};
use crate::camera_props::{F_STOP_MIN, ResolutionOverride, valid_iris_blades};
use std::collections::BTreeSet;

#[derive(Debug, Default)]
pub(super) struct Camera {
    pub(super) zoom: Option<f64>,
    pub(super) aperture: Option<f64>,
    pub(super) focus: Option<f64>,
    pub(super) f_stop: Option<f64>,
    pub(super) depth_of_field: Option<bool>,
    pub(super) blades: Option<u32>,
    pub(super) multiplier: Option<f64>,
    pub(super) aspect: Option<f64>,
    pub(super) frame: Option<[u32; 2]>,
}

impl Camera {
    pub(super) fn effective_frame(&self) -> Result<Option<[u32; 2]>> {
        let scale = self.multiplier.unwrap_or(1.);
        let aspect = self.aspect.unwrap_or(1.);
        if scale <= 0. || aspect <= 0. {
            return Err("LightWave resolution multiplier and pixel aspect must be positive".into());
        }
        let Some([w, h]) = self.frame else {
            return Ok(None);
        };
        let side = |x: f64| {
            let pixels = x.round();
            if !(1. ..=f64::from(crate::render_settings::MAX_FRAME)).contains(&pixels) {
                return Err("Unsupported LightWave display resolution");
            }
            Ok(pixels as u32)
        };
        Ok(Some([
            side(f64::from(w) * scale * aspect)?,
            side(f64::from(h) * scale)?,
        ]))
    }

    pub(super) fn settings(
        &self,
        name: &str,
        notes: &mut BTreeSet<String>,
    ) -> Result<CameraSettings> {
        let mut settings = crate::camera_light::new_scene_camera_settings();
        if let Some([width, height]) = self.effective_frame()? {
            settings.resolution = ResolutionOverride {
                enable: true,
                width,
                height,
            };
            let aspect = self.aspect.unwrap_or(1.);
            let scale = self.multiplier.unwrap_or(1.);
            if let Some([w, h]) = self.frame
                && (aspect != 1. || scale != 1.)
            {
                let label = if name.is_empty() { "Camera" } else { name };
                notes.insert(format!(
                    "{label} at {w} × {h}, pixel aspect {aspect}, resolution multiplier {scale} becomes a {width} × {height} square-pixel frame. Save Scene Copy keeps the original settings"
                ));
            }
        } else if self.aspect.unwrap_or(1.) != 1. || self.multiplier.unwrap_or(1.) != 1. {
            notes.insert(
                "Camera pixel aspect and resolution multiplier require a saved frame size".into(),
            );
        }
        if let Some(height) = self.aperture {
            settings.film_fit = FilmFit::Vertical;
            settings.film_height = height;
            if let Some([w, h]) = self.frame {
                settings.film_width =
                    height * f64::from(w) * self.aspect.unwrap_or(1.) / f64::from(h);
            }
        }
        if let Some(z) = self.zoom {
            if z <= 0. {
                return Err("LightWave camera zoom must be positive".into());
            }
            if let Some(height) = self.aperture {
                settings.focal_length = z * height / 2.;
            } else {
                // The older Operandi writer used the horizontal film dimension.
                settings.film_fit = FilmFit::Horizontal;
                settings.focal_length = z * settings.film_width / 2.;
                notes.insert(
                    "Camera has no aperture height. Assuming legacy horizontal zoom".into(),
                );
            }
        }
        settings.dof.enable = self.depth_of_field.unwrap_or(false);
        if let Some(blades) = self.blades {
            if valid_iris_blades(blades) {
                settings.dof.iris_blades = blades;
            } else {
                notes.insert("Unsupported iris blade count. Using a round aperture".into());
            }
        }
        if let Some(focus) = self.focus {
            if focus > 0. && focus < 1e6 {
                settings.focus_distance = focus;
            } else {
                notes.insert("Unsupported focal distance. Using the camera default".into());
            }
        }
        if let Some(f_stop) = self.f_stop {
            if (F_STOP_MIN..1e4).contains(&f_stop) {
                settings.dof.f_stop = f_stop;
            } else {
                notes.insert("Unsupported f-stop. Using the camera default".into());
            }
        }
        settings.validate()?;
        Ok(settings)
    }
}
