//! After Auto Character System 3's `rs.rig.standardize` by Lukasz Pazera,
//! MIT (LICENSES/MIT-AutoCharacterSystem.txt).

use crate::character_rig::RigContext;
use crate::character_rig_commands::{NO_RIG, flag, target_rig};
use crate::item_delete::ChildrenOnDelete;
use crate::{Command, Editor, Result, Scene};
use serde_json::{Map, Value};
use std::path::{Path, PathBuf};

/// A bare editor has no saved document path.
pub(crate) fn run(
    editor: &mut Editor,
    _: &str,
    args: &Map<String, Value>,
) -> Result<Option<Command>> {
    editor.scene.standardize_auto_rig(None, args)?;
    Ok(None)
}

impl Scene {
    pub const STANDARDIZE_AUTO_RIG: &str = "operandi.acs.standardize";

    /// Use the command registry to bind a typed invocation (UIC-160).
    pub fn standardize_auto_rig_line(&self, source: Option<&Path>, line: &str) -> Result<PathBuf> {
        let words = crate::command_line::tokens(line)?;
        let args = crate::command_line::json_args(
            Self::STANDARDIZE_AUTO_RIG,
            words.get(1..).unwrap_or_default(),
        )?;
        self.standardize_auto_rig(source, &args)
    }

    /// Save an ordinary-item copy of one Auto Rig and return the copy's path.
    pub fn standardize_auto_rig(
        &self,
        source: Option<&Path>,
        args: &Map<String, Value>,
    ) -> Result<PathBuf> {
        crate::command_exec::check_args(Self::STANDARDIZE_AUTO_RIG, args)?;
        let source = source.ok_or("Save the scene first")?;
        let suffix = match args.get("suffix") {
            None | Some(Value::Null) => "_std",
            Some(value) => value.as_str().ok_or("suffix must be a string")?,
        };
        if suffix.is_empty() || suffix.contains(['/', '\\', ':', '\0']) {
            return Err("Give a non-empty filename suffix without path separators".into());
        }
        let mut name = source
            .file_stem()
            .ok_or("Save the scene first")?
            .to_os_string();
        name.push(suffix);
        name.push(".opscene");
        let destination = source.with_file_name(name);

        let root = target_rig(self, args)?;
        let delete_guides = flag(args, "delGuide")?.unwrap_or(true);
        let mut copy = self.clone();
        let rig = copy.character_rig_mut(root).ok_or(NO_RIG)?;
        rig.context = RigContext::Animate;
        let guides: Vec<_> = rig
            .guides
            .iter()
            .map(|guide| guide.item)
            .chain(std::iter::once(rig.guides_group))
            .filter(|&id| self.item(id).is_some())
            .collect();
        if copy.animation.setup {
            copy.animation.setup = false;
            let now = copy.time.current;
            crate::animation::pose(&mut copy, now);
        }
        if delete_guides && !guides.is_empty() {
            copy.delete_items(&guides, ChildrenOnDelete::MoveToRoot)?;
        }
        copy.animation.rig.characters.retain(|rig| rig.root != root);
        crate::persistence::save(&destination, &copy)?;
        Ok(destination)
    }
}
