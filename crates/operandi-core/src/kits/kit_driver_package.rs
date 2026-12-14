//! Manifest declarations for an API 4 channel driver callback.
use super::kit_worker_package::EntryPoint;
use crate::Result;
use crate::eval_state::driver_records::{Declaration, NamedPort};
use serde::Deserialize;
use std::collections::BTreeSet;

pub const CAPABILITY: &str = "scene.channels.driver@1";

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DriverContribution {
    pub id: String,
    pub version: u32,
    pub label: String,
    pub callback: String,
    #[serde(default)]
    pub inputs: Vec<NamedPort>,
    pub outputs: Vec<NamedPort>,
}

impl DriverContribution {
    pub fn kind(&self, kit: &str) -> String {
        format!("{kit}.{}", self.id)
    }

    pub fn declaration(&self) -> Declaration {
        Declaration {
            label: self.label.clone(),
            inputs: self.inputs.clone(),
            outputs: self.outputs.clone(),
        }
    }
}

pub(super) fn check(kit: &str, entry: &EntryPoint, drivers: &[DriverContribution]) -> Result<()> {
    if !drivers.is_empty() && !matches!(entry, EntryPoint::Python { .. }) {
        return Err("Channel driver declarations require a Python worker".into());
    }
    let mut ids = BTreeSet::new();
    for entry in drivers {
        let kind = entry.kind(kit);
        crate::scene_items::kit_package::validate_kind(&kind)?;
        if entry.id.contains('.') || entry.version == 0 || !ids.insert((&entry.id, entry.version)) {
            return Err(format!("Invalid or duplicate channel driver {kind}"));
        }
        if !display_text(&entry.label) || !identifier(&entry.callback) {
            return Err(format!(
                "Invalid label or callback for channel driver {kind}"
            ));
        }
        if entry.outputs.is_empty()
            || !ports(&entry.inputs)
            || !ports(&entry.outputs)
            || entry.outputs.iter().any(|port| port.default.is_some())
        {
            return Err(format!(
                "Invalid port declarations for channel driver {kind}"
            ));
        }
    }
    Ok(())
}

fn display_text(value: &str) -> bool {
    const MAX_DISPLAY_BYTES: usize = 128;
    !value.trim().is_empty()
        && value.len() <= MAX_DISPLAY_BYTES
        && !value.chars().any(char::is_control)
}

fn identifier(value: &str) -> bool {
    let mut chars = value.bytes();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == b'_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == b'_')
}

fn ports(ports: &[NamedPort]) -> bool {
    const MAX_PORTS: usize = 64;
    let mut names = BTreeSet::new();
    let last = ports.len().saturating_sub(1);
    // Copies of a repeating last port are named "Name 1", "Name 2"..., so
    // no other port may start with that name and a space.
    let copies = ports
        .last()
        .filter(|port| port.repeat)
        .map(|port| format!("{} ", port.name));
    ports.len() <= MAX_PORTS
        && ports.iter().enumerate().all(|(index, port)| {
            (!port.repeat || index == last)
                && copies
                    .as_ref()
                    .is_none_or(|copies| index == last || !port.name.starts_with(copies))
                && display_text(&port.name)
                && names.insert(&port.name)
                && port
                    .default
                    .as_ref()
                    .is_none_or(|value| port.kind.accepts(value))
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::eval_state::drivers::ValueKind;

    fn port(name: &str, repeat: bool) -> NamedPort {
        NamedPort {
            name: name.into(),
            kind: ValueKind::Number,
            default: None,
            repeat,
        }
    }

    #[test]
    fn only_the_last_port_repeats_and_its_copies_cannot_clash() {
        assert!(ports(&[port("A", false), port("Value", true)]));
        assert!(ports(&[port("Value", true)]));
        assert!(!ports(&[port("Value", true), port("A", false)]));
        assert!(!ports(&[port("Value 1", false), port("Value", true)]));
    }
}
