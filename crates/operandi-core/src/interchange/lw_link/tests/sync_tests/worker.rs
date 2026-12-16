//! Queue the actual offline inspection and preparation on isolated workers.
//! Publication always remains attached to the editor's original thread.
use super::*;
use crate::interchange::{IoOptions, io_options, set_io_options};
use std::thread;

fn run_worker<T: Send + 'static>(job: super::super::super::sync::Job<T>) -> Result<T> {
    thread::spawn(move || {
        let worker = IoOptions {
            up_axis: 0,
            ..Default::default()
        };
        set_io_options(worker.clone());
        let result = job.run();
        assert_eq!(io_options(), worker);
        result
    })
    .join()
    .unwrap()
}

#[test]
fn worker_uses_the_link_axis_and_never_publishes_a_proposed_revision() {
    let saved = io_options();
    set_io_options(IoOptions {
        up_axis: 2,
        ..Default::default()
    });
    let (dir, mut e) = linked();
    let mut other = e.clone();
    move_uv(&mut other, 0.5);
    save_remote(&other);
    offset(&mut e, 0.25);
    let before = e.scene.clone();
    let (mut session, job) = Session::begin_open(&e, Owners::new()).unwrap();
    let review = run_worker(job).unwrap();
    assert!(review.is_current());
    assert_eq!(review.change(Geometry), Change::Edited(Operandi));
    assert_eq!(review.change(Uv), Change::Edited(Layout));
    let job = session
        .begin_prepare(review, &[(Geometry, Transfer), (Uv, Transfer)])
        .unwrap();
    let pending = run_worker(job).unwrap();
    assert!(!pending.destinations().0.exists());
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    assert_eq!(e.scene, before);
    session.commit(&mut e, pending).unwrap();
    assert_eq!(io_options().up_axis, 2);
    assert_eq!(
        e.scene.items[1].mesh.uv_maps,
        other.scene.items[1].mesh.uv_maps
    );
    set_io_options(saved);
}

#[test]
fn edits_cancel_queued_jobs_and_invalidate_already_returned_reviews() {
    let (dir, mut e) = linked();
    offset(&mut e, 0.125);
    let (mut session, job) = Session::begin_open(&e, Owners::new()).unwrap();
    let scope = session.scope().unwrap();
    let event = Notice {
        scope: &scope,
        side: Layout,
        sequence: 1,
        channel: None,
        receipt: None,
    };
    assert_eq!(session.notify(event), Delivery::Queued);
    assert!(run_worker(job).is_err());
    let review = run_worker(session.begin_review(&e).unwrap()).unwrap();
    session.notify(Notice {
        sequence: 2,
        ..event
    });
    assert!(!review.is_current());
    assert!(
        session
            .begin_prepare(review, &[(Geometry, Transfer)])
            .is_err()
    );
    let review = session.review(&e).unwrap();
    let job = session
        .begin_prepare(review, &[(Geometry, Transfer)])
        .unwrap();
    let (send, wait) = std::sync::mpsc::sync_channel(0);
    let worker = thread::spawn(move || {
        wait.recv().unwrap();
        job.run()
    });
    session.cancel();
    send.send(()).unwrap();
    assert!(worker.join().unwrap().is_err());
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
}

#[test]
fn a_failed_worker_requests_a_retry_and_session_drop_also_cancels_work() {
    let (_dir, e) = linked();
    let (mut session, job) = Session::begin_open(&e, Owners::new()).unwrap();
    let original = Link::selected(&e.scene).unwrap().object;
    let moved = original.with_extension("bak");
    fs::rename(&original, &moved).unwrap();
    assert!(run_worker(job).is_err());
    assert!(session.needs_review());
    fs::rename(&moved, &original).unwrap();
    let job = session.begin_review(&e).unwrap();
    drop(session);
    assert!(run_worker(job).is_err());
}

#[test]
fn the_wrong_thread_cannot_publish_even_on_an_idle_editor() {
    let (dir, mut e) = linked();
    offset(&mut e, 0.125);
    let (mut session, review) = Session::open(&e, Owners::new()).unwrap();
    let prepared = session.prepare(review, &[(Geometry, Transfer)]).unwrap();
    let message = thread::spawn(move || {
        let mut other = Editor::default();
        session.commit(&mut other, prepared).unwrap_err()
    })
    .join()
    .unwrap();
    assert!(message.contains("editor thread"));
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
}
