//! A private test child reads one inherited pipe from a local QA peer.
//! Only cumulative callback counts enter this process. The peer deals
//! with transport, authentication and retries. Never open an endpoint in
//! the product, decode commands, or use application scenes in this test.
use super::*;
use std::io::{Read, Write};
use std::sync::mpsc::{Receiver, sync_channel};
use std::thread;
use std::time::{Duration, Instant};

type Frame = [u8; 9];

#[derive(Default)]
struct Observation {
    packets: u32,
    callbacks: u32,
    hints: u32,
}

impl Observation {
    fn accept(&mut self, session: &mut Session, frame: Frame) -> Option<&'static str> {
        let serial = u32::from_be_bytes(frame[1..5].try_into().unwrap());
        let count = u32::from_be_bytes(frame[5..].try_into().unwrap());
        if !matches!(frame[0], b'N' | b'E' | b'X')
            || serial != self.packets + 1
            || serial > 4096
            || !(self.callbacks..=100_000).contains(&count)
        {
            return Some("invalid");
        }
        if count > self.callbacks {
            let Some(scope) = session.scope() else {
                return Some("closed");
            };
            let delivery = session.notify(Notice {
                scope: &scope,
                side: Layout,
                sequence: count.into(),
                channel: None,
                receipt: None,
            });
            let expected = if self.hints == 0 {
                Delivery::Queued
            } else {
                Delivery::Coalesced
            };
            assert_eq!(delivery, expected);
            self.hints += 1;
            self.callbacks = count;
        }
        self.packets = serial;
        match frame[0] {
            b'E' if self.hints == 0 => Some("silent"),
            b'E' => Some("finished"),
            b'X' => Some("cancelled"),
            _ => None,
        }
    }

    fn listen(&mut self, session: &mut Session, input: Receiver<Frame>) -> &'static str {
        let start = Instant::now();
        let mut limit = Duration::from_secs(100);
        while let Ok(frame) = input.recv_timeout(limit) {
            if start.elapsed() > Duration::from_secs(190) {
                break;
            }
            if let Some(end) = self.accept(session, frame) {
                return end;
            }
            limit = Duration::from_secs(5);
        }
        "disconnected"
    }
}

fn pipe() -> Receiver<Frame> {
    let (write, read) = sync_channel(1);
    thread::spawn(move || {
        let mut input = std::io::stdin().lock();
        let mut frame = [0; 9];
        while input.read_exact(&mut frame).is_ok() {
            if write.send(frame).is_err() || frame[0] != b'N' {
                break;
            }
        }
    });
    read
}

#[test]
#[ignore = "Private generated Layout QA only. Needs an authenticated peer on inherited stdin"]
fn layout_read_only_qa() {
    check_opt_in();
    let (dir, e) = linked();
    observe(&e);
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
}

fn check_opt_in() {
    assert_eq!(
        std::env::var("OPERANDI_LW_OBSERVE_QA").as_deref(),
        Ok("generated-watch100-v2")
    );
}

#[test]
#[ignore = "Private generated WatchBox pair and an authenticated peer on inherited stdin"]
fn layout_read_only_pair_qa() {
    check_opt_in();
    assert_eq!(
        std::env::var("OPERANDI_LW_PAIR_QA").as_deref(),
        Ok("generated-watchbox-v1")
    );
    // Only the fixed generated box and its grid are permitted. Recover
    // the original null line before checking the grid so the digest is
    // independent of the checkout path embedded in the generated shot.
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("development/phase9-pair/fixture");
    let object = dir.join("WatchBox.lwo");
    let shot = dir.join("WatchBox.lws");
    assert!(!dir.is_symlink() && !object.is_symlink() && !shot.is_symlink());
    let raw = operandi_files::read_whole(&object, 4096).unwrap();
    let scene = operandi_files::read_whole(&shot, 96 * 1024).unwrap();
    assert_eq!(
        digest(&raw),
        "e26d5016ae1b37609d81b8aad76a6ae256ad8a48d6110652c5003b8c2e8848db"
    );
    let name = object.to_str().unwrap().replace('\\', "/");
    let expected = format!("LoadObjectLayer 1 10000000 {name}\r\n");
    let grid = std::str::from_utf8(&scene).unwrap().replacen(
        &expected,
        "AddNullObject 10000000 SyncWatch000\r\n",
        1,
    );
    assert_eq!(
        digest(grid.as_bytes()),
        "75aea89d2b6e0452c09b43d5cd7350f23921ab81013a94f69ac60f1d586154d4"
    );
    let mut e = Editor::default();
    e.lwo_link("import", &object, Some(&shot), "geometry", false)
        .unwrap();
    let id = e.scene.items.iter().find(|i| i.is_mesh()).unwrap().id;
    e.scene.select_item(Some(id));
    let link = Link::selected(&e.scene).unwrap();
    assert_eq!(link.ids, [id]);
    assert_eq!(link.targets, ["10000000:1"]);
    assert_eq!(link.remote, lw_object::inspect(&raw).unwrap());
    observe(&e);
    assert_eq!(fs::read(&shot).unwrap(), scene);
    assert_eq!(fs::read(&object).unwrap(), raw);
}

fn observe(e: &Editor) {
    let before = e.scene.clone();
    let history = e.history_mark();
    let object = Link::selected(&e.scene).unwrap().object;
    let bytes = fs::read(&object).unwrap();
    let (mut session, initial) = Session::open(e, Owners::new()).unwrap();
    let scope = session.scope().unwrap();
    println!(
        "LW9-OPEN {} {} {}",
        scope.session, scope.link, scope.revision
    );
    std::io::stdout().flush().unwrap();
    let mut observation = Observation::default();
    let reason = observation.listen(&mut session, pipe());
    assert_eq!(initial.is_current(), observation.hints == 0);
    if reason == "finished" {
        let job = session.begin_review(e).unwrap();
        let review = thread::spawn(move || job.run()).join().unwrap().unwrap();
        assert!(review.is_current());
        assert!(
            Channel::ALL
                .into_iter()
                .all(|c| review.change(c) == Change::Clean)
        );
    }
    session.disconnect();
    assert!(!initial.is_current());
    assert!(session.scope().is_none());
    let fresh = session.reconnect(e).unwrap();
    assert_ne!(session.scope().unwrap().session, scope.session);
    assert_eq!(
        session.notify(Notice {
            scope: &scope,
            side: Layout,
            sequence: 1,
            channel: None,
            receipt: None,
        }),
        Delivery::WrongSession
    );
    assert!(fresh.is_current());
    session.disconnect();
    assert!(!fresh.is_current());
    assert_eq!(e.scene, before);
    assert_eq!(e.history_mark(), history);
    assert_eq!(fs::read(&object).unwrap(), bytes);
    println!(
        "LW9-CLOSED {reason} {} {} {}",
        observation.packets, observation.callbacks, observation.hints
    );
}

fn frame(kind: u8, serial: u32, count: u32) -> Frame {
    let mut data = [kind; 9];
    data[1..5].copy_from_slice(&serial.to_be_bytes());
    data[5..].copy_from_slice(&count.to_be_bytes());
    data
}

#[test]
fn read_only_observations_coalesce_and_reject_malformed_input() {
    let (_dir, e) = linked();
    let (mut session, initial) = Session::open(&e, Owners::new()).unwrap();
    let mut state = Observation::default();
    assert_eq!(state.accept(&mut session, frame(b'N', 1, 0)), None);
    assert!(initial.is_current());
    assert_eq!(state.accept(&mut session, frame(b'N', 2, 75)), None);
    assert!(!initial.is_current());
    for input in [
        frame(b'?', 3, 76),
        frame(b'N', 2, 78),
        frame(b'N', 4, 80),
        frame(b'N', 3, 74),
        frame(b'N', 3, 100_001),
    ] {
        assert_eq!(state.accept(&mut session, input), Some("invalid"));
    }
    assert_eq!(state.accept(&mut session, frame(b'N', 3, 75)), None);
    assert_eq!(
        state.accept(&mut session, frame(b'E', 4, 39_206)),
        Some("finished")
    );
    assert_eq!(state.hints, 2);
    assert_eq!(state.callbacks, 39_206);
    assert!(session.needs_review());
}

#[test]
fn cancelling_and_losing_the_peer_cannot_publish_or_accept_late_input() {
    let (dir, e) = linked();
    let before = e.scene.clone();
    let (mut session, review) = Session::open(&e, Owners::new()).unwrap();
    let mut state = Observation::default();
    let (tx, rx) = sync_channel(1);
    tx.send(frame(b'X', 1, 2)).unwrap();
    assert_eq!(state.listen(&mut session, rx), "cancelled");
    assert!(!review.is_current());
    drop(tx);
    let (tx, rx) = sync_channel(1);
    drop(tx);
    assert_eq!(state.listen(&mut session, rx), "disconnected");
    session.disconnect();
    assert_eq!(
        state.accept(&mut session, frame(b'N', 2, 3)),
        Some("closed")
    );
    assert_eq!(e.scene, before);
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
}
