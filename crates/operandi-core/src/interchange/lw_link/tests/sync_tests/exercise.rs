//! Test-only review while a read-only observer is attached. The watched
//! editor and pair never move. Only new files in this run's directory
//! may be edited. Observation counts have no approval authority.
use super::super::super::sync::{Job, Prepared, Receipt, Review, Scope, Side};
use super::*;
use serde_json::{Value, json};
use std::io::{Read, Write};
use std::sync::mpsc::sync_channel;
use std::thread;
use std::time::{Duration, Instant};

mod branch;
mod cases;
use branch::Branch;

type Frame = [u8; 9];

fn run<T: Send + 'static>(job: Job<T>) -> T {
    thread::spawn(move || job.run()).join().unwrap().unwrap()
}

fn fresh(path: &Path, bytes: Vec<u8>) {
    let mut batch = disk::Batch::default();
    batch.add(path.to_owned(), bytes).unwrap();
    batch.publish().unwrap();
}

fn report(dir: &Path, name: &str, info: Value) {
    fresh(
        &dir.join(format!("{name}.json")),
        serde_json::to_vec_pretty(&info).unwrap(),
    );
}

fn clean(review: &Review) {
    assert!(review.is_current());
    assert!(
        Channel::ALL
            .into_iter()
            .all(|c| review.change(c) == Change::Clean)
    );
}

/// Guard all original bytes, even opaque changes outside fingerprints.
struct Pair {
    object: PathBuf,
    shot: PathBuf,
    raw: Vec<u8>,
    scene: Vec<u8>,
}

impl Pair {
    fn read(object: PathBuf, shot: PathBuf) -> Self {
        assert!(!object.is_symlink() && !shot.is_symlink());
        Self {
            raw: operandi_files::read_whole(&object, 4096).unwrap(),
            scene: operandi_files::read_whole(&shot, 96 * 1024).unwrap(),
            object,
            shot,
        }
    }

    fn unchanged(&self) -> bool {
        !self.object.is_symlink()
            && !self.shot.is_symlink()
            && operandi_files::read_whole(&self.object, 4096).is_ok_and(|b| b == self.raw)
            && operandi_files::read_whole(&self.shot, 96 * 1024).is_ok_and(|b| b == self.scene)
    }

    fn copy_to(&self, dir: &Path, stem: &str, raw: Vec<u8>) -> Self {
        assert!(self.unchanged());
        let object = dir.join(format!("{stem}.lwo"));
        let shot = dir.join(format!("{stem}.lws"));
        let scene = lw_stage::stage(
            &self.scene,
            &self.object,
            &object,
            self.shot.parent().unwrap(),
        )
        .unwrap();
        let mut batch = disk::Batch::default();
        batch.add(object.clone(), raw).unwrap();
        batch.add(shot.clone(), scene).unwrap();
        batch.publish().unwrap();
        Self::read(object, shot)
    }
}

struct Exercise {
    source: Editor,
    original: Pair,
    observer: Session,
    scope: Scope,
    dir: PathBuf,
    branch: Option<Branch>,
    packets: u32,
    callbacks: u32,
    hints: u32,
}

impl Exercise {
    fn open(original: Pair, runs: &Path) -> Self {
        assert!(runs.is_dir() && !runs.is_symlink());
        let mut source = Editor::default();
        source
            .lwo_link(
                "import",
                &original.object,
                Some(&original.shot),
                "geometry",
                false,
            )
            .unwrap();
        let id = source.scene.items.iter().find(|i| i.is_mesh()).unwrap().id;
        source.scene.select_item(Some(id));
        let link = Link::selected(&source.scene).unwrap();
        assert_eq!(link.ids, [id]);
        assert_eq!(link.targets, ["10000000:1"]);
        let (observer, job) = Session::begin_open(&source, Owners::new()).unwrap();
        clean(&run(job));
        let scope = observer.scope().unwrap();
        let dir = runs.join(&scope.session);
        fs::create_dir(&dir).unwrap();
        Self {
            source,
            original,
            observer,
            scope,
            dir,
            branch: None,
            packets: 0,
            callbacks: 0,
            hints: 0,
        }
    }

    fn input(&mut self, frame: Frame) -> Option<&'static str> {
        let serial = u32::from_be_bytes(frame[1..5].try_into().unwrap());
        let count = u32::from_be_bytes(frame[5..].try_into().unwrap());
        if !matches!(frame[0], b'N' | b'E' | b'X')
            || serial != self.packets + 1
            || serial > 4096
            || !(self.callbacks..=100_000).contains(&count)
        {
            return Some("invalid");
        }
        self.packets = serial;
        let changed = count != self.callbacks;
        if changed {
            let outcome = self.observer.notify(Notice {
                scope: &self.scope,
                side: Layout,
                sequence: count.into(),
                channel: None,
                receipt: None,
            });
            assert!(matches!(outcome, Delivery::Queued | Delivery::Coalesced));
            if let Some(branch) = &mut self.branch {
                branch.invalidate();
            }
            self.callbacks = count;
            self.hints += 1;
        }
        match frame[0] {
            b'X' => Some("cancelled"),
            b'E' if count == 0 => Some("silent"),
            b'E' => Some("finished"),
            // A changed sample only invalidates. Require a later idle
            // observation before offering, preparing or committing.
            _ if !changed && count != 0 => self.idle(),
            _ => None,
        }
    }

    fn idle(&mut self) -> Option<&'static str> {
        if !self.original.unchanged() {
            return Some("source_changed");
        }
        if self.observer.needs_review() {
            clean(&run(self.observer.begin_review(&self.source).unwrap()));
        }
        let branch = self
            .branch
            .get_or_insert_with(|| Branch::new(&self.source, &self.original, self.dir.clone()));
        branch.advance(self.packets, self.callbacks);
        None
    }

    fn finish(mut self, reason: &str) {
        let unchanged = self.original.unchanged();
        let result = self.branch.as_mut().map_or("no_review", |branch| {
            branch.close(reason == "finished" && unchanged)
        });
        self.observer.disconnect();
        assert!(self.observer.scope().is_none());
        if unchanged {
            clean(&self.observer.reconnect(&self.source).unwrap());
            assert_ne!(self.scope, self.observer.scope().unwrap());
            self.observer.disconnect();
        }
        report(
            &self.dir,
            "closed",
            json!({
                "reason": reason, "result": result, "source_unchanged": unchanged,
                "packets": self.packets, "callbacks": self.callbacks, "hints": self.hints,
                "offers": self.branch.as_ref().map_or(0, |b| b.offers),
            }),
        );
        println!(
            "LW9-CLOSED {reason} {} {} {}",
            self.packets, self.callbacks, self.hints
        );
    }
}

fn receive(test: &mut Exercise) -> &'static str {
    let (tx, rx) = sync_channel(1);
    thread::spawn(move || {
        let mut bytes = [0; 9];
        let mut stdin = std::io::stdin().lock();
        while stdin.read_exact(&mut bytes).is_ok() {
            if tx.send(bytes).is_err() || bytes[0] != b'N' {
                break;
            }
        }
    });
    let start = Instant::now();
    let mut limit = Duration::from_secs(100);
    while let Ok(frame) = rx.recv_timeout(limit) {
        if start.elapsed() > Duration::from_secs(190) {
            break;
        }
        if let Some(reason) = test.input(frame) {
            return reason;
        }
        limit = Duration::from_secs(5);
    }
    "disconnected"
}

#[test]
#[ignore = "Private generated WatchBox, authenticated observer and local one-use review"]
fn layout_reviewed_copy_qa() {
    assert_eq!(
        std::env::var("OPERANDI_LW_REVIEW_QA").as_deref(),
        Ok("watchbox-generated-copies-v1")
    );
    let dev = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("development");
    let dir = dev.join("phase9-pair/fixture");
    assert!(!dir.is_symlink());
    let original = Pair::read(dir.join("WatchBox.lwo"), dir.join("WatchBox.lws"));
    assert_eq!(
        digest(&original.raw),
        "e26d5016ae1b37609d81b8aad76a6ae256ad8a48d6110652c5003b8c2e8848db"
    );
    assert_eq!(
        digest(&original.scene),
        "c037b8437d580e7ac9d253acac965058afa31216d2e65f7e1aa173c7c37778ed"
    );
    let mut test = Exercise::open(original, &dev.join("phase9-review/runs"));
    let scope = &test.scope;
    println!(
        "LW9-OPEN {} {} {}",
        scope.session, scope.link, scope.revision
    );
    std::io::stdout().flush().unwrap();
    let reason = receive(&mut test);
    test.finish(reason);
}
