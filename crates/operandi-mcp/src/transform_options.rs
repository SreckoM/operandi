//! `tool_run`'s `transform_options` parameter: the transform tools' parity
//! batch 4 rows (spec transform-parity-2026-12-03 TX-01..TX-07), so a
//! script reaches what the Tool Properties panel shows.
//!
//! - Measured: the Transform tool's Translate / Rotate / Scale switches
//!   (TX-03; a value in a part that's off is refused when the tool runs),
//!   Negative Scale (TX-04) and Slip UVs (TX-01).
//! - Stored only, as the panel stores them greyed until the hands-on pass:
//!   Morph, the item and handle options, Haul, Transform Normal Maps,
//!   Jitter Lock Stacked, Quantize Step U/V and Radial Align's Center and
//!   Radial Handle (TX-02, TX-05..TX-07). They don't change a result.
//!
//! An option the tool doesn't have is refused, as an unknown parameter is.
use glam::DVec2;
use operandi_core::command_exec::{boolean, num, vec3};
use operandi_core::editor::transform_options::{Haul, MorphMode, NormalMaps, slips_uvs};
use operandi_core::{Parameters, Result, Tool};
use serde_json::{Value, json};

/// The JSON schema of `transform_options`.
pub fn schema() -> Value {
    let vec3 = json!({"type": "array", "items": {"type": "number"}, "minItems": 3, "maxItems": 3});
    json!({"type": "object", "description": "The transform tools' own options, over their Reset values. Transform only: translate, rotate and scale (the part switches, default all on; a delta, rotation_delta or scale_delta in a part that's off is refused), and the stored item/handle options pivot, position_only, compensation, absolute_handle, absolute_size [x, y, z] m, haul (translate, rotate, scale, uniformScale) and normal_maps (none, edit, update). Scale and Transform: negative_scale (default false: a negative factor stops at 0; true mirrors). Transform, Move, Rotate, Scale, Element Move, Bend, Jitter, Quantize and Smooth: slip_uvs (moved points take the UVs of the surface where they land); all but Smooth also morph (none, transform, keep; stored). Jitter: lock_stacked (stored). Quantize: step_uv [u, v] (stored). xfrm.radialAlign: center and radial_handle [x, y, z] m (stored: they place its on-screen handles). Stored options don't change the result yet.", "additionalProperties": false, "properties": {
        "translate": {"type": "boolean"}, "rotate": {"type": "boolean"}, "scale": {"type": "boolean"},
        "negative_scale": {"type": "boolean"}, "slip_uvs": {"type": "boolean"},
        "morph": {"enum": ["none", "transform", "keep"]},
        "pivot": {"type": "boolean"}, "position_only": {"type": "boolean"}, "compensation": {"type": "boolean"},
        "absolute_handle": {"type": "boolean"}, "absolute_size": vec3,
        "haul": {"enum": ["translate", "rotate", "scale", "uniformScale"]},
        "normal_maps": {"enum": ["none", "edit", "update"]},
        "lock_stacked": {"type": "boolean"},
        "step_uv": {"type": "array", "items": {"type": "number"}, "minItems": 2, "maxItems": 2},
        "center": vec3, "radial_handle": vec3
    }})
}

/// Which tools take `key`.
fn takes(tool: Tool, key: &str) -> bool {
    match key {
        "translate" | "rotate" | "scale" | "pivot" | "position_only" | "compensation"
        | "absolute_handle" | "absolute_size" | "haul" | "normal_maps" => tool == Tool::Transform,
        "negative_scale" => matches!(tool, Tool::Scale | Tool::Transform),
        "slip_uvs" => slips_uvs(tool),
        // Smooth has Slip UVs but no Morph (LO-06).
        "morph" => slips_uvs(tool) && tool != Tool::Smooth,
        "lock_stacked" => tool == Tool::Jitter,
        "step_uv" => tool == Tool::Quantize,
        "center" | "radial_handle" => tool == Tool::RadialAlign,
        _ => false,
    }
}

/// Puts `given` (the `transform_options` object) onto the tool's values.
pub fn apply(tool: Tool, p: &mut Parameters, given: &Value) -> Result<()> {
    let options = given.as_object().ok_or("transform_options is an object")?;
    for (key, value) in options {
        if !takes(tool, key) {
            return Err(format!("{} has no transform option {key}", tool.label()));
        }
        apply_one(p, key, value)?;
    }
    Ok(())
}

fn apply_one(p: &mut Parameters, key: &str, value: &Value) -> Result<()> {
    let o = &mut p.hands_on;
    match key {
        "translate" => p.transform_parts.translate = boolean(value)?,
        "rotate" => p.transform_parts.rotate = boolean(value)?,
        "scale" => p.transform_parts.scale = boolean(value)?,
        "negative_scale" => p.negative_scale = boolean(value)?,
        "slip_uvs" => p.slip_uvs = boolean(value)?,
        "morph" => o.morph = pick(value, key, MORPHS)?,
        "pivot" => o.pivot = boolean(value)?,
        "position_only" => o.position_only = boolean(value)?,
        "compensation" => o.compensation = boolean(value)?,
        "absolute_handle" => o.absolute_handle = boolean(value)?,
        "absolute_size" => o.absolute_size = vec3(value)?,
        "haul" => o.haul = pick(value, key, HAULS)?,
        "normal_maps" => o.normal_maps = pick(value, key, NORMAL_MAPS)?,
        "lock_stacked" => o.jitter_lock_stacked = boolean(value)?,
        "step_uv" => o.quantize_step_uv = vec2(value)?,
        "center" => o.radial_center = Some(vec3(value)?),
        "radial_handle" => o.radial_handle = vec3(value)?,
        _ => return Err(format!("Unknown transform option {key}")),
    }
    Ok(())
}

const MORPHS: &[(&str, MorphMode)] = &[
    ("none", MorphMode::None),
    ("transform", MorphMode::Transform),
    ("keep", MorphMode::Keep),
];
const HAULS: &[(&str, Haul)] = &[
    ("translate", Haul::Translate),
    ("rotate", Haul::Rotate),
    ("scale", Haul::Scale),
    ("uniformScale", Haul::UniformScale),
];
const NORMAL_MAPS: &[(&str, NormalMaps)] = &[
    ("none", NormalMaps::None),
    ("edit", NormalMaps::Edit),
    ("update", NormalMaps::Update),
];

/// The choice named by `value`, case ignored.
fn pick<T: Copy>(value: &Value, key: &str, choices: &[(&str, T)]) -> Result<T> {
    let name = value
        .as_str()
        .ok_or(format!("transform_options.{key} is a name"))?;
    choices
        .iter()
        .find(|(n, _)| n.eq_ignore_ascii_case(name))
        .map(|&(_, c)| c)
        .ok_or_else(|| {
            let names: Vec<&str> = choices.iter().map(|(n, _)| *n).collect();
            format!("transform_options.{key} is one of {}", names.join(", "))
        })
}

fn vec2(value: &Value) -> Result<DVec2> {
    let a = value
        .as_array()
        .filter(|a| a.len() == 2)
        .ok_or("step_uv is [u, v]")?;
    Ok(DVec2::new(num(&a[0])?, num(&a[1])?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::DVec3;

    #[test]
    fn options_land_on_the_tool_values() {
        let mut p = Parameters::default();
        let given = json!({"translate": false, "negative_scale": true, "slip_uvs": true,
            "haul": "UniformScale", "absolute_size": [2, 3, 4]});
        apply(Tool::Transform, &mut p, &given).unwrap();
        assert!(!p.transform_parts.translate && p.transform_parts.rotate);
        assert!(p.negative_scale && p.slip_uvs);
        assert_eq!(p.hands_on.haul, Haul::UniformScale);
        assert_eq!(p.hands_on.absolute_size, DVec3::new(2., 3., 4.));
    }

    #[test]
    fn options_a_tool_lacks_are_refused() {
        let mut p = Parameters::default();
        for (tool, given) in [
            (Tool::Move, json!({"translate": false})),
            (Tool::Move, json!({"negative_scale": true})),
            (Tool::Smooth, json!({"morph": "keep"})),
            (Tool::Transform, json!({"center": [0, 0, 0]})),
            (Tool::Extrude, json!({"slip_uvs": true})),
        ] {
            assert!(apply(tool, &mut p, &given).is_err(), "{tool:?} {given}");
        }
        assert!(apply(Tool::Transform, &mut p, &json!({"haul": "sideways"})).is_err());
    }

    #[test]
    fn stored_rows_of_jitter_quantize_and_radial_align() {
        let mut p = Parameters::default();
        apply(
            Tool::Jitter,
            &mut p,
            &json!({"lock_stacked": true, "morph": "keep"}),
        )
        .unwrap();
        apply(Tool::Quantize, &mut p, &json!({"step_uv": [0.25, 0.5]})).unwrap();
        apply(
            Tool::RadialAlign,
            &mut p,
            &json!({"center": [1, 2, 3], "radial_handle": [0, 1, 0]}),
        )
        .unwrap();
        let o = p.hands_on;
        assert!(o.jitter_lock_stacked);
        assert_eq!(o.morph, MorphMode::Keep);
        assert_eq!(o.quantize_step_uv, DVec2::new(0.25, 0.5));
        assert_eq!(o.radial_center, Some(DVec3::new(1., 2., 3.)));
        assert_eq!(o.radial_handle, DVec3::Y);
    }
}
