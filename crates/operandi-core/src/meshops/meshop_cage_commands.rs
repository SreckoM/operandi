//! The Cage Deformer's commands (deformer sources step 6), so scripts and
//! the test bridge can drive it: `operandi.cage.add` (a Cage Deformer
//! step on a mesh, bound at once), `operandi.cage.bind` (Bind / Rebind)
//! and `operandi.cage.query`. Each edit is one undo step (UIC-224).
use crate::mesh_stack::{MeshOp, MeshStack, OpKind, OpStatus};
use crate::mesh_stack_editor::{OpRef, OpRow};
use crate::meshop_cage::{CAGE_ID, CageOp, bind};
use crate::muscle_commands::id_arg;
use crate::{Command, Editor, Result, Scene};
use serde_json::{Map, Value, json};

type Args = Map<String, Value>;

/// The cage steps of `item`, bottom first.
fn cage_steps(scene: &Scene, item: u64) -> Vec<u64> {
    scene
        .item(item)
        .and_then(|i| i.mesh_stack.as_ref())
        .map(|s| {
            s.ops
                .iter()
                .filter(|o| o.kind.type_id() == CAGE_ID)
                .map(|o| o.id)
                .collect()
        })
        .unwrap_or_default()
}

/// The step a command acts on: `deformer` (op:<item>:<op>), else the top
/// cage step of `item`, else the selected op row, else the active mesh's
/// top cage step.
fn step_arg(e: &Editor, a: &Args) -> Result<OpRef> {
    if let Some(v) = a.get("deformer").filter(|v| !v.is_null()) {
        return v
            .as_str()
            .and_then(OpRef::parse)
            .ok_or_else(|| "deformer must be an op, written op:<item>:<op>".into());
    }
    let top = |item: u64| {
        cage_steps(&e.scene, item)
            .last()
            .map(|&op| OpRef { item, op })
            .ok_or_else(|| "That mesh has no Cage Deformer step".to_string())
    };
    if let Some(item) = id_arg(a, "item")? {
        return top(item);
    }
    if let Some(OpRow { item, op: Some(op) }) = e.meshop_row {
        return Ok(OpRef { item, op });
    }
    top(e
        .scene
        .selection
        .item
        .ok_or("Select a mesh with a Cage Deformer step")?)
}

/// Adds a Cage Deformer step reading `cage` on top of `item`'s stack and
/// binds it as things are now. Returns the step.
pub fn add(scene: &mut Scene, item: u64, cage: u64) -> Result<OpRef> {
    let target = scene.item(item).ok_or_else(|| format!("No item {item}"))?;
    if !target.is_mesh() || target.kit.is_some() {
        return Err(format!("{} isn't a mesh item", target.name));
    }
    if cage == item {
        return Err("The cage must be another mesh item".into());
    }
    let c = scene.item(cage).ok_or_else(|| format!("No item {cage}"))?;
    if !c.is_mesh() || c.kit.is_some() {
        return Err(format!(
            "{} isn't a mesh item, so it can't be a cage",
            c.name
        ));
    }
    // The step's defaults (its Influence too, DI-02), with the cage.
    let mut values = crate::meshop_types::op_def(CAGE_ID)
        .ok_or("Cage Deformer isn't available")?
        .defaults();
    values["cage"] = cage.into();
    let stack = scene
        .item_mut(item)
        .expect("checked")
        .mesh_stack
        .get_or_insert_with(MeshStack::default);
    let op = stack.next_id;
    stack.next_id += 1;
    stack.ops.push(MeshOp {
        name: None,
        id: op,
        enabled: true,
        kind: OpKind::Op {
            type_id: CAGE_ID.into(),
            values,
        },
        selection: Vec::new(),
        falloffs: Vec::new(),
        stash: None,
        unplugged: false,
    });
    let rest = bind(scene, item, op)?;
    let row = scene
        .item_mut(item)
        .and_then(|i| i.mesh_stack.as_mut())
        .and_then(|s| s.ops.iter_mut().find(|o| o.id == op))
        .expect("just made");
    let mut v = row.kind.values();
    v["rest"] = rest;
    row.kind = OpKind::Op {
        type_id: CAGE_ID.into(),
        values: v,
    };
    Ok(OpRef { item, op })
}

/// The handler for `operandi.cage.*`.
pub fn run(e: &mut Editor, name: &str, a: &Args) -> Result<Option<Command>> {
    match name {
        "operandi.cage.add" => {
            // The cage first, then the mesh it deforms (as Attach Muscles).
            let picked = e.scene.picked_items();
            let item = match id_arg(a, "item")? {
                Some(id) => id,
                None => *picked
                    .last()
                    .ok_or("Select the cage, then the mesh it deforms")?,
            };
            let cage = match id_arg(a, "cage")? {
                Some(id) => id,
                None => picked
                    .iter()
                    .copied()
                    .find(|&i| i != item)
                    .ok_or("Select the cage, then the mesh it deforms")?,
            };
            e.anim_step("Add Cage Deformer", |e| {
                add(&mut e.scene, item, cage)?;
                Ok(true)
            })?;
            Ok(None)
        }
        "operandi.cage.bind" => {
            let op = step_arg(e, a)?;
            let mut values = Map::new();
            values.insert("rest".into(), bind(&e.scene, op.item, op.op)?);
            Ok(Some(Command::MeshOpSet { op, values }))
        }
        "operandi.cage.query" => Ok(None),
        _ => Err(format!("Unknown cage command {name}")),
    }
}

/// `operandi.cage.query`: every Cage Deformer step, as JSON.
pub fn answer(e: &Editor, name: &str, a: &Args) -> Option<Result<String>> {
    if name != "operandi.cage.query" {
        return None;
    }
    Some((|| {
        let only = id_arg(a, "item")?;
        let mut steps = Vec::new();
        for item in &e.scene.items {
            if only.is_some_and(|o| o != item.id) {
                continue;
            }
            let Some(stack) = item.mesh_stack.as_ref() else {
                continue;
            };
            let statuses = e
                .mesh_stack
                .current(&e.scene, item)
                .map(|r| r.statuses)
                .unwrap_or_default();
            for (n, op) in stack.ops.iter().enumerate() {
                if op.kind.type_id() != CAGE_ID {
                    continue;
                }
                let v: CageOp = serde_json::from_value(
                    crate::meshops::meshop_deformer_influence::own_values(&op.kind.values()),
                )
                .unwrap_or_default();
                let mut row = json!({
                    "item": item.id,
                    "name": item.name,
                    "op": op.id,
                    "deformer": OpRef { item: item.id, op: op.id }.text(),
                    "enabled": op.enabled,
                    "cage": v.cage,
                    "strength": v.strength,
                    "bound": !v.rest.is_empty(),
                    "restPoints": v.rest.len(),
                    "points": item.mesh.vertices.len(),
                });
                if let Some(c) = e.scene.item(v.cage).filter(|_| v.cage != 0) {
                    row["cageName"] = c.name.clone().into();
                    row["cagePoints"] = c.mesh.vertices.len().into();
                }
                match statuses.get(n) {
                    Some(OpStatus::Failed(why)) => row["problem"] = why.clone().into(),
                    Some(OpStatus::Noted(notes)) => {
                        if let Some(n) = notes.iter().find(|n| n.problem) {
                            row["problem"] = n.text.clone().into();
                        }
                    }
                    _ => {}
                }
                steps.push(row);
            }
        }
        Ok(json!({ "steps": steps }).to_string())
    })())
}
