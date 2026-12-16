//! Offline reconciliation of a selected Phase 3 link. A notification may
//! request a review. Only an explicit decision on that review can prepare
//! a transfer. Only the local editor can commit it, as new files and one
//! undo step. No command interpreter, transport, callbacks or live updates.
//!
//! Create a session per open document and link. For nonblocking review,
//! queue the result of `Session::begin_open` or `Session::begin_review`
//! on a worker. `Job::run` returns an inert comparison. After review,
//! queue `Session::begin_prepare` the same way. Only `Session::commit`
//! on the original editor thread may publish a new pair. Disconnect on
//! close or session loss. After undo, redo or a manual checkpoint change,
//! call `reconnect` for a fresh comparison. Never replay a decision.
use super::{CHANNELS, Hashes, Link, Request, disk, identity, lw_object, update};
use crate::{Editor, Result, Scene};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Weak};
use std::thread::{self, ThreadId};

mod events;
mod job;
mod paired;
mod transfer;
pub use events::{Delivery, Notice, Scope};
pub use job::Job;
pub use paired::{CheckpointNotice, Paired};
pub use transfer::{Prepared, Receipt};

/// Only channels the selective LWO3 writer validates. Transforms, rig
/// controls and animation remain in the shot.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Channel {
    Geometry,
    Uv,
    Weights,
    Morphs,
    Materials,
}

impl Channel {
    pub const ALL: [Self; CHANNELS.len()] = [
        Self::Geometry,
        Self::Uv,
        Self::Weights,
        Self::Morphs,
        Self::Materials,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Geometry => "geometry",
            Self::Uv => "uv",
            Self::Weights => "weights",
            Self::Morphs => "morphs",
            Self::Materials => "materials",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Side {
    Operandi,
    Layout,
}

/// Absence means either application can propose an edit. A single owner
/// makes edits from the other side conflicts, even with a clean owner.
pub type Owners = BTreeMap<Channel, Side>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    Clean,
    Edited(Side),
    BothEdited,
    EditedByNonOwner(Side),
}

impl Change {
    pub(in crate::interchange) fn detect(local: bool, remote: bool, owner: Option<Side>) -> Self {
        let source = match (local, remote) {
            (false, false) => return Self::Clean,
            (true, true) => return Self::BothEdited,
            (true, false) => Side::Operandi,
            (false, true) => Side::Layout,
        };
        if owner.is_some_and(|side| source != side) {
            Self::EditedByNonOwner(source)
        } else {
            Self::Edited(source)
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    /// Apply an uncontested edit in its detected direction.
    Transfer,
    /// Choose the winner of this conflict once. Ownership is unchanged.
    Resolve(Side),
}

/// Session state is deliberately transient. The two baselines in the
/// selected link are the only acknowledged revisions after a restart.
pub struct Session {
    link: Link,
    owners: Owners,
    id: Option<String>,
    editor_thread: ThreadId,
    ticket: Option<Arc<AtomicBool>>,
    dirty: bool,
    events: events::Events,
}

struct Source {
    ticket: job::Ticket,
    scene: Scene,
    mark: u64,
    next_item_id: u64,
}

/// A single-use comparison. The file batch keeps digests of *all* bytes,
/// including opaque changes invisible to the object channel fingerprints.
pub struct Review {
    source: Source,
    // Adopt a reviewed checkpoint only as part of the selected transfer.
    // The original tag remains in source for the final editor checks.
    checkpoint: Option<Link>,
    batch: disk::Batch,
    changes: BTreeMap<Channel, Change>,
    local: Hashes,
    remote: Hashes,
}

impl Review {
    /// A stale result may arrive from a worker after a newer edit.
    pub fn is_current(&self) -> bool {
        self.source.check().is_ok()
    }

    pub fn change(&self, channel: Channel) -> Change {
        self.changes[&channel]
    }
}

const STALE: &str = "This review expired. Check the linked files and changes again";
const WRONG_LINK: &str = "Select the original link and reconnect before reviewing changes";

impl Session {
    pub fn open(editor: &Editor, owners: Owners) -> Result<(Self, Review)> {
        let (session, job) = Self::begin_open(editor, owners)?;
        Ok((session, job.run()?))
    }

    /// Bind the selected link without reading its files on the editor thread.
    pub fn begin_open(editor: &Editor, owners: Owners) -> Result<(Self, Job<Review>)> {
        let mut session = Self {
            link: Link::selected(&editor.scene)?,
            owners,
            id: Some(identity::unique()),
            editor_thread: thread::current().id(),
            ticket: None,
            dirty: true,
            events: events::Events::default(),
        };
        let job = session.begin_review(editor)?;
        Ok((session, job))
    }

    pub fn owner(&self, channel: Channel) -> Option<Side> {
        self.link
            .owner(channel.name())
            .or_else(|| self.owners.get(&channel).copied())
    }

    /// A session preference may restrict a shared channel. The saved
    /// link takes precedence and requires an explicit ownership edit.
    pub fn set_owner(&mut self, channel: Channel, owner: Option<Side>) {
        if self.link.owner(channel.name()).is_some() || self.owner(channel) == owner {
            return;
        }
        if let Some(side) = owner {
            self.owners.insert(channel, side);
        } else {
            self.owners.remove(&channel);
        }
        self.cancel();
    }

    pub fn revision(&self) -> u64 {
        self.link.revision
    }

    /// Cancel a gesture even when a worker still holds a prepared copy.
    pub fn cancel(&mut self) {
        self.ticket = None;
        self.dirty = true;
    }

    /// Discard approvals and stop accepting notifications. The last
    /// receipt remains usable for explicit native rollback if an
    /// acknowledgement was lost. Reconnection always retires it.
    pub fn disconnect(&mut self) {
        self.cancel();
        self.id = None;
    }

    /// Use the existing Phase 3 command first to adopt a checkpoint or
    /// move a link. Never infer the replacement from filenames or events.
    pub fn reconnect(&mut self, editor: &Editor) -> Result<Review> {
        self.ensure_editor_thread()?;
        self.disconnect();
        let link = Link::selected(&editor.scene)?;
        if self.link.token != link.token
            || self.link.ids != link.ids
            || self.link.pivots != link.pivots
            || self.link.axis != link.axis
            || (!self.link.targets.is_empty() && self.link.targets != link.targets)
        {
            return Err(WRONG_LINK.into());
        }
        let (new, review) = Self::open(editor, self.owners.clone())?;
        *self = new;
        Ok(review)
    }

    /// A failed comparison also invalidates any previous decision.
    pub fn review(&mut self, editor: &Editor) -> Result<Review> {
        self.begin_review(editor)?.run()
    }

    /// Freeze a committed native snapshot. The worker reads only that
    /// copy and the files bound to the approved link.
    pub fn begin_review(&mut self, editor: &Editor) -> Result<Job<Review>> {
        let source = self.snapshot(editor)?;
        let link = self.link.clone();
        let owners = self.owners.clone();
        Ok(Job::issue(source.ticket.clone(), move || {
            Review::read(source, link, owners, disk::Batch::default())
        }))
    }

    fn snapshot(&mut self, editor: &Editor) -> Result<Source> {
        self.ensure_editor_thread()?;
        self.cancel();
        editor.ensure_link_idle()?;
        if self.id.is_none() || Link::selected(&editor.scene)? != self.link {
            return Err(WRONG_LINK.into());
        }
        let ticket = Arc::new(AtomicBool::new(false));
        let source = Source {
            ticket: Arc::downgrade(&ticket),
            scene: editor.scene.clone(),
            mark: editor.history_mark(),
            next_item_id: editor.next_item_id,
        };
        self.ticket = Some(ticket);
        self.dirty = false;
        Ok(source)
    }
}

impl Review {
    fn read(source: Source, link: Link, owners: Owners, mut batch: disk::Batch) -> Result<Self> {
        validate_baseline(&link)?;
        let remote = lw_object::inspect(&batch.read(&link.object)?)?;
        source.check()?;
        if let Some(shot) = &link.shot {
            link.clone().attach(shot, &mut batch)?;
        }
        source.check()?;
        let local = link.inspect_local(&source.scene, &remote)?.local;
        let changes = Channel::ALL
            .into_iter()
            .map(|channel| {
                let key = channel.name();
                let change = link.change(key, &local, &remote, owners.get(&channel).copied());
                (channel, change)
            })
            .collect();
        Ok(Review {
            source,
            checkpoint: None,
            batch,
            changes,
            local,
            remote,
        })
    }
}

// A hand-edited or partial tag must never manufacture a conflict that
// can be cleared with Resolve. Link::selected checks membership and axis.
fn validate_baseline(link: &Link) -> Result<()> {
    fn digest(value: &str) -> bool {
        value.len() == 64 && value.bytes().all(|c| c.is_ascii_hexdigit())
    }
    let complete = |hashes: &Hashes| {
        hashes.len() == CHANNELS.len() + 1
            && CHANNELS
                .iter()
                .copied()
                .chain(["topology"])
                .all(|key| hashes.get(key).is_some_and(|v| digest(v)))
    };
    if link.revision == 0
        || !complete(&link.local)
        || !complete(&link.remote)
        || link.local["topology"] != link.remote["topology"]
        || !digest(&link.native_materials)
        || link.shot.is_some() == link.targets.is_empty()
    {
        return Err("Incomplete link baselines. Restore a saved link".into());
    }
    local_file(&link.object, "lwo")?;
    if let Some(shot) = &link.shot {
        local_file(shot, "lws")?;
    }
    Ok(())
}

// Only locally selected paths ever reach the file reader. Reject network
// and device prefixes before even probing an untrusted saved item tag.
fn local_file(path: &Path, extension: &str) -> Result<()> {
    use std::path::Component;
    let invalid = "Choose an absolute local link without redirects";
    #[cfg(windows)]
    if !matches!(
        path.components().next(),
        Some(Component::Prefix(p)) if matches!(p.kind(), std::path::Prefix::Disk(_))
    ) {
        return Err(invalid.into());
    }
    if !path.is_absolute()
        || path.to_string_lossy().starts_with("//")
        || path.components().any(|part| match part {
            Component::ParentDir => true,
            Component::Normal(s) => s.to_string_lossy().contains(':'),
            _ => false,
        })
    {
        return Err(invalid.into());
    }
    #[cfg(windows)]
    for part in path.ancestors().collect::<Vec<_>>().into_iter().rev() {
        use std::os::windows::fs::MetadataExt;
        // Win32 FILE_ATTRIBUTE_REPARSE_POINT also covers junctions,
        // which Path::is_symlink alone may miss.
        const REPARSE_POINT: u32 = 0x400;
        if part
            .symlink_metadata()
            .map_err(|e| e.to_string())?
            .file_attributes()
            & REPARSE_POINT
            != 0
        {
            return Err(invalid.into());
        }
    }
    disk::path(path, extension)?;
    Ok(())
}
