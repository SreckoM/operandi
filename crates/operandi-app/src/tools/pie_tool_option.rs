//! Pie slots that set one option of the live tool (spec PIE-07, the
//! Topology Pen options pie on Ctrl+5).
//!
//! The line `operandi.pie.toolOption tool:<name> attr:<row> value:<v>`
//! changes the live tool's Tool Properties row `attr` (by key or label)
//! exactly as the panel does, with the panel's own undo, and Tool
//! Properties shows the new value. `value:toggle` flips an on/off row; any
//! other value is one choice of a choice row. The slot is greyed with
//! "Start <tool> first" until that tool is active, and with the row's own
//! reason while the row is greyed; it shows the row's live state (ticked
//! toggle, or a filled dot on the current choice).
use crate::live_fields::{LiveFields, live_tool};
use crate::pie_menu::Mark;
use crate::workbench::bound;
use crate::*;

/// The command a pie option slot runs.
pub(crate) const COMMAND: &str = "operandi.pie.toolOption";
/// The value that flips an on/off row.
const TOGGLE: &str = "toggle";

/// A parsed option line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ToolOption {
    pub tool: String,
    pub attr: String,
    pub value: String,
}

impl ToolOption {
    fn toggles(&self) -> bool {
        self.value.eq_ignore_ascii_case(TOGGLE)
    }
}

/// The option a line sets, when it is an option line with all three
/// arguments.
pub(crate) fn parse(line: &str) -> Option<ToolOption> {
    let (verb, rest) = line.trim().split_once(char::is_whitespace)?;
    if !verb.eq_ignore_ascii_case(COMMAND) {
        return None;
    }
    let b = bound(COMMAND, rest, &["tool", "attr", "value"]).ok()?;
    Some(ToolOption {
        tool: b[0].clone()?,
        attr: b[1].clone()?,
        value: b[2].clone()?,
    })
}

impl Operandi {
    /// Whether the tool a pie option names is the active one. Topology
    /// Pen runs as a utility over the Tweak tool, so it is asked for by
    /// its own state.
    fn tool_option_open(&self, tool: &str) -> bool {
        if tool.eq_ignore_ascii_case("Topology Pen") {
            return self.topology_pen_open();
        }
        live_tool(self).is_some_and(|l| l.tool.label().eq_ignore_ascii_case(tool))
    }

    /// The option's current value, or why its slot is greyed.
    fn tool_option_value(&self, o: &ToolOption) -> std::result::Result<String, String> {
        if !self.tool_option_open(&o.tool) {
            return Err(format!("Start {} first", o.tool));
        }
        self.tool_attr_peek::<LiveFields>(&o.attr)
            .unwrap_or_else(|| Err(format!("Start {} first", o.tool)))
    }

    /// A pie option slot's reason for being greyed and its mark.
    pub(crate) fn pie_tool_option_state(&self, line: &str) -> Option<(Option<String>, Mark)> {
        parse(line).map(|o| self.tool_option_state(&o))
    }

    fn tool_option_state(&self, o: &ToolOption) -> (Option<String>, Mark) {
        match self.tool_option_value(o) {
            Err(why) => (Some(why), Mark::Plain),
            Ok(now) if o.toggles() => (None, Mark::Toggle(now == "true")),
            Ok(now) => (None, Mark::Choice(now.eq_ignore_ascii_case(&o.value))),
        }
    }

    /// Run an option line: set (or flip) the row through Tool Properties.
    fn run_tool_option(&mut self, rest: &str) -> std::result::Result<String, String> {
        let o = parse(&format!("{COMMAND} {rest}"))
            .ok_or("Give tool:, attr: and value: (or value:toggle)")?;
        let now = self.tool_option_value(&o)?;
        let value = if o.toggles() {
            (now != "true").to_string()
        } else {
            o.value.clone()
        };
        match self.tool_attr_form::<LiveFields>(&o.attr, &value) {
            Some(Ok(_)) => Ok(format!("{}: {} {value}", o.tool, o.attr)),
            Some(Err(e)) => Err(e),
            None => Err(format!("Start {} first", o.tool)),
        }
    }

    /// `operandi.pie.toolOption`: set the option and report it in the
    /// status bar. Registered in `command_handlers.rs` (the commands area
    /// reaches down to tools, not the other way).
    pub(crate) fn pie_tool_option_command(&mut self, rest: &str) {
        match self.run_tool_option(rest) {
            Ok(status) => self.status = status,
            Err(e) => {
                self.last_failure = Some(e.clone());
                self.status = e;
            }
        }
    }
}
