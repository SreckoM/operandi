//! An input takes one wire (Sylvain, 2026-12-17). A wire let go on an
//! input that already has one asks first: OK replaces the old wire with
//! the new one in one undo step, Cancel keeps the old one (UIC-97).

use operandi_core::rig_schematic::{self, Schematic, Wire};

use super::schematic_delete::wire_selection;
use super::schematic_select::{folded, unwire_line};
use crate::*;

/// A replacement waiting for the user's answer.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ReplaceWire {
    pub message: String,
    /// The old wire's unwire and the new wire, folded into one step.
    pub lines: Vec<String>,
}

/// The wire already going into input `to_port` of node `to`, if any.
/// Locked wires (a constraint's output to its item's world, Q5) don't
/// count: they can't be replaced and the world isn't wired by hand.
pub(crate) fn existing<'a>(model: &'a Schematic, to: &str, to_port: &str) -> Option<&'a Wire> {
    model
        .wires
        .iter()
        .find(|w| w.to == to && w.to_port == to_port && !w.locked)
}

/// "Torus pos.X": a node's name and port, for the question.
fn named(model: &Schematic, key: &str, port: &str) -> String {
    let label = model
        .nodes
        .iter()
        .find(|n| n.key == key)
        .map_or(key, |n| n.label.as_str());
    format!("{label} {port}")
}

/// What to do with `line`, the new wire from `from:from_port` into
/// `to:to_port`: `Ok(line)` to run it now, or `Err` with the question to
/// ask when the input is taken. `None` when it's the same wire again.
pub(crate) fn check(
    model: &Schematic,
    (from, from_port): (&str, &str),
    (to, to_port): (&str, &str),
    line: String,
) -> Option<std::result::Result<String, ReplaceWire>> {
    let Some(old) = existing(model, to, to_port) else {
        return Some(Ok(line));
    };
    if old.from == from && old.from_port == from_port {
        return None;
    }
    // A kit driver's wire selects nothing: leave it to the command.
    let Some(sel) = wire_selection(old) else {
        return Some(Ok(line));
    };
    let message = format!(
        "{} already has a wire from {}. Replace it with the wire from {}?",
        named(model, to, to_port),
        named(model, &old.from, &old.from_port),
        named(model, from, from_port),
    );
    Some(Err(ReplaceWire {
        message,
        lines: folded("Replace Wire", vec![unwire_line(&sel), line]),
    }))
}

impl Operandi {
    /// Runs `line` unless the input is taken; then asks first. The whole
    /// rig is checked, not only this page: an input wired from a node on
    /// another page (drawn as a stub here) is taken too.
    pub(super) fn schematic_connect_checked(
        &mut self,
        from: (&str, &str),
        to: (&str, &str),
        line: String,
        lines: &mut Vec<String>,
    ) {
        let rig = rig_schematic::build(&self.editor.scene);
        match check(&rig, from, to, line) {
            None => self.status = "Those ports are already wired".into(),
            Some(Ok(line)) => lines.push(line),
            Some(Err(ask)) => self.schematic.replace = Some(ask),
        }
    }

    /// The Replace Wire question while one is waiting.
    pub(super) fn schematic_replace_dialog(&mut self, ctx: &Context, lines: &mut Vec<String>) {
        let Some(ask) = self.schematic.replace.clone() else {
            return;
        };
        match self.show_confirm(ctx, "Replace Wire", &ask.message, &[]) {
            crate::form::Outcome::Ok => {
                self.schematic.replace = None;
                lines.extend(ask.lines);
            }
            crate::form::Outcome::Cancel => {
                self.schematic.replace = None;
                self.status = "Kept the wire that was there".into();
            }
            _ => {}
        }
    }
}
