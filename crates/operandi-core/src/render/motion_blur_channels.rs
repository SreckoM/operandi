//! `item.channel` table for motion blur (motion_blur.rs): a camera's
//! motionBlur, shutter, shutterPosition, rollingShutter and
//! rollingShutterDuration (CP-21..CP-25), and a mesh's motionBlurSteps and
//! deformationBlur (CP-27, CP-28). Each set is one undo step through the
//! panel's own command.
use crate::camera_light::{CameraEdit, CameraSettings};
use crate::channels::{Channel, ChannelType, ChannelValue, Result, Target};
use crate::item_common::ItemCommonEdit;
use crate::motion_blur::{ItemMotion, ItemMotionEdit, RollingShutter, ShutterPosition};
use crate::{Command, Scene};

const POSITIONS: &[&str] = &["Start on Frame", "Center on Frame", "End on Frame"];
const ROLLING: &[&str] = &["None", "Top to Bottom"];

fn camera(scene: &Scene, target: Target) -> Option<&CameraSettings> {
    match target {
        Target::Item(id) => scene.item(id)?.camera.as_ref(),
        _ => None,
    }
}

fn is_camera(scene: &Scene, target: Target) -> bool {
    camera(scene, target).is_some()
}

fn mesh_motion(scene: &Scene, target: Target) -> Option<ItemMotion> {
    match target {
        Target::Item(id) => {
            let item = scene.item(id).filter(|i| i.is_mesh())?;
            Some(item.common.motion.as_deref().cloned().unwrap_or_default())
        }
        _ => None,
    }
}

fn is_mesh(scene: &Scene, target: Target) -> bool {
    mesh_motion(scene, target).is_some()
}

fn camera_edit(target: Target, edit: CameraEdit) -> Result<Command> {
    match target {
        Target::Item(item) => Ok(Command::EditCamera { item, edit }),
        _ => Err("Not a camera".into()),
    }
}

fn mesh_edit(target: Target, edit: ItemMotionEdit) -> Result<Command> {
    match target {
        Target::Item(id) => Ok(Command::EditItemCommon {
            items: vec![id],
            edit: ItemCommonEdit::Motion(edit),
        }),
        _ => Err("Not a mesh item".into()),
    }
}

fn boolean(v: ChannelValue) -> Result<bool> {
    match v {
        ChannelValue::Bool(b) => Ok(b),
        _ => Err("Expected true or false".into()),
    }
}

fn float(v: ChannelValue) -> Result<f64> {
    match v {
        ChannelValue::Float(f) => Ok(f),
        ChannelValue::Int(n) => Ok(n as f64),
        _ => Err("Expected a number".into()),
    }
}

fn enum_index(v: ChannelValue) -> Result<usize> {
    match v {
        ChannelValue::Enum(i) => Ok(i),
        _ => Err("Expected one of the choices".into()),
    }
}

fn index<T: PartialEq>(all: &[T], v: &T) -> usize {
    all.iter().position(|x| x == v).unwrap_or(0)
}

/// Camera and mesh motion blur channels.
pub static CHANNELS: &[Channel] = &[
    Channel {
        name: "motionBlur",
        ty: ChannelType::Bool,
        applies: is_camera,
        get: |s, t| camera(s, t).map(|c| ChannelValue::Bool(c.motion_blur.enable)),
        set: |_, t, v| camera_edit(t, CameraEdit::MotionBlur(boolean(v)?)),
    },
    Channel {
        name: "shutter",
        ty: ChannelType::Float,
        applies: is_camera,
        get: |s, t| camera(s, t).map(|c| ChannelValue::Float(c.motion_blur.shutter)),
        set: |_, t, v| camera_edit(t, CameraEdit::Shutter(float(v)?)),
    },
    Channel {
        name: "shutterPosition",
        ty: ChannelType::Enum(POSITIONS),
        applies: is_camera,
        get: |s, t| {
            camera(s, t)
                .map(|c| ChannelValue::Enum(index(&ShutterPosition::ALL, &c.motion_blur.position)))
        },
        set: |_, t, v| {
            let p = *ShutterPosition::ALL
                .get(enum_index(v)?)
                .ok_or("Unknown Shutter Position")?;
            camera_edit(t, CameraEdit::ShutterPosition(p))
        },
    },
    Channel {
        name: "rollingShutter",
        ty: ChannelType::Enum(ROLLING),
        applies: is_camera,
        get: |s, t| {
            camera(s, t)
                .map(|c| ChannelValue::Enum(index(&RollingShutter::ALL, &c.motion_blur.rolling)))
        },
        set: |_, t, v| {
            let r = *RollingShutter::ALL
                .get(enum_index(v)?)
                .ok_or("Unknown Rolling Shutter")?;
            camera_edit(t, CameraEdit::RollingShutter(r))
        },
    },
    Channel {
        name: "rollingShutterDuration",
        ty: ChannelType::Float,
        applies: is_camera,
        get: |s, t| camera(s, t).map(|c| ChannelValue::Float(c.motion_blur.rolling_duration)),
        set: |_, t, v| camera_edit(t, CameraEdit::RollingShutterDuration(float(v)?)),
    },
    Channel {
        name: "motionBlurSteps",
        ty: ChannelType::Int,
        applies: is_mesh,
        get: |s, t| mesh_motion(s, t).map(|m| ChannelValue::Int(m.steps as i64)),
        set: |_, t, v| {
            let n = float(v)?;
            if !(n.is_finite() && n >= 0.0 && n.fract() == 0.0 && n <= u32::MAX as f64) {
                return Err("Motion Blur Steps must be a whole number".into());
            }
            mesh_edit(t, ItemMotionEdit::Steps(n as u32))
        },
    },
    Channel {
        name: "deformationBlur",
        ty: ChannelType::Bool,
        applies: is_mesh,
        get: |s, t| mesh_motion(s, t).map(|m| ChannelValue::Bool(m.deformation)),
        set: |_, t, v| mesh_edit(t, ItemMotionEdit::Deformation(boolean(v)?)),
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choice_names_follow_labels() {
        for (i, p) in ShutterPosition::ALL.iter().enumerate() {
            assert_eq!(POSITIONS[i], p.label());
        }
        for (i, r) in RollingShutter::ALL.iter().enumerate() {
            assert_eq!(ROLLING[i], r.label());
        }
    }
}
