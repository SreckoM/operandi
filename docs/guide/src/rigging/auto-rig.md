<!-- help-ids: operandi.acs.rigAdd, operandi.acs.rootMotion, operandi.acs.eyelids, operandi.acs.muscleDeform, operandi.acs.carSetPathFromMesh, operandi.acs.carSelectPathMesh, operandi.acs.carRearAxles, operandi.acs.carFrontAxle, operandi.acs.guideFit, operandi.acs.guideMove, operandi.acs.guideMirror, operandi.acs.guideFlip, operandi.acs.guideReset, operandi.acs.options, operandi.acs.context, operandi.acs.ikfk, operandi.acs.animSpace, operandi.acs.spaceSet, operandi.acs.spaceAdd, operandi.acs.spaceRemove, operandi.acs.spaceDefault, operandi.acs.spaceAnimated, operandi.acs.panelSet, operandi.acs.controllerMove, operandi.acs.controllerScale, operandi.acs.controllerTurn, operandi.acs.build, operandi.acs.bind, operandi.acs.meshAssign, operandi.acs.meshUnassign, operandi.acs.unbind, operandi.acs.bindFromMap, operandi.acs.bindMap, operandi.acs.bindCopy, operandi.acs.bindTransfer, operandi.acs.mirrorWeights, operandi.acs.optimize, operandi.acs.selectDeforming, operandi.acs.rigidAttach, operandi.acs.detach, operandi.acs.proxyAutoSetup, operandi.acs.boxProxyAutoSetup, operandi.acs.resolutionAdd, operandi.acs.resolutionRemove, operandi.acs.resolutionRename, operandi.acs.resolutionSet, operandi.acs.resolutionAssign, operandi.acs.resolutionUnassign, operandi.acs.mergeRigid, operandi.acs.bindMapDialog, operandi.acs.query, operandi.acs.namingScheme, operandi.acs.colorScheme, operandi.acs.itemColor, operandi.acs.clayMode, operandi.acs.clayAutoSetup, operandi.acs.clayAssign, operandi.acs.clayClear ; template: tool ; since: 0.1.0 -->
# Auto Rig

**Auto Rig** builds a skeleton for your character. Fit the guides, build the skeleton, then bind the mesh to it.

Auto Rig is ported from Auto Character System 3 by Lukasz Pazera (MIT). Its Biped is ACS3's own: spine, neck, head, jaw, eyes, shoulders, arms with five fingers, and legs with heel, toe and bank pivots, with ACS3's proportions and names.

## How to use

1. Model or import your character standing, facing the front view, its left arm pointing to +X. The guides start in ACS3's relaxed A pose (arms angled down); a T pose works too, after you drag the arm guides up.
2. Open the **Setup** toolset and its **Rig** tab. The **Auto Rig** buttons are at the bottom.
3. Click **New Biped Rig**. Small diamonds appear: green on the left, red on the right, blue down the middle. Guides are named the ACS3 way, such as `Left.Leg_Thigh (Guide)`.
4. Select the character's mesh and click **Fit Guides to Mesh**. The rig takes the character's height and each guide moves inside its limb.
5. Drag any guide that isn't quite right. With no tool active, a press on a guide drags it; its twin on the other side follows, turned the mirrored way. Finger guides hang from the hand guide, so moving the hand brings the fingers.
6. Click **Build Skeleton**. Joints appear on the guides, joined as ACS3 joins its modules: legs to the spine's root, shoulders and neck to the chest, arms to the shoulders, fingers to the hand. Twist joints sit along the upper arm, forearm, thigh and shin, under the limb joint they share the bone with.
7. Select the mesh and click **Bind to Rig**. The mesh now follows the joints. The **Bind** flyout beside it has tools to unbind, rebind from weight maps, copy a bind to other meshes and mirror weights (see [Binding](#binding)).

You can go back to step 5 at any time: move guides, then **Build Skeleton** again. The joints move onto the guides and a bound mesh keeps its weights.

## Biped variants

Open the **New Biped Rig** flyout on the Rig tab to add **Biped Game**, **Biped Unreal** or **Biped Advanced**. Game and Unreal use the same guides and start with a two-vertebra spine and one twist joint per limb segment. They retain head and shoulder targeting and omit the face controls. Advanced adds a Pectoralis Major and Shoulder Pad muscle joint on each side.

Scripts can create the same presets with `operandi.acs.rigAdd preset:bipedGame`, `preset:bipedUnreal` or `preset:bipedAdv`.

### Eyelids

1. Select a rig with eyeballs and choose **Toggle Eyelids** from the **New Biped Rig** flyout.
2. In Guide context, position the upper rim, lower rim and closed point guides for each eye. With Guide Symmetry on, the matching guides move together.
3. Click **Build Skeleton**, then switch to Animate. Select either **Eyelids Panel** to set **Eye Open**, **Upper Eyelid** or **Lower Eyelid**. A value of 1 uses the fitted open pose, 0 closes toward the closed point, and values above 1 open farther.
4. In the shared **Eyes Panel**, use **Eyes Open** to blink both eyes and **Eyelids Follow** to blend the lids from head orientation to eyeball orientation.

### Advanced muscle joints

In Animate context, each muscle has a **Head** control carried by the chest and a **Tail** control carried by its arm. Move either control to adjust the span. Turn **Extra** about local Z to roll the joint or scale its local X and Y to change its thickness. The muscle panel sets **Minimum Stretch**, **Maximum Stretch**, and how much volume to retain across X and Y.

Select a muscle joint or control and choose **Toggle Muscle Deformation** to switch its participation in the skin. The muscle keeps tracking the endpoints, and its tip joint appears when deformation is enabled. Unbind any mesh using the muscle before switching deformation off.

## Retarget Biped

ACS3's **Retarget Biped** is a second rig type built for motion capture and game characters: the same limbs, hands, head and face as the Biped, on a spine of three plain segments with a separate Chest, shoulders that turn by hand, and a Root with two controllers. **Root Main**, a flat box at the pelvis, moves and turns the whole body; **Root Hips**, a ring where the spine starts, turns the pelvis about that point. The spine and the legs hang from the Hips.

Two variants leave the face out (no jaw or eyes) and start with a two-segment spine: **Retarget Biped Game** and **Retarget Biped Unreal**. Its Spine option takes 2 or 3 segments.

To make one, click **New Retarget Biped Rig** under **New Biped Rig** on the Rig tab; **Shift**+click makes **Retarget Biped Game** and **Alt**+click **Retarget Biped Unreal**. Scripts use `operandi.acs.rigAdd preset:retargetBiped` (or `retargetBipedGame`, `retargetBipedUnreal`). Everything after that (fitting, building, binding) works as for the Biped.

### Retarget skeleton

**Build Skeleton** also gives a Retarget Biped its **retarget skeleton**: a magenta ring on every controller it maps (`Retargeting_Root (Ctrl)`, `Retargeting_Vertebra_1 (Ctrl)` … `Left.Retargeting_Pinky_3 (Ctrl)`, the head a pyramid), hanging from the Base in a chain of its own, and a **Retargeting panel** next to the Root. Put motion capture or other animation on the retarget skeleton, then click **Attach Retarget Skeleton** in the Rig toolbox's Retarget section: each mapped controller turns by its retarget joint's turn away from the pose it had when attached, and the Root also moves with its joint. The controllers keep their own keys on top, so you can clean up or exaggerate the capture by hand. **Detach Retarget Skeleton** lets go again; both are one undo step.

The Retargeting panel's **Blending** sets how much of the skeleton's motion the rig takes overall, and one weight per part (**Body Translation**, **Torso**, **Head and Neck**, and **Shoulder**, **Arm**, **Hand**, **Thumb**, **Fingers**, **Leg** and **Foot** on each side) sets it per part; all start at 100%. A limb in IK follows its IK goal, not the skeleton, so switch the arms and legs to FK for captured motion.

Scripts use `operandi.acs.retargetSkeletonAttach` and `operandi.acs.retargetSkeletonDetach`.

## Set up a Quadruped or Rex

1. Enter `operandi.acs.rigAdd preset:quadruped` for a four-legged character, or
   `operandi.acs.rigAdd preset:rex` for a two-legged dinosaur.
2. Fit the guides to the character. Both presets face +Z. The Quadruped has a
   horizontal spine and front and back legs. Rex has a tilted spine, three
   digits per hand and two connected tail sections.
3. Click **Build Skeleton**.
4. In **Animate**, move a leg's **Heel** controller to place the foot. Turn
   **RevFootTipPivot** to roll the foot over the toe tip or
   **RevFootToeBaseIK** to lift the hock over the ball. Turn **IKOrientation**
   around its local Z axis to change the bend direction.
5. In the leg's panel, adjust **IK Foot Auto Aim** to control how much the
   foot turns back toward the hip as you move the Heel.

To reverse a tail guide around its first segment, use
`operandi.acs.guideFlip module:tail.C`. For Rex, use `tail1.C` or `tail2.C`.
In **Animate**, turn **Bend** to curl the segments together.

## Contexts

A rig shows a different face for each step. Pick one from the context flyout:

| Context | What you see |
|---|---|
| **Guide Context** | Only the rig's guides, to fit them. |
| **Assemble Context**, **Meshes Context** | The skeleton in its setup pose. |
| **Form Context** | The skeleton in its setup pose, for binding and weights. |
| **Animate Context** | The animated pose (Setup off), with the rig's controllers in place of its joints. |

Switching context isn't an undo step, and the scene remembers it.

## Controllers

**Build Skeleton** also makes the rig's FK controllers, as ACS3 has them: a ring or box for each spine, neck, head, jaw, eye, shoulder, arm, hand, finger and leg joint, named the ACS3 way (`Left.Arm_Forearm (Ctrl)`), plus the Root controller, a flat box on the ground under the character, and the **Base** (`Base_Main (Ctrl)`), a ring around the Root that carries the whole rig. Move or turn the Base to place the character in the scene; the Root then animates the body's own travel on top of it. Each controller hangs from the one above it, so turning the upper arm swings the forearm and hand with it. The joints follow their controllers; twist and tip joints follow the joint they belong to.

Switch to **Animate Context** to see them. With no tool active, press a controller to select it and drag around it to turn it about the view; the turn is one undo step. The Rotate tool works on a selected controller too. Building again moves the controllers onto the new joints and keeps their animation.

## IK legs and arms

The legs are IK, as in ACS3: you place the foot and the leg follows.

- **Left.Leg_RevHeel (Ctrl)**, the box at the heel, is the foot's main control. Move it to plant the foot; the knee bends to reach it. Turn it to rock the foot back on its heel.
- **Left.Leg_RevFootTip (Ctrl)**, the flat box at the tip of the toes, rolls the foot up onto its toe tips.
- **Left.Leg_RevFootBall (Ctrl)**, the box at the ball of the foot, lifts the heel and keeps the toes on the floor, as in a step.
- **Left.Leg_RevFootBall (Ctrl)** also banks the foot: turn it about the forward axis and the foot rolls onto its inner or outer edge, pivoting on that edge's bank point.
- **Left.Leg_RevFootToes (Ctrl)** lifts or curls the toes on their own.
- **Left.Leg_RevFootTwist (Ctrl)**, the flat ring at the ball of the foot, swings the heel round the ball: turn it about the vertical to point the foot in or out.
- **Left.Leg_KneeOrientation (Ctrl)**, the ring round the leg at the knee, swings the knee in or out about the line from hip to ankle while the foot stays planted.
- **Left.Leg_UpVector (Ctrl)**, the small ball out in front of the knee, points the knee: move it sideways to turn the knee in or out.

The arms have **Left.Arm_Hand_IK (Ctrl)** at the wrist and **Left.Arm_PoleVector (Ctrl)** behind the elbow, but they start in FK, as in ACS3.
Each hand IK box starts aligned with its wrist joint.

### Switching IK and FK

Select any controller of an arm or leg and click **Switch IK/FK** on the Rig tab. The limb changes mode without moving: switching to FK sets the FK rings to the pose the IK made, and switching to IK brings the hand box (or the whole reverse foot) and the pole to where the FK pose has them. In the Animate context a limb shows only the controllers of its mode: the rings in FK, the hand or foot boxes and the pole in IK. The switch is one undo step; it sets the mode, it doesn't key it yet.

### Switching spaces

Some controllers can change what they follow while you animate. A hand that follows the body can let go of it and stay put in the world, or follow a cup it picks up. This is the controller's **space**.

A controller whose space is **Dynamic** has three or more spaces to pick from: **World**, **Default** (the controller it hangs from, usually the Root) and any items you add. Build Skeleton makes the IK hand boxes, the reverse feet, the elbow and knee poles, the Base and the head's target Dynamic; every other controller starts **Fixed** and simply follows its parent.

1. In the Animate context, select a Dynamic controller, such as the left hand box.
2. On the Rig tab, open the space flyout (the button under **Switch IK/FK**) and click **Space: World** or **Space: Default**. The controller doesn't move when you switch; from then on it follows the new space.
3. To follow something else, select the controller, then Shift-click the item to follow, and click **Add Space**. **Remove Space** removes the added space the controller follows now and puts it back on Default. World and Default always stay.
4. The **Space** drop-down below the flyout shows the space the selected controller follows now. Open it to switch to any of its spaces, including ones you added earlier. It is greyed when the selected controller's space is Fixed. It works while a tool is on.

To switch spaces partway through a shot, click **Animated Space** first. The switch is then keyed at the current frame, so frames before it keep the old space: the hand can follow the body until frame 24, then stay where it is. Turning **Animated Space** off removes those keys.

**Dynamic Space** (in the same flyout) turns a controller's space between Fixed and Dynamic. **Set Default Space** makes the item selected after the controller its Default. Both are rig setup, like moving guides. Build Skeleton puts every Dynamic controller back on its Default space and keeps the spaces you added.

## Stretch controllers

Each part that can squash and stretch has a **Stretch** controller, a flat cylinder:

- **Left.Leg_Stretch (Ctrl)** and **Left.Arm_Stretch (Ctrl)**, halfway down the thigh and upper arm. Scale one along its length (its Z) and the whole limb grows longer, both bones by the same amount; scale it across (X and Y) and the limb gets thinner or fatter, and the bound mesh with it.
- **Neck_Stretch (Ctrl)** lengthens the neck; **Head_Stretch (Ctrl)** scales the head.
- **Spine_HipsStretch (Ctrl)** and **Spine_ChestStretch (Ctrl)** scale the hips and the chest.
- **Root_Stretch (Ctrl)**, on the floor at the Root, scales the whole character from the floor.
- **Left.Shoulder_Stretch (Ctrl)** lengthens the collarbone (the arm moves out with it) and thins or thickens it; each finger's **Stretch** does the same for that finger.
- **Left.Arm_HandStretch (Ctrl)**, **Jaw_Stretch (Ctrl)** and **Left.Eyeball_Stretch (Ctrl)** scale the hand, the jaw and an eyeball.

Use the Scale tool on a Stretch controller in the Animate context. The scale keys like any channel.

## Panels

A **Panel** controller holds a part's settings as sliders in **Properties**. Select it in the viewport (a small ring beside each hip, a box above each shoulder, a ring behind the chest, the neck and the head, a small ring above the eyes and above each shoulder, a tiny ring above each finger, and the Base panel's ring on the floor beside the Root) and change its channels; each change is one undo step and keys with Auto Key.

| Panel | Channel | What it does | Default |
|---|---|---|---|
| Leg, Arm | **IK/FK Blend** | 1 is IK, 0 is FK. **Switch IK/FK** sets it. | Legs 1, arms 0 |
| Leg, Arm | **Auto Stepped Blending** | At 1 the limb stays FK until IK/FK Blend reaches 1, so a blend keyed between 0 and 1 snaps instead of mixing. Set it to 0 to mix the two. | 1 |
| Leg, Arm | **IK Stretching** | How far the limb stretches to reach an IK goal beyond its length. | 0 |
| Leg, Arm | **Soft IK** | Eases the limb in as it nears straight, so it doesn't snap. | 0 |
| Leg, Arm | **Thigh / Shin / Upper Arm / Forearm Auto Twist** | How much of the limb's twist the twist joints share out (0 turns it off). | 1 |
| Leg, Arm | **… Minimum Twist**, **… Maximum Twist** | The share of the twist at the start of the bone and at its last twist joint. The thigh and upper arm twist from the hip or shoulder; the shin and forearm take the foot's or hand's twist. | 0 and 1 (shin 0.5) |
| Leg, Arm | **Thigh / Shin / Upper Arm / Forearm Manual Twist** | An extra twist, in degrees, shared out along the bone the same way. | 0° |
| Spine | **Stretch Amount** | Lets the spine grow or shrink to follow Spine_Upper instead of keeping its length. | 0 |
| Leg, Arm, Spine, Neck, Head, Eyes, fingers | **Isolate Orientation** | At 1 the part keeps its own turn when the body above it turns: an arm stays level while the chest twists, the head keeps looking ahead while the neck bends. It still moves with the body. | 0 |
| Head, Eyes | **Targeting** | At 1 the head (or the eyes) looks at its target instead of following its FK controller. | 0 |
| Head, Eyes | **Stepped Blending** | At 1 the part stays FK until Targeting reaches 1, so a keyed blend snaps instead of mixing. | 0 |
| Head | **Pin To Target** | Slides the head so its tip sits on the target. | 0 |
| Head | **Stretch Amount** | Lets the head grow along its length to reach the target. | 0 |
| Shoulder | **Targeting** | At 1 the shoulder aims at its target, and the arm comes with it. | 0 |
| Shoulder | **Pin To Target** | Slides the shoulder so its tip sits on the target. | 0 |
| Shoulder | **Auto Stretch Amount** | Lets the shoulder grow to reach its target, so the arm's root lands on it. | 0 |
| Neck, fingers | **Show Controllers** | Turn off to hide that neck's or finger's own controllers. | On |
| Base | **Cycle Mode** | Kept for ACS3 compatibility; nothing in the Biped uses it yet. | Off |

## Head, eye and shoulder targets

The head, the eyes and each shoulder can look at a target instead of following their FK controller.

- **Head_TargetMain (Ctrl)**, the flat square in front of the face, is the head's target. Move it anywhere and, with the Head panel's **Targeting** at 1, the head turns to look at it. Turn its child **Head_TargetBank (Ctrl)** about its forward axis to roll the head without changing where it looks. **Head_AimUpVector (Ctrl)**, above the head, sets which way is up.
- **EyesController_FKMain (Ctrl)**, the small pyramid in front of the eyes, turns both eyeballs together; each eyeball's own controller still turns that eye on top. **EyesController_TargetMain (Ctrl)** is the eyes' target: with the Eyes panel's **Targeting** at 1, the eyes look at it wherever it goes.
- **Left.Shoulder_Target (Ctrl)** and its right twin sit at the end of each collarbone. With the Shoulder panel's **Targeting** at 1, the shoulder aims at it and the arm comes along. **Shoulder_UpVector (Ctrl)** sets the shoulder's up direction and **Shoulder_Extra (Ctrl)** rolls it.

The head's target rides on the Base, so it stays put while the body moves (switch its space to follow something else); the eyes' target rides with the head and each shoulder's with the chest. Targeting starts at 0, so a new rig behaves as plain FK until you turn it on.

## Spline spine

The spine works the ACS3 way: two big boxes drive it.

- **Spine_Lower (Ctrl)**, the flat box at the bottom of the spine, carries the hips and legs. Turn it to swing the pelvis; the spine above bends to follow.
- **Spine_Upper (Ctrl)**, the box at the chest, carries the chest, neck, head and arms. Move it (with the Move tool) to lean the upper body; turn it to twist or bend the chest. The vertebrae between bend smoothly from one box to the other, each turning a little more than the one below it, and keep their lengths.
- **Spine_Hips (Ctrl)**, the ring below Lower, turns only the pelvis and legs.
- Each vertebra and the chest also has a small **Tweak** ring that rides on the spine. Turn or move one to adjust that vertebra alone; the vertebrae above it come along.

The parts that make the spine bend (its outputs and the points it aims at) are hidden in every context. Changing **Vertebrae** or moving the spine guides and building again rebuilds the spine to match.

With the Spine panel's **Stretch Amount** up, the vertebrae spread out (or close up) to follow Spine_Upper wherever it goes.

## Binding

The **Bind** flyout next to **Bind to Rig** holds the tools for binding meshes and tidying their weights. They work in the Form context and switch to it.

| Button | What it does |
|---|---|
| **Assign Bind Meshes** | Puts the selected meshes on the rig's list of bind meshes. **Bind to Rig** with nothing selected binds the ones not yet bound. Shift+click: **Unassign Bind Meshes** (a bound mesh is unbound first; its weight maps stay). |
| **Unbind from Rig** | Removes the rig's skin from the selected meshes. Their weight maps stay, named after the joints. |
| **Bind from Maps** | Binds the selected meshes with the weight maps they already have: each joint takes the map with its name (or its role, such as `leg.L.thigh`). Use it after **Unbind**, or for a mesh that came with weights. Empty maps are left out. Shift+click opens **Bind Map…**: a list of the rig's joints, each with a drop-down of the selected mesh's weight maps (or **(none)**), starting at the map it would take by name; change any, then OK binds with your picks. |
| **Copy Bind** | Select a bound mesh, then other meshes: they get its bind, for the joints whose weight maps they already have. Shift+click: **Transfer Bind**, which first samples the bound mesh's weights onto them by where their points sit, so they needn't share its points. |
| **Mirror Weights Right to Left** | Rebuilds the left side's weights as the mirror image of the right, across the rig's centre: a left joint takes its right twin's weights, and a centre joint is made symmetrical. Shift+click mirrors left to right. A point needs a partner within 0.1 mm on the other side; Alt+click pairs points through the mesh's connectivity instead, so a posed or slightly uneven mesh whose two sides are built alike still mirrors. |
| **Optimize Bind** | Takes joints with no weight out of the selected meshes' skins (every bound mesh when none is selected). The empty maps stay. |
| **Select Deforming Joints** | Selects the joints that move the selected mesh. |

Each is one undo step. Bound meshes from copying and transferring join the rig's bind meshes.

## Rigid meshes, proxies and resolutions

Not everything on a character needs weights. A helmet, a buckle or a robot's armour plate can simply follow one joint. The **Attach** flyout holds these tools.

| Button | What it does |
|---|---|
| **Attach Rigid Meshes** | Select the meshes, then the joint (last). The meshes stay where they are and follow that joint rigidly from now on. Attaching an item again moves it to the new joint. Shift+click: **Detach from Rig**, which lets the selected items go where they stand. |
| **Merge Rigid Meshes** | Makes the rigid meshes part of the bound body mesh (the shown resolution's first bound mesh), each fully weighted to the joint it followed, so the character is one skinned mesh, ready to export, and still moves the same. Works on the selected rigid meshes, or all of them when none is selected. The rigid meshes are deleted; undo brings them back. |
| **Bind Proxies** | Cuts each bound mesh into one piece per joint, by its weights (each polygon goes to the joint with the most weight on it), and attaches each piece to its joint. Proxies are light, so the rig plays back fast while you animate. |
| **Box Proxies** | A box along each bone, attached to its joint. Quicker still, and handy before the character is modelled. |
| **Show Default Resolution** | Shows the bind meshes and hides the proxies. Shift+click shows the proxies instead. |
| **Show All Resolutions** | Shows every resolution's meshes at once. |

A **resolution** is a named set of meshes. When the rig shows one, the meshes in its other resolutions hide; meshes in no resolution always show. The first proxies put the bind meshes in a **Default** resolution and the proxies in **Proxy** (box proxies in **Box Proxy**), then show the proxies. Scripts can add, rename, remove and fill their own resolutions with `operandi.acs.resolutionAdd`, `resolutionRename`, `resolutionRemove`, `resolutionAssign` and `resolutionUnassign`, and pick one with `operandi.acs.resolutionSet name:<name>`.

The **Resolution** drop-down under the Attach buttons lists the rig's resolutions plus **All**; pick one to show it. It is greyed until the rig has a resolution. It works while a tool is on.

Each is one undo step, and the attachments and resolutions are saved with the scene.
## Retargeting

Retargeting moves motion from another skeleton (a BVH motion capture file, or another character's joints) onto the rig. It needs a built skeleton.

1. Import the motion with **File ▸ Import** (`.bvh` files come in as joints with a key on every frame; the scene takes the file's frame rate and range).
2. Select the source skeleton's root joint and click **Initialize Retargeting** on the Rig tab. The rig's controllers link to the source joints by name; common motion capture names (`Hips`, `Spine2`, `LeftArm`, `RightUpLeg` and the like, with or without a `prefix:`) are recognized.
3. Click **Bake Retargeting**. Every linked controller gets a key on every frame of the current range, so the rig follows the source. The arms and legs switch to FK first. Each controller takes its source joint's turn, then the arms and legs bend so the feet go where the source's feet go (scaled to the rig's size, so planted feet stay planted) and the hands reach as far as the source's do. That keeps the feet on the floor even when the source's legs are longer or shorter. Shift+click bakes the turns only.
4. **Reduce Keys** removes baked keys the curves don't need.
5. **Clean Up Retargeting** forgets the source and links; the keys stay. You can delete the source skeleton then.

**Auto Link** links by name again, and **Clear Links** unlinks every controller. **Save Retarget Map…** saves the links by joint name, and **Load Retarget Map…** links a new source with the same names the same way. To link one controller by hand, run `operandi.acs.retargetLink controller:arm.L.forearm source:<joint id>` (`source:none` unlinks it).

The hips go where the source's hips go, scaled by the two characters' hip heights, so a shorter character takes shorter steps.

## Rig presets

Presets save part of a rig to a `.rigpreset` file and load it onto any Biped:

- **Save Guide Preset…** saves where the guides are, to fit another rig the same way.
- **Save Pose Preset…** saves the selected controllers' pose (all of them when none is selected).
- **Save Action Preset…** saves the controllers' animation curves.
- **Load Preset…** loads any of them. A pose is keyed at the current frame and an action replaces the curves it holds; each is one undo step.

A pose saved from one side's controllers (a left hand, say) lands mirrored when you load it with the other side's controller selected.

### ACS3 sample poses and actions

Operandi ships the sample poses and actions that come with ACS3 (by Lukasz Pazera, MIT licence). The first time you open **Load Preset…**, they're copied into an **ACS3 Samples** folder in your Rig Presets folder:

- **Poses/Biped**, **Poses/Bolo** (with **Hands** and **Advanced**), **Poses/Dog** and **Poses/Rex**.
- **Actions/Car**: a sample ride for the Car rig.

Load one onto the matching rig: Bolo and Biped poses onto a Biped (the **Advanced** ones onto Biped Advanced), Dog poses onto a Quadruped, Rex poses onto a Rex. **Load Preset…** also opens any other ACS3 pose or action preset (`.lxp`). Each channel goes to the controller with the same name; channels for controllers your rig doesn't have (a space switcher, say) are skipped. A preset none of whose channels match is refused.

## Opening ACS3 scenes

An LXO scene with an ACS3 rig in it opens with that rig rebuilt as an Auto Rig, module by module, instead of as ACS3's own items:

- Each guide goes where the scene has it, and the skeleton and controllers are built on them. The rig opens in the **Animate** context.
- The counts come from the scene: vertebrae, neck joints and twist joints.
- Modules the scene's rig doesn't have (a Biped with no jaw or eyes, say) are left out of the Auto Rig too.
- Guide Symmetry is on only when the two sides of the scene's rig mirror each other.
- A Retarget Biped is built as the Biped: its spine, shoulders and hips controllers are Auto Rig's, and ACS3's retargeting module is left out (Auto Rig's own **Retargeting** does that job).
- Modules Auto Rig doesn't have yet are left out, and a rig that isn't a Biped (a quadruped or a car) opens as plain items.

The import report lists what was left out and why.

## Properties

| Name | What it does | Default |
|---|---|---|
| **Guide Symmetry** | Moving a guide moves its twin on the other side, position and turn; centre guides stay on the centre line. When both sides changed, the right side leads, as in ACS3. | On |
| **Vertebrae** | Vertebrae between the spine's root and the chest (2 to 15). Each has its own guide; changing the count spreads them evenly from the first vertebra to the chest. | 3 |
| **Neck Joints** | Joints in the neck (1 to 4). | 1 |
| **Upper Arm Twist**, **Forearm Twist**, **Thigh Twist**, **Shin Twist** | Twist joints along each bone (0 to 15), on both sides. | 2, 2, 2, 1 |

**More** and **Fewer** in the options flyout change a count; a built skeleton rebuilds. A count can't go down while a mesh is bound to the joints it would remove.

## Tips

- **Mirror Left to Right** copies one side's guides onto the other, handy after you've fitted one side with symmetry off.
- **Reset Guides** puts every guide back at the biped's proportions, and brings back any you deleted.
- Rigs made before Auto Rig used ACS3's Biped keep their own 15-guide biped (the **Simple Biped**): their guides, counts and skeleton work as before. Scripts can still make one with `operandi.acs.rigAdd preset:simpleBiped`.

## Car rig

1. In **Setup → Rig → Auto Rig**, open **Car** and click **New Car Rig**. Move **Body_BodyLevel (Guide)** to fit the body and move the right-side wheel guides to fit the axles. Each left wheel mirrors its right wheel guide. The guide height above the rig origin sets the wheel radius.
2. Adjust **Body Width**, **Body Height**, **Body Front Point** and **Body Rear Point** in **Properties** with **Body_Dimensions (Guide)** selected in the Items list. Use the **Car** flyout to add or remove axles. A new rear axle starts behind the last fitted rear axle.
3. Click **Build Skeleton**. The rig has a straight starter path. To use another route, select a mesh containing a curve and click **Set Path From Mesh**. The Car copies the geometry in place and uses its first curve. Use **Select Path Mesh** to select and edit that copy.
4. In **Form Context**, parent the car body mesh to the Body Main joint and each wheel mesh to its own wheel joint. Keep their world positions when parenting.
5. Switch to **Animate Context**, select **Body_Panel (Ctrl)** and key **Offset** from 0% at the start to 100% at the end. The wheels roll with distance along the curve. **Front Wheels Path Offset** shifts the steering sample forward or back along the route. Enable **Auto Banking** to lean into bends as the Car moves.
6. Move or turn **Body_Main (Ctrl)** to pose the body, or rotate **Body_MultiPivot (Ctrl)** around X or Z to pitch or rock it while the wheels stay in place.

## Related

- [Python scripting](../scripting/python.md): every Auto Rig button is a command (`operandi.acs.*`; retargeting is `operandi.acs.retarget*`, presets `operandi.acs.presetSave` and `presetLoad`) you can run from scripts and the test bridge. `operandi.acs.panelSet panel:leg.L channel:IKStretching value:1` sets a panel channel, and `operandi.acs.controllerScale controller:leg.L.stretch scale:1,1,1.2` scales a Stretch controller.

## Root Motion

Root Motion gives a character its own animated export root. Its controller starts at the Base, and the joint follows the controller's position and rotation.

1. Select the character rig. In the command entry, run `operandi.acs.rootMotion on:true`.
2. Build the skeleton if you are still fitting guides. A built rig updates as soon as you run the command.
3. In Animate, select **Base_RootMotion (Ctrl)**. Move, rotate and key it to define the motion.
4. Turn on **Cycle Mode** in the Base panel to counter the controller's movement on the character while the root-motion joint keeps moving.
5. Run Skeleton Bake to key the root-motion joint along with the other joints. The Unreal presets name this joint `root`.

Run `operandi.acs.rootMotion on:false` to remove the controller and joint. Undo restores both, including the controller's keys.

## Name and colour schemes

Select an Auto Rig or one of its parts, then enter a command in the command line.

- `operandi.acs.namingScheme scheme:alternate` renames the rig's parts in one undo step. For example, `Left.Arm_Forearm (Guide)` becomes `Hero_GUIDE_LEFT_Arm_Forearm` on a rig named Hero. Use `scheme:standard` to restore the original names.
- `operandi.acs.colorScheme scheme:rbstd` sets the guide and controller palette. Use `rbstd` (Red and Blue), `rbdrk` (Red and Blue AVP), `rbvvd` (Vivid Red and Blue), `rgstd` (Red and Green), `rgdrk` (Dark Red and Green), `ymono` (Yellow Mono), or `default` (viewport theme colours).
- Select a guide or controller and run `operandi.acs.itemColor color:ctrl1Wire` to assign a palette colour. Use `color:none` to clear it. The chosen colour follows the palette when you change schemes. If the new palette lacks that colour, the item uses its usual colour until you switch to a palette that has it.

Scheme settings travel with the saved scene. When an imported ACS3 rig can be rebuilt, its recognised root scheme settings carry over.


## Pick controllers from the mesh

**Rig Clay** lets you select a controller by clicking the character's mesh.

1. Build an Auto Rig and assign its meshes. Bind the body and attach any rigid pieces you want to pick.
2. In the **Rig** tab, open **Auto Setup Rig Clay…** and choose **Bind Weights and Attachments**. Choose a symmetry option.
3. Switch to **Animate Context** and turn on **Rig Clay**.
4. Hover over the mesh to see a region. Click to select its controller. Shift-click to add another controller.

Use **Bind Weights** or **Attached Meshes** to set up one mesh type at a time. Auto Setup uses the selected rig meshes or the rig's current resolution. **Polygon Selection Sets** uses polygon sets named after a module ID such as `arm.L` or a controller role such as `arm.L.hand`.

To edit a region, select surface polygons on a rig mesh in **Polygon** mode. Open **Assign Polygon Region…** and choose the module or controller. **Clear Polygon Region…** clears that region from the rig meshes. **Axis** finds counterparts across each mesh's local X plane. **Topological** follows matching connectivity. **None** uses the supplied polygons as they are.

Assignments, setup and clearing each take one undo step. Regions save with the scene. Turn on **Rig Clay** again after reopening it. If rebuilding the mesh replaces its polygons, run Auto Setup again or reassign the affected regions.
