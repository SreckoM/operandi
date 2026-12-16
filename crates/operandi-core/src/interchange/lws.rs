//! LightWave scene (.lws) export and import.
//!
//! Based on the public plain-text scene format and generated Layout
//! 2025 controls. Read older files and write LWSC 8. Layout's legacy
//! conversion changes light intensity, colours and falloff on load.
//!
//! Export writes the scene file and, beside it, one LightWave object
//! (`<name>.lwo`) holding every mesh item as a layer in the item's own
//! space ([`lwo_write::Places::Local`]); the scene loads each layer as an
//! object. Group Locators become null objects, cameras and lights their
//! LightWave kinds. Every item keeps its name, its parent (the nearest
//! written item above it) and its local position, rotation and scale.
//! Direct linear and stepped channels keep authored keys and behaviors.
//! Other motion gets a key on every frame, sampled from the scene.
//!
//! Import reads the objects the scene loads (each `LoadObjectLayer` or
//! `LoadObject` through the LWO reader), null objects, lights and cameras,
//! with editable position, rotation, scale and pivot, and the scene's
//! frame rate, range and saved current frame.
//!
//! LightWave is left-handed with Y up and turns items heading (Y), then
//! pitch (X), then bank (Z) in its parent's space: a rotation `Ry(h)
//! Rx(p) Rz(b)`. Mirrored into Operandi's space that is `Ry(-h) Rx(-p)
//! Rz(b)`, which is the ZXY rotation order, so items come in with ZXY.
//!
//! Layout 2025 uses a vertical Zoom Factor. Physical light units, colour
//! space and exact TCB editing remain provisional (LWS-Q02..Q07).
mod angles;
mod camera;
#[cfg(test)]
mod captured_tests;
mod copy;
#[cfg(test)]
mod measured_tests;
mod morph;
mod motion;
#[cfg(test)]
mod optics_tests;
mod parse;
#[cfg(test)]
mod placement_tests;
mod properties;
#[cfg(test)]
mod rate_tests;
mod reset;
mod rig;
mod sampling;
mod tails;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod transfer_tests;
mod transform;
#[cfg(test)]
mod turn_tests;

pub use copy::{CopyReport, layout_item_id, save_layout_copy, save_rig_copy, shot::ShotReview};
pub(super) use rig::sampled::import as import_sampled;

use super::lwo_write::{self, Places};
use super::{ExportReport, io_options, lwo, write_atomic};
use crate::camera_light::{LightFalloff, LightKind, LightSettings};
use crate::{Result, Scene, Transform};
use glam::{DMat3, DMat4, DVec3};
use parse::split;
use properties::Property;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

/// Item id prefixes (the top hex digit).
const OBJECT: u32 = 1;
const LIGHT: u32 = 2;
const CAMERA: u32 = 3;
const BONE: u32 = 4;

fn item_id(kind: u32, index: usize) -> u32 {
    (kind << 28) | (index as u32 & 0x0FFF_FFFF)
}

/// Operandi's space to LightWave's: turned to Y up, then Z negated.
fn to_lw(turn_to_file: DMat3) -> DMat4 {
    DMat4::from_mat3(DMat3::from_diagonal(DVec3::new(1., 1., -1.)) * turn_to_file)
}

/// Heading, pitch and bank of a LightWave rotation `Ry(h) Rx(p) Rz(b)`.
fn hpb(rotation: glam::DQuat) -> DVec3 {
    let (h, p, b) = rotation.to_euler(glam::EulerRot::YXZ);
    DVec3::new(h, p, b)
}

/// A number as LightWave writes it.
fn n(v: f64) -> String {
    let v = if v.abs() < 1e-12 { 0. } else { v };
    format!("{v}")
}

// ---------------------------------------------------------------- export

/// One written item.
struct Out {
    id: u64,
    lw: u32,
    parent: Option<u64>,
}

/// Whether a LightWave scene has a kind for this item.
fn is_written(i: &crate::Item) -> bool {
    i.is_mesh() || i.is_transform_locator() || i.camera.is_some() || i.light.is_some()
}

/// The written items as LightWave objects, lights and cameras, each with
/// its nearest written parent.
fn sort_items(scene: &Scene) -> (Vec<Out>, Vec<Out>, Vec<Out>) {
    let written = is_written;
    let mut objects: Vec<Out> = Vec::new();
    let mut lights: Vec<Out> = Vec::new();
    let mut cameras: Vec<Out> = Vec::new();
    for item in scene.items.iter().filter(|i| written(i)) {
        let mut parent = item.parent;
        while let Some(p) = parent.filter(|p| scene.item(*p).is_none_or(|i| !written(i))) {
            parent = scene.item(p).and_then(|i| i.parent);
        }
        let (list, kind) = if item.light.is_some() {
            (&mut lights, LIGHT)
        } else if item.camera.is_some() {
            (&mut cameras, CAMERA)
        } else {
            (&mut objects, OBJECT)
        };
        list.push(Out {
            id: item.id,
            lw: item_id(kind, list.len()),
            parent,
        });
    }
    (objects, lights, cameras)
}

/// Write the object file only after all the scene transforms converted.
fn write_object_file(path: &Path, scene: &Scene, report: &mut ExportReport) -> Result<()> {
    let object_path = path.with_extension("lwo");
    let has_polygons = scene
        .items
        .iter()
        .any(|i| i.is_mesh() && !i.mesh.faces.is_empty());
    if has_polygons {
        let mut object_report = ExportReport::default();
        let data = lwo_write::write(scene, &mut object_report, Places::Local, false)?;
        write_atomic(&object_path, &data)?;
        report.polygons = object_report.polygons;
        report.notes.extend(object_report.notes);
        report
            .notes
            .push(format!("Objects written to {}", object_path.display()));
    }
    Ok(())
}

/// What writing each item's block needs.
struct Writer<'a> {
    scene: &'a Scene,
    /// Operandi space to LightWave space, and back.
    f: DMat4,
    f_inv: DMat4,
    axes: transform::Axes,
    fps: f64,
    first: i64,
    samples: sampling::Samples,
    lw_of: &'a BTreeMap<u64, u32>,
}

impl Writer<'_> {
    /// An item's LightWave position, angles and scale in `s`.
    fn local(&self, s: &Scene, o: &Out) -> Result<(DVec3, DVec3, DVec3, bool)> {
        let (f, f_inv) = (self.f, self.f_inv);
        let world = s.world_matrix(o.id)?;
        let parent = match o.parent {
            Some(p) => s.world_matrix(p)?,
            None => DMat4::IDENTITY,
        };
        let item = s.item(o.id).ok_or("A written item went missing")?;
        let animated_pivot = s
            .animation
            .rig
            .pivots
            .get(&o.id)
            .copied()
            .unwrap_or_default();
        // PivotPosition is a single row in this writer. Compensate
        // animated pivots against that fixed point on each sample.
        let pivot = self
            .scene
            .animation
            .rig
            .pivots
            .get(&o.id)
            .copied()
            .unwrap_or_default();
        // Preserve turns and signed scale when no skipped ancestor, rig or
        // driven rotation changed the primary channels' placement.
        let placement = s.local_matrix(item);
        let own = item.parent == o.parent && parent * placement == world;
        if own
            && pivot == animated_pivot
            && pivot.rotation == DVec3::ZERO
            && item.transform_stack.is_none()
            && let Some((position, angles, scale)) =
                self.axes.direct(&item.transform, pivot.position)
        {
            return Ok((position, angles, scale, true));
        }
        let local = if own {
            placement
        } else if parent.determinant() != 0. {
            parent.inverse() * world
        } else {
            return Err("Cannot recover local motion under a flattened parent".into());
        };
        let m = f * local * DMat4::from_translation(pivot.position) * f_inv;
        if !m.is_finite() || m.determinant() == 0. {
            return Err("Cannot decompose this LightWave item transform".into());
        }
        let (scale, rotation, translation) = m.to_scale_rotation_translation();
        // Allow for double-precision roundoff while refusing genuine shear.
        const MATRIX_TOLERANCE: f64 = 1e-9;
        let check = DMat4::from_scale_rotation_translation(scale, rotation, translation);
        if !check.abs_diff_eq(m, MATRIX_TOLERANCE) {
            return Err(format!(
                "{} has shear that LightWave motion channels cannot represent",
                item.name
            ));
        }
        Ok((translation, hpb(rotation), scale, false))
    }

    fn parent_line(&self, s: &mut String, o: &Out) {
        let lw_of = self.lw_of;
        let _ = writeln!(s, "RotationOrder 3");
        if let Some(pivot) = self.scene.animation.rig.pivots.get(&o.id) {
            let p = self.f.transform_vector3(pivot.position);
            let _ = writeln!(s, "PivotPosition {} {} {}", n(p.x), n(p.y), n(p.z));
        } else if o.lw >> 28 == OBJECT {
            let _ = writeln!(s, "PivotPosition 0 0 0");
        }
        if let Some(p) = o.parent.and_then(|p| lw_of.get(&p)) {
            let _ = writeln!(s, "ParentItem {p:08X}");
        }
    }

    fn object(&self, s: &mut String, o: &Out, meshes: &[u64], object_name: &str) -> Result<()> {
        let scene = self.scene;
        let motion = |s: &mut String, o: &Out, channels: usize| self.motion(s, o, channels);
        let parent_line = |s: &mut String, o: &Out| self.parent_line(s, o);
        let item = scene.item(o.id).ok_or("A written item went missing")?;
        // A polygon-free scene has no companion. A stale same-name
        // object must never supply those layers on the next load.
        if item.is_mesh() && !item.mesh.faces.is_empty() {
            let layer = meshes
                .iter()
                .position(|m| *m == o.id)
                .ok_or("Missing LightWave layer")?
                + 1;
            let _ = writeln!(s, "LoadObjectLayer {layer} {:08X} {object_name}", o.lw);
        } else {
            let _ = writeln!(s, "AddNullObject {:08X} {}", o.lw, item.name);
        }
        let _ = writeln!(s, "ShowObject {} 7", if item.visible { 6 } else { 0 });
        let _ = writeln!(s, "ObjectMotion");
        motion(s, o, 9)?;
        parent_line(s, o);
        let _ = writeln!(s);
        Ok(())
    }

    fn light(&self, s: &mut String, o: &Out, notes: &mut BTreeSet<String>) -> Result<()> {
        let scene = self.scene;
        let motion = |s: &mut String, o: &Out, channels: usize| self.motion(s, o, channels);
        let parent_line = |s: &mut String, o: &Out| self.parent_line(s, o);
        let item = scene.item(o.id).ok_or("A written item went missing")?;
        let l = item.light.as_ref().expect("a light");
        let (kind, lw_type) = match l.kind {
            LightKind::Directional => (LightKind::Directional, 0),
            LightKind::Point => (LightKind::Point, 1),
            LightKind::Spot => (LightKind::Spot, 2),
            LightKind::Cylinder => (LightKind::Cylinder, 3),
            LightKind::Area => (LightKind::Area, 4),
            other => {
                notes.insert(format!(
                    "{}: {other:?} lights have no LightWave kind; written as a point light",
                    item.name
                ));
                (LightKind::Point, 1)
            }
        };
        let reference = LightSettings::new(kind).intensity;
        let _ = writeln!(s, "AddLight {:08X}", o.lw);
        let _ = writeln!(s, "LightName {}", item.name);
        let _ = writeln!(s, "ShowLight {} 7", u8::from(item.visible));
        let _ = writeln!(s, "LightMotion");
        motion(s, o, 9)?;
        parent_line(s, o);
        let c = l.color.map(|v| v.clamp(0., 1.));
        if c != l.color {
            notes.insert(format!("{} light colour limited to 0 through 1", item.name));
        }
        let _ = writeln!(s, "LightColor {} {} {}", n(c[0]), n(c[1]), n(c[2]));
        self.scalar(
            s,
            o.id,
            Property::Intensity,
            if reference > 0. { reference } else { 1. },
        )?;
        let _ = writeln!(s, "LightType {lw_type}");
        let falloff = match (lw_type, l.falloff) {
            // The SDK reports 1 for a missing directional flag but
            // 0 when explicitly disabled. Layout drops it on resave.
            (0, _) | (_, LightFalloff::None) => 0,
            (1 | 2, _) => {
                if l.falloff == LightFalloff::InverseDistanceSquared {
                    notes.insert(format!(
                        "{} inverse-square falloff approximated by Layout's nonzero falloff mode",
                        item.name
                    ));
                }
                1
            }
            (_, LightFalloff::InverseDistance) => 2,
            (_, LightFalloff::InverseDistanceSquared) => 3,
        };
        let _ = writeln!(s, "LightFalloffType {falloff}");
        if lw_type == 2 {
            self.scalar(s, o.id, Property::Cone, 2.)?;
            self.scalar(s, o.id, Property::Edge, 1.)?;
        }
        let _ = writeln!(s, "ShadowType 1");
        let _ = writeln!(s);
        Ok(())
    }

    fn camera(&self, s: &mut String, o: &Out, notes: &mut BTreeSet<String>) -> Result<()> {
        let scene = self.scene;
        let motion = |s: &mut String, o: &Out, channels: usize| self.motion(s, o, channels);
        let parent_line = |s: &mut String, o: &Out| self.parent_line(s, o);
        let item = scene.item(o.id).ok_or("A written item went missing")?;
        let c = item.camera.as_ref().expect("a camera");
        if c.projection != crate::camera_light::Projection::Perspective {
            notes.insert(format!("{} exported as a perspective camera", item.name));
        }
        if c.film_offset != [0.; 2] {
            notes.insert("Camera film offsets are not written to LWS".into());
        }
        let _ = writeln!(s, "AddCamera {:08X}", o.lw);
        let _ = writeln!(s, "CameraName {}", item.name);
        let _ = writeln!(s, "ShowCamera 1 2");
        let _ = writeln!(s, "CameraMotion");
        motion(s, o, 6)?;
        parent_line(s, o);
        let [width, height] = if c.resolution.enable {
            [c.resolution.width, c.resolution.height]
        } else {
            scene.render.frame
        };
        let aspect = f64::from(width) / f64::from(height);
        let zoom = c.half_tangents(aspect).1.recip();
        let aperture = 2. * c.focal_length / zoom;
        self.scalar(s, o.id, Property::Lens, aperture / 2.)?;
        let _ = writeln!(s, "ZoomType 1");
        let _ = writeln!(s, "ResolutionMultiplier 1");
        let _ = writeln!(s, "FrameSize {width} {height}");
        let _ = writeln!(s, "PixelAspect 1");
        let _ = writeln!(s, "ApertureHeight {}", n(aperture));
        let _ = writeln!(s, "DepthOfField {}", u8::from(c.dof.enable));
        self.scalar(s, o.id, Property::Focus, 1.)?;
        self.scalar(s, o.id, Property::FStop, 1.)?;
        let _ = writeln!(s, "DiaphragmSides {}", c.dof.iris_blades);
        if c.dof.iris_rotation != 0. {
            notes.insert("Camera iris rotation is not written to LWS".into());
        }
        let _ = writeln!(s);
        Ok(())
    }
}

/// Write `path` (.lws) and its object file beside it.
pub(super) fn export(path: &Path, scene: &Scene) -> Result<ExportReport> {
    let mut report = ExportReport::default();
    let turn = io_options().file_to_scene().transpose();
    let f = to_lw(turn);
    let f_inv = f.inverse();
    // Which items are written, and as what.
    let meshes: Vec<u64> = scene
        .items
        .iter()
        .filter(|i| i.is_mesh())
        .map(|i| i.id)
        .collect();
    let skipped = scene.items.iter().filter(|i| !is_written(i)).count();
    let (objects, lights, cameras) = sort_items(scene);
    let lw_of: BTreeMap<u64, u32> = objects
        .iter()
        .chain(&lights)
        .chain(&cameras)
        .map(|o| (o.id, o.lw))
        .collect();
    if lw_of.is_empty() {
        return Err(
            "Nothing to export: the scene has no meshes, locators, cameras or lights".into(),
        );
    }
    if scene
        .items
        .iter()
        .any(|i| is_written(i) && i.name.contains(['\r', '\n', '\0']))
        || path
            .as_os_str()
            .to_string_lossy()
            .contains(['\r', '\n', '\0'])
    {
        return Err("LightWave scene names and paths must fit on one line".into());
    }

    let object_path = path.with_extension("lwo");
    let object_name = std::path::absolute(&object_path)
        .unwrap_or(object_path)
        .to_string_lossy()
        .replace('\\', "/");

    // Sampling: each frame of the range when the scene moves.
    let rate = scene.time.rate;
    let fps = rate.as_f64();
    let (first, last) = (
        rate.frame_at(scene.time.start),
        rate.frame_at(scene.time.end),
    );
    let mut notes = BTreeSet::new();
    if scene
        .items
        .iter()
        .any(|i| i.is_mesh() && i.mesh.faces.is_empty())
    {
        notes.insert("Meshes without polygons written as null objects. Isolated points are omitted from the scene".into());
    }
    if scene.items.iter().any(|i| i.is_joint()) {
        notes.insert("LWSC 8 export omits bone binding and skin controls. Keep the original Layout scene for rig edits".into());
    }
    let mut writer = Writer {
        scene,
        f,
        f_inv,
        axes: transform::Axes::new(turn.transpose()),
        fps,
        first,
        samples: sampling::Samples::default(),
        lw_of: &lw_of,
    };
    writer.prepare(
        objects.iter().chain(&lights).chain(&cameras),
        last,
        &mut notes,
    )?;

    let mut s = String::new();
    let _ = writeln!(s, "LWSC\n8\n");
    let _ = writeln!(s, "FirstFrame {first}");
    let _ = writeln!(s, "LastFrame {last}");
    let _ = writeln!(s, "FrameStep 1");
    let _ = writeln!(s, "PreviewFirstFrame {first}");
    let _ = writeln!(s, "PreviewLastFrame {last}");
    let _ = writeln!(s, "PreviewFrameStep 1");
    let _ = writeln!(s, "CurrentFrame {}", scene.time.current_frame());
    let _ = writeln!(s, "FramesPerSecond {}", n(fps));
    let _ = writeln!(s, "ColorSpaceLightColor \"Linear\" \"none\"");
    let _ = writeln!(s);
    for o in &objects {
        writer.object(&mut s, o, &meshes, &object_name)?;
    }
    let _ = writeln!(s, "AmbientColor 1 1 1");
    let _ = writeln!(s, "AmbientIntensity 0.05");
    let _ = writeln!(s);
    for o in &lights {
        writer.light(&mut s, o, &mut notes)?;
    }
    for o in &cameras {
        writer.camera(&mut s, o, &mut notes)?;
    }
    if let Some(index) = cameras
        .iter()
        .position(|o| Some(o.id) == scene.render_camera)
    {
        let _ = writeln!(s, "CurrentCamera {index}");
    }
    write_object_file(path, scene, &mut report)?;
    write_atomic(path, s.as_bytes())?;
    if scene
        .animation
        .rig
        .pivots
        .values()
        .any(|p| p.rotation != DVec3::ZERO)
        || scene
            .animation
            .channels
            .keys()
            .any(|key| key.channel.starts_with("pivot.rot."))
    {
        notes.insert("Pivot orientation folded into exported item motion".into());
    }
    if skipped > 0 {
        notes.insert(format!(
            "{skipped} item(s) LightWave scenes have no kind for (backdrops, textures and the like) not written; items under them keep their places"
        ));
    }
    report.items = lw_of.len();
    report.notes.extend(notes);
    Ok(report)
}

// ---------------------------------------------------------------- import

/// An item as the scene file describes it.
#[derive(Debug, Default)]
struct Entry {
    kind: u32,
    lw: u32,
    name: String,
    /// The object file and layer (1 based) for a loaded object.
    object: Option<(String, Option<u32>)>,
    bone: Option<rig::Bone>,
    bones_on: Option<bool>,
    source_points: usize,
    rig_maps: std::sync::Arc<super::lwo::RigMaps>,
    has_mixer: bool,
    has_morph: bool,
    morph: Option<morph::Source>,
    has_motion: bool,
    slots: copy::Slots,
    channels: [Option<f64>; 9],
    curves: BTreeMap<usize, crate::anim_curve::Curve>,
    settings: BTreeMap<Property, crate::anim_curve::Curve>,
    has_parent: bool,
    parent: Option<u32>,
    has_order: bool,
    pivot: Option<DVec3>,
    hidden: bool,
    light_colour: Option<[f64; 3]>,
    light_intensity: Option<f64>,
    light_type: Option<u32>,
    falloff: Option<u32>,
    cone: Option<f64>,
    edge: Option<f64>,
    camera: camera::Camera,
}

/// Lines of the file with a cursor.
struct Lines<'a> {
    lines: Vec<&'a str>,
    at: usize,
}
impl<'a> Lines<'a> {
    fn next(&mut self) -> Option<&'a str> {
        let l = self.lines.get(self.at).map(|l| l.trim());
        self.at += 1;
        l
    }
    fn peek(&self) -> Option<&'a str> {
        self.lines.get(self.at).map(|l| l.trim())
    }
}

/// Where an object the scene names is: as written, beside the scene, in
/// the content folder above it, or in an Objects folder.
fn object_file(name: &str, folder: &Path) -> Option<PathBuf> {
    let clean = name.trim().trim_matches('"').replace('\\', "/");
    let clean = match clean.split_once(':') {
        Some((volume, rest)) if volume.len() > 1 && !rest.starts_with('/') => rest.to_owned(),
        _ => clean,
    };
    let given = PathBuf::from(&clean);
    let base = given.file_name().map(PathBuf::from)?;
    let up = folder.parent().map(Path::to_path_buf);
    // Resolve relative references beside the scene before the content
    // root. Never let an unrelated process working directory win.
    let mut tries = vec![folder.join(&given)];
    if given.is_relative()
        && let Some(up) = &up
    {
        tries.push(up.join(&given));
    }
    tries.push(folder.join(&base));
    tries.push(folder.join("Objects").join(&base));
    if let Some(up) = &up {
        tries.push(up.join("Objects").join(&base));
    }
    tries.into_iter().find(|t| t.is_file())
}

/// What the scene file's lines say, before anything is built.
#[derive(Default)]
struct Parsed {
    entries: Vec<Entry>,
    // Only top-level records may be volatile. A similarly named line inside
    // an opaque plug-in must stay part of the immutable shot identity.
    volatile: Vec<usize>,
    /// Synthetic IDs for old scenes without explicit object, light and camera IDs.
    counts: [usize; 4],
    fps: Option<f64>,
    range: (Option<i64>, Option<i64>),
    current: Option<i64>,
    camera: Option<usize>,
    more: BTreeSet<String>,
}

/// The items the entries made, by the file's ids and in the file's order.
struct Made {
    made: BTreeMap<u32, u64>,
    dependencies: BTreeMap<PathBuf, String>,
    /// (item, entry) with the item's layer pivot.
    placed_entries: Vec<(u64, usize, DVec3)>,
    /// Every layer read from the object files, and the ones the scene uses.
    loaded: BTreeSet<u64>,
    claimed: BTreeSet<u64>,
}

/// Makes an item for every entry; each object file is read once.
fn make_items(
    entries: &mut [Entry],
    path: &Path,
    turn: DMat3,
    scene: &mut Scene,
    more: &mut BTreeSet<String>,
    checkpoint: bool,
) -> Result<Made> {
    let absolute = std::path::absolute(path).map_err(|e| e.to_string())?;
    let folder = absolute.parent().ok_or("Missing scene folder")?;
    let mut dependencies = BTreeMap::new();
    // Different spellings of one reference still instance the same mesh.
    // Cache path resolution per spelling and decoding per resolved path.
    let mut references: BTreeMap<&str, Option<PathBuf>> = BTreeMap::new();
    let mut files = BTreeMap::new();
    let mut claimed: BTreeSet<u64> = BTreeSet::new();
    let mut made: BTreeMap<u32, u64> = BTreeMap::new();
    // (item, entry) with the item's layer pivot.
    let mut placed_entries: Vec<(u64, usize, DVec3)> = Vec::new();
    let mut loaded: BTreeSet<u64> = BTreeSet::new();
    for (k, e) in entries.iter_mut().enumerate() {
        let (item, pivot) = if let Some((name, layer)) = &e.object {
            if !references.contains_key(name.as_str()) {
                let resolved = if checkpoint {
                    let raw = name
                        .strip_prefix('"')
                        .and_then(|s| s.strip_suffix('"'))
                        .unwrap_or(name);
                    if raw.contains(char::REPLACEMENT_CHARACTER) {
                        return Err("Invalid UTF-8 in a Layout object reference".into());
                    }
                    Some(super::lw_stage::resolve_object_path(folder, raw)?)
                } else {
                    object_file(name, folder)
                };
                if resolved.is_none() {
                    more.insert(format!(
                        "Object '{name}' left out. File not found beside the scene"
                    ));
                }
                references.insert(name, resolved);
            }
            let Some(Some(p)) = references.get(name.as_str()) else {
                continue;
            };
            let placed = match files.entry(p.clone()) {
                std::collections::btree_map::Entry::Occupied(entry) => entry.into_mut(),
                std::collections::btree_map::Entry::Vacant(entry) => {
                    // Invalid layers can fail after creating materials or
                    // other layers. Discard the whole candidate on error.
                    let bytes = operandi_files::read_whole(p, crate::MAX_IMPORT_BYTES)?;
                    dependencies.insert(p.clone(), super::lw_link::digest(&bytes));
                    let placed = lwo::add_scene_object(scene, &bytes, p, turn, more)?;
                    loaded.extend(placed.iter().map(|p| p.item));
                    entry.insert(placed)
                }
            };
            let found = match layer {
                Some(l) => placed
                    .iter()
                    .find(|p| u32::from(p.number) + 1 == *l)
                    .or_else(|| {
                        placed
                            .iter()
                            .find(|p| !checkpoint && p.order + 1 == *l as usize)
                    }),
                None => placed.first(),
            };
            let Some(found) = found else {
                more.insert(format!(
                    "Object '{name}': its layer {} has no polygons; left out",
                    layer.unwrap_or(1)
                ));
                continue;
            };
            e.slots.object_hash = dependencies.get(p).cloned();
            e.source_points = found.source_points;
            e.rig_maps = found.rig_maps.clone();
            if claimed.insert(found.item) {
                (found.item, found.pivot)
            } else {
                // The same layer loaded again: a copy sharing its mesh.
                let source = scene
                    .item(found.item)
                    .ok_or("A loaded object went missing")?;
                let (mesh, name) = (source.mesh.clone(), source.name.clone());
                scene.new_mesh_named(Some(name))?;
                let copy = scene.items.last_mut().expect("just added");
                copy.mesh = mesh;
                (copy.id, found.pivot)
            }
        } else {
            add_plain_item(scene, e, more)?
        };
        made.entry(e.lw).or_insert(item);
        placed_entries.push((item, k, pivot));
    }
    Ok(Made {
        made,
        dependencies,
        placed_entries,
        loaded,
        claimed,
    })
}

/// A null, light or camera: the item and its (zero) layer pivot.
fn add_plain_item(
    scene: &mut Scene,
    e: &Entry,
    notes: &mut BTreeSet<String>,
) -> Result<(u64, DVec3)> {
    Ok(match e.kind {
        BONE => (
            crate::skeleton::add_joint(scene, None, DVec3::ZERO, e.name.clone())?,
            DVec3::ZERO,
        ),
        OBJECT => {
            let name = (!e.name.is_empty()).then(|| e.name.clone());
            (scene.add_group_locator_named(name)?, DVec3::ZERO)
        }
        LIGHT => {
            let kind = match e.light_type.unwrap_or(0) {
                1 => LightKind::Point,
                2 => LightKind::Spot,
                3 => LightKind::Cylinder,
                4 => LightKind::Area,
                0 => LightKind::Directional,
                _ => {
                    notes.insert(format!(
                        "{} has an unsupported light type. Its transform is a locator",
                        e.name
                    ));
                    return Ok((
                        scene.add_group_locator_named(Some(e.name.clone()))?,
                        DVec3::ZERO,
                    ));
                }
            };
            notes.insert("Light intensity and colour are approximations. Keep the original shot for rendering".into());
            let mut settings = LightSettings::new(kind);
            if let Some(c) = e.light_colour {
                settings.color = c;
            }
            if let Some(i) = e.light_intensity {
                settings.intensity *= i.max(0.);
            }
            if kind != LightKind::Directional {
                settings.falloff = match e.falloff {
                    Some(0) => LightFalloff::None,
                    Some(1 | 2) => LightFalloff::InverseDistance,
                    Some(3) => LightFalloff::InverseDistanceSquared,
                    _ => settings.falloff,
                };
            }
            if kind == LightKind::Spot {
                if let Some(c) = e.cone {
                    if c > 0. && c <= std::f64::consts::PI {
                        settings.cone_angle = 2. * c;
                    } else {
                        notes.insert("Unsupported spotlight cone. Using the default angle".into());
                    }
                }
                if let Some(edge) = e.edge {
                    settings.soft_edge = edge.clamp(0., settings.cone_angle / 2.);
                }
            }
            let id = scene.add_light(settings, Transform::default())?;
            if let Some(item) = scene.items.iter_mut().find(|i| i.id == id)
                && !e.name.is_empty()
            {
                item.name = e.name.clone();
            }
            (id, DVec3::ZERO)
        }
        _ => {
            let settings = e.camera.settings(&e.name, notes)?;
            let id = scene.add_camera(settings, Transform::default())?;
            if let Some(item) = scene.items.iter_mut().find(|i| i.id == id)
                && !e.name.is_empty()
            {
                item.name = e.name.clone();
            }
            scene.render_camera.get_or_insert(id);
            (id, DVec3::ZERO)
        }
    })
}

/// A read-only transfer from a saved Layout shot. The source is borrowed
/// unchanged, including opaque plug-ins and unsupported rig or curve data.
/// Original IDs also survive native save as versioned item tags. An interchange
/// export does not transfer unsupported blocks to different item IDs.
pub struct LayoutShot<'a> {
    pub source: &'a [u8],
    pub scene: Scene,
    pub items: BTreeMap<u32, u64>,
    pub notes: Vec<String>,
    slots: BTreeMap<u32, copy::Slots>,
    dependencies: BTreeMap<PathBuf, String>,
    // Preserve the explicit header for comparison before frame-rate rounding.
    source_timing: Option<((i64, i64), f64)>,
}

/// Read an LWSC 8 checkpoint. The path locates its referenced objects.
/// Refuse a partial checkpoint if a referenced object or layer is missing.
pub fn read_layout_2025<'a>(bytes: &'a [u8], path: &Path) -> Result<LayoutShot<'a>> {
    read(bytes, path, io_options().file_to_scene(), true)
}

pub(super) fn import(
    bytes: &[u8],
    path: &Path,
    turn: DMat3,
    notes: &mut Vec<String>,
) -> Result<Scene> {
    let shot = read(bytes, path, turn, false)?;
    notes.extend(shot.notes);
    Ok(shot.scene)
}

fn set_time(scene: &mut Scene, s: &Parsed) -> Result<()> {
    if let Some(fps) = s.fps {
        let rate = crate::time_tick::FrameRate::from_f64(fps);
        if !rate.is_valid() || rate.frame_duration().0 == 0 {
            return Err("Invalid LightWave frame rate".into());
        }
        scene.time.rate = rate;
    }
    let rate = scene.time.rate;
    let tick = |frame| {
        let t = rate.tick_of(frame);
        if matches!(t.0, i64::MIN | i64::MAX) || rate.frame_at(t) != frame {
            return Err("LightWave frame is out of range");
        }
        Ok(t)
    };
    if let (Some(first), Some(last)) = s.range {
        if first > last {
            return Err("Invalid LightWave frame range".into());
        }
        scene.time.start = tick(first)?;
        scene.time.end = tick(last)?;
        if scene.time.end.0.checked_sub(scene.time.start.0).is_none() {
            return Err("LightWave frame span is out of range".into());
        }
        scene.time.current = scene.time.start;
    }
    if let Some(frame) = s.current {
        scene.time.current = tick(frame)?;
    }
    Ok(())
}

fn read<'a>(bytes: &'a [u8], path: &Path, turn: DMat3, checkpoint: bool) -> Result<LayoutShot<'a>> {
    if bytes.contains(&0) || bytes.windows(2).any(|p| p[0] == b'\r' && p[1] != b'\n') {
        return Err("Invalid LightWave scene line endings".into());
    }
    let text = String::from_utf8_lossy(bytes);
    let mut l = Lines {
        lines: text.lines().collect(),
        at: 0,
    };
    if l.next() != Some("LWSC") {
        return Err("This isn't a LightWave scene (no LWSC header)".into());
    }
    let version = l
        .next()
        .and_then(|v| v.parse::<u32>().ok())
        .filter(|v| (1..=8).contains(v))
        .ok_or("Unsupported LightWave scene version")?;
    if checkpoint && version != 8 {
        return Err("Expected a saved LWSC 8 Layout checkpoint".into());
    }
    let mut s = parse::read(&mut l, version)?;
    let mut scene = Scene::default();
    set_time(&mut scene, &s)?;
    let Made {
        made,
        dependencies,
        placed_entries,
        loaded,
        claimed,
    } = make_items(
        &mut s.entries,
        path,
        turn,
        &mut scene,
        &mut s.more,
        checkpoint,
    )?;
    if checkpoint && made.len() != s.entries.len() {
        return Err("A Layout checkpoint object or layer is missing".into());
    }
    scene
        .items
        .retain(|i| !loaded.contains(&i.id) || claimed.contains(&i.id));
    transform::place_items(
        &mut scene,
        &mut s.entries,
        &placed_entries,
        &made,
        turn,
        &mut s.more,
    )?;
    rig::install(&mut scene, &s.entries, &made, turn, &mut s.more)?;
    morph::install(&mut scene, &mut s.entries, &made, &mut s.more)?;
    if let Some(active) = s
        .entries
        .iter()
        .filter(|e| e.kind == CAMERA)
        .nth(s.camera.unwrap_or(0))
    {
        scene.render_camera = made.get(&active.lw).copied();
        if let Some(frame) = active.camera.effective_frame()? {
            scene.render.frame = frame;
        }
    }
    crate::animation::repose(&mut scene);
    let first = scene
        .items
        .iter()
        .find(|i| i.is_mesh() && !i.mesh.faces.is_empty())
        .or(scene.items.first())
        .map(|i| i.id)
        .ok_or("The scene loads nothing Operandi can import; current document preserved")?;
    scene.select_item(Some(first));
    if version == 8 {
        copy::remember(&mut scene, &made, bytes, turn, &dependencies)?;
    }
    scene.validate()?;
    let mut shot = LayoutShot {
        source: bytes,
        scene,
        items: made,
        dependencies,
        source_timing: s.range.0.zip(s.range.1).zip(s.fps),
        slots: s.entries.into_iter().map(|e| (e.lw, e.slots)).collect(),
        notes: s.more.into_iter().collect(),
    };
    if version == 8 && shot.items.len() == shot.slots.len() {
        copy::shot::remember(&mut shot, turn, &s.volatile)?;
    }
    Ok(shot)
}
