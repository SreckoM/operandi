//! Layout 2025 stores the still twice. IIMG owns an unnumbered clip,
//! independent of the object's numbered image list.
use super::{Flat, Input, Principled, Scene, Tiling, W, flat};

pub(in crate::interchange) mod color;
pub(in crate::interchange) use color::Color;
mod sampling;
pub(in crate::interchange) use sampling::{Sampling, equivalent};

#[derive(Clone, Debug, PartialEq)]
pub(in crate::interchange) struct Still {
    pub color: Color,
    pub normal: bool,
    pub settings: Sampling,
    pub path: String,
    pub uv: String,
}

impl Still {
    pub(in crate::interchange) fn floating(&self) -> bool {
        color::is_float(std::path::Path::new(&self.path))
    }
}

use crate::shader_eval::Expr;
#[derive(Clone)]
pub(in crate::interchange) struct Route {
    pub input: &'static str,
    pub output: &'static str,
    pub pic: Still,
}

// Call after route() has validated a single image layer. Full-strength
// colour and packed RGB expose their Image background through alpha
// and outside a Reset tile.
pub(in crate::interchange) fn background(expr: &Expr) -> Option<[f64; 3]> {
    if let Expr::Mix {
        mode: crate::shader_eval::Mix::Blend,
        a,
        ..
    } = expr
    {
        return a.constant();
    }
    None
}

// Index only active, existing pictures supplied by the editable scene.
// The archive can choose the original spelling of such a link but can
// never request a file lookup. A moved object cannot adopt a namesake.
#[derive(Default)]
pub(in crate::interchange) struct RelativePaths(std::collections::BTreeMap<String, String>);

impl RelativePaths {
    pub(super) fn for_export(folder: Option<&std::path::Path>, routes: &[Route]) -> Self {
        use std::path::{Component, Path};
        let mut paths = Self::default();
        let Some(folder) = folder.and_then(|p| std::path::absolute(p).ok()) else {
            return paths;
        };
        for route in routes {
            let path = &route.pic.path;
            let native = path.strip_prefix(':').map(|rest| format!("/{rest}"));
            let file = Path::new(native.as_ref().unwrap_or(path));
            let Ok(relative) = file.strip_prefix(&folder) else {
                continue;
            };
            if relative
                .components()
                .any(|c| !matches!(c, Component::Normal(_)))
            {
                continue;
            }
            let key = relative.to_string_lossy().replace('\\', "/");
            if !key.is_empty()
                && !key.contains(':')
                && !paths.0.contains_key(&key)
                && file.is_file()
            {
                paths.0.insert(key, path.clone());
            }
        }
        paths
    }

    pub(in crate::interchange) fn original(&self, relative: &str) -> Option<&str> {
        self.0.get(&relative.replace('\\', "/")).map(String::as_str)
    }
}

pub(super) fn routes(
    scene: &Scene,
    item: u64,
    p: &Principled,
    notes: &mut super::BTreeSet<String>,
    name: &str,
) -> Vec<Route> {
    let mut maps = Vec::new();
    let mut add = |label, expr: &Expr| {
        if let Some(route) = route(scene, item, label, expr) {
            maps.push(route);
        } else if expr.constant().is_none() {
            notes.insert(format!(
                "{name}: unsupported {label} texture or adjustment omitted from conversion"
            ));
        }
    };
    for (key, expr) in &p.inputs {
        match key {
            Input::BaseColor => add("Color", expr),
            Input::Roughness => add("Roughness", expr),
            Input::Metallic => add("Metallic", expr),
            _ => {}
        }
    }
    if let Some(n) = &p.normal_map {
        add("Normal", n);
    }
    if let Some(b) = &p.bump {
        add("Bump", b);
    }
    if maps.iter().any(|r| matches!(r.input, "Normal" | "Bump")) {
        notes.insert(format!(
            "{name}: check normal orientation and bump strength in the receiving renderer"
        ));
    }
    maps
}

pub(super) fn route(scene: &Scene, item: u64, input: &'static str, expr: &Expr) -> Option<Route> {
    let mut settings = Sampling::default();
    let mut coverage = None;
    let expr = sampling::strength(input, expr, &mut settings, &mut coverage)?;
    // Preserve luma separately from Red. The generic flat reader treats
    // those as interchangeable for monochrome maps.
    let expr = match expr {
        Expr::Luma(inner) => inner.as_ref(),
        _ => expr,
    };
    let (expr, mut color) = color::unwrap(expr, input)?;
    let Flat::Picture(r) = flat(expr)? else {
        return None;
    };
    settings.repeat = r.repeat;
    settings.tiling = sampling::tiling(expr, r.wrap);
    if r.rotation != 0. || r.scale != [1.; 3] || r.bias != [0.; 3] {
        return None;
    }
    // A default UV lookup is unambiguous with a single named map.
    let uv =
        r.uv.or_else(|| {
            let maps = &scene.item(item)?.mesh.uv_maps;
            if maps.len() != 1 {
                return None;
            }
            maps.keys().next().cloned()
        })
        .filter(|s| !s.is_empty())?;
    let image = scene.images.iter().find(|i| i.id == r.image)?;
    // Only the inverse of the sampler's normal file interpretation can
    // be expressed as a clip override. Otherwise this is a layer edit.
    if input == "Color"
        && let Some(rgb) = color.rgb
        && (rgb == color::Space::Srgb) != color::is_float(std::path::Path::new(&image.path))
    {
        return None;
    }
    let path = image.path.replace('\\', "/");
    if path.is_empty() || path.contains('\0') || uv.contains('\0') {
        return None;
    }
    // Layout on macOS spells the root volume with a colon.
    let path = path
        .strip_prefix('/')
        .map_or_else(|| path.clone(), |rest| format!(":{rest}"));
    let output = match (input, r.alpha, r.component) {
        ("Roughness" | "Metallic", true, _) => "Alpha",
        ("Roughness" | "Metallic", false, Some(c)) => *["Red", "Green", "Blue"].get(c as usize)?,
        ("Roughness" | "Metallic", false, None) => "Luma",
        ("Color" | "Bump" | "Normal", false, None) => input,
        _ => return None,
    };
    if !settings.uses_background(output) {
        settings.background = [0.; 3];
    }
    if matches!(output, "Red" | "Green" | "Blue") {
        color.alpha = coverage;
    }
    Some(Route {
        input,
        output,
        pic: Still {
            color,
            path,
            uv,
            normal: input == "Normal",
            settings,
        },
    })
}

// A fresh conversion represents a scalar backdrop as grey. When the same
// UV picture supplies Color, keep its complete IBGC if the requested
// component agrees. Rewire shares a node only when all settings agree.
pub(super) fn share_backgrounds(routes: &mut [Route]) {
    let Some(color) = routes
        .iter()
        .find(|r| r.input == "Color")
        .map(|r| r.pic.clone())
    else {
        return;
    };
    for route in routes {
        if !matches!(route.input, "Roughness" | "Metallic") {
            continue;
        }
        let mut candidate = route.pic.clone();
        candidate.settings.background = color.settings.background;
        if candidate == color
            && ((route.output == "Alpha" && color.settings.opacity == 1.)
                || color
                    .settings
                    .scalar_background(route.output)
                    .is_some_and(|v| route.pic.settings.background == [v; 3]))
        {
            route.pic.settings.background = color.settings.background;
        }
    }
}

pub(super) fn clip(path: &str, index: Option<u32>, color: Color) -> W {
    let mut clip = W::default();
    if let Some(n) = index {
        clip.integer(b"    ", n);
    }
    let mut still = W::default();
    still.string(b"    ", path);
    clip.form(b"STIL", still);
    // Default still flags observed in 2025.0.5.
    const STILL_FLAGS: u32 = 0x80;
    clip.integer(b"FLAG", STILL_FLAGS);
    color.write(&mut clip);
    clip
}

pub(super) fn constant(data: &mut W, key: &[u8; 4], values: &[f64]) {
    let mut numbers = W::default();
    for &value in values {
        numbers.f32(value);
    }
    numbers.u16(0); // No envelope.
    let mut value = W::default();
    value.chunk(b"    ", numbers);
    let mut header = W::default();
    header.u32(3).u32(0); // VPRM version and flags.
    let mut param = W::default();
    param.chunk(b"    ", header);
    param.form(b"VPVL", value);
    let mut field = W::default();
    field.form(b"VPRM", param);
    data.form(key, field);
}

impl Still {
    // Also the allowlist for archived Image data. Unknown fields, animation,
    // other projections and plug-in clips cannot pass a byte comparison.
    pub(in crate::interchange) fn encode(&self) -> Vec<u8> {
        let mut data = W::default();
        if !self.normal {
            constant(&mut data, b"IBGC", &self.settings.background);
            constant(&mut data, b"IOPC", &[self.settings.opacity]);
        }
        data.integer(b"IPIX", 1);
        data.integer(b"IMIP", 1);
        let mut strength = W::default();
        strength.integer(b"    ", 1f32.to_bits());
        data.form(b"IMST", strength);
        for key in if self.normal {
            [b"IINX", b"IINY", b"IINZ"]
        } else {
            [b"IMOD", b"IINV", b"INCR"]
        } {
            data.integer(key, 0);
        }
        let mut image = W::default();
        let inline = clip(&self.path, None, self.color);
        image.form(b"CLIP", inline);
        data.form(b"IIMG", image);
        constant(&mut data, b"IBMP", &[self.settings.amplitude]);
        const UV_MAP: u32 = 5;
        data.integer(b"IMAP", UV_MAP);
        data.integer(b"IAXS", 2);
        constant(&mut data, b"IUTD", &[self.settings.repeat[0]]);
        constant(&mut data, b"IVTD", &[self.settings.repeat[1]]);
        constant(&mut data, b"ISCL", &self.settings.scale);
        constant(&mut data, b"IPOS", &self.settings.position);
        constant(&mut data, b"IROT", &self.settings.rotation);
        constant(&mut data, b"IFAL", &[0.; 3]);
        data.integer(b"IFOT", 0);
        data.integer(b"IWRL", 0);
        data.string(b"IREF", "");
        data.string(b"IUVI", &self.uv);
        data.integer(b"IUTI", 0);
        data.integer(b"ITIM", 0);
        for (key, axis) in [b"IUTL", b"IVTL"].into_iter().zip(self.settings.tiling) {
            data.integer(
                key,
                match axis {
                    Tiling::Reset => 0,
                    Tiling::Repeat => 1,
                    Tiling::Mirror => 2,
                    Tiling::Edge => 3,
                },
            );
        }
        data.0
    }
}
