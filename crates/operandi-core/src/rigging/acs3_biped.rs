//! Auto Rig's Biped, ported from Auto Character System 3 (phase 1 of the
//! ACS3 port): its guides, its bind skeleton and its joint counts.
//!
//! Adapted from Auto Character System 3 by Lukasz Pazera
//! (github.com/lukpazera/AutoCharacterSystem at 6805cdf6), Copyright (c)
//! 2024 Lukasz Pazera, MIT licence: LICENSES/MIT-AutoCharacterSystem.txt
//! (also in NOTICE). What comes from where:
//!
//! - `GUIDES`: the Biped rig preset (`Presets/Rigs/Biped.lxp`): every
//!   controller guide's module, name, parent and setup-action world
//!   position, divided by the preset's reference size (`rsRefSize` 2.0).
//!   Guides ACS ties to another guide's world transform (Neck Tip to Head
//!   Base, Shoulder Tip to Arm, Eyes Main to the Eyes Controller, the
//!   Eyeball Space guides) are not guides here: their joints sit on the
//!   guide they follow. Guides ACS links with a dynamic parent (finger
//!   bases to the hand, eyeballs to the eyes controller) are children of
//!   that guide.
//! - `joints`: the bind locators of each module and the module plugs and
//!   sockets that join them (`rs.bindLocPlug` / `rs.socketBindLoc`), with
//!   twist joints parented to their limb joint as ACS bakes them
//!   (`rs.bindLocBakedParent`, `modules/base_twist.py`): joint `i` of `n`
//!   sits `i / n` along the bone (`_setTwistJointsSettings`).
//! - Vertebrae: `modules/spine.py` keeps Vertebra 1 and the Chest and adds
//!   serial vertebrae between them, each with its own guide
//!   (`VertebraeSetup`); new ones are spread evenly along that chain.
//! - Names follow ACS's Standard naming scheme
//!   (`rs/naming_schemes/standard.py`): `Left.Leg_Thigh (Guide)`, without
//!   the rig name in front; joints drop the `(Bind)` token.
use crate::Result;
use crate::acs3_controllers::{Look, circle, cube, sphere};
use crate::character_rig::{BipedOptions, Embed, JointPlan, Side};
use crate::rigging::acs3_modules::{
    self, ADV_JOINT, AIM_AT_JOINT, ARM, BIPED_LEG, FK_CHAIN, JOINT, ModuleInstance, Plug, SPINE,
};
use glam::DVec3;

/// The preset name stored on a rig made from this template.
pub const PRESET: &str = "acs3Biped";

/// One guide: module, piece, sided (a left guide mirrored to the right),
/// parent guide `module.piece` (same side, else centre) and where it sits
/// as a fraction of the reference size, feet at the root, facing +Z, the
/// character's left on +X.
pub struct GuideDef {
    pub module: &'static str,
    pub piece: &'static str,
    pub sided: bool,
    pub parent: Option<&'static str>,
    pub at: [f64; 3],
}

const fn g(
    module: &'static str,
    piece: &'static str,
    sided: bool,
    parent: Option<&'static str>,
    at: [f64; 3],
) -> GuideDef {
    GuideDef {
        module,
        piece,
        sided,
        parent,
        at,
    }
}

/// ACS3's Biped guides, parents first (from `Presets/Rigs/Biped.lxp`).
/// `spine.vertebra2` and `spine.vertebra3` are the preset's two serial
/// vertebrae; other counts add or drop serial guides.
pub const GUIDES: [GuideDef; 49] = [
    g("root", "main", false, None, [0.0, 0.529480, -0.016817]),
    g("spine", "root", false, None, [0.0, 0.543042, -0.032008]),
    g(
        "spine",
        "vertebra1",
        false,
        Some("spine.root"),
        [0.0, 0.605430, -0.032008],
    ),
    g(
        "spine",
        "vertebra2",
        false,
        Some("spine.vertebra1"),
        [0.0, 0.648016, -0.032008],
    ),
    g(
        "spine",
        "vertebra3",
        false,
        Some("spine.vertebra1"),
        [0.0, 0.696028, -0.032008],
    ),
    g(
        "spine",
        "chest",
        false,
        Some("spine.vertebra1"),
        [0.0, 0.744039, -0.032008],
    ),
    g(
        "spine",
        "chestTip",
        false,
        Some("spine.chest"),
        [0.0, 0.811905, -0.032008],
    ),
    g("neck", "seg1", false, None, [0.0, 0.834365, -0.028210]),
    g("head", "base", false, None, [0.0, 0.914000, -0.005000]),
    g(
        "head",
        "tip",
        false,
        Some("head.base"),
        [0.0, 0.914000, 0.066355],
    ),
    g("jaw", "main", false, None, [0.0, 0.895000, 0.012500]),
    g(
        "jaw",
        "tip",
        false,
        Some("jaw.main"),
        [0.0, 0.889968, 0.064758],
    ),
    g("eyes", "base", false, None, [0.0, 0.950000, 0.0]),
    g(
        "eyes",
        "tip",
        false,
        Some("eyes.base"),
        [0.0, 0.950000, 0.100000],
    ),
    g(
        "eyeball",
        "main",
        true,
        Some("eyes.base"),
        [0.020000, 0.950000, 0.0],
    ),
    g(
        "shoulder",
        "base",
        true,
        None,
        [0.023870, 0.793135, -0.026040],
    ),
    g("arm", "arm", true, None, [0.112286, 0.793173, -0.025910]),
    g(
        "arm",
        "forearm",
        true,
        Some("arm.arm"),
        [0.238989, 0.725804, -0.040910],
    ),
    g(
        "arm",
        "hand",
        true,
        Some("arm.arm"),
        [0.364368, 0.659139, -0.025910],
    ),
    g(
        "arm",
        "handTip",
        true,
        Some("arm.hand"),
        [0.399253, 0.638590, -0.025910],
    ),
    g(
        "thumb",
        "seg1",
        true,
        Some("arm.hand"),
        [0.368627, 0.652056, -0.017217],
    ),
    g(
        "thumb",
        "seg2",
        true,
        Some("thumb.seg1"),
        [0.384136, 0.642921, 0.003279],
    ),
    g(
        "thumb",
        "seg3",
        true,
        Some("thumb.seg1"),
        [0.396309, 0.635750, 0.019367],
    ),
    g(
        "thumb",
        "tip",
        true,
        Some("thumb.seg1"),
        [0.405056, 0.630598, 0.030926],
    ),
    g(
        "index",
        "seg1",
        true,
        Some("arm.hand"),
        [0.410041, 0.634199, -0.009258],
    ),
    g(
        "index",
        "seg2",
        true,
        Some("index.seg1"),
        [0.429069, 0.622991, -0.007131],
    ),
    g(
        "index",
        "seg3",
        true,
        Some("index.seg1"),
        [0.441290, 0.615792, -0.005765],
    ),
    g(
        "index",
        "tip",
        true,
        Some("index.seg1"),
        [0.452124, 0.609410, -0.004555],
    ),
    g(
        "middle",
        "seg1",
        true,
        Some("arm.hand"),
        [0.410996, 0.633511, -0.023508],
    ),
    g(
        "middle",
        "seg2",
        true,
        Some("middle.seg1"),
        [0.431920, 0.621186, -0.024781],
    ),
    g(
        "middle",
        "seg3",
        true,
        Some("middle.seg1"),
        [0.446039, 0.612869, -0.025639],
    ),
    g(
        "middle",
        "tip",
        true,
        Some("middle.seg1"),
        [0.456908, 0.606467, -0.026300],
    ),
    g(
        "ring",
        "seg1",
        true,
        Some("arm.hand"),
        [0.408220, 0.635235, -0.036436],
    ),
    g(
        "ring",
        "seg2",
        true,
        Some("ring.seg1"),
        [0.428750, 0.623143, -0.041936],
    ),
    g(
        "ring",
        "seg3",
        true,
        Some("ring.seg1"),
        [0.441846, 0.615429, -0.045445],
    ),
    g(
        "ring",
        "tip",
        true,
        Some("ring.seg1"),
        [0.452677, 0.609048, -0.048347],
    ),
    g(
        "pinky",
        "seg1",
        true,
        Some("arm.hand"),
        [0.403448, 0.637849, -0.045896],
    ),
    g(
        "pinky",
        "seg2",
        true,
        Some("pinky.seg1"),
        [0.417677, 0.629468, -0.054677],
    ),
    g(
        "pinky",
        "seg3",
        true,
        Some("pinky.seg1"),
        [0.426876, 0.624050, -0.060353],
    ),
    g(
        "pinky",
        "tip",
        true,
        Some("pinky.seg1"),
        [0.435459, 0.618994, -0.065650],
    ),
    g("leg", "thigh", true, None, [0.075950, 0.528937, -0.038518]),
    g(
        "leg",
        "shin",
        true,
        Some("leg.thigh"),
        [0.075950, 0.281558, -0.016817],
    ),
    g(
        "leg",
        "foot",
        true,
        Some("leg.thigh"),
        [0.075950, 0.056962, -0.053165],
    ),
    g(
        "leg",
        "footToes",
        true,
        Some("leg.foot"),
        [0.075950, 0.016275, 0.004882],
    ),
    g(
        "leg",
        "footTip",
        true,
        Some("leg.foot"),
        [0.075950, 0.016275, 0.053782],
    ),
    g(
        "leg",
        "heel",
        true,
        Some("leg.foot"),
        [0.075950, 0.0, -0.053165],
    ),
    g(
        "leg",
        "footTipPivot",
        true,
        Some("leg.foot"),
        [0.075950, 0.0, 0.063548],
    ),
    g(
        "leg",
        "bankInner",
        true,
        Some("leg.foot"),
        [0.041500, 0.0, 0.032500],
    ),
    g(
        "leg",
        "bankOuter",
        true,
        Some("leg.foot"),
        [0.114000, 0.0, 0.032500],
    ),
];

const FINGERS: [&str; 5] = ["thumb", "index", "middle", "ring", "pinky"];

/// The Biped's modules (ACS `rs.module` items): kind, side and options.
pub fn modules() -> Vec<(&'static str, Side, &'static [&'static str])> {
    let mut out: Vec<(&'static str, Side, &'static [&'static str])> = vec![
        ("root", Side::Centre, &[]),
        ("spine", Side::Centre, &["spine"]),
        ("neck", Side::Centre, &["neck"]),
        ("head", Side::Centre, &[]),
        ("jaw", Side::Centre, &[]),
        ("eyes", Side::Centre, &[]),
    ];
    for side in [Side::Left, Side::Right] {
        out.push(("eyeball", side, &[]));
        out.push(("shoulder", side, &[]));
        out.push(("arm", side, &["upperArmTwist", "forearmTwist"]));
        for finger in FINGERS {
            out.push((finger, side, &[]));
        }
        out.push(("leg", side, &["thighTwist", "shinTwist"]));
    }
    out
}

/// ACS3's defaults: Vertebrae 4 (three between the spine root and the
/// chest), Arm and Forearm Joints 3, Thigh Joints 3, Shin Joints 2 (the
/// preset's counts; ACS counts the limb joint itself, we count the twist
/// joints).
pub fn default_options() -> BipedOptions {
    BipedOptions {
        spine: 3,
        neck: 1,
        upper_arm_twist: 2,
        forearm_twist: 2,
        thigh_twist: 2,
        shin_twist: 1,
    }
}

/// (option, lowest, highest) for this template. ACS: at least 3 Vertebrae
/// (two here), 1 to 16 joints per limb section (0 to 15 twist joints).
pub const FIELDS: [(&str, u32, u32); 6] = [
    ("spine", 2, 15),
    ("neck", 1, 4),
    ("upperArmTwist", 0, 15),
    ("forearmTwist", 0, 15),
    ("thighTwist", 0, 15),
    ("shinTwist", 0, 15),
];

fn role(module: &str, side: Side, piece: &str) -> String {
    format!("{module}.{}.{piece}", side.token())
}

/// Serial vertebra `i` (2 and up).
pub fn vertebra_role(i: u32) -> String {
    role("spine", Side::Centre, &format!("vertebra{i}"))
}

/// The serial vertebra number of `role`, if it is one.
pub fn serial_vertebra(role: &str) -> Option<u32> {
    role.strip_prefix("spine.C.vertebra")
        .and_then(|n| n.parse().ok())
        .filter(|&n| n >= 2)
}

/// Every guide role with its parent role and template position
/// (fractions), parents first, each left guide followed by its right, for
/// `spine` vertebrae between the spine root and the chest. With the
/// preset's three the serial guides sit where the preset has them;
/// otherwise they are spread evenly from Vertebra 1 to the Chest.
pub fn guides(spine: u32) -> Vec<(String, Option<String>, DVec3)> {
    let at = |m: &str, p: &str| {
        GUIDES
            .iter()
            .find(|d| d.module == m && d.piece == p)
            .map(|d| DVec3::from_array(d.at))
            .expect("template guide")
    };
    let mut out = Vec::new();
    for d in &GUIDES {
        if d.module == "spine" && serial_vertebra(&role("spine", Side::Centre, d.piece)).is_some() {
            if d.piece != "vertebra2" {
                continue;
            }
            let (v1, chest) = (at("spine", "vertebra1"), at("spine", "chest"));
            for i in 2..=spine {
                let p = if spine == 3 {
                    at("spine", &format!("vertebra{i}"))
                } else {
                    v1.lerp(chest, (i - 1) as f64 / spine as f64)
                };
                out.push((vertebra_role(i), Some("spine.C.vertebra1".into()), p));
            }
            continue;
        }
        let sides: &[Side] = if d.sided {
            &[Side::Left, Side::Right]
        } else {
            &[Side::Centre]
        };
        for &side in sides {
            let parent = d.parent.map(|p| {
                let (m, piece) = p.split_once('.').expect("module.piece");
                let parent_sided = GUIDES
                    .iter()
                    .any(|e| e.module == m && e.piece == piece && e.sided);
                role(m, if parent_sided { side } else { Side::Centre }, piece)
            });
            let mut at = DVec3::from_array(d.at);
            if side == Side::Right {
                at.x = -at.x;
            }
            out.push((role(d.module, side, d.piece), parent, at));
        }
    }
    out
}

/// A module's name in ACS's Standard naming scheme.
fn module_name(module: &str) -> String {
    match module {
        "eyes" => "EyesController".into(),
        m => title(m),
    }
}

fn piece_name(piece: &str) -> String {
    match piece {
        "bankInner" => "BankInnerPivot".into(),
        "bankOuter" => "BankOuterPivot".into(),
        p => title(p),
    }
}

fn title(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_ascii_uppercase().to_string() + c.as_str(),
        None => String::new(),
    }
}

/// `Left.Leg_Thigh`, `Spine_Chest`: an item's base name for `role`.
pub fn base_name(role: &str) -> String {
    let mut parts = role.split('.');
    let (module, side, piece) = (
        parts.next().unwrap_or(""),
        parts.next().unwrap_or("C"),
        parts.next().unwrap_or(""),
    );
    let side = match side {
        "L" => "Left.",
        "R" => "Right.",
        _ => "",
    };
    format!("{side}{}_{}", module_name(module), piece_name(piece))
}

/// A guide item's name.
pub fn guide_name(role: &str) -> String {
    format!("{} (Guide)", base_name(role))
}

/// One module of the Biped's list.
fn module(
    name: &str,
    kind: &str,
    side: Side,
    plug: Option<(&str, &str)>,
    options: &[&str],
) -> ModuleInstance {
    let side_id = |s: Side| format!("{name}.{}", s.token());
    let plug_side = |module: &str| {
        // A sided module plugs into the same side of a sided module.
        if matches!(module, "shoulder" | "arm") {
            side
        } else {
            Side::Centre
        }
    };
    ModuleInstance {
        name: name.into(),
        kind: kind.into(),
        side,
        plug: plug.map(|(module, socket)| Plug {
            module: format!("{module}.{}", plug_side(module).token()),
            socket: socket.into(),
        }),
        owner: None,
        twin: (side != Side::Centre).then(|| side_id(side.other())),
        options: options.iter().map(|o| (*o).to_string()).collect(),
        count: 0,
        tip: None,
        controller: true,
    }
}

/// The Biped as a module list (ACS3's `Presets/Rigs/Biped.lxp`), in
/// build order: parents before the modules plugged into them, each
/// arm's fingers its submodules.
pub fn module_list() -> Vec<ModuleInstance> {
    let c = Side::Centre;
    let tip = |m: ModuleInstance, guide: &str| ModuleInstance {
        tip: Some(guide.into()),
        ..m
    };
    let mut out = vec![
        module("root", JOINT, c, None, &[]),
        module("spine", SPINE, c, Some(("root", "main")), &["spine"]),
        tip(
            module("neck", FK_CHAIN, c, Some(("spine", "chest")), &["neck"]),
            "head.C.base",
        ),
        tip(
            module("head", ADV_JOINT, c, Some(("neck", "end")), &[]),
            "head.C.tip",
        ),
        tip(
            module("jaw", JOINT, c, Some(("head", "base")), &[]),
            "jaw.C.tip",
        ),
        ModuleInstance {
            controller: false,
            ..module("eyes", ADV_JOINT, c, Some(("head", "base")), &[])
        },
    ];
    for side in [Side::Left, Side::Right] {
        out.push(module("eyeball", JOINT, side, Some(("head", "base")), &[]));
    }
    for side in [Side::Left, Side::Right] {
        let arm = role("arm", side, "arm");
        out.push(tip(
            module(
                "shoulder",
                AIM_AT_JOINT,
                side,
                Some(("spine", "chest")),
                &[],
            ),
            &arm,
        ));
        let arm = module(
            "arm",
            ARM,
            side,
            Some(("shoulder", "base")),
            &["upperArmTwist", "forearmTwist"],
        );
        let owner = arm.id();
        out.push(arm);
        for finger in FINGERS {
            out.push(ModuleInstance {
                owner: Some(owner.clone()),
                count: FINGER_SEGMENTS,
                ..tip(
                    module(finger, FK_CHAIN, side, Some(("arm", "hand")), &[]),
                    &role(finger, side, "tip"),
                )
            });
        }
    }
    for side in [Side::Left, Side::Right] {
        out.push(module(
            "leg",
            BIPED_LEG,
            side,
            Some(("spine", "root")),
            &["thighTwist", "shinTwist"],
        ));
    }
    out
}

/// Segments of each finger (the preset's `std.fkChain` fingers).
const FINGER_SEGMENTS: u32 = 3;

/// The look of the FK controller of `module`'s `piece` (from the
/// preset's `(Ctrl)` items; boxes of the preset's sizes, halved for its
/// reference size 2; other sizes are ours, PROVISIONAL ACSF-Q08).
pub fn look(module: &str, piece: &str) -> Look {
    match (module, piece) {
        ("root", _) => cube(0.2, 0.008, 0.165, 0.),
        ("spine", "lower") => cube(0.1736, 0.1085, 0.0407, 0.),
        ("spine", "upper") => cube(0.1899, 0.1356, 0.1418, 0.),
        ("spine", "vertebra") => circle(0.08),
        ("spine", _) => circle(0.09),
        ("neck", _) => circle(0.04),
        ("head", _) => cube(0.075, 0.075, 0.075, 0.03),
        ("jaw", _) => cube(0.03, 0.015, 0.015, 0.055),
        ("eyeball", _) => sphere(0.012),
        ("shoulder", _) => circle(0.035),
        ("arm", "arm") => circle(0.06),
        ("arm", "forearm") => circle(0.045),
        ("arm", _) => cube(0.05, 0.015, 0.05, 0.025),
        ("leg", "thigh") => circle(0.07),
        ("leg", "shin") => circle(0.055),
        ("leg", "foot") => circle(0.045),
        ("leg", _) => circle(0.035),
        // Fingers.
        _ => circle(0.01),
    }
}

/// The bind skeleton for these options from guide positions (`at` gives a
/// guide role's world position), built from the Biped's module list
/// (`acs3_modules::joints`). Parents first; under each joint its bone
/// (the next joint of its chain) comes first.
pub fn joints(o: &BipedOptions, at: &dyn Fn(&str) -> Result<DVec3>) -> Result<Vec<JointPlan>> {
    let template: Vec<String> = guides(o.spine).into_iter().map(|g| g.0).collect();
    let guided = |role: &str| template.iter().any(|r| r == role);
    acs3_modules::joints(&module_list(), o, at, &guided)
}

/// How Fit to Mesh embeds one of this template's guides. PROVISIONAL
/// (ACSF-Q06): ACS fits guides by hand.
pub fn embed_of(role: &str) -> Embed {
    let mut parts = role.split('.');
    let (module, _, piece) = (
        parts.next().unwrap_or(""),
        parts.next(),
        parts.next().unwrap_or(""),
    );
    match (module, piece) {
        ("root" | "spine" | "neck", _) | ("head", "base") => Embed::Depth,
        ("shoulder" | "arm", _) => Embed::Arm,
        // The thigh guide is the hip joint, inside the pelvis: a ray
        // across there hits the pelvis, not the leg, so it keeps its
        // template distance from the centre and is only centred front to
        // back.
        ("leg", "thigh") => Embed::Depth,
        ("leg", "shin" | "foot") => Embed::Leg,
        ("leg", "footToes") => Embed::Across,
        ("leg", "footTip") => Embed::Front,
        // Face, eyes, fingers and the foot's pivots keep their places
        // relative to the guide they hang from.
        _ => Embed::Keep,
    }
}
