//! Manual LWO3 exchange. The scene holds both baselines because a Layout
//! save and an Operandi export need not encode the same channel identically.
//! A send creates a new revision, never replacing a live object or shot.
use super::{ExportReport, lw_object, lw_receive, lw_stage, lwo_write};
use crate::{Editor, Result, Scene};
pub(super) use operandi_files::digest::sha256_hex as digest;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub mod command;
pub(super) mod disk;
mod identity;
mod ownership;
#[cfg(test)]
mod probe;
pub mod sync;
#[cfg(test)]
mod tests;

const CHANNELS: [&str; 5] = ["geometry", "uv", "weights", "morphs", "materials"];
type Hashes = BTreeMap<String, String>;

#[derive(Serialize, Deserialize, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
struct Link {
    token: String,
    ids: Vec<u64>,
    pivots: Vec<glam::DVec3>,
    object: PathBuf,
    shot: Option<PathBuf>,
    targets: Vec<String>,
    local: Hashes,
    remote: Hashes,
    native_materials: String,
    revision: u64,
    #[serde(
        default,
        deserialize_with = "ownership::read",
        skip_serializing_if = "BTreeMap::is_empty"
    )]
    channel_state: BTreeMap<String, ownership::ChannelState>,
    axis: u8,
}

struct Request<'a> {
    action: &'a str,
    file: &'a Path,
    shot: Option<&'a Path>,
    channels: Vec<String>,
    replace: bool,
    include_status: bool,
}

fn channels(text: &str) -> Result<Vec<String>> {
    let names: BTreeSet<_> = text.split(',').map(str::trim).collect();
    if !names.iter().all(|c| CHANNELS.contains(c)) {
        return Err(format!("Choose channels from {}", CHANNELS.join(", ")));
    }
    Ok(names.into_iter().map(String::from).collect())
}

impl Editor {
    pub(in crate::interchange) fn ensure_link_idle(&self) -> Result<()> {
        if !self.backup_ready() || self.session.has_active_task() {
            return Err("Finish the active tool or selection before transferring".into());
        }
        Ok(())
    }

    /// UIC-96, UIC-225. Commit the validated scene in one step. Undo
    /// restores the previous link without deleting any published copies.
    pub fn lwo_link(
        &mut self,
        action: &str,
        file: &Path,
        shot: Option<&Path>,
        fields: &str,
        replace: bool,
    ) -> Result<String> {
        self.ensure_link_idle()?;
        if matches!(action, "sceneCopy" | "rigCopy") {
            if replace {
                return Err("A scene copy requires a new sibling filename".into());
            }
            let original = shot.ok_or("Choose the original LWSC 8 shot")?;
            if action == "rigCopy" {
                let saved = super::lws::save_rig_copy(&self.scene, original, file)?;
                if saved.items == 0 {
                    return Ok("No changes to selected rig controls. No file written".into());
                }
                return Ok(format!(
                    "Saved selected rig edits to {}. Motion channels changed {}. Setup vectors changed {}. Morph amounts changed {}. Source objects unchanged.",
                    file.display(),
                    saved.channels,
                    saved.rest_vectors,
                    saved.morphs
                ));
            }
            let saved = super::lws::save_layout_copy(&self.scene, original, file)?;
            if saved.items == 0 {
                return Ok("No changes to selected transforms. No file written".into());
            }
            let mut message = format!(
                "Saved selected transforms to {}. Motion channels changed {}. Pivot positions changed {}.",
                file.display(),
                saved.channels,
                saved.pivots
            );
            if saved.folded > 0 {
                message.push_str(" Pivot rotation converted to static rotation and scale.");
            }
            return Ok(message);
        }
        let request = Request {
            action,
            file,
            shot,
            channels: if matches!(action, "sampledRig" | "owners") {
                Vec::new()
            } else {
                channels(fields)?
            },
            replace,
            include_status: true,
        };
        let mut scene = self.scene.clone();
        scene.next_id = scene.next_id.max(self.next_item_id);
        let mut batch = disk::Batch::default();
        let message = match action {
            "create" | "import" => start(&mut scene, &request, &mut batch)?,
            "owners" | "ownOperandi" | "ownLayout" | "shareOwnership" => {
                ownership::manage(&mut scene, &request)?
            }
            "sampledRig" => {
                if replace {
                    return Err("A sampled skeleton imports a new assembly only".into());
                }
                super::lws::import_sampled(
                    self,
                    &mut scene,
                    shot.ok_or("Choose the original sampled shot")?,
                    file,
                    &mut batch,
                )?
            }
            "send" | "receive" | "status" | "reconnect" | "checkpoint" | "detach" => {
                update(&mut scene, &request, &mut batch)?
            }
            _ => {
                return Err("Unknown LWO Link action".into());
            }
        };
        if matches!(action, "status" | "owners")
            || scene.items == self.scene.items && scene.shader_tree == self.scene.shader_tree
        {
            return Ok(message);
        }
        scene.validate()?;
        batch.publish()?;
        self.record_link(action, scene);
        Ok(message)
    }

    pub(in crate::interchange) fn record_link(&mut self, action: &str, scene: Scene) {
        self.next_item_id = self.next_item_id.max(scene.next_id);
        let before = std::mem::replace(&mut self.scene, scene);
        self.record(format!("LWO Link {action}"), before);
    }
}

fn export(scene: &Scene, link: &Link) -> Result<(Vec<u8>, Vec<String>)> {
    let mut copy = scene.clone();
    let mut ordered = Vec::new();
    for (&id, &pivot) in link.ids.iter().zip(&link.pivots) {
        let mut item = scene.item(id).ok_or("Missing linked mesh")?.clone();
        if !item.is_mesh()
            || item.instance_of.is_some()
            || item.mesh_stack.is_some()
            || item.reference.is_some()
            || item.multires.is_some()
            || item.is_locked()
        {
            return Err(format!(
                "{} must be an unlocked, editable mesh without a Mesh Stack",
                item.name
            ));
        }
        item.transform = Default::default();
        item.transform.translation = pivot;
        item.transform_stack = None;
        item.parent = None;
        ordered.push(item);
    }
    ordered.extend(scene.items.iter().filter(|i| !i.is_mesh()).cloned());
    copy.items = ordered.into();
    let mut report = ExportReport::default();
    let bytes = lwo_write::write(&copy, &mut report, lwo_write::Places::World, true)?;
    if report.polygons
        != link
            .ids
            .iter()
            .filter_map(|&i| scene.item(i))
            .map(|i| i.mesh.faces.len())
            .sum::<usize>()
    {
        return Err("Cannot link a mesh with omitted polygons".into());
    }
    Ok((bytes, report.notes))
}

fn start(scene: &mut Scene, r: &Request<'_>, batch: &mut disk::Batch) -> Result<String> {
    let create = r.action == "create";
    let object = disk::path(r.file, "lwo")?;
    if create && r.shot.is_some() {
        return Err("Load the new object into a shot before attaching the shot".into());
    }
    let raw = if create {
        None
    } else {
        Some(batch.read(&object)?)
    };
    let ids = if create {
        scene.picked_items()
    } else {
        lw_receive::add(scene, &object, raw.as_deref().ok_or("Missing source")?)?
    };
    let mut link = Link::new(scene, ids, object, create)?;
    let (bytes, notes) = export(scene, &link)?;
    link.native_materials = lw_receive::fingerprint(scene, &link.ids)?;
    link.local = lw_object::inspect(&bytes)?;
    link.remote = if let Some(raw) = raw {
        lw_object::merge(&raw, &bytes, &["geometry".into()])?;
        lw_object::inspect(&raw)?
    } else {
        batch.add(link.object.clone(), bytes)?;
        link.local.clone()
    };
    if let Some(shot) = r.shot {
        link.attach(shot, batch)?;
    }
    link.save(scene)?;
    Ok(format!(
        "Linked {} layers at {}. {}",
        link.ids.len(),
        link.object.display(),
        if create {
            notes.join(". ")
        } else {
            "Select a linked mesh to update".into()
        }
    ))
}

struct LocalObject {
    bytes: Vec<u8>,
    notes: Vec<String>,
    local: Hashes,
    native_only: bool,
}

impl Link {
    fn inspect_local(&self, scene: &Scene, remote: &Hashes) -> Result<LocalObject> {
        let (bytes, notes) = export(scene, self)?;
        let mut local = lw_object::inspect(&bytes)?;
        let native = lw_receive::fingerprint(scene, &self.ids)?;
        let native_only = self.native_materials != native
            && local.get("materials") == self.local.get("materials");
        // An edit that cannot travel in LWO3 still blocks an incoming
        // material update. Keep the file baselines independent of this guard.
        if native_only {
            local.insert("materials".into(), format!("native-{native}"));
        }
        if local.get("topology") != self.local.get("topology")
            || remote.get("topology") != self.remote.get("topology")
        {
            return Err(
                "Topology, point order or layer identity changed. Create a separate link".into(),
            );
        }
        Ok(LocalObject {
            bytes,
            notes,
            local,
            native_only,
        })
    }
}

fn update(scene: &mut Scene, r: &Request<'_>, batch: &mut disk::Batch) -> Result<String> {
    if r.action == "detach" {
        return identity::detach(scene);
    }
    let mut link = Link::selected(scene)?;
    disk::path(&link.object, "lwo")?;
    let file = if r.file.as_os_str().is_empty() {
        link.object.clone()
    } else {
        disk::path(r.file, "lwo")?
    };
    if file != link.object && !matches!(r.action, "reconnect" | "checkpoint") {
        return Err("Different object. Reconnect a matching copy first".into());
    }
    let raw = batch.read(&file)?;
    let remote = lw_object::inspect(&raw)?;
    if r.action == "reconnect" {
        if remote != link.remote {
            return Err("Reconnect needs a copy matching the last linked revision".into());
        }
        link.object = file;
        if link.shot.is_some() && r.shot.is_none() {
            return Err("Choose the matching shot too".into());
        }
        if let Some(shot) = r.shot {
            link.attach(shot, batch)?;
        }
        link.save(scene)?;
        return Ok(format!("Reconnected {}", link.object.display()));
    }
    let LocalObject {
        bytes,
        notes,
        local,
        native_only,
    } = link.inspect_local(scene, &remote)?;
    if r.action == "checkpoint" {
        link.checkpoint(&file, r.shot, batch)?;
        link.save(scene)?;
        return Ok(format!(
            "Checkpoint linked. {}",
            link.status(&local, &remote)
        ));
    }
    let shot = r.shot.map(Path::to_owned).or_else(|| link.shot.clone());
    if let Some(path) = &shot {
        link.attach(path, batch)?;
    }
    if r.action == "status" {
        return Ok(link.status(&local, &remote));
    }
    let sending = r.action == "send";
    let changed = link.changes(r, &local, &remote)?;
    if changed.is_empty() {
        if r.shot.is_some() {
            link.save(scene)?;
        }
        return Ok(format!("No changes. {}", link.status(&local, &remote)));
    }
    let material_edit = changed.iter().any(|k| k == "materials");
    if sending && material_edit && native_only {
        return Err(
            "Local shader edits have no LWO3 representation. Send other channels separately".into(),
        );
    }
    let (after_local, after_remote) = if sending {
        if changed.iter().any(|k| k == "materials")
            && notes.iter().any(|note| {
                note.contains("unsupported") && !note.contains("No archived LWO3 surface")
                    || note.contains("omitted from conversion")
            })
        {
            return Err(
                "Cannot safely replace a linked network with an approximate conversion".into(),
            );
        }
        let merged = lw_object::merge(&raw, &bytes, &changed)?;
        let hashes = lw_object::inspect(&merged)?;
        link.stage(merged, batch)?;
        (local, hashes)
    } else {
        // Both manual and paired receives reach this point. Recording
        // would propagate the mesh to instances outside the selected link.
        if scene
            .items
            .iter()
            .any(|i| i.instance_of.is_some_and(|id| link.ids.contains(&id)))
        {
            return Err("Receiving would change an unlinked mesh instance".into());
        }
        // Apply the same named-map and material dependency checks in both directions.
        lw_object::merge(&bytes, &raw, &changed)?;
        lw_receive::apply(scene, &link.ids, &file, &changed, &raw)?;
        let (result, _) = export(scene, &link)?;
        (lw_object::inspect(&result)?, remote)
    };
    if material_edit {
        link.native_materials = lw_receive::fingerprint(scene, &link.ids)?;
    }
    for key in &changed {
        for (base, current) in [
            (&mut link.local, &after_local),
            (&mut link.remote, &after_remote),
        ] {
            base.insert(
                key.clone(),
                current.get(key).ok_or("Missing channel revision")?.clone(),
            );
        }
    }
    link.advance(&changed)?;
    link.save(scene)?;
    let verb = if sending { "Sent" } else { "Received" };
    let mut summary = format!("{verb} {}.", changed.join(", "));
    if r.include_status {
        summary.push(' ');
        summary.push_str(&link.status(&after_local, &after_remote));
    }
    if !sending && material_edit {
        summary.push_str(" Surface values are approximate. The scene smoothing angle stays local.");
    }
    if sending && material_edit {
        append_notes(&mut summary, &notes);
    }
    Ok(summary)
}

fn append_notes(summary: &mut String, notes: &[String]) {
    for note in notes.iter().map(|n| n.trim()).filter(|n| !n.is_empty()) {
        summary.push(' ');
        summary.push_str(note);
        if !note.ends_with(['.', '?', '!']) {
            summary.push('.');
        }
    }
}

impl Link {
    fn changes(&self, r: &Request<'_>, local: &Hashes, remote: &Hashes) -> Result<Vec<String>> {
        let mut out = Vec::new();
        for k in &r.channels {
            let a = self.local.get(k) != local.get(k);
            let b = self.remote.get(k) != remote.get(k);
            let (src, dst) = if r.action == "send" { (a, b) } else { (b, a) };
            if !r.replace
                && matches!(
                    self.change(k, local, remote, None),
                    sync::Change::EditedByNonOwner(_)
                )
            {
                return Err(format!(
                    "{k} changed outside its owner. Review channel ownership and explicitly resolve the conflict"
                ));
            }
            if dst && !r.replace {
                return Err(format!(
                    "{k} changed on the receiving side. Review status or explicitly replace that channel"
                ));
            }
            if src || dst {
                out.push(k.clone());
            }
        }
        Ok(out)
    }

    fn status(&self, local: &Hashes, remote: &Hashes) -> String {
        let mut detail = Vec::new();
        for k in CHANNELS {
            let who = match self.change(k, local, remote, None) {
                sync::Change::BothEdited => "conflict",
                sync::Change::EditedByNonOwner(sync::Side::Operandi) => {
                    "conflict, Layout owns this channel"
                }
                sync::Change::EditedByNonOwner(sync::Side::Layout) => {
                    "conflict, Operandi owns this channel"
                }
                sync::Change::Edited(sync::Side::Operandi) => "Operandi",
                sync::Change::Edited(sync::Side::Layout) => "Layout",
                sync::Change::Clean => continue,
            };
            detail.push(format!("{k} ({who})"));
        }
        format!(
            "Revision {}. {}{} — {}. Transforms, rig and animation stay in the shot.",
            self.revision,
            self.object.display(),
            self.shot
                .as_ref()
                .map(|p| format!(" + {}", p.display()))
                .unwrap_or_default(),
            if detail.is_empty() {
                "up to date".into()
            } else {
                detail.join(", ")
            }
        )
    }
}
