//! Attach and bake fixed-topology LightWave point caches.
use crate::evaluate::Purpose;
use crate::interchange::mdd::{MAX_BYTES, MddClip, MddFormat, MddWriter, check_size};
use crate::mesh_stack::{MeshOp, OpKind, OpStatus, Runtime};
use crate::mesh_stack_editor::OpRef;
use crate::meshop_types::{Field, FieldKind, OpContext, OpDef, Typed, TypedOp};
use crate::time_tick::Tick;
use crate::{Command, Editor, Item, Mesh, Result, Scene, Shared};
use glam::{DMat4, DVec3};
use operandi_files::digest::sha256_hex;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::{HashSet, VecDeque};
use std::io::{BufWriter, Seek, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

const MDD_PLAYBACK_ID: &str = "deform.mddPlayback.item";

/// Convert between LightWave and Operandi Y-up metres.
fn reflect_z(p: DVec3) -> DVec3 {
    DVec3::new(p.x, p.y, -p.z)
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum CacheSpace {
    #[default]
    Local,
    LayoutObject,
    LayoutWorld,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct CacheCoordinates {
    pub space: CacheSpace,
    pub pivot: Option<DVec3>,
}

impl CacheCoordinates {
    pub fn from_args(args: &Map<String, Value>) -> Result<Self> {
        let mut options = args.clone();
        options.retain(|key, value| ["space", "pivot"].contains(&key.as_str()) && !value.is_null());
        let options: Self = serde_json::from_value(Value::Object(options))
            .map_err(|err| format!("Invalid MDD coordinate options: {err}"))?;
        options.file_pivot()?;
        Ok(options)
    }

    fn file_pivot(self) -> Result<DVec3> {
        if self.space == CacheSpace::Local && self.pivot.is_some() {
            return Err("Use pivot: with space:layout-object or space:layout-world".into());
        }
        // LWO stores the layer pivot as three 32-bit floats.
        let pivot = self.pivot.unwrap_or_default().as_vec3();
        if !pivot.is_finite() {
            return Err("The source LWO pivot must have three finite 32-bit coordinates".into());
        }
        Ok(pivot.as_dvec3())
    }
}

pub fn mdd_offset(args: &Map<String, Value>) -> Result<f64> {
    args.get("offset")
        .filter(|v| !v.is_null())
        .map(crate::command_exec::num)
        .transpose()
        .map(Option::unwrap_or_default)
}

fn cache_path(path: &Path) -> Result<PathBuf> {
    if !path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("mdd"))
    {
        return Err("Choose a .mdd cache file".into());
    }
    std::path::absolute(path).map_err(|e| format!("Invalid MDD path: {e}"))
}

fn mesh_item(scene: &Scene, item: u64) -> Result<&Item> {
    let target = scene
        .item(item)
        .ok_or_else(|| format!("Missing MDD mesh item {item}"))?;
    if !target.is_mesh()
        || target.instance_of.is_some()
        || target.reference.is_some()
        || target.mesh.is_packed()
        || target.multires.is_some()
        || target.mesh.vertices.is_empty()
    {
        return Err(format!(
            "{} must be a non-empty editable mesh for MDD",
            target.name
        ));
    }
    Ok(target)
}

fn rest_signature(mesh: &Mesh) -> String {
    // Exact native coordinates also catch reordering points that are not
    // referenced by a polygon. Stable byte order keeps bindings portable.
    let mut bytes = Vec::new();
    bytes.extend_from_slice(&(mesh.vertices.len() as u32).to_le_bytes());
    for p in &mesh.vertices {
        for component in p.to_array() {
            bytes.extend_from_slice(&(if component == 0. { 0. } else { component }).to_le_bytes());
        }
    }
    bytes.extend_from_slice(&(mesh.faces.len() as u32).to_le_bytes());
    for face in mesh.faces.iter() {
        bytes.extend_from_slice(&(face.vertices.len() as u32).to_le_bytes());
        for &index in &face.vertices {
            bytes.extend_from_slice(&index.to_le_bytes());
        }
    }
    serde_json::to_writer(&mut bytes, &mesh.attributes.representations)
        .expect("polygon representations are serializable");
    sha256_hex(&bytes)
}

struct RestSignature(String);

fn cached_rest(mesh: &Shared<Mesh>) -> Arc<RestSignature> {
    mesh.derived(|mesh| RestSignature(rest_signature(mesh)))
}

fn point_words(point: DVec3) -> [u32; 3] {
    point
        .as_vec3()
        .to_array()
        .map(|v| if v == 0. { 0 } else { v.to_bits() })
}

fn verify_format(clip: &MddClip, space: CacheSpace) -> Result<()> {
    match (clip.format(), space) {
        (MddFormat::LayoutMdde, CacheSpace::Local | CacheSpace::LayoutObject) => Err(
            "For a Layout MD Multi-Baker Y-up world cache, use Attach Layout World Cache or space:layout-world and supply the source LWO layer pivot if nonzero".into(),
        ),
        (MddFormat::Standard, CacheSpace::LayoutWorld) => Err(
            "Layout world playback needs an MDDE 1 0 cache. Use space:local for standard pivot-relative MDD or space:layout-object for absolute LWO coordinates".into(),
        ),
        _ => Ok(()),
    }
}

fn verify_anchor(mesh: &Mesh, clip: &MddClip, coords: CacheCoordinates) -> Result<()> {
    verify_format(clip, coords.space)?;
    let pivot = coords.file_pivot()?;
    if mesh.vertices.len() != clip.point_count() {
        return Err(format!(
            "MDD has {} points but the mesh has {}",
            clip.point_count(),
            mesh.vertices.len()
        ));
    }
    let anchor = clip.rest_anchor();
    let mut seen = HashSet::with_capacity(anchor.len());
    for (index, (p, rest)) in anchor.zip(&mesh.vertices).enumerate() {
        let words = point_words(p);
        let relative_rest = reflect_z(*rest);
        let expected = point_words(relative_rest + pivot);
        // Rebaking a standard local cache can round once before adding the
        // LWO pivot. Accept that exact representation as well in Layout
        // Object Space, and reject overlaps between either representation.
        let rebaked = (coords.space == CacheSpace::LayoutObject)
            .then(|| point_words(relative_rest.as_vec3().as_dvec3() + pivot))
            .filter(|rounded| *rounded != expected);
        if words != expected && rebaked != Some(words) {
            let detail = if coords.space != CacheSpace::Local {
                "Check the source LWO layer pivot in LightWave XYZ metres (pivot:) and the target rest mesh"
            } else {
                "The first MDD sample must match the target rest mesh"
            };
            return Err(format!(
                "MDD rest point order differs at point {}. {detail}",
                index + 1
            ));
        }
        if !seen.insert(expected) || rebaked.is_some_and(|rounded| !seen.insert(rounded)) {
            return Err(
                "MDD rest point order is ambiguous: points coincide at file precision".into(),
            );
        }
    }
    Ok(())
}

#[derive(PartialEq, Eq)]
struct Stamp {
    size: u64,
    modified: SystemTime,
}

fn stamp(path: &Path) -> Result<Stamp> {
    let meta = path
        .metadata()
        .map_err(|e| format!("Cannot open MDD {}: {e}", path.display()))?;
    if !meta.is_file() {
        return Err("MDD path must name a file".into());
    }
    Ok(Stamp {
        size: meta.len(),
        modified: meta.modified().map_err(|e| e.to_string())?,
    })
}

fn read_cache(path: &Path, before: Stamp, expected: Option<&str>) -> Result<CachedClip> {
    let bytes = operandi_files::read_whole(path, MAX_BYTES as u64)?;
    if stamp(path)? != before || bytes.len() as u64 != before.size {
        return Err("MDD cache changed while it was being read".into());
    }
    let digest = sha256_hex(&bytes);
    if expected.is_some_and(|value| value != digest) {
        return Err(
            "MDD cache has changed since binding. Relink with replace:true to bind a new revision"
                .into(),
        );
    }
    Ok(CachedClip {
        path: path.into(),
        stamp: before,
        digest,
        clip: Arc::new(MddClip::from_bytes(bytes)?),
    })
}

struct CachedClip {
    path: PathBuf,
    stamp: Stamp,
    digest: String,
    clip: Arc<MddClip>,
}

/// Limit the number of small cached clips as well as the total packed bytes.
const MAX_CACHED_CLIPS: usize = 16;

struct ClipCache(VecDeque<CachedClip>);

impl ClipCache {
    fn get(&mut self, path: &Path, stamp: &Stamp, digest: &str) -> Option<Arc<MddClip>> {
        let index = self
            .0
            .iter()
            .position(|c| c.path == path && c.stamp == *stamp && c.digest == digest)?;
        let entry = self.0.remove(index).expect("found in this queue");
        let clip = entry.clip.clone();
        self.0.push_front(entry);
        Some(clip)
    }

    fn insert(&mut self, entry: CachedClip, byte_budget: usize) {
        self.0.retain(|c| c.path != entry.path);
        self.0.push_front(entry);
        let mut remaining = byte_budget;
        let keep = self
            .0
            .iter()
            .take(MAX_CACHED_CLIPS)
            .take_while(|c| match remaining.checked_sub(c.clip.byte_len()) {
                Some(left) => {
                    remaining = left;
                    true
                }
                None => false,
            })
            .count();
        self.0.truncate(keep);
    }
}

static CLIPS: Mutex<ClipCache> = Mutex::new(ClipCache(VecDeque::new()));

fn playback_clip(path: &Path, digest: &str) -> Result<Arc<MddClip>> {
    let current = stamp(path)?;
    if let Some(clip) = CLIPS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(path, &current, digest)
    {
        return Ok(clip);
    }
    Ok(remember_clip(read_cache(path, current, Some(digest))?))
}

fn remember_clip(entry: CachedClip) -> Arc<MddClip> {
    let mut cache = CLIPS.lock().unwrap_or_else(|e| e.into_inner());
    // Another evaluator can load the same asset without holding the cache
    // lock across disk I/O. Keep just one instance of the validated bytes.
    if let Some(clip) = cache.get(&entry.path, &entry.stamp, &entry.digest) {
        return clip;
    }
    let clip = entry.clip.clone();
    cache.insert(entry, MAX_BYTES);
    clip
}

#[derive(Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Playback {
    path: PathBuf,
    digest: String,
    rest: String,
    offset_seconds: f64,
    #[serde(default)]
    space: CacheSpace,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    source_pivot: Option<DVec3>,
}

impl Playback {
    fn coordinates(&self) -> CacheCoordinates {
        CacheCoordinates {
            space: self.space,
            pivot: self.source_pivot,
        }
    }

    fn to_local(&self, ctx: &OpContext) -> Result<DMat4> {
        match self.space {
            CacheSpace::Local => Ok(DMat4::IDENTITY),
            CacheSpace::LayoutObject => Ok(DMat4::from_translation(-reflect_z(
                self.coordinates().file_pivot()?,
            ))),
            CacheSpace::LayoutWorld => {
                let inverse = ctx.reads.try_into().map_err(|_| WORLD_TRANSFORM_NEEDED)?;
                Ok(DMat4::from_cols_array(inverse))
            }
        }
    }
}

const WORLD_TRANSFORM_NEEDED: &str = "Layout world MDD needs an invertible mesh world transform. Check the item and its parents for zero scales or invalid transforms";

impl TypedOp for Playback {
    const VERSION: u32 = 2;

    fn scene_reads(values: &Value, scene: &Scene, item: u64) -> Vec<f64> {
        if values.get("space").and_then(Value::as_str) != Some("layout-world") {
            return Vec::new();
        }
        scene
            .world_to_local(item)
            .map(|inverse| inverse.to_cols_array().into())
            .unwrap_or_default()
    }

    fn validate(&self) -> Result<()> {
        if !self.offset_seconds.is_finite() {
            return Err("MDD time offset must be finite".into());
        }
        self.coordinates().file_pivot().map(|_| ())
    }

    fn run(&self, ctx: &OpContext) -> Result<Mesh> {
        self.run_on_shared(ctx, None)
    }

    fn run_on_shared(&self, ctx: &OpContext, shared: Option<&Shared<Mesh>>) -> Result<Mesh> {
        if self.digest.is_empty() || !self.path.is_absolute() {
            return Err("Bind a cache with operandi.mdd.attach".into());
        }
        let same_rest = match shared {
            Some(mesh) => self.rest == cached_rest(mesh).0,
            None => self.rest == rest_signature(ctx.input),
        };
        if !same_rest {
            return Err(
                "MDD input topology or rest point order changed. Attach to the original rest mesh"
                    .into(),
            );
        }
        let clip = playback_clip(&cache_path(&self.path)?, &self.digest)?;
        if clip.point_count() != ctx.input.vertices.len() {
            return Err("MDD input point count changed".into());
        }
        verify_format(&clip, self.space)?;
        let to_local = self.to_local(ctx)?;
        let mut vertices = clip.sample(ctx.time.seconds() - self.offset_seconds)?;
        for point in &mut vertices {
            *point = reflect_z(*point);
        }
        if to_local != DMat4::IDENTITY {
            for point in &mut vertices {
                *point = to_local.transform_point3(*point);
            }
        }
        Ok(Mesh {
            vertices,
            attributes: ctx.input.attributes.clone(),
            faces: ctx.input.faces.clone(),
            uv_maps: ctx.input.uv_maps.clone(),
        })
    }
}

pub(crate) fn entry() -> Arc<dyn OpDef> {
    let mut op = Typed::<Playback>::new(
        MDD_PLAYBACK_ID,
        "MDD Playback",
        super::meshop_deformer_common::FOLDER,
        false,
        vec![
            Field::new("path", "Cache File", FieldKind::Text),
            Field::new("digest", "Cache Digest", FieldKind::Hidden),
            Field::new("rest", "Rest Signature", FieldKind::Hidden),
            Field::new("space", "Cache Space", FieldKind::Hidden),
            Field::new("sourcePivot", "Source LWO Layer Pivot", FieldKind::Hidden),
            Field::new("offsetSeconds", "Time Offset (seconds)", FieldKind::Number),
        ],
    );
    op.time = true;
    Arc::new(op)
}

/// Attach a standard object-local cache. The first timed sample anchors binding.
pub fn attach(editor: &mut Editor, item: u64, path: &Path, offset_seconds: f64) -> Result<OpRef> {
    attach_with_options(
        editor,
        item,
        path,
        offset_seconds,
        CacheCoordinates::default(),
    )
}

fn attach_with_options(
    editor: &mut Editor,
    item: u64,
    path: &Path,
    offset_seconds: f64,
    coords: CacheCoordinates,
) -> Result<OpRef> {
    let path = cache_path(path)?;
    let mut op = 0;
    editor.anim_step("Attach MDD Cache", |e| {
        let target = mesh_item(&e.scene, item)?;
        if target.is_locked()
            || target
                .mesh_stack
                .as_ref()
                .is_some_and(|s| !s.ops.is_empty())
        {
            return Err("Attach MDD to an unlocked rest mesh with an empty Mesh Stack".into());
        }
        let cached = read_cache(&path, stamp(&path)?, None)?;
        verify_anchor(&target.mesh, &cached.clip, coords)?;
        if coords.space == CacheSpace::LayoutWorld {
            e.scene
                .world_to_local(item)
                .map_err(|_| WORLD_TRANSFORM_NEEDED)?;
        }
        let playback = Playback {
            path,
            digest: cached.digest.clone(),
            rest: cached_rest(target.mesh.shared()).0.clone(),
            offset_seconds,
            space: coords.space,
            source_pivot: coords.pivot,
        };
        playback.validate()?;
        let values = serde_json::to_value(playback).map_err(|e| e.to_string())?;
        let stack = e
            .scene
            .item_mut(item)
            .expect("checked item")
            .mesh_stack
            .get_or_insert_with(Default::default);
        op = stack.next_id;
        stack.next_id = op.checked_add(1).ok_or("Mesh Stack row limit reached")?;
        stack.ops.push(MeshOp {
            name: None,
            id: op,
            enabled: true,
            kind: OpKind::Op {
                type_id: MDD_PLAYBACK_ID.into(),
                values,
            },
            selection: Vec::new(),
            falloffs: Vec::new(),
            stash: None,
            unplugged: false,
        });
        remember_clip(cached);
        Ok(true)
    })?;
    Ok(OpRef { item, op })
}

/// A single MDD row immediately above the rest mesh, as required for recovery.
pub fn playback_row(item: &Item) -> Result<&MeshOp> {
    let stack = item
        .mesh_stack
        .as_ref()
        .ok_or("This mesh has no MDD Playback row")?;
    let mut playback_rows = stack
        .ops
        .iter()
        .enumerate()
        .filter(|(_, op)| op.kind.type_id() == MDD_PLAYBACK_ID);
    let (index, row) = playback_rows
        .next()
        .ok_or("This mesh has no MDD Playback row")?;
    if index != 0 || playback_rows.next().is_some() {
        return Err("Relink needs one MDD Playback row directly above Base Mesh".into());
    }
    Ok(row)
}

/// Change the cache path and, with explicit replacement, its content digest.
/// The first row reads the base mesh, so the original rest anchor can be
/// rechecked even if the old cache is inaccessible or the row is disabled.
pub fn relink(editor: &mut Editor, item: u64, path: &Path, replace: bool) -> Result<()> {
    let path = cache_path(path)?;
    editor.anim_step("Relink MDD Cache", |e| {
        let target = mesh_item(&e.scene, item)?;
        if target.is_locked() {
            return Err("Unlock the mesh before relinking its MDD cache".into());
        }
        let row = playback_row(target)?;
        let OpKind::Op { values, .. } = &row.kind else {
            return Err("This saved MDD Playback row needs a compatible Operandi version".into());
        };
        let mut playback: Playback = serde_json::from_value(values.clone()).map_err(|e| e.to_string())?;
        playback.validate()?;
        let rest = cached_rest(target.mesh.shared()).0.clone();
        if !playback.rest.is_empty() && rest != playback.rest {
            return Err("MDD input topology or rest point order changed. Restore the original rest mesh before relinking".into());
        }
        if playback.digest.is_empty() && !replace {
            return Err("This MDD Playback row has no cache. Relink with replace:true to bind it".into());
        }
        let expected = (!replace).then_some(playback.digest.as_str());
        let cached = read_cache(&path, stamp(&path)?, expected)?;
        verify_anchor(&target.mesh, &cached.clip, playback.coordinates())?;
        if playback.path == path && playback.digest == cached.digest && playback.rest == rest {
            // The same path may have been restored while playback was paused.
            remember_clip(cached);
            e.mesh_stack.forget_results();
            return Ok(false);
        }
        playback.path = path;
        playback.digest = cached.digest.clone();
        playback.rest = rest;
        let values = serde_json::to_value(playback).map_err(|e| e.to_string())?;
        let stack = e.scene.item_mut(item).expect("checked item").mesh_stack.as_mut().expect("checked stack");
        let row = &mut stack.ops[0];
        row.kind = OpKind::Op { type_id: MDD_PLAYBACK_ID.into(), values };
        remember_clip(cached);
        Ok(true)
    })
}

fn same_topology(base: &Mesh, shown: &Mesh) -> bool {
    base.vertices.len() == shown.vertices.len()
        && (Shared::same(&base.faces, &shown.faces)
            || (base.faces.len() == shown.faces.len()
                && base
                    .faces
                    .iter()
                    .zip(shown.faces.iter())
                    .all(|(a, b)| a.vertices == b.vertices)))
        && (Shared::same(&base.attributes, &shown.attributes)
            || base.attributes.representations == shown.attributes.representations)
}

fn bake_sample<W: Write + Seek>(
    editor: &Editor,
    runtime: &Runtime,
    target: &Item,
    time: Tick,
    frame: i64,
    writer: &mut MddWriter<W>,
    file_pivot: DVec3,
) -> Result<()> {
    let mut posed = editor.scene.clone();
    posed.time.current = time;
    crate::animation::pose(&mut posed, time);
    let evaluated = crate::evaluate::evaluate(&posed, runtime, &editor.eval, time, Purpose::Pick);
    let item = mesh_item(&evaluated, target.id)?;
    let stack = item
        .mesh_stack
        .as_ref()
        .map(|_| {
            runtime
                .current(&evaluated, item)
                .ok_or("Unable to evaluate MDD source Mesh Stack")
        })
        .transpose()?;
    if let Some(failure) = stack.as_ref().and_then(|value| {
        value.statuses.iter().find_map(|status| match status {
            OpStatus::Failed(reason) => Some(reason),
            _ => None,
        })
    }) {
        return Err(format!("MDD frame {frame}: {failure}"));
    }
    let mesh = stack.as_ref().map_or(item.mesh.open(), |s| &*s.mesh);
    if !same_topology(&target.mesh, mesh) {
        return Err(format!(
            "MDD frame {frame} differs from the base mesh's ordered topology"
        ));
    }
    let reflected = mesh.vertices.iter().copied().map(reflect_z);
    if file_pivot == DVec3::ZERO {
        writer.push_frame(reflected)
    } else {
        writer.push_frame(reflected.map(|point| point + file_pivot))
    }
}

/// Bake once per frame, keep scene time and history, and publish a new .mdd.
/// The range is inclusive; file times are the corresponding scene seconds.
pub fn export(editor: &Editor, item: u64, first: i64, last: i64, path: &Path) -> Result<()> {
    export_with_coordinates(editor, item, first, last, path, CacheCoordinates::default())
}

fn export_with_coordinates(
    editor: &Editor,
    item: u64,
    first: i64,
    last: i64,
    path: &Path,
    coords: CacheCoordinates,
) -> Result<()> {
    if coords.space == CacheSpace::LayoutWorld {
        return Err(
            "Use space:layout-object to export a standard MDD for the Layout Object Space reader"
                .into(),
        );
    }
    let file_pivot = coords.file_pivot()?;
    let path = cache_path(path)?;
    if path.try_exists().map_err(|e| e.to_string())? || path.is_symlink() {
        return Err("Choose a new MDD file. The destination exists".into());
    }
    let target = mesh_item(&editor.scene, item)?;
    let scene_time = editor.scene.time;
    scene_time.validate()?;
    let frames = last
        .checked_sub(first)
        .and_then(|n| n.checked_add(1))
        .and_then(|n| usize::try_from(n).ok())
        .filter(|&n| n != 0)
        .ok_or("Invalid MDD frame range")?;
    if [first, last].into_iter().any(|frame| {
        scene_time.rate.tick_of(frame).seconds().abs() > crate::scene_time::MAX_SECONDS
    }) {
        return Err("MDD frame range is outside Operandi's supported time range".into());
    }
    check_size(frames, target.mesh.vertices.len())?;
    let times: Vec<_> = (first..=last)
        .map(|frame| scene_time.rate.tick_of(frame).seconds())
        .collect();
    let mut temp = tempfile::NamedTempFile::new_in(path.parent().ok_or("Invalid MDD destination")?)
        .map_err(|e| format!("Cannot create an MDD temporary file: {e}"))?;
    let output = BufWriter::new(temp.as_file_mut());
    let mut writer = MddWriter::with_output(output, &times, target.mesh.vertices.len())?;
    let runtime = Runtime::default();
    for frame in first..=last {
        bake_sample(
            editor,
            &runtime,
            target,
            scene_time.rate.tick_of(frame),
            frame,
            &mut writer,
            file_pivot,
        )?;
    }
    drop(writer.finish_output()?);
    temp.as_file()
        .sync_all()
        .map_err(|e| format!("Cannot write MDD: {e}"))?;
    temp.persist_noclobber(&path)
        .map_err(|e| format!("Cannot publish {}: {e}", path.display()))?;
    operandi_files::sync_folder(&path);
    Ok(())
}

pub(crate) fn run(
    editor: &mut Editor,
    name: &str,
    args: &Map<String, Value>,
) -> Result<Option<Command>> {
    let item = crate::muscle_commands::id_arg(args, "item")?
        .or(editor.scene.selection.item)
        .ok_or("Select a mesh for MDD")?;
    let path = args
        .get("filename")
        .and_then(Value::as_str)
        .map(Path::new)
        .ok_or("Choose an MDD filename")?;
    match name {
        "operandi.mdd.attach" => {
            attach_with_options(
                editor,
                item,
                path,
                mdd_offset(args)?,
                CacheCoordinates::from_args(args)?,
            )?;
        }
        "operandi.mdd.relink" => {
            let replace = args
                .get("replace")
                .filter(|v| !v.is_null())
                .map(crate::command_exec::boolean)
                .transpose()?
                .unwrap_or_default();
            relink(editor, item, path, replace)?;
        }
        "operandi.mdd.export" => {
            let time = editor.scene.time;
            let frame = |key: &str, default: Tick| {
                args.get(key)
                    .filter(|v| !v.is_null())
                    .map(|v| {
                        v.as_i64()
                            .ok_or_else(|| format!("{key} must be a frame number"))
                    })
                    .unwrap_or_else(|| Ok(time.rate.frame_at(default)))
            };
            export_with_coordinates(
                editor,
                item,
                frame("first", time.start)?,
                frame("last", time.end)?,
                path,
                CacheCoordinates::from_args(args)?,
            )?;
        }
        _ => return Err(format!("Unknown MDD command {name}")),
    }
    Ok(None)
}

#[cfg(test)]
#[path = "meshop_mdd_tests.rs"]
mod tests;
