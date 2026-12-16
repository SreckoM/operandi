//! A row-cancellable UV rasteriser. Unlike the geometry bake, this needs a
//! different expression per face context and must detect overlapping UVs.
use super::{Bake, Canvas, Channel, Expr, Progress, Result, ShadingPoint, Stage, proceed};
use glam::{DVec2, DVec3};

impl Canvas {
    pub(super) fn triangle(
        &mut self,
        job: &Bake<'_>,
        expr: &Expr,
        tri: [ShadingPoint; 3],
        progress: Progress<'_>,
    ) -> Result<()> {
        let [width, height] = job.size;
        let (w, h) = (f64::from(width), f64::from(height));
        let origin = self.tile.unwrap_or_default();
        let p = tri.map(|v| {
            let local = DVec2::from_array(v.uv) - origin;
            DVec2::new(local.x * w, (1. - local.y) * h)
        });
        let extent = DVec2::new(w, h);
        // Clip only the bounding box. Barycentric weights must still
        // refer to the original triangle, including off-tile vertices.
        let lo = p[0]
            .min(p[1])
            .min(p[2])
            .floor()
            .clamp(DVec2::ZERO, extent)
            .as_uvec2();
        let hi = p[0]
            .max(p[1])
            .max(p[2])
            .ceil()
            .clamp(DVec2::ZERO, extent)
            .as_uvec2();
        if self.tile.is_some() && (lo.x >= hi.x || lo.y >= hi.y) {
            return Ok(());
        }
        let area = (p[1] - p[0]).perp_dot(p[2] - p[0]);
        if !area.is_finite() || area.abs() < 1e-12 {
            return Err("Degenerate material bake UV triangle".into());
        }
        // Top-left convention. An edge shared by neighbouring triangles
        // contributes exactly once, irrespective of polygon winding.
        let inclusive = [0, 1, 2].map(|i| {
            let edge = (p[(i + 2) % 3] - p[(i + 1) % 3]) * area.signum();
            edge.y < 0. || (edge.y == 0. && edge.x > 0.)
        });
        for y in lo.y..hi.y {
            proceed(progress, Stage::Sample)?;
            for x in lo.x..hi.x {
                let centre = DVec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5);
                let b = [0, 1, 2]
                    .map(|i| (p[(i + 1) % 3] - centre).perp_dot(p[(i + 2) % 3] - centre) / area);
                if (0..3).any(|i| b[i] < 0. || (b[i] == 0. && !inclusive[i])) {
                    continue;
                }
                let at = (y * width + x) as usize;
                if self.covered[at] {
                    return Err(format!("Overlapping UVs at texel ({x}, {y})"));
                }
                let interp = |values: [[f64; 3]; 3]| {
                    let [a, c, d] = values.map(DVec3::from_array);
                    a * b[0] + c * b[1] + d * b[2]
                };
                let point = ShadingPoint {
                    position: interp(tri.map(|s| s.position)).to_array(),
                    normal: interp(tri.map(|s| s.normal)).normalize_or_zero().to_array(),
                    uv: [origin.x + centre.x / w, origin.y + 1. - centre.y / h],
                };
                let c = expr.eval_at(&point, &|lookup, uv| self.pictures.sample(lookup, uv));
                self.put(job.channel, at, c)?;
            }
        }
        Ok(())
    }

    fn put(&mut self, channel: Channel, at: usize, value: [f64; 3]) -> Result<()> {
        let stride = channel.stride();
        let out = &mut self.data[at * stride..(at + 1) * stride];
        let mut clipped = false;
        for (dst, v) in out.as_chunks_mut::<2>().0.iter_mut().zip(value) {
            if !v.is_finite() {
                return Err("Material bake produced a non-finite value".into());
            }
            clipped |= !(0. ..=1.).contains(&v);
            let mut v = v.clamp(0., 1.);
            if channel == Channel::BaseColor {
                v = crate::colour_math::linear_to_srgb(v);
            }
            dst.copy_from_slice(&((v * 65535.).round() as u16).to_be_bytes());
        }
        self.report.clipped += usize::from(clipped);
        self.report.covered += 1;
        self.covered[at] = true;
        Ok(())
    }
}
