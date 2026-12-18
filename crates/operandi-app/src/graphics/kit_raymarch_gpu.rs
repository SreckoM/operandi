//! Kit items drawn as ray marched surfaces (kits/kit_drawings.rs in the
//! core; docs/guide/src/kits/drawing.md). A kit gives an item WGSL that
//! answers the distance to its surface; every pixel of the item's bounds
//! box sphere traces it and writes colour and depth, so meshes, the grid
//! and other items cover it correctly both ways.
//!
//! The method follows Leonard Billeke's qkSDF kit for Modo (MIT, his own
//! code): the box's far faces are drawn (so the camera may be inside), the
//! ray starts where it enters the box, normals come from four extra
//! distance samples.
//!
//! The kit's contract, in the item's own space:
//!
//! ```wgsl
//! fn kit_map(p: vec3<f32>) -> vec4<f32>  // (distance, linear r, g, b)
//! fn kit_dist(p: vec3<f32>) -> f32       // the distance alone
//! ```
//!
//! reading `kit_params: array<vec4<f32>>`. Names starting with `op_` are
//! Operandi's. A shader is checked with naga before the graphics card
//! sees it; one that fails draws nothing and its message goes to
//! `operandi.kit_draw_status` (`kit_drawings::set_problem`).
use crate::graphics::item_kinds_gpu::{Frame, KindDraw, KindRenderer, Targets};
use egui_wgpu::wgpu::{self, util::DeviceExt};
use operandi_core::kits::kit_drawings::{self, KitDrawing};
use std::collections::HashMap;
use std::sync::Arc;

/// The item kind name for [`KindDraw::kind`].
pub const KIND: &str = "kit.raymarch";

/// Most sphere-tracing steps per pixel. A miss after this many leaves the
/// pixel to what is behind; 256 reaches every surface of the qkSDF test
/// scenes at full view size with room to spare.
const MAX_STEPS: f32 = 256.0;

/// A hit is a distance under this fraction of a pixel's width at that
/// depth: half a pixel keeps silhouettes as sharp as a mesh's edge.
const HIT_PIXELS: f32 = 0.5;

/// Frames a pipeline or params buffer survives without being drawn.
const KEEP_FRAMES: u64 = 120;

/// How long after its last change an item still marches at half
/// resolution (with Kit Surfaces at Half Resolution While Moving): the
/// qkSDF kit for Modo sharpens after the same pause.
const SETTLE: std::time::Duration = std::time::Duration::from_millis(120);

/// The half resolution pass's depth target: depth as a colour, so the
/// full resolution pass can read it back.
const HALF_DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::R32Float;

/// What a kit item with a drawing draws.
pub struct Payload {
    pub drawing: KitDrawing,
    /// March at half resolution this frame.
    pub half: bool,
}

/// When each drawn item's drawing last changed (by revision), app wide:
/// a change makes it march at half resolution for [`SETTLE`].
static CHANGED: std::sync::Mutex<Option<HashMap<u64, (u64, std::time::Instant)>>> =
    std::sync::Mutex::new(None);

/// Whether `item` (at `revision`) changed within [`SETTLE`]; remembers
/// the revision.
fn changing(item: u64, revision: u64, now: std::time::Instant) -> bool {
    let mut guard = CHANGED.lock().unwrap_or_else(|p| p.into_inner());
    let map = guard.get_or_insert_with(HashMap::new);
    let entry = map.entry(item).or_insert((revision, now - SETTLE));
    if entry.0 != revision {
        *entry = (revision, now);
    }
    now.duration_since(entry.1) < SETTLE
}

/// Every shown kit item with a drawing in `scene`. half: Kit Surfaces at
/// Half Resolution While Moving is on; navigating: the view moves. While
/// an item marches at half resolution because it changed, the view is
/// asked to draw again once it has rested.
pub(crate) fn kit_draws(
    scene: &operandi_core::Scene,
    half: bool,
    navigating: bool,
    ctx: &eframe::egui::Context,
) -> Vec<KindDraw> {
    let mut out = Vec::new();
    if scene.kit_drawings.is_empty() {
        return out;
    }
    let now = std::time::Instant::now();
    for (id, drawing) in scene.kit_drawings.iter() {
        let Some(item) = scene.item(id) else {
            continue;
        };
        if item.kit.is_none() || !scene.drawn_in_viewport(id, true) {
            continue;
        }
        let Ok(world) = scene.world_matrix(id) else {
            continue;
        };
        let settling = changing(id, drawing.revision, now);
        if half && settling {
            ctx.request_repaint_after(SETTLE);
        }
        out.push(KindDraw {
            kind: KIND,
            item: id,
            world,
            selected: scene.selection.has_item(id),
            payload: Arc::new(Payload {
                drawing: drawing.clone(),
                half: half && (navigating || settling),
            }),
        });
    }
    out
}

/// Whether kit item `item`'s box glyph is left out: it has a drawing that
/// asks so, and isn't selected (a selected item shows its box, as a
/// selected VDB Volume does).
pub(crate) fn hides_box(scene: &operandi_core::Scene, item: u64) -> bool {
    !scene.selection.has_item(item) && scene.kit_drawings.get(item).is_some_and(|d| d.hide_box)
}

const PRELUDE: &str = r#"
struct OpCamera { eye: vec4<f32>, right: vec4<f32>, up: vec4<f32>, forward: vec4<f32>, params: vec4<f32>, view: vec4<f32> };
struct OpItem {
  item_to_world: mat4x4<f32>,
  world_to_item: mat4x4<f32>,
  lo: vec4<f32>,
  hi: vec4<f32>,
  // (target width, height in pixels, most steps, hit in pixels)
  target_size: vec4<f32>,
  // (ambient, diffuse, selected, 0)
  look: vec4<f32>,
  // The view light toward the scene, in world space.
  head: vec4<f32>,
};
@group(0) @binding(0) var<uniform> op_cam: OpCamera;
@group(0) @binding(1) var<uniform> op_item: OpItem;
@group(0) @binding(2) var<storage, read> kit_params: array<vec4<f32>>;
"#;

const MARCHER: &str = r#"
fn op_project(p: vec3<f32>) -> vec4<f32> {
  let d = p - op_cam.eye.xyz;
  let z = dot(d, op_cam.forward.xyz);
  let x = dot(d, op_cam.right.xyz) * op_cam.params.x;
  let y = dot(d, op_cam.up.xyz) * op_cam.params.y;
  if (op_cam.params.z > 0.5) { return vec4<f32>(x, y, z - op_cam.params.w, z); }
  return vec4<f32>(x, y, clamp((z + op_cam.eye.w) / op_cam.params.w, 0.0, 1.0), 1.0);
}

struct OpOut { @builtin(position) position: vec4<f32>, @location(0) box_pos: vec3<f32> };

// The bounds box's 36 corners (12 triangles), from the vertex index.
@vertex fn op_vs(@builtin(vertex_index) i: u32) -> OpOut {
  var corners = array<u32, 36>(
    0u, 2u, 1u, 1u, 2u, 3u,   4u, 5u, 6u, 5u, 7u, 6u,
    0u, 1u, 4u, 1u, 5u, 4u,   2u, 6u, 3u, 3u, 6u, 7u,
    0u, 4u, 2u, 2u, 4u, 6u,   1u, 3u, 5u, 3u, 7u, 5u);
  let c = corners[i];
  let unit = vec3<f32>(f32(c & 1u), f32((c >> 1u) & 1u), f32((c >> 2u) & 1u));
  let local = mix(op_item.lo.xyz, op_item.hi.xyz, unit);
  let p = op_item.item_to_world * vec4<f32>(local, 1.0);
  var out: OpOut;
  out.position = op_project(p.xyz);
  out.box_pos = local;
  return out;
}

fn op_normal(p: vec3<f32>, h: f32) -> vec3<f32> {
  let k = vec2<f32>(1.0, -1.0);
  return k.xyy * kit_dist(p + k.xyy * h) + k.yyx * kit_dist(p + k.yyx * h)
       + k.yxy * kit_dist(p + k.yxy * h) + k.xxx * kit_dist(p + k.xxx * h);
}

fn op_srgb(c: vec3<f32>) -> vec3<f32> {
  let x = clamp(c, vec3<f32>(0.0), vec3<f32>(1.0));
  return select(1.055 * pow(x, vec3<f32>(1.0 / 2.4)) - 0.055, x * 12.92, x <= vec3<f32>(0.0031308));
}

struct OpFrag { @location(0) color: vec4<f32>, @builtin(frag_depth) depth: f32 };

@fragment fn op_fs(in: OpOut) -> OpFrag { return op_march(in); }

// The half resolution pass also keeps the depth as a colour (see
// HALF_COMPOSITE).
struct OpHalf { @location(0) color: vec4<f32>, @location(1) depth: vec4<f32>, @builtin(frag_depth) frag: f32 };
@fragment fn op_fs_half(in: OpOut) -> OpHalf {
  let f = op_march(in);
  var out: OpHalf;
  out.color = f.color;
  out.depth = vec4<f32>(f.depth, 0.0, 0.0, 1.0);
  out.frag = f.depth;
  return out;
}

fn op_march(in: OpOut) -> OpFrag {
  let frag = in.position;
  let ts = op_item.target_size;
  let ndc = vec2<f32>(frag.x / ts.x * 2.0 - 1.0, 1.0 - frag.y / ts.y * 2.0);
  var origin = op_cam.eye.xyz;
  var dir = op_cam.forward.xyz;
  let side = op_cam.right.xyz * (ndc.x / op_cam.params.x) + op_cam.up.xyz * (ndc.y / op_cam.params.y);
  let perspective = op_cam.params.z > 0.5;
  if (perspective) {
    dir = normalize(op_cam.forward.xyz + side);
  } else {
    origin = op_cam.eye.xyz + side - op_cam.forward.xyz * op_cam.eye.w;
  }
  // The ray in item space: s counts item units along the unit item ray.
  let ro = (op_item.world_to_item * vec4<f32>(origin, 1.0)).xyz;
  let rdi = (op_item.world_to_item * vec4<f32>(dir, 0.0)).xyz;
  let per_unit = max(length(rdi), 1e-12);
  let rd = rdi / per_unit;
  let inv = 1.0 / rd;
  let t0 = (op_item.lo.xyz - ro) * inv;
  let t1 = (op_item.hi.xyz - ro) * inv;
  let tn = min(t0, t1);
  let tf = max(t0, t1);
  let s_enter = max(max(tn.x, tn.y), tn.z);
  let s_exit = min(min(tf.x, tf.y), tf.z);
  // Both faces reach here (a mirrored box can't be culled by winding):
  // only the far one marches, so each pixel marches once.
  let s_face = dot(in.box_pos - ro, rd);
  if (s_face < (s_enter + s_exit) * 0.5) { discard; }
  var s = max(s_enter, 0.0);
  if (s_exit <= s) { discard; }
  // A pixel's width in item units per world unit of depth (perspective)
  // or in all (orthographic).
  let pixel = 2.0 / (ts.y * op_cam.params.y) * per_unit;
  var hit = false;
  for (var i = 0; i < i32(ts.z); i = i + 1) {
    let p = ro + rd * s;
    let d = kit_dist(p);
    var eps = pixel * ts.w;
    if (perspective) { eps = eps * max(s / per_unit, 1e-4); }
    if (d < eps) { hit = true; break; }
    s = s + d;
    if (s > s_exit) { break; }
  }
  if (!hit) { discard; }
  let p = ro + rd * s;
  let m = kit_map(p);
  var h = pixel * 0.5;
  if (perspective) { h = h * max(s / per_unit, 1e-4); }
  let n_item = op_normal(p, max(h, 1e-6));
  let w2i = mat3x3<f32>(op_item.world_to_item[0].xyz, op_item.world_to_item[1].xyz, op_item.world_to_item[2].xyz);
  var n = normalize(transpose(w2i) * n_item);
  if (dot(n, dir) > 0.0) { n = -n; }
  let l = max(dot(n, -op_item.head.xyz), 0.0);
  var c = op_srgb(m.yzw);
  var rgb = c * (op_item.look.x + op_item.look.y * l);
  let world = (op_item.item_to_world * vec4<f32>(p, 1.0)).xyz;
  let clip = op_project(world);
  var out: OpFrag;
  out.color = vec4<f32>(clamp(rgb, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
  out.depth = clamp(clip.z / clip.w, 0.0, 1.0);
  return out;
}
"#;

/// Draws the half resolution picture into the view, two pixels per
/// pixel each way, with its depth; pixels nothing hit keep what is there.
const HALF_COMPOSITE: &str = r#"
@group(0) @binding(0) var op_half_color: texture_2d<f32>;
@group(0) @binding(1) var op_half_depth: texture_2d<f32>;
@vertex fn op_vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
  let uv = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
  return vec4<f32>(uv * 2.0 - 1.0, 0.0, 1.0);
}
struct OpFrag { @location(0) color: vec4<f32>, @builtin(frag_depth) depth: f32 };
@fragment fn op_fs(@builtin(position) p: vec4<f32>) -> OpFrag {
  let last = vec2<i32>(textureDimensions(op_half_depth)) - vec2<i32>(1);
  let q = min(vec2<i32>(p.xy * 0.5), last);
  let d = textureLoad(op_half_depth, q, 0).x;
  if (d >= 1.0) { discard; }
  var out: OpFrag;
  out.color = textureLoad(op_half_color, q, 0);
  out.depth = d;
  return out;
}
"#;

/// The whole module for a kit's shader text.
fn module_source(kit: &str) -> String {
    format!("{PRELUDE}\n{kit}\n{MARCHER}")
}

/// naga's verdict on a module: None when it is valid WGSL.
fn problem(source: &str) -> Option<String> {
    crate::graphics::material_gpu::valid(source).err()
}

struct Pipeline {
    /// None: the shader failed (its message is in `kit_drawings`).
    full: Option<wgpu::RenderPipeline>,
    /// Into the half resolution targets, made the first time it is needed.
    half: Option<wgpu::RenderPipeline>,
    /// The checked module, kept for `half`.
    module: Option<wgpu::ShaderModule>,
    used: u64,
}

struct Params {
    revision: u64,
    buffer: wgpu::Buffer,
    used: u64,
}

/// A view's half resolution targets and what reads them back.
struct HalfTarget {
    size: [u32; 2],
    color: wgpu::TextureView,
    depth_color: wgpu::TextureView,
    depth: wgpu::TextureView,
    composite: wgpu::BindGroup,
}

/// What a view draws in its main pass this frame.
#[derive(Default)]
struct Prepared {
    full: Vec<(u64, wgpu::BindGroup)>,
    /// Some items marched at half resolution: draw the composite.
    composite: bool,
}

pub struct Renderer {
    layout: wgpu::BindGroupLayout,
    pipeline_layout: wgpu::PipelineLayout,
    composite_layout: wgpu::BindGroupLayout,
    composite: wgpu::RenderPipeline,
    targets: Targets,
    pipelines: HashMap<u64, Pipeline>,
    params: HashMap<u64, Params>,
    prepared: HashMap<u32, Prepared>,
    halves: HashMap<u32, HalfTarget>,
    frame: u64,
}

fn depth_state(format: wgpu::TextureFormat) -> wgpu::DepthStencilState {
    wgpu::DepthStencilState {
        format,
        depth_write_enabled: true,
        depth_compare: wgpu::CompareFunction::LessEqual,
        stencil: Default::default(),
        bias: Default::default(),
    }
}

fn color_target(format: wgpu::TextureFormat) -> Option<wgpu::ColorTargetState> {
    Some(wgpu::ColorTargetState {
        format,
        blend: None,
        write_mask: wgpu::ColorWrites::ALL,
    })
}

/// A render pipeline of `module`'s `op_vs` and `fs` into `colors`.
fn render_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    module: &wgpu::ShaderModule,
    fs: &str,
    colors: &[Option<wgpu::ColorTargetState>],
    depth: wgpu::TextureFormat,
    samples: u32,
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("Operandi kit ray march"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some("op_vs"),
            buffers: &[],
            compilation_options: Default::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some(fs),
            targets: colors,
            compilation_options: Default::default(),
        }),
        // Every face: the marcher keeps the far ones (see `op_march`).
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: Some(depth_state(depth)),
        multisample: wgpu::MultisampleState {
            count: samples,
            ..Default::default()
        },
        multiview: None,
        cache: None,
    })
}

fn layouts(device: &wgpu::Device) -> (wgpu::BindGroupLayout, wgpu::BindGroupLayout) {
    let both = wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT;
    let buffer = |binding, ty| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: both,
        ty: wgpu::BindingType::Buffer {
            ty,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    };
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Operandi kit ray march"),
        entries: &[
            buffer(0, wgpu::BufferBindingType::Uniform),
            buffer(1, wgpu::BufferBindingType::Uniform),
            buffer(2, wgpu::BufferBindingType::Storage { read_only: true }),
        ],
    });
    let texture = |binding| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: false },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    };
    let composite = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Operandi kit ray march half"),
        entries: &[texture(0), texture(1)],
    });
    (layout, composite)
}

impl HalfTarget {
    fn new(device: &wgpu::Device, layout: &wgpu::BindGroupLayout, size: [u32; 2]) -> Self {
        let texture = |format, usage| {
            device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some("Operandi kit ray march half"),
                    size: wgpu::Extent3d {
                        width: size[0],
                        height: size[1],
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage,
                    view_formats: &[],
                })
                .create_view(&Default::default())
        };
        let read = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING;
        let color = texture(wgpu::TextureFormat::Rgba8Unorm, read);
        let depth_color = texture(HALF_DEPTH, read);
        let depth = texture(
            wgpu::TextureFormat::Depth32Float,
            wgpu::TextureUsages::RENDER_ATTACHMENT,
        );
        let composite = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Operandi kit ray march half"),
            layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&color),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&depth_color),
                },
            ],
        });
        Self {
            size,
            color,
            depth_color,
            depth,
            composite,
        }
    }
}

impl Renderer {
    pub fn new(device: &wgpu::Device, targets: Targets) -> Self {
        let (layout, composite_layout) = layouts(device);
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Operandi kit ray march"),
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });
        let composite_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("Operandi kit ray march half"),
                bind_group_layouts: &[&composite_layout],
                push_constant_ranges: &[],
            });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Operandi kit ray march half"),
            source: wgpu::ShaderSource::Wgsl(HALF_COMPOSITE.into()),
        });
        let composite = render_pipeline(
            device,
            &composite_pipeline_layout,
            &module,
            "op_fs",
            &[color_target(targets.color)],
            targets.depth,
            targets.samples,
        );
        Self {
            layout,
            pipeline_layout,
            composite_layout,
            composite,
            targets,
            pipelines: HashMap::new(),
            params: HashMap::new(),
            prepared: HashMap::new(),
            halves: HashMap::new(),
            frame: 0,
        }
    }

    pub fn forget_view(&mut self, view: u32) {
        self.prepared.remove(&view);
        self.halves.remove(&view);
    }

    /// The compiled pipeline for a shader text, built (or refused) once;
    /// with `half`, also its half resolution one.
    fn pipeline(&mut self, device: &wgpu::Device, shader: &str, half: bool) -> u64 {
        let key = kit_drawings::shader_key(shader);
        let frame = self.frame;
        if !self.pipelines.contains_key(&key) {
            let source = module_source(shader);
            let (full, module) = match problem(&source) {
                Some(message) => {
                    kit_drawings::set_problem(shader, Some(message));
                    (None, None)
                }
                None => {
                    kit_drawings::set_problem(shader, None);
                    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                        label: Some("Operandi kit ray march"),
                        source: wgpu::ShaderSource::Wgsl(source.into()),
                    });
                    let t = self.targets;
                    let full = render_pipeline(
                        device,
                        &self.pipeline_layout,
                        &module,
                        "op_fs",
                        &[color_target(t.color)],
                        t.depth,
                        t.samples,
                    );
                    (Some(full), Some(module))
                }
            };
            self.pipelines.insert(
                key,
                Pipeline {
                    full,
                    half: None,
                    module,
                    used: frame,
                },
            );
        }
        let layout = &self.pipeline_layout;
        let p = self.pipelines.get_mut(&key).expect("just made");
        p.used = frame;
        if half
            && p.half.is_none()
            && let Some(module) = &p.module
        {
            p.half = Some(render_pipeline(
                device,
                layout,
                module,
                "op_fs_half",
                &[
                    color_target(wgpu::TextureFormat::Rgba8Unorm),
                    color_target(HALF_DEPTH),
                ],
                wgpu::TextureFormat::Depth32Float,
                1,
            ));
        }
        key
    }

    /// The params buffer of `item`, uploaded again when they changed.
    fn params_buffer(&mut self, device: &wgpu::Device, item: u64, d: &KitDrawing) -> &wgpu::Buffer {
        let frame = self.frame;
        let stale = self
            .params
            .get(&item)
            .is_none_or(|p| p.revision != d.revision);
        if stale {
            // A storage buffer may not be empty: one zero vec4 stands in.
            let values: &[f32] = if d.params.is_empty() {
                &[0.0; 4]
            } else {
                &d.params
            };
            let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Operandi kit ray march params"),
                contents: &values
                    .iter()
                    .flat_map(|f| f.to_le_bytes())
                    .collect::<Vec<u8>>(),
                usage: wgpu::BufferUsages::STORAGE,
            });
            self.params.insert(
                item,
                Params {
                    revision: d.revision,
                    buffer,
                    used: frame,
                },
            );
        }
        let p = self.params.get_mut(&item).expect("just made");
        p.used = frame;
        &p.buffer
    }

    /// The bind group of one item drawn into a target of `size`.
    fn group(
        &mut self,
        frame: &Frame<'_>,
        camera: &wgpu::Buffer,
        draw: &KindDraw,
        d: &KitDrawing,
        size: [u32; 2],
    ) -> wgpu::BindGroup {
        let uniform = frame
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Operandi kit ray march item"),
                contents: &item_uniform(frame.camera, size, draw, d),
                usage: wgpu::BufferUsages::UNIFORM,
            });
        let params = self.params_buffer(frame.device, draw.item, d).clone();
        frame.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Operandi kit ray march"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: camera.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: params.as_entire_binding(),
                },
            ],
        })
    }

    /// Marches `items` into the view's half resolution targets.
    fn march_half(
        &mut self,
        frame: &Frame<'_>,
        items: &[(u64, wgpu::BindGroup)],
        encoder: &mut wgpu::CommandEncoder,
    ) {
        let size = half_size(frame.size);
        if self.halves.get(&frame.view).is_none_or(|h| h.size != size) {
            let target = HalfTarget::new(frame.device, &self.composite_layout, size);
            self.halves.insert(frame.view, target);
        }
        let target = &self.halves[&frame.view];
        let attach = |view| {
            Some(wgpu::RenderPassColorAttachment {
                view,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color {
                        r: 1.0,
                        g: 1.0,
                        b: 1.0,
                        a: 1.0,
                    }),
                    store: wgpu::StoreOp::Store,
                },
                depth_slice: None,
            })
        };
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Operandi kit ray march half"),
            color_attachments: &[attach(&target.color), attach(&target.depth_color)],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &target.depth,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.0),
                    store: wgpu::StoreOp::Discard,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        for (key, group) in items {
            let Some(pipeline) = self.pipelines.get(key).and_then(|p| p.half.as_ref()) else {
                continue;
            };
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, group, &[]);
            pass.draw(0..36, 0..1);
        }
    }
}

/// The half resolution target's size for a view of `size`.
fn half_size(size: [u32; 2]) -> [u32; 2] {
    [size[0].div_ceil(2).max(1), size[1].div_ceil(2).max(1)]
}

/// The item uniform: placement, bounds, target and look.
fn item_uniform(camera: &[f32; 24], size: [u32; 2], draw: &KindDraw, d: &KitDrawing) -> Vec<u8> {
    let world = draw.world;
    let inverse = if world.determinant().abs() > 1e-300 {
        world.inverse()
    } else {
        glam::DMat4::IDENTITY
    };
    let c = camera;
    let forward = glam::Vec3::new(c[12], c[13], c[14]);
    let right = glam::Vec3::new(c[4], c[5], c[6]);
    let up = glam::Vec3::new(c[8], c[9], c[10]);
    let view = crate::materials::display_shading::ViewBasis {
        right,
        up,
        toward: -forward,
    };
    let head = -view.headlight();
    let (ambient, diffuse) = crate::materials::display_shading::SHADED;
    let rows: Vec<f32> = [
        world.as_mat4().to_cols_array().to_vec(),
        inverse.as_mat4().to_cols_array().to_vec(),
        vec![
            d.bounds[0].x as f32,
            d.bounds[0].y as f32,
            d.bounds[0].z as f32,
            0.0,
        ],
        vec![
            d.bounds[1].x as f32,
            d.bounds[1].y as f32,
            d.bounds[1].z as f32,
            0.0,
        ],
        vec![size[0] as f32, size[1] as f32, MAX_STEPS, HIT_PIXELS],
        vec![ambient, diffuse, if draw.selected { 1.0 } else { 0.0 }, 0.0],
        vec![head.x, head.y, head.z, 0.0],
    ]
    .concat();
    rows.iter().flat_map(|f| f.to_le_bytes()).collect()
}

impl KindRenderer for Renderer {
    fn kind(&self) -> &'static str {
        KIND
    }

    fn prepare(&mut self, frame: &Frame<'_>, encoder: &mut wgpu::CommandEncoder) {
        self.frame += 1;
        let camera = frame
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Operandi kit ray march camera"),
                contents: &frame
                    .camera
                    .iter()
                    .flat_map(|f| f.to_le_bytes())
                    .collect::<Vec<u8>>(),
                usage: wgpu::BufferUsages::UNIFORM,
            });
        let mut prepared = Prepared::default();
        let mut halves = Vec::new();
        for draw in frame.items {
            let Some(p) = draw.payload.downcast_ref::<Payload>() else {
                continue;
            };
            let key = self.pipeline(frame.device, &p.drawing.shader, p.half);
            if self.pipelines[&key].full.is_none() {
                continue;
            }
            let size = if p.half {
                half_size(frame.size)
            } else {
                frame.size
            };
            let group = self.group(frame, &camera, draw, &p.drawing, size);
            if p.half {
                halves.push((key, group));
            } else {
                prepared.full.push((key, group));
            }
        }
        if !halves.is_empty() {
            self.march_half(frame, &halves, encoder);
            prepared.composite = true;
        }
        self.prepared.insert(frame.view, prepared);
        let now = self.frame;
        self.pipelines
            .retain(|_, p| now.saturating_sub(p.used) < KEEP_FRAMES);
        self.params
            .retain(|_, p| now.saturating_sub(p.used) < KEEP_FRAMES);
    }

    fn draw_opaque(&self, pass: &mut wgpu::RenderPass<'_>, view: u32) {
        let Some(prepared) = self.prepared.get(&view) else {
            return;
        };
        for (key, group) in &prepared.full {
            let Some(pipeline) = self.pipelines.get(key).and_then(|p| p.full.as_ref()) else {
                continue;
            };
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, group, &[]);
            pass.draw(0..36, 0..1);
        }
        if let (true, Some(half)) = (prepared.composite, self.halves.get(&view)) {
            pass.set_pipeline(&self.composite);
            pass.set_bind_group(0, &half.composite, &[]);
            pass.draw(0..3, 0..1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SPHERE: &str = "fn kit_map(p: vec3<f32>) -> vec4<f32> { return vec4<f32>(length(p) - kit_params[0].x, 0.8, 0.2, 0.1); }\nfn kit_dist(p: vec3<f32>) -> f32 { return kit_map(p).x; }";

    #[test]
    fn a_kit_shader_makes_a_valid_module() {
        assert_eq!(problem(&module_source(SPHERE)), None);
    }

    #[test]
    fn the_half_resolution_composite_is_valid_and_rounds_up() {
        assert_eq!(problem(HALF_COMPOSITE), None);
        assert_eq!(half_size([801, 600]), [401, 300]);
        assert_eq!(half_size([1, 0]), [1, 1]);
    }

    #[test]
    fn a_broken_kit_shader_is_refused_with_a_message() {
        let p = problem(&module_source(
            "fn kit_map(p: vec3<f32>) -> vec4<f32> { return 1; }",
        ));
        assert!(p.is_some_and(|m| !m.is_empty()));
        // Missing kit_dist.
        assert!(
            problem(&module_source(
                "fn kit_map(p: vec3<f32>) -> vec4<f32> { return vec4<f32>(0.0); }"
            ))
            .is_some()
        );
    }
}
