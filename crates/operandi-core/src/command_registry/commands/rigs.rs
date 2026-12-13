//! Character rig commands (one section of `COMMANDS`, in table order).
use super::*;

pub(super) const COMMANDS: &[Entry] = &[
    // Character rigs (character_rig.rs, BEHAVIOR-ACS-FEATURES; after ACS
    // by Lukasz Pazera, MIT). ACS-00: each is reachable over MCP.
    script("operandi.acs.rigAdd", Items, "New Auto Rig (ACS-10, ACS-12): a rig root with the chosen preset’s guides in the Guide context, ready to fit to a character.")
        .on_editor(
            "Add a character rig with the chosen preset’s guides, height tall, standing at position facing +Z. One undo step; the rig is selected.",
            &[
            jopt("preset", "string", "biped (default: the ACS3 Biped), bipedGame, bipedUnreal, bipedAdv, retargetBiped, retargetBipedGame, retargetBipedUnreal (ACS3's Retarget Biped and its face-less variants), quadruped, rex, car (path-driven vehicle) or simpleBiped (the 15-guide biped of older scenes)."),
            jopt("name", "string", "The root’s name (defaults to the preset label)."),
            jopt("height", "number", "Reference size: the character's height in metres (default 1.8; use 5 for the Car preset's original scale)."),
            jopt("position", "string", "Where its feet stand, x,y,z (default 0,0,0)."),
        ],
            crate::character_rig_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.acs.rigAdd height:1.8"),
    script("operandi.acs.bind", Items, "Bind Meshes (ACS-41): binds meshes to the rig's bind skeleton in the Form context (Setup mode).")
        .on_editor(
            "Bind the meshes (items, default the selected meshes) to the rig's skeleton from its root joint, one undo step; the rig goes to the Form context. Takes operandi.skin.bind's options (type heat by default, falloff, segments, limitWeights, weightsPerVertex, minimumWeight, dualQuaternion).",
            &[
            jopt("rig", "integer", "The rig's root (default the selected rig, else the newest)."),
            jopt("items", "string", "Mesh item ids, comma separated (default the selected meshes)."),
            jopt("type", "string", "rigid, distance, visible or heat (default heat)."),
            jopt("falloff", "string", "low, medium (default) or high."),
            jopt("limitWeights", "boolean", "Keep at most weightsPerVertex joints a point (default false)."),
            jopt("weightsPerVertex", "integer", "1 to 8 (default 4)."),
            jopt("dualQuaternion", "boolean", "The skin blends by dual quaternions (default false)."),
        ],
            crate::rigging::acs3_bind_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.acs.bind type:distance"),
    // ACS3 bind tools (acs3_bind.rs; ACS3 by Lukasz Pazera, MIT).
    script("operandi.acs.meshAssign", Items, "Assign Bind Meshes (ACS-41, ACS3 rs.bind.assignMesh): puts meshes on the rig's list of bind meshes, to be bound later.")
        .on_editor(
            "Add the meshes (items, default the selected meshes) to the rig's bind meshes; rig items are refused. One undo step; Bind with nothing selected binds the ones not yet bound.",
            &[
            jopt("rig", "integer", "The rig's root (default the selected rig, else the newest)."),
            jopt("items", "string", "Mesh item ids, comma separated (default the selected meshes)."),
        ],
            crate::rigging::acs3_bind_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.acs.meshAssign"),
    script("operandi.acs.meshUnassign", Items, "Unassign Bind Meshes (ACS3 rs.bind.unassignMesh): takes meshes off the rig's list of bind meshes.")
        .on_editor(
            "Take the meshes (items, default the selected meshes) off the rig's bind meshes, one undo step. A bound mesh is refused unless autoUnbind, which unbinds it first (keeping its weight maps).",
            &[
            jopt("rig", "integer", "The rig's root (default the selected rig, else the newest)."),
            jopt("items", "string", "Mesh item ids, comma separated (default the selected meshes)."),
            jopt("autoUnbind", "boolean", "Unbind bound meshes first (default false)."),
        ],
            crate::rigging::acs3_bind_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.acs.meshUnassign autoUnbind:true"),
    script("operandi.acs.unbind", Items, "Unbind (ACS3 rs.unbind): removes the rig's skin from meshes, keeping their weight maps unless keepMaps is false.")
        .on_editor(
            "Unbind the meshes (items, default the selected meshes bound to the rig), one undo step in the Form context. keepMaps true (default) leaves the weight maps so Bind from Maps can bind again as it was.",
            &[
            jopt("rig", "integer", "The rig's root (default the selected rig, else the newest)."),
            jopt("items", "string", "Mesh item ids, comma separated (default the selected bound meshes)."),
            jopt("keepMaps", "boolean", "Keep the weight maps (default true)."),
        ],
            crate::rigging::acs3_bind_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.acs.unbind"),
    script("operandi.acs.bindFromMap", Items, "Bind from Maps (ACS-42, ACS3 rs.bind.map): binds meshes with the weight maps they already have, one joint per matching map.")
        .on_editor(
            "Bind the meshes (items, default the selected meshes) to the rig's joints using their own weight maps, one undo step in the Form context: each joint takes the map given in map, else the map named like the joint, else like its role (case ignored); empty maps and joints with no map are left out. operandi.acs.bindMap shows the matches first.",
            &[
            jopt("rig", "integer", "The rig's root (default the selected rig, else the newest)."),
            jopt("items", "string", "Mesh item ids, comma separated (default the selected meshes)."),
            jopt("map", "string", "role=map (or joint name=map) pairs, comma separated, for maps named otherwise; role= (empty) gives the joint no map."),
        ],
            crate::rigging::acs3_bind_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.acs.bindFromMap map:leg.L.thigh=LeftUpLeg"),
    script("operandi.acs.bindMap", Items, "Reads a mesh's bind map as JSON (ACS-42, UIC-163): each joint of the rig and the weight map Bind from Maps would give it.")
        .on_editor(
            "Read the bind map of item (default the selected mesh): rig, item, bound, and joints (role, joint id, name, map or null). map takes the same pairs as Bind from Maps.",
            &[
            jopt("rig", "integer", "The rig's root (default the selected rig, else the newest)."),
            jopt("item", "integer", "The mesh (default the selected one)."),
            jopt("map", "string", "role=map pairs to try first, comma separated."),
        ],
            crate::rigging::acs3_bind_commands::run,
        )
        .query()
        .quiet()
        .operandi()
        .example("operandi.acs.bindMap"),
    script("operandi.acs.bindCopy", Items, "Copy Bind (ACS3 rs.bind.copy): gives meshes another mesh's bind, for the joints whose weight maps they already have.")
        .on_editor(
            "Copy the skin of from (default the selected mesh bound to the rig) to the meshes (items, default the other selected meshes), one undo step in the Form context: each keeps only the joints whose weight map it has with some weight. They join the rig's bind meshes.",
            &[
            jopt("rig", "integer", "The rig's root (default the selected rig, else the newest)."),
            jopt("from", "integer", "The bound mesh to copy from (default the selected bound mesh)."),
            jopt("items", "string", "Mesh item ids, comma separated (default the other selected meshes)."),
        ],
            crate::rigging::acs3_bind_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.acs.bindCopy from:3 items:7"),
    script("operandi.acs.bindTransfer", Items, "Transfer Bind (ACS3 rs.bind.transfer): samples another mesh's weights onto meshes and binds them the same way.")
        .on_editor(
            "Sample the skin weight maps of from (default the selected mesh bound to the rig) onto the meshes (items, default the other selected meshes) in world space, then copy its bind, leaving out joints whose map came out empty; one undo step in the Form context. They join the rig's bind meshes.",
            &[
            jopt("rig", "integer", "The rig's root (default the selected rig, else the newest)."),
            jopt("from", "integer", "The bound mesh to transfer from (default the selected bound mesh)."),
            jopt("items", "string", "Mesh item ids, comma separated (default the other selected meshes)."),
            jopt("method", "string", "distance (nearest spot, default) or raycast (along each point's normal)."),
        ],
            crate::rigging::acs3_bind_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.acs.bindTransfer from:3 items:7"),
    script("operandi.acs.mirrorWeights", Items, "Mirror Weights (ACS-43, ACS3 rs.bind.mirrorWeights): one side's weights copied to the other across the rig's centre, left and right joints swapped.")
        .on_editor(
            "Rebuild the weights on the side away from from (default right) as the mirror image of that side across the rig root's YZ plane, one undo step in the Form context: a point takes, in each joint's map, the weight its mirror point has in the twin joint's map; centre joints mirror onto themselves. Meshes are items, default the selected meshes bound to the rig.",
            &[
            jopt("rig", "integer", "The rig's root (default the selected rig, else the newest)."),
            jopt("items", "string", "Mesh item ids, comma separated (default the selected bound meshes)."),
            jopt("from", "string", "right (default) or left: the side copied."),
            jopt("joints", "string", "Only these joint roles (and their twins), comma separated."),
            jopt("tolerance", "number", "How close a point must be to its mirror spot, in metres (default 0.0001)."),
            jopt("symmetry", "string", "position (default): mirror points by place; topology: by the mesh's connectivity, for a posed or uneven mesh whose sides are built alike."),
        ],
            crate::rigging::acs3_bind_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.acs.mirrorWeights from:right"),
    script("operandi.acs.optimize", Items, "Optimize Bind (ACS3 rs.bind.optimize): takes joints with no weight on a mesh out of its skin.")
        .on_editor(
            "Remove from the skins of the meshes (items, default the selected bound meshes, else every mesh bound to the rig) the joints whose weight map is missing or empty; the maps stay. One undo step in the Form context.",
            &[
            jopt("rig", "integer", "The rig's root (default the selected rig, else the newest)."),
            jopt("items", "string", "Mesh item ids, comma separated (default the selected bound meshes, else all)."),
        ],
            crate::rigging::acs3_bind_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.acs.optimize"),
    script("operandi.acs.selectDeforming", Items, "Select Deforming Joints (ACS3 rs.bind.selectDeforming): selects the joints that move a bound mesh.")
        .on_editor(
            "Select the joints of the rig with some weight on item (default the selected mesh), one undo step.",
            &[
            jopt("rig", "integer", "The rig's root (default the selected rig, else the newest)."),
            jopt("item", "integer", "The bound mesh (default the selected one)."),
        ],
            crate::rigging::acs3_bind_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.acs.selectDeforming"),
    // ACS3 attachments and resolutions (acs3_attach.rs; ACS3 by Lukasz Pazera, MIT).
    script("operandi.acs.rigidAttach", Items, "Attach Rigid Meshes (ACS-41, ACS3 rigid meshes): items follow one joint of the rig rigidly, keeping where they are.")
        .on_editor(
            "Attach the items (default the selected items that aren't the rig's) to joint (an id or role, default the last selected joint) with a Transform constraint holding their rest offset, one undo step in the Form context. An item attached before moves to the new joint.",
            &[
            jopt("rig", "integer", "The rig's root (default the selected rig, else the newest)."),
            jopt("items", "string", "Item ids, comma separated (default the selected items)."),
            jopt("joint", "string", "The joint: an id or a role such as head.C.base (default the last selected joint)."),
        ],
            crate::rigging::acs3_attach_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.acs.rigidAttach joint:head.C.base"),
    script("operandi.acs.mergeRigid", Items, "Merge Rigid Meshes (ACS3 mergeRigidOrProxyMesh): rigid meshes become part of a bound mesh, each weighted fully to its joint.")
        .on_editor(
            "Merge rigid meshes into a mesh bound to the rig, one undo step in the Form context: each one's polygons are added to it with full weight in its joint's map (the joint joins the skin if it wasn't in it), so it moves as before; the merged rigid meshes are deleted.",
            &[
            jopt("rig", "integer", "The rig's root (default the selected rig, else the newest)."),
            jopt("items", "string", "Rigid mesh ids, comma separated (default the selected rigid meshes, else all of the rig's)."),
            jopt("into", "integer", "The bound mesh to merge into (default the shown resolution's first bound bind mesh)."),
        ],
            crate::rigging::acs3_attach_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.acs.mergeRigid"),
    script("operandi.acs.detach", Items, "Detach from Rig (ACS3 detachItem): rigid meshes or proxies stop following the rig and stay where they are.")
        .on_editor(
            "Detach the items (default the selected items) from the rig, one undo step in the Form context; each keeps its place.",
            &[
            jopt("rig", "integer", "The rig's root (default the selected rig, else the newest)."),
            jopt("items", "string", "Item ids, comma separated (default the selected items)."),
        ],
            crate::rigging::acs3_attach_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.acs.detach"),
    script("operandi.acs.proxyAutoSetup", Items, "Bind Proxies (ACS-41, ACS3 rs.bind.proxyAutoSetup): each bound mesh cut into one rigid piece per joint by its weights, in a new resolution.")
        .on_editor(
            "Cut each bound bind mesh (of the current resolution) into one mesh per joint (a polygon goes to the joint with the most weight on its points), attach each to its joint as a proxy, put them in a new resolution name and show it; one undo step in the Form context. The first time, the bind meshes go in a Default resolution.",
            &[
            jopt("rig", "integer", "The rig's root (default the selected rig, else the newest)."),
            jopt("name", "string", "The new resolution (default Proxy)."),
        ],
            crate::rigging::acs3_attach_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.acs.proxyAutoSetup"),
    script("operandi.acs.boxProxyAutoSetup", Items, "Box Proxies (ACS3 rs.bind.boxProxyAutoSetup): a box along each bone, following its joint, in a new resolution.")
        .on_editor(
            "Make a box along each joint's bone to its first child joint, 0.3 of its length across, attach it to the joint as a proxy, put them in a new resolution name and show it; one undo step in the Form context.",
            &[
            jopt("rig", "integer", "The rig's root (default the selected rig, else the newest)."),
            jopt("name", "string", "The new resolution (default Box Proxy)."),
        ],
            crate::rigging::acs3_attach_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.acs.boxProxyAutoSetup"),
    script("operandi.acs.resolutionAdd", Items, "Add Resolution (ACS-13, ACS3 rs.bind.addResolution): a named set of meshes shown together.")
        .on_editor(
            "Add resolution name holding the meshes (items, default the selected meshes), one undo step.",
            &[
            jopt("rig", "integer", "The rig's root (default the selected rig, else the newest)."),
            jreq("name", "string", "The resolution's name."),
            jopt("items", "string", "Mesh item ids, comma separated (default the selected meshes)."),
        ],
            crate::rigging::acs3_attach_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.acs.resolutionAdd name:High"),
    script("operandi.acs.resolutionRemove", Items, "Remove Resolution (ACS3 rs.bind.removeResolution); its meshes stay.")
        .on_editor(
            "Remove resolution name, one undo step; if it was shown, every mesh shows.",
            &[
            jopt("rig", "integer", "The rig's root (default the selected rig, else the newest)."),
            jreq("name", "string", "The resolution's name."),
        ],
            crate::rigging::acs3_attach_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.acs.resolutionRemove name:Proxy"),
    script("operandi.acs.resolutionRename", Items, "Rename Resolution (ACS3 rs.bind.renameResolution).")
        .on_editor(
            "Rename resolution name to newName, one undo step.",
            &[
            jopt("rig", "integer", "The rig's root (default the selected rig, else the newest)."),
            jreq("name", "string", "The resolution's name."),
            jreq("newName", "string", "Its new name."),
        ],
            crate::rigging::acs3_attach_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.acs.resolutionRename name:Proxy newName:Low"),
    script("operandi.acs.resolutionSet", Items, "Switch Resolution (ACS-13, ACS3 rs.bind.switchResolution): shows one resolution's meshes and hides the others'.")
        .on_editor(
            "Show resolution name: meshes in other resolutions hide, meshes in none always show; no name shows every mesh. One undo step.",
            &[
            jopt("rig", "integer", "The rig's root (default the selected rig, else the newest)."),
            jopt("name", "string", "The resolution (none: show every mesh)."),
        ],
            crate::rigging::acs3_attach_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.acs.resolutionSet name:Proxy"),
    script("operandi.acs.resolutionAssign", Items, "Add to Resolution (ACS3 addToResolution): meshes join a resolution.")
        .on_editor(
            "Add the meshes (items, default the selected meshes) to resolution name, one undo step.",
            &[
            jopt("rig", "integer", "The rig's root (default the selected rig, else the newest)."),
            jreq("name", "string", "The resolution's name."),
            jopt("items", "string", "Mesh item ids, comma separated (default the selected meshes)."),
        ],
            crate::rigging::acs3_attach_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.acs.resolutionAssign name:High"),
    script("operandi.acs.resolutionUnassign", Items, "Take out of Resolution (ACS3 removeFromResolution): meshes leave a resolution.")
        .on_editor(
            "Take the meshes (items, default the selected meshes) out of resolution name, one undo step.",
            &[
            jopt("rig", "integer", "The rig's root (default the selected rig, else the newest)."),
            jreq("name", "string", "The resolution's name."),
            jopt("items", "string", "Mesh item ids, comma separated (default the selected meshes)."),
        ],
            crate::rigging::acs3_attach_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.acs.resolutionUnassign name:High"),
    script("operandi.acs.build", Items, "Build Skeleton / Apply Guides (ACS-32, ACS-40): the bind skeleton snaps to the guides, made the first time.")
        .on_editor(
            "Build the rig's bind skeleton from its guides under a Skeleton group, or move the existing joints onto the guides, one undo step in Setup mode. Joints keep their ids, so bound meshes keep their weights; joints a lower option count drops are deleted unless a mesh is bound to them.",
            &[jopt("rig", "integer", "The rig's root (default the selected rig, else the newest).")],
            crate::character_rig_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.acs.build"),
    script("operandi.acs.context", Items, "Rig context (ACS-01, ACS-02): Assemble, Guide, Meshes, Form or Animate; sets what the rig shows. Not an undo step.")
        .on_editor(
            "Switch the rig's context: guide shows only its guides, the others its skeleton; every context but animate is Setup mode. A view state saved with the scene: not an undo step.",
            &[
            jopt("rig", "integer", "The rig's root (default the selected rig, else the newest)."),
            jreq("context", "string", "assembly, guide, meshes, form or animate."),
        ],
            crate::character_rig_commands::run,
        )
        .ui()
        .operandi()
        .example("operandi.acs.context context:form"),
    script("operandi.acs.controllerMove", Items, "Move Controller (ACS3 port phase 2): an Auto Rig controller moves by a world offset; the joints it drives follow, and Lower and Upper bend the spline spine.")
        .on_editor(
            "Move one of the rig's controllers by offset (a world x,y,z), one undo step. The joints it drives follow; moving the spine's Lower (spine.C.lower) or Upper (spine.C.upper) controller bends the vertebrae between them. Controllers show and pick in the Animate context.",
            &[
            jopt("rig", "integer", "The rig's root (default the selected rig, else the newest)."),
            jreq("controller", "string", "The controller's id, the role of the joint it drives (spine.C.chest), or spine.C.lower / spine.C.upper."),
            jreq("offset", "string", "The world move x,y,z."),
        ],
            crate::character_rig_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.acs.controllerMove controller:spine.C.upper offset:0.1,0,0"),
    script("operandi.acs.controllerScale", Items, "Scale Controller (ACS3 port phase 2): an Auto Rig controller's scale; a Stretch controller's Z scale lengthens its part and its X and Y scale squash it.")
        .on_editor(
            "Set one of the rig's controllers' scale (a number, or x,y,z in its own axes), one undo step. On a Stretch controller (leg.L.stretch, arm.R.stretch, neck.C.stretch, head.C.stretch, root.C.stretch, spine.C.hipsStretch, spine.C.chestStretch) Z lengthens the part's bones and X and Y squash their thickness; Root Stretch scales the whole rig.",
            &[
            jopt("rig", "integer", "The rig's root (default the selected rig, else the newest)."),
            jreq("controller", "string", "The controller's id or role (leg.L.stretch)."),
            jreq("scale", "string", "The scale: one number for all three axes, or x,y,z."),
        ],
            crate::character_rig_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.acs.controllerScale controller:leg.L.stretch scale:1,1,1.2"),
    script("operandi.acs.controllerTurn", Items, "Turn Controller (ACS3 port phase 2): an Auto Rig FK controller turns about a world axis through its centre; its joints follow.")
        .on_editor(
            "Turn one of the rig's controllers by angle (radians) about axis (a world direction, default 0,0,1) through its own centre, one undo step. The joint it drives, and the joints under that one, follow. Controllers show and pick in the Animate context.",
            &[
            jopt("rig", "integer", "The rig's root (default the selected rig, else the newest)."),
            jreq("controller", "string", "The controller's id, the role of the joint it drives (arm.L.forearm), or spine.C.lower / spine.C.upper."),
            jopt("axis", "string", "The world axis x,y,z to turn about (default 0,0,1)."),
            jreq("angle", "number", "How far to turn, in radians."),
        ],
            crate::character_rig_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.acs.controllerTurn controller:arm.L.forearm axis:0,0,1 angle:0.5"),
    script("operandi.acs.ikfk", Items, "Switch IK/FK (ACS3 port phase 2): an Auto Rig arm or leg switches between IK and FK, matching so it doesn't jump.")
        .on_editor(
            "Switch an arm or leg of the rig between IK and FK, one undo step. With match on (the default) the controllers being switched to first take the limb's current pose: FK controllers copy the IK pose, or the IK hand (or reverse foot) and pole move to the FK pose. In the Animate context only the active mode's controllers show.",
            &[
            jopt("rig", "integer", "The rig's root (default the selected rig, else the newest)."),
            jopt("limb", "string", "Limb module id, such as arm.L, leg.R, or frontLeg.L (defaults to the selected controller’s limb)."),
            jopt("to", "string", "ik, fk or toggle (default toggle)."),
            jopt("match", "boolean", "Match the pose before switching (default true)."),
        ],
            crate::rigging::acs3_quad_leg::switch,
        )
        .undo()
        .operandi()
        .example("operandi.acs.ikfk limb:arm.L to:ik"),
    script("operandi.acs.panelSet", Items, "Set Panel Channel (ACS3 port phase 2): one of an Auto Rig panel controller's channels: IK/FK blend, auto stepped blending, IK stretching, soft IK, twist (auto, minimum, maximum, manual), isolate orientation, spine stretch, show controllers, cycle mode.")
        .on_editor(
            "Set a channel of one of the rig's panel controllers, one undo step, keyed per Auto Key like any user channel. Leg and Arm panels: IKFKBlend, AutoSteppedBlending, IKStretching, SoftIK, IsolateOrientation, Thigh/Shin/Arm/Forearm AutoTwist and ManualTwist, MinimumTwist and MaximumTwist. Spine: StretchAmount, IsolateOrientation. Head and Eyes: Targeting, SteppedBlending, PinToTarget, TargetStretchAmount, IsolateOrientation. Shoulders: Targeting, PinToTarget, AutoStretchAmount. Base: CycleMode. Neck and fingers: IsolateOrientation, IndControllersVisible. Car Body: Offset, FrontWheelsPathOffset, EnableAutoBanking, AutoBankingStrength, MaximumAutoBankingAngle.",
            &[
            jopt("rig", "integer", "The rig's root (default the selected rig, else the newest)."),
            jreq("panel", "string", "The panel: its part (leg.L, arm.R, spine, neck, head, eyes, shoulder.L, base, thumb.L ...), its role (leg.L.panel) or its id."),
            jreq("channel", "string", "The channel's name (IKStretching)."),
            jreq("value", "string", "The value: a number (0..1 for amounts), or true/false for IndControllersVisible."),
        ],
            crate::character_rig_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.acs.panelSet panel:leg.L channel:IKStretching value:1"),
    script("operandi.acs.animSpace", Items, "Animation Space (ACS3 port phase 2): an Auto Rig controller's space is Fixed (it follows its parent) or Dynamic (a Space Switcher picks what it follows).")
        .on_editor(
            "Set a controller's Animation Space, one undo step made in Setup. Dynamic adds a Space Switcher whose spaces are World and Default (the controller's parent), on Default, so nothing moves; Fixed removes the switcher and its keys. Build Skeleton makes the IK hands, reverse feet and pole vectors Dynamic.",
            &[
            jopt("rig", "integer", "The rig's root (default the selected rig, else the newest)."),
            jopt("controller", "string", "The controller: its id or role (arm.L.ikHand); default the first selected controller."),
            jopt("space", "string", "fixed, dynamic or toggle (default toggle)."),
        ],
            crate::rigging::acs3_space_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.acs.animSpace controller:arm.L.ikHand space:dynamic"),
    script("operandi.acs.spaceSet", Items, "Switch Space (ACS3 port phase 2): a Dynamic Auto Rig controller follows World, its Default parent or an added parent from now on, without moving.")
        .on_editor(
            "Switch a Dynamic controller's space, one undo step. The switch is compensated: the controller stays where it is and follows the new space from then on. When the space is Animated the switch is keyed (stepped) at the current frame, so earlier frames keep the old space.",
            &[
            jopt("rig", "integer", "The rig's root (default the selected rig, else the newest)."),
            jopt("controller", "string", "The controller: its id or role (arm.L.ikHand); default the first selected controller."),
            jreq("space", "string", "world, default, a space number (0 World, 1 Default, 2 and up the added parents) or an added parent's name."),
        ],
            crate::rigging::acs3_space_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.acs.spaceSet controller:arm.L.ikHand space:world"),
    script("operandi.acs.spaceAdd", Items, "Add Space (ACS3 port phase 2): a Dynamic Auto Rig controller gets another item to follow and switches to it without moving.")
        .on_editor(
            "Add a parent to a Dynamic controller's spaces and switch to it, one undo step, compensated (keyed when Animated). With no parent given, the item selected after the controller is the new parent. A parent it has already is just switched to.",
            &[
            jopt("rig", "integer", "The rig's root (default the selected rig, else the newest)."),
            jopt("controller", "string", "The controller: its id or role (arm.L.ikHand); default the first selected controller."),
            jopt("parent", "string", "The new space: an item id, an item name or a controller role (default the item selected after the controller)."),
        ],
            crate::rigging::acs3_space_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.acs.spaceAdd controller:arm.L.ikHand parent:Cup"),
    script("operandi.acs.spaceRemove", Items, "Remove Space (ACS3 port phase 2): the added space a Dynamic Auto Rig controller follows now is removed; World and Default stay.")
        .on_editor(
            "Remove the space a Dynamic controller follows now, one undo step. World and Default can't be removed. When the space is Animated, the keys that chose it go and later choices renumber; otherwise the controller goes back to Default without moving.",
            &[
            jopt("rig", "integer", "The rig's root (default the selected rig, else the newest)."),
            jopt("controller", "string", "The controller: its id or role (arm.L.ikHand); default the first selected controller."),
        ],
            crate::rigging::acs3_space_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.acs.spaceRemove controller:arm.L.ikHand"),
    script("operandi.acs.spaceDefault", Items, "Change Default Space (ACS3 port phase 2): a Dynamic Auto Rig controller's Default space becomes another item.")
        .on_editor(
            "Make an item the Default space of a controller, one undo step made in Setup. The Space Switcher is made again with that item as Default (added spaces and the switcher's keys go), on Default, and the controller doesn't move.",
            &[
            jopt("rig", "integer", "The rig's root (default the selected rig, else the newest)."),
            jopt("controller", "string", "The controller: its id or role (arm.L.ikHand); default the first selected controller."),
            jopt("parent", "string", "The new Default: an item id, an item name or a controller role (default the item selected after the controller)."),
        ],
            crate::rigging::acs3_space_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.acs.spaceDefault controller:leg.L.pole parent:leg.L.ikHeel"),
    script("operandi.acs.spaceAnimated", Items, "Animated Space (ACS3 port phase 2): a Dynamic Auto Rig controller's space switches become keys, or its space animation is removed.")
        .on_editor(
            "Turn a Dynamic controller's space animation on or off, one undo step. On keys the Space Switcher at frame 0 (stepped), so every later switch is keyed and earlier frames keep their space. Off removes the switcher's keys and puts it back to its setup values (Default).",
            &[
            jopt("rig", "integer", "The rig's root (default the selected rig, else the newest)."),
            jopt("controller", "string", "The controller: its id or role (arm.L.ikHand); default the first selected controller."),
            jopt("on", "boolean", "true, false or toggle (default toggle)."),
        ],
            crate::rigging::acs3_space_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.acs.spaceAnimated controller:arm.L.ikHand on:true"),
    script("operandi.acs.guideFit", Items, "Fit Guides to Mesh (ACS-34): the rig takes the mesh's height and place, and each guide moves into the middle of its limb.")
        .on_editor(
            "Fit the rig's guides to a character mesh (mesh, default the selected mesh), one undo step: the rig stands on the mesh's floor at its centre, its reference size becomes the mesh's height and the guides go to their places; with embed (default true) each guide moves into the middle of the mesh where it is (limb centres, head top, finger and toe tips). Best on a T-pose character facing +Z.",
            &[
            jopt("rig", "integer", "The rig's root (default the selected rig, else the newest)."),
            jopt("mesh", "integer", "The character's mesh item (default the selected mesh)."),
            jopt("embed", "boolean", "Move guides into the mesh (default true)."),
        ],
            crate::character_rig_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.acs.guideFit embed:true"),
    script("operandi.acs.guideMirror", Items, "Mirror Guides (ACS-21): one side's guides copied to the other, mirrored across the rig's centre.")
        .on_editor(
            "Mirror the guides from one side to the other across the rig root's centre plane, one undo step. Centre guides go onto the plane.",
            &[
            jopt("rig", "integer", "The rig's root (default the selected rig, else the newest)."),
            jopt("from", "string", "left (default) or right."),
        ],
            crate::character_rig_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.acs.guideMirror from:left"),
    script("operandi.acs.guideMove", Items, "Moves a guide (ACS-30, ACS-31): with guide symmetry on, its twin on the other side follows mirrored.")
        .on_editor(
            "Move a guide (an id or a role such as leg.L.shin) to a world position, one undo step; its child guides move with it. With symmetry on, the other side's twin follows and a centre guide stays on the centre plane.",
            &[
            jopt("rig", "integer", "The rig's root (default the selected rig, else the newest)."),
            jreq("guide", "string", "The guide's id or role."),
            jreq("position", "string", "World position x,y,z."),
        ],
            crate::character_rig_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.acs.guideMove guide:leg.L.shin position:0.15,0.56,-0.03"),
    script("operandi.acs.guideReset", Items, "Reset Guides: every guide back to the Biped's proportions at the rig's reference size; deleted guides come back.")
        .on_editor(
            "Put the rig's guides back at the Biped template for its reference size, relative to the root, one undo step. Guides deleted by hand are made again.",
            &[jopt("rig", "integer", "The rig's root (default the selected rig, else the newest).")],
            crate::character_rig_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.acs.guideReset"),
    script("operandi.acs.options", Items, "Rig options (ACS-11, ACS-22): vertebrae, neck and twist joint counts, guide symmetry and reference size; a built skeleton rebuilds.")
        .on_editor(
            "Set the rig's options, one undo step: spine (vertebrae: 2-15 on the ACS3 Biped, 1-8 on the Simple Biped), neck (1-4), upperArmTwist, forearmTwist, thighTwist, shinTwist (twist joints, both sides: 0-15, or 0-4 on the Simple Biped), symmetry (guide symmetry) and referenceSize (scales the guides about the root). A built skeleton rebuilds to the new counts.",
            &[
            jopt("rig", "integer", "The rig's root (default the selected rig, else the newest)."),
            jopt("spine", "string", "Vertebrae between the spine root and the chest (default 3), each with its own guide on the ACS3 Biped; more or fewer steps it, as for the other counts."),
            jopt("neck", "string", "Neck joints, 1 to 4 (default 1)."),
            jopt("upperArmTwist", "string", "Upper arm twist joints (ACS3 Biped default 2)."),
            jopt("forearmTwist", "string", "Forearm twist joints (default 2)."),
            jopt("thighTwist", "string", "Thigh twist joints (default 2)."),
            jopt("shinTwist", "string", "Shin twist joints (default 1)."),
            jopt("symmetry", "string", "Guide symmetry (ACS-31): true, false or toggle."),
            jopt("referenceSize", "number", "The character's height in metres; guides scale to it."),
        ],
            crate::character_rig_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.acs.options spine:4"),
    script("operandi.acs.query", Items, "Reads the scene's character rigs as JSON (UIC-163): context, options, modules, guides, joints, controllers, the spline spine's items, controller spaces, bound meshes and retargeting.")
        .on_editor(
            "Read rigs as JSON: root, name, preset, context, symmetry, referenceSize, options, modules (with their guides), guides, joints, controllers and spineRig (role, id, name, side, parent, world position, and posed: where the rig puts it now), panels (role, id and each channel's value), stretchScale (each stretch controller's scale), spaces (each Dynamic controller's role, switcher, current space, its spaces World, Default and added ones, and whether it is animated), boundMeshes, bindMeshes (id, name, bound) attach (attachments, resolutions and the shown resolution) and retarget (source, sourceName and links: role, controller, source, sourceName). rig limits it to one.",
            &[jopt("rig", "integer", "Only this rig.")],
            crate::character_rig_commands::run,
        )
        .query()
        .quiet()
        .operandi()
        .example("operandi.acs.query"),
    script("operandi.acs.retargetInit", Items, "Initialize Retargeting (ACS3 port phase 3): picks the skeleton whose motion the rig takes, and links its joints to the rig's controllers by name.")
        .on_editor(
            "Set the rig's retarget source to source (the root of another skeleton, default the selected item) and, unless autoLink is false, link its joints to the controllers by ACS3's name map (mixamorig:LeftArm, LeftUpLeg, lShldr ...; the source root drives the Root controller). Needs an ACS3 Biped with its skeleton built. One undo step.",
            &[
            jopt("rig", "integer", "The rig's root (default the selected rig, else the newest)."),
            jopt("source", "integer", "The source skeleton's root item (default the selected item)."),
            jopt("autoLink", "boolean", "Link joints to controllers by name (default true)."),
        ],
            crate::rigging::acs3_retarget_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.acs.retargetInit source:42"),
    script("operandi.acs.retargetAutoLink", Items, "Auto Link (ACS3 Add Links): links the source skeleton's joints to the rig's controllers by name again.")
        .on_editor(
            "Replace the rig's retarget links with ACS3's name matches on its source skeleton. One undo step.",
            &[
            jopt("rig", "integer", "The rig's root (default the selected rig, else the newest)."),
        ],
            crate::rigging::acs3_retarget_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.acs.retargetAutoLink"),
    script("operandi.acs.retargetLink", Items, "Link Controller (retargeting): one controller follows one source joint, or no longer follows any.")
        .on_editor(
            "Link controller (an id or a role such as arm.L.forearm) to source joint source (an item in the source skeleton; none unlinks it). A source joint drives one controller, so its old link goes. One undo step.",
            &[
            jopt("rig", "integer", "The rig's root (default the selected rig, else the newest)."),
            jreq("controller", "string", "The controller: an item id or a role (arm.L.forearm, root.C.main)."),
            jreq("source", "string", "A joint of the source skeleton (item id), or none."),
        ],
            crate::rigging::acs3_retarget_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.acs.retargetLink controller:arm.L.hand source:57"),
    script("operandi.acs.retargetClearLinks", Items, "Clear Links (ACS3): removes every retarget link; the source skeleton stays picked.")
        .on_editor(
            "Remove every retarget link of the rig. One undo step.",
            &[
            jopt("rig", "integer", "The rig's root (default the selected rig, else the newest)."),
        ],
            crate::rigging::acs3_retarget_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.acs.retargetClearLinks"),
    script("operandi.acs.retargetBake", Items, "Bake Retargeting (ACS3): keys the linked controllers on every frame so the rig moves like the source skeleton.")
        .on_editor(
            "Key the rig's linked controllers on every frame from from to to (default the current range): each takes its source joint's turn since the rest pose (world space), and the Root controller puts the hips where the source's root goes, scaled by hip height; with solve fullBody (the default) the arms and legs then bend so the feet follow the source's (scaled the same) and the hands reach as far as the source's. Rotation keys on every linked controller and position keys on the Root only; those channels' old keys go. The arms and legs switch to FK. One undo step.",
            &[
            jopt("rig", "integer", "The rig's root (default the selected rig, else the newest)."),
            jopt("from", "integer", "First frame (default the current range's start)."),
            jopt("to", "integer", "Last frame (default the current range's end)."),
            jopt("solve", "string", "fullBody (default: then the arms and legs bend so the hands and feet reach the source's) or rotations (turns only)."),
        ],
            crate::rigging::acs3_retarget_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.acs.retargetBake from:0 to:120"),
    script("operandi.acs.retargetReduceKeys", Items, "Reduce Keys (ACS3): thins out the keys a retarget bake made while the motion stays within a tolerance.")
        .on_editor(
            "Remove keys from the channels a retarget bake writes wherever the curve stays within tolerance of every original key (default 0.0017: 0.1 degree, 0.1 mm). One undo step.",
            &[
            jopt("rig", "integer", "The rig's root (default the selected rig, else the newest)."),
            jopt("tolerance", "number", "Largest change allowed, radians or metres (default 0.0017)."),
        ],
            crate::rigging::acs3_retarget_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.acs.retargetReduceKeys tolerance:0.005"),
    script("operandi.acs.retargetCleanUp", Items, "Clean Up Retargeting (ACS3): forgets the source skeleton and its links; baked keys stay.")
        .on_editor(
            "Remove the rig's retargeting (source and links). Baked keys stay. One undo step.",
            &[
            jopt("rig", "integer", "The rig's root (default the selected rig, else the newest)."),
        ],
            crate::rigging::acs3_retarget_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.acs.retargetCleanUp"),
    script("operandi.acs.retargetMapSave", Items, "Save Retarget Map (ACS3 retarget map file): writes the links to a file, controller to source joint name.")
        .on_editor(
            "Write the rig's retarget links to filename as JSON: each controller role with its source joint's name. Changes nothing in the scene.",
            &[
            jopt("rig", "integer", "The rig's root (default the selected rig, else the newest)."),
            jreq("filename", "string", "The map file to write (.json)."),
        ],
            crate::rigging::acs3_retarget_commands::run,
        )
        .side_effect()
        .operandi()
        .example("operandi.acs.retargetMapSave filename:/tmp/mixamo.json"),
    script("operandi.acs.retargetMapLoad", Items, "Load Retarget Map (ACS3 retarget map file): links the controllers to the source joints a map file names.")
        .on_editor(
            "Read a retarget map file and link each controller it names to the source joint of that name (exactly, else by ACS3's name key). Replaces the rig's links. One undo step.",
            &[
            jopt("rig", "integer", "The rig's root (default the selected rig, else the newest)."),
            jreq("filename", "string", "The map file to read."),
        ],
            crate::rigging::acs3_retarget_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.acs.retargetMapLoad filename:/tmp/mixamo.json"),
    // The Retarget Biped's retarget skeleton (acs3_retarget_skeleton.rs; ACS3 by Lukasz Pazera, MIT).
    script("operandi.acs.retargetSkeletonAttach", Items, "Attach Retarget Skeleton (ACS3 Retargeting module, RB-06): the Retarget Biped's controllers take the turns of its retarget skeleton, by the Retargeting panel's weights.")
        .on_editor(
            "Attach the rig's retarget skeleton, one undo step in the Form context: each mapped controller turns by its retarget joint's turn away from rest (the Root also moves with it), times the Retargeting panel's Blending and the part's weight; the controllers keep their own keys on top. Attaching again measures rest anew.",
            &[jopt("rig", "integer", "The rig's root (default the selected rig, else the newest).")],
            crate::rigging::acs3_retarget_skeleton_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.acs.retargetSkeletonAttach"),
    script("operandi.acs.retargetSkeletonDetach", Items, "Detach Retarget Skeleton (ACS3 Retargeting module, RB-06): the controllers stop following the retarget skeleton.")
        .on_editor(
            "Detach the rig's retarget skeleton, one undo step in the Form context: the controllers go back to their own keys only.",
            &[jopt("rig", "integer", "The rig's root (default the selected rig, else the newest).")],
            crate::rigging::acs3_retarget_skeleton_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.acs.retargetSkeletonDetach"),
    script("operandi.acs.presetSave", Items, "Save Rig Preset (ACS3 Save Guide / Save Pose / Save Action): writes the rig's guide, pose or action to a .rigpreset file.")
        .on_editor(
            "Write a preset of kind guide (every guide's channels and the reference size), pose (the selected controllers' channels, or all controllers' when none is selected) or action (every keyed controller channel's curve) to filename. Changes nothing in the scene.",
            &[
            jopt("rig", "integer", "The rig's root (default the selected rig, else the newest)."),
            jreq("kind", "string", "guide, pose or action."),
            jreq("filename", "string", "The .rigpreset file to write."),
        ],
            crate::rigging::acs3_preset_commands::run,
        )
        .side_effect()
        .operandi()
        .example("operandi.acs.presetSave kind:pose filename:/tmp/wave.rigpreset"),
    script("operandi.acs.presetLoad", Items, "Load Rig Preset (ACS3 apply preset): puts a guide, pose or action preset on the rig.")
        .on_editor(
            "Load a .rigpreset file (or an ACS3 pose or action .lxp, matched to the controllers by name) onto the rig, one undo step. A guide preset places the guides (Setup mode) and sets the reference size; a pose preset sets and keys the controllers at the current time, mirrored when mirror is true (auto: when a one-sided pose loads onto a selected controller of the other side); an action preset replaces its channels' curves.",
            &[
            jopt("rig", "integer", "The rig's root (default the selected rig, else the newest)."),
            jreq("filename", "string", "The .rigpreset (or ACS3 .lxp pose or action) file to read."),
            jopt("mirror", "string", "Pose presets: auto (default), true or false."),
        ],
            crate::lxo::acs3_lxp_presets::run,
        )
        .undo()
        .operandi()
        .example("operandi.acs.presetLoad filename:/tmp/wave.rigpreset mirror:true"),
    // Muscles (muscle.rs, muscle_commands.rs; spec muscles-2026-11-28).
    // Operandi's own names. MU-24: each is reachable over MCP.
    script("operandi.muscle.add", Items, "Add Muscle (MU-16): a new mesh item whose Mesh Stack is a Muscle step, a capsule between two items that bulges as they come together.")
        .on_editor(
            "Add a muscle: a mesh item with a Muscle step running from start to end (any two items; default the first two selected, or two new locators 30 cm apart when nothing is selected). Its Rest Length is their distance now. One undo step; the muscle is selected.",
            &[
            jopt("start", "integer", "The item the muscle starts at (default the first selected item)."),
            jopt("end", "integer", "The item it ends at (default the second selected item)."),
        ],
            crate::muscle_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.muscle.add start:4 end:5"),
    script("operandi.muscle.addArmMuscles", Items, "Add Arm Muscles (MU-40): a bicep and a tricep on each arm of an ACS3 Biped, attached to every mesh bound to the rig.")
        .on_editor(
            "Add a bicep and a tricep to each arm of an ACS3 Biped whose skeleton is built, in a Muscles group under the rig, mirrored left and right, and attach them to every mesh bound to the rig. Arms that already have theirs are left alone. One undo step.",
            &[jopt("rig", "integer", "The rig's root (default the selected rig, else the newest).")],
            crate::muscle_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.muscle.addArmMuscles"),
    script("operandi.muscle.addBodyMuscles", Items, "Add Body Muscles (MU-80, MU-100): arm, forearm, leg, chest, back, shoulder, neck and jaw muscles on each side of an ACS3 Biped, attached to every mesh bound to the rig.")
        .on_editor(
            "Add a bicep, tricep, forearm top and underside, front and back thigh, calf, pectoral, deltoid, trapezius, lat, glute, abs, neck and jaw muscle to each side of an ACS3 Biped whose skeleton is built, in a Muscles group under the rig, sized to the rig, mirrored left and right, colliding with each other, and attach them to every mesh bound to the rig. Muscles that are already there are left alone, so it never makes doubles. One undo step.",
            &[jopt("rig", "integer", "The rig's root (default the selected rig, else the newest).")],
            crate::muscle_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.muscle.addBodyMuscles"),
    script("operandi.muscle.attach", Items, "Attach Muscles (MU-23): the mesh's skin is pushed by the muscles, through a Muscle Push step after its skin step.")
        .on_editor(
            "Make a mesh ride muscles: adds them to the mesh's Muscle Push step, made right after its skin step the first time. Muscles it already has are left alone. One undo step.",
            &[
            jopt("item", "integer", "The mesh to push (default the last selected mesh that isn't a muscle)."),
            jopt("muscles", "string", "Muscle item ids, comma separated (default the selected muscles)."),
        ],
            crate::muscle_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.muscle.attach item:3 muscles:7,8"),
    script("operandi.muscle.mirror", Items, "Mirror Muscle (MU-82): makes the selected muscle's twin on the other side, or brings the twin up to date.")
        .on_editor(
            "Make each muscle's twin on the other side of its rig (the world's X = 0 without a rig): the same values between the mirrored Start and End. A twin that already exists (the same name with _L and _R swapped) is updated instead, and its anchors moved. A new twin is attached to the meshes the muscle pushes. One undo step.",
            &[
            jopt("item", "integer", "One muscle item (default the selected muscles)."),
            jopt("muscles", "string", "Muscle item ids, comma separated (default the selected muscles)."),
        ],
            crate::muscle_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.muscle.mirror item:7"),
    script("operandi.muscle.query", Items, "Reads the scene's muscles and the meshes that ride them as JSON (UIC-163): values, length, fatness and radius now.")
        .on_editor(
            "Read muscles as JSON: muscles (item, name, op, values, length, start and end in world space, fatness, restRadius and radius at the middle, points; or problem) and skins (item, name, op, muscles, reach, strength, weightMap, afterSkin). item limits it to one.",
            &[jopt("item", "integer", "Only this item.")],
            crate::muscle_commands::run,
        )
        .query()
        .quiet()
        .operandi()
        .example("operandi.muscle.query"),
    script("operandi.muscle.setRest", Items, "Set Rest (MU-12): measures a muscle's Rest Length again from where its Start and End are now.")
        .on_editor(
            "Set the Rest Length of the muscles (items, default the selected muscles) to the distance between their Start and End now. One undo step.",
            &[jopt("items", "string", "Muscle item ids, comma separated (default the selected muscles).")],
            crate::muscle_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.muscle.setRest"),
    script("operandi.weight.adjust", Sculpt, "Adjust Weights (SK-42): adds Weight to a map over the selected points (or all), or sets it.")
        .on_editor(
            "Change a weight map over the points, one undo step: additive (default) adds weight (negative lowers), off sets it; normalize lowers the other maps so totals stay at most 100%.",
            &[
            jopt("item", "integer", "The mesh (default the selected one)."),
            jopt("map", "string", "The weight map (default the selected one)."),
            jopt("points", "string", "Point indices, comma separated (default the selected points, else all)."),
            jreq("weight", "number", "The amount (0-1; negative lowers when additive)."),
            jopt("additive", "boolean", "Add (default true) or set."),
            jopt("normalize", "boolean", "Keep totals at most 100% by lowering the other maps."),
        ],
            crate::skin_weights::run,
        )
        .undo()
        .operandi()
        .example("operandi.weight.adjust weight:0.1"),
    script("operandi.weight.isolate", Sculpt, "Isolate Weights (SK-42): clears a map outside the selected points.")
        .on_editor(
            "Remove the map's values outside the points (default the selected points), one undo step.",
            &[
            jopt("item", "integer", "The mesh (default the selected one)."),
            jopt("map", "string", "The weight map (default the selected one)."),
            jopt("points", "string", "Point indices, comma separated (default the selected points, else all)."),
        ],
            crate::skin_weights::run,
        )
        .undo()
        .operandi()
        .example("operandi.weight.isolate map:Elbow1"),
    script("operandi.weight.merge", Sculpt, "Merge Weights (SK-42): adds one map into another (capped at 100%).")
        .on_editor(
            "Add map from into map into (default the selected map), capped at 1, and remove from unless remove is false; one undo step.",
            &[
            jopt("item", "integer", "The mesh (default the selected one)."),
            jreq("from", "string", "The map merged in."),
            jopt("into", "string", "The map it goes into (default the selected one)."),
            jopt("remove", "boolean", "Remove from afterwards (default true)."),
        ],
            crate::skin_weights::run,
        )
        .undo()
        .operandi()
        .example("operandi.weight.merge from:Hand1 into:Wrist1"),
    script("operandi.weight.mirror", Sculpt, "Mirror Weights (SK-42): copies weights across the mirror plane, swapping _L and _R maps.")
        .on_editor(
            "Mirror every weight map (or map) across axis (default X) from the + side to the − side (from:minus the other way), matching points by position within tolerance, _L/_R maps swapped; one undo step.",
            &[
            jopt("item", "integer", "The mesh (default the selected one)."),
            jopt("map", "string", "The weight map (default the selected one)."),
            jopt("axis", "string", "X (default), Y or Z."),
            jopt("from", "string", "plus (default) or minus: the side copied."),
            jopt("tolerance", "number", "Matching distance (default 0.0001)."),
            jopt("suffixPlus", "string", "Default _L."),
            jopt("suffixMinus", "string", "Default _R."),
        ],
            crate::skin_weights::run,
        )
        .undo()
        .operandi()
        .example("operandi.weight.mirror"),
    script("operandi.weight.normalize", Sculpt, "Normalize Weights (SK-42): each point's weights add up to 100%.")
        .on_editor(
            "Scale each point's weights (the skin's joint maps on a bound mesh, else every weight map) to add up to 1, over the points (default selected, else all); one undo step.",
            &[
            jopt("item", "integer", "The mesh (default the selected one)."),
            jopt("map", "string", "The weight map (default the selected one)."),
            jopt("points", "string", "Point indices, comma separated (default the selected points, else all)."),
        ],
            crate::skin_weights::run,
        )
        .undo()
        .operandi()
        .example("operandi.weight.normalize"),
    script("operandi.weight.query", Sculpt, "Reads weight maps as JSON (UIC-163): the mesh's maps, one map's values, or every map's value at a point.")
        .on_editor(
            "Read weight maps as JSON: item, maps, skin (its joint maps), selected; with map, values (point: weight) or with vertex its value; with vertex alone, weights (map: weight) and total.",
            &[
            jopt("item", "integer", "The mesh (default the selected one)."),
            jopt("map", "string", "The weight map (default the selected one)."),
            jopt("vertex", "integer", "A point index."),
        ],
            crate::skin_weights::run,
        )
        .query()
        .quiet()
        .operandi()
        .example("operandi.weight.query vertex:0"),
    script("operandi.weight.set", Sculpt, "Writes weight values per point (§7 MCP), or erases them (no value).")
        .on_editor(
            "Set map's value at points to value (0-1), or erase:true removes it; normalize lowers the other maps; one undo step.",
            &[
            jopt("item", "integer", "The mesh (default the selected one)."),
            jopt("map", "string", "The weight map (default the selected one)."),
            jreq("points", "string", "Point indices, comma separated."),
            jopt("value", "number", "0 to 1."),
            jopt("erase", "boolean", "Remove the value (no weight at all)."),
            jopt("normalize", "boolean", "Keep totals at most 100%."),
        ],
            crate::skin_weights::run,
        )
        .undo()
        .operandi()
        .example("operandi.weight.set map:Elbow1 points:0,1 value:0.5"),
    script("operandi.weight.smooth", Sculpt, "Smooth Selected (SK-42): one blur pass of a map towards its neighbours.")
        .on_editor(
            "Blur the map once over the points (default selected, else all): each moves amount (default 0.5) of the way to its neighbours' mean; one undo step.",
            &[
            jopt("item", "integer", "The mesh (default the selected one)."),
            jopt("map", "string", "The weight map (default the selected one)."),
            jopt("points", "string", "Point indices, comma separated (default the selected points, else all)."),
            jopt("amount", "number", "0 to 1 (default 0.5)."),
        ],
            crate::skin_weights::run,
        )
        .undo()
        .operandi()
        .example("operandi.weight.smooth"),
    script("operandi.weight.split", Sculpt, "Split Left/Right (SK-42): one map into _L and _R maps by side.")
        .on_editor(
            "Split map by the side of axis (default X): + side into map_L, − side into map_R, points on the plane half to each; removes the map unless remove is false; one undo step.",
            &[
            jopt("item", "integer", "The mesh (default the selected one)."),
            jopt("map", "string", "The weight map (default the selected one)."),
            jopt("axis", "string", "X (default), Y or Z."),
            jopt("remove", "boolean", "Remove the original (default true)."),
            jopt("suffixPlus", "string", "Default _L."),
            jopt("suffixMinus", "string", "Default _R."),
        ],
            crate::skin_weights::run,
        )
        .undo()
        .operandi()
        .example("operandi.weight.split map:Arm1"),
    script("operandi.weight.transfer", Sculpt, "Transfer Weights (SK-42): weights from another mesh, by nearest point.")
        .on_editor(
            "Copy every weight map (or map) of mesh from onto this mesh's points (default selected, else all): each takes the nearest source point's weights in world space; one undo step.",
            &[
            jopt("item", "integer", "The mesh (default the selected one)."),
            jopt("map", "string", "The weight map (default the selected one)."),
            jopt("points", "string", "Point indices, comma separated (default the selected points, else all)."),
            jreq("from", "integer", "The source mesh item."),
        ],
            crate::skin_weights::run,
        )
        .undo()
        .operandi()
        .example("operandi.weight.transfer from:3"),
    script("operandi.eval.graph", Items, "Reads the scene's evaluation graph (who reads whom: time, channels, fields, transforms, shown meshes) as JSON nodes and edges (UIC-163; the Schematic's data).")
        .on_editor(
            "Read the evaluation graph as JSON: nodes (id, kind time/channel/field/transform/shownMesh, item, name, label, dirty) and edges [from, to] (to reads from). item limits it to one item's nodes and the edges touching them.",
            &[jopt("item", "integer", "Only this item's nodes.")],
            crate::eval_state::run,
        )
        .query()
        .quiet()
        .operandi()
        .example("operandi.eval.graph"),
    script("operandi.render.frameRange", Render, "Renders a frame range with Cycles, one numbered image per frame, into the project's renders folder (TL-70); needs the running app.")
        .on_editor(
            "Render frames start..end (default the current range) with Cycles into folder (default the project's renders/) as <name>_0000.png; needs the running app. operandi.anim.query reports progress (job).",
            &[
            jopt("start", "number", "First frame (default the current range's)."),
            jopt("end", "number", "Last frame (default the current range's)."),
            jopt("range", "string", "current (default) or scene: which range start and end default to."),
            jopt("folder", "string", "Folder to write to."),
            jopt("name", "string", "File name before the frame number (default Render)."),
            jopt("samples", "integer", "Samples per pixel (default the render settings')."),
            jopt("width", "integer", "Width in pixels (with height)."),
            jopt("height", "integer", "Height in pixels (with width)."),
            jopt("camera", "integer", "Camera item (default the render camera)."),
        ],
            crate::anim_commands::run,
        )
        .side_effect()
        .operandi()
        .example("operandi.render.frameRange start:0 end:24"),
    script("operandi.render.cancelRange", Render, "Stops a running frame render or playblast (TL-70).")
        .on_editor(
            "Stop the running frame range render or playblast.",
            &[],
            crate::anim_commands::run,
        )
        .side_effect()
        .operandi()
        .example("operandi.render.cancelRange"),
    script("operandi.view.playblast", Render, "Records the active 3D view or a camera over a frame range, HUD hidden, to a versioned movie (.mp4 or .mov) or an image sequence and opens it (TL-71); needs the running app.")
        .on_editor(
            "Record frames start..end (default the current range) of the active 3D view, or through camera (render or an id) at its render size, times scale, to folder (default the project's renders/) as name (tokens <scene> <camera> <date> <time> <v>; never overwrites), then open it unless open is false; needs the running app.",
            &[
            jopt("start", "number", "First frame."),
            jopt("end", "number", "Last frame."),
            jopt("range", "string", "current (default) or scene."),
            jopt("camera", "string", "view (default: the view as it is), render (the render camera) or a camera's id: the movie is that camera's render picture."),
            jopt("width", "number", "Picture width in pixels (with height; default the camera's render size, or the view's)."),
            jopt("height", "number", "Picture height in pixels (with width)."),
            jopt("scale", "number", "Multiplier on the picture size, 0.05 to 4 (default 1)."),
            jopt("folder", "string", "Folder to write to."),
            jopt("name", "string", "Name template (default <scene>_<camera>_v<v>; <v> is the next free version)."),
            jopt("open", "boolean", "Open the result in the system player after (default true)."),
            jopt("format", "string", "mp4 (default; also movie), mov (ProRes) or images (a PNG sequence). A movie needs ffmpeg; without it the images are kept."),
            jopt("keep", "boolean", "Keep the frames in <name>_frames beside the movie (default false)."),
            jopt("step", "number", "Record every step-th frame, 1 to 100 (default 1); the movie plays at the scene rate divided by it."),
            jopt("alpha", "boolean", "Transparent background (default false). Use mov or images and a GPU-backed 3D view with a built-in shading style. MOV uses ProRes 4444 when available."),
            jopt("burnIn", "boolean", "Burn the frame number into the movie's lower left corner (default false; needs ffmpeg's drawtext, skipped with a note when it has none)."),
        ],
            crate::anim_commands::run,
        )
        .side_effect()
        .operandi()
        .example("operandi.view.playblast scale:0.5"),
    // UIC-225: writing a scene copy adds no undo step.
    script(crate::Scene::STANDARDIZE_AUTO_RIG, Items, "Save a copy of the scene with one Auto Rig converted to ordinary items.")
        .on_editor(
            "Save <scene><suffix>.opscene beside the saved scene and leave the open scene unchanged. Remove the selected Auto Rig's record while keeping its joints, controllers, constraints, IK and skin.",
            &[
                jopt("rig", "integer", "The rig's root (default the selected rig, else the newest)."),
                jopt("suffix", "string", "Append to the scene name (default _std)."),
                jopt("delGuide", "boolean", "Delete the rig's guides and Guides group (default true)."),
            ],
            crate::rigging::acs3_standardize::run,
        )
        .side_effect()
        .operandi()
        .example("operandi.acs.standardize suffix:_std delGuide:true"),
    script("operandi.acs.skeletonBake", Items, "Skeleton Bake: makes an independent, animated copy of the rig's bind skeleton.")
        .on_editor(
            "Bake the evaluated bind joints into a separate plain joint hierarchy. The Unreal presets apply export names and orientation offsets. Each whole frame in the inclusive range is keyed, in one undo step.",
            &[
                jopt("rig", "integer", "The rig's root (default the selected rig, else the newest)."),
                jopt("preset", "string", "none (default), unrealBiped or unrealRetargetBiped."),
                jopt("start", "number", "First frame (default the rig's first key, or 0)."),
                jopt("end", "number", "Last frame (default the rig's last key, or 1)."),
            ],
            crate::rigging::acs3_skeleton_bake::run,
        )
        .undo()
        .operandi()
        .example("operandi.acs.skeletonBake preset:unrealBiped start:0 end:24"),
    // Auto Rig module commands (ACS3 parity lane 2f; acs3_module_commands.rs).
    script("operandi.acs.moduleAdd", Items, "Add Module (ACS3 rs.module.add): adds a Joint, Adv Joint, Aim At Joint or FK Chain module to an Auto Rig, plugged into another module's socket.")
        .on_editor(
            "Add a module of kind with new guides above its socket (or at at), one undo step made in Setup. Build Skeleton then makes its joints and controller. Spines, arms and legs come from duplicating or mirroring one the rig has.",
            &[
            jopt("rig", "integer", "The rig's root (default the selected rig, else the newest)."),
            jreq("kind", "string", "std.joint, std.advJoint, std.aimAtJoint or std.fkChain."),
            jreq("name", "string", "Its name: letters and digits, starting with a letter (tail)."),
            jopt("side", "string", "center (default), left or right."),
            jopt("plug", "string", "The module it plugs into (spine.C); default none (a root module)."),
            jopt("socket", "string", "The socket it plugs into (default that module's end: a chain's end, a limb's last joint)."),
            jopt("count", "integer", "A chain's segments, 1 to 16 (default 1)."),
            jopt("controller", "boolean", "Whether it gets FK controllers (default true)."),
            jopt("at", "string", "x,y,z world place of its first guide (default above its socket)."),
        ],
            crate::rigging::acs3_module_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.acs.moduleAdd kind:std.fkChain name:tail plug:spine.C socket:root count:4"),
    script("operandi.acs.moduleDelete", Items, "Delete Module (ACS3 rs.module.delete): removes an Auto Rig module, its submodules and their guides.")
        .on_editor(
            "Delete a module with its submodules and guides, one undo step made in Setup. A right (lead side) module takes its left mirror twin along, as in ACS3; modules plugged into it are disconnected. Build Skeleton then removes its joints and controllers.",
            &[jopt("rig", "integer", "The rig's root (default the selected rig, else the newest)."), jreq("module", "string", "The module's id: name.side (arm.L, neck.C).")],
            crate::rigging::acs3_module_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.acs.moduleDelete module:pinky.L"),
    script("operandi.acs.moduleDuplicate", Items, "Duplicate Module (ACS3 rs.module.duplicate): copies an Auto Rig module and its submodules with their guides.")
        .on_editor(
            "Duplicate a module and its submodules, one undo step made in Setup. The copy is named after it with a number (index2) and its guides move by offX, offY, offZ.",
            &[
            jopt("rig", "integer", "The rig's root (default the selected rig, else the newest)."),
            jreq("module", "string", "The module's id: name.side (arm.L, neck.C)."),
            jopt("offX", "number", "Guide offset X in metres (default -0.1)."),
            jopt("offY", "number", "Guide offset Y in metres (default 0)."),
            jopt("offZ", "number", "Guide offset Z in metres (default 0.1)."),
        ],
            crate::rigging::acs3_module_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.acs.moduleDuplicate module:index.L"),
    script("operandi.acs.moduleMirror", Items, "Mirror Module (ACS3 rs.module.mirror): copies a left or right Auto Rig module to the other side with mirrored guides.")
        .on_editor(
            "Copy a left or right module and its submodules to the other side, guides mirrored across the rig's X = 0 plane, one undo step made in Setup. Plugs into sided modules go to their twins. With symmetry true the two become mirror twins. Centre modules don't mirror.",
            &[
            jopt("rig", "integer", "The rig's root (default the selected rig, else the newest)."),
            jreq("module", "string", "The module's id: name.side (arm.L, neck.C)."),
            jopt("symmetry", "boolean", "Link the copy and the original as mirror twins (default false)."),
        ],
            crate::rigging::acs3_module_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.acs.moduleMirror module:tentacle.L symmetry:true"),
    script("operandi.acs.moduleRename", Items, "Rename Module (ACS3 rs.module.name): gives an Auto Rig module a new name; its parts and guides follow.")
        .on_editor(
            "Rename a module, one undo step made in Setup. Its guides, joints and controllers keep their items and take the new name in their roles; plugs, owners and twins naming it follow. Built-in features (IK, stretch, panels) find the Biped's arms, legs and spine by their names, so renaming those turns their features off.",
            &[
            jopt("rig", "integer", "The rig's root (default the selected rig, else the newest)."),
            jreq("module", "string", "The module's id: name.side (arm.L, neck.C)."),
            jreq("name", "string", "The new name: letters and digits, starting with a letter."),
        ],
            crate::rigging::acs3_module_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.acs.moduleRename module:tail.C name:tailA"),
    script("operandi.acs.moduleSet", Items, "Module Properties (ACS3 module properties, rs.module.side): sets an Auto Rig module's side, segment count, controller, plug or socket.")
        .on_editor(
            "Set one or more properties of a module, one undo step made in Setup: side (with its submodules), count (a chain's segments; it then stops following the rig-wide option), controller, plug (another module, or none) and socket. Build Skeleton applies them.",
            &[
            jopt("rig", "integer", "The rig's root (default the selected rig, else the newest)."),
            jreq("module", "string", "The module's id: name.side (arm.L, neck.C)."),
            jopt("side", "string", "center, left or right."),
            jopt("count", "integer", "A chain's segments, 1 to 16."),
            jopt("controller", "boolean", "Whether it has FK controllers."),
            jopt("plug", "string", "The module it plugs into, or none."),
            jopt("socket", "string", "The socket it plugs into."),
        ],
            crate::rigging::acs3_module_commands::run,
        )
        .undo()
        .operandi()
        .example("operandi.acs.moduleSet module:neck.C count:3"),
    script("operandi.acs.guideFlip", Items, "Flip Guide Direction (FC-02): turn a Quadruped or Rex FK chain’s first guide by 180 degrees around Y.")
        .on_editor(
            "Flip the first guide of a Quadruped or Rex FK chain. Build Skeleton applies its new direction.",
            &[
                jopt("rig", "integer", "Rig root item id (default: selected or newest rig)."),
                jopt("module", "string", "FK chain module id, for example tail.C or tail2.C."),
            ],
            crate::rigging::acs3_preset_quadruped::flip_guide,
        )
        .undo()
        .operandi()
        .example("operandi.acs.guideFlip module:tail.C"),
    script("operandi.acs.eyelids", Items, "Toggle the Eyes module's paired eyelids.")
        .on_editor(
            "Add or remove both eyelid modules, one undo step. On a built rig this updates the skeleton and the eye panels.",
            &[
                jopt("rig", "integer", "Rig root id (defaults to the selected rig)."),
                jopt("enabled", "boolean", "True adds eyelids, false removes them. Omit to toggle."),
            ],
            crate::rigging::acs3_eyelids::run,
        )
        .undo()
        .operandi(),
    script("operandi.acs.muscleDeform", Items, "Toggle a muscle joint's deformation.")
        .on_editor(
            "Add or remove the muscle's deformation tip and skin eligibility, one undo step. Select the muscle, or specify its module id.",
            &[
                jopt("rig", "integer", "Rig root id (defaults to the selected rig)."),
                jopt("module", "string", "Muscle module id, such as pectoralisMajor.L."),
                jopt("enabled", "boolean", "True enables deformation, false disables it. Omit to toggle."),
            ],
            crate::rigging::acs3_muscle_joint::run,
        )
        .undo()
        .operandi(),
    script("operandi.acs.carSetPathFromMesh", Items, "Set Path From Mesh: copy a selected curve into the Car's path mesh.")
        .on_editor(
            "Copy a mesh containing a curve into the built Car's internal path mesh, preserving the source and its world geometry. The first curve supplies the route. One undo step.",
            &[
                jopt("rig", "integer", "The Car rig's root (default the selected Car, else the newest Car)."),
                jopt("mesh", "integer", "The source mesh (default the first selected mesh)."),
            ],
            crate::rigging::acs3_car::run,
        )
        .undo()
        .operandi()
        .example("operandi.acs.carSetPathFromMesh"),
    script("operandi.acs.carSelectPathMesh", Items, "Select Path Mesh: add the Car's internal path mesh to the item selection.")
        .on_editor(
            "Add the built Car's internal path mesh to the item selection.",
            &[jopt("rig", "integer", "The Car rig's root (default the selected Car, else the newest Car).")],
            crate::rigging::acs3_car::run,
        )
        .ui()
        .operandi()
        .example("operandi.acs.carSelectPathMesh"),
    script("operandi.acs.carRearAxles", Items, "Rear Axles: change how many rear axles the Car has.")
        .on_editor(
            "Set the Car's rear axle count. A built skeleton updates in the same undo step. Removing joints in use by a skin is refused.",
            &[
                jopt("rig", "integer", "The Car rig's root (default the selected Car, else the newest Car)."),
                jreq("count", "integer or string", "Rear axle count (zero or more), more or fewer."),
            ],
            crate::rigging::acs3_car::run,
        )
        .undo()
        .operandi()
        .example("operandi.acs.carRearAxles count:2"),
    script("operandi.acs.carFrontAxle", Items, "Front Axle: add or remove the Car's front axle.")
        .on_editor(
            "Add or remove the Car's front axle. A built skeleton updates in the same undo step. Removing joints in use by a skin is refused.",
            &[
                jopt("rig", "integer", "The Car rig's root (default the selected Car, else the newest Car)."),
                jreq("enabled", "boolean or string", "True, false, or toggle."),
            ],
            crate::rigging::acs3_car::run,
        )
        .undo()
        .operandi()
        .example("operandi.acs.carFrontAxle enabled:false"),
    script("operandi.acs.rootMotion", Items, "Set the Base module's Root Motion option.")
        .on_editor(
            "Add or remove the Base root-motion controller and bind joint in one undo step. Rebuilds a built rig.",
            &[
                jopt("rig", "integer", "Rig root item id (default: selected or newest rig)."),
                jreq("on", "boolean", "True adds root motion, false removes it."),
            ],
            crate::rigging::acs3_root_motion::run,
        )
        .undo()
        .operandi()
        .example("operandi.acs.rootMotion on:true"),
    script("operandi.acs.namingScheme", Items, "Change the naming scheme for an Auto Rig.")
        .on_editor(
            "Rename the Auto Rig's items in one undo step.",
            &[
                jopt("rig", "integer", "Rig root id (defaults to selected or newest rig)."),
                jreq("scheme", "string", "standard or alternate."),
            ],
            crate::rigging::acs3_naming::run,
        )
        .undo()
        .operandi()
        .example("operandi.acs.namingScheme scheme:alternate"),
    script("operandi.acs.colorScheme", Items, "Change the viewport colour scheme for an Auto Rig.")
        .on_editor(
            "Set the palette used by the Auto Rig's guides and controllers.",
            &[
                jopt("rig", "integer", "Rig root id (defaults to selected or newest rig)."),
                jreq("scheme", "string", "rbstd, rbdrk, rbvvd, rgstd, rgdrk, ymono or default."),
            ],
            crate::rigging::acs3_colour_scheme::set_scheme,
        )
        .undo()
        .operandi()
        .example("operandi.acs.colorScheme scheme:rbstd"),
    script("operandi.acs.itemColor", Items, "Choose a palette colour for one Auto Rig guide or controller.")
        .on_editor(
            "Set an item colour by its palette identifier, or clear the override.",
            &[
                jopt("item", "integer", "Guide or controller id (defaults to first selected item)."),
                jreq("color", "string", "Palette colour id, such as ctrl1Wire or guide1, or none."),
            ],
            crate::rigging::acs3_colour_scheme::set_item,
        )
        .undo()
        .operandi()
        .example("operandi.acs.itemColor color:guide1"),
    script("operandi.acs.clayAutoSetup", Items, "Build Rig Clay polygon regions from bind weights, attached meshes or polygon selection sets.")
        .on_editor(
            "Build Rig Clay polygon regions in one undo step.",
            &[
                jopt("rig", "integer", "Rig root id (defaults to the selected rig)."),
                jopt("mesh", "integer", "One rig mesh (defaults to the selected meshes or the current resolution)."),
                jopt("source", "string", "Default (weights and attachments), weights, attachments, or selectionSets."),
                jopt("symmetry", "string", "None (default), axis (local X), or topological."),
            ],
            crate::rigging::acs3_rig_clay::run,
        )
        .undo()
        .operandi()
        .example("operandi.acs.clayAutoSetup"),
    script("operandi.acs.clayAssign", Items, "Assign polygons to a Rig Clay module or controller.")
        .on_editor(
            "Assign polygons to a Rig Clay region in one undo step.",
            &[
                jopt("rig", "integer", "Rig root id (defaults to the selected rig)."),
                jopt("mesh", "integer", "Rig mesh (defaults to the selected meshes)."),
                jopt("polygons", "array of integers", "Zero-based polygon indices (defaults to the polygon selection)."),
                jopt("module", "string", "Module id, such as arm.L."),
                jopt("controller", "string", "Controller role, such as arm.L.hand, in place of a module."),
                jopt("symmetry", "string", "None (default), axis (local X), or topological."),
            ],
            crate::rigging::acs3_rig_clay::run,
        )
        .undo()
        .operandi()
        .example("operandi.acs.clayAssign module:arm.L"),
    script("operandi.acs.clayClear", Items, "Clear a Rig Clay module or controller's polygon region.")
        .on_editor(
            "Clear a Rig Clay polygon region in one undo step.",
            &[
                jopt("rig", "integer", "Rig root id (defaults to the selected rig)."),
                jopt("mesh", "integer", "Limit clearing to this rig mesh (defaults to every rig mesh)."),
                jopt("module", "string", "Module id, such as arm.L."),
                jopt("controller", "string", "Controller role, such as arm.L.hand, in place of a module."),
                jopt("symmetry", "string", "None (default), axis, or topological. Axis and topological also clear the twin region."),
            ],
            crate::rigging::acs3_rig_clay::run,
        )
        .undo()
        .operandi()
        .example("operandi.acs.clayClear module:arm.L"),
    script("operandi.acs.clayMode", Items, "Toggle Rig Clay picking in Animate Context.")
        .on_editor(
            "Turn Rig Clay viewport picking on or off for the open scene.",
            &[jopt("enabled", "boolean", "True enables Rig Clay, false disables it. Omit to toggle.")],
            crate::rigging::acs3_rig_clay::run,
        )
        .ui()
        .operandi()
        .example("operandi.acs.clayMode enabled:true"),
];
