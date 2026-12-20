//! Edges To Curves in the app (`pmodel.edgeToCurveCMD`, spec E2C-01..17;
//! core in `operandi_core::edges_to_curves`). The Edge tab button, the
//! Edge menu entry and the Curves tab button run it bare, which opens its
//! dialog (Curve Type, Create New Mesh; UIC-80..99). With a `curveType:`
//! it runs at once. OK runs the line with the dialog's values, so the
//! record replays them (UIC-224); values are remembered (UIC-95).
use crate::*;
use create_tools::curve_hands_on::CurveDialog;
use operandi_core::edges_to_curves::EdgeCurveType;

pub(crate) const VERB: &str = "pmodel.edgeToCurveCMD";
const TITLE: &str = "Edges To Curves";

fn rows() -> Vec<form::Row> {
    use form::Row;
    let types: Vec<&str> = EdgeCurveType::ALL.iter().map(|t| t.label()).collect();
    vec![
        Row::choice("curveType", "Curve Type", &types, 0).tip(
            "Polyline: straight spans. Spline Curve: through every point. Bezier Curve: smooth handles. B-Spline Curve: the points pull the curve",
        ),
        Row::check("createNewMesh", "Create New Mesh", false)
            .tip("Put the curves in a new Curve Mesh item; the mesh keeps its polygons and points"),
    ]
}

/// The line the dialog's values run.
fn line(values: &form::Values) -> String {
    let kind = EdgeCurveType::ALL
        .get(values.choice("curveType"))
        .copied()
        .unwrap_or_default();
    format!(
        "{VERB} curveType:{} createNewMesh:{}",
        kind.script_name(),
        values.bool("createNewMesh")
    )
}

/// `curveType:` and `createNewMesh:` bound by name or position (UIC-162).
fn parse(rest: &str) -> std::result::Result<(Option<EdgeCurveType>, Option<bool>), String> {
    use operandi_core::{command_args, command_line};
    let tokens = command_line::tokens(rest)?;
    let args = command_args::bind(VERB, &tokens, &["curveType", "createNewMesh"])?;
    let kind = args[0].map(EdgeCurveType::named).transpose()?;
    let new_mesh = args[1]
        .map(|v| command_args::boolean("createNewMesh", v))
        .transpose()?;
    Ok((kind, new_mesh))
}

impl Operandi {
    /// `pmodel.edgeToCurveCMD [curveType:<type>] [createNewMesh:<bool>]`:
    /// with a Curve Type it runs; without, the dialog asks for it
    /// (E2C-02).
    pub(crate) fn edges_to_curves_line(&mut self, rest: &str) {
        let (kind, new_mesh) = match parse(rest) {
            Ok(parsed) => parsed,
            Err(why) => {
                self.last_failure = Some(why.clone());
                self.status = why;
                return;
            }
        };
        if let Some(kind) = kind {
            let new_mesh = new_mesh.unwrap_or(false);
            if self.run_ok(Command::EdgesToCurves { kind, new_mesh }) {
                self.status = format!(
                    "{TITLE} ({}) done{}",
                    kind.label(),
                    if new_mesh { " in a new Curve Mesh" } else { "" }
                );
            }
            return;
        }
        if self.curve_dialog.is_some() || self.has_modal() {
            self.status = format!("Close the open dialog before {TITLE}");
            return;
        }
        let mut dialog = self.form_dialog(TITLE, rows());
        if let Some(new_mesh) = new_mesh {
            dialog
                .values
                .set("createNewMesh", form::Value::Bool(new_mesh));
        }
        self.curve_dialog = Some(CurveDialog::EdgesToCurves(dialog));
    }

    /// The dialog's OK: run its line; a refusal keeps it open with the
    /// reason.
    pub(crate) fn edges_to_curves_ok(&mut self, mut dialog: form::Dialog) {
        let ok = self.execute_dialog_line(&line(&dialog.values)).is_ok();
        if ok {
            self.remember_form(&dialog);
        } else {
            dialog.error = Some(self.status.clone());
            self.curve_dialog = Some(CurveDialog::EdgesToCurves(dialog));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{draw, key};

    /// A cube in Edge mode with a run of two edges selected.
    fn strip_app() -> Operandi {
        let mut a = Operandi::empty();
        a.run(Command::NewMesh);
        let mesh = operandi_core::Mesh::box_mesh(glam::DVec3::ZERO, glam::DVec3::ONE, 0).unwrap();
        let edges = mesh.edges();
        let first = edges[0];
        let next = *edges
            .iter()
            .find(|&&(x, y)| (x, y) != first && (x == first.1 || y == first.1))
            .unwrap();
        a.editor.scene.active_mut().unwrap().mesh = mesh.into();
        a.run(Command::Mode(Mode::Edge));
        a.editor.scene.selection.edges = vec![first, next].into();
        a
    }

    #[test]
    fn bare_line_opens_the_dialog_and_ok_records_the_values() {
        let mut a = strip_app();
        let ctx = Context::default();
        let size = vec2(1400., 900.);
        let before = a.editor.scene.clone();
        a.execute_from(operandi_core::Source::Button, "Edges To Curves");
        assert!(
            matches!(a.curve_dialog, Some(CurveDialog::EdgesToCurves(_))),
            "{}",
            a.status
        );
        draw(&mut a, &ctx, size, vec![]);
        draw(&mut a, &ctx, size, vec![key(Key::Escape)]);
        assert!(a.curve_dialog.is_none());
        assert_eq!(a.editor.scene, before, "Cancel changes nothing");
        a.execute(VERB);
        let Some(CurveDialog::EdgesToCurves(d)) = a.curve_dialog.as_mut() else {
            panic!("no dialog: {}", a.status);
        };
        d.values.set("curveType", form::Value::Choice(2));
        draw(&mut a, &ctx, size, vec![]);
        draw(&mut a, &ctx, size, vec![key(Key::Enter)]);
        assert!(a.curve_dialog.is_none(), "{}", a.status);
        let mesh = &a.editor.scene.active().unwrap().mesh;
        assert_eq!(mesh.faces.len(), 7, "one Bezier added, faces kept");
        let records = &a.editor.history.undo.last().unwrap().records.0;
        assert!(
            records[0].line.contains("curveType:bezier"),
            "{}",
            records[0].line
        );
    }

    #[test]
    fn typed_arguments_run_at_once_and_new_mesh_adds_an_item() {
        let mut a = strip_app();
        let items = a.editor.scene.items.len();
        let source = a.editor.scene.selection.item;
        a.execute(&format!("{VERB} curveType:bspline createNewMesh:true"));
        assert!(a.curve_dialog.is_none());
        assert_eq!(a.editor.scene.items.len(), items + 1, "{}", a.status);
        let new = a.editor.scene.items.last().unwrap();
        assert_eq!(new.name, "Curve Mesh");
        assert_eq!(new.mesh.faces.len(), 1);
        assert_eq!(a.editor.scene.selection.item, Some(new.id), "E2C-40");
        assert_ne!(a.editor.scene.selection.item, source);
        a.execute(&format!("{VERB} curveType:nonsense"));
        assert!(a.last_failure.is_some() || a.status.contains("curveType"));
    }
}
