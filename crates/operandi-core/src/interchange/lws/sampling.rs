//! Plan each exported channel before evaluating any animation. Retain
//! scalar samples only where the writer cannot preserve a curve directly.
//! A whole evaluated scene lives for at most one frame.
use super::{Out, Property, Writer, motion, n};
use crate::anim_curve::Behavior;
use crate::animation::{self, ChannelKey, TRANSFORM_CHANNELS};
use crate::{Result, Scene};
use glam::DVec3;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

enum Track {
    Fixed(f64),
    Keys(String),
    Sampled(Vec<f64>),
}

struct Motion {
    channels: [Track; 9],
    previous: Option<DVec3>,
}

#[derive(Default)]
pub(super) struct Samples {
    pub(super) frames: Vec<i64>,
    pub(super) properties: BTreeMap<ChannelKey, Vec<f64>>,
    motion: BTreeMap<u64, Motion>,
}

fn values(t: DVec3, a: DVec3, s: DVec3) -> [f64; 9] {
    [t.x, t.y, t.z, a.x, a.y, a.z, s.x, s.y, s.z]
}

fn moves(scene: &Scene, out: &Out) -> bool {
    if scene.animation.channels.is_empty() {
        return false;
    }
    // A skipped parent's motion must be baked into the retained child.
    let mut at = Some(out.id);
    while let Some(id) = at.filter(|_| at != out.parent) {
        if scene.animation.item_is_animated(id) || scene.animation.rig.on(id).next().is_some() {
            return true;
        }
        at = scene.item(id).and_then(|item| item.parent);
    }
    false
}

fn can_copy(scene: &Scene, key: &ChannelKey) -> bool {
    !scene.animation.setup && !animation::is_pending(scene, key)
}

impl Writer<'_> {
    fn plan(&self, out: &Out) -> Result<Motion> {
        let (t, angles, scale, direct) = self.local(self.scene, out)?;
        let base = values(t, angles, scale);
        let mut tracks = base.map(Track::Fixed);
        if !moves(self.scene, out) {
            return Ok(Motion {
                channels: tracks,
                previous: None,
            });
        }
        let anim = &self.scene.animation;
        let pivot_moves = crate::rig::PIVOT_CHANNELS
            .iter()
            .any(|name| anim.is_animated(&ChannelKey::new(out.id, name)));
        if !direct || pivot_moves || anim.rig.on(out.id).next().is_some() {
            tracks = base.map(|_| Track::Sampled(Vec::new()));
        } else {
            let pivot = anim
                .rig
                .pivots
                .get(&out.id)
                .copied()
                .unwrap_or_default()
                .position;
            for (src, track) in tracks.iter_mut().enumerate() {
                let (dest, sign) = self.axes.channel(src);
                let key = ChannelKey::new(out.id, TRANSFORM_CHANNELS[dest]);
                let Some(channel) = anim.channels.get(&key).filter(|c| !c.curve.is_empty()) else {
                    continue;
                };
                let curve = &channel.curve;
                let offset = if dest < 3 { pivot[dest] } else { 0. };
                // A shifted Reset would jump to the wrong position outside
                // the keys. The sampled fallback evaluates the actual pose.
                let reset = [curve.pre, curve.post].contains(&Behavior::Reset)
                    && curve.layout_boundary.map_or(0., |b| b.reset_value) != -offset;
                let body = if !reset && can_copy(self.scene, &key) {
                    let compact = super::reset::Edges::for_export(curve, offset);
                    motion::body(compact.as_ref().unwrap_or(curve), "  ", "\n", |v| {
                        (v + offset) * sign
                    })
                } else {
                    None
                };
                *track = body
                    .map(Track::Keys)
                    .unwrap_or_else(|| Track::Sampled(Vec::new()));
            }
        }
        Ok(Motion {
            channels: tracks,
            previous: None,
        })
    }

    pub(super) fn prepare<'a>(
        &mut self,
        items: impl Iterator<Item = &'a Out>,
        last: i64,
        notes: &mut BTreeSet<String>,
    ) -> Result<()> {
        let mut samples = Samples::default();
        let mut moving = Vec::new();
        let mut cameras = Vec::new();
        let mut parents = BTreeSet::new();
        if self.scene.animation.channels.iter().any(|(key, channel)| {
            let c = &channel.curve;
            self.lw_of.contains_key(&key.item)
                && c.keys.len() > 1
                && c.layout_boundary.is_none()
                && (c.pre == Behavior::Repeat
                    || matches!(c.post, Behavior::Repeat | Behavior::Reset))
        }) {
            notes.insert("Layout can evaluate Repeat and Reset differently at exact key boundaries. Check those frames".into());
        }
        for out in items {
            parents.extend(out.parent);
            if out.lw >> 28 == super::CAMERA {
                cameras.push(out.id);
            }
            let motion = self.plan(out)?;
            if motion
                .channels
                .iter()
                .any(|t| matches!(t, Track::Sampled(_)))
            {
                moving.push(out);
            }
            samples.motion.insert(out.id, motion);
            let properties: &[Property] = match out.lw >> 28 {
                super::CAMERA => &[Property::Lens, Property::Focus, Property::FStop],
                super::LIGHT => &[Property::Intensity, Property::Cone, Property::Edge],
                _ => &[],
            };
            for property in properties {
                let key = ChannelKey::new(out.id, property.channel());
                if let Some(channel) = self.scene.animation.channels.get(&key)
                    && !channel.curve.is_empty()
                    && !(can_copy(self.scene, &key)
                        && property.valid(&channel.curve)
                        && motion::simple(&channel.curve))
                {
                    samples.properties.insert(key, Vec::new());
                }
            }
        }
        if !moving.is_empty() || !samples.properties.is_empty() {
            for frame in (self.first..=last.max(self.first)).take(10_000) {
                samples.frames.push(frame);
                let time = self.scene.time.rate.tick_of(frame);
                let posed = animation::evaluate_at(self.scene, time);
                for out in &moving {
                    let motion = samples.motion.get_mut(&out.id).ok_or("Missing motion")?;
                    self.sample(&posed, out, motion)?;
                }
                for (key, values) in &mut samples.properties {
                    let value = animation::read(&posed, key)
                        .filter(|v| v.is_finite())
                        .ok_or("Invalid camera or light channel")?;
                    values.push(value);
                }
            }
            if let Some(&end) = samples.frames.last() {
                notes.insert(format!(
                    "Converted motion sampled on frames {} to {end}",
                    self.first
                ));
                if end < last {
                    notes.insert("Sampled channels limited to the first 10,000 frames".into());
                }
            }
        }
        // Layout cameras have six motion channels. Omitting parent scale
        // would change the world placement of otherwise valid children.
        for id in cameras {
            let motion = samples.motion.get(&id).ok_or("Missing camera motion")?;
            if self.camera_scaled(id, motion) {
                if parents.contains(&id) {
                    return Err("A scaled camera parent needs its scale baked into its children before LWS export".into());
                }
                notes.insert("Camera scale omitted from six-channel Layout motion".into());
            }
        }
        self.samples = samples;
        Ok(())
    }

    fn camera_scaled(&self, id: u64, motion: &Motion) -> bool {
        // A decomposed unit matrix can contain tiny floating-point errors.
        const SCALE_EPS: f64 = 1e-10;
        let non_unit = |v: f64| (v - 1.).abs() > SCALE_EPS;
        motion
            .channels
            .iter()
            .enumerate()
            .skip(6)
            .any(|(src, track)| match track {
                Track::Fixed(value) => non_unit(*value),
                Track::Sampled(values) => values.iter().any(|v| non_unit(*v)),
                Track::Keys(_) => {
                    let (dest, _) = self.axes.channel(src);
                    let key = ChannelKey::new(id, TRANSFORM_CHANNELS[dest]);
                    let curve = &self.scene.animation.channels[&key].curve;
                    [curve.pre, curve.post].contains(&Behavior::Reset)
                        || curve.keys.iter().any(|k| non_unit(k.value))
                }
            })
    }

    fn sample(&self, scene: &Scene, out: &Out, motion: &mut Motion) -> Result<()> {
        let (t, mut angles, scale, direct) = self.local(scene, out)?;
        // Only unwrap recovered matrix angles. Direct Euler keys may
        // intentionally travel several turns within one frame.
        if !direct && let Some(prev) = motion.previous {
            for i in 0..3 {
                let tau = std::f64::consts::TAU;
                angles[i] += ((prev[i] - angles[i]) / tau).round() * tau;
            }
        }
        motion.previous = Some(angles);
        for (track, value) in motion.channels.iter_mut().zip(values(t, angles, scale)) {
            if let Track::Sampled(samples) = track {
                samples.push(value);
            }
        }
        Ok(())
    }

    pub(super) fn motion(&self, s: &mut String, o: &Out, count: usize) -> Result<()> {
        let motion = self
            .samples
            .motion
            .get(&o.id)
            .ok_or("Missing item motion")?;
        let _ = writeln!(s, "NumChannels {count}");
        for (i, track) in motion.channels.iter().enumerate().take(count) {
            let _ = writeln!(s, "Channel {i}\n{{ Envelope");
            match track {
                Track::Fixed(value) => {
                    let time = n(self.first as f64 / self.fps);
                    let _ = writeln!(
                        s,
                        "  1\n  Key {} {time} 0 0 0 0 0 0 0\n  Behaviors 1 1",
                        n(*value)
                    );
                }
                Track::Keys(body) => s.push_str(body),
                Track::Sampled(values) => {
                    let _ = writeln!(s, "  {}", values.len());
                    let shape = if values.len() > 1 { 3 } else { 0 };
                    for (&frame, &value) in self.samples.frames.iter().zip(values) {
                        let time = n(frame as f64 / self.fps);
                        let _ = writeln!(s, "  Key {} {time} {shape} 0 0 0 0 0 0", n(value));
                    }
                    let _ = writeln!(s, "  Behaviors 1 1");
                }
            }
            let _ = writeln!(s, "}}");
        }
        Ok(())
    }
}
