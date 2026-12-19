//! Owned offscreen viewport resources. A scene snapshot is projected to clip
//! vertices by the UI adapter; wgpu owns rasterization, occlusion and depth.
//! Resources are replaced on physical resize; queue submission precedes egui's
//! sampling submission. wgpu retains submitted resources until GPU completion.
mod advanced_shadows;
#[cfg(test)]
mod budget_probe;
mod depth_peel;
mod progressive_aa;
mod raster_aa;
pub(crate) use progressive_aa::{Aperture, DOF_FRAMES, ProgressiveSampling};
mod render_device;
mod render_stills;
mod screen_reflections;
mod ssao;
mod storm_marks;
pub(crate) mod view_colour;

use self::advanced_shadows::ShadowMap;
use crate::gpu_arena::{Arena, Runs, Store};
use crate::gpu_chunks::VertexChunks;
use crate::view::advanced_view::{self, Anisotropic, Detail, DisplayOverride, Dither};
use eframe::egui::{Color32, TextureId};
use egui_wgpu::wgpu;
pub struct Vertex {
    pub position: [f32; 3],
    pub color: Color32,
}
struct Target {
    visibility: super::budget_depth::Depth,
    filter: wgpu::FilterMode,
    size: [u32; 2],
    color: wgpu::Texture,
    depth: wgpu::Texture,
    multisampled: Option<wgpu::Texture>,
    id: TextureId,
    /// Item mode's silhouette mask, made when the view first outlines an
    /// item (item_outline_gpu.rs).
    outline: Option<crate::item_outline_gpu::OutlineTarget>,
    progressive_aa: Option<progressive_aa::History>,
    ssao: Option<ssao::Scratch>,
    screen_reflections: Option<screen_reflections::Snapshot>,
    peel: Option<depth_peel::Scratch>,
    /// The key of the picture it holds (frame_key.rs); `None` for a
    /// picture that can't be shown again as it is.
    drawn: Option<u64>,
}
/// How one group of items draws in a view (view_display.rs): its style,
/// overlay and smoothing, as the shader's `Look` uniform.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub style: crate::view_display::Style,
    pub overlay: crate::view_display::Overlay,
    /// 0–1.
    pub opacity: f32,
    pub smoothing: bool,
    /// The plain (Uniform overlay) wire draws in this colour instead of the
    /// baked Wireframe: the group's own `wire_color`, or for inactive
    /// meshes the theme's Inactive Wireframe
    /// (ViewDisplay::plain_wire_color). `None`: Wireframe as baked.
    pub plain_wire: Option<Color32>,
    /// The Colored overlay's wire: the group's own `wire_color`, else the
    /// theme's Dark Lines Overlay (black by default, VS-6).
    pub colored: Color32,
    /// The Advanced style's ambient light (Advanced Options > Ambient
    /// Intensity × Ambient Color), 0–1 per channel.
    pub ambient: [f32; 3],
    /// Transparency Overrides (VP-80): the group's polygons see-through.
    pub transparency: crate::view_display::Transparency,
    /// The view's matcap (the Matcap style, matcap.rs).
    pub matcap: crate::matcap::Choice,
    /// HDRI stage 3: the environment picture lighting the Advanced style.
    pub env: EnvLook,
    /// Fade Wireframe on Small Polygons (Preferences > Display): the plain
    /// wire of edges only a few points long fades out (`wire_fade`).
    pub fade_small_wire: bool,
    /// UVT-114 Checker (the view's Display menu; an approved Operandi
    /// extra, uv_checker.rs): fills show the numbered check through their
    /// UVs.
    pub checker: bool,
    /// HT-5 Show Weightmaps and HT-6 Show UV Distortion: the fills' baked
    /// tints show (gpu_scene.rs `Tint`; weights win where both are).
    pub weights: bool,
    pub distortion: bool,
    /// Show Material Transparency (Preferences > Display): see-through
    /// materials let what is behind them show (`glass_on`).
    pub material_transparency: bool,
    pub(crate) advanced: advanced_view::Options,
    pub(crate) ssao_receiver: bool,
    pub(crate) curvature_receiver: bool,
    pub(crate) wire_pixel_size: f32,
    /// Under Storm's picture (#1229): the group draws no fill of its own
    /// except its highlighted polygons, see-through over the picture
    /// (gpu/storm_marks.rs).
    pub(crate) marks_only: bool,
}
/// Fade Wireframe on Small Polygons: an edge drawn shorter than
/// `WIRE_FADE_GONE` points has no wire, one longer than `WIRE_FADE_FULL`
/// points its full wire, and the opacity rises evenly in between. Where a
/// mesh's polygons are smaller than that on screen, the wire would cover
/// them completely (and cost most of the frame).
pub const WIRE_FADE_GONE: f32 = 2.;

/// Fade Wireframe on Small Polygons, for a whole patch surface: one drawn
/// smaller across than `WIRE_FADE_GONE` points draws no wire at all, so
/// the card isn't asked to fade every one of its cage edges away (on a
/// film set seen whole, the wire of items under a pixel across was two
/// thirds of what the card spent on a frame, big-scene-perf 2026-11-29).
/// Its sharp edges and open borders, which the fade keeps, go with it: at
/// that size they are a dot the fill covers. `camera` is the view's uniform
/// (eye, right, up, forward, params, view); `whole` takes the surface's
/// own space to the world; `bounds` are its patches' (`PatchGpu::bounds`).
fn wire_gone(camera: &[f32; 24], whole: glam::DMat4, bounds: Option<([f32; 3], [f32; 3])>) -> bool {
    let Some((lo, hi)) = bounds else {
        return false;
    };
    let (lo, hi) = (
        glam::Vec3::from(lo).as_dvec3(),
        glam::Vec3::from(hi).as_dvec3(),
    );
    let centre = whole.transform_point3((lo + hi) * 0.5);
    let scale = (0..3)
        .map(|i| whole.col(i).truncate().length())
        .fold(0., f64::max);
    let radius = (hi - lo).length() * 0.5 * scale;
    let v =
        |i: usize| glam::DVec3::new(camera[i] as f64, camera[i + 1] as f64, camera[i + 2] as f64);
    let (eye, forward) = (v(0), v(12));
    let (sx, sy) = (camera[16] as f64, camera[17] as f64);
    let (w, h) = (camera[20] as f64, camera[21] as f64);
    let mut across = 2. * radius * (sx * w).max(sy * h) * 0.5;
    if camera[18] > 0.5 {
        let z = (centre - eye).dot(forward);
        if z <= radius {
            return false;
        }
        across /= z;
    }
    across.is_finite() && across < f64::from(WIRE_FADE_GONE)
}
pub const WIRE_FADE_FULL: f32 = 6.;
/// How far apart crowded strokes (wire_crowd.rs) count as being, of their
/// length: paving with bevelled gaps has about five lines a stone each way,
/// of which some lie behind others (Operandi's choice, provisional).
pub const CROWDED_APART: f32 = 0.4;
/// The opacity Instancer boxes keep however small they are on screen: a far
/// field of copies turns into an even grey, not into nothing.
const BOX_FADE_LEAST: f32 = 0.12;
/// Edges where the polygons turn more than this many degrees are sharp and
/// keep their wire (Operandi's choice, provisional).
pub const WIRE_FADE_SHARP: f32 = 40.;
/// The environment picture's light for the Advanced style (HDRI stage 3):
/// its irradiance harmonics (environment_gpu.rs), the world-to-picture
/// rotation (rows) and Intensity. Off: Advanced keeps its flat ambient.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EnvLook {
    pub on: bool,
    pub sh: [[f32; 3]; 9],
    pub to_image: [f32; 9],
    pub intensity: f32,
}
impl EnvLook {
    fn rows(&self, screen_reflections: f32) -> impl Iterator<Item = f32> {
        let sh = self.sh.into_iter().flat_map(|c| [c[0], c[1], c[2], 0.]);
        let r = self.to_image;
        sh.chain([
            r[0], r[1], r[2], 0., r[3], r[4], r[5], 0., r[6], r[7], r[8], 0.,
        ])
        .chain([
            if self.on { 1. } else { 0. },
            self.intensity,
            screen_reflections,
            0.,
        ])
    }
}
/// The scene group binding of the environment picture's blurred copy
/// (HDRI stage 3), after the matcaps.
pub const ENV_BINDING: u32 = crate::matcap::BINDING + 1;
/// The scene group binding of the see-through table (viewport
/// transparency, material_gpu.rs `MaterialGpu::clear_entry`): per material
/// instance, Transparent Color as a tint and how much shows through.
pub const CLEAR_BINDING: u32 = ENV_BINDING + 1;
/// The scene group binding of the picture behind see-through surfaces
/// (`BehindGpu`): refraction shifts what they show of it.
pub const BEHIND_BINDING: u32 = CLEAR_BINDING + 1;
impl Look {
    /// Fade Wireframe on Small Polygons applies: wireframe-only groups
    /// never fade, or a dense mesh would vanish.
    pub fn fades_small_wire(&self) -> bool {
        self.fade_small_wire && self.fills()
    }
    pub fn of(group: crate::view_display::Group) -> Self {
        Self {
            style: group.style,
            overlay: group.overlay,
            opacity: f32::from(group.opacity.min(100)) / 100.,
            smoothing: group.smoothing,
            plain_wire: None,
            colored: crate::theme::viewport::colored_wire(),
            ambient: crate::view_display::Drawing::default().ambient(),
            transparency: group.transparency,
            matcap: crate::matcap::Choice::default(),
            env: EnvLook::default(),
            fade_small_wire: false,
            checker: false,
            weights: false,
            distortion: false,
            material_transparency: false,
            advanced: Default::default(),
            ssao_receiver: false,
            curvature_receiver: false,
            wire_pixel_size: 0.,
            marks_only: false,
        }
    }
    /// Whether see-through materials show through in this look (viewport
    /// transparency, VT-01..05): Show Material Transparency on, in the
    /// Advanced style only (Jason, 2026-11-14, VT-Q01), and not already a
    /// Transparency Override group (VP-80), which draws its own way. Other
    /// styles draw see-through materials solid.
    pub fn glass_on(&self) -> bool {
        self.material_transparency
            && self.advanced.transparency.mode != advanced_view::TransparencyMode::Off
            && !self.see_through()
            && self.style == crate::view_display::Style::Advanced
            && self.advanced.detail == Detail::Full
    }
    /// Whether the group's polygons draw see-through (VP-80).
    pub fn see_through(&self) -> bool {
        self.fills() && self.transparency.on()
    }
    /// The active ([0]) and inactive ([1]) groups' looks in a view, in
    /// selection mode `mode`.
    pub fn pair(
        display: &crate::view_display::ViewDisplay,
        mode: operandi_core::Mode,
    ) -> [Self; 2] {
        let mut advanced = display.settings.drawing.advanced;
        if !advanced_view::visible(&display.settings) {
            advanced.wireframe_aa = advanced_view::WireframeAa::System;
        }
        [true, false].map(|active| {
            let group = display.group(active).unwrap_or(display.settings.inactive);
            Self {
                plain_wire: display.plain_wire_color(active),
                colored: group
                    .wire_color
                    .map_or_else(crate::theme::viewport::colored_wire, |[r, g, b]| {
                        Color32::from_rgb(r, g, b)
                    }),
                ambient: display.settings.drawing.ambient(),
                matcap: display.settings.drawing.matcap,
                advanced,
                ..Self::of(display.effective(group, mode))
            }
        })
    }
    /// The Look's last three rows: the Advanced material and effect
    /// switches, then the colour space (view_colour.wgsl).
    pub(crate) fn advanced_uniform(&self) -> [f32; 12] {
        let flag = |on| if on { 1. } else { 0. };
        [
            self.advanced.detail.index() as f32,
            flag(self.advanced.textures),
            flag(self.advanced.normal_maps),
            flag(self.advanced.bump_maps),
            flag(self.advanced.dither == Dither::Ordered),
            flag(self.advanced.shadow_filter),
            f32::from(
                self.advanced
                    .area_light_samples
                    .clamp(1, advanced_view::AREA_SAMPLES_MAX),
            ),
            flag(self.ssao_receiver),
            self.advanced.color_space.shader_code(),
            0.,
            0.,
            0.,
        ]
    }

    fn fills(&self) -> bool {
        self.style != crate::view_display::Style::Wireframe
    }
    fn wire(&self) -> bool {
        self.overlay != crate::view_display::Overlay::None && self.opacity > 0.
    }
    /// The uniform's size: mode, wire, two Gooch rows, the polygon hover tint,
    /// the inactive wire's two rows, Advanced's ambient (w: the matcap
    /// layer), then the three transparency rows.
    /// Then the environment light's 13 rows (`EnvLook`), then the wire fade
    /// (on, gone, full, -), then the glass row, then
    /// the plain vertex-map colour slim fill corners take
    /// (fill_slim.rs `plain_map`), the curvature row, two Advanced rows and
    /// the colour space row.
    const SIZE: u64 = (2 + 2 + 1 + 2 + 1 + 3 + 13 + 1 + 1 + 1 + 1 + 3) * 16;
    /// mode (style, smoothing, opacity, overlay), the colored wire, the
    /// live display-style colours and tuning (display_shading.rs), then
    /// `plain` (the Wireframe colour baked into edge vertices; w = 1 to
    /// recolour it) and `inactive` (the colour it becomes).
    fn bytes(&self) -> Vec<u8> {
        self.tinted_bytes([0.; 4])
    }

    fn tinted_bytes(&self, hover_tint: [f32; 4]) -> Vec<u8> {
        let wire = self.colored.to_array();
        let rgb = |c: Color32| {
            let a = c.to_array();
            [a[0], a[1], a[2]].map(|v| f32::from(v) / 255.)
        };
        // As the shader reads an RGBA8 corner colour.
        let rgba = |c: Color32| c.to_array().map(|v| f32::from(v) / 255.);
        let [pr, pg, pb] = rgb(crate::theme::viewport::wireframe());
        let [ir, ig, ib] = rgb(self.plain_wire.unwrap_or(Color32::BLACK));
        let plain = [pr, pg, pb, if self.plain_wire.is_some() { 1. } else { 0. }];
        let inactive = [ir, ig, ib, 1.];
        let overlay = match self.overlay {
            crate::view_display::Overlay::None => 0.,
            crate::view_display::Overlay::Uniform => 1.,
            crate::view_display::Overlay::Colored => 2.,
        };
        [
            self.style.code() as f32,
            if self.smoothing { 1. } else { 0. },
            self.opacity,
            overlay,
            f32::from(wire[0]) / 255.,
            f32::from(wire[1]) / 255.,
            f32::from(wire[2]) / 255.,
            1.,
        ]
        .into_iter()
        .chain(
            crate::display_shading::StyleColors::live()
                .uniform_rows()
                .into_iter()
                .flatten(),
        )
        .chain(hover_tint)
        .chain(plain)
        .chain(inactive)
        .chain(self.ambient)
        .chain([self.matcap.layer() as f32])
        .chain(transparency_rows(&self.transparency).into_iter().flatten())
        .chain(
            self.env
                .rows(self.advanced.screen_reflections.index() as f32),
        )
        .chain([
            // Wireframe-only groups never fade: a dense mesh would vanish.
            if self.fades_small_wire() { 1. } else { 0. },
            WIRE_FADE_GONE,
            WIRE_FADE_FULL,
            WIRE_FADE_SHARP.to_radians().cos(),
        ])
        .chain([
            if self.glass_on() { 1. } else { 0. },
            if self.checker { 1. } else { 0. },
            if self.weights { 1. } else { 0. },
            if self.distortion { 1. } else { 0. },
        ])
        .chain(rgba(crate::graphics::fill_slim::plain_map()))
        .chain([
            self.advanced.fast_curvature(),
            if self.curvature_receiver {
                if self.advanced.curvature_display == advanced_view::CurvatureDisplay::Material {
                    -1.
                } else {
                    1.
                }
            } else {
                0.
            },
            self.advanced.wireframe_aa.shader_code(),
            self.wire_pixel_size,
        ])
        .chain(self.advanced_uniform())
        .flat_map(|f| f.to_le_bytes())
        .collect()
    }
}
/// The Look uniform's transparency rows (VP-80): front colour and opacity,
/// back colour and opacity, then (mode: 0 Normal, 1 Ghost, 2 X-Ray; Flat
/// Shaded; Overlay; 0).
pub fn transparency_rows(t: &crate::view_display::Transparency) -> [[f32; 4]; 3] {
    use crate::view_display::TransparencyMode;
    let row = |c: [u8; 3], opacity: u8| {
        let [r, g, b] = c.map(|v| f32::from(v) / 255.);
        [r, g, b, f32::from(opacity.min(100)) / 100.]
    };
    let mode = match t.mode {
        TransparencyMode::Normal => 0.,
        TransparencyMode::Ghost => 1.,
        TransparencyMode::XRay => 2.,
    };
    let flag = |on: bool| if on { 1. } else { 0. };
    [
        row(t.front_color, t.front_opacity),
        row(t.back_color, t.back_opacity),
        [mode, flag(t.flat), flag(t.overlay), 0.],
    ]
}
/// Which look an item draws with in a view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LookGroup {
    Active = 0,
    Inactive = 1,
    /// Make Inactive Invisible: kept on the graphics card (other views
    /// may show it) but not drawn here.
    Hidden = 2,
}
/// One item to draw: (item, generation, geometry, blocks changed since the
/// last upload, its look, the matrix its cached geometry is drawn through:
/// identity unless a drag moved the item since the geometry was built).
pub type WorldItem = (
    u64,
    u64,
    std::sync::Arc<crate::gpu_scene::ItemGeometry>,
    Option<crate::gpu_scene::Patch>,
    LookGroup,
    glam::Mat4,
);
/// What one view draws from the meshes kept on the graphics card
/// (gpu_scene.rs): the camera, each item's cached geometry (by generation)
/// and this frame's small overlay (rollover).
/// One mesh's point dots: (item, generation, dots, matrix, first selected
/// dot vertex for the x-ray).
pub type WorldDots = (
    u64,
    u64,
    std::sync::Arc<Vec<crate::gpu_scene::DotVertex>>,
    glam::Mat4,
    u32,
);
/// The polygon to tint in its original material draw. The range counts
/// triangle corners in the resident fill.
#[derive(Debug)]
pub struct PolygonHover {
    item: u64,
    corners: std::ops::Range<u32>,
    group: usize,
    colour: Color32,
}
pub struct WorldDraw {
    pub polygon_hover: Option<PolygonHover>,
    pub camera: [f32; 24],
    pub(crate) raster_samples: Option<u32>,
    pub(crate) progressive: Option<ProgressiveSampling>,
    /// The active and inactive groups' looks.
    pub looks: [Look; 2],
    pub items: Vec<WorldItem>,
    pub overlay: crate::gpu_scene::ItemGeometry,
    /// The look of the item under the rollover.
    pub overlay_look: LookGroup,
    /// Each active mesh's point dots: (item, generation, dots, matrix,
    /// first dot vertex that is a selected point for the x-ray; selected
    /// dots come last, `u32::MAX` for none).
    pub dots: Vec<WorldDots>,
    /// Instancer copies drawn as boxes, per Instancer
    /// (viewport/replica_boxes.rs).
    pub replica_boxes: Vec<crate::viewport::replica_boxes::BoxList>,
    /// Instancer copies drawn by instancing (instance_draw.rs): per batch,
    /// its copies' placements. The batch's geometry is the item of the
    /// same id in `items`, there in `LookGroup::Hidden` so that only the
    /// instanced draws (in the inactive look) show it.
    pub instances: Vec<crate::graphics::instance_draw::InstanceList>,
    /// Show UV Seam: (item, generation, strokes, matrix) per shown item.
    pub seams: Vec<(
        u64,
        u64,
        std::sync::Arc<Vec<crate::gpu_scene::EdgeVertex>>,
        glam::Mat4,
    )>,
    /// The direct lights of this Advanced view and whether to draw shadows.
    pub(crate) lights: Vec<super::viewport_lighting::Light>,
    pub shadows: bool,
    pub(crate) display_override: DisplayOverride,
    /// Selection x-ray (Preferences > Selection > Hidden Selection Opacity):
    /// the items (the active meshes) whose hidden selection shows through
    /// surfaces. The opacity is `camera[23]`; 0 draws no x-ray.
    pub xray_items: Vec<u64>,
    /// Selected edges' strokes for the x-ray (world space).
    pub xray_edges: Vec<crate::gpu_scene::EdgeVertex>,
    /// Show Selected Outline (Viewport Properties > Visibility): the
    /// selected polygons' wire in the selection colour draws.
    pub outline: bool,
    /// Items drawn whole selected (Item mode) from geometry built
    /// unselected (`Selected`).
    pub whole_selected: std::collections::BTreeSet<u64>,
    /// Items pre-highlighted whole (Item mode rollover), drawn as a whole
    /// selected item is but in the rollover colours; a selected item
    /// shows selected.
    pub whole_rollover: std::collections::BTreeSet<u64>,
    /// Items drawn with their silhouette outline in the selection colour
    /// (Item mode, Item Highlight Outline or Outline + Style; UIC-316,
    /// UIC-01), and the item under the pointer outlined in the rollover
    /// colour (item_outline_gpu.rs).
    pub outlined: std::collections::BTreeSet<u64>,
    pub outlined_rollover: std::collections::BTreeSet<u64>,
    /// That outline's width in pixels.
    pub outline_width: f32,
    /// Image layers drawn per pixel (gpu_scene.rs `GpuMaterials`).
    pub materials: Option<std::sync::Arc<crate::gpu_scene::GpuMaterials>>,
    /// HDRI stage 3: the picture whose blurred copy the Advanced style's
    /// reflections see (the looks' `env` say whether they use it).
    pub env_picture: Option<std::sync::Arc<crate::environment_gpu::SkyPicture>>,
    /// MT7 Topology Mode (topology_mode.rs): the active group's wire and
    /// the active meshes' points draw over everything (no depth test).
    pub topology: bool,
    /// Items of kinds that aren't meshes, for their renderers
    /// (item_kinds_gpu.rs): VDB Volumes.
    pub kinds: Vec<crate::item_kinds_gpu::KindDraw>,
}
/// wgpu's instance flags: its build defaults and WGPU_* variables, but on
/// Windows without `DEBUG` unless `WGPU_DEBUG=1` asks for it. `DEBUG` makes
/// DirectX 12 compile shaders unoptimised, and FXC then aborts on the
/// procedural pattern shaders ("internal error: compilation aborted
/// unexpectedly"). It only changes development builds; releases leave
/// `DEBUG` off anyway.
pub fn instance_flags() -> wgpu::InstanceFlags {
    let mut flags = wgpu::InstanceFlags::from_build_config();
    if cfg!(windows) {
        flags.remove(wgpu::InstanceFlags::DEBUG);
    }
    flags.with_env()
}
/// Frames the GPU may queue before the app waits: wgpu's default of two.
/// One (tried 2026-12-01, PR #272) showed a click a frame sooner but made
/// resizing the main window sluggish on macOS (the same commit built
/// with two resized smoothly). Keep two there unless resizing gets its
/// own answer.
///
/// Windows takes one (#445): while a window edge is dragged, Windows
/// shows the newest frame the app has presented, and with two queued
/// that frame was drawn for an older window size. The picture then lags
/// the edge: panels on the far side jitter and the strip the window
/// grew by shows black. One queued frame keeps what shows in step with
/// the window. [`frame_latency`] lets `OPERANDI_FRAME_LATENCY` override
/// it, to compare on one machine.
pub const FRAME_LATENCY: u32 = if cfg!(target_os = "windows") { 1 } else { 2 };

/// The most frames the `OPERANDI_FRAME_LATENCY` override may ask for
/// (wgpu accepts 1-3 on every backend).
const MAX_FRAME_LATENCY: u32 = 3;

/// [`FRAME_LATENCY`], or `OPERANDI_FRAME_LATENCY` when it holds 1-3.
pub fn frame_latency() -> u32 {
    latency_from(std::env::var("OPERANDI_FRAME_LATENCY").ok().as_deref())
}

/// The frame latency a `OPERANDI_FRAME_LATENCY` value asks for; anything
/// but a whole number from 1 to [`MAX_FRAME_LATENCY`] keeps the default.
fn latency_from(value: Option<&str>) -> u32 {
    value
        .and_then(|v| v.trim().parse::<u32>().ok())
        .filter(|n| (1..=MAX_FRAME_LATENCY).contains(n))
        .unwrap_or(FRAME_LATENCY)
}

/// The graphics setup the app asks for: egui's, with the adapter's own
/// buffer limits instead of WebGPU's 256 MiB defaults, so a subdivision
/// surface's patches (subd_gpu.rs, ~1.8 GB for 145M triangles) fit in
/// single storage buffers. Only raises limits the adapter has. Queues
/// [`frame_latency`] frames.
pub fn wgpu_configuration() -> egui_wgpu::WgpuConfiguration {
    let mut config = egui_wgpu::WgpuConfiguration {
        desired_maximum_frame_latency: Some(frame_latency()),
        ..Default::default()
    };
    if let egui_wgpu::WgpuSetup::CreateNew(create) = &mut config.wgpu_setup {
        create.instance_descriptor.flags = instance_flags();
        let base = create.device_descriptor.clone();
        create.device_descriptor = std::sync::Arc::new(move |adapter| {
            let mut descriptor = base(adapter);
            let have = adapter.limits();
            let want = &mut descriptor.required_limits;
            want.max_buffer_size = want.max_buffer_size.max(have.max_buffer_size);
            want.max_storage_buffer_binding_size = want
                .max_storage_buffer_binding_size
                .max(have.max_storage_buffer_binding_size);
            // The patch shaders read a dozen lists in the vertex stage.
            want.max_storage_buffers_per_shader_stage = want
                .max_storage_buffers_per_shader_stage
                .max(have.max_storage_buffers_per_shader_stage);
            // The fill shader passes 43 values between its stages
            // (gpu_requirements.rs). On OpenGL egui asks for WebGL2's 31,
            // well under what desktop drivers allow, and the fill pipeline
            // was refused (2026-12-12 crash report).
            want.max_inter_stage_shader_components = want
                .max_inter_stage_shader_components
                .max(have.max_inter_stage_shader_components);
            descriptor
        });
        create.native_adapter_selector = Some(std::sync::Arc::new(crate::gpu_backend::select));
    }
    config
}
/// World bounds of a list of fill corners.
fn bounds_of(vertices: &[crate::gpu_scene::WorldVertex]) -> Option<([f32; 3], [f32; 3])> {
    let mut it = vertices.iter().map(|v| v.position);
    let first = it.next()?;
    Some(it.fold((first, first), |(lo, hi), p| {
        (
            [lo[0].min(p[0]), lo[1].min(p[1]), lo[2].min(p[2])],
            [hi[0].max(p[0]), hi[1].max(p[1]), hi[2].max(p[2])],
        )
    }))
}
/// Bounds moved through `m`: the box round its eight moved corners.
fn moved_bounds(
    bounds: Option<([f32; 3], [f32; 3])>,
    m: glam::Mat4,
) -> Option<([f32; 3], [f32; 3])> {
    let (lo, hi) = bounds?;
    if m == glam::Mat4::IDENTITY {
        return bounds;
    }
    (0..8)
        .map(|k| {
            let pick = |axis: usize| {
                if k & (1 << axis) == 0 {
                    lo[axis]
                } else {
                    hi[axis]
                }
            };
            let p = m.transform_point3(glam::Vec3::new(pick(0), pick(1), pick(2)));
            Some((p.to_array(), p.to_array()))
        })
        .fold(None, union)
}
/// The per-item uniform (group 3 of the resident shader, group 1 of the
/// shadow pass): the matrix cached geometry is drawn through and its
/// inverse transpose for normals, then for material programs the inverse
/// of the placement the geometry was built at (stored point → the item's
/// own point) and the transpose of the whole placement (drawn normal →
/// the item's own normal).
struct Placement {
    buffer: wgpu::Buffer,
    group: wgpu::BindGroup,
    matrix: glam::Mat4,
    built: glam::DMat4,
    /// What the shader draws in place of the cached colours
    /// (`Selected`); written after the matrices.
    selected: Selected,
    diffuse_slot: u32,
}
/// A whole selected item, drawn from geometry built unselected: the fill
/// takes the selection fill (as `gpu_scene::Source::base` gives every
/// polygon of a selected item) and, through the highlight placement, the
/// wire draws as the selection highlight. Switching into Item mode or
/// selecting an item then changes a few uniform bytes instead of rebuilding
/// and re-uploading the whole mesh.
#[derive(Clone, Copy, PartialEq)]
struct Selected {
    /// Fill as selected.
    fill: bool,
    /// Strokes as the selection highlight.
    wire: bool,
    /// Mesh wire, which Fade Wireframe on Small Polygons may fade (not the
    /// views' overlays, which share the edge shader).
    mesh: bool,
    /// The least opacity the fade leaves (0 to fade away): Instancer boxes
    /// have no fill to show instead.
    least: f32,
    fill_colour: Color32,
    wire_colour: Color32,
    /// How much of `fill_colour` covers the polygons' own colour, 0-1
    /// (Selection Fill Opacity); 1 for the rollover.
    fill_strength: f32,
}
impl Selected {
    const NONE: Selected = Selected {
        fill: false,
        wire: false,
        mesh: false,
        least: 0.,
        fill_colour: Color32::TRANSPARENT,
        wire_colour: Color32::TRANSPARENT,
        fill_strength: 1.,
    };
    /// Instancer boxes: nothing selected, and their wire fades.
    const FADING_BOXES: Selected = Selected {
        mesh: true,
        least: BOX_FADE_LEAST,
        ..Selected::NONE
    };
    fn bytes(&self) -> Vec<u8> {
        let unit = |c: Color32| c.to_array().map(|v| f32::from(v) / 255.);
        [
            f32::from(u8::from(self.fill)),
            f32::from(u8::from(self.wire)),
            f32::from(u8::from(self.mesh)) + self.least,
            self.fill_strength,
        ]
        .into_iter()
        .chain(unit(self.fill_colour))
        .chain(unit(self.wire_colour))
        .flat_map(f32::to_le_bytes)
        .collect()
    }
}
impl Placement {
    /// Four matrices, then `Selected`'s three rows and the batch material.
    const DIFFUSE_OFFSET: u64 = 256 + 48;
    const SIZE: u64 = Self::DIFFUSE_OFFSET + 16;
    fn new(device: &wgpu::Device, queue: &wgpu::Queue, layout: &wgpu::BindGroupLayout) -> Self {
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Operandi item placement"),
            size: Self::SIZE,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Operandi item placement"),
            layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: buffer.as_entire_binding(),
            }],
        });
        let placement = Self {
            buffer,
            group,
            matrix: glam::Mat4::NAN,
            built: glam::DMat4::IDENTITY,
            selected: Selected::NONE,
            diffuse_slot: 0,
        };
        let mut placement = placement;
        placement.set(queue, glam::Mat4::IDENTITY, glam::DMat4::IDENTITY);
        queue.write_buffer(&placement.buffer, 256, &Selected::NONE.bytes());
        placement
    }
    /// Instanced fills use the same material for every copy in the batch.
    fn set_diffuse_slot(&mut self, queue: &wgpu::Queue, slot: u32) {
        if self.diffuse_slot != slot {
            self.diffuse_slot = slot;
            queue.write_buffer(&self.buffer, Self::DIFFUSE_OFFSET, &slot.to_le_bytes());
        }
    }
    /// Write `selected` when it changed.
    fn select(&mut self, queue: &wgpu::Queue, selected: Selected) {
        if self.selected != selected {
            self.selected = selected;
            queue.write_buffer(&self.buffer, 256, &selected.bytes());
        }
    }
    /// Write `m` (and the build placement `built`) when either changed.
    fn set(&mut self, queue: &wgpu::Queue, m: glam::Mat4, built: glam::DMat4) {
        if self.matrix.to_cols_array().map(f32::to_bits) == m.to_cols_array().map(f32::to_bits)
            && self.built.to_cols_array() == built.to_cols_array()
        {
            return;
        }
        self.matrix = m;
        self.built = built;
        let normal = glam::Mat4::from_mat3(glam::Mat3::from_mat4(m).inverse().transpose());
        let local = if built.determinant().abs() > 1e-300 {
            built.inverse().as_mat4()
        } else {
            glam::Mat4::IDENTITY
        };
        let whole = m.as_dmat4() * built;
        let to_local_normal =
            glam::Mat4::from_mat3(glam::DMat3::from_mat4(whole).transpose().as_mat3());
        let bytes: Vec<u8> = m
            .to_cols_array()
            .into_iter()
            .chain(normal.to_cols_array())
            .chain(local.to_cols_array())
            .chain(to_local_normal.to_cols_array())
            .flat_map(f32::to_le_bytes)
            .collect();
        queue.write_buffer(&self.buffer, 0, &bytes);
    }
}
/// How the items using a shared placement draw (`ViewportGpu::shared`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Shared {
    /// Plain mesh fill and wire.
    Mesh,
    /// A whole selected item's fill (`Selected::fill`).
    WholeFill,
    /// A whole selected item's wire as its outline (`Selected::wire`).
    WholeOutline,
    /// A whole pre-highlighted item's fill (Item mode rollover).
    RolloverFill,
    /// A whole pre-highlighted item's wire as its outline.
    RolloverOutline,
}
/// A matrix as a map key, bit for bit.
fn matrix_key(m: glam::Mat4) -> [u32; 16] {
    m.to_cols_array().map(f32::to_bits)
}
/// The placement uniform's bind group layout.
fn placement_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Operandi item placement"),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        }],
    })
}
fn union(
    a: Option<([f32; 3], [f32; 3])>,
    b: Option<([f32; 3], [f32; 3])>,
) -> Option<([f32; 3], [f32; 3])> {
    match (a, b) {
        (Some((alo, ahi)), Some((blo, bhi))) => Some((
            [alo[0].min(blo[0]), alo[1].min(blo[1]), alo[2].min(blo[2])],
            [ahi[0].max(bhi[0]), ahi[1].max(bhi[1]), ahi[2].max(bhi[2])],
        )),
        (a, None) => a,
        (None, b) => b,
    }
}
/// An item's geometry on the graphics card.
impl ResidentBuffers {
    /// The shared placement a whole item's fill draws through.
    fn fill_kind(&self) -> Shared {
        if self.rollover {
            Shared::RolloverFill
        } else {
            Shared::WholeFill
        }
    }
    /// The shared placement a whole item's outline draws through.
    fn outline_kind(&self) -> Shared {
        if self.rollover {
            Shared::RolloverOutline
        } else {
            Shared::WholeOutline
        }
    }
}
struct ResidentBuffers {
    generation: u64,
    /// The fill and wire, in the shared buffers for a small item
    /// (gpu_arena.rs), so many items draw in a few calls. Items showing
    /// one big mesh hold the same ones (`shared`).
    fill: std::sync::Arc<Store>,
    fill_count: u32,
    /// `fill` holds slim corners (fill_slim.rs), in `slim_fill_arena`
    /// when shared.
    slim: bool,
    edges: std::sync::Arc<Store>,
    edge_count: u32,
    /// `edges` holds one record per stroke (a giant mesh,
    /// gpu_scene.rs `ItemGeometry::strokes`), `edge_count` of them, drawn
    /// as six-corner instances (`StrokePipelines`).
    per_stroke: bool,
    /// The per-stroke wire as a point table and records instead
    /// (wire_pull.rs): `edges` is then empty, `edge_count` still the
    /// strokes.
    pulled: Option<std::sync::Arc<crate::graphics::wire_pull::PullWire>>,
    /// Some fill corner is drawn by a material program, which reads the
    /// item's own placement (`Placement::local`).
    programs: bool,
    /// Some polygon is see-through (`ItemGeometry::clear`): the glass pass
    /// draws the item too.
    clear: bool,
    /// Some polygon has cut-outs (`ItemGeometry::cut`): lighter shadows.
    cut: bool,
    highlight: Option<std::sync::Arc<VertexChunks>>,
    highlight_count: u32,
    /// The highlight one record per stroke instead (a mesh whose wire is
    /// kept that way, gpu_scene.rs `ItemGeometry::highlight_strokes`).
    highlight_strokes: Option<std::sync::Arc<HighlightStrokes>>,
    /// The fill's bounds as built (grown, never shrunk, by drag patches);
    /// `placement` moves them.
    bounds: Option<([f32; 3], [f32; 3])>,
    /// The lists are in the mesh's own space (`ItemGeometry::shared`):
    /// every item drawing this generation holds these same buffers, each
    /// with a placement of its own (`ViewportGpu::lists_on_card`).
    shared: bool,
    /// A big mesh's wire clusters (`ItemGeometry::wire`), with the wire
    /// in buffers of its own; gone once a drag has patched the wire.
    wire: Option<std::sync::Arc<WireGpu>>,
    /// A big mesh's fill clusters (`ItemGeometry::fill_cull`); gone once a
    /// drag has patched the fill.
    fill_cull: Option<std::sync::Arc<crate::gpu_scene::FillCull>>,
    /// Bytes its lists took on the card when sent (`held_bytes`); every
    /// item drawing the same shared lists carries the same figure.
    bytes: u64,
    /// Its own placement, made when first needed: a whole selected item's
    /// fill or one drawn by a material program reads more than the matrix.
    placement: Option<Placement>,
    /// The item is drawn whole selected (or whole pre-highlighted) this
    /// frame.
    whole: bool,
    /// Whole pre-highlighted rather than selected: the rollover colours.
    rollover: bool,
    /// Where the cached geometry draws this frame (identity unless a drag
    /// moved the item since it was built). Items that need nothing else of
    /// their placement draw through a shared one for this matrix
    /// (`ViewportGpu::shared`), so a drag of thousands of items writes one
    /// uniform, not thousands, and their draws join.
    matrix: glam::Mat4,
    /// The placement the geometry was built at (`ItemGeometry::built`).
    built: glam::DMat4,
    /// Subdivision polygons drawn as patches (subd_gpu.rs).
    patches: Option<crate::subd_gpu::PatchGpu>,
}
/// An item's lists on the card: what every item drawing one shared
/// geometry has in common (`ResidentBuffers`' fields of the same names).
struct Lists {
    fill: std::sync::Arc<Store>,
    fill_count: u32,
    slim: bool,
    edges: std::sync::Arc<Store>,
    edge_count: u32,
    per_stroke: bool,
    pulled: Option<std::sync::Arc<crate::graphics::wire_pull::PullWire>>,
    programs: bool,
    clear: bool,
    cut: bool,
    highlight: Option<std::sync::Arc<VertexChunks>>,
    highlight_count: u32,
    /// The highlight one record per stroke instead (a mesh whose wire is
    /// kept that way, gpu_scene.rs `ItemGeometry::highlight_strokes`).
    highlight_strokes: Option<std::sync::Arc<HighlightStrokes>>,
    bounds: Option<([f32; 3], [f32; 3])>,
    built: glam::DMat4,
    shared: bool,
    wire: Option<std::sync::Arc<WireGpu>>,
    fill_cull: Option<std::sync::Arc<crate::gpu_scene::FillCull>>,
    /// Bytes these lists took on the card when sent (`held_bytes`).
    bytes: u64,
}
/// A big mesh's wire clusters on the card (gpu_scene.rs `WireCull`): the
/// clusters, and the corner numbers of the strokes that never fade, six
/// each, in `WireCull::features`' order (none when it has no such
/// strokes).
struct WireGpu {
    cull: std::sync::Arc<crate::gpu_scene::WireCull>,
    features: Option<wgpu::Buffer>,
    /// For a wire kept one record per stroke: the features' records
    /// themselves, in `WireCull::features`' order (instances can't be
    /// picked through an index list).
    feature_strokes: Option<VertexChunks>,
}
impl ResidentBuffers {
    /// These buffers' lists, for one more item to draw.
    fn lists(&self) -> Lists {
        Lists {
            fill: self.fill.clone(),
            fill_count: self.fill_count,
            slim: self.slim,
            edges: self.edges.clone(),
            edge_count: self.edge_count,
            per_stroke: self.per_stroke,
            pulled: self.pulled.clone(),
            programs: self.programs,
            clear: self.clear,
            cut: self.cut,
            highlight: self.highlight.clone(),
            highlight_count: self.highlight_count,
            highlight_strokes: self.highlight_strokes.clone(),
            bounds: self.bounds,
            built: self.built,
            shared: self.shared,
            wire: self.wire.clone(),
            fill_cull: self.fill_cull.clone(),
            bytes: self.bytes,
        }
    }
}
/// The part of a big mesh's wire one view sends (`ViewportGpu::faded_wire`).
struct FadedWire<'a> {
    wire: &'a WireGpu,
    chunks: &'a VertexChunks,
    runs: Vec<crate::gpu_scene::WireRun>,
    /// One record per stroke (`ResidentBuffers::per_stroke`).
    per_stroke: bool,
    /// Drawn from its point table (`ResidentBuffers::pulled`).
    pulled: Option<&'a crate::graphics::wire_pull::PullWire>,
}
impl FadedWire<'_> {
    /// Makes the draw calls, with the pipeline and the groups set.
    fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        use crate::gpu_scene::WireRun;
        let corners = crate::gpu_scene::STROKE_CORNERS as u32;
        if let Some(pulled) = self.pulled {
            for run in &self.runs {
                match run {
                    WireRun::Strokes(r) => pulled.draw(pass, r.clone()),
                    WireRun::Features(r) => pulled.draw_features(pass, r.clone()),
                }
            }
            return;
        }
        if self.per_stroke {
            for run in &self.runs {
                match (run, &self.wire.feature_strokes) {
                    (WireRun::Strokes(r), _) => {
                        self.chunks.draw_instances(pass, corners, r.clone())
                    }
                    (WireRun::Features(r), Some(features)) => {
                        features.draw_instances(pass, corners, r.clone());
                    }
                    (WireRun::Features(_), None) => {}
                }
            }
            return;
        }
        for run in &self.runs {
            match (run, &self.wire.features) {
                (WireRun::Strokes(r), _) => {
                    self.chunks.draw(pass, r.start * corners..r.end * corners);
                }
                (WireRun::Features(r), Some(indices)) => {
                    self.chunks.draw_strokes_indexed(
                        pass,
                        indices,
                        &self.wire.cull.features,
                        r.clone(),
                    );
                }
                (WireRun::Features(_), None) => {}
            }
        }
    }
}
/// Whether `geometry`'s fill goes to the card as slim corners
/// (fill_slim.rs): every corner is plain, and nothing in it is
/// see-through or cut out (those draw through material programs).
fn slim_fill(geometry: &crate::gpu_scene::ItemGeometry) -> bool {
    crate::graphics::fill_slim::allowed()
        && !geometry.clear
        && !geometry.cut
        && crate::graphics::fill_slim::all_plain(
            &geometry.fill,
            crate::graphics::fill_slim::plain_map(),
        )
}
/// `geometry`'s fill on the card: `fill` (its plain triangles' bytes) in
/// the shared buffers or buffers of its own, or, stored by corner
/// numbers, its corners and numbers: shared when it is one small piece,
/// else piece by piece (one copy of a giant mesh's fill at a time).
fn fill_store(
    arena: &mut Arena,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    geometry: &crate::gpu_scene::ItemGeometry,
    fill: &[u8],
    slim: bool,
) -> Store {
    const LABEL: &str = "Operandi resident fill";
    if geometry.indices.is_empty() {
        return Store::upload(arena, device, queue, LABEL, fill);
    }
    let at = |r: &std::ops::Range<u32>| r.start as usize..r.end as usize;
    if let [piece] = &geometry.index_pieces[..] {
        let corners = fill_bytes_in(slim, &geometry.fill[at(&piece.corners)]);
        let numbers = &geometry.indices[at(&piece.indices)];
        if let Some(store) = Store::shared_indexed(arena, device, queue, &corners, numbers) {
            return store;
        }
    }
    Store::indexed(
        device,
        LABEL,
        geometry.index_pieces.iter().enumerate().map(|(k, piece)| {
            // The pieces before this one are on their way: their staging
            // copies go before this one's are made (`let_staging_go`).
            if k > 0 {
                let_staging_go(queue, u64::MAX);
            }
            let corners = fill_bytes_in(slim, &geometry.fill[at(&piece.corners)]);
            let numbers = geometry.indices[at(&piece.indices)]
                .iter()
                .flat_map(|i| i.to_le_bytes())
                .collect();
            (corners, numbers)
        }),
    )
}
/// Bytes of one list past which its staging copies are let go at once
/// (`let_staging_go`): two of the largest pieces a list is sent in
/// (gpu_chunks.rs, 128 MB each).
const STAGING_MOST: u64 = 256 << 20;
/// Lets the queue's staging copies go after `sent` bytes of a list, when
/// that is `STAGING_MOST` or more. A buffer made with its contents is
/// filled through a staging copy of the same size, which the queue keeps
/// until its next submission, so a giant mesh was briefly held twice over
/// on its way to the card: 2.65 GB more for a frame on a
/// 13-million-polygon part, enough to box it on arrival (GPU memory
/// review B11 / O6, 2026-12-04). An empty submission sends what is
/// waiting and frees the copies.
fn let_staging_go(queue: &wgpu::Queue, sent: u64) {
    if sent >= STAGING_MOST {
        queue.submit(std::iter::empty());
    }
}
/// Gives a block back to its arena once no item draws from it.
fn release_store(store: std::sync::Arc<Store>, arena: &mut Arena) {
    if let Ok(store) = std::sync::Arc::try_unwrap(store) {
        store.release(arena);
    }
}
/// Point dots or UV seam strokes of one item on the graphics card.
struct Strokes {
    generation: u64,
    buffer: VertexChunks,
    count: u32,
    placement: Placement,
}
/// One item's point dots or UV seams as this frame draws them
/// (`ViewportGpu::sync_strokes`).
struct StrokeList<'a> {
    id: u64,
    generation: u64,
    count: usize,
    matrix: glam::Mat4,
    stride: u64,
    label: &'a str,
}
impl StrokeList<'_> {
    /// Uploads the strokes (`bytes`) on a new generation; sets their
    /// placement always. The bytes uploaded.
    fn sync(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        layout: &wgpu::BindGroupLayout,
        map: &mut operandi_core::fxhash::FxHashMap<u64, Strokes>,
        bytes: &dyn Fn() -> Vec<u8>,
    ) -> u64 {
        let mut sent = 0;
        if map
            .get(&self.id)
            .is_none_or(|b| b.generation != self.generation)
        {
            let bytes = bytes();
            sent = bytes.len() as u64;
            let buffer = VertexChunks::new(
                device,
                self.label,
                &bytes,
                self.stride,
                wgpu::BufferUsages::VERTEX,
            );
            let placement = map
                .remove(&self.id)
                .map(|b| b.placement)
                .unwrap_or_else(|| Placement::new(device, queue, layout));
            map.insert(
                self.id,
                Strokes {
                    generation: self.generation,
                    buffer,
                    count: self.count as u32,
                    placement,
                },
            );
        }
        if let Some(b) = map.get_mut(&self.id) {
            b.placement.set(queue, self.matrix, glam::DMat4::IDENTITY);
        }
        sent
    }
}
/// Whole selected items: the selection is a uniform, not geometry. The
/// theme's selection colours as one frame's upload reads them.
struct WholeLooks {
    fill_colour: Color32,
    wire_colour: Color32,
    /// Selection Style Wires Only / Fill Opacity 0: no fill, the wire
    /// highlight stays (Preferences > Selection > Highlight).
    fill_strength: f32,
}
impl WholeLooks {
    fn now() -> Self {
        Self {
            fill_colour: crate::theme::viewport::selection_fill(),
            wire_colour: crate::theme::viewport::selection(),
            fill_strength: crate::theme::viewport::selection_fill_strength(),
        }
    }
    fn selected_as(&self, fill: bool, wire: bool) -> Selected {
        Selected {
            fill: fill && self.fill_strength > 0.,
            wire,
            mesh: true,
            least: 0.,
            fill_colour: self.fill_colour,
            wire_colour: self.wire_colour,
            fill_strength: self.fill_strength,
        }
    }
    /// An Instancer's boxes in Item mode: their strokes in the colour a
    /// selected or rolled over item has.
    fn marked(&self, mark: crate::viewport::replica_boxes::Mark) -> Selected {
        use crate::viewport::replica_boxes::Mark;
        let colours = match mark {
            Mark::None => return Selected::FADING_BOXES,
            Mark::Selected => self.selected_as(false, true),
            Mark::Rollover => self.rollover_as(false, true),
        };
        // A marker doesn't fade.
        Selected {
            mesh: false,
            ..colours
        }
    }
    /// Item mode's rollover: the same look in the rollover colours.
    fn rollover_as(&self, fill: bool, wire: bool) -> Selected {
        Selected {
            fill,
            wire,
            mesh: true,
            least: 0.,
            fill_colour: crate::theme::viewport::rollover_face(),
            wire_colour: crate::theme::viewport::rollover(),
            fill_strength: 1.,
        }
    }
}
pub struct ViewportGpu {
    progressive_aa: Option<progressive_aa::Pipelines>,
    optional_surface_headroom: u64,
    reflection_placeholder: screen_reflections::Snapshot,
    /// The OCIO table, or its stand-in (view_colour.rs).
    colour_lut: view_colour::Lut,
    /// Configs whose OCIO table failed to bake (each logged once).
    colour_lut_failed: std::collections::HashSet<String>,
    pub(crate) state: egui_wgpu::RenderState,
    /// The outline pass may bind the depth buffer read-only. Not on
    /// DirectX 12: there that pass's command list fails to close
    /// (E_INVALIDARG) and the device is lost on the first frame (Windows
    /// VM, 2026-11-23), so it loads and stores depth instead. Its
    /// pipelines never write depth, so the picture is the same.
    read_only_depth: bool,
    raster: raster_aa::Raster,
    alternate_raster: Option<raster_aa::Raster>,
    system_samples: u32,
    /// The shadow map's depth pass, for full then slim fills.
    /// Full and slim fills, then the same for Instancer copies drawn by
    /// instancing.
    shadow_pass: [wgpu::RenderPipeline; 4],
    /// See-through casters' lighter shadows (`shadow_clear_pipeline`).
    shadow_clear_pass: wgpu::RenderPipeline,
    shadow_clear_layout: wgpu::BindGroupLayout,
    shadow_sample_layout: wgpu::BindGroupLayout,
    shadow_pass_layout: wgpu::BindGroupLayout,
    shadow_sampler: wgpu::Sampler,
    shadow: ShadowMap,
    // Bytes the card watch can spare for shadow depth maps.
    shadow_budget: u64,
    /// Image layers' textures, parameters and fill pipelines
    /// (material_gpu.rs).
    materials: crate::material_gpu::MaterialGpu,
    /// Group 2 of the resident shader: the shadow map and the materials.
    /// The environment picture's blurred copy (HDRI stage 3).
    env_light: EnvLightGpu,
    reflections_allowed: bool,
    /// What lies behind see-through surfaces, copied before they draw
    /// (refraction, VM-Q06).
    behind: BehindGpu,
    scene_group: wgpu::BindGroup,
    /// The same, through `patch_scene_layout`, for the patch pipelines.
    patch_scene_layout: wgpu::BindGroupLayout,
    patch_scene_group: wgpu::BindGroup,
    /// The Matcap style's matcaps (built-in and loaded), one array layer each.
    matcaps: MatcapGpu,
    /// Point dots per item.
    dot_buffers: operandi_core::fxhash::FxHashMap<u64, Strokes>,
    /// Items whose buffers stay though no view draws them (`park`).
    parked: std::collections::BTreeSet<u64>,
    /// Small items' fill and wire blocks (`ResidentBuffers::fill`, `edges`).
    fill_arena: Arena,
    /// Small slim fills' blocks (fill_slim.rs), drawn with `slim`.
    slim_fill_arena: Arena,
    /// Their copies' placements on the card, by batch
    /// (`WorldDraw::instances`).
    instance_lists:
        operandi_core::fxhash::FxHashMap<u64, crate::graphics::instance_draw::Instances>,
    edge_arena: Arena,
    /// UV seam strokes per item, the same way.
    seam_buffers: operandi_core::fxhash::FxHashMap<u64, Strokes>,
    /// Instancer box lists (`WorldDraw::replica_boxes`).
    box_buffers: operandi_core::fxhash::FxHashMap<u64, Strokes>,
    placement_layout: wgpu::BindGroupLayout,
    /// The identity placement, for this frame's overlays (built at the
    /// item's current placement).
    identity: Placement,
    /// Shared placements by matrix (`ResidentBuffers::matrix`) for mesh
    /// fill and wire that need nothing else of their own placement.
    shared: std::collections::BTreeMap<([u32; 16], Shared), Placement>,
    camera_layout: wgpu::BindGroupLayout,
    look_layout: wgpu::BindGroupLayout,
    /// Camera uniform per view.
    cameras: std::collections::BTreeMap<u32, (wgpu::Buffer, wgpu::BindGroup)>,
    /// Active, inactive and hovered polygon looks per view.
    looks: std::collections::BTreeMap<u32, [(wgpu::Buffer, wgpu::BindGroup); 3]>,
    /// Geometry per item, shared by every view.
    resident: operandi_core::fxhash::FxHashMap<u64, ResidentBuffers>,
    budget_depth: super::budget_depth::Sampler,
    /// One render target per view (views.rs), by view key.
    targets: std::collections::BTreeMap<u32, Target>,
    /// Bytes of cached mesh geometry sent to the graphics card so far
    /// (Window > Frame Time).
    uploaded: u64,
    /// Counts what changes a picture without changing what a draw is
    /// given (a paint stroke's rectangle written into a texture): part of
    /// every picture's key (`card_state`).
    changes: u64,
    /// Draws answered with the picture the view already held (tests).
    reused: u64,
    /// The bytes `upload_lists` has sent, by list (`sent_lists`).
    #[cfg(test)]
    sent: [u64; 4],
    /// Subdivision patches' pipelines (subd_gpu.rs).
    /// `None` on a device below what patches need (`subd_gpu::supported`):
    /// subdivision then draws the ordinary way.
    patch_pipelines: Option<crate::subd_gpu::PatchPipelines>,
}
/// 4× multisampling where the device has it for the view's colour and
/// depth formats, otherwise none.
fn sample_count(adapter: &wgpu::Adapter) -> u32 {
    let msaa = wgpu::TextureFormatFeatureFlags::MULTISAMPLE_X4;
    if [
        wgpu::TextureFormat::Rgba8Unorm,
        wgpu::TextureFormat::Depth32Float,
    ]
    .iter()
    .all(|&f| adapter.get_texture_format_features(f).flags.contains(msaa))
    {
        4
    } else {
        1
    }
}

/// The plain overlay pipelines (position + colour triangles): depth-written
/// triangles, and outlines pulled toward the eye so they sit on surfaces.
fn overlay_pipelines(
    device: &wgpu::Device,
    samples: u32,
) -> (wgpu::RenderPipeline, wgpu::RenderPipeline) {
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("Operandi viewport shader"),
        source: wgpu::ShaderSource::Wgsl(
            r#"
struct VertexOut { @builtin(position) position: vec4<f32>, @location(0) color: vec4<f32> };
@vertex fn vs(@location(0) position: vec3<f32>, @location(1) color: vec4<f32>) -> VertexOut {
 var out: VertexOut; out.position=vec4<f32>(position,1.0); out.color=color; return out;
}
@fragment fn fs(in:VertexOut)->@location(0) vec4<f32>{return in.color;}
"#
            .into(),
        ),
    });
    let attributes = wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x4];
    let make = |depth_write_enabled| {
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Operandi depth-tested viewport"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: 28,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &attributes,
                }],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled,
                depth_compare: wgpu::CompareFunction::LessEqual,
                stencil: Default::default(),
                bias: if depth_write_enabled {
                    Default::default()
                } else {
                    wgpu::DepthBiasState {
                        constant: -2,
                        slope_scale: -1.,
                        clamp: 0.,
                    }
                },
            }),
            multisample: wgpu::MultisampleState {
                count: samples,
                ..Default::default()
            },
            multiview: None,
            cache: None,
        })
    };
    (make(true), make(false))
}

fn patch_pipelines(
    device: &wgpu::Device,
    samples: u32,
    scene_layouts: [&wgpu::BindGroupLayout; 3],
    shadow_layouts: [&wgpu::BindGroupLayout; 2],
) -> Option<crate::subd_gpu::PatchPipelines> {
    crate::subd_gpu::supported(&device.limits()).then(|| {
        crate::subd_gpu::PatchPipelines::new(
            device,
            samples,
            &plain_world_shader(),
            scene_layouts,
            shadow_layouts,
        )
    })
}

impl ViewportGpu {
    pub fn new(state: egui_wgpu::RenderState) -> Self {
        let device = &state.device;
        let samples = sample_count(&state.adapter);
        let placement_layout = placement_layout(device);
        let (shadow_sample_layout, patch_scene_layout, shadow_pass_layout, shadow_pass) =
            shadow_pipeline(device, &placement_layout);
        let (shadow_clear_layout, shadow_clear_pass) =
            shadow_clear_pipeline(device, &shadow_pass_layout, &placement_layout);
        let camera_layout = view_uniform_layout(device, "Operandi view camera");
        let look_layout = view_uniform_layout(device, "Operandi view look");
        let raster = raster_aa::Raster::new(
            &state,
            samples,
            [
                &camera_layout,
                &look_layout,
                &shadow_sample_layout,
                &placement_layout,
            ],
        );
        let identity = Placement::new(device, &state.queue, &placement_layout);
        let shadow_sampler = shadow_sampler(device);
        // A fallback layer keeps the depth binding valid without shadows.
        let shadow = ShadowMap::new(device, 1, 0, None);
        let materials = crate::material_gpu::MaterialGpu::new(device, &state.queue);
        let matcaps = MatcapGpu::new(device, &state.queue);
        let env_light = EnvLightGpu::new(device, &state.queue);
        let behind = BehindGpu::new(device, [1, 1]);
        let reflection_placeholder = screen_reflections::Snapshot::new(device, [0, 0]);
        let colour_lut = view_colour::Lut::placeholder(device);
        let [patch_scene_group, scene_group] =
            [&patch_scene_layout, &shadow_sample_layout].map(|layout| {
                scene_group(
                    device,
                    layout,
                    &shadow,
                    &shadow_sampler,
                    &materials,
                    &matcaps,
                    (
                        &env_light,
                        &behind.view,
                        &reflection_placeholder,
                        &colour_lut,
                    ),
                )
            });
        let patch_pipelines = patch_pipelines(
            device,
            samples,
            [&camera_layout, &look_layout, &patch_scene_layout],
            [&shadow_pass_layout, &shadow_clear_layout],
        );
        Self {
            read_only_depth: state.adapter.get_info().backend != wgpu::Backend::Dx12,
            patch_pipelines,
            shadow_pass,
            shadow_clear_pass,
            shadow_clear_layout,
            shadow_sample_layout,
            shadow_pass_layout,
            shadow_sampler,
            shadow,
            shadow_budget: super::viewport_shadows::FALLBACK_BUDGET,
            optional_surface_headroom: u64::MAX,
            reflection_placeholder,
            colour_lut,
            colour_lut_failed: Default::default(),
            progressive_aa: None,
            materials,
            matcaps,
            env_light,
            reflections_allowed: true,
            behind,
            scene_group,
            patch_scene_layout,
            patch_scene_group,
            state,
            raster,
            alternate_raster: None,
            system_samples: samples,
            dot_buffers: Default::default(),
            parked: Default::default(),
            fill_arena: Arena::with_numbers("Operandi shared fill", FILL_STRIDE),
            slim_fill_arena: Arena::with_numbers(
                "Operandi shared slim fill",
                crate::graphics::fill_slim::SLIM_STRIDE,
            ),
            instance_lists: Default::default(),
            edge_arena: Arena::new("Operandi shared wire", EDGE_STRIDE),
            seam_buffers: Default::default(),
            box_buffers: Default::default(),
            placement_layout,
            identity,
            shared: Default::default(),
            camera_layout,
            look_layout,
            cameras: Default::default(),
            looks: Default::default(),
            resident: Default::default(),
            targets: Default::default(),
            budget_depth: Default::default(),
            uploaded: 0,
            changes: 0,
            reused: 0,
            #[cfg(test)]
            sent: [0; 4],
        }
    }
    /// Writes a stroke's changed rectangle into painted picture `key`'s
    /// texture (`MaterialGpu::patch`); `false` when it isn't on the card.
    pub fn patch_painted(&mut self, key: u64, rect: (u32, u32, u32, u32), rgba: &[u8]) -> bool {
        // The picture changes with nothing a draw is given changing.
        self.changes += 1;
        self.materials.patch(&self.state.queue, key, rect, rgba)
    }
    /// Painted picture `key`'s pixels as the card was sent them (tests).
    #[cfg(test)]
    pub fn painted_pixels(&self, key: u64) -> Option<Vec<u8>> {
        self.materials.painted_pixels(key).map(<[u8]>::to_vec)
    }
    /// Uploads and rectangle writes of image layers so far (speed guards).
    #[cfg(test)]
    pub fn image_traffic(&self) -> (u64, u64) {
        (self.materials.uploads, self.materials.patches)
    }
    /// A material shader is compiling in the background: the views keep
    /// drawing so it shows as soon as it is ready.
    pub fn compiling(&self) -> bool {
        self.materials.compiling()
    }
    /// Compile new material shaders on a background thread (tests switch
    /// it on to check the wait; elsewhere off in tests).
    #[cfg(test)]
    pub fn set_background_compile(&mut self, on: bool) {
        self.materials.background = on;
    }
    /// Items drawing patches (tests).
    #[cfg(test)]
    pub fn patched_items(&self) -> usize {
        self.resident
            .values()
            .filter(|b| b.patches.is_some())
            .count()
    }
    /// Small items' net lists sent to the card so far (tests): one per
    /// net, however many items show it.
    #[cfg(test)]
    pub fn patch_net_uploads(&self) -> u64 {
        self.patch_pipelines
            .as_ref()
            .map_or(0, crate::subd_gpu::PatchPipelines::net_uploads)
    }
    /// Whether `net`'s patches fit this device's buffer limits.
    pub fn patches_fit(&self, net: &operandi_core::subdivision::patches::PatchNet) -> bool {
        self.patch_pipelines.is_some() && crate::subd_gpu::fits(&self.state.device, net)
    }
    /// The patch pipelines; only asked for where patches exist, which
    /// needs them (`patches_fit`).
    fn patch_pipelines(&self) -> &crate::subd_gpu::PatchPipelines {
        self.patch_pipelines
            .as_ref()
            .expect("patches are only made where their pipelines exist")
    }
    /// The views' last pictures, RGBA8 rows, by view (tests compare them).
    #[cfg(test)]
    pub fn read_views(&self) -> Vec<(u32, [u32; 2], Vec<u8>)> {
        self.targets
            .iter()
            .map(|(view, target)| (view, &target.color))
            .map(|(&view, color)| {
                let (size, rgba) = self.read_view_color(color).expect("test view readback");
                (view, size, rgba)
            })
            .collect()
    }

    /// `view`'s last live picture, in premultiplied RGBA8 rows. Waits for the GPU.
    pub fn read_view(&self, view: u32) -> Result<([u32; 2], Vec<u8>), String> {
        let target = self
            .targets
            .get(&view)
            .ok_or("the view has no picture yet")?;
        self.read_view_color(&target.color)
    }

    fn read_view_color(&self, color: &wgpu::Texture) -> Result<([u32; 2], Vec<u8>), String> {
        let device = &self.state.device;
        let [w, h] = [color.width(), color.height()];
        let row_bytes = w * 4;
        let alignment = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let padded = row_bytes.div_ceil(alignment) * alignment;
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Operandi view readback"),
            size: u64::from(padded) * u64::from(h),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            color.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded),
                    rows_per_image: None,
                },
            },
            wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
        );
        let submission = self.state.queue.submit([encoder.finish()]);
        let (send, receive) = std::sync::mpsc::channel();
        buffer
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |result| {
                let _ = send.send(result);
            });
        device
            .poll(wgpu::PollType::Wait {
                submission_index: Some(submission),
                timeout: None,
            })
            .map_err(|e| format!("could not wait for the view's picture: {e}"))?;
        receive
            .try_recv()
            .map_err(|e| format!("could not read the view's picture: {e}"))?
            .map_err(|e| format!("could not map the view's picture: {e}"))?;
        let mapped = buffer.slice(..).get_mapped_range();
        let mut rgba = Vec::with_capacity((row_bytes * h) as usize);
        for row in mapped.chunks_exact(padded as usize) {
            rgba.extend_from_slice(&row[..row_bytes as usize]);
        }
        Ok(([w, h], rgba))
    }
    /// The bytes sent for items' lists so far, by list: where a scene's
    /// graphics memory goes (the big-scene probe prints it).
    #[cfg(test)]
    pub fn sent_lists(&self) -> [(&'static str, u64); 4] {
        let [fill, numbers, wire, highlight] = self.sent;
        [
            ("fill corners", fill),
            ("fill numbers", numbers),
            ("wire", wire),
            ("highlight", highlight),
        ]
    }
    /// Bytes of cached mesh geometry uploaded so far (Frame Time).
    pub fn uploaded_bytes(&self) -> u64 {
        self.uploaded
    }
    /// Mesh draw calls made so far, every view and pass together
    /// (draw_calls.rs). The huge-scene test reads it before and after a
    /// frame; the difference is that frame's calls.
    #[cfg(test)]
    pub fn draw_calls(&self) -> u64 {
        crate::graphics::draw_calls::total()
    }
    /// Uploads the items whose geometry changed (a new generation), whole
    /// or only a drag's changed blocks. Returns the bytes sent.
    fn sync_items(&mut self, items: &[WorldItem]) -> u64 {
        let mut uploaded = 0;
        // Which item holds each shared generation (`lists_on_card`),
        // worked out when an item first needs to know.
        let mut holders: Option<operandi_core::fxhash::FxHashMap<u64, u64>> = None;
        for (id, generation, geometry, patch, _, matrix) in items {
            let current = self.resident.get(id).map(|b| b.generation);
            if current == Some(*generation) {
                if let Some(b) = self.resident.get_mut(id) {
                    b.matrix = *matrix;
                }
                continue;
            }
            // A drag: rewrite only the changed polygons' blocks in place.
            // Every item drawing shared lists shows the change: the
            // others take this generation below when they come by.
            if let Some(patch) = patch
                && current == Some(patch.from)
                && self.patch_fits(*id, geometry, patch)
            {
                uploaded += self.patch_item(*id, *generation, *matrix, geometry, patch);
                if let Some(holders) = &mut holders
                    && geometry.shared
                {
                    holders.remove(&patch.from);
                    holders.insert(*generation, *id);
                }
                continue;
            }
            // A big mesh's lists another item already put on the card:
            // drawn from there, with nothing to send.
            let lists = if geometry.shared {
                let holders = holders.get_or_insert_with(|| self.lists_on_card());
                let lists = holders
                    .get(generation)
                    .and_then(|holder| self.resident.get(holder))
                    .filter(|b| b.generation == *generation)
                    .map(ResidentBuffers::lists);
                holders.insert(*generation, *id);
                lists
            } else {
                None
            };
            // (An item whose lists were given back after an upload,
            // gpu_scene.rs `Resident::release`, never gets here unless
            // the card holds them: the viewport builds it again when it
            // doesn't, view_world.rs `add_items`.)
            debug_assert!(
                lists.is_some() || !geometry.released,
                "released geometry to upload"
            );
            uploaded += self.upload_item(*id, *generation, *matrix, geometry, lists);
        }
        uploaded
    }
    /// The item holding each generation of shared lists
    /// (`ItemGeometry::shared`) on the card.
    fn lists_on_card(&self) -> operandi_core::fxhash::FxHashMap<u64, u64> {
        self.resident
            .iter()
            .filter(|(_, b)| b.shared)
            .map(|(id, b)| (b.generation, *id))
            .collect()
    }
    #[cfg(test)]
    pub(crate) fn anisotropic_enabled(&self) -> bool {
        self.materials.anisotropic_enabled()
    }

    /// Viewport mesh bytes held on the card. Both shared draw lists and
    /// subdivision control nets count once across their placements.
    pub fn held_bytes(&self) -> u64 {
        let mut lists = operandi_core::fxhash::FxHashSet::default();
        let mut nets = operandi_core::fxhash::FxHashSet::default();
        self.resident
            .values()
            .map(|b| {
                let geometry = if !b.shared || lists.insert(b.generation) {
                    b.bytes
                } else {
                    0
                };
                geometry
                    + b.patches
                        .as_ref()
                        .map_or(0, |p| p.mesh_bytes(|key, _| nets.insert(key)))
            })
            .sum()
    }

    /// Last individually owned mesh allocation. Shared draw lists use the
    /// planner's share-weighted triangle estimate.
    pub(super) fn mesh_bytes(&self, id: u64) -> Option<u64> {
        let b = self.resident.get(&id)?;
        let geometry = if b.shared && std::sync::Arc::strong_count(&b.fill) > 1 {
            0
        } else {
            b.bytes
        };
        let bytes = geometry
            + b.patches
                .as_ref()
                .map_or(0, |p| p.mesh_bytes(|_, owners| owners == 1));
        (bytes > 0).then_some(bytes)
    }

    pub(crate) fn begin_budget_frame(&mut self, frame: u64, meshes_shown: bool) {
        self.budget_depth.frame = frame;
        self.budget_depth.meshes_hidden = !meshes_shown;
    }

    pub(super) fn budget_views(&mut self) -> Vec<super::budget_visibility::View<'_>> {
        let can_compute = self
            .state
            .adapter
            .get_downlevel_capabilities()
            .flags
            .contains(wgpu::DownlevelFlags::COMPUTE_SHADERS);
        let pipelines = &mut self.budget_depth.pipelines;
        let _ = self.state.device.poll(wgpu::PollType::Poll);
        self.targets
            .values_mut()
            .filter(|t| {
                !t.visibility.meshes_hidden
                    && self.budget_depth.frame.saturating_sub(t.visibility.frame) <= 1
            })
            .filter_map(|t| {
                if can_compute {
                    let samples = t.depth.sample_count();
                    let pipeline = pipelines[usize::from(samples > 1)].get_or_insert_with(|| {
                        super::budget_depth::pipeline(&self.state.device, samples)
                    });
                    t.visibility.sample(&self.state, pipeline, &t.depth);
                }
                t.visibility.view(t.size)
            })
            .collect()
    }

    /// Whether the card holds shared lists of `generation`, for one more
    /// item to draw (gpu_scene.rs `Resident::adopted`).
    pub fn holds_shared(&self, generation: u64) -> bool {
        self.resident
            .values()
            .any(|b| b.shared && b.generation == generation)
    }
    /// Whether `patch` can be written into item `id`'s fill as it is on
    /// the card: always for a full fill; for a slim one, only when every
    /// corner it rewrites is plain (fill_slim.rs). Otherwise the item is
    /// uploaded whole again, in the form its corners now need.
    fn patch_fits(
        &self,
        id: u64,
        geometry: &crate::gpu_scene::ItemGeometry,
        patch: &crate::gpu_scene::Patch,
    ) -> bool {
        let map = crate::graphics::fill_slim::plain_map();
        self.resident.get(&id).is_none_or(|b| {
            !b.slim
                || (!geometry.clear
                    && !geometry.cut
                    && patch.fill.iter().all(|r| {
                        geometry.fill[r.clone()]
                            .iter()
                            .all(|v| crate::graphics::fill_slim::plain(v, map))
                    }))
        })
    }
    /// The shared buffers an item's fill blocks are in.
    fn fill_arena_of(&self, b: &ResidentBuffers) -> &Arena {
        if b.slim {
            &self.slim_fill_arena
        } else {
            &self.fill_arena
        }
    }
    fn fill_arena_mut(&mut self, slim: bool) -> &mut Arena {
        if slim {
            &mut self.slim_fill_arena
        } else {
            &mut self.fill_arena
        }
    }
    /// Rewrites in place the blocks of item `id` that `patch` changed (the
    /// card holds the generation it starts from), leaving the item at
    /// `generation`. Returns the bytes sent.
    fn patch_item(
        &mut self,
        id: u64,
        generation: u64,
        matrix: glam::Mat4,
        geometry: &crate::gpu_scene::ItemGeometry,
        patch: &crate::gpu_scene::Patch,
    ) -> u64 {
        let device = &self.state.device;
        let queue = &self.state.queue;
        let Some(b) = self.resident.get_mut(&id) else {
            return 0;
        };
        let mut uploaded = 0;
        // Adjacent blocks go up as one write: a large patch was
        // thousands of tiny writes a frame, which slowed long drags.
        let fill_ranges = merged(&patch.fill);
        for range in &fill_ranges {
            b.bounds = union(b.bounds, bounds_of(&geometry.fill[range.clone()]));
            b.programs |= geometry.fill[range.clone()].iter().any(|v| v.program != 0);
        }
        let (stride, write) = fill_form(b.slim);
        uploaded += upload_ranges(
            &b.fill,
            if b.slim {
                &self.slim_fill_arena
            } else {
                &self.fill_arena
            },
            queue,
            &geometry.fill,
            &fill_ranges,
            stride,
            write,
        );
        b.clear = geometry.clear;
        b.cut = geometry.cut;
        // The clusters as the edit left them (gpu_scene.rs
        // `ItemGeometry::keep_clusters`), or none.
        b.fill_cull = geometry.fill_cull.clone();
        let kept = (b.wire.take())
            .filter(|_| b.per_stroke && b.pulled.is_none())
            .zip(geometry.wire.as_ref());
        b.wire = kept
            .and_then(|(wire, cull)| rewire(device, queue, wire, cull, geometry, &patch.features));
        // (A wire kept one record per stroke has its blocks in those.)
        let wire = if b.per_stroke {
            &geometry.strokes
        } else {
            &geometry.edges
        };
        uploaded += upload_ranges(
            &b.edges,
            &self.edge_arena,
            queue,
            wire,
            &merged(&patch.edges),
            EDGE_STRIDE,
            edge_vertex,
        );
        if patch.highlight {
            let (highlight, sent) = highlight_chunks(device, geometry);
            uploaded += sent;
            b.highlight = highlight.map(std::sync::Arc::new);
            b.highlight_count = geometry.highlight.len() as u32;
            let strokes = HighlightStrokes::upload(
                device,
                self.raster.world.pull.as_ref(),
                &geometry.highlight_strokes,
            );
            uploaded += strokes.as_ref().map_or(0, |h| h.bytes);
            b.highlight_strokes = strokes.map(std::sync::Arc::new);
        } else if let Some(buffer) = &b.highlight {
            // Only the moved selected polygons' sides.
            for range in merged(&patch.highlight_ranges) {
                let bytes = edge_bytes(&geometry.highlight[range.clone()]);
                uploaded += bytes.len() as u64;
                buffer.write(queue, range.start as u32, &bytes);
            }
        }
        uploaded += patch_patches(
            device,
            queue,
            self.patch_pipelines.as_ref(),
            &mut b.patches,
            &geometry.patches,
            b.built,
        );
        b.generation = generation;
        b.matrix = matrix;
        uploaded
    }
    /// Uploads item `id`'s whole geometry, in place of what the card held
    /// for it; or, given the `lists` another item put there for the same
    /// shared geometry, draws from those. Returns the bytes sent.
    fn upload_item(
        &mut self,
        id: u64,
        generation: u64,
        matrix: glam::Mat4,
        geometry: &crate::gpu_scene::ItemGeometry,
        lists: Option<Lists>,
    ) -> u64 {
        let mut uploaded = 0;
        let (placement, old_patches) = match self.resident.remove(&id) {
            Some(old) => {
                release_store(old.fill, self.fill_arena_mut(old.slim));
                release_store(old.edges, &mut self.edge_arena);
                (old.placement, old.patches)
            }
            None => (None, None),
        };
        let lists = match lists {
            Some(lists) => lists,
            None => {
                let (lists, sent) = self.upload_lists(geometry);
                uploaded += sent;
                lists
            }
        };
        let device = &self.state.device;
        let queue = &self.state.queue;
        // Patches: the same net only rewrites its looks and placement.
        let patches = geometry.patches.as_ref().map(|draw| {
            if let Some(mut old) = old_patches
                && let Some(sent) =
                    old.update(device, queue, self.patch_pipelines(), draw, geometry.built)
            {
                uploaded += sent;
                return old;
            }
            let (gpu, sent) = crate::subd_gpu::PatchGpu::new(
                device,
                self.patch_pipelines(),
                draw,
                geometry.built,
            );
            uploaded += sent;
            gpu
        });
        self.resident.insert(
            id,
            ResidentBuffers {
                generation,
                fill: lists.fill,
                fill_count: lists.fill_count,
                slim: lists.slim,
                edges: lists.edges,
                edge_count: lists.edge_count,
                per_stroke: lists.per_stroke,
                pulled: lists.pulled,
                programs: lists.programs,
                clear: lists.clear,
                cut: lists.cut,
                highlight: lists.highlight,
                highlight_count: lists.highlight_count,
                highlight_strokes: lists.highlight_strokes,
                bounds: lists.bounds,
                shared: lists.shared,
                wire: lists.wire,
                fill_cull: lists.fill_cull,
                bytes: lists.bytes,
                placement,
                whole: false,
                rollover: false,
                matrix,
                built: lists.built,
                patches,
            },
        );
        uploaded
    }
    /// `geometry`'s fill, wire and highlight sent to the card, and the
    /// bytes that took.
    fn upload_lists(&mut self, geometry: &crate::gpu_scene::ItemGeometry) -> (Lists, u64) {
        let device = &self.state.device;
        let queue = &self.state.queue;
        let (highlight, sent) = highlight_chunks(device, geometry);
        let highlight_strokes = HighlightStrokes::upload(
            device,
            self.raster.world.pull.as_ref(),
            &geometry.highlight_strokes,
        );
        let sent = sent + highlight_strokes.as_ref().map_or(0, |h| h.bytes);
        let_staging_go(queue, sent);
        // An indexed fill is packed piece by piece below instead (one
        // copy of a giant mesh's fill at a time, not all of it).
        let slim = slim_fill(geometry);
        let fill = if geometry.indices.is_empty() {
            fill_bytes_in(slim, &geometry.fill)
        } else {
            Vec::new()
        };
        let per_stroke = !geometry.strokes.is_empty();
        let pulled = self
            .raster
            .world
            .pull
            .as_ref()
            // (Not for a mesh being edited, which keeps its polygons'
            // blocks: an edit rewrites records, and a point table would
            // have to be made again.)
            .filter(|_| {
                per_stroke
                    && geometry.edge_ranges.is_empty()
                    && crate::graphics::wire_pull::wanted()
            })
            .and_then(|pipelines| {
                let features = geometry.wire.as_ref().map_or(&[][..], |w| &w.features);
                let strokes = &geometry.strokes;
                crate::graphics::wire_pull::PullWire::upload(device, pipelines, strokes, features)
            });
        let (edge_store, edge_count, edges_sent) = if let Some(pulled) = &pulled {
            // The store holds nothing: the wire is all in `pulled`.
            let (none, _, _) = stroke_store(device, &[]);
            (none, geometry.strokes.len() as u32, pulled.bytes)
        } else if per_stroke {
            stroke_store(device, &geometry.strokes)
        } else {
            let edges = edge_bytes(&geometry.edges);
            let store = Store::upload(
                &mut self.edge_arena,
                device,
                queue,
                "Operandi resident edges",
                &edges,
            );
            (store, geometry.edges.len() as u32, edges.len() as u64)
        };
        let_staging_go(queue, edges_sent);
        // The wire's clusters, when it is in buffers of its own.
        let wire = geometry
            .wire
            .as_ref()
            .filter(|_| matches!(edge_store, Store::Own(_)))
            .map(|cull| match &pulled {
                // Its features are a list of `pulled`'s own.
                Some(_) => WireGpu {
                    cull: cull.clone(),
                    features: None,
                    feature_strokes: None,
                },
                None => wire_gpu(device, cull, geometry, per_stroke),
            })
            .map(std::sync::Arc::new);
        let numbers = (geometry.indices.len() * std::mem::size_of::<u32>()) as u64;
        let arena = if slim {
            &mut self.slim_fill_arena
        } else {
            &mut self.fill_arena
        };
        let fill_store = fill_store(arena, device, queue, geometry, &fill, slim);
        let lists = Lists {
            fill: std::sync::Arc::new(fill_store),
            fill_count: geometry.fill_corners() as u32,
            slim,
            edges: std::sync::Arc::new(edge_store),
            edge_count,
            per_stroke,
            pulled: pulled.map(std::sync::Arc::new),
            programs: geometry.fill.iter().any(|v| v.program != 0),
            clear: geometry.clear,
            cut: geometry.cut,
            highlight: highlight.map(std::sync::Arc::new),
            highlight_count: geometry.highlight.len() as u32,
            highlight_strokes: highlight_strokes.map(std::sync::Arc::new),
            bounds: bounds_of(&geometry.fill),
            built: geometry.built,
            shared: geometry.shared,
            wire,
            fill_cull: geometry.fill_cull.clone(),
            bytes: 0,
        };
        let fill_sent = geometry.fill.len() as u64 * fill_form(slim).0;
        #[cfg(test)]
        for (total, more) in self
            .sent
            .iter_mut()
            .zip([fill_sent, numbers, edges_sent, sent])
        {
            *total += more;
        }
        let sent = sent + fill_sent + numbers + edges_sent;
        (
            Lists {
                bytes: sent,
                ..lists
            },
            sent,
        )
    }
    /// Uploads `items` now, ahead of `draw`, and sends the writes on their
    /// way: the viewport does it every few hundred megabytes of a big
    /// scene's first frame, then gives the lists back
    /// (gpu_scene.rs `Resident::release`), so the frame never holds the
    /// whole scene three times over (its lists, the queue's staging copies
    /// and the card's buffers; big-scene-perf, 2026-11-29).
    pub fn upload(&mut self, items: &[WorldItem]) {
        let sent = self.sync_items(items);
        self.uploaded += sent;
        // The queue keeps each write's staging copy until the next
        // submission: an empty one lets them go.
        self.state.queue.submit(std::iter::empty());
    }
    /// Whether the card holds `item`'s geometry at `generation`.
    /// Whether a wire kept per stroke is drawn from its point table here
    /// (wire_pull.rs), as an Instancer batch's must be.
    pub fn pulls_wire(&self) -> bool {
        self.raster.world.pull.is_some() && crate::graphics::wire_pull::wanted()
    }
    pub fn holds(&self, item: u64, generation: u64) -> bool {
        self.resident
            .get(&item)
            .is_some_and(|b| b.generation == generation)
    }
    /// Upload items whose geometry changed and drop ones no longer drawn.
    fn sync_resident(&mut self, world: &WorldDraw) {
        self.sync_materials(world);
        for look in &world.looks {
            self.matcaps.ensure(&self.state.queue, look.matcap);
        }
        let sent = self.sync_items(&world.items) + self.sync_strokes(world);
        let whole = WholeLooks::now();
        self.sync_item_placements(world, &whole);
        self.sync_shared_placements(world, &whole);
        self.bind_patch_placements(world);
        self.uploaded += sent;
    }
    /// The items' point dots and UV seams; the bytes uploaded.
    fn sync_strokes(&mut self, world: &WorldDraw) -> u64 {
        let device = &self.state.device;
        let queue = &self.state.queue;
        let layout = &self.placement_layout;
        let mut sent = 0;
        for (id, generation, dots, matrix, _) in &world.dots {
            let list = StrokeList {
                id: *id,
                generation: *generation,
                count: dots.len(),
                matrix: *matrix,
                stride: DOT_STRIDE,
                label: "Operandi resident points",
            };
            sent += list.sync(device, queue, layout, &mut self.dot_buffers, &|| {
                dot_bytes(dots)
            });
        }
        for list in &world.instances {
            let old = self.instance_lists.remove(&list.id);
            let (now, bytes) = crate::graphics::instance_draw::Instances::sync(device, list, old);
            sent += bytes;
            self.instance_lists.insert(list.id, now);
        }
        let whole = WholeLooks::now();
        for boxes in &world.replica_boxes {
            let list = StrokeList {
                id: boxes.id,
                generation: boxes.generation,
                count: boxes.strokes.len(),
                matrix: boxes.matrix,
                stride: EDGE_STRIDE,
                label: "Operandi Instancer boxes",
            };
            sent += list.sync(device, queue, layout, &mut self.box_buffers, &|| {
                edge_bytes(&boxes.strokes)
            });
            if let Some(b) = self.box_buffers.get_mut(&boxes.id) {
                b.placement.select(queue, whole.marked(boxes.mark));
            }
        }
        for (id, generation, seams, matrix) in &world.seams {
            let list = StrokeList {
                id: *id,
                generation: *generation,
                count: seams.len(),
                matrix: *matrix,
                stride: EDGE_STRIDE,
                label: "Operandi resident UV seams",
            };
            sent += list.sync(device, queue, layout, &mut self.seam_buffers, &|| {
                edge_bytes(seams)
            });
        }
        sent
    }
    /// Whole selected items and Item mode's rollover: each item's state,
    /// and the own placement of the items whose material programs read it
    /// (`Placement::local`).
    fn sync_item_placements(&mut self, world: &WorldDraw, whole: &WholeLooks) {
        let device = &self.state.device;
        let queue = &self.state.queue;
        let layout = &self.placement_layout;
        for (id, _, geometry, _, group, _) in &world.items {
            let Some(b) = self.resident.get_mut(id) else {
                continue;
            };
            let selected = world.whole_selected.contains(id);
            b.rollover = !selected && world.whole_rollover.contains(id);
            b.whole = selected || b.rollover;
            // Batches are uploaded as hidden items and drawn separately.
            let slot = if *group == LookGroup::Hidden && self.instance_lists.contains_key(id) {
                world.diffuse_slot(geometry)
            } else {
                0
            };
            if b.programs || slot != 0 || b.placement.as_ref().is_some_and(|p| p.diffuse_slot != 0)
            {
                let p = b
                    .placement
                    .get_or_insert_with(|| Placement::new(device, queue, layout));
                p.set(queue, b.matrix, b.built);
                p.set_diffuse_slot(queue, slot);
                p.select(
                    queue,
                    if b.rollover {
                        whole.rollover_as(true, false)
                    } else if b.whole {
                        whole.selected_as(true, false)
                    } else {
                        Selected {
                            mesh: true,
                            ..Selected::NONE
                        }
                    },
                );
            }
        }
    }
    /// One shared placement per matrix and way of drawing the items use
    /// (`Shared`): selecting every item, or dragging them all, writes a
    /// few uniforms instead of one per item.
    fn sync_shared_placements(&mut self, world: &WorldDraw, whole: &WholeLooks) {
        let device = &self.state.device;
        let queue = &self.state.queue;
        let layout = &self.placement_layout;
        let mut used = std::collections::BTreeSet::new();
        for (id, ..) in &world.items {
            if let Some(b) = self.resident.get(id) {
                let m = matrix_key(b.matrix);
                used.insert((m, Shared::Mesh));
                if b.whole {
                    used.insert((m, b.fill_kind()));
                    used.insert((m, b.outline_kind()));
                }
            }
        }
        self.shared.retain(|key, _| used.contains(key));
        for key in used {
            let p = self
                .shared
                .entry(key)
                .or_insert_with(|| Placement::new(device, queue, layout));
            p.set(
                queue,
                glam::Mat4::from_cols_array(&key.0.map(f32::from_bits)),
                glam::DMat4::IDENTITY,
            );
            p.select(
                queue,
                match key.1 {
                    Shared::Mesh => Selected {
                        mesh: true,
                        ..Selected::NONE
                    },
                    Shared::WholeFill => whole.selected_as(true, false),
                    Shared::WholeOutline => whole.selected_as(true, true),
                    Shared::RolloverFill => whole.rollover_as(true, false),
                    Shared::RolloverOutline => whole.rollover_as(true, true),
                },
            );
        }
    }
    /// Patches draw through the same shared placements (subd_gpu.rs).
    fn bind_patch_placements(&mut self, world: &WorldDraw) {
        let device = &self.state.device;
        for (id, ..) in &world.items {
            let Some(b) = self.resident.get_mut(id) else {
                continue;
            };
            let kinds = [Shared::Mesh, b.fill_kind(), b.outline_kind()];
            let Some(p) = &mut b.patches else { continue };
            let m = matrix_key(b.matrix);
            for (slot, kind) in kinds.into_iter().enumerate() {
                if let Some(shared) = self.shared.get(&(m, kind)) {
                    p.bind_placement(
                        device,
                        &self
                            .patch_pipelines
                            .as_ref()
                            .expect("patches are only made where their pipelines exist")
                            .layout,
                        slot,
                        &shared.buffer,
                    );
                }
            }
        }
    }
    /// The placement an item's fill draws through: the shared identity one
    /// when it is where it was built, not drawn whole selected and has no
    /// material program reading its own placement, so neighbouring items
    /// can join one draw call; else its own.
    fn fill_placement<'a>(&'a self, b: &'a ResidentBuffers) -> &'a wgpu::BindGroup {
        match &b.placement {
            Some(own) if b.programs || own.diffuse_slot != 0 => &own.group,
            _ if b.whole => self.shared_placement(b, b.fill_kind()),
            _ => self.wire_placement(b),
        }
    }
    /// The shared placement for `b`'s matrix drawn as `kind`.
    fn shared_placement<'a>(&'a self, b: &'a ResidentBuffers, kind: Shared) -> &'a wgpu::BindGroup {
        // Every drawn item's matrix has them (`sync_resident`).
        self.shared
            .get(&(matrix_key(b.matrix), kind))
            .map_or(&self.identity.group, |p| &p.group)
    }
    /// The placement an item's plain wire (and shadow) draws through: the
    /// edge and shadow shaders read only the matrix.
    fn wire_placement<'a>(&'a self, b: &'a ResidentBuffers) -> &'a wgpu::BindGroup {
        self.shared_placement(b, Shared::Mesh)
    }
    /// The items whose buffers stay though the drawing view doesn't show
    /// them (gpu_scene.rs `Resident::park`), until the next call.
    pub fn park(&mut self, parked: &std::collections::BTreeSet<u64>) {
        self.parked.clone_from(parked);
    }
    /// Keep only these items' buffers (the scene's visible items), and
    /// the parked ones' (`park`).
    pub fn retain_resident(&mut self, items: &operandi_core::fxhash::FxHashSet<u64>) {
        let gone: Vec<u64> = self
            .resident
            .keys()
            .filter(|id| !items.contains(id) && !self.parked.contains(id))
            .copied()
            .collect();
        if gone.is_empty() && self.dot_buffers.len() + self.seam_buffers.len() == 0 {
            return;
        }
        for id in gone {
            self.release_mesh_buffers(id);
        }
        self.dot_buffers.retain(|id, _| items.contains(id));
        self.seam_buffers.retain(|id, _| items.contains(id));
    }
    pub(super) fn release_mesh_buffers(&mut self, id: u64) {
        self.dot_buffers.remove(&id);
        self.seam_buffers.remove(&id);
        if let Some(b) = self.resident.remove(&id) {
            release_store(b.fill, self.fill_arena_mut(b.slim));
            release_store(b.edges, &mut self.edge_arena);
        }
    }
    /// Keep only these Instancer batches' copy lists
    /// (`InstanceBatches::ids`).
    pub fn retain_instance_lists(&mut self, ids: &std::collections::BTreeSet<u64>) {
        self.instance_lists.retain(|id, _| ids.contains(id));
    }
    /// The Instancer batches this frame draws by instancing, with their
    /// geometry and copies on the card.
    fn instanced_batches<'a>(
        &'a self,
        world: &'a WorldDraw,
    ) -> impl Iterator<
        Item = (
            &'a ResidentBuffers,
            &'a crate::graphics::instance_draw::InstanceBuffer,
        ),
    > + 'a {
        world.instances.iter().flat_map(|l| self.batch_buffers(l))
    }
    /// One batch's geometry with each of its copy buffers.
    fn batch_buffers<'a>(
        &'a self,
        list: &crate::graphics::instance_draw::InstanceList,
    ) -> impl Iterator<
        Item = (
            &'a ResidentBuffers,
            &'a crate::graphics::instance_draw::InstanceBuffer,
        ),
    > + use<'a> {
        let made = self.resident.get(&list.id).zip(
            self.instance_lists
                .get(&list.id)
                .filter(|copies| copies.key == list.key),
        );
        made.into_iter().flat_map(|(geometry, copies)| {
            copies.buffers.iter().map(move |copies| (geometry, copies))
        })
    }
    /// Keep only these Instancer box lists (`ReplicaBoxes::ids`).
    pub fn retain_replica_boxes(&mut self, ids: &std::collections::BTreeSet<u64>) {
        self.box_buffers.retain(|id, _| ids.contains(id));
    }
    /// Keep only these Backdrop pictures' textures (the loaded ones).
    /// Keep only the environment pictures still drawn (by key).
    pub fn retain_skies(&mut self, keys: &std::collections::BTreeSet<u64>) {
        self.rasters_mut()
            .for_each(|raster| raster.sky.retain(keys));
    }
    pub fn retain_backdrops(&mut self, keys: &std::collections::BTreeSet<u64>) {
        self.rasters_mut()
            .for_each(|raster| raster.backdrops.retain(keys));
    }
    /// Free a closed view's render target.
    pub fn forget(&mut self, view: u32) {
        if let Some(old) = self.targets.remove(&view) {
            self.state.renderer.write().free_texture(&old.id);
        }
        self.release_unused_screen_effects();
        self.release_unused_reflection_capture();
        self.release_unused_peel();
        self.cameras.remove(&view);
        self.looks.remove(&view);
        self.forget_storm(view);
        self.raster.kinds.forget_view(view);
    }
    /// Free a view's Storm picture (its Storm shading mode turned off).
    pub fn forget_storm(&mut self, view: u32) {
        self.rasters_mut()
            .for_each(|raster| raster.storm.forget(view));
    }
    pub fn sample_count(&self) -> u32 {
        self.raster.samples
    }
    /// Draws answered with the picture the view already held (GitHub
    /// #510, frame_key.rs).
    #[cfg(test)]
    pub fn reused_draws(&self) -> u64 {
        self.reused
    }
    // One argument per layer of the view, drawn in this order.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        view: u32,
        size: [u32; 2],
        triangles: &[Vertex],
        edges: &[Vertex],
        grids: &[crate::grid::PlaneGrid],
        backdrops: &crate::backdrop_gpu::Frame,
        sky: Option<&crate::environment_gpu::SkyDraw>,
        world: Option<&WorldDraw>,
        picture: Option<&crate::storm_gpu::ViewportPicture>,
    ) -> TextureId {
        // A projected numeric tool preview replaces the resident scene.
        let picture = picture.filter(|frame| frame.depth.is_some() || world.is_some());
        // The grid follows the current camera even while Cycles displays a
        // coarse or stale picture and skips raster scene overlays.
        let (world, triangles, edges) = if picture.is_some_and(|p| p.hide_overlays) {
            (None, &[][..], &[][..])
        } else {
            (world, triangles, edges)
        };
        let size = size.map(|x| x.clamp(1, 8192));
        let opaque_world = world.filter(|_| picture.is_none());
        self.select_raster(opaque_world.and_then(|world| world.raster_samples));
        let cycles_colour = picture.is_some_and(|frame| frame.depth.is_none());
        self.ensure_target(view, size, cycles_colour);
        // Before the picture's key, which counts whether the table is on
        // the card (`card_state`).
        if opaque_world.is_some_and(|world| self.sync_colour_lut(world)) {
            self.rebuild_scene_group();
        }
        let effects = self.prepare_screen_effects(view, size, opaque_world);
        self.prepare_screen_reflections(view, size, opaque_world);
        // GitHub #510: nothing this view draws has changed since its last
        // picture (the pointer moved over another panel, say): show that
        // picture again and send the card nothing.
        let key = self.picture_key(&crate::graphics::frame_key::FrameInputs {
            size,
            triangles,
            edges,
            grids,
            backdrops,
            sky,
            world,
            storm: picture.is_some(),
        });
        self.prepare_peel(view, size, opaque_world);
        let aa = opaque_world.and_then(|world| world.progressive.as_ref());
        let sample = self.prepare_progressive_aa(view, size, key, aa);
        if sample == 0
            && let Some(held) = self.held_picture(view, size, key)
        {
            return held;
        }
        let camera = world.map(|world| world.sample_camera(size, sample));
        if let Some((world, camera)) = world.zip(camera.as_ref()) {
            self.sync_view(view, world, effects, camera, size);
            self.sync_peel_shader(view);
        }
        let (overlay_fill_buffer, overlay_edge_buffer, xray_edge_buffer) =
            self.overlay_buffers(world);
        let under =
            self.prepare_under_layers(view, grids, backdrops, sky, picture, camera.as_ref());
        let tb = self.snapshot_buffer(triangles);
        let eb = self.snapshot_buffer(edges);
        let mut encoder = self
            .state
            .device
            .create_command_encoder(&Default::default());
        if let Some(world) = world {
            self.shadow_pass(world, &mut encoder);
            self.cull_patches(world, &mut encoder);
        }
        let size = self.targets[&view].size;
        let refract =
            !cycles_colour && self.targets[&view].peel.is_none() && self.refraction(world, size);
        // Item mode's silhouette (UIC-316): the view's mask, made the
        // first time it outlines something, and this frame's colours.
        let outlining =
            world.filter(|w| !(w.outlined.is_empty() && w.outlined_rollover.is_empty()));
        if let Some(world) = outlining {
            self.prepare_outline(view, world, size);
        }
        let target = self.targets.get(&view).expect("target allocated above");
        let views = TargetViews {
            cv: target.color.create_view(&Default::default()),
            dv: target.depth.create_view(&Default::default()),
            mv: target
                .multisampled
                .as_ref()
                .map(|t| t.create_view(&Default::default())),
        };
        if let Some(world) = world {
            self.prepare_kinds(view, world, size, &views.dv, &mut encoder);
        }
        let target = self.targets.get(&view).expect("target allocated above");
        self.surface_layers(
            &mut encoder,
            &views,
            target,
            view,
            world,
            &under,
            (&tb, triangles),
            &overlay_fill_buffer,
            cycles_colour,
            refract,
            effects,
            camera.as_ref(),
        );
        // Item kinds' blended parts (VDB Volumes), after every surface and
        // before the wire: no depth attachment, the scene's depth is read
        // in their shaders (item_kinds_gpu.rs).
        if !cycles_colour && world.is_some() && self.raster.kinds.iter().any(|k| k.blends(view)) {
            self.blended_kinds_pass(view, &views, &mut encoder);
        }
        if let Some(world) = outlining
            && let Some(outline) = &target.outline
        {
            self.outline_mask_pass(world, view, outline, &views.dv, &mut encoder);
        }
        let draw_widgets = world.is_none_or(|w| w.display_override != DisplayOverride::NoWidgets);
        let overlay = under.backdrops.as_ref().filter(|b| b.overlay);
        if needs_wire_pass(draw_widgets, views.mv.is_some()) || overlay.is_some() {
            let mut pass = Self::wire_pass(&mut encoder, &views, self.read_only_depth);
            // Cached wireframes first, so this frame's component highlights
            // and the rollover land on top.
            if draw_widgets && let Some(world) = world {
                let outlined = outlining.and(target.outline.as_ref());
                self.draw_wires(&mut pass, world, view, outlined);
            }
            // BD-72/73: Backdrop Overlay pictures over the meshes, their
            // wires and the grid, mixed by each one's Transparency; the
            // selection highlights below still land on top (BD-Q15).
            if let Some(backdrops) = overlay {
                self.raster.backdrops.draw(&mut pass, backdrops);
            }
            if draw_widgets {
                pass.set_pipeline(&self.raster.outlines);
                eb.draw(&mut pass, 0..edges.len() as u32);
                if let (Some(world), Some(buffer)) = (world, &overlay_edge_buffer)
                    && world.display_override == DisplayOverride::None
                {
                    pass.set_bind_group(0, &self.cameras[&view].1, &[]);
                    pass.set_bind_group(1, &self.looks[&view][0].1, &[]);
                    pass.set_bind_group(2, &self.scene_group, &[]);
                    pass.set_bind_group(3, &self.identity.group, &[]);
                    pass.set_pipeline(&self.raster.world.edges);
                    buffer.draw(&mut pass, 0..world.overlay.edges.len() as u32);
                }
                self.draw_replica_boxes(&mut pass, world, view);
                self.draw_dots(&mut pass, world, view);
                // Selection x-ray: where a surface hides the selection, it
                // shows through at the preference's opacity.
                if let Some(world) = world
                    && world.camera[23] > 0.
                {
                    self.draw_xray(&mut pass, world, view, &xray_edge_buffer);
                }
            }
        }
        self.present_picture(view, world, key, sample, &views.cv, encoder)
    }

    fn present_picture(
        &mut self,
        view: u32,
        world: Option<&WorldDraw>,
        key: Option<u64>,
        sample: u8,
        color: &wgpu::TextureView,
        mut encoder: wgpu::CommandEncoder,
    ) -> TextureId {
        let target = self.targets.get_mut(&view).expect("target allocated above");
        if sample > 0 {
            self.progressive_aa.as_ref().unwrap().apply(
                &self.state,
                &mut encoder,
                target.progressive_aa.as_ref().unwrap(),
                color,
                sample,
            );
        }
        self.state.queue.submit([encoder.finish()]);
        target.drawn = key;
        if let Some(history) = &mut target.progressive_aa {
            history.samples = sample;
        }
        target.visibility.camera = world.map(|w| w.camera);
        target.visibility.meshes_hidden = self.budget_depth.meshes_hidden;
        target.visibility.frame = self.budget_depth.frame;
        target.visibility.revision += 1;
        target.id
    }
}
/// Developer override: `OPERANDI_ALWAYS_DRAW=1` in the environment draws
/// every view on every frame, as before GitHub #510. For comparing what
/// the card is asked to do, and for ruling this out if a view ever shows
/// an old picture.
fn always_draws() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("OPERANDI_ALWAYS_DRAW").is_some_and(|v| v == "1"))
}
/// The views of one target's textures: the picture, its depth and, when
/// multisampled, what the passes draw into.
struct TargetViews {
    cv: wgpu::TextureView,
    dv: wgpu::TextureView,
    mv: Option<wgpu::TextureView>,
}

/// The final pass resolves the color texture even with no widgets to draw.
fn needs_wire_pass(draw_widgets: bool, multisampled: bool) -> bool {
    draw_widgets || multisampled
}

/// What draws under the meshes this frame: grids, backdrops, the
/// environment picture and Storm's picture.
struct UnderLayers {
    grids: Vec<wgpu::BindGroup>,
    backdrops: Option<crate::backdrop_gpu::Prepared>,
    sky: Option<crate::environment_gpu::Prepared>,
    picture: Option<crate::storm_gpu::Prepared>,
}

/// The steps of `draw`, in the order it runs them.
impl ViewportGpu {
    fn prepare_under_layers(
        &mut self,
        view: u32,
        grids: &[crate::grid::PlaneGrid],
        backdrops: &crate::backdrop_gpu::Frame,
        sky: Option<&crate::environment_gpu::SkyDraw>,
        picture: Option<&crate::storm_gpu::ViewportPicture>,
        camera: Option<&[f32; 24]>,
    ) -> UnderLayers {
        let cycles_colour = picture.is_some_and(|frame| frame.depth.is_none());
        let grids: Vec<_> = grids
            .iter()
            .map(|g| self.raster.grid.prepare(&self.state.device, g))
            .collect();
        let backdrops_camera = backdrops.camera;
        let backdrops = if cycles_colour {
            None
        } else {
            self.raster
                .backdrops
                .prepare(&self.state.device, &self.state.queue, backdrops)
        };
        // HDRI stage 2: the environment picture behind everything.
        let sky = sky.filter(|_| picture.is_none()).map(|s| {
            self.raster.sky.prepare(
                &self.state.device,
                &self.state.queue,
                camera.unwrap_or(&backdrops_camera),
                s,
            )
        });
        let picture = picture.map(|s| {
            self.raster
                .storm
                .prepare(&self.state.device, &self.state.queue, view, s)
        });
        UnderLayers {
            grids,
            backdrops,
            sky,
            picture,
        }
    }

    /// The key of the picture `inputs` would draw (frame_key.rs), or
    /// `None` when it has to be drawn whatever the view holds: a material
    /// shader is still compiling in the background, so the same inputs
    /// will draw differently once it is ready.
    fn picture_key(&self, inputs: &crate::graphics::frame_key::FrameInputs) -> Option<u64> {
        if self.materials.compiling() || always_draws() {
            return None;
        }
        let mut state = self.card_state();
        if let Some(world) = inputs.world {
            let (size, layers) = self.shadow_allocation(world);
            state = state.rotate_left(17) ^ (u64::from(size) << 32 | u64::from(layers));
        }
        crate::graphics::frame_key::frame_key(inputs, state)
    }
    /// What a draw reads besides what it is given, as one number for the
    /// picture's key: writes into textures already on the card
    /// (`changes`) and the theme's colours, which the selection and
    /// rollover looks and the item outline read as they draw.
    fn card_state(&self) -> u64 {
        use crate::theme::viewport as colours;
        use std::hash::Hasher;
        let mut state = operandi_core::fxhash::FxHasher::default();
        state.write_u64(self.changes);
        state.write_u64(crate::theme::generation());
        state.write_u64(self.colour_lut_key());
        // The colours themselves too: they differ between view kinds
        // (theme.rs `use_scheme`) with the theme unchanged.
        for colour in [
            colours::selection(),
            colours::selection_fill(),
            colours::rollover(),
            colours::rollover_face(),
        ] {
            state.write_u32(u32::from_le_bytes(colour.to_array()));
        }
        state.write_u32(colours::selection_fill_strength().to_bits());
        state.finish()
    }
    /// The picture `view` already holds, when it is the one `key` names at
    /// this size.
    fn held_picture(&mut self, view: u32, size: [u32; 2], key: Option<u64>) -> Option<TextureId> {
        let target = self.targets.get_mut(&view)?;
        if key.is_none() || target.drawn != key || target.size != size {
            return None;
        }
        let id = target.id;
        let visibility = &mut target.visibility;
        visibility.frame = self.budget_depth.frame;
        visibility.meshes_hidden = self.budget_depth.meshes_hidden;
        self.reused += 1;
        Some(id)
    }
    pub(crate) fn reflection_bytes(&self) -> u64 {
        self.env_light
            .prefiltered
            .as_ref()
            .map_or(0, |_| crate::environment_gpu::reflection_bytes())
    }

    /// Returns whether the current driver sample still includes released bytes.
    pub(crate) fn allow_reflections(&mut self, allowed: bool) -> bool {
        if self.reflections_allowed == allowed {
            return false;
        }
        self.reflections_allowed = allowed;
        self.changes = self.changes.wrapping_add(1);
        if !allowed && self.env_light.prefiltered.take().is_some() {
            self.env_light.use_prefiltered = false;
            self.rebuild_scene_group();
            return true;
        }
        false
    }

    fn sync_environment(&mut self, world: &WorldDraw) -> bool {
        // A view without IBL never samples the texture. Keep it available
        // for the other views rather than convolving the same sky again.
        let Some(picture) = &world.env_picture else {
            return false;
        };
        let environment_changed = picture.key != self.env_light.key;
        if environment_changed {
            self.env_light = EnvLightGpu::of(&self.state.device, &self.state.queue, picture);
        }
        let use_prefiltered = self.reflections_allowed
            && world.looks.iter().any(|look| {
                look.style.shadows()
                    && look.advanced.detail.shadows()
                    && look.advanced.rough_reflections
            });
        if use_prefiltered && self.env_light.prefiltered.is_none() {
            self.env_light.prefiltered = Some(crate::environment_gpu::prefiltered_reflections(
                &self.state.device,
                &self.state.queue,
                picture,
            ));
        }
        let binding_changed = self.env_light.use_prefiltered != use_prefiltered;
        self.env_light.use_prefiltered = use_prefiltered;
        environment_changed || binding_changed
    }

    /// This frame's environment light, resident items, camera and looks.
    fn sync_view(
        &mut self,
        view: u32,
        world: &WorldDraw,
        effects: Option<ssao::Effects>,
        camera: &[f32; 24],
        size: [u32; 2],
    ) {
        let anisotropic = world
            .looks
            .iter()
            .find(|look| look.style.shadows())
            .map(|look| {
                if look.advanced.textures {
                    look.advanced.anisotropic
                } else {
                    Anisotropic::Off
                }
            });
        let sampler_changed = self.materials.set_anisotropic(anisotropic);
        let environment_changed = self.sync_environment(world);
        if sampler_changed || environment_changed {
            self.rebuild_scene_group();
        }
        self.sync_resident(world);
        let bytes: Vec<u8> = camera.iter().flat_map(|f| f.to_le_bytes()).collect();
        if !self.cameras.contains_key(&view) {
            let buffer = self.state.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Operandi view camera"),
                size: bytes.len() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let group = self
                .state
                .device
                .create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("Operandi view camera"),
                    layout: &self.camera_layout,
                    entries: &[wgpu::BindGroupEntry {
                        binding: 0,
                        resource: buffer.as_entire_binding(),
                    }],
                });
            self.cameras.insert(view, (buffer, group));
        }
        self.state
            .queue
            .write_buffer(&self.cameras[&view].0, 0, &bytes);
        if !self.looks.contains_key(&view) {
            let make = || {
                let buffer = self.state.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("Operandi view look"),
                    size: Look::SIZE,
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                let group = self
                    .state
                    .device
                    .create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some("Operandi view look"),
                        layout: &self.look_layout,
                        entries: &[wgpu::BindGroupEntry {
                            binding: 0,
                            resource: buffer.as_entire_binding(),
                        }],
                    });
                (buffer, group)
            };
            self.looks.insert(view, [make(), make(), make()]);
        }
        for (k, mut look) in world.looks.into_iter().enumerate() {
            if look.advanced.wireframe_aa != advanced_view::WireframeAa::System {
                look.wire_pixel_size = world.camera[21] / size[1] as f32;
            }
            look.ssao_receiver =
                effects.is_some_and(|effects| effects.occlusion.is_some()) && look.style.shadows();
            look.curvature_receiver = effects.is_some_and(|effects| effects.curvature.is_some())
                && look.style == crate::view_display::Style::Advanced;
            self.state
                .queue
                .write_buffer(&self.looks[&view][k].0, 0, &look.bytes());
        }
        if let Some(face) = &world.polygon_hover {
            let [r, g, b, a] = face
                .colour
                .to_srgba_unmultiplied()
                .map(|v| f32::from(v) / 255.);
            let tint = [r, g, b, a * crate::gpu_scene::POLYGON_HOVER_OPACITY];
            self.state.queue.write_buffer(
                &self.looks[&view][HOVER_LOOK].0,
                0,
                &world.looks[face.group].tinted_bytes(tint),
            );
        }
    }
    /// This frame's overlay fill, overlay edges and x-ray edges.
    fn overlay_buffers(
        &self,
        world: Option<&WorldDraw>,
    ) -> (
        Option<VertexChunks>,
        Option<VertexChunks>,
        Option<VertexChunks>,
    ) {
        let overlay_fill = world
            .map(|w| fill_bytes(&w.overlay.fill))
            .unwrap_or_default();
        let overlay_edges = world
            .map(|w| edge_bytes(&w.overlay.edges))
            .unwrap_or_default();
        let overlay_buffer = |label, bytes: &[u8], stride| {
            (!bytes.is_empty()).then(|| {
                VertexChunks::new(
                    &self.state.device,
                    label,
                    bytes,
                    stride,
                    wgpu::BufferUsages::VERTEX,
                )
            })
        };
        let overlay_fill_buffer =
            overlay_buffer("Operandi overlay fill", &overlay_fill, FILL_STRIDE);
        let overlay_edge_buffer =
            overlay_buffer("Operandi overlay edges", &overlay_edges, EDGE_STRIDE);
        let xray_edges = world
            .filter(|w| w.camera[23] > 0.)
            .map(|w| edge_bytes(&w.xray_edges))
            .unwrap_or_default();
        let xray_edge_buffer = overlay_buffer("Operandi x-ray edges", &xray_edges, EDGE_STRIDE);
        (overlay_fill_buffer, overlay_edge_buffer, xray_edge_buffer)
    }
    /// The view's render target, made again when its size changes.
    fn ensure_target(&mut self, view: u32, size: [u32; 2], cycles_colour: bool) {
        // Keep the integer Cycles block edges sharp in the final egui blit too.
        let filter = if cycles_colour {
            wgpu::FilterMode::Nearest
        } else {
            wgpu::FilterMode::Linear
        };
        if self.targets.get(&view).is_none_or(|t| {
            t.size != size || t.filter != filter || t.depth.sample_count() != self.raster.samples
        }) {
            if let Some(old) = self.targets.remove(&view) {
                self.state.renderer.write().free_texture(&old.id);
            }
            let make = |format, usage, sample_count| {
                self.state.device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("Operandi physical viewport target"),
                    size: wgpu::Extent3d {
                        width: size[0],
                        height: size[1],
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage,
                    view_formats: &[],
                })
            };
            let color = make(
                wgpu::TextureFormat::Rgba8Unorm,
                wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING
                    | wgpu::TextureUsages::COPY_SRC,
                1,
            );
            // Read by item kinds' blended pass (item_kinds_gpu.rs).
            let depth = make(
                wgpu::TextureFormat::Depth32Float,
                wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
                self.raster.samples,
            );
            let multisampled = (self.raster.samples > 1).then(|| {
                make(
                    wgpu::TextureFormat::Rgba8Unorm,
                    wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
                    self.raster.samples,
                )
            });
            let id = self.state.renderer.write().register_native_texture(
                &self.state.device,
                &color.create_view(&Default::default()),
                filter,
            );
            self.targets.insert(
                view,
                Target {
                    visibility: Default::default(),
                    filter,
                    size,
                    color,
                    depth,
                    multisampled,
                    id,
                    outline: None,
                    progressive_aa: None,
                    ssao: None,
                    screen_reflections: None,
                    peel: None,
                    drawn: None,
                },
            );
        }
    }
    /// This frame's own triangles or lines as a vertex buffer.
    fn snapshot_buffer(&self, vertices: &[Vertex]) -> VertexChunks {
        let mut bytes = Vec::with_capacity(vertices.len() * 28);
        for v in vertices {
            for f in v.position {
                bytes.extend_from_slice(&f.to_le_bytes());
            }
            // egui samples native textures as gamma-encoded RGBA, not sRGB-aware views.
            for f in v.color.to_array().map(|c| f32::from(c) / 255.) {
                bytes.extend_from_slice(&f.to_le_bytes());
            }
        }
        VertexChunks::new(
            &self.state.device,
            "Operandi immutable render snapshot",
            &bytes,
            28,
            wgpu::BufferUsages::VERTEX,
        )
    }
    fn cull_patches(&self, world: &WorldDraw, encoder: &mut wgpu::CommandEncoder) {
        // Subdivision patches: cull the clusters facing away from this
        // view before its passes draw the rest (subd_gpu.rs).
        let patched: Vec<_> = world
            .items
            .iter()
            .filter_map(|(id, ..)| self.resident.get(id))
            .filter_map(|b| b.patches.as_ref().map(|p| (b, p)))
            // A small item's clusters all draw (`SMALL_CLUSTERS`).
            .filter(|(_, p)| p.culls())
            .collect();
        if !patched.is_empty() {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("Operandi patch culling"),
                timestamp_writes: None,
            });
            for (b, p) in patched {
                let whole = b.matrix.as_dmat4() * b.built;
                let to_item = if whole.determinant().abs() > 1e-300 {
                    whole.inverse()
                } else {
                    glam::DMat4::IDENTITY
                };
                p.cull(
                    &self.state.queue,
                    self.patch_pipelines(),
                    &mut pass,
                    to_item,
                    &world.camera,
                );
            }
        }
    }
    /// Whether this frame refracts, with the copy texture grown to fit.
    fn refraction(&mut self, world: Option<&WorldDraw>, size: [u32; 2]) -> bool {
        // Refraction (VM-Q09): see-through surfaces need the picture behind
        // them, copied once the solid ones have drawn.
        let refract = world.is_some_and(|world| self.glass_items(world).next().is_some());
        if refract && (self.behind.size[0] < size[0] || self.behind.size[1] < size[1]) {
            let grown = [
                self.behind.size[0].max(size[0]),
                self.behind.size[1].max(size[1]),
            ];
            self.behind = BehindGpu::new(&self.state.device, grown);
            self.rebuild_scene_group();
        }
        refract
    }
    fn prepare_outline(&mut self, view: u32, world: &WorldDraw, size: [u32; 2]) {
        // Item mode's silhouette (UIC-316): the view's mask, made the
        // first time it outlines something, and this frame's colours.
        let target = self.targets.get_mut(&view).expect("target allocated above");
        let outline = target.outline.get_or_insert_with(|| {
            crate::item_outline_gpu::OutlineTarget::new(
                &self.state.device,
                &self.raster.item_outline,
                size,
                self.raster.samples,
            )
        });
        outline.write(
            &self.state.queue,
            crate::theme::viewport::selection(),
            crate::theme::viewport::rollover(),
            world.outline_width,
        );
    }
    fn prepare_kinds(
        &mut self,
        view: u32,
        world: &WorldDraw,
        size: [u32; 2],
        dv: &wgpu::TextureView,
        encoder: &mut wgpu::CommandEncoder,
    ) {
        // Item kinds that aren't meshes (item_kinds_gpu.rs): this frame's
        // bindings and compute work, before the passes.
        for kind in self.raster.kinds.iter_mut() {
            let items: Vec<&crate::item_kinds_gpu::KindDraw> = world
                .kinds
                .iter()
                .filter(|d| d.kind == kind.kind())
                .collect();
            kind.prepare(
                &crate::item_kinds_gpu::Frame {
                    device: &self.state.device,
                    queue: &self.state.queue,
                    view,
                    camera: &world.camera,
                    size,
                    depth: dv,
                    targets: crate::item_kinds_gpu::Targets {
                        color: wgpu::TextureFormat::Rgba8Unorm,
                        depth: wgpu::TextureFormat::Depth32Float,
                        samples: self.raster.samples,
                    },
                    items: &items,
                },
                encoder,
            );
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn surface_layers(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        views: &TargetViews,
        target: &Target,
        view: u32,
        world: Option<&WorldDraw>,
        under: &UnderLayers,
        triangles: (&VertexChunks, &[Vertex]),
        overlay_fill: &Option<VertexChunks>,
        cycles_colour: bool,
        refract: bool,
        effects: Option<ssao::Effects>,
        camera: Option<&[f32; 24]>,
    ) {
        let screen = effects
            .zip(target.ssao.as_ref())
            .zip(self.raster.ssao.as_ref());
        let scratch = screen.map(|((_, scratch), _)| TargetViews {
            cv: scratch.color.clone(),
            dv: views.dv.clone(),
            mv: views.mv.as_ref().map(|_| scratch.color.clone()),
        });
        let source = scratch.as_ref().unwrap_or(views);
        let mut pass = Self::surface_pass(
            encoder,
            source,
            refract && screen.is_none() && target.screen_reflections.is_none(),
            true,
        );
        let grid_after = self.draw_under(&mut pass, under, triangles.0, triangles.1);
        if let Some(world) = world {
            self.draw_solids(
                &mut pass,
                world,
                view,
                [&self.scene_group, &self.patch_scene_group],
            );
        }
        if let Some((world, camera)) = world.zip(camera)
            && (target.screen_reflections.is_some() || screen.is_some())
        {
            drop(pass);
            if let Some(snapshot) = &target.screen_reflections {
                self.reflect_scene(encoder, snapshot, source, world, view);
            }
            if let Some(((settings, scratch), pipelines)) = screen {
                pipelines.apply(&self.state, encoder, scratch, views, camera, settings);
            }
            pass = Self::surface_pass(encoder, views, refract, false);
        }
        // Item kinds draw after the SSAO composite and before the grid, but
        // over Cycles' colour, which would cover them.
        let opaque_kinds = |pass: &mut wgpu::RenderPass<'_>| {
            for kind in self.raster.kinds.iter() {
                kind.draw_opaque(pass, view);
            }
        };
        if world.is_some() && !cycles_colour {
            opaque_kinds(&mut pass);
        }
        self.draw_colour_and_grid(&mut pass, under, grid_after);
        let Some(world) = world else { return };
        if cycles_colour {
            opaque_kinds(&mut pass);
        }
        self.draw_storm_marks(&mut pass, world, view);
        self.bind_world_fills(&mut pass, view);
        // UIC-170: Cycles supplies surface colour, including transparency.
        if cycles_colour {
            self.draw_overlay_fill(&mut pass, world, view, overlay_fill);
            return;
        }
        self.draw_overrides(&mut pass, world, view);
        if let Some(scratch) = &target.peel {
            drop(pass);
            self.draw_peeled(encoder, views, scratch, world, view);
            pass = Self::surface_pass(encoder, views, false, false);
            pass.set_bind_group(0, &self.cameras[&view].1, &[]);
            pass.set_bind_group(2, &self.scene_group, &[]);
        } else if refract {
            // Resolve the opaque picture before refraction reads it.
            drop(pass);
            pass = self.see_through_pass(encoder, target, target.size, views);
            pass.set_bind_group(0, &self.cameras[&view].1, &[]);
            pass.set_bind_group(2, &self.scene_group, &[]);
        }
        if target.peel.is_none() {
            self.draw_glass(&mut pass, world, view);
        }
        self.draw_overlay_fill(&mut pass, world, view, overlay_fill);
    }

    /// Draw opaque surfaces, or resume the scene after a screen-space effect.
    fn surface_pass<'e>(
        encoder: &'e mut wgpu::CommandEncoder,
        views: &TargetViews,
        refract: bool,
        clear: bool,
    ) -> wgpu::RenderPass<'e> {
        let TargetViews { cv, dv, mv } = views;
        encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Operandi modeling viewport"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: mv.as_ref().unwrap_or(cv),
                depth_slice: None,
                // Refraction copies the resolved picture before the
                // see-through surfaces draw.
                resolve_target: mv.as_ref().filter(|_| refract).map(|_| cv),
                ops: wgpu::Operations {
                    load: if clear {
                        wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT)
                    } else {
                        wgpu::LoadOp::Load
                    },
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: dv,
                depth_ops: Some(wgpu::Operations {
                    load: if clear {
                        wgpu::LoadOp::Clear(1.)
                    } else {
                        wgpu::LoadOp::Load
                    },
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
        })
    }
    /// The sky, Storm's picture, backdrops, the grid and this frame's own
    /// triangles. Returns whether the grid still has to draw, after the
    /// solid meshes.
    fn draw_under(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        under: &UnderLayers,
        tb: &VertexChunks,
        triangles: &[Vertex],
    ) -> bool {
        let UnderLayers {
            grids,
            backdrops,
            sky,
            picture,
        } = under;
        if let Some(sky) = &sky {
            self.raster.sky.draw(pass, sky);
        }
        if let Some(frame) = picture.as_ref().filter(|frame| frame.writes_depth) {
            self.raster.storm.draw(pass, frame);
        }
        match &backdrops {
            // Original-compatible A5 (Perspective): the pictures first,
            // with their depth; the grid only where it is in front of
            // them; then their pixels claimed at the nearest depth, so
            // the meshes drawn next can't cover them.
            Some(backdrops) if backdrops.over_meshes => {
                self.raster.backdrops.draw_with_depth(pass, backdrops);
                self.raster.grid.draw_with(pass, grids, true);
                self.raster.backdrops.claim(pass, backdrops);
            }
            // Backdrop Overlay (BD-72): they draw in the wire pass, over
            // the meshes; the grid draws after the solids as with none.
            Some(backdrops) if backdrops.overlay => {}
            // Backdrops cover the grid; every mesh covers them (BD-10).
            Some(backdrops) => {
                self.raster.grid.draw(pass, grids);
                self.raster.backdrops.draw(pass, backdrops);
            }
            // No backdrops: the grid draws after the solid meshes,
            // depth-tested, so it shows in front of geometry that lies
            // behind or below its plane.
            None => {}
        }
        pass.set_pipeline(&self.raster.triangles);
        tb.draw(pass, 0..triangles.len() as u32);
        backdrops.as_ref().is_none_or(|b| b.overlay)
    }
    /// Keep raster depth intact for the grid, selection and wire over Cycles.
    fn draw_colour_and_grid(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        under: &UnderLayers,
        grid_after_solids: bool,
    ) {
        if let Some(frame) = under.picture.as_ref().filter(|frame| !frame.writes_depth) {
            self.raster.storm.draw(pass, frame);
        }
        if grid_after_solids {
            self.raster.grid.draw_with(pass, &under.grids, true);
        }
    }

    /// Draw opaque meshes and subdivision patches before the other scene layers.
    fn draw_solids(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        world: &WorldDraw,
        view: u32,
        [scene, patches]: [&wgpu::BindGroup; 2],
    ) {
        let looks = &self.looks[&view];
        pass.set_bind_group(0, &self.cameras[&view].1, &[]);
        pass.set_bind_group(2, scene, &[]);
        let fill_pipeline = self
            .material_fill_pipelines()
            .map_or(&self.raster.world.fill, |set| &set.fill);
        // Full fills, then slim ones (fill_slim.rs) with their own pipeline.
        let mut runs = [Runs::default(), Runs::default()];
        for (id, _, geometry, _, group, _) in &world.items {
            let b = &self.resident[id];
            let Some(k) = shown(*group) else { continue };
            if b.fill_count > 0 && world.looks[k].fills() && !world.looks[k].see_through() {
                let runs = &mut runs[usize::from(b.slim)];
                let slot = world.diffuse_slot(geometry);
                let mut push = |range, group: usize| {
                    runs.push_material(
                        self.fill_arena_of(b),
                        &b.fill,
                        range,
                        Some(&looks[group].1),
                        self.fill_placement(b),
                        slot,
                    );
                };
                let hover = world.polygon_hover.as_ref().filter(|face| face.item == *id);
                for range in self.fill_seen(b, &world.camera, &world.looks[k]) {
                    // Only the look changes. Geometry, displacement, cut-outs,
                    // depth and sample coverage all come from the material draw.
                    if let Some(face) = hover {
                        let start = range.start.max(face.corners.start);
                        let end = range.end.min(face.corners.end);
                        if start < end {
                            push(range.start..start, k);
                            push(start..end, HOVER_LOOK);
                            push(end..range.end, k);
                            continue;
                        }
                    }
                    push(range, k);
                }
            }
        }
        for (runs, pipeline) in runs
            .into_iter()
            .zip([fill_pipeline, &self.raster.world.slim.fill])
        {
            pass.set_pipeline(pipeline);
            runs.draw(pass, 1, 3);
        }
        // Instancer copies drawn by instancing, in the inactive look
        // (instance_draw.rs): one call per batch.
        let look = &world.looks[1];
        if look.fills() && !look.see_through() {
            for (b, copies) in self.instanced_batches(world) {
                if b.fill_count == 0 {
                    continue;
                }
                let mut runs = Runs::default();
                runs.push(
                    self.fill_arena_of(b),
                    &b.fill,
                    0..b.fill_count,
                    Some(&looks[1].1),
                    self.fill_placement(b),
                );
                pass.set_pipeline(if b.slim {
                    &self.raster.world.instanced.slim_fill
                } else {
                    self.material_fill_pipelines()
                        .map_or(&self.raster.world.instanced.fill, |set| &set.fill_inst)
                });
                pass.set_vertex_buffer(1, copies.buffer.slice(..));
                runs.draw_instances(pass, 1, 3, 0..copies.count);
            }
        }
        // Subdivision patches (subd_gpu.rs). Provisional: only in
        // solid groups (no see-through override or shadows yet).
        pass.set_pipeline(self.patch_pipelines().fill());
        pass.set_bind_group(2, patches, &[]);
        for (id, _, _, _, group, _) in &world.items {
            let b = &self.resident[id];
            let Some(k) = shown(*group) else { continue };
            if let Some(p) = &b.patches
                && world.looks[k].fills()
                && !world.looks[k].see_through()
            {
                pass.set_bind_group(1, &looks[k].1, &[]);
                p.draw_fill(pass, if b.whole { 1 } else { 0 });
            }
        }
    }

    /// Grid and live-render compositing both replace the fill bindings.
    fn bind_world_fills(&self, pass: &mut wgpu::RenderPass<'_>, view: u32) {
        pass.set_bind_group(0, &self.cameras[&view].1, &[]);
        pass.set_bind_group(2, &self.scene_group, &[]);
        let fill_pipeline = self
            .material_fill_pipelines()
            .map_or(&self.raster.world.fill, |set| &set.fill);
        pass.set_pipeline(fill_pipeline);
    }
    fn draw_overrides(&self, pass: &mut wgpu::RenderPass<'_>, world: &WorldDraw, view: u32) {
        let looks = &self.looks[&view];
        // Transparency Overrides (VP-80): see-through groups after
        // every solid polygon, so what lies behind them is drawn.
        for (id, _, geometry, _, group, _) in &world.items {
            let b = &self.resident[id];
            let Some(k) = shown(*group) else { continue };
            let look = &world.looks[k];
            if b.fill_count > 0 && look.see_through() {
                let over = look.transparency.overlay;
                pass.set_pipeline(match (b.slim, over) {
                    (true, _) => &self.raster.world.slim.clear[usize::from(over)],
                    (false, true) => &self.raster.world.clear_over,
                    (false, false) => &self.raster.world.clear,
                });
                let mut runs = Runs::default();
                let slot = world.diffuse_slot(geometry);
                runs.push_material(
                    self.fill_arena_of(b),
                    &b.fill,
                    0..b.fill_count,
                    Some(&looks[k].1),
                    self.fill_placement(b),
                    slot,
                );
                runs.draw(pass, 1, 3);
            }
        }
    }
    /// Refraction: copy the picture so far and start a pass over it.
    fn see_through_pass<'e>(
        &self,
        encoder: &'e mut wgpu::CommandEncoder,
        target: &Target,
        size: [u32; 2],
        views: &TargetViews,
    ) -> wgpu::RenderPass<'e> {
        let TargetViews { cv, dv, mv } = views;
        encoder.copy_texture_to_texture(
            target.color.as_image_copy(),
            self.behind.texture.as_image_copy(),
            wgpu::Extent3d {
                width: size[0],
                height: size[1],
                depth_or_array_layers: 1,
            },
        );
        encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Operandi see-through surfaces"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: mv.as_ref().unwrap_or(cv),
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: dv,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
        })
    }
    fn glass_items<'a>(
        &'a self,
        world: &'a WorldDraw,
    ) -> impl Iterator<Item = (&'a ResidentBuffers, usize)> {
        world.items.iter().filter_map(|(id, _, _, _, group, _)| {
            let buffer = &self.resident[id];
            let k = shown(*group)?;
            (buffer.clear && buffer.fill_count > 0 && world.looks[k].glass_on())
                .then_some((buffer, k))
        })
    }

    /// See-through polygons, the farthest item first.
    fn draw_glass(&self, pass: &mut wgpu::RenderPass<'_>, world: &WorldDraw, view: u32) {
        let looks = &self.looks[&view];
        let glass = self
            .material_fill_pipelines()
            .map_or(&self.raster.world.glass, |set| &set.glass);
        let eye = glam::Vec3::from_slice(&world.camera[0..3]);
        let forward = glam::Vec3::from_slice(&world.camera[12..15]);
        let mut see_through: Vec<_> = self
            .glass_items(world)
            .map(|(b, k)| {
                let centre = b.bounds.map_or(glam::Vec3::ZERO, |(lo, hi)| {
                    (glam::Vec3::from(lo) + glam::Vec3::from(hi)) * 0.5
                });
                let depth = (b.matrix.transform_point3(centre) - eye).dot(forward);
                (depth, b, k)
            })
            .collect();
        see_through.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (_, b, k) in see_through {
            // The first two Fast passes draw the back faces.
            let first = if world.looks[k].advanced.transparency.cull {
                2
            } else {
                0
            };
            for pipeline in &glass[first..] {
                pass.set_pipeline(pipeline);
                let mut runs = Runs::default();
                runs.push(
                    &self.fill_arena,
                    &b.fill,
                    0..b.fill_count,
                    Some(&looks[k].1),
                    self.fill_placement(b),
                );
                runs.draw(pass, 1, 3);
            }
        }
    }
    fn draw_overlay_fill(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        world: &WorldDraw,
        view: u32,
        overlay_fill_buffer: &Option<VertexChunks>,
    ) {
        let looks = &self.looks[&view];
        if world.display_override != DisplayOverride::NoWidgets
            && let Some(buffer) = &overlay_fill_buffer
            && let Some(k) = shown(world.overlay_look)
            && world.looks[k].fills()
        {
            pass.set_bind_group(1, &looks[k].1, &[]);
            pass.set_bind_group(3, &self.identity.group, &[]);
            pass.set_pipeline(&self.raster.world.overlay);
            buffer.draw(pass, 0..world.overlay.fill.len() as u32);
        }
    }
    fn blended_kinds_pass(
        &self,
        view: u32,
        views: &TargetViews,
        encoder: &mut wgpu::CommandEncoder,
    ) {
        let TargetViews { cv, mv, .. } = views;
        // Item kinds' blended parts (VDB Volumes), after every surface and
        // before the wire: no depth attachment, the scene's depth is read
        // in their shaders (item_kinds_gpu.rs).
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Operandi item kinds, blended"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: mv.as_ref().unwrap_or(cv),
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        for kind in self.raster.kinds.iter() {
            kind.draw_blended(&mut pass, view);
        }
    }
    /// A separate pass also marks the depth attachment read-only. The
    /// surface buffer is the sole visibility oracle for every outline.
    fn wire_pass<'e>(
        encoder: &'e mut wgpu::CommandEncoder,
        views: &TargetViews,
        read_only_depth: bool,
    ) -> wgpu::RenderPass<'e> {
        let TargetViews { cv, dv, mv } = views;
        encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Operandi read-only depth outlines"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: mv.as_ref().unwrap_or(cv),
                depth_slice: None,
                resolve_target: mv.as_ref().map(|_| cv),
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: dv,
                depth_ops: (!read_only_depth).then_some(wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
        })
    }
    /// Cached wireframes, selection outlines, seams and Item mode's
    /// silhouette.
    fn draw_wires(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        world: &WorldDraw,
        view: u32,
        outlined: Option<&crate::item_outline_gpu::OutlineTarget>,
    ) {
        if world.display_override != DisplayOverride::None {
            return;
        }
        let looks = &self.looks[&view];
        pass.set_bind_group(0, &self.cameras[&view].1, &[]);
        pass.set_bind_group(2, &self.scene_group, &[]);
        pass.set_pipeline(&self.raster.world.edges);
        // Topology Mode (MT7): the active group's wire draws over
        // everything, after the rest.
        for over in [false, true] {
            if over {
                if !world.topology {
                    break;
                }
                pass.set_pipeline(&self.raster.world.topology_edges);
            }
            let mut runs = Runs::default();
            for (id, _, _, _, group, _) in &world.items {
                let b = &self.resident[id];
                let Some(k) = shown(*group) else { continue };
                if (world.topology && k == 0) != over {
                    continue;
                }
                if b.edge_count > 0 && world.looks[k].wire() {
                    // A big mesh under a fade: only what the fade leaves.
                    let faded = (!over && world.looks[k].fades_small_wire())
                        .then(|| self.faded_wire(b, &world.camera))
                        .flatten();
                    if faded.is_some() || b.per_stroke {
                        std::mem::take(&mut runs).draw(pass, 1, 3);
                        pass.set_bind_group(1, &looks[k].1, &[]);
                        pass.set_bind_group(3, self.wire_placement(b), &[]);
                        let (kind, back) = if over {
                            (WireKind::Topology, &self.raster.world.topology_edges)
                        } else {
                            (WireKind::Plain, &self.raster.world.edges)
                        };
                        self.draw_wire_of(pass, b, faded.as_ref(), kind, back);
                        continue;
                    }
                    runs.push(
                        &self.edge_arena,
                        &b.edges,
                        0..b.edge_count,
                        Some(&looks[k].1),
                        self.wire_placement(b),
                    );
                }
            }
            runs.draw(pass, 1, 3);
        }
        self.draw_instanced_wires(pass, world, view);
        pass.set_pipeline(&self.raster.world.edges);
        pass.set_pipeline(&self.patch_pipelines().raster.edges);
        pass.set_bind_group(2, &self.patch_scene_group, &[]);
        for (id, _, _, _, group, _) in &world.items {
            let b = &self.resident[id];
            let Some(k) = shown(*group) else { continue };
            if let Some(p) = &b.patches
                && world.looks[k].wire()
                && !(world.looks[k].fades_small_wire()
                    && wire_gone(&world.camera, b.matrix.as_dmat4() * b.built, p.bounds()))
            {
                pass.set_bind_group(1, &looks[k].1, &[]);
                p.draw_wire(pass, 0);
            }
        }
        pass.set_bind_group(2, &self.scene_group, &[]);
        pass.set_pipeline(&self.raster.world.edges);
        // Selected polygons' wire on top of the plain wire; a whole
        // selected item's is its wire through the highlight placement.
        pass.set_bind_group(1, &looks[0].1, &[]);
        let mut runs = Runs::default();
        for (id, _, _, _, group, _) in &world.items {
            let b = &self.resident[id];
            if !world.outline || shown(*group).is_none() {
                continue;
            }
            if let Some(buffer) = &b.highlight {
                // In order: the outlines gathered so far first.
                std::mem::take(&mut runs).draw(pass, 1, 3);
                pass.set_bind_group(3, self.wire_placement(b), &[]);
                buffer.draw(pass, 0..b.highlight_count);
            }
            if let Some(strokes) = &b.highlight_strokes {
                std::mem::take(&mut runs).draw(pass, 1, 3);
                pass.set_bind_group(3, self.wire_placement(b), &[]);
                self.draw_highlight_strokes(
                    pass,
                    strokes,
                    WireKind::Plain,
                    &self.raster.world.edges,
                );
            }
            if b.whole {
                let faded = world.looks[0]
                    .fades_small_wire()
                    .then(|| self.faded_wire(b, &world.camera))
                    .flatten();
                if faded.is_some() || b.per_stroke {
                    std::mem::take(&mut runs).draw(pass, 1, 3);
                    pass.set_bind_group(3, self.shared_placement(b, b.outline_kind()), &[]);
                    self.draw_wire_of(
                        pass,
                        b,
                        faded.as_ref(),
                        WireKind::Plain,
                        &self.raster.world.edges,
                    );
                    continue;
                }
                runs.push(
                    &self.edge_arena,
                    &b.edges,
                    0..b.edge_count,
                    None,
                    self.shared_placement(b, b.outline_kind()),
                );
            }
        }
        runs.draw(pass, 1, 3);
        // A whole selected patch surface's wire as its outline.
        pass.set_bind_group(1, &looks[0].1, &[]);
        for (id, _, _, _, group, _) in &world.items {
            let b = &self.resident[id];
            if world.outline
                && b.whole
                && shown(*group).is_some()
                && let Some(p) = &b.patches
            {
                pass.set_pipeline(&self.patch_pipelines().raster.edges);
                pass.set_bind_group(2, &self.patch_scene_group, &[]);
                p.draw_wire(pass, 2);
                pass.set_bind_group(2, &self.scene_group, &[]);
                pass.set_pipeline(&self.raster.world.edges);
            }
        }
        for (id, ..) in &world.seams {
            if let Some(b) = self.seam_buffers.get(id)
                && b.count > 0
            {
                pass.set_bind_group(3, &b.placement.group, &[]);
                b.buffer.draw(pass, 0..b.count);
            }
        }
        // Item mode's silhouette over the wire (UIC-316): its own
        // group 0, so the camera's goes back for what follows.
        if let Some(outline) = outlined {
            self.raster.item_outline.draw(pass, outline);
            pass.set_bind_group(0, &self.cameras[&view].1, &[]);
        }
    }
    fn draw_replica_boxes(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        world: Option<&WorldDraw>,
        view: u32,
    ) {
        // Instancer copies as boxes: lists kept on the card, each in
        // world space (viewport/replica_boxes.rs).
        if let Some(world) = world
            && !world.replica_boxes.is_empty()
        {
            pass.set_bind_group(0, &self.cameras[&view].1, &[]);
            pass.set_bind_group(1, &self.looks[&view][0].1, &[]);
            pass.set_bind_group(2, &self.scene_group, &[]);
            pass.set_pipeline(&self.raster.world.edges);
            for list in &world.replica_boxes {
                if let Some(b) = self.box_buffers.get(&list.id)
                    && b.count > 0
                {
                    pass.set_bind_group(3, &b.placement.group, &[]);
                    b.buffer.draw(pass, 0..b.count);
                }
            }
        }
    }

    fn draw_instanced_wires(&self, pass: &mut wgpu::RenderPass<'_>, world: &WorldDraw, view: u32) {
        let looks = &self.looks[&view];
        // Instancer copies drawn by instancing: their plain wire in the
        // inactive look, one call per batch (instance_draw.rs).
        // Then a selected or rolled over batch's wire once more, as its
        // highlight, as a whole item's is (`draw_wires`).
        let plain = world.looks[1].wire().then_some(false);
        for marked in plain.into_iter().chain(world.outline.then_some(true)) {
            for (b, copies) in self.instanced_batches(world) {
                if b.edge_count == 0 || (marked && !b.whole) {
                    continue;
                }
                let placement = if marked {
                    self.shared_placement(b, b.outline_kind())
                } else {
                    self.wire_placement(b)
                };
                pass.set_bind_group(1, &looks[1].1, &[]);
                pass.set_bind_group(3, placement, &[]);
                if b.per_stroke {
                    // (A batch is only made with a wire drawn from its
                    // points; viewport/instance_batches.rs.)
                    if let (Some(pulled), Some(pull)) = (&b.pulled, &self.raster.world.pull) {
                        pass.set_pipeline(&pull.plain_inst);
                        pass.set_vertex_buffer(0, copies.buffer.slice(..));
                        pulled.draw_instanced(pass, 0..b.edge_count, 0..copies.count);
                        pass.set_bind_group(2, &self.scene_group, &[]);
                    }
                    continue;
                }
                let mut runs = Runs::default();
                runs.push(
                    &self.edge_arena,
                    &b.edges,
                    0..b.edge_count,
                    Some(&looks[1].1),
                    placement,
                );
                pass.set_pipeline(&self.raster.world.instanced.edges);
                pass.set_vertex_buffer(1, copies.buffer.slice(..));
                runs.draw_instances(pass, 1, 3, 0..copies.count);
            }
        }
    }

    fn draw_dots(&self, pass: &mut wgpu::RenderPass<'_>, world: Option<&WorldDraw>, view: u32) {
        for (id, ..) in world.map_or(&[][..], |w| &w.dots[..]) {
            let Some(b) = self.dot_buffers.get(id).filter(|b| b.count > 0) else {
                continue;
            };
            pass.set_bind_group(0, &self.cameras[&view].1, &[]);
            pass.set_bind_group(1, &self.looks[&view][0].1, &[]);
            pass.set_bind_group(2, &self.scene_group, &[]);
            pass.set_bind_group(3, &b.placement.group, &[]);
            // Topology Mode (MT7): the points over everything.
            pass.set_pipeline(if world.is_some_and(|w| w.topology) {
                &self.raster.world.topology_dots
            } else {
                &self.raster.world.dots
            });
            b.buffer.draw(pass, 0..b.count);
        }
    }
    /// Draws a per-stroke highlight (`HighlightStrokes`) with the stroke
    /// pipelines, then sets `back` (and the scene's group 2) for what the
    /// caller draws next. The caller has set the placement (group 3).
    fn draw_highlight_strokes(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        strokes: &HighlightStrokes,
        kind: WireKind,
        back: &wgpu::RenderPipeline,
    ) {
        match (&strokes.list, &self.raster.world.pull) {
            (HighlightList::Pulled(pulled), Some(pull)) => {
                pass.set_pipeline(match kind {
                    WireKind::Plain => &pull.plain,
                    WireKind::Xray => &pull.xray,
                    WireKind::Topology => &pull.topology,
                });
                pulled.draw(pass, 0..strokes.count);
                pass.set_bind_group(2, &self.scene_group, &[]);
            }
            (HighlightList::Records(chunks), _) => {
                pass.set_pipeline(match kind {
                    WireKind::Plain => &self.raster.world.strokes.plain,
                    WireKind::Xray => &self.raster.world.strokes.xray,
                    WireKind::Topology => &self.raster.world.strokes.topology,
                });
                let corners = crate::gpu_scene::STROKE_CORNERS as u32;
                chunks.draw_instances(pass, corners, 0..strokes.count);
            }
            (HighlightList::Pulled(_), None) => {}
        }
        pass.set_pipeline(back);
    }
    /// Mesh `b`'s wire, or the part `faded` leaves, with bind groups 1 and
    /// 3 set: through `kind`'s pipeline when it is kept one record per
    /// stroke (`StrokePipelines`, or wire_pull.rs' for a wire drawn from
    /// its point table), as is otherwise (the six-corner pipeline set).
    /// Leaves `back`, the six-corner pipeline, and the scene's group 2 set.
    fn draw_wire_of(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        b: &ResidentBuffers,
        faded: Option<&FadedWire>,
        kind: WireKind,
        back: &wgpu::RenderPipeline,
    ) {
        if !b.per_stroke {
            if let Some(faded) = faded {
                faded.draw(pass);
            }
            return;
        }
        if let (Some(pulled), Some(pull)) = (&b.pulled, &self.raster.world.pull) {
            pass.set_pipeline(match kind {
                WireKind::Plain => &pull.plain,
                WireKind::Xray => &pull.xray,
                WireKind::Topology => &pull.topology,
            });
            match faded {
                Some(faded) => faded.draw(pass),
                None => pulled.draw(pass, 0..b.edge_count),
            }
            pass.set_bind_group(2, &self.scene_group, &[]);
            pass.set_pipeline(back);
            return;
        }
        pass.set_pipeline(match kind {
            WireKind::Plain => &self.raster.world.strokes.plain,
            WireKind::Xray => &self.raster.world.strokes.xray,
            WireKind::Topology => &self.raster.world.strokes.topology,
        });
        match (faded, &*b.edges) {
            (Some(faded), _) => faded.draw(pass),
            (None, Store::Own(chunks)) => {
                let corners = crate::gpu_scene::STROKE_CORNERS as u32;
                chunks.draw_instances(pass, corners, 0..b.edge_count);
            }
            (None, _) => {}
        }
        pass.set_pipeline(back);
    }
    /// The corners of `b`'s fill a view through `camera` sends in the
    /// solid pass: a big mesh's clusters in view (gpu_scene.rs
    /// `FillCull`), else all of it. Clusters facing wholly away are left
    /// out too (O8; the solid pipeline drops such triangles anyway),
    /// except in the Advanced style, whose displacement moves corners on
    /// the card (`displaced` in the shader).
    fn fill_seen(
        &self,
        b: &ResidentBuffers,
        camera: &[f32; 24],
        look: &Look,
    ) -> Vec<std::ops::Range<u32>> {
        let backs = look.style != crate::view_display::Style::Advanced;
        b.fill_cull
            .as_ref()
            .filter(|cull| cull.corners == b.fill_count && !crate::gpu_scene::reference_drawing())
            .and_then(|cull| cull.visible(camera, b.matrix, backs))
            .unwrap_or_else(|| std::iter::once(0..b.fill_count).collect())
    }
    /// What of big mesh `b`'s wire this view sends under Fade Wireframe on
    /// Small Polygons (gpu_scene.rs `WireCull::runs`); `None` to send all
    /// of it as any other mesh's.
    fn faded_wire<'a>(&self, b: &'a ResidentBuffers, camera: &[f32; 24]) -> Option<FadedWire<'a>> {
        let wire = b.wire.as_deref()?;
        let Store::Own(chunks) = &*b.edges else {
            return None;
        };
        if crate::gpu_scene::reference_drawing() {
            return None;
        }
        let strokes = if b.per_stroke {
            b.edge_count
        } else {
            b.edge_count / crate::gpu_scene::STROKE_CORNERS as u32
        };
        let runs = wire.cull.runs(camera, b.matrix, strokes, WIRE_FADE_GONE)?;
        Some(FadedWire {
            wire,
            chunks,
            runs,
            per_stroke: b.per_stroke,
            pulled: b.pulled.as_deref(),
        })
    }
    fn draw_xray(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        world: &WorldDraw,
        view: u32,
        xray_edge_buffer: &Option<VertexChunks>,
    ) {
        // Selection x-ray: where a surface hides the selection, it
        // shows through at the preference's opacity.
        pass.set_bind_group(0, &self.cameras[&view].1, &[]);
        pass.set_bind_group(1, &self.looks[&view][0].1, &[]);
        pass.set_bind_group(2, &self.scene_group, &[]);
        for xray in &world.xray_items {
            let Some(b) = self.resident.get(xray).filter(|_| world.outline) else {
                continue;
            };
            if let Some(buffer) = &b.highlight {
                pass.set_bind_group(3, self.wire_placement(b), &[]);
                pass.set_pipeline(&self.raster.world.xray_edges);
                buffer.draw(pass, 0..b.highlight_count);
            }
            if let Some(strokes) = b.highlight_strokes.as_ref().filter(|s| xray_shows(s.count)) {
                pass.set_bind_group(3, self.wire_placement(b), &[]);
                self.draw_highlight_strokes(
                    pass,
                    strokes,
                    WireKind::Xray,
                    &self.raster.world.xray_edges,
                );
            }
            if b.whole && b.per_stroke {
                if !xray_shows(b.edge_count) {
                    continue;
                }
                pass.set_bind_group(3, self.shared_placement(b, b.outline_kind()), &[]);
                self.draw_wire_of(pass, b, None, WireKind::Xray, &self.raster.world.xray_edges);
            } else if b.whole {
                pass.set_pipeline(&self.raster.world.xray_edges);
                let mut runs = Runs::default();
                runs.push(
                    &self.edge_arena,
                    &b.edges,
                    0..b.edge_count,
                    None,
                    self.shared_placement(b, b.outline_kind()),
                );
                runs.draw(pass, 1, 3);
            }
        }
        // The selected edges' strokes are in world space already,
        // every active mesh's together.
        if let Some(buffer) = &xray_edge_buffer {
            pass.set_bind_group(3, &self.identity.group, &[]);
            pass.set_pipeline(&self.raster.world.xray_edges);
            buffer.draw(pass, 0..world.xray_edges.len() as u32);
        }
        for (id, _, _, _, from) in &world.dots {
            if world.xray_items.contains(id)
                && let Some(d) = self.dot_buffers.get(id)
                && *from < d.count
            {
                pass.set_bind_group(3, &d.placement.group, &[]);
                pass.set_pipeline(&self.raster.world.xray_dots);
                d.buffer.draw(pass, *from..d.count);
            }
        }
    }
}

impl ViewportGpu {
    /// Item mode's silhouette mask (item_outline_gpu.rs): the outlined
    /// items' fills, wherever they show (depth-tested against `depth`, not
    /// written), red for selected and green for the rollover.
    fn outline_mask_pass(
        &self,
        world: &WorldDraw,
        view: u32,
        outline: &crate::item_outline_gpu::OutlineTarget,
        depth: &wgpu::TextureView,
        encoder: &mut wgpu::CommandEncoder,
    ) {
        let (attachment, resolve) = outline.views();
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Operandi item outline mask"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &attachment,
                depth_slice: None,
                resolve_target: resolve.as_ref(),
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: depth,
                depth_ops: (!self.read_only_depth).then_some(wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        let looks = &self.looks[&view];
        for (channel, items) in [&world.outlined, &world.outlined_rollover]
            .into_iter()
            .enumerate()
        {
            if items.is_empty() {
                continue;
            }
            let drawn = || {
                world.items.iter().filter_map(|(id, _, _, _, group, _)| {
                    let k = shown(*group)?;
                    items
                        .contains(id)
                        .then(|| self.resident.get(id).map(|b| (b, k)))
                        .flatten()
                })
            };
            pass.set_bind_group(0, &self.cameras[&view].1, &[]);
            pass.set_bind_group(2, &self.scene_group, &[]);
            let mut runs = [Runs::default(), Runs::default()];
            for (b, k) in drawn() {
                if b.fill_count > 0 {
                    runs[usize::from(b.slim)].push(
                        self.fill_arena_of(b),
                        &b.fill,
                        0..b.fill_count,
                        Some(&looks[k].1),
                        self.fill_placement(b),
                    );
                }
            }
            let pipelines = [
                &self.raster.world.outline_mask[channel],
                &self.raster.world.slim.outline_mask[channel],
            ];
            for (runs, pipeline) in runs.into_iter().zip(pipelines) {
                pass.set_pipeline(pipeline);
                runs.draw(&mut pass, 1, 3);
            }
            self.mask_instanced(&mut pass, world, items, channel, &looks[1].1);
            // Subdivision patches: the clusters culled for this view.
            if let Some(patches) = &self.patch_pipelines {
                pass.set_pipeline(&patches.raster.outline_mask[channel]);
                pass.set_bind_group(2, &self.patch_scene_group, &[]);
                for (b, k) in drawn() {
                    if let Some(p) = &b.patches {
                        pass.set_bind_group(1, &looks[k].1, &[]);
                        p.draw_fill(&mut pass, 0);
                    }
                }
            }
        }
    }
}

impl ViewportGpu {
    /// The outlined Instancers' batches in the silhouette mask.
    fn mask_instanced(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        world: &WorldDraw,
        outlined: &std::collections::BTreeSet<u64>,
        channel: usize,
        look: &wgpu::BindGroup,
    ) {
        let instanced = &self.raster.world.instanced;
        for list in world.instances.iter().filter(|l| outlined.contains(&l.id)) {
            for (b, copies) in self.batch_buffers(list) {
                if b.fill_count == 0 {
                    continue;
                }
                let mut runs = Runs::default();
                runs.push(
                    self.fill_arena_of(b),
                    &b.fill,
                    0..b.fill_count,
                    Some(look),
                    self.fill_placement(b),
                );
                pass.set_pipeline(if b.slim {
                    &instanced.slim_outline_mask[channel]
                } else {
                    &instanced.outline_mask[channel]
                });
                pass.set_vertex_buffer(1, copies.buffer.slice(..));
                runs.draw_instances(pass, 1, 3, 0..copies.count);
            }
        }
    }
}

fn shadow_sampler(device: &wgpu::Device) -> wgpu::Sampler {
    device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("Operandi shadow compare"),
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        compare: Some(wgpu::CompareFunction::LessEqual),
        ..Default::default()
    })
}

fn scene_layout_entries() -> (wgpu::BindGroupLayoutEntry, Vec<wgpu::BindGroupLayoutEntry>) {
    let uniform_entry = wgpu::BindGroupLayoutEntry {
        binding: 0,
        visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    };
    let mut scene_entries = vec![
        // The fill shaders read the shadow uniform only per pixel. Keeping
        // it out of the vertex stage leaves room under Metal's 16 vertex
        // stage buffers (see `patch_scene_layout`).
        wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Storage { read_only: true },
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        },
        wgpu::BindGroupLayoutEntry {
            binding: 1,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Depth,
                view_dimension: wgpu::TextureViewDimension::D2Array,
                multisampled: false,
            },
            count: None,
        },
        wgpu::BindGroupLayoutEntry {
            binding: 2,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
            count: None,
        },
    ];
    // Image layers' resources share the group (wgpu's default limit is
    // four bind groups), and so do the Reflection matcaps.
    scene_entries.extend(crate::material_gpu::layout_entries(true));
    scene_entries.push(wgpu::BindGroupLayoutEntry {
        binding: crate::matcap::BINDING,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2Array,
            multisampled: false,
        },
        count: None,
    });
    // Viewport transparency's table: the vertex stage drops polygons from
    // the pass that doesn't draw them.
    scene_entries.push(wgpu::BindGroupLayoutEntry {
        binding: CLEAR_BINDING,
        visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Storage { read_only: true },
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    });
    scene_entries.push(wgpu::BindGroupLayoutEntry {
        binding: ENV_BINDING,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    });
    scene_entries.push(wgpu::BindGroupLayoutEntry {
        binding: BEHIND_BINDING,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    });
    scene_entries.push(screen_reflections::layout_entry());
    scene_entries.push(view_colour::layout_entry());
    (uniform_entry, scene_entries)
}

/// The shadow map's depth-only pipeline and the two bind group layouts:
/// the fill shader's (uniform, map, compare sampler) and the pass's
/// (uniform only).
fn shadow_pipeline(
    device: &wgpu::Device,
    placement_layout: &wgpu::BindGroupLayout,
) -> (
    wgpu::BindGroupLayout,
    wgpu::BindGroupLayout,
    wgpu::BindGroupLayout,
    [wgpu::RenderPipeline; 4],
) {
    let (uniform_entry, scene_entries) = scene_layout_entries();
    let sample_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Operandi scene (shadow map, image layers)"),
        entries: &scene_entries,
    });
    let pass_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Operandi shadow pass"),
        entries: &[uniform_entry],
    });
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("Operandi shadow pass"),
        source: wgpu::ShaderSource::Wgsl(shadow_pass_shader().into()),
    });
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("Operandi shadow pass"),
        bind_group_layouts: &[&pass_layout, placement_layout],
        push_constant_ranges: &[],
    });
    // `vs_shadow` reads only the position, which both corner forms
    // start with: one pipeline per form (`FillForms`).
    let pipeline = |entry: &str, buffers: &[wgpu::VertexBufferLayout<'_>]| {
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Operandi shadow pass"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                buffers,
            },
            fragment: None,
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                // Open meshes (a ground plane) cast from either side.
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: true,
                depth_compare: wgpu::CompareFunction::LessEqual,
                stencil: Default::default(),
                bias: wgpu::DepthBiasState {
                    constant: 2,
                    slope_scale: 2.,
                    clamp: 0.,
                },
            }),
            multisample: Default::default(),
            multiview: None,
            cache: None,
        })
    };
    // Then Instancer copies drawn by instancing (instance_draw.rs).
    let copies = crate::graphics::instance_draw::INSTANCE_LAYOUT;
    let pipelines = [
        pipeline("vs_shadow", &[FULL_FILL]),
        pipeline("vs_shadow", &[SLIM_FILL]),
        pipeline("vs_shadow_inst", &[FULL_FILL, copies.clone()]),
        pipeline("vs_shadow_inst", &[SLIM_FILL, copies]),
    ];
    let patch_layout = patch_scene_layout(device, &scene_entries);
    (sample_layout, patch_layout, pass_layout, pipelines)
}

/// The patch pipelines' copy of the scene layout `scene_entries`. Their
/// vertex stage reads the material tables too (live displacement, VM-Q11)
/// but not the see-through table, which only their fragment stage reads:
/// Metal allows 16 buffers in a vertex stage, and the patch group's own
/// lists, the four uniforms, the two material tables and wgpu's sizes
/// buffer come to exactly that.
fn patch_scene_layout(
    device: &wgpu::Device,
    scene_entries: &[wgpu::BindGroupLayoutEntry],
) -> wgpu::BindGroupLayout {
    let patch_entries: Vec<wgpu::BindGroupLayoutEntry> = scene_entries
        .iter()
        .map(|e| {
            if e.binding == CLEAR_BINDING {
                wgpu::BindGroupLayoutEntry {
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ..*e
                }
            } else {
                *e
            }
        })
        .collect();
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Operandi scene for patches"),
        entries: &patch_entries,
    })
}
/// The shadow pass's shader, with `vs_shadow_inst` for Instancer copies
/// drawn by instancing (instance_draw.rs).
fn shadow_pass_shader() -> String {
    let source = SHADOW_PASS_SHADER.replace(
        "//{instance}",
        crate::graphics::instance_draw::INSTANCE_WGSL,
    );
    crate::graphics::instance_draw::with_instanced_entries(&source, &["vs_shadow"])
}
const SHADOW_PASS_SHADER: &str = r#"
struct Shadow { light: mat4x4<f32> };
@group(0) @binding(0) var<uniform> sh: Shadow;
struct Placement { m: mat4x4<f32>, n: mat4x4<f32> };
@group(1) @binding(0) var<uniform> place: Placement;
//{instance}
@vertex fn vs_shadow(@location(0) p: vec3<f32>) -> @builtin(position) vec4<f32> {
  return sh.light * place.m * inst_m * vec4<f32>(p, 1.0);
}
// See-through casters (viewport transparency, VT-Q07): per material
// instance, (tint, share that shows through), as the fill shader's op_clear.
@group(2) @binding(0) var<storage, read> op_clear: array<vec4<f32>>;
struct ClearOut { @builtin(position) position: vec4<f32>, @location(0) @interpolate(flat) program: u32 };
@vertex fn vs_shadow_clear(@location(0) p: vec3<f32>, @location(5) program: u32) -> ClearOut {
  var out: ClearOut;
  out.position = sh.light * place.m * vec4<f32>(p, 1.0);
  out.program = program;
  return out;
}
// Leave out the share of texels that shows through, spread evenly
// (interleaved gradient noise on the shadow map's pixels), so the
// lookup's 3×3 filter averages to a shadow that light by how clear the
// surface is. Opaque polygons (share 0) keep every texel.
@fragment fn fs_shadow_clear(in: ClearOut) {
  let through = op_clear[in.program].w;
  let noise = fract(52.9829189 * fract(dot(floor(in.position.xy), vec2<f32>(0.06711056, 0.00583715))));
  if (noise < through) { discard; }
}
"#;

/// The see-through casters' shadow pipeline (`fs_shadow_clear`) and its
/// table's bind group layout (group 2: the material see-through table).
fn shadow_clear_pipeline(
    device: &wgpu::Device,
    pass_layout: &wgpu::BindGroupLayout,
    placement_layout: &wgpu::BindGroupLayout,
) -> (wgpu::BindGroupLayout, wgpu::RenderPipeline) {
    let table_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Operandi see-through shadows"),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Storage { read_only: true },
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        }],
    });
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("Operandi see-through shadows"),
        source: wgpu::ShaderSource::Wgsl(shadow_pass_shader().into()),
    });
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("Operandi see-through shadows"),
        bind_group_layouts: &[pass_layout, placement_layout, &table_layout],
        push_constant_ranges: &[],
    });
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("Operandi see-through shadows"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs_shadow_clear"),
            compilation_options: Default::default(),
            buffers: &[wgpu::VertexBufferLayout {
                array_stride: FILL_STRIDE,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &FILL_ATTRIBUTES,
            }],
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs_shadow_clear"),
            compilation_options: Default::default(),
            targets: &[],
        }),
        // As the opaque shadow pass.
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            cull_mode: None,
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: wgpu::TextureFormat::Depth32Float,
            depth_write_enabled: true,
            depth_compare: wgpu::CompareFunction::LessEqual,
            stencil: Default::default(),
            bias: wgpu::DepthBiasState {
                constant: 2,
                slope_scale: 2.,
                clamp: 0.,
            },
        }),
        multisample: Default::default(),
        multiview: None,
        cache: None,
    });
    (table_layout, pipeline)
}
/// The most strokes a selection kept one record per stroke shows through
/// surfaces (selection x-ray). Past it the hidden strokes are several to
/// a pixel, a flat tint and no longer lines, and blending every one of
/// them where a surface hides it is most of the frame: 28.8 million took
/// 320 ms of a 494 ms frame on an M1 Max (a tester's 13.1-million-polygon
/// part with every polygon selected, 2026-12-05). The selection still
/// draws where it is in sight.
const XRAY_STROKES_MOST: u32 = 4_000_000;
/// Whether a selection of `strokes` strokes shows through surfaces
/// (`XRAY_STROKES_MOST`).
fn xray_shows(strokes: u32) -> bool {
    strokes <= XRAY_STROKES_MOST
}
/// A highlight kept one record per stroke on the card: drawn from a point
/// table where the device can (wire_pull.rs, 12 bytes a stroke), else as
/// six-corner instances of the records themselves.
struct HighlightStrokes {
    list: HighlightList,
    count: u32,
    /// Bytes sent.
    bytes: u64,
}
enum HighlightList {
    Pulled(crate::graphics::wire_pull::PullWire),
    Records(VertexChunks),
}
impl HighlightStrokes {
    /// `strokes` sent to the card; none when there are none.
    fn upload(
        device: &wgpu::Device,
        pull: Option<&crate::graphics::wire_pull::Pipelines>,
        strokes: &[crate::gpu_scene::EdgeVertex],
    ) -> Option<Self> {
        if strokes.is_empty() {
            return None;
        }
        let count = strokes.len() as u32;
        let pulled = pull
            .filter(|_| crate::graphics::wire_pull::wanted())
            .and_then(|pipelines| {
                crate::graphics::wire_pull::PullWire::upload(device, pipelines, strokes, &[])
            });
        Some(match pulled {
            Some(pulled) => Self {
                bytes: pulled.bytes,
                list: HighlightList::Pulled(pulled),
                count,
            },
            None => {
                let bytes = edge_bytes(strokes);
                let chunks = VertexChunks::new(
                    device,
                    "Operandi resident highlight strokes",
                    &bytes,
                    EDGE_STRIDE,
                    wgpu::BufferUsages::VERTEX,
                );
                Self {
                    bytes: bytes.len() as u64,
                    list: HighlightList::Records(chunks),
                    count,
                }
            }
        })
    }
}
/// An item's selection highlight as a buffer of its own (`None` when
/// nothing is highlighted), and the bytes packed for it.
fn highlight_chunks(
    device: &wgpu::Device,
    geometry: &crate::gpu_scene::ItemGeometry,
) -> (Option<VertexChunks>, u64) {
    let bytes = edge_bytes(&geometry.highlight);
    let chunks = (!bytes.is_empty()).then(|| {
        VertexChunks::new(
            device,
            "Operandi resident highlight",
            &bytes,
            EDGE_STRIDE,
            // COPY_DST: a drag rewrites moved polygons' sides.
            wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        )
    });
    (chunks, bytes.len() as u64)
}
/// Brings the patches `held` on the card for a patched item up to `draw`.
/// Patches the update can't take (a crease changed their topology, UVs
/// appeared) are made again before the new generation counts as uploaded
/// (Astra P6-001: they stayed stale while marked current). Returns the
/// bytes sent.
fn patch_patches(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    pipelines: Option<&crate::subd_gpu::PatchPipelines>,
    held: &mut Option<crate::subd_gpu::PatchGpu>,
    draw: &Option<std::sync::Arc<crate::gpu_scene::PatchDraw>>,
    built: glam::DMat4,
) -> u64 {
    let pipelines = || pipelines.expect("patches are only made where their pipelines exist");
    match (held.as_mut(), draw) {
        (Some(p), Some(draw)) => {
            let pipelines = pipelines();
            match p.update(device, queue, pipelines, draw, built) {
                Some(sent) => sent,
                None => {
                    let (gpu, sent) =
                        crate::subd_gpu::PatchGpu::new(device, pipelines, draw, built);
                    *held = Some(gpu);
                    sent
                }
            }
        }
        (None, Some(draw)) => {
            let (gpu, sent) = crate::subd_gpu::PatchGpu::new(device, pipelines(), draw, built);
            *held = Some(gpu);
            sent
        }
        (Some(_), None) => {
            *held = None;
            0
        }
        (None, None) => 0,
    }
}

/// `ranges` with touching or overlapping ones joined, in order.
fn merged(ranges: &[std::ops::Range<usize>]) -> Vec<std::ops::Range<usize>> {
    let mut sorted: Vec<_> = ranges.iter().filter(|r| !r.is_empty()).cloned().collect();
    sorted.sort_unstable_by_key(|r| r.start);
    let mut out: Vec<std::ops::Range<usize>> = Vec::with_capacity(sorted.len());
    for r in sorted {
        match out.last_mut() {
            Some(last) if r.start <= last.end => last.end = last.end.max(r.end),
            _ => out.push(r),
        }
    }
    out
}

impl WorldDraw {
    /// Use the original triangles when the resident mesh retains this face's
    /// range. Compact meshes, GPU patches, and see-through passes use the
    /// small translucent overlay instead.
    pub fn tint_hovered_face(&mut self, id: u64, face: usize, colour: Color32) -> bool {
        let Some((item, _, geometry, _, group, _)) = self.items.last() else {
            return false;
        };
        let Some(k) = shown(*group) else { return false };
        if *item != id
            || self.display_override == DisplayOverride::NoWidgets
            || self.looks[k].see_through()
            || (geometry.clear && self.looks[k].glass_on())
        {
            return false;
        }
        let Some(range) = geometry.fill_ranges.get(face).filter(|r| !r.is_empty()) else {
            return false;
        };
        self.polygon_hover = Some(PolygonHover {
            item: id,
            corners: range.start as u32..range.end as u32,
            group: k,
            colour,
        });
        true
    }
    fn diffuse_slot(&self, geometry: &crate::gpu_scene::ItemGeometry) -> u32 {
        geometry
            .diffuse_tag
            .as_deref()
            .and_then(|tag| self.materials.as_ref()?.diffuse_slots.get(tag))
            .copied()
            .unwrap_or(0)
    }
    /// The transparency override reads stored fill. (The shadow map did
    /// too until patches got a shadow pass of their own: subd_gpu.rs
    /// `PATCH_SHADOW_SHADER`.)
    pub fn needs_stored_fill(&self, group: LookGroup) -> bool {
        shown(group).is_some_and(|index| self.looks[index].see_through())
    }
}

/// The third look holds the hovered polygon's material style and tint.
const HOVER_LOOK: usize = 2;

/// The look index of a shown group.
fn shown(group: LookGroup) -> Option<usize> {
    match group {
        LookGroup::Active => Some(0),
        LookGroup::Inactive => Some(1),
        LookGroup::Hidden => None,
    }
}

/// Bytes per fill corner (`fill_bytes`).
const FILL_STRIDE: u64 = 52;
/// Bytes per stroke corner (`edge_bytes`) and per dot corner (`dot_bytes`).
const EDGE_STRIDE: u64 = 40;
/// A stroke's width is stored in this many steps a point, in a byte (the
/// widths in use are whole and half points, the widest a few points).
pub(crate) const STROKE_WIDTH_STEPS: f32 = 16.;
const DOT_STRIDE: u64 = 28;
/// A fill corner's attributes: position, normal, colour, vertex-map colour,
/// the UVs a material program reads, its instance, then the two tints.
const FILL_ATTRIBUTES: [wgpu::VertexAttribute; 8] = wgpu::vertex_attr_array![
    0 => Float32x3, 1 => Float32x3, 2 => Unorm8x4, 3 => Unorm8x4, 4 => Float32x2, 5 => Uint32,
    6 => Unorm8x4, 7 => Unorm8x4
];
/// The full and slim fill corners' buffer layouts (fill_slim.rs).
const FULL_FILL: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
    array_stride: FILL_STRIDE,
    step_mode: wgpu::VertexStepMode::Vertex,
    attributes: &FILL_ATTRIBUTES,
};
const SLIM_FILL: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
    array_stride: crate::graphics::fill_slim::SLIM_STRIDE,
    step_mode: wgpu::VertexStepMode::Vertex,
    attributes: &crate::graphics::fill_slim::SLIM_ATTRIBUTES,
};
/// A fill's corner form: its stride and how one corner is packed.
fn fill_form(slim: bool) -> (u64, fn(&crate::gpu_scene::WorldVertex, &mut Bytes)) {
    if slim {
        (crate::graphics::fill_slim::SLIM_STRIDE, slim_vertex)
    } else {
        (FILL_STRIDE, fill_vertex)
    }
}
/// `vertices` packed in a fill's corner form (`fill_form`).
fn fill_bytes_in(slim: bool, vertices: &[crate::gpu_scene::WorldVertex]) -> Vec<u8> {
    let (stride, write) = fill_form(slim);
    pack(vertices, stride, write)
}
/// Vertices packed `stride` bytes each by `write` (`pack_into`).
fn pack<T: Sync>(vertices: &[T], stride: u64, write: fn(&T, &mut Bytes)) -> Vec<u8> {
    let mut bytes = vec![0u8; vertices.len() * stride as usize];
    pack_into(&mut bytes, vertices, stride, write);
    bytes
}

/// Fewer vertices than this are packed on one core: spreading them costs
/// more than it saves.
const PARALLEL_PACK: usize = 1 << 14;

/// Packs `vertices` into `out`, `stride` bytes each, with `write` filling
/// one vertex's bytes in order (`Bytes`). Big lists (a whole
/// million-polygon mesh, or a drag that moves most of it) are packed on
/// every core: each vertex's bytes depend only on that vertex, so the
/// result is the same.
fn pack_into<T: Sync>(out: &mut [u8], vertices: &[T], stride: u64, write: fn(&T, &mut Bytes)) {
    use rayon::prelude::*;
    const RUN: usize = 4096;
    let stride = stride as usize;
    debug_assert_eq!(out.len(), vertices.len() * stride);
    let run = |out: &mut [u8], vertices: &[T]| {
        for (out, v) in out.chunks_exact_mut(stride).zip(vertices) {
            let mut b = Bytes { out, at: 0 };
            write(v, &mut b);
            debug_assert_eq!(b.at, stride, "a vertex filled its stride");
        }
    };
    if vertices.len() < PARALLEL_PACK {
        run(out, vertices);
    } else {
        out.par_chunks_mut(RUN * stride)
            .zip(vertices.par_chunks(RUN))
            .for_each(|(out, vertices)| run(out, vertices));
    }
}

/// Uploads the vertices in each of `ranges` (indices into `vertices` and
/// into `store`'s list alike), packing them straight into the queue's
/// staging memory on every core: a drag that moves most of a big mesh
/// sends hundreds of megabytes a frame, and building them in a list of
/// our own first cost a fill and a copy of all of it. Returns the bytes
/// sent.
fn upload_ranges<T: Sync>(
    store: &crate::gpu_arena::Store,
    arena: &crate::gpu_arena::Arena,
    queue: &wgpu::Queue,
    vertices: &[T],
    ranges: &[std::ops::Range<usize>],
    stride: u64,
    write: fn(&T, &mut Bytes),
) -> u64 {
    let mut views = Vec::new();
    let mut sent = 0;
    for r in ranges {
        let before = views.len();
        if store
            .views(arena, queue, r.start as u32, r.len() as u32, &mut views)
            .is_none()
        {
            // No staging memory: the old way for this range.
            views.truncate(before);
            store.write(
                arena,
                queue,
                r.start as u32,
                &pack(&vertices[r.clone()], stride, write),
            );
        } else {
            for (_, v) in &mut views[before..] {
                *v = (r.start as u32 + v.start)..(r.start as u32 + v.end);
            }
        }
        sent += r.len() as u64 * stride;
    }
    pack_views(&mut views, vertices, stride, write);
    sent
}

/// Packs each staging view's vertices (`.1`, indices into `vertices`) into
/// it, the views shared out over every core when there are many vertices
/// in all (each view is small: a mesh row's worth of moved polygons).
fn pack_views<T: Sync>(
    views: &mut [crate::gpu_arena::View],
    vertices: &[T],
    stride: u64,
    write: fn(&T, &mut Bytes),
) {
    use rayon::prelude::*;
    let total: usize = views.iter().map(|(_, r)| r.len()).sum();
    let mut jobs: Vec<(&mut [u8], &[T])> = views
        .iter_mut()
        .map(|(view, r)| (view.as_mut(), &vertices[r.start as usize..r.end as usize]))
        .collect();
    if total < PARALLEL_PACK {
        for (out, vs) in jobs {
            pack_into(out, vs, stride, write);
        }
    } else {
        jobs.par_iter_mut()
            .for_each(|(out, vs)| pack_into(out, vs, stride, write));
    }
}

/// One vertex's bytes, written front to back.
struct Bytes<'a> {
    out: &'a mut [u8],
    at: usize,
}
impl Bytes<'_> {
    fn put(&mut self, bytes: &[u8]) {
        self.out[self.at..self.at + bytes.len()].copy_from_slice(bytes);
        self.at += bytes.len();
    }
    fn f32s(&mut self, values: &[f32]) {
        for f in values {
            self.put(&f.to_le_bytes());
        }
    }
}

/// 52 bytes per fill corner: position, normal, then the color and the
/// vertex-map color as RGBA8 (gamma-encoded, as the projected path's),
/// then the UVs, the material program instance and the HT-5/HT-6 tints
/// (gpu_scene.rs `Tint`).
fn fill_bytes(vertices: &[crate::gpu_scene::WorldVertex]) -> Vec<u8> {
    pack(vertices, FILL_STRIDE, fill_vertex)
}
fn fill_vertex(v: &crate::gpu_scene::WorldVertex, b: &mut Bytes) {
    b.f32s(&v.position);
    b.f32s(&v.normal);
    b.put(&v.color.to_array());
    b.put(&v.map.to_array());
    b.f32s(&v.uv);
    b.put(&v.program.to_le_bytes());
    b.put(&v.tint.weight);
    b.put(&v.tint.distortion);
}
/// 20 bytes per slim fill corner (fill_slim.rs): position, the normal
/// packed in a u32, then the colour as `fill_vertex` writes it.
fn slim_vertex(v: &crate::gpu_scene::WorldVertex, b: &mut Bytes) {
    b.f32s(&v.position);
    b.put(&crate::graphics::fill_slim::pack_normal(v.normal).to_le_bytes());
    b.put(&v.color.to_array());
}

/// A giant mesh's wire, one record per stroke, in buffers of its own (a
/// piece holds whole strokes), with the strokes and bytes sent.
fn stroke_store(
    device: &wgpu::Device,
    strokes: &[crate::gpu_scene::EdgeVertex],
) -> (Store, u32, u64) {
    let bytes = edge_bytes(strokes);
    let chunks = VertexChunks::new(
        device,
        "Operandi resident strokes",
        &bytes,
        EDGE_STRIDE,
        // (Written to again when an edit rewrites a polygon's records.)
        wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
    );
    (Store::Own(chunks), strokes.len() as u32, bytes.len() as u64)
}

/// `wire` with the clusters an edit left (`cull`) and the card's copies
/// of the never-fading strokes brought up to date: the rewritten ones
/// written in place, or all of them sent again when the list was remade.
/// `None` (every stroke is sent until the next build) when other items
/// draw the same clusters and the copies can't be written in place.
fn rewire(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    mut wire: std::sync::Arc<WireGpu>,
    cull: &std::sync::Arc<crate::gpu_scene::WireCull>,
    geometry: &crate::gpu_scene::ItemGeometry,
    features: &crate::gpu_scene::WireFeatures,
) -> Option<std::sync::Arc<WireGpu>> {
    use crate::gpu_scene::WireFeatures;
    let ranges = match features {
        WireFeatures::Remade => {
            return Some(std::sync::Arc::new(wire_gpu(device, cull, geometry, true)));
        }
        WireFeatures::Rewritten(ranges) => ranges,
    };
    let own = std::sync::Arc::get_mut(&mut wire)?;
    for range in merged(ranges) {
        let records: Vec<crate::gpu_scene::EdgeVertex> = cull.features[range.clone()]
            .iter()
            .map(|&s| geometry.strokes[s as usize])
            .collect();
        (own.feature_strokes.as_ref()?).write(queue, range.start as u32, &edge_bytes(&records));
    }
    own.cull = cull.clone();
    Some(wire)
}

/// A big mesh's wire clusters on the card (`WireGpu`): the strokes that
/// never fade as corner numbers into six-corner wire, or as their own
/// records for a wire kept one record per stroke.
fn wire_gpu(
    device: &wgpu::Device,
    cull: &std::sync::Arc<crate::gpu_scene::WireCull>,
    geometry: &crate::gpu_scene::ItemGeometry,
    per_stroke: bool,
) -> WireGpu {
    if per_stroke {
        let records: Vec<crate::gpu_scene::EdgeVertex> = cull
            .features
            .iter()
            .map(|&s| geometry.strokes[s as usize])
            .collect();
        let feature_strokes = (!records.is_empty()).then(|| {
            VertexChunks::new(
                device,
                "Operandi resident wire features",
                &edge_bytes(&records),
                EDGE_STRIDE,
                // (Written to again when an edit moves one of them.)
                wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            )
        });
        return WireGpu {
            cull: cull.clone(),
            features: None,
            feature_strokes,
        };
    }
    let corners: Vec<u8> = cull
        .features
        .iter()
        .flat_map(|&s| (0..6).map(move |k| s * 6 + k))
        .flat_map(u32::to_le_bytes)
        .collect();
    let features = (!corners.is_empty()).then(|| {
        use wgpu::util::DeviceExt;
        device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Operandi resident wire features"),
            contents: &corners,
            usage: wgpu::BufferUsages::INDEX,
        })
    });
    WireGpu {
        cull: cull.clone(),
        features,
        feature_strokes: None,
    }
}

/// 40 bytes per stroke corner: both ends; a byte each for the end, the
/// side, the uses and the width (`STROKE_WIDTH_STEPS`); RGBA8; then the
/// two sides' normals as 8-bit signed normalized numbers (the first with
/// the never-fade flag as its fourth, the second with how it fades: 1
/// plainly, a half as one in a crowd, wire_crowd.rs). The wire is most of what a mesh
/// takes on the card (420 MB of 570 for 486k quads at 60 bytes a corner,
/// 2026-12-02); the normals only decide which edges a fade keeps.
fn edge_bytes(vertices: &[crate::gpu_scene::EdgeVertex]) -> Vec<u8> {
    pack(vertices, EDGE_STRIDE, edge_vertex)
}
fn edge_vertex(v: &crate::gpu_scene::EdgeVertex, b: &mut Bytes) {
    let snorm = |x: f32| [crate::graphics::wire_pull::snorm8(x)];
    b.f32s(&v.a);
    b.f32s(&v.b);
    b.put(&[
        u8::from(v.end > 0.5),
        u8::from(v.side > 0.),
        v.uses.round().clamp(0., 255.) as u8,
        (v.width * STROKE_WIDTH_STEPS).round().clamp(0., 255.) as u8,
    ]);
    b.put(&v.color.to_array());
    // The sides as a point-table wire has them, so both draw alike.
    let [n1, n2] = v.sides.map(crate::graphics::wire_pull::coarse_side);
    let kept = crate::graphics::wire_pull::kept(v);
    let fades = if v.crowded { 0.5 } else { 1. };
    for x in n1
        .into_iter()
        .chain([if kept { 1. } else { 0. }])
        .chain(n2)
        .chain([if kept { 0. } else { fades }])
    {
        b.put(&snorm(x));
    }
}

/// 28 bytes per dot corner: center, corner, radius, RGBA8.
fn dot_bytes(vertices: &[crate::gpu_scene::DotVertex]) -> Vec<u8> {
    pack(vertices, DOT_STRIDE, |v, b| {
        b.f32s(&v.center);
        b.f32s(&v.corner);
        b.f32s(&[v.radius]);
        b.put(&v.color.to_array());
    })
}

/// The resident-mesh shader, with the display styles' shading spliced in
/// and the material programs of `materials` (`shader_wgsl::module`; no
/// programs for the plain pipelines).
fn world_shader(materials: &str) -> String {
    use operandi_core::blender_principled::{SURFACE_ROWS, list};
    let fill = [
        (
            "{material_curvature}",
            crate::gpu_scene::MATERIAL_CURVATURE as usize,
        ),
        ("{list_len}", operandi_core::shader_wgsl::LIST_LEN),
        ("{surface_rows}", SURFACE_ROWS),
        ("{flags}", list::FLAGS),
        ("{cut}", list::CUT),
        ("{h}", list::HEIGHT),
        ("{hx}", list::HEIGHT_RIGHT),
        ("{hy}", list::HEIGHT_DOWN),
        ("{normal}", list::NORMAL),
        ("{displacement}", list::DISPLACEMENT),
        ("{displaced}", list::DISPLACED),
        ("{clear_binding}", CLEAR_BINDING as usize),
        ("{behind_binding}", BEHIND_BINDING as usize),
        (
            "{pull_points}",
            crate::graphics::wire_pull::POINTS_BINDING as usize,
        ),
        (
            "{pull_strokes}",
            crate::graphics::wire_pull::STROKES_BINDING as usize,
        ),
    ]
    .iter()
    .fold(WORLD_SHADER.to_string(), |s, (k, v)| {
        s.replace(k, &v.to_string())
    });
    let fill = [
        ("{solid_glass}", GLASS_SOLID),
        ("{glass_face}", GLASS_FACE),
        ("{glass_rim}", GLASS_RIM),
        ("{glass_rim_grey}", GLASS_RIM_GREY),
        ("{glass_shine}", GLASS_SHINE),
        ("{glass_spec}", GLASS_SPEC),
        ("{head_strength}", crate::display_shading::advanced_key()),
        ("{refraction}", REFRACTION),
        ("{crowded_apart}", CROWDED_APART),
        ("{no_uv}", crate::uv_checker::NO_UV[0]),
    ]
    .iter()
    .fold(fill, |s, (k, v)| s.replace(k, &format!("{v:?}")));
    let shader = fill
        .replace(
            "//{viewport_lighting}",
            include_str!("viewport_lighting.wgsl"),
        )
        .replace(
            "//{display_shading}",
            &(crate::display_shading::wgsl()
                + &crate::uv_checker::wgsl()
                + &crate::gpu_scene::tint_wgsl()
                + crate::graphics::fill_slim::SLIM_NORMAL_WGSL
                + &screen_reflections::world_shader()
                + &storm_marks::wgsl()
                + &view_colour::world_shader()),
        )
        .replace(
            "//{materials}",
            &(crate::material_gpu::bindings() + materials),
        )
        .replace(
            "//{instance}",
            crate::graphics::instance_draw::INSTANCE_WGSL,
        );
    // Instancer copies drawn by instancing (instance_draw.rs).
    crate::graphics::instance_draw::with_instanced_entries(
        &shader,
        &["vs_fill", "vs_fill_slim", "vs_edge", "vs_pull"],
    )
}
#[cfg(test)]
pub fn world_shader_for_tests(materials: &str) -> String {
    world_shader(materials)
}
fn plain_world_shader() -> String {
    world_shader(&operandi_core::shader_wgsl::module(&[]))
}
/// Passes over each see-through item: far side tint and light, near side
/// tint and light, then refraction's add and take-away halves.
pub const GLASS_PASSES: usize = 6;
/// Refraction's shift of what shows through glass, as a share of the
/// view's height per unit of (IOR − 1) (VM-Q09, provisional, by eye).
pub const REFRACTION: f32 = 0.06;
/// Viewport transparency's look, by eye (provisional, VT-Q02): a
/// see-through surface reflects `GLASS_FACE` of the light facing the eye,
/// rising to `GLASS_RIM` at its silhouette, in grey `GLASS_RIM_GREY`, with a
/// key light highlight (`GLASS_SHINE` sharpness, `GLASS_SPEC` strength).
/// Shown solid, it leans toward its Transparent Color times `GLASS_SOLID`.
const GLASS_FACE: f32 = 0.06;
const GLASS_RIM: f32 = 0.6;
const GLASS_RIM_GREY: f32 = 0.85;
const GLASS_SHINE: f32 = 60.;
const GLASS_SPEC: f32 = 0.5;
const GLASS_SOLID: f32 = 0.75;
pub(crate) const WORLD_SHADER: &str = r#"
struct Camera { eye: vec4<f32>, right: vec4<f32>, up: vec4<f32>, forward: vec4<f32>, params: vec4<f32>, view: vec4<f32> };
@group(0) @binding(0) var<uniform> cam: Camera;
//{display_shading}
//{viewport_lighting}
// Where the item's cached geometry is drawn (gpu.rs Placement): identity
// unless a drag moved the whole item since it was built.
// sel (gpu.rs Selected): x = fill as a whole selected item, y = strokes as
// its selection highlight, z = mesh wire (the wire fade applies), w = how
// much of sel_fill covers the polygon's own colour; sel_fill and sel_wire
// are those colours.
struct Placement { m: mat4x4<f32>, n: mat4x4<f32>, local: mat4x4<f32>, ln: mat4x4<f32>, sel: vec4<f32>, sel_fill: vec4<f32>, sel_wire: vec4<f32>, diffuse_slot: u32 };
@group(3) @binding(0) var<uniform> place: Placement;
//{instance}
//{materials}
// Viewport transparency (gpu.rs CLEAR_BINDING): per material instance,
// (Transparent Color as a tint, how much shows through); row 0 opaque.
@group(2) @binding({clear_binding}) var<storage, read> op_clear: array<vec4<f32>>;
// The view as it was before see-through surfaces drew (BehindGpu).
@group(2) @binding({behind_binding}) var op_behind: texture_2d<f32>;
// An Instancer copy drawn by instancing goes through its own matrix
// first (instance_draw.rs; the identity otherwise).
fn placed(p: vec3<f32>) -> vec3<f32> { return (place.m * (inst_m * vec4<f32>(p, 1.0))).xyz; }
struct Out {
  @builtin(position) position: vec4<f32>,
  @location(0) color: vec4<f32>,
  @location(1) @interpolate(linear, center) stroke: vec2<f32>,
};
struct FillOut {
  @builtin(position) position: vec4<f32>,
  @location(0) color: vec4<f32>,
  @location(1) world: vec3<f32>,
  @location(2) normal: vec3<f32>,
  @location(3) map: vec4<f32>,
  // Material programs (material_gpu.rs): the item's own point, the UVs
  // and the instance (0: the vertex colour).
  @location(4) local: vec3<f32>,
  @location(5) uv: vec2<f32>,
  @location(6) @interpolate(flat) program: u32,
  // HT-5/HT-6 tints (gpu_scene.rs `Tint`): weight, UV distortion.
  @location(7) tint_w: vec4<f32>,
  @location(8) tint_d: vec4<f32>,
  // The point less the eye (`eye_relative`). Slopes and the eye direction
  // come from this, not `world`: zoomed right in, one pixel spans less
  // than a float step of a world position, so `world`'s slopes were noise
  // and the shading speckled (Knut, 12-05). Near the eye this is small,
  // so its float steps are fine.
  @location(9) rel: vec3<f32>,
  // An Instancer copy drawn by instancing: the rows of its matrix
  // (instance_draw.rs), so material programs read their normals in the
  // copy's own space. All zero from shaders that don't set them.
  @location(10) @interpolate(flat) inst_r0: vec4<f32>,
  @location(11) @interpolate(flat) inst_r1: vec4<f32>,
  @location(12) @interpolate(flat) inst_r2: vec4<f32>,
};
// Where an edge running behind the near clip is cut, as a multiple of the
// near distance (camera.rs NEAR_KEEP).
const NEAR_KEEP: f32 = 1.01;
// GitHub #30: how far edges and points are pulled toward the eye so they
// win over their own polygon. The pull was a share of the view depth
// (0.2% for edges), which on thin walls seen from a few metres let edges
// behind a front face show past its rim. Now it is at most `max_pull` in
// depth-buffer units, a few dozen float steps: enough to clear the
// polygon's own depth, far less than a wall's thickness up close. Far out
// (where the buffer is coarser) the old share is the smaller and stays.
fn pulled(clip: vec4<f32>, share: f32, max_pull: f32) -> vec4<f32> {
  var c = clip;
  if (cam.params.z > 0.5) {
    c.z = c.z - min(cam.params.w * share, max_pull * c.w);
  } else {
    c.z = c.z - min(cam.forward.w * share, max_pull);
  }
  return c;
}
const EDGE_PULL: f32 = 1e-6;
const DOT_PULL: f32 = 2e-6;
// A point less the eye, worked out per corner (each corner's rounding is
// then a fixed tiny offset, smooth across the polygon, not per-pixel
// noise).
fn eye_relative(p: vec3<f32>) -> vec3<f32> {
  return p - cam.eye.xyz;
}
// The polygon's own normal from its slope across the pixel, facing the
// eye (see FillOut.rel), and the direction toward the eye.
fn to_eye_of(rel: vec3<f32>) -> vec3<f32> {
  if (cam.params.z > 0.5 && length(rel) > 0.0) { return normalize(-rel); }
  return -cam.forward.xyz;
}
fn flat_normal(dx: vec3<f32>, dy: vec3<f32>, to_eye: vec3<f32>) -> vec3<f32> {
  var n = cross(dx, dy);
  if (length(n) > 0.0) { n = normalize(n); } else { n = to_eye; }
  if (dot(n, to_eye) < 0.0) { n = -n; }
  return n;
}
fn project(p: vec3<f32>) -> vec4<f32> {
  let d = p - cam.eye.xyz;
  let z = dot(d, cam.forward.xyz);
  let xy = vec2(dot(d, cam.right.xyz) * cam.params.x, dot(d, cam.up.xyz) * cam.params.y);
  let jitter = vec2(cam.right.w, cam.up.w);
  if (cam.params.z > 0.5) { return vec4<f32>(xy + jitter * z, z - cam.params.w, z); }
  return vec4<f32>(xy + jitter, (z + cam.eye.w) / cam.params.w, 1.0);
}
// Viewport transparency: whether a corner's polygon draws see-through in
// this look (Show Material Transparency on, a style that shows materials).
fn untextured_surface(ins: vec4<u32>) -> bool {
  return i32(look.mode.x + 0.5) == 9 && look.advanced.y < 0.5
      && ins.z != 0u && op_params[ins.z - 1u].w > 0.5;
}
fn surface_clear(program: u32) -> vec4<f32> {
  let ins = op_instances[program];
  if (untextured_surface(ins)) { return op_params[ins.z - 2u]; }
  return op_clear[program];
}
fn glassy(program: u32) -> bool {
  return look.glass.x > 0.5 && surface_clear(program).w > 0.0;
}
// The solid pass: see-through polygons are left to the glass pass.
@vertex fn vs_fill(@builtin(instance_index) diffuse: u32, @location(0) p: vec3<f32>, @location(1) n: vec3<f32>, @location(2) c: vec4<f32>, @location(3) m: vec4<f32>, @location(4) uv: vec2<f32>, @location(5) program: u32, @location(6) tw: vec4<f32>, @location(7) td: vec4<f32>) -> FillOut {
  var out = diffuse_vertex(diffuse, p, n, c, m, uv, program);
  out.tint_w = tw; out.tint_d = td;
  if (glassy(out.program)) { out.position = vec4<f32>(0.0, 0.0, 2.0, 1.0); }
  return out;
}
// The glass pass: only the see-through polygons.
@vertex fn vs_glass(@location(0) p: vec3<f32>, @location(1) n: vec3<f32>, @location(2) c: vec4<f32>, @location(3) m: vec4<f32>, @location(4) uv: vec2<f32>, @location(5) program: u32, @location(6) tw: vec4<f32>, @location(7) td: vec4<f32>) -> FillOut {
  var out = fill_vertex(p, n, c, m, uv, program);
  out.tint_w = tw; out.tint_d = td;
  if (!glassy(out.program)) { out.position = vec4<f32>(0.0, 0.0, 2.0, 1.0); }
  return out;
}
// A slim corner (fill_slim.rs): the solid pass of a mesh whose corners
// carry no vertex map, UVs, material program or tint, so they are put
// back here as the full corner holds them for such a mesh: the theme's No
// Vertex Map colour (look.plain_map), no UVs, program 0 (opaque, never
// glassy) and no tints.
@vertex fn vs_fill_slim(@builtin(instance_index) diffuse: u32, @location(0) p: vec3<f32>, @location(1) n: u32, @location(2) c: vec4<f32>) -> FillOut {
  var out = diffuse_vertex(diffuse, p, slim_normal(n), c, look.plain_map, vec2<f32>({no_uv}), 0u);
  out.tint_w = vec4<f32>(0.0); out.tint_d = vec4<f32>(0.0);
  return out;
}
// VM-Q11: the Advanced style moves a corner along its normal by its
// material's displacement (scene units, the item's own space), evaluated
// here from the per-pixel list, so it follows every drag. Corners without
// a smooth normal (faceted polygons) stay put.
fn displaced(p0: vec3<f32>, n: vec3<f32>, c: vec4<f32>, uv: vec2<f32>, program: u32) -> vec3<f32> {
  if (i32(look.mode.x + 0.5) != 9 || look.advanced.x < 1.5 || look.advanced.y < 0.5 || program == 0u || place.sel.x > 0.5 || length(n) <= 0.0) { return p0; }
  let ins = op_instances[program];
  let code = (ins.w & ~{material_curvature}u) >> 1u;
  if (code == 0u) { return p0; }
  let local = (place.local * vec4<f32>(p0, 1.0)).xyz;
  let ln = normalize((transpose(inst_m) * place.ln * vec4<f32>(normalize(n), 0.0)).xyz);
  let s = OpSp(local, uv, ln, c.rgb, 0.0);
  let l = op_list(code, s, s, s, ins.z + {surface_rows}u);
  if (l[{displaced}].x < 0.5) { return p0; }
  return p0 + normalize(n) * l[{displacement}].x;
}
fn diffuse_vertex(slot: u32, p: vec3<f32>, n: vec3<f32>, c: vec4<f32>, m: vec4<f32>, uv: vec2<f32>, program: u32) -> FillOut {
  // Marked component and locked fills keep their own baked highlight.
  if (slot != 0u && m.a > 0.5) { return fill_vertex(p, n, vec4<f32>(op_clear[slot].rgb, 1.0), m, uv, slot); }
  return fill_vertex(p, n, c, m, uv, program);
}
fn fill_vertex(p0: vec3<f32>, n: vec3<f32>, c: vec4<f32>, m: vec4<f32>, uv: vec2<f32>, program: u32) -> FillOut {
  let p = displaced(p0, n, c, uv, program);
  let w = placed(p);
  var out: FillOut; out.position = project(w); out.color = c; out.world = w; out.rel = eye_relative(w);
  out.normal = (place.n * inst_n * vec4<f32>(n, 0.0)).xyz; out.map = m;
  out.local = (place.local * vec4<f32>(p, 1.0)).xyz; out.uv = uv; out.program = program;
  let inst_t = transpose(inst_m); out.inst_r0 = inst_t[0]; out.inst_r1 = inst_t[1]; out.inst_r2 = inst_t[2];
  // A whole selected item: every polygon in the selection fill, marked as
  // a highlight, without its material program (gpu_scene.rs Source::base).
  if (place.sel.x > 0.5) { out.color = mix(c, place.sel_fill, place.sel.w); out.map = vec4<f32>(m.rgb, 0.0); out.program = 0u; }
  return out;
}
// sRGB encoding (egui's), so a program's linear colour lights like the
// gamma-encoded vertex colours.
fn op_encode(c: vec3<f32>) -> vec3<f32> {
  return select(1.055 * pow(c, vec3<f32>(1.0 / 2.4)) - 0.055, 12.92 * c, c <= vec3<f32>(0.0031308));
}
// A material program's colour (image layers per pixel), gamma-encoded.
// `flat` is the polygon's eye-facing normal; d* are the inputs' changes
// across one pixel, for the image lookups' mip levels.
fn material_base(in: FillOut, flat: vec3<f32>, dlx: vec3<f32>, dly: vec3<f32>, dux: vec2<f32>, duy: vec2<f32>, dsx: vec3<f32>, dsy: vec3<f32>) -> vec3<f32> {
  let ins = op_instances[in.program];
  if (ins.x == 0u) { return in.color.rgb; }
  let s = op_points(in, flat, dlx, dly, dux, duy, dsx, dsy);
  let lin = op_material(ins.x, s[0], s[1], s[2], ins.y);
  return op_encode(clamp(lin, vec3<f32>(0.0), vec3<f32>(1.0)));
}
// The three shading points a program reads: the pixel's and those one
// pixel right and down. The shading normal is the one the CPU fold uses:
// the corner normals when the material is smooth, else the polygon's; in
// the item's own space.
fn op_points(in: FillOut, flat: vec3<f32>, dlx: vec3<f32>, dly: vec3<f32>, dux: vec2<f32>, duy: vec2<f32>, dsx: vec3<f32>, dsy: vec3<f32>) -> array<OpSp, 3> {
  var sn = flat;
  if (length(in.normal) > 0.0) {
    var s = normalize(in.normal);
    if (dot(s, flat) < 0.0) { s = -s; }
    sn = s;
  }
  var ln = (place.ln * vec4<f32>(sn, 0.0)).xyz;
  if (dot(in.inst_r0, in.inst_r0) > 0.0) {
    ln = (mat4x4<f32>(in.inst_r0, in.inst_r1, in.inst_r2, vec4<f32>(0.0, 0.0, 0.0, 1.0)) * vec4<f32>(ln, 0.0)).xyz;
  }
  // Incidence (degrees): 0 facing the eye, 90 edge-on, as the renderer.
  let to_eye = to_eye_of(in.rel);
  let inc = degrees(acos(clamp(dot(sn, to_eye), 0.0, 1.0)));
  return array<OpSp, 3>(
    OpSp(in.local, in.uv, ln, in.color.rgb, inc),
    OpSp(in.local + dlx, in.uv + dux, ln, in.color.rgb + dsx, inc),
    OpSp(in.local + dly, in.uv + duy, ln, in.color.rgb + dsy, inc),
  );
}
@fragment fn fs_fill(in: FillOut) -> @location(0) vec4<f32> {
  // Opaque scratch alpha carries effect eligibility until the composite.
  let curvature = look.curvature.y > 0.0 ||
      (look.curvature.y < 0.0 && (op_instances[in.program].w & {material_curvature}u) != 0u);
  let ao = look.advanced_effects.w > 0.5;
  let marker = select(1.0, 0.0, ao);
  let alpha = select(marker, select(1.0, 2.0, ao) / 255.0, curvature);
  let rgb = fill_rgb(in, true, true);
  return vec4<f32>(mix(rgb, look.hover_tint.rgb, look.hover_tint.a), alpha);
}
// Compact meshes and patch rollovers supply their own small triangle list.
@fragment fn fs_overlay(in: FillOut) -> @location(0) vec4<f32> {
  let shaded = vec4<f32>(fill_rgb(in, true, false), 1.0);
  // Strip marks are opaque and shaded. Hover colours already carry
  // premultiplied alpha, ready to composite over the material.
  return select(shaded, in.color, in.color.a < 0.5);
}
// A screen-anchored 4x4 Bayer threshold, centred on zero and scaled to
// one code step of the RGBA8 target.
fn ordered_dither(position: vec2<f32>) -> f32 {
  let bayer = array<u32, 16>(0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5);
  let p = vec2<u32>(position) % vec2<u32>(4u);
  return ((f32(bayer[p.y * 4u + p.x]) + 0.5) / 16.0 - 0.5) / 255.0;
}
fn fast_curvature(in: FillOut, dx: vec3<f32>, dy: vec3<f32>, face: vec3<f32>) -> f32 {
  // The normal turns along the tangent on a ridge and against it in a valley.
  // Use the interpolated mesh normal so normal-map detail does not alter Fast.
  let normal_length = length(in.normal);
  let n = in.normal / max(normal_length, 1.0e-6);
  let nx = dpdx(n);
  let ny = dpdy(n);
  let facing = select(-1.0, 1.0, dot(n, face) >= 0.0);
  let tangent_x = dx / max(length(dx), 1.0e-6);
  let tangent_y = dy / max(length(dy), 1.0e-6);
  // Widen the response of a one-pixel derivative to make broad forms visible.
  const RESPONSE_PIXELS: f32 = 8.0;
  return clamp(facing * (dot(nx, tangent_x) + dot(ny, tangent_y)) * RESPONSE_PIXELS, -1.0, 1.0);
}
// The styled colour of a fill pixel. `solid`: drawn opaque, so a
// see-through surface (shown solid: the setting off, a style that doesn't
// show materials, a subdivision patch) leans toward its Transparent Color
// instead of going black at Diffuse Amount 0 (provisional, VT-Q04).
fn fill_rgb(in: FillOut, solid: bool, opaque_pass: bool) -> vec3<f32> {
  // Derivatives first, while control flow is uniform.
  let dwx = dpdx(in.rel); let dwy = dpdy(in.rel);
  let dlx = dpdx(in.local); let dly = dpdy(in.local);
  let dux = dpdx(in.uv); let duy = dpdy(in.uv);
  let dsx = dpdx(in.color.rgb); let dsy = dpdy(in.color.rgb);
  let to_eye = to_eye_of(in.rel);
  // The polygon's own normal from the surface's slope, facing the eye
  // (back faces are culled).
  var n = flat_normal(dwx, dwy, to_eye);
  var base = in.color.rgb;
  let style = i32(look.mode.x + 0.5);
  var curvature = 0.0;
  let strength = look.curvature.x;
  if (look.mode.x == 9.0 && strength != 0.0) {
    curvature = fast_curvature(in, dwx, dwy, n) * abs(strength);
  }
  let textures = style != 9 || look.advanced.y > 0.5;
  if (in.program != 0u && textures) { base = material_base(in, n, dlx, dly, dux, duy, dsx, dsy); }
  let ins = op_instances[in.program];
  if (strength < 0.0 && (ins.w & {material_curvature}u) == 0u) { curvature = 0.0; }
  let alternate = untextured_surface(ins);
  if (alternate) { base = op_encode(op_params[ins.z - 1u].rgb); }
  // UVT-114 Checker (approved Operandi extra): the numbered check through
  // the polygon's UVs replaces its colour; polygons without UVs keep it.
  if (look.glass.y > 0.5 && in.uv.x > -1.0e8) { base = op_checker(in.uv); }
  // HT-5/HT-6: the weight map's or UV distortion's tint, lit like the
  // colour it covers (gpu_scene.rs tint_wgsl).
  base = op_tint(base, in.tint_w, in.tint_d);
  let clear = surface_clear(in.program);
  if (solid && clear.w > 0.0) { base = mix(base, clear.rgb * {solid_glass}, clear.w); }
  // The polygon's principled values for Advanced (blender_principled.rs),
  // else the plain fill's; with a list, the ones that read images per
  // pixel, its bump, normal map and cut-out.
  var surface = op_default_surface();
  var list: array<vec3<f32>, {list_len}>;
  var listed = false;
  if (in.program != 0u) {
    if (alternate) {
      surface = op_surface(ins.z - 2u - {surface_rows}u);
    } else if ((ins.w & 1u) != 0u) {
      surface = op_surface(ins.z);
    }
    let code = (ins.w & ~{material_curvature}u) >> 1u;
    if (code != 0u && style == 9 && look.advanced.x > 0.5 && look.advanced.y > 0.5) {
      let s = op_points(in, n, dlx, dly, dux, duy, dsx, dsy);
      list = op_list(code, s[0], s[1], s[2], ins.z + {surface_rows}u);
      surface = op_listed_surface(surface, list);
      listed = true;
      if (look.advanced.x > 1.5 && list[{flags}].z > 0.5 && list[{cut}].x > 0.5) { discard; }
    }
  }
  // Smoothing: the corners' averaged normals, on the same side.
  if (look.mode.y > 0.5 && (style != 9 || look.advanced.x > 0.5) && length(in.normal) > 0.0) {
    var s = normalize(in.normal);
    if (dot(s, n) < 0.0) { s = -s; }
    n = s;
  }
  if (listed) {
    let n_geo = n;
    if (look.advanced.w > 0.5 && list[{flags}].x > 0.5) { n = op_bump(n, dwx, dwy, list[{h}].x, list[{hx}].x, list[{hy}].x); }
    if (look.advanced.z > 0.5 && list[{flags}].y > 0.5) { n = op_normal_map(n, dwx, dwy, dux, duy, list[{normal}]); }
    // Clearcoat Bump: the coat follows the relief by that share.
    if (surface.coat > 0.0) {
      let cn = mix(n_geo, n, clamp(surface.coat_bump, 0.0, 1.0));
      if (length(cn) > 0.0) { surface.coat_n = normalize(cn); }
    }
  }
  // Highlighted polygons (selection, locked, rollover) carry map alpha 0
  // (gpu_scene.rs `marked`): the style first, the highlight on top.
  if (opaque_pass && style == 9 && look.advanced.x > 0.5 && in.map.a >= 0.5) {
    scene_reflection = screen_reflection(in.rel, to_eye, n, surface.roughness);
  }
  var rgb = shade_marked(style, base, in.map.rgb, n, to_eye, in.world, true, in.map.a < 0.5, surface);
  if (curvature != 0.0) {
    let tone = select(vec3<f32>(0.0), vec3<f32>(1.0), curvature > 0.0);
    rgb = mix(rgb, tone, abs(curvature));
  }
  // Advanced viewport §6: the view's colour space, then the dither.
  if (style == 9) { rgb = view_colour(rgb); }
  if (style == 9 && look.advanced_effects.x > 0.5) {
    return clamp(rgb + ordered_dither(in.position.xy), vec3<f32>(0.0), vec3<f32>(1.0));
  }
  return rgb;
}
// Viewport transparency's edge terms for a see-through pixel: (how much the
// surface reflects at this angle, its key light highlight). Facing the eye
// it reflects a little, toward its silhouette much more, so clear glass
// keeps its shape (VT-01's visible edges) without refraction.
fn glass_normal(in: FillOut, to_eye: vec3<f32>) -> vec3<f32> {
  let n = flat_normal(dpdx(in.rel), dpdy(in.rel), to_eye);
  if (look.mode.y > 0.5 && length(in.normal) > 0.0) {
    let smooth_normal = normalize(in.normal);
    return select(smooth_normal, -smooth_normal, dot(smooth_normal, n) < 0.0);
  }
  return n;
}
fn glass_rim(n: vec3<f32>, to_eye: vec3<f32>) -> f32 {
  let facing = clamp(dot(n, to_eye), 0.0, 1.0);
  return mix({glass_face}, {glass_rim}, pow(1.0 - facing, 3.0));
}
// First pass of a see-through side: what is behind keeps the share that
// shows through, tinted, less what the surface reflects (multiplied in).
@fragment fn fs_glass_tint(in: FillOut) -> @location(0) vec4<f32> {
  return fs_glass_tint_value(in);
}
fn fs_glass_tint_value(in: FillOut) -> vec4<f32> {
  let c = surface_clear(in.program);
  let v = to_eye_of(in.rel);
  let rim = glass_rim(glass_normal(in, v), v);
  return vec4<f32>(c.rgb * c.w * (1.0 - rim), 1.0);
}
// Second pass: the surface's own styled colour for the share that doesn't
// show through, plus its reflection and highlight (added). Alpha counts
// as covered, so the picture composites over an empty background.
@fragment fn fs_glass_light(in: FillOut) -> @location(0) vec4<f32> {
  return fs_glass_light_value(in);
}
fn fs_glass_light_value(in: FillOut) -> vec4<f32> {
  let c = surface_clear(in.program);
  let body = fill_rgb(in, false, false);
  let v = to_eye_of(in.rel);
  let n = glass_normal(in, v);
  let rim = glass_rim(n, v);
  let spec = viewport_glass_specular(in.world, n, v, {glass_shine}, {glass_spec} / {head_strength});
  let rgb = body * (1.0 - c.w) + vec3<f32>(rim * {glass_rim_grey}) + spec;
  return vec4<f32>(rgb, 1.0 - c.w * (1.0 - rim));
}
// Refraction (VM-Q09, provisional): the near side shows what is behind it
// shifted against its normal, by (IOR - 1) × {refraction} of the view's
// height. The tint pass already dimmed the straight-through picture; this
// adds the difference to the shifted one, split into a part to add and a
// part to take away (render targets clamp negative colours).
fn glass_refracted(in: FillOut) -> vec3<f32> {
  let c = surface_clear(in.program);
  let to_eye = to_eye_of(in.rel);
  var n = flat_normal(dpdx(in.rel), dpdy(in.rel), to_eye);
  if (look.mode.y > 0.5 && length(in.normal) > 0.0) {
    var s = normalize(in.normal);
    if (dot(s, n) < 0.0) { s = -s; }
    n = s;
  }
  var ior = 1.5;
  let ins = op_instances[in.program];
  if (untextured_surface(ins)) { ior = op_surface(ins.z - 2u - {surface_rows}u).ior; }
  else if ((ins.w & 1u) != 0u) { ior = op_surface(ins.z).ior; }
  let size = vec2<f32>(textureDimensions(op_behind));
  // Screen y runs down.
  let shift = vec2<f32>(-dot(n, cam.right.xyz), dot(n, cam.up.xyz)) * (ior - 1.0) * {refraction} * size.y;
  let here = in.position.xy / size;
  let there = clamp((in.position.xy + shift) / size, vec2<f32>(0.0), vec2<f32>(1.0));
  let through = c.rgb * c.w * (1.0 - glass_rim(n, to_eye));
  let a = textureSampleLevel(op_behind, op_smp_l_c, here, 0.0).rgb;
  let b = textureSampleLevel(op_behind, op_smp_l_c, there, 0.0).rgb;
  return (b - a) * through;
}
@fragment fn fs_glass_refract_add(in: FillOut) -> @location(0) vec4<f32> {
  return vec4<f32>(max(glass_refracted(in), vec3<f32>(0.0)), 0.0);
}
@fragment fn fs_glass_refract_sub(in: FillOut) -> @location(0) vec4<f32> {
  return vec4<f32>(max(-glass_refracted(in), vec3<f32>(0.0)), 0.0);
}
// Transparency Overrides (VP-80): Ghost tints the polygons facing the eye
// with the front colour at its opacity and draws those facing away with
// the back colour; X-Ray drops the front ones. Flat Shaded skips lighting.
@fragment fn fs_fill_clear(in: FillOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
  let mode = i32(look.t_mode.x + 0.5);
  if (mode == 2 && front) { discard; }
  var c = look.t_back;
  if (front) { c = look.t_front; }
  if (c.a <= 0.0) { discard; }
  var rgb = c.rgb;
  if (look.t_mode.y < 0.5) {
    let to_eye = to_eye_of(in.rel);
    let n = flat_normal(dpdx(in.rel), dpdy(in.rel), to_eye);
    rgb = shade(i32(look.mode.x + 0.5), c.rgb, in.map.rgb, n, to_eye, in.world, false);
  }
  return vec4<f32>(rgb, c.a);
}
// A whole selected item's wire drawn as its selection highlight (gpu.rs
// Selected): the selection colour at the highlight width.
// A stroke corner's packed bytes (`edge_vertex`): which end of the edge
// (0 or 1), which side (0 for -1, 1 for +1), how many polygons' strokes it
// stands for, and its width in sixteenths of a point. As the (end, side,
// width) the stroke is laid out from.
fn stroke_k(q: vec4<u32>) -> vec3<f32> {
  return vec3<f32>(f32(q.x), f32(q.y) * 2.0 - 1.0, f32(q.w) / 16.0);
}
// A giant mesh's wire is one record per stroke (gpu_scene.rs
// `ItemGeometry::strokes`), drawn as six-corner instances: corner `i` takes
// the end and side the six stored corners have (`stroke_uses`: end
// 0,0,1,0,1,1 and side -,+,+,-,+,-), as bits of 52 and 22.
fn stroke_q(q: vec4<u32>, i: u32) -> vec4<u32> {
  return vec4<u32>((52u >> i) & 1u, (22u >> i) & 1u, q.z, q.w);
}
// A big mesh's wire drawn from a table of its points (wire_pull.rs): six
// plain vertices a stroke, the stroke found from the vertex number. Its
// record is three words: its two ends' numbers in the table, then its
// style (bits 0-5: two words of the styles at the table's head, colour and
// width), 64 Fade Wireframe on Small Polygons keeps it however short, 128
// it stands for two polygons' strokes, and from bit 8 each side's normal
// in 12 bits (`pull_side`).
@group(2) @binding({pull_points}) var<storage, read> w_points: array<f32>;
@group(2) @binding({pull_strokes}) var<storage, read> w_strokes: array<u32>;
struct PullStroke { a: vec3<f32>, b: vec3<f32>, q: vec4<u32>, c: vec4<f32>, s1: vec4<f32>, s2: vec4<f32>, kept: bool, crowded: bool };
fn pull_point(k: u32) -> vec3<f32> {
  return vec3<f32>(w_points[k * 3u], w_points[k * 3u + 1u], w_points[k * 3u + 2u]);
}
// A side's normal (wire_pull.rs `side_bits`): two octahedral numbers of 6
// bits; all zero where there is no polygon.
fn pull_side(bits: u32) -> vec3<f32> {
  if (bits == 0u) { return vec3<f32>(0.0); }
  let o = vec2<f32>(f32(bits & 63u), f32((bits >> 6u) & 63u)) / 63.0 * 2.0 - 1.0;
  var n = vec3<f32>(o, 1.0 - abs(o.x) - abs(o.y));
  if (n.z < 0.0) {
    let s = select(vec2<f32>(-1.0), vec2<f32>(1.0), n.xy >= vec2<f32>(0.0));
    n = vec3<f32>((1.0 - abs(n.yx)) * s, n.z);
  }
  // As a byte a number, the form six stored corners send.
  return round(normalize(n) * 127.0) / 127.0;
}
fn pull_stroke(i: u32) -> PullStroke {
  let r = (i / 6u) * 3u;
  let w = w_strokes[r + 2u];
  let style = 1u + (w & 63u) * 2u;
  let wide = bitcast<u32>(w_points[style + 1u]);
  var p: PullStroke;
  p.a = pull_point(w_strokes[r]);
  p.b = pull_point(w_strokes[r + 1u]);
  p.q = stroke_q(vec4<u32>(0u, 0u, 1u + ((w >> 7u) & 1u), wide & 255u), i % 6u);
  // Decoded as x / 255, as the vertex stage reads an Unorm8x4 colour:
  // Metal's unpack4x8unorm can land one step of 255 away from that, and a
  // pulled stroke must blend exactly as the same stroke's six corners.
  let cw = bitcast<u32>(w_points[style]);
  p.c = vec4<f32>(f32(cw & 255u), f32((cw >> 8u) & 255u), f32((cw >> 16u) & 255u), f32(cw >> 24u)) / 255.0;
  p.kept = ((w >> 6u) & 1u) == 1u;
  p.crowded = (wide >> 8u) == 1u;
  p.s1 = vec4<f32>(pull_side((w >> 8u) & 4095u), 0.0);
  p.s2 = vec4<f32>(pull_side(w >> 20u), 0.0);
  return p;
}
// What `kept` reads, for a stroke whose record already says: marked never
// to fade when kept, else as one in a crowd, its sides only for `facing`.
fn pull_fade_sides(p: PullStroke) -> array<vec4<f32>, 2> {
  if (p.kept) { return array<vec4<f32>, 2>(vec4<f32>(0.0, 0.0, 0.0, 1.0), vec4<f32>(0.0)); }
  return array<vec4<f32>, 2>(p.s1, vec4<f32>(p.s2.xyz, select(1.0, 0.5, p.crowded)));
}
@vertex fn vs_pull(@builtin(vertex_index) i: u32) -> Out { let p = pull_stroke(i); let f = pull_fade_sides(p); return edge_main(p.a, p.b, p.q, p.c, f[0], f[1]); }
@vertex fn vs_pull_topo(@builtin(vertex_index) i: u32) -> Out { let p = pull_stroke(i); return edge_topo_main(p.a, p.b, p.q, p.c, p.s1, p.s2); }
@vertex fn vs_pull_xray(@builtin(vertex_index) i: u32) -> Out { let p = pull_stroke(i); let f = pull_fade_sides(p); return edge_xray_main(p.a, p.b, p.q, p.c, f[0], f[1]); }
fn highlight_k(k: vec3<f32>) -> vec3<f32> {
  if (place.sel.y > 0.5) { return vec3<f32>(k.x, k.y, 2.0); }
  return k;
}
fn highlight_c(c: vec4<f32>) -> vec4<f32> {
  if (place.sel.y > 0.5) { return place.sel_wire; }
  return c;
}
@vertex fn vs_edge(@location(0) a: vec3<f32>, @location(1) b: vec3<f32>, @location(2) q: vec4<u32>, @location(3) c_in: vec4<f32>, @location(5) s1: vec4<f32>, @location(6) s2: vec4<f32>) -> Out { return edge_main(a, b, q, c_in, s1, s2); }
@vertex fn vs_stroke(@builtin(vertex_index) i: u32, @location(0) a: vec3<f32>, @location(1) b: vec3<f32>, @location(2) q: vec4<u32>, @location(3) c_in: vec4<f32>, @location(5) s1: vec4<f32>, @location(6) s2: vec4<f32>) -> Out { return edge_main(a, b, stroke_q(q, i), c_in, s1, s2); }
fn edge_main(a: vec3<f32>, b: vec3<f32>, q: vec4<u32>, c_in: vec4<f32>, s1: vec4<f32>, s2: vec4<f32>) -> Out {
  let k_in = stroke_k(q); let uses = f32(q.z);
  let k = highlight_k(k_in); let c = highlight_c(c_in);
  var out = edge_out_fading(a, b, k, c, k_in.z == 0.0 && !kept(a, b, s1, s2), s1, s2);
  out.color.a = twice(out.color.a, uses);
  return out;
}
// Topology Mode (missing-tools-g3 MT7-02): the plain wire in the look's
// Colored overlay colour (Topo Edge), or in the inactive row's colour
// (Topo Back Edge) where every polygon beside it faces away; drawn
// without the depth test, so over the background meshes.
@vertex fn vs_edge_topo(@location(0) a: vec3<f32>, @location(1) b: vec3<f32>, @location(2) q: vec4<u32>, @location(3) c_in: vec4<f32>, @location(5) s1: vec4<f32>, @location(6) s2: vec4<f32>) -> Out { return edge_topo_main(a, b, q, c_in, s1, s2); }
@vertex fn vs_stroke_topo(@builtin(vertex_index) i: u32, @location(0) a: vec3<f32>, @location(1) b: vec3<f32>, @location(2) q: vec4<u32>, @location(3) c_in: vec4<f32>, @location(5) s1: vec4<f32>, @location(6) s2: vec4<f32>) -> Out { return edge_topo_main(a, b, stroke_q(q, i), c_in, s1, s2); }
fn edge_topo_main(a: vec3<f32>, b: vec3<f32>, q: vec4<u32>, c_in: vec4<f32>, s1: vec4<f32>, s2: vec4<f32>) -> Out {
  let k_in = stroke_k(q); let uses = f32(q.z);
  let k = highlight_k(k_in); let c = highlight_c(c_in);
  var out = edge_out_fading(a, b, k, c, false, s1, s2);
  if (k.z == 0.0) {
    var to_eye = -cam.forward.xyz;
    if (cam.params.z > 0.5) { to_eye = cam.eye.xyz - placed((a + b) * 0.5); }
    var front = false;
    var any = false;
    if (dot(s1.xyz, s1.xyz) >= 0.25) {
      any = true;
      front = front || dot((place.n * inst_n * vec4<f32>(s1.xyz, 0.0)).xyz, to_eye) > 0.0;
    }
    if (dot(s2.xyz, s2.xyz) >= 0.25) {
      any = true;
      front = front || dot((place.n * inst_n * vec4<f32>(s2.xyz, 0.0)).xyz, to_eye) > 0.0;
    }
    if (any && !front) { out.color = vec4<f32>(look.inactive.rgb, out.color.a); }
  }
  out.color.a = twice(out.color.a, uses);
  return out;
}
// A stroke standing for two polygons' strokes of one edge (gpu_scene.rs
// EdgeVertex::uses) blends once as the two would: 1 − (1 − α)².
fn twice(alpha: f32, uses: f32) -> f32 {
  if (uses > 1.5) { return 1.0 - (1.0 - alpha) * (1.0 - alpha); }
  return alpha;
}
fn edge_out(a: vec3<f32>, b: vec3<f32>, k: vec3<f32>, c: vec4<f32>) -> Out {
  return edge_out_fading(a, b, k, c, false, vec4<f32>(0.0), vec4<f32>(0.0));
}
// Edges Fade Wireframe on Small Polygons keeps however short, so a dense
// mesh still reads as its shape: strokes marked never to fade (s1.w), open
// borders (no polygon across) and sharp edges (the two polygons turn more
// than the fade's angle, look.wire_fade.w its cosine). Not the contour
// (one polygon facing the eye, the other away), which it kept until
// 2026-12-02: finding it took every stroke through the vertex stage, half
// a frame's work on big meshes, and none of these depend on the view, so
// big meshes send only them (gpu_scene.rs `WireCull`).
fn kept(a: vec3<f32>, b: vec3<f32>, s1: vec4<f32>, s2: vec4<f32>) -> bool {
  // A copy drawn by instancing is scenery: all its wire fades.
  if (is_copy) { return false; }
  // Mesh wires say which fade (wire_pull.rs `kept`); a patch surface's
  // cage edges only bring their sides.
  if (s2.w > 0.25 && s1.w <= 0.5) { return false; }
  if (s1.w > 0.5 || dot(s1.xyz, s1.xyz) < 0.25 || dot(s2.xyz, s2.xyz) < 0.25) { return true; }
  let n1 = normalize((place.n * inst_n * vec4<f32>(s1.xyz, 0.0)).xyz);
  let n2 = normalize((place.n * inst_n * vec4<f32>(s2.xyz, 0.0)).xyz);
  return dot(n1, n2) < look.wire_fade.w;
}
// How far apart on screen, in points, the wires beside edge a-b are: about
// its own length, as the polygons there are about as long as wide, seen as
// slanted as the surface is. On a street seen along it the edges running
// across keep their length but close up on each other, and without this the
// far end went black (Leo, 2026-12-18). Never less than a tenth, so a
// shape's rim keeps the wires that show it turning away.
fn apart_on_screen(a: vec3<f32>, b: vec3<f32>, s1: vec4<f32>, s2: vec4<f32>, half_height: f32) -> f32 {
  let pa = placed(a); let pb = placed(b);
  let mid = (pa + pb) * 0.5;
  var scale = cam.params.y * half_height;
  var to_eye = -cam.forward.xyz;
  if (cam.params.z > 0.5) {
    scale = scale / max(dot(mid - cam.eye.xyz, cam.forward.xyz), 1e-6);
    to_eye = cam.eye.xyz - mid;
  }
  let n = (place.n * inst_n * vec4<f32>(s1.xyz + s2.xyz, 0.0)).xyz;
  var slant = 1.0;
  if (dot(n, n) > 0.0 && dot(to_eye, to_eye) > 0.0) {
    slant = max(abs(dot(normalize(n), normalize(to_eye))), 0.1);
  }
  // A sharp edge or border among many (wire_crowd.rs): blocks side by side
  // draw each gap as several lines.
  let crowd = select(1.0, {crowded_apart}, s2.w > 0.25 && s2.w < 0.75);
  return length(pb - pa) * scale * slant * crowd;
}
// `fades`: Fade Wireframe on Small Polygons applies (gpu.rs WIRE_FADE_*):
// the plain wire and a whole selected item's outline, never the
// highlights of selected polygons or edges.
fn edge_out_fading(a: vec3<f32>, b: vec3<f32>, k: vec3<f32>, c: vec4<f32>, fades: bool, s1: vec4<f32>, s2: vec4<f32>) -> Out {
  var out: Out; out.color = c;
  // The plain wire takes the group's overlay color and opacity; selected,
  // rollover, crease and seam strokes (k.z > 0) keep theirs.
  if (k.z == 0.0) {
    if (look.mode.w > 1.5) { out.color = vec4<f32>(look.wire.rgb, c.a); }
    // Inactive meshes: the plain wire (baked as the Wireframe colour)
    // takes the Inactive Wireframe colour; locked edges keep theirs.
    else if (look.plain.w > 0.5 && all(abs(c.rgb - look.plain.rgb) < vec3<f32>(0.006))) {
      out.color = vec4<f32>(look.inactive.rgb, c.a);
    }
    out.color.a = out.color.a * look.mode.z;
  }
  var ca = project(placed(a)); var cb = project(placed(b));
  let culled = vec4<f32>(0.0, 0.0, 2.0, 1.0);
  // Perspective: an edge with one end behind the near clip is cut where
  // it crosses it (a hair in front, so the pull below stays inside
  // the depth range) rather than dropped, so a long edge running past
  // the eye keeps the part in view as its polygon does (camera.rs
  // `clip_to_near`, the same cut on the CPU). Gone only when both ends
  // are behind.
  if (cam.params.z > 0.5) {
    let keep = cam.params.w * NEAR_KEEP;
    if (ca.w < keep && cb.w < keep) { out.position = culled; return out; }
    // `project` is affine in the point, so clip coordinates interpolate.
    if (ca.w < keep) { ca = mix(ca, cb, (keep - ca.w) / (cb.w - ca.w)); }
    if (cb.w < keep) { cb = mix(cb, ca, (keep - cb.w) / (ca.w - cb.w)); }
  }
  let half = cam.view.xy * 0.5;
  let pa = ca.xy / ca.w * half;
  let pb = cb.xy / cb.w * half;
  let len = length(pb - pa);
  if (len < 1e-5) { out.position = culled; return out; }
  if (fades && place.sel.z > 0.5 && look.wire_fade.x > 0.5) {
    let apart = min(len, apart_on_screen(a, b, s1, s2, half.y));
    let f = clamp((apart - look.wire_fade.y) / (look.wire_fade.z - look.wire_fade.y), max(place.sel.z - 1.0, 0.0), 1.0);
    // Gone: not drawn at all, which is what makes dense meshes cheap.
    if (f <= 0.0) { out.position = culled; return out; }
    out.color.a = out.color.a * f;
  }
  let dir = (pb - pa) / len;
  let normal = vec2<f32>(-dir.y, dir.x);
  // k.z: 0 for the plain edge width, otherwise the width in points.
  let width = select(cam.view.z, k.z, k.z > 0.0);
  var clip = select(ca, cb, k.x > 0.5);
  out.stroke = wire_distance(width, k.y);
  let offset = normal * out.stroke.x / half;
  clip = vec4<f32>(clip.xy + offset * clip.w, clip.z, clip.w);
  // Sit just in front of the edge's own surface (`pulled`).
  out.position = pulled(clip, 0.002, EDGE_PULL); return out;
}
// Give analytic coverage a physical pixel on either side so the rasterizer
// does not clip the filter. System uses the original stroke geometry.
fn wire_distance(width: f32, side: f32) -> vec2<f32> {
  let half_width = width * 0.5;
  let margin = select(look.curvature.w, 0.0, look.curvature.z == 0.0);
  return vec2<f32>(side * (half_width + margin), half_width);
}
@fragment fn fs(in: Out) -> @location(0) vec4<f32> {
  let mode = look.curvature.z;
  let distance = in.stroke.x;
  let half_width = in.stroke.y;
  if (mode == 0.0) { return in.color; }
  if (mode == 1.0) {
    if (distance < -half_width || distance >= half_width) { discard; }
    return in.color;
  }
  // The overlap of a one-pixel footprint with the unexpanded stroke.
  let pixel = look.curvature.w;
  let lo = max(distance - 0.5 * pixel, -half_width);
  let hi = min(distance + 0.5 * pixel, half_width);
  return vec4<f32>(in.color.rgb, in.color.a * clamp((hi - lo) / pixel, 0.0, 1.0));
}
// Selection x-ray: only highlighted strokes (selection, k.z > 0), faded by
// the x-ray opacity in cam.view.w; drawn where the depth test fails.
@vertex fn vs_edge_xray(@location(0) a: vec3<f32>, @location(1) b: vec3<f32>, @location(2) q: vec4<u32>, @location(3) c_in: vec4<f32>, @location(5) s1: vec4<f32>, @location(6) s2: vec4<f32>) -> Out { return edge_xray_main(a, b, q, c_in, s1, s2); }
@vertex fn vs_stroke_xray(@builtin(vertex_index) i: u32, @location(0) a: vec3<f32>, @location(1) b: vec3<f32>, @location(2) q: vec4<u32>, @location(3) c_in: vec4<f32>, @location(5) s1: vec4<f32>, @location(6) s2: vec4<f32>) -> Out { return edge_xray_main(a, b, stroke_q(q, i), c_in, s1, s2); }
fn edge_xray_main(a: vec3<f32>, b: vec3<f32>, q: vec4<u32>, c_in: vec4<f32>, s1: vec4<f32>, s2: vec4<f32>) -> Out {
  let k_in = stroke_k(q); let uses = f32(q.z);
  let k = highlight_k(k_in); let c = highlight_c(c_in);
  var out = edge_out_fading(a, b, k, c, k_in.z == 0.0 && !kept(a, b, s1, s2), s1, s2);
  if (k.z == 0.0) { out.position = vec4<f32>(0.0, 0.0, 2.0, 1.0); }
  out.color.a = twice(out.color.a * cam.view.w, uses);
  return out;
}
struct DotOut { @builtin(position) position: vec4<f32>, @location(0) color: vec4<f32>, @location(1) corner: vec2<f32> };
@vertex fn vs_dot(@location(0) p: vec3<f32>, @location(1) corner: vec2<f32>, @location(2) radius: f32, @location(3) c: vec4<f32>) -> DotOut {
  var out: DotOut; out.color = c; out.corner = corner;
  var clip = project(placed(p));
  if (cam.params.z > 0.5 && clip.w < cam.params.w) { out.position = vec4<f32>(0.0, 0.0, 2.0, 1.0); return out; }
  let half = cam.view.xy * 0.5;
  clip = vec4<f32>(clip.xy + corner * radius / half * clip.w, clip.z, clip.w);
  // Points sit on their surface: a little closer than the edges' pull.
  out.position = pulled(clip, 0.004, DOT_PULL); return out;
}
@fragment fn fs_dot(in: DotOut) -> @location(0) vec4<f32> {
  if (dot(in.corner, in.corner) > 1.0) { discard; }
  return in.color;
}
@fragment fn fs_dot_xray(in: DotOut) -> @location(0) vec4<f32> {
  if (dot(in.corner, in.corner) > 1.0) { discard; }
  return vec4<f32>(in.color.rgb, in.color.a * cam.view.w);
}
// Item mode's silhouette mask (item_outline_gpu.rs): the pipeline's write
// mask picks the channel.
@fragment fn fs_outline_mask() -> @location(0) vec4<f32> { return vec4<f32>(1.0); }
"#;

/// What every pipeline of the resident shader is made with.
pub(crate) struct PipelineParts<'a> {
    pub(crate) device: &'a wgpu::Device,
    pub(crate) layout: &'a wgpu::PipelineLayout,
    pub(crate) shader: &'a wgpu::ShaderModule,
    pub(crate) samples: u32,
}
/// One pipeline of the resident shader: vertex entry point `entry` over
/// `buffer` (stride, attributes), back faces culled or not, writing depth
/// or not; `xray` draws only what surfaces hide, `always` over everything.
/// No attributes: no vertex buffer at all (wire_pull.rs, whose vertex stage
/// reads its lists itself).
pub(crate) fn resident_pipeline(
    parts: &PipelineParts,
    entry: &str,
    (stride, attributes): (u64, &[wgpu::VertexAttribute]),
    cull: bool,
    depth_write: bool,
    xray: bool,
    always: bool,
) -> wgpu::RenderPipeline {
    let (device, layout, shader, samples) =
        (parts.device, parts.layout, parts.shader, parts.samples);
    // An `_inst` entry draws Instancer copies by instancing: their list
    // follows (instance_draw.rs). Otherwise it is its plain entry's twin.
    let instanced = entry.ends_with("_inst");
    let plain = entry.trim_end_matches("_inst");
    let buffer = wgpu::VertexBufferLayout {
        array_stride: stride,
        // A giant mesh's wire: one record per stroke, six corners
        // an instance (`vs_stroke*`).
        step_mode: if plain.starts_with("vs_stroke") {
            wgpu::VertexStepMode::Instance
        } else {
            wgpu::VertexStepMode::Vertex
        },
        attributes,
    };
    let buffers: Vec<wgpu::VertexBufferLayout<'_>> = (!attributes.is_empty())
        .then_some(buffer)
        .into_iter()
        .chain(instanced.then_some(crate::graphics::instance_draw::INSTANCE_LAYOUT))
        .collect();
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("Operandi resident mesh"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some(entry),
            compilation_options: Default::default(),
            buffers: &buffers,
        },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some(match plain {
                "vs_dot" if xray => "fs_dot_xray",
                "vs_dot" => "fs_dot",
                "vs_fill" if !depth_write => "fs_overlay",
                "vs_fill" => "fs_fill",
                _ => "fs",
            }),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: wgpu::TextureFormat::Rgba8Unorm,
                // The overlay's opacity blends the wire over the fill.
                blend: if plain == "vs_fill" && !depth_write {
                    Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING)
                } else {
                    (matches!(plain, "vs_edge" | "vs_stroke" | "vs_pull") || xray || always)
                        .then_some(wgpu::BlendState::ALPHA_BLENDING)
                },
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            front_face: wgpu::FrontFace::Ccw,
            // Shaded view hides polygons facing away, as the projected
            // path's facing test does.
            cull_mode: cull.then_some(wgpu::Face::Back),
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: wgpu::TextureFormat::Depth32Float,
            depth_write_enabled: depth_write,
            // X-ray draws only what the surface hides.
            // Topology Mode draws over everything (MT7-01).
            depth_compare: if always {
                wgpu::CompareFunction::Always
            } else if xray {
                wgpu::CompareFunction::Greater
            } else {
                wgpu::CompareFunction::LessEqual
            },
            stencil: Default::default(),
            bias: if depth_write || xray || always {
                Default::default()
            } else {
                wgpu::DepthBiasState {
                    constant: -2,
                    slope_scale: -1.,
                    clamp: 0.,
                }
            },
        }),
        multisample: wgpu::MultisampleState {
            count: samples,
            ..Default::default()
        },
        multiview: None,
        cache: None,
    })
}
/// Transparency Overrides (VP-80): both sides, blended, no depth written
/// so what lies behind still draws; the Overlay variant (`over`) ignores
/// depth.
fn clear_pipeline(
    parts: &PipelineParts,
    (entry, buffer): (&str, wgpu::VertexBufferLayout<'_>),
    over: bool,
) -> wgpu::RenderPipeline {
    let (device, layout, shader, samples) =
        (parts.device, parts.layout, parts.shader, parts.samples);
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("Operandi see-through fill"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some(entry),
            compilation_options: Default::default(),
            buffers: &[buffer],
        },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some("fs_fill_clear"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: wgpu::TextureFormat::Rgba8Unorm,
                blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            front_face: wgpu::FrontFace::Ccw,
            cull_mode: None,
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: wgpu::TextureFormat::Depth32Float,
            depth_write_enabled: false,
            depth_compare: if over {
                wgpu::CompareFunction::Always
            } else {
                wgpu::CompareFunction::LessEqual
            },
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: wgpu::MultisampleState {
            count: samples,
            ..Default::default()
        },
        multiview: None,
        cache: None,
    })
}
fn view_uniform_layout(device: &wgpu::Device, label: &str) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some(label),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        }],
    })
}

/// Pipelines for geometry kept on the graphics card; the shader projects
/// with the view's camera uniform (see gpu_scene.rs for the math).
fn world_pipelines(
    device: &wgpu::Device,
    samples: u32,
    layouts: [&wgpu::BindGroupLayout; 4],
    pull: bool,
) -> WorldPipelines {
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("Operandi resident mesh shader"),
        source: wgpu::ShaderSource::Wgsl(plain_world_shader().into()),
    });
    // Fills read Advanced's shadow map (group 2); every pipeline shares
    // the layout so the item placement is group 3 for all of them.
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("Operandi resident mesh"),
        bind_group_layouts: &layouts,
        push_constant_ranges: &[],
    });
    let fill_attributes = FILL_ATTRIBUTES;
    let edge_attributes = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Uint8x4, 3 => Unorm8x4, 5 => Snorm8x4, 6 => Snorm8x4];
    let dot_attributes =
        wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x2, 2 => Float32, 3 => Unorm8x4];
    let parts = PipelineParts {
        device,
        layout: &layout,
        shader: &shader,
        samples,
    };
    let make_with = |entry, stride, attributes, cull, depth_write, xray, always| {
        resident_pipeline(
            &parts,
            entry,
            (stride, attributes),
            cull,
            depth_write,
            xray,
            always,
        )
    };
    let make = |entry, stride, attributes, cull, depth_write| {
        make_with(entry, stride, attributes, cull, depth_write, false, false)
    };
    let fill = fill_pipeline(device, &layout, samples, &shader);
    let overlay = make("vs_fill", FILL_STRIDE, &fill_attributes, true, false);
    let edges = make("vs_edge", EDGE_STRIDE, &edge_attributes, false, false);
    let strokes = StrokePipelines {
        plain: make("vs_stroke", EDGE_STRIDE, &edge_attributes, false, false),
        xray: make_with(
            "vs_stroke_xray",
            EDGE_STRIDE,
            &edge_attributes,
            false,
            false,
            true,
            false,
        ),
        topology: make_with(
            "vs_stroke_topo",
            EDGE_STRIDE,
            &edge_attributes,
            false,
            false,
            false,
            true,
        ),
    };
    let pull = pull.then(|| {
        let layouts = [layouts[0], layouts[1], layouts[3]];
        crate::graphics::wire_pull::pipelines(device, &shader, samples, layouts)
    });
    let dots = make("vs_dot", 28, &dot_attributes, false, false);
    let xray_edges = make_with(
        "vs_edge_xray",
        EDGE_STRIDE,
        &edge_attributes,
        false,
        false,
        true,
        false,
    );
    let xray_dots = make_with("vs_dot", 28, &dot_attributes, false, false, true, false);
    let topology_edges = make_with(
        "vs_edge_topo",
        EDGE_STRIDE,
        &edge_attributes,
        false,
        false,
        false,
        true,
    );
    let topology_dots = make_with("vs_dot", 28, &dot_attributes, false, false, false, true);
    let clear = |over| clear_pipeline(&parts, ("vs_fill", FULL_FILL), over);
    let slim_clear = |over| clear_pipeline(&parts, ("vs_fill_slim", SLIM_FILL), over);
    let mask = |entry, buffer| {
        crate::item_outline_gpu::mask_pipelines(device, &layout, samples, &shader, entry, &[buffer])
    };
    let instanced = instanced_pipelines(&parts, &edge_attributes);
    let storm_marks = [("vs_fill", FULL_FILL), ("vs_fill_slim", SLIM_FILL)]
        .map(|corners| storm_marks::pipeline(&parts, corners));
    WorldPipelines {
        storm_marks,
        instanced,
        fill,
        overlay,
        edges,
        dots,
        xray_edges,
        xray_dots,
        topology_edges,
        topology_dots,
        strokes,
        pull,
        clear: clear(false),
        clear_over: clear(true),
        glass: glass_pipelines(device, &layout, samples, &shader),
        outline_mask: mask("vs_fill", FULL_FILL),
        slim: SlimPipelines {
            fill: fill_pipeline_for(
                device,
                &layout,
                samples,
                &shader,
                ("vs_fill_slim", SLIM_FILL),
            ),
            clear: [slim_clear(false), slim_clear(true)],
            outline_mask: mask("vs_fill_slim", SLIM_FILL),
        },
        layout,
    }
}

fn instanced_pipelines(
    parts: &PipelineParts<'_>,
    edge_attributes: &[wgpu::VertexAttribute],
) -> InstancedPipelines {
    let copies = crate::graphics::instance_draw::INSTANCE_LAYOUT;
    let mask = |entry, corners| {
        crate::item_outline_gpu::mask_pipelines(
            parts.device,
            parts.layout,
            parts.samples,
            parts.shader,
            entry,
            &[corners, copies.clone()],
        )
    };
    InstancedPipelines {
        outline_mask: mask("vs_fill_inst", FULL_FILL),
        slim_outline_mask: mask("vs_fill_slim_inst", SLIM_FILL),
        fill: fill_pipeline_with(
            parts.device,
            parts.layout,
            parts.samples,
            parts.shader,
            "vs_fill_inst",
            &[FULL_FILL, crate::graphics::instance_draw::INSTANCE_LAYOUT],
        ),
        slim_fill: fill_pipeline_with(
            parts.device,
            parts.layout,
            parts.samples,
            parts.shader,
            "vs_fill_slim_inst",
            &[SLIM_FILL, crate::graphics::instance_draw::INSTANCE_LAYOUT],
        ),
        edges: resident_pipeline(
            parts,
            "vs_edge_inst",
            (EDGE_STRIDE, edge_attributes),
            false,
            false,
            false,
            false,
        ),
    }
}

/// Viewport transparency's four passes over an item's see-through polygons
/// (`vs_glass` drops the rest): its far side, then its near side, each
/// first dimming and tinting what is behind (`fs_glass_tint`, multiplied
/// in), then adding its own light (`fs_glass_light`). Depth is tested, not
/// written.
fn glass_pipelines(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    samples: u32,
    shader: &wgpu::ShaderModule,
) -> [wgpu::RenderPipeline; GLASS_PASSES] {
    let tint = wgpu::BlendState {
        color: wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::Zero,
            dst_factor: wgpu::BlendFactor::Src,
            operation: wgpu::BlendOperation::Add,
        },
        alpha: wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::Zero,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        },
    };
    let light = wgpu::BlendState {
        color: wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        },
        alpha: wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        },
    };
    let make = |cull: wgpu::Face, entry: &str, blend: wgpu::BlendState| {
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Operandi see-through material"),
            layout: Some(layout),
            vertex: wgpu::VertexState {
                module: shader,
                entry_point: Some("vs_glass"),
                compilation_options: Default::default(),
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: FILL_STRIDE,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &FILL_ATTRIBUTES,
                }],
            },
            fragment: Some(wgpu::FragmentState {
                module: shader,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    blend: Some(blend),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: Some(cull),
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: false,
                depth_compare: wgpu::CompareFunction::LessEqual,
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState {
                count: samples,
                ..Default::default()
            },
            multiview: None,
            cache: None,
        })
    };
    // Refraction's two halves change colour only.
    let keep_alpha = wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::Zero,
        dst_factor: wgpu::BlendFactor::One,
        operation: wgpu::BlendOperation::Add,
    };
    let refract_add = wgpu::BlendState {
        color: light.color,
        alpha: keep_alpha,
    };
    let refract_sub = wgpu::BlendState {
        color: wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::ReverseSubtract,
        },
        alpha: keep_alpha,
    };
    // Culling the near faces draws the far side.
    [
        make(wgpu::Face::Front, "fs_glass_tint", tint),
        make(wgpu::Face::Front, "fs_glass_light", light),
        make(wgpu::Face::Back, "fs_glass_tint", tint),
        make(wgpu::Face::Back, "fs_glass_light", light),
        make(wgpu::Face::Back, "fs_glass_refract_add", refract_add),
        make(wgpu::Face::Back, "fs_glass_refract_sub", refract_sub),
    ]
}

/// The opaque fill pipeline of a resident shader module (the plain one, or
/// one with material programs).
fn fill_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    samples: u32,
    shader: &wgpu::ShaderModule,
) -> wgpu::RenderPipeline {
    fill_pipeline_for(device, layout, samples, shader, ("vs_fill", FULL_FILL))
}
/// `fill_pipeline` for Instancer copies drawn by instancing
/// (instance_draw.rs).
fn fill_inst_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    samples: u32,
    shader: &wgpu::ShaderModule,
) -> wgpu::RenderPipeline {
    let copies = crate::graphics::instance_draw::INSTANCE_LAYOUT;
    fill_pipeline_with(
        device,
        layout,
        samples,
        shader,
        "vs_fill_inst",
        &[FULL_FILL, copies],
    )
}
/// `fill_pipeline` for corners laid out as `buffer`, read by `entry`.
fn fill_pipeline_for(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    samples: u32,
    shader: &wgpu::ShaderModule,
    (entry, buffer): (&str, wgpu::VertexBufferLayout<'_>),
) -> wgpu::RenderPipeline {
    fill_pipeline_with(device, layout, samples, shader, entry, &[buffer])
}
/// `fill_pipeline_for` with vertex lists `buffers` (an instanced fill
/// adds its copies' list, instance_draw.rs).
fn fill_pipeline_with(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    samples: u32,
    shader: &wgpu::ShaderModule,
    entry: &str,
    buffers: &[wgpu::VertexBufferLayout<'_>],
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("Operandi resident fill"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some(entry),
            compilation_options: Default::default(),
            buffers,
        },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some("fs_fill"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: wgpu::TextureFormat::Rgba8Unorm,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            front_face: wgpu::FrontFace::Ccw,
            cull_mode: Some(wgpu::Face::Back),
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: wgpu::TextureFormat::Depth32Float,
            depth_write_enabled: true,
            depth_compare: wgpu::CompareFunction::LessEqual,
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: wgpu::MultisampleState {
            count: samples,
            ..Default::default()
        },
        multiview: None,
        cache: None,
    })
}

/// The Reflection matcaps on the graphics card: one array layer per
/// built-in, then `matcap::MAX_CUSTOM` slots filled when a view first
/// chooses a loaded image (an unreadable one draws the default).
struct MatcapGpu {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    /// Which custom image each slot holds on the card (matcap::slot).
    loaded: [Option<u32>; crate::matcap::MAX_CUSTOM],
}
impl MatcapGpu {
    fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        use crate::matcap::{BUILT_IN, Choice, LAYERS, SIZE};
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Operandi matcaps"),
            size: wgpu::Extent3d {
                width: SIZE,
                height: SIZE,
                depth_or_array_layers: LAYERS,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            // Gamma-encoded values sampled as they are: the shading works
            // on gamma-encoded colours (display_shading.rs).
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        });
        let out = Self {
            texture,
            view,
            loaded: [None; crate::matcap::MAX_CUSTOM],
        };
        for i in 0..BUILT_IN.len() {
            out.write(queue, i as u32, Choice::BuiltIn(i as u8));
        }
        // Empty custom slots show the default until filled.
        for slot in 0..crate::matcap::MAX_CUSTOM {
            out.write(queue, (BUILT_IN.len() + slot) as u32, Choice::default());
        }
        out
    }
    fn write(&self, queue: &wgpu::Queue, layer: u32, choice: crate::matcap::Choice) {
        let size = crate::matcap::SIZE;
        let image = crate::matcap::image_or_default(choice);
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.texture,
                mip_level: 0,
                origin: wgpu::Origin3d {
                    x: 0,
                    y: 0,
                    z: layer,
                },
                aspect: wgpu::TextureAspect::All,
            },
            &image.rgba,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(size * 4),
                rows_per_image: Some(size),
            },
            wgpu::Extent3d {
                width: size,
                height: size,
                depth_or_array_layers: 1,
            },
        );
    }
    /// Upload a loaded image when a view uses it and its slot doesn't
    /// hold it yet (a missing one draws Clay Studio's layer instead).
    fn ensure(&mut self, queue: &wgpu::Queue, choice: crate::matcap::Choice) {
        if let crate::matcap::Choice::Custom(id) = choice
            && !choice.missing()
        {
            let slot = crate::matcap::slot(id);
            if self.loaded[slot] != Some(id) {
                self.loaded[slot] = Some(id);
                self.write(queue, choice.layer(), choice);
            }
        }
    }
}

/// The environment picture's blurred copy for the Advanced style's
/// reflections (HDRI stage 3); a black pixel when there is none.
/// The resolved view picture as it was before the see-through surfaces
/// drew (refraction, VM-Q06). One texture serves every view: each view
/// copies into its top-left corner just before its own glass passes, and
/// grows it when it is too small.
struct BehindGpu {
    size: [u32; 2],
    texture: wgpu::Texture,
    view: wgpu::TextureView,
}
impl BehindGpu {
    fn new(device: &wgpu::Device, size: [u32; 2]) -> Self {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Operandi picture behind see-through surfaces"),
            size: wgpu::Extent3d {
                width: size[0].max(1),
                height: size[1].max(1),
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        Self {
            size: [size[0].max(1), size[1].max(1)],
            texture,
            view,
        }
    }
}

struct EnvLightGpu {
    /// The picture's key (`SkyPicture::key`), 0 for none.
    key: u64,
    _texture: wgpu::Texture,
    view: wgpu::TextureView,
    prefiltered: Option<wgpu::TextureView>,
    use_prefiltered: bool,
}
impl EnvLightGpu {
    fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        let texture =
            crate::environment_gpu::upload(device, queue, "No environment light", 1, 1, &[0; 4]);
        let view = texture.create_view(&Default::default());
        Self {
            key: 0,
            _texture: texture,
            prefiltered: None,
            use_prefiltered: false,
            view,
        }
    }
    fn of(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        p: &crate::environment_gpu::SkyPicture,
    ) -> Self {
        use crate::environment_gpu::BLUR_WIDTH;
        let texture = crate::environment_gpu::upload(
            device,
            queue,
            "Environment light",
            BLUR_WIDTH,
            BLUR_WIDTH / 2,
            &p.blurred,
        );
        let view = texture.create_view(&Default::default());
        Self {
            key: p.key,
            _texture: texture,
            prefiltered: None,
            use_prefiltered: false,
            view,
        }
    }
}

/// The scene bind group (group 2): the shadow map, the image layers and
/// the matcaps.
fn scene_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    shadow: &ShadowMap,
    compare: &wgpu::Sampler,
    materials: &crate::material_gpu::MaterialGpu,
    matcaps: &MatcapGpu,
    // The environment light's picture and the picture behind glass.
    // The OCIO table (view_colour.rs).
    (env, behind, reflections, colour_lut): (
        &EnvLightGpu,
        &wgpu::TextureView,
        &screen_reflections::Snapshot,
        &view_colour::Lut,
    ),
) -> wgpu::BindGroup {
    let view = shadow.texture.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::D2Array),
        ..Default::default()
    });
    let mut entries = vec![
        wgpu::BindGroupEntry {
            binding: 0,
            resource: shadow.lights.as_entire_binding(),
        },
        wgpu::BindGroupEntry {
            binding: 1,
            resource: wgpu::BindingResource::TextureView(&view),
        },
        wgpu::BindGroupEntry {
            binding: 2,
            resource: wgpu::BindingResource::Sampler(compare),
        },
    ];
    entries.extend(materials.entries());
    entries.push(wgpu::BindGroupEntry {
        binding: crate::matcap::BINDING,
        resource: wgpu::BindingResource::TextureView(&matcaps.view),
    });
    entries.push(wgpu::BindGroupEntry {
        binding: ENV_BINDING,
        resource: wgpu::BindingResource::TextureView(if env.use_prefiltered {
            env.prefiltered.as_ref().unwrap_or(&env.view)
        } else {
            &env.view
        }),
    });
    entries.push(materials.clear_entry(CLEAR_BINDING));
    entries.push(wgpu::BindGroupEntry {
        binding: BEHIND_BINDING,
        resource: wgpu::BindingResource::TextureView(behind),
    });
    entries.push(reflections.binding());
    entries.push(colour_lut.binding());
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("Operandi scene (shadow map, image layers)"),
        layout,
        entries: &entries,
    })
}

fn compile_fill_pipelines(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    samples: u32,
    shader: &wgpu::ShaderModule,
) -> crate::material_gpu::FillPipelines {
    crate::material_gpu::FillPipelines {
        samples,
        fill_inst: fill_inst_pipeline(device, layout, samples, shader),
        fill: fill_pipeline(device, layout, samples, shader),
        glass: glass_pipelines(device, layout, samples, shader),
    }
}

fn material_fill_set(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    samples: u32,
    module: &str,
) -> Option<crate::material_gpu::FillSet> {
    let source = world_shader(module);
    if let Err(error) = crate::material_gpu::valid(&source) {
        crate::log_ring::log_line!(
            "Image layers can't be drawn in the viewport (shader error); showing average colours. {error}"
        );
        return None;
    }
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("Operandi resident mesh shader (image layers)"),
        source: wgpu::ShaderSource::Wgsl(source.as_str().into()),
    });
    Some(crate::material_gpu::FillSet {
        shader_source: source.into(),
        primary: compile_fill_pipelines(device, layout, samples, &shader),
        shader,
        alternate: Default::default(),
    })
}

impl ViewportGpu {
    fn rebuild_scene_group(&mut self) {
        self.scene_group = scene_group(
            &self.state.device,
            &self.shadow_sample_layout,
            &self.shadow,
            &self.shadow_sampler,
            &self.materials,
            &self.matcaps,
            (
                &self.env_light,
                &self.behind.view,
                &self.reflection_placeholder,
                &self.colour_lut,
            ),
        );
        self.patch_scene_group = scene_group(
            &self.state.device,
            &self.patch_scene_layout,
            &self.shadow,
            &self.shadow_sampler,
            &self.materials,
            &self.matcaps,
            (
                &self.env_light,
                &self.behind.view,
                &self.reflection_placeholder,
                &self.colour_lut,
            ),
        );
    }
    fn material_fill_pipelines(&self) -> Option<&crate::material_gpu::FillPipelines> {
        let set = self.materials.pipeline()?;
        Some(if set.primary.samples == self.raster.samples {
            &set.primary
        } else {
            set.alternate.get_or_init(|| {
                compile_fill_pipelines(
                    &self.state.device,
                    &self.raster.world.layout,
                    self.raster.samples,
                    &set.shader,
                )
            })
        })
    }

    /// Bring the image layers' textures, parameters and fill pipeline up to
    /// this frame's materials (nothing to do while they are unchanged).
    fn sync_materials(&mut self, world: &WorldDraw) {
        let device = &self.state.device;
        let layout = &self.raster.world.layout;
        let samples = self.raster.samples;
        let compile = |module: &str| material_fill_set(device, layout, samples, module);
        // The background compile works on a clone of the device.
        let spawn = |module: String| {
            let (tx, rx) = std::sync::mpsc::channel();
            let (device, layout) = (device.clone(), layout.clone());
            std::thread::spawn(move || {
                let _ = tx.send(material_fill_set(&device, &layout, samples, &module));
            });
            rx
        };
        let synced = self.materials.sync(
            device,
            &self.state.queue,
            world.materials.as_ref(),
            &compile,
            &spawn,
        );
        let arrived = self.materials.poll(device, &self.state.queue);
        if synced || arrived {
            self.rebuild_scene_group();
        }
        // Patches draw the same programs (subd_gpu.rs).
        let module = self
            .materials
            .pipeline()
            .and(world.materials.as_deref())
            .map(|m| m.source.as_str());
        if let Some(p) = self.patch_pipelines.as_mut() {
            p.sync_materials(&self.state.device, module, world_shader);
        }
    }
}

/// Which of a per-stroke wire's pipelines a draw goes through.
#[derive(Clone, Copy)]
enum WireKind {
    Plain,
    Xray,
    Topology,
}
/// The wire pipelines for a giant mesh's wire, one record per stroke drawn
/// as six-corner instances (gpu_scene.rs `ItemGeometry::strokes`): the
/// plain wire, the selection x-ray and Topology Mode's, as `world_edges`,
/// `xray_edges` and `topology_edges` draw six stored corners a stroke.
struct StrokePipelines {
    plain: wgpu::RenderPipeline,
    xray: wgpu::RenderPipeline,
    topology: wgpu::RenderPipeline,
}

/// The resident-mesh pipelines (`world_pipelines`).
struct WorldPipelines {
    fill: wgpu::RenderPipeline,
    overlay: wgpu::RenderPipeline,
    edges: wgpu::RenderPipeline,
    dots: wgpu::RenderPipeline,
    xray_edges: wgpu::RenderPipeline,
    xray_dots: wgpu::RenderPipeline,
    topology_edges: wgpu::RenderPipeline,
    topology_dots: wgpu::RenderPipeline,
    strokes: StrokePipelines,
    pull: Option<crate::graphics::wire_pull::Pipelines>,
    clear: wgpu::RenderPipeline,
    clear_over: wgpu::RenderPipeline,
    glass: [wgpu::RenderPipeline; GLASS_PASSES],
    outline_mask: [wgpu::RenderPipeline; 2],
    slim: SlimPipelines,
    /// Highlighted polygons over Storm's picture, full and slim fills
    /// (gpu/storm_marks.rs).
    storm_marks: [wgpu::RenderPipeline; 2],
    /// Instancer copies drawn by instancing (instance_draw.rs).
    instanced: InstancedPipelines,
    layout: wgpu::PipelineLayout,
}
/// The pipelines that draw an Instancer batch's copies in one call each
/// (instance_draw.rs): its full or slim fill and its six-corner wire. A
/// wire kept per stroke draws with the pull pipelines' `plain_inst`, the
/// shadow pass with `shadow_pass[2]` and `[3]`, image layers with
/// `FillSet::fill_inst`.
struct InstancedPipelines {
    /// Item mode's silhouette mask (selected, rollover), for full and slim
    /// fills.
    outline_mask: [wgpu::RenderPipeline; 2],
    slim_outline_mask: [wgpu::RenderPipeline; 2],
    fill: wgpu::RenderPipeline,
    slim_fill: wgpu::RenderPipeline,
    edges: wgpu::RenderPipeline,
}
/// The resident shader's pipelines for slim fills (fill_slim.rs): from
/// the plain shader only, as a slim corner has no material program. Glass
/// and see-through shadows never draw a slim fill (its corners are all
/// program 0, which is opaque). The shadow pass's is `shadow_pass[1]`.
struct SlimPipelines {
    fill: wgpu::RenderPipeline,
    /// Transparency Overrides: as `clear`, then `clear_over`.
    clear: [wgpu::RenderPipeline; 2],
    outline_mask: [wgpu::RenderPipeline; 2],
}

#[cfg(test)]
mod tests {
    /// A huge selection's hidden strokes aren't drawn through surfaces
    /// (`XRAY_STROKES_MOST`); an ordinary one's are.
    #[test]
    fn a_huge_selection_draws_no_xray_strokes() {
        assert!(super::xray_shows(0) && super::xray_shows(super::XRAY_STROKES_MOST));
        assert!(!super::xray_shows(super::XRAY_STROKES_MOST + 1));
    }

    /// A whole selected item's fill strength (Selection Fill Opacity)
    /// reaches the shader as `place.sel.w`.
    #[test]
    fn whole_selected_items_send_the_fill_strength() {
        let s = super::Selected {
            fill: true,
            fill_strength: 0.4,
            ..super::Selected::NONE
        };
        let w = f32::from_le_bytes(s.bytes()[12..16].try_into().unwrap());
        assert!((w - 0.4).abs() < 1e-6);
    }
    #[test]
    fn a_patch_surface_too_small_for_its_wire_draws_none() {
        // A perspective camera at the origin looking down -Z (forward),
        // scale 1 (a 90° view), 1000 × 1000 pixels: a unit cube's
        // surface 1,000 away is about a pixel across, 100 away about ten.
        let mut camera = [0.; 24];
        camera[4] = 1.;
        camera[9] = 1.;
        camera[14] = -1.;
        camera[16] = 1.;
        camera[17] = 1.;
        camera[18] = 1.;
        camera[20] = 1_000.;
        camera[21] = 1_000.;
        let cube = Some(([-0.5; 3], [0.5; 3]));
        let at = |z: f64| glam::DMat4::from_translation(glam::DVec3::new(0., 0., -z));
        assert!(super::wire_gone(&camera, at(1_000.), cube));
        assert!(!super::wire_gone(&camera, at(100.), cube));
        // Scaled up ten times it shows again; around the eye it always does.
        let big = at(1_000.) * glam::DMat4::from_scale(glam::DVec3::splat(10.));
        assert!(!super::wire_gone(&camera, big, cube));
        assert!(!super::wire_gone(&camera, at(0.), cube));
        // No patches, nothing to decide.
        assert!(!super::wire_gone(&camera, at(1_000.), None));
    }
    use super::Look;

    #[test]
    fn advanced_hidden_widgets_still_resolve_multisampled_color() {
        assert!(super::needs_wire_pass(false, true));
        assert!(!super::needs_wire_pass(false, false));
        assert!(super::needs_wire_pass(true, false));
    }

    /// #445: `OPERANDI_FRAME_LATENCY` picks 1-3 queued frames; anything
    /// else keeps the platform default.
    #[test]
    fn frame_latency_override_takes_one_to_three() {
        assert_eq!(super::latency_from(Some("1")), 1);
        assert_eq!(super::latency_from(Some(" 3 ")), 3);
        for bad in [None, Some(""), Some("0"), Some("4"), Some("two")] {
            assert_eq!(super::latency_from(bad), super::FRAME_LATENCY, "{bad:?}");
        }
        let windows = if cfg!(target_os = "windows") { 1 } else { 2 };
        assert_eq!(super::FRAME_LATENCY, windows);
    }

    /// The packers write the layout they always did, on one core or many
    /// (heavy-mesh-speed): checked against the byte-by-byte packing they
    /// replaced, on lists either side of the parallel threshold.
    #[test]
    fn vertex_packing_is_unchanged_on_every_core() {
        use crate::gpu_scene::{EdgeVertex, Tint, WorldVertex};
        use eframe::egui::Color32;
        let f = |k: usize, i: usize| ((k * 31 + i * 7) % 97) as f32 / 13. - 3.;
        let c = |k: usize| Color32::from_rgba_premultiplied(k as u8, (k >> 3) as u8, 7, 255);
        for n in [5, 40_000] {
            let fill: Vec<WorldVertex> = (0..n)
                .map(|k| WorldVertex {
                    position: [f(k, 0), f(k, 1), f(k, 2)],
                    normal: [f(k, 3), f(k, 4), f(k, 5)],
                    color: c(k),
                    map: c(k + 1),
                    uv: [f(k, 6), f(k, 7)],
                    program: k as u32,
                    tint: Tint {
                        weight: [k as u8, 1, 2, 3],
                        distortion: [4, k as u8, 6, 7],
                    },
                })
                .collect();
            let mut old = Vec::new();
            for v in &fill {
                for x in v.position.iter().chain(&v.normal) {
                    old.extend_from_slice(&x.to_le_bytes());
                }
                old.extend_from_slice(&v.color.to_array());
                old.extend_from_slice(&v.map.to_array());
                for x in v.uv {
                    old.extend_from_slice(&x.to_le_bytes());
                }
                old.extend_from_slice(&v.program.to_le_bytes());
                old.extend_from_slice(&v.tint.weight);
                old.extend_from_slice(&v.tint.distortion);
            }
            assert_eq!(super::fill_bytes(&fill), old);
            let edges: Vec<EdgeVertex> = (0..n)
                .map(|k| EdgeVertex {
                    a: [f(k, 0), f(k, 1), f(k, 2)],
                    b: [f(k, 3), f(k, 4), f(k, 5)],
                    end: (k % 2) as f32,
                    side: f(k, 6),
                    width: f(k, 7),
                    color: c(k),
                    uses: (1 + k % 2) as f32,
                    sides: [[f(k, 8), f(k, 9), 0.5], [f(k, 10), -0.25, f(k, 11)]],
                    always: k % 3 == 0,
                    crowded: false,
                })
                .collect();
            let snorm = |x: f32| [crate::graphics::wire_pull::snorm8(x)];
            let mut old = Vec::new();
            for v in &edges {
                for x in v.a.iter().chain(&v.b) {
                    old.extend_from_slice(&x.to_le_bytes());
                }
                old.extend_from_slice(&[
                    v.end as u8,
                    u8::from(v.side > 0.),
                    v.uses as u8,
                    (v.width * 16.).round() as u8,
                ]);
                old.extend_from_slice(&v.color.to_array());
                let [n1, n2] = v.sides.map(crate::graphics::wire_pull::coarse_side);
                let kept = crate::graphics::wire_pull::kept(v);
                for x in n1
                    .into_iter()
                    .chain([if kept { 1. } else { 0. }])
                    .chain(n2)
                    .chain([if kept { 0. } else { 1. }])
                {
                    old.extend_from_slice(&snorm(x));
                }
            }
            assert_eq!(super::edge_bytes(&edges), old);
        }
    }
    use crate::view_display::ViewDisplay;
    use operandi_core::Mode;

    /// The uniform's two rows before `ambient` and the transparency rows:
    /// `plain` (Wireframe, w = recolour flag) and `inactive` (Inactive
    /// Wireframe).
    fn wire_rows(look: &Look) -> [[f32; 4]; 2] {
        let bytes = look.bytes();
        assert_eq!(bytes.len() as u64, Look::SIZE);
        let f: Vec<f32> = bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| f32::from_le_bytes(*b))
            .collect();
        // Immediately after mode, wire, the two Gooch rows, and hover tint.
        let rows = f.as_chunks::<4>().0;
        [rows[5], rows[6]]
    }
    fn rgb(c: eframe::egui::Color32) -> [f32; 3] {
        let a = c.to_array();
        [a[0], a[1], a[2]].map(|v| f32::from(v) / 255.)
    }

    /// The inactive look carries the flag, the colour to match (the baked
    /// Wireframe) and its Inactive Wireframe replacement; the active look
    /// over a filled style recolours its plain wire to Shaded Wireframe
    /// (black, VS-1).
    #[test]
    fn inactive_look_recolors_the_plain_wire_and_active_takes_shaded_wireframe() {
        let [active, inactive] = Look::pair(&ViewDisplay::default(), Mode::Polygon);
        assert_eq!(
            active.plain_wire,
            Some(crate::theme::viewport::shaded_wireframe())
        );
        assert_eq!(
            inactive.plain_wire,
            Some(crate::theme::viewport::inactive_wireframe())
        );
        let [plain, replacement] = wire_rows(&inactive);
        assert_eq!(plain[3], 1.);
        assert_eq!(plain[..3], rgb(crate::theme::viewport::wireframe()));
        assert_eq!(
            replacement[..3],
            rgb(crate::theme::viewport::inactive_wireframe())
        );
        assert_eq!(wire_rows(&active)[0][3], 1.);
        assert_eq!(wire_rows(&active)[1][..3], [0.; 3]);
    }

    /// VS-T1: the active meshes' plain wire is black in all eight filled
    /// styles; Wireframe (and Vertex Map) keep the light Wireframe colour.
    /// The colour stays themable.
    #[test]
    fn active_wire_is_black_in_every_filled_style() {
        use crate::view_display::Style;
        crate::theme::set_overrides(&Default::default());
        assert_eq!(
            crate::theme::viewport::SHADED_WIREFRAME,
            eframe::egui::Color32::BLACK
        );
        for style in [
            Style::Default,
            Style::Solid,
            Style::Shaded,
            Style::Texture,
            Style::Advanced,
            Style::Gooch,
            Style::Cel,
            Style::Reflection,
        ] {
            let mut d = ViewDisplay::default();
            d.settings.active.style = style;
            let [active, _] = Look::pair(&d, Mode::Polygon);
            assert_eq!(
                active.plain_wire,
                Some(eframe::egui::Color32::BLACK),
                "{style:?}"
            );
        }
        for style in [Style::Wireframe, Style::VertexMap] {
            let mut d = ViewDisplay::default();
            d.settings.active.style = style;
            assert_eq!(Look::pair(&d, Mode::Polygon)[0].plain_wire, None);
        }
        let teal = eframe::egui::Color32::from_rgb(0, 128, 128);
        crate::theme::set_override(crate::theme::ColorId::ShadedWireframe, Some(teal));
        let [active, _] = Look::pair(&ViewDisplay::default(), Mode::Polygon);
        assert_eq!(active.plain_wire, Some(teal));
        crate::theme::set_overrides(&Default::default());
    }

    /// Inactive Same as Active: inactive meshes match the active look,
    /// wire colour included.
    #[test]
    fn inactive_same_as_active_keeps_the_wire_colour() {
        let mut d = ViewDisplay::default();
        d.settings.drawing.inactive_same_as_active = true;
        let [active, inactive] = Look::pair(&d, Mode::Polygon);
        assert_eq!(active, inactive);
        assert_eq!(
            inactive.plain_wire,
            Some(crate::theme::viewport::shaded_wireframe())
        );
    }

    /// HDRI stage 3: the environment light rides at the end of the look
    /// uniform: 9 harmonics rows, 3 rotation rows, then (on, intensity).
    #[test]
    fn environment_light_rows_come_before_the_wire_fade() {
        let mut look = Look::of(ViewDisplay::default().settings.active);
        look.env = super::EnvLook {
            on: true,
            sh: [[0.5, 0.25, 0.125]; 9],
            to_image: [1., 0., 0., 0., 1., 0., 0., 0., 1.],
            intensity: 2.,
        };
        let f: Vec<f32> = look
            .bytes()
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| f32::from_le_bytes(*b))
            .collect();
        assert_eq!(f.len() as u64 * 4, Look::SIZE);
        assert_eq!(f[f.len() - 12..], look.advanced_uniform());
        let f = &f[..f.len() - 12];
        assert_eq!(&f[f.len() - 4..], &[0.; 4], "curvature off");
        let f = &f[..f.len() - 4];
        // Before the curvature row: environment light, wire fade, glass,
        // and plain vertex-map colour.
        let map = crate::graphics::fill_slim::plain_map().to_array();
        assert_eq!(f[f.len() - 4..], map.map(|v| f32::from(v) / 255.));
        let f = &f[..f.len() - 4];
        assert_eq!(&f[f.len() - 4..], &[0.; 4]);
        let f = &f[..f.len() - 4];
        assert_eq!(
            &f[f.len() - 4..],
            &[
                0.,
                super::WIRE_FADE_GONE,
                super::WIRE_FADE_FULL,
                super::WIRE_FADE_SHARP.to_radians().cos()
            ]
        );
        let n = f.len() - 4;
        assert_eq!(&f[n - 4..n], &[1., 2., 0., 0.]);
        assert_eq!(&f[n - 16..n - 12], &[1., 0., 0., 0.]);
        assert_eq!(&f[n - 52..n - 48], &[0.5, 0.25, 0.125, 0.]);
        assert_eq!(super::EnvLook::default().rows(0.).last(), Some(0.));
    }

    /// Viewport transparency: see-through materials show only in the
    /// Advanced style (Jason, 2026-11-14), with Show Material Transparency
    /// on, and not in a Transparency Override group (which draws its own
    /// way). The glass row carries it to the shader.
    #[test]
    fn glass_shows_only_in_advanced() {
        use crate::view_display::{Style, TransparencyMode};
        let base = Look {
            material_transparency: true,
            ..Look::of(ViewDisplay::default().settings.active)
        };
        let with = |style| Look { style, ..base };
        assert!(with(Style::Advanced).glass_on());
        let off = Look {
            material_transparency: false,
            ..with(Style::Advanced)
        };
        assert!(!off.glass_on(), "the setting off");
        for style in [
            Style::Shaded,
            Style::Texture,
            Style::Default,
            Style::Solid,
            Style::Gooch,
            Style::Cel,
            Style::Reflection,
            Style::Wireframe,
        ] {
            assert!(!with(style).glass_on(), "{style:?}");
        }
        let mut ghost = with(Style::Advanced);
        ghost.transparency.mode = TransparencyMode::Ghost;
        assert!(!ghost.glass_on(), "Transparency Override");
        let last = |l: &Look| {
            let b = l.bytes();
            // The glass row, before the plain map, curvature, two Advanced
            // rows and the colour space row.
            const GLASS_ROW_FROM_END: usize = 6 * 16;
            f32::from_le_bytes(b[b.len() - GLASS_ROW_FROM_END..][..4].try_into().unwrap())
        };
        assert_eq!(last(&with(Style::Advanced)), 1.);
        assert_eq!(last(&with(Style::Default)), 0.);
    }

    /// A view's own inactive wire colour wins over the theme's.
    #[test]
    fn a_views_own_inactive_wire_colour_wins_over_the_theme() {
        let mut d = ViewDisplay::default();
        d.settings.inactive.wire_color = Some([10, 200, 30]);
        let [active, inactive] = Look::pair(&d, Mode::Polygon);
        let own = eframe::egui::Color32::from_rgb(10, 200, 30);
        assert_eq!(d.plain_wire_color(false), Some(own));
        assert_eq!(inactive.plain_wire, Some(own));
        assert_eq!(wire_rows(&inactive)[1][..3], rgb(own));
        assert_eq!(
            active.plain_wire,
            Some(crate::theme::viewport::shaded_wireframe())
        );
    }

    /// The active group's own wire colour recolours the active meshes'
    /// plain wire too; inactive meshes keep the theme's Inactive Wireframe.
    #[test]
    fn an_active_group_wire_colour_recolors_the_active_wire() {
        let mut d = ViewDisplay::default();
        d.settings.active.wire_color = Some([200, 40, 40]);
        let own = eframe::egui::Color32::from_rgb(200, 40, 40);
        let [active, inactive] = Look::pair(&d, Mode::Polygon);
        assert_eq!(active.plain_wire, Some(own));
        assert_eq!(wire_rows(&active)[0][3], 1.);
        assert_eq!(wire_rows(&active)[1][..3], rgb(own));
        assert_eq!(
            inactive.plain_wire,
            Some(crate::theme::viewport::inactive_wireframe())
        );
        // Inactive Same as Active: inactive meshes take the active colour.
        d.settings.drawing.inactive_same_as_active = true;
        assert_eq!(Look::pair(&d, Mode::Polygon)[1].plain_wire, Some(own));
    }

    /// The shader swaps only the plain wire, by the flag.
    #[test]
    fn edge_shader_recolors_by_the_flag() {
        let s = super::plain_world_shader();
        assert!(s.contains("look.plain.w > 0.5"));
        assert!(s.contains("out.color = vec4<f32>(look.inactive.rgb, c.a);"));
    }

    /// The resident shader (with the shared display shading) parses and
    /// validates, so a typo can't leave the viewport blank.
    #[test]
    fn world_shader_validates() {
        use egui_wgpu::wgpu::naga;
        let source = super::plain_world_shader();
        let module = naga::front::wgsl::parse_str(&source)
            .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&source)));
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::empty(),
        )
        .validate(&module)
        .unwrap_or_else(|e| panic!("{e:?}"));
    }

    /// Forum report (disappearing wireframe): the wire cuts an edge at the
    /// near clip as `camera::clip_to_near` does (same NEAR_KEEP) and culls
    /// only when both ends are behind, never when one is.
    #[test]
    fn edge_shader_cuts_edges_at_the_near_clip() {
        let s = super::plain_world_shader();
        assert!(s.contains(&format!(
            "const NEAR_KEEP: f32 = {:?};",
            crate::camera::NEAR_KEEP as f32
        )));
        assert!(
            s.contains("if (ca.w < keep && cb.w < keep) { out.position = culled; return out; }")
        );
        assert!(!s.contains("ca.w < cam.params.w || cb.w < cam.params.w"));
    }

    #[test]
    fn patch_ranges_merge_when_they_touch() {
        assert_eq!(
            super::merged(&[6..9, 0..3, 3..6, 12..15, 13..14, 20..20]),
            vec![0..9, 12..15]
        );
    }

    #[test]
    fn shadow_pass_shader_validates() {
        use egui_wgpu::wgpu::naga;
        let module = naga::front::wgsl::parse_str(&super::shadow_pass_shader()).unwrap();
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::empty(),
        )
        .validate(&module)
        .unwrap();
    }

    // ------------------------------------------- VS-6 (VS-T13..T16)
    // The GPU pass draws a mesh's plain wire only when its look's `wire()`
    // holds, in `colored` for the Colored overlay; the selection highlight
    // is its own buffer (gpu_scene `highlight`), drawn whenever Show
    // Selected Outline is on.

    /// The Colored wire colour the shader gets (the uniform's second row).
    fn colored_row(look: &Look) -> [f32; 3] {
        let bytes = look.bytes();
        let f: Vec<f32> = bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| f32::from_le_bytes(*b))
            .collect();
        [f[4], f[5], f[6]]
    }

    /// VS-T13: a fresh view, Item mode: the cube draws its plain wire,
    /// Colored and black, at the view's Wireframe Opacity (70 %; Jason,
    /// 2026-12-04: the slider applies in Item mode too).
    #[test]
    fn vs_t13_fresh_view_item_mode_draws_a_black_plain_wire() {
        let d = ViewDisplay::default();
        assert!(d.settings.drawing.item_mode_wireframe);
        for look in Look::pair(&d, Mode::Item) {
            assert!(look.wire());
            assert_eq!(look.overlay, crate::view_display::Overlay::Colored);
            assert_eq!(look.opacity, 0.7);
            assert_eq!(colored_row(&look), [0.; 3]);
        }
    }

    /// VS-T14: setting off, nothing selected, Item mode: no plain wire on
    /// any mesh, though the overlay is still Colored, a Wireframe Color
    /// override included.
    #[test]
    fn vs_t14_setting_off_hides_every_plain_wire_in_item_mode() {
        let mut d = ViewDisplay::default();
        d.settings.drawing.item_mode_wireframe = false;
        d.settings.active.wire_color = Some([200, 40, 40]);
        d.settings.inactive.wire_color = Some([10, 200, 30]);
        assert_eq!(
            d.settings.active.overlay,
            crate::view_display::Overlay::Colored
        );
        for look in Look::pair(&d, Mode::Item) {
            assert!(!look.wire());
        }
    }

    /// VS-T15: the same view in Polygon (and Vertex, Edge) mode: the black
    /// plain wire is back; the setting doesn't touch component modes.
    #[test]
    fn vs_t15_component_modes_keep_the_black_wire_with_the_setting_off() {
        for on in [false, true] {
            let mut d = ViewDisplay::default();
            d.settings.drawing.item_mode_wireframe = on;
            for mode in [Mode::Vertex, Mode::Edge, Mode::Polygon] {
                let [active, inactive] = Look::pair(&d, mode);
                for look in [active, inactive] {
                    assert!(look.wire(), "{mode:?} {on}");
                    assert_eq!(colored_row(&look), [0.; 3]);
                }
            }
        }
        // A group's Wireframe Color still colours the Colored wire.
        let mut d = ViewDisplay::default();
        d.settings.active.wire_color = Some([255, 0, 0]);
        assert_eq!(colored_row(&Look::pair(&d, Mode::Polygon)[0]), [1., 0., 0.]);
    }

    /// VS-T16: setting off, the cube selected, Item mode: no plain wire,
    /// but the selection highlight (every edge of the selected item, in
    /// the selection colour, on top) still draws.
    #[test]
    fn vs_t16_selected_item_keeps_only_its_selection_highlight() {
        use glam::{DMat4, DVec3};
        use std::collections::BTreeSet;
        let mut d = ViewDisplay::default();
        d.settings.drawing.item_mode_wireframe = false;
        assert!(d.settings.drawing.selected_outline);
        let [active, _] = Look::pair(&d, Mode::Item);
        assert!(!active.wire());
        let mut scene = operandi_core::Scene::default();
        scene.new_mesh().unwrap();
        scene.items[0].mesh = operandi_core::Mesh::box_mesh(DVec3::ZERO, DVec3::ONE, 1)
            .unwrap()
            .into();
        let mut resident = crate::gpu_scene::Resident::default();
        let whole = Some((true, BTreeSet::new(), BTreeSet::new()));
        let (g, _, _) = resident.item(
            &scene.items[0],
            DMat4::IDENTITY,
            whole,
            None,
            &operandi_core::shading::SmoothingSettings::default(),
        );
        // A box's 12 edges, each shared by two sides and drawn once.
        assert_eq!(g.highlight.len(), 12 * 6);
        assert!(g.highlight.iter().all(|e| e.uses == 2.));
        assert!(
            g.highlight
                .iter()
                .all(|e| e.color == crate::theme::viewport::selection())
        );
    }
}
