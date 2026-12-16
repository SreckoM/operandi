//! Inert work packets. The host chooses its worker and when to run it.
//! Dropping the session's sole strong ticket invalidates queued or
//! running work. Only the local session can issue a packet or publish it.
use super::*;
use crate::interchange::{IoOptions, io_options, set_io_options};
use std::sync::atomic::Ordering;

pub(super) type Ticket = Weak<AtomicBool>;

/// An offline file comparison or preparation, safe to queue on a worker.
/// Jobs hold no editor, transport or publication capability.
#[must_use = "run the job or cancel its session review"]
pub struct Job<T> {
    ticket: Ticket,
    options: IoOptions,
    operation: Box<dyn FnOnce() -> Result<T> + Send>,
}

impl<T> Job<T> {
    pub(super) fn issue(
        ticket: Ticket,
        operation: impl FnOnce() -> Result<T> + Send + 'static,
    ) -> Self {
        Self {
            ticket,
            options: io_options(),
            operation: Box::new(operation),
        }
    }

    /// Check cancellation between phases and before returning an inert
    /// result. A later notification also expires results already returned.
    pub fn run(self) -> Result<T> {
        if self.ticket.strong_count() == 0 {
            return Err(STALE.into());
        }
        let _restore = RestoreIo(io_options());
        set_io_options(self.options);
        let result = (self.operation)();
        let retry = self.ticket.upgrade().ok_or(STALE)?;
        if result.is_err() {
            retry.store(true, Ordering::Relaxed);
        }
        result
    }
}

// Import/export options are thread-local. A reused worker can have a
// different up axis. Leave that worker's settings intact, even on error.
struct RestoreIo(IoOptions);
impl Drop for RestoreIo {
    fn drop(&mut self) {
        set_io_options(std::mem::take(&mut self.0));
    }
}

impl Source {
    pub(super) fn check(&self) -> Result<()> {
        if self.ticket.strong_count() == 0 {
            Err(STALE.into())
        } else {
            Ok(())
        }
    }
}

impl Session {
    pub(super) fn ensure_editor_thread(&self) -> Result<()> {
        if self.editor_thread != thread::current().id() {
            return Err("Return the link session to its original editor thread".into());
        }
        Ok(())
    }

    pub(super) fn owns(&self, source: &Source) -> bool {
        self.ticket
            .as_ref()
            .is_some_and(|t| Arc::downgrade(t).ptr_eq(&source.ticket))
    }

    /// Drain at a gesture boundary or idle tick with one full review.
    /// Explicit periodic reviews are safe even if no hint arrived.
    pub fn needs_review(&self) -> bool {
        self.id.is_some()
            && (self.dirty
                || self
                    .ticket
                    .as_ref()
                    .is_some_and(|t| t.load(Ordering::Relaxed)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cancellation_during_worker_processing_discards_the_late_result() {
        let ticket = Arc::new(AtomicBool::new(false));
        let (started, wait_started) = std::sync::mpsc::sync_channel(0);
        let (resume, wait_resume) = std::sync::mpsc::sync_channel(0);
        let job = Job::issue(Arc::downgrade(&ticket), move || {
            started.send(()).unwrap();
            wait_resume.recv().unwrap();
            Ok(())
        });
        let worker = thread::spawn(move || job.run());
        wait_started.recv().unwrap();
        // This is what cancel, disconnect and superseding edits do.
        drop(ticket);
        resume.send(()).unwrap();
        assert_eq!(worker.join().unwrap().unwrap_err(), STALE);
    }
}
