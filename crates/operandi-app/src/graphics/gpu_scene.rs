//! Meshes kept on the graphics card. Each visible item's filled polygons and
//! wireframe are built once, in world space, and reused across frames and
//! across views; the shader projects them with each view's camera. They are
//! rebuilt only when the item's mesh, placement, selection colors or
//! subdivision change. Orbiting, panning and zooming cost no per-polygon CPU
//! work. Rollover and live tool previews stay small per-frame overlays.
//!
//! Projection matches `Camera::project` and `outline::vertex` exactly:
//! perspective clip = (x·sx, y·sy, z − near, z), so depth = 1 − near/z
//! (`Camera::near`, 0.01 unless a wheel zoom to surface came closer);
//! orthographic clip = (x·sx, y·sy, (z + offset) / range, 1), the slab
//! `Camera::ortho_depth` fixes about the orbit centre (offset in eye.w).
#[cfg(test)]
mod diffuse_tests;

mod diffuse;
mod face_looks;
pub(crate) mod triangle_counts;
pub(crate) use face_looks::FaceLooks;

use crate::camera::{Camera, View};
use crate::theme::viewport as palette;
use eframe::egui::{Color32, Rect};
use glam::{DMat4, DVec3};
use operandi_core::shading::SmoothingSettings;
use operandi_core::{Item, Mesh, Shared};
use std::collections::{BTreeSet, HashMap};
use std::ops::ControlFlow;
use std::sync::Arc;

use crate::graphics::fill_cone::{self, Cone};
use crate::graphics::fill_index::{FillIndexer, Indexed, IndexedRun};

/// A filled-triangle corner in world space: its smooth-shading normal
/// (the polygon's own for faceted polygons; the shader makes its flat
/// normal itself), its unlit color and its vertex-map color. The view's
/// display style lights it in the shader (gpu.rs), so one geometry serves
/// every view and style.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WorldVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    /// The unlit colour; for a polygon drawn by a material program with a
    /// per-corner pattern value (`shader_wgsl::Program::slot`), that value
    /// instead, stored linearly.
    pub color: Color32,
    pub map: Color32,
    /// The UV map a material program reads at this corner.
    pub uv: [f32; 2],
    /// The material program instance drawing the polygon
    /// (`GpuMaterials`), 0 for the vertex colour.
    pub program: u32,
    /// HT-5/HT-6 tints (`Tint`): the selected weight map's value here and
    /// the polygon's UV distortion colour. The view's toggles pick which
    /// show (gpu.rs `Look`), so one geometry serves every view.
    pub tint: Tint,
}

/// A fill corner's two tints, each RGBA8 with alpha 0 for none:
/// `weight` = (the weight map's value w as (w + 1) × 127, clamped to ±1;
/// -; -; 255 where the mesh has the map), coloured per pixel in the
/// shader like `viewport::weight_colour`; `distortion` = the polygon's UV
/// view distortion colour (`uv_view::polygon_distortion`), unpremultiplied.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tint {
    pub weight: [u8; 4],
    pub distortion: [u8; 4],
}
impl Tint {
    /// A weight as the tint's first byte: -1 → 0, 0 → 127, +1 → 254.
    pub fn weight(w: f64) -> [u8; 4] {
        let w = if w.is_finite() { w.clamp(-1., 1.) } else { 0. };
        [((w + 1.) * 127.).round() as u8, 0, 0, 255]
    }
    /// A Color32 (premultiplied) as unpremultiplied RGBA8.
    pub fn colour(c: Color32) -> [u8; 4] {
        c.to_srgba_unmultiplied()
    }
}

/// How much of the colour under it the weight tint covers (HT-5):
/// all of it, so the shading shows VMT-30's colours lit (provisional,
/// HT-Q3).
pub const WEIGHT_TINT: f32 = 1.;

/// The fill shader's `op_tint` (HT-5/HT-6): the look's toggles
/// (`glass.z` weights, `glass.w` distortion) pick the corner's tints;
/// the weight wins where the mesh has the map. The weight is coloured per
/// pixel from its interpolated value, as `viewport::weight_colour` does.
pub fn tint_wgsl() -> String {
    let v = |c: [f64; 3]| {
        format!(
            "vec3<f32>({:.6}, {:.6}, {:.6})",
            c[0] / 255.,
            c[1] / 255.,
            c[2] / 255.
        )
    };
    format!(
        r#"
// HT-5 Show Weightmaps / HT-6 Show UV Distortion (gpu_scene.rs Tint).
fn op_weight_colour(w: f32) -> vec3<f32> {{
  let zero = {zero};
  var end = {neg};
  if (w >= 0.0) {{ end = {pos}; }}
  return zero + (end - zero) * min(abs(w), 1.0);
}}
fn op_tint(base: vec3<f32>, tw: vec4<f32>, td: vec4<f32>) -> vec3<f32> {{
  if (look.glass.z > 0.5 && tw.a > 0.5) {{
    let w = tw.r * 255.0 / 127.0 - 1.0;
    return mix(base, op_weight_colour(w), {opacity:.3});
  }}
  if (look.glass.w > 0.5 && td.a > 0.0) {{ return mix(base, td.rgb, td.a); }}
  return base;
}}
"#,
        zero = v(crate::viewport::WEIGHT_ZERO),
        pos = v(crate::viewport::WEIGHT_POSITIVE),
        neg = v(crate::viewport::WEIGHT_NEGATIVE),
        opacity = WEIGHT_TINT,
    )
}

/// Which weight map the Vertex Map shading style should prefer.
#[derive(Clone, Debug, PartialEq)]
pub enum VertexMapFill {
    First,
    Weight(String),
}

/// What the views need baked into their shared geometry.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tints {
    /// Selected weight map for the separate Show Weight Maps overlay.
    pub weights: Option<String>,
    /// The Vertex Map shading style in at least one view.
    pub vertex_map: Option<VertexMapFill>,
    pub distortion: bool,
    /// Some view shows the Checker: corners no material program draws
    /// carry the selected map's UVs for it. Off, they carry none, so
    /// corners of a mesh whose every polygon has UVs of its own (a CAD
    /// export) are still the same corner and are stored once
    /// (`index_fill`): 88% of the corners of a 47-million-triangle model's
    /// plain fills differed only there (2026-12-04).
    pub checker: bool,
    /// FS-01: the active falloff's weight on each point of one item,
    /// shown with the weight tint's colours in place of the falloff dots.
    pub falloff: Option<FalloffTint>,
}
impl Tints {
    /// What item `id`'s geometry carries: the falloff tint only belongs
    /// to its own item, so a falloff drag never rebuilds the others.
    fn for_item(mut self, id: u64) -> Tints {
        if self.falloff.as_ref().is_some_and(|f| f.item != id) {
            self.falloff = None;
        }
        self
    }
}

/// FS-01: a falloff's weight (0 to 1) on each point of item `item`, by
/// point number. The views draw it as the weight tint: green where the
/// falloff leaves a point alone, red where it moves it fully.
#[derive(Clone, Debug, PartialEq)]
pub struct FalloffTint {
    pub item: u64,
    pub weights: std::sync::Arc<[f32]>,
}

/// Whether this frame's geometry carries a falloff tint (FS-01), so the
/// views show the weight tint even with Show Weight Maps off.
pub fn falloff_tinted() -> bool {
    TINTS.with(|c| c.borrow().falloff.is_some())
}

/// One corner of an edge stroke: the edge's two ends, which end this corner
/// sits at (0 or 1), which side (−1 or +1), its width in points (0 for the
/// view's wire width; highlighted edges are 2), its color and how many
/// polygons it stands for (`uses`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EdgeVertex {
    pub a: [f32; 3],
    pub b: [f32; 3],
    pub end: f32,
    pub side: f32,
    pub width: f32,
    pub color: Color32,
    /// 1, or 2 for the stroke of an edge two polygons share, drawn once
    /// with the opacity of two blended strokes (the edge shader's `twice`):
    /// every polygon still strokes its own sides, but the graphics card
    /// draws half as many strokes.
    pub uses: f32,
    /// The world normals of the polygons on either side of the edge (zero
    /// where there is none), so Fade Wireframe on Small Polygons can keep
    /// outline and sharp edges (gpu.rs `edge_out_fading`).
    pub sides: [[f32; 3]; 2],
    /// Never fades (a subdivided polygon's cage edge, traced in pieces
    /// far shorter than the edge).
    pub always: bool,
    /// Sharp or open, but one of so many close together that it fades like
    /// any other stroke (wire_crowd.rs).
    pub crowded: bool,
}

/// Whether stroke `e` is one Fade Wireframe on Small Polygons keeps however
/// short: wider than the plain wire, marked so, on an open border, or
/// sharper than the fade's angle; unless it stands in a crowd of them.
pub fn never_fades(e: &EdgeVertex) -> bool {
    let sharp = crate::gpu::WIRE_FADE_SHARP.to_radians().cos() + SHARP_MARGIN;
    let [n1, n2] = e.sides.map(glam::Vec3::from);
    let border = n1.length_squared() < 0.25 || n2.length_squared() < 0.25;
    e.width != 0.
        || e.always
        || (!e.crowded && (border || n1.normalize().dot(n2.normalize()) < sharp))
}

/// What Fade Wireframe on Small Polygons needs to know about a stroke.
#[derive(Clone, Copy, Default)]
struct Feature {
    sides: [[f32; 3]; 2],
    always: bool,
}

/// One corner of a point dot: its center, which corner of the square
/// (−1/+1, −1/+1), its radius in points and its color. The fragment shader
/// cuts the square to a disc.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DotVertex {
    pub center: [f32; 3],
    pub corner: [f32; 2],
    pub radius: f32,
    pub color: Color32,
}

/// Six square corners (two triangles) for a dot at `p`.
pub fn dot(out: &mut Vec<DotVertex>, p: DVec3, radius: f32, color: Color32) {
    let center = p.as_vec3().to_array();
    for corner in [
        [-1., -1.],
        [1., -1.],
        [1., 1.],
        [-1., -1.],
        [1., 1.],
        [-1., 1.],
    ] {
        out.push(DotVertex {
            center,
            corner,
            radius,
            color,
        });
    }
}

/// Six stroke corners (two triangles) for edge `a`–`b`.
pub fn stroke(out: &mut Vec<EdgeVertex>, a: DVec3, b: DVec3, highlighted: bool, color: Color32) {
    stroke_width(out, a, b, if highlighted { 2. } else { 0. }, color);
}

/// A stroke `width` points wide; 0 for the plain edge width.
pub fn stroke_width(out: &mut Vec<EdgeVertex>, a: DVec3, b: DVec3, width: f32, color: Color32) {
    stroke_uses(out, a, b, width, color, 1., Feature::default());
}

/// `stroke_width` for `uses` polygons' strokes of the same edge.
fn stroke_uses(
    out: &mut Vec<EdgeVertex>,
    a: DVec3,
    b: DVec3,
    width: f32,
    color: Color32,
    uses: f32,
    feature: Feature,
) {
    let (a, b) = (a.as_vec3().to_array(), b.as_vec3().to_array());
    for (end, side) in [
        (0., -1.),
        (0., 1.),
        (1., 1.),
        (0., -1.),
        (1., 1.),
        (1., -1.),
    ] {
        out.push(EdgeVertex {
            a,
            b,
            end,
            side,
            width,
            color,
            uses,
            sides: feature.sides,
            always: feature.always,
            crowded: false,
        });
    }
}

/// An item's geometry, ready to upload.
#[derive(Default, Debug, Clone)]
pub struct ItemGeometry {
    /// Single material supplying this draw's base colour and principled values.
    pub diffuse_tag: Option<Arc<str>>,
    /// The fill: each triangle's three corners in turn, or, with
    /// `indices`, the corners they name.
    pub fill: Vec<WorldVertex>,
    /// The fill's triangles as corner numbers into `fill`, three each,
    /// for a big mesh nobody is editing (`index_fill`): corners the
    /// triangles round a point have in common are stored and worked out
    /// by the graphics card once, not once a triangle. Empty for a fill
    /// kept as plain triangles, the form an edit can patch.
    pub indices: Vec<u32>,
    /// An indexed fill's pieces, in order: each its corners in `fill` and
    /// its triangles' numbers in `indices`, counted from the piece's first
    /// corner, so the graphics card can keep each piece's corners in a
    /// buffer of their own (`INDEXED_PIECE` corners at most). One piece
    /// for most meshes; empty for a plain fill.
    pub index_pieces: Vec<IndexPiece>,
    /// The wireframe, every polygon's sides in the plain color.
    pub edges: Vec<EdgeVertex>,
    /// A giant mesh's wireframe (`per_stroke`) as one record per stroke,
    /// each its first corner (`end` and `side` unused): the graphics card
    /// draws each as six corners (gpu.rs `StrokePipelines`). Six stored
    /// corners a stroke didn't fit: 31 GB for a 48M-triangle scan
    /// (2026-12-03). `edges` is then empty. A mesh being edited keeps
    /// `edge_ranges` for it, each polygon's block of records here, so an
    /// edit rewrites those; one nobody edits keeps none, and its first
    /// edit builds it again.
    pub strokes: Vec<EdgeVertex>,
    /// Selected polygons' sides in the selection color, drawn on top.
    pub highlight: Vec<EdgeVertex>,
    /// The highlight of a mesh whose wire is kept per stroke (`strokes`):
    /// one record per stroke too, and `highlight` and its ranges empty.
    /// Six corners a stroke took 4.7 GB for a 13.1-million-polygon part
    /// with every polygon selected, more than its fill and wire together
    /// (a tester's scene on a 12 GB card, 2026-12-05).
    pub highlight_strokes: Vec<EdgeVertex>,
    /// Per cage polygon, its block in `highlight` (empty when it isn't
    /// selected), so a drag rewrites only the moved polygons' sides.
    pub highlight_ranges: Vec<std::ops::Range<usize>>,
    /// Per cage polygon, its block in `fill` and in `edges` (or in
    /// `strokes`, for a wire kept one record per stroke).
    pub fill_ranges: Vec<std::ops::Range<usize>>,
    pub edge_ranges: Vec<std::ops::Range<usize>>,
    /// The placement the geometry was built at: material programs read the
    /// item's own points and normals through its inverse.
    pub built: DMat4,
    /// Subdivision polygons drawn as patches on the graphics card
    /// (subd_gpu.rs); their blocks above are empty.
    pub patches: Option<Arc<PatchDraw>>,
    /// Some polygon's material is see-through (Transparent Amount), so the
    /// viewport's glass pass draws this item (gpu.rs, viewport
    /// transparency). Whatever the polygons' selection state.
    pub clear: bool,
    /// Some polygon's material has cut-outs, so its shadow is lighter
    /// (VM-Q10).
    pub cut: bool,
    /// The lists above were given back once the graphics card held them
    /// (`Resident::release`): they are empty, and the item draws from the
    /// card's copy until it is built again.
    pub released: bool,
    /// A big mesh's wire in clusters, so a view sends the graphics card
    /// only the strokes a fade doesn't remove (`WireCull`). `None` for
    /// small meshes.
    pub wire: Option<Arc<WireCull>>,
    /// A big mesh's fill in clusters, so a view sends the graphics card
    /// only what it can see (`FillCull`). `None` like `wire`.
    pub fill_cull: Option<Arc<FillCull>>,
    /// Built in the mesh's own space (`OWN_SPACE_POLYGONS`) rather than at
    /// one item's place: every item that shows the mesh with this look
    /// draws these lists through its own placement, and the graphics card
    /// keeps them once for all of them (gpu.rs `sync_items`).
    pub shared: bool,
}

impl ItemGeometry {
    /// Whether an edit can rewrite its polygons' blocks in these lists:
    /// not once they were given back, nor in a fill stored by corner
    /// numbers, nor in a wire kept per stroke without its polygons' blocks.
    pub fn patchable(&self) -> bool {
        !self.released
            && self.indices.is_empty()
            && (self.strokes.is_empty() || !self.edge_ranges.is_empty())
    }

    /// This geometry without its lists (`released`).
    fn husk(&self) -> Self {
        Self {
            built: self.built,
            diffuse_tag: self.diffuse_tag.clone(),
            patches: self.patches.clone(),
            clear: self.clear,
            cut: self.cut,
            released: true,
            shared: self.shared,
            wire: self.wire.clone(),
            fill_cull: self.fill_cull.clone(),
            ..Default::default()
        }
    }

    /// After an edit rewrote the `dirty` polygons' blocks: keeps the
    /// fill's and wire's clusters true to the lists (`FillCull::remeasure`,
    /// `WireCull::remeasure`), so an edited big mesh is still drawn only
    /// where it shows. Without them every triangle and stroke of a
    /// 20-million-triangle mesh went to the card each frame of a drag: 83
    /// to 124 ms a frame, against 13 ms for the same mesh at rest
    /// (2026-12-06). Clusters that can't be kept are dropped until the
    /// next build. Returns what became of the wire's `features`.
    fn keep_clusters(&mut self, dirty: &[usize]) -> WireFeatures {
        let kept_fill = self.indices.is_empty()
            && self.fill_cull.as_mut().is_some_and(|cull| {
                let ranges: Vec<_> = dirty.iter().map(|&f| self.fill_ranges[f].clone()).collect();
                Arc::make_mut(cull).remeasure(&self.fill, &ranges)
            });
        if !kept_fill {
            self.fill_cull = None;
        }
        let features = self
            .wire
            .as_mut()
            .filter(|_| !self.strokes.is_empty())
            .and_then(|cull| {
                let ranges: Vec<_> = dirty.iter().map(|&f| self.edge_ranges[f].clone()).collect();
                Arc::make_mut(cull).remeasure(&self.strokes, &ranges)
            });
        if features.is_none() {
            self.wire = None;
        }
        features.unwrap_or(WireFeatures::Rewritten(Vec::new()))
    }

    /// Block `range` (one of `edge_ranges`) of the wire as it is kept:
    /// six corners a stroke, or one record.
    fn wire_block(&mut self, range: std::ops::Range<usize>) -> &mut [EdgeVertex] {
        if self.strokes.is_empty() {
            &mut self.edges[range]
        } else {
            &mut self.strokes[range]
        }
    }

    /// The bytes its lists hold (reserved, not just used).
    pub fn bytes(&self) -> u64 {
        use std::mem::size_of;
        let ranges = self.fill_ranges.capacity()
            + self.edge_ranges.capacity()
            + self.highlight_ranges.capacity();
        (self.fill.capacity() * size_of::<WorldVertex>()
            + self.indices.capacity() * size_of::<u32>()
            + (self.edges.capacity()
                + self.strokes.capacity()
                + self.highlight.capacity()
                + self.highlight_strokes.capacity())
                * size_of::<EdgeVertex>()
            + ranges * size_of::<std::ops::Range<usize>>()) as u64
    }

    /// Gives back the room the lists grew into while being built: up to
    /// half again of a big scene's viewport copy (big-scene-perf: 0.9 of
    /// 3.3 GB on 1,000 items of 2,000 quads).
    fn shrink(&mut self) {
        self.fill.shrink_to_fit();
        self.indices.shrink_to_fit();
        self.index_pieces.shrink_to_fit();
        self.edges.shrink_to_fit();
        self.strokes.shrink_to_fit();
        self.highlight.shrink_to_fit();
        self.highlight_strokes.shrink_to_fit();
        self.fill_ranges.shrink_to_fit();
        self.edge_ranges.shrink_to_fit();
        self.highlight_ranges.shrink_to_fit();
    }
}

/// One piece of an indexed fill (`ItemGeometry::index_pieces`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexPiece {
    /// Its corners in `fill`.
    pub corners: std::ops::Range<u32>,
    /// Its triangles' corner numbers in `indices`.
    pub indices: std::ops::Range<u32>,
}

/// The most corners one piece of an indexed fill keeps: a piece's corners
/// go in one buffer on the graphics card (gpu_chunks.rs caps a buffer at
/// 128 MB, 52 bytes a corner). A bigger mesh takes several pieces; one
/// piece for all of it left a 48M-triangle scan's fill as plain triangles,
/// 7.5 GB (2026-12-03).
pub const INDEXED_PIECE: usize = 2_000_000;
/// Slots in the table `index_fill` matches corners through (a power of
/// two, twice a piece's corners, so a piece's corners rarely share one).
const INDEX_SLOTS: usize = (2 * INDEXED_PIECE).next_power_of_two();
/// Slots a corner in a fill smaller than that (`index_fill`).
const SLOTS_PER_CORNER: usize = 4;

impl ItemGeometry {
    /// Corners the fill draws: three a triangle.
    pub fn fill_corners(&self) -> usize {
        if self.indices.is_empty() {
            self.fill.len()
        } else {
            self.indices.len()
        }
    }

    /// The corners the fill draws, in order, whether plain or indexed
    /// (tests).
    #[cfg(test)]
    pub fn drawn_fill(&self) -> Vec<WorldVertex> {
        if self.indices.is_empty() {
            return self.fill.clone();
        }
        let mut out = Vec::with_capacity(self.indices.len());
        for piece in &self.index_pieces {
            let base = piece.corners.start as usize;
            for &i in &self.indices[piece.indices.start as usize..piece.indices.end as usize] {
                out.push(self.fill[base + i as usize]);
            }
        }
        out
    }

    /// Stores each distinct fill corner once and the triangles as corner
    /// numbers (`indices`), in pieces of at most `INDEXED_PIECE` corners
    /// (`index_pieces`), when that saves enough. The triangles and their
    /// order stay the same, so the picture does; the per-polygon blocks
    /// go, so an edit builds the item again instead of patching it
    /// (`Resident::edit_polygons`). A frame of nine 486k-quad meshes
    /// spent 6 ms on the fill's 26M corners, most of them the same corner
    /// again (2026-12-02).
    ///
    /// Corners are matched through a table of the last corner seen at
    /// each position's hash: equal corners of neighbouring polygons come
    /// close together in the list, so nearly all are found without
    /// keeping every one in a map. A corner seen in an earlier piece
    /// doesn't match (each piece's numbers name only its own corners).
    fn index_fill(&mut self) {
        let corners = self.fill.len();
        if corners == 0 || !self.indices.is_empty() {
            return;
        }
        // Room to spare in a small mesh's table: with a slot a corner, a
        // 12-by-12 grid's corners pushed one another out and twice as many
        // as its points were kept.
        let slots = INDEX_SLOTS.min((corners * SLOTS_PER_CORNER).next_power_of_two());
        let mut index = FillIndexer::new(corners, slots, indexed_piece());
        index.push(&self.fill);
        if let Ok(indexed) = index.finish() {
            self.set_indexed(indexed);
        }
    }

    /// Keeps `indexed` as the fill; the per-polygon blocks go.
    fn set_indexed(&mut self, indexed: Indexed) {
        self.fill = indexed.fill;
        self.indices = indexed.indices;
        self.index_pieces = indexed.pieces;
        self.fill_ranges = Vec::new();
        self.shrink();
    }
}

/// Corners stored for one edge stroke (two triangles).
pub const STROKE_CORNERS: usize = 6;
/// From this many polygons the wire is one record per stroke even while
/// the mesh is edited (each edit then builds it again): six corners a
/// stroke would take 12 GB or more, more than many machines have, and
/// switching to a component mode would run them out of memory.
pub const PER_STROKE_ALWAYS_POLYGONS: usize = 16_000_000;
/// Polygons per parallel run when the wire is kept per stroke
/// (`build_in_parallel`): each run's six-corner strokes (about 300 bytes
/// a polygon) live only until the run is cut down.
const PER_STROKE_RUN: usize = 65_536;

/// From this many polygons a mesh nobody is editing keeps its wire one
/// record per stroke (`ItemGeometry::strokes`), the light point-table
/// wire, whatever graphics memory is like. Six corners a stroke are most
/// of what a scene takes on the card (about 360 of 460 bytes a triangle):
/// a 47-million-triangle scene needs about 15 GB with six corners and
/// about 4.4 GB with one record, and drew faster that way too (76.5 ms
/// against 82.8 ms a frame, 2026-12-04). Only a mesh being edited needs
/// the six corners, which an edit patches in place. Until 2026-12-04 the
/// light wire was used only once the memory watch said memory was short,
/// and only for meshes built after that: a scene squeezed later kept its
/// heavy wire and went to boxes (GPU memory review O1, B10). Smaller
/// meshes stay in the shared buffers, whose few draw calls are worth
/// more than the little their wire takes.
pub const LIGHT_WIRE_POLYGONS: usize = 1_024;

/// What six corners a stroke take on the card for each polygon of a mesh
/// being edited: about one and a half strokes a triangle at 240 bytes a
/// stroke (GPU memory review 2026-12-04, B7: 19.7 million strokes for a
/// 13.1-million-triangle part).
const SIX_CORNER_WIRE_BYTES_A_POLYGON: u64 = 360;
/// The share of the card one edited mesh's six-corner wire may take. Past
/// it the mesh keeps the light wire and an edit builds it again, as
/// `PER_STROKE_ALWAYS_POLYGONS` does on any card: the 13.1-million-polygon
/// part of a tester's scene, selected in Polygons mode, took 4.7 GB of a
/// 12 GB card for its wire alone and could not be boxed, so everything
/// else was (review B7).
const SIX_CORNER_WIRE_SHARE: u64 = 4;
/// How far the card's budget must move the limit before it is taken (a
/// quarter): the budget shifts a little from reading to reading where the
/// card shares the computer's memory, and a mesh on the line would be
/// built again each time.
const WIRE_LIMIT_STEP: usize = 4;

/// The polygons from which an edited mesh keeps the light wire on a card
/// of `budget` bytes (`SIX_CORNER_WIRE_SHARE`), never past
/// `PER_STROKE_ALWAYS_POLYGONS`.
fn heavy_wire_limit(budget: u64) -> usize {
    let fits = budget / SIX_CORNER_WIRE_SHARE / SIX_CORNER_WIRE_BYTES_A_POLYGON;
    usize::try_from(fits)
        .unwrap_or(usize::MAX)
        .clamp(LIGHT_WIRE_POLYGONS, PER_STROKE_ALWAYS_POLYGONS)
}

/// Does a mesh of `polygons` keep its wire one record per stroke
/// (`LIGHT_WIRE_POLYGONS`)? `patchable`: it is being edited; `always`:
/// the size from which even that doesn't keep six corners.
fn per_stroke(polygons: usize, patchable: bool, always: usize) -> bool {
    if let Some(from) = PER_STROKE_FROM.with(std::cell::Cell::get) {
        return polygons >= from;
    }
    !reference_drawing() && per_stroke_when(polygons, patchable, always)
}

/// `per_stroke`'s rule: a small mesh being edited keeps six corners, in
/// the shared buffers; a big one (`OWN_SPACE_POLYGONS`, or `always` on a
/// card too small even for that) takes one record per stroke like the
/// rest, and an edit rewrites its polygons' records in place
/// (`ItemGeometry::edge_ranges`). Until 2026-12-06 a big edited mesh kept
/// six corners too: 4.8 of the 5.7 GB a 20-million-triangle mesh sent the
/// card at its first edit, and from `PER_STROKE_ALWAYS_POLYGONS` it took
/// the light wire and was built again at every edit.
fn per_stroke_when(polygons: usize, patchable: bool, always: usize) -> bool {
    polygons >= always.min(OWN_SPACE_POLYGONS) || (polygons >= LIGHT_WIRE_POLYGONS && !patchable)
}

/// One record per stroke: the first of each stroke's six corners.
fn one_record_per_stroke(corners: &[EdgeVertex]) -> Vec<EdgeVertex> {
    corners.iter().step_by(STROKE_CORNERS).copied().collect()
}
/// Strokes in one wire cluster (`WireCull`): few enough that a cluster is
/// a small part of a mesh, many enough that a 486k-quad mesh's two
/// thousand clusters are read in a fraction of a millisecond a frame.
const WIRE_CLUSTER: usize = 512;
/// Clusters whose strokes the fade removes, between two that keep theirs,
/// sent whole all the same so the three are one draw call and not a run
/// of strokes, a run of features and a run of strokes: the bike's wire
/// took 16,000 calls a frame (2026-12-05). 4 clusters are 2,048 strokes.
const WIRE_JOIN: usize = 4;
/// How far inside the fade's sharp-edge limit (gpu.rs `WIRE_FADE_SHARP`,
/// as cosines) an edge already counts as sharp here: the card reads the
/// side normals rounded to a few bits.
const SHARP_MARGIN: f32 = 0.02;

/// A big mesh's wire in clusters of consecutive strokes, for Fade
/// Wireframe on Small Polygons. Faded, a dense mesh shows only its sharp
/// edges and open borders, but the graphics card still ran every stroke
/// through its vertex stage to find that out: 9 of the 19 ms of a frame
/// with nine 486k-quad meshes in view (2026-12-02). With this a view
/// sends a cluster's strokes only where some may be long enough on
/// screen to show, and elsewhere just the ones that never fade
/// (`features`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WireCull {
    pub clusters: Vec<WireCluster>,
    /// The strokes that never fade (their index in the edge list, in
    /// order): wider than the plain wire, marked never to fade, on an
    /// open border, or sharper than the fade's angle.
    pub features: Vec<u32>,
}
/// `WIRE_CLUSTER` consecutive strokes of a mesh's wire.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WireCluster {
    /// A sphere round the strokes' ends, in the geometry's own space.
    pub centre: [f32; 3],
    pub radius: f32,
    /// The longest stroke that can fade (0 when none can); a crowded one
    /// counts for less, as it fades earlier (gpu.rs `CROWDED_APART`).
    pub longest: f32,
    /// Where the cluster's strokes end in `WireCull::features` (the one
    /// before it says where they start).
    pub features_end: u32,
}
impl WireCull {
    /// The clusters of `edges`, `step` records a stroke: six corners
    /// (`edges`), or one (`strokes`).
    fn of(edges: &[EdgeVertex], step: usize) -> Option<Self> {
        if edges.is_empty() || !edges.len().is_multiple_of(step) {
            return None;
        }
        let mut out = Self::default();
        for (c, cluster) in edges.chunks(WIRE_CLUSTER * step).enumerate() {
            let measured = Self::cluster(c, cluster, step, &mut out.features);
            out.clusters.push(WireCluster {
                features_end: out.features.len() as u32,
                ..measured
            });
        }
        Some(out)
    }

    /// Cluster `c` measured from its strokes (`cluster`, `step` records
    /// each), the ones that never fade added to `features`. Its
    /// `features_end` is left for the caller.
    fn cluster(
        c: usize,
        cluster: &[EdgeVertex],
        step: usize,
        features: &mut Vec<u32>,
    ) -> WireCluster {
        let strokes = || cluster.iter().step_by(step);
        let ends = || strokes().flat_map(|e| [glam::Vec3::from(e.a), glam::Vec3::from(e.b)]);
        let (lo, hi) = ends().fold(
            (
                glam::Vec3::splat(f32::INFINITY),
                glam::Vec3::splat(f32::NEG_INFINITY),
            ),
            |(lo, hi), p| (lo.min(p), hi.max(p)),
        );
        let centre = (lo + hi) * 0.5;
        let radius = ends().map(|p| (p - centre).length()).fold(0., f32::max);
        let mut longest = 0f32;
        for (k, e) in strokes().enumerate() {
            if never_fades(e) {
                features.push((c * WIRE_CLUSTER + k) as u32);
            } else {
                let length = (glam::Vec3::from(e.b) - glam::Vec3::from(e.a)).length();
                let apart = if e.crowded {
                    crate::gpu::CROWDED_APART
                } else {
                    1.
                };
                longest = longest.max(length * apart);
            }
        }
        WireCluster {
            centre: centre.to_array(),
            radius,
            longest,
            features_end: 0,
        }
    }

    /// After an edit rewrote the stroke records in `ranges` of `strokes`
    /// (one record a stroke): measures the clusters they fall in again,
    /// so the wire stays culled as a fresh build's would be. Says what
    /// became of `features`, of whose strokes the card keeps a copy.
    /// `None` when the clusters aren't this wire's.
    fn remeasure(
        &mut self,
        strokes: &[EdgeVertex],
        ranges: &[std::ops::Range<usize>],
    ) -> Option<WireFeatures> {
        if strokes.len().div_ceil(WIRE_CLUSTER) != self.clusters.len() {
            return None;
        }
        // Each touched cluster measured again, with its features.
        let measured: Vec<(usize, WireCluster, Vec<u32>)> = clusters_of(ranges, WIRE_CLUSTER)
            .into_iter()
            .map(|c| {
                let records =
                    &strokes[c * WIRE_CLUSTER..((c + 1) * WIRE_CLUSTER).min(strokes.len())];
                let mut features = Vec::new();
                let cluster = Self::cluster(c, records, 1, &mut features);
                (c, cluster, features)
            })
            .collect();
        let held = |clusters: &[WireCluster], c: usize| {
            let start = c
                .checked_sub(1)
                .map_or(0, |b| clusters[b].features_end as usize);
            start..clusters[c].features_end as usize
        };
        let same_counts =
            (measured.iter()).all(|(c, _, f)| held(&self.clusters, *c).len() == f.len());
        if !same_counts {
            self.remake_features(measured);
            return Some(WireFeatures::Remade);
        }
        let mut rewritten = Vec::new();
        for (c, cluster, features) in measured {
            let range = held(&self.clusters, c);
            self.features[range.clone()].copy_from_slice(&features);
            self.clusters[c] = WireCluster {
                features_end: range.end as u32,
                ..cluster
            };
            if !range.is_empty() {
                rewritten.push(range);
            }
        }
        Some(WireFeatures::Rewritten(rewritten))
    }

    /// `remeasure` when a cluster has more or fewer strokes that never
    /// fade than it had: `features` is put together again, the `measured`
    /// clusters' new entries among the others' old ones, and every
    /// cluster's place in it set anew.
    fn remake_features(&mut self, measured: Vec<(usize, WireCluster, Vec<u32>)>) {
        let old = std::mem::take(&mut self.features);
        let mut measured = measured.into_iter().peekable();
        let mut start = 0;
        for c in 0..self.clusters.len() {
            let end = self.clusters[c].features_end as usize;
            match measured.next_if(|(m, ..)| *m == c) {
                Some((_, cluster, features)) => {
                    self.features.extend_from_slice(&features);
                    self.clusters[c] = cluster;
                }
                None => self.features.extend_from_slice(&old[start..end]),
            }
            self.clusters[c].features_end = self.features.len() as u32;
            start = end;
        }
    }
}

/// What an edit did to a wire's never-fading strokes (`WireCull::features`).
#[derive(Clone, Debug, PartialEq)]
pub enum WireFeatures {
    /// These entries name strokes whose records were rewritten; the list
    /// is otherwise as it was.
    Rewritten(Vec<std::ops::Range<usize>>),
    /// Some cluster has more or fewer of them: the list was made again.
    Remade,
}

/// The clusters of `size` consecutive entries that `ranges` of entries
/// fall in, each once, in order.
fn clusters_of(ranges: &[std::ops::Range<usize>], size: usize) -> Vec<usize> {
    let mut clusters: Vec<usize> = ranges
        .iter()
        .filter(|r| !r.is_empty())
        .flat_map(|r| r.start / size..=(r.end - 1) / size)
        .collect();
    clusters.sort_unstable();
    clusters.dedup();
    clusters
}

/// Part of a mesh's wire a view sends to the graphics card
/// (`WireCull::runs`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WireRun {
    /// These strokes of the edge list, all of them.
    Strokes(std::ops::Range<u32>),
    /// These entries of `WireCull::features`, the only strokes of their
    /// clusters that can show.
    Features(std::ops::Range<u32>),
}
impl WireCull {
    /// What of the wire a view through `camera` (`camera_uniform`) sends
    /// for geometry drawn through `placement`, of `strokes` strokes: whole
    /// clusters where a fading stroke may be longer on screen than the
    /// fade removes (`gone`, in points), only the features of the others,
    /// and nothing of clusters wholly outside the view. `None` when the
    /// placement scales unevenly or mirrors (the fade's sharp edges are
    /// then not the ones worked out here): everything is sent.
    pub fn runs(
        &self,
        camera: &[f32; 24],
        placement: glam::Mat4,
        strokes: u32,
        gone: f32,
    ) -> Option<Vec<WireRun>> {
        let view = ViewTest::new(camera, placement)?;
        let (sx, sy) = (view.sx, view.sy);
        let (perspective, near) = (view.perspective, view.near);
        // Points a unit is across at depth 1 (perspective) or anywhere
        // (orthographic), the larger of the two axes; in perspective a
        // stroke off to the side can look longer by the view's slant.
        let (w, h) = (f64::from(camera[20]), f64::from(camera[21]));
        let points = (sx * w).max(sy * h) * 0.5;
        let slant = 1. + (1. / (sx * sx) + 1. / (sy * sy)).sqrt();
        let mut runs: Vec<WireRun> = Vec::new();
        let mut features_from = 0u32;
        // The last run of whole strokes: how many runs there were with it,
        // and the cluster after it (`WIRE_JOIN`).
        let mut whole: Option<(usize, usize)> = None;
        for (c, cluster) in self.clusters.iter().enumerate() {
            let features = features_from..cluster.features_end;
            features_from = cluster.features_end;
            // Wholly past one side of the view, with room for the wire's
            // width: nothing of it shows.
            let (z, radius) = view.depth(cluster.centre, cluster.radius);
            if view.out_of_view(cluster.centre, cluster.radius) {
                continue;
            }
            let nearest = z - radius;
            let longest = f64::from(cluster.longest) * view.scale * points;
            let shows = if perspective {
                nearest <= near || longest * slant / nearest > f64::from(gone)
            } else {
                longest > f64::from(gone)
            };
            let run = if cluster.longest > 0. && shows {
                let first = (c * WIRE_CLUSTER) as u32;
                WireRun::Strokes(first..(first + WIRE_CLUSTER as u32).min(strokes))
            } else if features.is_empty() {
                continue;
            } else {
                WireRun::Features(features)
            };
            // Whole strokes again a few clusters after the last: the
            // clusters between go whole too, in the same draw call (the
            // card fades their strokes and keeps their features itself).
            if let (WireRun::Strokes(next), Some((count, after))) = (&run, whole)
                && c - after <= WIRE_JOIN
            {
                runs.truncate(count);
                if let Some(WireRun::Strokes(last)) = runs.last_mut() {
                    last.end = next.end;
                }
                whole = Some((count, c + 1));
                continue;
            }
            if matches!(run, WireRun::Strokes(_)) {
                whole = Some((runs.len() + 1, c + 1));
            }
            match (runs.last_mut(), &run) {
                (Some(WireRun::Strokes(last)), WireRun::Strokes(next))
                    if last.end == next.start =>
                {
                    last.end = next.end;
                }
                (Some(WireRun::Features(last)), WireRun::Features(next))
                    if last.end == next.start =>
                {
                    last.end = next.end;
                }
                _ => runs.push(run),
            }
        }
        Some(runs)
    }
}

/// Whether a sphere in a big mesh's own space lies wholly outside a view
/// (`camera_uniform`), the mesh drawn through `placement`: the clusters of
/// `WireCull` and `FillCull` that a view leaves out.
pub struct ViewTest {
    m: glam::DMat4,
    /// The placement's (even) scale.
    scale: f64,
    eye: DVec3,
    right: DVec3,
    up: DVec3,
    forward: DVec3,
    sx: f64,
    sy: f64,
    perspective: bool,
    near: f64,
}
impl ViewTest {
    /// `None` when the placement scales unevenly or mirrors (the clusters'
    /// spheres and sharp edges then don't hold): everything is sent.
    pub fn new(camera: &[f32; 24], placement: glam::Mat4) -> Option<Self> {
        let m = placement.as_dmat4();
        let axes = [
            m.x_axis.truncate(),
            m.y_axis.truncate(),
            m.z_axis.truncate(),
        ];
        let scale = axes[0].length();
        let even = axes
            .iter()
            .all(|a| (a.length() - scale).abs() <= scale * 1e-4)
            && axes[0].dot(axes[1]).abs() <= scale * scale * 1e-4
            && axes[1].dot(axes[2]).abs() <= scale * scale * 1e-4
            && axes[0].dot(axes[2]).abs() <= scale * scale * 1e-4;
        if !(even && scale > 0. && m.determinant() > 0. && m.is_finite()) {
            return None;
        }
        let v = |i: usize| DVec3::new(camera[i].into(), camera[i + 1].into(), camera[i + 2].into());
        Some(Self {
            m,
            scale,
            eye: v(0),
            right: v(4),
            up: v(8),
            forward: v(12),
            sx: f64::from(camera[16]),
            sy: f64::from(camera[17]),
            perspective: camera[18] > 0.5,
            near: f64::from(camera[19]),
        })
    }
    /// The sphere's centre's depth in front of the eye, and its radius,
    /// in world units.
    fn depth(&self, centre: [f32; 3], radius: f32) -> (f64, f64) {
        let p = self.m.transform_point3(glam::Vec3::from(centre).as_dvec3()) - self.eye;
        (p.dot(self.forward), f64::from(radius) * self.scale)
    }
    /// Whether every triangle of `cluster` faces away from the view
    /// (fill_cone.rs), so the fill pipeline would drop them all.
    fn faces_away(&self, cluster: &FillCluster) -> bool {
        self.faces(cluster, 1.)
    }
    /// Whether every triangle of `cluster` faces the view: none of its
    /// clusters need testing.
    fn faces_toward(&self, cluster: &FillCluster) -> bool {
        self.faces(cluster, -1.)
    }
    /// `faces_away` with the cone's axis times `sign`.
    fn faces(&self, cluster: &FillCluster, sign: f64) -> bool {
        let axis = self
            .m
            .transform_vector3(glam::Vec3::from(cluster.cone.axis).as_dvec3())
            * (sign / self.scale);
        let centre = self
            .m
            .transform_point3(glam::Vec3::from(cluster.centre).as_dvec3());
        let eye = self.perspective.then_some(self.eye);
        let radius = f64::from(cluster.radius) * self.scale;
        cluster
            .cone
            .faces_away(axis, centre, radius, eye, self.forward)
    }
    /// Wholly past one side of the view, with room for a wire's width.
    pub fn out_of_view(&self, centre: [f32; 3], radius: f32) -> bool {
        self.sides(centre, radius) == Sides::Out
    }
    /// Where the sphere lies against the view's sides.
    fn sides(&self, centre: [f32; 3], radius: f32) -> Sides {
        let p = self.m.transform_point3(glam::Vec3::from(centre).as_dvec3()) - self.eye;
        let radius = f64::from(radius) * self.scale;
        let (x, y, z) = (
            p.dot(self.right) * self.sx,
            p.dot(self.up) * self.sy,
            p.dot(self.forward),
        );
        let reach = radius * self.sx.max(self.sy) * 1.1;
        let limit = if self.perspective { z } else { 1. } * 1.05;
        if x.abs() - reach > limit
            || y.abs() - reach > limit
            || (self.perspective && z + radius < self.near * 0.5)
        {
            Sides::Out
        } else if x.abs() + reach < limit
            && y.abs() + reach < limit
            && (!self.perspective || z - radius > self.near)
        {
            Sides::In
        } else {
            Sides::Across
        }
    }
}

/// A sphere against a view's sides (`ViewTest::sides`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Sides {
    Out,
    In,
    Across,
}

/// Fill corners (by corner number, three a triangle) in one `FillCull`
/// cluster: small enough that a cluster of polygons stored in rows (as
/// scans and many files are) is still a small patch, so zooming in on part
/// of a giant mesh leaves most of it out.
pub const FILL_CLUSTER: usize = 3 * 64;
/// Clusters in one group: a view tests a group's sphere first and only
/// tests its clusters when the group crosses a side of the view, so a
/// 13M-polygon part is a few thousand tests a frame, not 200,000.
pub const FILL_GROUP: usize = 64;

/// A big mesh's fill in clusters of `FILL_CLUSTER` consecutive corners
/// (by corner number, so the same whether the fill is stored plainly or
/// indexed), each with a sphere round its corners: a view draws only the
/// clusters it can see. Before this a 13M-polygon part sent every
/// triangle to the graphics card however close the view was zoomed in
/// (2026-12-04).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FillCull {
    pub clusters: Vec<FillCluster>,
    /// Spheres round each `FILL_GROUP` clusters.
    pub groups: Vec<FillCluster>,
    /// The fill's corners.
    pub corners: u32,
}
/// `FILL_CLUSTER` consecutive corners of a mesh's fill.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FillCluster {
    /// A sphere round the corners, in the geometry's own space.
    pub centre: [f32; 3],
    pub radius: f32,
    /// Which way its triangles face (O8): a view they all face away from
    /// leaves the cluster out.
    pub cone: Cone,
}
impl FillCull {
    /// The corner-number ranges a view through `camera` draws of a fill
    /// drawn through `placement`, neighbours joined; `None` to draw it all.
    /// `backs`: clusters facing wholly away are left out too (only where
    /// the fill pipeline drops triangles facing away, and nothing moves
    /// corners on the card).
    pub fn visible(
        &self,
        camera: &[f32; 24],
        placement: glam::Mat4,
        backs: bool,
    ) -> Option<Vec<std::ops::Range<u32>>> {
        let view = ViewTest::new(camera, placement)?;
        // Runs of clusters drawn, in clusters.
        let mut runs: Vec<std::ops::Range<usize>> = Vec::new();
        let mut draw = |clusters: std::ops::Range<usize>| match runs.last_mut() {
            Some(last) if last.end == clusters.start => last.end = clusters.end,
            _ => runs.push(clusters),
        };
        for (g, group) in self.groups.iter().enumerate() {
            let first = g * FILL_GROUP;
            let clusters = first..(first + FILL_GROUP).min(self.clusters.len());
            let sides = view.sides(group.centre, group.radius);
            if sides == Sides::Out || (backs && view.faces_away(group)) {
                continue;
            }
            // A group not wholly facing the view: each cluster's cone.
            let facing = backs && !view.faces_toward(group);
            if sides == Sides::In && !facing {
                draw(clusters);
                continue;
            }
            for c in clusters {
                let cluster = &self.clusters[c];
                let out =
                    sides == Sides::Across && view.out_of_view(cluster.centre, cluster.radius);
                if !out && !(facing && view.faces_away(cluster)) {
                    draw(c..c + 1);
                }
            }
        }
        join_fill_runs(&mut runs);
        let corner = |c: usize| ((c * FILL_CLUSTER) as u32).min(self.corners);
        Some(
            runs.into_iter()
                .map(|r| corner(r.start)..corner(r.end))
                .collect(),
        )
    }
}

/// Clusters left out between two runs of a fill that are drawn anyway, so
/// the two go in one draw call: a call costs the processor about what the
/// card spends on a thousand triangles, and leaving clusters facing away
/// out one by one turned a 47-million-triangle scene's fill into 34,000
/// calls a frame that saved the card nothing (2026-12-05). 32 clusters are
/// about 2,000 triangles.
const FILL_JOIN: usize = 32;
/// The most draw calls one mesh's fill takes in a view: past it, runs
/// further apart are joined too.
const FILL_RUNS_MOST: usize = 64;

/// Joins runs of drawn clusters that lie close together (`FILL_JOIN`),
/// and any further apart until at most `FILL_RUNS_MOST` are left.
pub(crate) fn join_fill_runs(runs: &mut Vec<std::ops::Range<usize>>) {
    let mut gap = FILL_JOIN;
    loop {
        let mut joined: Vec<std::ops::Range<usize>> = Vec::with_capacity(runs.len());
        for run in runs.drain(..) {
            match joined.last_mut() {
                Some(last) if run.start - last.end <= gap => last.end = run.end,
                _ => joined.push(run),
            }
        }
        *runs = joined;
        if runs.len() <= FILL_RUNS_MOST {
            return;
        }
        gap *= 2;
    }
}

impl FillCull {
    /// The clusters of `geometry`'s fill as it is kept, plain or indexed,
    /// worked out on every core: each cluster is `FILL_CLUSTER` corner
    /// numbers whatever they name, so one never waits for another. The
    /// same clusters `FillClusters` makes of the corners in order.
    fn of(geometry: &ItemGeometry) -> Self {
        use rayon::prelude::*;
        let (fill, indices, pieces) = (&geometry.fill, &geometry.indices, &geometry.index_pieces);
        let corners = if indices.is_empty() {
            fill.len()
        } else {
            indices.len()
        };
        // Corner number `n`'s position (an indexed fill's numbers count
        // from their piece's first corner).
        let position = |n: usize| -> [f32; 3] {
            if indices.is_empty() {
                return fill[n].position;
            }
            let piece = &pieces[pieces.partition_point(|p| p.indices.end as usize <= n)];
            fill[(piece.corners.start + indices[n]) as usize].position
        };
        let clusters: Vec<FillCluster> = (0..corners.div_ceil(FILL_CLUSTER))
            .into_par_iter()
            .map(|k| {
                let mut one = FillClusters::default();
                for n in k * FILL_CLUSTER..((k + 1) * FILL_CLUSTER).min(corners) {
                    one.corner(position(n));
                }
                one.close();
                one.done.clusters[0]
            })
            .collect();
        let measured = FillClusters {
            done: FillCull {
                clusters,
                groups: Vec::new(),
                corners: corners as u32,
            },
            ..Default::default()
        };
        measured.finish()
    }
}

/// `FillCull` worked out as a fill's corners arrive in order (a build on
/// one core; a parallel build measures its clusters on every core,
/// `FillCull::of`).
#[derive(Default)]
struct FillClusters {
    done: FillCull,
    lo: glam::Vec3,
    hi: glam::Vec3,
    /// Corners in the cluster being measured.
    open: usize,
    /// Its triangles' normals so far (fill_cone.rs).
    normals: Vec<glam::Vec3>,
    /// The corners of a triangle not yet whole.
    triangle: Vec<[f32; 3]>,
}
impl FillClusters {
    fn add(&mut self, fill: &[WorldVertex]) {
        for corner in fill {
            self.corner(corner.position);
            if self.open == FILL_CLUSTER {
                self.close();
            }
        }
        self.done.corners += fill.len() as u32;
    }
    /// The next corner of the cluster being measured.
    fn corner(&mut self, position: [f32; 3]) {
        let p = glam::Vec3::from(position);
        if self.open == 0 {
            (self.lo, self.hi) = (p, p);
        } else {
            (self.lo, self.hi) = (self.lo.min(p), self.hi.max(p));
        }
        self.open += 1;
        self.triangle.push(position);
        if let [a, b, c] = self.triangle[..] {
            self.normals.extend(fill_cone::normal(a, b, c));
            self.triangle.clear();
        }
    }
    fn close(&mut self) {
        let centre = (self.lo + self.hi) * 0.5;
        self.done.clusters.push(FillCluster {
            centre: centre.into(),
            radius: (self.hi - centre).length(),
            cone: Cone::round(&self.normals),
        });
        self.normals.clear();
        self.open = 0;
    }
    fn finish(mut self) -> FillCull {
        if self.open > 0 {
            self.close();
        }
        self.done.groups = (self.done.clusters.chunks(FILL_GROUP))
            .map(fill_group)
            .collect();
        self.done
    }
}

/// The sphere and cone round a group of fill clusters (`FillCull::groups`).
fn fill_group(group: &[FillCluster]) -> FillCluster {
    let lo = group.iter().fold(glam::Vec3::INFINITY, |lo, c| {
        lo.min(glam::Vec3::from(c.centre) - c.radius)
    });
    let hi = group.iter().fold(glam::Vec3::NEG_INFINITY, |hi, c| {
        hi.max(glam::Vec3::from(c.centre) + c.radius)
    });
    let centre = (lo + hi) * 0.5;
    let radius = group.iter().fold(0f32, |r, c| {
        r.max((glam::Vec3::from(c.centre) - centre).length() + c.radius)
    });
    let cones: Vec<Cone> = group.iter().map(|c| c.cone).collect();
    FillCluster {
        centre: centre.into(),
        radius,
        cone: Cone::round_cones(&cones),
    }
}

impl FillCull {
    /// After an edit rewrote the corners in `ranges` of `fill` (plain
    /// triangles): measures the clusters they fall in, and those
    /// clusters' groups, again, so the fill stays culled as a fresh
    /// build's would be. False when the clusters aren't this fill's.
    fn remeasure(&mut self, fill: &[WorldVertex], ranges: &[std::ops::Range<usize>]) -> bool {
        if self.corners as usize != fill.len() {
            return false;
        }
        let touched = clusters_of(ranges, FILL_CLUSTER);
        for &c in &touched {
            let mut one = FillClusters::default();
            for corner in &fill[c * FILL_CLUSTER..((c + 1) * FILL_CLUSTER).min(fill.len())] {
                one.corner(corner.position);
            }
            one.close();
            self.clusters[c] = one.done.clusters[0];
        }
        let mut groups: Vec<usize> = touched.iter().map(|c| c / FILL_GROUP).collect();
        groups.dedup();
        for g in groups {
            let end = ((g + 1) * FILL_GROUP).min(self.clusters.len());
            self.groups[g] = fill_group(&self.clusters[g * FILL_GROUP..end]);
        }
        true
    }
}

/// An item's Subdivision polygons as patches (docs/SUBD_GPU_DESIGN.md):
/// the controls, each cage polygon's look, and the placement the patches
/// are drawn at (they stay in the item's own space).
#[derive(Debug, Clone)]
pub struct PatchDraw {
    pub net: Arc<operandi_core::subdivision::patches::PatchNet>,
    /// Per cage polygon: fill colour, vertex-map colour (alpha 0 when
    /// highlighted, as `marked`), flags (`PATCH_HIDDEN`, `PATCH_FACETED`),
    /// material program instance (0: none).
    /// Then the HT-5/HT-6 tints (`Tint`), the polygon's average weight.
    pub looks: Vec<[u32; PATCH_LOOK]>,
    /// Per patch (cage corner), the UVs its polygon's material program
    /// reads: a 3 × 3 grid (u, v pairs, `[a * 3 + b]` as
    /// `PatchNet::grid`) sampled like the positions. Smoothed with the
    /// surface (SUV-01..06) unless Linear UVs is on, in which case
    /// bilinear over the corner, its sides' middles and the polygon's
    /// middle (SDV-15). `None` when no patch polygon has a program.
    pub uvs: Option<Arc<Vec<[f32; PATCH_UV]>>>,
    /// The smoothed UV grids `uvs` was written from, per UV map, kept
    /// while the map and the polygons stay the same (`SmoothedUvs`), so a
    /// selection change doesn't smooth the whole map again.
    pub smoothed: Vec<SmoothedUvs>,
    /// The plain wire colour.
    pub wire: Color32,
}
/// f32s per patch in `PatchDraw::uvs`: nine (u, v) pairs.
pub const PATCH_UV: usize = 18;

/// One UV map's smoothed patch grids and what they were made from.
#[derive(Debug, Clone)]
pub struct SmoothedUvs {
    map: String,
    uv_maps:
        operandi_core::Shared<std::collections::BTreeMap<String, Vec<Vec<Option<glam::DVec2>>>>>,
    faces: operandi_core::Shared<Vec<operandi_core::Face>>,
    representations: Vec<operandi_core::PolygonRepresentation>,
    settings: (bool, operandi_core::subdivision::BoundaryRule),
    grids: Arc<operandi_core::subdivision::PatchUvGrids>,
}

/// A patch polygon's UVs: its corners', and the map they come from when
/// the surface smooths them (SUV-01; `None`: corners only).
struct PatchUv {
    corners: Vec<[f32; 2]>,
    map: Option<String>,
}

/// The mesh's first UV map in list order (VMO-05).
fn first_uv_rows(m: &Mesh) -> Option<&Vec<Vec<Option<glam::DVec2>>>> {
    operandi_core::vertex_map_order::first_uv_map_name(m).and_then(|n| m.uv_maps.get(n))
}

/// The UV map `uv_rows` reads for polygon `f`, when it is a named one.
fn uv_map_name<'m>(program: Option<&Instance>, m: &'m Mesh, f: usize) -> Option<&'m str> {
    let p = program?;
    match &p.uv_map {
        Some(name) if name == operandi_core::texture_locator::IMPLICIT_UV_MAP => None,
        Some(name) => m.uv_maps.get_key_value(name).map(|(k, _)| k.as_str()),
        None if m.faces[f].uv.is_some() => None,
        // VMO-05: the first map in list order.
        None => operandi_core::vertex_map_order::first_uv_map_name(m),
    }
}

/// Write `entries` into `uvs` (per patch grids): smoothed from the map
/// when the item's surface smooths UVs (SUV-01; grids kept in `smoothed`
/// while still good), else bilinear over the corners (SDV-15, Linear
/// UVs, and polygons with their own UVs).
fn write_patch_uvs(
    item: &Item,
    net: &operandi_core::subdivision::patches::PatchNet,
    entries: Vec<(usize, PatchUv)>,
    smoothed: &mut Vec<SmoothedUvs>,
    uvs: &mut [[f32; PATCH_UV]],
) {
    let settings = item.subdivision.clone().unwrap_or_default();
    for (f, uv) in entries {
        let block = net.blocks[f].clone();
        let grids = uv
            .map
            .filter(|_| !settings.linear_uvs)
            .and_then(|name| smoothed_grids(item, net, &settings, &name, smoothed));
        for (k, p) in block.enumerate() {
            let grid = grids.as_ref().and_then(|g| g.at(f, k));
            uvs[p as usize] = match grid {
                Some(grid) => std::array::from_fn(|i| grid[i / 2][i % 2]),
                None => bilinear_patch_uvs(&uv.corners, k),
            };
        }
    }
}

/// Map `name`'s smoothed grids for `item`, from `smoothed` when it still
/// matches (same map data, polygons, kinds and UV settings), else made
/// now and kept there.
fn smoothed_grids(
    item: &Item,
    net: &operandi_core::subdivision::patches::PatchNet,
    settings: &operandi_core::subdivision::SubdivisionSettings,
    name: &str,
    smoothed: &mut Vec<SmoothedUvs>,
) -> Option<Arc<operandi_core::subdivision::PatchUvGrids>> {
    use operandi_core::Shared;
    use operandi_core::subdivision::patches::Scheme;
    let mesh = &item.mesh;
    let key = (settings.linear_uvs, settings.uv_boundary_rule);
    if let Some(s) = smoothed.iter().find(|s| {
        s.map == name
            && Shared::same(&s.uv_maps, &mesh.uv_maps)
            && Shared::same(&s.faces, &mesh.faces)
            && s.settings == key
            && s.representations == mesh.attributes.representations
    }) {
        return Some(s.grids.clone());
    }
    let rows = mesh.uv_maps.get(name)?;
    let scheme = if net.polygonal() {
        Scheme::Polygonal
    } else {
        Scheme::Curved
    };
    let grids = Arc::new(operandi_core::subdivision::patch_uv_grids(
        mesh, rows, scheme, settings,
    ));
    smoothed.retain(|s| s.map != name);
    smoothed.push(SmoothedUvs {
        map: name.to_owned(),
        uv_maps: mesh.uv_maps.clone(),
        faces: mesh.faces.clone(),
        representations: mesh.attributes.representations.clone(),
        settings: key,
        grids: grids.clone(),
    });
    Some(grids)
}

/// SDV-15: corner `k`'s patch grid, bilinear over the corner's UV, its
/// sides' middles and the polygon's middle.
fn bilinear_patch_uvs(corners: &[[f32; 2]], k: usize) -> [f32; PATCH_UV] {
    let v = |c: [f32; 2]| glam::Vec2::from_array(c);
    let n = corners.len();
    let here = v(corners[k]);
    let next = v(corners[(k + 1) % n]);
    let prev = v(corners[(k + n - 1) % n]);
    let middle = corners.iter().map(|&c| v(c)).sum::<glam::Vec2>() / n as f32;
    let (q1, q3) = ((here + next) * 0.5, (prev + here) * 0.5);
    let at = |u: f32, w: f32| {
        here * (1.0 - u) * (1.0 - w) + q1 * u * (1.0 - w) + middle * u * w + q3 * (1.0 - u) * w
    };
    let mut out = [0.0; PATCH_UV];
    for g in 0..9 {
        let uv = at((g / 3) as f32 * 0.5, (g % 3) as f32 * 0.5);
        out[2 * g] = uv.x;
        out[2 * g + 1] = uv.y;
    }
    out
}

/// `PatchDraw::looks` flags.
pub const PATCH_HIDDEN: u32 = 1;
/// u32s per cage polygon in `PatchDraw::looks`.
pub const PATCH_LOOK: usize = 6;
pub const PATCH_FACETED: u32 = 2;

/// A mesh's patches counted before they are built (`Resident::weight`):
/// the patches, their level, and whether they are Catmull-Clark ones.
type PatchCount = (u64, u8, bool);
/// The mesh `PatchCount` is of: its stamp and the two display levels
/// counted at.
type PatchCounted = (u64, (u8, u8));
/// The most meshes `Resident::weight` remembers the patch counts of
/// before it starts over (each edit of a mesh is a new stamp).
const PATCH_COUNTS: usize = 1 << 16;

/// What an item drawing shared patches adds of its own, in the memory
/// watch's triangles (`Resident::weight`): a look per cage polygon here
/// and on the card (about 50 bytes of a stored triangle's 600), and its
/// placement and bindings.
fn own_weight(item: &Item) -> u64 {
    polygons(item) as u64 / 12 + 2
}

/// What `Resident` gives for an item: its geometry, the geometry's
/// generation, the blocks changed since the generation before (an edit
/// patched in place), and the matrix to draw the geometry through.
pub type Drawn = (Arc<ItemGeometry>, u64, Option<Patch>, glam::Mat4);

/// What changed since the last upload: the item's blocks to rewrite on the
/// graphics card, if it still holds generation `from`.
#[derive(Debug, Clone)]
pub struct Patch {
    pub from: u64,
    pub fill: Vec<std::ops::Range<usize>>,
    pub edges: Vec<std::ops::Range<usize>>,
    /// The selection highlight was rebuilt (else it is as uploaded,
    /// apart from `highlight_ranges`).
    pub highlight: bool,
    /// Blocks of the highlight rewritten in place (when not rebuilt).
    pub highlight_ranges: Vec<std::ops::Range<usize>>,
    /// What the edit did to the wire's never-fading strokes, when the
    /// wire kept its clusters (`ItemGeometry::wire` is still there).
    pub features: WireFeatures,
}

/// A mesh in a cache key, equal only to the same allocation: comparing a
/// million points every frame to find a drag's copy different costs more
/// than the patch that follows, which diffs the points once anyway (and
/// patches nothing when an equal copy turns up).
#[derive(Clone)]
struct MeshRef(Shared<Mesh>);
impl PartialEq for MeshRef {
    fn eq(&self, other: &Self) -> bool {
        Shared::same(&self.0, &other.0)
    }
}
impl std::ops::Deref for MeshRef {
    type Target = Mesh;
    fn deref(&self) -> &Mesh {
        &self.0
    }
}
impl From<Shared<Mesh>> for MeshRef {
    fn from(mesh: Shared<Mesh>) -> Self {
        Self(mesh)
    }
}

/// The mesh in an item's geometry key. An editable mesh: its open
/// allocation (`MeshRef`), which edits patch against. A Static Mesh
/// (static_mesh.rs, HS-11), held packed: only its slot's stamp, as
/// `MeshSlot::cache_id` gives it. Nobody edits one, so nothing patches
/// against it, and holding the open copy here kept that copy alive for
/// as long as the item was drawn: the packed store saved nothing, and a
/// view of the mesh opened it again every frame.
#[derive(Clone, PartialEq)]
enum KeyMesh {
    Open(MeshRef),
    Packed(usize),
}
impl KeyMesh {
    fn of(item: &Item) -> Self {
        if item.mesh.has_packed() {
            Self::Packed(item.mesh.cache_id())
        } else {
            Self::Open(MeshRef(item.mesh.shared().clone()))
        }
    }
    /// The open mesh an edit is patched against, for an editable mesh.
    fn open(&self) -> Option<&Shared<Mesh>> {
        match self {
            Self::Open(mesh) => Some(&mesh.0),
            Self::Packed(_) => None,
        }
    }
    /// `MeshSlot::cache_id` of the mesh the key was made from.
    fn cache_id(&self) -> usize {
        match self {
            Self::Open(mesh) => mesh.0.addr(),
            Self::Packed(id) => *id,
        }
    }
}

/// An item's polygon count, without opening a Static Mesh's packed form.
fn polygons(item: &Item) -> usize {
    item.mesh.polygon_count()
}

/// Selected polygons built into an item's geometry: whole item, polygons,
/// their symmetry half. The sets are shared, so a frame that changed
/// neither hands over the same ones and the key compares them by pointer
/// (a Select All on a 13M-polygon mesh is otherwise 13M comparisons a
/// frame; `Arc`'s `==` tries the pointer first).
pub(crate) type Picked = (bool, PickedSet, PickedSet);
pub(crate) type PickedSet = Arc<BTreeSet<u32>>;

/// One item's selected polygons as last handed to `picked_set`: the list
/// they were built from, the set, and the frame that last asked.
struct PickedMemo {
    from: Vec<u32>,
    set: PickedSet,
    pass: Option<u64>,
}

/// What an item's geometry depends on; equal keys reuse the geometry.
#[derive(Clone, PartialEq)]
struct Key {
    /// Only an edited mesh below the usual compact-wire threshold can
    /// change wire format solely because the driver changed its budget.
    budget_wire: bool,
    mesh: KeyMesh,
    selected: Option<Picked>,
    subdivision: Option<operandi_core::subdivision::SubdivisionSettings>,
    /// The default material's smoothing (SS-01): corner normals depend on it.
    smoothing: SmoothingSettings,
    /// The viewport colours (theme::viewport_generation): a Preferences
    /// change of one rebuilds the colours baked into the geometry.
    palette: u64,
    /// The scene's material colors and flat materials.
    materials: LooksRef,
    /// Locked and hidden geometry, and whether locked shows (LCK-23/25):
    /// a change rebuilds. Empty for most items, so cheap to compare.
    elements: operandi_core::ElementState,
    show_locked: bool,
    /// Subdivision polygons drawn as patches.
    patched: bool,
    /// HT-5/HT-6: what the tints show.
    tints: Tints,
}

/// What the viewport takes from the scene's shader tree (shader_eval.rs):
/// each polygon's colour is the tree folded for its item, material tag and
/// part, the same way renders fold it, then Diffuse Color × Diffuse Amount
/// worked out on the CPU (images stand in as their average colour until
/// the viewport draws image maps). Polygons whose colour comes out at the
/// tree's defaults keep the theme's plain fill colour, so a scene without
/// materials looks as it always did. Smoothing still comes from the stored
/// materials, as it does in renders.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MaterialLooks {
    solid: Option<Color32>,
    diffuse: std::collections::BTreeMap<String, diffuse::Diffuse>,
    /// `None`: an untouched tree and no stored materials, plain fill
    /// everywhere without folding anything.
    tree: Option<operandi_core::shader_tree::ShaderTree>,
    /// The same tree with texture layers disabled, shared by all views.
    untextured_tree: Option<operandi_core::shader_tree::ShaderTree>,
    /// The tree was never edited (`Scene::stored_materials_tree`): a tag
    /// with no stored material keeps the plain fill, as renders give it
    /// default values.
    mapped: bool,
    stored: BTreeSet<String>,
    flat: BTreeSet<String>,
    /// Defer Smoothing During Interaction: every polygon shades flat while
    /// a drag changes the mesh; smoothing comes back on the mouse-up.
    pub all_flat: bool,
    /// Item → parent, for item-group masks.
    parents: std::collections::BTreeMap<u64, u64>,
    /// Image id → its pixels and average linear colour (`None`: not
    /// readable).
    images: std::collections::BTreeMap<u64, Option<Arc<ImageData>>>,
    /// The scene's Texture Locators. The viewport shows an image's average,
    /// so only the projection type matters (a Solid image covers nothing);
    /// placement isn't drawn (provisional).
    locators: Vec<operandi_core::texture_locator::LocatorFrame>,
    /// Per mesh item, its placed Texture Locators, taking the item's own
    /// points and normals: procedural layers are evaluated at the mesh's
    /// points (stage 5; coarse on low-poly meshes).
    frames: std::collections::BTreeMap<u64, Vec<operandi_core::texture_locator::LocatorFrame>>,
    /// Polygon contexts whose colour reads images, as programs the fill
    /// shader runs per pixel; filled in as polygons ask (derived data, so
    /// equal looks compare equal whatever it holds).
    programs: Arc<ProgramTable>,
    /// Per mesh item, where a graph layer's Generated and world coordinates
    /// come from (MaterialX stage 5, `graph_view`).
    graph_spaces: std::collections::BTreeMap<u64, operandi_core::graph_view::GraphSpace>,
    /// Graph pictures by path, as their ids in `images`.
    graph_images: std::collections::BTreeMap<String, u64>,
    /// Graphs flattened per layer settings (derived data, like `programs`).
    graph_flats: Arc<GraphFlats>,
    /// The selection sets the tree's groups mask by (G-01), sorted. A
    /// polygon's context names the ones it is in as a bit mask over this
    /// list (`SetMask`), so polygons in no masked set share one look.
    set_names: Vec<String>,
}
/// Which of `MaterialLooks::set_names` a polygon is in, one bit each.
/// Sets past the 64th masked name are not told apart (provisional; a tree
/// masking by that many selection sets is not expected).
pub type SetMask = u64;
/// The colour a polygon context folds to, or `None` for the plain fill.
type Looked = Option<Color32>;

/// Flattened node graphs by graph id and exposed values, so folding a
/// polygon context doesn't flatten (or translate a MaterialX graph) again.
#[derive(Default)]
pub struct GraphFlats(
    std::sync::Mutex<HashMap<String, Option<Arc<operandi_core::node_graph::FlatGraph>>>>,
);
impl std::fmt::Debug for GraphFlats {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "GraphFlats")
    }
}
impl PartialEq for GraphFlats {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}
fn untextured_tree(
    tree: &operandi_core::shader_tree::ShaderTree,
) -> Option<operandi_core::shader_tree::ShaderTree> {
    use operandi_core::shader_tree::NodeKind;
    if !tree
        .nodes
        .iter()
        .any(|n| matches!(n.kind, NodeKind::Texture(_) | NodeKind::NodeMaterial(_)))
    {
        return None;
    }
    let mut tree = tree.clone();
    for node in &mut tree.nodes {
        if matches!(node.kind, NodeKind::Texture(_)) {
            node.layer.enable = false;
        }
    }
    Some(tree)
}

impl MaterialLooks {
    /// The looks of `scene`; images count as unreadable. The viewport uses
    /// `Resident::sync_materials`, which also averages image files.
    #[cfg(test)]
    pub fn of(scene: &operandi_core::Scene) -> Self {
        Self::with_images(scene, |_| None)
    }
    pub fn with_images(
        scene: &operandi_core::Scene,
        mut image: impl FnMut(&operandi_core::backdrop::SceneImage) -> Option<Arc<ImageData>>,
    ) -> Self {
        let mut looks = Self::default();
        for (name, m) in &scene.materials {
            looks.stored.insert(name.clone());
            if !m.smoothing {
                looks.flat.insert(name.clone());
            }
        }
        let untouched = scene.shader_tree.is_default();
        if untouched && scene.materials.is_empty() {
            return looks;
        }
        looks.tree = Some(match scene.stored_materials_tree() {
            Ok(Some(tree)) => {
                looks.mapped = true;
                tree
            }
            // The Library left out, references resolved (layer menu §4).
            _ => scene.shader_tree.resolved().into_owned(),
        });
        looks.mapped &= untouched;
        looks.untextured_tree = looks.tree.as_ref().and_then(untextured_tree);
        looks.set_names = looks
            .tree
            .as_ref()
            .map(masked_set_names)
            .unwrap_or_default();
        looks.parents = scene
            .items
            .iter()
            .filter_map(|i| Some((i.id, i.parent?)))
            .collect();
        looks.images = scene.images.iter().map(|i| (i.id, image(i))).collect();
        // Graph layers (MaterialX stage 5): their pictures, and each mesh's
        // Generated and world coordinates.
        if let Some(tree) = looks
            .tree
            .as_ref()
            .filter(|t| !t.node_graphs.graphs.is_empty())
        {
            for path in operandi_core::graph_view::image_paths(tree) {
                let id = operandi_core::graph_view::image_id(&path);
                let picture = operandi_core::backdrop::SceneImage {
                    id,
                    name: path.clone(),
                    path: path.clone(),
                    width: 0,
                    height: 0,
                    colorspace: Default::default(),
                };
                looks.images.insert(id, image(&picture));
                looks.graph_images.insert(path, id);
            }
            looks.graph_spaces = scene
                .items
                .iter()
                .filter(|i| i.is_mesh())
                .filter_map(|i| {
                    let (lo, hi) = i.mesh.bounds()?;
                    let world = scene.world_matrix(i.id).ok()?;
                    Some((i.id, graph_space(lo, hi, world)))
                })
                .collect();
        }
        // Procedural layers and image maps are evaluated at the mesh's own
        // points (patterns per corner, images per pixel on the GPU).
        let placed = scene.shader_tree.nodes.iter().any(|n| {
            matches!(&n.kind, operandi_core::shader_tree::NodeKind::Texture(t)
                if matches!(t.source, operandi_core::shader_tree::TextureSource::Procedural(_)
                    | operandi_core::shader_tree::TextureSource::ImageMap { .. }))
        });
        if placed {
            // In each item's own space, so moving an item needs no new
            // colours (World Coordinates off follows the item anyway).
            looks.frames = scene
                .items
                .iter()
                .filter(|i| i.is_mesh())
                .filter_map(|i| {
                    let world = scene.world_matrix(i.id).ok()?;
                    let normal_world = glam::DMat3::from_mat4(world).inverse().transpose();
                    let frames = scene
                        .locator_frames(i.id)
                        .into_iter()
                        .map(|mut f| {
                            f.world_to_locator *= world;
                            f.world_to_box *= world;
                            f.normal_to_locator *= normal_world;
                            f.normal_to_space *= normal_world;
                            f
                        })
                        .collect();
                    Some((i.id, frames))
                })
                .collect();
        }
        looks.locators = locator_settings(scene)
            .into_iter()
            .map(|(id, settings, _)| (id, settings))
            .map(|(id, settings)| {
                operandi_core::texture_locator::LocatorFrame::unplaced(id, settings)
            })
            .collect();
        looks
    }
    fn key(tag: &str) -> &str {
        if operandi_core::material::is_default_name(tag) {
            operandi_core::material::DEFAULT_MATERIAL
        } else {
            tag
        }
    }
    /// The colour of a polygon context whose surface carries a procedural
    /// pattern, as an expression to evaluate at each mesh point; `None` for
    /// the flat colour of `look`.
    fn pattern(
        &self,
        item: u64,
        material: &str,
        part: Option<&str>,
        sets: SetMask,
    ) -> Option<operandi_core::shader_eval::Expr> {
        let (base, textures) = self.base(item, material, part, sets)?;
        (textures && base.varies_by_pattern()).then_some(base)
    }
    /// A polygon context's Diffuse Color × Amount, and whether the winning
    /// shader shows textures in the viewport.
    fn base(
        &self,
        item: u64,
        material: &str,
        part: Option<&str>,
        sets: SetMask,
    ) -> Option<(operandi_core::shader_eval::Expr, bool)> {
        let surface = self.surface(item, material, part, sets)?;
        Some(Self::base_of(&surface))
    }
    fn base_of(
        surface: &operandi_core::shader_eval::Surface,
    ) -> (operandi_core::shader_eval::Expr, bool) {
        use operandi_core::shader_eval::{Ch, Expr};
        let base = Expr::times(
            surface.get(Ch::DiffuseColor).clone(),
            surface.get(Ch::DiffuseAmount).clone(),
        );
        (base, surface.shader.gl_display)
    }
    /// The tree folded for one polygon context, `None` for the plain fill.
    fn surface(
        &self,
        item: u64,
        material: &str,
        part: Option<&str>,
        sets: SetMask,
    ) -> Option<operandi_core::shader_eval::Surface> {
        self.surface_in(self.tree.as_ref()?, item, material, part, sets)
    }

    fn surface_in(
        &self,
        tree: &operandi_core::shader_tree::ShaderTree,
        item: u64,
        material: &str,
        part: Option<&str>,
        sets: SetMask,
    ) -> Option<operandi_core::shader_eval::Surface> {
        if self.mapped
            && !operandi_core::material::is_default_name(material)
            && !self.stored.contains(material)
        {
            return None;
        }
        let mut ancestors = Vec::new();
        let mut at = self.parents.get(&item);
        while let Some(&id) = at {
            if ancestors.contains(&id) {
                break;
            }
            ancestors.push(id);
            at = self.parents.get(&id);
        }
        // The masked selection sets this polygon is in (G-01), as renders
        // fold them (#264).
        let sets: Vec<&str> = self.set_names_in(sets).collect();
        let surface = tree.evaluate_for_viewport(&operandi_core::shader_eval::Context {
            item,
            ancestors: &ancestors,
            material,
            part,
            sets: &sets,
            locators: self.frames.get(&item).unwrap_or(&self.locators),
        });
        Some(self.with_graph(tree, surface, item))
    }
    /// A surface with its Node Material drawn from the graph's nodes
    /// (MaterialX stage 5), or as NM-40's stand-in colour when the graph's
    /// surface can't be drawn.
    fn with_graph(
        &self,
        tree: &operandi_core::shader_tree::ShaderTree,
        surface: operandi_core::shader_eval::Surface,
        item: u64,
    ) -> operandi_core::shader_eval::Surface {
        use operandi_core::graph_view;
        let Some(n) = surface.node.clone() else {
            return surface;
        };
        let (exposed, drivers) = graph_view::exposed(&n);
        let key = format!("{}|{:?}|{:?}", n.graph, exposed.values, exposed.drivers);
        let flat = {
            let mut flats = self.graph_flats.0.lock().unwrap_or_else(|e| e.into_inner());
            flats
                .entry(key)
                .or_insert_with(|| {
                    let g = tree.node_graphs.get(n.graph)?;
                    g.flatten(&exposed).ok().map(Arc::new)
                })
                .clone()
        };
        let space = self.graph_spaces.get(&item).cloned().unwrap_or_default();
        let view = flat.and_then(|f| {
            graph_view::surface(&f, &drivers, &space, &mut |path| {
                self.graph_images.get(path).copied()
            })
        });
        match view {
            Some(v) => graph_view::apply(surface, &n.coverage, &v),
            None => node_stand_in(tree, surface),
        }
    }
    /// The Advanced style's principled values for a folded surface (images
    /// as their average), `None` when they are the plain fill's.
    fn principled_of(
        &self,
        surface: &operandi_core::shader_eval::Surface,
        textures: bool,
        plain: bool,
    ) -> Option<operandi_core::blender_principled::Params> {
        use operandi_core::blender_principled::Params;
        use operandi_core::shader_eval::Ch;
        use operandi_core::shader_tree::ShadingModel;
        // The other styles draw Diffuse Color × Amount; the renderer's base
        // colour is Diffuse Color alone, except in Physically Based. A
        // textured Amount can't be taken back out, so it stays in
        // (provisional, VM-Q01). A polygon drawn in the plain fill shows
        // the theme's colour, not the material's, so keeps it as it is.
        let amount = surface.get(Ch::DiffuseAmount).constant();
        let base_scale = match (surface.shading_model, amount) {
            _ if plain => 1.,
            (ShadingModel::PhysicallyBased, _) => 1.,
            (_, Some([a, ..])) if a > 1e-4 => 1. / a,
            _ => 1.,
        };
        let params = Params::of(&surface.principled(), base_scale, &|e| {
            e.eval(&|id, _| self.image_average(id, textures))
        });
        (params != Params::default()).then_some(params)
    }
    /// The colour a value folds to at one point (images as their average),
    /// `None` when it is the plain fill.
    fn colour_of(&self, value: [f64; 3]) -> Looked {
        let plain = plain_base();
        if (0..3).all(|i| (value[i] - plain[i]).abs() < 1e-6) {
            return None;
        }
        let [r, g, b] = value.map(|c| c.clamp(0., 1.) as f32);
        // Linear colour to the gamma-encoded vertex colour.
        Some(Color32::from(eframe::egui::Rgba::from_rgb(r, g, b)))
    }
    /// An image's average (mid grey when unreadable).
    fn image_average(&self, id: u64, textures: bool) -> [f64; 4] {
        match self.images.get(&id).and_then(|i| i.as_ref()?.average) {
            Some(c) if textures => c,
            Some(_) => [0.; 4],
            None => [0.5, 0.5, 0.5, if textures { 1. } else { 0. }],
        }
    }
    /// The material program drawing a polygon context per pixel: where the
    /// winning shader shows textures and the colour reads an image that
    /// the GPU can draw (`shader_wgsl::translate`). `None` keeps the
    /// vertex colour (images as their average).
    fn program(
        &self,
        item: u64,
        material: &str,
        part: Option<&str>,
        sets: SetMask,
    ) -> Option<Arc<Instance>> {
        let key = (item, material.to_owned(), part.map(str::to_owned), sets);
        if let Some(found) = self.programs.lock().contexts.get(&key) {
            return found.clone();
        }
        let made = self.make_program(item, material, part, sets);
        let mut table = self.programs.lock();
        let found = made.map(|m| table.add(m));
        // `add` may have filled image slots the translation asked for.
        table.contexts.insert(key, found.clone());
        found
    }
    /// The program drawing a context's colour per pixel (if its colour
    /// reads images) and its Advanced-style principled values (if not the
    /// plain fill's); `None` when it needs neither.
    fn make_program(
        &self,
        item: u64,
        material: &str,
        part: Option<&str>,
        sets: SetMask,
    ) -> Option<Made> {
        let surface = self.surface(item, material, part, sets)?;
        let (base, textures) = Self::base_of(&surface);
        let plain = base.constant().is_some_and(|c| self.colour_of(c).is_none());
        let params = self.principled_of(&surface, textures, plain);
        let list = if textures {
            self.list_of(&surface)
        } else {
            None
        };
        // Per pixel when the colour reads an image or the view (an
        // Incidence gradient); otherwise the CPU colour is as good.
        let program = if !textures || base.constant().is_some() {
            None
        } else {
            let table = &self.programs;
            operandi_core::shader_wgsl::translate(&base, &mut |id| table.lock().slot_of(id))
                .filter(|p| p.per_pixel())
        };
        let clear = self.clear_of(&surface, textures);
        let untextured = textures
            .then(|| self.untextured_values(item, material, part, sets))
            .flatten()
            .filter(|alternate| {
                // Keep plain geometry slim where this context sees no
                // textures, even if another material in the scene has them.
                program.is_some()
                    || base.varies_by_pattern()
                    || alternate.params != params.unwrap_or_default()
                    || alternate.clear != clear
                    || alternate.base
                        != base
                            .eval(&|id, _| self.image_average(id, true))
                            .map(|v| v.clamp(0., 1.) as f32)
            });
        let cut = if textures {
            self.cut_share(&surface)
        } else {
            0.
        };
        (program.is_some()
            || params.is_some()
            || list.is_some()
            || clear.is_some()
            || cut > 0.
            || untextured.is_some()
            || surface.viewport_curvature)
            .then_some(Made {
                program,
                params,
                untextured,
                list,
                clear,
                cut,
                curvature: surface.viewport_curvature,
            })
    }
    fn untextured_values(
        &self,
        item: u64,
        material: &str,
        part: Option<&str>,
        sets: SetMask,
    ) -> Option<Untextured> {
        let surface =
            self.surface_in(self.untextured_tree.as_ref()?, item, material, part, sets)?;
        let (base, _) = Self::base_of(&surface);
        let value = base.eval(&|_, _| [0.; 4]);
        let plain = self.colour_of(value).is_none();
        let params = self
            .principled_of(&surface, false, plain)
            .unwrap_or_default();
        Some(Untextured {
            base: value.map(|v| v.clamp(0., 1.) as f32),
            params,
            clear: self.clear_of(&surface, false),
        })
    }

    /// How much of a surface its cut-outs remove, on average (images as
    /// their average): Stencil's and an RGBA layer's cut value. Only for
    /// lighter shadows (VM-Q10): the Advanced style cuts per pixel.
    fn cut_share(&self, surface: &operandi_core::shader_eval::Surface) -> f32 {
        use operandi_core::shader_eval::{Ch, Expr};
        let mut keep = 1.;
        for ch in [Ch::Stencil, Ch::RgbaCut] {
            let v = surface.get(ch);
            if *v != Expr::scalar(0.) {
                let cut = v.eval(&|id, _| self.image_average(id, true))[0];
                keep *= 1. - cut.clamp(0., 1.);
            }
        }
        let share = (1. - keep) as f32;
        if share.is_finite() && share > CLEAR_MIN as f32 {
            share
        } else {
            0.
        }
    }
    /// How see-through a folded surface draws in the viewport: (Transparent
    /// Color as a gamma-encoded tint, how much shows through), with Dissolve
    /// folded in as an untinted share; `None` when (next to) opaque. Images
    /// count as their average.
    fn clear_of(
        &self,
        surface: &operandi_core::shader_eval::Surface,
        textures: bool,
    ) -> Option<[f32; 4]> {
        use operandi_core::shader_eval::Ch;
        let value = |ch| {
            surface
                .get(ch)
                .eval(&|id, _| self.image_average(id, textures))
                .map(|c| c.clamp(0., 1.))
        };
        let amount = value(Ch::TransparentAmount)[0];
        let dissolve = value(Ch::Dissolve)[0];
        let through = 1. - (1. - amount) * (1. - dissolve);
        // NaN (a broken input) counts as opaque too.
        if through.is_nan() || through <= CLEAR_MIN {
            return None;
        }
        // What shows through: the dissolved share untinted, the rest
        // through Transparent Color.
        let tint = value(Ch::TransparentColor)
            .map(|c| (dissolve + (1. - dissolve) * amount * c) / through);
        let [r, g, b] = tint.map(|c| c.clamp(0., 1.) as f32);
        let encoded = Color32::from(eframe::egui::Rgba::from_rgb(r, g, b));
        let [r, g, b, _] = encoded.to_array().map(|v| f32::from(v) / 255.);
        Some([r, g, b, through as f32])
    }
    /// The Advanced style's per-pixel values (blender_principled `list`)
    /// for a surface whose principled inputs, bump, normal map or cut-out
    /// read images; `None` when none does or they can't be drawn.
    fn list_of(
        &self,
        surface: &operandi_core::shader_eval::Surface,
    ) -> Option<operandi_core::shader_wgsl::Program> {
        use operandi_core::shader_eval::{Ch, Expr};
        let p = surface.principled();
        // Cut-out effects v1: Stencil above 50 % or an RGBA cut removes the
        // surface (the renderer's alpha without Dissolve and masks).
        let mut keep = Expr::scalar(1.);
        for cut in [Ch::Stencil, Ch::RgbaCut] {
            let v = surface.get(cut).clone();
            if v != Expr::scalar(0.) {
                keep = Expr::times(keep, Expr::one_minus(Expr::step_above(v, 0.5)));
            }
        }
        let cut = (keep != Expr::scalar(1.)).then(|| Expr::one_minus(keep));
        let items = operandi_core::blender_principled::per_pixel(&p, cut.as_ref());
        // Images or the view (an Incidence gradient) vary per pixel;
        // constants are the CPU values already.
        // A displacement always needs the list: the vertex shader reads it.
        if p.displacement.is_none() && items.iter().all(|(e, _)| e.constant().is_some()) {
            return None;
        }
        let table = &self.programs;
        let displaced = p.displacement.is_some();
        operandi_core::shader_wgsl::translate_list(&items, &mut |id| table.lock().slot_of(id))
            .filter(|l| displaced || l.per_pixel())
    }
    /// A patterned surface's colour at one world point.
    fn pattern_colour(
        &self,
        e: &operandi_core::shader_eval::Expr,
        at: &operandi_core::shader_eval::ShadingPoint,
    ) -> Color32 {
        let value = e.eval_at(at, &|l, _| self.image_average(l.image, true));
        let [r, g, b] = value.map(|c| c.clamp(0., 1.) as f32);
        Color32::from(eframe::egui::Rgba::from_rgb(r, g, b))
    }
    /// Folds the tree for one polygon context.
    fn look(&self, item: u64, material: &str, part: Option<&str>, sets: SetMask) -> Looked {
        let (base, textures) = self.base(item, material, part, sets)?;
        // GL Display off on the winning shader: no textures in the
        // viewport, so image layers cover nothing.
        let value = base.eval(&|id, _filtering| self.image_average(id, textures));
        self.colour_of(value)
    }
    fn flat(&self, tag: &str) -> bool {
        self.all_flat || (!self.flat.is_empty() && self.flat.contains(Self::key(tag)))
    }
    /// Whether items `a` and `b`, both showing `mesh`, give its every
    /// polygon the same surface, so geometry built for one draws the
    /// other. They differ when a group masks by one of the items (or its
    /// parents), or a layer is placed in the world rather than on the
    /// item (a locator off the item, a graph reading world coordinates).
    fn same_looks(&self, a: u64, b: u64, mesh: &Mesh) -> bool {
        if a == b || self.tree.is_none() {
            return true;
        }
        let mut seen = std::collections::HashSet::new();
        mesh.faces.iter().enumerate().all(|(f, face)| {
            let context = (
                face.material.as_str(),
                face.part.as_deref(),
                self.set_mask(mesh, f),
            );
            !seen.insert(context)
                || self.surface(a, context.0, context.1, context.2)
                    == self.surface(b, context.0, context.1, context.2)
        })
    }
    /// A mesh's polygon contexts while no group masks by a selection set:
    /// each of its material tags with no part and with each of its parts
    /// (more than its polygons may really have; none is missed).
    fn contexts(
        summary: &operandi_core::FaceSummary,
    ) -> impl Iterator<Item = (&str, Option<&str>)> {
        summary.materials.iter().flat_map(move |tag| {
            std::iter::once(None)
                .chain(summary.parts.iter().map(|p| Some(p.as_str())))
                .map(move |part| (tag.as_str(), part))
        })
    }
    /// Whether geometry built for `item` with the looks `old` is what
    /// these looks would build: a material edit that didn't touch any
    /// surface the item shows. Says no whenever that isn't cheap to tell
    /// (selection-set masks, a changed image or locator), and when `old`'s
    /// instance numbers aren't this table's (`ProgramTable::follows`).
    fn same_surfaces(&self, old: &Self, item: &Item) -> bool {
        let same_images = self.images.len() == old.images.len()
            && self.images.iter().zip(&old.images).all(|(a, b)| {
                a.0 == b.0
                    && match (a.1, b.1) {
                        (Some(a), Some(b)) => Arc::ptr_eq(a, b),
                        (None, None) => true,
                        _ => false,
                    }
            });
        let id = item.id;
        if !self.programs.follows(&old.programs)
            || self.all_flat != old.all_flat
            || !self.set_names.is_empty()
            || !old.set_names.is_empty()
            || !same_images
            || self.graph_images != old.graph_images
            || self.locators != old.locators
            || self.frames.get(&id) != old.frames.get(&id)
            || self.graph_spaces.get(&id) != old.graph_spaces.get(&id)
        {
            return false;
        }
        let summary = item.mesh.face_summary();
        if summary.materials.len() * (summary.parts.len() + 1) > CARRY_CONTEXTS {
            return false;
        }
        summary
            .materials
            .iter()
            .all(|tag| self.flat(tag) == old.flat(tag))
            && Self::contexts(&summary).all(|(tag, part)| {
                self.surface(id, tag, part, 0) == old.surface(id, tag, part, 0)
                    && self.untextured_values(id, tag, part, 0)
                        == old.untextured_values(id, tag, part, 0)
            })
    }
    /// After `same_surfaces`: `item`'s contexts keep the instances `old`
    /// gave them, so a later build of the item (a patched edit) writes
    /// the numbers its kept geometry already carries.
    fn keep_instances(&self, old: &Self, item: &Item) {
        if self.programs.id == old.programs.id {
            return;
        }
        let from = old.programs.lock();
        let mut to = self.programs.lock();
        for (tag, part) in Self::contexts(&item.mesh.face_summary()) {
            let key = (item.id, tag.to_owned(), part.map(str::to_owned), 0);
            if let Some(found) = from.contexts.get(&key) {
                to.contexts.entry(key).or_insert_with(|| found.clone());
            }
        }
    }
    /// The masked selection sets polygon `f` of `mesh` is in. Zero (and no
    /// work) when no group masks by a selection set.
    fn set_mask(&self, mesh: &Mesh, f: usize) -> SetMask {
        let sets = &mesh.attributes.polygon_sets;
        if self.set_names.is_empty() || sets.is_empty() {
            return 0;
        }
        let f = f as u32;
        self.set_names
            .iter()
            .take(SetMask::BITS as usize)
            .enumerate()
            .filter(|(_, name)| sets.get(*name).is_some_and(|s| s.contains(&f)))
            .fold(0, |mask, (i, _)| mask | 1 << i)
    }
    /// The names a `SetMask` stands for.
    fn set_names_in(&self, sets: SetMask) -> impl Iterator<Item = &str> {
        self.set_names
            .iter()
            .take(SetMask::BITS as usize)
            .enumerate()
            .filter(move |(i, _)| sets & (1 << i) != 0)
            .map(|(_, name)| name.as_str())
    }
}

/// The selection sets `tree`'s groups mask by, sorted and once each.
fn masked_set_names(tree: &operandi_core::shader_tree::ShaderTree) -> Vec<String> {
    use operandi_core::shader_tree::{NodeKind, TagMask, TagType};
    let names: BTreeSet<&str> = tree
        .nodes
        .iter()
        .filter_map(|n| match &n.kind {
            NodeKind::Group(g) if g.tag_type == TagType::SelectionSet => match &g.tag {
                TagMask::Name(name) => Some(name.as_str()),
                _ => None,
            },
            _ => None,
        })
        .collect();
    names.into_iter().map(str::to_owned).collect()
}

/// Diffuse Color × Diffuse Amount of an untouched tree: polygons that
/// come out at it keep the plain fill.
fn plain_base() -> [f64; 3] {
    use operandi_core::shader_eval::{Ch, Context, Expr};
    static PLAIN: std::sync::OnceLock<[f64; 3]> = std::sync::OnceLock::new();
    *PLAIN.get_or_init(|| {
        let s = operandi_core::shader_tree::ShaderTree::default().evaluate(&Context {
            item: 0,
            ancestors: &[],
            material: operandi_core::material::DEFAULT_MATERIAL,
            part: None,
            sets: &[],
            locators: &[],
        });
        Expr::times(
            s.get(Ch::DiffuseColor).clone(),
            s.get(Ch::DiffuseAmount).clone(),
        )
        .eval(&|_, _| [0.; 4])
    })
}

/// Largest side of an image texture (the GPU's limit is at least this on
/// every desktop adapter); bigger pictures are scaled down to fit.
pub const MAX_IMAGE_SIDE: u32 = 4096;

/// A picture file read for the viewport: its pixels (sRGB-encoded RGBA,
/// row 0 at the top, scaled to fit `MAX_IMAGE_SIDE`) for the GPU texture,
/// and its average linear colour and alpha for the CPU colour path.
/// Equal when it is the same read (`key`).
#[derive(Clone)]
pub struct ImageData {
    /// Unique per read: Reload Image makes a new one, which the GPU uploads
    /// in place of the old.
    pub key: u64,
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
    /// `None` when the file can't be read (the texture is mid grey).
    pub average: Option<[f64; 4]>,
    /// Per 64 × 64 block of pixels, its linear colour and alpha summed:
    /// `average` adds them up, so a patch (`patched`) recounts only the
    /// blocks it touched.
    sums: Vec<[f64; 4]>,
}

/// A rectangle of pixels: (x0, y0, x1, y1), inclusive.
pub type PixelRect = (u32, u32, u32, u32);

/// A rectangle and its 8-bit RGBA pixels, row by row.
pub type PixelPatch = (PixelRect, Vec<u8>);

/// The side of `ImageData::sums`' blocks.
const SUM_BLOCK: u32 = 64;

/// Linear light per 8-bit value, once (a 2048 picture has 4M pixels).
fn linear_lut() -> &'static [f32; 256] {
    static LINEAR: std::sync::OnceLock<[f32; 256]> = std::sync::OnceLock::new();
    LINEAR.get_or_init(|| {
        std::array::from_fn(|v| eframe::egui::ecolor::linear_f32_from_gamma_u8(v as u8))
    })
}

/// Block (bx, by)'s summed linear colour and alpha.
fn block_sum(width: u32, height: u32, rgba: &[u8], bx: u32, by: u32) -> [f64; 4] {
    let linear = linear_lut();
    let mut sum = [0f64; 4];
    let (x0, y0) = (bx * SUM_BLOCK, by * SUM_BLOCK);
    let (x1, y1) = ((x0 + SUM_BLOCK).min(width), (y0 + SUM_BLOCK).min(height));
    for y in y0..y1 {
        let row = ((y * width + x0) * 4) as usize..((y * width + x1) * 4) as usize;
        for px in rgba[row].as_chunks::<4>().0 {
            for c in 0..3 {
                sum[c] += f64::from(linear[px[c] as usize]);
            }
            sum[3] += f64::from(px[3]) / 255.;
        }
    }
    sum
}

fn average_of(sums: &[[f64; 4]], pixels: usize) -> [f64; 4] {
    let n = pixels.max(1) as f64;
    let mut total = [0f64; 4];
    for s in sums {
        for c in 0..4 {
            total[c] += s[c];
        }
    }
    total.map(|v| v / n)
}
impl PartialEq for ImageData {
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key
    }
}
impl std::fmt::Debug for ImageData {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "ImageData({} {}x{})", self.key, self.width, self.height)
    }
}
impl ImageData {
    /// Pixels as given, averaged (tests and `load_image`).
    pub fn new(width: u32, height: u32, rgba: Vec<u8>) -> Self {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        Self::with_key(
            NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            width,
            height,
            rgba,
        )
    }
    /// `new` keeping an earlier picture's key: the card already shows
    /// these pixels under it (a finished stroke, written in as it went).
    pub fn with_key(key: u64, width: u32, height: u32, rgba: Vec<u8>) -> Self {
        let (across, down) = (width.div_ceil(SUM_BLOCK), height.div_ceil(SUM_BLOCK));
        let sums: Vec<[f64; 4]> = if rgba.len() == (width * height * 4) as usize {
            (0..down)
                .flat_map(|by| (0..across).map(move |bx| (bx, by)))
                .map(|(bx, by)| block_sum(width, height, &rgba, bx, by))
                .collect()
        } else {
            Vec::new()
        };
        Self {
            key,
            width,
            height,
            average: Some(average_of(&sums, rgba.len() / 4)),
            rgba,
            sums,
        }
    }
    /// This picture with rectangles `patches` (x0, y0, x1, y1, inclusive,
    /// with their pixels row by row) written in, under the same key: the
    /// card shows them already, or is sent them (`painted_patches`). Only
    /// the touched blocks' sums are counted again; `average` is what a
    /// fresh read of the whole picture gives.
    pub fn patched(self: Arc<Self>, patches: &[PixelPatch]) -> Self {
        // The only holder's pixels change in place; otherwise they're copied.
        let mut data = Arc::try_unwrap(self).unwrap_or_else(|a| (*a).clone());
        let (w, h) = (data.width, data.height);
        let across = w.div_ceil(SUM_BLOCK);
        let mut blocks = std::collections::BTreeSet::new();
        for &((x0, y0, x1, y1), ref bytes) in patches {
            let rw = ((x1 - x0 + 1) * 4) as usize;
            if x1 >= w
                || y1 >= h
                || x0 > x1
                || y0 > y1
                || bytes.len() != rw * (y1 - y0 + 1) as usize
            {
                continue;
            }
            for (row, y) in (y0..=y1).enumerate() {
                let to = ((y * w + x0) * 4) as usize;
                data.rgba[to..to + rw].copy_from_slice(&bytes[row * rw..(row + 1) * rw]);
            }
            for by in y0 / SUM_BLOCK..=y1 / SUM_BLOCK {
                for bx in x0 / SUM_BLOCK..=x1 / SUM_BLOCK {
                    blocks.insert((bx, by));
                }
            }
        }
        if data.sums.len() == (across * h.div_ceil(SUM_BLOCK)) as usize {
            for (bx, by) in blocks {
                data.sums[(by * across + bx) as usize] = block_sum(w, h, &data.rgba, bx, by);
            }
        }
        if data.average.is_some() {
            data.average = Some(average_of(&data.sums, data.rgba.len() / 4));
        }
        data
    }
    /// A file that can't be read: one mid-grey pixel (linear 0.5, opaque),
    /// as the CPU path shows it.
    pub fn unreadable() -> Self {
        let grey = eframe::egui::ecolor::gamma_u8_from_linear_f32(0.5);
        Self {
            average: None,
            ..Self::new(1, 1, vec![grey, grey, grey, 255])
        }
    }
}

/// Read a picture file for the viewport (`ImageData`).
pub fn load_image(path: &std::path::Path) -> ImageData {
    let Ok((pixels, _)) = crate::backdrop_ui::decode(path) else {
        return ImageData::unreadable();
    };
    fit_image(pixels.width, pixels.height, pixels.rgba)
}

/// `ImageData` for 8-bit sRGB pixels, shrunk to the viewport's largest side.
fn fit_image(w: u32, h: u32, rgba: Vec<u8>) -> ImageData {
    let (mut w, mut h, mut rgba) = (w, h, rgba);
    if w.max(h) > MAX_IMAGE_SIDE
        && let Some(img) = image::RgbaImage::from_raw(w, h, rgba.clone())
    {
        let k = f64::from(MAX_IMAGE_SIDE) / f64::from(w.max(h));
        let (nw, nh) = (
            ((f64::from(w) * k).round() as u32).clamp(1, MAX_IMAGE_SIDE),
            ((f64::from(h) * k).round() as u32).clamp(1, MAX_IMAGE_SIDE),
        );
        rgba =
            image::imageops::resize(&img, nw, nh, image::imageops::FilterType::Triangle).into_raw();
        (w, h) = (nw, nh);
    }
    ImageData::new(w, h, rgba)
}

/// The viewport cache's key for a painted image's current pixels: a new
/// buffer (every edit makes one) is a new key.
fn painted_key(id: u64, px: &Arc<operandi_core::paint::pixels::PaintImage>) -> String {
    format!("\u{0}paint:{id}:{:p}", Arc::as_ptr(px))
}

fn painted_key_in_use(key: &str, scene: &operandi_core::Scene) -> bool {
    scene
        .paint
        .buffers
        .iter()
        .any(|(id, px)| painted_key(*id, px) == key)
        || scene.images.iter().any(|i| {
            picked_psd_layer(scene, i.id)
                .is_some_and(|(k, doc)| psd_layer_key(i.id, k, &doc) == key)
        })
}

/// The Photoshop layer the image's Image Map layers show (stage 6): the
/// first that picks one; the viewport draws it instead of the composite.
fn picked_psd_layer(
    scene: &operandi_core::Scene,
    image: u64,
) -> Option<(usize, Arc<operandi_core::paint::pixels::psd::PsdDoc>)> {
    use operandi_core::paint;
    let doc = scene.paint.psd.get(&image)?;
    let name = scene
        .shader_tree
        .nodes
        .iter()
        .filter(|n| paint::layer_image(scene, n.id) == Some(image))
        .find_map(|n| paint::psd_layer_of(scene, n.id))?;
    Some((doc.layer_named(&name)?, doc.clone()))
}

fn psd_layer_key(
    id: u64,
    index: usize,
    doc: &Arc<operandi_core::paint::pixels::psd::PsdDoc>,
) -> String {
    format!("\u{0}psd:{id}:{index}:{:p}", Arc::as_ptr(doc))
}

fn paint_unchanged(last: &LookInputs, scene: &operandi_core::Scene) -> bool {
    last.paint == scene.paint
}

/// A painted image's pixels for the viewport: 8- and 16-bit samples are
/// taken as stored (sRGB, as image files are), floats as linear.
pub fn painted_image(px: &operandi_core::paint::pixels::PaintImage) -> ImageData {
    match painted_scale(px.width, px.height) {
        Some(k) => {
            let (w, h) = (px.width / k, px.height / k);
            ImageData::new(w, h, painted_view_rgba(px, (0, 0, w - 1, h - 1), k))
        }
        None => fit_image(
            px.width,
            px.height,
            painted_rgba(px, (0, 0, px.width - 1, px.height - 1)),
        ),
    }
}

/// How many image pixels a side of one viewport texture pixel covers for
/// a painted image: 1 up to `MAX_IMAGE_SIDE`; bigger images whose sides
/// that many divide exactly (8192 → 4096) show box-averaged, so a stroke's
/// rectangles can be written into the smaller texture as it goes (PNT-51).
/// `None` for other sizes: they are shrunk as picture files are, whole.
pub fn painted_scale(width: u32, height: u32) -> Option<u32> {
    let k = width.max(height).div_ceil(MAX_IMAGE_SIDE).max(1);
    (width.is_multiple_of(k) && height.is_multiple_of(k) && width >= k && height >= k).then_some(k)
}

/// The viewport texture's pixels for its rectangle `rect` (texture
/// pixels, inclusive) of a painted image shown `k` image pixels a side to
/// a texture pixel (`painted_scale`): each the rounded mean of its k × k
/// image pixels' 8-bit values.
pub fn painted_view_rgba(
    px: &operandi_core::paint::pixels::PaintImage,
    rect: (u32, u32, u32, u32),
    k: u32,
) -> Vec<u8> {
    let (x0, y0, x1, y1) = rect;
    if k == 1 {
        return painted_rgba(px, rect);
    }
    let full = painted_rgba(px, (x0 * k, y0 * k, (x1 + 1) * k - 1, (y1 + 1) * k - 1));
    let (rw, rh) = ((x1 - x0 + 1) as usize, (y1 - y0 + 1) as usize);
    let (k, fw) = (k as usize, (x1 - x0 + 1) as usize * k as usize);
    let (n, half) = ((k * k) as u32, (k * k / 2) as u32);
    let mut out = Vec::with_capacity(rw * rh * 4);
    for y in 0..rh {
        for x in 0..rw {
            let mut sum = [0u32; 4];
            for dy in 0..k {
                let row = (y * k + dy) * fw;
                for dx in 0..k {
                    let at = (row + x * k + dx) * 4;
                    for c in 0..4 {
                        sum[c] += u32::from(full[at + c]);
                    }
                }
            }
            out.extend(sum.map(|v| ((v + half) / n) as u8));
        }
    }
    out
}

/// A painted image's changed image rectangle `rect` (inclusive) as the
/// viewport texture's rectangle and its pixels, for writing straight into
/// the texture (`None` for images that are shrunk whole).
pub fn painted_patch(
    px: &operandi_core::paint::pixels::PaintImage,
    rect: (u32, u32, u32, u32),
) -> Option<(PixelRect, Vec<u8>)> {
    let k = painted_scale(px.width, px.height)?;
    let view = (rect.0 / k, rect.1 / k, rect.2 / k, rect.3 / k);
    Some((view, painted_view_rgba(px, view, k)))
}

/// Painted image `old`'s picture `was` brought up to `new`, which shares
/// most of `old`'s tiles (a stroke, an undo or a redo): the changed tiles'
/// rectangles are written in and returned with their pixels, for the
/// card. `None` when `new` can't be had that way (another size, a picture
/// shrunk whole, nothing shared, or nothing changed: pixels the same as
/// the picture's may still differ from the card's, after a cancelled
/// stroke).
pub fn repainted(
    was: Arc<ImageData>,
    old: &operandi_core::paint::pixels::PaintImage,
    new: &operandi_core::paint::pixels::PaintImage,
) -> Option<(ImageData, Vec<PixelPatch>)> {
    let k = painted_scale(new.width, new.height)?;
    if (was.width * k, was.height * k) != (new.width, new.height) {
        return None;
    }
    let tiles = new.changed_tiles(old)?;
    let (across, down) = new.tile_grid();
    if tiles.is_empty() || tiles.len() * 4 > (across * down) as usize * 3 {
        return None;
    }
    let patches: Vec<PixelPatch> = tile_runs(new, &tiles)
        .into_iter()
        .map(|(x0, y0, x1, y1)| {
            let view = (x0 / k, y0 / k, x1 / k, y1 / k);
            (view, painted_view_rgba(new, view, k))
        })
        .collect();
    let data = was.patched(&patches);
    Some((data, patches))
}

/// Tiles `tiles` (tx, ty; row by row) as image rectangles, side-by-side
/// tiles of a row joined.
pub fn tile_runs(
    px: &operandi_core::paint::pixels::PaintImage,
    tiles: &[(u32, u32)],
) -> Vec<PixelRect> {
    let mut out: Vec<PixelRect> = Vec::new();
    let mut last: Option<(u32, u32)> = None;
    for &(tx, ty) in tiles {
        let r = px.tile_rect(tx, ty);
        match (last, out.last_mut()) {
            (Some((lx, ly)), Some(run)) if ly == ty && lx + 1 == tx => run.2 = r.2,
            _ => out.push(r),
        }
        last = Some((tx, ty));
    }
    out
}

/// The viewport's 8-bit sRGB pixels for rectangle `rect` (x0, y0, x1, y1,
/// inclusive) of a painted image, row by row (`painted_image`'s rule).
pub fn painted_rgba(
    px: &operandi_core::paint::pixels::PaintImage,
    rect: (u32, u32, u32, u32),
) -> Vec<u8> {
    use operandi_core::paint::pixels::Format;
    let (x0, y0, x1, y1) = rect;
    let (rw, rh) = ((x1 - x0 + 1) as usize, (y1 - y0 + 1) as usize);
    let w = px.width as usize;
    let mut rgba = Vec::with_capacity(rw * rh * 4);
    // 8-bit RGBA is stored as shown: rows copy straight across.
    if px.format == Format::Rgba && px.depth == operandi_core::paint::pixels::Depth::U8 {
        for y in y0..=y1 {
            px.extend_rgba8_row(y, x0, x1, &mut rgba);
        }
        return rgba;
    }
    let float = px.depth.is_float();
    for y in y0 as usize..=y1 as usize {
        for x in x0 as usize..=x1 as usize {
            let p = px.get(y * w + x);
            for (k, v) in p.iter().enumerate() {
                rgba.push(if float && k < 3 {
                    eframe::egui::ecolor::gamma_u8_from_linear_f32(*v)
                } else {
                    (v.clamp(0., 1.) * 255.).round() as u8
                });
            }
        }
    }
    rgba
}

/// Below this Transparent Amount (half a step of an 8-bit colour) a
/// surface draws solid.
pub const CLEAR_MIN: f64 = 0.5 / 255.;

/// One polygon context's material program: its instance number (the
/// `program` vertex attribute) and what the vertices must carry for it.
#[derive(Debug)]
pub struct Instance {
    pub id: u32,
    pub uv_map: Option<String>,
    pub slot: Option<operandi_core::shader_eval::Expr>,
    /// Whether a program draws the colour (else only the Advanced style's
    /// principled values differ, and the vertex colour is the colour).
    pub coloured: bool,
    /// The surface is see-through (`MaterialLooks::clear_of`).
    pub clear: bool,
    /// The surface has cut-outs (`MaterialLooks::cut_share`).
    pub cut: bool,
}

/// The material programs of one set of looks (see `MaterialLooks`).
pub struct ProgramTable {
    /// Unique per table, so a snapshot is never mistaken for another's.
    id: u64,
    /// The tables this one's rows were carried on from (`carried`), newest
    /// last: an instance number handed out by any of them means the same
    /// here.
    line: Vec<u64>,
    inner: std::sync::Mutex<Programs>,
}
impl Default for ProgramTable {
    fn default() -> Self {
        Self {
            id: Self::fresh_id(),
            line: Vec::new(),
            inner: Default::default(),
        }
    }
}
/// Instances past which a table isn't carried on to the next looks: the
/// rows of surfaces no longer drawn are never taken out, so a long run of
/// material edits starts over (one whole rebuild) rather than grow the
/// table without end.
const CARRY_INSTANCES: usize = 1 << 16;
/// Earlier tables a carried table remembers (`ProgramTable::line`): an
/// item not drawn for this many material edits is built again.
const CARRY_LINE: usize = 64;
/// Polygon contexts (material tags x parts) of one mesh past which a
/// material edit builds it again instead of comparing each one
/// (`MaterialLooks::same_surfaces`).
const CARRY_CONTEXTS: usize = 1024;
impl std::fmt::Debug for ProgramTable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "ProgramTable")
    }
}
impl PartialEq for ProgramTable {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}
impl ProgramTable {
    fn fresh_id() -> u64 {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    }
    /// A table for the next looks that starts with this one's rows, so
    /// the instance numbers in geometry built with this one stay right
    /// and an item whose surfaces a material edit left alone needn't be
    /// built again (`Resident::carry_looks`). Which context has which
    /// instance isn't carried: the next looks fold their own. `None` past
    /// [`CARRY_INSTANCES`], and for a table with generated programs or
    /// image slots: carried on, the functions and slots of surfaces no
    /// longer drawn would stay in the shader and use up the image slots,
    /// so a scene with image-mapped or per-pixel materials starts over unless only diffuse colours changed.
    fn carried(&self, keep_textures: bool) -> Option<Self> {
        let rows = self.lock();
        if rows.instances.len() > CARRY_INSTANCES
            || (!keep_textures
                && !(rows.bodies.is_empty() && rows.lists.is_empty() && rows.images.is_empty()))
        {
            return None;
        }
        let mut line = self.line.clone();
        line.push(self.id);
        if line.len() > CARRY_LINE {
            line.remove(0);
        }
        Some(Self {
            id: Self::fresh_id(),
            line,
            inner: std::sync::Mutex::new(Programs {
                contexts: HashMap::new(),
                diffuse_slots: rows.diffuse_slots.clone(),
                bodies: rows.bodies.clone(),
                lists: rows.lists.clone(),
                instances: rows.instances.clone(),
                clear: rows.clear.clone(),
                shadow: rows.shadow.clone(),
                params: rows.params.clone(),
                images: rows.images.clone(),
                version: 0,
            }),
        })
    }
    /// Whether `old`'s instance numbers mean the same in this table.
    fn follows(&self, old: &Self) -> bool {
        self.id == old.id || self.line.contains(&old.id)
    }
    fn lock(&self) -> std::sync::MutexGuard<'_, Programs> {
        self.inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}
type ContextKey = (u64, String, Option<String>, SetMask);
/// What one polygon context draws with (`MaterialLooks::make_program`):
/// the colour program, the Advanced style's principled values and its
/// per-pixel list.
struct Made {
    program: Option<operandi_core::shader_wgsl::Program>,
    params: Option<operandi_core::blender_principled::Params>,
    untextured: Option<Untextured>,
    list: Option<operandi_core::shader_wgsl::Program>,
    /// See-through: (tint, how much shows through).
    clear: Option<[f32; 4]>,
    /// The average share its cut-outs remove (shadows only).
    cut: f32,
    curvature: bool,
}
#[derive(PartialEq)]
struct Untextured {
    base: [f32; 3],
    params: operandi_core::blender_principled::Params,
    clear: Option<[f32; 4]>,
}

/// The material instance's flag for a matching Curvature occlusion layer.
pub(crate) const MATERIAL_CURVATURE: u32 = 1 << 31;

/// An opaque instance's `Programs::clear` row.
pub const OPAQUE: [f32; 4] = [1., 1., 1., 0.];
#[derive(Default)]
struct Programs {
    diffuse_slots: HashMap<String, u32>,
    contexts: HashMap<ContextKey, Option<Arc<Instance>>>,
    /// Distinct generated functions; code k + 1 is `bodies[k]`.
    bodies: Vec<String>,
    /// Distinct list functions (`shader_wgsl::translate_list`), the same
    /// way.
    lists: Vec<String>,
    /// Per instance (index 0 unused): its code (0: the vertex colour), its
    /// first parameter row, its principled values' first row, and bit 0
    /// whether it has them (else the plain fill's) with its list's code
    /// above (its parameters follow the principled rows). The top bit
    /// marks viewport curvature and is independent of the compiled list.
    instances: Vec<[u32; 4]>,
    /// Per instance, its see-through tint and amount (`OPAQUE` for none),
    /// read by the fill shaders' `op_clear`.
    clear: Vec<[f32; 4]>,
    /// Per instance, the share of its shadow that light gets through
    /// (`w`): the see-through amount or the cut-outs' share, the larger.
    shadow: Vec<[f32; 4]>,
    params: Vec<[f32; 4]>,
    /// Texture slot → image id.
    images: Vec<u64>,
    /// Bumped on every change, so the GPU side rewrites its buffers.
    version: u64,
}
impl Programs {
    fn slot_of(&mut self, id: u64) -> Option<u32> {
        if let Some(k) = self.images.iter().position(|&i| i == id) {
            return Some(k as u32);
        }
        if self.images.len() >= operandi_core::shader_wgsl::MAX_IMAGES {
            return None;
        }
        self.images.push(id);
        self.version += 1;
        Some(self.images.len() as u32 - 1)
    }
    fn add(&mut self, made: Made) -> Arc<Instance> {
        let Made {
            program: p,
            params: surface,
            untextured,
            list,
            clear,
            cut,
            curvature,
        } = made;
        if self.instances.is_empty() {
            self.instances.push([0; 4]);
            self.clear.push(OPAQUE);
            self.shadow.push(OPAQUE);
        }
        let mut entry = [0u32; 4];
        let alternate_clear = untextured.as_ref().is_some_and(|u| u.clear.is_some());
        let surface =
            surface.or_else(|| (list.is_some() || untextured.is_some()).then(Default::default));
        if let Some(rows) = surface.map(|s: operandi_core::blender_principled::Params| s.rows()) {
            // The alternate surface, when present, precedes the base colour
            // flag and the regular surface. Per-view toggles keep instance
            // IDs, geometry and textures shared across all views.
            let base = untextured.map_or([0.; 4], |u| {
                self.params.extend(u.params.rows());
                self.params.push(u.clear.unwrap_or(OPAQUE));
                [u.base[0], u.base[1], u.base[2], 1.]
            });
            self.params.push(base);
            entry[2] = self.params.len() as u32;
            entry[3] = 1;
            self.params.extend(rows);
        }
        let mut list_uv = None;
        if let Some(l) = list {
            let code = match self.lists.iter().position(|b| *b == l.body) {
                Some(k) => k + 1,
                None => {
                    self.lists.push(l.body);
                    self.lists.len()
                }
            };
            entry[3] |= (code as u32) << 1;
            // Right after the principled rows (`op_list`'s base).
            self.params.extend(l.params);
            list_uv = Some(l.uv_map);
        }
        let (uv_map, slot, coloured) = match p {
            Some(p) => {
                let code = match self.bodies.iter().position(|b| *b == p.body) {
                    Some(k) => k + 1,
                    None => {
                        self.bodies.push(p.body);
                        self.bodies.len()
                    }
                };
                entry[0] = code as u32;
                entry[1] = self.params.len() as u32;
                self.params.extend(p.params);
                (p.uv_map, p.slot, true)
            }
            // Without a colour program the vertices carry the UVs the
            // list reads.
            None => (list_uv.flatten(), None, false),
        };
        if curvature {
            entry[3] |= MATERIAL_CURVATURE;
        }
        self.instances.push(entry);
        self.clear.push(clear.unwrap_or(OPAQUE));
        let through = clear.map_or(0., |c| c[3]).max(cut);
        self.shadow.push([1., 1., 1., through]);
        self.version += 1;
        Arc::new(Instance {
            id: self.instances.len() as u32 - 1,
            uv_map,
            slot,
            coloured,
            clear: clear.is_some() || alternate_clear,
            cut: cut > 0.,
        })
    }
}

/// What the fill shader needs from the material programs: the generated
/// WGSL (`shader_wgsl::module`), the instance table, the parameters and the
/// image in each texture slot.
#[derive(Debug)]
pub struct GpuMaterials {
    /// Constant instances use the already compiled plain fill pipeline.
    pub plain_shader: bool,
    pub diffuse_slots: HashMap<String, u32>,
    /// Changes whenever anything below does.
    pub generation: u64,
    pub source: String,
    pub instances: Vec<[u32; 4]>,
    pub params: Vec<[f32; 4]>,
    pub images: Vec<Arc<ImageData>>,
    /// Per instance, see-through tint and amount (`Programs::clear`).
    pub clear: Vec<[f32; 4]>,
    /// Per instance, how much light its shadow lets through
    /// (`Programs::shadow`).
    pub shadow: Vec<[f32; 4]>,
    /// The painted images among `images`: (image id, picture key). The
    /// card keeps their mip levels so a stroke rewrites only its rectangle.
    pub painted: Vec<(u64, u64)>,
}

/// The materials' inputs `sync_materials` last folded, compared each
/// frame so the tree is folded again only when one changes.
#[derive(Clone, Default, PartialEq)]
struct LookInputs {
    tree: operandi_core::shader_tree::ShaderTree,
    materials: std::collections::BTreeMap<String, operandi_core::Material>,
    parents: Vec<(u64, Option<u64>)>,
    images: Vec<operandi_core::backdrop::SceneImage>,
    /// Painted images' pixels (compared by buffer, not by pixel).
    paint: operandi_core::paint::PaintImages,
    locators: Vec<(
        u64,
        operandi_core::texture_locator::TextureLocator,
        operandi_core::scene::Transform,
    )>,
}

/// Every Texture Locator's settings, by item id.
/// Every Texture Locator's settings and placement, by item id.
fn locator_settings(
    scene: &operandi_core::Scene,
) -> Vec<(
    u64,
    operandi_core::texture_locator::TextureLocator,
    operandi_core::scene::Transform,
)> {
    scene
        .items
        .iter()
        .filter_map(|i| Some((i.id, i.texture_locator()?.clone(), i.transform.clone())))
        .collect()
}

/// The material looks an item's geometry was built with. Equal when it is
/// the same set (`Resident` swaps it only when the looks change), so the
/// per-item key check doesn't compare whole shader trees every frame.
#[derive(Clone, Default)]
struct LooksRef(Arc<MaterialLooks>);
impl PartialEq for LooksRef {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}
impl std::ops::Deref for LooksRef {
    type Target = MaterialLooks;
    fn deref(&self) -> &MaterialLooks {
        &self.0
    }
}

struct Entry {
    key: Key,
    /// The placement the geometry was built at (see `delta`).
    matrix: DMat4,
    geometry: Arc<ItemGeometry>,
    generation: u64,
    /// Corners in the fill as built (its lists may have been given back).
    fill_corners: usize,
    /// The frame (`begin_frame`) an edit last rebuilt or patched it: its
    /// mesh or polygon selection changed, nothing else. Such an item keeps
    /// its lists for the next edit to patch (`Resident::release`).
    edited: Option<u64>,
    /// The items drawing one set of shared lists (`ItemGeometry::shared`)
    /// have the same pool; 0 for lists built at the item's own place.
    pool: u64,
    /// The item left its pool for an edit the others didn't show (a drag
    /// on one Mesh Instance): it keeps the copy that gave it while it is
    /// being edited, and takes the others' lists again once it isn't
    /// (`Resident::item_patched`).
    own: bool,
}

/// Frames an edited item nobody has selected keeps its lists after its last
/// edit: a deformer or posed skin changes it every frame of playback, and
/// patching the lists is cheaper than building them again each time.
const WARM_FRAMES: u64 = 30;

/// Bytes of freshly built lists (`Resident::pending_bytes`) past which the
/// viewport uploads what it has built so far and gives the lists back,
/// mid-frame: what a frame that builds a whole big scene holds at once.
pub const RELEASE_BYTES: u64 = 256 << 20;

/// Where cached geometry built at placement `built` must move to sit at
/// `now`: drawn through this matrix on the graphics card (gpu.rs), so a
/// whole-item Move, Rotate or Scale drag reuses the geometry instead of
/// rebuilding it every frame. `None` means rebuild: outside a live drag
/// (the settled geometry is exact again), and for a mirroring change,
/// whose triangles must be wound the other way.
fn delta(now: DMat4, built: DMat4, live: bool) -> Option<glam::Mat4> {
    if now.to_cols_array() == built.to_cols_array() {
        return Some(glam::Mat4::IDENTITY);
    }
    if !live || built.determinant().abs() < 1e-12 {
        return None;
    }
    let d = now * built.inverse();
    (d.is_finite() && d.determinant() > 0.).then(|| d.as_mat4())
}

/// What an item's point dots depend on.
#[derive(Clone, PartialEq)]
struct DotKey {
    mesh: MeshRef,
    /// Vertex mode shows the selected points and points no polygon uses,
    /// other modes only the latter; `all` (the view's Show Verts rules,
    /// view_display.rs) shows every point.
    vertex_mode: bool,
    all: bool,
    selected: Vec<u32>,
    mirror: BTreeSet<u32>,
    palette: u64,
    /// Plain and selected point radius (Selection preferences).
    radii: [u32; 2],
    /// Locked and hidden points (LCK-23, HID-03), and whether locked
    /// points show.
    elements: operandi_core::ElementState,
    locked: bool,
    /// The item's subdivision settings when its points show on a smooth
    /// surface (where depends on the level as well as the mesh).
    smooth: Option<operandi_core::subdivision::SubdivisionSettings>,
    /// Topology Mode's point look, when on (missing-tools-g3 MT7).
    topology: Option<TopologyDots>,
}

/// Topology Mode's points (MT7-02/03): plain points in Topo Vertices; with
/// Hide back-facing topology points on, points whose polygons all face
/// away from the camera don't draw. The camera is part of the key, so the
/// dots rebuild as the view turns (the preference warns it costs speed).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TopologyDots {
    pub color: Color32,
    /// The eye (perspective) or the view direction (orthographic), when
    /// back-facing points hide.
    pub hide_back: Option<(DVec3, bool)>,
}

/// What an item's UV seam strokes depend on.
#[derive(Clone, PartialEq)]
struct SeamKey {
    mesh: MeshRef,
    palette: u64,
}

struct SeamEntry {
    key: SeamKey,
    matrix: DMat4,
    seams: Arc<Vec<EdgeVertex>>,
    generation: u64,
}

struct DotEntry {
    key: DotKey,
    matrix: DMat4,
    dots: Arc<Vec<DotVertex>>,
    /// The points drawn, in drawing order (`dots_still_match`).
    drawn: Vec<u32>,
    generation: u64,
}

/// A mesh change the cached dots don't see: the same polygons, point count
/// and attributes, and none of the drawn points moved. Most component drags
/// in Polygon or Edge mode draw no dots at all (only points no polygon uses),
/// so their dots needn't be rebuilt every frame.
fn dots_still_match(entry: &DotEntry, key: &DotKey) -> bool {
    let (old, new) = (&*entry.key.mesh, &*key.mesh);
    let mut same_inputs = entry.key.clone();
    same_inputs.mesh = key.mesh.clone();
    same_inputs == *key
        // On a smooth surface a drawn point moves with its neighbours.
        && (key.smooth.is_none() || entry.drawn.is_empty())
        && operandi_core::Shared::same(&old.faces, &new.faces)
        && old.vertices.len() == new.vertices.len()
        && old.attributes == new.attributes
        && entry
            .drawn
            .iter()
            .all(|&v| old.vertices[v as usize] == new.vertices[v as usize])
}

/// A geometry or material generation no other build has had. App-wide and
/// never restarting (Astra P2-002): `Resident` is rebuilt when scene tabs
/// switch and item ids repeat between scenes, so a per-cache counter that
/// restarted let the GPU side keep the previous scene's mesh for an item
/// whose new build happened to get the same number.
fn fresh_generation() -> u64 {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

/// The CPU side: geometry per item, with a generation that changes whenever
/// it is rebuilt (the GPU side uploads on a new generation).
#[derive(Default)]
pub struct Resident {
    triangle_counts: triangle_counts::TriangleCounts,
    pub(crate) orbit_items: crate::viewport::orbit_items::OrbitItems,
    items: operandi_core::fxhash::FxHashMap<u64, Entry>,
    dots: operandi_core::fxhash::FxHashMap<u64, DotEntry>,
    seams: operandi_core::fxhash::FxHashMap<u64, SeamEntry>,
    next_generation: u64,
    /// Full geometry builds (patches and point dots don't count).
    full_builds: u64,
    /// Items kept through a material edit (`carry_looks`).
    looks_carried: u64,
    /// `set_materials` swapped the looks and `carry_looks_of` hasn't
    /// walked the items since.
    looks_swapped: bool,
    /// Polygons built again in this frame because a material they show
    /// changed (`RELOOK_POLYGONS`).
    relooked_now: usize,
    /// Items this frame left in their old colours for a later frame to
    /// build again (`waits_relook`).
    relooks_left: bool,
    /// A mesh found no room behind the frames this frame (other builds
    /// were in flight) and shows as it was: another frame follows to
    /// start its build. Without this the frame in which the others were
    /// taken, after it was walked, was the last one, and the biggest
    /// parts of a model kept their old colours (2026-12-07).
    waits_room: bool,
    /// Items the walk took from those built ahead (`prebuild`; tests).
    taken_ahead: u64,
    /// Patches of moved polygons (speed guards).
    patches: u64,
    /// Cage polygons rewritten by those patches (Window > Frame Time).
    patched_polygons: u64,
    /// Smooth pieces those patches rewrote, and the piece normals they
    /// computed for them (speed guards: each normal once, not per corner).
    patched_pieces: u64,
    patch_piece_normals: u64,
    /// The current scene's material looks (`set_materials`).
    materials: LooksRef,
    /// What they were folded from (`sync_materials`).
    look_inputs: Option<LookInputs>,
    /// Image files read so far, by path (`load_image`).
    image_files: HashMap<String, Arc<ImageData>>,
    /// How many times an image file was read (speed guards).
    image_reads: u64,
    /// Painted images' picture keys (`ImageData::key`) as last folded, by
    /// image id: their textures take a stroke's changed rectangles.
    painted_images: std::collections::BTreeMap<u64, u64>,
    /// Painted images' pixels as last folded, by image id: when they are
    /// replaced (an undo, a redo, a UV-view stroke) by pixels sharing most
    /// tiles, only the changed tiles are written (`take_painted_patches`).
    painted_shown: std::collections::BTreeMap<u64, Arc<operandi_core::paint::pixels::PaintImage>>,
    /// Changed rectangles waiting to be written into the views' painted
    /// textures: (picture key, texture rectangle, its RGBA8 rows).
    painted_patches: Vec<(u64, PixelRect, Vec<u8>)>,
    /// The last `gpu_materials` snapshot: from which looks and table
    /// version.
    gpu_materials: Option<(u64, u64, Arc<GpuMaterials>)>,
    gpu_generation: u64,
    /// Polygons this frame may still rebuild for items whose placement
    /// alone changed while nothing was live (`begin_frame`), and the frame
    /// it was set for.
    settle_budget: usize,
    settle_pass: Option<u64>,
    /// Each item's selected polygons as a shared set (`picked_set`).
    picked_sets: operandi_core::fxhash::FxHashMap<u64, PickedMemo>,
    /// Whether an item kept its old geometry through a matrix this frame
    /// because the budget ran out (the viewport asks for another frame).
    deferred: bool,
    /// Triangle counts of items not held here (`triangles`), by item: the
    /// mesh's content stamp and subdivision settings they were counted
    /// for. Counting a subdivided mesh is a pass over its polygons, and the
    /// GL readout and the memory watch ask for every item's each frame
    /// (big-scene-perf: over half of ALab's orbit frame, its stand-ins
    /// being subdivided).
    counted: std::sync::Mutex<
        operandi_core::fxhash::FxHashMap<
            u64,
            (u64, operandi_core::subdivision::SubdivisionSettings, u64),
        >,
    >,
    /// Patches of meshes not held here that would draw as patches
    /// (`weight`), by the mesh's stamp and the two display levels counted
    /// at. By mesh, not by item: a set's million items show a few dozen
    /// meshes, and counting one reads its every polygon.
    patch_counts: std::sync::Mutex<operandi_core::fxhash::FxHashMap<PatchCounted, PatchCount>>,
    /// Items whose lists are held here (`release` gives them back).
    listed: operandi_core::fxhash::FxHashSet<u64>,
    /// Bytes of lists built since the last `release`.
    pending: u64,
    /// Items whose lists were given back so far (tests).
    releases: u64,
    /// The item whose shared lists a mesh was last built or patched into,
    /// by the mesh's address (`Shared::addr`): where another item showing
    /// the mesh looks for lists to draw (`sharer`).
    by_mesh: operandi_core::fxhash::FxHashMap<usize, u64>,
    /// How many items draw each pool's lists (`Entry::pool`).
    pool_users: operandi_core::fxhash::FxHashMap<u64, u32>,
    /// Items no view draws now whose geometry stays built (`park`).
    parked: BTreeSet<u64>,
    /// The big mesh each shown item shows this frame, by address, with
    /// the item its Mesh Instance chain starts at (itself for others), and
    /// the items being edited (`begin_items`).
    shown: operandi_core::fxhash::FxHashMap<u64, (usize, u64)>,
    active: operandi_core::fxhash::FxHashSet<u64>,
    /// Whether big meshes' fills are stored by corner numbers
    /// (`ItemGeometry::index_fill`): once a view has said which items are
    /// being edited (`begin_items`; `Some(true)` in a component mode,
    /// where the active items keep plain triangles).
    indexing: Option<bool>,
    /// From how many polygons an edited mesh keeps the light wire on this
    /// card (`set_card_budget`); none until a reading says.
    heavy_wire_limit: Option<usize>,
    /// Stands in for lists taken out of an entry while they are patched.
    vacant: Arc<ItemGeometry>,
    /// Times an item took another's lists instead of building, and times
    /// an edit of one item copied shared lists (tests and probes).
    adoptions: u64,
    forks: u64,
    /// Small items built ahead on every core (`prebuild`), with the key
    /// and placement they were built for; `drawn_at` takes one instead of
    /// building when both still match.
    prebuilt: operandi_core::fxhash::FxHashMap<u64, Prebuilt>,
    /// A giant mesh being built behind the frames (`built_behind`).
    behind: crate::graphics::build_behind::Behind<BuiltBehind>,
    /// Whether this frame may leave a giant mesh to be built behind it
    /// (`set_behind`): not one that must show everything at once.
    behind_on: bool,
    /// The item and mesh (`KeyMesh::cache_id`) whose editable form was
    /// last built ahead of an edit (`made_ready`): not built ahead twice
    /// while it stays ready to edit.
    readied: Option<(u64, usize)>,
    /// Times `made_ready` installed a build (tests).
    made_ready: u64,
}

/// Polygons from which a mesh is built behind the frames instead of in
/// one: about a tenth of a second's build on eight cores, past which a
/// frame that builds it is felt as a hitch, and a 20-million-triangle
/// mesh's as 3.6 s of nothing (build_behind.rs).
pub const BEHIND_POLYGONS: usize = 500_000;

/// What a build behind the frames hands back: the geometry, and what it
/// was built for.
struct BuiltBehind {
    key: Key,
    matrix: DMat4,
    edited: bool,
    geometry: ItemGeometry,
}

thread_local! {
    /// Tests: the size from which meshes are built behind the frames
    /// (`BEHIND_POLYGONS` otherwise).
    static BEHIND_FROM: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) };
}
#[cfg(test)]
pub fn set_behind_from(polygons: Option<usize>) {
    BEHIND_FROM.with(|c| c.set(polygons));
}

/// The size from which a mesh built again for a material edit goes behind
/// the frames. Not below `OWN_SPACE_POLYGONS`: only meshes that big are
/// named to `Resident::begin_items` as shown, and a build behind the
/// frames for an item not named there is let go at the next frame (tried
/// from `PARALLEL_BUILD`: the parts between the two sizes started their
/// builds again every frame and a 47-million-triangle model's change of
/// every colour never finished, 2026-12-07). The smaller ones are built in
/// the frame, a share at a time (`RELOOK_POLYGONS`).
const RELOOK_BEHIND_POLYGONS: usize = OWN_SPACE_POLYGONS;

thread_local! {
    /// Tests: a frame's share of a material edit's builds
    /// (`RELOOK_POLYGONS` otherwise).
    static RELOOK_MOST: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) };
}
#[cfg(test)]
pub fn set_relook_most(polygons: Option<usize>) {
    RELOOK_MOST.with(|c| c.set(polygons));
}
/// A frame's share of a material edit's builds, in polygons.
pub fn relook_most() -> usize {
    RELOOK_MOST
        .with(std::cell::Cell::get)
        .unwrap_or(RELOOK_POLYGONS)
}

/// An item's geometry built ahead on a worker thread (`Resident::prebuild`),
/// and what it was built for: `drawn_at` takes it only for the same key and
/// place.
struct Prebuilt {
    key: Key,
    at: DMat4,
    geometry: ItemGeometry,
    /// Built as `drawn_at` builds an item an edit changed (plain triangles
    /// and six-corner wire, which the next edit patches) rather than one
    /// nobody is editing.
    edited: bool,
}

/// Polygons a frame builds ahead on every core, at most (`prebuild`):
/// about a second of one core's building, a fraction of a frame on all of
/// them.
pub const PREBUILD_POLYGONS: usize = 1_000_000;

/// How many polygons one frame builds again after a material edit (in
/// the frame: the small items `prebuild` takes, and those that can't go
/// behind the frames). The rest keep their old colours until a later
/// frame's turn (`Resident::waits_relook`). A new Base Material colour
/// on a 47-million-triangle model built every small part again in one
/// frame, 3 seconds of nothing (2026-12-06). Half of what one frame
/// builds ahead of a first picture (`PREBUILD_POLYGONS`): a million took
/// 0.6 to 0.7 seconds of a frame on four cores (the cloud test machine),
/// which is still a stutter; less than this and the frames' own drawing
/// (a tenth of a second each on that model) makes the whole change slow.
pub const RELOOK_POLYGONS: usize = PREBUILD_POLYGONS / 2;

/// Polygons a frame rebuilds, at most, for items that only moved
/// (heavy-mesh-speed). Until then an item draws through a matrix from
/// where it was built (exact but for f32 rounding; normals go through its
/// inverse transpose), so a scene of hundreds of animated meshes settles
/// over a second or two after playback or a scrub stops, the viewport
/// staying responsive (about 50 ms a frame), instead of freezing for one
/// long frame. An item over the budget on its own still rebuilds when it
/// comes first.
const SETTLE_POLYGONS: usize = 25_000;

/// Polygons from which a mesh's geometry is built once, in the mesh's own
/// space, and drawn through each item's placement
/// (`ItemGeometry::shared`): every Mesh Instance and copy that shows the
/// mesh draws the one build, and moving an item never rebuilds it (a
/// 486k-quad model took 0.7 s and 1.5 GB per instance, and as long again
/// each time one was let go after a drag; forum report, 2026-12-02). A
/// mesh this big alone is over a frame's settle budget, and on the
/// graphics card has buffers and draw calls of its own anyway
/// (gpu_arena.rs: a quarter of a shared buffer is about that many quads'
/// wire). Smaller items stay built at their places, where thousands of
/// them join a few draw calls.
pub const OWN_SPACE_POLYGONS: usize = SETTLE_POLYGONS;

/// Whether `item` at `matrix` draws from geometry in its mesh's own space.
/// A mirrored item doesn't: its triangles are wound the other way, so it
/// is built at its place as before (as is a flattened or unplaceable one).
fn own_space(item: &Item, matrix: DMat4) -> bool {
    polygons(item) >= OWN_SPACE_POLYGONS
        && !reference_drawing()
        && matrix.is_finite()
        && matrix.determinant() > OWN_SPACE_FLAT
}
/// The least determinant (volume scale) a placement may have for geometry
/// in the mesh's own space to be drawn through it: below it the normals'
/// inverse transpose is not usable in single precision.
const OWN_SPACE_FLAT: f64 = 1e-12;

/// `drawn`, built in the mesh's own space, as drawn by an item at `matrix`.
fn placed((geometry, generation, patch, d): Drawn, matrix: DMat4) -> Drawn {
    (
        geometry,
        generation,
        patch,
        (matrix * d.as_dmat4()).as_mat4(),
    )
}

/// What a build reads besides the item, its place and its key: its
/// subdivision surface, evaluated or as patches, and the scene's smoothing.
struct BuildInputs<'a> {
    smooth: Option<&'a crate::subdivision_view::Evaluated>,
    patches: Option<&'a Arc<operandi_core::subdivision::patches::PatchNet>>,
    smoothing: &'a SmoothingSettings,
}

/// The other items drawing the lists an edit is about to change.
enum Others {
    /// None: the lists are the item's alone.
    None,
    /// They show the edited mesh too (the edit reached every Mesh
    /// Instance): the lists are patched once and they follow.
    Follow(Vec<u64>),
    /// They don't (a drag shows on the dragged instance only until it is
    /// let go, or only this item's selection changed): the item leaves
    /// with a copy; `.0` is one of those staying.
    Stay(u64),
}

/// Lines `Resident::by_mesh` may hold beyond two a pool before the ones
/// for meshes no longer shown are dropped.
const BY_MESH_SLACK: usize = 16;

/// One item fewer draws pool `pool`'s lists.
fn leave(users: &mut operandi_core::fxhash::FxHashMap<u64, u32>, pool: u64) {
    if let Some(n) = users.get_mut(&pool) {
        *n -= 1;
        if *n == 0 {
            users.remove(&pool);
        }
    }
}

/// The map that supplies per-corner colour to the Vertex Map style.
#[derive(PartialEq)]
enum VertexMap<'a> {
    None,
    Colors(&'a [Vec<Option<glam::DVec4>>]),
    Weights {
        corners: Option<&'a [Vec<Option<f64>>]>,
        points: Option<&'a std::collections::BTreeMap<u32, f64>>,
    },
    Typed(&'a operandi_core::TypedMap, bool),
}
impl<'a> VertexMap<'a> {
    fn of(mesh: &'a Mesh, fill: Option<&VertexMapFill>) -> Self {
        let a = &mesh.attributes;
        if let Some(VertexMapFill::Weight(name)) = fill
            && let Some(map) = Self::named_weight(mesh, name)
        {
            return map;
        }
        if let Some(map) = a.corner_colors.values().next() {
            Self::Colors(map)
        } else if let Some(map) = a.typed_maps.values().find(|m| Self::is_typed(m, true)) {
            Self::Typed(map, true)
        } else if let Some((name, map)) = a.corner_weights.iter().next() {
            Self::Weights {
                corners: Some(map),
                points: fill.and_then(|_| a.point_weights.get(name)),
            }
        } else if let Some(map) = a.typed_maps.values().find(|m| Self::is_typed(m, false)) {
            Self::Typed(map, false)
        } else if let Some(map) = fill.and_then(|_| a.point_weights.values().next()) {
            Self::Weights {
                corners: None,
                points: Some(map),
            }
        } else {
            Self::None
        }
    }

    fn named_weight(mesh: &'a Mesh, name: &str) -> Option<Self> {
        let a = &mesh.attributes;
        let corners = a.corner_weights.get(name).map(Vec::as_slice);
        let points = a.point_weights.get(name);
        if corners.is_some() || points.is_some() {
            Some(Self::Weights { corners, points })
        } else {
            a.typed_maps
                .get(name)
                .filter(|m| Self::is_typed(m, false))
                .map(|map| Self::Typed(map, false))
        }
    }

    fn is_typed(map: &operandi_core::TypedMap, color: bool) -> bool {
        let kind = map.kind.to_ascii_lowercase();
        if color {
            (kind.contains("rgb") || kind.contains("color")) && map.dimension >= 3
        } else {
            (kind.contains("weight") || kind.contains("wght")) && map.dimension >= 1
        }
    }

    /// Corner `c` of polygon `f`: a color map's color; a weight map's
    /// weight as red (positive), green (zero or unassigned) or blue
    /// (negative); neutral grey without a map.
    fn color(&self, mesh: &Mesh, f: usize, c: usize) -> Color32 {
        fn corner<T: Copy>(rows: &[Vec<Option<T>>], f: usize, c: usize) -> Option<T> {
            rows.get(f).and_then(|r| r.get(c).copied().flatten())
        }
        match self {
            VertexMap::None => palette::vertex_map_none(),
            VertexMap::Colors(rows) => corner(rows, f, c)
                .map(|v| rgb(v.x, v.y, v.z))
                .unwrap_or(palette::vertex_map_none()),
            VertexMap::Weights { corners, points } => {
                let weight = corners.and_then(|rows| corner(rows, f, c)).or_else(|| {
                    let point = mesh.faces.get(f)?.vertices.get(c)?;
                    (*points)?.get(point).copied()
                });
                weight_color(weight.unwrap_or_default())
            }
            VertexMap::Typed(map, true) => map
                .effective(mesh, f, c)
                .filter(|v| v.len() >= 3)
                .map(|v| rgb(v[0], v[1], v[2]))
                .unwrap_or(palette::vertex_map_none()),
            VertexMap::Typed(map, false) => weight_color(
                map.effective(mesh, f, c)
                    .and_then(|v| v.first().copied())
                    .unwrap_or(0.),
            ),
        }
    }
}
fn rgb(r: f64, g: f64, b: f64) -> Color32 {
    let c = |x: f64| (x.clamp(0., 1.) * 255.).round() as u8;
    Color32::from_rgb(c(r), c(g), c(b))
}
/// Weight shading: zero green, toward red at +1 and blue at −1.
pub fn weight_color(w: f64) -> Color32 {
    let t = w.abs().clamp(0., 1.);
    let zero = [0.25, 0.7, 0.25];
    let end = if w >= 0. {
        [0.9, 0.15, 0.1]
    } else {
        [0.15, 0.3, 0.95]
    };
    rgb(
        zero[0] + (end[0] - zero[0]) * t,
        zero[1] + (end[1] - zero[1]) * t,
        zero[2] + (end[2] - zero[2]) * t,
    )
}

/// `newell` over `n` points read through `at`, without collecting them
/// (a drag computes thousands of these per frame).
fn newell_by(n: usize, at: impl Fn(usize) -> DVec3) -> DVec3 {
    let p0 = at(0);
    (0..n)
        .map(|i| (at(i) - p0).cross(at((i + 1) % n) - p0))
        .sum::<DVec3>()
        .normalize_or_zero()
}

/// Triangles of a polygon as corner indices; a fan for shapes the ear
/// clipper refuses, like the picking surface.
fn corners(mesh: &Mesh, face: usize) -> Vec<[usize; 3]> {
    mesh.surface_triangles(face).unwrap_or_else(|_| {
        (1..mesh.faces[face].vertices.len().saturating_sub(1))
            .map(|i| [0, i, i + 1])
            .collect()
    })
}

impl Resident {
    /// The item's geometry, rebuilt only when its key changed. `selection`
    /// is (whole item selected, selected polygons, mirrored polygons) for
    /// Material colors for the following `item` calls; set once a frame.
    pub fn set_materials(&mut self, looks: MaterialLooks) {
        if *self.materials != looks {
            // The instance rows so far go on (`ProgramTable::carried`), so
            // items the change doesn't touch keep their geometry
            // (`carry_looks`).
            let mut looks = looks;
            if let Some(table) = self
                .materials
                .programs
                .carried(looks.only_diffuse_edit(&self.materials))
            {
                looks.programs = Arc::new(table);
            }
            looks.prepare_diffuse();
            self.materials = LooksRef(Arc::new(looks));
            self.looks_swapped = true;
        }
    }
    /// A material edit swapped the looks (`set_materials`) since `item`'s
    /// geometry was built, but every surface the item shows folds to what
    /// it was: the geometry is kept as built for the new looks. Without
    /// this every item in the scene was built again, in one frame, for any
    /// material change: 30 to 40 seconds a click on a 47-million-triangle
    /// model (2026-12-06).
    fn carry_looks(&mut self, item: &Item, looks: &LooksRef, mesh: &KeyMesh) {
        let Some(entry) = self.items.get_mut(&item.id) else {
            return;
        };
        let old = &entry.key.materials;
        if old == looks || entry.key.mesh != *mesh {
            return;
        }
        if let Some(tag) = &entry.geometry.diffuse_tag {
            if !looks.same_diffuse(old, tag, &entry.key.selected) {
                return;
            }
        } else {
            // A newly assigned uniform material needs its draw reference even
            // when it starts at exactly the same colour as the old fill.
            if looks.diffuse_tag(item, entry.key.patched).is_some()
                || !looks.same_surfaces(old, item)
            {
                return;
            }
            looks.keep_instances(old, item);
        }
        entry.key.materials = looks.clone();
        self.looks_carried += 1;
    }
    /// Items kept through a material edit so far (`carry_looks`; tests).
    #[cfg(test)]
    pub fn looks_carried(&self) -> u64 {
        self.looks_carried
    }
    /// Reload Image (shader layer menu §7): read `path` again next fold.
    pub fn reload_image(&mut self, path: &str) {
        self.image_files.remove(path);
        self.look_inputs = None;
    }
    /// Image files read so far (speed guards: a drag reads none).
    #[cfg(test)]
    pub fn image_reads(&self) -> u64 {
        self.image_reads
    }
    /// The picture key of painted image `image` as the card has it, for
    /// writing a stroke's changed rectangle into it.
    pub fn painted_texture(&self, image: u64) -> Option<u64> {
        let (_, _, m) = self.gpu_materials.as_ref()?;
        m.painted
            .iter()
            .find(|(id, _)| *id == image)
            .map(|(_, k)| *k)
    }
    /// A finished stroke's pixels `new` replace `old` for image `image`,
    /// and the card already shows them (its rectangles were written in as
    /// the stroke went): the picture keeps its key, so nothing is uploaded
    /// again.
    pub fn adopt_painted(
        &mut self,
        image: u64,
        old: &Arc<operandi_core::paint::pixels::PaintImage>,
        new: &Arc<operandi_core::paint::pixels::PaintImage>,
    ) {
        let Some(was) = self.image_files.remove(&painted_key(image, old)) else {
            return;
        };
        if let Some((data, _)) = repainted(was, old, new) {
            self.image_files
                .insert(painted_key(image, new), Arc::new(data));
            self.painted_shown.insert(image, new.clone());
        }
    }
    /// Changed rectangles for the views' painted textures since the last
    /// call: (picture key, rectangle, RGBA8 rows), for `patch_painted`.
    pub fn take_painted_patches(&mut self) -> Vec<(u64, PixelRect, Vec<u8>)> {
        std::mem::take(&mut self.painted_patches)
    }
    /// The current material snapshot's generation (speed guards: a drag
    /// makes no new one, so nothing is compiled or uploaded).
    #[cfg(test)]
    pub fn material_generation(&self) -> u64 {
        self.gpu_materials
            .as_ref()
            .map_or(0, |(_, _, m)| m.generation)
    }
    /// The material programs the current looks' polygons asked for so far,
    /// for the fill shader; `None` when no polygon reads an image. Call after
    /// this frame's `item_placed` calls.
    pub fn gpu_materials(&mut self) -> Option<Arc<GpuMaterials>> {
        let looks = &self.materials;
        let ptr = looks.programs.id;
        let table = looks.programs.lock();
        if table.instances.len() <= 1 {
            return None;
        }
        if let Some((p, v, m)) = &self.gpu_materials
            && *p == ptr
            && *v == table.version
        {
            return Some(m.clone());
        }
        self.gpu_generation = fresh_generation();
        let images = table
            .images
            .iter()
            .map(|id| {
                looks
                    .images
                    .get(id)
                    .cloned()
                    .flatten()
                    .unwrap_or_else(|| Arc::new(ImageData::unreadable()))
            })
            .collect();
        let m = Arc::new(GpuMaterials {
            plain_shader: table.bodies.is_empty() && table.lists.is_empty(),
            diffuse_slots: looks
                .diffuse
                .iter()
                .map(|(tag, d)| (tag.clone(), d.slot))
                .collect(),
            generation: self.gpu_generation,
            source: operandi_core::shader_wgsl::module_with_lists(&table.bodies, &table.lists),
            instances: table.instances.clone(),
            clear: table.clear.clone(),
            shadow: table.shadow.clone(),
            params: table.params.clone(),
            painted: table
                .images
                .iter()
                .filter_map(|id| Some((*id, *self.painted_images.get(id)?)))
                .collect(),
            images,
        });
        let version = table.version;
        drop(table);
        self.gpu_materials = Some((ptr, version, m.clone()));
        Some(m)
    }
    /// `set_materials` for the viewport: folds `scene`'s shader tree again
    /// only when the tree, the stored materials, the item hierarchy or the
    /// images changed, reading each image file once. `all_flat` shades every
    /// polygon flat (Defer Smoothing During Interaction).
    pub fn sync_materials(&mut self, scene: &operandi_core::Scene, all_flat: bool) {
        let solid = (!reference_drawing()).then(palette::solid);
        if let Some(last) = &self.look_inputs
            && self.materials.solid == solid
            && last.tree == scene.shader_tree
            && last.materials == scene.materials
            && last.images == scene.images
            && paint_unchanged(last, scene)
            && (last.locators.is_empty() && scene.texture_group().is_none()
                || last.locators == locator_settings(scene))
            && last.parents.len() == scene.items.len()
            && last
                .parents
                .iter()
                .zip(&scene.items)
                .all(|(&(id, parent), i)| id == i.id && parent == i.parent)
        {
            if self.materials.all_flat != all_flat {
                let mut looks = (*self.materials.0).clone();
                looks.all_flat = all_flat;
                self.set_materials(looks);
            }
            return;
        }
        let inputs = LookInputs {
            tree: scene.shader_tree.clone(),
            materials: scene.materials.clone(),
            parents: scene.items.iter().map(|i| (i.id, i.parent)).collect(),
            images: scene.images.clone(),
            paint: scene.paint.clone(),
            locators: locator_settings(scene),
        };
        let files = &mut self.image_files;
        let reads = &mut self.image_reads;
        let painted_ids = &mut self.painted_images;
        painted_ids.clear();
        // A painted image whose pixels were replaced by ones sharing most of
        // its tiles (undo, redo, a UV-view stroke): its picture takes the
        // changed tiles under its key, and they go to the card as
        // rectangles, instead of a whole new picture made and uploaded.
        let shown = {
            let shown = std::mem::take(&mut self.painted_shown);
            for (&id, px) in &scene.paint.buffers {
                let key = painted_key(id, px);
                if files.contains_key(&key) {
                    continue;
                }
                let Some(old) = shown.get(&id) else {
                    continue;
                };
                let Some(was) = files.get(&painted_key(id, old)).cloned() else {
                    continue;
                };
                if let Some((data, patches)) = repainted(was, old, px) {
                    let at = data.key;
                    self.painted_patches
                        .extend(patches.into_iter().map(|(r, bytes)| (at, r, bytes)));
                    files.insert(key, Arc::new(data));
                }
            }
            &mut self.painted_shown
        };
        // Forget files no image uses any more (their textures go too).
        let graph_pictures = operandi_core::graph_view::image_paths(&scene.shader_tree);
        files.retain(|path, _| {
            scene.images.iter().any(|i| i.path == *path)
                || graph_pictures.contains(path)
                || painted_key_in_use(path, scene)
        });
        let looks = MaterialLooks::with_images(scene, |image| {
            // A Photoshop image whose map picks a layer shows that layer.
            if let Some((index, doc)) = picked_psd_layer(scene, image.id) {
                let key = psd_layer_key(image.id, index, &doc);
                if let Some(data) = files.get(&key) {
                    return Some(data.clone());
                }
                if let Ok((px, _)) = (*doc)
                    .clone()
                    .picture(operandi_core::paint::pixels::psd::Pick::Layer(index))
                {
                    let data = Arc::new(painted_image(&px));
                    files.insert(key, data.clone());
                    return Some(data);
                }
            }
            // A painted image shows its pixels, saved or not.
            if let Some(px) = scene.paint.buffers.get(&image.id) {
                shown.insert(image.id, px.clone());
                let key = painted_key(image.id, px);
                let data = files
                    .entry(key)
                    .or_insert_with(|| Arc::new(painted_image(px)));
                // Pictures shrunk whole (over MAX_IMAGE_SIDE, sides the
                // scale doesn't divide) aren't patched.
                if painted_scale(px.width, px.height)
                    .is_some_and(|k| (data.width * k, data.height * k) == (px.width, px.height))
                {
                    painted_ids.insert(image.id, data.key);
                }
                return Some(data.clone());
            }
            let data = files.entry(image.path.clone()).or_insert_with(|| {
                *reads += 1;
                Arc::new(load_image(std::path::Path::new(&image.path)))
            });
            Some(data.clone())
        });
        self.set_materials(MaterialLooks {
            solid,
            all_flat,
            ..looks
        });
        self.look_inputs = Some(inputs);
    }

    /// the active item, `None` for others. `smooth` is its evaluated
    /// subdivision surface, when it has smooth polygons. Tests use this;
    /// the viewport uses `item_placed`.
    #[cfg(test)]
    pub fn item(
        &mut self,
        item: &Item,
        matrix: DMat4,
        selection: Option<(bool, BTreeSet<u32>, BTreeSet<u32>)>,
        smooth: Option<&crate::subdivision_view::Evaluated>,
        smoothing: &SmoothingSettings,
    ) -> (Arc<ItemGeometry>, u64, Option<Patch>) {
        let (geometry, generation, patch, _) =
            self.item_placed(item, matrix, selection, smooth, smoothing, false);
        (geometry, generation, patch)
    }

    /// `item`, plus the matrix to draw the geometry through (`delta`).
    /// While `live` (a drag is under way), a placement change alone reuses
    /// the geometry built at the old placement. Tests use this; the
    /// viewport uses `item_patched`.
    #[cfg(test)]
    pub fn item_placed(
        &mut self,
        item: &Item,
        matrix: DMat4,
        selection: Option<(bool, BTreeSet<u32>, BTreeSet<u32>)>,
        smooth: Option<&crate::subdivision_view::Evaluated>,
        smoothing: &SmoothingSettings,
        live: bool,
    ) -> (Arc<ItemGeometry>, u64, Option<Patch>, glam::Mat4) {
        self.item_patched(
            item,
            matrix,
            selection.map(|(whole, faces, mirror)| (whole, Arc::new(faces), Arc::new(mirror))),
            smooth,
            None,
            smoothing,
            live,
            &|_| false,
        )
        .expect("a frame that builds everything in it")
    }

    /// `item_placed`, with the item's Subdivision polygons drawn as
    /// `patches` (their CPU surface `smooth` is then `None`). `on_card`
    /// says whether the graphics card holds shared lists of a generation
    /// (gpu.rs `holds_shared`): lists given back (`release`) can be drawn
    /// by one more item only while it does. `None`: the item is being
    /// built behind the frames and has nothing to show yet
    /// (`built_behind`).
    // One argument per input the geometry depends on, as `build` takes them.
    #[allow(clippy::too_many_arguments)]
    pub fn item_patched(
        &mut self,
        item: &Item,
        matrix: DMat4,
        selection: Option<Picked>,
        smooth: Option<&crate::subdivision_view::Evaluated>,
        patches: Option<&Arc<operandi_core::subdivision::patches::PatchNet>>,
        smoothing: &SmoothingSettings,
        live: bool,
        on_card: &dyn Fn(u64) -> bool,
    ) -> Option<Drawn> {
        let key = self.key(
            item,
            selection,
            smooth.is_some() || patches.is_some(),
            patches.is_some(),
            smoothing,
        );
        let inputs = BuildInputs {
            smooth,
            patches,
            smoothing,
        };
        self.carry_looks(item, &key.materials, &key.mesh);
        if !own_space(item, matrix) {
            return self.drawn_at(item, matrix, key, &inputs, live, false);
        }
        // A big mesh (`OWN_SPACE_POLYGONS`): its lists are in the mesh's
        // own space, so they are right wherever the item is, and another
        // item's lists for the same mesh and look are as good as its own.
        let origin = DMat4::IDENTITY;
        let own = self.items.get(&item.id).is_some_and(|e| e.own);
        if !own && let Some(drawn) = self.reused(item, &key, origin, false) {
            let ready = self.made_ready(item, origin, &key, &inputs, true);
            return Some(placed(ready.unwrap_or(drawn), matrix));
        }
        // The item being edited keeps the copy an edit gave it: taking the
        // others' lists again between drags would copy them at each one.
        let key = if own && self.active.contains(&item.id) {
            key
        } else {
            match self.adopted(item, key, on_card) {
                ControlFlow::Break(drawn) => return Some(placed(drawn, matrix)),
                ControlFlow::Continue(key) => key,
            }
        };
        self.drawn_at(item, origin, key, &inputs, false, true)
            .map(|drawn| placed(drawn, matrix))
    }

    /// What `item`'s geometry depends on (`Key`).
    fn key(
        &self,
        item: &Item,
        selection: Option<Picked>,
        subdivided: bool,
        patched: bool,
        smoothing: &SmoothingSettings,
    ) -> Key {
        Key {
            budget_wire: self.budget_limits_wire()
                && self.indexing != Some(false)
                && self.active.contains(&item.id)
                && (self.wire_limit()..OWN_SPACE_POLYGONS).contains(&polygons(item)),
            smoothing: smoothing.clone(),
            mesh: KeyMesh::of(item),
            selected: selection,
            subdivision: subdivided.then(|| item.subdivision.clone().unwrap_or_default()),
            palette: crate::theme::viewport_generation(),
            materials: self.materials.clone(),
            elements: item.elements.clone(),
            show_locked: show_locked(),
            patched,
            tints: tints().for_item(item.id),
        }
    }

    /// Builds `items` (small, plain items, at their placements, with no
    /// selection tint) on every core at once, for this frame's
    /// `item_patched` to take. A model of a couple of thousand parts was
    /// built one part at a time on the drawing thread, so its first picture
    /// filled in over most of a minute (2026-12-04).
    ///
    /// An item is built ahead when it was never built, or when what is
    /// held for it was built from another mesh and can't be patched
    /// (`mesh_changed`): the Mesh
    /// Instances of a mesh an edit just changed, which the drawing thread
    /// otherwise builds again one at a time in the same frame (5,000
    /// instances took 4 to 10 seconds when a one-point drag was dropped;
    /// huge-scene baseline, 2026-12-06). Those are built in the form
    /// `drawn_at` gives an edited item (`Prebuilt::edited`).
    pub fn prebuild(&mut self, items: &[(&Item, DMat4)], smoothing: &SmoothingSettings) {
        use rayon::prelude::*;
        self.prebuilt
            .retain(|id, _| items.iter().any(|(item, _)| item.id == *id));
        // As `drawn_at` builds an item nobody is editing: its wire one
        // record per stroke while graphics memory is short. (Built with
        // six corners whatever the watch said, the small parts of a
        // 47-million-triangle scene took 2 GB more of a 12 GB card than
        // built in turn, 2026-12-04.)
        let lean = self.indexing.is_some();
        // (Read here: tests keep the reference drawing per thread.)
        let indexes = indexes_fills();
        let mut relooked_now = 0;
        let todo: Vec<(&Item, DMat4, Key, bool, bool)> = items
            .iter()
            .filter(|(item, matrix)| {
                polygons(item) < PARALLEL_BUILD
                    && !own_space(item, *matrix)
                    && (!self.items.contains_key(&item.id)
                        || self.mesh_changed(item)
                        || self.looks_changed(item))
                    && !self.prebuilt.contains_key(&item.id)
            })
            .map(|&(item, matrix)| {
                // (A material edit's rebuild is no edit of the mesh:
                // `is_edit`.)
                let relooked = self.looks_changed(item);
                let edited = self.items.contains_key(&item.id) && !relooked;
                if relooked {
                    relooked_now += polygons(item);
                }
                let patchable = edited || !lean;
                let key = self.key(item, None, false, false, smoothing);
                let strokes = per_stroke(polygons(item), patchable, self.wire_limit());
                (item, matrix, key, strokes, edited)
            })
            .collect();
        if todo.len() < 2 {
            return;
        }
        self.relooked_now += relooked_now;
        let state = DrawState::here();
        let built: Vec<(u64, Prebuilt)> = todo
            .into_par_iter()
            .map(|(item, matrix, key, strokes, edited)| {
                let _state = state.lend();
                let geometry = build(
                    item,
                    matrix,
                    &None,
                    None,
                    None,
                    smoothing,
                    &key.materials,
                    strokes,
                    lean && !edited && indexes,
                );
                let built = Prebuilt {
                    key,
                    at: matrix,
                    geometry,
                    edited,
                };
                (item.id, built)
            })
            .collect();
        self.prebuilt.extend(built);
    }

    /// Whether geometry is held for `item` that was built from another
    /// mesh than it shows now (its mesh was edited since, or, a Mesh
    /// Instance, its source's was) and that an edit can't be patched into
    /// (`edit_polygons`: the lists were given back, or are in the light
    /// form), so drawing it builds it again. One whose lists are kept is
    /// patched instead, and building it ahead would only be thrown away.
    /// Constant time.
    pub fn mesh_changed(&self, item: &Item) -> bool {
        self.items.get(&item.id).is_some_and(|e| {
            let g = &e.geometry;
            e.key.mesh != KeyMesh::of(item)
                && (g.released || !g.indices.is_empty() || !g.strokes.is_empty())
        })
    }

    /// Whether a material edit since `item` was built changed a surface
    /// it shows, so drawing it builds it again (`carry_looks` keeps the
    /// others). The parts of a many-part model that show an edited
    /// material are built ahead on every core, like its first picture.
    /// Call `carry_looks_of` first.
    pub fn looks_changed(&self, item: &Item) -> bool {
        self.items
            .get(&item.id)
            .is_some_and(|e| e.key.materials != self.materials)
    }

    /// After a material edit (`set_materials` swapped the looks): every
    /// one of `items` whose surfaces the edit left alone keeps its
    /// geometry (`carry_looks`), so `looks_changed` then names the ones to
    /// build again. Nothing to do, and no walk, in a frame without such
    /// an edit.
    pub fn carry_looks_of<'a>(&mut self, items: impl Iterator<Item = &'a Item>) {
        if !std::mem::take(&mut self.looks_swapped) {
            return;
        }
        let looks = self.materials.clone();
        for item in items {
            self.carry_looks(item, &looks, &KeyMesh::of(item));
        }
    }

    /// Items the walk took from those built ahead, so far (tests).
    #[cfg(test)]
    pub fn taken_ahead(&self) -> u64 {
        self.taken_ahead
    }

    /// Items built ahead and not taken yet (tests).
    #[cfg(test)]
    pub fn prebuilt_waiting(&self) -> usize {
        self.prebuilt.len()
    }

    /// The card's budget in bytes, as the memory watch reads it: sets how
    /// big an edited mesh may be and still keep its six-corner wire
    /// (`heavy_wire_limit`). A small move of the budget changes nothing
    /// (`WIRE_LIMIT_STEP`).
    pub fn set_card_budget(&mut self, budget: u64) {
        let limit = heavy_wire_limit(budget);
        let moved = self.heavy_wire_limit.is_none_or(|old| {
            limit.abs_diff(old) > old / WIRE_LIMIT_STEP
                || (old < OWN_SPACE_POLYGONS && limit >= OWN_SPACE_POLYGONS)
        });
        if moved {
            self.heavy_wire_limit = Some(limit);
        }
    }
    pub(super) fn budget_limits_wire(&self) -> bool {
        self.wire_limit() < OWN_SPACE_POLYGONS
    }

    fn wire_limit(&self) -> usize {
        self.heavy_wire_limit.unwrap_or(PER_STROKE_ALWAYS_POLYGONS)
    }

    /// Before a frame's items are drawn: the big mesh (`OWN_SPACE_POLYGONS`
    /// and up) each shown item shows, by address (`Shared::addr`), so an
    /// edit of lists several items draw knows whether the others show it
    /// too, with the source its Mesh Instance chain starts at (the item
    /// itself otherwise); and the items being edited, which keep lists of
    /// their own (`release` keeps their instances' too). `editing`: the
    /// selection is in a component mode, so the active items are about to
    /// be edited and keep fills an edit can patch (`index_fill`).
    pub fn begin_items(
        &mut self,
        shown: impl Iterator<Item = (u64, usize, u64)>,
        active: impl Iterator<Item = u64>,
        editing: bool,
    ) {
        self.indexing = Some(editing);
        self.relooked_now = 0;
        self.relooks_left = false;
        self.waits_room = false;
        self.shown.clear();
        self.shown
            .extend(shown.map(|(id, addr, source)| (id, (addr, source))));
        self.active.clear();
        self.active.extend(active);
        // Left the component mode, or no longer the one to edit: made
        // ready again when it comes back.
        if self
            .readied
            .is_some_and(|(id, _)| !editing || !self.active.contains(&id))
        {
            self.readied = None;
        }
        // A mesh no longer shown isn't waited for.
        let shown = &self.shown;
        self.behind.keep(|id| shown.contains_key(&id));
        // Nor one whose item stopped asking for it.
        self.behind
            .keep_asked(crate::graphics::build_behind::UNASKED);
    }

    /// Whether the frames from here on may leave a giant mesh to be built
    /// behind them, showing it as it was (or not at all) meanwhile. Off
    /// for a frame that must show everything it draws: a picture capture,
    /// a test.
    pub fn set_behind(&mut self, on: bool) {
        self.behind_on = on;
    }

    /// Whether a mesh is being built behind the frames: another frame
    /// should follow to take it.
    pub fn building_behind(&self) -> bool {
        self.behind.busy() || self.relooks_left || self.waits_room
    }

    /// Whether `item`, about to be built again in this frame because a
    /// material it shows changed, waits for a later frame instead: this
    /// frame has built its share (`RELOOK_POLYGONS`; the first item of a
    /// frame is always built, whatever its size). It shows its old
    /// colours meanwhile (`meanwhile`), and another frame follows
    /// (`building_behind`). Never in a frame that must show everything
    /// (`set_behind`).
    fn waits_relook(&mut self, item: &Item) -> bool {
        if !self.behind_on || reference_drawing() {
            return false;
        }
        if self.relooked_now >= relook_most() {
            self.relooks_left = true;
            return true;
        }
        self.relooked_now += polygons(item);
        false
    }

    /// Items a material edit changed were left for a later frame by the
    /// caller (`prebuild_waiting`'s share): another frame follows.
    pub fn leave_relooks(&mut self) {
        self.relooks_left = true;
    }

    /// Whether this frame left items in their old colours for the next
    /// one to build again: that frame should follow at once (nothing is
    /// being waited for, unlike a build behind the frames).
    pub fn relooks_left(&self) -> bool {
        self.relooks_left
    }

    /// Whether a material edit's items may be built again this frame
    /// without limit (`RELOOK_POLYGONS` holds otherwise): a frame that
    /// must show everything.
    pub fn relooks_all(&self) -> bool {
        !self.behind_on || reference_drawing()
    }

    /// Whether this build is for points moved in a mesh whose cached lists
    /// no edit can patch (`edited`: `is_edit`), with no build of it under
    /// way: a drag just started on a giant mesh in the light form. That
    /// one is built in the frame, whatever its size. Behind the frames the
    /// drag showed the mesh as it was for as long as it went on: each of
    /// its frames works on every core, and the build never got its turn
    /// (a 20-million-triangle mesh on eight cores showed no movement in
    /// 15 s of dragging, 2026-12-06). A change of the polygons themselves
    /// stays behind the frames (no patch follows it, so every frame of
    /// such a drag would be a build), and so does a selection change (no
    /// drag competes with its build).
    fn moved_now(&self, item: &Item, key: &Key, edited: bool) -> bool {
        edited
            && !self.behind.has(item.id)
            && self.items.get(&item.id).is_some_and(|e| {
                e.key.mesh != key.mesh
                    && e.key
                        .mesh
                        .open()
                        .is_some_and(|old| old.faces.len() == polygons(item))
            })
    }

    /// Whether `item` is built behind the frames when it has to be built:
    /// a giant one (`BEHIND_POLYGONS`) drawn from its own polygons (a
    /// subdivision surface is borrowed from the frame that evaluated it).
    ///
    /// `relooked`: it is built again because a material it shows changed
    /// (`looks_changed`). Then any mesh from `RELOOK_BEHIND_POLYGONS` up
    /// goes behind the frames, showing its old colours meanwhile: a
    /// many-part model has hundreds of parts between the two sizes, and
    /// building those in the frame was seconds of nothing after each
    /// change of a colour.
    fn builds_behind(&self, item: &Item, inputs: &BuildInputs, relooked: bool) -> bool {
        let from = BEHIND_FROM
            .with(std::cell::Cell::get)
            .unwrap_or(BEHIND_POLYGONS);
        let from = if relooked {
            from.min(RELOOK_BEHIND_POLYGONS)
        } else {
            from
        };
        self.behind_on
            && polygons(item) >= from
            && inputs.smooth.is_none()
            && inputs.patches.is_none()
            && !reference_drawing()
    }

    /// `item`'s geometry for `key`, built behind the frames
    /// (build_behind.rs). Breaks with what to draw this frame: the build
    /// when it is done; until then the geometry the item had (through its
    /// matrix), or nothing when it had none. A build is kept even when
    /// the item has changed since it started: the change is then an edit
    /// of it (patched), or it is built again with that build to show
    /// meanwhile. Continues with the key when nothing can be built behind
    /// (the frame builds it).
    // One argument per input `drawn_at` has at this point.
    #[allow(clippy::too_many_arguments)]
    fn built_behind(
        &mut self,
        item: &Item,
        matrix: DMat4,
        key: Key,
        inputs: &BuildInputs,
        live: bool,
        pooled: bool,
        ways: (bool, bool),
    ) -> ControlFlow<Option<Drawn>, Key> {
        use crate::graphics::build_behind::Poll;
        match self.behind.poll(item.id) {
            Poll::Done(built) if built.matrix.to_cols_array() == matrix.to_cols_array() => {
                let mut geometry = built.geometry;
                geometry.shared = pooled;
                let same = built.key == key;
                let drawn =
                    self.keep_built(item.id, built.key, matrix, Arc::new(geometry), built.edited);
                if same {
                    return ControlFlow::Break(Some(drawn));
                }
                return ControlFlow::Break(self.drawn_at(item, matrix, key, inputs, live, pooled));
            }
            Poll::Building => return ControlFlow::Break(self.meanwhile(item.id, matrix)),
            Poll::Lost => return ControlFlow::Continue(key),
            // (Built for another place: built again.)
            Poll::Done(_) | Poll::None => {}
        }
        let started = self.start_behind(item, matrix, &key, ways);
        // (Other meshes' builds are running: this one's turn comes.)
        if started || self.behind.busy() {
            self.waits_room |= !started;
            ControlFlow::Break(self.meanwhile(item.id, matrix))
        } else {
            ControlFlow::Continue(key)
        }
    }

    /// Starts building `item`'s geometry for `key` behind the frames
    /// (`ways`: built by an edit, and in the form edits patch). False
    /// when the background scheduler could not start this build.
    fn start_behind(&mut self, item: &Item, matrix: DMat4, key: &Key, ways: (bool, bool)) -> bool {
        let (edited, patchable) = ways;
        let state = DrawState::here();
        let strokes = per_stroke(polygons(item), patchable, self.wire_limit());
        let index = !patchable && indexes_fills();
        let (owned, built_for) = (item.clone(), key.clone());
        self.behind.start(item.id, polygons(item), move || {
            state.apply();
            let geometry = build(
                &owned,
                matrix,
                &built_for.selected,
                None,
                None,
                &built_for.smoothing,
                &built_for.materials,
                strokes,
                index,
            );
            BuiltBehind {
                key: built_for,
                matrix,
                edited,
                geometry,
            }
        })
    }

    /// A giant mesh about to be edited (the selection is in a component
    /// mode and it is active) whose cached geometry is in the light form
    /// no edit can patch: the form edits patch is built behind the frames
    /// now, so the first click or drag finds it there instead of waiting
    /// seconds for it (a 20-million-triangle mesh's first point drag
    /// showed the mesh as it was for 3.6 s, 2026-12-06). Gives that build
    /// once it is done; nothing until then (the frame draws what it has).
    /// Once per mesh and stay in the mode (`readied`), and only for lists
    /// no other item draws.
    fn made_ready(
        &mut self,
        item: &Item,
        matrix: DMat4,
        key: &Key,
        inputs: &BuildInputs,
        pooled: bool,
    ) -> Option<Drawn> {
        use crate::graphics::build_behind::Poll;
        if self.indexing != Some(true)
            || !self.active.contains(&item.id)
            || !self.builds_behind(item, inputs, false)
        {
            return None;
        }
        let entry = self.items.get(&item.id)?;
        if entry.geometry.patchable() || entry.matrix.to_cols_array() != matrix.to_cols_array() {
            return None;
        }
        if !matches!(
            self.others(item.id, key.mesh.cache_id(), true),
            Others::None
        ) {
            return None;
        }
        match self.behind.poll(item.id) {
            Poll::Done(built)
                if built.key == *key && built.matrix.to_cols_array() == matrix.to_cols_array() =>
            {
                let mut geometry = built.geometry;
                geometry.shared = pooled;
                self.made_ready += 1;
                return Some(self.keep_built(
                    item.id,
                    built.key,
                    matrix,
                    Arc::new(geometry),
                    false,
                ));
            }
            Poll::Building => return None,
            Poll::Done(_) | Poll::None | Poll::Lost => {}
        }
        let mark = (item.id, key.mesh.cache_id());
        if self.readied != Some(mark) {
            if self.start_behind(item, matrix, key, (false, true)) {
                self.readied = Some(mark);
            } else {
                // The job taking the room may be collected later in this frame.
                self.waits_room |= self.behind.busy();
            }
        }
        None
    }

    /// Times a giant mesh's editable form was built ahead of its first
    /// edit (`made_ready`; tests).
    #[cfg(test)]
    pub fn made_ready_count(&self) -> u64 {
        self.made_ready
    }

    /// What item `id` shows while its geometry is built behind the
    /// frames: the geometry it had, through the matrix that brings it to
    /// `matrix`.
    fn meanwhile(&self, id: u64, matrix: DMat4) -> Option<Drawn> {
        let entry = self.items.get(&id)?;
        let d = delta(matrix, entry.matrix, true)?;
        Some((entry.geometry.clone(), entry.generation, None, d))
    }

    /// `item`'s geometry built at `matrix`: what is cached, an edit
    /// patched into it, or a new build. `pooled`: `matrix` is the mesh's
    /// own space, and other items may draw the lists
    /// (`ItemGeometry::shared`).
    fn drawn_at(
        &mut self,
        item: &Item,
        matrix: DMat4,
        key: Key,
        inputs: &BuildInputs,
        live: bool,
        pooled: bool,
    ) -> Option<Drawn> {
        if let Some(drawn) = self.reused(item, &key, matrix, live) {
            let ready = self.made_ready(item, matrix, &key, inputs, pooled);
            return Some(ready.unwrap_or(drawn));
        }
        // An edit: the item's mesh and/or polygon selection changed,
        // nothing else. Its lists are then kept for the next edit to patch
        // (`release`); an item built for any other reason gives them back
        // once the graphics card holds them.
        let edited = self.is_edit(item.id, &key, matrix);
        let key = if edited {
            match self.patched_edit(item, matrix, key, inputs) {
                ControlFlow::Break(drawn) => return Some(drawn),
                ControlFlow::Continue(key) => key,
            }
        } else {
            key
        };
        // A mesh nobody is editing: its fill by corner numbers (a small
        // one's in the shared buffers, gpu_arena.rs `Store::SharedIndexed`).
        // One being edited (or just edited: `edited` builds it to be
        // patched) keeps plain triangles.
        let patchable = match self.indexing {
            Some(editing) => edited || (editing && self.active.contains(&item.id)),
            None => true,
        };
        let big = polygons(item) >= OWN_SPACE_POLYGONS;
        // Built ahead on every core (`prebuild`) for this key and place.
        if let Some(built) = self.prebuilt.remove(&item.id)
            && built.key == key
            && built.at == matrix
            && built.edited == edited
            && !big
        {
            let mut geometry = built.geometry;
            self.taken_ahead += 1;
            geometry.shared = pooled;
            return Some(self.keep_built(item.id, key, matrix, Arc::new(geometry), edited));
        }
        // A giant mesh: built behind the frames, which show it as it was
        // (or not yet) until it is there.
        let relooked = self
            .items
            .get(&item.id)
            .is_some_and(|e| e.key.materials != key.materials);
        let key =
            if self.builds_behind(item, inputs, relooked) && !self.moved_now(item, &key, edited) {
                let ways = (edited, patchable);
                match self.built_behind(item, matrix, key, inputs, live, pooled, ways) {
                    ControlFlow::Break(drawn) => return drawn,
                    ControlFlow::Continue(key) => key,
                }
            } else {
                key
            };
        // A material edit builds much of a many-part model again: a
        // frame's share now, the rest in the frames after it.
        // (One with nothing to show meanwhile is built now.)
        if relooked
            && self.waits_relook(item)
            && let Some(old) = self.meanwhile(item.id, matrix)
        {
            return Some(old);
        }
        let mut geometry = build(
            item,
            matrix,
            &key.selected,
            inputs.smooth,
            inputs.patches,
            inputs.smoothing,
            &key.materials,
            per_stroke(polygons(item), patchable, self.wire_limit()),
            !patchable && indexes_fills(),
        );
        geometry.shared = pooled;
        Some(self.keep_built(item.id, key, matrix, Arc::new(geometry), edited))
    }

    /// Another item's shared lists for the mesh and look `item` shows,
    /// taken as `item`'s own instead of building them again: a Mesh
    /// Instance, or a copy that still shares its source's mesh. Gives the
    /// key back when there are none to take.
    fn adopted(
        &mut self,
        item: &Item,
        key: Key,
        on_card: &dyn Fn(u64) -> bool,
    ) -> ControlFlow<Drawn, Key> {
        let found = self.sharer(item.id, &key).and_then(|from| {
            let source = self.items.get(&from)?;
            // Lists given back can't be uploaded for one more item: the
            // card must still hold them.
            let usable = !source.geometry.released || on_card(source.generation);
            (usable && key.materials.same_looks(from, item.id, &item.mesh)).then(|| {
                (
                    source.geometry.clone(),
                    source.generation,
                    source.fill_corners,
                    source.pool,
                )
            })
        });
        let Some((geometry, generation, fill_corners, pool)) = found else {
            // Nothing to go back to: its copy is simply its own now, and
            // the one for others to take.
            if let Some(e) = self.items.get_mut(&item.id).filter(|e| e.own) {
                e.own = false;
                self.register(item.id);
            }
            return ControlFlow::Continue(key);
        };
        if !geometry.released {
            self.listed.insert(item.id);
        }
        self.adoptions += 1;
        self.put(
            item.id,
            Entry {
                key,
                matrix: DMat4::IDENTITY,
                geometry: geometry.clone(),
                generation,
                fill_corners,
                edited: None,
                pool,
                own: false,
            },
        );
        ControlFlow::Break((geometry, generation, None, glam::Mat4::IDENTITY))
    }

    /// An item other than `id` whose shared lists were built for `key`:
    /// the one registered for the mesh, or, when that one is gone or
    /// shows another mesh by now, any other (found once, then registered).
    fn sharer(&mut self, id: u64, key: &Key) -> Option<u64> {
        let addr = key.mesh.cache_id();
        let &from = self.by_mesh.get(&addr)?;
        let fits = |other: u64, e: &Entry| other != id && e.pool != 0 && e.key == *key;
        match self.items.get(&from) {
            Some(e) if e.key.mesh.cache_id() == addr => fits(from, e).then_some(from),
            _ => {
                let found = self
                    .items
                    .iter()
                    .find(|(other, e)| e.key.mesh.cache_id() == addr && fits(**other, e))
                    .map(|(other, _)| *other);
                match found {
                    Some(found) => self.by_mesh.insert(addr, found),
                    None => self.by_mesh.remove(&addr),
                };
                found
            }
        }
    }

    /// Caches `entry` as item `id`'s, keeping count of each pool's items.
    fn put(&mut self, id: u64, entry: Entry) {
        let pool = entry.pool;
        if pool != 0 {
            *self.pool_users.entry(pool).or_default() += 1;
        }
        if let Some(old) = self.items.insert(id, entry) {
            leave(&mut self.pool_users, old.pool);
        }
    }

    /// Registers item `id`'s shared lists as the ones to take for its
    /// mesh, unless they carry a polygon selection of its own.
    fn register(&mut self, id: u64) {
        let Some(e) = self.items.get(&id) else {
            return;
        };
        // Nor a copy an edit set apart (`Entry::own`): the others would
        // join it, and its next edit would have to copy the lists again.
        if e.pool == 0 || e.own || e.key.selected.is_some() {
            return;
        }
        self.by_mesh.insert(e.key.mesh.cache_id(), id);
        // Meshes no longer shown leave their lines behind.
        if self.by_mesh.len() > 2 * self.pool_users.len() + BY_MESH_SLACK {
            let items = &self.items;
            self.by_mesh.retain(|addr, id| {
                items
                    .get(id)
                    .is_some_and(|e| e.pool != 0 && e.key.mesh.cache_id() == *addr)
            });
        }
    }

    /// The other items drawing item `id`'s lists, and whether they follow
    /// an edit that leaves it showing the mesh at `addr` with the same
    /// polygon selection as before (`same_selection`).
    fn others(&self, id: u64, addr: usize, same_selection: bool) -> Others {
        let pool = self.items.get(&id).map_or(0, |e| e.pool);
        if self.pool_users.get(&pool).is_none_or(|&n| n < 2) {
            return Others::None;
        }
        let others: Vec<u64> = self
            .items
            .iter()
            .filter(|(other, e)| **other != id && e.pool == pool)
            .map(|(other, _)| *other)
            .collect();
        let follow = same_selection
            && others
                .iter()
                .all(|o| self.shown.get(o).is_some_and(|s| s.0 == addr));
        match others.first() {
            None => Others::None,
            Some(_) if follow => Others::Follow(others),
            Some(&first) => Others::Stay(first),
        }
    }

    /// The cached geometry when nothing it depends on changed: as it is,
    /// or, when only its placement did, through a matrix (`delta`).
    fn reused(&mut self, item: &Item, key: &Key, matrix: DMat4, live: bool) -> Option<Drawn> {
        let entry = self.items.get(&item.id).filter(|e| e.key == *key)?;
        if let Some(d) = delta(matrix, entry.matrix, live) {
            return Some((entry.geometry.clone(), entry.generation, None, d));
        }
        // Only its placement changed and nothing is live: rebuilt at
        // its new place, within the frame's budget; past it, drawn
        // through a matrix for now and rebuilt on a later frame.
        if self.settle_pass.is_some() {
            let faces = polygons(item);
            if faces > self.settle_budget
                && self.settle_budget < SETTLE_POLYGONS
                && let Some(d) = delta(matrix, entry.matrix, true)
            {
                self.deferred = true;
                return Some((entry.geometry.clone(), entry.generation, None, d));
            }
            self.settle_budget = self.settle_budget.saturating_sub(faces);
        }
        None
    }

    /// Whether drawing item `id` with `key` at `matrix` is an edit of what
    /// is cached: its mesh and/or polygon selection changed, nothing else.
    fn is_edit(&self, id: u64, key: &Key, matrix: DMat4) -> bool {
        self.items.get(&id).is_some_and(|entry| {
            entry.key.budget_wire == key.budget_wire
                && entry.key.patched == key.patched
                && entry.matrix.to_cols_array() == matrix.to_cols_array()
                && entry.key.subdivision == key.subdivision
                && entry.key.smoothing == key.smoothing
                && entry.key.palette == key.palette
                && entry.key.materials == key.materials
                && entry.key.elements == key.elements
                && entry.key.show_locked == key.show_locked
                && entry.key.tints == key.tints
        })
    }

    /// The polygons an edit (`is_edit`) of `entry`'s item changed: those
    /// near the moved points and those whose selection state changed (a
    /// paint-select drag adds one at a time). `None` when the cached lists
    /// can't be patched: they were given back, or the change isn't one a
    /// patch can follow.
    fn edit_polygons(entry: &Entry, item: &Item, key: &Key, smooth: bool) -> Option<Vec<usize>> {
        // Lists given back, a fill stored by corner numbers or a wire
        // kept per stroke without its polygons' blocks have no
        // per-polygon blocks to rewrite.
        if !entry.geometry.patchable() {
            return None;
        }
        // A Static Mesh is never edited: a new stamp is a new mesh.
        let (Some(old), Some(_)) = (entry.key.mesh.open(), key.mesh.open()) else {
            return None;
        };
        // Weight edits don't move points: the weight tint rebuilds.
        let weights_kept = key.tints.weights.as_ref().is_none_or(|name| {
            old.attributes.point_weights.get(name) == item.mesh.attributes.point_weights.get(name)
        });
        let map_kept = key.tints.vertex_map.as_ref().is_none_or(|fill| {
            Shared::same(&old.attributes, &item.mesh.attributes)
                || VertexMap::of(old, Some(fill)) == VertexMap::of(&item.mesh, Some(fill))
        });
        // UV distortion is against the whole map's ratio, so any mesh
        // change can recolour every polygon: rebuild.
        if !weights_kept || !map_kept || (key.tints.distortion && entry.key.mesh != key.mesh) {
            return None;
        }
        let mut dirty = operandi_core::subdivision::dirty_faces(old, &item.mesh)?;
        let uv_dirty = uv_dirty_faces(old, &item.mesh)?;
        let look_dirty = look_dirty_faces(old, &item.mesh)?;
        let changed = selection_changes(&entry.key.selected, &key.selected, polygons(item))?;
        if !changed.is_empty() || !uv_dirty.is_empty() || !look_dirty.is_empty() {
            dirty.extend(uv_dirty);
            dirty.extend(look_dirty);
            dirty.extend(changed);
            dirty.sort_unstable();
            dirty.dedup();
        }
        // A subdivision surface's smooth normals reach one polygon
        // further: pieces next to the moved ones share their points.
        if smooth && !dirty.is_empty() {
            let around = item.mesh.point_faces();
            let mut wider = dirty.clone();
            for &f in &dirty {
                for &v in &item.mesh.faces[f].vertices {
                    wider.extend(around.of(v).iter().map(|&g| g as usize));
                }
            }
            wider.sort_unstable();
            wider.dedup();
            dirty = wider;
        }
        Some(dirty)
    }

    /// An edit drawn by rewriting only the changed polygons' blocks
    /// (`edit_polygons`) in the cached lists. Patches: moved points come
    /// with the updated net (its changed chunks go up); a selection change
    /// rewrites the changed polygons' looks. Goes on with `key` when the
    /// lists can't be patched (given back, or a block changed size): built
    /// again, once, and kept.
    fn patched_edit(
        &mut self,
        item: &Item,
        matrix: DMat4,
        key: Key,
        inputs: &BuildInputs,
    ) -> ControlFlow<Drawn, Key> {
        let Some(entry) = self.items.get(&item.id) else {
            return ControlFlow::Continue(key);
        };
        let Some(dirty) = Self::edit_polygons(entry, item, &key, inputs.smooth.is_some()) else {
            return ControlFlow::Continue(key);
        };
        let same_selection = entry.key.selected == key.selected;
        // Shared lists: the other items drawing them follow the edit, or
        // this one leaves them with a copy (`Others`).
        let others = self.others(item.id, key.mesh.cache_id(), same_selection);
        if let Others::Follow(ids) = &others {
            // Their holds go, so the lists are patched, not copied.
            for id in ids {
                if let Some(e) = self.items.get_mut(id) {
                    e.geometry = self.vacant.clone();
                }
            }
        }
        let Some(entry) = self.items.get_mut(&item.id) else {
            return ControlFlow::Continue(key);
        };
        let from = entry.generation;
        let geometry = Arc::make_mut(&mut entry.geometry);
        let Some(work) = patch(
            geometry,
            item,
            matrix,
            &key.selected,
            inputs.smooth,
            inputs.patches,
            inputs.smoothing,
            &key.materials,
            &dirty,
            same_selection,
        ) else {
            // Built again: the others take that build when they draw.
            if let Others::Follow(ids) = others {
                for id in ids {
                    self.forget(id);
                }
            }
            return ControlFlow::Continue(key);
        };
        // The clusters were measured before the points moved.
        let features = geometry.keep_clusters(&dirty);
        self.patched_pieces += work.pieces;
        self.patch_piece_normals += work.piece_normals;
        let ranges = Patch {
            from,
            fill: dirty
                .iter()
                .map(|&f| geometry.fill_ranges[f].clone())
                .collect(),
            edges: dirty
                .iter()
                .map(|&f| geometry.edge_ranges[f].clone())
                .collect(),
            highlight: work.highlight,
            highlight_ranges: work.highlight_ranges,
            features,
        };
        self.next_generation = fresh_generation();
        self.patches += 1;
        self.patched_polygons += dirty.len() as u64;
        let generation = self.next_generation;
        let edited = self.settle_pass.or(Some(0));
        let was = entry.key.mesh.cache_id();
        entry.generation = generation;
        entry.key = key;
        entry.edited = edited;
        let (geometry, mesh) = (entry.geometry.clone(), entry.key.mesh.clone());
        match others {
            Others::None => {}
            Others::Follow(ids) => {
                for id in ids {
                    if let Some(e) = self.items.get_mut(&id) {
                        e.geometry = geometry.clone();
                        e.generation = generation;
                        e.key.mesh = mesh.clone();
                        e.edited = edited;
                        self.listed.insert(id);
                    }
                }
            }
            Others::Stay(other) => {
                // A pool of its own; the card's copy is the others' too,
                // so the whole copy goes up instead of the changed blocks.
                self.forks += 1;
                leave(&mut self.pool_users, entry.pool);
                entry.pool = generation;
                entry.own = true;
                self.pool_users.insert(generation, 1);
                if self.by_mesh.get(&was) == Some(&item.id) {
                    self.by_mesh.insert(was, other);
                }
                return ControlFlow::Break((geometry, generation, None, glam::Mat4::IDENTITY));
            }
        }
        self.register(item.id);
        ControlFlow::Break((geometry, generation, Some(ranges), glam::Mat4::IDENTITY))
    }

    /// Caches item `id`'s freshly built `geometry` under a new generation.
    fn keep_built(
        &mut self,
        id: u64,
        key: Key,
        matrix: DMat4,
        geometry: Arc<ItemGeometry>,
        edited: bool,
    ) -> Drawn {
        self.full_builds += 1;
        self.next_generation = fresh_generation();
        let generation = self.next_generation;
        self.listed.insert(id);
        self.pending += geometry.bytes();
        self.put(
            id,
            Entry {
                key,
                matrix,
                fill_corners: geometry.fill_corners(),
                geometry: geometry.clone(),
                generation,
                edited: edited.then(|| self.settle_pass.unwrap_or(0)),
                // Shared lists start a pool, which other items join.
                pool: if geometry.shared { generation } else { 0 },
                own: false,
            },
        );
        self.register(id);
        (geometry, generation, None, glam::Mat4::IDENTITY)
    }

    /// Starts frame `pass` (egui's pass number): placement-only rebuilds get
    /// a fresh budget. Several views drawing in one frame share it.
    pub fn begin_frame(&mut self, pass: u64) {
        if self.settle_pass != Some(pass) {
            // Sets nobody asked for last frame (the selection went away).
            let last = self.settle_pass;
            self.picked_sets.retain(|_, m| m.pass == last);
            self.settle_pass = Some(pass);
            self.settle_budget = SETTLE_POLYGONS;
            self.deferred = false;
        }
    }
    /// `faces` (item `id`'s selected polygons, in the selection's order) as
    /// a set: the one handed out last frame while the list is unchanged,
    /// so an unchanged selection costs one pass over the list instead of
    /// building a tree of it every frame.
    pub fn picked_set(&mut self, id: u64, faces: &[u32]) -> PickedSet {
        let pass = self.settle_pass;
        match self.picked_sets.get_mut(&id) {
            Some(memo) if memo.from == faces => {
                memo.pass = pass;
                memo.set.clone()
            }
            _ => {
                let set: PickedSet = Arc::new(faces.iter().copied().collect());
                self.picked_sets.insert(
                    id,
                    PickedMemo {
                        from: faces.to_vec(),
                        set: set.clone(),
                        pass,
                    },
                );
                set
            }
        }
    }
    /// Whether an item still waits to be rebuilt at its new place (draw
    /// another frame).
    pub fn deferred(&self) -> bool {
        self.deferred
    }

    /// How many times geometry has been fully built (speed guards and
    /// Window > Frame Time).
    pub fn builds(&self) -> u64 {
        self.full_builds
    }

    /// Whether any item's lists are held (`release` may give some back).
    pub fn lists_held(&self) -> bool {
        !self.listed.is_empty()
    }

    /// Bytes of lists built since the last `release`: the viewport uploads
    /// and releases every few hundred megabytes while it builds a big
    /// scene (view_ui.rs).
    pub fn pending_bytes(&self) -> u64 {
        self.pending
    }

    /// Gives back the lists of the items the graphics card now holds
    /// (`holds(item, generation)`): after the upload they are only read to
    /// patch an edit, and they were over half of a big scene's memory
    /// (about 1.2 to 2.2 KB a quad here beside the card's 1 KB;
    /// big-scene-perf, 2026-11-29).
    ///
    /// Kept, so drags, brushes and posed skins still patch: the `active`
    /// meshes' lists, and those of an item an edit rebuilt or patched in
    /// the last `WARM_FRAMES` frames (`Entry::edited`), up to `budget`
    /// bytes in all, the most recently edited first (that one always).
    /// The first edit of an item whose lists are gone builds it once more.
    ///
    /// Of `active`, only the meshes this frame held ready to edit
    /// (`begin_items`) count: past `READY_TO_EDIT_POLYGONS` the other
    /// selected meshes are built in the light form no edit patches, so
    /// keeping their lists bought nothing and held up to `budget` bytes
    /// (an eighth of the computer's memory) for a scene loaded with
    /// everything selected.
    pub fn release(
        &mut self,
        holds: impl Fn(u64, u64) -> bool,
        active: &std::collections::HashSet<u64>,
        budget: u64,
    ) {
        self.pending = 0;
        if self.listed.is_empty() {
            return;
        }
        let now = self.settle_pass.unwrap_or(0);
        let active: operandi_core::fxhash::FxHashSet<u64> = active
            .iter()
            .copied()
            .filter(|id| self.active.contains(id))
            .collect();
        // The Mesh Instances of an item being edited keep their lists
        // too: an edit that reaches them patches the lists
        // (`Others::Follow`) instead of building them again each time.
        let edited: operandi_core::fxhash::FxHashSet<u64> = active
            .iter()
            .filter_map(|id| self.shown.get(id).map(|s| s.1))
            .collect();
        let instanced = |id: &u64| self.shown.get(id).is_some_and(|s| edited.contains(&s.1));
        // (last edit, latest first; bytes; item) of those worth keeping.
        let mut wanted = Vec::new();
        let mut go = Vec::new();
        for &id in &self.listed {
            match self.items.get(&id) {
                Some(e) if !e.geometry.released => {
                    let warm = e
                        .edited
                        .is_some_and(|at| now.saturating_sub(at) <= WARM_FRAMES);
                    if warm || active.contains(&id) || instanced(&id) {
                        wanted.push((std::cmp::Reverse(e.edited), e.geometry.bytes(), id));
                    } else {
                        go.push(id);
                    }
                }
                _ => go.push(id),
            }
        }
        wanted.sort_unstable();
        let mut kept = 0u64;
        // Lists several items draw count once, and stay for all of them.
        let mut staying = std::collections::HashSet::new();
        for (i, &(_, bytes, id)) in wanted.iter().enumerate() {
            let lists = self.items.get(&id).map(|e| Arc::as_ptr(&e.geometry));
            if lists.is_some_and(|l| staying.contains(&l)) {
                continue;
            }
            if i > 0 && kept.saturating_add(bytes) > budget {
                go.push(id);
            } else {
                kept = kept.saturating_add(bytes);
                staying.extend(lists);
            }
        }
        for id in go {
            match self.items.get_mut(&id) {
                Some(e) if staying.contains(&Arc::as_ptr(&e.geometry)) => continue,
                Some(e) if !e.geometry.released => {
                    // Not on the card yet: asked again next time.
                    if !holds(id, e.generation) {
                        continue;
                    }
                    e.geometry = Arc::new(e.geometry.husk());
                    self.releases += 1;
                }
                _ => {}
            }
            self.listed.remove(&id);
        }
    }

    /// The item's cached geometry as it is now (after a `release`, without
    /// its lists).
    pub fn geometry(&self, item: u64) -> Option<Arc<ItemGeometry>> {
        self.items.get(&item).map(|e| e.geometry.clone())
    }

    /// Whether `item` has been built (its geometry is cached here, with
    /// or without its lists).
    pub fn holds(&self, item: u64) -> bool {
        self.items.contains_key(&item)
    }

    /// Tests: how many items have been built.
    #[cfg(test)]
    pub fn held_count(&self) -> usize {
        self.items.len()
    }

    /// The generation of `item`'s geometry if its lists were given back:
    /// the graphics card must hold it (else `forget`).
    pub fn released(&self, item: u64) -> Option<u64> {
        self.items
            .get(&item)
            .filter(|e| e.geometry.released)
            .map(|e| e.generation)
    }

    /// Drops `item`'s cached geometry: built again when next drawn (the
    /// graphics card lost the copy its lists were given back for).
    pub fn forget(&mut self, item: u64) {
        self.parked.remove(&item);
        if let Some(old) = self.items.remove(&item) {
            leave(&mut self.pool_users, old.pool);
        }
        self.listed.remove(&item);
    }

    /// Times an item drew another's shared lists instead of building its
    /// own, and times an edit of one item copied shared lists (tests).
    #[cfg(test)]
    pub fn sharing(&self) -> (u64, u64) {
        (self.adoptions, self.forks)
    }

    /// How many items' lists have been given back (tests).
    #[cfg(test)]
    pub fn releases(&self) -> u64 {
        self.releases
    }

    /// CPU-side drawing lists in the process memory readout, counted once
    /// per shared geometry. The card budget uses the driver's GPU reading.
    pub fn bytes(&self) -> u64 {
        let mut seen = std::collections::HashSet::new();
        self.items
            .values()
            .filter(|e| seen.insert(Arc::as_ptr(&e.geometry)))
            .map(|e| e.geometry.bytes())
            .sum()
    }

    /// Bytes the cached geometry holds, as (name, used, reserved) per list,
    /// over every item (perf_big_scenes_tests.rs).
    #[cfg(test)]
    pub fn cache_bytes(&self) -> Vec<(&'static str, usize, usize)> {
        use std::mem::size_of;
        let mut out = vec![
            ("fill", 0, 0),
            ("edges", 0, 0),
            ("highlight", 0, 0),
            ("ranges", 0, 0),
        ];
        let mut seen = std::collections::HashSet::new();
        for e in self.items.values() {
            if !seen.insert(Arc::as_ptr(&e.geometry)) {
                continue;
            }
            let g = &e.geometry;
            let w = size_of::<WorldVertex>();
            let s = size_of::<EdgeVertex>();
            let r = size_of::<std::ops::Range<usize>>();
            for (k, used, cap) in [
                (0, g.fill.len() * w, g.fill.capacity() * w),
                (
                    1,
                    (g.edges.len() + g.strokes.len()) * s,
                    (g.edges.capacity() + g.strokes.capacity()) * s,
                ),
                (
                    2,
                    (g.highlight.len() + g.highlight_strokes.len()) * s,
                    (g.highlight.capacity() + g.highlight_strokes.capacity()) * s,
                ),
                (
                    3,
                    (g.fill_ranges.len() + g.edge_ranges.len() + g.highlight_ranges.len()) * r,
                    (g.fill_ranges.capacity()
                        + g.edge_ranges.capacity()
                        + g.highlight_ranges.capacity())
                        * r,
                ),
            ] {
                out[k].1 += used;
                out[k].2 += cap;
            }
        }
        out.push(("items", self.items.len(), seen.len()));
        // Items drawn through GPU patches (subd_gpu.rs), and their triangles.
        let patched = self
            .items
            .values()
            .filter_map(|e| e.geometry.patches.as_ref());
        out.push((
            "patched_items/triangles",
            patched.clone().count(),
            patched.map(|p| p.net.triangles() as usize).sum(),
        ));
        out
    }

    /// Triangles in `item`'s cached fill: what the views draw for it
    /// (subdivision included). `None` when the item isn't held here, or the
    /// fill was built for another mesh, subdivision level or hidden
    /// geometry (a step the views haven't drawn yet: the memory watch
    /// can read before they do). Constant time: a pointer and a
    /// few small compares, and the fill is a plain triangle list.
    pub fn drawn_triangles(&self, item: &Item) -> Option<u64> {
        let e = self.items.get(&item.id)?;
        let current = e.key.elements == item.elements && self.same_surface(item);
        current.then_some(
            (e.fill_corners / 3) as u64
                + e.geometry.patches.as_ref().map_or(0, |p| p.net.triangles()),
        )
    }

    /// The triangles the views draw for `item` and whether they are held
    /// here (`drawn_triangles`); otherwise counted from its polygons,
    /// remembered until its mesh or subdivision settings change.
    pub fn triangles(&self, item: &Item) -> (u64, bool) {
        if let Some(t) = self.drawn_triangles(item) {
            return (t, true);
        }
        let settings = item.subdivision.clone().unwrap_or_default();
        let stamp = item.mesh.stamp();
        let mut counted = self.counted.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((s, k, t)) = counted.get(&item.id)
            && *s == stamp
            && *k == settings
        {
            return (*t, false);
        }
        let t = operandi_core::subdivision::drawn_triangles(&item.mesh, &settings);
        counted.insert(item.id, (stamp, settings, t));
        (t, false)
    }

    /// What the graphics memory watch counts for `item` (gpu_memory.rs):
    /// its drawn triangles, except that smooth polygons drawn as patches
    /// count a quarter of a triangle a patch instead of the triangles the
    /// card samples from it (a patch is about 140 bytes, a stored triangle
    /// about 600). `lean`: the scene is a big one, where a mesh not built
    /// yet will draw as patches if it can (subdivision_view.rs `plan`);
    /// `edited`: the item is one being edited, whose Catmull-Clark
    /// polygons keep the stored surface even then (`SubdivisionCache::
    /// patches`). `sharers`: how many shown items show this item's mesh,
    /// itself included; a small mesh's patches are on the card once for
    /// all of them (subd_gpu.rs `NetLists`), so each counts its share of
    /// them and what it adds of its own (`own_weight`).
    pub fn weight(&self, item: &Item, lean: bool, edited: bool, sharers: u64) -> (u64, bool) {
        let patched = |triangles: u64, sampled: u64, patches: u64, level: u8| {
            let whole = patches / 4;
            let small = patches
                <= u64::from(crate::subd_gpu::SMALL_CLUSTERS)
                    * u64::from(operandi_core::subdivision::patches::fill_per_cluster(level));
            let patches = if sharers > 1 && small {
                (whole.div_ceil(sharers) + own_weight(item)).min(whole)
            } else {
                whole
            };
            triangles.saturating_sub(sampled) + patches
        };
        if let Some(e) = self.items.get(&item.id)
            && let Some(triangles) = self.drawn_triangles(item)
        {
            return match &e.geometry.patches {
                Some(p) => (
                    patched(
                        triangles,
                        p.net.triangles(),
                        p.net.patches.len() as u64,
                        p.net.level,
                    ),
                    true,
                ),
                // Shared lists are on the card once for their items.
                None => {
                    let users = self.pool_users.get(&e.pool).copied().unwrap_or(1);
                    (triangles.div_ceil(u64::from(users.max(1))), true)
                }
            };
        }
        let (triangles, _) = self.triangles(item);
        // Not built yet: a big mesh's lists will be shared by the items
        // that show it (`OWN_SPACE_POLYGONS`).
        let triangles = if polygons(item) >= OWN_SPACE_POLYGONS {
            triangles.div_ceil(sharers.max(1))
        } else {
            triangles
        };
        if !lean || !item.elements.locked.is_empty() {
            return (triangles, false);
        }
        let settings = item.subdivision.clone().unwrap_or_default();
        let levels = (settings.subdivision_level, settings.catmull_clark_level);
        let stamp = item.mesh.stamp();
        let mut patches = self.patch_counts.lock().unwrap_or_else(|e| e.into_inner());
        let (count, level, polygonal) = match patches.get(&(stamp, levels)) {
            Some(n) => *n,
            None => {
                use operandi_core::subdivision::patches::{
                    POLYGONAL_LEVEL, Scheme, patch_count, scheme,
                };
                let n = match scheme(&item.mesh, &settings) {
                    Some(Scheme::Curved) => {
                        (patch_count(&item.mesh), settings.subdivision_level, false)
                    }
                    Some(Scheme::Polygonal) => (patch_count(&item.mesh), POLYGONAL_LEVEL, true),
                    None => (0, 0, false),
                };
                if patches.len() >= PATCH_COUNTS {
                    patches.clear();
                }
                patches.insert((stamp, levels), n);
                n
            }
        };
        if polygonal && edited {
            return (triangles, false);
        }
        // Each patch is L² quads of the count.
        let sampled = count * 2 * u64::from(level).pow(2);
        (patched(triangles, sampled, count, level), false)
    }

    /// Cage polygons rewritten by patches so far (Frame Time).
    pub fn patched_polygons(&self) -> u64 {
        self.patched_polygons
    }

    /// How many times moved polygons were patched (tests).
    #[cfg(test)]
    pub fn patches(&self) -> u64 {
        self.patches
    }

    /// The item's cached geometry and the selection it was drawn with
    /// (tests compare it with a fresh build).
    #[cfg(test)]
    #[allow(clippy::type_complexity)]
    pub fn cached(&self, id: u64) -> Option<(Arc<ItemGeometry>, Option<Picked>)> {
        self.items
            .get(&id)
            .map(|e| (e.geometry.clone(), e.key.selected.clone()))
    }

    /// Smooth pieces rewritten by patches, and piece normals computed for
    /// them (speed guards).
    #[cfg(test)]
    pub fn patch_piece_work(&self) -> (u64, u64) {
        (self.patched_pieces, self.patch_piece_normals)
    }

    /// Whether the geometry held for `item` was built from its mesh as it
    /// is now, at its subdivision settings, whatever was hidden or locked
    /// then. Constant time, like `drawn_triangles`.
    fn same_surface(&self, item: &Item) -> bool {
        self.items.get(&item.id).is_some_and(|e| {
            e.key.mesh == KeyMesh::of(item)
                && e.key
                    .subdivision
                    .as_ref()
                    .is_none_or(|s| *s == item.subdivision.clone().unwrap_or_default())
        })
    }

    /// The scene's items the drawing view doesn't show (an eye turned
    /// off, Show Meshes off in this view) whose geometry here is still
    /// theirs (`drawn_triangles`), none while `room` is false: `retain`
    /// keeps them, and the graphics card their buffers
    /// (gpu.rs `park`), so showing one again draws at once. Building a
    /// mesh of tens of millions of triangles again took half a minute
    /// (a tester's scene, 2026-12-04), and two views of which one hid
    /// the meshes built every item again each frame.
    ///
    /// So does a shown item whose every polygon is hidden: the views skip
    /// it (view_world.rs `add_items`), and Unhide finds the geometry it
    /// had before, where building a 20-million-triangle mesh again took 8
    /// to 27 seconds (huge-scene baseline, 2026-12-06).
    pub fn park<'a>(
        &mut self,
        items: impl Iterator<Item = &'a Item>,
        shown: &operandi_core::fxhash::FxHashSet<u64>,
        room: bool,
    ) -> &BTreeSet<u64> {
        let mut parked = std::mem::take(&mut self.parked);
        parked.clear();
        if room {
            parked.extend(
                items
                    .filter(|i| {
                        if shown.contains(&i.id) {
                            // Shown, but with nothing to draw
                            // (`hidden_whole`): what it had built waits
                            // for Unhide.
                            hidden_whole(i) && self.same_surface(i)
                        } else {
                            self.drawn_triangles(i).is_some()
                        }
                    })
                    .map(|i| i.id),
            );
        }
        self.parked = parked;
        &self.parked
    }

    /// Whether anything is parked (`park`).
    pub fn any_parked(&self) -> bool {
        !self.parked.is_empty()
    }

    /// The parked items (`park`).
    pub fn parked_items(&self) -> impl Iterator<Item = u64> + '_ {
        self.parked.iter().copied()
    }

    /// Whether `item` is kept built though no view draws it (`park`).
    pub fn parked(&self, item: u64) -> bool {
        self.parked.contains(&item)
    }

    /// Forget items no longer drawn, but for the parked ones (`park`).
    pub fn retain(&mut self, live: &operandi_core::fxhash::FxHashSet<u64>) {
        if !self.parked.is_empty() {
            let parked = std::mem::take(&mut self.parked);
            let users = &mut self.pool_users;
            self.items.retain(|id, e| {
                let kept = live.contains(id) || parked.contains(id);
                if !kept {
                    leave(users, e.pool);
                }
                kept
            });
            self.listed
                .retain(|id| live.contains(id) || parked.contains(id));
            self.dots.retain(|id, _| live.contains(id));
            self.seams.retain(|id, _| live.contains(id));
            self.parked = parked;
            return;
        }
        // Nothing to forget (every frame of a steady scene): no tree lookups.
        let kept = |len: usize| len <= live.len();
        if kept(self.items.len())
            && kept(self.dots.len())
            && kept(self.seams.len())
            && self
                .items
                .keys()
                .chain(self.dots.keys())
                .chain(self.seams.keys())
                .all(|id| live.contains(id))
        {
            return;
        }
        let users = &mut self.pool_users;
        self.items.retain(|id, e| {
            let kept = live.contains(id);
            if !kept {
                leave(users, e.pool);
            }
            kept
        });
        self.listed.retain(|id| live.contains(id));
        self.dots.retain(|id, _| live.contains(id));
        self.seams.retain(|id, _| live.contains(id));
    }

    /// The item's UV seam strokes (Show UV Seam), rebuilt when its mesh or
    /// placement changes. Only views with the toggle on ask, so the cost
    /// (a pass over the edges) is opt-in.
    /// Returns the strokes, their generation and the matrix to draw them
    /// through (`delta`).
    pub fn seams(
        &mut self,
        item: &Item,
        matrix: DMat4,
        live: bool,
    ) -> (Arc<Vec<EdgeVertex>>, u64, glam::Mat4) {
        let key = SeamKey {
            mesh: MeshRef(item.mesh.shared().clone()),
            palette: crate::theme::viewport_generation(),
        };
        if let Some(entry) = self.seams.get(&item.id)
            && entry.key == key
            && let Some(d) = delta(matrix, entry.matrix, live)
        {
            return (entry.seams.clone(), entry.generation, d);
        }
        let mut out = Vec::new();
        // UV breaks, and the edges marked in seam maps (Cut Map, UVT-101):
        // both are where the map is or will be cut.
        let mut edges: std::collections::BTreeSet<(u32, u32)> =
            uv_seams(&item.mesh).into_iter().collect();
        for name in operandi_core::uv_seams::seam_maps(&item.mesh) {
            edges.extend(operandi_core::uv_seams::seam_edges(&item.mesh, &name));
        }
        for (a, b) in edges {
            let (pa, pb) = (
                matrix.transform_point3(item.mesh.vertices[a as usize]),
                matrix.transform_point3(item.mesh.vertices[b as usize]),
            );
            stroke_width(&mut out, pa, pb, 2., palette::uv_seam());
        }
        self.next_generation = fresh_generation();
        let generation = self.next_generation;
        let seams = Arc::new(out);
        self.seams.insert(
            item.id,
            SeamEntry {
                key,
                matrix,
                seams: seams.clone(),
                generation,
            },
        );
        (seams, generation, glam::Mat4::IDENTITY)
    }

    /// The active item's point dots (MV-C03 rules), rebuilt only when the
    /// mesh, placement, mode or point selection changes. Occlusion is the
    /// depth test against the drawn surface, on the graphics card. Also
    /// returns the matrix to draw them through (`delta`).
    #[allow(clippy::too_many_arguments)]
    pub fn dots(
        &mut self,
        item: &Item,
        matrix: DMat4,
        vertex_mode: bool,
        all: bool,
        locked_points: bool,
        selected: &[u32],
        mirror: &BTreeSet<u32>,
        radii: [f32; 2],
        live: bool,
        // Where the points show when not on the cage (a smooth surface,
        // `Operandi::shown_points`); asked only on a rebuild.
        shown: &dyn Fn() -> Option<Vec<DVec3>>,
        topology: Option<TopologyDots>,
    ) -> (Arc<Vec<DotVertex>>, u64, glam::Mat4) {
        let key = DotKey {
            mesh: MeshRef(item.mesh.shared().clone()),
            vertex_mode,
            all,
            selected: selected.to_vec(),
            mirror: mirror.clone(),
            palette: crate::theme::viewport_generation(),
            radii: radii.map(f32::to_bits),
            elements: item.elements.clone(),
            locked: locked_points && show_locked(),
            smooth: operandi_core::subdivision::slot_has_smooth(&item.mesh)
                .then(|| item.subdivision.clone().unwrap_or_default()),
            topology,
        };
        if let Some(entry) = self.dots.get_mut(&item.id)
            && (entry.key == key || dots_still_match(entry, &key))
            && let Some(d) = delta(matrix, entry.matrix, live)
        {
            entry.key = key;
            return (entry.dots.clone(), entry.generation, d);
        }
        // HID-03 hidden points draw nothing; LCK-23 locked points draw in
        // the locked colour. Worked out only on a rebuild: it is a pass
        // over the whole mesh.
        let protection = operandi_core::Protection::of(&item.mesh, &item.elements);
        let hidden = |i: usize| protection.as_ref().is_some_and(|p| p.vertex_hidden[i]);
        let locked =
            |i: usize| key.locked && protection.as_ref().is_some_and(|p| p.vertex_locked[i]);
        let mesh = &item.mesh;
        let shown = shown();
        let points: &[DVec3] = shown.as_deref().unwrap_or(&mesh.vertices);
        let mut drawn = Vec::new();
        let mut chosen = vec![false; mesh.vertices.len()];
        for &v in selected {
            if let Some(c) = chosen.get_mut(v as usize) {
                *c = true;
            }
        }
        let used = (!vertex_mode && !all).then(|| {
            let mut used = vec![false; mesh.vertices.len()];
            for face in &mesh.faces {
                for &v in &face.vertices {
                    used[v as usize] = true;
                }
            }
            used
        });
        // Topology Mode: a point whose polygons all face away is hidden.
        let back = topology.and_then(|t| t.hide_back).map(|(at, perspective)| {
            let mut normal = vec![DVec3::ZERO; mesh.vertices.len()];
            let to_world = operandi_core::item_shear::normal_matrix(matrix);
            for f in 0..mesh.faces.len() {
                let n = to_world * mesh.normal(f);
                for &v in &mesh.faces[f].vertices {
                    if let Some(s) = normal.get_mut(v as usize) {
                        *s += n;
                    }
                }
            }
            (0..mesh.vertices.len())
                .map(|i| {
                    let to_eye = if perspective {
                        at - matrix.transform_point3(mesh.vertices[i])
                    } else {
                        -at
                    };
                    normal[i] != DVec3::ZERO && normal[i].dot(to_eye) < 0.
                })
                .collect::<Vec<bool>>()
        });
        let mut out = Vec::new();
        // Plain points first, selected ones on top.
        for pass in [false, true] {
            for (i, &v) in points.iter().enumerate() {
                if chosen[i] != pass
                    || hidden(i)
                    || back.as_ref().is_some_and(|b| b.get(i) == Some(&true))
                    || (!locked(i)
                        && (used.as_ref().is_some_and(|u| u[i])
                            || (vertex_mode && !all && !chosen[i])))
                {
                    continue;
                }
                let color = if chosen[i] && mirror.contains(&(i as u32)) {
                    palette::mirror_selection()
                } else if chosen[i] {
                    palette::selection()
                } else if locked(i) {
                    palette::locked()
                } else if let Some(t) = topology {
                    t.color
                } else {
                    palette::vertex()
                };
                drawn.push(i as u32);
                dot(
                    &mut out,
                    matrix.transform_point3(v),
                    if chosen[i] { radii[1] } else { radii[0] },
                    color,
                );
            }
        }
        self.next_generation = fresh_generation();
        let generation = self.next_generation;
        let dots = Arc::new(out);
        self.dots.insert(
            item.id,
            DotEntry {
                key,
                matrix,
                dots: dots.clone(),
                drawn,
                generation,
            },
        );
        (dots, generation, glam::Mat4::IDENTITY)
    }
}

/// The edges where the current UV map (the first one, provisional) breaks:
/// borders of its UV islands. An edge is one when only one of its polygon
/// sides has coordinates in the map, or its sides disagree. Operandi keeps
/// no separate seam data, so this is the seam.
pub fn uv_seams(mesh: &Mesh) -> Vec<(u32, u32)> {
    let map =
        operandi_core::vertex_map_order::first_uv_map_name(mesh).and_then(|n| mesh.uv_maps.get(n));
    let uv = |f: usize, c: usize| -> Option<glam::DVec2> {
        match map {
            Some(rows) => rows.get(f).and_then(|r| r.get(c).copied().flatten()),
            None => mesh.faces[f].uv.as_ref().and_then(|u| u.get(c).copied()),
        }
    };
    // Per edge (low, high): the sides' coordinates at (low, high).
    type Side = Option<(glam::DVec2, glam::DVec2)>;
    let mut sides: operandi_core::fxhash::FxHashMap<(u32, u32), Vec<Side>> = Default::default();
    for f in 0..mesh.faces.len() {
        if mesh.is_polyline(f) {
            continue;
        }
        let v = &mesh.faces[f].vertices;
        let n = v.len();
        for i in 0..n {
            let j = (i + 1) % n;
            let (a, b) = (v[i], v[j]);
            let side = uv(f, i).zip(uv(f, j));
            let side = if a <= b {
                side
            } else {
                side.map(|(x, y)| (y, x))
            };
            sides.entry((a.min(b), a.max(b))).or_default().push(side);
        }
    }
    let close = |x: glam::DVec2, y: glam::DVec2| x.distance_squared(y) < 1e-18;
    let mut out: Vec<(u32, u32)> = sides
        .into_iter()
        .filter(|(_, s)| {
            let mapped: Vec<_> = s.iter().flatten().collect();
            match mapped.split_first() {
                None => false,
                Some((first, rest)) => {
                    mapped.len() != s.len()
                        || s.len() == 1
                        || rest
                            .iter()
                            .any(|o| !close(first.0, o.0) || !close(first.1, o.1))
                }
            }
        })
        .map(|(e, _)| e)
        .collect();
    out.sort_unstable();
    out
}

/// One fill corner as `Source::face` works it out: its place, smooth
/// normal, vertex-map colour, unlit colour, UVs and tints.
type FaceCorner = (DVec3, DVec3, Color32, Color32, [f64; 2], Tint);

/// What `Source::face` works out once for a polygon, whichever way the
/// polygon is then drawn (patches, a smooth surface's pieces, or plain).
struct FaceLook {
    /// The fill's unlit colour; `None` draws only the sides (a highlight).
    lit_base: Option<Color32>,
    wire: Color32,
    highlighted: bool,
    /// The item's placement mirrors it, so triangles wind the other way.
    flip: bool,
    /// The material program drawing the polygon per pixel, if any.
    program: Option<Arc<Instance>>,
    /// The colour pattern evaluated at each corner, if any.
    pattern: Option<operandi_core::shader_eval::Expr>,
    /// The program draws the colour (`Instance::coloured`).
    coloured: bool,
    program_id: u32,
    /// World normals back into the item's own space.
    to_local_normal: glam::DMat3,
    /// The polygon fills as selected, and with a highlight colour.
    selected: bool,
    highlight: bool,
}

/// One triangle's corners added to `fill`, wound for the item's placement.
fn push_triangle(fill: &mut Vec<WorldVertex>, look: &FaceLook, p: [FaceCorner; 3]) {
    let order = if look.flip { [0, 2, 1] } else { [0, 1, 2] };
    for k in order {
        fill.push(WorldVertex {
            position: p[k].0.as_vec3().to_array(),
            normal: p[k].1.as_vec3().to_array(),
            color: p[k].3,
            map: p[k].2,
            uv: p[k].4.map(|c| c as f32),
            program: look.program_id,
            tint: p[k].5,
        });
    }
}

/// Who draws a polygon side's stroke (`Source::shared_side`).
enum SideStroke {
    /// This polygon, for itself.
    Alone,
    /// This polygon, for itself and the polygon across the edge.
    Here,
    /// The polygon across the edge.
    There,
}

/// Everything one build needs about an item.
/// A polygon context: material tag, part and masked selection sets.
type LookKey<'a> = (&'a str, Option<&'a str>, SetMask);

/// One polygon's UVs in the map a material program reads.
enum UvRows<'a> {
    Own(&'a [glam::DVec2]),
    Map(&'a [Option<glam::DVec2>]),
    /// Implicit UV: made from the polygon's corner count (TL-Q32).
    Implicit(usize),
}
/// The UVs a program reads on polygon `f`, as the renderer picks the map:
/// the named one, else the polygon's own, else the first map.
fn uv_rows<'m>(program: Option<&Instance>, m: &'m Mesh, f: usize) -> Option<UvRows<'m>> {
    let p = program?;
    Some(match &p.uv_map {
        Some(name) if name == operandi_core::texture_locator::IMPLICIT_UV_MAP => {
            UvRows::Implicit(m.faces.get(f)?.vertices.len())
        }
        Some(name) => UvRows::Map(m.uv_maps.get(name)?.get(f)?),
        None => match &m.faces[f].uv {
            Some(own) => UvRows::Own(own),
            None => UvRows::Map(first_uv_rows(m)?.get(f)?),
        },
    })
}
impl UvRows<'_> {
    fn at(&self, c: usize) -> [f64; 2] {
        match self {
            UvRows::Own(uv) => uv.get(c).copied(),
            UvRows::Map(uv) => uv.get(c).copied().flatten(),
            UvRows::Implicit(n) => Some(operandi_core::texture_locator::implicit_uv(*n, c)),
        }
        .map_or([0.; 2], |u| u.to_array())
    }
}

struct Source<'a> {
    diffuse_tag: Option<Arc<str>>,
    item: &'a Item,
    matrix: DMat4,
    /// Turns local normals into world normals (inverse transpose).
    normal_matrix: glam::DMat3,
    /// Every point placed in the world, for a full build; a patch places
    /// only the points its polygons read (`world`).
    world: Option<Held<'a, Vec<DVec3>>>,
    /// A patch's cage polygon normals, each computed once (a smooth-shaded
    /// corner reads every polygon around its point).
    face_memo: std::cell::RefCell<operandi_core::fxhash::FxHashMap<usize, DVec3>>,
    selection: &'a Option<Picked>,
    smooth: Option<&'a crate::subdivision_view::Evaluated>,
    /// Subdivision polygons drawn as patches: they write no fill or plain
    /// wire, only their look (`patch_looks`) and, as a highlight, their
    /// sides traced along the patches.
    patches: Option<&'a operandi_core::subdivision::patches::PatchNet>,
    patch_looks: std::cell::RefCell<Vec<(usize, [u32; PATCH_LOOK])>>,
    /// Patch polygons whose material has a program: their UVs.
    patch_uvs: std::cell::RefCell<Vec<(usize, PatchUv)>>,
    smoothing: &'a SmoothingSettings,
    materials: &'a MaterialLooks,
    point_faces: Held<'a, operandi_core::topology_cache::PointFaces>,
    /// The polygon across each side (`plain_sides`).
    mates: Held<'a, operandi_core::topology_cache::SideMates>,
    map: VertexMap<'a>,
    /// Colours already folded, by polygon context.
    looked: std::cell::RefCell<HashMap<LookKey<'a>, Looked>>,
    /// Procedural surfaces' colour expressions, by polygon context.
    patterned: std::cell::RefCell<HashMap<LookKey<'a>, Option<operandi_core::shader_eval::Expr>>>,
    /// Material programs (images drawn per pixel), by polygon context.
    programs: std::cell::RefCell<HashMap<LookKey<'a>, Option<Arc<Instance>>>>,
    /// A full build's world polygon normals (cage, then smooth pieces);
    /// a patch computes the few it needs instead.
    face_normals: Option<Held<'a, Vec<DVec3>>>,
    piece_normals: Option<Held<'a, Vec<DVec3>>>,
    /// A patch's piece normals and smooth point normals, each computed once
    /// (every refined point is shared by several pieces' corners).
    piece_memo: std::cell::RefCell<operandi_core::fxhash::FxHashMap<usize, DVec3>>,
    point_memo: std::cell::RefCell<operandi_core::fxhash::FxHashMap<u32, DVec3>>,
    /// Piece normals computed (not looked up), for the speed guards.
    piece_normals_computed: std::cell::Cell<u64>,
    /// Locked and hidden geometry (element_state.rs), when there is any.
    protection: Option<Held<'a, operandi_core::Protection>>,
    /// LCK-25 Show Locked Mesh Items.
    show_locked: bool,
    /// The mesh's selected UV map (UVE-1 section 1): polygons without a
    /// material program carry its UVs for the Checker (UVT-114).
    checker_map: Option<String>,
    /// Some view shows the Checker (`Tints::checker`): corners carry the
    /// selected map's UVs for it.
    checker: bool,
    /// HT-5: the selected weight map's values, when shown and the mesh has
    /// it.
    weights: Option<&'a std::collections::BTreeMap<u32, f64>>,
    /// FS-01: the falloff's weight on each point, which wins over the
    /// weight map while a falloff shows.
    falloff: Option<std::sync::Arc<[f32]>>,
    /// HT-6: each polygon's distortion tint, worked out on first use when
    /// shown.
    distortion: Option<std::cell::OnceCell<Vec<[u8; 4]>>>,
}
/// A `Source` input it either worked out itself (on the drawing thread,
/// through the core's per-thread topology memo) or was lent by the
/// `Source` that spread a big patch over worker threads
/// (`patch_in_parallel`), so the workers don't each work it out again.
enum Held<'a, T> {
    Shared(std::rc::Rc<T>),
    Owned(T),
    Lent(&'a T),
}
impl<T> std::ops::Deref for Held<'_, T> {
    type Target = T;
    fn deref(&self) -> &T {
        match self {
            Held::Shared(t) => t,
            Held::Owned(t) => t,
            Held::Lent(t) => t,
        }
    }
}

/// What a worker thread lends a `Source` from the one that started it:
/// its topology and protection.
#[derive(Clone, Copy)]
struct LentInputs<'a> {
    point_faces: &'a operandi_core::topology_cache::PointFaces,
    mates: &'a operandi_core::topology_cache::SideMates,
    protection: Option<&'a operandi_core::Protection>,
    /// A full build's world points and polygon (and piece) normals.
    full: Option<FullInputs<'a>>,
}
#[derive(Clone, Copy)]
struct FullInputs<'a> {
    world: &'a Vec<DVec3>,
    faces: &'a Vec<DVec3>,
    pieces: Option<&'a Vec<DVec3>>,
}

/// From this many points, polygons or pieces a full build works out its
/// world points and normals, and draws its polygons, on every core.
pub(crate) const PARALLEL_BUILD: usize = 1 << 14;

#[cfg(test)]
thread_local! {
    /// Tests: draw everything on this thread, as the reference the work
    /// spread over every core must match.
    static ONE_THREAD: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}
/// Whether big builds and patches may use every core (always, outside
/// tests that ask for the one-thread reference).
fn all_cores() -> bool {
    #[cfg(test)]
    return !ONE_THREAD.with(std::cell::Cell::get);
    #[cfg(not(test))]
    true
}

/// The drawing thread's per-thread drawing state (colours, view scheme,
/// tints, Show Locked, reference drawing), copied onto a worker thread for
/// as long as the returned guard lives, so polygons drawn there look as
/// they would on the drawing thread.
#[derive(Clone)]
struct DrawState {
    colours: crate::theme::Colours,
    tints: Tints,
    show_locked: bool,
    #[cfg(test)]
    reference: bool,
}
impl DrawState {
    fn here() -> Self {
        DrawState {
            colours: crate::theme::colours(),
            tints: tints(),
            show_locked: show_locked(),
            #[cfg(test)]
            reference: reference_drawing(),
        }
    }
    fn lend(&self) -> DrawStateGuard {
        let old = DrawState::here();
        self.apply();
        DrawStateGuard(old)
    }
    fn apply(&self) {
        self.colours.apply();
        TINTS.with(|c| *c.borrow_mut() = self.tints.clone());
        set_show_locked(self.show_locked);
        #[cfg(test)]
        set_reference_drawing(self.reference);
    }
}
struct DrawStateGuard(DrawState);
impl Drop for DrawStateGuard {
    fn drop(&mut self) {
        self.0.apply();
    }
}

thread_local! {
    /// HT-5/HT-6: what the views' tints show, set each frame.
    static TINTS: std::cell::RefCell<Tints> = std::cell::RefCell::new(Tints::default());
}
pub fn set_tints(t: Tints) {
    TINTS.with(|c| {
        if *c.borrow() != t {
            *c.borrow_mut() = t;
        }
    });
}
fn tints() -> Tints {
    TINTS.with(|c| c.borrow().clone())
}
thread_local! {
    /// LCK-25: the viewport's Show Locked Mesh Items, set each frame.
    static SHOW_LOCKED: std::cell::Cell<bool> = const { std::cell::Cell::new(true) };
}
#[cfg(test)]
thread_local! {
    /// Tests: draw the way the viewport did before shared edges were drawn
    /// once and whole selected items took the selection as a uniform
    /// (`drawing_equivalence_tests.rs` compares the two pictures).
    static REFERENCE_DRAWING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}
#[cfg(test)]
pub fn set_reference_drawing(on: bool) {
    REFERENCE_DRAWING.with(|c| c.set(on));
}
#[cfg(test)]
thread_local! {
    /// Tests: keep every fill as plain triangles (`indexes_fills`).
    static PLAIN_FILLS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}
#[cfg(test)]
pub fn set_plain_fills(on: bool) {
    PLAIN_FILLS.with(|c| c.set(on));
}
/// Whether a mesh nobody is editing stores its fill by corner numbers
/// (always, in the app).
fn indexes_fills() -> bool {
    #[cfg(test)]
    if PLAIN_FILLS.with(std::cell::Cell::get) {
        return false;
    }
    !reference_drawing()
}
/// Whether tests asked for the reference drawing (always false in the app).
pub fn reference_drawing() -> bool {
    #[cfg(test)]
    return REFERENCE_DRAWING.with(std::cell::Cell::get);
    #[cfg(not(test))]
    false
}
thread_local! {
    /// Tests: keep the wire one record per stroke from this many polygons
    /// on, edited or not (`per_stroke`), so small meshes take the giant
    /// meshes' path.
    static PER_STROKE_FROM: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) };
    static INDEXED_PIECE_TEST: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) };
}
/// Tests: indexed fills in pieces of at most `corners` corners (`None`:
/// `INDEXED_PIECE`), so a small mesh crosses piece borders.
#[cfg(test)]
pub fn set_indexed_piece(corners: Option<usize>) {
    INDEXED_PIECE_TEST.with(|c| c.set(corners));
}
fn indexed_piece() -> usize {
    INDEXED_PIECE_TEST
        .with(std::cell::Cell::get)
        .unwrap_or(INDEXED_PIECE)
}
#[cfg(test)]
pub fn set_per_stroke_from(polygons: Option<usize>) {
    PER_STROKE_FROM.with(|c| c.set(polygons));
}
pub fn set_show_locked(on: bool) {
    SHOW_LOCKED.with(|c| c.set(on));
}
fn show_locked() -> bool {
    SHOW_LOCKED.with(std::cell::Cell::get)
}
impl<'a> Source<'a> {
    /// Polygon `f`'s tints at its point `point` (`None`: the polygon's
    /// average weight, for subdivision pieces and patches). Points missing
    /// from the weight map count as 0 (HT-5).
    fn tint(&self, f: usize, point: Option<u32>) -> Tint {
        let mesh = &self.item.mesh;
        // The weight at polygon `f`'s point, or its points' average.
        let tint = |at: &dyn Fn(u32) -> f64| {
            Tint::weight(match point {
                Some(v) => at(v),
                None => {
                    let v = &mesh.faces[f].vertices;
                    v.iter().map(|&p| at(p)).sum::<f64>() / v.len().max(1) as f64
                }
            })
        };
        let weight = match (&self.falloff, self.weights) {
            // FS-01: points the falloff doesn't list (a tool that adds
            // points) count as 0.
            (Some(weights), _) => tint(&|v| weights.get(v as usize).copied().unwrap_or(0.) as f64),
            (None, Some(map)) => tint(&|v| map.get(&v).copied().unwrap_or(0.)),
            (None, None) => [0; 4],
        };
        let distortion = self.distortion.as_ref().map_or([0; 4], |cell| {
            let all = cell.get_or_init(|| {
                self.checker_map.as_deref().map_or_else(Vec::new, |map| {
                    crate::uv_view::polygon_distortion(mesh, map)
                        .into_iter()
                        .map(|c| c.map_or([0; 4], Tint::colour))
                        .collect()
                })
            });
            all.get(f).copied().unwrap_or([0; 4])
        });
        Tint { weight, distortion }
    }
    /// Corner `c`'s UVs in the selected map on `m`'s polygon `f`, for the
    /// Checker; `NO_UV` without.
    fn checker_uv(&self, m: &Mesh, f: usize, c: usize) -> [f32; 2] {
        self.checker_map
            .as_deref()
            .filter(|_| self.checker)
            .and_then(|name| m.uv_maps.get(name))
            .and_then(|rows| rows.get(f))
            .and_then(|r| r.get(c).copied().flatten())
            .map_or(crate::uv_checker::NO_UV, |u| u.as_vec2().to_array())
    }
    /// HID-03: hidden polygons draw nothing.
    fn hidden(&self, f: usize) -> bool {
        self.protection
            .as_ref()
            .is_some_and(|p| p.face_hidden.get(f).copied().unwrap_or(false))
    }
    /// LCK-23: a locked polygon in the locked colour (unless Show Locked
    /// Mesh Items is off).
    fn locked(&self, f: usize) -> bool {
        self.show_locked
            && self
                .protection
                .as_ref()
                .is_some_and(|p| p.face_locked.get(f).copied().unwrap_or(false))
    }
    fn wire(&self, f: usize) -> Color32 {
        if self.locked(f) {
            palette::locked()
        } else {
            palette::wireframe()
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn patched(
        item: &'a Item,
        matrix: DMat4,
        selection: &'a Option<Picked>,
        smooth: Option<&'a crate::subdivision_view::Evaluated>,
        patches: Option<&'a operandi_core::subdivision::patches::PatchNet>,
        smoothing: &'a SmoothingSettings,
        materials: &'a MaterialLooks,
        full: bool,
        lent: Option<LentInputs<'a>>,
    ) -> Self {
        let shown = tints();
        let mut source = Source {
            diffuse_tag: materials.diffuse_tag(item, patches.is_some()),
            item,
            matrix,
            normal_matrix: glam::DMat3::from_mat4(matrix).inverse().transpose(),
            world: full.then(|| match lent.and_then(|l| l.full) {
                Some(f) => Held::Lent(f.world),
                None if item.mesh.vertices.len() >= PARALLEL_BUILD => {
                    use rayon::prelude::*;
                    Held::Owned(
                        item.mesh
                            .vertices
                            .par_iter()
                            .map(|&v| matrix.transform_point3(v))
                            .collect(),
                    )
                }
                None => Held::Owned(
                    item.mesh
                        .vertices
                        .iter()
                        .map(|&v| matrix.transform_point3(v))
                        .collect(),
                ),
            }),
            face_memo: Default::default(),
            selection,
            smooth,
            patches,
            patch_looks: Default::default(),
            patch_uvs: Default::default(),
            smoothing,
            materials,
            point_faces: match lent {
                Some(l) => Held::Lent(l.point_faces),
                None => Held::Shared(item.mesh.point_faces()),
            },
            mates: match lent {
                Some(l) => Held::Lent(l.mates),
                None => Held::Shared(item.mesh.side_mates()),
            },
            map: VertexMap::of(&item.mesh, shown.vertex_map.as_ref()),
            looked: Default::default(),
            patterned: Default::default(),
            programs: Default::default(),
            face_normals: None,
            piece_normals: None,
            piece_memo: Default::default(),
            point_memo: Default::default(),
            piece_normals_computed: Default::default(),
            protection: match lent {
                Some(l) => l.protection.map(Held::Lent),
                None => operandi_core::Protection::of(&item.mesh, &item.elements).map(Held::Owned),
            },
            show_locked: show_locked(),
            checker_map: operandi_core::uv_maps::current_map(&item.mesh),
            checker: false,
            weights: None,
            falloff: None,
            distortion: None,
        };
        source.checker = shown.checker;
        source.falloff = shown
            .falloff
            .as_ref()
            .filter(|f| f.item == item.id)
            .map(|f| f.weights.clone());
        source.weights = shown
            .weights
            .as_ref()
            .and_then(|name| item.mesh.attributes.point_weights.get(name));
        source.distortion = shown.distortion.then(std::cell::OnceCell::new);
        if full {
            if let Some(f) = lent.and_then(|l| l.full) {
                source.face_normals = Some(Held::Lent(f.faces));
                source.piece_normals = f.pieces.map(Held::Lent);
                return source;
            }
            let nf = polygons(item);
            let faces = if nf >= PARALLEL_BUILD {
                // What `face_normal` works out from the world points, for
                // every polygon at once.
                use rayon::prelude::*;
                let world = source
                    .world
                    .as_deref()
                    .expect("a full build places every point");
                (0..nf)
                    .into_par_iter()
                    .map(|f| {
                        let v = &item.mesh.faces[f].vertices;
                        if v.len() < 3 {
                            DVec3::ZERO
                        } else {
                            newell_by(v.len(), |k| world[v[k] as usize])
                        }
                    })
                    .collect()
            } else {
                (0..nf).map(|f| source.face_normal(f)).collect()
            };
            let pieces = smooth.map(|s| {
                if s.mesh.faces.len() >= PARALLEL_BUILD {
                    // `piece_normal`, for every piece at once.
                    use rayon::prelude::*;
                    let m = source.normal_matrix;
                    source
                        .piece_normals_computed
                        .set(source.piece_normals_computed.get() + s.mesh.faces.len() as u64);
                    (0..s.mesh.faces.len())
                        .into_par_iter()
                        .map(|p| {
                            let v = &s.mesh.faces[p].vertices;
                            if v.len() < 3 {
                                DVec3::ZERO
                            } else {
                                let local = newell_by(v.len(), |k| s.mesh.vertices[v[k] as usize]);
                                (m * local).normalize_or_zero()
                            }
                        })
                        .collect()
                } else {
                    (0..s.mesh.faces.len())
                        .map(|p| source.piece_normal(p))
                        .collect()
                }
            });
            source.face_normals = Some(Held::Owned(faces));
            source.piece_normals = pieces.map(Held::Owned);
        }
        source
    }

    /// Point `v` in the world.
    fn world(&self, v: u32) -> DVec3 {
        match &self.world {
            Some(world) => world[v as usize],
            None => self
                .matrix
                .transform_point3(self.item.mesh.vertices[v as usize]),
        }
    }

    fn face_normal(&self, f: usize) -> DVec3 {
        if let Some(n) = &self.face_normals {
            return n[f];
        }
        if let Some(&n) = self.face_memo.borrow().get(&f) {
            return n;
        }
        let v = &self.item.mesh.faces[f].vertices;
        let n = if v.len() < 3 {
            DVec3::ZERO
        } else {
            newell_by(v.len(), |k| self.world(v[k]))
        };
        if self.world.is_none() {
            self.face_memo.borrow_mut().insert(f, n);
        }
        n
    }

    fn piece_normal(&self, p: usize) -> DVec3 {
        if let Some(n) = &self.piece_normals {
            return n[p];
        }
        if let Some(&n) = self.piece_memo.borrow().get(&p) {
            return n;
        }
        let Some(surface) = self.smooth else {
            return DVec3::ZERO;
        };
        self.piece_normals_computed
            .set(self.piece_normals_computed.get() + 1);
        let v = &surface.mesh.faces[p].vertices;
        let n = if v.len() < 3 {
            DVec3::ZERO
        } else {
            let local = newell_by(v.len(), |k| surface.mesh.vertices[v[k] as usize]);
            (self.normal_matrix * local).normalize_or_zero()
        };
        // A full build fills `piece_normals` with this function first.
        if self.piece_normals.is_none() {
            self.piece_memo.borrow_mut().insert(p, n);
        }
        n
    }

    /// Shading normal of a cage polygon's corner: the default material's
    /// angle rule and amount (SS-02, `operandi_core::shading`).
    /// A material with Smoothing off gives a zero normal, which the shader
    /// reads as flat.
    fn corner_normal(&self, f: usize, v: u32, flat: DVec3) -> DVec3 {
        let mesh = &self.item.mesh;
        if self.materials.flat(&mesh.faces[f].material) {
            return DVec3::ZERO;
        }
        // G9 VN-1: the mesh's vertex normal map wins where it sets a corner.
        if !mesh.attributes.corner_normals.is_empty()
            && let Some(c) = mesh.faces[f].vertices.iter().position(|&x| x == v)
            && let Some(n) = operandi_core::vertex_normals::custom_corner_normal(mesh, f, c)
        {
            return (self.normal_matrix * n).normalize_or_zero();
        }
        operandi_core::shading::corner_normal(
            mesh,
            self.smoothing,
            f,
            self.point_faces.of(v),
            flat,
            |g| {
                if mesh.is_polyline(g) {
                    DVec3::ZERO
                } else {
                    self.face_normal(g)
                }
            },
        )
    }

    /// A subdivision surface is smooth everywhere: the average of the
    /// pieces around the refined point.
    fn piece_point_normal(
        &self,
        surface: &crate::subdivision_view::Evaluated,
        i: u32,
        flat: DVec3,
    ) -> DVec3 {
        let memo = self.point_memo.borrow().get(&i).copied();
        let n = memo.unwrap_or_else(|| {
            let n = surface
                .point_pieces
                .of(i)
                .iter()
                .map(|&p| self.piece_normal(p as usize))
                .sum::<DVec3>()
                .normalize_or_zero();
            self.point_memo.borrow_mut().insert(i, n);
            n
        });
        if n == DVec3::ZERO { flat } else { n }
    }

    fn state(&self, face: usize) -> (bool, bool) {
        match self.selection {
            Some((whole, faces, mirror)) => {
                let f = face as u32;
                let selected = *whole || faces.contains(&f);
                (selected, selected && mirror.contains(&f))
            }
            None => (false, false),
        }
    }

    /// One cage polygon's filled triangles and its wire sides (the cage
    /// edges, traced over the surface for a smooth polygon), in `color` /
    /// `wire`. Each polygon writes its own sides, so shared edges are
    /// stroked twice; that keeps every polygon's data in one block, which
    /// a drag can rewrite in place.
    fn face(
        &self,
        f: usize,
        lit_base: Option<Color32>,
        wire: Color32,
        highlighted: bool,
        fill: &mut Vec<WorldVertex>,
        edges: &mut Vec<EdgeVertex>,
    ) {
        let mesh = &self.item.mesh;
        if mesh.is_polyline(f) || self.hidden(f) {
            return;
        }
        let look = self.face_look(f, lit_base, wire, highlighted);
        if let Some(net) = self.patches
            && !net.blocks[f].is_empty()
        {
            self.face_patched(f, &look, net, edges);
        } else if operandi_core::subdivision::is_smooth_polygon(mesh, f)
            && let Some(surface) = self.smooth
        {
            self.face_smooth(f, &look, surface, fill, edges);
        } else {
            self.face_plain(f, &look, fill, edges);
        }
    }

    /// What polygon `f`'s corners share (`FaceLook`).
    fn face_look(
        &self,
        f: usize,
        lit_base: Option<Color32>,
        wire: Color32,
        highlighted: bool,
    ) -> FaceLook {
        // A surface whose colour reads images is drawn per pixel by a
        // material program; a procedural one takes its colour at each
        // corner (stage 5).
        let program = lit_base.and_then(|_| self.program(f));
        let pattern = match &program {
            Some(p) if p.coloured => p.slot.clone(),
            _ => lit_base.and_then(|_| self.pattern(f)),
        };
        FaceLook {
            lit_base,
            wire,
            highlighted,
            flip: self.matrix.determinant() < 0.,
            coloured: program.as_ref().is_some_and(|p| p.coloured),
            program_id: program.as_ref().map_or(0, |p| p.id),
            program,
            pattern,
            // The item's own point and normal (`frames` are in item space).
            to_local_normal: glam::DMat3::from_mat4(self.matrix).transpose(),
            // Selected polygons tint their vertex-map colors (Vertex Map
            // style has no other fill to show the selection). A polygon
            // whose fill is a highlight colour is marked for the shader
            // (`marked`).
            selected: self.filled(f).0,
            highlight: self.highlighted(f),
        }
    }

    /// A corner's unlit colour: the polygon's pattern evaluated at the
    /// corner (`local` in the item's own space), or `base` without one.
    fn corner_colour(
        &self,
        look: &FaceLook,
        local: DVec3,
        world_normal: DVec3,
        uv: [f64; 2],
        base: Color32,
    ) -> Color32 {
        let Some(e) = &look.pattern else {
            return base;
        };
        let at = operandi_core::shader_eval::ShadingPoint {
            position: local.to_array(),
            uv,
            normal: (look.to_local_normal * world_normal).to_array(),
        };
        if look.coloured {
            // The program's pattern value, stored linearly.
            let v = e.eval_at(&at, &|_, _| [0.; 4]);
            let byte = |c: f64| (c.clamp(0., 1.) * 255.).round() as u8;
            Color32::from_rgb(byte(v[0]), byte(v[1]), byte(v[2]))
        } else {
            self.materials.pattern_colour(e, &at)
        }
    }

    /// A vertex-map colour as the polygon shows it: tinted towards the
    /// fill where the polygon is selected, and marked where its fill is a
    /// highlight colour.
    fn face_map(&self, look: &FaceLook, map: Color32) -> Color32 {
        let map = match look.lit_base {
            Some(base) if look.selected && !self.whole_selected() => map.lerp_to_gamma(base, 0.45),
            _ => map,
        };
        marked(map, look.highlight)
    }

    /// A polygon drawn as patches on the graphics card: the look the patch
    /// shader reads, or (a highlight) its sides along the patches.
    fn face_patched(
        &self,
        f: usize,
        look: &FaceLook,
        net: &operandi_core::subdivision::patches::PatchNet,
        edges: &mut Vec<EdgeVertex>,
    ) {
        let mesh = &self.item.mesh;
        // A highlight: the polygon's sides along the patches.
        let Some(base) = look.lit_base else {
            let points = self.patch_sides(net, f);
            for [a, b] in points.as_chunks::<2>().0 {
                stroke(edges, *a, *b, look.highlighted, look.wire);
            }
            return;
        };
        // The look the patch shader reads: colours, flags and the
        // material program drawing the polygon per pixel (images),
        // with its corners' UVs. Provisional: a procedural pattern
        // draws its base colour.
        let faceted = self.materials.flat(&mesh.faces[f].material);
        let shade = self.tint(f, None);
        self.patch_looks.borrow_mut().push((
            f,
            [
                u32::from_le_bytes(base.to_array()),
                u32::from_le_bytes(self.face_map(look, self.average_map(f)).to_array()),
                if faceted { PATCH_FACETED } else { 0 },
                look.program_id,
                u32::from_le_bytes(shade.weight),
                u32::from_le_bytes(shade.distortion),
            ],
        ));
        // UVs whenever the material has a program, so selecting
        // and deselecting needs no new ones.
        let n = mesh.faces[f].vertices.len();
        let program = self.material_program(f);
        if let Some(rows) = program.as_ref().and_then(|p| uv_rows(Some(p), mesh, f)) {
            let corners = (0..n).map(|c| rows.at(c).map(|x| x as f32)).collect();
            let map = uv_map_name(program.as_deref(), mesh, f).map(str::to_owned);
            self.patch_uvs
                .borrow_mut()
                .push((f, PatchUv { corners, map }));
        } else if self.checker_map.is_some() {
            // The Checker reads the selected map (UVT-114).
            let corners = (0..n).map(|c| self.checker_uv(mesh, f, c)).collect();
            let map = self.checker_map.clone().filter(|_| self.checker);
            self.patch_uvs
                .borrow_mut()
                .push((f, PatchUv { corners, map }));
        }
    }

    /// A smooth polygon drawn as its evaluated surface's pieces.
    fn face_smooth(
        &self,
        f: usize,
        look: &FaceLook,
        surface: &crate::subdivision_view::Evaluated,
        fill: &mut Vec<WorldVertex>,
        edges: &mut Vec<EdgeVertex>,
    ) {
        let mesh = &self.item.mesh;
        // Pieces show their cage polygon's average map color.
        let map = self.face_map(look, self.average_map(f));
        // Pieces take their cage polygon's average weight (provisional).
        let shade = self.tint(f, None);
        // One buffer for every piece (a drag rewrites thousands).
        let mut points: Vec<DVec3> = Vec::with_capacity(4);
        for piece in surface.blocks[f].clone() {
            let v = &surface.mesh.faces[piece].vertices;
            let n = v.len();
            points.clear();
            points.extend(v.iter().map(|&i| {
                self.matrix
                    .transform_point3(surface.mesh.vertices[i as usize])
            }));
            if let Some(base) = look.lit_base {
                let flat = self.piece_normal(piece);
                let faceted = self.materials.flat(&mesh.faces[f].material);
                let uvs = uv_rows(look.program.as_deref(), &surface.mesh, piece);
                let corner = |k: usize| -> FaceCorner {
                    let n = if faceted {
                        DVec3::ZERO
                    } else {
                        self.piece_point_normal(surface, v[k], flat)
                    };
                    let shading = if faceted { flat } else { n };
                    let local = surface.mesh.vertices[v[k] as usize];
                    let uv = uvs.as_ref().map_or([0.; 2], |u| u.at(k));
                    // Without a program the vertex carries the selected
                    // map's UVs for the Checker (UVT-114).
                    let vertex_uv = match &uvs {
                        Some(_) => uv,
                        None => self.checker_uv(&surface.mesh, piece, k).map(f64::from),
                    };
                    (
                        points[k],
                        n,
                        map,
                        self.corner_colour(look, local, shading, uv, base),
                        vertex_uv,
                        shade,
                    )
                };
                for i in 1..n.saturating_sub(1) {
                    push_triangle(fill, look, [corner(0), corner(i), corner(i + 1)]);
                }
            }
            let always = Feature {
                always: true,
                ..Feature::default()
            };
            for i in (0..n).filter(|&i| surface.traced[piece][i]) {
                let width = if look.highlighted { 2. } else { 0. };
                stroke_uses(
                    edges,
                    points[i],
                    points[(i + 1) % n],
                    width,
                    look.wire,
                    1.,
                    always,
                );
            }
        }
    }

    /// A plain polygon: its own triangles and sides.
    fn face_plain(
        &self,
        f: usize,
        look: &FaceLook,
        fill: &mut Vec<WorldVertex>,
        edges: &mut Vec<EdgeVertex>,
    ) {
        let mesh = &self.item.mesh;
        let points: Vec<DVec3> = mesh.faces[f]
            .vertices
            .iter()
            .map(|&v| self.world(v))
            .collect();
        if let Some(base) = look.lit_base {
            let flat = self.face_normal(f);
            let vertices = &mesh.faces[f].vertices;
            let uvs = mesh.faces[f].uv.as_ref();
            let program_uvs = uv_rows(look.program.as_deref(), mesh, f);
            let corner = |c: usize| -> FaceCorner {
                let n = self.corner_normal(f, vertices[c], flat);
                let shading = if n == DVec3::ZERO { flat } else { n };
                let uv = match &program_uvs {
                    Some(rows) => rows.at(c),
                    None => uvs.and_then(|u| u.get(c)).map_or([0.; 2], |u| u.to_array()),
                };
                // Without a program the vertex carries the selected map's
                // UVs for the Checker (UVT-114).
                let vertex_uv = match &program_uvs {
                    Some(_) => uv,
                    None => self.checker_uv(mesh, f, c).map(f64::from),
                };
                let local = mesh.vertices[vertices[c] as usize];
                (
                    points[c],
                    n,
                    self.face_map(look, self.map.color(mesh, f, c)),
                    self.corner_colour(look, local, shading, uv, base),
                    vertex_uv,
                    self.tint(f, Some(vertices[c])),
                )
            };
            for t in corners(mesh, f) {
                push_triangle(fill, look, t.map(corner));
            }
        }
        self.face_sides(f, look, &points, edges);
    }

    /// A plain polygon's sides, each stroked once for the two polygons
    /// that share it where they stroke it alike (`shared_side`).
    fn face_sides(&self, f: usize, look: &FaceLook, points: &[DVec3], edges: &mut Vec<EdgeVertex>) {
        let mesh = &self.item.mesh;
        let n = points.len();
        for i in 0..n {
            let uses = match self.shared_side(f, i, look.highlighted) {
                SideStroke::Alone => 1.,
                SideStroke::Here => 2.,
                SideStroke::There => continue,
            };
            let width = if look.highlighted { 2. } else { 0. };
            let across = self
                .mates
                .of(f, i)
                .filter(|&(g, _)| !mesh.is_polyline(g))
                .map_or(DVec3::ZERO, |(g, _)| self.face_normal(g));
            let feature = Feature {
                sides: [self.face_normal(f), across].map(|n| n.as_vec3().to_array()),
                always: false,
            };
            stroke_uses(
                edges,
                points[i],
                points[(i + 1) % n],
                width,
                look.wire,
                uses,
                feature,
            );
        }
    }

    /// Whether polygon `f`'s side `i` shares its stroke with the polygon
    /// across the edge: when that polygon strokes the same edge the same
    /// way (a plain polygon with the same wire colour, or also in the
    /// selection highlight), the lower-numbered of the two draws it once
    /// for both and the other draws nothing. Depends only on the topology,
    /// polygon kinds, hidden/locked state and (for the highlight) the
    /// selection, so a drag patch keeps every polygon's block the same size.
    fn shared_side(&self, f: usize, i: usize, highlighted: bool) -> SideStroke {
        let Some((g, _)) = self.mates.of(f, i).filter(|_| !reference_drawing()) else {
            return SideStroke::Alone;
        };
        let mesh = &self.item.mesh;
        let plain = |h: usize| {
            !mesh.is_polyline(h)
                && !self.hidden(h)
                && !((self.smooth.is_some() || self.patches.is_some())
                    && operandi_core::subdivision::is_smooth_polygon(mesh, h))
        };
        let same = if highlighted {
            self.state(g).0 && self.state(f).0
        } else {
            self.wire(g) == self.wire(f)
        };
        if g == f || !same || !plain(g) {
            SideStroke::Alone
        } else if f < g {
            SideStroke::Here
        } else {
            SideStroke::There
        }
    }

    /// Polygon `f`'s sides traced along its patches, in the world, as
    /// segment end pairs: side i is patch i's side 0 then patch i+1's
    /// side 3 (each a quadratic Bézier, L segments).
    fn patch_sides(
        &self,
        net: &operandi_core::subdivision::patches::PatchNet,
        f: usize,
    ) -> Vec<DVec3> {
        let block = net.blocks[f].clone();
        let n = block.len();
        let l = usize::from(net.level.max(1));
        let mut out = Vec::with_capacity(n * 4 * l);
        for k in 0..n {
            let here = block.start as usize + k;
            let next = block.start as usize + (k + 1) % n;
            for (patch, along) in [(here, true), (next, false)] {
                for s in 0..l {
                    let (t0, t1) = (s as f64 / l as f64, (s + 1) as f64 / l as f64);
                    // Side 0 is v = 0; side 3 runs u = 0 from v = 1 to 0.
                    let at = |t: f64| {
                        let p = if along {
                            net.evaluate(patch, t, 0.)
                        } else {
                            net.evaluate(patch, 0., 1. - t)
                        };
                        self.matrix.transform_point3(p)
                    };
                    out.push(at(t0));
                    out.push(at(t1));
                }
            }
        }
        out
    }

    fn whole_selected(&self) -> bool {
        matches!(self.selection, Some((true, _, _)))
    }

    fn average_map(&self, f: usize) -> Color32 {
        let mesh = &self.item.mesh;
        let n = mesh.faces[f].vertices.len().max(1);
        let sum = (0..n).fold([0u32; 3], |acc, c| {
            let m = self.map.color(mesh, f, c);
            [
                acc[0] + m.r() as u32,
                acc[1] + m.g() as u32,
                acc[2] + m.b() as u32,
            ]
        });
        Color32::from_rgb(
            (sum[0] / n as u32) as u8,
            (sum[1] / n as u32) as u8,
            (sum[2] / n as u32) as u8,
        )
    }

    /// Whether polygon `f` fills with a highlight colour (selection,
    /// symmetry selection or locked; see `base`).
    fn highlighted(&self, f: usize) -> bool {
        let (selected, mirrored) = self.filled(f);
        selected || mirrored || self.locked(f)
    }

    /// `state` for the fill: whether polygon `f` fills as selected and as
    /// a symmetry selection. Neither with Selection Style Wires Only or a
    /// Selection Fill Opacity of 0 (the wire highlight still follows
    /// `state`).
    fn filled(&self, f: usize) -> (bool, bool) {
        if palette::selection_fill_strength() > 0. {
            self.state(f)
        } else {
            (false, false)
        }
    }

    fn base(&self, f: usize) -> Color32 {
        // A selection fill under full opacity mixes with the colour the
        // polygon has unselected (images and patterns show as their base
        // colour while it is selected).
        let under = || {
            if self.locked(f) {
                palette::locked()
            } else {
                self.look(f).unwrap_or_else(palette::solid)
            }
        };
        match self.filled(f) {
            (_, true) => palette::selection_fill_over(palette::mirror_selection(), under()),
            (true, _) => palette::selection_fill_over(palette::selection_fill(), under()),
            _ => under(),
        }
    }

    /// A polygon's procedural colour expression, unless it is selected
    /// (the selection fill wins) or has none.
    fn pattern(&self, f: usize) -> Option<operandi_core::shader_eval::Expr> {
        if self.diffuse_tag.is_some() {
            return None;
        }
        let (selected, mirrored) = self.filled(f);
        if selected || mirrored {
            return None;
        }
        let key = self.look_key(f);
        self.patterned
            .borrow_mut()
            .entry(key)
            .or_insert_with(|| self.materials.pattern(self.item.id, key.0, key.1, key.2))
            .clone()
    }

    /// A polygon's material program, unless it is selected or locked (the
    /// selection and locked fills win) or its colour reads no image.
    fn program(&self, f: usize) -> Option<Arc<Instance>> {
        let (selected, mirrored) = self.filled(f);
        if selected || mirrored || self.locked(f) {
            return None;
        }
        self.material_program(f)
    }

    /// The program of polygon `f`'s material, whatever its state.
    fn material_program(&self, f: usize) -> Option<Arc<Instance>> {
        if self.diffuse_tag.is_some() {
            return None;
        }
        let key = self.look_key(f);
        self.programs
            .borrow_mut()
            .entry(key)
            .or_insert_with(|| self.materials.program(self.item.id, key.0, key.1, key.2))
            .clone()
    }

    /// Whether some polygon's material is see-through, whatever its
    /// selection state (`ItemGeometry::clear`).
    fn any_clear_in(&self, mut polygons: std::ops::Range<usize>) -> bool {
        polygons.any(|f| self.material_program(f).is_some_and(|p| p.clear))
    }
    /// Whether some polygon of `polygons` has a material with cut-outs
    /// (`ItemGeometry::cut`).
    fn any_cut_in(&self, mut polygons: std::ops::Range<usize>) -> bool {
        polygons.any(|f| self.material_program(f).is_some_and(|p| p.cut))
    }

    /// Polygon `f`'s context: material tag, part and the masked selection
    /// sets it is in.
    fn look_key(&self, f: usize) -> LookKey<'a> {
        let item: &'a Item = self.item;
        let mesh = &item.mesh;
        let face = &mesh.faces[f];
        (
            face.material.as_str(),
            face.part.as_deref(),
            self.materials.set_mask(mesh, f),
        )
    }

    fn look(&self, f: usize) -> Looked {
        let key = self.look_key(f);
        *self
            .looked
            .borrow_mut()
            .entry(key)
            .or_insert_with(|| self.materials.look(self.item.id, key.0, key.1, key.2))
    }

    /// The selected polygons' wire in the selection color, drawn on top,
    /// and each polygon's block in it (`ItemGeometry::highlight_ranges`).
    fn highlight(&self) -> (Vec<EdgeVertex>, Vec<std::ops::Range<usize>>) {
        let mut out = Vec::new();
        let mut unused = Vec::new();
        // Only the selected polygons, without visiting the rest of the mesh.
        let faces = polygons(self.item);
        let chosen: Vec<usize> = match self.selection {
            Some((true, _, _)) => (0..faces).collect(),
            Some((false, selected, _)) => selected
                .iter()
                .map(|&f| f as usize)
                .filter(|&f| f < faces)
                .collect(),
            None => Vec::new(),
        };
        let mut ranges = vec![0..0; faces];
        for f in chosen {
            let start = out.len();
            unused.clear();
            self.face(f, None, palette::selection(), true, &mut unused, &mut out);
            ranges[f] = start..out.len();
        }
        (out, ranges)
    }
}

/// Whether every polygon of `item`'s mesh is hidden (Hide Selected on a
/// whole mesh), so no view has anything of its surface to draw. The hidden
/// set holds each polygon once (element_state.rs), so its length says so;
/// polygons hidden through their points or edges alone don't count, and
/// such an item is built as before.
pub fn hidden_whole(item: &Item) -> bool {
    let polygons = item.mesh.polygon_count();
    polygons > 0 && item.elements.hidden.faces.len() == polygons
}

/// The polygons whose selection coloring differs between two selection
/// keys (see `Resident::item`). `None` when it can't be told cheaply (the
/// whole item's selection toggled); the caller rebuilds instead.
fn selection_changes(
    old: &Option<Picked>,
    new: &Option<Picked>,
    faces: usize,
) -> Option<Vec<usize>> {
    let empty: Picked = Default::default();
    let (a, b) = (
        old.as_ref().unwrap_or(&empty),
        new.as_ref().unwrap_or(&empty),
    );
    if a.0 || b.0 {
        return (a == b).then(Vec::new);
    }
    // A polygon's color depends on whether it is selected and mirrored.
    let state = |s: &Picked, f: u32| (s.1.contains(&f), s.1.contains(&f) && s.2.contains(&f));
    let mut changed: Vec<usize> =
        a.1.symmetric_difference(&b.1)
            .chain(a.2.symmetric_difference(&b.2))
            .filter(|&&f| state(a, f) != state(b, f))
            .map(|&f| f as usize)
            .filter(|&f| f < faces)
            .collect();
    changed.sort_unstable();
    changed.dedup();
    Some(changed)
}

/// Polygons whose own look changed between `old` and `new` (material,
/// part, label, smooth), for the quick update; `None` when something it
/// can't place changed (corner colours or normals, smoothing labels), so
/// the item is built again (Astra P6-002: Set Part or Set Material on an
/// existing tag kept the old face colours).
pub fn look_dirty_faces(old: &Mesh, new: &Mesh) -> Option<Vec<usize>> {
    let (a, b) = (&old.attributes, &new.attributes);
    if !operandi_core::Shared::same(a, b)
        && (a.corner_colors != b.corner_colors
            || a.corner_normals != b.corner_normals
            || a.smoothing_labels != b.smoothing_labels)
    {
        return None;
    }
    // A polygon that joined or left a selection set may now take a
    // set-masked material (G-01, #264).
    let mut dirty = if operandi_core::Shared::same(a, b) {
        Vec::new()
    } else {
        set_dirty_faces(&a.polygon_sets, &b.polygon_sets)
    };
    if !operandi_core::Shared::same(&old.faces, &new.faces) && old.faces.len() == new.faces.len() {
        dirty.extend(
            old.faces
                .iter()
                .zip(new.faces.iter())
                .enumerate()
                .filter(|(_, (x, y))| {
                    x.material != y.material
                        || x.part != y.part
                        || x.material_label != y.material_label
                        || x.smooth != y.smooth
                })
                .map(|(f, _)| f),
        );
    }
    let faces = new.faces.len();
    dirty.retain(|&f| f < faces);
    dirty.sort_unstable();
    dirty.dedup();
    Some(dirty)
}

/// Polygons in a selection set on one side and not the other.
fn set_dirty_faces(
    old: &std::collections::BTreeMap<String, BTreeSet<u32>>,
    new: &std::collections::BTreeMap<String, BTreeSet<u32>>,
) -> Vec<usize> {
    if old == new {
        return Vec::new();
    }
    let empty = BTreeSet::new();
    let names: BTreeSet<&String> = old.keys().chain(new.keys()).collect();
    let mut dirty = Vec::new();
    for name in names {
        let (x, y) = (
            old.get(name).unwrap_or(&empty),
            new.get(name).unwrap_or(&empty),
        );
        if x != y {
            dirty.extend(x.symmetric_difference(y).map(|&f| f as usize));
        }
    }
    dirty
}

/// The polygons whose UVs changed when only UV values changed (the same
/// maps, each the same shape, the same selected map): a UV tool's drag
/// rewrites just those (AGENTS.md "Fast drags"). `None` (rebuild) when
/// maps were added, removed, reshaped or another map was selected.
pub fn uv_dirty_faces(old: &Mesh, new: &Mesh) -> Option<Vec<usize>> {
    if old.attributes.current_uv_map != new.attributes.current_uv_map {
        return None;
    }
    if operandi_core::Shared::same(&old.uv_maps, &new.uv_maps) {
        return Some(Vec::new());
    }
    if old.uv_maps.len() != new.uv_maps.len() {
        return None;
    }
    let mut dirty = Vec::new();
    for ((ka, a), (kb, b)) in old.uv_maps.iter().zip(new.uv_maps.iter()) {
        if ka != kb || a.len() != b.len() {
            return None;
        }
        if a != b {
            dirty.extend((0..a.len()).filter(|&f| a[f] != b[f]));
        }
    }
    dirty.sort_unstable();
    dirty.dedup();
    Some(dirty)
}

/// Tests: the fill corners a plain build of `item` gives, with the tints
/// the views ask for now (`set_tints`).
#[cfg(test)]
pub fn fill_for_tests(item: &Item) -> Vec<WorldVertex> {
    let smoothing = SmoothingSettings::default();
    build(
        item,
        DMat4::IDENTITY,
        &None,
        None,
        None,
        &smoothing,
        &MaterialLooks::default(),
        false,
        false,
    )
    .fill
}

/// Tests: the fill vertices' UVs of a full build of `item` with no
/// materials (so every polygon is plain and carries the Checker's UVs).
#[cfg(test)]
pub fn checker_uvs_for_tests(item: &Item) -> Vec<[f32; 2]> {
    let smoothing = SmoothingSettings::default();
    build(
        item,
        DMat4::IDENTITY,
        &None,
        None,
        None,
        &smoothing,
        &MaterialLooks::default(),
        false,
        false,
    )
    .fill
    .iter()
    .map(|v| v.uv)
    .collect()
}

#[allow(clippy::too_many_arguments)]
fn build(
    item: &Item,
    matrix: DMat4,
    selection: &Option<Picked>,
    smooth: Option<&crate::subdivision_view::Evaluated>,
    patches: Option<&Arc<operandi_core::subdivision::patches::PatchNet>>,
    smoothing: &SmoothingSettings,
    materials: &MaterialLooks,
    per_stroke: bool,
    index: bool,
) -> ItemGeometry {
    let source = Source::patched(
        item,
        matrix,
        selection,
        smooth,
        patches.map(|p| &**p),
        smoothing,
        materials,
        true,
        None,
    );
    let mut out = ItemGeometry {
        diffuse_tag: source.diffuse_tag.clone(),
        built: matrix,
        ..Default::default()
    };
    let faces = polygons(item);
    let parallel =
        patches.is_none() && faces >= PARALLEL_BUILD && !tints().distortion && all_cores();
    if parallel {
        let ways = Ways { per_stroke, index };
        build_in_parallel(
            &mut out, item, matrix, selection, smooth, smoothing, materials, &source, ways,
        );
    } else {
        for f in 0..faces {
            let (fill_start, edge_start) = (out.fill.len(), out.edges.len());
            source.face(
                f,
                Some(source.base(f)),
                source.wire(f),
                false,
                &mut out.fill,
                &mut out.edges,
            );
            out.fill_ranges.push(fill_start..out.fill.len());
            out.edge_ranges.push(edge_start..out.edges.len());
        }
    }
    (out.highlight, out.highlight_ranges) = source.highlight();
    // (A parallel build's runs found these as they went.)
    if !parallel {
        out.clear = source.any_clear_in(0..faces);
        out.cut = source.any_cut_in(0..faces);
    }
    if let Some(net) = patches {
        // Polygons that wrote no look (hidden) draw nothing.
        let mut looks = vec![[0, 0, PATCH_HIDDEN, 0, 0, 0]; polygons(item)];
        for (f, look) in source.patch_looks.take() {
            looks[f] = look;
        }
        let corner_uvs = source.patch_uvs.take();
        let mut smoothed = Vec::new();
        let uvs = (!corner_uvs.is_empty()).then(|| {
            let mut uvs = vec![[0.0; PATCH_UV]; net.patches.len()];
            write_patch_uvs(item, net, corner_uvs, &mut smoothed, &mut uvs);
            Arc::new(uvs)
        });
        out.patches = Some(Arc::new(PatchDraw {
            net: net.clone(),
            looks,
            uvs,
            smoothed,
            wire: palette::wireframe(),
        }));
    }
    // (The parallel build cut its runs down as it went.)
    if per_stroke && out.strokes.is_empty() {
        out.strokes = one_record_per_stroke(&std::mem::take(&mut out.edges));
    }
    if per_stroke {
        out.highlight_strokes = one_record_per_stroke(&std::mem::take(&mut out.highlight));
        out.highlight_ranges = Vec::new();
    }
    if per_stroke {
        crate::graphics::wire_crowd::mark(&mut out.strokes, 1);
    } else {
        crate::graphics::wire_crowd::mark(&mut out.edges, STROKE_CORNERS);
    }
    // A mesh nobody edits keeps no blocks; one being edited keeps each
    // polygon's, counted in records. (The parallel build counted so.)
    if per_stroke && index {
        out.edge_ranges = Vec::new();
    } else if per_stroke && !parallel {
        for r in &mut out.edge_ranges {
            *r = r.start / STROKE_CORNERS..r.end / STROKE_CORNERS;
        }
    }
    // A smaller mesh kept one record per stroke (`LIGHT_WIRE_POLYGONS`) has its wire in a buffer of its own too, and
    // every stroke of it would run through the card as an instance: with
    // 1,500 such meshes in view, orbiting was 40% slower than with six
    // corners (188 against 121 ms a frame, 2026-12-04).
    if polygons(item) >= OWN_SPACE_POLYGONS || per_stroke {
        out.wire = if per_stroke {
            WireCull::of(&out.strokes, 1)
        } else {
            WireCull::of(&out.edges, STROKE_CORNERS)
        }
        .map(Arc::new);
        // (The parallel build measured them once its runs were joined.)
        if !parallel {
            let mut clusters = FillClusters::default();
            clusters.add(&out.fill);
            out.fill_cull = Some(Arc::new(clusters.finish()));
        }
    }
    // (The parallel build's runs indexed themselves.)
    if index && !parallel {
        out.index_fill();
    }
    #[cfg(test)]
    if !index {
        crate::graphics::fill_index::tally::add(2, out.fill.len(), out.fill.len());
    }
    out.shrink();
    out
}

/// How `build_in_parallel` keeps a big mesh's lists: its wire one record
/// per stroke (`per_stroke`), its fill by corner numbers (`index`,
/// `ItemGeometry::index_fill`).
#[derive(Clone, Copy)]
struct Ways {
    per_stroke: bool,
    index: bool,
}
impl Ways {
    /// Whether each polygon's block in the wire is kept
    /// (`ItemGeometry::edge_ranges`): always for six corners; for one
    /// record per stroke, only by a mesh being edited (its fill is then
    /// plain triangles).
    fn wire_blocks(self) -> bool {
        !self.per_stroke || !self.index
    }
}

/// Runs of polygons `build_in_parallel` draws at once, per core: a few, so
/// a run of costlier polygons doesn't hold the others up, and few enough
/// that the runs in flight are a small part of a big mesh's lists.
const RUNS_IN_FLIGHT_PER_CORE: usize = 4;

/// `build`'s polygons drawn on every core (heavy-mesh-speed): opening a
/// million-polygon scene, or a tool that changes a big mesh's polygons,
/// draws all of them. The polygons are cut into runs; each worker draws its
/// run with a `Source` of its own that borrows `source`'s world points,
/// normals, topology and the drawing thread's colours, and the runs' blocks
/// are joined in polygon order, so the geometry is the same as on one
/// thread.
///
/// A few runs per core are drawn at a time and joined before the next
/// ones, and with `ways.index` each run's fill is indexed as it is joined
/// (`FillIndexer`): only the runs in flight hold plain corners. Drawn all
/// at once, every run's fill and then the joined copy of it were held
/// together: 15 GB above where a 48M-triangle scan's first frame settled
/// (2026-12-03).
#[allow(clippy::too_many_arguments)]
fn build_in_parallel(
    out: &mut ItemGeometry,
    item: &Item,
    matrix: DMat4,
    selection: &Option<Picked>,
    smooth: Option<&crate::subdivision_view::Evaluated>,
    smoothing: &SmoothingSettings,
    materials: &MaterialLooks,
    source: &Source,
    ways: Ways,
) {
    use rayon::prelude::*;
    let lent = LentInputs {
        point_faces: &source.point_faces,
        mates: &source.mates,
        protection: source.protection.as_deref(),
        full: Some(FullInputs {
            world: source
                .world
                .as_deref()
                .expect("a full build places every point"),
            faces: source
                .face_normals
                .as_deref()
                .expect("a full build has every normal"),
            pieces: source.piece_normals.as_deref(),
        }),
    };
    let state = DrawState::here();
    let faces = polygons(item);
    let in_flight = rayon::current_num_threads() * RUNS_IN_FLIGHT_PER_CORE;
    let mut size = faces.div_ceil(in_flight).max(1024);
    // One record per stroke: each run's six-corner strokes are cut down as
    // soon as it is drawn, so runs stay small enough that the corners of
    // the runs in flight are a small part of the whole.
    if ways.per_stroke {
        size = size.min(PER_STROKE_RUN);
    }
    let run = |r: usize| -> Run {
        let _state = state.lend();
        let source = Source::patched(
            item,
            matrix,
            selection,
            smooth,
            None,
            smoothing,
            materials,
            true,
            Some(lent),
        );
        let (mut fill, mut edges, mut ends) = (Vec::new(), Vec::new(), Vec::new());
        for f in r * size..((r + 1) * size).min(faces) {
            source.face(
                f,
                Some(source.base(f)),
                source.wire(f),
                false,
                &mut fill,
                &mut edges,
            );
            ends.push((fill.len(), edges.len()));
        }
        if ways.per_stroke {
            edges = one_record_per_stroke(&edges);
        }
        // Indexed here, on this run's core, rather than corner by corner
        // as the runs are joined (fill_index.rs `push_run`).
        let fill = if ways.index {
            RunFill::Indexed(IndexedRun::of(&fill, INDEX_SLOTS))
        } else {
            RunFill::Plain(fill)
        };
        let range = r * size..((r + 1) * size).min(faces);
        Run {
            fill,
            edges,
            ends,
            normals: source.piece_normals_computed.get(),
            clear: source.any_clear_in(range.clone()),
            cut: source.any_cut_in(range),
        }
    };
    let runs = faces.div_ceil(size);
    let mut joined = Joined::new(out, faces, ways);
    for first in (0..runs).step_by(in_flight) {
        let drawn: Vec<Run> = (first..(first + in_flight).min(runs))
            .into_par_iter()
            .map(run)
            .collect();
        // Each run is dropped once joined.
        for drawn in drawn {
            joined.add(out, drawn);
        }
    }
    let computed = joined.finish(out);
    source
        .piece_normals_computed
        .set(source.piece_normals_computed.get() + computed);
}

/// One run of `build_in_parallel`: its fill, its wire, each polygon's
/// ends in both, and the smooth piece normals it worked out.
struct Run {
    fill: RunFill,
    edges: Vec<EdgeVertex>,
    /// Per polygon, where its fill and wire end in the run's lists.
    ends: Vec<(usize, usize)>,
    /// Piece normals worked out.
    normals: u64,
    /// `Source::any_clear_in` and `any_cut_in` of the run's polygons, found on
    /// the run's core: asked of the whole mesh afterwards they were two
    /// more walks over every polygon on one core (0.6 s of a
    /// 5-million-triangle mesh's 4 s build, 2026-12-06).
    clear: bool,
    cut: bool,
}

/// A run's fill: every triangle's corners, or indexed already.
enum RunFill {
    Plain(Vec<WorldVertex>),
    Indexed(IndexedRun),
}

/// `build_in_parallel`'s runs joined in order into an `ItemGeometry`.
struct Joined {
    ways: Ways,
    /// The fill's corners so far (`fill_ranges` counts in plain corners
    /// even while the fill is indexed).
    corners: usize,
    /// With `ways.index`: the fill so far, by corner numbers.
    index: Option<FillIndexer>,
    /// Smooth piece normals the runs worked out.
    computed: u64,
    /// The fill's clusters, for a mesh that gets them (`FillCull`).
    clusters: bool,
}
impl Joined {
    fn new(out: &mut ItemGeometry, faces: usize, ways: Ways) -> Self {
        out.fill_ranges.reserve(faces);
        if ways.wire_blocks() {
            out.edge_ranges.reserve(faces);
        }
        // A big mesh's corners are far more than a piece's, so its table
        // takes the most slots, as `index_fill`'s would.
        let index = ways
            .index
            .then(|| FillIndexer::new(faces * 3, INDEX_SLOTS, indexed_piece()));
        Self {
            ways,
            corners: 0,
            index,
            computed: 0,
            clusters: faces >= OWN_SPACE_POLYGONS,
        }
    }
    fn add(&mut self, out: &mut ItemGeometry, run: Run) {
        let Run {
            fill,
            edges,
            ends,
            normals,
            clear,
            cut,
        } = run;
        out.clear |= clear;
        out.cut |= cut;
        let per_stroke = self.ways.per_stroke;
        let blocks = self.ways.wire_blocks();
        // (A run's ends count six corners a stroke; its records are one.)
        let (edge_base, step) = if per_stroke {
            (out.strokes.len(), STROKE_CORNERS)
        } else {
            (out.edges.len(), 1)
        };
        let fill_base = self.corners;
        let (mut fill_at, mut edge_at) = (fill_base, edge_base);
        for (fe, ee) in ends {
            let ee = ee / step;
            out.fill_ranges.push(fill_at..fill_base + fe);
            if blocks {
                out.edge_ranges.push(edge_at..edge_base + ee);
            }
            (fill_at, edge_at) = (fill_base + fe, edge_base + ee);
        }
        match (fill, &mut self.index) {
            (RunFill::Indexed(run), Some(index)) => {
                self.corners += run.corners();
                index.push_run(run);
            }
            (RunFill::Plain(fill), Some(index)) => {
                self.corners += fill.len();
                index.push(&fill);
            }
            (RunFill::Plain(fill), None) => {
                self.corners += fill.len();
                out.fill.extend_from_slice(&fill);
            }
            (RunFill::Indexed(_), None) => unreachable!("a run indexes only an indexed build"),
        }
        if per_stroke {
            out.strokes.extend_from_slice(&edges);
        } else {
            out.edges.extend_from_slice(&edges);
        }
        self.computed += normals;
    }
    /// Keeps the indexed fill (or the plain one, when indexing didn't
    /// save enough); returns the piece normals the runs worked out.
    fn finish(self, out: &mut ItemGeometry) -> u64 {
        if let Some(index) = self.index {
            match index.finish() {
                Ok(indexed) => out.set_indexed(indexed),
                Err(index) => out.fill = index.into_plain(),
            }
        }
        // The clusters of the fill as it is kept, on every core (the runs
        // came in at any number of corners, a cluster is a fixed number).
        if self.clusters {
            out.fill_cull = Some(Arc::new(FillCull::of(out)));
        }
        self.computed
    }
}

/// What one patch did, for the speed guards.
struct PatchWork {
    /// Smooth pieces rewritten.
    pieces: u64,
    /// Piece normals computed for them (each once).
    piece_normals: u64,
    /// Whether the selection highlight was rebuilt.
    highlight: bool,
    /// Its blocks rewritten in place instead.
    highlight_ranges: Vec<std::ops::Range<usize>>,
}

/// Rewrite the blocks of `dirty` polygons in place (same topology, points
/// moved). Returns `None` when a block changed size (rebuild instead).
// One argument per input the geometry depends on, as `build` takes them.
#[allow(clippy::too_many_arguments)]
fn patch(
    geometry: &mut ItemGeometry,
    item: &Item,
    matrix: DMat4,
    selection: &Option<Picked>,
    smooth: Option<&crate::subdivision_view::Evaluated>,
    patches: Option<&Arc<operandi_core::subdivision::patches::PatchNet>>,
    smoothing: &SmoothingSettings,
    materials: &MaterialLooks,
    dirty: &[usize],
    same_selection: bool,
) -> Option<PatchWork> {
    let source = Source::patched(
        item,
        matrix,
        selection,
        smooth,
        patches.map(|p| &**p),
        smoothing,
        materials,
        false,
        None,
    );
    // Untouched corners of a patch must keep the same source of colour.
    if geometry.diffuse_tag != source.diffuse_tag {
        return None;
    }
    let mut pieces = 0;
    if let Some(surface) = smooth {
        pieces = dirty
            .iter()
            .filter(|&&f| operandi_core::subdivision::is_smooth_polygon(&item.mesh, f))
            .map(|&f| surface.blocks[f].len())
            .sum();
        // Room for the normals the rewritten pieces (and their neighbours)
        // read, so the memo doesn't regrow mid-patch.
        source.piece_memo.borrow_mut().reserve(pieces * 3 / 2);
        source.point_memo.borrow_mut().reserve(pieces * 3 / 2);
    }
    let (mut fill, mut edges) = (Vec::new(), Vec::new());
    let mut lent_normals = 0;
    if patches.is_none() && dirty.len() >= PARALLEL_PATCH && all_cores() {
        let inputs = PatchInputs {
            item,
            matrix,
            selection,
            smooth,
            smoothing,
            materials,
        };
        lent_normals = patch_in_parallel(geometry, &inputs, &source, dirty)?;
    } else {
        for &f in dirty {
            fill.clear();
            edges.clear();
            source.face(
                f,
                Some(source.base(f)),
                source.wire(f),
                false,
                &mut fill,
                &mut edges,
            );
            let (fr, er) = (
                geometry.fill_ranges[f].clone(),
                geometry.edge_ranges[f].clone(),
            );
            if fr.len() != fill.len() {
                return None;
            }
            geometry.fill[fr].copy_from_slice(&fill);
            let per_stroke = !geometry.strokes.is_empty();
            write_wire(geometry.wire_block(er), &edges, per_stroke)?;
        }
    }
    // The highlight draws only selected polygons: unchanged when the
    // selection is and none of them moved (a dirty polygon is every one
    // whose drawing changed, smooth neighbours included). With the same
    // selection only the moved selected polygons' blocks are rewritten, so
    // a brush or drag over a big selection stays as cheap as without one;
    // a block that changed size rebuilds it.
    // (A wire kept per stroke keeps its highlight so too, without blocks:
    // made again when a selected polygon moved.)
    let per_stroke = !geometry.strokes.is_empty();
    let mut highlight = !same_selection
        || if per_stroke {
            dirty.iter().any(|&f| source.state(f).0)
        } else {
            geometry.highlight_ranges.len() != polygons(item)
        };
    let mut highlight_ranges = Vec::new();
    if !highlight {
        let mut unused = Vec::new();
        for &f in dirty.iter().filter(|&&f| source.state(f).0) {
            edges.clear();
            unused.clear();
            source.face(f, None, palette::selection(), true, &mut unused, &mut edges);
            let range = geometry.highlight_ranges[f].clone();
            if range.len() != edges.len() {
                highlight = true;
                break;
            }
            geometry.highlight[range.clone()].copy_from_slice(&edges);
            highlight_ranges.push(range);
        }
    }
    if highlight {
        (geometry.highlight, geometry.highlight_ranges) = source.highlight();
        highlight_ranges.clear();
        if per_stroke {
            geometry.highlight_strokes =
                one_record_per_stroke(&std::mem::take(&mut geometry.highlight));
            geometry.highlight_ranges = Vec::new();
        }
    }
    // Patch polygons: the updated net and their new looks (a dirty one now
    // hidden draws nothing).
    if let Some(draw) = geometry.patches.as_mut() {
        let draw = Arc::make_mut(draw);
        if let Some(net) = patches {
            draw.net = net.clone();
        }
        let looks = &mut draw.looks;
        for &f in dirty {
            looks[f] = [0, 0, PATCH_HIDDEN, 0, 0, 0];
        }
        for (f, look) in source.patch_looks.take() {
            looks[f] = look;
        }
        let corner_uvs = source.patch_uvs.take();
        if !corner_uvs.is_empty()
            && let Some(uvs) = draw.uvs.as_mut()
        {
            let uvs = Arc::make_mut(uvs);
            write_patch_uvs(item, &draw.net, corner_uvs, &mut draw.smoothed, uvs);
        }
    }
    Some(PatchWork {
        pieces: pieces as u64,
        piece_normals: source.piece_normals_computed.get() + lent_normals,
        highlight,
        highlight_ranges,
    })
}

/// Writes a polygon's freshly drawn strokes (`drawn`, six corners each)
/// over its block of the wire: as they are, or the first corner of each
/// for a wire kept one record per stroke (`per_stroke`). `None` when the block is
/// another size (the polygon's strokes changed in number: rebuild).
fn write_wire(block: &mut [EdgeVertex], drawn: &[EdgeVertex], per_stroke: bool) -> Option<()> {
    let step = if per_stroke { STROKE_CORNERS } else { 1 };
    if block.len() * step != drawn.len() {
        return None;
    }
    for (to, from) in block.iter_mut().zip(drawn.iter().step_by(step)) {
        // (How crowded it stands is the whole mesh's matter: kept until the
        // next build.)
        *to = EdgeVertex {
            crowded: to.crowded,
            ..*from
        };
    }
    Some(())
}

/// From this many changed polygons a patch is rewritten on every core
/// (heavy-mesh-speed): a deformer, a posed skin or a big drag moves most of
/// a mesh each frame. Fewer stay on the drawing thread, where they cost
/// less than handing them out.
const PARALLEL_PATCH: usize = 8192;

/// The inputs `patch` draws polygons from, for `patch_in_parallel`.
struct PatchInputs<'a> {
    item: &'a Item,
    matrix: DMat4,
    selection: &'a Option<Picked>,
    smooth: Option<&'a crate::subdivision_view::Evaluated>,
    smoothing: &'a SmoothingSettings,
    materials: &'a MaterialLooks,
}

/// `patch`'s rewrite of the `dirty` polygons' blocks, spread over every
/// core: the sorted polygons are cut into runs, each run's blocks are one
/// stretch of the geometry (blocks follow polygon order), and each worker
/// draws its run with a `Source` of its own, borrowing `source`'s topology
/// and the drawing thread's colours. Every polygon is drawn exactly as on
/// one thread (memos are only caches), so the geometry is the same. Returns
/// the piece normals the workers computed, or `None` when a block changed
/// size (rebuild instead).
fn patch_in_parallel(
    geometry: &mut ItemGeometry,
    inputs: &PatchInputs,
    source: &Source,
    dirty: &[usize],
) -> Option<u64> {
    use rayon::prelude::*;
    let lent = LentInputs {
        point_faces: &source.point_faces,
        mates: &source.mates,
        protection: source.protection.as_deref(),
        full: None,
    };
    let state = DrawState::here();
    let ItemGeometry {
        fill: all_fill,
        edges,
        strokes,
        fill_ranges,
        edge_ranges,
        ..
    } = geometry;
    // The wire as it is kept: six corners a stroke, or one record.
    let per_stroke = !strokes.is_empty();
    let all_edges = if per_stroke { strokes } else { edges };
    // One run per core: each run's worker makes a Source, which costs a
    // few small lookups.
    let size = dirty.len().div_ceil(rayon::current_num_threads()).max(1024);
    let mut jobs = Vec::new();
    let (mut fill_rest, mut fill_at) = (&mut all_fill[..], 0);
    let (mut edge_rest, mut edge_at) = (&mut all_edges[..], 0);
    for run in dirty.chunks(size) {
        let (first, last) = (run[0], run[run.len() - 1]);
        let (fs, fe) = (fill_ranges[first].start, fill_ranges[last].end);
        let (es, ee) = (edge_ranges[first].start, edge_ranges[last].end);
        // Blocks out of order would overlap: rebuild instead.
        if fs < fill_at || fe < fs || es < edge_at || ee < es {
            return None;
        }
        let (mine, rest) = std::mem::take(&mut fill_rest)[fs - fill_at..].split_at_mut(fe - fs);
        (fill_rest, fill_at) = (rest, fe);
        let (edges, rest) = std::mem::take(&mut edge_rest)[es - edge_at..].split_at_mut(ee - es);
        (edge_rest, edge_at) = (rest, ee);
        jobs.push((run, mine, fs, edges, es));
    }
    let (fill_ranges, edge_ranges) = (&*fill_ranges, &*edge_ranges);
    let normals: Option<Vec<u64>> = jobs
        .into_par_iter()
        .map(|(run, fill_out, fill_base, edge_out, edge_base)| {
            let _state = state.lend();
            let source = Source::patched(
                inputs.item,
                inputs.matrix,
                inputs.selection,
                inputs.smooth,
                None,
                inputs.smoothing,
                inputs.materials,
                false,
                Some(lent),
            );
            let (mut fill, mut edges) = (Vec::new(), Vec::new());
            for &f in run {
                fill.clear();
                edges.clear();
                source.face(
                    f,
                    Some(source.base(f)),
                    source.wire(f),
                    false,
                    &mut fill,
                    &mut edges,
                );
                let (fr, er) = (&fill_ranges[f], &edge_ranges[f]);
                if fr.len() != fill.len() {
                    return None;
                }
                fill_out[fr.start - fill_base..fr.end - fill_base].copy_from_slice(&fill);
                let block = &mut edge_out[er.start - edge_base..er.end - edge_base];
                write_wire(block, &edges, per_stroke)?;
            }
            Some(source.piece_normals_computed.get())
        })
        .collect();
    Some(normals?.into_iter().sum())
}

/// Keep three quarters of the shaded material visible under a pointer hover.
pub const POLYGON_HOVER_OPACITY: f32 = 0.25;

/// The rollover overlay for polygon `face` of an item: its fill (or its
/// smooth pieces) in the rollover color and its edges, highlighted.
pub fn rollover(
    item: &Item,
    matrix: DMat4,
    face: usize,
    smooth: Option<&crate::subdivision_view::Evaluated>,
    fill: bool,
    out: &mut ItemGeometry,
) {
    // The rollover colour for this polygon's kind (Face, Subdivision or
    // Catmull-Clark).
    let color = palette::polygon_rollover(&item.mesh, face);
    let tint = fill.then(|| color.gamma_multiply(POLYGON_HOVER_OPACITY));
    highlight(item, matrix, face, smooth, color, tint, out);
}

/// Add polygon edges and an optional fill. MeshBlend uses its strip colour
/// for both. A rollover can supply the tint through the material draw.
pub fn highlight(
    item: &Item,
    matrix: DMat4,
    face: usize,
    smooth: Option<&crate::subdivision_view::Evaluated>,
    color: Color32,
    fill: Option<Color32>,
    out: &mut ItemGeometry,
) {
    let start = out.fill.len();
    rollover_pieces(item, matrix, face, smooth, color, fill, out);
    // Mirroring placement: keep the overlay's triangles facing outward.
    if matrix.determinant() < 0. {
        for t in out.fill[start..].as_chunks_mut::<3>().0 {
            t.swap(1, 2);
        }
    }
}

/// MSS-90: a picked selection row's edges (point pairs) as wide strokes
/// and its points as small crosses, in `color`, over `item`.
pub fn selection_op_marks(
    item: &Item,
    matrix: DMat4,
    edges: &[(u32, u32)],
    points: &[u32],
    color: Color32,
    out: &mut ItemGeometry,
) {
    let mesh = item.mesh.shared();
    let at = |v: u32| matrix.transform_point3(mesh.vertices[v as usize]);
    for &(a, b) in edges {
        stroke(&mut out.edges, at(a), at(b), true, color);
    }
    if points.is_empty() {
        return;
    }
    let size = mesh.bounds().map_or(1., |(lo, hi)| (hi - lo).length()) * POINT_MARK_FRACTION;
    for &v in points {
        let p = at(v);
        for axis in [DVec3::X, DVec3::Y, DVec3::Z] {
            let d = matrix.transform_vector3(axis).normalize_or_zero() * size;
            stroke(&mut out.edges, p - d, p + d, true, color);
        }
    }
}
/// A point mark's half size, as a fraction of its mesh's bounding-box
/// diagonal (MSS-90 marks points; Operandi's own size).
const POINT_MARK_FRACTION: f64 = 0.01;

/// A vertex-map colour with its alpha as the shader's highlight mark: 0
/// when the polygon's colour is a highlight (selection, locked, rollover)
/// that goes on top of the display style (display_shading.rs
/// `shade_marked`), else opaque.
fn marked(map: Color32, highlight: bool) -> Color32 {
    let [r, g, b, _] = map.to_array();
    Color32::from_rgba_premultiplied(r, g, b, if highlight { 0 } else { 255 })
}

/// A rollover corner: flat-shaded (no normal of its own), and the rollover
/// color on top of every style.
fn rollover_corner(p: DVec3, color: Color32) -> WorldVertex {
    WorldVertex {
        position: p.as_vec3().to_array(),
        normal: [0.; 3],
        color,
        map: marked(color, true),
        uv: crate::uv_checker::NO_UV,
        program: 0,
        tint: Tint::default(),
    }
}

fn rollover_pieces(
    item: &Item,
    matrix: DMat4,
    face: usize,
    smooth: Option<&crate::subdivision_view::Evaluated>,
    color: Color32,
    fill: Option<Color32>,
    out: &mut ItemGeometry,
) {
    let mesh = &item.mesh;
    let Some(f) = mesh.faces.get(face) else {
        return;
    };
    if mesh.is_polyline(face) {
        return;
    }
    if operandi_core::subdivision::is_smooth_polygon(mesh, face)
        && let Some(surface) = smooth
    {
        for (sf, piece) in surface.mesh.faces.iter().enumerate() {
            if surface.sources[sf] != face {
                continue;
            }
            let v = &piece.vertices;
            let points: Vec<DVec3> = v
                .iter()
                .map(|&i| matrix.transform_point3(surface.mesh.vertices[i as usize]))
                .collect();
            if let Some(fill) = fill {
                for i in 1..points.len().saturating_sub(1) {
                    for j in [0, i, i + 1] {
                        out.fill.push(rollover_corner(points[j], fill));
                    }
                }
            }
            let n = v.len();
            for i in (0..n).filter(|&i| surface.traced[sf][i]) {
                stroke(&mut out.edges, points[i], points[(i + 1) % n], true, color);
            }
        }
        return;
    }
    let points: Vec<DVec3> = f
        .vertices
        .iter()
        .map(|&v| matrix.transform_point3(mesh.vertices[v as usize]))
        .collect();
    if let Some(fill) = fill {
        for t in corners(mesh, face) {
            for c in t {
                out.fill.push(rollover_corner(points[c], fill));
            }
        }
    }
    let n = points.len();
    for i in 0..n {
        stroke(&mut out.edges, points[i], points[(i + 1) % n], true, color);
    }
}

/// N13 (Jason, 2026-11-16: wireframe lines were very thick): the plain
/// wire width in points, sized in device pixels so a Retina display draws
/// one pixel (1.5 in wireframe views), not two (three). On a standard
/// display this is the old 1 point (1.5). Below one pixel per point (an
/// Interface Scale under 100% on a standard display) it stays one device
/// pixel rather than thinning to a faint fraction of one.
pub fn plain_wire_width(wire: bool, pixels_per_point: f32) -> f32 {
    let pixels = if wire { 1.5 } else { 1. };
    pixels / pixels_per_point.max(0.25)
}

/// The camera as the shader's uniform: eye (w: the orthographic depth
/// offset, 0 in perspective), right, up, forward (w: the view distance
/// over the orthographic depth range) (vec4 each),
/// then (sx, sy, perspective, near clip in perspective or depth divisor in
/// orthographic) and (viewport
/// width, height in points, plain edge width, 0).
pub fn camera_uniform(camera: &Camera, r: Rect, wire: bool) -> [f32; 24] {
    let (eye, right, up, forward) = camera.basis();
    let (w, h) = (r.width() as f64, r.height() as f64);
    let perspective = camera.view == View::Perspective;
    let lens = camera.lens;
    let (sx, sy) = if perspective {
        (2. * h * lens / w, 2. * lens)
    } else {
        (
            2. * h * lens / (camera.distance * w),
            2. * lens / camera.distance,
        )
    };
    let v = |d: DVec3| [d.x as f32, d.y as f32, d.z as f32, 0.];
    let mut out = [0f32; 24];
    let (offset, range) = camera.ortho_depth();
    out[0..4].copy_from_slice(&v(eye));
    out[3] = offset as f32;
    // forward.w: the view distance in orthographic depth units, so the
    // wire's pull toward the eye stays a fraction of the zoom, as before.
    out[15] = if perspective {
        0.
    } else {
        (camera.distance / range) as f32
    };
    out[4..8].copy_from_slice(&v(right));
    out[8..12].copy_from_slice(&v(up));
    out[12..16].copy_from_slice(&v(forward));
    out[16..20].copy_from_slice(&[
        sx as f32,
        sy as f32,
        if perspective { 1. } else { 0. },
        if perspective { camera.near() } else { range } as f32,
    ]);
    out[20..24].copy_from_slice(&[w as f32, h as f32, if wire { 1.5 } else { 1. }, 0.]);
    out
}

/// A graph layer's coordinates on a mesh whose points span `lo`..`hi`,
/// placed by `world` (`graph_view::GraphSpace`).
fn graph_space(lo: DVec3, hi: DVec3, world: DMat4) -> operandi_core::graph_view::GraphSpace {
    let rows = |m: DMat4| {
        let c = m.to_cols_array_2d();
        let mut out = [0.; 12];
        for r in 0..3 {
            for k in 0..4 {
                out[r * 4 + k] = c[k][r];
            }
        }
        out
    };
    let n = glam::DMat3::from_mat4(world).inverse().transpose();
    let n = n.to_cols_array_2d();
    let mut normal = [0.; 9];
    for r in 0..3 {
        for k in 0..3 {
            normal[r * 3 + k] = n[k][r];
        }
    }
    operandi_core::graph_view::GraphSpace {
        generated: operandi_core::graph_view::GraphSpace::generated_for(lo.into(), hi.into()),
        to_world: rows(world),
        normal_to_world: normal,
    }
}

/// NM-40 (provisional, NM-Q07): when a graph's surface can't be drawn from
/// its nodes (`MaterialLooks::with_graph`), a Node Material shows one
/// colour (its plain base colour, else grey) over the layers by its
/// coverage, as Diffuse Color at full Amount.
fn node_stand_in(
    tree: &operandi_core::shader_tree::ShaderTree,
    mut surface: operandi_core::shader_eval::Surface,
) -> operandi_core::shader_eval::Surface {
    use operandi_core::shader_eval::{Ch, Expr, Mix};
    let Some(n) = surface.node.clone() else {
        return surface;
    };
    let colour = tree.node_viewport_colour(&n);
    for (ch, value) in [(Ch::DiffuseColor, colour), (Ch::DiffuseAmount, [1.; 3])] {
        let i = ch as usize;
        let below = std::mem::replace(&mut surface.channels[i], Expr::scalar(0.));
        surface.channels[i] = Expr::mix(Mix::Blend, n.coverage.clone(), below, Expr::Const(value));
    }
    surface
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A Subdivision mesh's patch UVs come from the smoothed grids of
    /// the polygon's map, corner by corner (SUV-01); the grids are made
    /// once while the map and polygons stay; Linear UVs and polygons
    /// without a map go back to the bilinear corners (SDV-15).
    #[test]
    fn patch_uvs_follow_the_smoothed_surface() {
        use operandi_core::subdivision::{self, patches};
        let mut scene = operandi_core::Scene::default();
        scene.new_mesh().unwrap();
        let quad = |vertices: Vec<u32>| operandi_core::Face {
            vertices,
            uv: None,
            material: String::new(),
            smooth: false,
            part: None,
            material_label: None,
        };
        let mut mesh = Mesh {
            vertices: (0..9)
                .map(|i| glam::DVec3::new((i % 3) as f64, (i / 3) as f64, 0.0))
                .collect(),
            faces: vec![
                quad(vec![0, 1, 4, 3]),
                quad(vec![1, 2, 5, 4]),
                quad(vec![3, 4, 7, 6]),
                quad(vec![4, 5, 8, 7]),
            ]
            .into(),
            ..Default::default()
        };
        mesh.attributes.representations = vec![operandi_core::PolygonRepresentation::Subdivs; 4];
        let rows: Vec<Vec<Option<glam::DVec2>>> = mesh
            .faces
            .iter()
            .map(|f| {
                f.vertices
                    .iter()
                    .map(|&v| Some(mesh.vertices[v as usize].truncate() * 0.5))
                    .collect()
            })
            .collect();
        mesh.uv_maps =
            std::collections::BTreeMap::from([("Texture".to_string(), rows.clone())]).into();
        scene.items[0].mesh = mesh.clone().into();
        let item = scene.items[0].clone();
        let net = patches::build(&mesh, 2).unwrap();
        let corners = |f: usize| -> Vec<[f32; 2]> {
            rows[f]
                .iter()
                .map(|u| u.unwrap().as_vec2().to_array())
                .collect()
        };
        let entries = |map: Option<&str>| -> Vec<(usize, PatchUv)> {
            (0..4)
                .map(|f| {
                    (
                        f,
                        PatchUv {
                            corners: corners(f),
                            map: map.map(str::to_owned),
                        },
                    )
                })
                .collect()
        };
        let mut smoothed = Vec::new();
        let mut uvs = vec![[0.0; PATCH_UV]; net.patches.len()];
        write_patch_uvs(
            &item,
            &net,
            entries(Some("Texture")),
            &mut smoothed,
            &mut uvs,
        );
        let settings = item.subdivision.clone().unwrap_or_default();
        let want = subdivision::patch_uv_grids(&mesh, &rows, patches::Scheme::Curved, &settings);
        for f in 0..4 {
            for (k, p) in net.blocks[f].clone().enumerate() {
                let grid = want.at(f, k).unwrap();
                let flat: [f32; PATCH_UV] = std::array::from_fn(|i| grid[i / 2][i % 2]);
                assert_eq!(uvs[p as usize], flat, "polygon {f} corner {k}");
            }
        }
        // Smoothing moves the outer corners' inner controls: not the
        // bilinear grid.
        assert_ne!(uvs[0], bilinear_patch_uvs(&corners(0), 0));
        // Kept: a second write reuses the grids.
        let kept = smoothed[0].grids.clone();
        write_patch_uvs(
            &item,
            &net,
            entries(Some("Texture")),
            &mut smoothed,
            &mut uvs,
        );
        assert!(Arc::ptr_eq(&kept, &smoothed[0].grids));
        // No map: the bilinear corners.
        write_patch_uvs(&item, &net, entries(None), &mut smoothed, &mut uvs);
        assert_eq!(uvs[0], bilinear_patch_uvs(&corners(0), 0));
        // Linear UVs: the bilinear corners too.
        let mut linear = scene.items[0].clone();
        linear.subdivision = Some(subdivision::SubdivisionSettings {
            linear_uvs: true,
            ..settings
        });
        write_patch_uvs(
            &linear,
            &net,
            entries(Some("Texture")),
            &mut smoothed,
            &mut uvs,
        );
        assert_eq!(uvs[0], bilinear_patch_uvs(&corners(0), 0));
    }

    /// A fill's clusters worked out on every core (`FillCull::of`), from
    /// the plain fill or from the same fill indexed in pieces, are the
    /// ones made of its corners in order (`FillClusters`).
    #[test]
    fn clusters_made_on_every_core_are_the_ones_made_in_order() {
        let corner = |k: usize| {
            let k = k as f32;
            WorldVertex {
                position: [(k * 0.37).sin() * 5., (k * 0.11).cos() * 3., k * 0.01],
                normal: [0., 0., 1.],
                color: Color32::WHITE,
                map: Color32::WHITE,
                uv: [0., 0.],
                program: 0,
                tint: Default::default(),
            }
        };
        // A strip: each triangle shares two corners with the one before.
        // Not a whole number of clusters, and several groups of them.
        let triangles = FILL_CLUSTER / 3 * FILL_GROUP * 2 + 5;
        let fill: Vec<WorldVertex> = (0..triangles)
            .flat_map(|t| [corner(t), corner(t + 1), corner(t + 2)])
            .collect();
        let mut in_order = FillClusters::default();
        in_order.add(&fill);
        let in_order = in_order.finish();
        let plain = ItemGeometry {
            fill: fill.clone(),
            ..Default::default()
        };
        assert_eq!(FillCull::of(&plain), in_order);
        // Indexed, in pieces of 100 corners at most.
        let mut index = FillIndexer::new(fill.len(), 1 << 10, 100);
        index.push(&fill);
        let mut indexed = ItemGeometry::default();
        indexed.set_indexed(index.finish().ok().expect("a strip shares its corners"));
        assert!(indexed.index_pieces.len() > 3);
        assert_eq!(FillCull::of(&indexed), in_order);
    }

    /// Clusters measured again where an edit rewrote records
    /// (`WireCull::remeasure`, `FillCull::remeasure`) are the ones a
    /// fresh measure of the whole list makes: when strokes only moved,
    /// and when one more of them never fades.
    #[test]
    fn clusters_measured_again_after_an_edit_are_a_fresh_measure() {
        let stroke = |k: usize, always: bool| {
            let k = k as f32;
            EdgeVertex {
                a: [k * 0.1, (k * 0.3).sin(), 0.],
                b: [k * 0.1 + 0.1, (k * 0.3).cos(), 0.2],
                end: 0.,
                side: 0.,
                width: 0.,
                color: Color32::WHITE,
                uses: 1.,
                sides: [[0., 0., 1.], [0., 0., 1.]],
                always,
                crowded: false,
            }
        };
        // Three and a bit clusters; every 100th stroke never fades.
        let mut strokes: Vec<EdgeVertex> = (0..WIRE_CLUSTER * 3 + 40)
            .map(|k| stroke(k, k % 100 == 0))
            .collect();
        let mut cull = WireCull::of(&strokes, 1).unwrap();
        // Moved: some plain strokes, and one that never fades (stroke 600).
        let moved = [WIRE_CLUSTER - 3..WIRE_CLUSTER + 5, 598..603];
        for k in moved.iter().cloned().flatten() {
            strokes[k].b[1] += 5.;
        }
        let features = cull.remeasure(&strokes, &moved).unwrap();
        assert_eq!(cull, WireCull::of(&strokes, 1).unwrap());
        // Stroke 600 is the 7th that never fades; clusters 0 and 1 were
        // measured, and their entries are the ones to send again.
        assert_eq!(features, WireFeatures::Rewritten(vec![0..6, 6..11]));
        // One more never fades: the list is made again, later clusters'
        // places in it moved.
        strokes[WIRE_CLUSTER + 1].always = true;
        let one = std::slice::from_ref(&(WIRE_CLUSTER + 1..WIRE_CLUSTER + 2));
        assert_eq!(cull.remeasure(&strokes, one), Some(WireFeatures::Remade));
        assert_eq!(cull, WireCull::of(&strokes, 1).unwrap());
        // Another wire's clusters are left alone.
        assert_eq!(cull.remeasure(&strokes[..WIRE_CLUSTER], one), None);

        // The fill: corners moved in two clusters of different groups.
        let corner = |k: usize| WorldVertex {
            position: [
                (k as f32 * 0.37).sin() * 5.,
                (k as f32 * 0.11).cos() * 3.,
                k as f32 * 0.01,
            ],
            normal: [0., 0., 1.],
            color: Color32::WHITE,
            map: Color32::WHITE,
            uv: [0., 0.],
            program: 0,
            tint: Default::default(),
        };
        let mut fill: Vec<WorldVertex> = (0..FILL_CLUSTER * (FILL_GROUP + 3) + 9)
            .map(corner)
            .collect();
        let plain = |fill: &[WorldVertex]| {
            FillCull::of(&ItemGeometry {
                fill: fill.to_vec(),
                ..Default::default()
            })
        };
        let mut cull = plain(&fill);
        let moved = [
            3..9,
            FILL_CLUSTER * (FILL_GROUP + 1) - 3..FILL_CLUSTER * (FILL_GROUP + 1) + 3,
        ];
        for k in moved.iter().cloned().flatten() {
            fill[k].position[2] += 4.;
        }
        assert!(cull.remeasure(&fill, &moved));
        assert_eq!(cull, plain(&fill));
        assert!(!cull.remeasure(&fill[..FILL_CLUSTER], &moved));
    }

    #[test]
    fn every_mesh_nobody_edits_takes_the_light_wire() {
        // Every mesh big enough for a buffer of its own, however roomy
        // the card...
        let always = PER_STROKE_ALWAYS_POLYGONS;
        assert!(per_stroke_when(50_000, false, always));
        assert!(per_stroke_when(LIGHT_WIRE_POLYGONS, false, always));
        assert!(!per_stroke_when(LIGHT_WIRE_POLYGONS - 1, false, always));
        // ...and one being edited from the size that has buffers of its
        // own (its edits rewrite its polygons' records); a smaller one
        // keeps six corners in the shared buffers.
        assert!(!per_stroke_when(OWN_SPACE_POLYGONS - 1, true, always));
        assert!(per_stroke_when(OWN_SPACE_POLYGONS, true, always));
        assert!(per_stroke_when(PER_STROKE_ALWAYS_POLYGONS, true, always));
    }

    /// Review B7: a 13.1-million-polygon mesh being edited keeps the light
    /// wire on any card (six corners would be 4.7 GB of a 12 GB one). The
    /// card's own limit still follows its budget, and a budget that
    /// wobbles moves nothing.
    #[test]
    fn an_edited_mesh_too_big_for_the_card_takes_the_light_wire() {
        const GB: u64 = 1 << 30;
        let bike_part = 13_100_000;
        let mut resident = Resident::default();
        assert_eq!(resident.wire_limit(), PER_STROKE_ALWAYS_POLYGONS);
        assert!(per_stroke_when(bike_part, true, resident.wire_limit()));
        resident.set_card_budget(12 * GB);
        let on_12 = resident.wire_limit();
        assert!(per_stroke_when(bike_part, true, on_12));
        assert!(per_stroke_when(5_000_000, true, on_12));
        // A tenth less budget: the limit stays where it was.
        resident.set_card_budget(11 * GB);
        assert_eq!(resident.wire_limit(), on_12);
        resident.set_card_budget(6 * GB);
        assert!(resident.wire_limit() < on_12);
        resident.set_card_budget(48 * GB);
        assert_eq!(resident.wire_limit(), PER_STROKE_ALWAYS_POLYGONS);
    }
    use eframe::egui::{pos2, vec2};

    /// N13: one device pixel on Retina (two pixels before), unchanged on a
    /// standard display.
    #[test]
    fn plain_wire_is_one_device_pixel() {
        assert_eq!(plain_wire_width(false, 2.), 0.5);
        assert_eq!(plain_wire_width(true, 2.), 0.75);
        assert_eq!(plain_wire_width(false, 1.), 1.);
        assert_eq!(plain_wire_width(true, 1.), 1.5);
        // Windows 125% and a 75% Interface Scale: still one device pixel.
        assert!((plain_wire_width(false, 1.25) * 1.25 - 1.).abs() < 1e-6);
        assert!((plain_wire_width(false, 0.75) * 0.75 - 1.).abs() < 1e-6);
    }

    /// The shader's projection, written out on the CPU.
    fn shader_project(u: &[f32; 24], p: DVec3) -> Option<[f64; 3]> {
        let get = |i: usize| DVec3::new(u[i] as f64, u[i + 1] as f64, u[i + 2] as f64);
        let d = p - get(0);
        let z = d.dot(get(12));
        let x = d.dot(get(4)) * u[16] as f64;
        let y = d.dot(get(8)) * u[17] as f64;
        if u[18] > 0.5 {
            (z >= u[19] as f64).then(|| [x / z, y / z, (z - u[19] as f64) / z])
        } else {
            Some([x, y, (z + u[3] as f64) / u[19] as f64])
        }
    }

    #[test]
    fn shader_projection_matches_the_cpu_projection() {
        let r = Rect::from_min_size(pos2(100., 50.), vec2(1917., 1264.));
        for view in [View::Perspective, View::Front, View::Top] {
            let camera = Camera {
                view,
                yaw: 0.7,
                pitch: 0.3,
                distance: 6.,
                ..Default::default()
            };
            let u = camera_uniform(&camera, r, false);
            for p in [
                DVec3::new(0.3, -0.2, 0.5),
                DVec3::new(-1., 1.5, 2.),
                DVec3::ZERO,
            ] {
                let (Some(cpu), Some(gpu)) = (camera.project(p, r), shader_project(&u, p)) else {
                    panic!("{view:?} {p}")
                };
                let ndc = crate::outline::vertex(&camera, r, cpu, Color32::WHITE).position;
                for k in 0..3 {
                    assert!(
                        (ndc[k] as f64 - gpu[k]).abs() < 1e-4,
                        "{view:?} {p} {k}: {ndc:?} {gpu:?}"
                    );
                }
            }
        }
    }

    /// A mesh whose wire is kept one record per stroke keeps its selected
    /// polygons' highlight that way too: the same strokes, a sixth of the
    /// records, and nothing left in the six-corner list.
    #[test]
    fn a_per_stroke_mesh_keeps_its_highlight_per_stroke() {
        let mut scene = operandi_core::Scene::default();
        scene.new_mesh().unwrap();
        scene.items[0].mesh = Mesh::box_mesh(DVec3::ZERO, DVec3::ONE, 1).unwrap().into();
        let item = scene.items[0].clone();
        let selected = || Some((false, BTreeSet::from([0, 1]), BTreeSet::new()));
        let build = || {
            Resident::default()
                .item(
                    &item,
                    DMat4::IDENTITY,
                    selected(),
                    None,
                    &SmoothingSettings::default(),
                )
                .0
        };
        let corners = build();
        set_per_stroke_from(Some(0));
        let strokes = build();
        set_per_stroke_from(None);
        assert!(!corners.highlight.is_empty() && corners.highlight_strokes.is_empty());
        assert!(strokes.highlight.is_empty() && strokes.highlight_ranges.is_empty());
        assert_eq!(
            strokes.highlight_strokes,
            one_record_per_stroke(&corners.highlight)
        );
        assert_eq!(
            strokes.highlight_strokes.len() * STROKE_CORNERS,
            corners.highlight.len()
        );
        assert!(strokes.highlight_strokes.iter().all(|e| e.width == 2.));
    }

    #[test]
    fn geometry_is_reused_until_the_item_changes() {
        let mut scene = operandi_core::Scene::default();
        scene.new_mesh().unwrap();
        scene.items[0].mesh = Mesh::box_mesh(DVec3::ZERO, DVec3::ONE, 1).unwrap().into();
        let mut resident = Resident::default();
        let item = scene.items[0].clone();
        let (g, first, _) = resident.item(
            &item,
            DMat4::IDENTITY,
            None,
            None,
            &SmoothingSettings::default(),
        );
        // 6 quads -> 12 triangles; each of the 12 edges two quads share is
        // stroked once, for both.
        assert_eq!((g.fill.len(), g.edges.len()), (36, 12 * 6));
        assert_eq!(
            resident
                .item(
                    &item,
                    DMat4::IDENTITY,
                    None,
                    None,
                    &SmoothingSettings::default()
                )
                .1,
            first
        );
        let selected = Some((false, BTreeSet::from([0]), BTreeSet::new()));
        let (g, second, _) = resident.item(
            &item,
            DMat4::IDENTITY,
            selected.clone(),
            None,
            &SmoothingSettings::default(),
        );
        assert_ne!(second, first);
        // The selected quad's 4 sides are drawn again, highlighted, on top.
        assert_eq!(g.highlight.len(), 24);
        assert!(g.highlight.iter().all(|e| e.width == 2.));
        // Moving one point patches only the polygons near it, to the same
        // result as a full build.
        let mut moved = item.clone();
        let mut mesh = (*moved.mesh).clone();
        mesh.vertices[0].x -= 0.25;
        moved.mesh = mesh.into();
        let (g, third, patch) = resident.item(
            &moved,
            DMat4::IDENTITY,
            selected.clone(),
            None,
            &SmoothingSettings::default(),
        );
        let patch = patch.expect("a patch, not a rebuild");
        assert_eq!(patch.from, second);
        assert!(third > second);
        let fresh = Resident::default()
            .item(
                &moved,
                DMat4::IDENTITY,
                selected,
                None,
                &SmoothingSettings::default(),
            )
            .0;
        assert_eq!(g.fill, fresh.fill);
        assert_eq!(g.edges, fresh.edges);
        assert_eq!(g.highlight, fresh.highlight);
        // The same selection: only the moved selected quad's sides are
        // rewritten in the highlight, not the whole of it.
        assert!(!patch.highlight, "highlight patched, not rebuilt");
        assert_eq!(patch.highlight_ranges, vec![0..24]);
        assert_eq!(g.highlight_ranges, fresh.highlight_ranges);
        // A new placement rebuilds.
        assert!(
            resident
                .item(
                    &moved,
                    DMat4::from_scale(DVec3::splat(2.)),
                    None,
                    None,
                    &SmoothingSettings::default()
                )
                .2
                .is_none()
        );
    }

    /// A whole-item drag reuses the geometry through a matrix that lands
    /// it where a rebuild would; outside a drag, a mirroring change, or a
    /// mesh edit at a new placement, it rebuilds.
    /// A box item and a copy of it with one point moved (same polygons).
    fn box_and_moved() -> (Item, Item) {
        let mut scene = operandi_core::Scene::default();
        scene.new_mesh().unwrap();
        scene.items[0].mesh = Mesh::box_mesh(DVec3::ZERO, DVec3::ONE, 1).unwrap().into();
        let item = scene.items[0].clone();
        let mut moved = item.clone();
        let mut mesh = (*moved.mesh).clone();
        mesh.vertices[0] += DVec3::new(0.1, 0.2, 0.3);
        moved.mesh = mesh.into();
        (item, moved)
    }
    fn drawn(resident: &mut Resident, item: &Item) -> (Arc<ItemGeometry>, u64, Option<Patch>) {
        resident.item(
            item,
            DMat4::IDENTITY,
            None,
            None,
            &SmoothingSettings::default(),
        )
    }

    #[test]
    fn lists_go_back_once_the_card_holds_them() {
        let (item, _) = box_and_moved();
        let none = std::collections::HashSet::new();
        let mut resident = Resident::default();
        let (g, first, _) = drawn(&mut resident, &item);
        assert!(!g.released && resident.lists_held());
        assert_eq!(resident.pending_bytes(), g.bytes());
        assert_eq!(resident.bytes(), g.bytes());
        // Not on the card yet: kept.
        resident.release(|_, _| false, &none, u64::MAX);
        assert_eq!((resident.releases(), resident.pending_bytes()), (0, 0));
        assert!(resident.lists_held());
        // Uploaded: the lists go, the counts and the generation stay, and
        // drawing it again builds nothing.
        resident.release(
            |id, generation| (id, generation) == (item.id, first),
            &none,
            u64::MAX,
        );
        assert_eq!(resident.releases(), 1);
        assert!(!resident.lists_held());
        assert_eq!(resident.bytes(), 0);
        assert_eq!(resident.drawn_triangles(&item), Some(12));
        let (husk, again, patch) = drawn(&mut resident, &item);
        assert!(husk.released && husk.fill.is_empty() && husk.fill_ranges.is_empty());
        assert_eq!((again, resident.builds()), (first, 1));
        assert!(patch.is_none());
        assert!(resident.geometry(item.id).is_some_and(|g| g.released));
        assert_eq!(resident.released(item.id), Some(first));
        // The card lost it: forgotten, then built again.
        resident.forget(item.id);
        let (g, next, _) = drawn(&mut resident, &item);
        assert!(!g.released && next != first);
        assert_eq!(resident.builds(), 2);
    }

    #[test]
    fn an_edit_builds_released_lists_once_and_keeps_them_warm() {
        let (item, moved) = box_and_moved();
        let none = std::collections::HashSet::new();
        let mut resident = Resident::default();
        resident.begin_frame(1);
        drawn(&mut resident, &item);
        resident.release(|_, _| true, &none, u64::MAX);
        assert_eq!(resident.releases(), 1);
        // The first edit can't patch lists that are gone: one build, equal
        // to a fresh one.
        resident.begin_frame(2);
        let (g, _, patch) = drawn(&mut resident, &moved);
        assert!(patch.is_none() && !g.released);
        assert_eq!(resident.builds(), 2);
        assert_eq!(g.fill, drawn(&mut Resident::default(), &moved).0.fill);
        // Its lists stay for the frames after an edit (a posed skin changes
        // every frame), so the next edit patches.
        resident.begin_frame(2 + WARM_FRAMES);
        resident.release(|_, _| true, &none, u64::MAX);
        assert_eq!(resident.releases(), 1);
        let (g, _, patch) = drawn(&mut resident, &item);
        assert!(patch.is_some() && !g.released);
        assert_eq!((resident.builds(), resident.patches()), (2, 1));
        // Then they go.
        resident.begin_frame(3 + 2 * WARM_FRAMES);
        resident.release(|_, _| true, &none, u64::MAX);
        assert_eq!(resident.releases(), 2);
        assert!(!resident.lists_held());
        assert_eq!(resident.drawn_triangles(&item), Some(12));
    }

    #[test]
    fn active_meshes_keep_their_lists_within_the_budget() {
        let mut scene = operandi_core::Scene::default();
        for _ in 0..3 {
            scene.new_mesh().unwrap();
        }
        for item in &mut scene.items {
            item.mesh = Mesh::box_mesh(DVec3::ZERO, DVec3::ONE, 1).unwrap().into();
        }
        let ids: Vec<u64> = scene.items.iter().map(|i| i.id).collect();
        let active: std::collections::HashSet<u64> = ids.iter().copied().collect();
        let mut resident = Resident::default();
        let one = drawn(&mut resident, &scene.items[0]).0.bytes();
        drawn(&mut resident, &scene.items[1]);
        drawn(&mut resident, &scene.items[2]);
        // Never edited, but selected and ready to edit: kept for their
        // first edit to patch, however many frames pass.
        resident.begin_items(std::iter::empty(), ids.iter().copied(), true);
        resident.begin_frame(1_000);
        resident.release(|_, _| true, &active, u64::MAX);
        assert_eq!(resident.releases(), 0);
        // A point of the second moves: a patch.
        let mut moved = scene.items[1].clone();
        let mut mesh = (*moved.mesh).clone();
        mesh.vertices[0] += DVec3::X;
        moved.mesh = mesh.into();
        assert!(drawn(&mut resident, &moved).2.is_some());
        // Room for two: the edited one first, then one of the others.
        resident.release(|_, _| true, &active, 2 * one);
        assert_eq!(resident.releases(), 1);
        assert!(!resident.geometry(ids[1]).unwrap().released);
        // No room at all: the last edited still stays.
        resident.release(|_, _| true, &active, 0);
        assert_eq!(resident.releases(), 2);
        assert!(!resident.geometry(ids[1]).unwrap().released);
        // Selected but not held ready to edit (too many polygons selected
        // at once), and its edit long ago: gone too.
        resident.begin_items(std::iter::empty(), std::iter::empty(), true);
        resident.begin_frame(2_000);
        resident.release(|_, _| true, &active, u64::MAX);
        assert_eq!(resident.releases(), 3);
        assert!(!resident.lists_held());
    }

    /// An item no view shows keeps its geometry while there is room, so
    /// showing it again builds nothing; with no room it goes as before.
    #[test]
    fn a_hidden_item_stays_built_while_there_is_room() {
        let item = box_and_moved().0;
        let scene = [item.clone()];
        let (shown, nobody) = ([item.id].into_iter().collect(), Default::default());
        let mut resident = Resident::default();
        drawn(&mut resident, &item);
        // Shown: nothing is parked.
        assert!(resident.park(scene.iter(), &shown, true).is_empty());
        // Its eye goes off: parked, and `retain` keeps it.
        assert!(
            resident
                .park(scene.iter(), &nobody, true)
                .contains(&item.id)
        );
        resident.retain(&nobody);
        assert!(resident.holds(item.id) && resident.parked(item.id));
        // Shown again: the same geometry, nothing built.
        resident.park(scene.iter(), &shown, true);
        resident.retain(&shown);
        drawn(&mut resident, &item);
        assert_eq!(resident.builds(), 1);
        // Its mesh changed while hidden: not its geometry any more.
        let moved = box_and_moved().1;
        assert!(resident.park([moved].iter(), &nobody, true).is_empty());
        // No room: it goes.
        assert!(resident.park(scene.iter(), &nobody, false).is_empty());
        resident.retain(&nobody);
        assert!(!resident.holds(item.id));
    }

    #[test]
    fn deselected_meshes_give_their_lists_back() {
        let item = box_and_moved().0;
        let mut resident = Resident::default();
        resident.begin_items(std::iter::empty(), [item.id].into_iter(), true);
        drawn(&mut resident, &item);
        // No longer selected: gone.
        resident.begin_frame(2_000);
        resident.release(|_, _| true, &std::collections::HashSet::new(), u64::MAX);
        assert_eq!(resident.releases(), 1);
        assert!(!resident.lists_held());
    }

    #[test]
    fn a_rebuild_that_is_not_an_edit_is_not_kept_warm() {
        // Moved to a new place (settled, not live): the same mesh built
        // again at the new placement, which no edit asked for.
        let (item, _) = box_and_moved();
        let none = std::collections::HashSet::new();
        let mut resident = Resident::default();
        drawn(&mut resident, &item);
        resident.release(|_, _| true, &none, u64::MAX);
        let (g, ..) = resident.item(
            &item,
            DMat4::from_translation(DVec3::X),
            None,
            None,
            &SmoothingSettings::default(),
        );
        assert!(!g.released);
        assert_eq!(resident.builds(), 2);
        resident.release(|_, _| true, &none, u64::MAX);
        assert_eq!(resident.releases(), 2);
    }

    #[test]
    fn placement_drags_reuse_geometry_through_a_delta() {
        let mut scene = operandi_core::Scene::default();
        scene.new_mesh().unwrap();
        scene.items[0].mesh = Mesh::box_mesh(DVec3::ZERO, DVec3::ONE, 2).unwrap().into();
        let item = scene.items[0].clone();
        let s = SmoothingSettings::default();
        let m0 = DMat4::from_translation(DVec3::new(1., 0., 0.));
        let mut resident = Resident::default();
        let (built, generation, _, d) = resident.item_placed(&item, m0, None, None, &s, true);
        assert_eq!(d, glam::Mat4::IDENTITY);
        let m1 = DMat4::from_scale_rotation_translation(
            DVec3::new(1.5, 0.5, 2.),
            glam::DQuat::from_rotation_y(0.7),
            DVec3::new(-2., 3., 0.5),
        );
        let builds = resident.builds();
        let (reused, same, patch, d) = resident.item_placed(&item, m1, None, None, &s, true);
        assert_eq!((resident.builds(), same), (builds, generation));
        assert!(patch.is_none() && Arc::ptr_eq(&built, &reused));
        let fresh = Resident::default().item(&item, m1, None, None, &s).0;
        assert_eq!(fresh.fill.len(), reused.fill.len());
        for (a, b) in reused.fill.iter().zip(&fresh.fill) {
            let p = d.transform_point3(glam::Vec3::from(a.position));
            assert!(
                (p - glam::Vec3::from(b.position)).length() < 1e-4,
                "{p} {b:?}"
            );
            // Normals through the inverse transpose, as the shader does.
            let normal = glam::Mat3::from_mat4(d).inverse().transpose();
            let n = (normal * glam::Vec3::from(a.normal)).normalize_or_zero();
            assert!(
                (n - glam::Vec3::from(b.normal)).length() < 1e-4,
                "{n} {b:?}"
            );
        }
        for (a, b) in reused.edges.iter().zip(&fresh.edges) {
            let p = d.transform_point3(glam::Vec3::from(a.a));
            assert!((p - glam::Vec3::from(b.a)).length() < 1e-4);
        }
        // The drag ends: the settled placement is built exactly.
        let (_, _, _, d) = resident.item_placed(&item, m1, None, None, &s, false);
        assert_eq!((resident.builds(), d), (builds + 1, glam::Mat4::IDENTITY));
        // Mirroring flips the winding: rebuild.
        let mirrored = m1 * DMat4::from_scale(DVec3::new(-1., 1., 1.));
        resident.item_placed(&item, mirrored, None, None, &s, true);
        assert_eq!(resident.builds(), builds + 2);
        // Points moved at a new placement: rebuild rather than patch.
        let mut moved = item.clone();
        let mut mesh = (*moved.mesh).clone();
        mesh.vertices[0].x -= 0.25;
        moved.mesh = mesh.into();
        let (_, _, patch, d) = resident.item_placed(&moved, m0, None, None, &s, true);
        assert!(patch.is_none());
        assert_eq!((resident.builds(), d), (builds + 3, glam::Mat4::IDENTITY));
        // Dots follow the same rule.
        let (_, dots, d) = resident.dots(
            &item,
            m0,
            true,
            true,
            true,
            &[],
            &BTreeSet::new(),
            [3., 4.],
            true,
            &|| None,
            None,
        );
        assert_eq!(d, glam::Mat4::IDENTITY);
        let (_, again, d) = resident.dots(
            &item,
            m1,
            true,
            true,
            true,
            &[],
            &BTreeSet::new(),
            [3., 4.],
            true,
            &|| None,
            None,
        );
        assert_eq!(again, dots);
        assert_ne!(d, glam::Mat4::IDENTITY);
    }

    /// Unselected vertex dots take the Vertex colour, not the wire's.
    #[test]
    fn unselected_dots_use_the_vertex_colour() {
        let mut scene = operandi_core::Scene::default();
        scene.new_mesh().unwrap();
        scene.items[0].mesh = operandi_core::Mesh::box_mesh(DVec3::ZERO, DVec3::ONE, 1)
            .unwrap()
            .into();
        let item = scene.items[0].clone();
        let orange = Color32::from_rgb(184, 135, 110);
        crate::theme::set_override(crate::theme::ColorId::Vertex, Some(orange));
        let (dots, _, _) = Resident::default().dots(
            &item,
            DMat4::IDENTITY,
            true,
            true,
            true,
            &[],
            &BTreeSet::new(),
            [3., 4.],
            true,
            &|| None,
            None,
        );
        crate::theme::set_override(crate::theme::ColorId::Vertex, None);
        assert!(!dots.is_empty());
        assert!(dots.iter().all(|d| d.color == orange));
    }

    #[test]
    fn selection_changes_patch_only_the_changed_polygons() {
        let mut scene = operandi_core::Scene::default();
        scene.new_mesh().unwrap();
        scene.items[0].mesh = Mesh::box_mesh(DVec3::ZERO, DVec3::ONE, 1).unwrap().into();
        let item = scene.items[0].clone();
        let mut resident = Resident::default();
        let pick = |faces: &[u32], mirror: &[u32]| {
            Some((
                false,
                faces.iter().copied().collect::<BTreeSet<_>>(),
                mirror.iter().copied().collect::<BTreeSet<_>>(),
            ))
        };
        resident.item(
            &item,
            DMat4::IDENTITY,
            None,
            None,
            &SmoothingSettings::default(),
        );
        // Painting adds polygons one at a time, then a mirror and a removal:
        // each is a patch of just the changed polygons, matching a full build.
        for (selection, changed) in [
            (pick(&[2], &[]), vec![2]),
            (pick(&[2, 4], &[]), vec![4]),
            (pick(&[2, 4], &[4]), vec![4]),
            (pick(&[4], &[4]), vec![2]),
            (None, vec![4]),
        ] {
            let builds = resident.builds();
            let (g, _, patch) = resident.item(
                &item,
                DMat4::IDENTITY,
                selection.clone(),
                None,
                &SmoothingSettings::default(),
            );
            let patch = patch.expect("a patch, not a rebuild");
            assert_eq!(resident.builds(), builds);
            let geometry = &g;
            assert_eq!(
                patch.fill,
                changed
                    .iter()
                    .map(|&f| geometry.fill_ranges[f].clone())
                    .collect::<Vec<_>>()
            );
            let fresh = Resident::default()
                .item(
                    &item,
                    DMat4::IDENTITY,
                    selection,
                    None,
                    &SmoothingSettings::default(),
                )
                .0;
            assert_eq!(g.fill, fresh.fill);
            assert_eq!(g.edges, fresh.edges);
            assert_eq!(g.highlight, fresh.highlight);
        }
        // Selecting the whole item rebuilds.
        let builds = resident.builds();
        resident.item(
            &item,
            DMat4::IDENTITY,
            Some((true, BTreeSet::new(), BTreeSet::new())),
            None,
            &SmoothingSettings::default(),
        );
        assert_eq!(resident.builds(), builds + 1);
    }

    /// A one-point polygon (Make Polygon from one point, MP06) draws
    /// nothing of its own and doesn't trip the build, the selected build
    /// or its rollover.
    #[test]
    fn a_one_point_polygon_builds_and_rolls_over() {
        let mut mesh = Mesh::box_mesh(DVec3::ZERO, DVec3::ONE, 1).unwrap();
        let point = mesh.vertices.len() as u32;
        mesh.vertices.push(DVec3::new(2., 0., 0.));
        let (made, face) = operandi_core::make_polygon_from_points(&mesh, &[point]).unwrap();
        let mut scene = operandi_core::Scene::default();
        scene.new_mesh().unwrap();
        scene.items[0].mesh = made.into();
        let item = scene.items[0].clone();
        let mut resident = Resident::default();
        for selection in [
            None,
            Some((false, BTreeSet::from([point]), BTreeSet::from([face]))),
            Some((true, BTreeSet::from([point]), BTreeSet::from([face]))),
        ] {
            let (g, _, _) = resident.item(
                &item,
                DMat4::IDENTITY,
                selection,
                None,
                &SmoothingSettings::default(),
            );
            let mut out = (*g).clone();
            rollover(&item, DMat4::IDENTITY, face as usize, None, true, &mut out);
        }
    }

    #[test]
    fn stored_materials_color_the_fill_and_can_shade_flat() {
        let mut mesh = Mesh::box_mesh(DVec3::ZERO, DVec3::ONE, 2).unwrap();
        mesh.faces[0].material = "Red".into();
        let mut scene = operandi_core::Scene::default();
        scene.new_mesh().unwrap();
        scene.items[0].mesh = mesh.into();
        let item = scene.items[0].clone();
        let wide = SmoothingSettings {
            angle: 100.,
            ..Default::default()
        };
        let build = |resident: &mut Resident, scene: &operandi_core::Scene| {
            resident.set_materials(MaterialLooks::of(scene));
            resident.item(&item, DMat4::IDENTITY, None, None, &wide).0
        };
        let mut resident = Resident::default();
        // No stored materials: every polygon keeps the theme's plain fill.
        let g = build(&mut resident, &scene);
        assert!(g.fill.iter().all(|v| v.color == palette::solid()));
        let red = operandi_core::Material {
            color: [1., 0., 0.],
            smoothing: false,
            ..Default::default()
        };
        scene.materials.insert("Red".into(), red);
        let g = build(&mut resident, &scene);
        let face0 = &g.fill[g.fill_ranges[0].clone()];
        // Diffuse Color × Diffuse Amount (80 %), as renders take it.
        assert!(face0.iter().all(|v| v.color == linear([0.8, 0., 0.])));
        // Smoothing off: zero normals, which the shader draws flat.
        assert!(face0.iter().all(|v| v.normal == [0.; 3]));
        let face1 = &g.fill[g.fill_ranges[1].clone()];
        assert!(face1.iter().all(|v| v.color == palette::solid()));
        assert!(face1.iter().all(|v| v.normal != [0.; 3]));
        // A stored Default colors untagged polygons.
        scene.materials.insert(
            "Default".into(),
            operandi_core::Material {
                color: [0., 0., 1.],
                ..Default::default()
            },
        );
        // A tag with no stored material keeps the plain fill, as renders
        // give it default values rather than the stored Default.
        let mut item = item.clone();
        let mut mesh = (*item.mesh).clone();
        mesh.faces[2].material = "Unstored".into();
        item.mesh = mesh.into();
        resident.set_materials(MaterialLooks::of(&scene));
        let g = resident.item(&item, DMat4::IDENTITY, None, None, &wide).0;
        let face1 = &g.fill[g.fill_ranges[1].clone()];
        assert!(face1.iter().all(|v| v.color == linear([0., 0., 0.8])));
        let face2 = &g.fill[g.fill_ranges[2].clone()];
        assert!(face2.iter().all(|v| v.color == palette::solid()));
    }

    /// Selected polygons fill with the selection colour and carry the
    /// highlight mark (map alpha 0) so the shader puts it on top of the
    /// display style; the others carry none.
    #[test]
    fn selected_polygons_are_marked_for_the_shader() {
        let scene = tagged_scene();
        let mut resident = Resident::default();
        resident.set_materials(MaterialLooks::of(&scene));
        let selection = Some((false, BTreeSet::from([1u32]), BTreeSet::new()));
        let g = resident
            .item(
                &scene.items[0],
                DMat4::IDENTITY,
                selection,
                None,
                &SmoothingSettings::default(),
            )
            .0;
        let face = |f: usize| &g.fill[g.fill_ranges[f].clone()];
        assert!(
            face(1)
                .iter()
                .all(|v| v.color == palette::selection_fill() && v.map.a() == 0)
        );
        assert!(face(2).iter().all(|v| v.map.a() == 255));
        // The rollover overlay is a highlight too.
        let mut out = ItemGeometry::default();
        rollover(&scene.items[0], DMat4::IDENTITY, 0, None, true, &mut out);
        assert!(!out.fill.is_empty() && out.fill.iter().all(|v| v.map.a() == 0));
    }

    /// An unchanged polygon selection hands the viewport the same set each
    /// frame (so the geometry key compares by pointer); a changed one gets
    /// a new set, and a selection nobody draws any more is forgotten.
    #[test]
    fn an_unchanged_polygon_selection_shares_its_set() {
        let mut resident = Resident::default();
        resident.begin_frame(1);
        let first = resident.picked_set(7, &[3, 1, 2]);
        assert_eq!(*first, BTreeSet::from([1, 2, 3]));
        resident.begin_frame(2);
        let again = resident.picked_set(7, &[3, 1, 2]);
        assert!(Arc::ptr_eq(&first, &again));
        resident.begin_frame(3);
        let grown = resident.picked_set(7, &[3, 1, 2, 5]);
        assert!(!Arc::ptr_eq(&first, &grown));
        assert_eq!(grown.len(), 4);
        // Two frames without a request: gone.
        resident.begin_frame(4);
        resident.begin_frame(5);
        assert!(resident.picked_sets.is_empty());
    }

    /// Selection Fill Opacity mixes the selection fill with the polygon's
    /// own colour; Wires Only (0) leaves it unfilled and unmarked, so the
    /// material shows, while the wire highlight stays.
    #[test]
    fn selection_fill_opacity_mixes_and_wires_only_leaves_the_material() {
        let scene = tagged_scene();
        let build = |selection: Option<(bool, BTreeSet<u32>, BTreeSet<u32>)>| {
            let mut resident = Resident::default();
            resident.set_materials(MaterialLooks::of(&scene));
            resident
                .item(
                    &scene.items[0],
                    DMat4::IDENTITY,
                    selection,
                    None,
                    &SmoothingSettings::default(),
                )
                .0
        };
        let picked = || Some((false, BTreeSet::from([0u32]), BTreeSet::new()));
        let colour = |g: &ItemGeometry| g.fill[g.fill_ranges[0].clone()][0];
        let red = colour(&build(None)).color;
        assert_ne!(red, palette::selection_fill());

        crate::theme::set_selection_fill(50);
        let half = build(picked());
        let v = colour(&half);
        assert_eq!(v.color, red.lerp_to_gamma(palette::selection_fill(), 0.5));
        assert_eq!(v.map.a(), 0, "still a highlight");

        crate::theme::set_selection_fill(0);
        let wires = build(picked());
        let v = colour(&wires);
        assert_eq!(v.color, red, "the material's own colour");
        assert_eq!(v.map.a(), 255, "not marked as a highlight");
        assert!(
            !wires.highlight.is_empty(),
            "the selected polygon's wire still draws in the selection colour"
        );
        crate::theme::set_selection_fill(100);
        assert_eq!(colour(&build(picked())).color, palette::selection_fill());
    }

    /// A linear colour as the gamma-encoded vertex colour.
    fn linear([r, g, b]: [f32; 3]) -> Color32 {
        Color32::from(eframe::egui::Rgba::from_rgb(r, g, b))
    }

    /// One mesh item (a 2×2-per-side box) whose polygon 0 is tagged `Red`.
    fn tagged_scene() -> operandi_core::Scene {
        let mut mesh = Mesh::box_mesh(DVec3::ZERO, DVec3::ONE, 2).unwrap();
        mesh.faces[0].material = "Red".into();
        let mut scene = operandi_core::Scene::default();
        scene.new_mesh().unwrap();
        scene.items[0].mesh = mesh.into();
        scene
    }
    fn fill_of(scene: &operandi_core::Scene, looks: MaterialLooks) -> Arc<ItemGeometry> {
        let mut resident = Resident::default();
        resident.set_materials(looks);
        resident
            .item(
                &scene.items[0],
                DMat4::IDENTITY,
                None,
                None,
                &SmoothingSettings::default(),
            )
            .0
    }
    fn face_color(g: &ItemGeometry, f: usize) -> Color32 {
        let vs = &g.fill[g.fill_ranges[f].clone()];
        assert!(vs.iter().all(|v| v.color == vs[0].color));
        vs[0].color
    }
    fn set_node(
        tree: &mut operandi_core::shader_tree::ShaderTree,
        id: operandi_core::shader_tree::NodeId,
        f: impl FnOnce(&mut operandi_core::shader_tree::Node),
    ) {
        let mut node = tree.get(id).unwrap().clone();
        f(&mut node);
        tree.replace(node).unwrap();
    }
    fn base_material(tree: &operandi_core::shader_tree::ShaderTree) -> u64 {
        tree.material_for_tag("Default").unwrap()
    }

    #[test]
    fn procedural_layers_colour_the_viewport_per_pixel() {
        use operandi_core::procedural::{Pattern, ProceduralKind};
        use operandi_core::shader_tree::{NewLayer, NodeKind, ShaderTreeEdit, TextureSource};
        let mut e = operandi_core::Editor {
            scene: tagged_scene(),
            ..Default::default()
        };
        e.dispatch(operandi_core::Command::ShaderTree(ShaderTreeEdit::Add {
            layer: NewLayer::Procedural(ProceduralKind::Checker),
            selected: None,
        }))
        .unwrap();
        // (The first edit maps the scene's material tags in, so ids move.)
        let mut node = e
            .scene
            .shader_tree
            .nodes
            .iter()
            .find(|n| matches!(&n.kind, NodeKind::Texture(_)))
            .unwrap()
            .clone();
        let NodeKind::Texture(t) = &mut node.kind else {
            panic!()
        };
        if let TextureSource::Procedural(p) = &mut t.source
            && let Pattern::Checker { transition, .. } = &mut p.pattern
        {
            *transition = 0.;
        }
        let locator = t.locator.unwrap();
        e.dispatch(operandi_core::Command::ShaderTree(
            ShaderTreeEdit::Replace {
                node,
                continuing: false,
            },
        ))
        .unwrap();
        let item = e.scene.item(locator).unwrap();
        let mut settings = item.texture_locator().unwrap().clone();
        settings.axis = 2;
        // Size ⅔ m: the cube's corners (±0.5) fall mid-square, alternating.
        let mut transform = item.transform.clone();
        transform.scale = DVec3::splat(2. / 3.);
        e.dispatch(operandi_core::Command::ShaderTree(
            ShaderTreeEdit::SetLocator {
                locator,
                settings: Box::new(settings),
                transform,
                continuing: false,
            },
        ))
        .unwrap();
        let mesh_item = e.scene.items.iter().position(|i| i.is_mesh()).unwrap();
        let mut resident = Resident::default();
        resident.set_materials(MaterialLooks::of(&e.scene));
        let g = resident
            .item(
                &e.scene.items[mesh_item],
                DMat4::IDENTITY,
                None,
                None,
                &SmoothingSettings::default(),
            )
            .0;
        // The checker is drawn per pixel by a material program (it used to
        // be sampled at the mesh corners only, so a cube barely showed it),
        // and the generated shader validates.
        assert!(
            !g.fill.is_empty() && g.fill.iter().all(|v| v.program != 0),
            "the checker isn't drawn per pixel"
        );
        let m = resident.gpu_materials().unwrap();
        assert!(m.source.contains("op_pat"), "the pattern runs on the card");
        let source = crate::gpu::world_shader_for_tests(&m.source);
        crate::material_gpu::valid(&source).unwrap();
    }

    #[test]
    fn edited_shader_tree_colours_the_viewport_without_stored_materials() {
        use operandi_core::shader_tree::NodeKind;
        let mut scene = tagged_scene();
        let red = operandi_core::Material {
            color: [1., 0., 0.],
            diffuse: 0.5,
            ..Default::default()
        };
        // A Red group made in the Shading panel: nothing in the material
        // table, only the tree.
        scene.shader_tree.ensure_material("Red", &red).unwrap();
        let id = scene.shader_tree.material_for_tag("Red").unwrap();
        set_node(&mut scene.shader_tree, id, |n| {
            if let NodeKind::Material(m) = &mut n.kind {
                m.copy_from(&red);
            }
        });
        assert!(scene.materials.is_empty());
        let g = fill_of(&scene, MaterialLooks::of(&scene));
        assert_eq!(face_color(&g, 0), linear([0.5, 0., 0.]));
        assert_eq!(face_color(&g, 1), palette::solid());
        // A Base Material edit colours every other polygon.
        let base = base_material(&scene.shader_tree);
        set_node(&mut scene.shader_tree, base, |n| {
            if let NodeKind::Material(m) = &mut n.kind {
                m.diffuse_color = [0., 1., 0.];
                m.diffuse_amount = 1.;
            }
        });
        let g = fill_of(&scene, MaterialLooks::of(&scene));
        assert_eq!(face_color(&g, 0), linear([0.5, 0., 0.]));
        assert_eq!(face_color(&g, 1), linear([0., 1., 0.]));
    }

    /// #264: a group masked by a Selection Set (G-01) colours the polygons
    /// in that set in the viewport, as it does in renders, and assigning
    /// the set after the item was drawn updates their colour.
    #[test]
    fn selection_set_groups_colour_the_viewport() {
        use operandi_core::shader_tree::{NewLayer, NodeKind, TagMask, TagType};
        let mut mesh = Mesh::box_mesh(DVec3::ZERO, DVec3::ONE, 2).unwrap();
        mesh.attributes
            .polygon_sets
            .insert("truc".into(), [1, 2].into());
        let mut scene = operandi_core::Scene::default();
        scene.new_mesh().unwrap();
        scene.items[0].mesh = mesh.into();
        let tree = &mut scene.shader_tree;
        let group = tree.add(NewLayer::Group, None).unwrap();
        set_node(tree, group, |n| {
            if let NodeKind::Group(g) = &mut n.kind {
                g.tag_type = TagType::SelectionSet;
                g.tag = TagMask::Name("truc".into());
            }
        });
        let material = tree.add(NewLayer::Material, Some(group)).unwrap();
        assert_eq!(tree.get(material).unwrap().parent, Some(group));
        set_node(tree, material, |n| {
            if let NodeKind::Material(m) = &mut n.kind {
                m.diffuse_color = [1., 0., 0.];
                m.diffuse_amount = 0.5;
            }
        });
        let red = linear([0.5, 0., 0.]);
        let looks = MaterialLooks::of(&scene);
        let g = fill_of(&scene, looks.clone());
        assert_eq!(face_color(&g, 1), red);
        assert_eq!(face_color(&g, 2), red);
        assert_eq!(face_color(&g, 0), palette::solid());

        // Polygon 0 joins the set: its colour follows without a new tree.
        let mut resident = Resident::default();
        resident.set_materials(looks);
        let draw = |resident: &mut Resident, item: &Item| {
            resident
                .item(
                    item,
                    DMat4::IDENTITY,
                    None,
                    None,
                    &SmoothingSettings::default(),
                )
                .0
        };
        let before = draw(&mut resident, &scene.items[0]);
        assert_eq!(face_color(&before, 0), palette::solid());
        let old = scene.items[0].mesh.shared().clone();
        let mut item = scene.items[0].clone();
        let mut mesh: Mesh = (*old).clone();
        mesh.attributes
            .polygon_sets
            .get_mut("truc")
            .unwrap()
            .insert(0);
        assert_eq!(look_dirty_faces(&old, &mesh), Some(vec![0]));
        item.mesh = mesh.into();
        let after = draw(&mut resident, &item);
        assert_eq!(face_color(&after, 0), red);
        assert_eq!(face_color(&after, 3), palette::solid());
    }

    /// A material edit builds again only the items that show the edited
    /// material; the others keep their geometry, and the instance numbers
    /// in it still name their rows.
    #[test]
    fn a_material_edit_keeps_the_items_it_does_not_touch() {
        use operandi_core::shader_tree::NodeKind;
        let mut scene = operandi_core::Scene::default();
        for tag in ["Red", "Blue"] {
            let mut mesh = Mesh::box_mesh(DVec3::ZERO, DVec3::ONE, 1).unwrap();
            for face in mesh.faces.iter_mut() {
                face.material = tag.into();
            }
            scene.new_mesh().unwrap();
            let last = scene.items.len() - 1;
            scene.items[last].mesh = mesh.into();
        }
        let recolour = |scene: &mut operandi_core::Scene, tag: &str, colour: [f64; 3]| {
            let grey = operandi_core::Material::default();
            let id = scene.shader_tree.ensure_material(tag, &grey).unwrap();
            set_node(&mut scene.shader_tree, id, |n| {
                if let NodeKind::Material(m) = &mut n.kind {
                    m.diffuse_color = colour;
                    m.diffuse_amount = 1.;
                    // (Values of its own, so it has an instance: VM-1.)
                    m.metallic = 1.;
                    m.roughness = if tag == "Red" { 0.2 } else { 0.4 };
                }
            });
        };
        recolour(&mut scene, "Red", [1., 0., 0.]);
        recolour(&mut scene, "Blue", [0., 0., 1.]);
        let mut resident = Resident::default();
        let draw = |resident: &mut Resident, scene: &operandi_core::Scene, i: usize| {
            resident.set_materials(MaterialLooks::of(scene));
            let settings = SmoothingSettings::default();
            resident
                .item(&scene.items[i], DMat4::IDENTITY, None, None, &settings)
                .0
        };
        let red = draw(&mut resident, &scene, 0);
        let blue = draw(&mut resident, &scene, 1);
        let instance = |g: &ItemGeometry| g.fill[0].program;
        assert_ne!(instance(&red), instance(&blue));
        assert_ne!(instance(&red), 0);
        let rows_before = resident.gpu_materials().unwrap();
        let built = resident.builds();

        // Red turns green: the Red item is built again, the Blue one kept.
        recolour(&mut scene, "Red", [0., 1., 0.]);
        let blue_after = draw(&mut resident, &scene, 1);
        assert!(
            Arc::ptr_eq(&blue, &blue_after),
            "the Blue item was built again"
        );
        assert_eq!(resident.looks_carried(), 1);
        let red_after = draw(&mut resident, &scene, 0);
        assert_eq!(resident.builds(), built + 1);
        assert_eq!(face_color(&red_after, 0), linear([0., 1., 0.]));
        // The kept item's instance still names its own row, and the
        // rebuilt one has a row of its own.
        let rows = resident.gpu_materials().unwrap();
        let row = |m: &GpuMaterials, g: &ItemGeometry| m.instances[instance(g) as usize];
        assert_eq!(row(&rows, &blue_after), row(&rows_before, &blue));
        assert_ne!(instance(&red_after), instance(&blue_after));
        let values = |m: &GpuMaterials, g: &ItemGeometry| {
            let first = row(m, g)[2] as usize;
            m.params[first..first + operandi_core::blender_principled::SURFACE_ROWS].to_vec()
        };
        assert_eq!(values(&rows, &blue_after), values(&rows_before, &blue));
        assert_ne!(values(&rows, &red_after), values(&rows, &blue_after));

        // Nothing changed: nothing is built, nothing compared again.
        let carried = resident.looks_carried();
        draw(&mut resident, &scene, 0);
        draw(&mut resident, &scene, 1);
        assert_eq!(resident.builds(), built + 1);
        assert_eq!(resident.looks_carried(), carried);
    }

    /// Viewport materials (VM-1): a material's principled values reach the
    /// fill shader as an instance with its own rows, with no program when
    /// its colour reads no image; plain polygons keep instance 0, and a
    /// scene without materials has no instance table at all.
    #[test]
    fn principled_values_reach_the_advanced_style() {
        use operandi_core::shader_tree::NodeKind;
        let mut scene = tagged_scene();
        let mut resident = Resident::default();
        resident.set_materials(MaterialLooks::of(&scene));
        let g = resident
            .item(
                &scene.items[0],
                DMat4::IDENTITY,
                None,
                None,
                &SmoothingSettings::default(),
            )
            .0;
        assert!(g.fill.iter().all(|v| v.program == 0));
        assert!(resident.gpu_materials().is_none());
        let red = operandi_core::Material {
            color: [1., 0., 0.],
            diffuse: 0.5,
            ..Default::default()
        };
        scene.shader_tree.ensure_material("Red", &red).unwrap();
        let id = scene.shader_tree.material_for_tag("Red").unwrap();
        set_node(&mut scene.shader_tree, id, |n| {
            if let NodeKind::Material(m) = &mut n.kind {
                m.copy_from(&red);
                m.metallic = 1.;
                m.roughness = 0.2;
            }
        });
        let mut resident = Resident::default();
        resident.set_materials(MaterialLooks::of(&scene));
        let g = resident
            .item(
                &scene.items[0],
                DMat4::IDENTITY,
                None,
                None,
                &SmoothingSettings::default(),
            )
            .0;
        let face0 = &g.fill[g.fill_ranges[0].clone()];
        assert!(face0.iter().all(|v| v.program != 0));
        // The colour is still Diffuse Color × Amount for the other styles.
        assert_eq!(face_color(&g, 0), linear([0.5, 0., 0.]));
        assert!(
            g.fill[g.fill_ranges[1].clone()]
                .iter()
                .all(|v| v.program == 0)
        );
        let m = resident.gpu_materials().expect("an instance");
        assert!(!m.source.contains("fn op_m1("));
        let entry = m.instances[face0[0].program as usize];
        assert_eq!((entry[0], entry[3]), (0, 1));
        let rows =
            &m.params[entry[2] as usize..][..operandi_core::blender_principled::SURFACE_ROWS];
        assert_eq!(rows[0][3], 1., "metallic");
        assert!((rows[1][0] - 0.2).abs() < 1e-6, "roughness");
        // Advanced takes the Amount back out: the render's base colour is
        // Diffuse Color alone.
        assert!((rows[2][2] - 2.).abs() < 1e-6, "base scale");
    }

    /// VM-Q10: a material with cut-outs (a Stencil layer) is marked for
    /// the lighter-shadow pass, its shadow row letting the cut share
    /// through, without drawing in the glass pass.
    #[test]
    fn cut_outs_get_a_lighter_shadow_row() {
        use operandi_core::shader_tree::{NewLayer, NodeKind, TextureEffect, TextureSource};
        let mut scene = tagged_scene();
        scene
            .shader_tree
            .ensure_material("Red", &Default::default())
            .unwrap();
        let layer = scene.shader_tree.add(NewLayer::Constant, None).unwrap();
        set_node(&mut scene.shader_tree, layer, |n| {
            if let NodeKind::Texture(t) = &mut n.kind {
                t.effect = TextureEffect::Stencil;
                t.source = TextureSource::Constant {
                    color: [1.; 3],
                    value: 0.7,
                };
            }
        });
        let mut resident = Resident::default();
        let looks = MaterialLooks::of(&scene);
        let instance = looks
            .program(scene.items[0].id, "Red", None, 0)
            .expect("an instance");
        resident.set_materials(looks);
        let g = resident
            .item(
                &scene.items[0],
                DMat4::IDENTITY,
                None,
                None,
                &SmoothingSettings::default(),
            )
            .0;
        assert!(instance.cut && !instance.clear);
        assert!(g.cut && !g.clear);
        let m = resident.gpu_materials().expect("tables");
        let row = m.shadow[instance.id as usize];
        assert!((row[3] - 0.7).abs() < 1e-5, "{row:?}");
        assert_eq!(m.clear[instance.id as usize], OPAQUE);
    }

    /// Viewport transparency (VT-01): a see-through material (Transparent
    /// Amount 98 %, Diffuse 0) makes an instance marked `clear`, with its
    /// tint and amount in the see-through table and the item flagged for
    /// the glass pass; Transparent Amount 0 adds no see-through row.
    #[test]
    fn see_through_materials_get_a_clear_row() {
        use operandi_core::shader_tree::NodeKind;
        let glass = |amount: f64, tint: [f64; 3]| {
            let mut scene = tagged_scene();
            let red = operandi_core::Material::default();
            scene.shader_tree.ensure_material("Red", &red).unwrap();
            let id = scene.shader_tree.material_for_tag("Red").unwrap();
            set_node(&mut scene.shader_tree, id, |n| {
                if let NodeKind::Material(m) = &mut n.kind {
                    m.diffuse_amount = 0.;
                    m.transparent_amount = amount;
                    m.transparent_color = tint;
                }
            });
            let mut resident = Resident::default();
            let looks = MaterialLooks::of(&scene);
            let instance = looks.program(scene.items[0].id, "Red", None, 0);
            resident.set_materials(looks);
            let g = resident
                .item(
                    &scene.items[0],
                    DMat4::IDENTITY,
                    None,
                    None,
                    &SmoothingSettings::default(),
                )
                .0;
            let program = g.fill[g.fill_ranges[0].clone()][0].program;
            (instance, g, program, resident.gpu_materials())
        };
        let (instance, g, program, m) = glass(0.98, [1., 1., 1.]);
        assert!(instance.expect("an instance").clear);
        assert!(g.clear, "the item draws in the glass pass");
        let m = m.expect("a see-through table");
        let row = m.clear[program as usize];
        assert!(row[..3].iter().all(|c| (c - 1.).abs() < 1e-6), "{row:?}");
        assert!((row[3] - 0.98).abs() < 1e-6, "{row:?}");
        assert_eq!(m.clear[0], OPAQUE, "row 0 stays opaque");
        // An amber tint reaches the table gamma-encoded, like vertex colours.
        let amber = [1., 0.5, 0.1];
        let (_, _, program, m) = glass(0.98, amber);
        let row = m.unwrap().clear[program as usize];
        let want = linear(amber.map(|c| c as f32)).to_array();
        for i in 0..3 {
            assert!((row[i] - f32::from(want[i]) / 255.).abs() < 1e-6, "{row:?}");
        }
        // Opaque: no see-through row, the item stays out of the glass pass.
        let (instance, g, _, m) = glass(0., [1., 1., 1.]);
        assert!(instance.is_none_or(|i| !i.clear));
        assert!(!g.clear);
        assert!(m.is_none_or(|m| m.clear.iter().all(|r| *r == OPAQUE)));
    }

    #[test]
    fn item_masks_and_image_maps_reach_the_viewport() {
        use operandi_core::shader_tree::{
            GroupMask, ItemMask, NewLayer, NodeKind, TagMask, TextureEffect, TextureSource,
        };
        let mut scene = tagged_scene();
        let item = scene.items[0].id;
        scene.items[0].parent = Some(item + 100);
        let tree = &mut scene.shader_tree;
        let base = base_material(tree);
        let group = tree.add(NewLayer::Group, Some(base)).unwrap();
        let constant = tree.add(NewLayer::Constant, Some(group)).unwrap();
        set_node(tree, constant, |n| {
            if let NodeKind::Texture(t) = &mut n.kind {
                t.effect = TextureEffect::DiffuseColor;
                t.source = TextureSource::Constant {
                    color: [0., 0., 1.],
                    value: 1.,
                };
            }
        });
        let mask = |scene: &mut operandi_core::Scene, m: ItemMask| {
            set_node(&mut scene.shader_tree, group, |n| {
                n.kind = NodeKind::Group(GroupMask {
                    item: m,
                    tag: TagMask::All,
                    ..Default::default()
                });
            });
        };
        let amount = operandi_core::Material::default().diffuse as f32;
        // Masked to another item: this one keeps the plain fill.
        mask(&mut scene, ItemMask::Item(item + 1));
        let g = fill_of(&scene, MaterialLooks::of(&scene));
        assert_eq!(face_color(&g, 1), palette::solid());
        // Masked to the item group above it: blue.
        mask(&mut scene, ItemMask::ItemGroup(item + 100));
        let g = fill_of(&scene, MaterialLooks::of(&scene));
        assert_eq!(face_color(&g, 1), linear([0., 0., amount]));

        // An image map stands in as the picture's average colour.
        set_node(&mut scene.shader_tree, constant, |n| {
            if let NodeKind::Texture(t) = &mut n.kind {
                t.source = TextureSource::ImageMap {
                    image: Some(5),
                    settings: Default::default(),
                };
            }
        });
        scene.images.push(operandi_core::backdrop::SceneImage {
            id: 5,
            name: "green".into(),
            path: "green.png".into(),
            width: 1,
            height: 1,
            colorspace: Default::default(),
        });
        let green_image = Arc::new(ImageData::new(1, 1, vec![0, 255, 0, 255]));
        let green = |_: &operandi_core::backdrop::SceneImage| Some(green_image.clone());
        let g = fill_of(&scene, MaterialLooks::with_images(&scene, green));
        assert_eq!(face_color(&g, 1), linear([0., amount, 0.]));
        // GL Display off on the shader: no textures in the viewport.
        let shader = scene
            .shader_tree
            .children(None)
            .find(|n| matches!(n.kind, NodeKind::Shader(_)))
            .unwrap()
            .id;
        set_node(&mut scene.shader_tree, shader, |n| {
            if let NodeKind::Shader(s) = &mut n.kind {
                s.gl_display = false;
            }
        });
        let g = fill_of(&scene, MaterialLooks::with_images(&scene, green));
        assert_eq!(face_color(&g, 1), palette::solid());
    }

    /// A scene whose Base Material reads `path` as its Diffuse Color
    /// image, with UVs on polygon 1.
    fn image_scene(path: &str) -> operandi_core::Scene {
        use operandi_core::shader_tree::{NewLayer, NodeKind, TextureEffect, TextureSource};
        let mut scene = tagged_scene();
        let mut mesh = (*scene.items[0].mesh).clone();
        let n = mesh.faces[1].vertices.len();
        mesh.faces[1].uv = Some(
            (0..n)
                .map(|k| glam::DVec2::new(k as f64 * 0.25, 1. - k as f64 * 0.125))
                .collect(),
        );
        scene.items[0].mesh = mesh.into();
        let base = base_material(&scene.shader_tree);
        let layer = scene
            .shader_tree
            .add(NewLayer::Constant, Some(base))
            .unwrap();
        set_node(&mut scene.shader_tree, layer, |n| {
            if let NodeKind::Texture(t) = &mut n.kind {
                t.effect = TextureEffect::DiffuseColor;
                t.source = TextureSource::ImageMap {
                    image: Some(5),
                    settings: Default::default(),
                };
            }
        });
        scene.images.push(operandi_core::backdrop::SceneImage {
            id: 5,
            name: "picture".into(),
            path: path.into(),
            width: 2,
            height: 2,
            colorspace: Default::default(),
        });
        scene
    }

    /// Viewport materials stages 2–4: images on Roughness, Bump and Stencil
    /// become one list per pixel for the Advanced style (no colour program:
    /// the colour reads no image), its UVs on the vertices, and the fill
    /// shader with it validates.
    #[test]
    fn textured_principled_inputs_draw_per_pixel() {
        use operandi_core::shader_tree::{NodeKind, TextureEffect};
        let dir = std::env::temp_dir().join(format!("operandi-vm-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("rough.png");
        let pixels: [u8; 12] = [255, 0, 0, 0, 255, 0, 255, 255, 255, 255, 0, 255];
        image::save_buffer(&path, &pixels, 2, 2, image::ExtendedColorType::Rgb8).unwrap();
        let mut scene = image_scene(path.to_str().unwrap());
        let layer = scene
            .shader_tree
            .nodes
            .iter()
            .find(|n| matches!(n.kind, NodeKind::Texture(_)))
            .unwrap()
            .id;
        set_node(&mut scene.shader_tree, layer, |n| {
            if let NodeKind::Texture(t) = &mut n.kind {
                t.effect = TextureEffect::Roughness;
            }
        });
        for effect in [TextureEffect::Bump, TextureEffect::Stencil] {
            let copy = scene
                .shader_tree
                .nodes
                .iter()
                .find(|n| n.id == layer)
                .unwrap()
                .clone();
            let base = base_material(&scene.shader_tree);
            let id = scene
                .shader_tree
                .add(operandi_core::shader_tree::NewLayer::Constant, Some(base))
                .unwrap();
            set_node(&mut scene.shader_tree, id, |n| {
                n.kind = copy.kind.clone();
                if let NodeKind::Texture(t) = &mut n.kind {
                    t.effect = effect;
                }
            });
        }
        let mut resident = Resident::default();
        resident.sync_materials(&scene, false);
        let g = resident
            .item(
                &scene.items[0],
                DMat4::IDENTITY,
                None,
                None,
                &SmoothingSettings::default(),
            )
            .0;
        let face1 = &g.fill[g.fill_ranges[1].clone()];
        assert!(face1.iter().all(|v| v.program != 0));
        assert!(
            face1.iter().any(|v| v.uv == [0.25, 0.875]),
            "the list's UVs"
        );
        let m = resident.gpu_materials().expect("an instance");
        assert!(!m.source.contains("fn op_m1("), "the colour reads no image");
        assert!(m.source.contains("fn op_l1("));
        let entry = m.instances[face1[0].program as usize];
        assert_eq!(entry[0], 0);
        assert_eq!(entry[3] & 1, 1);
        assert_eq!(entry[3] >> 1, 1, "list code");
        let shader = crate::gpu::world_shader_for_tests(&m.source);
        crate::material_gpu::valid(&shader).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Every Voronoi feature and dimension count builds a valid shader
    /// (graph layers' Voronoi texture, drawn per pixel).
    #[test]
    fn voronoi_programs_are_valid_wgsl() {
        use operandi_core::cycles_voronoi::{
            VoronoiFeature as F, VoronoiMetric as M, VoronoiOut as O,
        };
        use operandi_core::shader_eval::Expr;
        use operandi_core::shader_func::Func;
        let mut bodies = Vec::new();
        for (dims, feature, metric, out) in [
            (1, F::SmoothF1, M::Euclidean, O::W),
            (2, F::F2, M::Manhattan, O::Color),
            (3, F::F1, M::Minkowski, O::Position),
            (3, F::DistanceToEdge, M::Euclidean, O::Distance),
            (4, F::NSphereRadius, M::Chebychev, O::Radius),
        ] {
            let mut args = vec![Expr::Locator(Box::new([
                1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0.,
            ]))];
            args.extend([0., 5., 2., 0.5, 2., 1., 0.5, 1.].map(Expr::scalar));
            let f = Func::Voronoi {
                dims,
                feature,
                metric,
                normalize: true,
                out,
            };
            let p =
                operandi_core::shader_wgsl::translate(&Expr::func(f, args), &mut |_| None).unwrap();
            assert!(p.per_pixel() && p.body.contains("op_g_voronoi"));
            bodies.push(p.body);
        }
        let shader =
            crate::gpu::world_shader_for_tests(&operandi_core::shader_wgsl::module(&bodies));
        crate::material_gpu::valid(&shader).unwrap();
    }

    /// MaterialX stage 5: a graph layer (noise on Base Color, a data
    /// picture on Roughness) draws per pixel from its nodes, not as one
    /// flat colour, and its shader is valid WGSL.
    #[test]
    fn graph_layers_draw_from_their_nodes() {
        let dir = std::env::temp_dir().join(format!("operandi-mxv-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let pixels: [u8; 12] = [255, 0, 0, 0, 255, 0, 255, 255, 255, 255, 0, 255];
        image::save_buffer(
            dir.join("rough.png"),
            &pixels,
            2,
            2,
            image::ExtendedColorType::Rgb8,
        )
        .unwrap();
        let text = r#"<materialx version="1.39">
  <noise3d name="grain" type="color3" />
  <image name="rough" type="float"><input name="file" type="filename" value="rough.png" /></image>
  <open_pbr_surface name="s" type="surfaceshader">
    <input name="base_color" type="color3" nodename="grain" />
    <input name="specular_roughness" type="float" nodename="rough" />
  </open_pbr_surface>
  <surfacematerial name="Grain" type="material"><input name="surfaceshader" type="surfaceshader" nodename="s"/></surfacematerial>
</materialx>"#;
        let doc = operandi_core::materialx::doc::parse(text).unwrap();
        let (preset, _) =
            operandi_core::materialx::import::preset(&doc, None, &dir, &|_| Some((2, 2))).unwrap();
        let mut e = operandi_core::Editor {
            scene: tagged_scene(),
            ..Default::default()
        };
        e.dispatch(operandi_core::Command::InsertMaterialPreset {
            preset: Box::new(preset),
            beside: None,
        })
        .unwrap();
        let scene = e.scene;
        assert_eq!(scene.shader_tree.node_graphs.graphs.len(), 1);
        let mut resident = Resident::default();
        resident.sync_materials(&scene, false);
        // The picture is loaded once, and kept by the next refold.
        assert_eq!(resident.image_reads(), 1);
        let g = resident
            .item(
                &scene.items[0],
                DMat4::IDENTITY,
                None,
                None,
                &SmoothingSettings::default(),
            )
            .0;
        let face = &g.fill[g.fill_ranges[2].clone()];
        assert!(face.iter().all(|v| v.program != 0), "drawn by a program");
        let m = resident.gpu_materials().expect("a program");
        assert!(m.source.contains("op_g_noise"), "the noise runs per pixel");
        assert_eq!(m.images.len(), 1, "the graph's picture");
        let shader = crate::gpu::world_shader_for_tests(&m.source);
        crate::material_gpu::valid(&shader).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn image_maps_draw_per_pixel_through_material_programs() {
        let dir = std::env::temp_dir().join(format!("operandi-vit-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("quads.png");
        let pixels: [u8; 12] = [255, 0, 0, 0, 255, 0, 255, 255, 255, 255, 0, 255];
        image::save_buffer(&path, &pixels, 2, 2, image::ExtendedColorType::Rgb8).unwrap();
        let mut scene = image_scene(path.to_str().unwrap());
        let item = scene.items[0].clone();
        let smoothing = SmoothingSettings::default();
        let mut resident = Resident::default();
        resident.sync_materials(&scene, false);
        let g = resident
            .item(&item, DMat4::IDENTITY, None, None, &smoothing)
            .0;
        let face1 = &g.fill[g.fill_ranges[1].clone()];
        assert!(face1.iter().all(|v| v.program != 0));
        // The polygon's own UVs reach the vertices.
        assert!(face1.iter().any(|v| v.uv == [0.25, 0.875]));
        let m = resident.gpu_materials().expect("a program");
        assert_eq!(m.images.len(), 1);
        assert_eq!((m.images[0].width, m.images[0].height), (2, 2));
        assert!(m.source.contains("fn op_m1("));
        // Nothing changed: the same snapshot, so no upload or compile.
        resident.sync_materials(&scene, false);
        let g2 = resident
            .item(&item, DMat4::IDENTITY, None, None, &smoothing)
            .0;
        assert!(Arc::ptr_eq(&g, &g2));
        assert_eq!(resident.gpu_materials().unwrap().generation, m.generation);
        // An item placement drag reuses the geometry and the materials.
        let moved = DMat4::from_translation(DVec3::new(0.5, 0., 0.));
        let (_, _, _, delta) = resident.item_placed(&item, moved, None, None, &smoothing, true);
        assert_ne!(delta, glam::Mat4::IDENTITY);
        assert_eq!(resident.gpu_materials().unwrap().generation, m.generation);
        assert_eq!(resident.image_reads(), 1);
        // A selected polygon shows the selection fill, not the image.
        let picked = Some((false, BTreeSet::from([1u32]), BTreeSet::new()));
        let g = resident
            .item(&item, DMat4::IDENTITY, picked, None, &smoothing)
            .0;
        assert!(
            g.fill[g.fill_ranges[1].clone()]
                .iter()
                .all(|v| v.program == 0)
        );
        // Reload Image reads the file again and uploads a new texture.
        resident.reload_image(path.to_str().unwrap());
        resident.sync_materials(&scene, false);
        resident.item(&item, DMat4::IDENTITY, None, None, &smoothing);
        let reloaded = resident.gpu_materials().unwrap();
        assert_ne!(reloaded.images[0].key, m.images[0].key);
        assert_eq!(resident.image_reads(), 2);
        // A missing file: mid grey, still per pixel.
        scene.images[0].path = dir.join("missing.png").to_str().unwrap().into();
        resident.sync_materials(&scene, false);
        resident.item(&item, DMat4::IDENTITY, None, None, &smoothing);
        let missing = resident.gpu_materials().unwrap();
        assert!(missing.images[0].average.is_none());
        // GL Display off: image layers cover nothing, so no program draws
        // the colour (the Advanced style's principled values may remain).
        let shader = scene
            .shader_tree
            .children(None)
            .find(|n| matches!(n.kind, operandi_core::shader_tree::NodeKind::Shader(_)))
            .unwrap()
            .id;
        set_node(&mut scene.shader_tree, shader, |n| {
            if let operandi_core::shader_tree::NodeKind::Shader(s) = &mut n.kind {
                s.gl_display = false;
            }
        });
        resident.sync_materials(&scene, false);
        let g = resident
            .item(&item, DMat4::IDENTITY, None, None, &smoothing)
            .0;
        assert!(!g.fill.is_empty());
        if let Some(m) = resident.gpu_materials() {
            assert!(m.instances.iter().all(|i| i[0] == 0));
            assert!(!m.source.contains("fn op_m1("));
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn sync_materials_folds_again_only_on_change() {
        let mut scene = tagged_scene();
        scene.materials.insert(
            "Red".into(),
            operandi_core::Material {
                color: [1., 0., 0.],
                ..Default::default()
            },
        );
        let mut resident = Resident::default();
        resident.sync_materials(&scene, false);
        let first = resident.materials.0.clone();
        resident.sync_materials(&scene, false);
        assert!(Arc::ptr_eq(&first, &resident.materials.0));
        scene.materials.get_mut("Red").unwrap().color = [0., 1., 0.];
        resident.sync_materials(&scene, false);
        assert!(!Arc::ptr_eq(&first, &resident.materials.0));
        // Moving the item under a group refolds too (item-group masks).
        let second = resident.materials.0.clone();
        scene.items[0].parent = Some(42);
        resident.sync_materials(&scene, false);
        assert!(!Arc::ptr_eq(&second, &resident.materials.0));
    }

    /// A full build big enough to be drawn on every core gives exactly
    /// what one thread draws, with that thread's colours, selection, locked
    /// polygons and mixed smooth and flat polygons (heavy-mesh-speed).
    #[test]
    fn big_builds_on_every_core_match_one_thread() {
        let side = 140u32; // 19,600 polygons, over PARALLEL_BUILD
        let row = side + 1;
        let mut mesh = Mesh {
            vertices: (0..row * row)
                .map(|i| {
                    let (x, z) = (f64::from(i % row), f64::from(i / row));
                    DVec3::new(x, (x * 0.3).sin() + (z * 0.2).cos(), z) * 0.1
                })
                .collect(),
            ..Default::default()
        };
        *mesh.faces = (0..side * side)
            .map(|k| {
                let (x, y) = (k % side, k / side);
                operandi_core::Face {
                    vertices: vec![
                        y * row + x,
                        (y + 1) * row + x,
                        (y + 1) * row + x + 1,
                        y * row + x + 1,
                    ],
                    uv: None,
                    material: String::new(),
                    smooth: k % 3 != 0,
                    part: None,
                    material_label: None,
                }
            })
            .collect();
        let mut scene = operandi_core::Scene::default();
        scene.new_mesh().unwrap();
        scene.items[0].mesh = mesh.into();
        scene.items[0].elements.locked.faces = (0..side * side).step_by(7).collect();
        let item = scene.items[0].clone();
        crate::theme::set_override(
            crate::theme::ColorId::Wireframe,
            Some(Color32::from_rgb(4, 5, 6)),
        );
        let selection = Some((
            false,
            (0..side * side).step_by(5).collect(),
            BTreeSet::new(),
        ));
        let s = SmoothingSettings::default();
        let m = DMat4::from_rotation_y(0.3) * DMat4::from_translation(DVec3::new(1., 2., 3.));
        let many = Resident::default()
            .item(&item, m, selection.clone(), None, &s)
            .0;
        ONE_THREAD.with(|c| c.set(true));
        let one = Resident::default().item(&item, m, selection, None, &s).0;
        ONE_THREAD.with(|c| c.set(false));
        crate::theme::set_override(crate::theme::ColorId::Wireframe, None);
        assert!(
            many.edges
                .iter()
                .any(|e| e.color == Color32::from_rgb(4, 5, 6))
        );
        assert!(many.fill == one.fill, "fill matches one thread");
        assert!(many.edges == one.edges, "wire matches one thread");
        assert!(many.fill_ranges == one.fill_ranges && many.edge_ranges == one.edge_ranges);
        assert!(
            many.highlight == one.highlight,
            "highlight matches one thread"
        );

        // A quarter of the polygons as subdivision surfaces: their pieces'
        // normals are worked out on every core too.
        let mut sub = item.clone();
        let mut mesh = sub.mesh.open().clone();
        mesh.attributes.representations = (0..side * side)
            .map(|f| {
                if f < side * side / 4 {
                    operandi_core::PolygonRepresentation::Subdivs
                } else {
                    operandi_core::PolygonRepresentation::Face
                }
            })
            .collect();
        sub.mesh = mesh.into();
        let surface = crate::subdivision_view::SubdivisionCache::default()
            .get(&sub)
            .expect("a subdivision surface");
        assert!(surface.mesh.faces.len() >= PARALLEL_BUILD);
        let many = Resident::default()
            .item(&sub, m, None, Some(&surface), &s)
            .0;
        ONE_THREAD.with(|c| c.set(true));
        let one = Resident::default()
            .item(&sub, m, None, Some(&surface), &s)
            .0;
        ONE_THREAD.with(|c| c.set(false));
        assert!(many.fill == one.fill, "subdivided fill matches one thread");
        assert!(
            many.edges == one.edges,
            "subdivided wire matches one thread"
        );
    }

    /// A patch big enough to be spread over every core (a deformer moving
    /// the whole mesh) gives exactly what a full build on the drawing
    /// thread gives, with that thread's colours, view scheme, selection and
    /// locked polygons (heavy-mesh-speed).
    #[test]
    fn big_patches_on_every_core_match_a_build() {
        let side = 110u32; // 12,100 polygons, over PARALLEL_PATCH
        let row = side + 1;
        let mut mesh = Mesh {
            vertices: (0..row * row)
                .map(|i| DVec3::new(f64::from(i % row), 0., f64::from(i / row)) * 0.1)
                .collect(),
            ..Default::default()
        };
        *mesh.faces = (0..side * side)
            .map(|k| {
                let (x, y) = (k % side, k / side);
                operandi_core::Face {
                    vertices: vec![
                        y * row + x,
                        (y + 1) * row + x,
                        (y + 1) * row + x + 1,
                        y * row + x + 1,
                    ],
                    uv: None,
                    material: String::new(),
                    smooth: k % 3 != 0,
                    part: None,
                    material_label: None,
                }
            })
            .collect();
        let mut scene = operandi_core::Scene::default();
        scene.new_mesh().unwrap();
        scene.items[0].mesh = mesh.clone().into();
        scene.items[0].elements.locked.faces = (0..side * side).step_by(7).collect();
        let item = scene.items[0].clone();
        let _scheme = palette::use_scheme(palette::ViewScheme::Orthographic);
        crate::theme::set_override(
            crate::theme::ColorId::OrthoWireframe,
            Some(Color32::from_rgb(1, 2, 3)),
        );
        let selection = Some((
            false,
            (0..side * side).step_by(5).collect(),
            BTreeSet::new(),
        ));
        let s = SmoothingSettings::default();
        let mut resident = Resident::default();
        resident.item(&item, DMat4::IDENTITY, selection.clone(), None, &s);
        let mut moved = item.clone();
        let mut m = mesh.clone();
        for (i, v) in m.vertices.iter_mut().enumerate() {
            v.y = (i as f64 * 0.37).sin() * 0.05;
        }
        moved.mesh = m.into();
        let (g, _, patch) = resident.item(&moved, DMat4::IDENTITY, selection.clone(), None, &s);
        assert!(patch.is_some(), "patched, not rebuilt");
        let fresh = Resident::default()
            .item(&moved, DMat4::IDENTITY, selection, None, &s)
            .0;
        crate::theme::set_override(crate::theme::ColorId::OrthoWireframe, None);
        assert!(
            g.edges
                .iter()
                .any(|e| e.color == Color32::from_rgb(1, 2, 3))
        );
        assert!(g.fill == fresh.fill, "fill matches a build");
        // (An edit keeps how crowded the strokes were; wire_crowd.rs.)
        let plain = |edges: &[EdgeVertex]| -> Vec<EdgeVertex> {
            let uncrowded = |e: &EdgeVertex| EdgeVertex {
                crowded: false,
                ..*e
            };
            edges.iter().map(uncrowded).collect()
        };
        assert!(
            plain(&g.edges) == plain(&fresh.edges),
            "wire matches a build"
        );
        assert!(g.highlight == fresh.highlight, "highlight matches a build");
    }

    #[test]
    fn smoothing_angle_decides_corner_normals_and_patches_match_builds() {
        let mesh = Mesh::box_mesh(DVec3::ZERO, DVec3::ONE, 2).unwrap();
        let mut scene = operandi_core::Scene::default();
        scene.new_mesh().unwrap();
        scene.items[0].mesh = mesh.clone().into();
        let item = scene.items[0].clone();
        let at_corner = |g: &ItemGeometry| -> BTreeSet<[u32; 3]> {
            g.fill
                .iter()
                .filter(|v| v.position == [0.5, 0.5, 0.5])
                .map(|v| v.normal.map(f32::to_bits))
                .collect()
        };
        // SS-A01: at the default 40° a cube's 90° sides stay crisp.
        let g = Resident::default()
            .item(
                &item,
                DMat4::IDENTITY,
                None,
                None,
                &SmoothingSettings::default(),
            )
            .0;
        assert_eq!(at_corner(&g).len(), 3);
        // SS-A02: at 100° every corner at a point shares the diagonal.
        let wide = SmoothingSettings {
            angle: 100.,
            ..Default::default()
        };
        let mut resident = Resident::default();
        let (g, _, _) = resident.item(&item, DMat4::IDENTITY, None, None, &wide);
        let normals = at_corner(&g);
        assert_eq!(normals.len(), 1);
        let n = glam::Vec3::from(normals.first().unwrap().map(f32::from_bits));
        assert!(
            (n - glam::Vec3::splat(1.).normalize()).length() < 1e-5,
            "{n}"
        );
        // Changing the settings rebuilds rather than reusing stale normals.
        let (_, _, patch) = resident.item(
            &item,
            DMat4::IDENTITY,
            None,
            None,
            &SmoothingSettings::default(),
        );
        assert!(patch.is_none());
        resident.item(&item, DMat4::IDENTITY, None, None, &wide);
        // A drag's patch gives what a full build gives, neighbours included.
        let mut moved = item.clone();
        let mut m = mesh.clone();
        m.vertices[0] += DVec3::new(0.1, -0.2, 0.05);
        moved.mesh = m.into();
        let (g, _, patch) = resident.item(&moved, DMat4::IDENTITY, None, None, &wide);
        assert!(patch.is_some());
        let fresh = Resident::default()
            .item(&moved, DMat4::IDENTITY, None, None, &wide)
            .0;
        assert_eq!(g.fill, fresh.fill);
    }

    #[test]
    fn weight_colors() {
        assert_eq!(weight_color(0.), rgb(0.25, 0.7, 0.25));
        assert_eq!(weight_color(1.), rgb(0.9, 0.15, 0.1));
        assert_eq!(weight_color(-2.), rgb(0.15, 0.3, 0.95));
    }

    #[test]
    fn vertex_map_prefers_color_maps_and_falls_back_to_neutral() {
        let mut mesh = Mesh::box_mesh(DVec3::ZERO, DVec3::ONE, 1).unwrap();
        fn corners<T: Clone>(m: &Mesh) -> Vec<Vec<Option<T>>> {
            m.faces
                .iter()
                .map(|f| vec![None; f.vertices.len()])
                .collect()
        }
        assert_eq!(
            VertexMap::of(&mesh, None).color(&mesh, 0, 0),
            palette::vertex_map_none()
        );
        let mut weights: Vec<Vec<Option<f64>>> = corners(&mesh);
        weights[0][0] = Some(1.);
        mesh.attributes.corner_weights.insert("w".into(), weights);
        assert_eq!(
            VertexMap::of(&mesh, None).color(&mesh, 0, 0),
            weight_color(1.)
        );
        // Unassigned weights read as zero.
        assert_eq!(
            VertexMap::of(&mesh, None).color(&mesh, 0, 1),
            weight_color(0.)
        );
        let mut colors: Vec<Vec<Option<glam::DVec4>>> = corners(&mesh);
        colors[0][0] = Some(glam::DVec4::new(0., 0., 1., 1.));
        mesh.attributes.corner_colors.insert("c".into(), colors);
        assert_eq!(
            VertexMap::of(&mesh, None).color(&mesh, 0, 0),
            Color32::from_rgb(0, 0, 255)
        );
    }

    #[test]
    fn uv_seams_are_uv_island_borders() {
        // Two quads sharing an edge, mapped continuously: only the outline.
        let mut mesh = Mesh {
            vertices: vec![
                DVec3::new(0., 0., 0.),
                DVec3::new(1., 0., 0.),
                DVec3::new(2., 0., 0.),
                DVec3::new(0., 1., 0.),
                DVec3::new(1., 1., 0.),
                DVec3::new(2., 1., 0.),
            ],
            faces: [vec![0, 1, 4, 3], vec![1, 2, 5, 4]]
                .into_iter()
                .map(|vertices| operandi_core::Face {
                    vertices,
                    uv: None,
                    material: String::new(),
                    smooth: false,
                    part: None,
                    material_label: None,
                })
                .collect(),
            ..Default::default()
        };
        assert!(uv_seams(&mesh).is_empty(), "no UVs, no seams");
        let uv = |v: &[u32], shift: f64| {
            v.iter()
                .map(|&i| {
                    let p = mesh.vertices[i as usize];
                    Some(glam::DVec2::new(p.x + shift, p.y))
                })
                .collect::<Vec<_>>()
        };
        let rows = vec![uv(&[0, 1, 4, 3], 0.), uv(&[1, 2, 5, 4], 0.)];
        mesh.uv_maps.insert("Texture".into(), rows);
        let seams = uv_seams(&mesh);
        assert_eq!(seams.len(), 6);
        assert!(!seams.contains(&(1, 4)));
        // The second quad cut off in UV space: the shared edge is a seam.
        let rows = vec![uv(&[0, 1, 4, 3], 0.), uv(&[1, 2, 5, 4], 3.)];
        mesh.uv_maps.insert("Texture".into(), rows);
        assert!(uv_seams(&mesh).contains(&(1, 4)));
    }
}
