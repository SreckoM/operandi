//! The archive is editable scene data. Only copy NODS after validating the
//! complete graph, including disconnected nodes. Never copy the surrounding
//! SURF, which can reference clip IDs and surface plug-ins in a different file.
use super::{
    Blocks, Engine, PART_BYTES, Rd, STANDARD, blocks, channels, chunks, find, nodes, translate,
    wires,
};
use crate::shader_eval::{Context, Principled};
use crate::shader_tree::{NodeKind, TagMask, TagType};
use crate::{Result, Scene};
use std::collections::BTreeSet;

const PREFIX: &str = "LWO3.SURF.v1.";
const UNSUPPORTED: &str = "Unsupported or damaged LWO3 network";
const INVALID: &str = "Incomplete or mismatched LWO3 source";

fn archive(scene: &Scene, name: &str) -> Result<(Vec<u8>, super::ClipColors)> {
    let mut groups = scene.shader_tree.nodes.iter().filter(|n| {
        matches!(&n.kind, NodeKind::Group(g)
            if g.tag_type == TagType::Material && matches!(&g.tag, TagMask::Name(t) if t == name))
    });
    let group = groups.next().ok_or("No matching LWO3 material group")?;
    if groups.next().is_some() || !group.layer.enable || group.parent.is_some() {
        return Err("Ambiguous or inactive LWO3 material group".into());
    }
    let decode = |prefix: &str| -> Result<Vec<u8>> {
        let mut parts = Vec::new();
        for tag in group.extras.tags() {
            if let Some(number) = tag.kind.strip_prefix(prefix) {
                let index = number.parse::<usize>().map_err(|_| INVALID)?;
                parts.push((index, &tag.value));
            }
        }
        if prefix == PREFIX && parts.is_empty() {
            return Err("No archived LWO3 surface".into());
        }
        parts.sort_unstable_by_key(|p| p.0);
        let mut data = Vec::new();
        for (i, (index, value)) in parts.into_iter().enumerate() {
            if index != i || !data.len().is_multiple_of(PART_BYTES) || value.is_empty() {
                return Err(INVALID.into());
            }
            data.extend(STANDARD.decode(value).map_err(|_| INVALID)?);
        }
        Ok(data)
    };
    let data = decode(PREFIX)?;
    let extra = decode("LWO3.CLIP.v1.")?;
    let colors = if extra.is_empty() {
        super::ClipColors::new()
    } else {
        serde_json::from_slice(&extra).map_err(|_| INVALID)?
    };
    let fields = blocks(&data)?;
    let mut header = Rd::new(find(&fields, b"    ").ok_or(INVALID)?);
    if header.s0()? != name || !header.s0()?.is_empty() || !header.done() {
        return Err(INVALID.into());
    }
    Ok((data, colors))
}

pub(in crate::interchange) fn original_graph(
    scene: &Scene,
    name: &str,
    current: &Principled,
    maps: &[crate::interchange::lwo_write::image::Route],
) -> Result<(Vec<u8>, String)> {
    let (data, colors) = archive(scene, name)?;
    let fields = blocks(&data)?;
    let graph = find(&fields, b"NODS").ok_or(UNSUPPORTED)?;
    validate(graph)?;
    let synced = super::routing::sync_colors(graph, &colors)?;
    let (result, alpha) = super::edit::patch(&synced, scene, name, current, maps)?;
    let count = nodes(find(&blocks(graph)?, b"NNDS").ok_or(UNSUPPORTED)?)?
        .values()
        .filter(|n| super::procedural::known(&n.server))
        .count();
    let mut detail = if result == graph {
        "unchanged".to_owned()
    } else {
        validate(&result)?;
        let links = |g: &[u8]| wires(find(&blocks(g)?, b"NCON").ok_or(UNSUPPORTED)?);
        let before = links(graph)?;
        let after = links(&result)?;
        let index: BTreeSet<_> = before
            .iter()
            .map(|w| (&w.from, &w.output, &w.to, &w.input))
            .collect();
        let kept = after
            .iter()
            .filter(|w| index.contains(&(&w.from, &w.output, &w.to, &w.input)))
            .count();
        format!(
            "with edits ({kept} original wires kept, {} removed, {} added)",
            before.len() - kept,
            after.len() - kept
        )
    };
    if alpha {
        detail.push_str(". RGB-only layer approximated with Image Color. Transparent pixels can use the picture’s alpha");
    }
    if count > 0 {
        detail.push_str(&format!(". Kept {count} native procedural or utility nodes for Layout. Operandi previews their stored material defaults"));
    }
    Ok((result, detail))
}

pub(super) fn evaluate(graph: &[u8], scene: &Scene, name: &str) -> Result<Principled> {
    // UIC-244. Compare the combined shader with a fresh import, including
    // its image IDs, without reading any files named by the archive.
    let surface = translate(graph, None)?;
    let (preset, _) = super::surface_preset(name, &surface, &|_| Some((1, 1)))?;
    let mut baseline = Scene::default();
    if !surface.images.is_empty() || surface.displacement.is_some() {
        baseline.images = scene.images.clone();
    }
    crate::preset::add_material_group(&mut baseline, &preset.scene, name)?;
    // The imported UV locator is itself an identity item. Supply its
    // frame so evaluation retains the named map in the image lookup.
    let item = baseline.items.first().map_or(0, |i| i.id);
    let ctx = Context {
        item,
        ancestors: &[],
        material: name,
        part: None,
        sets: &[],
        locators: &baseline.locator_frames(item),
    };
    Ok(baseline.shading_tree().evaluate(&ctx).principled())
}

// Unlike the tolerant importer, require every byte to belong to a known
// record and distinguish real FORMs from chunks with the same fourcc.
fn records(data: &[u8]) -> Result<Blocks<'_>> {
    let mut entries = chunks(data, true)?;
    let mut size = 0;
    for (id, body) in &mut entries {
        size += 8 + body.len().next_multiple_of(2);
        let form = id == b"FORM";
        if form {
            *id = Rd::new(body).id()?;
            *body = &body[4..];
        }
        if form
            != matches!(
                &*id,
                b"NROT"
                    | b"NNDS"
                    | b"NCON"
                    | b"NFRS"
                    | b"NTAG"
                    | b"NDTA"
                    | b"ATTR"
                    | b"SATR"
                    | b"META"
                    | b"ADAT"
                    | b"ENTR"
                    | b"VALU"
                    | b"SCLR"
                    | b"VPRM"
                    | b"VPVL"
            )
        {
            return Err(UNSUPPORTED.into());
        }
    }
    if size != data.len() {
        return Err(UNSUPPORTED.into());
    }
    Ok(entries)
}

pub(super) fn shape<'a>(data: &'a [u8], ids: &[&[u8; 4]]) -> Result<Blocks<'a>> {
    let fields = records(data)?;
    if !fields.iter().map(|(id, _)| id).eq(ids.iter().copied()) {
        return Err(UNSUPPORTED.into());
    }
    Ok(fields)
}

pub(super) fn text(data: &[u8]) -> Result<String> {
    let mut r = Rd::new(data);
    let value = r.s0()?;
    if !r.done() || !data.len().is_multiple_of(2) {
        return Err(UNSUPPORTED.into());
    }
    Ok(value)
}

pub(in crate::interchange) fn validate(graph: &[u8]) -> Result<()> {
    let fields = shape(graph, &[b"NROT", b"NVER", b"NNDS", b"NCON", b"NFRS"])?;
    let root = shape(fields[0].1, &[b"NLOC", b"NZOM", b"NSTA"])?;
    if root[0].1.len() != 8
        || root[1].1.len() != 4
        || !matches!(root[2].1, [0, 0] | [0, 1])
        || fields[1].1 != 1u32.to_be_bytes()
        || !fields[4].1.is_empty()
    {
        return Err(UNSUPPORTED.into());
    }
    let list = records(fields[2].1)?;
    for pair in list.chunks(2) {
        let [(server, s), (tag, t)] = pair else {
            return Err(UNSUPPORTED.into());
        };
        if server != b"NSRV" || tag != b"NTAG" {
            return Err(UNSUPPORTED.into());
        }
        validate_node(&text(s)?, t)?;
    }
    let map = nodes(fields[2].1)?;
    for kind in ["Surface", "Input"] {
        if map.values().filter(|n| n.server == kind).count() != 1 {
            return Err(UNSUPPORTED.into());
        }
    }
    let connections = fields[3].1;
    for group in records(connections)?.chunks(4) {
        if !group
            .iter()
            .map(|(id, _)| id)
            .eq([b"INME", b"IINM", b"IINN", b"IONM"])
        {
            return Err(UNSUPPORTED.into());
        }
        for (_, value) in group {
            text(value)?;
        }
    }
    let mut destinations = BTreeSet::new();
    let links = wires(connections)?;
    if !super::procedural::acyclic(&map, &links) {
        return Err("Cyclic LWO3 network".into());
    }
    for link in links {
        let from = map.get(&link.from).ok_or(UNSUPPORTED)?;
        let to = map.get(&link.to).ok_or(UNSUPPORTED)?;
        let valid = match (
            from.server.as_str(),
            link.output.as_str(),
            to.server.as_str(),
        ) {
            ("Standard" | "Principled BSDF", "Material", "Surface") => link.input == "Material",
            ("Image" | "NormalMap", _, "Standard" | "Principled BSDF") => {
                super::supported(&from.server, &link, to.server == "Principled BSDF")
            }
            ("Scalar", "Scalar", "Standard" | "Principled BSDF") => {
                let params =
                    channels::read(to.data, to.server == "Principled BSDF", &mut Vec::new())?;
                matches!(
                    params.get(&link.input),
                    Some(crate::openpbr::Value::Float(_))
                )
            }
            _ => super::procedural::valid_wire(&from.server, &to.server, &link),
        };
        if !valid || !destinations.insert((link.to, link.input)) {
            return Err(UNSUPPORTED.into());
        }
    }
    Ok(())
}

fn validate_node(server: &str, data: &[u8]) -> Result<()> {
    // Opening the editor can remove NPLA. Fresh exports also lack
    // preview metadata until the first save in Layout.
    let t = records(data)?;
    let mut ids = t.iter().map(|(id, _)| id);
    if !ids
        .by_ref()
        .take(6)
        .eq([b"NRNM", b"NNME", b"NCRD", b"NMOD", b"NSEL", b"NDTA"])
    {
        return Err(UNSUPPORTED.into());
    }
    let tail = &t[6..];
    if !tail.is_empty() {
        let has = |keys: &[&[u8; 4]]| tail.iter().map(|(id, _)| id).eq(keys.iter().copied());
        if !(has(&[b"NPRW", b"NCOL"])
            || (has(&[b"NPRW", b"NPLA", b"NCOL"]) && tail[1].1.len() == 4))
            || tail[tail.len() - 1].1.len() != 3
        {
            return Err(UNSUPPORTED.into());
        }
        text(tail[0].1)?;
    }
    text(t[0].1)?;

    if text(t[1].1)?.is_empty() || t[2].1.len() != 8 || t[3].1.len() != 4 || t[4].1.len() != 4 {
        return Err(UNSUPPORTED.into());
    }
    let data = t[5].1;
    match server {
        "Surface" | "Input" if data.is_empty() => Ok(()),
        "Image" | "NormalMap" => super::still(data, server == "NormalMap").map(|_| ()),
        "Scalar" => {
            let scalar = shape(data, &[b"SCLR"])?;
            let v = shape(scalar[0].1, &[b"VPRM"])?;
            let params = shape(v[0].1, &[b"    ", b"VPVL"])?;
            if params[0].1 != [0, 0, 0, 3, 0, 0, 0, 0]
                || shape(params[1].1, &[b"    "])?[0].1.len() != 6
                || channels::scalar(data)?.is_none()
            {
                return Err(UNSUPPORTED.into());
            }
            Ok(())
        }
        "Standard" | "Principled BSDF" | "Add" => {
            let attrs = shape(
                data,
                &[if server == "Standard" {
                    b"SATR"
                } else {
                    b"ATTR"
                }],
            )?;
            let meta = shape(attrs[0].1, &[b"META"])?;
            let table = shape(meta[0].1, &[b"VERS", b"ENUM", b"ADAT"])?;
            if table[0].1 != 1u32.to_be_bytes() || table[1].1 != 0u32.to_be_bytes() {
                return Err(UNSUPPORTED.into());
            }
            let mut names = BTreeSet::new();
            for (id, entry) in records(table[2].1)? {
                if &id != b"ENTR" || !names.insert(validate_entry(entry)?) {
                    return Err(UNSUPPORTED.into());
                }
            }
            if server == "Add" && (names.len() != 2 || !names.contains("A") || !names.contains("B"))
            {
                return Err(UNSUPPORTED.into());
            }
            Ok(())
        }
        _ if super::procedural::known(server) => super::procedural::validate(server, data),
        _ => Err(UNSUPPORTED.into()),
    }
}

fn validate_entry(data: &[u8]) -> Result<String> {
    let fields = records(data)?;
    let [(name, key), (flag, bits), tags @ .., (value, body)] = fields.as_slice() else {
        return Err(UNSUPPORTED.into());
    };
    if name != b"NAME" || flag != b"FLAG" || *bits != 4u32.to_be_bytes() || value != b"VALU" {
        return Err(UNSUPPORTED.into());
    }
    for (id, tag) in tags {
        let mut r = Rd::new(tag);
        if id != b"TAG "
            || !matches!(
                r.s0()?.as_str(),
                "FORMAT" | "NodeInputID" | "ENVELOPE" | "TEXTURE" | "refresh"
            )
        {
            return Err(UNSUPPORTED.into());
        }
        r.s0()?;
        if !r.done() {
            return Err(UNSUPPORTED.into());
        }
    }
    let param = records(body)?;
    match param.as_slice() {
        [(kind, bytes)]
            if kind == b"    " && matches!(*bytes, b"int\0\0\0\0\0" | b"int\0\0\0\0\x01") => {}
        [(kind, bytes), (v, inner)] if kind == b"    " && v == b"VALU" => {
            let numbers = shape(inner, &[b"    "])?[0].1;
            let count = match *bytes {
                b"vparam\0\0" => 1,
                b"vparam3\0" => 3,
                _ => return Err(UNSUPPORTED.into()),
            };
            if numbers.len() != 4 + 8 * count
                || Rd::new(numbers).u32()? as usize != count
                || channels::parameter(body)?.is_none()
            {
                return Err(UNSUPPORTED.into());
            }
        }
        _ => return Err(UNSUPPORTED.into()),
    }
    text(key)
}
