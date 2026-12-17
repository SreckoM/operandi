//! LightWave object (.lwo) import: LWO2 (LightWave 6 and later), the
//! older LWOB/LWLO (LightWave 5) and LWO3 (including Standard and Principled surfaces).
//!
//! The reading follows the public LightWave object file format
//! documents (an IFF `FORM` of big-endian chunks). It is a general
//! interchange format, not Modo behavior; nothing here claims Modo parity.
//!
//! What comes across:
//! - Each layer (`LAYR`) becomes a mesh item with the layer's name, its
//!   pivot as the item position (the points keep their world place) and
//!   the layer's parent as the item parent. A hidden layer comes in hidden.
//! - Points and polygons. Face polygons stay faces; subpatch polygons
//!   (`PTCH`) come in as Subdivs and Catmull-Clark ones (`SUBD`) as
//!   Catmull-Clark. Curves, bones and metaballs are left out with a note,
//!   as are one- and two-point polygons.
//! - Every UV map (`TXUV`, per point from `VMAP` with per-corner
//!   overrides from `VMAD`) under its own name, weight maps (`WGHT`, and
//!   subpatch weights `MNVW`) as weight maps, selection sets (`PICK`) as
//!   vertex selection sets, morphs (`MORF` relative, `SPOT` absolute) as
//!   relative morphs, and colour maps (`RGB`, `RGBA`) as corner colour
//!   maps. Names are kept exactly, so a later LWO export writes them back.
//! - Surfaces (`SURF`) become shader tree material groups under the
//!   surface's name: colour times diffuse as the base colour, specular,
//!   glossiness as roughness, reflection as metalness, transparency as
//!   transmission with the refraction index, luminosity as emission.
//!   UV-mapped image layers (`BLOK` `IMAP` with `CLIP` stills) on the
//!   colour, luminosity, specular, glossiness and transparency channels
//!   come in as image layers reading their own UV map. A surface's
//!   smoothing angle above zero makes its polygons smooth.
//! - Part tags (`PTAG` `PART`) become polygon parts.
//!
//! LightWave is left-handed with Y up: points come in with Z negated and
//! each polygon's corners reversed after its first (LightWave lists them
//! clockwise from the visible side), then turned to the scene's up axis.
//! Units are metres.
//!
//! Provisional (no spec; recorded in docs/SPECIFICATION_QUESTIONS.md,
//! LWO-Q01..Q05): LightWave colours are read as sRGB; the surface values'
//! mapping to the physically based material is approximate; image
//! layers are stacked in ordinal order with the first at the bottom; LWO3
//! static node values are read in linear space (see lwo/lwo3.rs).

pub(super) mod lwo3;
use super::{UV_MAP, finish_mesh, gltf_io};
use crate::materialx::import::{Img, Src, gltf_surface, surface_preset};
use crate::shader_tree::BlendMode;
use crate::{Face, Mesh, PolygonRepresentation, Result, Scene};
use glam::{DMat3, DVec2, DVec3, DVec4};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// The vertex colour map name used when a colour map has no name.
const COLOR_MAP: &str = "Color";
/// LightWave's defaults for a surface without its own values.
const DEFAULT_COLOUR: [f64; 3] = [200. / 255., 200. / 255., 200. / 255.];

/// Which flavour of the format the file is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Flavour {
    /// LightWave 5 (`LWOB`, layered `LWLO`).
    Lwob,
    /// LightWave 6-2015 (`LWO2`).
    Lwo2,
    /// LightWave 2015 and later (`LWO3`).
    Lwo3,
}

fn flavour(id: &[u8]) -> Option<Flavour> {
    match id {
        b"LWOB" | b"LWLO" => Some(Flavour::Lwob),
        b"LWO2" => Some(Flavour::Lwo2),
        b"LWO3" => Some(Flavour::Lwo3),
        _ => None,
    }
}

// ---------------------------------------------------------------- reading

/// A cursor over big-endian bytes.
#[derive(Clone)]
struct Rd<'a> {
    d: &'a [u8],
    p: usize,
}
impl<'a> Rd<'a> {
    fn new(d: &'a [u8]) -> Self {
        Self { d, p: 0 }
    }
    fn done(&self) -> bool {
        self.p >= self.d.len()
    }
    fn left(&self) -> usize {
        self.d.len().saturating_sub(self.p)
    }
    fn bytes(&mut self, n: usize) -> Result<&'a [u8]> {
        let end = self
            .p
            .checked_add(n)
            .filter(|&e| e <= self.d.len())
            .ok_or("The LightWave object is cut short or damaged")?;
        let s = &self.d[self.p..end];
        self.p = end;
        Ok(s)
    }
    fn u8(&mut self) -> Result<u8> {
        Ok(self.bytes(1)?[0])
    }
    fn u16(&mut self) -> Result<u16> {
        let b = self.bytes(2)?;
        Ok(u16::from_be_bytes([b[0], b[1]]))
    }
    fn i16(&mut self) -> Result<i16> {
        Ok(self.u16()? as i16)
    }
    fn u32(&mut self) -> Result<u32> {
        let b = self.bytes(4)?;
        Ok(u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    }
    fn f32(&mut self) -> Result<f64> {
        Ok(f64::from(f32::from_bits(self.u32()?)))
    }
    fn id(&mut self) -> Result<[u8; 4]> {
        let b = self.bytes(4)?;
        Ok([b[0], b[1], b[2], b[3]])
    }
    fn vec(&mut self) -> Result<DVec3> {
        Ok(DVec3::new(self.f32()?, self.f32()?, self.f32()?))
    }
    /// A variable-length index: two bytes, or four starting 0xFF.
    fn vx(&mut self) -> Result<u32> {
        if self.d.get(self.p) == Some(&0xFF) {
            Ok(self.u32()? & 0x00FF_FFFF)
        } else {
            Ok(u32::from(self.u16()?))
        }
    }
    /// A zero-terminated string padded to an even length.
    fn s0(&mut self) -> Result<String> {
        let rest = &self.d[self.p.min(self.d.len())..];
        let n = rest
            .iter()
            .position(|&b| b == 0)
            .ok_or("A name in the LightWave object isn't terminated")?;
        let s = latin(&rest[..n]);
        self.p += (n + 2) & !1;
        self.p = self.p.min(self.d.len());
        Ok(s)
    }
    fn skip_to_end(&mut self) {
        self.p = self.d.len();
    }
}

/// Text as UTF-8 when it is, else Latin-1 (older LightWave files).
fn latin(b: &[u8]) -> String {
    match std::str::from_utf8(b) {
        Ok(s) => s.to_owned(),
        Err(_) => b.iter().map(|&c| c as char).collect(),
    }
}

fn id_text(id: &[u8; 4]) -> String {
    String::from_utf8_lossy(id).trim().to_owned()
}

/// Chunks with 4-byte (top level) or 2-byte (sub-chunk) sizes, padded
/// to even lengths.
fn chunks(data: &[u8], wide: bool) -> Result<Vec<([u8; 4], &[u8])>> {
    let mut r = Rd::new(data);
    let mut out = Vec::new();
    while r.left() >= if wide { 8 } else { 6 } {
        let id = r.id()?;
        let size = if wide {
            r.u32()? as usize
        } else {
            usize::from(r.u16()?)
        };
        let body = r
            .bytes(size)
            .map_err(|_| format!("The LightWave object's {} chunk is cut short", id_text(&id)))?;
        if size % 2 == 1 && !r.done() {
            r.p += 1;
        }
        out.push((id, body));
    }
    Ok(out)
}

// ---------------------------------------------------------------- model

/// One polygon as read.
#[derive(Clone, Debug)]
struct LFace {
    vertices: Vec<u32>,
    kind: PolygonRepresentation,
    surface: Option<String>,
    part: Option<String>,
}

/// A per-point or per-corner map's values.
#[derive(Clone, Debug, Default)]
struct VMap {
    dim: usize,
    points: BTreeMap<u32, Vec<f64>>,
    /// (point, polygon index in the layer) → values.
    corners: BTreeMap<(u32, usize), Vec<f64>>,
}

#[derive(Clone, Debug, Default)]
struct Layer {
    number: u16,
    name: String,
    hidden: bool,
    pivot: DVec3,
    parent: Option<u16>,
    points: Vec<DVec3>,
    faces: Vec<LFace>,
    /// The latest POLS chunk's polygons, by their index in that chunk:
    /// the layer polygon each became (`None` = left out).
    latest: Vec<Option<usize>>,
    /// (type, name) → values, in file order of first appearance.
    maps: Vec<(([u8; 4], String), VMap)>,
}
impl Layer {
    fn map(&mut self, kind: [u8; 4], name: String, dim: usize) -> &mut VMap {
        let key = (kind, name);
        let at = match self.maps.iter().position(|(k, _)| *k == key) {
            Some(at) => at,
            None => {
                self.maps.push((
                    key,
                    VMap {
                        dim,
                        ..Default::default()
                    },
                ));
                self.maps.len() - 1
            }
        };
        &mut self.maps[at].1
    }
}

/// An image layer of a surface.
#[derive(Clone, Debug)]
struct Block {
    ordinal: Vec<u8>,
    kind: [u8; 4],
    channel: [u8; 4],
    enabled: bool,
    /// LightWave's layer blend (0 normal … 7 additive).
    blend: u16,
    opacity: f64,
    negative: bool,
    /// 5 = UV.
    projection: u16,
    clip: Option<u32>,
    uv: Option<String>,
    wrap: (u16, u16),
}
impl Default for Block {
    fn default() -> Self {
        Self {
            ordinal: Vec::new(),
            kind: *b"IMAP",
            channel: *b"COLR",
            enabled: true,
            blend: 0,
            opacity: 1.,
            negative: false,
            projection: 5,
            clip: None,
            uv: None,
            wrap: (1, 1),
        }
    }
}

/// A surface's settings, LightWave's names.
#[derive(Clone, Debug)]
struct Surf {
    colour: [f64; 3],
    diffuse: f64,
    luminosity: f64,
    specular: f64,
    reflection: f64,
    transparency: f64,
    glossiness: f64,
    refraction: f64,
    smoothing: f64,
    /// A vertex colour map multiplied in: its name.
    vertex_colour: Option<String>,
    blocks: Vec<Block>,
    /// Something in the surface is animated by an envelope.
    enveloped: bool,
}
impl Default for Surf {
    fn default() -> Self {
        Self {
            colour: DEFAULT_COLOUR,
            diffuse: 1.,
            luminosity: 0.,
            specular: 0.,
            reflection: 0.,
            transparency: 0.,
            glossiness: 0.4,
            refraction: 1.,
            smoothing: 0.,
            vertex_colour: None,
            blocks: Vec::new(),
            enveloped: false,
        }
    }
}

/// Everything read from a file, before the scene is built.
#[derive(Debug, Default)]
struct File {
    layers: Vec<Layer>,
    surfaces: BTreeMap<String, Surf>,
    /// Unmodified FORM SURF bodies, keyed like the smoothing settings.
    modern: BTreeMap<String, Vec<u8>>,
    /// Surface names in file order.
    surface_order: Vec<String>,
    clips: BTreeMap<u32, String>,
    colors: lwo3::ClipColors,
    notes: BTreeSet<String>,
}
impl File {
    fn layer(&mut self) -> &mut Layer {
        if self.layers.is_empty() {
            self.layers.push(Layer::default());
        }
        self.layers.last_mut().expect("just made")
    }
}

/// Read the file's chunks into [`File`].
fn parse(bytes: &[u8]) -> Result<File> {
    if bytes.len() < 12 || &bytes[..4] != b"FORM" {
        return Err("This isn't a LightWave object (no FORM header)".into());
    }
    let kind = flavour(&bytes[8..12]).ok_or_else(|| {
        format!(
            "This IFF file is a {}, not a LightWave object",
            id_text(&[bytes[8], bytes[9], bytes[10], bytes[11]])
        )
    })?;
    let size = u32::from_be_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]) as usize;
    let end = (8 + size).min(bytes.len());
    let body = &bytes[12..end.max(12)];
    let mut file = File::default();
    if end < 8 + size {
        file.notes
            .insert("The file is shorter than its header says; read what is there".into());
    }
    match kind {
        Flavour::Lwob => parse_lwob(body, &mut file)?,
        Flavour::Lwo2 | Flavour::Lwo3 => parse_lwo2(body, kind, &mut file)?,
    }
    Ok(file)
}

fn parse_lwo2(body: &[u8], kind: Flavour, file: &mut File) -> Result<()> {
    let mut tags: Vec<String> = Vec::new();
    for (id, data) in chunks(body, true)? {
        let mut r = Rd::new(data);
        match &id {
            b"TAGS" => {
                while !r.done() {
                    tags.push(r.s0()?);
                }
            }
            b"LAYR" => {
                let number = r.u16()?;
                let flags = r.u16()?;
                let pivot = r.vec()?;
                let name = r.s0()?;
                let parent = if r.left() >= 2 {
                    let p = r.i16()?;
                    (p >= 0).then_some(p as u16)
                } else {
                    None
                };
                file.layers.push(Layer {
                    number,
                    name,
                    hidden: flags & 1 != 0,
                    pivot,
                    parent,
                    ..Default::default()
                });
            }
            b"PNTS" => {
                let layer = file.layer();
                layer.points.reserve(data.len() / 12);
                while r.left() >= 12 {
                    let p = r.vec()?;
                    layer.points.push(p);
                }
            }
            b"POLS" => read_polygons(file, &mut r)?,
            b"PTAG" => {
                let kind = r.id()?;
                let layer = file.layer();
                let what = match &kind {
                    b"SURF" => 0,
                    b"PART" => 1,
                    // Sketch colours only tint LightWave's own viewports.
                    b"COLR" => continue,
                    // Smoothing groups have no Operandi equivalent yet.
                    _ => {
                        file.notes
                            .insert(format!("{} polygon tags left out", id_text(&kind)));
                        continue;
                    }
                };
                while !r.done() {
                    let poly = r.vx()? as usize;
                    let tag = usize::from(r.u16()?);
                    let Some(&Some(face)) = layer.latest.get(poly) else {
                        continue;
                    };
                    let name = tags.get(tag).cloned();
                    if what == 0 {
                        layer.faces[face].surface = name;
                    } else {
                        layer.faces[face].part = name.filter(|n| !n.is_empty());
                    }
                }
            }
            b"VMAP" | b"VMAD" => read_map(file, &mut r, &id == b"VMAD")?,
            b"FORM" if kind == Flavour::Lwo3 => match &r.id()? {
                b"CLIP" => {
                    if let Err(reason) = lwo3::read_color(&data[4..], file) {
                        file.notes
                            .insert(format!("LWO3 clip colour settings ignored: {reason}"));
                    }
                }
                b"SURF" => lwo3::read(&data[4..], file)?,
                other => {
                    file.notes
                        .insert(format!("LWO3 {} form left out", id_text(other)));
                }
            },
            b"CLIP" => read_clip(file, &mut r, kind)?,
            b"SURF" => {
                let name = r.s0()?;
                if kind == Flavour::Lwo3 {
                    file.notes.insert(
                        "LightWave 2015+ (LWO3) surface settings aren't read yet; surfaces came in by name with default settings".into(),
                    );
                    file.surfaces.entry(name.clone()).or_default();
                    if !file.surface_order.contains(&name) {
                        file.surface_order.push(name);
                    }
                    continue;
                }
                let source = r.s0()?;
                let mut surf = file.surfaces.get(&source).cloned().unwrap_or_default();
                read_surface(&data[r.p..], &mut surf, &mut file.notes)?;
                if !file.surface_order.contains(&name) {
                    file.surface_order.push(name.clone());
                }
                file.surfaces.insert(name, surf);
            }
            b"BBOX" | b"VMPA" | b"DESC" | b"TEXT" | b"ICON" => {}
            b"ENVL" => {
                file.notes
                    .insert("Envelopes (animated surface values) left out".into());
            }
            _ => {
                file.notes
                    .insert(format!("{} chunks left out", id_text(&id)));
            }
        }
        r.skip_to_end();
    }
    // Surfaces named by polygons but never described keep LightWave's
    // defaults.
    for layer in &file.layers {
        for f in &layer.faces {
            if let Some(s) = &f.surface
                && !file.surfaces.contains_key(s)
            {
                file.surfaces.insert(s.clone(), Surf::default());
                file.surface_order.push(s.clone());
            }
        }
    }
    Ok(())
}

fn read_polygons(file: &mut File, r: &mut Rd<'_>) -> Result<()> {
    let kind = r.id()?;
    let representation = match &kind {
        b"FACE" => Some(PolygonRepresentation::Face),
        b"PTCH" => Some(PolygonRepresentation::Subdivs),
        b"SUBD" => Some(PolygonRepresentation::CatmullClark),
        _ => None,
    };
    let layer = file.layer();
    layer.latest.clear();
    let Some(representation) = representation else {
        file.notes.insert(format!(
            "{} polygons (curves, bones, metaballs or text) left out",
            id_text(&kind)
        ));
        return Ok(());
    };
    let count = layer.points.len();
    let mut bad = false;
    while !r.done() {
        let n = usize::from(r.u16()? & 0x03FF);
        let mut vertices = Vec::with_capacity(n);
        for _ in 0..n {
            let v = r.vx()?;
            bad |= v as usize >= count;
            vertices.push(v);
        }
        if bad {
            return Err("A polygon in the LightWave object refers to a missing point".into());
        }
        if vertices.len() > 1 {
            vertices[1..].reverse();
        }
        layer.latest.push(Some(layer.faces.len()));
        layer.faces.push(LFace {
            vertices,
            kind: representation,
            surface: None,
            part: None,
        });
    }
    Ok(())
}

fn read_map(file: &mut File, r: &mut Rd<'_>, corner: bool) -> Result<()> {
    let kind = r.id()?;
    let dim = usize::from(r.u16()?);
    let name = r.s0()?;
    if dim > 16 {
        return Err(format!(
            "The LightWave map '{name}' has {dim} values per point"
        ));
    }

    let layer = file.layer();
    let points = layer.points.len();
    let latest = layer.latest.clone();
    let map = layer.map(kind, name, dim);
    if map.dim != dim {
        return Err("Inconsistent LightWave vertex map dimensions".into());
    }
    while !r.done() {
        let v = r.vx()?;
        let poly = if corner { Some(r.vx()? as usize) } else { None };
        let mut values = Vec::with_capacity(dim);
        for _ in 0..dim {
            values.push(r.f32()?);
        }
        if v as usize >= points {
            continue;
        }
        match poly {
            None => {
                map.points.insert(v, values);
            }
            Some(p) => {
                if let Some(&Some(face)) = latest.get(p) {
                    map.corners.insert((v, face), values);
                }
            }
        }
    }
    Ok(())
}

fn read_clip(file: &mut File, r: &mut Rd<'_>, kind: Flavour) -> Result<()> {
    let index = r.u32()?;
    if kind == Flavour::Lwo3 {
        // LWO3 sub-chunk sizes aren't the LWO2 ones.
        if let Some(name) = find_still_lwo3(r.d.get(r.p..).unwrap_or_default()) {
            file.clips.insert(index, name);
        }
        return Ok(());
    }
    let rest = &r.d[r.p..];
    for (sub, d) in chunks(rest, false)? {
        let mut s = Rd::new(d);
        match &sub {
            b"STIL" => {
                file.clips.insert(index, s.s0()?);
            }
            b"ISEQ" => {
                let _digits = s.u8()?;
                let _flags = s.u8()?;
                let _offset = s.i16()?;
                let _reserved = s.u16()?;
                let start = s.i16()?;
                let _end = s.i16()?;
                let prefix = s.s0()?;
                let suffix = s.s0()?;
                file.clips
                    .insert(index, format!("{prefix}{start:03}{suffix}"));
                file.notes
                    .insert("Image sequences come in as their first picture".into());
            }
            b"XREF" => {
                let other = s.u32()?;
                if let Some(name) = file.clips.get(&other).cloned() {
                    file.clips.insert(index, name);
                }
            }
            _ => {}
        }
    }
    Ok(())
}

/// An LWO3 clip's still picture name: the first `STIL` record's string.
fn find_still_lwo3(d: &[u8]) -> Option<String> {
    let at = d.windows(4).position(|w| w == b"STIL")?;
    // STIL, then a 2- or 4-byte size, then the name.
    for skip in [6, 8] {
        let start = at + skip;
        if let Some(rest) = d.get(start..)
            && let Some(n) = rest.iter().position(|&b| b == 0)
            && n > 0
            && rest[..n].iter().all(|&b| b >= 0x20)
        {
            return Some(latin(&rest[..n]));
        }
    }
    None
}

/// An LWO2 `SURF` chunk's sub-chunks.
fn read_surface(data: &[u8], s: &mut Surf, notes: &mut BTreeSet<String>) -> Result<()> {
    for (id, d) in chunks(data, false)? {
        let mut r = Rd::new(d);
        // A value then its envelope index (0 = none).
        let value = |r: &mut Rd<'_>, s: &mut Surf| -> Result<f64> {
            let v = r.f32()?;
            if r.left() >= 2 && r.vx()? != 0 {
                s.enveloped = true;
            }
            Ok(v)
        };
        match &id {
            b"COLR" => {
                let c = [r.f32()?, r.f32()?, r.f32()?];
                if r.left() >= 2 && r.vx()? != 0 {
                    s.enveloped = true;
                }
                s.colour = c;
            }
            b"DIFF" => s.diffuse = value(&mut r, s)?,
            b"LUMI" => s.luminosity = value(&mut r, s)?,
            b"SPEC" => s.specular = value(&mut r, s)?,
            b"REFL" => s.reflection = value(&mut r, s)?,
            b"TRAN" => s.transparency = value(&mut r, s)?,
            b"GLOS" => s.glossiness = value(&mut r, s)?,
            b"RIND" => s.refraction = value(&mut r, s)?,
            b"SMAN" => s.smoothing = r.f32()?,
            b"VCOL" => {
                let _intensity = value(&mut r, s)?;
                let _kind = r.id()?;
                let name = r.s0()?;
                s.vertex_colour = Some(if name.is_empty() {
                    COLOR_MAP.into()
                } else {
                    name
                });
            }
            b"BLOK" => {
                if let Some(b) = read_block(d, notes)? {
                    s.blocks.push(b);
                }
            }
            b"BUMP" | b"TRNL" | b"SHRP" | b"SIDE" | b"CLRH" | b"CLRF" | b"ADTR" | b"RFOP"
            | b"TROP" | b"RIMG" | b"TIMG" | b"RSAN" | b"RBLR" | b"TBLR" | b"GLOW" | b"GVAL"
            | b"LINE" | b"ALPH" | b"CMNT" | b"NODS" => {}
            _ => {}
        }
    }
    s.blocks.sort_by(|a, b| a.ordinal.cmp(&b.ordinal));
    Ok(())
}

/// A surface `BLOK`: its header then its mapping sub-chunks.
fn read_block(data: &[u8], notes: &mut BTreeSet<String>) -> Result<Option<Block>> {
    let mut b = Block::default();
    let list = chunks(data, false)?;
    let Some(((kind, header), rest)) = list.split_first() else {
        return Ok(None);
    };
    b.kind = *kind;
    let mut h = Rd::new(header);
    let ordinal_start = h.p;
    let _ = h.s0()?;
    b.ordinal = header[ordinal_start..h.p]
        .iter()
        .copied()
        .take_while(|&c| c != 0)
        .collect();
    for (id, d) in chunks(&header[h.p..], false)? {
        let mut r = Rd::new(d);
        match &id {
            b"CHAN" => b.channel = r.id()?,
            b"ENAB" => b.enabled = r.u16()? != 0,
            b"OPAC" => {
                b.blend = r.u16()?;
                b.opacity = r.f32()?;
            }
            b"NEGA" => b.negative = r.u16()? != 0,
            _ => {}
        }
    }
    for (id, d) in rest {
        let mut r = Rd::new(d);
        match id {
            b"PROJ" => b.projection = r.u16()?,
            b"IMAG" => b.clip = Some(r.vx()?),
            b"VMAP" => b.uv = Some(r.s0()?),
            b"WRAP" => b.wrap = (r.u16()?, r.u16()?),
            _ => {}
        }
    }
    if &b.kind != b"IMAP" {
        notes.insert(format!(
            "{} texture layers (procedurals, gradients, shaders) left out",
            id_text(&b.kind)
        ));
        return Ok(None);
    }
    Ok(Some(b))
}

/// LightWave 5: one point list, surfaces by number, fixed surface fields.
fn parse_lwob(body: &[u8], file: &mut File) -> Result<()> {
    let mut names: Vec<String> = Vec::new();
    for (id, data) in chunks(body, true)? {
        let mut r = Rd::new(data);
        match &id {
            b"LAYR" => {
                let number = r.u16()?;
                let flags = r.u16()?;
                let name = r.s0()?;
                file.layers.push(Layer {
                    number,
                    name,
                    hidden: flags & 1 == 0 && flags != 0,
                    ..Default::default()
                });
            }
            b"PNTS" => {
                let layer = file.layer();
                while r.left() >= 12 {
                    let p = r.vec()?;
                    layer.points.push(p);
                }
            }
            b"SRFS" => {
                while !r.done() {
                    names.push(r.s0()?);
                }
            }
            b"POLS" => {
                let layer = file.layer();
                let count = layer.points.len();
                let mut details = 0usize;
                while r.left() >= 2 {
                    let n = usize::from(r.u16()?);
                    let mut vertices = Vec::with_capacity(n);
                    for _ in 0..n {
                        let v = u32::from(r.u16()?);
                        if v as usize >= count {
                            return Err(
                                "A polygon in the LightWave object refers to a missing point"
                                    .into(),
                            );
                        }
                        vertices.push(v);
                    }
                    let mut surface = r.i16()?;
                    if surface < 0 {
                        surface = surface.saturating_neg();
                        let _ = r.u16()?;
                        details += 1;
                    }
                    if vertices.len() > 1 {
                        vertices[1..].reverse();
                    }
                    let name = usize::try_from(surface)
                        .ok()
                        .and_then(|s| s.checked_sub(1))
                        .and_then(|s| names.get(s).cloned());
                    layer.faces.push(LFace {
                        vertices,
                        kind: PolygonRepresentation::Face,
                        surface: name,
                        part: None,
                    });
                }
                if details > 0 {
                    file.notes
                        .insert("Detail polygons came in as ordinary polygons".into());
                }
            }
            b"SURF" => {
                let name = r.s0()?;
                let mut s = Surf::default();
                for (sub, d) in chunks(&data[r.p..], false)? {
                    let mut q = Rd::new(d);
                    let fixed = |q: &mut Rd<'_>| -> Result<f64> { Ok(f64::from(q.u16()?) / 256.) };
                    match &sub {
                        b"COLR" => {
                            let c = q.bytes(3)?;
                            s.colour = [c[0], c[1], c[2]].map(|v| f64::from(v) / 255.);
                        }
                        b"FLAG" => {
                            if q.u16()? & 4 != 0 && s.smoothing == 0. {
                                s.smoothing = 89.5f64.to_radians();
                            }
                        }
                        b"LUMI" => s.luminosity = fixed(&mut q)?,
                        b"DIFF" => s.diffuse = fixed(&mut q)?,
                        b"SPEC" => s.specular = fixed(&mut q)?,
                        b"REFL" => s.reflection = fixed(&mut q)?,
                        b"TRAN" => s.transparency = fixed(&mut q)?,
                        b"VLUM" => s.luminosity = q.f32()?,
                        b"VDIF" => s.diffuse = q.f32()?,
                        b"VSPC" => s.specular = q.f32()?,
                        b"VRFL" => s.reflection = q.f32()?,
                        b"VTRN" => s.transparency = q.f32()?,
                        b"GLOS" => {
                            let g = f64::from(q.u16()?).max(1.);
                            s.glossiness = (g.log2() / 10.).clamp(0., 1.);
                        }
                        b"RIND" => s.refraction = q.f32()?,
                        b"SMAN" => s.smoothing = q.f32()?.to_radians(),
                        b"CTEX" | b"DTEX" | b"STEX" | b"RTEX" | b"TTEX" | b"LTEX" | b"BTEX" => {
                            file.notes.insert(
                                "LightWave 5 surface textures left out; surfaces keep their colours".into(),
                            );
                        }
                        _ => {}
                    }
                }
                if !file.surface_order.contains(&name) {
                    file.surface_order.push(name.clone());
                }
                file.surfaces.insert(name, s);
            }
            b"CRVS" | b"PCHS" => {
                file.notes
                    .insert("LightWave 5 curves and patches left out".into());
            }
            _ => {}
        }
    }
    for layer in &file.layers {
        for f in &layer.faces {
            if let Some(s) = &f.surface
                && !file.surfaces.contains_key(s)
            {
                file.surfaces.insert(s.clone(), Surf::default());
                file.surface_order.push(s.clone());
            }
        }
    }
    Ok(())
}

// ---------------------------------------------------------------- scene

/// LightWave's left-handed point in Operandi's right-handed space, turned
/// to the scene's up axis.
fn point(p: DVec3, turn: DMat3) -> DVec3 {
    turn * DVec3::new(p.x, p.y, -p.z)
}

/// Read a LightWave object into a new scene.
pub(super) fn import(
    bytes: &[u8],
    path: &Path,
    turn: DMat3,
    notes: &mut Vec<String>,
) -> Result<Scene> {
    let mut scene = Scene::default();
    let mut more = BTreeSet::new();
    let placed = add_object(&mut scene, bytes, path, turn, &mut more)?;
    let first = placed.iter().find(|p| p.has_faces).map(|p| p.item);
    if first.is_none() {
        return Err("The file has no polygons to import; current document preserved".into());
    }
    scene.select_item(first);
    scene.validate()?;
    notes.extend(more);
    Ok(scene)
}

/// File-level map checks needed before converting a deformer. The mesh
/// reader can keep useful partial maps which cannot drive a whole rig.
#[derive(Debug, Default)]
pub(super) struct RigMaps {
    pub unsafe_weights: BTreeSet<String>,
    pub relative: BTreeSet<String>,
}

impl RigMaps {
    fn from_layer(layer: &Layer) -> Self {
        let mut out = Self::default();
        let mut absolute = BTreeSet::new();
        for ((kind, label), map) in &layer.maps {
            let complete = |width| {
                map.dim == width
                    && map.corners.is_empty()
                    && map.points.iter().all(|(&i, row)| {
                        (i as usize) < layer.points.len()
                            && row.len() == width
                            && row.iter().all(|v| v.is_finite())
                    })
            };
            match kind {
                b"MNVW" | b"WGHT" if kind == b"MNVW" || !complete(1) => {
                    out.unsafe_weights.insert(if label.is_empty() {
                        id_text(kind)
                    } else {
                        label.clone()
                    });
                }
                b"MORF" if !label.is_empty() && complete(3) => {
                    out.relative.insert(label.clone());
                }
                b"SPOT" => {
                    absolute.insert(label.clone());
                }
                _ => {}
            }
        }
        out.relative.retain(|label| !absolute.contains(label));
        out
    }
}

/// A layer that became an item.
#[derive(Clone, Debug)]
pub(super) struct Placed {
    /// The layer's number in the file (`LAYR`).
    pub number: u16,
    /// Its place among the file's layers, from 0.
    pub order: usize,
    pub item: u64,
    /// The layer's pivot (scene space): the item's position before any
    /// parent is subtracted.
    pub pivot: DVec3,
    pub has_faces: bool,
    // The scene reader must not assign a morph by compacted indices, or
    // mistake a partial map (including corner overrides) for skin weights.
    pub source_points: usize,
    pub rig_maps: std::sync::Arc<RigMaps>,
}

/// Add a LightWave object's surfaces and layers to `scene` (each layer an
/// item, parented as the file says). Layers with no polygons are left out
/// unless another layer is under them.
pub(super) fn add_object(
    scene: &mut Scene,
    bytes: &[u8],
    path: &Path,
    turn: DMat3,
    notes: &mut BTreeSet<String>,
) -> Result<Vec<Placed>> {
    add_layers(scene, bytes, path, turn, notes, true)
}

/// Layout stores the pivot separately from the layer's raw points. Keep
/// points in file space so that instances can use different scene pivots
/// without copying the mesh. Standalone LWO and Link reads stay centered.
pub(super) fn add_scene_object(
    scene: &mut Scene,
    bytes: &[u8],
    path: &Path,
    turn: DMat3,
    notes: &mut BTreeSet<String>,
) -> Result<Vec<Placed>> {
    add_layers(scene, bytes, path, turn, notes, false)
}

fn add_layers(
    scene: &mut Scene,
    bytes: &[u8],
    path: &Path,
    turn: DMat3,
    notes: &mut BTreeSet<String>,
    center_layers: bool,
) -> Result<Vec<Placed>> {
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "Mesh".into());
    let mut file = parse(bytes)?;
    let folder = path.parent().map(Path::to_path_buf).unwrap_or_default();
    let mut found_pictures: BTreeMap<u32, Option<PathBuf>> = BTreeMap::new();
    // Material groups, in the file's surface order.
    for name in file.surface_order.clone() {
        if let Some(data) = file.modern.get(&name) {
            lwo3::install(scene, &name, data, &folder, &file.colors, &mut file.notes)?;
            continue;
        }
        let surf = file.surfaces[&name].clone();
        surface(
            scene,
            &name,
            &surf,
            &file.clips,
            &folder,
            &mut found_pictures,
            &mut file.notes,
        )?;
    }
    let single = file.layers.len() == 1;
    let parents: BTreeSet<u16> = file.layers.iter().filter_map(|l| l.parent).collect();
    let mut placed: Vec<Placed> = Vec::new();
    let mut wanted_parents: Vec<(u64, u16)> = Vec::new();
    let layers = std::mem::take(&mut file.layers);
    for (n, layer) in layers.into_iter().enumerate() {
        let name = if !layer.name.trim().is_empty() {
            layer.name.clone()
        } else if single {
            stem.clone()
        } else {
            format!("Layer {}", layer.number.max(n as u16 + 1))
        };
        let pivot = point(layer.pivot, turn);
        let number = layer.number;
        let parent = layer.parent;
        let hidden = layer.hidden;
        let origin = if center_layers { pivot } else { DVec3::ZERO };
        let source_points = layer.points.len();
        let rig_maps = if center_layers {
            RigMaps::default()
        } else {
            RigMaps::from_layer(&layer)
        };
        let mesh = build(layer, &name, origin, turn, &file.surfaces, &mut file.notes)?;
        let has_faces = mesh.as_ref().is_some_and(|m| !m.faces.is_empty());
        if !has_faces && !parents.contains(&number) {
            if mesh.is_some() {
                file.notes.insert(format!("{name}: no polygons; left out"));
            }
            continue;
        }
        scene.new_mesh_named(Some(name))?;
        let item = scene.items.last_mut().expect("new_mesh added an item");
        if let Some(m) = mesh {
            item.mesh = m.into();
        }
        item.visible = !hidden;
        item.transform.translation = pivot;
        let id = item.id;
        placed.push(Placed {
            number,
            order: n,
            item: id,
            pivot,
            has_faces,
            source_points,
            rig_maps: std::sync::Arc::new(rig_maps),
        });
        if let Some(p) = parent {
            wanted_parents.push((id, p));
        }
    }
    for (id, p) in wanted_parents {
        let Some(parent) = placed.iter().find(|l| l.number == p) else {
            continue;
        };
        if parent.item == id || ancestors(scene, parent.item).contains(&id) {
            continue;
        }
        if let Some(item) = scene.items.iter_mut().find(|i| i.id == id) {
            item.parent = Some(parent.item);
            item.transform.translation -= parent.pivot;
        }
    }
    notes.extend(file.notes);
    Ok(placed)
}

fn ancestors(scene: &Scene, mut id: u64) -> Vec<u64> {
    let mut out = Vec::new();
    while let Some(p) = scene.item(id).and_then(|i| i.parent) {
        if out.contains(&p) {
            break;
        }
        out.push(p);
        id = p;
    }
    out
}

/// A layer's kept polygons: (polygon in the file, its corners).
type Kept = Vec<(usize, Vec<u32>)>;

/// Polygons Operandi keeps: repeated neighbouring corners collapse,
/// fewer than three distinct corners are left out.
fn kept_faces(layer: &Layer, name: &str, notes: &mut BTreeSet<String>) -> Kept {
    let mut kept: Vec<(usize, Vec<u32>)> = Vec::new();
    let mut lines = 0usize;
    for (f, face) in layer.faces.iter().enumerate() {
        let mut corners: Vec<u32> = Vec::with_capacity(face.vertices.len());
        for &v in &face.vertices {
            if corners.last() != Some(&v) {
                corners.push(v);
            }
        }
        while corners.len() > 1 && corners.first() == corners.last() {
            corners.pop();
        }
        if corners.iter().collect::<BTreeSet<_>>().len() < 3 {
            lines += 1;
            continue;
        }
        kept.push((f, corners));
    }
    if lines > 0 {
        notes.insert(format!(
            "{name}: {lines} one- or two-point polygon(s) left out"
        ));
    }
    kept
}

/// Only points some polygon uses, in file order: each file point's new
/// index (`u32::MAX` when unused) and the points, relative to `pivot`.
fn used_points(
    layer: &Layer,
    kept: &Kept,
    pivot: DVec3,
    turn: DMat3,
    name: &str,
    notes: &mut BTreeSet<String>,
) -> (Vec<u32>, Vec<DVec3>) {
    let mut remap = vec![u32::MAX; layer.points.len()];
    for (_, c) in kept {
        for &v in c {
            remap[v as usize] = 0;
        }
    }
    let mut points = Vec::new();
    for (i, slot) in remap.iter_mut().enumerate() {
        if *slot == 0 {
            *slot = points.len() as u32;
            points.push(point(layer.points[i], turn) - pivot);
        }
    }
    let stray = layer.points.len() - points.len();
    if stray > 0 {
        notes.insert(format!("{name}: {stray} point(s) no polygon uses left out"));
    }
    (remap, points)
}

/// The mesh's points and polygons, before its maps.
fn base_mesh(
    layer: &Layer,
    kept: &Kept,
    remap: &[u32],
    points: Vec<DVec3>,
    surfaces: &BTreeMap<String, Surf>,
) -> Mesh {
    let faces: Vec<Face> = kept
        .iter()
        .map(|(f, corners)| {
            let face = &layer.faces[*f];
            let smooth = face
                .surface
                .as_ref()
                .and_then(|s| surfaces.get(s))
                .is_some_and(|s| s.smoothing > 0.);
            Face {
                vertices: corners.iter().map(|&v| remap[v as usize]).collect(),
                uv: None,
                material: face
                    .surface
                    .clone()
                    .unwrap_or_else(|| crate::material::DEFAULT_MATERIAL.into()),
                smooth,
                part: face.part.clone(),
                material_label: None,
            }
        })
        .collect();
    let representations: Vec<PolygonRepresentation> =
        kept.iter().map(|(f, _)| layer.faces[*f].kind).collect();
    let mut mesh = Mesh {
        vertices: points,
        faces: faces.into(),
        ..Default::default()
    };
    if representations
        .iter()
        .any(|r| *r != PolygonRepresentation::Face)
    {
        mesh.attributes.representations = representations;
    }
    mesh
}

/// The mesh keeps its maps in the order the layer lists them (VMO-02),
/// under the names `add` gave them.
fn record_map_order(mesh: &mut Mesh, maps: &[(([u8; 4], String), VMap)]) {
    use crate::statistics::MapKind;
    let listed: Vec<(MapKind, String)> = maps
        .iter()
        .filter_map(|((kind, name), _)| {
            let k = match kind {
                b"TXUV" => MapKind::Uv,
                b"WGHT" => MapKind::Weight,
                b"MORF" | b"SPOT" => MapKind::Morph,
                b"RGB " | b"RGBA" => MapKind::Color,
                b"NORM" => MapKind::Normal,
                _ => return None,
            };
            let label = match (name.is_empty(), k) {
                (false, _) => name.clone(),
                (true, MapKind::Uv) => UV_MAP.to_owned(),
                (true, _) => id_text(kind),
            };
            Some((k, label))
        })
        .collect();
    crate::scene_items::vertex_map_order::record_file_orders(mesh, &listed);
}

fn kept_points<'m>(map: &'m VMap, remap: &[u32]) -> BTreeMap<u32, &'m Vec<f64>> {
    map.points
        .iter()
        .filter(|(v, _)| remap[**v as usize] != u32::MAX)
        .map(|(v, values)| (remap[*v as usize], values))
        .collect()
}

/// What reading a layer's vertex maps needs.
struct Maps<'a> {
    layer: &'a Layer,
    kept: &'a Kept,
    remap: &'a [u32],
    name: &'a str,
    pivot: DVec3,
    turn: DMat3,
}

impl Maps<'_> {
    /// Per corner: the corner override, else the point's value.
    fn corner_rows(&self, map: &VMap) -> Vec<Vec<Option<Vec<f64>>>> {
        let kept = self.kept;
        kept.iter()
            .map(|(f, corners)| {
                corners
                    .iter()
                    .map(|&v| {
                        map.corners
                            .get(&(v, *f))
                            .or_else(|| map.points.get(&v))
                            .cloned()
                    })
                    .collect()
            })
            .collect()
    }

    // A VMAD seam overrides only this polygon's corner. The same handedness
    // change as the positions applies, without translating by the layer pivot.
    fn add_normals(&self, mesh: &mut Mesh, map: &VMap, label: String) {
        let rows: Vec<crate::NormalRow> = self
            .corner_rows(map)
            .into_iter()
            .map(|row| {
                row.into_iter()
                    .map(|value| {
                        value.and_then(|v| point(DVec3::from_slice(&v), self.turn).try_normalize())
                    })
                    .collect()
            })
            .collect();
        if rows.iter().any(|r| r.iter().any(|v| v.is_some())) {
            if !mesh.attributes.corner_normals.contains_key(&label) {
                mesh.attributes.normal_map_order.push(label.clone());
            }
            mesh.attributes.corner_normals.insert(label, rows);
        }
    }

    /// Adds the layer's UV, weight, selection, morph and colour maps to
    /// `mesh`, with a note for everything left out.
    fn add(&self, mesh: &mut Mesh, notes: &mut BTreeSet<String>) {
        let (layer, name, pivot, turn) = (self.layer, self.name, self.pivot, self.turn);
        let corner_rows = |map: &VMap| self.corner_rows(map);
        let per_point = |map| kept_points(map, self.remap);
        let mut first_uv = None;
        let mut dropped = BTreeSet::new();
        for ((kind, map_name), map) in &layer.maps {
            let label = if map_name.is_empty() {
                id_text(kind)
            } else {
                map_name.clone()
            };
            match kind {
                b"TXUV" if map.dim >= 2 => {
                    let rows: Vec<Vec<Option<DVec2>>> = corner_rows(map)
                        .into_iter()
                        .map(|r| {
                            r.into_iter()
                                .map(|c| {
                                    c.map(|c| DVec2::new(c[0], c[1])).filter(|u| u.is_finite())
                                })
                                .collect()
                        })
                        .collect();
                    if rows.iter().flatten().any(Option::is_some) {
                        let label = if map_name.is_empty() {
                            UV_MAP.to_owned()
                        } else {
                            map_name.clone()
                        };
                        first_uv.get_or_insert(label.clone());
                        mesh.uv_maps.insert(label, rows);
                    }
                }
                b"WGHT" | b"MNVW" if map.dim >= 1 => {
                    if !map.corners.is_empty() {
                        notes.insert(format!(
                            "{name}: per-polygon values of weight map '{label}' left out"
                        ));
                    }
                    let values: BTreeMap<u32, f64> = per_point(map)
                        .into_iter()
                        .map(|(v, w)| (v, w[0]))
                        .filter(|(_, w)| w.is_finite())
                        .collect();
                    if kind == b"MNVW" {
                        notes.insert(format!(
                            "{name}: subpatch weight map '{label}' kept as a weight map"
                        ));
                    }
                    mesh.attributes.point_weights.insert(label, values);
                }
                b"PICK" => {
                    let set: BTreeSet<u32> = per_point(map).into_keys().collect();
                    if mesh.attributes.vertex_sets.len() < 1024 {
                        mesh.attributes.vertex_sets.insert(label, set);
                    } else {
                        dropped.insert("selection sets past 1,024");
                    }
                }
                b"MORF" | b"SPOT" if map.dim >= 3 => {
                    if mesh.attributes.relative_morphs.len() >= 64 {
                        dropped.insert("morphs past 64");
                        continue;
                    }
                    if !map.corners.is_empty() {
                        notes.insert(format!(
                            "{name}: per-polygon values of morph '{label}' left out"
                        ));
                    }
                    let mut deltas = BTreeMap::new();
                    for (v, d) in per_point(map) {
                        let value = DVec3::new(d[0], d[1], d[2]);
                        // A relative morph moves by the turned delta; an
                        // absolute one is a place, so its delta is from the
                        // point's own place.
                        let delta = if kind == b"MORF" {
                            point(value, turn)
                        } else {
                            point(value, turn) - pivot - mesh.vertices[v as usize]
                        };
                        if delta.is_finite() && delta != DVec3::ZERO {
                            deltas.insert(v, delta);
                        }
                    }
                    mesh.attributes.relative_morphs.insert(label, deltas);
                }
                b"RGB " | b"RGBA" if map.dim >= 3 => {
                    if mesh.attributes.corner_colors.len() >= 64 {
                        dropped.insert("colour maps past 64");
                        continue;
                    }
                    let rows: Vec<Vec<Option<DVec4>>> = corner_rows(map)
                        .into_iter()
                        .map(|r| {
                            r.into_iter()
                                .map(|c| {
                                    c.map(|c| {
                                        DVec4::new(
                                            c[0],
                                            c[1],
                                            c[2],
                                            c.get(3).copied().unwrap_or(1.),
                                        )
                                    })
                                    .filter(|c| c.is_finite())
                                })
                                .collect()
                        })
                        .collect();
                    if rows.iter().flatten().any(Option::is_some) {
                        mesh.attributes.corner_colors.insert(label, rows);
                    }
                }
                b"NORM" if map.dim == 3 => self.add_normals(mesh, map, label),
                _ => {
                    notes.insert(format!("{name}: {} map '{label}' left out", id_text(kind)));
                }
            }
        }
        for d in dropped {
            notes.insert(format!("{name}: {d} left out"));
        }
        if let Some(uv) = first_uv {
            mesh.attributes.current_uv_map = Some(uv);
        }
        record_map_order(mesh, &layer.maps);
    }
}

/// One layer's mesh, its points relative to the layer's pivot.
fn build(
    layer: Layer,
    name: &str,
    pivot: DVec3,
    turn: DMat3,
    surfaces: &BTreeMap<String, Surf>,
    notes: &mut BTreeSet<String>,
) -> Result<Option<Mesh>> {
    if layer.points.is_empty() && layer.faces.is_empty() {
        return Ok(None);
    }
    if let Some(e) = crate::mesh_too_big(layer.points.len(), layer.faces.len()) {
        notes.insert(format!("{name}: left out. {e}"));
        return Ok(None);
    }
    if layer.points.iter().any(|p| !p.is_finite()) {
        return Err(format!("{name}: non-finite point coordinates"));
    }
    let kept = kept_faces(&layer, name, notes);
    let (remap, points) = used_points(&layer, &kept, pivot, turn, name, notes);
    let mut mesh = base_mesh(&layer, &kept, &remap, points, surfaces);
    let maps = Maps {
        layer: &layer,
        kept: &kept,
        remap: &remap,
        name,
        pivot,
        turn,
    };
    maps.add(&mut mesh, notes);
    let mut more = Vec::new();
    finish_mesh(&mut mesh, name, &mut more)?;
    notes.extend(more);
    Ok(Some(mesh))
}

/// A surface as a shader tree material group (or plain settings when
/// that fails).
fn surface(
    scene: &mut Scene,
    name: &str,
    s: &Surf,
    clips: &BTreeMap<u32, String>,
    folder: &Path,
    found: &mut BTreeMap<u32, Option<PathBuf>>,
    notes: &mut BTreeSet<String>,
) -> Result<()> {
    if name.is_empty() {
        return Ok(());
    }
    let lin = |c: [f64; 3]| c.map(|v| crate::colour_math::srgb_to_linear(v.clamp(0., 1.)));
    let colour = lin(s.colour);
    let diffuse = s.diffuse.clamp(0., 1.);
    let unit = |v: f64| v.clamp(0., 1.);
    let mut inputs: BTreeMap<String, Src> = BTreeMap::new();
    inputs.insert(
        "base_color".into(),
        Src::Const(colour.map(|c| c * diffuse).to_vec()),
    );
    inputs.insert("metallic".into(), Src::Const(vec![unit(s.reflection)]));
    inputs.insert(
        "roughness".into(),
        Src::Const(vec![unit(1. - s.glossiness)]),
    );
    inputs.insert("specular".into(), Src::Const(vec![unit(s.specular)]));
    if s.transparency > 0. {
        inputs.insert(
            "transmission".into(),
            Src::Const(vec![unit(s.transparency)]),
        );
        if s.refraction >= 1. && s.refraction.is_finite() {
            inputs.insert("ior".into(), Src::Const(vec![s.refraction]));
        }
    }
    if s.luminosity > 0. {
        inputs.insert(
            "emissive".into(),
            Src::Const(colour.map(|c| c * s.luminosity.max(0.)).to_vec()),
        );
    }
    if s.enveloped {
        notes.insert(format!(
            "{name}: animated surface values read at their first value"
        ));
    }
    if s.vertex_colour.is_some() {
        notes.insert(format!(
            "{name}: its vertex colour map is kept on the mesh (not yet multiplied into the material)"
        ));
    }
    image_layers(&mut inputs, name, &s.blocks, clips, folder, found, notes);
    let made = gltf_surface(inputs).and_then(|surface| {
        let size = |p: &Path| {
            crate::node_graph::picture_size(p)
                .ok()
                .or_else(|| (!p.is_file()).then_some((1, 1)))
        };
        surface_preset(name, &surface, &size)
    });
    match made {
        Ok((preset, more)) => {
            crate::preset::add_material_group(scene, &preset.scene, name)?;
            for n in more {
                notes.insert(format!("{name}: {n}"));
            }
        }
        Err(e) => {
            notes.insert(format!("{name}: {e}; kept its colour only"));
            scene.materials.insert(
                gltf_io::material_key(name).to_owned(),
                crate::Material {
                    color: colour,
                    diffuse,
                    specular: unit(s.specular),
                    smoothing: s.smoothing > 0.,
                    ..Default::default()
                },
            );
        }
    }
    Ok(())
}

fn image_layers(
    inputs: &mut BTreeMap<String, Src>,
    name: &str,
    blocks: &[Block],
    clips: &BTreeMap<u32, String>,
    folder: &Path,
    found: &mut BTreeMap<u32, Option<PathBuf>>,
    notes: &mut BTreeSet<String>,
) {
    let unit = |v: f64| v.clamp(0., 1.);
    for b in blocks.iter().filter(|b| b.enabled) {
        let (input, scalar, invert) = match &b.channel {
            b"COLR" => ("base_color", false, false),
            b"LUMI" => ("emissive", false, false),
            b"SPEC" => ("specular", true, false),
            b"GLOS" => ("roughness", true, true),
            b"REFL" => ("metallic", true, false),
            b"TRAN" => ("transmission", true, false),
            other => {
                notes.insert(format!("{name}: {} image layer left out", id_text(other)));
                continue;
            }
        };
        if b.projection != 5 {
            notes.insert(format!(
                "{name}: image layers projected without a UV map (planar, cylindrical, spherical, cubic, front) left out"
            ));
            continue;
        }
        let Some(clip) = b.clip else {
            continue;
        };
        let file = found
            .entry(clip)
            .or_insert_with(|| {
                clips.get(&clip).map(|f| {
                    let (path, there) = picture(f, folder);
                    if !there {
                        notes.insert(format!(
                            "Picture '{f}' wasn't found beside the file; it shows as missing"
                        ));
                    }
                    path
                })
            })
            .clone();
        let Some(file) = file else {
            continue;
        };
        if b.wrap != (1, 1) {
            notes.insert(format!("{name}: image wrap read as Repeat"));
        }
        let img = Img {
            file,
            colorspace: Some(if scalar { "lin_rec709" } else { "srgb_texture" }.into()),
            channel: scalar.then_some(0),
            coverage: None,
            scale: 1.,
            invert: invert != b.negative,
            flip: [false; 3],
            negate: [false; 3],
            normal: None,
            repeat: [1., 1.],
            rotate: 0.,
            node: format!("{name} {}", id_text(&b.channel)),
            uv_map: b.uv.clone().filter(|u| !u.is_empty()),
            offset: [0., 0.],
        };
        let blend = match b.blend {
            0 => BlendMode::Normal,
            1 => BlendMode::Subtract,
            2 => BlendMode::Difference,
            3 => BlendMode::Multiply,
            4 => BlendMode::Divide,
            7 => BlendMode::Add,
            _ => {
                notes.insert(format!(
                    "{name}: an image layer's blend (alpha or displacement) read as Normal"
                ));
                BlendMode::Normal
            }
        };
        let opacity = unit(b.opacity);
        let slot = inputs.remove(input);
        let next = match slot {
            Some(Src::Layers { under, mut layers }) => {
                layers.push((img, blend, opacity));
                Src::Layers { under, layers }
            }
            Some(Src::Const(c)) => {
                let plain = blend == BlendMode::Normal && opacity >= 1.;
                Src::Layers {
                    under: (!plain).then_some(c),
                    layers: vec![(img, blend, opacity)],
                }
            }
            _ => Src::Layers {
                under: None,
                layers: vec![(img, blend, opacity)],
            },
        };
        inputs.insert(input.into(), next);
    }
}

/// Where a clip's picture is: as written, beside the object, in the
/// content folder above it, or in an Images folder; `false` when none
/// exists (the name beside the object is used).
fn picture(name: &str, folder: &Path) -> (PathBuf, bool) {
    let clean = name.replace('\\', "/");
    // LightWave writes Amiga-style "Volume:dir/file" for some paths.
    let clean = match clean.split_once(':') {
        Some((volume, rest)) if volume.len() > 1 && !rest.starts_with('/') => rest.to_owned(),
        _ => clean,
    };
    let given = PathBuf::from(&clean);
    let base = given
        .file_name()
        .map(PathBuf::from)
        .unwrap_or_else(|| given.clone());
    let up = folder.parent().map(Path::to_path_buf);
    let mut tries = vec![given.clone()];
    if given.is_relative() {
        tries.push(folder.join(&given));
        if let Some(up) = &up {
            tries.push(up.join(&given));
        }
    }
    tries.push(folder.join(&base));
    tries.push(folder.join("Images").join(&base));
    if let Some(up) = &up {
        tries.push(up.join("Images").join(&base));
    }
    for t in &tries {
        if (t.is_absolute() || t.starts_with(folder)) && t.is_file() {
            return (t.clone(), true);
        }
    }
    (folder.join(base), false)
}
