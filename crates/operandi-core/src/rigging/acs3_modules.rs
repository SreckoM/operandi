//! Auto Rig's module system (ACS3 port): a rig is a list of module
//! instances, each of a module kind, plugged into another module's
//! socket, as in Auto Character System 3. The bind skeleton and the FK
//! controllers are built by walking that list; each kind knows its own
//! joints and controllers.
//!
//! Adapted from Auto Character System 3 by Lukasz Pazera
//! (github.com/lukpazera/AutoCharacterSystem at 6805cdf6), Copyright (c)
//! 2024 Lukasz Pazera, MIT licence: LICENSES/MIT-AutoCharacterSystem.txt
//! (also in NOTICE). What comes from where:
//!
//! - Kind ids are ACS3's module identifiers (`rs.module` ITAG `RSID`:
//!   `std.joint`, `std.fkChain`, `std.spine` ...), and which kind each
//!   Biped module is comes from the Biped rig preset
//!   (`Presets/Rigs/Biped.lxp`).
//! - Plugs and sockets: a module's plug snaps onto another module's
//!   socket (`rs.bindLocPlug` / `rs.socketBindLoc`); fingers are
//!   submodules of the arm (`rs.submodules`); left and right modules are
//!   mirror twins (`rs.symmetricModule`).
//!
//! Build order: modules in list order, skipping submodules; each module
//! makes its own joints, then its submodules', then its late joints (an
//! arm's twist joints come after its fingers), so the built rig is the
//! same, item for item, as the hand-written Biped it replaces.
use crate::Result;
use crate::acs3_controllers::{ControllerPlan, Look};
use crate::character_rig::{BipedOptions, JointPlan, Side};
use glam::DVec3;
use serde::{Deserialize, Serialize};

/// A single joint with an optional tip (ACS3 `std.joint`).
pub const JOINT: &str = "std.joint";
/// A single joint with an optional tip and an FK controller named
/// `FKMain` (ACS3 `std.advJoint`).
pub const ADV_JOINT: &str = "std.advJoint";
/// A single joint aimed at its tip (ACS3 `std.aimAtJoint`).
pub const AIM_AT_JOINT: &str = "std.aimAtJoint";
/// A chain of segments ending in a tip (ACS3 `std.fkChain`).
pub const FK_CHAIN: &str = "std.fkChain";
/// The vertical spline spine (ACS3 `std.spine`).
pub const SPINE: &str = "std.spine";
/// The Biped arm (ACS3 `std.arm.v2`).
pub const ARM: &str = "std.arm.v2";
/// The Biped leg (ACS3 `std.bipedLeg.v2`).
pub const BIPED_LEG: &str = "std.bipedLeg.v2";

/// Where a module plugs in: a socket of another module.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Plug {
    /// The other module's id (`shoulder.L`).
    pub module: String,
    /// One of its pieces (`base`), or `end` for a chain's last segment.
    pub socket: String,
}

/// One module of a rig. Saved on the rig when its list is not its
/// preset's own (`CharacterRig::modules`, native version 127).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct ModuleInstance {
    /// The instance name, the first part of its pieces' roles (`arm`,
    /// `thumb`).
    pub name: String,
    /// Its kind (`std.arm.v2`).
    pub kind: String,
    #[serde(with = "side_token")]
    pub side: Side,
    /// Its plug; `None` for the rig's root module.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plug: Option<Plug>,
    /// The module it is a submodule of (fingers of their arm).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<String>,
    /// Its mirror twin (`arm.R` for `arm.L`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub twin: Option<String>,
    /// The rig options it reads, in its kind's order (a chain's segment
    /// count; an arm's upper arm and forearm twist joints).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<String>,
    /// A fixed segment count, for a chain that reads no option.
    #[serde(default)]
    pub count: u32,
    /// The guide its tip joint sits on; `None`: no tip joint.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tip: Option<String>,
    /// Whether it has an FK controller (the Eyes Controller's is made by
    /// the aim module instead).
    pub controller: bool,
}

/// A side saved as its role token (`C`, `L`, `R`).
mod side_token {
    use crate::character_rig::Side;
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(side: &Side, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(side.token())
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Side, D::Error> {
        match String::deserialize(d)?.as_str() {
            "C" => Ok(Side::Centre),
            "L" => Ok(Side::Left),
            "R" => Ok(Side::Right),
            other => Err(serde::de::Error::custom(format!("no side {other}"))),
        }
    }
}

impl ModuleInstance {
    /// `arm.L`: how other modules name this one.
    pub fn id(&self) -> String {
        format!("{}.{}", self.name, self.side.token())
    }

    /// The role of this module's `piece` (`arm.L.forearm`).
    pub fn role(&self, piece: &str) -> String {
        format!("{}.{}.{piece}", self.name, self.side.token())
    }

    /// The value of its `i`-th option.
    fn option(&self, o: &BipedOptions, i: usize) -> u32 {
        self.options
            .get(i)
            .and_then(|name| o.get(name))
            .unwrap_or(self.count)
    }

    /// A chain's segment count.
    fn segments(&self, o: &BipedOptions) -> u32 {
        self.option(o, 0)
    }

    /// The joint role of `socket`.
    pub fn socket(&self, socket: &str, o: &BipedOptions) -> String {
        match (self.kind.as_str(), socket) {
            (FK_CHAIN, "end") => self.role(&format!("seg{}", self.segments(o))),
            _ => self.role(socket),
        }
    }

    /// The piece name of its main joint.
    fn main_piece(&self) -> &'static str {
        match self.kind.as_str() {
            ADV_JOINT | AIM_AT_JOINT => "base",
            _ => "main",
        }
    }
}

/// The joint role a module's plug names, if it has one.
fn plug_role(modules: &[ModuleInstance], m: &ModuleInstance, o: &BipedOptions) -> Option<String> {
    let plug = m.plug.as_ref()?;
    let target = modules.iter().find(|t| t.id() == plug.module)?;
    Some(target.socket(&plug.socket, o))
}

/// The modules in build order: each top-level module, then (recursively)
/// its submodules; `true` marks the late visit after a module's
/// submodules.
fn walk(modules: &[ModuleInstance]) -> Vec<(&ModuleInstance, bool)> {
    fn visit<'a>(
        all: &'a [ModuleInstance],
        m: &'a ModuleInstance,
        out: &mut Vec<(&'a ModuleInstance, bool)>,
    ) {
        out.push((m, false));
        let id = m.id();
        for sub in all
            .iter()
            .filter(|s| s.owner.as_deref() == Some(id.as_str()))
        {
            visit(all, sub, out);
        }
        out.push((m, true));
    }
    let mut out = Vec::new();
    for m in modules.iter().filter(|m| m.owner.is_none()) {
        visit(modules, m, &mut out);
    }
    out
}

/// Collects joint plans.
struct Joints<'a> {
    o: &'a BipedOptions,
    at: &'a dyn Fn(&str) -> Result<DVec3>,
    /// Whether the rig's template has a guide with this role.
    guided: &'a dyn Fn(&str) -> bool,
    out: Vec<JointPlan>,
}

impl Joints<'_> {
    fn push(&mut self, role: String, parent: Option<&str>, at: DVec3, leaf_aim: bool) -> String {
        self.out.push(JointPlan {
            name: crate::acs3_biped::base_name(&role),
            role: role.clone(),
            parent: parent.map(str::to_string),
            at,
            leaf_aim,
        });
        role
    }
}

/// The bind skeleton of `modules` for options `o` from guide positions
/// (`at` gives a guide role's world position; `guided` says whether the
/// template has a guide). Parents first; under each joint its bone (the
/// next joint of its chain) comes first.
pub fn joints(
    modules: &[ModuleInstance],
    o: &BipedOptions,
    at: &dyn Fn(&str) -> Result<DVec3>,
    guided: &dyn Fn(&str) -> bool,
) -> Result<Vec<JointPlan>> {
    let mut j = Joints {
        o,
        at,
        guided,
        out: Vec::new(),
    };
    for (m, late) in walk(modules) {
        let parent = plug_role(modules, m, o);
        let parent = parent.as_deref();
        match (m.kind.as_str(), late) {
            (JOINT | ADV_JOINT | AIM_AT_JOINT, false) => single_joints(&mut j, m, parent)?,
            (FK_CHAIN, false) => chain_joints(&mut j, m, parent)?,
            (SPINE, false) => spine_joints(&mut j, m, parent)?,
            (ARM, false) => limb_joints(&mut j, m, parent, &["arm", "forearm", "hand"], "handTip")?,
            (BIPED_LEG, false) => limb_joints(
                &mut j,
                m,
                parent,
                &["thigh", "shin", "foot", "footToes"],
                "footTip",
            )?,
            (ARM | BIPED_LEG, true) => twist_joints(&mut j, m)?,
            _ => {}
        }
    }
    Ok(j.out)
}

/// A single joint, plus its tip when the module has one. A tipless joint
/// in a socket takes its parent's orientation.
fn single_joints(j: &mut Joints, m: &ModuleInstance, parent: Option<&str>) -> Result<()> {
    let main = m.role(m.main_piece());
    let p = (j.at)(&main)?;
    let main = j.push(main, parent, p, m.tip.is_none() && parent.is_some());
    if let Some(tip) = &m.tip {
        let p = (j.at)(tip)?;
        j.push(m.role("tip"), Some(&main), p, true);
    }
    Ok(())
}

/// A chain: segments, then the tip. A segment the template has no guide
/// for (extra neck joints, PROVISIONAL ACSF-Q07) is spread from the
/// first segment to the tip.
fn chain_joints(j: &mut Joints, m: &ModuleInstance, parent: Option<&str>) -> Result<()> {
    let n = m.segments(j.o);
    let first = (j.at)(&m.role("seg1"))?;
    let tip = (j.at)(m.tip.as_deref().ok_or("a chain needs a tip guide")?)?;
    let mut last = j.push(m.role("seg1"), parent, first, false);
    for i in 2..=n {
        let role = m.role(&format!("seg{i}"));
        let p = if (j.guided)(&role) {
            (j.at)(&role)?
        } else {
            first.lerp(tip, (i - 1) as f64 / n as f64)
        };
        last = j.push(role, Some(&last), p, false);
    }
    j.push(m.role("tip"), Some(&last), tip, true);
    Ok(())
}

/// The spine: its root (the hips), Vertebra 1, the serial vertebrae, the
/// chest and the chest tip.
fn spine_joints(j: &mut Joints, m: &ModuleInstance, parent: Option<&str>) -> Result<()> {
    let p = (j.at)(&m.role("root"))?;
    let root = j.push(m.role("root"), parent, p, false);
    let p = (j.at)(&m.role("vertebra1"))?;
    let mut last = j.push(m.role("vertebra1"), Some(&root), p, false);
    for i in 2..=m.segments(j.o) {
        let r = m.role(&format!("vertebra{i}"));
        let p = (j.at)(&r)?;
        last = j.push(r, Some(&last), p, false);
    }
    let p = (j.at)(&m.role("chest"))?;
    let chest = j.push(m.role("chest"), Some(&last), p, false);
    let p = (j.at)(&m.role("chestTip"))?;
    j.push(m.role("chestTip"), Some(&chest), p, true);
    Ok(())
}

/// A limb's chain of `pieces`, then its end joint `tip`.
fn limb_joints(
    j: &mut Joints,
    m: &ModuleInstance,
    parent: Option<&str>,
    pieces: &[&str],
    tip: &str,
) -> Result<()> {
    let mut last = parent.map(str::to_string);
    for piece in pieces {
        let p = (j.at)(&m.role(piece))?;
        last = Some(j.push(m.role(piece), last.as_deref(), p, false));
    }
    let p = (j.at)(&m.role(tip))?;
    j.push(m.role(tip), last.as_deref(), p, true);
    Ok(())
}

/// A limb's twist joints: for its first two bones, as many as its
/// options say, leaves of the bone's joint spread towards the next joint
/// (ACS `_setTwistJointsSettings`: with the limb joint, `count` twist
/// joints make `count + 1` joints; twist joint `i` sits at
/// `i / (count + 1)`).
fn twist_joints(j: &mut Joints, m: &ModuleInstance) -> Result<()> {
    let bones: [&str; 3] = match m.kind.as_str() {
        ARM => ["arm", "forearm", "hand"],
        _ => ["thigh", "shin", "foot"],
    };
    for b in 0..2 {
        let count = m.option(j.o, b);
        let (piece, parent) = (bones[b], m.role(bones[b]));
        let (from, to) = ((j.at)(&parent)?, (j.at)(&m.role(bones[b + 1]))?);
        for i in 1..=count {
            let t = i as f64 / (count + 1) as f64;
            j.push(
                m.role(&format!("{piece}Twist{i}")),
                Some(&parent),
                from.lerp(to, t),
                true,
            );
        }
    }
    Ok(())
}

/// Collects controller plans.
struct Ctrls<'a> {
    o: &'a BipedOptions,
    look: &'a dyn Fn(&str, &str) -> Look,
    out: Vec<ControllerPlan>,
}

impl Ctrls<'_> {
    /// Adds the controller of `role`, named `piece` of `m`, with the
    /// look the preset gives `m`'s `look_piece`.
    fn push(
        &mut self,
        m: &ModuleInstance,
        role: String,
        piece: &str,
        parent: Option<&str>,
        look_piece: &str,
    ) -> String {
        let side = match m.side {
            Side::Left => "Left.",
            Side::Right => "Right.",
            Side::Centre => "",
        };
        self.out.push(ControllerPlan {
            role: role.clone(),
            name: format!("{side}{}_{piece} (Ctrl)", title(&m.name)),
            parent: parent.map(str::to_string),
            look: (self.look)(&m.name, look_piece),
            ground: false,
            at: None,
            on_spine: false,
        });
        role
    }
}

fn title(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_ascii_uppercase().to_string() + c.as_str(),
        None => String::new(),
    }
}

/// The FK controllers of `modules` for options `o`, parents first;
/// `look` gives the preset's look for a module name and piece. Each
/// controller's parent is the controller of its module's plug.
pub fn controllers(
    modules: &[ModuleInstance],
    o: &BipedOptions,
    look: &dyn Fn(&str, &str) -> Look,
) -> Vec<ControllerPlan> {
    let mut c = Ctrls {
        o,
        look,
        out: Vec::new(),
    };
    for (m, late) in walk(modules) {
        if late || !m.controller {
            continue;
        }
        let parent = plug_role(modules, m, o);
        let parent = parent.as_deref();
        match m.kind.as_str() {
            JOINT | AIM_AT_JOINT => {
                let piece = m.main_piece();
                c.push(m, m.role(piece), &title(piece), parent, piece);
                // The rig's root module sits on the ground.
                if parent.is_none()
                    && let Some(last) = c.out.last_mut()
                {
                    last.ground = true;
                }
            }
            ADV_JOINT => {
                c.push(m, m.role(m.main_piece()), "FKMain", parent, "base");
            }
            FK_CHAIN => {
                let mut last = parent.map(str::to_string);
                for i in 1..=m.segments(o) {
                    let seg = format!("seg{i}");
                    last = Some(c.push(m, m.role(&seg), &title(&seg), last.as_deref(), "seg"));
                }
            }
            SPINE => spine_controllers(&mut c, m, parent),
            ARM => limb_controllers(&mut c, m, parent, &["arm", "forearm", "hand"]),
            BIPED_LEG => {
                limb_controllers(&mut c, m, parent, &["thigh", "shin", "foot", "footToes"])
            }
            _ => {}
        }
    }
    c.out
}

/// ACS3's spine: Lower and Upper drive the spline, the Hips hang under
/// Lower, and each vertebra and the chest has a Tweak riding on the
/// spline.
fn spine_controllers(c: &mut Ctrls, m: &ModuleInstance, parent: Option<&str>) {
    use crate::acs3_controllers::{LOWER, UPPER};
    let lower = c.push(m, LOWER.into(), "Lower", parent, "lower");
    c.out.last_mut().expect("just pushed").at = Some((m.role("vertebra1"), m.role("root")));
    let upper = c.push(m, UPPER.into(), "Upper", parent, "upper");
    c.out.last_mut().expect("just pushed").at = Some((m.role("chest"), m.role("chest")));
    c.push(m, m.role("root"), "Hips", Some(&lower), "root");
    for i in 1..=m.segments(c.o) {
        let r = m.role(&format!("vertebra{i}"));
        c.push(
            m,
            r,
            &format!("Vertebra{i}_Tweak"),
            Some(&lower),
            "vertebra",
        );
        c.out.last_mut().expect("just pushed").on_spine = true;
    }
    c.push(m, m.role("chest"), "Chest_Tweak", Some(&upper), "chest");
    c.out.last_mut().expect("just pushed").on_spine = true;
}

/// A limb: one controller per joint of `pieces`, each under the last.
fn limb_controllers(c: &mut Ctrls, m: &ModuleInstance, parent: Option<&str>, pieces: &[&str]) {
    let mut last = parent.map(str::to_string);
    for piece in pieces {
        last = Some(c.push(m, m.role(piece), &title(piece), last.as_deref(), piece));
    }
}
