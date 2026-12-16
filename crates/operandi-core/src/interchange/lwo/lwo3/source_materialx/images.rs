//! Direct 2025 UV stills. The source node ID, image type and colour space
//! identify a sample. Packed channels can share one image while a colour
//! and a data interpretation of the same file remain separate.
use super::{Element, Port, Result, Value, connect, element, literal};
use crate::interchange::lwo_write::image::Sampling;
use crate::materialx::import::{Img, Src};
use crate::openpbr::Param;
use crate::shader_tree::{BlendMode, MaterialChannels};
use crate::texture_locator::Tiling;
use std::collections::BTreeMap;

fn text(name: &str, ty: &str, value: impl Into<String>) -> Port {
    Port {
        name: name.into(),
        ty: ty.into(),
        value: Some(value.into()),
        ..Port::default()
    }
}

fn linked(name: &str, ty: &str, driver: String) -> Port {
    let mut port = Port {
        name: name.into(),
        ty: ty.into(),
        ..Port::default()
    };
    connect(&mut port, driver);
    port
}

fn address(mode: Tiling) -> &'static str {
    match mode {
        Tiling::Repeat => "periodic",
        Tiling::Mirror => "mirror",
        Tiling::Edge => "clamp",
        Tiling::Reset => "constant",
    }
}

struct Pictures<'a> {
    name: &'a str,
    elements: &'a mut Vec<Element>,
    seen: BTreeMap<(String, &'static str, String, Option<String>), String>,
    notes: &'a mut Vec<String>,
}

impl Pictures<'_> {
    fn add(&mut self, kind: &str, ty: &str, inputs: Vec<Port>) -> String {
        let name = format!("{}_{kind}_{}", self.name, self.elements.len());
        let mut node = element(kind, &name, ty);
        node.inputs = inputs;
        self.elements.push(node);
        name
    }

    fn sample(
        &mut self,
        img: &Img,
        sample: Sampling,
        ty: &'static str,
        outside: Option<String>,
    ) -> Result<String> {
        // MaterialX colour management leaves the fourth component
        // untouched. Alpha has its own clip interpretation below.
        let space = if img.normal.is_some() || img.channel == Some(3) {
            "raw"
        } else {
            img.colorspace.as_deref().unwrap_or("raw")
        };
        let key = (img.node.clone(), ty, space.to_owned(), outside.clone());
        if let Some(id) = self.seen.get(&key) {
            return Ok(id.clone());
        }
        let uv = img.uv_map.as_deref().ok_or("LWO3 image has no UV map")?;
        let path = img
            .file
            .to_str()
            .ok_or("Invalid LWO3 image path")?
            .replace('\\', "/");
        // XML normalizes attribute whitespace and MaterialX reserves tile
        // tokens. Never turn a literal still into a different dependency.
        if [uv, &path]
            .iter()
            .any(|s| s.is_empty() || s.chars().any(char::is_control))
            || path.contains("<UDIM>")
            || path.contains("<UVTILE>")
        {
            return Err(format!(
                "{}: invalid UV name or non-portable still path",
                img.node
            ));
        }
        if img.file.is_relative() {
            self.notes.push(format!(
                "{}: resolve '{path}' beside the original LWO",
                img.node
            ));
        }
        let mut coords = self.add(
            "geompropvalue",
            "vector2",
            vec![text("geomprop", "string", uv)],
        );
        if img.repeat != [1., 1.] {
            if img.repeat.contains(&0.) {
                return Err(format!("{}: zero UV repeat has no place2d scale", img.node));
            }
            let scale = img.repeat.map(|r| (1. / r).to_string()).join(", ");
            coords = self.add(
                "place2d",
                "vector2",
                vec![
                    linked("texcoord", "vector2", coords),
                    text("scale", "vector2", scale),
                ],
            );
        }
        let mut file = text("file", "filename", path);
        file.colorspace = Some(space.into());
        let mut inputs = vec![
            file,
            linked("texcoord", "vector2", coords),
            text("uaddressmode", "string", address(sample.tiling[0])),
            text("vaddressmode", "string", address(sample.tiling[1])),
        ];
        if let Some(value) = outside {
            inputs.push(text("default", ty, value));
        }
        let id = self.add("image", ty, inputs);
        self.seen.insert(key, id.clone());
        Ok(id)
    }

    // CLRA applies to the packed component's coverage independently of
    // CLRS. MaterialX colour management leaves the fourth component raw.
    fn covered_channel(&mut self, img: &Img, sample: Sampling, bg: Value) -> Result<String> {
        let rgba = self.sample(img, sample, "color4", None)?;
        let index = img.channel.ok_or("Missing packed channel")?;
        let mut extract = |i: u8| {
            self.add(
                "extract",
                "float",
                vec![
                    linked("in", "color4", rgba.clone()),
                    text("index", "integer", i.to_string()),
                ],
            )
        };
        let fg = extract(index);
        let mut alpha = extract(3);
        if img.coverage == Some(crate::shader_tree::ImageAlpha::PackedSrgb) {
            let mut op = |kind, input, value| {
                self.add(
                    kind,
                    "float",
                    vec![linked("in1", "float", input), text("in2", "float", value)],
                )
            };
            let low = op("divide", alpha.clone(), "12.92");
            let shifted = op("add", alpha.clone(), "0.055");
            let scaled = op("divide", shifted, "1.055");
            let high = op("power", scaled, "2.4");
            alpha = self.add(
                "ifgreater",
                "float",
                vec![
                    linked("value1", "float", alpha),
                    text("value2", "float", "0.04045"),
                    linked("in1", "float", high),
                    linked("in2", "float", low),
                ],
            );
        }
        if sample.opacity < 1. {
            alpha = self.add(
                "multiply",
                "float",
                vec![
                    linked("in1", "float", alpha),
                    literal("in2", Value::Float(sample.opacity))?,
                ],
            );
        }
        Ok(self.add(
            "mix",
            "float",
            vec![
                linked("fg", "float", fg),
                literal("bg", bg)?,
                linked("mix", "float", alpha),
            ],
        ))
    }

    fn scalar(&mut self, img: &Img, sample: Sampling, under: Option<Value>) -> Result<String> {
        if img.coverage.is_some() {
            return self.covered_channel(img, sample, under.ok_or("Missing packed background")?);
        }
        let ty = if img.channel == Some(3) {
            "color4"
        } else {
            "color3"
        };
        // Reset hides the whole layer outside the tile, even at full
        // opacity. A scalar without a coverage mask needs a default.
        // Give it its own default in the space before extraction and power.
        let outside = if sample.tiling.contains(&Tiling::Reset)
            && let Some(Value::Float(bg)) = under
        {
            self.notes.push(format!(
                "{}: Reset uses the scalar background outside the tile. Renderers that substitute black may differ",
                img.node
            ));
            Some(if img.channel == Some(3) {
                let alpha = if img.colorspace.as_deref() == Some("srgb_texture") {
                    bg.powf(1. / 2.2)
                } else {
                    bg
                };
                if !alpha.is_finite() {
                    return Err(format!("{}: invalid alpha background", img.node));
                }
                format!("0, 0, 0, {alpha}")
            } else {
                format!("{bg}, {bg}, {bg}")
            })
        } else {
            None
        };
        let mut image = self.sample(img, sample, ty, outside)?;
        let index = match img.channel {
            Some(i) => i,
            None => {
                // Operandi's Expr::Luma uses Rec.709. MaterialX defaults to
                // ACEScg coefficients when lumacoeffs is absent.
                image = self.add(
                    "luminance",
                    "color3",
                    vec![
                        linked("in", "color3", image),
                        text("lumacoeffs", "color3", "0.2126, 0.7152, 0.0722"),
                    ],
                );
                0
            }
        };
        let value = self.add(
            "extract",
            "float",
            vec![
                linked("in", ty, image),
                text("index", "integer", index.to_string()),
            ],
        );
        if index == 3 && img.colorspace.as_deref() == Some("srgb_texture") {
            self.notes.push(format!(
                "{}: approximated sRGB alpha with power 2.2 after sampling",
                img.node
            ));
            return Ok(self.add(
                "power",
                "float",
                vec![
                    linked("in1", "float", value),
                    literal("in2", Value::Float(2.2))?,
                ],
            ));
        }
        Ok(value)
    }

    // UIC-244. Image coverage comes from the same sample as its RGB.
    // The separate scalar Alpha wire may use a different transfer curve.
    fn color(&mut self, img: &Img, sample: Sampling, opacity: f64, under: Value) -> Result<String> {
        let rgba = self.sample(img, sample, "color4", None)?;
        let rgb = self.add(
            "convert",
            "color3",
            vec![linked("in", "color4", rgba.clone())],
        );
        // A packed scalar consumer can share the RGB read, even when its
        // input appears earlier in the source wire list.
        let space = img.colorspace.as_deref().unwrap_or("raw");
        self.seen.insert(
            (img.node.clone(), "color3", space.into(), None),
            rgb.clone(),
        );
        let alpha = self.add(
            "extract",
            "float",
            vec![linked("in", "color4", rgba), text("index", "integer", "3")],
        );
        let weight = self.add(
            "multiply",
            "float",
            vec![
                linked("in1", "float", alpha),
                literal("in2", Value::Float(opacity))?,
            ],
        );
        Ok(self.add(
            "mix",
            "color3",
            vec![
                linked("fg", "color3", rgb),
                literal("bg", under)?,
                linked("mix", "float", weight),
            ],
        ))
    }

    fn layer(&mut self, param: Param, src: &Src, sample: Sampling, stored: Value) -> Result<Port> {
        let (img, opacity, under) = single(src)?;
        let (ty, mut node) = match param {
            Param::BaseColor => {
                let color = self.color(img, sample, opacity, under.unwrap_or(stored))?;
                return Ok(linked(param.name(), "color3", color));
            }
            Param::BaseMetalness | Param::SpecularRoughness => (
                "float",
                self.scalar(img, sample, Some(under.unwrap_or(stored)))?,
            ),
            Param::GeometryNormal => {
                // A missing layer contributes the unperturbed tangent normal.
                let outside = sample
                    .tiling
                    .contains(&Tiling::Reset)
                    .then(|| "0.5, 0.5, 1".into());
                let image = self.sample(img, sample, "vector3", outside)?;
                let node = self.add(
                    "normalmap",
                    "vector3",
                    vec![
                        linked("in", "vector3", image),
                        literal("scale", Value::Float(sample.amplitude))?,
                    ],
                );
                return Ok(linked(param.name(), "vector3", node));
            }
            _ => return Err(format!("Unsupported LWO3 picture on {}", param.name())),
        };
        if opacity < 1. && img.coverage.is_none() {
            node = self.add(
                "mix",
                ty,
                vec![
                    linked("fg", ty, node),
                    literal("bg", under.unwrap_or(stored))?,
                    literal("mix", Value::Float(opacity))?,
                ],
            );
        }
        Ok(linked(param.name(), ty, node))
    }
}

fn single(src: &Src) -> Result<(&Img, f64, Option<Value>)> {
    let Src::Layers { under, layers } = src else {
        return Err("Expected an LWO3 image".into());
    };
    let [(img, BlendMode::Normal, opacity)] = layers.as_slice() else {
        return Err("Expected one LWO3 image layer".into());
    };
    let under = match under.as_deref() {
        Some([r, g, b]) => Some(Value::Color([*r, *g, *b])),
        Some([v]) => Some(Value::Float(*v)),
        None => None,
        _ => return Err("Invalid LWO3 image background".into()),
    };
    Ok((img, *opacity, under))
}

pub(super) fn append(
    name: &str,
    translated: &mut super::super::Translated,
    elements: &mut Vec<Element>,
    shader: &mut Element,
) -> Result<()> {
    let surface = &mut translated.surface;
    let mut pics = Pictures {
        name,
        elements,
        seen: BTreeMap::new(),
        notes: &mut surface.notes,
    };
    let mut normal = None;
    surface.images.sort_by_key(|(p, _)| *p != Param::BaseColor);
    for (param, src) in &surface.images {
        let input = match param {
            Param::BaseColor => "Color",
            Param::BaseMetalness => "Metallic",
            Param::SpecularRoughness => "Roughness",
            Param::GeometryNormal => "Normal",
            _ => return Err("Unsupported LWO3 image input".into()),
        };
        let sample = translated
            .sampling
            .get(input)
            .ok_or("Missing image settings")?;
        let port = pics.layer(*param, src, *sample, surface.values.get(*param))?;
        if *param == Param::GeometryNormal {
            normal = Some(port);
        } else {
            shader.inputs.push(port);
        }
    }
    if let Some((height, _)) = &surface.displacement {
        let sample = *translated
            .sampling
            .get("Bump")
            .ok_or("Missing bump settings")?;
        let (img, _, _) = single(height)?;
        let height = pics.scalar(img, sample, None)?;
        let scale = MaterialChannels::default().bump_amplitude * sample.amplitude;
        let mut inputs = vec![
            linked("height", "float", height),
            literal("scale", Value::Float(scale))?,
        ];
        if let Some(mut port) = normal.take() {
            port.name = "normal".into();
            inputs.push(port);
        }
        let bump = pics.add("bump", "vector3", inputs);
        normal = Some(linked(Param::GeometryNormal.name(), "vector3", bump));
        pics.notes.push("Bump approximated from luminance and the native height in metres. Check strength and tangent orientation".into());
    }
    shader.inputs.extend(normal);
    Ok(())
}
