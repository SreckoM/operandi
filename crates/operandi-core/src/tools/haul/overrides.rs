//! The user's own hauls (FreeHaul stage 2, BIBLE UIC-326): which values
//! each mouse button and direction drives, per tool, on top of the factory
//! table (`presets/factory-hauls.toml`).
//!
//! - An owner is a stable id string: `Tool:Bevel`, `Session:Cone`,
//!   `Op:prim.cylinder.item` (owner kind, then the name the factory table
//!   uses).
//! - Per owner, a [`Slot`] the user has touched holds the whole list of
//!   values it drives now; that list replaces the factory's for the slot.
//!   An empty list is a cleared slot (it drives nothing), so clearing a
//!   factory value sticks.
//! - Slots the user never touched keep the factory value.
//!
//! These are session overrides: not an undo step and not saved yet (saved
//! defaults are FreeHaul stage 4).
use super::{Axis, Button, Row, Slot};
use std::collections::BTreeMap;

/// Every slot, in the order a menu or tooltip lists them.
pub const SLOTS: [Slot; 6] = [
    Slot {
        button: Button::Left,
        axis: Axis::Sideways,
    },
    Slot {
        button: Button::Left,
        axis: Axis::Up,
    },
    Slot {
        button: Button::Middle,
        axis: Axis::Sideways,
    },
    Slot {
        button: Button::Middle,
        axis: Axis::Up,
    },
    Slot {
        button: Button::Right,
        axis: Axis::Sideways,
    },
    Slot {
        button: Button::Right,
        axis: Axis::Up,
    },
];

/// The values `factory` drives with `slot` (at most one per slot).
fn factory_values(factory: Option<&Row>, slot: Slot) -> Vec<String> {
    factory
        .and_then(|r| r.pair(slot.button).get(slot.axis))
        .map(|k| vec![k.to_owned()])
        .unwrap_or_default()
}

/// The user's hauls for every owner.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Overrides {
    owners: BTreeMap<String, BTreeMap<Slot, Vec<String>>>,
}

impl Overrides {
    /// What `slot` drives for `owner`: the user's list where the user set
    /// one, else the factory's.
    pub fn targets(&self, owner: &str, factory: Option<&Row>, slot: Slot) -> Vec<String> {
        match self.owners.get(owner).and_then(|o| o.get(&slot)) {
            Some(list) => list.clone(),
            None => factory_values(factory, slot),
        }
    }

    /// Whether a drag with `button` drives anything for `owner` (DL-09: a
    /// button that drives nothing keeps the tool's own drag).
    pub fn claims(&self, owner: &str, factory: Option<&Row>, button: Button) -> bool {
        [Axis::Sideways, Axis::Up].into_iter().any(|axis| {
            !self
                .targets(owner, factory, Slot { button, axis })
                .is_empty()
        })
    }

    /// Whether the user gave `button` a value for `owner` (UIC-76, 326: a
    /// user's choice beats the tool's built-in drag for that button).
    pub fn user_claims(&self, owner: &str, button: Button) -> bool {
        self.owners.get(owner).is_some_and(|o| {
            o.iter()
                .any(|(slot, list)| slot.button == button && !list.is_empty())
        })
    }

    /// The slots that drive value `key` for `owner`, in [`SLOTS`] order.
    pub fn slots_of(&self, owner: &str, factory: Option<&Row>, key: &str) -> Vec<Slot> {
        SLOTS
            .into_iter()
            .filter(|s| self.targets(owner, factory, *s).iter().any(|k| k == key))
            .collect()
    }

    /// Whether the user changed anything for `owner`.
    pub fn touched(&self, owner: &str) -> bool {
        self.owners.get(owner).is_some_and(|o| !o.is_empty())
    }

    /// UIC-326: a drag on a value's haul icon with `slot`: the slot also
    /// drives `key` (OH-02); with `replace` (Ctrl) it drives only `key`.
    pub fn assign(
        &mut self,
        owner: &str,
        factory: Option<&Row>,
        slot: Slot,
        key: &str,
        replace: bool,
    ) {
        let mut list = if replace {
            Vec::new()
        } else {
            self.targets(owner, factory, slot)
        };
        if !list.iter().any(|k| k == key) {
            list.push(key.to_owned());
        }
        self.owners
            .entry(owner.to_owned())
            .or_default()
            .insert(slot, list);
    }

    /// Clear This (OH-03): no slot drives `key` any more.
    pub fn clear_value(&mut self, owner: &str, factory: Option<&Row>, key: &str) {
        for slot in self.slots_of(owner, factory, key) {
            self.unassign(owner, factory, slot, key);
        }
    }

    /// The haul menu's slot entries (UIC-326, provisional OH-Q13): `slot`
    /// stops driving `key`; what else it drives stays.
    pub fn unassign(&mut self, owner: &str, factory: Option<&Row>, slot: Slot, key: &str) {
        let list = self
            .targets(owner, factory, slot)
            .into_iter()
            .filter(|k| k != key)
            .collect();
        self.owners
            .entry(owner.to_owned())
            .or_default()
            .insert(slot, list);
    }

    /// The haul menu's slot entries (UIC-326, provisional OH-Q13): change
    /// which button and direction drive `key`. Afterwards `slot` is the
    /// only one that does; the other values `slot` drove stay, and the
    /// slots that drove `key` before keep their other values.
    pub fn reassign(&mut self, owner: &str, factory: Option<&Row>, slot: Slot, key: &str) {
        self.clear_value(owner, factory, key);
        self.assign(owner, factory, slot, key, false);
    }

    /// Clear All (OH-03; provisional scope, OH-Q9): no slot drives
    /// anything for `owner`, factory values included.
    pub fn clear_all(&mut self, owner: &str) {
        self.owners.insert(
            owner.to_owned(),
            SLOTS.into_iter().map(|s| (s, Vec::new())).collect(),
        );
    }

    /// `slot` drives exactly `values` for `owner` (saved defaults,
    /// `haul::saved`).
    pub fn set(&mut self, owner: &str, slot: Slot, values: Vec<String>) {
        self.owners
            .entry(owner.to_owned())
            .or_default()
            .insert(slot, values);
    }

    /// Back to the factory table for `owner`.
    pub fn restore(&mut self, owner: &str) {
        self.owners.remove(owner);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BEVEL: &str = "Tool:Bevel";

    fn row() -> Row {
        Row {
            tool: "Bevel".into(),
            left: Default::default(),
            middle: Default::default(),
            right: super::super::Pair {
                sideways: Some("bevel_segments".into()),
                up: None,
            },
        }
    }

    fn slot(button: Button, axis: Axis) -> Slot {
        Slot { button, axis }
    }

    #[test]
    fn untouched_owners_follow_the_factory_table() {
        let o = Overrides::default();
        let r = row();
        let right = slot(Button::Right, Axis::Sideways);
        assert_eq!(o.targets(BEVEL, Some(&r), right), vec!["bevel_segments"]);
        assert!(o.claims(BEVEL, Some(&r), Button::Right));
        assert!(!o.claims(BEVEL, Some(&r), Button::Left));
        assert!(!o.user_claims(BEVEL, Button::Right));
        assert_eq!(o.slots_of(BEVEL, Some(&r), "bevel_segments"), vec![right]);
    }

    #[test]
    fn a_drag_adds_and_ctrl_replaces() {
        let mut o = Overrides::default();
        let r = row();
        let right = slot(Button::Right, Axis::Sideways);
        o.assign(BEVEL, Some(&r), right, "bevel_inset", false);
        assert_eq!(
            o.targets(BEVEL, Some(&r), right),
            vec!["bevel_segments", "bevel_inset"]
        );
        // The same value twice is still one entry.
        o.assign(BEVEL, Some(&r), right, "bevel_inset", false);
        assert_eq!(o.targets(BEVEL, Some(&r), right).len(), 2);
        o.assign(BEVEL, Some(&r), right, "bevel_shift", true);
        assert_eq!(o.targets(BEVEL, Some(&r), right), vec!["bevel_shift"]);
        assert!(o.user_claims(BEVEL, Button::Right));
    }

    #[test]
    fn a_left_assignment_claims_the_left_button_for_the_user() {
        let mut o = Overrides::default();
        let r = row();
        let up = slot(Button::Left, Axis::Up);
        o.assign(BEVEL, Some(&r), up, "bevel_inset", false);
        assert!(o.claims(BEVEL, Some(&r), Button::Left));
        assert!(o.user_claims(BEVEL, Button::Left));
        assert!(
            !o.user_claims(BEVEL, Button::Right),
            "right is still factory"
        );
        // Another owner is untouched.
        assert!(!o.claims("Tool:Extrude", None, Button::Left));
    }

    #[test]
    fn clear_this_removes_one_value_and_sticks_over_the_factory() {
        let mut o = Overrides::default();
        let r = row();
        let right = slot(Button::Right, Axis::Sideways);
        o.assign(
            BEVEL,
            Some(&r),
            slot(Button::Middle, Axis::Up),
            "bevel_segments",
            false,
        );
        o.clear_value(BEVEL, Some(&r), "bevel_segments");
        assert!(o.slots_of(BEVEL, Some(&r), "bevel_segments").is_empty());
        assert!(o.targets(BEVEL, Some(&r), right).is_empty());
        // A cleared factory button falls back to the tool's own drag.
        assert!(!o.claims(BEVEL, Some(&r), Button::Right));
        assert!(!o.user_claims(BEVEL, Button::Right));
    }

    #[test]
    fn reassign_moves_a_value_to_one_slot_and_keeps_the_rest() {
        let mut o = Overrides::default();
        let r = row();
        let right = slot(Button::Right, Axis::Sideways);
        let middle_up = slot(Button::Middle, Axis::Up);
        o.assign(BEVEL, Some(&r), right, "bevel_inset", false);
        o.assign(BEVEL, Some(&r), middle_up, "bevel_shift", false);
        o.reassign(BEVEL, Some(&r), middle_up, "bevel_segments");
        assert_eq!(
            o.slots_of(BEVEL, Some(&r), "bevel_segments"),
            vec![middle_up]
        );
        // The old slot keeps its other value; the new one keeps its own.
        assert_eq!(o.targets(BEVEL, Some(&r), right), vec!["bevel_inset"]);
        assert_eq!(
            o.targets(BEVEL, Some(&r), middle_up),
            vec!["bevel_shift", "bevel_segments"]
        );
        // Picking the slot it already has changes nothing.
        o.reassign(BEVEL, Some(&r), middle_up, "bevel_segments");
        assert_eq!(o.targets(BEVEL, Some(&r), middle_up).len(), 2);
    }

    #[test]
    fn unassign_takes_one_slot_off_a_value() {
        let mut o = Overrides::default();
        let r = row();
        let right = slot(Button::Right, Axis::Sideways);
        let left_up = slot(Button::Left, Axis::Up);
        o.assign(BEVEL, Some(&r), left_up, "bevel_segments", false);
        o.unassign(BEVEL, Some(&r), right, "bevel_segments");
        assert_eq!(o.slots_of(BEVEL, Some(&r), "bevel_segments"), vec![left_up]);
        assert!(!o.claims(BEVEL, Some(&r), Button::Right));
    }

    #[test]
    fn clear_all_empties_every_slot_and_restore_brings_the_factory_back() {
        let mut o = Overrides::default();
        let r = row();
        o.assign(
            BEVEL,
            Some(&r),
            slot(Button::Left, Axis::Up),
            "bevel_inset",
            false,
        );
        o.clear_all(BEVEL);
        for s in SLOTS {
            assert!(o.targets(BEVEL, Some(&r), s).is_empty(), "{s:?}");
        }
        assert!(o.touched(BEVEL));
        o.restore(BEVEL);
        assert!(!o.touched(BEVEL));
        assert!(o.claims(BEVEL, Some(&r), Button::Right));
    }
}
