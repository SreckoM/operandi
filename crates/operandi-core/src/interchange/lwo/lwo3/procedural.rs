//! Native procedural branches are retained for Layout. Only accept the
//! self-contained 2025 shapes verified by a save.
//! The leading letter of each field is the node family's prefix.
use super::{Node, Wire, chunks, preserve::shape};
use crate::Result;
use std::collections::{BTreeMap, BTreeSet};

const INVALID: &str = "Unsupported or dependent procedural settings";

fn layout(server: &str) -> Option<&'static str> {
    Some(match server {
        "Checkerboard" => "CBGC CFGC COPC CSCL CPOS CROT CFAL CFOT CMOD CWRL CINV CREF",
        "Bricks" => {
            "BBGC BFGC BOPC BLIN BFUZ BAXS BSCL BPOS BROT BFAL BFOT BMOD BWRL BINV BREF BBMP"
        }
        "Wood" => {
            "WBGC WFGC WOPC WFRE WTRB WRSP WRSH WSCL WPOS WROT WFAL WFOT WMOD WWRL WINV WREF WBMP WAXS"
        }
        "Marble" => {
            "MBGC MFGC MOPC MVSP MDIS MNSC MCON MFRE MSCL MPOS MROT MFAL MFOT MMOD MWRL MINV MREF MBMP MAXS"
        }
        "Turbulence" => {
            "TBGC TFGC TOPC TSML TCON TFRE TSCL TPOS TROT TFAL TFOT TMOD TWRL TINV TREF TBMP"
        }
        "FBM" => "FBGC FFGC FOPC FSML FCON FFRE FSCL FPOS FROT FFAL FFOT FMOD FWRL FINV FREF FBMP",
        "Crumple" => "CBGC CFGC COPC CSML CFRE CSCL CPOS CROT CFAL CFOT CMOD CWRL CINV CREF CBMP",
        "Noise" => "FFRQ FAMP FPHS FMDE FCLL FCLH",
        "Color" => "COLR",
        "Mixer" => "MBGC MFGC MOPC MMOD MINV",
        "CheckerBoard2D" => {
            "CBGC CFGC COPC CMOD CINV CMAP CAXS CWTI CHTI CSCL CPOS CROT CFAL CFOT CWRL CREF CUVI CUTI CTIM"
        }
        "Bricks2D" => {
            "BBGC BFGC BOPC BMOD BINV BBMP BMAP BAXS BWTI BHTI BMOW BMSM BMSH BSCL BPOS BROT BFAL BFOT BWRL BREF BUVI BUTI BTIM"
        }
        "Turbulence2D" => {
            "TBGC TFGC TOPC TMOD TINV TBMP TMAP TAXS TWTI THTI TSML TCNT TFRQ TSCL TPOS TROT TFAL TFOT TWRL TREF TUVI TUTI TTIM"
        }
        _ => return None,
    })
}

pub(super) fn known(server: &str) -> bool {
    server == "Add" || layout(server).is_some()
}

pub(super) fn constant(data: &[u8], count: usize) -> Result<[f64; 3]> {
    let v = shape(data, &[b"VPRM"])?;
    let p = shape(v[0].1, &[b"    ", b"VPVL"])?;
    let values = shape(p[1].1, &[b"    "])?[0].1;
    if p[0].1 != [0, 0, 0, 3, 0, 0, 0, 0]
        || values.len() != 4 * count + 2
        || !values.ends_with(&[0, 0])
    {
        return Err(INVALID.into());
    }
    let mut result = [0.; 3];
    for (slot, bytes) in result.iter_mut().zip(values.as_chunks::<4>().0) {
        *slot = f64::from(f32::from_be_bytes(*bytes));
        if !slot.is_finite() {
            return Err(INVALID.into());
        }
    }
    Ok(result)
}

pub(super) fn validate(server: &str, data: &[u8]) -> Result<()> {
    let mut keys = layout(server).ok_or(INVALID)?.split_whitespace();
    let mut size = 0;
    for (id, body) in chunks(data, true)? {
        size += 8 + body.len().next_multiple_of(2);
        let key = keys.next().ok_or(INVALID)?;
        let suffix = &key[1..];
        if &id == b"FORM" && body.starts_with(key.as_bytes()) {
            let count = match suffix {
                "BGC" | "FGC" | "SCL" | "POS" | "ROT" | "FAL" | "OLR" => 3,
                "OPC" | "BMP" | "LIN" | "FUZ" | "FRE" | "TRB" | "RSP" | "RSH" | "VSP" | "DIS"
                | "NSC" | "CON" | "SML" | "FRQ" | "AMP" | "PHS" | "CLL" | "CLH" | "MOW" | "MSM"
                | "MSH" | "CNT" => 1,
                _ => return Err(INVALID.into()),
            };
            constant(&body[4..], count)?;
        } else if id == key.as_bytes() {
            let valid = match suffix {
                "REF" => body == [0, 0],
                "UVI" => {
                    body.len().is_multiple_of(2)
                        && body.ends_with(&[0])
                        && super::preserve::text(body).is_ok()
                }
                "FOT" | "MOD" | "WRL" | "INV" | "AXS" | "MDE" | "MAP" | "WTI" | "HTI" | "UTI"
                | "TIM" => body.len() == 4,
                _ => false,
            };
            if !valid {
                return Err(INVALID.into());
            }
        } else {
            return Err(INVALID.into());
        }
    }
    if keys.next().is_some() || size != data.len() {
        return Err(INVALID.into());
    }
    Ok(())
}

pub(super) fn valid_wire(from: &str, to: &str, w: &Wire) -> bool {
    let output = w.output.as_str();
    let input = w.input.as_str();
    let color =
        output == "Color" && (from == "Image" || known(from) && !matches!(from, "Noise" | "Add"));
    let bump =
        output == "Bump" && (from == "Image" || layout(from).is_some_and(|l| l.contains("BMP")));
    let scalar = match from {
        "Scalar" => output == "Scalar",
        "Image" => matches!(output, "Red" | "Green" | "Blue" | "Luma" | "Alpha"),
        "Noise" | "Add" => output == "Result",
        "Color" => false,
        _ => known(from) && output == "Alpha",
    };
    match to {
        "Standard" | "Principled BSDF" => {
            known(from)
                && match input {
                    "Color" | "Luminous Color" | "Transmittance" | "Subsurface Scattering" => color,
                    "Bump" => bump,
                    "Roughness" | "Metallic" | "Clearcoat" | "Clearcoat Gloss" | "Glossiness"
                    | "Reflection" | "Specular" | "Transparency" | "Diffuse" | "Luminous"
                    | "Luminosity" | "Bump Height" | "Sheen" | "Anisotropic" | "Subsurface"
                    | "Refraction Index" => scalar,
                    _ => false,
                }
        }
        "Add" => scalar && matches!(input, "A" | "B"),
        "Noise" => {
            scalar
                && matches!(
                    input,
                    "Frequency" | "Amplitude" | "Phase" | "Clamp Low" | "Clamp High"
                )
        }
        "Color" => false,
        _ if known(to) => match input {
            "Bg Color" | "Fg Color" => color,
            "Bump" => bump,
            "Opacity" | "Blending" | "BumpAmp" | "Contrast" | "Frequencies" | "U Tiles"
            | "V Tiles" | "U Offset" | "V Offset" | "Function" | "Small Scale" | "Thickness"
            | "Edge Width" | "Distortion" | "Noise Scale" | "Vein Spacing" | "Turbulence"
            | "Ring Spacing" | "Ring Sharpness" | "Mortar Width" | "Mortar Sharp"
            | "Mortar Shift" => scalar,
            _ => false,
        },
        _ => false,
    }
}

// Visit dependencies first without recursing through untrusted scene data.
// A cycle and its consumers stay out of the result. Independent branches
// are still usable for preview, but export requires a complete ordering.
pub(super) fn order<'a>(map: &'a BTreeMap<String, Node<'_>>, links: &'a [Wire]) -> Vec<&'a str> {
    let mut incoming: BTreeMap<_, usize> = map.keys().map(|n| (n, 0)).collect();
    let mut outgoing = BTreeMap::new();
    for w in links {
        if !map.contains_key(&w.from) || !map.contains_key(&w.to) {
            continue;
        }
        *incoming.entry(&w.to).or_default() += 1;
        outgoing.entry(&w.from).or_insert_with(Vec::new).push(&w.to);
    }
    let mut ready: BTreeSet<_> = incoming
        .iter()
        .filter_map(|(n, k)| (*k == 0).then_some(*n))
        .collect();
    let mut order = Vec::with_capacity(map.len());
    while let Some(n) = ready.pop_first() {
        order.push(n.as_str());
        for dest in outgoing.remove(n).unwrap_or_default() {
            if let Some(k) = incoming.get_mut(dest) {
                *k -= 1;
                if *k == 0 {
                    ready.insert(dest);
                }
            }
        }
    }
    order
}
