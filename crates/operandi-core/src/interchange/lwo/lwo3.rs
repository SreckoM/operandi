//! LWO3 surface forms. Layout 2025 nests node data inside IFF FORMs.
//! Only descend through known paths. Plug-in state is opaque, never executable.
use super::{File, Rd, Surf, chunks};
use crate::materialx::import::Surface;
use crate::{Result, Scene};
use base64::{Engine, engine::general_purpose::STANDARD};
use std::collections::{BTreeMap, BTreeSet};

use crate::interchange::lwo_write::image::Still;
use std::path::Path;

mod channels;
mod edit;
pub(in crate::interchange) mod preserve;
mod procedural;
pub(in crate::interchange) mod routing;
mod sampling;
mod source_materialx;
mod utility;

pub(in crate::interchange) use preserve::original_graph;
pub use source_materialx::lwo3_source_materialx;

type Blocks<'a> = Vec<([u8; 4], &'a [u8])>;

fn blocks(data: &[u8]) -> Result<Blocks<'_>> {
    let mut entries = chunks(data, true)?;
    for (id, body) in &mut entries {
        if id == b"FORM" {
            let mut r = Rd::new(body);
            *id = r.id()?;
            *body = &body[4..];
        }
    }
    Ok(entries)
}

fn find<'a>(entries: &Blocks<'a>, key: &[u8; 4]) -> Option<&'a [u8]> {
    entries.iter().find(|(id, _)| id == key).map(|(_, d)| *d)
}

fn nested<'a>(mut data: &'a [u8], path: &[&[u8; 4]]) -> Result<Option<&'a [u8]>> {
    for key in path {
        let Some(child) = find(&blocks(data)?, key) else {
            return Ok(None);
        };
        data = child;
    }
    Ok(Some(data))
}

pub(super) fn read(data: &[u8], file: &mut File) -> Result<()> {
    let entries = blocks(data)?;
    let mut header = Rd::new(find(&entries, b"    ").ok_or("Missing LWO3 surface name")?);
    let name = header.s0()?;
    if name.is_empty() {
        return Err("Empty LWO3 surface name".into());
    }
    let smoothing = find(&entries, b"SMAN")
        .map(|d| Rd::new(d).f32())
        .transpose()?
        .unwrap_or_default();
    if !file.surfaces.contains_key(&name) {
        file.surface_order.push(name.clone());
    }
    file.surfaces.insert(
        name.clone(),
        Surf {
            smoothing,
            ..Default::default()
        },
    );
    file.modern.insert(name, data.to_vec());
    Ok(())
}

/// UIC-244: only the translated material drives shading. Keep the original
/// SURF body as inert, versioned provenance on its material group. A tag is
/// limited to 64 KiB. Three bytes become four base64 characters.
const PART_BYTES: usize = 64 * 1024 / 4 * 3;

// Stored only where the native preview changed. Older scenes can have
// the material colour under a full-strength image, an uncorrected
// floating colour or the pre-utility material defaults.
pub(in crate::interchange) const PREVIEW_TAG: &str = "LWO3.PREVIEW";
const UTILITY_VERSION: &str = "utilities-v1";
const FLOAT_VERSION: &str = "floating-colour-v1";
const BACKGROUND_VERSION: &str = "image-background-v1";
const COVERAGE_VERSION: &str = "image-coverage-v1";

#[derive(Clone, Copy, PartialEq)]
enum Preview {
    Legacy,
    Utilities,
    FloatingColour,
    ImageBackground,
    ImageCoverage,
}

pub(super) fn install(
    scene: &mut Scene,
    name: &str,
    data: &[u8],
    folder: &Path,
    colors: &ClipColors,
    notes: &mut BTreeSet<String>,
) -> Result<()> {
    let surface = match nested(data, &[b"NODS"]).and_then(|g| {
        translate(
            g.ok_or("No LWO3 node graph")?,
            Some(folder),
            colors,
            Preview::ImageCoverage,
        )
    }) {
        Ok(surface) => surface,
        Err(reason) => {
            notes.insert(format!(
                "{name}: {reason}. Used a default material and kept the LWO3 surface data"
            ));
            Translated::default()
        }
    };
    let (preset, more) = surface_preset(name, &surface, &|p| {
        Some(crate::node_graph::picture_size(p).unwrap_or((1, 1)))
    })?;
    let group = crate::preset::add_material_group(scene, &preset.scene, name)?;
    let node = scene
        .shader_tree
        .nodes
        .iter_mut()
        .find(|n| n.id == group)
        .ok_or("Missing imported LWO3 material group")?;
    // Numbered clips live outside SURF. Retain only conflicting overrides
    // so reopening a native scene never changes the source record.
    let mut overrides = ClipColors::new();
    if let Ok(Some(graph)) = nested(data, &[b"NODS"])
        && let Ok(paths) = routing::paths(graph)
    {
        for (path, inline) in paths {
            if let Some(&color) = colors.get(&path)
                && color != inline
            {
                overrides.insert(path, color);
            }
        }
    }
    node.extras.edit_tags(|tags| {
        if !overrides.is_empty() {
            let encoded = serde_json::to_vec(&overrides).map_err(|e| e.to_string())?;
            for (part, bytes) in encoded.chunks(PART_BYTES).enumerate() {
                crate::item_extras::set_tag(
                    tags,
                    &format!("LWO3.CLIP.v1.{part}"),
                    &STANDARD.encode(bytes),
                )?;
            }
        }
        for (part, bytes) in data.chunks(PART_BYTES).enumerate() {
            crate::item_extras::set_tag(
                tags,
                &format!("LWO3.SURF.v1.{part}"),
                &STANDARD.encode(bytes),
            )?;
        }
        if surface.images.iter().any(|(_, src)| {
            matches!(src, super::Src::Layers { layers, .. } if layers.iter().any(|(img, _, _)| img.coverage.is_some()))
        }) {
            crate::item_extras::set_tag(tags, PREVIEW_TAG, COVERAGE_VERSION)?;
        } else if surface.full_backgrounds().next().is_some() {
            crate::item_extras::set_tag(tags, PREVIEW_TAG, BACKGROUND_VERSION)?;
        } else if surface.srgb_float {
            crate::item_extras::set_tag(tags, PREVIEW_TAG, FLOAT_VERSION)?;
        } else if surface.utility.uses_utilities() {
            crate::item_extras::set_tag(tags, PREVIEW_TAG, UTILITY_VERSION)?;
        }
        Ok::<_, String>(())
    })?;
    for note in more {
        notes.insert(format!("{name}: {note}"));
    }
    Ok(())
}

struct Node<'a> {
    server: String,
    data: &'a [u8],
}

fn nodes(data: &[u8]) -> Result<BTreeMap<String, Node<'_>>> {
    let mut nodes = BTreeMap::new();
    let mut server = None;
    for (id, body) in blocks(data)? {
        match &id {
            b"NSRV" => server = Some(Rd::new(body).s0()?),
            b"NTAG" => {
                let fields = blocks(body)?;
                let name = Rd::new(find(&fields, b"NNME").ok_or("Missing node reference")?).s0()?;
                let node = Node {
                    server: server.take().ok_or("Missing node type")?,
                    data: find(&fields, b"NDTA").unwrap_or_default(),
                };
                if nodes.insert(name, node).is_some() {
                    return Err("Duplicate node reference".into());
                }
            }
            _ => {}
        }
    }
    Ok(nodes)
}

#[derive(Clone, PartialEq)]
struct Wire {
    to: String,
    input: String,
    from: String,
    output: String,
}

fn wires(data: &[u8]) -> Result<Vec<Wire>> {
    let mut result = Vec::new();
    let mut to = None;
    let mut input = None;
    let mut from = None;
    for (id, body) in blocks(data)? {
        let text = || Rd::new(body).s0();
        match &id {
            b"INME" => to = Some(text()?),
            b"IINM" => input = Some(text()?),
            b"IINN" => from = Some(text()?),
            b"IONM" => result.push(Wire {
                to: to.take().ok_or("Missing destination node")?,
                input: input.take().ok_or("Missing input name")?,
                from: from.take().ok_or("Missing source node")?,
                output: text()?,
            }),
            _ => {}
        }
    }
    if to.is_some() || input.is_some() || from.is_some() {
        return Err("Incomplete LWO3 connection".into());
    }
    Ok(result)
}

use crate::interchange::lwo_write::image::Color;
pub(super) type ClipColors = BTreeMap<String, Color>;

pub(super) fn read_color(data: &[u8], file: &mut File) -> Result<()> {
    let Some(bytes) = nested(data, &[b"STIL", b"    "])? else {
        return Ok(());
    };
    let path = Rd::new(bytes).s0()?;
    let fields = blocks(data)?;
    // Numbered clips are external to the validated node payload. A
    // duplicate field makes this override ambiguous even if its first
    // value looks valid. Keep the inline settings in that case.
    for key in [b"STIL", b"CLRS", b"CLRA"] {
        if fields.iter().filter(|(id, _)| id == key).count() > 1 {
            return Err(format!("Duplicate still or colour settings on '{path}'"));
        }
    }
    let color = Color::read(find(&fields, b"CLRS"), find(&fields, b"CLRA"))
        .map_err(|reason| format!("{reason} on '{path}'"))?;
    if file.colors.get(&path).is_some_and(|first| *first != color) {
        return Err(format!(
            "Conflicting profiles for '{path}'. Used the first valid numbered clip"
        ));
    }
    file.colors.entry(path).or_insert(color);
    Ok(())
}

fn still(data: &[u8], normal: bool) -> Result<Still> {
    let get = |keys: &[&[u8; 4]]| {
        let bytes = nested(data, keys)?.ok_or("Missing LWO3 image field")?;
        Rd::new(bytes).s0()
    };
    let pic = Still {
        color: Color::read(
            nested(data, &[b"IIMG", b"CLIP", b"CLRS"])?,
            nested(data, &[b"IIMG", b"CLIP", b"CLRA"])?,
        )?,
        settings: sampling::read(data, normal)?,
        normal,
        path: get(&[b"IIMG", b"CLIP", b"STIL", b"    "])?,
        uv: get(&[b"IUVI"])?,
    };
    if pic.path.is_empty() || pic.uv.is_empty() || pic.encode() != data {
        return Err("Expected a supported UV still image".into());
    }
    Ok(pic)
}

#[derive(Default)]
struct Translated {
    surface: Surface,
    srgb_float: bool,
    sampling: BTreeMap<String, crate::interchange::lwo_write::image::Sampling>,
    utility: utility::Graph,
}

impl Translated {
    fn full_backgrounds(&self) -> impl Iterator<Item = (crate::openpbr::Param, [f64; 3])> + '_ {
        self.images.iter().filter_map(|(param, src)| {
            let super::Src::Layers {
                under: Some(bg),
                layers,
            } = src
            else {
                return None;
            };
            if !matches!(layers.as_slice(), [(_, _, 1.)]) {
                return None;
            }
            let value = match *bg.as_slice() {
                [v] => [v; 3],
                [r, g, b] => [r, g, b],
                _ => return None,
            };
            Some((*param, value))
        })
    }
}
impl std::ops::Deref for Translated {
    type Target = Surface;
    fn deref(&self) -> &Surface {
        &self.surface
    }
}
impl std::ops::DerefMut for Translated {
    fn deref_mut(&mut self) -> &mut Surface {
        &mut self.surface
    }
}

// A qualified still refers to that path. A moved object with a missing
// picture must not silently use an unrelated file with the same basename.
// Keep the normal object/content roots and legacy volume or bare names.
fn picture(path: &str, folder: &Path) -> (std::path::PathBuf, bool) {
    let clean = path.replace('\\', "/");
    let file = Path::new(&clean);
    if file.is_absolute() {
        return (file.to_owned(), file.is_file());
    }
    if clean.contains(':')
        || file.has_root()
        || file.parent().is_none_or(|p| p.as_os_str().is_empty())
    {
        return super::picture(path, folder);
    }
    let local = folder.join(file);
    if local.is_file() {
        return (local, true);
    }
    if let Some(content) = folder.parent().map(|root| root.join(file))
        && content.is_file()
    {
        return (content, true);
    }
    (local, false)
}

fn attach(
    surface: &mut Translated,
    pic: Still,
    folder: Option<&Path>,
    wire: &Wire,
    preview: Preview,
) {
    use super::{BlendMode, Img, Src};
    use crate::interchange::lwo_write::image::color::Space;
    use crate::shader_tree::ImageAlpha;
    let path = pic
        .path
        .strip_prefix(':')
        .map(|p| format!("/{p}"))
        .unwrap_or(pic.path);
    let file = if let Some(folder) = folder {
        let (found, exists) = picture(&path, folder);
        if !exists {
            surface.notes.push(format!("Missing LWO3 image '{path}'"));
        }
        found
    } else {
        path.into()
    };
    // LWO3 export uses forward slashes. Match the native spelling also
    // when re-evaluating the graph without the file lookup, or an image
    // resolved beside the object acquires a second ID on Windows.
    #[cfg(windows)]
    let file = std::path::PathBuf::from(file.to_string_lossy().replace('/', "\\"));
    let channel = match wire.output.as_str() {
        "Red" => Some(0),
        "Green" => Some(1),
        "Blue" => Some(2),
        "Alpha" => Some(3),
        _ => None,
    };
    surface.sampling.insert(wire.input.clone(), pic.settings);
    let space = pic.color.picture_space(&wire.input, &wire.output, &file);
    if wire.input == "Color"
        && space == "srgb_texture"
        && crate::interchange::lwo_write::image::color::is_float(&file)
    {
        surface.srgb_float = true;
    }
    let coverage = if preview == Preview::ImageCoverage && matches!(channel, Some(0..=2)) {
        Some(if pic.color.alpha == Some(Space::Srgb) {
            ImageAlpha::PackedSrgb
        } else {
            ImageAlpha::PackedLinear
        })
    } else {
        None
    };
    if coverage == Some(ImageAlpha::PackedLinear) && pic.color.alpha.is_none() {
        surface.notes.push(format!(
            "{}: no alpha override, assumed linear image coverage",
            wire.input
        ));
    } else if coverage == Some(ImageAlpha::PackedSrgb) {
        surface.notes.push(format!(
            "{}: sRGB coverage decoded after sampling. Filtering at transitions can differ",
            wire.input
        ));
    }
    let image = Img {
        file,
        colorspace: Some(space.into()),
        channel,
        coverage,
        scale: 1.,
        invert: false,
        flip: [false; 3],
        negate: [false; 3],
        normal: pic.normal.then_some(1.),
        repeat: pic.settings.repeat,
        rotate: 0.,
        node: wire.from.clone(),
        uv_map: Some(pic.uv),
        offset: [0., 0.],
    };
    let opacity = match wire.input.as_str() {
        "Bump" => 1.,
        "Normal" => {
            if pic.settings.amplitude > 1. {
                surface.notes.push(
                    "Normal strength above 100% retained in source, preview limited to 100%".into(),
                );
            }
            pic.settings.amplitude.min(1.)
        }
        _ => pic.settings.opacity,
    };
    // Layout 2025 Image Color exposes IBGC through picture alpha and
    // outside a Reset tile even when the layer opacity is 100%. Packed
    // RGB data sees its component through the profiled coverage. The
    // separate Alpha output does not expose an IBGC component.
    let under = if wire.input == "Color" {
        Some(pic.settings.background.to_vec())
    } else if pic.settings.uses_background(&wire.output) {
        pic.settings
            .scalar_background(&wire.output)
            .map(|v| vec![v])
    } else {
        None
    };
    let layer = Src::Layers {
        under,
        layers: vec![(image, BlendMode::Normal, opacity)],
    };
    use crate::openpbr::Param;
    let param = match wire.input.as_str() {
        "Roughness" => Param::SpecularRoughness,
        "Metallic" => Param::BaseMetalness,
        "Normal" => Param::GeometryNormal,
        "Bump" => {
            // The preset builder has a separate height slot. Turn it into
            // a bump layer before installing the preset, with zero displacement.
            surface.displacement = Some((layer, 0.));
            return;
        }
        _ => Param::BaseColor,
    };
    surface.images.push((param, layer));
}

fn surface_preset(
    name: &str,
    surface: &Translated,
    size: &dyn Fn(&Path) -> Option<(u32, u32)>,
) -> Result<(crate::preset::Preset, Vec<String>)> {
    use crate::shader_tree::{ImageAlpha, NodeKind, TextureEffect as E, TextureSource};
    let (mut preset, notes) = crate::materialx::import::surface_preset(name, surface, size)?;
    for n in &mut preset.scene.shader_tree.nodes {
        // The MaterialX builder disables bump. Restore the native default
        // for a connected height so it contributes to the combined shader.
        if let Some(bump) = surface.sampling.get("Bump")
            && let NodeKind::Material(m) = &mut n.kind
        {
            m.bump_amplitude =
                crate::shader_tree::MaterialChannels::default().bump_amplitude * bump.amplitude;
        }
        let NodeKind::Texture(t) = &mut n.kind else {
            continue;
        };
        if t.effect == E::Displacement {
            t.effect = E::Bump;
            n.name = format!("{name} Bump");
        }
        let input = match t.effect {
            E::DiffuseColor => "Color",
            E::Roughness => "Roughness",
            E::Metallic => "Metallic",
            E::Bump => "Bump",
            E::Normal => "Normal",
            _ => continue,
        };
        if let Some(sample) = surface.sampling.get(input)
            && let Some(id) = t.locator
            && let Some(item) = preset.scene.items.iter_mut().find(|i| i.id == id)
            && let Some(crate::texture_locator::TextureItem::Locator(l)) = &mut item.texture
        {
            l.tiling = sample.tiling;
        }
        if matches!(t.effect, E::Metallic | E::Roughness | E::Normal | E::Bump)
            && let TextureSource::ImageMap { settings, .. } = &mut t.source
            && settings.alpha == ImageAlpha::Use
        {
            settings.alpha = ImageAlpha::Ignore;
        }
    }
    Ok((preset, notes))
}

fn supported(server: &str, wire: &Wire, principled: bool) -> bool {
    match (server, wire.output.as_str(), wire.input.as_str()) {
        ("Image", "Color", "Color")
        | ("NormalMap", "Normal", "Normal")
        | ("Image", "Bump", "Bump") => true,
        ("Image", "Red" | "Green" | "Blue" | "Alpha" | "Luma", "Roughness" | "Metallic") => {
            principled
        }
        _ => false,
    }
}

fn translate(
    graph: &[u8],
    folder: Option<&Path>,
    colors: &ClipColors,
    preview: Preview,
) -> Result<Translated> {
    let entries = blocks(graph)?;
    let nodes = nodes(find(&entries, b"NNDS").ok_or("No surface nodes")?)?;
    let links = wires(find(&entries, b"NCON").unwrap_or_default())?;
    // Reference names, not the user-facing labels or the order in NNDS,
    // distinguish a live material from older disconnected alternatives.
    let mut roots = links.iter().filter(|w| {
        w.input == "Material" && nodes.get(&w.to).is_some_and(|n| n.server == "Surface")
    });
    let root = roots.next().ok_or("No connected surface material")?;
    if roots.next().is_some() {
        return Err("Ambiguous surface material".into());
    }
    let material = nodes.get(&root.from).ok_or("Missing material node")?;
    let principled = match material.server.as_str() {
        "Standard" => false,
        "Principled BSDF" => true,
        other => return Err(format!("Unsupported material node '{other}'")),
    };
    let mut surface = Translated::default();
    let mut values = channels::read(material.data, principled, &mut surface.notes)?;
    let mut compiler = utility::Compiler::new(&nodes, &links);
    let driven: BTreeSet<_> = links.iter().map(|w| &w.to).collect();
    let active = links.iter().filter(|w| w.to == root.from);
    let mut inputs = BTreeSet::new();
    let duplicates: BTreeSet<_> = active
        .clone()
        .map(|w| &w.input)
        .filter(|key| !inputs.insert(*key))
        .collect();
    // Layout 2025.0.5 saves NSTA 1 even on active surface editors.
    // Its renderer follows connected Scalars for both 0 and 1.
    for wire in active {
        let input = &wire.input;
        if duplicates.contains(input) {
            surface.notes.push(format!(
                "{input}: multiple connections retained as source data only. Used stored material setting"
            ));
            continue;
        }
        let src = nodes.get(&wire.from);
        // A saved pre-translation preview contains the unwired defaults.
        // Comparing it with newly evaluated values would look like an edit
        // and the exporter would disconnect these wires on a no-op save.
        if preview == Preview::Legacy && src.is_some_and(|n| procedural::known(&n.server)) {
            continue;
        }
        if let Some(node) = src
            && supported(&node.server, wire, principled)
            && let Ok(mut pic) = still(node.data, node.server == "NormalMap")
        {
            if driven.contains(&wire.from) {
                surface.notes.push(format!(
                    "{input}: driven image '{}' retained as source data only. Used stored material setting",
                    wire.from
                ));
                continue;
            }
            if let Some(&color) = colors.get(&pic.path)
                && pic.color != color
            {
                surface.notes.push(format!(
                    "{}: using object clip colour settings over differing node settings",
                    wire.input
                ));
                pic.color = color;
            }
            if let Some(note) = pic
                .color
                .note(&wire.input, &wire.output, Path::new(&pic.path))
            {
                surface.notes.push(format!("{}: {note}", wire.input));
            }
            attach(&mut surface, pic, folder, wire, preview);
        } else {
            match compiler.bind(wire, values.get(input).copied()) {
                Ok(value) => {
                    values.insert(input.clone(), value);
                    let server = src.map_or("", |s| s.server.as_str());
                    let how = if server == "Mixer" {
                        "approximated as a linear blend"
                    } else {
                        "converted to a constant"
                    };
                    surface.notes.push(format!("{input}: {server} '{}' {how}", wire.from));
                }
                Err(reason) => surface.notes.push(format!(
                    "{input}: connection from '{}' retained as source data only ({reason}). Used stored material setting",
                    wire.from
                )),
            }
        }
    }
    surface.utility = compiler.graph;
    channels::apply(values, principled, &mut surface);
    Ok(surface)
}
