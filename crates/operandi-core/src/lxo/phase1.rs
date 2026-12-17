//! LXO import, phase 1 (spec `lxo-import-phase1-2026-11-05`): the modelling
//! content of a Modo scene file. Mesh items and names, points, polygons and
//! polygon types, material and part tags, UV maps, subdivision edge
//! weights, item transforms, parenting and visibility; locators, group
//! locators and mesh instances with them (LXO-AN-Q01..Q03). The scene also
//! carries cameras, lights, animation, rigging and static surface materials.
//!
//! Points are stored left-handed: Modo's coordinates negate Z. Polygon
//! corners are stored the other way round: Modo's order keeps the first
//! corner and reverses the rest. Item transform values are stored as Modo
//! shows them.
//!
//! Provisional readings (spec open questions): rotation and scale are used
//! as stored (Q-LX-01); polygon types other than FACE, SUBD and PSUB are
//! skipped and counted (Q-LX-02); several POLS chunks append, with PTAG and
//! VMAD indices relative to the latest (Q-LX-03); points are absolute, so
//! the layer's pivot is kept as a note only (Q-LX-04, answered 2026-11-15);
//! PART tags become polygon parts
//! (Q-LX-05); `visible` values other than `default` and `off` import as
//! visible and are reported (Q-LX-06).
use super::wire::{Chunk, Reader};
use super::{Candidate, Control, Error, MAX_LAYER_SETTINGS_BYTES, Report, Result};
use crate::scene_items::transform_stack::{StackKind, TransformStack};
use crate::statistics::MapKind;
use crate::{
    Face,
    Mesh,
    MeshCrease,
    PolygonRepresentation,
    Scene,
    // Items are built here as their data and pushed as that
    // (`StampedItems::push` takes either).
    scene::{ItemData as Item, Transform},
};
use glam::{DVec2, DVec3};
use std::collections::{BTreeMap, BTreeSet};

fn err(category: &'static str, detail: &str) -> Error {
    Error::new(category, 0, detail)
}

#[derive(Clone, Debug)]
pub(super) enum Value {
    Number(f64),
    Text(String),
}

#[derive(Clone, Default)]
pub(super) struct RawItem {
    pub(super) id: u32,
    /// Its place among the file's ITEM chunks (channel sets keep file
    /// order, LCS-02).
    pub(super) order: usize,
    pub(super) kind: String,
    pub(super) name: String,
    pub(super) visible_name: Option<String>,
    pub(super) channels: BTreeMap<String, Value>,
    /// (graph, target reference, ordinal)
    pub(super) links: Vec<(String, u32, u32)>,
    /// User channels (`UCHN`, LXA-100), in file order.
    pub(super) user: Vec<super::user_channels::UserDef>,
    /// Gradient channels (`GRAD`): channel name → envelope (LXA-33/110).
    pub(super) grads: BTreeMap<String, u32>,
    /// Item tags (`ITAG`): tag id → text (schematic places, SC-90).
    pub(super) tags: BTreeMap<String, String>,
}

impl RawItem {
    /// The name shown for the item: its own, else its display name.
    pub(super) fn label(&self) -> String {
        if self.name.is_empty() {
            self.visible_name.clone().unwrap_or_default()
        } else {
            self.name.clone()
        }
    }
    /// The first item its `graph` link points at.
    pub(super) fn link(&self, graph: &str) -> Option<u32> {
        self.links
            .iter()
            .find(|(g, _, _)| g == graph)
            .map(|(_, t, _)| *t)
    }
}

/// A channel link (`CLNK`, LXA-70), stored on the driving item: the
/// driving item and channel, the driven item and channel, and the two
/// order indices.
#[derive(Clone, Debug)]
pub(super) struct ChannelLink {
    pub(super) graph: String,
    pub(super) from: u32,
    pub(super) from_channel: String,
    pub(super) to: u32,
    pub(super) to_channel: String,
    /// The first order index when the record has one: a channel set
    /// member's position in its set (LCS-05).
    pub(super) order: Option<u32>,
}

/// Everything besides geometry that the animation and rig import read.
#[derive(Default)]
pub(super) struct Extras {
    pub(super) envelopes: BTreeMap<u32, super::envelope::Envelope>,
    pub(super) actions: super::actions::Actions,
    pub(super) clinks: Vec<ChannelLink>,
    /// Text records that weren't UTF-8 (read as Windows-1252).
    pub(super) not_utf8: usize,
}

#[derive(Default)]
struct Layer {
    item: Option<u32>,
    name: String,
    pivot: DVec3,
    points: Vec<DVec3>,
    faces: Vec<Face>,
    representations: Vec<PolygonRepresentation>,
    /// Global polygon index of each polygon of the latest POLS chunk
    /// (`None` for a skipped polygon type).
    latest: Vec<Option<usize>>,
    /// Per map name: point values (VMAP) and (point, polygon) values (VMAD).
    point_uvs: BTreeMap<String, BTreeMap<u32, DVec2>>,
    corner_uvs: BTreeMap<String, BTreeMap<(u32, usize), DVec2>>,
    creases: BTreeMap<(u32, u32), f64>,
    /// Weight maps (`VMAP WGHT`, LXA-62) and morph maps (`VMAP MORF`,
    /// LXA-90, offsets with Z negated like the points).
    weights: BTreeMap<String, BTreeMap<u32, f64>>,
    morphs: BTreeMap<String, BTreeMap<u32, DVec3>>,
    /// Every read map in file order, which the mesh keeps (VMO-02).
    map_order: Vec<(MapKind, String)>,
}

/// A channel value: the type's low 4 bits give the kind (1 integer, 2
/// float, 3 string); the high bits are ignored.
pub(super) fn value(r: &mut Reader<'_>, kind: u16, c: &mut Control<'_>) -> Result<Option<Value>> {
    Ok(match kind & 0xf {
        1 => Some(Value::Number(r.u32()? as i32 as f64)),
        2 => Some(Value::Number(r.f32()?)),
        3 => Some(Value::Text(r.text(c)?.0)),
        _ => None,
    })
}

/// Reads one Modo scene file (any `VRSN` but the Modo 8–10 formats, which
/// `decode`/`convert` read).
/// `preset`: the file is a mesh preset (`LXPM`), whose layers may have no
/// mesh item; each such layer then imports as a mesh of its own.
pub(super) fn read(
    chunks: &[Chunk<'_>],
    c: &mut Control<'_>,
    preset: bool,
    bytes: &[u8],
) -> Result<Candidate> {
    let (layers, mut items, mut extras, mut report) = gather(chunks, c)?;
    // ACS3 rigs are rebuilt as Auto Rigs, not copied (spec lxo-acs3-rigs).
    let acs3 = super::acs3_import::plan(bytes, &mut items, &mut report, false);
    let shaders = if preset {
        None
    } else {
        super::shading_import::build(&items, &mut report, c)?
    };
    // Render passes are planned while the file's items are at hand (the
    // scene conversion consumes them) and added once the scene exists.
    let passes = super::render_pass_import::plan(&items, &mut extras, shaders.as_ref(), c)?;
    let frame = super::render_settings_import::frame(&items);
    // The Render item, kept for its Settings and GI rows (the scene
    // conversion consumes `items`).
    let render_items: BTreeMap<u32, RawItem> = items
        .iter()
        .filter(|(_, i)| i.kind == "polyRender")
        .map(|(k, i)| (*k, i.clone()))
        .collect();
    let mut candidate = scene(layers, items, extras, report, c, preset)?;
    if !preset {
        // RI-05: a scene made from a file starts from the new-scene
        // render settings; the file's own rows then go on top.
        candidate.scene.use_new_scene_render_settings();
        let render = &mut candidate.scene.render;
        if let Some(frame) = frame {
            render.frame = frame;
        }
        let notes = super::render_settings_import::settings(&render_items, render);
        candidate.report.notes.extend(notes);
    }
    if let Some(shaders) = shaders {
        // The tree was validated separately. Item masks name the same
        // mesh IDs as the scene conversion above.
        candidate.scene.shader_tree = shaders.tree;
    }
    super::render_pass_import::apply(&mut candidate.scene, passes, &mut candidate.report);
    super::acs3_import::rebuild(&mut candidate, acs3);
    Ok(candidate)
}

/// Every keyed channel's curve as the file holds it, by item label and
/// Modo channel name (transform keys under the item they move), whether
/// or not Operandi has the channel. For tests and diagnostics.
pub(super) fn keyed_curves(
    chunks: &[Chunk<'_>],
    c: &mut Control<'_>,
) -> Result<Vec<(String, String, crate::anim_curve::Curve)>> {
    let (_, items, extras, _) = gather(chunks, c)?;
    let fps = items
        .values()
        .find(|i| i.kind == "scene")
        .and_then(|s| {
            number(s, "fps").or_else(|| {
                extras
                    .actions
                    .setup
                    .records
                    .get(&s.id)
                    .and_then(|m| m.get("fps"))
                    .and_then(|r| match r.value {
                        Some(Value::Number(n)) => Some(n),
                        _ => None,
                    })
            })
        })
        .unwrap_or(24.);
    let rate = crate::time_tick::FrameRate::from_f64(fps);
    let mut out = Vec::new();
    for (id, records) in &extras.actions.scene.records {
        for (channel, r) in records {
            let Some(env) = r.envelope.and_then(|e| extras.envelopes.get(&e)) else {
                continue;
            };
            let Some(item) = items.get(id) else {
                continue;
            };
            let owner = match item.kind.as_str() {
                "translation" | "rotation" | "scale" => item
                    .link("xfrmCore")
                    .and_then(|o| items.get(&o))
                    .unwrap_or(item),
                _ => item,
            };
            let interpolation = super::envelope::Interpolation::of_type(r.ty);
            let (curve, _) = super::envelope::to_curve(env, interpolation, rate);
            out.push((owner.label(), channel.clone(), curve));
        }
    }
    Ok(out)
}

type Gathered = (Vec<Layer>, BTreeMap<u32, RawItem>, Extras, Report);

/// One `ITEM` chunk, header (type, name, reference ID) and sub-chunks,
/// as a [`RawItem`]; channel links go to `extras.clinks`.
/// Split out of [`gather`] with no change in behaviour (split when
/// touched, 2026-12-05).
fn read_item(
    r: &mut Reader<'_>,
    names: &[String],
    extras: &mut Extras,
    skipped_records: &mut BTreeMap<String, usize>,
    c: &mut Control<'_>,
) -> Result<RawItem> {
    let kind = r.string(c)?;
    let name = r.string(c)?;
    let id = r.u32()?;
    let mut item = RawItem {
        id,
        kind,
        name,
        ..Default::default()
    };
    for sub in r.chunks(true, c)? {
        let mut s = Reader::new(sub.data, sub.offset);
        match &sub.id {
            b"VNAM" => item.visible_name = Some(s.string(c)?),
            b"UCHN" => item.user.push(super::user_channels::read(&mut s, c)?),
            b"GRAD" => {
                let (name, _) = s.text(c)?;
                let env = s.vx()?;
                item.grads.insert(name, env);
            }
            b"ITAG" => {
                let tag = s.id()?;
                let (value, odd) = s.text(c)?;
                extras.not_utf8 += usize::from(odd);
                item.tags
                    .insert(String::from_utf8_lossy(&tag).into_owned(), value);
            }
            b"LINK" => {
                let graph = s.string(c)?;
                let target = s.u32()?;
                let ordinal = s.u32()?;
                item.links.push((graph, target, ordinal));
            }
            b"CLNK" => {
                let (graph, a) = s.text(c)?;
                let (from_channel, b) = s.text(c)?;
                let to = s.u32()?;
                let (to_channel, d) = s.text(c)?;
                let order = if s.done() { None } else { s.u32().ok() };
                extras.not_utf8 += usize::from(a || b || d);
                extras.clinks.push(ChannelLink {
                    graph,
                    from: id,
                    from_channel,
                    to,
                    to_channel,
                    order,
                });
            }
            b"CHAN" => {
                let index = s.vx()? as usize;
                let kind = s.u16()?;
                if let (Some(name), Some(v)) = (names.get(index), value(&mut s, kind, c)?) {
                    item.channels.insert(name.clone(), v);
                }
            }
            // A string channel (an expression, a weight
            // map's name): its name, then its text.
            b"CHNS" => {
                let (name, a) = s.text(c)?;
                let (text, b) = s.text(c)?;
                extras.not_utf8 += usize::from(a || b);
                item.channels.insert(name, Value::Text(text));
            }
            b"CHNV" => {
                let base = s.string(c)?;
                let kind = s.u16()?;
                let n = s.u16()?;
                for _ in 0..n {
                    let component = s.string(c)?;
                    let Some(v) = value(&mut s, kind, c)? else {
                        break;
                    };
                    item.channels.insert(format!("{base}.{component}"), v);
                }
            }
            // Display, rig and package records don't change
            // geometry or placement.
            other => {
                *skipped_records
                    .entry(format!("ITEM.{}", String::from_utf8_lossy(other)))
                    .or_default() += 1;
            }
        }
    }
    Ok(item)
}

/// Reads the chunks into layers, items and the animation and rig records.
fn gather(chunks: &[Chunk<'_>], c: &mut Control<'_>) -> Result<Gathered> {
    let mut report = Report::default();
    let mut names: Vec<String> = Vec::new();
    let mut tags: Vec<String> = Vec::new();
    let mut layers: Vec<Layer> = Vec::new();
    let mut items: BTreeMap<u32, RawItem> = BTreeMap::new();
    let mut extras = Extras::default();
    let mut skipped_chunks: BTreeMap<String, usize> = BTreeMap::new();
    let mut skipped_types = 0usize;
    // Records inside chunks that are read but not used (item records,
    // polygon tag and map types), by name.
    let mut skipped_records: BTreeMap<String, usize> = BTreeMap::new();
    for ch in chunks {
        c.check("reading chunks")?;
        let mut r = Reader::new(ch.data, ch.offset);
        match &ch.id {
            b"VRSN" => {
                let (a, b) = (r.u32()?, r.u32()?);
                let text = r.string(c).unwrap_or_default();
                if report.producer.is_empty() {
                    report.producer = format!("{text} (LXO format {a}.{b})");
                }
            }
            b"APPV" => {
                // Information only: the saving application's version.
                for _ in 0..4 {
                    r.u32()?;
                }
                if let Ok(text) = r.string(c) {
                    report.producer = text;
                }
            }
            b"ENCO" => {
                if r.u32()? != 2 {
                    return Err(r.error("unsupported_encoding", "Only UTF-8 (ENCO 2) is read"));
                }
            }
            b"TAGS" => {
                while !r.done() {
                    c.record(true)?;
                    tags.push(r.string(c)?);
                }
            }
            b"CHNM" => {
                let n = r.u32()? as usize;
                if n > r.data.len() / 2 {
                    return Err(r.error("resource_limit", "CHNM count exceeds its payload"));
                }
                for _ in 0..n {
                    names.push(r.string(c)?);
                }
            }
            b"LAYR" => {
                if layers.len() >= crate::MAX_SCENE_ITEMS {
                    return Err(r.error("resource_limit", "Mesh layer count"));
                }
                let _index = r.u16()?;
                let _flags = r.u16()?;
                let pivot = DVec3::new(r.f32()?, r.f32()?, r.f32()?);
                let name = r.string(c)?;
                let _legacy_parent = r.u16()?;
                let _subdivision_level = r.f32()?;
                let _curve_angle = r.f32()?;
                // Scale pivot and six unused values.
                r.take(9 * 4)?;
                let item = r.u32()?;
                if r.data.len() - r.pos > MAX_LAYER_SETTINGS_BYTES {
                    report.note_sculpt_layer(&name);
                }
                layers.push(Layer {
                    item: Some(item),
                    name,
                    pivot,
                    ..Default::default()
                });
            }
            b"PNTS" | b"POLS" | b"PTAG" | b"VMAP" | b"VMAD" | b"VMED" => {
                let layer = layers
                    .last_mut()
                    .ok_or_else(|| r.error("missing_geometry_scope", "Geometry before any LAYR"))?;
                note_map_order(ch, layer, c);
                geometry(
                    layer,
                    ch,
                    &tags,
                    &mut skipped_types,
                    &mut skipped_records,
                    c,
                )?;
            }
            b"ITEM" => {
                if items.len() >= 4 * crate::MAX_SCENE_ITEMS {
                    return Err(r.error("resource_limit", "Item count"));
                }
                let mut item = read_item(&mut r, &names, &mut extras, &mut skipped_records, c)?;
                item.order = items.len();
                let id = item.id;
                if items.insert(id, item).is_some() {
                    return Err(
                        r.error("duplicate_item_reference", "Two ITEMs share a reference ID")
                    );
                }
            }
            b"ENVL" => {
                let env = super::envelope::read(ch, c)?;
                extras.envelopes.insert(env.index, env);
            }
            b"ACTN" => {
                extras.not_utf8 += super::actions::read(ch, &names, &mut extras.actions, c)?;
            }
            other => {
                *skipped_chunks
                    .entry(String::from_utf8_lossy(other).into_owned())
                    .or_default() += 1;
            }
        }
    }
    if report.producer.is_empty() {
        report.producer = "Unknown producer".into();
    }
    for (id, n) in &skipped_chunks {
        report
            .omissions
            .insert(format!("{id} chunks (not modelling)"), *n);
    }
    for (id, n) in &skipped_records {
        report
            .omissions
            .insert(format!("{id} records not imported"), *n);
    }
    if extras.not_utf8 > 0 {
        report.notes.push(format!(
            "{} text records weren't UTF-8 and were read as Windows-1252",
            extras.not_utf8
        ));
    }
    if skipped_types > 0 {
        report.omissions.insert(
            "polygons of types other than Face, Subdivs and Catmull-Clark".into(),
            skipped_types,
        );
    }
    Ok((layers, items, extras, report))
}

fn geometry(
    layer: &mut Layer,
    ch: &Chunk<'_>,
    tags: &[String],
    skipped_types: &mut usize,
    skipped_records: &mut BTreeMap<String, usize>,
    c: &mut Control<'_>,
) -> Result<()> {
    let mut skip = |record: String| *skipped_records.entry(record).or_default() += 1;
    let mut r = Reader::new(ch.data, ch.offset);
    let point = |r: &Reader<'_>, layer: &Layer, v: u32| {
        if (v as usize) < layer.points.len() {
            Ok(v)
        } else {
            Err(r.error("invalid_point_index", "A point index is out of range"))
        }
    };
    match &ch.id {
        b"PNTS" => {
            if !ch.data.len().is_multiple_of(12) {
                return Err(r.error("invalid_points", "PNTS size is not a multiple of 12"));
            }
            c.charge(ch.data.len() / 12 * 48)?;
            while !r.done() {
                // Q-LX-04: stored points are absolute; the pivot doesn't
                // move them.
                let p = DVec3::new(r.f32()?, r.f32()?, r.f32()?);
                layer.points.push(DVec3::new(p.x, p.y, -p.z));
            }
        }
        b"POLS" => {
            let kind = r.id()?;
            let representation = match &kind {
                b"FACE" => Some(PolygonRepresentation::Face),
                b"SUBD" => Some(PolygonRepresentation::Subdivs),
                b"PSUB" => Some(PolygonRepresentation::CatmullClark),
                _ => None,
            };
            layer.latest.clear();
            if &kind == b"HCRV" && hermite_curves(&mut r, layer, c)? {
                return Ok(());
            }
            if representation.is_none() {
                // Curves (BCRV, CURV, BEZR), text, bones and other types
                // don't share the face record layout (a B-spline curve
                // stores more after its count), so their records aren't
                // parsed: the whole chunk is skipped and named in the
                // report, and its PTAGs find no polygons.
                skip(format!("POLS.{}", String::from_utf8_lossy(&kind)));
                return Ok(());
            }
            while !r.done() {
                c.check("polygons")?;
                let n = (r.u16()? & 0x3ff) as usize;
                let mut corners = Vec::with_capacity(n);
                for _ in 0..n {
                    let v = r.vx()?;
                    corners.push(point(&r, layer, v)?);
                }
                c.charge(256 + n * 64)?;
                let Some(representation) = representation else {
                    *skipped_types += 1;
                    layer.latest.push(None);
                    continue;
                };
                // Modo's corner order: the first corner, then the rest reversed.
                if corners.len() > 1 {
                    corners[1..].reverse();
                }
                layer.latest.push(Some(layer.faces.len()));
                layer.faces.push(Face {
                    vertices: corners,
                    uv: None,
                    material: "Default".into(),
                    smooth: false,
                    part: None,
                    material_label: None,
                });
                layer.representations.push(representation);
            }
        }
        b"PTAG" => {
            let kind = r.id()?;
            if !matches!(&kind, b"MATR" | b"PART") {
                // Text and smoothing tags etc. aren't imported yet.
                skip(format!("PTAG.{}", String::from_utf8_lossy(&kind)));
                return Ok(());
            }
            while !r.done() {
                let polygon = r.vx()? as usize;
                let tag = r.u16()? as usize;
                let name = tags
                    .get(tag)
                    .ok_or_else(|| r.error("invalid_tag_index", "A tag index is out of range"))?;
                let Some(Some(f)) = layer.latest.get(polygon).copied() else {
                    continue;
                };
                match &kind {
                    b"MATR" => {
                        layer.faces[f].material = name.clone();
                        layer.faces[f].material_label = Some(name.clone());
                    }
                    b"PART" => layer.faces[f].part = Some(name.clone()),
                    _ => {}
                }
            }
        }
        b"VMAP" | b"VMAD" => {
            let kind = r.id()?;
            let dimension = r.u16()? as usize;
            let name = r.string(c)?;
            let uv = &kind == b"TXUV" && dimension == 2;
            let point_map = &ch.id == b"VMAP";
            let weight = point_map && &kind == b"WGHT" && dimension == 1;
            let morph = point_map && &kind == b"MORF" && dimension == 3;
            if weight {
                layer.weights.entry(name.clone()).or_default();
            }
            if morph {
                layer.morphs.entry(name.clone()).or_default();
            }
            if !uv && !weight && !morph {
                skip(format!(
                    "{}.{}",
                    String::from_utf8_lossy(&ch.id),
                    String::from_utf8_lossy(&kind)
                ));
            }
            if uv {
                layer.point_uvs.entry(name.clone()).or_default();
            }
            while !r.done() {
                let v = r.vx()?;
                let v = point(&r, layer, v)?;
                let polygon = if &ch.id == b"VMAD" {
                    Some(r.vx()? as usize)
                } else {
                    None
                };
                let mut values = Vec::with_capacity(dimension);
                for _ in 0..dimension {
                    values.push(r.f32()?);
                }
                if weight {
                    c.charge(48)?;
                    layer.weights.get_mut(&name).unwrap().insert(v, values[0]);
                    continue;
                }
                if morph {
                    c.charge(64)?;
                    layer
                        .morphs
                        .get_mut(&name)
                        .unwrap()
                        .insert(v, DVec3::new(values[0], values[1], -values[2]));
                    continue;
                }
                if !uv {
                    continue;
                }
                let value = DVec2::new(values[0], values[1]);
                match polygon {
                    None => {
                        layer.point_uvs.get_mut(&name).unwrap().insert(v, value);
                    }
                    Some(p) => {
                        if let Some(Some(f)) = layer.latest.get(p).copied() {
                            layer
                                .corner_uvs
                                .entry(name.clone())
                                .or_default()
                                .insert((v, f), value);
                        }
                    }
                }
            }
        }
        b"VMED" => {
            let kind = r.id()?;
            let dimension = r.u16()? as usize;
            let _name = r.string(c)?;
            while !r.done() {
                let a = r.vx()?;
                let a = point(&r, layer, a)?;
                let b = r.vx()?;
                let b = point(&r, layer, b)?;
                let mut values = Vec::with_capacity(dimension);
                for _ in 0..dimension {
                    values.push(r.f32()?);
                }
                if &kind == b"SUBV"
                    && let Some(&w) = values.first()
                {
                    layer.creases.insert((a.min(b), a.max(b)), w);
                }
            }
        }
        _ => {}
    }
    Ok(())
}

/// `HCRV` curves (spec lxo-import-anim-rig LXA-140 fixture): per curve a
/// count, a flags word and that many point indices (provisional reading,
/// LXO-AR-Q06). Imported as open curves; returns false (and reads
/// nothing) when the chunk doesn't fit that layout.
fn hermite_curves(r: &mut Reader<'_>, layer: &mut Layer, c: &mut Control<'_>) -> Result<bool> {
    let start = r.pos;
    let mut curves: Vec<Vec<u32>> = Vec::new();
    let fits = (|| -> Result<bool> {
        while !r.done() {
            let n = (r.u16()? & 0x3ff) as usize;
            let _flags = r.u32()?;
            let mut v = Vec::with_capacity(n);
            for _ in 0..n {
                let i = r.vx()?;
                if i as usize >= layer.points.len() {
                    return Ok(false);
                }
                v.push(i);
            }
            if n >= 2 {
                curves.push(v);
            }
        }
        Ok(true)
    })()
    .unwrap_or(false);
    if !fits {
        r.pos = start;
        return Ok(false);
    }
    for v in curves {
        c.charge(256 + v.len() * 64)?;
        layer.latest.push(Some(layer.faces.len()));
        layer.faces.push(Face {
            vertices: v,
            uv: None,
            material: "Default".into(),
            smooth: false,
            part: None,
            material_label: None,
        });
        layer.representations.push(PolygonRepresentation::Polyline {
            closed: false,
            curve: crate::curves::CurveKind::Curve {
                start_control: false,
                end_control: false,
            },
        });
    }
    Ok(true)
}

pub(super) fn number(item: &RawItem, key: &str) -> Option<f64> {
    match item.channels.get(key) {
        Some(Value::Number(n)) => Some(*n),
        // LXA-101: integer and boolean user channels store their value as
        // text.
        Some(Value::Text(t)) if item.user.iter().any(|u| u.name == key) => t.trim().parse().ok(),
        _ => None,
    }
}

pub(super) fn text<'a>(item: &'a RawItem, key: &str) -> Option<&'a str> {
    match item.channels.get(key) {
        Some(Value::Text(t)) => Some(t),
        _ => None,
    }
}

/// Q-LX-04: the note for a nonzero layer pivot (`convert::layer_pivot_note`).
fn pivot_note(mesh: &str, pivot: DVec3) -> Option<String> {
    super::convert::layer_pivot_note(mesh, pivot.to_array())
}

/// Item kinds imported as scene items. Modo's locators and group
/// locators become Group Locators, Operandi's one transform-only item
/// (provisional, LXO-AN-Q01); a mesh instance becomes a Mesh Instance.
pub(super) fn scene_kind(kind: &str) -> bool {
    matches!(
        kind,
        "mesh" | "locator" | "groupLocator" | "meshInst" | "replicator"
    ) || kind == "camera"
        || super::cameras_lights::light_kind(kind).is_some()
}

/// Resolve particle links against the items actually imported. The point
/// source links to the Replicator, while the Replicator links to its prototype.
fn resolve_replicators(scene: &mut Scene, items: &BTreeMap<u32, RawItem>, report: &mut Report) {
    if !scene.items.iter().any(|i| i.replicator.is_some()) {
        return;
    }
    let mut meshes = BTreeSet::new();
    let mut mesh_parents = BTreeSet::new();
    for item in &scene.items {
        let Some(raw) = item.source_id else { continue };
        if items[&raw].kind == "mesh" || item.instance_of.is_some() {
            meshes.insert(raw);
            mesh_parents.extend(item.parent);
        }
    }
    let mut prototypes = meshes.clone();
    prototypes.extend(scene.items.iter().filter_map(|item| {
        (item.locator == Some(crate::locator::LocatorKind::Group)
            && mesh_parents.contains(&item.id))
        .then_some(item.source_id)
        .flatten()
    }));
    let mut incoming = BTreeMap::<u32, Vec<u32>>::new();
    for (&source, raw) in items {
        for (graph, target, _) in &raw.links {
            if graph == "particle" && items.get(target).is_some_and(|i| i.kind == "replicator") {
                incoming.entry(*target).or_default().push(source);
            }
        }
    }
    for item in &mut scene.items {
        let Some(raw) = item.source_id else { continue };
        let Some(rep) = item.replicator.as_mut() else {
            continue;
        };
        rep.point_source = replicator_endpoint(
            incoming.get(&raw).into_iter().flatten().copied(),
            &meshes,
            "point source",
            report,
        );
        let targets = items[&raw]
            .links
            .iter()
            .filter(|(graph, _, _)| graph == "particle" || graph == "source")
            .map(|(_, target, _)| *target);
        rep.prototype = replicator_endpoint(targets, &prototypes, "prototype", report);
    }
}

/// Multiple distinct usable endpoints are ambiguous. Zero is the native
/// Instancer's unset link, so the user can reconnect an incomplete import.
fn replicator_endpoint(
    links: impl Iterator<Item = u32>,
    eligible: &BTreeSet<u32>,
    role: &str,
    report: &mut Report,
) -> u64 {
    let mut found = None;
    let mut ambiguous = false;
    for id in links {
        if !eligible.contains(&id) {
            report.omit(format!("unsupported Replicator {role} links"));
        } else if found.replace(id).is_some_and(|previous| previous != id) {
            ambiguous = true;
        }
    }
    if ambiguous {
        report.omit(format!("ambiguous Replicator {role}"));
    } else if let Some(id) = found {
        return u64::from(id) + 1;
    } else {
        report.omit(format!("Replicators without a usable {role}"));
    }
    0
}

/// The imported id of the mesh a Mesh Instance shows (its `source` link).
fn instance_source(item: &RawItem, items: &BTreeMap<u32, RawItem>) -> Option<u64> {
    if item.kind != "meshInst" {
        return None;
    }
    item.links
        .iter()
        .find(|(graph, target, _)| {
            graph == "source" && items.get(target).is_some_and(|i| i.kind == "mesh")
        })
        .map(|(_, target, _)| u64::from(*target) + 1)
}

/// An item's transform from its stack of transform items. Each of
/// position, rotation and scale is read from the stack's main ("core")
/// item of that kind; other transforms in the stack (zeroed transforms,
/// shear) are left out, with a note when they aren't identity
/// (provisional, LXO-AN-Q02).
fn item_transform(
    stack: &[(u32, &RawItem)],
    report: &mut Report,
) -> (Transform, Option<TransformStack>) {
    let mut transform = Transform {
        zxy: true,
        order: None,
        ..Default::default()
    };
    // Which transform item stands for each primary (ITS-03), by pointer.
    let mut mains: Vec<*const RawItem> = Vec::new();
    for kind in ["translation", "rotation", "scale"] {
        let all: Vec<&RawItem> = stack
            .iter()
            .map(|(_, t)| *t)
            .filter(|t| t.kind == kind)
            .collect();
        let Some(main) = all
            .iter()
            .find(|t| text(t, "type") == Some("core"))
            .or(all.first())
            .copied()
        else {
            continue;
        };
        let (base, default) = match kind {
            "translation" => ("pos", 0.),
            "rotation" => ("rot", 0.),
            _ => ("scl", 1.),
        };
        let read = |t: &RawItem| {
            DVec3::new(
                number(t, &format!("{base}.X")).unwrap_or(default),
                number(t, &format!("{base}.Y")).unwrap_or(default),
                number(t, &format!("{base}.Z")).unwrap_or(default),
            )
        };
        mains.push(main as *const RawItem);
        for other in all.iter().filter(|t| !std::ptr::eq(**t, main)) {
            // Entries the file adds become stack entries (ITS-61); only
            // zero and pivot ones are still left out with the note.
            if added_entry_type(other) {
                continue;
            }
            if (read(other) - DVec3::splat(default)).abs().max_element() > 1e-9 {
                report.omit(format!("extra {kind} transforms not combined"));
            }
        }
        let v = read(main);
        match base {
            "pos" => transform.translation = v,
            "rot" => {
                transform.rotation = v;
                match text(main, "order").and_then(rotation_order) {
                    Some(order) => transform.set_rotation_order(order),
                    None if text(main, "order").is_some() => {
                        report.omit("unknown rotation orders (read as ZXY)")
                    }
                    None => {}
                }
            }
            _ => transform.scale = v,
        }
    }
    let sheared = stack.iter().any(|(_, t)| {
        t.kind == "shear"
            && ["shearXY", "shearXZ", "shearYZ"]
                .iter()
                .any(|k| number(t, k).is_some_and(|v| v.abs() > 1e-6))
    });
    if sheared {
        report.omit("shear transforms not imported");
    }
    let stack = item_stack(stack, &mains);
    (transform, stack)
}

/// True for a transform item whose `type` word marks an added entry rather
/// (provisional, see `transform_stack_import`).
fn added_entry_type(t: &RawItem) -> bool {
    text(t, "type") == Some(super::transform_stack_import::ADDED_TYPE)
}

/// The item's `TransformStack` when the file adds entries (ITS-61).
fn item_stack(stack: &[(u32, &RawItem)], mains: &[*const RawItem]) -> Option<TransformStack> {
    use super::transform_stack_import::{FileEntry, build};
    let entries: Vec<(FileEntry, bool)> = stack
        .iter()
        .filter_map(|(_, t)| {
            let (kind, base, default) = match t.kind.as_str() {
                "translation" => (StackKind::Position, "pos", 0.),
                "rotation" => (StackKind::Rotation, "rot", 0.),
                "scale" => (StackKind::Scale, "scl", 1.),
                _ => return None,
            };
            let at = |axis: &str| number(t, &format!("{base}.{axis}")).unwrap_or(default);
            let entry = FileEntry {
                kind,
                // Added entries keep their visible name (VNAM), not the empty header name.
                name: t.visible_name.clone().unwrap_or_else(|| t.name.clone()),
                type_word: text(t, "type").map(str::to_string),
                value: DVec3::new(at("X"), at("Y"), at("Z")),
            };
            Some((entry, mains.contains(&(*t as *const RawItem))))
        })
        .collect();
    build(&entries)
}

/// A Modo rotation order word (`zxy`).
fn rotation_order(word: &str) -> Option<crate::scene::RotationOrder> {
    use crate::scene::RotationOrder as R;
    Some(match word {
        "xyz" => R::Xyz,
        "xzy" => R::Xzy,
        "yxz" => R::Yxz,
        "yzx" => R::Yzx,
        "zxy" => R::Zxy,
        "zyx" => R::Zyx,
        _ => return None,
    })
}

/// A plain mesh item `id` named `name`, as a layer without an item
/// imports (the converted items start from it too).
pub(super) fn layer_item(id: u64, name: String, mesh: Mesh) -> Item {
    Item {
        id,
        name,
        source_id: None,
        source_display_name: None,
        subdivision: None,
        backdrop: None,
        camera: None,
        light: None,
        texture: None,
        locator: None,
        environment: None,
        common: Default::default(),
        elements: Default::default(),
        hides_children: false,
        mesh_stack: None,
        kit: None,
        volume: None,
        splats: None,
        instance_of: None,
        replicator: None,
        generator: None,
        push_apart: None,
        falloff: None,
        multires: None,
        usd_origin: None,
        reference: None,
        visible: true,
        parent: None,
        transform_stack: None,
        transform: Transform {
            zxy: true,
            order: None,
            ..Default::default()
        },
        mesh: mesh.into(),
    }
}

type SplitLayers = (BTreeMap<u32, Layer>, Vec<Layer>);

/// Sort layers by their mesh item, keeping unowned layers from presets.
fn split_layers(
    layers: Vec<Layer>,
    items: &BTreeMap<u32, RawItem>,
    report: &mut Report,
    preset: bool,
) -> Result<SplitLayers> {
    let mut loose = Vec::new();
    // Layers by the mesh ITEM that owns them (resolved after the whole file).
    let mut by_item: BTreeMap<u32, Layer> = BTreeMap::new();
    for layer in layers {
        match layer.item {
            Some(id) if items.get(&id).is_some_and(|i| i.kind == "mesh") => {
                if by_item.insert(id, layer).is_some() {
                    return Err(err(
                        "ambiguous_layer_owner",
                        "Two layers name the same mesh ITEM",
                    ));
                }
            }
            _ if preset => loose.push(layer),
            _ => report.omit("mesh layers without a mesh item"),
        }
    }
    Ok((by_item, loose))
}

/// Transform items grouped by the item they move (LINK graph xfrmCore), in stack order.
fn transform_stacks(items: &BTreeMap<u32, RawItem>) -> BTreeMap<u32, Vec<(u32, &RawItem)>> {
    let mut stacks: BTreeMap<u32, Vec<(u32, &RawItem)>> = BTreeMap::new();
    for item in items.values() {
        if !matches!(
            item.kind.as_str(),
            "translation" | "rotation" | "scale" | "shear"
        ) {
            continue;
        }
        for (graph, target, ordinal) in &item.links {
            if graph == "xfrmCore" {
                stacks.entry(*target).or_default().push((*ordinal, item));
            }
        }
    }
    for stack in stacks.values_mut() {
        stack.sort_by_key(|(ordinal, _)| *ordinal);
    }
    stacks
}

/// Add geometry counts and labels for the imported source meshes.
fn report_meshes(scene: &Scene, report: &mut Report) {
    let mut uv = Vec::new();
    let mut materials = BTreeSet::new();
    let mut parts = BTreeSet::new();
    for item in scene
        .items
        .iter()
        .filter(|i| i.is_mesh() && i.instance_of.is_none())
    {
        report.meshes += 1;
        report.points += item.mesh.vertices.len();
        report.polygons += item.mesh.faces.len();
        if !item.visible {
            report.hidden += 1;
        }
        for name in item.mesh.uv_maps.keys() {
            uv.push(format!("{}: {name}", item.name));
        }
        for face in &item.mesh.faces {
            report.corners += face.vertices.len();
            if let Some(m) = &face.material_label {
                materials.insert(m.clone());
            }
            if let Some(p) = &face.part {
                parts.insert(p.clone());
            }
        }
    }
    report.uv_maps = uv;
    report.materials = materials.into_iter().collect();
    report.parts = parts.into_iter().collect();
}

fn scene(
    layers: Vec<Layer>,
    items: BTreeMap<u32, RawItem>,
    extras: Extras,
    mut report: Report,
    c: &mut Control<'_>,
    preset: bool,
) -> Result<Candidate> {
    let (mut by_item, loose) = split_layers(layers, &items, &mut report, preset)?;
    let stacks = transform_stacks(&items);
    super::import_extras::report_skipped(&items, &mut report);
    let mut scene = Scene::default();
    // Joints, IK goals and the skins' weight-map names (LXA-60/61/80).
    let rig_plan = super::rig_import::plan(&items, &extras);
    let imported: Vec<u32> = items
        .iter()
        .filter(|(_, i)| scene_kind(&i.kind))
        .map(|(&id, _)| id)
        .collect();
    let mut locators = 0usize;
    for &id in &imported {
        c.check("scene conversion")?;
        let item = &items[&id];
        let (transform, transform_stack) =
            item_transform(stacks.get(&id).map_or(&[][..], |s| s), &mut report);
        // `allOff` hides the item and everything under it (GV-01).
        let eye = super::import_extras::eye(id, &items, &extras);
        let (visible, hides_children) = match eye {
            None | Some("default") => (true, false),
            Some("off") => (false, false),
            Some("allOff") => (false, true),
            Some(_) => {
                report.omit("visibility values other than default and off (imported visible)");
                (true, false)
            }
        };
        let parent = item
            .links
            .iter()
            .find(|(graph, target, _)| {
                graph == "parent" && items.get(target).is_some_and(|i| scene_kind(&i.kind))
            })
            .map(|(_, target, _)| u64::from(*target) + 1);
        let instance_of = instance_source(item, &items);
        let locator = matches!(item.kind.as_str(), "locator" | "groupLocator").then(|| {
            if rig_plan.joints.contains(&id) {
                crate::locator::LocatorKind::Joint
            } else if rig_plan.goals.contains(&id) {
                crate::locator::LocatorKind::IkGoal
            } else {
                crate::locator::LocatorKind::Group
            }
        });
        locators += usize::from(locator.is_some());
        let layer = by_item.remove(&id).unwrap_or_default();
        let name = if item.name.is_empty() {
            item.visible_name
                .clone()
                .unwrap_or_else(|| layer.name.clone())
        } else {
            item.name.clone()
        };
        let mesh = if item.kind == "mesh" {
            report.notes.extend(pivot_note(&name, layer.pivot));
            let renames = rig_plan.map_names.get(&id);
            let (mesh, notes) = build_mesh(layer, &name, renames)?;
            report.notes.extend(notes);
            mesh
        } else {
            if item.kind == "meshInst" && instance_of.is_none() {
                report.omit("mesh instances without a source mesh (imported empty)");
            }
            Mesh::default()
        };
        let mut out = layer_item(u64::from(id) + 1, name, mesh);
        out.source_id = Some(id);
        out.source_display_name = item.visible_name.clone();
        out.camera = (item.kind == "camera").then(|| super::cameras_lights::camera(item));
        out.light = super::cameras_lights::light(item, &items);
        out.locator = locator;
        out.hides_children = hides_children;
        out.instance_of = instance_of;
        out.replicator = (item.kind == "replicator").then(Default::default);
        out.visible = visible;
        out.parent = parent;
        out.transform = transform;
        out.transform_stack = transform_stack.map(Box::new);
        scene.items.push(out);
    }
    // A mesh preset's layers without an item: meshes in place, named after
    // the layer.
    let first = items.keys().max().map_or(1, |m| u64::from(*m) + 2);
    for (next, layer) in (first..).zip(loose) {
        c.check("scene conversion")?;
        let name = if layer.name.is_empty() {
            "Mesh".to_string()
        } else {
            layer.name.clone()
        };
        report.notes.extend(pivot_note(&name, layer.pivot));
        let (mesh, note) = build_mesh(layer, &name, None)?;
        report.notes.extend(note);
        scene.items.push(layer_item(next, name, mesh));
    }
    let joints = rig_plan.joints.len() + rig_plan.goals.len();
    if locators > joints {
        report.notes.push(format!(
            "{} locators and group locators imported as Group Locators",
            locators - joints
        ));
    }
    scene.sync_instances(None);
    // A parent link to an item that isn't imported (or a cycle) drops the link.
    let ids: BTreeSet<u64> = scene.items.iter().map(|i| i.id).collect();
    for i in 0..scene.items.len() {
        let mut seen = BTreeSet::new();
        let mut at = scene.items[i].parent;
        while let Some(p) = at {
            if !ids.contains(&p) || !seen.insert(p) || p == scene.items[i].id {
                report.omit("parent links that loop or point outside the import");
                scene.items[i].parent = None;
                break;
            }
            at = scene.item(p).and_then(|x| x.parent);
        }
    }
    scene.next_id = scene.items.iter().map(|i| i.id).max().unwrap_or(0) + 1;
    resolve_replicators(&mut scene, &items, &mut report);
    scene.render_camera = super::import_extras::render_camera(&items, &scene);
    // Rig pieces, then keys and the scene's time (they key piece channels
    // too), then what needs the setup pose (spec lxo-import-anim-rig).
    super::user_channels::create(&mut scene, &items, &mut report);
    let pieces = super::rig_import::pieces(&mut scene, &items, &extras, &rig_plan, &mut report)?;
    super::anim_import::apply(&mut scene, &items, &extras, &pieces, &mut report)?;
    super::rig_import::finish(&mut scene, &rig_plan, &mut report);
    super::schematic_import::apply(&mut scene, &items, &pieces, &mut report);
    super::import_extras::keep(&mut scene, &items, &extras);
    let first = scene
        .items
        .iter()
        .find(|i| i.visible)
        .or(scene.items.first())
        .map(|i| i.id);
    scene.select_item(first);
    c.check("candidate validation")?;
    scene.validate_for_import().map_err(|e| match e {
        crate::scene::SceneValidationError::FiniteTransformRange(detail) => {
            err("numeric_range_or_composition_error", &detail)
        }
        crate::scene::SceneValidationError::Other(detail) => err("invalid_candidate", &detail),
    })?;
    report_meshes(&scene, &mut report);
    c.check("native persistence preflight")?;
    crate::persistence::encode(&scene).map_err(|e| err("native_persistence_limit", &e))?;
    c.check("ready to commit")?;
    Ok(Candidate { scene, report })
}

/// Turns polygons of one or two points into open lines (#1145). The file
/// may store them as ordinary polygons, but a polygon needs three points;
/// as lines they keep their points, tags and place in the list (a copied
/// edge pastes the same way, CLP-04). Provisional: no spec covers them.
/// Returns how many were turned.
fn short_polygons_as_lines(faces: &[Face], representations: &mut [PolygonRepresentation]) -> usize {
    /// A polygon needs this many points; fewer make a line.
    const POLYGON_POINTS: usize = 3;
    let mut turned = 0;
    for (face, representation) in faces.iter().zip(representations.iter_mut()) {
        let n = face.vertices.len();
        if (1..POLYGON_POINTS).contains(&n) {
            *representation = PolygonRepresentation::Polyline {
                closed: false,
                curve: crate::CurveKind::Line,
            };
            turned += 1;
        }
    }
    turned
}

/// A UV, weight or morph map chunk's name joins the layer's file order
/// (VMO-02), with the kinds `geometry` reads. `geometry` reads and checks
/// the chunk itself.
fn note_map_order(ch: &Chunk<'_>, layer: &mut Layer, c: &mut Control<'_>) {
    if ch.id != *b"VMAP" && ch.id != *b"VMAD" {
        return;
    }
    let mut r = Reader::new(ch.data, ch.offset);
    let (Ok(kind), Ok(dimension), Ok(name)) = (r.id(), r.u16(), r.string(c)) else {
        return;
    };
    let point_map = ch.id == *b"VMAP";
    let kind = match (&kind, dimension) {
        (b"TXUV", 2) => MapKind::Uv,
        (b"WGHT", 1) if point_map => MapKind::Weight,
        (b"MORF", 3) if point_map => MapKind::Morph,
        _ => return,
    };
    if !layer.map_order.contains(&(kind, name.clone())) {
        layer.map_order.push((kind, name));
    }
}

/// Builds one layer's mesh, with notes on what was dropped or marked.
fn build_mesh(
    mut layer: Layer,
    name: &str,
    renames: Option<&BTreeMap<String, String>>,
) -> Result<(Mesh, Vec<String>)> {
    let lines = short_polygons_as_lines(&layer.faces, &mut layer.representations);
    let mut mesh = Mesh {
        vertices: layer.points,
        faces: layer.faces.into(),
        ..Default::default()
    };
    // Weight maps (a skin's under its joints' names, LXA-61) and morph
    // maps as relative morphs (LXA-90).
    for (map, values) in layer.weights {
        let map = renames.and_then(|r| r.get(&map)).cloned().unwrap_or(map);
        mesh.attributes.point_weights.insert(map, values);
    }
    let file_order: Vec<(MapKind, String)> = (layer.map_order.into_iter())
        .map(|(k, n)| match (k, renames.and_then(|r| r.get(&n))) {
            (MapKind::Weight, Some(to)) => (k, to.clone()),
            _ => (k, n),
        })
        .collect();
    mesh.attributes.relative_morphs = layer.morphs;
    // Every mesh carries a "Texture" UV map, empty when the file has none.
    let mut maps: BTreeSet<String> = layer.point_uvs.keys().cloned().collect();
    maps.extend(layer.corner_uvs.keys().cloned());
    maps.insert("Texture".into());
    for name in maps {
        let points = layer.point_uvs.get(&name);
        let corners = layer.corner_uvs.get(&name);
        let rows = mesh
            .faces
            .iter()
            .enumerate()
            .map(|(f, face)| {
                face.vertices
                    .iter()
                    .map(|&v| {
                        corners
                            .and_then(|m| m.get(&(v, f)))
                            .or_else(|| points.and_then(|m| m.get(&v)))
                            .copied()
                    })
                    .collect()
            })
            .collect();
        mesh.uv_maps.insert(name, rows);
    }
    crate::scene_items::vertex_map_order::record_file_orders(&mut mesh, &file_order);
    if mesh
        .faces
        .iter()
        .zip(&layer.representations)
        .any(|(_, r)| *r != PolygonRepresentation::Face)
    {
        mesh.attributes.representations = layer.representations;
    }
    // Edge weights are kept only on polygon edges. Modo also stores them
    // on edges no polygon has (curve spans, edges of deleted polygons,
    // a point paired with itself); those have nothing to crease.
    let edges: BTreeSet<(u32, u32)> = if layer.creases.is_empty() {
        BTreeSet::new()
    } else {
        mesh.edges().into_iter().collect()
    };
    let mut stray = 0usize;
    mesh.attributes.creases = layer
        .creases
        .into_iter()
        .filter(|&(_, w)| w != 0.)
        .filter(|&(edge, w)| {
            let keep = w.is_finite() && edges.contains(&edge);
            stray += usize::from(!keep);
            keep
        })
        .map(|((a, b), weight)| MeshCrease { a, b, weight })
        .collect();
    // Modo keeps zero-area polygons and non-manifold edges; so does
    // Operandi, marked the way every other importer marks them.
    let mut notes = Vec::new();
    if lines > 0 {
        notes.push(format!(
            "{name}: {lines} polygon(s) with only one or two points imported as lines"
        ));
    }
    if stray > 0 {
        notes.push(format!(
            "{name}: {stray} edge weights on edges no polygon has were not imported"
        ));
    }
    crate::interchange::finish_mesh(&mut mesh, name, &mut notes).map_err(|e| {
        err(
            "invalid_mesh",
            &format!("A mesh could not be imported: {e}"),
        )
    })?;
    Ok((mesh, notes))
}
