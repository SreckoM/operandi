//! Cable Sim (port of qkCableKit's Cable Sim, MIT, Copyright (c) 2026
//! Leonard Billeke; notice in `docs/licenses/qkcablekit/LICENSE`):
//! quasi-static cable physics. The drawn curves' ends are pinned to parts
//! of the scene, the cable collides with other meshes and follows their
//! animation. Simulate bakes once ([`simulate`]); the op then plays the
//! bake back at the scene time without solving anything.
//!
//! The bake lives in the op's saved values (`cache`), so the scene carries
//! it. Pins and colliders are the op's item lists; empty lists mean
//! automatic (every other shown mesh). A relative morph `cable_goal` on
//! the drawn curves is the Goal: soft springs pull the cable into that
//! shape at one end of the range. A driver channel (any keyable channel of
//! any item) spreads the samples evenly over its value and can play the
//! bake back instead of the time. Friction stays off, as in the kit
//! (experimental there).
use crate::cable_sim_bake::{
    self as bake, BakeInput, Goal, GrowthPlan, HOLD, LOOP, PINGPONG, Playback, SimCache,
    growth_plan, growth_trim, growth_windows, wrap_time,
};
use crate::cable_sim_newton::{quality_lengths, settings_for};
use crate::cable_sim_rod::{BuildSettings, PRESETS, RodSystem, break_symmetry, build, quat};
use crate::cable_sim_scene::{
    Candidate, ColliderScene, Pin, PointCollider, apply_pins, bounds, corners, find_pin,
    goal_targets, is_degenerate, place_pins, safe_inv, sample_triangles,
};
use crate::curves::{self, CurveKind};
use crate::mesh_stack_builtin::{check, choice, count, distance};
use crate::meshop_curve_common::{drop_faces, kind_of, points_of, push_curve};
use crate::meshop_types::InputScope;
use crate::meshop_types::{Field, FieldKind, OpContext, OpDef, OpNote, Typed, TypedOp};
use crate::{Mesh, Result, Scene};
use glam::{DMat3, DMat4, DVec3, DVec4};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

pub const ID: &str = "cable.sim";
/// Written for Cable Geometry: radius per point, in millimetres.
pub const RADIUS_OUT: &str = "cable_sim_radius";
/// Read from the drawn curves: radius per curve, in millimetres.
pub const RADIUS_IN: &str = "cable_radius";
/// Read from the drawn curves: stiffness factor per curve.
pub const STIFFNESS_IN: &str = "cable_stiffness";
/// Read from the drawn curves: the Goal, a relative morph.
pub const GOAL_IN: &str = "cable_goal";
/// Input modes.
pub const INPUT_TIMELINE: u32 = 0;
pub const INPUT_PROGRESS: u32 = 1;
pub const INPUT_DRIVER: u32 = 2;
pub const NORMAL_OUT: &str = crate::meshop_cable_geometry::NORMAL_MAP;
const DENSE_STEPS: usize = 32;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct CableSimOp {
    /// 0 Timeline, 1 Progress, 2 Driver.
    pub input_mode: u32,
    pub progress: f64,
    /// The driving channel: an item and one of its keyable channels
    /// (`rot.Y`). Set, it spreads the bake's samples evenly over its value;
    /// Input Driver plays the bake back from it.
    pub driver_item: u64,
    pub driver_channel: String,
    /// The driver's value at the Start and the End Frame (Simulate writes
    /// them; they can be set by hand).
    pub driver_start: f64,
    pub driver_end: f64,
    pub growth: f64,
    pub growth_min_tip: f64,
    /// 0 Hold, 1 Loop, 2 Ping-Pong.
    pub before_start: u32,
    pub after_end: u32,
    /// 0 Polyline, 1 Curve, 2 B-Spline.
    pub output_type: u32,
    pub output_detail: u32,
    pub radius_map: bool,
    pub normal_map: bool,
    pub color_maps: bool,
    // Bake settings: Simulate reads them, playback doesn't.
    pub frame_start: u32,
    pub frame_end: u32,
    pub frame_rest: u32,
    pub samples: u32,
    pub forward_pass: bool,
    /// Index into PRESETS.
    pub preset: u32,
    pub radius: f64,
    pub stiffness: f64,
    pub rest_shape: f64,
    pub sim_scale: f64,
    pub pin_tolerance: f64,
    pub pin_items: Vec<u64>,
    pub collider_items: Vec<u64>,
    pub collide: bool,
    pub skin: f64,
    /// 0 Fine, 1 Normal.
    pub quality: u32,
    /// Goal morph: 0 Off, 1 Hint (lets go before storing), 2 Hold.
    pub goal_mode: u32,
    pub goal_strength: f64,
    pub goal_fade: f64,
    pub cache: Option<SimCache>,
}

impl Default for CableSimOp {
    fn default() -> Self {
        Self {
            input_mode: INPUT_TIMELINE,
            progress: 1.,
            driver_item: 0,
            driver_channel: String::new(),
            driver_start: 0.,
            driver_end: 1.,
            growth: 1.,
            growth_min_tip: 0.,
            before_start: HOLD,
            after_end: HOLD,
            output_type: 1,
            output_detail: 1,
            radius_map: true,
            normal_map: true,
            color_maps: true,
            frame_start: 0,
            frame_end: 24,
            frame_rest: 0,
            samples: 100,
            forward_pass: true,
            preset: 1,
            radius: 0.003,
            stiffness: 1.,
            rest_shape: 1.,
            sim_scale: 1.,
            pin_tolerance: 0.001,
            pin_items: Vec::new(),
            collider_items: Vec::new(),
            collide: true,
            skin: 0.0002,
            quality: 1,
            goal_mode: 1,
            goal_strength: 0.5,
            goal_fade: 0.5,
            cache: None,
        }
    }
}

/// One drawn curve as the op reads it.
struct Drawn {
    face: usize,
    positions: Vec<DVec3>,
    vertices: Vec<u32>,
    kind: CurveKind,
    closed: bool,
}

/// The curve elements of `mesh`, in mesh order: what Simulate bakes and
/// playback replaces.
fn drawn_curves(mesh: &Mesh) -> Vec<Drawn> {
    (0..mesh.faces.len())
        .filter(|&f| mesh.is_polyline(f) && mesh.faces[f].vertices.len() >= 2)
        .map(|f| {
            let (kind, closed) = kind_of(mesh, f);
            Drawn {
                face: f,
                positions: points_of(mesh, f),
                vertices: mesh.faces[f].vertices.clone(),
                kind,
                closed,
            }
        })
        .collect()
}

/// A curve's points evenly by arc length, `n` segments; a smooth curve
/// keeps its end points exactly (junctions must meet).
fn resample(d: &Drawn, n: usize) -> Vec<DVec3> {
    let mut pos = d.positions.clone();
    if d.closed && d.kind == CurveKind::Line {
        pos.push(pos[0]);
    }
    let dense = if d.kind == CurveKind::Line {
        pos.clone()
    } else {
        let mut dense = curves::sample(&pos, d.kind, d.closed, DENSE_STEPS);
        if d.closed
            && let Some(&f) = dense.first()
        {
            dense.push(f);
        }
        dense
    };
    let (fine, _, _) = crate::cable_grow_tree::polyline_samples(&dense, n + 1);
    if d.kind == CurveKind::Line || d.closed {
        return fine;
    }
    let (c0, c1) = (pos[0], pos[pos.len() - 1]);
    let span = (n as f64 / (pos.len() - 1).max(1) as f64).round().max(1.) as usize;
    crate::cable_inputs::pin_ends(&fine, c0, c1, span)
}

fn length(p: &[DVec3]) -> f64 {
    p.windows(2).map(|w| (w[1] - w[0]).length()).sum()
}

/// Mean of a weight map's positive values over a curve's points.
fn mean_positive(mesh: &Mesh, map: &str, vertices: &[u32]) -> Option<f64> {
    let m = mesh.attributes.point_weights.get(map)?;
    let v: Vec<f64> = vertices
        .iter()
        .filter_map(|i| m.get(i).copied())
        .filter(|&x| x > 0.)
        .collect();
    (!v.is_empty()).then(|| v.iter().sum::<f64>() / v.len() as f64)
}

fn rows3(m: DMat3) -> [[f64; 3]; 3] {
    let c = m.to_cols_array_2d();
    [
        [c[0][0], c[1][0], c[2][0]],
        [c[0][1], c[1][1], c[2][1]],
        [c[0][2], c[1][2], c[2][2]],
    ]
}

/// An item's evaluated mesh (its own stack run), as the viewport shows it.
fn shown_mesh(runtime: &crate::mesh_stack::Runtime, scene: &Scene, item: &crate::Item) -> Mesh {
    match runtime.current(scene, item) {
        Some(e) => (*e.mesh).clone(),
        None => (**item.mesh.shared()).clone(),
    }
}

fn triangles(mesh: &Mesh) -> Vec<[usize; 3]> {
    (0..mesh.faces.len())
        .filter(|&f| !mesh.is_polyline(f) && mesh.faces[f].vertices.len() >= 3)
        .flat_map(|f| {
            // Corner indices of face f, turned into point indices.
            let v = &mesh.faces[f].vertices;
            let tris = mesh.surface_triangles(f).unwrap_or_default();
            tris.into_iter()
                .map(move |t| t.map(|c| v[c] as usize))
                .collect::<Vec<_>>()
        })
        .collect()
}

/// The Goal morph's offset of a curve, at `count` points spread evenly
/// along it: the control points' offsets, interpolated by chord length.
/// `None` when the curve has no offset in the map.
fn goal_offsets(mesh: &Mesh, d: &Drawn, count: usize) -> Option<Vec<DVec3>> {
    let map = mesh.attributes.relative_morphs.get(GOAL_IN)?;
    let mut ids = d.vertices.clone();
    let mut ctrl = d.positions.clone();
    if d.closed && d.kind == CurveKind::Line {
        ids.push(ids[0]);
        ctrl.push(ctrl[0]);
    }
    let offs: Vec<DVec3> = ids
        .iter()
        .map(|v| map.get(v).copied().unwrap_or(DVec3::ZERO))
        .collect();
    if ctrl.len() < 2 || offs.iter().all(|o| *o == DVec3::ZERO) {
        return None;
    }
    let mut chord = vec![0.];
    for w in ctrl.windows(2) {
        chord.push(chord[chord.len() - 1] + (w[1] - w[0]).length());
    }
    let total = chord[chord.len() - 1];
    if total <= 0. {
        return None;
    }
    let out = (0..count)
        .map(|i| {
            let u = total * i as f64 / (count - 1).max(1) as f64;
            let j = chord.partition_point(|&c| c <= u).clamp(1, chord.len() - 1);
            let span = chord[j] - chord[j - 1];
            let t = if span > 0. {
                ((u - chord[j - 1]) / span).clamp(0., 1.)
            } else {
                1.
            };
            offs[j - 1].lerp(offs[j], t)
        })
        .collect();
    Some(out)
}

/// The value of the driver channel `channel` of `item` in `scene`.
fn driver_value(scene: &Scene, item: u64, channel: &str) -> Option<f64> {
    crate::animation::read(scene, &crate::animation::ChannelKey::new(item, channel))
}

/// Sample times spread evenly over the driver's value between `t0` and
/// `t1` (seconds), and its value there. The driver must change strictly
/// monotonically in between: it is read on a grid of 257 times and the
/// grid is inverted.
fn driver_times(
    scene: &Scene,
    item: u64,
    channel: &str,
    t0: f64,
    t1: f64,
    n: usize,
    fps: f64,
) -> Result<(Vec<f64>, f64, f64)> {
    let it = scene
        .item(item)
        .ok_or("Cable Sim: the Driver Item is gone")?;
    if driver_value(scene, item, channel).is_none() {
        let known = crate::animation::keyable_channels(scene, item).join(", ");
        return Err(format!(
            "Cable Sim: '{}' has no channel '{channel}' with a number. Its channels: {known}",
            it.name
        ));
    }
    const M: usize = 256;
    let grid: Vec<f64> = (0..=M)
        .map(|i| t0 + (t1 - t0) * i as f64 / M as f64)
        .collect();
    let probe: Vec<f64> = grid
        .iter()
        .map(|&t| {
            let posed =
                crate::animation::evaluate_at(scene, crate::time_tick::Tick::from_seconds(t));
            driver_value(&posed, item, channel).unwrap_or(f64::NAN)
        })
        .collect();
    let sign: Vec<i8> = probe
        .windows(2)
        .map(|w| match w[1] - w[0] {
            d if d > 0. => 1,
            d if d < 0. => -1,
            _ => 0,
        })
        .collect();
    if !(sign.iter().all(|&s| s == 1) || sign.iter().all(|&s| s == -1)) {
        let frame = |t: f64| format!("frame {:.1}", t * fps);
        let mut trouble = Vec::new();
        if sign[0] == 0 {
            trouble.push(format!("stands still from {}", frame(grid[0])));
        }
        for i in 1..sign.len() {
            if sign[i] != sign[i - 1] && trouble.len() < 4 {
                let kind = if sign[i] == 0 {
                    "stands still"
                } else if sign[i - 1] == 0 {
                    "moves again"
                } else {
                    "reverses"
                };
                trouble.push(format!("{kind} from {}", frame(grid[i])));
            }
        }
        // The longest strictly monotonic section, as a hint.
        let (mut best, mut lo) = ((0, 0), 0);
        for i in 1..=sign.len() {
            if i == sign.len() || sign[i] != sign[lo] || sign[i] == 0 {
                if sign[lo] != 0 && i - lo > best.1 - best.0 {
                    best = (lo, i);
                }
                lo = i;
            }
        }
        let hint = if best.1 > best.0 {
            format!(
                " Longest strictly monotonic section: {} to {}; put Start and End Frame there.",
                frame(grid[best.0]),
                frame(grid[best.1])
            )
        } else {
            String::new()
        };
        let what = if trouble.is_empty() {
            "direction changes".to_owned()
        } else {
            trouble.join("; ")
        };
        return Err(format!(
            "Cable Sim: the driver '{}:{channel}' does not change strictly monotonically between Start and End Frame ({what}).{hint}",
            it.name
        ));
    }
    let (d0, d1) = (probe[0], probe[M]);
    let (values, times): (Vec<f64>, Vec<f64>) = if d1 > d0 {
        (probe.clone(), grid.clone())
    } else {
        (
            probe.iter().rev().copied().collect(),
            grid.iter().rev().copied().collect(),
        )
    };
    let out = (0..=n)
        .map(|k| {
            let want = d0 + (d1 - d0) * k as f64 / n as f64;
            let j = values.partition_point(|&v| v <= want).clamp(1, M);
            let t = ((want - values[j - 1]) / (values[j] - values[j - 1])).clamp(0., 1.);
            times[j - 1] + (times[j] - times[j - 1]) * t
        })
        .collect();
    Ok((out, d0, d1))
}

/// Watches a running bake from another thread: `stop` ends it (the
/// previous bake stays), `done` is the finished fraction as f32 bits.
#[derive(Clone, Default)]
pub struct BakeWatch {
    pub stop: Arc<AtomicBool>,
    pub done: Arc<AtomicU32>,
}

impl BakeWatch {
    /// The finished fraction, 0 to 1.
    pub fn fraction(&self) -> f32 {
        f32::from_bits(self.done.load(Ordering::Relaxed))
    }
}

/// What Simulate or Check Pins found: the new cache (Simulate only), the
/// driver's values at Start and End Frame when a driver is set, and the
/// log lines.
pub struct SimReport {
    pub cache: Option<SimCache>,
    pub driver: Option<(f64, f64)>,
    pub lines: Vec<String>,
}

impl SimReport {
    /// The values Simulate writes into the step.
    pub fn values(&self) -> Result<serde_json::Map<String, serde_json::Value>> {
        let mut values = serde_json::Map::new();
        if let Some(c) = &self.cache {
            values.insert(
                "cache".into(),
                serde_json::to_value(c).map_err(|e| e.to_string())?,
            );
        }
        if let Some((a, b)) = self.driver {
            values.insert("driverStart".into(), a.into());
            values.insert("driverEnd".into(), b.into());
        }
        Ok(values)
    }
}

/// Simulate (or, with `check_only`, Check Pins) Cable Sim step `op` of
/// `item`: reads the step's input curves and the scene over the bake
/// range, and bakes. Errors say what to fix.
pub fn simulate(scene: &Scene, item: u64, op: u64, check_only: bool) -> Result<SimReport> {
    simulate_watched(scene, item, op, check_only, None)
}

/// The step's settings, clamped to what the simulation accepts.
#[derive(Clone, Copy)]
struct Tuning {
    n: usize,
    quality: &'static str,
    seg_factor: f64,
    spacing_factor: f64,
    sim_scale: f64,
    radius: f64,
    tolerance: f64,
    preset: (&'static str, f64, f64, f64),
    stiffness: f64,
}

impl Tuning {
    fn of(v: &CableSimOp) -> Self {
        let n = v.samples.clamp(4, 500) as usize;
        let quality = if v.quality == 0 { "fine" } else { "normal" };
        let (seg_factor, spacing_factor) = quality_lengths(quality);
        let sim_scale = v.sim_scale.clamp(0.25, 10.);
        let radius = v.radius.max(1e-5);
        let tolerance = v.pin_tolerance.max(0.);
        let preset = PRESETS[(v.preset as usize).min(3)];
        let stiffness = v.stiffness.max(1e-4);
        Tuning {
            n,
            quality,
            seg_factor,
            spacing_factor,
            sim_scale,
            radius,
            tolerance,
            preset,
            stiffness,
        }
    }
}

/// The bake's sample times, the driver's range if one drives the bake, and
/// the sample that sits on the Rest Frame.
struct SampleTimes {
    times: Vec<f64>,
    driver: Option<(f64, f64)>,
    kr: usize,
    t_rest: f64,
}

fn sample_times(
    scene: &Scene,
    v: &CableSimOp,
    n: usize,
    lines: &mut Vec<String>,
) -> Result<SampleTimes> {
    let rate = scene.time.rate;
    let fps = rate.as_f64();
    let (f_start, f_end, f_rest) = (
        v.frame_start as f64,
        v.frame_end as f64,
        v.frame_rest as f64,
    );
    if v.frame_start == v.frame_end {
        return Err("Cable Sim: Start Frame and End Frame are the same".into());
    }
    if !(f_start.min(f_end)..=f_start.max(f_end)).contains(&f_rest) {
        return Err("Cable Sim: the Rest Frame must lie between Start Frame and End Frame".into());
    }
    let mut times: Vec<f64> = (0..=n)
        .map(|k| (f_start + (f_end - f_start) * k as f64 / n as f64) / fps)
        .collect();
    let t_rest = f_rest / fps;
    let channel = v.driver_channel.trim();
    let mut driver = None;
    if v.driver_item != 0 && !channel.is_empty() {
        let (t, d0, d1) = driver_times(
            scene,
            v.driver_item,
            channel,
            f_start / fps,
            f_end / fps,
            n,
            fps,
        )?;
        times = t;
        driver = Some((d0, d1));
        let name = scene
            .item(v.driver_item)
            .map_or_else(String::new, |i| i.name.clone());
        let angle = if channel.starts_with("rot.") {
            format!(
                " (an angle: {:.4} to {:.4} degrees)",
                d0.to_degrees(),
                d1.to_degrees()
            )
        } else {
            String::new()
        };
        lines.push(format!(
            "Driver {name}:{channel}: {d0:.6} at the Start Frame, {d1:.6} at the End Frame{angle}; samples spread evenly over its value."
        ));
    } else if v.input_mode == INPUT_DRIVER {
        return Err(
            "Cable Sim: Input is Driver, but no Driver Item and Driver Channel are set".into(),
        );
    }
    let kr = (0..=n)
        .min_by(|&a, &b| {
            (times[a] - t_rest)
                .abs()
                .total_cmp(&(times[b] - t_rest).abs())
        })
        .unwrap_or(0);
    times[kr] = t_rest;
    Ok(SampleTimes {
        times,
        driver,
        kr,
        t_rest,
    })
}

/// The drawn curves, resampled, in world space at the Rest Frame.
struct Curves {
    world: Vec<Vec<DVec3>>,
    radii: Vec<Vec<f64>>,
    factors: Vec<f64>,
    deltas: Vec<Option<Vec<DVec3>>>,
}

fn rest_curves(
    input: &Mesh,
    drawn: &[Drawn],
    v: &CableSimOp,
    m_rest: DMat4,
    tune: &Tuning,
) -> Curves {
    let Tuning {
        radius,
        sim_scale,
        seg_factor,
        ..
    } = *tune;
    let mut world = Vec::new();
    let mut radii = Vec::new();
    let mut factors = Vec::new();
    let mut deltas: Vec<Option<Vec<DVec3>>> = Vec::new();
    for d in drawn {
        let r = mean_positive(input, RADIUS_IN, &d.vertices).map_or(radius, |mm| mm / 1000.)
            * sim_scale;
        let pts = resample(d, 64);
        let segs = ((length(&pts) / (seg_factor * r)).round() as usize).clamp(8, 400);
        let fine = resample(d, segs);
        world.push(
            fine.iter()
                .map(|&p| m_rest.transform_point3(p))
                .collect::<Vec<_>>(),
        );
        radii.push(vec![r; segs + 1]);
        deltas.push(if v.goal_mode == 0 {
            None
        } else {
            goal_offsets(input, d, segs + 1)
                .map(|o| o.into_iter().map(|d| m_rest.transform_vector3(d)).collect())
        });
        factors.push(mean_positive(input, STIFFNESS_IN, &d.vertices).unwrap_or(1.));
    }
    Curves {
        world,
        radii,
        factors,
        deltas,
    }
}

/// The rod system built from the curves, with its radius range.
struct Built {
    s: RodSystem,
    r_lo: f64,
    r_hi: f64,
    junction_tol: f64,
}

fn build_system(
    curves: &mut Curves,
    v: &CableSimOp,
    tune: &Tuning,
    lines: &mut Vec<String>,
) -> Result<Built> {
    let Tuning {
        tolerance,
        preset,
        stiffness,
        ..
    } = *tune;
    let Curves {
        world,
        radii,
        factors,
        ..
    } = curves;
    let bent = break_symmetry(world, radii, 0.1, 1e-3);
    if bent > 0 {
        lines.push(format!("{bent} curve(s) lie exactly in a plane: rest shape bulged by 0.1 radius out of the plane so the cable does not snap across."));
    }
    let r_lo = radii
        .iter()
        .flatten()
        .copied()
        .fold(f64::INFINITY, f64::min);
    let r_hi = radii.iter().flatten().copied().fold(0., f64::max);
    let junction_tol = tolerance.max(0.25 * r_lo).max(1e-6);
    let bs = BuildSettings {
        preset: (preset.1, preset.2, preset.3),
        stiffness,
        rest_shape: v.rest_shape.clamp(0., 1.),
        merge_tol: 1e-6,
        junction_tol,
        factors: Some(std::mem::take(factors)),
    };
    let s = build(world, radii, &bs)?;
    Ok(Built {
        s,
        r_lo,
        r_hi,
        junction_tol,
    })
}

/// Goal offset per particle (world), from the nearest drawn point: the
/// build may reverse and split rods and snap ends.
fn goal_deltas(
    s: &RodSystem,
    world: &[Vec<DVec3>],
    deltas: &[Option<Vec<DVec3>>],
    junction_tol: f64,
) -> Vec<DVec3> {
    let mut delta_w = vec![DVec3::ZERO; s.x.len()];
    if deltas.iter().any(Option::is_some) {
        let pts: Vec<(DVec3, DVec3)> = world
            .iter()
            .zip(deltas)
            .filter_map(|(w, d)| d.as_ref().map(|d| w.iter().copied().zip(d.iter().copied())))
            .flatten()
            .collect();
        for (i, x) in s.x_rest.iter().enumerate() {
            let near = pts
                .iter()
                .min_by(|a, b| (a.0 - *x).length().total_cmp(&(b.0 - *x).length()));
            if let Some(&(p, d)) = near
                && (p - *x).length() <= 2. * junction_tol + 1e-9
            {
                delta_w[i] = d;
            }
        }
    }
    delta_w
}

/// Each particle's segment count and the cable's total length, with the
/// report lines about junctions and size.
fn describe_system(
    s: &RodSystem,
    world: &[Vec<DVec3>],
    junction_tol: f64,
    r_lo: f64,
    tune: &Tuning,
    lines: &mut Vec<String>,
) -> (Vec<usize>, f64) {
    let Tuning {
        preset, sim_scale, ..
    } = *tune;
    let mut valence = vec![0usize; s.x.len()];
    for g in &s.seg {
        valence[g[0]] += 1;
        valence[g[1]] += 1;
    }
    let branch = valence.iter().filter(|&&c| c >= 3).count();
    if branch > 0 {
        lines.push(format!(
            "{branch} junction(s) found: {} curves became {} pieces (junction tolerance {:.1} mm).",
            world.len(),
            s.rods.len(),
            1e3 * junction_tol
        ));
    } else if world.len() > 1 {
        lines.push(format!(
            "No junction found: the {} curves are simulated as separate cables. For a junction a curve end must lie on another curve (closer than {:.1} mm).",
            world.len(),
            1e3 * junction_tol
        ));
    }
    let total_length: f64 = s.l.iter().sum();
    lines.push(format!(
        "{} curve(s), {} particles, length {:.1} mm, preset {}, radius {:.1} mm",
        world.len(),
        s.x.len(),
        1e3 * total_length,
        preset.0,
        1e3 * r_lo / sim_scale
    ));
    (valence, total_length)
}

type TriMeshes = BTreeMap<u64, (Vec<DVec3>, Vec<[usize; 3]>)>;

/// The parts an end may be pinned to, the colliders, and their meshes.
struct PinParts {
    cands: Vec<Candidate>,
    collider_ids: Vec<u64>,
    meshes: TriMeshes,
    auto_pins: bool,
}

/// Candidates are the listed items, or every other shown mesh.
fn pin_candidates(
    at_rest: &Scene,
    runtime: &crate::mesh_stack::Runtime,
    item: u64,
    v: &CableSimOp,
    lines: &mut Vec<String>,
) -> Result<PinParts> {
    let mut cands = Vec::new();
    let auto_pins = v.pin_items.is_empty();
    let mut wanted: Vec<u64> = if auto_pins {
        at_rest
            .items
            .iter()
            .filter(|i| i.id != item && i.is_mesh() && at_rest.shows(i))
            .map(|i| i.id)
            .collect()
    } else {
        v.pin_items.clone()
    };
    let auto_colliders = v.collider_items.is_empty();
    let collider_ids: Vec<u64> = if auto_colliders {
        at_rest
            .items
            .iter()
            .filter(|i| i.id != item && i.is_mesh() && at_rest.shows(i))
            .map(|i| i.id)
            .collect()
    } else {
        v.collider_items
            .iter()
            .copied()
            .filter(|&id| id != item)
            .collect()
    };
    for &id in &collider_ids {
        if !wanted.contains(&id) && auto_pins {
            wanted.push(id);
        }
    }
    let mut meshes: BTreeMap<u64, (Vec<DVec3>, Vec<[usize; 3]>)> = BTreeMap::new();
    for &id in wanted.iter().chain(&collider_ids) {
        if meshes.contains_key(&id) || id == item {
            continue;
        }
        let Some(other) = at_rest.item(id) else {
            continue;
        };
        let m = if other.is_mesh() {
            shown_mesh(runtime, at_rest, other)
        } else {
            Mesh::default()
        };
        let tris = triangles(&m);
        meshes.insert(id, (m.vertices, tris));
    }
    let mut flat = Vec::new();
    for &id in &wanted {
        let Some(other) = at_rest.item(id) else {
            lines.push(format!("Pin item {id} is gone and is skipped."));
            continue;
        };
        if id == item {
            continue;
        }
        let m = at_rest.world_matrix(id)?;
        if is_degenerate(m) {
            flat.push(other.name.clone());
            continue;
        }
        let (pts, tris) = meshes.get(&id).cloned().unwrap_or_default();
        if pts.is_empty() && auto_pins {
            continue;
        }
        if pts.is_empty() {
            lines.push(format!(
                "Pin part without mesh: {}, the end is bound to its centre.",
                other.name
            ));
        }
        cands.push(Candidate::new(id, other.name.clone(), pts, tris, m));
    }
    if !flat.is_empty() {
        lines.push(format!(
            "{} part(s) with a flattened transform (scale 0) skipped: {}",
            flat.len(),
            flat.join(", ")
        ));
    }
    Ok(PinParts {
        cands,
        collider_ids,
        meshes,
        auto_pins,
    })
}

/// A pin for every free end that has a part in reach.
fn pin_ends(
    s: &RodSystem,
    valence: &[usize],
    cands: &[Candidate],
    tolerance: f64,
    auto_pins: bool,
    total_length: f64,
    lines: &mut Vec<String>,
) -> Vec<Pin> {
    let mut pins: Vec<Pin> = Vec::new();
    for ids in s.rods.clone() {
        let rod_len = length(&ids.iter().map(|&i| s.x[i]).collect::<Vec<_>>());
        for order in [ids.clone(), ids.iter().rev().copied().collect()] {
            if valence[order[0]] != 1 {
                continue;
            }
            match find_pin(
                &order,
                &s.x,
                s.radius[order[0]],
                rod_len,
                cands,
                tolerance,
                !auto_pins,
                total_length,
            ) {
                None => {
                    let e = 1e3 * s.x[order[0]];
                    lines.push(format!(
                        "End at ({:.0}, {:.0}, {:.0}) mm stays free: no part in reach.",
                        e.x, e.y, e.z
                    ));
                }
                Some(p) => {
                    lines.push(format!(
                        "Pin: end -> {} ({})",
                        cands[p.candidate].name, p.how
                    ));
                    pins.push(p);
                }
            }
        }
    }
    pins
}

/// The world matrix of every tracked item at every sample time.
fn sample_poses(
    scene: &Scene,
    times: &[f64],
    tracked: &BTreeSet<u64>,
    n: usize,
) -> BTreeMap<u64, Vec<DMat4>> {
    let tick = |t: f64| crate::time_tick::Tick::from_seconds(t);
    let mut per_item: BTreeMap<u64, Vec<DMat4>> = tracked
        .iter()
        .map(|&id| (id, Vec::with_capacity(n + 1)))
        .collect();
    for &t in times {
        let posed = crate::animation::evaluate_at(scene, tick(t));
        for (&id, list) in per_item.iter_mut() {
            list.push(posed.world_matrix(id).unwrap_or(DMat4::IDENTITY));
        }
    }
    per_item
}

/// The pinned system and its poses, as the collider steps read them.
#[derive(Clone, Copy)]
struct Posed<'a> {
    s: &'a RodSystem,
    pins: &'a [Pin],
    cands: &'a [Candidate],
    poses_by_pin: &'a [Vec<DMat4>],
    per_item: &'a BTreeMap<u64, Vec<DMat4>>,
    valence: &'a [usize],
    at_rest: &'a Scene,
    n: usize,
    kr: usize,
    r_lo: f64,
    r_hi: f64,
}

/// The box colliders are looked for in, and how finely they are sampled.
#[derive(Clone, Copy)]
struct Reach {
    lo: DVec3,
    hi: DVec3,
    corners: [DVec3; 8],
    spacing: f64,
}

fn collider_reach(p: &Posed, spacing_factor: f64) -> Reach {
    let Posed {
        s,
        pins,
        poses_by_pin,
        valence,
        n,
        r_lo,
        r_hi,
        ..
    } = *p;
    let rod_max = s
        .rods
        .iter()
        .map(|ids| length(&ids.iter().map(|&i| s.x[i]).collect::<Vec<_>>()))
        .fold(0., f64::max);
    let mut pts_all: Vec<DVec3> = pins
        .iter()
        .flat_map(|p| p.particles.iter().map(|&i| s.x[i]))
        .collect();
    for (i, pin) in pins.iter().enumerate() {
        for m in poses_by_pin[i].iter().step_by((n / 8).max(1)) {
            pts_all.extend(pin.local_points.iter().map(|&l| m.transform_point3(l)));
        }
    }
    let pinned: BTreeSet<usize> = pins
        .iter()
        .flat_map(|p| p.particles.iter().copied())
        .collect();
    let free_end = s.rods.iter().any(|ids| {
        let (a, b) = (ids[0], ids[ids.len() - 1]);
        (valence[a] == 1 && !pinned.contains(&a)) || (valence[b] == 1 && !pinned.contains(&b))
    });
    let grow = if free_end { rod_max } else { 0.5 * rod_max } + 4. * r_hi;
    let (lo, hi) = bounds(&pts_all);
    let (reach_lo, reach_hi) = (lo - grow, hi + grow);
    let reach_c = corners(reach_lo, reach_hi);
    let spacing = spacing_factor * r_lo;
    Reach {
        lo: reach_lo,
        hi: reach_hi,
        corners: reach_c,
        spacing,
    }
}

/// The colliders found so far: each one's points, its motion over the
/// samples and its item.
#[derive(Default)]
struct Clouds {
    cols: Vec<PointCollider>,
    motion: Vec<Vec<DMat4>>,
    col_item: Vec<u64>,
}

/// One collider mesh's triangles near the cable's reach, sampled, if any
/// come near.
fn add_collider(
    p: &Posed,
    id: u64,
    mesh: &(Vec<DVec3>, Vec<[usize; 3]>),
    reach: &Reach,
    clouds: &mut Clouds,
    lines: &mut Vec<String>,
) {
    let Posed {
        per_item,
        n,
        kr,
        r_hi,
        at_rest,
        ..
    } = *p;
    let Reach {
        lo: reach_lo,
        hi: reach_hi,
        corners: reach_c,
        spacing,
    } = *reach;
    let Clouds {
        cols,
        motion,
        col_item,
    } = clouds;
    let (pts, tris) = mesh;
    if tris.is_empty() {
        return;
    }
    let list = &per_item[&id];
    if list.iter().any(|&m| is_degenerate(m)) {
        return;
    }
    let (blo, bhi) = bounds(pts);
    let box_c = corners(blo, bhi);
    let mut near = false;
    let (mut loc_lo, mut loc_hi) = (DVec3::splat(f64::INFINITY), DVec3::splat(f64::NEG_INFINITY));
    for m in list
        .iter()
        .step_by((n / 4).max(1))
        .chain(std::iter::once(&list[kr]))
        .chain(list.last())
    {
        let (wlo, whi) = bounds(&box_c.map(|c| m.transform_point3(c)));
        if whi.cmpge(reach_lo).all() && wlo.cmple(reach_hi).all() {
            near = true;
        }
        let inv = safe_inv(*m);
        let (rlo, rhi) = bounds(&reach_c.map(|c| inv.transform_point3(c)));
        loc_lo = loc_lo.min(rlo);
        loc_hi = loc_hi.max(rhi);
    }
    if !near {
        return;
    }
    let inside: Vec<[usize; 3]> = tris
        .iter()
        .filter(|t| {
            let (tlo, thi) = bounds(&[pts[t[0]], pts[t[1]], pts[t[2]]]);
            thi.cmpge(loc_lo).all() && tlo.cmple(loc_hi).all()
        })
        .copied()
        .collect();
    if inside.is_empty() {
        return;
    }
    let (samples, used) = sample_triangles(pts, &inside, spacing, 3_000_000);
    let m_o = list[kr];
    let cloud: Vec<DVec3> = samples
        .into_iter()
        .filter(|p| p.cmpge(loc_lo).all() && p.cmple(loc_hi).all())
        .map(|p| m_o.transform_point3(p))
        .collect();
    if cloud.is_empty() {
        return;
    }
    let inv_o = safe_inv(m_o);
    motion.push(list.iter().map(|&m| m * inv_o).collect::<Vec<_>>());
    let name = at_rest
        .item(id)
        .map_or_else(String::new, |i| i.name.clone());
    let still = motion
        .last()
        .is_some_and(|l: &Vec<DMat4>| l.iter().all(|m| m.abs_diff_eq(DMat4::IDENTITY, 1e-9)));
    lines.push(format!(
        "Collider {name}: {} points, {}",
        cloud.len(),
        if still { "static" } else { "moving" }
    ));
    cols.push(PointCollider::new(
        name,
        cloud,
        3. * r_hi,
        used.max(spacing),
    ));
    col_item.push(id);
}

type Ignore = Option<Vec<Option<Vec<bool>>>>;

/// A pinned end sits inside its part: there and on the next six
/// particles, contact with exactly that part doesn't count. A
/// locator pin also owns the collider that moves exactly like it
/// and lies at the end (a connector built of parts).
fn pin_contact_masks(
    p: &Posed,
    clouds: &Clouds,
    tolerance: f64,
    lines: &mut Vec<String>,
) -> (Ignore, Ignore) {
    let Posed {
        s,
        pins,
        cands,
        poses_by_pin,
        kr,
        ..
    } = *p;
    let Clouds {
        cols,
        motion,
        col_item,
    } = clouds;
    let mut ip: Vec<Option<Vec<bool>>> = vec![None; cols.len()];
    for (pi, pin) in pins.iter().enumerate() {
        let c = &cands[pin.candidate];
        for ci in 0..cols.len() {
            let mut owns = col_item[ci] == c.item;
            if !owns && c.is_locator {
                let l = &poses_by_pin[pi];
                let inv_l = safe_inv(l[kr]);
                let same = motion[ci]
                    .iter()
                    .zip(l)
                    .all(|(a, m)| a.abs_diff_eq(*m * inv_l, 1e-5));
                let gap = cols[ci]
                    .points
                    .iter()
                    .map(|p| (*p - s.x[pin.particles[0]]).length())
                    .fold(f64::INFINITY, f64::min);
                owns = same && gap <= (10. * s.radius[pin.particles[0]]).max(tolerance);
                if owns {
                    lines.push(format!("Collider {} moves like pin part {} and lies at the cable end: contact there does not count.", cols[ci].name, c.name));
                }
            }
            if !owns {
                continue;
            }
            let rod = s
                .rods
                .iter()
                .find(|r| r[0] == pin.particles[0] || r[r.len() - 1] == pin.particles[0])
                .cloned()
                .unwrap_or_default();
            let order: Vec<usize> = if rod.first() == Some(&pin.particles[0]) {
                rod
            } else {
                rod.into_iter().rev().collect()
            };
            let mask = ip[ci].get_or_insert_with(|| vec![false; s.x.len()]);
            for &i in order.iter().take(pin.particles.len() + 6) {
                mask[i] = true;
            }
        }
    }
    let im: Vec<Option<Vec<bool>>> = ip
        .iter()
        .map(|m| {
            m.as_ref()
                .map(|m| s.seg.iter().map(|g| m[g[0]] || m[g[1]]).collect())
        })
        .collect();
    (Some(ip), Some(im))
}

/// What the bake collides with, and where contact doesn't count.
struct Contact {
    scene_c: Option<ColliderScene>,
    ignore_p: Ignore,
    ignore_m: Ignore,
}

/// Colliders: every collider mesh's triangles near the cable's
/// reach, sampled at half a radius. A pin part stays its own collider;
/// the pinned end ignores contact with it.
fn colliders(
    p: &Posed,
    v: &CableSimOp,
    collider_ids: &[u64],
    meshes: &TriMeshes,
    tune: &Tuning,
    lines: &mut Vec<String>,
) -> Contact {
    let mut contact = Contact {
        scene_c: None,
        ignore_p: None,
        ignore_m: None,
    };
    if !v.collide {
        return contact;
    }
    let reach = collider_reach(p, tune.spacing_factor);
    let mut clouds = Clouds::default();
    for &id in collider_ids {
        if let Some(mesh) = meshes.get(&id) {
            add_collider(p, id, mesh, &reach, &mut clouds, lines);
        }
    }
    if clouds.cols.is_empty() {
        lines.push("No part comes within reach of the cable: baking without collision.".into());
    } else {
        let (ignore_p, ignore_m) = pin_contact_masks(p, &clouds, tune.tolerance, lines);
        contact.ignore_p = ignore_p;
        contact.ignore_m = ignore_m;
        contact.scene_c = Some(ColliderScene::new(
            clouds.cols,
            clouds.motion,
            v.skin.max(0.),
            p.kr,
        ));
    }
    contact
}

/// What the bake needs besides the rod system.
#[derive(Clone, Copy)]
struct BakeJob<'a> {
    pins: &'a [Pin],
    poses_by_pin: &'a [Vec<DMat4>],
    delta_w: &'a [DVec3],
    r_lo: f64,
    kr: usize,
    watch: Option<&'a BakeWatch>,
}

/// Pin the ends and bake every sample.
fn bake_cable(
    s: &mut RodSystem,
    v: &CableSimOp,
    tune: &Tuning,
    job: &BakeJob,
    contact: Contact,
    lines: &mut Vec<String>,
) -> Result<bake::Baked> {
    let BakeJob {
        pins,
        poses_by_pin,
        delta_w,
        r_lo,
        kr,
        watch,
    } = *job;
    let Tuning {
        n,
        quality,
        preset,
        stiffness,
        ..
    } = *tune;
    let Contact {
        mut scene_c,
        ignore_p,
        ignore_m,
    } = contact;
    let segs = apply_pins(s, pins);
    let e_mod = preset.1 * stiffness;
    let mut cfg = settings_for(quality);
    if let Some(w) = watch {
        let stop = w.stop.clone();
        cfg.poll = Some(Box::new(move || !stop.load(Ordering::Relaxed)));
    }
    let goal_mask: Vec<bool> = delta_w
        .iter()
        .zip(&s.w)
        .map(|(d, &w)| d.length() > 0.05 * r_lo && w > 0.)
        .collect();
    let targets = goal_targets(s, pins, poses_by_pin, kr, delta_w);
    let goal = (v.goal_mode != 0 && goal_mask.iter().any(|&m| m)).then(|| {
        // The goal acts at the end of the range farther from the Rest Frame.
        let end_index = if kr >= n - kr { 0 } else { n };
        let largest = delta_w.iter().map(|d| d.length()).fold(0., f64::max);
        lines.push(format!(
            "Goal from morph '{GOAL_IN}': {} particles, mode {}, acts at the {} Frame, largest offset {:.1} mm",
            goal_mask.iter().filter(|&&m| m).count(),
            if v.goal_mode == 2 { "Hold" } else { "Hint" },
            if end_index == 0 { "Start" } else { "End" },
            1e3 * largest
        ));
        Goal {
            target: &targets,
            mask: goal_mask.clone(),
            strength: v.goal_strength.clamp(0., 1.),
            fade: v.goal_fade.clamp(0.01, 1.),
            end_index,
            hold: v.goal_mode == 2,
        }
    });
    let mut report = |done: usize, total: usize| {
        if let Some(w) = watch {
            let f = done as f32 / total.max(1) as f32;
            w.done.store(f.to_bits(), Ordering::Relaxed);
            !w.stop.load(Ordering::Relaxed)
        } else {
            true
        }
    };
    let e_axial = cfg.axial_factor * e_mod;
    if !s.joint.is_empty() && !s.joint.iter().all(|j| j[1] == j[0] + 1) {
        lines.push(format!("Branched system ({} segments): dense solver, slower for long harnesses; raise Sim Radius Scale if it takes too long.", s.seg.len()));
    }
    let mut pose = |sys: &mut RodSystem, k: f64| place_pins(sys, pins, &segs, poses_by_pin, kr, k);
    let result = bake::bake(
        s,
        e_axial,
        &mut cfg,
        BakeInput {
            samples: n,
            forward: v.forward_pass,
            rest: kr,
            scene: scene_c.as_mut(),
            ignore_p,
            ignore_m,
            pose: &mut pose,
            goal,
            progress: Some(&mut report),
        },
    )?;
    let Some((poses_w, frames_w, notes)) = result else {
        return Err("Cable Sim: the bake was stopped; the previous one stays".into());
    };
    Ok((poses_w, frames_w, notes))
}

/// The step's input: the stack evaluated up to (not including) it.
fn step_input(
    at_rest: &Scene,
    runtime: &crate::mesh_stack::Runtime,
    item: u64,
    index: usize,
) -> Result<Mesh> {
    let mut below = at_rest.clone();
    let cut = below.item_mut(item).ok_or("Cable Sim: the item is gone")?;
    if let Some(s) = cut.mesh_stack.as_mut() {
        s.ops.truncate(index);
    }
    let cut = below.item(item).ok_or("Cable Sim: the item is gone")?;
    Ok(shown_mesh(runtime, &below, cut))
}

/// The baked poses in the cable item's local space, per sample, packed
/// with the notes; warns when the cable stretched.
fn pack_bake(
    cable: &[DMat4],
    baked: bake::Baked,
    s: &RodSystem,
    curves: u32,
    times: Vec<f64>,
    tune: &Tuning,
) -> (SimCache, Vec<String>) {
    let Tuning { n, sim_scale, .. } = *tune;
    let (poses_w, frames_w, notes) = baked;
    let mut worst: f64 = 0.;
    let mut poses_l = Vec::with_capacity(n + 1);
    let mut frames_l = Vec::with_capacity(n + 1);
    for k in 0..=n {
        let inv = safe_inv(cable[k]);
        poses_l.push(
            poses_w[k]
                .iter()
                .map(|&p| inv.transform_point3(p))
                .collect::<Vec<_>>(),
        );
        let qi = quat::conj(quat::from_matrix(rows3(DMat3::from_mat4(cable[k]))));
        frames_l.push(
            frames_w[k]
                .iter()
                .map(|&q| quat::normalize(quat::mul(qi, q)))
                .collect::<Vec<_>>(),
        );
        for (g, l) in s.seg.iter().zip(&s.l) {
            worst = worst.max(((poses_w[k][g[1]] - poses_w[k][g[0]]).length() / l - 1.).abs());
        }
    }
    let mut out_lines = notes;
    if worst > 1e-3 {
        out_lines.push("Warning: stretch above 0.1 percent: the cable is too short or under tension in at least one pose.".into());
    }
    let real_radius: Vec<f64> = s.radius.iter().map(|r| r / sim_scale).collect();
    let cache = SimCache::pack(
        &s.rods,
        s.rod_source.iter().map(|&i| i as u32).collect(),
        curves,
        times,
        &real_radius,
        &poses_l,
        &frames_l,
        out_lines.join("\n"),
    );
    (cache, out_lines)
}

/// [`simulate`], stoppable and reporting its progress through `watch`.
pub fn simulate_watched(
    scene: &Scene,
    item: u64,
    op: u64,
    check_only: bool,
    watch: Option<&BakeWatch>,
) -> Result<SimReport> {
    let it = scene.item(item).ok_or("Cable Sim: the item is gone")?;
    let stack = it
        .mesh_stack
        .as_ref()
        .ok_or("Cable Sim: the item has no Mesh Stack")?;
    let index = stack.index_of(op).ok_or("Cable Sim: the step is gone")?;
    let v: CableSimOp = serde_json::from_value(stack.ops[index].kind.values())
        .map_err(|e| format!("Cable Sim: {e}"))?;
    let mut lines = Vec::new();
    let tune = Tuning::of(&v);
    let Tuning {
        n,
        sim_scale,
        tolerance,
        ..
    } = tune;
    let SampleTimes {
        times,
        driver,
        kr,
        t_rest,
    } = sample_times(scene, &v, n, &mut lines)?;
    let tick = |t: f64| crate::time_tick::Tick::from_seconds(t);

    // The step's input, the stack evaluated up to (not including) it, at
    // the Rest Frame.
    let runtime = crate::mesh_stack::Runtime::default();
    let at_rest = crate::animation::evaluate_at(scene, tick(t_rest));
    let input = step_input(&at_rest, &runtime, item, index)?;
    let drawn = drawn_curves(&input);
    if drawn.is_empty() {
        return Err(format!("Cable Sim: there is no curve in '{}'", it.name));
    }

    // 1) The curves, resampled, in world space at the Rest Frame.
    if sim_scale != 1. {
        lines.push(format!(
            "Sim Radius Scale {:.0} %: baking with {sim_scale:.1} x the radius, the output carries the real radius.",
            100. * sim_scale
        ));
    }
    let m_rest = at_rest.world_matrix(item)?;
    let mut curves = rest_curves(&input, &drawn, &v, m_rest, &tune);
    let Built {
        mut s,
        r_lo,
        r_hi,
        junction_tol,
    } = build_system(&mut curves, &v, &tune, &mut lines)?;
    let delta_w = goal_deltas(&s, &curves.world, &curves.deltas, junction_tol);
    let (valence, total_length) =
        describe_system(&s, &curves.world, junction_tol, r_lo, &tune, &mut lines);

    // 2) Pins: every free end.
    let PinParts {
        cands,
        collider_ids,
        meshes,
        auto_pins,
    } = pin_candidates(&at_rest, &runtime, item, &v, &mut lines)?;
    let pins = pin_ends(
        &s,
        &valence,
        &cands,
        tolerance,
        auto_pins,
        total_length,
        &mut lines,
    );
    if check_only {
        lines.push(format!(
            "Check Pins: {} end(s) pinned. Nothing simulated, nothing written.",
            pins.len()
        ));
        return Ok(SimReport {
            cache: None,
            driver,
            lines,
        });
    }
    if pins.is_empty() {
        return Err("Cable Sim: not a single end is pinned, the cable would just fall. Draw the ends into the clamp geometry or increase Pin Tolerance.".into());
    }

    // 3) Poses of the cable item, the pin parts and the colliders per sample.
    let mut tracked: BTreeSet<u64> = pins.iter().map(|p| cands[p.candidate].item).collect();
    tracked.insert(item);
    if v.collide {
        tracked.extend(&collider_ids);
    }
    let per_item = sample_poses(scene, &times, &tracked, n);
    let poses_by_pin: Vec<Vec<DMat4>> = pins
        .iter()
        .map(|p| per_item[&cands[p.candidate].item].clone())
        .collect();

    let posed = Posed {
        s: &s,
        pins: &pins,
        cands: &cands,
        poses_by_pin: &poses_by_pin,
        per_item: &per_item,
        valence: &valence,
        at_rest: &at_rest,
        n,
        kr,
        r_lo,
        r_hi,
    };
    let contact = colliders(&posed, &v, &collider_ids, &meshes, &tune, &mut lines);

    // 4) Bake.
    let job = BakeJob {
        pins: &pins,
        poses_by_pin: &poses_by_pin,
        delta_w: &delta_w,
        r_lo,
        kr,
        watch,
    };
    let baked = bake_cable(&mut s, &v, &tune, &job, contact, &mut lines)?;

    // 5) Into the cable item's local space, per sample.
    let (cache, out_lines) = pack_bake(
        &per_item[&item],
        baked,
        &s,
        drawn.len() as u32,
        times,
        &tune,
    );
    lines.extend(out_lines);
    lines.push(format!("Baked {} samples.", n + 1));
    Ok(SimReport {
        cache: Some(cache),
        driver,
        lines,
    })
}

fn median(values: &mut [f64]) -> f64 {
    values.sort_by(f64::total_cmp);
    let n = values.len();
    if n % 2 == 1 {
        values[n / 2]
    } else {
        0.5 * (values[n / 2 - 1] + values[n / 2])
    }
}

impl CableSimOp {
    fn progress_at(&self, cache: &Playback, t: f64, driver: Option<f64>) -> f64 {
        if self.input_mode == INPUT_DRIVER {
            let span = self.driver_end - self.driver_start;
            return match driver {
                Some(d) if span.abs() >= 1e-12 => ((d - self.driver_start) / span).clamp(0., 1.),
                _ => 0.,
            };
        }
        if self.input_mode == INPUT_PROGRESS || cache.times.len() < 2 {
            return self.progress.clamp(0., 1.);
        }
        let (t0, t1) = (cache.times[0], cache.times[cache.times.len() - 1]);
        let mode = |m: u32| match m {
            1 => LOOP,
            2 => PINGPONG,
            _ => HOLD,
        };
        cache.progress_at(wrap_time(
            t,
            t0,
            t1,
            mode(self.before_start),
            mode(self.after_end),
        ))
    }
}

impl TypedOp for CableSimOp {
    fn run(&self, ctx: &OpContext) -> Result<Mesh> {
        let input = ctx.input;
        let pass = |text: String| {
            ctx.note(OpNote {
                item: 0,
                text,
                problem: true,
            });
            Ok(input.clone())
        };
        let Some(cache) = self.cache.as_ref() else {
            return pass("Not simulated yet: press Simulate".into());
        };
        let cache = match cache.unpack() {
            Ok(c) => c,
            Err(e) => return pass(e.to_string()),
        };
        let drawn = drawn_curves(input);
        let known = cache.n_sources == drawn.len();
        if !known {
            ctx.note(OpNote {
                item: 0,
                text: format!(
                    "The bake had {} curves, now there are {}: tags of the first curve for all, no colours. Simulate again.",
                    cache.n_sources,
                    drawn.len()
                ),
                problem: true,
            });
        }
        let source_of = |r: usize| -> Option<&Drawn> {
            if known {
                cache.sources.get(r).and_then(|&s| drawn.get(s))
            } else {
                drawn.first()
            }
        };
        let driver = ctx.reads.first().copied();
        if self.input_mode == INPUT_DRIVER && driver.is_none() {
            ctx.note(OpNote {
                item: 0,
                text:
                    "Input is Driver, but the Driver Item or Driver Channel is missing: playing 0 %"
                        .into(),
                problem: true,
            });
        }
        let p = self.progress_at(&cache, ctx.time.seconds(), driver);
        let detail = self.output_detail.clamp(1, 16) as usize;
        let x = cache.interpolate(p);
        let mut polys = cache.polylines(&x, detail);
        let mut normals = if self.normal_map {
            cache.frame_normals(p, &x, detail)
        } else {
            None
        };
        // Colour maps of the drawn curves: their median, on the whole rod.
        let mut colors: Vec<BTreeMap<String, DVec4>> = vec![BTreeMap::new(); polys.len()];
        if self.color_maps && known {
            for (name, map) in &input.attributes.point_colors {
                if name == NORMAL_OUT {
                    continue;
                }
                for (r, c) in colors.iter_mut().enumerate() {
                    let Some(d) = source_of(r) else { continue };
                    let vals: Vec<DVec4> = d
                        .vertices
                        .iter()
                        .filter_map(|v| map.get(v).copied())
                        .collect();
                    if vals.is_empty() {
                        continue;
                    }
                    let comp =
                        |i: usize| median(&mut vals.iter().map(|v| v[i]).collect::<Vec<_>>());
                    c.insert(name.clone(), DVec4::new(comp(0), comp(1), comp(2), comp(3)));
                }
            }
        }
        // Growth: trim by arc length from the root, without a new bake.
        let mut keep: Vec<bool> = vec![true; polys.len()];
        if self.growth < 1. - 1e-9 {
            let pl: GrowthPlan = growth_plan(&cache.rods, &cache.poses[0]);
            let wins = growth_windows(&pl, self.growth, self.growth_min_tip);
            for (r, (pts, rad)) in polys.iter_mut().enumerate() {
                let cut = growth_trim(pts, wins[r], &mut [rad]);
                if cut.is_some()
                    && let Some(n) = normals.as_mut()
                {
                    growth_trim(pts, wins[r], &mut [&mut n[r]]);
                }
                match cut {
                    Some(c) => *pts = c,
                    None => keep[r] = false,
                }
            }
        }

        // Replace the drawn curves with one curve per rod.
        let kind = match self.output_type {
            0 => CurveKind::Line,
            2 => CurveKind::BSpline,
            _ => CurveKind::Curve {
                start_control: false,
                end_control: false,
            },
        };
        let mut work = input.clone();
        let mut added: Vec<(usize, usize)> = Vec::new();
        for (r, (pts, _)) in polys.iter().enumerate() {
            if !keep[r] || pts.len() < 2 {
                continue;
            }
            let template = source_of(r).map(|d| d.face);
            push_curve(&mut work, pts, kind, false, template);
            added.push((r, work.faces.len() - 1));
        }
        let gone: BTreeSet<usize> = drawn.iter().map(|d| d.face).collect();
        let mut out = drop_faces(&work, &gone)?;
        let first = out.faces.len() - added.len();
        for (k, &(r, _)) in added.iter().enumerate() {
            let ids = out.faces[first + k].vertices.clone();
            let at = &mut out.attributes;
            if self.radius_map {
                let map = at.point_weights.entry(RADIUS_OUT.into()).or_default();
                map.extend(
                    ids.iter()
                        .copied()
                        .zip(polys[r].1.iter().map(|r| r * 1000.)),
                );
            }
            if let Some(n) = normals.as_ref().map(|n| &n[r])
                && n.len() == ids.len()
            {
                let map = at.point_colors.entry(NORMAL_OUT.into()).or_default();
                map.extend(ids.iter().copied().zip(n.iter().map(|v| v.extend(1.))));
            }
            for (name, c) in &colors[r] {
                let map = at.point_colors.entry(name.clone()).or_default();
                map.extend(ids.iter().map(|&i| (i, *c)));
            }
        }
        Ok(out)
    }
}

/// Simulate's own fields: their keys, read by the Properties panel to
/// draw the bake section apart from the playback values.
pub const BAKE_KEYS: [&str; 21] = [
    "frameStart",
    "frameEnd",
    "frameRest",
    "samples",
    "forwardPass",
    "preset",
    "radius",
    "stiffness",
    "restShape",
    "simScale",
    "pinTolerance",
    "pinItems",
    "colliderItems",
    "collide",
    "skin",
    "quality",
    "goalMode",
    "goalStrength",
    "goalFade",
    "driverItem",
    "driverChannel",
];

/// Cable Sim reads its links only when Simulate runs: playback depends on
/// nothing but its cache, so moving a pin part doesn't re-run it.
struct SimDef(Typed<CableSimOp>);

impl OpDef for SimDef {
    fn input_scope(&self, values: &serde_json::Value, _scene: &Scene) -> InputScope {
        // A driver can read any channel, including one outside the item list.
        if values["inputMode"].as_u64() == Some(u64::from(INPUT_DRIVER)) {
            InputScope::Live
        } else {
            InputScope::Values
        }
    }

    fn id(&self) -> &str {
        self.0.id()
    }
    fn label(&self) -> &str {
        self.0.label()
    }
    fn folder(&self) -> &str {
        self.0.folder()
    }
    fn takes_selection(&self) -> bool {
        false
    }
    fn fields(&self) -> &[Field] {
        self.0.fields()
    }
    fn defaults(&self) -> serde_json::Value {
        self.0.defaults()
    }
    fn read(&self, version: u32, values: &serde_json::Value) -> Result<serde_json::Value> {
        self.0.read(version, values)
    }
    fn links(&self, _values: &serde_json::Value, _scene: &Scene) -> Vec<u64> {
        Vec::new()
    }
    fn uses_time(&self) -> bool {
        true
    }
    /// Input Driver: the driver channel's value now.
    fn scene_reads(&self, values: &serde_json::Value, scene: &Scene, _item: u64) -> Vec<f64> {
        let mode = values["inputMode"].as_u64().unwrap_or(0) as u32;
        let item = values["driverItem"].as_u64().unwrap_or(0);
        let channel = values["driverChannel"].as_str().unwrap_or("").trim();
        if mode != INPUT_DRIVER || item == 0 || channel.is_empty() {
            return Vec::new();
        }
        driver_value(scene, item, channel).into_iter().collect()
    }
    fn field_unavailable(&self, key: &str, values: &serde_json::Value) -> Option<String> {
        let mode = values["inputMode"].as_u64().unwrap_or(0) as u32;
        let name = ["Timeline", "Progress", "Driver"]
            .get(mode as usize)
            .copied()
            .unwrap_or("Timeline");
        match key {
            "progress" if mode != INPUT_PROGRESS => Some(format!("Input is {name}")),
            "beforeStart" | "afterEnd" if mode != INPUT_TIMELINE => {
                Some(format!("Input is {name}"))
            }
            "driverStart" | "driverEnd" if mode != INPUT_DRIVER => Some(format!("Input is {name}")),
            "skin" if values["collide"] == false => Some("Collide is off".into()),
            "goalStrength" | "goalFade" if values["goalMode"].as_u64() == Some(0) => {
                Some("Goal is off".into())
            }
            _ => None,
        }
    }
    fn run(&self, ctx: &OpContext, values: &serde_json::Value) -> Result<Mesh> {
        self.0.run(ctx, values)
    }
}

pub(crate) fn entries() -> Vec<Arc<dyn OpDef>> {
    let preset_names = [
        "Silicone",
        "Sheathed Soft",
        "Single Strand",
        "Sheathed Stiff",
    ];
    vec![Arc::new(SimDef(Typed::<CableSimOp>::new(
        ID,
        "Cable Sim",
        "Curves",
        false,
        vec![
            choice("inputMode", "Input", &["Timeline", "Progress", "Driver"]),
            Field::new("progress", "Progress", FieldKind::Percent),
            Field::new("driverStart", "Driver at Start", FieldKind::Number),
            Field::new("driverEnd", "Driver at End", FieldKind::Number),
            choice(
                "beforeStart",
                "Before Start",
                &["Hold", "Loop", "Ping-Pong"],
            ),
            choice("afterEnd", "After End", &["Hold", "Loop", "Ping-Pong"]),
            Field::new("growth", "Growth", FieldKind::Percent),
            distance("growthMinTip", "Growth Min Tip"),
            choice(
                "outputType",
                "Output Type",
                &["Polyline", "Curve", "B-Spline"],
            ),
            count("outputDetail", "Output Detail", 1, 16),
            check("radiusMap", "Radius Map"),
            check("normalMap", "Normal Map"),
            check("colorMaps", "Colour Maps"),
            count("frameStart", "Start Frame", 0, 100_000),
            count("frameEnd", "End Frame", 0, 100_000),
            count("frameRest", "Rest Frame", 0, 100_000),
            count("samples", "Samples", 4, 500),
            check("forwardPass", "Forward Pass"),
            choice("preset", "Material Preset", &preset_names),
            distance("radius", "Radius"),
            Field::new("stiffness", "Stiffness", FieldKind::Percent),
            Field::new("restShape", "Rest Shape", FieldKind::Percent),
            Field::new("simScale", "Sim Radius Scale", FieldKind::Percent),
            distance("pinTolerance", "Pin Tolerance"),
            Field::new("pinItems", "Pin Items", FieldKind::Items),
            Field::new("colliderItems", "Colliders", FieldKind::Items),
            check("collide", "Collide"),
            distance("skin", "Collision Offset"),
            choice("quality", "Quality", &["Fine", "Normal"]),
            Field::new("driverItem", "Driver Item", FieldKind::AnyItem),
            Field::new("driverChannel", "Driver Channel", FieldKind::Text),
            choice("goalMode", "Goal", &["Off", "Hint", "Hold"]),
            Field::new("goalStrength", "Goal Strength", FieldKind::Percent),
            Field::new("goalFade", "Goal Fade", FieldKind::Percent),
            Field::new("cache", "Cache", FieldKind::Hidden),
        ],
    )))]
}

/// `cable.simulate`: Simulate as a command, one undo step that saves the
/// new bake with the step.
pub(crate) fn simulate_command(
    e: &crate::Editor,
    op: crate::mesh_stack_editor::OpRef,
) -> Result<crate::Command> {
    let stack = e
        .scene
        .item(op.item)
        .and_then(|it| it.mesh_stack.as_ref())
        .ok_or("The item has no Mesh Stack")?;
    let index = stack.index_of(op.op).ok_or("The mesh operation is gone")?;
    if stack.ops[index].kind.type_id() != ID {
        return Err("Only a Cable Sim mesh operation can be simulated".into());
    }
    let report = simulate(&e.scene, op.item, op.op, false)?;
    let values = report.values()?;
    Ok(crate::Command::MeshOpSet { op, values })
}
