//! Keep existing image identities (including shared sources) when editing
//! sockets. Only the active material's supported inputs are candidates.
use super::{Still, Wire, blocks, chunks, find, nested, nodes, still, wires};
use crate::Result;
use crate::interchange::lwo_write::{W, image::Route, modern};
use std::collections::{BTreeMap, BTreeSet};

const INVALID: &str = "Invalid LWO3 routing";

pub(in crate::interchange) fn paths(
    graph: &[u8],
) -> Result<Vec<(String, crate::interchange::lwo_write::image::Color)>> {
    let map = nodes(nested(graph, &[b"NNDS"])?.ok_or(INVALID)?)?;
    map.values()
        .filter(|n| matches!(n.server.as_str(), "Image" | "NormalMap"))
        .map(|n| still(n.data, n.server == "NormalMap").map(|pic| (pic.path, pic.color)))
        .collect()
}

fn write_wire(out: &mut W, w: &Wire) {
    out.string(b"INME", &w.to);
    out.string(b"IINM", &w.input);
    out.string(b"IINN", &w.from);
    out.string(b"IONM", &w.output);
}

pub(super) fn with_links(graph: &[u8], links: &[Wire]) -> Result<Vec<u8>> {
    let list = nested(graph, &[b"NNDS"])?.ok_or(INVALID)?;
    rebuild(graph, W(list.to_vec()), links)
}

fn rebuild(graph: &[u8], list: W, links: &[Wire]) -> Result<Vec<u8>> {
    let mut connection = W::default();
    for w in links {
        write_wire(&mut connection, w);
    }
    let mut out = W::default();
    let mut list = Some(list);
    let mut connection = Some(connection);
    for (id, body) in chunks(graph, true)? {
        match body.get(..4) {
            Some(b"NNDS") if &id == b"FORM" => out.form(b"NNDS", list.take().ok_or(INVALID)?),
            Some(b"NCON") if &id == b"FORM" => out.form(b"NCON", connection.take().ok_or(INVALID)?),
            _ => out.chunk(&id, W(body.to_vec())),
        }
    }
    Ok(out.0)
}

fn new_node(list: &mut W, used: &mut BTreeSet<String>, pic: &Still, index: usize) -> String {
    let server = if pic.normal { "NormalMap" } else { "Image" };
    let mut i = 1;
    let name = loop {
        let name = format!("{server} ({i})");
        if used.insert(name.clone()) {
            break name;
        }
        i += 1;
    };
    // Leave room for the expanded image preview above the next new node.
    const ROW: i32 = 540;
    modern::node(
        list,
        server,
        &name,
        -modern::SPACING,
        index as i32 * ROW,
        W(pic.encode()),
    );
    name
}

pub(in crate::interchange) fn rewire(
    graph: &[u8],
    routes: &[Route],
    pictures: &crate::interchange::lwo_write::image::RelativePaths,
    old_float: bool,
) -> Result<Vec<u8>> {
    let entries = blocks(graph)?;
    let list = find(&entries, b"NNDS").ok_or(INVALID)?;
    let map = nodes(list)?;
    let links = wires(find(&entries, b"NCON").ok_or(INVALID)?)?;
    let root = links
        .iter()
        .find(|w| w.input == "Material" && map.get(&w.to).is_some_and(|n| n.server == "Surface"))
        .ok_or(INVALID)?;
    let active = &root.from;
    let mut used: BTreeSet<_> = map.keys().cloned().collect();
    let mut images = BTreeMap::new();
    for (id, n) in &map {
        if matches!(n.server.as_str(), "Image" | "NormalMap") {
            images.insert(id.clone(), still(n.data, n.server == "NormalMap")?);
        }
    }
    // Restore dormant projection and colour settings before comparing
    // identities. A project default and an explicit profile are distinct.
    let mut normalized = routes.to_vec();
    for route in &mut normalized {
        if let Some(source) = links
            .iter()
            .find(|w| &w.to == active && w.input == route.input)
            .and_then(|w| images.get(&w.from))
        {
            if pictures.original(&source.path) == Some(&route.pic.path) {
                route.pic.path.clone_from(&source.path);
            }
            // Relocating a relative still changes its spelling. On an
            // old floating preview the original override travels with it.
            if old_float && route.input == "Color" && source.floating() {
                route.pic.color.rgb = source.color.rgb;
            }
            route.pic.inherit(source, route.input, route.output);
        }
    }
    crate::interchange::lwo_write::image::color::share_profiles(&mut normalized);
    let routes = normalized.as_slice();
    let mut pending = Vec::new();
    let mut additions = W::default();
    let mut desired = Vec::new();
    for route in routes {
        if map.get(active).ok_or(INVALID)?.server == "Standard"
            && matches!(route.input, "Roughness" | "Metallic")
        {
            return Err("Standard requires different scalar inputs".into());
        }
        let old = links
            .iter()
            .find(|w| &w.to == active && w.input == route.input);
        let same = |id: &String| images.get(id) == Some(&route.pic);
        let id = if let Some(w) = old.filter(|w| same(&w.from)) {
            w.from.clone()
        } else if let Some(id) = images.keys().find(|id| same(id)) {
            id.clone()
        } else if let Some(w) = old.filter(|w| {
            images.get(&w.from).is_some_and(|p| {
                p.normal == route.pic.normal && !routes.iter().any(|r| r.pic == *p)
            }) && links
                .iter()
                .filter(|l| l.from == w.from)
                .all(|l| &l.to == active)
        }) {
            // No remaining consumer needs this source. Reuse it for the
            // first new picture and split off later consumers as needed.
            pending.push((map[&w.from].data, route.pic.clone()));
            images.insert(w.from.clone(), route.pic.clone());
            w.from.clone()
        } else {
            let id = new_node(&mut additions, &mut used, &route.pic, images.len());
            images.insert(id.clone(), route.pic.clone());
            id
        };
        desired.push(Wire {
            to: active.clone(),
            input: route.input.into(),
            from: id,
            output: route.output.into(),
        });
    }
    let mut data = replace_images(list, pending)?;
    data.extend(additions.0);
    let mut result = Vec::new();
    for wire in &links {
        if &wire.to == active {
            if let Some(i) = desired.iter().position(|r| r.input == wire.input) {
                result.push(desired.remove(i));
                continue;
            }
            if images.contains_key(&wire.from) {
                continue;
            }
        }
        result.push(wire.clone());
    }
    result.extend(desired);
    if links == result && list == data {
        return Ok(graph.to_vec());
    }
    rebuild(graph, W(data), &result)
}

// Node data and its containing NTAG both have explicit sizes.
fn replace_images(list: &[u8], mut pending: Vec<(&[u8], Still)>) -> Result<Vec<u8>> {
    let mut data = list.to_vec();
    pending.sort_by_key(|(body, _)| std::cmp::Reverse(body.as_ptr()));
    for (body, pic) in pending {
        let start = body.as_ptr() as usize - list.as_ptr() as usize;
        let tag = blocks(list)?
            .into_iter()
            .find(|(id, t)| id == b"NTAG" && t.as_ptr_range().contains(&body.as_ptr()))
            .ok_or(INVALID)?
            .1;
        let bytes = pic.encode();
        for field in [body, tag] {
            let size =
                u32::try_from(field.len() - body.len() + bytes.len() + 4).map_err(|_| INVALID)?;
            let pos = field.as_ptr() as usize - list.as_ptr() as usize - 8;
            data[pos..pos + 4].copy_from_slice(&size.to_be_bytes());
        }
        data.splice(start..start + body.len(), bytes);
    }
    Ok(data)
}

pub(super) fn sync_colors(graph: &[u8], colors: &super::ClipColors) -> Result<Vec<u8>> {
    if colors.is_empty() {
        return Ok(graph.to_vec());
    }
    let list = nested(graph, &[b"NNDS"])?.ok_or(INVALID)?;
    let map = nodes(list)?;
    let mut pending = Vec::new();
    for n in map
        .values()
        .filter(|n| matches!(n.server.as_str(), "Image" | "NormalMap"))
    {
        let mut pic = still(n.data, n.server == "NormalMap")?;
        if let Some(&color) = colors.get(&pic.path)
            && color != pic.color
        {
            pic.color = color;
            pending.push((n.data, pic));
        }
    }
    let links = wires(nested(graph, &[b"NCON"])?.ok_or(INVALID)?)?;
    rebuild(graph, W(replace_images(list, pending)?), &links)
}
