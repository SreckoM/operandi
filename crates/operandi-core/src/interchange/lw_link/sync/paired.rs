//! Manually paired, local, one-checkpoint observations. The records are
//! hints from a trusted local file exchange. They contain no command or
//! path. Only a local, single-use decision on a fresh review can publish.
use super::*;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::path::PathBuf;

const WRONG: &str = "Observation does not match this link, session or revision";
const CHANGED: &str = "The saved pair changed. Keep the original files and start a new observation";
const CLOSED: &str = "Observation closed. Use Stop Sync before pairing a new observation";
const REFRESH: &str = "Check for updates before applying a new choice";

#[derive(Clone, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Invitation {
    version: u8,
    watch: String,
    target: String,
    object_key: String,
    shot_key: String,
    object_sha: String,
    shot_sha: String,
}

#[derive(Clone, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Peer {
    version: u8,
    watch: String,
    session: String,
    link: String,
    revision: u64,
}

/// A bounded record from the paired folder. It conveys no authority to
/// review or publish. Only an explicit check reads the referenced copies.
#[derive(Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct CheckpointNotice {
    peer: Peer,
    events: u64,
    checkpoint: String,
    object_sha: String,
    shot_sha: String,
}

impl CheckpointNotice {
    pub fn events(&self) -> u64 {
        self.events
    }
}

/// One active watch per host. A check and a transfer are separate local
/// actions. No registration, command interpreter or listener.
pub struct Paired {
    path: PathBuf,
    invitation: Invitation,
    peer: Peer,
    update: Option<CheckpointNotice>,
    session: Session,
    review: Option<Review>,
    receipt: Option<Receipt>,
}

fn read<T: DeserializeOwned>(batch: &mut disk::Batch, path: &Path, ext: &str) -> Result<T> {
    local_file(path, ext)?;
    serde_json::from_slice(&batch.control(path)?)
        .map_err(|_| "Invalid or unsupported observation record".into())
}

fn key(path: &Path) -> Result<String> {
    let mut name = path
        .to_str()
        .filter(|s| s.is_ascii())
        .ok_or("Use local ASCII paths")?
        .to_owned();
    if cfg!(windows) {
        name = name.replace('\\', "/").to_ascii_lowercase();
    }
    Ok(super::super::digest(name.as_bytes()))
}

fn hex(id: &str, digits: usize) -> bool {
    id.len() == digits
        && id
            .bytes()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
}

fn sibling(path: &Path, marker: &str, id: &str, ext: &str) -> Result<PathBuf> {
    if !hex(id, 32) {
        return Err(WRONG.into());
    }
    let stem = path.file_stem().and_then(|v| v.to_str()).ok_or(WRONG)?;
    Ok(path.with_file_name(format!("{stem}-{marker}-{id}.{ext}")))
}

fn shot(link: &Link) -> Result<&Path> {
    link.shot
        .as_deref()
        .ok_or_else(|| "Attach the saved shot when importing or reconnecting the link".into())
}

fn present(p: &Path) -> Result<bool> {
    p.try_exists()
        .map(|exists| exists || p.is_symlink())
        .map_err(|e| e.to_string())
}

impl Invitation {
    fn records(&self, path: &Path, peer: &Peer) -> Result<disk::Batch> {
        let mut batch = disk::Batch::default();
        let invite: Invitation = read(&mut batch, path, "lwobs")?;
        let ack: Peer = read(&mut batch, &path.with_extension("lwack"), "lwack")?;
        if self != &invite || peer != &ack {
            return Err(WRONG.into());
        }
        Ok(batch)
    }

    fn verify(&self, path: &Path, link: &Link, batch: &disk::Batch) -> Result<()> {
        let scene = shot(link)?;
        if self.version != 1
            || sibling(scene, "watch", &self.watch, "lwobs")? != path
            || self.object_key != key(&link.object)?
            || self.shot_key != key(scene)?
            || !link
                .targets
                .iter()
                .any(|t| t.split_once(':').is_some_and(|(id, _)| id == self.target))
        {
            return Err(WRONG.into());
        }
        if !batch.matches(&link.object, &self.object_sha) || !batch.matches(scene, &self.shot_sha) {
            return Err(CHANGED.into());
        }
        Ok(())
    }
}

fn publication(
    batch: &mut disk::Batch,
    path: &Path,
    peer: &Peer,
) -> Result<Option<CheckpointNotice>> {
    let note = path.with_extension("lwnote");
    if !present(&note)? {
        return Ok(None);
    }
    let update: CheckpointNotice = read(batch, &note, "lwnote")?;
    if peer != &update.peer
        || !(1..=100_000).contains(&update.events)
        || !hex(&update.checkpoint, 32)
        || !hex(&update.object_sha, 64)
        || !hex(&update.shot_sha, 64)
    {
        return Err(WRONG.into());
    }
    Ok(Some(update))
}

impl Paired {
    /// Claim this exact invitation once. A crashed or restarted app must
    /// pair a new invitation. Never adopt an old acknowledgement.
    pub fn pair(editor: &Editor, path: &Path) -> Result<Self> {
        let (mut session, review) = Session::open(editor, Owners::new())?;
        if review.remote != session.link.remote {
            return Err("Receive the original object's pending edits before pairing".into());
        }
        let mut batch = review.batch;
        let invitation: Invitation = read(&mut batch, path, "lwobs")?;
        invitation.verify(path, &session.link, &batch)?;
        for ext in ["lwack", "lwnote", "lwstop"] {
            if present(&path.with_extension(ext))? {
                return Err("Observation already used. Start a fresh one in Layout".into());
            }
        }
        let scope = session.scope().ok_or(CLOSED)?;
        let peer = Peer {
            version: 1,
            watch: invitation.watch.clone(),
            session: scope.session,
            link: scope.link,
            revision: scope.revision,
        };
        batch.add(
            path.with_extension("lwack"),
            serde_json::to_vec(&peer).map_err(|e| e.to_string())?,
        )?;
        batch.publish()?;
        session.cancel();
        Ok(Self {
            path: path.into(),
            invitation,
            peer,
            update: None,
            session,
            review: None,
            receipt: None,
        })
    }

    fn connected(&self, path: &Path) -> Result<()> {
        if self.path != path {
            return Err(WRONG.into());
        }
        if self.session.scope().is_none() || present(&path.with_extension("lwstop"))? {
            return Err(CLOSED.into());
        }
        Ok(())
    }

    /// Owner edits invalidate this link's active pairing and receipt.
    pub fn holds_link(&self, editor: &Editor) -> bool {
        Link::selected(&editor.scene).is_ok_and(|link| link.token == self.session.link.token)
    }

    /// No file access. A checked publication no longer needs a reminder.
    pub fn waiting_for(&self, path: &Path) -> bool {
        self.path == path && self.session.id.is_some() && self.update.is_none()
    }

    /// One read-only look at the paired records, suitable for a background
    /// worker. The closure owns no editor, scene, transfer or SDK context.
    pub fn notice_probe(
        &self,
        editor: &Editor,
        path: &Path,
    ) -> Option<impl FnOnce() -> Result<Option<CheckpointNotice>> + Send + 'static> {
        if !self.waiting_for(path) || Link::selected(&editor.scene).ok()? != self.session.link {
            return None;
        }
        let path = self.path.clone();
        let invitation = self.invitation.clone();
        let peer = self.peer.clone();
        Some(move || {
            let mut batch = invitation.records(&path, &peer)?;
            let notice = publication(&mut batch, &path, &peer)?;
            if present(&path.with_extension("lwstop"))? {
                return Err(CLOSED.into());
            }
            Ok(notice)
        })
    }

    /// Check one immutable publication. Repeating a check refreshes the
    /// native comparison but may never replace the peer's original note.
    pub fn check(&mut self, editor: &Editor, path: &Path) -> Result<String> {
        self.check_notice(editor, path, None)
    }

    /// Re-read every input. A publication already announced by the panel
    /// must not be silently replaced between the reminder and this check.
    pub fn check_notice(
        &mut self,
        editor: &Editor,
        path: &Path,
        announced: Option<&CheckpointNotice>,
    ) -> Result<String> {
        self.review = None;
        self.session.cancel();
        self.connected(path)?;
        if Link::selected(&editor.scene)? != self.session.link {
            return Err(WRONG_LINK.into());
        }
        let mut batch = self.invitation.records(path, &self.peer)?;
        let update = publication(&mut batch, path, &self.peer)?;
        if [announced, self.update.as_ref()]
            .into_iter()
            .flatten()
            .any(|old| Some(old) != update.as_ref())
        {
            return Err(WRONG.into());
        }
        let Some(update) = update else {
            return Ok("Waiting for Layout. End observation, remove the Master, make a checkpoint and share it.".into());
        };
        let scope = self.session.scope().ok_or(CLOSED)?;
        let delivery = self.session.notify(Notice {
            scope: &scope,
            side: Side::Layout,
            sequence: update.events,
            channel: None,
            receipt: None,
        });
        if !matches!(
            delivery,
            Delivery::Queued | Delivery::Coalesced | Delivery::Duplicate
        ) {
            return Err(WRONG.into());
        }
        self.update = Some(update);
        let summary = self.compare(editor, batch)?;
        Ok(format!(
            "{} callbacks. {summary}",
            self.update.as_ref().unwrap().events
        ))
    }

    fn compare(&mut self, editor: &Editor, mut batch: disk::Batch) -> Result<String> {
        let update = self.update.as_ref().ok_or(REFRESH)?;
        let source = self.session.snapshot(editor)?;
        let mut link = self.session.link.clone();
        validate_baseline(&link)?;
        batch.read(shot(&link)?)?;
        let object = sibling(&link.object, "checkpoint", &update.checkpoint, "lwo")?;
        let scene = sibling(shot(&link)?, "checkpoint", &update.checkpoint, "lws")?;
        local_file(&object, "lwo")?;
        local_file(&scene, "lws")?;
        link.checkpoint(&object, Some(&scene), &mut batch)?;
        self.invitation
            .verify(&self.path, &self.session.link, &batch)?;
        let mut review = Review::read(source, link.clone(), self.session.owners.clone(), batch)?;
        if !review.batch.matches(&object, &update.object_sha)
            || !review.batch.matches(&scene, &update.shot_sha)
        {
            return Err(CHANGED.into());
        }
        review.checkpoint = Some(link);
        let changes = Channel::ALL
            .into_iter()
            .filter_map(|c| {
                let status = match review.change(c) {
                    Change::Clean => return None,
                    Change::Edited(Side::Operandi) => "from Operandi",
                    Change::Edited(Side::Layout) => "from Layout",
                    Change::BothEdited => "conflict",
                    Change::EditedByNonOwner(Side::Operandi) => {
                        "conflict (Layout owns this channel)"
                    }
                    Change::EditedByNonOwner(Side::Layout) => {
                        "conflict (Operandi owns this channel)"
                    }
                };
                Some(format!("{} {status}", c.name()))
            })
            .collect::<Vec<_>>();
        if changes.is_empty() {
            return Ok("No channel changes. Original pair retained.".into());
        }
        self.review = Some(review);
        Ok(format!(
            "{}. Choose the channels to apply.",
            changes.join(", ")
        ))
    }

    /// A channel must appear on exactly one side. Only the explicit
    /// resolution action accepts an opposed change.
    pub fn apply(
        &mut self,
        editor: &mut Editor,
        path: &Path,
        send: &str,
        receive: &str,
        resolve: bool,
    ) -> Result<String> {
        self.connected(path)?;
        let review = self.review.as_ref().ok_or(REFRESH)?;
        let choices = decisions(review, send, receive, resolve)?;
        let review = self.review.take().ok_or(REFRESH)?;
        let prepared = self.session.prepare(review, &choices)?;
        self.connected(path)?;
        let receipt = self.session.commit(editor, prepared)?;
        self.session.disconnect();
        let mut result = receipt.reports.join(" ");
        if !receipt.deferred.is_empty() {
            result.push_str(" Other channel edits remain pending.");
        }
        let link = &self.session.link;
        result.push_str(&format!(
            " Revision {}. Original files kept. Open the new shot separately. Use Stop Sync before pairing again.\nObject  {}\nShot  {}",
            receipt.revision,
            link.object.display(),
            shot(link)?.display()
        ));
        self.receipt = Some(receipt);
        Ok(result)
    }

    pub fn rollback(&mut self, editor: &mut Editor) -> Result<()> {
        let receipt = self.receipt.as_ref().ok_or("No paired transfer to undo")?;
        self.session.rollback(editor, receipt)?;
        self.receipt = None;
        Ok(())
    }

    /// Local cancellation always succeeds, even if the peer's volume
    /// disappears. An unclaimed stop marker is only a peer courtesy.
    pub fn stop(mut self) -> Result<()> {
        self.session.disconnect();
        if self.receipt.is_none() && !present(&self.path.with_extension("lwstop"))? {
            let mut batch = self.invitation.records(&self.path, &self.peer)?;
            batch.add(self.path.with_extension("lwstop"), b"stopped\n".to_vec())?;
            batch.publish()?;
        }
        Ok(())
    }
}

fn decisions(
    review: &Review,
    send: &str,
    receive: &str,
    resolve: bool,
) -> Result<Vec<(Channel, Choice)>> {
    let mut selected = BTreeMap::new();
    let mut conflicts = false;
    for (text, side) in [(send, Side::Operandi), (receive, Side::Layout)] {
        if text.trim().is_empty() {
            continue;
        }
        for name in text.split(',').map(str::trim) {
            let channel = Channel::ALL
                .into_iter()
                .find(|c| c.name() == name)
                .ok_or("Use geometry, uv, weights, morphs or materials")?;
            let choice = match review.change(channel) {
                Change::Clean => return Err(format!("{name} is unchanged")),
                Change::Edited(winner) if winner == side => Choice::Transfer,
                Change::Edited(_) => return Err(format!("Choose the side that edited {name}")),
                _ if resolve => {
                    conflicts = true;
                    Choice::Resolve(side)
                }
                _ => return Err(format!("Resolve the {name} conflict explicitly")),
            };
            if selected.insert(channel, choice).is_some() {
                return Err(format!("Choose only one source for {name}"));
            }
        }
    }
    if selected.is_empty() {
        return Err("List at least one changed channel under its source".into());
    }
    if resolve && !conflicts {
        return Err("No selected conflicts. Use Apply Selected".into());
    }
    Ok(selected.into_iter().collect())
}
