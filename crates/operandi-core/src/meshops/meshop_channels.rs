//! A Mesh Stack op's values as channels of its mesh item, so a link, a
//! modifier or keys can drive them (linkable op channels): one LOD value
//! on a locator can drive every generator in the scene.
//!
//! Channel `op<id>.<name>` of a mesh item is value `<name>` of op `<id>`
//! in its Mesh Stack: a Python Mesh Op's user channel of that name, else
//! the op's own value of that key. Numbers, whole numbers and true/false
//! (1/0) are channels; a three-number value (a Python `xyz` or `rgb`
//! channel, a vector value) has `.X`, `.Y` and `.Z` parts
//! (`op3.offset.Y`). Text and lists of items aren't channels.
//!
//! Reading and writing go through the op's own values
//! ([`crate::mesh_stack::OpKind::with_values`]), so a written value is
//! checked as a Properties edit is: a whole-number channel rounds, and a
//! value the op refuses leaves it as it was. Writing is the posing path
//! (no undo step), used by the rig's links and modifiers and by keys;
//! the Mesh Stack then evaluates the posed scene as any other.
use crate::{Result, Scene};
use serde_json::{Map, Value, json};

/// The prefix of an op channel's name: `op<id>.`.
const PREFIX: &str = "op";
/// Python Mesh Op user channels live under this key of the op's values.
const PY_CHANNELS: &str = "channels";

/// `op<id>.<name>[.X|.Y|.Z]` → (op id, value name, part).
fn parse(name: &str) -> Option<(u64, &str, Option<usize>)> {
    let rest = name.strip_prefix(PREFIX)?;
    let (id, tail) = rest.split_once('.')?;
    let id: u64 = id.parse().ok()?;
    let (value, part) = match tail.rsplit_once('.') {
        Some((v, p)) => {
            let axis = match p {
                "X" | "x" | "R" | "r" => 0,
                "Y" | "y" | "G" | "g" => 1,
                "Z" | "z" | "B" | "b" => 2,
                _ => return None,
            };
            (v, Some(axis))
        }
        None => (tail, None),
    };
    (!value.is_empty()).then_some((id, value, part))
}

/// The op's values and where value `name` sits in them: a Python user
/// channel's `value`, or the op's own key.
fn slot<'a>(values: &'a Value, name: &str) -> Option<&'a Value> {
    let py = values
        .get(PY_CHANNELS)
        .and_then(Value::as_array)
        .and_then(|list| list.iter().find(|c| c.get("name") == Some(&json!(name))));
    match py {
        Some(c) => c.get("value"),
        None => values.get(name),
    }
}

/// A value (or one part of a three-number one) as a number.
fn number(v: &Value, part: Option<usize>) -> Option<f64> {
    match (v, part) {
        (Value::Number(n), None) => n.as_f64(),
        (Value::Bool(b), None) => Some(if *b { 1.0 } else { 0.0 }),
        (Value::Array(a), Some(i)) if a.len() == 3 => a[i].as_f64(),
        _ => None,
    }
}

/// `value` in the shape `old` has: a whole number stays whole, a switch
/// stays a switch, one part of three changes.
fn shaped(old: &Value, part: Option<usize>, value: f64) -> Option<Value> {
    Some(match (old, part) {
        (Value::Bool(_), None) => json!(value >= 0.5),
        (Value::Number(n), None) if n.is_i64() || n.is_u64() => json!(value.round() as i64),
        (Value::Number(_), None) => json!(value),
        (Value::Array(a), Some(i)) if a.len() == 3 => {
            let mut a = a.clone();
            a[i] = json!(value);
            Value::Array(a)
        }
        _ => return None,
    })
}

/// Channel `name` of item `item`: `None` when it isn't an op channel
/// name; `Some(None)` when it is one but has no number now (the op or
/// value is gone, or holds text).
pub fn read(scene: &Scene, item: u64, name: &str) -> Option<Option<f64>> {
    let (id, value, part) = parse(name)?;
    let op = scene
        .item(item)
        .and_then(|i| i.mesh_stack.as_ref())
        .and_then(|s| s.ops.iter().find(|o| o.id == id));
    Some(op.and_then(|o| number(slot(&o.kind.values(), value)?, part)))
}

/// Writes channel `name` of item `item` (posing, no undo step). `None`
/// when it isn't an op channel name.
pub fn write(scene: &mut Scene, item: u64, name: &str, value: f64) -> Option<Result<()>> {
    let (id, key, part) = parse(name)?;
    Some(write_value(scene, item, id, key, part, value))
}

fn write_value(
    scene: &mut Scene,
    item: u64,
    id: u64,
    key: &str,
    part: Option<usize>,
    value: f64,
) -> Result<()> {
    let op = scene
        .item_mut(item)
        .and_then(|i| i.mesh_stack.as_mut())
        .and_then(|s| s.ops.iter_mut().find(|o| o.id == id))
        .ok_or_else(|| format!("Item {item} has no mesh operation {id}"))?;
    let mut values = op.kind.values();
    let old = slot(&values, key).ok_or_else(|| format!("Operation {id} has no value {key}"))?;
    let new = shaped(old, part, value)
        .ok_or_else(|| format!("{PREFIX}{id}.{key} isn't a number channel"))?;
    let mut changes = Map::new();
    match values.get_mut(PY_CHANNELS).and_then(Value::as_array_mut) {
        Some(list) if list.iter().any(|c| c.get("name") == Some(&json!(key))) => {
            for c in list.iter_mut() {
                if c.get("name") == Some(&json!(key)) {
                    c["value"] = new.clone();
                }
            }
            changes.insert(PY_CHANNELS.into(), Value::Array(list.clone()));
        }
        _ => {
            changes.insert(key.into(), new);
        }
    }
    op.kind = op.kind.with_values(&changes)?;
    Ok(())
}

/// The op channels item `item` has, for listing (`op<id>.<name>`, with
/// `.X`/`.Y`/`.Z` parts for three-number values).
pub fn names(scene: &Scene, item: u64) -> Vec<String> {
    let Some(stack) = scene.item(item).and_then(|i| i.mesh_stack.as_ref()) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for op in &stack.ops {
        let values = op.kind.values();
        let py: Vec<(String, Value)> = values
            .get(PY_CHANNELS)
            .and_then(Value::as_array)
            .map(|list| {
                list.iter()
                    .filter_map(|c| {
                        Some((c.get("name")?.as_str()?.to_owned(), c.get("value")?.clone()))
                    })
                    .collect()
            })
            .unwrap_or_default();
        let own = values
            .as_object()
            .into_iter()
            .flatten()
            .filter(|(k, _)| k.as_str() != PY_CHANNELS)
            .map(|(k, v)| (k.clone(), v.clone()));
        for (name, v) in py.into_iter().chain(own) {
            let base = format!("{PREFIX}{}.{name}", op.id);
            if number(&v, None).is_some() {
                out.push(base);
            } else if (0..3).all(|i| number(&v, Some(i)).is_some()) {
                out.extend(["X", "Y", "Z"].map(|a| format!("{base}.{a}")));
            }
        }
    }
    out
}
