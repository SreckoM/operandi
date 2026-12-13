//! The Rig tab's file buttons for the Auto Rig (ACS3 port phase 3): Save
//! Guide/Pose/Action Preset..., Load Preset..., Save Retarget Map... and
//! Load Retarget Map... Each opens the native file panel (the "..." in
//! its label says so, UIC-03) and runs the matching core command with
//! the chosen file, so the panel and a typed or MCP line do the same
//! thing (ACS-00). Cancel changes nothing.
use crate::command_handlers::Commands;
use crate::file_chooser::{Choose, Purpose};
use crate::*;
use operandi_core::command_registry::{self as table, Area};
use std::path::{Path, PathBuf};

/// A command-line word, quoted when it has spaces (as bake_dialogs.rs).
fn word(s: &str) -> String {
    if s.contains(char::is_whitespace) {
        format!("\"{s}\"")
    } else {
        s.to_string()
    }
}

/// The preset files' extension (core `acs3_presets::EXTENSION`).
const PRESET_EXTENSION: &str = "rigpreset";
/// The retarget map files' extension (JSON text).
const MAP_EXTENSION: &str = "json";
/// What Load Rig Preset lists: ours and ACS3's own pose/action presets.
const LOAD_PRESET_EXTENSIONS: &[&str] = &[PRESET_EXTENSION, "lxp"];

/// What a file button asks for.
#[derive(Clone, Copy, Debug, PartialEq)]
enum RigFile {
    SavePreset(&'static str),
    LoadPreset,
    SaveMap,
    LoadMap,
}

impl RigFile {
    /// The core line the chosen file finishes.
    fn line(self) -> &'static str {
        match self {
            RigFile::SavePreset("guide") => "operandi.acs.presetSave kind:guide",
            RigFile::SavePreset("action") => "operandi.acs.presetSave kind:action",
            RigFile::SavePreset(_) => "operandi.acs.presetSave kind:pose",
            RigFile::LoadPreset => "operandi.acs.presetLoad",
            RigFile::SaveMap => "operandi.acs.retargetMapSave",
            RigFile::LoadMap => "operandi.acs.retargetMapLoad",
        }
    }

    fn title(self) -> &'static str {
        match self {
            RigFile::SavePreset("guide") => "Save Guide Preset",
            RigFile::SavePreset("pose") => "Save Pose Preset",
            RigFile::SavePreset(_) => "Save Action Preset",
            RigFile::LoadPreset => "Load Rig Preset",
            RigFile::SaveMap => "Save Retarget Map",
            RigFile::LoadMap => "Load Retarget Map",
        }
    }

    fn saves(self) -> bool {
        matches!(self, RigFile::SavePreset(_) | RigFile::SaveMap)
    }
}

/// `operandi.acs.presetSaveDialog`'s argument.
const KIND_ARGS: &[table::Arg] = &[table::opt(
    "kind",
    table::ArgType::Choice(&["guide", "pose", "action"]),
    table::Unit::None,
    Some("pose"),
)];

/// The `kind:` word in a host line's arguments (default pose).
fn kind_of(rest: &str) -> &'static str {
    let rest = rest.to_lowercase();
    ["guide", "action"]
        .into_iter()
        .find(|k| rest.contains(&format!("kind:{k}")))
        .unwrap_or("pose")
}

pub(crate) fn register(r: &mut Commands) {
    r.add_host_command(
        table::script(
            "operandi.acs.presetSaveDialog",
            Area::Items,
            "Asks where to save an Auto Rig preset (kind: guide, pose or action), then runs operandi.acs.presetSave.",
        )
        .args(KIND_ARGS)
        .operandi()
        .ui(),
        |a, call| a.ask_rig_file(RigFile::SavePreset(kind_of(call.rest))),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    type Handler = operandi_core::command_runtime::HostHandler<Operandi>;
    let others: [(&str, &str, Handler); 3] = [
        (
            "operandi.acs.presetLoadDialog",
            "Asks for an Auto Rig preset file, then runs operandi.acs.presetLoad.",
            |a, _| a.ask_rig_file(RigFile::LoadPreset),
        ),
        (
            "operandi.acs.retargetMapSaveDialog",
            "Asks where to save the retarget links as a map file, then runs operandi.acs.retargetMapSave.",
            |a, _| a.ask_rig_file(RigFile::SaveMap),
        ),
        (
            "operandi.acs.retargetMapLoadDialog",
            "Asks for a retarget map file, then runs operandi.acs.retargetMapLoad.",
            |a, _| a.ask_rig_file(RigFile::LoadMap),
        ),
    ];
    for (name, help, run) in others {
        r.add_host_command(table::script(name, Area::Items, help).operandi().ui(), run)
            .unwrap_or_else(|e| panic!("{e}"));
    }
}

impl Operandi {
    /// The data folder's Rig Presets folder (the panels' first folder).
    fn rig_presets_folder(&self) -> PathBuf {
        self.environment.paths().data_root().join("Rig Presets")
    }

    /// Opens the file panel for `file`; the answer runs its line.
    fn ask_rig_file(&mut self, file: RigFile) {
        let folder = self.rig_presets_folder();
        let _ = std::fs::create_dir_all(&folder);
        // Lane 3d: ACS3's sample poses and actions sit beside the user's
        // presets (written once, the first time the panel opens).
        let _ = operandi_core::character_rig::acs3_samples::install(&folder);
        let (filter, extensions): (_, &'static [&'static str]) = match file {
            RigFile::LoadPreset => ("Auto Rig or ACS3 preset", LOAD_PRESET_EXTENSIONS),
            RigFile::SavePreset(_) => ("Auto Rig preset", &[PRESET_EXTENSION]),
            _ => ("Retarget map", &[MAP_EXTENSION]),
        };
        let name = file.saves().then(|| {
            let stem = file.title().trim_start_matches("Save ").replace(' ', "_");
            format!("{stem}.{}", extensions[0])
        });
        let line = file.line();
        let request = Choose::RigFile {
            folder,
            title: file.title(),
            name,
            filter,
            extensions,
        };
        if !self.choose(request, Purpose::RigFile(line)) {
            self.status = format!(
                "{}: no file panel here; type {line} filename:<file>",
                file.title()
            );
        }
    }

    /// The panel's answer: run `line` with the chosen file.
    pub(crate) fn rig_file_chosen(&mut self, line: &str, path: &Path) {
        self.execute(&format!(
            "{line} filename:{}",
            word(&path.display().to_string())
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_kind_word_picks_the_preset_kind() {
        assert_eq!(kind_of("kind:guide"), "guide");
        assert_eq!(kind_of("kind:Action"), "action");
        assert_eq!(kind_of(""), "pose");
        assert_eq!(
            RigFile::SavePreset("guide").line(),
            "operandi.acs.presetSave kind:guide"
        );
        assert!(RigFile::SaveMap.saves() && !RigFile::LoadMap.saves());
    }
}
