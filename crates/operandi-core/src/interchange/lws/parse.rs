//! Keep Layout's opaque sections out of the item grammar. In particular,
//! each AddBone starts a new owner for ParentItem, pivot and motion lines.
use super::motion::{self, finite};
use super::properties::Property;
use super::{CAMERA, Entry, LIGHT, Lines, OBJECT, Parsed, item_id};
use crate::Result;
use glam::DVec3;
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn split(line: &str) -> (&str, &str) {
    line.split_once(char::is_whitespace)
        .map(|(a, b)| (a, b.trim()))
        .unwrap_or((line, ""))
}

impl<'a> Lines<'a> {
    pub(super) fn skip_empty(&mut self) {
        while self.peek() == Some("") {
            self.next();
        }
    }

    pub(super) fn nonempty(&mut self) -> Option<&'a str> {
        self.skip_empty();
        self.next()
    }

    pub(super) fn skip(&mut self, start: &str, notes: &mut BTreeSet<String>) -> Result<()> {
        let mut plugin = start == "Plugin";
        let mut depth = usize::from(!plugin);
        if plugin {
            notes.insert(
                "Plug-ins outside supported conversions kept in the source shot only".into(),
            );
        }
        while plugin || depth != 0 {
            let word = split(self.next().ok_or("Unclosed LightWave block")?).0;
            match word {
                "EndPlugin" if plugin => plugin = false,
                _ if plugin => {}
                "Plugin" => plugin = true,
                "{" => depth += 1,
                "}" => depth -= 1,
                _ => {}
            }
        }
        Ok(())
    }
}

pub(super) fn id(s: &str, kind: u32) -> Result<u32> {
    u32::from_str_radix(s, 16)
        .ok()
        .filter(|v| s.len() == 8 && *v >> 28 == kind)
        .ok_or_else(|| format!("Invalid LightWave item ID '{s}'"))
}

fn start(s: &mut Parsed, version: u32, word: &str, rest: &str) -> Result<()> {
    let kind = match word {
        "AddLight" => LIGHT,
        "AddCamera" => CAMERA,
        _ => OBJECT,
    };
    let (layer, after) = if word == "LoadObjectLayer" {
        let (layer, after) = split(rest);
        let n = layer
            .parse::<u32>()
            .ok()
            .filter(|n| (1..=u32::from(u16::MAX) + 1).contains(n))
            .ok_or("Invalid LightWave object layer")?;
        (Some(n), after)
    } else {
        (None, rest)
    };
    let index = s.counts[kind as usize];
    s.counts[kind as usize] += 1;
    let (first, tail) = split(after);
    let (lw, data) =
        if version == 8 || (id(first, kind).is_ok() && (kind != OBJECT || !tail.is_empty())) {
            (id(first, kind)?, tail)
        } else {
            (item_id(kind, index), after)
        };
    let mut entry = Entry {
        kind,
        lw,
        ..Default::default()
    };
    match word {
        "LoadObjectLayer" | "LoadObject" => {
            if data.is_empty() {
                return Err("Missing LightWave object path".into());
            }
            entry.object = Some((data.to_owned(), layer));
        }
        "AddNullObject" => entry.name = data.to_owned(),
        _ => {}
    }
    s.entries.push(entry);
    Ok(())
}

pub(super) fn triple(rest: &str) -> Result<DVec3> {
    let mut w = rest.split_whitespace();
    let mut number = || finite(w.next().ok_or("Incomplete LightWave vector")?);
    let v = DVec3::new(number()?, number()?, number()?);
    if w.next().is_some() {
        return Err("Ambiguous LightWave vector".into());
    }
    Ok(v)
}

pub(super) fn unique<T>(slot: &mut Option<T>, value: T, word: &str) -> Result<()> {
    if slot.replace(value).is_some() {
        return Err(format!("Duplicate LightWave {word}"));
    }
    Ok(())
}

pub(super) fn parent(word: &str, rest: &str) -> Result<Option<u32>> {
    if rest == "00000000" || rest == "0" {
        return Ok(None);
    }
    if word == "ParentObject" {
        let index = rest
            .parse::<usize>()
            .ok()
            .filter(|n| (1..=0x1000_0000).contains(n))
            .ok_or("Invalid LightWave parent number")?;
        return Ok(Some(item_id(OBJECT, index - 1)));
    }
    let parent = u32::from_str_radix(rest, 16)
        .ok()
        .filter(|_| rest.len() == 8)
        .ok_or("Invalid LightWave parent ID")?;
    Ok(Some(parent))
}

fn setting(
    entry: &mut Entry,
    l: &mut Lines<'_>,
    version: u32,
    word: &str,
    rest: &str,
    notes: &mut BTreeSet<String>,
) -> Result<()> {
    let mut scalar = |property: Option<Property>| -> Result<f64> {
        if rest.starts_with("(envelope)") {
            let curve = motion::envelope(l, version, notes)?;
            let value = curve.keys.first().map(|k| k.value);
            if motion::animated(&curve) {
                if let Some(property) = property {
                    if entry.settings.insert(property, curve).is_some() {
                        return Err(format!("Duplicate animated {word}"));
                    }
                } else {
                    notes.insert(format!("{word} animation left at the first key"));
                }
            }
            value.ok_or_else(|| format!("Empty LightWave {word} envelope"))
        } else {
            finite(split(rest).0)
        }
    };
    let camera = &mut entry.camera;
    // Both the old and new spelling use degree scalars and radian
    // envelope keys. Keep setup values in radians from this point on.
    let angle = |v: f64| {
        if rest.starts_with("(envelope)") {
            v
        } else {
            v.to_radians()
        }
    };
    match word {
        "LightColor" if entry.kind == LIGHT => {
            let c = triple(rest)?.to_array();
            // Legacy scenes may count from 0 to 255.
            unique(
                &mut entry.light_colour,
                if version < 3 || (version < 8 && c.iter().any(|v| *v > 1.)) {
                    c.map(|v| v / 255.)
                } else {
                    c
                },
                word,
            )?;
        }
        "LightIntensity" | "LgtIntensity" if entry.kind == LIGHT => unique(
            &mut entry.light_intensity,
            scalar(Some(Property::Intensity))?,
            word,
        )?,
        "LightType" if entry.kind == LIGHT => {
            unique(
                &mut entry.light_type,
                rest.parse().map_err(|_| "Invalid light type")?,
                word,
            )?;
        }
        "LightFalloffType" if entry.kind == LIGHT => {
            let code = rest.parse().map_err(|_| "Invalid light falloff type")?;
            if code > 3 {
                notes.insert("Unsupported light falloff. Using the light default".into());
            }
            unique(&mut entry.falloff, code, word)?;
        }
        "LightRange" if entry.kind == LIGHT && rest != "0" => {
            notes.insert("Light range kept in the source shot only".into());
        }
        "ConeAngle" | "LightConeAngle" if entry.kind == LIGHT => {
            unique(&mut entry.cone, angle(scalar(Some(Property::Cone))?), word)?
        }
        "EdgeAngle" | "LightEdgeAngle" if entry.kind == LIGHT => {
            unique(&mut entry.edge, angle(scalar(Some(Property::Edge))?), word)?
        }
        "ZoomFactor" if entry.kind == CAMERA => {
            unique(&mut camera.zoom, scalar(Some(Property::Lens))?, word)?
        }
        "ApertureHeight" if entry.kind == CAMERA => {
            unique(&mut camera.aperture, scalar(None)?, word)?
        }
        "FocalDistance" if entry.kind == CAMERA => {
            unique(&mut camera.focus, scalar(Some(Property::Focus))?, word)?
        }
        "LensFStop" if entry.kind == CAMERA => {
            unique(&mut camera.f_stop, scalar(Some(Property::FStop))?, word)?
        }
        "DepthOfField" if entry.kind == CAMERA => {
            let enabled = match rest {
                "0" => false,
                "1" => true,
                _ => return Err("Invalid LightWave depth of field switch".into()),
            };
            unique(&mut camera.depth_of_field, enabled, word)?;
        }
        "DiaphragmSides" if entry.kind == CAMERA => {
            unique(
                &mut camera.blades,
                rest.parse().map_err(|_| "Invalid diaphragm sides")?,
                word,
            )?;
        }
        "DiaphragmRotation" if entry.kind == CAMERA && finite(rest)? != 0. => {
            notes.insert("Camera iris rotation kept in the source shot only".into());
        }
        "ZoomType" if entry.kind == CAMERA && rest != "1" => {
            notes.insert("Unverified camera zoom mode. Using the saved ZoomFactor".into());
        }
        "PixelAspect" if entry.kind == CAMERA => unique(&mut camera.aspect, finite(rest)?, word)?,
        "ResolutionMultiplier" if entry.kind == CAMERA => {
            unique(&mut camera.multiplier, finite(rest)?, word)?
        }
        "FrameSize" if entry.kind == CAMERA => {
            let side = |v: &str| {
                v.parse::<u32>()
                    .ok()
                    .filter(|n| (1..=crate::render_settings::MAX_FRAME).contains(n))
                    .ok_or("Unsupported LightWave frame size")
            };
            let (width, height) = split(rest);
            unique(&mut camera.frame, [side(width)?, side(height)?], word)?;
        }
        _ => {}
    }
    Ok(())
}

fn property(s: &mut Parsed, l: &mut Lines<'_>, version: u32, word: &str, rest: &str) -> Result<()> {
    let Some(entry) = s.entries.last_mut() else {
        return Ok(());
    };
    if version == 8 {
        entry.slots.driven |= super::rig::controllers::driven_item(word, rest);
    }
    match word {
        "LightName" if entry.kind == LIGHT => entry.name = rest.to_owned(),
        "CameraName" if entry.kind == CAMERA => entry.name = rest.to_owned(),
        "ObjectMotion" | "LightMotion" | "CameraMotion" => {
            if entry.kind
                != match word {
                    "ObjectMotion" => OBJECT,
                    "LightMotion" => LIGHT,
                    _ => CAMERA,
                }
                || entry.has_motion
            {
                return Err("Ambiguous LightWave item motion".into());
            }
            entry.has_motion = true;
            motion::read(entry, l, version, &mut s.more)?;
        }
        "ParentItem" | "ParentObject" => {
            if std::mem::replace(&mut entry.has_parent, true) {
                return Err("Duplicate LightWave parent".into());
            }
            entry.parent = parent(word, rest)?;
        }
        "PivotPosition" | "PivotPoint" => {
            if entry.slots.pivot.replace(l.at - 1).is_some() {
                return Err("Duplicate LightWave pivot position".into());
            }
            entry.pivot = Some(triple(rest)?);
        }
        "PivotRotation" => {
            let angles = triple(rest)?;
            if entry.slots.pivot_rotation.replace(angles).is_some() {
                return Err("Duplicate LightWave pivot rotation".into());
            }
            if angles != DVec3::ZERO && (version != 8 || entry.kind != OBJECT) {
                return Err("Rotated Layout pivots require an LWSC 8 object or null".into());
            }
        }
        "RotationOrder" if version == 8 => {
            if std::mem::replace(&mut entry.has_order, true) {
                return Err("Duplicate LightWave rotation order".into());
            }
            // All measured Layout 2025.0.5 HPB checkpoints use order 3.
            if rest != "3" {
                return Err(format!("Unsupported Layout rotation order {rest}"));
            }
        }
        "ShowObject" | "ShowLight" | "ShowCamera" => entry.hidden = split(rest).0 == "0",
        "TargetItem" | "GoalObject" | "GoalItem" => {
            s.more
                .insert("Targets and constraints kept in the source shot only".into());
        }
        _ => setting(entry, l, version, word, rest, &mut s.more)?,
    }
    Ok(())
}

fn check_parents(entries: &[Entry]) -> Result<()> {
    let mut pending = BTreeMap::new();
    for e in entries {
        if pending.insert(e.lw, e.parent).is_some() {
            return Err(format!("Duplicate LightWave item ID {:08X}", e.lw));
        }
    }
    let mut done = BTreeSet::new();
    while let Some((&start, _)) = pending.first_key_value() {
        let mut at = Some(start);
        let mut chain = Vec::new();
        while let Some(id) = at {
            if done.contains(&id) {
                break;
            }
            at = pending.remove(&id).ok_or_else(|| {
                format!("Missing, unsupported or cyclic LightWave parent {id:08X}")
            })?;
            chain.push(id);
        }
        done.extend(chain);
    }
    Ok(())
}

pub(super) fn read(l: &mut Lines<'_>, version: u32) -> Result<Parsed> {
    let mut s = Parsed::default();
    let mut bone = false;
    let mut light_space = None;
    let mut joints = Vec::new();
    let mut skeletons = BTreeSet::new();
    while let Some(line) = l.nonempty() {
        let (word, rest) = split(line);
        if version == 8
            && matches!(
                word,
                "CurrentFrame"
                    | "ViewXYWidthHeight"
                    | "SaveRGBImagesPrefix"
                    | "SaveAlphaImagesPrefix"
            )
        {
            s.volatile.push(l.at - 1);
        }
        match word {
            "Plugin" | "{" => {
                if version == 8
                    && word == "Plugin"
                    && let Some(e) = s.entries.last_mut().filter(|e| e.kind == OBJECT)
                    && let [
                        "MeshDeformerHandler",
                        index,
                        kind @ ("_Bones" | "_Morphing"),
                    ] = rest.split_whitespace().collect::<Vec<_>>().as_slice()
                    && index.parse::<u32>().is_ok()
                {
                    if *kind == "_Bones" {
                        super::rig::weights::read(e, l, &mut s.more)?;
                    } else {
                        super::morph::read(e, l, &mut s.more)?;
                    }
                    continue;
                }
                if version == 8
                    && word == "Plugin"
                    && let Some(e) = s.entries.last_mut().filter(|e| e.kind == OBJECT)
                    && let ["DisplacementHandler", index, "LW_MorphMixer"] =
                        rest.split_whitespace().collect::<Vec<_>>().as_slice()
                    && index.parse::<u32>().is_ok()
                {
                    super::morph::read_mixer(e, l, &mut s.more)?;
                    continue;
                }
                if version == 8
                    && let Some(e) = s.entries.last_mut()
                {
                    e.slots.driven |= super::rig::controllers::driven_item(word, rest);
                }
                let mut handler = rest.split_whitespace();
                if word == "Plugin"
                    && handler.next() == Some("CameraHandler")
                    && handler.nth(1) != Some("Perspective")
                {
                    s.more.insert(
                        "Unsupported camera plug-in approximated by a perspective camera".into(),
                    );
                }
                l.skip(word, &mut s.more)?;
            }
            "EndPlugin" | "}" => return Err("Unexpected end of LightWave block".into()),
            "ColorSpaceLightColor" if version == 8 => unique(&mut light_space, rest, word)?,
            "FramesPerSecond" => unique(&mut s.fps, finite(rest)?, word)?,
            "FirstFrame" => unique(
                &mut s.range.0,
                rest.parse().map_err(|_| "Invalid first frame")?,
                word,
            )?,
            "LastFrame" => unique(
                &mut s.range.1,
                rest.parse().map_err(|_| "Invalid last frame")?,
                word,
            )?,
            "CurrentFrame" => unique(
                &mut s.current,
                rest.parse().map_err(|_| "Invalid current frame")?,
                word,
            )?,
            "CurrentCamera" => unique(
                &mut s.camera,
                rest.parse().map_err(|_| "Invalid camera number")?,
                word,
            )?,
            "LoadObjectLayer" | "LoadObject" | "AddNullObject" | "AddLight" | "AddCamera" => {
                start(&mut s, version, word, rest)?;
                bone = false;
            }
            "AddBone" if version == 8 => {
                let owner = s
                    .entries
                    .last()
                    .filter(|e| e.kind == OBJECT)
                    .ok_or("A LightWave skeleton needs an object")?;
                if !skeletons.insert(owner.lw) {
                    return Err("Duplicate Layout skeleton block".into());
                }
                super::rig::read(l, rest, owner.lw, &mut joints, &mut s.more)?;
            }
            "AddBone" | "BoneName" => {
                bone = true;
                s.more.insert("Bones kept in the source shot only".into());
            }
            _ if bone => {}
            "Channel" | "NumChannels" if version == 8 => {
                return Err("Unexpected channel outside Layout motion block".into());
            }
            _ => property(&mut s, l, version, word, rest)?,
        }
    }
    s.entries.extend(joints);
    check_parents(&s.entries)?;
    light_colours(&mut s, light_space);
    for entry in s.entries.iter_mut().filter(|e| e.light_type == Some(2)) {
        super::angles::limit(entry, &mut s.more);
    }
    if version == 8 {
        // LightType may follow falloff. Only point and spot controls
        // have been measured to normalize codes 1, 2 and 3 to SDK 1.
        for entry in &mut s.entries {
            if matches!(entry.light_type, Some(1 | 2)) && matches!(entry.falloff, Some(1..=3)) {
                entry.falloff = Some(1);
                s.more
                    .insert("Nonzero Layout light falloff approximated by inverse distance".into());
            }
        }
        super::tails::install(&mut s)?;
    }
    Ok(s)
}

fn light_colours(shot: &mut Parsed, profile: Option<&str>) {
    // LWSC 8 places the colour-space record at scene level. Resolve
    // it after reading the file, outside the scope of all plug-ins.
    let linear = match profile.map(split) {
        Some((r#""Linear""#, r#""none""#)) => true,
        None | Some((r#""sRGB""#, r#""none""#)) => false,
        Some(_) => {
            shot.more
                .insert("Unsupported light colour profile. Assuming sRGB".into());
            false
        }
    };
    for entry in &mut shot.entries {
        if let Some(rgb) = &mut entry.light_colour {
            if rgb.iter().any(|v| !(0. ..=1.).contains(v)) {
                shot.more
                    .insert("Out-of-range light colours limited to 0 through 1".into());
            }
            *rgb = rgb.map(|v| {
                let value = v.clamp(0., 1.);
                if linear {
                    value
                } else {
                    crate::colour_math::srgb_to_linear(value)
                }
            });
        }
    }
}
