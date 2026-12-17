//! The kit contract, version 1 (docs/KITS.md): the manifest, the Kits
//! folder, installing, turning kits on, and importing through a kit's
//! helper program.
#[cfg(unix)]
use operandi_core::interchange;
use operandi_core::kit_folder::{self, KitState};
use operandi_core::kit_import;
use operandi_core::kit_import::KitImporter;
use operandi_core::kit_manifest::{KIT_API_VERSION, KitManifest, this_platform};
use std::path::{Path, PathBuf};
#[cfg(unix)]
use std::sync::Mutex;

/// The importer table is one per process: tests that set it take turns.
#[cfg(unix)]
static TABLE: Mutex<()> = Mutex::new(());

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("operandi-kits-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn manifest(id: &str, ext: &str, helper: &str) -> String {
    format!(
        r#"
[kit]
id = "{id}"
name = "Test {id}"
version = "0.1.0"
api_version = 1
licence = "GPL-3.0-or-later"
authors = ["Tester"]

[[importer]]
label = "Test files"
extensions = ["{ext}"]
output = "ply"
timeout_seconds = 2

[importer.helper]
any = "{helper}"
"#
    )
}

#[test]
fn a_good_manifest_parses() {
    let m = KitManifest::parse(&manifest("toy_import", "toy", "bin/helper")).unwrap();
    assert_eq!(m.kit.id, "toy_import");
    // An API 1 manifest stays API 1 (KIT_API_VERSION is 2 since kit commands).
    assert_eq!(m.kit.api_version, 1);
    const { assert!(KIT_API_VERSION >= 2) };
    assert_eq!(m.importers.len(), 1);
    let imp = &m.importers[0];
    assert_eq!(imp.extensions, ["toy"]);
    assert_eq!(imp.helper_for(&this_platform()), Some("bin/helper"));
    assert_eq!(imp.timeout_seconds, 2);
}

#[test]
fn a_kit_for_a_newer_api_says_so() {
    let text = manifest("toy_import", "toy", "bin/helper")
        .replace("api_version = 1", "api_version = 99\nshiny_new_field = 1");
    let e = KitManifest::parse(&text).unwrap_err();
    assert!(e.contains("needs kit API 99"), "{e}");
}

#[test]
fn min_operandi_says_which_operandi_a_kit_needs() {
    let with = |min: &str| {
        manifest("toy_import", "toy", "bin/helper").replace(
            "api_version = 1",
            &format!("api_version = 1\nmin_operandi = {min}"),
        )
    };
    // This build (or an older release) is fine; a pre-release suffix and
    // missing numbers don't matter.
    for ok in [r#""0.0.1""#, r#""0.1""#, r#""0.1.0-beta.2""#] {
        let m = KitManifest::parse(&with(ok)).unwrap_or_else(|e| panic!("{ok}: {e}"));
        assert!(m.kit.min_operandi.is_some());
    }
    // A later release is refused with what to do, even when the kit also
    // uses a field this build doesn't know yet.
    let e = KitManifest::parse(&(with(r#""99.1.0""#) + "\nshiny_new_field = 1")).unwrap_err();
    assert!(
        e.contains("needs Operandi 99.1.0 or newer") && e.contains("Update Operandi"),
        "{e}"
    );
    for bad in ["2", r#""soon""#, r#""1.x""#] {
        let e = KitManifest::parse(&with(bad)).unwrap_err();
        assert!(e.contains("like \"0.2.0\""), "{bad}: {e}");
    }
    // Without it, nothing is checked.
    let m = KitManifest::parse(&manifest("toy_import", "toy", "bin/helper")).unwrap();
    assert_eq!(m.kit.min_operandi, None);
}

#[test]
fn release_numbers_read_operandi_versions() {
    use operandi_core::kit_manifest::release_numbers;
    assert_eq!(release_numbers("0.2.0"), Some(vec![0, 2, 0]));
    assert_eq!(release_numbers("1.10"), Some(vec![1, 10]));
    assert_eq!(release_numbers("0.3.0-dev+abc"), Some(vec![0, 3, 0]));
    assert_eq!(release_numbers("v1.0"), None);
}

#[test]
fn bad_manifests_are_refused_with_a_reason() {
    let good = manifest("toy_import", "toy", "bin/helper");
    let cases = [
        (good.replace("authors", "auhtors"), "unknown field"),
        (good.replace("toy_import", "Toy-Import"), "lower-case"),
        (good.replace("toy_import", "poly"), "own command namespaces"),
        (
            good.replace("toy_import", "operandi"),
            "own command namespaces",
        ),
        (
            good.replace("[\"toy\"]", "[\"obj\"]"),
            "read by Operandi itself",
        ),
        (good.replace("[\"toy\"]", "[\".toy\"]"), "without the dot"),
        (
            good.replace("[\"toy\"]", "[\"toy\", \"toy\"]"),
            "two importers",
        ),
        (
            good.replace("output = \"ply\"", "output = \"obj\""),
            "output must be",
        ),
        (
            good.replace("bin/helper", "../outside"),
            "inside the kit folder",
        ),
        (
            good.replace("bin/helper", "/usr/bin/true"),
            "inside the kit folder",
        ),
        (
            good.replace("any =", "beos-m68k ="),
            "Unknown helper platform",
        ),
        (
            good.replace("timeout_seconds = 2", "timeout_seconds = 0"),
            "timeout",
        ),
        (
            good.replace("licence = \"GPL-3.0-or-later\"", "licence = \" \""),
            "licence",
        ),
    ];
    for (text, want) in cases {
        let e = KitManifest::parse(&text).unwrap_err();
        assert!(e.contains(want), "wanted \"{want}\", got: {e}");
    }
}

#[test]
fn discover_lists_kits_and_the_ones_that_cannot_load() {
    let kits = temp_dir("discover");
    assert!(kit_folder::discover(&kits.join("missing")).is_empty());
    for (folder, id) in [("alpha", "alpha"), ("beta", "not_beta")] {
        std::fs::create_dir_all(kits.join(folder)).unwrap();
        std::fs::write(
            kits.join(folder).join("kit.toml"),
            manifest(id, "abc1", "h"),
        )
        .unwrap();
    }
    std::fs::create_dir_all(kits.join("broken")).unwrap();
    std::fs::create_dir_all(kits.join(".installing-x")).unwrap();
    let found = kit_folder::discover(&kits);
    let ids: Vec<String> = found.iter().map(|k| k.id()).collect();
    assert_eq!(ids, ["alpha", "beta", "broken"]);
    assert!(found[0].manifest.is_ok());
    assert!(
        found[1]
            .manifest
            .as_ref()
            .unwrap_err()
            .contains("folder named not_beta")
    );
    assert!(
        found[2]
            .manifest
            .as_ref()
            .unwrap_err()
            .contains("Can't read")
    );
}

#[test]
fn kit_state_round_trips_and_defaults_to_nothing_on() {
    let dir = temp_dir("state");
    let path = dir.join("kits.toml");
    assert_eq!(KitState::read(&path), KitState::default());
    std::fs::write(&path, "not toml [[[").unwrap();
    assert!(KitState::read(&path).enabled.is_empty());
    let mut state = KitState::default();
    state.enabled.insert("alpha".into());
    state.write(&path).unwrap();
    assert_eq!(KitState::read(&path), state);
}

#[test]
fn bundled_kits_are_on_until_turned_off_and_an_installed_kit_replaces_one() {
    let root = temp_dir("bundled");
    let (user, app) = (root.join("Kits"), root.join("Bundled"));
    for (dir, id) in [
        (&app, "hydra"),
        (&app, "extra"),
        (&user, "extra"),
        (&user, "alpha"),
    ] {
        std::fs::create_dir_all(dir.join(id)).unwrap();
        std::fs::write(dir.join(id).join("kit.toml"), manifest(id, "abc1", "h")).unwrap();
    }
    let found = kit_folder::discover_all(&user, Some(&app));
    let listed: Vec<(String, bool)> = found.iter().map(|k| (k.id(), k.bundled)).collect();
    // The user's "extra" replaces the bundled one; "hydra" comes from the app.
    assert_eq!(
        listed,
        [
            ("alpha".to_owned(), false),
            ("extra".to_owned(), false),
            ("hydra".to_owned(), true)
        ]
    );
    let hydra = &found[2];
    let alpha = &found[0];
    let mut state = KitState::default();
    assert!(state.is_on(hydra), "a bundled kit starts on");
    assert!(!state.is_on(alpha), "an installed kit starts off");
    assert!(state.set_on(hydra, false));
    assert!(!state.is_on(hydra));
    assert!(!state.set_on(hydra, false), "already off");
    assert!(state.set_on(alpha, true));
    // The choice is kept, and a file from before bundled kits still reads.
    let path = root.join("kits.toml");
    state.write(&path).unwrap();
    assert_eq!(KitState::read(&path), state);
    std::fs::write(&path, "enabled = [\"alpha\"]\n").unwrap();
    let old = KitState::read(&path);
    assert!(old.is_on(alpha) && old.is_on(hydra));
    assert_eq!(kit_folder::discover_all(&user, None).len(), 2);
}

/// A kit folder at `dir/<id>` holding `kit.toml` and a helper script.
fn make_kit(root: &Path, id: &str, ext: &str, script: &str) -> PathBuf {
    let dir = root.join(id);
    std::fs::create_dir_all(dir.join("bin")).unwrap();
    std::fs::write(dir.join("kit.toml"), manifest(id, ext, "bin/helper")).unwrap();
    std::fs::write(dir.join("bin/helper"), script).unwrap();
    dir
}

#[test]
fn install_copies_a_kit_folder_and_leaves_it_off() {
    let root = temp_dir("install");
    let source = make_kit(&root.join("src"), "gamma", "gam", "#!/bin/sh\n");
    let kits = root.join("Kits");
    assert_eq!(kit_folder::install(&source, &kits, false).unwrap(), "gamma");
    assert!(kits.join("gamma/kit.toml").is_file());
    assert!(kits.join("gamma/bin/helper").is_file());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(kits.join("gamma/bin/helper"))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o111, 0o111, "helper made runnable");
    }
    let e = kit_folder::install(&source, &kits, false).unwrap_err();
    assert!(e.contains("already installed"), "{e}");
    kit_folder::install(&source, &kits, true).unwrap();
    // Installing never turns a kit on, so nothing loads.
    let report = kit_import::load(&kit_folder::discover(&kits), &KitState::default());
    assert!(report.importers.is_empty() && report.problems.is_empty());
    // A folder without a manifest is refused and installs nothing.
    std::fs::create_dir_all(root.join("empty")).unwrap();
    assert!(kit_folder::install(&root.join("empty"), &kits, false).is_err());
    assert_eq!(kit_folder::discover(&kits).len(), 1);
}

#[test]
fn load_takes_only_kits_that_are_on() {
    let kits = temp_dir("load");
    make_kit(&kits, "delta", "dlt", "#!/bin/sh\n");
    make_kit(&kits, "epsilon", "dlt", "#!/bin/sh\n");
    std::fs::create_dir_all(kits.join("zeta")).unwrap();
    std::fs::write(
        kits.join("zeta/kit.toml"),
        manifest("zeta", "zet", "bin/nothing"),
    )
    .unwrap();
    let found = kit_folder::discover(&kits);
    let mut state = KitState::default();
    assert!(kit_import::load(&found, &state).importers.is_empty());
    state
        .enabled
        .extend(["delta".into(), "epsilon".into(), "zeta".into()]);
    let report = kit_import::load(&found, &state);
    assert_eq!(report.importers.len(), 1);
    assert_eq!(report.importers[0].kit_id, "delta");
    assert_eq!(report.problems.len(), 2, "{:?}", report.problems);
    assert!(report.problems[0].contains("already imported by another kit"));
    assert!(report.problems[1].contains("bin/nothing is missing"));
}

/// `structure_option` names the check or choice that decides whether
/// the parts are picked first; off or the first choice imports
/// straight away.
#[test]
fn structure_option_decides_whether_parts_are_picked() {
    let base = manifest("sop", "sop", "bin/helper")
        .replace("api_version = 1", "api_version = 2")
        .replace(
            "timeout_seconds = 2\n",
            "timeout_seconds = 2\nstructure = true\nstructure_option = \"content\"\n",
        );
    let choice = "[[importer.option]]\nkey = \"content\"\nlabel = \"Content\"\n\
                  kind = \"choice\"\nchoices = [\"Geometry\", \"Structure\"]\ndefault = 0\n";
    let kits = temp_dir("structure_option");
    let dir = make_kit(&kits, "sop", "sop", "");
    let load = |fields: &str| {
        std::fs::write(dir.join("kit.toml"), format!("{base}{fields}")).unwrap();
        let mut state = KitState::default();
        state.enabled.insert("sop".into());
        let mut report = kit_import::load(&kit_folder::discover(&kits), &state);
        assert!(report.problems.is_empty(), "{:?}", report.problems);
        report.importers.remove(0)
    };
    let imp = load(choice);
    let pick = |v: Option<serde_json::Value>| {
        let mut o = kit_import::OptionValues::new();
        if let Some(v) = v {
            o.insert("content".into(), v);
        }
        imp.picks_parts(&o)
    };
    assert!(
        !pick(Some(serde_json::json!(0))),
        "Geometry imports at once"
    );
    assert!(pick(Some(serde_json::json!(1))), "Structure picks parts");
    assert!(!pick(None), "left out: its default, Geometry");
    assert!(!pick(Some(serde_json::json!(2))), "unknown choice");
    assert!(
        !pick(Some(serde_json::json!(true))),
        "a choice needs its index"
    );
    let check = load(
        "[[importer.option]]\nkey = \"content\"\nlabel = \"Content\"\nkind = \"check\"\ndefault = true\n",
    );
    let values = |v| kit_import::OptionValues::from_iter([("content".to_string(), v)]);
    assert!(check.picks_parts(&kit_import::OptionValues::new()));
    assert!(check.picks_parts(&values(serde_json::json!(true))));
    assert!(!check.picks_parts(&values(serde_json::json!(false))));
    assert!(!check.picks_parts(&values(serde_json::json!(1))));
    // Without structure_option the panel always opens; without
    // structure never.
    let always = KitImporter {
        structure_option: None,
        ..imp.clone()
    };
    assert!(always.picks_parts(&kit_import::OptionValues::new()));
    let never = KitImporter {
        structure: false,
        ..imp.clone()
    };
    assert!(!never.picks_parts(&kit_import::OptionValues::new()));
    // It must name a check or choice, and needs structure = true.
    let number = choice.replace("kind = \"choice\"", "kind = \"number\"");
    let e = KitManifest::parse(&format!("{base}{number}")).unwrap_err();
    assert!(e.contains("check or choice"), "{e}");
    let missing = base.replace(
        "structure_option = \"content\"",
        "structure_option = \"missing\"",
    );
    assert!(
        KitManifest::parse(&format!("{missing}{choice}"))
            .unwrap_err()
            .contains("missing")
    );
    let unstructured = base.replace("structure = true\n", "");
    let e = KitManifest::parse(&format!("{unstructured}{choice}")).unwrap_err();
    assert!(e.contains("needs structure"), "{e}");
    std::fs::remove_dir_all(kits).unwrap();
}

#[test]
fn structure_option_requires_api_two() {
    let base = manifest("api", "api", "h");
    let fields = "[[importer.option]]\nkey = \"parts\"\nlabel = \"Pick Parts\"\nkind = \"check\"";
    let text = base.replace(
        "[importer.helper]",
        "structure = true\nstructure_option = \"parts\"\n[importer.helper]",
    );
    let error = KitManifest::parse(&format!("{text}{fields}")).unwrap_err();
    assert!(
        error.contains("structure_option") && error.contains("api_version = 2"),
        "{error}"
    );
}

#[cfg(unix)]
mod helper_route {
    use super::*;

    const TRIANGLE_PLY: &str = "ply\nformat ascii 1.0\nelement vertex 3\nproperty float x\nproperty float y\nproperty float z\nelement face 1\nproperty list uchar int vertex_indices\nend_header\n0 0 0\n1 0 0\n0 1 0\n3 0 1 2\n";

    fn importer(tag: &str, ext: &str, script: &str) -> (PathBuf, KitImporter) {
        let root = temp_dir(tag);
        let id = format!("route_{ext}");
        let source = make_kit(&root.join("src"), &id, ext, script);
        let kits = root.join("Kits");
        kit_folder::install(&source, &kits, false).unwrap();
        let mut state = KitState::default();
        state.enabled.insert(id);
        let mut report = kit_import::load(&kit_folder::discover(&kits), &state);
        assert!(report.problems.is_empty(), "{:?}", report.problems);
        let input = root.join(format!("Part 7.{ext}"));
        std::fs::write(&input, "toy file").unwrap();
        (input, report.importers.remove(0))
    }

    #[test]
    fn a_helper_converts_the_file_and_its_notes_reach_the_user() {
        let script = format!(
            "#!/bin/sh\n[ \"$1\" = import ] || exit 9\n[ \"$OPERANDI_KIT_PROTOCOL\" = 1 ] || exit 8\n[ -f \"$2\" ] || exit 7\necho 'note: Tolerance 0.1 mm'\necho 'chatter that is not a note'\ncat > \"$3\" <<'END'\n{TRIANGLE_PLY}END\n"
        );
        let (input, imp) = importer("ok", "tri", &script);
        let imported = kit_import::run(&imp, &input).unwrap();
        assert_eq!(imported.scene.items.len(), 1);
        assert_eq!(imported.scene.items[0].mesh.faces.len(), 1);
        assert!(
            imported.scene.items[0].name.contains("Part 7"),
            "{}",
            imported.scene.items[0].name
        );
        assert_eq!(
            imported.notes.first().map(String::as_str),
            Some("Tolerance 0.1 mm")
        );
        assert!(!imported.notes.iter().any(|n| n.contains("chatter")));
    }

    #[test]
    fn import_goes_through_the_kit_table() {
        let _turn = TABLE.lock().unwrap_or_else(|e| e.into_inner());
        let script = format!("#!/bin/sh\ncat > \"$3\" <<'END'\n{TRIANGLE_PLY}END\n");
        let (input, imp) = importer("table", "tbl", &script);
        assert!(!interchange::is_importable(&input));
        assert!(interchange::import(&input).is_err());
        kit_import::set_kit_importers(vec![imp]);
        assert!(interchange::is_importable(&input));
        assert!(
            interchange::import_extensions()
                .iter()
                .any(|(e, l)| e == "tbl" && l == "Test files")
        );
        let imported = interchange::import(&input).unwrap();
        assert_eq!(imported.scene.items.len(), 1);
        kit_import::set_kit_importers(Vec::new());
        assert!(!interchange::is_importable(&input));
    }

    #[test]
    fn a_failing_helper_reports_its_last_error_lines() {
        let (input, imp) = importer(
            "fail",
            "bad",
            "#!/bin/sh\necho 'reading...' >&2\necho 'Bad STEP header' >&2\nexit 3\n",
        );
        let e = kit_import::run(&imp, &input).unwrap_err();
        assert!(
            e.contains("exit code 3") && e.contains("Bad STEP header"),
            "{e}"
        );
    }

    #[test]
    fn a_helper_that_writes_nothing_fails() {
        let (input, imp) = importer("empty", "nil", "#!/bin/sh\nexit 0\n");
        let e = kit_import::run(&imp, &input).unwrap_err();
        assert!(e.contains("wrote no file"), "{e}");
    }

    /// Progress lines reach the watch while the helper still runs; the
    /// option values arrive as JSON in OPERANDI_KIT_OPTIONS.
    #[test]
    fn progress_shows_while_it_runs_and_options_arrive() {
        use operandi_core::kit_progress::ImportWatch;
        let script = format!(
            "#!/bin/sh\necho 'progress: 0.25 Meshing part 1 of 4'\nsleep 1\ncp \"$OPERANDI_KIT_OPTIONS\" \"$OPERANDI_KIT_DIR/../seen.json\"\necho 'progress: 1 Writing USD'\ncat > \"$3\" <<'END'\n{TRIANGLE_PLY}END\n"
        );
        let (input, mut imp) = importer("progress", "prg", &script);
        imp.options = KitManifest::parse(&format!(
            "{}[[importer.option]]\nkey = \"subd\"\nlabel = \"SubD\"\nkind = \"check\"\n\
             [[importer.option]]\nkey = \"tolerance\"\nlabel = \"Tolerance\"\nkind = \"distance\"\ndefault = 0.0001\n",
            manifest("opts", "opt", "h")
        ))
        .unwrap()
        .importers[0]
            .options
            .clone();
        let watch = std::sync::Arc::new(ImportWatch::new());
        let mut given = kit_import::OptionValues::new();
        given.insert("subd".into(), serde_json::json!(true));
        let (w, i, im) = (watch.clone(), input.clone(), imp.clone());
        let run = std::thread::spawn(move || kit_import::run_watched(&im, &i, &given, &w));
        let started = std::time::Instant::now();
        while watch.progress().fraction.is_none() && started.elapsed().as_secs() < 10 {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        let p = watch.progress();
        assert_eq!(p.fraction, Some(0.25));
        assert_eq!(p.text, "Meshing part 1 of 4");
        assert!(run.join().unwrap().is_ok());
        let seen: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(imp.kit_dir.join("../seen.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(seen["subd"], serde_json::json!(true));
        assert_eq!(seen["tolerance"], serde_json::json!(0.0001));
        // An option the importer doesn't have is refused before it runs.
        let mut wrong = kit_import::OptionValues::new();
        wrong.insert("speed".into(), serde_json::json!(1));
        let e = kit_import::run_watched(&imp, &input, &wrong, &ImportWatch::new()).unwrap_err();
        assert!(e.contains("no option speed"), "{e}");
    }

    /// An importer with `structure = true`: `structure` gives the tree,
    /// and the parts picked from it reach the import as `include`.
    #[test]
    fn structure_gives_the_tree_and_include_reaches_the_import() {
        use operandi_core::kit_progress::ImportWatch;
        use operandi_core::kit_structure::{Picks, STRUCTURE_VERSION};
        let script = format!(
            "#!/bin/sh\nif [ \"$1\" = structure ]; then\ncat > \"$3\" <<'END'\n\
             {{\"version\":{STRUCTURE_VERSION},\"name\":\"rig\",\"nodes\":[\
             {{\"id\":\"a\",\"name\":\"Leg\",\"kind\":\"assembly\"}},\
             {{\"id\":\"p1\",\"parent\":\"a\",\"name\":\"Foot\",\"kind\":\"part\"}},\
             {{\"id\":\"p2\",\"parent\":\"a\",\"name\":\"Bolt\",\"kind\":\"part\"}}]}}\nEND\n\
             exit 0\nfi\ncp \"$OPERANDI_KIT_OPTIONS\" \"$OPERANDI_KIT_DIR/../seen.json\"\n\
             cat > \"$3\" <<'END'\n{TRIANGLE_PLY}END\n"
        );
        let (input, mut imp) = importer("structure", "str", &script);
        let watch = ImportWatch::new();
        // Off in the manifest: no tree.
        assert!(kit_import::read_structure(&imp, &input, &watch).is_err());
        imp.structure = true;
        let tree = kit_import::read_structure(&imp, &input, &watch).unwrap();
        assert_eq!(tree.parts(), 2);
        let mut picks = Picks::all(&tree);
        picks.toggle(2);
        let mut options = kit_import::OptionValues::new();
        options.insert(
            "include".into(),
            serde_json::json!(picks.include(&tree).unwrap()),
        );
        kit_import::run_watched(&imp, &input, &options, &watch).unwrap();
        let seen: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(imp.kit_dir.join("../seen.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(seen["include"], serde_json::json!(["p1"]));
        // Not a list of ids: refused before the helper runs.
        options.insert("include".into(), serde_json::json!("p1"));
        let e = kit_import::run_watched(&imp, &input, &options, &watch).unwrap_err();
        assert!(e.contains("list of part ids"), "{e}");
        // Without structure the key is unknown.
        imp.structure = false;
        options.insert("include".into(), serde_json::json!(["p1"]));
        let e = kit_import::run_watched(&imp, &input, &options, &watch).unwrap_err();
        assert!(e.contains("include"), "{e}");
    }

    /// A manifest may not take `include` for an option of its own when
    /// `structure` is on.
    #[test]
    fn structure_reserves_the_include_key() {
        let base = manifest("res", "res", "h").replace(
            "timeout_seconds = 2\n",
            "timeout_seconds = 2\nstructure = true\n",
        );
        let text = format!(
            "{base}[[importer.option]]\nkey = \"include\"\nlabel = \"Include\"\nkind = \"check\"\n"
        );
        let e = KitManifest::parse(&text).unwrap_err();
        assert!(e.contains("Operandi's"), "{e}");
    }

    /// Cancel stops the helper and the processes it started, at once.
    #[test]
    fn cancel_stops_the_helper_and_its_workers() {
        use operandi_core::kit_progress::ImportWatch;
        let (input, imp) = importer(
            "cancel",
            "cnc",
            "#!/bin/sh\nsleep 60 &\necho $! > \"$OPERANDI_KIT_DIR/../worker.pid\"\necho 'progress: 0.1 Loading'\nwait\n",
        );
        let watch = std::sync::Arc::new(ImportWatch::new());
        let (w, i, im) = (watch.clone(), input.clone(), imp.clone());
        let run =
            std::thread::spawn(move || kit_import::run_watched(&im, &i, &im.default_options(), &w));
        let pid_file = imp.kit_dir.join("../worker.pid");
        let started = std::time::Instant::now();
        while watch.progress().fraction.is_none() && started.elapsed().as_secs() < 10 {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        watch.cancel();
        let e = run.join().unwrap().unwrap_err();
        assert!(e.contains("canceled"), "{e}");
        assert!(started.elapsed().as_secs() < 10);
        let pid = std::fs::read_to_string(&pid_file).unwrap();
        let pid = pid.trim();
        // The worker is the killed helper's orphan: it can take a moment to
        // go, and a container's first process may leave it a zombie (dead,
        // not yet reaped), which `kill -0` still finds. Wait up to 2 s and
        // count a zombie as stopped.
        let running = || {
            let found = std::process::Command::new("kill")
                .args(["-0", pid])
                .stderr(std::process::Stdio::null())
                .status()
                .unwrap()
                .success();
            let zombie = std::fs::read_to_string(format!("/proc/{pid}/stat"))
                .ok()
                .and_then(|s| {
                    s.rsplit_once(')')
                        .map(|(_, r)| r.trim_start().starts_with('Z'))
                })
                .unwrap_or(false);
            found && !zombie
        };
        let waited = std::time::Instant::now();
        while running() && waited.elapsed().as_millis() < 2000 {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert!(!running(), "the helper's worker {pid} still runs");
    }

    #[test]
    fn a_helper_that_hangs_is_stopped() {
        let (input, mut imp) = importer("hang", "slo", "#!/bin/sh\nexec sleep 30\n");
        imp.timeout = std::time::Duration::from_millis(300);
        let started = std::time::Instant::now();
        let e = kit_import::run(&imp, &input).unwrap_err();
        assert!(e.contains("was stopped"), "{e}");
        assert!(started.elapsed().as_secs() < 10);
    }
}

/// The example kit end to end: build and pack it, install the zip, turn
/// it on, import its cube. Needs cargo and zip, so it's opt-in:
/// `cargo test --locked --workspace -- kits::the_example_kit --ignored`.
#[cfg(unix)]
#[test]
#[ignore = "builds the example kit's helper; run by hand (see the comment)"]
fn the_example_kit_imports_its_cube() {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let out = temp_dir("example");
    let packed = std::process::Command::new(repo.join("scripts/package-kit.sh"))
        .arg(repo.join("examples/kits/off_import"))
        .arg(&out)
        .status()
        .unwrap();
    assert!(packed.success());
    let zip = std::fs::read_dir(&out)
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .find(|p| kit_folder::is_package(p))
        .expect("a kit package (.opkit)");
    let kits = out.join("Kits");
    assert_eq!(
        kit_folder::install(&zip, &kits, false).unwrap(),
        "off_import"
    );
    let mut state = KitState::default();
    state.enabled.insert("off_import".into());
    let report = kit_import::load(&kit_folder::discover(&kits), &state);
    assert!(report.problems.is_empty(), "{:?}", report.problems);
    let imported = kit_import::run(
        &report.importers[0],
        &repo.join("examples/kits/off_import/cube.off"),
    )
    .unwrap();
    assert_eq!(imported.scene.items.len(), 1);
    assert_eq!(imported.scene.items[0].mesh.faces.len(), 6);
    assert_eq!(imported.notes[0], "Read 8 points and 6 polygons");
}

const PYTHON_KIT: &str = r#"
[kit]
id = "live_toy"
name = "Live Toy"
version = "0.1.0"
api_version = 2
licence = "MIT"

[python]

[permissions]
network = ["localhost:8980"]
folders = ["{cache}/Toy/exchange"]

[[python.command]]
name = "liveLink"
label = "Live Link"
args = ["on"]
"#;

#[test]
fn an_api_2_kit_declares_python_commands_and_permissions() {
    let m = KitManifest::parse(PYTHON_KIT).unwrap();
    assert_eq!(m.python.as_ref().unwrap().path, "python");
    let py = m.python.as_ref().unwrap();
    assert_eq!(py.commands[0].name, "liveLink");
    assert_eq!(py.commands[0].args, ["on"]);
    assert!(m.commands.is_empty(), "[[command]] is kit_commands' table");
    assert_eq!(
        m.permissions.describe(),
        "connects to localhost:8980; uses the folders {cache}/Toy/exchange"
    );
}

#[test]
fn api_2_parts_are_checked() {
    let bad = |from: &str, to: &str, says: &str| {
        let e = KitManifest::parse(&PYTHON_KIT.replace(from, to)).unwrap_err();
        assert!(e.contains(says), "{from} -> {to}: {e}");
    };
    bad("api_version = 2", "api_version = 1", "need api_version = 2");
    bad("localhost:8980", "example.com:80", "only this computer");
    bad("localhost:8980", "localhost:0", "port 1 to 65535");
    bad("{cache}/Toy/exchange", "/etc", "must start with one of");
    bad("{cache}/Toy/exchange", "{cache}/../x", "no ..");
    bad(
        "name = \"liveLink\"",
        "name = \"Live-Link\"",
        "letters and digits",
    );
    bad(
        "args = [\"on\"]",
        "args = [\"o n\"]",
        "letters, digits or _",
    );
    // A Python command under [[command]] reads as a command-line command.
    bad("[[python.command]]", "[[command]]", "unknown field");
}

#[test]
fn item_tags_are_channels_and_item_list_finds_them() {
    use operandi_core::command_line::run_line;
    let mut e = operandi_core::Editor::default();
    run_line(&mut e, "mesh.new name:Solid").unwrap().unwrap();
    let id = e.scene.selection.item.unwrap();
    run_line(
        &mut e,
        &format!("item.channel item:{id} name:tag:PLID value:11"),
    )
    .unwrap()
    .unwrap();
    let read = |e: &operandi_core::Editor, line: &str| {
        operandi_core::command_exec::answer(
            e,
            line.split_whitespace().next().unwrap(),
            &operandi_core::command_line::json_args(
                line.split_whitespace().next().unwrap(),
                &operandi_core::command_line::tokens(line).unwrap()[1..],
            )
            .unwrap(),
        )
        .unwrap()
        .unwrap()
    };
    assert_eq!(
        read(&e, &format!("item.channel item:{id} name:tag:PLID value:?")),
        "11"
    );
    let list = read(&e, "operandi.item.list tag:PLID value:11");
    let v: serde_json::Value = serde_json::from_str(&list).unwrap();
    assert_eq!(v[0]["id"], id);
    assert_eq!(v[0]["tags"]["PLID"], "11");
    assert_eq!(v[0]["kind"], "mesh");
    assert_eq!(
        e.history.undo.len(),
        2,
        "mesh.new and the tag, one step each"
    );
    let none = read(&e, "operandi.item.list tag:PLID value:12");
    assert_eq!(none, "[]");
}

#[test]
fn put_items_writes_a_file_of_items_as_one_step() {
    use operandi_core::item_put::{ItemPut, PutKind, PutParent};
    use operandi_core::script_mesh::{MeshData, WeldInput, weld};
    let soup = |positions: &[f32], indices: &[i32], faces: &[i32], scale, z_up| {
        weld(&WeldInput {
            positions,
            indices,
            faces,
            scale,
            z_up_to_y_up: z_up,
            ..Default::default()
        })
        .map(|w| w.mesh)
    };
    let mut e = operandi_core::Editor::default();
    // Two triangles of a quad, points repeated per triangle (CAD style).
    let quad = soup(
        &[
            0., 0., 0., 1., 0., 0., 1., 1., 0., 0., 0., 0., 1., 1., 0., 0., 1., 0.,
        ],
        &[0, 1, 2, 3, 4, 5],
        &[],
        2.0,
        true,
    )
    .unwrap();
    assert_eq!(quad.points.len(), 4, "welded");
    assert_eq!(quad.polygons, [vec![0, 1, 2], vec![0, 2, 3]]);
    assert_eq!(quad.points[2], [2.0, 0.0, -2.0], "scaled, Z up to Y up");
    // One face id for all six loops: one polygon, repeats dropped.
    let ngon = soup(
        &[0., 0., 0., 1., 0., 0., 1., 1., 0., 0., 1., 0.],
        &[0, 1, 2, 0, 2, 3],
        &[7, 7, 7, 7, 7, 7],
        1.0,
        false,
    )
    .unwrap();
    assert_eq!(ngon.polygons, [vec![0, 1, 2, 3]]);
    assert!(soup(&[0., 0., 0.], &[0, 1, 2], &[], 1.0, false).is_err());

    let undo_before = e.history.undo.len();
    let ids = e
        .put_items(
            "Plasticity",
            vec![
                ItemPut {
                    kind: PutKind::Mesh,
                    name: Some("Base".into()),
                    parent: Some(PutParent::Entry(1)),
                    mesh: Some(quad),
                    material: Some("Plasticity_Mat_3".into()),
                    tags: vec![("PLID".into(), "11".into())],
                    ..Default::default()
                },
                ItemPut {
                    kind: PutKind::Group,
                    name: Some("Parts".into()),
                    visible: Some(false),
                    ..Default::default()
                },
            ],
        )
        .unwrap();
    assert_eq!(e.history.undo.len(), undo_before + 1, "one undo step");
    let base = e.scene.item(ids[0]).unwrap();
    assert_eq!(base.name, "Base");
    assert_eq!(base.parent, Some(ids[1]));
    assert_eq!(base.mesh.faces.len(), 2);
    assert_eq!(base.mesh.faces[0].material, "Plasticity_Mat_3");
    assert!(
        e.scene
            .shader_tree
            .material_for_tag("Plasticity_Mat_3")
            .is_some()
    );
    assert_eq!(base.common.extras.tags[0].value, "11");
    assert!(!e.scene.item(ids[1]).unwrap().visible);

    // Changing an item; a bad entry refuses the whole call.
    let items = e.scene.items.len();
    let err = e
        .put_items(
            "Plasticity",
            vec![
                ItemPut {
                    item: Some(ids[0]),
                    name: Some("Renamed".into()),
                    ..Default::default()
                },
                ItemPut {
                    mesh: Some(MeshData {
                        points: vec![[0.0; 3]],
                        polygons: vec![vec![0, 1, 2]],
                    }),
                    ..Default::default()
                },
            ],
        )
        .unwrap_err();
    assert!(err.starts_with("Entry 1"), "{err}");
    assert_eq!(e.scene.items.len(), items);
    assert_eq!(
        e.scene.item(ids[0]).unwrap().name,
        "Base",
        "nothing changed"
    );
    e.scene.selection.item = Some(ids[0]);
    e.scene.selection.faces = vec![0].into();
    e.put_items(
        "Rename group",
        vec![ItemPut {
            item: Some(ids[1]),
            name: Some("Assembly".into()),
            ..Default::default()
        }],
    )
    .unwrap();
    assert_eq!(&*e.scene.selection.faces, &[0]);
    e.put_items(
        "Plasticity",
        vec![ItemPut {
            item: Some(ids[0]),
            name: Some("Renamed".into()),
            tags: vec![("PLID".into(), String::new())],
            ..Default::default()
        }],
    )
    .unwrap();
    let base = e.scene.item(ids[0]).unwrap();
    assert_eq!(base.name, "Renamed");
    assert!(base.common.extras.tags.is_empty(), "an empty value removes");
    assert_eq!(base.mesh.faces.len(), 2, "no mesh given: kept");
    assert_eq!(e.scene.selection.item, Some(ids[0]));
    assert!(e.scene.selection.faces.is_empty());
}

#[test]
fn put_items_tag_edits_keep_components_and_history() {
    use operandi_core::item_put::ItemPut;
    use operandi_core::persistence::{decode, encode};
    use operandi_core::script_mesh::MeshData;
    use operandi_core::{Editor, HistoryRequest};

    let mut e = Editor::default();
    let triangle = || MeshData {
        points: vec![[0., 0., 0.], [1., 0., 0.], [0., 1., 0.]],
        polygons: vec![vec![0, 1, 2]],
    };
    let tag = |item, value: &str| ItemPut {
        item,
        tags: vec![("TEST".into(), value.into())],
        ..Default::default()
    };
    let ids = e
        .put_items(
            "Create",
            vec![
                ItemPut {
                    mesh: Some(triangle()),
                    ..Default::default()
                },
                tag(None, "old"),
            ],
        )
        .unwrap();
    let selected = Some(ids[0]);
    let other = Some(ids[1]);
    e.scene.selection.item = selected;
    e.scene.selection.vertices = vec![2].into();
    e.scene.selection.edges = vec![(0, 1)].into();
    e.scene.selection.faces = vec![0].into();
    let selection = e.scene.selection.clone();
    let before = e.history.undo.len();
    e.put_items("Tag", vec![tag(selected, "new"), tag(other, "")])
        .unwrap();
    assert_eq!(e.history.undo.len(), before + 1);
    assert_eq!(e.scene.selection, selection);
    let check_tags = |scene: &operandi_core::Scene| {
        assert_eq!(
            scene.item(ids[0]).unwrap().common.extras.tags[0].value,
            "new"
        );
        assert!(scene.item(ids[1]).unwrap().common.extras.tags.is_empty());
    };
    check_tags(&e.scene);
    e.dispatch_history_reported(HistoryRequest::Undo).unwrap();
    assert_eq!(e.scene.selection, selection);
    assert!(e.scene.item(ids[0]).unwrap().common.extras.tags.is_empty());
    assert_eq!(
        e.scene.item(ids[1]).unwrap().common.extras.tags[0].value,
        "old"
    );

    let undone = encode(&e.scene).unwrap();
    assert!(e.put_items("Empty", vec![]).unwrap().is_empty());
    assert!(
        e.put_items(
            "Bad",
            vec![tag(selected, "bad"), tag(Some(u64::MAX), "bad")]
        )
        .is_err()
    );
    assert_eq!(encode(&e.scene).unwrap(), undone);
    assert_eq!(e.scene.selection, selection);
    assert_eq!(e.history.undo.len(), before);
    e.dispatch_history_reported(HistoryRequest::Redo).unwrap();
    assert_eq!(e.scene.selection, selection);
    check_tags(&e.scene);
    check_tags(&decode(&encode(&e.scene).unwrap()).unwrap());

    // Preparing the batch moves the mesh out of the entry. It must
    // still count as a mesh edit even when it also carries a tag.
    e.put_items(
        "Replace",
        vec![ItemPut {
            mesh: Some(triangle()),
            ..tag(selected, "replaced")
        }],
    )
    .unwrap();
    assert!(e.scene.selection.vertices.is_empty());
    assert!(e.scene.selection.edges.is_empty());
    assert!(e.scene.selection.faces.is_empty());
}

#[test]
fn welding_a_cad_mesh_keeps_its_normals_and_finds_its_hard_edges() {
    use operandi_core::script_mesh::{WeldInput, weld};
    // Two CAD faces of a box meeting at the edge x = 1: the floor (z = 0)
    // and a wall (x = 1), each two triangles; the shared edge's points are
    // sent twice, once per face, with each face's normal.
    let positions = [
        0., 0., 0., 1., 0., 0., 1., 1., 0., 0., 1., 0., // floor
        1., 0., 0., 1., 0., 1., 1., 1., 1., 1., 1., 0., // wall
    ];
    let up = [0f32, 0., 1.];
    let side = [1f32, 0., 0.];
    let normals: Vec<f32> = [up, up, up, up, side, side, side, side].concat();
    let indices = [0, 1, 2, 0, 2, 3, 7, 4, 5, 7, 5, 6];
    let groups = [0, 6, 6, 6];
    let w = weld(&WeldInput {
        positions: &positions,
        indices: &indices,
        normals: &normals,
        groups: &groups,
        scale: 1.0,
        ..Default::default()
    })
    .unwrap();
    assert_eq!(w.mesh.points.len(), 6, "the shared edge welds");
    assert_eq!(w.polygon_groups, [0, 0, 1, 1]);
    let (a, b) = (1u32, 2u32);
    assert_eq!(
        w.hard_edges.iter().copied().collect::<Vec<_>>(),
        [(a, b)],
        "only the crease is hard"
    );
    let rows = w.corner_normals.unwrap();
    assert_eq!(rows[0][0], [0.0, 0.0, 1.0]);
    assert_eq!(rows[2][0], [1.0, 0.0, 0.0]);
    // Without normals the angle between CAD faces finds the same edge;
    // past 90 degrees it isn't hard.
    let by_angle = |angle| {
        weld(&WeldInput {
            positions: &positions,
            indices: &indices,
            groups: &groups,
            hard_angle: Some(angle),
            scale: 1.0,
            ..Default::default()
        })
        .unwrap()
        .hard_edges
        .len()
    };
    assert_eq!(by_angle(25.0), 1);
    assert_eq!(by_angle(95.0), 0);

    // Written by put_items: the normal map and the HardEdges set.
    let mut e = operandi_core::Editor::default();
    let ids = e
        .put_items(
            "Plasticity",
            vec![operandi_core::item_put::ItemPut {
                mesh: Some(w.mesh),
                normals: Some(rows),
                hard_edges: Some(w.hard_edges),
                ..Default::default()
            }],
        )
        .unwrap();
    let mesh = &e.scene.item(ids[0]).unwrap().mesh;
    assert_eq!(
        operandi_core::vertex_normals::shown_map_name(mesh),
        Some(operandi_core::vertex_normals::DEFAULT_MAP)
    );
    assert_eq!(operandi_core::vertex_normals::hard_edges(mesh).len(), 1);
}

/// Copies of one part (turned, moved, scaled, mirrored) come in as Mesh
/// Instances of the first, each where its own points were.
#[test]
fn copies_of_a_part_become_instances_placed_like_the_copies() {
    use glam::{DMat3, DQuat, DVec3};
    use operandi_core::item_put::{ItemPut, find_instances};
    use operandi_core::script_mesh::MeshData;
    // An uneven wedge, so no turn maps it onto itself.
    let base: Vec<DVec3> = [
        [0., 0., 0.],
        [2., 0., 0.],
        [0., 1., 0.],
        [0., 0., 3.],
        [0.5, 0.2, 0.1],
    ]
    .iter()
    .map(|p| DVec3::from_array(*p))
    .collect();
    let polygons = vec![vec![0, 2, 1], vec![0, 1, 3], vec![0, 3, 2], vec![1, 2, 3]];
    let put = |m: DMat3, t: DVec3, centre: Option<DVec3>| {
        let world: Vec<DVec3> = base.iter().map(|p| m * *p + t).collect();
        let c = centre.unwrap_or(DVec3::ZERO);
        ItemPut {
            mesh: Some(MeshData {
                points: world.iter().map(|p| (*p - c).to_array()).collect(),
                polygons: polygons.clone(),
            }),
            position: centre.map(|c| c.to_array()),
            ..Default::default()
        }
    };
    let turn = DMat3::from_quat(DQuat::from_euler(glam::EulerRot::XYZ, 0.3, -1.1, 2.0));
    let mirror = DMat3::from_diagonal(DVec3::new(-1., 1., 1.));
    let copies = [
        (
            DMat3::IDENTITY,
            DVec3::ZERO,
            Some(DVec3::new(0.5, 0.25, 0.75)),
        ),
        (DMat3::IDENTITY, DVec3::new(5., 0., 0.), None),
        (turn, DVec3::new(0., 4., -2.), None),
        (turn * 2.5, DVec3::new(1., 1., 1.), None),
        (turn * mirror, DVec3::new(-3., 0., 0.), None),
    ];
    let mut puts: Vec<ItemPut> = copies.iter().map(|(m, t, c)| put(*m, *t, *c)).collect();
    // A different part with the same polygons stays its own mesh.
    let mut other = put(
        DMat3::from_diagonal(DVec3::new(1., 2., 1.)),
        DVec3::ZERO,
        None,
    );
    other.name = Some("Stretched".into());
    puts.push(other);
    let want: Vec<Vec<DVec3>> = copies
        .iter()
        .map(|(m, t, _)| base.iter().map(|p| *m * *p + *t).collect())
        .collect();
    assert_eq!(find_instances(&mut puts), 4);
    assert!(puts[5].instance_of.is_none() && puts[5].mesh.is_some());
    let mut e = operandi_core::Editor::default();
    let ids = e.put_items("Copies", puts).unwrap();
    let source = e.scene.item(ids[0]).unwrap().clone();
    for (k, id) in ids.iter().enumerate().take(5).skip(1) {
        let item = e.scene.item(*id).unwrap();
        assert_eq!(item.instance_of, Some(ids[0]), "copy {k}");
        let world = e.scene.world_matrix(*id).unwrap();
        for (p, w) in source.mesh.vertices.iter().zip(&want[k]) {
            let got = world.transform_point3(*p);
            assert!((got - *w).length() < 1e-6, "copy {k}: {got} for {w}");
        }
    }
}

/// A CAD mesh's faces, kept as polygon groups in an item tag: select whole
/// faces, their borders, Part tags and selection sets.
#[test]
fn polygon_groups_select_whole_cad_faces_and_their_borders() {
    use operandi_core::command_line::run_line;
    use operandi_core::item_put::ItemPut;
    use operandi_core::script_mesh::MeshData;
    let run =
        |e: &mut operandi_core::Editor, line: &str| run_line(e, line).expect("a headless command");
    // A cube: two CAD faces, the bottom (polygon 0) and the rest.
    let points = vec![
        [0., 0., 0.],
        [1., 0., 0.],
        [1., 1., 0.],
        [0., 1., 0.],
        [0., 0., 1.],
        [1., 0., 1.],
        [1., 1., 1.],
        [0., 1., 1.],
    ];
    let polygons = vec![
        vec![0, 3, 2, 1],
        vec![4, 5, 6, 7],
        vec![0, 1, 5, 4],
        vec![1, 2, 6, 5],
        vec![2, 3, 7, 6],
        vec![3, 0, 4, 7],
    ];
    let groups = [3, 8, 8, 8, 8, 8];
    let mut e = operandi_core::Editor::default();
    let ids = e
        .put_items(
            "Cube",
            vec![ItemPut {
                mesh: Some(MeshData { points, polygons }),
                tags: vec![(
                    "PLFG".into(),
                    operandi_core::polygon_groups::encode(&groups),
                )],
                ..Default::default()
            }],
        )
        .unwrap();
    let cube = ids[0];
    e.scene.selection.item = Some(cube);
    // Nothing selected: nothing to grow.
    assert!(run(&mut e, "operandi.groups.select tag:PLFG").is_err());
    e.scene.selection.faces = vec![3].into();
    run(&mut e, "operandi.groups.select tag:PLFG").unwrap();
    assert_eq!(e.scene.selection.faces, [1, 2, 3, 4, 5]);
    run(&mut e, "operandi.groups.borders tag:PLFG").unwrap();
    let mut borders = e.scene.selection.edges.clone();
    borders.sort();
    assert_eq!(
        borders,
        [(0, 1), (0, 3), (1, 2), (2, 3)],
        "the bottom's rim"
    );
    run(&mut e, "operandi.groups.parts tag:PLFG").unwrap();
    let parts: Vec<_> = e
        .scene
        .item(cube)
        .unwrap()
        .mesh
        .faces
        .iter()
        .map(|f| f.part.clone())
        .collect();
    assert_eq!(parts[0].as_deref(), Some("Face 3"));
    assert_eq!(parts[5].as_deref(), Some("Face 8"));
    run(&mut e, "operandi.groups.sets tag:PLFG prefix:CAD").unwrap();
    let sets = &e.scene.item(cube).unwrap().mesh.attributes.polygon_sets;
    assert_eq!(sets["CAD3"].len(), 1);
    assert_eq!(sets["CAD8"].len(), 5);
    // Undo takes the sets away again.
    e.dispatch(operandi_core::Command::Undo).unwrap();
    assert!(
        e.scene
            .item(cube)
            .unwrap()
            .mesh
            .attributes
            .polygon_sets
            .is_empty()
    );
    // A mesh that changed since is refused.
    e.scene.item_mut(cube).unwrap().common.extras.tags[0].value = "3:1".into();
    let refused = run(&mut e, "operandi.groups.select tag:PLFG").unwrap_err();
    assert!(refused.contains("has changed"), "{refused}");
    assert!(run(&mut e, "operandi.groups.select tag:NOPE").is_err());
}

/// With fillets, a face selection takes the small bent faces between it
/// and its neighbours, but not the neighbours.
#[test]
fn polygon_groups_select_faces_with_their_fillets() {
    use operandi_core::command_line::run_line;
    use operandi_core::item_put::ItemPut;
    use operandi_core::script_mesh::MeshData;
    // A wide floor, a two-strip fillet, a wall.
    let points = vec![
        [-20., 0., 0.],
        [10., 0., 0.],
        [10., 10., 0.],
        [-20., 10., 0.],
        [10.3, 0., 0.05],
        [10.3, 10., 0.05],
        [10.5, 0., 0.3],
        [10.5, 10., 0.3],
        [10.5, 0., 20.],
        [10.5, 10., 20.],
    ];
    let polygons = vec![
        vec![0, 1, 2, 3],
        vec![1, 4, 5, 2],
        vec![4, 6, 7, 5],
        vec![6, 8, 9, 7],
    ];
    let mut e = operandi_core::Editor::default();
    let ids = e
        .put_items(
            "Fillet",
            vec![ItemPut {
                mesh: Some(MeshData { points, polygons }),
                tags: vec![(
                    "PLFG".into(),
                    operandi_core::polygon_groups::encode(&[0, 1, 1, 2]),
                )],
                ..Default::default()
            }],
        )
        .unwrap();
    e.scene.selection.item = Some(ids[0]);
    e.scene.selection.faces = vec![0].into();
    run_line(&mut e, "operandi.groups.select tag:PLFG")
        .unwrap()
        .unwrap();
    assert_eq!(e.scene.selection.faces, [0], "the floor alone");
    run_line(&mut e, "operandi.groups.select tag:PLFG fillets:true")
        .unwrap()
        .unwrap();
    assert_eq!(
        e.scene.selection.faces,
        [0, 1, 2],
        "the floor and its fillet"
    );
    // A stricter bend leaves the fillet out.
    e.scene.selection.faces = vec![0].into();
    run_line(
        &mut e,
        "operandi.groups.select tag:PLFG fillets:true angle:60",
    )
    .unwrap()
    .unwrap();
    assert_eq!(e.scene.selection.faces, [0]);
}

#[test]
fn polygon_group_borders_can_keep_only_the_sharp_ones() {
    use operandi_core::command_line::run_line;
    use operandi_core::item_put::ItemPut;
    use operandi_core::script_mesh::MeshData;
    // A flat strip of three quads, the last bent up 90°: groups 0 | 1 | 2.
    // 0 and 1 meet flat (a seam angle drops that border), 1 and 2 at 90°.
    let points = vec![
        [0., 0., 0.],
        [0., 0., 1.],
        [1., 0., 0.],
        [1., 0., 1.],
        [2., 0., 0.],
        [2., 0., 1.],
        [2., 1., 0.],
        [2., 1., 1.],
    ];
    let polygons = vec![vec![0, 1, 3, 2], vec![2, 3, 5, 4], vec![4, 5, 7, 6]];
    let mut e = operandi_core::Editor::default();
    let ids = e
        .put_items(
            "Strip",
            vec![ItemPut {
                mesh: Some(MeshData { points, polygons }),
                tags: vec![(
                    "PLFG".into(),
                    operandi_core::polygon_groups::encode(&[0, 1, 2]),
                )],
                ..Default::default()
            }],
        )
        .unwrap();
    e.scene.selection.item = Some(ids[0]);
    run_line(&mut e, "operandi.groups.borders tag:PLFG")
        .unwrap()
        .unwrap();
    assert_eq!(e.scene.selection.edges, vec![(2, 3), (4, 5)]);
    run_line(&mut e, "operandi.groups.borders tag:PLFG angle:45")
        .unwrap()
        .unwrap();
    assert_eq!(e.scene.selection.edges, vec![(4, 5)]);
    // Past every bend: nothing to select, and the selection stays.
    assert!(
        run_line(&mut e, "operandi.groups.borders tag:PLFG angle:120")
            .unwrap()
            .is_err()
    );
    assert_eq!(e.scene.selection.edges, vec![(4, 5)]);
}
