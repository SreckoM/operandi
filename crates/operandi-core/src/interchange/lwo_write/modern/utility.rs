//! Rebuild simple OpenPBR drivers only when their complete branch agrees
//! with the converted Shader Tree. No source IDs or opaque payloads cross.
use super::super::image::constant;
use super::{BTreeSet, Input, Inputs, Origin, SPACING, W, attributes, node, parameter};
use crate::materialx::doc::{Document, Port, numbers};
use crate::openpbr::{Param, Value};
use std::collections::BTreeMap;

#[derive(Clone, Copy)]
struct Operand {
    source: Option<usize>,
    value: Value,
}

struct Step {
    server: &'static str,
    output: &'static str,
    data: W,
    value: Value,
    inputs: Vec<(&'static str, usize)>,
}

#[derive(Default)]
pub(super) struct Network {
    steps: Vec<Step>,
    bindings: Vec<(&'static str, usize)>,
    memo: BTreeMap<String, usize>,
}

impl Network {
    fn operand(&mut self, doc: &Document, port: &Port, ty: &str, depth: u8) -> Option<Operand> {
        if depth > 32
            || self.steps.len() >= 512
            || port.ty != ty
            || port.nodegraph.is_some()
            || port.interfacename.is_some()
            || port.output.is_some()
            || port.unit.is_some()
            || !matches!(
                port.colorspace.as_deref(),
                None | Some("lin_rec709" | "lin_srgb" | "raw")
            )
        {
            return None;
        }
        let Some(name) = port.nodename.as_deref() else {
            let list = numbers(port.value.as_deref()?)?;
            if !list
                .iter()
                .all(|n| n.is_finite() && (*n as f32).is_finite())
            {
                return None;
            }
            let value = match (ty, list.as_slice()) {
                ("float", [v]) => Value::Float(*v),
                ("color3", [r, g, b]) => Value::Color([*r, *g, *b]),
                _ => return None,
            };
            return Some(Operand {
                value,
                source: None,
            });
        };
        let element = doc.element(name)?;
        if element.ty != ty || port.value.is_some() {
            return None;
        }
        if let Some(&id) = self.memo.get(name) {
            return Some(Operand {
                source: Some(id),
                value: self.steps[id].value,
            });
        }
        let mut data = W::default();
        let mut inputs = Vec::new();
        let mut read = |socket, input, ty| {
            let op = self.operand(doc, element.input(socket)?, ty, depth + 1)?;
            if let Some(id) = op.source {
                inputs.push((input, id));
            }
            Some(op.value)
        };
        let (server, output, value) = match (element.category.as_str(), ty) {
            ("constant", "float") => {
                let v = read("value", "", "float")?.float() as f32;
                if !inputs.is_empty() || element.inputs.len() != 1 {
                    return None;
                }
                constant(&mut data, b"SCLR", &[f64::from(v)]);
                ("Scalar", "Scalar", Value::Float(f64::from(v)))
            }
            ("constant", "color3") => {
                let v = read("value", "", "color3")?
                    .color()
                    .map(|n| f64::from(n as f32));
                if !inputs.is_empty() || element.inputs.len() != 1 {
                    return None;
                }
                constant(&mut data, b"COLR", &v);
                ("Color", "Color", Value::Color(v))
            }
            ("add", "float") if element.inputs.len() == 2 => {
                let a = read("in1", "A", "float")?.float();
                let b = read("in2", "B", "float")?.float();
                let mut table = W::default();
                parameter(&mut table, "A", &[a]).ok()?;
                parameter(&mut table, "B", &[b]).ok()?;
                data = attributes(table);
                ("Add", "Result", Value::Float(a + b))
            }
            ("mix", "color3") if element.inputs.len() == 3 => {
                let bg = read("bg", "Bg Color", "color3")?
                    .color()
                    .map(|n| f64::from(n as f32));
                let fg = read("fg", "Fg Color", "color3")?
                    .color()
                    .map(|n| f64::from(n as f32));
                let k = f64::from(read("mix", "Opacity", "float")?.float() as f32);
                if !(0. ..=1.).contains(&k) {
                    return None;
                }
                constant(&mut data, b"MBGC", &bg);
                constant(&mut data, b"MFGC", &fg);
                constant(&mut data, b"MOPC", &[k]);
                data.integer(b"MMOD", 0);
                data.integer(b"MINV", 0);
                let v = std::array::from_fn(|i| bg[i] + (fg[i] - bg[i]) * k);
                ("Mixer", "Color", Value::Color(v))
            }
            _ => return None,
        };
        if !value
            .color()
            .iter()
            .all(|n| n.is_finite() && (*n as f32).is_finite())
        {
            return None;
        }
        let id = self.steps.len();
        self.memo.insert(name.to_owned(), id);
        self.steps.push(Step {
            server,
            output,
            value,
            inputs,
            data,
        });
        Some(Operand {
            source: Some(id),
            value,
        })
    }

    pub(super) fn append(self, nodes: &mut W, wires: &mut W, material: &str) {
        let ids: Vec<_> = self
            .steps
            .iter()
            .enumerate()
            .map(|(i, step)| (format!("{} ({})", step.server, i + 1), step.output))
            .collect();
        let mut link = |name: &str, input: &str, id: usize| {
            wires.string(b"INME", name);
            wires.string(b"IINM", input);
            wires.string(b"IINN", &ids[id].0);
            wires.string(b"IONM", ids[id].1);
        };
        for (i, step) in self.steps.into_iter().enumerate() {
            let x = -SPACING * (1 + (ids.len() - i) as i32);
            let y = if i % 2 == 0 { -200 } else { 200 };
            node(nodes, step.server, &ids[i].0, x, y, step.data);
            for (input, id) in step.inputs {
                link(&ids[i].0, input, id);
            }
        }
        for (input, id) in self.bindings {
            link(material, input, id);
        }
    }
}

pub(super) fn compile(material: &Inputs, name: &str, notes: &mut BTreeSet<String>) -> Network {
    let mut graph = Network::default();
    let Origin::MaterialX(doc, source) = &material.origin else {
        return graph;
    };
    let shader = doc
        .element(source)
        .and_then(|m| m.input("surfaceshader"))
        .and_then(|p| p.nodename.as_deref())
        .and_then(|s| doc.element(s));
    let Some(shader) = shader.filter(|s| s.category == "open_pbr_surface") else {
        return graph;
    };
    for (param, key, label, ty) in [
        (Param::BaseColor, Input::BaseColor, "Color", "color3"),
        (
            Param::SpecularRoughness,
            Input::Roughness,
            "Roughness",
            "float",
        ),
        (Param::BaseMetalness, Input::Metallic, "Metallic", "float"),
        (
            Param::EmissionColor,
            Input::EmissionColor,
            "Luminous Color",
            "color3",
        ),
    ] {
        let Some(port) = shader.input(param.name()).filter(|p| p.nodename.is_some()) else {
            continue;
        };
        if material.maps.iter().any(|m| m.input == label) {
            continue;
        }
        let count = graph.steps.len();
        let expected = material
            .p
            .inputs
            .iter()
            .find(|(k, _)| *k == key)
            .and_then(|(_, e)| e.constant());
        let ok = graph.operand(doc, port, ty, 0).filter(|op| {
            expected.is_some_and(|v| {
                v.iter()
                    .zip(op.value.color())
                    .all(|(a, b)| (a - b).abs() <= 1e-6)
            })
        });
        if let Some(id) = ok.and_then(|op| op.source) {
            graph.bindings.push((label, id));
        } else {
            // Roll back all intermediates of this branch, preserving
            // every node previously shared with successful branches.
            graph.steps.truncate(count);
            graph.memo.retain(|_, id| *id < count);
            notes.insert(format!(
                "{name}: {label} graph converted to its evaluated input"
            ));
        }
    }
    if !graph.steps.is_empty() {
        notes.insert(format!(
            "{name}: rebuilt {} MaterialX utility nodes on {} inputs",
            graph.steps.len(),
            graph.bindings.len()
        ));
        if graph.steps.iter().any(|s| s.server == "Mixer") {
            notes.insert(format!(
                "{name}: MaterialX mix approximated with a default linear Mixer"
            ));
        }
    }
    graph
}
