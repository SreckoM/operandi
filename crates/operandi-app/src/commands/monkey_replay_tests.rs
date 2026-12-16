//! Replays a monkey session's printed steps and cuts them down to the
//! fewest that still fail the same way (any steps, not only a prefix).
//! A local investigation tool, opt-in:
//! `OPERANDI_MONKEY_STEPS=<file> cargo test -p operandi-app monkey_replay -- --ignored --nocapture`
//! where the file holds the steps exactly as the failure printed them.
use crate::command_contract_tests::{Setup, close_result_windows};
use crate::*;
use operandi_core::persistence;
use std::panic::{AssertUnwindSafe, catch_unwind};

/// Parses `select points Points([0, 2])`, `select edges Edges([(2, 6)])`,
/// `select polygons Faces([5])` into a mode and numbers.
fn selection(step: &str) -> Option<(Mode, Vec<u32>)> {
    let rest = step.strip_prefix("select ")?;
    let mode = match rest.split(' ').next()? {
        "points" => Mode::Vertex,
        "edges" => Mode::Edge,
        "polygons" => Mode::Polygon,
        _ => return None,
    };
    let numbers = rest
        .split(|c: char| !c.is_ascii_digit())
        .filter(|s| !s.is_empty())
        .map(|s| s.parse().unwrap())
        .collect();
    Some((mode, numbers))
}

fn select(a: &mut Operandi, mode: Mode, numbers: &[u32]) {
    a.run(Command::Mode(mode));
    let s = &mut a.editor.scene.selection;
    s.faces.clear();
    s.edges.clear();
    s.vertices.clear();
    match mode {
        Mode::Vertex => s.vertices = numbers.to_vec().into(),
        Mode::Edge => {
            s.edges = numbers
                .chunks(2)
                .map(|p| (p[0], p[1]))
                .collect::<Vec<_>>()
                .into()
        }
        _ => s.faces = numbers.to_vec().into(),
    }
}

/// The first failure kind replaying `steps` from `setup`, with the step
/// number it happened at; `None` when every check holds.
pub(crate) fn replay(setup: Setup, steps: &[String]) -> Option<(usize, String)> {
    let mut a = setup.app();
    for (n, step) in steps.iter().enumerate() {
        if let Some((mode, numbers)) = selection(step) {
            select(&mut a, mode, &numbers);
            continue;
        }
        let ran = catch_unwind(AssertUnwindSafe(|| {
            a.execute(step);
            close_result_windows(&mut a);
            a
        }));
        a = match ran {
            Ok(a) => a,
            Err(_) => return Some((n, "panics".into())),
        };
        for item in &a.editor.scene.items {
            if let Err(e) = item.mesh.validate() {
                return Some((n, format!("invalid mesh: {e}")));
            }
        }
        let bytes = match persistence::encode(&a.editor.scene) {
            Ok(bytes) => bytes,
            Err(e) => return Some((n, format!("can't save: {e}"))),
        };
        match persistence::decode(&bytes).and_then(|s| persistence::encode(&s)) {
            Ok(again) if again == bytes => {}
            Ok(_) => return Some((n, "saves and reopens differently".into())),
            Err(e) => return Some((n, format!("doesn't reopen: {e}"))),
        }
    }
    None
}

/// Removes steps one at a time (repeating until nothing more can go)
/// while the replay still fails with `kind`.
pub(crate) fn minimize(setup: Setup, steps: Vec<String>, kind: &str) -> Vec<String> {
    minimize_with(steps, kind, |fewer| replay(setup, fewer))
}

/// Removes single steps while `run` still fails the same way as the full
/// run: the same message (`kind`) at the same command. The message alone
/// isn't enough: "saves and reopens differently" after one command is a
/// different defect from the same words after another (independent
/// review, 2026-12-16). The result is single-deletion minimal: no one
/// step can be removed, though removing two at once might still fail.
fn minimize_with(
    mut steps: Vec<String>,
    kind: &str,
    run: impl Fn(&[String]) -> Option<(usize, String)>,
) -> Vec<String> {
    let Some(last) = steps.last().cloned() else {
        return steps;
    };
    let same = |s: &[String], (at, k): &(usize, String)| k == kind && s[*at] == last;
    loop {
        let before = steps.len();
        let mut i = 0;
        while i < steps.len() {
            let mut fewer = steps.clone();
            fewer.remove(i);
            match run(&fewer) {
                Some(found) if same(&fewer, &found) => {
                    fewer.truncate(found.0 + 1);
                    steps = fewer;
                }
                _ => i += 1,
            }
        }
        if steps.len() == before {
            return steps;
        }
    }
}

#[test]
fn minimizing_keeps_the_failing_command() {
    let steps: Vec<String> = ["poly.bevel", "poly.extrude", "Undo"]
        .map(str::to_owned)
        .to_vec();
    let kind = "saves and reopens differently";
    // The full run fails at Undo. Without Undo, the same words come at
    // the extrude: another defect, which must not replace the first.
    let run = |s: &[String]| -> Option<(usize, String)> {
        let at = s.iter().position(|x| x == "Undo" || x == "poly.extrude")?;
        let undo_after_bevel = s[at] == "Undo" && s.contains(&"poly.bevel".to_owned());
        (undo_after_bevel || s[at] == "poly.extrude").then(|| (at, kind.to_owned()))
    };
    let cut = minimize_with(steps, kind, run);
    assert_eq!(cut, ["poly.bevel", "Undo"].map(str::to_owned).to_vec());
    // Steps that aren't needed go, wherever they are.
    let spread: Vec<String> = ["a", "poly.bevel", "b", "c", "Undo"]
        .map(str::to_owned)
        .to_vec();
    let needs_bevel = |s: &[String]| {
        let at = s.iter().position(|x| x == "Undo")?;
        s.contains(&"poly.bevel".to_owned())
            .then(|| (at, kind.to_owned()))
    };
    assert_eq!(
        minimize_with(spread, kind, needs_bevel),
        ["poly.bevel", "Undo"].map(str::to_owned).to_vec()
    );
}

#[test]
#[ignore = "investigation tool: OPERANDI_MONKEY_STEPS=<file> (see the module comment)"]
fn monkey_replay() {
    let path = std::env::var("OPERANDI_MONKEY_STEPS").expect("OPERANDI_MONKEY_STEPS");
    let text = std::fs::read_to_string(path).unwrap();
    let mut lines = text.lines().map(str::trim).filter(|l| !l.is_empty());
    let start = lines.next().unwrap().trim_start_matches('\u{feff}');
    let setup = Setup::ALL
        .into_iter()
        .find(|s| start == format!("start: box, {s:?}"))
        .expect("a start line");
    let steps: Vec<String> = lines.map(str::to_owned).collect();
    let Some((at, kind)) = replay(setup, &steps) else {
        println!("REPLAY PASSES: no failure");
        return;
    };
    println!("REPLAY FAILS at step {} of {}: {kind}", at + 1, steps.len());
    let small = minimize(setup, steps[..=at].to_vec(), &kind);
    println!("MINIMAL ({} steps):", small.len());
    println!("    start: box, {setup:?}");
    for s in &small {
        println!("    {s}");
    }
}
