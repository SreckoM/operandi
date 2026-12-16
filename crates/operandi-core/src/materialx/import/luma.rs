//! Recognise direct RGBA, Rec.709 luminance and gamma-corrected alpha. Keep them
//! local to supported surface sockets with exact image and UV identities.
use super::{Document, Element, Port, Scope, Src, mix, numbers};

fn plain(p: &Port) -> bool {
    p.nodegraph.is_none()
        && p.interfacename.is_none()
        && p.output.is_none()
        && p.unit.is_none()
        && p.unittype.is_none()
}

pub(super) fn source<'a>(doc: &'a Document, port: &Port) -> Option<&'a Element> {
    if !plain(port) || port.value.is_some() {
        return None;
    }
    doc.element(port.nodename.as_deref()?)
        .filter(|n| n.ty == port.ty)
}

fn text<'a>(node: &'a Element, name: &str, ty: &str) -> Option<&'a str> {
    let port = node.input(name)?;
    if port.ty != ty || !plain(port) || port.nodename.is_some() {
        return None;
    }
    port.value.as_deref()
}

pub(super) fn float(node: &Element, name: &str) -> Option<f64> {
    let value = text(node, name, "float")?.trim().parse::<f64>().ok()?;
    value.is_finite().then_some(value)
}

// The general image reader can approximate extra placement controls.
// Only collapse the exact named-UV shape emitted by the link here.
pub(super) fn named_uv<'a>(doc: &'a Document, image: &Element) -> Option<&'a str> {
    if image.category != "image"
        || image.inputs.len() != 4 + usize::from(super::has_reset_default(image))
        || text(image, "file", "filename")?.is_empty()
    {
        return None;
    }
    for name in ["uaddressmode", "vaddressmode"] {
        match text(image, name, "string")? {
            "periodic" | "mirror" | "constant" | "clamp" => {}
            _ => return None,
        }
    }
    let mut coords = source(doc, image.input("texcoord")?)?;
    if coords.category == "place2d" {
        let scale = numbers(text(coords, "scale", "vector2")?)?;
        if coords.ty != "vector2"
            || coords.inputs.len() != 2
            || scale.len() != 2
            || scale.iter().any(|x| !x.recip().is_finite())
        {
            return None;
        }
        coords = source(doc, coords.input("texcoord")?)?;
    }
    let name = text(coords, "geomprop", "string")?;
    (coords.category == "geompropvalue"
        && coords.ty == "vector2"
        && coords.inputs.len() == 1
        && !name.is_empty())
    .then_some(name)
}

fn rgb_image<'a>(doc: &'a Document, value: &'a Element) -> Option<&'a Element> {
    if value.ty != "color3" {
        return None;
    }
    let image = match value.category.as_str() {
        "image" => value,
        "convert" if value.inputs.len() == 1 => {
            let image = source(doc, value.input("in")?)?;
            if image.ty != "color4" {
                return None;
            }
            image
        }
        _ => return None,
    };
    named_uv(doc, image)?;
    Some(image)
}

fn alpha_image<'a>(doc: &'a Document, extract: &Element) -> Option<&'a Element> {
    if extract.category != "extract"
        || extract.ty != "float"
        || extract.inputs.len() != 2
        || text(extract, "index", "integer")?.trim() != "3"
    {
        return None;
    }
    let image = source(doc, extract.input("in")?)?;
    (image.ty == "color4" && image.category == "image").then_some(image)
}

// Fold only coverage from the very same RGBA node. A different image,
// driven opacity or connected backdrop needs the original graph.
pub(super) fn rgba(scope: &mut Scope, port: &Port) -> Option<Src> {
    let doc = scope.doc;
    let node = source(doc, port)?;
    if node.category != "mix" || node.ty != "color3" || node.inputs.len() != 3 {
        return None;
    }
    let weight = source(doc, node.input("mix")?)?;
    if weight.category != "multiply" || weight.ty != "float" || weight.inputs.len() != 2 {
        return None;
    }
    let opacity = float(weight, "in2")?;
    let alpha = alpha_image(doc, source(doc, weight.input("in1")?)?)?;
    let image = rgb_image(doc, source(doc, node.input("fg")?)?)?;
    if image.name != alpha.name || !(0. ..=1.).contains(&opacity) {
        return None;
    }
    let bg = text(node, "bg", "color3")?;
    let values = numbers(bg)?;
    if values.len() != 3 || !values.iter().all(|v| v.is_finite()) {
        return None;
    }
    let backdrop = scope.constant(node.input("bg")?, bg);
    mix(
        scope.image(image, None).ok()?,
        backdrop,
        Src::Const(vec![opacity]),
    )
}

pub(super) fn image<'a>(doc: &'a Document, extract: &Element) -> Option<&'a Element> {
    if extract.category != "extract"
        || extract.ty != "float"
        || extract.inputs.len() != 2
        || text(extract, "index", "integer")?.trim() != "0"
    {
        return None;
    }
    let luma = source(doc, extract.input("in")?)?;
    if luma.category != "luminance"
        || luma.ty != "color3"
        || luma.inputs.len() != 2
        || numbers(text(luma, "lumacoeffs", "color3")?)? != [0.2126, 0.7152, 0.0722]
    {
        return None;
    }
    rgb_image(doc, source(doc, luma.input("in")?)?)
}

pub(super) fn outside(image: &Element) -> Option<[f64; 4]> {
    let port = image.input("default")?;
    if !matches!(
        port.colorspace.as_deref(),
        None | Some("raw" | "lin_rec709" | "lin_srgb")
    ) {
        return None;
    }
    let values = numbers(text(image, "default", &image.ty)?)?;
    match (image.ty.as_str(), values.as_slice()) {
        ("color3" | "vector3", &[r, g, b]) => Some([r, g, b, 0.]),
        ("color4", &[r, g, b, a]) => Some([r, g, b, a]),
        _ => None,
    }
}

// Only a flat encoded default disappears under the normal layer's
// Reset mask. A different outside normal must stay in the graph.
pub(super) fn flat_normal(scope: &mut Scope, port: &Port) -> Option<Src> {
    let node = source(scope.doc, port)?;
    if node.category != "normalmap" || node.ty != "vector3" || node.inputs.len() != 2 {
        return None;
    }
    let scale = float(node, "scale")?;
    let image = source(scope.doc, node.input("in")?)?;
    if !(0. ..=1.).contains(&scale)
        || image.ty != "vector3"
        || image.input("file")?.colorspace.as_deref() != Some("raw")
        || outside(image)? != [0.5, 0.5, 1., 0.]
    {
        return None;
    }
    named_uv(scope.doc, image)?;
    let mut sample = scope.image_source(image, None).ok()?;
    sample.single_mut()?.normal = Some(scale);
    Some(sample)
}

fn scalar_image<'a>(doc: &'a Document, driver: &'a Element) -> Option<(&'a Element, Option<u8>)> {
    if let Some(image) = image(doc, driver) {
        return Some((image, None));
    }
    if let Some(image) = alpha_image(doc, driver) {
        named_uv(doc, image)?;
        return Some((image, Some(3)));
    }
    if driver.category != "extract" || driver.ty != "float" || driver.inputs.len() != 2 {
        return None;
    }
    let index = text(driver, "index", "integer")?
        .trim()
        .parse::<u8>()
        .ok()?;
    let image = rgb_image(doc, source(doc, driver.input("in")?)?)?;
    (index < 3 && super::resets(image)).then_some((image, Some(index)))
}

fn binary<'a>(doc: &'a Document, node: &Element, kind: &str, value: f64) -> Option<&'a Element> {
    if node.category != kind
        || node.ty != "float"
        || node.inputs.len() != 2
        || float(node, "in2")? != value
    {
        return None;
    }
    source(doc, node.input("in1")?)
}

// Only fold the exact piecewise sRGB curve on the same alpha extract
// throughout. A reconnected branch or edited threshold stays as a graph.
fn srgb_alpha<'a>(doc: &'a Document, node: &Element) -> Option<&'a Element> {
    if node.category != "ifgreater"
        || node.ty != "float"
        || node.inputs.len() != 4
        || float(node, "value2")? != 0.04045
    {
        return None;
    }
    let alpha = source(doc, node.input("value1")?)?;
    let low = binary(doc, source(doc, node.input("in2")?)?, "divide", 12.92)?;
    let high = binary(doc, source(doc, node.input("in1")?)?, "power", 2.4)?;
    let shifted = binary(doc, high, "divide", 1.055)?;
    let upper = binary(doc, shifted, "add", 0.055)?;
    (alpha.name == low.name && alpha.name == upper.name).then_some(alpha)
}

fn covered_channel(scope: &mut Scope, node: &Element) -> Option<Src> {
    use crate::shader_tree::ImageAlpha;
    let doc = scope.doc;
    let fg = source(doc, node.input("fg")?)?;
    if node.ty != "float"
        || node.inputs.len() != 3
        || fg.category != "extract"
        || fg.ty != "float"
        || fg.inputs.len() != 2
    {
        return None;
    }
    let channel = text(fg, "index", "integer")?.trim().parse::<u8>().ok()?;
    let rgba = source(doc, fg.input("in")?)?;
    if channel > 2 || rgba.input("default").is_some() {
        return None;
    }
    named_uv(doc, rgba)?;
    let mask = source(doc, node.input("mix")?)?;
    let (mask, opacity) = if mask.category == "multiply" {
        let opacity = float(mask, "in2")?;
        if !(0. ..=1.).contains(&opacity) {
            return None;
        }
        (binary(doc, mask, "multiply", opacity)?, opacity)
    } else {
        (mask, 1.)
    };
    let (extract, profile) = if mask.category == "ifgreater" {
        (srgb_alpha(doc, mask)?, ImageAlpha::PackedSrgb)
    } else {
        (mask, ImageAlpha::PackedLinear)
    };
    if alpha_image(doc, extract)?.name != rgba.name {
        return None;
    }
    let bg = float(node, "bg")?;
    let mut sample = scope.image(rgba, None).ok()?;
    let img = sample.single_mut()?;
    img.channel = Some(channel);
    img.coverage = Some(profile);
    mix(sample, Src::Const(vec![bg]), Src::Const(vec![opacity]))
}

pub(super) fn scalar(scope: &mut Scope, port: &Port) -> Option<Src> {
    let node = source(scope.doc, port)?;
    let (driver, fade) = if node.category == "mix" {
        if node.input("mix")?.nodename.is_some() {
            return covered_channel(scope, node);
        }
        let alpha = float(node, "mix")?;
        let bg = float(node, "bg")?;
        if node.ty != "float" || node.inputs.len() != 3 || !(0. ..=1.).contains(&alpha) {
            return None;
        }
        (source(scope.doc, node.input("fg")?)?, Some((bg, alpha)))
    } else {
        (node, None)
    };
    // RGB colour management does not transform the fourth component.
    let power = driver.category == "power";
    let extract = if power {
        if driver.ty != "float" || driver.inputs.len() != 2 || float(driver, "in2")? != 2.2 {
            return None;
        }
        source(scope.doc, driver.input("in1")?)?
    } else {
        driver
    };
    let (image, channel) = scalar_image(scope.doc, extract)?;
    if power && (channel != Some(3) || image.input("file")?.colorspace.as_deref() != Some("raw")) {
        return None;
    }
    let mut sample = scope.image_source(image, None).ok()?;
    let img = sample.single_mut()?;
    img.channel = channel;
    if channel == Some(3) {
        if !power && img.colorspace.as_deref() == Some("srgb_texture") {
            scope.notes.push(format!(
                "{}: using uncorrected alpha from the sRGB picture",
                img.node
            ));
        }
        img.colorspace = Some(if power { "srgb_texture" } else { "raw" }.into());
    }
    let mut fade = fade;
    if super::resets(image) {
        let rgba = if image.input("default").is_some() {
            outside(image)?
        } else {
            [0.; 4]
        };
        let value = match channel {
            Some(3) if power => rgba[3].powf(2.2),
            Some(c) => rgba[usize::from(c)],
            None if rgba[0] == rgba[1] && rgba[0] == rgba[2] => rgba[0],
            None => return None,
        };
        if !value.is_finite() {
            return None;
        }
        match fade {
            Some((bg, opacity)) if opacity < 1. && value != bg => return None,
            _ => fade = Some((value, fade.map_or(1., |(_, opacity)| opacity))),
        }
    }
    match fade {
        Some((bg, alpha)) => mix(sample, Src::Const(vec![bg]), Src::Const(vec![alpha])),
        None => Some(sample),
    }
}
