//! Motion blur for final renders (Cycles options placement spec
//! CP-21..CP-28; operandi-core motion_blur.rs): with the render camera's
//! Motion Blur on, the scene is evaluated at each sample across the open
//! shutter (keys, rigs and Mesh Stacks posed there), and Cycles gets the
//! camera's and every mesh's places, and changing shapes, at those times.
//! The Preview and kit renderers render one instant.
use crate::Operandi;
use operandi_core::evaluate::Purpose;
use operandi_cycles::motion_samples;
use operandi_cycles::{RenderMesh, Settings};

impl Operandi {
    /// Adds motion blur to a final render through `camera` (the render
    /// camera when `None`): each of `meshes` gets its samples, `settings`
    /// the shutter. Nothing changes when the camera's Motion Blur is off or
    /// the render looks through the viewport.
    pub(crate) fn add_motion_blur(
        &self,
        meshes: &mut [RenderMesh],
        settings: &mut Settings,
        camera: Option<u64>,
    ) -> Result<(), String> {
        let scene = &self.editor.scene;
        let Some(id) = camera.or(scene.render_camera()) else {
            return Ok(());
        };
        let Some(blur) = scene
            .item(id)
            .and_then(|i| i.camera.as_ref())
            .map(|c| c.motion_blur.clone())
            .filter(|b| b.blurs())
        else {
            return Ok(());
        };
        let count = motion_samples::sample_count(scene);
        let (now, rate) = (scene.time.current, scene.time.rate);
        let aspect = f64::from(settings.width) / f64::from(settings.height.max(1));
        let mut views = Vec::with_capacity(count as usize);
        let mut samples = Vec::with_capacity(count as usize);
        for k in 0..count {
            let at = self
                .editor
                .evaluated_at(blur.sample_time(now, rate, k, count), Purpose::Final);
            views.push(
                operandi_cycles::camera_view(&at, id, aspect)
                    .ok_or("The camera can't render (check its settings)")?,
            );
            samples.push(operandi_cycles::scene_meshes(&at)?);
        }
        motion_samples::attach(meshes, &samples, |item| {
            scene
                .item(item)
                .and_then(|i| i.common.motion.as_deref().cloned())
                .unwrap_or_default()
        });
        settings.motion = Some(motion_samples::camera_motion(&blur, &views));
        Ok(())
    }
}
