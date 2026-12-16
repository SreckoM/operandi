//! Polygon Bevel as a Mesh Stack operation (#872).
use super::mesh_stack_builtin::{FRONT_SIDES, check, choice, count, distance, front_and_sides};
use super::meshop_types::{Field, FieldKind, OpContext, OpDef, Typed, TypedOp};
use crate::{Mesh, Result};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// Polygon Bevel's values. Every option of the Bevel tool has a value
/// here (MFP lane 4, 2026-12-16), saved under the reference's names
/// (`srand`, `edgeRail`, ...) so `item.channel` scripts port. Values
/// added later are read as their defaults from older files.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct BevelOp {
    pub shift: f64,
    /// Shift's random +/- range.
    #[serde(rename = "srand")]
    pub shift_range: f64,
    pub inset: f64,
    /// Inset's random +/- range.
    #[serde(rename = "irand")]
    pub inset_range: f64,
    /// 0 Inner, 1 Outer.
    pub edges: u32,
    #[serde(rename = "useMat")]
    pub use_material: bool,
    #[serde(rename = "matName")]
    pub material: String,
    /// Group Polygons: bevel touching polygons as one region.
    pub group: bool,
    /// 0 Connected, 1 U, 2 V (the reference's none, u, v).
    pub uvs: u32,
    pub segments: u32,
    /// Reverse Direction, Reverse Inset and Keep Aspect shape a bevel
    /// profile; a step has no profile yet, so they are stored only.
    #[serde(rename = "reversex")]
    pub reverse_direction: bool,
    #[serde(rename = "reversey")]
    pub reverse_inset: bool,
    #[serde(rename = "aspect")]
    pub keep_aspect: bool,
    pub auto_weld: bool,
    pub thicken: bool,
    pub square: bool,
    pub edge_rail: bool,
    pub offset_even: bool,
    /// Profile Start Index: stored only, like the profile rows above.
    pub prof_rotate: u32,
    /// Radians (the tool keeps degrees).
    pub max_angle: f64,
    pub use_vertex_normal_map: bool,
    #[serde(rename = "openBound")]
    pub open_boundary: bool,
    pub weld_range: f64,
    /// Falloff Weight in the reference's order: 0 Vertex, 1 Polygon,
    /// 2 Averaged.
    #[serde(rename = "falloffAveraged")]
    pub falloff_weight: u32,
    pub falloff_shift: bool,
    pub falloff_inset: bool,
}

/// Choice orders as saved (the reference's option order).
const EDGES: [crate::BevelEdges; 2] = [crate::BevelEdges::Inner, crate::BevelEdges::Outer];
const UVS: [crate::BevelUvs; 3] = [
    crate::BevelUvs::Connected,
    crate::BevelUvs::U,
    crate::BevelUvs::V,
];
const FALLOFF_WEIGHTS: [crate::BevelFalloff; 3] = [
    crate::BevelFalloff::Vertex,
    crate::BevelFalloff::Polygon,
    crate::BevelFalloff::Averaged,
];
/// Largest Profile Start Index accepted; a profile never has more points.
const MAX_PROFILE_START: u32 = 4096;

fn index_of<T: PartialEq>(all: &[T], value: &T) -> u32 {
    all.iter().position(|v| v == value).unwrap_or(0) as u32
}
fn pick<T: Copy>(all: &[T], index: u32, what: &str) -> Result<T> {
    all.get(index as usize)
        .copied()
        .ok_or_else(|| format!("{what} must be 0 to {}", all.len() - 1))
}

impl Default for BevelOp {
    fn default() -> Self {
        let o = crate::BevelOptions::default();
        Self {
            shift: 0.,
            shift_range: o.shift_range,
            inset: 0.,
            inset_range: o.inset_range,
            edges: index_of(&EDGES, &o.edges),
            use_material: o.use_material,
            material: o.material.clone(),
            group: true,
            uvs: index_of(&UVS, &o.uvs),
            segments: o.segments,
            reverse_direction: o.reverse_direction,
            reverse_inset: o.reverse_inset,
            keep_aspect: o.keep_aspect,
            auto_weld: o.auto_weld,
            thicken: o.thicken,
            square: o.square,
            edge_rail: o.edge_rail,
            offset_even: o.offset_even,
            prof_rotate: 0,
            max_angle: o.max_angle.to_radians(),
            use_vertex_normal_map: o.use_normal_map,
            open_boundary: o.open_boundary,
            weld_range: o.weld_range,
            falloff_weight: index_of(&FALLOFF_WEIGHTS, &o.falloff),
            falloff_shift: o.falloff_shift,
            falloff_inset: o.falloff_inset,
        }
    }
}

impl BevelOp {
    /// The tool's options for these values; an out-of-range choice (a
    /// script's) is an error, not a guess (SAFE-10).
    fn options(&self) -> Result<crate::BevelOptions> {
        super::mesh_stack_builtin::finite(
            &[self.shift_range, self.inset_range, self.max_angle],
            "Polygon Bevel",
        )?;
        if self.prof_rotate > MAX_PROFILE_START {
            return Err(format!(
                "Profile Start Index must be 0 to {MAX_PROFILE_START}"
            ));
        }
        Ok(crate::BevelOptions {
            shift_range: self.shift_range,
            inset_range: self.inset_range,
            edges: pick(&EDGES, self.edges, "Edges")?,
            use_material: self.use_material,
            material: self.material.clone(),
            segments: self.segments,
            square: self.square,
            edge_rail: self.edge_rail,
            offset_even: self.offset_even,
            thicken: self.thicken,
            max_angle: self.max_angle.to_degrees(),
            use_normal_map: self.use_vertex_normal_map,
            open_boundary: self.open_boundary,
            auto_weld: self.auto_weld,
            weld_range: self.weld_range,
            falloff: pick(&FALLOFF_WEIGHTS, self.falloff_weight, "Falloff Weight")?,
            falloff_shift: self.falloff_shift,
            falloff_inset: self.falloff_inset,
            uvs: pick(&UVS, self.uvs, "Make UVs")?,
            reverse_direction: self.reverse_direction,
            reverse_inset: self.reverse_inset,
            keep_aspect: self.keep_aspect,
            ..Default::default()
        })
    }
}

pub(crate) fn entry() -> Arc<dyn OpDef> {
    Arc::new(
        Typed::<BevelOp>::new(
            "poly.bevel.item",
            "Polygon Bevel",
            "Polygon",
            true,
            fields(),
        )
        .with_groups(FRONT_SIDES),
    )
}

/// The rows in the tool panel's order.
fn fields() -> Vec<Field> {
    vec![
        distance("shift", "Shift"),
        distance("srand", "Shift +/-"),
        distance("inset", "Inset"),
        distance("irand", "Inset +/-"),
        choice("edges", "Edges", &["Inner", "Outer"]),
        check("useMat", "Use Material"),
        Field::new("matName", "Material Name", FieldKind::Text),
        check("group", "Group Polygons"),
        Field::new(
            "segments",
            "Segments",
            FieldKind::Count {
                min: 1,
                max: crate::polygons::bevel::MAX_SEGMENTS,
            },
        ),
        check("square", "Square Corner"),
        check("edgeRail", "Edge Rail"),
        check("offsetEven", "Offset Even"),
        check("thicken", "Thicken Polygons"),
        Field::new("maxAngle", "Max. Smoothing Angle", FieldKind::Angle),
        check("useVertexNormalMap", "Use Vertex Normal Map"),
        check("openBound", "Open Boundary"),
        check("autoWeld", "Auto Weld"),
        distance("weldRange", "Weld Range"),
        choice(
            "falloffAveraged",
            "Falloff Weight",
            &["Vertex", "Polygon", "Averaged"],
        ),
        check("falloffShift", "Falloff Shift"),
        check("falloffInset", "Falloff Inset"),
        check("reversex", "Reverse Direction"),
        check("reversey", "Reverse Inset"),
        check("aspect", "Keep Aspect"),
        count("profRotate", "Profile Start Index", 0, MAX_PROFILE_START),
        choice("uvs", "Make UVs", &["Connected", "U", "V"]),
    ]
}

/// UIC-117: why a stored value has no effect with these values (greyed,
/// never hidden), matching the tool panel's reasons.
fn unavailable(key: &str, values: &serde_json::Value) -> Option<&'static str> {
    match key {
        "weldRange" if values["autoWeld"] != true => Some("Enable Auto Weld to change Weld Range"),
        "matName" if values["useMat"] != true => Some("Turn on Use Material first"),
        "edgeRail" if values["group"] == false => Some("Turn on Group Polygons first"),
        "falloffAveraged" if values["group"] != false => Some("Turn off Group Polygons first"),
        "reversex" | "reversey" | "aspect" | "profRotate" => {
            Some("Only a bevel profile uses this; Polygon Bevel steps have no profile yet")
        }
        _ => None,
    }
}

impl TypedOp for BevelOp {
    /// 3: every tool option (srand ... falloffAveraged), 2026-12-16.
    const VERSION: u32 = 3;

    fn validate(&self) -> Result<()> {
        crate::polygons::bevel::check_amounts(self.shift, self.inset, &self.options()?)
    }

    fn field_unavailable(key: &str, values: &serde_json::Value) -> Option<String> {
        unavailable(key, values).map(Into::into)
    }

    fn run(&self, ctx: &OpContext) -> Result<Mesh> {
        let o = self;
        let whole = ctx.chosen()?.is_empty();
        let faces = ctx.chosen_or_all()?;
        let options = self.options()?;
        // #43: the Falloff below weighs the shift and inset, as the tool's.
        let weights = ctx.point_weights();
        let bevel = |group: bool| {
            crate::bevel_geometry_applied(
                ctx.input,
                &faces,
                o.shift,
                o.inset,
                group,
                &options,
                weights.as_deref(),
                None,
            )
        };
        let r = match bevel(o.group) {
            Ok(r) => r,
            // A whole closed mesh has no region edge to group by; bevel
            // each polygon instead (MOQ-11, provisional).
            Err(_) if whole && o.group => bevel(false)?,
            // GitHub #25/#29: a rule or random selection often picks
            // regions a grouped bevel can't take in one go (islands
            // touching at a corner, a whole closed part). Bevel each
            // region on its own instead of failing (MOQ-31, provisional).
            Err(e) if o.group => {
                match bevel_by_region(ctx.input, &faces, o, &options, weights.as_deref()) {
                    Some(r) => r,
                    None => return Err(e),
                }
            }
            Err(e) => return Err(e),
        };
        Ok(front_and_sides(ctx, r.mesh, &r.selected))
    }
}

/// Polygon Bevel with Group Polygons on, one edge-connected region at a
/// time (MOQ-31): each region is bevelled as a group, and a region a
/// grouped bevel refuses (a whole closed part, a pinched outline) is
/// bevelled polygon by polygon. Bevel keeps the input's polygon numbers
/// and adds the new polygons after them, so the regions still to go keep
/// their numbers; `None` when that doesn't hold or a region still fails.
fn bevel_by_region(
    input: &Mesh,
    faces: &[u32],
    o: &BevelOp,
    options: &crate::BevelOptions,
    weights: Option<&[f64]>,
) -> Option<crate::BevelResult> {
    let regions = edge_connected_regions(input, faces);
    let mut mesh = input.clone();
    let mut fronts = Vec::new();
    for region in regions {
        // Bevel keeps the input's points first, so the weights still line
        // up with them; points an earlier region added get full weight.
        let run = |m: &Mesh, group: bool| {
            let w = weights.map(|w| {
                let mut w = w.to_vec();
                w.resize(m.vertices.len(), 1.);
                w
            });
            crate::bevel_geometry_applied(
                m,
                &region,
                o.shift,
                o.inset,
                group,
                options,
                w.as_deref(),
                None,
            )
        };
        let r = run(&mesh, true).or_else(|_| run(&mesh, false)).ok()?;
        let mut kept = r.selected.clone();
        kept.sort_unstable();
        let mut want = region.clone();
        want.sort_unstable();
        if kept != want || r.mesh.faces.len() < mesh.faces.len() {
            return None;
        }
        fronts.extend(r.selected);
        mesh = r.mesh;
    }
    Some(crate::BevelResult {
        mesh,
        selected: fronts,
    })
}

/// `faces` split into groups joined by shared edges, each in `faces`'
/// order.
fn edge_connected_regions(mesh: &Mesh, faces: &[u32]) -> Vec<Vec<u32>> {
    use std::collections::HashMap;
    let mut by_edge: HashMap<(u32, u32), Vec<usize>> = HashMap::new();
    for (i, &f) in faces.iter().enumerate() {
        let v = &mesh.faces[f as usize].vertices;
        for c in 0..v.len() {
            let (a, b) = (v[c], v[(c + 1) % v.len()]);
            by_edge.entry((a.min(b), a.max(b))).or_default().push(i);
        }
    }
    // Union-find over positions in `faces`.
    let mut parent: Vec<usize> = (0..faces.len()).collect();
    fn root(parent: &mut [usize], mut i: usize) -> usize {
        while parent[i] != i {
            parent[i] = parent[parent[i]];
            i = parent[i];
        }
        i
    }
    for users in by_edge.values() {
        for w in users.windows(2) {
            let (a, b) = (root(&mut parent, w[0]), root(&mut parent, w[1]));
            parent[a.max(b)] = a.min(b);
        }
    }
    let mut order: Vec<usize> = Vec::new();
    let mut groups: HashMap<usize, Vec<u32>> = HashMap::new();
    for (i, &f) in faces.iter().enumerate() {
        let r = root(&mut parent, i);
        if !groups.contains_key(&r) {
            order.push(r);
        }
        groups.entry(r).or_default().push(f);
    }
    order
        .into_iter()
        .filter_map(|r| groups.remove(&r))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_2_values_read_with_the_new_defaults() {
        let old = serde_json::json!({
            "shift": 0.1, "inset": 0.05, "group": true, "segments": 2,
            "autoWeld": false, "weldRange": 0.0001,
            "falloffShift": true, "falloffInset": true
        });
        let op: BevelOp = serde_json::from_value(old).unwrap();
        assert_eq!(
            op,
            BevelOp {
                shift: 0.1,
                inset: 0.05,
                segments: 2,
                ..BevelOp::default()
            }
        );
        assert_eq!(
            op.options().unwrap(),
            crate::BevelOptions {
                segments: 2,
                ..Default::default()
            }
        );
    }

    #[test]
    fn rows_grey_like_the_tool_panel() {
        let values = serde_json::to_value(BevelOp::default()).unwrap();
        for key in [
            "weldRange",
            "matName",
            "falloffAveraged",
            "reversex",
            "profRotate",
        ] {
            assert!(unavailable(key, &values).is_some(), "{key}");
        }
        assert!(unavailable("edgeRail", &values).is_none());
        let every: Vec<String> = values.as_object().unwrap().keys().cloned().collect();
        let shown: Vec<String> = fields().iter().map(|f| f.key.to_string()).collect();
        for key in every {
            assert!(shown.contains(&key), "{key} has no row");
        }
    }
}
