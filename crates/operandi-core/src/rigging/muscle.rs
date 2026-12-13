//! Muscles, demo slice (spec muscles-2026-11-28, MU-01..51): Operandi's
//! own design.
//!
//! A muscle is an ordinary mesh item whose Mesh Stack has a **Muscle**
//! step (MU-01): a capsule from a Start item to an End item, fat in the
//! middle (MU-10, MU-11), that gets fatter when the two come closer than
//! its Rest Length and thinner when they move apart (MU-13). A skin mesh
//! rides its muscles with a **Muscle Push** step after its skin step
//! (MU-20..22).
//!
//! Both steps read where items sit, not their meshes, so Start and End
//! can be any item (a joint, a locator, a mesh): they measure the scene
//! through [`OpDef::scene_reads`] instead of item links. Muscle Push
//! works out each muscle's shape from the same numbers the Muscle step
//! does ([`shape`]), so nothing is bound and the skin mesh can change
//! freely (MU-22).
//!
//! Jiggle (MU-30..32): the fatness follows a damped spring. It is worked
//! out afresh for every time from the half second before it
//! ([`WINDOW`]), so a frame looks the same however you got there
//! (MU-31).
use crate::meshop_types::InputScope;
use crate::meshop_types::{Field, FieldKind, OpContext, OpDef, OpNote};
use crate::time_tick::Tick;
use crate::{Face, Mesh, Result, Scene};
use glam::{DMat4, DVec3};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// MU-110..113, reachable from outside the crate as `muscle::collide`.
pub use crate::rigging::muscle_collide as collide;

/// The saved type ids (Operandi's own).
pub const MUSCLE_OP: &str = "operandi.muscle.item";
pub const PUSH_OP: &str = "operandi.musclePush.item";

/// MU-31: how far back the jiggle spring is run, in seconds.
pub const WINDOW: f64 = 0.5;

/// The Muscle step's values (MU-10..14, MU-30).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct MuscleValues {
    /// The items the capsule runs between (0 = none).
    pub start: u64,
    pub end: u64,
    /// The middle's radius at rest, metres.
    pub radius: f64,
    /// The ends' radius as a fraction of Radius.
    pub end_radius: f64,
    pub sides: u32,
    pub segments: u32,
    /// How far in from Start and from End the capsule's ends sit, as
    /// fractions of the line.
    pub offset_start: f64,
    pub offset_end: f64,
    /// The Start to End distance the muscle has its rest shape at
    /// (MU-12); 0 until measured.
    pub rest_length: f64,
    /// MU-13: 1 keeps the volume, 0 never changes thickness.
    pub bulge: f64,
    /// MU-14: extra fatness on top.
    pub tension: f64,
    /// MU-30.
    pub jiggle: f64,
    pub stiffness: f64,
    pub damping: f64,
    /// MU-41: muscles stay out of renders unless this is on.
    pub render: bool,
    /// MU-120: how far from Start to End the muscle is fattest (0.5,
    /// the middle, in scenes saved before it).
    #[serde(default = "middle")]
    pub peak: f64,
    /// MU-110: flattens against other muscles that collide (off in
    /// scenes saved before it).
    #[serde(default)]
    pub collide: bool,
}

fn middle() -> f64 {
    PEAK_MIDDLE
}

/// MU-120: the default Peak, the shape muscles had before Peak.
pub const PEAK_MIDDLE: f64 = 0.5;
/// MU-120: how near either end the peak may go, so neither side of the
/// belly is squeezed to nothing.
pub const PEAK_RANGE: (f64, f64) = (0.1, 0.9);

impl Default for MuscleValues {
    /// A plausible bicep on a 1.8 m character (MU-11).
    fn default() -> Self {
        MuscleValues {
            start: 0,
            end: 0,
            radius: 0.035,
            end_radius: 0.35,
            sides: 12,
            segments: 12,
            offset_start: 0.,
            offset_end: 0.,
            rest_length: 0.,
            bulge: 1.,
            tension: 0.,
            jiggle: 0.,
            stiffness: 0.5,
            damping: 0.3,
            render: false,
            peak: PEAK_MIDDLE,
            collide: false,
        }
    }
}

impl MuscleValues {
    fn check(&self) -> Result<()> {
        let numbers = [
            self.radius,
            self.end_radius,
            self.offset_start,
            self.offset_end,
            self.rest_length,
            self.bulge,
            self.tension,
            self.jiggle,
            self.stiffness,
            self.damping,
            self.peak,
        ];
        if numbers.iter().any(|n| !n.is_finite()) {
            return Err("Not a number".into());
        }
        if !(self.radius > 0. && self.radius <= 1000.) {
            return Err("Radius must be above 0".into());
        }
        if !(0. ..=1.).contains(&self.end_radius) {
            return Err("End Radius is 0 to 100%".into());
        }
        if !(3..=128).contains(&self.sides) {
            return Err("Sides is 3 to 128".into());
        }
        if !(2..=128).contains(&self.segments) {
            return Err("Segments is 2 to 128".into());
        }
        if self.offset_start < 0.
            || self.offset_end < 0.
            || self.offset_start + self.offset_end > 0.95
        {
            return Err("Offset Start and Offset End are 0% or more and leave some muscle".into());
        }
        if self.rest_length < 0. {
            return Err("Rest Length can't be below 0".into());
        }
        if !(PEAK_RANGE.0..=PEAK_RANGE.1).contains(&self.peak) {
            return Err("Peak is 10% to 90%".into());
        }
        if !(0. ..=4.).contains(&self.bulge) {
            return Err("Bulge is 0 to 400%".into());
        }
        if !(-0.9..=4.).contains(&self.tension) {
            return Err("Tension is -90% to 400%".into());
        }
        for (v, what) in [
            (self.jiggle, "Jiggle"),
            (self.stiffness, "Stiffness"),
            (self.damping, "Damping"),
        ] {
            if !(0. ..=1.).contains(&v) {
                return Err(format!("{what} is 0 to 100%"));
            }
        }
        Ok(())
    }
}

pub fn parse_muscle(values: &serde_json::Value) -> Result<MuscleValues> {
    let v: MuscleValues = serde_json::from_value(values.clone()).map_err(|e| e.to_string())?;
    v.check()?;
    Ok(v)
}

/// How far the middle's fatness goes either way, as a factor of Radius.
const FAT_RANGE: (f64, f64) = (0.2, 5.);

/// MU-13, MU-14: the middle's radius as a factor of its rest radius when
/// Start and End are `length` apart.
pub fn fatness(v: &MuscleValues, length: f64) -> f64 {
    let ratio = if v.rest_length > 1e-9 && length > 1e-9 {
        v.rest_length / length
    } else {
        1.
    };
    (ratio.powf(v.bulge * 0.5) * (1. + v.tension)).clamp(FAT_RANGE.0, FAT_RANGE.1)
}

/// A muscle's shape in world space: its centre line and how fat it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    /// The capsule's ends (after the offsets).
    pub a: DVec3,
    pub b: DVec3,
    pub radius: f64,
    pub end_radius: f64,
    /// The middle's radius now, as a factor of `radius`.
    pub fat: f64,
    /// MU-120: where along the line it is fattest.
    pub peak: f64,
    /// MU-110: whether it flattens against other colliding muscles.
    pub collide: bool,
}

impl Shape {
    /// 0 at the ends rising to 1 at the peak, along a half sine wave
    /// stretched either side of the peak (MU-120). A peak in the middle
    /// gives the plain half sine wave muscles had before Peak.
    fn belly(&self, u: f64) -> f64 {
        let u = u.clamp(0., 1.);
        let peak = self.peak.clamp(PEAK_RANGE.0, PEAK_RANGE.1);
        let w = if u <= peak {
            0.5 * u / peak
        } else {
            0.5 + 0.5 * (u - peak) / (1. - peak)
        };
        (std::f64::consts::PI * w).sin()
    }
    /// The rest radius at `u` along the line (0 Start, 1 End): the ends'
    /// radius, rising to Radius at the peak.
    pub fn rest_radius(&self, u: f64) -> f64 {
        self.radius * (self.end_radius + (1. - self.end_radius) * self.belly(u))
    }
    /// The radius now: the belly scales by `fat`, the ends hardly at all,
    /// so the muscle bulges rather than swelling like a tube (MU-13).
    pub fn radius(&self, u: f64) -> f64 {
        self.rest_radius(u) * (1. + (self.fat - 1.) * self.belly(u))
    }
    /// The numbers [`Shape::from_reads`] reads back: a scene read carries
    /// shapes to a step's run.
    pub fn reads(&self) -> [f64; SHAPE_READS] {
        [
            self.a.x,
            self.a.y,
            self.a.z,
            self.b.x,
            self.b.y,
            self.b.z,
            self.radius,
            self.end_radius,
            self.fat,
            self.peak,
            f64::from(u8::from(self.collide)),
        ]
    }
    pub fn from_reads(r: &[f64; SHAPE_READS]) -> Shape {
        Shape {
            a: DVec3::new(r[0], r[1], r[2]),
            b: DVec3::new(r[3], r[4], r[5]),
            radius: r[6],
            end_radius: r[7],
            fat: r[8],
            peak: r[9],
            collide: r[10] != 0.,
        }
    }
}

/// How many numbers [`Shape::reads`] gives.
pub const SHAPE_READS: usize = 11;

/// Why a muscle has no shape (MU-15).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoShape {
    /// Start or End isn't set, or its item is gone.
    Missing,
    /// Start and End are in the same place.
    SamePlace,
}

impl NoShape {
    fn code(self) -> f64 {
        match self {
            NoShape::Missing => 0.,
            NoShape::SamePlace => 2.,
        }
    }
    pub fn text(self) -> &'static str {
        match self {
            NoShape::Missing => "Pick a Start and an End item: the muscle runs between them",
            NoShape::SamePlace => "Start and End are in the same place, so there is no muscle",
        }
    }
}

fn position(scene: &Scene, id: u64) -> Option<DVec3> {
    if id == 0 {
        return None;
    }
    scene.item(id)?;
    let m = scene.world_matrix(id).ok()?;
    let p = m.w_axis.truncate();
    p.is_finite().then_some(p)
}

/// The world places of `v`'s Start and End items now.
pub fn ends(scene: &Scene, v: &MuscleValues) -> std::result::Result<(DVec3, DVec3), NoShape> {
    let a = position(scene, v.start).ok_or(NoShape::Missing)?;
    let b = position(scene, v.end).ok_or(NoShape::Missing)?;
    if v.start == v.end || (b - a).length() < 1e-9 {
        return Err(NoShape::SamePlace);
    }
    Ok((a, b))
}

/// The muscle's shape in `scene` at its current time (MU-10..14, MU-30).
pub fn shape(scene: &Scene, v: &MuscleValues) -> std::result::Result<Shape, NoShape> {
    let (a, b) = ends(scene, v)?;
    let line = b - a;
    let now = fatness(v, line.length());
    let fat = if v.jiggle > 0. {
        let fat = jiggled(scene, v, now);
        // MU-71: the view's live wobble on top, only inside a
        // [`LiveJiggle::frame`].
        match live_offset(scene, v, now) {
            Some(o) => (fat + o).clamp(FAT_RANGE.0, FAT_RANGE.1),
            None => fat,
        }
    } else {
        now
    };
    Ok(Shape {
        a: a + line * v.offset_start,
        b: b - line * v.offset_end,
        radius: v.radius,
        end_radius: v.end_radius,
        fat,
        peak: v.peak,
        collide: v.collide,
    })
}

// ------------------------------------------------------------ jiggle

/// The document scene posed at other times, kept while what moves it
/// stays the same: playing forward reads one new time a frame instead of
/// the whole window again.
#[derive(Default)]
struct Posed {
    stamp: Option<Stamp>,
    /// The last document found to match `stamp`. One evaluation asks for
    /// every muscle's shape many times (its Muscle step, then each skin's
    /// Muscle Push), and every evaluated copy carries the same document
    /// (`Rig::source`), so the check runs once an evaluation, not once a
    /// shape. Weak, so the document's memory can't be reused for another
    /// one while this is kept.
    checked: Option<std::sync::Weak<Scene>>,
    at: std::collections::HashMap<Tick, Arc<Scene>>,
    /// Finished jiggled fatnesses, by [`FatKey`]: asking again costs a
    /// lookup.
    fat: std::collections::HashMap<FatKey, f64>,
    /// Counts the times `at` and `fat` were emptied, so poses worked out
    /// without the lock are kept only if nothing changed meanwhile.
    generation: u64,
}

/// Everything a pose at another time depends on: the curves, the rig,
/// Setup mode, and every value no curve drives.
struct Stamp {
    channels:
        std::collections::BTreeMap<crate::animation::ChannelKey, crate::animation::AnimChannel>,
    rig: crate::rig::Rig,
    setup: bool,
    still: Vec<(u64, Option<u64>, [f64; 9])>,
}

/// What a jiggled fatness depends on besides the kept poses: the time,
/// the frame length, the fatness the length gives now (a dragged keyed
/// value moves it without changing the stamp) and, exactly, every value
/// of the muscle that reaches the fatness.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct FatKey {
    time: Tick,
    frame: i64,
    now: u64,
    ends: (u64, u64),
    recipe: [u64; 6],
}

impl FatKey {
    fn new(time: Tick, frame: Tick, now: f64, v: &MuscleValues) -> FatKey {
        FatKey {
            time,
            frame: frame.0,
            now: now.to_bits(),
            ends: (v.start, v.end),
            recipe: [
                v.rest_length,
                v.bulge,
                v.tension,
                v.jiggle,
                v.stiffness,
                v.damping,
            ]
            .map(f64::to_bits),
        }
    }
}

static POSED: std::sync::LazyLock<std::sync::Mutex<Posed>> =
    std::sync::LazyLock::new(Default::default);

/// The values of `doc` no curve drives (a keyed value's current number
/// is only this frame's pose).
fn still(doc: &Scene) -> Vec<(u64, Option<u64>, [f64; 9])> {
    let keyed: std::collections::HashSet<(u64, usize)> = doc
        .animation
        .channels
        .iter()
        .filter(|(_, c)| !c.curve.is_empty())
        .filter_map(|(k, _)| {
            crate::animation::TRANSFORM_CHANNELS
                .iter()
                .position(|n| *n == k.channel)
                .map(|i| (k.item, i))
        })
        .collect();
    doc.items
        .iter()
        .map(|i| {
            let t = &i.transform;
            let mut values = [0.; 9];
            for (k, value) in values.iter_mut().enumerate() {
                if !keyed.contains(&(i.id, k)) {
                    *value = match k / 3 {
                        0 => t.translation[k % 3],
                        1 => t.rotation[k % 3],
                        _ => t.scale[k % 3],
                    };
                }
            }
            (i.id, i.parent, values)
        })
        .collect()
}

impl Posed {
    /// Forgets every pose unless `doc` (shared as `shared`, when it is an
    /// evaluated copy's document) moves things as the kept poses' did.
    fn check(&mut self, doc: &Scene, shared: Option<&Arc<Scene>>) {
        if let (Some(shared), Some(checked)) = (shared, &self.checked)
            && std::ptr::eq(checked.as_ptr(), Arc::as_ptr(shared))
        {
            return;
        }
        let still = still(doc);
        let same = self.stamp.as_ref().is_some_and(|s| {
            s.setup == doc.animation.setup
                && s.still == still
                && s.channels == doc.animation.channels
                && s.rig == doc.animation.rig
        });
        if !same || self.at.len() > 256 || self.fat.len() > 4096 {
            self.at.clear();
            self.fat.clear();
            self.generation += 1;
            self.stamp = Some(Stamp {
                channels: doc.animation.channels.clone(),
                rig: doc.animation.rig.clone(),
                setup: doc.animation.setup,
                still,
            });
        }
        self.checked = shared.map(Arc::downgrade);
    }
}

/// `doc` as it stands at `time`, rig applied.
fn pose(doc: &Scene, time: Tick) -> Arc<Scene> {
    let posed = crate::animation::evaluate_at(doc, time);
    Arc::new(if posed.animation.rig.pieces.is_empty() {
        posed.into_owned()
    } else {
        crate::rig_eval::baked_scene(&posed)
    })
}

/// MU-30, MU-31: the fatness at the scene's time with the spring run
/// over the window before it. `now` is the fatness the muscle's length
/// gives at the scene's time.
fn jiggled(scene: &Scene, v: &MuscleValues, now: f64) -> f64 {
    // The evaluated scene remembers the document it came from when a rig
    // moved things (evaluate.rs); other times are posed from that.
    let shared = scene.animation.rig.source.as_ref();
    let doc = shared.map_or(scene, |d| &**d);
    // MU-32: nothing animated, nothing to lag behind.
    if doc.animation.channels.values().all(|c| c.curve.is_empty()) || doc.animation.setup {
        return now;
    }
    let rate = doc.time.rate;
    let fps = rate.as_f64();
    if !rate.is_valid() || fps.is_nan() || fps <= 0. {
        return now;
    }
    let frame = rate.frame_duration();
    let steps = (WINDOW * fps).ceil().clamp(1., 240.) as i64;
    let current = doc.time.current;
    let mut memo = POSED.lock().unwrap_or_else(|e| e.into_inner());
    memo.check(doc, shared);
    // The same muscle at the same time with the same length now gives
    // the same answer: the window before it is fixed by the stamp.
    let key = FatKey::new(current, frame, now, v);
    if let Some(&fat) = memo.fat.get(&key) {
        return fat;
    }
    // The window's times, oldest first.
    let times: Vec<Tick> = (1..=steps)
        .rev()
        .map(|back| Tick(current.0.saturating_sub(frame.0.saturating_mul(back))))
        .collect();
    // The document at each time, from the memo where it has one. Times
    // not posed yet (the whole window after a hand move, one a frame
    // while playing) are posed side by side, without the lock: a pose
    // evaluates the rig, and whatever runs it must not find the lock held
    // by its own thread.
    let mut window: Vec<Option<Arc<Scene>>> =
        times.iter().map(|t| memo.at.get(t).cloned()).collect();
    let generation = memo.generation;
    if window.iter().any(Option::is_none) {
        drop(memo);
        {
            use rayon::prelude::*;
            window
                .par_iter_mut()
                .zip(&times)
                .filter(|(w, _)| w.is_none())
                .for_each(|(w, &t)| *w = Some(pose(doc, t)));
        }
        memo = POSED.lock().unwrap_or_else(|e| e.into_inner());
        // Kept only if no other document was checked meanwhile.
        if memo.generation == generation {
            for (t, w) in times.iter().zip(&window) {
                if let Some(w) = w {
                    memo.at.entry(*t).or_insert_with(|| w.clone());
                }
            }
        }
    }
    // The fatness the length alone gives at each frame of the window,
    // oldest first, ending with now.
    let mut targets: Vec<f64> = window
        .iter()
        .map(|at| match at.as_deref().map(|at| ends(at, v)) {
            Some(Ok((a, b))) => fatness(v, (b - a).length()),
            _ => now,
        })
        .collect();
    targets.push(now);
    // A damped spring chasing the target: Stiffness sets how fast it
    // wobbles (2 to 12 a second), Damping how soon it settles.
    let omega = std::f64::consts::TAU * (2. + 10. * v.stiffness);
    let zeta = 0.05 + 0.95 * v.damping;
    const SUBSTEPS: usize = 8;
    let h = 1. / fps / SUBSTEPS as f64;
    let (mut x, mut speed) = (targets[0], 0.);
    for pair in targets.windows(2) {
        for s in 1..=SUBSTEPS {
            let target = pair[0] + (pair[1] - pair[0]) * (s as f64 / SUBSTEPS as f64);
            speed += (-omega * omega * (x - target) - 2. * zeta * omega * speed) * h;
            x += speed * h;
        }
    }
    let out = now + (x - now) * v.jiggle;
    let out = if out.is_finite() {
        out.clamp(FAT_RANGE.0, FAT_RANGE.1)
    } else {
        now
    };
    if memo.generation == generation {
        memo.fat.insert(key, out);
    }
    out
}

// ------------------------------------------------- live jiggle (MU-71)

/// How long after the last hand move the live wobble takes to fade out.
pub const LIVE_SETTLE: f64 = 0.5;

/// MU-71: the wobble a muscle shows while its ends are moved by hand
/// with playback stopped. It belongs to one view of the scene, runs on
/// the clock on the wall and is never saved: the app keeps one of these
/// and draws inside [`LiveJiggle::frame`]. Everything else (playing,
/// scrubbing, renders, exports, the bridge) evaluates outside a frame and
/// gets the same shape for the same time as ever (MU-31).
#[derive(Default)]
pub struct LiveJiggle {
    springs: std::collections::HashMap<u64, LiveSpring>,
    frame: u64,
    dt: f64,
    time: Option<Tick>,
}

struct LiveSpring {
    x: f64,
    speed: f64,
    /// The fatness the length alone gave last frame.
    target: f64,
    /// Seconds since the target last changed.
    still: f64,
    /// What this frame adds to the fatness.
    offset: f64,
    seen: u64,
}

thread_local! {
    static LIVE: std::cell::RefCell<Option<LiveJiggle>> = const { std::cell::RefCell::new(None) };
}

impl LiveJiggle {
    /// Runs `draw` (the view's evaluation of the scene at `time`) with
    /// the live wobble on, `dt` seconds after the frame before. A change
    /// of time is not a hand move: it starts every muscle at rest again,
    /// so stepping and scrubbing never wobble.
    pub fn frame<R>(&mut self, dt: f64, time: Tick, draw: impl FnOnce() -> R) -> R {
        if self.time != Some(time) {
            self.springs.clear();
        }
        self.time = Some(time);
        self.frame += 1;
        self.dt = if dt.is_finite() {
            dt.clamp(0., 0.05)
        } else {
            0.
        };
        LIVE.set(Some(std::mem::take(self)));
        let out = draw();
        *self = LIVE.take().unwrap_or_default();
        // Muscles that weren't drawn this frame start afresh next time.
        let frame = self.frame;
        self.springs.retain(|_, s| s.seen == frame);
        out
    }
    /// Whether any muscle is still wobbling: the view redraws until not.
    pub fn moving(&self) -> bool {
        self.springs.values().any(|s| s.offset != 0.)
    }
    /// Every muscle back at rest (playback started, another scene).
    pub fn reset(&mut self) {
        self.springs.clear();
        self.time = None;
    }
}

/// One spring per muscle recipe: a changed value (Bulge, Tension...) is
/// a new recipe that starts at rest, so only moving the ends wobbles.
fn live_key(v: &MuscleValues) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (v.start, v.end).hash(&mut h);
    for f in [
        v.radius,
        v.end_radius,
        v.rest_length,
        v.bulge,
        v.tension,
        v.jiggle,
        v.stiffness,
        v.damping,
        v.peak,
    ] {
        f.to_bits().hash(&mut h);
    }
    h.finish()
}

/// MU-71: what the live wobble adds to the fatness, `None` outside a
/// [`LiveJiggle::frame`] and in Setup mode. The spring is the one MU-30
/// uses, stepped once a frame however often the shape is asked for (the
/// Muscle step and every Muscle Push read it).
fn live_offset(scene: &Scene, v: &MuscleValues, now: f64) -> Option<f64> {
    let doc = scene.animation.rig.source.as_deref().unwrap_or(scene);
    if doc.animation.setup {
        return None;
    }
    LIVE.with_borrow_mut(|live| {
        let live = live.as_mut()?;
        let (frame, dt) = (live.frame, live.dt);
        let s = live.springs.entry(live_key(v)).or_insert(LiveSpring {
            x: now,
            speed: 0.,
            target: now,
            still: LIVE_SETTLE,
            offset: 0.,
            seen: 0,
        });
        if s.seen == frame {
            return Some(s.offset);
        }
        s.seen = frame;
        if (now - s.target).abs() > 1e-9 {
            s.still = 0.;
        } else {
            s.still += dt;
        }
        let omega = std::f64::consts::TAU * (2. + 10. * v.stiffness);
        let zeta = 0.05 + 0.95 * v.damping;
        let steps = (dt * 240.).ceil().max(1.);
        let h = dt / steps;
        for n in 1..=steps as usize {
            let target = s.target + (now - s.target) * (n as f64 / steps);
            s.speed += (-omega * omega * (s.x - target) - 2. * zeta * omega * s.speed) * h;
            s.x += s.speed * h;
        }
        s.target = now;
        // Fades out over LIVE_SETTLE once the ends stop, however long the
        // spring itself would ring.
        let t = (s.still / LIVE_SETTLE).clamp(0., 1.);
        let fade = 1. - t * t * (3. - 2. * t);
        let offset = (s.x - now) * v.jiggle * fade;
        if fade <= 0. || !offset.is_finite() || (s.still > 0. && offset.abs() < 1e-6) {
            (s.x, s.speed, s.offset) = (now, 0., 0.);
        } else {
            s.offset = offset;
        }
        Some(s.offset)
    })
}

/// Whether any enabled Muscle step in `scene` jiggles: the evaluated
/// scene then keeps its document so other times can be posed.
pub fn any_jiggle(scene: &Scene) -> bool {
    scene.items.iter().any(|i| {
        i.mesh_stack.as_ref().is_some_and(|s| {
            s.ops.iter().any(|o| {
                o.enabled
                    && o.kind.type_id() == MUSCLE_OP
                    && o.kind.values()["jiggle"].as_f64().is_some_and(|j| j > 0.)
            })
        })
    })
}

// ------------------------------------------------------------ the Muscle step

/// The Muscle step of `item`, if it has one: (op id, values).
pub fn muscle_op(scene: &Scene, item: u64) -> Option<(u64, MuscleValues)> {
    let stack = scene.item(item)?.mesh_stack.as_ref()?;
    let op = stack.ops.iter().find(|o| o.kind.type_id() == MUSCLE_OP)?;
    Some((op.id, parse_muscle(&op.kind.values()).ok()?))
}

/// Whether `item` is a muscle (MU-01).
pub fn is_muscle(item: &crate::Item) -> bool {
    item.mesh_stack
        .as_ref()
        .is_some_and(|s| s.ops.iter().any(|o| o.kind.type_id() == MUSCLE_OP))
}

/// MU-41: whether `item` is a muscle that stays out of renders (the skin
/// is what you see).
pub fn hidden_in_render(item: &crate::Item) -> bool {
    item.mesh_stack.as_ref().is_some_and(|s| {
        s.ops.iter().any(|o| {
            o.enabled && o.kind.type_id() == MUSCLE_OP && o.kind.values()["render"] != true
        })
    })
}

/// The capsule of `shape`, in the space `into` maps world to: a point at
/// each end and `segments - 1` rings of `sides` points between them.
pub fn capsule(shape: &Shape, sides: u32, segments: u32, into: DMat4) -> Mesh {
    let axis = (shape.b - shape.a).normalize_or_zero();
    // Two directions across the line.
    let side = if axis.x.abs() < 0.9 {
        DVec3::X
    } else {
        DVec3::Y
    };
    let u_dir = axis.cross(side).normalize_or_zero();
    let v_dir = axis.cross(u_dir);
    let mut mesh = Mesh::default();
    let place = |p: DVec3| into.transform_point3(p);
    mesh.vertices.push(place(shape.a));
    for ring in 1..segments {
        let u = ring as f64 / segments as f64;
        let centre = shape.a + (shape.b - shape.a) * u;
        let r = shape.radius(u);
        for s in 0..sides {
            let angle = std::f64::consts::TAU * s as f64 / sides as f64;
            mesh.vertices.push(place(
                centre + (u_dir * angle.cos() + v_dir * angle.sin()) * r,
            ));
        }
    }
    mesh.vertices.push(place(shape.b));
    let last = mesh.vertices.len() as u32 - 1;
    let ring_start = |ring: u32| 1 + (ring - 1) * sides;
    let face = |vertices: Vec<u32>| Face {
        vertices,
        uv: None,
        material: String::new(),
        smooth: true,
        part: None,
        material_label: None,
    };
    for s in 0..sides {
        let next = (s + 1) % sides;
        mesh.faces
            .push(face(vec![0, ring_start(1) + next, ring_start(1) + s]));
        for ring in 1..segments - 1 {
            let (lo, hi) = (ring_start(ring), ring_start(ring + 1));
            mesh.faces
                .push(face(vec![lo + s, lo + next, hi + next, hi + s]));
        }
        let top = ring_start(segments - 1);
        mesh.faces.push(face(vec![top + s, top + next, last]));
    }
    mesh
}

struct MuscleDef {
    fields: Vec<Field>,
}

impl OpDef for MuscleDef {
    fn input_scope(&self, values: &serde_json::Value, scene: &Scene) -> InputScope {
        // A jiggle spring advances between draws even at the same scene time.
        if self.uses_time_with(values) || (values["collide"] == true && any_jiggle(scene)) {
            InputScope::Live
        } else {
            InputScope::Items
        }
    }

    fn id(&self) -> &str {
        MUSCLE_OP
    }
    fn label(&self) -> &str {
        "Muscle"
    }
    fn folder(&self) -> &str {
        crate::meshop_deformer_common::FOLDER
    }
    fn takes_selection(&self) -> bool {
        false
    }
    fn fields(&self) -> &[Field] {
        &self.fields
    }
    fn defaults(&self) -> serde_json::Value {
        serde_json::to_value(MuscleValues::default()).unwrap_or_default()
    }
    fn read(&self, version: u32, values: &serde_json::Value) -> Result<serde_json::Value> {
        if version != self.version() {
            return Err(format!(
                "Saved by a newer Operandi (version {version} of this operation)"
            ));
        }
        serde_json::to_value(parse_muscle(values)?).map_err(|e| e.to_string())
    }
    /// Start and End are read by position ([`OpDef::scene_reads`]), not
    /// as mesh links: they can be joints or locators.
    fn links(&self, _: &serde_json::Value, _: &Scene) -> Vec<u64> {
        Vec::new()
    }
    /// MU-16: the first two items picked are Start and End. MU-12: the
    /// Rest Length is measured as they are now (in Setup mode that is
    /// their setup pose).
    fn created_in(&self, values: &mut serde_json::Value, picked: &[u64], scene: &Scene, _: u64) {
        if let [start, end, ..] = picked {
            values["start"] = (*start).into();
            values["end"] = (*end).into();
        }
        if let Ok(v) = parse_muscle(values)
            && let Ok((a, b)) = ends(scene, &v)
        {
            values["restLength"] = (b - a).length().into();
        }
    }
    /// MU-32: only a jiggling muscle depends on the time.
    fn uses_time_with(&self, values: &serde_json::Value) -> bool {
        values["jiggle"].as_f64().is_some_and(|j| j > 0.)
    }
    /// Status (1 a shape, else [`NoShape::code`]), the shape in world
    /// space, world to the muscle item's space, then (MU-111) the shapes
    /// of the other muscles it collides with.
    fn scene_reads(&self, values: &serde_json::Value, scene: &Scene, item: u64) -> Vec<f64> {
        let Ok(v) = parse_muscle(values) else {
            return Vec::new();
        };
        let into = scene.world_to_local(item).unwrap_or(DMat4::IDENTITY);
        let mut out = match shape(scene, &v) {
            Ok(s) => [&[1.][..], &s.reads()].concat(),
            Err(why) => [&[why.code()][..], &[0.; SHAPE_READS]].concat(),
        };
        out.extend(into.to_cols_array());
        if v.collide && out[0] == 1. {
            for other in crate::rigging::muscle_collide::colliders(scene, item) {
                out.extend(other.reads());
            }
        }
        out
    }
    fn run(&self, ctx: &OpContext, values: &serde_json::Value) -> Result<Mesh> {
        let v = parse_muscle(values)?;
        let r = ctx.reads;
        let head = 1 + SHAPE_READS + 16;
        let why = match r.first() {
            Some(&code) if code == 1. && r.len() >= head => None,
            Some(&code) if code == NoShape::SamePlace.code() => Some(NoShape::SamePlace),
            _ => Some(NoShape::Missing),
        };
        // MU-15: no shape, and a note on the row.
        if let Some(why) = why {
            ctx.note(OpNote {
                item: 0,
                text: why.text().into(),
                problem: true,
            });
            return Ok(ctx.input.clone());
        }
        let shape = Shape::from_reads(r[1..=SHAPE_READS].as_array().expect("shape"));
        let into = DMat4::from_cols_array(r[1 + SHAPE_READS..head].as_array().expect("16"));
        let others: Vec<Shape> = r[head..]
            .as_chunks::<SHAPE_READS>()
            .0
            .iter()
            .map(Shape::from_reads)
            .collect();
        let mut made = capsule(&shape, v.sides, v.segments, DMat4::IDENTITY);
        // MU-111: flattened in world space, where the others are.
        crate::rigging::muscle_collide::flatten(&mut made.vertices, &shape, &others);
        for p in &mut made.vertices {
            *p = into.transform_point3(*p);
        }
        if ctx.input.vertices.is_empty() {
            return Ok(made);
        }
        let mut out = ctx.input.clone();
        crate::mesh_attributes::append_mesh(&mut out, made)?;
        Ok(out)
    }
}

// ------------------------------------------------------------ Muscle Push

/// The Muscle Push step's values (MU-20).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct PushValues {
    pub muscles: Vec<u64>,
    /// How far past a muscle's surface its push fades out, metres.
    pub reach: f64,
    pub strength: f64,
    /// A weight map that scales the push per point; empty = every point.
    pub weight_map: String,
}

impl Default for PushValues {
    fn default() -> Self {
        PushValues {
            muscles: Vec::new(),
            reach: 0.03,
            strength: 1.,
            weight_map: String::new(),
        }
    }
}

pub fn parse_push(values: &serde_json::Value) -> Result<PushValues> {
    let v: PushValues = serde_json::from_value(values.clone()).map_err(|e| e.to_string())?;
    if !v.reach.is_finite() || v.reach < 0. {
        return Err("Reach can't be below 0".into());
    }
    if !v.strength.is_finite() {
        return Err("Strength must be a number".into());
    }
    Ok(v)
}

/// The Muscle Push step of `item`, if it has one: (op id, values).
pub fn push_op(scene: &Scene, item: u64) -> Option<(u64, PushValues)> {
    let stack = scene.item(item)?.mesh_stack.as_ref()?;
    let op = stack.ops.iter().find(|o| o.kind.type_id() == PUSH_OP)?;
    Some((op.id, parse_push(&op.kind.values()).ok()?))
}

/// MU-21: how far and which way `shape` pushes world point `p`: outward
/// from its centre line by how much fatter it is there than at rest
/// (inward when thinner), fading smoothly to nothing `reach` past its
/// rest surface.
pub fn push(shape: &Shape, reach: f64, p: DVec3) -> DVec3 {
    let line = shape.b - shape.a;
    let len2 = line.length_squared();
    if len2 < 1e-18 {
        return DVec3::ZERO;
    }
    let u = ((p - shape.a).dot(line) / len2).clamp(0., 1.);
    let out = p - (shape.a + line * u);
    let d = out.length();
    let rest = shape.rest_radius(u);
    if d < 1e-9 || d >= rest + reach {
        return DVec3::ZERO;
    }
    let fade = if d <= rest || reach <= 0. {
        1.
    } else {
        let t = 1. - (d - rest) / reach;
        t * t * (3. - 2. * t)
    };
    out / d * ((shape.radius(u) - rest) * fade)
}

struct PushDef {
    fields: Vec<Field>,
}

/// How many numbers [`PushDef::scene_reads`] gives per muscle: whether
/// it has a shape, then the shape.
const PER_MUSCLE: usize = 1 + SHAPE_READS;

impl OpDef for PushDef {
    fn input_scope(&self, values: &serde_json::Value, scene: &Scene) -> InputScope {
        let jiggling = parse_push(values).is_ok_and(|v| {
            v.muscles
                .iter()
                .any(|&id| muscle_op(scene, id).is_some_and(|(_, muscle)| muscle.jiggle > 0.))
        });
        if jiggling {
            InputScope::Live
        } else {
            InputScope::Items
        }
    }

    fn id(&self) -> &str {
        PUSH_OP
    }
    fn label(&self) -> &str {
        "Muscle Push"
    }
    fn folder(&self) -> &str {
        crate::meshop_deformer_common::FOLDER
    }
    fn takes_selection(&self) -> bool {
        false
    }
    fn fields(&self) -> &[Field] {
        &self.fields
    }
    fn defaults(&self) -> serde_json::Value {
        serde_json::to_value(PushValues::default()).unwrap_or_default()
    }
    fn read(&self, version: u32, values: &serde_json::Value) -> Result<serde_json::Value> {
        if version != self.version() {
            return Err(format!(
                "Saved by a newer Operandi (version {version} of this operation)"
            ));
        }
        serde_json::to_value(parse_push(values)?).map_err(|e| e.to_string())
    }
    /// MU-22: the muscles' shapes are worked out from the scene, so their
    /// meshes aren't inputs.
    fn links(&self, _: &serde_json::Value, _: &Scene) -> Vec<u64> {
        Vec::new()
    }
    /// The skin item's world matrix, then per muscle: whether it has a
    /// shape, then the shape.
    fn scene_reads(&self, values: &serde_json::Value, scene: &Scene, item: u64) -> Vec<f64> {
        let Ok(v) = parse_push(values) else {
            return Vec::new();
        };
        let world = scene.world_matrix(item).unwrap_or(DMat4::IDENTITY);
        let mut out = world.to_cols_array().to_vec();
        for &m in &v.muscles {
            match muscle_op(scene, m).map(|(_, mv)| shape(scene, &mv)) {
                Some(Ok(s)) => {
                    out.push(1.);
                    out.extend(s.reads());
                }
                _ => out.extend([0.; PER_MUSCLE]),
            }
        }
        out
    }
    fn run(&self, ctx: &OpContext, values: &serde_json::Value) -> Result<Mesh> {
        use rayon::prelude::*;
        let v = parse_push(values)?;
        let r = ctx.reads;
        if r.len() != 16 + PER_MUSCLE * v.muscles.len() {
            // No scene to measure (a stack evaluated on its own).
            return Ok(ctx.input.clone());
        }
        let world = DMat4::from_cols_array(&<[f64; 16]>::try_from(&r[..16]).expect("16"));
        if world.determinant().abs() < 1e-18 {
            return Ok(ctx.input.clone());
        }
        let back = world.inverse();
        let shapes: Vec<Shape> = r[16..]
            .as_chunks::<PER_MUSCLE>()
            .0
            .iter()
            .filter(|m| m[0] == 1.)
            .map(|m| Shape::from_reads(m[1..].as_array().expect("shape")))
            .collect();
        let gone = v.muscles.len() - shapes.len();
        if gone > 0 {
            ctx.note(OpNote {
                item: 0,
                text: if gone == 1 {
                    "One of its muscles is gone or has no shape".into()
                } else {
                    format!("{gone} of its muscles are gone or have no shape")
                },
                problem: true,
            });
        }
        let weights =
            crate::meshop_deformer_common::weights(ctx.input, &v.weight_map, "Muscle Push")?;
        let mut out = ctx.input.clone();
        if shapes.is_empty() || v.strength == 0. {
            return Ok(out);
        }
        out.vertices.par_iter_mut().enumerate().for_each(|(i, p)| {
            let weight = match weights {
                Some(map) => map.get(&(i as u32)).copied().unwrap_or(0.),
                None => 1.,
            } * v.strength;
            if weight == 0. {
                return;
            }
            let at = world.transform_point3(*p);
            let total = crate::rigging::muscle_collide::total_push(&shapes, v.reach, at);
            if total != DVec3::ZERO {
                let moved = back.transform_point3(at + total * weight);
                if moved.is_finite() {
                    *p = moved;
                }
            }
        });
        Ok(out)
    }
}

pub(crate) fn entries() -> Vec<Arc<dyn OpDef>> {
    vec![
        Arc::new(MuscleDef {
            fields: vec![
                Field::new("start", "Start", FieldKind::AnyItem),
                Field::new("end", "End", FieldKind::AnyItem),
                Field::new("radius", "Radius", FieldKind::Distance),
                Field::new("endRadius", "End Radius", FieldKind::Percent),
                Field::new("sides", "Sides", FieldKind::Count { min: 3, max: 128 }),
                Field::new(
                    "segments",
                    "Segments",
                    FieldKind::Count { min: 2, max: 128 },
                ),
                Field::new("offsetStart", "Offset Start", FieldKind::Percent),
                Field::new("offsetEnd", "Offset End", FieldKind::Percent),
                Field::new("restLength", "Rest Length", FieldKind::Distance),
                Field::new("bulge", "Bulge", FieldKind::Percent),
                Field::new("tension", "Tension", FieldKind::Percent),
                Field::new("jiggle", "Jiggle", FieldKind::Percent),
                Field::new("stiffness", "Stiffness", FieldKind::Percent),
                Field::new("damping", "Damping", FieldKind::Percent),
                Field::new("render", "Show in Renders", FieldKind::Check),
                Field::new("peak", "Peak", FieldKind::Percent),
                Field::new("collide", "Collide", FieldKind::Check),
            ],
        }),
        Arc::new(PushDef {
            fields: vec![
                Field::new("muscles", "Muscles", FieldKind::Items),
                Field::new("reach", "Reach", FieldKind::Distance),
                crate::meshop_deformer_common::strength(),
                Field::new("weightMap", "Weight Map", FieldKind::Text),
            ],
        }),
    ]
}

// ------------------------------------------------------------ channels

/// MU-14, MU-70: Tension and Bulge as item channels of the muscle, so they
/// hold keys like any other number (`item.channel muscleTension 0.5`).
/// They read and write the Muscle step's own values; there is no second
/// copy.
/// One Muscle value as an item channel: `$name` reads and writes the
/// step's `$key`.
macro_rules! muscle_channel {
    ($name:literal, $key:literal, $field:ident) => {
        crate::channels::Channel {
            name: $name,
            ty: crate::channels::ChannelType::Float,
            applies: |s, t| match t {
                crate::channels::Target::Item(id) => muscle_op(s, id).is_some(),
                _ => false,
            },
            get: |s, t| match t {
                crate::channels::Target::Item(id) => {
                    muscle_op(s, id).map(|(_, v)| crate::channels::ChannelValue::Float(v.$field))
                }
                _ => None,
            },
            set: |s, t, v| {
                let crate::channels::Target::Item(item) = t else {
                    return Err("Not a muscle".into());
                };
                let (op, _) = muscle_op(s, item).ok_or("Not a muscle")?;
                let crate::channels::ChannelValue::Float(value) = v else {
                    return Err("Expected a number".into());
                };
                let mut values = serde_json::Map::new();
                values.insert($key.into(), value.into());
                Ok(crate::Command::MeshOpSet {
                    op: crate::mesh_stack_editor::OpRef { item, op },
                    values,
                })
            },
        }
    };
}

pub static CHANNELS: &[crate::channels::Channel] = &[
    muscle_channel!("muscleBulge", "bulge", bulge),
    muscle_channel!("muscleTension", "tension", tension),
];

/// MU-70: the item channel behind a Muscle step value, for the values
/// that hold keys (Tension and Bulge); `None` for the rest.
pub fn key_channel(key: &str) -> Option<&'static str> {
    match key {
        "bulge" => Some("muscleBulge"),
        "tension" => Some("muscleTension"),
        _ => None,
    }
}

/// Posing's write of [`CHANNELS`]: the Muscle step's values, straight
/// into the scene (no undo).
pub(crate) fn pose_values(
    scene: &mut Scene,
    r: crate::mesh_stack_editor::OpRef,
    values: &serde_json::Map<String, serde_json::Value>,
) -> Result<()> {
    let op = scene
        .item_mut(r.item)
        .and_then(|i| i.mesh_stack.as_mut())
        .and_then(|s| s.ops.iter_mut().find(|o| o.id == r.op))
        .filter(|o| o.kind.type_id() == MUSCLE_OP)
        .ok_or("Not a muscle")?;
    op.kind = op.kind.with_values(values)?;
    Ok(())
}
