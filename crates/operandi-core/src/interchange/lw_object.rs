//! Selective transfer between two complete, saved LWO3 objects. The
//! destination owns the chunk stream. Never rebuild unrelated mesh data,
//! object metadata, scene dependencies or plug-in records from a preview.
use super::lw_link::digest;
use crate::Result;
use std::collections::{BTreeMap, BTreeSet};

mod materials;
#[cfg(test)]
mod tests;

const INVALID: &str = "Invalid or unsupported linked LWO3 object";
const CHANNELS: [&str; 5] = ["geometry", "uv", "weights", "morphs", "materials"];
type Id = [u8; 4];
type Hashes = BTreeMap<String, String>;

#[derive(Clone, Copy)]
struct Chunk<'a> {
    id: Id,
    raw: &'a [u8],
    data: &'a [u8],
}

fn take<'a>(src: &mut &'a [u8], n: usize) -> Result<&'a [u8]> {
    let (a, b) = src.split_at_checked(n).ok_or(INVALID)?;
    *src = b;
    Ok(a)
}

fn word(src: &mut &[u8]) -> Result<u16> {
    Ok(u16::from_be_bytes(
        take(src, 2)?.try_into().map_err(|_| INVALID)?,
    ))
}

fn vx(src: &mut &[u8]) -> Result<u32> {
    let a = word(src)? as u32;
    if a < 0xff00 {
        Ok(a)
    } else {
        Ok(((a & 255) << 16) | word(src)? as u32)
    }
}

fn string<'a>(src: &mut &'a [u8]) -> Result<&'a [u8]> {
    let len = src.iter().position(|&b| b == 0).ok_or(INVALID)?;
    Ok(&take(src, (len + 1).next_multiple_of(2))?[..len])
}

fn read(mut src: &[u8]) -> Result<Vec<Chunk<'_>>> {
    let mut out = Vec::new();
    while !src.is_empty() {
        let start = src;
        let id = take(&mut src, 4)?.try_into().map_err(|_| INVALID)?;
        let len = u32::from_be_bytes(take(&mut src, 4)?.try_into().map_err(|_| INVALID)?) as usize;
        let data = take(&mut src, len)?;
        take(&mut src, len % 2)?;
        out.push(Chunk {
            id,
            raw: &start[..start.len() - src.len()],
            data,
        });
    }
    Ok(out)
}

fn form(id: &Id, body: &[u8]) -> Result<Vec<u8>> {
    let len =
        u32::try_from(body.len() + 4).map_err(|_| "Linked LWO3 exceeds the FORM length limit")?;
    let mut out = b"FORM".to_vec();
    out.extend(len.to_be_bytes());
    out.extend(id);
    out.extend(body);
    if len % 2 == 1 {
        out.push(0);
    }
    Ok(out)
}

// Length-prefix variable fields before fingerprinting. Include empty maps
// and holes, and never fold point order or polygon winding away.
fn put(out: &mut Vec<u8>, data: &[u8]) {
    out.extend((data.len() as u64).to_be_bytes());
    out.extend(data);
}

fn values(data: &[u8]) -> Result<Vec<u8>> {
    let (words, tail) = data.as_chunks::<4>();
    if !tail.is_empty() {
        return Err(INVALID.into());
    }
    let mut out = Vec::with_capacity(data.len());
    for word in words {
        let f = f32::from_be_bytes(*word);
        if !f.is_finite() {
            return Err(INVALID.into());
        }
        out.extend(if f == 0. { [0; 4] } else { *word });
    }
    Ok(out)
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Slot {
    layer: u16,
    // VMAD indices are relative to one POLS chunk.
    polygons: Option<usize>,
    channel: &'static str,
}

type MapKey<'a> = (u16, Id, &'a [u8]);
type Entries = BTreeMap<(u32, Option<usize>, u32), Vec<u8>>;

struct Part<'a> {
    raw: &'a [u8],
    map: Option<MapKey<'a>>,
    attributes: Option<&'a [u8]>,
}

#[derive(Default)]
struct Object<'a> {
    chunks: Vec<Chunk<'a>>,
    slots: BTreeMap<usize, Slot>,
    replacements: BTreeMap<Slot, Vec<Part<'a>>>,
    maps: BTreeMap<MapKey<'a>, Entries>,
    surfaces: materials::Surfaces<'a>,
    hashes: Hashes,
}

#[derive(Default)]
struct Layer {
    id: u16,
    points: Option<usize>,
    bbox: bool,
    polygons: Vec<Vec<Vec<u32>>>,
    tags: BTreeMap<(usize, u32), usize>,
}

impl Layer {
    fn faces(&mut self, mut data: &[u8]) -> Result<()> {
        let count = self.points.ok_or(INVALID)?;
        if !matches!(take(&mut data, 4)?, b"FACE" | b"PTCH" | b"SUBD") {
            return Err(INVALID.into());
        }
        let mut faces = Vec::new();
        while !data.is_empty() {
            let n = word(&mut data)? & 0x03ff;
            if n < 3 {
                return Err(INVALID.into());
            }
            let mut face = Vec::with_capacity(n as usize);
            let mut unique = BTreeSet::new();
            for _ in 0..n {
                let p = vx(&mut data)?;
                if p as usize >= count || !unique.insert(p) {
                    return Err(INVALID.into());
                }
                face.push(p);
            }
            faces.push(face);
        }
        self.polygons.push(faces);
        Ok(())
    }

    fn tag(&mut self, mut data: &[u8]) -> Result<()> {
        if take(&mut data, 4)? != b"SURF" {
            return Ok(());
        }
        let faces = self.polygons.last().ok_or(INVALID)?;
        while !data.is_empty() {
            let poly = vx(&mut data)?;
            let id = word(&mut data)? as usize;
            if poly as usize >= faces.len()
                || self.tags.insert((self.polygons.len(), poly), id).is_some()
            {
                return Err(INVALID.into());
            }
        }
        Ok(())
    }
}

fn map_type(id: &[u8]) -> Option<(&'static str, u16)> {
    match id {
        b"TXUV" => Some(("uv", 2)),
        b"WGHT" => Some(("weights", 1)),
        b"MORF" | b"SPOT" => Some(("morphs", 3)),
        _ => None,
    }
}

impl<'a> Object<'a> {
    fn map(&mut self, layer: &Layer, index: usize, c: Chunk<'a>) -> Result<()> {
        let mut data = c.data;
        let kind = take(&mut data, 4)?;
        let Some((channel, dim)) = map_type(kind) else {
            return Ok(());
        };
        if word(&mut data)? != dim {
            return Err(INVALID.into());
        }
        let name = string(&mut data)?;
        if name.is_empty() {
            return Err(INVALID.into());
        }
        let count = layer.points.ok_or(INVALID)?;
        let corner = &c.id == b"VMAD";
        if corner && channel != "uv" {
            return Err("Per-corner weights and morphs cannot be linked safely".into());
        }
        let group = corner.then_some(layer.polygons.len());
        let slot = Slot {
            layer: layer.id,
            polygons: group,
            channel,
        };
        let key = (layer.id, kind.try_into().map_err(|_| INVALID)?, name);
        let entries = self.maps.entry(key).or_default();
        while !data.is_empty() {
            let p = vx(&mut data)?;
            if p as usize >= count {
                return Err(INVALID.into());
            }
            let face = if corner {
                let f = vx(&mut data)?;
                if !layer
                    .polygons
                    .last()
                    .and_then(|v| v.get(f as usize))
                    .is_some_and(|v| v.contains(&p))
                {
                    return Err(INVALID.into());
                }
                f
            } else {
                0
            };
            let bytes = values(take(&mut data, 4 * dim as usize)?)?;
            if entries.insert((p, group, face), bytes).is_some() {
                return Err(INVALID.into());
            }
        }
        self.record(index, slot, Some(key));
        Ok(())
    }

    fn record(&mut self, index: usize, slot: Slot, map: Option<MapKey<'a>>) {
        self.slots.insert(index, slot);
        let attributes = if map.is_some() && index > 0 && &self.chunks[index - 1].id == b"VMPA" {
            self.slots.insert(index - 1, slot);
            Some(self.chunks[index - 1].raw)
        } else {
            None
        };
        self.replacements.entry(slot).or_default().push(Part {
            raw: self.chunks[index].raw,
            map,
            attributes,
        });
    }

    fn parse(bytes: &'a [u8]) -> Result<Self> {
        let [outer] = read(bytes)?[..] else {
            return Err(INVALID.into());
        };
        if &outer.id != b"FORM" {
            return Err(INVALID.into());
        }
        let body = outer.data.strip_prefix(b"LWO3").ok_or(INVALID)?;
        let mut obj = Object {
            chunks: read(body)?,
            ..Default::default()
        };
        let mut tags = Vec::new();
        let mut layers = BTreeMap::new();
        let mut active = None;
        let mut positions = Vec::new();
        let mut topology = Vec::new();
        for i in 0..obj.chunks.len() {
            let c = obj.chunks[i];
            let mut data = c.data;
            match &c.id {
                b"TAGS" => {
                    while !data.is_empty() {
                        tags.push(string(&mut data)?);
                    }
                }
                b"LAYR" => {
                    let id = word(&mut data)?;
                    word(&mut data)?;
                    topology.extend(b"LAYR");
                    topology.extend(id.to_be_bytes());
                    topology.extend(values(take(&mut data, 12)?)?);
                    string(&mut data)?;
                    if !matches!(data.len(), 0 | 2) {
                        return Err(INVALID.into());
                    }
                    if layers
                        .insert(
                            id,
                            Layer {
                                id,
                                ..Default::default()
                            },
                        )
                        .is_some()
                    {
                        return Err(INVALID.into());
                    }
                    active = Some(id);
                }
                b"FORM" => obj.surfaces.add(i, c)?,
                b"PNTS" | b"BBOX" | b"POLS" | b"VMAP" | b"VMAD" | b"PTAG" => {
                    let layer = layers.get_mut(&active.ok_or(INVALID)?).ok_or(INVALID)?;
                    let slot = Slot {
                        layer: layer.id,
                        polygons: None,
                        channel: "geometry",
                    };
                    match &c.id {
                        b"PNTS" => {
                            if !data.len().is_multiple_of(12)
                                || layer.points.replace(data.len() / 12).is_some()
                            {
                                return Err(INVALID.into());
                            }
                            topology.extend((data.len() as u64).to_be_bytes());
                            put(&mut positions, &values(data)?);
                            obj.record(i, slot, None);
                        }
                        b"BBOX" => {
                            if data.len() != 24 || layer.bbox || layer.points.is_none() {
                                return Err(INVALID.into());
                            }
                            values(data)?;
                            layer.bbox = true;
                            obj.record(i, slot, None);
                        }
                        b"POLS" => {
                            layer.faces(data)?;
                            topology.extend(b"POLS");
                            put(&mut topology, data);
                        }
                        b"PTAG" => layer.tag(data)?,
                        _ => obj.map(layer, i, c)?,
                    }
                }
                _ => {}
            }
        }
        if layers.is_empty()
            || layers
                .values()
                .all(|l| l.polygons.iter().all(Vec::is_empty))
        {
            return Err(INVALID.into());
        }
        for layer in layers.values() {
            layer.points.ok_or(INVALID)?;
            for ((group, poly), id) in &layer.tags {
                topology.extend(b"PTAG");
                topology.extend(layer.id.to_be_bytes());
                topology.extend((*group as u64).to_be_bytes());
                topology.extend(poly.to_be_bytes());
                let name = *tags.get(*id).ok_or(INVALID)?;
                put(&mut topology, name);
                obj.surfaces.used.insert(name);
            }
        }
        obj.hashes.insert("topology".into(), digest(&topology));
        obj.hashes.insert("geometry".into(), digest(&positions));
        obj.hashes
            .insert("materials".into(), obj.surfaces.fingerprint()?);
        for channel in ["uv", "weights", "morphs"] {
            obj.hashes.insert(channel.into(), obj.map_hash(channel));
        }
        Ok(obj)
    }

    fn map_hash(&self, channel: &str) -> String {
        let mut bytes = Vec::new();
        for ((layer, kind, name), entries) in &self.maps {
            if map_type(kind).is_none_or(|(ch, _)| ch != channel) {
                continue;
            }
            bytes.extend(layer.to_be_bytes());
            bytes.extend(kind);
            put(&mut bytes, name);
            bytes.extend((entries.len() as u64).to_be_bytes());
            for ((point, group, poly), value) in entries {
                bytes.extend(point.to_be_bytes());
                bytes.extend((group.unwrap_or(0) as u64).to_be_bytes());
                bytes.extend(poly.to_be_bytes());
                bytes.extend(value);
            }
        }
        digest(&bytes)
    }
}

pub(super) fn inspect(data: &[u8]) -> Result<Hashes> {
    Ok(Object::parse(data)?.hashes)
}

pub(super) fn merge(base: &[u8], incoming: &[u8], channels: &[String]) -> Result<Vec<u8>> {
    let old = Object::parse(base)?;
    let new = Object::parse(incoming)?;
    if old.hashes["topology"] != new.hashes["topology"] {
        return Err(
            "Linked topology, layer pivots, point order or surface assignments changed".into(),
        );
    }
    let mut selected = BTreeSet::new();
    for channel in channels {
        let ch = channel.as_str();
        let Some(&ch) = CHANNELS.iter().find(|&&label| label == ch) else {
            return Err(format!("Unknown object channel '{ch}'"));
        };
        if old.hashes[ch] == new.hashes[ch] {
            continue;
        }
        let relevant =
            |(_, kind, _): &&(u16, Id, &[u8])| map_type(kind).is_some_and(|(name, _)| name == ch);
        if !old
            .maps
            .keys()
            .filter(relevant)
            .eq(new.maps.keys().filter(relevant))
        {
            return Err(format!(
                "Linked {ch} map names or types changed. Reconnect to change dependencies"
            ));
        }
        selected.insert(ch);
    }
    if selected.is_empty() {
        return Ok(base.to_vec());
    }
    let mut changed = BTreeMap::new();
    if selected.contains("materials") {
        let uv = |(_, kind, _): &&MapKey<'_>| kind == b"TXUV";
        if !old.maps.keys().filter(uv).eq(new.maps.keys().filter(uv)) {
            return Err("Linked material UV sets changed".into());
        }
        changed = old.surfaces.update(&new.surfaces)?;
    }
    let mut body = Vec::new();
    let mut layer = 0;
    let mut polys = 0;
    for (i, c) in old.chunks.iter().enumerate() {
        if let Some(bytes) = changed.get(&i) {
            body.extend_from_slice(bytes);
            continue;
        }
        if &c.id == b"LAYR" {
            layer = word(&mut &c.data[..])?;
            polys = 0;
        }
        if let Some(slot) = old.slots.get(&i).filter(|s| selected.contains(s.channel)) {
            if &c.id == b"PNTS" {
                append(&mut body, &old, &new, *slot)?;
            }
        } else {
            body.extend(c.raw);
        }
        // A seam can appear or disappear. Insert records in their owning
        // block even when the destination had no overrides in that block.
        if matches!(&c.id, b"PNTS" | b"POLS") {
            let polygons = if &c.id == b"POLS" {
                polys += 1;
                Some(polys)
            } else {
                None
            };
            for &channel in &selected {
                if matches!(channel, "uv" | "weights" | "morphs") {
                    append(
                        &mut body,
                        &old,
                        &new,
                        Slot {
                            layer,
                            polygons,
                            channel,
                        },
                    )?;
                }
            }
        }
    }
    let out = form(b"LWO3", &body)?;
    let check = inspect(&out)?;
    for (key, value) in &check {
        let expected = if selected.contains(key.as_str()) {
            &new.hashes
        } else {
            &old.hashes
        };
        if value != &expected[key] {
            return Err(format!("Linked {key} verification failed"));
        }
    }
    Ok(out)
}

fn append(body: &mut Vec<u8>, old: &Object<'_>, new: &Object<'_>, slot: Slot) -> Result<()> {
    let Some(parts) = new.replacements.get(&slot) else {
        return Ok(());
    };
    // Modeler writes VMPA before a map. Operandi only edits the values and
    // may export maps in a different order. Match within this layer and
    // polygon block so a corner record cannot inherit point attributes.
    let mut saved = BTreeMap::new();
    for part in old.replacements.get(&slot).into_iter().flatten() {
        if let Some(key) = part.map
            && let Some(previous) = saved.insert(key, part.attributes)
            && previous != part.attributes
        {
            return Err("Conflicting attributes on a split LightWave map".into());
        }
    }
    for part in parts {
        let attributes = part
            .map
            .and_then(|key| saved.get(&key))
            .copied()
            .unwrap_or(part.attributes);
        if let Some(raw) = attributes {
            body.extend_from_slice(raw);
        }
        body.extend_from_slice(part.raw);
    }
    Ok(())
}
