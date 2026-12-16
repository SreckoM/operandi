//! Native file and folder panels (macOS Open/Save panels via `rfd`; also
//! native on Windows and Linux), shown as non-blocking sheets. Tests swap in
//! a plain function as a stand-in: they have no window to show a panel, and
//! without either the typed-path dialogs remain as a fallback.
use std::path::{Path, PathBuf};

/// What to ask the user for.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Choose {
    /// An existing scene or LXO file, starting in `folder`.
    Open { folder: PathBuf },
    /// An interchange file (OBJ, STL, glTF/GLB, GEO) to import.
    Import { folder: PathBuf },
    /// An MDD cache. A suggested name opens the save panel.
    MddFile {
        folder: PathBuf,
        title: &'static str,
        name: Option<String>,
    },
    /// Where to save a scene, starting in `folder` with `name` suggested.
    Save { folder: PathBuf, name: String },
    /// Where to export in `format`, starting in `folder` with `name` suggested.
    Export {
        folder: PathBuf,
        name: String,
        format: operandi_core::interchange::ExportFormat,
    },
    /// A picture starting in `folder`, with a filter chosen for its purpose.
    Image { folder: PathBuf },
    /// An IES photometry file for a photometric light (LP-PH-01).
    Photometry { folder: PathBuf },
    /// A latitude-longitude picture for an environment (HDR, EXR, PNG,
    /// JPEG or TIFF).
    EnvironmentImage { folder: PathBuf },
    /// An OpenVDB file for a VDB Volume.
    VolumeFile { folder: PathBuf },
    /// A 3D Gaussian Splatting `.ply` for a Gaussian Splats item.
    SplatFile { folder: PathBuf },
    /// Where to bake a Gaussian Splats item's shown splats, `name`
    /// suggested.
    SaveSplats { folder: PathBuf, name: String },
    /// A node graph file (JSON) to import as Node Materials (NM-05).
    NodeGraph { folder: PathBuf },
    /// A Python script to run (Run Script…).
    Script { folder: PathBuf },
    /// A kit package to install (Install Kit…): .opkit or .zip.
    KitPackage { folder: PathBuf },
    /// A JSON colour scheme to import.
    LoadColorScheme { folder: PathBuf },
    /// Where to export the current colours as JSON.
    SaveColorScheme { folder: PathBuf, name: String },
    /// Where to save a rendered picture (PNG or JPEG).
    RenderImage { folder: PathBuf, name: String },
    /// Render window Save Image... (IV-36): where to save in `format`.
    ViewerSave {
        folder: PathBuf,
        name: String,
        format: crate::image_viewer::SaveFormat,
    },
    /// Render window Load Image... (IV-38): a picture to add to the strip.
    ViewerLoad { folder: PathBuf },
    /// Where to save a preset (PB-40..42), starting in `folder` with
    /// `name` suggested; `title` names the kind.
    SavePreset {
        folder: PathBuf,
        name: String,
        title: String,
    },
    /// Where to save an environment preset (`.openv`), `name` suggested.
    SaveEnvironmentPreset { folder: PathBuf, name: String },
    /// A preset file to load (PB-50): only presets are offered.
    LoadPreset { folder: PathBuf },
    /// A MaterialX file to import (Stage B).
    MaterialX { folder: PathBuf },
    /// Where to export a material as MaterialX, `name` suggested.
    SaveMaterialX { folder: PathBuf, name: String },
    /// Where to save a baked map (PNG), `name` suggested; `title` is the
    /// command's (bake_dialogs.rs).
    SaveImage {
        folder: PathBuf,
        name: String,
        title: String,
    },
    /// A PNG texture to pad around the active mesh's UVs.
    LoadTexture { folder: PathBuf },
    /// Where to save a painted image, `name` suggested (its extension
    /// first among the types).
    SavePaintImage { folder: PathBuf, name: String },
    /// Where to export the UV layout (UVT-120): SVG, or EPS with `eps`.
    SaveUvLayout {
        folder: PathBuf,
        name: String,
        eps: bool,
    },
    /// A pie file (Export Pie / Import Pie, UIC-312): where to save one,
    /// `name` suggested, or with no name one to open.
    PieFile {
        folder: PathBuf,
        name: Option<String>,
    },
    /// A picture for a control's custom icon (UIC-314): PNG, JPEG or SVG.
    IconFile { folder: PathBuf },
    /// An Auto Rig preset or retarget map (auto_rig_files_ui.rs): where to
    /// save one, `name` suggested, or with no name one to open.
    RigFile {
        folder: PathBuf,
        title: &'static str,
        name: Option<String>,
        filter: &'static str,
        /// The extensions the panel lists; a save takes the first.
        extensions: &'static [&'static str],
    },
    /// A key map file (input_map_files.rs, G9): where to export one,
    /// `name` suggested, or with no name one to import (Operandi's `.json`
    /// or the reference app's `.cfg` / `.xml`).
    KeyMapFile {
        folder: PathBuf,
        name: Option<String>,
    },
    /// A folder (new ones can be made in the panel), starting in `folder`.
    Folder {
        folder: PathBuf,
        title: &'static str,
    },
    /// A kit panel's file value (Browse…, kit_ui.rs): a file of
    /// `extensions` (any with none), where to save one with `save`, or a
    /// folder with `folder`; titled with the value's label.
    KitFile {
        folder: PathBuf,
        name: String,
        title: String,
        extensions: Vec<String>,
        save: bool,
        pick_folder: bool,
    },
}

/// Shows a panel; `None` when cancelled.
pub(crate) type Chooser = fn(Choose) -> Option<PathBuf>;

/// What to do with the chosen path.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Purpose {
    /// Browse… under Folder in Render Frame Range or Playblast (#705).
    AnimFolder,
    SaveAs,
    Open,
    /// File > Import: into the current scene (`scene.importReference`).
    Import,
    /// File > Reference…: link the file as a Reference item.
    AddReference,
    Mdd(crate::files::mdd_ui::Request),
    Export(operandi_core::interchange::ExportFormat),
    /// File > Export USD Overrides: `full` writes changed meshes whole.
    ExportOverrides {
        full: bool,
    },
    SetProject,
    ProjectFolder,
    BackupDirectory,
    /// The picture for Backdrop item `0`.
    BackdropImage(u64),
    /// The Background Image for camera item `0` (CP-V26).
    CameraBackground(u64),
    /// The picture for shader tree Image Map layer `0`.
    ShaderImage(u64),
    /// Load Image… on environment item `0`: its image layer's picture.
    EnvironmentImage(u64),
    /// VDB File > Browse… on VDB Volume item `0`.
    VolumeFile(u64),
    /// Export VDB Sequence… on Smoke Domain item `0` (physics_smoke_ui.rs).
    SmokeExport(u64),
    /// Splat File > Browse… on Gaussian Splats item `0`.
    SplatFile(u64),
    /// Bake Cleanup to PLY… on Gaussian Splats item `0`.
    BakeSplats(u64),
    /// Bake Deform Sequence… on Gaussian Splats item `0` (the base name).
    BakeSplatSequence(u64),
    /// Preview > Options > Save Image.
    PreviewImage,
    /// Render window Save Image... (IV-36).
    ViewerSave(crate::image_viewer_ui::SaveDialog),
    /// Render window Load Image... (IV-38).
    ViewerLoad,
    /// Preferences > Rendering > Recent Frames Folder (IV-12).
    RecentFramesFolder,
    /// Browse… beside a kit panel's file value (the one in
    /// `KitUi::browsing`).
    KitPanelFile,
    /// Preferences > Rendering > Renderer Libraries: library `0` of
    /// `kit_hydra::library_checks` (kit_library_preferences.rs).
    KitLibraryFolder(usize),
    ImportColorScheme,
    ExportColorScheme,
    /// The photometry file for light item `0`.
    Photometry(u64),
    /// A new light-material image layer for light item `0`.
    LightLayerImage(u64),
    /// The active view's Reflection matcap image (matcap.rs).
    MatcapImage,
    /// The Image falloff's picture (FO-54).
    FalloffImage,
    /// Preferences > Defaults > Application > Default Scene.
    DefaultScene,
    /// Save a preset of this source (preset_ui.rs); `1` also writes a
    /// .mtlx beside a material preset (`preset.saveAs mtlx:`).
    SavePreset(operandi_core::preset::PresetSource, bool),
    /// Save an environment preset with these options (EP §Save).
    SaveEnvironmentPreset(operandi_core::preset::EnvironmentPresetOptions),
    /// Load a preset; a material preset goes into this material group.
    LoadPreset(Option<operandi_core::shader_tree::NodeId>),
    /// Import Node Material…: placed as Add Layer places a layer next to
    /// this selected shader tree layer.
    ImportNodeGraph(Option<operandi_core::shader_tree::NodeId>),
    /// Run Script…: run the chosen .py file.
    RunScript,
    /// Install Kit…: show what the chosen package adds, then install it.
    InstallKit,
    /// File > Import MaterialX…: new layers go directly above layer `0`,
    /// or at the top of the shader tree.
    ImportMaterialX(Option<operandi_core::shader_tree::NodeId>),
    /// File > Export Material as MaterialX…: the material or group `0`.
    ExportMaterialX(operandi_core::shader_tree::NodeId),
    /// A folder to add as a Preset Browser root (PB-12).
    PresetBrowserRoot,
    /// A picture for the Preset Browser entry in `thumb_target` (PB-112).
    PresetBrowserThumbnail,
    /// Export UVs to SVG / EPS (`true`).
    UvLayout(bool),
    /// A custom icon for the workbench control in
    /// `workbench.icon_target` (LAY-82).
    WorkbenchIcon,
    /// Bake Curvature/Thickness...: the file the pending line writes.
    BakeTo,
    /// An Auto Rig preset or retarget map: the core line the chosen file
    /// finishes (auto_rig_files_ui.rs).
    RigFile(&'static str),
    /// Pad Texture to UVs...: the picture the pending line pads.
    PadTexture,
    /// Save Image / Save Image As for image `1` of scene tab `0`
    /// (painting.rs). The tab travels with the answer (Astra P8-001).
    PaintImage(u64, u64),
    /// Export Pie: write the pie in `pie_edit.export` there.
    ExportPie,
    /// Import Pie: read the chosen pie file.
    ImportPie,
    /// Export Key Map (true) or Import Key Map (input_map_files.rs, G9).
    KeyMapFile(bool),
    /// Choose File… for the control in `pie_edit.icon_target` (UIC-314).
    FormIcon,
}

/// A native panel shown as a sheet on the window. It doesn't block: a modal
/// panel run from inside the frame update let winit receive events (a window
/// resize) while it was still handling the frame, which aborted the app.
/// The app polls this each frame and acts when the user answers.
pub(crate) struct Pending {
    pub purpose: Purpose,
    future: std::pin::Pin<Box<dyn std::future::Future<Output = Option<PathBuf>>>>,
}
/// Tests: a stand-in native panel that stays open until the test puts an
/// answer here (`Some(None)` is Cancel).
#[cfg(test)]
pub(crate) type HeldAnswer = std::rc::Rc<std::cell::RefCell<Option<Option<PathBuf>>>>;

#[cfg(test)]
impl Pending {
    pub fn held(purpose: Purpose, answer: HeldAnswer) -> Self {
        Self {
            purpose,
            future: Box::pin(std::future::poll_fn(move |_| {
                match answer.borrow_mut().take() {
                    Some(a) => std::task::Poll::Ready(a),
                    None => std::task::Poll::Pending,
                }
            })),
        }
    }
}

impl Pending {
    /// `Some(answer)` once the panel closed; `None` while it's open.
    pub fn poll(&mut self) -> Option<Option<PathBuf>> {
        let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
        match self.future.as_mut().poll(&mut cx) {
            std::task::Poll::Ready(answer) => Some(answer),
            std::task::Poll::Pending => None,
        }
    }
}

/// Extensions a panel enables. One filter holding every type: macOS shows
/// only the first filter's types as selectable, which greyed out .lxo (or
/// the interchange formats) although choosing them worked. Upper-case
/// spellings are listed for platforms that match case-sensitively.
fn readable(scene: bool) -> Vec<String> {
    let mut list: Vec<String> = vec!["lxo".into()];
    if scene {
        list.extend(["opscene".into(), "lxp".into()]);
    }
    // Built-in types, then those of kits that are on (KIT-1).
    list.extend(
        operandi_core::interchange::import_extensions()
            .into_iter()
            .map(|(ext, _)| ext),
    );
    list.iter()
        .flat_map(|e| [e.to_string(), e.to_ascii_uppercase()])
        .collect()
}

/// What Load Image… on an environment offers.
pub(crate) const ENVIRONMENT_IMAGE_EXTENSIONS: &[&str] =
    &["hdr", "exr", "png", "jpg", "jpeg", "tif", "tiff"];

/// A panel's answer, still to come.
type Answer = std::pin::Pin<Box<dyn std::future::Future<Output = Option<PathBuf>>>>;

/// A save panel with `name` suggested, or with no name an open panel.
fn save_or_pick(d: rfd::AsyncFileDialog, name: Option<String>) -> Answer {
    let path = |h: Option<rfd::FileHandle>| h.map(|h| h.path().to_path_buf());
    match name {
        Some(name) => {
            let f = d.set_file_name(name).save_file();
            Box::pin(async move { path(f.await) })
        }
        None => {
            let f = d.pick_file();
            Box::pin(async move { path(f.await) })
        }
    }
}

/// Show the native panel for `request` without blocking.
pub(crate) fn start(request: Choose, purpose: Purpose) -> Pending {
    let future = match request {
        Choose::KitFile {
            folder,
            name,
            title,
            extensions,
            save,
            pick_folder,
        } => kit_file_panel(folder, name, title, &extensions, save, pick_folder),
        Choose::MddFile {
            folder,
            title,
            name,
        } => save_or_pick(
            rfd::AsyncFileDialog::new()
                .set_title(title)
                .set_directory(folder)
                .add_filter("LightWave MDD cache", &["mdd", "MDD"]),
            name,
        ),
        request => scene_panel(request, &purpose),
    };
    Pending { purpose, future }
}

/// The panel for a kit panel's file value.
fn kit_file_panel(
    folder: PathBuf,
    name: String,
    title: String,
    extensions: &[String],
    save: bool,
    pick_folder: bool,
) -> Answer {
    let path = |h: Option<rfd::FileHandle>| h.map(|h| h.path().to_path_buf());
    let mut d = rfd::AsyncFileDialog::new()
        .set_title(title)
        .set_directory(folder);
    if pick_folder {
        let f = d.set_can_create_directories(true).pick_folder();
        return Box::pin(async move { path(f.await) });
    }
    if !extensions.is_empty() {
        let types: Vec<String> = extensions
            .iter()
            .flat_map(|e| [e.to_ascii_lowercase(), e.to_ascii_uppercase()])
            .collect();
        d = d.add_filter(extensions.join(", ").to_ascii_uppercase(), &types);
    }
    save_or_pick(d, save.then_some(name))
}

/// The panel for scenes, models and the files items read; anything else
/// goes on to `asset_panel`.
fn scene_panel(request: Choose, purpose: &Purpose) -> Answer {
    use rfd::AsyncFileDialog as D;
    let path = |h: Option<rfd::FileHandle>| h.map(|h| h.path().to_path_buf());
    match request {
        Choose::Open { folder } => save_or_pick(
            D::new()
                .set_title("Open Scene")
                .set_directory(folder)
                .add_filter("Scenes and models", &readable(true)),
            None,
        ),
        Choose::Import { folder } => {
            let f = D::new()
                .set_title("Import")
                .set_directory(folder)
                .add_filter(
                    "Modo LXO, OBJ, STL, glTF, GLB or VideoScape GEO",
                    &readable(false),
                )
                .pick_file();
            Box::pin(async move { path(f.await) })
        }
        Choose::Save { folder, name } => {
            let f = D::new()
                .set_title("Save Scene As")
                .set_directory(folder)
                .set_file_name(name)
                .add_filter("Operandi scene", &["opscene"])
                .save_file();
            Box::pin(async move { path(f.await) })
        }
        Choose::Export {
            folder,
            name,
            format,
        } => {
            let f = D::new()
                .set_title(format!("Export {}", format.label()))
                .set_directory(folder)
                .set_file_name(name)
                .add_filter(format.label(), &[format.extension()])
                .save_file();
            Box::pin(async move { path(f.await) })
        }
        Choose::Image { folder } => {
            let (title, filter, types) = image_panel_options(purpose);
            save_or_pick(
                D::new()
                    .set_title(title)
                    .set_directory(folder)
                    .add_filter(filter, &types),
                None,
            )
        }
        Choose::EnvironmentImage { folder } => {
            let types: Vec<String> = ENVIRONMENT_IMAGE_EXTENSIONS
                .iter()
                .flat_map(|e| [e.to_string(), e.to_ascii_uppercase()])
                .collect();
            save_or_pick(
                D::new()
                    .set_title("Load Environment Image")
                    .set_directory(folder)
                    .add_filter("HDR, OpenEXR, PNG, JPEG or TIFF picture", &types),
                None,
            )
        }
        Choose::VolumeFile { folder } => save_or_pick(
            D::new()
                .set_title("Choose VDB File")
                .set_directory(folder)
                .add_filter("OpenVDB volume", &["vdb", "VDB"]),
            None,
        ),
        Choose::SplatFile { folder } => save_or_pick(
            D::new()
                .set_title("Choose Gaussian Splat File")
                .set_directory(folder)
                .add_filter("3D Gaussian Splatting PLY", &["ply", "PLY"]),
            None,
        ),
        Choose::SaveSplats { folder, name } => {
            let f = D::new()
                .set_title("Bake Cleanup to PLY")
                .set_directory(folder)
                .set_file_name(name)
                .add_filter("3D Gaussian Splatting PLY", &["ply"])
                .save_file();
            Box::pin(async move { path(f.await) })
        }
        Choose::Photometry { folder } => save_or_pick(
            D::new()
                .set_title("Load Photometry File")
                .set_directory(folder)
                .add_filter("IES photometry", &["ies", "IES"]),
            None,
        ),
        Choose::PieFile { folder, name } => {
            let types = [crate::pie_forms::EXTENSION, "json"];
            let title = if name.is_some() {
                "Export Pie"
            } else {
                "Import Pie"
            };
            let d = D::new()
                .set_title(title)
                .set_directory(folder)
                .add_filter("Operandi pie", &types);
            save_or_pick(d, name)
        }
        Choose::IconFile { folder } => {
            let types: Vec<String> = ["png", "jpg", "jpeg", "svg"]
                .iter()
                .flat_map(|e| [e.to_string(), e.to_ascii_uppercase()])
                .collect();
            save_or_pick(
                D::new()
                    .set_title("Choose Icon")
                    .set_directory(folder)
                    .add_filter("PNG, JPEG or SVG picture", &types),
                None,
            )
        }
        other => asset_panel(other),
    }
}

fn image_panel_options(purpose: &Purpose) -> (&'static str, &'static str, Vec<String>) {
    // Use the same picture formats as the Render window and name the
    // operation in the title (UIC-81).
    let supported = crate::image_viewer::LOAD_EXTENSIONS;
    let (title, filter, extensions): (_, _, &[&str]) = match purpose {
        Purpose::ShaderImage(_) => ("Load Image Map", "Pictures", supported),
        Purpose::BackdropImage(_) => ("Load Backdrop Image", "Pictures", supported),
        _ => (
            "Load Backdrop Image",
            "PNG or JPEG picture",
            &["png", "jpg", "jpeg"],
        ),
    };
    let types = extensions
        .iter()
        .flat_map(|e| [e.to_string(), e.to_ascii_uppercase()])
        .collect();
    (title, filter, types)
}

/// The panel for rigs, scripts, kits, node graphs, colour schemes,
/// renders and presets to save; anything else goes on to `material_panel`.
fn asset_panel(request: Choose) -> Answer {
    use rfd::AsyncFileDialog as D;
    let path = |h: Option<rfd::FileHandle>| h.map(|h| h.path().to_path_buf());
    match request {
        Choose::RigFile {
            folder,
            title,
            name,
            filter,
            extensions,
        } => {
            let d = D::new()
                .set_title(title)
                .set_directory(folder)
                .add_filter(filter, extensions);
            save_or_pick(d, name)
        }
        Choose::KeyMapFile { folder, name } => {
            let d = D::new().set_directory(folder);
            let d = if name.is_some() {
                d.set_title("Export Key Map")
                    .add_filter("Key maps", &["json"])
            } else {
                d.set_title("Import Key Map")
                    .add_filter("Key maps", &["json", "cfg", "xml", "CFG", "XML"])
            };
            save_or_pick(d, name)
        }
        Choose::Script { folder } => save_or_pick(
            D::new()
                .set_title("Run Script")
                .set_directory(folder)
                .add_filter("Python scripts", &["py", "PY"]),
            None,
        ),
        Choose::KitPackage { folder } => save_or_pick(
            D::new()
                .set_title("Install Kit")
                .set_directory(folder)
                .add_filter("Kit packages", &["opkit", "OPKIT", "zip", "ZIP"]),
            None,
        ),
        Choose::NodeGraph { folder } => save_or_pick(
            D::new()
                .set_title("Import Node Material")
                .set_directory(folder)
                .add_filter("Node graphs", &["json", "JSON"]),
            None,
        ),
        Choose::LoadColorScheme { folder } => save_or_pick(
            D::new()
                .set_title("Import Color Scheme")
                .set_directory(folder)
                .add_filter("Color schemes", &["json", "JSON"]),
            None,
        ),
        Choose::SaveColorScheme { folder, name } => {
            let f = D::new()
                .set_title("Export Color Scheme")
                .set_directory(folder)
                .set_file_name(name)
                .add_filter("Color schemes", &["json"])
                .save_file();
            Box::pin(async move { path(f.await) })
        }
        Choose::RenderImage { folder, name } => {
            let f = D::new()
                .set_title("Save Image")
                .set_directory(folder)
                .set_file_name(name)
                .add_filter("PNG", &["png"])
                .add_filter("JPEG", &["jpg", "jpeg"])
                .save_file();
            Box::pin(async move { path(f.await) })
        }
        Choose::ViewerSave {
            folder,
            name,
            format,
        } => {
            let f = D::new()
                .set_title("Save Image")
                .set_directory(folder)
                .set_file_name(name)
                .add_filter(format.label(), &[format.extension()])
                .save_file();
            Box::pin(async move { path(f.await) })
        }
        Choose::ViewerLoad { folder } => {
            let types: Vec<String> = crate::image_viewer::LOAD_EXTENSIONS
                .iter()
                .flat_map(|e| [e.to_string(), e.to_ascii_uppercase()])
                .collect();
            save_or_pick(
                D::new()
                    .set_title("Load Image")
                    .set_directory(folder)
                    .add_filter("Pictures (PNG, JPEG, TIFF, OpenEXR, HDR, TGA, BMP)", &types),
                None,
            )
        }
        Choose::SavePreset {
            folder,
            name,
            title,
        } => {
            let f = D::new()
                .set_title(title)
                .set_directory(folder)
                .set_file_name(name)
                .add_filter(
                    "Operandi preset",
                    &[operandi_core::preset::PRESET_EXTENSION],
                )
                .save_file();
            Box::pin(async move { path(f.await) })
        }
        Choose::SaveEnvironmentPreset { folder, name } => {
            let f = D::new()
                .set_title("Save Environment Preset")
                .set_directory(folder)
                .set_file_name(name)
                .add_filter(
                    "Operandi environment preset",
                    &[operandi_core::preset::ENVIRONMENT_PRESET_EXTENSION],
                )
                .save_file();
            Box::pin(async move { path(f.await) })
        }
        other => material_panel(other),
    }
}

/// The panel for presets to load, materials, baked and painted images,
/// UV layouts and folders.
fn material_panel(request: Choose) -> Answer {
    use rfd::AsyncFileDialog as D;
    let path = |h: Option<rfd::FileHandle>| h.map(|h| h.path().to_path_buf());
    match request {
        Choose::LoadPreset { folder } => {
            let ext = operandi_core::preset::PRESET_EXTENSION;
            let env = operandi_core::preset::ENVIRONMENT_PRESET_EXTENSION;
            let f = D::new()
                .set_title("Load Preset")
                .set_directory(folder)
                .add_filter(
                    "Operandi preset",
                    &[
                        ext,
                        &ext.to_ascii_uppercase(),
                        env,
                        &env.to_ascii_uppercase(),
                    ],
                )
                .pick_file();
            Box::pin(async move { path(f.await) })
        }
        Choose::MaterialX { folder } => save_or_pick(
            D::new()
                .set_title("Import MaterialX")
                .set_directory(folder)
                .add_filter("MaterialX", &["mtlx", "MTLX"]),
            None,
        ),
        Choose::SaveMaterialX { folder, name } => {
            let f = D::new()
                .set_title("Export Material as MaterialX")
                .set_directory(folder)
                .set_file_name(name)
                .add_filter("MaterialX", &["mtlx"])
                .save_file();
            Box::pin(async move { path(f.await) })
        }
        Choose::SaveImage {
            folder,
            name,
            title,
        } => {
            let f = D::new()
                .set_title(title)
                .set_directory(folder)
                .set_file_name(name)
                .add_filter("PNG", &["png"])
                .save_file();
            Box::pin(async move { path(f.await) })
        }
        Choose::SaveUvLayout { folder, name, eps } => {
            let (label, ext) = if eps { ("EPS", "eps") } else { ("SVG", "svg") };
            let f = D::new()
                .set_title(format!("Export UVs to {label}"))
                .set_directory(folder)
                .set_file_name(name)
                .add_filter(label, &[ext])
                .save_file();
            Box::pin(async move { path(f.await) })
        }
        Choose::LoadTexture { folder } => save_or_pick(
            D::new()
                .set_title("Pad Texture to UVs")
                .set_directory(folder)
                .add_filter("PNG picture", &["png", "PNG"]),
            None,
        ),
        Choose::SavePaintImage { folder, name } => {
            use operandi_core::paint::pixels::FileType;
            // The suggested name's type first: macOS offers the first
            // filter's types.
            let first = FileType::of(Path::new(&name)).unwrap_or(FileType::Png);
            let mut d = D::new()
                .set_title("Save Image")
                .set_directory(folder)
                .set_file_name(&name)
                .add_filter(first.label(), &[first.extension()]);
            for t in FileType::ALL.into_iter().filter(|t| *t != first) {
                d = d.add_filter(t.label(), &[t.extension()]);
            }
            let f = d.save_file();
            Box::pin(async move { path(f.await) })
        }
        Choose::Folder { folder, title } => {
            let f = D::new()
                .set_title(title)
                .set_directory(folder)
                .set_can_create_directories(true)
                .pick_folder();
            Box::pin(async move { path(f.await) })
        }
        // scene_panel and asset_panel answered the rest: never reached,
        // but a cancelled panel is a safe answer.
        _ => Box::pin(async { None }),
    }
}

/// Split a suggested path into the folder to start in and the file name.
/// A path ending in a separator (or naming an existing folder) is a folder.
pub(crate) fn split(suggested: &str) -> (PathBuf, String) {
    let path = Path::new(suggested);
    if suggested.ends_with('/') || path.is_dir() {
        return (path.to_path_buf(), String::new());
    }
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let folder = path.parent().map(Path::to_path_buf).unwrap_or_default();
    (folder, name)
}

impl crate::Operandi {
    /// Ask for a path. Returns false when there is no panel (the caller shows
    /// its typed-path dialog instead). The answer arrives through `chosen`,
    /// now for a stand-in, or from `poll_choice` for the native sheet.
    pub(crate) fn choose(&mut self, request: Choose, purpose: Purpose) -> bool {
        #[cfg(test)]
        if let Some(answer) = &self.held_panel {
            if self.choosing.is_none() {
                self.choosing = Some(Pending::held(purpose, answer.clone()));
            }
            return true;
        }
        if self.native_panels {
            if self.choosing.is_none() {
                self.choosing = Some(start(request, purpose));
            }
            return true;
        }
        let Some(choose) = self.chooser else {
            return false;
        };
        match choose(request) {
            Some(path) => self.chosen(purpose, path),
            None => self.choice_cancelled(purpose),
        }
        true
    }

    /// Called every frame: finish a native panel once it closes.
    pub(crate) fn poll_choice(&mut self, ctx: &eframe::egui::Context) {
        let Some(pending) = &mut self.choosing else {
            return;
        };
        match pending.poll() {
            None => ctx.request_repaint_after(std::time::Duration::from_millis(100)),
            Some(answer) => {
                let purpose = self.choosing.take().expect("answered panel").purpose;
                match answer {
                    Some(path) => self.chosen(purpose, path),
                    // The panel was answered but handed over no file (our
                    // rfd patch, vendor/rfd/OPERANDI-PATCH.md).
                    None if rfd::operandi::take_unreadable_choice() => {
                        self.choice_unreadable(purpose)
                    }
                    None => self.choice_cancelled(purpose),
                }
                ctx.request_repaint();
            }
        }
    }

    /// A panel closed with Cancel. Most purposes just drop the request.
    fn choice_cancelled(&mut self, purpose: Purpose) {
        if let Purpose::PaintImage(..) = purpose {
            self.cancel_image_saves();
        }
        let _ = purpose;
    }

    /// The panel was answered with a file macOS couldn't hand over: an
    /// online-only Dropbox or iCloud Drive file it failed to download
    /// (2026-11-29; this used to crash the app). Nothing happens, as for
    /// Cancel, and a dialog says why.
    fn choice_unreadable(&mut self, purpose: Purpose) {
        self.choice_cancelled(purpose);
        self.status = "The file panel didn't hand over the chosen file".into();
        self.report_file_error(
            "Couldn't Use the Chosen File",
            "macOS didn't hand over the file you chose, so nothing was opened \
             or saved.\n\nIf it's an online-only file in Dropbox or iCloud \
             Drive, download it first (in Finder: right-click it and choose \
             Make Available Offline), then choose it again."
                .into(),
        );
    }

    /// Open and Import refuse a file of 0 bytes with a dialog that says
    /// why. That's what an online-only Dropbox file is on disk until it's
    /// downloaded (Leo, 2026-11-29), and there is nothing in it to open.
    pub(crate) fn refuse_empty_file(&mut self, verb: &str, path: &Path) -> bool {
        let empty = std::fs::metadata(path).is_ok_and(|m| m.is_file() && m.len() == 0);
        if !empty {
            return false;
        }
        self.status = format!("{verb} {}: the file is empty", path.display());
        self.report_file_error(
            verb,
            format!(
                "Couldn't {} {}: the file is empty (0 bytes).\n\nIf it's an \
                 online-only file in Dropbox or iCloud Drive, download it first \
                 (in Finder: right-click it and choose Make Available Offline), \
                 then try again.",
                verb.to_lowercase(),
                path.display()
            ),
        );
        true
    }

    fn chosen(&mut self, purpose: Purpose, path: PathBuf) {
        use crate::project_files::{REFERENCES, SOURCE_IMAGES};
        match purpose {
            Purpose::AnimFolder => self.anim_dialog_folder(&path),
            Purpose::SaveAs => {
                if self.save(path)
                    && let Some(action) = self.pending.take()
                {
                    self.do_file(action);
                }
            }
            Purpose::Open => self.open(path),
            Purpose::Import => {
                self.import_from_menu(&path, crate::import_into::ImportKinds::default(), None);
            }
            Purpose::AddReference => self.add_reference(&path, None),
            Purpose::Mdd(request) => self.mdd_file_chosen(request, path),
            Purpose::Export(format) => {
                self.export_to(path, format);
            }
            Purpose::ExportOverrides { full } => self.export_overrides_to(&path, full),
            Purpose::SetProject => match operandi_core::Project::open(&path) {
                Ok(project) => self.set_project(project),
                Err(error) => self.status = error,
            },
            Purpose::ProjectFolder => self.project_dialog_folder(&path),
            Purpose::BackupDirectory => self.set_backup_dir(path),
            // Files the scene will refer to are first copied into the
            // active project (project_files.rs).
            Purpose::FalloffImage => self.falloff_image_chosen(path),
            Purpose::BackdropImage(item) => {
                let path = self.adopt_file(REFERENCES, &path);
                self.backdrop_image_chosen(item, path)
            }
            Purpose::CameraBackground(item) => {
                let path = self.adopt_file(REFERENCES, &path);
                self.camera_background_chosen(item, path)
            }
            Purpose::ShaderImage(node) => {
                let path = self.adopt_file(SOURCE_IMAGES, &path);
                self.shader_image_chosen(node, path)
            }
            Purpose::EnvironmentImage(item) => {
                let path = self.adopt_file(SOURCE_IMAGES, &path);
                self.environment_image_chosen(Some(item), &path);
            }
            // Not copied into the project: caches are often gigabytes.
            Purpose::VolumeFile(item) => self.volume_file_chosen(item, path),
            Purpose::SmokeExport(item) => self.smoke_export_chosen(item, path),
            // Not copied either: captures are often gigabytes.
            Purpose::SplatFile(item) => self.splat_file_chosen(item, path),
            Purpose::BakeSplats(item) => self.bake_splats_to(item, path),
            Purpose::BakeSplatSequence(item) => self.bake_splat_sequence_to(item, path),
            Purpose::PreviewImage => self.preview_save_to(path),
            Purpose::ViewerSave(d) => self.viewer_save_to(&path, d),
            Purpose::ViewerLoad => self.viewer_load(&path),
            Purpose::RecentFramesFolder => self.set_recent_frames_folder(Some(path)),
            Purpose::KitLibraryFolder(i) => self.kit_library_folder_chosen(i, path),
            Purpose::KitPanelFile => self.kit_panel_file_chosen(&path),
            Purpose::ImportColorScheme => self.import_color_scheme(&path),
            Purpose::ExportColorScheme => self.export_color_scheme(path),
            Purpose::Photometry(item) => {
                let path = self.adopt_file(SOURCE_IMAGES, &path);
                self.photometry_chosen(item, path)
            }
            Purpose::LightLayerImage(item) => {
                let path = self.adopt_file(SOURCE_IMAGES, &path);
                self.light_layer_chosen(item, path)
            }
            Purpose::MatcapImage => {
                self.display.settings.drawing.matcap = crate::matcap::Choice::custom(&path)
            }
            Purpose::DefaultScene => self.set_default_scene(path),
            Purpose::SavePreset(source, mtlx) => self.save_preset_to(path, source, mtlx),
            Purpose::SaveEnvironmentPreset(options) => {
                self.save_environment_preset_to(path, options);
            }
            Purpose::LoadPreset(group) => self.load_preset_from(path, group, true),
            Purpose::ImportNodeGraph(selected) => self.import_node_graph_from(&path, selected),
            Purpose::RunScript => self.python_run_file(&path),
            Purpose::InstallKit => self.ask_install_kit(&path),
            Purpose::ExportPie => self.export_pie_chosen(path),
            Purpose::ImportPie => self.import_pie_chosen(path),
            Purpose::KeyMapFile(save) => self.key_map_file_chosen(save, &path),
            Purpose::FormIcon => self.form_icon_chosen(path),
            Purpose::ImportMaterialX(beside) => self.import_materialx_from(&path, beside),
            Purpose::ExportMaterialX(node) => self.export_materialx_to(path, node),
            Purpose::PresetBrowserRoot => {
                self.status = self.preset_browser.add_root(path, None);
            }
            Purpose::WorkbenchIcon => self.workbench_icon_chosen(&path),
            Purpose::BakeTo => self.bake_to(&path),
            Purpose::RigFile(line) => self.rig_file_chosen(line, &path),
            Purpose::PadTexture => self.pad_texture(&path),
            Purpose::PaintImage(tab, image) => self.paint_image_chosen(tab, image, path),
            Purpose::UvLayout(eps) => self.export_uv_layout(&path, eps),
            Purpose::PresetBrowserThumbnail => {
                if let Some(target) = self.preset_browser.thumb_target.take() {
                    match crate::image_decode::open(&path) {
                        Ok(picture) => self.set_entry_thumbnail(&target, picture),
                        Err(e) => self.status = format!("Can't read {}: {e}", path.display()),
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn image_map_and_backdrop_pickers_offer_supported_formats() {
        for (purpose, expected_title) in [
            (Purpose::ShaderImage(1), "Load Image Map"),
            (Purpose::BackdropImage(1), "Load Backdrop Image"),
        ] {
            let (title, _, extensions) = image_panel_options(&purpose);
            for ext in [
                "png", "jpg", "jpeg", "tif", "tiff", "exr", "hdr", "tga", "bmp",
            ] {
                assert!(extensions.iter().any(|e| e == ext), "{purpose:?}: {ext}");
                assert!(extensions.contains(&ext.to_ascii_uppercase()));
            }
            assert_eq!(title, expected_title);
        }

        let mut app = crate::Operandi::empty();
        app.shading_add(operandi_core::shader_tree::NewLayer::ImageMap);
        let layer = app.shading.selected[0];
        app.camera.view = crate::camera::View::Front;
        app.create_backdrop();
        let backdrop = app.editor.scene.selection.item.unwrap();
        let view = eframe::egui::Rect::from_min_size(
            eframe::egui::Pos2::ZERO,
            eframe::egui::vec2(800.0, 600.0),
        );

        use image::{DynamicImage, ImageBuffer, Rgba};
        for (name, pixels) in [
            (
                "8-bit.tif",
                DynamicImage::ImageRgba8(ImageBuffer::from_pixel(2, 2, Rgba([255, 0, 0, 255]))),
            ),
            (
                "16-bit.tiff",
                DynamicImage::ImageRgba16(ImageBuffer::from_pixel(
                    2,
                    2,
                    Rgba([0, u16::MAX, 0, u16::MAX]),
                )),
            ),
            (
                "float.exr",
                DynamicImage::ImageRgba32F(ImageBuffer::from_pixel(
                    2,
                    2,
                    Rgba([0.0, 0.0, 1.0, 1.0]),
                )),
            ),
        ] {
            let path = app.environment.paths().data_root().join(name);
            pixels.save(&path).unwrap();
            app.chosen(Purpose::ShaderImage(layer), path.clone());
            let scene = &app.editor.scene;
            let clip = scene
                .image(scene.shader_tree.layer_image(layer).unwrap())
                .unwrap();
            assert_eq!(Path::new(&clip.path), path.as_path(), "{name}");
            let texture = crate::gpu_scene::load_image(Path::new(&clip.path));
            assert_eq!(texture.rgba, pixels.to_rgba8().into_raw(), "{name}");

            app.chosen(Purpose::BackdropImage(backdrop), path);
            let (frame, placeholders) = app.backdrop_frame(view);
            assert!(placeholders.is_empty(), "{name}");
            assert_eq!(frame.items.len(), 1, "{name}");
            assert_eq!(frame.items[0].pixels.rgba, texture.rgba, "{name}");
        }
    }

    #[test]
    fn a_backdrop_chosen_outside_the_project_uses_a_copy_and_undo_keeps_it() {
        use operandi_core::Command;
        let base =
            std::env::temp_dir().join(format!("operandi-chooser-adopt-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let picture = base.join("Desktop/ref.png");
        std::fs::create_dir_all(picture.parent().unwrap()).unwrap();
        image::RgbaImage::new(4, 2).save(&picture).unwrap();
        let root = base.join("Proj");
        let mut a = crate::Operandi::empty();
        a.project = Some(operandi_core::Project::create(&root, "Proj").unwrap());
        a.create_backdrop();
        let item = a.editor.scene.selection.item.unwrap();
        let before = a.editor.scene.images.len();
        a.chosen(Purpose::BackdropImage(item), picture.clone());
        let copy = root.join("references").join("ref.png");
        assert!(copy.is_file() && picture.is_file());
        assert!(
            a.editor
                .scene
                .images
                .iter()
                .any(|i| i.path == copy.to_string_lossy())
        );
        // Undo takes back the scene change only; the copy stays.
        a.run(Command::Undo);
        assert_eq!(a.editor.scene.images.len(), before);
        assert!(copy.is_file());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn split_separates_folder_and_name() {
        assert_eq!(
            split("/p/scenes/Untitled.opscene"),
            (PathBuf::from("/p/scenes"), "Untitled.opscene".into())
        );
        assert_eq!(
            split("/p/scenes/"),
            (PathBuf::from("/p/scenes/"), String::new())
        );
    }

    #[test]
    fn split_handles_relative_empty_and_hidden_names() {
        assert_eq!(split(""), (PathBuf::new(), String::new()));
        assert_eq!(
            split("scene.opscene"),
            (PathBuf::new(), "scene.opscene".into())
        );
        assert_eq!(
            split("scenes/.draft"),
            (PathBuf::from("scenes"), ".draft".into())
        );
        assert_eq!(
            split("scenes/new/"),
            (PathBuf::from("scenes/new/"), String::new())
        );
    }

    #[test]
    fn split_distinguishes_existing_folders_from_files() {
        let base = std::env::temp_dir().join(format!(
            "operandi-file-chooser-split-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&base).unwrap();
        let file = base.join("scene.opscene");
        std::fs::write(&file, b"").unwrap();
        assert_eq!(split(base.to_str().unwrap()), (base.clone(), String::new()));
        assert_eq!(
            split(file.to_str().unwrap()),
            (base.clone(), "scene.opscene".into())
        );
        std::fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn readable_filters_include_both_cases_and_scene_only_for_open() {
        let imports = readable(false);
        let open = readable(true);
        assert_eq!(&imports[..2], ["lxo", "LXO"]);
        assert_eq!(
            &open[..6],
            ["lxo", "LXO", "opscene", "OPSCENE", "lxp", "LXP"]
        );
        assert_eq!(&open[6..], &imports[2..]);
        // Built-in types first; a kit's (kit_commands_tests) may follow.
        assert!(imports.len() >= 2 + 2 * operandi_core::interchange::IMPORT_EXTENSIONS.len());
        for (pair, extension) in imports[2..]
            .as_chunks::<2>()
            .0
            .iter()
            .zip(operandi_core::interchange::IMPORT_EXTENSIONS)
        {
            assert_eq!(
                pair.as_slice(),
                [extension, &extension.to_ascii_uppercase()]
            );
        }
        assert!(
            !imports
                .iter()
                .any(|extension| extension.eq_ignore_ascii_case("opscene"))
        );
    }

    /// Leo (2026-11-29): choosing an online-only Dropbox file crashed the
    /// app. A panel answered without a file now changes nothing and says
    /// why instead.
    #[test]
    fn a_panel_answer_without_a_file_explains_itself_and_changes_nothing() {
        let mut a = crate::Operandi::empty();
        let before = a.editor.scene.clone();
        a.choice_unreadable(Purpose::Open);
        let error = a.file_error.as_ref().expect("a dialog explains it");
        assert!(error.1.contains("Dropbox"), "{}", error.1);
        assert!(a.path.is_none());
        assert_eq!(a.editor.scene, before);
        // No panel has failed here, so the flag is clear.
        assert!(!rfd::operandi::take_unreadable_choice());
    }

    /// Leo (2026-11-29): an online-only Dropbox file is 0 bytes on disk.
    /// Opening or importing one says so and leaves the scene alone.
    #[test]
    fn opening_or_importing_an_empty_file_says_why() {
        let dir = std::env::temp_dir().join(format!("operandi-empty-open-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for name in ["empty.opscene", "empty.lxo", "empty.obj"] {
            let path = dir.join(name);
            std::fs::write(&path, b"").unwrap();
            let mut a = crate::Operandi::empty();
            let before = a.editor.scene.clone();
            a.open(path.clone());
            let error = a.file_error.take().expect("Open explains it");
            assert!(error.1.contains("empty (0 bytes)"), "{name}: {}", error.1);
            assert!(a.import_job.is_none() && a.path.is_none(), "{name}");
            assert!(!a.import_into_current(&path, Default::default(), None));
            assert!(a.file_error.is_some(), "{name}: Import explains it");
            assert_eq!(a.editor.scene, before, "{name}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn pending_poll_distinguishes_waiting_cancel_and_selected_path() {
        let mut waiting = Pending {
            purpose: Purpose::Open,
            future: Box::pin(std::future::pending()),
        };
        assert_eq!(waiting.poll(), None);
        let mut cancelled = Pending {
            purpose: Purpose::Open,
            future: Box::pin(std::future::ready(None)),
        };
        assert_eq!(cancelled.poll(), Some(None));
        let path = PathBuf::from("scene.opscene");
        let mut selected = Pending {
            purpose: Purpose::Open,
            future: Box::pin(std::future::ready(Some(path.clone()))),
        };
        assert_eq!(selected.poll(), Some(Some(path)));
    }
}
