//! A read-only conversion of the archived source graph. Normal material
//! exports still follow the current Shader Tree (UIC-244).
use super::{nested, preserve, translate, utility::Operand};
use crate::materialx::{
    doc::{Document, Element, Port},
    export::mx_name,
};
use crate::openpbr::{DEFAULT_LENGTH_IN_METRES, Value};
use crate::{Result, Scene};
use std::collections::BTreeSet;

mod images;

fn element(category: &str, name: &str, ty: &str) -> Element {
    Element {
        category: category.into(),
        name: name.into(),
        ty: ty.into(),
        ..Element::default()
    }
}

fn literal(name: &str, value: Value) -> Result<Port> {
    let (ty, text) = match value {
        Value::Float(v) if v.is_finite() => ("float", v.to_string()),
        Value::Color(rgb) if rgb.iter().all(|x| x.is_finite()) => {
            ("color3", rgb.map(|v| v.to_string()).join(", "))
        }
        _ => return Err("Unsupported LWO3 MaterialX value".into()),
    };
    Ok(Port {
        name: name.into(),
        ty: ty.into(),
        value: Some(text),
        ..Port::default()
    })
}

fn connect(port: &mut Port, driver: String) {
    port.value = None;
    port.nodename = Some(driver);
}

// Conversions belong to the consumer. A shared driver may also feed
// an ordinary unitless socket that must keep the source value unchanged.
fn converted(
    nodes: &mut Vec<Element>,
    kind: &str,
    name: String,
    driver: String,
    constants: &[(&str, f64)],
) -> Result<String> {
    let mut node = element(kind, &name, "float");
    node.inputs.push(Port {
        name: if kind == "multiply" { "in1" } else { "in" }.into(),
        ty: "float".into(),
        nodename: Some(driver),
        ..Port::default()
    });
    for &(key, value) in constants {
        node.inputs.push(literal(key, Value::Float(value))?);
    }
    nodes.push(node);
    Ok(name)
}

/// Translate a named LWO3 material group's **original** network to an
/// OpenPBR MaterialX document and conversion notes. This reads the native
/// archive only. It neither evaluates plug-ins nor touches external files.
/// For the current edited material use [`crate::materialx::export`].
///
/// Static Scalar, Color, Add and normal Mixer connections keep their
/// relationships. Unsupported inputs use their stored values with a note.
/// Direct UV stills retain their original object-relative or absolute
/// references. Write beside the original LWO or rebase the filename ports
/// when moving the document. The caller owns picture publication.
pub fn lwo3_source_materialx(scene: &Scene, name: &str) -> Result<(Document, Vec<String>)> {
    let (data, colors, _) = preserve::archive(scene, name)?;
    let graph = nested(&data, &[b"NODS"])?.ok_or("No archived LWO3 node graph")?;
    let mut surface = translate(graph, None, &colors, super::Preview::ImageCoverage)?;
    let name = mx_name(name);
    let driver = |i: usize| format!("{name}_node_{i}");
    let mut shader = element(
        "open_pbr_surface",
        &format!("{name}_surface"),
        "surfaceshader",
    );
    let mut material = element("surfacematerial", &name, "material");
    material.inputs.push(Port {
        name: "surfaceshader".into(),
        ty: shader.ty.clone(),
        nodename: Some(shader.name.clone()),
        ..Port::default()
    });
    let mut elements = Vec::new();
    let mut conversions = Vec::new();
    let mut used = BTreeSet::new();
    for (&param, &value) in &surface.surface.values.0 {
        if surface.images.iter().any(|(p, _)| *p == param) {
            continue;
        }
        let mut port = literal(
            param.name(),
            if param.is_length() {
                Value::Float(value.float() / DEFAULT_LENGTH_IN_METRES)
            } else {
                value
            },
        )?;
        if let Some(&(i, gloss)) = surface.utility.outputs.get(&param) {
            used.insert(i);
            let mut source = driver(i);
            let socket = param.name();
            if gloss {
                source = converted(
                    &mut conversions,
                    "clamp",
                    format!("{name}_{socket}_clamp"),
                    source,
                    &[("low", 0.), ("high", 1.)],
                )?;
                source = converted(
                    &mut conversions,
                    "invert",
                    format!("{name}_{socket}_invert"),
                    source,
                    &[("amount", 1.)],
                )?;
                surface.surface.notes.push(format!(
                    "{socket}: kept the connected gloss conversion using one minus clamped gloss"
                ));
            } else if param.is_length() {
                source = converted(
                    &mut conversions,
                    "multiply",
                    format!("{name}_{socket}_length"),
                    source,
                    &[("in2", DEFAULT_LENGTH_IN_METRES.recip())],
                )?;
                surface.surface.notes.push(format!(
                    "{socket}: kept the connected length with a metres to centimetres conversion"
                ));
            }
            connect(&mut port, source);
        }
        shader.inputs.push(port);
    }
    // Children always have smaller indices. A backwards pass visits each
    // common driver once and skips disconnected and rejected branches.
    for (i, step) in surface.utility.steps.iter().enumerate().rev() {
        if !used.contains(&i) {
            continue;
        }
        let ty = literal("", step.value)?.ty;
        let mut node = element(step.category, &driver(i), &ty);
        for &(socket, Operand { value, source }) in &step.inputs {
            let mut port = literal(socket, value)?;
            if let Some(id) = source {
                connect(&mut port, driver(id));
                used.insert(id);
            }
            node.inputs.push(port);
        }
        elements.push(node);
    }
    elements.reverse();
    elements.extend(conversions);
    images::append(&name, &mut surface, &mut elements, &mut shader)?;
    elements.extend([shader, material]);
    let doc = Document {
        version: "1.39".into(),
        colorspace: Some("lin_rec709".into()),
        elements,
    };
    Ok((doc, surface.surface.notes))
}
