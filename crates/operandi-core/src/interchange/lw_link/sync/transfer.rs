//! Both directions share one Phase 3 file batch and one editor commit.
//! Work on the reviewed scene copy until every selected channel passes.
use super::*;

/// Prepared data is inert. Drop it or call Session::cancel to abandon it.
pub struct Prepared {
    source: Source,
    scene: Scene,
    batch: disk::Batch,
    link: Link,
    receipt: Receipt,
}

impl Prepared {
    /// Show the resulting pair before commit. A send's new names do
    /// not exist until publication, and earlier copies are never reused.
    pub fn destinations(&self) -> (&Path, Option<&Path>) {
        (&self.link.object, self.link.shot.as_deref())
    }
}

/// Produced only after successful publication. Phase 3 counts a receive
/// followed by a send as two revisions, even in a single undo step.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Receipt {
    pub id: String,
    pub revision: u64,
    pub sources: BTreeMap<Channel, Side>,
    /// Previously reviewed changes that were deliberately left pending.
    pub deferred: BTreeMap<Channel, Change>,
    pub reports: Vec<String>,
}

impl Session {
    /// Unlisted channels, including conflicts, are left pending. A choice
    /// may never silently overwrite an edit discovered since review.
    pub fn prepare(&mut self, review: Review, choices: &[(Channel, Choice)]) -> Result<Prepared> {
        self.begin_prepare(review, choices)?.run()
    }

    /// Check decisions immediately. The worker performs only the
    /// expensive checks and builds the proposed copies in memory.
    pub fn begin_prepare(
        &mut self,
        review: Review,
        choices: &[(Channel, Choice)],
    ) -> Result<Job<Prepared>> {
        self.ensure_editor_thread()?;
        if !self.owns(&review.source) {
            return Err(STALE.into());
        }
        let sources = review.choices(choices).inspect_err(|_| self.cancel())?;
        let link = self.link.clone();
        Ok(Job::issue(review.source.ticket.clone(), move || {
            validate_baseline(&link)?;
            review.prepare(sources)
        }))
    }

    /// Commit on the owning editor only after explicit approval. Check
    /// the entire native snapshot, including sub-f32 edits, before using
    /// its prepared replacement. Batch::publish checks disk inputs again.
    pub fn commit(&mut self, editor: &mut Editor, prepared: Prepared) -> Result<Receipt> {
        self.ensure_editor_thread()?;
        let Prepared {
            source,
            scene,
            batch,
            link,
            receipt,
        } = prepared;
        if !self.owns(&source) {
            return Err(STALE.into());
        }
        self.cancel();
        editor.ensure_link_idle()?;
        // Reopening the same native bytes creates a new document with
        // identical values, but the list's runtime stamp is fresh.
        if editor.history.undo_fold.is_some()
            || editor.scene.items.stamp() != source.scene.items.stamp()
            || editor.scene != source.scene
            || editor.history_mark() != source.mark
            || editor.next_item_id != source.next_item_id
            || Link::selected(&editor.scene)? != self.link
        {
            return Err(STALE.into());
        }
        // Recording can settle native instances, pass settings or keys.
        // Verify those side effects on a private editor before publication.
        let mut next = editor.clone();
        next.record_link("sync", scene.clone());
        let step = next.history.undo.last().ok_or("Missing link undo step")?;
        if next.scene != scene || step.before != source.scene || step.after != scene {
            return Err("Recording would change unreviewed scene data".into());
        }
        let applied = events::Events::after(&receipt, step);
        validate_baseline(&self.link)?;
        batch.publish()?;
        *editor = next;
        self.link = link;
        self.events = applied;
        self.dirty = !receipt.deferred.is_empty();
        Ok(receipt)
    }

    /// Undo only this session's last transfer, never another gesture.
    /// Retain all published files and disconnect. Reconcile from the
    /// restored link before accepting any more notifications.
    pub fn rollback(&mut self, editor: &mut Editor, receipt: &Receipt) -> Result<()> {
        self.ensure_editor_thread()?;
        let expired = "The transfer is no longer the latest unchanged history step";
        editor.ensure_link_idle()?;
        let step = editor.history.undo.last().ok_or(expired)?;
        if receipt.revision != self.link.revision
            || editor.history.undo_fold.is_some()
            || editor.history_mark() != step.mark
            || !self.events.matches(&receipt.id, step)
            || editor.scene.items.stamp() != step.after.items.stamp()
            || editor.scene != step.after
            || Link::selected(&editor.scene)? != self.link
        {
            return Err(expired.into());
        }
        let mut restored = editor.clone();
        restored.dispatch(crate::Command::Undo)?;
        if restored.scene != step.before
            || restored
                .history
                .redo
                .last()
                .is_none_or(|last| last.mark != step.mark)
        {
            return Err("Could not verify restoration of the original Operandi scene".into());
        }
        let link = Link::selected(&restored.scene)?;
        self.disconnect();
        self.events = events::Events::default();
        self.link = link;
        *editor = restored;
        Ok(())
    }
}

impl Review {
    fn choices(&self, choices: &[(Channel, Choice)]) -> Result<BTreeMap<Channel, Side>> {
        if choices.is_empty() || choices.len() > Channel::ALL.len() {
            return Err("Choose one or more distinct changed channels".into());
        }
        let mut sources = BTreeMap::new();
        for &(channel, choice) in choices {
            let side = match (self.change(channel), choice) {
                (Change::Edited(side), Choice::Transfer)
                | (Change::BothEdited | Change::EditedByNonOwner(_), Choice::Resolve(side)) => side,
                (Change::Clean, _) => return Err(format!("{} is unchanged", channel.name())),
                (Change::Edited(_), _) => return Err("Only resolve reviewed conflicts".into()),
                _ => return Err(format!("Choose which {} edit to keep", channel.name())),
            };
            if sources.insert(channel, side).is_some() {
                return Err(format!("Repeated channel {}", channel.name()));
            }
        }
        Ok(sources)
    }

    fn prepare(mut self, sources: BTreeMap<Channel, Side>) -> Result<Prepared> {
        let mut scene = self.source.scene.clone();
        if let Some(checkpoint) = &self.checkpoint {
            validate_baseline(checkpoint)?;
            checkpoint.save(&mut scene)?;
        }
        scene.next_id = scene.next_id.max(self.source.next_item_id);
        let mut reports = Vec::new();
        // Receive first. A send stages the next object, which cannot be
        // read back from disk until the complete batch is published.
        for side in [Side::Layout, Side::Operandi] {
            self.source.check()?;
            let mut request = Request {
                action: if side == Side::Layout {
                    "receive"
                } else {
                    "send"
                },
                channels: Vec::new(),
                replace: false,
                // A paired receipt reports only the final linked pair.
                // Intermediate paths can point at a superseded copy.
                include_status: self.checkpoint.is_none(),
                file: Path::new(""),
                shot: None,
            };
            for (&channel, &source) in &sources {
                if source == side {
                    request.channels.push(channel.name().to_owned());
                    request.replace |= !matches!(self.change(channel), Change::Edited(_));
                }
            }
            if !request.channels.is_empty() {
                reports.push(update(&mut scene, &request, &mut self.batch)?);
            }
        }
        let link = Link::selected(&scene)?;
        // A receive must not have altered an outgoing channel. Check the
        // exact reviewed sender's fingerprint in both directions.
        for (&channel, &side) in &sources {
            let key = channel.name();
            let (actual, reviewed) = match side {
                Side::Operandi => (&link.local, &self.local),
                Side::Layout => (&link.remote, &self.remote),
            };
            if actual[key] != reviewed[key] {
                return Err(STALE.into());
            }
        }
        scene.validate()?;
        let deferred = self
            .changes
            .into_iter()
            .filter(|(channel, change)| *change != Change::Clean && !sources.contains_key(channel))
            .collect();
        let receipt = Receipt {
            id: identity::unique(),
            revision: link.revision,
            sources,
            deferred,
            reports,
        };
        Ok(Prepared {
            source: self.source,
            scene,
            batch: self.batch,
            link,
            receipt,
        })
    }
}
