//! Compile the constant part of a 2025 network once, in dependency order.
//! Both the editable material and the optional MaterialX graph use these
//! typed operands. A connected input never silently reads its local default.
use super::{Node, Wire, blocks, channels, preserve, procedural};
use crate::openpbr::{Param, Value};
use std::collections::BTreeMap;

type Checked<T> = Result<T, &'static str>;
const INVALID: &str = "invalid or animated node parameters";
const WRONG_TYPE: &str = "incompatible node socket";

#[derive(Clone, Copy)]
pub(super) struct Operand {
    pub value: Value,
    pub source: Option<usize>,
}

pub(super) struct Step {
    pub category: &'static str,
    pub inputs: Vec<(&'static str, Operand)>,
    pub value: Value,
    output: &'static str,
}

#[derive(Default)]
pub(super) struct Graph {
    pub steps: Vec<Step>,
    drivers: BTreeMap<String, usize>,
    pub outputs: BTreeMap<Param, (usize, bool)>,
}

impl Graph {
    pub fn uses_utilities(&self) -> bool {
        self.outputs
            .values()
            .any(|&(i, _)| self.steps[i].output != "Scalar")
    }

    // Use exactly the same alias precedence as channels::apply.
    pub fn map_input(&mut self, name: &str, param: Param, gloss: bool) {
        self.outputs.remove(&param);
        if let Some(&driver) = self.drivers.get(name) {
            self.outputs.insert(param, (driver, gloss));
        }
    }
}

#[derive(Default)]
pub(super) struct Compiler<'a> {
    pub graph: Graph,
    compiled: BTreeMap<&'a str, Checked<usize>>,
}

impl<'a> Compiler<'a> {
    pub fn new(nodes: &'a BTreeMap<String, Node<'_>>, links: &'a [Wire]) -> Self {
        let mut compiler = Self::default();
        let mut incoming = BTreeMap::new();
        for w in links {
            incoming
                .entry(w.to.as_str())
                .or_insert_with(Vec::new)
                .push(w);
        }
        for id in procedural::order(nodes, links) {
            let node = &nodes[id];
            let wires = incoming.remove(id).unwrap_or_default();
            let result = compiler.step(node, &wires).map(|step| {
                let index = compiler.graph.steps.len();
                compiler.graph.steps.push(step);
                index
            });
            compiler.compiled.insert(id, result);
        }
        compiler
    }

    fn driver(&self, wire: &Wire, expected: Value) -> Checked<usize> {
        let index = *self
            .compiled
            .get(wire.from.as_str())
            .ok_or("missing or cyclic dependency")?;
        let index = index?;
        let step = &self.graph.steps[index];
        if wire.output != step.output
            || std::mem::discriminant(&expected) != std::mem::discriminant(&step.value)
        {
            return Err(WRONG_TYPE);
        }
        Ok(index)
    }

    pub fn bind(&mut self, wire: &Wire, stored: Option<Value>) -> Checked<Value> {
        let expected = channels::target(&wire.input)
            .ok_or("unsupported material input")?
            .default();
        let stored = stored.ok_or("no matching material parameter")?;
        if std::mem::discriminant(&expected) != std::mem::discriminant(&stored) {
            return Err(WRONG_TYPE);
        }
        let index = self.driver(wire, stored)?;
        self.graph.drivers.insert(wire.input.clone(), index);
        Ok(self.graph.steps[index].value)
    }

    fn step(&self, node: &Node<'_>, wires: &[&Wire]) -> Checked<Step> {
        let server = node.server.as_str();
        if !matches!(server, "Scalar" | "Color" | "Add" | "Mixer") {
            return Err("unsupported node");
        }
        preserve::validate_data(server, node.data).map_err(|_| INVALID)?;
        let literal = |value| Operand {
            value,
            source: None,
        };
        let mut used = 0;
        let mut input = |name: &str, default: Value| -> Checked<Operand> {
            let Some(w) = wires.iter().find(|w| w.input == name) else {
                return Ok(literal(default));
            };
            used += 1;
            let index = self.driver(w, default)?;
            Ok(Operand {
                value: self.graph.steps[index].value,
                source: Some(index),
            })
        };
        let step = match server {
            "Scalar" | "Color" => {
                let value = if server == "Scalar" {
                    Value::Float(
                        channels::scalar(node.data)
                            .map_err(|_| INVALID)?
                            .ok_or(INVALID)?,
                    )
                } else {
                    let fields = blocks(node.data).map_err(|_| INVALID)?;
                    Value::Color(procedural::constant(fields[0].1, 3).map_err(|_| INVALID)?)
                };
                Step {
                    category: "constant",
                    inputs: vec![("value", literal(value))],
                    value,
                    output: if server == "Scalar" {
                        "Scalar"
                    } else {
                        "Color"
                    },
                }
            }
            "Add" => {
                let params =
                    channels::read(node.data, true, &mut Vec::new()).map_err(|_| INVALID)?;
                let arg = |key| match params.get(key) {
                    Some(v @ Value::Float(_)) => Ok(*v),
                    _ => Err(WRONG_TYPE),
                };
                let a = input("A", arg("A")?)?;
                let b = input("B", arg("B")?)?;
                let sum = a.value.float() + b.value.float();
                if !sum.is_finite() {
                    return Err("non-finite Add output");
                }
                Step {
                    category: "add",
                    inputs: vec![("in1", a), ("in2", b)],
                    value: Value::Float(sum),
                    output: "Result",
                }
            }
            "Mixer" => {
                // Only the validated five-field shape with default mode and
                // no inversion. Treat the blend as a linear interpolation.
                let f = blocks(node.data).map_err(|_| INVALID)?;
                if f[3].1 != [0; 4] || f[4].1 != [0; 4] {
                    return Err("unsupported Mixer blend or inversion");
                }
                let bg = input(
                    "Bg Color",
                    Value::Color(procedural::constant(f[0].1, 3).map_err(|_| INVALID)?),
                )?;
                let fg = input(
                    "Fg Color",
                    Value::Color(procedural::constant(f[1].1, 3).map_err(|_| INVALID)?),
                )?;
                let k = input(
                    "Opacity",
                    Value::Float(procedural::constant(f[2].1, 1).map_err(|_| INVALID)?[0]),
                )?;
                let opacity = k.value.float();
                if !(0. ..=1.).contains(&opacity) {
                    return Err("Mixer opacity outside 0 to 1");
                }
                let (a, b) = (bg.value.color(), fg.value.color());
                Step {
                    category: "mix",
                    inputs: vec![("bg", bg), ("fg", fg), ("mix", k)],
                    value: Value::Color(std::array::from_fn(|i| a[i] + (b[i] - a[i]) * opacity)),
                    output: "Color",
                }
            }
            _ => return Err("unsupported node"),
        };
        if used != wires.len() {
            return Err("duplicate or unsupported node input");
        }
        Ok(step)
    }
}
