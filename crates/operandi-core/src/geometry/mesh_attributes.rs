//! Sparse authored attributes. Missing entries remain absent (never assigned zero).
pub use crate::geometry::normal_rows::{
    CornerNormal, CornerRow, NormalRow, absent_normal_rows, normal_rows_from_options,
    normal_rows_to_options,
};
use crate::packed_mesh::MeshRead;
use crate::{Mesh, PolygonRepresentation, Result};
use glam::{DVec2, DVec3, DVec4};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MeshCrease {
    pub a: u32,
    pub b: u32,
    pub weight: f64,
}
/// Typed sparse authored records for map classes without legacy fixed-vector storage.
/// Defaults affect evaluation only; they never create authored records.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TypedMap {
    pub kind: String,
    pub dimension: u8,
    pub zero_default: bool,
    pub points: BTreeMap<u32, Vec<f64>>,
    pub corners: Vec<Vec<Option<Vec<f64>>>>,
}
/// Internal corner record backing a durable polygon id for Rig Clay.
pub(crate) const CLAY_POLYGON_ID: &str = "operandi.clayPolygonId";

impl TypedMap {
    pub fn effective(&self, mesh: &Mesh, f: usize, c: usize) -> Option<Vec<f64>> {
        self.corners
            .get(f)
            .and_then(|v| v.get(c).cloned().flatten())
            .or_else(|| {
                mesh.faces
                    .get(f)
                    .and_then(|face| face.vertices.get(c))
                    .and_then(|v| self.points.get(v))
                    .cloned()
            })
            .or_else(|| self.zero_default.then(|| vec![0.; self.dimension as usize]))
    }
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MeshAttributes {
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub typed_maps: BTreeMap<String, TypedMap>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub vertex_sets: BTreeMap<String, BTreeSet<u32>>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub polygon_sets: BTreeMap<String, BTreeSet<u32>>,
    /// Named edge selection sets: each edge by its two point indices, lower
    /// first. Native version 13.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub edge_sets: BTreeMap<String, BTreeSet<(u32, u32)>>,
    /// Selection set groups: a named, ordered list of the sets it holds.
    /// Only names are stored, so topology edits never touch them. Native
    /// version 13.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub set_groups: BTreeMap<String, Vec<crate::SetRef>>,

    /// EX-008..011: continuous UVs and effective corner overrides are distinct.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub point_uvs: BTreeMap<String, BTreeMap<u32, DVec2>>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub corner_weights: BTreeMap<String, Vec<Vec<Option<f64>>>>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub corner_colors: BTreeMap<String, Vec<Vec<Option<DVec4>>>>,
    /// Exact exceptional edge incidences produced by admitted Thick facing.
    /// This does not admit arbitrary nonmanifold input to modeling operations.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub extrude_edge_uses: BTreeMap<String, Vec<[u32; 3]>>,
    /// Authored relative morph deltas; absent records evaluate to zero. SA-007
    /// specifies zero new Spike deltas, not a universal attribute-average rule.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub relative_morphs: BTreeMap<String, BTreeMap<u32, DVec3>>,
    /// Optional per-face smoothing group labels. Empty is the legacy bool-only
    /// representation; this records identity without claiming evaluated shading.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub smoothing_labels: Vec<Option<String>>,

    /// Empty denotes legacy all-Face. Otherwise one representation per face.
    pub representations: Vec<PolygonRepresentation>,
    pub creases: Vec<MeshCrease>,
    /// Per-map face/corner assignment identities. None means ownership is unknown
    /// for legacy assigned coordinates, or unassigned when the UV slot is absent.
    /// Coordinates remain in Mesh::uv_maps. Never merge records by equal values.
    pub uv_records: BTreeMap<String, Vec<Vec<Option<u32>>>>,
    /// Explicit creation order for supplied normal maps (BV-R12). Legacy
    /// single-map documents need no metadata; multiple unordered maps refuse
    /// directional ownership rather than assuming lexical or active-map order.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub normal_map_order: Vec<String>,
    /// Written packed once a map is big (mesh_pack.rs, native version 93).
    #[serde(with = "crate::mesh_pack::normal_maps")]
    pub corner_normals: BTreeMap<String, Vec<NormalRow>>,
    pub point_weights: BTreeMap<String, BTreeMap<u32, f64>>,
    pub point_colors: BTreeMap<String, BTreeMap<u32, DVec4>>,
    /// Explicit observed degenerate cage faces, not a global validation bypass.
    pub degenerate_faces: BTreeSet<u32>,
    /// Solid Sketch nodes, so the tool can pick the sketch up again
    /// (solid_sketch_store.rs, native version 45).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub solid_sketch: Option<Box<crate::solid_sketch_store::StoredSketch>>,
    /// The selected (current) UV map, which every UV tool, the UV view and
    /// Unwrap act on (UVE-1 section 1, UVT-01; uv_maps.rs). `None`, or a
    /// name the mesh no longer has, falls back to `target_uv_map`'s choice.
    /// Native version 47.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub current_uv_map: Option<String>,
    /// The kept order of vertex maps, per kind (`MapKind::word`: "uv",
    /// "weight" ...): the order a file listed them in, or a person moved
    /// them to (vertex_map_order.rs, VMO-01..08). Maps it doesn't name come
    /// after, by name. Native version 144.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub map_order: BTreeMap<String, Vec<String>>,
}
impl MeshAttributes {
    pub fn has_typed_data(&self) -> bool {
        !self.typed_maps.is_empty()
            || !self.vertex_sets.is_empty()
            || !self.polygon_sets.is_empty()
            || !self.edge_sets.is_empty()
    }

    /// Every check `Mesh::validate` makes of a mesh's attributes, in this
    /// order; the first one that fails is the error.
    pub fn validate(&self, mesh: &Mesh) -> Result<()> {
        self.validate_before_creases(mesh)?;
        self.validate_creases(mesh)?;
        self.validate_uv_records(mesh)?;
        self.validate_after_uv_records(mesh)
    }

    /// `validate` against a mesh in either form, for attributes with no
    /// creases and no UV record ids (the two checks that need the open
    /// mesh's edge list and UV rows). `None` when it has either: the
    /// caller then validates the open form.
    pub(crate) fn validate_plain(&self, mesh: &dyn MeshRead) -> Option<Result<()>> {
        if !self.creases.is_empty() || !self.uv_records.is_empty() {
            return None;
        }
        let run = || {
            self.validate_before_creases(mesh)?;
            // All `validate_creases` checks when there are no creases.
            if !self.representations.is_empty()
                && self.representations.len() != mesh.polygon_count()
            {
                return Err("Invalid polygon representation count".into());
            }
            self.validate_after_uv_records(mesh)
        };
        Some(run())
    }

    fn validate_before_creases(&self, mesh: &(impl MeshRead + ?Sized)) -> Result<()> {
        self.validate_typed_maps(mesh)?;
        self.validate_sets(mesh)?;
        self.validate_extrude_maps(mesh)?;
        self.validate_labels_and_morphs(mesh)
    }

    fn validate_after_uv_records(&self, mesh: &(impl MeshRead + ?Sized)) -> Result<()> {
        self.validate_normal_maps(mesh)?;
        self.validate_point_maps(mesh)
    }

    /// Typed maps, and how many maps and sets a mesh may hold.
    fn validate_typed_maps(&self, mesh: &(impl MeshRead + ?Sized)) -> Result<()> {
        let user_maps =
            self.typed_maps.len() - usize::from(self.typed_maps.contains_key(CLAY_POLYGON_ID));
        if user_maps > 64
            || self.vertex_sets.len() > 1024
            || self.polygon_sets.len() > 1024
            || self.edge_sets.len() > 1024
            || self.set_groups.len() > 1024
        {
            return Err("Typed map/set budget exceeded".into());
        }
        for (name, m) in &self.typed_maps {
            let dimension = match m.kind.as_str() {
                "uv2" => 2,
                "weight1" => 1,
                "rgba4" | CLAY_POLYGON_ID => 4,
                "normal3" | "relative_morph3" | "rgb3" | "vector3" | "absolute_position3"
                | "pose_shape3" => 3,
                "tangent_basis6" | "position_derivative6" => 6,
                _ => return Err(format!("Unsupported typed map {name}: {}", m.kind)),
            };
            let valid = |v: &Vec<f64>| v.len() == dimension && v.iter().all(|x| x.is_finite());
            if name.len() > 1_048_576
                || m.dimension as usize != dimension
                || ((name == CLAY_POLYGON_ID || m.kind == CLAY_POLYGON_ID)
                    && (name != &m.kind || !m.points.is_empty() || m.zero_default))
                || m.points
                    .iter()
                    .any(|(&v, x)| v as usize >= mesh.point_count() || !valid(x))
                || (!m.corners.is_empty()
                    && (m.corners.len() != mesh.polygon_count()
                        || m.corners.iter().enumerate().any(|(f, cs)| {
                            cs.len() != mesh.polygon(f).len()
                                || cs.iter().flatten().any(|v| !valid(v))
                        })))
                || (m.kind == "relative_morph3" && m.corners.iter().flatten().any(Option::is_some))
            {
                return Err(format!("Invalid typed map {name}"));
            }
        }
        Ok(())
    }

    /// Vertex, polygon and edge selection sets and their groups.
    fn validate_sets(&self, mesh: &(impl MeshRead + ?Sized)) -> Result<()> {
        for (name, set) in &self.vertex_sets {
            if name.len() > 1_048_576 || set.iter().any(|&v| v as usize >= mesh.point_count()) {
                return Err("Invalid vertex set".into());
            }
        }
        for (name, set) in &self.polygon_sets {
            if name.len() > 1_048_576 || set.iter().any(|&f| f as usize >= mesh.polygon_count()) {
                return Err("Invalid polygon set".into());
            }
        }
        // Edge set members must name points that exist; an edge that a later
        // edit removed is dropped when that edit is recorded
        // (`selection_sets::prune_edge_sets`), so it is not an error here.
        for (name, set) in &self.edge_sets {
            if name.len() > 1_048_576
                || set
                    .iter()
                    .any(|&(a, b)| a >= b || b as usize >= mesh.point_count())
            {
                return Err("Invalid edge set".into());
            }
        }
        for (name, sets) in &self.set_groups {
            if name.len() > 1_048_576 || sets.len() > 4096 {
                return Err("Invalid selection set group".into());
            }
        }
        Ok(())
    }

    /// Continuous UVs and the corner weight and colour maps.
    fn validate_extrude_maps(&self, mesh: &(impl MeshRead + ?Sized)) -> Result<()> {
        if self.point_uvs.len() > 64
            || self.corner_weights.len() > 64
            || self.corner_colors.len() > 64
            || self
                .point_uvs
                .keys()
                .chain(self.corner_weights.keys())
                .chain(self.corner_colors.keys())
                .any(|name| name.len() > 1_048_576)
        {
            return Err("Extrude map storage budget exceeded".into());
        }
        for (name, map) in &self.point_uvs {
            if mesh.uv_map(name).is_none()
                || map
                    .iter()
                    .any(|(&v, p)| v as usize >= mesh.point_count() || !p.is_finite())
            {
                return Err("Invalid continuous UV map".into());
            }
        }
        for map in self.corner_weights.values() {
            if map.len() != mesh.polygon_count()
                || map.iter().enumerate().any(|(f, m)| {
                    m.len() != mesh.polygon(f).len() || m.iter().flatten().any(|v| !v.is_finite())
                })
            {
                return Err("Invalid corner weight map".into());
            }
        }
        for map in self.corner_colors.values() {
            if map.len() != mesh.polygon_count()
                || map.iter().enumerate().any(|(f, m)| {
                    m.len() != mesh.polygon(f).len() || m.iter().flatten().any(|v| !v.is_finite())
                })
            {
                return Err("Invalid corner color map".into());
            }
        }
        Ok(())
    }

    /// Smoothing labels and relative morph maps.
    fn validate_labels_and_morphs(&self, mesh: &(impl MeshRead + ?Sized)) -> Result<()> {
        if !self.smoothing_labels.is_empty() && self.smoothing_labels.len() != mesh.polygon_count()
        {
            return Err("Invalid smoothing label face count".into());
        }
        if self.relative_morphs.len() > 64
            || self
                .relative_morphs
                .keys()
                .any(|name| name.len() > 1_048_576)
            || self
                .smoothing_labels
                .iter()
                .flatten()
                .any(|label| label.len() > 1_048_576)
        {
            return Err("Relative morph/smoothing label storage budget exceeded".into());
        }
        for map in self.relative_morphs.values() {
            if map
                .iter()
                .any(|(&v, delta)| v as usize >= mesh.point_count() || !delta.is_finite())
            {
                return Err("Invalid relative morph delta".into());
            }
        }
        Ok(())
    }

    /// The polygon kind list and the creases.
    fn validate_creases(&self, mesh: &Mesh) -> Result<()> {
        if !self.representations.is_empty() && self.representations.len() != mesh.faces.len() {
            return Err("Invalid polygon representation count".into());
        }
        let edges: BTreeSet<_> = if self.creases.is_empty() {
            BTreeSet::new()
        } else {
            mesh.edges().into_iter().collect()
        };
        let mut seen = BTreeSet::new();
        for c in &self.creases {
            if !c.weight.is_finite()
                || c.a >= c.b
                || !edges.contains(&(c.a, c.b))
                || !seen.insert((c.a, c.b))
            {
                return Err("Invalid or duplicate crease".into());
            }
        }
        Ok(())
    }

    /// UV record ids: one vertex and value per id.
    fn validate_uv_records(&self, mesh: &Mesh) -> Result<()> {
        for (name, records) in &self.uv_records {
            let map = mesh
                .uv_maps
                .get(name)
                .ok_or("UV record map has no coordinate map")?;
            if records.len() != mesh.faces.len() || map.len() != mesh.faces.len() {
                return Err("Invalid UV record face count".into());
            }
            let mut assignments = BTreeMap::<u32, (u32, DVec2)>::new();
            for ((ids, uvs), face) in records.iter().zip(map).zip(&mesh.faces) {
                if ids.len() != face.vertices.len() || uvs.len() != face.vertices.len() {
                    return Err("Invalid UV record corner count".into());
                }
                for ((record, uv), &vertex) in ids.iter().zip(uvs).zip(&face.vertices) {
                    if let Some(id) = record {
                        let value = uv.ok_or("UV record ID assigned to an absent coordinate")?;
                        if !value.is_finite() {
                            return Err("Non-finite UV assignment".into());
                        }
                        if let Some(previous) = assignments.insert(*id, (vertex, value))
                            && previous != (vertex, value)
                        {
                            return Err("UV record reused for a different vertex or value".into());
                        }
                    }
                }
            }
        }
        Ok(())
    }

    /// Vertex normal maps and their creation order.
    fn validate_normal_maps(&self, mesh: &(impl MeshRead + ?Sized)) -> Result<()> {
        if !self.normal_map_order.is_empty()
            && (self.normal_map_order.len() != self.corner_normals.len()
                || self.normal_map_order.iter().collect::<BTreeSet<_>>().len()
                    != self.normal_map_order.len()
                || self
                    .normal_map_order
                    .iter()
                    .any(|n| !self.corner_normals.contains_key(n)))
        {
            return Err("Invalid normal-map creation order".into());
        }
        for (name, normals) in &self.corner_normals {
            if name.is_empty()
                || normals.len() != mesh.polygon_count()
                || normals.iter().enumerate().any(|(f, n)| {
                    n.len() != mesh.polygon(f).len() || n.iter().flatten().any(|v| !v.is_finite())
                })
            {
                return Err("Invalid sparse normal map".into());
            }
        }
        Ok(())
    }

    /// Point weights and colours, and the degenerate polygon list.
    fn validate_point_maps(&self, mesh: &(impl MeshRead + ?Sized)) -> Result<()> {
        for map in self.point_weights.values() {
            for (&v, w) in map {
                if v as usize >= mesh.point_count() || !w.is_finite() {
                    return Err("Invalid point weight".into());
                }
            }
        }
        for map in self.point_colors.values() {
            for (&v, c) in map {
                if v as usize >= mesh.point_count() || !c.is_finite() {
                    return Err("Invalid point color".into());
                }
            }
        }
        if self
            .degenerate_faces
            .iter()
            .any(|&f| f as usize >= mesh.polygon_count())
        {
            return Err("Invalid degenerate face index".into());
        }
        Ok(())
    }
}

/// Atomic append preserving all original vertex IDs, cycles, tags and assignments.
/// New map/normal slots on existing geometry are absent; equal UV coordinates
/// never merge corners. Crease IDs are offset, not regenerated from edge order.
/// The rules live in the shared mesh-data helper (`mesh_carry/append.rs`).
pub fn append_mesh(target: &mut Mesh, generated: Mesh) -> Result<()> {
    crate::geometry::mesh_carry::append(target, generated)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Face;

    fn triangle() -> Mesh {
        Mesh {
            vertices: vec![DVec3::ZERO, DVec3::X, DVec3::Y],
            faces: vec![Face {
                vertices: vec![0, 1, 2],
                uv: None,
                material: "material".into(),
                smooth: true,
                part: Some("part".into()),
                material_label: None,
            }]
            .into(),
            ..Mesh::default()
        }
    }

    fn attributed() -> Mesh {
        let mut mesh = triangle();
        mesh.uv_maps
            .insert("uv".into(), vec![vec![Some(DVec2::X), None, None]]);
        let a = &mut mesh.attributes;
        a.typed_maps.insert(
            "typed".into(),
            TypedMap {
                kind: "weight1".into(),
                dimension: 1,
                zero_default: false,
                points: [(1, vec![0.5])].into(),
                corners: vec![vec![Some(vec![0.75]), None, None]],
            },
        );
        a.vertex_sets.insert("vertices".into(), [1].into());
        a.polygon_sets.insert("polygons".into(), [0].into());
        a.point_uvs.insert("uv".into(), [(1, DVec2::Y)].into());
        a.corner_weights
            .insert("weight".into(), vec![vec![Some(0.25), None, None]]);
        a.corner_colors
            .insert("color".into(), vec![vec![Some(DVec4::ONE), None, None]]);
        a.relative_morphs
            .insert("morph".into(), [(2, DVec3::Z)].into());
        a.smoothing_labels = vec![Some("smooth".into())];
        a.representations = vec![PolygonRepresentation::Face];
        a.uv_records
            .insert("uv".into(), vec![vec![Some(3), None, None]]);
        a.corner_normals.insert(
            "normal".into(),
            vec![vec![Some(DVec3::Z), None, None].into()],
        );
        a.normal_map_order = vec!["normal".into()];
        a.creases.push(MeshCrease {
            a: 0,
            b: 1,
            weight: 0.5,
        });
        a.point_weights.insert("weight".into(), [(1, 0.25)].into());
        a.point_colors
            .insert("color".into(), [(2, DVec4::ONE)].into());
        mesh.validate().unwrap();
        mesh
    }

    #[test]
    fn mesh_attributes_append_plain_and_empty_meshes() {
        let original = triangle();
        let mut mesh = original.clone();
        append_mesh(&mut mesh, Mesh::default()).unwrap();
        assert_eq!(mesh, original);
        let mut empty = Mesh::default();
        append_mesh(&mut empty, original.clone()).unwrap();
        assert_eq!(empty, original);
        append_mesh(&mut mesh, original).unwrap();
        assert_eq!(mesh.faces[1].vertices, [3, 4, 5]);
        assert_eq!(mesh.faces[1].material, "material");
        assert_eq!(&*mesh.attributes, &MeshAttributes::default());
        assert!(mesh.uv_maps.is_empty());
        let mut empty = Mesh::default();
        append_mesh(&mut empty, Mesh::default()).unwrap();
        assert_eq!(empty, Mesh::default());
    }

    #[test]
    fn mesh_attributes_append_shared_maps_and_indices() {
        let mut mesh = attributed();
        append_mesh(&mut mesh, attributed()).unwrap();
        let a = &mesh.attributes;
        assert_eq!(mesh.faces[1].vertices, [3, 4, 5]);
        assert_eq!(a.vertex_sets["vertices"], [1, 4].into());
        assert_eq!(a.polygon_sets["polygons"], [0, 1].into());
        assert_eq!(
            a.typed_maps["typed"]
                .points
                .keys()
                .copied()
                .collect::<Vec<_>>(),
            [1, 4]
        );
        assert_eq!(a.typed_maps["typed"].corners[1][0], Some(vec![0.75]));
        assert_eq!(a.point_uvs["uv"].get(&4), Some(&DVec2::Y));
        assert_eq!(mesh.uv_maps["uv"][1][0], Some(DVec2::X));
        assert_eq!(
            a.uv_records["uv"],
            vec![vec![Some(3), None, None], vec![Some(7), None, None]]
        );
        assert_eq!(a.corner_weights["weight"][1][0], Some(0.25));
        assert_eq!(a.corner_colors["color"][1][0], Some(DVec4::ONE));
        assert_eq!(a.corner_normals["normal"][1][0], Some(DVec3::Z));
        assert_eq!(a.normal_map_order, ["normal"]);
        assert_eq!(a.relative_morphs["morph"].get(&5), Some(&DVec3::Z));
        assert_eq!(a.point_weights["weight"].get(&4), Some(&0.25));
        assert_eq!(a.point_colors["color"].get(&5), Some(&DVec4::ONE));
        assert_eq!(
            a.smoothing_labels,
            [Some("smooth".into()), Some("smooth".into())]
        );
        assert_eq!(a.representations, [PolygonRepresentation::Face; 2]);
        assert_eq!(
            a.creases[1],
            MeshCrease {
                a: 3,
                b: 4,
                weight: 0.5
            }
        );
        mesh.validate().unwrap();
    }

    #[test]
    fn mesh_attributes_append_maps_on_only_one_side() {
        for source_has_attributes in [false, true] {
            let (mut target, source) = if source_has_attributes {
                (triangle(), attributed())
            } else {
                (attributed(), triangle())
            };
            append_mesh(&mut target, source).unwrap();
            let present = usize::from(source_has_attributes);
            let absent = 1 - present;
            let a = &target.attributes;
            assert_eq!(target.uv_maps["uv"][absent], vec![None; 3]);
            assert_eq!(target.uv_maps["uv"][present][0], Some(DVec2::X));
            assert_eq!(a.typed_maps["typed"].corners[absent], vec![None; 3]);
            assert_eq!(a.corner_weights["weight"][absent], vec![None; 3]);
            assert_eq!(a.corner_colors["color"][absent], vec![None; 3]);
            assert_eq!(a.corner_normals["normal"][absent], vec![None; 3]);
            assert_eq!(a.uv_records["uv"][absent], vec![None; 3]);
            assert_eq!(a.smoothing_labels[absent], None);
            assert_eq!(a.smoothing_labels[present].as_deref(), Some("smooth"));
            assert_eq!(a.representations.len(), 2);
            let offset = if source_has_attributes { 3 } else { 0 };
            assert!(a.vertex_sets["vertices"].contains(&(1 + offset)));
            assert!(a.point_uvs["uv"].contains_key(&(1 + offset)));
            assert!(a.point_weights["weight"].contains_key(&(1 + offset)));
            assert!(a.point_colors["color"].contains_key(&(2 + offset)));
            assert!(a.relative_morphs["morph"].contains_key(&(2 + offset)));
            target.validate().unwrap();
        }
    }

    #[test]
    fn mesh_attributes_effective_and_validation() {
        let mesh = attributed();
        let mut map = mesh.attributes.typed_maps["typed"].clone();
        assert_eq!(map.effective(&mesh, 0, 0), Some(vec![0.75]));
        assert_eq!(map.effective(&mesh, 0, 1), Some(vec![0.5]));
        assert_eq!(map.effective(&mesh, 0, 2), None);
        map.zero_default = true;
        assert_eq!(map.effective(&mesh, 0, 2), Some(vec![0.0]));
        assert_eq!(map.effective(&mesh, 99, 99), Some(vec![0.0]));
        assert!(mesh.attributes.has_typed_data());
        assert!(!MeshAttributes::default().has_typed_data());
        let mut invalid = (*mesh.attributes).clone();
        invalid
            .typed_maps
            .get_mut("typed")
            .unwrap()
            .points
            .insert(9, vec![1.0]);
        assert!(invalid.validate(&mesh).is_err());
    }

    #[test]
    fn mesh_attributes_append_errors_are_atomic() {
        let mut target = attributed();
        let before = target.clone();
        let mut source = attributed();
        source
            .attributes
            .typed_maps
            .get_mut("typed")
            .unwrap()
            .zero_default = true;
        assert!(append_mesh(&mut target, source).is_err());
        assert_eq!(target, before);
        let mut invalid = triangle();
        invalid
            .attributes
            .vertex_sets
            .insert("bad".into(), [9].into());
        assert!(append_mesh(&mut target, invalid).is_err());
        assert_eq!(target, before);
    }

    /// Astra P3-002: edge sets move with their points, and selection-set
    /// groups of the same name combine (Jason, 2026-11-22).
    #[test]
    fn append_keeps_edge_sets_and_combines_set_groups() {
        use crate::{SetKind, SetRef};
        let set = |name: &str| SetRef {
            kind: SetKind::Polygon,
            name: name.into(),
        };
        let mut target = triangle();
        target
            .attributes
            .edge_sets
            .insert("rim".into(), [(0, 1)].into());
        target
            .attributes
            .set_groups
            .insert("parts".into(), vec![set("a"), set("b")]);
        let mut generated = triangle();
        generated
            .attributes
            .edge_sets
            .insert("rim".into(), [(1, 2)].into());
        generated
            .attributes
            .edge_sets
            .insert("seam".into(), [(0, 2)].into());
        generated
            .attributes
            .set_groups
            .insert("parts".into(), vec![set("b"), set("c")]);
        append_mesh(&mut target, generated).unwrap();
        let a = &target.attributes;
        assert_eq!(a.edge_sets["rim"], [(0, 1), (4, 5)].into());
        assert_eq!(a.edge_sets["seam"], [(3, 5)].into());
        assert_eq!(a.set_groups["parts"], vec![set("a"), set("b"), set("c")]);
    }
}
