//! Stash as a Mesh Stack step (`operandi.stash.meshop`, node graph plan
//! 4.5, #1407; spec NG-288a, *proposed* by Sylvain): a step that stores
//! the mesh coming into it when the user presses **Stash**, and passes
//! that stored copy on. The steps below can then change, or be turned
//! off, without the steps above it recomputing (the stack's cache keeps
//! their results, mesh_stack.rs `run_chain`).
//!
//! - **Stash** / **Update Stash** store the mesh coming in now
//!   (`deformer.stash`, one undo step);
//! - **Clear** (`clear:true`) forgets it: the step passes the live mesh;
//! - turned off (its eye), it passes the live mesh too, and keeps what it
//!   stored;
//! - the stored mesh lives on the step (`MeshOp::stash`), saved with the
//!   scene (native version 154). Unlike Freeze, nothing below is removed.
//!
//! Operandi's own step (no reference type): the id and command name are
//! Operandi's. *Provisional*: the stored mesh is the level's mesh as the
//! viewport shows it (named groups for Select by Previous Operation are
//! not kept, as with Freeze).
use super::mesh_stack::{MeshOp, MeshStack, OpStatus};
use super::mesh_stack_editor::OpRef;
use crate::meshop_types::{OpContext, OpDef, OpNote, Typed, TypedOp};
use crate::{Editor, Mesh, Result, Shared};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// The saved type id (Operandi's own).
pub const STASH_ID: &str = "operandi.stash.meshop";

/// The row's note while it holds a stored mesh.
pub const STASHED_NOTE: &str =
    "Stashed: passes its stored mesh on; the steps below don't change what comes out";
/// The row's note while it holds none.
pub const EMPTY_NOTE: &str = "Nothing stashed: passes the live mesh on. Press Stash to store it";

/// Stash has no values: what it stores is on the step itself.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StashOp {}

impl TypedOp for StashOp {
    /// Runs only with nothing stored (`run_chain` passes the stored copy
    /// on without running the step): the live mesh goes through.
    fn run(&self, ctx: &OpContext) -> Result<Mesh> {
        ctx.note(OpNote {
            item: 0,
            text: EMPTY_NOTE.into(),
            problem: false,
        });
        Ok(ctx.input.clone())
    }
}

pub(crate) fn entries() -> Vec<Arc<dyn OpDef>> {
    vec![Arc::new(Typed::<StashOp>::new(
        STASH_ID,
        "Stash",
        "Edit",
        false,
        Vec::new(),
    ))]
}

/// What a turned-on Stash step passes on instead of running, and its
/// row's status; `None` for every other step, or with nothing stored.
pub(crate) fn stored(op: &MeshOp) -> Option<(Shared<Mesh>, OpStatus)> {
    if !op.live() || op.kind.type_id() != STASH_ID {
        return None;
    }
    let mesh = op.stash.clone()?;
    let note = OpNote {
        item: 0,
        text: STASHED_NOTE.into(),
        problem: false,
    };
    Some((mesh, OpStatus::Noted(vec![note])))
}

/// The command for `deformer.stash` and the Stash buttons: the mesh
/// coming into Stash step `r` now (or `None` with `clear`). The checks are
/// made here, so running it only stores the copy (as Wrap's Rebind
/// measures its binding before the command runs).
pub fn stash_command(e: &Editor, r: OpRef, clear: bool) -> Result<crate::Command> {
    let i = e.op_index(r)?;
    let item = e.stack_item(r.item)?;
    let stack = item.mesh_stack.as_ref().expect("checked");
    if stack.ops[i].kind.type_id() != STASH_ID {
        return Err("Only a Stash step can stash a mesh".into());
    }
    let stored = if clear {
        None
    } else {
        Some(mesh_coming_in(e, item, stack, i)?)
    };
    Ok(crate::Command::MeshOpStash { op: r, stored })
}

impl Editor {
    /// Runs [`stash_command`]'s command: Stash step `r` holds `stored`
    /// from now on (`None` clears it). One undo step.
    pub(crate) fn meshop_stash(&mut self, r: OpRef, stored: Option<Shared<Mesh>>) -> Result<()> {
        self.require_idle()?;
        let i = self.op_index(r)?;
        let old = &self
            .stack_item(r.item)?
            .mesh_stack
            .as_ref()
            .expect("checked")
            .ops[i];
        if old.kind.type_id() != STASH_ID {
            return Err("Only a Stash step can stash a mesh".into());
        }
        let label = match (&stored, old.stash.is_some()) {
            (None, false) => return Ok(()),
            (None, true) => "Clear Stash",
            (Some(_), true) => "Update Stash",
            (Some(_), false) => "Stash",
        };
        let before = self.scene.clone();
        let target = self.scene.item_mut(r.item).expect("checked");
        target.mesh_stack.as_mut().expect("checked").ops[i].stash = stored;
        self.record(label.into(), before);
        Ok(())
    }
}

/// The mesh step `i` of `item`'s stack receives, as things are now: the
/// Base Mesh, or the result of the steps below it. A failed step below
/// refuses, as Freeze does: its pass-through isn't worth keeping.
fn mesh_coming_in(
    e: &Editor,
    item: &crate::Item,
    stack: &MeshStack,
    i: usize,
) -> Result<Shared<Mesh>> {
    if i == 0 {
        return Ok(item.mesh.shared().clone());
    }
    let probe = crate::ItemData {
        mesh_stack: Some(MeshStack {
            ops: stack.ops[..i].to_vec(),
            next_id: stack.next_id,
            layout: Default::default(),
        }),
        ..crate::ItemData::clone(item)
    };
    let evaluated = e
        .mesh_stack
        .current(&e.scene, &crate::Item::from(probe))
        .ok_or("Stash couldn't evaluate the steps below it")?;
    let failed = evaluated
        .statuses
        .iter()
        .enumerate()
        .find_map(|(n, s)| match s {
            OpStatus::Failed(reason) => Some((n, reason)),
            _ => None,
        });
    if let Some((n, reason)) = failed {
        return Err(format!(
            "Can't stash: {} failed ({reason}). Fix it, turn it off or delete it first",
            stack.ops[n].kind.label()
        ));
    }
    Ok(evaluated.mesh)
}
