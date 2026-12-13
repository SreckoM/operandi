//! Auto Rig IK limbs and foot roll, ACS3 port phase 2 step 3: the ACS3
//! Biped's legs are IK, driven by a reverse foot (heel, toe tip and ball
//! pivots) and a knee pole; its arms have an IK hand and an elbow pole,
//! off until the IK/FK switch (the next step) turns them on.
//!
//! Adapted from Auto Character System 3 by Lukasz Pazera
//! (github.com/lukpazera/AutoCharacterSystem at 6805cdf6), Copyright (c)
//! 2024 Lukasz Pazera, MIT licence: LICENSES/MIT-AutoCharacterSystem.txt
//! (also in NOTICE). What comes from where, in the Biped preset
//! (`Presets/Rigs/Biped.lxp`, the Biped Leg and Arm modules):
//!
//! - The reverse foot: `RevHeel (Ctrl)` at the Heel guide, `RevFootTip
//!   (Ctrl)` under it at the Foot Tip Pivot guide, `RevFootBall (Ctrl)`
//!   under that at the ball (Foot Toes), and the IK goal (`IKFoot`) at the
//!   ankle under the ball; `RevFootToes (Ctrl)` lifts the toes from the
//!   toe tip, apart from the ball. Rolling on the heel, the tip or the ball
//!   moves the ankle goal, and the foot turns with it.
//! - The knee pole (`UpVector (Ctrl)`) out in front of the knee, and the
//!   arm's `PoleVector (Ctrl)` behind the elbow; `Hand_IK (Ctrl)` at the
//!   wrist. All hang from the rig's space (here the Root controller).
//! - The legs' IK on by default and the arms' off (the preset's
//!   `IKFKSwitcher` values).
//!
//! How it is built here: the two-bone IK solver (ik.rs) on each limb's FK
//! controller chain (thigh, shin, foot; arm, forearm, hand), aiming at the
//! goal with the pole as its bend plane; the foot (or hand) controller
//! takes the goal's turn by a Rotation constraint, and the toes theirs from
//! the toe controller. The joints already follow their controllers, so
//! they follow the IK. The IK pieces' Blend and the constraints' Influence
//! are the IK amount (1 IK, 0 FK).
//!
//! Step 5 (stretch and panels) adds the rest of ACS3's reverse foot: the
//! bank pivots (`RevFootBankInnerPivot` > `RevFootBankOuterPivot` >
//! `RevFootBallDriven` under `RevFootTip`), driven by `RevFootBall
//! (Ctrl)`'s turn as ACS3 drives them (its `rot.Z` split by `min` and
//! `max` into the two bank pivots, its forward `rot.X` into the ball pivot:
//! `cmMathBasic` min/max), so the ball controller rolls and banks the foot
//! without carrying it; `RevFootTwist (Ctrl)`, a ring at the ball under the
//! ball pivot, turns the foot about the vertical; and `KneeOrientation
//! (Ctrl)` at the knee, whose `rot.Z` is the IK solver's `orient`. IK
//! stretch and soft IK come from the Leg and Arm panels (acs3_panels.rs).
//!
//! PROVISIONAL (ACSF-Q10, ACSF-Q15 in docs/SPECIFICATION_QUESTIONS.md):
//! pole distances and shape sizes are ours; which bank pivot takes which
//! sign of the ball's turn is set so turning the outer edge up rolls on
//! the inner edge on both sides; the ball's backward roll (ACS3 sends it
//! to the toes) does nothing yet.
use crate::acs3_controllers::{Look, Shape, set_world};
use crate::character_rig::{CharacterRig, Part, Side, add_locator};
use crate::locator::LocatorKind;
use crate::rig::Piece;
use crate::rigging::acs3_links as links;
use crate::scene::Scene;
use crate::{Result, ik};
use glam::{DMat4, DQuat, DVec3};

fn role(module: &str, side: Side, piece: &str) -> String {
    format!("{module}.{}.{piece}", side.token())
}

/// The IK pieces of each role, in build order (parents first).
const LEG: [&str; 11] = [
    "ikHeel",
    "ikTip",
    "bankInner",
    "bankOuter",
    "ballDriven",
    "footTwist",
    "ikBall",
    "ikToes",
    "ikGoal",
    "kneeOrient",
    "pole",
];
const ARM: [&str; 2] = ["ikHand", "pole"];

/// Whether `role` is one of the IK controllers this module makes.
pub fn is_ik_role(role: &str) -> bool {
    let mut parts = role.split('.');
    let (module, _, piece) = (parts.next(), parts.next(), parts.next().unwrap_or(""));
    match module {
        Some("leg") => LEG.contains(&piece),
        Some("arm") => ARM.contains(&piece),
        _ => false,
    }
}

const fn cube(x: f64, y: f64, z: f64) -> Look {
    Look {
        shape: Shape::Box,
        size: DVec3::new(x, y, z),
        offset: DVec3::ZERO,
    }
}

const fn ball(r: f64) -> Look {
    Look {
        shape: Shape::Sphere,
        size: DVec3::new(r, r, r),
        offset: DVec3::ZERO,
    }
}

/// How an IK controller is drawn (None: the hidden ankle goal).
pub fn look(role: &str) -> Option<Look> {
    let piece = role.rsplit('.').next().unwrap_or("");
    let module = role.split('.').next().unwrap_or("");
    Some(match (module, piece) {
        ("leg", "ikHeel") => cube(0.065, 0.065, 0.065),
        ("leg", "ikTip") => cube(0.045, 0.013, 0.045),
        ("leg", "ikBall") => cube(0.06, 0.039, 0.039),
        ("leg", "ikToes") => cube(0.056, 0.02, 0.04),
        ("leg", "pole") | ("arm", "pole") => ball(0.015),
        ("leg", "footTwist") => Look {
            shape: Shape::Circle,
            size: DVec3::splat(0.039),
            offset: DVec3::ZERO,
        },
        ("leg", "kneeOrient") => Look {
            shape: Shape::Circle,
            size: DVec3::splat(0.05),
            offset: DVec3::ZERO,
        },
        ("arm", "ikHand") => cube(0.03, 0.03, 0.03),
        _ => return None,
    })
}

/// ACS3's Standard name for an IK controller or helper.
fn name(side: Side, module: &str, piece: &str) -> String {
    let side = match side {
        Side::Left => "Left.",
        Side::Right => "Right.",
        Side::Centre => "",
    };
    let (m, p, ctrl) = match (module, piece) {
        ("leg", "ikHeel") => ("Leg", "RevHeel", true),
        ("leg", "ikTip") => ("Leg", "RevFootTip", true),
        ("leg", "ikBall") => ("Leg", "RevFootBall", true),
        ("leg", "ikToes") => ("Leg", "RevFootToes", true),
        ("leg", "ikGoal") => ("Leg", "IKFoot", false),
        ("leg", "bankInner") => ("Leg", "RevFootBankInnerPivot", false),
        ("leg", "bankOuter") => ("Leg", "RevFootBankOuterPivot", false),
        ("leg", "ballDriven") => ("Leg", "RevFootBallDriven", false),
        ("leg", "footTwist") => ("Leg", "RevFootTwist", true),
        ("leg", "kneeOrient") => ("Leg", "KneeOrientation", true),
        ("leg", _) => ("Leg", "UpVector", true),
        ("arm", "ikHand") => ("Arm", "Hand_IK", true),
        _ => ("Arm", "PoleVector", true),
    };
    if ctrl {
        format!("{side}{m}_{p} (Ctrl)")
    } else {
        format!("{side}{m}_{p}")
    }
}

/// The IK amount a limb starts with: legs IK, arms FK (ACS3's preset).
pub fn default_blend(module: &str) -> f64 {
    if module == "leg" { 1. } else { 0. }
}

/// What every limb's IK build reads, and the IK controllers made so far.
struct IkBuild<'a> {
    rig: &'a CharacterRig,
    tag: String,
    /// The item the IK goals and poles hang from.
    space: u64,
    size: f64,
    root_q: DQuat,
    /// The rig's front (its root's +Z).
    forward: DVec3,
    made: Vec<Part>,
}

impl IkBuild<'_> {
    /// At `p`, square to the rig root.
    fn square(&self, p: DVec3) -> DMat4 {
        DMat4::from_rotation_translation(self.root_q, p)
    }
}

fn world(s: &Scene, id: u64) -> DMat4 {
    s.world_matrix(id).unwrap_or(DMat4::IDENTITY)
}

fn at(s: &Scene, id: u64) -> DVec3 {
    world(s, id).w_axis.truncate()
}

/// At `p`, turned like `m`.
fn turned_like(m: DMat4, p: DVec3) -> DMat4 {
    let (_, q, _) = m.to_scale_rotation_translation();
    DMat4::from_rotation_translation(q, p)
}

/// Makes (or, rebuilding, moves) the IK controllers and pieces of an
/// ACS3 rig whose FK controllers are built. Keeps ids, keys and each
/// limb's IK amount.
pub fn build(scene: &mut Scene, root: u64) -> Result<()> {
    let rig = scene.character_rig(root).ok_or("No such rig")?.clone();
    let tag = links::tag("ik", root);
    links::clear(scene, &tag);
    let Some(space) = rig.controller("root.C.main") else {
        return Ok(());
    };
    let (_, root_q, _) = scene.world_matrix(root)?.to_scale_rotation_translation();
    let mut b = IkBuild {
        rig: &rig,
        tag,
        space,
        size: rig.reference_size,
        root_q,
        forward: root_q * DVec3::Z,
        made: Vec::new(),
    };
    for side in [Side::Left, Side::Right] {
        build_leg(scene, &mut b, side)?;
        build_arm(scene, &mut b, side)?;
    }
    let made = b.made;
    let c = scene.character_rig_mut(root).expect("checked");
    c.controllers.retain(|p| !is_ik_role(&p.role));
    c.controllers.extend(made);
    Ok(())
}

/// The leg on `side`: reverse foot, knee pole and the two-bone IK.
fn build_leg(scene: &mut Scene, b: &mut IkBuild, side: Side) -> Result<()> {
    let rig = b.rig;
    let j = |piece: &str| rig.joint(&role("leg", side, piece));
    let g = |piece: &str| rig.guide(&role("leg", side, piece));
    let c = |piece: &str| rig.controller(&role("leg", side, piece));
    if let (
        Some(thigh_j),
        Some(shin_j),
        Some(foot_j),
        Some(toes_j),
        Some(heel_g),
        Some(tip_g),
        Some(inner_g),
        Some(outer_g),
        Some(thigh_c),
        Some(shin_c),
        Some(foot_c),
        Some(toes_c),
    ) = (
        j("thigh"),
        j("shin"),
        j("foot"),
        j("footToes"),
        g("heel"),
        g("footTipPivot"),
        g("bankInner"),
        g("bankOuter"),
        c("thigh"),
        c("shin"),
        c("foot"),
        c("footToes"),
    ) {
        let (knee, hip, ankle) = (at(scene, shin_j), at(scene, thigh_j), at(scene, foot_j));
        let pole_at = knee + bend_side(hip, knee, ankle, b.forward) * (0.36 * b.size);
        // The foot twist ring lies flat (its Z up); the knee ring
        // goes round the hip-to-ankle line.
        let flat = DMat4::from_rotation_translation(
            b.root_q * glam::DQuat::from_rotation_x(-std::f64::consts::FRAC_PI_2),
            at(scene, toes_j),
        );
        let knee_q = glam::DQuat::from_rotation_arc(
            DVec3::Z,
            (ankle - hip).try_normalize().unwrap_or(DVec3::NEG_Y),
        );
        let places = [
            ("ikHeel", Some(b.space), b.square(at(scene, heel_g))),
            ("ikTip", None, b.square(at(scene, tip_g))),
            ("bankInner", None, b.square(at(scene, inner_g))),
            ("bankOuter", None, b.square(at(scene, outer_g))),
            ("ballDriven", None, b.square(at(scene, toes_j))),
            ("footTwist", None, flat),
            ("ikBall", None, b.square(at(scene, toes_j))),
            (
                "ikToes",
                None,
                turned_like(world(scene, toes_j), at(scene, toes_j)),
            ),
            ("ikGoal", None, turned_like(world(scene, foot_j), ankle)),
            (
                "kneeOrient",
                Some(shin_c),
                DMat4::from_rotation_translation(knee_q, knee),
            ),
            ("pole", Some(b.space), b.square(pole_at)),
        ];
        // Parents: Heel under the b.space; Tip under Heel; the bank
        // pivots, ball pivot, twist ring and goal in a chain under
        // Tip; Ball (a driver) and Toes under Tip.
        let mut ids: Vec<(String, u64)> = Vec::new();
        for (piece, parent, m) in places {
            let made_id = |key: &str| ids.iter().find(|i| i.0 == key).map(|i| i.1);
            let parent = match (piece, parent) {
                ("ikTip", _) => made_id("ikHeel"),
                ("bankInner" | "ikBall" | "ikToes", _) => made_id("ikTip"),
                ("bankOuter", _) => made_id("bankInner"),
                ("ballDriven", _) => made_id("bankOuter"),
                ("footTwist", _) => made_id("ballDriven"),
                ("ikGoal", _) => made_id("footTwist"),
                (_, p) => p,
            };
            let r = role("leg", side, piece);
            let id = place(scene, rig, &r, &name(side, "leg", piece), parent, m)?;
            ids.push((piece.into(), id));
            b.made.push(Part { role: r, item: id });
        }
        let id = |piece: &str| {
            ids.iter()
                .find(|i| i.0 == piece)
                .map(|i| i.1)
                .expect("made")
        };
        limb_ik(
            scene,
            rig,
            [thigh_c, shin_c, foot_c],
            id("ikGoal"),
            id("pole"),
            default_blend("leg"),
        )?;
        follow_turn(scene, toes_c, id("ikToes"), foot_c)?;
        // The ball controller drives the pivots (ACS3's min/max
        // split of its turn).
        let ball = id("ikBall");
        links::math_with_zero(
            scene,
            &b.tag,
            "max",
            (ball, "rot.X"),
            (id("ballDriven"), "rot.X"),
        )?;
        let (up_side, down_side) = if side == Side::Left {
            ("bankInner", "bankOuter")
        } else {
            ("bankOuter", "bankInner")
        };
        links::math_with_zero(
            scene,
            &b.tag,
            "max",
            (ball, "rot.Z"),
            (id(up_side), "rot.Z"),
        )?;
        links::math_with_zero(
            scene,
            &b.tag,
            "min",
            (ball, "rot.Z"),
            (id(down_side), "rot.Z"),
        )?;
        if let Some(ik) = scene
            .animation
            .rig
            .pieces
            .iter()
            .find(|p| p.item == thigh_c && p.kind == ik::TWO_BONE)
            .map(|p| p.id)
        {
            // Its turn from rest about its own Z (the hip-to-ankle line).
            let knee_c = id("kneeOrient");
            let rest = scene.item(knee_c).map_or(0., |i| i.transform.rotation.z);
            links::expression(
                scene,
                &b.tag,
                &[("r", knee_c, "rot.Z")],
                &format!("r - {}", links::number(rest)),
                (ik, "orient"),
            )?;
        }
    }
    Ok(())
}

/// The arm on `side`: IK hand, elbow pole and the two-bone IK.
fn build_arm(scene: &mut Scene, b: &mut IkBuild, side: Side) -> Result<()> {
    let rig = b.rig;
    let j = |piece: &str| rig.joint(&role("arm", side, piece));
    let c = |piece: &str| rig.controller(&role("arm", side, piece));
    if let (Some(arm_j), Some(fore_j), Some(hand_j), Some(arm_c), Some(fore_c), Some(hand_c)) = (
        j("arm"),
        j("forearm"),
        j("hand"),
        c("arm"),
        c("forearm"),
        c("hand"),
    ) {
        let (shoulder, elbow, wrist) = (at(scene, arm_j), at(scene, fore_j), at(scene, hand_j));
        let pole_at = elbow + bend_side(shoulder, elbow, wrist, -b.forward) * (0.3 * b.size);
        let hand_id = place(
            scene,
            rig,
            &role("arm", side, "ikHand"),
            &name(side, "arm", "ikHand"),
            Some(b.space),
            turned_like(world(scene, hand_j), wrist),
        )?;
        let pole_id = place(
            scene,
            rig,
            &role("arm", side, "pole"),
            &name(side, "arm", "pole"),
            Some(b.space),
            b.square(pole_at),
        )?;
        b.made.push(Part {
            role: role("arm", side, "ikHand"),
            item: hand_id,
        });
        b.made.push(Part {
            role: role("arm", side, "pole"),
            item: pole_id,
        });
        limb_ik(
            scene,
            rig,
            [arm_c, fore_c, hand_c],
            hand_id,
            pole_id,
            default_blend("arm"),
        )?;
    }
    Ok(())
}

/// The way a limb bends: the middle joint's side of the line from `a` to
/// `c`, or `fallback` for a straight limb.
fn bend_side(a: DVec3, b: DVec3, c: DVec3, fallback: DVec3) -> DVec3 {
    let line = (c - a).normalize_or_zero();
    let off = (b - a) - line * (b - a).dot(line);
    if off.length() > 1e-6 {
        off.normalize()
    } else {
        fallback.normalize_or_zero()
    }
}

/// Makes or moves the IK item for `role` to world `m` under `parent`.
fn place(
    scene: &mut Scene,
    rig: &CharacterRig,
    role: &str,
    name: &str,
    parent: Option<u64>,
    m: DMat4,
) -> Result<u64> {
    let id = match rig.controller(role).filter(|id| scene.item(*id).is_some()) {
        Some(id) => {
            if scene.item(id).and_then(|i| i.parent) != parent {
                scene.set_parent(id, parent, true)?;
            }
            id
        }
        None => {
            // The ankle goal is a hidden helper; the rest are controllers.
            let kind = if look(role).is_some() {
                LocatorKind::Controller
            } else {
                LocatorKind::Group
            };
            let id = add_locator(scene, kind, name, parent, m.w_axis.truncate())?;
            if look(role).is_none()
                && let Some(item) = scene.item_mut(id)
            {
                item.visible = false;
            }
            id
        }
    };
    set_world(scene, id, m)?;
    if let Some(item) = scene.item_mut(id)
        && item.name != name
    {
        item.name = name.to_string();
    }
    Ok(id)
}

/// The two-bone IK on controller chain `[root, mid, end]` aiming at
/// `goal` with `pole`, and the end controller taking the goal's turn. A
/// rebuild keeps the pieces (and their IK amount), retargeted.
fn limb_ik(
    scene: &mut Scene,
    _rig: &CharacterRig,
    [root, mid, end]: [u64; 3],
    goal: u64,
    pole: u64,
    blend: f64,
) -> Result<()> {
    let existing = scene
        .animation
        .rig
        .pieces
        .iter()
        .position(|p| p.item == root && p.kind == ik::TWO_BONE);
    let amount = match existing {
        Some(i) => scene.animation.rig.pieces[i].num("blend"),
        None => blend,
    };
    let id = match existing {
        Some(i) => scene.animation.rig.pieces[i].id,
        None => new_id(scene)?,
    };
    let mut p = Piece::new(id, ik::TWO_BONE, root, vec![goal]);
    p.names.insert("mid".into(), mid.to_string());
    p.names.insert("end".into(), end.to_string());
    p.refs.insert("pole".into(), pole);
    p.set("blend", amount)?;
    match existing {
        Some(i) => scene.animation.rig.pieces[i] = p,
        None => scene.animation.rig.pieces.push(p),
    }
    turn_like(scene, end, goal, amount)
}

/// Item `item` takes `target`'s turn (a Rotation constraint holding the
/// rest offset) at influence `amount`; made or retargeted.
fn turn_like(scene: &mut Scene, item: u64, target: u64, amount: f64) -> Result<()> {
    let offset = {
        let (_, qi, _) = scene.world_matrix(item)?.to_scale_rotation_translation();
        let (_, qt, _) = scene.world_matrix(target)?.to_scale_rotation_translation();
        qt.inverse() * qi
    };
    let (x, y, z) = offset.to_euler(glam::EulerRot::XYZ);
    let pieces = &mut scene.animation.rig.pieces;
    let i = match pieces
        .iter()
        .position(|p| p.item == item && p.kind == "rotation" && p.targets == [target])
    {
        Some(i) => i,
        None => {
            let id = new_id(scene)?;
            scene
                .animation
                .rig
                .pieces
                .push(Piece::new(id, "rotation", item, vec![target]));
            scene.animation.rig.pieces.len() - 1
        }
    };
    let p = &mut scene.animation.rig.pieces[i];
    for (axis, v) in ["X", "Y", "Z"].iter().zip([x, y, z]) {
        p.set(&format!("offset.rot.{axis}"), crate::rig::clean(v))?;
    }
    p.set("influence", amount)?;
    Ok(())
}

/// The toes take the toe controller's turn while the foot is IK.
fn follow_turn(scene: &mut Scene, toes: u64, roll: u64, foot: u64) -> Result<()> {
    let amount = scene
        .animation
        .rig
        .pieces
        .iter()
        .find(|p| p.item == foot && p.kind == "rotation")
        .map_or(1., |p| p.num("influence"));
    turn_like(scene, toes, roll, amount)
}

fn new_id(scene: &mut Scene) -> Result<u64> {
    if scene.next_id >= u64::MAX - 1 {
        return Err("Scene item/identity budget exhausted".into());
    }
    let id = scene.next_id;
    scene.next_id += 1;
    Ok(id)
}
