//! Animated scalar settings. Convert both values and derivatives by the
//! same factor, then use the ordinary native channels for scrubbing.
use super::{Entry, LightKind, LightSettings, Writer, n};
use crate::anim_curve::{Behavior, Curve};
use crate::animation::{self, AnimChannel, ChannelKey};
use crate::{Item, Result, Scene};
use std::collections::BTreeSet;
use std::fmt::Write as _;

#[derive(Debug, Clone, Copy, Eq, PartialEq, Ord, PartialOrd)]
pub(super) enum Property {
    Lens,
    Focus,
    FStop,
    Intensity,
    Cone,
    Edge,
}

impl Property {
    pub(super) fn channel(self) -> &'static str {
        match self {
            Self::Lens => "focalLength",
            Self::Focus => "focusDistance",
            Self::FStop => "fStop",
            Self::Intensity => "intensity",
            Self::Cone => "coneAngle",
            Self::Edge => "softEdge",
        }
    }

    fn word(self) -> &'static str {
        match self {
            Self::Lens => "ZoomFactor",
            Self::Focus => "FocalDistance",
            Self::FStop => "LensFStop",
            Self::Intensity => "LightIntensity",
            Self::Cone => "ConeAngle",
            Self::Edge => "EdgeAngle",
        }
    }

    /// One file unit expressed in the native channel's units.
    fn factor(self, item: &Item, aperture: Option<f64>) -> Option<f64> {
        if self == Self::Lens {
            return Some(aperture.unwrap_or(item.camera.as_ref()?.film_width) / 2.);
        }
        if matches!(self, Self::Focus | Self::FStop) {
            return item.camera.as_ref().map(|_| 1.);
        }
        let kind = item.light.as_ref()?.kind;
        match self {
            Self::Intensity => {
                let default = LightSettings::new(kind).intensity;
                Some(if default > 0. { default } else { 1. })
            }
            Self::Cone if kind == LightKind::Spot => Some(2.),
            Self::Edge if kind == LightKind::Spot => Some(1.),
            _ => None,
        }
    }

    pub(super) fn valid(self, curve: &Curve) -> bool {
        let accepts_zero = matches!(self, Self::Intensity | Self::Edge);
        if !accepts_zero && [curve.pre, curve.post].contains(&Behavior::Reset) {
            return false;
        }
        curve.keys.iter().all(|k| {
            k.value.is_finite()
                && k.manual_in.is_finite()
                && k.manual_out.is_finite()
                && (k.value > 0. || accepts_zero && k.value == 0.)
                && match self {
                    Self::Lens | Self::Focus => k.value < 1e6,
                    Self::FStop => (crate::camera_props::F_STOP_MIN..1e4).contains(&k.value),
                    Self::Cone => k.value <= std::f64::consts::TAU,
                    Self::Intensity => k.value < 1e9,
                    Self::Edge => true,
                }
        })
    }
}

pub(super) fn install(
    scene: &mut Scene,
    id: u64,
    e: &mut Entry,
    notes: &mut BTreeSet<String>,
) -> Result<()> {
    for (property, mut curve) in std::mem::take(&mut e.settings) {
        let item = scene.item(id).ok_or("Missing camera or light")?;
        let Some(factor) = property.factor(item, e.camera.aperture) else {
            notes.insert(format!(
                "{} animation kept in the source shot only",
                property.word()
            ));
            continue;
        };
        for key in &mut curve.keys {
            key.value *= factor;
            key.manual_in *= factor;
            key.manual_out *= factor;
        }
        if !property.valid(&curve) {
            notes.insert(format!(
                "{} animation exceeds the native range. Using the first key",
                property.word()
            ));
            continue;
        }
        let key = ChannelKey::new(id, property.channel());
        let rest = animation::read(scene, &key).ok_or("Missing camera or light channel")?;
        scene
            .animation
            .channels
            .insert(key, AnimChannel { curve, rest });
    }
    Ok(())
}

impl Writer<'_> {
    /// Preserve directly representable lens and light animation. Only
    /// curves requiring sampling use the prepared per-frame scalar values.
    pub(super) fn scalar(
        &self,
        s: &mut String,
        id: u64,
        property: Property,
        factor: f64,
    ) -> Result<()> {
        let key = ChannelKey::new(id, property.channel());
        let word = property.word();
        let convert = |v: f64| v / factor;
        if !self.scene.animation.is_animated(&key) {
            let mut v = animation::read(self.scene, &key)
                .map(convert)
                .filter(|v| v.is_finite())
                .ok_or("Invalid camera or light channel")?;
            // A scalar angle uses degrees, while its envelope uses radians.
            if matches!(property, Property::Cone | Property::Edge) {
                v = v.to_degrees();
            }
            let _ = writeln!(s, "{word} {}", n(v));
            return Ok(());
        }
        let _ = writeln!(s, "{word} (envelope)\n{{ Envelope");
        let Some(values) = self.samples.properties.get(&key) else {
            let curve = &self.scene.animation.channels[&key].curve;
            let body = super::motion::body(curve, "  ", "\n", convert)
                .ok_or("Unsupported camera or light animation")?;
            s.push_str(&body);
            let _ = writeln!(s, "}}");
            return Ok(());
        };
        let _ = writeln!(s, "  {}", values.len());
        for (frame, value) in self.samples.frames.iter().zip(values) {
            let time = n(*frame as f64 / self.fps);
            let _ = writeln!(s, "  Key {} {time} 3 0 0 0 0 0 0", n(convert(*value)));
        }
        let _ = writeln!(s, "  Behaviors 1 1\n}}");
        Ok(())
    }
}
