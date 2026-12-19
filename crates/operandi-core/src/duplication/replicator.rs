//! Replicators (G8 Replica family, RP-1..RP-5): copies of a prototype item
//! on the points of a point cloud, without one item per copy.
//!
//! A Replica tool (the Replica buttons, `Copier::Replica`) places exactly
//! where its Instance sibling would, but instead of N instance items it
//! makes three: a group ("proto Instancer") at the root holding a hidden
//! points-only mesh ("proto (Point Cloud)") and the Replicator item
//! ("proto (Instancer)"). The original stays and counts as the first copy,
//! so the cloud has a point for each other copy.
//!
//! The Instancer's own transform (and its group's) moves, turns and scales
//! all its copies (Leo, 2026-12-18; `replica_carry::points_world`). In the
//! view such a move keeps the copies made and carries them along.
//!
//! Each point is where that copy's pivot goes; its rotation and scale (a
//! mirror is a negative X scale) are kept in two vector maps on the cloud,
//! [`ROTATION_MAP`] (XYZ angles, radians, as item rotations) and
//! [`SCALE_MAP`]. A cloud without them (any mesh chosen as Point Source)
//! places unrotated, unscaled copies.
//!
//! The evaluated scene (`evaluate.rs`) shows every copy as a Mesh Instance
//! of the prototype (ids from [`copy_id`]), so the viewport, Cycles and the
//! USD export read ordinary instances; the document keeps the one item.
//!
//! Provisional (docs/SPECIFICATION_QUESTIONS.md):
//! - Random values follow Blender's Instance on Points + Random Value: a
//!   uniform value in [−range, +range] per point and channel from the Seed
//!   (scale: ±range % around 100 %), applied on top of the point's own
//!   transform; Snap Rotation rounds random angles to 90° steps (RP-Q1).
//! - Use Source Transforms on multiplies the prototype's own world rotation
//!   and scale in; off, copies take only the point's.
//! - Point Source reads a mesh's points, or the points of a Surface
//!   Generator item (`generator.rs`, RP-Q3), which spread over a
//!   mesh's polygons.
//!
//! Stable ids (Replicators 2.0, phase 0): each point has an instance id,
//! from the cloud's [`ID_MAP`] when it has one, else its index. Density
//! and every random value follow that id, not the point's place in the
//! list, so adding, deleting or reordering points (or changing Density)
//! leaves the other copies as they were. Clouds the Replica tools make get
//! the map; Assign Instance Ids writes it on any other Point Source.
use crate::{Item, Mesh, Result, Scene, Transform, TypedMap};
use glam::{DMat3, DMat4, DVec3};
use serde::{Deserialize, Serialize};

/// The cloud's per-point rotation map (vector3, XYZ angles in radians).
pub const ROTATION_MAP: &str = "Replica Rotation";
/// The cloud's per-point scale map (vector3; a mirror is a negative X).
pub const SCALE_MAP: &str = "Replica Scale";
/// The cloud's per-point pick among `Replicator::members` (weight1, an
/// index), for Mesh Paint Replica.
pub const MEMBER_MAP: &str = "Replica Member";
/// The cloud's per-point instance id (weight1, a whole number), kept by
/// point edits so a copy keeps its randoms when other points change.
pub const ID_MAP: &str = "Replica Id";
/// RP-6: what a Replica tool says with nothing to copy.
pub const NOTHING_TO_REPLICATE: &str = "Select an item to instance";
/// The name of an Instancer made from Add Item (issue #134).
pub const INSTANCER_NAME: &str = "Instancer";
/// Most copies one Replicator shows. Copies are drawn and rendered as
/// instances, so this is far above any one point cloud; past it the
/// Replicator panel says how many points are left out (hidden-limits A4,
/// was 1,048,576 with no note).
pub const MAX_COPIES: usize = 1 << 24;

/// Most light and camera copies before the Instancer tab warns (each is a
/// real light or camera in renders, unlike a mesh copy).
pub const LIGHT_COPY_WARNING: usize = 256;

/// Whether a Replicator can copy item `i`: a mesh, and with Any Item Type
/// on also a light, camera or plain locator (Replicators 2.0). Never an
/// Instancer, a generator, a Push Apart or an environment.
pub fn instanceable(i: &Item, any_item: bool) -> bool {
    if i.replicator.is_some() || i.makes_points() || i.environment.is_some() {
        return false;
    }
    i.is_mesh() || (any_item && (i.light.is_some() || i.camera.is_some() || i.is_plain_locator()))
}

/// What Replicator `rep`'s Prototype stands for: itself when it can be
/// copied, else (a group) its children that can.
fn prototype_members(scene: &Scene, rep: &Replicator) -> Vec<u64> {
    match scene.item(rep.prototype) {
        Some(p) if instanceable(p, rep.any_item) => vec![p.id],
        Some(p) => scene
            .items
            .iter()
            .filter(|i| i.parent == Some(p.id) && instanceable(i, rep.any_item))
            .map(|i| i.id)
            .collect(),
        None => Vec::new(),
    }
}

fn enabled_variant(scene: &Scene, rep: &Replicator, variant: &Variant) -> bool {
    variant.enabled
        && scene
            .item(variant.item)
            .is_some_and(|item| instanceable(item, rep.any_item))
}

/// The item IDs an override can pick for this Instancer.
pub fn copy_variant_items(scene: &Scene, rep: &Replicator) -> Vec<u64> {
    if !rep.variants.is_empty() {
        rep.variants
            .iter()
            .filter(|variant| enabled_variant(scene, rep, variant))
            .map(|variant| variant.item)
            .collect()
    } else if !rep.members.is_empty() {
        rep.members
            .iter()
            .copied()
            .filter(|id| scene.item(*id).is_some_and(|item| item.is_mesh()))
            .collect()
    } else {
        prototype_members(scene, rep)
    }
}

/// The variant list a Replicator's current prototype stands for, each at
/// weight 1: its mesh, a group's meshes, or the Mesh Paint `members`
/// (the Use Weights button fills the list with these).
pub fn variants_from_prototype(scene: &Scene, rep: &Replicator) -> Vec<Variant> {
    let ids: Vec<u64> = if !rep.members.is_empty() {
        rep.members.clone()
    } else {
        prototype_members(scene, rep)
    };
    ids.into_iter()
        .map(|item| Variant {
            item,
            ..Default::default()
        })
        .collect()
}

/// Whether Replicator `id`'s Point Source carries stable instance ids
/// ([`ID_MAP`]); without them ids follow point order.
pub fn has_stable_ids(scene: &Scene, id: u64) -> bool {
    scene
        .item(id)
        .and_then(|i| i.replicator.as_ref())
        .and_then(|r| scene.item(r.point_source))
        .is_some_and(|c| super::point_set::stable_ids(scene, c.id))
}

/// How many of the Replicator `id`'s points get no copy because of
/// `MAX_COPIES` (0 when all fit, or `id` isn't a Replicator).
pub fn copies_left_out(scene: &Scene, id: u64) -> usize {
    let Some(rep) = scene.item(id).and_then(|i| i.replicator.as_ref()) else {
        return 0;
    };
    scene.item(rep.point_source).map_or(0, |cloud| {
        let made = if cloud.makes_points() {
            super::point_set::count_of(scene, cloud.id)
        } else {
            cloud.mesh.read().as_read().point_count()
        };
        made.saturating_sub(MAX_COPIES)
    })
}

/// A Replicator's settings (RP-2), shown in Properties.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Replicator {
    /// The mesh whose points place the copies (the point cloud).
    pub point_source: u64,
    /// The item copied: a mesh item, or a group whose mesh members each
    /// point picks one of at random (with Any Item Type, lights, cameras
    /// and locators too).
    pub prototype: u64,
    /// Mesh Paint Replica (RP-7): several background meshes, one picked per
    /// point (the cloud's [`MEMBER_MAP`] says which); empty otherwise.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub members: Vec<u64>,
    /// Weighted variants (Replicators 2.0): the meshes the copies pick
    /// from, each with a weight. Empty: the Prototype (or its group, or
    /// `members`) as before.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub variants: Vec<Variant>,
    /// How each point picks among `variants`.
    #[serde(skip_serializing_if = "VariantPick::is_default")]
    pub pick: VariantPick,
    pub use_source_transforms: bool,
    /// Copies include the prototype's children.
    pub hierarchy: bool,
    /// Metres per axis.
    pub random_position: DVec3,
    /// Degrees per axis.
    pub random_rotation: DVec3,
    /// Percent per axis.
    pub random_scale: DVec3,
    pub uniform_scale: bool,
    /// Percent.
    pub base_scale: f64,
    pub snap_rotation: bool,
    /// Percent of points that get a copy in renders and exports.
    pub density: f64,
    /// Percent of points drawn in the viewport.
    pub display_density: f64,
    pub seed: u32,
    /// Any Item Type (Replicators 2.0): the Prototype, its group's members
    /// and variants may be lights, cameras and plain locators too, not
    /// only meshes. Native version 99.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub any_item: bool,
    /// Per-instance time (instance_time.rs). Native version 99.
    #[serde(skip_serializing_if = "super::instance_time::InstanceTime::is_default")]
    pub time: super::instance_time::InstanceTime,
    /// Single-copy overrides by instance id (instance_override.rs).
    /// Native version 99.
    #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub overrides: std::collections::BTreeMap<u64, super::instance_override::InstanceOverride>,
    /// Viewport level of detail (instance_lod.rs). Native version 99.
    #[serde(skip_serializing_if = "super::instance_lod::InstanceLod::is_default")]
    pub lod: super::instance_lod::InstanceLod,
}

impl Default for Replicator {
    fn default() -> Self {
        Self {
            point_source: 0,
            prototype: 0,
            members: Vec::new(),
            variants: Vec::new(),
            pick: VariantPick::default(),
            use_source_transforms: false,
            hierarchy: false,
            random_position: DVec3::ZERO,
            random_rotation: DVec3::ZERO,
            random_scale: DVec3::ZERO,
            uniform_scale: true,
            base_scale: 100.,
            snap_rotation: false,
            density: 100.,
            display_density: 100.,
            seed: 401,
            any_item: false,
            time: Default::default(),
            overrides: Default::default(),
            lod: Default::default(),
        }
    }
}

/// One weighted variant of a Replicator.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Variant {
    /// The mesh item copies of this variant show.
    pub item: u64,
    /// Relative share (Random pick): 2 shows twice as often as 1.
    pub weight: f64,
    /// Off: no point picks it (its share goes to the others).
    pub enabled: bool,
}

impl Default for Variant {
    fn default() -> Self {
        Self {
            item: 0,
            weight: 1.,
            enabled: true,
        }
    }
}

/// How a point picks among a Replicator's variants.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum VariantPick {
    /// At random from the Seed, in proportion to the weights.
    #[default]
    Random,
    /// The cloud's [`MEMBER_MAP`] value at the point (0 = first variant
    /// in use); points without one pick at random.
    PointMap,
    /// In turn by instance id: id 0 the first variant, id 1 the second...
    Sequential,
}

impl VariantPick {
    pub const ALL: [VariantPick; 3] = [
        VariantPick::Random,
        VariantPick::PointMap,
        VariantPick::Sequential,
    ];
    pub fn label(self) -> &'static str {
        match self {
            VariantPick::Random => "Random (Weighted)",
            VariantPick::PointMap => "Point Map",
            VariantPick::Sequential => "Sequential",
        }
    }
    fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// RP-Q1 (provisional): Snap Rotation's step.
pub const SNAP_STEP_DEGREES: f64 = 90.;

impl Replicator {
    pub fn validate(&self) -> Result<()> {
        let finite = [
            self.random_position,
            self.random_rotation,
            self.random_scale,
        ]
        .iter()
        .all(|v| v.is_finite())
            && self.base_scale.is_finite()
            && self.density.is_finite()
            && self.display_density.is_finite();
        if !finite {
            return Err("Instancer settings must be finite".into());
        }
        if !(0.0..=100.).contains(&self.density) || !(0.0..=100.).contains(&self.display_density) {
            return Err("Density is a percentage from 0 to 100".into());
        }
        if self
            .variants
            .iter()
            .any(|v| !v.weight.is_finite() || v.weight < 0.)
        {
            return Err("Variant weights are numbers from 0 up".into());
        }
        self.time.validate()?;
        self.lod.validate()?;
        for o in self.overrides.values() {
            o.validate()?;
        }
        Ok(())
    }
}

// ---------------------------------------------------------- tool options

/// RP-6: what a Replica tool replicates.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ReplicaSource {
    /// The selected (active) items, each its own Replicator.
    #[default]
    ActiveItem,
    SpecificItem,
    AllBackgroundMeshes,
    MeshLayerPreset,
    RandomPresets,
}
impl ReplicaSource {
    pub const ALL: [ReplicaSource; 5] = [
        ReplicaSource::ActiveItem,
        ReplicaSource::SpecificItem,
        ReplicaSource::AllBackgroundMeshes,
        ReplicaSource::MeshLayerPreset,
        ReplicaSource::RandomPresets,
    ];
    pub fn label(self) -> &'static str {
        match self {
            ReplicaSource::ActiveItem => "Active Item",
            ReplicaSource::SpecificItem => "Specific Item",
            ReplicaSource::AllBackgroundMeshes => "All Background Meshes",
            ReplicaSource::MeshLayerPreset => "Mesh Layer Preset",
            ReplicaSource::RandomPresets => "Random Presets",
        }
    }
    /// Built in the placement tools (RP-6; the others are provisional,
    /// RP-Q4).
    pub fn built(self) -> bool {
        self == ReplicaSource::ActiveItem
    }
}

/// RP-6: where a Replica tool's new group goes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ReplicaParent {
    /// At the root.
    #[default]
    Scene,
    /// Under the replicated item.
    Selected,
}
impl ReplicaParent {
    pub const ALL: [ReplicaParent; 2] = [ReplicaParent::Scene, ReplicaParent::Selected];
    pub fn label(self) -> &'static str {
        match self {
            ReplicaParent::Scene => "Scene",
            ReplicaParent::Selected => "Selected",
        }
    }
}

/// A Replica tool's Replica section (RP-6).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct ReplicaOptions {
    pub source: ReplicaSource,
    pub parent: ReplicaParent,
}

// ---------------------------------------------------------- copy ids

/// Evaluated copies get ids from here up, out of the document's reach.
const COPY_BASE: u64 = 1 << 62;
/// Copies per Replicator in the id space.
const COPY_BITS: u32 = 24;
/// The highest instance id a copy can keep as its own evaluated id (a
/// simulated copy's body is named by it).
pub const MAX_REPLICA_ID: u64 = (1 << COPY_BITS) - 1;

/// The evaluated scene's id of copy `k` of Replicator `replicator`.
pub fn copy_id(replicator: u64, k: usize) -> u64 {
    COPY_BASE | (replicator << COPY_BITS) | (k as u64 & ((1 << COPY_BITS) - 1))
}

/// The Replicator a copy in the evaluated scene belongs to; `None` for a
/// document item.
pub fn copy_replicator(id: u64) -> Option<u64> {
    (id >= COPY_BASE).then_some((id & !COPY_BASE) >> COPY_BITS)
}

// ---------------------------------------------------------- random

/// A repeatable value in [0, 1) for point `k`, channel `c` (splitmix64).
fn random(seed: u32, k: usize, c: u64) -> f64 {
    let mut z = (seed as u64)
        .wrapping_mul(0x9E37_79B9_7F4A_7C15)
        .wrapping_add((k as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9))
        .wrapping_add(c.wrapping_mul(0x94D0_49BB_1331_11EB));
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    (z >> 11) as f64 / (1u64 << 53) as f64
}

/// A repeatable value in [−1, 1].
fn signed(seed: u32, k: usize, c: u64) -> f64 {
    random(seed, k, c) * 2. - 1.
}

// ---------------------------------------------------------- points

/// Each point's transform in the cloud's own space: its position, and its
/// rotation and scale from the Replica maps when the cloud has them.
pub fn point_transforms(mesh: &Mesh) -> Vec<DMat4> {
    let maps = &mesh.attributes.typed_maps;
    let read = |name: &str, v: usize| -> Option<DVec3> {
        let x = maps.get(name)?.points.get(&(v as u32))?;
        (x.len() == 3).then(|| DVec3::new(x[0], x[1], x[2]))
    };
    (0..mesh.vertices.len())
        .map(|v| {
            Transform {
                translation: mesh.vertices[v],
                rotation: read(ROTATION_MAP, v).unwrap_or(DVec3::ZERO),
                scale: read(SCALE_MAP, v).unwrap_or(DVec3::ONE),
                zxy: false,
                order: None,
                shear: glam::DVec3::ZERO,
            }
            .matrix()
        })
        .collect()
}

// Replica Id is a numeric vertex map, so all stored ids must be exactly
// representable as f64 and within the range accepted by the reader.
const REPLICA_ID_LIMIT: u64 = 1 << 53;

/// Each point's instance id. Without an [`ID_MAP`] the id is the point's
/// index (scenes from before stable ids evaluate as they did). With one, a
/// point keeps its map value; a point without a usable value, or whose
/// value an earlier point already took (a duplicated point), gets the next
/// id above every id in use, in point order. At the storage limit, use
/// the lowest free ids.
pub fn point_ids(mesh: &Mesh) -> Vec<u64> {
    let n = mesh.vertices.len();
    let Some(map) = mesh.attributes.typed_maps.get(ID_MAP) else {
        return (0..n as u64).collect();
    };
    let value = |v: usize| -> Option<u64> {
        let x = *map.points.get(&(v as u32))?.first()?;
        (x.is_finite() && x >= 0. && x.fract() == 0. && x < REPLICA_ID_LIMIT as f64)
            .then_some(x as u64)
    };
    let mut taken = std::collections::HashSet::with_capacity(n);
    let mut ids: Vec<Option<u64>> = (0..n)
        .map(|v| value(v).filter(|id| taken.insert(*id)))
        .collect();
    let next = taken.iter().max().map_or(0, |m| m + 1);
    let fresh_ids = (next..REPLICA_ID_LIMIT).chain((0..next).filter(|id| !taken.contains(id)));
    for (id, fresh) in ids.iter_mut().filter(|i| i.is_none()).zip(fresh_ids) {
        *id = Some(fresh);
    }
    ids.into_iter().flatten().collect()
}

/// `mesh` with an [`ID_MAP`] holding [`point_ids`]: points that had a
/// usable id keep it, the others get theirs written. `None` when the map
/// already says exactly that.
pub fn with_ids(mesh: &Mesh) -> Option<Mesh> {
    let ids = point_ids(mesh);
    let points: std::collections::BTreeMap<u32, Vec<f64>> = ids
        .iter()
        .enumerate()
        .map(|(v, id)| (v as u32, vec![*id as f64]))
        .collect();
    if mesh
        .attributes
        .typed_maps
        .get(ID_MAP)
        .is_some_and(|m| m.points == points)
    {
        return None;
    }
    let mut out = mesh.clone();
    out.attributes
        .typed_maps
        .insert(ID_MAP.into(), id_map(points));
    Some(out)
}

fn id_map(points: std::collections::BTreeMap<u32, Vec<f64>>) -> TypedMap {
    TypedMap {
        kind: "weight1".into(),
        dimension: 1,
        zero_default: false,
        points,
        corners: Vec::new(),
    }
}

/// A points-only cloud of `places` (world matrices of the copies' pivots
/// with their rotation and scale).
pub fn cloud(places: &[Transform]) -> Mesh {
    let mut mesh = Mesh {
        vertices: places.iter().map(|t| t.translation).collect(),
        ..Default::default()
    };
    let map = |values: Vec<(u32, Vec<f64>)>| TypedMap {
        kind: "vector3".into(),
        dimension: 3,
        zero_default: false,
        points: values.into_iter().collect(),
        corners: Vec::new(),
    };
    let rotations = places
        .iter()
        .enumerate()
        .filter(|(_, t)| t.rotation != DVec3::ZERO)
        .map(|(v, t)| (v as u32, t.rotation.to_array().to_vec()))
        .collect::<Vec<_>>();
    let scales = places
        .iter()
        .enumerate()
        .filter(|(_, t)| t.scale != DVec3::ONE)
        .map(|(v, t)| (v as u32, t.scale.to_array().to_vec()))
        .collect::<Vec<_>>();
    mesh.attributes.typed_maps.insert(
        ID_MAP.into(),
        id_map(
            (0..places.len())
                .map(|v| (v as u32, vec![v as f64]))
                .collect(),
        ),
    );
    if !rotations.is_empty() {
        mesh.attributes
            .typed_maps
            .insert(ROTATION_MAP.into(), map(rotations));
    }
    if !scales.is_empty() {
        mesh.attributes
            .typed_maps
            .insert(SCALE_MAP.into(), map(scales));
    }
    mesh
}

/// One copy a Replicator makes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Copy {
    /// The point's stable instance id ([`point_ids`]).
    pub id: u64,
    /// The mesh item copied (the prototype, or the group member picked).
    pub source: u64,
    /// The copy's world matrix.
    pub world: DMat4,
    /// The copy's own offset from its point: its single-copy override,
    /// the Replicator's random position, rotation and scale and the
    /// prototype's own turn and size (`world` = cloud × point × `offset`,
    /// before any simulation; the cloud as the Instancer's own transform
    /// moves it, `replica_carry::points_world`).
    pub offset: DMat4,
}

/// The rotation and scale of `m` without its translation.
fn linear_only(m: DMat4) -> DMat4 {
    DMat4::from_mat3(DMat3::from_mat4(m))
}

/// Replicator `id`'s copies: for renders (`display` off, Density) or the
/// viewport (Display Density). Empty when its cloud or prototype is gone.
pub fn copies(scene: &Scene, id: u64, display: bool) -> Vec<Copy> {
    let Some((points, placed)) = place(scene, id, Some(display), None) else {
        return Vec::new();
    };
    let cloud_world = super::replica_carry::points_world(scene, id, points);
    // A simulated copy (physics stage 5) is where its body is.
    let simulated = !scene.physics_poses.is_empty();
    let pose = |c: &Copy| {
        (simulated && c.id <= MAX_REPLICA_ID)
            .then(|| scene.physics_poses.get(copy_id(id, c.id as usize)))
            .flatten()
    };
    placed
        .into_iter()
        .map(|(_, c)| Copy {
            world: pose(&c).unwrap_or(cloud_world * c.world),
            ..c
        })
        .filter(|c| c.world.is_finite())
        .collect()
}

/// For each point of `set`, the copy Replicator `rep` would put there
/// (every point, whatever the Density): the item copied and its matrix in
/// the set's space. Point operators read the copies' shapes from it
/// (push_apart.rs).
pub(crate) fn placements(
    scene: &Scene,
    rep: u64,
    set: &super::point_set::PointSet,
) -> Vec<Option<(u64, DMat4)>> {
    let mut out = vec![None; set.len()];
    if let Some((_, placed)) = place(scene, rep, None, Some(set)) {
        for (v, c) in placed {
            out[v] = Some((c.source, c.world));
        }
    }
    out
}

/// Replicator `id`'s copies as (point index, copy with its matrix in the
/// points' space), and the points' world matrix. `display`: Display
/// Density, Density, or every point (`None`). `given` points stand in for
/// the Point Source's own.
fn place(
    scene: &Scene,
    id: u64,
    display: Option<bool>,
    given: Option<&super::point_set::PointSet>,
) -> Option<(DMat4, Vec<(usize, Copy)>)> {
    let rep = scene.item(id).and_then(|i| i.replicator.as_deref())?;
    let cloud = scene
        .item(rep.point_source)
        .filter(|i| i.is_mesh() || i.makes_points())?;
    let proto = scene.item(rep.prototype);
    if proto.is_none() && rep.variants.is_empty() {
        return None;
    }
    // Weighted variants, when the Replicator has them: the enabled ones
    // whose item can be copied, with their weights.
    let in_use = |v: &Variant| enabled_variant(scene, rep, v);
    let weighted: Vec<(u64, f64)> = rep
        .variants
        .iter()
        .filter(|v| in_use(v))
        .map(|v| (v.item, v.weight))
        .collect();
    // Point Map values name a row of the variant list; a row that's off
    // or gone picks at random instead.
    let mut slot = 0;
    let rows: Vec<Option<usize>> = rep
        .variants
        .iter()
        .map(|v| {
            in_use(v).then(|| {
                slot += 1;
                slot - 1
            })
        })
        .collect();
    let members = if rep.variants.is_empty() {
        copy_variant_items(scene, rep)
    } else {
        weighted.iter().map(|(id, _)| *id).collect()
    };
    if members.is_empty() {
        return None;
    }
    let share = match display {
        Some(true) => rep.display_density / 100.,
        Some(false) => rep.density / 100.,
        None => 1.,
    };
    let seed = rep.seed;
    // The points: a mesh's own, or a generator's (in its source mesh's
    // space, with ids from what made them), as one point set.
    let own_set;
    let set = match given {
        Some(set) => set,
        None => {
            own_set = super::point_set::of_item(scene, cloud.id, MAX_COPIES)?;
            &own_set
        }
    };
    let cloud_world = set.world;
    // Cumulative weights for the Random pick (equal weights without
    // variants, which picks exactly as before).
    let mut cumulative: Vec<f64> = Vec::with_capacity(members.len());
    let mut total = 0.;
    for (i, _) in members.iter().enumerate() {
        total += weighted.get(i).map_or(1., |w| w.1);
        cumulative.push(total);
    }
    if total <= 0. {
        // Every weight 0: nothing to pick.
        return None;
    }
    let by_weight = |r: f64| -> usize {
        let at = r * total;
        cumulative
            .iter()
            .position(|c| at < *c)
            .unwrap_or(members.len() - 1)
    };
    let pick_mode = if rep.variants.is_empty() {
        VariantPick::PointMap
    } else {
        rep.pick
    };
    let mut out = Vec::with_capacity(set.len().min(MAX_COPIES));
    for (v, &id) in set.ids.iter().enumerate() {
        if out.len() >= MAX_COPIES {
            break;
        }
        // Randoms and Density follow the instance id, not the index.
        let k = id as usize;
        if share < 1. && random(seed, k, 0) >= share {
            continue;
        }
        let from_map = || {
            set.member_rows.get(v).copied().flatten().and_then(|i| {
                if rep.variants.is_empty() {
                    Some(i)
                } else {
                    rows.get(i).copied().flatten()
                }
            })
        };
        let pick = match pick_mode {
            VariantPick::Sequential => (id % members.len() as u64) as usize,
            VariantPick::PointMap => from_map().unwrap_or_else(|| by_weight(random(seed, k, 1))),
            VariantPick::Random => by_weight(random(seed, k, 1)),
        };
        let member = members[pick.min(members.len() - 1)];
        // A single-copy override: hidden, another variant, an offset.
        let tweak = rep.overrides.get(&id);
        if tweak.is_some_and(|o| o.hidden) {
            continue;
        }
        let member = tweak
            .and_then(|o| o.variant)
            .filter(|m| members.contains(m))
            .unwrap_or(member);
        let tweak = tweak.map_or(DMat4::IDENTITY, |o| o.matrix());
        let own = if rep.use_source_transforms {
            scene
                .world_matrix(member)
                .map_or(DMat4::IDENTITY, linear_only)
        } else {
            DMat4::IDENTITY
        };
        let offset = tweak * random_transform(rep, k) * own;
        out.push((
            v,
            Copy {
                id,
                source: member,
                world: set.local(v) * offset,
                offset,
            },
        ));
    }
    Some((cloud_world, out))
}

fn random_transform(rep: &Replicator, k: usize) -> DMat4 {
    let seed = rep.seed;
    let rp = rep.random_position;
    let offset = DVec3::new(
        signed(seed, k, 2) * rp.x,
        signed(seed, k, 3) * rp.y,
        signed(seed, k, 4) * rp.z,
    );
    let rr = rep.random_rotation;
    let mut angles = DVec3::new(
        signed(seed, k, 5) * rr.x,
        signed(seed, k, 6) * rr.y,
        signed(seed, k, 7) * rr.z,
    );
    if rep.snap_rotation {
        angles = (angles / SNAP_STEP_DEGREES).round() * SNAP_STEP_DEGREES;
    }
    let rs = rep.random_scale;
    let factor = if rep.uniform_scale {
        let u = signed(seed, k, 8);
        DVec3::new(u * rs.x, u * rs.x, u * rs.x)
    } else {
        DVec3::new(
            signed(seed, k, 8) * rs.x,
            signed(seed, k, 9) * rs.y,
            signed(seed, k, 10) * rs.z,
        )
    };
    let scale = (DVec3::ONE + factor / 100.) * (rep.base_scale / 100.);
    Transform {
        translation: offset,
        rotation: DVec3::new(
            angles.x.to_radians(),
            angles.y.to_radians(),
            angles.z.to_radians(),
        ),
        scale,
        zxy: false,
        order: None,
        shear: glam::DVec3::ZERO,
    }
    .matrix()
}

/// `scene` with every Replicator's copies added as Mesh Instance items
/// (ids from [`copy_id`]); `None` when it has no Replicator.
///
/// The last result for the view and for renders is kept (`ExpandMemo`)
/// and given again while the items, the time, the animation and the
/// simulation poses are as they were (Leo, 2026-12-07: a still or orbiting view of 20,000 copies
/// spent a quarter of every frame making them again). The copies read
/// nothing else of the scene. The memo's items are shared, not copied, and
/// keep their stamp, so the view's own caches see an unchanged list too.
pub fn expand(scene: &Scene, display: bool) -> Option<Scene> {
    if !scene.items.iter().any(|i| i.replicator.is_some()) {
        return None;
    }
    let slot = &EXPAND_MEMO[usize::from(display)];
    if let Ok(mut memo) = slot.lock()
        && let Some(memo) = memo.as_mut()
        && let Some(carried) = memo.answers(scene, display)
    {
        let mut out = scene.clone();
        out.items = memo.out.clone();
        out.carried = carried;
        return Some(out);
    }
    let out = expand_anew(scene, display)?;
    if let Ok(mut memo) = slot.lock() {
        *memo = Some(ExpandMemo {
            base: super::replica_carry::Base::new(scene.items.clone()),
            time: scene.time,
            animation: scene.animation.clone(),
            physics: scene.physics_poses.clone(),
            out: out.items.clone(),
        });
    }
    Some(out)
}

/// The last [`expand`] for renders (0) and for the view (1).
static EXPAND_MEMO: [std::sync::Mutex<Option<ExpandMemo>>; 2] =
    [std::sync::Mutex::new(None), std::sync::Mutex::new(None)];

/// What one [`expand`] read and made.
struct ExpandMemo {
    base: super::replica_carry::Base,
    time: crate::scene_time::SceneTime,
    animation: crate::animation::Animation,
    physics: crate::physics_items::PhysicsPoses,
    out: crate::scene_items::stamped_items::StampedItems,
}

impl ExpandMemo {
    /// Whether `scene` makes the same copies: its items equal (at once
    /// when the stamps match, else item by item, meshes by address
    /// first), the same time and the same animation (per-instance time).
    /// For the view (`display`) also when only an Instancer, its group or
    /// its cloud moved: the answer is what carries the copies along.
    fn answers(&mut self, scene: &Scene, display: bool) -> Option<super::replica_carry::Carried> {
        if self.time != scene.time || !self.physics.same_snapshot(&scene.physics_poses) {
            return None;
        }
        let items = self.base.items();
        let carried = if items.stamp() == scene.items.stamp() {
            Default::default()
        } else if display && scene.physics_poses.is_empty() {
            self.base.carry(scene)?
        } else if *items == scene.items {
            Default::default()
        } else {
            return None;
        };
        (self.animation == scene.animation).then_some(carried)
    }
}

/// [`expand`] without the memo.
pub(super) fn expand_anew(scene: &Scene, display: bool) -> Option<Scene> {
    let reps: Vec<u64> = scene
        .items
        .iter()
        .filter(|i| i.replicator.is_some())
        .map(|i| i.id)
        .collect();
    if reps.is_empty() {
        return None;
    }
    let mut out = scene.clone();
    let mut identities = crate::scene_items::stamped_items::ReplicaIdentities::default();
    for rep in reps {
        // A hidden Replicator (or a hiding parent) shows no copies.
        let Some(item) = scene.item(rep) else {
            continue;
        };
        if !scene.shows(item) {
            continue;
        }
        let Some(settings) = item.replicator.as_deref() else {
            continue;
        };
        let made = copies(scene, rep, display);
        // Per-instance time: each copy reads its prototype from the scene
        // posed at its own time (instance_time.rs).
        let (poses, times) = copy_poses(scene, &made, Some(settings));
        // A copy's evaluated id comes from its instance id, so it stays
        // put when other points come and go; children (and any id past
        // the id space) take free numbers above the copies' ids.
        // Ids past the id space (a generator's hashed ids) keep their low
        // bits, so they too stay put.
        let mut slots = Slots::new(made.iter().map(|c| c.id & Slots::MASK));
        if !settings.hierarchy {
            let at = |n: usize| times.get(n).map_or(scene, |t| poses.at(*t));
            push_flat_copies(
                &mut out,
                &mut identities,
                (rep, settings),
                made,
                &at,
                &mut slots,
            );
            continue;
        }
        for (n, copy) in made.into_iter().enumerate() {
            let at = times.get(n).map_or(scene, |t| poses.at(*t));
            let Some(source) = at.item(copy.source) else {
                continue;
            };
            let Ok(transform) =
                crate::duplicate_items::local_transform(DMat4::IDENTITY, copy.world)
            else {
                continue;
            };
            let Some(slot) = slots.take(Some(copy.id & Slots::MASK)) else {
                break;
            };
            let id = copy_id(rep, slot);
            let mut c = virtual_copy(at, source, id);
            c.transform = transform;
            c.parent = None;
            out.items.push(c);
            identities.insert(
                id,
                (
                    Some(copy.id),
                    copy_shading_random(settings.seed, rep, copy.id, None),
                ),
            );
            if settings.hierarchy
                && copy_children(at, source.id, id, |mut child, parent| {
                    let random = copy_shading_random(settings.seed, rep, copy.id, Some(child.id));
                    child.id = copy_id(rep, slots.take(None).ok_or(())?);
                    child.parent = Some(parent);
                    let id = child.id;
                    out.items.push(child);
                    identities.insert(id, (None, random));
                    Ok::<_, ()>(id)
                })
                .is_err()
            {
                break;
            }
        }
    }
    out.items.attach_replica_identities(identities);
    Some(out)
}

/// Below this many copies one thread makes them (no hand-off cost).
const PARALLEL_COPIES: usize = 4096;

/// Replicator `rep`'s copies without the prototype's children, made on
/// every core (a fluid's 200,000 particles made one by one took 0.4 s a
/// frame). The same items, ids and order as the one-by-one loop in
/// [`expand_anew`]: which copies get a slot is settled first, in order,
/// then the items are made side by side from one template per source
/// and pose (looking an item up takes the scene index's lock).
fn push_flat_copies<'s>(
    out: &mut Scene,
    identities: &mut crate::scene_items::stamped_items::ReplicaIdentities,
    (rep, settings): (u64, &Replicator),
    made: Vec<Copy>,
    at: &(dyn Fn(usize) -> &'s Scene + Sync),
    slots: &mut Slots,
) {
    use rayon::prelude::*;
    let parallel = made.len() >= PARALLEL_COPIES;
    // Per copy, its template: the source as a copy, from the scene at the
    // copy's time (one per distinct source and pose).
    let mut templates: Vec<Item> = Vec::new();
    let mut known: crate::fxhash::FxHashMap<(*const Scene, u64), Option<usize>> =
        Default::default();
    let of: Vec<Option<usize>> = (made.iter().enumerate())
        .map(|(n, copy)| {
            let scene = at(n);
            *known
                .entry((scene as *const Scene, copy.source))
                .or_insert_with(|| {
                    let source = scene.item(copy.source)?;
                    templates.push(virtual_copy(scene, source, 0));
                    Some(templates.len() - 1)
                })
        })
        .collect();
    let transform = |(n, copy): (usize, &Copy)| {
        of[n]?;
        crate::duplicate_items::local_transform(DMat4::IDENTITY, copy.world).ok()
    };
    let transforms: Vec<Option<Transform>> = if parallel {
        made.par_iter().enumerate().map(transform).collect()
    } else {
        made.iter().enumerate().map(transform).collect()
    };
    // Slots in order: a copy that can't be placed takes none.
    let mut placed: Vec<(usize, u64, Transform)> = Vec::with_capacity(made.len());
    for (n, t) in transforms.into_iter().enumerate() {
        let Some(t) = t else { continue };
        let Some(slot) = slots.take(Some(made[n].id & Slots::MASK)) else {
            break;
        };
        placed.push((n, copy_id(rep, slot), t));
    }
    let item = |&(n, id, ref t): &(usize, u64, Transform)| {
        let mut c = templates[of[n].unwrap_or_default()].clone();
        c.id = id;
        c.transform = t.clone();
        c.parent = None;
        c
    };
    let items: Vec<Item> = if parallel {
        placed.par_iter().map(item).collect()
    } else {
        placed.iter().map(item).collect()
    };
    out.items.reserve(items.len());
    identities.reserve(items.len());
    for ((n, id, _), c) in placed.into_iter().zip(items) {
        out.items.push(c);
        let instance = made[n].id;
        identities.insert(
            id,
            (
                Some(instance),
                copy_shading_random(settings.seed, rep, instance, None),
            ),
        );
    }
}

pub(crate) fn copy_poses<'a>(
    scene: &'a Scene,
    copies: &[Copy],
    settings: Option<&Replicator>,
) -> (super::instance_time::Poses<'a>, Vec<crate::time_tick::Tick>) {
    let timing = settings
        .filter(|settings| !settings.time.is_default() && !scene.animation.channels.is_empty());
    let times = timing.map_or_else(Vec::new, |settings| {
        copies
            .iter()
            .map(|copy| {
                settings.time.copy_time(scene, |channel| {
                    random(settings.seed, copy.id as usize, channel)
                })
            })
            .collect()
    });
    super::instance_time::Poses::new(scene, &times)
}

/// The shading random id of evaluated item `shown` (RP2-Q12): a copy of
/// an Instancer gets its own number from the Instancer's Seed and its id
/// (so it keeps it while points elsewhere change, with stable ids); any
/// other item 0. Cycles' Object Info Random is this over `u32::MAX`, read
/// by the Variation Texture's Particle source.
pub fn shading_random(scene: &Scene, shown: u64) -> u32 {
    scene
        .items
        .replica_identity(shown)
        .map_or(0, |(_, random)| random)
}

fn copy_shading_random(seed: u32, rep: u64, instance: u64, child: Option<u64>) -> u32 {
    // Use the full instance id. The evaluated item slot can change when
    // another visible point shares the same low bits.
    let key = instance ^ rep.rotate_left(24) ^ u64::from(seed).rotate_left(40);
    let key = child.map_or(key, |id| key.rotate_left(13) ^ id);
    let r = crate::vertex_map_texture::random01(key ^ 0x5EED_0FC0_91E5);
    ((r * f64::from(u32::MAX)) as u32).max(1)
}

/// The instance id of the copy the evaluated scene shows as item
/// `shown` (`display`: the viewport's copies or the render's), for picking
/// one copy; `None` for a prototype's child copy or no copy. Mirrors how
/// [`expand`] numbers copies.
pub fn copy_instance(scene: &Scene, shown: u64, display: bool) -> Option<u64> {
    if let Some((instance, _)) = scene.items.replica_identity(shown) {
        return instance;
    }
    let rep = copy_replicator(shown)?;
    let item = scene.item(rep)?;
    let hierarchy = item.replicator.as_ref().is_some_and(|r| r.hierarchy);
    let made = copies(scene, rep, display);
    let mut slots = Slots::new(made.iter().map(|c| c.id & Slots::MASK));
    for copy in made {
        if scene.item(copy.source).is_none()
            || crate::duplicate_items::local_transform(DMat4::IDENTITY, copy.world).is_err()
        {
            continue;
        }
        if copy_id(rep, slots.take(Some(copy.id & Slots::MASK))?) == shown {
            return Some(copy.id);
        }
        if hierarchy {
            let mut stack = vec![copy.source];
            while let Some(at) = stack.pop() {
                for child in scene.items.iter().filter(|c| c.parent == Some(at)) {
                    slots.take(None)?;
                    stack.push(child.id);
                }
            }
        }
    }
    None
}

/// Copy numbers within one Replicator's part of the id space: an instance
/// id is its own number when it fits and is free; anything else takes the
/// next free number above the instance ids.
struct Slots {
    used: std::collections::HashSet<usize>,
    next: usize,
}

impl Slots {
    const LIMIT: usize = 1 << COPY_BITS;
    const MASK: u64 = (1 << COPY_BITS) - 1;

    fn new(ids: impl Iterator<Item = u64>) -> Self {
        let max = ids
            .filter(|id| (*id as usize) < Self::LIMIT)
            .max()
            .map_or(0, |m| m as usize + 1);
        Self {
            used: Default::default(),
            next: max,
        }
    }

    fn take(&mut self, wanted: Option<u64>) -> Option<usize> {
        if let Some(id) = wanted.map(|w| w as usize)
            && id < Self::LIMIT
            && self.used.insert(id)
        {
            return Some(id);
        }
        // Hierarchy can exhaust the slots even when the number of roots fits.
        while self.used.len() < Self::LIMIT {
            let n = self.next % Self::LIMIT;
            self.next += 1;
            if self.used.insert(n) {
                return Some(n);
            }
        }
        None
    }
}

/// Copies the prototype's descendants in scene order under their copied parents.
pub(crate) fn copy_children<E>(
    scene: &Scene,
    source: u64,
    root: u64,
    mut insert: impl FnMut(crate::Item, u64) -> std::result::Result<u64, E>,
) -> std::result::Result<(), E> {
    let mut parents = vec![(source, root)];
    let mut index = 0;
    while let Some(&(source, parent)) = parents.get(index) {
        index += 1;
        for child in scene
            .items
            .iter()
            .filter(|child| child.parent == Some(source))
        {
            let id = insert(virtual_copy(scene, child, child.id), parent)?;
            parents.push((child.id, id));
        }
    }
    Ok(())
}

/// A copy of `item` as the evaluated scene shows it: a Mesh Instance of
/// what it shows (or a plain copy of a non-mesh item).
pub(crate) fn virtual_copy(scene: &Scene, item: &Item, id: u64) -> crate::Item {
    let mut c = item.clone();
    c.id = id;
    c.visible = true;
    c.hides_children = false;
    c.source_id = None;
    c.usd_origin = None;
    c.source_display_name = None;
    c.mesh_stack = None;
    if item.is_mesh() {
        c.instance_of = Some(scene.instance_source(item.id).unwrap_or(item.id));
    }
    c
}

// ---------------------------------------------------------- boxes

/// RP-3: a wire box over `mesh`'s bounds, as twelve two-point lines; the
/// same shared box for every copy of one mesh (so the viewport keeps one
/// GPU copy).
pub fn box_lines(mesh: &crate::Shared<Mesh>) -> crate::MeshSlot {
    let slot = mesh.derived(|m| BoxLines(crate::MeshSlot::from(box_mesh(m))));
    slot.0.clone()
}
struct BoxLines(crate::MeshSlot);

pub(super) fn box_mesh(m: &Mesh) -> Mesh {
    let (lo, hi) = m
        .vertices
        .iter()
        .fold(None, |b: Option<(DVec3, DVec3)>, p| {
            Some(b.map_or((*p, *p), |(lo, hi)| (lo.min(*p), hi.max(*p))))
        })
        .unwrap_or((DVec3::splat(-0.05), DVec3::splat(0.05)));
    let corner = |i: usize| {
        DVec3::new(
            if i & 1 == 0 { lo.x } else { hi.x },
            if i & 2 == 0 { lo.y } else { hi.y },
            if i & 4 == 0 { lo.z } else { hi.z },
        )
    };
    let mut out = Mesh {
        vertices: (0..8).map(corner).collect(),
        ..Default::default()
    };
    for (a, b) in [
        (0, 1),
        (2, 3),
        (4, 5),
        (6, 7),
        (0, 2),
        (1, 3),
        (4, 6),
        (5, 7),
        (0, 4),
        (1, 5),
        (2, 6),
        (3, 7),
    ] {
        out.faces.push(crate::Face {
            vertices: vec![a, b],
            uv: None,
            material: String::new(),
            smooth: false,
            part: None,
            material_label: None,
        });
        out.attributes
            .representations
            .push(crate::PolygonRepresentation::Polyline {
                closed: false,
                curve: crate::curves::CurveKind::Line,
            });
    }
    out
}

/// `scene` (an evaluated scene) with the copies of every Replicator that
/// `shaded` turns down drawn as wire boxes of their prototype; `None` when
/// nothing changes.
pub fn boxed(scene: &Scene, shaded: impl Fn(u64) -> bool) -> Option<Scene> {
    let stamp = scene.items.stamp();
    let copies = mesh_copies(scene, stamp);
    let boxed: Vec<u64> = copies
        .owners
        .iter()
        .copied()
        .filter(|&r| !shaded(r))
        .collect();
    if boxed.is_empty() {
        return None;
    }
    // The last answer is given again while the items are the same list
    // (an unchanged `expand` keeps its stamp) and the same Replicators are
    // boxed: making 20,000 boxes copied the whole item list every frame.
    if let Ok(memo) = BOXED_MEMO.lock()
        && let Some((s, b, items)) = memo.as_ref()
        && *s == stamp
        && *b == boxed
    {
        let mut out = scene.clone();
        out.items = items.clone();
        return Some(out);
    }
    let mut out = scene.clone();
    // Copies of one prototype share one box.
    let mut made: crate::fxhash::FxHashMap<usize, crate::MeshSlot> = Default::default();
    for &(n, owner) in &copies.items {
        if boxed.binary_search(&owner).is_err() {
            continue;
        }
        let item = &mut out.items[n];
        item.mesh = made
            .entry(item.mesh.cache_id())
            .or_insert_with(|| box_lines(item.mesh.shared()))
            .clone();
        item.subdivision = None;
        item.instance_of = None;
    }
    if let Ok(mut memo) = BOXED_MEMO.lock() {
        *memo = Some((stamp, boxed, out.items.clone()));
    }
    Some(out)
}

/// The Replicator copies among a scene's items that are meshes.
struct MeshCopies {
    /// Their indexes and Replicators.
    items: Vec<(usize, u64)>,
    /// Those Replicators, sorted, each once.
    owners: Vec<u64>,
}

/// `scene`'s mesh copies, found once per item list (`stamp`): walking
/// 88,000 items for them took most of a frame's scene preparation.
fn mesh_copies(scene: &Scene, stamp: u64) -> std::sync::Arc<MeshCopies> {
    static MEMO: std::sync::Mutex<Option<(u64, std::sync::Arc<MeshCopies>)>> =
        std::sync::Mutex::new(None);
    if let Ok(memo) = MEMO.lock()
        && let Some((s, copies)) = memo.as_ref()
        && *s == stamp
    {
        return copies.clone();
    }
    let items: Vec<(usize, u64)> = scene
        .items
        .iter()
        .enumerate()
        .filter_map(|(n, i)| {
            let owner = copy_replicator(i.id)?;
            i.is_mesh().then_some((n, owner))
        })
        .collect();
    let owners: std::collections::BTreeSet<u64> = items.iter().map(|c| c.1).collect();
    let owners = owners.into_iter().collect();
    let copies = std::sync::Arc::new(MeshCopies { items, owners });
    if let Ok(mut memo) = MEMO.lock() {
        *memo = Some((stamp, copies.clone()));
    }
    copies
}

/// The last [`boxed`]: the items' stamp, the boxed Replicators, the result.
type BoxedMemo = (
    u64,
    Vec<u64>,
    crate::scene_items::stamped_items::StampedItems,
);
static BOXED_MEMO: std::sync::Mutex<Option<BoxedMemo>> = std::sync::Mutex::new(None);

// ---------------------------------------------------------- making one

/// A new empty item named `name` (a template for the three items).
fn blank(template: &Item, id: u64, name: String) -> crate::Item {
    let mut i = template.clone();
    i.id = id;
    i.name = name;
    i.visible = true;
    i.hides_children = false;
    i.transform = Transform::default();
    i.mesh = Mesh::default().into();
    i.parent = None;
    i.source_id = None;
    i.usd_origin = None;
    i.source_display_name = None;
    i.subdivision = None;
    i.backdrop = None;
    i.camera = None;
    i.light = None;
    i.texture = None;
    i.locator = None;
    i.environment = None;
    i.common = Default::default();
    i.elements = Default::default();
    i.mesh_stack = None;
    i.kit = None;
    i.instance_of = None;
    i.replicator = None;
    i.generator = None;
    i.push_apart = None;
    i
}

/// The three items of a new Replicator of `prototype` (RP-1): the group,
/// the hidden cloud with a point per `places` entry (world matrices of the
/// copies) and the Replicator. Added at the end of the item list; the
/// selection is left alone. Returns the Replicator's id.
pub(crate) fn add(
    scene: &mut Scene,
    prototype: u64,
    places: &[DMat4],
    options: ReplicaOptions,
    ids: &mut crate::duplicate_items::Ids,
) -> Result<u64> {
    if !options.source.built() {
        return Err(format!(
            "Instancer Source {} isn't built yet; use Active Item",
            options.source.label()
        ));
    }
    let proto = scene.item(prototype).ok_or(NOTHING_TO_REPLICATE)?.clone();
    if scene.items.len() + 3 > crate::MAX_SCENE_ITEMS {
        return Err("Scene item/identity budget exhausted".into());
    }
    if places.len() > MAX_COPIES {
        return Err(format!("Too many copies ({})", places.len()));
    }
    let world = scene.world_matrix(prototype)?;
    // Each point is the copy's pivot with its own rotation and scale: the
    // placement applied to the prototype's pivot, without the prototype's
    // own rotation and scale (Use Source Transforms adds them back).
    let pivot = DMat4::from_translation(world.w_axis.truncate());
    let mut transforms = Vec::with_capacity(places.len());
    for place in places {
        let at = *place * world * linear_only(world).inverse();
        let m = if at.is_finite() { at } else { *place * pivot };
        transforms.push(crate::duplicate_items::local_transform(DMat4::IDENTITY, m)?);
    }
    let name = |scene: &Scene, base: String| scene.free_name(&base);
    let group_id = ids.take()?;
    let cloud_id = ids.take()?;
    let rep_id = ids.take()?;
    let group_name = name(scene, format!("{} Instancer", proto.name));
    let mut group = blank(&proto, group_id, group_name);
    group.locator = Some(crate::locator::LocatorKind::Group);
    if options.parent == ReplicaParent::Selected {
        // Under the replicated item, kept where it is in the world.
        group.parent = Some(prototype);
        group.transform = crate::duplicate_items::local_transform(world, DMat4::IDENTITY)?;
    }
    let cloud_name = name(scene, format!("{} (Point Cloud)", proto.name));
    let mut cloud_item = blank(&proto, cloud_id, cloud_name);
    cloud_item.mesh = cloud(&transforms).into();
    cloud_item.parent = Some(group_id);
    cloud_item.visible = false;
    let rep_name = name(scene, format!("{} (Instancer)", proto.name));
    let mut rep = blank(&proto, rep_id, rep_name);
    rep.parent = Some(group_id);
    rep.replicator = Some(Box::new(Replicator {
        point_source: cloud_id,
        prototype,
        ..Default::default()
    }));
    scene.items.extend([group, cloud_item, rep]);
    Ok(rep_id)
}

/// RP-7 Mesh Paint Replica: one Replicator for a stroke's copies
/// (`placed`: the background mesh each copy shows and its world matrix),
/// named after the first background mesh. With several, the cloud records
/// which one each point shows. Symmetry adds each copy's mirror.
pub(crate) fn add_painted(
    scene: &mut Scene,
    sources: &[u64],
    placed: &[(u64, DMat4)],
    symmetry: crate::Symmetry,
    target: u64,
    ids: &mut crate::duplicate_items::Ids,
) -> Result<u64> {
    let first = *sources.first().ok_or(NOTHING_TO_REPLICATE)?;
    let proto = scene.item(first).ok_or(NOTHING_TO_REPLICATE)?.clone();
    let target_world = scene.world_matrix(target)?;
    let mirror = symmetry.normal().map(|n| {
        let outer = DMat3::from_cols(n * n.x, n * n.y, n * n.z);
        let reflect = DMat4::from_mat3(DMat3::IDENTITY - 2. * outer);
        let shift = DMat4::from_translation(n * (2. * symmetry.offset));
        target_world * shift * reflect * target_world.inverse()
    });
    let mut places: Vec<(usize, DMat4)> = Vec::new();
    for &(source, m) in placed {
        let index = sources.iter().position(|s| *s == source).unwrap_or(0);
        places.push((index, m));
        if let Some(r) = mirror {
            places.push((index, r * m));
        }
    }
    if places.len() > MAX_COPIES {
        return Err(format!("Too many copies ({})", places.len()));
    }
    let transforms: Vec<Transform> = places
        .iter()
        .map(|(_, m)| crate::duplicate_items::local_transform(DMat4::IDENTITY, *m))
        .collect::<Result<_>>()?;
    let mut cloud_mesh = cloud(&transforms);
    if sources.len() > 1 {
        cloud_mesh.attributes.typed_maps.insert(
            MEMBER_MAP.into(),
            TypedMap {
                kind: "weight1".into(),
                dimension: 1,
                zero_default: false,
                points: places
                    .iter()
                    .enumerate()
                    .map(|(v, (i, _))| (v as u32, vec![*i as f64]))
                    .collect(),
                corners: Vec::new(),
            },
        );
    }
    let group_id = ids.take()?;
    let cloud_id = ids.take()?;
    let rep_id = ids.take()?;
    let group_name = scene.free_name(&format!("{} Instancer", proto.name));
    let mut group = blank(&proto, group_id, group_name);
    group.locator = Some(crate::locator::LocatorKind::Group);
    let cloud_name = scene.free_name(&format!("{} (Point Cloud)", proto.name));
    let mut cloud_item = blank(&proto, cloud_id, cloud_name);
    cloud_item.mesh = cloud_mesh.into();
    cloud_item.parent = Some(group_id);
    cloud_item.visible = false;
    let rep_name = scene.free_name(&format!("{} (Instancer)", proto.name));
    let mut rep = blank(&proto, rep_id, rep_name);
    rep.parent = Some(group_id);
    rep.replicator = Some(Box::new(Replicator {
        point_source: cloud_id,
        prototype: first,
        members: if sources.len() > 1 {
            sources.to_vec()
        } else {
            Vec::new()
        },
        ..Default::default()
    }));
    scene.items.extend([group, cloud_item, rep]);
    Ok(rep_id)
}

/// RP-5 Freeze Replicator (PROVISIONAL RP-Q2): Replicator `id` becomes one
/// Mesh Instance per copy (Density's share) in its group, named after the
/// prototype; the Replicator and its point cloud go (the cloud only when
/// it sits in the same group). Returns the group's id.
pub(crate) fn freeze(
    scene: &mut Scene,
    evaluated: &Scene,
    id: u64,
    ids: &mut crate::duplicate_items::Ids,
) -> Result<u64> {
    let item = scene
        .item(id)
        .filter(|i| i.replicator.is_some())
        .ok_or("Select an Instancer to freeze")?
        .clone();
    let rep = item.replicator.as_deref().cloned().unwrap_or_default();
    let made = copies(evaluated, id, false);
    let group = match item.parent {
        Some(g) => g,
        None => {
            let gid = ids.take()?;
            let name = scene.free_name(&format!("{} Instances", item.name));
            let mut g = blank(&item, gid, name);
            g.locator = Some(crate::locator::LocatorKind::Group);
            scene.items.push(g);
            gid
        }
    };
    let group_world = item
        .parent
        .map_or(Ok(DMat4::IDENTITY), |parent| evaluated.world_matrix(parent))?;
    if scene.items.len() + made.len() > crate::MAX_SCENE_ITEMS {
        return Err(format!("Too many copies ({} items)", made.len()));
    }
    let mut new_items = Vec::with_capacity(made.len());
    let (poses, times) = copy_poses(evaluated, &made, Some(&rep));
    let mut taken: std::collections::BTreeSet<String> =
        scene.items.iter().map(|i| i.name.clone()).collect();
    for (index, copy) in made.iter().enumerate() {
        if scene.items.len() + new_items.len() >= crate::MAX_SCENE_ITEMS {
            return Err("Too many items in the copied hierarchy".into());
        }
        let posed = times.get(index).map_or(evaluated, |time| poses.at(*time));
        let source = posed.item(copy.source).ok_or("The prototype is gone")?;
        let root = ids.take()?;
        let mut c = virtual_copy(posed, source, root);
        c.parent = Some(group);
        c.transform = crate::duplicate_items::local_transform(group_world, copy.world)?;
        // "proto (2)", "proto (3)", ... after the names already taken.
        c.name = frozen_name(&source.name, &mut taken);
        new_items.push(c);
        if rep.hierarchy {
            copy_children(posed, source.id, root, |mut child, parent| {
                if scene.items.len() + new_items.len() >= crate::MAX_SCENE_ITEMS {
                    return Err("Too many items in the copied hierarchy".to_owned());
                }
                let id = ids.take()?;
                child.id = id;
                child.parent = Some(parent);
                child.name = frozen_name(&child.name, &mut taken);
                new_items.push(child);
                Ok(id)
            })?;
        }
    }
    let cloud_goes = scene.item(rep.point_source).is_some_and(|c| {
        // A Surface Generator stays: other Instancers may read it.
        c.parent == item.parent
            && item.parent.is_some()
            && !c.makes_points()
            && !scene.items.iter().any(|other| {
                other.id != id
                    && (other.replicator.as_ref().is_some_and(|r| {
                        r.point_source == c.id
                            || r.prototype == c.id
                            || r.members.contains(&c.id)
                            || r.variants.iter().any(|v| v.item == c.id)
                            || r.lod.proxy == c.id
                    }) || other.generator.as_ref().is_some_and(|g| g.source == c.id)
                        || other.push_apart.as_ref().is_some_and(|p| p.input == c.id)
                        || other.parent == Some(c.id)
                        || other.instance_of == Some(c.id))
            })
    });
    scene
        .items
        .retain(|i| i.id != id && !(cloud_goes && i.id == rep.point_source));
    scene.items.extend(new_items);
    scene.sync_instances(None);
    Ok(group)
}

fn frozen_name(base: &str, taken: &mut std::collections::BTreeSet<String>) -> String {
    (2..)
        .map(|n| format!("{base} ({n})"))
        .find(|name| taken.insert(name.clone()))
        .unwrap_or_else(|| base.to_owned())
}

impl Scene {
    /// Add Item > Instancer (issue #134): an empty Replicator at the end of
    /// the item list, at the origin, with no Point Source or Prototype yet
    /// (picked in Properties; it shows nothing until both are set). The
    /// selection is left alone. Returns its id.
    pub fn add_replicator(&mut self) -> Result<u64> {
        if self.next_id >= u64::MAX - 1 || self.items.len() >= crate::MAX_SCENE_ITEMS {
            return Err("Scene item/identity budget exhausted".into());
        }
        let name = self.free_name(INSTANCER_NAME);
        let id = self.next_id;
        self.next_id += 1;
        self.items.push(crate::Item::from(crate::ItemData {
            id,
            name,
            visible: true,
            transform: Transform::default(),
            transform_stack: None,
            mesh: Mesh::default().into(),
            parent: None,
            source_id: None,
            source_display_name: None,
            subdivision: None,
            backdrop: None,
            camera: None,
            light: None,
            texture: None,
            locator: None,
            falloff: None,
            environment: None,
            common: Default::default(),
            elements: Default::default(),
            hides_children: false,
            mesh_stack: None,
            kit: None,
            volume: None,
            splats: None,
            instance_of: None,
            replicator: Some(Box::default()),
            multires: None,
            usd_origin: None,
            reference: None,
            generator: None,
            push_apart: None,
        }));
        Ok(id)
    }
}

// ---------------------------------------------------------- convert

/// The world placement of `source`'s mesh on each of `targets` that is a
/// copy of it, and why each other one isn't (best_fit.rs).
pub fn fit_copies(scene: &Scene, source: u64, targets: &[u64]) -> (Vec<(u64, DMat4)>, Vec<String>) {
    let mesh_of = |id: u64| {
        let shown = scene.instance_source(id).unwrap_or(id);
        scene.item(shown).map(|i| i.mesh.vertices.clone())
    };
    let Some(src) = mesh_of(source) else {
        return (Vec::new(), vec!["the mesh to keep is gone".into()]);
    };
    let mut fits = Vec::new();
    let mut skipped = Vec::new();
    for &t in targets {
        let Some(item) = scene.item(t) else { continue };
        let name = item.name.clone();
        let why = (|| -> std::result::Result<DMat4, String> {
            if !item.is_mesh() {
                return Err("not a mesh".into());
            }
            if scene.items.iter().any(|i| i.parent == Some(t)) {
                return Err("has children".into());
            }
            if scene.items.iter().any(|i| i.instance_of == Some(t)) {
                return Err("other items are instances of it".into());
            }
            let dst = mesh_of(t).ok_or("no mesh")?;
            if dst.len() != src.len() || src.is_empty() {
                return Err(format!("{} points, not {}", dst.len(), src.len()));
            }
            let world = scene.world_matrix(t).map_err(|e| e.to_string())?;
            let picks = crate::best_fit::sample(src.len(), crate::best_fit::SAMPLE_CAP);
            let a: Vec<DVec3> = picks.iter().map(|&i| src[i]).collect();
            let b: Vec<DVec3> = picks
                .iter()
                .map(|&i| world.transform_point3(dst[i]))
                .collect();
            let fit = crate::best_fit::best_fit(&a, &b, true).ok_or("no points")?;
            if fit.reflected {
                return Err("mirrored".into());
            }
            if fit.relative_error() > crate::best_fit::TOLERANCE || fit.scale <= 0. {
                return Err("a different shape".into());
            }
            Ok(fit.matrix)
        })();
        match why {
            Ok(m) => fits.push((t, m)),
            Err(e) => skipped.push(format!("{name}: {e}")),
        }
    }
    (fits, skipped)
}

// ---------------------------------------------------------- editor

impl crate::Editor {
    /// The Replicator the selection names: a selected Replicator item, or
    /// the one inside a selected group.
    fn selected_replicator(&self) -> Option<u64> {
        let id = self.scene.selection.item?;
        let item = self.scene.item(id)?;
        if item.replicator.is_some() {
            return Some(id);
        }
        self.scene
            .items
            .iter()
            .find(|i| i.parent == Some(id) && i.replicator.is_some())
            .map(|i| i.id)
    }

    /// RP-5 Freeze Replicator on the selected Replicator, one undo step;
    /// the new group ends up selected.
    pub(crate) fn freeze_replicator(&mut self) -> Result<()> {
        self.require_idle()?;
        let id = self
            .selected_replicator()
            .ok_or("Select an Instancer to freeze")?;
        let before = self.scene.clone();
        let mut scene = self.scene.clone();
        let mut ids = crate::duplicate_items::Ids::starting(scene.next_id.max(self.next_item_id));
        let evaluated = self.before_replicators(crate::evaluate::Purpose::Final);
        let group = freeze(&mut scene, &evaluated, id, &mut ids)?;
        scene.next_id = ids.next();
        scene.select_item(Some(group));
        self.commit_replicator_edit(scene, before, "Freeze Instancer")
    }

    /// Assign Instance Ids on the selected Replicator's Point Source, one
    /// undo step: every point gets a stable id in the cloud's [`ID_MAP`]
    /// (points with one keep it), so the copies keep their randoms when
    /// points are added, deleted or reordered later.
    pub(crate) fn assign_replica_ids(&mut self) -> Result<()> {
        self.require_idle()?;
        let id = self
            .selected_replicator()
            .ok_or("Select an Instancer to give its points ids")?;
        let cloud = self
            .scene
            .item(id)
            .and_then(|i| i.replicator.as_ref())
            .map(|r| r.point_source)
            .and_then(|c| self.scene.item(c))
            .filter(|c| c.is_mesh())
            .ok_or("The Instancer has no Point Source")?;
        let cloud_id = cloud.id;
        let Some(mesh) = with_ids(&cloud.mesh) else {
            return Ok(());
        };
        let before = self.scene.clone();
        let mut scene = self.scene.clone();
        if let Some(c) = scene.item_mut(cloud_id) {
            c.mesh = mesh.into();
        }
        self.commit_replicator_edit(scene, before, "Assign Instance Ids")
    }

    /// Convert to Instancer (best_fit.rs): the primary
    /// selected mesh is the prototype; every other selected mesh with the
    /// same points (moved, turned, uniformly scaled, even when baked into
    /// its vertices) becomes a point of one new Replicator and goes. One
    /// undo step; the Replicator ends up selected. Mirrored, different or
    /// parenting meshes are left as they are and counted in the undo
    /// label.
    pub(crate) fn convert_to_replicator(&mut self) -> Result<()> {
        self.require_idle()?;
        let source = self
            .scene
            .selection
            .item
            .filter(|id| self.scene.item(*id).is_some_and(|i| i.is_mesh()))
            .ok_or("Select the copies, then the mesh to keep, last")?;
        let targets: Vec<u64> = self
            .scene
            .selection
            .also
            .iter()
            .copied()
            .filter(|t| *t != source)
            .collect();
        if targets.is_empty() {
            return Err("Select the copies too, not only the mesh to keep".into());
        }
        let (fits, skipped) = fit_copies(&self.scene, source, &targets);
        if fits.is_empty() {
            return Err(format!(
                "None of the selected meshes is a copy of the mesh to keep ({})",
                skipped.join("; ")
            ));
        }
        let before = self.scene.clone();
        let mut scene = self.scene.clone();
        let world = scene.world_matrix(source)?;
        let inverse = world.inverse();
        let places: Vec<DMat4> = fits.iter().map(|(_, m)| *m * inverse).collect();
        let gone: Vec<u64> = fits.iter().map(|(t, _)| *t).collect();
        scene.delete_items(&gone, crate::item_delete::ChildrenOnDelete::MoveToRoot)?;
        let mut ids = crate::duplicate_items::Ids::starting(scene.next_id.max(self.next_item_id));
        let rep = add(
            &mut scene,
            source,
            &places,
            ReplicaOptions::default(),
            &mut ids,
        )?;
        // The copies keep the look of the meshes they replace: the
        // prototype's own rotation and scale go on top of each point.
        if let Some(r) = scene.item_mut(rep).and_then(|i| i.replicator.as_mut()) {
            r.use_source_transforms = true;
        }
        scene.next_id = ids.next();
        scene.select_item(Some(rep));
        let label = if skipped.is_empty() {
            "Convert to Instancer".to_string()
        } else {
            format!("Convert to Instancer ({} skipped)", skipped.len())
        };
        self.commit_replicator_edit(scene, before, &label)
    }

    /// RP-2: Replicator `item`'s settings, one undo step.
    pub(crate) fn set_replicator(&mut self, item: u64, settings: Replicator) -> Result<()> {
        self.require_idle()?;
        settings.validate()?;
        let before = self.scene.clone();
        let mut scene = self.scene.clone();
        let target = scene
            .item_mut(item)
            .filter(|i| i.replicator.is_some())
            .ok_or("That item isn't an Instancer")?;
        if target.replicator.as_deref() == Some(&settings) {
            return Ok(());
        }
        target.replicator = Some(Box::new(settings));
        self.commit_replicator_edit(scene, before, "Instancer Settings")
    }

    pub(crate) fn commit_replicator_edit(
        &mut self,
        scene: Scene,
        before: Scene,
        label: &str,
    ) -> Result<()> {
        let ids_before = self.identities.current.clone();
        self.scene = scene;
        self.next_item_id = self.next_item_id.max(self.scene.next_id);
        if let Err(e) = self
            .scene
            .validate()
            .and_then(|()| self.identities.synchronize(&self.scene))
        {
            self.scene = before;
            self.identities.current = ids_before;
            return Err(e);
        }
        self.record(label.into(), before);
        Ok(())
    }
}

/// How many of Replicator `id`'s render copies are lights or cameras
/// (warned about past [`LIGHT_COPY_WARNING`]).
pub fn light_copies(scene: &Scene, id: u64) -> usize {
    let Some(rep) = scene.item(id).and_then(|i| i.replicator.as_deref()) else {
        return 0;
    };
    if !rep.any_item {
        return 0;
    }
    copies(scene, id, false)
        .iter()
        .filter(|c| {
            scene
                .item(c.source)
                .is_some_and(|i| i.light.is_some() || i.camera.is_some())
        })
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copy_ids_name_their_replicator() {
        let id = copy_id(42, 7);
        assert_eq!(copy_replicator(id), Some(42));
        assert_eq!(copy_replicator(42), None);
    }

    #[test]
    fn random_values_repeat_and_spread() {
        assert_eq!(random(401, 3, 5), random(401, 3, 5));
        assert_ne!(random(401, 3, 5), random(401, 4, 5));
        let mean = (0..1000).map(|k| random(1, k, 0)).sum::<f64>() / 1000.;
        assert!((mean - 0.5).abs() < 0.05);
    }

    #[test]
    fn a_cloud_keeps_rotation_and_scale_per_point() {
        let t = Transform {
            translation: DVec3::new(1., 2., 3.),
            rotation: DVec3::new(0., 1., 0.),
            scale: DVec3::new(-1., 1., 1.),
            zxy: false,
            order: None,
            shear: glam::DVec3::ZERO,
        };
        let m = cloud(&[Transform::default(), t.clone()]);
        m.validate().unwrap();
        let back = point_transforms(&m);
        assert!(back[0].abs_diff_eq(DMat4::IDENTITY, 1e-12));
        assert!(back[1].abs_diff_eq(t.matrix(), 1e-12));
    }
}
