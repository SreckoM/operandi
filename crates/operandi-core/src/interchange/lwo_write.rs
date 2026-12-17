//! LightWave object (.lwo, LWO2 and LWO3) export.
//!
//! Written from the public LWO2 file format document, and shaped so that
//! [`super::lwo`] reads it back as the same scene:
//! - Every mesh item is a layer under the item's name. The layer's pivot
//!   is the item's world position, and its parent is the nearest mesh
//!   item above it. LightWave layers have no rotation or scale, so the
//!   item's whole world transform is baked into the points (an item that
//!   is only moved keeps its points exactly). Hidden items are written as
//!   hidden layers.
//! - Faces, Subdivs (as subpatches, `PTCH`) and Catmull-Clark (`SUBD`)
//!   polygons, each kind in its own `POLS` chunk. Curves and other
//!   polygon kinds, and polygons of more than 1,023 corners, are left out
//!   with a note.
//! - Every UV map (`TXUV`: a point's first corner value in `VMAP`, any
//!   corner that differs in `VMAD`), weight maps (`WGHT`), vertex
//!   selection sets (`PICK`), relative morphs (`MORF`) and colour maps
//!   (`RGB`/`RGBA`), all under their own names. Material tags become
//!   surfaces and parts part tags.
//! - Each surface's shader tree values (as the renderer sees them): base
//!   colour, metalness as reflection, roughness as glossiness, specular,
//!   transmission with its index, emission as luminosity, and the pictures
//!   on those inputs as UV-mapped image layers.
//!
//! Points go from Operandi's right-handed space to LightWave's
//! left-handed one (Z negated, each polygon's corners reversed after its
//! first) after turning the scene's up axis to Y. Units are metres.
use super::gltf_material::{Flat, flat};
use super::{ExportReport, io_options};
use crate::shader_eval::{Context, Input, Principled};
use crate::statistics::MapKind;
use crate::texture_locator::Tiling;
use crate::{PolygonRepresentation, Result, Scene};
use glam::{DMat3, DVec2, DVec3, DVec4};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub(super) mod image;
pub(super) mod modern;
mod rotation;
mod source;

struct Uv<'a> {
    name: &'a str,
    rows: &'a [Vec<Option<DVec2>>],
    values: BTreeMap<u32, DVec2>,
}

/// The surface written for polygons with no material tag.
const DEFAULT_SURFACE: &str = "Default";

/// Big-endian bytes.
#[derive(Default)]
pub(super) struct W(pub(super) Vec<u8>);
impl W {
    fn u16(&mut self, v: u16) -> &mut Self {
        self.0.extend_from_slice(&v.to_be_bytes());
        self
    }
    fn u32(&mut self, v: u32) -> &mut Self {
        self.0.extend_from_slice(&v.to_be_bytes());
        self
    }
    fn f32(&mut self, v: f64) -> &mut Self {
        self.0
            .extend_from_slice(&(v as f32).to_bits().to_be_bytes());
        self
    }
    fn vec(&mut self, v: DVec3) -> &mut Self {
        self.f32(v.x).f32(v.y).f32(v.z)
    }
    fn id(&mut self, id: &[u8; 4]) -> &mut Self {
        self.0.extend_from_slice(id);
        self
    }
    fn vx(&mut self, v: u32) -> &mut Self {
        if v < 0xFF00 {
            self.u16(v as u16)
        } else {
            self.u32(v | 0xFF00_0000)
        }
    }
    fn s0(&mut self, s: &str) -> &mut Self {
        // A zero byte inside a name would end it early.
        self.0.extend(s.bytes().filter(|&b| b != 0));
        self.0.push(0);
        if self.0.len() % 2 == 1 {
            self.0.push(0);
        }
        self
    }
    /// A top-level chunk (4-byte size).
    pub(super) fn chunk(&mut self, id: &[u8; 4], body: W) {
        self.id(id).u32(body.0.len() as u32);
        let odd = body.0.len() % 2 == 1;
        self.0.extend(body.0);
        if odd {
            self.0.push(0);
        }
    }
    /// A sub-chunk (2-byte size).
    fn sub(&mut self, id: &[u8; 4], body: W) -> Result<()> {
        let len = u16::try_from(body.0.len()).map_err(|_| {
            format!(
                "A LightWave {} record is too long",
                String::from_utf8_lossy(id)
            )
        })?;
        self.id(id).u16(len);
        let odd = body.0.len() % 2 == 1;
        self.0.extend(body.0);
        if odd {
            self.0.push(0);
        }
        Ok(())
    }
}

/// Operandi's point in LightWave's space.
fn to_file(p: DVec3, turn: DMat3) -> DVec3 {
    let q = turn * p;
    DVec3::new(q.x, q.y, -q.z)
}

fn srgb(c: f64) -> f64 {
    crate::colour_math::linear_to_srgb(c.clamp(0., 1.))
}

/// An image layer: channel, scene image id, UV map, wrap, inverted.
type Picture = ([u8; 4], u64, Option<String>, Tiling, bool);

/// One surface, as LightWave values.
struct Surf {
    colour: [f64; 3],
    luminosity: f64,
    specular: f64,
    reflection: f64,
    transparency: f64,
    glossiness: f64,
    refraction: f64,
    smoothing: f64,
    /// (channel, image id, UV map, wrap, negative)
    images: Vec<Picture>,
}

/// How items' places go into the layers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Places {
    /// A standalone object: world points, the item's world position as
    /// the layer pivot, the nearest mesh item above as the parent layer.
    World,
    /// The object of an LWS scene, which holds the transforms: each
    /// layer's points in its item's own space, pivot zero, no parents.
    Local,
}

/// What every step of one export reads.
struct Job<'a> {
    scene: &'a Scene,
    places: Places,
    modern: bool,
    folder: Option<&'a Path>,
    turn: DMat3,
    /// Each mesh item's layer number.
    layer_of: &'a BTreeMap<u64, usize>,
    surfaces: &'a [String],
    parts: &'a [String],
    /// Surface name → (an item using it, any of its polygons smooth).
    users: &'a BTreeMap<String, (u64, bool)>,
    /// Surfaces, then parts.
    tags: &'a [String],
}

impl Job<'_> {
    /// The item's LAYR chunk. Returns its points' transform and whether
    /// that mirrors; counts items whose turn or size is baked in.
    fn layer(
        &self,
        out: &mut W,
        n: usize,
        item: &crate::Item,
        baked: &mut usize,
    ) -> Result<(glam::DMat4, bool)> {
        let scene = self.scene;
        let places = self.places;
        let turn = self.turn;
        let layer_of = self.layer_of;
        let world = match places {
            Places::World => scene.world_matrix(item.id)?,
            Places::Local => glam::DMat4::IDENTITY,
        };
        let (scale, rotation, _) = world.to_scale_rotation_translation();
        if (scale - DVec3::ONE).abs().max_element() > 1e-9
            || rotation.angle_between(glam::DQuat::IDENTITY) > 1e-9
        {
            *baked += 1;
        }
        let mirrored = world.determinant() < 0.;
        let pivot = to_file(world.transform_point3(DVec3::ZERO), turn);
        let mut parent = item.parent;
        while let Some(p) = parent.filter(|p| !layer_of.contains_key(p)) {
            parent = scene.item(p).and_then(|i| i.parent);
        }
        let mut l = W::default();
        l.u16(n as u16)
            .u16(u16::from(!item.visible))
            .vec(pivot)
            .s0(&item.name);
        if places == Places::World
            && let Some(p) = parent.and_then(|p| layer_of.get(&p))
        {
            // The parent slot is signed. A negative number means no parent.
            let parent = i16::try_from(*p).map_err(|_| "LWO parent layer index exceeds 32,767")?;
            l.u16(parent as u16);
        }
        out.chunk(b"LAYR", l);
        Ok((world, mirrored))
    }

    /// The PNTS and BBOX chunks.
    fn points(&self, out: &mut W, mesh: &crate::Mesh, world: glam::DMat4) {
        let turn = self.turn;
        let points: Vec<DVec3> = mesh
            .vertices
            .iter()
            .map(|p| to_file(world.transform_point3(*p), turn))
            .collect();
        let mut pw = W::default();
        for p in &points {
            pw.vec(*p);
        }
        out.chunk(b"PNTS", pw);
        if !points.is_empty() {
            let lo = points.iter().fold(DVec3::splat(f64::MAX), |a, p| a.min(*p));
            let hi = points.iter().fold(DVec3::splat(f64::MIN), |a, p| a.max(*p));
            let mut b = W::default();
            b.vec(lo).vec(hi);
            out.chunk(b"BBOX", b);
        }
    }

    /// Point maps (VMAP): UVs, weights, selection sets, morphs and colours.
    fn point_maps(
        &self,
        out: &mut W,
        mesh: &crate::Mesh,
        world: glam::DMat4,
        uv_points: &[Uv<'_>],
        colour_points: &[(&String, bool, BTreeMap<u32, DVec4>)],
    ) {
        let turn = self.turn;
        for Uv { name, values, .. } in uv_points {
            let mut v = W::default();
            v.id(b"TXUV").u16(2).s0(name);
            for (p, uv) in values {
                v.vx(*p).f32(uv.x).f32(uv.y);
            }
            out.chunk(b"VMAP", v);
        }
        let kept = |kind| crate::scene_items::vertex_map_order::ordered(mesh, kind);
        let weights = kept(MapKind::Weight);
        let weights =
            (weights.iter()).filter_map(|n| mesh.attributes.point_weights.get_key_value(n));
        for (name, values) in weights {
            let mut v = W::default();
            v.id(b"WGHT").u16(1).s0(name);
            for (p, w) in values {
                v.vx(*p).f32(*w);
            }
            out.chunk(b"VMAP", v);
        }
        for (name, set) in &mesh.attributes.vertex_sets {
            let mut v = W::default();
            v.id(b"PICK").u16(0).s0(name);
            for p in set {
                v.vx(*p);
            }
            out.chunk(b"VMAP", v);
        }
        let morphs = kept(MapKind::Morph);
        let morphs =
            (morphs.iter()).filter_map(|n| mesh.attributes.relative_morphs.get_key_value(n));
        for (name, deltas) in morphs {
            let mut v = W::default();
            v.id(b"MORF").u16(3).s0(name);
            for (p, d) in deltas {
                // A delta turns with the item but doesn't move.
                let d = world.transform_vector3(*d);
                v.vx(*p).vec(to_file(d, turn));
            }
            out.chunk(b"VMAP", v);
        }
        for (name, alpha, values) in colour_points {
            let mut v = W::default();
            if *alpha {
                v.id(b"RGBA").u16(4).s0(name);
            } else {
                v.id(b"RGB ").u16(3).s0(name);
            }
            for (p, c) in values {
                v.vx(*p).f32(c.x).f32(c.y).f32(c.z);
                if *alpha {
                    v.f32(c.w);
                }
            }
            out.chunk(b"VMAP", v);
        }
        for (name, values) in &mesh.attributes.point_colors {
            if mesh.attributes.corner_colors.contains_key(name) {
                continue;
            }
            let mut v = W::default();
            v.id(b"RGBA").u16(4).s0(name);
            for (p, c) in values {
                v.vx(*p).f32(c.x).f32(c.y).f32(c.z).f32(c.w);
            }
            out.chunk(b"VMAP", v);
        }
    }

    /// Polygons, a POLS chunk per kind, each with its tags and corner maps
    /// (their polygon numbers count within the chunk). Returns how many
    /// polygons were left out: other kinds, and too many corners.
    fn polygons(
        &self,
        out: &mut W,
        mesh: &crate::Mesh,
        mirrored: bool,
        world: glam::DMat4,
        uv_points: &[Uv<'_>],
        colour_points: &[(&String, bool, BTreeMap<u32, DVec4>)],
    ) -> (usize, usize) {
        let surfaces = self.surfaces;
        let parts = self.parts;
        let tags = self.tags;
        let tag_index = |s: &str| tags.iter().position(|t| t == s).unwrap_or(0) as u16;
        let part_index = |s: &str| surfaces.len() + parts.iter().position(|t| t == s).unwrap_or(0);
        let kinds: [(&[u8; 4], PolygonRepresentation); 3] = [
            (b"FACE", PolygonRepresentation::Face),
            (b"PTCH", PolygonRepresentation::Subdivs),
            (b"SUBD", PolygonRepresentation::CatmullClark),
        ];
        let kind_of = |f: usize| {
            mesh.attributes
                .representations
                .get(f)
                .copied()
                .unwrap_or_default()
        };
        let mut other = 0usize;
        let mut long = 0usize;
        for f in 0..mesh.faces.len() {
            let k = kind_of(f);
            if !kinds.iter().any(|(_, r)| *r == k) {
                other += 1;
            } else if mesh.faces[f].vertices.len() > 0x3FF {
                long += 1;
            }
        }
        for (id, kind) in kinds {
            let faces: Vec<usize> = (0..mesh.faces.len())
                .filter(|&f| kind_of(f) == kind && mesh.faces[f].vertices.len() <= 0x3FF)
                .collect();
            if faces.is_empty() {
                continue;
            }
            let order = |f: usize| -> Vec<usize> {
                // LightWave's corner order: the first, then the rest
                // reversed; a mirroring transform reverses once more.
                let n = mesh.faces[f].vertices.len();
                let mut c: Vec<usize> = (0..n).collect();
                if !mirrored && n > 1 {
                    c[1..].reverse();
                }
                c
            };
            let mut p = W::default();
            p.id(id);
            for &f in &faces {
                let v = &mesh.faces[f].vertices;
                p.u16(v.len() as u16);
                for c in order(f) {
                    p.vx(v[c]);
                }
            }
            out.chunk(b"POLS", p);
            let mut s = W::default();
            s.id(b"SURF");
            for (i, &f) in faces.iter().enumerate() {
                s.vx(i as u32)
                    .u16(tag_index(&surface_name(&mesh.faces[f].material)));
            }
            out.chunk(b"PTAG", s);
            let tagged: Vec<(usize, &String)> = faces
                .iter()
                .enumerate()
                .filter_map(|(i, &f)| {
                    mesh.faces[f]
                        .part
                        .as_ref()
                        .filter(|p| !p.is_empty())
                        .map(|p| (i, p))
                })
                .collect();
            if !tagged.is_empty() {
                let mut s = W::default();
                s.id(b"PART");
                for (i, part) in tagged {
                    s.vx(i as u32).u16(part_index(part) as u16);
                }
                out.chunk(b"PTAG", s);
            }
            if self.modern {
                modern::normals(out, mesh, &faces, world, self.turn);
            }
            corner_maps(out, mesh, &faces, uv_points, colour_points);
        }
        (other, long)
    }

    /// Surfaces and the pictures they use (CLIP and SURF chunks).
    fn surfaces(
        &self,
        out: &mut W,
        notes: &mut BTreeSet<String>,
        rotations: &mut rotation::Plan,
    ) -> Result<()> {
        let scene = self.scene;
        let surfaces = self.surfaces;
        let users = self.users;
        let tree = scene.shading_tree();
        let mut clips: Vec<u64> = Vec::new();
        let mut written = Vec::new();
        let mut stills = BTreeSet::new();
        let mut forms = W::default();
        for name in surfaces {
            let (item, smooth) = users[name];
            let ancestors = scene.item_ancestors(item);
            let locators = scene.locator_frames(item);
            let tag = if name == DEFAULT_SURFACE {
                ""
            } else {
                name.as_str()
            };
            let ctx = Context {
                item,
                ancestors: &ancestors,
                material: tag,
                part: None,
                sets: &[],
                locators: &locators,
            };
            if self.modern {
                let material = source::evaluate(scene, &tree, &ctx, name, rotations, notes);
                stills.extend(modern::surface(
                    &mut forms,
                    name,
                    &material,
                    smooth,
                    scene,
                    notes,
                    self.folder,
                )?);
                continue;
            }
            let principled = tree.evaluate(&ctx).principled();
            let surf = surface_values(&principled, smooth, scene, notes, name);
            for (_, image, ..) in &surf.images {
                if !clips.contains(image) {
                    clips.push(*image);
                }
            }
            written.push((name, surf));
        }
        if self.modern {
            image::color::write_clips(out, stills, notes);
            out.0.extend(forms.0);
            return Ok(());
        }
        for (n, image) in clips.iter().enumerate() {
            let Some(img) = scene.images.iter().find(|i| i.id == *image) else {
                continue;
            };
            let mut c = W::default();
            c.u32(n as u32 + 1);
            let mut still = W::default();
            still.s0(&img.path);
            c.sub(b"STIL", still)?;
            out.chunk(b"CLIP", c);
        }
        for (name, s) in written {
            let mut b = W::default();
            b.s0(name).s0("");
            let sub = |b: &mut W, id: &[u8; 4], value: f64| -> Result<()> {
                let mut v = W::default();
                v.f32(value).vx(0);
                b.sub(id, v)
            };
            let mut c = W::default();
            c.f32(s.colour[0]).f32(s.colour[1]).f32(s.colour[2]).vx(0);
            b.sub(b"COLR", c)?;
            sub(&mut b, b"DIFF", 1.)?;
            sub(&mut b, b"LUMI", s.luminosity)?;
            sub(&mut b, b"SPEC", s.specular)?;
            sub(&mut b, b"REFL", s.reflection)?;
            sub(&mut b, b"TRAN", s.transparency)?;
            sub(&mut b, b"GLOS", s.glossiness)?;
            sub(&mut b, b"RIND", s.refraction)?;
            let mut m = W::default();
            m.f32(s.smoothing);
            b.sub(b"SMAN", m)?;
            for (n, (channel, image, uv, wrap, negative)) in s.images.iter().enumerate() {
                let Some(clip) = clips.iter().position(|c| c == image) else {
                    continue;
                };
                b.sub(
                    b"BLOK",
                    block(n, channel, clip as u32 + 1, uv.as_deref(), *wrap, *negative)?,
                )?;
            }
            out.chunk(b"SURF", b);
        }
        Ok(())
    }
}

/// Corner maps (VMAD) of one POLS chunk: the UVs and colours that differ
/// from their point's value.
fn corner_maps(
    out: &mut W,
    mesh: &crate::Mesh,
    faces: &[usize],
    uv_points: &[Uv<'_>],
    colour_points: &[(&String, bool, BTreeMap<u32, DVec4>)],
) {
    for Uv { name, values, rows } in uv_points {
        let mut v = W::default();
        v.id(b"TXUV").u16(2).s0(name);
        let mut any = false;
        for (i, &f) in faces.iter().enumerate() {
            for (c, uv) in rows.get(f).into_iter().flatten().enumerate() {
                let point = mesh.faces[f].vertices[c];
                if let Some(uv) = uv
                    && values.get(&point) != Some(uv)
                {
                    v.vx(point).vx(i as u32).f32(uv.x).f32(uv.y);
                    any = true;
                }
            }
        }
        if any {
            out.chunk(b"VMAD", v);
        }
    }
    for (name, alpha, values) in colour_points {
        let rows = &mesh.attributes.corner_colors[*name];
        let mut v = W::default();
        if *alpha {
            v.id(b"RGBA").u16(4).s0(name);
        } else {
            v.id(b"RGB ").u16(3).s0(name);
        }
        let mut any = false;
        for (i, &f) in faces.iter().enumerate() {
            for (c, colour) in rows.get(f).into_iter().flatten().enumerate() {
                let point = mesh.faces[f].vertices[c];
                if let Some(colour) = colour
                    && values.get(&point) != Some(colour)
                {
                    v.vx(point)
                        .vx(i as u32)
                        .f32(colour.x)
                        .f32(colour.y)
                        .f32(colour.z);
                    if *alpha {
                        v.f32(colour.w);
                    }
                    any = true;
                }
            }
        }
        if any {
            out.chunk(b"VMAD", v);
        }
    }
}

// VX reserves the high byte for the long-form marker. Layer and
// polygon tag indices are unsigned 16-bit values. All are zero-based.
const VX_COUNT: usize = 1 << 24;
const U16_COUNT: usize = 1 << 16;

pub(super) fn check_counts(layers: usize, tags: usize, points: usize, faces: usize) -> Result<()> {
    if layers > U16_COUNT {
        return Err("Too many layers for LWO (65,536 maximum)".into());
    }
    if tags > U16_COUNT {
        return Err("Too many surface and part tags for LWO (65,536 combined maximum)".into());
    }
    if points > VX_COUNT || faces > VX_COUNT {
        return Err(
            "Too many points or polygons in an LWO layer (16,777,216 of each maximum)".into(),
        );
    }
    Ok(())
}

/// UIC-244. One evaluated result per tag cannot reproduce context-dependent
/// differences between polygons that share that tag.
fn mask_note(scene: &Scene, notes: &mut BTreeSet<String>) {
    use crate::shader_tree::{ItemMask, NodeKind, TagMask, TagType};
    if scene.shader_tree.nodes.iter().any(|node| {
        let NodeKind::Group(g) = &node.kind else {
            return false;
        };
        node.layer.enable
            && (g.item != ItemMask::All
                || (g.tag_type != TagType::Material && matches!(&g.tag, TagMask::Name(_))))
    }) {
        notes.insert("Each LWO3 material uses the first item with that tag. Item, part and selection set masks can shade other polygons differently".into());
    }
}

/// The LWO file for a scene.
pub(super) fn write(
    scene: &Scene,
    report: &mut ExportReport,
    places: Places,
    modern: bool,
) -> Result<Vec<u8>> {
    write_in(scene, report, places, modern, None)
}

/// Only ordinary file exports have a known final picture directory.
/// Linked revisions and companion byte streams keep explicit paths.
pub(super) fn write_in(
    scene: &Scene,
    report: &mut ExportReport,
    places: Places,
    modern: bool,
    folder: Option<&Path>,
) -> Result<Vec<u8>> {
    let turn = io_options().file_to_scene().transpose();
    let items: Vec<&crate::Item> = scene.items.iter().filter(|i| i.is_mesh()).collect();
    if items.iter().all(|i| i.mesh.faces.is_empty()) {
        return Err("Nothing to export: no item has polygons".into());
    }
    for item in &items {
        check_counts(
            items.len(),
            0,
            item.mesh.vertices.len(),
            item.mesh.faces.len(),
        )?;
    }
    let layer_of: BTreeMap<u64, usize> = items.iter().enumerate().map(|(n, i)| (i.id, n)).collect();
    // Tags: surfaces first (in the order polygons use them), then parts.
    let mut surfaces: Vec<String> = Vec::new();
    let mut parts: Vec<String> = Vec::new();
    // Surface name → (an item using it, any of its polygons smooth).
    let mut users: BTreeMap<String, (u64, bool)> = BTreeMap::new();
    for item in &items {
        for f in item.mesh.faces.iter() {
            let s = surface_name(&f.material);
            if !surfaces.contains(&s) {
                surfaces.push(s.clone());
            }
            let user = users.entry(s).or_insert((item.id, false));
            user.1 |= f.smooth;
            if let Some(p) = f.part.as_ref().filter(|p| !p.is_empty())
                && !parts.contains(p)
            {
                parts.push(p.clone());
            }
        }
    }
    check_counts(items.len(), surfaces.len() + parts.len(), 0, 0)?;
    let tags: Vec<String> = surfaces.iter().chain(&parts).cloned().collect();

    let mut out = W::default();
    out.id(if modern { b"LWO3" } else { b"LWO2" });
    let mut t = W::default();
    for tag in &tags {
        t.s0(tag);
    }
    out.chunk(b"TAGS", t);

    let mut notes = BTreeSet::new();
    if modern {
        mask_note(scene, &mut notes);
    }
    let mut baked = 0usize;
    let job = Job {
        scene,
        places,
        modern,
        folder,
        turn,
        layer_of: &layer_of,
        surfaces: &surfaces,
        parts: &parts,
        users: &users,
        tags: &tags,
    };
    // Plan rotated UV sets before writing layer maps. Surface chunks
    // still follow all geometry, as in the original file layout.
    let mut rotations = rotation::Plan::default();
    let mut materials = W::default();
    job.surfaces(&mut materials, &mut notes, &mut rotations)?;
    for (n, item) in items.iter().enumerate() {
        let (world, mirrored) = job.layer(&mut out, n, item, &mut baked)?;
        let mesh = &item.mesh;
        job.points(&mut out, mesh, world);
        let derived = rotations.maps(item)?;
        // VMO-02: maps in the mesh's kept order.
        let order = crate::scene_items::vertex_map_order::ordered_uv_maps(mesh);
        let uv_points: Vec<_> = (order.iter())
            .filter_map(|n| mesh.uv_maps.get_key_value(n))
            .chain(derived.iter())
            .map(|(name, rows)| Uv {
                name,
                rows,
                values: first_values(mesh, rows, modern),
            })
            .collect();
        let colour_points: Vec<(&String, bool, BTreeMap<u32, DVec4>)> = mesh
            .attributes
            .corner_colors
            .iter()
            .map(|(name, rows)| {
                let alpha = rows.iter().flatten().flatten().any(|c| c.w != 1.);
                (name, alpha, first_values(mesh, rows, modern))
            })
            .collect();
        job.point_maps(&mut out, mesh, world, &uv_points, &colour_points);
        let (other, long) =
            job.polygons(&mut out, mesh, mirrored, world, &uv_points, &colour_points);
        if other > 0 {
            notes.insert(format!(
                "{}: {other} curve or patch polygon(s) not exported",
                item.name
            ));
        }
        if long > 0 {
            notes.insert(format!(
                "{}: {long} polygon(s) with more than 1,023 corners not exported",
                item.name
            ));
        }
        report.items += 1;
        report.polygons += mesh.faces.len() - other - long;
    }
    if modern && report.polygons == 0 {
        return Err("Nothing to export: no polygons supported by LWO3".into());
    }
    if baked > 0 {
        notes.insert(format!(
            "{baked} item(s) rotated or scaled: LightWave layers have only a pivot, so the turn and size were baked into the points"
        ));
    }
    out.0.extend(materials.0);

    report.notes.extend(notes);
    let mut file = W::default();
    let size =
        u32::try_from(out.0.len()).map_err(|_| "LWO object exceeds the 32-bit FORM size limit")?;
    file.id(b"FORM").u32(size);
    file.0.extend(out.0);
    Ok(file.0)
}

fn surface_name(material: &str) -> String {
    if material.is_empty() {
        DEFAULT_SURFACE.to_owned()
    } else {
        material.to_owned()
    }
}

/// Each point's value from the first corner that has one.
fn first_values<T: Copy>(
    mesh: &crate::Mesh,
    rows: &[Vec<Option<T>>],
    modern: bool,
) -> BTreeMap<u32, T> {
    let mut out = BTreeMap::new();
    let mut sparse = rows.len() < mesh.faces.len();
    for (face, row) in mesh.faces.iter().zip(rows) {
        sparse |= row.len() < face.vertices.len();
        for (&point, value) in face.vertices.iter().zip(row) {
            if let Some(v) = value {
                out.entry(point).or_insert(*v);
            } else {
                sparse = true;
            }
        }
    }
    // A VMAP default fills *every* corner at its point. Leave points
    // with holes out of VMAP so the populated corners use VMAD only.
    if modern && sparse {
        for (index, face) in mesh.faces.iter().enumerate() {
            let row = rows.get(index);
            for (corner, point) in face.vertices.iter().enumerate() {
                if !matches!(row.and_then(|v| v.get(corner)), Some(Some(_))) {
                    out.remove(point);
                }
            }
        }
    }
    out
}

/// A surface's LightWave values from what the renderer sees.
fn surface_values(
    p: &Principled,
    smooth: bool,
    scene: &Scene,
    notes: &mut BTreeSet<String>,
    name: &str,
) -> Surf {
    let get = |which: Input| p.inputs.iter().find(|(i, _)| *i == which).map(|(_, e)| e);
    let mut images = Vec::new();
    let mut flattened = false;
    let mut value =
        |which: Input, default: [f64; 3], channel: &[u8; 4], negative: bool| match get(which)
            .map(|e| (flat(e), e))
        {
            None => default,
            Some((Some(Flat::Const(c)), _)) => c,
            Some((Some(Flat::Picture(read)), _)) => {
                images.push((*channel, read.image, read.uv.clone(), read.wrap, negative));
                if negative {
                    [0.; 3]
                } else {
                    read.scale.map(|s| s.max(0.))
                }
            }
            Some((None, e)) => {
                flattened = true;
                let v = e.eval(&|_, _| [0.5; 4]);
                [v[0], v[1], v[2]]
            }
        };
    let base = value(Input::BaseColor, [0.8; 3], b"COLR", false);
    let metallic = value(Input::Metallic, [0.; 3], b"REFL", false)[0];
    let roughness = value(Input::Roughness, [0.5; 3], b"GLOS", true)[0];
    let specular = value(Input::SpecularIorLevel, [0.5; 3], b"SPEC", false)[0];
    let transmission = value(Input::TransmissionWeight, [0.; 3], b"TRAN", false)[0];
    let ior = value(Input::Ior, [1.5; 3], b"RIND", false)[0];
    let emission = value(Input::EmissionColor, [0.; 3], b"LUMI", false);
    let strength = value(Input::EmissionStrength, [1.; 3], b"LUMI", false)[0];
    if flattened {
        notes.insert(format!(
            "{name}: procedural or layered values written as their average"
        ));
    }
    // Only the pictures LightWave image layers can hold.
    images.retain(|(_, image, ..)| scene.images.iter().any(|i| i.id == *image));
    let colour = base.map(srgb);
    let lum = |c: [f64; 3]| 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
    let luminosity = if lum(base) > 1e-6 {
        lum(emission) * strength / lum(base)
    } else {
        lum(emission) * strength
    };
    Surf {
        colour,
        luminosity: luminosity.max(0.),
        specular: (specular * 2.).clamp(0., 1.),
        reflection: metallic.clamp(0., 1.),
        transparency: transmission.clamp(0., 1.),
        glossiness: (1. - roughness).clamp(0., 1.),
        refraction: if transmission > 0. { ior } else { 1. },
        smoothing: if smooth {
            scene.smoothing.angle.clamp(0., 180.).to_radians()
        } else {
            0.
        },
        images,
    }
}

/// A UV-mapped image layer.
fn block(
    n: usize,
    channel: &[u8; 4],
    clip: u32,
    uv: Option<&str>,
    wrap: Tiling,
    negative: bool,
) -> Result<W> {
    let mut header = W::default();
    // Ordinals sort the layers; the first is at the bottom.
    let ordinal = [0x80u8.saturating_add(n as u8)];
    header.0.extend_from_slice(&ordinal);
    header.0.push(0);
    let mut ch = W::default();
    ch.id(channel);
    header.sub(b"CHAN", ch)?;
    let mut e = W::default();
    e.u16(1);
    header.sub(b"ENAB", e)?;
    let mut o = W::default();
    o.u16(0).f32(1.).vx(0);
    header.sub(b"OPAC", o)?;
    let mut g = W::default();
    g.u16(u16::from(negative));
    header.sub(b"NEGA", g)?;
    let mut b = W::default();
    b.sub(b"IMAP", header)?;
    let mut tmap = W::default();
    for (id, v) in [
        (b"CNTR", DVec3::ZERO),
        (b"SIZE", DVec3::ONE),
        (b"ROTA", DVec3::ZERO),
    ] {
        let mut s = W::default();
        s.vec(v).vx(0);
        tmap.sub(id, s)?;
    }
    let mut oref = W::default();
    oref.s0("(none)");
    tmap.sub(b"OREF", oref)?;
    let mut csys = W::default();
    csys.u16(0);
    tmap.sub(b"CSYS", csys)?;
    b.sub(b"TMAP", tmap)?;
    let mut proj = W::default();
    proj.u16(5);
    b.sub(b"PROJ", proj)?;
    let mut axis = W::default();
    axis.u16(2);
    b.sub(b"AXIS", axis)?;
    let mut imag = W::default();
    imag.vx(clip);
    b.sub(b"IMAG", imag)?;
    let w = match wrap {
        Tiling::Reset => 0,
        Tiling::Repeat => 1,
        Tiling::Mirror => 2,
        Tiling::Edge => 3,
    };
    let mut wr = W::default();
    wr.u16(w).u16(w);
    b.sub(b"WRAP", wr)?;
    if let Some(uv) = uv {
        let mut v = W::default();
        v.s0(uv);
        b.sub(b"VMAP", v)?;
    }
    Ok(b)
}
