//! Graphics memory watch (Jason, 2026-11-20; replaces Max GL Polygon Count
//! and its question, a deliberate departure from the reference). There is
//! no fixed triangle cap: Operandi reads the graphics card's own memory
//! use and budget. Under pressure the least visible items release their mesh
//! buffers. UIC-325 controls how the view represents them. Idle readings
//! restore geometry, giving priority to items visible in any open view.
//!
//! The budget is the Metal device's recommended working set on macOS, and
//! on Windows and Linux what the Vulkan driver reports for the card's own
//! memory (`VK_EXT_memory_budget`). DirectX 12 reads DXGI on Windows.
//! OpenGL has no budget reading.
mod item_unload;
mod render_freeze;

use super::budget_visibility::{Class, Visibility};
use crate::Operandi;
use operandi_core::fxhash::FxHashMap;
use std::collections::BTreeSet;
use std::time::{Duration, Instant};

/// UIC-325, saved with the viewport's display preferences.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ItemsOverMemory {
    #[default]
    ShowAsBoxes,
    DontShow,
}

/// Conservative pressure mark for forecasts without mesh measurements and for render reservations.
const HIGH: f64 = 0.85;
pub(crate) const GIB: u64 = 1 << 30;
/// Provisional Auto headroom (2026-12-09): leave room for GPU renders and
/// other apps, scaling up on large cards while keeping small cards usable.
const AUTO_MIN_HEADROOM: u64 = GIB + GIB / 2;
const AUTO_HEADROOM_DIVISOR: u64 = 5; // One fifth of the adapter allowance.
const AUTO_MAX_HEADROOM_DIVISOR: u64 = 2; // Keep at least half for the viewport.
/// Evict down to this share to give a pressured card breathing room.
const LOW: f64 = 0.70;
/// Without a viewport byte count, returns use this more conservative ceiling.
const RETURN: f64 = 0.75;
/// With measured mesh bytes, reserve 8% for uploads and other driver allocations.
const MEASURED_RETURN: f64 = 0.92;
/// Allow five more percentage points of driver/staging variation before eviction.
const MEASURED_HIGH: f64 = 0.97;
/// Vulkan heap charges can arrive two samples after the viewport holds the lists.
const BATCH_LAG: Duration = Duration::from_millis(750);
/// Ignore sub-MiB allocator noise when checking whether a batch or render has settled.
const READING_NOISE: u64 = 1 << 20;
/// How often the card is asked (cheap, but not every frame).
const EVERY: Duration = Duration::from_millis(250);
/// After a reading that made stand-ins, none come back for this long at
/// first (`MemoryWatch::calm`)...
const CALM: Duration = Duration::from_secs(1);
/// ...twice as long each time items had to go again this soon after some
/// came back...
const RECENT: Duration = Duration::from_secs(10);
/// ...up to this.
const CALM_MOST: Duration = Duration::from_secs(8);
/// Recheck changing view priorities promptly while items wait.
const BOXED_INTERVAL: Duration = Duration::from_millis(80);
/// A reading over the high mark, but with the items still to build inside
/// the budget, makes no stand-ins until the card has read that high for
/// this long. Sending a big mesh holds the copies in flight as well as the
/// buffers for a moment where the card's memory is the computer's: a
/// 13-million-polygon mesh read 5.1 GB on arriving and about half that
/// once settled, was boxed at the first reading, looked affordable again
/// as a box, and came back and went every few frames, six seconds a time
/// (Apple GPU, 11.8 GB budget, 2026-12-04).
const SETTLE: Duration = Duration::from_secs(2);
/// Give staged render cleanup three settling windows. After that, budget
/// against the bytes still charged even if the allocator continues to drift.
const RENDER_SETTLE_MOST: Duration = SETTLE.saturating_mul(3);
/// Bytes one drawn triangle is expected to take before any are held to
/// measure from: the card's copy of the fill and wire, about 0.8 KB a
/// plain quad (three 52-byte fill corners a triangle, and a 240-byte
/// stroke for each side two quads share). The viewport's own lists no
/// longer count:
/// they go back once uploaded (gpu_scene.rs `Resident::release`; with
/// them it was about 2.2 KB a quad, big-scene-perf 2026-11-28). Opening a
/// big scene plans its stand-ins with it, so the first frame no longer
/// builds every item before the first reading (it ran past 150 GB on a
/// 17,000-item scene).
const PRIOR_PER_TRIANGLE: f64 = 460.;

/// Bytes a triangle not yet built is expected to take at most: every mesh
/// nobody edits keeps the light wire (gpu_scene.rs `LIGHT_WIRE_POLYGONS`),
/// 176 measured on a 47-million-triangle scene of 1,856 items
/// (2026-12-04; 488 with six corners), rounded up.
const UNBUILT_PER_TRIANGLE: f64 = 180.;

/// Fewer built triangles than this don't say what a triangle costs: the
/// card also holds things no item pays for (what is left of shared
/// buffers, pictures, the views), and shared among a few hundred triangles
/// they made each look worth megabytes. A scene whose only built mesh was
/// one small selected part priced every boxed item out of the card for
/// good (tester report, 2026-12-04). Under it, a stand-in coming back is
/// priced at `PRIOR_PER_TRIANGLE` at most, and nothing is learned.
const TRUSTED_TRIANGLES: u64 = 500_000;

/// A pretend budget in megabytes, for trying the watch on a machine with
/// room to spare (boxes): the reading's budget is
/// never more than this. Only where the card gives a reading at all.
const BUDGET_ENV: &str = "OPERANDI_GPU_BUDGET_MB";

/// The time a frame may spend building items the card doesn't hold yet
/// (`Fill`): a scene that builds in less shows whole in its first frame.
pub const FILL_TIME: Duration = Duration::from_millis(200);
/// ...and the most, however slow the frames are.
const FILL_MOST: Duration = Duration::from_secs(2);

/// A big scene fills in over frames (Jason's film sets, big-scene-perf
/// 2026-11-29): a frame builds the items the card doesn't hold yet for a
/// bounded time, draws the rest as boxes and asks for another frame.
/// Building everything in the frame a scene opened held the app for 38
/// seconds on an 8,500-item set, and on a million-item one took all the
/// memory before the watch could read the card again.
pub struct Fill {
    /// The least time a frame may spend on unbuilt items (`FILL_TIME`);
    /// `None` builds everything at once (tests and picture captures, which
    /// read one frame).
    pub time: Option<Duration>,
    /// How long the last frame took, from one view's start to the next,
    /// the card's drawing included (only while filling: an idle wait
    /// between frames isn't a frame).
    last: Duration,
    /// When the last view started.
    began: Option<Instant>,
    /// When this view started on unbuilt items.
    started: Option<Instant>,
    /// Items this view left as boxes.
    pub waiting: usize,
    /// Those of them being built behind the frames (`behind`).
    waiting_behind: usize,
    /// Polygons of the items this view showed (`count`), and of those it
    /// left as boxes: how far the view has filled in.
    shown_polygons: usize,
    waiting_polygons: usize,
    /// Items this view built for the first time, and the view before.
    taken: usize,
    taken_before: usize,
    /// The view before met unbuilt items (or none has drawn yet).
    pending: bool,
    /// This view builds everything (`begin`).
    whole: bool,
}
impl Default for Fill {
    fn default() -> Self {
        Self {
            time: (!cfg!(test)).then_some(FILL_TIME),
            last: Duration::ZERO,
            began: None,
            started: None,
            waiting: 0,
            waiting_behind: 0,
            shown_polygons: 0,
            waiting_polygons: 0,
            taken: 0,
            taken_before: 0,
            pending: true,
            whole: false,
        }
    }
}
impl Fill {
    /// A view starts preparing its frame. `whole`: the frame is being
    /// captured (a playblast, the test bridge), so it builds everything.
    pub fn begin(&mut self, whole: bool) {
        let now = Instant::now();
        self.last = match self.began.filter(|_| self.pending) {
            Some(began) => now.saturating_duration_since(began),
            None => Duration::ZERO,
        };
        self.began = Some(now);
        self.whole = whole;
        self.started = None;
        self.waiting = 0;
        self.waiting_behind = 0;
        self.shown_polygons = 0;
        self.waiting_polygons = 0;
        self.taken_before = std::mem::take(&mut self.taken);
    }
    /// The time this view may spend on unbuilt items (`admit`).
    fn most(&self, time: Duration) -> Duration {
        if time.is_zero() {
            time
        } else {
            time.max(self.last / 2).min(FILL_MOST.max(time))
        }
    }
    /// Before the view walks its items: how many unbuilt items' patches to
    /// make ahead on worker threads (subdivision_view.rs `prepare`), and
    /// until when. About twice what the view before built, so the patches
    /// stay a little ahead of the items and no further; the larger part
    /// of the time, since the patches are the larger part of the work.
    /// `None` while the view before met nothing unbuilt: a scene all built
    /// isn't searched every frame.
    pub fn ahead(&mut self) -> Option<(usize, Option<Instant>)> {
        if !self.pending {
            return None;
        }
        let Some(time) = self.time.filter(|_| !self.whole) else {
            return Some((usize::MAX, None));
        };
        let now = Instant::now();
        self.started = Some(now);
        let until = now + self.most(time).mul_f32(0.6);
        Some(((2 * self.taken_before).max(32), Some(until)))
    }
    /// Whether an item not built yet may be built in this view's frame:
    /// the first always (one heavy mesh behaves as it did), more while
    /// the time lasts. The time is `time`, or half of what the last frame
    /// took where frames are slow, so filling takes about half of each
    /// frame: the card drawing what is built already took about 400 ms of
    /// each of a film set's frames, and building for only the 200 ms
    /// beside it left the set filling in for as long as building it at
    /// once (big-scene-perf, 2026-11-29) (a `time` of zero is one item a frame, whatever the frames
    /// take).
    pub fn admit(&mut self) -> bool {
        let Some(time) = self.time.filter(|_| !self.whole) else {
            self.taken += 1;
            return true;
        };
        let started = *self.started.get_or_insert_with(Instant::now);
        if self.taken == 0 || started.elapsed() < self.most(time) {
            self.taken += 1;
            true
        } else {
            self.waiting += 1;
            false
        }
    }
    /// The view is prepared, in `took` (a frame takes at least that).
    pub fn end(&mut self, took: Duration) {
        self.last = self.last.max(took);
        self.pending = self.taken + self.waiting > 0;
    }
    /// Counts an item of `polygons` this view shows, `waiting` when it was
    /// left as a box (`admit` said no).
    pub fn count(&mut self, polygons: usize, waiting: bool) {
        self.shown_polygons += polygons;
        if waiting {
            self.waiting_polygons += polygons;
        }
    }
    /// Whether a view may leave items to later frames at all: not one
    /// that builds everything at once (`time`, `begin`).
    pub fn waits(&self) -> bool {
        self.time.is_some() && !self.whole
    }
    /// An item of `polygons` is being built behind the frames
    /// (gpu_scene.rs `built_behind`) and shows as a box meanwhile: it
    /// waits like one `admit` turned away. (`count` counted it as shown.)
    pub fn behind(&mut self, polygons: usize) {
        self.waiting += 1;
        self.waiting_behind += 1;
        self.waiting_polygons += polygons;
    }
    /// Whether some item this view showed as a box waits for a build
    /// behind the frames (`behind`).
    pub fn waits_behind(&self) -> bool {
        self.waiting_behind > 0
    }
    /// Whether some item waits for a later frame to build it (`admit`
    /// turned it away), not just for a build behind the frames to end.
    pub fn waits_its_turn(&self) -> bool {
        self.waiting > self.waiting_behind
    }
    /// How much of what the view shows is built, by polygons (0..=1),
    /// while items wait to be built; `None` once it is all built.
    pub fn filled(&self) -> Option<f32> {
        (self.waiting > 0).then(|| {
            let shown = self.shown_polygons.max(1) as f32;
            (1. - self.waiting_polygons as f32 / shown).clamp(0., 1.)
        })
    }
    /// The view's note while items wait to be built: how far it is, by
    /// polygons, and how many items are left.
    pub fn note(&self) -> Option<String> {
        let n = self.waiting;
        self.filled().map(|filled| {
            format!(
                "Loading: {:.0}% · {n} item{} still to draw",
                filled * 100.,
                if n == 1 { "" } else { "s" }
            )
        })
    }
}

/// The card's memory now, in bytes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sample {
    pub used: u64,
    pub budget: u64,
}

/// Prices for one reading, in bytes per triangle. A mesh with a known
/// allocation uses its own price in preference to these averages.
#[derive(Clone, Copy)]
struct MeshPrices {
    built: f64,
    unbuilt: f64,
    returning: f64,
    trusted: bool,
}

#[derive(Clone, Copy)]
struct RenderPressure {
    non_mesh: u64,
    quiet_since: Instant,
    first_idle: Option<Instant>,
}

#[derive(Clone, Copy)]
struct Admission {
    sample: Sample,
    non_mesh: u64,
    estimated: f64,
    observed: u64,
    changed_at: Instant,
}

#[derive(Default)]
enum PrioritySwap {
    #[default]
    Idle,
    Requested(u64),
    WaitingFor(u64),
}

/// Cycles reserves its own shortfall when it announces the device. A kit
/// without that handshake still relies on the ordinary pressure readings.
#[derive(Clone, Copy, PartialEq)]
enum RenderBudget {
    Idle,
    Cycles,
    Uncoordinated,
}

impl RenderBudget {
    fn current(render: &crate::render_ui::RenderState) -> Self {
        if !render.busy() {
            Self::Idle
        } else if render.card_requests.is_some() {
            Self::Cycles
        } else {
            Self::Uncoordinated
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Donors {
    Any,
    Hidden,
    Unbuilt,
}

/// Which items are stand-ins, and the last reading.
pub struct MemoryWatch {
    reflections_requested: bool,
    #[cfg(test)]
    reflection_test_budget: Option<u64>,
    #[cfg(test)]
    replaying_readings: bool,
    /// One visibility promotion may trade already drawn meshes for a newly
    /// visible one. An unchanged view never spends the same headroom twice.
    priority_swap: PrioritySwap,
    pub(crate) frozen: bool,
    last_probe: Option<Instant>,
    returning_after_render: bool,
    // Content stamps only: retaining meshes here would pin old scene data.
    before_render: FxHashMap<u64, u64>,
    edited_during_render: BTreeSet<u64>,
    pub stand_ins: BTreeSet<u64>,
    pub(crate) manual_unloads: BTreeSet<u64>,
    pub last: Option<Sample>,
    #[cfg(test)]
    card_override: Option<Sample>,
    /// Bytes of the items' lists on the card by the app's own count
    /// (gpu.rs `held_bytes`), when it has one: what prices a triangle.
    /// The driver's reading says how full the card is, but holds much
    /// that no triangle pays for (`idle`, a render, buffers a
    /// driver hasn't given back), so a price worked out from it was a
    /// guess (review item O2).
    pub own: Option<u64>,
    visibility: Visibility,
    /// Non-mesh bytes and the last time a final render held or released them.
    render_pressure: Option<RenderPressure>,
    /// Sample and mesh bytes used to admit the last batch.
    return_sample: Option<Admission>,
    /// Driver charge of a mesh whose return crossed the eviction mark, and its measured
    /// mesh identity if available. Other items can still use their own prices.
    rebound_prices: FxHashMap<u64, (Option<usize>, f64)>,
    /// Last measured unshared geometry, valid while the same mesh is boxed.
    prices: FxHashMap<u64, (usize, u64)>,
    pub(crate) restoring: BTreeSet<u64>,
    parked_pending: bool,
    wire_pending: bool,
    cap_gb: Option<u32>,
    pub(crate) auto_limit_bytes: Option<u64>,
    asked: Option<Instant>,
    /// Items not built yet come in over frames.
    pub fill: Fill,
    /// How long stand-ins wait after a reading that made some (`CALM`,
    /// doubled each time items go again soon after some came back; zero
    /// in tests unless set). A million-item film set swung between
    /// 650,000 and 960,000 boxes from one reading to the next, building
    /// and releasing the same items over and over until the computer ran
    /// out of memory (big-scene-perf, 2026-11-29).
    pub calm: Duration,
    /// The bytes a triangle turned out to cost the last time memory ran
    /// short: stand-ins come back at no less. What the card holds per
    /// triangle reads low while most items are boxes, since much of an
    /// item's cost isn't its triangles.
    cost: f64,
    /// What the card held the last time it held none of the items: the
    /// views' own pictures, textures and the rest of the app, which no
    /// triangle pays for. Counted into the bytes per triangle, the first
    /// few items of a scene filling in each seemed to cost a fortune, and
    /// the heaviest still to build became boxes for nothing.
    idle: f64,
    /// When the last reading made stand-ins, and brought some back.
    boxed_at: Option<Instant>,
    returned_at: Option<Instant>,
    /// What the card held when stand-ins last came back, and their
    /// triangles: if they have to go again, what they added is what they
    /// cost (`cost`).
    returned: Option<(f64, u64)>,
    /// How long a reading over the high mark waits while the budget itself
    /// isn't passed (`SETTLE`; zero in tests unless set), and since when
    /// the card has read that high.
    pub settle: Duration,
    strained_at: Option<Instant>,
    /// What the log last said of the card (`log_line`).
    logged: Option<Logged>,
    /// The stand-ins the last return brought back (`returned`): once they
    /// are built and still here, what they added is the price now.
    back: BTreeSet<u64>,
    /// The last reading made stand-ins of built items: the card lets go of
    /// them over the next frame or two, so the next reading, still as
    /// high, makes no more. (Without the wait a slow frame boxed the next
    /// heaviest at every reading until nothing was left.)
    letting_go: bool,
}

/// What a log line about the card says (`MemoryWatch::log_line`): a new
/// line when any of it changes. Memory in whole gigabytes, so a scene
/// filling in writes a line a gigabyte, not one a reading.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Logged {
    /// (used, budget) in whole gigabytes; `None` without a reading.
    reading: Option<(u64, u64)>,
    stand_ins: usize,
}

impl Default for MemoryWatch {
    fn default() -> Self {
        Self {
            reflections_requested: false,
            #[cfg(test)]
            reflection_test_budget: None,
            #[cfg(test)]
            replaying_readings: false,
            priority_swap: PrioritySwap::Idle,
            frozen: false,
            last_probe: None,
            returning_after_render: false,
            before_render: Default::default(),
            edited_during_render: Default::default(),
            stand_ins: BTreeSet::new(),
            manual_unloads: BTreeSet::new(),
            last: None,
            #[cfg(test)]
            card_override: None,
            own: None,
            visibility: Default::default(),
            render_pressure: None,
            return_sample: None,
            rebound_prices: Default::default(),
            prices: Default::default(),
            restoring: Default::default(),
            parked_pending: false,
            wire_pending: false,
            cap_gb: None,
            auto_limit_bytes: None,
            asked: None,
            fill: Fill::default(),
            calm: if cfg!(test) { Duration::ZERO } else { CALM },
            cost: 0.,
            idle: 0.,
            boxed_at: None,
            returned_at: None,
            returned: None,
            settle: if cfg!(test) { Duration::ZERO } else { SETTLE },
            strained_at: None,
            logged: None,
            back: BTreeSet::new(),
            letting_go: false,
        }
    }
}

impl MemoryWatch {
    #[cfg(test)]
    pub(crate) fn set_test_card_reading(&mut self, sample: Sample) {
        self.card_override = Some(sample);
        self.asked = None;
    }

    /// The line for the app's log (it goes out with a bug report) when
    /// what it would say has changed: what the card holds of what it may,
    /// and how many items are boxes.
    /// Or, once, that `backend` gives no reading at all: nothing then
    /// keeps a big scene inside the card, and from a tester's report there
    /// was no telling which of the two their machine did (2026-12-04).
    fn log_line(&mut self, sample: Option<Sample>, backend: &str) -> Option<String> {
        const GB: u64 = 1 << 30;
        let now = Logged {
            reading: sample.map(|s| (s.used / GB, s.budget / GB)),
            stand_ins: self.stand_ins.len(),
        };
        if self.logged == Some(now) {
            return None;
        }
        self.logged = Some(now);
        let gb = |bytes: u64| bytes as f64 / GB as f64;
        Some(match sample {
            None => format!(
                "Graphics memory: no reading from {backend}; big scenes aren't kept inside the card"
            ),
            Some(s) => format!(
                "Graphics memory ({backend}): {:.1} GB used of {:.1} GB; {} item(s) over budget",
                gb(s.used),
                gb(s.budget),
                self.stand_ins.len()
            ),
        })
    }

    /// Bring the stand-ins up to date for `sample`, given each drawn
    /// item's triangle count (`items`, any order). Memory per triangle is
    /// estimated from the items the card holds now, so one reading can
    /// replace as many items as it takes. The meshes being edited
    /// (`keep`) are never stand-ins.
    #[cfg(test)]
    pub fn update(&mut self, sample: Sample, items: &[(u64, u64)], keep: &BTreeSet<u64>) {
        let items: Vec<(u64, u64, bool)> = items.iter().map(|&(id, t)| (id, t, true)).collect();
        self.plan(sample, &items, keep);
    }

    /// `update`, where some items aren't built yet (`.2` false: a scene
    /// just opened, or items just shown). Those count at the bytes per
    /// triangle measured from the built ones (`PRIOR_PER_TRIANGLE` while
    /// none are), so the heaviest become stand-ins before they are built.
    #[cfg(test)]
    pub fn plan(&mut self, sample: Sample, items: &[(u64, u64, bool)], keep: &BTreeSet<u64>) {
        self.plan_at(sample, items, keep, Instant::now());
    }

    /// `plan`, read at `now`.
    #[cfg(test)]
    pub(crate) fn plan_at(
        &mut self,
        sample: Sample,
        items: &[(u64, u64, bool)],
        keep: &BTreeSet<u64>,
        now: Instant,
    ) {
        self.plan_reading(sample, items, keep, RenderBudget::Idle, now);
    }

    fn plan_reading(
        &mut self,
        sample: Sample,
        items: &[(u64, u64, bool)],
        keep: &BTreeSet<u64>,
        render: RenderBudget,
        now: Instant,
    ) {
        // A preference change takes effect on this reading. For the driver's
        // fluctuating budget alone, bypass backoff only for a material gain.
        let raised = self.last.is_some_and(|s| {
            sample.budget > s.budget
                && (manual_cap(self.cap_gb) == Some(sample.budget)
                    || sample.budget - s.budget > s.budget / 10)
        });
        if raised && render == RenderBudget::Idle {
            self.render_pressure = None;
        }
        let protect_render =
            self.render_owns_memory(render == RenderBudget::Uncoordinated, sample, now);
        let previous = self.last.replace(sample);
        let present: BTreeSet<u64> = items.iter().map(|&(id, _, _)| id).collect();
        self.stand_ins
            .retain(|id| present.contains(id) && !keep.contains(id));
        self.restoring.retain(|id| present.contains(id));
        if sample.budget == 0 {
            self.strained_at = None;
            self.stand_ins.clear();
            return;
        }
        self.rebound_prices.retain(|id, _| {
            present.contains(id) && (self.stand_ins.contains(id) || self.back.contains(id))
        });
        let budget = sample.budget as f64;
        let used = sample.used as f64;
        let (mut held, mut pending) = (0, 0);
        for &(id, triangles, built) in items {
            if self.stand_ins.contains(&id) {
                continue;
            }
            if built {
                held += triangles;
            } else {
                pending += triangles;
            }
        }
        // Bytes per triangle, from what the card holds; before anything is
        // held, the prior.
        if held == 0 && self.stand_ins.is_empty() {
            self.idle = used;
        }
        // The app's own count of the lists' bytes prices a triangle
        // exactly, however few are built.
        let own = self.own.filter(|&bytes| bytes > 0 && held > 0);
        // Whether the built triangles are enough to price one by.
        let trusted = own.is_some() || held >= TRUSTED_TRIANGLES;
        let per = if let Some(bytes) = own {
            bytes as f64 / held as f64
        } else if held > 0 {
            (used - self.idle.min(used)) / held as f64
        } else if pending > 0 {
            PRIOR_PER_TRIANGLE
        } else {
            0.
        };
        // The items still to build take the light wire's price, however
        // dear the ones held look: the first few of a scene carry
        // everything else the card holds. (Too low a guess mends itself:
        // the next reading boxes what doesn't fit.)
        let unbuilt = per.min(UNBUILT_PER_TRIANGLE);
        // Use the same counter on both sides of a mesh return. External
        // renderer allocations must never become a learned mesh price.
        let read = self.own.map_or(used, |bytes| bytes as f64);
        if raised {
            self.calm = self.calm.min(CALM);
            self.boxed_at = None;
            if self.own.is_some() {
                // An entirely boxed scene has no resident sample. Start an
                // unmeasured return at the compact wire price on the new budget.
                self.cost = if held > 0 { per } else { UNBUILT_PER_TRIANGLE };
            }
        }
        let mut prices = MeshPrices {
            built: per,
            unbuilt,
            returning: self.return_price(per, trusted),
            trusted,
        };
        let pending_bytes = if pending == 0 {
            0.
        } else {
            items
                .iter()
                .filter(|(id, _, built)| !built && !self.stand_ins.contains(id))
                .map(|&(id, t, _)| self.planned_bytes(id, t, false, prices))
                .sum()
        };
        let projected = used + pending_bytes;
        let high = self.eviction_mark() * budget;
        let pressure = used > high;
        // Keep the conservative forecast while initially filling the scene.
        // Batches returning to a measured card have their own upload reserve.
        let upload_mark = if self.stand_ins.is_empty() && self.restoring.is_empty() {
            HIGH * budget
        } else {
            high
        };
        let defer_uploads = pending_bytes > 0. && projected > upload_mark;
        let limit_meshes = (pressure || defer_uploads) && per > 0.;
        // A fully resident scene can exceed the limit solely because the driver
        // lowered its budget (for example when a renderer takes the card).
        // Confirm that shortfall at the next reading before releasing buffers.
        let first_dip = pending == 0
            && self.strained_at.is_none()
            && previous.is_some_and(|old| {
                budget < old.budget as f64 && used <= self.eviction_mark() * old.budget as f64
            });
        if limit_meshes && self.settling(projected > budget && !first_dip, now) {
            return;
        }
        if !limit_meshes {
            self.strained_at = None;
            self.letting_go = false;
        }
        if pressure && std::mem::take(&mut self.letting_go) {
            return;
        }
        if limit_meshes {
            let donors = if render == RenderBudget::Cycles {
                Donors::Unbuilt
            } else if protect_render {
                Donors::Hidden
            } else {
                Donors::Any
            };
            self.evict(items, keep, sample, prices, donors, now);
        } else if render == RenderBudget::Idle
            && !protect_render
            && !self.stand_ins.is_empty()
            && (raised
                || self
                    .returned_at
                    .is_none_or(|t| now.saturating_duration_since(t) >= self.calm.min(EVERY)))
            && self
                .boxed_at
                .is_none_or(|t| now.saturating_duration_since(t) >= self.calm)
        {
            self.learn_from_the_return(read, items);
            // Pending meshes are already reserved below. Some (such as instanced
            // copies) never acquire a resident list of their own.
            if !raised && self.batch_settling(sample, now) {
                return;
            }
            let ceiling = if self.own.is_some() {
                MEASURED_RETURN
            } else {
                RETURN
            };
            // A late driver reading can still exclude the previous batch even
            // after the viewport has uploaded it. Carry its non-mesh baseline
            // forward and debit the mesh bytes we already know are held.
            let accounted = self.admission_usage(sample, now);
            let room = ceiling * budget - accounted as f64 - pending_bytes;
            if self.own.is_some() || projected < LOW * budget {
                prices.returning = self.return_price(per, trusted);
                self.bring_back(items, keep, prices, room, accounted, now);
            }
        }
    }

    fn eviction_mark(&self) -> f64 {
        if self.own.is_some() {
            MEASURED_HIGH
        } else {
            HIGH
        }
    }

    /// Wait for delayed heap charges and at least one quiet reading. A busy
    /// allocator cannot hold the queue forever: after SETTLE the current
    /// reading, held bytes and reserved uploads still bound the next batch.
    fn batch_settling(&mut self, sample: Sample, now: Instant) -> bool {
        let (Some(last), Some(at), Some(_)) = (&mut self.return_sample, self.returned_at, self.own)
        else {
            return false;
        };
        let elapsed = now.saturating_duration_since(at);
        if elapsed >= self.settle {
            return false;
        }
        if sample.used.abs_diff(last.observed) > READING_NOISE {
            last.changed_at = now;
            last.observed = sample.used;
        }
        elapsed < BATCH_LAG || now.saturating_duration_since(last.changed_at) < EVERY
    }

    /// Final render allocations can outlive the worker. Preserve the visible
    /// model until the non-mesh part of the reading stops falling.
    fn render_owns_memory(&mut self, active: bool, sample: Sample, now: Instant) -> bool {
        let other = sample.used.saturating_sub(self.own.unwrap_or(0));
        if active {
            self.render_pressure = Some(RenderPressure {
                non_mesh: other,
                quiet_since: now,
                first_idle: None,
            });
            // A render changes the driver baseline independently of uploads.
            self.return_sample = None;
            self.returned_at = None;
            return true;
        }
        if let Some(pressure) = &mut self.render_pressure {
            let first_idle = *pressure.first_idle.get_or_insert(now);
            if pressure.non_mesh.saturating_sub(other) > READING_NOISE {
                pressure.non_mesh = other;
                pressure.quiet_since = now;
            }
            if now.saturating_duration_since(pressure.quiet_since) < SETTLE
                && now.saturating_duration_since(first_idle) < RENDER_SETTLE_MOST
            {
                return true;
            }
        }
        self.render_pressure = None;
        false
    }

    fn admission_usage(&self, sample: Sample, now: Instant) -> u64 {
        if let (Some(held), Some(last)) = (self.own, self.return_sample)
            && self
                .returned_at
                .is_some_and(|at| now.saturating_duration_since(at) < RECENT)
        {
            sample.used.max(last.non_mesh.saturating_add(held))
        } else {
            sample.used.max(self.own.unwrap_or(0))
        }
    }

    fn planned_bytes(&self, id: u64, t: u64, built: bool, prices: MeshPrices) -> f64 {
        if built {
            self.bytes_for(id, t, prices.built)
        } else if self.restoring.contains(&id) {
            self.return_bytes(id, t, prices.returning)
        } else {
            t as f64 * prices.unbuilt
        }
    }

    fn evict(
        &mut self,
        items: &[(u64, u64, bool)],
        keep: &BTreeSet<u64>,
        sample: Sample,
        prices: MeshPrices,
        donors: Donors,
        now: Instant,
    ) {
        let low = LOW * sample.budget as f64;
        let mut estimate = sample.used as f64;
        let mut candidates: Vec<_> = items
            .iter()
            .filter(|(id, t, _)| *t > 0 && !self.stand_ins.contains(id))
            .filter_map(|&(id, t, built)| {
                let bytes = self.planned_bytes(id, t, built, prices);
                if !built {
                    estimate += bytes;
                }
                let releasable = !built || self.own != Some(0);
                (releasable && !keep.contains(&id) && bytes > 0.).then_some((id, t, built, bytes))
            })
            .collect();
        let held: f64 = candidates.iter().filter(|i| i.2).map(|i| i.3).sum();
        let avoidable: f64 = candidates.iter().filter(|i| !i.2).map(|i| i.3).sum();
        // The driver also counts the renderer, images and buffers still in
        // flight. Evicting visible meshes cannot pay another owner's bill.
        let freeable = self.own.map_or(held, |bytes| held.min(bytes as f64));
        let external_pressure = estimate - freeable - avoidable >= low;
        if donors == Donors::Hidden || external_pressure {
            candidates.retain(|i| self.visibility.hidden_in_all_views(i.0));
        }
        // Forecasts reserve space by postponing uploads. Only the driver
        // reading printed as "used" can evict already resident geometry.
        if donors == Donors::Unbuilt
            || sample.used as f64 <= self.eviction_mark() * sample.budget as f64
        {
            candidates.retain(|i| !i.2);
        }
        candidates.sort_unstable_by_key(|&(id, t, _, bytes)| {
            (
                self.visibility.class(id),
                std::cmp::Reverse(bytes as u64),
                std::cmp::Reverse(t),
                id,
            )
        });
        if candidates.is_empty() {
            return;
        }
        let read = self.own.unwrap_or(sample.used) as f64;
        let mut rebound = 1.;
        if self
            .returned_at
            .take()
            .is_some_and(|t| now.saturating_duration_since(t) < RECENT)
        {
            self.calm = (self.calm * 2).min(CALM_MOST);
            if let Some((before, triangles)) = self.returned
                && triangles > 0
            {
                self.cost = self.cost.max((read - before) / triangles as f64);
            }
            if let Some(last) = self.return_sample
                && last.sample.budget == sample.budget
                && last.estimated > 0.
                && self.own.is_some()
                && donors == Donors::Any
                && !external_pressure
            {
                rebound = sample.used.saturating_sub(last.sample.used) as f64 / last.estimated;
            }
        }
        self.returned = None;
        self.return_sample = None;
        self.boxed_at = Some(now);
        if prices.trusted {
            self.cost = self.cost.max(prices.built);
        }
        for (id, triangles, built, bytes) in candidates {
            if estimate <= low {
                break;
            }
            if built && rebound > 1. && self.back.contains(&id) {
                let charge = self.return_bytes(id, triangles, prices.returning) * rebound;
                let mesh = self.prices.get(&id).map(|p| p.0);
                self.rebound_prices.insert(id, (mesh, charge));
            }
            self.letting_go |= built;
            self.restoring.remove(&id);
            self.stand_ins.insert(id);
            estimate -= bytes;
        }
        self.back.clear();
    }

    fn bytes_for(&self, id: u64, triangles: u64, per: f64) -> f64 {
        self.prices
            .get(&id)
            .map_or(triangles as f64 * per, |p| p.1 as f64)
    }

    fn return_bytes(&self, id: u64, triangles: u64, per: f64) -> f64 {
        let bytes = self.bytes_for(id, triangles, per);
        match self.rebound_prices.get(&id) {
            Some(&(mesh, observed)) if mesh == self.prices.get(&id).map(|p| p.0) => {
                bytes.max(observed)
            }
            _ => bytes,
        }
    }

    fn return_class(&self, id: u64) -> Class {
        if self.edited_during_render.contains(&id) {
            Class::Visible
        } else {
            self.visibility.class(id)
        }
    }

    fn prioritize_promoted(&mut self, promoted: u64) {
        if let PrioritySwap::WaitingFor(id) = self.priority_swap
            && self.stand_ins.contains(&id)
            && self.return_class(id) >= self.return_class(promoted)
        {
            return;
        }
        self.priority_swap = PrioritySwap::Requested(promoted);
        // Orbit can skip the ordinary wait. Keep the post-render settle and
        // any backoff earned by a failed return.
        if !self.returning_after_render && self.calm <= CALM {
            self.boxed_at = None;
        }
    }

    fn bring_back(
        &mut self,
        items: &[(u64, u64, bool)],
        keep: &BTreeSet<u64>,
        prices: MeshPrices,
        room: f64,
        accounted: u64,
        now: Instant,
    ) {
        use std::cmp::Reverse;
        let mut waiting: Vec<_> = items
            .iter()
            .filter(|(id, _, _)| self.stand_ins.contains(id))
            .map(|&(id, triangles, _)| {
                (
                    Reverse(self.return_class(id)),
                    self.visibility.distance_key(id),
                    triangles,
                    id,
                )
            })
            .collect();
        waiting.sort_unstable();
        // Reserve room for the highest priority class before filling spare
        // bytes with less visible parts. Recheck the driver after releasing.
        if let PrioritySwap::WaitingFor(id) = self.priority_swap
            && !self.stand_ins.contains(&id)
        {
            self.priority_swap = PrioritySwap::Idle;
        }
        if let PrioritySwap::Requested(id) = self.priority_swap {
            self.priority_swap = PrioritySwap::Idle;
            if let Some(&(_, _, triangles, _)) = waiting.iter().find(|i| i.3 == id) {
                let bytes = self.return_bytes(id, triangles, prices.returning);
                if bytes > room
                    && self.make_room_for(
                        items,
                        keep,
                        self.return_class(id),
                        prices.built,
                        bytes - room,
                    )
                {
                    self.priority_swap = PrioritySwap::WaitingFor(id);
                    self.boxed_at = Some(now);
                    return;
                }
            }
        }
        // Back off both time and batch size after a recent return was reboxed.
        let batch_room = room / (2. * self.calm.div_duration_f64(CALM).max(1.));
        let mut added = 0.;
        let mut returned = 0;
        let mut admitted_class = None;
        for (Reverse(class), _, triangles, id) in waiting {
            // Fill walks scene order. Start a lower visibility class on a
            // later reading, after the higher class has actually uploaded.
            if self.returning_after_render
                && admitted_class.is_some_and(|previous| previous != class)
            {
                break;
            }
            let bytes = self.return_bytes(id, triangles, prices.returning);
            if added + bytes > if returned == 0 { room } else { batch_room } {
                continue;
            }
            if returned == 0 {
                self.back.clear();
            }
            admitted_class = Some(class);
            self.back.insert(id);
            self.stand_ins.remove(&id);
            self.restoring.insert(id);
            added += bytes;
            returned += triangles;
        }
        if returned > 0 {
            // Let the next view prebuild this batch before walking the scene,
            // even if filling had finished before the items were evicted.
            self.fill.pending = true;
            self.returned_at = Some(now);
            self.return_sample = self.last.map(|sample| Admission {
                sample: Sample {
                    used: accounted,
                    ..sample
                },
                estimated: added,
                observed: sample.used,
                changed_at: now,
                non_mesh: accounted.saturating_sub(self.own.unwrap_or(0)),
            });
            self.returned = Some((self.own.unwrap_or(accounted) as f64, returned));
        }
    }

    fn make_room_for(
        &mut self,
        items: &[(u64, u64, bool)],
        keep: &BTreeSet<u64>,
        class: Class,
        price: f64,
        shortfall: f64,
    ) -> bool {
        if class == Class::Outside {
            return false;
        }
        let protect_visible = self
            .last
            .zip(self.own)
            .is_some_and(|(s, held)| s.used.saturating_sub(held) as f64 >= LOW * s.budget as f64);
        let mut donors: Vec<_> = items
            .iter()
            .copied()
            .filter(|&(id, t, built)| {
                built
                    && t > 0
                    && !keep.contains(&id)
                    && !self.stand_ins.contains(&id)
                    && self.return_class(id) < class
                    && (!protect_visible || self.visibility.hidden_in_all_views(id))
            })
            .collect();
        donors.sort_unstable_by_key(|&(id, t, _)| {
            (
                self.return_class(id),
                std::cmp::Reverse(self.bytes_for(id, t, price) as u64),
                std::cmp::Reverse(t),
                id,
            )
        });
        let mut freed = 0.;
        for (index, &(id, t, _)) in donors.iter().enumerate() {
            freed += self.bytes_for(id, t, price);
            if freed >= shortfall && self.own.is_none_or(|held| held as f64 >= shortfall) {
                for &(id, _, _) in &donors[..=index] {
                    self.restoring.remove(&id);
                    self.stand_ins.insert(id);
                }
                return true;
            }
        }
        false
    }

    /// What a stand-in coming back is expected to cost a triangle: what
    /// the built ones cost (`per`) where there are enough of them to say
    /// (`trusted`), the plain price at most otherwise, and no less than
    /// what the last return turned out to cost (`cost`). Never nothing: a
    /// scene all boxes, with no price learned, comes back at the plain
    /// price (it used to wait for ever).
    fn return_price(&self, per: f64, trusted: bool) -> f64 {
        let per = if trusted {
            per
        } else {
            per.min(PRIOR_PER_TRIANGLE)
        };
        let price = per.max(self.cost);
        if price > 0. {
            price
        } else {
            PRIOR_PER_TRIANGLE
        }
    }

    /// The stand-ins the last return brought back are built and still
    /// here: what the card gained for them is the price now, in place of
    /// one learned when memory ran short. That one may be of another
    /// time: items built in the heavy form an edit needs cost three times
    /// what the same items cost when they come back, and at the old price
    /// a scene that fits kept its heaviest mesh a box.
    fn learn_from_the_return(&mut self, read: f64, items: &[(u64, u64, bool)]) {
        let Some((before, triangles)) = self.returned else {
            return;
        };
        let built = items
            .iter()
            .all(|&(id, _, built)| built || !self.back.contains(&id));
        if triangles > 0 && built && read > before {
            self.cost = (read - before) / triangles as f64;
            self.returned = None;
            // Keep the batch IDs until the next admission. A late driver
            // reading can still rebox one after its mesh upload completes.
        }
    }

    /// The waits the app runs with (`CALM`, `SETTLE`), for a test that
    /// measures what the app does: tests otherwise run with none.
    #[cfg(test)]
    pub fn with_the_apps_waits(&mut self) {
        (self.calm, self.settle) = (CALM, SETTLE);
    }

    /// Whether a reading over the high mark should wait before it makes
    /// stand-ins (`SETTLE`): while what the card holds and what is still to
    /// build come to less than the budget itself, or one sample needs
    /// confirmation after a budget dip. `past` requests immediate action.
    /// (Waiting only when nothing was left to build missed the very
    /// reading it was for: the big mesh is read right after it is sent,
    /// with a few small items still waiting.)
    fn settling(&mut self, past: bool, now: Instant) -> bool {
        if past {
            return false;
        }
        let since = *self.strained_at.get_or_insert(now);
        now.saturating_duration_since(since) < self.settle
    }

    /// Time to ask the card again?
    fn interval(&self) -> Duration {
        if self.stand_ins.is_empty() {
            EVERY
        } else {
            BOXED_INTERVAL
        }
    }

    fn budget_reflections(
        &mut self,
        gpu: &mut crate::gpu::ViewportGpu,
        sample: Sample,
        pending: u64,
        requested: bool,
    ) -> Option<Sample> {
        let (allowed, sample) =
            reflection_budget(sample, pending, gpu.reflection_bytes(), requested);
        if gpu.allow_reflections(allowed) {
            // Recheck before planning boxes from a reading that counted this texture.
            self.asked = None;
            return None;
        }
        Some(sample)
    }

    fn budget_optional_shading(
        &mut self,
        gpu: &mut crate::gpu::ViewportGpu,
        sample: Sample,
        pending: u64,
        wants_reflections: bool,
    ) -> Option<Sample> {
        // Include the reflection reservation in the bytes considered for new optional surfaces.
        let sample = self.budget_reflections(gpu, sample, pending, wants_reflections)?;
        if apply_optional_surface_budget(
            gpu,
            sample,
            pending,
            !self.stand_ins.is_empty() || !self.restoring.is_empty(),
        ) {
            // Read again after the driver can retire the textures before boxing meshes.
            self.last = Some(sample);
            self.wire_pending = true;
            return None;
        }
        Some(sample)
    }

    #[cfg(test)]
    fn test_card_reading(&self, reading: Option<Reading>, reflections: u64) -> Option<Reading> {
        let sample = self.card_override.or_else(|| {
            self.reflection_test_budget.map(|extra| {
                // Keep normal capacity so the probe does not trigger the compact-wire budget.
                let budget = 64 * GIB;
                let used = (LOW * budget as f64) as u64 - extra / 2;
                Sample {
                    used: used + reflections,
                    budget,
                }
            })
        });
        sample.map_or(reading, |sample| {
            Some(Reading {
                sample,
                capacity: None,
            })
        })
    }

    #[cfg(test)]
    pub(crate) fn test_reflection_pressure(&mut self) {
        // Leave room for meshes and all ordinary allocations. The extra
        // texture alone crosses the budget's low watermark.
        self.reflection_test_budget = Some(crate::environment_gpu::reflection_bytes());
        self.asked = None;
    }

    fn due(&mut self, cap_gb: Option<u32>) -> bool {
        let now = Instant::now();
        if cap_gb == self.cap_gb
            && self
                .asked
                .is_some_and(|t| now.duration_since(t) < self.interval())
        {
            return false;
        }
        self.cap_gb = cap_gb;
        self.asked = Some(now);
        true
    }

    /// The view's note while some items are stand-ins.
    pub fn note(&self, display: ItemsOverMemory) -> Option<String> {
        let n = self.stand_ins.len() + self.restoring.len();
        let what = match (display, n) {
            (ItemsOverMemory::ShowAsBoxes, 1) => "item shown as a box",
            (ItemsOverMemory::ShowAsBoxes, _) => "items shown as boxes",
            (ItemsOverMemory::DontShow, 1) => "item hidden",
            (ItemsOverMemory::DontShow, _) => "items hidden",
        };
        (n > 0).then(|| format!("{n} {what}: not enough card memory"))
    }

    /// Whether a later reading may change what is drawn with nothing else
    /// happening: stand-ins that may come back, or a high reading being
    /// watched (`settling`).
    pub fn waiting(&self) -> bool {
        self.render_pressure.is_some()
            || self.wire_pending
            || self.parked_pending
            || !self.stand_ins.is_empty()
            || !self.restoring.is_empty()
            || self.strained_at.is_some()
    }

    /// Near the budget (the Bounding Box Threshold then boxes items while
    /// the view is navigated).
    pub fn pressed(&self) -> bool {
        self.last.is_some_and(over_low)
    }
}

/// Optional shading may only use the headroom left below the mesh
/// recovery mark, after accounting for the meshes waiting to upload.
fn apply_optional_surface_budget(
    gpu: &mut crate::gpu::ViewportGpu,
    sample: Sample,
    pending_triangles: u64,
    boxing: bool,
) -> bool {
    let remaining = LOW * sample.budget as f64
        - sample.used as f64
        - pending_triangles as f64 * UNBUILT_PER_TRIANGLE;
    let pressure = boxing || remaining <= 0.;
    let peeled = pressure && gpu.drop_peel();
    let dropped_aa = pressure && gpu.release_progressive_aa();
    gpu.budget_optional_surfaces(if pressure { 0 } else { remaining as u64 }, pressure)
        || peeled
        || dropped_aa
}

/// One Depth32Float shadow layer, with no mip levels or MSAA.
pub(crate) fn shadow_map_bytes(size: u32) -> u64 {
    u64::from(size).pow(2) * u64::from(std::mem::size_of::<f32>() as u32)
}

/// Reserve optional reflection storage only when the mesh estimate fits first.
fn reflection_budget(
    sample: Sample,
    pending: u64,
    resident: u64,
    requested: bool,
) -> (bool, Sample) {
    let extra = crate::environment_gpu::reflection_bytes().saturating_sub(resident);
    let projected = Sample {
        used: sample
            .used
            .saturating_add((pending as f64 * UNBUILT_PER_TRIANGLE) as u64)
            .saturating_add(extra),
        ..sample
    };
    let allowed = requested && !over_low(projected);
    let reserved = if allowed { extra } else { 0 };
    (
        allowed,
        Sample {
            used: sample.used.saturating_add(reserved),
            ..sample
        },
    )
}

#[test]
fn reflection_budget_reserves_only_new_bytes_and_yields_to_meshes() {
    let bytes = crate::environment_gpu::reflection_bytes();
    let sample = Sample {
        used: bytes,
        budget: 4 * bytes,
    };
    let (allowed, reserved) = reflection_budget(sample, 0, 0, true);
    assert!(allowed);
    assert_eq!(reserved.used, 2 * bytes);
    let (allowed, resident) = reflection_budget(sample, 0, bytes, true);
    assert!(allowed);
    assert_eq!(resident.used, sample.used);
    let (allowed, fallback) = reflection_budget(sample, bytes, bytes, true);
    assert!(!allowed);
    assert_eq!(fallback.used, sample.used);
}

/// Whether a reading is past the low mark of its budget.
fn over_low(s: Sample) -> bool {
    s.budget > 0 && s.used as f64 > LOW * s.budget as f64
}

/// A driver sample and the capacity used to calculate Auto headroom.
#[derive(Clone, Copy, Debug)]
struct Reading {
    sample: Sample,
    capacity: Option<u64>,
}

impl Reading {
    fn auto_limit(self) -> Option<u64> {
        let capacity = self.capacity.filter(|&bytes| bytes > 0)?;
        let headroom = AUTO_MIN_HEADROOM
            .max(capacity / AUTO_HEADROOM_DIVISOR)
            .min(capacity / AUTO_MAX_HEADROOM_DIVISOR);
        Some((capacity - headroom).min(self.sample.budget))
    }

    fn limited(self, gb: Option<u32>, env: Option<u64>) -> Sample {
        let cap = match gb {
            None => self.auto_limit(),
            Some(_) => manual_cap(gb),
        };
        Sample {
            budget: env
                .into_iter()
                .chain(cap)
                .fold(self.sample.budget, u64::min),
            ..self.sample
        }
    }

    fn effective(self, gb: Option<u32>) -> Sample {
        self.limited(
            gb,
            pretend_budget(std::env::var(BUDGET_ENV).ok().as_deref()),
        )
    }
}

/// The card's memory use and budget, where the platform says.
#[cfg(target_os = "macos")]
fn read_card(state: &egui_wgpu::RenderState) -> Option<Reading> {
    use egui_wgpu::wgpu::hal::api::Metal;
    let device = &state.device;
    // SAFETY: `as_hal` lends the Metal device wgpu owns for this call only.
    // We read two counters from it and keep no handle, issue no commands
    // and change no state, so wgpu's own use of the device is unaffected.
    let hal = unsafe { device.as_hal::<Metal>() }?;
    let raw = hal.raw_device().lock();
    let budget = raw.recommended_max_working_set_size();
    Some(Reading {
        sample: Sample {
            used: raw.current_allocated_size(),
            budget,
        },
        // On unified memory this is the GPU allowance, independent of total RAM.
        capacity: Some(budget),
    })
}

/// Raw driver counters for the test and performance probes.
#[cfg(test)]
pub fn sample(state: &egui_wgpu::RenderState) -> Option<Sample> {
    read_card(state).map(|reading| reading.sample)
}

/// Half the computer's memory (read once); no limit when unknown.
fn half_the_memory() -> u64 {
    static HALF: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    *HALF.get_or_init(|| {
        let total = sysinfo::System::new().ok().map_or(0, |mut s| {
            s.refresh_memory_specifics(sysinfo::MemoryRefreshKind::nothing().with_ram());
            s.total_memory()
        });
        if total == 0 { u64::MAX } else { total / 2 }
    })
}

/// Bytes of built lists the viewport keeps for edits to patch
/// (gpu_scene.rs `Resident::release`): an eighth of the computer's memory,
/// 2 GB at least. The meshes being edited rarely come near it; a scene
/// with thousands of meshes selected would.
pub fn list_budget() -> u64 {
    (half_the_memory() / 4).max(2 << 30)
}

/// The card's memory use and budget, where the platform says: through
/// Vulkan, the driver's own count for this app and what it may use
/// (`VK_EXT_memory_budget`). Without it a scene bigger than the card kept
/// every item on it: Windows then moves what doesn't fit to the
/// computer's memory, and each frame took minutes (a 47-million-triangle
/// scene, about 20 GB, on a 12 GB card; 2026-12-04).
#[cfg(not(target_os = "macos"))]
fn read_card(state: &egui_wgpu::RenderState) -> Option<Reading> {
    // Drawing through DirectX 12 instead (huge-scene B5): Windows asks
    // DXGI. Without a reading, a scene bigger than the card was never
    // boxed there either.
    #[cfg(target_os = "windows")]
    {
        vulkan_sample(state).or_else(|| dx12_sample(state))
    }
    #[cfg(not(target_os = "windows"))]
    {
        vulkan_sample(state)
    }
}

/// The reading through Vulkan (`read_card`); `None` when wgpu draws with
/// another backend or the driver lacks the budget extension.
#[cfg(not(target_os = "macos"))]
fn vulkan_sample(state: &egui_wgpu::RenderState) -> Option<Reading> {
    use ash::vk;
    use egui_wgpu::wgpu::hal::api::Vulkan;
    let device = &state.device;
    // SAFETY: `as_hal` lends the Vulkan device wgpu owns for this call
    // only. We read the physical device's memory counters and keep no
    // handle, issue no commands and change no state.
    let hal = unsafe { device.as_hal::<Vulkan>() }?;
    let instance = hal.shared_instance();
    // wgpu enables both extensions whenever the driver has them.
    if !hal
        .enabled_device_extensions()
        .contains(&ash::ext::memory_budget::NAME)
        || !instance
            .extensions()
            .contains(&ash::khr::get_physical_device_properties2::NAME)
    {
        return None;
    }
    let query = ash::khr::get_physical_device_properties2::Instance::new(
        instance.entry(),
        instance.raw_instance(),
    );
    let mut budgets = vk::PhysicalDeviceMemoryBudgetPropertiesEXT::default();
    let mut properties = vk::PhysicalDeviceMemoryProperties2::default().push_next(&mut budgets);
    // SAFETY: the physical device belongs to this instance, the instance
    // has the query's extension (checked above), and the device has the
    // budget extension, so the driver fills the chained struct.
    unsafe {
        query.get_physical_device_memory_properties2(hal.raw_physical_device(), &mut properties);
    }
    let memory = properties.memory_properties;
    let heaps: Vec<Heap> = (0..memory.memory_heap_count as usize)
        .map(|i| Heap {
            on_card: memory.memory_heaps[i]
                .flags
                .contains(vk::MemoryHeapFlags::DEVICE_LOCAL),
            used: budgets.heap_usage[i],
            budget: budgets.heap_budget[i],
        })
        .collect();
    // Only a card with memory of its own is held to it: a chip built into
    // the processor draws from the computer's memory whatever its pools
    // are called (some name a small one "the card's").
    let own = state.adapter.get_info().device_type == egui_wgpu::wgpu::DeviceType::DiscreteGpu;
    let sample = card_sample(&heaps, own)?;
    let capacity = if own {
        memory.memory_heaps[..memory.memory_heap_count as usize]
            .iter()
            .filter(|heap| heap.flags.contains(vk::MemoryHeapFlags::DEVICE_LOCAL))
            .map(|heap| heap.size)
            .sum()
    } else {
        sample.budget
    };
    Some(Reading {
        sample,
        capacity: Some(capacity),
    })
}

/// The reading through DXGI when wgpu draws with DirectX 12: the adapter
/// in use's own count and budget for this app
/// (`IDXGIAdapter3::QueryVideoMemoryInfo`), for its local memory (the
/// card's) and non-local memory (the computer's, lent to it). Held to the
/// same rule as Vulkan's pools (`card_sample`).
#[cfg(target_os = "windows")]
fn dx12_sample(state: &egui_wgpu::RenderState) -> Option<Reading> {
    use egui_wgpu::wgpu::hal::api::Dx12;
    use windows::Win32::Graphics::Dxgi::{
        DXGI_MEMORY_SEGMENT_GROUP_LOCAL, DXGI_MEMORY_SEGMENT_GROUP_NON_LOCAL,
    };
    // SAFETY: `as_hal` lends the DirectX 12 adapter wgpu owns for this
    // call only. We read its memory counters and keep no handle, issue no
    // commands and change no state.
    let hal = unsafe { state.adapter.as_hal::<Dx12>() }?;
    let adapter = hal.raw_adapter();
    let heaps: Vec<Heap> = [
        (DXGI_MEMORY_SEGMENT_GROUP_LOCAL, true),
        (DXGI_MEMORY_SEGMENT_GROUP_NON_LOCAL, false),
    ]
    .into_iter()
    .filter_map(|(group, on_card)| {
        let info = adapter.query_video_memory_info(group).ok()?;
        Some(Heap {
            on_card,
            used: info.CurrentUsage,
            budget: info.Budget,
        })
    })
    .collect();
    let own = state.adapter.get_info().device_type == egui_wgpu::wgpu::DeviceType::DiscreteGpu;
    let sample = card_sample(&heaps, own)?;
    let capacity = if own {
        // SAFETY: `adapter` is the live DXGI adapter borrowed from wgpu.
        // GetDesc1 only reads its description.
        unsafe { adapter.GetDesc1() }
            .ok()
            .map(|desc| desc.DedicatedVideoMemory as u64)
    } else {
        Some(sample.budget)
    };
    Some(Reading { sample, capacity })
}

/// One of the driver's memory pools, as `VK_EXT_memory_budget` (or DXGI)
/// reports it.
#[cfg_attr(target_os = "macos", allow(dead_code))]
#[derive(Clone, Copy, Debug)]
struct Heap {
    /// The card's own memory, not the computer's memory lent to it.
    on_card: bool,
    used: u64,
    budget: u64,
}

/// The reading from the driver's pools, added up: only those on the card
/// when it has memory of its `own`, every pool otherwise. `None` when no
/// such pool has a budget, so the watch never works from a made-up number.
#[cfg_attr(target_os = "macos", allow(dead_code))]
fn card_sample(heaps: &[Heap], own: bool) -> Option<Sample> {
    let on_card = || {
        heaps
            .iter()
            .filter(move |h| (h.on_card || !own) && h.budget > 0)
    };
    on_card().next()?;
    Some(Sample {
        used: on_card().map(|h| h.used).sum(),
        budget: on_card().map(|h| h.budget).sum(),
    })
}

/// `BUDGET_ENV`'s value as bytes; `None` unless it is a whole number of
/// megabytes above zero.
fn pretend_budget(value: Option<&str>) -> Option<u64> {
    let megabytes: u64 = value?.trim().parse().ok()?;
    (megabytes > 0).then(|| megabytes.saturating_mul(1 << 20))
}

fn manual_cap(gb: Option<u32>) -> Option<u64> {
    gb.filter(|&gb| gb > 0).map(|gb| u64::from(gb) * GIB)
}

#[cfg(test)]
fn capped(sample: Sample, env: Option<u64>, gb: u32) -> Sample {
    Reading {
        sample,
        capacity: None,
    }
    .limited(Some(gb), env)
}

impl Operandi {
    fn wants_prefiltered_reflections(&self) -> bool {
        let current = if self.view_passive {
            self.drawing_view
        } else {
            self.active_view
        };
        std::iter::once(&self.display)
            .chain(
                self.displays
                    .iter()
                    .filter(|&(&key, _)| key != current)
                    .map(|(_, display)| display),
            )
            .any(|display| crate::view::advanced_view::rough_reflections(&display.settings))
    }

    /// Once a frame: read the card (every `EVERY`) and update the
    /// stand-ins from the items the views draw.
    pub(crate) fn watch_gpu_memory(&mut self) {
        if self.gpu_memory.frozen {
            return;
        }
        if !self.gpu_memory.stand_ins.is_empty() {
            for id in self.edited_for_memory() {
                if self.gpu_memory.stand_ins.remove(&id) {
                    self.gpu_memory.restoring.insert(id);
                }
            }
        }
        #[cfg(test)]
        if self.gpu_memory.replaying_readings {
            return;
        }
        let Some(gpu) = &self.viewport_gpu else {
            return;
        };
        let limit = self.viewport_preferences.limit_card_memory_gb;
        let wants_reflections = self.wants_prefiltered_reflections();
        let changed = self.gpu_memory.reflections_requested != wants_reflections;
        self.gpu_memory.reflections_requested = wants_reflections;
        if !self.gpu_memory.due(limit) && !changed {
            return;
        }
        let backend = format!("{:?}", gpu.state.adapter.get_info().backend);
        let reading = read_card(&gpu.state);
        #[cfg(test)]
        let reading = self
            .gpu_memory
            .test_card_reading(reading, gpu.reflection_bytes());
        self.gpu_memory.auto_limit_bytes = reading.and_then(Reading::auto_limit);
        let Some(reading) = reading else {
            if let Some(gpu) = &mut self.viewport_gpu {
                gpu.allow_reflections(wants_reflections);
                gpu.budget_shadows(super::viewport_shadows::FALLBACK_BUDGET);
            }
            if let Some(line) = self.gpu_memory.log_line(None, &backend) {
                crate::log_ring::log_line!("{line}");
            }
            return;
        };
        let sample = reading.effective(limit);
        let limited_wire = self.resident_cache.budget_limits_wire();
        self.resident_cache.set_card_budget(sample.budget);
        if self.gpu_memory.stand_ins.is_empty() {
            self.gpu_memory.returning_after_render = false;
            self.gpu_memory.edited_during_render.clear();
        }
        self.gpu_memory.wire_pending = limited_wire || self.resident_cache.budget_limits_wire();
        let held = gpu.held_bytes();
        let peel = gpu.peel_bytes();
        self.gpu_memory.own = Some(held);
        // Geometry kept for items no view shows (gpu_scene.rs `park`) is
        // the first to go: near the budget the views let it go with their
        // next frame (`pressed`), and nothing is planned on a reading that
        // still counts it.
        let released = over_low(sample) && self.release_hidden_meshes();
        self.gpu_memory.parked_pending = (released
            || (self.resident_cache.any_parked() && over_low(sample)))
            && !self.gpu_memory.parked_pending;
        if self.gpu_memory.parked_pending {
            self.gpu_memory.last = Some(sample);
            return;
        }
        let evaluated = self.memory_display();
        let scene = evaluated.as_ref().unwrap_or(&self.editor.scene);
        let items = self.triangles_in(scene);
        let keep: BTreeSet<_> = self
            .edited_for_memory()
            .into_iter()
            .chain(self.resident_cache.parked_items())
            .collect();
        let render = RenderBudget::current(&self.render);
        let gpu = self
            .viewport_gpu
            .as_mut()
            .expect("read the viewport device above");
        let watch = &mut self.gpu_memory;
        watch
            .prices
            .retain(|id, (mesh, _)| scene.item(*id).is_some_and(|i| i.mesh.cache_id() == *mesh));
        let pending: u64 = items.iter().filter(|i| !i.2).map(|i| i.1).sum();
        let shadow_bytes = gpu.shadow_bytes();
        let demand =
            sample.used.saturating_sub(shadow_bytes) as f64 + pending as f64 * UNBUILT_PER_TRIANGLE;
        let shadow_headroom = (LOW * sample.budget as f64 - demand).max(0.) as u64;
        if gpu.budget_shadows(shadow_headroom) {
            // Let the driver retire the old maps before considering boxes.
            watch.last = Some(sample);
            watch.wire_pending = true;
            return;
        }
        let Some(sample) = watch.budget_optional_shading(gpu, sample, pending, wants_reflections)
        else {
            return;
        };
        if !watch.stand_ins.is_empty()
            || sample.used as f64 + pending as f64 * UNBUILT_PER_TRIANGLE
                > LOW * sample.budget as f64
        {
            for &(id, _, built) in items.iter() {
                if let Some(bytes) = gpu.mesh_bytes(id)
                    && let Some(item) = scene.item(id)
                {
                    watch.prices.insert(id, (item.mesh.cache_id(), bytes));
                } else if built {
                    // A copy that became shared no longer frees its former allocation.
                    watch.prices.remove(&id);
                }
            }
            let views = gpu.budget_views();
            // Some views have no recent depth target. Unknown visibility has
            // visible priority, so recovery can start on an idle viewport.
            if let Some(promoted) =
                watch
                    .visibility
                    .sample(scene, &items, &keep, &views, &watch.stand_ins)
            {
                watch.prioritize_promoted(promoted);
            }
        } else {
            watch.visibility.clear();
            watch.prices.clear();
        }
        watch.plan_reading(sample, &items, &keep, render, Instant::now());
        if let Some(line) = self.gpu_memory.log_line(Some(sample), &backend) {
            // The driver also sees staging and non-mesh allocations. Report the
            // viewport's own counters alongside it to distinguish rebuilds.
            crate::log_ring::log_line!(
                "{line} (mesh lists {} MiB held, shadows {} MiB, depth peeling {} MiB, other {:.1} GB, {} MiB uploaded total, final render may use card {})",
                held >> 20,
                shadow_bytes >> 20,
                peel >> 20,
                sample.used.saturating_sub(held + shadow_bytes + peel) as f64
                    / (1_u64 << 30) as f64,
                gpu.uploaded_bytes() >> 20,
                self.render.may_be_using_card()
            );
        }
    }

    /// While items are boxes, or the watch is waiting to see whether a
    /// high reading stays, ask for another frame at the next reading.
    /// Frames otherwise come only with input, so with the pointer still
    /// the boxes waited: they came back only while the mouse moved.
    pub(crate) fn wake_for_gpu_memory(&self, ctx: &eframe::egui::Context) {
        if self.gpu_memory.waiting() {
            // At frame end the last admission can empty stand_ins after the
            // view has already painted its boxes. Keep waking until it draws.
            ctx.request_repaint_after(EVERY);
        }
    }

    /// A mesh with every face hidden still belongs to the view's item
    /// list. Dropping its parked flag alone never released its buffers.
    fn release_hidden_meshes(&mut self) -> bool {
        let mut released = false;
        for item in &self.editor.scene.items {
            if crate::gpu_scene::hidden_whole(item) && self.resident_cache.holds(item.id) {
                self.resident_cache.forget(item.id);
                if let Some(gpu) = self.viewport_gpu.as_mut() {
                    gpu.release_mesh_buffers(item.id);
                }
                released = true;
            }
        }
        released
    }

    fn edited_for_memory(&self) -> Vec<u64> {
        if self.editor.session.live.is_some() {
            self.editor.scene.shown_active_meshes()
        } else {
            self.editor.scene.ready_to_edit_meshes()
        }
    }

    /// Each drawn item's weight for the watch (gpu_scene.rs `weight`: its
    /// triangles as `drawn_triangles` counts them, a lookup per item for
    /// those on the card, with patches counted far lighter), and whether
    /// it is built (on the card) yet.
    #[cfg(test)]
    pub(crate) fn item_triangles(&self) -> Vec<(u64, u64, bool)> {
        let shown = self.memory_display();
        self.triangles_in(shown.as_ref().unwrap_or(&self.editor.scene))
            .to_vec()
    }

    pub(crate) fn memory_display(&self) -> Option<operandi_core::Scene> {
        self.resident_cache
            .has_stack(&self.editor.scene)
            .then(|| self.editor.evaluated_display())
            .flatten()
    }

    fn triangles_in(
        &self,
        scene: &operandi_core::Scene,
    ) -> crate::gpu_scene::triangle_counts::Weights {
        self.resident_cache.memory_weights(
            scene,
            self.editor.revision,
            &self.gpu_memory.manual_unloads,
            || self.count_memory_weights(scene),
        )
    }

    fn count_memory_weights(&self, scene: &operandi_core::Scene) -> Vec<(u64, u64, bool)> {
        let hidden = scene.display_hidden();
        let shown = || {
            scene.items.iter().filter(|i| {
                !self.gpu_memory.manual_unloads.contains(&i.id)
                    && ((i.visible
                        && !hidden.contains(&i.id)
                        && !crate::gpu_scene::hidden_whole(i)
                        && !operandi_core::muscle::is_muscle(i))
                        || self.resident_cache.parked(i.id))
            })
        };
        // This view's meshes not being edited draw see-through, from stored
        // surfaces (gpu.rs `needs_stored_fill`): the cache knows it only
        // once a view has drawn, which a scene opened as the app starts
        // has not.
        let mode = self
            .editor
            .inferred_mode()
            .unwrap_or(self.editor.scene.selection.mode);
        let stored = crate::gpu::Look::pair(&self.display, mode)[1].see_through();
        let lean = !stored
            && self
                .subdivision_cache
                .patched(shown(), crate::subdivision_view::patterned(scene));
        // How many shown items show each mesh: they share its patches,
        // and a big mesh's lists (gpu_scene.rs `OWN_SPACE_POLYGONS`).
        let mut sharers: operandi_core::fxhash::FxHashMap<usize, u64> = Default::default();
        for i in shown() {
            if lean || i.mesh.polygon_count() >= crate::gpu_scene::OWN_SPACE_POLYGONS {
                *sharers.entry(i.mesh.cache_id()).or_default() += 1;
            }
        }
        shown()
            .map(|i| {
                let sharers = sharers.get(&i.mesh.cache_id()).copied().unwrap_or(1);
                let edited = self.subdivision_cache.edited(i.id);
                let (triangles, built) = self.resident_cache.weight(i, lean, edited, sharers);
                (i.id, triangles, built)
            })
            .collect()
    }
}

#[cfg(test)]
mod orbit_counts_tests;
#[cfg(test)]
mod recovery_tests;

#[cfg(test)]
mod tests {
    /// Prints the card's reading as the watch sees it, on the backend
    /// `WGPU_BACKEND` names (huge-scene B5: DirectX 12 had none). Run on
    /// the machine to check, e.g. on Windows:
    /// `WGPU_BACKEND=dx12 cargo test --release -p operandi-app -- reading_on_this_card --ignored --nocapture`.
    #[test]
    #[ignore = "needs a graphics card; prints its reading"]
    fn reading_on_this_card() {
        let state = crate::performance_tests::headless_gpu().expect("graphics device");
        let info = state.adapter.get_info();
        println!(
            "B5 {:?} on {:?}: {:?}",
            info.backend,
            info.name,
            super::read_card(&state)
        );
    }

    use super::*;

    const GB: u64 = 1 << 30;

    fn reading_with_capacity(capacity: Option<u64>, budget: u64) -> Reading {
        Reading {
            sample: Sample { used: GB, budget },
            capacity,
        }
    }

    #[test]
    fn auto_reserves_headroom_and_respects_the_driver_budget() {
        for (capacity, budget, expected) in [
            (4 * GB, 4 * GB, 5 * GB / 2),
            (20 * GB, 19 * GB, 16 * GB),
            (20 * GB, 12 * GB, 12 * GB),
            // A very small card keeps half its allowance for the viewport.
            (GB, GB, GB / 2),
            // Metal uses the recommended working set for both inputs.
            (10 * GB, 10 * GB, 8 * GB),
        ] {
            let reading = reading_with_capacity(Some(capacity), budget);
            assert_eq!(reading.auto_limit(), Some(expected));
            assert_eq!(
                reading.limited(None, None),
                Sample {
                    used: GB,
                    budget: expected
                }
            );
        }
    }

    #[test]
    fn auto_without_capacity_falls_back_to_the_driver_budget() {
        for capacity in [None, Some(0)] {
            let reading = reading_with_capacity(capacity, 12 * GB);
            assert_eq!(reading.auto_limit(), None);
            assert_eq!(reading.limited(None, None), reading.sample);
            assert_eq!(reading.limited(None, Some(4 * GB)).budget, 4 * GB);
        }
        let reading = reading_with_capacity(Some(12 * GB), 12 * GB);
        assert_eq!(reading.limited(Some(0), None), reading.sample);
        assert_eq!(reading.limited(Some(8), None).budget, 8 * GB);
        assert_eq!(reading.limited(None, Some(4 * GB)).budget, 4 * GB);
    }

    fn none() -> BTreeSet<u64> {
        BTreeSet::new()
    }

    #[test]
    fn the_mesh_being_edited_is_never_a_stand_in() {
        let mut w = MemoryWatch {
            stand_ins: BTreeSet::from([2]),
            ..Default::default()
        };
        let items = [(1, 1_000_000), (2, 6_000_000), (3, 2_000_000)];
        w.update(
            Sample {
                used: 9 * GB,
                budget: 10 * GB,
            },
            &items,
            &BTreeSet::from([2]),
        );
        assert!(!w.stand_ins.contains(&2));
        assert!(w.stand_ins.contains(&3), "the next heaviest goes instead");
    }

    #[test]
    fn under_the_budget_nothing_changes() {
        let mut w = MemoryWatch::default();
        w.update(
            Sample {
                used: GB,
                budget: 10 * GB,
            },
            &[(1, 1_000), (2, 9_000)],
            &none(),
        );
        assert!(w.stand_ins.is_empty());
        assert_eq!(w.note(ItemsOverMemory::ShowAsBoxes), None);
        assert!(!w.pressed());
    }

    #[test]
    fn near_the_budget_the_heaviest_items_become_stand_ins() {
        let mut w = MemoryWatch::default();
        // 9 of 10 GB in use; the 6M item alone brings it under 70%.
        let items = [(1, 1_000_000), (2, 6_000_000), (3, 2_000_000)];
        w.update(
            Sample {
                used: 9 * GB,
                budget: 10 * GB,
            },
            &items,
            &none(),
        );
        assert_eq!(w.stand_ins, BTreeSet::from([2]));
        assert_eq!(
            w.note(ItemsOverMemory::ShowAsBoxes).as_deref(),
            Some("1 item shown as a box: not enough card memory")
        );
        // Still high at the next reading: the card hasn't let go of it
        // yet, so nothing more goes.
        let high = Sample {
            used: 9 * GB,
            budget: 10 * GB,
        };
        w.update(high, &items, &none());
        assert_eq!(w.stand_ins, BTreeSet::from([2]));
        // Still high after that: the next heaviest goes too.
        w.update(high, &items, &none());
        assert_eq!(w.stand_ins, BTreeSet::from([2, 3]));
    }

    #[test]
    fn with_room_again_stand_ins_come_back_lightest_first() {
        let mut w = MemoryWatch {
            stand_ins: BTreeSet::from([2, 3]),
            ..Default::default()
        };
        let items = [(1, 1_000_000), (2, 6_000_000), (3, 2_000_000)];
        // 1M triangles in 1 GB of 10: item 3 (2 GB more) fits under 75%.
        let sample = Sample {
            used: GB,
            budget: 10 * GB,
        };
        w.update(sample, &items, &none());
        assert_eq!(w.stand_ins, BTreeSet::from([2]));
        // Item 2 would need 6 GB more at 1 GB per million: 3 + 6 > 7.5.
        w.update(
            Sample {
                used: 3 * GB,
                budget: 10 * GB,
            },
            &items,
            &none(),
        );
        assert_eq!(w.stand_ins, BTreeSet::from([2]), "doesn't fit yet");
        // Deleted items stop being stand-ins.
        w.update(sample, &[(1, 1_000_000)], &none());
        assert!(w.stand_ins.is_empty());
    }

    #[test]
    fn many_stand_ins_come_back_in_a_few_readings() {
        // Ten thousand light stand-ins, a megabyte each at the measured
        // cost, and 6.5 GB of room: one reading brings back the 3.3 GB
        // that fit in half of it, the next ones half of what room is left,
        // until use is over the 7 GB under which stand-ins return.
        let items: Vec<(u64, u64)> = std::iter::once((0, 1_000_000))
            .chain((1..=10_000).map(|id| (id, 1_000)))
            .collect();
        let mut w = MemoryWatch {
            stand_ins: (1..=10_000).collect(),
            ..Default::default()
        };
        let reading = |w: &mut MemoryWatch| {
            // What the card holds once the returned ones are built.
            let held = 1_000_000 + 1_000 * (10_000 - w.stand_ins.len() as u64);
            w.update(
                Sample {
                    used: held * 1_024,
                    budget: 10 * GB,
                },
                &items,
                &none(),
            );
        };
        reading(&mut w);
        let after_one = 10_000 - w.stand_ins.len();
        assert!((3_300..3_500).contains(&after_one), "{after_one}");
        assert!(!w.stand_ins.contains(&1), "lightest (then lowest) first");
        for _ in 0..4 {
            reading(&mut w);
        }
        // It stays under the 7.5 GB a return may reach.
        let back = 10_000 - w.stand_ins.len();
        assert!(back > 6_000, "{back}");
        let used = (1_000_000 + 1_000 * back as u64) * 1_024;
        assert!((used as f64) < RETURN * (10 * GB) as f64);
    }

    #[test]
    fn a_budget_dip_on_resident_geometry_needs_a_second_reading() {
        let items: Vec<_> = (0..1856).map(|id| (id, 25_000, true)).collect();
        let mut w = MemoryWatch {
            own: Some(3 * GB),
            ..Default::default()
        };
        w.with_the_apps_waits();
        let start = Instant::now();
        let read = |w: &mut MemoryWatch, budget_tenths: u64, tick: u32| {
            let sample = Sample {
                used: 3 * GB,
                budget: budget_tenths * GB / 10,
            };
            w.plan_at(sample, &items, &none(), start + EVERY * tick);
        };
        read(&mut w, 109, 0);
        read(&mut w, 23, 1);
        assert_eq!(w.stand_ins.len(), 0, "one dip on a fully loaded scene");
        assert!(w.waiting(), "an idle viewport must take the next sample");
        read(&mut w, 87, 2);
        assert!(w.stand_ins.is_empty());
        assert!(!w.waiting());
        read(&mut w, 23, 3);
        read(&mut w, 23, 4);
        assert!(!w.stand_ins.is_empty(), "a sustained shortfall needs boxes");
    }

    #[test]
    fn a_budget_dip_with_geometry_still_to_upload_keeps_the_hard_limit() {
        let mut watch = MemoryWatch::default();
        watch.with_the_apps_waits();
        let items = [(1, 5_000_000, true), (2, 5_000_000, false)];
        let mut sample = Sample {
            used: 3 * GB,
            budget: 11 * GB,
        };
        let now = Instant::now();
        watch.plan_at(sample, &items, &none(), now);
        assert!(watch.stand_ins.is_empty());
        sample.budget = 2 * GB;
        watch.plan_at(sample, &items, &none(), now + EVERY);
        assert!(!watch.stand_ins.is_empty());
    }

    /// The 13-million-polygon mesh of the 2026-12-04 scene: the card reads
    /// far over the high mark right after it is sent and settles under it.
    /// No box for the passing reading; a box if it stays.
    #[test]
    fn a_passing_high_reading_with_everything_built_makes_no_box() {
        let items = [(1, 34_000_000, true), (2, 13_000_000, true)];
        let budget = 12 * GB;
        let mut w = MemoryWatch {
            settle: Duration::from_secs(2),
            ..Default::default()
        };
        let t0 = Instant::now();
        let at = |ms: u64| t0 + Duration::from_millis(ms);
        let read = |w: &mut MemoryWatch, used: u64, ms: u64| {
            w.plan_at(Sample { used, budget }, &items, &none(), at(ms));
        };
        read(&mut w, 5 * GB, 0);
        read(&mut w, 21 * GB / 2, 250);
        assert!(w.stand_ins.is_empty(), "the mesh has just arrived");
        // The same with a few small items still to build, as it was read.
        let mut more = items.to_vec();
        more.push((3, 900_000, false));
        w.plan_at(
            Sample {
                used: 21 * GB / 2,
                budget,
            },
            &more,
            &none(),
            at(300),
        );
        assert!(w.stand_ins.is_empty(), "nor with small items waiting");
        read(&mut w, 8 * GB, 500);
        read(&mut w, 8 * GB, 3_000);
        assert!(w.stand_ins.is_empty(), "it settled");
        // Staying that high is something else.
        read(&mut w, 21 * GB / 2, 4_000);
        read(&mut w, 21 * GB / 2, 5_000);
        assert!(w.stand_ins.is_empty(), "not for two seconds yet");
        read(&mut w, 21 * GB / 2, 6_100);
        assert!(!w.stand_ins.is_empty(), "it stayed");
        // Past the budget itself nothing waits.
        let mut w = MemoryWatch {
            settle: Duration::from_secs(2),
            ..Default::default()
        };
        read(&mut w, 13 * GB, 0);
        assert!(!w.stand_ins.is_empty());
    }

    /// A stand-in that came back and had to go again doesn't come back at
    /// the scene's average price: it cost what the card gained.
    #[test]
    fn a_mesh_that_came_back_and_went_again_is_priced_at_what_it_added() {
        let mut items: Vec<(u64, u64, bool)> = (1..=34).map(|id| (id, 1_000_000, true)).collect();
        items.push((100, 13_000_000, true));
        let budget = 12 * GB;
        let mut w = MemoryWatch::default();
        let t0 = Instant::now();
        let read = |w: &mut MemoryWatch, used: u64, s: u64| {
            let now = t0 + Duration::from_secs(s);
            w.plan_at(Sample { used, budget }, &items, &none(), now);
        };
        read(&mut w, 21 * GB / 2, 0);
        assert!(w.stand_ins.contains(&100), "the heavier one goes");
        // As a box it looks affordable (5 GB for 34M triangles): back.
        read(&mut w, 5 * GB, 1);
        assert!(w.stand_ins.is_empty());
        // It wasn't: 5.5 GB more. It goes, and stays gone.
        read(&mut w, 21 * GB / 2, 2);
        assert!(w.stand_ins.contains(&100));
        for s in 3..200 {
            read(&mut w, 5 * GB, s);
        }
        assert!(w.stand_ins.contains(&100), "priced at what it added");
    }

    #[test]
    fn items_that_go_again_soon_after_coming_back_wait_longer() {
        // A scene whose items cost far more than their triangles show
        // while most are boxes: each return brings back more than fits,
        // and the next reading boxes them again. The watch learns the cost
        // and waits longer each time, so the swings die down.
        let items: Vec<(u64, u64, bool)> = (1..=1_000).map(|id| (id, 1_000, true)).collect();
        let mut w = MemoryWatch {
            calm: Duration::from_secs(1),
            ..Default::default()
        };
        let t0 = Instant::now();
        let at = |s: u64| t0 + Duration::from_secs(s);
        // Every item drawn: over the budget, items go.
        let full = |w: &MemoryWatch| (1_000 - w.stand_ins.len() as u64) * 1_000 * 10_000;
        w.plan_at(
            Sample {
                used: full(&w),
                budget: 10 * GB,
            },
            &items,
            &none(),
            at(0),
        );
        let boxed = w.stand_ins.len();
        assert!(boxed > 0);
        // The card reads low half a second later (the rest of an item's
        // cost isn't on it): too soon, nothing comes back.
        let low = Sample {
            used: GB,
            budget: 10 * GB,
        };
        w.plan_at(low, &items, &none(), at(0) + Duration::from_millis(500));
        assert_eq!(w.stand_ins.len(), boxed, "calm after boxing");
        // After the calm some come back, at no less than the cost learned.
        w.plan_at(low, &items, &none(), at(2));
        let back = boxed - w.stand_ins.len();
        assert!(back > 0);
        assert!(
            back as f64 * 1_000. * 10_000. <= (RETURN * (10 * GB) as f64 - GB as f64),
            "{back} returned at the learned cost"
        );
        // They overflow again right away: the calm doubles.
        w.plan_at(
            Sample {
                used: 9 * GB,
                budget: 10 * GB,
            },
            &items,
            &none(),
            at(3),
        );
        assert_eq!(w.calm, Duration::from_secs(2));
        let n = w.stand_ins.len();
        w.plan_at(low, &items, &none(), at(4));
        assert_eq!(w.stand_ins.len(), n, "waits the longer calm");
        w.plan_at(low, &items, &none(), at(6));
        assert!(w.stand_ins.len() < n);
    }

    #[test]
    fn items_not_built_yet_are_planned_before_they_are_built() {
        // A scene just opened: nothing on the card, 40M triangles to build
        // against a 4 GB budget, too many even with the light wire's
        // 0.18 KB a triangle.
        let mut w = MemoryWatch::default();
        let items = [
            (1, 20_000_000, false),
            (2, 15_000_000, false),
            (3, 4_000_000, false),
            (4, 1_000_000, false),
        ];
        let empty = Sample {
            used: 0,
            budget: 4 * GB,
        };
        w.plan(empty, &items, &none());
        assert_eq!(
            w.stand_ins,
            BTreeSet::from([1, 2]),
            "the heaviest wait as boxes"
        );
        // A small scene keeps everything.
        let mut w = MemoryWatch::default();
        w.plan(
            empty,
            &[(1, 2_000_000, false), (2, 1_000_000, true)],
            &none(),
        );
        assert!(w.stand_ins.is_empty());
    }

    #[test]
    fn items_not_built_count_at_the_light_wires_cost_at_most() {
        // 1M triangles held in 3 GB (3 KB each): 1.5M more fit.
        let budget = 10 * GB;
        let mut w = MemoryWatch::default();
        let mut items = [
            (1, 1_000_000, true),
            (2, 1_500_000, false),
            (3, 500_000, false),
        ];
        let held = Sample {
            used: 3 * GB,
            budget,
        };
        w.plan(held, &items[..2], &none());
        assert!(w.stand_ins.is_empty());
        // 2M more would reach 9 GB at that cost, but they will have the
        // light wire (`UNBUILT_PER_TRIANGLE`): nothing is boxed ahead...
        w.plan(held, &items, &none());
        assert!(w.stand_ins.is_empty());
        // ...and when they turn out as dear as the first, the reading
        // after they are built boxes the heaviest.
        items[1].2 = true;
        items[2].2 = true;
        let dear = Sample {
            used: 9 * GB,
            budget,
        };
        w.plan(dear, &items, &none());
        assert_eq!(w.stand_ins, BTreeSet::from([2]));
    }

    #[test]
    fn the_cards_own_memory_is_the_reading() {
        // A 12 GB card holding 20 GB: 11 GB on the card, the rest in the
        // computer's memory the system lends it.
        let card = Heap {
            on_card: true,
            used: 11 * GB,
            budget: 11 * GB + GB / 2,
        };
        let lent = Heap {
            on_card: false,
            used: 9 * GB,
            budget: 60 * GB,
        };
        assert_eq!(
            card_sample(&[card, lent], true),
            Some(Sample {
                used: card.used,
                budget: card.budget
            })
        );
        // No pool on the card, or one without a budget: no reading.
        assert_eq!(card_sample(&[lent], true), None);
        assert_eq!(card_sample(&[Heap { budget: 0, ..card }], true), None);
        assert_eq!(card_sample(&[], true), None);
        // A chip that shares the computer's memory isn't held to the
        // small pool some drivers call its own.
        let small = Heap {
            on_card: true,
            used: GB / 4,
            budget: GB / 2,
        };
        assert_eq!(
            card_sample(&[small, lent], false),
            Some(Sample {
                used: small.used + lent.used,
                budget: small.budget + lent.budget
            })
        );
    }

    /// 47 million triangles over 1,856 items, none built yet.
    fn motorbike() -> Vec<(u64, u64, bool)> {
        (0..1856u64)
            .map(|i| (i, if i == 0 { 13_100_000 } else { 18_400 }, false))
            .collect()
    }

    #[test]
    fn a_scene_that_fits_with_the_light_wire_needs_no_box() {
        // On a 12 GB card: about 21 GB at six corners a stroke, about
        // 9 GB with one record at the plan's price, so nothing needs to
        // be a box.
        let sample = Sample {
            used: GB / 4,
            budget: 11 * GB,
        };
        let mut watch = MemoryWatch::default();
        watch.plan(sample, &motorbike(), &none());
        assert!(watch.stand_ins.is_empty());
    }

    #[test]
    fn a_scene_too_big_even_with_the_light_wire_boxes_its_heaviest_items() {
        let items = motorbike();
        let sample = Sample {
            used: GB / 4,
            budget: 6 * GB,
        };
        let mut watch = MemoryWatch::default();
        watch.plan(sample, &items, &none());
        assert!(watch.stand_ins.contains(&0));
        let kept: u64 = items
            .iter()
            .filter(|(id, _, _)| !watch.stand_ins.contains(id))
            .map(|&(_, t, _)| t)
            .sum();
        let estimate = sample.used as f64 + kept as f64 * UNBUILT_PER_TRIANGLE;
        assert!(estimate <= LOW * sample.budget as f64);
        assert!(kept > 0);
    }

    #[test]
    fn what_the_card_held_before_any_item_is_not_the_items_cost() {
        // The app alone holds 1 GB. The first small item of a scene that
        // fits comes up: its bytes, not the app's, price the rest.
        let budget = 12 * GB;
        let mut items = motorbike();
        let mut watch = MemoryWatch::default();
        watch.plan(Sample { used: GB, budget }, &items, &none());
        items[1].2 = true;
        let used = GB + items[1].1 * 180;
        watch.plan(Sample { used, budget }, &items, &none());
        assert!(watch.stand_ins.is_empty());
    }

    /// The app's own count of what the built lists took prices a
    /// triangle, not the card's reading, which holds much else (O2).
    #[test]
    fn the_apps_own_count_prices_a_triangle() {
        // An 8 GB card with 2 GB held by other things, and the first
        // thousand small items built at 58 bytes a triangle.
        let budget = 8 * GB;
        let mut items = motorbike();
        for item in &mut items[1..=1000] {
            item.2 = true;
        }
        let built: u64 = items[1..=1000].iter().map(|i| i.1).sum();
        let sample = Sample {
            used: 2 * GB + built * 58,
            budget,
        };
        // By the reading, each built triangle seems to cost over 150
        // bytes, and what is left to build no longer fits: boxes.
        let mut watch = MemoryWatch::default();
        watch.plan(sample, &items, &none());
        assert!(!watch.stand_ins.is_empty());
        // By the app's own count it is 58, and the scene fits.
        let mut watch = MemoryWatch {
            own: Some(built * 58),
            ..Default::default()
        };
        watch.plan(sample, &items, &none());
        assert!(watch.stand_ins.is_empty());
        // Nothing counted yet: the reading prices as before.
        let mut watch = MemoryWatch {
            own: Some(0),
            ..Default::default()
        };
        watch.plan(sample, &items, &none());
        assert!(!watch.stand_ins.is_empty());
    }

    #[test]
    fn a_few_built_items_dont_flood_the_scene_with_boxes() {
        // The first reading comes after a few items were built, the
        // app's own gigabyte looking like theirs: no flood of boxes.
        let budget = 12 * GB;
        let mut items = motorbike();
        for item in &mut items[1..40] {
            item.2 = true;
        }
        let mut watch = MemoryWatch::default();
        watch.plan(Sample { used: GB, budget }, &items, &none());
        assert!(watch.stand_ins.is_empty());
        // Too big even so (a 6 GB card): boxes, at every reading after.
        let budget = 6 * GB;
        let mut watch = MemoryWatch::default();
        for _ in 0..3 {
            watch.plan(Sample { used: GB, budget }, &items, &none());
            assert!(!watch.stand_ins.is_empty());
        }
    }

    /// The tester's scene (2026-12-04): everything a box but one small
    /// selected part, the card still holding a few hundred megabytes of
    /// other things. The boxes come back, at the plain price.
    #[test]
    fn boxes_come_back_when_only_a_small_mesh_is_built() {
        let budget = 12 * GB;
        let mut items = motorbike();
        items[5] = (5, 632, true);
        let keep = BTreeSet::from([5]);
        let mut w = MemoryWatch {
            stand_ins: (0..1856).filter(|id| *id != 5).collect(),
            ..Default::default()
        };
        let low = Sample {
            used: GB / 2,
            budget,
        };
        w.plan(low, &items, &keep);
        let back = 1855 - w.stand_ins.len();
        assert!(back > 100, "{back} came back at the first reading");
        // And with nothing built at all, and no price learned.
        let mut w = MemoryWatch {
            stand_ins: (0..1856).collect(),
            ..Default::default()
        };
        w.plan(low, &motorbike(), &none());
        assert!(w.stand_ins.len() < 1856);
    }

    /// Items boxed in a heavy form come back lighter: the price follows
    /// what they turn out to cost, so the heaviest mesh comes back too.
    #[test]
    fn the_price_follows_what_returned_items_turn_out_to_cost() {
        let budget = 12 * GB;
        let mut items: Vec<(u64, u64, bool)> = (1..=34).map(|id| (id, 1_000_000, true)).collect();
        items.push((100, 13_000_000, true));
        let mut w = MemoryWatch::default();
        let t0 = Instant::now();
        let mut s = 0;
        let mut read = |w: &mut MemoryWatch, used: u64| {
            s += 5;
            let now = t0 + Duration::from_secs(s);
            w.plan_at(Sample { used, budget }, &items, &none(), now);
        };
        // 550 bytes a triangle, far past the card: boxes, and that price.
        read(&mut w, 47_000_000 * 550);
        read(&mut w, 47_000_000 * 550);
        assert!(!w.stand_ins.is_empty());
        // From here the card holds 100 bytes for each triangle shown.
        let light = |w: &MemoryWatch| -> u64 {
            let shown: u64 = items
                .iter()
                .filter(|(id, _, _)| !w.stand_ins.contains(id))
                .map(|&(_, t, _)| t)
                .sum();
            shown * 100
        };
        for _ in 0..40 {
            let used = light(&w);
            read(&mut w, used);
        }
        assert!(w.stand_ins.is_empty(), "{:?}", w.stand_ins);
    }

    #[test]
    fn the_pretend_budget_is_whole_megabytes_above_zero() {
        assert_eq!(pretend_budget(Some("2048")), Some(2 * GB));
        assert_eq!(pretend_budget(Some(" 512 ")), Some(GB / 2));
        assert_eq!(pretend_budget(Some("0")), None);
        assert_eq!(pretend_budget(Some("lots")), None);
        assert_eq!(pretend_budget(None), None);
    }

    /// On a real card (skipped without one): a reading, where the driver
    /// gives one, has a budget, and prints for a look
    /// (`cargo test -p operandi-app a_real_card_reads -- --nocapture`).
    #[test]
    fn a_real_card_reads_with_a_budget() {
        let Some(state) = crate::performance_tests::headless_gpu() else {
            return;
        };
        let info = state.adapter.get_info();
        let reading = sample(&state);
        println!(
            "graphics memory on {:?} {} ({:?}): {reading:?}",
            info.backend, info.name, info.device_type
        );
        assert!(reading.is_none_or(|s| s.budget > 0));
    }

    #[test]
    fn the_log_says_what_the_card_holds_when_that_changes() {
        const GB: u64 = 1 << 30;
        let mut watch = MemoryWatch::default();
        let reading = |used| {
            Some(Sample {
                used,
                budget: 12 * GB,
            })
        };
        let first = watch.log_line(reading(4 * GB + GB / 2), "Vulkan").unwrap();
        assert_eq!(
            first,
            "Graphics memory (Vulkan): 4.5 GB used of 12.0 GB; 0 item(s) over budget"
        );
        // The same gigabyte: nothing new to say.
        assert!(watch.log_line(reading(4 * GB + GB / 4), "Vulkan").is_none());
        assert!(watch.log_line(reading(5 * GB), "Vulkan").is_some());
        watch.stand_ins.insert(7);
        let line = watch.log_line(reading(5 * GB), "Vulkan").unwrap();
        assert!(line.contains("1 item(s) over budget"), "{line}");
        // No reading: said once.
        let mut watch = MemoryWatch::default();
        let line = watch.log_line(None, "Dx12").unwrap();
        assert!(line.contains("no reading from Dx12"), "{line}");
        assert!(watch.log_line(None, "Dx12").is_none());
    }

    #[test]
    fn no_budget_means_no_stand_ins() {
        let mut w = MemoryWatch {
            stand_ins: BTreeSet::from([2]),
            ..Default::default()
        };
        w.update(
            Sample {
                used: GB,
                budget: 0,
            },
            &[(2, 5)],
            &none(),
        );
        assert!(w.stand_ins.is_empty());
    }
}
