//! Explicit, one-use review of an original LWSC 8 item. Operandi owns
//! the native document, Layout owns the chosen shot. Neither an event nor
//! a saved tag can supply a path or trigger an edit.
use super::*;
use crate::Editor;
use crate::interchange::lw_link::sync::{Change, Side};
use state::{Policy, State, Tracks, ValuesAt};

mod projection;
mod proof;
mod state;
#[cfg(test)]
mod tests;

pub(in crate::interchange::lws) const TAG: &str = "LWS.SHOT.v1";

const NAMES: [&str; 3] = ["transforms", "rig", "animation"];
const TRANSFORMS: usize = 0;
const RIG: usize = 1;
const ANIMATION: usize = 2;
const EXPIRED: &str = "The shot review expired. Check the selected original and its shot again";
const SELECT: &str = "Select one original item from an opened LWSC 8 scene";

pub(in crate::interchange::lws) fn remember(
    shot: &mut LayoutShot<'_>,
    turn: DMat3,
    volatile: &[usize],
) -> Result<()> {
    state::remember(shot, turn, volatile)
}

/// A completed comparison. Drop it to cancel. Applying a choice consumes
/// the comparison even on failure, and never writes the reviewed source.
pub struct ShotReview {
    path: PathBuf,
    document: crate::DocumentToken,
    scene: Scene,
    mark: u64,
    next_item_id: u64,
    base: State,
    remote: State,
    local: ValuesAt,
    changes: [Change; 3],
}

fn ready(editor: &Editor) -> Result<()> {
    editor.ensure_link_idle()?;
    if editor.history.undo_fold.is_some() || editor.scene.animation.setup {
        return Err("Finish the current edit and exit Setup before reviewing shot channels".into());
    }
    Ok(())
}

impl ShotReview {
    pub fn check(editor: &Editor, path: &Path) -> Result<Self> {
        ready(editor)?;
        let scene = &editor.scene;
        let [id] = scene.selected_items()[..] else {
            return Err(SELECT.into());
        };
        let item = scene.item(id).ok_or(SELECT)?;
        let origin = owner(item).ok_or(OWNER)?;
        if item.is_locked() || item.instance_of.is_some() || item.reference.is_some() {
            return Err("Select an unlocked original item for shot review".into());
        }
        scene.validate()?;
        let path = disk::path(path, "lws")?;
        let mut batch = disk::Batch::default();
        let raw = batch.read(&path)?;
        let shot = read_layout_2025(&raw, &path)?;
        if shot.items.get(&origin.layout) != Some(&id) {
            return Err(STALE.into());
        }
        let remote = State::remote(&shot, id)?;
        let base = match State::read(item)? {
            Some(state) => state,
            // Legacy documents can acquire their baselines only from the
            // complete, byte-identical shot and object revision they opened.
            None if origin == remote.origin => remote.clone(),
            None => return Err("First check the unchanged original shot and assign a channel owner to record its baselines".into()),
        };
        let slots = shot.slots.get(&origin.layout).ok_or(STALE)?;
        let before = Motion::new(&shot.scene, id)?;
        let current = Motion::new(scene, id)?;
        before.same_basis(&current)?;
        let axes = Axes::new(io_options().file_to_scene());
        let local = ValuesAt::read(&current, slots, &axes)?;
        base.compatible(&remote, &local)?;
        base.tracks.guard_motion(&before, &current, slots, &axes)?;
        validate_members(scene, &shot, &origin)?;
        if base.tracks.joint || base.tracks.morph {
            rig::validate_revision(&shot, scene, &[id], &origin.revision)?;
        }
        let changes = std::array::from_fn(|i| {
            let previous = &base.channels[i];
            Change::detect(
                previous.local != local.local[i],
                previous.remote != remote.channels[i].remote
                    && (i != ANIMATION || base.animation != remote.animation),
                previous.policy.side(),
            )
        });
        for (file, hash) in shot.dependencies {
            batch.watch(&file, hash)?;
        }
        batch.publish()?;
        Ok(Self {
            path,
            document: editor.identities.document_token(),
            scene: scene.clone(),
            mark: editor.history_mark(),
            next_item_id: editor.next_item_id,
            base,
            remote,
            local,
            changes,
        })
    }

    pub fn summary(&self) -> String {
        let id = &self.base.origin;
        let item = self
            .scene
            .item(id.native)
            .map(|i| i.name.as_str())
            .unwrap_or_default();
        let mut lines = vec![format!(
            "{item} ({:08X}) — {}",
            id.layout,
            self.path.display()
        )];
        for (i, name) in NAMES.iter().enumerate() {
            let c = &self.base.channels[i];
            let owner = c.policy.side().map_or("Shared", side_name);
            let status = match self.changes[i] {
                Change::Clean if !self.base.tracks.supports(i) => {
                    "no supported controls".to_owned()
                }
                Change::Clean => "up to date".to_owned(),
                Change::Edited(side) => format!("{} edited", side_name(side)),
                Change::BothEdited => "conflict, both edited".to_owned(),
                Change::EditedByNonOwner(side) => {
                    format!("conflict, {} edited outside ownership", side_name(side))
                }
            };
            lines.push(format!(
                "{name} — {owner}, revision {} — {status}",
                c.revision
            ));
        }
        lines.join("\n")
    }

    fn choices(&self, send: &str, receive: &str, resolve: bool) -> Result<[Option<Side>; 3]> {
        let mut sources = [None; 3];
        let mut conflict = false;
        for (text, side) in [(send, Side::Operandi), (receive, Side::Layout)] {
            for index in names(text)? {
                let name = NAMES[index];
                if sources[index].replace(side).is_some() {
                    return Err(format!("Choose only one source for {name}"));
                }
                match self.changes[index] {
                    Change::Clean => return Err(format!("{name} is unchanged")),
                    Change::Edited(who) if side != who => {
                        return Err(format!("Choose {} for {name}", side_name(who)));
                    }
                    Change::Edited(_) => {}
                    _ if !resolve => {
                        return Err(format!(
                            "Choose which {name} edit to keep and use Resolve Conflicts and Apply"
                        ));
                    }
                    _ => conflict = true,
                }
            }
        }
        if sources.iter().all(Option::is_none) {
            return Err("List the changed shot channels under their sources".into());
        }
        if resolve && !conflict {
            return Err("Use Apply Selected for changes without a conflict".into());
        }
        Ok(sources)
    }

    // The new parse includes every object digest. The batch pins all the
    // bytes through the final check immediately before publication.
    fn reread(&self, editor: &Editor, path: &Path, batch: &mut disk::Batch) -> Result<Vec<u8>> {
        ready(editor)?;
        if self.path.as_os_str() != path.as_os_str()
            || self.document != editor.identities.document_token()
            || self.mark != editor.history_mark()
            || self.next_item_id != editor.next_item_id
            || self.scene.items.stamp() != editor.scene.items.stamp()
            || self.scene != editor.scene
        {
            return Err(EXPIRED.into());
        }
        batch.read(&disk::path(path, "lws")?)
    }

    fn reopen<'a>(&self, batch: &mut disk::Batch, raw: &'a [u8]) -> Result<LayoutShot<'a>> {
        let shot = read_layout_2025(raw, &self.path)?;
        if self.remote != State::remote(&shot, self.base.origin.native)? {
            return Err(EXPIRED.into());
        }
        for (file, hash) in &shot.dependencies {
            batch.watch(file, hash.clone())?;
        }
        Ok(shot)
    }

    /// Set ownership without acknowledging any content change.
    pub fn assign(
        mut self,
        editor: &mut Editor,
        path: &Path,
        channels: &str,
        side: Option<Side>,
    ) -> Result<String> {
        let chosen = names(channels)?;
        if chosen.is_empty() {
            return Err("List the shot channels to assign".into());
        }
        let mut batch = disk::Batch::default();
        let raw = self.reread(editor, path, &mut batch)?;
        self.reopen(&mut batch, &raw)?;
        let mut changed = Vec::new();
        let policy = match side {
            Some(Side::Operandi) => Policy::Operandi,
            Some(Side::Layout) => Policy::Layout,
            None => Policy::Shared,
        };
        for i in chosen {
            if !self.base.tracks.supports(i) {
                return Err(format!("This item has no supported {} controls", NAMES[i]));
            }
            let entry = &mut self.base.channels[i];
            if entry.policy != policy {
                entry.policy = policy;
                entry.advance()?;
                changed.push(NAMES[i]);
            }
        }
        let item = self.scene.item(self.base.origin.native).ok_or(OWNER)?;
        if changed.is_empty() && State::read(item)?.is_some() {
            return Ok("Shot owners unchanged".into());
        }
        let mut scene = self.scene.clone();
        self.base.save(&mut scene)?;
        self.commit(editor, scene, batch)?;
        if changed.is_empty() {
            return Ok("Recorded shot channel history. Check again before transferring".into());
        }
        Ok(format!(
            "{} owns {}. Check again before transferring",
            side.map_or("Either app", side_name),
            changed.join(", ")
        ))
    }

    pub fn apply(
        mut self,
        editor: &mut Editor,
        path: &Path,
        send: &str,
        receive: &str,
        resolve: bool,
    ) -> Result<String> {
        let choices = self.choices(send, receive, resolve)?;
        let mut batch = disk::Batch::default();
        let raw = self.reread(editor, path, &mut batch)?;
        let shot = self.reopen(&mut batch, &raw)?;
        let id = self.base.origin.native;
        let tracks = self.base.tracks;
        let mut native = self.scene.clone();
        let incoming = choices.map(|side| side == Some(Side::Layout));
        let outgoing = choices.map(|side| side == Some(Side::Operandi));
        tracks.project(&shot.scene, &mut native, id, incoming)?;
        if incoming[TRANSFORMS] || incoming[ANIMATION] {
            projection::verify_drivers(&shot, &native, id, path)?;
        }
        let mut message = Vec::new();
        if incoming.contains(&true) {
            message.push(format!("Received {}.", receive.trim()));
        }
        let final_shot = if outgoing.contains(&true) {
            let mut candidate = shot.scene.clone();
            tracks.project(&self.scene, &mut candidate, id, outgoing)?;
            let target = disk::shot_sibling(path)?;
            let (bytes, remote) = projection::stage(&shot, &candidate, id, &target, tracks)?;
            if bytes != raw {
                message.push(format!(
                    "Sent {} to {}. Choose that shot next.",
                    send.trim(),
                    target.display()
                ));
                batch.add(target, bytes)?;
            } else {
                message.push("Matching shot values acknowledged. No copy needed.".into());
            }
            remote
        } else {
            self.remote.clone()
        };
        let local = ValuesAt::read(
            &Motion::new(&native, id)?,
            &shot.slots[&self.base.origin.layout],
            &Axes::new(io_options().file_to_scene()),
        )?;
        self.base.compatible(&final_shot, &local)?;
        for (i, choice) in choices.into_iter().enumerate() {
            let after = &final_shot.channels[i];
            let expected = if incoming[i] {
                &self.remote.channels[i].local
            } else {
                &self.local.local[i]
            };
            if &local.local[i] != expected
                || !outgoing[i] && after.remote != self.remote.channels[i].remote
            {
                return Err("This transfer would affect an unselected shot channel".into());
            }
            if choice.is_some() {
                if i == ANIMATION {
                    self.base.animation.clone_from(&final_shot.animation);
                }
                let entry = &mut self.base.channels[i];
                entry.local.clone_from(&local.local[i]);
                entry.remote.clone_from(&after.remote);
                entry.advance()?;
            }
        }
        self.base.save(&mut native)?;
        self.commit(editor, native, batch)?;
        Ok(message.join(" "))
    }

    // UIC-96, UIC-225. File publication follows validation of the exact
    // native undo step. Do not auto-key an already keyed incoming pose.
    fn commit(&self, editor: &mut Editor, scene: Scene, batch: disk::Batch) -> Result<()> {
        scene.validate()?;
        let mut next = editor.clone();
        let quiet = std::mem::replace(&mut next.anim.quiet, true);
        next.record_link("shot", scene.clone());
        next.anim.quiet = quiet;
        let step = next.history.undo.last().ok_or("Missing shot undo step")?;
        if next.scene != scene || step.before != self.scene || step.after != scene {
            return Err("Recording would change unreviewed scene data".into());
        }
        batch.publish()?;
        *editor = next;
        Ok(())
    }
}

fn validate_members(scene: &Scene, shot: &LayoutShot<'_>, origin: &Owner) -> Result<()> {
    if scene.animation.rig.pieces != shot.scene.animation.rig.pieces
        || scene.time.rate != shot.scene.time.rate
    {
        return Err(
            "The frame rate or controller reconstruction changed. Open a fresh shot".into(),
        );
    }
    for (&layout, &id) in &shot.items {
        let native = scene.item(id).ok_or(STALE)?;
        let tag = owner(native).ok_or(STALE)?;
        let file = shot.scene.item(id).ok_or(STALE)?;
        if tag.layout != layout
            || tag.revision != origin.revision
            || tag.up != origin.up
            || native.parent != file.parent
            || native.is_joint() != file.is_joint()
            || native.is_mesh() != file.is_mesh()
        {
            return Err(STALE.into());
        }
    }
    projection::same_skins(shot, scene)
}

fn side_name(side: Side) -> &'static str {
    if side == Side::Operandi {
        "Operandi"
    } else {
        "Layout"
    }
}

fn names(text: &str) -> Result<Vec<usize>> {
    if text.trim().is_empty() {
        return Ok(Vec::new());
    }
    let mut names = Vec::new();
    for word in text.split(',').map(str::trim) {
        let index = NAMES
            .iter()
            .position(|&n| n == word)
            .ok_or("Use transforms, rig or animation")?;
        if names.contains(&index) {
            return Err(format!("Repeated shot channel {word}"));
        }
        names.push(index);
    }
    Ok(names)
}
