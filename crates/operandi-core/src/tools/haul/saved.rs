//! Saved haul defaults per tool (FreeHaul stage 4, OH-20; Jason
//! 2026-12-14 "save hauling presets per tool"): a tool's hauls, saved
//! from its haul icon's menu, come back at the next start instead of the
//! factory table's.
//!
//! - One entry per owner (`Tool:Bevel`, `Session:Cone`, ... as in
//!   [`super::overrides`]), holding every slot's list as it was saved, so
//!   a later change to the factory table doesn't change a saved tool.
//! - Saving is explicit; changes made since stay session-only until saved
//!   again (OH-20). Restore Factory drops the owner's entry.
//! - The file is plain JSON in the data folder (`hauling.json`); an
//!   unreadable file loads as empty, never as an error.
use super::Row;
use super::Slot;
use super::overrides::{Overrides, SLOTS};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// One slot's saved values.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SlotList {
    pub slot: Slot,
    pub values: Vec<String>,
}

/// Every owner's saved hauls.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Saved {
    #[serde(default)]
    pub owners: BTreeMap<String, Vec<SlotList>>,
}

impl Saved {
    /// Reads `bytes` (the file's JSON); anything unreadable is empty.
    pub fn from_json(bytes: &[u8]) -> Self {
        serde_json::from_slice(bytes).unwrap_or_default()
    }

    /// The file's JSON.
    pub fn to_json(&self) -> Vec<u8> {
        serde_json::to_vec_pretty(self).unwrap_or_default()
    }

    /// Whether `owner` has saved hauls.
    pub fn has(&self, owner: &str) -> bool {
        self.owners.contains_key(owner)
    }

    /// Save Hauling as Default: what every slot drives for `owner` now.
    pub fn store(&mut self, owner: &str, overrides: &Overrides, factory: Option<&Row>) {
        let lists = SLOTS
            .into_iter()
            .map(|slot| SlotList {
                slot,
                values: overrides.targets(owner, factory, slot),
            })
            .collect();
        self.owners.insert(owner.to_owned(), lists);
    }

    /// Restore Factory Hauling: forget `owner`'s saved hauls.
    pub fn forget(&mut self, owner: &str) {
        self.owners.remove(owner);
    }

    /// Load Default Hauling: `owner`'s hauls go back to what was saved, or
    /// to the factory table when nothing was.
    pub fn load_into(&self, owner: &str, overrides: &mut Overrides) {
        overrides.restore(owner);
        if let Some(lists) = self.owners.get(owner) {
            for list in lists {
                overrides.set(owner, list.slot, list.values.clone());
            }
        }
    }

    /// At start: every saved owner's hauls replace the factory's.
    pub fn load_all(&self, overrides: &mut Overrides) {
        for owner in self.owners.keys() {
            self.load_into(owner, overrides);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Axis, Button, Pair};
    use super::*;

    const BEVEL: &str = "Tool:Bevel";

    fn row() -> Row {
        Row {
            tool: "Bevel".into(),
            left: Default::default(),
            middle: Default::default(),
            right: Pair {
                sideways: Some("bevel_segments".into()),
                up: None,
            },
        }
    }

    const MIDDLE_UP: Slot = Slot {
        button: Button::Middle,
        axis: Axis::Up,
    };
    const RIGHT: Slot = Slot {
        button: Button::Right,
        axis: Axis::Sideways,
    };

    #[test]
    fn saved_hauls_come_back_in_a_new_session() {
        let r = row();
        let mut o = Overrides::default();
        o.reassign(BEVEL, Some(&r), MIDDLE_UP, "bevel_segments");
        let mut saved = Saved::default();
        saved.store(BEVEL, &o, Some(&r));
        // Through the file and into a fresh session.
        let saved = Saved::from_json(&saved.to_json());
        let mut fresh = Overrides::default();
        saved.load_all(&mut fresh);
        assert_eq!(
            fresh.slots_of(BEVEL, Some(&r), "bevel_segments"),
            vec![MIDDLE_UP]
        );
        assert!(fresh.targets(BEVEL, Some(&r), RIGHT).is_empty());
    }

    #[test]
    fn load_default_undoes_session_changes_and_forget_brings_the_factory_back() {
        let r = row();
        let mut o = Overrides::default();
        let mut saved = Saved::default();
        // Nothing saved: Load Default is the factory table.
        o.reassign(BEVEL, Some(&r), MIDDLE_UP, "bevel_segments");
        saved.load_into(BEVEL, &mut o);
        assert_eq!(o.targets(BEVEL, Some(&r), RIGHT), vec!["bevel_segments"]);
        // Saved, then changed: Load Default goes back to what was saved.
        o.assign(BEVEL, Some(&r), MIDDLE_UP, "bevel_inset", false);
        saved.store(BEVEL, &o, Some(&r));
        o.clear_all(BEVEL);
        saved.load_into(BEVEL, &mut o);
        assert_eq!(o.targets(BEVEL, Some(&r), MIDDLE_UP), vec!["bevel_inset"]);
        assert!(saved.has(BEVEL));
        saved.forget(BEVEL);
        saved.load_into(BEVEL, &mut o);
        assert!(!saved.has(BEVEL));
        assert!(o.targets(BEVEL, Some(&r), MIDDLE_UP).is_empty());
    }

    #[test]
    fn an_unreadable_file_is_empty() {
        assert_eq!(Saved::from_json(b"not json"), Saved::default());
    }
}
