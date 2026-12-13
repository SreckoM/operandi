//! Which points a deformer step moves (DI-01..07, deformer influence spec
//! 2026-12-11): deformers have no Selection input. Each has an Influence
//! section instead, whose Type picks the points (Entire Mesh, Weight Map,
//! Vertex Selection Set, Material, Part or Polygon Selection Set) and
//! whose Name row names the map, set or tag. The step's own eye is the
//! Influence Enable (DI-04): Operandi already had one.
//!
//! [`deformers`] wraps a deformer's op type: its form gains the two
//! Influence values, its Selection input goes, and its result is scaled
//! point by point by the influence weight. The Falloffs slot is applied
//! after it by the stack, so falloffs multiply with a weight map (DI-05).
//!
//! Provisional (DI-07): an old deformer's Selection becomes a vertex
//! selection set on the base mesh when every step below it is a deformer
//! (so the points it picked are numbered as in the base mesh); otherwise
//! the step loads as Entire Mesh and says so on its row until its
//! Influence is set.
use crate::meshop_types::InputScope;
use crate::meshop_types::{Field, FieldKind, OpContext, OpDef, OpNote, SelElement};
use crate::{Mesh, Result, Scene};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// The saved name of the Influence Type value.
pub const TYPE_KEY: &str = "influenceType";
/// The saved name of the Influence Name value.
pub const NAME_KEY: &str = "influenceName";
/// Set on a step whose old Selection couldn't be kept (DI-07); cleared
/// when its Influence is edited.
pub const DROPPED_KEY: &str = "influenceSelectionDropped";

/// Influence Type, in the order the spec lists it (DI-02). Saved as its
/// index.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InfluenceType {
    EntireMesh,
    WeightMap,
    VertexSet,
    Material,
    Part,
    PolygonSet,
}
impl InfluenceType {
    pub const ALL: [Self; 6] = [
        Self::EntireMesh,
        Self::WeightMap,
        Self::VertexSet,
        Self::Material,
        Self::Part,
        Self::PolygonSet,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::EntireMesh => "Entire Mesh",
            Self::WeightMap => "Weight Map",
            Self::VertexSet => "Vertex Selection Set",
            Self::Material => "Material",
            Self::Part => "Part",
            Self::PolygonSet => "Polygon Selection Set",
        }
    }
    /// The Name row's label (DI-03); `None` for Entire Mesh, which has none.
    pub fn name_label(self) -> Option<&'static str> {
        match self {
            Self::EntireMesh => None,
            Self::WeightMap => Some("Weight Map Name"),
            Self::VertexSet | Self::PolygonSet => Some("Selection Set Name"),
            Self::Material => Some("Material Name"),
            Self::Part => Some("Part Name"),
        }
    }
    pub fn from_index(i: u64) -> Option<Self> {
        Self::ALL.get(i as usize).copied()
    }
    pub fn index(self) -> u64 {
        Self::ALL.iter().position(|&t| t == self).unwrap_or(0) as u64
    }
}

/// The maps or tags of `kind` that `mesh` has, sorted: what the Name row
/// offers (DI-03).
pub fn names_on(mesh: &Mesh, kind: InfluenceType) -> Vec<String> {
    let a = &mesh.attributes;
    let names: BTreeSet<String> = match kind {
        InfluenceType::EntireMesh => BTreeSet::new(),
        InfluenceType::WeightMap => a.point_weights.keys().cloned().collect(),
        InfluenceType::VertexSet => a.vertex_sets.keys().cloned().collect(),
        InfluenceType::PolygonSet => a.polygon_sets.keys().cloned().collect(),
        InfluenceType::Material => mesh
            .faces
            .iter()
            .map(|f| crate::scene_items::statistics::material_name(&f.material).to_owned())
            .collect(),
        InfluenceType::Part => mesh.faces.iter().filter_map(|f| f.part.clone()).collect(),
    };
    names.into_iter().collect()
}

/// Each point's influence weight (0..1), or `None` when every point
/// counts fully, or why no point moves (an empty or missing name, DI-03).
fn weights(
    mesh: &Mesh,
    kind: InfluenceType,
    name: &str,
) -> std::result::Result<Option<Vec<f64>>, String> {
    if kind == InfluenceType::EntireMesh {
        return Ok(None);
    }
    let what = kind.label();
    if name.trim().is_empty() {
        return Err(format!("Influence: pick a {what} to move any points"));
    }
    let missing = || format!("Influence: the mesh has no {what} \u{201c}{name}\u{201d}");
    let mut w = vec![0.; mesh.vertices.len()];
    let mut set = |i: u32, v: f64| {
        if let Some(x) = w.get_mut(i as usize) {
            *x = v;
        }
    };
    let a = &mesh.attributes;
    match kind {
        InfluenceType::EntireMesh => {}
        InfluenceType::WeightMap => {
            let map = a.point_weights.get(name).ok_or_else(missing)?;
            // DI-Q2 (provisional): weights are clamped to 0..1.
            for (&i, &v) in map {
                set(i, if v.is_finite() { v.clamp(0., 1.) } else { 0. });
            }
        }
        InfluenceType::VertexSet => {
            for &i in a.vertex_sets.get(name).ok_or_else(missing)? {
                set(i, 1.);
            }
        }
        InfluenceType::PolygonSet => {
            let faces = a.polygon_sets.get(name).ok_or_else(missing)?;
            for f in faces.iter().filter_map(|&f| mesh.faces.get(f as usize)) {
                f.vertices.iter().for_each(|&i| set(i, 1.));
            }
        }
        InfluenceType::Material | InfluenceType::Part => {
            let mut any = false;
            for f in mesh.faces.iter() {
                let tagged = match kind {
                    InfluenceType::Material => {
                        crate::scene_items::statistics::material_name(&f.material) == name
                    }
                    _ => f.part.as_deref() == Some(name),
                };
                if tagged {
                    any = true;
                    f.vertices.iter().for_each(|&i| set(i, 1.));
                }
            }
            if !any {
                return Err(missing());
            }
        }
    }
    Ok(Some(w))
}

/// `defs` as deformer steps: an Influence section, no Selection input.
pub fn deformers(defs: Vec<Arc<dyn OpDef>>) -> Vec<Arc<dyn OpDef>> {
    defs.into_iter()
        .map(|inner| {
            let mut fields = inner.fields().to_vec();
            // Drawn in their own Influence section (the Name row's label
            // follows the Type, DI-03), so hidden from the plain form.
            fields.push(Field::new(TYPE_KEY, "Influence Type", FieldKind::Hidden));
            fields.push(Field::new(NAME_KEY, "Influence Name", FieldKind::Hidden));
            fields.push(Field::new(
                DROPPED_KEY,
                "Old Selection Dropped",
                FieldKind::Hidden,
            ));
            Arc::new(Deformer { inner, fields }) as Arc<dyn OpDef>
        })
        .collect()
}

/// A deformer's op type with its Influence (see [`deformers`]).
pub struct Deformer {
    inner: Arc<dyn OpDef>,
    fields: Vec<Field>,
}

/// The Influence values of `values` checked, and the rest (the inner op's
/// own values).
struct Split {
    kind: InfluenceType,
    name: String,
    dropped: bool,
    rest: serde_json::Value,
}
fn split(values: &serde_json::Value) -> Result<Split> {
    let mut rest = values.as_object().cloned().unwrap_or_default();
    let kind = match rest.remove(TYPE_KEY) {
        None | Some(serde_json::Value::Null) => InfluenceType::EntireMesh,
        Some(v) => v
            .as_u64()
            .and_then(InfluenceType::from_index)
            .ok_or("Influence Type must be 0 to 5 (Entire Mesh to Polygon Selection Set)")?,
    };
    let name = match rest.remove(NAME_KEY) {
        None | Some(serde_json::Value::Null) => String::new(),
        Some(serde_json::Value::String(s)) => s,
        Some(_) => return Err("Influence Name must be text".into()),
    };
    let dropped = match rest.remove(DROPPED_KEY) {
        None | Some(serde_json::Value::Null) => false,
        Some(v) => v
            .as_bool()
            .ok_or("Old Selection Dropped must be true or false")?,
    };
    Ok(Split {
        kind,
        name,
        dropped,
        rest: serde_json::Value::Object(rest),
    })
}
/// A deformer step's own values, without the Influence ones: what its
/// value struct reads (Wrap's and Cage's Bind read their step's values).
pub fn own_values(values: &serde_json::Value) -> serde_json::Value {
    let mut map = values.as_object().cloned().unwrap_or_default();
    for k in [TYPE_KEY, NAME_KEY, DROPPED_KEY] {
        map.remove(k);
    }
    serde_json::Value::Object(map)
}
/// `inner` (an object) with the Influence values added.
fn joined(inner: serde_json::Value, s: &Split) -> serde_json::Value {
    let mut map = inner.as_object().cloned().unwrap_or_default();
    map.insert(TYPE_KEY.into(), s.kind.index().into());
    map.insert(NAME_KEY.into(), s.name.clone().into());
    map.insert(DROPPED_KEY.into(), s.dropped.into());
    serde_json::Value::Object(map)
}

impl OpDef for Deformer {
    fn input_scope(&self, values: &serde_json::Value, scene: &crate::Scene) -> InputScope {
        split(values).map_or(InputScope::Live, |s| self.inner.input_scope(&s.rest, scene))
    }

    fn id(&self) -> &str {
        self.inner.id()
    }
    fn label(&self) -> &str {
        self.inner.label()
    }
    fn folder(&self) -> &str {
        self.inner.folder()
    }
    /// DI-01: no Selection input.
    fn takes_selection(&self) -> bool {
        false
    }
    fn has_influence(&self) -> bool {
        true
    }
    fn takes_falloffs(&self) -> bool {
        self.inner.takes_falloffs()
    }
    fn applies_falloff_weights(&self) -> bool {
        self.inner.applies_falloff_weights()
    }
    fn selection_element(&self) -> SelElement {
        SelElement::Point
    }
    fn version(&self) -> u32 {
        self.inner.version()
    }
    fn fields(&self) -> &[Field] {
        &self.fields
    }
    fn defaults(&self) -> serde_json::Value {
        let none = Split {
            kind: InfluenceType::EntireMesh,
            name: String::new(),
            dropped: false,
            rest: serde_json::Value::Null,
        };
        joined(self.inner.defaults(), &none)
    }
    fn read(&self, version: u32, values: &serde_json::Value) -> Result<serde_json::Value> {
        let s = split(values)?;
        Ok(joined(self.inner.read(version, &s.rest)?, &s))
    }
    fn links(&self, values: &serde_json::Value, scene: &Scene) -> Vec<u64> {
        split(values)
            .map(|s| self.inner.links(&s.rest, scene))
            .unwrap_or_default()
    }
    fn created(&self, values: &mut serde_json::Value, picked: &[u64]) {
        self.inner.created(values, picked)
    }
    fn created_in(&self, values: &mut serde_json::Value, picked: &[u64], scene: &Scene, item: u64) {
        self.inner.created_in(values, picked, scene, item)
    }
    fn scene_reads(&self, values: &serde_json::Value, scene: &Scene, item: u64) -> Vec<f64> {
        split(values)
            .map(|s| self.inner.scene_reads(&s.rest, scene, item))
            .unwrap_or_default()
    }
    fn groups(&self) -> Vec<(String, String)> {
        self.inner.groups()
    }
    fn uses_time(&self) -> bool {
        self.inner.uses_time()
    }
    fn uses_time_with(&self, values: &serde_json::Value) -> bool {
        split(values).is_ok_and(|s| self.inner.uses_time_with(&s.rest))
    }
    fn field_unavailable(&self, key: &str, values: &serde_json::Value) -> Option<String> {
        self.inner.field_unavailable(key, values)
    }
    fn run(&self, ctx: &OpContext, values: &serde_json::Value) -> Result<Mesh> {
        let s = split(values)?;
        if s.dropped && s.kind == InfluenceType::EntireMesh {
            ctx.note(OpNote {
                item: 0,
                text: "Its old Selection was removed when the scene was opened: it now \
                       moves the entire mesh. Set its Influence to pick points."
                    .into(),
                problem: false,
            });
        }
        let w = match weights(ctx.input, s.kind, &s.name) {
            Ok(w) => w,
            // DI-03: a note, and nothing moves; the stack doesn't fail.
            Err(why) => {
                ctx.note(OpNote {
                    item: 0,
                    text: why,
                    problem: false,
                });
                return Ok(ctx.input.clone());
            }
        };
        let mut out = self.inner.run(ctx, &s.rest)?;
        if let Some(w) = w
            && out.vertices.len() == ctx.input.vertices.len()
        {
            for ((p, q), w) in out.vertices.iter_mut().zip(&ctx.input.vertices).zip(w) {
                *p = *q + (*p - *q) * w;
            }
        }
        Ok(out)
    }
}

/// DI-07: at open, deformer steps lose their Selection input. Run before
/// `adopt_legacy`, so an old step's inline rows never become items.
pub fn retire_deformer_selections(scene: &mut Scene) {
    let mut dropped: BTreeSet<u64> = BTreeSet::new();
    for index in 0..scene.items.len() {
        let has_any = scene.items[index].mesh_stack.as_ref().is_some_and(|s| {
            s.ops
                .iter()
                .any(|o| o.kind.has_influence() && !o.selection.is_empty())
        });
        if !has_any {
            continue;
        }
        let id = scene.items[index].id;
        let world = scene.world_matrix(id).unwrap_or(glam::DMat4::IDENTITY);
        let mut sets = BTreeMap::new();
        let mut stack = scene.items[index].mesh_stack.take();
        if let Some(stack) = stack.as_mut() {
            let base = &scene.items[index].mesh;
            let mut only_deformers_below = true;
            for op in stack.ops.iter_mut() {
                if op.kind.has_influence() && !op.selection.is_empty() {
                    let rows: Vec<_> = op
                        .selection
                        .iter()
                        .filter_map(|l| l.view(&scene.selection_items))
                        .collect();
                    dropped.extend(op.selection.iter().map(|l| l.item).filter(|&i| i != 0));
                    op.selection.clear();
                    let points = only_deformers_below
                        .then(|| {
                            crate::meshop_selection::resolve_in(
                                &rows,
                                base,
                                SelElement::Point,
                                world,
                            )
                        })
                        .and_then(|r| r.ok());
                    keep_as_set(op, points, base, &mut sets);
                }
                only_deformers_below &= op.kind.has_influence();
            }
        }
        let item = &mut scene.items[index];
        item.mesh_stack = stack;
        if !sets.is_empty() {
            let attributes = &mut *item.mesh.attributes;
            for (name, points) in sets {
                attributes.vertex_sets.insert(name, points);
            }
        }
    }
    forget_unused(scene, dropped);
}

/// Sets `op`'s Influence to a new vertex selection set holding `points`
/// (made on `base`, recorded in `sets`), or marks it as having lost its
/// Selection.
fn keep_as_set(
    op: &mut crate::mesh_stack::MeshOp,
    points: Option<Option<Vec<u32>>>,
    base: &Mesh,
    sets: &mut BTreeMap<String, BTreeSet<u32>>,
) {
    let mut map = serde_json::Map::new();
    match points {
        // A Selection that counted nothing: the whole mesh, as before.
        Some(None) => {}
        Some(Some(points)) => {
            let stem = format!(
                "{} Influence",
                op.name.clone().unwrap_or_else(|| op.kind.label())
            );
            let mut name = stem.clone();
            let mut k = 2;
            while base.attributes.vertex_sets.contains_key(&name) || sets.contains_key(&name) {
                name = format!("{stem} {k}");
                k += 1;
            }
            sets.insert(name.clone(), points.into_iter().collect());
            map.insert(TYPE_KEY.into(), InfluenceType::VertexSet.index().into());
            map.insert(NAME_KEY.into(), name.into());
        }
        None => {
            map.insert(DROPPED_KEY.into(), true.into());
        }
    }
    if let Ok(kind) = op.kind.with_values(&map) {
        op.kind = kind;
    }
}

/// Removes the selection items in `dropped` that no op links any more.
fn forget_unused(scene: &mut Scene, dropped: BTreeSet<u64>) {
    if dropped.is_empty() {
        return;
    }
    let mut used = BTreeSet::new();
    for l in scene
        .items
        .iter()
        .flat_map(|i| i.mesh_stack.iter().flat_map(|s| &s.ops))
        .flat_map(|op| &op.selection)
    {
        scene.selection_items.reach(l.item, &mut used);
    }
    scene
        .selection_items
        .items
        .retain(|i| !dropped.contains(&i.id) || used.contains(&i.id));
}

/// DI-06, DI-08: a step saved under a retired deformer type, as the type
/// that replaces it: (new type, its version, its values). `None` when
/// `type_id` isn't retired.
pub(crate) fn retired_type(
    type_id: &str,
    values: &serde_json::Value,
) -> Option<(&'static str, u32, serde_json::Value)> {
    match type_id {
        VORTEX_ID => Some((
            crate::meshop_twist::TWIST_ID,
            crate::meshop_twist::TWIST_VERSION,
            crate::meshop_twist::from_vortex(values),
        )),
        WEIGHT_INFLUENCE_ID => Some((
            crate::meshop_transform_effector::TRANSFORM_EFFECTOR_ID,
            1,
            from_weight_influence(values),
        )),
        _ => None,
    }
}
/// The retired Vortex deformer's type id (now Twist's spiral, DI-08).
pub const VORTEX_ID: &str = "deform.vortex.item";
/// The retired Weight Influence deformer's type id (now any deformer's
/// Weight Map influence, DI-06).
pub const WEIGHT_INFLUENCE_ID: &str = "deform.weightInfluence.item";

/// Weight Influence (Map Name, Offset X/Y/Z, Strength) as a Transform
/// Effector moving by the Offset with Weight Map influence (provisional
/// mapping, DI-06). An empty Map Name moved every point fully: Entire
/// Mesh. Weights above 1 are now clamped (DI-Q2).
fn from_weight_influence(values: &serde_json::Value) -> serde_json::Value {
    let num = |k: &str, d: f64| values.get(k).and_then(|v| v.as_f64()).unwrap_or(d);
    let map = values
        .get("mapName")
        .and_then(|v| v.as_str())
        .unwrap_or("Weight");
    let kind = if map.trim().is_empty() {
        InfluenceType::EntireMesh
    } else {
        InfluenceType::WeightMap
    };
    let mut out = serde_json::to_value(
        crate::meshops::meshop_transform_effector::TransformEffectorOp::default(),
    )
    .unwrap_or_default();
    out["posX"] = num("offsetX", 0.).into();
    out["posY"] = num("offsetY", 0.5).into();
    out["posZ"] = num("offsetZ", 0.).into();
    out["strength"] = num("strength", 1.).into();
    out[TYPE_KEY] = kind.index().into();
    out[NAME_KEY] = if kind == InfluenceType::EntireMesh {
        ""
    } else {
        map
    }
    .into();
    out
}
