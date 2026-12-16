//! UV image coordinates and strengths stored as static, single-precision
//! VPRMs by the Layout 2025 Image and NormalMap nodes.
use super::{Expr, Principled, Still, Tiling};
use crate::shader_eval::Mix;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::interchange) struct Sampling {
    pub repeat: [f64; 2],
    pub tiling: [Tiling; 2],
    pub amplitude: f64,
    pub opacity: f64,
    pub background: [f64; 3],
    // Spatial projection controls are dormant under IMAP 5. They are NOT
    // a UV rotation or offset, but survive a UV edit in the original node.
    pub scale: [f64; 3],
    pub position: [f64; 3],
    pub rotation: [f64; 3],
}
impl Default for Sampling {
    fn default() -> Self {
        Self {
            repeat: [1.; 2],
            tiling: [Tiling::Repeat; 2],
            amplitude: 1.,
            opacity: 1.,
            background: [0.; 3],
            scale: [1.; 3],
            position: [0.; 3],
            rotation: [0.; 3],
        }
    }
}

impl Sampling {
    pub(in crate::interchange) fn uses_background(&self, output: &str) -> bool {
        match output {
            "Color" | "Red" | "Green" | "Blue" => true,
            "Luma" => self.opacity < 1. || self.tiling.contains(&Tiling::Reset),
            "Alpha" => self.opacity < 1.,
            _ => false,
        }
    }

    // One native scalar layer sees only this component of the source's
    // RGB background. The other components may drive other consumers.
    pub(in crate::interchange) fn scalar_background(&self, output: &str) -> Option<f64> {
        let bg = self.background;
        Some(match output {
            "Red" => bg[0],
            "Green" => bg[1],
            "Blue" => bg[2],
            "Alpha" => 0.,
            "Luma" => Expr::luma(Expr::Const(bg)).constant()?[0],
            _ => return None,
        })
    }
}

impl Still {
    pub(in crate::interchange) fn inherit(&mut self, source: &Still, input: &str, output: &str) {
        if self.normal != source.normal {
            return;
        }
        self.color.inherit(source.color, input, output, &self.path);
        self.settings.scale = source.settings.scale;
        self.settings.position = source.settings.position;
        self.settings.rotation = source.settings.rotation;
        if input != "Normal" && input != "Bump" {
            self.settings.amplitude = source.settings.amplitude;
        }
        if input == "Normal" && self.settings.amplitude == 1. && source.settings.amplitude > 1. {
            self.settings.amplitude = source.settings.amplitude;
        }
        if input == "Bump" {
            self.settings.opacity = source.settings.opacity;
        }
        let same_background = source
            .settings
            .scalar_background(output)
            .is_some_and(|v| self.settings.background == [v.clamp(0., 1.); 3]);
        // A colour edit belongs to IBGC, even with full layer opacity.
        // Keep the source's full range when its clamped preview is unedited.
        let unchanged_color = input == "Color"
            && self.settings.background == source.settings.background.map(|v| v.clamp(0., 1.));
        if !self.settings.uses_background(output) || same_background || unchanged_color {
            self.settings.background = source.settings.background;
        } else if let Some(i) = ["Red", "Green", "Blue"].iter().position(|&s| s == output) {
            // This socket only edits one component of a packed background.
            let value = self.settings.background[i];
            self.settings.background = source.settings.background;
            self.settings.background[i] = value;
        }
    }
}

pub(super) fn tiling(expr: &Expr, fallback: Tiling) -> [Tiling; 2] {
    match expr {
        Expr::ImageColor(l) | Expr::ImageAlpha(l) => {
            if let Expr::Tile(_, axes) = &l.vector {
                *axes
            } else {
                [l.extension; 2]
            }
        }
        Expr::Mix { b, .. } | Expr::Luma(b) | Expr::Channel(b, _) | Expr::Gamma(b, _) => {
            tiling(b, fallback)
        }
        _ => [fallback; 2],
    }
}

fn uniform(expr: &Expr) -> Option<f64> {
    let [v, g, b] = expr.constant()?;
    (v.is_finite() && v == g && v == b).then_some(v)
}

// Reset tiling contributes an Inside mask and some layers also use the
// image alpha. Both are independent of the constant layer opacity.
fn coverage(expr: &Expr, alpha: &mut Option<super::color::Space>) -> Option<f64> {
    use super::color::Space;
    match expr {
        Expr::Inside(_, _) => Some(1.),
        Expr::ImageAlpha(_) if alpha.is_none() => {
            *alpha = Some(Space::Linear);
            Some(1.)
        }
        Expr::Mix {
            mode: Mix::Blend,
            fac,
            ..
        } if alpha.is_none() => {
            let Expr::Facing(offset, 0) = fac.as_ref() else {
                return None;
            };
            let Expr::Mix { a, .. } = offset.as_ref() else {
                return None;
            };
            let sample @ Expr::ImageAlpha(_) = a.as_ref() else {
                return None;
            };
            if *expr != crate::shader_eval::srgb_coverage(sample.clone()) {
                return None;
            }
            *alpha = Some(Space::Srgb);
            Some(1.)
        }
        Expr::Mix {
            mode: Mix::Multiply,
            fac,
            a,
            b,
        } if uniform(fac) == Some(1.) => Some(coverage(a, alpha)? * coverage(b, alpha)?),
        other => uniform(other),
    }
}

// UIC-244. Recognize only a normal image layer over constant shading.
// The UV node's background carries the underlying colour when faded.
pub(super) fn strength<'a>(
    input: &str,
    expr: &'a Expr,
    s: &mut Sampling,
    alpha: &mut Option<super::color::Space>,
) -> Option<&'a Expr> {
    let expr = if input == "Bump" {
        let default = crate::shader_tree::MaterialChannels::default().bump_amplitude;
        let (height, amount) = match expr {
            Expr::Mix {
                mode: Mix::Multiply,
                fac,
                a,
                b,
            } if uniform(fac) == Some(1.) => (a.as_ref(), uniform(b)?),
            _ => (expr, 1.), // multiplication by one is folded out
        };
        s.amplitude = amount / default;
        if !(s.amplitude as f32).is_finite() {
            return None;
        }
        height
    } else {
        expr
    };
    if let Expr::Mix {
        mode: Mix::Blend,
        fac,
        a,
        b,
    } = expr
    {
        let amount = coverage(fac, alpha)?;
        if amount == 1. && matches!(input, "Normal" | "Bump") {
            a.constant()?;
            return Some(b);
        }
        if !(0.0..=1.0).contains(&amount) {
            return None;
        }
        let under = a.constant()?;
        match input {
            "Normal" => s.amplitude = amount,
            "Bump" => s.amplitude *= amount,
            _ => {
                s.opacity = amount;
                s.background = under;
            }
        }
        return Some(b);
    }
    Some(expr)
}

fn rounded(v: f64) -> f64 {
    f64::from(v as f32)
}

fn quantize(expr: &mut Expr) {
    match expr {
        Expr::MeshUv { repeat, .. } => *repeat = repeat.map(rounded),
        Expr::Const(c) => *c = c.map(rounded),
        Expr::Facing(value, _) => quantize(value),
        Expr::ImageColor(l) | Expr::ImageAlpha(l) => quantize(&mut l.vector),
        Expr::Gamma(v, _)
        | Expr::Tile(v, _)
        | Expr::Inside(v, _)
        | Expr::Channel(v, _)
        | Expr::Luma(v) => quantize(v),
        Expr::Mix { fac, a, b, .. } => {
            quantize(fac);
            quantize(a);
            quantize(b);
        }
        _ => {}
    }
}

fn quantized(p: &Principled) -> Principled {
    let mut copy = p.clone();
    for (_, expr) in &mut copy.inputs {
        let mut images = Vec::new();
        expr.images(&mut images);
        if !images.is_empty() {
            quantize(expr);
        }
    }
    if let Some(n) = &mut copy.normal_map {
        quantize(n);
    }
    if let Some(b) = &mut copy.bump {
        if let Expr::Mix {
            mode: Mix::Multiply,
            b: amplitude,
            ..
        } = b
            && let Expr::Const(v) = amplitude.as_mut()
        {
            let unit = crate::shader_tree::MaterialChannels::default().bump_amplitude;
            *v = v.map(|x| rounded(x / unit) * unit);
        }
        quantize(b);
    }
    copy
}

pub(in crate::interchange) fn equivalent(expected: &Principled, target: &Principled) -> bool {
    expected == target || quantized(expected) == quantized(target)
}
