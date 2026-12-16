//! An event is a hint to compare the files. It is never an instruction
//! to transfer a channel. Keep constant space per session, even when a
//! single Layout gesture emits hundreds of motion or mesh notifications.
use super::*;

/// Names a single open session and its acknowledged Phase 3 revision.
/// These identifiers correlate events. They do not authenticate a peer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Scope {
    pub session: String,
    pub link: String,
    pub revision: u64,
}

/// Count from one independently on each side for every new Scope. A
/// generic object notification can omit the channel. Tag only callbacks
/// directly caused by applying a known transfer with its receipt ID.
#[derive(Clone, Copy, Debug)]
pub struct Notice<'a> {
    pub scope: &'a Scope,
    pub side: Side,
    pub sequence: u64,
    pub channel: Option<Channel>,
    pub receipt: Option<&'a str>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Delivery {
    Queued,
    Coalesced,
    Duplicate,
    Stale,
    Echo,
    WrongSession,
    /// A newer baseline or an exhausted sequence requires a new scope.
    Reconnect,
}

#[derive(Default)]
pub(super) struct Events {
    last: BTreeMap<Side, u64>,
    applied: Option<Applied>,
}

struct Applied {
    id: String,
    sources: BTreeMap<Channel, Side>,
    // The app appends its command record with Arc::make_mut after this
    // call. That metadata edit dissociates weak pointers. Bind the
    // receipt to the recorded transition instead, retaining neither
    // scene if the history entry is trimmed.
    mark: u64,
    before: u64,
    after: u64,
}

impl Events {
    pub(super) fn after(receipt: &Receipt, step: &crate::Checkpoint) -> Self {
        Self {
            last: BTreeMap::new(),
            applied: Some(Applied {
                id: receipt.id.clone(),
                sources: receipt.sources.clone(),
                mark: step.mark,
                before: step.before.items.stamp(),
                after: step.after.items.stamp(),
            }),
        }
    }

    pub(super) fn matches(&self, id: &str, step: &crate::Checkpoint) -> bool {
        self.applied.as_ref().is_some_and(|a| {
            a.id == id
                && a.mark == step.mark
                && a.before == step.before.items.stamp()
                && a.after == step.after.items.stamp()
                && step.label == "LWO Link sync"
                && step.fold.is_none()
                && step.falloff.is_none()
        })
    }

    fn is_echo(&self, notice: Notice<'_>) -> bool {
        let Some(applied) = &self.applied else {
            return false;
        };
        notice.receipt == Some(applied.id.as_str())
            && notice
                .channel
                .and_then(|k| applied.sources.get(&k))
                .is_some_and(|&source| source != notice.side)
    }
}

impl Session {
    pub fn scope(&self) -> Option<Scope> {
        Some(Scope {
            session: self.id.clone()?,
            link: self.link.token.clone(),
            revision: self.link.revision,
        })
    }

    /// Never touches the filesystem, scene or editor. Once a gap is
    /// observed even a matching echo must queue a complete review, since
    /// the missing notification might have described an independent edit.
    pub fn notify(&mut self, notice: Notice<'_>) -> Delivery {
        if self.id.as_ref() != Some(&notice.scope.session) || self.link.token != notice.scope.link {
            return Delivery::WrongSession;
        }
        if notice.scope.revision < self.link.revision || notice.sequence == 0 {
            return Delivery::Stale;
        }
        if notice.scope.revision > self.link.revision || notice.sequence == u64::MAX {
            self.disconnect();
            return Delivery::Reconnect;
        }
        let last = self.events.last.entry(notice.side).or_default();
        if notice.sequence < *last {
            return Delivery::Stale;
        }
        if notice.sequence == *last {
            return Delivery::Duplicate;
        }
        let contiguous = notice.sequence - *last == 1;
        *last = notice.sequence;
        if contiguous && self.events.is_echo(notice) {
            return Delivery::Echo;
        }
        let queued = self.needs_review();
        self.cancel();
        if queued {
            Delivery::Coalesced
        } else {
            Delivery::Queued
        }
    }
}
