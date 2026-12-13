//! Reference items (USD roadmap step 4, #228): a file brought into the
//! scene as a link, not a copy.
//!
//! A Reference item is a Group Locator whose `Item::reference` names a
//! file. The scene file stores that path, never the file's contents, so a
//! referenced set or prop stays one copy on disk and shows its latest
//! version once reloaded. Paths are saved project-relative like every
//! other file path (project_paths.rs).
//!
//! The file's items are not document items. The evaluated scene
//! (`evaluate.rs`) adds them as children of the Reference item, with ids
//! from [`member_id`], for the viewport, renders and exports. They can't
//! be edited, picked one by one, or listed: a click on one selects the
//! Reference item (the app's `pick_reference_member`). Make Local turns
//! them into ordinary items, one undo step.
//!
//! Each file is read once and kept ([`content`]) until Reload drops it
//! ([`reload`]); [`changed_on_disk`] tells the app when the file on disk
//! is newer than what shows. A missing or unreadable file leaves the item
//! in place, showing nothing, and the scene still opens and saves.
//!
//! Provisional (#228): the referenced file's materials aren't merged into
//! the scene's shader tree, so its polygons use this scene's material of
//! the same name, else the default. Environments in the file are left
//! out (a scene has its own). Make Local brings the materials in.
use crate::Result;
use crate::preset::{Preset, PresetHeader, PresetKind};
use std::collections::HashMap;
use std::path::Path;

/// The undo step and menu entry for adding one.
pub const ADD_REFERENCE: &str = "Add Reference";
/// The undo step and button for Make Local.
pub const MAKE_LOCAL: &str = "Make Local";

pub use crate::item_reference::Reference;

/// Reference edits (`Command::Reference`), each one undo step.
#[derive(Clone, Debug, PartialEq)]
pub enum ReferenceEdit {
    /// Add a Reference item linking `file`, selected: a child of
    /// `parent`, or at the top of the scene when that's `None`, whatever
    /// was selected (a reference never lands inside another part).
    Add { file: String, parent: Option<u64> },
    /// Turn `item`'s referenced contents into ordinary items under it; it
    /// stays as a plain Group Locator.
    MakeLocal { item: u64 },
}

pub use crate::meshops::reference_files::{
    changed_on_disk, content, expand, member_id, member_reference, reload,
};

/// `reference.add`, `reference.reload` and `reference.makeLocal` without
/// a window (the bridge, scripts): `Some(Some(command))` to dispatch,
/// `Some(None)` when it ran here (Reload), `None` for another command.
pub fn script_command(
    e: &mut crate::Editor,
    name: &str,
    a: &serde_json::Map<String, serde_json::Value>,
) -> Result<Option<Option<crate::Command>>> {
    use crate::command_exec::{item_id, opt_str};
    let named = |e: &crate::Editor| -> Result<Option<(u64, String)>> {
        let Some(id) = item_id(a, "item")? else {
            return Ok(None);
        };
        let file = e
            .scene
            .item(id)
            .and_then(|i| i.reference.as_ref())
            .map(|r| r.file.clone())
            .ok_or(format!("Item {id} isn't a Reference item"))?;
        Ok(Some((id, file)))
    };
    Ok(Some(match name {
        "reference.add" => {
            let file = opt_str(a, "filename")?
                .ok_or("filename is required: the file to link")?
                .to_string();
            Some(crate::Command::Reference(ReferenceEdit::Add {
                file,
                parent: item_id(a, "parent")?,
            }))
        }
        "reference.makeLocal" => {
            let item = match named(e)? {
                Some((id, _)) => id,
                None => selected_references(e)
                    .first()
                    .map(|(id, _)| *id)
                    .ok_or("Select a Reference item to make local, or pass item")?,
            };
            Some(crate::Command::Reference(ReferenceEdit::MakeLocal { item }))
        }
        "reference.reload" => {
            for file in reload_files(e, named(e)?, opt_str(a, "filename")?)? {
                reload(&file);
            }
            // The shown scene changed: a caller polling `revision` (an
            // agent over the headless bridge) sees it. Not an undo step.
            e.revision = e.revision.wrapping_add(1);
            None
        }
        _ => return Ok(None),
    }))
}

/// The selected Reference items with their files.
pub fn selected_references(e: &crate::Editor) -> Vec<(u64, String)> {
    let scene = &e.scene;
    scene
        .selected_items()
        .into_iter()
        .filter_map(|id| scene.item(id))
        .filter_map(|i| i.reference.as_ref().map(|r| (i.id, r.file.clone())))
        .collect()
}

/// The files `reference.reload` reads again: one Reference item's
/// (`item`), one file (`filename`, which some Reference item must link),
/// else the selected Reference items', else every one's. Sorted, once
/// each; an error when there is none.
pub fn reload_files(
    e: &crate::Editor,
    item: Option<(u64, String)>,
    filename: Option<&str>,
) -> Result<Vec<String>> {
    let linked: Vec<String> = e
        .scene
        .items
        .iter()
        .filter_map(|i| i.reference.as_ref().map(|r| r.file.clone()))
        .collect();
    let mut files = match (item, filename) {
        (Some((_, file)), _) => vec![file],
        (None, Some(f)) => {
            if !linked.iter().any(|l| l == f) {
                return Err(format!("No Reference item links {f}"));
            }
            vec![f.to_string()]
        }
        (None, None) => {
            let selected: Vec<String> =
                selected_references(e).into_iter().map(|(_, f)| f).collect();
            if selected.is_empty() {
                linked
            } else {
                selected
            }
        }
    };
    files.sort();
    files.dedup();
    if files.is_empty() {
        return Err("No Reference item to reload".into());
    }
    Ok(files)
}

impl crate::Editor {
    /// `Command::Reference`.
    pub(crate) fn reference_edit(&mut self, edit: ReferenceEdit) -> Result<()> {
        self.require_idle()?;
        match edit {
            ReferenceEdit::Add { file, parent } => self.add_reference(file, parent),
            ReferenceEdit::MakeLocal { item } => self.make_reference_local(item),
        }
    }

    fn add_reference(&mut self, file: String, parent: Option<u64>) -> Result<()> {
        if file.trim().is_empty() {
            return Err("Choose a file to reference".into());
        }
        if let Some(p) = parent
            && self.scene.item(p).is_none()
        {
            return Err(format!("No item {p} to put the Reference item under"));
        }
        // A file that can't be read is refused now, not added as missing.
        reload(&file);
        content(&file)?;
        let name = Path::new(&file)
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .filter(|s| !s.is_empty());
        let before = self.scene.clone();
        let render_camera = self.scene.render_camera();
        let name = name.map(|n| self.scene.free_name(&n));
        let id = self.scene.add_group_locator_named(name)?;
        if let Some(item) = self.scene.item_mut(id) {
            item.reference = Some(Box::new(Reference { file }));
        }
        // At the end of the list, at the top level; then under `parent`,
        // where the file's contents take the parent's place in the world.
        self.scene.place_new_item(None, render_camera);
        if parent.is_some()
            && let Err(e) = self.scene.set_parent(id, parent, false)
        {
            self.scene = before;
            return Err(e);
        }
        self.scene.select_item(Some(id));
        self.next_item_id = self.next_item_id.max(self.scene.next_id);
        self.record(ADD_REFERENCE.into(), before);
        Ok(())
    }

    fn make_reference_local(&mut self, id: u64) -> Result<()> {
        let file = self
            .scene
            .item(id)
            .and_then(|i| i.reference.as_ref())
            .map(|r| r.file.clone())
            .ok_or("Select a Reference item to make local")?;
        let mut source = (*content(&file)?).clone();
        // Environments stay out, as when the file is referenced; their
        // children move up.
        let gone: HashMap<u64, Option<u64>> = source
            .items
            .iter()
            .filter(|i| i.environment.is_some())
            .map(|i| (i.id, i.parent))
            .collect();
        source.items.retain(|i| !gone.contains_key(&i.id));
        for i in &mut source.items {
            while let Some(p) = i.parent
                && let Some(&up) = gone.get(&p)
            {
                i.parent = up;
            }
        }
        let preset = Preset {
            header: PresetHeader {
                kind: PresetKind::Assembly,
                thumbnail: None,
                source: None,
            },
            scene: source,
        };
        let known: std::collections::HashSet<u64> = self.scene.items.iter().map(|i| i.id).collect();
        let mut candidate = self.preset_candidate(self.scene.clone(), preset, None)?;
        // What arrived at the top goes under the Reference item, keeping
        // where it showed (its transform was already relative to it).
        for item in candidate.items.iter_mut() {
            if !known.contains(&item.id) && item.parent.is_none() && !item.is_texture_item() {
                item.parent = Some(id);
            }
        }
        if let Some(item) = candidate.item_mut(id) {
            item.reference = None;
        }
        self.next_item_id = self.next_item_id.max(candidate.next_id);
        let before = std::mem::replace(&mut self.scene, candidate);
        self.record(MAKE_LOCAL.into(), before);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn member_ids_name_their_reference_and_stay_clear_of_copies() {
        let id = member_id(7, 3);
        assert_eq!(member_reference(id), Some(7));
        assert_eq!(member_reference(7), None);
        let copy = crate::replicator::copy_id(7, 3);
        assert_eq!(member_reference(copy), None);
        assert_eq!(crate::replicator::copy_replicator(id), None);
    }
}
