//! A single live Cycles viewport. The raster view stays in charge of input and depth.
use super::cycles_view_settings::{self, Navigation, Quality, UNAVAILABLE};
use super::preview::{self, Effect, Lut, Request};
use super::preview_ui::{PreviewState, SETTLE};
use crate::commands::command_handlers::{Commands, on_word, on_words};
use crate::graphics::storm_gpu::ViewportPicture;
use crate::{Camera, Operandi, camera::View};
use eframe::egui::{self, Align2, FontId, Pos2, Rect, Ui, vec2};
use operandi_core::Scene;
use operandi_core::command_runtime::CommandState;
use operandi_core::evaluate::Purpose;
use operandi_cycles::{Image, PreparedMeshes, RenderControl, Session};
use std::borrow::Cow;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

#[cfg(all(test, feature = "cycles"))]
mod benchmark;

pub(crate) const COMMAND: &str = "operandi.view.cycles";
const PERSPECTIVE_ONLY: &str = "Cycles viewport preview needs a Perspective view";
// Match the existing live renderer status in the lower-left corner.
const STATUS_INSET: f32 = 10.;
const STATUS_FONT_SIZE: f32 = 12.;
// Match the largest viewport texture the graphics path allocates.
const MAX_RENDER_SIZE: u32 = 8192;
// Start an orbit coarse enough to deliver its first pose quickly.
const INITIAL_DIVIDER: u32 = 32;
const FINEST_DIVIDER: u32 = 2;
const COARSEST_DIVIDER: u32 = 64;
// Auto favors a readable image over reaching its frame-time target. Match
// Blender's 128-rendered-pixel goal on the long axis of the viewport.
const MIN_AUTO_LONG_AXIS: u32 = 128;
// Target 30–60 Hz. Leave room above a 16.7 ms refresh to add detail on
// fast cards, and allow the fractional millisecond in a 30 Hz refresh.
const TARGET_FRAME: Duration = Duration::from_millis(24);
const SLOW_FRAME: Duration = Duration::from_millis(34);
const FAST_FRAME: Duration = Duration::from_millis(20);
// Only try a live edit when the preceding export fits the motion budget.
const LIVE_EXPORT_BUDGET: Duration = Duration::from_millis(20);
// Cancellation is asynchronous. Check again soon if Cycles is still stopping.
const CANCEL_POLL: Duration = Duration::from_millis(4);

fn navigation_divider(divider: u32, elapsed: Duration) -> u32 {
    if (FAST_FRAME..=SLOW_FRAME).contains(&elapsed) {
        return divider;
    }
    // Cost scales with the number of traced pixels. Both axes change, so
    // use the square root and an integer block size to avoid oscillating
    // between two power-of-two sizes on either side of the budget.
    let ratio = (elapsed.as_secs_f64() / TARGET_FRAME.as_secs_f64()).sqrt();
    let next = f64::from(divider) * ratio;
    let next = if elapsed > SLOW_FRAME {
        next.ceil()
    } else {
        next.floor()
    };
    (next as u32).clamp(FINEST_DIVIDER, COARSEST_DIVIDER)
}

fn auto_divider_limit(request: &Request) -> u32 {
    (request.width.max(request.height) / MIN_AUTO_LONG_AXIS).clamp(1, COARSEST_DIVIDER)
}

// Render complete square blocks. Extend the frustum to the right and bottom
// so cropping the partial edge blocks leaves the visible camera rays in place.
fn block_request(mut request: Request, divider: u32) -> Request {
    let [width, height] = [request.width, request.height];
    request.width = width.div_ceil(divider);
    request.height = height.div_ceil(divider);
    let padded_width = f64::from(request.width * divider);
    let padded_height = f64::from(request.height * divider);
    let x = f64::from(width) / padded_width;
    let y = f64::from(height) / padded_height;
    request.view.half_height_tan /= y;
    request.view.shift = [
        request.view.shift[0] * x + (1. - x),
        request.view.shift[1] * y - (1. - y),
    ];
    request
}

// UIC-170: trade sampling and resolution for latency with the same lighting.
fn navigation_request(request: Request, divider: u32) -> Request {
    let mut request = block_request(request, divider);
    request.samples = 1;
    request.threshold = 0.;
    request.denoise = false;
    request.time_limit = 0.;
    request
}

#[derive(Clone, Debug, PartialEq)]
struct ViewRequest {
    preview: Request,
    quality: Quality,
}

impl ViewRequest {
    fn picture_compatible_with(&self, next: &Self) -> bool {
        self.preview.scene_serial == next.preview.scene_serial
            && self.preview.width == next.preview.width
            && self.preview.height == next.preview.height
    }

    fn settings(&self, scene: &Scene, coarse: bool) -> operandi_cycles::Settings {
        let mut settings = if coarse {
            let mut coarse = block_request(self.preview.clone(), preview::COARSE_DIVIDER);
            coarse.samples = 1;
            coarse.threshold = 0.;
            coarse.settings(scene)
        } else {
            self.preview.settings(scene)
        };
        self.quality.apply(&mut settings);
        settings
    }
}

fn capped_scene(scene: &Scene, cap: u8) -> Cow<'_, Scene> {
    use operandi_core::subdivision::{MAX_LEVEL, has_smooth};
    if cap == MAX_LEVEL {
        return Cow::Borrowed(scene);
    }
    // Export the simplified mesh and mesh light prototypes from a temporary
    // copy. Raster overlays, editing, Preview and final renders keep their levels.
    let mut scene = scene.clone();
    for item in scene
        .items
        .iter_mut()
        .filter(|item| item.is_mesh() && has_smooth(&item.mesh))
    {
        let s = item.subdivision.get_or_insert_with(Default::default);
        s.subdivision_level = s.subdivision_level.min(cap);
        s.catmull_clark_level = s.catmull_clark_level.min(cap);
        s.subdivision_render_level = s.subdivision_render_level.min(cap);
        s.catmull_clark_render_level = s.catmull_clark_render_level.min(cap);
    }
    Cow::Owned(scene)
}

#[derive(PartialEq, Eq)]
struct MeshKey {
    scene_serial: u64,
    render_subdivision: bool,
    subdivision_cap: u8,
}

#[derive(Default)]
struct RenderCache {
    session: Session,
    meshes: Option<(MeshKey, PreparedMeshes)>,
}

impl RenderCache {
    fn render(
        &mut self,
        scene: &Scene,
        request: &ViewRequest,
        motion: bool,
        export: (&AtomicBool, Duration),
        control: &RenderControl,
        publish_coarse: &dyn Fn(Image) -> bool,
    ) -> operandi_core::Result<Image> {
        let key = MeshKey {
            scene_serial: request.preview.scene_serial,
            render_subdivision: request.preview.render_subdivision,
            subdivision_cap: request.quality.subdivision_cap,
        };
        if self.meshes.as_ref().is_none_or(|(old, _)| *old != key) {
            let start = Instant::now();
            // Release the old export before allocating the new one.
            self.meshes = None;
            let simplified = capped_scene(scene, key.subdivision_cap);
            let meshes = operandi_cycles::scene_meshes_at(&simplified, key.render_subdivision)?;
            self.meshes = Some((key, PreparedMeshes::new(meshes)?));
            export.0.store(
                export.1 + start.elapsed() <= LIVE_EXPORT_BUDGET,
                Ordering::Relaxed,
            );
        }
        let meshes = &self.meshes.as_ref().expect("exported above").1;
        if !motion {
            let coarse =
                self.session
                    .render_prepared(meshes, &request.settings(scene, true), control)?;
            if !publish_coarse(coarse) {
                return Err("Cancelled".into());
            }
        }
        self.session
            .render_prepared(meshes, &request.settings(scene, false), control)
    }
}

pub(crate) fn register(registry: &mut Commands) {
    cycles_view_settings::register(registry);
    on_words(registry, &[COMMAND], |app, call| match on_word(call.rest) {
        Ok(on) => app.set_cycles_view(on.unwrap_or(!app.cycles_on(app.active_view))),
        Err(error) => app.status = error,
    });
    registry
        .answer(COMMAND, |app, _| {
            if operandi_cycles::available() {
                CommandState::lit(app.cycles_on(app.active_view))
            } else {
                CommandState::unless(Some(UNAVAILABLE))
            }
        })
        .expect("Cycles viewport command is registered");
}

pub(crate) struct CyclesView {
    pub(crate) view: u32,
    preview: PreviewState,
    cache: Arc<Mutex<RenderCache>>,
    worker: Option<JoinHandle<()>>,
    export_fast: Arc<AtomicBool>,
    evaluated: Option<(u64, Scene, Duration)>,
    last_scene: Option<Scene>,
    scene_serial: u64,
    wanted: Option<(ViewRequest, Instant)>,
    // Whether the latest wanted request has started. A superseded navigation
    // render can still be in flight, tracked by motion_start.
    started: bool,
    motion: bool,
    cover: bool,
    divider: u32,
    motion_start: Option<Instant>,
    job_pixel_size: u32,
    picture: Option<ViewportPicture>,
    picture_current: bool,
    next_key: u64,
    background: ViewportPicture,
    note: Option<&'static str>,
}

impl CyclesView {
    fn new(view: u32) -> Self {
        Self {
            view,
            preview: PreviewState::default(),
            cache: Default::default(),
            worker: None,
            export_fast: Default::default(),
            evaluated: None,
            last_scene: None,
            scene_serial: 0,
            wanted: None,
            started: false,
            motion: false,
            cover: false,
            divider: INITIAL_DIVIDER,
            motion_start: None,
            job_pixel_size: 1,
            picture: None,
            picture_current: false,
            next_key: 0,
            // Replace raster fill while waiting for the current camera.
            // Transparent colour reveals the regular viewport background.
            background: ViewportPicture {
                pixel_size: 1,
                hide_overlays: true,
                key: 0,
                width: 1,
                height: 1,
                rgba: Arc::new(vec![0; 4]),
                depth: None,
                perspective: true,
                near_or_range: 0.,
                own_sky: true,
            },
            note: None,
        }
    }

    fn cancel(&mut self) {
        self.preview.drop_job();
        self.preview.picture = None;
        self.preview.texture_stale = false;
        self.preview.error = None;
        self.preview.finished = false;
        self.started = false;
        self.motion_start = None;
    }

    fn suspend(&mut self, note: &'static str) {
        self.cancel();
        self.picture = None;
        self.picture_current = false;
        self.cover = false;
        self.motion = false;
        self.wanted = None;
        self.note = Some(note);
    }

    fn scene_serial(&mut self, scene: &Scene) -> u64 {
        if self.last_scene.as_ref().is_none_or(|old| {
            old.items.stamp() != scene.items.stamp()
                || old.time != scene.time
                || old.animation != scene.animation
                || preview::render_settings_differ(old, scene)
        }) {
            self.last_scene = Some(scene.clone());
            self.scene_serial += 1;
        }
        self.scene_serial
    }

    /// Update before polling so frames from an invalidated scene or projection
    /// are discarded even if the worker already queued them.
    fn update_request(&mut self, request: ViewRequest, now: Instant) {
        self.note = None;
        if let Some((old, _)) = &self.wanted {
            if *old == request {
                return;
            }
            let edited = old.preview.scene_serial != request.preview.scene_serial;
            let compatible = old.picture_compatible_with(&request);
            let camera_changed = old.preview.view != request.preview.view;
            let moving = if edited {
                self.export_fast.load(Ordering::Relaxed)
            } else {
                compatible && camera_changed
            };
            if !(self.motion && moving && compatible && old.quality == request.quality) {
                // A new orbit interrupts refinement. Subsequent pose updates
                // only replace the queued request, leaving navigation running.
                self.cancel();
            }
            if !compatible {
                self.picture = None;
            }
            if moving && !self.motion {
                self.divider = INITIAL_DIVIDER;
            }
            self.motion = moving;
            self.cover = moving;
        }
        self.started = false;
        self.picture_current = false;
        self.wanted = Some((request, now));
    }

    fn ready(&mut self, now: Instant, ctx: &egui::Context) -> Option<(ViewRequest, bool)> {
        let pose_time = self.wanted.as_ref()?.1;
        let remaining = SETTLE.saturating_sub(now.duration_since(pose_time));
        if !remaining.is_zero() {
            ctx.request_repaint_after(remaining);
        }
        if self.motion_start.is_some() {
            return None;
        }
        if self.motion && remaining.is_zero() {
            // Once the active navigation job has delivered, go straight to
            // refinement for the latest pose if motion has already stopped.
            self.cancel();
            self.motion = false;
        }
        if self.started || (!self.motion && !remaining.is_zero()) {
            return None;
        }
        // Only the latest request can start when cancellation clears the
        // worker. This also bounds the queue during expensive mesh exports.
        if self
            .worker
            .as_ref()
            .is_some_and(|worker| !worker.is_finished())
        {
            ctx.request_repaint_after(CANCEL_POLL);
            return None;
        }
        self.started = true;
        let mut request = self.wanted.as_ref()?.0.clone();
        self.job_pixel_size = 1;
        if self.motion {
            let divider = request
                .quality
                .navigation
                .divider(self.divider.min(auto_divider_limit(&request.preview)));
            self.job_pixel_size = divider;
            request.preview = navigation_request(request.preview, divider);
            // Include time spent waiting for the preceding worker to yield.
            self.motion_start = Some(pose_time);
        }
        Some((request, self.motion))
    }

    fn start(
        &mut self,
        editor: &operandi_core::Editor,
        request: ViewRequest,
        motion: bool,
        ctx: &egui::Context,
    ) {
        if self
            .evaluated
            .as_ref()
            .is_none_or(|(serial, ..)| *serial != request.preview.scene_serial)
        {
            let start = Instant::now();
            let scene = editor.evaluated(Purpose::Final).into_owned();
            self.evaluated = Some((request.preview.scene_serial, scene, start.elapsed()));
        }
        let (_, scene, evaluate_time) = self.evaluated.as_ref().expect("evaluated above").clone();
        let work = request.clone();
        let cache = Arc::clone(&self.cache);
        let export_fast = Arc::clone(&self.export_fast);
        self.worker = self.preview.start_cycles_job(
            request.preview,
            Some(ctx.clone()),
            move |control, publish_coarse| {
                let mut cache = cache.lock().unwrap_or_else(|error| error.into_inner());
                cache.render(
                    &scene,
                    &work,
                    motion,
                    (&export_fast, evaluate_time),
                    control,
                    publish_coarse,
                )
            },
        );
    }

    fn take_picture(&mut self, ctx: &egui::Context, now: Instant) -> Option<ViewportPicture> {
        self.preview.take_cycles_pictures(ctx, now);
        if self.preview.error.is_some() && self.motion_start.take().is_some() {
            ctx.request_repaint();
        }
        if std::mem::take(&mut self.preview.texture_stale)
            && let Some(picture) = self.preview.picture.take()
            // The settle pass can start coarser than the current pose's
            // image. Keep the sharper picture until refinement catches up.
            && (self.motion
                || !self.picture_current
                || self.picture.as_ref().is_none_or(|current| {
                    picture.width >= current.width && picture.height >= current.height
                }))
        {
            if let Some(start) = self.motion_start.take() {
                if let Some((request, _)) = &self.wanted
                    && request.quality.navigation == Navigation::Auto
                {
                    // Adapt from the divider actually used, including the size cap.
                    self.divider =
                        navigation_divider(self.job_pixel_size, now.duration_since(start))
                            .min(auto_divider_limit(&request.preview));
                }
                ctx.request_repaint();
            }
            self.next_key += 1;
            self.picture_current = self.started;
            self.picture = Some(ViewportPicture {
                pixel_size: if picture.coarse {
                    preview::COARSE_DIVIDER
                } else {
                    self.job_pixel_size
                },
                hide_overlays: false,
                key: self.next_key,
                width: picture.width,
                height: picture.height,
                rgba: Arc::new(preview::display_pixels(
                    &picture.rgba,
                    Effect::Shading,
                    Lut::Srgb,
                )),
                depth: None,
                perspective: true,
                near_or_range: 0.,
                own_sky: true,
            });
        }
        self.picture.clone()
    }

    fn hide_overlays(&self) -> bool {
        // Raster depth is at the current pose and full resolution. The
        // enlarged colour blocks can still cross its silhouette after settle.
        self.picture
            .as_ref()
            .map_or(self.cover && self.preview.error.is_none(), |frame| {
                self.motion || !self.picture_current || frame.pixel_size != 1
            })
    }

    fn displayed_picture(&self) -> Option<ViewportPicture> {
        if let Some(mut frame) = self.picture.clone() {
            frame.hide_overlays = self.hide_overlays();
            Some(frame)
        } else {
            (self.cover && self.preview.error.is_none()).then(|| self.background.clone())
        }
    }
}

impl Drop for CyclesView {
    fn drop(&mut self) {
        self.preview.drop_job();
    }
}

fn perspective(camera: &Camera) -> Option<operandi_cycles::View> {
    if camera.view != View::Perspective || camera.looks_through() {
        return None;
    }
    let (eye, right, up, forward) = camera.basis();
    // Same vertical projection as Camera::project and Storm's live view.
    let mut view =
        operandi_cycles::View::perspective(eye, right, up, forward, 1. / (2. * camera.lens));
    view.clip.0 = camera.near();
    Some(view)
}

/// A look under Storm's picture: no fill of Operandi's own (Storm draws
/// the surfaces), the view's wire kept (#1122), and selected polygons
/// tinted over the picture (#1229, gpu/storm_marks.rs).
fn storm_raster_look(look: &mut crate::gpu::Look) {
    look.style = crate::view_display::Style::Wireframe;
    look.marks_only = true;
}

fn cycles_raster_look(look: &mut crate::gpu::Look) {
    // Cycles adds a surface even in a wire-only view. Shaded looks already
    // describe the normal occluders, including displacement and transparency.
    use crate::view_display::Style;
    if look.style == Style::Wireframe {
        look.fade_small_wire = false;
        look.style = Style::Solid;
    }
}

impl Operandi {
    pub(crate) fn cycles_hides_overlays(&self) -> bool {
        self.storm_views
            .cycles
            .as_ref()
            .is_some_and(|cycles| cycles.view == self.drawing_view && cycles.hide_overlays())
    }

    pub(crate) fn cycles_on(&self, view: u32) -> bool {
        self.storm_views
            .cycles
            .as_ref()
            .is_some_and(|cycles| cycles.view == view)
    }

    pub(crate) fn stop_cycles_view(&mut self, view: u32) {
        if self.cycles_on(view) {
            self.storm_views.cycles = None;
            if let Some(gpu) = &mut self.viewport_gpu {
                gpu.forget_storm(view);
            }
        }
    }

    pub(crate) fn set_cycles_view(&mut self, on: bool) {
        let view = self.active_view;
        if !on {
            if self.cycles_on(view) {
                self.stop_cycles_view(view);
                self.status = format!(
                    "Shading style: {}",
                    self.display.settings.active.style.label()
                );
            }
        } else if !operandi_cycles::available() {
            self.status = UNAVAILABLE.into();
        } else if !self.cycles_on(view) {
            if let Some(old) = &self.storm_views.cycles {
                self.stop_cycles_view(old.view);
            }
            self.set_storm(false);
            self.storm_views.cycles = Some(CyclesView::new(view));
            self.status = "Shading style: Cycles".into();
        }
    }

    pub(crate) fn cycles_frame(
        &mut self,
        ctx: &egui::Context,
        view: u32,
        pixels: [u32; 2],
    ) -> Option<ViewportPicture> {
        let primitive_preview = self.primitive_live_item(&self.editor.scene).is_some();
        let cycles = self
            .storm_views
            .cycles
            .as_mut()
            .filter(|c| c.view == view)?;
        let Some(camera_view) = perspective(&self.camera) else {
            cycles.suspend(PERSPECTIVE_ONLY);
            return None;
        };
        if primitive_preview {
            cycles.suspend("Cycles viewport preview waits for the primitive tool");
            return None;
        }
        if self.render.busy() {
            cycles.suspend("Cycles viewport preview waits for the final render");
            ctx.request_repaint_after(SETTLE);
            return None;
        }
        let now = Instant::now();
        let scene = &self.editor.scene;
        let [width, height] = pixels.map(|size| size.clamp(1, MAX_RENDER_SIZE));
        let quality = self.render_preferences.cycles_viewport.quality;
        let request = ViewRequest {
            quality,
            preview: Request {
                width,
                height,
                view: camera_view,
                samples: scene.render.preview_samples(quality.samples),
                threshold: quality.threshold,
                denoise: quality.denoise,
                time_limit: scene.render.preview_seconds() as f32,
                light_paths: quality.light_paths(),
                threads: preview::Threads::Multiple
                    .count(std::thread::available_parallelism().map_or(1, |count| count.get())),
                transparent: false,
                render_subdivision: false,
                only_selected: false,
                only_visible: true,
                scene_serial: cycles.scene_serial(scene),
            },
        };
        cycles.update_request(request, now);
        cycles.take_picture(ctx, now);
        if let Some((request, motion)) = cycles.ready(now, ctx) {
            cycles.start(&self.editor, request, motion, ctx);
        }
        cycles.displayed_picture()
    }

    pub(crate) fn live_view_picture(
        &mut self,
        ctx: &egui::Context,
        rect: Rect,
    ) -> Option<ViewportPicture> {
        let view = self.drawing_view;
        let scale = ctx.pixels_per_point();
        let pixels = [
            (rect.width() * scale).round() as u32,
            (rect.height() * scale).round() as u32,
        ];
        if self.cycles_on(view) {
            self.cycles_frame(ctx, view, pixels)
        } else {
            self.storm_frame(ctx, view, rect, pixels)
        }
    }

    pub(crate) fn prepare_live_view_layers(
        &self,
        world: Option<&mut crate::gpu::WorldDraw>,
        picture: Option<ViewportPicture>,
        mut triangles: Vec<crate::gpu::Vertex>,
    ) -> (Option<ViewportPicture>, Vec<crate::gpu::Vertex>) {
        let storm = self.storm_on(self.drawing_view);
        if storm {
            triangles.clear();
        }
        if let Some(world) = world {
            if storm {
                // Storm draws the surfaces; Operandi adds no fill of its
                // own, only the wire the view's Wireframe Overlay asks for
                // (#1122, Jason 2026-12-12: the toggle works in Storm too),
                // depth-tested against Storm's picture.
                for look in &mut world.looks {
                    storm_raster_look(look);
                }
                world.shadows = false;
            } else if picture.as_ref().is_some_and(|frame| frame.depth.is_none()) {
                for look in &mut world.looks {
                    // Raster surfaces supply depth under the Cycles colour and mesh wire.
                    cycles_raster_look(look);
                }
                world.shadows = false;
            }
        }
        (picture, triangles)
    }

    pub(crate) fn draw_cycles_view_status(&self, ui: &Ui, view: u32, rect: Rect) {
        let Some(cycles) = self.storm_views.cycles.as_ref().filter(|c| c.view == view) else {
            return;
        };
        let text = cycles.note.or(cycles.preview.error.as_deref()).or_else(|| {
            cycles
                .picture
                .is_none()
                .then_some("Cycles is preparing the viewport preview…")
        });
        if let Some(text) = text {
            let painter = ui.painter_at(rect);
            let at: Pos2 = rect.left_bottom() + vec2(STATUS_INSET, -STATUS_INSET);
            painter.text(
                at,
                Align2::LEFT_BOTTOM,
                text,
                FontId::proportional(STATUS_FONT_SIZE),
                ui.visuals().text_color(),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{box_app, draw};
    use operandi_cycles::Image;

    const PIXELS: [u32; 2] = [400, 240];

    pub(super) fn app() -> Operandi {
        let mut app = box_app();
        app.camera.view = View::Perspective;
        app
    }

    pub(super) fn enable_test_view(app: &mut Operandi) {
        app.storm_views.cycles = Some(CyclesView::new(app.active_view));
    }

    fn requested(app: &Operandi) -> ViewRequest {
        app.storm_views
            .cycles
            .as_ref()
            .unwrap()
            .wanted
            .as_ref()
            .unwrap()
            .0
            .clone()
    }

    fn flat_image() -> Image {
        Image {
            width: 2,
            height: 2,
            rgba: [0., 1., 0., 1.].repeat(4),
            device: "Test".into(),
            used_gpu: false,
            denoised: false,
            samples: 1,
            light_groups: Vec::new(),
            passes: Vec::new(),
            values: Vec::new(),
            cryptomatte_manifests: Vec::new(),
        }
    }

    #[test]
    fn cycles_view_keeps_shaded_depth_and_mesh_wire_settings() {
        use crate::view_display::{Overlay, Style, TransparencyMode};
        let mut app = app();
        app.display.settings.active.overlay = Overlay::None;
        app.display.settings.inactive.style = Style::Advanced;
        app.display.settings.inactive.overlay = Overlay::Colored;
        app.display.settings.inactive.opacity = 40;
        app.display.settings.inactive.wire_color = Some([15, 80, 180]);
        app.display.settings.inactive.transparency.mode = TransparencyMode::Ghost;
        for mode in [operandi_core::Mode::Polygon, operandi_core::Mode::Item] {
            let looks = crate::gpu::Look::pair(&app.display, mode).map(|mut look| {
                look.fade_small_wire = true;
                look
            });
            for normal in looks {
                let mut cycles = normal;
                cycles_raster_look(&mut cycles);
                assert_eq!(cycles.overlay, normal.overlay);
                assert_eq!(cycles.opacity, normal.opacity);
                assert_eq!(cycles.plain_wire, normal.plain_wire);
                assert_eq!(cycles.colored, normal.colored);
                assert_eq!(cycles.fades_small_wire(), normal.fades_small_wire());
                assert_eq!(cycles.style, normal.style);
                assert_eq!(cycles.transparency, normal.transparency);
            }
        }
    }

    #[test]
    fn storm_view_keeps_the_wireframe_overlay() {
        // #1122: the Wireframe toggle works over Storm's picture.
        use crate::view_display::{Overlay, Style};
        let mut app = app();
        for overlay in [Overlay::Uniform, Overlay::Colored, Overlay::None] {
            app.display.settings.active.overlay = overlay;
            for normal in crate::gpu::Look::pair(&app.display, operandi_core::Mode::Polygon) {
                let mut storm = normal;
                storm_raster_look(&mut storm);
                assert_eq!(storm.style, Style::Wireframe, "Storm draws the fill");
                // #1229: but the selected polygons still tint its picture.
                assert!(storm.marks_only && !normal.marks_only);
                assert_eq!(storm.overlay, normal.overlay);
                assert_eq!(storm.opacity, normal.opacity);
            }
        }
    }

    #[test]
    fn cycles_view_command_toggles_or_reports_unavailable() {
        let mut app = app();
        let view = app.active_view;
        let style = app.display.settings.active.style;
        app.execute("operandi.view.cycles");
        let state = app.commands.state(&app, COMMAND).unwrap();
        if operandi_cycles::available() {
            assert!(state.on && app.cycles_on(view));
            app.execute("operandi.view.cycles");
            assert!(!app.cycles_on(view));
            assert_eq!(app.display.settings.active.style, style);
            app.execute("operandi.view.cycles on:true");
            app.split_view();
            let second_view = app.active_view;
            assert_ne!(second_view, view);
            app.execute("operandi.view.cycles on:true");
            assert!(app.cycles_on(second_view));
            assert!(!app.cycles_on(view));
            app.close_view(second_view);
            assert!(!app.cycles_on(second_view));
        } else {
            assert_eq!(state.unavailable.as_deref(), Some(UNAVAILABLE));
            assert_eq!(app.status, UNAVAILABLE);
            assert!(!app.cycles_on(view));
        }
    }

    #[test]
    fn cycles_view_adapts_navigation_resolution_to_frame_time() {
        assert_eq!(navigation_divider(4, Duration::from_millis(12)), 2);
        assert_eq!(navigation_divider(2, Duration::from_millis(12)), 2);
        assert!(navigation_divider(32, Duration::from_micros(16_667)) < 32);
        for millis in [20, 24, 33] {
            assert_eq!(navigation_divider(8, Duration::from_millis(millis)), 8);
        }
        assert_eq!(navigation_divider(16, Duration::from_millis(96)), 32);
        assert_eq!(navigation_divider(32, Duration::from_millis(96)), 64);
        assert_eq!(navigation_divider(64, Duration::from_millis(80)), 64);

        // A scene with 4 ms fixed cost and a variable cost per traced pixel.
        let delivered = |d: u32| Duration::from_secs_f64(0.004 + 1. / f64::from(d * d));
        let mut d = INITIAL_DIVIDER;
        for _ in 0..5 {
            d = navigation_divider(d, delivered(d));
        }
        assert!((FAST_FRAME..=SLOW_FRAME).contains(&delivered(d)));
    }

    #[test]
    fn cycles_view_auto_navigation_respects_view_size_and_fixed_settings() {
        let mut app = app();
        enable_test_view(&mut app);
        let ctx = egui::Context::default();
        app.cycles_frame(&ctx, app.active_view, PIXELS);
        let mut request = requested(&app);
        let cycles = app.storm_views.cycles.as_mut().unwrap();
        let now = Instant::now();
        for (width, height, setting, expected) in [
            (1920, 1080, Navigation::Auto, 15),
            (240, 400, Navigation::Auto, 3),
            (90, 70, Navigation::Auto, 1),
            (400, 240, Navigation::Sixteenth, 16),
        ] {
            request.preview.width = width;
            request.preview.height = height;
            request.quality.navigation = setting;
            cycles.wanted = Some((request.clone(), now));
            cycles.motion = true;
            cycles.started = false;
            cycles.motion_start = None;
            cycles.divider = COARSEST_DIVIDER;
            let (render, moving) = cycles.ready(now, &ctx).unwrap();
            assert!(moving);
            assert_eq!(cycles.job_pixel_size, expected);
            assert_eq!(render.preview.width, width.div_ceil(expected));
            assert_eq!(render.preview.height, height.div_ceil(expected));
        }
    }

    #[test]
    fn cycles_view_camera_changes_cancel_settle_and_keep_the_last_picture() {
        let mut app = app();
        enable_test_view(&mut app);
        let view = app.active_view;
        let ctx = egui::Context::default();
        assert!(app.cycles_frame(&ctx, view, PIXELS).is_none());
        // Hold the worker slot so no real frame can race the assertions.
        let (release, blocked) = std::sync::mpsc::channel::<()>();
        app.storm_views.cycles.as_mut().unwrap().worker = Some(std::thread::spawn(move || {
            let _ = blocked.recv();
        }));

        let old = requested(&app);
        let cycles = app.storm_views.cycles.as_mut().unwrap();
        assert!(cycles.preview.test_picture_sender()(flat_image()));
        let delivered = cycles.take_picture(&ctx, Instant::now()).unwrap().key;
        let send_late = cycles.preview.test_picture_sender();
        let control = cycles.preview.test_control();
        assert!(send_late(flat_image())); // Queued by the interrupted settle pass.

        app.camera.yaw += 0.3;
        let frame = app
            .cycles_frame(&ctx, view, PIXELS)
            .expect("Cycles colour layer");
        assert_eq!(frame.key, delivered);
        assert!(frame.hide_overlays && app.cycles_hides_overlays());
        assert_ne!(requested(&app).preview.view, old.preview.view);
        assert!(app.cycles_on(view));
        assert!(control.cancelled());
        assert!(!send_late(flat_image()));
        drop(release);
    }

    #[test]
    fn cycles_view_continuous_motion_keeps_delivering_pictures() {
        let mut app = app();
        enable_test_view(&mut app);
        let ctx = egui::Context::default();
        app.cycles_frame(&ctx, app.active_view, PIXELS);
        let mut request = requested(&app);
        let cycles = app.storm_views.cycles.as_mut().unwrap();
        let start = Instant::now();
        let render_time = Duration::from_millis(40);
        request.preview.view.position.x += 1.;
        cycles.update_request(request.clone(), start);
        assert!(cycles.ready(start, &ctx).unwrap().1);
        let mut job = Some((start + render_time, cycles.preview.test_picture_sender()));
        let mut deliveries = 0;

        for frame in 1..15 {
            let now = start + Duration::from_millis(16 * frame);
            if let Some((due, send)) = job.take() {
                if now >= due {
                    // A cancelled receiver drops the picture, as a real job
                    // would when it finishes after a cancellation.
                    let _ = send(flat_image());
                    deliveries += 1;
                } else {
                    job = Some((due, send));
                }
            }
            request.preview.view.position.x += 1.;
            cycles.update_request(request.clone(), now);
            cycles.take_picture(&ctx, now);
            if frame >= 3 {
                let held = cycles.displayed_picture().unwrap();
                assert_eq!(held.key, deliveries);
                assert!(
                    held.hide_overlays,
                    "40 ms worker delivered an obsolete orbit pose"
                );
            }
            // Mirror the real worker slot while the simulated job is busy.
            if job.is_none()
                && let Some((next, motion)) = cycles.ready(now, &ctx)
            {
                assert!(motion);
                assert_eq!(next.preview.view.position, request.preview.view.position);
                job = Some((now + render_time, cycles.preview.test_picture_sender()));
            }
        }
        assert!(deliveries >= 4);
    }

    #[test]
    fn cycles_view_slow_navigation_keeps_the_picture_at_the_readable_limit() {
        let mut app = app();
        enable_test_view(&mut app);
        let ctx = egui::Context::default();
        app.cycles_frame(&ctx, app.active_view, PIXELS);
        let mut request = requested(&app);
        let cycles = app.storm_views.cycles.as_mut().unwrap();
        let now = Instant::now();
        request.preview.view.position.x += 1.;
        cycles.update_request(request.clone(), now);
        cycles.divider = COARSEST_DIVIDER / 2;
        assert!(cycles.ready(now, &ctx).unwrap().1);
        assert!(cycles.preview.test_picture_sender()(flat_image()));
        let slow = now + Duration::from_millis(300);
        let first = cycles.take_picture(&ctx, slow).unwrap();
        assert_eq!(cycles.divider, auto_divider_limit(&request.preview));

        request.preview.view.position.x += 1.;
        cycles.update_request(request.clone(), slow);
        let (coarsest, motion) = cycles.ready(slow, &ctx).unwrap();
        assert!(motion);
        assert_eq!(coarsest.preview.width, 134);
        assert_eq!(coarsest.preview.height, 80);
        let send = cycles.preview.test_picture_sender();
        let later = slow + Duration::from_millis(300);
        request.preview.view.position.x += 1.;
        cycles.update_request(request.clone(), later);
        assert!(cycles.ready(later, &ctx).is_none());
        assert_eq!(cycles.displayed_picture().unwrap().key, first.key);

        let mut smaller = flat_image();
        smaller.width = 1;
        smaller.height = 1;
        smaller.rgba.truncate(4);
        assert!(send(smaller));
        let settled = later + SETTLE;
        cycles.update_request(request.clone(), settled);
        let second = cycles.take_picture(&ctx, settled).unwrap();
        assert!(second.key > first.key);
        assert_eq!(second.width, 1);
        assert_eq!(cycles.divider, auto_divider_limit(&request.preview));
        assert_eq!(cycles.ready(settled, &ctx), Some((request, false)));
        assert!(cycles.displayed_picture().unwrap().hide_overlays);
        assert!(cycles.preview.test_picture_sender()(flat_image()));
        cycles.take_picture(&ctx, settled);
        assert!(!cycles.displayed_picture().unwrap().hide_overlays);
    }

    #[test]
    fn cycles_view_scene_and_size_changes_discard_navigation_pictures() {
        let mut app = app();
        let ctx = egui::Context::default();
        enable_test_view(&mut app);
        app.cycles_frame(&ctx, app.active_view, PIXELS);
        let request = requested(&app);
        let changes: [fn(&mut ViewRequest); 2] = [
            |request| request.preview.scene_serial += 1,
            |request| request.preview.width += 1,
        ];
        for change in changes {
            let mut cycles = CyclesView::new(app.active_view);
            let now = Instant::now();
            cycles.update_request(request.clone(), now);
            let mut moving = request.clone();
            moving.preview.view.position.x += 1.;
            cycles.update_request(moving.clone(), now);
            assert!(cycles.ready(now, &ctx).unwrap().1);
            assert!(cycles.preview.test_picture_sender()(flat_image()));
            assert!(cycles.take_picture(&ctx, now + FAST_FRAME).is_some());
            let send = cycles.preview.test_picture_sender();
            let control = cycles.preview.test_control();
            assert!(send(flat_image()));
            change(&mut moving);
            cycles.update_request(moving, now + FAST_FRAME);
            assert!(cycles.take_picture(&ctx, now + FAST_FRAME).is_none());
            assert!(cycles.displayed_picture().is_none());
            assert!(control.cancelled());
        }
    }

    #[test]
    fn cycles_view_navigation_starts_small_then_refines_the_same_pose() {
        let mut app = app();
        enable_test_view(&mut app);
        let ctx = egui::Context::default();
        app.cycles_frame(&ctx, app.active_view, PIXELS);
        let mut request = requested(&app);
        request.preview.view.position.x += 1.;
        let cycles = app.storm_views.cycles.as_mut().unwrap();
        let now = Instant::now();
        cycles.divider = FINEST_DIVIDER; // Left over from a fast previous orbit.
        cycles.update_request(request.clone(), now);
        let (small, motion) = cycles.ready(now, &ctx).unwrap();
        assert!(motion);
        assert_eq!(
            [small.preview.width, small.preview.height],
            PIXELS.map(|n| n.div_ceil(3))
        );
        assert_eq!(small.preview.samples, 1);
        assert!(!small.preview.denoise);
        assert!(cycles.preview.test_picture_sender()(flat_image()));
        let key = cycles.take_picture(&ctx, now + FAST_FRAME).unwrap().key;

        let settled = now + SETTLE;
        cycles.update_request(request.clone(), settled);
        assert_eq!(cycles.ready(settled, &ctx), Some((request, false)));
        assert_eq!(cycles.displayed_picture().unwrap().key, key);
        assert!(cycles.displayed_picture().unwrap().hide_overlays);
        let mut coarser = flat_image();
        coarser.width = 1;
        coarser.height = 1;
        coarser.rgba.truncate(4);
        assert!(cycles.preview.test_picture_sender()(coarser));
        assert_eq!(cycles.take_picture(&ctx, settled).unwrap().key, key);
        assert!(cycles.preview.test_picture_sender()(flat_image()));
        cycles.take_picture(&ctx, settled);
        assert!(!cycles.displayed_picture().unwrap().hide_overlays);
    }

    #[test]
    fn cycles_view_split_pane_starts_on_a_physical_pixel() {
        let mut app = app();
        app.split_view();
        enable_test_view(&mut app);
        let ctx = egui::Context::default();
        ctx.data_mut(|data| data.insert_temp(egui::Id::new("simulation-scale"), 2_f32));
        draw(&mut app, &ctx, vec2(981.375, 705.75), vec![]);
        let rect = app.view_rects[&app.active_view];
        assert!(rect.is_positive());
        for point in [rect.left(), rect.top(), rect.right(), rect.bottom()] {
            let physical = point * ctx.pixels_per_point();
            assert_eq!(physical, physical.round());
        }
    }

    #[test]
    fn cycles_view_partial_blocks_preserve_the_camera_ray_at_every_pixel() {
        let mut app = app();
        enable_test_view(&mut app);
        let [w, h] = [13_u32, 9_u32];
        app.cycles_frame(&egui::Context::default(), app.active_view, [w, h]);
        let original = requested(&app).preview;
        let d = 4;
        let low = navigation_request(original.clone(), d);
        let aspect = f64::from(low.width) / f64::from(low.height);
        let tan = original.view.half_height_tan;
        for y in 0..h {
            for x in 0..w {
                // Follow the ray through this display pixel's centre onto
                // the actual (padded and shifted) low-resolution camera film.
                let ray_x = (2. * (f64::from(x) + 0.5) - f64::from(w)) * tan / f64::from(h);
                let ray_y = (f64::from(h) - 2. * (f64::from(y) + 0.5)) * tan / f64::from(h);
                let u = (1. + ray_x / (low.view.half_height_tan * aspect) - low.view.shift[0]) / 2.;
                let v = (1. - ray_y / low.view.half_height_tan + low.view.shift[1]) / 2.;
                assert_eq!((u * f64::from(low.width)) as u32, x / d);
                assert_eq!((v * f64::from(low.height)) as u32, y / d);
            }
        }
    }

    #[test]
    fn cycles_view_fast_edits_render_live_and_slow_edits_wait() {
        let mut app = app();
        enable_test_view(&mut app);
        let view = app.active_view;
        let ctx = egui::Context::default();
        app.cycles_frame(&ctx, view, PIXELS);
        let first = requested(&app);
        app.editor.scene.selection.item = None;
        app.cycles_frame(&ctx, view, PIXELS);
        assert_eq!(requested(&app), first);

        app.editor.scene.items[0].transform.translation.x += 0.5;
        assert!(app.cycles_frame(&ctx, view, PIXELS).is_none());
        let cycles = app.storm_views.cycles.as_mut().unwrap();
        let (want, since) = cycles.wanted.clone().unwrap();
        assert_ne!(want.preview.scene_serial, first.preview.scene_serial);
        assert_eq!(want.preview.view, first.preview.view);
        assert!(cycles.ready(since, &ctx).is_none());
        assert_eq!(
            cycles.ready(since + SETTLE, &ctx),
            Some((want.clone(), false))
        );

        cycles.export_fast.store(true, Ordering::Relaxed);
        let mut edit = want;
        edit.preview.scene_serial += 1;
        let now = since + SETTLE;
        cycles.update_request(edit, now);
        let (small, motion) = cycles.ready(now, &ctx).unwrap();
        assert!(motion);
        assert_eq!(small.preview.width, 134);
    }

    #[test]
    fn cycles_view_settings_reach_every_session_pass() {
        let mut app = app();
        enable_test_view(&mut app);
        app.preview.saved.samples = 19;
        app.preview.saved.denoise = false;
        app.editor.scene.render.diffuse_depth = 5;
        let ctx = egui::Context::default();
        app.cycles_frame(&ctx, app.active_view, PIXELS);
        let scene = &app.editor.scene;
        let before = requested(&app).settings(scene, false);
        assert_eq!(before.samples, preview::DEFAULT_SAMPLES);
        assert_eq!(before.adaptive_threshold, preview::DEFAULT_THRESHOLD);
        assert!(before.denoise && before.light_paths.shadows);
        assert_eq!(before.rays.depths[0], 5);
        assert!(before.light_paths.bounce_limits(before.rays.depths)[1] > 0);
        assert_eq!(before.rays.caustics, [false; 2]);

        app.execute("operandi.view.cyclesSettings samples:37 noiseThreshold:0.2 denoise:false shadows:false reflections:false refraction:false totalBounces:6 diffuseBounces:2 glossyBounces:3 transmissionBounces:4 caustics:true navigationResolution:1/16 textureCap:512");
        app.cycles_frame(&ctx, app.active_view, PIXELS);
        let request = requested(&app);
        let scene = &app.editor.scene;
        for (coarse, samples, threshold) in [(false, 37, 0.2), (true, 1, 0.)] {
            let settings = request.settings(scene, coarse);
            assert_eq!(settings.samples, samples);
            assert_eq!(settings.adaptive_threshold, threshold);
            assert!(!settings.denoise);
            assert!(!settings.light_paths.shadows);
            assert_eq!(settings.rays.max_bounces, 6);
            assert_eq!(settings.rays.depths, [2, 3, 4]);
            assert_eq!(
                settings.light_paths.bounce_limits(settings.rays.depths),
                [2, 0, 0]
            );
            assert_eq!(settings.rays.caustics, [true; 2]);
            assert_eq!(settings.texture_size_limit, 512);
        }

        let cycles = app.storm_views.cycles.as_mut().unwrap();
        let mut moved = request;
        moved.preview.view.position.x += 1.;
        let now = Instant::now();
        cycles.update_request(moved, now);
        let (nav, moving) = cycles.ready(now, &ctx).unwrap();
        assert!(moving);
        assert_eq!(
            [nav.preview.width, nav.preview.height],
            PIXELS.map(|n| n / 16)
        );
        assert_eq!(nav.preview.samples, 1);
    }

    #[test]
    fn cycles_view_subdivision_cap_reduces_export_without_editing_the_scene() {
        use operandi_core::subdivision::{Toggle, toggle};
        let mut app = app();
        let item = &mut app.editor.scene.items[0];
        let all: Vec<u32> = (0..item.mesh.faces.len() as u32).collect();
        item.mesh = toggle(&item.mesh, &all, Toggle::CatmullClark)
            .unwrap()
            .into();
        let scene = &app.editor.scene;
        let triangles = |scene: &Scene| {
            operandi_cycles::scene_meshes_at(scene, false).unwrap()[0]
                .triangles
                .len()
        };
        assert_eq!(triangles(scene), 6 * 32);
        assert_eq!(triangles(&capped_scene(scene, 1)), 6 * 8);
        assert_eq!(triangles(scene), 6 * 32);
    }

    #[test]
    fn cycles_view_orthographic_and_camera_fallbacks_discard_the_request() {
        let mut app = app();
        enable_test_view(&mut app);
        let view = app.active_view;
        let ctx = egui::Context::default();
        app.cycles_frame(&ctx, view, PIXELS);
        app.camera.view = View::Top;
        assert!(app.cycles_frame(&ctx, view, PIXELS).is_none());
        let cycles = app.storm_views.cycles.as_ref().unwrap();
        assert!(cycles.wanted.is_none());
        assert_eq!(cycles.note, Some(PERSPECTIVE_ONLY));

        app.camera.view = View::Perspective;
        app.camera.through = true;
        assert!(app.cycles_frame(&ctx, view, PIXELS).is_none());
        assert!(app.storm_views.cycles.as_ref().unwrap().wanted.is_none());
    }

    #[cfg(feature = "cycles")]
    #[test]
    fn cycles_view_renders_a_picture_with_the_real_worker() {
        use std::time::Duration;

        let mut app = app();
        app.editor.scene.add_environment().unwrap();
        app.render_preferences.cycles_viewport.quality.samples = 2;
        app.execute("operandi.view.cycles on:true");
        let view = app.active_view;
        let ctx = egui::Context::default();
        let size = [96, 64];
        let deadline = Instant::now() + Duration::from_secs(30);
        loop {
            if let Some(frame) = app.cycles_frame(&ctx, view, size)
                && [frame.width, frame.height] == size
            {
                assert!(
                    frame
                        .rgba
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .any(|pixel| pixel[..3] != [0; 3])
                );
                break;
            }
            let cycles = app.storm_views.cycles.as_ref().unwrap();
            assert_eq!(cycles.preview.error, None);
            assert!(
                Instant::now() < deadline,
                "Cycles viewport worker timed out"
            );
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    fn cycles_view_gpu_upscales_blocks_and_keeps_the_grid_during_orbit() {
        let Some(gpu) = crate::performance_tests::headless_gpu() else {
            eprintln!("Skipped block readback: no graphics adapter");
            return;
        };
        let mut app = app();
        app.viewport_gpu = Some(crate::gpu::ViewportGpu::new(gpu));
        app.camera.pitch = 0.6;
        app.camera.distance = 6.;
        app.display.settings.drawing.grid = false;
        app.display.settings.drawing.grid_axes = false;
        enable_test_view(&mut app);
        let ctx = egui::Context::default();
        let window = vec2(813., 609.);
        draw(&mut app, &ctx, window, vec![]);
        let view = app.active_view;
        let req = requested(&app).preview;
        let size = [req.width, req.height];
        let d = 32;
        assert!(size.iter().any(|n| n % d != 0));
        let [w, h] = size.map(|n| n.div_ceil(d));
        let colour = |x: u32, y: u32| [x as u8, y as u8, 200, 255];
        let rgba = (0..h)
            .flat_map(|y| (0..w).flat_map(move |x| colour(x, y)))
            .collect();
        let cycles = app.storm_views.cycles.as_mut().unwrap();
        cycles.picture = Some(ViewportPicture {
            pixel_size: d,
            width: w,
            height: h,
            key: 1,
            rgba: Arc::new(rgba),
            ..cycles.background.clone()
        });
        app.camera.yaw += 0.1;
        draw(&mut app, &ctx, window, vec![]);
        assert!(app.cycles_hides_overlays());
        let (drawn, bytes) = app.viewport_gpu.as_ref().unwrap().read_view(view).unwrap();
        assert_eq!(drawn, size);
        for (pixel, value) in bytes.as_chunks::<4>().0.iter().enumerate() {
            let x = pixel as u32 % size[0];
            let y = pixel as u32 / size[0];
            assert_eq!(*value, colour(x / d, y / d), "viewport pixel ({x}, {y})");
        }
        app.display.settings.drawing.grid = true;
        draw(&mut app, &ctx, window, vec![]);
        assert!(app.cycles_hides_overlays(), "the picture is still coarse");
        let (drawn, with_grid) = app.viewport_gpu.as_ref().unwrap().read_view(view).unwrap();
        assert_eq!(drawn, size);
        assert!(
            with_grid
                .as_chunks::<4>()
                .0
                .iter()
                .zip(bytes.as_chunks::<4>().0)
                .any(|(grid, background)| grid != background),
            "the enabled grid must be drawn over the coarse orbit picture"
        );
    }

    #[test]
    fn cycles_view_grid_matches_shaded_occlusion() {
        let Some(gpu) = crate::performance_tests::headless_gpu() else {
            eprintln!("Skipped grid readback: no graphics adapter");
            return;
        };
        let mut app = app();
        let ctx = egui::Context::default();
        let size = vec2(800., 600.);
        app.viewport_gpu = Some(crate::gpu::ViewportGpu::new(gpu));
        app.camera.yaw = 0.3;
        app.camera.pitch = 0.6;
        app.camera.distance = 6.;
        app.display.settings.active.style = crate::view_display::Style::Solid;
        app.display.settings.inactive.style = crate::view_display::Style::Solid;
        app.display.settings.active.overlay = crate::view_display::Overlay::None;
        app.display.settings.inactive.overlay = crate::view_display::Overlay::None;
        app.display.settings.drawing.grid = false;
        app.display.settings.drawing.faded_grid = false;
        let capture = |app: &mut Operandi| {
            draw(app, &ctx, size, vec![]);
            app.viewport_gpu
                .as_ref()
                .unwrap()
                .read_view(app.active_view)
                .unwrap()
                .1
        };
        let shaded = capture(&mut app);
        app.display.settings.drawing.grid = true;
        let shaded_grid = capture(&mut app);

        enable_test_view(&mut app);
        draw(&mut app, &ctx, size, vec![]);
        let cycles = app.storm_views.cycles.as_mut().unwrap();
        cycles.started = true;
        assert!(cycles.preview.test_picture_sender()(flat_image()));
        let cycles_grid = capture(&mut app);
        app.display.settings.drawing.grid = false;
        let cycles = capture(&mut app);
        assert!(cycles.as_chunks::<4>().0.contains(&[0, 255, 0, 255]));

        let mut hidden = 0;
        let mut visible = 0;
        for ((shaded, shaded_grid), (cycles, cycles_grid)) in shaded
            .as_chunks::<4>()
            .0
            .iter()
            .zip(shaded_grid.as_chunks::<4>().0)
            .zip(
                cycles
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .zip(cycles_grid.as_chunks::<4>().0),
            )
        {
            if shaded[3] != 255 {
                continue;
            }
            let changed =
                |a: &[u8; 4], b: &[u8; 4]| a.iter().zip(b).any(|(a, b)| a.abs_diff(*b) > 2);
            if shaded == shaded_grid {
                assert!(!changed(cycles, cycles_grid), "grid behind the box");
                hidden += 1;
            } else if changed(shaded, shaded_grid) && changed(cycles, cycles_grid) {
                visible += 1;
            }
        }
        assert!(hidden > 0 && visible > 0, "grid crosses the box");
    }

    #[test]
    fn cycles_view_composites_colour_under_mesh_wire_and_selection() {
        let Some(gpu) = crate::performance_tests::headless_gpu() else {
            return;
        };
        let mut app = app();
        let ctx = egui::Context::default();
        let size = vec2(800., 600.);
        app.viewport_gpu = Some(crate::gpu::ViewportGpu::new(gpu));
        app.camera.yaw += 0.5;
        app.camera.pitch -= 0.35;
        app.run(operandi_core::Command::Mode(operandi_core::Mode::Item));
        let id = app.editor.scene.items[0].id;
        app.editor.scene.select_item(Some(id));
        app.frame(false);
        app.display.settings.active.overlay = crate::view_display::Overlay::None;
        app.display.settings.inactive.overlay = crate::view_display::Overlay::None;
        app.display.settings.drawing.item_mode_wireframe = false;
        app.display.settings.drawing.grid = false;

        enable_test_view(&mut app);
        draw(&mut app, &ctx, size, vec![]);
        let cycles = app.storm_views.cycles.as_mut().unwrap();
        cycles.started = true;
        assert!(cycles.preview.test_picture_sender()(flat_image()));
        draw(&mut app, &ctx, size, vec![]);
        let (_, _, picture) = app.viewport_gpu.as_ref().unwrap().read_views().remove(0);
        assert!(picture.as_chunks::<4>().0.contains(&[0, 255, 0, 255]));
        let selection = crate::theme::viewport::selection();
        assert!(
            picture.as_chunks::<4>().0.iter().any(|pixel| {
                pixel[0].abs_diff(selection.r()) < 40
                    && pixel[1].abs_diff(selection.g()) < 40
                    && pixel[2].abs_diff(selection.b()) < 40
                    && pixel[3] == 255
            }),
            "selection draws over Cycles colour"
        );

        app.editor.scene.select_item(None);
        draw(&mut app, &ctx, size, vec![]);
        let (_, _, picture) = app.viewport_gpu.as_ref().unwrap().read_views().remove(0);
        assert!(picture.as_chunks::<4>().0.contains(&[0, 255, 0, 255]));
        app.display.settings.drawing.item_mode_wireframe = true;
        draw(&mut app, &ctx, size, vec![]);
        let (_, _, with_wire) = app.viewport_gpu.as_ref().unwrap().read_views().remove(0);
        assert_ne!(
            picture, with_wire,
            "the Item mode wire setting changes the Cycles overlay"
        );
        app.set_cycles_view(false);
        draw(&mut app, &ctx, size, vec![]);
        let (_, _, picture) = app.viewport_gpu.as_ref().unwrap().read_views().remove(0);
        assert!(!picture.as_chunks::<4>().0.contains(&[0, 255, 0, 255]));
    }

    /// Jason 2026-12-20: with a backdrop in the scene, Storm's meshes looked
    /// see-through, because the backdrop drew over Storm's picture with no
    /// depth test. Storm's meshes now cover it; its empty background still
    /// shows it (BD-10).
    #[test]
    fn storm_meshes_cover_backdrops() {
        let Some(gpu) = crate::performance_tests::headless_gpu() else {
            eprintln!("Skipped Storm backdrop readback: no graphics adapter");
            return;
        };
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let mut app = Operandi::empty();
        app.viewport_gpu = Some(crate::gpu::ViewportGpu::new(gpu));
        // The live picture is Perspective only: look down at the Top backdrop.
        app.camera.pitch = 1.3;
        app.camera.distance = 6.;
        app.display.settings.drawing.grid = false;
        app.display.settings.drawing.grid_axes = false;
        let dir = std::env::temp_dir().join(format!("operandi-storm-bd-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("orange.png");
        image::RgbImage::from_pixel(8, 8, image::Rgb([255, 128, 0]))
            .save(&path)
            .unwrap();
        app.backdrop_from_file(&path, operandi_core::backdrop::Projection::Top);
        let backdrops = app.editor.scene.items.iter();
        assert!(
            backdrops.filter(|i| i.backdrop.is_some()).count() == 1,
            "{}",
            app.status
        );
        let size = vec2(800., 600.);
        enable_test_view(&mut app);
        draw(&mut app, &ctx, size, vec![]);
        let view = app.active_view;
        let ([w, h], plain) = app.viewport_gpu.as_ref().unwrap().read_view(view).unwrap();
        let centre = |bytes: &[u8]| bytes.as_chunks::<4>().0[((h / 2) * w + w / 2) as usize];
        assert!(
            centre(&plain)[0] > 200,
            "the backdrop is in the middle of the view"
        );
        // Storm's picture, all one thing: a mesh near the camera, or its
        // empty background (no distance).
        const MESH: [u8; 4] = [0, 0, 255, 255];
        const EMPTY: [u8; 4] = [90, 90, 90, 255];
        let mut storm_shows = |colour: [u8; 4], z: f32, key: u64| {
            let pixels = (w * h) as usize;
            let rgba = colour.repeat(pixels);
            let depth = z.to_le_bytes().repeat(pixels);
            let cycles = app.storm_views.cycles.as_mut().unwrap();
            cycles.picture = Some(ViewportPicture {
                key,
                pixel_size: 1,
                hide_overlays: false,
                width: w,
                height: h,
                rgba: Arc::new(rgba),
                depth: Some(Arc::new(depth)),
                perspective: false,
                near_or_range: 100.,
                own_sky: true,
            });
            // At this pose and full size: Operandi's overlays draw with it
            // (otherwise the view shows only the picture).
            cycles.picture_current = true;
            draw(&mut app, &ctx, size, vec![]);
            let (_, bytes) = app.viewport_gpu.as_ref().unwrap().read_view(view).unwrap();
            centre(&bytes)
        };
        assert_eq!(
            storm_shows(MESH, 1., 1),
            MESH,
            "Storm's mesh covers the backdrop"
        );
        assert_ne!(
            storm_shows(EMPTY, f32::INFINITY, 2),
            EMPTY,
            "the backdrop shows over the background"
        );
    }

    /// Jason 2026-12-21: with no environment in the scene, Storm's empty
    /// background no longer paints a sky of its own over the view: the
    /// view's own background shows there. With an environment, Storm's sky
    /// stays.
    #[test]
    fn storm_without_an_environment_shows_the_view_background() {
        let Some(gpu) = crate::performance_tests::headless_gpu() else {
            eprintln!("Skipped Storm background readback: no graphics adapter");
            return;
        };
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let mut app = Operandi::empty();
        app.viewport_gpu = Some(crate::gpu::ViewportGpu::new(gpu));
        app.camera.pitch = 1.3;
        app.camera.distance = 6.;
        app.display.settings.drawing.grid = false;
        app.display.settings.drawing.grid_axes = false;
        let size = vec2(800., 600.);
        enable_test_view(&mut app);
        draw(&mut app, &ctx, size, vec![]);
        let view = app.active_view;
        let ([w, h], plain) = app.viewport_gpu.as_ref().unwrap().read_view(view).unwrap();
        let centre = |bytes: &[u8]| bytes.as_chunks::<4>().0[((h / 2) * w + w / 2) as usize];
        const SKY: [u8; 4] = [200, 210, 220, 255];
        let mut storm_shows = |own_sky: bool, key: u64| {
            let pixels = (w * h) as usize;
            let cycles = app.storm_views.cycles.as_mut().unwrap();
            cycles.picture = Some(ViewportPicture {
                key,
                pixel_size: 1,
                hide_overlays: false,
                width: w,
                height: h,
                rgba: Arc::new(SKY.repeat(pixels)),
                depth: Some(Arc::new(f32::INFINITY.to_le_bytes().repeat(pixels))),
                perspective: false,
                near_or_range: 100.,
                own_sky,
            });
            cycles.picture_current = true;
            draw(&mut app, &ctx, size, vec![]);
            let (_, bytes) = app.viewport_gpu.as_ref().unwrap().read_view(view).unwrap();
            centre(&bytes)
        };
        assert_eq!(
            storm_shows(true, 1),
            SKY,
            "with an environment, Storm's sky"
        );
        assert_eq!(
            storm_shows(false, 2),
            centre(&plain),
            "without one, the view's own background"
        );
    }
}
