//! Join lane C's saved positional records to named driver declarations and
//! the scheduler. Only the recorded edit commits a wire to the document.
use super::eval_driver_nodes::{Node, Port, Schematic};
use super::eval_drivers::{Batch, BatchId, Input, Mix, Output, Value, ValueKind};
use crate::anim::kit_channels::describe_at;
use crate::animation::ChannelKey;
use crate::editor::kit_edit::{DriverMix, DriverRecord, DriverStack, Edit, EditPlan};
use crate::time_tick::Tick;
use crate::{Result, Scene};
use operandi_kit_api::{identity::ItemId, value::ChannelAddress};
use std::collections::BTreeMap;

#[derive(Clone, Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NamedPort {
    pub name: String,
    pub kind: ValueKind,
    pub default: Option<Value>,
    /// Only the last input or the last output may repeat. A saved record
    /// then carries that port any number of times, none included: one
    /// input per variable a formula reads, say. Copies are shown as
    /// "Name 1", "Name 2" and so on, in callback order.
    #[serde(default)]
    pub repeat: bool,
}

/// How many of `ports` are fixed, and the repeating last port if any.
fn split(ports: &[NamedPort]) -> (usize, Option<&NamedPort>) {
    match ports.last() {
        Some(last) if last.repeat => (ports.len() - 1, Some(last)),
        _ => (ports.len(), None),
    }
}

/// Whether a saved record with `count` ports matches `ports`.
pub fn fits(ports: &[NamedPort], count: usize) -> bool {
    match split(ports) {
        (fixed, Some(_)) => count >= fixed,
        (fixed, None) => count == fixed,
    }
}

/// The declared port at position `index` of a saved record, with the
/// name the Schematic shows for it.
pub fn port_at(ports: &[NamedPort], index: usize) -> Option<(&NamedPort, String)> {
    match split(ports) {
        (fixed, _) if index < fixed => Some((&ports[index], ports[index].name.clone())),
        (fixed, Some(last)) => Some((last, format!("{} {}", last.name, index - fixed + 1))),
        (_, None) => None,
    }
}

#[derive(Clone, Debug)]
pub struct Declaration {
    pub label: String,
    pub inputs: Vec<NamedPort>,
    pub outputs: Vec<NamedPort>,
}

pub type Catalog = BTreeMap<(String, u32), Declaration>;

pub struct ResolvedDrivers {
    pub schematic: Schematic,
    pub keyed: BTreeMap<ChannelKey, Value>,
    pub diagnostics: BTreeMap<BatchId, String>,
}

pub fn resolve(scene: &Scene, catalog: &Catalog) -> Result<ResolvedDrivers> {
    resolve_at(scene, catalog, scene.time.current)
}

pub(super) fn resolve_at(scene: &Scene, catalog: &Catalog, time: Tick) -> Result<ResolvedDrivers> {
    let mut nodes = BTreeMap::new();
    let mut keyed = BTreeMap::new();
    let mut diagnostics = BTreeMap::new();
    for item in &scene.items {
        for (slot, record) in item.common.kit_drivers.records().iter().enumerate() {
            let declaration = catalog.get(&(record.kind.clone(), record.version));
            let id = BatchId {
                item: item.id,
                slot,
            };
            let compatible = declaration.filter(|declaration| {
                fits(&declaration.inputs, record.inputs.len())
                    && fits(&declaration.outputs, record.outputs.len())
                    && record.outputs.iter().enumerate().all(|(index, binding)| {
                        !matches!(binding.mix, DriverMix::Blend { .. })
                            || port_at(&declaration.outputs, index)
                                .is_some_and(|(port, _)| port.kind == ValueKind::Number)
                    })
            });
            if let Some(declaration) = declaration
                && compatible.is_none()
            {
                diagnostics.insert(id, format!("Saved ports differ from {}", declaration.label));
            }
            let (node, sampled) = resolve_record(scene, id, record, compatible, time);
            nodes.insert(id, node);
            keyed.extend(sampled);
        }
    }
    Ok(ResolvedDrivers {
        schematic: Schematic::new(nodes)?,
        keyed,
        diagnostics,
    })
}

/// Resolves against the current document, then packages the exact positional
/// slot and source address for undo, replay and save/reopen (UIC-160).
pub fn wire(scene: &Scene, catalog: &Catalog, from: Port<'_>, to: Port<'_>) -> Result<EditPlan> {
    let resolved = resolve(scene, catalog)?;
    let change = resolved.schematic.wire(from, to)?;
    let item = scene.item(change.node.item).ok_or("Driver item is gone")?;
    let mut records = item.common.kit_drivers.records().to_vec();
    let target = records.get_mut(change.node.slot).ok_or("Driver is gone")?;
    *target
        .inputs
        .get_mut(change.input)
        .ok_or("Driver input is gone")? = Some(address(&change.source));
    Ok(EditPlan {
        operations: vec![Edit::SetDrivers {
            item: ItemId(item.id),
            drivers: DriverStack::new(records)?,
        }],
    })
}

fn resolve_record(
    scene: &Scene,
    id: BatchId,
    record: &DriverRecord,
    declaration: Option<&Declaration>,
    time: Tick,
) -> (Node, BTreeMap<ChannelKey, Value>) {
    let mut sampled = BTreeMap::new();
    let mut input_names = Vec::new();
    let mut output_names = Vec::new();
    let mut read = |key: &ChannelKey, port: Option<&NamedPort>| {
        let mut kind = ValueKind::Number;
        if let Ok(descriptor) = describe_at(scene, address(key), time) {
            kind = value_kind(&descriptor.value);
            sampled.insert(key.clone(), descriptor.value);
        }
        port.map_or(kind, |port| port.kind)
    };
    let inputs = record
        .inputs
        .iter()
        .enumerate()
        .map(|(index, binding)| {
            let key = binding
                .as_ref()
                .map(|binding| ChannelKey::new(binding.item.0, &binding.key));
            let (port, name) = named(declaration.map(|d| &d.inputs[..]), index);
            input_names.push(name.unwrap_or_else(|| format!("Input {}", index + 1)));
            Input {
                kind: key.as_ref().map_or_else(
                    || port.map_or(ValueKind::Number, |port| port.kind),
                    |key| read(key, port),
                ),
                source: key,
                default: port.and_then(|port| port.default.clone()),
            }
        })
        .collect();
    let outputs = record
        .outputs
        .iter()
        .enumerate()
        .map(|(index, binding)| {
            let key = ChannelKey::new(id.item, &binding.channel);
            let (port, name) = named(declaration.map(|d| &d.outputs[..]), index);
            let (kind, mix) = match binding.mix {
                DriverMix::Override => (read(&key, port), Mix::Override),
                DriverMix::Blend { weight } => {
                    let kind = read(&key, port);
                    // A previously numeric channel can be absent or have a new
                    // type on reopen. Keep the saved blend and diagnose at sample.
                    (
                        port.map_or(ValueKind::Number, |_| kind),
                        Mix::Blend { weight },
                    )
                }
            };
            output_names.push(name.unwrap_or_else(|| binding.channel.clone()));
            Output {
                target: key,
                kind,
                mix,
            }
        })
        .collect();
    (
        Node {
            label: declaration.map_or_else(|| record.kind.clone(), |d| d.label.clone()),
            inputs: input_names,
            outputs: output_names,
            batch: Batch {
                kind: record.kind.clone(),
                version: record.version,
                settings: record.settings.clone(),
                inputs,
                outputs,
            },
        },
        sampled,
    )
}

/// A compatible declaration's port at `index`, if there is a declaration.
fn named(ports: Option<&[NamedPort]>, index: usize) -> (Option<&NamedPort>, Option<String>) {
    ports
        .and_then(|ports| port_at(ports, index))
        .map_or((None, None), |(port, name)| (Some(port), Some(name)))
}

pub(super) fn address(key: &ChannelKey) -> ChannelAddress {
    ChannelAddress {
        item: ItemId(key.item),
        key: key.channel.clone(),
    }
}

fn value_kind(value: &Value) -> ValueKind {
    match value {
        Value::Bool(_) => ValueKind::Bool,
        Value::Integer(_) => ValueKind::Integer,
        Value::Number(_) => ValueKind::Number,
        Value::Text(_) => ValueKind::Text,
        Value::Item(_) => ValueKind::Item,
    }
}
