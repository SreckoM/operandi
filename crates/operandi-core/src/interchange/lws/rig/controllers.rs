//! Reconstruct only complete controllers whose input space and options are
//! known. The shot retains every source key. Native rig evaluation supplies
//! the pose on a copy, so it cannot feed solved angles back into the IK.
use super::{Axes, ChannelKey, DVec3, Entry, Result, Scene, TRANSFORM_CHANNELS};
use crate::anim_curve::{Behavior, Curve, Slope};
use crate::animation::AnimChannel;
use crate::rig::Piece;
use crate::time_tick::Tick;
use std::collections::{BTreeMap, BTreeSet};

// LWSC 8 writes the options on each bone, including default values. These
// observations are parser state, never authority recovered from a native tag.
#[derive(Debug, Default)]
pub(super) struct Options {
    seen: BTreeSet<String>,
    pub(super) opaque: bool,
    target: bool,
}

impl Options {
    pub(super) fn read(&mut self, word: &str, value: &str) -> Result<()> {
        let expected = match word {
            "GoalStrength" | "UseIKChainValues" | "CtrlPosItemBlend" | "CtrlRotItemBlend"
            | "CtrlScaleItemBlend" => 1.,
            "IKFKBlending" | "IKInitCustomFrame" | "GoalObjective" | "IKSoft"
            | "IKSoftDistType" | "IKInitialState" | "SplineFlags" | "SplineFit" => 0.,
            "IKSoftMin" => 0.25,
            "IKSoftMax" => 0.75,
            "GoalObject" | "GoalItem" | "TargetItem" | "TargetObject" => {
                if !self.seen.insert("target".into()) {
                    return Err("Duplicate Layout goal or target".into());
                }
                self.target = matches!(word, "TargetItem" | "TargetObject");
                self.opaque |= matches!(word, "GoalItem" | "TargetObject");
                return Ok(());
            }
            ""
            | "FullTimeIK"
            | "PathAlignLookAhead"
            | "PathAlignMaxLookSteps"
            | "PathAlignReliableDist"
            | "BoneActive"
            | "BoneWeightMapName"
            | "BoneWeightMapOnly"
            | "BoneNormalization"
            | "BoneStrength"
            | "ScaleBoneStrength"
            | "BoneType"
            | "BoneRestLength" => return Ok(()),
            _ if word.ends_with("Controller") => return Ok(()),
            // Unknown records can constrain a single axis or change the solve.
            _ => {
                self.opaque = true;
                return Ok(());
            }
        };
        if !self.seen.insert(word.to_owned()) {
            return Err(format!("Duplicate Layout {word}"));
        }
        if value.starts_with("(envelope)") {
            self.opaque = true;
        } else {
            self.opaque |= super::finite(value)? != expected;
        }
        Ok(())
    }

    fn complete(&self) -> bool {
        !self.opaque
            && [
                "GoalStrength",
                "IKFKBlending",
                "IKInitialState",
                "UseIKChainValues",
            ]
            .iter()
            .all(|word| self.seen.contains(*word))
    }
}

/// An external controller on a rig owner or a goal changes the space the
/// solver reads. It cannot be inferred from the motion envelopes alone.
pub(in crate::interchange::lws) fn driven_item(word: &str, value: &str) -> bool {
    match word {
        "GoalItem" | "GoalObject" | "TargetItem" | "TargetObject" | "SplineControl" => {
            !matches!(value, "0" | "00000000")
        }
        "FullTimeIK" | "SplineFlags" => value != "0",
        "Plugin" => matches!(
            super::split(value).0,
            "ItemMotionHandler" | "ChannelHandler"
        ),
        _ => word.ends_with("Controller") && value != "0",
    }
}

struct Inputs<'a> {
    scene: &'a Scene,
    entries: BTreeMap<u32, &'a Entry>,
    ids: &'a BTreeMap<u32, u64>,
    axes: &'a Axes,
}

// A cubic cannot leave the convex hull of its four controls. Check the
// handles as well as values so a goal does not leave the supported plane
// or cross the pole between the authored keys.
fn within(curve: &Curve, accepts: impl Fn(f64) -> bool) -> bool {
    if curve.cycle || curve.pre != Behavior::Constant || curve.post != Behavior::Constant {
        return false;
    }
    if curve.keys.iter().any(|key| !accepts(key.value)) {
        return false;
    }
    curve.keys.windows(2).enumerate().all(|(i, pair)| {
        let (a, b) = (&pair[0], &pair[1]);
        if curve.stepped || b.slope_in == Slope::Stepped {
            return true;
        }
        let Some(ticks) = b.time.0.checked_sub(a.time.0) else {
            return false;
        };
        let third = Tick(ticks).seconds() / 3.;
        // Unit weights only. For weighted handles the native time solver
        // clamps the weights, so an unadjusted bound would be unsafe.
        let (outgoing, incoming) = curve.segment_slopes(i);
        a.weight_out == 1.
            && b.weight_in == 1.
            && accepts(a.value + outgoing * third)
            && accepts(b.value - incoming * third)
    })
}

type Plan = std::result::Result<Piece, &'static str>;

impl Inputs<'_> {
    fn fixed(&self, entry: &Entry) -> bool {
        let id = self.ids[&entry.lw];
        TRANSFORM_CHANNELS
            .iter()
            .all(|name| !self.scene.animation.is_animated(&ChannelKey::new(id, name)))
    }

    fn goal_axis(&self, e: &Entry, src: usize, test: impl Fn(f64) -> bool) -> bool {
        let (dest, sign) = self.axes.channel(src);
        let key = ChannelKey::new(self.ids[&e.lw], TRANSFORM_CHANNELS[dest]);
        match self.scene.animation.channels.get(&key) {
            Some(channel) if !channel.curve.is_empty() => {
                within(&channel.curve, |v| test(v * sign))
            }
            _ => e.channels[src].is_some_and(test),
        }
    }

    fn direction(&self, id: u64, root: &Entry, goal: &Entry, joints: &[&Entry]) -> Plan {
        let b = root.bone.as_ref().expect("skeleton member");
        // Captures 13 and 15 differ only in these two codes. Code 1
        // follows both angles. Code 2 did not aim at the target.
        if b.goal != Some(goal.lw)
            || b.ik == Some(true)
            || b.controllers.len() != 2
            || b.controllers.get("HController") != Some(&1)
            || b.controllers.get("PController") != Some(&1)
            || joints
                .iter()
                .any(|e| e.lw != root.lw && e.bone.as_ref().is_some_and(super::Bone::also_driven))
        {
            return Err("expected a root target controlling both heading and pitch");
        }
        let mut p = Piece::new(
            id,
            "direction",
            self.ids[&root.lw],
            vec![self.ids[&goal.lw]],
        );
        let (axis, sign) = self.axes.channel(2);
        let (up_axis, up_sign) = self.axes.channel(1);
        let mut up = DVec3::ZERO;
        up[up_axis] = up_sign;
        let mut forward = DVec3::ZERO;
        forward[axis] = sign;
        p.values.insert("axis".into(), axis as f64);
        p.values.insert("negative".into(), f64::from(sign < 0.));
        for (i, name) in ["up.X", "up.Y", "up.Z"].into_iter().enumerate() {
            p.values.insert(name.into(), up[i]);
        }
        // An axis permutation may map file-up to a different local axis
        // than the native direction piece's secondary axis. At zero HPB
        // the two bases must coincide, fixing a constant roll correction.
        let q = crate::rig_eval::aim_rotation(forward, up, &p).ok_or("invalid aim axis")?;
        p.values.insert("roll".into(), -q.to_scaled_axis()[axis]);
        Ok(p)
    }

    fn chain(&self, owner: u32, joints: &[&Entry], id: u64) -> Plan {
        let parent = self.entries[&owner];
        if parent.parent.is_some()
            || parent.slots.driven
            || !self.fixed(parent)
            || !plain(parent)
            || parent.slots.pivot_rotation.unwrap_or_default() != DVec3::ZERO
        {
            return Err("animated, scaled, rotated or controlled skeleton space");
        }
        if joints.iter().any(|e| {
            let b = e.bone.as_ref().expect("skeleton member");
            !b.options.complete() || !self.fixed(e) || !plain(e)
        }) {
            return Err("unsupported bone settings, limits, plug-ins or keyed joint motion");
        }
        let root = joints
            .iter()
            .copied()
            .find(|e| e.parent == Some(owner))
            .ok_or("missing root joint")?;
        let owner_origin = self
            .scene
            .world_matrix(self.ids[&owner])
            .map_err(|_| "missing owner")?
            .w_axis
            .truncate();
        let origin = DVec3::from_array(std::array::from_fn(|src| {
            let (dest, sign) = self.axes.channel(src);
            owner_origin[dest] * sign + root.channels[src].unwrap_or_default()
        }));
        let mut goals = joints.iter().filter_map(|e| {
            let b = e.bone.as_ref()?;
            Some((b, b.goal?))
        });
        let (control, target) = goals.next().ok_or("missing goal control")?;
        let goal = self
            .entries
            .get(&target)
            .copied()
            .ok_or("missing goal item")?;
        if goals.next().is_some()
            || goal.kind != super::super::OBJECT
            || goal.object.is_some()
            || goal.parent.is_some()
            || goal.slots.driven
            || !goal.has_order
            || !goal.has_motion
            || goal.pivot.unwrap_or_default() != DVec3::ZERO
            || goal.slots.pivot_rotation.unwrap_or_default() != DVec3::ZERO
            || !self.goal_axis(goal, 2, |z| z > origin.z)
        {
            return Err("expected one independent, unpivoted goal null in front of the chain");
        }
        if control.options.target {
            return self.direction(id, root, goal, joints);
        }
        if joints.len() != 3
            || !self.goal_axis(goal, 1, |y| y == origin.y)
            || !self.goal_axis(goal, 0, |x| x > origin.x)
        {
            return Err("expected a three-joint heading chain with a positive X, planar goal");
        }
        let child = |entry: &Entry| joints.iter().copied().find(|e| e.parent == Some(entry.lw));
        let mid = child(root).ok_or("missing middle joint")?;
        let tip = child(mid).ok_or("missing tip")?;
        let end = tip.bone.as_ref().expect("skeleton member");
        if end.goal != Some(goal.lw)
            || end.ik != Some(true)
            || !end.controllers.is_empty()
            || !["GoalObjective", "IKSoft", "IKSoftDistType"]
                .iter()
                .all(|word| end.options.seen.contains(*word))
            || !segment(root, mid)
            || !segment(mid, tip)
        {
            return Err("expected two straight heading controllers and a full-time position goal");
        }
        // Layout's measured straight chain bends to -X for a positive-X
        // goal. The native hint is in parent space, independent of world up.
        let mut p = Piece::new(
            id,
            crate::ik::TWO_BONE,
            self.ids[&root.lw],
            vec![self.ids[&goal.lw]],
        );
        p.names.insert("mid".into(), self.ids[&mid.lw].to_string());
        p.names.insert("end".into(), self.ids[&tip.lw].to_string());
        let (axis, sign) = self.axes.channel(0);
        p.values
            .insert(["bend.X", "bend.Y", "bend.Z"][axis].into(), -sign);
        Ok(p)
    }
}

fn plain(e: &Entry) -> bool {
    e.has_order
        && e.has_motion
        && e.channels.iter().all(Option::is_some)
        && e.channels[3..6] == [Some(0.); 3]
        && e.channels[6..] == [Some(1.); 3]
}

fn segment(joint: &Entry, child: &Entry) -> bool {
    // Avoid degenerate lengths in the native two-bone solver.
    const MIN_LENGTH: f64 = 1e-12;
    let b = joint.bone.as_ref().expect("skeleton member");
    b.controllers.len() == 1
        && b.controllers.get("HController") == Some(&3)
        && b.goal.is_none()
        && b.ik != Some(true)
        && child.channels[0..2] == [Some(0.); 2]
        && child.channels[2] == b.length
        && b.length.is_some_and(|n| n > MIN_LENGTH)
}

pub(super) fn install(
    scene: &mut Scene,
    entries: &[Entry],
    ids: &BTreeMap<u32, u64>,
    axes: &Axes,
    notes: &mut BTreeSet<String>,
) -> Result<()> {
    let mut groups = BTreeMap::<u32, Vec<&Entry>>::new();
    for e in entries {
        if let Some(b) = &e.bone
            && e.slots.driven
        {
            groups.entry(b.owner).or_default().push(e);
        }
    }
    if groups.is_empty() {
        return Ok(());
    }
    let inputs = Inputs {
        scene,
        entries: entries.iter().map(|e| (e.lw, e)).collect(),
        ids,
        axes,
    };
    let mut pieces = Vec::new();
    let mut next = scene.next_id;
    for (owner, joints) in groups {
        let p = match inputs.chain(owner, &joints, next) {
            Ok(p) => p,
            Err(reason) => {
                notes.insert(format!("Skeleton {owner:08X} uses keyed motion only ({reason}). IK and constraints remain in the source. Use sampled transforms for the solved pose"));
                continue;
            }
        };
        next = next
            .checked_add(1)
            .ok_or("Scene item identity budget exhausted")?;
        let description = if p.kind == crate::ik::TWO_BONE {
            "editable two-bone IK. Keep the goal in the heading plane, in front and on the positive X side"
        } else {
            "an editable direction constraint. Keep the target in front of the joint"
        };
        notes.insert(format!("Skeleton {owner:08X} approximated with {description}. Original controls remain in the source"));
        pieces.push(p);
    }
    for p in pieces {
        // Disable the solve in Setup. The bind channels then still describe
        // an undeformed rest pose even if the saved goal starts bent.
        let mut curve = Curve::default();
        curve.set(Tick::ZERO, 1.);
        let control = if p.kind == crate::ik::TWO_BONE {
            "blend"
        } else {
            "influence"
        };
        scene.animation.channels.insert(
            ChannelKey::new(p.id, control),
            AnimChannel { rest: 0., curve },
        );
        scene.animation.rig.pieces.push(p);
    }
    scene.next_id = next;
    if let Some(message) = crate::rig_eval::would_loop(scene) {
        return Err(message);
    }
    Ok(())
}
