//! Auto Rig animation controllers, ACS3 port phase 2 step 1: the FK
//! controllers of the ACS3 Biped. Build Skeleton makes one controller for
//! each limb, spine, neck, head, jaw, eyeball and finger joint, in a
//! hierarchy that follows the joints; each joint follows its controller
//! (a Transform constraint holding the rest offset). The Animate context
//! shows the controllers in place of the joints.
//!
//! Adapted from Auto Character System 3 by Lukasz Pazera
//! (github.com/lukpazera/AutoCharacterSystem at 6805cdf6), Copyright (c)
//! 2024 Lukasz Pazera, MIT licence: LICENSES/MIT-AutoCharacterSystem.txt
//! (also in NOTICE). What comes from where:
//!
//! - Which joints have an FK controller, the controllers' names, their
//!   parent chain and their shapes (`isShape`: circle, box, sphere ...):
//!   the `(Ctrl)` items of the Biped preset (`Presets/Rigs/Biped.lxp`),
//!   named in ACS's Standard scheme (`rs/naming_schemes/standard.py`).
//! - The Root controller sits on the ground under the character, as the
//!   preset's `Root_Main (Ctrl)` does.
//!
//! - The spine's Lower and Upper controllers (`Spine_Lower (Ctrl)` at
//!   Vertebra 1, turned like the hips bone; `Spine_Upper (Ctrl)` at the
//!   chest), with the Hips under Lower and boxes of the preset's sizes;
//!   the vertebra and chest controllers are ACS3's Tweaks, which ride on
//!   the spline spine (`acs3_spline_spine.rs`, phase 2 step 2).
//!
//! PROVISIONAL (ACSF-Q08 in docs/SPECIFICATION_QUESTIONS.md): other shape
//! sizes are ours (fractions of the reference size); ACS3's shoulders aim
//! at a target; here they are plain FK. The IK (acs3_ik.rs), stretch
//! (acs3_stretch.rs) and panel (acs3_panels.rs) controllers are made by
//! their own modules after these.
use crate::character_rig::{CharacterRig, Part, add_locator, world_pos};
use crate::locator::LocatorKind;
use crate::rig::{Piece, clean};
use crate::scene::Scene;
use crate::{Result, acs3_biped};
use glam::{DMat4, DVec3};

/// The Controllers group under the rig root.
pub const CONTROLLERS_GROUP: &str = "Controllers";

/// A controller's drawn shape (ACS `isShape`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    /// A ring around the bone (its local Z), `size.x` the radius.
    Circle,
    /// A box `size` across, centred `offset` along the bone.
    Box,
    /// A wire sphere, `size.x` the radius.
    Sphere,
    /// A cylinder along the local Z (ACS3's stretch controllers): `size.x`
    /// the radius, `size.z` the height.
    Cylinder,
    /// A flat rectangle in the local XY plane (ACS3's target controllers),
    /// `size.x` by `size.y` across.
    Plane,
    /// A pyramid pointing along the local Z (ACS3's EyesController),
    /// `size.x` the half base, `size.z` the height.
    Pyramid,
    /// A diamond in the local XY plane.
    Rhombus,
}

/// How one controller is drawn: shape, size and offset in the
/// controller's own axes, as fractions of the rig's reference size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub shape: Shape,
    pub size: DVec3,
    pub offset: DVec3,
}

pub(crate) const fn circle(r: f64) -> Look {
    Look {
        shape: Shape::Circle,
        size: DVec3::new(r, r, r),
        offset: DVec3::ZERO,
    }
}

pub(crate) const fn cube(x: f64, y: f64, z: f64, along: f64) -> Look {
    Look {
        shape: Shape::Box,
        size: DVec3::new(x, y, z),
        offset: DVec3::new(0., 0., along),
    }
}

pub(crate) const fn sphere(r: f64) -> Look {
    Look {
        shape: Shape::Sphere,
        size: DVec3::new(r, r, r),
        offset: DVec3::ZERO,
    }
}

/// One planned controller: its role (the role of the joint it drives,
/// when it drives one), its name, its parent controller and its look.
#[derive(Clone, Debug, PartialEq)]
pub struct ControllerPlan {
    pub role: String,
    pub name: String,
    pub parent: Option<String>,
    pub look: Look,
    /// On the ground under the rig root, square to the root (the Root
    /// controller); otherwise at its joint, turned like it.
    pub ground: bool,
    /// Placed at joint `.0`, turned like joint `.1`, driving no joint
    /// itself (the spine's Lower and Upper controllers) unless `drive`
    /// names one.
    pub at: Option<(String, String)>,
    /// With `at`: the joint it drives all the same, from where `at`
    /// puts it (the Retarget Biped's Hips, at the Root's tip, turn the
    /// Root joint about it).
    pub drive: Option<String>,
    /// A spline spine Tweak: its parent is the spine's own output item
    /// (acs3_spline_spine.rs), not a controller.
    pub on_spine: bool,
}

impl ControllerPlan {
    /// Whether it drives the joint of its own role.
    pub fn drives(&self) -> bool {
        self.at.is_none()
    }
}

/// The spine's Lower controller (ACS3 `Spine_Lower (Ctrl)`).
pub const LOWER: &str = "spine.C.lower";
/// The spine's Upper controller (ACS3 `Spine_Upper (Ctrl)`).
pub const UPPER: &str = "spine.C.upper";

/// The rig's FK controllers for its options, parents first; only joints
/// the rig has get one.
pub fn plan(rig: &CharacterRig) -> Vec<ControllerPlan> {
    let mut out = crate::rigging::acs3_modules::controllers(
        &rig.module_instances(),
        &rig.options,
        &rig.acs3_template()
            .map_or(acs3_biped::look as fn(&str, &str) -> Look, |t| t.look),
    );
    out.retain(|p| match &p.at {
        Some((a, b)) => rig.joint(a).is_some() && rig.joint(b).is_some(),
        None => rig.joint(&p.role).is_some(),
    });
    out
}

/// The look of the controller with `role` (None if the template has no
/// such controller).
pub fn look(rig: &CharacterRig, role: &str) -> Option<Look> {
    if let Some(look) = super::acs3_root_motion::look(role)
        .or_else(|| crate::rigging::acs3_car::panel_look(rig, role))
    {
        return Some(look);
    }
    if super::acs3_muscle_joint::is_control(role)
        && let Some(look) = super::acs3_muscle_joint::control_look(rig, role)
    {
        return Some(look);
    }
    if let Some(look) =
        super::acs3_quad_leg::look(role).or_else(|| super::acs3_preset_quadruped::chain_look(role))
    {
        return Some(look);
    }
    if crate::acs3_ik::is_ik_role(role) {
        return crate::acs3_ik::look(role);
    }
    if crate::rigging::acs3_stretch::is_role(role) {
        return crate::rigging::acs3_stretch::look(role);
    }
    if crate::rigging::acs3_panels::is_role(role) {
        return crate::rigging::acs3_panels::look(role);
    }
    if crate::rigging::acs3_aim::is_role(role) {
        return crate::rigging::acs3_aim::look(role);
    }
    if crate::rigging::acs3_base::is_role(role) {
        return Some(crate::rigging::acs3_base::look());
    }
    if let Some(l) = crate::rigging::acs3_retarget_skeleton::look(role) {
        return Some(l);
    }
    plan(rig)
        .into_iter()
        .find(|p| p.role == role)
        .map(|p| p.look)
}

/// Makes the rig's controllers, or moves the existing ones onto the
/// joints (keeping their ids and keys): each at its joint (the Root on
/// the ground), and each joint following its controller by a Transform
/// constraint that holds the rest offset. Controllers no longer planned
/// are deleted. Run at the end of Build Skeleton, in Setup.
pub fn build(scene: &mut Scene, root: u64) -> Result<()> {
    let rig = scene.character_rig(root).ok_or("No such rig")?.clone();
    // Space switchers back on Default before anything is placed (step 6).
    crate::rigging::acs3_spaces::reset(scene, root)?;
    let before: Vec<String> = rig.controllers.iter().map(|p| p.role.clone()).collect();
    let plan = plan(&rig);
    let group = match rig.controllers_group.filter(|g| scene.item(*g).is_some()) {
        Some(g) => g,
        None => {
            let p = world_pos(scene, root);
            add_locator(scene, LocatorKind::Group, CONTROLLERS_GROUP, Some(root), p)?
        }
    };
    let root_world = scene.world_matrix(root)?;
    // Every joint's rest matrix before any controller moves (the joints
    // the plan drives or places a controller at).
    let rest: Vec<(String, u64, DMat4)> = rig
        .joints
        .iter()
        .filter_map(|j| Some((j.role.clone(), j.item, scene.world_matrix(j.item).ok()?)))
        .collect();
    let rest_of = |role: &str| rest.iter().find(|r| r.0 == role).map(|r| (r.1, r.2));
    let mut made: Vec<Part> = Vec::new();
    for p in &plan {
        let (joint, jw) = match &p.at {
            Some((at, turn)) => {
                let (Some((_, a)), Some((_, t))) = (rest_of(at), rest_of(turn)) else {
                    continue;
                };
                let (_, q, _) = t.to_scale_rotation_translation();
                let place = DMat4::from_rotation_translation(q, a.w_axis.truncate());
                (p.drive.as_deref().and_then(rest_of), place)
            }
            None => match rest_of(&p.role) {
                Some((j, m)) => (Some((j, m)), m),
                None => continue,
            },
        };
        let existing = rig
            .controller(&p.role)
            .filter(|id| scene.item(*id).is_some());
        let parent = match &p.parent {
            // A Tweak already on the spline spine stays there (its
            // parent is the spine's output item; acs3_spline_spine
            // places it).
            _ if p.on_spine
                && existing
                    .and_then(|id| scene.item(id)?.parent)
                    .is_some_and(|q| rig.spine_rig.iter().any(|s| s.item == q)) =>
            {
                existing.and_then(|id| scene.item(id)?.parent)
            }
            Some(r) => made.iter().find(|q| &q.role == r).map(|q| q.item),
            None => Some(group),
        };
        let world = if p.ground {
            let (_, q, t) = root_world.to_scale_rotation_translation();
            DMat4::from_rotation_translation(q, t)
        } else {
            let (_, q, t) = jw.to_scale_rotation_translation();
            DMat4::from_rotation_translation(q, t)
        };
        let id = match existing {
            Some(id) => {
                if scene.item(id).and_then(|i| i.parent) != parent {
                    scene.set_parent(id, parent, true)?;
                }
                id
            }
            None => add_locator(
                scene,
                LocatorKind::Controller,
                &p.name,
                parent,
                world.w_axis.truncate(),
            )?,
        };
        set_world(scene, id, world)?;
        if let Some(item) = scene.item_mut(id)
            && item.name != p.name
        {
            item.name = p.name.clone();
        }
        made.push(Part {
            role: p.role.clone(),
            item: id,
        });
        if let Some((joint, rest)) = joint {
            follow(scene, joint, id, world.inverse() * rest)?;
        }
    }
    // Controllers the plan no longer has (fewer vertebrae, say).
    let stale: Vec<u64> = rig
        .controllers
        .iter()
        .filter(|p| !made.iter().any(|m| m.role == p.role))
        .filter(|p| !built_elsewhere(&p.role))
        .map(|p| p.item)
        .filter(|id| scene.item(*id).is_some())
        .collect();
    if !stale.is_empty() {
        scene.delete_items(&stale, crate::item_delete::ChildrenOnDelete::MoveToRoot)?;
    }
    // The IK, stretch and panel controllers are their own modules' to
    // keep (they run after this).
    let retained = rig
        .controllers
        .iter()
        .filter(|p| built_elsewhere(&p.role) && !plan.iter().any(|new| new.role == p.role));
    made.extend(retained.cloned());
    let c = scene.character_rig_mut(root).expect("checked");
    c.controllers = made;
    c.controllers_group = Some(group);
    if crate::rigging::acs3_car::is_car(c) {
        crate::rigging::acs3_spaces::build(scene, root, &before)?;
        return crate::rigging::acs3_car::build(scene, root);
    }
    crate::rigging::acs3_base::build(scene, root)?;
    crate::acs3_spline_spine::build(scene, root)?;
    crate::acs3_ik::build(scene, root)?;
    crate::rigging::acs3_stretch::build(scene, root)?;
    crate::rigging::acs3_panels::build(scene, root)?;
    crate::rigging::acs3_aim::build(scene, root)?;
    super::acs3_preset_rex::arm_panel_defaults(scene, &rig)?;
    super::acs3_quad_leg::build(scene, &rig)?;
    super::acs3_preset_quadruped::build_chains(scene, &rig)?;
    super::acs3_eyelids::build(scene, root)?;
    super::acs3_muscle_joint::build(scene, root)?;
    crate::rigging::acs3_spaces::build(scene, root, &before)?;
    crate::rigging::acs3_retarget_skeleton::build(scene, root)
}

/// Controllers another module makes and keeps (IK, stretch, panels,
/// aim targets, the Base): they drive no joint of their own role.
pub fn built_elsewhere(role: &str) -> bool {
    super::acs3_preset_quadruped::chain_special(role)
        || super::acs3_quad_leg::special(role)
        || crate::acs3_ik::is_ik_role(role)
        || crate::rigging::acs3_stretch::is_role(role)
        || crate::rigging::acs3_panels::is_role(role)
        || crate::rigging::acs3_aim::is_role(role)
        || crate::rigging::acs3_base::is_role(role)
        || matches!(
            role,
            super::acs3_root_motion::ROLE | super::acs3_root_motion::COUNTER
        )
        || crate::rigging::acs3_retarget_skeleton::is_role(role)
        || super::acs3_muscle_joint::is_control(role)
}

/// Gives item `id` world matrix `world` (rotation and place; unit scale).
pub(crate) fn set_world(scene: &mut Scene, id: u64, world: DMat4) -> Result<()> {
    let parent = scene
        .item(id)
        .and_then(|i| i.parent)
        .and_then(|p| scene.world_matrix(p).ok())
        .unwrap_or(DMat4::IDENTITY);
    let (_, q, t) = (parent.inverse() * world).to_scale_rotation_translation();
    let item = scene.item_mut(id).ok_or_else(|| format!("No item {id}"))?;
    item.transform.translation = t.map(clean);
    item.transform.rotation = item.transform.angles_for(q.normalize()).map(clean);
    item.transform.scale = DVec3::ONE;
    Ok(())
}

/// Makes joint `joint` follow controller `ctrl` with rest offset `offset`
/// (the joint's matrix in the controller's space): its Transform
/// constraint is made, or retargeted and given the new offset.
pub(super) fn follow(scene: &mut Scene, joint: u64, ctrl: u64, offset: DMat4) -> Result<()> {
    let pieces = &mut scene.animation.rig.pieces;
    if let Some(p) = pieces
        .iter_mut()
        .find(|p| p.item == joint && p.kind == "transform" && p.targets == [ctrl])
    {
        p.set_offset_matrix(offset);
        return Ok(());
    }
    if scene.next_id >= u64::MAX - 1 {
        return Err("Scene item/identity budget exhausted".into());
    }
    let id = scene.next_id;
    scene.next_id += 1;
    let mut piece = Piece::new(id, "transform", joint, vec![ctrl]);
    piece.set_offset_matrix(offset);
    scene.animation.rig.pieces.push(piece);
    Ok(())
}

/// The drawn lines of controller `id`'s shape (world space), or empty if
/// it isn't one of a rig's controllers.
pub fn shape_lines(scene: &Scene, id: u64) -> Vec<[DVec3; 2]> {
    posed_shape_lines(scene, id, &crate::rig_eval::RigResult::default())
}

/// `shape_lines` where the rig puts the controller (`posed`, one
/// evaluation for all of them): the spine's Tweaks ride on the spline.
pub fn posed_shape_lines(
    scene: &Scene,
    id: u64,
    posed: &crate::rig_eval::RigResult,
) -> Vec<[DVec3; 2]> {
    let Some(rig) = scene.character_rig_of(id) else {
        return Vec::new();
    };
    let Some(role) = rig
        .controllers
        .iter()
        .find(|p| p.item == id)
        .map(|p| p.role.clone())
    else {
        return Vec::new();
    };
    let world = posed
        .world
        .get(&id)
        .copied()
        .map_or_else(|| scene.world_matrix(id), Ok);
    let (Some(look), Ok(world)) = (look(rig, &role), world) else {
        return Vec::new();
    };
    lines(world, look, rig.reference_size)
}

/// `look` drawn at `world`, sized for reference size `size`.
pub fn lines(world: DMat4, look: Look, size: f64) -> Vec<[DVec3; 2]> {
    let s = look.size * size;
    let o = look.offset * size;
    let p = |v: DVec3| world.transform_point3(o + v);
    let ring = |a: DVec3, b: DVec3, r: f64| -> Vec<[DVec3; 2]> {
        const N: usize = 24;
        (0..N)
            .map(|i| {
                let t = |k: usize| std::f64::consts::TAU * k as f64 / N as f64;
                let at = |k: usize| (a * t(k).cos() + b * t(k).sin()) * r;
                [p(at(i)), p(at(i + 1))]
            })
            .collect()
    };
    match look.shape {
        Shape::Circle => ring(DVec3::X, DVec3::Y, s.x),
        Shape::Sphere => {
            let mut out = ring(DVec3::X, DVec3::Y, s.x);
            out.extend(ring(DVec3::Y, DVec3::Z, s.x));
            out.extend(ring(DVec3::Z, DVec3::X, s.x));
            out
        }
        Shape::Cylinder => {
            let h = DVec3::Z * (s.z / 2.);
            let shift = |lines: Vec<[DVec3; 2]>, by: DVec3| -> Vec<[DVec3; 2]> {
                // The rings are drawn through `p`, so move them by a
                // world offset along the controller's Z.
                let by = world.transform_vector3(by);
                lines.into_iter().map(|[a, b]| [a + by, b + by]).collect()
            };
            let mut out = shift(ring(DVec3::X, DVec3::Y, s.x), h);
            out.extend(shift(ring(DVec3::X, DVec3::Y, s.x), -h));
            for side in [DVec3::X, DVec3::Y, -DVec3::X, -DVec3::Y] {
                let r = side * s.x;
                out.push([p(r - h), p(r + h)]);
            }
            out
        }
        Shape::Plane => {
            let (x, y) = (DVec3::X * (s.x / 2.), DVec3::Y * (s.y / 2.));
            let c = [x + y, -x + y, -x - y, x - y];
            (0..4).map(|i| [p(c[i]), p(c[(i + 1) % 4])]).collect()
        }
        Shape::Rhombus => {
            let (x, y) = (DVec3::X * s.x, DVec3::Y * s.y);
            let corners = [x, y, -x, -y];
            (0..4)
                .map(|i| [p(corners[i]), p(corners[(i + 1) % 4])])
                .collect()
        }
        Shape::Pyramid => {
            let (x, y, tip) = (DVec3::X * s.x, DVec3::Y * s.x, DVec3::Z * s.z);
            let c = [x + y, -x + y, -x - y, x - y];
            let mut out: Vec<[DVec3; 2]> = (0..4).map(|i| [p(c[i]), p(c[(i + 1) % 4])]).collect();
            out.extend(c.iter().map(|&v| [p(v), p(tip)]));
            out
        }
        Shape::Box => {
            let h = s / 2.;
            let corner = |i: usize| {
                DVec3::new(
                    if i & 1 == 0 { -h.x } else { h.x },
                    if i & 2 == 0 { -h.y } else { h.y },
                    if i & 4 == 0 { -h.z } else { h.z },
                )
            };
            let mut out = Vec::new();
            for a in 0..8usize {
                for bit in [1, 2, 4] {
                    if a & bit == 0 {
                        out.push([p(corner(a)), p(corner(a | bit))]);
                    }
                }
            }
            out
        }
    }
}
