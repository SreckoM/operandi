//! The primitive MeshOps (Create/Primitives): Cube, Sphere, Cylinder, Cone,
//! Capsule, Torus, Ellipsoid and Teapot, with the same options as their
//! tools (GitHub #14).
//!
//! Each op runs its tool's one generator (`CubeShape::mesh`,
//! `cone_geometry`, ...; Jason 2026-11-25): an op's values convert to the
//! tool's parameters and back with every field named, so a new tool option
//! doesn't build until its op has it too, and the two can't drift.
//!
//! Values use the ops' saved-name style (`cenX`, `sizeX`, camelCase);
//! distances in metres, percents as fractions (1.0 = 100%). Names the
//! reference map doesn't give are Operandi's own (provisional, PRIM-OP-Q01).
//! A tool-only setting (Bounds, Symmetry, the numeric UV map picker's
//! history) has no value.
use crate::mesh_stack_builtin::{check, choice, count, finite, xyz};
use crate::meshop_types::{Field, FieldKind, OpContext, OpDef, Typed, TypedOp};
use crate::teapot::TeapotParameters;
use crate::{
    CapsuleEnds, CapsuleParameters, ConeCap, ConeParameters, CubeRounding, CubeShape, CylinderCap,
    CylinderShape, EllipsoidParameters, Mesh, PolygonRepresentation, PrimitiveCommon, Result,
    SphereShape, TorusParameters,
};
use crate::{FalloffSample, FalloffSpacing, ShapeFalloff};
use glam::DVec3;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// A generator's result: the input with the new geometry appended, and
/// its groups (PG table): `all`, and by facing along the shape's axis
/// `capA` (Top), `capB` (Bottom), `caps` and `sides`.
pub(crate) fn generated(ctx: &OpContext, g: Mesh, axis: usize) -> Result<Mesh> {
    let mut out = ctx.input.clone();
    let first = out.faces.len() as u32;
    crate::append_mesh(&mut out, g)?;
    let new: Vec<u32> = (first..out.faces.len() as u32).collect();
    let axis = axis.min(2);
    let facing = |f: u32| -> f64 {
        let face = &out.faces[f as usize];
        let mut n = DVec3::ZERO;
        for i in 0..face.vertices.len() {
            let a = out.vertices[face.vertices[i] as usize];
            let b = out.vertices[face.vertices[(i + 1) % face.vertices.len()] as usize];
            n += a.cross(b);
        }
        n.normalize_or_zero()[axis]
    };
    let top: Vec<u32> = new
        .iter()
        .copied()
        .filter(|&f| facing(f) > 1. - 1e-9)
        .collect();
    let bottom: Vec<u32> = new
        .iter()
        .copied()
        .filter(|&f| facing(f) < -1. + 1e-9)
        .collect();
    let sides: Vec<u32> = new
        .iter()
        .copied()
        .filter(|f| !top.contains(f) && !bottom.contains(f))
        .collect();
    ctx.tag(&mut out, "all", new.iter().copied());
    ctx.tag(&mut out, "caps", top.iter().chain(&bottom).copied());
    ctx.tag(&mut out, "capA", top);
    ctx.tag(&mut out, "capB", bottom);
    ctx.tag(&mut out, "sides", sides);
    Ok(out)
}

fn vec3(x: f64, y: f64, z: f64, what: &str) -> Result<DVec3> {
    finite(&[x, y, z], what)?;
    Ok(DVec3::new(x, y, z))
}
fn axis_of(axis: u32) -> Result<usize> {
    if axis > 2 {
        return Err("Axis must be 0 (X), 1 (Y) or 2 (Z)".into());
    }
    Ok(axis as usize)
}
fn pick<T: Copy>(all: &[T], index: u32, what: &str) -> Result<T> {
    all.get(index as usize)
        .copied()
        .ok_or_else(|| format!("{what} must be 0 to {}", all.len() - 1))
}
fn index_of<T: PartialEq>(all: &[T], value: &T) -> u32 {
    all.iter().position(|v| v == value).unwrap_or(0) as u32
}
fn uv_map(name: &str) -> Option<String> {
    (!name.is_empty()).then(|| name.to_owned())
}

const CONE_CAPS: [ConeCap; 4] = [
    ConeCap::None,
    ConeCap::Single,
    ConeCap::QuadGrid,
    ConeCap::Radial,
];
/// Polygon Type: the solid representations (Polyline isn't a primitive's).
const POLYGONS: [PolygonRepresentation; 3] = [
    PolygonRepresentation::Face,
    PolygonRepresentation::Subdivs,
    PolygonRepresentation::CatmullClark,
];
/// Polygon Type for steps whose tool has none yet (Sphere, Cylinder,
/// Capsule, Torus; mesh-op gap lane 4): a new step starts at the user's
/// Default Primitive Polygon, as the Cone's and Ellipsoid's do; older
/// scenes have none and read Face.
fn default_polygon() -> u32 {
    index_of(
        &POLYGONS,
        &crate::user_defaults::current().primitive_polygon,
    )
}
/// Edge Weight's start: 100%.
fn full_weight() -> f64 {
    1.
}
/// `mesh` made of `pol_type`'s polygons (the shape's points and UVs as
/// they are).
fn typed(mut mesh: Mesh, pol_type: u32) -> Result<Mesh> {
    let kind = pick(&POLYGONS, pol_type, "Polygon Type")?;
    if kind != PolygonRepresentation::Face {
        mesh.attributes.representations = vec![kind; mesh.faces.len()];
    }
    Ok(mesh)
}
/// UIC-117: Edge Weight only shapes subdivision polygons (the Cone tool's
/// reason, cone_editor.rs).
fn edge_weight_unavailable(key: &str, values: &serde_json::Value) -> Option<String> {
    (key == "edgeWeight" && values["polType"].as_u64().unwrap_or(0) == 0).then(|| {
        "Edge Weight is disabled in Face; choose a subdivision representation to edit it".into()
    })
}
const CAPSULE_ENDS: [CapsuleEnds; 2] = [CapsuleEnds::Polar, CapsuleEnds::QuadGrid];

/// The primitive ops' falloff values (#15; Cone, Capsule, Torus and
/// Ellipsoid #35). The falloff layers come from the falloff items in the
/// op's Tool Chain (meshop_tool_chain.rs, MSF-11: Operandi's own, kept),
/// so a saved stack evaluates the same everywhere. Positions are the op's
/// own (the item's local space), for Use World Transforms on and off
/// alike (provisional, PRIM-OP-Q04).
macro_rules! op_falloff {
    ($($op:ty),*) => {$(
        impl $op {
            fn drive(&self) -> Result<ShapeFalloff> {
                let f = ShapeFalloff {
                    scale: self.falloff_scale,
                    offset: vec3(
                        self.falloff_offset_x,
                        self.falloff_offset_y,
                        self.falloff_offset_z,
                        "Falloff Offset",
                    )?,
                    twist: self.falloff_twist.to_degrees(),
                    sample: pick(&FalloffSample::ALL, self.falloff_sample, "Falloff Sample At")?,
                    spacing: pick(&FalloffSpacing::ALL, self.falloff_spacing, "Falloff Spacing")?,
                };
                f.validate()?;
                Ok(f)
            }
        }
    )*};
}
op_falloff!(
    CubeOp,
    SphereOp,
    CylinderOp,
    ConeOp,
    CapsuleOp,
    TorusOp,
    EllipsoidOp
);

type Weigher = Option<Box<dyn Fn(DVec3) -> f64>>;
fn weigher(chain: Option<&crate::meshop_tool_chain::ToolChain>) -> Result<Weigher> {
    let Some(c) = chain else {
        return Ok(None);
    };
    c.validate()?;
    let c = c.clone();
    Ok(Some(Box::new(move |p| c.weigher()(p))))
}
fn as_weight(w: &Weigher) -> crate::primitive_shapes::Weight<'_> {
    w.as_deref().map(|f| f as &dyn Fn(DVec3) -> f64)
}

/// The op's Flip Plane, Distortion Compensation and Gaps as the shapes
/// take them (Gaps saved as a fraction, shown in percent).
fn common_of(flip_plane: bool, compensation: bool, gaps: f64) -> Result<PrimitiveCommon> {
    finite(&[gaps], "Gaps")?;
    let common = PrimitiveCommon {
        flip_plane,
        uv_compensation: compensation,
        uv_gaps: gaps * 100.,
    };
    common.validate()?;
    Ok(common)
}
macro_rules! common_options {
    ($($op:ty),*) => {$(
        impl $op {
            fn common(&self) -> Result<PrimitiveCommon> {
                common_of(self.flip_plane, self.compensation, self.gaps)
            }
        }
    )*};
}
common_options!(CubeOp, SphereOp, CylinderOp, CapsuleOp, TorusOp);

/// The six Min/Max keys, in the order [`corners`] gives them.
const BOUND_KEYS: [&str; 6] = ["minX", "minY", "minZ", "maxX", "maxY", "maxZ"];
/// How far a Min or Max may drift from its default and still count as
/// "at the default" (values come back from JSON unchanged, so this only
/// absorbs rounding in hand-written files).
const BOUND_SAME: f64 = 1e-9;

/// The corners `cen ± half`, where `half` is Size (the radial shapes'
/// radii) or half of it (the Cube's Size is its full size, `full`).
fn corners(cen: [f64; 3], size: [f64; 3], full: bool) -> [f64; 6] {
    let half = |a: usize| if full { size[a] / 2. } else { size[a] };
    [
        cen[0] - half(0),
        cen[1] - half(1),
        cen[2] - half(2),
        cen[0] + half(0),
        cen[1] + half(1),
        cen[2] + half(2),
    ]
}
/// The Position and Size a primitive step builds with (measured,
/// mesh-op gap lane 4, PRIM-OP-Q09): per axis and per side, a Min (Max)
/// that differs from its default places that side; one at its default
/// leaves the side at Position − Size (+ Size). Nothing is written back:
/// the stored Position, Size, Min and Max stay as they were set.
fn placed(
    cen: [f64; 3],
    size: [f64; 3],
    bounds: [f64; 6],
    defaults: [f64; 6],
    full: bool,
) -> ([f64; 3], [f64; 3]) {
    let derived = corners(cen, size, full);
    let side = |i: usize| {
        if (bounds[i] - defaults[i]).abs() > BOUND_SAME {
            bounds[i]
        } else {
            derived[i]
        }
    };
    let (mut c, mut s) = (cen, size);
    for a in 0..3 {
        let (lo, hi) = (side(a), side(a + 3));
        c[a] = (lo + hi) / 2.;
        s[a] = if full { hi - lo } else { (hi - lo) / 2. };
    }
    (c, s)
}
/// Min/Max an older file doesn't have start at their defaults.
fn fill_bounds(values: &mut serde_json::Value, defaults: [f64; 6]) {
    let Some(map) = values.as_object_mut() else {
        return;
    };
    for (k, d) in BOUND_KEYS.into_iter().zip(defaults) {
        map.entry(k).or_insert(d.into());
    }
}
macro_rules! op_bounds {
    ($($op:ty: $shape:ty => $full:expr),*) => {$(
        impl $op {
            /// Min and Max as a new step has them: the default shape's corners.
            fn default_bounds() -> [f64; 6] {
                let d = Self::plain(&<$shape>::default());
                corners(
                    [d.cen_x, d.cen_y, d.cen_z],
                    [d.size_x, d.size_y, d.size_z],
                    $full,
                )
            }
            /// The Position and Size this step builds with (see [`placed`]).
            fn placed(&self) -> ([f64; 3], [f64; 3]) {
                placed(
                    [self.cen_x, self.cen_y, self.cen_z],
                    [self.size_x, self.size_y, self.size_z],
                    [self.min_x, self.min_y, self.min_z, self.max_x, self.max_y, self.max_z],
                    Self::default_bounds(),
                    $full,
                )
            }
        }
        impl $op {
            fn placed_position(&self) -> Result<DVec3> {
                finite(
                    &[self.min_x, self.min_y, self.min_z, self.max_x, self.max_y, self.max_z],
                    "Min and Max",
                )?;
                let (c, _) = self.placed();
                vec3(c[0], c[1], c[2], "Position")
            }
            fn placed_size(&self, label: &str) -> Result<DVec3> {
                let (_, s) = self.placed();
                vec3(s[0], s[1], s[2], label)
            }
        }
        impl From<&$shape> for $op {
            fn from(s: &$shape) -> Self {
                let mut op = Self::plain(s);
                [op.min_x, op.min_y, op.min_z, op.max_x, op.max_y, op.max_z] =
                    Self::default_bounds();
                op
            }
        }
    )*};
}
op_bounds!(
    CubeOp: CubeShape => true,
    SphereOp: SphereShape => false,
    CylinderOp: CylinderShape => false,
    ConeOp: ConeParameters => false,
    CapsuleOp: CapsuleParameters => false,
    EllipsoidOp: EllipsoidParameters => false
);

// ---- Cube ----

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct CubeOp {
    #[serde(rename = "cenX")]
    pub cen_x: f64,
    #[serde(rename = "cenY")]
    pub cen_y: f64,
    #[serde(rename = "cenZ")]
    pub cen_z: f64,
    #[serde(rename = "sizeX")]
    pub size_x: f64,
    #[serde(rename = "sizeY")]
    pub size_y: f64,
    #[serde(rename = "sizeZ")]
    pub size_z: f64,
    /// Min and Max (lane 4): a side set away from its default places
    /// that side instead of Position and Size (see [`placed`]); older
    /// scenes have none and read them at their defaults.
    #[serde(rename = "minX")]
    pub min_x: f64,
    #[serde(rename = "minY")]
    pub min_y: f64,
    #[serde(rename = "minZ")]
    pub min_z: f64,
    #[serde(rename = "maxX")]
    pub max_x: f64,
    #[serde(rename = "maxY")]
    pub max_y: f64,
    #[serde(rename = "maxZ")]
    pub max_z: f64,
    #[serde(rename = "segmentsX")]
    pub segments_x: u32,
    #[serde(rename = "segmentsY")]
    pub segments_y: u32,
    #[serde(rename = "segmentsZ")]
    pub segments_z: u32,
    /// Rounding (RC-01). Older scenes have none: a plain box.
    #[serde(default)]
    pub radius: f64,
    #[serde(rename = "segmentsR", default = "rounding_segments")]
    pub segments_r: u32,
    #[serde(default = "sharp_on")]
    pub sharp: bool,
    #[serde(default)]
    pub bulge: f64,
    /// The rounding axis, and the spine a falloff shapes the cube along.
    pub axis: u32,
    #[serde(rename = "uvs", alias = "makeUVs")]
    pub make_uvs: bool,
    /// Flip Plane, Distortion Compensation and Gaps (PR-02..04). Older
    /// scenes have none: off, off, 0.
    #[serde(rename = "flip", alias = "flipPlane", default)]
    pub flip_plane: bool,
    #[serde(rename = "uvCompensation", alias = "compensation", default)]
    pub compensation: bool,
    /// Fraction (0.1 = 10%), as the Cone's.
    #[serde(rename = "uvGaps", alias = "gaps", default)]
    pub gaps: f64,
    /// Patch (PR-05): subdivision polygons.
    #[serde(default)]
    pub patch: bool,
    /// What the op's falloff does (#15); see [`OpFalloff`].
    #[serde(rename = "falloffScale")]
    pub falloff_scale: f64,
    #[serde(rename = "falloffOffsetX")]
    pub falloff_offset_x: f64,
    #[serde(rename = "falloffOffsetY")]
    pub falloff_offset_y: f64,
    #[serde(rename = "falloffOffsetZ")]
    pub falloff_offset_z: f64,
    /// Radians.
    #[serde(rename = "falloffTwist")]
    pub falloff_twist: f64,
    /// 0 Spine, 1 Points.
    #[serde(rename = "falloffSample")]
    pub falloff_sample: u32,
    /// 0 Even, 1 Follow Falloff.
    #[serde(rename = "falloffSpacing")]
    pub falloff_spacing: u32,
    /// An old scene's own copy of the falloff layers (#15): read and
    /// ignored, never saved; its Tool Chain shapes the op now.
    #[serde(default, skip_serializing)]
    pub falloff: Option<serde_json::Value>,
}
impl CubeOp {
    pub fn shape(&self) -> Result<CubeShape> {
        Ok(CubeShape {
            position: self.placed_position()?,
            size: self.placed_size("Size")?,
            segments: [self.segments_x, self.segments_y, self.segments_z],
            rounding: CubeRounding {
                radius: self.radius,
                segments: self.segments_r,
                sharp: self.sharp,
                bulge: self.bulge,
            },
            make_uvs: self.make_uvs,
            common: self.common()?,
            patch: self.patch,
            axis: axis_of(self.axis)?,
            falloff: self.drive()?,
        })
    }
}
impl CubeOp {
    /// This op from `s`, Min and Max still unset.
    fn plain(s: &CubeShape) -> Self {
        let CubeShape {
            position: p,
            size,
            segments: [sx, sy, sz],
            rounding,
            make_uvs,
            axis,
            falloff,
            common,
            patch,
        } = *s;
        Self {
            cen_x: p.x,
            cen_y: p.y,
            cen_z: p.z,
            size_x: size.x,
            size_y: size.y,
            size_z: size.z,
            segments_x: sx,
            segments_y: sy,
            segments_z: sz,
            radius: rounding.radius,
            segments_r: rounding.segments,
            sharp: rounding.sharp,
            bulge: rounding.bulge,
            axis: axis as u32,
            make_uvs,
            flip_plane: common.flip_plane,
            compensation: common.uv_compensation,
            gaps: common.uv_gaps / 100.,
            patch,
            falloff_scale: falloff.scale,
            falloff_offset_x: falloff.offset.x,
            falloff_offset_y: falloff.offset.y,
            falloff_offset_z: falloff.offset.z,
            falloff_twist: falloff.twist.to_radians(),
            falloff_sample: index_of(&FalloffSample::ALL, &falloff.sample),
            falloff_spacing: index_of(&FalloffSpacing::ALL, &falloff.spacing),
            falloff: None,
            min_x: 0.,
            min_y: 0.,
            min_z: 0.,
            max_x: 0.,
            max_y: 0.,
            max_z: 0.,
        }
    }
}
fn rounding_segments() -> u32 {
    CubeRounding::default().segments
}
fn sharp_on() -> bool {
    CubeRounding::default().sharp
}
impl Default for CubeOp {
    fn default() -> Self {
        Self::from(&CubeShape::default())
    }
}
impl TypedOp for CubeOp {
    /// 2: the reference's saved names (uvs, flip, uvCompensation, ...);
    /// version 1 names still read (Jason 2026-12-16).
    /// 3: Min and Max (lane 4); older values read them at their defaults.
    const VERSION: u32 = 3;
    fn upgrade(_version: u32, values: &mut serde_json::Value) {
        fill_bounds(values, Self::default_bounds());
    }
    fn run(&self, ctx: &OpContext) -> Result<Mesh> {
        let s = self.shape()?;
        let w = weigher(ctx.falloff)?;
        generated(ctx, s.mesh_weighted(as_weight(&w))?, 1)
    }
}

// ---- Sphere ----

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct SphereOp {
    #[serde(rename = "cenX")]
    pub cen_x: f64,
    #[serde(rename = "cenY")]
    pub cen_y: f64,
    #[serde(rename = "cenZ")]
    pub cen_z: f64,
    /// Radii (semiaxes).
    #[serde(rename = "sizeX")]
    pub size_x: f64,
    #[serde(rename = "sizeY")]
    pub size_y: f64,
    #[serde(rename = "sizeZ")]
    pub size_z: f64,
    /// Min and Max (lane 4): a side set away from its default places
    /// that side instead of Position and Size (see [`placed`]); older
    /// scenes have none and read them at their defaults.
    #[serde(rename = "minX")]
    pub min_x: f64,
    #[serde(rename = "minY")]
    pub min_y: f64,
    #[serde(rename = "minZ")]
    pub min_z: f64,
    #[serde(rename = "maxX")]
    pub max_x: f64,
    #[serde(rename = "maxY")]
    pub max_y: f64,
    #[serde(rename = "maxZ")]
    pub max_z: f64,
    pub sides: u32,
    pub segments: u32,
    pub axis: u32,
    /// Polygon Type: 0 Face, 1 Subdivs, 2 Catmull-Clark (lane 4);
    /// older scenes have none: Face.
    #[serde(default)]
    pub pol_type: u32,
    /// Sphere Mode in the reference's saved order (measured 2026-12-16):
    /// 0 Globe, 1 Quad Ball, 2 Tessellated. Version 1 saved 1 and 2 the
    /// other way round; [`SphereOp::upgrade`] swaps them on read.
    pub method: u32,
    /// Tessellated's and Quad Ball's Subdivision Level.
    #[serde(rename = "order", alias = "level")]
    pub level: u32,
    #[serde(rename = "uvs", alias = "makeUVs")]
    pub make_uvs: bool,
    /// Flip Plane, Distortion Compensation and Gaps (PR-02..04). Older
    /// scenes have none: off, off, 0.
    #[serde(rename = "flip", alias = "flipPlane", default)]
    pub flip_plane: bool,
    #[serde(rename = "uvCompensation", alias = "compensation", default)]
    pub compensation: bool,
    /// Fraction (0.1 = 10%), as the Cone's.
    #[serde(rename = "uvGaps", alias = "gaps", default)]
    pub gaps: f64,
    /// What the op's falloff does (#15); see [`OpFalloff`].
    #[serde(rename = "falloffScale")]
    pub falloff_scale: f64,
    #[serde(rename = "falloffOffsetX")]
    pub falloff_offset_x: f64,
    #[serde(rename = "falloffOffsetY")]
    pub falloff_offset_y: f64,
    #[serde(rename = "falloffOffsetZ")]
    pub falloff_offset_z: f64,
    /// Radians.
    #[serde(rename = "falloffTwist")]
    pub falloff_twist: f64,
    /// 0 Spine, 1 Points.
    #[serde(rename = "falloffSample")]
    pub falloff_sample: u32,
    /// 0 Even, 1 Follow Falloff.
    #[serde(rename = "falloffSpacing")]
    pub falloff_spacing: u32,
    /// An old scene's own copy of the falloff layers (#15): read and
    /// ignored, never saved; its Tool Chain shapes the op now.
    #[serde(default, skip_serializing)]
    pub falloff: Option<serde_json::Value>,
}
impl SphereOp {
    pub fn shape(&self) -> Result<SphereShape> {
        if self.method > 2 {
            return Err("Sphere Mode must be 0 (Globe), 1 (Quad Ball) or 2 (Tessellated)".into());
        }
        Ok(SphereShape {
            position: self.placed_position()?,
            radius: self.placed_size("Radius")?,
            sides: self.sides,
            segments: self.segments,
            axis: axis_of(self.axis)?,
            level: (self.method > 0).then_some(self.level),
            quad_ball: self.method == 1,
            make_uvs: self.make_uvs,
            common: self.common()?,
            falloff: self.drive()?,
        })
    }
}
impl SphereOp {
    /// This op from `s`, Min and Max still unset.
    fn plain(s: &SphereShape) -> Self {
        let SphereShape {
            position: p,
            radius: r,
            sides,
            segments,
            axis,
            level,
            quad_ball,
            make_uvs,
            falloff,
            common,
        } = *s;
        Self {
            cen_x: p.x,
            cen_y: p.y,
            cen_z: p.z,
            size_x: r.x,
            size_y: r.y,
            size_z: r.z,
            sides,
            segments,
            axis: axis as u32,
            pol_type: default_polygon(),
            method: match (level, quad_ball) {
                (None, _) => 0,
                (Some(_), true) => 1,
                (Some(_), false) => 2,
            },
            level: level.unwrap_or(0),
            make_uvs,
            flip_plane: common.flip_plane,
            compensation: common.uv_compensation,
            gaps: common.uv_gaps / 100.,
            falloff_scale: falloff.scale,
            falloff_offset_x: falloff.offset.x,
            falloff_offset_y: falloff.offset.y,
            falloff_offset_z: falloff.offset.z,
            falloff_twist: falloff.twist.to_radians(),
            falloff_sample: index_of(&FalloffSample::ALL, &falloff.sample),
            falloff_spacing: index_of(&FalloffSpacing::ALL, &falloff.spacing),
            falloff: None,
            min_x: 0.,
            min_y: 0.,
            min_z: 0.,
            max_x: 0.,
            max_y: 0.,
            max_z: 0.,
        }
    }
}
impl Default for SphereOp {
    fn default() -> Self {
        Self::from(&SphereShape::default())
    }
}
impl TypedOp for SphereOp {
    /// 2: the reference's saved names (uvs, flip, uvCompensation, ...);
    /// version 1 names still read (Jason 2026-12-16).
    /// 3: Min and Max (lane 4); older values read them at their defaults.
    const VERSION: u32 = 3;
    fn upgrade(version: u32, values: &mut serde_json::Value) {
        fill_bounds(values, Self::default_bounds());
        // Version 1 saved Tessellated as 1 and Quad Ball as 2.
        if version < 2 {
            let swapped = match values["method"].as_u64() {
                Some(1) => 2,
                Some(2) => 1,
                _ => return,
            };
            values["method"] = swapped.into();
        }
    }
    fn run(&self, ctx: &OpContext) -> Result<Mesh> {
        let s = self.shape()?;
        let w = weigher(ctx.falloff)?;
        let mesh = typed(s.mesh_weighted(as_weight(&w))?, self.pol_type)?;
        generated(ctx, mesh, s.axis)
    }
}

// ---- Cylinder ----

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct CylinderOp {
    #[serde(rename = "cenX")]
    pub cen_x: f64,
    #[serde(rename = "cenY")]
    pub cen_y: f64,
    #[serde(rename = "cenZ")]
    pub cen_z: f64,
    /// Radii; the one along the axis is half the height.
    #[serde(rename = "sizeX")]
    pub size_x: f64,
    #[serde(rename = "sizeY")]
    pub size_y: f64,
    #[serde(rename = "sizeZ")]
    pub size_z: f64,
    /// Min and Max (lane 4): a side set away from its default places
    /// that side instead of Position and Size (see [`placed`]); older
    /// scenes have none and read them at their defaults.
    #[serde(rename = "minX")]
    pub min_x: f64,
    #[serde(rename = "minY")]
    pub min_y: f64,
    #[serde(rename = "minZ")]
    pub min_z: f64,
    #[serde(rename = "maxX")]
    pub max_x: f64,
    #[serde(rename = "maxY")]
    pub max_y: f64,
    #[serde(rename = "maxZ")]
    pub max_z: f64,
    pub sides: u32,
    pub segments: u32,
    pub axis: u32,
    /// Polygon Type: 0 Face, 1 Subdivs, 2 Catmull-Clark (lane 4);
    /// older scenes have none: Face.
    #[serde(default)]
    pub pol_type: u32,
    /// Edge Weight on the end rims, as a fraction (1.0 = 100%); only
    /// subdivision polygons use it. Older scenes have none: 100%.
    #[serde(default = "full_weight")]
    pub edge_weight: f64,
    /// Index into `CylinderCap::ALL`.
    pub cap_top: u32,
    pub cap_bottom: u32,
    #[serde(rename = "uvs", alias = "makeUVs")]
    pub make_uvs: bool,
    /// Flip Plane, Distortion Compensation and Gaps (PR-02..04). Older
    /// scenes have none: off, off, 0.
    #[serde(rename = "flip", alias = "flipPlane", default)]
    pub flip_plane: bool,
    #[serde(rename = "uvCompensation", alias = "compensation", default)]
    pub compensation: bool,
    /// Fraction (0.1 = 10%), as the Cone's.
    #[serde(rename = "uvGaps", alias = "gaps", default)]
    pub gaps: f64,
    /// Bulge (PR-06): squarer or pointier rings.
    #[serde(default)]
    pub bulge: f64,
    /// What the op's falloff does (#15); see [`OpFalloff`].
    #[serde(rename = "falloffScale")]
    pub falloff_scale: f64,
    #[serde(rename = "falloffOffsetX")]
    pub falloff_offset_x: f64,
    #[serde(rename = "falloffOffsetY")]
    pub falloff_offset_y: f64,
    #[serde(rename = "falloffOffsetZ")]
    pub falloff_offset_z: f64,
    /// Radians.
    #[serde(rename = "falloffTwist")]
    pub falloff_twist: f64,
    /// 0 Spine, 1 Points.
    #[serde(rename = "falloffSample")]
    pub falloff_sample: u32,
    /// 0 Even, 1 Follow Falloff.
    #[serde(rename = "falloffSpacing")]
    pub falloff_spacing: u32,
    /// An old scene's own copy of the falloff layers (#15): read and
    /// ignored, never saved; its Tool Chain shapes the op now.
    #[serde(default, skip_serializing)]
    pub falloff: Option<serde_json::Value>,
}
impl CylinderOp {
    pub fn shape(&self) -> Result<CylinderShape> {
        Ok(CylinderShape {
            position: self.placed_position()?,
            radius: self.placed_size("Radius")?,
            sides: self.sides,
            segments: self.segments,
            axis: axis_of(self.axis)?,
            caps: [
                pick(&CylinderCap::ALL, self.cap_bottom, "Cap Bottom")?,
                pick(&CylinderCap::ALL, self.cap_top, "Cap Top")?,
            ],
            make_uvs: self.make_uvs,
            common: self.common()?,
            bulge: self.bulge,
            falloff: self.drive()?,
        })
    }
}
impl CylinderOp {
    /// This op from `s`, Min and Max still unset.
    fn plain(s: &CylinderShape) -> Self {
        let CylinderShape {
            position: p,
            radius: r,
            sides,
            segments,
            axis,
            caps: [bottom, top],
            make_uvs,
            falloff,
            common,
            bulge,
        } = *s;
        Self {
            cen_x: p.x,
            cen_y: p.y,
            cen_z: p.z,
            size_x: r.x,
            size_y: r.y,
            size_z: r.z,
            sides,
            segments,
            axis: axis as u32,
            pol_type: default_polygon(),
            edge_weight: full_weight(),
            cap_top: index_of(&CylinderCap::ALL, &top),
            cap_bottom: index_of(&CylinderCap::ALL, &bottom),
            make_uvs,
            flip_plane: common.flip_plane,
            compensation: common.uv_compensation,
            gaps: common.uv_gaps / 100.,
            bulge,
            falloff_scale: falloff.scale,
            falloff_offset_x: falloff.offset.x,
            falloff_offset_y: falloff.offset.y,
            falloff_offset_z: falloff.offset.z,
            falloff_twist: falloff.twist.to_radians(),
            falloff_sample: index_of(&FalloffSample::ALL, &falloff.sample),
            falloff_spacing: index_of(&FalloffSpacing::ALL, &falloff.spacing),
            falloff: None,
            min_x: 0.,
            min_y: 0.,
            min_z: 0.,
            max_x: 0.,
            max_y: 0.,
            max_z: 0.,
        }
    }
}
impl Default for CylinderOp {
    fn default() -> Self {
        Self::from(&CylinderShape::default())
    }
}
impl TypedOp for CylinderOp {
    /// 2: the reference's saved names (uvs, flip, uvCompensation, ...);
    /// version 1 names still read (Jason 2026-12-16).
    /// 3: Min and Max (lane 4); older values read them at their defaults.
    const VERSION: u32 = 3;
    fn upgrade(_version: u32, values: &mut serde_json::Value) {
        fill_bounds(values, Self::default_bounds());
    }
    fn run(&self, ctx: &OpContext) -> Result<Mesh> {
        let s = self.shape()?;
        let w = weigher(ctx.falloff)?;
        let mut mesh = typed(s.mesh_weighted(as_weight(&w))?, self.pol_type)?;
        if self.pol_type != 0 {
            crease_rims(&mut mesh, &s.mesh()?, s.axis, self.edge_weight)?;
        }
        generated(ctx, mesh, s.axis)
    }
    fn field_unavailable(key: &str, values: &serde_json::Value) -> Option<String> {
        edge_weight_unavailable(key, values)
    }
}

/// Cylinder Edge Weight (lane 4, measured 2026-12-16): only the outer
/// rims, the edges where a side polygon meets a cap polygon, get the
/// weight; cap-interior, side and middle-ring edges don't, and an end
/// without a cap has no rim. Found on `plain`, the cylinder before any
/// falloff (same points and polygons), so a falloff can't turn a cap.
fn crease_rims(mesh: &mut Mesh, plain: &Mesh, axis: usize, weight: f64) -> Result<()> {
    finite(&[weight], "Edge Weight")?;
    if !(0. ..=1.).contains(&weight) {
        return Err("Edge Weight must be 0% to 100%".into());
    }
    // A cap polygon faces straight along the axis; side polygons don't.
    let is_cap = |f: usize| plain.normal(f)[axis].abs() > 1. - CAP_FACING;
    let mut sides_of: std::collections::HashMap<(u32, u32), [bool; 2]> =
        std::collections::HashMap::new();
    for (f, face) in plain.faces.iter().enumerate() {
        let slot = usize::from(is_cap(f));
        let n = face.vertices.len();
        for c in 0..n {
            let (a, b) = (face.vertices[c], face.vertices[(c + 1) % n]);
            sides_of.entry((a.min(b), a.max(b))).or_default()[slot] = true;
        }
    }
    let mut rims: Vec<(u32, u32)> = sides_of
        .into_iter()
        .filter(|(_, [side, cap])| *side && *cap)
        .map(|(e, _)| e)
        .collect();
    rims.sort_unstable();
    mesh.attributes
        .creases
        .extend(
            rims.into_iter()
                .map(|(a, b)| crate::MeshCrease { a, b, weight }),
        );
    Ok(())
}
/// How far from exactly along the axis a cap polygon's normal may be.
const CAP_FACING: f64 = 1e-9;

// ---- Cone ----

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct ConeOp {
    #[serde(rename = "cenX")]
    pub cen_x: f64,
    #[serde(rename = "cenY")]
    pub cen_y: f64,
    #[serde(rename = "cenZ")]
    pub cen_z: f64,
    /// Half extents: the base radii and half the height along the axis.
    #[serde(rename = "sizeX")]
    pub size_x: f64,
    #[serde(rename = "sizeY")]
    pub size_y: f64,
    #[serde(rename = "sizeZ")]
    pub size_z: f64,
    /// Min and Max (lane 4): a side set away from its default places
    /// that side instead of Position and Size (see [`placed`]); older
    /// scenes have none and read them at their defaults.
    #[serde(rename = "minX")]
    pub min_x: f64,
    #[serde(rename = "minY")]
    pub min_y: f64,
    #[serde(rename = "minZ")]
    pub min_z: f64,
    #[serde(rename = "maxX")]
    pub max_x: f64,
    #[serde(rename = "maxY")]
    pub max_y: f64,
    #[serde(rename = "maxZ")]
    pub max_z: f64,
    pub sides: u32,
    pub segments: u32,
    /// Polygon Type: 0 Face, 1 Subdivs, 2 Catmull-Clark.
    pub pol_type: u32,
    /// Index into Top/Bottom Cap's None, Single Polygon, Quad Grid, Radial.
    pub cap_top: u32,
    pub cap_bottom: u32,
    /// Fraction (1.0 = 100%).
    pub edge_weight: f64,
    pub axis: u32,
    #[serde(rename = "uvs", alias = "makeUVs")]
    pub make_uvs: bool,
    #[serde(rename = "uvCompensation", alias = "compensation")]
    pub compensation: bool,
    /// Fraction (0.07 = 7%).
    #[serde(rename = "uvGaps", alias = "gaps")]
    pub gaps: f64,
    /// The UV map to write; empty = the primitive map.
    #[serde(rename = "uvMap")]
    pub uv_map: String,
    /// Flip Plane (LO-02); older scenes have none: off.
    #[serde(rename = "flip", alias = "flipPlane", default)]
    pub flip_plane: bool,
    /// Bulge (LO-01); older scenes have none: 0, round.
    #[serde(default)]
    pub bulge: f64,
    /// What the op's falloff does (#35, as #15); see `op_falloff!`.
    #[serde(rename = "falloffScale")]
    pub falloff_scale: f64,
    #[serde(rename = "falloffOffsetX")]
    pub falloff_offset_x: f64,
    #[serde(rename = "falloffOffsetY")]
    pub falloff_offset_y: f64,
    #[serde(rename = "falloffOffsetZ")]
    pub falloff_offset_z: f64,
    /// Radians.
    #[serde(rename = "falloffTwist")]
    pub falloff_twist: f64,
    /// 0 Spine, 1 Points.
    #[serde(rename = "falloffSample")]
    pub falloff_sample: u32,
    /// 0 Even, 1 Follow Falloff.
    #[serde(rename = "falloffSpacing")]
    pub falloff_spacing: u32,
    /// An old scene's own copy of the falloff layers (#15): read and
    /// ignored, never saved; its Tool Chain shapes the op now.
    #[serde(default, skip_serializing)]
    pub falloff: Option<serde_json::Value>,
}
impl ConeOp {
    pub fn parameters(&self) -> Result<ConeParameters> {
        finite(
            &[self.edge_weight, self.gaps, self.bulge],
            "Edge Weight, Gaps and Bulge",
        )?;
        Ok(ConeParameters {
            falloff: self.drive()?,
            position: self.placed_position()?,
            size: self.placed_size("Size")?,
            axis: axis_of(self.axis)?,
            sides: self.sides,
            segments: self.segments,
            polygon: pick(&POLYGONS, self.pol_type, "Polygon Type")?,
            top_cap: pick(&CONE_CAPS, self.cap_top, "Top Cap")?,
            bottom_cap: pick(&CONE_CAPS, self.cap_bottom, "Bottom Cap")?,
            edge_weight: self.edge_weight * 100.,
            make_uvs: self.make_uvs,
            compensation: self.compensation,
            gaps: self.gaps * 100.,
            selected_uv_map: uv_map(&self.uv_map),
            flip_plane: self.flip_plane,
            bulge: self.bulge,
        })
    }
}
impl ConeOp {
    /// This op from `c`, Min and Max still unset.
    fn plain(c: &ConeParameters) -> Self {
        let ConeParameters {
            falloff,
            position: p,
            size: s,
            axis,
            sides,
            segments,
            polygon,
            top_cap,
            bottom_cap,
            edge_weight,
            make_uvs,
            compensation,
            gaps,
            selected_uv_map,
            flip_plane,
            bulge,
        } = c;
        Self {
            falloff_scale: falloff.scale,
            falloff_offset_x: falloff.offset.x,
            falloff_offset_y: falloff.offset.y,
            falloff_offset_z: falloff.offset.z,
            falloff_twist: falloff.twist.to_radians(),
            falloff_sample: index_of(&FalloffSample::ALL, &falloff.sample),
            falloff_spacing: index_of(&FalloffSpacing::ALL, &falloff.spacing),
            falloff: None,
            min_x: 0.,
            min_y: 0.,
            min_z: 0.,
            max_x: 0.,
            max_y: 0.,
            max_z: 0.,
            cen_x: p.x,
            cen_y: p.y,
            cen_z: p.z,
            size_x: s.x,
            size_y: s.y,
            size_z: s.z,
            sides: *sides,
            segments: *segments,
            pol_type: index_of(&POLYGONS, polygon),
            cap_top: index_of(&CONE_CAPS, top_cap),
            cap_bottom: index_of(&CONE_CAPS, bottom_cap),
            edge_weight: edge_weight / 100.,
            axis: *axis as u32,
            make_uvs: *make_uvs,
            compensation: *compensation,
            gaps: gaps / 100.,
            uv_map: selected_uv_map.clone().unwrap_or_default(),
            flip_plane: *flip_plane,
            bulge: *bulge,
        }
    }
}
impl Default for ConeOp {
    fn default() -> Self {
        Self::from(&ConeParameters::default())
    }
}
impl TypedOp for ConeOp {
    /// 2: the reference's saved names (uvs, flip, uvCompensation, ...);
    /// version 1 names still read (Jason 2026-12-16).
    /// 3: Min and Max (lane 4); older values read them at their defaults.
    const VERSION: u32 = 3;
    fn upgrade(_version: u32, values: &mut serde_json::Value) {
        fill_bounds(values, Self::default_bounds());
    }
    fn field_unavailable(key: &str, values: &serde_json::Value) -> Option<String> {
        edge_weight_unavailable(key, values)
    }
    fn run(&self, ctx: &OpContext) -> Result<Mesh> {
        let p = self.parameters()?;
        // #35: shaped by the op's own falloff copy, as the tool is by the
        // tool falloff.
        let w = weigher(ctx.falloff)?;
        let mesh = crate::primitive_shapes::shaped(
            crate::cone_geometry(&p)?,
            &p.falloff,
            p.position,
            p.axis,
            true,
            as_weight(&w),
        )?;
        generated(ctx, mesh, p.axis)
    }
}

// ---- Capsule ----

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct CapsuleOp {
    #[serde(rename = "cenX")]
    pub cen_x: f64,
    #[serde(rename = "cenY")]
    pub cen_y: f64,
    #[serde(rename = "cenZ")]
    pub cen_z: f64,
    /// Half the length along the axis and the radii across it.
    #[serde(rename = "sizeX")]
    pub size_x: f64,
    #[serde(rename = "sizeY")]
    pub size_y: f64,
    #[serde(rename = "sizeZ")]
    pub size_z: f64,
    /// Min and Max (lane 4): a side set away from its default places
    /// that side instead of Position and Size (see [`placed`]); older
    /// scenes have none and read them at their defaults.
    #[serde(rename = "minX")]
    pub min_x: f64,
    #[serde(rename = "minY")]
    pub min_y: f64,
    #[serde(rename = "minZ")]
    pub min_z: f64,
    #[serde(rename = "maxX")]
    pub max_x: f64,
    #[serde(rename = "maxY")]
    pub max_y: f64,
    #[serde(rename = "maxZ")]
    pub max_z: f64,
    pub sides: u32,
    pub segments: u32,
    #[serde(rename = "endsegments", alias = "endSegments")]
    pub end_segments: u32,
    /// Each rounded end's height, metres.
    #[serde(rename = "endsize", alias = "endSize")]
    pub end_size: f64,
    /// 0 Polar, 1 Quad Grid.
    pub ends: u32,
    pub bulge: f64,
    pub axis: u32,
    /// Polygon Type: 0 Face, 1 Subdivs, 2 Catmull-Clark (lane 4);
    /// older scenes have none: Face.
    #[serde(default)]
    pub pol_type: u32,
    #[serde(rename = "uvs", alias = "makeUVs")]
    pub make_uvs: bool,
    /// Flip Plane, Distortion Compensation and Gaps (PR-02..04). Older
    /// scenes have none: off, off, 0.
    #[serde(rename = "flip", alias = "flipPlane", default)]
    pub flip_plane: bool,
    #[serde(rename = "uvCompensation", alias = "compensation", default)]
    pub compensation: bool,
    /// Fraction (0.1 = 10%), as the Cone's.
    #[serde(rename = "uvGaps", alias = "gaps", default)]
    pub gaps: f64,
    /// What the op's falloff does (#35, as #15); see `op_falloff!`.
    #[serde(rename = "falloffScale")]
    pub falloff_scale: f64,
    #[serde(rename = "falloffOffsetX")]
    pub falloff_offset_x: f64,
    #[serde(rename = "falloffOffsetY")]
    pub falloff_offset_y: f64,
    #[serde(rename = "falloffOffsetZ")]
    pub falloff_offset_z: f64,
    /// Radians.
    #[serde(rename = "falloffTwist")]
    pub falloff_twist: f64,
    /// 0 Spine, 1 Points.
    #[serde(rename = "falloffSample")]
    pub falloff_sample: u32,
    /// 0 Even, 1 Follow Falloff.
    #[serde(rename = "falloffSpacing")]
    pub falloff_spacing: u32,
    /// An old scene's own copy of the falloff layers (#15): read and
    /// ignored, never saved; its Tool Chain shapes the op now.
    #[serde(default, skip_serializing)]
    pub falloff: Option<serde_json::Value>,
}
impl CapsuleOp {
    pub fn parameters(&self) -> Result<CapsuleParameters> {
        finite(&[self.end_size, self.bulge], "End Size and Bulge")?;
        Ok(CapsuleParameters {
            falloff: self.drive()?,
            position: self.placed_position()?,
            radius: self.placed_size("Radius")?,
            sides: self.sides,
            segments: self.segments,
            end_segments: self.end_segments,
            end_size: self.end_size,
            ends: pick(&CAPSULE_ENDS, self.ends, "Ends")?,
            bulge: self.bulge,
            axis: axis_of(self.axis)?,
            make_uvs: self.make_uvs,
            common: self.common()?,
        }
        .normalized())
    }
}
impl CapsuleOp {
    /// This op from `c`, Min and Max still unset.
    fn plain(c: &CapsuleParameters) -> Self {
        let CapsuleParameters {
            falloff,
            position: p,
            radius: r,
            sides,
            segments,
            end_segments,
            end_size,
            ends,
            bulge,
            axis,
            make_uvs,
            common,
        } = *c;
        Self {
            falloff_scale: falloff.scale,
            falloff_offset_x: falloff.offset.x,
            falloff_offset_y: falloff.offset.y,
            falloff_offset_z: falloff.offset.z,
            falloff_twist: falloff.twist.to_radians(),
            falloff_sample: index_of(&FalloffSample::ALL, &falloff.sample),
            falloff_spacing: index_of(&FalloffSpacing::ALL, &falloff.spacing),
            falloff: None,
            min_x: 0.,
            min_y: 0.,
            min_z: 0.,
            max_x: 0.,
            max_y: 0.,
            max_z: 0.,
            cen_x: p.x,
            cen_y: p.y,
            cen_z: p.z,
            size_x: r.x,
            size_y: r.y,
            size_z: r.z,
            sides,
            segments,
            end_segments,
            end_size,
            ends: index_of(&CAPSULE_ENDS, &ends),
            bulge,
            axis: axis as u32,
            pol_type: default_polygon(),
            make_uvs,
            flip_plane: common.flip_plane,
            compensation: common.uv_compensation,
            gaps: common.uv_gaps / 100.,
        }
    }
}
impl Default for CapsuleOp {
    fn default() -> Self {
        Self::from(&CapsuleParameters::default())
    }
}
impl TypedOp for CapsuleOp {
    /// 2: the reference's saved names (uvs, flip, uvCompensation, ...);
    /// version 1 names still read (Jason 2026-12-16).
    /// 3: Min and Max (lane 4); older values read them at their defaults.
    const VERSION: u32 = 3;
    fn upgrade(_version: u32, values: &mut serde_json::Value) {
        fill_bounds(values, Self::default_bounds());
    }
    fn run(&self, ctx: &OpContext) -> Result<Mesh> {
        let p = self.parameters()?;
        // #35: shaped by the op's own falloff copy, as the tool is by the
        // tool falloff.
        let w = weigher(ctx.falloff)?;
        let mesh = crate::primitive_shapes::shaped(
            crate::capsule_mesh(&p)?,
            &p.falloff,
            p.position,
            p.axis,
            false,
            as_weight(&w),
        )?;
        generated(ctx, typed(mesh, self.pol_type)?, p.axis)
    }
}

// ---- Torus ----

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct TorusOp {
    #[serde(rename = "cenX")]
    pub cen_x: f64,
    #[serde(rename = "cenY")]
    pub cen_y: f64,
    #[serde(rename = "cenZ")]
    pub cen_z: f64,
    pub sides: u32,
    pub segments: u32,
    /// Ring Radius, Cross Section and Height: the stored sizes (NPR-TOR-03).
    pub ring_radius: f64,
    #[serde(rename = "xSection", alias = "crossSection")]
    pub cross_section: f64,
    pub height: f64,
    pub bulge_top: f64,
    pub bulge_side: f64,
    pub axis: u32,
    /// Polygon Type: 0 Face, 1 Subdivs, 2 Catmull-Clark (lane 4);
    /// older scenes have none: Face.
    #[serde(default)]
    pub pol_type: u32,
    #[serde(rename = "uvs", alias = "makeUVs")]
    pub make_uvs: bool,
    /// Flip Plane, Distortion Compensation and Gaps (PR-02..04). Older
    /// scenes have none: off, off, 0.
    #[serde(rename = "flip", alias = "flipPlane", default)]
    pub flip_plane: bool,
    #[serde(rename = "uvCompensation", alias = "compensation", default)]
    pub compensation: bool,
    /// Fraction (0.1 = 10%), as the Cone's.
    #[serde(rename = "uvGaps", alias = "gaps", default)]
    pub gaps: f64,
    /// What the op's falloff does (#35, as #15); see `op_falloff!`.
    #[serde(rename = "falloffScale")]
    pub falloff_scale: f64,
    #[serde(rename = "falloffOffsetX")]
    pub falloff_offset_x: f64,
    #[serde(rename = "falloffOffsetY")]
    pub falloff_offset_y: f64,
    #[serde(rename = "falloffOffsetZ")]
    pub falloff_offset_z: f64,
    /// Radians.
    #[serde(rename = "falloffTwist")]
    pub falloff_twist: f64,
    /// 0 Spine, 1 Points.
    #[serde(rename = "falloffSample")]
    pub falloff_sample: u32,
    /// 0 Even, 1 Follow Falloff.
    #[serde(rename = "falloffSpacing")]
    pub falloff_spacing: u32,
    /// An old scene's own copy of the falloff layers (#15): read and
    /// ignored, never saved; its Tool Chain shapes the op now.
    #[serde(default, skip_serializing)]
    pub falloff: Option<serde_json::Value>,
}
impl TorusOp {
    pub fn parameters(&self) -> Result<TorusParameters> {
        finite(
            &[
                self.ring_radius,
                self.cross_section,
                self.height,
                self.bulge_top,
                self.bulge_side,
            ],
            "Torus sizes and Bulge",
        )?;
        Ok(TorusParameters {
            falloff: self.drive()?,
            position: vec3(self.cen_x, self.cen_y, self.cen_z, "Position")?,
            sides: self.sides,
            segments: self.segments,
            ring_radius: self.ring_radius,
            cross_section: self.cross_section,
            height: self.height,
            bulge_top: self.bulge_top,
            bulge_side: self.bulge_side,
            axis: axis_of(self.axis)?,
            make_uvs: self.make_uvs,
            common: self.common()?,
        }
        .normalized())
    }
}
impl From<&TorusParameters> for TorusOp {
    fn from(t: &TorusParameters) -> Self {
        let TorusParameters {
            falloff,
            position: p,
            sides,
            segments,
            ring_radius,
            cross_section,
            height,
            bulge_top,
            bulge_side,
            axis,
            make_uvs,
            common,
        } = *t;
        Self {
            falloff_scale: falloff.scale,
            falloff_offset_x: falloff.offset.x,
            falloff_offset_y: falloff.offset.y,
            falloff_offset_z: falloff.offset.z,
            falloff_twist: falloff.twist.to_radians(),
            falloff_sample: index_of(&FalloffSample::ALL, &falloff.sample),
            falloff_spacing: index_of(&FalloffSpacing::ALL, &falloff.spacing),
            falloff: None,
            cen_x: p.x,
            cen_y: p.y,
            cen_z: p.z,
            sides,
            segments,
            ring_radius,
            cross_section,
            height,
            bulge_top,
            bulge_side,
            axis: axis as u32,
            pol_type: default_polygon(),
            make_uvs,
            flip_plane: common.flip_plane,
            compensation: common.uv_compensation,
            gaps: common.uv_gaps / 100.,
        }
    }
}
impl Default for TorusOp {
    fn default() -> Self {
        Self::from(&TorusParameters::default())
    }
}
impl TypedOp for TorusOp {
    /// 2: the reference's saved names (uvs, flip, uvCompensation, ...);
    /// version 1 names still read (Jason 2026-12-16).
    const VERSION: u32 = 2;
    fn run(&self, ctx: &OpContext) -> Result<Mesh> {
        let p = self.parameters()?;
        // #35: shaped by the op's own falloff copy, as the tool is by the
        // tool falloff.
        let w = weigher(ctx.falloff)?;
        let mesh = crate::primitive_shapes::shaped(
            crate::torus_mesh(&p)?,
            &p.falloff,
            p.position,
            p.axis,
            false,
            as_weight(&w),
        )?;
        generated(ctx, typed(mesh, self.pol_type)?, p.axis)
    }
}

// ---- Ellipsoid ----

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct EllipsoidOp {
    #[serde(rename = "cenX")]
    pub cen_x: f64,
    #[serde(rename = "cenY")]
    pub cen_y: f64,
    #[serde(rename = "cenZ")]
    pub cen_z: f64,
    #[serde(rename = "sizeX")]
    pub size_x: f64,
    #[serde(rename = "sizeY")]
    pub size_y: f64,
    #[serde(rename = "sizeZ")]
    pub size_z: f64,
    /// Min and Max (lane 4): a side set away from its default places
    /// that side instead of Position and Size (see [`placed`]); older
    /// scenes have none and read them at their defaults.
    #[serde(rename = "minX")]
    pub min_x: f64,
    #[serde(rename = "minY")]
    pub min_y: f64,
    #[serde(rename = "minZ")]
    pub min_z: f64,
    #[serde(rename = "maxX")]
    pub max_x: f64,
    #[serde(rename = "maxY")]
    pub max_y: f64,
    #[serde(rename = "maxZ")]
    pub max_z: f64,
    pub sides: u32,
    pub segments: u32,
    /// Polygon Type: 0 Face, 1 Subdivs, 2 Catmull-Clark.
    pub pol_type: u32,
    pub bulge_top: f64,
    pub bulge_side: f64,
    pub axis: u32,
    #[serde(rename = "uvs", alias = "makeUVs")]
    pub make_uvs: bool,
    #[serde(rename = "uvCompensation", alias = "compensation")]
    pub compensation: bool,
    /// Fraction (0.07 = 7%).
    #[serde(rename = "uvGaps", alias = "gaps")]
    pub gaps: f64,
    #[serde(rename = "uvMap")]
    pub uv_map: String,
    /// Flip Plane (LO-02); older scenes have none: off.
    #[serde(rename = "flip", alias = "flipPlane", default)]
    pub flip_plane: bool,
    /// Hole Size (LO-03); older scenes have none: the reset value 2.
    #[serde(rename = "hole", alias = "holeSize", default = "default_hole_size")]
    pub hole_size: f64,
    /// What the op's falloff does (#35, as #15); see `op_falloff!`.
    #[serde(rename = "falloffScale")]
    pub falloff_scale: f64,
    #[serde(rename = "falloffOffsetX")]
    pub falloff_offset_x: f64,
    #[serde(rename = "falloffOffsetY")]
    pub falloff_offset_y: f64,
    #[serde(rename = "falloffOffsetZ")]
    pub falloff_offset_z: f64,
    /// Radians.
    #[serde(rename = "falloffTwist")]
    pub falloff_twist: f64,
    /// 0 Spine, 1 Points.
    #[serde(rename = "falloffSample")]
    pub falloff_sample: u32,
    /// 0 Even, 1 Follow Falloff.
    #[serde(rename = "falloffSpacing")]
    pub falloff_spacing: u32,
    /// An old scene's own copy of the falloff layers (#15): read and
    /// ignored, never saved; its Tool Chain shapes the op now.
    #[serde(default, skip_serializing)]
    pub falloff: Option<serde_json::Value>,
}
impl EllipsoidOp {
    pub fn parameters(&self) -> Result<EllipsoidParameters> {
        finite(
            &[self.bulge_top, self.bulge_side, self.gaps, self.hole_size],
            "Bulge, Gaps and Hole Size",
        )?;
        Ok(EllipsoidParameters {
            falloff: self.drive()?,
            position: self.placed_position()?,
            radius: self.placed_size("Radius")?,
            sides: self.sides,
            segments: self.segments,
            polygon: pick(&POLYGONS, self.pol_type, "Polygon Type")?,
            bulge_top: self.bulge_top,
            bulge_side: self.bulge_side,
            axis: axis_of(self.axis)?,
            make_uvs: self.make_uvs,
            compensation: self.compensation,
            gaps: self.gaps * 100.,
            selected_uv_map: uv_map(&self.uv_map),
            symmetry_axis: None,
            flip_plane: self.flip_plane,
            hole_size: self.hole_size,
        }
        .normalized())
    }
}
impl EllipsoidOp {
    /// This op from `e`, Min and Max still unset.
    fn plain(e: &EllipsoidParameters) -> Self {
        let EllipsoidParameters {
            falloff,
            position: p,
            radius: r,
            sides,
            segments,
            polygon,
            bulge_top,
            bulge_side,
            axis,
            make_uvs,
            compensation,
            gaps,
            selected_uv_map,
            // The tool's Numeric Symmetry: the op stack has its own
            // Symmetrize op instead.
            symmetry_axis: _,
            flip_plane,
            hole_size,
        } = e;
        Self {
            falloff_scale: falloff.scale,
            falloff_offset_x: falloff.offset.x,
            falloff_offset_y: falloff.offset.y,
            falloff_offset_z: falloff.offset.z,
            falloff_twist: falloff.twist.to_radians(),
            falloff_sample: index_of(&FalloffSample::ALL, &falloff.sample),
            falloff_spacing: index_of(&FalloffSpacing::ALL, &falloff.spacing),
            falloff: None,
            min_x: 0.,
            min_y: 0.,
            min_z: 0.,
            max_x: 0.,
            max_y: 0.,
            max_z: 0.,
            cen_x: p.x,
            cen_y: p.y,
            cen_z: p.z,
            size_x: r.x,
            size_y: r.y,
            size_z: r.z,
            sides: *sides,
            segments: *segments,
            pol_type: index_of(&POLYGONS, polygon),
            bulge_top: *bulge_top,
            bulge_side: *bulge_side,
            axis: *axis as u32,
            make_uvs: *make_uvs,
            compensation: *compensation,
            gaps: gaps / 100.,
            uv_map: selected_uv_map.clone().unwrap_or_default(),
            flip_plane: *flip_plane,
            hole_size: *hole_size,
        }
    }
}
fn default_hole_size() -> f64 {
    crate::ellipsoid::DEFAULT_HOLE_SIZE
}
impl Default for EllipsoidOp {
    fn default() -> Self {
        Self::from(&EllipsoidParameters::default())
    }
}
impl TypedOp for EllipsoidOp {
    /// 2: the reference's saved names (uvs, flip, uvCompensation, ...);
    /// version 1 names still read (Jason 2026-12-16).
    /// 3: Min and Max (lane 4); older values read them at their defaults.
    const VERSION: u32 = 3;
    fn upgrade(_version: u32, values: &mut serde_json::Value) {
        fill_bounds(values, Self::default_bounds());
    }
    fn run(&self, ctx: &OpContext) -> Result<Mesh> {
        let p = self.parameters()?;
        // #35: shaped by the op's own falloff copy, as the tool is by the
        // tool falloff.
        let w = weigher(ctx.falloff)?;
        let mesh = crate::primitive_shapes::shaped(
            crate::ellipsoid_geometry(&p)?,
            &p.falloff,
            p.position,
            p.axis,
            false,
            as_weight(&w),
        )?;
        generated(ctx, mesh, p.axis)
    }
}

// ---- Teapot ----

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct TeapotOp {
    #[serde(rename = "cenX")]
    pub cen_x: f64,
    #[serde(rename = "cenY")]
    pub cen_y: f64,
    #[serde(rename = "cenZ")]
    pub cen_z: f64,
    /// The longest side, spout tip to handle.
    pub size: f64,
    pub axis: u32,
    #[serde(rename = "uvs", alias = "makeUVs")]
    pub make_uvs: bool,
}
impl TeapotOp {
    pub fn parameters(&self) -> Result<TeapotParameters> {
        finite(&[self.size], "Size")?;
        Ok(TeapotParameters {
            position: vec3(self.cen_x, self.cen_y, self.cen_z, "Position")?,
            size: self.size,
            axis: axis_of(self.axis)?,
            make_uvs: self.make_uvs,
        })
    }
}
impl From<&TeapotParameters> for TeapotOp {
    fn from(t: &TeapotParameters) -> Self {
        let TeapotParameters {
            position: p,
            size,
            axis,
            make_uvs,
        } = *t;
        Self {
            cen_x: p.x,
            cen_y: p.y,
            cen_z: p.z,
            size,
            axis: axis as u32,
            make_uvs,
        }
    }
}
impl Default for TeapotOp {
    fn default() -> Self {
        Self::from(&TeapotParameters::default())
    }
}
impl TypedOp for TeapotOp {
    /// 2: the reference's saved names (uvs, flip, uvCompensation, ...);
    /// version 1 names still read (Jason 2026-12-16).
    const VERSION: u32 = 2;
    fn run(&self, ctx: &OpContext) -> Result<Mesh> {
        let p = self.parameters()?;
        generated(ctx, crate::teapot::teapot_geometry(&p)?, p.axis)
    }
}

// ---- the table entries ----

const PRIMITIVE_GROUPS: &[(&str, &str)] = &[
    ("all", "All"),
    ("caps", "Caps"),
    ("capA", "Top"),
    ("capB", "Bottom"),
    ("sides", "Sides"),
];
const BIG: u32 = 100_000;

fn position() -> [Field; 3] {
    xyz("cen", "Position", FieldKind::Distance)
}
fn size(label: &'static str) -> [Field; 3] {
    xyz("size", label, FieldKind::Distance)
}
fn axis() -> Field {
    choice("axis", "Axis", &["X", "Y", "Z"])
}
fn make_uvs() -> Field {
    check("uvs", "Make UVs")
}
fn number(key: &'static str, label: &'static str) -> Field {
    Field::new(key, label, FieldKind::Number)
}
fn polygon_type() -> Field {
    choice(
        "polType",
        "Polygon Type",
        &["Face", "Subdivs", "Catmull-Clark"],
    )
}
/// Min and Max (lane 4), after the tool's order (they follow its
/// Handle Mode there).
fn bounds_rows() -> [Field; 6] {
    let [a, b, c] = xyz("min", "Min", FieldKind::Distance);
    let [d, e, f] = xyz("max", "Max", FieldKind::Distance);
    [a, b, c, d, e, f]
}
/// The Falloff rows (#15): what the op's own falloff copy drives.
fn falloff_fields() -> Vec<Field> {
    let mut f = vec![Field::new(
        "falloffScale",
        "Falloff Scale",
        FieldKind::Percent,
    )];
    f.extend(xyz("falloffOffset", "Falloff Offset", FieldKind::Distance));
    f.extend([
        Field::new("falloffTwist", "Falloff Twist", FieldKind::Angle),
        choice("falloffSample", "Sample At", &["Spine", "Points"]),
        choice("falloffSpacing", "Spacing", &["Even", "Follow Falloff"]),
    ]);
    f
}
/// The Cone's and Ellipsoid's UV rows.
fn uv_rows() -> [Field; 4] {
    [
        make_uvs(),
        check("uvCompensation", "Distortion Compensation"),
        Field::new("uvGaps", "Gaps", FieldKind::Percent),
        Field::new("uvMap", "UV Map", FieldKind::Text),
    ]
}

/// The Cube, Sphere, Cylinder, Capsule and Torus rows after Make UVs
/// (PR-02..04).
fn common_rows() -> [Field; 3] {
    [
        check("uvCompensation", "Distortion Compensation"),
        Field::new("uvGaps", "Gaps", FieldKind::Percent),
        check("flip", "Flip Plane"),
    ]
}

/// The primitive ops, in Add Operator order (the Create tab's order), with
/// their tools' rows in the tools' order.
pub(crate) fn entries() -> Vec<Arc<dyn OpDef>> {
    const FOLDER: &str = "Create/Primitives";
    let cylinder_caps: Vec<&'static str> = CylinderCap::ALL.iter().map(|c| c.label()).collect();
    let cone_caps = ["None", "Single Polygon", "Quad Grid", "Radial"];

    let mut cube = position().to_vec();
    cube.extend(size("Size"));
    cube.extend(xyz(
        "segments",
        "Segments",
        FieldKind::Count { min: 1, max: BIG },
    ));
    cube.extend([
        Field::new("radius", "Radius", FieldKind::Distance),
        count(
            "segmentsR",
            "Radius Segments",
            1,
            CubeRounding::MAX_SEGMENTS,
        ),
        check("sharp", "Sharp"),
        number("bulge", "Bulge"),
        axis(),
        check("patch", "Patch"),
        make_uvs(),
    ]);
    cube.extend(common_rows());
    cube.extend(bounds_rows());
    cube.extend(falloff_fields());

    let mut sphere = position().to_vec();
    sphere.extend(size("Radius"));
    sphere.extend([
        count("sides", "Sides", 3, BIG),
        count("segments", "Segments", 2, BIG),
        choice(
            "method",
            "Sphere Mode",
            &["Globe", "Quad Ball", "Tessellated"],
        ),
        count("order", "Subdivision Level", 0, 6),
        polygon_type(),
        axis(),
        make_uvs(),
    ]);
    sphere.extend(common_rows());
    sphere.extend(bounds_rows());
    sphere.extend(falloff_fields());

    let mut cylinder = position().to_vec();
    cylinder.extend(size("Radius"));
    cylinder.extend([
        count("sides", "Sides", 3, BIG),
        count("segments", "Segments", 1, BIG),
        polygon_type(),
        choice("capTop", "Cap Top", &cylinder_caps),
        choice("capBottom", "Cap Bottom", &cylinder_caps),
        Field::new("edgeWeight", "Edge Weight", FieldKind::Percent),
        number("bulge", "Bulge"),
        axis(),
        make_uvs(),
    ]);
    cylinder.extend(common_rows());
    cylinder.extend(bounds_rows());
    cylinder.extend(falloff_fields());

    let mut cone = position().to_vec();
    cone.extend(size("Size"));
    cone.extend([
        count("sides", "Sides", 3, 4096),
        count("segments", "Segments", 1, BIG),
        polygon_type(),
        choice("capTop", "Top Cap", &cone_caps),
        choice("capBottom", "Bottom Cap", &cone_caps),
        Field::new("edgeWeight", "Edge Weight", FieldKind::Percent),
        number("bulge", "Bulge"),
        axis(),
    ]);
    cone.extend(uv_rows());
    cone.push(check("flip", "Flip Plane"));
    cone.extend(bounds_rows());
    cone.extend(falloff_fields());

    let mut capsule = position().to_vec();
    capsule.extend(size("Radius"));
    capsule.extend([
        count("sides", "Sides", 3, BIG),
        count("segments", "Segments", 1, BIG),
        count("endsegments", "End Segments", 1, BIG),
        Field::new("endsize", "End Size", FieldKind::Distance),
        polygon_type(),
        choice("ends", "Ends", &["Polar", "Quad Grid"]),
        number("bulge", "Bulge"),
        axis(),
        make_uvs(),
    ]);
    capsule.extend(common_rows());
    capsule.extend(bounds_rows());
    capsule.extend(falloff_fields());

    let mut torus = position().to_vec();
    torus.extend([
        count("sides", "Sides", 3, BIG),
        count("segments", "Segments", 3, BIG),
        polygon_type(),
        Field::new("ringRadius", "Ring Radius", FieldKind::Distance),
        Field::new("xSection", "Cross Section", FieldKind::Distance),
        Field::new("height", "Height", FieldKind::Distance),
        number("bulgeTop", "Bulge Top"),
        number("bulgeSide", "Bulge Side"),
        axis(),
        make_uvs(),
    ]);
    torus.extend(common_rows());
    torus.extend(falloff_fields());

    let mut ellipsoid = position().to_vec();
    ellipsoid.extend(size("Radius"));
    ellipsoid.extend([
        count("sides", "Sides", 3, BIG),
        count("segments", "Segments", 2, BIG),
        polygon_type(),
        number("bulgeTop", "Bulge Top"),
        number("bulgeSide", "Bulge Side"),
        axis(),
    ]);
    ellipsoid.extend(uv_rows());
    ellipsoid.extend([check("flip", "Flip Plane"), number("hole", "Hole Size")]);
    ellipsoid.extend(bounds_rows());
    ellipsoid.extend(falloff_fields());

    let mut teapot = position().to_vec();
    teapot.extend([
        Field::new("size", "Size", FieldKind::Distance),
        axis(),
        make_uvs(),
    ]);

    fn entry<T: TypedOp>(
        id: &'static str,
        label: &'static str,
        fields: Vec<Field>,
    ) -> Arc<dyn OpDef> {
        Arc::new(Typed::<T>::new(id, label, FOLDER, false, fields).with_groups(PRIMITIVE_GROUPS))
    }
    vec![
        entry::<CubeOp>("prim.cube.item", "Cube", cube),
        entry::<SphereOp>("prim.sphere.item", "Sphere", sphere),
        entry::<EllipsoidOp>("prim.ellipsoid.item", "Ellipsoid", ellipsoid),
        entry::<ConeOp>("prim.cone.item", "Cone", cone),
        entry::<TorusOp>("prim.toroid.item", "Torus", torus),
        entry::<CylinderOp>("prim.cylinder.item", "Cylinder", cylinder),
        entry::<CapsuleOp>("prim.capsule.item", "Capsule", capsule),
        entry::<TeapotOp>("prim.teapot.item", "Teapot", teapot),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::meshop_types::op_def;

    fn run(id: &str, values: serde_json::Value) -> Result<Mesh> {
        let def = op_def(id).expect("op type");
        let ctx = OpContext {
            input: &Mesh::default(),
            op: 1,
            selection: None,
            element: Default::default(),
            links: &[],
            time: Default::default(),
            notes: Default::default(),
            falloff: None,
            reads: &[],
        };
        def.run(&ctx, &values)
    }
    fn with(id: &str, changes: serde_json::Value) -> serde_json::Value {
        let mut v = op_def(id).unwrap().defaults();
        for (k, x) in changes.as_object().unwrap() {
            assert!(v.get(k).is_some(), "{id} has no value {k}");
            v[k] = x.clone();
        }
        v
    }
    /// Points and polygons, without the op's group tags.
    fn same(a: &Mesh, b: &Mesh) {
        assert_eq!(a.vertices, b.vertices);
        assert_eq!(a.faces.len(), b.faces.len());
        for (x, y) in a.faces.iter().zip(b.faces.iter()) {
            assert_eq!(x.vertices, y.vertices);
        }
        assert_eq!(a.uv_maps, b.uv_maps);
    }

    const IDS: [&str; 8] = [
        "prim.cube.item",
        "prim.sphere.item",
        "prim.ellipsoid.item",
        "prim.cone.item",
        "prim.toroid.item",
        "prim.cylinder.item",
        "prim.capsule.item",
        "prim.teapot.item",
    ];

    #[test]
    fn every_primitive_op_value_has_a_form_field_and_reads_back() {
        for id in IDS {
            let def = op_def(id).unwrap();
            let defaults = def.defaults();
            let keys: Vec<&String> = defaults.as_object().unwrap().keys().collect();
            for k in &keys {
                assert!(
                    def.fields().iter().any(|f| f.key == k.as_str()),
                    "{id}: {k} has no field"
                );
            }
            assert_eq!(
                def.fields().len(),
                keys.len(),
                "{id}: a field with no value"
            );
            assert_eq!(def.read(1, &defaults).unwrap(), defaults);
            assert!(
                !run(id, defaults).unwrap().faces.is_empty(),
                "{id} makes polygons"
            );
        }
    }

    #[test]
    fn ops_and_tools_build_the_same_mesh_for_every_option() {
        // Sphere: Tessellated, along X, no UVs, as the tool builds it.
        let shape = SphereShape {
            axis: 0,
            level: Some(2),
            make_uvs: false,
            radius: DVec3::new(0.5, 1., 0.25),
            ..Default::default()
        };
        let op = run(
            "prim.sphere.item",
            serde_json::to_value(SphereOp::from(&shape)).unwrap(),
        )
        .unwrap();
        same(&op, &shape.mesh().unwrap());

        let shape = CylinderShape {
            axis: 2,
            caps: [CylinderCap::Radial, CylinderCap::None],
            segments: 3,
            ..Default::default()
        };
        let op = run(
            "prim.cylinder.item",
            with(
                "prim.cylinder.item",
                serde_json::json!({
                    "axis": 2, "capTop": 0, "capBottom": 3, "segments": 3
                }),
            ),
        )
        .unwrap();
        same(&op, &shape.mesh().unwrap());

        let shape = CubeShape {
            segments: [2, 3, 1],
            make_uvs: true,
            ..Default::default()
        };
        let op = run(
            "prim.cube.item",
            with(
                "prim.cube.item",
                serde_json::json!({"segmentsX": 2, "segmentsY": 3}),
            ),
        )
        .unwrap();
        same(&op, &shape.mesh().unwrap());

        let cone = ConeParameters {
            bottom_cap: ConeCap::QuadGrid,
            sides: 8,
            segments: 2,
            axis: 0,
            ..Default::default()
        };
        let op = run(
            "prim.cone.item",
            serde_json::to_value(ConeOp::from(&cone)).unwrap(),
        )
        .unwrap();
        same(&op, &crate::cone_geometry(&cone).unwrap());

        let torus = TorusParameters {
            bulge_top: 0.3,
            axis: 2,
            ..Default::default()
        };
        let op = run(
            "prim.toroid.item",
            serde_json::to_value(TorusOp::from(&torus)).unwrap(),
        )
        .unwrap();
        same(&op, &crate::torus_geometry(&torus.normalized()).unwrap());
    }

    #[test]
    fn values_round_trip_through_the_tool_parameters() {
        let cone = ConeParameters {
            edge_weight: 50.,
            gaps: 25.,
            selected_uv_map: Some("Second".into()),
            ..Default::default()
        };
        assert_eq!(ConeOp::from(&cone).parameters().unwrap(), cone);
        let e = EllipsoidParameters {
            gaps: 12.5,
            polygon: PolygonRepresentation::CatmullClark,
            ..Default::default()
        };
        assert_eq!(EllipsoidOp::from(&e).parameters().unwrap(), e.normalized());
        let s = SphereShape {
            level: Some(3),
            ..Default::default()
        };
        assert_eq!(SphereOp::from(&s).shape().unwrap(), s);
        let s = SphereShape {
            level: Some(2),
            quad_ball: true,
            ..Default::default()
        };
        assert_eq!(SphereOp::from(&s).shape().unwrap(), s);
        let c = CubeShape {
            rounding: CubeRounding {
                radius: 0.1,
                segments: 2,
                sharp: false,
                bulge: 0.3,
            },
            axis: 0,
            ..Default::default()
        };
        assert_eq!(CubeOp::from(&c).shape().unwrap(), c);
    }

    /// A Cube op saved before rounding existed still loads, as a plain
    /// box with the starting rounding values.
    #[test]
    fn cube_ops_without_rounding_still_load() {
        let mut values = serde_json::to_value(CubeOp::default()).unwrap();
        let map = values.as_object_mut().unwrap();
        for key in ["radius", "segmentsR", "sharp", "bulge"] {
            assert!(map.remove(key).is_some(), "{key}");
        }
        let op: CubeOp = serde_json::from_value(values).unwrap();
        assert_eq!(op.shape().unwrap().rounding, CubeRounding::default());
    }

    #[test]
    fn rounded_cube_and_quad_ball_ops_match_their_tools() {
        let shape = CubeShape {
            rounding: CubeRounding {
                radius: 0.15,
                ..Default::default()
            },
            segments: [2, 1, 3],
            axis: 2,
            ..Default::default()
        };
        let op = run(
            "prim.cube.item",
            serde_json::to_value(CubeOp::from(&shape)).unwrap(),
        )
        .unwrap();
        same(&op, &shape.mesh().unwrap());
        let shape = SphereShape {
            level: Some(3),
            quad_ball: true,
            ..Default::default()
        };
        let op = run(
            "prim.sphere.item",
            serde_json::to_value(SphereOp::from(&shape)).unwrap(),
        )
        .unwrap();
        same(&op, &shape.mesh().unwrap());
    }

    #[test]
    fn out_of_range_choices_are_refused_not_panics() {
        for (id, key) in [
            ("prim.sphere.item", "method"),
            ("prim.cylinder.item", "capTop"),
            ("prim.cone.item", "polType"),
            ("prim.capsule.item", "ends"),
            ("prim.teapot.item", "axis"),
        ] {
            assert!(
                run(id, with(id, serde_json::json!({ key: 9 }))).is_err(),
                "{id} {key}"
            );
        }
        assert!(
            run(
                "prim.cube.item",
                with("prim.cube.item", serde_json::json!({"segmentsX": 0}))
            )
            .is_err()
        );
    }

    #[test]
    fn caps_groups_follow_the_axis() {
        let values = with("prim.cylinder.item", serde_json::json!({"axis": 0}));
        let mesh = run("prim.cylinder.item", values).unwrap();
        let top = mesh
            .attributes
            .polygon_sets
            .get(&crate::meshop_selection::group_set(1, "capA"))
            .unwrap();
        assert_eq!(top.len(), 1, "one Single Polygon cap facing +X");
    }

    /// PR-02..06: the new rows reach the shapes, round-trip through the op
    /// and an older op without them loads with them off.
    #[test]
    fn parity_batch_4_rows_reach_the_shared_generators() {
        let common = PrimitiveCommon {
            flip_plane: true,
            uv_compensation: true,
            uv_gaps: 12.5,
        };
        let cube = CubeShape {
            patch: true,
            common,
            ..Default::default()
        };
        assert_eq!(CubeOp::from(&cube).shape().unwrap(), cube);
        let cylinder = CylinderShape {
            bulge: 0.75,
            common,
            ..Default::default()
        };
        assert_eq!(CylinderOp::from(&cylinder).shape().unwrap(), cylinder);
        let sphere = SphereShape {
            common,
            ..Default::default()
        };
        assert_eq!(SphereOp::from(&sphere).shape().unwrap(), sphere);
        let torus = TorusParameters {
            common,
            ..Default::default()
        };
        assert_eq!(TorusOp::from(&torus).parameters().unwrap().common, common);
        let capsule = CapsuleParameters {
            common,
            ..Default::default()
        };
        assert_eq!(
            CapsuleOp::from(&capsule).parameters().unwrap().common,
            common
        );
        let op = run(
            "prim.cylinder.item",
            with("prim.cylinder.item", serde_json::json!({"bulge": 0.75, "uvGaps": 0.125, "uvCompensation": true, "flip": true})),
        )
        .unwrap();
        same(&op, &cylinder.mesh().unwrap());
        let mut old = serde_json::to_value(CubeOp::default()).unwrap();
        for key in ["patch", "uvCompensation", "uvGaps", "flip"] {
            old.as_object_mut().unwrap().remove(key);
        }
        let old: CubeOp = serde_json::from_value(old).unwrap();
        assert_eq!(old.shape().unwrap(), CubeShape::default());
        assert!(
            run(
                "prim.cube.item",
                with("prim.cube.item", serde_json::json!({"uvGaps": 0.6}))
            )
            .is_err()
        );
    }

    /// Version 1 names (makeUVs, flipPlane, compensation, gaps, level,
    /// endSegments, endSize, crossSection, holeSize) still read, and save
    /// under the reference's names.
    #[test]
    fn version_1_names_still_read() {
        let renames = [
            ("makeUVs", "uvs"),
            ("flipPlane", "flip"),
            ("compensation", "uvCompensation"),
            ("gaps", "uvGaps"),
            ("level", "order"),
            ("endSegments", "endsegments"),
            ("endSize", "endsize"),
            ("crossSection", "xSection"),
            ("holeSize", "hole"),
        ];
        let table = crate::mesh_stack_builtin::builtin();
        for id in [
            "prim.cube.item",
            "prim.sphere.item",
            "prim.cylinder.item",
            "prim.cone.item",
            "prim.capsule.item",
            "prim.toroid.item",
            "prim.ellipsoid.item",
        ] {
            let def = table.iter().find(|d| d.id() == id).unwrap();
            // 3 once Min and Max came (all but the Torus).
            let want = if id == "prim.toroid.item" { 2 } else { 3 };
            assert_eq!(def.version(), want, "{id}");
            let new = def.defaults();
            let mut old = new.clone();
            let map = old.as_object_mut().unwrap();
            for (was, now) in renames {
                if let Some(v) = map.remove(now) {
                    map.insert(was.into(), v);
                }
            }
            assert_ne!(old, new, "{id} has no renamed value");
            assert_eq!(def.read(1, &old).unwrap(), new, "{id}");
            for f in def.fields() {
                assert!(
                    new.get(f.key.as_ref()).is_some(),
                    "{id}: row {} not saved",
                    f.key
                );
            }
        }
    }

    #[test]
    fn edge_weight_greys_with_face_polygons() {
        let table = crate::mesh_stack_builtin::builtin();
        for id in ["prim.cone.item", "prim.cylinder.item"] {
            let def = table.iter().find(|d| d.id() == id).unwrap();
            let face = serde_json::json!({"polType": 0});
            let subd = serde_json::json!({"polType": 2});
            assert!(def.field_unavailable("edgeWeight", &face).is_some(), "{id}");
            assert!(def.field_unavailable("edgeWeight", &subd).is_none(), "{id}");
        }
    }

    /// Sphere Mode is saved in the reference's order (measured
    /// 2026-12-16: 0 Globe, 1 Quad Ball, 2 Tessellated); version 1 files
    /// had 1 and 2 swapped and still open as the same sphere.
    #[test]
    fn sphere_mode_uses_the_reference_order() {
        let table = crate::mesh_stack_builtin::builtin();
        let def = table.iter().find(|d| d.id() == "prim.sphere.item").unwrap();
        let mut v = def.defaults();
        v["order"] = 2.into();
        for (saved, quad_ball) in [(1, true), (2, false)] {
            v["method"] = saved.into();
            let op: SphereOp = serde_json::from_value(def.read(2, &v).unwrap()).unwrap();
            let s = op.shape().unwrap();
            assert_eq!((s.quad_ball, s.level), (quad_ball, Some(2)), "{saved}");
            // The same sphere saved by version 1 used the other number.
            let mut old = v.clone();
            old["method"] = (3 - saved).into();
            assert_eq!(def.read(1, &old).unwrap()["method"], saved);
        }
    }
}
