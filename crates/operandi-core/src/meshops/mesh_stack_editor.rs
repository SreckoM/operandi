//! Mesh Stack commands on the editor: add, delete, move, enable, set values,
//! select rows, Select by Index, Freeze, Edit Base Mesh (mesh_stack.rs has the
//! data and evaluation). Every stack edit is one undo step of recipe and
//! Base Mesh (SAFE-13); evaluation never records undo.
use crate::mesh_stack::{MeshOp, MeshStack, OpKind, OpStatus, SelectByIndex};
use crate::meshop_selection::{SelKind, SelOp};
use crate::meshop_selection_items::SelLink;
use crate::meshop_types::SelElement;
use crate::{Editor, Mode, Result};

/// An op in a stack: its mesh item and its id there. Scripts write it
/// `op:<item>:<op>` (ops aren't scene items in Operandi).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct OpRef {
    pub item: u64,
    pub op: u64,
}
impl OpRef {
    pub fn parse(text: &str) -> Option<Self> {
        let rest = text.trim().strip_prefix("op:")?;
        let (item, op) = rest.split_once(':')?;
        Some(Self {
            item: item.trim().parse().ok()?,
            op: op.trim().parse().ok()?,
        })
    }
    pub fn text(self) -> String {
        format!("op:{}:{}", self.item, self.op)
    }
}

/// Select by Index buttons (MO-53).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IndexEdit {
    Set,
    Clear,
    Add,
    Remove,
}
impl IndexEdit {
    pub fn parse(word: &str) -> Option<Self> {
        Some(match word.trim() {
            "set" | "0" => Self::Set,
            "clear" | "1" => Self::Clear,
            "add" | "2" => Self::Add,
            "remove" | "3" => Self::Remove,
            _ => return None,
        })
    }
}

/// The selected row of the Mesh Operations list: an op, or the item's Base
/// Mesh row (`op: None`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OpRow {
    pub item: u64,
    pub op: Option<u64>,
}

/// SAFE-05: what a direct tool says on a mesh with a stack (Q1).
pub const DIRECT_EDIT_REFUSED: &str =
    "This mesh has a Mesh Stack: use Edit Base Mesh to edit its Base Mesh, or Freeze the stack";

/// Group edits name the group itself, never a group inside it.
pub(crate) const NESTED_GROUP_EDIT: &str = "A group's rows are edited through that group";
/// Why a group can't take a row (MSS-81).
pub(crate) const GROUP_LOOP: &str =
    "A selection group can't hold itself, directly or through another group";

/// One change to an op's selection ops.
#[derive(Clone, Debug, PartialEq)]
pub enum SelOpEdit {
    Add(SelOp),
    /// Link selection item `id`, already in the scene, on top with a new
    /// row's settings (MSS-20/21: Existing in the Add browser).
    Link(u64),
    /// Replace the `n`th (bottom = 0).
    Set(usize, SelOp),
    Remove(usize),
    /// Move the `n`th to position `to` (bottom = 0); the order matters for
    /// Subtract and Multiply (#19).
    Move(usize, usize),
    /// The same edit on selection group `id`'s own rows (MSS-80..82),
    /// made through the op it shows under. Not nested.
    InGroup(u64, Box<SelOpEdit>),
    /// Wraps rows `rows` (bottom = 0) of a list (the op's own rows when
    /// `None`, else group `Some(id)`'s) in a new group, in place
    /// (meshop_group_rows.rs).
    Group(Option<u64>, Vec<usize>),
    /// Puts group row `n` of a list back as the group's own rows, in place.
    Ungroup(Option<u64>, usize),
    /// Moves rows `rows` of list `from` to before row `at` of list `to`
    /// (as `to` is now; its length = on top), keeping their order.
    Transfer {
        from: Option<u64>,
        rows: Vec<usize>,
        to: Option<u64>,
        at: usize,
    },
}

impl Editor {
    /// The elements of kind `element` selected on mesh `item` (its Base
    /// Mesh), numbered as the op's Selection input numbers them (edges as
    /// `Mesh::edges`), with that mesh's count of them; `None` unless the
    /// selection mode matches.
    fn picked_on(&self, item: u64, element: SelElement) -> Option<(Vec<u32>, u32)> {
        let sel = &self.scene.selection;
        if sel.item != Some(item) {
            return None;
        }
        let mesh = &self.scene.item(item)?.mesh;
        let mut picked: Vec<u32> = match (element, sel.mode) {
            (SelElement::Polygon, Mode::Polygon) => sel.faces.to_vec(),
            (SelElement::Point, Mode::Vertex) => sel.vertices.to_vec(),
            (SelElement::Edge, Mode::Edge) => {
                let edges = mesh.edges();
                sel.edges
                    .iter()
                    .filter_map(|&(a, b)| edges.binary_search(&(a.min(b), a.max(b))).ok())
                    .map(|i| i as u32)
                    .collect()
            }
            _ => return None,
        };
        picked.sort_unstable();
        picked.dedup();
        Some((picked, element.count(mesh) as u32))
    }
    pub(crate) fn stack_item(&self, item: u64) -> Result<&crate::Item> {
        self.scene
            .item(item)
            .filter(|i| i.takes_mesh_stack())
            .ok_or_else(|| "That mesh item doesn't exist".to_string())
    }
    pub(crate) fn op_index(&self, r: OpRef) -> Result<usize> {
        self.stack_item(r.item)?
            .mesh_stack
            .as_ref()
            .and_then(|s| s.index_of(r.op))
            .ok_or_else(|| "That mesh operation doesn't exist".to_string())
    }
    fn stack_mut(&mut self, item: u64) -> &mut MeshStack {
        let item = self.scene.item_mut(item).expect("checked by the caller");
        item.mesh_stack.get_or_insert_with(Default::default)
    }
    /// MO-23, SAFE-07: an edit whose op links would make a loop is undone
    /// (the scene goes back to `before`) and refused.
    pub(crate) fn refuse_loop(&mut self, before: &crate::Scene) -> Result<()> {
        let Some((item, _)) = crate::mesh_stack::find_loop(&self.scene) else {
            return Ok(());
        };
        let name = self
            .scene
            .item(item)
            .map_or_else(String::new, |i| i.name.clone());
        self.scene = before.clone();
        Err(format!(
            "That would make a dependency loop: {name} would end up reading its own result"
        ))
    }
    /// An empty stack is no stack: the mesh is a plain mesh again.
    fn drop_empty_stack(&mut self, item: u64) {
        if let Some(i) = self.scene.item_mut(item)
            && i.mesh_stack.as_ref().is_some_and(|s| s.ops.is_empty())
        {
            i.mesh_stack = None;
        }
    }

    /// `meshop.create type:<id>` (MO-15, MO-18, MO-20): adds an op to the
    /// selected mesh, directly above the selected row (on top when the
    /// mesh or nothing in its stack is selected), and selects it.
    pub(crate) fn meshop_create(&mut self, type_id: &str) -> Result<()> {
        self.require_idle()?;
        // #320: a MeshBlend op on its own mesh has no sources and blanks
        // that mesh. Add Operator ▸ MeshBlend makes a MeshBlend Item from
        // the selected meshes instead, the same as MeshBlend ▸ New.
        if type_id == crate::meshblend::MESHBLEND_OP {
            return self.meshblend_new();
        }
        let kind = OpKind::new(type_id)?;
        let item = self
            .stack_owner()
            .ok_or("Select a mesh item to add a mesh operation to")?;
        // GS-Q2, VDB-Q2: splat and volume stacks take deformers only
        // (splat_stack.rs, volume_stack.rs).
        if item.deformers_only() && !crate::splat_stack::takes_op(type_id) {
            return Err(crate::splat_stack::NOT_A_DEFORMER.into());
        }
        let id = item.id;
        let len = item.mesh_stack.as_ref().map_or(0, |s| s.ops.len());
        let at = match self.meshop_row.filter(|r| r.item == id) {
            Some(OpRow { op: None, .. }) => 0,
            Some(OpRow { op: Some(op), .. }) => item
                .mesh_stack
                .as_ref()
                .and_then(|s| s.index_of(op))
                .map_or(len, |i| i + 1),
            None => len,
        };
        // MO-20 auto-capture: the components selected on the mesh become a
        // Select by Index. #19: in the kind the op picks (polygons, edges or
        // points), from the matching selection mode.
        let element = kind
            .def()
            .map_or(SelElement::Polygon, |d| d.selection_element());
        // MSS-40/41: a selection made on the stack's geometry is captured
        // when it was made at the level the new op reads (its input), and
        // then cleared (MSS-42). A Base Mesh selection (Edit Base Mesh, or a
        // mesh without a stack yet) numbers the Base Mesh, so it's captured
        // only when the op's input is the Base Mesh (MOQ-01).
        let on_stack = self.stack_level(id).is_some();
        let mut note = None;
        let picked = if !kind.takes_selection() {
            None
        } else if on_stack {
            self.picked_on_stack(id, element, at).unwrap_or_else(|n| {
                note = Some(n);
                None
            })
        } else if at == 0 {
            self.picked_on(id, element)
        } else {
            None
        };
        let captured = picked
            .filter(|(p, _)| !p.is_empty())
            .map(|(polygons, made_on)| SelKind::Index {
                index: SelectByIndex {
                    polygons,
                    made_on: None,
                }
                .text(),
                made_on: Some(made_on),
            });
        // The other items selected with it (BOP-10: Boolean's driver).
        let kind = match (&kind, kind.def()) {
            (OpKind::Op { type_id, values }, Some(def)) => {
                let picked: Vec<u64> = self
                    .scene
                    .selected_items()
                    .into_iter()
                    .filter(|&i| i != id)
                    .collect();
                let mut values = values.clone();
                def.created_in(&mut values, &picked, &self.scene, id);
                // MSF-01: falloffs go in an op's own Tool Chain now.
                if type_id == crate::meshop_tool_pipe::FALLOFF_ID {
                    return Err(
                        "Falloff steps are retired: add a falloff to the operation it \
                                should shape (meshop.falloffAdd)"
                            .into(),
                    );
                }
                OpKind::Op {
                    type_id: type_id.clone(),
                    values,
                }
            }
            _ => kind,
        };
        let label = format!("Add {}", kind.label());
        let before = self.scene.clone();
        if captured.is_some() && on_stack {
            self.scene.selection.on_stack = None;
        }
        // MSS-01: the captured numbers are a Select by Index item of their
        // own, linked as the op's bottom row.
        let selection: Vec<SelLink> = captured
            .map(|k| SelLink::new(self.scene.selection_items.add(k)))
            .into_iter()
            .collect();
        let stack = self.stack_mut(id);
        let op = stack.next_id;
        stack.next_id += 1;
        stack.ops.insert(
            at,
            MeshOp {
                name: None,
                id: op,
                enabled: true,
                kind,
                selection,
                falloffs: Vec::new(),
                stash: None,
                unplugged: false,
            },
        );
        // A kit op's defaults could already name items (SAFE-07).
        self.refuse_loop(&before)?;
        self.attach_effector(id, op, &before)?;
        self.meshop_row = Some(OpRow {
            item: id,
            op: Some(op),
        });
        self.record(label, before);
        if let Some(note) = note {
            self.stack_selection_note = Some(note.into());
        }
        Ok(())
    }

    /// `item.delete item:<op>` (MO-21).
    pub(crate) fn meshop_delete(&mut self, ops: &[OpRef]) -> Result<()> {
        self.require_idle()?;
        for &r in ops {
            self.op_index(r)?;
        }
        let before = self.scene.clone();
        for &r in ops {
            let stack = self.stack_mut(r.item);
            stack.ops.retain(|o| o.id != r.op);
            self.drop_empty_stack(r.item);
            if self.meshop_row
                == Some(OpRow {
                    item: r.item,
                    op: Some(r.op),
                })
            {
                self.meshop_row = Some(OpRow {
                    item: r.item,
                    op: None,
                });
            }
        }
        let label = if ops.len() == 1 {
            "Delete Mesh Operation"
        } else {
            "Delete Mesh Operations"
        };
        self.record(label.into(), before);
        Ok(())
    }

    /// `item.parent item:<op> position:<n>` (MO-21): moves an op to
    /// position `n` in evaluation order (0 runs first, right above the Base
    /// Mesh).
    pub(crate) fn meshop_move(&mut self, r: OpRef, position: usize) -> Result<()> {
        self.require_idle()?;
        let from = self.op_index(r)?;
        let before = self.scene.clone();
        let stack = self.stack_mut(r.item);
        let to = position.min(stack.ops.len() - 1);
        if to == from {
            return Ok(());
        }
        let op = stack.ops.remove(from);
        stack.ops.insert(to, op);
        self.record("Move Mesh Operation".into(), before);
        Ok(())
    }

    /// `deformer.enable deformer:<op> enable:<bool>` (MO-12 eye).
    pub(crate) fn meshop_enable(&mut self, r: OpRef, on: bool) -> Result<()> {
        self.require_idle()?;
        let i = self.op_index(r)?;
        let before = self.scene.clone();
        let stack = self.stack_mut(r.item);
        if stack.ops[i].enabled == on {
            return Ok(());
        }
        stack.ops[i].enabled = on;
        self.refuse_loop(&before)?;
        self.record(
            if on {
                "Enable Mesh Operation"
            } else {
                "Disable Mesh Operation"
            }
            .into(),
            before,
        );
        Ok(())
    }

    /// `item.channel <name> <value> item:<op>`: sets op values. A drag
    /// folds into one step through `undo_fold` (SAFE-13).
    pub(crate) fn meshop_set(
        &mut self,
        r: OpRef,
        values: &serde_json::Map<String, serde_json::Value>,
    ) -> Result<()> {
        self.require_idle()?;
        let i = self.op_index(r)?;
        let next = self
            .stack_item(r.item)?
            .mesh_stack
            .as_ref()
            .expect("checked")
            .ops[i]
            .kind
            .with_values(values)?;
        let before = self.scene.clone();
        let stack = self.stack_mut(r.item);
        if stack.ops[i].kind == next {
            return Ok(());
        }
        let label = format!("{} Values", next.label());
        let was = std::mem::replace(&mut stack.ops[i].kind, next);
        // MFP-05: new Lattice Divisions make its control locators over.
        if let Err(e) = crate::meshop_lattice::refit_controls(&mut self.scene, r.item, r.op, &was)
            .and_then(|_| {
                // EFX-01: settings set by their names move to the effector.
                crate::meshops::meshop_effector_settings::flush(&mut self.scene, r.item, r.op)
            })
        {
            self.scene = before;
            return Err(e);
        }
        self.refuse_loop(&before)?;
        self.record(label, before);
        Ok(())
    }

    /// `select.item <op>`: the selected row (list state, not undone).
    pub(crate) fn meshop_select(&mut self, row: Option<OpRow>) -> Result<()> {
        if let Some(row) = row {
            let item = self.stack_item(row.item)?;
            if let Some(op) = row.op
                && item
                    .mesh_stack
                    .as_ref()
                    .and_then(|s| s.index_of(op))
                    .is_none()
            {
                return Err("That mesh operation doesn't exist".into());
            }
        }
        self.meshop_row = row;
        // MFP-16: picking a row while an effector is selected goes back to
        // the row's mesh, so Properties shows the row again.
        if let Some(r) = row
            && self.scene.active().is_some_and(|a| a.is_effector())
        {
            self.scene.select_item(Some(r.item));
        }
        // MSS-94: picking an op row doesn't pick its selection rows.
        self.sel_row = None;
        // MSS-107: the Base Mesh row is Edit Base Mesh; picking an op
        // row of that mesh leaves it.
        if let Some(OpRow { item, op: Some(_) }) = row {
            self.leave_base_edit(item);
        }
        Ok(())
    }

    /// Ends Edit Base Mesh on `item` when it is on: another row of its
    /// list was picked (MSS-107).
    fn leave_base_edit(&mut self, item: u64) {
        if self.base_edit == Some(item) {
            self.base_edit = None;
        }
    }

    /// Picks selection row `row` (op, row) of the Mesh Operations list,
    /// alone or with its op (MSS-94); `None` lets go of it. List state
    /// like [`Self::meshop_row`]: no undo step.
    pub fn meshop_select_row(&mut self, row: Option<(OpRef, usize)>, with_op: bool) -> Result<()> {
        if let Some((r, n)) = row {
            let i = self.op_index(r)?;
            let rows = self
                .stack_item(r.item)?
                .mesh_stack
                .as_ref()
                .map_or(0, |s| s.ops[i].selection.len());
            if n >= rows {
                return Err("That selection row doesn't exist".into());
            }
            self.meshop_row = with_op.then_some(OpRow {
                item: r.item,
                op: Some(r.op),
            });
            self.leave_base_edit(r.item);
        }
        self.sel_row = row;
        Ok(())
    }

    /// MSS-90..92: what the picked selection row shows: the combined
    /// result of its op's rows from the bottom up to and including it,
    /// numbered on the op's input (the level it selects on), as (mesh,
    /// kind, elements). A result that is the whole mesh (no row counts,
    /// MSS-12/13) shows nothing (*provisional*, MSS-Q15).
    pub fn sel_row_result(&self) -> Option<(u64, SelElement, Vec<u32>)> {
        let (r, n) = self.picked_sel_row()?;
        let stack = self.scene.item(r.item)?.mesh_stack.as_ref()?;
        let op = &stack.ops[stack.index_of(r.op)?];
        let element = op
            .kind
            .def()
            .map_or(SelElement::Polygon, |d| d.selection_element());
        let rows: Vec<SelOp> = op.selection_rows(&self.scene.selection_items)[..=n]
            .iter()
            .flatten()
            .cloned()
            .collect();
        let level = self.stack_level(r.item)?;
        // #731: with the lower ops' named groups, as the stack resolves
        // the rows, or Select by Previous Operation finds none.
        let mesh = self.stack_level_mesh_with_groups(r.item, level)?;
        let scene = self.stack_scene();
        let world = scene.world_matrix(r.item).ok()?;
        let picked = crate::meshop_selection::resolve_in(&rows, &mesh, element, world).ok()?;
        Some((r.item, element, picked.unwrap_or_default()))
    }

    /// The selection row picked in the list while it still exists.
    pub fn picked_sel_row(&self) -> Option<(OpRef, usize)> {
        let (r, n) = self.sel_row?;
        let stack = self.scene.item(r.item)?.mesh_stack.as_ref()?;
        let op = &stack.ops[stack.index_of(r.op)?];
        (n < op.selection.len()).then_some((r, n))
    }

    /// `selop.selection mode:<set|clear|add|remove> item:<op>` (MO-53,
    /// MSS-43): edits the op's Select by Index (its bottom-most Select by
    /// Index row) from the elements selected on its mesh. Set and Add make
    /// one, as the bottom row, when the op has none. Clear empties it, so
    /// it acts as if it weren't there (MSS-13). The numbers live on the
    /// selection item, so every op sharing it follows (MSS-21).
    pub(crate) fn meshop_index(&mut self, r: OpRef, edit: IndexEdit) -> Result<()> {
        self.require_idle()?;
        let i = self.op_index(r)?;
        let op = &self
            .stack_item(r.item)?
            .mesh_stack
            .as_ref()
            .expect("checked")
            .ops[i];
        if !op.kind.takes_selection() {
            return Err(format!("{} has no Selection input", op.kind.label()));
        }
        let element = op
            .kind
            .def()
            .map_or(SelElement::Polygon, |d| d.selection_element());
        let is_index = |l: &crate::meshop_selection_items::SelLink| {
            l.view(&self.scene.selection_items)
                .is_some_and(|v| matches!(v.kind, SelKind::Index { .. }))
        };
        // MSS-97: the picked Select by Index row; scripts with none picked
        // edit the op's bottom-most one (MSS-Q04).
        let row = match self.picked_sel_row() {
            Some((p, n)) if p == r && is_index(&op.selection[n]) => Some(n),
            _ => op.selection.iter().position(is_index),
        };
        // MSS-43: on the stack's geometry, the selection made at the op's
        // input (the row below it); in Edit Base Mesh, the Base Mesh's.
        let (picked, made_on) = if self.stack_level(r.item).is_some() {
            match self.picked_on_stack(r.item, element, i) {
                Ok(p) => p.unwrap_or_default(),
                Err(_) if edit == IndexEdit::Clear => Default::default(),
                Err(_) => {
                    return Err(format!(
                        "Those {} were selected on another row: select them with the row below \
                         this operation selected",
                        element.plural()
                    ));
                }
            }
        } else {
            self.picked_on(r.item, element).unwrap_or_default()
        };
        if edit != IndexEdit::Clear && picked.is_empty() {
            return Err(format!(
                "Select {} first, with the row below this operation selected (or in Edit Base Mesh)",
                element.plural()
            ));
        }
        let (current, current_made_on) =
            match row.and_then(|n| op.selection[n].view(&self.scene.selection_items)) {
                Some(SelOp {
                    kind: SelKind::Index { index, made_on },
                    ..
                }) => (
                    SelectByIndex::parse(&index).unwrap_or_default().polygons,
                    made_on,
                ),
                _ => (Vec::new(), None),
            };
        if row.is_none() && matches!(edit, IndexEdit::Clear | IndexEdit::Remove) {
            return Ok(());
        }
        let mut polygons = current.clone();
        match edit {
            IndexEdit::Set => polygons = picked,
            IndexEdit::Clear => polygons.clear(),
            IndexEdit::Add => polygons.extend(picked),
            IndexEdit::Remove => polygons.retain(|f| !picked.contains(f)),
        }
        polygons.sort_unstable();
        polygons.dedup();
        let made_on = if edit == IndexEdit::Clear {
            None
        } else {
            Some(made_on)
        };
        if row.is_some() && polygons == current && made_on == current_made_on {
            return Ok(());
        }
        let kind = SelKind::Index {
            index: SelectByIndex {
                polygons,
                made_on: None,
            }
            .text(),
            made_on,
        };
        let before = self.scene.clone();
        match row {
            Some(n) => {
                let link = &mut self.stack_mut(r.item).ops[i].selection[n];
                match link.legacy.as_deref_mut() {
                    Some(k) => *k = kind,
                    None => {
                        let id = link.item;
                        self.scene
                            .selection_items
                            .get_mut(id)
                            .expect("viewed above")
                            .kind = kind;
                    }
                }
            }
            None => {
                let id = self.scene.selection_items.add(kind);
                self.stack_mut(r.item).ops[i]
                    .selection
                    .insert(0, SelLink::new(id));
            }
        }
        self.record("Select by Index".into(), before);
        Ok(())
    }

    /// `selop.create` / `selop.edit` (MO-50..53, MSS-01/14): one undo step.
    /// Rows count from the bottom (0) over all of the op's selection rows.
    /// Add makes a new selection item linked on top; Set changes the row's
    /// own settings and its item's values (an item shared with other ops
    /// changes for them too, MSS-21); Remove takes only the link out
    /// (MSS-22). A Select by Previous Operation must name an op lower in
    /// the same stack (PG-02).
    pub(crate) fn meshop_selop(&mut self, r: OpRef, edit: SelOpEdit) -> Result<()> {
        if let SelOpEdit::InGroup(group, inner) = edit {
            return self.meshop_group_selop(r, group, *inner);
        }
        if edit.moves_rows() {
            return self.meshop_sel_rows(r, edit);
        }
        self.require_idle()?;
        let i = self.op_index(r)?;
        let stack = self
            .stack_item(r.item)?
            .mesh_stack
            .as_ref()
            .expect("checked");
        let op = &stack.ops[i];
        if !op.kind.takes_selection() {
            return Err(format!("{} has no Selection input", op.kind.label()));
        }
        let rows = op.selection.len();
        let missing = || "That selection operation doesn't exist".to_string();
        let before = self.scene.clone();
        let label = match edit {
            SelOpEdit::Add(mut s) => {
                crate::meshop_selection_items::check_on(&stack.ops, i, &s.kind)?;
                // Select by Falloff takes a copy of the active falloff
                // when added, as the Falloff step does (TB-01).
                if let SelKind::Falloff { falloff, .. } = &mut s.kind
                    && falloff.is_none()
                {
                    *falloff = self.primitive_weights();
                }
                let label = format!("Add {}", s.kind.label());
                let id = self.scene.selection_items.add(s.kind.clone().stored());
                self.stack_mut(r.item).ops[i]
                    .selection
                    .push(SelLink::with_settings(id, &s));
                label
            }
            SelOpEdit::Link(id) => {
                let shared = self
                    .scene
                    .selection_items
                    .get(id)
                    .ok_or("That selection item doesn't exist")?;
                crate::meshop_selection_items::check_on(&stack.ops, i, &shared.kind)?;
                let label = format!("Link {}", shared.name);
                // A new row's settings for its kind (MSS-10).
                let row = SelLink::with_settings(id, &SelOp::new(shared.kind.clone()));
                self.stack_mut(r.item).ops[i].selection.push(row);
                label
            }
            SelOpEdit::Set(n, s) => {
                crate::meshop_selection_items::check_on(&stack.ops, i, &s.kind)?;
                let link = op.selection.get(n).ok_or_else(missing)?;
                let current = link
                    .view(&self.scene.selection_items)
                    .ok_or("That selection operation's item is gone")?;
                if current == s {
                    return Ok(());
                }
                if let SelKind::Group { rows, .. } = &s.kind
                    && self.scene.selection_items.would_loop(link.item, rows)
                {
                    return Err(GROUP_LOOP.into());
                }
                // The kind check for every op sharing the item.
                if link.legacy.is_none() {
                    for user in self.scene.selection_item_users(link.item) {
                        if let Some(ops) = self
                            .scene
                            .item(user.item)
                            .and_then(|i| i.mesh_stack.as_ref())
                            && let Some(at) = ops.index_of(user.op)
                        {
                            crate::meshop_selection_items::check_on(&ops.ops, at, &s.kind)?;
                        }
                    }
                }
                let link = &mut self.stack_mut(r.item).ops[i].selection[n];
                link.enable = s.enable;
                link.invert = s.invert;
                link.blend = s.blend;
                link.convert = s.convert;
                link.tight = s.tight;
                link.space = s.space;
                match link.legacy.as_deref_mut() {
                    Some(k) => *k = s.kind.stored(),
                    None => {
                        let id = link.item;
                        if let Some(item) = self.scene.selection_items.get_mut(id) {
                            item.kind = s.kind.stored();
                        }
                    }
                }
                "Selection Operation Values".into()
            }
            SelOpEdit::Remove(n) => {
                if n >= rows {
                    return Err(missing());
                }
                self.stack_mut(r.item).ops[i].selection.remove(n);
                "Remove Selection Operation".into()
            }
            SelOpEdit::InGroup(..)
            | SelOpEdit::Group(..)
            | SelOpEdit::Ungroup(..)
            | SelOpEdit::Transfer { .. } => return Err(NESTED_GROUP_EDIT.into()),
            SelOpEdit::Move(n, to) => {
                if n >= rows || to >= rows {
                    return Err(missing());
                }
                if n == to {
                    return Ok(());
                }
                let list = &mut self.stack_mut(r.item).ops[i].selection;
                let s = list.remove(n);
                list.insert(to, s);
                "Reorder Selection Operations".into()
            }
        };
        self.record(label, before);
        Ok(())
    }

    /// `deformer.freeze` (MO-74..77, SAFE-14): bakes `r` and every op below
    /// it into a new Base Mesh; the ops above stay live. With `duplicate`,
    /// the frozen copy is a new mesh item and the original keeps its whole
    /// stack. One undo step. Refused unless every op frozen ran cleanly.
    pub(crate) fn meshop_freeze(&mut self, r: OpRef, duplicate: bool) -> Result<()> {
        self.require_idle()?;
        let i = self.op_index(r)?;
        let item = self.stack_item(r.item)?.clone();
        let stack = item.mesh_stack.as_ref().expect("checked");
        let below = MeshStack {
            layout: Default::default(),
            ops: stack.ops[..=i].to_vec(),
            next_id: stack.next_id,
        };
        let probe = crate::ItemData {
            mesh_stack: Some(below),
            ..crate::ItemData::clone(&item)
        };
        let evaluated = self
            .mesh_stack
            .current(&self.scene, &crate::Item::from(probe))
            .ok_or("Freeze couldn't evaluate the stack")?;
        if let Some((n, reason)) =
            evaluated
                .statuses
                .iter()
                .enumerate()
                .find_map(|(n, s)| match s {
                    OpStatus::Failed(reason) => Some((n, reason)),
                    _ => None,
                })
        {
            return Err(format!(
                "Can't freeze: {} failed ({reason}). Fix it, turn it off or delete it first",
                stack.ops[n].kind.label()
            ));
        }
        let above: Vec<MeshOp> = stack.ops[i + 1..].to_vec();
        let next_id = stack.next_id;
        let rest = (!above.is_empty()).then_some(MeshStack {
            layout: Default::default(),
            ops: above,
            next_id,
        });
        let before = self.scene.clone();
        if duplicate {
            if self.scene.next_id >= u64::MAX - 1
                || self.scene.items.len() >= crate::MAX_SCENE_ITEMS
            {
                return Err("Scene item/identity budget exhausted".into());
            }
            let id = self.scene.next_id;
            self.scene.next_id += 1;
            let taken = |n: &str| self.scene.items.iter().any(|i| i.name == n);
            let name = crate::user_defaults::free_name(&item.name, taken);
            let copy = crate::ItemData {
                id,
                name,
                mesh: evaluated.mesh.clone().into(),
                mesh_stack: rest,
                elements: Default::default(),
                source_id: None,
                ..crate::ItemData::clone(&item)
            };
            let at = self
                .scene
                .item_index(r.item)
                .map_or(self.scene.items.len(), |p| p + 1);
            self.scene.items.insert(at, crate::Item::from(copy));
            self.scene.selection = crate::Selection {
                item: Some(id),
                mode: self.scene.selection.mode,
                ..Default::default()
            };
            self.meshop_row = None;
            self.record("Duplicate and Freeze".into(), before);
        } else {
            let target = self.scene.item_mut(r.item).expect("checked");
            target.mesh = evaluated.mesh.clone().into();
            target.mesh_stack = rest;
            // The frozen mesh is new topology; lock and hide sets numbered
            // the old Base Mesh.
            target.elements = Default::default();
            if self.scene.selection.item == Some(r.item) {
                self.scene.selection.vertices.clear();
                self.scene.selection.edges.clear();
                self.scene.selection.faces.clear();
            }
            self.meshop_row = None;
            if self.base_edit == Some(r.item) && !self.scene_has_stack(r.item) {
                self.base_edit = None;
            }
            self.record("Freeze".into(), before);
        }
        Ok(())
    }

    /// `mesh.freeze`: freezes the selected mesh's whole stack.
    pub(crate) fn meshop_freeze_all(&mut self) -> Result<()> {
        let item = self
            .scene
            .active()
            .ok_or("Select a mesh with a Mesh Stack to freeze")?;
        let top = item
            .mesh_stack
            .as_ref()
            .and_then(|s| s.ops.last())
            .ok_or("This mesh has no Mesh Stack to freeze")?;
        let r = OpRef {
            item: item.id,
            op: top.id,
        };
        self.meshop_freeze(r, false)
    }

    fn scene_has_stack(&self, item: u64) -> bool {
        self.scene
            .items
            .iter()
            .any(|i| i.id == item && i.mesh_stack.is_some())
    }

    /// `deformer.selectBaseMesh item:<id> select:<bool>` (MO-27): direct
    /// tools edit this mesh's Base Mesh, drawn with its result ghosted.
    pub(crate) fn meshop_edit_base(&mut self, item: u64, on: bool) -> Result<()> {
        if on {
            if !self.scene_has_stack(item) {
                return Err("Only a mesh with a Mesh Stack has a Base Mesh to edit".into());
            }
            self.base_edit = Some(item);
            self.meshop_row = Some(OpRow { item, op: None });
            self.sel_row = None;
            // MSS-106: Edit Base Mesh turns the stack's Ghosted view on.
            self.ghost_off.remove(&item);
            // MSS-107: it leaves a component mode on, so the user can
            // select and model straight away.
            let mode = match self.scene.selection.mode {
                crate::Mode::Item | crate::Mode::Center | crate::Mode::Pivot => {
                    crate::Mode::Polygon
                }
                m => m,
            };
            if self.scene.selection.item != Some(item) || mode != self.scene.selection.mode {
                self.scene.selection = crate::Selection {
                    item: Some(item),
                    mode,
                    ..Default::default()
                };
            }
        } else if self.base_edit == Some(item) {
            self.base_edit = None;
        }
        Ok(())
    }

    /// A failed command on a mesh shown by its stack's result: the tool
    /// saw the Base Mesh, so say how to reach it (SAFE-05).
    pub(crate) fn explain_mesh_stack_error(&self, error: String, stack_command: bool) -> String {
        let procedural = self
            .scene
            .active()
            .is_some_and(|i| i.mesh_stack.is_some() && self.base_edit != Some(i.id));
        if stack_command || !procedural || error.contains(DIRECT_EDIT_REFUSED) {
            error
        } else {
            format!("{error}. {DIRECT_EDIT_REFUSED}")
        }
    }

    /// Run after every command but Undo/Redo (identity_editor.rs). SAFE-05:
    /// a command other than a stack edit may not change the mesh of an item
    /// with a stack, unless that item is in Edit Base Mesh. SAFE-06: items
    /// shown by their result keep no component selection. Stale list and
    /// Edit Base Mesh state is cleared.
    pub(crate) fn guard_mesh_stack(
        &mut self,
        initial: &crate::Scene,
        stack_command: bool,
    ) -> Result<()> {
        if !stack_command {
            for (_, item, old) in self.scene.items_changed_from(initial) {
                let procedural = item.mesh_stack.is_some() || old.mesh_stack.is_some();
                if procedural
                    && self.base_edit != Some(item.id)
                    && !crate::Shared::same(old.mesh.shared(), item.mesh.shared())
                    && *old.mesh != *item.mesh
                    // Weight maps are the skin's input, not its geometry:
                    // painting them is allowed (SK-41, skin.rs).
                    && !crate::skin::weights_only(&old.mesh, &item.mesh)
                {
                    return Err(DIRECT_EDIT_REFUSED.into());
                }
            }
        }
        self.settle_mesh_stack();
        Ok(())
    }

    /// Clears list and Edit Base Mesh state that no longer fits the scene,
    /// and component selection of items shown by their result.
    pub(crate) fn settle_mesh_stack(&mut self) {
        if let Some(id) = self.base_edit
            && !self.scene_has_stack(id)
        {
            self.base_edit = None;
        }
        if let Some(row) = self.meshop_row {
            let fits = self.scene.items.iter().any(|i| {
                i.id == row.item
                    && i.takes_mesh_stack()
                    && row.op.is_none_or(|op| {
                        i.mesh_stack
                            .as_ref()
                            .is_some_and(|s| s.index_of(op).is_some())
                    })
            });
            if !fits {
                self.meshop_row = None;
            }
        }
        let shown_by_result: Vec<u64> = self
            .scene
            .items
            .iter()
            .filter(|i| i.mesh_stack.is_some() && Some(i.id) != self.base_edit)
            // A skin keeps every point: its points stay selectable for the
            // weight tools (SK-42).
            .filter(|i| !i.mesh_stack.as_ref().is_some_and(crate::skin::only_skin))
            .map(|i| i.id)
            .collect();
        for id in shown_by_result {
            let s = &mut self.scene.selection;
            if s.item == Some(id) {
                s.vertices.clear();
                s.edges.clear();
                s.faces.clear();
            }
            s.others.remove(&id);
        }
        // MSS-32: the selection on a stack's geometry.
        self.settle_stack_selection();
    }
}

/// Scripts (command_exec.rs): the Mesh Stack commands, and the item commands
/// the registry reuses for ops (`item.delete`, `item.parent`,
/// `item.channel`, `select.item` with `item:op:<item>:<op>`). `None` lets
/// the ordinary item command run.
pub(crate) fn script_command(
    e: &Editor,
    name: &str,
    a: &serde_json::Map<String, serde_json::Value>,
) -> Result<Option<crate::Command>> {
    use crate::Command;
    use crate::command_exec::{opt_bool, opt_str, opt_u64, req_str};
    let op_arg = |key: &str| -> Option<OpRef> { a.get(key)?.as_str().and_then(OpRef::parse) };
    let selected_op = || -> Result<OpRef> {
        match e.meshop_row {
            Some(OpRow { item, op: Some(op) }) => Ok(OpRef { item, op }),
            _ => Err("Select a mesh operation first".into()),
        }
    };
    let op_or_selected = |key: &str| -> Result<OpRef> {
        match a.get(key) {
            None | Some(serde_json::Value::Null) => selected_op(),
            Some(v) => v
                .as_str()
                .and_then(OpRef::parse)
                .ok_or_else(|| format!("{key} must be an op, written op:<item>:<op>")),
        }
    };
    // Selection and falloff rows (mesh_stack_row_scripts.rs).
    if let Some(cmd) = crate::meshops::mesh_stack_row_scripts::script_command(e, name, a)? {
        return Ok(Some(cmd));
    }
    Ok(Some(match name {
        "meshop.create" => {
            // mode, category and applyDefaultPreset are accepted, not
            // used yet (the preset browser isn't merged).
            Command::MeshOpCreate(req_str(a, "type")?.into())
        }
        "item.delete" => match op_arg("item") {
            Some(r) => Command::MeshOpDelete(vec![r]),
            None => return Ok(None),
        },
        "item.parent" => match op_arg("item") {
            Some(op) => Command::MeshOpMove {
                op,
                position: opt_u64(a, "position")?
                    .ok_or("position is required to move a mesh operation")?
                    as usize,
            },
            None => return Ok(None),
        },
        "select.item" => match a.get("item").and_then(|v| v.as_str()) {
            Some(text) => {
                // op:<item>:base selects the Base Mesh row.
                if let Some(item) = text
                    .strip_prefix("op:")
                    .and_then(|r| r.strip_suffix(":base"))
                    .and_then(|i| i.parse().ok())
                {
                    Command::MeshOpSelect(Some(OpRow { item, op: None }))
                } else {
                    let r =
                        OpRef::parse(text).ok_or("item must be an item id or op:<item>:<op>")?;
                    Command::MeshOpSelect(Some(OpRow {
                        item: r.item,
                        op: Some(r.op),
                    }))
                }
            }
            None => return Ok(None),
        },
        "item.channel" => match op_arg("item") {
            Some(op) => {
                let key = req_str(a, "name")?;
                let value = a
                    .get("value")
                    .filter(|v| !v.is_null())
                    .ok_or("value is required")?;
                // The command line gives numbers and booleans as text.
                let value = match value {
                    serde_json::Value::String(t) => serde_json::from_str(t)
                        .unwrap_or_else(|_| serde_json::Value::String(t.clone())),
                    v => v.clone(),
                };
                let mut values = serde_json::Map::new();
                values.insert(key.into(), value);
                Command::MeshOpSet { op, values }
            }
            None => return Ok(None),
        },
        "deformer.enable" => Command::MeshOpEnable {
            op: op_or_selected("deformer")?,
            on: opt_bool(a, "enable")?.unwrap_or(true),
        },
        "deformer.freeze" => Command::MeshOpFreeze {
            op: op_or_selected("deformer")?,
            duplicate: opt_bool(a, "duplicate")?.unwrap_or(false),
        },
        // Node graph plan 4.6 (NG-459, NG-462): the stack graph's layout
        // and its unplugged steps.
        "operandi.meshStack.place" => crate::meshops::stack_layout::place_command(e, a)?,
        "operandi.meshStack.unplug" => Command::MeshStackUnplug {
            op: op_or_selected("deformer")?,
            on: opt_bool(a, "unplugged")?.unwrap_or(true),
        },
        "deformer.stash" => crate::meshop_stash::stash_command(
            e,
            op_or_selected("deformer")?,
            opt_bool(a, "clear")?.unwrap_or(false),
        )?,
        "deformer.rebind" => {
            let op = op_or_selected("deformer")?;
            let stack = e
                .scene
                .item(op.item)
                .and_then(|it| it.mesh_stack.as_ref())
                .ok_or("The item has no Mesh Stack")?;
            let index = stack.index_of(op.op).ok_or("The mesh operation is gone")?;
            if stack.ops[index].kind.type_id() != crate::meshop_wrap::WRAP_ID {
                return Err("Only a Wrap mesh operation can be rebound".into());
            }
            let mut values = serde_json::Map::new();
            values.insert(
                "binding".into(),
                crate::meshop_wrap::bind(&e.scene, op.item, op.op)?,
            );
            Command::MeshOpSet { op, values }
        }
        "cable.simulate" => {
            crate::meshop_cable_sim::simulate_command(e, op_or_selected("deformer")?)?
        }
        "cable.assignSlots" => {
            crate::meshop_cable_geometry::assign_slots_command(e, op_or_selected("deformer")?)?
        }
        // Registry rev 3: the menu's Mirror and Array (a Clone Effector
        // with its generator).
        "mirror.clone.create" => Command::MeshOpCreate("mirror.clone.item".into()),
        "array.clone.create" => Command::MeshOpCreate("array.clone.item".into()),
        "mesh.freeze" => Command::MeshOpFreezeAll,
        "deformer.selectBaseMesh" => Command::MeshOpEditBase {
            item: match opt_u64(a, "item")? {
                Some(id) => id,
                None => e.scene.selection.item.ok_or("No active item")?,
            },
            on: opt_bool(a, "select")?.unwrap_or(true),
        },
        _ => {
            let _ = opt_str;
            return Ok(None);
        }
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Command;

    fn editor_with_mesh() -> (Editor, u64) {
        let mut e = Editor::default();
        e.scene.new_mesh().unwrap();
        let id = e.scene.items[0].id;
        (e, id)
    }
    fn ops(e: &Editor, id: u64) -> Vec<String> {
        e.scene
            .item(id)
            .and_then(|i| i.mesh_stack.as_ref())
            .map_or_else(Vec::new, |s| {
                s.ops.iter().map(|o| o.kind.type_id().to_string()).collect()
            })
    }
    fn result_faces(e: &Editor, id: u64) -> usize {
        let item = e.scene.item(id).unwrap();
        e.mesh_stack
            .current(&e.scene, item)
            .unwrap()
            .mesh
            .faces
            .len()
    }
    fn create(e: &mut Editor, t: &str) {
        e.dispatch(Command::MeshOpCreate(t.into())).unwrap();
    }
    fn top(e: &Editor, id: u64) -> OpRef {
        let item = e.scene.item(id).unwrap();
        OpRef {
            item: id,
            op: item.mesh_stack.as_ref().unwrap().ops.last().unwrap().id,
        }
    }

    #[test]
    fn add_lands_above_the_selected_row_and_undo_restores_the_stack() {
        let (mut e, id) = editor_with_mesh();
        create(&mut e, "prim.cube.item");
        create(&mut e, "pmodel.triangulate.item");
        assert_eq!(ops(&e, id), ["prim.cube.item", "pmodel.triangulate.item"]);
        // Base Mesh row selected: the new op goes right above it (MO-18).
        e.dispatch(Command::MeshOpSelect(Some(OpRow { item: id, op: None })))
            .unwrap();
        create(&mut e, "prim.sphere.item");
        assert_eq!(
            ops(&e, id),
            [
                "prim.sphere.item",
                "prim.cube.item",
                "pmodel.triangulate.item"
            ]
        );
        e.dispatch(Command::Undo).unwrap();
        assert_eq!(ops(&e, id), ["prim.cube.item", "pmodel.triangulate.item"]);
        e.dispatch(Command::Redo).unwrap();
        assert_eq!(
            ops(&e, id),
            [
                "prim.sphere.item",
                "prim.cube.item",
                "pmodel.triangulate.item"
            ]
        );
        // The Base Mesh is untouched by the ops (MO-01).
        assert!(e.scene.items[0].mesh.faces.is_empty());
    }

    #[test]
    fn no_mesh_selected_is_refused() {
        let mut e = Editor::default();
        assert!(
            e.dispatch(Command::MeshOpCreate("prim.cube.item".into()))
                .is_err()
        );
        let (mut e, _) = editor_with_mesh();
        assert!(e.dispatch(Command::MeshOpCreate("no.such".into())).is_err());
        assert!(e.scene.items[0].mesh_stack.is_none());
    }

    #[test]
    fn direct_tools_refuse_on_a_stack_unless_editing_the_base_mesh() {
        let (mut e, id) = editor_with_mesh();
        create(&mut e, "prim.cube.item");
        let before = e.scene.clone();
        let err = e
            .dispatch(Command::SubdividePolygons {
                options: Default::default(),
                times: 1,
            })
            .unwrap_err();
        assert!(err.contains(DIRECT_EDIT_REFUSED), "{err}");
        assert_eq!(e.scene, before, "nothing changed");
        // Edit Base Mesh: tools edit the Base Mesh (MO-27).
        e.dispatch(Command::MeshOpEditBase { item: id, on: true })
            .unwrap();
        e.scene.items[0].mesh = crate::cube_geometry(glam::DVec3::ZERO, glam::DVec3::ONE)
            .unwrap()
            .into();
        e.dispatch(Command::Mode(Mode::Polygon)).unwrap();
        e.dispatch(Command::SubdividePolygons {
            options: Default::default(),
            times: 1,
        })
        .unwrap();
        assert_eq!(e.scene.items[0].mesh.faces.len(), 24);
        // The stack runs on the edited Base Mesh: 24 + the Cube's 6.
        assert_eq!(result_faces(&e, id), 30);
    }

    #[test]
    fn freeze_bakes_below_keeps_above_and_undoes_in_one_step() {
        let (mut e, id) = editor_with_mesh();
        create(&mut e, "prim.cube.item");
        let cube = top(&e, id);
        create(&mut e, "pmodel.triangulate.item");
        let full = result_faces(&e, id);
        let before = e.scene.clone();
        e.dispatch(Command::MeshOpFreeze {
            op: cube,
            duplicate: false,
        })
        .unwrap();
        assert_eq!(
            e.scene.items[0].mesh.faces.len(),
            6,
            "the cube is the Base Mesh"
        );
        assert_eq!(ops(&e, id), ["pmodel.triangulate.item"]);
        assert_eq!(result_faces(&e, id), full, "same result");
        e.dispatch(Command::Undo).unwrap();
        assert_eq!(e.scene, before);
        // Freezing the top op leaves a plain mesh.
        e.dispatch(Command::MeshOpFreeze {
            op: top(&e, id),
            duplicate: false,
        })
        .unwrap();
        assert!(e.scene.items[0].mesh_stack.is_none());
        assert_eq!(e.scene.items[0].mesh.faces.len(), full);
    }

    #[test]
    fn duplicate_and_freeze_keeps_the_original_stack() {
        let (mut e, id) = editor_with_mesh();
        create(&mut e, "prim.cube.item");
        let r = top(&e, id);
        e.dispatch(Command::MeshOpFreeze {
            op: r,
            duplicate: true,
        })
        .unwrap();
        assert_eq!(e.scene.items.len(), 2);
        assert_eq!(ops(&e, id), ["prim.cube.item"]);
        let copy = &e.scene.items[1];
        assert!(copy.mesh_stack.is_none());
        assert_eq!(copy.mesh.faces.len(), 6);
        assert_eq!(e.scene.selection.item, Some(copy.id));
    }

    #[test]
    fn freeze_refuses_a_failed_op() {
        let (mut e, id) = editor_with_mesh();
        create(&mut e, "prim.cube.item");
        let r = top(&e, id);
        let mut bad = serde_json::Map::new();
        bad.insert("sizeX".into(), serde_json::json!(-0.0));
        bad.insert("sizeY".into(), serde_json::json!(0.0));
        bad.insert("sizeZ".into(), serde_json::json!(0.0));
        e.dispatch(Command::MeshOpSet { op: r, values: bad })
            .unwrap();
        // Three zero axes: the Cube kernel makes nothing, which is fine.
        assert!(
            e.dispatch(Command::MeshOpFreeze {
                op: r,
                duplicate: false
            })
            .is_ok()
        );
        let (mut e, id) = editor_with_mesh();
        create(&mut e, "prim.sphere.item");
        let r = top(&e, id);
        let mut bad = serde_json::Map::new();
        bad.insert("sides".into(), serde_json::json!(1));
        e.dispatch(Command::MeshOpSet { op: r, values: bad })
            .unwrap();
        let before = e.scene.clone();
        assert!(
            e.dispatch(Command::MeshOpFreeze {
                op: r,
                duplicate: false
            })
            .is_err()
        );
        assert_eq!(e.scene, before);
    }

    #[test]
    fn set_refuses_unknown_names_and_wrong_types() {
        let (mut e, id) = editor_with_mesh();
        create(&mut e, "poly.bevel.item");
        let r = top(&e, id);
        let mut v = serde_json::Map::new();
        v.insert("nope".into(), serde_json::json!(1));
        assert!(e.dispatch(Command::MeshOpSet { op: r, values: v }).is_err());
        let mut v = serde_json::Map::new();
        v.insert("shift".into(), serde_json::json!("big"));
        assert!(e.dispatch(Command::MeshOpSet { op: r, values: v }).is_err());
    }

    #[test]
    fn auto_capture_takes_the_base_selection() {
        let (mut e, id) = editor_with_mesh();
        e.scene.items[0].mesh = crate::cube_geometry(glam::DVec3::ZERO, glam::DVec3::ONE)
            .unwrap()
            .into();
        e.scene.selection.mode = Mode::Polygon;
        e.scene.selection.faces = vec![3, 1].into();
        create(&mut e, "pmodel.triangulate.item");
        let item = &e.scene.items[0];
        let op = &item.mesh_stack.as_ref().unwrap().ops[0];
        assert_eq!(
            op.index_numbers(&e.scene.selection_items).unwrap(),
            vec![1, 3]
        );
        assert_eq!(result_faces(&e, id), 8);
        // The mesh now shows its result: no component selection (SAFE-06).
        assert!(e.scene.selection.faces.is_empty());
    }

    #[test]
    fn clone_create_commands_and_channels_reach_effector_and_generator() {
        let (mut e, id) = editor_with_mesh();
        let none = serde_json::Map::new();
        create(&mut e, "prim.cube.item");
        crate::command_exec::run(&mut e, "mirror.clone.create", &none).unwrap();
        crate::command_exec::run(&mut e, "array.clone.create", &none).unwrap();
        assert_eq!(
            ops(&e, id),
            ["prim.cube.item", "mirror.clone.item", "array.clone.item"]
        );
        let mirror = OpRef {
            item: id,
            op: e.scene.items[0].mesh_stack.as_ref().unwrap().ops[1].id,
        };
        for (name, value) in [("axis", "1"), ("dist", "0.01")] {
            let mut a = serde_json::Map::new();
            a.insert("name".into(), name.into());
            a.insert("value".into(), value.into());
            a.insert("item".into(), mirror.text().into());
            crate::command_exec::run(&mut e, "item.channel", &a).unwrap();
        }
        let op = &e.scene.items[0].mesh_stack.as_ref().unwrap().ops[1];
        assert_eq!(op.kind.type_id(), "mirror.clone.item");
        assert_eq!(op.kind.values()["axis"], 1);
        assert_eq!(op.kind.values()["dist"], 0.01);
    }

    #[test]
    fn delete_move_enable() {
        let (mut e, id) = editor_with_mesh();
        create(&mut e, "prim.cube.item");
        let cube = top(&e, id);
        create(&mut e, "pmodel.triangulate.item");
        let tri = top(&e, id);
        e.dispatch(Command::MeshOpEnable { op: tri, on: false })
            .unwrap();
        assert_eq!(result_faces(&e, id), 6);
        e.dispatch(Command::MeshOpMove {
            op: tri,
            position: 0,
        })
        .unwrap();
        assert_eq!(ops(&e, id), ["pmodel.triangulate.item", "prim.cube.item"]);
        e.dispatch(Command::MeshOpDelete(vec![tri, cube])).unwrap();
        assert!(e.scene.items[0].mesh_stack.is_none());
        e.dispatch(Command::Undo).unwrap();
        assert_eq!(ops(&e, id), ["pmodel.triangulate.item", "prim.cube.item"]);
    }

    #[test]
    fn save_and_reopen_gives_the_same_result() {
        let (mut e, id) = editor_with_mesh();
        create(&mut e, "prim.cylinder.item");
        create(&mut e, "poly.bevel.item");
        create(&mut e, "mirror.clone.item");
        let bytes = crate::persistence::encode(&e.scene).unwrap();
        let back = crate::persistence::decode(&bytes).unwrap();
        assert_eq!(back, e.scene);
        let a = e.mesh_stack.current(&e.scene, &e.scene.items[0]).unwrap();
        let fresh = crate::mesh_stack::Runtime::default();
        let b = fresh.current(&back, back.item(id).unwrap()).unwrap();
        assert_eq!(*a.mesh, *b.mesh);
        // Mirror is a Clone Effector with a generator: native version 40.
        let doc: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(doc["version"], 40);
        // The result is not in the file (SAFE-03): only the empty Base Mesh.
        let text = String::from_utf8(bytes).unwrap();
        assert!(text.contains("\"mesh_ops\""));
        assert!(text.contains("\"prim.cylinder.item\""));
    }
}
