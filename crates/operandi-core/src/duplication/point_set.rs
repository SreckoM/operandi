//! Point sets: what every point source hands an Instancer (Replicators
//! 2.0). A mesh's points, a Surface or Curve Generator's points, point
//! operators (Push Apart) and, later, particle caches
//! (physics stage 5, Dynamic Replicator) all speak this one format, so they
//! chain: source → operators → Instancer.
//!
//! One row per point, as columns: a stable id (operators and overrides key
//! on it, never on the row), position, orientation, scale and velocity.
//! Each point's transform is position · orientation · scale, the same
//! composition as an item's (`Transform::matrix`), so a cloud's copies
//! land exactly where they did before point sets.
use crate::{Mesh, Scene};
use glam::{DMat4, DQuat, DVec3};

/// The points of one source.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PointSet {
    /// The space the points are in (the source's world matrix).
    pub world: DMat4,
    /// Each point's stable id.
    pub ids: Vec<u64>,
    pub positions: Vec<DVec3>,
    pub orientations: Vec<DQuat>,
    pub scales: Vec<DVec3>,
    /// Metres per second, in the set's space. Empty when the source gives
    /// none (every point at rest); otherwise one per point.
    pub velocities: Vec<DVec3>,
    /// Optional Replica Member map values, carried through point operators.
    pub(crate) member_rows: Vec<Option<usize>>,
    /// The surface normal at each point (a Surface Generator's), for
    /// operators that keep points on their surface. Empty when unknown.
    pub normals: Vec<DVec3>,
    /// The curve direction at each point (a Curve Generator's), for
    /// operators that keep points on their curve. Empty when unknown.
    pub tangents: Vec<DVec3>,
}

impl PointSet {
    pub fn len(&self) -> usize {
        self.ids.len()
    }

    pub fn is_empty(&self) -> bool {
        self.ids.is_empty()
    }

    /// Point `i`'s transform in the set's space.
    pub fn local(&self, i: usize) -> DMat4 {
        DMat4::from_scale_rotation_translation(
            self.scales[i],
            self.orientations[i],
            self.positions[i],
        )
    }

    /// Point `i`'s velocity (zero when the set has none).
    pub fn velocity(&self, i: usize) -> DVec3 {
        self.velocities.get(i).copied().unwrap_or(DVec3::ZERO)
    }

    /// The set without the points `drop` marks (every column kept in
    /// step).
    pub fn without(&self, drop: &[bool]) -> PointSet {
        let keep = |i: &usize| !drop.get(*i).copied().unwrap_or(false);
        fn pick<T: Copy>(v: &[T], keep: &impl Fn(&usize) -> bool) -> Vec<T> {
            (0..v.len()).filter(keep).map(|i| v[i]).collect()
        }
        PointSet {
            world: self.world,
            ids: pick(&self.ids, &keep),
            positions: pick(&self.positions, &keep),
            orientations: pick(&self.orientations, &keep),
            scales: pick(&self.scales, &keep),
            velocities: pick(&self.velocities, &keep),
            member_rows: pick(&self.member_rows, &keep),
            normals: pick(&self.normals, &keep),
            tangents: pick(&self.tangents, &keep),
        }
    }

    /// Adds a point at rest.
    pub fn push(&mut self, id: u64, position: DVec3, orientation: DQuat, scale: DVec3) {
        self.ids.push(id);
        self.positions.push(position);
        self.orientations.push(orientation);
        self.scales.push(scale);
    }
}

/// A mesh's points as a set (in the mesh's own space; `world` is left at
/// identity): ids from [`crate::replicator::point_ids`], rotation and scale
/// from the Replica Rotation / Replica Scale maps when the mesh has them.
pub fn from_cloud(mesh: &Mesh) -> PointSet {
    cloud_points(mesh, mesh.vertices.len())
}

fn cloud_points(mesh: &Mesh, limit: usize) -> PointSet {
    let maps = &mesh.attributes.typed_maps;
    let read = |name: &str, v: usize| -> Option<DVec3> {
        let x = maps.get(name)?.points.get(&(v as u32))?;
        (x.len() == 3).then(|| DVec3::new(x[0], x[1], x[2]))
    };
    let mut set = PointSet {
        world: DMat4::IDENTITY,
        ..Default::default()
    };
    for (v, id) in crate::replicator::point_ids(mesh)
        .into_iter()
        .take(limit)
        .enumerate()
    {
        let turn = crate::Transform {
            rotation: read(crate::replicator::ROTATION_MAP, v).unwrap_or(DVec3::ZERO),
            ..Default::default()
        };
        set.push(
            id,
            mesh.vertices[v],
            turn.rotation_quat(),
            read(crate::replicator::SCALE_MAP, v).unwrap_or(DVec3::ONE),
        );
    }
    if let Some(members) = maps.get(crate::replicator::MEMBER_MAP) {
        set.member_rows = (0..set.len())
            .map(|v| {
                members
                    .points
                    .get(&(v as u32))?
                    .first()
                    .map(|&row| row.max(0.) as usize)
            })
            .collect();
    }
    set
}

/// Up to `limit` points of item `source`: a generator's, a Push Apart's,
/// or a mesh item's own points. `None` when it gives none (gone, or
/// neither).
pub fn of_item(scene: &Scene, source: u64, limit: usize) -> Option<PointSet> {
    let item = scene.item(source)?;
    if item.generator.is_some() {
        return super::generator::generated(scene, source, limit);
    }
    if item.push_apart.is_some() {
        return super::push_apart::pushed(scene, source, limit);
    }
    if !item.is_mesh() {
        return None;
    }
    let mut set = cloud_points(&item.mesh, limit);
    set.world = scene.world_matrix(source).ok()?;
    Some(set)
}

impl crate::Item {
    /// Whether this item makes points for an Instancer without being a
    /// mesh: a generator or a point operator (Push Apart).
    pub fn makes_points(&self) -> bool {
        self.generator.is_some() || self.push_apart.is_some()
    }
}

/// The item at the root of `source`'s chain of point operators (itself
/// when it is no operator); `None` for a loop or a gone item.
fn root(scene: &Scene, source: u64) -> Option<&crate::Item> {
    let mut at = source;
    for _ in 0..=scene.items.len() {
        let item = scene.item(at)?;
        match item.push_apart.as_deref() {
            Some(p) => at = p.input,
            None => return Some(item),
        }
    }
    None
}

/// The item whose space `source`'s points are in (`PointSet::world`): a
/// mesh itself, a generator's source mesh, an operator's input's.
pub(crate) fn origin(scene: &Scene, source: u64) -> Option<u64> {
    let item = root(scene, source)?;
    Some(item.generator.as_ref().map_or(item.id, |g| g.source))
}

/// Whether item `source`'s points carry stable instance ids: a generator's
/// (from what made them), a mesh's [`crate::replicator::ID_MAP`], or an
/// operator passing either on.
pub fn stable_ids(scene: &Scene, source: u64) -> bool {
    root(scene, source).is_some_and(|i| {
        i.generator.is_some()
            || i.mesh
                .attributes
                .typed_maps
                .contains_key(crate::replicator::ID_MAP)
    })
}

/// How many points item `source` makes before the copy limit (an
/// operator's count is its input's, before it drops any).
pub fn count_of(scene: &Scene, source: u64) -> usize {
    match root(scene, source) {
        Some(i) if i.generator.is_some() => super::generator::generated_count(scene, i.id)
            .try_into()
            .unwrap_or(usize::MAX),
        Some(i) if i.is_mesh() => i.mesh.read().as_read().point_count(),
        _ => 0,
    }
}
