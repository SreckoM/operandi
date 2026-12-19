//! Counts the work that grows with how many copies a scene shows, so a
//! test can hold frames that should do none of it to that
//! (viewport/copy_walks_tests.rs). An orbit's first frames hung three times on such
//! work (Leo, 2026-12-18): each time another per-copy walk had been added
//! or an existing one ran again for a new reason.
//!
//! Code on the viewport's path that goes over every shown item, copy or
//! box calls [`note`] with how many it goes over.
#[cfg(test)]
thread_local! {
    static WALKED: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// `count` items or copies are gone over now. Nothing outside tests.
#[inline(always)]
pub(crate) fn note(count: usize) {
    #[cfg(test)]
    WALKED.set(WALKED.get() + count as u64);
    #[cfg(not(test))]
    let _ = count;
}

/// How many were gone over on this thread since the last call.
#[cfg(test)]
pub(crate) fn taken() -> u64 {
    WALKED.take()
}
