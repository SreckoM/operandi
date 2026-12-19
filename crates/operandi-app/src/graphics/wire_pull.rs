//! A big mesh's wire drawn from a table of its points.
//!
//! A wire kept one record per stroke (gpu_scene.rs `ItemGeometry::strokes`)
//! used to hold both ends of every stroke, 40 bytes a stroke, and was drawn
//! as six-corner instances, which cost about 20 ms a frame on an Apple GPU
//! with thousands of meshes in view (2026-12-03). Here the mesh's distinct
//! stroke ends go up once as a table of points (12 bytes each; a point is
//! an end of about six strokes), and a stroke is a 12-byte record naming
//! its two ends in that table. Nothing is stepped per instance: the draw is
//! six plain vertices a stroke, and the vertex stage finds its stroke from
//! the vertex number and reads the record and the two points itself
//! (`vs_pull*` in gpu.rs' world shader).
//!
//! The picture is the instanced wire's. A record was 20 bytes until
//! 2026-12-04, with its colour and both side normals in it; it is now 12
//! (GPU memory review O3, 0.64 GB less on a 47-million-triangle scene):
//! - colour and width are a style, one of a small table at the head of
//!   the point table (at most `STYLES_MOST`; a mesh's wire is mostly one
//!   colour);
//! - whether Fade Wireframe on Small Polygons keeps the stroke (never
//!   fades, an open border, or sharper than the fade's angle) is worked
//!   out here once, from the normals the six-corner wire sends, since
//!   none of it depends on the view (gpu.rs `kept`);
//! - the side normals stay only for Topology Mode's facing test, coarse
//!   (`NORMAL_STEPS` octahedral steps each way, a few degrees).
//!
//! Needs storage buffers in the vertex stage and the whole point table in
//! one binding (`supported`, `PullWire::upload`); a device or a mesh that
//! can't have that keeps the instanced wire.
use crate::gpu_scene::EdgeVertex;
use egui_wgpu::wgpu::{self, util::DeviceExt};
use std::ops::Range;

/// The point table's and the stroke records' bindings in the wire
/// pipelines' group 2. The world shader declares them beside the scene's
/// group 2 bindings (which these pipelines don't use), so the numbers
/// follow the scene's last.
pub const POINTS_BINDING: u32 = crate::gpu::BEHIND_BINDING + 1;
pub const STROKES_BINDING: u32 = POINTS_BINDING + 1;

/// Bytes a stroke's record takes: its two ends' numbers in the point
/// table, then one word: its style (bits 0-5, a place in the styles
/// table), `KEPT` and `TWICE`, and each side's normal (`side_bits`, 12
/// bits each from `SIDE_SHIFT`).
pub const RECORD_BYTES: usize = 12;
/// Bytes a point takes in the table: three floats.
const POINT_BYTES: usize = 12;
/// The most styles (colour and width) one wire may have: a style is six
/// bits of the record. A wire with more keeps the instanced form.
pub const STYLES_MOST: usize = 64;
/// Words the table of points starts with: the style count, then two words
/// a style, its colour (RGBA8) and its width (gpu.rs `STROKE_WIDTH_STEPS`).
const STYLE_WORDS: usize = 2;
/// The record's flags: Fade Wireframe on Small Polygons keeps the stroke
/// however short (`kept`), and it stands for two polygons' strokes
/// (`EdgeVertex::uses`).
const KEPT: u32 = 1 << 6;
const TWICE: u32 = 1 << 7;
/// Where the first side's 12 bits start; the second's follow.
const SIDE_SHIFT: u32 = 8;
const SIDE_BITS: u32 = 12;
/// Octahedral steps a side normal's two numbers take (6 bits each): within
/// about four degrees, plenty for telling which way a polygon faces.
const NORMAL_STEPS: u32 = 64;
/// Corners drawn per stroke.
const CORNERS: u32 = crate::gpu_scene::STROKE_CORNERS as u32;
/// Strokes whose ends are told apart together, on one core. Ends shared
/// by two runs go into the table twice; runs this long keep those few
/// (a run's rim against its inside).
const RUN: usize = 1 << 16;
/// Largest piece of stroke records, whatever the device allows (as
/// gpu_chunks.rs `MAX_CHUNK_BYTES`).
const MAX_PART_BYTES: u64 = 128 << 20;

/// Whether the device can draw a wire this way: two lists read in the
/// vertex stage.
pub fn supported(adapter: &wgpu::Adapter, device: &wgpu::Device) -> bool {
    adapter
        .get_downlevel_capabilities()
        .flags
        .contains(wgpu::DownlevelFlags::VERTEX_STORAGE)
        && device.limits().max_storage_buffers_per_shader_stage >= 2
}

thread_local! {
    /// Tests: keep per-stroke wires instanced, to compare the pictures.
    static INSTANCED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// Tests: strokes a piece, so a small wire crosses piece borders.
    static PART: std::cell::Cell<Option<u32>> = const { std::cell::Cell::new(None) };
}
#[cfg(test)]
pub fn set_part(strokes: Option<u32>) {
    PART.with(|c| c.set(strokes));
}
#[cfg(test)]
pub fn set_instanced(on: bool) {
    INSTANCED.with(|c| c.set(on));
}
/// Whether a per-stroke wire goes up as a point table (always, in the app,
/// where the device can; `OPERANDI_WIRE_INSTANCED` keeps the instanced
/// wire, to measure one against the other).
pub fn wanted() -> bool {
    static ENV: std::sync::LazyLock<bool> =
        std::sync::LazyLock::new(|| std::env::var_os("OPERANDI_WIRE_INSTANCED").is_some());
    !*ENV && !INSTANCED.with(std::cell::Cell::get)
}

/// A float as a signed normalized byte, as the wire's vertex buffers
/// store normals (gpu.rs `edge_vertex`).
pub fn snorm8(x: f32) -> u8 {
    ((x.clamp(-1., 1.) * 127.).round() as i8) as u8
}
/// `snorm8` read back as the card reads it (WGSL `unpack4x8snorm`).
fn unsnorm8(x: f32) -> f32 {
    (f32::from(snorm8(x) as i8) / 127.).max(-1.)
}

/// Whether Fade Wireframe on Small Polygons keeps stroke `v` however short:
/// both forms of the wire take it from here. Worked out without the
/// item's placement: a placement that stretches unevenly turns the
/// polygons' angle a little, as `WireCull::features` already allows for.
pub fn kept(v: &EdgeVertex) -> bool {
    let [n1, n2] = v.sides.map(|n| n.map(unsnorm8));
    let length2 = |n: [f32; 3]| n.iter().map(|x| x * x).sum::<f32>();
    /// A side shorter than this (squared) has no polygon (the shader's 0.25).
    const PRESENT: f32 = 0.25;
    if v.crowded && !v.always {
        return false;
    }
    if v.always || length2(n1) < PRESENT || length2(n2) < PRESENT {
        return true;
    }
    let dot = n1.iter().zip(&n2).map(|(a, b)| a * b).sum::<f32>();
    dot / (length2(n1) * length2(n2)).sqrt() < crate::gpu::WIRE_FADE_SHARP.to_radians().cos()
}

/// A side normal as a point-table wire's record gives it back, so the
/// six-corner wire can send the same one and fade exactly alike.
pub fn coarse_side(n: [f32; 3]) -> [f32; 3] {
    read_side(side_bits(n))
}
/// The shader's `pull_side`.
fn read_side(bits: u32) -> [f32; 3] {
    if bits == 0 {
        return [0.; 3];
    }
    let o = [bits & 63, (bits >> 6) & 63].map(|v| v as f32 / 63. * 2. - 1.);
    let mut n = [o[0], o[1], 1. - o[0].abs() - o[1].abs()];
    if n[2] < 0. {
        let s = |v: f32| if v >= 0. { 1. } else { -1. };
        (n[0], n[1]) = ((1. - o[1].abs()) * s(o[0]), (1. - o[0].abs()) * s(o[1]));
    }
    let l = n.iter().map(|x| x * x).sum::<f32>().sqrt();
    n.map(|x| x / l)
}

/// A side normal in `SIDE_BITS`: its octahedral numbers (6 bits each), 0
/// where there is no polygon on that side. (Every corner of the octahedral
/// square is straight down, so straight down takes the far corner and
/// leaves 0 free.) The shader's `pull_side` reads it back.
fn side_bits(n: [f32; 3]) -> u32 {
    let sum = n[0].abs() + n[1].abs() + n[2].abs();
    if sum < 1e-6 {
        return 0;
    }
    let (mut x, mut y) = (n[0] / sum, n[1] / sum);
    if n[2] < 0. {
        let sign = |v: f32| if v >= 0. { 1. } else { -1. };
        (x, y) = ((1. - y.abs()) * sign(x), (1. - x.abs()) * sign(y));
    }
    let top = (NORMAL_STEPS - 1) as f32;
    let step = |v: f32| ((v * 0.5 + 0.5) * top).round().clamp(0., top) as u32;
    match step(x) | step(y) << 6 {
        0 => (1 << SIDE_BITS) - 1,
        bits => bits,
    }
}

/// A wire's point table (its styles first) and stroke records, as bytes
/// for the card.
#[derive(Default, Debug, PartialEq)]
pub struct Packed {
    pub points: Vec<u8>,
    pub records: Vec<u8>,
}

/// A stroke's style: its colour and its width in `STROKE_WIDTH_STEPS`,
/// with `CROWDED` beside the width.
type Style = ([u8; 4], u32);
/// The stroke fades as one of many close together (wire_crowd.rs).
const CROWDED: u32 = 1 << 8;
fn style(v: &EdgeVertex) -> Style {
    let width = (v.width * crate::gpu::STROKE_WIDTH_STEPS)
        .round()
        .clamp(0., 255.) as u8;
    let crowded = if v.crowded { CROWDED } else { 0 };
    (v.color.to_array(), u32::from(width) | crowded)
}
/// The styles of `strokes` in first-seen order; `None` past `STYLES_MOST`.
fn styles(strokes: &[EdgeVertex]) -> Option<Vec<Style>> {
    let mut seen: Vec<Style> = Vec::new();
    for v in strokes {
        let s = style(v);
        // Strokes come in long runs of one style: check the last first.
        if seen.last() != Some(&s) && !seen.contains(&s) {
            if seen.len() == STYLES_MOST {
                return None;
            }
            seen.push(s);
        }
    }
    Some(seen)
}

/// One run's distinct ends and its strokes' ends among them.
type RunEnds = (Vec<[f32; 3]>, Vec<[u32; 2]>);

/// The distinct ends of `strokes` (told apart by their bits) in first-seen
/// order, and each stroke's two ends among them.
fn run_ends(strokes: &[EdgeVertex]) -> RunEnds {
    let mut seen: operandi_core::fxhash::FxHashMap<[u32; 3], u32> = Default::default();
    let mut points = Vec::new();
    let mut number = |p: [f32; 3]| {
        *seen.entry(p.map(f32::to_bits)).or_insert_with(|| {
            points.push(p);
            points.len() as u32 - 1
        })
    };
    let ends = strokes.iter().map(|s| [number(s.a), number(s.b)]).collect();
    (points, ends)
}

/// Stroke `v`'s record, its ends being points `ends` of the table and its
/// style `style` of the styles table.
fn record(v: &EdgeVertex, ends: [u32; 2], style: u8, out: &mut [u8; RECORD_BYTES]) {
    let [s1, s2] = v.sides.map(side_bits);
    let word = u32::from(style)
        | if kept(v) { KEPT } else { 0 }
        | if v.uses > 1.5 { TWICE } else { 0 }
        | s1 << SIDE_SHIFT
        | s2 << (SIDE_SHIFT + SIDE_BITS);
    out[0..4].copy_from_slice(&ends[0].to_le_bytes());
    out[4..8].copy_from_slice(&ends[1].to_le_bytes());
    out[8..12].copy_from_slice(&word.to_le_bytes());
}

/// `strokes` (one record each) as a point table and records. The ends are
/// told apart run by run on every core, and the runs' points follow each
/// other in the table, so the result doesn't depend on the core count.
/// `None` when the strokes have more than `STYLES_MOST` styles.
pub fn pack(strokes: &[EdgeVertex]) -> Option<Packed> {
    use rayon::prelude::*;
    let styles = styles(strokes)?;
    let runs: Vec<RunEnds> = strokes.par_chunks(RUN).map(run_ends).collect();
    let mut first = 0u32;
    let firsts: Vec<u32> = runs
        .iter()
        .map(|(points, _)| {
            let at = first;
            first += points.len() as u32;
            at
        })
        .collect();
    let head = 1 + styles.len() * STYLE_WORDS;
    let mut points = Vec::with_capacity(head * 4 + first as usize * POINT_BYTES);
    points.extend((styles.len() as u32).to_le_bytes());
    for (colour, width) in &styles {
        points.extend(colour);
        points.extend(width.to_le_bytes());
    }
    // Points start on a whole point after the styles, so a point's number
    // finds its three floats (the shader's `pull_point`).
    let base = (head * 4).div_ceil(POINT_BYTES);
    points.resize(base * POINT_BYTES, 0);
    let base = base as u32;
    for (run, _) in &runs {
        for p in run {
            points.extend(p.iter().flat_map(|f| f.to_le_bytes()));
        }
    }
    let mut records = vec![0u8; strokes.len() * RECORD_BYTES];
    records
        .par_chunks_mut(RUN * RECORD_BYTES)
        .zip(strokes.par_chunks(RUN))
        .zip(runs.par_iter().zip(&firsts))
        .for_each(|((out, strokes), ((_, ends), first))| {
            for ((out, v), e) in out
                .as_chunks_mut::<RECORD_BYTES>()
                .0
                .iter_mut()
                .zip(strokes)
                .zip(ends)
            {
                let at = styles.iter().position(|s| *s == style(v)).unwrap_or(0);
                record(v, e.map(|k| k + first + base), at as u8, out);
            }
        });
    Some(Packed { points, records })
}

/// The pipelines that draw a wire from its point table, as gpu.rs
/// `StrokePipelines` draw an instanced one: the plain wire, the selection
/// x-ray and Topology Mode's.
pub struct Pipelines {
    /// Group 2: the point table and a piece of stroke records.
    layout: wgpu::BindGroupLayout,
    pub plain: wgpu::RenderPipeline,
    /// `plain` for Instancer copies drawn by instancing (instance_draw.rs).
    pub plain_inst: wgpu::RenderPipeline,
    pub xray: wgpu::RenderPipeline,
    pub topology: wgpu::RenderPipeline,
}

/// The pipelines, over the world shader `shader`, with the resident
/// pipelines' camera, look and placement layouts (groups 0, 1 and 3).
pub fn pipelines(
    device: &wgpu::Device,
    shader: &wgpu::ShaderModule,
    samples: u32,
    [camera, look, placement]: [&wgpu::BindGroupLayout; 3],
) -> Pipelines {
    let list = |binding| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::VERTEX,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Storage { read_only: true },
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    };
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Operandi wire from points"),
        entries: &[list(POINTS_BINDING), list(STROKES_BINDING)],
    });
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("Operandi wire from points"),
        bind_group_layouts: &[camera, look, &layout, placement],
        push_constant_ranges: &[],
    });
    let parts = crate::gpu::PipelineParts {
        device,
        layout: &pipeline_layout,
        shader,
        samples,
    };
    let make = |entry, xray, always| {
        crate::gpu::resident_pipeline(&parts, entry, (0, &[]), false, false, xray, always)
    };
    Pipelines {
        plain: make("vs_pull", false, false),
        plain_inst: make("vs_pull_inst", false, false),
        xray: make("vs_pull_xray", true, false),
        topology: make("vs_pull_topo", false, true),
        layout,
    }
}

/// Stroke records on the card, in pieces, each bound with the point table.
struct PullList {
    parts: Vec<(wgpu::BindGroup, Range<u32>)>,
}
impl PullList {
    /// `records` in pieces of `per` strokes, each with `points`.
    fn new(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        points: &wgpu::Buffer,
        records: &[u8],
        per: u32,
    ) -> Self {
        let count = (records.len() / RECORD_BYTES) as u32;
        let parts = crate::gpu_chunks::chunk_ranges(count, per)
            .into_iter()
            .map(|r| {
                let bytes = r.start as usize * RECORD_BYTES..r.end as usize * RECORD_BYTES;
                let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("Operandi wire strokes"),
                    contents: &records[bytes],
                    usage: wgpu::BufferUsages::STORAGE,
                });
                let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("Operandi wire from points"),
                    layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: POINTS_BINDING,
                            resource: points.as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: STROKES_BINDING,
                            resource: buffer.as_entire_binding(),
                        },
                    ],
                });
                (group, r)
            })
            .collect();
        Self { parts }
    }
    /// Draws strokes `range` (clamped to the list), with a `Pipelines`
    /// pipeline and groups 0, 1 and 3 set. Sets group 2.
    fn draw(&self, pass: &mut wgpu::RenderPass<'_>, range: Range<u32>, instances: Range<u32>) {
        for (group, r) in &self.parts {
            let (a, b) = (range.start.max(r.start), range.end.min(r.end));
            if a >= b {
                continue;
            }
            pass.set_bind_group(2, group, &[]);
            pass.draw(
                (a - r.start) * CORNERS..(b - r.start) * CORNERS,
                instances.clone(),
            );
            crate::graphics::draw_calls::count();
        }
    }
}

/// A mesh's wire on the card as a point table and stroke records.
pub struct PullWire {
    strokes: PullList,
    /// The strokes a fade never removes (gpu_scene.rs `WireCull::features`),
    /// their records again in that order.
    features: Option<PullList>,
    /// Bytes sent.
    pub bytes: u64,
}
impl PullWire {
    /// `strokes` sent to the card, with `features` (stroke numbers) as a
    /// list of their own. `None` when the device can't bind the whole
    /// point table at once.
    pub fn upload(
        device: &wgpu::Device,
        pipelines: &Pipelines,
        strokes: &[EdgeVertex],
        features: &[u32],
    ) -> Option<Self> {
        let limits = device.limits();
        let most = limits
            .max_buffer_size
            .min(u64::from(limits.max_storage_buffer_binding_size));
        let per = (most.min(MAX_PART_BYTES) / RECORD_BYTES as u64).max(1) as u32;
        let per = PART.with(std::cell::Cell::get).unwrap_or(per);
        if strokes.is_empty() {
            return None;
        }
        let packed = pack(strokes)?;
        if packed.points.len() as u64 > most {
            return None;
        }
        let points = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Operandi wire points"),
            contents: &packed.points,
            usage: wgpu::BufferUsages::STORAGE,
        });
        let list = |records: &[u8]| PullList::new(device, &pipelines.layout, &points, records, per);
        let featured: Vec<u8> = features
            .iter()
            .flat_map(|&s| &packed.records[s as usize * RECORD_BYTES..][..RECORD_BYTES])
            .copied()
            .collect();
        Some(Self {
            strokes: list(&packed.records),
            features: (!featured.is_empty()).then(|| list(&featured)),
            bytes: (packed.points.len() + packed.records.len() + featured.len()) as u64,
        })
    }
    /// Draws strokes `range`; see `PullList::draw`. The caller sets the
    /// scene's group 2 back for what it draws next.
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, range: Range<u32>) {
        self.strokes.draw(pass, range, 0..1);
    }
    /// `draw`, drawing `instances` (Instancer copies drawn by instancing,
    /// their list in vertex slot 0; instance_draw.rs).
    pub fn draw_instanced(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        range: Range<u32>,
        instances: Range<u32>,
    ) {
        self.strokes.draw(pass, range, instances);
    }
    /// Draws entries `range` of the features.
    pub fn draw_features(&self, pass: &mut wgpu::RenderPass<'_>, range: Range<u32>) {
        if let Some(features) = &self.features {
            features.draw(pass, range, 0..1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Color32;

    fn stroke(a: [f32; 3], b: [f32; 3]) -> EdgeVertex {
        EdgeVertex {
            a,
            b,
            end: 0.,
            side: -1.,
            width: 0.,
            color: Color32::from_rgb(10, 20, 30),
            uses: 1.,
            sides: [[0., 0., 1.], [0., 1., 0.]],
            always: false,
            crowded: false,
        }
    }
    fn u32_at(bytes: &[u8], at: usize) -> u32 {
        u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap())
    }
    fn point(packed: &Packed, k: u32) -> [f32; 3] {
        [0, 4, 8].map(|o| f32::from_bits(u32_at(&packed.points, k as usize * POINT_BYTES + o)))
    }
    fn word(packed: &Packed, i: usize) -> u32 {
        u32_at(&packed.records, i * RECORD_BYTES + 8)
    }
    #[test]
    fn shared_ends_go_into_the_table_once() {
        // A square's four sides: four points, not eight.
        let p = [[0., 0., 0.], [1., 0., 0.], [1., 1., 0.], [0., 1., 0.]];
        let strokes: Vec<_> = (0..4).map(|i| stroke(p[i], p[(i + 1) % 4])).collect();
        let packed = pack(&strokes).unwrap();
        // One style (three words) ahead of the points: one point's room.
        assert_eq!(packed.points.len(), 5 * POINT_BYTES);
        assert_eq!(packed.records.len(), 4 * RECORD_BYTES);
        for (i, s) in strokes.iter().enumerate() {
            let r = &packed.records[i * RECORD_BYTES..][..RECORD_BYTES];
            assert_eq!(point(&packed, u32_at(r, 0)), s.a);
            assert_eq!(point(&packed, u32_at(r, 4)), s.b);
        }
    }

    #[test]
    fn a_record_keeps_what_the_wire_shader_reads() {
        let mut s = stroke([0., 0., 0.], [1., 0., 0.]);
        (s.width, s.uses, s.always) = (2., 2., true);
        let plain = stroke([0., 0., 0.], [0., 1., 0.]);
        let packed = pack(&[plain, s]).unwrap();
        // Two styles: the plain one first seen, then the wide one.
        let t = &packed.points;
        assert_eq!(u32_at(t, 0), 2);
        assert_eq!(&t[4..8], &[10, 20, 30, 255]);
        assert_eq!(u32_at(t, 8), 0);
        let width = (2. * crate::gpu::STROKE_WIDTH_STEPS) as u32;
        assert_eq!(u32_at(t, 16), width);
        let w = word(&packed, 1);
        assert_eq!(w & 63, 1);
        assert_eq!(w & (KEPT | TWICE), KEPT | TWICE);
        // The plain stroke: style 0, no flags (its sides turn 90 degrees:
        // sharp, so kept).
        let w = word(&packed, 0);
        assert_eq!(w & 63, 0);
        assert_eq!(w & TWICE, 0);
        assert_eq!(w & KEPT, KEPT);
    }

    #[test]
    fn only_strokes_the_fade_keeps_are_marked_kept() {
        let tilted = |degrees: f32| {
            let mut s = stroke([0., 0., 0.], [1., 0., 0.]);
            let r = degrees.to_radians();
            s.sides = [[0., 0., 1.], [0., r.sin(), r.cos()]];
            s
        };
        let border = {
            let mut s = tilted(0.);
            s.sides[1] = [0.; 3];
            s
        };
        let angle = crate::gpu::WIRE_FADE_SHARP;
        let strokes = [tilted(5.), tilted(angle + 5.), border, tilted(angle - 5.)];
        let packed = pack(&strokes).unwrap();
        let kept: Vec<bool> = (0..4).map(|i| word(&packed, i) & KEPT != 0).collect();
        assert_eq!(kept, [false, true, true, false]);
    }

    #[test]
    fn side_normals_come_back_within_a_few_degrees() {
        let mut worst: f32 = 1.;
        for k in 0..500 {
            // Points all over the sphere, both halves.
            let (t, z) = (k as f32 * 2.399, 1. - 2. * (k as f32 + 0.5) / 500.);
            let r = (1. - z * z).sqrt();
            let n = [r * t.cos(), r * t.sin(), z];
            let back = read_side(side_bits(n));
            worst = worst.min(n.iter().zip(&back).map(|(a, b)| a * b).sum());
        }
        assert!(
            worst > 4f32.to_radians().cos(),
            "{}",
            worst.acos().to_degrees()
        );
        assert_eq!(read_side(side_bits([0.; 3])), [0.; 3]);
        // Straight down is a side, not none.
        assert_eq!(read_side(side_bits([0., 0., -1.])), [0., 0., -1.]);
    }

    #[test]
    fn a_wire_of_too_many_styles_is_not_packed() {
        let mut strokes: Vec<_> = (0..STYLES_MOST)
            .map(|i| {
                let mut s = stroke([0., 0., 0.], [1., 0., 0.]);
                s.color = Color32::from_rgb(i as u8, 0, 0);
                s
            })
            .collect();
        assert!(pack(&strokes).is_some());
        let mut wide = strokes[0];
        wide.width = 3.;
        strokes.push(wide);
        assert!(pack(&strokes).is_none());
    }

    #[test]
    fn many_runs_number_their_points_after_each_other() {
        // A chain longer than two runs: each stroke's ends still read back,
        // and only the ends shared across a run's border are doubled.
        let n = RUN * 2 + 7;
        let strokes: Vec<_> = (0..n)
            .map(|i| stroke([i as f32, 0., 0.], [i as f32 + 1., 0., 0.]))
            .collect();
        let packed = pack(&strokes).unwrap();
        assert_eq!(packed.points.len(), (1 + n + 1 + 2) * POINT_BYTES);
        for i in [0, RUN - 1, RUN, 2 * RUN, n - 1] {
            let r = &packed.records[i * RECORD_BYTES..][..RECORD_BYTES];
            assert_eq!(point(&packed, u32_at(r, 0)), strokes[i].a);
            assert_eq!(point(&packed, u32_at(r, 4)), strokes[i].b);
        }
    }
}
