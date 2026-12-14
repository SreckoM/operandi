//! The transform tools' parity batch 4 rows (spec transform-parity-2026-12-03
//! TX-01..TX-06), added to the live panel around the tool's own rows:
//!
//! - the Transform tool's Translate / Rotate / Scale switches, which grey
//!   the X/Y/Z rows of a part that is off (TX-03, UIC-117);
//! - Slip UVs on every tool built on the shared transform (TX-01), and on
//!   Smooth (leftovers-parity LO-06);
//! - the rows stored for the hands-on pass, greyed with why (TX-02, TX-05,
//!   TX-06), and Radial Align's handle positions (TX-07).
use crate::live_fields::LiveP;
use crate::tool_form::{self as tf, Item, ToolForm};
use crate::*;
use operandi_core::editor::transform_options::{
    Haul, MorphMode, NormalMaps, TURN_ON_ROTATE, TURN_ON_SCALE, TURN_ON_TRANSLATE, slips_uvs,
};

/// Why a hands-on row is greyed.
const NOT_MEASURED: &str = "Not measured yet: waits for the hands-on pass";
/// Why an item-only row is greyed in a component mode (TX-05).
const ITEMS_ONLY: &str = "Only applies to items";

/// The Transform tool's three switches, in panel order, with the key prefix
/// of the X/Y/Z rows each one guards.
const PARTS: [(&str, &str, &str); 3] = [
    ("transform_translate", "Translate", "delta"),
    ("transform_rotate", "Rotate", "rotation_delta"),
    ("transform_scale", "Scale", "scale_delta"),
];

impl Operandi {
    /// Puts the batch 4 rows into the live panel `f`, whose tool rows are
    /// already in place after its title.
    pub(crate) fn transform_option_rows(
        &self,
        tool: Tool,
        p: &Parameters,
        f: &mut ToolForm<LiveP>,
    ) {
        let item_mode = self.editor.scene.selection.mode == Mode::Item;
        let in_uv_view = p.uv.is_some();
        if tool == Tool::Transform && !in_uv_view {
            grey_switched_off_rows(p, f);
            let mut switches = ToolForm::new();
            switch_rows(&mut switches);
            // Right under the title, above the rows they guard.
            let at = f.items.len().min(1);
            f.items.splice(at..at, switches.items);
            item_option_rows(item_mode, f);
        }
        if slips_uvs(tool) && !item_mode && !in_uv_view {
            f.field(
                tf::check(
                    "slip_uvs",
                    "Slip UVs",
                    |p: &LiveP| p.params.slip_uvs,
                    |p, on| p.params.slip_uvs = on,
                )
                .tip("Moved points take the UVs of the surface where they land, so the texture stays put"),
            );
            // Smooth has Slip UVs but no Morph row (LO-06).
            if tool != Tool::Smooth {
                morph_row(f);
            }
        }
        match tool {
            Tool::Jitter => {
                f.field(
                    tf::check(
                        "jitter_lock_stacked",
                        "Lock Stacked",
                        |p: &LiveP| p.params.hands_on.jitter_lock_stacked,
                        |p, on| p.params.hands_on.jitter_lock_stacked = on,
                    )
                    .tip("Points stacked at one spot get the same offset, so they stay together")
                    .enabled_if(false, NOT_MEASURED),
                );
            }
            Tool::Quantize => {
                for (axis, name) in [(0, "U"), (1, "V")] {
                    f.field(
                        tf::number(
                            &format!("quantize_step_uv{axis}"),
                            &format!("Step {name}"),
                            form::Unit::Scalar,
                            move |p: &LiveP| p.params.hands_on.quantize_step_uv[axis],
                            move |p, v| {
                                p.params.hands_on.quantize_step_uv[axis] = v;
                                Ok(())
                            },
                        )
                        .tip("The UV editor's step, as Step X/Y/Z are in 3D")
                        .enabled_if(false, NOT_MEASURED),
                    );
                }
            }
            Tool::RadialAlign => radial_handle_rows(f, p.hands_on.radial_center.is_some()),
            _ => {}
        }
    }
}

/// Radial Align's Center and Radial Handle X/Y/Z (TX-07): where its
/// on-screen handles sit. Typing them didn't change the reference's
/// result. Center fills in when a click in the view places the handles
/// (PF-11a) and then moves the centre gizmo; Radial Handle stays stored
/// only (the edge point follows Radius and Start Angle).
fn radial_handle_rows(f: &mut ToolForm<LiveP>, placed: bool) {
    let center = tf::vector(
        "radial_center",
        "Center",
        form::Unit::Distance,
        |p: &LiveP| p.params.hands_on.radial_center.unwrap_or_default(),
        |p, a, v| {
            p.params.hands_on.radial_center.get_or_insert_default()[a] = v;
            Ok(())
        },
    );
    for field in center {
        f.field(
            field
                .tip("Where the centre handle sits; it doesn't change the result")
                .enabled_if(placed, "Click in the view to place the handles"),
        );
    }
    let handle = tf::vector(
        "radial_handle",
        "Radial Handle",
        form::Unit::Distance,
        |p: &LiveP| p.params.hands_on.radial_handle,
        |p, a, v| {
            p.params.hands_on.radial_handle[a] = v;
            Ok(())
        },
    );
    for field in handle {
        f.field(
            field
                .tip("Where the on-screen handle sits; it doesn't change the result")
                .enabled_if(false, NOT_MEASURED),
        );
    }
}

/// Translate, Rotate and Scale (TX-03). Turning one off puts its values
/// back to "no change", since a part that's off adds nothing.
fn switch_rows(f: &mut ToolForm<LiveP>) {
    for (key, label, _) in PARTS {
        f.field(
            tf::check(
                key,
                label,
                move |p: &LiveP| part(&p.params, label),
                move |p, on| set_part(&mut p.params, label, on),
            )
            .tip(format!(
                "Off: the {label} values are greyed and change nothing"
            )),
        );
    }
}

fn part(p: &Parameters, label: &str) -> bool {
    let parts = p.transform_parts;
    match label {
        "Translate" => parts.translate,
        "Rotate" => parts.rotate,
        _ => parts.scale,
    }
}

fn set_part(p: &mut Parameters, label: &str, on: bool) {
    match label {
        "Translate" => {
            p.transform_parts.translate = on;
            if !on {
                p.delta = DVec3::ZERO;
            }
        }
        "Rotate" => {
            p.transform_parts.rotate = on;
            if !on {
                p.rotation_delta = DVec3::ZERO;
            }
        }
        _ => {
            p.transform_parts.scale = on;
            if !on {
                p.scale_delta = DVec3::ONE;
            }
        }
    }
}

/// Greys the X/Y/Z rows of every switched-off part, with its reason
/// (TX-03, UIC-117).
fn grey_switched_off_rows(p: &Parameters, f: &mut ToolForm<LiveP>) {
    for item in &mut f.items {
        let Item::Field(field) = item else {
            continue;
        };
        for ((_, label, prefix), why) in
            PARTS
                .iter()
                .zip([TURN_ON_TRANSLATE, TURN_ON_ROTATE, TURN_ON_SCALE])
        {
            let guarded = field
                .row
                .key
                .strip_prefix(prefix)
                .is_some_and(|rest| matches!(rest, "0" | "1" | "2"));
            if guarded && !part(p, label) {
                field.disabled_tip = Some(why.to_string());
            }
        }
    }
}

/// Morph (TX-02), stored and greyed until it's measured.
fn morph_row(f: &mut ToolForm<LiveP>) {
    f.field(
        tf::choice(
            "transform_morph",
            "Morph",
            &[
                (MorphMode::None, "None"),
                (MorphMode::Transform, "Transform"),
                (MorphMode::Keep, "Keep"),
            ],
            |p: &LiveP| p.params.hands_on.morph,
            |p, m| p.params.hands_on.morph = m,
        )
        .tip("What the tool does to the selected morph map")
        .enabled_if(false, NOT_MEASURED),
    );
}

/// The Transform tool's item and handle options (TX-05) and Haul (TX-03):
/// stored with the reference's defaults and greyed. The item-only ones say
/// so in a component mode.
fn item_option_rows(item_mode: bool, f: &mut ToolForm<LiveP>) {
    let item_why = if item_mode { NOT_MEASURED } else { ITEMS_ONLY };
    type Flag = (fn(&LiveP) -> bool, fn(&mut LiveP, bool));
    let flags: [(&str, &str, &str, &str, Flag); 3] = [
        (
            "transform_pivot",
            "Pivot",
            "Rotate and scale about the item's pivot",
            item_why,
            (
                |p| p.params.hands_on.pivot,
                |p, on| p.params.hands_on.pivot = on,
            ),
        ),
        (
            "transform_position_only",
            "Position Only",
            "Change only the item's position",
            item_why,
            (
                |p| p.params.hands_on.position_only,
                |p, on| p.params.hands_on.position_only = on,
            ),
        ),
        (
            "transform_compensation",
            "Compensation",
            "Children keep their place in the world while the parent moves",
            item_why,
            (
                |p| p.params.hands_on.compensation,
                |p, on| p.params.hands_on.compensation = on,
            ),
        ),
    ];
    f.separator();
    for (key, label, tip, why, (get, set)) in flags {
        f.field(
            tf::check(key, label, get, set)
                .tip(tip)
                .enabled_if(false, why),
        );
    }
    f.field(
        tf::check(
            "transform_absolute_handle",
            "Absolute Handle",
            |p: &LiveP| p.params.hands_on.absolute_handle,
            |p, on| p.params.hands_on.absolute_handle = on,
        )
        .tip("Size the scale handle in absolute units")
        .enabled_if(false, NOT_MEASURED),
    );
    for field in tf::vector(
        "transform_absolute_size",
        "Absolute Size",
        form::Unit::Distance,
        |p: &LiveP| p.params.hands_on.absolute_size,
        |p, a, v| {
            p.params.hands_on.absolute_size[a] = v;
            Ok(())
        },
    ) {
        f.field(field.enabled_if(false, NOT_MEASURED));
    }
    f.field(
        tf::choice(
            "transform_haul",
            "Haul",
            &[
                (Haul::Translate, "Translate"),
                (Haul::Rotate, "Rotate"),
                (Haul::Scale, "Scale"),
                (Haul::UniformScale, "Uniform Scale"),
            ],
            |p: &LiveP| p.params.hands_on.haul,
            |p, h| p.params.hands_on.haul = h,
        )
        .tip("What a plain drag off the handles does")
        .enabled_if(false, NOT_MEASURED),
    )
    .field(
        tf::choice(
            "transform_normal_maps",
            "Transform Normal Maps",
            &[
                (NormalMaps::None, "None"),
                (NormalMaps::Edit, "Edit"),
                (NormalMaps::Update, "Update"),
            ],
            |p: &LiveP| p.params.hands_on.normal_maps,
            |p, n| p.params.hands_on.normal_maps = n,
        )
        .tip("What the tool does to the mesh's normal maps")
        .enabled_if(false, NOT_MEASURED),
    );
}
