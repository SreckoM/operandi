//! Exercise the observer and the same one-use decisions without a host.
use super::*;

fn begin() -> (tempfile::TempDir, Exercise) {
    let (dir, editor) = linked();
    let object = Link::selected(&editor.scene).unwrap().object;
    let shot = dir.path().join("QA.lws");
    fresh(
        &shot,
        b"LWSC\n8\nLoadObjectLayer 1 10000000 Object.lwo\nCurrentFrame 0\n".to_vec(),
    );
    let exercise = Exercise::open(Pair::read(object, shot), dir.path());
    (dir, exercise)
}

fn frame(kind: u8, serial: u32, count: u32) -> Frame {
    let mut frame = [kind; 9];
    frame[1..5].copy_from_slice(&serial.to_be_bytes());
    frame[5..].copy_from_slice(&count.to_be_bytes());
    frame
}

fn tick(test: &mut Exercise, count: u32) {
    assert_eq!(test.input(frame(b'N', test.packets + 1, count)), None);
}

fn read(dir: &Path, name: &str) -> Value {
    serde_json::from_slice(&fs::read(dir.join(format!("{name}.json"))).unwrap()).unwrap()
}

fn offer(test: &Exercise) -> String {
    let mut offers = fs::read_dir(&test.dir).unwrap().filter_map(|entry| {
        let path = entry.unwrap().path();
        let id = path.file_stem()?.to_str()?.strip_prefix("offer-")?;
        (!test.dir.join(format!("expired-{id}.json")).exists()).then(|| id.to_owned())
    });
    let id = offers.next().unwrap();
    assert!(offers.next().is_none());
    assert_eq!(
        read(&test.dir, &format!("offer-{id}"))["geometry"],
        "both_edited"
    );
    id
}

fn answer(test: &Exercise, id: &str, value: &str) {
    fresh(
        &test.dir.join(format!("answer-{id}.txt")),
        format!("{id} {value}\n").into_bytes(),
    );
}

fn prepared(choice: &str) -> (tempfile::TempDir, Exercise) {
    let (dir, mut test) = begin();
    for i in 1..=32 {
        tick(&mut test, i * 1000);
    }
    assert!(test.branch.is_none());
    tick(&mut test, 32000);
    let id = offer(&test);
    answer(&test, &id, choice);
    tick(&mut test, 32000);
    assert!(test.dir.join(format!("prepared-{id}.json")).is_file());
    assert!(!test.dir.join("accepted.json").exists());
    (dir, test)
}

#[test]
fn both_geometry_winners_and_native_uv_publish_once_on_new_copies() {
    for (choice, revision) in [("checkpoint", 4), ("operandi", 3)] {
        let (_dir, mut test) = prepared(choice);
        tick(&mut test, 32000);
        let data = read(&test.dir, "accepted");
        assert_eq!(data["winner"], choice);
        assert_eq!(data["revision"], revision);
        assert_eq!(data["steps"], 1);
        assert_eq!(data["history"]["redo_clean"], true);
        assert!(test.original.unchanged());
        tick(&mut test, 32001);
        tick(&mut test, 32001);
        let dir = test.dir.clone();
        let serial = test.packets + 1;
        assert_eq!(test.input(frame(b'E', serial, 32001)), Some("finished"));
        test.finish("finished");
        assert_eq!(read(&dir, "closed")["result"], "accepted");
        assert_eq!(read(&dir, "closed")["offers"], 1);
    }
}

#[test]
fn late_edits_expire_outstanding_and_prepared_approvals() {
    let (_dir, mut test) = begin();
    tick(&mut test, 1);
    tick(&mut test, 1);
    let old = offer(&test);
    tick(&mut test, 2);
    answer(&test, &old, "checkpoint");
    tick(&mut test, 2);
    let second = offer(&test);
    assert_ne!(old, second);
    answer(&test, &second, "operandi");
    tick(&mut test, 2);
    tick(&mut test, 3);
    tick(&mut test, 3);
    let third = offer(&test);
    assert_ne!(third, second);
    tick(&mut test, 3);
    let dir = test.dir.clone();
    test.finish("finished");
    assert_eq!(read(&dir, "closed")["result"], "unreviewed");
    assert!(!dir.join("Accepted.opscene").exists());
}

#[test]
fn cancellation_or_peer_loss_rejects_pending_and_rolls_back_a_committed_step() {
    for reason in ["cancelled", "disconnected"] {
        for committed in [false, true] {
            let (_dir, mut test) = prepared("checkpoint");
            if committed {
                tick(&mut test, 32000);
            }
            let dir = test.dir.clone();
            test.finish(reason);
            let expected = if committed {
                "rolled_back"
            } else {
                "unreviewed"
            };
            assert_eq!(read(&dir, "closed")["result"], expected);
            assert_eq!(dir.join("Accepted.opscene").exists(), committed);
            assert_eq!(dir.join("Recovered.opscene").exists(), committed);
        }
    }
}

#[test]
fn explicit_cancel_invalid_decisions_and_replayed_frames_never_publish() {
    for choice in ["cancel", "replace-all", "operandi checkpoint"] {
        let (_dir, mut test) = begin();
        tick(&mut test, 39_206);
        tick(&mut test, 39_206);
        let id = offer(&test);
        answer(&test, &id, choice);
        tick(&mut test, 39_206);
        tick(&mut test, 39_206);
        assert_eq!(test.input(frame(b'N', 4, 39_206)), Some("invalid"));
        let dir = test.dir.clone();
        test.finish("invalid");
        assert_eq!(read(&dir, "closed")["result"], "cancelled");
        assert_eq!(read(&dir, "cancelled")["explicit"], choice == "cancel");
    }
}
