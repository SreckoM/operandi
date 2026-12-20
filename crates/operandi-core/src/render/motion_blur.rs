//! Motion blur (Cycles options placement spec CP-21..CP-28): the camera's
//! shutter (Camera > Camera Effects > Motion Blur) and each mesh's own
//! steps and deformation blur (the mesh item's Render section). Final
//! renders only; the render camera's settings decide the render.
//!
//! Defaults and limits are Cycles' own (pinned Cycles 3eb35f85 and its
//! Blender add-on, read 2026-12-20), except Shutter, which the spec sets
//! to half a frame:
//! - Shutter Position Center: `scene/camera.cpp` socket `motion_position`
//!   default `MOTION_POSITION_CENTER`.
//! - Rolling Shutter None and Duration 0.1: `scene/camera.cpp` sockets
//!   `rolling_shutter_type` (`ROLLING_SHUTTER_NONE`) and
//!   `rolling_shutter_duration` (0.1, add-on range 0..1).
//! - Steps 1 (range 1..7) and Deformation Blur on: the add-on's
//!   `CyclesObjectSettings.motion_steps` and `use_deform_motion`. Cycles
//!   samples `2^steps + 1` times across the shutter (add-on
//!   `object_motion_steps`), at most `Object::MAX_MOTION_STEPS` = 129,
//!   which is why 7 is the top.
//! - Sample times: step k of n lies at `2k / (n - 1) - 1` of half the
//!   shutter around its middle (`Object::motion_time`). Start on Frame
//!   puts the shutter's middle half a shutter after the frame, End on
//!   Frame half a shutter before (add-on `sync_motion`).
use crate::Result;
use crate::time_tick::{FrameRate, Tick};
use serde::{Deserialize, Serialize};

/// Shutter default, frames (spec CP-22: half a frame, the usual film look).
pub const SHUTTER: f64 = 0.5;
/// Rolling Shutter Duration default (Cycles' `rolling_shutter_duration`).
pub const ROLLING_DURATION: f64 = 0.1;
/// Steps default and range (Cycles add-on `motion_steps`).
pub const STEPS: u32 = 1;
pub const STEPS_MAX: u32 = 7;
/// The camera's own samples across the shutter: Cycles' camera with the
/// add-on's default Steps (1), so 3.
pub const CAMERA_SAMPLES: u32 = 3;

/// CP-23 Shutter Position: where the open shutter sits around the frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShutterPosition {
    Start,
    #[default]
    Center,
    End,
}

impl ShutterPosition {
    pub const ALL: [ShutterPosition; 3] = [
        ShutterPosition::Start,
        ShutterPosition::Center,
        ShutterPosition::End,
    ];
    pub fn label(self) -> &'static str {
        match self {
            ShutterPosition::Start => "Start on Frame",
            ShutterPosition::Center => "Center on Frame",
            ShutterPosition::End => "End on Frame",
        }
    }
    /// Cycles' `MotionPosition` value.
    pub fn cycles_code(self) -> u32 {
        match self {
            ShutterPosition::Start => 0,
            ShutterPosition::Center => 1,
            ShutterPosition::End => 2,
        }
    }
}

/// CP-24 Rolling Shutter: a sensor read out line by line.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum RollingShutter {
    #[default]
    None,
    TopToBottom,
}

impl RollingShutter {
    pub const ALL: [RollingShutter; 2] = [RollingShutter::None, RollingShutter::TopToBottom];
    pub fn label(self) -> &'static str {
        match self {
            RollingShutter::None => "None",
            RollingShutter::TopToBottom => "Top to Bottom",
        }
    }
}

/// CP-21..CP-25: a camera's Motion Blur section.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MotionBlur {
    pub enable: bool,
    /// How long the shutter stays open, in frames.
    pub shutter: f64,
    pub position: ShutterPosition,
    pub rolling: RollingShutter,
    /// The part of the shutter time each line is exposed for, 0..1.
    pub rolling_duration: f64,
}

impl Default for MotionBlur {
    fn default() -> Self {
        Self {
            enable: false,
            shutter: SHUTTER,
            position: ShutterPosition::Center,
            rolling: RollingShutter::None,
            rolling_duration: ROLLING_DURATION,
        }
    }
}

impl MotionBlur {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// Whether a render through this camera blurs: on, with the shutter
    /// open for some time.
    pub fn blurs(&self) -> bool {
        self.enable && self.shutter > 0.0
    }

    pub fn validate(&self) -> Result<()> {
        if !(self.shutter.is_finite() && self.shutter >= 0.0) {
            return Err("Shutter must be 0 frames or more".into());
        }
        if !(0.0..=1.0).contains(&self.rolling_duration) {
            return Err("Rolling Shutter Duration must be between 0 and 1".into());
        }
        Ok(())
    }

    /// The middle of the open shutter for the frame at `now`, in frames
    /// from `now` (Shutter Position).
    pub fn middle_offset(&self) -> f64 {
        match self.position {
            ShutterPosition::Start => self.shutter * 0.5,
            ShutterPosition::Center => 0.0,
            ShutterPosition::End => -self.shutter * 0.5,
        }
    }

    /// The scene time of sample `k` of `n` across the shutter of the frame
    /// at `now` (Cycles' `motion_time`; `n` odd, the middle one is the
    /// shutter's middle).
    pub fn sample_time(&self, now: Tick, rate: FrameRate, k: u32, n: u32) -> Tick {
        let relative = if n > 1 {
            2.0 * k as f64 / (n - 1) as f64 - 1.0
        } else {
            0.0
        };
        let frames = self.middle_offset() + relative * self.shutter * 0.5;
        now + Tick::from_seconds(frames / rate.as_f64().max(f64::MIN_POSITIVE))
    }
}

/// How many times Cycles samples an item with `steps` across the shutter
/// (`2^steps + 1`).
pub fn samples_for_steps(steps: u32) -> u32 {
    (1u32 << steps.clamp(1, STEPS_MAX)) + 1
}

/// CP-27, CP-28: a mesh item's own motion blur rows (its Render section).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ItemMotion {
    /// More steps follow fast turns and curves more closely (1..7).
    pub steps: u32,
    /// Blur from the mesh changing shape, not only from it moving.
    pub deformation: bool,
}

impl Default for ItemMotion {
    fn default() -> Self {
        Self {
            steps: STEPS,
            deformation: true,
        }
    }
}

impl ItemMotion {
    pub fn validate(&self) -> Result<()> {
        if !(1..=STEPS_MAX).contains(&self.steps) {
            return Err(format!("Motion Blur Steps must be 1 to {STEPS_MAX}"));
        }
        Ok(())
    }

    /// Samples across the shutter for this item (`samples_for_steps`).
    pub fn samples(&self) -> u32 {
        samples_for_steps(self.steps)
    }
}

/// One Render section row on a mesh item; one undo step each.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ItemMotionEdit {
    Steps(u32),
    Deformation(bool),
}

impl ItemMotionEdit {
    pub fn label(self) -> &'static str {
        match self {
            ItemMotionEdit::Steps(_) => "Motion Blur Steps",
            ItemMotionEdit::Deformation(_) => "Deformation Blur",
        }
    }

    /// `motion` with this edit; an invalid value is refused.
    pub fn applied(self, motion: Option<&ItemMotion>) -> Result<Option<Box<ItemMotion>>> {
        let mut next = motion.cloned().unwrap_or_default();
        match self {
            ItemMotionEdit::Steps(n) => next.steps = n,
            ItemMotionEdit::Deformation(on) => next.deformation = on,
        }
        next.validate()?;
        Ok((next != ItemMotion::default()).then(|| Box::new(next)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_follow_cycles_doubling() {
        assert_eq!(samples_for_steps(1), 3);
        assert_eq!(samples_for_steps(2), 5);
        assert_eq!(samples_for_steps(7), 129);
    }

    #[test]
    fn sample_times_span_the_shutter() {
        let rate = FrameRate::new(24, 1);
        let now = rate.tick_of(10);
        let frame = rate.frame_duration().seconds();
        let mut m = MotionBlur {
            enable: true,
            shutter: 1.0,
            ..Default::default()
        };
        let at = |m: &MotionBlur, k| (m.sample_time(now, rate, k, 3) - now).seconds() / frame;
        assert!((at(&m, 0) + 0.5).abs() < 1e-6);
        assert!(at(&m, 1).abs() < 1e-6);
        assert!((at(&m, 2) - 0.5).abs() < 1e-6);
        m.position = ShutterPosition::Start;
        assert!(at(&m, 0).abs() < 1e-6);
        assert!((at(&m, 2) - 1.0).abs() < 1e-6);
        m.position = ShutterPosition::End;
        assert!((at(&m, 0) + 1.0).abs() < 1e-6);
        assert!(at(&m, 2).abs() < 1e-6);
    }

    #[test]
    fn defaults_are_dropped_and_bad_values_refused() {
        assert_eq!(ItemMotionEdit::Steps(1).applied(None).unwrap(), None);
        assert!(ItemMotionEdit::Steps(8).applied(None).is_err());
        assert!(ItemMotionEdit::Steps(0).applied(None).is_err());
        let off = ItemMotionEdit::Deformation(false).applied(None).unwrap();
        assert_eq!(off.map(|m| m.deformation), Some(false));
        let bad = MotionBlur {
            rolling_duration: 2.0,
            ..Default::default()
        };
        assert!(bad.validate().is_err());
    }
}
