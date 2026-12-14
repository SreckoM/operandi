//! Polygon Bevel's intrinsic contour construction. Widget frames never enter
//! this module. Every candidate is built from an immutable stage source.
use crate::polygon::{Boundary, Region};
use crate::topology::edge_key;
use crate::{Mesh, Result};
use glam::{DVec2, DVec3};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

const MAX_GENERATED_ATTRIBUTE_ENTRIES: usize = 80_000_000;
const MAX_NEW_POINTS: usize = 10_000_000;

fn check_generated_budget(
    new_points: usize,
    attribute_entries: usize,
    source_points: usize,
) -> Result<()> {
    if attribute_entries > MAX_GENERATED_ATTRIBUTE_ENTRIES {
        return Err(format!(
            "Bevel can generate at most {MAX_GENERATED_ATTRIBUTE_ENTRIES} attribute entries"
        ));
    }
    if new_points > MAX_NEW_POINTS {
        return Err(format!(
            "Bevel can generate at most {MAX_NEW_POINTS} new points"
        ));
    }
    if source_points.saturating_add(new_points) > crate::MAX_MESH_ELEMENTS {
        return Err(format!(
            "A beveled mesh can have at most {} points",
            crate::MAX_MESH_ELEMENTS
        ));
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum BevelEdges {
    #[default]
    Inner,
    Outer,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum BevelFalloff {
    Vertex,
    #[default]
    Averaged,
    Polygon,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum BevelUvs {
    #[default]
    Connected,
    U,
    V,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct BevelOptions {
    pub shift_range: f64,
    pub inset_range: f64,
    pub edges: BevelEdges,
    pub use_material: bool,
    pub material: String,
    pub segments: u32,
    pub square: bool,
    pub edge_rail: bool,
    pub offset_even: bool,
    pub thicken: bool,
    pub max_angle: f64,
    pub use_normal_map: bool,
    pub open_boundary: bool,
    pub auto_weld: bool,
    pub weld_range: f64,
    pub falloff: BevelFalloff,
    pub falloff_shift: bool,
    pub falloff_inset: bool,
    pub uvs: BevelUvs,
    pub reverse_direction: bool,
    pub reverse_inset: bool,
    pub keep_aspect: bool,
    // The three opt-in options below are left out of saved settings while
    // off, so settings saved before them read and write the same.
    /// Twist Bevel's Stop Before Fold (TwistBevel notes, 2026-11-25; off by
    /// default): each tube's inset stops short of the amount where a cap
    /// polygon would turn over or the cap's edges cross, instead of the
    /// tube being refused. Bevel's own panel doesn't offer it (an inset
    /// past the centre is kept as asked there, PB-C-01/04).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub stop_at_fold: bool,
    /// Twist Bevel's Even Interior (off by default): points inside a grouped cap, and
    /// boundary points along straight runs, move with the inset so the cap
    /// shrinks as a whole instead of only its outline moving.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub even_interior: bool,
    /// Twist Bevel's Keep Cap UVs (off by default): with Connected UVs the caps keep
    /// their UVs exactly, seams included; only the walls' corners move.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub keep_cap_uvs: bool,
}
impl Default for BevelOptions {
    fn default() -> Self {
        Self {
            shift_range: 0.,
            inset_range: 0.,
            edges: BevelEdges::Inner,
            use_material: false,
            material: String::new(),
            segments: 1,
            square: false,
            edge_rail: false,
            offset_even: true,
            thicken: false,
            max_angle: 89.9,
            use_normal_map: false,
            open_boundary: false,
            auto_weld: false,
            weld_range: 0.0001,
            falloff: BevelFalloff::Averaged,
            falloff_shift: true,
            falloff_inset: true,
            uvs: BevelUvs::Connected,
            reverse_direction: false,
            reverse_inset: false,
            keep_aspect: true,
            stop_at_fold: false,
            even_interior: false,
            keep_cap_uvs: false,
        }
    }
}
#[derive(Clone, Debug)]
pub struct BevelResult {
    pub mesh: Mesh,
    pub selected: Vec<u32>,
}

fn unit(v: DVec3) -> Result<DVec3> {
    if !v.is_finite() || v.length_squared() < 1e-24 {
        Err("Bevel has an indeterminate local direction; source retained".into())
    } else {
        Ok(v.normalize())
    }
}
// Two independent stateless streams. A source face (or the whole grouped
// operation) has a stable identity throughout a preview; redraws consume no RNG.
fn variation(identity: u64, stream: u64) -> f64 {
    let mut x = identity
        .wrapping_add(stream)
        .wrapping_add(0x9e3779b97f4a7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d049bb133111eb);
    x ^= x >> 31;
    (x >> 11) as f64 * (2. / ((1u64 << 53) as f64)) - 1.
}
/// BV-R12: merge smooth normal neighborhoods before summing their responses.
/// Hard neighborhoods contribute separately, so an orthogonal crease offsets
/// by the entered distance in both incident planes.
fn normal_response(normals: &[DVec3], angular: &[DVec3], angle: f64) -> Result<DVec3> {
    let mut groups: Vec<Vec<usize>> = Vec::new();
    let threshold = angle.max(0.).to_radians().cos();
    for index in 0..normals.len() {
        let mut merged = vec![index];
        while let Some(i) = groups.iter().position(|g| {
            g.iter().any(|&m| {
                merged
                    .iter()
                    .any(|&k| angular[m].dot(angular[k]) > threshold)
            })
        }) {
            merged.extend(groups.remove(i));
        }
        groups.push(merged);
    }
    let mut response = DVec3::ZERO;
    for g in groups {
        let sum: DVec3 = g.iter().map(|&i| normals[i]).sum();
        let n = unit(sum)?;
        let dots: Vec<_> = g
            .iter()
            .map(|&i| normals[i].dot(n))
            .filter(|&d| d > 0.)
            .collect();
        let divisor = dots.iter().sum::<f64>() / dots.len() as f64;
        if divisor.abs() < 1e-10 {
            return Err("Bevel normal neighborhood is singular".into());
        }
        response += n / divisor;
    }
    Ok(response)
}

/// At the exact zero-angle boundary, strict cosine classification is sensitive
/// to the admitted measurements' single-precision cage coordinates. Use that
/// finite precision only for the gate, keeping displacement, contour geometry
/// and authored coordinates in f64. Ordinary positive-angle geometry is unchanged.
/// Collapsed/unrepresentable quantized charts fall back to the original normal.
fn zero_angle_normal(source: &Mesh, face: usize, geometric: DVec3) -> DVec3 {
    let quantize = |v: DVec3| v.as_vec3().as_dvec3();
    let vertices = &source.faces[face].vertices;
    let origin = quantize(source.vertices[vertices[0] as usize]);
    let mut sum = DVec3::ZERO;
    for i in 0..vertices.len() {
        let a = quantize(source.vertices[vertices[i] as usize]) - origin;
        let b = quantize(source.vertices[vertices[(i + 1) % vertices.len()] as usize]) - origin;
        sum += a.cross(b);
    }
    if sum.is_finite() && sum.length_squared().is_finite() && sum.length_squared() > 1e-24 {
        sum.normalize()
    } else {
        geometric
    }
}

/// Spatial weights are evaluated at source points, never at a polygon centroid.
/// None bypasses falloff. This API does not admit dedicated polygon providers.
pub fn bevel_geometry(
    source: &Mesh,
    selected: &[u32],
    shift: f64,
    inset: f64,
    grouped: bool,
    p: &BevelOptions,
    weights: Option<&[f64]>,
) -> Result<BevelResult> {
    bevel_geometry_with_profile(source, selected, shift, inset, grouped, p, weights, None)
}

#[allow(clippy::too_many_arguments)]
pub fn bevel_geometry_with_profile(
    source: &Mesh,
    selected: &[u32],
    shift: f64,
    inset: f64,
    grouped: bool,
    p: &BevelOptions,
    weights: Option<&[f64]>,
    profile: Option<&crate::Profile>,
) -> Result<BevelResult> {
    bevel_draft(
        source, selected, shift, inset, grouped, p, weights, profile, false, None,
    )?
    .finish()
}

/// Bevel as applied from the panel: at zero Shift and Inset it still builds
/// the walls, flat on the original edges (PB-O-04), where a drag at zero
/// leaves the mesh as it was.
#[allow(clippy::too_many_arguments)]
pub fn bevel_geometry_applied(
    source: &Mesh,
    selected: &[u32],
    shift: f64,
    inset: f64,
    grouped: bool,
    p: &BevelOptions,
    weights: Option<&[f64]>,
    profile: Option<&crate::Profile>,
) -> Result<BevelResult> {
    bevel_draft(
        source, selected, shift, inset, grouped, p, weights, profile, true, None,
    )?
    .finish()
}

/// Twist Bevel's ring placement (twist_bevel.rs, spec 3.5 and section 8):
/// Bevel builds the rings, walls and attributes; the placer says where
/// each ring sits. With a placer, `bevel_draft` runs with Shift 0 and
/// Inset 1, so each point's inset move is its unit (mitred) offset.
pub(crate) trait RingPlacer {
    /// Ring positions t for rings 1..=Segments, rising to 1.
    fn rings(&self) -> &[f64];
    /// Region `region` is left as it is (Shift and Inset both 0).
    fn skip(&self, region: usize) -> bool;
    /// Region `region`'s signed inset at ring `level` (1-based).
    fn inset(&self, region: usize, level: u32) -> f64;
    /// Where a point at `point` with unit inset offset `unit_inset` sits on
    /// ring `level` of region `region`.
    fn place(&self, region: usize, level: u32, point: DVec3, unit_inset: DVec3) -> DVec3;
    /// Where the cap's source normal `normal` points after placement.
    fn cap_normal(&self, region: usize, normal: DVec3) -> DVec3;
}

/// Bevel's ring builder with each ring placed by `placer` (Twist Bevel).
pub(crate) fn bevel_placed(
    source: &Mesh,
    selected: &[u32],
    grouped: bool,
    p: &BevelOptions,
    placer: &dyn RingPlacer,
) -> Result<BevelResult> {
    bevel_draft(
        source,
        selected,
        0.,
        1.,
        grouped,
        p,
        None,
        None,
        false,
        Some(placer),
    )?
    .finish()
}

struct BevelDraft {
    mesh: Mesh,
    selected: Vec<u32>,
    validation_error: Option<String>,
}
impl BevelDraft {
    fn finish(self) -> Result<BevelResult> {
        if let Some(error) = self.validation_error {
            return Err(error);
        }
        let mut mesh = self.mesh;
        if mesh.attributes.has_typed_data() {
            // Set members a weld took away drop out of their sets (N29).
            let (points, faces) = (mesh.vertices.len() as u32, mesh.faces.len() as u32);
            let edges = mesh.edges();
            let a = &mut mesh.attributes;
            for set in a.vertex_sets.values_mut() {
                set.retain(|&v| v < points);
            }
            for set in a.polygon_sets.values_mut() {
                set.retain(|&f| f < faces);
            }
            for set in a.edge_sets.values_mut() {
                set.retain(|&(x, y)| edges.contains(&(x.min(y), x.max(y))));
            }
        }
        mesh.validate()?;
        Ok(BevelResult {
            mesh,
            selected: self.selected,
        })
    }
}

#[allow(clippy::too_many_arguments)]
fn bevel_draft(
    source: &Mesh,
    selected: &[u32],
    shift: f64,
    inset: f64,
    grouped: bool,
    p: &BevelOptions,
    weights: Option<&[f64]>,
    profile: Option<&crate::Profile>,
    build_zero: bool,
    placer: Option<&dyn RingPlacer>,
) -> Result<BevelDraft> {
    source.require_surface_elements()?;
    check_amounts(shift, inset, p)?;
    let samples = ring_samples(p, profile, placer)?;
    let divisions = samples.len() as u32;
    check_weights(source, weights)?;
    // GitHub #85: grouped, a whole closed surface is one region with no
    // border; its points only shift (the box grows in every direction).
    let regions = source.polygon_regions_allowing_closed(selected, grouped)?;
    check_regions(
        source,
        selected,
        &regions,
        divisions,
        p.auto_weld,
        placer.is_some(),
    )?;
    let zero = shift == 0. && inset == 0. && p.shift_range == 0. && p.inset_range == 0.;
    if zero && !build_zero {
        return Ok(BevelDraft {
            mesh: source.clone(),
            selected: selected.to_vec(),
            validation_error: None,
        });
    }
    let incidence = source.edge_counts();
    let point_faces = source.point_faces();
    let (is_selected, outside_points) = selection_flags(source, selected, p.thicken);
    let mut build = BevelBuild::start(source, selected);
    let ask = BevelAsk {
        source,
        selected,
        inset,
        grouped,
        p,
        weights,
        profile,
        placer,
        shift,
        samples: &samples,
        incidence: &incidence,
        point_faces: &point_faces,
        is_selected: &is_selected,
        outside_points: &outside_points,
    };
    let skin_vertices = if p.thicken {
        add_skin_points(
            ask,
            &incidence,
            &mut build.out,
            &mut build.origins,
            &mut build.levels,
        )
    } else {
        BTreeMap::new()
    };
    let total_boundary: usize = regions.iter().map(|r| r.boundary.len()).sum();
    for (region_index, region) in regions.iter().enumerate() {
        if let Some(placer) = placer {
            if placer.skip(region_index) {
                continue;
            }
            for &f in &region.faces {
                build.cap_regions.insert(f, region_index);
            }
        }
        bevel_region(
            ask,
            region,
            region_index,
            total_boundary,
            &skin_vertices,
            &mut build,
        )?;
    }
    let BevelBuild {
        mut out,
        mut descendants,
        levels,
        uv_offsets,
        origins,
        donors,
        bands,
        band_corners,
        weld_edge_donors,
        welded_uv_owners,
        owners,
        collapsed_caps,
        cap_regions,
        mut validation_error,
        ..
    } = build;
    let (uv_donors, uv_origins) = uv_ownership(source, &out, &donors, &origins, &welded_uv_owners);
    transfer(
        source,
        &mut out,
        &origins,
        &uv_origins,
        &donors,
        &uv_donors,
        &owners,
    )?;
    if p.uvs == BevelUvs::Connected {
        connected_uvs(ask, &mut out, &uv_donors, &uv_origins, &levels, &uv_offsets);
    } else {
        strip_uvs(ask, &mut out, &bands, &band_corners, divisions)?;
    }
    check_caps(
        ask,
        &mut out,
        &collapsed_caps,
        &cap_regions,
        &mut validation_error,
    );
    check_bands(ask, zero, &mut out, &mut validation_error);
    renumber_uv_records(source, &mut out, &uv_donors)?;
    carry_creases(source, &mut out, &origins, p.auto_weld, weld_edge_donors)?;
    if !collapsed_caps.is_empty() {
        out.remove_faces(&collapsed_caps)?;
        let removed_before = |f: u32| collapsed_caps.range(..f as usize).count() as u32;
        descendants = descendants
            .into_iter()
            .filter(|&f| !collapsed_caps.contains(&(f as usize)))
            .map(|f| f - removed_before(f))
            .collect();
    }
    record_edge_uses(&mut out);
    // PB-G-01/03: the reference puts multi-face caps into the selected slots
    // in reverse order. Operandi keeps each cap in its own polygon's slot:
    // live identity and attribute correspondence rely on it (deliberate
    // departure, see SPECIFICATION_QUESTIONS.md, Polygon Bevel).
    Ok(BevelDraft {
        mesh: out,
        selected: descendants,
        validation_error,
    })
}

/// A falloff's weights must be one per source point, each in 0..1.
fn check_weights(source: &Mesh, weights: Option<&[f64]>) -> Result<()> {
    if weights.is_some_and(|w| {
        w.len() != source.vertices.len() || w.iter().any(|v| !v.is_finite() || *v < 0. || *v > 1.)
    }) {
        return Err("Bevel spatial weights must be finite source-point weights in 0..1".into());
    }
    Ok(())
}

/// `BevelAsk::is_selected` and, when `outside` is asked for,
/// `BevelAsk::outside_points`.
fn selection_flags(source: &Mesh, selected: &[u32], outside: bool) -> (Vec<bool>, Vec<bool>) {
    let mut is_selected = vec![false; source.faces.len()];
    for &f in selected {
        if let Some(flag) = is_selected.get_mut(f as usize) {
            *flag = true;
        }
    }
    let mut outside_points = Vec::new();
    if outside {
        outside_points = vec![false; source.vertices.len()];
        for (f, face) in source.faces.iter().enumerate() {
            if !is_selected[f] {
                for &v in &face.vertices {
                    outside_points[v as usize] = true;
                }
            }
        }
    }
    (is_selected, outside_points)
}

/// What a Bevel was asked to do: `bevel_draft`'s arguments, handed on to
/// its steps.
#[derive(Clone, Copy)]
struct BevelAsk<'a> {
    source: &'a Mesh,
    selected: &'a [u32],
    inset: f64,
    grouped: bool,
    p: &'a BevelOptions,
    weights: Option<&'a [f64]>,
    profile: Option<&'a crate::Profile>,
    placer: Option<&'a dyn RingPlacer>,
    shift: f64,
    /// One (inset, shift) share per ring.
    samples: &'a [DVec2],
    incidence: &'a crate::topology_cache::EdgeCounts,
    /// Per source polygon: whether it is in `selected` (a flag lookup; a
    /// walk of `selected` per polygon is quadratic on a dense selection).
    /// The source's polygons at each point.
    point_faces: &'a crate::topology_cache::PointFaces,
    is_selected: &'a [bool],
    /// Per source point: whether an unselected polygon uses it. Only
    /// filled for Thicken, which alone reads it.
    outside_points: &'a [bool],
}

/// What a Bevel has built so far: the output mesh and the bookkeeping that
/// ties every new point, corner and polygon back to the source.
struct BevelBuild {
    out: Mesh,
    /// The selected polygons' descendants (the caps, and Thicken's skins).
    descendants: Vec<u32>,
    /// Per output point: how far along the inset it sits (Connected UVs).
    levels: Vec<f64>,
    /// Per map and source corner: the UV move a full inset gives it.
    uv_offsets: BTreeMap<(String, usize, usize), DVec2>,
    /// Per output point: the source point it came from.
    origins: Vec<u32>,
    /// Per output polygon corner: the source (polygon, corner) it copies.
    donors: Vec<Vec<(usize, usize)>>,
    bands: Vec<Band>,
    /// Per wall polygon: which of its four built corners survived.
    band_corners: BTreeMap<usize, Vec<usize>>,
    weld_edge_donors: BTreeMap<(u32, u32), BTreeSet<(u32, u32)>>,
    /// Auto Weld: the source corner a merged point takes its UV from.
    welded_uv_owners: BTreeMap<u32, (usize, usize)>,
    /// Per output polygon: the source polygon it belongs to.
    owners: Vec<usize>,
    /// Caps whose corners all welded together; removed at the end.
    collapsed_caps: BTreeSet<usize>,
    /// Square Corner points already made, by source point and position.
    square_cache: BTreeMap<(u32, [u64; 3]), u32>,
    /// Boundary edges of the regions built so far (strip UV ordinals).
    boundary_offset: usize,
    /// Which placed region each cap belongs to (the fold check).
    cap_regions: BTreeMap<usize, usize>,
    /// The first problem found that refuses the result.
    validation_error: Option<String>,
}

impl BevelBuild {
    /// The build before any region: the source mesh, every point, corner
    /// and polygon its own donor.
    fn start(source: &Mesh, selected: &[u32]) -> Self {
        Self {
            out: source.clone(),
            descendants: selected.to_vec(),
            // Each output vertex/corner has an explicit source donor, even for bands.
            levels: vec![0.; source.vertices.len()],
            uv_offsets: BTreeMap::new(),
            origins: (0..source.vertices.len() as u32).collect(),
            donors: source
                .faces
                .iter()
                .enumerate()
                .map(|(f, x)| (0..x.vertices.len()).map(|c| (f, c)).collect())
                .collect(),
            bands: Vec::new(),
            band_corners: BTreeMap::new(),
            weld_edge_donors: BTreeMap::new(),
            welded_uv_owners: BTreeMap::new(),
            owners: (0..source.faces.len()).collect(),
            collapsed_caps: BTreeSet::new(),
            square_cache: BTreeMap::new(),
            boundary_offset: 0,
            cap_regions: BTreeMap::new(),
            validation_error: None,
        }
    }
}

/// One wall polygon of a band: its index in the output, its place along
/// the boundary (ordinal of count), its ring level, and whether it closes
/// the contour.
type Band = (usize, usize, usize, u32, bool);

/// The most Segments a Bevel builds (the operation budget; the error text
/// names the same limit).
pub(crate) const MAX_SEGMENTS: u32 = 4096;
/// The longest material name Bevel accepts, in bytes (1 MiB).
const MAX_MATERIAL_NAME_BYTES: usize = 1_048_576;

/// The most cap corners (polygon corners times rings) an Auto Weld checks;
/// the error text names the same limit.
const MAX_WELD_CHECK_CORNERS: usize = 8_000_000;

/// Refuse a Bevel whose regions are too big to build or whose map data it
/// can't carry.
fn check_regions(
    source: &Mesh,
    selected: &[u32],
    regions: &[Region],
    divisions: u32,
    auto_weld: bool,
    placed: bool,
) -> Result<()> {
    if auto_weld
        && regions
            .iter()
            .flat_map(|r| r.faces.iter())
            .map(|&f| source.faces[f].vertices.len())
            .sum::<usize>()
            .saturating_mul(divisions as usize)
            > MAX_WELD_CHECK_CORNERS
    {
        return Err("Bevel weld exceeds 8 million cap-validation corner budget".into());
    }
    source.require_disjoint_exception_component(selected)?;
    // Preserve the existing attribute boundary until a class has explicit
    // correspondence below. Never turn sparse absence into a dense zero map.
    // Named selection sets ride along (N29, Jason 2026-11-17): Bevel keeps
    // every source point and polygon at its index (new ones are added), so
    // set members still name the same elements; the new side polygons and
    // points join no set. Typed maps and morphs still refuse for Bevel; for
    // Twist Bevel (a placer) they ride along (TwistBevel notes, 2026-11-25):
    // each new point copies its source point's values, each new corner its
    // donor corner's.
    if !placed
        && (!source.attributes.typed_maps.is_empty()
            || !source.attributes.relative_morphs.is_empty())
    {
        // Spec: BV-Q04
        return Err("Bevel can't keep some of this mesh's map data; nothing changed".into());
    }
    check_bevel_budget(source, regions, divisions)
}

/// Refuse amounts no Bevel can use.
pub(crate) fn check_amounts(shift: f64, inset: f64, p: &BevelOptions) -> Result<()> {
    if [
        shift,
        inset,
        p.shift_range,
        p.inset_range,
        p.max_angle,
        p.weld_range,
    ]
    .iter()
    .any(|x| !x.is_finite())
        || p.weld_range < 0.
        || p.segments == 0
        || p.segments > MAX_SEGMENTS
        || p.material.len() > MAX_MATERIAL_NAME_BYTES
    {
        return Err(
            "Bevel requires finite distances/angle, nonnegative Weld Range and 1..4096 Segments (operation budget)".into(),
        );
    }
    Ok(())
}

/// Where each ring sits between the source boundary and the cap, as
/// (inset share, shift share): the placer's rings, the profile's samples,
/// or even steps.
fn ring_samples(
    p: &BevelOptions,
    profile: Option<&crate::Profile>,
    placer: Option<&dyn RingPlacer>,
) -> Result<Vec<DVec2>> {
    let profile_samples = profile
        .map(|shape| crate::bevel_samples(shape, p))
        .transpose()?;
    let samples = if let Some(placer) = placer {
        placer.rings().iter().map(|&t| DVec2::splat(t)).collect()
    } else {
        profile_samples.unwrap_or_else(|| {
            (1..=p.segments)
                .map(|k| DVec2::splat(k as f64 / p.segments as f64))
                .collect()
        })
    };
    Ok(samples)
}

/// Refuse a Bevel that would generate more geometry than the budget allows.
fn check_bevel_budget(
    source: &Mesh,
    regions: &[crate::polygon::Region],
    divisions: u32,
) -> Result<()> {
    let estimate: usize = regions
        .iter()
        .map(|r| r.boundary.len().saturating_mul(divisions as usize + 3))
        .sum();
    let attribute_maps = source.uv_maps.len()
        + source.attributes.point_uvs.len()
        + source.attributes.corner_weights.len()
        + source.attributes.corner_colors.len()
        + source.attributes.corner_normals.len()
        + source.attributes.point_weights.len()
        + source.attributes.point_colors.len()
        + 1;
    check_generated_budget(
        estimate,
        estimate.saturating_mul(4).saturating_mul(attribute_maps),
        source.vertices.len(),
    )?;
    Ok(())
}

/// Thicken: every point whose polygons are all selected, and that is not on
/// an open border, gets a twin for the inner skin. Returns source point to twin.
fn add_skin_points(
    ask: BevelAsk,
    incidence: &crate::topology_cache::EdgeCounts,
    out: &mut Mesh,
    origins: &mut Vec<u32>,
    levels: &mut Vec<f64>,
) -> BTreeMap<u32, u32> {
    let BevelAsk {
        source,
        is_selected,
        p,
        ..
    } = ask;
    let mut skin_vertices = BTreeMap::new();
    if p.thicken {
        // Per point: its polygons, and whether it is on an open border.
        let mut point_faces = vec![Vec::new(); source.vertices.len()];
        for (f, face) in source.faces.iter().enumerate() {
            for &v in &face.vertices {
                point_faces[v as usize].push(f);
            }
        }
        let mut on_border = vec![false; source.vertices.len()];
        for (&(a, b), &count) in incidence.iter() {
            if count == 1 {
                on_border[a as usize] = true;
                on_border[b as usize] = true;
            }
        }
        for v in 0..source.vertices.len() as u32 {
            let fs = &point_faces[v as usize];
            if !fs.is_empty() && fs.iter().all(|&f| is_selected[f]) && !on_border[v as usize] {
                let id = out.vertices.len() as u32;
                out.vertices.push(source.vertices[v as usize]);
                origins.push(v);
                levels.push(0.);
                skin_vertices.insert(v, id);
            }
        }
    }
    skin_vertices
}

/// One region's share of a Bevel: its amounts and its outline.
struct RegionJob<'a> {
    region: &'a Region,
    region_index: usize,
    point_weights: BTreeMap<u32, f64>,
    mean_weight: f64,
    amount_shift: f64,
    /// Scaled down by Stop Before Fold once the moves are known.
    amount_inset: f64,
    sign: f64,
    incoming: BTreeMap<u32, &'a Boundary>,
    outgoing: BTreeMap<u32, &'a Boundary>,
    /// Each polygon's place in `region.faces`, for a region too big to
    /// walk per point ([`RegionJob::faces_at`]).
    places: Option<std::collections::HashMap<usize, usize>>,
}

/// From this many polygons on, a region looks its polygons at a point up
/// in the mesh's point table instead of walking its own list: the walk
/// is cheapest for the small regions of an ungrouped Bevel, and quadratic
/// for one big grouped region.
const WALKED_REGION_POLYGONS: usize = 16;

impl RegionJob<'_> {
    /// The region's polygons that use point `v`, in the region's order.
    fn faces_at(
        &self,
        source: &Mesh,
        point_faces: &crate::topology_cache::PointFaces,
        v: u32,
    ) -> Vec<usize> {
        match &self.places {
            None => walked_faces_at(&self.region.faces, source, v),
            Some(places) => looked_up_faces_at(places, point_faces, v),
        }
    }
}

/// [`RegionJob::faces_at`] by walking the region's own polygons.
fn walked_faces_at(region_faces: &[usize], source: &Mesh, v: u32) -> Vec<usize> {
    region_faces
        .iter()
        .copied()
        .filter(|&f| source.faces[f].vertices.contains(&v))
        .collect()
}

/// [`RegionJob::faces_at`] from the mesh's point table: the same polygons
/// in the same order as [`walked_faces_at`].
fn looked_up_faces_at(
    places: &std::collections::HashMap<usize, usize>,
    point_faces: &crate::topology_cache::PointFaces,
    v: u32,
) -> Vec<usize> {
    let mut found: Vec<(usize, usize)> = point_faces
        .of(v)
        .iter()
        .filter_map(|&f| places.get(&(f as usize)).map(|&place| (place, f as usize)))
        .collect();
    found.sort_unstable();
    // A polygon using the point twice is listed twice there.
    found.dedup();
    found.into_iter().map(|(_, f)| f).collect()
}

/// Work out a region's amounts and outline.
fn region_job<'a>(ask: BevelAsk, region: &'a Region, region_index: usize) -> RegionJob<'a> {
    let BevelAsk {
        shift,
        inset,
        grouped,
        p,
        weights,
        profile,
        ..
    } = ask;
    let point_weights: BTreeMap<_, _> = region
        .vertices
        .iter()
        .map(|&v| (v, weights.map_or(1., |w| w[v as usize])))
        .collect();
    // AFS-07: a corner of weight 0 is bevelled too, its new points on top
    // of the old (Shift and Inset scaled to 0), so a falloff never changes
    // the result's topology.
    let mean_weight = point_weights.values().sum::<f64>() / point_weights.len() as f64;
    let identity = if grouped {
        0
    } else {
        region.faces[0] as u64 + 1
    };
    let amount_shift = shift + p.shift_range * variation(identity, 0x74a92315);
    let amount_inset = profile
        .filter(|_| p.keep_aspect)
        .map_or(inset, |shape| shift * crate::bevel_aspect(shape))
        + p.inset_range * variation(identity, 0xa2e9587f);
    let sign = if p.edges == BevelEdges::Outer {
        -1.
    } else {
        1.
    };
    let incoming: BTreeMap<_, _> = region.boundary.iter().map(|e| (e.b, e)).collect();
    let outgoing: BTreeMap<_, _> = region.boundary.iter().map(|e| (e.a, e)).collect();
    let places = (region.faces.len() >= WALKED_REGION_POLYGONS).then(|| {
        region
            .faces
            .iter()
            .enumerate()
            .map(|(i, &f)| (f, i))
            .collect()
    });
    RegionJob {
        region,
        region_index,
        point_weights,
        mean_weight,
        amount_shift,
        amount_inset,
        sign,
        incoming,
        outgoing,
        places,
    }
}

/// The normal map's direction for point `v`, when Use Normal Map has one.
fn supplied_normal(source: &Mesh, region: &Region, v: u32) -> Result<Option<DVec3>> {
    if source.attributes.corner_normals.len() > 1 && source.attributes.normal_map_order.is_empty() {
        return Err(
            // Spec: BV-Q04
            "Bevel can't handle this normal map; nothing changed".into(),
        );
    }
    let owner = source
        .attributes
        .normal_map_order
        .first()
        .and_then(|n| source.attributes.corner_normals.get(n))
        .or_else(|| source.attributes.corner_normals.values().next());
    let Some(map) = owner else {
        return Ok(None);
    };
    let supplied: Vec<_> = region
        .faces
        .iter()
        .flat_map(|&f| {
            source.faces[f]
                .vertices
                .iter()
                .enumerate()
                .filter(move |&(_, x)| *x == v)
                .filter_map(move |(c, _)| map[f][c].get().filter(|n| n.length_squared() > 1e-24))
        })
        .collect();
    let Some(&n) = supplied.first() else {
        return Ok(None);
    };
    if supplied.iter().any(|m| m.distance_squared(n) > 1e-16) {
        // Spec: BV-Q04
        return Err("Bevel: conflicting normal directions at a corner".into());
    }
    Ok(Some(n))
}

/// How far one point of a region shifts and insets at full amount. Records
/// Square corners and the side each boundary point's inset comes from.
fn point_move(
    ask: BevelAsk,
    job: &RegionJob,
    v: u32,
    corners: &mut BTreeMap<u32, (DVec3, DVec3)>,
    incoming_sides: &mut BTreeMap<u32, DVec3>,
) -> Result<(DVec3, DVec3)> {
    let BevelAsk {
        source,
        grouped,
        p,
        incidence,
        ..
    } = ask;
    let &RegionJob {
        region,
        mean_weight,
        amount_shift,
        amount_inset,
        sign,
        ref point_weights,
        ref incoming,
        ref outgoing,
        ..
    } = job;
    let at_point = job.faces_at(source, ask.point_faces, v);
    let mut incident: Vec<_> = at_point
        .iter()
        .map(|&f| {
            let n = source.normal(f);
            (
                n,
                if p.max_angle <= 0. {
                    zero_angle_normal(source, f, n)
                } else {
                    n
                },
            )
        })
        .collect();
    incident.sort_by(|a, b| {
        a.0.x
            .total_cmp(&b.0.x)
            .then(a.0.y.total_cmp(&b.0.y))
            .then(a.0.z.total_cmp(&b.0.z))
    });
    let ns: Vec<_> = incident.iter().map(|x| x.0).collect();
    let angular: Vec<_> = incident.iter().map(|x| x.1).collect();
    let chart = unit(ns.iter().copied().sum())?;
    let mut direction = normal_response(&ns, &angular, p.max_angle)?;
    if p.use_normal_map
        && let Some(n) = supplied_normal(source, region, v)?
    {
        direction = unit(n)?;
    }
    let mut offset = DVec3::ZERO;
    if let Some(e) = outgoing.get(&v) {
        let prev = incoming[&v].a;
        let point = source.vertices[v as usize];
        let before = point - source.vertices[prev as usize];
        let after = source.vertices[e.b as usize] - point;
        // Local contour frame retains the original cap depth. At smooth
        // boundary vertices the two projected edges share that frame.
        let project = |d: DVec3| d - chart * d.dot(chart);
        let a = if p.open_boundary && incidence[&edge_key(prev, v)] == 1 {
            DVec3::ZERO
        } else {
            chart.cross(unit(project(before))?)
        };
        let b = if p.open_boundary && incidence[&edge_key(v, e.b)] == 1 {
            DVec3::ZERO
        } else {
            chart.cross(unit(project(after))?)
        };
        incoming_sides.insert(v, if a.length_squared() > 1e-20 { a } else { b });
        let denominator = 1. + a.dot(b);
        if denominator < 1e-12 {
            return Err("Bevel boundary folds back on itself".into());
        }
        offset = (a + b) / denominator;
        if !p.offset_even {
            offset = unit(offset)?;
        }
        if p.edge_rail && grouped {
            let mut rails: Vec<_> = at_point
                .iter()
                .flat_map(|&f| {
                    let vs = &source.faces[f].vertices;
                    vs.iter()
                        .enumerate()
                        .filter(move |&(_, x)| *x == v)
                        .flat_map(move |(c, _)| {
                            [vs[(c + 1) % vs.len()], vs[(c + vs.len() - 1) % vs.len()]]
                        })
                })
                .filter(|&x| x != prev && x != e.b)
                .map(|x| unit(source.vertices[x as usize] - point))
                .collect::<Result<Vec<_>>>()?;
            let target = unit(offset)?;
            let tangent = unit(project(after))?;
            rails.sort_by(|a, b| {
                b.dot(target)
                    .total_cmp(&a.dot(target))
                    .then_with(|| b.dot(tangent).total_cmp(&a.dot(tangent)))
            });
            if let Some(&rail) = rails.first() {
                offset = rail;
            }
        }
        // Square detail belongs only to boundary corners incident to
        // one selected face. Smooth/shared junctions remain connected.
        if p.square && ns.len() == 1 && before.cross(after).dot(chart) > 1e-12 {
            corners.insert(v, (unit(-before)?, unit(after)?));
        }
    }

    let w = if !grouped && p.falloff == BevelFalloff::Averaged {
        mean_weight
    } else {
        point_weights[&v]
    };
    Ok((
        direction * (sign * amount_shift * if p.falloff_shift { w } else { 1. }),
        offset * (sign * amount_inset * if p.falloff_inset { w } else { 1. }),
    ))
}

/// Every point's move for one region.
struct RegionMoves {
    moves: BTreeMap<u32, (DVec3, DVec3)>,
    /// Square corners: the two directions along the boundary.
    corners: BTreeMap<u32, (DVec3, DVec3)>,
    incoming_sides: BTreeMap<u32, DVec3>,
    /// How much Stop Before Fold scaled the inset (1 when it didn't).
    fold_share: f64,
}

fn region_moves(ask: BevelAsk, job: &RegionJob) -> Result<RegionMoves> {
    let BevelAsk {
        source,
        p,
        profile,
        placer,
        samples,
        ..
    } = ask;
    let &RegionJob {
        region,
        region_index,
        amount_inset,
        ..
    } = job;
    let divisions = samples.len() as u32;
    let mut moves = BTreeMap::new();
    let mut corners = BTreeMap::new();
    let mut incoming_sides = BTreeMap::new();
    for &v in &region.vertices {
        moves.insert(
            v,
            point_move(ask, job, v, &mut corners, &mut incoming_sides)?,
        );
    }
    // Twist Bevel's Even Interior and Stop Before Fold (both off by
    // default) adjust the inset part of the moves: each placed ring's
    // inset is its unit offset times the ring's inset.
    if p.even_interior && !p.auto_weld && !p.edge_rail {
        even_interior(source, region, &mut moves);
    }
    let fold_share = if p.stop_at_fold && amount_inset != 0. {
        let rows: Vec<f64> = if let Some(placer) = placer {
            (1..=divisions)
                .map(|level| placer.inset(region_index, level))
                .collect()
        } else if profile.is_some() {
            samples.iter().map(|s| s.x).collect()
        } else {
            vec![samples[samples.len() - 1].x]
        };
        let share = cap_fold_share(source, region, &moves, &rows);
        for m in moves.values_mut() {
            m.1 *= share;
        }
        share
    } else {
        1.
    };
    Ok(RegionMoves {
        moves,
        corners,
        incoming_sides,
        fold_share,
    })
}

/// Check that a flat region's cap outline doesn't cross itself at any ring.
fn check_cap_contour(
    ask: BevelAsk,
    job: &RegionJob,
    moves: &BTreeMap<u32, (DVec3, DVec3)>,
    validation_error: &mut Option<String>,
) -> Result<()> {
    let BevelAsk {
        source,
        p,
        profile,
        placer,
        samples,
        ..
    } = ask;
    let &RegionJob {
        region,
        region_index,
        amount_inset,
        ..
    } = job;
    if (amount_inset != 0. || placer.is_some()) && !p.auto_weld {
        let chart = region
            .faces
            .iter()
            .map(|&f| source.normal(f))
            .sum::<DVec3>()
            .normalize_or_zero();
        if chart != DVec3::ZERO
            && region
                .faces
                .iter()
                .all(|&f| source.normal(f).dot(chart) > 1e-6)
        {
            let origin =
                source.vertices[*region.vertices.first().ok_or("Empty Bevel region")? as usize];
            let span = region
                .vertices
                .iter()
                .map(|&v| (source.vertices[v as usize] - origin).length())
                .fold(1., f64::max);
            // A profile may return to a safe endpoint after an intermediate
            // contour crosses itself. Validate every generated profile row.
            let rows = if profile.is_some() || placer.is_some() {
                samples
            } else {
                &samples[samples.len() - 1..]
            };
            for (row, sample) in rows.iter().enumerate() {
                // A placed ring is checked flat, before it is moved
                // along the spine: only its inset can fold it.
                let placed = placer.map(|placer| {
                    placer.inset(region_index, (samples.len() - rows.len() + row + 1) as u32)
                });
                let cap: BTreeMap<_, _> = region
                    .vertices
                    .iter()
                    .map(|&v| {
                        let (s, i) = moves[&v];
                        let at = match placed {
                            Some(amount) => source.vertices[v as usize] + i * amount,
                            None => source.vertices[v as usize] + s * sample.y + i * sample.x,
                        };
                        (v, at)
                    })
                    .collect();
                // PB-C-01/04: an Inset past the centre isn't clamped or
                // refused; the cap may pass through itself. Only Twist
                // Bevel's placed rings still refuse a fold.
                // (So the check is only run when its answer is used.)
                if placer.is_some()
                    && let Err(error) =
                        crate::polygon::validate_cap_edges(source, region, &cap, chart, span)
                {
                    validation_error.get_or_insert(error);
                }
            }
        }
    }
    Ok(())
}

/// Record how far each of a region's UV corners moves per unit of inset.
fn region_uv_offsets(
    ask: BevelAsk,
    job: &RegionJob,
    uv_offsets: &mut BTreeMap<(String, usize, usize), DVec2>,
) -> Result<()> {
    let source = ask.source;
    let &RegionJob {
        region,
        sign,
        amount_inset,
        ..
    } = job;
    // Connected UVs use each source island's axis-aligned extent ratio,
    // independently for every map. Missing records remain missing. Seams
    // retain face-corner ownership rather than being averaged at a point.
    for (name, map) in &source.uv_maps {
        let effective = |f: usize, c: usize| {
            map[f][c].or_else(|| {
                source
                    .attributes
                    .point_uvs
                    .get(name)?
                    .get(&source.faces[f].vertices[c])
                    .copied()
            })
        };
        let values: Vec<_> = region
            .faces
            .iter()
            .flat_map(|&f| (0..source.faces[f].vertices.len()).filter_map(move |c| effective(f, c)))
            .collect();
        if values.len()
            != region
                .faces
                .iter()
                .map(|&f| source.faces[f].vertices.len())
                .sum::<usize>()
        {
            continue;
        }
        let lo = values
            .iter()
            .copied()
            .fold(DVec2::splat(f64::INFINITY), DVec2::min);
        let hi = values
            .iter()
            .copied()
            .fold(DVec2::splat(f64::NEG_INFINITY), DVec2::max);
        let xyz_lo = region
            .vertices
            .iter()
            .map(|&v| source.vertices[v as usize])
            .fold(DVec3::splat(f64::INFINITY), DVec3::min);
        let xyz_hi = region
            .vertices
            .iter()
            .map(|&v| source.vertices[v as usize])
            .fold(DVec3::splat(f64::NEG_INFINITY), DVec3::max);
        let ratio = (hi - lo).element_sum() / (xyz_hi - xyz_lo).element_sum();
        if ratio == 0. {
            continue;
        }
        for &f in &region.faces {
            for (c, &v) in source.faces[f].vertices.iter().enumerate() {
                let value = effective(f, c).ok_or("Missing UV correspondence")?;
                let mut perpendiculars = Vec::new();
                for e in &region.boundary {
                    if e.a != v && e.b != v {
                        continue;
                    }
                    let cs = source.faces[e.face].vertices.len();
                    let d = (e.corner + 1) % cs;
                    let a = effective(e.face, e.corner).ok_or("Missing UV boundary")?;
                    let b = effective(e.face, d).ok_or("Missing UV boundary")?;
                    let at = if e.a == v { a } else { b };
                    if at.distance_squared(value) > 1e-16 {
                        continue;
                    }
                    let tangent = b - a;
                    if tangent.length_squared() < 1e-24 {
                        // Spec: BV-Q04. A zero-length UV edge gives no
                        // direction: this corner's UV stays put (N29,
                        // was a refusal).
                        continue;
                    }
                    let area = (0..cs)
                        .map(|k| {
                            effective(e.face, k)
                                .unwrap()
                                .perp_dot(effective(e.face, (k + 1) % cs).unwrap())
                        })
                        .sum::<f64>();
                    let n = DVec2::new(-tangent.y, tangent.x).normalize() * area.signum();
                    perpendiculars.push(n);
                }
                let offset = match perpendiculars.as_slice() {
                    [] => DVec2::ZERO,
                    [a] => *a,
                    [a, b] => {
                        let d = 1. + a.dot(*b);
                        // Spec: BV-Q04. Where the UV outline folds back
                        // on itself the corner's UV stays put instead of
                        // refusing the whole Bevel (N29, Jason
                        // 2026-11-17: mirrored UV layouts hit this).
                        if d < 1e-12 {
                            DVec2::ZERO
                        } else {
                            (*a + *b) / d
                        }
                    }
                    // Spec: BV-Q04. A branching outline: likewise kept.
                    _ => DVec2::ZERO,
                };
                uv_offsets.insert((name.clone(), f, c), offset * (sign * amount_inset * ratio));
            }
        }
    }
    Ok(())
}

/// Number a region's boundary points in outline order.
fn boundary_ordinals(job: &RegionJob) -> BTreeMap<u32, usize> {
    let &RegionJob {
        region,
        ref outgoing,
        ..
    } = job;
    let mut ordinals = BTreeMap::new();
    for start in &region.boundary {
        let mut v = start.a;
        while !ordinals.contains_key(&v) {
            ordinals.insert(v, ordinals.len());
            v = outgoing[&v].b;
        }
    }
    ordinals
}

/// Add the two source-side points of each Square corner.
fn square_corner_points(
    ask: BevelAsk,
    job: &RegionJob,
    corners: &BTreeMap<u32, (DVec3, DVec3)>,
    build: &mut BevelBuild,
) -> BTreeMap<u32, (u32, u32)> {
    let source = ask.source;
    let amount_inset = job.amount_inset;
    let BevelBuild {
        out,
        origins,
        levels,
        square_cache,
        ..
    } = build;
    // Outer keeps the selected cap fixed and displaces the source-side
    // contour; unselected neighbors keep their shared original identities.
    let mut square_points = BTreeMap::new();
    for (&v, &(a, b)) in corners {
        let mut ids = Vec::new();
        for d in [a, b] {
            let pos = source.vertices[v as usize] + d * amount_inset.abs();
            let key = (v, pos.to_array().map(f64::to_bits));
            let id = *square_cache.entry(key).or_insert_with(|| {
                let id = out.vertices.len() as u32;
                out.vertices.push(pos);
                origins.push(v);
                levels.push(0.);
                id
            });
            ids.push(id);
        }
        square_points.insert(v, (ids[0], ids[1]));
    }
    square_points
}

fn split_neighbor_edges(
    ask: BevelAsk,
    region: &Region,
    square_points: &BTreeMap<u32, (u32, u32)>,
    build: &mut BevelBuild,
) -> Result<()> {
    let BevelAsk {
        source,
        is_selected,
        ..
    } = ask;
    let BevelBuild { out, donors, .. } = build;
    // Split the unselected neighbor's shared edge with the same source-side
    // corner points; otherwise Square Corner would leave a T junction.
    for e in &region.boundary {
        let a = square_points.get(&e.a).map(|x| x.1);
        let b = square_points.get(&e.b).map(|x| x.0);
        if a.is_none() && b.is_none() {
            continue;
        }
        for (fi, f) in source
            .faces
            .iter()
            .enumerate()
            .filter(|(fi, _)| !is_selected[*fi])
        {
            if let Some(c) = f
                .vertices
                .iter()
                .enumerate()
                .position(|(c, &v)| v == e.b && f.vertices[(c + 1) % f.vertices.len()] == e.a)
            {
                let at = out.faces[fi]
                    .vertices
                    .iter()
                    .position(|&v| v == e.b)
                    .ok_or("Bevel neighbor correspondence")?
                    + 1;
                let mut ids = Vec::new();
                let mut ds = Vec::new();
                if let Some(b) = b {
                    ids.push(b);
                    ds.push((fi, c));
                }
                if let Some(a) = a {
                    ids.push(a);
                    ds.push((fi, (c + 1) % f.vertices.len()));
                }
                out.faces[fi].vertices.splice(at..at, ids);
                donors[fi].splice(at..at, ds);
            }
        }
    }
    Ok(())
}

/// What a region's rings are built from, fixed before the first ring.
struct RegionRings {
    moves: BTreeMap<u32, (DVec3, DVec3)>,
    incoming_sides: BTreeMap<u32, DVec3>,
    ordinals: BTreeMap<u32, usize>,
    region_offset: usize,
    total_boundary: usize,
    boundary: BTreeSet<u32>,
    square_points: BTreeMap<u32, (u32, u32)>,
}

/// One ring (level) of a region: its share of the moves and its weld plan.
struct RingRow {
    level: u32,
    sample: DVec2,
    final_level: bool,
    row_moves: BTreeMap<u32, (DVec3, DVec3)>,
    weld: Option<crate::bevel_weld::WeldPlan>,
}

/// The source corner a region's point takes its corner data from.
fn region_donor(source: &Mesh, region: &Region, v: u32) -> (usize, usize) {
    region
        .faces
        .iter()
        .find_map(|&f| {
            source.faces[f]
                .vertices
                .iter()
                .position(|&x| x == v)
                .map(|c| (f, c))
        })
        .expect("Region vertices have source corners")
}

fn ring_row(
    ask: BevelAsk,
    job: &RegionJob,
    rings: &RegionRings,
    level: u32,
    validation_error: &mut Option<String>,
) -> Result<RingRow> {
    let BevelAsk {
        source,
        grouped,
        p,
        samples,
        ..
    } = ask;
    let region = job.region;
    let RegionRings {
        moves,
        incoming_sides,
        ..
    } = rings;
    let divisions = samples.len() as u32;
    let sample = samples[level as usize - 1];
    let final_level = level == divisions;
    let row_moves: BTreeMap<_, _> = moves
        .iter()
        .map(|(&v, &(s, i))| (v, (s * sample.y, i * sample.x)))
        .collect();
    let weld = if p.auto_weld {
        Some(crate::bevel_weld::plan(
            source,
            region,
            &row_moves,
            incoming_sides,
            p.weld_range,
            p.offset_even,
            p.edge_rail && grouped,
        )?)
    } else {
        None
    };
    if let Some(weld) = &weld {
        crate::bevel_weld::validate_survivors(source, region, &weld.root)?;
        let positions = region
            .vertices
            .iter()
            .map(|&v| {
                (
                    v,
                    source.vertices[v as usize] + row_moves[&v].0 + weld.inset[&v],
                )
            })
            .collect();
        if let Err(error) = crate::bevel_weld::validate_row(source, region, &positions, &weld.root)
        {
            validation_error.get_or_insert(format!("Auto Weld: {error}"));
        }
    }
    Ok(RingRow {
        level,
        sample,
        final_level,
        row_moves,
        weld,
    })
}

/// Place one ring's points; returns each region point's id on this ring.
fn place_ring(
    ask: BevelAsk,
    job: &RegionJob,
    rings: &RegionRings,
    row: &RingRow,
    build: &mut BevelBuild,
) -> BTreeMap<u32, u32> {
    let BevelAsk {
        source,
        grouped,
        p,
        placer,
        incidence,
        ..
    } = ask;
    let &RegionJob {
        region,
        region_index,
        amount_inset,
        ref incoming,
        ref outgoing,
        ..
    } = job;
    let RegionRings {
        moves, boundary, ..
    } = rings;
    let &RingRow {
        level,
        sample,
        final_level,
        ref row_moves,
        ref weld,
    } = row;
    let BevelBuild {
        out,
        origins,
        levels,
        welded_uv_owners,
        ..
    } = build;
    let t = sample.x;
    let mut current = BTreeMap::new();
    let mut row_ids = BTreeMap::new();
    for &v in &region.vertices {
        if !final_level && !boundary.contains(&v) {
            continue;
        }
        let root = weld.as_ref().map_or(v, |w| w.root[&v]);
        if let Some(&id) = row_ids.get(&root) {
            current.insert(v, id);
            continue;
        }
        let (s, i) = row_moves[&root];
        let effective_i = weld.as_ref().map_or(i, |w| w.inset[&root]);
        let position = match placer {
            Some(placer) => placer.place(
                region_index,
                level,
                source.vertices[root as usize],
                moves[&root].1,
            ),
            None => source.vertices[root as usize] + s + effective_i,
        };
        let reuse = (!boundary.contains(&root) && final_level)
            || (grouped
                && p.open_boundary
                && outgoing.get(&root).is_some_and(|e| {
                    incidence[&edge_key(root, e.b)] == 1
                        && incidence[&edge_key(incoming[&root].a, root)] == 1
                }));
        let id = if reuse {
            out.vertices[root as usize] = position;
            root
        } else {
            let id = out.vertices.len() as u32;
            out.vertices.push(position);
            origins.push(root);
            levels.push(0.);
            id
        };
        // Connected UVs move by the inset at this ring.
        levels[id as usize] = placer.map_or(t, |placer| placer.inset(region_index, level));
        if let Some(weld) = &weld {
            let last = weld.uv_owner[&root];
            if last != root {
                welded_uv_owners.insert(id, region_donor(source, region, last));
                if weld.metric_uv.contains(&root) && amount_inset != 0. {
                    levels[id as usize] =
                        weld.inset[&last].length() / amount_inset.abs() * sample.x.signum();
                }
            }
        }
        row_ids.insert(root, id);
        current.insert(v, id);
    }
    current
}

/// Add the side polygons between the previous ring and this one.
fn add_walls(
    ask: BevelAsk,
    job: &RegionJob,
    rings: &RegionRings,
    level: u32,
    previous: &BTreeMap<u32, u32>,
    current: &BTreeMap<u32, u32>,
    build: &mut BevelBuild,
) {
    let BevelAsk {
        source,
        grouped,
        p,
        incidence,
        ..
    } = ask;
    let region = job.region;
    let &RegionRings {
        region_offset,
        total_boundary,
        ref ordinals,
        ref square_points,
        ..
    } = rings;
    let BevelBuild {
        out,
        origins,
        donors,
        bands,
        band_corners,
        owners,
        ..
    } = build;
    for e in &region.boundary {
        if p.open_boundary && incidence[&edge_key(e.a, e.b)] == 1 {
            continue;
        }
        let f = &source.faces[e.face];
        let c = e.corner;
        let d = (c + 1) % f.vertices.len();
        let a = if level == 1 {
            square_points.get(&e.a).map_or(previous[&e.a], |x| x.1)
        } else {
            previous[&e.a]
        };
        let b = if level == 1 {
            square_points.get(&e.b).map_or(previous[&e.b], |x| x.0)
        } else {
            previous[&e.b]
        };
        let mut wall = f.clone();
        wall.vertices = if p.edges == BevelEdges::Outer {
            vec![b, a, current[&e.a], current[&e.b]]
        } else {
            vec![a, b, current[&e.b], current[&e.a]]
        };
        wall.uv = None;
        if p.use_material {
            wall.material = p.material.clone();
            wall.material_label = Some(p.material.clone());
        }
        bands.push((
            out.faces.len(),
            if grouped {
                region_offset + ordinals[&e.a]
            } else {
                (region.boundary.len() * 2 - 2 - e.corner) % region.boundary.len()
            },
            if grouped {
                total_boundary
            } else {
                region.boundary.len()
            },
            level,
            ordinals[&e.b] <= ordinals[&e.a],
        ));
        let original_donors = if p.edges == BevelEdges::Outer {
            vec![(e.face, d), (e.face, c), (e.face, c), (e.face, d)]
        } else {
            vec![(e.face, c), (e.face, d), (e.face, d), (e.face, c)]
        };
        let mut wall_donors = original_donors;
        for (corner, wall_donor) in wall_donors.iter_mut().enumerate().take(4).skip(2) {
            let id = wall.vertices[corner];
            let original = source.faces[wall_donor.0].vertices[wall_donor.1];
            if origins[id as usize] != original {
                *wall_donor = region_donor(source, region, origins[id as usize]);
            }
        }
        let keep = crate::bevel_weld::surviving_corners(&wall.vertices, false);
        if keep.len() < 3 {
            bands.pop();
            continue;
        }
        band_corners.insert(out.faces.len(), keep.clone());
        wall.vertices = keep.iter().map(|&c| wall.vertices[c]).collect();
        donors.push(keep.iter().map(|&c| wall_donors[c]).collect());
        out.faces.push(wall);
        owners.push(e.face);
    }
}

/// Add each Square corner's extra polygon (first ring only).
fn add_square_faces(
    ask: BevelAsk,
    job: &RegionJob,
    rings: &RegionRings,
    current: &BTreeMap<u32, u32>,
    build: &mut BevelBuild,
) {
    let BevelAsk { source, p, .. } = ask;
    let outgoing = &job.outgoing;
    let square_points = &rings.square_points;
    let BevelBuild {
        out,
        donors,
        owners,
        ..
    } = build;
    for (&v, &(a, b)) in square_points {
        let e = outgoing[&v];
        let mut f = source.faces[e.face].clone();
        f.vertices = vec![v, b, current[&v], a];
        f.uv = None;
        if p.use_material {
            f.material = p.material.clone();
            f.material_label = Some(p.material.clone());
        }
        out.faces.push(f);
        donors.push(vec![(e.face, e.corner); 4]);
        owners.push(e.face);
    }
}

/// Move the region's own polygons onto the last ring.
fn remap_caps(
    ask: BevelAsk,
    region: &Region,
    current: &BTreeMap<u32, u32>,
    build: &mut BevelBuild,
) {
    let BevelAsk { source, p, .. } = ask;
    let BevelBuild {
        out,
        origins,
        donors,
        collapsed_caps,
        ..
    } = build;
    for &f in &region.faces {
        let mapped: Vec<_> = source.faces[f]
            .vertices
            .iter()
            .map(|v| current[v])
            .collect();
        let keep = if p.auto_weld {
            crate::bevel_weld::surviving_corners(&mapped, true)
        } else {
            (0..mapped.len()).collect()
        };
        // PB-C-02/03: a cap whose corners all weld together is
        // removed (with its selection) once the bevel is built.
        if p.auto_weld && keep.len() < 3 {
            collapsed_caps.insert(f);
        }
        out.faces[f].vertices = keep.iter().map(|&c| mapped[c]).collect();
        donors[f] = keep
            .iter()
            .map(|&c| {
                let original = source.faces[f].vertices[c];
                let root = origins[mapped[c] as usize];
                if root == original {
                    (f, c)
                } else {
                    region_donor(source, region, root)
                }
            })
            .collect();
    }
}

/// Build a region's rings from the source outline inwards.
fn build_rings(
    ask: BevelAsk,
    job: &RegionJob,
    rings: &RegionRings,
    build: &mut BevelBuild,
) -> Result<()> {
    let region = job.region;
    let divisions = ask.samples.len() as u32;
    let mut previous: BTreeMap<_, _> = region.vertices.iter().map(|&v| (v, v)).collect();
    for level in 1..=divisions {
        let row = ring_row(ask, job, rings, level, &mut build.validation_error)?;
        let current = place_ring(ask, job, rings, &row, build);
        add_walls(ask, job, rings, level, &previous, &current, build);
        if level == 1 {
            add_square_faces(ask, job, rings, &current, build);
        }
        if ask.p.auto_weld {
            record_weld_edge_donors(
                ask.source,
                &region.faces,
                &current,
                &mut build.weld_edge_donors,
            );
        }
        if row.final_level && ask.p.edges == BevelEdges::Inner {
            remap_caps(ask, region, &current, build);
        }
        previous = current;
    }
    Ok(())
}

/// Thicken: add the back skin of a region none of whose points an
/// unselected polygon uses.
fn add_skin_faces(
    ask: BevelAsk,
    region: &Region,
    skin_vertices: &BTreeMap<u32, u32>,
    build: &mut BevelBuild,
) {
    let BevelAsk {
        source,
        outside_points,
        p,
        ..
    } = ask;
    let BevelBuild {
        out,
        descendants,
        donors,
        owners,
        ..
    } = build;
    if p.thicken && region.vertices.iter().all(|v| !outside_points[*v as usize]) {
        for &f in &region.faces {
            let mut skin = source.faces[f].clone();
            skin.vertices = skin
                .vertices
                .iter()
                .rev()
                .map(|v| skin_vertices.get(v).copied().unwrap_or(*v))
                .collect();
            skin.uv = None;
            descendants.push(out.faces.len() as u32);
            out.faces.push(skin);
            donors.push(
                (0..source.faces[f].vertices.len())
                    .rev()
                    .map(|c| (f, c))
                    .collect(),
            );
            owners.push(f);
        }
    }
}

/// Bevel one region into `build`.
fn bevel_region(
    ask: BevelAsk,
    region: &Region,
    region_index: usize,
    total_boundary: usize,
    skin_vertices: &BTreeMap<u32, u32>,
    build: &mut BevelBuild,
) -> Result<()> {
    let mut job = region_job(ask, region, region_index);
    let moved = region_moves(ask, &job)?;
    job.amount_inset *= moved.fold_share;
    check_cap_contour(ask, &job, &moved.moves, &mut build.validation_error)?;
    region_uv_offsets(ask, &job, &mut build.uv_offsets)?;
    let region_offset = build.boundary_offset;
    build.boundary_offset += region.boundary.len();
    // Outer keeps the selected cap fixed and displaces the source-side
    // contour; unselected neighbors keep their shared original identities.
    let square_points = square_corner_points(ask, &job, &moved.corners, build);
    split_neighbor_edges(ask, region, &square_points, build)?;
    let rings = RegionRings {
        moves: moved.moves,
        incoming_sides: moved.incoming_sides,
        ordinals: boundary_ordinals(&job),
        region_offset,
        total_boundary,
        boundary: job.outgoing.keys().copied().collect(),
        square_points,
    };
    build_rings(ask, &job, &rings, build)?;
    add_skin_faces(ask, region, skin_vertices, build);
    Ok(())
}

/// Which source corner and source point each output corner and point takes
/// its UVs from: its donor, or the corner an Auto Weld merged it into.
fn uv_ownership(
    source: &Mesh,
    out: &Mesh,
    donors: &[Vec<(usize, usize)>],
    origins: &[u32],
    welded_uv_owners: &BTreeMap<u32, (usize, usize)>,
) -> (Vec<Vec<(usize, usize)>>, Vec<u32>) {
    let uv_donors: Vec<Vec<_>> = donors
        .iter()
        .enumerate()
        .map(|(f, ds)| {
            ds.iter()
                .enumerate()
                .map(|(c, &donor)| {
                    welded_uv_owners
                        .get(&out.faces[f].vertices[c])
                        .copied()
                        .unwrap_or(donor)
                })
                .collect()
        })
        .collect();
    let uv_origins: Vec<_> = origins
        .iter()
        .enumerate()
        .map(|(v, &origin)| {
            welded_uv_owners
                .get(&(v as u32))
                .map_or(origin, |&(f, c)| source.faces[f].vertices[c])
        })
        .collect();
    (uv_donors, uv_origins)
}

/// UVs: Connected. The walls stretch the source UVs by each corner's level;
/// Keep Cap UVs leaves the caps as they were.
fn connected_uvs(
    ask: BevelAsk,
    out: &mut Mesh,
    uv_donors: &[Vec<(usize, usize)>],
    uv_origins: &[u32],
    levels: &[f64],
    uv_offsets: &BTreeMap<(String, usize, usize), DVec2>,
) {
    let BevelAsk {
        source,
        selected,
        p,
        ..
    } = ask;
    if p.uvs == BevelUvs::Connected {
        // Keep Cap UVs: the caps keep the source corners' UVs.
        let kept_caps: BTreeSet<usize> = if p.keep_cap_uvs {
            selected.iter().map(|&f| f as usize).collect()
        } else {
            BTreeSet::new()
        };
        for (name, map) in &mut out.uv_maps {
            for (f, ds) in uv_donors.iter().enumerate() {
                for (c, &(sf, sc)) in ds.iter().enumerate() {
                    let id = out.faces[f].vertices[c];
                    let t = levels[id as usize];
                    if kept_caps.contains(&f) {
                        // A cap corner reading a continuous UV gets the
                        // original as its own value, since the walls move
                        // that point's UV below.
                        if map[f][c].is_none()
                            && let Some(&original) = source
                                .attributes
                                .point_uvs
                                .get(name)
                                .and_then(|m| m.get(&source.faces[sf].vertices[sc]))
                        {
                            map[f][c] = Some(original);
                        }
                        continue;
                    }
                    if let Some(delta) = uv_offsets.get(&(name.clone(), sf, sc)) {
                        if let Some(value) = map[f][c].as_mut() {
                            *value += *delta * t;
                        } else if let Some(points) = out.attributes.point_uvs.get_mut(name)
                            && let Some(&original) = source
                                .attributes
                                .point_uvs
                                .get(name)
                                .and_then(|m| m.get(&uv_origins[id as usize]))
                        {
                            points.insert(id, original + *delta * t);
                        }
                    }
                }
            }
        }
    }
}

/// UVs: U or V. The walls get strip coordinates along the boundary.
fn strip_uvs(
    ask: BevelAsk,
    out: &mut Mesh,
    bands: &[Band],
    band_corners: &BTreeMap<usize, Vec<usize>>,
    divisions: u32,
) -> Result<()> {
    let BevelAsk {
        source,
        selected,
        grouped,
        p,
        ..
    } = ask;
    if p.uvs != BevelUvs::Connected {
        if source.uv_maps.is_empty() {
            return Err("Select an existing UV map for Bevel U/V".into());
        }
        for (name, map) in &mut out.uv_maps {
            let continuous = source.attributes.point_uvs.get(name);
            let complete = source.faces.iter().enumerate().all(|(f, x)| {
                (0..x.vertices.len()).all(|c| {
                    source.uv_maps[name][f][c].is_some()
                        || continuous.is_some_and(|m| m.contains_key(&x.vertices[c]))
                })
            });
            let empty = source.uv_maps[name].iter().flatten().all(Option::is_none)
                && continuous.is_none_or(|m| m.is_empty());
            if !complete && !empty {
                return Err(format!(
                    // Spec: BV-Q04
                    "Bevel can't handle partly assigned UVs in {name}; nothing changed"
                ));
            }
            let strips = continuous.is_some_and(|m| !m.is_empty()) || empty;
            let coordinate = |fraction: f64, t: f64| {
                if p.uvs == BevelUvs::U {
                    DVec2::new(fraction - 1., t)
                } else {
                    DVec2::new(-t, fraction)
                }
            };
            for &(f, ordinal, count, level, wraps) in bands {
                let a = ordinal as f64 / count as f64;
                let b = (ordinal + 1) as f64 / count as f64;
                let low = (level - 1) as f64 / divisions as f64;
                let high = level as f64 / divisions as f64;
                let values = [
                    coordinate(a, low),
                    coordinate(b, low),
                    coordinate(b, high),
                    coordinate(a, high),
                ];
                for (c, &original_corner) in band_corners[&f].iter().enumerate() {
                    let value = values[original_corner];
                    // Grouped corner records retain their inherited values except
                    // each contour's closing endpoint. Independent faces visit
                    // their bands in reverse corner order: generated endpoints
                    // receive strip coordinates, while a first source visit
                    // preserves its authored corner and subsequent visits write
                    // the current strip endpoint. Cap corners keep their records.
                    let write_corner = if grouped {
                        wraps && (original_corner == 1 || original_corner == 2)
                    } else {
                        original_corner >= 2
                            || (original_corner == 1 && ordinal > 0)
                            || (original_corner == 0 && ordinal + 1 == count)
                    };
                    if strips || write_corner {
                        map[f][c] = Some(value);
                    }
                }
                if empty {
                    for original_corner in [2, 3] {
                        let Some(c) = band_corners[&f].iter().position(|&c| c == original_corner)
                        else {
                            continue;
                        };
                        let vertex = out.faces[f].vertices[c];
                        for &cap in selected {
                            for (ci, &v) in out.faces[cap as usize].vertices.iter().enumerate() {
                                if v == vertex && map[cap as usize][ci].is_none() {
                                    map[cap as usize][ci] = Some(if original_corner == 2 {
                                        coordinate(b, 1.)
                                    } else {
                                        coordinate(a, 1.)
                                    });
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    Ok(())
}

/// Check every cap still faces its way; a folded or inverted one is noted
/// (placed rings) or admitted as a deliberate degenerate polygon.
fn check_caps(
    ask: BevelAsk,
    out: &mut Mesh,
    collapsed_caps: &BTreeSet<usize>,
    cap_regions: &BTreeMap<usize, usize>,
    validation_error: &mut Option<String>,
) {
    let BevelAsk {
        source,
        selected,
        placer,
        ..
    } = ask;
    for &f in selected {
        if collapsed_caps.contains(&(f as usize)) {
            continue;
        }
        // A placed cap turns with its ring (bend, twist about an axis).
        let expected = match (placer, cap_regions.get(&(f as usize))) {
            (Some(placer), Some(&region)) => placer.cap_normal(region, source.normal(f as usize)),
            (Some(_), None) => continue,
            (None, _) => source.normal(f as usize),
        };
        let checked = (|| -> Result<()> {
            let triangles = out.surface_triangles(f as usize).map_err(|e| {
                format!("Inset creates an invalid Bevel cap: {e}; reduce displacement")
            })?;
            for [a, b, c] in triangles {
                let face = &out.faces[f as usize];
                let [a, b, c] = [a, b, c].map(|c| out.vertices[face.vertices[c] as usize]);
                if (b - a).cross(c - a).dot(expected) <= 0. {
                    return Err("Inset folds/inverts a cap triangle; reduce its magnitude".into());
                }
            }
            if out.normal(f as usize).dot(expected) <= 0. {
                return Err("Inset inverts a cap; reduce its magnitude".into());
            }
            Ok(())
        })();
        match checked {
            Err(error) if placer.is_some() => {
                validation_error.get_or_insert(error);
            }
            // PB-C-01/04: a zero-size, inverted or self-crossing cap is kept
            // as asked; a zero-size one is an admitted degenerate face.
            Err(_) if out.normal(f as usize) == DVec3::ZERO => {
                out.attributes.degenerate_faces.insert(f);
            }
            _ => {}
        }
    }
}

/// Check every new wall polygon: zero-area ones the request allows are
/// admitted, other invalid ones are noted.
fn check_bands(ask: BevelAsk, zero: bool, out: &mut Mesh, validation_error: &mut Option<String>) {
    let BevelAsk {
        source,
        inset,
        p,
        weights,
        profile,
        placer,
        ..
    } = ask;
    // The measured supplied-direction cases contain exactly zero-area bands
    // when the supplied normal lies along a boundary edge. Record those explicit
    // cage faces; other invalid bands still refuse atomically.
    for f in source.faces.len()..out.faces.len() {
        if weights.is_some()
            && (0..out.faces[f].vertices.len()).any(|c| {
                out.vertices[out.faces[f].vertices[c] as usize]
                    == out.vertices
                        [out.faces[f].vertices[(c + 1) % out.faces[f].vertices.len()] as usize]
            })
        {
            // FAL-T-01: a corner of weight 0 keeps its new point on the
            // original corner, and the band polygon there has no area; the
            // reference keeps it (counts don't change under a falloff).
            out.attributes.degenerate_faces.insert(f as u32);
            if out.normal(f) == DVec3::ZERO {
                continue;
            }
        }
        if ((p.use_normal_map && inset == 0.) || profile.is_some() || zero)
            && out.normal(f) == DVec3::ZERO
        {
            out.attributes.degenerate_faces.insert(f as u32);
            continue;
        }
        if out.surface_triangles(f).is_err() && placer.is_none() {
            // PB-C-01/04: the walls of an Inset past the centre cross
            // themselves; kept as asked (zero-size ones admitted).
            if out.normal(f) == DVec3::ZERO {
                out.attributes.degenerate_faces.insert(f as u32);
            }
        } else if let Err(error) = out.surface_triangles(f) {
            validation_error.get_or_insert(if placer.is_some() {
                // Twist Bevel: a wall quad turned too far for its height.
                format!(
                    "a wall twists or folds too far ({error}); add Segments or Shift, or lower Rotation"
                )
            } else {
                format!("Inset creates an invalid Bevel band: {error}; reduce displacement")
            });
        }
    }
}

/// Give corners that moved or changed UV new UV record identities.
fn renumber_uv_records(
    source: &Mesh,
    out: &mut Mesh,
    uv_donors: &[Vec<(usize, usize)>],
) -> Result<()> {
    // New vertex ownership cannot reuse a source UV assignment identity.
    for (name, records) in &mut out.attributes.uv_records {
        let mut next = source.attributes.uv_records[name]
            .iter()
            .flatten()
            .flatten()
            .copied()
            .max()
            .unwrap_or(0)
            .checked_add(1)
            .ok_or("UV record identity overflow")?;
        let mut generated = BTreeMap::new();
        for (f, row) in records.iter_mut().enumerate() {
            for (c, id) in row.iter_mut().enumerate() {
                if let Some(old) = *id {
                    let (sf, sc) = uv_donors[f][c];
                    let v = out.faces[f].vertices[c];
                    let uv = out.uv_maps[name][f][c].ok_or("UV assignment without coordinate")?;
                    if v != source.faces[sf].vertices[sc]
                        || source.uv_maps[name][sf][sc] != Some(uv)
                    {
                        let key = (old, v, uv.to_array().map(f64::to_bits));
                        let new = if let Some(&id) = generated.get(&key) {
                            id
                        } else {
                            let id = next;
                            next = next.checked_add(1).ok_or("UV record identity overflow")?;
                            generated.insert(key, id);
                            id
                        };
                        *id = Some(new);
                    }
                }
            }
        }
    }
    Ok(())
}

/// Edge creases follow their source edges; an Auto Weld edge takes the
/// crease its donors agree on.
fn carry_creases(
    source: &Mesh,
    out: &mut Mesh,
    origins: &[u32],
    auto_weld: bool,
    weld_edge_donors: BTreeMap<(u32, u32), BTreeSet<(u32, u32)>>,
) -> Result<()> {
    let source_creases: BTreeMap<_, _> = source
        .attributes
        .creases
        .iter()
        .map(|c| ((c.a, c.b), c.weight))
        .collect();
    out.attributes.creases = out
        .edges()
        .into_iter()
        .filter_map(|(a, b)| {
            source_creases
                .get(&edge_key(origins[a as usize], origins[b as usize]))
                .map(|&weight| crate::MeshCrease { a, b, weight })
        })
        .collect();
    if auto_weld {
        let mut creases: BTreeMap<_, _> = out
            .attributes
            .creases
            .iter()
            .map(|c| (edge_key(c.a, c.b), c.weight))
            .collect();
        let actual_edges: BTreeSet<_> = out
            .edges()
            .into_iter()
            .map(|(a, b)| edge_key(a, b))
            .collect();
        for (target, donors) in weld_edge_donors {
            if !actual_edges.contains(&target) {
                continue;
            }
            let mut values = donors.iter().map(|e| source_creases.get(e).copied());
            let value = values.next().unwrap_or(None);
            if values.any(|v| v != value) {
                return Err(
                    // Spec: BV-Q04
                    "Bevel: conflicting creases at a merged edge; nothing changed".into(),
                );
            }
            creases.remove(&target);
            if let Some(weight) = value {
                creases.insert(target, weight);
            }
        }
        out.attributes.creases = creases
            .into_iter()
            .map(|((a, b), weight)| crate::MeshCrease { a, b, weight })
            .collect();
    }
    Ok(())
}

fn record_edge_uses(out: &mut Mesh) {
    // Record only the exact incidences produced by this candidate, as the
    // existing format requires for independently thickened adjacent faces.
    // Sorted by edge, then polygon, then corner: each edge's uses sit
    // together in polygon order without a map entry per edge.
    let mut uses: Vec<((u32, u32), [u32; 3])> = Vec::new();
    for (fi, f) in out.faces.iter().enumerate() {
        for c in 0..f.vertices.len() {
            let a = f.vertices[c];
            let b = f.vertices[(c + 1) % f.vertices.len()];
            uses.push((edge_key(a, b), [fi as u32, a, b]));
        }
    }
    // Stable: one polygon's corners keep their order.
    uses.sort_by_key(|&(edge, u)| (edge, u[0]));
    for u in uses.chunk_by(|x, y| x.0 == y.0) {
        if u.len() > 2 || (u.len() == 2 && u[0].1[1..] == u[1].1[1..]) {
            let (a, b) = u[0].0;
            out.attributes
                .extrude_edge_uses
                .insert(format!("{a}:{b}"), u.iter().map(|x| x.1).collect());
        }
    }
}

/// Auto Weld: remember which source edges each new ring edge came from, so
/// welded edges keep their edge data. Inner rings place only the region's
/// border points; an edge touching an interior point has no copy on such a
/// ring (it gets one on the final ring), so it is skipped there. Looking it
/// up anyway crashed Bevel with Segments above 1 (wiring sweep, 2026-12-01).
fn record_weld_edge_donors(
    source: &Mesh,
    region_faces: &[usize],
    ring: &BTreeMap<u32, u32>,
    donors: &mut BTreeMap<(u32, u32), BTreeSet<(u32, u32)>>,
) {
    for &f in region_faces {
        let vs = &source.faces[f].vertices;
        for c in 0..vs.len() {
            let (a, b) = (vs[c], vs[(c + 1) % vs.len()]);
            let (Some(&na), Some(&nb)) = (ring.get(&a), ring.get(&b)) else {
                continue;
            };
            if na != nb {
                donors
                    .entry(edge_key(na, nb))
                    .or_default()
                    .insert(edge_key(a, b));
            }
        }
    }
}

fn transfer(
    source: &Mesh,
    out: &mut Mesh,
    origins: &[u32],
    uv_origins: &[u32],
    donors: &[Vec<(usize, usize)>],
    uv_donors: &[Vec<(usize, usize)>],
    owners: &[usize],
) -> Result<()> {
    for (name, map) in &source.uv_maps {
        out.uv_maps.insert(
            name.clone(),
            uv_donors
                .iter()
                .map(|ds| ds.iter().map(|&(f, c)| map[f][c]).collect())
                .collect(),
        );
    }
    for (fi, ds) in uv_donors.iter().enumerate() {
        out.faces[fi].uv = if ds.iter().all(|&(f, _)| source.faces[f].uv.is_some()) {
            Some(
                ds.iter()
                    .map(|&(f, c)| source.faces[f].uv.as_ref().unwrap()[c])
                    .collect(),
            )
        } else {
            None
        };
    }
    let a = &source.attributes;
    let b = &mut out.attributes;
    if !a.representations.is_empty() {
        b.representations = owners.iter().map(|&f| a.representations[f]).collect();
    }
    if !a.smoothing_labels.is_empty() {
        b.smoothing_labels = owners
            .iter()
            .map(|&f| a.smoothing_labels[f].clone())
            .collect();
    }
    macro_rules! corners {
        ($field:ident) => {
            for (name, map) in &a.$field {
                b.$field.insert(
                    name.clone(),
                    donors
                        .iter()
                        .map(|ds| ds.iter().map(|&(f, c)| map[f][c]).collect())
                        .collect(),
                );
            }
        };
    }
    for (name, map) in &a.uv_records {
        b.uv_records.insert(
            name.clone(),
            uv_donors
                .iter()
                .map(|ds| ds.iter().map(|&(f, c)| map[f][c]).collect())
                .collect(),
        );
    }
    corners!(corner_normals);
    corners!(corner_weights);
    corners!(corner_colors);
    macro_rules! points {
        ($field:ident) => {
            for (name, map) in &a.$field {
                let mut m = map.clone();
                for (v, &src) in origins.iter().enumerate().skip(source.vertices.len()) {
                    if let Some(&value) = map.get(&src) {
                        m.insert(v as u32, value);
                    }
                }
                b.$field.insert(name.clone(), m);
            }
        };
    }
    for (name, map) in &a.point_uvs {
        let mut values = map.clone();
        for (v, &src) in uv_origins.iter().enumerate().skip(source.vertices.len()) {
            if let Some(&value) = map.get(&src) {
                values.insert(v as u32, value);
            }
        }
        b.point_uvs.insert(name.clone(), values);
    }
    points!(point_weights);
    points!(point_colors);
    points!(relative_morphs);
    for (name, map) in &a.typed_maps {
        let mut t = map.clone();
        for (v, &src) in origins.iter().enumerate().skip(source.vertices.len()) {
            if let Some(value) = map.points.get(&src) {
                t.points.insert(v as u32, value.clone());
            }
        }
        if !map.corners.is_empty() {
            t.corners = donors
                .iter()
                .map(|ds| {
                    ds.iter()
                        .map(|&(f, c)| map.corners.get(f).and_then(|r| r.get(c)).cloned().flatten())
                        .collect()
                })
                .collect();
        }
        b.typed_maps.insert(name.clone(), t);
    }
    Ok(())
}

/// Even Interior: the cap shrinks as a whole. A boundary point on a
/// straight run between two corners slides to its share of the run's moved
/// length, and each interior point takes the smooth (harmonic) blend of the
/// boundary's moves. Only the inset part of each move changes.
fn even_interior(
    source: &Mesh,
    region: &crate::polygon::Region,
    moves: &mut BTreeMap<u32, (DVec3, DVec3)>,
) {
    let p = |v: u32| source.vertices[v as usize];
    let next: BTreeMap<u32, u32> = region.boundary.iter().map(|e| (e.a, e.b)).collect();
    let prev: BTreeMap<u32, u32> = region.boundary.iter().map(|e| (e.b, e.a)).collect();
    let straight = |v: u32| -> bool {
        let (Some(&a), Some(&b)) = (prev.get(&v), next.get(&v)) else {
            return false;
        };
        let (d0, d1) = (p(v) - p(a), p(b) - p(v));
        let (l0, l1) = (d0.length(), d1.length());
        l0 > 0. && l1 > 0. && d0.dot(d1) > l0 * l1 * (1. - 1e-9)
    };
    // Straight runs, loop by loop.
    let mut seen = BTreeSet::new();
    for &start in next.keys() {
        if seen.contains(&start) {
            continue;
        }
        let mut ring = vec![start];
        seen.insert(start);
        let mut v = next[&start];
        while v != start && seen.insert(v) {
            ring.push(v);
            match next.get(&v) {
                Some(&n) => v = n,
                None => break,
            }
        }
        let Some(first) = ring.iter().position(|&v| !straight(v)) else {
            continue;
        };
        ring.rotate_left(first);
        let n = ring.len();
        let mut i = 0;
        while i < n {
            // Corner ring[i], then straight points up to the next corner.
            let mut j = i + 1;
            while j < n && straight(ring[j]) {
                j += 1;
            }
            let (c0, c1) = (ring[i], ring[j % n]);
            let run: Vec<u32> = ring[i + 1..j].to_vec();
            if !run.is_empty() {
                let total: f64 = std::iter::once(c0)
                    .chain(run.iter().copied())
                    .zip(run.iter().copied().chain(std::iter::once(c1)))
                    .map(|(a, b)| p(a).distance(p(b)))
                    .sum();
                let (a, b) = (p(c0) + moves[&c0].1, p(c1) + moves[&c1].1);
                let mut along = 0.;
                let mut last = c0;
                for &v in &run {
                    along += p(last).distance(p(v));
                    last = v;
                    let t = if total > 0. { along / total } else { 0. };
                    if let Some(m) = moves.get_mut(&v) {
                        m.1 = a.lerp(b, t) - p(v);
                    }
                }
            }
            i = j;
        }
    }
    // Interior points: Gauss-Seidel on the cap's edge graph.
    let interior: Vec<u32> = region
        .vertices
        .iter()
        .copied()
        .filter(|v| !next.contains_key(v))
        .collect();
    if interior.is_empty() {
        return;
    }
    let mut neighbours: BTreeMap<u32, BTreeSet<u32>> = BTreeMap::new();
    for &f in &region.faces {
        let vs = &source.faces[f].vertices;
        for c in 0..vs.len() {
            let (a, b) = (vs[c], vs[(c + 1) % vs.len()]);
            neighbours.entry(a).or_default().insert(b);
            neighbours.entry(b).or_default().insert(a);
        }
    }
    let scale = moves.values().map(|m| m.1.length()).fold(0., f64::max);
    if scale == 0. {
        return;
    }
    for _ in 0..4000 {
        let mut change: f64 = 0.;
        for &v in &interior {
            let around = &neighbours[&v];
            let mean = around.iter().map(|w| moves[w].1).sum::<DVec3>() / around.len() as f64;
            let m = moves.get_mut(&v).expect("region point");
            change = change.max(m.1.distance(mean));
            m.1 = mean;
        }
        if change < scale * 1e-9 {
            break;
        }
    }
}

/// Stop Before Fold: the share (0..=1) of the cap's inset at which no cap
/// polygon turns over and (caps of up to 600 edges) no cap edges cross, at
/// every checked profile row. Checked flat, inset only, as Twist Bevel's
/// rings are.
fn cap_fold_share(
    source: &Mesh,
    region: &crate::polygon::Region,
    moves: &BTreeMap<u32, (DVec3, DVec3)>,
    rows: &[f64],
) -> f64 {
    let chart = region
        .faces
        .iter()
        .map(|&f| source.normal(f))
        .sum::<DVec3>()
        .normalize_or_zero();
    let edge_count: usize = region
        .faces
        .iter()
        .map(|&f| source.faces[f].vertices.len())
        .sum();
    let span = region
        .vertices
        .iter()
        .map(|&v| source.vertices[v as usize].length())
        .fold(1., f64::max);
    let folds = |k: f64| {
        rows.iter().any(|&x| {
            let at = |v: u32| source.vertices[v as usize] + moves[&v].1 * (k * x);
            let polygon_folds = region.faces.iter().any(|&f| {
                let ring = &source.faces[f].vertices;
                let original: Vec<DVec3> =
                    ring.iter().map(|&v| source.vertices[v as usize]).collect();
                let moved: Vec<DVec3> = ring.iter().map(|&v| at(v)).collect();
                crate::polygon::ring_folds(&original, &moved, source.normal(f).normalize_or_zero())
            });
            polygon_folds
                || (chart != DVec3::ZERO && edge_count <= 600 && {
                    let cap = region.vertices.iter().map(|&v| (v, at(v))).collect();
                    crate::polygon::validate_cap_edges(source, region, &cap, chart, span).is_err()
                })
        })
    };
    crate::polygon::fold_free_share(folds)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A big region's polygons at a point come from the mesh's point
    /// table; they must be the ones a walk of the region finds, in the
    /// region's order.
    #[test]
    fn a_regions_polygons_at_a_point_match_the_walk() {
        let n = 5u32;
        let mut mesh = Mesh::default();
        for j in 0..=n {
            for i in 0..=n {
                mesh.vertices.push(DVec3::new(i as f64, 0., j as f64));
            }
        }
        for j in 0..n {
            for i in 0..n {
                let a = j * (n + 1) + i;
                mesh.faces.push(crate::Face {
                    vertices: vec![a, a + n + 1, a + n + 2, a + 1],
                    uv: None,
                    material: String::new(),
                    smooth: false,
                    part: None,
                    material_label: None,
                });
            }
        }
        // Out of polygon order, and not every polygon.
        let region_faces: Vec<usize> = (0..(n * n) as usize).rev().filter(|f| f % 7 != 3).collect();
        let places = region_faces
            .iter()
            .enumerate()
            .map(|(i, &f)| (f, i))
            .collect();
        let point_faces = mesh.point_faces();
        for v in 0..mesh.vertices.len() as u32 {
            assert_eq!(
                looked_up_faces_at(&places, &point_faces, v),
                walked_faces_at(&region_faces, &mesh, v),
                "point {v}"
            );
        }
    }

    #[test]
    fn generated_attribute_entry_budget_boundary() {
        assert_eq!(MAX_GENERATED_ATTRIBUTE_ENTRIES, 80_000_000);
        assert!(check_generated_budget(1, MAX_GENERATED_ATTRIBUTE_ENTRIES - 1, 1).is_ok());
        assert!(check_generated_budget(1, MAX_GENERATED_ATTRIBUTE_ENTRIES, 1).is_ok());
        assert_eq!(
            check_generated_budget(1, MAX_GENERATED_ATTRIBUTE_ENTRIES + 1, 1).unwrap_err(),
            "Bevel can generate at most 80000000 attribute entries"
        );
    }

    #[test]
    fn new_point_budget_boundary() {
        assert_eq!(MAX_NEW_POINTS, 10_000_000);
        assert!(check_generated_budget(MAX_NEW_POINTS - 1, 0, 1).is_ok());
        assert!(check_generated_budget(MAX_NEW_POINTS, 0, 1).is_ok());
        assert_eq!(
            check_generated_budget(MAX_NEW_POINTS + 1, 0, 1).unwrap_err(),
            "Bevel can generate at most 10000000 new points"
        );
    }
}
