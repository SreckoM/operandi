//! Bake one current Shader Tree input for one mesh material. The saved
//! source network remains inert. Publication never replaces a file.
use crate::bake::padding::DilationMap;
use crate::shader_eval::{Context, Expr, Input, Principled, ShadingPoint};
use crate::{Mesh, Result, Scene};
use std::collections::BTreeMap;
use std::path::Path;

mod graph;
pub(in crate::interchange) use graph::check_inputs;
mod images;
mod raster;

/// Base colour is sRGB. Scalar inputs and the normal map carry linear data.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum Channel {
    BaseColor,
    Roughness,
    Metallic,
    Opacity,
    /// Encoded tangent-space RGB before bump or geometry shading.
    NormalMap,
}

impl Channel {
    fn expression(self, material: Principled, report: &mut Report) -> Result<Expr> {
        let key = match self {
            Self::BaseColor => Input::BaseColor,
            Self::Roughness => Input::Roughness,
            Self::Metallic => Input::Metallic,
            Self::Opacity => Input::Alpha,
            Self::NormalMap => {
                if material.bump.is_some() {
                    report.note("The normal map excludes the separate bump height");
                }
                // Keep encoded RGB intact, including the strength already
                // folded over the flat normal by the Shader Tree (UIC-244).
                return material
                    .normal_map
                    .ok_or_else(|| "This material has no active tangent-space normal map".into());
            }
        };
        material
            .inputs
            .into_iter()
            .find(|(input, _)| *input == key)
            .map(|(_, expr)| expr)
            .ok_or_else(|| "The shader has no requested input".into())
    }

    fn rgb(self) -> bool {
        matches!(self, Self::BaseColor | Self::NormalMap)
    }

    fn stride(self) -> usize {
        if self.rgb() { 6 } else { 2 }
    }
}

/// A single UV tile, at pixel centres, on the mesh's stored geometry.
/// Image reads require an explicit directory and stay beneath it.
pub struct Bake<'a> {
    pub item: u64,
    pub material: &'a str,
    pub uv_map: &'a str,
    pub channel: Channel,
    pub size: [u32; 2],
    pub padding: u32,
    pub image_root: Option<&'a Path>,
    pub output: &'a Path,
}

/// Checkpoints for cooperative cancellation. Sample can occur many times.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    Prepare,
    Sample,
    Pad,
    Encode,
    Publish,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Report {
    /// Unique covered texels before padding.
    pub covered: usize,
    /// Covered texels clipped to the output range.
    pub clipped: usize,
    pub images: usize,
    pub notes: Vec<String>,
}

type Progress<'a> = &'a mut dyn FnMut(Stage) -> bool;

fn proceed(progress: Progress<'_>, stage: Stage) -> Result<()> {
    if progress(stage) {
        Ok(())
    } else {
        Err("Material bake cancelled".into())
    }
}

impl Bake<'_> {
    fn check(&self) -> Result<()> {
        check_destination(self.output, "png")?;
        // Leave room for the coverage and optional dilation buffers.
        if self
            .size
            .iter()
            .any(|n| !(1..=operandi_files::MAX_TEXTURE_SIDE).contains(n))
            || self.size[0] * self.size[1] > 4096 * 4096
        {
            return Err("Material bake needs positive dimensions up to 16,777,216 pixels".into());
        }
        if self.padding > *self.size.iter().max().unwrap() {
            return Err("Padding exceeds the bake dimensions".into());
        }
        if self.uv_map.is_empty() {
            return Err("Choose a named UV map".into());
        }
        Ok(())
    }

    fn publish(&self, data: &[u8], progress: Progress<'_>) -> Result<()> {
        let [width, height] = self.size;
        write_new(self.output, progress, |file, progress| {
            use std::io::Write;
            let mut png = png::Encoder::new(file, width, height);
            if self.channel.rgb() {
                png.set_color(png::ColorType::Rgb);
            } else {
                png.set_color(png::ColorType::Grayscale);
            }
            if self.channel == Channel::BaseColor {
                png.set_source_srgb(png::SrgbRenderingIntent::RelativeColorimetric);
            } else {
                png.set_source_gamma(png::ScaledFloat::new(1.));
            }
            png.set_depth(png::BitDepth::Sixteen);
            let mut writer = png.write_header().map_err(|e| e.to_string())?;
            let mut stream = writer.stream_writer().map_err(|e| e.to_string())?;
            for row in data.chunks_exact(width as usize * self.channel.stride()) {
                proceed(progress, Stage::Encode)?;
                stream.write_all(row).map_err(|e| e.to_string())?;
            }
            stream.finish().map_err(|e| e.to_string())?;
            writer.finish().map_err(|e| e.to_string())
        })
    }
}

fn check_destination(output: &Path, extension: &str) -> Result<()> {
    super::refuse_scene_file(output)?;
    if !output.is_absolute()
        || !output
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case(extension))
        || output
            .file_name()
            .is_none_or(|s| s.to_string_lossy().contains(':'))
    {
        return Err(format!(
            "Choose an absolute path to a new .{extension} file"
        ));
    }
    if !matches!(std::fs::symlink_metadata(output), Err(e) if e.kind() == std::io::ErrorKind::NotFound)
    {
        return Err("Material destination exists or cannot be checked".into());
    }
    Ok(())
}

fn write_new(
    output: &Path,
    progress: Progress<'_>,
    write: impl FnOnce(&mut std::fs::File, Progress<'_>) -> Result<()>,
) -> Result<()> {
    use std::io::Write;
    let parent = output.parent().ok_or("No output folder")?;
    let mut temp = tempfile::NamedTempFile::new_in(parent).map_err(|e| e.to_string())?;
    write(temp.as_file_mut(), progress)?;
    temp.flush()
        .and_then(|_| temp.as_file().sync_all())
        .map_err(|e| e.to_string())?;
    proceed(progress, Stage::Publish)?;
    // The earlier path check is only a courtesy. Enforce no replacement
    // at publication even if another writer has just created the file.
    temp.persist_noclobber(output)
        .map_err(|e| format!("Cannot publish material file: {}", e.error))?;
    operandi_files::sync_folder(output);
    Ok(())
}

/// Write the original archived surface as a new MaterialX file. The
/// caller chooses where to resolve or copy relative picture references.
pub fn write_source(scene: &Scene, material: &str, output: &Path) -> Result<Vec<String>> {
    use std::io::Write;
    check_destination(output, "mtlx")?;
    let (doc, notes) = super::lwo3_source_materialx(scene, material)?;
    let name = crate::materialx::material_names(&doc)
        .into_iter()
        .next()
        .ok_or("No archived material")?;
    let xml = crate::materialx::write::material(&doc, &name);
    write_new(output, &mut |_| true, |file, _| {
        file.write_all(xml.as_bytes()).map_err(|e| e.to_string())
    })?;
    Ok(notes)
}

struct Canvas {
    // None enforces the original single-tile requirement. Even 1001 is
    // explicit when clipping a multi-tile layout.
    tile: Option<glam::DVec2>,
    covered: Vec<bool>,
    data: Vec<u8>,
    report: Report,
    pictures: images::Pictures,
}

/// Bake the editable surface to a new 16-bit PNG. Return false from
/// `progress` to cancel, including at the last pre-publication checkpoint.
/// No scene, shader, archived graph, or source image is modified.
pub fn bake(scene: &Scene, job: &Bake<'_>, progress: Progress<'_>) -> Result<Report> {
    render(scene, job, None, progress)
}

/// Bake only the part of a multi-tile UV layout in one UDIM. Source
/// lookups still see the original UV coordinates. This writes one file
/// and does not resolve UDIM tokens in picture names.
pub fn bake_tile(
    scene: &Scene,
    job: &Bake<'_>,
    udim: u32,
    progress: Progress<'_>,
) -> Result<Report> {
    render(
        scene,
        job,
        Some(crate::uv_edit::udim_corner(udim)?),
        progress,
    )
}

fn render(
    scene: &Scene,
    job: &Bake<'_>,
    tile: Option<glam::DVec2>,
    progress: Progress<'_>,
) -> Result<Report> {
    proceed(progress, Stage::Prepare)?;
    job.check()?;
    let item = scene
        .item(job.item)
        .filter(|i| i.is_mesh())
        .ok_or("Choose a mesh to bake")?;
    if !item.mesh.uv_maps.contains_key(job.uv_map) {
        return Err(format!("No UV map named {}", job.uv_map));
    }
    let [w, h] = job.size;
    let count = (w * h) as usize;
    let mut canvas = Canvas {
        tile,
        covered: vec![false; count],
        data: vec![0; count * job.channel.stride()],
        report: Report::default(),
        pictures: images::Pictures::default(),
    };
    canvas.draw(scene, &item.mesh, job, progress)?;
    if canvas.report.covered == 0 {
        return Err("No texel centres covered by this material and UV map".into());
    }
    if job.padding != 0 {
        proceed(progress, Stage::Pad)?;
        let mut checkpoint = || proceed(progress, Stage::Pad);
        let dilation =
            DilationMap::try_new(&canvas.covered, w, h, Some(job.padding), &mut checkpoint)?;
        dilation.try_apply(&mut canvas.data, job.channel.stride(), checkpoint)?;
    }
    proceed(progress, Stage::Encode)?;
    job.publish(&canvas.data, progress)?;
    Ok(canvas.report)
}

impl Canvas {
    fn draw(
        &mut self,
        scene: &Scene,
        mesh: &Mesh,
        job: &Bake<'_>,
        progress: Progress<'_>,
    ) -> Result<()> {
        let world = scene.world_matrix(job.item)?;
        let normal_matrix = world.inverse().transpose();
        if !normal_matrix.is_finite() {
            return Err("Cannot bake a singular mesh transform".into());
        }
        let tree = scene.shading_tree();
        // The interactive tree can skip a broken Node Material and show
        // the layers underneath. Never publish that as a successful bake.
        tree.validate_node_materials()?;
        let normals = crate::shading::mesh_corner_normals(mesh, &scene.smoothing);
        let ancestors = scene.item_ancestors(job.item);
        let locators = scene.locator_frames(job.item);
        let map = &mesh.uv_maps[job.uv_map];
        let mut channels = BTreeMap::new();
        for (f, face) in mesh.faces.iter().enumerate() {
            if face.material != job.material || mesh.is_polyline(f) {
                continue;
            }
            proceed(progress, Stage::Sample)?;
            let sets: Vec<_> = mesh
                .attributes
                .polygon_sets
                .iter()
                .filter(|(_, members)| members.contains(&(f as u32)))
                .map(|(name, _)| name.as_str())
                .collect();
            let key = (face.part.as_deref(), sets);
            let expr = match channels.entry(key) {
                std::collections::btree_map::Entry::Occupied(e) => e.into_mut(),
                std::collections::btree_map::Entry::Vacant(e) => {
                    let context = Context {
                        item: job.item,
                        material: job.material,
                        ancestors: &ancestors,
                        locators: &locators,
                        part: e.key().0,
                        sets: &e.key().1,
                    };
                    graph::check_inputs(&tree, &context)?;
                    let surface = tree.evaluate(&context);
                    let surface = self.graph_surface(surface, &tree, mesh, world)?;
                    let expr = job
                        .channel
                        .expression(surface.principled(), &mut self.report)?;
                    self.pictures
                        .prepare(&expr, scene, mesh, job, &mut self.report)?;
                    e.insert(expr)
                }
            };
            let uv = map.get(f).ok_or("Missing UV face")?;
            for corners in mesh.surface_triangles(f)? {
                let mut tri = [ShadingPoint::default(); 3];
                for (i, c) in corners.into_iter().enumerate() {
                    let t = uv.get(c).copied().flatten().ok_or("Missing UV corner")?;
                    if !t.is_finite() {
                        return Err("Material bake needs finite UV coordinates".into());
                    }
                    if self.tile.is_none() && (t.min_element() < 0. || t.max_element() > 1.) {
                        return Err("Material bake needs UVs within one 0–1 tile".into());
                    }
                    tri[i] = ShadingPoint {
                        position: world
                            .transform_point3(mesh.vertices[face.vertices[c] as usize])
                            .to_array(),
                        normal: normal_matrix
                            .transform_vector3(normals[f][c])
                            .normalize_or_zero()
                            .to_array(),
                        uv: t.to_array(),
                    };
                }
                self.triangle(job, expr, tri, progress)?;
            }
        }
        Ok(())
    }
}
