//! Falloffs on Mesh Stack operations (BEHAVIOR-MESHOP-FALLOFFS MSF-01..23,
//! GitHub #43). A falloff is a scene item of its own (MSF-03): a place
//! (the item's transform) and its layers. Both are read in the space of
//! the mesh item whose op it shapes, before that item's transform
//! (FLS-01/02, falloff-local-space-2026-12-09), so moving the mesh item
//! never changes its result; the viewport draws and drags the falloff
//! through its primary user's world transform ([`Scene::falloff_to_world`],
//! FLS-06..08). Each operation that takes one
//! has a **Tool Chain** input, an ordered list of falloff item ids
//! (`MeshOp::falloffs`, MSF-02/05): links from the falloff items into
//! the op, so one falloff can feed several ops (MSF-21) and an op can take
//! several later (MSF-22). A falloff shapes only the ops it is linked to
//! (MSF-01); the old stack-wide Falloff step (MOQ-67) is retired, and a
//! scene that has one opens with it turned into a falloff item linked to
//! each step it used to shape ([`retire_falloff_steps`]).
//!
//! What a linked falloff does: ops that move points (and keep the point
//! count) move each point only by the weight at its old place (MSF-10);
//! Polygon Bevel and Smooth Shift weigh their shift and inset by it, as
//! their tools do; Operandi's primitives build their shape with it through
//! their Falloff Scale, Offset and Twist rows (MSF-11, kept as Operandi's
//! own, MSF-Q1). Other ops that add or remove points aren't shaped and
//! say so on their row.
//!
//! Several falloffs per op (GitHub #118, F-1..F-8, Operandi's own): an
//! op's Falloffs row stacks falloff rows. Each row ([`ChainLink`]) has
//! its own Enable, Invert and Blend, kept on the link rather than on the
//! falloff item, so one shared falloff can Add on one op and be inverted
//! on another (F-2). Rows are evaluated bottom first (`MeshOp::falloffs`
//! is stored in that order: index 0 is the bottom row); see
//! [`blend_rows`] for the rules. Adding or linking a falloff puts a new
//! row on top; the same falloff can't be linked twice into one op.
//! Provisional: a new falloff is fitted to its op's shape
//! (MSF-20, Operandi's own, MSF-Q2); deleting a falloff item drops its
//! links (MSF-23). Only the falloffs that weigh positions are offered
//! (Linear, Radial, Cylinder, Noise), as before.
use crate::mesh_stack::{MeshOp, OpKind};
use crate::mesh_stack_editor::OpRef;
use crate::meshop_tool_pipe::FALLOFF_ID;
/// A new falloff group's name (MSS-80).
pub use crate::meshops::meshop_falloff_groups::FALLOFF_GROUP_LABEL;
use crate::{
    CylinderFalloff, Editor, Falloff, Item, LinearFalloff, Mesh, RadialFalloff, Result, Scene,
    ShapeWeights,
};
use glam::{DMat4, DVec3};
use serde::{Deserialize, Serialize};

/// A falloff item's own settings (`Item::falloff`, native version 69):
/// its layers, read in the item's own space.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FalloffItem {
    pub layers: ShapeWeights,
    /// A falloff group's rows (MSS-80/81, meshop_falloff_groups.rs),
    /// bottom first; its `layers` are then unused. `None` for a falloff.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<Vec<ChainLink>>,
    /// A Weight Map Falloff's settings (WMF-01..11,
    /// meshop_weight_map_falloff.rs); its `layers` are then unused.
    /// `None` for other falloffs. Native version 132.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weight_map: Option<crate::meshops::meshop_weight_map_falloff::WeightMapFalloff>,
}

/// The kinds of falloff an op's Tool Chain offers (Add Tool Chain).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FalloffKind {
    Linear,
    Radial,
    Cylinder,
    Noise,
}
impl FalloffKind {
    pub const ALL: [Self; 4] = [Self::Linear, Self::Radial, Self::Cylinder, Self::Noise];
    pub fn label(self) -> &'static str {
        match self {
            Self::Linear => "Linear",
            Self::Radial => "Radial",
            Self::Cylinder => "Cylinder",
            Self::Noise => "Noise",
        }
    }
    /// The script word: `linear`, `radial`, `cylinder`, `noise`.
    pub fn word(self) -> &'static str {
        match self {
            Self::Linear => "linear",
            Self::Radial => "radial",
            Self::Cylinder => "cylinder",
            Self::Noise => "noise",
        }
    }
    pub fn parse(word: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|k| k.word().eq_ignore_ascii_case(word.trim()))
    }
    /// The kind of `f`, if it's one of these.
    pub fn of(f: &Falloff) -> Option<Self> {
        Some(match f {
            Falloff::Linear(_) => Self::Linear,
            Falloff::Radial(_) => Self::Radial,
            Falloff::Cylinder(_) => Self::Cylinder,
            Falloff::Noise(_) => Self::Noise,
            _ => return None,
        })
    }
    /// A new falloff of this kind fitted to an op's shape (MSF-20, kept as
    /// Operandi's own): along its axis, full at the top and none at the
    /// base, read from the op's Center, Size and Axis values (a box of
    /// half a metre when it has none).
    pub fn fitted(self, values: &serde_json::Value) -> Falloff {
        let f64_of = |k: &str| values.get(k).and_then(|v| v.as_f64()).unwrap_or(0.);
        let centre = DVec3::new(f64_of("cenX"), f64_of("cenY"), f64_of("cenZ"));
        // A box's Size is its full width; the round shapes' are radii.
        let full = values.get("segmentsX").is_some();
        let size = DVec3::new(f64_of("sizeX"), f64_of("sizeY"), f64_of("sizeZ"))
            * if full { 0.5 } else { 1. };
        let size = if size.cmpeq(DVec3::ZERO).any() || !size.is_finite() {
            DVec3::splat(0.5)
        } else {
            size.abs()
        };
        let axis = values
            .get("axis")
            .and_then(|v| v.as_u64())
            .unwrap_or(1)
            .min(2) as usize;
        let mut up = DVec3::ZERO;
        up[axis] = size[axis];
        match self {
            Self::Linear => Falloff::Linear(LinearFalloff {
                start: centre + up,
                end: centre - up,
                ..Default::default()
            }),
            Self::Radial => Falloff::Radial(RadialFalloff {
                center: centre,
                size,
                ..Default::default()
            }),
            Self::Cylinder => Falloff::Cylinder(CylinderFalloff {
                center: centre,
                size,
                axis,
                ..Default::default()
            }),
            Self::Noise => Falloff::Noise(Default::default()),
        }
    }
}

/// The built-in ops with a Falloffs slot (MSF-07's 50 ops and MSF-08's
/// deformers), sorted. A deformer's falloff weights each point's move on
/// top of its Strength. The
/// Symmetry and Set Work Plane steps take none (Operandi's own), nor does
/// any op not listed (Booleans, drills, Merge Meshes, curve ops, ...).
pub const FALLOFF_OPS: &[&str] = &[
    // MFP-12/12a (G4): the clone family takes falloffs, which change
    // nothing in its result ([`UNWEIGHED`]).
    "array.clone.item",
    "chamfer.edit.item",
    "curve.circle.item",
    "curve.clone.item",
    "curve.diamond.item",
    "curve.ellipse.item",
    "curve.extrude.item",
    "curve.nsided.item",
    "curve.rectangle.item",
    "curve.star.item",
    // MSF-08: every deformer step (provisional until Jason's OK).
    "deform.bend.item",
    "deform.bezier.item",
    "deform.curveConstraint.item",
    "deform.lattice.item",
    "deform.magnet.item",
    "deform.morphInfluence.item",
    "deform.pushInfluence.item",
    "deform.rotate.item",
    "deform.spline.item",
    "deform.transform.item",
    "deform.twist.item",
    "deform.wrap.item",
    "detriangulate.meshop.item",
    "edge.bevel.item",
    "edge.bridge.item",
    "edge.chamfer.item",
    "edge.extrude.item",
    "edge.relax.item",
    "edge.slide.item",
    "linear.clone.item",
    "meshcleanup.tool.item",
    "mirror.clone.item",
    "pen.clone.item",
    "pmodel.edge.subdivide",
    "poly.bevel.item",
    "poly.extrude.item",
    "poly.julienne.item",
    "poly.knife.item",
    "poly.loopSlice.item",
    "poly.reduct.item",
    "poly.smshift.item",
    "poly.spikey.item",
    // G4 (MFP-12, meshops full pass 2026-12-16): Thicken is a Smooth Shift
    // and weighs its shift the same way.
    "poly.thicken.item",
    "poly.unsubdiv.item",
    "prim.capsule.item",
    "prim.cone.item",
    "prim.cube.item",
    "prim.cylinder.item",
    "prim.ellipsoid.item",
    // G4 (MFP-12): the slot, like the other slices; it adds points, so
    // its row says it isn't shaped yet (MSF-10).
    "prim.slice.item",
    "prim.sphere.item",
    "prim.text.item",
    "prim.toroid.item",
    "radial.array.item",
    "radial.sweep.item",
    "scatter.clone.item",
    "setvmap.grow",
    "setvmap.jitter",
    "setvmap.remap",
    "setvmap.rgb.item",
    "setvmap.seam.item",
    "setvmap.smooth",
    "setvmap.subd.item",
    "setvmap.vnorm.item",
    "setvmap.weight.item",
    "subdivide.tool.item",
    "symmetrize.meshop.item",
    // TypeOp: the effector and Text Modifier take the falloff as their
    // activation, letter by letter.
    "typeop.modifier.item",
    "typeop.richtext.item",
    "uv.create.item",
    "uv.pelt.item",
    "uv.relax.item",
    "uv.unwrap.item",
    "vert.bevel.item",
    "vert.extrude.item",
    "vert.merge.item",
    "vert.split.meshop.item",
    "xfrm.jitter.item",
    "xfrm.push.item",
];

/// The kinds of input slot an op type can declare (MSF-06), each taking
/// one kind of item. Selection and Sources are the inputs ops already
/// have; Falloffs is this one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlotKind {
    Falloffs,
}
impl SlotKind {
    /// The slot's row label in the Mesh Stack list.
    pub fn label(self) -> &'static str {
        match self {
            Self::Falloffs => "Falloffs",
        }
    }
    /// Whether `item` may go in this slot: the one check per slot kind.
    pub fn accepts(self, item: &Item) -> bool {
        match self {
            Self::Falloffs => item.is_falloff(),
        }
    }
}

/// Does an op of `type_id` have a Falloffs slot (its type's
/// [`crate::meshop_types::OpDef::takes_falloffs`])?
pub fn takes_falloff(type_id: &str) -> bool {
    crate::meshop_types::op_def(type_id).is_some_and(|d| d.takes_falloffs())
}

/// The primitives that build their shape with the falloff (their Falloff
/// Scale, Offset and Twist rows), and the ops whose kernels weigh their
/// own moves (`OpContext::point_weights`): these aren't weighed after
/// they run.
const SHAPED: &[&str] = &[
    "poly.bevel.item",
    "poly.smshift.item",
    "poly.thicken.item",
    "prim.capsule.item",
    "prim.cone.item",
    "prim.cube.item",
    "prim.cylinder.item",
    "prim.ellipsoid.item",
    "prim.sphere.item",
    "prim.toroid.item",
    "typeop.modifier.item",
    "typeop.richtext.item",
];

/// The clone family (MFP-12a, measured 2026-12-16 on Array, Mirror and
/// Scatter): a falloff in its Tool Pipe is linked and saved but changes
/// nothing, so every copy's place, size and count are the same with or
/// without it. The rest of the family (Clone, Radial Array, Radial Sweep,
/// Curve/Pen Clone, Curve Extrude) is treated the same, *provisional*
/// until measured. Their results are never weighed and get no note.
const UNWEIGHED: &[&str] = &[
    "array.clone.item",
    "curve.clone.item",
    "curve.extrude.item",
    "linear.clone.item",
    "mirror.clone.item",
    "pen.clone.item",
    "radial.array.item",
    "radial.sweep.item",
    "scatter.clone.item",
];

/// How a falloff row combines with the weight of the rows below it (F-4,
/// Operandi's own). The bottom row that's on starts the result, so its
/// Blend is unused. Saved by name, so the variants' order doesn't matter
/// to files; [`FalloffBlend::ALL`] is the order the choice list shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FalloffBlend {
    /// Only this row's weight (#118).
    Override,
    /// Links saved before #118 default to Add (F-7).
    #[default]
    Add,
    Subtract,
    Multiply,
    Min,
    Max,
}
impl FalloffBlend {
    /// The choices in the spec's order (F-4).
    pub const ALL: [Self; 6] = [
        Self::Override,
        Self::Add,
        Self::Subtract,
        Self::Multiply,
        Self::Min,
        Self::Max,
    ];
    pub fn is_add(&self) -> bool {
        *self == Self::Add
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Override => "Override",
            Self::Add => "Add",
            Self::Subtract => "Subtract",
            Self::Multiply => "Multiply",
            Self::Min => "Min",
            Self::Max => "Max",
        }
    }
    /// The script word, as saved: `override`, `add`, `subtract`, ...
    pub fn word(self) -> &'static str {
        match self {
            Self::Override => "override",
            Self::Add => "add",
            Self::Subtract => "subtract",
            Self::Multiply => "multiply",
            Self::Min => "min",
            Self::Max => "max",
        }
    }
    pub fn parse(word: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|b| b.word().eq_ignore_ascii_case(word.trim()))
    }
    /// `so_far` combined with `w`, clamped to 0..1.
    pub fn apply(self, so_far: f64, w: f64) -> f64 {
        self.combine(so_far, w).clamp(0., 1.)
    }
    /// `so_far` combined with `w`, not clamped (lists with a Weight Map
    /// row, WMF-31/Q7 provisional).
    pub fn combine(self, so_far: f64, w: f64) -> f64 {
        match self {
            Self::Override => w,
            Self::Add => so_far + w,
            Self::Subtract => so_far - w,
            Self::Multiply => so_far * w,
            Self::Min => so_far.min(w),
            Self::Max => so_far.max(w),
        }
    }
}

fn yes() -> bool {
    true
}
fn is_true(b: &bool) -> bool {
    *b
}
fn is_false(b: &bool) -> bool {
    !*b
}

/// One row of an op's Falloffs (`MeshOp::falloffs`): a link to a falloff
/// item, with the row's own settings (F-2). Each setting is saved only
/// when it isn't its default, so scenes that don't use them save as they
/// did before #118 (F-7).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChainLink {
    pub falloff: u64,
    /// Off: the row is skipped (F-5).
    #[serde(default = "yes", skip_serializing_if = "is_true")]
    pub enable: bool,
    /// The falloff's weight is turned into `1 − weight` (F-3).
    #[serde(default, skip_serializing_if = "is_false")]
    pub invert: bool,
    #[serde(default, skip_serializing_if = "FalloffBlend::is_add")]
    pub blend: FalloffBlend,
}
impl ChainLink {
    /// A link as saved before #118: on, not inverted, Add.
    pub fn new(falloff: u64) -> Self {
        Self::with_blend(falloff, FalloffBlend::Add)
    }
    pub fn with_blend(falloff: u64, blend: FalloffBlend) -> Self {
        Self {
            falloff,
            enable: true,
            invert: false,
            blend,
        }
    }
    /// Whether this row uses a setting a build before native v74 can't
    /// read (persistence.rs).
    pub fn uses_row_settings(&self) -> bool {
        !self.enable || self.invert || self.blend == FalloffBlend::Override
    }
}

/// One falloff's weight function.
pub(crate) type Weight<'a> = Box<dyn Fn(DVec3) -> f64 + 'a>;

/// One falloff row that's on, as an op reads it.
#[derive(Clone, Debug, PartialEq)]
pub struct ChainFalloff {
    pub item: u64,
    pub blend: FalloffBlend,
    pub invert: bool,
    pub layers: ShapeWeights,
    /// The reading mesh's own space → the falloff item's own space.
    pub to_falloff: DMat4,
    /// A group's rows that are on, resolved the same way (MSS-80); its
    /// `layers` and `to_falloff` are then unused. Empty for a falloff.
    pub group: Vec<ChainFalloff>,
    /// A Weight Map Falloff's settings (WMF-03..08); its `layers` and
    /// `to_falloff` are then unused. It weighs points by their number,
    /// not their place, so only [`ToolChain::point_weights`] reads it.
    pub map: Option<crate::meshops::meshop_weight_map_falloff::WeightMapFalloff>,
}
impl ChainFalloff {
    /// This row's weight at a point of the mesh's own space, before its
    /// own Invert and Blend: a falloff's, or its group's rows blended
    /// ([`blend_rows`]).
    pub(crate) fn weight(&self) -> Weight<'_> {
        if self.group.is_empty() {
            let w = self.layers.weigher(DMat4::IDENTITY);
            let to = self.to_falloff;
            return Box::new(move |p| w(to.transform_point3(p)));
        }
        let each = position_rows(&self.group);
        Box::new(move |p| {
            blend_rows(&each, |(_, w)| w(p), |(f, _)| (f.blend, f.invert)).unwrap_or(1.)
        })
    }
}

/// The weight of `rows` (bottom first) at a point, as `weigh` gives each
/// row's own weight (F-3, F-4): the bottom row's weight starts the
/// result; each row above is blended in with its Blend. A row's weight is
/// clamped to 0..1, then inverted (`1 − weight`) when its Invert is on;
/// every blend clamps to 0..1 again. `None` when there are no rows (no
/// falloff, F-5).
///
/// This is the one place rows are combined. Groups (a row holding its own
/// list of rows, a later step) evaluate their list with this same
/// function and give its result as their row's weight.
pub fn blend_rows<R>(
    rows: &[R],
    mut weigh: impl FnMut(&R) -> f64,
    how: impl Fn(&R) -> (FalloffBlend, bool),
) -> Option<f64> {
    let mut so_far = None;
    for row in rows {
        let (blend, invert) = how(row);
        let mut w = weigh(row).clamp(0., 1.);
        if invert {
            w = 1. - w;
        }
        so_far = Some(match so_far {
            None => w,
            Some(s) => blend.apply(s, w),
        });
    }
    so_far
}

/// `rows` that weigh positions (Weight Map rows left out), each with its
/// weight function.
fn position_rows(rows: &[ChainFalloff]) -> Vec<(&ChainFalloff, Weight<'_>)> {
    rows.iter()
        .filter(|f| f.map.is_none())
        .map(|f| (f, f.weight()))
        .collect()
}

/// An op's Falloffs, resolved: the rows that are on, bottom first.
/// Equal chains let a cached result stand (MO-03).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ToolChain {
    pub falloffs: Vec<ChainFalloff>,
    /// Linked ids that name no falloff item (a file or script can leave
    /// them; deleting a falloff drops its links).
    pub missing: usize,
}
impl ToolChain {
    pub fn is_empty(&self) -> bool {
        self.falloffs.is_empty()
    }
    /// The chain's weight at a point of the mesh's own space
    /// ([`blend_rows`]). 0 everywhere with no falloff. Weight Map rows
    /// read points by number, so they're left out here (no effect, as
    /// on primitives, WMF-Q6 provisional); a chain of only those weighs
    /// 1. Ops that move existing points use [`Self::point_weights`].
    pub fn weigher(&self) -> impl Fn(DVec3) -> f64 + '_ {
        let each = position_rows(&self.falloffs);
        let none = if self.falloffs.is_empty() { 0. } else { 1. };
        move |p| blend_rows(&each, |(_, w)| w(p), |(f, _)| (f.blend, f.invert)).unwrap_or(none)
    }
    /// Checks every falloff's layers.
    pub fn validate(&self) -> Result<()> {
        fn check(f: &ChainFalloff) -> Result<()> {
            if f.group.is_empty() {
                f.layers.validate()
            } else {
                f.group.iter().try_for_each(check)
            }
        }
        self.falloffs.iter().try_for_each(check)
    }
    /// Weighs an op's result: each point of `out` that `input` had moves
    /// only by the weight at its old place. `None` when it applied (or
    /// the op shapes itself), else why the op's result isn't shaped.
    pub fn weigh(&self, type_id: &str, input: &Mesh, out: &mut Mesh) -> Option<&'static str> {
        if self.is_empty() || SHAPED.contains(&type_id) || UNWEIGHED.contains(&type_id) {
            return None;
        }
        let def = crate::meshop_types::op_def(type_id)?;
        if !def.takes_falloffs() || def.applies_falloff_weights() {
            return None;
        }
        // MSF-07: UV and vertex map steps have the slot, but what they
        // write isn't weighed yet.
        if type_id.starts_with("uv.") || type_id.starts_with("setvmap.") {
            return Some("Not shaped by falloffs yet: its Falloffs don't weigh UVs or vertex maps");
        }
        if out.vertices.len() != input.vertices.len() {
            return Some(
                "Not shaped by falloffs yet: its Falloffs shape operations that move points, \
                 and this one adds or removes points",
            );
        }
        let weights = self.point_weights(input);
        for ((p, &was), w) in out
            .vertices
            .iter_mut()
            .zip(input.vertices.iter())
            .zip(weights)
        {
            if *p != was {
                *p = was + (*p - was) * w;
            }
        }
        None
    }
}

/// `links` resolved for a mesh item's stack in `scene`: the falloff items
/// the rows that are on name, each with the map from the mesh's own space
/// to the falloff's. Rows that are off are left out, so with none on the
/// chain is empty and the op isn't shaped, as with no falloff (F-5).
///
/// FLS-01/02: a falloff is read in the mesh item's own (item) space, and
/// its placement is an item-space placement, so the reading mesh's
/// transform plays no part: moving, turning or scaling the item leaves
/// its result (and its cached op results, FLS-09) as they were. `_reading`
/// is kept so callers still say whose stack reads the chain.
pub fn resolve(scene: &Scene, _reading: u64, links: &[ChainLink]) -> ToolChain {
    let mut out = ToolChain::default();
    if !links.iter().any(|l| l.enable) {
        return out;
    }
    out.falloffs = resolve_rows(scene, links, 0, &mut out.missing);
    out
}

/// Below this |determinant| a falloff's placement squashes space flat
/// (a zero scale) and has no inverse; such a falloff weighs nothing.
const FLAT_PLACEMENT: f64 = 1e-18;

/// A falloff item's placement in the space of the mesh it acts on
/// (FLS-02): its own transform channels (position, rotation, scale, read
/// about its rig pivot), never its parents' or the mesh's. The falloff
/// item's own space → the mesh item's space.
pub fn falloff_placement(scene: &Scene, falloff: &Item) -> DMat4 {
    scene.local_matrix(falloff)
}

/// `links`' rows that are on, resolved (groups too, at most
/// [`MAX_FALLOFF_GROUP_DEPTH`] deep); `missing` counts rows naming no
/// falloff. A group with no row on is left out (MSS-82).
fn resolve_rows(
    scene: &Scene,
    links: &[ChainLink],
    depth: usize,
    missing: &mut usize,
) -> Vec<ChainFalloff> {
    let mut out = Vec::new();
    for link in links.iter().filter(|l| l.enable) {
        let id = link.falloff;
        let Some((item, f)) = scene
            .item(id)
            .and_then(|i| Some((i, i.falloff.as_deref()?)))
        else {
            *missing += 1;
            continue;
        };
        if let Some(rows) = &f.group {
            if depth >= MAX_FALLOFF_GROUP_DEPTH {
                continue;
            }
            let group = resolve_rows(scene, rows, depth + 1, missing);
            if !group.is_empty() {
                out.push(ChainFalloff {
                    item: id,
                    blend: link.blend,
                    invert: link.invert,
                    layers: f.layers.clone(),
                    to_falloff: DMat4::IDENTITY,
                    group,
                    map: None,
                });
            }
            continue;
        }
        if let Some(map) = &f.weight_map {
            // WMF-02: it reads a map, not space, so its place is unused.
            out.push(ChainFalloff {
                item: id,
                blend: link.blend,
                invert: link.invert,
                layers: f.layers.clone(),
                to_falloff: DMat4::IDENTITY,
                group: Vec::new(),
                map: Some(map.clone()),
            });
            continue;
        }
        let placement = falloff_placement(scene, item);
        if placement.determinant().abs() < FLAT_PLACEMENT {
            // A falloff scaled to nothing weighs nothing.
            continue;
        }
        out.push(ChainFalloff {
            item: id,
            blend: link.blend,
            invert: link.invert,
            layers: f.layers.clone(),
            to_falloff: placement.inverse(),
            group: Vec::new(),
            map: None,
        });
    }
    out
}

/// How deep falloff groups are read (MSS-81); deeper rows are left out.
pub const MAX_FALLOFF_GROUP_DEPTH: usize = 16;

impl crate::ItemData {
    /// A falloff item (`Item::falloff`).
    pub fn is_falloff(&self) -> bool {
        self.falloff.is_some()
    }
}

impl Scene {
    /// Adds a falloff item named after its kind ("Linear Falloff"), next
    /// to mesh item `mesh` (same parent) with no transform of its own, so
    /// `layers` read as they are in that mesh's own space (FLS-02: the
    /// falloff's placement is an item-space placement). Returns its id.
    pub fn add_falloff_item(&mut self, mesh: Option<u64>, layers: ShapeWeights) -> Result<u64> {
        layers.validate()?;
        if self.next_id >= u64::MAX - 1 || self.items.len() >= crate::MAX_SCENE_ITEMS {
            return Err("Scene item/identity budget exhausted".into());
        }
        let transform = crate::Transform::default();
        let parent = mesh.and_then(|m| self.item(m)).and_then(|m| m.parent);
        let name = self.free_name(&format!("{} Falloff", layers.first.label()));
        let id = self.next_id;
        self.next_id += 1;
        self.items.push(crate::Item::from(crate::ItemData {
            id,
            name,
            visible: true,
            transform,
            transform_stack: None,
            mesh: Mesh::default().into(),
            parent,
            source_id: None,
            source_display_name: None,
            subdivision: None,
            backdrop: None,
            camera: None,
            light: None,
            texture: None,
            locator: None,
            splats: None,
            volume: None,
            environment: None,
            common: Default::default(),
            elements: Default::default(),
            hides_children: false,
            mesh_stack: None,
            kit: None,
            instance_of: None,
            replicator: None,
            falloff: Some(Box::new(FalloffItem {
                layers,
                group: None,
                weight_map: None,
            })),
            multires: None,
            usd_origin: None,
            reference: None,
            generator: None,
            push_apart: None,
        }));
        Ok(id)
    }

    pub(crate) fn replace_falloff_layers(
        &mut self,
        falloff: u64,
        layers: ShapeWeights,
    ) -> Result<Option<String>> {
        layers.validate()?;
        let item = self
            .item_mut(falloff)
            .filter(|item| item.is_falloff())
            .ok_or("That item isn't a falloff")?;
        let field = item.falloff.as_mut().expect("checked");
        if field.layers == layers {
            return Ok(None);
        }
        field.layers = layers;
        Ok(Some(format!("{} Values", item.name)))
    }

    /// MSF-23: the Tool Chain links to items that are gone are dropped.
    pub(crate) fn drop_falloff_links(&mut self) {
        let falloffs: std::collections::BTreeSet<u64> = self
            .items
            .iter()
            .filter(|i| i.is_falloff())
            .map(|i| i.id)
            .collect();
        for item in &mut self.items {
            for op in item.mesh_stack.iter_mut().flat_map(|s| &mut s.ops) {
                op.falloffs.retain(|l| falloffs.contains(&l.falloff));
            }
            // A group's rows too (MSS-81).
            if let Some(rows) = item.falloff.as_mut().and_then(|f| f.group.as_mut()) {
                rows.retain(|l| falloffs.contains(&l.falloff));
            }
        }
    }

    /// FLS-08: the mesh item whose transform a falloff shared by several
    /// items draws and drags with: the active or earliest-picked selected
    /// item that uses it, else the first item in the item order that uses
    /// it. `None` when no op links it. Each user still evaluates it in its
    /// own space (FLS-01).
    pub fn falloff_primary_user(&self, id: u64) -> Option<u64> {
        let uses = |item: &Item| {
            item.mesh_stack
                .iter()
                .flat_map(|s| &s.ops)
                .any(|op| op.falloffs.iter().any(|l| l.falloff == id))
        };
        let selected = self
            .selected_items()
            .into_iter()
            .find(|&s| self.item(s).is_some_and(uses));
        selected.or_else(|| self.items.iter().find(|i| uses(i)).map(|i| i.id))
    }

    /// FLS-06/07: falloff `id`'s own space → world, as drawn and dragged:
    /// its item-space placement carried by its primary user's current
    /// world transform ([`Scene::falloff_primary_user`]), so the drawing
    /// sits where the falloff acts. A falloff no op uses sits in the world
    /// at its own placement. Drags map world points back through the
    /// inverse. `None` for a missing item or a broken hierarchy.
    pub fn falloff_to_world(&self, id: u64) -> Option<DMat4> {
        let placement = falloff_placement(self, self.item(id)?);
        let user = match self.falloff_primary_user(id) {
            Some(user) => self.world_matrix(user).ok()?,
            None => DMat4::IDENTITY,
        };
        Some(user * placement)
    }

    /// The ops (as mesh item, op) whose Tool Chain links falloff `id`.
    pub fn falloff_users(&self, id: u64) -> Vec<OpRef> {
        self.items
            .iter()
            .flat_map(|i| {
                i.mesh_stack
                    .iter()
                    .flat_map(|s| &s.ops)
                    .filter(|op| op.falloffs.iter().any(|l| l.falloff == id))
                    .map(move |op| OpRef {
                        item: i.id,
                        op: op.id,
                    })
            })
            .collect()
    }
}

/// Opening a scene saved with Falloff steps (MOQ-67, retired): each
/// enabled step with layers becomes a falloff item, linked into the Tool
/// Chain of every step above it that takes one, up to the next Falloff
/// step (a step with no layers ended the one below). Then the steps go.
pub(crate) fn retire_falloff_steps(scene: &mut Scene) -> Result<()> {
    let holders: Vec<u64> = scene
        .items
        .iter()
        .filter(|i| {
            i.mesh_stack
                .as_ref()
                .is_some_and(|s| s.ops.iter().any(|o| o.kind.type_id() == FALLOFF_ID))
        })
        .map(|i| i.id)
        .collect();
    for id in holders {
        let ops = scene
            .item(id)
            .and_then(|i| i.mesh_stack.clone())
            .expect("listed")
            .ops;
        let mut current: Option<u64> = None;
        let mut kept: Vec<MeshOp> = Vec::with_capacity(ops.len());
        for mut op in ops {
            if op.kind.type_id() == FALLOFF_ID {
                if !op.live() {
                    continue;
                }
                let layers = match &op.kind {
                    OpKind::Op { values, .. } => {
                        serde_json::from_value::<crate::meshop_tool_pipe::FalloffOp>(values.clone())
                            .ok()
                            .and_then(|f| f.falloff)
                            .filter(|w| w.validate().is_ok())
                    }
                    OpKind::Placeholder { .. } => None,
                };
                current = match layers {
                    Some(l) => Some(scene.add_falloff_item(Some(id), l)?),
                    None => None,
                };
                continue;
            }
            if let Some(f) = current
                && takes_falloff(op.kind.type_id())
            {
                // A step was shaped by the nearest Falloff step below it
                // only, so it gets that one falloff.
                op.falloffs = vec![ChainLink::new(f)];
            }
            kept.push(op);
        }
        if let Some(stack) = scene.item_mut(id).and_then(|i| i.mesh_stack.as_mut()) {
            stack.ops = kept;
        }
    }
    Ok(())
}

/// One change to the falloffs (Mesh Stack Falloffs rows, scripts).
#[derive(Clone, Debug, PartialEq)]
pub enum FalloffEdit {
    /// A new falloff item of `kind`, fitted to the op, as a new row on
    /// top of the op's Falloffs (F-1).
    Add { op: OpRef, kind: FalloffKind },
    /// An existing falloff item as a new row on top (F-1); one falloff can
    /// feed several ops (MSF-21), but not twice into one.
    Link { op: OpRef, falloff: u64 },
    /// Out of the op's Falloffs; the falloff item stays (MSF-23, F-8).
    Unlink { op: OpRef, falloff: u64 },
    /// A falloff item's layers.
    Set { falloff: u64, layers: ShapeWeights },
    /// A row's own settings (F-2); `None` keeps that setting.
    SetRow {
        op: OpRef,
        falloff: u64,
        enable: Option<bool>,
        invert: Option<bool>,
        blend: Option<FalloffBlend>,
    },
    /// A row to `position` among the op's rows, counted from the bottom
    /// (0 = evaluated first), as `item.parent` places ops (F-8).
    Move {
        op: OpRef,
        falloff: u64,
        position: usize,
    },
    /// A new, empty falloff group as a new row on top (MSS-80).
    AddGroup { op: OpRef },
    /// A new Weight Map Falloff, reading no map yet, as a new row on top
    /// (WMF-01, meshop_weight_map_falloff.rs).
    AddWeightMap { op: OpRef },
    /// A Weight Map Falloff's map (`Some(None)` = None) and Strength;
    /// `None` keeps that setting (WMF-02).
    SetWeightMap {
        falloff: u64,
        map: Option<Option<String>>,
        strength: Option<f64>,
    },
    /// `edit` (Add, Link, Unlink, SetRow or Move; its own `op` is
    /// ignored) on group `group`'s rows instead of op `op`'s, made
    /// through `op`, which shows the group (MSS-80..82).
    InGroup {
        op: OpRef,
        group: u64,
        edit: Box<FalloffEdit>,
    },
    /// Wraps the rows of `falloffs` in a list (op `op`'s own rows when
    /// `group` is `None`, else that group's) in a new falloff group, in
    /// place (meshop_group_rows.rs).
    Group {
        op: OpRef,
        group: Option<u64>,
        falloffs: Vec<u64>,
    },
    /// Puts group row `falloff` of a list back as the group's own rows.
    Ungroup {
        op: OpRef,
        group: Option<u64>,
        falloff: u64,
    },
    /// Moves the rows of `falloffs` from list `from` to before row
    /// `position` of list `to` (as `to` is now; its length = on top).
    Transfer {
        op: OpRef,
        from: Option<u64>,
        falloffs: Vec<u64>,
        to: Option<u64>,
        position: usize,
    },
}

/// F-6: a new row's Blend. Rows go on top, so a row is the bottom one only
/// when the op has none yet.
pub(crate) fn new_row(chain: &[ChainLink], falloff: u64) -> ChainLink {
    ChainLink::with_blend(
        falloff,
        if chain.is_empty() {
            FalloffBlend::Override
        } else {
            FalloffBlend::Add
        },
    )
}

impl Editor {
    /// The Tool Chain of `r`, for editing; refuses ops without one.
    pub(crate) fn chain_mut(&mut self, r: OpRef) -> Result<&mut Vec<ChainLink>> {
        let op = self
            .scene
            .item_mut(r.item)
            // Meshes and Gaussian Splats items (splat_stack.rs) have stacks.
            .filter(|i| i.takes_mesh_stack())
            .and_then(|i| i.mesh_stack.as_mut())
            .and_then(|s| s.ops.iter_mut().find(|o| o.id == r.op))
            .ok_or("That mesh operation doesn't exist")?;
        if !takes_falloff(op.kind.type_id()) {
            return Err(format!("{} has no Falloffs input", op.kind.label()));
        }
        Ok(&mut op.falloffs)
    }

    pub(crate) fn meshop_falloff(&mut self, edit: FalloffEdit) -> Result<()> {
        match edit {
            FalloffEdit::AddGroup { op } => return self.meshop_add_falloff_group(op),
            FalloffEdit::AddWeightMap { op } => {
                return self.meshop_add_weight_map_falloff(op).map(|_| ());
            }
            FalloffEdit::SetWeightMap {
                falloff,
                map,
                strength,
            } => return self.meshop_set_weight_map_falloff(falloff, map, strength),
            FalloffEdit::InGroup { op, group, edit } => {
                return self.meshop_falloff_in_group(op, group, *edit);
            }
            FalloffEdit::Group { .. }
            | FalloffEdit::Ungroup { .. }
            | FalloffEdit::Transfer { .. } => {
                return self.meshop_falloff_rows(edit);
            }
            _ => {}
        }
        self.require_idle()?;
        let before = self.scene.clone();
        let label = match edit {
            FalloffEdit::Add { op, kind } => {
                // Checked before the item is made.
                self.chain_mut(op)?;
                let values = self
                    .scene
                    .item(op.item)
                    .and_then(|i| i.mesh_stack.as_ref())
                    .and_then(|s| s.index_of(op.op).map(|n| s.ops[n].kind.values()))
                    .unwrap_or_default();
                let layers = ShapeWeights::new(kind.fitted(&values), Vec::new())?;
                let id = self.scene.add_falloff_item(Some(op.item), layers)?;
                let chain = self.chain_mut(op)?;
                chain.push(new_row(chain, id));
                format!("Add {} Falloff", kind.label())
            }
            FalloffEdit::Link { op, falloff } => {
                if !self
                    .scene
                    .item(falloff)
                    .is_some_and(|i| SlotKind::Falloffs.accepts(i))
                {
                    return Err(
                        "That item isn't a falloff: the Falloffs slot takes falloffs only".into(),
                    );
                }
                let chain = self.chain_mut(op)?;
                if chain.iter().any(|l| l.falloff == falloff) {
                    return Err("That falloff is already in this operation's Falloffs".into());
                }
                chain.push(new_row(chain, falloff));
                "Link Falloff".into()
            }
            FalloffEdit::Unlink { op, falloff } => {
                let chain = self.chain_mut(op)?;
                if !chain.iter().any(|l| l.falloff == falloff) {
                    return Err("That falloff isn't in this operation's Falloffs".into());
                }
                chain.retain(|l| l.falloff != falloff);
                "Remove Falloff".into()
            }
            FalloffEdit::Set { falloff, layers } => {
                let Some(label) = self.scene.replace_falloff_layers(falloff, layers)? else {
                    return Ok(());
                };
                label
            }
            FalloffEdit::SetRow {
                op,
                falloff,
                enable,
                invert,
                blend,
            } => {
                let chain = self.chain_mut(op)?;
                let row = chain
                    .iter_mut()
                    .find(|l| l.falloff == falloff)
                    .ok_or("That falloff isn't in this operation's Falloffs")?;
                let was = *row;
                row.enable = enable.unwrap_or(row.enable);
                row.invert = invert.unwrap_or(row.invert);
                row.blend = blend.unwrap_or(row.blend);
                if *row == was {
                    return Ok(());
                }
                "Falloff Row Settings".into()
            }
            FalloffEdit::Move {
                op,
                falloff,
                position,
            } => {
                let chain = self.chain_mut(op)?;
                let from = chain
                    .iter()
                    .position(|l| l.falloff == falloff)
                    .ok_or("That falloff isn't in this operation's Falloffs")?;
                if position >= chain.len() {
                    return Err(format!(
                        "position must be 0 to {} (0 is the bottom row)",
                        chain.len() - 1
                    ));
                }
                if position == from {
                    return Ok(());
                }
                let row = chain.remove(from);
                chain.insert(position, row);
                "Move Falloff".into()
            }
            FalloffEdit::AddGroup { .. }
            | FalloffEdit::AddWeightMap { .. }
            | FalloffEdit::SetWeightMap { .. }
            | FalloffEdit::InGroup { .. }
            | FalloffEdit::Group { .. }
            | FalloffEdit::Ungroup { .. }
            | FalloffEdit::Transfer { .. } => {
                return Err(crate::meshops::meshop_falloff_groups::NESTED_EDIT.into());
            }
        };
        self.record(label, before);
        Ok(())
    }
}
