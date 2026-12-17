//! Python scripting (master plan F15 / A23, kits plan K3): an embedded
//! CPython and the `operandi` module scripts import.
//!
//! What a script can do, all through the same doors as the command line,
//! menus and the MCP bridge (UIC-160..165):
//! - `operandi.run("line")` runs any registered command and reports the
//!   command's own result: success, or failure with its message. Nothing
//!   is inferred from the undo list.
//! - `operandi.query("line")` runs a query (UIC-163) and gives its answer
//!   (JSON answers come back as Python values).
//! - `with operandi.undo_group("name"):` folds every step the block makes
//!   into one undo step, named `name`.
//! - A whole script is one undo step too (UIC-227: a command that runs
//!   commands is one step), named after the script, or after its one
//!   group when it made just that.
//! - `operandi.mesh_get` / `operandi.mesh_set` read and write a mesh
//!   item's points and polygons in bulk (K9), one undo step per write.
//!
//! How it runs. Python lives on one worker thread for the life of the
//! process (it is Python's main thread). A script runs there; each call
//! into Operandi is a [`Request`] sent to whoever started the script,
//! which answers it on its own thread through a [`Host`]: the app between
//! frames (so the window stays live and Stop works), a test or the
//! headless bridge in a loop ([`run_blocking`]). A Python error never
//! crosses into Rust as a panic: the script ends with its traceback in
//! [`Outcome::error`]. [`Script::stop`] raises `KeyboardInterrupt` in the
//! script.
//!
//! Without the `python` feature the crate still builds; every script then
//! reports that Python isn't in this build.
use operandi_core::Editor;
use operandi_core::script_mesh::MeshData;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

#[cfg(feature = "python")]
mod embed;
pub mod kit_jobs;
pub mod kit_worker;
#[cfg(feature = "python")]
mod meshop;

/// Makes this build's Python the engine Python Mesh Ops run on
/// (operandi-core `meshop_python.rs`). Without the `python` feature it
/// does nothing and the ops say Python isn't in this build. Safe to call
/// more than once; the interpreter itself starts with the first run.
pub fn install_meshop_engine() {
    #[cfg(feature = "python")]
    {
        static ONCE: std::sync::Once = std::sync::Once::new();
        ONCE.call_once(|| {
            operandi_core::meshop_python::install_engine(std::sync::Arc::new(meshop::Engine));
        });
    }
}

/// The app's start-up for Python Mesh Ops: the engine and the
/// installation's approval key in `data_root` (so approvals last between
/// sessions). A key that can't be kept is logged; approvals then last
/// until Operandi quits.
pub fn setup_meshops(data_root: &std::path::Path) {
    install_meshop_engine();
    if let Err(e) =
        operandi_core::meshop_python::use_trust_key_file(&data_root.join("python_meshop.key"))
    {
        eprintln!("Python Mesh Op approvals won't last after quitting: {e}");
    }
}

/// What a finished script left.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Outcome {
    /// It ran to the end without an exception.
    pub ok: bool,
    /// Everything it printed (stdout and stderr, in order), including
    /// what [`Script::take_output`] already handed out.
    pub output: String,
    /// The traceback of the exception that ended it.
    pub error: Option<String>,
}

/// One piece of printed text.
#[derive(Clone, Debug, PartialEq)]
pub struct Printed {
    pub text: String,
    /// From stderr (shown in red, as errors are).
    pub error: bool,
}

/// A call from a script into Operandi.
#[derive(Debug)]
pub enum Request {
    /// A command line; the answer text for a line that answers.
    Run(String),
    /// A query line; its answer.
    Query(String),
    /// `undo_group` opened, with its name.
    GroupBegin(String),
    /// The innermost `undo_group` closed.
    GroupEnd,
    MeshGet(Option<u64>),
    /// `operandi.mesh_get(data=True)`: the mesh's maps and per-polygon
    /// data as JSON (`script_mesh::mesh_extra`).
    MeshExtra(Option<u64>),
    /// A file's meshes, read without importing (interchange/file_meshes.rs).
    FileMeshes(String),
    /// One item's animation (animation/script_anim.rs).
    AnimGet(u64),
    /// Writes an item's channels or removes its rig pieces: id and JSON.
    AnimSet(u64, String),
    /// Every item a file would import, with its animation, unimported.
    FileItems(String),
    /// How files are turned when read: Import's up axis.
    FileAxes,
    /// The undo history's labels and marks.
    History,
    /// An export of the scene (scene.saveAs's arguments as JSON); its notes.
    Export(String),
    /// A file's materials, read without importing (script_mesh/material.rs).
    FileMaterials(String),
    /// One material's Shader Tree layers, by tag.
    MaterialGet(String),
    /// Writes a material's layers back: tag and JSON data.
    MaterialSet(String, String),
    MeshSet {
        item: Option<u64>,
        points: Vec<[f64; 3]>,
        polygons: Option<Vec<Vec<u32>>>,
        /// Per-polygon data (`operandi_core::script_mesh::POLYGON_DATA`).
        data: serde_json::Map<String, serde_json::Value>,
    },
    /// `operandi.put_items`: many items as one undo step (item_put.rs).
    PutItems(String, operandi_core::item_put::PreparedPuts),
}

/// The answer to a [`Request`].
#[derive(Debug)]
pub enum Reply {
    Text(Option<String>),
    Mesh(u64, MeshData),
    Failed(String),
}

/// Script → host traffic.
#[derive(Debug)]
#[cfg_attr(not(feature = "python"), allow(dead_code))]
pub(crate) enum Msg {
    Request(Request),
    Print(Printed),
    Done(Outcome),
}

/// Who answers a script's calls: the app, or an editor alone.
pub trait Host {
    /// Runs one command line as typed (UIC-160) and returns the command's
    /// own result: `Ok(Some(text))` for a line that answers.
    fn run(&mut self, line: &str) -> Result<Option<String>, String>;
    /// The editor the line runs on (undo groups, bulk mesh data).
    fn editor(&mut self) -> &mut Editor;
    /// Answers a query line; refuses a line that isn't one.
    fn query(&mut self, line: &str) -> Result<String, String> {
        query_editor(self.editor(), line)
    }
}

/// A query on an editor alone: answers and changes nothing (UIC-163).
pub fn query_editor(e: &Editor, line: &str) -> Result<String, String> {
    answer_editor(e, line).unwrap_or_else(|| {
        let name = line.split_whitespace().next().unwrap_or(line);
        Err(format!("{name} isn't a query"))
    })
}

/// The answer to `line` when it is a query (`transform.channel` with
/// `value:?`, `operandi.anim.query`); `None` for a line that acts.
pub fn answer_editor(e: &Editor, line: &str) -> Option<Result<String, String>> {
    use operandi_core::{command_exec, command_line, command_registry};
    // A kit command asked with `?` (kit API 2).
    if let Some(answer) = operandi_core::kit_commands::answer_line(e, line)
        && line
            .split_whitespace()
            .next()
            .is_some_and(|n| operandi_core::kit_commands::find(e, n).is_some())
    {
        return Some(answer);
    }
    let words = match command_line::tokens(line) {
        Ok(w) => w,
        Err(e) => return Some(Err(e.into())),
    };
    let name = words.first()?;
    let entry = command_registry::find(name)?;
    // Only a command with a headless form can answer here. Any other
    // (tools, selection, forms, `command.list`) is not a query: the app runs
    // it as a typed line. Reading its arguments here refused it ("can't run
    // from a script") before the app ever saw it.
    command_exec::spec(entry.name)?;
    let args = match command_line::json_args(entry.name, &words[1..]) {
        Ok(a) => a,
        Err(e) => return Some(Err(e)),
    };
    command_exec::answer(e, name, &args)
}

/// `app.undo` / `app.redo` with a truthful result: refused when there is
/// nothing to undo or redo (the step count is the editor's own list).
/// `None` for other lines.
pub fn check_undo_redo(e: &Editor, line: &str) -> Option<Result<(), String>> {
    match line.split_whitespace().next()? {
        "app.undo" | "Undo" if e.history.undo.is_empty() => Some(Err("Nothing to undo".into())),
        "app.redo" | "Redo" if e.history.redo.is_empty() => Some(Err("Nothing to redo".into())),
        "app.undo" | "Undo" | "app.redo" | "Redo" => Some(Ok(())),
        _ => None,
    }
}

/// An editor on its own as a host: headless commands only (tests, the
/// headless MCP bridge).
pub struct EditorHost<'a>(pub &'a mut Editor);

impl Host for EditorHost<'_> {
    fn run(&mut self, line: &str) -> Result<Option<String>, String> {
        if let Some(ok) = check_undo_redo(self.0, line) {
            ok?;
            let undo = line.starts_with("app.undo") || line.starts_with("Undo");
            let cmd = if undo {
                operandi_core::Command::Undo
            } else {
                operandi_core::Command::Redo
            };
            return self.0.dispatch(cmd).map(|_| None);
        }
        operandi_core::command_line::run_line(self.0, line).unwrap_or_else(|| {
            let name = line.split_whitespace().next().unwrap_or(line);
            Err(format!(
                "{name} needs the running app (it has no headless form)"
            ))
        })
    }
    fn editor(&mut self) -> &mut Editor {
        self.0
    }
}

/// Whether this build has Python, and why not when it doesn't.
pub fn available() -> Result<(), String> {
    #[cfg(feature = "python")]
    {
        embed::ensure()
    }
    #[cfg(not(feature = "python"))]
    {
        Err(NOT_BUILT.into())
    }
}

#[cfg(feature = "python")]
const STDLIB_PROBE: &str = include_str!("../../../scripts/python-app-check.py");

/// Exercise the interpreter in a shipped package without opening a window.
pub fn check_bundled() -> Result<String, String> {
    #[cfg(feature = "python")]
    {
        let home = embed::bundled_home().ok_or("Bundled Python home is missing")?;
        let expected = serde_json::to_string(home.to_string_lossy().as_ref())
            .map_err(|err| err.to_string())?;
        let source = format!("expected_home = {expected}\n{STDLIB_PROBE}");
        let outcome = run_blocking(
            &mut EditorHost(&mut Editor::default()),
            Source::file_text(source, "<bundled Python check>"),
        );
        if outcome.ok {
            Ok(outcome.output)
        } else {
            Err(outcome.error.unwrap_or(outcome.output))
        }
    }
    #[cfg(not(feature = "python"))]
    Err(NOT_BUILT.into())
}

/// Console lines to try (the Script Console shows them when empty, and
/// docs/PYTHON_SCRIPTING.md lists them); a test runs every one.
pub const TRY_THESE: &[&str] = &[
    "operandi.run(\"mesh.new\")",
    "operandi.mesh_set([(-.5,-.5,-.5),(.5,-.5,-.5),(.5,.5,-.5),(-.5,.5,-.5),(-.5,-.5,.5),(.5,-.5,.5),(.5,.5,.5),(-.5,.5,.5)], [[0,3,2,1],[4,5,6,7],[0,1,5,4],[2,3,7,6],[1,2,6,5],[0,4,7,3]])",
    "cube = operandi.mesh_get()[\"item\"]",
    "operandi.set_channel(cube, \"pos.Y\", 2)",
    "operandi.query(\"transform.channel\", name=\"pos.Y\", value=\"?\", item=cube)",
    "operandi.set_time(0); operandi.set_key(cube, \"pos.Y\")",
    "operandi.set_time(24); operandi.set_channel(cube, \"pos.Y\", 0); operandi.set_key(cube, \"pos.Y\")",
    "operandi.set_time(12); operandi.query(\"operandi.anim.query\", item=cube, frames=\"12\")[\"channels\"][0][\"values\"][\"12\"]",
    "with operandi.undo_group(\"Nudge\"): operandi.set_channel(cube, \"pos.X\", 1); operandi.set_channel(cube, \"pos.Z\", 1)",
    "operandi.undo()",
    "len(operandi.mesh_get(cube)[\"points\"])",
    "help(operandi)",
];

/// The refusal while another script runs.
pub const BUSY: &str = "A script is already running";

#[cfg(not(feature = "python"))]
const NOT_BUILT: &str = "Python isn't in this build (feature `python`)";

/// The Python version, e.g. "3.13.2".
pub fn version() -> Option<String> {
    #[cfg(feature = "python")]
    {
        embed::version()
    }
    #[cfg(not(feature = "python"))]
    {
        None
    }
}

/// What a script is: a file's text with its name for tracebacks, or a
/// console line (an expression's value prints; names persist between
/// console lines).
#[derive(Clone, Debug)]
pub struct Source {
    pub code: String,
    /// Shown in tracebacks (a file path, or `<console>`).
    pub name: String,
    pub console: bool,
    /// The undo label instead of "Script <file>" (a kit's job).
    pub label: Option<String>,
}

impl Source {
    pub fn file_text(code: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            name: name.into(),
            console: false,
            label: None,
        }
    }
    /// A kit's job (kit API 2): `label` names its undo step.
    pub fn kit(code: impl Into<String>, kit: &str, label: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            name: format!("<kit {kit}>"),
            console: false,
            label: Some(label.into()),
        }
    }
    pub fn console(code: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            name: "<console>".into(),
            console: true,
            label: None,
        }
    }
}

/// A running script. Answer its calls with [`Script::pump`] until it
/// gives its [`Outcome`].
pub struct Script {
    msgs: Receiver<Msg>,
    replies: Sender<Reply>,
    printed: Vec<Printed>,
    output: String,
    /// History marks when each open `undo_group` began, outermost first.
    groups: Vec<(u64, String)>,
    /// The history mark when the script started (first pump).
    start: Option<u64>,
    /// The undo label for the whole script (UIC-227).
    label: String,
    /// A kit's job: even one step takes `label`.
    kit: bool,
    done: Option<Outcome>,
}

/// The undo label of a script: the file's name, or the console line.
#[cfg_attr(not(feature = "python"), allow(dead_code))]
fn label_of(source: &Source) -> String {
    if let Some(label) = &source.label {
        return label.clone();
    }
    if source.console {
        let line: String = source
            .code
            .lines()
            .next()
            .unwrap_or("")
            .chars()
            .take(40)
            .collect();
        format!("Console: {line}")
    } else {
        let name = std::path::Path::new(&source.name)
            .file_name()
            .map_or(source.name.clone(), |n| n.to_string_lossy().into_owned());
        format!("Script {name}")
    }
}

impl Script {
    /// Starts `source` on the Python thread. Refused while another script
    /// runs (one at a time) or when this build has no Python.
    pub fn start(source: Source) -> Result<Script, String> {
        #[cfg(feature = "python")]
        {
            let label = label_of(&source);
            let kit = source.label.is_some();
            let (msgs, replies) = embed::start(source)?;
            Ok(Script {
                msgs,
                replies,
                printed: Vec::new(),
                output: String::new(),
                groups: Vec::new(),
                start: None,
                label,
                kit,
                done: None,
            })
        }
        #[cfg(not(feature = "python"))]
        {
            let _ = source;
            Err(NOT_BUILT.into())
        }
    }

    /// Raises `KeyboardInterrupt` in the running script (Stop, Ctrl+C).
    /// A script inside a long C call (a sleep) stops when it returns.
    pub fn stop(&self) {
        #[cfg(feature = "python")]
        embed::interrupt();
    }

    /// Printed text since the last call.
    pub fn take_output(&mut self) -> Vec<Printed> {
        std::mem::take(&mut self.printed)
    }

    /// Answers the script's calls for up to `budget`, then returns; gives
    /// the outcome once the script has ended.
    pub fn pump(&mut self, host: &mut dyn Host, budget: Duration) -> Option<Outcome> {
        let until = Instant::now() + budget;
        if self.start.is_none() {
            self.start = Some(host.editor().history_mark());
        }
        loop {
            if let Some(done) = self.done.take() {
                return Some(done);
            }
            let wait = until.saturating_duration_since(Instant::now());
            match self.msgs.recv_timeout(wait) {
                Ok(msg) => self.handle(host, msg),
                Err(RecvTimeoutError::Timeout) => return None,
                Err(RecvTimeoutError::Disconnected) => {
                    return Some(self.finish(Outcome {
                        ok: false,
                        output: String::new(),
                        error: Some("The Python thread stopped".into()),
                    }));
                }
            }
        }
    }

    fn handle(&mut self, host: &mut dyn Host, msg: Msg) {
        match msg {
            Msg::Print(p) => {
                self.output.push_str(&p.text);
                self.printed.push(p);
            }
            Msg::Request(r) => {
                let reply = self.serve(host, r);
                // The script may have ended meanwhile; nothing to tell.
                let _ = self.replies.send(reply);
            }
            Msg::Done(outcome) => {
                let finished = self.finish(outcome);
                // UIC-227: the script is one undo step. One step already
                // (a single command or group) keeps its own name.
                let e = host.editor();
                // A kit's job always carries the kit's label.
                let least = if self.kit { 0 } else { 1 };
                if let Some(mark) = self.start
                    && e.steps_since(mark) > least
                {
                    operandi_core::command_exec::fold_steps(e, mark, &self.label);
                }
                self.done = Some(finished);
            }
        }
    }

    /// The outcome with everything printed. A group the script left open
    /// (killed mid-block) is folded too.
    fn finish(&mut self, mut outcome: Outcome) -> Outcome {
        outcome.output = std::mem::take(&mut self.output);
        self.groups.clear();
        outcome
    }

    fn serve(&mut self, host: &mut dyn Host, request: Request) -> Reply {
        match request {
            Request::Run(line) => match host.run(&line) {
                Ok(text) => Reply::Text(text),
                Err(e) => Reply::Failed(e),
            },
            Request::Query(line) => match host.query(&line) {
                Ok(text) => Reply::Text(Some(text)),
                Err(e) => Reply::Failed(e),
            },
            Request::GroupBegin(name) => {
                let from = host.editor().history_mark();
                self.groups.push((from, name));
                Reply::Text(None)
            }
            Request::GroupEnd => {
                let Some((from, name)) = self.groups.pop() else {
                    return Reply::Failed("No undo group is open".into());
                };
                // Only the outermost group folds; inner ones are part of it.
                if self.groups.is_empty() {
                    let e = host.editor();
                    if e.steps_since(from) > 0 {
                        operandi_core::command_exec::fold_steps(e, from, &name);
                    }
                }
                Reply::Text(None)
            }
            Request::MeshGet(item) => {
                let e = host.editor();
                let id = item.or(e.scene.selection.item);
                match operandi_core::script_mesh::mesh_data(e, id) {
                    Ok(d) => Reply::Mesh(id.unwrap_or_default(), d),
                    Err(e) => Reply::Failed(e),
                }
            }
            Request::MeshExtra(item) => {
                match operandi_core::script_mesh::mesh_extra(host.editor(), item) {
                    Ok(map) => Reply::Text(Some(serde_json::Value::Object(map).to_string())),
                    Err(e) => Reply::Failed(e),
                }
            }
            Request::FileMaterials(path) => {
                match operandi_core::script_mesh::material::file_materials(std::path::Path::new(
                    &path,
                )) {
                    Ok(v) => Reply::Text(Some(v.to_string())),
                    Err(e) => Reply::Failed(e),
                }
            }
            Request::MaterialGet(tag) => {
                match operandi_core::script_mesh::material::material_data(
                    &host.editor().scene,
                    &tag,
                ) {
                    Ok(v) => Reply::Text(Some(v.to_string())),
                    Err(e) => Reply::Failed(e),
                }
            }
            Request::MaterialSet(tag, json) => match serde_json::from_str(&json)
                .map_err(|e| e.to_string())
                .and_then(|data| host.editor().set_material_data(&tag, &data))
            {
                Ok(()) => Reply::Text(None),
                Err(e) => Reply::Failed(e),
            },
            Request::Export(args) => match serde_json::from_str(&args)
                .map_err(|e| e.to_string())
                .and_then(|a| operandi_core::command_exec::export_notes(host.editor(), &a))
            {
                Ok(notes) => Reply::Text(Some(serde_json::json!(notes).to_string())),
                Err(e) => Reply::Failed(e),
            },
            Request::AnimGet(id) => {
                match operandi_core::animation::script_anim::anim_data(&host.editor().scene, id) {
                    Ok(v) => Reply::Text(Some(v.to_string())),
                    Err(e) => Reply::Failed(e),
                }
            }
            Request::AnimSet(id, json) => match serde_json::from_str(&json)
                .map_err(|e| e.to_string())
                .and_then(|data| host.editor().set_anim_data(id, &data))
            {
                Ok(()) => Reply::Text(None),
                Err(e) => Reply::Failed(e),
            },
            Request::FileItems(path) => {
                match operandi_core::interchange::script_items::file_items(path.as_ref()) {
                    Ok(v) => Reply::Text(Some(v.to_string())),
                    Err(e) => Reply::Failed(e),
                }
            }
            Request::FileAxes => {
                let m = operandi_core::interchange::io_options().file_to_scene();
                let cols = [m.x_axis, m.y_axis, m.z_axis].map(|c| [c.x, c.y, c.z]);
                Reply::Text(Some(serde_json::json!(cols).to_string()))
            }
            Request::History => {
                let e = host.editor();
                let step = |s: &std::sync::Arc<operandi_core::Checkpoint>| serde_json::json!({"label": s.label, "mark": s.mark});
                let v = serde_json::json!({
                    "mark": e.history_mark(),
                    "undo": e.history.undo.iter().map(step).collect::<Vec<_>>(),
                    "redo": e.history.redo.iter().rev().map(step).collect::<Vec<_>>(),
                });
                Reply::Text(Some(v.to_string()))
            }
            Request::FileMeshes(path) => {
                match operandi_core::script_mesh::file_meshes(std::path::Path::new(&path)) {
                    Ok(v) => Reply::Text(Some(v.to_string())),
                    Err(e) => Reply::Failed(e),
                }
            }
            Request::MeshSet {
                item,
                points,
                polygons,
                data,
            } => match host
                .editor()
                .set_mesh_data_with(item, points, polygons, &data)
            {
                Ok(()) => Reply::Text(None),
                Err(e) => Reply::Failed(e),
            },
            Request::PutItems(label, puts) => match host.editor().put_prepared(&label, puts) {
                Ok(ids) => Reply::Text(Some(
                    ids.iter().map(u64::to_string).collect::<Vec<_>>().join(" "),
                )),
                Err(e) => Reply::Failed(e),
            },
        }
    }
}

/// Runs `source` to the end on this thread's `host` (tests, the headless
/// bridge, the app's `python_run`). A refusal to start comes back as a
/// failed outcome. Waits its turn (up to a minute) while another script
/// runs.
pub fn run_blocking(host: &mut dyn Host, source: Source) -> Outcome {
    let give_up = Instant::now() + Duration::from_secs(60);
    let mut script = loop {
        match Script::start(source.clone()) {
            Ok(s) => break s,
            Err(e) if e == BUSY && Instant::now() < give_up => {
                std::thread::sleep(Duration::from_millis(10));
            }
            Err(e) => {
                return Outcome {
                    ok: false,
                    output: String::new(),
                    error: Some(e),
                };
            }
        }
    };
    loop {
        if let Some(outcome) = script.pump(host, Duration::from_millis(50)) {
            return outcome;
        }
    }
}

#[cfg(all(test, feature = "python"))]
mod meshop_tests;
#[cfg(all(test, feature = "python"))]
mod tests;

#[cfg(test)]
mod answer_tests {
    use super::*;

    /// Regression: a command with no headless form (a tool, a selection
    /// command, a form edit) used to come back as a failed query ("can't
    /// run from a script"), so a script in the app couldn't run it at all.
    #[test]
    fn a_command_without_a_headless_form_is_not_a_query() {
        let e = Editor::default();
        for line in [
            "tool.set prim.cube on",
            "tool.drop",
            "select.all",
            "operandi.form.add {mesh.new} form:menu.system",
            "command.list",
        ] {
            assert!(answer_editor(&e, line).is_none(), "{line}");
        }
        // Queries still answer, and a line that acts is still refused.
        assert!(answer_editor(&e, "operandi.anim.query").is_some_and(|a| a.is_ok()));
        assert!(query_editor(&e, "tool.set prim.cube on").is_err());
    }
}
