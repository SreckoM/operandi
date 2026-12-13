//! ACS3 pose and action presets (`.lxp`, `DESC` "ACS Pose" / "ACS Action"),
//! read so Auto Rig can load them (ACS3 parity lane 3d).
//!
//! After Auto Character System 3 by Lukasz Pazera (MIT), whose presets
//! (`Presets/Poses`, `Presets/Actions`) store one `RSPresetRoot` group
//! locator. Each pose channel is a user channel on it named after the
//! controller: side letter, module name, `x`, controller name, then the
//! channel (`RBackLegxRevFootrotY`; actions write the same with `..`
//! between the parts, `R..BackLeg..x..RevFoot..rot.Y`). The `setup`
//! action holds a pose's values; an action's animated channels name an
//! `ENVL` in the `scene` action.
use std::collections::BTreeMap;

use super::envelope::{self, Envelope};
use super::wire::{Chunk, Reader};
use super::{Control, Error, Result};
use crate::anim_curve::Curve;

/// What kind of ACS3 preset a file is (its `DESC`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Acs3PresetKind {
    Pose,
    Action,
    /// Anything else ACS3 saves this way (armature shapes, ...).
    Other,
}

/// One ACS3 pose or action preset.
#[derive(Clone, Debug)]
pub struct Acs3Preset {
    pub kind: Acs3PresetKind,
    /// Static values by compact channel name (`RBackLegxRevFootrotY`).
    pub values: BTreeMap<String, f64>,
    /// Animated channels by compact channel name, keys at the file's own
    /// times (seconds, kept exactly).
    pub curves: BTreeMap<String, Curve>,
}

/// The `DESC` text ACS3 writes on a pose preset.
const POSE_DESC: &str = "ACS Pose";
/// The `DESC` text ACS3 writes on an action preset.
const ACTION_DESC: &str = "ACS Action";
/// The preset root's item name.
const ROOT_NAME: &str = "RSPresetRoot";
/// Channel encodings whose value an envelope drives (float, int, text).
const ENVELOPE_KINDS: [u16; 6] = [0x11, 0x12, 0x13, 0x31, 0x32, 0x33];

/// The compact form of an ACS3 preset channel name (drops the `.`s the
/// action form adds).
pub fn compact(name: &str) -> String {
    name.replace('.', "")
}

/// Reads an ACS3 pose or action preset from the whole file's bytes.
pub fn read(bytes: &[u8]) -> Result<Acs3Preset> {
    let mut go = |_: &str| true;
    let mut c = Control::new(&mut go);
    if bytes.len() > c.limits.input_bytes {
        return Err(Error::new("file_size_limit", 0, super::INPUT_TOO_BIG));
    }
    let mut r = Reader::new(bytes, 0);
    if bytes.len() < 12 || r.id()? != *b"FORM" {
        return Err(r.error("wrong_form_type", "Expected a FORM container"));
    }
    let n = r.u32()? as usize;
    let end = (n + 8).min(bytes.len());
    let _form = r.id()?;
    let mut body = Reader::new(&bytes[12..end], 12);
    let chunks = body.chunks(false, &mut c)?;
    let mut kind = Acs3PresetKind::Other;
    let mut root: Option<u32> = None;
    let mut envelopes: BTreeMap<u32, Envelope> = BTreeMap::new();
    for ch in &chunks {
        match &ch.id {
            b"DESC" => {
                let mut r = Reader::new(ch.data, ch.offset);
                let _item_type = r.string(&mut c)?;
                kind = match r.string(&mut c)?.as_str() {
                    POSE_DESC => Acs3PresetKind::Pose,
                    ACTION_DESC => Acs3PresetKind::Action,
                    _ => Acs3PresetKind::Other,
                };
            }
            b"ITEM" => {
                let mut r = Reader::new(ch.data, ch.offset);
                let _type = r.string(&mut c)?;
                let name = r.string(&mut c)?;
                let id = r.u32()?;
                if name == ROOT_NAME && root.is_none() {
                    root = Some(id);
                }
            }
            b"ENVL" => {
                let env = envelope::read(ch, &mut c)?;
                envelopes.entry(env.index).or_insert(env);
            }
            _ => {}
        }
    }
    let root = root.ok_or_else(|| Error::new("not_acs3_preset", 0, "No RSPresetRoot item"))?;
    let mut out = Acs3Preset {
        kind,
        values: BTreeMap::new(),
        curves: BTreeMap::new(),
    };
    for ch in chunks.iter().filter(|ch| &ch.id == b"ACTN") {
        action(ch, root, &envelopes, &mut out, &mut c)?;
    }
    Ok(out)
}

/// The root's `CHNN` records of one action: values, and the envelope an
/// animated channel names.
fn action(
    ch: &Chunk<'_>,
    root: u32,
    envelopes: &BTreeMap<u32, Envelope>,
    out: &mut Acs3Preset,
    c: &mut Control<'_>,
) -> Result<()> {
    let mut r = Reader::new(ch.data, ch.offset);
    let _name = r.string(c)?;
    let _kind = r.string(c)?;
    let _id = r.u32()?;
    let mut owner: Option<u32> = None;
    for sub in r.chunks(true, c)? {
        let mut s = Reader::new(sub.data, sub.offset);
        match &sub.id {
            b"ITEM" => owner = Some(s.u32()?),
            b"CHNN" if owner == Some(root) => {
                let name = compact(&s.string(c)?);
                let kind = s.u16()?;
                let env = s.vx()?;
                if ENVELOPE_KINDS.contains(&kind) {
                    if let Some(e) = envelopes.get(&env) {
                        out.curves.insert(name, envelope::to_value_curve(e).0);
                    }
                    continue;
                }
                match super::decode::value(&mut s, kind, c) {
                    Ok(super::decode::Value::Float(v)) => {
                        out.values.insert(name, v);
                    }
                    Ok(super::decode::Value::Int(v)) => {
                        out.values.insert(name, f64::from(v));
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }
    Ok(())
}
