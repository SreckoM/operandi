//! Interchange formats: OBJ, STL, glTF/GLB, PLY, Alembic, 3MF, FBX,
//! LightWave LWO and VideoScape GEO import and export, SVG import (as curves) and
//! export, plus STEP and IGES export. These are general-purpose formats with public
//! descriptions, not Modo behavior; nothing here claims Modo parity.
//!
//! Import always builds a complete, validated scene before anything is
//! published, so a refused file leaves the current document untouched.
//! Export bakes each visible item's world transform into its points (none of
//! the flat formats carry item transforms) and writes through a temporary in
//! the destination folder, so a failed export never leaves a partial file.
use crate::{Face, Item, Mesh, Result, Scene};
use glam::{DMat4, DVec2, DVec3};
use rayon::prelude::*;
use std::collections::{BTreeMap, BTreeSet};
use std::fs::OpenOptions;
use std::io::Write;
use std::path::Path;

mod abc;
mod bvh;
mod cad;
#[cfg(test)]
mod cad_tests;
mod fbx;
mod fbx_write;
mod geo;
mod gltf_io;
mod gltf_material;
mod gltf_scene;
#[cfg(test)]
mod gltf_scene_tests;
mod gltf_write;
#[cfg(test)]
mod gltf_write_tests;
mod iges;
pub mod import_into;
mod import_steps;
pub mod lw_files;
pub mod lw_material;
mod lwo;
pub use lwo::lwo3::lwo3_source_materialx;
#[cfg(test)]
mod lwo_tests;
mod lwo_write;
pub mod lws;
#[cfg(test)]
mod lws_tests;
pub mod mdd;
mod obj;
mod obj_mtl;
#[cfg(test)]
mod obj_mtl_tests;
mod obj_read;
#[cfg(test)]
mod obj_read_tests;
#[cfg(test)]
mod obj_static_tests;
mod ply;
mod publish;
mod step;
mod stl;
mod svg;
mod svg_read;
#[cfg(test)]
mod svg_read_tests;
#[cfg(test)]
mod tests;
mod threemf;
pub(crate) mod zip;

/// The most bytes one imported file may have ([`crate::MAX_IMPORT_BYTES`]).
pub(crate) use crate::MAX_IMPORT_BYTES;
/// UV map that imported texture coordinates land in; the same name the
/// primitives use, so tools that look for "Texture" find imported UVs.
const UV_MAP: &str = crate::PRIMITIVE_UV_MAP;

/// A file format the user picks for export.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportFormat {
    Obj,
    StlBinary,
    StlAscii,
    Gltf,
    Glb,
    Geo,
    Svg,
    /// Modo 17.1v1 scene (specifications/lxo-export-2026-11-03).
    Lxo,
    PlyBinary,
    PlyAscii,
    Alembic,
    /// Universal Scene Description, binary (.usd). Written by the
    /// operandi-usd crate through the exporter the app registers
    /// ([`set_usd_exporter`]); core has no OpenUSD of its own.
    Usd,
    /// USD as text (.usda).
    Usda,
    /// USD binary with the crate extension (.usdc).
    Usdc,
    /// USD packed with its pictures into one zip archive (.usdz).
    Usdz,
    /// Binary FBX 7.4 (`fbx_write.rs`).
    Fbx,
    /// 3D Manufacturing Format (`threemf.rs`).
    ThreeMf,
    /// STEP AP214: exact Tab patches and flat faces as solids or
    /// surfaces (`cad.rs`, `step.rs`).
    Step,
    /// IGES 5.3: the same faces as untrimmed B-spline surfaces (`iges.rs`).
    Iges,
    /// LightWave object, LWO2 (`lwo_write.rs`): layers, pivots, maps and
    /// surfaces.
    Lwo,
    /// LightWave scene (`lws.rs`): items, hierarchy, lights and cameras,
    /// with the meshes in an .lwo beside it.
    Lws,
    /// LightWave 2025 object with node surfaces and corner normals.
    Lwo3,
}
impl ExportFormat {
    pub const ALL: [ExportFormat; 22] = [
        Self::Obj,
        Self::StlBinary,
        Self::StlAscii,
        Self::Gltf,
        Self::Glb,
        Self::Geo,
        Self::Svg,
        Self::Lxo,
        Self::PlyBinary,
        Self::PlyAscii,
        Self::Alembic,
        Self::Usd,
        Self::Usda,
        Self::Usdc,
        Self::Usdz,
        Self::Fbx,
        Self::ThreeMf,
        Self::Step,
        Self::Iges,
        Self::Lwo,
        Self::Lwo3,
        Self::Lws,
    ];
    /// Menu and panel title.
    pub fn label(self) -> &'static str {
        match self {
            Self::Obj => "Wavefront OBJ",
            Self::StlBinary => "STL (Binary)",
            Self::StlAscii => "STL (ASCII)",
            Self::Gltf => "glTF (.gltf)",
            Self::Glb => "glTF Binary (.glb)",
            Self::Geo => "VideoScape GEO",
            Self::Svg => "SVG Drawing (Front View)",
            Self::Lxo => "LXO Scene",
            Self::PlyBinary => "PLY (Binary)",
            Self::PlyAscii => "PLY (ASCII)",
            Self::Alembic => "Alembic (.abc)",
            Self::Usd => "USD (.usd)",
            Self::Usda => "USD ASCII (.usda)",
            Self::Usdc => "USD Binary (.usdc)",
            Self::Usdz => "USDZ (.usdz)",
            Self::Fbx => "FBX (.fbx)",
            Self::ThreeMf => "3D Manufacturing (.3mf)",
            Self::Step => "STEP (.step)",
            Self::Iges => "IGES (.iges)",
            Self::Lwo => "LWO (.lwo)",
            Self::Lwo3 => "LWO3 (.lwo)",
            Self::Lws => "LWS Scene (.lws)",
        }
    }
    pub fn extension(self) -> &'static str {
        match self {
            Self::Obj => "obj",
            Self::StlBinary | Self::StlAscii => "stl",
            Self::Gltf => "gltf",
            Self::Glb => "glb",
            Self::Geo => "geo",
            Self::Svg => "svg",
            Self::Lxo => "lxo",
            Self::PlyBinary | Self::PlyAscii => "ply",
            Self::Alembic => "abc",
            Self::Usd => "usd",
            Self::Usda => "usda",
            Self::Usdc => "usdc",
            Self::Usdz => "usdz",
            Self::Fbx => "fbx",
            Self::ThreeMf => "3mf",
            Self::Step => "step",
            Self::Iges => "iges",
            Self::Lwo | Self::Lwo3 => "lwo",
            Self::Lws => "lws",
        }
    }
    /// One of the USD formats, which keep the scene's structure.
    pub fn is_usd(self) -> bool {
        matches!(self, Self::Usd | Self::Usda | Self::Usdc | Self::Usdz)
    }
}

/// Writes a scene to a USD file: `operandi_usd::export`, registered by the
/// app so every entry point (menus, scene.saveAs, MCP) reaches it.
pub type UsdExporter = fn(&Path, &Scene, ExportFormat) -> Result<ExportReport>;
static USD_EXPORTER: std::sync::OnceLock<UsdExporter> = std::sync::OnceLock::new();
/// Register the USD writer (once; later calls are ignored).
pub fn set_usd_exporter(exporter: UsdExporter) {
    let _ = USD_EXPORTER.set(exporter);
}
/// Whether a USD writer is registered (the app registers one; the headless
/// MCP sidecar has none).
pub fn has_usd_exporter() -> bool {
    USD_EXPORTER.get().is_some()
}

/// scene.saveAs `format:` values, in `command_registry::EXPORT_FORMATS`
/// order.
pub const SCRIPT_EXPORT_FORMATS: [ExportFormat; 22] = [
    ExportFormat::Obj,
    ExportFormat::StlBinary,
    ExportFormat::StlAscii,
    ExportFormat::Gltf,
    ExportFormat::Glb,
    ExportFormat::Geo,
    ExportFormat::Svg,
    ExportFormat::Lxo,
    ExportFormat::PlyBinary,
    ExportFormat::PlyAscii,
    ExportFormat::Alembic,
    ExportFormat::Usd,
    ExportFormat::Usda,
    ExportFormat::Usdc,
    ExportFormat::Usdz,
    ExportFormat::Fbx,
    ExportFormat::ThreeMf,
    ExportFormat::Step,
    ExportFormat::Iges,
    ExportFormat::Lwo,
    ExportFormat::Lws,
    ExportFormat::Lwo3,
];

/// The export format a file name's extension names: the first in
/// [`SCRIPT_EXPORT_FORMATS`] order (so .stl and .ply mean their binary
/// forms).
pub fn export_format_of_path(path: &str) -> Option<ExportFormat> {
    let ext = Path::new(path).extension()?.to_str()?.to_ascii_lowercase();
    // The short CAD extensions name the same formats.
    let ext = match ext.as_str() {
        "stp" => "step".to_owned(),
        "igs" => "iges".to_owned(),
        _ => ext,
    };
    SCRIPT_EXPORT_FORMATS
        .into_iter()
        .find(|f| f.extension() == ext)
}

/// A scene.saveAs `format:` value (case ignored), by
/// `command_registry::EXPORT_FORMATS`.
pub fn script_export_format(name: &str) -> Option<ExportFormat> {
    let crate::command_registry::ArgType::Choice(names) = crate::command_registry::EXPORT_FORMATS
    else {
        return None;
    };
    names
        .iter()
        .position(|n| n.eq_ignore_ascii_case(name))
        .map(|i| SCRIPT_EXPORT_FORMATS[i])
}

/// Extensions accepted by `import`, lower case. The USD ones need the
/// app's USD reader (`set_usd_importer`).
pub const IMPORT_EXTENSIONS: [&str; 18] = [
    "obj", "stl", "gltf", "glb", "geo", "ply", "fbx", "abc", "3mf", "lwo", "lws", "usd", "usda",
    "usdc", "usdz", "svg", "svgz", "bvh",
];

/// The USD file extensions, lower case.
pub const USD_EXTENSIONS: [&str; 4] = ["usd", "usda", "usdc", "usdz"];

/// True when `path` names a USD file (by extension).
pub fn is_usd(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| USD_EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()))
}

/// Which shading network a USD import reads for each material
/// (docs/BEHAVIOR-USD-IMPORT.md, U2).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum UsdMaterials {
    /// The MaterialX network when there is one, else UsdPreviewSurface.
    #[default]
    MaterialX,
    /// UsdPreviewSurface when there is one, else MaterialX.
    PreviewSurface,
    /// No Material Groups; polygons still get their material tags.
    None,
}

/// The USD import options dialog (docs/BEHAVIOR-USD-IMPORT.md). Default:
/// everything on, units and up axis from the file.
#[derive(Clone, Debug, PartialEq)]
pub struct UsdImportOptions {
    /// 'Y' or 'Z' to override the file's upAxis.
    pub up_axis: Option<char>,
    /// Overrides the file's metersPerUnit.
    pub meters_per_unit: Option<f64>,
    pub materials: UsdMaterials,
    /// Cameras and lights arrive in stage U3; until then they are
    /// reported as left out whatever these say.
    pub cameras: bool,
    pub lights: bool,
    /// Read a node graph sidecar (stage U4): `graphs_file`, else
    /// `<file name>_graphs.json` beside the USD file when there is one.
    pub graphs_sidecar: bool,
    pub graphs_file: Option<std::path::PathBuf>,
    /// Instances as instance items. Operandi has none yet, so instances
    /// always arrive as copies (sharing their mesh until edited).
    pub instances: bool,
    /// Where pictures packed in a .usdz are unpacked: the scene's project
    /// folder when it has one, else `<file>_textures` beside the file.
    pub texture_folder: Option<std::path::PathBuf>,
    /// Load every payload (on), or open fast and leave them out, each
    /// payload prim showing as a box to load later (#230).
    pub load_payloads: bool,
}
impl Default for UsdImportOptions {
    fn default() -> Self {
        Self {
            up_axis: None,
            meters_per_unit: None,
            materials: UsdMaterials::MaterialX,
            cameras: true,
            lights: true,
            graphs_sidecar: true,
            graphs_file: None,
            instances: true,
            texture_folder: None,
            load_payloads: true,
        }
    }
}

/// Reads a USD file: `operandi_usd::import`, registered by the app like
/// the exporter.
pub type UsdImporter = fn(&Path, &UsdImportOptions) -> Result<Imported>;
static USD_IMPORTER: std::sync::OnceLock<UsdImporter> = std::sync::OnceLock::new();
/// Register the USD reader (once; later calls are ignored).
pub fn set_usd_importer(importer: UsdImporter) {
    let _ = USD_IMPORTER.set(importer);
}

/// File types added from outside interchange: those of kits that are on
/// (KIT-1). `kit_import` registers these hooks when it fills its table,
/// so interchange never uses kits (kits use interchange;
/// docs/AREA_DEPENDENCIES.md).
#[derive(Clone, Copy)]
pub struct AddedImporters {
    /// Each added lower-case extension, with the Import dialog's label.
    pub extensions: fn() -> Vec<(String, String)>,
    /// Read `path` when an added type has its lower-case extension `ext`.
    pub import: fn(&str, &Path) -> Option<Result<Imported>>,
}
static ADDED_IMPORTERS: std::sync::OnceLock<AddedImporters> = std::sync::OnceLock::new();
/// Register the added-type hooks (once; later calls are ignored).
pub fn set_added_importers(added: AddedImporters) {
    let _ = ADDED_IMPORTERS.set(added);
}

/// The added types now (see [`AddedImporters`]).
fn added_extensions() -> Vec<(String, String)> {
    ADDED_IMPORTERS
        .get()
        .map(|added| (added.extensions)())
        .unwrap_or_default()
}

/// True when `path` has an extension `import` reads: a built-in one or
/// one a kit that's on adds (`kit_import`, KIT-1).
pub fn is_importable(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .is_some_and(|e| {
            IMPORT_EXTENSIONS.contains(&e.as_str())
                || added_extensions().iter().any(|(added, _)| *added == e)
        })
}

/// Every extension `import` reads now: the built-in ones, then those of
/// kits that are on, each with the Import dialog's label for it.
pub fn import_extensions() -> Vec<(String, String)> {
    let mut list: Vec<(String, String)> = IMPORT_EXTENSIONS
        .iter()
        .map(|e| (e.to_string(), e.to_ascii_uppercase()))
        .collect();
    list.extend(added_extensions());
    list
}

/// A scene read from an interchange file, with what did not come across.
#[derive(Debug)]
pub struct Imported {
    pub scene: Scene,
    pub notes: Vec<String>,
}

/// Read an interchange file into a new scene. Nothing is published on error.
/// USD files use the default import options.
pub fn import(path: &Path) -> Result<Imported> {
    import_with(path, &UsdImportOptions::default())
}

pub use import_steps::{CANCELED, Progress, Steps};

/// [`import`], with `usd` as a USD file's import options.
pub fn import_with(path: &Path, usd: &UsdImportOptions) -> Result<Imported> {
    import_watched(path, usd, Steps::none())
}

/// [`import_with`], reporting its progress to `steps` and stopping when
/// they say the person canceled (import_steps.rs). USD files and file
/// types a kit adds report only that they started.
pub fn import_watched(path: &Path, usd: &UsdImportOptions, steps: Steps) -> Result<Imported> {
    use import_steps::{BUILDING_MESHES, READING_CONTENTS, READING_FILE};
    steps.at(READING_FILE, "Reading the file")?;
    if is_usd(path) {
        let importer = USD_IMPORTER
            .get()
            .ok_or("This build of Operandi doesn't include USD import")?;
        return importer(path, usd);
    }
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    // A file type a kit adds goes to the kit's helper program. Kits can't
    // take over a built-in type (kit_manifest), so this never shadows one.
    if !IMPORT_EXTENSIONS.contains(&ext.as_str())
        && let Some(imported) = ADDED_IMPORTERS
            .get()
            .and_then(|added| (added.import)(&ext, path))
    {
        return imported;
    }
    let bytes = operandi_files::read_whole_with(path, MAX_IMPORT_BYTES, &mut |read, size| {
        let done = read as f32 / size.max(1) as f32;
        steps
            .within(READING_FILE, READING_CONTENTS, done, "Reading the file")
            .is_ok()
    })?;
    steps.at(READING_CONTENTS, "Reading points and polygons")?;
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "Mesh".into());
    let mut notes = Vec::new();
    // A 3D Gaussian Splatting capture is a PLY too: it becomes a Gaussian
    // Splats item that reads the file, not a mesh of loose points.
    if ext == "ply" && crate::splat_cloud::is_splat_ply(&bytes) {
        return import_splats(path, &bytes, &stem);
    }
    let options = io_options();
    let turn = options.file_to_scene();
    let scaled = |mut meshes: Vec<RawMesh>, unit: FileUnit| {
        if unit != FileUnit::Meters || options.up_axis != 1 {
            for m in &mut meshes {
                m.points
                    .par_iter_mut()
                    .for_each(|p| *p = turn * (*p * unit.metres()));
            }
        }
        meshes
    };
    // An OBJ's `mtllib` and `usemtl` statements, for its materials.
    let mut obj_statements = None;
    let meshes = match ext.as_str() {
        // HS-15: straight into packed static items (obj_read/flat.rs).
        "obj" if options.obj_static_mesh => {
            let (mut source, statements) = obj_read::read_static_watched(
                &bytes,
                &stem,
                options.obj_import_normals,
                &mut notes,
                steps,
            )?;
            drop(bytes);
            place_static(&mut source, &options);
            steps.at(BUILDING_MESHES, "Building the meshes")?;
            let mut scene = static_scene_from(source, &mut notes, steps)?;
            obj_mtl::add_materials(
                &mut scene,
                path,
                &statements,
                options.obj_ignore_ambient,
                &mut notes,
            )?;
            return Ok(Imported { scene, notes });
        }
        "obj" => {
            let (meshes, statements) = obj_read::read_watched(
                &bytes,
                &stem,
                obj_read::ObjItems::Meshes {
                    groups: options.obj_groups_as_meshes,
                },
                options.obj_import_normals,
                &mut notes,
                steps,
            )?;
            obj_statements = Some(statements);
            obj_normals(scaled(meshes, options.obj_import_units), &options)
        }
        "stl" => scaled(
            stl::read(&bytes, &stem, &mut notes)?,
            options.stl_import_units,
        ),
        // glTF keeps its node tree (gltf_scene): items, cameras, lights
        // and shader tree materials, not one flat list of meshes.
        "gltf" | "glb" => {
            let scene = gltf_scene::import(&bytes, path, turn, &mut notes)?;
            return Ok(Imported { scene, notes });
        }
        "geo" => geo::read(&bytes, &stem, &mut notes)?,
        // LightWave objects keep their layers, pivots, maps and surfaces
        // (lwo.rs), so they build their own scene.
        "lwo" => {
            let scene = lwo::import(&bytes, path, turn, &mut notes)?;
            return Ok(Imported { scene, notes });
        }
        // LightWave scenes load the objects they name (lws.rs).
        "lws" => {
            let scene = lws::import(&bytes, path, turn, &mut notes)?;
            return Ok(Imported { scene, notes });
        }
        // Motion capture comes in as keyed joints (bvh.rs), for the Auto
        // Rig's retargeting.
        "bvh" => {
            let scene = bvh::import(&bytes, &mut notes)?;
            return Ok(Imported { scene, notes });
        }
        // SVG drawings come in as curves, at their real size (svg_read.rs).
        "svg" | "svgz" => {
            let scene = svg_read::import(&bytes, &stem, turn, &mut notes)?;
            return Ok(Imported { scene, notes });
        }
        // PLY carries no unit; read as metres like glTF.
        "ply" => scaled(ply::read(&bytes, &stem, &mut notes)?, FileUnit::Meters),
        // ufbx has already converted the file to Y-up metres.
        "fbx" => scaled(fbx::read(&bytes, &stem, &mut notes)?, FileUnit::Meters),
        // Alembic keeps its transform hierarchy (#916, abc.rs): items with
        // their own transforms, so it builds its own scene. The library
        // reads the file itself; no unit, metres.
        "abc" => {
            drop(bytes);
            let scene = abc::import(path, &stem, turn, &mut notes, steps)?;
            return Ok(Imported { scene, notes });
        }
        // The reader has applied the file's unit and turned it Y-up.
        "3mf" => {
            let mut materials = BTreeMap::new();
            let mut meshes = threemf::read(&bytes, &stem, &mut notes, &mut materials)?;
            if let Some(first) = meshes.first_mut() {
                first.materials = materials;
            }
            scaled(meshes, FileUnit::Meters)
        }
        _ => return Err(format!("Operandi can't import .{ext} files")),
    };
    // The file's bytes aren't needed any more: give their memory back
    // before the meshes are built (a 4 GB scan's text beside its meshes).
    drop(bytes);
    steps.at(BUILDING_MESHES, "Building the meshes")?;
    let mut scene = scene_from(meshes, &mut notes, steps)?;
    if let Some(statements) = obj_statements {
        obj_mtl::add_materials(
            &mut scene,
            path,
            &statements,
            options.obj_ignore_ambient,
            &mut notes,
        )?;
    }
    Ok(Imported { scene, notes })
}

/// A 3DGS `.ply` as a scene with one Gaussian Splats item showing it.
fn import_splats(path: &Path, bytes: &[u8], stem: &str) -> Result<Imported> {
    let mut splats = crate::splat_item::SplatItem {
        file: std::path::absolute(path)
            .unwrap_or_else(|_| path.to_path_buf())
            .to_string_lossy()
            .into_owned(),
        ..Default::default()
    };
    let cloud = crate::splat_cloud::load(bytes, splats.source_key().options())?;
    splats.bounds = crate::splat_item::cloud_bounds(&cloud);
    let mut scene = Scene::default();
    let id = scene.add_splats(splats)?;
    if let Some(item) = scene.item_mut(id)
        && !stem.trim().is_empty()
    {
        item.name = stem.to_owned();
    }
    scene.select_item(Some(id));
    scene.validate()?;
    let mut notes = vec![format!(
        "Read as Gaussian Splats: {} splats",
        cloud.total_count
    )];
    if cloud.step > 1 {
        notes.push(format!(
            "Showing every {}th splat ({}); raise Max Points to see more",
            cloud.step,
            cloud.splats.len()
        ));
    }
    Ok(Imported { scene, notes })
}

/// A length unit a file's numbers are read or written in (OBJ and STL
/// carry none of their own).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum FileUnit {
    #[default]
    Meters,
    Centimeters,
    Millimeters,
    Inches,
}
impl FileUnit {
    pub const ALL: [Self; 4] = [
        Self::Meters,
        Self::Centimeters,
        Self::Millimeters,
        Self::Inches,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Meters => "Meters",
            Self::Centimeters => "Centimeters",
            Self::Millimeters => "Millimeters",
            Self::Inches => "Inches",
        }
    }
    /// Metres per file unit.
    pub fn metres(self) -> f64 {
        match self {
            Self::Meters => 1.,
            Self::Centimeters => 0.01,
            Self::Millimeters => 0.001,
            Self::Inches => 0.0254,
        }
    }
}

/// glTF Export Type.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum GltfExportType {
    #[default]
    All,
    /// The selected items only.
    Selected,
    /// The selected items and everything parented under them.
    SelectedWithHierarchy,
}
impl GltfExportType {
    pub const ALL: [Self; 3] = [Self::All, Self::Selected, Self::SelectedWithHierarchy];
    pub fn label(self) -> &'static str {
        match self {
            Self::All => "Export All",
            Self::Selected => "Export Selected",
            Self::SelectedWithHierarchy => "Export Selected with Hierarchy",
        }
    }
}

/// File I/O preferences the readers and writers follow (Preferences >
/// File I/O). Defaults are the spec's where it gives them.
#[derive(Clone, Debug, PartialEq)]
pub struct IoOptions {
    pub obj_import_units: FileUnit,
    /// Split `g` groups into meshes even when the file has `o` objects.
    pub obj_groups_as_meshes: bool,
    /// Import as Static Mesh (HS-15): static items instead of editable
    /// meshes; the groups option is then ignored.
    pub obj_static_mesh: bool,
    /// Ignore Ambient Color (OI-09, MTL-16): `Ka` lines in a .mtl are
    /// skipped instead of setting the luminous colour at intensity 1.
    pub obj_ignore_ambient: bool,
    /// Import Normals (Jason 2026-12-06, an Operandi-only option): the
    /// file's `vn` normals come in as the "Surface Normal" map (OI-14..20).
    /// Off, they're skipped and the polygons shade as from a file without
    /// `vn` (a lever for testing: normals cost memory on huge files).
    pub obj_import_normals: bool,
    pub obj_export_units: FileUnit,
    /// Write `g` instead of `o` per mesh.
    pub obj_save_groups: bool,
    /// Write a .mtl beside the .obj.
    pub obj_save_mtl: bool,
    pub stl_import_units: FileUnit,
    pub stl_export_units: FileUnit,
    pub gltf_export: GltfExportType,
    pub gltf_geometry: bool,
    pub gltf_materials: bool,
    pub gltf_tangents: bool,
    /// Unsigned Short indices where a primitive has under 65,536 vertices.
    pub gltf_short_indices: bool,
    /// The scene's Up Axis (0 X, 1 Y, 2 Z). Interchange files are read and
    /// written Y-up (glTF's rule, and the common one for OBJ and STL), so
    /// another up axis turns geometry on the way in and out.
    pub up_axis: u8,
    /// TL-83: USD export of animation.
    pub usd_animation: UsdAnimation,
}

/// TL-83: what a USD export writes of the scene's animation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum UsdAnimation {
    /// Time samples once a frame across the scene range (TL-80..82).
    #[default]
    On,
    /// No time samples: the scene as it stands now.
    Off,
    /// No time samples, and the stage's range is the current frame.
    CurrentFrame,
}

impl UsdAnimation {
    pub fn parse(word: &str) -> Option<Self> {
        match word.to_ascii_lowercase().as_str() {
            "on" | "true" => Some(Self::On),
            "off" | "false" => Some(Self::Off),
            "current" | "currentframe" => Some(Self::CurrentFrame),
            _ => None,
        }
    }
}
impl IoOptions {
    /// The turn from a Y-up file to the scene.
    pub fn file_to_scene(&self) -> glam::DMat3 {
        match self.up_axis {
            2 => glam::DMat3::from_cols(DVec3::X, DVec3::Z, -DVec3::Y),
            0 => glam::DMat3::from_cols(-DVec3::Y, DVec3::X, DVec3::Z),
            _ => glam::DMat3::IDENTITY,
        }
    }
}
impl Default for IoOptions {
    fn default() -> Self {
        Self {
            obj_import_units: FileUnit::Meters,
            obj_groups_as_meshes: false,
            obj_static_mesh: false,
            obj_ignore_ambient: false,
            obj_import_normals: true,
            obj_export_units: FileUnit::Meters,
            obj_save_groups: false,
            obj_save_mtl: true,
            stl_import_units: FileUnit::Meters,
            stl_export_units: FileUnit::Meters,
            gltf_export: GltfExportType::All,
            gltf_geometry: true,
            gltf_materials: true,
            gltf_tangents: false,
            gltf_short_indices: false,
            up_axis: 1,
            usd_animation: UsdAnimation::On,
        }
    }
}
thread_local! {
    static IO_OPTIONS: std::cell::RefCell<IoOptions> = std::cell::RefCell::default();
}
/// Set the File I/O options this thread's imports and exports follow.
pub fn set_io_options(options: IoOptions) {
    IO_OPTIONS.with(|o| *o.borrow_mut() = options);
}
/// The File I/O options this thread's imports and exports follow.
pub fn io_options() -> IoOptions {
    IO_OPTIONS.with(|o| o.borrow().clone())
}

/// What an export wrote, for the status line.
/// Author and copyright written into exports that carry them (glTF).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FileInfo {
    pub author: String,
    pub copyright: String,
}
thread_local! {
    static FILE_INFO: std::cell::RefCell<FileInfo> = std::cell::RefCell::default();
}
/// Set the author and copyright this thread's exports write.
pub fn set_file_info(info: FileInfo) {
    FILE_INFO.with(|f| *f.borrow_mut() = info);
}
/// The author and copyright this thread's exports write.
pub fn file_info() -> FileInfo {
    FILE_INFO.with(|f| f.borrow().clone())
}

#[derive(Debug, Default, PartialEq)]
pub struct ExportReport {
    pub items: usize,
    pub polygons: usize,
    pub notes: Vec<String>,
}

/// Write the scene's visible items to `path` in `format`.
pub fn export(path: &Path, scene: &Scene, format: ExportFormat) -> Result<ExportReport> {
    if format.is_usd() {
        // USD keeps the hierarchy and each item's own eye, so it gets the
        // scene as it is.
        let exporter = USD_EXPORTER
            .get()
            .ok_or("This build of Operandi doesn't include USD support")?;
        return exporter(path, scene, format);
    }
    // A child hidden by its parent's eye (GV-01) exports as hidden.
    let resolved = scene.resolved_eyes();
    let scene = &resolved;
    if format == ExportFormat::Lxo {
        return export_lxo(path, scene);
    }
    if matches!(format, ExportFormat::Step | ExportFormat::Iges) {
        return cad::export(path, scene, format);
    }
    // LightWave keeps layers, pivots and hierarchy: items aren't flattened
    // and hidden items are written as hidden layers.
    if matches!(format, ExportFormat::Lwo | ExportFormat::Lwo3) {
        let mut report = ExportReport::default();
        let data = lwo_write::write_in(
            scene,
            &mut report,
            lwo_write::Places::World,
            format == ExportFormat::Lwo3,
            path.parent(),
        )?;
        write_atomic(path, &data)?;
        return Ok(report);
    }
    // A LightWave scene writes its meshes to an .lwo beside it (lws.rs).
    if format == ExportFormat::Lws {
        return lws::export(path, scene);
    }
    // glTF keeps the hierarchy (gltf_write): items aren't baked.
    if matches!(format, ExportFormat::Gltf | ExportFormat::Glb) {
        let mut notes = Vec::new();
        let data = gltf_write::write(scene, format == ExportFormat::Glb, &mut notes)?;
        write_atomic(path, &data)?;
        let hidden = scene
            .items
            .iter()
            .filter(|i| !i.visible && i.is_mesh())
            .count();
        if hidden > 0 {
            notes.push(format!("{hidden} hidden item(s) not exported"));
        }
        return Ok(ExportReport {
            items: scene
                .items
                .iter()
                .filter(|i| i.visible && i.is_mesh() && !i.mesh.faces.is_empty())
                .count(),
            polygons: scene
                .items
                .iter()
                .filter(|i| i.visible && i.is_mesh())
                .map(|i| i.mesh.faces.len())
                .sum(),
            notes,
        });
    }
    let options = io_options();
    let mut meshes = world_meshes(scene)?;
    // OBJ and STL numbers in the chosen export unit.
    let unit = match format {
        ExportFormat::Obj => options.obj_export_units,
        ExportFormat::StlBinary | ExportFormat::StlAscii => options.stl_export_units,
        _ => FileUnit::Meters,
    };
    // Up Axis: files are written Y-up (SVG and GEO too, as before only
    // for a Y-up scene).
    let turn = options.file_to_scene().transpose();
    let turns = options.up_axis != 1 && format != ExportFormat::Svg;
    if unit != FileUnit::Meters || turns {
        for m in &mut meshes {
            for p in &mut m.mesh.vertices {
                if turns {
                    *p = turn * *p;
                }
                *p /= unit.metres();
            }
        }
    }
    if meshes.iter().all(|m| m.mesh.faces.is_empty()) {
        return Err("Nothing to export: no visible item has polygons".into());
    }
    let mut report = ExportReport {
        items: meshes.iter().filter(|m| !m.mesh.faces.is_empty()).count(),
        polygons: meshes.iter().map(|m| m.mesh.faces.len()).sum(),
        notes: Vec::new(),
    };
    let hidden = scene
        .items
        .iter()
        .filter(|i| !i.visible && i.is_mesh())
        .count();
    if hidden > 0 {
        report
            .notes
            .push(format!("{hidden} hidden item(s) not exported"));
    }
    let data = match format {
        ExportFormat::Obj => {
            let mtl = path.with_extension("mtl");
            let mtl_name = mtl
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let (obj, library) = obj::write(
                &meshes,
                options.obj_save_groups,
                options.obj_save_mtl.then_some(mtl_name.as_str()),
                &mut report.notes,
            );
            if let Some(library) = library {
                write_atomic(&mtl, &library)?;
            }
            obj
        }
        ExportFormat::StlBinary => stl::write_binary(&meshes, &mut report.notes)?,
        ExportFormat::StlAscii => stl::write_ascii(&meshes, &mut report.notes),
        ExportFormat::Gltf | ExportFormat::Glb => {
            unreachable!("glTF returns through gltf_write above")
        }
        ExportFormat::Geo => geo::write(&meshes, &mut report.notes)?,
        ExportFormat::Svg => svg::write(&meshes, &mut report.notes),
        ExportFormat::PlyBinary => ply::write_binary(&meshes, &mut report.notes)?,
        ExportFormat::PlyAscii => ply::write_ascii(&meshes, &mut report.notes)?,
        ExportFormat::Fbx => fbx_write::write(&meshes, &mut report.notes)?,
        ExportFormat::ThreeMf => threemf::write(&meshes, &mut report.notes)?,
        ExportFormat::Alembic => {
            write_atomic_with(path, |temp| abc::write(temp, &meshes, &mut report.notes))?;
            return Ok(report);
        }
        ExportFormat::Lxo => unreachable!("LXO returns through export_lxo above"),
        ExportFormat::Lwo | ExportFormat::Lwo3 => {
            unreachable!("LWO returns through lwo_write above")
        }
        ExportFormat::Lws => unreachable!("LWS returns through lws::export above"),
        ExportFormat::Step | ExportFormat::Iges => {
            unreachable!("STEP and IGES return through cad::export above")
        }
        ExportFormat::Usd | ExportFormat::Usda | ExportFormat::Usdc | ExportFormat::Usdz => {
            unreachable!("USD returns through the registered exporter above")
        }
    };
    write_atomic(path, &data)?;
    Ok(report)
}

/// LXO keeps the scene's structure (items, transforms, parenting, hidden
/// state), so unlike the flat formats nothing is baked and hidden items are
/// written hidden. An imported LXO source stays read-only.
fn export_lxo(path: &Path, scene: &Scene) -> Result<ExportReport> {
    if let Some(source) = &scene.import_source {
        let original = Path::new(&source.path);
        if path == original
            || (path.canonicalize().is_ok()
                && path.canonicalize().ok() == original.canonicalize().ok())
        {
            return Err("The imported LXO source is read-only; choose another name".into());
        }
    }
    let mut notes = Vec::new();
    // Backdrops aren't written (BD-14); neither are cameras and lights yet
    // (CL-3 adds them). One that parents other items stays as an empty item
    // so the hierarchy survives.
    let mut model = scene.clone();
    // Group Locators aren't written (LXO export has no empty items yet):
    // their children move up to the locator's own parent in place, so
    // they keep their world placement (GL-08, provisional).
    let locators: Vec<u64> = model
        .items
        .iter()
        .filter(|i| i.is_transform_locator())
        .map(|i| i.id)
        .collect();
    if !locators.is_empty() {
        let ids: Vec<u64> = model.items.iter().map(|i| i.id).collect();
        for id in ids {
            let up = |scene: &Scene, mut p: Option<u64>| {
                while let Some(at) = p.filter(|at| locators.contains(at)) {
                    p = scene.item(at).and_then(|i| i.parent);
                }
                p
            };
            let parent = model.item(id).and_then(|i| i.parent);
            if parent.is_some_and(|p| locators.contains(&p)) {
                let target = up(&model, parent);
                model.set_parent(id, target, true).map_err(|e| {
                    format!("LXO export leaves Group Locators out, and an item under one can't keep its place: {e}")
                })?;
            }
        }
        model.items.retain(|i| !i.is_transform_locator());
        notes.push(format!(
            "{} Group Locator(s) and Locator(s) not exported; their children keep their places",
            locators.len()
        ));
    }
    let parents: std::collections::BTreeSet<u64> =
        model.items.iter().filter_map(|i| i.parent).collect();
    model
        .items
        .retain(|i| i.is_mesh() || parents.contains(&i.id));
    for item in &mut model.items {
        item.backdrop = None;
        item.camera = None;
        item.light = None;
    }
    model.render_camera = None;
    model.images.clear();
    if model
        .selection
        .item
        .is_some_and(|id| model.items.iter().all(|i| i.id != id))
    {
        model.select_item(None);
    }
    let skipped = scene.items.len() - locators.len() - model.items.len();
    if skipped > 0 {
        notes.push(format!("{skipped} Backdrop(s) not exported"));
    }
    let scene = &model;
    let data = crate::lxo::center_pivot::write(scene, &mut notes)?;
    write_atomic(path, &data)?;
    Ok(ExportReport {
        items: scene
            .items
            .iter()
            .filter(|i| !i.mesh.faces.is_empty())
            .count(),
        polygons: scene.items.iter().map(|i| i.mesh.faces.len()).sum(),
        notes,
    })
}

/// Same-folder create-new temporary, sync, rename: the destination is either
/// the old file or the complete new one.
fn write_atomic(path: &Path, data: &[u8]) -> Result<()> {
    write_atomic_with(path, |temp| {
        let mut file = OpenOptions::new()
            .write(true)
            .open(temp)
            .map_err(|e| format!("Cannot create export temporary: {e}"))?;
        file.write_all(data)
            .map_err(|e| format!("Cannot write export: {e}"))
    })
}

/// `write_atomic` for a writer that fills the temporary file itself (a C
/// library that opens the path, like Alembic's). The temporary is created
/// empty first so an existing file is never taken over.
fn write_atomic_with(path: &Path, fill: impl FnOnce(&Path) -> Result<()>) -> Result<()> {
    refuse_scene_file(path)?;
    path.file_name().ok_or("Choose a file to export to")?;
    operandi_files::write_atomic_with(path, fill)
}

/// Export never replaces an Operandi scene.
pub fn refuse_scene_file(path: &Path) -> Result<()> {
    if path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("opscene"))
    {
        return Err("Export can't replace a scene file; choose another name".into());
    }
    Ok(())
}

/// A polygon as read from a file, before validation.
#[derive(Clone, Debug, Default)]
pub(crate) struct RawFace {
    pub vertices: Vec<u32>,
    /// One per corner when the file had texture coordinates for this face.
    pub uv: Option<Vec<DVec2>>,
    pub material: String,
    pub smooth: bool,
}

/// One item's worth of geometry read from a file.
#[derive(Clone, Debug, Default)]
pub(crate) struct RawMesh {
    pub name: String,
    pub points: Vec<DVec3>,
    pub faces: Vec<RawFace>,
    /// One per polygon corner, in `faces` order, when the file gave
    /// normals (OBJ `vn`, #540, OI-14..20): the normal of each corner that
    /// names one, as written (not normalised), absent for the others.
    /// Empty when the file has none. One flat list, not a list per
    /// polygon: importing moves polygons several times, and a 47M-triangle
    /// file paid seconds for each list that travelled with them. They
    /// become the mesh's [`IMPORTED_NORMAL_MAP`].
    pub corner_normals: Vec<crate::CornerNormal>,
    /// Material settings the file carried, by tag name (glTF).
    pub materials: BTreeMap<String, crate::Material>,
    /// Becomes a Static Mesh item (static_mesh.rs; OBJ's Import as Static
    /// Mesh), triangulated.
    pub static_mesh: bool,
    /// The file's UV set names in file order, when it named more than one
    /// (FBX): the faces' own `uv` is the first, `extra_uvs` the rest.
    /// Empty: the faces' UVs become [`UV_MAP`] as before. The mesh keeps
    /// this order (VMO-02).
    pub uv_names: Vec<String>,
    /// The second and later UV sets, one row per face in `faces` order,
    /// corners as the face lists them (`None`: no coordinates there).
    pub extra_uvs: Vec<Vec<Option<Vec<DVec2>>>>,
}

/// Build the new scene. Each non-empty raw mesh becomes one item; each
/// one built is reported to `steps` by its share of the polygons.
fn scene_from(meshes: Vec<RawMesh>, notes: &mut Vec<String>, steps: Steps) -> Result<Scene> {
    use import_steps::{BUILDING_MESHES, CHECKING};
    let total = meshes.iter().map(|m| m.faces.len()).sum::<usize>().max(1);
    let mut built = 0;
    let mut untriangulated = 0;
    let mut scene = Scene::default();
    let mut first = None;
    // HS-15: static items come with one empty, editable mesh.
    if meshes.iter().any(|m| m.static_mesh) {
        scene.new_mesh()?;
        first = scene.items.last().map(|i| i.id);
    }
    for mut raw in meshes {
        let static_mesh = raw.static_mesh;
        built += raw.faces.len();
        if steps.canceled() {
            return Err(CANCELED.into());
        }
        let name = raw.name.clone();
        scene.materials.append(&mut raw.materials);
        let Some(mesh) = built_mesh(raw, notes, &mut untriangulated)? else {
            continue;
        };
        first.get_or_insert(add_mesh_item(&mut scene, name, mesh, static_mesh)?);
        let done = built as f32 / total as f32;
        steps.within(BUILDING_MESHES, CHECKING, done, "Building the meshes")?;
    }
    checked_scene(scene, first, notes, untriangulated, steps)
}

/// [`build_mesh`], triangulated when the mesh is to be a Static Mesh;
/// polygons Triple refuses stay as they are and are added to
/// `untriangulated` (provisional, HS-Q10).
fn built_mesh(
    raw: RawMesh,
    notes: &mut Vec<String>,
    untriangulated: &mut usize,
) -> Result<Option<crate::MeshSlot>> {
    let static_mesh = raw.static_mesh;
    let Some(mut mesh) = build_mesh(raw, notes)? else {
        return Ok(None);
    };
    if static_mesh {
        let (triangulated, refused) =
            crate::scene_items::static_mesh::triangulated_with_refusals(&mesh)?;
        mesh = triangulated;
        *untriangulated += refused;
    }
    Ok(Some(mesh.into()))
}

/// Adds an imported mesh to `scene` as a new item; says its id.
fn add_mesh_item(
    scene: &mut Scene,
    name: String,
    mesh: crate::MeshSlot,
    static_mesh: bool,
) -> Result<u64> {
    // A part the file names takes that name as it is: finding the next
    // free "Mesh (n)" name reads every item made so far, which made a
    // file of 100,000 named parts take about a minute (huge-scene B1).
    let name = (!name.trim().is_empty()).then_some(name);
    scene.new_mesh_named(name)?;
    let item = scene.items.last_mut().expect("new_mesh added an item");
    item.mesh = mesh;
    item.common.static_mesh = static_mesh;
    Ok(item.id)
}

/// The last steps of building an imported scene: `first` selected, the
/// scene checked, its Static Meshes packed, and a note for polygons a
/// Static Mesh kept untriangulated.
fn checked_scene(
    mut scene: Scene,
    first: Option<u64>,
    notes: &mut Vec<String>,
    untriangulated: usize,
    steps: Steps,
) -> Result<Scene> {
    steps.at(import_steps::CHECKING, "Checking the scene")?;
    if scene.items.is_empty() {
        return Err("The file has no polygons to import; current document preserved".into());
    }
    scene.select_item(first);
    scene.validate()?;
    scene.pack_static();
    if untriangulated > 0 {
        notes.push(format!(
            "Static Mesh import kept {untriangulated} polygon(s) untriangulated"
        ));
    }
    Ok(scene)
}

/// The unit and up-axis change `import_file` gives every other file's
/// points, and the turn `obj_normals` gives OBJ normals.
fn place_static(source: &mut obj_read::StaticSource, options: &IoOptions) {
    let turn = options.file_to_scene();
    let unit = options.obj_import_units;
    if unit != FileUnit::Meters || options.up_axis != 1 {
        source
            .positions_mut()
            .par_iter_mut()
            .for_each(|p| *p = turn * (*p * unit.metres()));
    }
    source
        .normals_mut()
        .par_iter_mut()
        .for_each(|n| *n = n.map(|n| turn * n));
}

/// [`scene_from`] for an OBJ read for Import as Static Mesh: each item is
/// built straight into its packed form where it can be, and as every
/// other import is where it can't.
fn static_scene_from(
    mut source: obj_read::StaticSource,
    notes: &mut Vec<String>,
    steps: Steps,
) -> Result<Scene> {
    use import_steps::{BUILDING_MESHES, CHECKING};
    let items = source.item_count();
    let total = (0..items)
        .map(|i| source.polygon_count(i))
        .sum::<usize>()
        .max(1);
    let mut built = 0;
    let mut untriangulated = 0;
    let mut scene = Scene::default();
    let mut first = None;
    // HS-15: static items come with one empty, editable mesh.
    if items > 0 {
        scene.new_mesh()?;
        first = scene.items.last().map(|i| i.id);
    }
    for index in 0..items {
        built += source.polygon_count(index);
        if steps.canceled() {
            return Err(CANCELED.into());
        }
        let name = source.name(index).to_owned();
        let mesh = match source.build(index, notes)? {
            obj_read::StaticBuilt::Slot(mesh) => Some(mesh),
            obj_read::StaticBuilt::Raw(raw) => built_mesh(raw, notes, &mut untriangulated)?,
            obj_read::StaticBuilt::Nothing => None,
        };
        let Some(mesh) = mesh else {
            continue;
        };
        first.get_or_insert(add_mesh_item(&mut scene, name, mesh, true)?);
        let done = built as f32 / total as f32;
        steps.within(BUILDING_MESHES, CHECKING, done, "Building the meshes")?;
    }
    checked_scene(scene, first, notes, untriangulated, steps)
}

/// Turn file polygons into a mesh the validator accepts, without dropping
/// usable data: repeated corners collapse, polygons with fewer than three
/// distinct corners are skipped (and counted), zero-area polygons are kept
/// as recorded degenerate faces, and edges shared by more than two polygons
/// or with mismatched winding are recorded as exceptions that tools refuse to
/// edit, rather than failing the import.
fn build_mesh(raw: RawMesh, notes: &mut Vec<String>) -> Result<Option<Mesh>> {
    // A mesh over the size limit is left out with a note; the rest of the
    // file still comes in (hidden-limits B1: it refused the whole file).
    if let Some(e) = crate::mesh_too_big(raw.points.len(), raw.faces.len()) {
        notes.push(format!("{}: left out. {e}", raw.name));
        return Ok(None);
    }
    if raw.points.iter().any(|p| !p.is_finite()) {
        return Err(format!("{}: non-finite point coordinates", raw.name));
    }
    let mut normals = normal_rows(&raw.faces, &raw.corner_normals);
    drop(raw.corner_normals);
    // The later UV sets follow the cleaned corners by point (VMO-02).
    let raw_corners: Vec<Vec<u32>> = if raw.extra_uvs.is_empty() {
        Vec::new()
    } else {
        raw.faces.iter().map(|f| f.vertices.clone()).collect()
    };
    let cleaned = clean_faces(raw.faces, raw.points.len())
        .ok_or_else(|| format!("{}: polygon refers to a missing point", raw.name))?;
    let skipped = cleaned.iter().filter(|f| f.is_none()).count();
    let extra_maps: Vec<Vec<Vec<Option<DVec2>>>> = raw
        .extra_uvs
        .iter()
        .map(|set| extra_uv_rows(&cleaned, &raw_corners, set))
        .collect();
    if skipped > 0 && !normals.is_empty() {
        normals = normals
            .into_iter()
            .zip(&cleaned)
            .filter_map(|(row, kept)| kept.is_some().then_some(row))
            .collect();
    }
    // Split on every core when every polygon is kept (one at a time this
    // was the longest stretch of importing a 48M-polygon scan). Only a
    // list rayon can index goes straight into its place: leaving out the
    // skipped ones on every core kept the polygons twice over (45 GB).
    let kept: Vec<CleanFace> = if skipped == 0 {
        cleaned
            .into_par_iter()
            .map(|f| f.expect("no polygon was skipped"))
            .collect()
    } else {
        cleaned.into_iter().flatten().collect()
    };
    let (mut faces, uvs) = split_clean_faces(kept);
    if skipped > 0 {
        notes.push(format!(
            "{}: skipped {skipped} point/line element(s) with fewer than 3 corners",
            raw.name
        ));
    }
    if faces.is_empty() {
        return Ok(None);
    }
    // Keep only points some polygon uses, in file order.
    let mut remap = vec![u32::MAX; raw.points.len()];
    for f in &faces {
        for &v in &f.vertices {
            remap[v as usize] = 0;
        }
    }
    let mut points = Vec::new();
    for (i, slot) in remap.iter_mut().enumerate() {
        if *slot == 0 {
            *slot = points.len() as u32;
            points.push(raw.points[i]);
        }
    }
    faces.par_iter_mut().for_each(|f| {
        for v in &mut f.vertices {
            *v = remap[*v as usize];
        }
    });
    let mut mesh = Mesh {
        vertices: points,
        faces: faces.into(),
        ..Default::default()
    };
    let first_name = raw.uv_names.first().map_or(UV_MAP, String::as_str);
    if uvs.iter().flatten().any(Option::is_some) {
        mesh.uv_maps.insert(first_name.into(), uvs);
    }
    for (name, rows) in raw.uv_names.iter().skip(1).zip(extra_maps) {
        if rows.iter().flatten().any(Option::is_some) && !mesh.uv_maps.contains_key(name) {
            mesh.uv_maps.insert(name.clone(), rows);
        }
    }
    let present: Vec<String> = (raw.uv_names.iter())
        .filter(|n| mesh.uv_maps.contains_key(*n))
        .cloned()
        .collect();
    let uv = crate::statistics::MapKind::Uv;
    crate::scene_items::vertex_map_order::record_file_order(&mut mesh, uv, &present);
    if !normals.is_empty() {
        let name = IMPORTED_NORMAL_MAP.to_owned();
        mesh.attributes.normal_map_order = vec![name.clone()];
        mesh.attributes.corner_normals.insert(name, normals);
    }
    finish_mesh(&mut mesh, &raw.name, notes)?;
    Ok(Some(mesh))
}

/// The kept polygons' faces and per-corner UVs as two lists (on every
/// core: a scan has tens of millions of polygons).
fn split_clean_faces(kept: Vec<CleanFace>) -> (Vec<Face>, Vec<Vec<Option<DVec2>>>) {
    kept.into_par_iter().map(|c| (c.face, c.uvs)).unzip()
}

/// The mesh's normal map rows, one per polygon of `faces`, from the
/// file's flat per-corner list: built once, on every core, straight into
/// the list the mesh keeps. Each row keeps the corners `clean_face`
/// keeps. Empty when no corner has a normal.
fn normal_rows(faces: &[RawFace], corners: &[crate::CornerNormal]) -> Vec<CornerNormals> {
    if !corners.par_iter().any(|n| n.is_some()) {
        return Vec::new();
    }
    let mut starts = Vec::with_capacity(faces.len());
    let mut at = 0;
    for f in faces {
        starts.push(at);
        at += f.vertices.len();
    }
    // A reader that gives normals gives one per corner.
    if at != corners.len() {
        debug_assert!(false, "{} normals for {at} corners", corners.len());
        return Vec::new();
    }
    faces
        .par_iter()
        .zip(starts)
        .map(|(f, start)| kept_corner_normals(&f.vertices, &corners[start..][..f.vertices.len()]))
        .collect()
}

/// A polygon's normals for the corners `clean_face` keeps: every corner
/// but the repeats of a point in a row (last to first too).
///
/// OI-14..20: each corner keeps its own normal as written, even when
/// others of its polygon have none (those fall back to computed normals)
/// and without normalising it. Shading normalises when it reads, and
/// skips a zero one (`vertex_normals::custom_corner_normal`).
fn kept_corner_normals(vertices: &[u32], normals: &[crate::CornerNormal]) -> CornerNormals {
    let repeats = vertices.windows(2).any(|w| w[0] == w[1])
        || (vertices.len() > 1 && vertices.first() == vertices.last());
    if !repeats {
        return normals.iter().copied().collect();
    }
    let mut kept: Vec<(u32, crate::CornerNormal)> = Vec::with_capacity(vertices.len());
    for (&v, &n) in vertices.iter().zip(normals) {
        if kept.last().is_none_or(|c| c.0 != v) {
            kept.push((v, n));
        }
    }
    while kept.len() > 1 && kept.first().map(|c| c.0) == kept.last().map(|c| c.0) {
        kept.pop();
    }
    kept.into_iter().map(|c| c.1).collect()
}

/// OBJ normals follow the scene's up axis. Unit conversion
/// affects positions only, so authored normal lengths survive this rotation.
fn obj_normals(mut meshes: Vec<RawMesh>, options: &IoOptions) -> Vec<RawMesh> {
    let turn = options.file_to_scene();
    for m in &mut meshes {
        m.corner_normals
            .par_iter_mut()
            .for_each(|n| *n = n.map(|n| turn * n));
    }
    meshes
}

/// The vertex normal map a file's own normals come in as (OBJ `vn`,
/// OI-14..20).
pub const IMPORTED_NORMAL_MAP: &str = "Surface Normal";

/// A polygon's normal per corner as a file gave them: none where that
/// corner names none. A compact row from the reader on, so a scan of tens
/// of millions of triangles makes no list per polygon for its normals.
pub(crate) type CornerNormals = crate::NormalRow;

/// Polygons with more corners than this are skipped on import.
const MOST_CORNERS: usize = 4096;

/// A polygon `clean_faces` keeps, with its UV per corner (an empty list
/// when no polygon of the file has any). Its normals: `normal_rows`.
struct CleanFace {
    face: Face,
    uvs: Vec<Option<DVec2>>,
}

/// `build_mesh`'s polygons, cleaned on every core, in order: repeated
/// corners collapsed (including last-to-first), with their UVs per corner
/// where the file gave every corner a finite one; `None` for a polygon
/// skipped for having fewer than three distinct corners (or more than
/// `MOST_CORNERS`). `None` overall when a polygon names a point past
/// `points`.
fn clean_faces(faces: Vec<RawFace>, points: usize) -> Option<Vec<Option<CleanFace>>> {
    if faces
        .par_iter()
        .any(|f| f.vertices.iter().any(|&v| v as usize >= points))
    {
        return None;
    }
    // No UVs anywhere, as in most scans: no per-corner lists.
    let any_uv = faces.par_iter().any(|f| f.uv.is_some());
    Some(
        faces
            .into_par_iter()
            .map(|f| clean_face(f, any_uv))
            .collect(),
    )
}

/// The corners kept here are the ones `kept_corner_normals` keeps.
fn clean_face(f: RawFace, any_uv: bool) -> Option<CleanFace> {
    let mut corners: Vec<(u32, Option<DVec2>)> = Vec::with_capacity(f.vertices.len());
    for (i, &v) in f.vertices.iter().enumerate() {
        let uv = f.uv.as_ref().and_then(|u| u.get(i).copied());
        if corners.last().is_none_or(|c| c.0 != v) {
            corners.push((v, uv));
        }
    }
    while corners.len() > 1 && corners.first().map(|c| c.0) == corners.last().map(|c| c.0) {
        corners.pop();
    }
    let vertices: Vec<u32> = corners.iter().map(|c| c.0).collect();
    if !distinct_at_least_3(&vertices) || corners.len() > MOST_CORNERS {
        return None;
    }
    let has_uv = f.uv.is_some() && corners.iter().all(|c| c.1.is_some_and(|u| u.is_finite()));
    let uvs = if any_uv {
        corners.iter().map(|c| c.1.filter(|_| has_uv)).collect()
    } else {
        Vec::new()
    };
    let face = Face {
        vertices,
        uv: None,
        material: f.material,
        smooth: f.smooth,
        part: None,
        material_label: None,
    };
    Some(CleanFace { face, uvs })
}

/// One later UV set (`RawMesh::extra_uvs`) as a map's rows for the kept
/// polygons: each kept corner takes the coordinate of the file corner at
/// the same point (cleaning only drops repeated corners). A polygon gets
/// a row only when every kept corner has a finite coordinate.
fn extra_uv_rows(
    cleaned: &[Option<CleanFace>],
    raw_corners: &[Vec<u32>],
    set: &[Option<Vec<DVec2>>],
) -> Vec<Vec<Option<DVec2>>> {
    cleaned
        .iter()
        .enumerate()
        .filter_map(|(f, kept)| {
            let kept = kept.as_ref()?;
            let corners = &kept.face.vertices;
            let row = set.get(f).and_then(Option::as_ref).and_then(|uvs| {
                let raw = raw_corners.get(f)?;
                corners
                    .iter()
                    .map(|v| {
                        let at = raw.iter().position(|r| r == v)?;
                        uvs.get(at).copied().filter(|u| u.is_finite())
                    })
                    .collect::<Option<Vec<DVec2>>>()
            });
            Some(match row {
                Some(uvs) => uvs.into_iter().map(Some).collect(),
                None => vec![None; corners.len()],
            })
        })
        .collect()
}

/// Has the list at least three different values?
fn distinct_at_least_3(values: &[u32]) -> bool {
    let Some(&a) = values.first() else {
        return false;
    };
    let Some(&b) = values.iter().find(|&&v| v != a) else {
        return false;
    };
    values.iter().any(|&v| v != a && v != b)
}

/// The checks every imported mesh gets: zero-area polygons are recorded as
/// degenerate and non-manifold or mismatched edges as exceptions (both
/// noted), then the mesh is validated.
pub fn finish_mesh(mesh: &mut Mesh, name: &str, notes: &mut Vec<String>) -> Result<()> {
    // Imports skip what they can't hold and say so (Jason 2026-12-11,
    // #1145): one bad polygon no longer fails the whole file.
    skip_invalid_polygons(mesh, name, notes)?;
    // No keyhole polygons (Jason 2026-11-29): a polygon whose doubled
    // bridge edges fake a hole comes in as ordinary polygons.
    if crate::has_keyholes(mesh) {
        let (split, report) = crate::split_keyholes(mesh)?;
        if report.any() {
            *mesh = split;
            notes.extend(report.note(name));
        }
    }
    let degenerate: BTreeSet<u32> = (0..mesh.faces.len() as u32)
        .into_par_iter()
        .filter(|&f| {
            let face = &mesh.faces[f as usize];
            // A line has no area by nature; it isn't a degenerate polygon.
            // But one that repeats a point (a two-point line from a point
            // to itself, #1195) is kept and marked like any other
            // repeating polygon, or validation fails the whole file.
            crate::keyholes::repeats(&face.vertices)
                || (!mesh.is_polyline(f as usize) && mesh.normal(f as usize) == DVec3::ZERO)
        })
        .collect::<Vec<u32>>()
        .into_iter()
        .collect();
    if !degenerate.is_empty() {
        notes.push(format!(
            "{name}: {} zero-area polygon(s) kept as degenerate",
            degenerate.len()
        ));
    }
    mesh.attributes.degenerate_faces = degenerate;
    // The last guard (#1195): whatever polygon `validate` would still
    // refuse, for any reason it knows, is skipped and counted, so one bad
    // polygon can never fail a whole file. It asks the validator's own
    // per-polygon check, so the two can't drift apart.
    skip_polygons_validate_refuses(mesh, name, notes)?;
    let exceptions = edge_exceptions(mesh);
    if !exceptions.is_empty() {
        notes.push(format!(
            "{name}: {} edge(s) are non-manifold or have mismatched winding; tools won't edit them",
            exceptions.len()
        ));
    }
    mesh.attributes.extrude_edge_uses = exceptions;
    mesh.validate().map_err(|e| format!("{name}: {e}"))
}

/// Removes polygons whose point count or point numbers no mesh can hold
/// (fewer points than their kind needs, more than the most a polygon may
/// have, a point that isn't there), with a note naming how many.
fn skip_invalid_polygons(mesh: &mut Mesh, name: &str, notes: &mut Vec<String>) -> Result<()> {
    let bad: BTreeSet<usize> = (0..mesh.faces.len())
        .into_par_iter()
        .filter(|&f| mesh.face_shape_is_invalid(f, &mesh.faces[f]))
        .collect::<Vec<usize>>()
        .into_iter()
        .collect();
    if bad.is_empty() {
        return Ok(());
    }
    mesh.remove_faces(&bad)?;
    notes.push(format!(
        "{name}: {} polygon(s) that can't be read were skipped",
        bad.len()
    ));
    Ok(())
}

/// Removes every polygon `Mesh::validate` would refuse (whatever the
/// reason), with a note naming how many.
fn skip_polygons_validate_refuses(
    mesh: &mut Mesh,
    name: &str,
    notes: &mut Vec<String>,
) -> Result<()> {
    let bad: BTreeSet<usize> = (0..mesh.faces.len())
        .into_par_iter()
        .filter(|&f| mesh.face_error(f, &mesh.faces[f]).is_some())
        .collect::<Vec<usize>>()
        .into_iter()
        .collect();
    if bad.is_empty() {
        return Ok(());
    }
    mesh.remove_faces(&bad)?;
    notes.push(format!(
        "{name}: {} polygon(s) that can't be held were skipped",
        bad.len()
    ));
    Ok(())
}

/// Edges the validator treats as exceptional: more than two uses, or two
/// uses running the same direction. The validator's own result, so always
/// what `Mesh::validate` expects (polylines aren't counted), and
/// remembered per topology so the validation that follows doesn't
/// recompute it. It used to build a map entry per edge here, which took
/// most of the time opening a 5-million-polygon scene.
pub fn edge_exceptions(mesh: &Mesh) -> BTreeMap<String, Vec<[u32; 3]>> {
    (*mesh.exceptional_edge_uses()).clone()
}

/// An item ready to write: world-space points, polygons wound for the world
/// transform, and per-corner UVs from the item's texture map.
pub(crate) struct WorldMesh {
    pub name: String,
    pub mesh: Mesh,
    /// Polygon index in `mesh` → whether it is an open polyline.
    pub polyline: Vec<bool>,
    pub uvs: Option<Vec<Vec<Option<DVec2>>>>,
    /// The scene's default-material smoothing (SS-01).
    pub smoothing: crate::shading::SmoothingSettings,
    /// The scene's stored materials, by tag name.
    pub materials: BTreeMap<String, crate::Material>,
}
impl WorldMesh {
    /// Triangles of a polygon as corner indices. Uses the same ear clipping as
    /// drawing; a fan is the fallback for shapes it refuses (they are drawn
    /// the same way, so the exported surface matches what was on screen as
    /// closely as the shape allows).
    pub fn triangles(&self, face: usize) -> Vec<[usize; 3]> {
        self.mesh.surface_triangles(face).unwrap_or_else(|_| {
            (1..self.mesh.faces[face].vertices.len().saturating_sub(1))
                .map(|i| [0, i, i + 1])
                .collect()
        })
    }
    /// Unit normal of a polygon, or zero for degenerate ones.
    pub fn normal(&self, face: usize) -> DVec3 {
        self.mesh.normal(face).normalize_or_zero()
    }
    pub fn surface_faces(&self) -> impl Iterator<Item = usize> + '_ {
        (0..self.mesh.faces.len()).filter(|&f| !self.polyline[f])
    }
}

fn world_meshes(scene: &Scene) -> Result<Vec<WorldMesh>> {
    let mut out = Vec::new();
    // Backdrops are viewport references, never part of the model (BD-14);
    // cameras and lights have no geometry.
    for item in scene.items.iter().filter(|i| i.visible && i.is_mesh()) {
        out.push(world_mesh(scene, item)?);
    }
    Ok(out)
}

fn world_mesh(scene: &Scene, item: &Item) -> Result<WorldMesh> {
    let matrix: DMat4 = scene.world_matrix(item.id)?;
    let mirrored = matrix.determinant() < 0.0;
    let mut mesh: Mesh = (*item.mesh).clone();
    for p in &mut mesh.vertices {
        *p = matrix.transform_point3(*p);
    }
    let polyline: Vec<bool> = (0..mesh.faces.len()).map(|f| mesh.is_polyline(f)).collect();
    let map = mesh
        .uv_maps
        .get(UV_MAP)
        .or_else(|| {
            crate::scene_items::vertex_map_order::first_uv_map_name(&mesh)
                .and_then(|n| mesh.uv_maps.get(n))
        })
        .cloned();
    let mut uvs: Option<Vec<Vec<Option<DVec2>>>> = map.or_else(|| {
        mesh.faces.iter().any(|f| f.uv.is_some()).then(|| {
            mesh.faces
                .iter()
                .map(|f| match &f.uv {
                    Some(uv) => uv.iter().map(|&u| Some(u)).collect(),
                    None => vec![None; f.vertices.len()],
                })
                .collect()
        })
    });
    // A mirroring transform turns the polygons inside out; reverse each
    // surface polygon (and its UVs) so the exported normals face outward.
    if mirrored {
        for (f, face) in mesh.faces.iter_mut().enumerate() {
            if polyline[f] {
                continue;
            }
            face.vertices[1..].reverse();
            if let Some(uv) = uvs.as_mut().and_then(|u| u.get_mut(f)) {
                uv[1..].reverse();
            }
        }
        // The mesh's own maps follow, for writers that write every map
        // (FBX's UV sets, VMO-02).
        for rows in mesh.uv_maps.values_mut() {
            for (f, row) in rows.iter_mut().enumerate() {
                if !polyline.get(f).copied().unwrap_or(true) && row.len() > 1 {
                    row[1..].reverse();
                }
            }
        }
    }
    if uvs
        .as_ref()
        .is_some_and(|u| u.iter().flatten().all(Option::is_none))
    {
        uvs = None;
    }
    Ok(WorldMesh {
        smoothing: scene.smoothing.clone(),
        materials: scene.materials.clone(),
        name: item.name.clone(),
        mesh,
        polyline,
        uvs,
    })
}

/// Per-corner normals, by the scene's smoothing (SS-02) so an export
/// shades like the viewport.
pub(crate) fn corner_normals(m: &WorldMesh) -> Vec<Vec<DVec3>> {
    crate::shading::mesh_corner_normals(&m.mesh, &m.smoothing)
}

/// Shortest decimal that reads back as the same f32. Interchange formats
/// store single precision; writing f32 avoids noise digits from f64.
pub(crate) fn num(v: f64) -> String {
    let f = v as f32;
    if f == 0.0 { "0".into() } else { format!("{f}") }
}
