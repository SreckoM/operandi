//! Generated, offline QA for the integrated LightWave Link candidate.
#[path = "fixture.rs"]
mod fixture;
#[path = "package.rs"]
mod package;
#[path = "recovery.rs"]
mod recovery;

use fixture::{CHANNELS, LAYERS, Pair};
use operandi_core::interchange::lw_link::sync::{Change, Channel, Choice, Session, Side};
use operandi_core::{Command, Editor, Scene, interchange, persistence};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

struct Workspace {
    path: PathBuf,
    _temporary: Option<tempfile::TempDir>,
}

impl Workspace {
    fn new(name: &str) -> Self {
        if let Some(parent) = std::env::var_os("OPERANDI_PHASE10_OUTPUT") {
            let path = PathBuf::from(parent).join(name);
            assert!(path.is_absolute());
            fs::create_dir(&path).expect("use a fresh evidence directory");
            Self {
                path,
                _temporary: None,
            }
        } else {
            let temporary = tempfile::tempdir().unwrap();
            Self {
                path: temporary.path().to_owned(),
                _temporary: Some(temporary),
            }
        }
    }
}

fn check_clean(editor: &mut Editor) {
    let before = editor.scene.clone();
    let mark = editor.history_mark();
    let report = editor
        .lwo_link("status", Path::new(""), None, CHANNELS, false)
        .unwrap();
    assert!(report.contains("up to date"), "{report}");
    for action in ["send", "receive"] {
        let report = editor
            .lwo_link(action, Path::new(""), None, CHANNELS, false)
            .unwrap();
        assert!(report.starts_with("No changes."), "{report}");
    }
    assert_eq!(editor.scene, before);
    assert_eq!(editor.history_mark(), mark);
}

fn file_count(dir: &Path) -> usize {
    fs::read_dir(dir).unwrap().count()
}

fn open(editor: &mut Editor, path: &Path) {
    *editor = Editor {
        scene: persistence::load(path).unwrap(),
        ..Editor::default()
    };
}

fn choose_channels(editor: &mut Editor, expected: &mut Scene, step: u32) -> Scene {
    let mut remote = expected.clone();
    for channel in Channel::ALL {
        fixture::edit(expected, channel, step);
        match fixture::direction(channel, step) {
            Side::Operandi => fixture::edit(&mut editor.scene, channel, step),
            Side::Layout => fixture::edit(&mut remote, channel, step),
        }
    }
    remote
}

fn roundtrip(
    editor: &mut Editor,
    expected: &mut Scene,
    old: &Pair,
    step: u32,
) -> (Pair, [Duration; 6]) {
    let dir = old.object.parent().unwrap();
    let old_bytes = old.read();
    let remote = choose_channels(editor, expected, step);
    let checkpoint = old.checkpoint(step);
    checkpoint.stage(&remote);
    let checkpoint_bytes = checkpoint.read();

    let started = Instant::now();
    editor
        .lwo_link(
            "checkpoint",
            &checkpoint.object,
            Some(&checkpoint.shot),
            CHANNELS,
            false,
        )
        .unwrap();
    let checkpoint_time = started.elapsed();
    let before = editor.scene.clone();
    let mark = editor.history_mark();
    let files = file_count(dir);

    let started = Instant::now();
    let (mut session, review) = Session::open(editor, Default::default()).unwrap();
    let scan_time = started.elapsed();
    for channel in Channel::ALL {
        assert_eq!(
            review.change(channel),
            Change::Edited(fixture::direction(channel, step)),
            "{channel:?} step {step}"
        );
    }
    let revision = session.revision();
    let choices = Channel::ALL.map(|channel| (channel, Choice::Transfer));
    let started = Instant::now();
    let prepared = session.prepare(review, &choices).unwrap();
    let prepare_time = started.elapsed();
    let (object, shot) = prepared.destinations();
    let pair = Pair {
        object: object.to_owned(),
        shot: shot.unwrap().to_owned(),
    };
    assert!(!pair.object.exists() && !pair.shot.exists());
    assert_eq!(file_count(dir), files);

    let started = Instant::now();
    let receipt = session.commit(editor, prepared).unwrap();
    let commit_time = started.elapsed();
    assert_eq!(receipt.revision, revision + 2);
    assert_eq!(editor.steps_since(mark), 1);
    assert_eq!(
        receipt.sources,
        Channel::ALL
            .map(|channel| (channel, fixture::direction(channel, step)))
            .into()
    );
    assert!(receipt.deferred.is_empty());
    assert_eq!(file_count(dir), files + 2);
    assert_eq!(old.read(), old_bytes);
    assert_eq!(checkpoint.read(), checkpoint_bytes);
    assert_eq!(
        fs::read_to_string(&pair.shot).unwrap(),
        pair.shot_text(true)
    );

    fixture::compare(&editor.scene, expected);
    let started = Instant::now();
    let loaded = interchange::import(&pair.object).unwrap().scene;
    let import_time = started.elapsed();
    fixture::compare(&loaded, expected);
    let after = editor.scene.clone();
    if step == 1 {
        editor.dispatch(Command::Undo).unwrap();
        assert_eq!(editor.scene, before);
        assert!(pair.object.is_file() && pair.shot.is_file());
        editor.dispatch(Command::Redo).unwrap();
        assert_eq!(editor.scene, after);
    }
    check_clean(editor);
    assert_eq!(file_count(dir), files + 2);
    let path = dir.join(format!("Operandi-{step}.opscene"));
    let started = Instant::now();
    persistence::save(&path, &editor.scene).unwrap();
    open(editor, &path);
    let reopen_time = started.elapsed();
    fixture::compare(&editor.scene, expected);
    check_clean(editor);
    (
        pair,
        [
            checkpoint_time,
            scan_time,
            prepare_time,
            commit_time,
            import_time,
            reopen_time,
        ],
    )
}

fn run_scene(dir: &Path, side: usize, rounds: u32) -> Vec<[Duration; 6]> {
    let (mut expected, mut editor, mut pair, untouched) = fixture::start(dir, side);
    let saved = pair.clone();
    let original = saved.read();
    let external = fs::read(dir.join("Neighbor.lwo")).unwrap();
    let native_only = editor.scene.item(untouched).unwrap().clone();
    let ids = LAYERS.map(|name| fixture::named(&editor.scene, name).id);
    let materials = fixture::SURFACES.map(|tag| editor.scene.shader_tree.material_for_tag(tag));
    assert!(materials.iter().all(Option::is_some));
    let mut samples = Vec::new();
    check_clean(&mut editor);
    for step in 1..=rounds {
        let (next, elapsed) = roundtrip(&mut editor, &mut expected, &pair, step);
        pair = next;
        samples.push(elapsed);
        assert_eq!(
            ids,
            LAYERS.map(|name| fixture::named(&editor.scene, name).id)
        );
        assert_eq!(editor.scene.item(untouched).unwrap(), &native_only);
        assert_eq!(
            materials,
            fixture::SURFACES.map(|tag| editor.scene.shader_tree.material_for_tag(tag))
        );
        assert_eq!(saved.read(), original);
        assert_eq!(fs::read(dir.join("Neighbor.lwo")).unwrap(), external);
    }
    editor.scene.item_mut(ids[0]).unwrap().name = "Renamed after rounds".into();
    let renamed = dir.join("Renamed.opscene");
    persistence::save(&renamed, &editor.scene).unwrap();
    open(&mut editor, &renamed);
    check_clean(&mut editor);
    editor.dispatch(Command::DuplicateItem).unwrap();
    assert_ne!(editor.scene.selection.item, Some(ids[0]));
    assert!(
        editor
            .lwo_link("status", Path::new(""), None, CHANNELS, false)
            .is_err()
    );
    editor.scene.select_item(Some(ids[0]));
    assert!(
        editor
            .lwo_link("status", Path::new(""), None, CHANNELS, false)
            .unwrap()
            .contains("up to date")
    );
    samples
}

#[test]
fn repeated_all_channel_roundtrips() {
    let work = Workspace::new("repeated");
    run_scene(&work.path, 4, 4);
}

fn report_samples(side: usize, samples: &[[Duration; 6]]) {
    let names = [
        "checkpoint",
        "review",
        "prepare",
        "commit",
        "lwo_import",
        "native_save_reopen",
    ];
    for (column, name) in names.into_iter().enumerate() {
        let mut ms: Vec<_> = samples
            .iter()
            .map(|row| row[column].as_secs_f64() * 1000.)
            .collect();
        println!("samples grid={side} operation={name} ms={ms:?}");
        ms.sort_by(f64::total_cmp);
        let count = ms.len();
        let median = (ms[(count - 1) / 2] + ms[count / 2]) / 2.;
        let p95 = ms[(95 * count).div_ceil(100) - 1];
        println!(
            "summary grid={side} points={} faces={} n={count} operation={name} median_ms={median:.3} p95_ms={p95:.3}",
            (side + 1).pow(2) + 9,
            side * side + 4
        );
    }
}

#[test]
#[ignore = "opt-in serial Windows QA timing"]
fn benchmark_generated_roundtrips() {
    for side in [4, 128] {
        let work = Workspace::new(&format!("benchmark-{side}"));
        let samples = run_scene(&work.path, side, 13);
        report_samples(side, &samples[1..]);
    }
}
