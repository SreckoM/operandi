//! ACS3's own pose and action presets (`.lxp`) loaded onto an Auto Rig
//! (ACS3 parity lane 3d). After Auto Character System 3 by Lukasz
//! Pazera, MIT (LICENSES/MIT-AutoCharacterSystem.txt).
//!
//! An ACS3 preset names each channel after its controller (side letter,
//! module, `x`, controller, channel: `LArmxFKMainrotZ`); our controllers
//! carry ACS3's Standard item names (`Left.Arm_FKMain (Ctrl)`), so each
//! channel finds its controller by that name. Channels whose controller
//! the rig hasn't (another rig type, a space switcher) are skipped and
//! counted, as every importer does (IMPORTS SKIP + REPORT).
use std::collections::BTreeMap;

use super::acs3_preset_read::{self, Acs3PresetKind};
use crate::Result;
use crate::character_rig::CharacterRig;
use crate::character_rig_commands::{NO_RIG, target_rig, text};
use crate::rigging::acs3_preset_commands;
use crate::rigging::acs3_presets::{Kind, RigPreset};
use crate::scene::Scene;
use crate::{Command, Editor};
use serde_json::{Map, Value};
use std::path::Path;

/// The extension ACS3 presets use.
pub const EXTENSION: &str = "lxp";
/// The suffix ACS3's Standard naming scheme gives controllers.
const CTRL_SUFFIX: &str = " (Ctrl)";
/// What separates the rig's name from an item's name (`Bolo__Left.Arm_...`).
const RIG_SEPARATOR: &str = "__";
/// The preset version our converted presets carry.
const VERSION: u32 = 1;

/// An ACS3 preset turned into one of ours for `rig`, and the names of
/// the channels it had to skip.
pub struct Loaded {
    pub preset: RigPreset,
    pub skipped: Vec<String>,
}

/// The ACS3 preset key prefix of a controller's item name
/// (`Left.Arm_FKMain (Ctrl)` -> `LArmxFKMain`), `None` for other names.
pub fn controller_key(item_name: &str) -> Option<String> {
    let name = item_name.strip_suffix(CTRL_SUFFIX)?;
    let name = name.rsplit_once(RIG_SEPARATOR).map_or(name, |(_, n)| n);
    let (side, rest) = if let Some(r) = name.strip_prefix("Left.") {
        ('L', r)
    } else if let Some(r) = name.strip_prefix("Right.") {
        ('R', r)
    } else {
        ('C', name)
    };
    let (module, piece) = rest.split_once('_')?;
    if module.is_empty() || piece.is_empty() {
        return None;
    }
    Some(format!("{side}{module}x{piece}"))
}

/// Our channel name for the part of an ACS3 key after its controller:
/// `rotX` -> `rot.X`; a panel's user channel keeps its name.
fn channel_name(rest: &str) -> String {
    for group in ["pos", "rot", "scl"] {
        if let Some(axis) = rest.strip_prefix(group)
            && matches!(axis, "X" | "Y" | "Z")
        {
            return format!("{group}.{axis}");
        }
    }
    rest.to_string()
}

/// The rig's controllers by ACS3 key prefix, longest first so `LIndexxSeg1`
/// wins over a shorter prefix of it.
fn controller_keys(scene: &Scene, rig: &CharacterRig) -> Vec<(String, String)> {
    let mut keys: Vec<(String, String)> = rig
        .controllers
        .iter()
        .filter_map(|p| {
            let name = &scene.item(p.item)?.name;
            Some((controller_key(name)?, p.role.clone()))
        })
        .collect();
    keys.sort_by(|a, b| b.0.len().cmp(&a.0.len()).then(a.0.cmp(&b.0)));
    keys
}

/// `role:channel` for an ACS3 key, if the rig has its controller.
fn ident(keys: &[(String, String)], key: &str) -> Option<String> {
    keys.iter().find_map(|(prefix, role)| {
        let rest = key.strip_prefix(prefix.as_str())?;
        (!rest.is_empty()).then(|| format!("{role}:{}", channel_name(rest)))
    })
}

/// Whether an ACS3 preset key names a controller channel (side letter
/// first); the preset root's own channels (`size`) don't.
fn is_controller_key(key: &str) -> bool {
    matches!(key.chars().next(), Some('L' | 'R' | 'C'))
}

/// Reads ACS3 preset `bytes` for `rig`.
pub fn load(scene: &Scene, rig: &CharacterRig, bytes: &[u8]) -> Result<Loaded> {
    let acs = acs3_preset_read::read(bytes).map_err(|e| e.to_string())?;
    let kind = match acs.kind {
        Acs3PresetKind::Pose => Kind::Pose,
        Acs3PresetKind::Action => Kind::Action,
        Acs3PresetKind::Other => {
            return Err("Only ACS3 pose and action presets load onto a rig".into());
        }
    };
    let keys = controller_keys(scene, rig);
    let mut skipped = Vec::new();
    let mut values = BTreeMap::new();
    let mut curves = BTreeMap::new();
    for (key, v) in acs.values {
        if !is_controller_key(&key) {
            continue;
        }
        match ident(&keys, &key) {
            Some(id) => {
                values.insert(id, v);
            }
            None => skipped.push(key),
        }
    }
    for (key, c) in acs.curves {
        match ident(&keys, &key) {
            Some(id) => {
                curves.insert(id, c);
            }
            None => skipped.push(key),
        }
    }
    let preset = RigPreset {
        kind,
        version: VERSION,
        template: rig.preset.clone(),
        reference_size: None,
        side: None,
        values,
        curves,
        modules: Vec::new(),
        options: None,
        guide_parents: BTreeMap::new(),
    };
    Ok(Loaded { preset, skipped })
}

/// `operandi.acs.presetLoad` (registry handler): an ACS3 `.lxp` pose or
/// action is turned into one of our presets for the rig here, then loaded
/// like ours; any other file goes to the rig's own preset commands. (The
/// ACS3 reading lives in `lxo`, which `rigging` doesn't reach.)
pub fn run(e: &mut Editor, name: &str, a: &Map<String, Value>) -> Result<Option<Command>> {
    let path = text(a, "filename").map(Path::new);
    let lxp = path
        .and_then(Path::extension)
        .is_some_and(|x| x.eq_ignore_ascii_case(EXTENSION));
    if !lxp {
        return acs3_preset_commands::run(e, name, a);
    }
    let path = path.expect("checked");
    let root = target_rig(&e.scene, a)?;
    let rig = e.scene.character_rig(root).ok_or(NO_RIG)?.clone();
    if !rig.is_acs3() {
        return Err("Auto Rig presets work on ACS3 rigs".into());
    }
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let loaded = load(&e.scene, &rig, &bytes)?;
    if loaded.preset.values.is_empty() && loaded.preset.curves.is_empty() {
        return Err(format!(
            "None of this ACS3 preset's {} channels match this rig's controllers",
            loaded.skipped.len()
        ));
    }
    acs3_preset_commands::load_preset(e, root, &rig, &loaded.preset, a)?;
    Ok(None)
}
