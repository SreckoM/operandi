//! Create's layered diagrams use the visible contours and sharp folds.
//! Curved handles and bevels would turn dark if every quad were stroked.
use glam::DVec3;
use operandi_core::Scene;
use std::collections::BTreeMap;
use tiny_skia::{BlendMode, FillRule, LineCap, Paint, PathBuilder, Pixmap, Stroke, Transform};

const WIDTH: f32 = 0.5;
const OPACITY: f32 = 0.6;
const CHARCOAL: [u8; 3] = [34, 43, 53];
const SAMPLES: u32 = 16;
const CREASE_COS: f64 = 0.5; // 60 degrees, above the bevel angle.

pub fn enabled(slug: &str) -> bool {
    matches!(
        slug,
        "copy"
            | "cut"
            | "dimensions"
            | "ground-align"
            | "item-merge"
            | "item-unmerge"
            | "paste"
            | "paste-tool"
            | "protractor"
            | "quick-align"
            | "ruler"
    )
}

#[derive(Default)]
struct Layer {
    fill: PathBuilder,
    lines: PathBuilder,
    depth: Option<f64>,
}

fn layers(scene: &Scene) -> Result<Vec<Layer>, String> {
    let view = operandi_cycles::scene_camera_view(scene, 1.).ok_or("Missing studio camera")?;
    let frame = 2.
        * view
            .orthographic
            .ok_or("Main edges need the orthographic studio")?;
    let mut layers = Vec::new();
    for item in scene
        .items
        .iter()
        .filter(|i| i.visible && !i.mesh.faces.is_empty())
    {
        let world = scene.world_matrix(item.id).map_err(|e| e.to_string())?;
        let points: Vec<_> = item
            .mesh
            .vertices
            .iter()
            .map(|&v| {
                let p = world.transform_point3(v) - view.position;
                DVec3::new(
                    0.5 + p.dot(view.right) / frame,
                    0.5 - p.dot(view.up) / frame,
                    -p.dot(view.forward) / frame,
                )
            })
            .collect();
        let mut groups = BTreeMap::<u32, Layer>::new();
        let mut edges = BTreeMap::new();
        for (face, id) in item
            .mesh
            .faces
            .iter()
            .zip(operandi_core::vertex_map_texture::islands(&item.mesh))
        {
            let ids = &face.vertices;
            let pairs = ids.iter().copied().zip(ids.iter().copied().cycle().skip(1));
            let normal = pairs
                .clone()
                .map(|(a, b)| points[a as usize].cross(points[b as usize]))
                .sum::<DVec3>()
                .normalize_or_zero();
            // Screen Y points down, reversing the winding.
            if normal.z >= -1e-5 {
                continue;
            }
            let layer = groups.entry(id).or_default();
            for (j, (a, b)) in pairs.enumerate() {
                let p = points[a as usize];
                layer.depth = Some(layer.depth.map_or(p.z, |z| z.max(p.z)));
                if j == 0 {
                    layer.fill.move_to(p.x as f32, p.y as f32)
                } else {
                    layer.fill.line_to(p.x as f32, p.y as f32)
                }
                let key = (a.min(b), a.max(b));
                if let Some((_, other)) = edges.insert(key, (id, normal))
                    && normal.dot(other) > CREASE_COS
                {
                    edges.remove(&key);
                }
            }
            layer.fill.close();
        }
        for ((a, b), (id, _)) in edges {
            let layer = groups.entry(id).or_default();
            let (p, q) = (points[a as usize], points[b as usize]);
            layer.lines.move_to(p.x as f32, p.y as f32);
            layer.lines.line_to(q.x as f32, q.y as f32);
        }
        layers.extend(groups.into_values());
    }
    // These scenes are separate stacked pieces, e.g. a pointer above a clipboard.
    layers.sort_by(|a, b| {
        a.depth
            .partial_cmp(&b.depth)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    Ok(layers)
}

pub fn apply(scene: &Scene, picture: &mut super::Picture, scale: u32) -> Result<(), String> {
    let side = picture.px * SAMPLES;
    let mut mask = Pixmap::new(side, side).ok_or("Invalid edge mask size")?;
    let transform = Transform::from_scale(side as f32, side as f32);
    let clear = Paint {
        blend_mode: BlendMode::Clear,
        anti_alias: false,
        ..Default::default()
    };
    let ink = Paint {
        anti_alias: false,
        ..Default::default()
    };
    let stroke = Stroke {
        width: WIDTH * scale as f32 / picture.px as f32,
        line_cap: LineCap::Round,
        ..Default::default()
    };
    for layer in layers(scene)? {
        if let Some(path) = layer.fill.finish() {
            mask.fill_path(&path, &clear, FillRule::Winding, transform, None);
        }
        if let Some(path) = layer.lines.finish() {
            mask.stroke_path(&path, &ink, &stroke, transform, None);
        }
    }
    for (i, p) in picture.rgba8.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let x = i % picture.px as usize;
        let y = i / picture.px as usize;
        let mut sum = 0u32;
        for row in 0..SAMPLES as usize {
            let start = (y * SAMPLES as usize + row) * side as usize + x * SAMPLES as usize;
            sum += mask.pixels()[start..start + SAMPLES as usize]
                .iter()
                .map(|p| u32::from(p.alpha()))
                .sum::<u32>();
        }
        if sum == 0 {
            continue;
        }
        let alpha = OPACITY * sum as f32 / (255. * (SAMPLES * SAMPLES) as f32);
        let base = (1. - alpha) * f32::from(p[3]) / 255.;
        for (channel, line) in p.iter_mut().zip(CHARCOAL) {
            *channel = ((f32::from(*channel) * base + f32::from(line) * alpha) / (base + alpha))
                .round() as u8;
        }
        p[3] = ((base + alpha) * 255.).round() as u8;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Outline, Picture};

    fn mask(name: &str, scale: u32) -> Picture {
        let folder =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/icon-studio");
        let scene = operandi_core::persistence::load(&folder.join(format!("icons/{name}.opscene")))
            .unwrap();
        let px = 32 * scale;
        let mut picture = Picture {
            px,
            outline: Outline::None,
            rgba8: vec![0; (px * px * 4) as usize],
        };
        apply(&scene, &mut picture, scale).unwrap();
        picture
    }

    #[test]
    fn half_pixel_line_scales_with_density() {
        let one = mask("quick-align", 1);
        let two = mask("quick-align", 2);
        let coverage = |p: &Picture| {
            p.rgba8
                .as_chunks::<4>()
                .0
                .iter()
                .map(|pixel| f64::from(pixel[3]))
                .sum::<f64>()
        };
        let ratio = coverage(&two) / coverage(&one);
        assert!((3.9..4.1).contains(&ratio));
        assert!(!enabled("prim-cube"));
    }

    #[test]
    fn draw_cube_fold_and_skip_handle_spokes() {
        let alpha = |p: &Picture, x: usize, y: usize| p.rgba8[4 * (y * p.px as usize + x) + 3];
        let ground = mask("ground-align", 2);
        assert!(alpha(&ground, 24, 38) > 0);
        assert_eq!(alpha(&ground, 17, 38), 0);
        let scissors = mask("cut", 2);
        assert_eq!(alpha(&scissors, 28, 48), 0);
    }
}
