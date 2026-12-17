//! Many items written as one edit (kit API 2): bridges such as the
//! Plasticity Link bring a whole file in at once. Each command records an
//! undo step and checks the scene, so creating, naming, parenting,
//! tagging and filling a few hundred meshes one command at a time costs
//! time that grows with the square of the scene; [`Editor::put_items`]
//! makes all of it one undo step and one check.
//!
//! Python's `operandi.put_items` comes here.
use crate::script_mesh::MeshData;
use crate::{Editor, Face, Mesh, MeshSlot, Result};
use glam::DVec3;

/// What [`ItemPut::kind`] makes when [`ItemPut::item`] is `None`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PutKind {
    #[default]
    Mesh,
    Group,
}

/// Where an item goes in the hierarchy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PutParent {
    /// At the top.
    Root,
    /// Under an item that exists.
    Item(u64),
    /// Under the item written by entry `n` of the same call.
    Entry(usize),
}

/// An item a [`ItemPut::instance_of`] shows the mesh of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PutRef {
    /// An item that exists.
    Item(u64),
    /// The item written by entry `n` of the same call.
    Entry(usize),
}

/// One item to create or change.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ItemPut {
    /// The item to change; `None` makes a new one of `kind`.
    pub item: Option<u64>,
    pub kind: PutKind,
    pub name: Option<String>,
    /// `None` leaves it where it is (a new item: at the top).
    pub parent: Option<PutParent>,
    /// A mesh item's points and polygons (a new mesh: replaces it).
    pub mesh: Option<MeshData>,
    /// Per polygon corner, the shading normal: written as the mesh's
    /// vertex normal map (with `mesh`).
    pub normals: Option<Vec<Vec<[f64; 3]>>>,
    /// Hard edges (lower point first): the mesh's `HardEdges` edge set,
    /// which Harden, Soften and normal recalculation use (with `mesh`).
    pub hard_edges: Option<std::collections::BTreeSet<(u32, u32)>>,
    /// The material tag of every polygon, created when new.
    pub material: Option<String>,
    /// Tags set (an empty value removes the tag).
    pub tags: Vec<(String, String)>,
    pub visible: Option<bool>,
    /// The item's position (its translation), e.g. a welded mesh's centre.
    pub position: Option<[f64; 3]>,
    /// Its rotation: radians about X, then Y, then Z (XYZ order).
    pub rotation: Option<[f64; 3]>,
    /// Its scale per axis (a negative one mirrors).
    pub scale: Option<[f64; 3]>,
    /// Makes the mesh item a Mesh Instance of this one (it shows and shares
    /// that mesh). Giving `mesh` instead makes an instance an ordinary
    /// mesh again.
    pub instance_of: Option<PutRef>,
    /// The mesh item gets its own copy of this item's mesh (normals, hard
    /// edges, UVs and all): a snapshot that later edits of either don't
    /// reach. Its transform too, unless position, rotation or scale are
    /// given. Not with `mesh` or `instance_of`.
    pub mesh_from: Option<PutRef>,
}

impl ItemPut {
    fn changes_only_tags(&self) -> bool {
        // Keep this exhaustive so new edits opt in deliberately.
        matches!(self, Self {
            item: Some(_),
            kind: _,
            name: None,
            parent: None,
            mesh: None,
            normals: None,
            hard_edges: None,
            material: None,
            tags,
            visible: None,
            position: None,
            rotation: None,
            scale: None,
            instance_of: None,
            mesh_from: None,
        } if !tags.is_empty())
    }
}

fn built_mesh(
    data: MeshData,
    material: &str,
    normals: Option<Vec<Vec<[f64; 3]>>>,
    hard_edges: Option<std::collections::BTreeSet<(u32, u32)>>,
) -> Result<Mesh> {
    let faces = data
        .polygons
        .into_iter()
        .map(|vertices| Face {
            vertices,
            uv: None,
            material: material.to_owned(),
            smooth: true,
            part: None,
            material_label: None,
        })
        .collect::<Vec<_>>();
    if let Some(rows) = &normals
        && (rows.len() != faces.len()
            || rows
                .iter()
                .zip(&faces)
                .any(|(r, f)| r.len() != f.vertices.len()))
    {
        return Err("normals need one row per polygon, one normal per corner".into());
    }
    let mut attributes = crate::MeshAttributes::default();
    if let Some(rows) = normals {
        let name = crate::vertex_normals::DEFAULT_MAP.to_owned();
        let rows = rows
            .into_iter()
            .map(|r| r.into_iter().map(DVec3::from_array).collect())
            .collect();
        attributes.corner_normals.insert(name.clone(), rows);
        attributes.normal_map_order.push(name);
    }
    if let Some(hard) = hard_edges
        && !hard.is_empty()
    {
        attributes
            .edge_sets
            .insert(crate::vertex_normals::HARD_EDGES.to_owned(), hard);
    }
    let mesh = Mesh {
        vertices: data.points.into_iter().map(DVec3::from_array).collect(),
        faces: crate::Shared::new(faces),
        attributes: crate::Shared::new(attributes),
        ..Default::default()
    };
    mesh.validate()?;
    Ok(mesh)
}

/// [`ItemPut`]s with their meshes built and checked: the slow part, done
/// without the editor (a script's own thread), so the edit itself is
/// quick.
#[derive(Debug)]
pub struct PreparedPuts {
    puts: Vec<ItemPut>,
    meshes: Vec<Option<Mesh>>,
    tags_only: bool,
}

impl PreparedPuts {
    /// Checks `puts` and builds their meshes.
    pub fn new(mut puts: Vec<ItemPut>) -> Result<Self> {
        // Classify before moving any mesh data out of the entries.
        let tags_only = puts.iter().all(ItemPut::changes_only_tags);
        let mut meshes = Vec::with_capacity(puts.len());
        let count = puts.len();
        for (n, p) in puts.iter_mut().enumerate() {
            if let Some(PutParent::Entry(k)) = p.parent
                && k >= count
            {
                return Err(format!("Entry {n}: parent entry {k} isn't in the list"));
            }
            if p.mesh_from.is_some() && (p.mesh.is_some() || p.instance_of.is_some()) {
                return Err(format!(
                    "Entry {n}: mesh_from goes without a mesh or instance_of"
                ));
            }
            if let Some(PutRef::Entry(k)) = p.mesh_from
                && (k >= count || k == n)
            {
                return Err(format!(
                    "Entry {n}: mesh_from entry {k} isn't another entry"
                ));
            }
            if let Some(PutRef::Entry(k)) = p.instance_of {
                if k >= count || k == n {
                    return Err(format!(
                        "Entry {n}: instance_of entry {k} isn't another entry"
                    ));
                }
                if p.mesh.is_some() {
                    return Err(format!("Entry {n}: give a mesh or instance_of, not both"));
                }
            }
            meshes.push(match p.mesh.take() {
                Some(d) => {
                    let tag = p
                        .material
                        .as_deref()
                        .unwrap_or(crate::material::DEFAULT_MATERIAL);
                    Some(
                        built_mesh(d, tag, p.normals.take(), p.hard_edges.take())
                            .map_err(|e| format!("Entry {n}: {e}"))?,
                    )
                }
                None => None,
            });
        }
        Ok(Self {
            puts,
            meshes,
            tags_only,
        })
    }
}

impl Editor {
    /// Creates and changes `puts` as one undo step named `label`; returns
    /// each entry's item id, in order. Any problem (a missing item, a bad
    /// mesh, a parent loop) refuses the whole call and leaves the scene as
    /// it was.
    pub fn put_items(&mut self, label: &str, puts: Vec<ItemPut>) -> Result<Vec<u64>> {
        self.put_prepared(label, PreparedPuts::new(puts)?)
    }

    /// [`Editor::put_items`] with the meshes already built.
    pub fn put_prepared(&mut self, label: &str, prepared: PreparedPuts) -> Result<Vec<u64>> {
        let puts = prepared.puts;
        let meshes = prepared.meshes;
        if puts.is_empty() {
            return Ok(Vec::new());
        }
        let mut ids = Vec::with_capacity(puts.len());
        self.anim_step(label, |e| {
            // Items first, so entries can name later entries as parents.
            for (n, p) in puts.iter().enumerate() {
                let id = match p.item {
                    Some(id) => {
                        e.scene.item(id).ok_or(format!("Entry {n}: no item {id}"))?;
                        id
                    }
                    None => {
                        e.scene.next_id = e.scene.next_id.max(e.next_item_id);
                        let name = Some(p.name.clone().unwrap_or_else(|| "Item".into()));
                        match p.kind {
                            PutKind::Mesh => e.scene.new_mesh_named(name)?,
                            PutKind::Group => {
                                e.scene.add_group_locator_named(name)?;
                            }
                        }
                        e.next_item_id = e.scene.next_id;
                        e.scene.items.last().expect("just added").id
                    }
                };
                ids.push(id);
            }
            let mut materials = Vec::new();
            for ((p, mesh), &id) in puts.iter().zip(meshes).zip(&ids) {
                let parent = match p.parent {
                    None => None,
                    Some(PutParent::Root) => Some(None),
                    Some(PutParent::Item(pid)) => {
                        e.scene.item(pid).ok_or(format!("No parent item {pid}"))?;
                        Some(Some(pid))
                    }
                    Some(PutParent::Entry(k)) => Some(Some(ids[k])),
                };
                let item = e.scene.item_mut(id).expect("checked");
                if let Some(name) = &p.name {
                    item.name = name.clone();
                }
                if let Some(parent) = parent {
                    if parent == Some(id) {
                        return Err(format!("{} can't be its own parent", item.name));
                    }
                    item.parent = parent;
                }
                if let Some(v) = p.visible {
                    item.visible = v;
                }
                if let Some(at) = p.position {
                    if !at.iter().all(|c| c.is_finite()) {
                        return Err(format!("{}: the position isn't finite", item.name));
                    }
                    item.transform.translation = DVec3::from_array(at);
                }
                if let Some(r) = p.rotation {
                    if !r.iter().all(|c| c.is_finite()) {
                        return Err(format!("{}: the rotation isn't finite", item.name));
                    }
                    item.transform.set_rotation_order(crate::RotationOrder::Xyz);
                    item.transform.rotation = DVec3::from_array(r);
                }
                if let Some(k) = p.scale {
                    if !k.iter().all(|c| c.is_finite() && *c != 0.0) {
                        return Err(format!("{}: the scale must be finite and not 0", item.name));
                    }
                    item.transform.scale = DVec3::from_array(k);
                }
                if let Some(mesh) = mesh {
                    if !item.is_mesh() {
                        return Err(format!("{} isn't a mesh", item.name));
                    }
                    item.mesh = MeshSlot::from(mesh);
                    item.instance_of = None;
                    if let Some(m) = &p.material
                        && !materials.contains(m)
                    {
                        materials.push(m.clone());
                    }
                }
                for (kind, value) in &p.tags {
                    let tags = &mut item.common.extras.tags;
                    if value.is_empty() {
                        tags.retain(|t| t.kind != *kind);
                    } else if let Some(t) = tags.iter_mut().find(|t| t.kind == *kind) {
                        t.value = value.clone();
                    } else {
                        tags.push(crate::item_extras::ItemTag {
                            kind: kind.clone(),
                            value: value.clone(),
                        });
                    }
                }
            }
            // Copies, then instances: their sources have their meshes now.
            for (p, &id) in puts.iter().zip(&ids) {
                let Some(r) = p.mesh_from else {
                    continue;
                };
                let source = match r {
                    PutRef::Item(s) => s,
                    PutRef::Entry(k) => ids[k],
                };
                let src = e
                    .scene
                    .item(source)
                    .filter(|i| i.is_mesh())
                    .ok_or(format!("No mesh item {source} to copy"))?;
                let (mesh, transform) = (src.mesh.clone(), src.transform.clone());
                let item = e.scene.item_mut(id).expect("checked");
                if !item.is_mesh() {
                    return Err(format!("{} isn't a mesh", item.name));
                }
                item.mesh = mesh;
                item.instance_of = None;
                if p.position.is_none() && p.rotation.is_none() && p.scale.is_none() {
                    item.transform = transform;
                }
            }
            for (p, &id) in puts.iter().zip(&ids) {
                let Some(r) = p.instance_of else {
                    continue;
                };
                let source = match r {
                    PutRef::Item(s) => s,
                    PutRef::Entry(k) => ids[k],
                };
                let src = e
                    .scene
                    .item(source)
                    .filter(|i| i.is_mesh() && i.instance_of.is_none())
                    .ok_or(format!("No mesh item {source} to instance"))?;
                let mesh = src.mesh.clone();
                let item = e.scene.item_mut(id).expect("checked");
                if !item.is_mesh() || id == source {
                    return Err(format!("{} can't be an instance", item.name));
                }
                item.instance_of = Some(source);
                item.mesh = mesh;
            }
            e.finish_item_puts(&ids, &materials, prepared.tags_only)?;
            Ok(true)
        })?;
        Ok(ids)
    }

    fn finish_item_puts(
        &mut self,
        ids: &[u64],
        materials: &[String],
        tags_only: bool,
    ) -> Result<()> {
        // The shader tree shows each material tag (ST-1).
        if !materials.is_empty() {
            self.scene.map_materials_into_default_tree()?;
            for key in materials {
                let shown = self.scene.material_or_default(key);
                self.scene.shader_tree.ensure_material(key, &shown)?;
            }
        }
        let selected = self.scene.selection.item;
        if !tags_only && selected.is_some_and(|s| ids.contains(&s)) {
            let s = &mut self.scene.selection;
            s.vertices.clear();
            s.edges.clear();
            s.faces.clear();
        }
        Ok(())
    }
}

/// One mesh's points as the matcher sees them: in the world (the item's
/// position added back).
fn world_points(p: &ItemPut) -> Option<Vec<DVec3>> {
    let m = p.mesh.as_ref()?;
    let at = DVec3::from_array(p.position.unwrap_or([0.0; 3]));
    Some(
        m.points
            .iter()
            .map(|q| DVec3::from_array(*q) + at)
            .collect(),
    )
}

/// The linear part `m` and offset `t` with `m·a + t == b` for every point
/// pair, when `m` is a rotation times a uniform scale (a mirror allowed)
/// and every point lands within `tol` of the size.
fn rigid_match(a: &[DVec3], b: &[DVec3]) -> Option<(glam::DMat3, DVec3)> {
    use glam::DMat3;
    let n = a.len();
    if n < 3 || b.len() != n {
        return None;
    }
    let ca = a.iter().copied().sum::<DVec3>() / n as f64;
    let cb = b.iter().copied().sum::<DVec3>() / n as f64;
    let outer = |u: DVec3, v: DVec3| DMat3::from_cols(u * v.x, u * v.y, u * v.z);
    let mut aa = DMat3::ZERO;
    let mut ba = DMat3::ZERO;
    let mut size = 0.0f64;
    for (p, q) in a.iter().zip(b) {
        let (u, v) = (*p - ca, *q - cb);
        aa += outer(u, u);
        ba += outer(v, u);
        size = size.max(u.length()).max(v.length());
    }
    if size <= 0.0 || aa.determinant().abs() < 1e-30 * size.powi(6) {
        return None; // flat or a line: the turn isn't fixed by the points
    }
    let m = ba * aa.inverse();
    if !m.is_finite() {
        return None;
    }
    // A rotation times one scale: mᵀm = s²·I.
    let mtm = m.transpose() * m;
    let s2 = (mtm.x_axis.x + mtm.y_axis.y + mtm.z_axis.z) / 3.0;
    if s2 <= 1e-24 {
        return None;
    }
    let off = (mtm - DMat3::from_diagonal(DVec3::splat(s2))).to_cols_array();
    if off.iter().any(|v| v.abs() > 1e-4 * s2) {
        return None;
    }
    let t = cb - m * ca;
    let tol = 1e-4 * size + 1e-7;
    a.iter()
        .zip(b)
        .all(|(p, q)| (m * *p + t - *q).length() <= tol)
        .then_some((m, t))
}

/// Splits `m` (rotation · uniform scale, maybe mirrored) into XYZ angles
/// (radians) and a scale per axis, a mirror as a negative Z scale.
fn rotation_and_scale(m: glam::DMat3) -> ([f64; 3], [f64; 3]) {
    let det = m.determinant();
    let s = det.abs().cbrt();
    let mut r = m * (1.0 / s);
    let mut scale = DVec3::splat(s);
    if det < 0.0 {
        r.z_axis = -r.z_axis;
        scale.z = -s;
    }
    let q = glam::DQuat::from_mat3(&r).normalize();
    (
        crate::RotationOrder::Xyz.angles(q).to_array(),
        scale.to_array(),
    )
}

/// Mesh entries that are copies of an earlier one (the same polygons, the
/// points turned, moved, scaled or mirrored) become Mesh Instances of it:
/// their mesh goes, `instance_of` names the first, and their position,
/// rotation and scale place it. A CAD program sends every copy of a part
/// as its own mesh; a scene of instances is lighter and edits once.
/// Returns how many entries became instances.
pub fn find_instances(puts: &mut [ItemPut]) -> usize {
    use std::collections::HashMap;
    // Same polygons (and point count): the candidates for one source.
    let mut buckets: HashMap<(usize, u64), Vec<usize>> = HashMap::new();
    let mut found = 0;
    let key = |p: &ItemPut| {
        use std::hash::{Hash, Hasher};
        let m = p.mesh.as_ref()?;
        let mut h = std::collections::hash_map::DefaultHasher::new();
        m.polygons.hash(&mut h);
        Some((m.points.len(), h.finish()))
    };
    for n in 0..puts.len() {
        if puts[n].kind != PutKind::Mesh || puts[n].instance_of.is_some() {
            continue;
        }
        let Some(k) = key(&puts[n]) else {
            continue;
        };
        let sources = buckets.entry(k).or_default();
        let mut matched = None;
        if let Some(b) = world_points(&puts[n]) {
            for &s in sources.iter() {
                let same_shape = puts[s].mesh.as_ref().map(|m| &m.polygons)
                    == puts[n].mesh.as_ref().map(|m| &m.polygons)
                    && puts[s].material == puts[n].material;
                if !same_shape {
                    continue;
                }
                let a = world_points(&puts[s]).expect("a source has a mesh");
                if let Some((m, t)) = rigid_match(&a, &b) {
                    matched = Some((s, m, t));
                    break;
                }
            }
        }
        match matched {
            Some((s, m, t)) => {
                // The source's points are local + its position c: the
                // copy is m·(local + c) + t, so it sits at m·c + t.
                let c = DVec3::from_array(puts[s].position.unwrap_or([0.0; 3]));
                let (rotation, scale) = rotation_and_scale(m);
                let p = &mut puts[n];
                p.mesh = None;
                p.normals = None;
                p.hard_edges = None;
                p.instance_of = Some(PutRef::Entry(s));
                p.position = Some((m * c + t).to_array());
                p.rotation = Some(rotation);
                p.scale = Some(scale);
                found += 1;
            }
            None => sources.push(n),
        }
    }
    found
}
