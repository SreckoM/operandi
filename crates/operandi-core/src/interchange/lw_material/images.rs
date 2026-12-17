//! Check every dependency before sampling it. The generic CPU evaluator
//! deliberately returns placeholder values for several render-only nodes.
use super::{Bake, Channel, Expr, Mesh, Report, Result, Scene};
use crate::shader_eval::ImageLookup;
use crate::shader_tree::Filtering;
use crate::texture_locator::{Tiling, tile_uv};
use image::{DynamicImage, ImageDecoder, ImageReader, Rgba32FImage};
use std::collections::BTreeMap;
use std::path::{Component, Path};

#[derive(PartialEq)]
pub(super) struct GraphImage {
    pub path: String,
    pub srgb: bool,
    pub named: Option<crate::materialx::import::NamedSample>,
}

#[derive(Default)]
pub(super) struct Pictures {
    decoded: BTreeMap<u64, Rgba32FImage>,
    pub(super) graph: BTreeMap<u64, GraphImage>,
    pixels: u64,
}

impl Pictures {
    pub(super) fn prepare(
        &mut self,
        expr: &Expr,
        scene: &Scene,
        mesh: &Mesh,
        job: &Bake<'_>,
        report: &mut Report,
    ) -> Result<()> {
        let mut stack = vec![expr];
        while let Some(e) = stack.pop() {
            match e {
                Expr::Const(_)
                | Expr::Locator(_)
                | Expr::Normal(_)
                | Expr::DistanceTo(_)
                | Expr::LocatorIncidence(_) => {}
                Expr::MeshUv { map, .. } => {
                    let first = crate::scene_items::vertex_map_order::first_uv_map_name(mesh);
                    if map.as_deref().or(first) != Some(job.uv_map) {
                        return Err("The shader reads a different UV map from the bake".into());
                    }
                }
                Expr::ImageColor(l) | Expr::ImageAlpha(l) => {
                    let graph = self.graph.get(&l.image);
                    if matches!(job.channel, Channel::Roughness | Channel::Metallic)
                        && matches!(e, Expr::ImageColor(_))
                        && graph.is_some_and(|g| g.srgb)
                    {
                        report.note("The graph decodes sRGB before filtering. Image layers using gamma 2.2 can give different transitions");
                    }
                    if let Some(sample) = graph.and_then(|image| image.named.as_ref()) {
                        let map = &sample.map;
                        if map != job.uv_map {
                            return Err(format!(
                                "The graph reads a different UV map ({map}) from the bake"
                            ));
                        }
                        report.note("Baked the named MaterialX UV map and both address modes from the source graph");
                        // This exact placement contains only a named UV
                        // and an optional literal scale. The lowered vector
                        // would incorrectly require the first mesh UV.
                    } else {
                        stack.push(&l.vector);
                    }
                    if !self.decoded.contains_key(&l.image) {
                        let (path, srgb) = if let Some(image) = graph {
                            (image.path.clone(), Some(image.srgb))
                        } else {
                            let image = scene
                                .images
                                .iter()
                                .find(|i| i.id == l.image)
                                .ok_or("Missing scene image for bake")?;
                            (image.path.clone(), None)
                        };
                        let pixels = self.read(job, Path::new(&path), srgb)?;
                        self.decoded.insert(l.image, pixels);
                        report.images += 1;
                    }
                    if l.filtering == Filtering::Bicubic {
                        report.note("Bicubic images approximated with bilinear filtering");
                    }
                }
                Expr::Gamma(of, 2.2)
                    if matches!(
                        job.channel,
                        Channel::BaseColor | Channel::Roughness | Channel::Metallic
                    ) && matches!(of.as_ref(), Expr::ImageColor(_) | Expr::Channel(_, _)) =>
                {
                    report.note("The image layer applies gamma 2.2 after filtering. A profiled sRGB graph can give different transitions");
                    stack.push(of);
                }
                Expr::Planar { of, .. }
                | Expr::Wrap { of, .. }
                | Expr::Probe { of, .. }
                | Expr::Falloff { of, .. }
                | Expr::Hsv { of, .. }
                | Expr::FaceWeight { normal: of, .. }
                | Expr::Ramp { input: of, .. }
                | Expr::Facing(of, _)
                | Expr::Tile(of, _)
                | Expr::Inside(of, _)
                | Expr::BiasGain(of, ..)
                | Expr::Luma(of)
                | Expr::Channel(of, _)
                | Expr::Gamma(of, _) => stack.push(of),
                Expr::Pattern(p) | Expr::CellRandom(p) => stack.push(&p.vector),
                Expr::HsvVary { color, random, .. } => {
                    stack.push(color);
                    stack.push(random);
                }
                Expr::Mix { fac, a, b, .. } => {
                    stack.push(fac);
                    stack.push(a);
                    stack.push(b);
                }
                Expr::Func(call) => stack.extend(&call.args),
                Expr::Nodes(n) => stack.push(&n.lowered),
                Expr::Geometry(_) | Expr::Occlusion { .. } | Expr::Attribute { .. } => {
                    return Err(
                        "Geometry inputs, occlusion and vertex attributes need a renderer bake"
                            .into(),
                    );
                }
            }
        }
        Ok(())
    }

    fn read(&mut self, job: &Bake<'_>, path: &Path, srgb: Option<bool>) -> Result<Rgba32FImage> {
        let root = job
            .image_root
            .filter(|p| p.is_absolute())
            .ok_or("Choose an absolute source image folder for this material")?;
        if path.components().any(|c| c == Component::ParentDir)
            || path.is_absolute() && !path.starts_with(root)
            || !path.is_absolute()
                && path
                    .components()
                    .any(|c| matches!(c, Component::Prefix(_) | Component::RootDir))
        {
            return Err("Image is outside the chosen bake folder".into());
        }
        let source = root
            .join(path)
            .canonicalize()
            .map_err(|e| format!("Cannot resolve bake image: {e}"))?;
        let root = root.canonicalize().map_err(|e| e.to_string())?;
        if !source.starts_with(&root) || !source.is_file() {
            return Err("Image is outside the chosen bake folder or is not a file".into());
        }
        let reader = ImageReader::open(&source).map_err(|e| e.to_string())?;
        let decoder = reader.into_decoder().map_err(|e| e.to_string())?;
        let (w, h) = decoder.dimensions();
        let count = u64::from(w) * u64::from(h);
        // 32M RGBA float pixels occupy 512 MiB. Check before decoding.
        if count == 0 || count > 32 * 1024 * 1024 - self.pixels {
            return Err("Bake images exceed the combined 32M pixel limit or are empty".into());
        }
        self.pixels += count;
        let image = DynamicImage::from_decoder(decoder).map_err(|e| e.to_string())?;
        let colour = srgb.unwrap_or(
            job.channel == Channel::BaseColor
                && !matches!(
                    image,
                    DynamicImage::ImageRgb32F(_) | DynamicImage::ImageRgba32F(_)
                ),
        );
        let mut rgba = image.into_rgba32f();
        if colour {
            for p in rgba.pixels_mut() {
                for v in &mut p.0[..3] {
                    *v = crate::colour_math::srgb_to_linear(f64::from(*v)) as f32;
                }
            }
        }
        Ok(rgba)
    }

    pub(super) fn sample(&self, lookup: &ImageLookup, uv: [f64; 2]) -> [f64; 4] {
        if uv.iter().any(|v| !v.is_finite()) {
            return [f64::NAN; 4];
        }
        // Mixed native address modes live on the coordinate expression.
        // A periodic axis also wraps the bilinear filter's neighbour at
        // the seam, even if the other axis clamps at its edge.
        let native = match &lookup.vector {
            Expr::Tile(_, modes) => *modes,
            _ => [lookup.extension; 2],
        };
        let named = self
            .graph
            .get(&lookup.image)
            .and_then(|image| image.named.as_ref());
        let modes = named.map_or(native, |sample| sample.tiling);
        let Some([u, v]) = tile_uv(uv, modes) else {
            return named.map_or([0.; 4], |sample| sample.outside);
        };
        let image = &self.decoded[&lookup.image];
        let (w, h) = image.dimensions();
        let read = |x: i64, y: i64| {
            let index = |i: i64, n: u32, mode| match mode {
                Tiling::Repeat => i.rem_euclid(i64::from(n)) as u32,
                _ => i.clamp(0, i64::from(n) - 1) as u32,
            };
            image
                .get_pixel(index(x, w, modes[0]), index(y, h, modes[1]))
                .0
                .map(f64::from)
        };
        let (x, y) = (u * f64::from(w) - 0.5, (1. - v) * f64::from(h) - 0.5);
        if lookup.filtering == Filtering::Nearest {
            return read((x + 0.5).floor() as i64, (y + 0.5).floor() as i64);
        }
        let (i, j) = (x.floor() as i64, y.floor() as i64);
        let (s, t) = (x - x.floor(), y - y.floor());
        let (a, b, c, d) = (
            read(i, j),
            read(i + 1, j),
            read(i, j + 1),
            read(i + 1, j + 1),
        );
        std::array::from_fn(|k| {
            ((1. - s) * a[k] + s * b[k]) * (1. - t) + ((1. - s) * c[k] + s * d[k]) * t
        })
    }
}
