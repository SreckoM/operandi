//! Auto Select (spec selection-mode-buttons 2026-12-20, SMB-40..46): a
//! global switch. In Vertices, Edges or Polygons mode with nothing
//! selected, a plain click on another kind of element switches to that
//! element's mode and selects it in the same click (SMB-42). With
//! something selected, clicks work as usual (SMB-43).
//!
//! Only plain clicks with no tool live (SMB-45/46 are open): Shift/Ctrl
//! clicks, lassos, double-clicks and presses while a tool is live keep
//! today's behaviour until research measures them.
use super::*;
use operandi_core::command_runtime::CommandState;

/// The refusal outside the component modes (SMB-41, our own words).
const COMPONENT_MODES_ONLY: &str = "Auto Select works only in Vertices, Edges or Polygons mode";

/// The selection mode an element belongs to.
fn element_mode(hit: Component) -> Option<Mode> {
    match hit {
        Component::Vertex(_) => Some(Mode::Vertex),
        Component::Edge(..) => Some(Mode::Edge),
        Component::Polygon(_) => Some(Mode::Polygon),
        Component::Item => None,
    }
}

fn is_component_mode(mode: Mode) -> bool {
    matches!(mode, Mode::Vertex | Mode::Edge | Mode::Polygon)
}

impl Operandi {
    /// SMB-42: the press switches the mode and selects the element under
    /// the pointer, when Auto Select applies. None leaves the press to the
    /// usual click.
    pub(super) fn auto_select_press(
        &mut self,
        pos: Pos2,
        r: Rect,
        modifiers: egui::Modifiers,
    ) -> Option<input::GestureKind> {
        let mode = self.editor.scene.selection.mode;
        if !self.selection_preferences.auto_select
            || !modifiers.is_none()
            || !is_component_mode(mode)
            || self.editor.session.live.is_some()
            || self.editor.scene.selection.component_count() > 0
        {
            return None;
        }
        // SMB-44: the usual picking of every kind; a point wins when the
        // pointer is right on it (Point Selection Priority).
        let (item, hit) = self.pick_closest(pos, r)?;
        let target = element_mode(hit)?;
        if target == mode {
            return None;
        }
        self.run(Command::Mode(target));
        self.run(Command::BeginSelection);
        self.click_select(Click {
            hit: Some((item, hit)),
            how: ClickHow::Replace,
            over_skipped_mesh: false,
        });
        self.run(Command::EndSelection { cancel: false });
        self.selection_status();
        Some(input::GestureKind::Blocked)
    }

    /// `componentMode.autoSelect [on:bool]`: bare toggles. Refused outside
    /// the component modes, where the switch keeps its state (SMB-41).
    pub(crate) fn auto_select_line(&mut self, rest: &str) {
        if !is_component_mode(self.editor.scene.selection.mode) {
            self.status = COMPONENT_MODES_ONLY.into();
            self.last_failure = Some(self.status.clone());
            return;
        }
        let on = match command_handlers::on_word(rest) {
            Ok(on) => on.unwrap_or(!self.selection_preferences.auto_select),
            Err(e) => {
                self.status = e;
                return;
            }
        };
        self.selection_preferences.auto_select = on;
        self.status = format!("Auto Select {}", if on { "on" } else { "off" });
        if let Err(error) = self
            .selection_preferences
            .save(&self.environment.paths().selection_preferences())
        {
            self.status = format!("Auto Select changed; could not save it: {error}");
        }
    }

    /// Lit while on; greyed outside the component modes (SMB-41).
    pub(crate) fn auto_select_state(&self) -> CommandState {
        let mut state = CommandState::lit(self.selection_preferences.auto_select);
        if !is_component_mode(self.editor.scene.selection.mode) {
            state.unavailable = Some(COMPONENT_MODES_ONLY.into());
        }
        state
    }
}
