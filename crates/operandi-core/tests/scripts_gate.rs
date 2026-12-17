//! The test gate scripts report failure when Cargo fails (Astra P1-001).
//!
//! `scripts/test-all.sh` used to pipe Cargo's build output straight into
//! the reader that lists test programs, so a program that failed to
//! compile or link was left out and the script still passed. These tests
//! run the real script with a fake Cargo (`CARGO_BIN`) and check its exit
//! code.
#![cfg(unix)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn write_executable(path: &Path, body: &str) {
    fs::write(path, body).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

/// A fake Cargo whose `--no-run` build lists one test program (a script
/// that exits `test_status`) and then exits `build_status`.
fn run_test_all(build_status: i32, test_status: i32) -> (i32, String) {
    let dir = std::env::temp_dir().join(format!(
        "operandi-scripts-gate-{}-{build_status}-{test_status}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let exe = dir.join("fake-test");
    write_executable(
        &exe,
        &format!("#!/bin/sh\necho 'test result: ok. 1 passed; 0 failed'\nexit {test_status}\n"),
    );
    let artifact = format!(
        r#"{{"reason":"compiler-artifact","executable":"{}","profile":{{"test":true}},"target":{{"name":"fake","kind":["test"]}},"manifest_path":"{}"}}"#,
        exe.display(),
        dir.join("Cargo.toml").display()
    );
    let message =
        r#"{"reason":"compiler-message","message":{"rendered":"error: linking failed\n"}}"#;
    let cargo = dir.join("fake-cargo");
    write_executable(
        &cargo,
        &format!("#!/bin/sh\nprintf '%s\\n' '{artifact}' '{message}'\nexit {build_status}\n"),
    );
    let out = Command::new("sh")
        .arg(repo_root().join("scripts/test-all.sh"))
        .env("CARGO_BIN", &cargo)
        .output()
        .unwrap();
    let _ = fs::remove_dir_all(&dir);
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    (out.status.code().unwrap_or(-1), text)
}

#[test]
fn test_all_fails_with_cargos_exit_code_when_the_build_fails() {
    // The build listed a program but still failed (one target didn't link).
    let (code, text) = run_test_all(17, 0);
    assert_eq!(code, 17, "{text}");
    assert!(text.contains("cargo exit 17"), "{text}");
    assert!(
        text.contains("linking failed"),
        "compiler messages shown: {text}"
    );
    assert!(!text.contains("tests passed"), "no tests run: {text}");
}

#[test]
fn test_all_fails_when_a_test_program_fails() {
    let (code, text) = run_test_all(0, 1);
    assert_ne!(code, 0, "{text}");
    assert!(text.contains("=== FAILED: fake-test"), "{text}");
}

#[test]
fn test_all_passes_when_everything_passes() {
    let (code, text) = run_test_all(0, 0);
    assert_eq!(code, 0, "{text}");
    assert!(text.contains("1 tests passed"), "{text}");
}

/// check-fast.sh's scope for a set of changed paths, from the Cargo lines
/// a fake Cargo was asked to run.
fn check_fast_scope(changed: &str) -> String {
    let dir = std::env::temp_dir().join(format!(
        "operandi-check-fast-{}-{}",
        std::process::id(),
        changed.len()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let cargo = dir.join("fake-cargo");
    write_executable(&cargo, "#!/bin/sh\necho \"cargo $*\"\n");
    let out = Command::new("sh")
        .arg(repo_root().join("scripts/check-fast.sh"))
        .env("CARGO_BIN", &cargo)
        .env("CHECK_FAST_CHANGED", changed)
        .output()
        .unwrap();
    let _ = fs::remove_dir_all(&dir);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).into_owned()
}

/// Astra P10-001: a change to a root fixture tests the whole workspace,
/// since core and MCP tests read them too.
#[test]
fn check_fast_tests_the_workspace_for_fixture_changes() {
    let app = check_fast_scope("crates/operandi-app/src/main.rs");
    assert!(app.contains("clippy --locked -p operandi-app"), "{app}");
    let fixture = check_fast_scope("fixtures/node-materials/noise.json");
    assert!(fixture.contains("--workspace"), "{fixture}");
    let mixed = check_fast_scope("fixtures/a.obj\ncrates/operandi-app/src/main.rs");
    assert!(mixed.contains("--workspace"), "{mixed}");
    let docs = check_fast_scope("docs/PROGRESS.md");
    assert!(docs.contains("fmt was the only check"), "{docs}");
}

/// merge-check.sh's plan in its locked re-run (the run that does the work),
/// given what the first run exported. Uses this checkout and a fake specs
/// folder, and stops before building (OPERANDI_MERGE_CHECK_PLAN).
fn merge_check_locked_plan(vars: &[(&str, &str)]) -> String {
    let dir = std::env::temp_dir().join(format!(
        "operandi-merge-check-plan-{}-{}",
        std::process::id(),
        vars.iter().map(|(_, v)| v.len()).sum::<usize>()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("specifications")).unwrap();
    let mut cmd = Command::new("sh");
    cmd.arg(repo_root().join("scripts/merge-check.sh"))
        .env("OPERANDI_MERGE_CHECK_LOCKED", "1")
        .env("OPERANDI_MERGE_CHECK_DIR", "here")
        .env("OPERANDI_MERGE_CHECK_PLAN", "1")
        .env("OPERANDI_SPECS", &dir)
        .env_remove("OPERANDI_MERGE_CHECK_QUICK")
        .env_remove("OPERANDI_MERGE_CHECK_SCOPE")
        // A merge check runs this test with these set for its own train
        // (OPERANDI_MERGE_CHECK_COMMIT names a branch this checkout may not
        // have), so the inner run must not inherit them.
        .env_remove("OPERANDI_MERGE_CHECK_COMMIT")
        .env_remove("OPERANDI_MERGE_CHECK_TRAIN")
        .env_remove("OPERANDI_MERGE_CHECK_ALL")
        .env_remove("OPERANDI_MERGE_CHECK_FORCE")
        .env_remove("OPERANDI_MERGE_CHECK_MAX");
    for (key, value) in vars {
        cmd.env(key, value);
    }
    let out = cmd.output().unwrap();
    let _ = fs::remove_dir_all(&dir);
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(out.status.success(), "{text}");
    text
}

/// The locked re-run must use the quick flag and test scope the first run
/// worked out (they reach it only through the environment), and leave the
/// app's Cycles/USD features out when the app isn't being tested.
#[test]
fn merge_check_locked_run_keeps_the_first_runs_scope() {
    let scoped = merge_check_locked_plan(&[(
        "OPERANDI_MERGE_CHECK_SCOPE",
        "-p operandi-app -p operandi-usd",
    )]);
    assert!(
        scoped.contains("quick=0 scope=-p operandi-app -p operandi-usd "),
        "{scoped}"
    );
    let no_app =
        merge_check_locked_plan(&[("OPERANDI_MERGE_CHECK_SCOPE", "-p operandi-preset-convert")]);
    assert!(
        no_app.contains("scope=-p operandi-preset-convert features=none"),
        "{no_app}"
    );
    let quick = merge_check_locked_plan(&[
        ("OPERANDI_MERGE_CHECK_QUICK", "1"),
        ("OPERANDI_MERGE_CHECK_SCOPE", "-p operandi-app"),
    ]);
    assert!(quick.contains("quick=1 "), "{quick}");
    assert!(quick.contains("features=none"), "{quick}");
    let default = merge_check_locked_plan(&[]);
    assert!(default.contains("quick=0 scope=--workspace "), "{default}");
}
