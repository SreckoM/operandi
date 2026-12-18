//! Bulk mesh data for scripts (kits plan K9): a mesh item's points and
//! polygons read in one go, and written back as one undo step.
//!
//! Python's `operandi.mesh_get` / `operandi.mesh_set` and the
//! `operandi.mesh.setData` command (MCP `command_run`) all come here, so
//! a script, the bridge and a typed line make the same edit.
//!
//! Writing points alone (same count, no polygons given) keeps the mesh's
//! polygons, UVs, maps, selection and locked/hidden geometry. Writing
//! polygons builds a new mesh: its UV maps, vertex maps, component
//! selection and locked/hidden sets go, since they number the old
//! elements (#1517: kept, they made the scene unsaveable); polygons take
//! the first old polygon's material (or Default), unless a `materials`
//! list comes with them: then a null entry is Default.
//!
//! A write can also carry per-polygon data ([`POLYGON_DATA`]), in the
//! shapes a Python Mesh Op hands back (`meshop_python_data.rs`):
//! `materials` and `parts` (one name or null per polygon), `kinds`, `uvs`
//! ({map: per polygon, per corner [u, v]}), and the point maps `weights`,
//! `colors`, `morphs` and `creases`. Given, each replaces what the mesh
//! had of that kind, so a script builds a finished mesh in one step
//! instead of a round-trip through an OBJ file. Each material tag the
//! mesh then uses shows in the Shader Tree, as after `put_items` (ST-1).
use crate::{Editor, Face, Mesh, MeshSlot, Result};
use glam::DVec3;
use serde_json::{Map, Value, json};

/// A mesh's points and polygons, in item space (metres).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MeshData {
    pub points: Vec<[f64; 3]>,
    pub polygons: Vec<Vec<u32>>,
}

/// The mesh item `item`, or the active item.
pub(crate) fn mesh_item(e: &Editor, item: Option<u64>) -> Result<u64> {
    let id = item
        .or(e.scene.selection.item)
        .ok_or("No mesh item: select one or give item")?;
    match e.scene.item(id) {
        Some(i) if i.is_mesh() => Ok(id),
        Some(_) => Err(format!("ItemData {id} isn't a mesh")),
        None => Err(format!("No item {id}")),
    }
}

/// The points and polygons of `item` (default the active item).
pub fn mesh_data(e: &Editor, item: Option<u64>) -> Result<MeshData> {
    let id = mesh_item(e, item)?;
    let mesh = e.scene.item(id).expect("checked").mesh.open();
    Ok(MeshData {
        points: mesh.vertices.iter().map(|p| p.to_array()).collect(),
        polygons: mesh.faces.iter().map(|f| f.vertices.clone()).collect(),
    })
}

/// The per-polygon and per-point data a mesh write may carry besides points
/// and polygons (module docs).
pub const POLYGON_DATA: [&str; 8] = [
    "colors",
    "creases",
    "kinds",
    "materials",
    "morphs",
    "parts",
    "uvs",
    "weights",
];

/// Puts `data`'s `materials` (one tag or null per polygon; null keeps the
/// polygon's own) onto `mesh`'s polygons.
fn apply_materials(mesh: &mut Mesh, data: &Map<String, Value>) -> Result<()> {
    let Some(list) = data.get("materials").filter(|v| !v.is_null()) else {
        return Ok(());
    };
    let list = list
        .as_array()
        .ok_or("materials is a list, one material tag (or null) per polygon")?;
    if list.len() != mesh.faces.len() {
        return Err(format!(
            "{} materials for {} polygons: give one per polygon (null keeps the default)",
            list.len(),
            mesh.faces.len()
        ));
    }
    for (f, (face, tag)) in mesh.faces.iter_mut().zip(list).enumerate() {
        match tag {
            Value::Null => {}
            Value::String(t) if !t.trim().is_empty() => face.material = t.clone(),
            _ => {
                return Err(format!(
                    "materials[{f}] is a material tag (a non-empty string) or null"
                ));
            }
        }
    }
    Ok(())
}

/// Checks that the per-polygon lists in `data` have one entry per polygon,
/// so a short list is an error rather than silently filled in.
fn check_polygon_lists(data: &Map<String, Value>, faces: usize) -> Result<()> {
    for key in ["parts", "kinds"] {
        if let Some(v) = data.get(key).filter(|v| !v.is_null()) {
            let n = v
                .as_array()
                .ok_or_else(|| format!("{key} is a list, one entry per polygon"))?
                .len();
            if n != faces {
                return Err(format!(
                    "{n} {key} for {faces} polygons: give one per polygon"
                ));
            }
        }
    }
    Ok(())
}

impl Editor {
    /// Sets `item`'s points, and its polygons when `polygons` is given, as
    /// one undo step "Set Mesh Data". A bad mesh (index out of range,
    /// polygon under three points, non-finite point) is refused and the
    /// scene stays as it was.
    pub fn set_mesh_data(
        &mut self,
        item: Option<u64>,
        points: Vec<[f64; 3]>,
        polygons: Option<Vec<Vec<u32>>>,
    ) -> Result<()> {
        self.set_mesh_data_with(item, points, polygons, &Map::new())
    }

    /// [`Editor::set_mesh_data`] that also writes per-polygon data
    /// ([`POLYGON_DATA`]: materials, parts, kinds, UVs, point maps) in the
    /// same undo step. Keys outside that list are refused.
    pub fn set_mesh_data_with(
        &mut self,
        item: Option<u64>,
        points: Vec<[f64; 3]>,
        polygons: Option<Vec<Vec<u32>>>,
        data: &Map<String, Value>,
    ) -> Result<()> {
        if let Some(k) = data.keys().find(|k| !POLYGON_DATA.contains(&k.as_str())) {
            return Err(format!(
                "Unknown mesh data {k:?} (use {})",
                POLYGON_DATA.join(", ")
            ));
        }
        let id = mesh_item(self, item)?;
        let points: Vec<DVec3> = points.into_iter().map(DVec3::from_array).collect();
        let old = self.scene.item(id).expect("checked").mesh.open().clone();
        let topology = polygons.is_some();
        let mut mesh = match polygons {
            None => {
                if points.len() != old.vertices.len() {
                    return Err(format!(
                        "{} points given for a mesh of {}; give polygons too to change the count",
                        points.len(),
                        old.vertices.len()
                    ));
                }
                Mesh {
                    vertices: points,
                    ..old.clone()
                }
            }
            Some(polygons) => {
                let listed = data.get("materials").is_some_and(|v| !v.is_null());
                let material = old
                    .faces
                    .first()
                    .filter(|_| !listed)
                    .map_or(crate::material::DEFAULT_MATERIAL.to_owned(), |f| {
                        f.material.clone()
                    });
                let faces = polygons
                    .into_iter()
                    .map(|vertices| Face {
                        vertices,
                        uv: None,
                        material: material.clone(),
                        smooth: true,
                        part: None,
                        material_label: None,
                    })
                    .collect::<Vec<_>>();
                Mesh {
                    vertices: points,
                    faces: crate::Shared::new(faces),
                    ..Default::default()
                }
            }
        };
        if !data.is_empty() {
            check_polygon_lists(data, mesh.faces.len())?;
            apply_materials(&mut mesh, data)?;
            let extra = Value::Object(data.clone());
            crate::meshop_python_data::apply_extra(&old, &mut mesh, &extra, !topology)?;
        }
        mesh.validate()?;
        // The tags the list brought that the Shader Tree doesn't show yet.
        let mut tags: Vec<String> = Vec::new();
        if data.get("materials").is_some_and(|v| !v.is_null()) {
            for f in mesh.faces.iter() {
                if !tags.contains(&f.material) {
                    tags.push(f.material.clone());
                }
            }
        }
        self.anim_step("Set Mesh Data", move |e| {
            let i = e.scene.item_mut(id).expect("checked");
            i.mesh = MeshSlot::from(mesh);
            if topology {
                // Lock and hide number the old elements (#1517).
                i.elements = Default::default();
            }
            // The shader tree shows each material tag (ST-1).
            if !tags.is_empty() {
                e.scene.map_materials_into_default_tree()?;
                for key in &tags {
                    let shown = e.scene.material_or_default(key);
                    e.scene.shader_tree.ensure_material(key, &shown)?;
                }
            }
            if topology && e.scene.selection.item == Some(id) {
                let s = &mut e.scene.selection;
                s.vertices.clear();
                s.edges.clear();
                s.faces.clear();
            }
            Ok(true)
        })
    }
}

pub(crate) fn points_arg(v: &Value) -> Result<Vec<[f64; 3]>> {
    let list = v.as_array().ok_or("points must be a list of [x, y, z]")?;
    list.iter()
        .map(|p| {
            let p = p.as_array().filter(|p| p.len() == 3);
            let p = p.ok_or("Each point is [x, y, z]")?;
            let n = |v: &Value| v.as_f64().ok_or("Point coordinates are numbers");
            Ok([n(&p[0])?, n(&p[1])?, n(&p[2])?])
        })
        .collect()
}

fn polygons_arg(v: &Value) -> Result<Vec<Vec<u32>>> {
    let list = v
        .as_array()
        .ok_or("polygons must be a list of point index lists")?;
    list.iter()
        .map(|f| {
            f.as_array()
                .ok_or("Each polygon is a list of point indices")?
                .iter()
                .map(|i| {
                    i.as_u64()
                        .and_then(|i| u32::try_from(i).ok())
                        .ok_or_else(|| "Point indices are whole numbers".to_owned())
                })
                .collect()
        })
        .collect()
}

/// `operandi.mesh.setData item? points polygons?` (registry handler).
pub fn run(e: &mut Editor, _name: &str, a: &Map<String, Value>) -> Result<Option<crate::Command>> {
    let item = match a.get("item") {
        None | Some(Value::Null) => None,
        Some(v) => Some(v.as_u64().ok_or("item is an item id")?),
    };
    let points = points_arg(a.get("points").ok_or("points is required")?)?;
    let polygons = match a.get("polygons") {
        None | Some(Value::Null) => None,
        Some(v) => Some(polygons_arg(v)?),
    };
    let data: Map<String, Value> = a
        .iter()
        .filter(|(k, _)| POLYGON_DATA.contains(&k.as_str()))
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    e.set_mesh_data_with(item, points, polygons, &data)?;
    Ok(None)
}

/// The mesh as JSON (`{"item", "points", "polygons"}`), for scripts.
pub fn to_json(e: &Editor, item: Option<u64>) -> Result<Value> {
    let id = mesh_item(e, item)?;
    let d = mesh_data(e, Some(id))?;
    Ok(json!({"item": id, "points": d.points, "polygons": d.polygons}))
}

/// What [`weld`] reads besides the points: how a CAD program says which
/// polygons make one CAD face and how the surface is shaded.
#[derive(Clone, Debug, Default)]
pub struct WeldInput<'a> {
    /// x, y, z of every loop corner's position, repeated per face.
    pub positions: &'a [f32],
    /// Loops: indices into `positions`.
    pub indices: &'a [i32],
    /// Each loop's face id: consecutive loops with one id make one polygon
    /// (a refacet's ngons). Empty: every three loops are a triangle.
    pub faces: &'a [i32],
    /// The surface normal at each position (x, y, z), or empty.
    pub normals: &'a [f32],
    /// CAD faces as loop ranges: start, count, start, count ...; empty
    /// without them.
    pub groups: &'a [i32],
    /// A border between two CAD faces is hard past this dihedral angle
    /// (degrees); `None`: only normals make hard edges.
    pub hard_angle: Option<f64>,
    pub scale: f64,
    pub z_up_to_y_up: bool,
    /// Moves the points so their bounding box centre is the origin; the
    /// centre is [`Welded::center`] (the item goes there).
    pub center: bool,
}

/// [`weld`]'s result.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Welded {
    pub mesh: MeshData,
    /// Per polygon corner, the CAD normal (when normals were given).
    pub corner_normals: Option<Vec<Vec<[f64; 3]>>>,
    /// Edges (lower point first) where the CAD surface has a crease.
    pub hard_edges: std::collections::BTreeSet<(u32, u32)>,
    /// Per polygon, the index of its CAD face (into `groups`; without
    /// groups, the order face ids appear in `faces`).
    pub polygon_groups: Vec<u32>,
    /// With [`WeldInput::center`]: where the points' centre was.
    pub center: Option<[f64; 3]>,
}

/// A triangle soup or loop list with points repeated per face (how CAD
/// programs such as Plasticity send meshes) welded into shared points:
/// equal positions become one point, a corner repeating a point in its
/// polygon goes, and polygons left with under three corners are dropped.
/// Points are scaled by `scale` and, with `z_up_to_y_up`, turned from Z
/// up to Y up (normals too).
///
/// An edge is hard where the two polygons on it disagree on the normal at
/// either end (CAD normals travel bit-exact, so equal means smooth), or,
/// with `hard_angle`, where two CAD faces meet at more than that angle.
pub fn weld(input: &WeldInput) -> Result<Welded> {
    let WeldInput {
        positions,
        indices,
        faces,
        normals,
        groups,
        hard_angle,
        scale,
        z_up_to_y_up,
        center,
    } = *input;
    if !positions.len().is_multiple_of(3) {
        return Err("positions hold x, y, z for each point".into());
    }
    if !faces.is_empty() && faces.len() != indices.len() {
        return Err(format!(
            "{} face ids for {} loops: give one per loop",
            faces.len(),
            indices.len()
        ));
    }
    if !normals.is_empty() && normals.len() != positions.len() {
        return Err(format!(
            "{} normal values for {} position values: give one normal per position",
            normals.len(),
            positions.len()
        ));
    }
    if !groups.len().is_multiple_of(2) {
        return Err("groups hold start, count for each CAD face".into());
    }
    // A sender without normals may fill them with zeros: none, then.
    let normals = if normals.iter().all(|&c| c == 0.0) {
        &[][..]
    } else {
        normals
    };
    let turn = |[x, y, z]: [f64; 3]| if z_up_to_y_up { [x, z, -y] } else { [x, y, z] };
    let count = positions.len() / 3;
    let mut seen: std::collections::HashMap<[u32; 3], u32> =
        std::collections::HashMap::with_capacity(count);
    let mut points = Vec::new();
    let mut remap = Vec::with_capacity(count);
    for p in positions.as_chunks::<3>().0 {
        // -0.0 and 0.0 are one position.
        let key = p.map(|c| if c == 0.0 { 0 } else { c.to_bits() });
        let next = points.len() as u32;
        let at = *seen.entry(key).or_insert(next);
        if at == next {
            points.push(turn(p.map(|c| f64::from(c) * scale)));
        }
        remap.push(at);
    }
    let normal_at = |position: usize| -> [f32; 3] {
        [
            normals[position * 3],
            normals[position * 3 + 1],
            normals[position * 3 + 2],
        ]
    };
    let mut polygons = Vec::new();
    // Per polygon corner: the position it came from (for its normal).
    let mut corner_positions: Vec<Vec<usize>> = Vec::new();
    let mut polygon_groups = Vec::new();
    let mut face_order: std::collections::HashMap<i32, u32> = Default::default();
    let mut group = 0usize;
    let mut start = 0;
    while start < indices.len() {
        let end = if faces.is_empty() {
            (start + 3).min(indices.len())
        } else {
            let id = faces[start];
            start + faces[start..].iter().take_while(|&&f| f == id).count()
        };
        let mut corners: Vec<u32> = Vec::with_capacity(end - start);
        let mut from = Vec::with_capacity(end - start);
        for &i in &indices[start..end] {
            let position = usize::try_from(i)
                .ok()
                .filter(|&i| i < count)
                .ok_or(format!("Index {i} is past the {count} positions"))?;
            let p = remap[position];
            if !corners.contains(&p) {
                corners.push(p);
                from.push(position);
            }
        }
        // Which CAD face: the group range holding this polygon's first
        // loop, else its face id (a refacet's ngons each have their own).
        let g = if !groups.is_empty() {
            while group * 2 + 3 < groups.len()
                && start as i64 >= i64::from(groups[group * 2]) + i64::from(groups[group * 2 + 1])
            {
                group += 1;
            }
            group as u32
        } else if !faces.is_empty() {
            let next = face_order.len() as u32;
            *face_order.entry(faces[start]).or_insert(next)
        } else {
            0
        };
        if corners.len() >= 3 {
            polygons.push(corners);
            corner_positions.push(from);
            polygon_groups.push(g);
        }
        start = end;
    }
    let center = (center && !points.is_empty()).then(|| {
        let (mut lo, mut hi) = (DVec3::splat(f64::INFINITY), DVec3::splat(f64::NEG_INFINITY));
        for p in &points {
            lo = lo.min(DVec3::from_array(*p));
            hi = hi.max(DVec3::from_array(*p));
        }
        let c = (lo + hi) * 0.5;
        for p in &mut points {
            *p = (DVec3::from_array(*p) - c).to_array();
        }
        c.to_array()
    });
    let mesh = MeshData { points, polygons };
    // Edge -> (polygon, corner) uses.
    let mut uses: std::collections::HashMap<(u32, u32), Vec<(u32, u32)>> =
        std::collections::HashMap::with_capacity(mesh.polygons.len() * 2);
    for (f, poly) in mesh.polygons.iter().enumerate() {
        for c in 0..poly.len() {
            let (a, b) = (poly[c], poly[(c + 1) % poly.len()]);
            uses.entry((a.min(b), a.max(b)))
                .or_default()
                .push((f as u32, c as u32));
        }
    }
    let face_normal = |f: usize| -> DVec3 {
        let poly = &mesh.polygons[f];
        let mut n = DVec3::ZERO;
        for c in 0..poly.len() {
            let p = DVec3::from_array(mesh.points[poly[c] as usize]);
            let q = DVec3::from_array(mesh.points[poly[(c + 1) % poly.len()] as usize]);
            n += p.cross(q);
        }
        n.normalize_or_zero()
    };
    let cos_limit = hard_angle.map(|a| a.to_radians().cos());
    let mut hard_edges = std::collections::BTreeSet::new();
    for (&key, list) in &uses {
        if list.len() < 2 {
            continue;
        }
        let mut hard = false;
        if !normals.is_empty() {
            // The normals at (key.0, key.1) seen from each polygon.
            let pair = |&(f, c): &(u32, u32)| {
                let (f, c) = (f as usize, c as usize);
                let n = mesh.polygons[f].len();
                let here = normal_at(corner_positions[f][c]);
                let next = normal_at(corner_positions[f][(c + 1) % n]);
                if mesh.polygons[f][c] == key.0 {
                    (here, next)
                } else {
                    (next, here)
                }
            };
            let first = pair(&list[0]);
            hard = list[1..].iter().any(|u| pair(u) != first);
        }
        if !hard && let Some(cos_limit) = cos_limit {
            let (f0, _) = list[0];
            hard = list[1..].iter().any(|&(f, _)| {
                polygon_groups[f as usize] != polygon_groups[f0 as usize]
                    && face_normal(f as usize).dot(face_normal(f0 as usize)) < cos_limit
            });
        }
        if hard {
            hard_edges.insert(key);
        }
    }
    let corner_normals = (!normals.is_empty()).then(|| {
        corner_positions
            .iter()
            .map(|row| {
                row.iter()
                    .map(|&p| turn(normal_at(p).map(f64::from)))
                    .collect()
            })
            .collect()
    });
    Ok(Welded {
        mesh,
        corner_normals,
        hard_edges,
        polygon_groups,
        center,
    })
}
