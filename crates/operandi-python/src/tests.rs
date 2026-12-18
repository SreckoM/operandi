//! Python scripts run headless on an editor (the Python test scripts of
//! the plan): keys from Python, bulk mesh round trip, undo groups, errors.
use super::*;
use std::sync::Mutex;

#[path = "tests_meshop_bulk.rs"]
mod meshop_bulk;

/// One Python thread serves one script at a time; tests take turns.
static TURN: Mutex<()> = Mutex::new(());

fn run(e: &mut Editor, code: &str) -> Outcome {
    let _turn = TURN.lock().unwrap_or_else(|p| p.into_inner());
    run_blocking(&mut EditorHost(e), Source::file_text(code, "<test>"))
}

fn ok(e: &mut Editor, code: &str) -> String {
    let out = run(e, code);
    assert!(out.ok, "script failed:\n{}\n{:?}", out.output, out.error);
    out.output
}

/// An editor with a one-triangle mesh item, active.
fn triangle() -> (Editor, u64) {
    let mut e = Editor::default();
    operandi_core::command_line::run_line(&mut e, "mesh.new")
        .expect("mesh.new is headless")
        .expect("mesh.new");
    let id = e.scene.selection.item.expect("the new mesh is active");
    e.set_mesh_data(
        None,
        vec![[0., 0., 0.], [1., 0., 0.], [0., 1., 0.]],
        Some(vec![vec![0, 1, 2]]),
    )
    .unwrap();
    (e, id)
}

#[test]
fn print_and_python_values_come_back() {
    let mut e = Editor::default();
    let out = ok(
        &mut e,
        "print('hello', 6 * 7)\nimport sys\nprint('to stderr', file=sys.stderr)",
    );
    assert_eq!(out, "hello 42\nto stderr\n");
    assert!(version().is_some_and(|v| v.starts_with('3')));
}

#[test]
fn a_python_error_ends_the_script_with_its_traceback_and_python_keeps_working() {
    let mut e = Editor::default();
    let out = run(&mut e, "print('before')\n1 / 0\nprint('after')");
    assert!(!out.ok);
    assert_eq!(out.output, "before\n");
    let tb = out.error.expect("a traceback");
    assert!(tb.contains("ZeroDivisionError"), "{tb}");
    assert!(tb.contains("<test>"), "{tb}");
    // A syntax error too, and the next script runs as usual.
    let out = run(&mut e, "def broken(:\n");
    assert!(out.error.is_some_and(|t| t.contains("SyntaxError")));
    assert_eq!(ok(&mut e, "print('fine')"), "fine\n");
}

#[test]
fn run_reports_the_commands_own_result() {
    let (mut e, _) = triangle();
    let out = ok(
        &mut e,
        "import operandi
print(operandi.run('operandi.time.set frame:12'))
print(operandi.run('operandi.time.set', frame=6))
print(operandi.run('no.such.command', check=False))
try:
    operandi.run('operandi.time.set frame:nonsense')
except operandi.CommandError as err:
    print('refused:', err)
",
    );
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines[0], "True");
    assert_eq!(lines[1], "True");
    assert_eq!(lines[2], "False");
    assert!(lines[3].starts_with("refused: "), "{out}");
    assert_eq!(
        operandi_core::animation::frames(e.scene.time.rate, e.scene.time.current),
        6.
    );
}

#[test]
fn key_a_bouncing_ball_from_python_and_read_it_back() {
    let (mut e, id) = triangle();
    let undo_before = e.history.undo.len();
    let out = ok(
        &mut e,
        &format!(
            "import operandi
ball = {id}
for frame, y in [(0, 2.0), (12, 0.0), (24, 2.0)]:
    operandi.set_time(frame)
    operandi.set_channel(ball, 'pos.Y', y)
    operandi.set_key(ball, 'pos.Y')
q = operandi.query('operandi.anim.query', frames='0,6,12,24')
channel = [c for c in q['channels'] if c['channel'] == f'{{ball}}:pos.Y'][0]
print([k['frame'] for k in channel['keys']])
print([round(channel['values'][f], 4) for f in ('0', '6', '12', '24')])
"
        ),
    );
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines[0], "[0.0, 12.0, 24.0]", "{out}");
    // At 0, 12 and 24 the keys; 6 lies between 2 and 0.
    let values = lines[1];
    assert!(
        values.starts_with("[2.0, ") && values.ends_with(", 0.0, 2.0]"),
        "{values}"
    );
    // The whole script is one undo step (UIC-227).
    assert_eq!(e.history.undo.len(), undo_before + 1);
    assert_eq!(e.history.undo.last().unwrap().label, "Script <test>");
}

#[test]
fn undo_group_makes_one_step() {
    let (mut e, id) = triangle();
    let before = e.history.undo.len();
    let y0 = e.scene.item(id).unwrap().transform.translation.y;
    ok(
        &mut e,
        &format!(
            "import operandi
with operandi.undo_group('Raise three times'):
    for y in (1, 2, 3):
        operandi.set_channel({id}, 'pos.Y', y)
"
        ),
    );
    assert_eq!(e.history.undo.len(), before + 1, "one step");
    assert_eq!(e.history.undo.last().unwrap().label, "Raise three times");
    assert_eq!(e.scene.item(id).unwrap().transform.translation.y, 3.);
    e.dispatch(operandi_core::Command::Undo).unwrap();
    assert_eq!(e.scene.item(id).unwrap().transform.translation.y, y0);
}

#[test]
fn an_error_inside_an_undo_group_still_closes_it() {
    let (mut e, id) = triangle();
    let before = e.history.undo.len();
    let out = run(
        &mut e,
        &format!(
            "import operandi
with operandi.undo_group('Half'):
    operandi.set_channel({id}, 'pos.X', 1)
    operandi.set_channel({id}, 'pos.X', 2)
    raise ValueError('stop here')
"
        ),
    );
    assert!(out.error.is_some_and(|t| t.contains("stop here")));
    assert_eq!(e.history.undo.len(), before + 1);
}

#[test]
fn mesh_bulk_round_trip_is_one_undo_step() {
    let (mut e, id) = triangle();
    let before = e.history.undo.len();
    let out = ok(
        &mut e,
        "import operandi, array
m = operandi.mesh_get()
print(len(m['points']), m['polygons'])
# A quad, as lists.
operandi.mesh_set([(0, 0, 0), (2, 0, 0), (2, 2, 0), (0, 2, 0)], [[0, 1, 2, 3]])
# Move the points through a flat buffer of doubles.
flat = operandi.mesh_get(flat=True)['points']
moved = array.array('d', [v + 1 for v in flat])
operandi.mesh_set(moved)
m = operandi.mesh_get()
print(m['points'][2], m['polygons'])
try:
    operandi.mesh_set([(0, 0, 0)], [[0, 1, 2]])
except operandi.CommandError as err:
    print('refused')
",
    );
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines[0], "3 [[0, 1, 2]]");
    assert_eq!(lines[1], "(3.0, 3.0, 1.0) [[0, 1, 2, 3]]");
    assert_eq!(lines[2], "refused");
    // Two writes, folded with the rest of the script (UIC-227).
    assert_eq!(e.history.undo.len(), before + 1);
    let mesh = e.scene.item(id).unwrap().mesh.open();
    assert_eq!(mesh.vertices.len(), 4);
    assert_eq!(mesh.faces.len(), 1);
}

#[test]
fn stop_interrupts_a_long_script() {
    let _turn = TURN.lock().unwrap_or_else(|p| p.into_inner());
    let mut e = Editor::default();
    let mut script = Script::start(Source::file_text(
        "print('start')\nwhile True:\n    pass\n",
        "<loop>",
    ))
    .unwrap();
    let mut host = EditorHost(&mut e);
    assert!(script.pump(&mut host, Duration::from_millis(200)).is_none());
    script.stop();
    let outcome = loop {
        if let Some(o) = script.pump(&mut host, Duration::from_millis(100)) {
            break o;
        }
    };
    assert!(!outcome.ok);
    assert!(
        outcome
            .error
            .is_some_and(|t| t.contains("KeyboardInterrupt"))
    );
    // The next script isn't hit by a stale Stop.
    drop(_turn);
    assert_eq!(ok(&mut e, "print('next')"), "next\n");
}

#[test]
fn one_script_at_a_time() {
    let _turn = TURN.lock().unwrap_or_else(|p| p.into_inner());
    let mut e = Editor::default();
    let mut first =
        Script::start(Source::file_text("import time\ntime.sleep(0.3)", "<a>")).unwrap();
    let second = Script::start(Source::file_text("pass", "<b>"));
    assert_eq!(second.err().as_deref(), Some("A script is already running"));
    let mut host = EditorHost(&mut e);
    while first.pump(&mut host, Duration::from_millis(100)).is_none() {}
}

#[test]
fn console_lines_echo_values_and_keep_names() {
    let _turn = TURN.lock().unwrap_or_else(|p| p.into_inner());
    let mut e = Editor::default();
    let mut host = EditorHost(&mut e);
    let a = run_blocking(&mut host, Source::console("x = 20"));
    assert!(a.ok && a.output.is_empty());
    let b = run_blocking(&mut host, Source::console("x + 1"));
    assert_eq!(b.output, "21\n");
}

#[test]
fn tool_ready_is_a_read_only_python_boolean() {
    let (mut e, _) = triangle();
    let check = |e: &mut Editor, expected: &str| {
        let before = e.clone();
        let output = ok(
            e,
            "import operandi\nvalue = operandi.query('operandi.tool.ready')\nprint(type(value).__name__, value)",
        );
        assert_eq!(output, expected);
        assert!(*e == before, "a Python readiness query must change nothing");
    };
    check(&mut e, "bool True\n");
    e.dispatch(operandi_core::Command::Activate(operandi_core::Tool::Move))
        .unwrap();
    check(&mut e, "bool False\n");
    e.dispatch(operandi_core::Command::Cancel).unwrap();
    check(&mut e, "bool True\n");
}

#[test]
fn query_refuses_a_line_that_is_not_a_query() {
    let (mut e, _) = triangle();
    let out = ok(
        &mut e,
        "import operandi
try:
    operandi.query('operandi.time.set frame:3')
except operandi.CommandError as err:
    print(err)
",
    );
    assert!(out.contains("isn't a query"), "{out}");
    assert_eq!(e.scene.time.current, operandi_core::time_tick::Tick::ZERO);
}

/// The standard library a script can count on (help(), inspect, json...),
/// and help(operandi) itself (pydoc reads every function's text).
#[test]
fn the_standard_library_and_help_work() {
    let mut e = Editor::default();
    let out = ok(&mut e, STDLIB_PROBE);
    assert!(out.contains("missing []"), "{out}");
    assert!(out.contains("help True"), "{out}");
}

#[test]
fn the_try_these_lines_all_work_in_the_console() {
    let _turn = TURN.lock().unwrap_or_else(|p| p.into_inner());
    let mut e = Editor::default();
    let mut host = EditorHost(&mut e);
    let mut outputs = Vec::new();
    for line in TRY_THESE {
        let out = run_blocking(&mut host, Source::console(*line));
        assert!(out.ok, "{line}\n{}{:?}", out.output, out.error);
        outputs.push(out.output);
    }
    // The cube rose to 2, eased to 1 by frame 12, the nudge was undone,
    // it has 8 points, and help lists the API.
    assert!(outputs[4].contains('2'), "{}", outputs[4]);
    assert_eq!(outputs[7].trim(), "1.0");
    assert_eq!(outputs[9].trim(), "True");
    assert_eq!(outputs[10].trim(), "8");
    assert!(outputs[11].contains("undo_group") && outputs[11].contains("mesh_get"));
    let id = e.scene.items.last().unwrap().id;
    assert_eq!(
        e.scene.item(id).unwrap().transform.translation.x,
        0.,
        "undone"
    );
}

#[test]
fn undo_and_redo_report_truthfully() {
    let mut e = Editor::default();
    let out = ok(
        &mut e,
        "import operandi\nprint(operandi.run('app.undo', check=False))\ntry:\n    operandi.redo()\nexcept operandi.CommandError as err:\n    print(err)",
    );
    assert_eq!(out, "False\nNothing to redo\n");
}

/// Runs the waiting kit jobs on `e`, as the app does between scripts.
fn run_kit_jobs(e: &mut Editor) -> Vec<Outcome> {
    let mut out = Vec::new();
    while let Some(job) = kit_jobs::next() {
        let _turn = TURN.lock().unwrap_or_else(|p| p.into_inner());
        out.push(run_blocking(
            &mut EditorHost(e),
            Source::kit(job.code, &job.kit, job.label),
        ));
    }
    out
}

#[test]
fn a_kit_starts_answers_commands_and_posts_its_own_undo_steps() {
    let _kits = KITS.lock().unwrap_or_else(|p| p.into_inner());
    let dir = std::env::temp_dir().join(format!("operandi-kit-py-{}", std::process::id()));
    let pkg = dir.join("python").join("toy_kit");
    std::fs::create_dir_all(&pkg).unwrap();
    std::fs::write(
        pkg.join("__init__.py"),
        "import threading, operandi
started = []
def start(kit):
    started.append(kit.id)
def grow(name='Grown'):
    # a command: may call Operandi directly
    operandi.run('mesh.new', name=name)
def later():
    # a thread of the kit's own can't call Operandi; it posts
    def work():
        operandi.run('mesh.new', name='Posted')
    t = threading.Thread(target=lambda: operandi.post(work, 'Toy Post', kit='toy_kit'))
    t.start(); t.join()
",
    )
    .unwrap();
    let mut e = Editor::default();
    kit_jobs::push(kit_jobs::start_job(
        "toy_kit",
        "Toy",
        &dir.to_string_lossy(),
        &dir.join("python").to_string_lossy(),
    ));
    let mut args = serde_json::Map::new();
    args.insert("name".into(), "From command".into());
    kit_jobs::push(kit_jobs::command_job("toy_kit", "grow", "Toy Grow", &args));
    kit_jobs::push(kit_jobs::command_job(
        "toy_kit",
        "later",
        "Toy Later",
        &serde_json::Map::new(),
    ));
    let outs = run_kit_jobs(&mut e);
    // start, grow, later, and the posted job later queued
    assert_eq!(outs.len(), 4, "{outs:?}");
    assert!(outs.iter().all(|o| o.ok), "{outs:?}");
    let names: Vec<&str> = e.scene.items.iter().map(|i| i.name.as_str()).collect();
    assert!(
        names.contains(&"From command") && names.contains(&"Posted"),
        "{names:?}"
    );
    let labels: Vec<&str> = e.history.undo.iter().map(|s| s.label.as_str()).collect();
    assert!(labels.ends_with(&["Toy Grow", "Toy Post"]), "{labels:?}");
    // Stopping forgets its functions; a command of a stopped kit fails.
    kit_jobs::push(kit_jobs::stop_job("toy_kit", "Toy"));
    assert!(run_kit_jobs(&mut e).iter().all(|o| o.ok));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Leo (2026-12-10): a timer's job that never ran stopped the timer for
/// good. A tick waiting past `LOST_AFTER` is handed over again.
#[test]
fn a_kit_timer_outlives_a_lost_job() {
    let _kits = KITS.lock().unwrap_or_else(|p| p.into_inner());
    let mut e = Editor::default();
    ok(
        &mut e,
        "import builtins, operandi
builtins.lost_ticks = []
operandi._Timer.LOST_AFTER = 0.2
builtins.lost_timer = operandi.every(0.05, lambda: builtins.lost_ticks.append(1), 'Lost', kit='lost_kit')",
    );
    // The first job goes missing, as if the app never ran it.
    std::thread::sleep(std::time::Duration::from_millis(150));
    while kit_jobs::next().is_some() {}
    // 10 intervals later (0.5 s) it is posted again.
    std::thread::sleep(std::time::Duration::from_millis(900));
    let outs = run_kit_jobs(&mut e);
    assert!(outs.iter().all(|o| o.ok), "{outs:?}");
    let out = ok(
        &mut e,
        "import builtins, operandi
builtins.lost_timer.stop()
operandi._Timer.LOST_AFTER = 5.0
print(len(builtins.lost_ticks) > 0)",
    );
    assert_eq!(out, "True\n");
    std::thread::sleep(std::time::Duration::from_millis(100));
    while kit_jobs::next().is_some() {}
}

#[test]
fn retried_timer_job_cannot_take_another_callback() {
    let _kits = KITS.lock().unwrap_or_else(|p| p.into_inner());
    let mut e = Editor::default();
    ok(
        &mut e,
        "import builtins, operandi
builtins.timer_calls = []
builtins.retry_timer = operandi.every(60, lambda: builtins.timer_calls.append('tick'), 'Timer', kit='retry_kit')
builtins.retry_timer._post_due(0)
builtins.retry_timer._post_due(600)",
    );
    let original = kit_jobs::next().unwrap();
    let retry = kit_jobs::next().unwrap();
    assert_eq!(original, retry);
    kit_jobs::push(original);
    assert!(run_kit_jobs(&mut e).iter().all(|o| o.ok));
    ok(
        &mut e,
        "import builtins, operandi
operandi.post(lambda: builtins.timer_calls.append('ordinary'), 'Ordinary', kit='retry_kit')
builtins.retry_timer._post_due(601)",
    );
    let ordinary = kit_jobs::next().unwrap();
    let next_tick = kit_jobs::next().unwrap();
    kit_jobs::push(retry);
    assert!(run_kit_jobs(&mut e).iter().all(|o| o.ok));
    assert_eq!(
        ok(&mut e, "import builtins; print(builtins.timer_calls)"),
        "['tick']\n"
    );
    kit_jobs::push(ordinary);
    kit_jobs::push(next_tick);
    assert!(run_kit_jobs(&mut e).iter().all(|o| o.ok));
    assert_eq!(
        ok(
            &mut e,
            "import builtins; builtins.retry_timer.stop(); print(builtins.timer_calls)",
        ),
        "['tick', 'ordinary', 'tick']\n"
    );
}

/// Kit tests share the one job queue.
static KITS: Mutex<()> = Mutex::new(());

#[test]
fn items_and_tags_from_python() {
    let (mut e, id) = triangle();
    let out = ok(
        &mut e,
        &format!(
            "import operandi
operandi.set_tag({id}, 'PLID', 11)
print(operandi.tag({id}, 'PLID'), repr(operandi.tag({id}, 'NONE')))
print([i['id'] for i in operandi.items(tag='PLID', value='11')])
print(operandi.items(tag='PLID')[0]['tags'])
operandi.set_tag({id}, 'PLID', '')
print(operandi.items(tag='PLID'))"
        ),
    );
    assert_eq!(out, format!("11 ''\n[{id}]\n{{'PLID': '11'}}\n[]\n"));
}

#[test]
fn a_kit_mesh_operation_runs_in_the_stack_through_python() {
    use operandi_core::command_line::run_line;
    use operandi_core::evaluate::Purpose;
    let _kits = KITS.lock().unwrap_or_else(|p| p.into_inner());
    let manifest = operandi_core::kit_manifest::KitManifest::parse(
        r#"
[kit]
id = "toy_ops"
name = "Toy Ops"
version = "0.1.0"
api_version = 2
licence = "MIT"
[python]
[[meshop]]
name = "lift"
label = "Lift"
folder = "Deform"
[[meshop.field]]
key = "height"
label = "Height"
kind = "distance"
default = 2.0
"#,
    )
    .unwrap();
    let dir = std::env::temp_dir().join(format!("operandi-kit-ops-{}", std::process::id()));
    let pkg = dir.join("python").join("toy_ops");
    std::fs::create_dir_all(&pkg).unwrap();
    std::fs::write(
        pkg.join("__init__.py"),
        "def lift(mesh, values, time):
    h = values['height']
    return {'points': [(x, y + h, z) for (x, y, z) in mesh['points']],
            'polygons': mesh['polygons']}
",
    )
    .unwrap();
    let (mut e, id) = triangle();
    kit_jobs::push(kit_jobs::start_job(
        "toy_ops",
        "Toy Ops",
        &dir.to_string_lossy(),
        &dir.join("python").to_string_lossy(),
    ));
    assert!(run_kit_jobs(&mut e).iter().all(|o| o.ok));
    kit_jobs::install_meshop_runner();
    assert!(
        operandi_core::kit_meshop::register_kit_ops("toy_ops", "Toy Ops", &manifest.meshops)
            .is_empty()
    );
    // Registering again (the kit turned on again) is fine.
    assert!(
        operandi_core::kit_meshop::register_kit_ops("toy_ops", "Toy Ops", &manifest.meshops)
            .is_empty()
    );
    run_line(&mut e, "meshop.create type:toy_ops.lift.item")
        .unwrap()
        .unwrap();
    let y = |e: &Editor| {
        let shown = e.evaluated(Purpose::Final);
        shown.item(id).unwrap().mesh.open().vertices[2].y
    };
    // Off: the op fails and passes its input through.
    operandi_core::kit_meshop::set_kit_on("toy_ops", false);
    e.mesh_stack.forget_results();
    assert_eq!(y(&e), 1.0);
    operandi_core::kit_meshop::set_kit_on("toy_ops", true);
    e.mesh_stack.forget_results();
    assert_eq!(y(&e), 3.0, "lifted by the default 2 m");
    let _ = std::fs::remove_dir_all(&dir);
}
