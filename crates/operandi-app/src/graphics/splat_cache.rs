//! Gaussian splat clouds read in the background (splat_item.rs and
//! splat_cloud.rs in the core): one entry per file and read settings,
//! shared by every item and view that shows it. A capture of a few million
//! splats takes a second or more to read, so it runs on its own thread and
//! the viewport draws the item's box until it is ready; an error is kept so
//! it is shown once, not retried every frame. The floater filter's
//! neighbour distances are worked out the same way, the first time an item
//! turns that filter on.
//!
//! Deformed splats (splat_stack.rs in the core) are worked out the same
//! way, per item: while a newer deformation is being made the last one
//! stays shown, and a drag of a deformer's value runs one deformation at
//! a time, always for its latest value.
use glam::Vec3;
use operandi_core::mesh_stack::OpStatus;
use operandi_core::splat_cloud::SplatCloud;
use operandi_core::splat_deform::Binding;
use operandi_core::splat_item::{ISOLATION_NEIGHBOURS, SplatSource};
use operandi_core::splat_stack::SplatDrive;
use std::collections::BTreeMap;
use std::sync::{Arc, mpsc};

/// Clouds kept read but unused before the oldest is let go.
const KEEP_UNUSED: usize = 2;

/// A read cloud, with the packed arrays the depth sort streams.
pub struct SplatData {
    pub cloud: SplatCloud,
    pub positions: Vec<Vec3>,
    pub radii: Vec<f32>,
}

impl SplatData {
    pub fn new(cloud: SplatCloud) -> Self {
        let positions = cloud.splats.iter().map(|s| s.position).collect();
        let radii = cloud.splats.iter().map(|s| s.radius).collect();
        Self {
            cloud,
            positions,
            radii,
        }
    }

    /// One line for the Properties tab.
    pub fn summary(&self) -> String {
        let c = &self.cloud;
        let shown = c.splats.len();
        let sh = if c.has_sh { ", with SH" } else { "" };
        if c.step > 1 {
            format!(
                "{shown} of {} splats (every {}th){sh}",
                c.total_count, c.step
            )
        } else {
            format!("{shown} splats{sh}")
        }
    }
}

/// Where one source is.
#[derive(Clone)]
pub enum SplatState {
    Loading,
    Ready(Arc<SplatData>),
    Failed(String),
}

type Isolation = Arc<Vec<f32>>;

struct Entry {
    state: SplatState,
    pending: Option<mpsc::Receiver<Result<SplatData, String>>>,
    isolation: Option<Isolation>,
    isolation_pending: Option<mpsc::Receiver<Vec<f32>>>,
    /// The frame it was last asked for (for letting unused ones go).
    used: u64,
}

/// What a deformation job sends back: the deformed splats, how each step
/// ended, and the proxy binding it used (kept for the next one).
struct DeformDone {
    data: Arc<SplatData>,
    statuses: Vec<OpStatus>,
    binding: Option<(Vec<Vec3>, Arc<Binding>)>,
}

/// One item's deformed splats.
#[derive(Default)]
struct DeformEntry {
    /// The read cloud (by address) and drive `shown` was made for.
    made_for: Option<(usize, SplatDrive)>,
    shown: Option<Arc<SplatData>>,
    statuses: Vec<OpStatus>,
    /// Why the item's drive couldn't be made (a missing proxy).
    problem: Option<String>,
    running: Option<(usize, SplatDrive, mpsc::Receiver<DeformDone>)>,
    /// The newest drive asked for while one was running.
    queued: Option<(Arc<SplatData>, SplatDrive)>,
    /// The proxy binding: for which cloud and rest points.
    binding: Option<(usize, Vec<Vec3>, Arc<Binding>)>,
    used: u64,
}

#[derive(Default)]
pub struct SplatCache {
    entries: BTreeMap<SplatSource, Entry>,
    deforms: BTreeMap<u64, DeformEntry>,
    frame: u64,
}

impl SplatCache {
    /// Start a new frame: collect what finished. True when something did
    /// (the views redraw).
    pub fn poll(&mut self) -> bool {
        self.frame += 1;
        let mut changed = false;
        for entry in self.entries.values_mut() {
            if let Some(rx) = &entry.pending {
                match rx.try_recv() {
                    Ok(result) => {
                        entry.state = match result {
                            Ok(d) => SplatState::Ready(Arc::new(d)),
                            Err(e) => SplatState::Failed(e),
                        };
                        entry.pending = None;
                        changed = true;
                    }
                    Err(mpsc::TryRecvError::Empty) => {}
                    Err(mpsc::TryRecvError::Disconnected) => {
                        entry.state = SplatState::Failed("Reading the file stopped".into());
                        entry.pending = None;
                        changed = true;
                    }
                }
            }
            if let Some(rx) = &entry.isolation_pending {
                match rx.try_recv() {
                    Ok(iso) => {
                        entry.isolation = Some(Arc::new(iso));
                        entry.isolation_pending = None;
                        changed = true;
                    }
                    Err(mpsc::TryRecvError::Empty) => {}
                    Err(mpsc::TryRecvError::Disconnected) => entry.isolation_pending = None,
                }
            }
        }
        let frame = self.frame;
        for entry in self.deforms.values_mut() {
            let Some((at, drive, rx)) = &entry.running else {
                continue;
            };
            match rx.try_recv() {
                Ok(done) => {
                    let (at, drive) = (*at, drive.clone());
                    if let Some((rest, b)) = done.binding {
                        entry.binding = Some((at, rest, b));
                    }
                    entry.shown = Some(done.data);
                    entry.statuses = done.statuses;
                    entry.made_for = Some((at, drive));
                    entry.running = None;
                    // Fresh: kept until it has been asked for again, however
                    // many frames the job took.
                    entry.used = frame;
                    changed = true;
                }
                Err(mpsc::TryRecvError::Empty) => continue,
                Err(mpsc::TryRecvError::Disconnected) => {
                    entry.running = None;
                    entry.statuses = vec![OpStatus::Failed("Deforming the splats stopped".into())];
                    changed = true;
                }
            }
            if let Some((data, drive)) = entry.queued.take() {
                start_deform(entry, data, drive);
            }
        }
        self.deforms
            .retain(|_, e| e.running.is_some() || e.used + 2 >= frame);
        let mut unused: Vec<(u64, SplatSource)> = self
            .entries
            .iter()
            .filter(|(_, e)| e.used + 1 < self.frame && e.pending.is_none())
            .map(|(k, e)| (e.used, k.clone()))
            .collect();
        if unused.len() > KEEP_UNUSED {
            unused.sort();
            for (_, key) in &unused[..unused.len() - KEEP_UNUSED] {
                self.entries.remove(key);
            }
        }
        changed
    }

    /// Whether a file is still being read (the app keeps repainting).
    pub fn loading(&self) -> bool {
        self.entries
            .values()
            .any(|e| e.pending.is_some() || e.isolation_pending.is_some())
            || self.deforms.values().any(|e| e.running.is_some())
    }

    /// Item `item`'s splats as `drive` moves them: the last deformation
    /// made while a newer one runs, `data` itself before the first.
    pub fn deformed(
        &mut self,
        item: u64,
        data: &Arc<SplatData>,
        drive: Result<Option<SplatDrive>, String>,
    ) -> Arc<SplatData> {
        let frame = self.frame;
        let drive = match drive {
            Ok(Some(d)) if d.is_empty() => {
                self.deforms.remove(&item);
                return data.clone();
            }
            Ok(Some(d)) => d,
            // A linked result is still being worked out: keep what shows.
            Ok(None) => {
                let entry = self.deforms.entry(item).or_default();
                entry.used = frame;
                return entry.shown.clone().unwrap_or_else(|| data.clone());
            }
            Err(e) => {
                let entry = self.deforms.entry(item).or_default();
                entry.used = frame;
                entry.problem = Some(e);
                return data.clone();
            }
        };
        let at = Arc::as_ptr(data) as usize;
        let entry = self.deforms.entry(item).or_default();
        entry.used = frame;
        entry.problem = None;
        let fresh = |k: &(usize, SplatDrive)| k.0 == at && k.1.same(&drive);
        let shown_fits = entry.made_for.as_ref().is_some_and(|k| k.0 == at);
        if !entry.made_for.as_ref().is_some_and(fresh) {
            match &entry.running {
                Some((r_at, r_drive, _)) if *r_at == at && r_drive.same(&drive) => {
                    entry.queued = None;
                }
                Some(_) => entry.queued = Some((data.clone(), drive)),
                None => start_deform(entry, data.clone(), drive),
            }
        }
        match &entry.shown {
            Some(shown) if shown_fits => shown.clone(),
            _ => data.clone(),
        }
    }

    /// The first problem with item `item`'s deformation, for its
    /// Properties tab.
    pub fn deform_problem(&self, item: u64) -> Option<String> {
        let entry = self.deforms.get(&item)?;
        entry.problem.clone().or_else(|| {
            entry.statuses.iter().find_map(|s| match s {
                OpStatus::Failed(why) => Some(why.clone()),
                _ => None,
            })
        })
    }

    /// Whether item `item`'s deformation is being worked out.
    pub fn deforming(&self, item: u64) -> bool {
        self.deforms.get(&item).is_some_and(|e| e.running.is_some())
    }

    /// `source`'s state, starting to read it the first time it is asked.
    pub fn get(&mut self, source: &SplatSource) -> Option<SplatState> {
        if source.file.trim().is_empty() {
            return None;
        }
        let frame = self.frame;
        let entry = self.entries.entry(source.clone()).or_insert_with(|| {
            let (tx, rx) = mpsc::channel();
            let item = operandi_core::splat_item::SplatItem {
                file: source.file.clone(),
                max_points: source.max_points,
                flip_axes: source.flip_axes,
                size: f64::from(source.options().size_scale),
                ..Default::default()
            };
            let spawned = std::thread::Builder::new()
                .name("Operandi splat read".into())
                .spawn(move || {
                    let _ = tx.send(operandi_core::splat_item::read(&item).map(SplatData::new));
                });
            let (state, pending) = match spawned {
                Ok(_) => (SplatState::Loading, Some(rx)),
                Err(e) => (
                    SplatState::Failed(format!("Can't start reading: {e}")),
                    None,
                ),
            };
            Entry {
                state,
                pending,
                isolation: None,
                isolation_pending: None,
                used: frame,
            }
        });
        entry.used = frame;
        Some(entry.state.clone())
    }

    /// `source`'s state, without starting to read it.
    pub fn peek(&self, source: &SplatSource) -> Option<&SplatState> {
        self.entries.get(source).map(|e| &e.state)
    }

    /// The floater filter's neighbour distances for a read `source`,
    /// starting to work them out the first time they are asked.
    pub fn isolation(&mut self, source: &SplatSource) -> Option<Isolation> {
        let entry = self.entries.get_mut(source)?;
        if entry.isolation.is_none()
            && entry.isolation_pending.is_none()
            && let SplatState::Ready(data) = &entry.state
        {
            let (tx, rx) = mpsc::channel();
            let data = data.clone();
            if std::thread::Builder::new()
                .name("Operandi splat floaters".into())
                .spawn(move || {
                    let _ = tx.send(operandi_core::splat_filter::isolation(
                        &data.cloud.splats,
                        ISOLATION_NEIGHBOURS,
                    ));
                })
                .is_ok()
            {
                entry.isolation_pending = Some(rx);
            }
        }
        entry.isolation.clone()
    }

    /// Read `source` again (its file changed on disk).
    pub fn reload(&mut self, source: &SplatSource) {
        self.entries.remove(source);
    }

    /// Read `source` now, on this thread (tests).
    #[cfg(test)]
    pub fn get_blocking(&mut self, source: &SplatSource) -> Option<SplatState> {
        self.get(source)?;
        if let Some(entry) = self.entries.get_mut(source)
            && let Some(rx) = entry.pending.take()
        {
            entry.state = match rx.recv() {
                Ok(Ok(d)) => SplatState::Ready(Arc::new(d)),
                Ok(Err(e)) => SplatState::Failed(e),
                Err(_) => SplatState::Failed("Reading the file stopped".into()),
            };
        }
        self.entries.get(source).map(|e| e.state.clone())
    }
}

/// Starts deforming `data` by `drive` on its own thread, reusing the
/// entry's proxy binding when it was made for these splats and rest points.
fn start_deform(entry: &mut DeformEntry, data: Arc<SplatData>, drive: SplatDrive) {
    let at = Arc::as_ptr(&data) as usize;
    let binding = match (&entry.binding, &drive.proxy) {
        (Some((b_at, rest, b)), Some(p)) if *b_at == at && *rest == p.rest => Some(b.clone()),
        _ => None,
    };
    let (tx, rx) = mpsc::channel();
    let job = drive.clone();
    let spawned = std::thread::Builder::new()
        .name("Operandi splat deform".into())
        .spawn(move || {
            let splats = &data.cloud.splats;
            let made = match (&job.proxy, &binding) {
                (Some(p), None) => Some((
                    p.rest.clone(),
                    Arc::new(operandi_core::splat_stack::bind_to_proxy(&p.rest, splats)),
                )),
                _ => None,
            };
            let use_binding = binding.as_deref().or(made.as_ref().map(|(_, b)| &**b));
            let cancel = std::sync::atomic::AtomicBool::new(false);
            let Some((deformation, statuses)) = job.run(splats, use_binding, &cancel) else {
                return;
            };
            let cloud = operandi_core::splat_cloud::SplatCloud {
                splats: deformation.apply(splats),
                total_count: data.cloud.total_count,
                step: data.cloud.step,
                has_sh: data.cloud.has_sh,
            };
            let _ = tx.send(DeformDone {
                data: Arc::new(SplatData::new(cloud)),
                statuses,
                binding: made,
            });
        });
    match spawned {
        Ok(_) => entry.running = Some((at, drive, rx)),
        Err(e) => {
            entry.statuses = vec![OpStatus::Failed(format!("Can't start deforming: {e}"))];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use operandi_core::splat_cloud::{Splat, SplatCloud};

    fn data() -> Arc<SplatData> {
        let s = Splat {
            position: Vec3::new(1.0, 0.0, 0.0),
            axis_u: Vec3::X * 0.02,
            axis_v: Vec3::Y * 0.01,
            rgb: Vec3::splat(0.5),
            alpha: 1.0,
            max_scale: 0.02,
            sh1: [0.0; 9],
            radius: 0.02,
            index: 0,
        };
        Arc::new(SplatData::new(SplatCloud {
            splats: vec![s],
            total_count: 1,
            step: 1,
            has_sh: false,
        }))
    }

    fn moved_up() -> SplatDrive {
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
        SplatDrive {
            proxy: None,
            ops: vec![op],
            inputs: Vec::new(),
        }
    }

    #[test]
    fn deformed_splats_show_once_made_and_stay_while_unchanged() {
        let mut cache = SplatCache::default();
        let d = data();
        // Nothing moves them: the read cloud itself.
        let same = cache.deformed(7, &d, Ok(Some(SplatDrive::default())));
        assert!(Arc::ptr_eq(&same, &d));
        // First ask: the read cloud while the deformation is made.
        let first = cache.deformed(7, &d, Ok(Some(moved_up())));
        assert!(Arc::ptr_eq(&first, &d));
        assert!(cache.deforming(7));
        // However many frames the job takes (a loaded machine), its
        // result is kept for the next ask. (Polled only until it is done:
        // 20 more polls here, with nobody asking, let a job that finished
        // early go unused for more than two frames, which drops it, so
        // the test failed whenever the machine was quick, 2026-12-04.)
        while cache.deforming(7) {
            cache.poll();
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let shown = cache.deformed(7, &d, Ok(Some(moved_up())));
        assert!(
            (shown.positions[0].y - 2.0).abs() < 1e-5,
            "{}",
            shown.positions[0]
        );
        assert!(!cache.deforming(7), "an unchanged drive starts nothing");
        // A drive that can't be made shows the splats unmoved, with why.
        let unmoved = cache.deformed(7, &d, Err("The proxy mesh is gone".into()));
        assert!(Arc::ptr_eq(&unmoved, &d));
        assert_eq!(
            cache.deform_problem(7).as_deref(),
            Some("The proxy mesh is gone")
        );
    }
}
