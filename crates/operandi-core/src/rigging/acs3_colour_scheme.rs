//! Palette data adapted from Auto Character System 3 by Lukasz Pazera
//! (6805cdf6, Copyright (c) 2024, LICENSES/MIT-AutoCharacterSystem.txt).
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::character_rig::{Side, side_of};
use super::character_rig_commands::{NO_RIG, id_arg, target_rig};
use crate::{Command, Editor, Result, Scene, locator::LocatorKind};

type Args = Map<String, Value>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ColourScheme {
    #[serde(rename = "rbstd")]
    RedBlue,
    #[serde(rename = "rbdrk")]
    RedBlueAvp,
    #[serde(rename = "rbvvd")]
    RedBlueVivid,
    #[serde(rename = "rgstd")]
    RedGreen,
    #[serde(rename = "rgdrk")]
    RedGreenDark,
    #[serde(rename = "ymono")]
    YellowMono,
}

impl ColourScheme {
    pub(crate) fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "rbstd" => Self::RedBlue,
            "rbdrk" => Self::RedBlueAvp,
            "rbvvd" => Self::RedBlueVivid,
            "rgstd" => Self::RedGreen,
            "rgdrk" => Self::RedGreenDark,
            "ymono" => Self::YellowMono,
            _ => return None,
        })
    }

    fn rgb(self, colour: &str, side: Side) -> Option<[f32; 3]> {
        use ColourScheme::*;
        let red_green = matches!(self, RedGreen | RedGreenDark);
        let expanded = matches!(self, RedBlue | RedBlueAvp);
        let yellow = [0.88, 0.8, 0.18];
        let vivid_green = [0.2, 0.64, 0.17];
        let rgb = match colour {
            "ctrlPrimWire" | "ctrlPrimSolid" => match (self, side) {
                (YellowMono, _) => yellow,
                (RedBlueVivid, Side::Left) => [0.0, 0.71, 0.98],
                (RedBlueVivid, Side::Right) => [0.9, 0.05, 0.13],
                (RedBlueVivid, Side::Centre) => vivid_green,
                (_, Side::Right) => [0.9, 0.4, 0.49],
                (_, Side::Centre) => [0.8, 0.8, 0.8],
                (_, Side::Left) if red_green => [0.42, 0.8, 0.48],
                (_, Side::Left) => [0.4, 0.57, 0.91],
            },
            "ctrl1Wire" | "ctrl2Wire" if self == YellowMono => yellow,
            "ctrl1Wire" | "ctrl2Wire" if self == RedBlueVivid => vivid_green,
            "ctrl1Wire" => [0.7, 0.7, 0.7],
            "ctrl2Wire" => [0.85, 0.85, 0.55],
            "ctrl3Wire" if expanded => [0.68, 1.0, 0.73],
            "ctrl4Wire" if expanded => [0.33, 0.87, 0.8],
            "ctrl5Wire" if expanded => [1.0, 0.8, 0.05],
            "ctrl6Wire" if expanded => [0.5, 1.0, 0.31],
            "ctrl7Wire" if expanded => [0.9, 0.9, 0.9],
            "guide0" if expanded || self == RedBlueVivid => [1.0, 0.26, 0.70],
            "guide1" => [0.75, 0.35, 0.98],
            "guide2" if expanded || self == RedBlueVivid => [0.25, 0.45, 0.85],
            "guide3" if expanded || self == RedBlueVivid => [0.24, 0.67, 0.76],
            "plug" => [1.0, 0.21, 0.21],
            "socket" => [0.21, 0.6, 1.0],
            "retargetJoint" => [0.21, 0.58, 0.7],
            "ik" => [0.44, 0.72, 0.73],
            "bindJoint" => match (self, side) {
                (YellowMono, _) => [1.0, 0.58, 0.3],
                (RedBlueVivid, Side::Left) => [0.38, 0.5, 1.0],
                (RedBlueVivid, Side::Right) => [1.0, 0.31, 0.5],
                (RedBlueVivid, Side::Centre) => [0.37, 0.78, 0.7],
                (_, Side::Left) if red_green => [0.5, 0.69, 0.54],
                (_, Side::Left) => [0.49, 0.55, 0.75],
                (_, Side::Right) => [0.75, 0.5, 0.58],
                (_, Side::Centre) => [0.66, 0.7, 0.7],
            },
            _ => return None,
        };
        Some(match self {
            RedBlueAvp => rgb.map(|v: f32| v.powf(1.6)),
            RedGreenDark => {
                // At fixed hue, scaling HSV saturation and value is affine in RGB.
                let peak = rgb.into_iter().fold(0.0_f32, f32::max);
                rgb.map(|v| ((peak + (v - peak) * 1.25) * 0.75).max(0.0))
            }
            _ => rgb,
        })
    }
}

/// A rig glyph's display colour, in display RGB. Missing scheme data keeps
/// the viewport's existing theme colours for legacy rigs.
impl Scene {
    pub fn rig_item_rgb(&self, item: u64) -> Option<[f32; 3]> {
        let rig = self.character_rig_of(item)?;
        let role = rig.role_of(item)?;
        let side = side_of(role);
        let scheme = rig.colour_scheme.unwrap_or(ColourScheme::RedBlue);
        if let Some(colour) = rig.item_colours.get(&item)
            && let Some(rgb) = scheme.rgb(colour, side)
        {
            return Some(rgb);
        }
        rig.colour_scheme?;
        let colour = match self.item(item)?.locator? {
            LocatorKind::Guide if role.starts_with("root.") => "guide0",
            LocatorKind::Guide => "guide1",
            LocatorKind::Controller => "ctrlPrimSolid",
            _ => return None,
        };
        scheme
            .rgb(colour, side)
            .or_else(|| scheme.rgb("guide1", side))
    }
}

pub fn set_scheme(editor: &mut Editor, _: &str, args: &Args) -> Result<Option<Command>> {
    let root = target_rig(&editor.scene, args)?;
    let current = editor
        .scene
        .character_rig(root)
        .filter(|rig| rig.is_acs3())
        .ok_or(NO_RIG)?;
    let scheme = match args.get("scheme").and_then(Value::as_str) {
        Some("default") => None,
        Some(name) => Some(ColourScheme::parse(name).ok_or("Unknown ACS3 colour scheme")?),
        None => return Err("Give an ACS3 colour scheme".into()),
    };
    if current.colour_scheme != scheme {
        editor.anim_step("Rig Colour Scheme", |editor| {
            editor
                .scene
                .character_rig_mut(root)
                .ok_or(NO_RIG)?
                .colour_scheme = scheme;
            Ok(true)
        })?;
    }
    Ok(None)
}

pub fn set_item(editor: &mut Editor, _: &str, args: &Args) -> Result<Option<Command>> {
    let id = id_arg(args, "item")?
        .or_else(|| editor.scene.selected_items().first().copied())
        .ok_or("Select a rig guide or controller")?;
    let rig = editor
        .scene
        .character_rig_of(id)
        .filter(|rig| rig.is_acs3())
        .ok_or(NO_RIG)?;
    let kind = editor.scene.item(id).and_then(|item| item.locator);
    if !matches!(kind, Some(LocatorKind::Guide | LocatorKind::Controller)) {
        return Err("Choose a rig guide or controller".into());
    }
    let colour = args
        .get("color")
        .and_then(Value::as_str)
        .ok_or("Give a palette colour or none")?;
    let scheme = rig.colour_scheme.unwrap_or(ColourScheme::RedBlue);
    if colour != "none" && scheme.rgb(colour, Side::Centre).is_none() {
        return Err(format!("Unknown colour {colour} in this palette"));
    }
    let root = rig.root;
    editor.anim_step("Rig Item Colour", |editor| {
        let colours = &mut editor
            .scene
            .character_rig_mut(root)
            .ok_or(NO_RIG)?
            .item_colours;
        if colour == "none" {
            Ok(colours.remove(&id).is_some())
        } else if colours.get(&id).is_some_and(|old| old == colour) {
            Ok(false)
        } else {
            colours.insert(id, colour.to_owned());
            Ok(true)
        }
    })?;
    Ok(None)
}
