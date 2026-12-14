//! The Transform tool's own options from parity batch 4 (spec
//! transform-parity-2026-12-03 TX-02..TX-06): the Translate / Rotate / Scale
//! switches, and the options stored for the hands-on pass.
//!
//! **Switches (TX-03).** While a part is off, its fields are refused and
//! it adds nothing: the panel greys its X/Y/Z rows (UIC-117), turning a part
//! off puts its values back to "no change", and a script or drag that sets
//! one anyway is refused. The reference's Transform tool resets to
//! Translate off, Rotate on, Scale on, and its toolbar presets set the
//! switches to fit. Operandi's Transform button is the all-in-one preset
//! (Move, Rotate and Scale are their own tools), so all three start on
//! (*provisional* for the presets).
//!
//! **Stored options.** Morph (TX-02), the item options Pivot, Position
//! Only and Compensation, Absolute Handle and Size, Haul, Transform Normal
//! Maps (TX-05), Jitter Lock Stacked and Quantize Step U/V (TX-06) could
//! not be measured by script, and Radial Align's Center and Radial Handle
//! (TX-07) only steer its on-screen handles. They keep the reference's defaults and show
//! greyed until the hands-on pass.
use crate::{Parameters, Result, Tool};
use glam::{DVec2, DVec3};

/// The Transform tool's Translate, Rotate and Scale switches (TX-03).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TransformParts {
    pub translate: bool,
    pub rotate: bool,
    pub scale: bool,
}
impl Default for TransformParts {
    fn default() -> Self {
        Self {
            translate: true,
            rotate: true,
            scale: true,
        }
    }
}

/// Why a switched-off part's fields are refused.
pub const TURN_ON_TRANSLATE: &str = "Turn on Translate first";
pub const TURN_ON_ROTATE: &str = "Turn on Rotate first";
pub const TURN_ON_SCALE: &str = "Turn on Scale first";

impl TransformParts {
    /// Refuses a typed or scripted Transform-tool value in a part that is
    /// switched off (TX-03): the part must stay at "no change". Entry
    /// points that take values (the panel greys the rows, `tool.attr`
    /// refuses greyed rows, the MCP bridge calls this) use it.
    pub fn check(&self, tool: Tool, p: &Parameters) -> Result<()> {
        if tool == Tool::Transform && !self.translate && p.delta != DVec3::ZERO {
            return Err(TURN_ON_TRANSLATE.into());
        }
        self.check_preview(tool, p)
    }

    /// What the live preview refuses (TX-03, TX-Q6): a value in a switched
    /// off Rotate or Scale. A move with Translate off is let through: a
    /// drag away from the handles still moves the selection, as Haul is
    /// Translate (measured, research 9791660). Haul Rotate / Scale with
    /// their part off isn't measured (*provisional*).
    pub fn check_preview(&self, tool: Tool, p: &Parameters) -> Result<()> {
        if tool != Tool::Transform {
            return Ok(());
        }
        if !self.rotate && p.rotation_delta != DVec3::ZERO {
            return Err(TURN_ON_ROTATE.into());
        }
        if !self.scale && p.scale_delta != DVec3::ONE {
            return Err(TURN_ON_SCALE.into());
        }
        Ok(())
    }
}

/// Morph (TX-02): what a transform does to the selected morph map.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MorphMode {
    /// The base mesh moves (the default).
    #[default]
    None,
    /// The morph map is transformed.
    Transform,
    /// The morph keeps its shape while the base moves.
    Keep,
}

/// Haul (TX-03): what a plain drag off the handles does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Haul {
    #[default]
    Translate,
    Rotate,
    Scale,
    UniformScale,
}

/// Transform Normal Maps (TX-05).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NormalMaps {
    #[default]
    None,
    Edit,
    Update,
}

/// Options stored with the reference's defaults until the hands-on pass
/// measures them (TX-02, TX-05, TX-06). None of them changes a result yet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HandsOnOptions {
    pub morph: MorphMode,
    /// Item mode: rotate and scale about the item's pivot.
    pub pivot: bool,
    /// Item mode: change only the position channel.
    pub position_only: bool,
    /// Item mode: children keep their world placement.
    pub compensation: bool,
    /// Size the scale handle in absolute units.
    pub absolute_handle: bool,
    pub absolute_size: DVec3,
    pub haul: Haul,
    pub normal_maps: NormalMaps,
    /// Jitter: points stacked at one spot get the same offset.
    pub jitter_lock_stacked: bool,
    /// Quantize in the UV editor: the U and V steps.
    pub quantize_step_uv: DVec2,
    /// Radial Align (TX-07): where its centre handle sits, in world space.
    /// Typing it changed nothing in the reference's result; it only steers
    /// the on-screen handle. `None` until a click in the view sets it
    /// (PF-11a, probed 2026-12-14); the handles show from then on.
    pub radial_center: Option<DVec3>,
    /// Radial Align (TX-07): where its radius handle sits; stored only, as
    /// Center (*provisional*: starts at the origin).
    pub radial_handle: DVec3,
}
impl Default for HandsOnOptions {
    fn default() -> Self {
        Self {
            morph: MorphMode::None,
            pivot: false,
            position_only: false,
            compensation: false,
            absolute_handle: false,
            absolute_size: DVec3::ONE,
            haul: Haul::Translate,
            normal_maps: NormalMaps::None,
            jitter_lock_stacked: false,
            quantize_step_uv: DVec2::ZERO,
            radial_center: None,
            radial_handle: DVec3::ZERO,
        }
    }
}

/// The tools that offer Slip UVs (TX-01): Transform, Move, Rotate and Scale
/// (and the Deform presets built on them, Twist among them), Element Move,
/// Bend, Jitter and Quantize; and Smooth (leftovers-parity LO-06).
pub fn slips_uvs(tool: Tool) -> bool {
    matches!(
        tool,
        Tool::Transform
            | Tool::Move
            | Tool::Rotate
            | Tool::Scale
            | Tool::Tweak
            | Tool::Bend
            | Tool::Jitter
            | Tool::Quantize
            | Tool::Smooth
    )
}

/// Negative Scale on meshes (TX-04): off, a scale factor can't go below
/// zero, so a negative one is clamped to 0 (every point lands on the
/// centre and the field reads back 0 %). On, it mirrors the points.
pub fn clamp_mesh_scale(factors: DVec3, negative_scale: bool) -> DVec3 {
    if negative_scale {
        factors
    } else {
        factors.max(DVec3::ZERO)
    }
}
