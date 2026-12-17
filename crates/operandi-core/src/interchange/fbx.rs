//! FBX import through ufbx (MIT or Unlicense), which reads binary and ASCII
//! FBX of every common version. ufbx converts the file to Y-up metres, so
//! the result follows the same Up Axis turn as glTF. One item per mesh
//! node, world transform baked into the points (like the other flat
//! readers), polygons kept as n-gons, UV sets in file order (one set
//! becomes Texture; two or more keep their names and order, VMO-02), FBX
//! materials as polygon tags with their diffuse colour, and smoothing
//! groups as smooth flags. Skinning, blend shapes, animation, cameras and
//! lights are not imported.
use super::{RawFace, RawMesh};
use crate::Result;
use glam::{DVec2, DVec3};

pub(super) fn read(bytes: &[u8], stem: &str, notes: &mut Vec<String>) -> Result<Vec<RawMesh>> {
    let opts = ufbx::LoadOpts {
        target_axes: ufbx::CoordinateAxes {
            right: ufbx::CoordinateAxis::PositiveX,
            up: ufbx::CoordinateAxis::PositiveY,
            front: ufbx::CoordinateAxis::PositiveZ,
        },
        target_unit_meters: 1.0,
        space_conversion: ufbx::SpaceConversion::ModifyGeometry,
        ..Default::default()
    };
    let scene =
        ufbx::load_memory(bytes, opts).map_err(|e| format!("Invalid FBX: {}", e.description))?;
    let mut meshes = Vec::new();
    let mut skipped = Vec::new();
    for node in scene.nodes.iter() {
        if node.camera.is_some() {
            skipped.push("camera");
        }
        if node.light.is_some() {
            skipped.push("light");
        }
        let Some(mesh) = node.mesh.as_ref() else {
            continue;
        };
        if !mesh.skin_deformers.is_empty() || !mesh.blend_deformers.is_empty() {
            skipped.push("deformer");
        }
        let matrix = &node.geometry_to_world;
        let mirrored = ufbx::matrix_determinant(matrix) < 0.0;
        let points: Vec<DVec3> = mesh
            .vertices
            .iter()
            .map(|&v| {
                let p = ufbx::transform_position(matrix, v);
                DVec3::new(p.x, p.y, p.z)
            })
            .collect();
        let uv = &mesh.vertex_uv;
        let sets = uv_set_names(mesh);
        let extra: Vec<&ufbx::VertexVec2> = if sets.len() > 1 {
            mesh.uv_sets.iter().skip(1).map(|s| &s.vertex_uv).collect()
        } else {
            Vec::new()
        };
        let mut raw = RawMesh {
            name: if node.element.name.is_empty() {
                stem.to_owned()
            } else {
                node.element.name.to_string()
            },
            points,
            extra_uvs: vec![Vec::with_capacity(mesh.faces.len()); extra.len()],
            uv_names: if sets.len() > 1 { sets } else { Vec::new() },
            ..Default::default()
        };
        for (f, face) in mesh.faces.iter().enumerate() {
            let corners = face.index_begin as usize..(face.index_begin + face.num_indices) as usize;
            let mut vertices: Vec<u32> = corners.clone().map(|i| mesh.vertex_indices[i]).collect();
            let mut uvs: Option<Vec<DVec2>> = uv.exists.then(|| {
                corners
                    .clone()
                    .map(|i| {
                        let t = uv.values[uv.indices[i] as usize];
                        DVec2::new(t.x, t.y)
                    })
                    .collect()
            });
            let mut extra_rows: Vec<Option<Vec<DVec2>>> = extra
                .iter()
                .map(|set| corner_uvs(set, corners.clone()))
                .collect();
            if mirrored {
                vertices[1..].reverse();
                for u in uvs.iter_mut().chain(extra_rows.iter_mut().flatten()) {
                    u[1..].reverse();
                }
            }
            for (set, row) in raw.extra_uvs.iter_mut().zip(extra_rows) {
                set.push(row);
            }
            let material = mesh
                .face_material
                .get(f)
                .and_then(|&m| mesh.materials.get(m as usize))
                .map(|m| m.element.name.to_string())
                .unwrap_or_default();
            if !material.is_empty() && !raw.materials.contains_key(&material) {
                let m = &mesh.materials[mesh.face_material[f] as usize];
                if let Some(settings) = read_material(m) {
                    raw.materials.insert(material.clone(), settings);
                }
            }
            raw.faces.push(RawFace {
                vertices,
                uv: uvs,
                material,
                smooth: mesh.face_smoothing.get(f).copied().unwrap_or(false),
            });
        }
        meshes.push(raw);
    }
    skipped.sort_unstable();
    skipped.dedup();
    if !skipped.is_empty() {
        notes.push(format!(
            "FBX {} data not imported (geometry only)",
            skipped.join(", ")
        ));
    }
    Ok(meshes)
}

/// The mesh's UV set names in file order; a set with no name, or one
/// named like an earlier set, is called `UVSet<n>` (n counting from 1).
fn uv_set_names(mesh: &ufbx::Mesh) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for (i, set) in mesh.uv_sets.iter().enumerate() {
        let name = set.name.to_string();
        let name = if name.trim().is_empty() || names.contains(&name) {
            format!("UVSet{}", i + 1)
        } else {
            name
        };
        names.push(name);
    }
    names
}

/// One UV set's coordinates at these corners, when the set has any.
fn corner_uvs(set: &ufbx::VertexVec2, corners: std::ops::Range<usize>) -> Option<Vec<DVec2>> {
    set.exists.then(|| {
        corners
            .map(|i| {
                let t = set.values[set.indices[i] as usize];
                DVec2::new(t.x, t.y)
            })
            .collect()
    })
}

/// The material's diffuse colour as Operandi settings, PBR base colour
/// first where the file has one.
fn read_material(m: &ufbx::Material) -> Option<crate::Material> {
    let map = if m.pbr.base_color.has_value {
        &m.pbr.base_color
    } else if m.fbx.diffuse_color.has_value {
        &m.fbx.diffuse_color
    } else {
        return None;
    };
    let c = map.value_vec4;
    let material = crate::Material {
        color: [c.x, c.y, c.z].map(|v| v.clamp(0.0, 1.0)),
        diffuse: 1.0,
        ..Default::default()
    };
    material.validate().is_ok().then_some(material)
}
