//! The MeshBlend op (PLAN.md rule 4): a MeshBlend Item is a mesh item
//! whose Mesh Stack starts with this op. The op reads its sources through
//! item links (SAFE-07..09), so the stack's guard, cache, background
//! evaluation, saving and loop checks all apply, and hands them to the
//! plain evaluator ([`super::evaluate`]).
//!
//! The mesh below the op (the item's Base Mesh, normally empty) is not
//! used: the result is the blend of the sources alone.
use super::evaluate::{Input, evaluate};
use super::recipe::Recipe;
use crate::meshop_types::InputScope;
use crate::meshop_types::{Field, FieldKind, OpContext, OpDef, OpNote};
use crate::{Mesh, Result};
use std::collections::VecDeque;
use std::sync::{Arc, LazyLock, Mutex, OnceLock};

/// What one run made that the app reads back: the strips (the panel's
/// list) and, per result polygon, its strip as an index into them
/// (viewport strip picking, #114).
#[derive(Clone, Default)]
struct Made {
    strips: Vec<super::strips::StripInfo>,
    polygon_strip: Arc<[Option<u32>]>,
    /// The result polygons that belong to a corner patch (made by
    /// MeshBlend and in no strip), in order. Usually a small share of
    /// the result, so it is kept as a list, not a flag per polygon.
    corner_polygons: Arc<[u32]>,
    /// Per result polygon, the strips its corner patch joins: built the
    /// first time strip picking asks ([`last_corner_strips`]), not on
    /// every run, since a Width drag reruns the op every frame.
    corner_strips: Arc<OnceLock<Arc<[Vec<u32>]>>>,
}

/// How many runs' results are kept. Each holds an array as long as the
/// result has polygons, and a drag makes a new entry every frame (its
/// values change), so only the latest are worth keeping: one per
/// MeshBlend item being worked on, with room to spare for items and
/// tests evaluating at once. (Was up to 256, which during a Width drag
/// on a big blend kept hundreds of results, each with a corner map,
/// alive.)
const MAX_KEPT_RUNS: usize = 32;

/// What the latest runs made, newest last, keyed by a hash of the op's
/// values (a cache, never saved).
static STRIPS: LazyLock<Mutex<VecDeque<(u64, Made)>>> = LazyLock::new(Default::default);

fn values_key(values: &serde_json::Value) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    values.to_string().hash(&mut h);
    h.finish()
}

/// What the op with these values made when it last ran (cheap: the
/// arrays are shared).
fn made(values: &serde_json::Value) -> Option<Made> {
    let key = values_key(values);
    let runs = STRIPS.lock().ok()?;
    runs.iter()
        .rev()
        .find(|(k, _)| *k == key)
        .map(|(_, m)| m.clone())
}

/// Keeps what a run made, replacing an older run of the same values and
/// dropping the oldest past [`MAX_KEPT_RUNS`].
fn keep(key: u64, made: Made) {
    if let Ok(mut runs) = STRIPS.lock() {
        keep_in(&mut runs, key, made);
    }
}

fn keep_in(runs: &mut VecDeque<(u64, Made)>, key: u64, made: Made) {
    runs.retain(|(k, _)| *k != key);
    runs.push_back((key, made));
    while runs.len() > MAX_KEPT_RUNS {
        runs.pop_front();
    }
}

/// The strips the MeshBlend op with these values made when it last ran.
pub fn last_strips(values: &serde_json::Value) -> Vec<super::strips::StripInfo> {
    made(values).map(|m| m.strips).unwrap_or_default()
}

/// Per polygon of the result the MeshBlend op with these values last
/// made, the strip it belongs to (an index into [`last_strips`]); `None`
/// for surface polygons and corner patches. `None` overall before the op
/// has run. The app checks the length against the mesh it picked on, so
/// a result still being rebuilt (or changed by ops above) picks nothing.
pub fn last_polygon_strips(values: &serde_json::Value) -> Option<Arc<[Option<u32>]>> {
    made(values).map(|m| m.polygon_strip)
}

/// Per polygon of the result the MeshBlend op with these values last
/// made: for the polygons of a corner patch, the strips that patch joins
/// (indexes into [`last_strips`], sorted); empty for strip and surface
/// polygons. `mesh` is that result as drawn (its polygons are read for
/// which touch which); `None` before the op has run, or when `mesh`
/// doesn't have the run's polygon count. Built once per run, on the
/// first ask. The app lights a corner patch when every strip it joins
/// is selected (#114).
pub fn last_corner_strips(values: &serde_json::Value, mesh: &Mesh) -> Option<Arc<[Vec<u32>]>> {
    let made = made(values)?;
    if made.polygon_strip.len() != mesh.faces.len() {
        return None;
    }
    let built = made
        .corner_strips
        .get_or_init(|| corner_strips(mesh, &made.polygon_strip, &made.corner_polygons).into());
    Some(built.clone())
}

/// For each polygon of a MeshBlend result that belongs to a corner patch
/// (`corners`, sorted), the strips its patch touches: corner polygons
/// joined by shared edges are one patch, and a strip touches it when one
/// of its polygons (`polygon_strip`) shares an edge with the patch.
/// Empty for every other polygon. Only the corner polygons' edges are
/// mapped; the other polygons are only looked up against them.
fn corner_strips(mesh: &Mesh, polygon_strip: &[Option<u32>], corners: &[u32]) -> Vec<Vec<u32>> {
    use std::collections::{BTreeSet, HashMap};
    let faces = &mesh.faces;
    let edge = |v: &[u32], i: usize| {
        let (a, b) = (v[i], v[(i + 1) % v.len()]);
        (a.min(b), a.max(b))
    };
    // The corner polygons around each of their edges.
    let mut around: HashMap<(u32, u32), Vec<u32>> = HashMap::new();
    for &c in corners {
        let v = &faces[c as usize].vertices;
        for i in 0..v.len() {
            around.entry(edge(v, i)).or_default().push(c);
        }
    }
    // Corner polygons into patches (union-find over shared edges).
    let mut parent: HashMap<u32, u32> = corners.iter().map(|&c| (c, c)).collect();
    fn root(parent: &mut HashMap<u32, u32>, mut c: u32) -> u32 {
        while parent[&c] != c {
            let up = parent[&parent[&c]];
            parent.insert(c, up);
            c = up;
        }
        c
    }
    for cs in around.values() {
        for w in cs.windows(2) {
            let (a, b) = (root(&mut parent, w[0]), root(&mut parent, w[1]));
            parent.insert(a.max(b), a.min(b));
        }
    }
    // The strips whose polygons share an edge with each patch.
    let mut touches: HashMap<u32, BTreeSet<u32>> = HashMap::new();
    for (f, face) in faces.iter().enumerate() {
        let Some(strip) = polygon_strip.get(f).copied().flatten() else {
            continue;
        };
        let v = &face.vertices;
        for i in 0..v.len() {
            for &c in around.get(&edge(v, i)).into_iter().flatten() {
                let r = root(&mut parent, c);
                touches.entry(r).or_default().insert(strip);
            }
        }
    }
    let mut out = vec![Vec::new(); faces.len()];
    for &c in corners {
        let r = root(&mut parent, c);
        if let Some(strips) = touches.get(&r) {
            out[c as usize] = strips.iter().copied().collect();
        }
    }
    out
}

/// What a run keeps for the app: the strips, each polygon's strip and
/// the corner patches' polygons (MeshBlend's own polygons, `u32::MAX`,
/// in no strip). The corner map itself waits until it is asked for.
fn made_by(blend: &super::Blend) -> Made {
    let corner = |o: &super::evaluate::Origin| o.polygon == u32::MAX && o.strip.is_none();
    Made {
        strips: blend.strips.clone(),
        polygon_strip: blend.origin.iter().map(|o| o.strip).collect(),
        corner_polygons: (0..)
            .zip(&blend.origin)
            .filter(|(_, o)| corner(o))
            .map(|(f, _)| f)
            .collect(),
        corner_strips: Default::default(),
    }
}

/// The saved type id.
pub const MESHBLEND_OP: &str = "meshblend.item";

struct MeshBlendOp {
    fields: Vec<Field>,
}

impl OpDef for MeshBlendOp {
    fn input_scope(&self, _values: &serde_json::Value, _scene: &crate::Scene) -> InputScope {
        InputScope::Values
    }

    fn id(&self) -> &str {
        MESHBLEND_OP
    }
    fn label(&self) -> &str {
        "MeshBlend"
    }
    fn folder(&self) -> &str {
        "Edit"
    }
    fn takes_selection(&self) -> bool {
        false
    }
    fn fields(&self) -> &[Field] {
        &self.fields
    }
    fn defaults(&self) -> serde_json::Value {
        serde_json::to_value(Recipe::default()).unwrap_or(serde_json::Value::Null)
    }
    fn read(&self, version: u32, values: &serde_json::Value) -> Result<serde_json::Value> {
        if version != self.version() {
            return Err(format!(
                "Saved by a newer Operandi (version {version} of MeshBlend)"
            ));
        }
        let recipe: Recipe = serde_json::from_value(values.clone()).map_err(|e| e.to_string())?;
        serde_json::to_value(recipe).map_err(|e| e.to_string())
    }
    /// Enabled sources only: a source switched off isn't read (SB-16).
    fn links(&self, values: &serde_json::Value, _scene: &crate::Scene) -> Vec<u64> {
        serde_json::from_value::<Recipe>(values.clone())
            .map(|r| {
                r.sources
                    .iter()
                    .filter(|s| s.enabled)
                    .map(|s| s.item)
                    .collect()
            })
            .unwrap_or_default()
    }
    /// Only the width in the chosen units applies (UIC-117).
    fn field_unavailable(&self, key: &str, values: &serde_json::Value) -> Option<String> {
        let relative = values["widthUnits"].as_u64() == Some(1);
        match key {
            "stripWidth" if relative => {
                Some("Width Units is Percent of Polygon Size: Strip Width % applies".into())
            }
            "stripWidthRel" if !relative => {
                Some("Width Units is Distance: Strip Width applies".into())
            }
            _ => None,
        }
    }
    fn run(&self, ctx: &OpContext, values: &serde_json::Value) -> Result<Mesh> {
        let recipe: Recipe = serde_json::from_value(values.clone()).map_err(|e| e.to_string())?;
        if recipe.sources.is_empty() {
            ctx.note(OpNote {
                item: 0,
                text: "No sources yet: add meshes with MeshBlend ▸ Add Source".into(),
                problem: false,
            });
            return Ok(Mesh::default());
        }
        let mut inputs = Vec::new();
        for l in ctx.links {
            match &l.source {
                Ok(s) => inputs.push(Input {
                    item: s.item,
                    name: s.name.clone(),
                    mesh: s.local_mesh(),
                }),
                Err(reason) => ctx.note(OpNote {
                    item: l.item,
                    text: reason.clone(),
                    problem: true,
                }),
            }
        }
        // A link that failed is already noted; don't note it twice.
        let failed: Vec<u64> = ctx
            .links
            .iter()
            .filter(|l| l.source.is_err())
            .map(|l| l.item)
            .collect();
        let blend = evaluate(&recipe, &inputs)?;
        keep(values_key(values), made_by(&blend));
        for n in blend.notes {
            if n.problem && failed.contains(&n.item) {
                continue;
            }
            ctx.note(OpNote {
                item: n.item,
                text: n.text,
                problem: n.problem,
            });
        }
        Ok(blend.mesh)
    }
}

/// The op's table entry. The strip settings use the generic op form; the
/// sources are drawn by the MeshBlend panel section (meshblend_ui.rs), and
/// what isn't built yet (relative width, per-strip overrides) stays
/// hidden (UIC-117).
pub(crate) fn entries() -> Vec<Arc<dyn OpDef>> {
    let hidden = |key: &'static str| Field::new(key, key, FieldKind::Hidden);
    vec![Arc::new(MeshBlendOp {
        fields: vec![
            hidden("sources"),
            Field::new(
                "widthUnits",
                "Width Units",
                FieldKind::Choice(vec!["Distance".into(), "Percent of Polygon Size".into()]),
            ),
            Field::new("stripWidth", "Strip Width", FieldKind::Distance),
            Field::new("stripWidthRel", "Strip Width %", FieldKind::Percent),
            Field::new("stripProfile", "Strip Profile", FieldKind::Percent),
            Field::new(
                "stripRows",
                "Strip Rows",
                FieldKind::Count { min: 1, max: 16 },
            ),
            Field::new("designMode", "Design Mode", FieldKind::Check),
            Field::new(
                "output",
                "Output",
                FieldKind::Choice(super::recipe::OUTPUTS.iter().map(|&o| o.into()).collect()),
            ),
            hidden("strips"),
        ],
    })]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A drag reruns the op with new values every frame: only the latest
    /// runs stay, and a rerun of the same values replaces its old entry.
    #[test]
    fn only_the_latest_runs_are_kept() {
        let mut runs = VecDeque::new();
        for key in 0..(MAX_KEPT_RUNS as u64 * 3) {
            keep_in(&mut runs, key, Made::default());
        }
        assert_eq!(runs.len(), MAX_KEPT_RUNS);
        assert_eq!(runs.front().map(|r| r.0), Some(MAX_KEPT_RUNS as u64 * 2));
        let newest = runs.back().map(|r| r.0);
        keep_in(&mut runs, MAX_KEPT_RUNS as u64 * 2, Made::default());
        assert_eq!(runs.len(), MAX_KEPT_RUNS);
        assert_eq!(runs.back().map(|r| r.0), Some(MAX_KEPT_RUNS as u64 * 2));
        assert_ne!(runs.back().map(|r| r.0), newest);
    }
}
