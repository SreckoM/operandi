//! ACS3 Alternate naming tokens adapted from Auto Character System 3
//! (lukpazera/AutoCharacterSystem, 6805cdf6, MIT; see acs3_biped.rs).
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

type Args = Map<String, Value>;

use super::character_rig_commands::{NO_RIG, target_rig};
use crate::{Command, Editor, Result, Scene};

/// Standard is implicit. Alternate remembers the exact Standard spellings
/// so switching back also restores existing custom names.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AlternateNames {
    standard: BTreeMap<u64, String>,
}

pub fn run(editor: &mut Editor, _: &str, args: &Args) -> Result<Option<Command>> {
    let root = target_rig(&editor.scene, args)?;
    let rig = editor.scene.character_rig(root).ok_or(NO_RIG)?;
    if !rig.is_acs3() {
        return Err("Naming schemes require an ACS3 rig".into());
    }
    let alternate = match args.get("scheme").and_then(|v| v.as_str()) {
        Some(s) if s.eq_ignore_ascii_case("alternate") => true,
        Some(s) if s.eq_ignore_ascii_case("standard") => false,
        _ => return Err("Choose standard or alternate".into()),
    };
    if alternate != rig.alternate_names.is_some() {
        editor.anim_step("Rig Naming Scheme", |editor| {
            set(&mut editor.scene, root, alternate);
            Ok(true)
        })?;
    }
    Ok(None)
}

pub(crate) fn set(scene: &mut Scene, root: u64, alternate: bool) {
    let Some(rig) = scene.character_rig_mut(root) else {
        return;
    };
    if alternate {
        rig.alternate_names.get_or_insert_with(|| AlternateNames {
            standard: BTreeMap::new(),
        });
        refresh(scene, root);
    } else if let Some(names) = rig.alternate_names.take() {
        for (id, name) in names.standard {
            if let Some(item) = scene.item_mut(id) {
                item.name = name;
            }
        }
    }
}

/// Reapply after a build or a module edit, which can write new Standard
/// names. Wiring, animation and module membership all use ids or roles.
pub(crate) fn refresh(scene: &mut Scene, root: u64) {
    let Some(rig) = scene.character_rig(root) else {
        return;
    };
    let Some(mut names) = rig.alternate_names.clone() else {
        return;
    };
    let Some(root_item) = scene.item(root) else {
        return;
    };
    let root_name = |name: &str| format!("{name}_FOLDER_Rig");
    let label = standard_name(&names, root, &root_item.name, root_name).to_owned();
    let previous_label = names
        .standard
        .get(&root)
        .map_or(label.as_str(), String::as_str);
    let folders = [
        Some(rig.guides_group),
        rig.skeleton_group,
        rig.controllers_group,
    ];
    let parts = [
        (&rig.guides, "GUIDE_"),
        (&rig.joints, "BIND_"),
        (&rig.controllers, "CTRL_"),
        (&rig.spine_rig, ""),
    ];
    let mut changes = BTreeMap::from([(root, (label.clone(), root_name(&label)))]);
    for id in folders.into_iter().flatten() {
        if let Some(item) = scene.item(id) {
            let base = standard_name(&names, id, &item.name, |base| {
                format!("{previous_label}_FOLDER_{base}")
            });
            changes.insert(id, (base.to_owned(), format!("{label}_FOLDER_{base}")));
        }
    }
    for (parts, kind) in parts {
        let previous_prefix = format!("{previous_label}_{kind}");
        for part in parts {
            if let Some(item) = scene.item(part.item) {
                // A module side edit changes the role before rebuilding
                // the joint and controller. Recover the old local name
                // even when the displayed side token is now out of date.
                let displayed_base = item.name.strip_prefix(&previous_prefix).and_then(|local| {
                    SIDE_PREFIXES
                        .iter()
                        .find_map(|side| local.strip_prefix(*side))
                });
                let base = names
                    .standard
                    .get(&part.item)
                    .filter(|base| displayed_base == Some(local_part_name(base)))
                    .map_or(item.name.as_str(), String::as_str);
                changes.insert(
                    part.item,
                    (
                        base.to_owned(),
                        alternate_part(&label, kind, base, &part.role),
                    ),
                );
            }
        }
    }
    names.standard.retain(|id, _| changes.contains_key(id));
    for (id, (standard, alternate)) in changes {
        if scene.item(id).is_some_and(|item| item.name != alternate)
            && let Some(item) = scene.item_mut(id)
        {
            item.name = alternate;
        }
        names.standard.insert(id, standard);
    }
    scene
        .character_rig_mut(root)
        .expect("existing rig")
        .alternate_names = Some(names);
}

fn standard_name<'a>(
    names: &'a AlternateNames,
    id: u64,
    current: &'a str,
    format: impl FnOnce(&str) -> String,
) -> &'a str {
    names
        .standard
        .get(&id)
        .filter(|name| format(name) == current)
        .map_or(current, String::as_str)
}

const LEFT_PREFIX: &str = "LEFT_";
const RIGHT_PREFIX: &str = "RIGHT_";
const CENTRE_PREFIX: &str = "CNTR_";
const SIDE_PREFIXES: [&str; 3] = [LEFT_PREFIX, RIGHT_PREFIX, CENTRE_PREFIX];

fn alternate_part(label: &str, kind: &str, base: &str, role: &str) -> String {
    use super::character_rig::{Side, side_of};
    let side = match side_of(role) {
        Side::Left => LEFT_PREFIX,
        Side::Right => RIGHT_PREFIX,
        Side::Centre => CENTRE_PREFIX,
    };
    format!("{label}_{kind}{side}{}", local_part_name(base))
}

fn local_part_name(base: &str) -> &str {
    let base = base
        .strip_prefix("Left.")
        .or_else(|| base.strip_prefix("Right."))
        .unwrap_or(base);
    base.strip_suffix(" (Guide)")
        .or_else(|| base.strip_suffix(" (Ctrl)"))
        .unwrap_or(base)
}

/// Translate the Alternate spelling of an LXO item to the Standard spelling
/// consumed by the module reader. Side and kind are separate prefix tokens.
pub(crate) fn standard_lxo_name(name: &str, rig: &str) -> Option<String> {
    let local = name.strip_prefix(rig)?.strip_prefix('_')?;
    match local {
        "FOLDER_Rig" => return Some(format!("{rig}__Rig (Folder)")),
        "ASSEMBLY_Root" => return Some(format!("{rig}__RootAssembly")),
        _ => {}
    }
    let mut body = local;
    let mut suffix = String::new();
    for (token, label) in [
        ("MODULE_", " (Module)"),
        ("GUIDE_", " (Guide)"),
        ("REFGUIDE_", " (RefGuide)"),
        ("BIND_", " (Bind)"),
        ("PLUG_", " (Plug)"),
        ("SOCKET_", " (Socket)"),
        ("CTRL_", " (Ctrl)"),
        ("FOLDER_", " (Folder)"),
    ] {
        if let Some(rest) = body.strip_prefix(token) {
            body = rest;
            suffix.push_str(label);
        }
    }
    let side = if let Some(rest) = body.strip_prefix(LEFT_PREFIX) {
        body = rest;
        "Left."
    } else if let Some(rest) = body.strip_prefix(RIGHT_PREFIX) {
        body = rest;
        "Right."
    } else if let Some(rest) = body.strip_prefix(CENTRE_PREFIX) {
        body = rest;
        ""
    } else if suffix.is_empty() {
        return None;
    } else {
        ""
    };
    Some(format!("{rig}__{side}{body}{suffix}"))
}

pub(crate) fn apply_imported_schemes(
    scene: &mut Scene,
    root: u64,
    alternate: bool,
    colour: Option<super::acs3_colour_scheme::ColourScheme>,
) {
    if alternate {
        set(scene, root, true);
    }
    if let Some(rig) = scene.character_rig_mut(root) {
        rig.colour_scheme = colour;
    }
}
