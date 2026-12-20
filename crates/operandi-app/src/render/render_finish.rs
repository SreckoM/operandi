//! The render thread's work around the renderer for a final render: the
//! lamps-only helper render some outputs need, the camera's Background
//! Image composited in, every output cached as float EXR for the Render
//! window, and, when the render goes to a file, the picture and its other
//! outputs saved next to it. Split out of `render_ui.rs` `prepare_render`
//! (split when touched); behaviour unchanged.
use crate::image_viewer::{self, Slot};
use crate::render_ui::{Done, Finished, RunRender, light_group_path, output_file, rgba8};
use operandi_cycles::{Image, RenderControl, RenderMesh, Settings};
use std::path::PathBuf;
use std::sync::Arc;

/// What a final render's thread needs from the scene and preferences, taken
/// when the render starts.
pub(crate) struct Finish {
    /// The enabled Render Outputs (render outputs v1).
    pub outputs: Vec<operandi_core::render_outputs::RenderOutput>,
    pub output_context: operandi_cycles::OutputContext,
    /// CP-V26: the render camera's Background Image and its overscan.
    pub background: Option<(Arc<crate::backdrop_gpu::Pixels>, f64)>,
    /// The history slot the render becomes, and the cache folder.
    pub slot_id: u64,
    pub cache: PathBuf,
    pub thumb_view: image_viewer::ViewTransform,
    /// Where the picture is saved outside the cache, if anywhere.
    pub path: Option<PathBuf>,
    /// Bloom and Glare for the saved picture.
    pub post: operandi_core::post_effects::PostEffects,
    pub image_options: crate::file_io_preferences::ImageOptions,
}

impl Finish {
    /// Runs `renderer`, then the lamps-only helper render when an output
    /// needs it.
    pub(crate) fn render(
        &self,
        renderer: &RunRender,
        meshes: &[RenderMesh],
        settings: &Settings,
        base: Option<Vec<f32>>,
        thread_control: &RenderControl,
    ) -> operandi_core::Result<Image> {
        let mut image = renderer(meshes, settings, base, thread_control)?;
        // Group D (D-Q2): the lamps-only, shadowless helper render after
        // the main one, when an output needs it.
        if let Some(helper) = operandi_cycles::unshadowed_settings(settings, &self.outputs) {
            thread_control.set_step(Some(operandi_cycles::UNSHADOWED_STEP));
            let done = renderer(meshes, &helper, None, thread_control);
            thread_control.set_step(None);
            operandi_cycles::attach_unshadowed(&mut image, done?);
        }
        Ok(image)
    }

    /// The finished render: background composited, outputs made and
    /// cached, and saved when it has a path.
    pub(crate) fn done(&self, mut image: Image) -> Finished {
        if let Some((pixels, overscan)) = &self.background {
            crate::camera_props_ui::composite_background(
                &mut image.rgba,
                image.width,
                image.height,
                pixels,
                *overscan,
            );
        }
        // Each output's picture, processed; the first Final
        // Color output's processing is the picture's own.
        let mut pictures =
            operandi_cycles::output_pictures_in(&self.outputs, &image, &self.output_context);
        // Light Path Expressions' hidden light groups are
        // neither shown nor saved (RO-Q25).
        image
            .light_groups
            .retain(|(g, _)| !operandi_cycles::is_hidden_group(g));
        let first_final = self
            .outputs
            .iter()
            .position(|o| o.effect == operandi_core::shader_tree::OutputEffect::FinalColor);
        if let Some(k) = first_final {
            image.rgba = pictures.remove(k).1;
        }
        // Group C: each cached output's kind and colour
        // space, the picture first.
        let mut meta = vec![first_final.map_or(
            image_viewer::OutputMeta {
                effect: Some(operandi_core::shader_tree::OutputEffect::FinalColor),
                ..Default::default()
            },
            |k| image_viewer::OutputMeta::of(&self.outputs[k]),
        )];
        meta.extend(
            self.outputs
                .iter()
                .enumerate()
                .filter(|(i, _)| Some(*i) != first_final)
                .map(|(_, o)| image_viewer::OutputMeta::of(o)),
        );
        meta.extend(
            image
                .light_groups
                .iter()
                .map(|_| image_viewer::OutputMeta::default()),
        );
        // IV-12: every output, as float EXR, in the cache.
        let mut all: Vec<&[f32]> = vec![&image.rgba];
        all.extend(pictures.iter().map(|(_, p)| p.as_slice()));
        all.extend(image.light_groups.iter().map(|(_, p)| p.as_slice()));
        let slot = Slot {
            id: self.slot_id,
            width: image.width,
            height: image.height,
            outputs: vec![String::new(); all.len()],
            ..Default::default()
        };
        let mut cached = image_viewer::write_slot_files(&self.cache, &slot, &all, self.thumb_view);
        // Cryptomatte's raw ranked ids, for an OpenEXR
        // Multilayer save later.
        let crypto = operandi_cycles::cryptomatte_layers(&self.outputs, &image);
        if cached.is_ok() && !crypto.is_empty() {
            cached = crate::exr_multilayer::write(
                &slot.crypto_file(&self.cache),
                image.width,
                image.height,
                &[],
                &crypto,
            );
        }
        let Some(path) = self.path.clone() else {
            let mut pictures = pictures;
            pictures.extend(image.light_groups.iter().cloned());
            return Ok(Done {
                image,
                saved: None,
                pictures,
                meta,
                cached,
            });
        };
        self.save(image, pictures, meta, cached, path, first_final)
    }

    /// Saves the picture to `path` and the other outputs (all but
    /// `first_final`, the picture's own) and light groups next to it.
    fn save(
        &self,
        image: Image,
        mut pictures: Vec<(String, Vec<f32>)>,
        meta: Vec<image_viewer::OutputMeta>,
        cached: Result<(), String>,
        path: PathBuf,
        first_final: Option<usize>,
    ) -> Finished {
        // The picture in its colour space (8-bit: sRGB
        // unless set Linear).
        let picture_srgb = meta[0].writes_srgb(
            image_viewer::SaveFormat::Png8,
            image_viewer::ViewTransform::Srgb,
        );
        // Bloom and Glare go on the saved picture; the
        // cache and the slot keep it as rendered, so the
        // Render window can change them later.
        let saved_rgba = if self.post.is_active() {
            let mut px = image.rgba.clone();
            operandi_core::post_effects::apply(&self.post, &mut px, image.width, image.height);
            std::borrow::Cow::Owned(px)
        } else {
            std::borrow::Cow::Borrowed(&image.rgba)
        };
        crate::file_io_preferences::save_rgba(
            &path,
            &rgba8(&saved_rgba, picture_srgb),
            image.width,
            image.height,
            self.image_options,
        )?;
        // The other outputs next to it: "Render 3 (Depth Output).png".
        let others = self
            .outputs
            .iter()
            .enumerate()
            .filter(|(i, _)| Some(*i) != first_final)
            .map(|(_, o)| o);
        for (((_, rgba), output), meta) in pictures.iter().zip(others).zip(&meta[1..]) {
            // The picture already carries its alpha: an
            // untouched Alpha output isn't saved apart (RO-Q04).
            if output.effect == operandi_core::shader_tree::OutputEffect::Alpha
                && output.settings.is_default()
            {
                continue;
            }
            let (file, format) = output_file(&path, output);
            // Group C: the output's colour space decides
            // the numbers written.
            match format {
                Some(format) => crate::image_viewer::save_output(
                    &file,
                    rgba,
                    image.width,
                    image.height,
                    format,
                    *meta,
                    image_viewer::ViewTransform::Srgb,
                    self.image_options,
                )?,
                None => crate::file_io_preferences::save_rgba(
                    &file,
                    &rgba8(
                        rgba,
                        meta.writes_srgb(
                            image_viewer::SaveFormat::Png8,
                            image_viewer::ViewTransform::Srgb,
                        ),
                    ),
                    image.width,
                    image.height,
                    self.image_options,
                )?,
            }
        }
        // LP-22: each light group's pass next to it, in the
        // same format (Preferences > File I/O).
        for (label, rgba) in &image.light_groups {
            let pass = light_group_path(&path, label);
            crate::file_io_preferences::save_rgba(
                &pass,
                &operandi_cycles::srgb8(rgba),
                image.width,
                image.height,
                self.image_options,
            )?;
        }
        pictures.extend(image.light_groups.iter().cloned());
        Ok(Done {
            image,
            saved: Some(path),
            pictures,
            meta,
            cached,
        })
    }
}
