//! Mesh Stack v1: a procedural stack of operations on a mesh item
//! (specifications/meshops-2026-11-11, MO-nn behaviour, SAFE-nn safety).
//!
//! The data model. `Item::mesh` stays the **Base Mesh**; `Item::mesh_stack`
//! holds the stack (MO-01). What the viewport, render and export show is
//! the stack's result, computed here and held by `Runtime`, outside the
//! scene: never in undo checkpoints, `PartialEq` or files (SAFE-03, MO-05).
//!
//! Evaluation. `evaluate_stack` runs Base Mesh first, then each op on the
//! result of the one below (MO-02). Each op runs inside `guarded_op`: a
//! panic, a bad value or an over-limit result fails only that op, which
//! then passes its input through (SAFE-04, Q2). Results are cached per op;
//! changing an op re-runs only it and the ops above (MO-03). Every op is a
//! pure function of its input mesh, its own values and its inputs (linked
//! items' results, and the time for ops that use it), so the same recipe
//! always gives the same mesh (SAFE-01, SAFE-11).
//!
//! Op types. Each type is an entry in the op table (`meshop_types.rs`):
//! Operandi's own in `mesh_stack_builtin.rs`, kits' added at run time. This
//! module never names a particular op type.
//!
//! Links. An op can read other mesh items (Merge Meshes, Boolean): its
//! type lists their ids ([`OpDef::links`]). The runtime evaluates those
//! items first and hands their results, placed in this item's space, to
//! the op. A loop is refused when made and broken on load (SAFE-07); a
//! link to a deleted item fails only that op (SAFE-08); hidden items
//! evaluate as usual (SAFE-09).
use crate::meshop_selection::SelOp;
use crate::meshop_selection_items::SelLink;
use crate::meshop_types::{Linked, OpContext, OpDef, Source, op_def};
pub use crate::meshop_types::{op_defs, register};
use crate::time_tick::Tick;
use crate::{Mesh, Result, Shared};
use glam::DMat4;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::collections::HashMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

/// One stack (MO-01, MO-11). `ops[0]` runs first, right above the Base
/// Mesh; the list shows them the other way up (top = last evaluated).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(from = "SavedStack")]
pub struct MeshStack {
    pub ops: Vec<MeshOp>,
    /// Next op id. Ids name rows for commands and the list; they are never
    /// reused within a stack. Ids start at 1: 0 means "no op" wherever an
    /// op is named, as Select by Previous Operation's Source Item "(none)".
    pub next_id: u64,
    /// Where each node sits on the stack's node graph level, by node key
    /// (`base`, `result`, `op:<id>`, `sel:<id>`...), as drawn (NG-459,
    /// node graph plan 4.6). Layout only: evaluation never reads it.
    /// Saved from native version 157; empty means "arrange it".
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub layout: std::collections::BTreeMap<String, [f32; 2]>,
}
impl Default for MeshStack {
    fn default() -> Self {
        Self {
            ops: Vec::new(),
            next_id: 1,
            layout: Default::default(),
        }
    }
}

/// A stack as saved. Scenes saved before ids started at 1 can hold an op
/// with id 0, which Select by Previous Operation can't name (it reads as
/// "(none)", issue #7); reading one gives that op a fresh id. Its Select by
/// Previous Operations that named 0 did pick that op's groups, so they
/// follow it to the new id.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SavedStack {
    ops: Vec<MeshOp>,
    next_id: u64,
    /// The node graph layout (native version 157).
    #[serde(default)]
    layout: std::collections::BTreeMap<String, [f32; 2]>,
}
impl From<SavedStack> for MeshStack {
    fn from(saved: SavedStack) -> Self {
        let SavedStack {
            mut ops,
            mut next_id,
            layout,
        } = saved;
        if let Some(op) = ops.iter_mut().find(|o| o.id == 0) {
            next_id = next_id.max(1);
            let fresh = next_id;
            op.id = fresh;
            next_id += 1;
            // Scenes this old keep their selection ops in the op (legacy
            // rows, meshop_selection_items.rs).
            for kind in ops
                .iter_mut()
                .flat_map(|o| o.selection.iter_mut())
                .filter_map(|l| l.legacy.as_deref_mut())
            {
                if let crate::meshop_selection::SelKind::Previous { source, .. } = kind
                    && *source == 0
                {
                    *source = fresh;
                }
            }
        }
        Self {
            ops,
            next_id,
            layout,
        }
    }
}

/// One operation in a stack.
#[derive(Clone, Debug, PartialEq)]
pub struct MeshOp {
    pub name: Option<String>,
    pub id: u64,
    /// The row's eye (MO-12). Off passes the input straight through.
    pub enabled: bool,
    pub kind: OpKind,
    /// The op's Selection input (MSS-02): links to selection items,
    /// bottom first, each with its row's Enable / Invert / Blend Mode
    /// (meshop_selection_items.rs). None that counts works on the whole
    /// mesh (MSS-12).
    pub selection: Vec<SelLink>,
    /// The Tool Chain input (MSF-02/05, meshop_tool_chain.rs): the
    /// falloff items linked into this op, in the order they apply.
    pub falloffs: Vec<crate::meshop_tool_chain::ChainLink>,
    /// A Stash step's stored mesh (NG-288a, meshop_stash.rs): while set,
    /// the step passes this copy on instead of the mesh coming in.
    /// Saved with the scene. `None` on every other step.
    pub stash: Option<Shared<Mesh>>,
    /// Off the chain on the node graph (NG-462, node graph plan 4.6): the
    /// step keeps its settings but isn't evaluated, so it passes the mesh
    /// through wherever it sits, and the stack order skips it. Saved from
    /// native version 157.
    pub unplugged: bool,
}
impl MeshOp {
    /// Whether the step runs: its eye is on and it's on the chain (MO-12,
    /// NG-462). Every evaluation, cache and loop check reads this, not
    /// `enabled` alone.
    pub fn live(&self) -> bool {
        self.enabled && !self.unplugged
    }
}

/// MO-53 Select by Index numbers (polygons, edges or points, as the op's
/// Selection input picks, #19): the `0-9,12` text form a Select by Index
/// item stores, parsed. They can point at other elements once something
/// below changes the topology; the op's row then says so.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SelectByIndex {
    pub polygons: Vec<u32>,
    /// How many of that kind the mesh had when they were captured; a
    /// different count below means the numbers may have shifted (#19).
    pub made_on: Option<u32>,
}
impl SelectByIndex {
    /// `0-9,12,18-30` form (MO-53).
    pub fn text(&self) -> String {
        let mut sorted = self.polygons.clone();
        sorted.sort_unstable();
        sorted.dedup();
        let mut out = Vec::new();
        let mut i = 0;
        while i < sorted.len() {
            let start = sorted[i];
            let mut end = start;
            while i + 1 < sorted.len() && sorted[i + 1] == end + 1 {
                i += 1;
                end = sorted[i];
            }
            out.push(if start == end {
                start.to_string()
            } else {
                format!("{start}-{end}")
            });
            i += 1;
        }
        out.join(",")
    }
    /// Parses the `0-9,12` form. Spaces are allowed; an empty text is an
    /// empty selection.
    pub fn parse(text: &str) -> Result<Self> {
        const LIMIT: u64 = 10_000_000;
        let mut polygons = Vec::new();
        for part in text.split(',').map(str::trim).filter(|p| !p.is_empty()) {
            let bad = || format!("“{part}” isn't a polygon number or a range like 0-9");
            let (a, b) = match part.split_once('-') {
                Some((a, b)) => (a.trim(), b.trim()),
                None => (part, part),
            };
            let a: u32 = a.parse().map_err(|_| bad())?;
            let b: u32 = b.parse().map_err(|_| bad())?;
            if b < a {
                return Err(bad());
            }
            if polygons.len() as u64 + u64::from(b - a) + 1 > LIMIT {
                return Err("Select by Index holds at most 10 million polygons".into());
            }
            polygons.extend(a..=b);
        }
        polygons.sort_unstable();
        polygons.dedup();
        Ok(Self {
            polygons,
            made_on: None,
        })
    }
}

/// What an op is: a type from the op table with its values, or a
/// placeholder for a type this build doesn't know (yet) or whose values
/// didn't load (SAFE-12).
#[derive(Clone, Debug, PartialEq)]
pub enum OpKind {
    /// A known type. `values` were read by its [`OpDef::read`]: every
    /// value present, with the right names and types.
    Op {
        type_id: String,
        values: serde_json::Value,
    },
    /// An op type this build doesn't know, or one whose values didn't load.
    /// It keeps its data, passes through and saves back unchanged. If a kit
    /// later registers the type, it runs (K7).
    Placeholder {
        type_id: String,
        version: u32,
        values: serde_json::Value,
        reason: String,
    },
}

impl OpKind {
    /// A new op of type `id` with the direct tool's defaults (MO-40).
    pub fn new(id: &str) -> Result<Self> {
        let def = op_def(id).ok_or_else(|| format!("“{id}” isn't a mesh operation"))?;
        Ok(Self::Op {
            type_id: id.into(),
            values: def.defaults(),
        })
    }
    /// The op's table entry when its saved values can be read by the current type.
    pub fn def(&self) -> Option<Arc<dyn OpDef>> {
        match self.revived().as_ref() {
            Self::Op { type_id, .. } => op_def(type_id),
            Self::Placeholder { .. } => None,
        }
    }
    pub fn type_id(&self) -> &str {
        match self {
            Self::Op { type_id, .. } | Self::Placeholder { type_id, .. } => type_id,
        }
    }
    pub fn label(&self) -> String {
        match self.def() {
            Some(d) => d.label().into(),
            None => format!("Unknown ({})", self.type_id()),
        }
    }
    pub fn takes_selection(&self) -> bool {
        self.def().is_some_and(|d| d.takes_selection())
    }
    /// Whether it is a deformer step with an Influence section (DI-02).
    pub fn has_influence(&self) -> bool {
        self.def().is_some_and(|d| d.has_influence())
    }
    fn version(&self) -> u32 {
        match self {
            Self::Placeholder { version, .. } => *version,
            Self::Op { .. } => self.def().map_or(1, |d| d.version()),
        }
    }
    /// Every value, never "default" (MO-90, SAFE-12).
    pub fn values(&self) -> serde_json::Value {
        match self {
            Self::Op { values, .. } | Self::Placeholder { values, .. } => values.clone(),
        }
    }
    /// The items this op reads in `scene` (SAFE-07).
    pub fn links(&self, scene: &crate::Scene) -> Vec<u64> {
        match self.revived().as_ref() {
            Self::Op { type_id, values } => {
                op_def(type_id).map_or_else(Vec::new, |def| def.links(values, scene))
            }
            Self::Placeholder { .. } => Vec::new(),
        }
    }
    /// Whether the op's result depends on the scene time.
    pub fn uses_time(&self) -> bool {
        match self.revived().as_ref() {
            Self::Op { type_id, values } => {
                op_def(type_id).is_some_and(|def| def.uses_time_with(values))
            }
            Self::Placeholder { .. } => false,
        }
    }
    /// What the op measures in `scene` ([`OpDef::scene_reads`]).
    pub fn scene_reads(&self, scene: &crate::Scene, item: u64) -> Vec<f64> {
        match (self, self.def()) {
            (Self::Op { values, .. }, Some(d)) => d.scene_reads(values, scene, item),
            _ => Vec::new(),
        }
    }
    /// Rebuilds an op from its saved form. Never fails: an unknown type, a
    /// newer version or values that don't fit load as a placeholder.
    pub fn from_raw(type_id: &str, version: u32, values: serde_json::Value) -> Self {
        let placeholder = |reason: String| Self::Placeholder {
            type_id: type_id.into(),
            version,
            values: values.clone(),
            reason,
        };
        let Some(def) = op_def(type_id) else {
            return placeholder(format!(
                "Operandi doesn't know the mesh operation “{type_id}”"
            ));
        };
        match def.read(version, &values) {
            Ok(values) => Self::Op {
                type_id: type_id.into(),
                values,
            },
            Err(e) if e.starts_with("Saved by") => placeholder(e),
            Err(e) => placeholder(format!("Its values didn't load: {e}")),
        }
    }
    /// A placeholder whose type a kit has registered since it loaded, read
    /// again (K7). Anything else comes back as it is.
    pub fn revived(&self) -> Cow<'_, Self> {
        match self {
            Self::Placeholder {
                type_id,
                version,
                values,
                ..
            } if op_def(type_id).is_some() => {
                Cow::Owned(Self::from_raw(type_id, *version, values.clone()))
            }
            _ => Cow::Borrowed(self),
        }
    }
    /// Sets some values by name (`meshop.set`): merges `changes` into the
    /// op's values and re-reads them, so an unknown name or a wrong type is
    /// refused and nothing changes.
    pub fn with_values(
        &self,
        changes: &serde_json::Map<String, serde_json::Value>,
    ) -> Result<Self> {
        let revived = self.revived();
        let kind = revived.as_ref();
        if let Self::Placeholder { reason, .. } = kind {
            return Err(format!("This operation can't be edited here: {reason}"));
        }
        let mut values = kind.values();
        let map = values
            .as_object_mut()
            .ok_or("This operation has no values")?;
        // EFX-01: an effector deformer takes its settings by name too;
        // they wait on the step for its effector (meshop_effector_settings.rs).
        let def = kind.def();
        let moved = |k: &str| {
            def.as_ref()
                .is_some_and(|d| d.effector_settings().iter().any(|f| f.key == k))
        };
        for (k, v) in changes {
            if !map.contains_key(k) && !moved(k) {
                let names: Vec<_> = map.keys().cloned().collect();
                return Err(format!(
                    "{} has no value “{k}” (it has {})",
                    kind.label(),
                    if names.is_empty() {
                        "none".into()
                    } else {
                        names.join(", ")
                    }
                ));
            }
            map.insert(k.clone(), v.clone());
        }
        match Self::from_raw(kind.type_id(), kind.version(), values) {
            Self::Placeholder { reason, .. } => Err(reason),
            next => Ok(next),
        }
    }
}

// ---- saving (MO-90, SAFE-12) ----

/// The saved form of one op: type, its own version, every value.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawOp {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    #[serde(rename = "type")]
    type_id: String,
    version: u32,
    id: u64,
    enabled: bool,
    values: serde_json::Value,
    /// Before native version 75: the op's own Select by Index, `0-9,12`
    /// form. Read only; it becomes a selection item.
    #[serde(default, skip_serializing)]
    select_by_index: Option<String>,
    /// Before 75: [`SelectByIndex::made_on`]. Read only.
    #[serde(default, skip_serializing)]
    select_by_index_count: Option<u32>,
    /// Native versions 50-74: the op's own selection ops. Read only.
    #[serde(default, skip_serializing)]
    selops: Vec<SelOp>,
    /// Selection links (native version 75, MSS-02).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    selection: Vec<SelLink>,
    /// Tool Chain links (native version 69).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    falloffs: Vec<crate::meshop_tool_chain::ChainLink>,
    /// A Stash step's stored mesh (native version 154).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    stash: Option<Shared<Mesh>>,
    /// Off the chain on the node graph (native version 157).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    unplugged: bool,
}
/// Mirror and Array are saved as two items (registry rev 3, confirmed): a
/// Clone Effector op carrying the copy channels (merge, dist) with a
/// `pmodel.mirror` / `pmodel.array` generator in its Tool Pipe carrying the
/// rest. Operandi keeps them as one op with flat values; these two turn
/// one form into the other.
const CLONE_EFFECTOR: &str = "effector.clone.item";
const EFFECTOR_CHANNELS: &[&str] = &["merge", "dist", "replace", "flip"];
fn clone_generator(menu_id: &str) -> Option<&'static str> {
    match menu_id {
        "mirror.clone.item" => Some("pmodel.mirror"),
        "array.clone.item" => Some("pmodel.array"),
        "radial.array.item" => Some("pmodel.helix"),
        "linear.clone.item" => Some("pmodel.linear"),
        _ => None,
    }
}
/// (saved type, saved values) for an op.
fn saved_form(kind: &OpKind) -> (String, serde_json::Value) {
    let values = kind.values();
    let Some(generator) =
        clone_generator(kind.type_id()).filter(|_| !matches!(kind, OpKind::Placeholder { .. }))
    else {
        return (kind.type_id().into(), values);
    };
    let mut effector = serde_json::Map::new();
    let mut tool = serde_json::Map::new();
    for (k, v) in values.as_object().into_iter().flatten() {
        if EFFECTOR_CHANNELS.contains(&k.as_str()) {
            effector.insert(k.clone(), v.clone());
        } else {
            tool.insert(k.clone(), v.clone());
        }
    }
    effector.insert(
        "toolPipe".into(),
        serde_json::json!({ "type": generator, "values": tool }),
    );
    (CLONE_EFFECTOR.into(), serde_json::Value::Object(effector))
}
/// The op a saved form names. A Clone Effector becomes Mirror or Array by
/// its generator; anything it can't read stays a placeholder that saves
/// back unchanged (SAFE-12).
fn read_saved(type_id: &str, version: u32, values: serde_json::Value) -> OpKind {
    // DI-06, DI-08: retired deformer types load as the ones replacing them.
    if version == 1
        && let Some((new_type, new_version, new_values)) =
            crate::meshops::meshop_deformer_influence::retired_type(type_id, &values)
    {
        return OpKind::from_raw(new_type, new_version, new_values);
    }
    if type_id != CLONE_EFFECTOR {
        return OpKind::from_raw(type_id, version, values);
    }
    let unread = |reason: &str| OpKind::Placeholder {
        type_id: type_id.into(),
        version,
        values: values.clone(),
        reason: reason.into(),
    };
    let Some(map) = values.as_object() else {
        return unread("A Clone Effector without values");
    };
    let generator = map
        .get("toolPipe")
        .and_then(|t| t.get("type"))
        .and_then(|t| t.as_str());
    let menu_id = match generator {
        Some("pmodel.mirror") => "mirror.clone.item",
        Some("pmodel.array") => "array.clone.item",
        Some("pmodel.helix") => "radial.array.item",
        Some("pmodel.linear") => "linear.clone.item",
        Some(other) => {
            return unread(&format!(
                "Operandi doesn't know the Clone Effector generator “{other}”"
            ));
        }
        None => return unread("A Clone Effector with no generator in its Tool Pipe"),
    };
    let mut flat = serde_json::Map::new();
    for (k, v) in map {
        if k != "toolPipe" {
            flat.insert(k.clone(), v.clone());
        }
    }
    let tool = map["toolPipe"].get("values").and_then(|v| v.as_object());
    for (k, v) in tool.into_iter().flatten() {
        flat.insert(k.clone(), v.clone());
    }
    match OpKind::from_raw(menu_id, version, serde_json::Value::Object(flat)) {
        OpKind::Placeholder { reason, .. } => unread(&reason),
        kind => kind,
    }
}

impl Serialize for MeshOp {
    fn serialize<S: serde::Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        let (type_id, values) = saved_form(&self.kind);
        RawOp {
            name: self.name.clone(),
            type_id,
            version: self.kind.version(),
            id: self.id,
            enabled: self.enabled,
            values,
            select_by_index: None,
            select_by_index_count: None,
            selops: Vec::new(),
            selection: self.selection.clone(),
            falloffs: self.falloffs.clone(),
            stash: self.stash.clone(),
            unplugged: self.unplugged,
        }
        .serialize(s)
    }
}
impl<'de> Deserialize<'de> for MeshOp {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        let raw = RawOp::deserialize(d)?;
        // An old scene's op kept its selection inside it: its rows come
        // back as legacy links, bottom first, which become items when the
        // scene is read (meshop_selection_items::adopt_legacy).
        let mut selection = Vec::new();
        if let Some(text) = raw.select_by_index.as_deref() {
            let numbers = SelectByIndex::parse(text).map_err(serde::de::Error::custom)?;
            selection.push(SelLink::inline(SelOp::new(
                crate::meshop_selection::SelKind::Index {
                    index: numbers.text(),
                    made_on: raw.select_by_index_count,
                },
            )));
        }
        selection.extend(raw.selops.into_iter().map(SelLink::inline));
        if !selection.is_empty() && !raw.selection.is_empty() {
            return Err(serde::de::Error::custom(
                "A mesh operation has both old and new selection rows",
            ));
        }
        selection.extend(raw.selection);
        Ok(Self {
            name: raw.name,
            id: raw.id,
            enabled: raw.enabled,
            kind: read_saved(&raw.type_id, raw.version, raw.values),
            selection,
            falloffs: raw.falloffs,
            stash: raw.stash,
            unplugged: raw.unplugged,
        })
    }
}

impl MeshStack {
    pub fn index_of(&self, op: u64) -> Option<usize> {
        self.ops.iter().position(|o| o.id == op)
    }
    /// Checks a stack read from a file or script (SAFE-07/10/12): unique
    /// ids below `next_id`. Op values are checked when they run.
    pub fn validate(&self) -> Result<()> {
        let mut seen = std::collections::BTreeSet::new();
        for op in &self.ops {
            if op.id >= self.next_id || !seen.insert(op.id) {
                return Err("A mesh operation stack has repeated or out-of-range ids".into());
            }
        }
        if self.ops.len() > 10_000 {
            return Err("A mesh operation stack holds at most 10,000 operations".into());
        }
        Ok(())
    }
}

// ---- running one op ----

/// Output limits (SAFE-10). Provisional fixed values; the spec asks for
/// preferences.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Limits {
    pub max_polygons: usize,
    pub max_points: usize,
}
impl Default for Limits {
    fn default() -> Self {
        Self {
            max_polygons: 4_000_000,
            max_points: 4_000_000,
        }
    }
}

/// How one op ended (SAFE-04): ran, was off, or failed and passed its
/// input through with a short reason for its red row.
#[derive(Clone, Debug, PartialEq)]
pub enum OpStatus {
    Ok,
    Off,
    Failed(String),
    /// Ran, with lines to show (OpContext::note).
    Noted(Vec<crate::meshop_types::OpNote>),
}

/// The notes on an op's Select by Index rows (#19, MSS-44): numbers made
/// on a mesh with another count may point at other elements now, and
/// numbers past the end of the mesh below are skipped. Neither is an
/// error: the op still runs.
fn index_notes(
    rows: &[SelOp],
    input: &Mesh,
    element: crate::meshop_types::SelElement,
) -> Vec<crate::meshop_types::OpNote> {
    let what = element.plural();
    let now = element.count(input);
    let follow =
        "A rule-based selection (Edges by Angle, Vertex Count, Normal ...) follows changes";
    let made_on = rows
        .iter()
        .filter(|r| r.counts())
        .find_map(|r| match r.kind {
            crate::meshop_selection::SelKind::Index { made_on, .. } => {
                made_on.filter(|&m| m as usize != now)
            }
            _ => None,
        });
    let text = if let Some(made_on) = made_on {
        format!(
            "Select by Index was made on {made_on} {what}; the mesh below now has {now}, \
             so the numbers may point at other {what}. {follow}"
        )
    } else if let Some((bad, now)) = crate::meshop_selection::index_past_end(rows, input, element) {
        format!(
            "Select by Index names number {bad}, but the mesh below has {now} {what}: numbers \
             past the end are skipped, and the others may point at other {what}. {follow}"
        )
    } else {
        return Vec::new();
    };
    vec![crate::meshop_types::OpNote {
        item: 0,
        text,
        problem: false,
    }]
}

/// The op on `ctx.input`, without the guard. Values are re-checked by the
/// op because a file or script can bypass the panel (SAFE-10).
/// `selection` is its Selection rows resolved (`None` for a row whose
/// selection item is gone).
#[allow(clippy::too_many_arguments)]
fn run_op(
    op: &MeshOp,
    links: &[Linked],
    reads: &[f64],
    time: Tick,
    input: &Mesh,
    shared_input: Option<&Shared<Mesh>>,
    pipe: &crate::meshop_tool_pipe::Pipe,
    chain: &crate::meshop_tool_chain::ToolChain,
    selection_world: DMat4,
    selection: &[Option<SelOp>],
) -> Result<(Mesh, Vec<crate::meshop_types::OpNote>)> {
    let kind = op.kind.revived();
    let (def, values) = match (&*kind, kind.def()) {
        (OpKind::Op { values, .. }, Some(def)) => (def, values),
        (OpKind::Placeholder { reason, .. }, _) => return Err(reason.clone()),
        (OpKind::Op { type_id, .. }, None) => {
            return Err(format!(
                "Operandi doesn't know the mesh operation “{type_id}”"
            ));
        }
    };
    // Edit ops on a mesh with no polygons have nothing to do; ops that
    // pick points (the deformers) still move a mesh of bare points, such
    // as a Gaussian Splats proxy (splat_stack.rs).
    if def.takes_selection()
        && !def.runs_without_polygons()
        && input.faces.is_empty()
        && (def.selection_element() != crate::meshop_types::SelElement::Point
            || input.vertices.is_empty())
    {
        return Ok((input.clone(), Vec::new()));
    }
    let element = def.selection_element();
    let rows: Vec<SelOp> = selection.iter().flatten().cloned().collect();
    let selection_len = selection.len();
    let selection = if def.takes_selection() {
        crate::meshop_selection::resolve_in(&rows, input, element, selection_world)?
            // A Symmetry step below adds the picked elements' mirror
            // partners (meshop_tool_pipe.rs).
            .map(|s| pipe.mirrored(input, element, s))
    } else {
        None
    };
    // #19, MSS-44: captured numbers that may now name other elements, or
    // name ones past the end, are said on the row (they still run).
    let mut notes = if def.takes_selection() {
        index_notes(&rows, input, element)
    } else {
        Vec::new()
    };
    // A Selection input that picked nothing: nothing to do (PG-04).
    if selection.as_ref().is_some_and(Vec::is_empty) {
        return Ok((input.clone(), notes));
    }
    let (clean, groups) = crate::meshop_selection::split_groups(input);
    let ctx = OpContext {
        input: &clean,
        op: op.id,
        selection: selection.as_deref(),
        element,
        links,
        time,
        notes: Default::default(),
        falloff: (!chain.is_empty()).then_some(chain),
        reads,
        effector: None,
    };
    chain.validate()?;
    // G5 (MFP-11): a file or script can leave a Selection link on an op
    // that has no Selection input (some lost theirs); it isn't used.
    if !def.takes_selection() && selection_len > 0 {
        notes.push(crate::meshop_types::OpNote {
            item: 0,
            text: "Its Selection isn't used: this operation works on the whole mesh".into(),
            problem: false,
        });
    }
    if def.takes_selection() && rows.len() < selection_len {
        notes.push(crate::meshop_types::OpNote {
            item: 0,
            text: "Its Selection links a selection item that is gone".into(),
            problem: true,
        });
    }
    if chain.missing > 0 {
        notes.push(crate::meshop_types::OpNote {
            item: 0,
            text: "Its Falloffs link a falloff item that is gone".into(),
            problem: true,
        });
    }
    let shared_input = shared_input.filter(|_| matches!(clean, Cow::Borrowed(_)));
    let mut out = def.run_on_shared(&ctx, values, shared_input)?;
    // A Set Work Plane step below places new primitives and shapes.
    pipe.place(def.id(), clean.vertices.len(), &mut out);
    // Its Tool Chain's falloffs shape how far the points move.
    if let Some(why) = chain.weigh(def.id(), &clean, &mut out) {
        notes.push(crate::meshop_types::OpNote {
            item: 0,
            text: why.into(),
            problem: false,
        });
    }
    crate::meshop_selection::carry_groups(&groups, &clean, &mut out);
    notes.extend(ctx.notes.into_inner());
    Ok((out, notes))
}

/// A deformer step run on bare points, guarded like [`guarded_op`]: a
/// Gaussian Splats item's stack (splat_stack.rs) runs its deformers on a
/// carrier of points with no polygons, so the op's Selection input is
/// ignored (the whole carrier moves) and the op's own Falloffs (its Tool
/// Chain, meshop_tool_chain.rs) still shape it. The result must keep every
/// point, in order.
pub fn guarded_point_op(
    input: &Mesh,
    op: &MeshOp,
    links: &[Linked],
    reads: &[f64],
    time: Tick,
    chain: &crate::meshop_tool_chain::ToolChain,
) -> std::result::Result<(Mesh, Vec<crate::meshop_types::OpNote>), String> {
    let run = || -> Result<(Mesh, Vec<crate::meshop_types::OpNote>)> {
        let kind = op.kind.revived();
        let (def, values) = match (&*kind, kind.def()) {
            (OpKind::Op { values, .. }, Some(def)) => (def, values),
            (OpKind::Placeholder { reason, .. }, _) => return Err(reason.clone()),
            (OpKind::Op { type_id, .. }, None) => {
                return Err(format!(
                    "Operandi doesn't know the mesh operation \u{201c}{type_id}\u{201d}"
                ));
            }
        };
        let ctx = OpContext {
            input,
            op: op.id,
            selection: None,
            element: def.selection_element(),
            links,
            reads,
            effector: None,
            time,
            notes: Default::default(),
            falloff: (!chain.is_empty()).then_some(chain),
        };
        chain.validate()?;
        let mut notes = Vec::new();
        if chain.missing > 0 {
            notes.push(crate::meshop_types::OpNote {
                item: 0,
                text: "Its Falloffs link a falloff item that is gone".into(),
                problem: true,
            });
        }
        let mut out = def.run(&ctx, values)?;
        if let Some(why) = chain.weigh(def.id(), input, &mut out) {
            notes.push(crate::meshop_types::OpNote {
                item: 0,
                text: why.into(),
                problem: false,
            });
        }
        notes.extend(ctx.notes.into_inner());
        Ok((out, notes))
    };
    let (out, notes) = match catch_unwind(AssertUnwindSafe(run)) {
        Ok(Ok(done)) => done,
        Ok(Err(e)) => return Err(e),
        Err(_) => return Err("It stopped unexpectedly (an internal error)".into()),
    };
    if out.vertices.len() != input.vertices.len() {
        return Err(
            "Only deformers, which move points without adding or removing any, \
                    work on Gaussian Splats"
                .into(),
        );
    }
    Ok((out, notes))
}

/// The op run with a panic guard and the output limits checked, its
/// result not yet validated ([`guarded_op`], [`guarded_shared_op`]).
#[allow(clippy::too_many_arguments)]
fn run_guarded(
    input: &Mesh,
    shared_input: Option<&Shared<Mesh>>,
    op: &MeshOp,
    links: &[Linked],
    reads: &[f64],
    time: Tick,
    limits: Limits,
    pipe: &crate::meshop_tool_pipe::Pipe,
    chain: &crate::meshop_tool_chain::ToolChain,
    selection_world: DMat4,
    selection: &[Option<SelOp>],
) -> std::result::Result<(Mesh, Vec<crate::meshop_types::OpNote>), String> {
    let (out, notes) = match catch_unwind(AssertUnwindSafe(|| {
        run_op(
            op,
            links,
            reads,
            time,
            input,
            shared_input,
            pipe,
            chain,
            selection_world,
            selection,
        )
    })) {
        Ok(Ok(done)) => done,
        Ok(Err(e)) => return Err(e),
        Err(_) => return Err("It stopped unexpectedly (an internal error)".into()),
    };
    if out.faces.len() > limits.max_polygons || out.vertices.len() > limits.max_points {
        return Err(format!(
            "Its result would have {} polygons and {} points, over the limit of {}",
            out.faces.len(),
            out.vertices.len(),
            limits.max_polygons
        ));
    }
    Ok((out, notes))
}

/// SAFE-04: the op inside a guard. A panic, an error, an invalid result or
/// one over the limits is a failure with a short reason; nothing escapes.
/// `links` are the op's resolved item links (see [`OpDef::links`]).
// One more than the lint likes: each is a separate cached input.
#[allow(clippy::too_many_arguments)]
pub fn guarded_op(
    input: &Mesh,
    op: &MeshOp,
    links: &[Linked],
    reads: &[f64],
    time: Tick,
    limits: Limits,
    pipe: &crate::meshop_tool_pipe::Pipe,
    chain: &crate::meshop_tool_chain::ToolChain,
    selection: &[Option<SelOp>],
) -> std::result::Result<(Mesh, Vec<crate::meshop_types::OpNote>), String> {
    let (out, notes) = run_guarded(
        input,
        None,
        op,
        links,
        reads,
        time,
        limits,
        pipe,
        chain,
        DMat4::IDENTITY,
        selection,
    )?;
    match catch_unwind(AssertUnwindSafe(|| out.validate())) {
        Ok(Ok(())) => Ok((out, notes)),
        Ok(Err(e)) => Err(format!("It made an invalid mesh: {e}")),
        Err(_) => Err("Its result couldn't be checked (an internal error)".into()),
    }
}

/// [`guarded_op`] on a stack's shared input, with the result shared and
/// marked checked. A deformer (Skin, Muscle Push...) only moves points of
/// a checked input: its result is proven valid from the moved points
/// (`prove_points_moved`, the drag tools' check) instead of a walk of
/// every polygon, so a rig playing through a stack costs what the
/// deformers cost.
#[allow(clippy::too_many_arguments)]
fn guarded_shared_op(
    input: &Shared<Mesh>,
    op: &MeshOp,
    links: &[Linked],
    reads: &[f64],
    time: Tick,
    limits: Limits,
    pipe: &crate::meshop_tool_pipe::Pipe,
    chain: &crate::meshop_tool_chain::ToolChain,
    selection_world: DMat4,
    selection: &[Option<SelOp>],
) -> std::result::Result<(Shared<Mesh>, Vec<crate::meshop_types::OpNote>), String> {
    let (out, notes) = run_guarded(
        input,
        Some(input),
        op,
        links,
        reads,
        time,
        limits,
        pipe,
        chain,
        selection_world,
        selection,
    )?;
    let out = Shared::new(out);
    // Either way the result is marked checked: later readers skip the walk.
    let proven = catch_unwind(AssertUnwindSafe(|| out.prove_points_moved(input))).unwrap_or(false);
    if proven {
        return Ok((out, notes));
    }
    match catch_unwind(AssertUnwindSafe(|| out.validate())) {
        Ok(Ok(())) => Ok((out, notes)),
        Ok(Err(e)) => Err(format!("It made an invalid mesh: {e}")),
        Err(_) => Err("Its result couldn't be checked (an internal error)".into()),
    }
}

// ---- links between items (SAFE-07..09) ----

/// The first enabled op whose item links close a loop, as (item, op)
/// (SAFE-07). Disabled ops don't evaluate, so they can't loop; enabling
/// one checks again.
pub fn find_loop(scene: &crate::Scene) -> Option<(u64, u64)> {
    // Item → (op, linked item) for every enabled op with links.
    let mut edges: HashMap<u64, Vec<(u64, u64)>> = HashMap::new();
    for item in &scene.items {
        for op in item.mesh_stack.iter().flat_map(|s| &s.ops) {
            if op.live() {
                for to in op.kind.links(scene) {
                    edges.entry(item.id).or_default().push((op.id, to));
                }
            }
        }
    }
    // Depth-first, 1 = on the current path, 2 = done.
    let mut state: HashMap<u64, u8> = HashMap::new();
    fn visit(
        at: u64,
        edges: &HashMap<u64, Vec<(u64, u64)>>,
        state: &mut HashMap<u64, u8>,
    ) -> Option<(u64, u64)> {
        state.insert(at, 1);
        for &(op, to) in edges.get(&at).into_iter().flatten() {
            match state.get(&to) {
                Some(1) => return Some((at, op)),
                Some(_) => {}
                None => {
                    if let Some(found) = visit(to, edges, state) {
                        return Some(found);
                    }
                }
            }
        }
        state.insert(at, 2);
        None
    }
    let mut starts: Vec<u64> = edges.keys().copied().collect();
    starts.sort_unstable();
    for start in starts {
        if !state.contains_key(&start)
            && let Some(found) = visit(start, &edges, &mut state)
        {
            return Some(found);
        }
    }
    None
}

/// SAFE-07 on load: turns off the op that closes each loop, so the scene
/// opens. Returns one line per op turned off.
pub fn break_loops(scene: &mut crate::Scene) -> Vec<String> {
    let mut notes = Vec::new();
    while let Some((item, op)) = find_loop(scene) {
        let Some(i) = scene.item_mut(item) else { break };
        let name = i.name.clone();
        let Some(o) = i
            .mesh_stack
            .as_mut()
            .and_then(|s| s.ops.iter_mut().find(|o| o.id == op))
        else {
            break;
        };
        o.enabled = false;
        notes.push(format!(
            "{} on {name} was turned off: its inputs made a dependency loop",
            o.kind.label()
        ));
    }
    notes
}

/// Each op's shown name, bottom to top: its type's label, numbered when
/// the stack has more than one of that type ("Polygon Bevel",
/// "Polygon Bevel 2", ...), so rows and Select by Previous Operation tell
/// them apart. Explicit names reserve their spelling, then automatic
/// labels are allocated from the bottom of the stack.
pub fn op_labels(ops: &[MeshOp]) -> Vec<String> {
    let mut names: std::collections::HashSet<String> =
        ops.iter().filter_map(|op| op.name.clone()).collect();
    let mut next = HashMap::new();
    ops.iter()
        .map(|op| {
            if let Some(name) = &op.name {
                return name.clone();
            }
            let label = op.kind.label();
            let n = next.entry(label.clone()).or_insert(1);
            loop {
                let name = if *n == 1 {
                    label.clone()
                } else {
                    format!("{label} {n}")
                };
                *n += 1;
                if names.insert(name.clone()) {
                    break name;
                }
            }
        })
        .collect()
}

/// The reason an op shows for a link to an item that isn't a mesh any
/// more (SAFE-08).
pub const MISSING_INPUT: &str = "Missing input: the linked mesh item is gone";
/// The reason for a link back into itself (SAFE-07).
pub const LOOP_INPUT: &str = "Dependency loop: an input reads this mesh's own result";

/// What an op read besides its own values and the mesh below. Equal
/// inputs let its cached result stand (MO-03).
#[derive(Clone, Debug, Default)]
struct OpInputs {
    links: Vec<Linked>,
    /// The Tool Chain's falloffs (meshop_tool_chain.rs).
    falloffs: crate::meshop_tool_chain::ToolChain,
    /// The Selection rows resolved: each link's item kind with the row's
    /// settings, `None` for a gone item (meshop_selection_items.rs).
    selection: Vec<Option<SelOp>>,
    selection_world: DMat4,
    /// The scene time, only for ops whose result depends on it.
    time: Option<Tick>,
    /// What the op measured in the scene ([`OpDef::scene_reads`]).
    reads: Vec<f64>,
}
impl OpInputs {
    fn same(&self, other: &Self) -> bool {
        self.time == other.time
            && self.reads.len() == other.reads.len()
            // By bits: a NaN that stays a NaN is the same input.
            && self
                .reads
                .iter()
                .zip(&other.reads)
                .all(|(a, b)| a.to_bits() == b.to_bits())
            && self.falloffs == other.falloffs
            && self.selection_world == other.selection_world
            && self.selection == other.selection
            && Linked::same(&self.links, &other.links)
    }
    fn time(&self) -> Tick {
        self.time.unwrap_or_default()
    }
}

// ---- running a stack, with per-op caching (MO-02, MO-03) ----

#[derive(Clone)]
struct Entry {
    op: MeshOp,
    inputs: OpInputs,
    /// What the tool pipe steps below had set when it ran (a stashed
    /// step's results above are reused only if this still holds).
    pipe: crate::meshop_tool_pipe::Pipe,
    output: Shared<Mesh>,
    status: OpStatus,
    /// `output` without its group sets, made the first time someone
    /// selects on this level (MSS-31, mesh_stack_selection.rs).
    shown: std::sync::OnceLock<Shared<Mesh>>,
}

/// The cached results of one item's stack: `entries[i]` is the result of
/// `ops[0..=i]` on `base`.
#[derive(Clone)]
struct Chain {
    base: Shared<Mesh>,
    entries: Vec<Entry>,
    /// The top result without group sets, made once so readers (links,
    /// the viewport) keep seeing the same shared mesh while it's current.
    shown: Shared<Mesh>,
}
impl Chain {
    /// How many ops at the bottom still have valid results for this recipe.
    fn valid_prefix(&self, base: &Shared<Mesh>, ops: &[MeshOp], inputs: &[OpInputs]) -> usize {
        if !Shared::same(&self.base, base) {
            return 0;
        }
        self.entries
            .iter()
            .zip(ops.iter().zip(inputs))
            .take_while(|(e, (op, inputs))| &e.op == *op && e.inputs.same(inputs))
            .count()
    }
    /// NG-288a: after a Stash step that passes the same stored mesh as
    /// last time, the cached results of the steps above it still hold when
    /// they and their inputs are unchanged, whatever changed below.
    fn above_stash(
        &self,
        done: &[Entry],
        ops: &[MeshOp],
        inputs: &[OpInputs],
        pipe: &crate::meshop_tool_pipe::Pipe,
    ) -> Option<&[Entry]> {
        let n = done.len();
        let last = done.last()?;
        let old = self.entries.get(n - 1)?;
        let stashed = crate::meshop_stash::stored(&last.op).is_some();
        if !stashed || self.entries.len() != ops.len() || !Shared::same(&old.output, &last.output) {
            return None;
        }
        let above = &self.entries[n..];
        let same = above.first().is_none_or(|e| &e.pipe == pipe)
            && above
                .iter()
                .zip(ops[n..].iter().zip(&inputs[n..]))
                .all(|(e, (op, inputs))| &e.op == op && e.inputs.same(inputs));
        same.then_some(above)
    }
    fn complete(&self, base: &Shared<Mesh>, ops: &[MeshOp], inputs: &[OpInputs]) -> bool {
        self.entries.len() == ops.len() && self.valid_prefix(base, ops, inputs) == ops.len()
    }
}

/// The stack's result and how each op ended, in `ops` order.
#[derive(Clone, Debug)]
pub struct Evaluated {
    pub mesh: Shared<Mesh>,
    pub statuses: Vec<OpStatus>,
    /// False while a newer recipe is still being evaluated (this is the
    /// last good result, SAFE-04).
    pub current: bool,
}

/// Runs `ops` on `base`, reusing `reuse`'s results for the unchanged ops
/// at the bottom. Returns `None` when cancelled (SAFE-02).
fn run_chain(
    base: &Shared<Mesh>,
    ops: &[MeshOp],
    inputs: &[OpInputs],
    reuse: Option<&Chain>,
    cancel: &AtomicBool,
    limits: Limits,
    counter: &AtomicU64,
) -> Option<Chain> {
    let keep = reuse.map_or(0, |c| c.valid_prefix(base, ops, inputs));
    let mut entries: Vec<Entry> = reuse.map_or_else(Vec::new, |c| c.entries[..keep].to_vec());
    // What the tool pipe steps below each op have set.
    let mut pipe = crate::meshop_tool_pipe::Pipe::default();
    ops[..keep].iter().for_each(|op| pipe.after(op));
    for (op, op_inputs) in ops[keep..].iter().zip(&inputs[keep..]) {
        if cancel.load(Ordering::Relaxed) {
            return None;
        }
        let input = entries
            .last()
            .map_or_else(|| base.clone(), |e| e.output.clone());
        let (output, status) = if let Some(stashed) = crate::meshop_stash::stored(op) {
            stashed
        } else if !op.live() {
            (input, OpStatus::Off)
        } else {
            counter.fetch_add(1, Ordering::Relaxed);
            match guarded_shared_op(
                &input,
                op,
                &op_inputs.links,
                &op_inputs.reads,
                op_inputs.time(),
                limits,
                &pipe,
                &op_inputs.falloffs,
                op_inputs.selection_world,
                &op_inputs.selection,
            ) {
                Ok((mesh, notes)) => {
                    let status = if notes.is_empty() {
                        OpStatus::Ok
                    } else {
                        OpStatus::Noted(notes)
                    };
                    (mesh, status)
                }
                // Pass the input through (SAFE-04, Q2).
                Err(reason) => (input, OpStatus::Failed(reason)),
            }
        };
        let before = pipe.clone();
        pipe.after(op);
        entries.push(Entry {
            op: op.clone(),
            inputs: op_inputs.clone(),
            pipe: before,
            output,
            status,
            shown: Default::default(),
        });
        if let Some(above) = reuse.and_then(|c| c.above_stash(&entries, ops, inputs, &pipe)) {
            entries.extend_from_slice(above);
            break;
        }
    }
    let top = entries
        .last()
        .map_or_else(|| base.clone(), |e| e.output.clone());
    Some(Chain {
        base: base.clone(),
        shown: crate::meshop_selection::strip_groups(&top),
        entries,
    })
}

/// Evaluates a stack from scratch, synchronously, with no cache and no
/// scene: item links are missing inputs, and so are selection rows (only
/// rows read from an old scene, still carrying their kind, count). Tests,
/// the stress harness and determinism checks use it; [`Runtime::current`]
/// evaluates with links.
pub fn evaluate_stack(base: &Shared<Mesh>, stack: &MeshStack) -> Evaluated {
    evaluate_stack_within(base, stack, Limits::default())
}
/// `evaluate_stack` with other output limits.
pub fn evaluate_stack_within(base: &Shared<Mesh>, stack: &MeshStack, limits: Limits) -> Evaluated {
    evaluate_stack_with(base, stack, &Default::default(), limits)
}
/// `evaluate_stack_within` reading selection rows from `items`.
pub fn evaluate_stack_with(
    base: &Shared<Mesh>,
    stack: &MeshStack,
    items: &crate::meshop_selection_items::SelectionItems,
    limits: Limits,
) -> Evaluated {
    let no_scene = crate::Scene::default();
    let inputs: Vec<OpInputs> = stack
        .ops
        .iter()
        .map(|op| OpInputs {
            links: op
                .kind
                .revived()
                .links(&no_scene)
                .into_iter()
                .map(|item| Linked {
                    item,
                    source: Err(MISSING_INPUT.into()),
                })
                .collect(),
            time: None,
            falloffs: Default::default(),
            selection: op.selection_rows(items),
            selection_world: DMat4::IDENTITY,
            reads: op.kind.revived().scene_reads(&no_scene, 0),
        })
        .collect();
    let chain = run_chain(
        base,
        &stack.ops,
        &inputs,
        None,
        &AtomicBool::new(false),
        limits,
        &AtomicU64::new(0),
    )
    .expect("an uncancelled run finishes");
    evaluated(&chain, true)
}
fn evaluated(chain: &Chain, current: bool) -> Evaluated {
    Evaluated {
        // Group sets are for ops above only (meshop_selection.rs).
        mesh: chain.shown.clone(),
        statuses: chain.entries.iter().map(|e| e.status.clone()).collect(),
        current,
    }
}

// ---- the runtime: cache and background evaluation (SAFE-02, SAFE-15) ----

struct Job {
    base: Shared<Mesh>,
    ops: Vec<MeshOp>,
    inputs: Vec<OpInputs>,
    cancel: Arc<AtomicBool>,
}

#[derive(Default)]
struct State {
    chains: HashMap<u64, Chain>,
    jobs: HashMap<u64, Job>,
    background: bool,
    waker: Option<Arc<dyn Fn() + Send + Sync>>,
    limits: Limits,
    /// What a pointer drag in the app does to evaluations (#980).
    interaction: Interaction,
}

/// How background evaluations behave while the app's pointer is held down
/// (GitHub #980). Every pointer move of a drag changes the recipe; if each
/// change cancelled the running evaluation (SAFE-02), a stack slower than
/// the pointer's move rate would never finish until the mouse-up.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Interaction {
    /// A pointer button is held down (a drag may be changing recipes).
    pub dragging: bool,
    /// Defer Mesh Stacks During Interaction (an app preference, off by
    /// default): while dragging, no new evaluation starts; the stack shows
    /// its last result until the mouse-up.
    pub defer: bool,
}

/// Which result a link reads: what the viewport shows (background, never
/// waits) or the current one (render, export, Freeze).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Want {
    Display,
    Final,
}

/// Evaluated results, held by the editor but never part of the scene
/// (SAFE-03). Clones share one cache: an editor's staged copy reads and
/// fills the same results, which are pure functions of their recipes.
#[derive(Clone, Default)]
pub struct Runtime {
    state: Arc<Mutex<State>>,
    /// Ops run so far (tests check MO-03 with it).
    runs: Arc<AtomicU64>,
}
impl PartialEq for Runtime {
    /// The cache is not document state.
    fn eq(&self, _: &Self) -> bool {
        true
    }
}
impl std::fmt::Debug for Runtime {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("mesh_stack::Runtime")
    }
}
impl Runtime {
    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
    /// Drops every cached result, so each stack runs again: a kit's
    /// mesh operations became runnable or stopped (kit_meshop.rs).
    pub fn forget_results(&self) {
        let mut s = self.lock();
        s.chains.clear();
        for job in s.jobs.values() {
            job.cancel.store(true, Ordering::SeqCst);
        }
        s.jobs.clear();
    }
    /// Background mode: `result` never blocks; evaluations run on worker
    /// threads and `waker` asks for a repaint when one lands.
    pub fn set_background(&self, on: bool, waker: Option<Arc<dyn Fn() + Send + Sync>>) {
        let mut s = self.lock();
        s.background = on;
        s.waker = waker;
    }
    /// Turns background mode on once, with the waker `waker` makes.
    pub fn ensure_background(&self, waker: impl FnOnce() -> Arc<dyn Fn() + Send + Sync>) {
        let mut s = self.lock();
        if !s.background {
            s.background = true;
            s.waker = Some(waker());
        }
    }
    /// Tells the runtime whether a pointer drag is on and whether stacks
    /// wait for its end (#980). The app calls it once a frame.
    ///
    /// While dragging, a running evaluation is never cancelled by a newer
    /// recipe: it finishes and shows, and the newest recipe starts right
    /// after it, so a slow stack still updates live, as often as it can
    /// run. With `defer` on, nothing new starts until the drag ends. Out
    /// of a drag a newer recipe cancels the older run as before (SAFE-02).
    pub fn set_interaction(&self, interaction: Interaction) {
        self.lock().interaction = interaction;
    }
    /// Output limits for every later evaluation (SAFE-10).
    pub fn set_limits(&self, limits: Limits) {
        let mut s = self.lock();
        s.limits = limits;
        s.chains.clear();
    }
    /// Ops run so far.
    pub fn op_runs(&self) -> u64 {
        self.runs.load(Ordering::Relaxed)
    }
    /// Whether an evaluation is running.
    pub fn busy(&self) -> bool {
        !self.lock().jobs.is_empty()
    }

    /// One link of `reader`'s op, resolved (SAFE-07..09): the linked
    /// item's shown result in `reader`'s space. Hidden items evaluate the
    /// same way (SAFE-09). `None` while that result is still being worked
    /// out in the background: the reader then waits rather than flash a
    /// failure.
    fn resolve(
        &self,
        scene: &crate::Scene,
        reader: u64,
        id: u64,
        want: Want,
        visiting: &mut Vec<u64>,
    ) -> Option<Linked> {
        let fail = |reason: &str| {
            Some(Linked {
                item: id,
                source: Err(reason.into()),
            })
        };
        if id == reader || visiting.contains(&id) {
            return fail(LOOP_INPUT);
        }
        // Joints link too, for the skin (skin.rs), and plain Locators for
        // a Locators field (MFP-Q7): their mesh is empty.
        let Some(source) = scene
            .item(id)
            .filter(|i| (i.is_mesh() || i.is_joint() || i.is_plain_locator()) && i.kit.is_none())
        else {
            return fail(MISSING_INPUT);
        };
        let mesh = if source.mesh_stack.is_some() {
            visiting.push(reader);
            let result = match want {
                Want::Display => self.result_in(scene, source, visiting),
                Want::Final => self.current_in(scene, source, visiting),
            };
            visiting.pop();
            match result {
                Some(e) if e.current => e.mesh,
                _ => return None,
            }
        } else {
            source.mesh.shared().clone()
        };
        let place = scene.world_matrix(id).and_then(|world| {
            let into = scene.world_to_local(reader)?;
            let rest = crate::skin::setup_world(scene, id).map_or(into * world, |w| into * w);
            Ok((into * world, world, rest))
        });
        let (to_local, world, rest) = match place {
            Ok(m) => m,
            Err(e) => return fail(&e),
        };
        Some(Linked {
            item: id,
            source: Ok(Source {
                item: id,
                name: source.name.clone(),
                mesh,
                to_local,
                world,
                rest,
            }),
        })
    }
    /// Every op's inputs; `None` while a linked result is pending.
    fn inputs_for(
        &self,
        scene: &crate::Scene,
        item: &crate::Item,
        ops: &[MeshOp],
        want: Want,
        visiting: &mut Vec<u64>,
    ) -> Option<Vec<OpInputs>> {
        let mut out = Vec::with_capacity(ops.len());
        for op in ops {
            if !op.live() {
                out.push(OpInputs::default());
                continue;
            }
            let kind = op.kind.revived();
            let time = kind.uses_time().then_some(scene.time.current);
            let mut links = Vec::new();
            for id in kind.links(scene) {
                links.push(self.resolve(scene, item.id, id, want, visiting)?);
            }
            let falloffs = if crate::meshop_tool_chain::takes_falloff(kind.type_id()) {
                crate::meshop_tool_chain::resolve(scene, item.id, &op.falloffs)
            } else {
                Default::default()
            };
            let selection = op.selection_rows(&scene.selection_items);
            let selection_world = if crate::meshop_selection::uses_world(&selection) {
                scene.world_matrix(item.id).unwrap_or(DMat4::IDENTITY)
            } else {
                DMat4::IDENTITY
            };
            out.push(OpInputs {
                links,
                time,
                falloffs,
                selection,
                selection_world,
                reads: kind.scene_reads(scene, item.id),
            });
        }
        Some(out)
    }

    /// What each op of `item`'s stack reads besides its values: its
    /// resolved item links, the time, its Tool Chain and its scene reads, for runs outside the stack's own
    /// chain (a Gaussian Splats item's deformers, splat_stack.rs). With
    /// `current`, linked stacks are evaluated now; otherwise `None` while
    /// a linked result is still pending.
    pub fn op_inputs(
        &self,
        scene: &crate::Scene,
        item: &crate::Item,
        current: bool,
    ) -> Option<Vec<crate::splat_stack::OpInput>> {
        let stack = item.mesh_stack.as_ref()?;
        let want = if current { Want::Final } else { Want::Display };
        let inputs = self.inputs_for(scene, item, &stack.ops, want, &mut Vec::new())?;
        Some(
            inputs
                .into_iter()
                .map(|i| {
                    let time = i.time();
                    (i.links, time, i.falloffs, i.reads)
                })
                .collect(),
        )
    }

    /// The result for `item` (an item with a stack, in `scene` or a probe
    /// copy of one). In the background mode a changed recipe starts an
    /// evaluation and this returns the last good result meanwhile, or
    /// `None` before the first one (SAFE-17 placeholder). Synchronous mode
    /// always returns a current result.
    pub fn result(&self, scene: &crate::Scene, item: &crate::Item) -> Option<Evaluated> {
        self.result_in(scene, item, &mut Vec::new())
    }
    fn result_in(
        &self,
        scene: &crate::Scene,
        item: &crate::Item,
        visiting: &mut Vec<u64>,
    ) -> Option<Evaluated> {
        let stack = item.mesh_stack.as_ref()?;
        let last = |s: &State| s.chains.get(&item.id).map(|c| evaluated(c, false));
        let Some(inputs) = self.inputs_for(scene, item, &stack.ops, Want::Display, visiting) else {
            // A linked item is still evaluating: keep the last result.
            return last(&self.lock());
        };
        let mut s = self.lock();
        let limits = s.limits;
        if let Some(chain) = s.chains.get(&item.id)
            && chain.complete(item.mesh.shared(), &stack.ops, &inputs)
        {
            return Some(evaluated(chain, true));
        }
        if !s.background {
            let reuse = s.chains.get(&item.id).cloned();
            drop(s);
            let chain = run_chain(
                item.mesh.shared(),
                &stack.ops,
                &inputs,
                reuse.as_ref(),
                &AtomicBool::new(false),
                limits,
                &self.runs,
            )?;
            let out = evaluated(&chain, true);
            self.lock().chains.insert(item.id, chain);
            return Some(out);
        }
        let running = s.jobs.get(&item.id).is_some_and(|j| {
            Shared::same(&j.base, item.mesh.shared())
                && j.ops == stack.ops
                && j.inputs.len() == inputs.len()
                && j.inputs.iter().zip(&inputs).all(|(a, b)| a.same(b))
        });
        if !running && s.interaction.dragging {
            // #980: during a drag the running evaluation finishes first
            // (live mode); with Defer on, none starts until the mouse-up.
            if s.interaction.defer || s.jobs.contains_key(&item.id) {
                return last(&s);
            }
        }
        if !running {
            // A newer recipe cancels the older evaluation (SAFE-02).
            if let Some(old) = s.jobs.remove(&item.id) {
                old.cancel.store(true, Ordering::Relaxed);
            }
            let cancel = Arc::new(AtomicBool::new(false));
            s.jobs.insert(
                item.id,
                Job {
                    base: item.mesh.clone().into(),
                    ops: stack.ops.clone(),
                    inputs: inputs.clone(),
                    cancel: cancel.clone(),
                },
            );
            let reuse = s.chains.get(&item.id).cloned();
            let (runtime, id, base, ops) =
                (self.clone(), item.id, item.mesh.clone(), stack.ops.clone());
            let spawned = std::thread::Builder::new()
                .name("mesh_stack".into())
                .spawn(move || {
                    let chain = run_chain(
                        base.shared(),
                        &ops,
                        &inputs,
                        reuse.as_ref(),
                        &cancel,
                        limits,
                        &runtime.runs,
                    );
                    runtime.finish(id, &cancel, chain);
                });
            if spawned.is_err() {
                s.jobs.remove(&item.id);
            }
        }
        last(&s)
    }
    /// A worker's result: kept only if it is still the newest request for
    /// the item; a stale one is dropped (SAFE-02).
    fn finish(&self, id: u64, cancel: &Arc<AtomicBool>, chain: Option<Chain>) {
        let waker = {
            let mut s = self.lock();
            let newest = s
                .jobs
                .get(&id)
                .is_some_and(|j| Arc::ptr_eq(&j.cancel, cancel));
            if !newest {
                return;
            }
            s.jobs.remove(&id);
            if let Some(chain) = chain {
                s.chains.insert(id, chain);
            }
            s.waker.clone()
        };
        if let Some(wake) = waker {
            wake();
        }
    }
    /// The mesh `item`'s stack shows after the op `upto` (the whole stack
    /// for `None`), from the same evaluation as [`Self::result`], and
    /// whether that evaluation is current. Selecting on stack geometry
    /// reads it (MSS-31, mesh_stack_selection.rs). `None` before the
    /// first result, or when `upto` isn't in it.
    pub fn level(
        &self,
        scene: &crate::Scene,
        item: &crate::Item,
        upto: Option<u64>,
    ) -> Option<(Shared<Mesh>, bool)> {
        let result = self.result(scene, item)?;
        let Some(op) = upto else {
            return Some((result.mesh, result.current));
        };
        let s = self.lock();
        let entry = s
            .chains
            .get(&item.id)?
            .entries
            .iter()
            .find(|e| e.op.id == op)?;
        let shown = entry
            .shown
            .get_or_init(|| crate::meshop_selection::strip_groups(&entry.output))
            .clone();
        Some((shown, result.current))
    }
    /// [`Self::level`] with the ops' named groups kept (the reserved
    /// sets `level` strips): what a selection row above that level
    /// resolves on, as evaluating the stack does. Select by Previous
    /// Operation reads them (#731); the numbering is `level`'s, since
    /// stripping only drops sets.
    pub fn level_with_groups(
        &self,
        scene: &crate::Scene,
        item: &crate::Item,
        upto: Option<u64>,
    ) -> Option<Shared<Mesh>> {
        let result = self.result(scene, item)?;
        let s = self.lock();
        let chain = s.chains.get(&item.id)?;
        match upto {
            Some(op) => chain
                .entries
                .iter()
                .find(|e| e.op.id == op)
                .map(|e| e.output.clone()),
            None => Some(
                chain
                    .entries
                    .last()
                    .map_or(result.mesh, |e| e.output.clone()),
            ),
        }
    }
    /// Blocks until no evaluation is running (tests, save, Freeze from a
    /// script). The UI never calls it.
    pub fn wait(&self) {
        while self.busy() {
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    }
    /// The current result, evaluating on this thread if needed (linked
    /// items too). Freeze and export use it: they need the result of the
    /// recipe as it is now (SAFE-14), never a stale one.
    pub fn current(&self, scene: &crate::Scene, item: &crate::Item) -> Option<Evaluated> {
        self.current_in(scene, item, &mut Vec::new())
    }
    fn current_in(
        &self,
        scene: &crate::Scene,
        item: &crate::Item,
        visiting: &mut Vec<u64>,
    ) -> Option<Evaluated> {
        let stack = item.mesh_stack.as_ref()?;
        let inputs = self.inputs_for(scene, item, &stack.ops, Want::Final, visiting)?;
        let (reuse, limits) = {
            let s = self.lock();
            (s.chains.get(&item.id).cloned(), s.limits)
        };
        if let Some(c) = &reuse
            && c.complete(item.mesh.shared(), &stack.ops, &inputs)
        {
            return Some(evaluated(c, true));
        }
        let chain = run_chain(
            item.mesh.shared(),
            &stack.ops,
            &inputs,
            reuse.as_ref(),
            &AtomicBool::new(false),
            limits,
            &self.runs,
        )?;
        let out = evaluated(&chain, true);
        // Keep it: the next request for the same recipe reuses it. A
        // background job for an older recipe can't overwrite it with a
        // wrong answer, since every reuse re-checks the recipe (MO-03).
        self.lock().chains.insert(item.id, chain);
        Some(out)
    }
    /// The cached result of op `index` in `item`'s stack (the mesh after
    /// it), from the last evaluation; `None` before one. The bridge reads
    /// a Python Mesh Op's own result with it (meshop_python.rs).
    pub fn op_result(&self, item: u64, index: usize) -> Option<Shared<Mesh>> {
        let s = self.lock();
        s.chains
            .get(&item)?
            .entries
            .get(index)
            .map(|e| e.output.clone())
    }
    /// Forget results of items that are gone (SAFE-15: deleting an item
    /// frees its cache) and of items that no longer have a stack.
    pub fn retain(&self, scene: &crate::Scene) {
        let mut s = self.lock();
        let live = |id: &u64| {
            scene
                .items
                .iter()
                .any(|i| i.id == *id && i.mesh_stack.is_some())
        };
        s.chains.retain(|id, _| live(id));
        let gone: Vec<u64> = s.jobs.keys().copied().filter(|id| !live(id)).collect();
        for id in gone {
            if let Some(job) = s.jobs.remove(&id) {
                job.cancel.store(true, Ordering::Relaxed);
            }
        }
    }

    /// The scene as it should be drawn, rendered and exported: each item
    /// with a stack shows its result (MO-01), except `base_edit`, which
    /// shows its Base Mesh (MO-27). `None` when nothing differs from
    /// `scene`. Items shown by their result drop their component selection,
    /// lock and hide sets, which number the Base Mesh's elements
    /// (SAFE-06).
    pub fn display_scene(
        &self,
        scene: &crate::Scene,
        base_edit: Option<u64>,
    ) -> Option<crate::Scene> {
        self.substituted(scene, base_edit, false)
    }
    /// The scene with every stack's current result, evaluated now on this
    /// thread if needed: renders and exports never use a stale result.
    pub fn result_scene(&self, scene: &crate::Scene) -> Option<crate::Scene> {
        self.substituted(scene, None, true)
    }
    fn substituted(
        &self,
        scene: &crate::Scene,
        base_edit: Option<u64>,
        current: bool,
    ) -> Option<crate::Scene> {
        if !scene
            .items
            .iter()
            .any(|i| i.mesh_stack.is_some() && Some(i.id) != base_edit)
        {
            return None;
        }
        self.retain(scene);
        let mut out = scene.clone();
        for (index, item) in out.items.iter_mut().enumerate() {
            if item.mesh_stack.is_none() || Some(item.id) == base_edit {
                continue;
            }
            let original = &scene.items[index];
            if original
                .mesh_stack
                .as_ref()
                .is_some_and(crate::skin::only_skin)
            {
                out.animation
                    .rig
                    .skin_bases
                    .insert(item.id, original.mesh.clone());
            }
            let result = if current {
                self.current(scene, original)
            } else {
                self.result(scene, original)
            };
            item.mesh = match result {
                Some(e) => e.mesh.into(),
                None => Default::default(),
            };
            item.elements = Default::default();
            if out.selection.item == Some(item.id) {
                out.selection.vertices.clear();
                out.selection.edges.clear();
                out.selection.faces.clear();
            }
            out.selection.others.remove(&item.id);
        }
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn op(id: u64, kind: OpKind) -> MeshOp {
        MeshOp {
            name: None,
            id,
            enabled: true,
            kind,
            selection: Vec::new(),
            falloffs: Vec::new(),
            stash: None,
            unplugged: false,
        }
    }
    fn stack(kinds: Vec<OpKind>) -> MeshStack {
        let n = kinds.len() as u64;
        MeshStack {
            layout: Default::default(),
            ops: kinds
                .into_iter()
                .enumerate()
                .map(|(i, k)| op(i as u64, k))
                .collect(),
            next_id: n,
        }
    }
    /// Sets one op value through the checked path.
    fn set(kind: &mut OpKind, key: &str, value: f64) {
        let mut change = serde_json::Map::new();
        change.insert(key.into(), value.into());
        *kind = kind.with_values(&change).unwrap();
    }
    fn empty() -> Shared<Mesh> {
        Shared::new(Mesh::default())
    }
    /// A Select by Index row carrying its numbers.
    fn index(text: &str) -> SelLink {
        SelLink::inline(SelOp::new(crate::meshop_selection::SelKind::Index {
            index: text.into(),
            made_on: None,
        }))
    }

    #[test]
    fn index_text_round_trips() {
        let s = SelectByIndex::parse("18-30, 0-9,12,12").unwrap();
        assert_eq!(s.text(), "0-9,12,18-30");
        assert_eq!(SelectByIndex::parse(&s.text()).unwrap(), s);
        assert!(SelectByIndex::parse("3-1").is_err());
        assert!(SelectByIndex::parse("x").is_err());
        assert_eq!(
            SelectByIndex::parse("").unwrap().polygons,
            Vec::<u32>::new()
        );
    }

    #[test]
    fn cube_then_bevel_runs_bottom_to_top() {
        let mut s = stack(vec![
            OpKind::new("prim.cube.item").unwrap(),
            OpKind::new("poly.bevel.item").unwrap(),
        ]);
        s.ops[1].selection = vec![index("0")];
        let e = evaluate_stack(&empty(), &s);
        assert_eq!(e.statuses, vec![OpStatus::Ok, OpStatus::Ok]);
        // One cap beveled: the cube's 6 plus 4 walls.
        assert_eq!(e.mesh.faces.len(), 10);
    }

    #[test]
    fn bevel_on_a_whole_closed_mesh_grows_it_when_grouped() {
        // GitHub #85 (replacing MOQ-11's polygon-by-polygon fallback): as
        // the tool, a grouped bevel of a whole closed mesh has no walls to
        // build and only shifts; Group off still bevels each polygon.
        let s = stack(vec![
            OpKind::new("prim.cube.item").unwrap(),
            OpKind::new("poly.bevel.item").unwrap(),
        ]);
        let e = evaluate_stack(&empty(), &s);
        assert_eq!(e.statuses, vec![OpStatus::Ok, OpStatus::Ok]);
        assert_eq!(e.mesh.faces.len(), 6);
        let mut per_polygon = s.clone();
        let mut change = serde_json::Map::new();
        change.insert("group".into(), false.into());
        per_polygon.ops[1].kind = per_polygon.ops[1].kind.with_values(&change).unwrap();
        let e = evaluate_stack(&empty(), &per_polygon);
        assert_eq!(e.statuses, vec![OpStatus::Ok, OpStatus::Ok]);
        assert_eq!(e.mesh.faces.len(), 6 * 5);
    }

    #[test]
    fn order_matters() {
        let a = stack(vec![
            OpKind::new("prim.cube.item").unwrap(),
            OpKind::new("pmodel.triangulate.item").unwrap(),
            OpKind::new("subdivide.tool.item").unwrap(),
        ]);
        let b = stack(vec![
            OpKind::new("prim.cube.item").unwrap(),
            OpKind::new("subdivide.tool.item").unwrap(),
            OpKind::new("pmodel.triangulate.item").unwrap(),
        ]);
        let (ea, eb) = (evaluate_stack(&empty(), &a), evaluate_stack(&empty(), &b));
        assert_ne!(ea.mesh.faces.len(), eb.mesh.faces.len());
    }

    #[test]
    fn a_failing_op_passes_through_and_the_rest_run() {
        let mut s = stack(vec![
            OpKind::new("prim.cube.item").unwrap(),
            OpKind::new("poly.bevel.item").unwrap(),
            OpKind::new("pmodel.triangulate.item").unwrap(),
        ]);
        // A Select by Range with no step fails the bevel (SAFE-06).
        s.ops[1].selection = vec![crate::meshop_selection_items::SelLink::inline(
            crate::meshop_selection::SelOp::new(crate::meshop_selection::SelKind::Range {
                start: 0,
                end: 0,
                step: 0,
            }),
        )];
        let e = evaluate_stack(&empty(), &s);
        assert!(matches!(e.statuses[1], OpStatus::Failed(_)));
        assert_eq!(e.statuses[2], OpStatus::Ok);
        assert_eq!(e.mesh.faces.len(), 12, "the cube, triangulated");
    }

    #[test]
    fn a_disabled_op_passes_through() {
        let mut s = stack(vec![
            OpKind::new("prim.cube.item").unwrap(),
            OpKind::new("pmodel.triangulate.item").unwrap(),
        ]);
        s.ops[1].enabled = false;
        let e = evaluate_stack(&empty(), &s);
        assert_eq!(e.statuses[1], OpStatus::Off);
        assert_eq!(e.mesh.faces.len(), 6);
    }

    #[test]
    fn select_by_index_past_the_end_is_skipped_with_a_note() {
        // MSS-44: a note on the row, not an error; the rest still run.
        let mut s = stack(vec![
            OpKind::new("prim.cube.item").unwrap(),
            OpKind::new("pmodel.triangulate.item").unwrap(),
        ]);
        s.ops[1].selection = vec![index("2,40")];
        let e = evaluate_stack(&empty(), &s);
        assert!(
            matches!(&e.statuses[1], OpStatus::Noted(n) if n[0].text.contains("40") && !n[0].problem),
            "{:?}",
            e.statuses
        );
        assert_eq!(e.mesh.faces.len(), 7);
        s.ops[1].selection = vec![index("2")];
        assert_eq!(evaluate_stack(&empty(), &s).mesh.faces.len(), 7);
    }

    #[test]
    fn unknown_op_loads_as_placeholder_and_saves_back_unchanged() {
        let json =
            r#"{"type":"future.thing","version":3,"id":0,"enabled":true,"values":{"a":[1,2]}}"#;
        let op: MeshOp = serde_json::from_str(json).unwrap();
        assert!(matches!(op.kind, OpKind::Placeholder { .. }));
        let back = serde_json::to_value(&op).unwrap();
        assert_eq!(
            back,
            serde_json::from_str::<serde_json::Value>(json).unwrap()
        );
        let s = MeshStack {
            layout: Default::default(),
            ops: vec![op],
            next_id: 1,
        };
        let e = evaluate_stack(&empty(), &s);
        assert!(matches!(e.statuses[0], OpStatus::Failed(_)));
    }

    #[test]
    fn mirror_and_array_save_as_a_clone_effector_with_a_generator() {
        for (menu, generator, tool_key) in [
            ("mirror.clone.item", "pmodel.mirror", "axis"),
            ("array.clone.item", "pmodel.array", "numX"),
        ] {
            let op = op(3, OpKind::new(menu).unwrap());
            let v = serde_json::to_value(&op).unwrap();
            assert_eq!(v["type"], "effector.clone.item");
            assert_eq!(v["values"]["toolPipe"]["type"], generator);
            assert!(v["values"]["merge"].is_boolean() && v["values"]["dist"].is_number());
            assert!(v["values"]["toolPipe"]["values"][tool_key].is_number());
            assert!(v["values"]["toolPipe"]["values"].get("merge").is_none());
            let back: MeshOp = serde_json::from_value(v).unwrap();
            assert_eq!(back, op);
        }
    }

    #[test]
    fn v1_flat_mirror_and_array_still_load() {
        let json = r#"{"type":"array.clone.item","version":1,"id":0,"enabled":true,
            "values":{"numX":3,"numY":1,"numZ":1,"offX":1.0,"offY":0.0,"offZ":0.0,"merge":false}}"#;
        let op: MeshOp = serde_json::from_str(json).unwrap();
        assert_eq!(op.kind.type_id(), "array.clone.item");
        assert_eq!(op.kind.values()["numX"], 3);
        assert_eq!(op.kind.values()["dist"], 0.);
        let v = serde_json::to_value(&op).unwrap();
        assert_eq!(v["type"], "effector.clone.item", "saved in the new form");
    }

    #[test]
    fn an_unknown_clone_generator_saves_back_unchanged() {
        let json = r#"{"type":"effector.clone.item","version":1,"id":0,"enabled":true,
            "values":{"merge":true,"dist":0.0,"toolPipe":{"type":"pmodel.radial","values":{"n":4}}}}"#;
        let op: MeshOp = serde_json::from_str(json).unwrap();
        assert!(matches!(op.kind, OpKind::Placeholder { .. }));
        let back = serde_json::to_value(&op).unwrap();
        assert_eq!(
            back,
            serde_json::from_str::<serde_json::Value>(json).unwrap()
        );
    }

    #[test]
    fn every_value_is_saved() {
        for t in op_defs() {
            let op = op(0, OpKind::new(t.id()).unwrap());
            let v = serde_json::to_value(&op).unwrap();
            let back: MeshOp = serde_json::from_value(v.clone()).unwrap();
            assert_eq!(back, op, "{}", t.id());
            assert!(v["values"].is_object(), "{}", t.id());
        }
    }

    #[test]
    fn changing_the_top_op_reruns_only_it() {
        let runtime = Runtime::default();
        let mut scene = crate::Scene::default();
        scene.new_mesh().unwrap();
        let mut item = scene.items[0].clone();
        item.mesh_stack = Some(stack(vec![
            OpKind::new("prim.cube.item").unwrap(),
            OpKind::new("subdivide.tool.item").unwrap(),
            OpKind::new("poly.bevel.item").unwrap(),
        ]));
        runtime.result(&scene, &item).unwrap();
        assert_eq!(runtime.op_runs(), 3);
        runtime.result(&scene, &item).unwrap();
        assert_eq!(runtime.op_runs(), 3, "cached");
        set(
            &mut item.mesh_stack.as_mut().unwrap().ops[2].kind,
            "inset",
            0.05,
        );
        runtime.result(&scene, &item).unwrap();
        assert_eq!(runtime.op_runs(), 4, "only the edited op re-ran");
    }

    #[test]
    fn background_results_arrive_and_stale_ones_are_dropped() {
        let runtime = Runtime::default();
        runtime.set_background(true, None);
        let mut scene = crate::Scene::default();
        scene.new_mesh().unwrap();
        let mut item = scene.items[0].clone();
        item.mesh_stack = Some(stack(vec![OpKind::new("prim.cube.item").unwrap()]));
        let first = runtime.result(&scene, &item);
        assert!(first.is_none_or(|e| !e.current));
        // A newer recipe before the first finishes.
        for k in ["sizeX", "sizeY", "sizeZ"] {
            set(&mut item.mesh_stack.as_mut().unwrap().ops[0].kind, k, 2.);
        }
        runtime.result(&scene, &item);
        runtime.wait();
        let e = runtime.result(&scene, &item).unwrap();
        assert!(e.current);
        let x = e.mesh.vertices.iter().map(|p| p.x).fold(0., f64::max);
        assert_eq!(x, 1., "the newer size won");
    }

    /// #980: during a drag a newer recipe doesn't cancel the running
    /// evaluation; it lands and shows, and the newest starts after it.
    #[test]
    fn a_drag_lets_the_running_evaluation_land() {
        let runtime = Runtime::default();
        runtime.set_background(true, None);
        runtime.set_interaction(Interaction {
            dragging: true,
            defer: false,
        });
        let mut scene = crate::Scene::default();
        scene.new_mesh().unwrap();
        let mut item = scene.items[0].clone();
        item.mesh_stack = Some(stack(vec![OpKind::new("prim.cube.item").unwrap()]));
        runtime.result(&scene, &item);
        // Drag steps faster than the run: each one a newer recipe.
        for size in [2., 3., 4.] {
            for k in ["sizeX", "sizeY", "sizeZ"] {
                set(&mut item.mesh_stack.as_mut().unwrap().ops[0].kind, k, size);
            }
            runtime.result(&scene, &item);
        }
        runtime.wait();
        // The first run landed (it wasn't dropped as stale) and the
        // newest recipe started from here.
        let shown = runtime
            .result(&scene, &item)
            .expect("a result shows mid-drag");
        let x = shown.mesh.vertices.iter().map(|p| p.x).fold(0., f64::max);
        assert!(x > 0., "a drag step shows: {x}");
        runtime.wait();
        let e = runtime.result(&scene, &item).unwrap();
        assert!(e.current);
        let x = e.mesh.vertices.iter().map(|p| p.x).fold(0., f64::max);
        assert_eq!(x, 2., "the newest drag step wins");
    }

    /// #980: with Defer on, nothing starts during the drag; the mouse-up
    /// evaluates the newest recipe.
    #[test]
    fn defer_waits_for_the_mouse_up() {
        let runtime = Runtime::default();
        runtime.set_background(true, None);
        let mut scene = crate::Scene::default();
        scene.new_mesh().unwrap();
        let mut item = scene.items[0].clone();
        item.mesh_stack = Some(stack(vec![OpKind::new("prim.cube.item").unwrap()]));
        runtime.result(&scene, &item);
        runtime.wait();
        assert!(runtime.result(&scene, &item).unwrap().current);
        let runs = runtime.op_runs();
        runtime.set_interaction(Interaction {
            dragging: true,
            defer: true,
        });
        set(
            &mut item.mesh_stack.as_mut().unwrap().ops[0].kind,
            "sizeX",
            3.,
        );
        let held = runtime.result(&scene, &item).unwrap();
        assert!(!held.current, "the last result stays while dragging");
        assert!(!runtime.busy(), "no evaluation started");
        assert_eq!(runtime.op_runs(), runs);
        runtime.set_interaction(Interaction::default());
        runtime.result(&scene, &item);
        runtime.wait();
        let e = runtime.result(&scene, &item).unwrap();
        assert!(e.current);
        let x = e.mesh.vertices.iter().map(|p| p.x).fold(0., f64::max);
        assert_eq!(x, 1.5);
    }

    #[test]
    fn deterministic() {
        let s = stack(vec![
            OpKind::new("prim.sphere.item").unwrap(),
            OpKind::new("poly.smshift.item").unwrap(),
            OpKind::new("mirror.clone.item").unwrap(),
            OpKind::new("array.clone.item").unwrap(),
            OpKind::new("subdivide.tool.item").unwrap(),
        ]);
        let a = evaluate_stack(&empty(), &s);
        let b = evaluate_stack(&empty(), &s);
        assert_eq!(*a.mesh, *b.mesh);
        assert!(
            a.statuses.iter().all(|s| *s == OpStatus::Ok),
            "{:?}",
            a.statuses
        );
    }
}

#[cfg(test)]
mod op_label_tests {
    use super::*;

    #[test]
    fn same_type_ops_are_numbered_from_the_bottom() {
        let op = |id, t: &str| MeshOp {
            name: None,
            id,
            enabled: true,
            kind: OpKind::new(t).unwrap(),
            selection: Vec::new(),
            falloffs: Vec::new(),
            stash: None,
            unplugged: false,
        };
        let ops = [
            op(1, "prim.cube.item"),
            op(2, "poly.bevel.item"),
            op(3, "pmodel.triangulate.item"),
            op(4, "poly.bevel.item"),
            op(5, "poly.bevel.item"),
        ];
        assert_eq!(
            op_labels(&ops),
            [
                "Cube",
                "Polygon Bevel",
                "Triangulate",
                "Polygon Bevel 2",
                "Polygon Bevel 3"
            ]
        );
        // The ops below one number as the whole stack does.
        assert_eq!(op_labels(&ops[..4])[3], "Polygon Bevel 2");
    }
}
