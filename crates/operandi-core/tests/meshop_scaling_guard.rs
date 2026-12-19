//! Scaling guard for Mesh Stack operations (the maintainer, 2026-12-09:
//! fix the underlying habit, not single cases). An op whose time grows
//! much faster than its input has a "walk everything again per element"
//! loop in it: fine on a cube, unusable live on a dense mesh. Every op
//! type runs here on a grid and on one four times as dense; the time may
//! grow about fourfold, not sixteenfold.
//!
//! [`KNOWN`] lists the ops that fail today. It may only shrink: fix an
//! op, then take its line out. A new op type is checked the day it lands.
//! Ops that need more than a bare grid (a driver mesh, a weight map, an
//! edge selection) refuse to run here and are not judged yet; the survey
//! lists them.
//!
//! The survey of every op (times and growth):
//! `cargo test --release --locked --workspace --test all -- meshop_scaling_guard::survey --ignored --nocapture`
//! (`OPERANDI_SCALING_OP=<part of an id>` surveys only matching ops.)
use glam::DVec3;
use operandi_core::mesh_stack::{MeshOp, MeshStack, OpKind, OpStatus, evaluate_stack};
use operandi_core::meshop_types::{FieldKind, OpDef, op_defs};
use operandi_core::*;
use std::sync::Arc;

/// The small grid's side in polygons; the dense one has twice the side,
/// so four times the polygons.
const SIDE: u32 = 40;
/// The side in use: `OPERANDI_SCALING_SIDE=<n>` surveys a bigger pair of
/// grids (n and 2n), where a loop that is still cheap at 6,400 polygons
/// shows.
fn side() -> u32 {
    std::env::var("OPERANDI_SCALING_SIDE")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(SIDE)
}
/// Growth of a linear op when the input grows fourfold.
const LINEAR: f64 = 4.;
/// Growth above this fails: between n log n (about 4.7 here) and
/// quadratic (16), with room for timing noise.
const MOST_GROWTH: f64 = 9.;
/// Runs per size when an op is judged or surveyed; the fastest counts
/// (the least disturbed). The guard first runs each op once and only
/// measures the suspicious ones again.
const RUNS: usize = 3;
/// How many times a suspicious op is measured again before it fails, and
/// the wait between those rounds. Six ops that are linear on a quiet
/// machine read x9 to x21 once on the Mac under the full suite
/// (2026-12-09); a real offender reads x12 or more every time.
const CONFIRM_ROUNDS: usize = 8;
const CONFIRM_PAUSE: std::time::Duration = std::time::Duration::from_millis(250);
/// Ops that grow too steeply today (sorted ids, each with the growth
/// measured). Shrink only. Empty since 2026-12-09: the eight the first
/// survey found (x12 to x28; linear is x4) are fixed. Keep it empty.
const KNOWN: &[&str] = &[];
/// Ops this guard doesn't judge, each with why. Not a to-do list like
/// [`KNOWN`]: these cost more than their input grows by nature, so the
/// "about fourfold" rule doesn't fit them.
const SOLVES: &[&str] = &[
    // Solves one sparse system over the whole surface (operandi-uv, a
    // Cholesky factorisation). On a grid that costs about n^1.5 at best,
    // x8 here, and it read x5.4 in the cloud and x15 on the Mac
    // (2026-12-09, debug builds). Worth its own look on the Mac; not the
    // walk-everything-per-element loop this guard is after.
    "uv.unwrap.item",
];
/// Below this an op's time on the dense grid is too small to judge.
const LEAST_MS: f64 = 2.;

fn grid(n: u32) -> Mesh {
    let mut mesh = Mesh::default();
    for j in 0..=n {
        for i in 0..=n {
            mesh.vertices
                .push(DVec3::new(i as f64 * 0.1, 0., j as f64 * 0.1));
        }
    }
    for j in 0..n {
        for i in 0..n {
            let a = j * (n + 1) + i;
            mesh.faces.push(Face {
                vertices: vec![a, a + n + 1, a + n + 2, a + 1],
                uv: None,
                material: String::new(),
                smooth: false,
                part: None,
                material_label: None,
            });
        }
    }
    mesh
}

/// The op's defaults with every amount that defaults to zero nudged, so
/// an op that does nothing by default does its work.
fn working_values(def: &Arc<dyn OpDef>) -> serde_json::Value {
    let mut values = def.defaults();
    for field in def.fields() {
        let nudge = match field.kind {
            FieldKind::Distance => 0.02,
            FieldKind::Angle => 0.2,
            FieldKind::Percent | FieldKind::Number => 0.5,
            _ => continue,
        };
        if let Some(v) = values.get_mut(&*field.key)
            && v.as_f64() == Some(0.)
        {
            *v = nudge.into();
        }
    }
    values
}

/// The op on a `side` x `side` grid: its fastest time in ms, or why it
/// didn't run (it needs a linked item, a curve, ...).
fn timed(def: &Arc<dyn OpDef>, values: &serde_json::Value, side: u32, runs: usize) -> Result<f64> {
    let base = Shared::new(grid(side));
    let stack = MeshStack {
        layout: Default::default(),
        ops: vec![MeshOp {
            name: None,
            id: 1,
            enabled: true,
            kind: OpKind::from_raw(def.id(), def.version(), values.clone()),
            selection: Vec::new(),
            falloffs: Vec::new(),
            stash: None,
            unplugged: false,
        }],
        next_id: 2,
    };
    let mut best = f64::INFINITY;
    for _ in 0..runs {
        let t = work_ms();
        let out = evaluate_stack(&base, &stack);
        best = best.min(work_ms() - t);
        match &out.statuses[0] {
            OpStatus::Failed(why) => return Err(why.clone()),
            OpStatus::Off => return Err("off".into()),
            _ => {}
        }
    }
    Ok(best)
}

/// Milliseconds this thread has spent working (its CPU time), from an
/// arbitrary start. Not the wall clock: with the whole suite running there
/// are more busy threads than cores, a short run fits between
/// interruptions and a long one does not, so the dense grid read x11 to
/// x51 on the Mac for ops that are linear (2026-12-09). Time the thread
/// spends set aside doesn't count here. Work an op hands to other threads
/// doesn't either; the loops this guard is after run on this one.
#[cfg(unix)]
fn work_ms() -> f64 {
    let mut now = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: `now` is a valid, writable timespec for the call to fill,
    // and CLOCK_THREAD_CPUTIME_ID is a clock id every supported Unix has.
    let failed = unsafe { libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &mut now) } != 0;
    assert!(!failed, "this thread's CPU clock could not be read");
    now.tv_sec as f64 * 1e3 + now.tv_nsec as f64 / 1e6
}

/// Elsewhere (Windows), the wall clock since the first call; the
/// confirming rounds are the only defence against a busy machine there.
#[cfg(not(unix))]
fn work_ms() -> f64 {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    START
        .get_or_init(std::time::Instant::now)
        .elapsed()
        .as_secs_f64()
        * 1e3
}

struct Measured {
    id: String,
    small: f64,
    dense: f64,
}
impl Measured {
    fn growth(&self) -> f64 {
        self.dense / self.small.max(1e-6)
    }
    fn too_steep(&self) -> bool {
        self.dense >= LEAST_MS && self.growth() > MOST_GROWTH
    }
    /// The dense grid ran faster than the small one: the op took another
    /// path there (a size limit, a fallback), which hides its real cost.
    fn uneven(&self) -> bool {
        self.small >= LEAST_MS && self.dense < self.small
    }
    fn suspicious(&self) -> bool {
        self.too_steep() || self.uneven()
    }
}

/// Op type `def` at both sizes, or why it didn't run.
fn measured(def: &Arc<dyn OpDef>, runs: usize) -> Result<Measured> {
    let values = working_values(def);
    let small = timed(def, &values, side(), runs)?;
    let dense = timed(def, &values, side() * 2, runs)?;
    Ok(Measured {
        id: def.id().into(),
        small,
        dense,
    })
}

/// Operandi's own op types: other tests register `test.` types in the
/// shared table.
fn own_ops() -> Vec<Arc<dyn OpDef>> {
    op_defs()
        .into_iter()
        .filter(|d| !d.id().starts_with("test."))
        .collect()
}

/// A suspect measured again and again, keeping the fastest time seen at
/// each size, until it looks fine (None) or the rounds run out (Some: it
/// really is steep). The suite runs many tests at once, and a busy machine
/// can make any single timing several times too long; only the fastest of
/// many says what the op costs.
fn confirmed(def: &Arc<dyn OpDef>) -> Option<Measured> {
    let mut best: Option<Measured> = None;
    for round in 0..CONFIRM_ROUNDS {
        if round > 0 {
            std::thread::sleep(CONFIRM_PAUSE);
        }
        let m = measured(def, RUNS).ok()?;
        let so_far = match best.take() {
            Some(b) => Measured {
                id: m.id,
                small: b.small.min(m.small),
                dense: b.dense.min(m.dense),
            },
            None => m,
        };
        if !so_far.suspicious() {
            return None;
        }
        best = Some(so_far);
    }
    best
}

#[test]
fn no_op_grows_far_faster_than_its_input() {
    // Once each first; only what looks wrong is measured with care, and
    // only after every other op has had its turn (a burst of other work
    // on the machine has likely passed by then).
    let suspects: Vec<Arc<dyn OpDef>> = own_ops()
        .into_iter()
        .filter(|d| !KNOWN.contains(&d.id()) && !SOLVES.contains(&d.id()))
        .filter(|d| measured(d, 1).is_ok_and(|m| m.suspicious()))
        .collect();
    let steep: Vec<String> = suspects
        .iter()
        .filter_map(confirmed)
        .map(|m| {
            format!(
                "{}: {:.1} ms on {} polygons, {:.1} ms on {} (x{:.1}; linear is x{LINEAR})",
                m.id,
                m.small,
                side() * side(),
                m.dense,
                4 * side() * side(),
                m.growth()
            )
        })
        .collect();
    assert!(
        steep.is_empty(),
        "these Mesh Stack ops take far longer than their input grew (look for a loop that walks \
         the whole mesh or selection once per element):\n{}",
        steep.join("\n")
    );
}

#[test]
fn the_known_list_names_real_ops_in_order() {
    let ids: Vec<String> = own_ops().iter().map(|d| d.id().to_string()).collect();
    for known in KNOWN.iter().chain(SOLVES) {
        assert!(
            ids.iter().any(|id| id == known),
            "{known} is not an op type"
        );
    }
    assert!(KNOWN.is_sorted(), "keep KNOWN sorted");
}

#[test]
#[ignore = "survey of every op's growth; see the file header"]
fn survey() {
    let (mut ran, mut skipped) = (Vec::new(), Vec::new());
    // `OPERANDI_SCALING_OP=<part of an id>` surveys only matching ops.
    let only = std::env::var("OPERANDI_SCALING_OP").ok();
    for def in own_ops() {
        if only
            .as_ref()
            .is_some_and(|part| !def.id().contains(part.as_str()))
        {
            continue;
        }
        match measured(&def, RUNS) {
            Ok(m) => ran.push(m),
            Err(why) => skipped.push((def.id().to_string(), why)),
        }
    }
    ran.sort_by(|a, b| b.growth().total_cmp(&a.growth()));
    println!(
        "SCALING: {} -> {} polygons; linear growth is x{LINEAR}",
        side() * side(),
        4 * side() * side()
    );
    for m in &ran {
        println!(
            "SCALING {:<34} {:>9.3} ms -> {:>10.3} ms  x{:.1}{}",
            m.id,
            m.small,
            m.dense,
            m.growth(),
            if m.too_steep() {
                "  TOO STEEP"
            } else if m.uneven() {
                "  UNEVEN"
            } else {
                ""
            }
        );
    }
    for (id, why) in &skipped {
        println!("SCALING skipped {id}: {why}");
    }
}
