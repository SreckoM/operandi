//! Deformed VDB Volumes (volume_stack.rs in the core), worked out in the
//! background per item, the way splat_cache.rs does it for Gaussian
//! Splats: while a newer deformation field is being made the last one
//! stays shown, and a drag of a deformer's value runs one field at a time,
//! always for its latest value. The voxels themselves are never copied:
//! the field only says where each point of the deformed volume was.
use glam::{DMat4, DVec3};
use operandi_core::mesh_stack::OpStatus;
use operandi_core::volume::Volume;
use operandi_core::volume_bricks::Bricks;
use operandi_core::volume_stack::{DeformField, VolumeDrive};
use std::collections::BTreeMap;
use std::sync::{Arc, mpsc};

/// What a field was made for: the read voxels (by address), where their
/// box sits in the item, and what moves it.
#[derive(Clone)]
struct Key {
    at: usize,
    placement: DMat4,
    dims: DVec3,
    drive: VolumeDrive,
}

impl Key {
    fn same(&self, other: &Key) -> bool {
        self.at == other.at
            && self.placement == other.placement
            && self.dims == other.dims
            && self.drive.same(&other.drive)
    }
}

struct Done {
    field: Arc<DeformField>,
    statuses: Vec<OpStatus>,
}

#[derive(Default)]
struct Entry {
    made_for: Option<Key>,
    shown: Option<Arc<DeformField>>,
    statuses: Vec<OpStatus>,
    /// Why the item's drive couldn't be made (a missing proxy).
    problem: Option<String>,
    running: Option<(Key, mpsc::Receiver<Done>)>,
    /// The newest key asked for while one was running.
    queued: Option<Key>,
    used: u64,
}

#[derive(Default)]
pub struct VolumeDeforms {
    entries: BTreeMap<u64, Entry>,
    frame: u64,
}

impl VolumeDeforms {
    /// Start a new frame: collect finished fields. True when one did.
    pub fn poll(&mut self) -> bool {
        self.frame += 1;
        let frame = self.frame;
        let mut changed = false;
        for entry in self.entries.values_mut() {
            let Some((key, rx)) = &entry.running else {
                continue;
            };
            match rx.try_recv() {
                Ok(done) => {
                    entry.made_for = Some(key.clone());
                    entry.shown = Some(done.field);
                    entry.statuses = done.statuses;
                    entry.running = None;
                    // Fresh: kept until it has been asked for again.
                    entry.used = frame;
                    changed = true;
                }
                Err(mpsc::TryRecvError::Empty) => continue,
                Err(mpsc::TryRecvError::Disconnected) => {
                    entry.running = None;
                    entry.statuses = vec![OpStatus::Failed("Deforming the volume stopped".into())];
                    changed = true;
                }
            }
            if let Some(key) = entry.queued.take() {
                start(entry, key);
            }
        }
        self.entries
            .retain(|_, e| e.running.is_some() || e.used + 2 >= frame);
        changed
    }

    /// Whether a field is being worked out (the app keeps repainting).
    pub fn running(&self) -> bool {
        self.entries.values().any(|e| e.running.is_some())
    }

    /// Item `item`'s deformation field for `bricks` shown by `volume` as
    /// `drive` moves it: the last one made while a newer one runs, `None`
    /// when nothing moves it (or before the first is made).
    pub fn field(
        &mut self,
        item: u64,
        bricks: &Arc<Bricks>,
        volume: &Volume,
        drive: Result<Option<VolumeDrive>, String>,
    ) -> Option<Arc<DeformField>> {
        let frame = self.frame;
        let at = Arc::as_ptr(bricks) as usize;
        let drive = match drive {
            Ok(Some(d)) if d.is_empty() => {
                self.entries.remove(&item);
                return None;
            }
            Ok(Some(d)) => d,
            // A linked result is still being worked out: keep what shows.
            Ok(None) => {
                let entry = self.entries.entry(item).or_default();
                entry.used = frame;
                return entry.shown.clone();
            }
            Err(e) => {
                let entry = self.entries.entry(item).or_default();
                entry.used = frame;
                entry.problem = Some(e);
                entry.shown = None;
                entry.made_for = None;
                return None;
            }
        };
        let key = Key {
            at,
            placement: volume.box_to_item(bricks),
            dims: bricks.texel_dims(),
            drive,
        };
        let entry = self.entries.entry(item).or_default();
        entry.used = frame;
        entry.problem = None;
        if !entry.made_for.as_ref().is_some_and(|k| k.same(&key)) {
            match &entry.running {
                Some((running, _)) if running.same(&key) => entry.queued = None,
                Some(_) => entry.queued = Some(key),
                None => start(entry, key),
            }
        }
        // A field for other voxels (another file) would bend the wrong box.
        entry
            .shown
            .clone()
            .filter(|_| entry.made_for.as_ref().is_some_and(|k| k.at == at))
    }

    /// The first problem with item `item`'s deformation, for its
    /// Properties tab.
    pub fn problem(&self, item: u64) -> Option<String> {
        let entry = self.entries.get(&item)?;
        entry.problem.clone().or_else(|| {
            entry.statuses.iter().find_map(|s| match s {
                OpStatus::Failed(why) => Some(why.clone()),
                _ => None,
            })
        })
    }

    /// Whether item `item`'s field is being worked out.
    pub fn deforming(&self, item: u64) -> bool {
        self.entries.get(&item).is_some_and(|e| e.running.is_some())
    }

    /// The field last shown for item `item`, without asking for a new one
    /// (its outline and framing box).
    pub fn shown(&self, item: u64) -> Option<&Arc<DeformField>> {
        self.entries.get(&item)?.shown.as_ref()
    }
}

/// Starts working out `key`'s field on its own thread.
fn start(entry: &mut Entry, key: Key) {
    let (tx, rx) = mpsc::channel();
    let job = key.clone();
    let spawned = std::thread::Builder::new()
        .name("Operandi volume deform".into())
        .spawn(move || {
            let cancel = std::sync::atomic::AtomicBool::new(false);
            let Some((field, statuses)) = operandi_core::volume_stack::deformation_field(
                job.placement,
                job.dims,
                &job.drive,
                &cancel,
            ) else {
                return;
            };
            let _ = tx.send(Done {
                field: Arc::new(field),
                statuses,
            });
        });
    match spawned {
        Ok(_) => entry.running = Some((key, rx)),
        Err(e) => {
            entry.statuses = vec![OpStatus::Failed(format!("Can't start deforming: {e}"))];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use operandi_core::volume_bricks::LoadOptions;

    fn bricks() -> Arc<Bricks> {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../fixtures/volumes/sphere.vdb"
        );
        Arc::new(
            operandi_core::volume_bricks::load(std::path::Path::new(path), &LoadOptions::default())
                .unwrap(),
        )
    }

    fn moved_up() -> VolumeDrive {
        let op = operandi_core::mesh_stack::MeshOp {
            name: None,
            id: 1,
            enabled: true,
            // Saved as a version 1 step: no scene, so it runs from its
            // own placement, not an effector item (meshop_effector.rs).
            kind: operandi_core::mesh_stack::OpKind::from_raw(
                "deform.transform.item",
                1,
                serde_json::json!({ "posY": 2.0 }),
            ),
            selection: Vec::new(),
            falloffs: Vec::new(),
            stash: None,
            unplugged: false,
        };
        VolumeDrive {
            proxy: None,
            ops: vec![op],
            inputs: Vec::new(),
        }
    }

    #[test]
    fn a_deformed_volume_shows_its_field_once_made_and_keeps_it_while_unchanged() {
        let mut cache = VolumeDeforms::default();
        let b = bricks();
        let v = Volume::default();
        // Nothing moves it: no field.
        assert!(
            cache
                .field(3, &b, &v, Ok(Some(VolumeDrive::default())))
                .is_none()
        );
        // First ask: none yet while it is made.
        assert!(cache.field(3, &b, &v, Ok(Some(moved_up()))).is_none());
        assert!(cache.deforming(3));
        for _ in 0..20 {
            cache.poll();
        }
        while cache.deforming(3) {
            cache.poll();
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let field = cache.field(3, &b, &v, Ok(Some(moved_up()))).unwrap();
        let [lo, hi] = field.item_bounds();
        // The sphere's bricks (-0.85 to 0.75 m, and a lattice cell around
        // them) moved up 2 m.
        let rest = v.placed_bounds(b.bounds);
        let middle = (rest[0].y + rest[1].y) * 0.5 + 2.0;
        assert!(((lo.y + hi.y) * 0.5 - middle).abs() < 0.01, "{lo} {hi}");
        assert!(!cache.deforming(3), "an unchanged drive starts nothing");
        // A drive that can't be made shows the volume unmoved, with why.
        assert!(
            cache
                .field(3, &b, &v, Err("The proxy mesh is gone".into()))
                .is_none()
        );
        assert_eq!(cache.problem(3).as_deref(), Some("The proxy mesh is gone"));
    }
}
