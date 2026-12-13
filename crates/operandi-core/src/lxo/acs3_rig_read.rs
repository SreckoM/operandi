//! ACS3 rig metadata and fitted guide transforms from LXOB scenes and LXPR presets (LAR-01, LAR-04).
use std::collections::{BTreeMap, BTreeSet};

use glam::{DMat4, DVec3};

use super::phase1::{RawItem, Value, text, value};
use super::wire::{Chunk, Reader};
use super::{Control, Error, Result};
use crate::rigging::acs3_colour_scheme::ColourScheme;
use crate::rigging::acs3_naming::standard_lxo_name;
use crate::rigging::character_rig::Side;
use crate::scene::RotationOrder;

#[derive(Clone, Debug)]
pub struct AcsRig {
    pub name: String,
    pub preset_id: String,
    pub alternate_names: bool,
    pub colour_scheme: Option<ColourScheme>,
    pub modules: Vec<AcsModule>,
    pub guides: Vec<AcsGuide>,
    pub panels: Vec<AcsPanel>,
    pub bind_meshes: Vec<u32>,
    pub skipped: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct AcsModule {
    pub item: u32,
    pub kind: String,
    /// The module name with its side prefix, for example `Left.Arm`.
    pub name: String,
    pub side: Side,
    pub variant: Option<String>,
    pub props: serde_json::Value,
    pub parent_module: Option<u32>,
    pub twin: Option<u32>,
    pub plugged_into: Option<(u32, String)>,
}

#[derive(Clone, Debug)]
pub struct AcsGuide {
    pub item: u32,
    pub module: u32,
    pub piece: String,
    pub world: DMat4,
    pub tied_to: Option<u32>,
    pub linked_to: Option<u32>,
}

#[derive(Clone, Debug)]
pub struct AcsPanel {
    pub module: u32,
    pub channels: Vec<(String, f64)>,
}

const MODULE_SUFFIX: &str = " (Module)";
const GUIDE_SUFFIX: &str = " (Guide) (Ctrl)";
const PANEL_SUFFIX: &str = "_Panel (Ctrl)";
const PLUG_SUFFIX: &str = " (Plug)";
const SOCKET_SUFFIX: &str = " (Socket)";

type Items = BTreeMap<u32, RawItem>;
type Ties = Vec<(u32, u32)>;

/// Read all ACS3 rigs from a file's bytes. Item IDs are the original file references.
pub fn read(bytes: &[u8]) -> Result<Vec<AcsRig>> {
    let mut keep_going = |_: &str| true;
    let mut control = Control::new(&mut keep_going);
    if bytes.len() > control.limits.input_bytes {
        return Err(Error::new("file_size_limit", 0, super::INPUT_TOO_BIG));
    }
    let mut reader = Reader::new(bytes, 0);
    if reader.id()? != *b"FORM" {
        return Err(reader.error("wrong_form_type", "Expected FORM container"));
    }
    if u64::from(reader.u32()?) + 8 != bytes.len() as u64 {
        return Err(reader.error("form_length_mismatch", "FORM length must match entire file"));
    }
    let form = reader.id()?;
    if !matches!(&form, b"LXOB" | b"LXPR") {
        return Err(reader.error("wrong_form_type", "Expected LXOB scene or LXPR preset"));
    }
    let chunks = reader.chunks(false, &mut control)?;
    let names = read_names(&chunks, &mut control)?;
    let (mut items, ties) = read_items(&chunks, &names, &mut control)?;
    if !items.values().any(is_root) {
        return Ok(Vec::new());
    }
    for chunk in chunks.iter().filter(|chunk| chunk.id == *b"ACTN") {
        read_setup(chunk, &names, form == *b"LXPR", &mut items, &mut control)?;
    }
    normalize_alternate_names(&mut items);
    Ok(assemble(&items, &ties))
}

fn read_names(chunks: &[Chunk<'_>], control: &mut Control<'_>) -> Result<Vec<String>> {
    let Some(chunk) = chunks.iter().find(|chunk| chunk.id == *b"CHNM") else {
        return Ok(Vec::new());
    };
    let mut reader = Reader::new(chunk.data, chunk.offset);
    let count = reader.u32()? as usize;
    if count > (chunk.data.len() - reader.pos) / 2 {
        return Err(reader.error("truncated_payload", "CHNM count exceeds its payload"));
    }
    let names = (0..count)
        .map(|_| reader.string(control))
        .collect::<Result<_>>()?;
    reader.end()?;
    Ok(names)
}

fn read_items(
    chunks: &[Chunk<'_>],
    names: &[String],
    control: &mut Control<'_>,
) -> Result<(Items, Ties)> {
    let mut items = BTreeMap::new();
    let mut ties = Vec::new();
    for chunk in chunks.iter().filter(|chunk| chunk.id == *b"ITEM") {
        let mut reader = Reader::new(chunk.data, chunk.offset);
        let kind = reader.string(control)?;
        let name = reader.text(control)?.0;
        let id = reader.u32()?;
        control.charge(std::mem::size_of::<RawItem>() * 2)?;
        let mut item = RawItem {
            id,
            kind,
            name,
            ..Default::default()
        };
        for sub in reader.chunks(true, control)? {
            read_item_record(&mut item, &sub, names, &mut ties, control)?;
        }
        if items.insert(id, item).is_some() {
            return Err(reader.error("duplicate_item_id", "Repeated ITEM reference"));
        }
    }
    Ok((items, ties))
}

fn read_item_record(
    item: &mut RawItem,
    record: &Chunk<'_>,
    names: &[String],
    ties: &mut Ties,
    control: &mut Control<'_>,
) -> Result<()> {
    let mut reader = Reader::new(record.data, record.offset);
    match &record.id {
        b"ITAG" => {
            let id = reader.id()?;
            if matches!(
                &id,
                b"RSIT" | b"RSID" | b"RSIS" | b"RSIG" | b"RSST" | b"RSMG"
            ) {
                let key = std::str::from_utf8(&id).expect("ASCII ACS3 tag");
                item.tags.insert(key.to_owned(), reader.text(control)?.0);
            }
        }
        b"LINK" => {
            let graph = reader.string(control)?;
            if matches!(
                graph.as_str(),
                "parent"
                    | "xfrmCore"
                    | "rs.modules"
                    | "rs.identifier"
                    | "rs.submodules"
                    | "rs.symmetricModule"
                    | "rs.xfrmLink"
                    | "itemGroups"
                    | "assemblyRoot"
                    | "rs.metaRig"
            ) {
                item.links.push((graph, reader.u32()?, reader.u32()?));
            }
        }
        b"CLNK" => {
            let _graph = reader.text(control)?;
            let (source, _) = reader.text(control)?;
            if source == "wposMatrix" {
                let target = reader.u32()?;
                if reader.text(control)?.0 == "wposMatrix" {
                    ties.push((item.id, target));
                }
            }
        }
        b"UCHN" if item.name.ends_with(PANEL_SUFFIX) => {
            item.user
                .push(super::user_channels::read(&mut reader, control)?);
        }
        b"CHAN" | b"CHNL" | b"CHNS" | b"CHNV" if has_values(item) => {
            read_item_channel(item, record.id, &mut reader, names, control)?;
        }
        _ => {}
    }
    Ok(())
}

fn has_values(item: &RawItem) -> bool {
    item.kind == "rs.root"
        || transform_kind(item).is_some()
        || item.name.ends_with(PANEL_SUFFIX)
        || item.name.ends_with("_Panel")
}

fn read_item_channel(
    item: &mut RawItem,
    record: [u8; 4],
    reader: &mut Reader<'_>,
    names: &[String],
    control: &mut Control<'_>,
) -> Result<()> {
    match &record {
        b"CHNV" => {
            let base = reader.string(control)?;
            let kind = reader.u16()?;
            let count = reader.u16()?;
            for _ in 0..count {
                let axis = reader.string(control)?;
                let Some(v) = value(reader, kind, control)? else {
                    break;
                };
                item.channels.insert(format!("{base}.{axis}"), v);
            }
        }
        b"CHNS" => {
            let name = reader.text(control)?.0;
            item.channels
                .insert(name, Value::Text(reader.text(control)?.0));
        }
        _ => {
            let name = if record == *b"CHAN" {
                names.get(reader.vx()? as usize).cloned()
            } else {
                Some(reader.text(control)?.0)
            };
            if let Some(name) = name {
                let kind = reader.u16()?;
                if let Some(v) = value(reader, kind, control)? {
                    item.channels.insert(name, v);
                }
            }
        }
    }
    Ok(())
}

fn read_setup(
    chunk: &Chunk<'_>,
    names: &[String],
    preset: bool,
    items: &mut Items,
    control: &mut Control<'_>,
) -> Result<()> {
    let mut reader = Reader::new(chunk.data, chunk.offset);
    if reader.string(control)? != "setup" {
        return Ok(());
    }
    let _kind = reader.string(control)?;
    let _id = reader.u32()?;
    let mut owner = None;
    for record in reader.chunks(true, control)? {
        let mut reader = Reader::new(record.data, record.offset);
        if record.id == *b"ITEM" {
            owner = Some(reader.u32()?);
            continue;
        }
        if let Some(item) = owner
            .and_then(|id| items.get_mut(&id))
            .filter(|item| has_values(item))
            && let Some((name, value)) =
                setup_value(record.id, &mut reader, names, preset, control)?
        {
            item.channels.insert(name, value);
        }
    }
    Ok(())
}

fn setup_value(
    record: [u8; 4],
    reader: &mut Reader<'_>,
    names: &[String],
    preset: bool,
    control: &mut Control<'_>,
) -> Result<Option<(String, Value)>> {
    if record == *b"CHNS" {
        let name = if preset {
            let name = reader.text(control)?.0;
            // LXPR action strings store a zero field after the name.
            reader.vx()?;
            Some(name)
        } else {
            names.get(reader.u32()? as usize).cloned()
        };
        return Ok(match name {
            Some(name) => Some((name, Value::Text(reader.text(control)?.0))),
            None => None,
        });
    }
    let name = match &record {
        b"CHAN" => names.get(reader.vx()? as usize).cloned(),
        b"CHNN" | b"CHNL" => Some(reader.text(control)?.0),
        _ => return Ok(None),
    };
    let Some(name) = name else { return Ok(None) };
    let kind = reader.u16()?;
    // Presets use CHNN for the action layout and CHNL for inline values.
    if record != *b"CHNL" {
        let _envelope = reader.vx()?;
    }
    if reader.done() {
        return Ok(None);
    }
    Ok(value(reader, kind, control)?.map(|v| (name, v)))
}

fn tag<'a>(item: &'a RawItem, key: &str) -> &'a str {
    item.tags.get(key).map_or("", String::as_str)
}

fn is_root(item: &RawItem) -> bool {
    item.kind == "rs.root" && tag(item, "RSIT") == "rootitem"
}

fn channel_text<'a>(item: &'a RawItem, name: &str) -> Option<&'a str> {
    match item.channels.get(name)? {
        Value::Text(value) => Some(value),
        Value::Number(_) => None,
    }
}

/// Use the existing Standard-name ownership and piece matching for both
/// schemes. A root's channel is retained so the rebuilt rig uses Alternate.
fn normalize_alternate_names(items: &mut Items) {
    let mut roots: Vec<_> = items
        .values()
        .filter(|item| is_root(item) && channel_text(item, "rsNamingScheme") == Some("alternate"))
        .filter_map(|item| item.name.strip_suffix("_FOLDER_Rig").map(str::to_owned))
        .collect();
    roots.sort_by_key(|name| std::cmp::Reverse(name.len()));
    for item in items.values_mut() {
        if let Some(name) = roots
            .iter()
            .find_map(|root| standard_lxo_name(&item.name, root))
        {
            item.name = name;
        }
    }
}

fn transform_kind(item: &RawItem) -> Option<usize> {
    match item.kind.as_str() {
        "translation" => Some(0),
        "rotation" => Some(1),
        "scale" => Some(2),
        _ => None,
    }
}

fn rig_name(name: &str) -> &str {
    name.split_once("__").map_or(name, |(rig, _)| rig)
}

fn without_rig(name: &str) -> &str {
    name.split_once("__").map_or(name, |(_, local)| local)
}

struct Ownership<'a> {
    roots: BTreeMap<u32, AcsRig>,
    module_roots: BTreeMap<u32, u32>,
    module_names: BTreeMap<(&'a str, &'a str), Option<u32>>,
    identifiers: BTreeMap<u32, u32>,
}

impl<'a> Ownership<'a> {
    fn new(items: &'a Items) -> Self {
        let mut roots: BTreeMap<_, _> = items
            .values()
            .filter(|item| is_root(item))
            .map(|item| {
                (
                    item.id,
                    AcsRig {
                        name: rig_name(&item.name).to_owned(),
                        preset_id: tag(item, "RSID").to_owned(),
                        alternate_names: channel_text(item, "rsNamingScheme") == Some("alternate"),
                        colour_scheme: channel_text(item, "rsColorScheme")
                            .and_then(ColourScheme::parse),
                        modules: Vec::new(),
                        guides: Vec::new(),
                        panels: Vec::new(),
                        bind_meshes: Vec::new(),
                        skipped: Vec::new(),
                    },
                )
            })
            .collect();
        let mut module_roots = BTreeMap::new();
        let mut module_names = BTreeMap::new();
        for item in items
            .values()
            .filter(|item| item.kind == "rs.module" && tag(item, "RSIT") == "moduleroot")
        {
            if let Some(root) = item.link("rs.modules").filter(|id| roots.contains_key(id)) {
                module_roots.insert(item.id, root);
                let name = item.name.strip_suffix(MODULE_SUFFIX).unwrap_or(&item.name);
                // A spelling shared by two modules cannot identify either one.
                module_names
                    .entry((rig_name(name), without_rig(name)))
                    .and_modify(|owner| *owner = None)
                    .or_insert(Some(item.id));
            }
        }
        for (&module, &root) in &module_roots {
            let rig = roots.get_mut(&root).expect("indexed rig");
            let item = &items[&module];
            let within_rig = |target: &u32| module_roots.get(target) == Some(&root);
            let name = without_rig(&item.name);
            let name = name.strip_suffix(MODULE_SUFFIX).unwrap_or(name);
            rig.modules.push(AcsModule {
                item: module,
                kind: tag(item, "RSID").to_owned(),
                name: name.to_owned(),
                side: if name.starts_with("Left.") {
                    Side::Left
                } else if name.starts_with("Right.") {
                    Side::Right
                } else {
                    Side::Centre
                },
                variant: json_tag(item, "RSIS", &mut rig.skipped)["variant"]
                    .as_str()
                    .map(str::to_owned),
                props: json_tag(item, "RSIG", &mut rig.skipped),
                parent_module: item.link("rs.submodules").filter(within_rig),
                twin: item.link("rs.symmetricModule").filter(within_rig),
                plugged_into: None,
            });
        }
        let mut identifiers = BTreeMap::new();
        for item in items.values() {
            for (_, target, _) in item
                .links
                .iter()
                .filter(|(graph, _, _)| graph == "rs.identifier")
            {
                // Presets write the member on the source end. Accept module-to-member links too.
                match (
                    module_roots.contains_key(&item.id),
                    module_roots.contains_key(target),
                ) {
                    (true, false) => {
                        identifiers.entry(*target).or_insert(item.id);
                    }
                    (false, true) => {
                        identifiers.insert(item.id, *target);
                    }
                    _ => {}
                }
            }
        }
        Self {
            roots,
            module_roots,
            module_names,
            identifiers,
        }
    }

    fn module(&self, item: &RawItem, suffix: &str) -> Option<u32> {
        self.identifiers.get(&item.id).copied().or_else(|| {
            let stem = item.name.strip_suffix(suffix)?;
            let (rig, local) = stem.split_once("__")?;
            let find = |local: &str| {
                // Search longest first so underscores in a module name stay part of it.
                local.rmatch_indices('_').find_map(|(at, _)| {
                    self.module_names
                        .get(&(rig, &local[..at]))
                        .copied()
                        .flatten()
                })
            };
            // Some guides have a side prefix inside an unsided module, such as Left.Eyes.
            find(local).or_else(|| find(without_side(local)))
        })
    }
}

fn json_tag(item: &RawItem, key: &str, skipped: &mut Vec<String>) -> serde_json::Value {
    let data = tag(item, key);
    if data.is_empty() {
        return serde_json::Value::Null;
    }
    serde_json::from_str(data).unwrap_or_else(|_| {
        skipped.push(format!("{} has invalid {key} JSON", item.name));
        serde_json::Value::Null
    })
}

fn without_side(name: &str) -> &str {
    name.strip_prefix("Left.")
        .or_else(|| name.strip_prefix("Right."))
        .unwrap_or(name)
}

fn piece_name<'a>(item: &'a RawItem, module: &RawItem, suffix: &str) -> Option<&'a str> {
    let name = without_rig(&item.name).strip_suffix(suffix)?;
    let module = without_rig(&module.name);
    let module = module.strip_suffix(MODULE_SUFFIX).unwrap_or(module);
    let local = if module == without_side(module) {
        without_side(name)
    } else {
        name
    };
    local
        .strip_prefix(module)
        .and_then(|piece| piece.strip_prefix('_'))
        .or_else(|| name.split_once('_').map(|(_, piece)| piece))
        .filter(|piece| !piece.is_empty())
}

fn assemble(items: &Items, ties: &[(u32, u32)]) -> Vec<AcsRig> {
    let mut ownership = Ownership::new(items);
    let guide_modules: BTreeMap<_, _> = items
        .values()
        .filter(|item| tag(item, "RSIT") == "guide")
        .filter_map(|item| Some((item.id, ownership.module(item, GUIDE_SUFFIX)?)))
        .collect();

    record_skipped(items, &mut ownership, &guide_modules);
    let plugs = plugs(items, &ownership);
    let twins: BTreeMap<_, _> = ownership
        .module_roots
        .keys()
        .filter_map(|id| {
            let twin = items[id].link("rs.symmetricModule")?;
            (ownership.module_roots[id] == *ownership.module_roots.get(&twin)?)
                .then_some((twin, *id))
        })
        .collect();
    let mut worlds = GuideWorlds::new(items, &guide_modules, &ownership.module_roots, ties);
    for (id, module) in guide_modules {
        let item = &items[&id];
        let rig = ownership
            .roots
            .get_mut(&ownership.module_roots[&module])
            .expect("indexed rig");
        if let (Some(piece), Some(world)) = (
            piece_name(item, &items[&module], GUIDE_SUFFIX),
            worlds.world(id),
        ) {
            rig.guides.push(AcsGuide {
                item: id,
                module,
                piece: piece.to_owned(),
                world,
                tied_to: worlds.ties.get(&id).copied(),
                linked_to: worlds.links.get(&id).copied(),
            });
        } else {
            rig.skipped.push(format!(
                "Guide {} has an invalid name or transform chain",
                item.name
            ));
        }
    }
    for item in items
        .values()
        .filter(|item| item.name.ends_with(PANEL_SUFFIX))
    {
        if let Some(module) = ownership.module(item, " (Ctrl)") {
            let rig = ownership
                .roots
                .get_mut(&ownership.module_roots[&module])
                .expect("indexed rig");
            rig.panels.push(panel(item, module));
        }
    }
    let bind_meshes = bind_meshes(items, &ownership.roots);
    for (root, rig) in &mut ownership.roots {
        for module in &mut rig.modules {
            module.plugged_into = plugs.get(&module.item).map(|plug| plug.socket.clone());
            module.twin = module.twin.or_else(|| twins.get(&module.item).copied());
        }
        rig.bind_meshes = bind_meshes
            .get(root)
            .into_iter()
            .flatten()
            .copied()
            .collect();
    }
    ownership.roots.into_values().collect()
}

struct PlugConnection {
    rig_space: bool,
    socket: (u32, String),
}

fn plugs(items: &Items, ownership: &Ownership<'_>) -> BTreeMap<u32, PlugConnection> {
    let mut plugs = BTreeMap::new();
    for plug in items.values().filter(|item| tag(item, "RSIT") == "plug") {
        let Some(socket) = plug
            .link("rs.xfrmLink")
            .and_then(|id| items.get(&id))
            .filter(|socket| tag(socket, "RSIT") == "socket")
        else {
            continue;
        };
        let (Some(module), Some(target)) = (
            ownership.module(plug, PLUG_SUFFIX),
            ownership.module(socket, SOCKET_SUFFIX),
        ) else {
            continue;
        };
        if ownership.module_roots[&module] != ownership.module_roots[&target] {
            continue;
        }
        let Some(socket_name) = piece_name(socket, &items[&target], SOCKET_SUFFIX) else {
            continue;
        };
        let is_rig_space = piece_name(plug, &items[&module], PLUG_SUFFIX) == Some("RigSpace");
        // Modules can have both a structural plug and a rig-space plug.
        if plugs
            .get(&module)
            .is_none_or(|plug: &PlugConnection| plug.rig_space && !is_rig_space)
        {
            plugs.insert(
                module,
                PlugConnection {
                    rig_space: is_rig_space,
                    socket: (target, socket_name.to_owned()),
                },
            );
        }
    }
    plugs
}

fn panel(item: &RawItem, module: u32) -> AcsPanel {
    let channels = item
        .user
        .iter()
        .flat_map(super::user_channels::names)
        .filter_map(|name| {
            let value = match item.channels.get(&name)? {
                Value::Number(value) => *value,
                Value::Text(text) => text.trim().parse::<f64>().ok()?,
            };
            value.is_finite().then_some((name, value))
        })
        .collect();
    AcsPanel { module, channels }
}

fn bind_meshes(items: &Items, roots: &BTreeMap<u32, AcsRig>) -> BTreeMap<u32, BTreeSet<u32>> {
    let roots_by_name = roots_by_name(roots);
    let groups: BTreeMap<_, _> = items
        .values()
        .filter(|item| tag(item, "RSMG") == "bmmesh")
        .filter_map(|item| {
            // ACS3's meta groups link directly to their owning rig, even
            // when their display name has no rig prefix.
            let root = item
                .link("rs.metaRig")
                .filter(|id| roots.contains_key(id))
                .or_else(|| item.link("parent").filter(|id| roots.contains_key(id)))
                .or_else(|| roots_by_name.get(rig_name(&item.name)).copied().flatten())?;
            Some((item.id, root))
        })
        .collect();
    let mut meshes = BTreeMap::<u32, BTreeSet<u32>>::new();
    for item in items.values() {
        for (_, target, _) in item
            .links
            .iter()
            .filter(|(graph, _, _)| graph == "itemGroups")
        {
            if let Some(root) = groups.get(&item.id)
                && items.get(target).is_some_and(|item| item.kind == "mesh")
            {
                meshes.entry(*root).or_default().insert(*target);
            }
            if let Some(root) = groups.get(target)
                && item.kind == "mesh"
            {
                meshes.entry(*root).or_default().insert(item.id);
            }
        }
    }
    meshes
}

fn roots_by_name(roots: &BTreeMap<u32, AcsRig>) -> BTreeMap<&str, Option<u32>> {
    let mut by_name = BTreeMap::new();
    for (&id, rig) in roots {
        by_name
            .entry(rig.name.as_str())
            .and_modify(|owner| *owner = None)
            .or_insert(Some(id));
    }
    by_name
}

fn record_skipped(
    items: &Items,
    ownership: &mut Ownership<'_>,
    guide_modules: &BTreeMap<u32, u32>,
) {
    let by_name: BTreeMap<_, _> = roots_by_name(&ownership.roots)
        .into_iter()
        .map(|(name, id)| (name.to_owned(), id))
        .collect();
    for item in items.values() {
        let Some(root) = by_name.get(rig_name(&item.name)).copied().flatten() else {
            continue;
        };
        let rig = ownership.roots.get_mut(&root).expect("indexed rig");
        if item.kind == "group"
            && tag(item, "RSST") == "rig"
            && !item
                .links
                .iter()
                .any(|(graph, id, _)| graph == "itemGroups" && *id == root)
            && items[&root].link("assemblyRoot") != Some(item.id)
        {
            rig.skipped
                .push(format!("Leftover rig group {}", item.name));
        }
        if (tag(item, "RSIT") == "guide" && !guide_modules.contains_key(&item.id))
            || (tag(item, "RSIT") == "moduleroot" && !ownership.module_roots.contains_key(&item.id))
        {
            rig.skipped
                .push(format!("{} has no readable rig membership", item.name));
        }
    }
}

struct GuideWorlds<'a> {
    items: &'a Items,
    locals: BTreeMap<u32, DMat4>,
    ties: BTreeMap<u32, u32>,
    links: BTreeMap<u32, u32>,
    guides: BTreeSet<u32>,
    worlds: BTreeMap<u32, Option<DMat4>>,
}

impl<'a> GuideWorlds<'a> {
    fn new(
        items: &'a Items,
        guide_modules: &BTreeMap<u32, u32>,
        module_roots: &BTreeMap<u32, u32>,
        ties: &[(u32, u32)],
    ) -> Self {
        let same_rig = |a: u32, b: u32| {
            let root = |guide| guide_modules.get(&guide).map(|module| module_roots[module]);
            root(a).is_some_and(|id| Some(id) == root(b))
        };
        Self {
            items,
            locals: local_transforms(items),
            ties: ties
                .iter()
                .filter(|&&(source, target)| same_rig(source, target))
                .map(|&(source, target)| (target, source))
                .collect(),
            links: guide_modules
                .keys()
                .filter_map(|&id| {
                    let target = items[&id].link("rs.xfrmLink")?;
                    same_rig(id, target).then_some((id, target))
                })
                .collect(),
            guides: guide_modules.keys().copied().collect(),
            worlds: BTreeMap::new(),
        }
    }

    fn local(&self, item: u32) -> DMat4 {
        self.locals.get(&item).copied().unwrap_or(DMat4::IDENTITY)
    }

    /// Linked guides keep the authored offsets below the first non-guide parent (LAR-04).
    fn linked_local(&self, id: u32) -> Option<DMat4> {
        let mut local = self.local(id);
        let mut seen = BTreeSet::from([id]);
        let mut item = &self.items[&id];
        while let Some(parent) = item.link("parent").filter(|id| self.guides.contains(id)) {
            if !seen.insert(parent) {
                return None;
            }
            local = self.local(parent) * local;
            item = &self.items[&parent];
        }
        Some(local)
    }

    fn step(&self, id: u32) -> Option<(Option<u32>, DMat4)> {
        let item = self.items.get(&id)?;
        if let Some(&source) = self.ties.get(&id) {
            Some((Some(source), DMat4::IDENTITY))
        } else if let Some(&source) = self.links.get(&id) {
            Some((Some(source), self.linked_local(id)?))
        } else {
            Some((item.link("parent"), self.local(id)))
        }
    }

    /// Walk from the guide to a known world, then resolve back down. A file
    /// controls the chain length, so the walk uses a heap stack and detects cycles.
    fn world(&mut self, id: u32) -> Option<DMat4> {
        let mut path = Vec::new();
        let mut seen = BTreeSet::new();
        let mut current = id;
        let mut world = loop {
            if let Some(&world) = self.worlds.get(&current) {
                break world;
            }
            if !seen.insert(current) {
                break None;
            }
            let Some((parent, local)) = self.step(current) else {
                self.worlds.insert(current, None);
                break None;
            };
            path.push((current, local));
            let Some(parent) = parent else {
                break Some(DMat4::IDENTITY);
            };
            current = parent;
        };
        for (item, local) in path.into_iter().rev() {
            world = world
                .map(|world| world * local)
                .filter(|world| world.is_finite());
            self.worlds.insert(item, world);
        }
        world
    }
}

fn local_transforms(items: &Items) -> BTreeMap<u32, DMat4> {
    type Entry<'a> = (bool, u32, &'a RawItem);
    let mut transforms = BTreeMap::<_, [Option<Entry<'_>>; 3]>::new();
    for item in items.values() {
        let Some(kind) = transform_kind(item) else {
            continue;
        };
        for (_, target, ordinal) in item
            .links
            .iter()
            .filter(|(graph, _, _)| graph == "xfrmCore")
        {
            let slot = &mut transforms.entry(*target).or_default()[kind];
            // The existing LXO import likewise prefers the core entry.
            let priority = (text(item, "type") != Some("core"), *ordinal);
            if slot.is_none_or(|(non_core, order, _)| priority < (non_core, order)) {
                *slot = Some((priority.0, priority.1, item));
            }
        }
    }
    transforms
        .into_iter()
        .map(|(id, entries)| {
            let [translation, rotation, scale] =
                entries.map(|entry| entry.map(|(_, _, item)| item));
            let pos = vector(translation, ["pos.X", "pos.Y", "pos.Z"], 0.);
            let rot = vector(rotation, ["rot.X", "rot.Y", "rot.Z"], 0.);
            let scl = vector(scale, ["scl.X", "scl.Y", "scl.Z"], 1.);
            let order = rotation.and_then(|item| item.channels.get("order"));
            (
                id,
                DMat4::from_scale_rotation_translation(scl, rotation_order(order).quat(rot), pos),
            )
        })
        .collect()
}

fn vector(item: Option<&RawItem>, keys: [&str; 3], default: f64) -> DVec3 {
    DVec3::from_array(keys.map(|key| {
        item.and_then(|item| super::phase1::number(item, key))
            .unwrap_or(default)
    }))
}

fn rotation_order(value: Option<&Value>) -> RotationOrder {
    // LXO order values are separate from Operandi's rotOrder channel indices.
    const ORDERS: [RotationOrder; 6] = [
        RotationOrder::Xyz,
        RotationOrder::Xzy,
        RotationOrder::Yxz,
        RotationOrder::Yzx,
        RotationOrder::Zxy,
        RotationOrder::Zyx,
    ];
    match value {
        Some(Value::Text(text)) => ORDERS
            .into_iter()
            .find(|order| order.label().eq_ignore_ascii_case(text)),
        Some(Value::Number(index)) => ORDERS
            .into_iter()
            .enumerate()
            .find_map(|(i, order)| (i as f64 == *index).then_some(order)),
        None => None,
    }
    .unwrap_or(RotationOrder::Zxy)
}
