//! Auto Rig panel controllers, ACS3 port phase 2 step 5: each Leg, Arm,
//! Spine, Neck and finger of the ACS3 Biped has a Panel controller whose
//! user channels set how that part behaves: IK/FK blend, IK stretching,
//! soft IK, twist spreading, spine stretch, and whether the part's own
//! controllers show.
//!
//! Adapted from Auto Character System 3 by Lukasz Pazera
//! (github.com/lukpazera/AutoCharacterSystem at 6805cdf6), Copyright (c)
//! 2024 Lukasz Pazera, MIT licence: LICENSES/MIT-AutoCharacterSystem.txt
//! (also in NOTICE). From the Biped preset (`Presets/Rigs/Biped.lxp`):
//!
//! - The `*_Panel (Ctrl)` items, their names, shapes and the user channels
//!   they carry (`rsctControlledChannels user`), with ACS3's names and
//!   defaults: Leg `IKFKBlend`, `IKStretching` 0, `SoftIK` 0.01 and the
//!   Thigh and Shin twist channels; Arm `IKFKBlend`, `IKStretching` 0 and
//!   the Arm and Forearm twist channels; Spine `StretchAmount` 0; Neck and
//!   fingers `IndControllersVisible` 1.
//! - Where they go: `IKFKBlend` to the IK blend (`IKBlendingOutputAmount`),
//!   `IKStretching` to the planar IK solver's `scale` (its stretch),
//!   `SoftIK` to its `soft`; the twist channels to the twist set-ups
//!   (acs3_twist.rs); `StretchAmount` lets the spine's outputs leave their
//!   rest lengths and reach the deformed spine.
//!
//! How it is built here: links and expressions (acs3_links.rs) into the
//! two-bone IK piece, the hand or foot controller's Rotation constraint,
//! the Twist Constraints and the spine outputs' Position constraints.
//!
//! PROVISIONAL (ACSF-Q13 in docs/SPECIFICATION_QUESTIONS.md): panel places
//! and sizes are ours; the arms start at IKFKBlend 0 (FK) as the preset's
//! switchers have them; Isolate Orientation, Auto Stepped Blending, the
//! Base, Head, Shoulder and Eyes panels and the head's targeting channels
//! aren't made yet.
use crate::Result;
use crate::acs3_controllers::{Look, Shape, set_world};
use crate::character_rig::{CharacterRig, Part, Side, add_locator};
use crate::locator::LocatorKind;
use crate::rig::Piece;
use crate::rigging::acs3_isolate as isolate;
use crate::rigging::acs3_links::{self as links, Channel};
use crate::scene::Scene;
use crate::{acs3_ik, ik};
use glam::{DMat4, DVec3};

const MODULE: &str = "panel";

/// The fingers with a panel.
pub const FINGERS: [&str; 5] = ["thumb", "index", "middle", "ring", "pinky"];

/// IK/FK blend: 1 IK, 0 FK.
pub const IKFK: &str = "IKFKBlend";
/// IK stretching amount.
pub const IK_STRETCH: &str = "IKStretching";
/// Soft IK (the leg's).
pub const SOFT_IK: &str = "SoftIK";
/// The spine's stretch amount.
pub const SPINE_STRETCH: &str = "StretchAmount";
/// Whether a neck's or finger's own controllers show.
pub const SHOW_CONTROLLERS: &str = "IndControllersVisible";
/// How far a limb's IK/FK blend steps (1: IK only at 100%, as ACS3 starts).
pub const AUTO_STEPPED: &str = "AutoSteppedBlending";
/// The Base panel's Cycle Mode drives the root-motion counter transform.
pub const CYCLE_MODE: &str = "CycleMode";

/// Whether `role` is a panel controller.
pub fn is_role(role: &str) -> bool {
    role.rsplit('.').next() == Some("panel")
}

const fn ring(r: f64) -> Look {
    Look {
        shape: Shape::Circle,
        size: DVec3::new(r, r, r),
        offset: DVec3::ZERO,
    }
}

/// How a panel is drawn (ACS3's shapes; sizes ours).
pub fn look(role: &str) -> Option<Look> {
    if !is_role(role) {
        return None;
    }
    Some(match role.split('.').next().unwrap_or("") {
        "arm" => Look {
            shape: Shape::Box,
            size: DVec3::splat(0.035),
            offset: DVec3::ZERO,
        },
        "leg" => ring(0.0125),
        "head" | "eyes" => ring(0.0125),
        "shoulder" => ring(0.01),
        "base" => ring(0.02),
        "spine" => ring(0.014),
        "neck" => ring(0.0125),
        _ => ring(0.008),
    })
}

/// The panel's role for `module` on `side`.
pub fn role(module: &str, side: Side) -> String {
    format!("{module}.{}.panel", side.token())
}

fn name(module: &str, side: Side) -> String {
    if module == "eyes" {
        return "EyesController_Panel (Ctrl)".into();
    }
    let side = match side {
        Side::Left => "Left.",
        Side::Right => "Right.",
        Side::Centre => "",
    };
    let mut title = module.to_string();
    if let Some(f) = title.get_mut(0..1) {
        f.make_ascii_uppercase();
    }
    format!("{side}{title}_Panel (Ctrl)")
}

/// The user channels of `module`'s panel.
pub fn channels(module: &str) -> Vec<Channel> {
    let mut out = Vec::new();
    match module {
        "leg" | "arm" => {
            out.push(links::percent(
                IKFK,
                "IK/FK Blend",
                acs3_ik::default_blend(module),
            ));
            out.push(links::percent(AUTO_STEPPED, "Auto Stepped Blending", 1.));
            out.push(links::percent(IK_STRETCH, "IK Stretching", 0.));
            out.push(isolate::channel());
            out.push(links::percent(SOFT_IK, "Soft IK", 0.));
            out.extend(crate::rigging::acs3_twist::channels(module));
        }
        "spine" => {
            out.push(links::percent(SPINE_STRETCH, "Stretch Amount", 0.));
            out.push(isolate::channel());
        }
        "head" | "eyes" => {
            // ACS3's Advanced Joint panel (acs3_aim.rs).
            use crate::rigging::acs3_aim as aim;
            out.push(links::percent(aim::TARGETING, "Targeting", 0.));
            out.push(links::percent(aim::STEPPED, "Stepped Blending", 0.));
            out.push(links::percent(aim::PIN, "Pin To Target", 0.));
            out.push(links::percent(aim::TARGET_STRETCH, "Stretch Amount", 0.));
            out.push(isolate::channel());
        }
        "shoulder" => {
            // ACS3's Aim At Joint panel, plus Targeting (ours, ACSF-Q51).
            use crate::rigging::acs3_aim as aim;
            out.push(links::percent(aim::TARGETING, "Targeting", 0.));
            out.push(links::percent(aim::PIN, "Pin To Target", 0.));
            out.push(links::percent(aim::AUTO_STRETCH, "Auto Stretch Amount", 0.));
        }
        "base" => out.push(links::boolean(CYCLE_MODE, "Cycle Mode", false)),
        "retargeting" => out.extend(crate::rigging::acs3_retarget_skeleton::panel_channels()),
        _ => {
            out.push(isolate::channel());
            out.push(links::boolean(SHOW_CONTROLLERS, "Show Controllers", true));
        }
    }
    out
}

/// The panel item of `module` on `side`, if the rig has one.
pub fn panel(rig: &CharacterRig, module: &str, side: Side) -> Option<u64> {
    rig.controller(&role(module, side))
}

/// Makes or moves panel `role`.
pub(crate) fn place(
    scene: &mut Scene,
    rig: &CharacterRig,
    role: &str,
    name: &str,
    parent: u64,
    m: DMat4,
) -> Result<u64> {
    let id = match rig.controller(role).filter(|id| scene.item(*id).is_some()) {
        Some(id) => {
            if scene.item(id).and_then(|i| i.parent) != Some(parent) {
                scene.set_parent(id, Some(parent), true)?;
            }
            id
        }
        None => add_locator(
            scene,
            LocatorKind::Controller,
            name,
            Some(parent),
            m.w_axis.truncate(),
        )?,
    };
    set_world(scene, id, m)?;
    if let Some(item) = scene.item_mut(id)
        && item.name != name
    {
        item.name = name.to_string();
    }
    Ok(id)
}

/// The two-bone IK piece on a limb's root controller.
fn ik_piece(scene: &Scene, root_ctrl: u64) -> Option<u64> {
    scene
        .animation
        .rig
        .pieces
        .iter()
        .find(|p| p.item == root_ctrl && p.kind == ik::TWO_BONE)
        .map(|p| p.id)
}

/// The Rotation constraints making `items` take their IK goal's turn.
fn turn_pieces(scene: &Scene, items: &[u64]) -> Vec<u64> {
    scene
        .animation
        .rig
        .pieces
        .iter()
        .filter(|p| {
            items.contains(&p.item) && p.kind == "rotation" && !p.names.contains_key("acs3")
        })
        .map(|p| p.id)
        .collect()
}

/// Makes (or, rebuilding, moves) the panels of an ACS3 rig whose IK is
/// built, keeps their channels' values and keys, and wires them again.
pub fn build(scene: &mut Scene, root: u64) -> Result<()> {
    let rig = scene.character_rig(root).ok_or("No such rig")?.clone();
    let tag = links::tag(MODULE, root);
    links::clear(scene, &tag);
    let Ok(root_world) = scene.world_matrix(root) else {
        return Ok(());
    };
    let size = rig.reference_size;
    let (_, rq, _) = root_world.to_scale_rotation_translation();
    let (right, up, forward) = (rq * DVec3::X, rq * DVec3::Y, rq * DVec3::Z);
    let at = |s: &Scene, id: u64| {
        s.world_matrix(id)
            .unwrap_or(DMat4::IDENTITY)
            .w_axis
            .truncate()
    };
    let square = |p: DVec3| DMat4::from_rotation_translation(rq, p);
    let mut made: Vec<Part> = Vec::new();
    let mut add =
        |scene: &mut Scene, module: &str, side: Side, parent: u64, p: DVec3| -> Result<u64> {
            let r = role(module, side);
            let id = place(scene, &rig, &r, &name(module, side), parent, square(p))?;
            let fresh: Vec<Channel> = channels(module)
                .into_iter()
                .filter(|c| links::value(scene, id, c.name).is_none())
                .collect();
            for c in channels(module) {
                links::ensure_channel(scene, id, c);
            }
            // A rig built before its panels keeps the IK amount and stretch
            // its pieces had.
            if let Some(piece) = rig
                .controller(&format!("{module}.{}.{}", side.token(), chain(module)[0]))
                .and_then(|c| ik_piece(scene, c))
                .and_then(|p| scene.animation.rig.piece(p).cloned())
            {
                for (channel, from) in [(IKFK, "blend"), (IK_STRETCH, "stretch")] {
                    if fresh.iter().any(|c| c.name == channel) {
                        let v = piece.num(from);
                        if let Some(u) = scene.animation.rig.user_channel_mut(id, channel) {
                            u.set(channel, v)?;
                        }
                    }
                }
            }
            made.push(Part { role: r, item: id });
            Ok(id)
        };

    // ---- limbs
    for side in [Side::Left, Side::Right] {
        let out = if side == Side::Left { right } else { -right };
        for module in ["leg", "arm"] {
            let [a, _, e] = chain(module);
            let c = |p: &str| rig.controller(&format!("{module}.{}.{p}", side.token()));
            let j = |p: &str| rig.joint(&format!("{module}.{}.{p}", side.token()));
            let (Some(root_c), Some(end_c), Some(root_j)) = (c(a), c(e), j(a)) else {
                continue;
            };
            let p = if module == "leg" {
                at(scene, root_j) + out * (0.09 * size)
            } else {
                at(scene, root_j) + up * (0.07 * size)
            };
            let panel = add(scene, module, side, root_c, p)?;
            if let Some(ik) = ik_piece(scene, root_c) {
                stepped_blend(scene, &tag, panel, (ik, "blend"))?;
                links::link(scene, &tag, (panel, IK_STRETCH), (ik, "stretch"))?;
                links::link(scene, &tag, (panel, SOFT_IK), (ik, "soft"))?;
                let mut ends = vec![end_c];
                if let Some(t) = c("footToes") {
                    ends.push(t);
                }
                for r in turn_pieces(scene, &ends) {
                    stepped_blend(scene, &tag, panel, (r, "influence"))?;
                }
            }
            crate::rigging::acs3_twist::build(scene, &rig, module, side, panel, &tag)?;
        }
        // ---- fingers: a panel above each finger's first segment.
        for finger in FINGERS {
            let (Some(hand), Some(seg)) = (
                rig.controller(&format!("arm.{}.hand", side.token())),
                rig.joint(&format!("{finger}.{}.seg1", side.token())),
            ) else {
                continue;
            };
            add(
                scene,
                finger,
                side,
                hand,
                at(scene, seg) + up * (0.03 * size),
            )?;
        }
    }

    // ---- the spine: behind the chest, on Upper.
    let c = Side::Centre;
    if let (Some(upper), Some(chest)) = (
        rig.controller(crate::acs3_controllers::UPPER),
        rig.joint("spine.C.chest"),
    ) {
        let panel = add(
            scene,
            "spine",
            c,
            upper,
            at(scene, chest) - forward * (0.15 * size),
        )?;
        spine_stretch(scene, &rig, panel, &tag)?;
    }
    // ---- the neck: behind its first segment.
    if let (Some(seg), Some(seg_j)) = (rig.controller("neck.C.seg1"), rig.joint("neck.C.seg1")) {
        let p = at(scene, seg_j) - forward * (0.08 * size);
        add(scene, "neck", c, seg, p)?;
    }

    // ---- the head (behind it) and the Base (on the ground, to the
    // character's right of the Root).
    if let (Some(hc), Some(hj)) = (rig.controller("head.C.base"), rig.joint("head.C.base")) {
        let p = at(scene, hj) - forward * (0.12 * size);
        add(scene, "head", c, hc, p)?;
    }
    let base = rig.controller(crate::rigging::acs3_base::ROLE);
    if let Some(main) = base.or_else(|| rig.controller("root.C.main")) {
        let p = at(scene, main) - right * (0.25 * size);
        add(scene, "base", c, main, p)?;
    }
    // ---- the Retarget Biped's Retargeting panel (on the Base, to the
    // character's left of the Root).
    let retargets = rig
        .module_instances()
        .iter()
        .any(|m| m.kind == crate::rigging::acs3_modules::BIPED_RETARGET);
    if let (true, Some(main)) = (retargets, base.or_else(|| rig.controller("root.C.main"))) {
        let p = at(scene, main) + right * (0.25 * size);
        add(scene, "retargeting", c, main, p)?;
    }
    // ---- the eyes (above them, on the head) and each shoulder (above it).
    if let (Some(hc), Some(ej)) = (rig.controller("head.C.base"), rig.joint("eyes.C.base")) {
        add(scene, "eyes", c, hc, at(scene, ej) + up * (0.05 * size))?;
    }
    for side in [Side::Left, Side::Right] {
        let r = |p: &str| format!("shoulder.{}.{p}", side.token());
        if let (Some(sc), Some(sj)) = (rig.controller(&r("base")), rig.joint(&r("base"))) {
            let p = at(scene, sj) + up * (0.05 * size);
            add(scene, "shoulder", side, sc, p)?;
        }
    }

    let c = scene.character_rig_mut(root).expect("checked");
    c.controllers.retain(|p| {
        !is_role(&p.role)
            || crate::rigging::acs3_eyelids::owns_panel(&p.role)
            || crate::rigging::acs3_muscle_joint::owns_panel(&rig, &p.role)
    });
    c.controllers.extend(made);
    let rig = c.clone();
    isolate::build(scene, root, &rig, &tag)
}

/// `to` takes a limb panel's IK/FK blend, stepped by Auto Stepped
/// Blending: ACS3's `IKBlendingOutputAmount` Linear Blend from the blend
/// (`inputA`) to its floor (`inputB`, `IKFKBlendOutput_mathFloor`).
fn stepped_blend(scene: &mut Scene, tag: &str, panel: u64, to: (u64, &str)) -> Result<u64> {
    links::expression(
        scene,
        tag,
        &[("b", panel, IKFK), ("s", panel, AUTO_STEPPED)],
        "b * (1 - s) + floor(b) * s",
        to,
    )
}

/// A limb's FK chain (root, middle, end controller pieces).
fn chain(module: &str) -> [&'static str; 3] {
    if module == "leg" {
        ["thigh", "shin", "foot"]
    } else {
        ["arm", "forearm", "hand"]
    }
}

/// The spine stretch: each spine output after the first (and the chest's)
/// is pulled from its rest place to the point it aims at by a Position
/// constraint whose Influence is the panel's Stretch Amount.
fn spine_stretch(scene: &mut Scene, rig: &CharacterRig, panel: u64, tag: &str) -> Result<()> {
    let helper = |key: &str| {
        rig.spine_rig
            .iter()
            .find(|p| p.role == format!("spine.C.{key}"))
            .map(|p| p.item)
    };
    let mut pairs: Vec<(u64, u64)> = Vec::new();
    for i in 2.. {
        let (Some(out), Some(aim)) = (
            helper(&format!("vertebra{i}Out")),
            helper(&format!("vertebra{i}Deform")),
        ) else {
            break;
        };
        pairs.push((out, aim));
    }
    if let (Some(out), Some(upper)) = (
        helper("chestOut"),
        rig.controller(crate::acs3_controllers::UPPER),
    ) {
        pairs.push((out, upper));
    }
    for (out, aim) in pairs {
        let id = links::new_id(scene)?;
        let mut p = Piece::new(id, "position", out, vec![aim]);
        p.set("influence", 0.)?;
        p.names.insert("acs3".into(), tag.into());
        // Before the output's aim, so it aims from where it now is.
        let pieces = &mut scene.animation.rig.pieces;
        let at = pieces
            .iter()
            .position(|q| q.item == out)
            .unwrap_or(pieces.len());
        pieces.insert(at, p);
        links::link(scene, tag, (panel, SPINE_STRETCH), (id, "influence"))?;
    }
    Ok(())
}

/// In the Animate context, whether controller `item` is hidden by its
/// neck's or finger's panel (Show Controllers off).
pub fn hides(scene: &Scene, rig: &CharacterRig, item: u64) -> bool {
    let Some(role) = rig
        .controllers
        .iter()
        .find(|p| p.item == item)
        .map(|p| p.role.as_str())
    else {
        return false;
    };
    let mut parts = role.split('.');
    let (Some(module), Some(side), Some(piece)) = (parts.next(), parts.next(), parts.next()) else {
        return false;
    };
    if !(module == "neck" || FINGERS.contains(&module)) || !piece.starts_with("seg") {
        return false;
    }
    let side = match side {
        "L" => Side::Left,
        "R" => Side::Right,
        _ => Side::Centre,
    };
    panel(rig, module, side)
        .and_then(|p| links::value(scene, p, SHOW_CONTROLLERS))
        .is_some_and(|v| v < 0.5)
}
