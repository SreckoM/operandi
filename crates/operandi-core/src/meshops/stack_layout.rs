//! A Mesh Stack's node graph layout and its unplugged steps (node graph
//! plan 4.6, #1734; spec page 05, NG-459, NG-462).
//!
//! - **Layout** (`operandi.meshStack.place`): where each node of the
//!   stack's graph level sits, by node key, saved with the stack. Layout
//!   only: evaluation never reads it. One undo step per move (NG-459).
//! - **Unplugged steps** (`operandi.meshStack.unplug`): a step taken off
//!   the chain keeps its settings but isn't evaluated ([`MeshOp::live`]),
//!   so it passes the mesh through. An unplugged step moves to the top of
//!   the stack's op list, so the steps on the chain keep their positions
//!   from 0 up; plugging one back is `item.parent ... position:` first,
//!   then unplug off, in one undo step.
//!
//! [`MeshOp::live`]: crate::mesh_stack::MeshOp::live

use crate::mesh_stack_editor::OpRef;
use crate::{Editor, Result};
use serde_json::{Map, Value};

/// The keys a stack level's node can have (stack_level.rs).
const KEY_PREFIXES: [&str; 4] = ["op:", "sel:", "falloff:", "item:"];

/// Whether `key` names a node a stack level can draw.
fn node_key(key: &str) -> bool {
    key == "base"
        || key == "result"
        || KEY_PREFIXES.iter().any(|p| {
            key.strip_prefix(p)
                .is_some_and(|id| id.parse::<u64>().is_ok())
        })
}

/// `key@x/y,...` places (as `operandi.rig.schematicPlace` writes them).
pub fn parse_places(list: &str) -> Result<Vec<(String, [f32; 2])>> {
    let mut out = Vec::new();
    for part in list.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        let bad = || format!("Places are key@x/y, such as op:3@10/20, not {part}");
        let (key, at) = part.split_once('@').ok_or_else(bad)?;
        let (x, y) = at.split_once('/').ok_or_else(bad)?;
        let (x, y): (f32, f32) = (
            x.trim().parse().map_err(|_| bad())?,
            y.trim().parse().map_err(|_| bad())?,
        );
        if !x.is_finite() || !y.is_finite() {
            return Err(bad());
        }
        let key = key.trim();
        if !node_key(key) {
            return Err(format!(
                "{key} isn't a Mesh Stack graph node (base, result, op:<id>, sel:<id>, falloff:<id>, item:<id>)"
            ));
        }
        out.push((key.to_owned(), [x, y]));
    }
    Ok(out)
}

/// The command for `operandi.meshStack.place item:<id> place:{...}
/// forget:{...}`.
pub(crate) fn place_command(e: &Editor, a: &Map<String, Value>) -> Result<crate::Command> {
    let item = crate::command_exec::opt_u64(a, "item")?.ok_or("Give item:<mesh item id>")?;
    e.stack_item(item)?;
    let text = |k: &str| a.get(k).and_then(Value::as_str).unwrap_or("");
    let place = parse_places(text("place"))?;
    let forget: Vec<String> = text("forget")
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect();
    if place.is_empty() && forget.is_empty() {
        return Err("Give place:{key@x/y,...} or forget:{key,...}".into());
    }
    Ok(crate::Command::MeshStackPlace {
        item,
        place,
        forget,
    })
}

impl Editor {
    /// Moves nodes on `item`'s stack graph level and forgets the places
    /// of `forget` (NG-459). One undo step; nothing when nothing changes.
    pub(crate) fn mesh_stack_place(
        &mut self,
        item: u64,
        place: Vec<(String, [f32; 2])>,
        forget: Vec<String>,
    ) -> Result<()> {
        self.require_idle()?;
        let stack = self.stack_item(item)?.mesh_stack.as_ref().expect("checked");
        let changes = place.iter().any(|(k, at)| stack.layout.get(k) != Some(at))
            || forget.iter().any(|k| stack.layout.contains_key(k));
        if !changes {
            return Ok(());
        }
        let before = self.scene.clone();
        let layout = &mut self
            .scene
            .item_mut(item)
            .expect("checked")
            .mesh_stack
            .as_mut()
            .expect("checked")
            .layout;
        for k in &forget {
            layout.remove(k);
        }
        layout.extend(place);
        self.record("Place Nodes".into(), before);
        Ok(())
    }

    /// Takes step `r` off the chain, or puts it back (NG-462). An
    /// unplugged step moves to the top of the op list. One undo step.
    pub(crate) fn meshop_unplug(&mut self, r: OpRef, on: bool) -> Result<()> {
        self.require_idle()?;
        let i = self.op_index(r)?;
        let before = self.scene.clone();
        let stack = self
            .scene
            .item_mut(r.item)
            .expect("checked")
            .mesh_stack
            .as_mut()
            .expect("checked");
        if stack.ops[i].unplugged == on {
            return Ok(());
        }
        stack.ops[i].unplugged = on;
        if on {
            let op = stack.ops.remove(i);
            stack.ops.push(op);
        }
        self.refuse_loop(&before)?;
        self.record(
            if on {
                "Unplug Mesh Operation"
            } else {
                "Plug In Mesh Operation"
            }
            .into(),
            before,
        );
        Ok(())
    }
}
