//! The field sweep: can every number field actually be edited?
//!
//! The wiring sweep (`wiring_sweep_tests.rs`) presses every button and sets
//! every Tool Properties value through `tool.attr`, which skips the field
//! itself. A tester (Pixel Fondue, 2026-12-14) found fields where dragging
//! did nothing: a seed that wouldn't scrub, Polygon Reduction's Number
//! scrubbing in 0.01 steps that the tool refused. This sweep works the
//! fields the way a hand does, headless:
//!
//! 1. Every way of opening a panel is tried: each control line on the
//!    polygon patch (tools, tool panels, dialogs), each tool's Mini
//!    Properties, and the Properties panel of every item kind on each of
//!    its tabs. Every enabled number field those draw (the fields
//!    `numeric_tab` registers) is swept once.
//! 2. **Scrub:** press on the value box, drag 80 points right (left too if
//!    right did nothing), release. Did the number change? A whole-number
//!    field must stay whole. If the box is dead, the arrows are tried to
//!    say which part is broken.
//! 3. **Undo** the scrub (Cmd+Z) where it changed the scene: is the scene
//!    back, and does the field show its old number again?
//! 4. **Type:** click the box, type a new value, Enter. Does it show the
//!    typed value, still show it a few frames later, and did anything
//!    behind it change (the scene, the tool, settings)?
//! 5. **Undo** the typed value, the same way.
//!
//! A field that neither scrubs nor takes typing, without a word in the
//! status bar, looks editable but isn't, and is flagged as such.
//!
//! A report probe, not a gate: it writes `field-sweep.md` and
//! `field-sweep.json` next to the wiring sweep's output (`OPERANDI_WIRING_OUT`
//! or `development/wiring-sweep/`). Run it with
//! `cargo test --locked -p operandi-app field_sweep -- --ignored --nocapture`;
//! `OPERANDI_FIELD_FILTER=<text>` sweeps only openers containing `<text>`.
use super::wiring_sweep_tests as wiring;
use crate::tests::{PLATFORM_CMD, draw, pointer};
use crate::*;
use operandi_core::item_list::AddItemKind;
use std::collections::{BTreeMap, BTreeSet};
use std::panic::{AssertUnwindSafe, catch_unwind};

/// Tall, so long Tool Properties and Properties panels fit without
/// scrolling.
const SIZE: Vec2 = vec2(1600., 2000.);
/// How far each scrub drags, in points, and in how many moves.
const SCRUB_POINTS: f32 = 80.;
const SCRUB_MOVES: usize = 8;
/// Where the pointer sits when Mini Properties opens (it hangs above-left
/// of the pointer, MP-04).
const MINI_AT: Pos2 = pos2(900., 900.);

// ---------------------------------------------------------------------
// What opens a panel

#[derive(Clone, Debug, PartialEq, Eq)]
enum Opener {
    /// A control line run on the polygon patch.
    Line(String),
    /// A tool's Mini Properties (Space), on the polygon patch.
    Mini(Tool),
    /// An item of this kind (its script key) selected, on this
    /// Properties tab.
    Item(String, String),
}

impl Opener {
    fn name(&self) -> String {
        match self {
            Opener::Line(line) => line.clone(),
            Opener::Mini(tool) => format!("Mini Properties: {}", tool.label()),
            Opener::Item(kind, tab) => format!("Properties: {kind} / {tab}"),
        }
    }

    /// The app with the panel open, after a few settling frames.
    fn build(&self, ctx: &Context) -> Operandi {
        // The last frame's field gesture is kept per thread until the next
        // frame starts; an earlier app's drag on this thread mustn't fold
        // this app's first steps into it.
        crate::colour_field::begin_frame();
        let mut a = match self {
            Opener::Line(line) => {
                let mut a = wiring::patch_app();
                a.execute(line);
                a
            }
            Opener::Mini(tool) => {
                let mut a = wiring::patch_app();
                a.activate(*tool);
                draw(&mut a, ctx, SIZE, vec![Event::PointerMoved(MINI_AT)]);
                a.execute(mini_properties::SPACE_LINE);
                a
            }
            Opener::Item(kind, tab) => {
                let mut a = wiring::patch_app();
                a.editor.scene.selection.mode = Mode::Item;
                a.execute(&format!("item.create {kind}"));
                a.properties_tab = tab.clone();
                a
            }
        };
        a.status = "Ready".into();
        a.last_failure = None;
        for _ in 0..3 {
            draw(&mut a, ctx, SIZE, vec![]);
        }
        a
    }
}

/// Every opener: control lines, Mini Properties per tool, item tabs.
fn openers() -> Vec<Opener> {
    let a = wiring::patch_app();
    let skip: BTreeSet<&str> = wiring::SKIP.iter().map(|(l, _)| *l).collect();
    let mut out: Vec<Opener> = wiring::every_line(&a)
        .into_keys()
        .filter(|l| !skip.contains(l.as_str()))
        .map(Opener::Line)
        .collect();
    out.extend(Tool::ALL.iter().map(|&t| Opener::Mini(t)));
    for kind in AddItemKind::ALL {
        let mut a = wiring::patch_app();
        a.editor.scene.selection.mode = Mode::Item;
        a.execute(&format!("item.create {}", kind.key()));
        for tab in a.property_tabs() {
            out.push(Opener::Item(kind.key().into(), tab.into()));
        }
    }
    if let Ok(filter) = std::env::var("OPERANDI_FIELD_FILTER") {
        out.retain(|o| o.name().contains(&filter));
    }
    out
}

// ---------------------------------------------------------------------
// Reading the fields off a frame

/// One number field as the window shows it.
#[derive(Clone, Debug, PartialEq)]
struct Seen {
    id: Id,
    label: String,
    value: String,
    rect: Rect,
    /// Its Tool Properties key, when it is one (`field_rects`).
    key: Option<String>,
}

/// One frame's AccessKit nodes by id.
fn nodes(out: &egui::FullOutput) -> BTreeMap<u64, egui::accesskit::Node> {
    out.platform_output
        .accesskit_update
        .as_ref()
        .map(|u| u.nodes.iter().map(|(id, n)| (id.0, n.clone())).collect())
        .unwrap_or_default()
}

fn rect_of(n: &egui::accesskit::Node) -> Option<Rect> {
    let b = n.bounds()?;
    Some(Rect::from_min_max(
        pos2(b.x0 as f32, b.y0 as f32),
        pos2(b.x1 as f32, b.y1 as f32),
    ))
}

/// What a field's node says: its text, or a DragValue's number.
fn value_of(n: &egui::accesskit::Node) -> String {
    n.value()
        .map(str::to_owned)
        .or_else(|| n.numeric_value().map(|v| format!("{v}")))
        .unwrap_or_default()
}

/// The field's label: its own, the node it is labelled by, or the nearest
/// label left of it on its row.
fn label_of(
    n: &egui::accesskit::Node,
    rect: Rect,
    all: &BTreeMap<u64, egui::accesskit::Node>,
) -> String {
    if let Some(l) = n.label().filter(|l| !l.trim().is_empty()) {
        return l.to_owned();
    }
    for by in n.labelled_by() {
        if let Some(l) = all.get(&by.0).and_then(|n| n.label().or(n.value())) {
            return l.to_owned();
        }
    }
    all.values()
        .filter(|o| o.role() == egui::accesskit::Role::Label)
        .filter_map(|o| Some((o, rect_of(o)?)))
        .filter(|(_, r)| r.right() <= rect.left() + 1. && r.center().y > rect.top())
        .filter(|(_, r)| r.center().y < rect.bottom())
        .min_by(|(_, a), (_, b)| b.right().total_cmp(&a.right()))
        .and_then(|(o, _)| o.label().or(o.value()).map(str::to_owned))
        .unwrap_or_default()
}

/// Every enabled number field the last frame drew, on screen.
fn fields(a: &mut Operandi, ctx: &Context) -> Vec<Seen> {
    let out = draw(a, ctx, SIZE, vec![]);
    let all = nodes(&out);
    let screen = Rect::from_min_size(Pos2::ZERO, SIZE);
    numeric_tab::drawn_fields(ctx)
        .into_iter()
        .filter_map(|id| {
            let n = all.get(&id.value())?;
            let rect = rect_of(n)?;
            // `numeric_tab` also registers a few text boxes (names, the
            // command line): only fields showing a number are swept.
            if !screen.contains_rect(rect) || n.is_disabled() || number_in(&value_of(n)).is_none() {
                return None;
            }
            let key = a
                .field_rects
                .iter()
                .find(|(_, r)| (r.center() - rect.center()).length() < 2.)
                .map(|(k, _)| k.clone());
            Some(Seen {
                id,
                label: label_of(n, rect, &all),
                value: value_of(n),
                rect,
                key,
            })
        })
        .collect()
}

/// `id`'s value now (after one more frame).
fn value_now(a: &mut Operandi, ctx: &Context, id: Id) -> Option<String> {
    let out = draw(a, ctx, SIZE, vec![]);
    nodes(&out).get(&id.value()).map(value_of)
}

/// The leading number in a field's text ("1.5 m" -> 1.5).
fn number_in(text: &str) -> Option<f64> {
    let t = text.trim();
    let end = t
        .char_indices()
        .find(|&(i, c)| !(c.is_ascii_digit() || c == '.' || ((c == '-' || c == '+') && i == 0)))
        .map_or(t.len(), |(i, _)| i);
    t[..end].parse().ok()
}

/// Units that mark a field as a measure, never a count.
const MEASURES: &[&str] = &[
    "m", "cm", "mm", "um", "µm", "km", "°", "%", "in", "ft", "\"",
];

/// Shown as a whole number with no measuring unit ("3", "12 px"), not
/// "3.5", "0 m" or "90°".
fn whole(text: &str) -> bool {
    let t = text.trim();
    let Some(end) = t.find(|c: char| !(c.is_ascii_digit() || c == '-' || c == '+')) else {
        return number_in(t).is_some();
    };
    let rest = t[end..].trim();
    number_in(t).is_some() && !rest.starts_with('.') && !MEASURES.contains(&rest)
}

// ---------------------------------------------------------------------
// Working one field

/// Everything behind the window that an edit could change.
#[derive(Clone, PartialEq)]
struct State {
    scene: Scene,
    editor_rest: operandi_core::Editor,
    settings: Vec<String>,
}

fn state(a: &Operandi) -> State {
    let mut editor_rest = a.editor.clone();
    editor_rest.scene = Scene::default();
    editor_rest.history = Default::default();
    State {
        scene: a.editor.scene.clone(),
        editor_rest,
        settings: wiring::settings(a),
    }
}

fn frame(a: &mut Operandi, ctx: &Context, events: Vec<Event>) {
    draw(a, ctx, SIZE, events);
}

/// Press at `at`, drag `dx` points in `SCRUB_MOVES` moves, release.
/// Returns what field `id` showed on the last frame before the release:
/// Move, Rotate, Scale and Transform put their fields back to zero once a
/// drag is recorded, so the drag itself is where the change shows.
fn drag(a: &mut Operandi, ctx: &Context, id: Id, at: Pos2, dx: f32) -> String {
    frame(a, ctx, vec![Event::PointerMoved(at)]);
    frame(a, ctx, vec![pointer(at, true, Modifiers::NONE)]);
    let mut pos = at;
    let mut during = String::new();
    for _ in 0..SCRUB_MOVES {
        pos.x += dx / SCRUB_MOVES as f32;
        let out = draw(a, ctx, SIZE, vec![Event::PointerMoved(pos)]);
        during = nodes(&out)
            .get(&id.value())
            .map(value_of)
            .unwrap_or_default();
    }
    frame(a, ctx, vec![pointer(pos, false, Modifiers::NONE)]);
    frame(a, ctx, vec![Event::PointerMoved(pos2(5., SIZE.y - 5.))]);
    during
}

/// Cmd+Z, as the Input Map takes it. Returns what the status bar said.
fn undo(a: &mut Operandi, ctx: &Context) -> String {
    a.status = "Ready".into();
    let z = |pressed| Event::Key {
        key: Key::Z,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: PLATFORM_CMD,
    };
    frame(a, ctx, vec![z(true), z(false)]);
    frame(a, ctx, vec![]);
    // With a tool on, the first Undo may only close the tool (keeping its
    // field edits out of the scene); a second one reaches the edit.
    if a.status.contains("closed") {
        let first = std::mem::replace(&mut a.status, "Ready".into());
        frame(a, ctx, vec![z(true), z(false)]);
        frame(a, ctx, vec![]);
        return format!("{first}, then {}", a.status);
    }
    a.status.clone()
}

fn key_event(key: Key, modifiers: Modifiers) -> Event {
    Event::Key {
        key,
        physical_key: Some(key),
        pressed: true,
        repeat: false,
        modifiers,
    }
}

/// Click the box and type `text`, Enter. False when the click didn't open
/// it for typing.
fn type_in(a: &mut Operandi, ctx: &Context, at: Pos2, text: &str) -> bool {
    frame(a, ctx, vec![Event::PointerMoved(at)]);
    frame(a, ctx, vec![pointer(at, true, Modifiers::NONE)]);
    frame(a, ctx, vec![pointer(at, false, Modifiers::NONE)]);
    frame(a, ctx, vec![]);
    if ctx.memory(|m| m.focused()).is_none() {
        return false;
    }
    frame(a, ctx, vec![key_event(Key::A, PLATFORM_CMD)]);
    frame(a, ctx, vec![Event::Text(text.into())]);
    frame(a, ctx, vec![key_event(Key::Enter, Modifiers::NONE)]);
    frame(a, ctx, vec![Event::PointerMoved(pos2(5., SIZE.y - 5.))]);
    true
}

/// What one field did.
#[derive(Clone, Debug, Default, serde::Serialize)]
struct FieldReport {
    opener: String,
    label: String,
    key: Option<String>,
    from: String,
    /// "changes", "nothing", "arrows only", "refused: ...".
    scrub: String,
    scrub_to: String,
    /// "back", "not back", "" (nothing to undo).
    scrub_undo: String,
    /// "sticks", "nothing", "reverts", "can't type", "refused: ...".
    typed: String,
    typed_text: String,
    typed_to: String,
    typed_undo: String,
    /// The typed value changed something behind the field (scene, tool,
    /// settings).
    reaches: bool,
    problems: Vec<String>,
}

/// A new value to type into a field showing `now`.
fn typed_values(now: &str) -> Vec<String> {
    let Some(v) = number_in(now) else {
        return vec!["1".into()];
    };
    if whole(now) {
        return vec![format!("{}", v + 1.), format!("{}", v - 1.)];
    }
    if v.abs() < 1e-9 {
        return vec!["0.1".into(), "-0.1".into()];
    }
    // Four significant digits: small values (a 0.001 m merge distance)
    // must not round back to what the field already shows.
    let tidy = |x: f64| {
        let digits = 3 - x.abs().log10().floor() as i32;
        let scale = 10f64.powi(digits.max(0));
        format!("{}", (x * scale).round() / scale)
    };
    vec![tidy(v * 0.8), tidy(v * 1.2)]
}

/// The scrub half: right, then left if right did nothing; then the arrows.
fn scrub(a: &mut Operandi, ctx: &Context, f: &Seen, r: &mut FieldReport) {
    let body = f.rect.center();
    let before = state(a);
    // Only what the scrub itself says counts as its refusal.
    a.status = "Ready".into();
    let mut during = drag(a, ctx, f.id, body, SCRUB_POINTS);
    let mut now = value_now(a, ctx, f.id).unwrap_or_default();
    if now == f.value && during == f.value {
        during = drag(a, ctx, f.id, body, -SCRUB_POINTS);
        now = value_now(a, ctx, f.id).unwrap_or_default();
    }
    r.scrub_to = if now == f.value {
        during.clone()
    } else {
        now.clone()
    };
    if now != f.value || during != f.value {
        r.scrub = "changes".into();
        // Undo is checked where the scene changed: dialogs, preferences
        // and view settings aren't undo steps.
        if state(a).scene != before.scene {
            let said = undo(a, ctx);
            let back = value_now(a, ctx, f.id).unwrap_or_default();
            let scene_back = state(a).scene == before.scene;
            r.scrub_undo = if scene_back { "back" } else { "not back" }.into();
            if !scene_back {
                r.problems.push(format!(
                    "undo after scrub leaves the change, shows {back} (said \"{said}\")"
                ));
            } else if back != f.value {
                r.problems.push(format!(
                    "undo after scrub put the scene back but the field shows {back}"
                ));
            }
        }
        return;
    }
    let said = (a.status != "Ready").then(|| a.status.clone());
    // The arrows sit just right of the box (UIC-53).
    let arrows = pos2(f.rect.right() + 2. + scrub::HANDLE_WIDTH / 2., body.y);
    let by_arrows = drag(a, ctx, f.id, arrows, SCRUB_POINTS);
    let by_arrows_after = value_now(a, ctx, f.id).unwrap_or_default();
    r.scrub = match (by_arrows != f.value || by_arrows_after != f.value, said) {
        (true, _) => "arrows only".into(),
        (false, Some(s)) => format!("refused: {s}"),
        (false, None) => "nothing".into(),
    };
    r.problems.push(format!("scrub: {}", r.scrub));
}

/// The typing half, on a fresh copy of the panel.
fn typing(a: &mut Operandi, ctx: &Context, f: &Seen, r: &mut FieldReport) {
    let before = state(a);
    let mut said = None;
    for text in typed_values(&f.value) {
        a.status = "Ready".into();
        if !type_in(a, ctx, f.rect.center(), &text) {
            r.typed = "can't type".into();
            r.problems.push("a click doesn't open it for typing".into());
            return;
        }
        let shown = value_now(a, ctx, f.id).unwrap_or_default();
        r.typed_text = text.clone();
        r.typed_to = shown.clone();
        if shown != f.value {
            break;
        }
        said = (a.status != "Ready").then(|| a.status.clone()).or(said);
    }
    if r.typed_to == f.value {
        r.typed = said.map_or("nothing".into(), |s| format!("refused: {s}"));
        r.problems.push(format!("typing: {}", r.typed));
        return;
    }
    for _ in 0..3 {
        frame(a, ctx, vec![]);
    }
    let later = value_now(a, ctx, f.id).unwrap_or_default();
    r.reaches = state(a) != before;
    if later != r.typed_to {
        r.typed = "reverts".into();
        r.problems.push(format!(
            "typed {} showed {} then {later}",
            r.typed_text, r.typed_to
        ));
        return;
    }
    r.typed = "sticks".into();
    // A value only a later click or Apply uses (brush sizes, dialog
    // fields) changes nothing yet; undo is checked where the scene changed.
    if state(a).scene == before.scene {
        return;
    }
    let said = undo(a, ctx);
    let back = value_now(a, ctx, f.id).unwrap_or_default();
    let scene_back = state(a).scene == before.scene;
    r.typed_undo = if scene_back { "back" } else { "not back" }.into();
    if !scene_back {
        r.problems.push(format!(
            "undo after typing leaves the change, shows {back} (said \"{said}\")"
        ));
    } else if back != f.value {
        r.problems.push(format!(
            "undo after typing put the scene back but the field shows {back}"
        ));
    }
}

/// Sweep field `f` of `opener`: scrub on one copy of the panel, type on
/// another.
fn sweep_field(opener: &Opener, f: &Seen) -> FieldReport {
    // A stack overflow can't be caught: `OPERANDI_FIELD_TRACE=1` names each
    // field as it starts and ends, so the one that never ends can be found.
    let trace = std::env::var_os("OPERANDI_FIELD_TRACE").is_some();
    if trace {
        eprintln!("field start: {} / {} {:?}", opener.name(), f.label, f.key);
    }
    let r = sweep_field_caught(opener, f);
    if trace {
        eprintln!("field end: {} / {} {:?}", opener.name(), f.label, f.key);
    }
    r
}

fn sweep_field_caught(opener: &Opener, f: &Seen) -> FieldReport {
    let mut r = FieldReport {
        opener: opener.name(),
        label: f.label.clone(),
        key: f.key.clone(),
        from: f.value.clone(),
        ..Default::default()
    };
    let ran = catch_unwind(AssertUnwindSafe(|| {
        let ctx = wiring::context();
        let mut a = opener.build(&ctx);
        // A field under another part of the window (the command line,
        // a popover) can't be reached where it sits; scrolling would
        // bring it out, which the sweep doesn't do.
        frame(&mut a, &ctx, vec![Event::PointerMoved(f.rect.center())]);
        if !ctx
            .read_response(f.id)
            .is_some_and(|h| h.contains_pointer())
        {
            r.scrub = "covered".into();
            return r;
        }
        scrub(&mut a, &ctx, f, &mut r);
        let ctx = wiring::context();
        let mut a = opener.build(&ctx);
        typing(&mut a, &ctx, f, &mut r);
        r
    }));
    ran.unwrap_or_else(|e| FieldReport {
        opener: opener.name(),
        label: f.label.clone(),
        key: f.key.clone(),
        from: f.value.clone(),
        problems: vec![format!("crash: {}", wiring::panic_text(&e))],
        ..Default::default()
    })
}

// ---------------------------------------------------------------------
// The sweep

/// The fields `opener` shows that the bare patch doesn't (`None` when it
/// crashes on opening).
fn fields_of(opener: &Opener, baseline: &BTreeSet<(u64, String)>) -> Option<Vec<Seen>> {
    catch_unwind(AssertUnwindSafe(|| {
        let ctx = wiring::context();
        let mut a = opener.build(&ctx);
        fields(&mut a, &ctx)
            .into_iter()
            .filter(|f| !baseline.contains(&(f.id.value(), f.label.clone())))
            .collect()
    }))
    .ok()
}

#[test]
#[ignore = "report probe, 15-40 minutes: cargo test -p operandi-app field_sweep -- --ignored"]
fn field_sweep() {
    wiring::quiet_panics();
    let ctx = wiring::context();
    let mut bare = wiring::patch_app();
    for _ in 0..3 {
        draw(&mut bare, &ctx, SIZE, vec![]);
    }
    let base_fields = fields(&mut bare, &ctx);
    let baseline: BTreeSet<(u64, String)> = base_fields
        .iter()
        .map(|f| (f.id.value(), f.label.clone()))
        .collect();
    let openers = openers();
    eprintln!("field sweep: {} openers", openers.len());
    let found = wiring::spread(&openers, |o| fields_of(o, &baseline));
    // The same panel opened two ways (a toolbox button and its menu line)
    // is swept once.
    let mut seen_sets = BTreeSet::new();
    let mut work: Vec<(Opener, Seen)> = base_fields
        .into_iter()
        .map(|f| (Opener::Line(String::new()), f))
        .collect();
    let mut crashed = Vec::new();
    for (opener, fields) in openers.iter().zip(found) {
        let Some(fields) = fields else {
            crashed.push(opener.name());
            continue;
        };
        let signature: Vec<(u64, String)> = fields
            .iter()
            .map(|f| (f.id.value(), f.label.clone()))
            .collect();
        if fields.is_empty() || !seen_sets.insert(signature) {
            continue;
        }
        work.extend(fields.into_iter().map(|f| (opener.clone(), f)));
    }
    // `OPERANDI_FIELD_KEY=<key>` sweeps only fields whose key or label is
    // `<key>` (to replay one).
    if let Ok(only) = std::env::var("OPERANDI_FIELD_KEY") {
        work.retain(|(_, f)| f.key.as_deref() == Some(only.as_str()) || f.label == only);
    }
    eprintln!("field sweep: {} fields", work.len());
    let reports = wiring::spread(&work, |(o, f)| sweep_field(o, f));
    write_report(&reports, &crashed);
}

fn write_report(reports: &[FieldReport], crashed: &[String]) {
    let dir = wiring::out_dir();
    std::fs::write(
        dir.join("field-sweep.json"),
        serde_json::to_string_pretty(reports).unwrap(),
    )
    .unwrap();
    let bad: Vec<&FieldReport> = reports.iter().filter(|r| !r.problems.is_empty()).collect();
    let covered = reports.iter().filter(|r| r.scrub == "covered").count();
    let mut md = String::from("# Field sweep\n\n");
    md += &format!(
        "{} number fields swept, {} with problems. Each was scrubbed 80 points, \
         undone, typed into and undone (see field_sweep_tests.rs). {covered} sat \
         under another part of the window and were skipped.\n\n",
        reports.len(),
        bad.len()
    );
    let dead: Vec<&&FieldReport> = bad
        .iter()
        .filter(|r| r.scrub == "nothing" && r.typed == "nothing")
        .collect();
    if !dead.is_empty() {
        md += "## Look editable but aren't (no scrub, no typing, no message)\n\n";
        for r in &dead {
            md += &format!("- {} / **{}** ({})\n", r.opener, r.label, r.from);
        }
        md += "\n";
    }
    let table = |md: &mut String, rows: &[&&FieldReport]| {
        *md += "| Panel | Field | Key | From | Scrub | Typed | Problems |\n|---|---|---|---|---|---|---|\n";
        for r in rows {
            *md += &format!(
                "| {} | {} | {} | {} | {} {} | {} {} | {} |\n",
                r.opener.replace('|', "\\|"),
                r.label.replace('|', "\\|"),
                r.key.as_deref().unwrap_or(""),
                r.from,
                r.scrub,
                r.scrub_to,
                r.typed,
                r.typed_to,
                r.problems.join("; ").replace('|', "\\|"),
            );
        }
        *md += "\n";
    };
    // A refusal that isn't about the number itself usually means the
    // sweep's box patch doesn't suit the tool (a UV-only tool, a line
    // drawn the wrong way): worth a look, but listed apart.
    let setup_only = |r: &&&FieldReport| {
        r.problems.iter().all(|p| {
            (p.starts_with("scrub: refused") || p.starts_with("typing: refused"))
                && !p.contains("whole number")
        })
    };
    let (setup, real): (Vec<&&FieldReport>, Vec<&&FieldReport>) =
        bad.iter().partition(|r| setup_only(r));
    md += "## Problems\n\n";
    table(&mut md, &real);
    if !setup.is_empty() {
        md += "## Refused in the sweep's scene (may need another setup to test)\n\n";
        table(&mut md, &setup);
    }
    if !crashed.is_empty() {
        md += "\n## Openers that crashed\n\n";
        for c in crashed {
            md += &format!("- {c}\n");
        }
    }
    std::fs::write(dir.join("field-sweep.md"), md).unwrap();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_and_whole_numbers_read_from_field_text() {
        assert_eq!(number_in("1.5 m"), Some(1.5));
        assert_eq!(number_in("-3"), Some(-3.));
        assert_eq!(number_in("50 %"), Some(50.));
        assert!(whole("12"));
        assert!(whole("12 px"));
        assert!(!whole("0.5"));
        assert!(!whole("1.0 m"));
        assert!(!whole("0 m"));
        assert!(!whole("90°"));
        assert_eq!(typed_values("3"), vec!["4", "2"]);
        assert_eq!(typed_values("0 m"), vec!["0.1", "-0.1"]);
        assert_eq!(typed_values("0.001 m"), vec!["0.0008", "0.0012"]);
        assert_eq!(typed_values("2.00"), vec!["1.6", "2.4"]);
    }
}
