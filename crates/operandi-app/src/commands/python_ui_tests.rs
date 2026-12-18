//! Python scripting in the app: the console and menu entries always show
//! (no switch since 2026-11-30); scripts run between frames through the
//! typed-line path, as one undo step, with their output and errors in the
//! Script Console.
use crate::python_ui::Line;
use crate::tests::{box_app, draw};
use crate::*;

const SIZE: egui::Vec2 = egui::vec2(1400., 900.);

fn frames(a: &mut Operandi, ctx: &Context, n: usize) {
    for _ in 0..n {
        let _ = draw(a, ctx, SIZE, vec![]);
    }
}

fn system_lines(a: &Operandi, ctx: &Context) -> Vec<String> {
    let model = a.menu_model(ctx);
    let Some(system) = model.iter().find(|m| m.title == "System") else {
        return Vec::new();
    };
    system
        .entries
        .iter()
        .filter_map(|e| match e {
            crate::app_menu::Entry::Item(crate::app_menu::Item {
                action: crate::app_menu::Action::Line(n),
                ..
            }) => crate::app_menu::action_line(*n),
            _ => None,
        })
        .collect()
}

#[test]
fn the_console_and_menu_entries_always_show() {
    let ctx = Context::default();
    let mut a = box_app();
    let lines = system_lines(&a, &ctx);
    assert!(
        lines.iter().any(|l| l == "operandi.python.console"),
        "{lines:?}"
    );
    assert!(lines.iter().any(|l| l == "operandi.python.runScript"));
    a.execute("operandi.python.console");
    assert!(a.python.open);
    a.python
        .log
        .push(Line::Error("Traceback: a red line".into()));
    a.python.log.push(Line::Output("an output line".into()));
    frames(&mut a, &ctx, 2);
    // The console keeps its place like other floating windows (UIC-183).
    assert!(a.palettes.places.contains_key("scriptConsole"));
    assert!(a.scripts_folder().ends_with("Scripts"));
}

/// One Python thread runs one script at a time; these tests take turns.
#[cfg(feature = "python")]
pub(crate) static TURN: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Runs a script from the command line and draws frames until it ends.
#[cfg(feature = "python")]
fn run_script(a: &mut Operandi, ctx: &Context, code: &str) -> operandi_python::Outcome {
    a.python.last = None;
    a.execute(&format!("operandi.python.run code:{{{code}}}"));
    for _ in 0..500 {
        frames(a, ctx, 1);
        if let Some(o) = a.python.last.take() {
            return o;
        }
    }
    panic!("the script didn't finish: {} {:?}", a.status, a.python.log);
}

#[cfg(feature = "python")]
#[test]
fn a_script_runs_typed_lines_as_one_undo_step() {
    let _turn = TURN.lock().unwrap_or_else(|p| p.into_inner());
    let ctx = Context::default();
    let mut a = box_app();
    a.run(Command::Mode(Mode::Item));
    let id = a.editor.scene.active().unwrap().id;
    let before = a.editor.history.undo.len();
    let out = run_script(
        &mut a,
        &ctx,
        &format!(
            "import operandi\nfor y in (1, 2, 3):\n    operandi.set_channel({id}, 'pos.Y', y)\nprint(operandi.run('no.such.thing', check=False))"
        ),
    );
    assert!(out.ok, "{:?}", out.error);
    assert_eq!(out.output, "False\n");
    assert_eq!(a.editor.scene.item(id).unwrap().transform.translation.y, 3.);
    assert_eq!(
        a.editor.history.undo.len(),
        before + 1,
        "one step (UIC-227)"
    );
    a.execute("app.undo");
    assert_eq!(a.editor.scene.item(id).unwrap().transform.translation.y, 0.);
}

#[cfg(feature = "python")]
#[test]
fn tool_ready_reports_the_running_app_tool_without_changing_it() {
    let _turn = TURN.lock().unwrap_or_else(|p| p.into_inner());
    let ctx = Context::default();
    let mut a = box_app();
    a.run(Command::Mode(Mode::Item));
    a.execute("operandi.tool.ready");
    assert_eq!(a.status, "true");
    let query = |a: &mut Operandi, expected: &str| {
        let scene = a.editor.scene.clone();
        let session = a.editor.session.clone();
        let mark = a.editor.history_mark();
        let undo = a.editor.history.undo.clone();
        let redo = a.editor.history.redo.clone();
        let output = run_script(
            a,
            &ctx,
            "import operandi\nvalue = operandi.query('operandi.tool.ready')\nprint(type(value).__name__, value)",
        );
        assert!(output.ok, "{:?}", output.error);
        assert_eq!(output.output, expected);
        assert_eq!(a.editor.scene, scene);
        assert!(a.editor.session == session);
        assert_eq!(a.editor.history_mark(), mark);
        assert!(a.editor.history.undo == undo);
        assert!(a.editor.history.redo == redo);
    };
    query(&mut a, "bool True\n");
    a.run(Command::Activate(Tool::Move));
    assert!(a.editor.session.has_active_task());
    query(&mut a, "bool False\n");
    assert!(a.editor.session.has_active_task());
    a.run(Command::Cancel);
    query(&mut a, "bool True\n");
}

#[cfg(feature = "python")]
#[test]
fn a_script_error_shows_in_the_console_and_the_app_carries_on() {
    let _turn = TURN.lock().unwrap_or_else(|p| p.into_inner());
    let ctx = Context::default();
    let mut a = box_app();
    let scene = a.editor.scene.clone();
    let out = run_script(&mut a, &ctx, "print('hi')\nraise ValueError('nope')");
    assert!(!out.ok);
    assert!(
        a.python
            .log
            .iter()
            .any(|l| matches!(l, Line::Error(t) if t.contains("ValueError: nope")))
    );
    assert!(a.status.starts_with("Script failed"), "{}", a.status);
    assert_eq!(a.editor.scene, scene);
    // A script can't start another one.
    let out = run_script(
        &mut a,
        &ctx,
        "import operandi\noperandi.run('operandi.python.run code:{1}')",
    );
    assert!(
        out.error
            .is_some_and(|t| t.contains("can't start another script"))
    );
    let out = run_script(&mut a, &ctx, "print(6 * 7)");
    assert_eq!(out.output, "42\n");
}

/// With USD in the build, the USD bridge carries a static Python of its
/// own and exports its symbols. Python must still start as ours: the
/// interpreter that runs finds the standard library of its own version
/// (2026-11-26: the app's calls bound to the bridge's Python, which looked
/// for its library under our Python's home and failed with "Failed to
/// import encodings module"; operandi-usd/build.rs links ours first).
#[cfg(all(feature = "python", feature = "usd"))]
#[test]
fn python_starts_as_our_own_beside_the_usd_bridge() {
    let _turn = TURN.lock().unwrap_or_else(|p| p.into_inner());
    let ctx = Context::default();
    let mut a = box_app();
    let out = run_script(
        &mut a,
        &ctx,
        "import os, sys, encodings\nv = sys.version_info\nlib = os.path.join(sys.base_prefix, 'lib', f'python{v.major}.{v.minor}', 'encodings')\nprint(os.path.dirname(encodings.__file__) == lib or os.path.dirname(encodings.__file__))",
    );
    assert!(out.ok, "{:?}", out.error);
    assert_eq!(out.output, "True\n");
}
