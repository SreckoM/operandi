//! The wiring sweep: does every control actually do something?
//!
//! `every_menu_line_names_its_command` and the UIC-164 check prove each
//! button, menu entry and pie slice names a real command. This sweep goes
//! one step further and *presses* every one of them, headless, then looks
//! for an effect: the scene, the selection, the undo list, the live tool,
//! the view's camera, what the window draws (read through AccessKit), the
//! control's own light, or a side effect (a link opened, text copied).
//!
//! Each line is tried on a box in polygon mode with one polygon selected,
//! then with an edge, a point, the item, and finally on an empty scene,
//! stopping at the first state where it does something. A line that does
//! nothing in every state, or only ever refuses, is reported, as is a
//! button whose greyed state disagrees with what pressing it does, and a
//! toggle whose light doesn't follow it.
//!
//! The second half does the same for Tool Properties: every tool is applied
//! once as it opens and once with one setting changed, and a setting that
//! leaves the result the same is reported.
//!
//! Both are report probes, not gates: they write Markdown and JSON to
//! `development/wiring-sweep/` (or `OPERANDI_WIRING_OUT`) and never fail on
//! what they find. Run them with
//! `cargo test --locked -p operandi-app wiring_sweep -- --ignored --nocapture`
//! (about 10-20 minutes in a debug build; `OPERANDI_WIRING_FILTER=<text>`
//! sweeps only lines containing `<text>`).
use crate::form::command_form as cf;
use crate::tests::{box_app, draw};
use crate::*;
use operandi_core::command_registry as registry;
use std::collections::{BTreeMap, BTreeSet};
use std::panic::{AssertUnwindSafe, catch_unwind};

pub(crate) const SIZE: Vec2 = vec2(1600., 1000.);

/// Lines the sweep never presses: they leave the test process (quit) or
/// reach the network or another program.
pub(super) const SKIP: &[(&str, &str)] = &[
    ("app.quit", "quits the app"),
    ("Quit", "quits the app"),
    ("Check for Updates", "asks the network"),
    ("operandi.help.checkUpdates", "asks the network"),
];

// ---------------------------------------------------------------------
// What a control can be found on

/// Every line a control runs, with where it was found ("menu.view: Show
/// Falloffs"), plus every registry command no control runs ("registry").
pub(super) fn every_line(a: &Operandi) -> BTreeMap<String, Vec<String>> {
    let mut found: BTreeMap<String, Vec<String>> = BTreeMap::new();
    fn walk(form_id: &str, controls: &[cf::Control], found: &mut BTreeMap<String, Vec<String>>) {
        for c in controls {
            if let Some(cf::FormRef::Inline(inner)) = &c.form {
                walk(form_id, &inner.controls, found);
            }
            let Some(line) = c.command.as_deref() else {
                continue;
            };
            let label = if c.label.is_empty() { line } else { &c.label };
            let mut add = |l: &str, how: &str| {
                if l.trim().starts_with('@') || l.trim().is_empty() {
                    return;
                }
                found
                    .entry(l.trim().to_owned())
                    .or_default()
                    .push(format!("{form_id}: {label}{how}"));
            };
            add(line, "");
            for v in c.variants.all() {
                add(v.line(), " (held key)");
            }
        }
    }
    for id in a.forms.ids() {
        if let Some(form) = a.forms.get(id) {
            walk(id, &form.controls, &mut found);
        }
    }
    let commands = command_handlers::registry();
    for entry in commands.iter().map(|c| &c.entry) {
        let line = registry_line(entry);
        let known = found.keys().any(|l| {
            a.commands
                .find_line(l)
                .is_some_and(|(c, _)| c.entry.name == entry.name)
        });
        if !known {
            found.entry(line).or_default().push("registry only".into());
        }
    }
    found
}

/// The line that runs `entry`: its name when nothing is required, else its
/// example.
fn registry_line(entry: &registry::Entry) -> String {
    if entry.args.iter().all(|a| a.optional) {
        entry.name.to_owned()
    } else {
        entry.example.to_owned()
    }
}

// ---------------------------------------------------------------------
// The states a line is tried in

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Setup {
    Polygon,
    Edge,
    Vertex,
    Item,
    Empty,
}

impl Setup {
    const ALL: [Setup; 5] = [
        Setup::Polygon,
        Setup::Edge,
        Setup::Vertex,
        Setup::Item,
        Setup::Empty,
    ];

    fn build(self) -> Operandi {
        if self == Setup::Empty {
            return Operandi::empty();
        }
        let mut a = box_app();
        // Perspective: the pictures show the box, and some commands
        // (Render) only work from it.
        a.camera.view = View::Perspective;
        let first = a
            .editor
            .scene
            .active()
            .map(|i| i.mesh.faces[0].vertices.clone());
        let s = &mut a.editor.scene.selection;
        match self {
            Setup::Polygon => {
                s.mode = Mode::Polygon;
                s.faces = vec![0].into();
            }
            Setup::Edge => {
                s.mode = Mode::Edge;
                if let Some(v) = first {
                    s.edges = vec![(v[0], v[1])].into();
                }
            }
            Setup::Vertex => {
                s.mode = Mode::Vertex;
                s.vertices = vec![0].into();
            }
            Setup::Item => s.mode = Mode::Item,
            Setup::Empty => {}
        }
        a
    }
}

// ---------------------------------------------------------------------
// What the sweep watches

/// Everything the sweep compares before and after a press.
#[derive(Clone)]
struct Snap {
    scene: Scene,
    history: operandi_core::History,
    /// The rest of the editor (live tool, its settings, falloffs...).
    editor_rest: operandi_core::Editor,
    camera: Camera,
    /// What the window draws: one line per AccessKit node.
    ui: Vec<String>,
    /// The line's own light and greyed state.
    on: bool,
    unavailable: Option<String>,
    /// Links opened, text for the clipboard, files shown.
    side: Vec<String>,
    /// View display settings, layouts and preferences, as text.
    settings: Vec<String>,
}

fn snap(a: &mut Operandi, ctx: &Context, line: &str) -> Snap {
    let (ui, window_commands) = ui_lines(a, ctx);
    let state = a.line_state(line).unwrap_or_default();
    let mut editor_rest = a.editor.clone();
    editor_rest.scene = Scene::default();
    editor_rest.history = Default::default();
    Snap {
        scene: a.editor.scene.clone(),
        history: a.editor.history.clone(),
        editor_rest,
        camera: a.camera.clone(),
        ui,
        on: state.on,
        unavailable: state.unavailable,
        side: vec![
            format!("{:?}", a.opened_url),
            format!("{:?}", a.copy_next),
            format!("{:?}", a.revealed_path),
            window_commands,
        ],
        settings: settings(a),
    }
}

/// The view and preference state commands change without the window
/// necessarily showing it (a 3D view's grid, the handle style...).
pub(super) fn settings(a: &Operandi) -> Vec<String> {
    vec![
        format!("{:?}", a.display),
        format!("{:?}", a.displays),
        format!("{:?}", a.views),
        format!("{:?}", a.viewport_preferences),
        format!("{:?}", a.handle_preferences),
        format!("{:?}", a.lasso_style),
        format!("{:?}", a.selection_preferences),
        format!("{:?}", a.ui_preferences),
        format!("{:?}", a.input_preferences),
        format!("{:?}", a.render_preferences),
        format!("{:?}", a.snapping),
        format!("{:?}", a.timeline),
    ]
}

/// Two settling frames, then the third frame's AccessKit nodes as text,
/// sorted. The status line is left out: what a press *says* is judged
/// separately from what it *does*.
/// Also the window commands (resize, close...) those frames sent.
fn ui_lines(a: &mut Operandi, ctx: &Context) -> (Vec<String>, String) {
    let mut sent = Vec::new();
    let mut keep = |out: &egui::FullOutput| {
        for v in out.viewport_output.values() {
            sent.extend(v.commands.iter().map(|c| format!("{c:?}")));
        }
    };
    for _ in 0..2 {
        keep(&draw(a, ctx, SIZE, vec![]));
    }
    let out = draw(a, ctx, SIZE, vec![]);
    keep(&out);
    let status = a.status.clone();
    let mut lines: Vec<String> = out
        .platform_output
        .accesskit_update
        .map(|u| u.nodes)
        .unwrap_or_default()
        .into_iter()
        .map(|(_, n)| n)
        .filter(|n| n.label() != Some(status.as_str()) && n.value() != Some(status.as_str()))
        .map(|n| {
            format!(
                "{:?} {:?} {:?} {:?} {}",
                n.role(),
                n.label().unwrap_or_default(),
                n.value().unwrap_or_default(),
                n.toggled(),
                if n.is_disabled() { "grey" } else { "" }
            )
        })
        .collect();
    lines.sort();
    (lines, sent.join(" "))
}

pub(super) fn context() -> Context {
    let ctx = Context::default();
    theme::install(&ctx);
    ctx.enable_accesskit();
    ctx
}

/// What changed between two snaps, in words.
fn changes(before: &Snap, after: &Snap) -> Vec<&'static str> {
    let mut out = Vec::new();
    if before.scene.selection != after.scene.selection {
        out.push("selection");
    }
    let mut a = before.scene.clone();
    let mut b = after.scene.clone();
    a.selection = Default::default();
    b.selection = Default::default();
    if a != b {
        out.push("scene");
    }
    if before.history != after.history {
        out.push("undo list");
    }
    if before.editor_rest != after.editor_rest {
        out.push("tool/editor state");
    }
    if before.camera != after.camera {
        out.push("view");
    }
    if before.ui != after.ui {
        out.push("window");
    }
    if before.on != after.on {
        out.push("its light");
    }
    if before.settings != after.settings {
        out.push("view settings/preferences");
    }
    if before.side != after.side {
        out.push("side effect");
    }
    out
}

// ---------------------------------------------------------------------
// Pressing one line

#[derive(Clone, Debug, serde::Serialize)]
struct Try {
    setup: String,
    /// Greyed before the press, and why.
    greyed: Option<String>,
    /// What changed ("scene", "window"...).
    changed: Vec<&'static str>,
    /// The status line after the press.
    said: String,
    /// The press failed (`last_failure`).
    refused: bool,
    /// Its light was on before the press.
    was_on: bool,
    panic: Option<String>,
    /// A second press put everything back (it's a toggle), and whether its
    /// light moved with it.
    toggle_light_follows: Option<bool>,
}

fn press(line: &str, setup: Setup) -> Try {
    let ctx = context();
    let mut a = setup.build();
    let before = snap(&mut a, &ctx, line);
    a.status = "Ready".into();
    a.last_failure = None;
    let ran = catch_unwind(AssertUnwindSafe(|| {
        a.execute(line);
        let after = snap(&mut a, &ctx, line);
        (a, after)
    }));
    let (mut a, after) = match ran {
        Ok(r) => r,
        Err(e) => {
            return Try {
                setup: format!("{setup:?}"),
                greyed: before.unavailable,
                changed: vec![],
                said: String::new(),
                refused: false,
                was_on: before.on,
                panic: Some(panic_text(&e)),
                toggle_light_follows: None,
            };
        }
    };
    let changed = changes(&before, &after);
    let said = a.status.clone();
    let refused = a.last_failure.is_some();
    // A toggle: pressing again restores what the first press changed
    // (scene and undo list aside, which only grow).
    let mut toggle_light_follows = None;
    let viewish = changed.iter().all(|c| {
        matches!(
            *c,
            "window" | "its light" | "tool/editor state" | "view settings/preferences"
        )
    });
    if !changed.is_empty() && !refused && viewish {
        let again = catch_unwind(AssertUnwindSafe(|| {
            a.execute(line);
            snap(&mut a, &ctx, line)
        }));
        if let Ok(third) = again
            && third.ui == before.ui
            && third.editor_rest == before.editor_rest
        {
            toggle_light_follows = Some(after.on != before.on);
        }
    }
    Try {
        setup: format!("{setup:?}"),
        greyed: before.unavailable,
        changed,
        said,
        refused,
        was_on: before.on,
        panic: None,
        toggle_light_follows,
    }
}

pub(super) fn panic_text(e: &Box<dyn std::any::Any + Send>) -> String {
    e.downcast_ref::<String>()
        .cloned()
        .or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string()))
        .unwrap_or_else(|| "panic".into())
}

/// What the sweep thinks of a line, worst first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize)]
enum Verdict {
    /// Pressing it crashed.
    Crash,
    /// Not a command at all.
    Unknown,
    /// Did nothing and said nothing, everywhere.
    Dead,
    /// Did nothing, but its light was already on: it picks a choice that
    /// was already picked (Lasso Style: Freeform). Not judged.
    AlreadySet,
    /// Did nothing but said why on the status line, in every state the
    /// sweep makes ("Select keys first"): it needs a set-up the sweep
    /// doesn't make, so it isn't judged.
    NeedsSetup,
    /// Only ever refused (greyed or not); may need a set-up the sweep
    /// doesn't make.
    AlwaysRefused,
    /// Shown enabled, but pressing it refused.
    EnabledButRefuses,
    /// Shown greyed, but pressing it did something.
    GreyedButWorks,
    /// Adds an undo step that changes nothing else.
    EmptyUndo,
    /// A toggle whose light doesn't follow it.
    ToggleUnlit,
    /// Did something.
    Works,
}

#[derive(Debug, serde::Serialize)]
struct LineReport {
    line: String,
    found_on: Vec<String>,
    verdict: Verdict,
    tries: Vec<Try>,
}

fn judge(line: &str, found_on: Vec<String>) -> LineReport {
    let mut tries = Vec::new();
    let mut verdict = None;
    for setup in Setup::ALL {
        let t = press(line, setup);
        let worked = !t.changed.is_empty() && !t.refused;
        let stop = t.panic.is_some() || worked;
        tries.push(t);
        if stop {
            break;
        }
    }
    let unknown_text = |s: &str| {
        s.starts_with("Unknown command") || s == "Unsupported command or arguments; use help"
    };
    let last = tries.last().unwrap();
    if tries.iter().any(|t| t.panic.is_some()) {
        verdict = Some(Verdict::Crash);
    } else if tries.iter().all(|t| unknown_text(&t.said)) {
        verdict = Some(Verdict::Unknown);
    } else if !last.changed.is_empty() && !last.refused {
        let only_undo = last.changed == ["undo list"];
        verdict = Some(if only_undo {
            Verdict::EmptyUndo
        } else if last.greyed.is_some() {
            Verdict::GreyedButWorks
        } else if last.toggle_light_follows == Some(false)
            // Pies light their slices themselves (pie_menu.rs
            // `toggle_state`); menus and tool bars use the line's state.
            && found_on.iter().any(|f| f.starts_with("menu.") || f.starts_with("toolbox."))
        {
            Verdict::ToggleUnlit
        } else {
            Verdict::Works
        });
    }
    let verdict = verdict.unwrap_or_else(|| {
        if tries.iter().any(|t| t.refused && t.greyed.is_none()) {
            Verdict::EnabledButRefuses
        } else if tries.iter().all(|t| t.refused) {
            Verdict::AlwaysRefused
        } else if tries
            .iter()
            .any(|t| !t.said.is_empty() && t.said != "Ready")
        {
            Verdict::NeedsSetup
        } else if tries.iter().any(|t| t.was_on) {
            Verdict::AlreadySet
        } else {
            Verdict::Dead
        }
    });
    LineReport {
        line: line.to_owned(),
        found_on,
        verdict,
        tries,
    }
}

// ---------------------------------------------------------------------
// The control sweep

pub(super) fn out_dir() -> PathBuf {
    let dir = std::env::var_os("OPERANDI_WIRING_OUT").map_or_else(
        || PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../development/wiring-sweep"),
        PathBuf::from,
    );
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Runs `work` over `items` on every core, each thread with its own apps.
pub(super) fn spread<T: Send + Sync, R: Send>(
    items: &[T],
    work: impl Fn(&T) -> R + Sync,
) -> Vec<R> {
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    let next = std::sync::atomic::AtomicUsize::new(0);
    let results = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|s| {
        for _ in 0..threads {
            // The app's frames need a deep stack (the test harness's own
            // threads get RUST_MIN_STACK).
            let builder = std::thread::Builder::new().stack_size(256 << 20);
            builder
                .spawn_scoped(s, || {
                    loop {
                        let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        let Some(item) = items.get(i) else { break };
                        let r = work(item);
                        results.lock().unwrap().push((i, r));
                        if i.is_multiple_of(50) {
                            eprintln!("wiring sweep: {i}/{}", items.len());
                        }
                    }
                })
                .unwrap();
        }
    });
    let mut results = results.into_inner().unwrap();
    results.sort_by_key(|(i, _)| *i);
    results.into_iter().map(|(_, r)| r).collect()
}

pub(super) fn quiet_panics() {
    std::panic::set_hook(Box::new(|_| {}));
}

#[test]
#[ignore = "report probe, 10-20 minutes: cargo test -p operandi-app wiring_sweep -- --ignored"]
fn wiring_sweep_controls() {
    let lines = every_line(&Operandi::empty());
    let filter = std::env::var("OPERANDI_WIRING_FILTER").unwrap_or_default();
    let skip: BTreeSet<&str> = SKIP.iter().map(|(l, _)| *l).collect();
    let todo: Vec<(String, Vec<String>)> = lines
        .into_iter()
        // Queries (`... ?`) only answer; they're not controls.
        .filter(|(l, _)| l.contains(&filter) && !skip.contains(l.as_str()) && !l.ends_with('?'))
        .collect();
    eprintln!("wiring sweep: {} lines", todo.len());
    quiet_panics();
    let reports = spread(&todo, |(line, found)| judge(line, found.clone()));
    let _ = std::panic::take_hook();
    let dir = out_dir();
    std::fs::write(
        dir.join("controls.json"),
        serde_json::to_string_pretty(&reports).unwrap(),
    )
    .unwrap();
    let mut md = String::from("# Wiring sweep: controls\n\n");
    let mut counts: BTreeMap<Verdict, usize> = BTreeMap::new();
    for r in &reports {
        *counts.entry(r.verdict).or_default() += 1;
    }
    for (v, n) in &counts {
        md.push_str(&format!("- {v:?}: {n}\n"));
    }
    for r in reports.iter().filter(|r| r.verdict != Verdict::Works) {
        let last = r.tries.last().unwrap();
        let last = if r.verdict == Verdict::NeedsSetup {
            &r.tries[0]
        } else {
            last
        };
        md.push_str(&format!(
            "\n## {:?} `{}`\n- on: {}\n- last try ({}): said {:?}; changed {:?}; greyed {:?}; panic {:?}\n",
            r.verdict,
            r.line,
            r.found_on.join("; "),
            last.setup,
            last.said,
            last.changed,
            last.greyed,
            last.panic
        ));
    }
    std::fs::write(dir.join("controls.md"), md).unwrap();
    eprintln!("wiring sweep: {counts:?}, report in {}", dir.display());
}

// ---------------------------------------------------------------------
// Tool Properties

#[derive(Debug, serde::Serialize)]
struct FieldReport {
    tool: String,
    key: String,
    label: String,
    from: String,
    to: String,
    /// "works", "no effect", "refused: ...", "crash: ...".
    result: String,
}

/// A different value for `row`, as `tool.attr` takes it, from the current
/// one (`?`'s answer).
fn other_value(row: &form::Row, now: &str) -> Option<String> {
    match &row.kind {
        form::Kind::Number { unit, min, max } => {
            let v: f64 = now
                .trim_end_matches(|c: char| c.is_alphabetic() || c == '%' || c == '°')
                .trim()
                .parse()
                .ok()?;
            // A small, safe step: a tenth of the range, or a quarter of the
            // value (0.1 from zero). Big moves get refused as degenerate.
            let step = if max.is_finite() && min.is_finite() && max > min {
                ((max - min) * 0.1).min(v.abs() * 0.25 + 0.1)
            } else {
                v.abs() * 0.25 + 0.1
            };
            let mut to = v + step;
            if max.is_finite() && to > *max {
                to = v - step;
            }
            if min.is_finite() && to < *min {
                to = *min;
            }
            // Counts move by whole steps.
            if *unit == form::Unit::Count {
                to = if max.is_finite() && v + 1. > *max {
                    v - 1.
                } else {
                    v + 1.
                };
            }
            (to != v).then(|| format!("{to}"))
        }
        form::Kind::Check => Some(
            if matches!(now.trim(), "true" | "on" | "1" | "yes") {
                "false"
            } else {
                "true"
            }
            .into(),
        ),
        form::Kind::Choice(list) | form::Kind::Segments(list) => {
            if list.len() < 2 {
                return None;
            }
            let at = list
                .iter()
                .position(|c| c.eq_ignore_ascii_case(now.trim()))
                .or_else(|| now.trim().parse::<usize>().ok())
                .unwrap_or(0);
            Some(format!("{{{}}}", list[(at + 1) % list.len()]))
        }
        _ => None,
    }
}

/// A 2 m box cut 4 x 4 x 4, with a 2 x 2 patch of its top polygons
/// selected: enough polygons, edges and neighbours that most settings have
/// something to change (one lone quad hides Segments, Smoothing, Merge...).
pub(super) fn patch_app() -> Operandi {
    let mut a = Operandi::empty();
    a.run(Command::NewMesh);
    a.activate(Tool::Box);
    a.run(Command::Preview(Parameters {
        size: DVec3::splat(2.),
        segments: [4, 4, 4],
        ..Default::default()
    }));
    a.run(Command::Apply);
    a.run(Command::Drop);
    a.camera.view = View::Perspective;
    let mesh = &a.editor.scene.active().unwrap().mesh;
    let patch: Vec<u32> = (0..mesh.faces.len())
        .filter(|&f| {
            let v = &mesh.faces[f].vertices;
            let c = v.iter().map(|&i| mesh.vertices[i as usize]).sum::<DVec3>() / v.len() as f64;
            c.y > 0.99 && c.x.abs() < 0.5 && c.z.abs() < 0.5
        })
        .map(|f| f as u32)
        .collect();
    assert_eq!(patch.len(), 4, "the top patch");
    a.editor.scene.selection.mode = Mode::Polygon;
    a.editor.scene.selection.faces = patch.into();
    a
}

/// `tool.attr`'s owner word for the live tool, braced when it has spaces.
fn braced(word: &str) -> String {
    if word.contains(' ') {
        format!("{{{word}}}")
    } else {
        word.to_owned()
    }
}

/// The tool's result: open it on the box with a polygon selected, set
/// `fields` in order, apply and drop. `None` when the tool doesn't open.
/// Settings it refuses are listed, not fatal.
fn tool_result(tool: Tool, fields: &[(String, String)]) -> (Option<Scene>, Vec<String>, String) {
    let mut a = patch_app();
    a.activate(tool);
    let Some(i) = a.command_active() else {
        return (None, vec![], String::new());
    };
    let id = braced(command::IDS[i].0);
    let mut refused = Vec::new();
    for (key, value) in fields {
        a.last_failure = None;
        a.execute(&format!("tool.attr {id} {} {value}", braced(key)));
        if let Some(why) = a.last_failure.take() {
            refused.push(format!("{key}: {why}"));
        }
    }
    let said = a.status.clone();
    a.run(Command::Apply);
    a.run(Command::Drop);
    (Some(a.editor.scene.clone()), refused, said)
}

/// Every Tool Properties setting is tried leave-one-out: the tool is
/// applied with every setting moved off its default (so a Bevel has a size
/// and its Segments can show), then with all but one moved. When putting
/// that one back changes nothing, the setting reaches nothing, at least in
/// that company.
#[test]
#[ignore = "report probe: cargo test -p operandi-app wiring_sweep -- --ignored"]
fn wiring_sweep_tool_properties() {
    let base = patch_app().editor.scene.clone();
    let tools: Vec<Tool> = Tool::ALL.to_vec();
    quiet_panics();
    let per_tool = spread(&tools, |&tool| {
        let mut out = Vec::new();
        let mut a = patch_app();
        a.activate(tool);
        let Some(i) = a.command_active() else {
            return out;
        };
        let owner = command::IDS[i].0.to_owned();
        let id = braced(&owner);
        // (key, label, value now, moved value)
        let mut moved = Vec::new();
        for row in a.tool_attr_rows() {
            a.last_failure = None;
            a.execute(&format!("tool.attr {id} {} ?", braced(&row.key)));
            if a.last_failure.is_some() {
                out.push(FieldReport {
                    tool: owner.clone(),
                    key: row.key.clone(),
                    label: row.label.clone(),
                    from: String::new(),
                    to: String::new(),
                    result: format!("refused: can't read it: {}", a.status),
                });
                continue;
            }
            let now = a.status.clone();
            if let Some(to) = other_value(&row, &now) {
                moved.push((row.key.clone(), row.label.clone(), now, to));
            }
        }
        let all: Vec<(String, String)> = moved
            .iter()
            .map(|(k, _, _, t)| (k.clone(), t.clone()))
            .collect();
        let Ok((Some(busy), refused, _)) =
            catch_unwind(AssertUnwindSafe(|| tool_result(tool, &all)))
        else {
            out.push(FieldReport {
                tool: owner.clone(),
                key: String::new(),
                label: "(all settings moved)".into(),
                from: String::new(),
                to: String::new(),
                result: "crash: applying with every setting moved".into(),
            });
            return out;
        };
        let idle = busy == base;
        let plain = catch_unwind(AssertUnwindSafe(|| tool_result(tool, &[])))
            .ok()
            .and_then(|r| r.0);
        for (k, (key, label, from, to)) in moved.iter().enumerate() {
            if let Some(why) = refused.iter().find(|r| r.starts_with(&format!("{key}:"))) {
                out.push(FieldReport {
                    tool: owner.clone(),
                    key: key.clone(),
                    label: label.clone(),
                    from: from.clone(),
                    to: to.clone(),
                    result: format!("refused: {why}"),
                });
                continue;
            }
            let mut rest = all.clone();
            rest.remove(k);
            // Then on its own, from the defaults: a setting that works in
            // either company is wired.
            let alone = || {
                let one = [(key.clone(), to.clone())];
                catch_unwind(AssertUnwindSafe(|| tool_result(tool, &one)))
                    .ok()
                    .and_then(|r| r.0)
                    .is_some_and(|s| Some(&s) != plain.as_ref())
            };
            let result = match catch_unwind(AssertUnwindSafe(|| tool_result(tool, &rest))) {
                Err(e) => format!("crash: {}", panic_text(&e)),
                Ok((None, ..)) => "tool didn't open".into(),
                Ok((Some(s), ..)) if s != busy => "works".into(),
                Ok(_) if alone() => "works".into(),
                Ok(_) if idle => "not exercised (apply makes nothing headless)".into(),
                Ok(_) => {
                    // What the tool said with only this setting moved.
                    let one = [(key.clone(), to.clone())];
                    let said = catch_unwind(AssertUnwindSafe(|| tool_result(tool, &one)))
                        .map(|r| r.2)
                        .unwrap_or_default();
                    if said.is_empty() || said == "Ready" {
                        "no effect".into()
                    } else if said.contains("isn't available") {
                        format!("greyed here: {said}")
                    } else {
                        format!("no effect: said {said:?}")
                    }
                }
            };
            out.push(FieldReport {
                tool: owner.clone(),
                key: key.clone(),
                label: label.clone(),
                from: from.clone(),
                to: to.clone(),
                result,
            });
        }
        out
    });
    let _ = std::panic::take_hook();
    let fields: Vec<FieldReport> = per_tool.into_iter().flatten().collect();
    let dir = out_dir();
    std::fs::write(
        dir.join("tool-properties.json"),
        serde_json::to_string_pretty(&fields).unwrap(),
    )
    .unwrap();
    let mut md = String::from("# Wiring sweep: Tool Properties\n\n");
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for f in &fields {
        let kind = f.result.split(':').next().unwrap_or_default().to_owned();
        *counts.entry(kind).or_default() += 1;
    }
    for (k, n) in &counts {
        md.push_str(&format!("- {k}: {n}\n"));
    }
    md.push_str("\n| Tool | Setting | From | To | Result |\n|---|---|---|---|---|\n");
    for f in fields.iter().filter(|f| f.result != "works") {
        md.push_str(&format!(
            "| {} | {} (`{}`) | {} | {} | {} |\n",
            f.tool, f.label, f.key, f.from, f.to, f.result
        ));
    }
    std::fs::write(dir.join("tool-properties.md"), md).unwrap();
    eprintln!("wiring sweep tools: {counts:?}");
}

// ---------------------------------------------------------------------
// Proof pictures

/// Draws the whole window, 3D view included, on a headless graphics device
/// (a software one in the cloud) and reads the pixels back.
pub(crate) struct Shooter {
    pub(crate) state: egui_wgpu::RenderState,
    target: egui_wgpu::wgpu::Texture,
    view: egui_wgpu::wgpu::TextureView,
    size: [u32; 2],
}

impl Shooter {
    pub(crate) fn new() -> Option<Self> {
        use egui_wgpu::wgpu;
        let state = crate::tools::performance_tests::headless_gpu()?;
        let size = [SIZE.x as u32, SIZE.y as u32];
        let target = state.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("wiring sweep picture"),
            size: wgpu::Extent3d {
                width: size[0],
                height: size[1],
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: state.target_format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = target.create_view(&Default::default());
        Some(Shooter {
            state,
            target,
            view,
            size,
        })
    }

    pub(crate) fn attach(&self, a: &mut Operandi) {
        a.viewport_gpu = Some(gpu::ViewportGpu::new(self.state.clone()));
    }

    /// One frame of the app, drawn into the picture.
    pub(crate) fn paint(&self, ctx: &Context, output: egui::FullOutput) {
        use egui_wgpu::wgpu;
        let jobs = ctx.tessellate(output.shapes, output.pixels_per_point);
        let screen = egui_wgpu::ScreenDescriptor {
            size_in_pixels: self.size,
            pixels_per_point: output.pixels_per_point,
        };
        let state = &self.state;
        let mut renderer = state.renderer.write();
        for (id, delta) in &output.textures_delta.set {
            renderer.update_texture(&state.device, &state.queue, *id, delta);
        }
        let mut encoder = state.device.create_command_encoder(&Default::default());
        let mut buffers =
            renderer.update_buffers(&state.device, &state.queue, &mut encoder, &jobs, &screen);
        {
            let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("wiring sweep frame"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                occlusion_query_set: None,
                timestamp_writes: None,
            });
            renderer.render(&mut pass.forget_lifetime(), &jobs, &screen);
        }
        buffers.push(encoder.finish());
        state.queue.submit(buffers);
        for id in &output.textures_delta.free {
            renderer.free_texture(id);
        }
    }

    /// A few frames (fades and popovers settle), then the picture.
    fn shoot(&self, a: &mut Operandi, ctx: &Context) -> image::RgbImage {
        use egui_wgpu::wgpu;
        for _ in 0..6 {
            self.paint(ctx, draw(a, ctx, SIZE, vec![]));
        }
        let [w, h] = self.size;
        let padded = (w * 4).div_ceil(256) * 256;
        let buffer = self.state.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("wiring sweep pixels"),
            size: u64::from(padded) * u64::from(h),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self
            .state
            .device
            .create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            self.target.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded),
                    rows_per_image: None,
                },
            },
            wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
        );
        self.state.queue.submit([encoder.finish()]);
        buffer.slice(..).map_async(wgpu::MapMode::Read, |_| {});
        self.state
            .device
            .poll(wgpu::PollType::wait_indefinitely())
            .unwrap();
        let mapped = buffer.slice(..).get_mapped_range();
        let bgra = matches!(
            self.state.target_format,
            wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb
        );
        let mut img = image::RgbImage::new(w, h);
        for (y, row) in mapped.chunks(padded as usize).enumerate() {
            for x in 0..w as usize {
                let c = &row[x * 4..x * 4 + 4];
                let px = if bgra {
                    [c[2], c[1], c[0]]
                } else {
                    [c[0], c[1], c[2]]
                };
                img.put_pixel(x as u32, y as u32, image::Rgb(px));
            }
        }
        img
    }
}

/// The share of pixels that differ noticeably, and the box around them.
fn pixel_change(a: &image::RgbImage, b: &image::RgbImage) -> (f64, Option<[u32; 4]>) {
    let mut n = 0u64;
    let (mut x0, mut y0, mut x1, mut y1) = (u32::MAX, u32::MAX, 0, 0);
    for (x, y, p) in a.enumerate_pixels() {
        let q = b.get_pixel(x, y);
        if p.0.iter().zip(q.0).any(|(u, v)| u.abs_diff(v) > 12) {
            n += 1;
            x0 = x0.min(x);
            y0 = y0.min(y);
            x1 = x1.max(x);
            y1 = y1.max(y);
        }
    }
    let share = n as f64 / f64::from(a.width() * a.height());
    (share, (n > 0).then_some([x0, y0, x1, y1]))
}

/// Before and after side by side, half size, with the changed area boxed
/// in magenta on the after half.
fn side_by_side(
    a: &image::RgbImage,
    b: &image::RgbImage,
    area: Option<[u32; 4]>,
) -> image::RgbImage {
    let mut b = b.clone();
    if let Some([x0, y0, x1, y1]) = area {
        let pink = image::Rgb([255, 0, 200]);
        for t in 0..3 {
            for x in x0..=x1 {
                b.put_pixel(x, y0.saturating_add(t).min(y1), pink);
                b.put_pixel(x, y1.saturating_sub(t).max(y0), pink);
            }
            for y in y0..=y1 {
                b.put_pixel(x0.saturating_add(t).min(x1), y, pink);
                b.put_pixel(x1.saturating_sub(t).max(x0), y, pink);
            }
        }
    }
    let (w, h) = (a.width() / 2, a.height() / 2);
    let small = |i: &image::RgbImage| {
        image::imageops::resize(i, w, h, image::imageops::FilterType::Triangle)
    };
    let mut out = image::RgbImage::from_pixel(w * 2 + 8, h, image::Rgb([255, 255, 255]));
    image::imageops::replace(&mut out, &small(a), 0, 0);
    image::imageops::replace(&mut out, &small(&b), i64::from(w) + 8, 0);
    out
}

#[derive(Debug, serde::Deserialize, serde::Serialize)]
struct Shot {
    line: String,
    setup: String,
    verdict: String,
    /// Share of the window's pixels that changed.
    changed: f64,
    file: String,
}

fn setup_named(name: &str) -> Setup {
    Setup::ALL
        .into_iter()
        .find(|s| format!("{s:?}") == name)
        .unwrap_or(Setup::Polygon)
}

/// Pictures for every line the control sweep flagged and every `n`th one
/// that worked, from `controls.json`. Run after `wiring_sweep_controls`.
#[test]
#[ignore = "report probe, needs a (software) graphics device: run after wiring_sweep_controls"]
fn wiring_sweep_pictures() {
    let Some(shooter) = Shooter::new() else {
        eprintln!("no graphics device: no pictures");
        return;
    };
    let dir = out_dir();
    let shots_dir = dir.join("pictures");
    std::fs::create_dir_all(&shots_dir).unwrap();
    let reports: Vec<serde_json::Value> =
        serde_json::from_str(&std::fs::read_to_string(dir.join("controls.json")).unwrap()).unwrap();
    let sample_every: usize = std::env::var("OPERANDI_WIRING_SAMPLE")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(40);
    let mut works = 0;
    let picked: Vec<(String, String, String)> = reports
        .iter()
        .filter_map(|r| {
            let verdict = r["verdict"].as_str()?.to_owned();
            if verdict == "NeedsSetup" {
                return None;
            }
            if verdict == "Works" {
                works += 1;
                if works % sample_every != 1 {
                    return None;
                }
            }
            let setup = r["tries"].as_array()?.last()?["setup"].as_str()?.to_owned();
            Some((r["line"].as_str()?.to_owned(), setup, verdict))
        })
        .collect();
    eprintln!("wiring pictures: {}", picked.len());
    quiet_panics();
    let mut shots = Vec::new();
    for (k, (line, setup, verdict)) in picked.iter().enumerate() {
        let ran = catch_unwind(AssertUnwindSafe(|| {
            let ctx = context();
            let mut a = setup_named(setup).build();
            shooter.attach(&mut a);
            let before = shooter.shoot(&mut a, &ctx);
            a.execute(line);
            let after = shooter.shoot(&mut a, &ctx);
            (before, after)
        }));
        let Ok((before, after)) = ran else {
            continue;
        };
        let (share, area) = pixel_change(&before, &after);
        let file = format!("{k:04}.png");
        side_by_side(&before, &after, area)
            .save(shots_dir.join(&file))
            .unwrap();
        shots.push(Shot {
            line: line.clone(),
            setup: setup.clone(),
            verdict: verdict.clone(),
            changed: share,
            file,
        });
        if k.is_multiple_of(20) {
            eprintln!("wiring pictures: {k}/{}", picked.len());
        }
    }
    let _ = std::panic::take_hook();
    std::fs::write(
        dir.join("pictures.json"),
        serde_json::to_string_pretty(&shots).unwrap(),
    )
    .unwrap();
}
