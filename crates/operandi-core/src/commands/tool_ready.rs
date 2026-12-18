//! Read whether the editor's modeling work is committed and no tool is open.

use crate::{Command, Editor, command_exec};
use serde_json::{Map, Value};

pub(crate) const NAME: &str = "operandi.tool.ready";

/// The registry's handler for this read-only command (UIC-163, UIC-225).
pub(crate) fn run(
    _: &mut Editor,
    _: &str,
    _: &Map<String, Value>,
) -> Result<Option<Command>, String> {
    Ok(None)
}

/// A query changes neither the scene nor the tool or undo history.
pub(crate) fn answer(
    editor: &Editor,
    name: &str,
    args: &Map<String, Value>,
) -> Option<Result<String, String>> {
    (name == NAME).then(|| {
        command_exec::check_args(name, args)?;
        Ok((editor.backup_ready() && !editor.session.has_active_task()).to_string())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Component, Mode, Parameters, Tool, command_line};
    use glam::DVec3;

    fn mesh_editor() -> Editor {
        let mut editor = Editor::default();
        editor.dispatch(Command::NewMesh).unwrap();
        editor.scene.active_mut().unwrap().mesh = crate::cube_geometry(DVec3::ZERO, DVec3::ONE)
            .unwrap()
            .into();
        editor.dispatch(Command::Mode(Mode::Polygon)).unwrap();
        editor
            .dispatch(Command::Select {
                item: editor.scene.selection.item.unwrap(),
                hit: Component::Polygon(0),
                replace: true,
                remove: false,
            })
            .unwrap();
        editor
    }

    fn check(editor: &mut Editor, ready: bool) {
        let before = editor.clone();
        let text = command_line::run_line(editor, NAME)
            .unwrap()
            .unwrap()
            .unwrap();
        assert_eq!(text, ready.to_string(), "the query returns a JSON boolean");
        assert!(
            *editor == before,
            "the query left the scene, tool session and undo/redo history untouched"
        );
    }

    #[test]
    fn tool_ready_waits_for_selection_drag_and_rejects_arguments() {
        check(&mut Editor::default(), true);
        let mut editor = mesh_editor();
        check(&mut editor, true);
        editor.dispatch(Command::BeginSelection).unwrap();
        check(&mut editor, false);
        editor
            .dispatch(Command::EndSelection { cancel: true })
            .unwrap();
        check(&mut editor, true);
        let before = editor.clone();
        assert!(
            command_line::run_line(&mut editor, "operandi.tool.ready unexpected:true")
                .unwrap()
                .is_err()
        );
        assert!(editor == before);
    }

    #[test]
    fn tool_ready_waits_for_armed_or_previewed_tools_and_cancel_or_drop() {
        let mut editor = mesh_editor();
        editor.dispatch(Command::Activate(Tool::Move)).unwrap();
        assert!(
            editor.backup_ready(),
            "an armed Move has no uncommitted work"
        );
        check(&mut editor, false);
        editor
            .dispatch(Command::Preview(Parameters {
                delta: DVec3::X,
                ..editor.session.live.as_ref().unwrap().params.clone()
            }))
            .unwrap();
        assert!(!editor.backup_ready(), "Move has a pending preview");
        check(&mut editor, false);
        editor.dispatch(Command::Cancel).unwrap();
        check(&mut editor, true);

        editor.dispatch(Command::ArmCone).unwrap();
        check(&mut editor, false);
        editor.dispatch(Command::Drop).unwrap();
        check(&mut editor, true);
    }

    #[test]
    fn tool_ready_waits_for_idle_channel_haul_and_preserves_redo() {
        let mut editor = mesh_editor();
        editor.dispatch(Command::NewMesh).unwrap();
        editor.dispatch(Command::Undo).unwrap();
        assert!(!editor.history.redo.is_empty());
        check(&mut editor, true);
        let id = editor.scene.selection.item.unwrap();
        editor.select_channels(&[crate::animation::ChannelKey::new(id, "pos.X")], false);
        editor.dispatch(Command::ArmChannelHaul).unwrap();
        assert!(
            editor.backup_ready(),
            "idle Channel Haul has no pending work"
        );
        check(&mut editor, false);
        editor.dispatch(Command::Cancel).unwrap();
        check(&mut editor, true);
    }
}
