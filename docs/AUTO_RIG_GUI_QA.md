# Auto Rig, milestone 1: GUI check

Auto Rig is ported from Auto Character System 3 by Lukasz Pazera (MIT).

**ACS3 port, phase 1 (2026-11-28):** New Biped Rig now makes ACS3's Biped.
Read the steps below with these changes, then do steps 11-13.

- Step 1: 84 guides in ACS3's relaxed pose (arms angled down), with
  fingers, jaw, eyes, shoulders and foot pivots; names like
  `Left.Leg_Thigh (Guide)`.
- Step 3: drag the left **Shin** guide (there is no knee guide).
- Step 5: joints are ACS3's: Root_Main, Spine_Root, Spine_Vertebra1-3,
  Spine_Chest, neck, head, jaw, eyes, shoulders, arms, five fingers a
  hand, legs to the foot tip, and two twist joints along the upper arm,
  forearm and thigh, one along the shin.
- Step 7: More Vertebrae adds a vertebra guide too; the vertebra guides
  spread evenly between Vertebra 1 and the Chest.


For Jason or Codex (Claude's screen control can't click in Operandi). Use
the QA build from `scripts/bundle-dev.sh` with its own data folder. Each
step names the BEHAVIOR-ACS-FEATURES rule it checks.

Setup: a new scene. Import or model a character standing in a T pose,
facing +Z (front view looks at its face), its left arm towards +X. A
stack of boxes (body, two arms, two legs, head) is fine.

1. **New rig (ACS-10).** Rig tab ▸ Auto Rig ▸ **New Biped Rig**.
   A Biped item appears with a Guides group; small diamonds (green left,
   red right, blue centre) show a 1.8 m T-pose figure with dotted lines
   between them. Cmd+Z removes it all in one step; Shift+Cmd+Z brings it
   back.
2. **Fit (ACS-34).** Select the character mesh, Rig tab ▸ **Auto Rig ▸ Fit Guides
   to Mesh**. The guides jump to the character's size and sit inside its
   limbs, the head top on the top of the head, the hand guides at the
   fingertips, the toe guides at the toe tips. One undo step.
3. **Drag a guide (ACS-30, 31).** With no tool active, drag the left knee
   diamond in the front view. It follows the pointer, the right knee
   mirrors it live, and the shin and foot guides come along. Release: one
   undo step. Drag a centre guide sideways: it stays on the centre line.
4. **Symmetry off (ACS-31).** Auto Rig ▸ guides flyout ▸ Guide Symmetry. Drag the
   left wrist: the right one stays. **Mirror Guides Left to Right** puts it
   back in step.
5. **Build (ACS-32, 40).** Rig tab ▸ **Auto Rig ▸ Build Skeleton**. Joints appear on
   the guides (Hips, Spine1-3, Chest, Neck, Head, arms and legs), each
   bone pointing to the next joint. The guides stay visible (Guide
   context) and the joints don't show until step 6.
6. **Contexts (ACS-01, 02).** Auto Rig ▸ context flyout ▸ **Form Context**: guides hide, joints
   show, Setup turns on in the timeline. **Guide Context**: back to guides only.
   Switching is not in the undo history (Cmd+Z undoes the build, not the
   switch). Save, reopen: the context is the one you left.
7. **Options (ACS-22, 25).** In the options flyout, More Vertebrae and More
   Forearm Twist. The skeleton rebuilds with one more
   spine joint and one twist joint in each forearm. Fewer … takes them away.
8. **Bind (ACS-41).** Select the character mesh, Rig tab ▸ **Auto Rig ▸ Bind to Rig**. The rig goes to Form; the mesh is bound (a failed
   Heat bind selects the points to fix, as the Bind button does). Turn
   Setup off and rotate the Forearm_L joint: the forearm bends.
9. **Refit after binding (ACS-32).** Back in Guide, move the elbow guides,
   Build Skeleton again: the mesh doesn't jump in Setup, and still bends
   with the joints.
10. **No rig yet.** In a scene with no rig, Build Skeleton says "Add a
    Biped rig first (Rig tab ▸ New Biped Rig)".
11. **Right side leads (ACS3).** Rotate the right Hand guide about Y with
    the Rotate tool: the left hand turns the mirrored way. Move the hand:
    the finger guides come along.
12. **Twist joints.** After Build, select Left.Leg_Thigh in the Items
    list: its children are Left.Leg_Shin (the bone, drawn to the knee) and
    two twist joints a third and two thirds down the thigh, turned like it.
13. **Old scenes.** Open a scene saved with an Auto Rig before this build:
    its 15-guide rig still works (Build, Fit, options) as before.
14. **FK controllers (phase 2).** After Build Skeleton, switch to Animate
    Context: rings and boxes (coloured by side) replace the joints, and the
    Root controller is a flat box on the floor. With no tool active, press
    the Left.Arm_Forearm ring and drag around it: the forearm, hand and
    fingers turn together, and the bound mesh bends. Release, Cmd+Z: one
    step back. Switch to Form Context: the controllers hide, the joints show.
15. **Spline spine (phase 2 step 2).** Bind a character, Animate Context.
    Two boxes sit on the spine: a flat one low (Spine_Lower) and a big one
    at the chest (Spine_Upper). Select Spine_Upper and drag it sideways
    with the Move tool: the chest, neck, head and arms lean, the vertebrae
    between curve smoothly (no kink), the hips and legs stay, and the
    mesh's back bends with them. With no tool active, drag around
    Spine_Upper: the chest twists and the twist fades down the spine. Drag
    around Spine_Lower: the hips and legs swing, the chest keeps facing
    the same way. Drag a small Tweak ring (say Spine_Vertebra2_Tweak): that
    vertebra turns and the ones above follow, and the ring stays on its
    vertebra while you drag. No helper locators show in any context.
    Cmd+Z after each: one step back.
16. **IK legs (phase 2 step 3).** In Animate Context, select
    Left.Leg_RevHeel (the box at the left heel) and move it up and forward:
    the foot follows and the knee bends forward towards the small ball in
    front of it. Turn Left.Leg_RevFootBall forward: the heel lifts and the
    toes stay on the floor. Move Left.Leg_UpVector sideways: the knee turns
    with it. Cmd+Z each.
17. **IK/FK switch (phase 2 step 4).** In Animate Context, turn the
    Left.Arm_Forearm ring, then with it selected click Rig tab ▸ Switch
    IK/FK: the arm doesn't move, its rings hide and the hand box and elbow
    ball show. Move the hand box: the arm follows. Select the hand box and
    Switch IK/FK again: still no jump, the rings are back. Do the same on a
    leg after moving its heel box. Cmd+Z undoes each switch.
18. **Stretch controllers (phase 2 step 5).** In Animate Context, a
    flat cylinder sits halfway down each thigh and upper arm, one on the
    neck, the head, the hips, the chest, and one on the floor at the Root.
    Select Left.Leg_Stretch (Ctrl), switch the leg to FK (Switch IK/FK),
    and scale it along its length with the Scale tool: the leg gets
    longer and the foot moves down. Scale it across: the leg (and the
    bound mesh) gets thinner, the cylinder too. Scale Root_Stretch: the
    whole character grows from the floor. Cmd+Z each.
19. **Panels (phase 2 step 5).** A small ring sits beside each hip, a
    box above each shoulder, a ring behind the chest and the neck, and a
    tiny ring above each finger. Select Left.Leg_Panel (Ctrl): Properties
    shows IK/FK Blend, IK Stretching, Soft IK and the Thigh and Shin twist
    sliders. Drag the heel box down past the leg's reach, then set IK
    Stretching to 100%: the leg stretches to the heel. Set IK/FK Blend to
    0: the leg goes back to its FK pose and the rings show. Select
    Left.Index_Panel (Ctrl), turn Show Controllers off: that finger's
    rings hide. Spine_Panel, Stretch Amount 100%: moving Spine_Upper up
    stretches the spine to follow.
20. **Foot roll, bank, twist and knee (phase 2 step 5).** Turn
    Left.Leg_RevFootBall (Ctrl) about the forward axis: the foot rolls
    onto its inner or outer edge (by the direction) and doesn't slide.
    Turn the flat ring at the ball (Left.Leg_RevFootTwist) about the
    vertical: the heel swings round the ball. Turn the ring at the knee
    (Left.Leg_KneeOrientation): the knee swings in or out, the foot stays.
    Turn the hand ring about the forearm: the forearm skin twists
    gradually from elbow to wrist, not all at the wrist.
21. **Space switching (phase 2 step 6).** In Animate Context, select
    the Left.Arm_Hand_IK box and open the Rig tab's space flyout (under Switch IK/FK).
    Click **Space: World**: nothing moves. Move the Root controller: the
    hand stays put while the body moves away. Click **Space: Default**:
    no jump, and the Root carries the hand again. Select the hand box,
    then Shift-click the head box, click **Add Space**: the hand now
    follows the head. **Remove Space** puts it back on Default without a
    jump. Turn on **Animated Space**, go to frame 24, Space: World: the
    switch is keyed, scrub back to frame 0 and the hand follows the body
    there. Cmd+Z undoes each.
22. **Bind tools (ACS3 port).** On a built rig with an unbound character
    mesh: select the mesh, Rig tab ▸ Auto Rig ▸ Bind flyout ▸ **Assign
    Bind Meshes**. Deselect everything and click **Bind to Rig**: the
    mesh binds and the rig goes to Form. **Unbind from Rig**: the mesh
    stops following, its weight maps stay in the Lists panel. **Bind from
    Maps**: it follows again exactly as before. Paint the left thigh's
    weights to 0, then **Mirror Weights Right to Left**: the left thigh's
    weights come back as the right's mirror image. Duplicate the mesh,
    delete the copy's weight maps, move it beside the original, select
    the original then the copy and Shift+click **Copy Bind** (Transfer
    Bind): the copy binds and bends like the original. **Select Deforming
    Joints** with the mesh selected selects the joints that move it.
    **Optimize Bind** takes unused joints out (check Properties ▸ skin
    influences). Cmd+Z each: one step back each time.
23. **Rigid meshes, proxies and resolutions (ACS3 port).** On a built,
    bound rig: make a small cube by the head, select it, then the head
    joint, Rig tab ▸ Auto Rig ▸ Attach flyout ▸ **Attach Rigid Meshes**.
    In Animate, turn the head controller: the cube turns with the head.
    Shift+click the button (**Detach from Rig**) with the cube selected:
    it stays where it is and stops following. **Bind Proxies**: the body
    hides and separate pieces appear, one per joint, and follow the
    controllers. **Show Default Resolution**: the body comes back and
    the proxies hide; Shift+click swaps back. **Box Proxies**: a box
    along every bone. **Show All Resolutions** shows everything. Save,
    reopen: the same resolution shows. Cmd+Z each: one step back each time.
24. **Retargeting (phase 3).** Build a Biped's skeleton, then File ▸
    Import a BVH motion capture file (any walk). Select the BVH's root
    joint (Hips) and click Initialize Retargeting on the Rig tab: no
    error. Click Bake Retargeting: scrub the timeline, the rig walks with
    the BVH (arms and legs in FK). Reduce Keys: the walk looks the same,
    the Graph Editor shows fewer keys. Save Retarget Map…: a file panel
    opens; save. Clear Links, then Load Retarget Map… with that file and
    Bake again: same walk. Clean Up Retargeting, Cmd+Z each step.
25. **Rig presets (phase 3).** Pose the left hand's fingers, select the
    left finger controllers and Save Pose Preset…. Select a right finger
    controller and Load Preset… with that file: the right hand takes the
    same pose, mirrored. Save Guide Preset… on one rig, make a New Biped
    Rig and Load Preset…: its guides move to match. Save Action Preset…
    after a bake, clear the keys, Load Preset…: the motion comes back.
    Cmd+Z undoes each load.
26. **Panels and stretch extras (leftovers batch 1).** Build a Biped and
    go to Animate. Select the head's panel (a ring behind the head) and
    the Base panel (a ring on the floor beside the Root): Properties shows
    Isolate Orientation and Cycle Mode. Turn the left shoulder controller,
    then set the Left Arm panel's **Isolate Orientation** to 100%: the arm
    straightens back to its rest turn but stays on the shoulder. On the
    Left Arm panel set **IK/FK Blend** to 50%: nothing changes (Auto Stepped
    Blending is on); set **Auto Stepped Blending** to 0: the arm goes half
    way to the IK hand. **Forearm Manual Twist** 45°: the forearm's twist
    joints turn, the hand doesn't. Scale **Jaw_Stretch**, a finger's
    **Stretch** (along Z: the finger gets longer) and **Shoulder_Stretch**
    (Z: the arm moves out). Save, reopen: all the same. Cmd+Z each.
27. **Head, eye and shoulder targets (leftovers batch 2).** Build a Biped
    and go to Animate. Move **Head_TargetMain** (the square in front of the
    face): the head doesn't follow. Set the Head panel's **Targeting** to
    100%: the head looks at the square; move the square around and the head
    keeps looking at it. Turn **Head_TargetBank** about Z: the head rolls
    but keeps looking at the square. **Pin To Target** 100%: the head's tip
    lands on the square. Turn **EyesController_FKMain** (the pyramid in
    front of the eyes): both eyes turn together and stay in their sockets.
    Set the Eyes panel's **Targeting** to 100% and move
    **EyesController_TargetMain**: the eyes follow it. Move
    **Left.Shoulder_Target** up and set the Left Shoulder panel's
    **Targeting** to 100%: the shoulder aims up and the arm rises with it;
    **Auto Stretch Amount** 100%: the arm's root sits on the target. Save,
    reopen: all the same. Cmd+Z each.
28. **Base controller (leftovers batch 2b).** Build a Biped and go to
    Animate. A ring (Base_Main) surrounds the Root's box on the floor.
    Move and turn it: the whole character comes along, the Base panel
    too. Move the Root: the body moves but Head_TargetMain stays where it
    is. Turn the Base, turn the chest, then set the Left Arm panel's
    Isolate Orientation to 100%: the arm turns back to the Base's turn.
    With Base_Main selected, Space World / Default work. Cmd+Z each; save,
    reopen.
29. **Space drop-down (leftovers batch 2b).** In Animate, select the
    Root: the Rig tab's **Space** drop-down (under the space flyout) is
    greyed, its tooltip says why. Select the left IK hand box: it shows
    Default. Shift-click the head controller and Add Space: it shows the
    head's name. Open it: World, Default and the head are listed; pick
    World: the hand doesn't move and now stays put when the body moves.
    Cmd+Z puts it back; the switch is in the Command History.
30. **Bind extras (leftovers batch 3).** Bind a body, attach a box "hat"
    to the head (Attach Rigid Meshes), then Merge Rigid Meshes: the hat
    item is gone, the body now has the hat's polygons, and turning the
    head controller in Animate turns them with it. Cmd+Z brings the hat
    back. Move a few points on the body's left side a little (uneven),
    spoil the left thigh's weights, then Alt+click Mirror Weights: the
    left side's weights come back from the right (plain click says no
    points match).
31. **Resolution drop-down and Bind Map (leftovers batch 3).** Before
    any proxies, the Rig tab's **Resolution** drop-down is greyed with
    its reason. Bind Proxies: it shows Proxy; pick Default, then All:
    the body and proxies hide and show to match; each pick is one undo
    step. Unbind the body (keep maps), select it, Shift+click Bind from
    Maps: the Bind Map dialog lists every joint (it scrolls), each at its
    own map. Set the left thigh to (none) and OK: the body binds, and the
    left thigh no longer bends it. Escape closes the dialog with no
    change.
32. **Full-body retarget (leftovers batch 4).** Import a BVH walk whose
    character is a different size from the rig, Auto Link, then Bake
    Retargeting: scrub the walk; the rig's feet stay on the floor and
    don't slide while the source's foot is planted. Undo, then
    Shift+click Bake (turns only): the feet now float, sink or slide
    where the proportions differ.
33. **Quadruped and Rex (R2).** Add each preset from the command bar and
    build it. In Animate, move Heel up and forward. Check that the back
    knee points forward, the front knee points back, and the hock follows
    the foot. Turn IKOrientation around local Z and check that the foot
    stays put. Turn IK Foot Auto Aim off and repeat the Heel move. In
    Guide, flip a tail, rebuild, then turn Bend and check the tip follows.

- **Biped variants.** Add Game or Unreal through the New Biped Rig flyout, build, and move the head target with Targeting at 1. Add Advanced, build, and move a muscle Tail past Maximum Stretch. On a Biped, toggle Eyelids, build, and blink with Eyes Open. Undo the toggle and check that the original rig returns.

## Car preset

- In **Setup → Rig → Auto Rig → Car**, choose **New Car Rig**, fit the right wheel guides, add a rear axle and choose **Build Skeleton**. Check that the left wheels mirror the right guides.
- Select a curved route, choose **Set Path From Mesh** and switch to **Animate Context**. Select **Body_Panel (Ctrl)** and scrub **Offset**. Check that the body follows the route, the wheels roll, and the front axle steers. Undo the path replacement and confirm that the starter route returns.

### Root Motion

- Build a Biped and run `operandi.acs.rootMotion on:true`. In Animate, key **Base_RootMotion (Ctrl)** at two different positions and scrub between them.
- Turn on **Cycle Mode** in the Base panel. Scrub again and watch the character counter the controller's motion. Bake with the Unreal Biped preset and check the keys on `root`.
- Turn Root Motion off and undo. Check that the controller, joint and keys return.

### Name and colour schemes

On a built Biped, enter `operandi.acs.namingScheme scheme:alternate` and
check the root, guides and controllers in the Item List. Undo once, redo,
then build the skeleton again and verify the Alternate names persist.
Enter `operandi.acs.colorScheme scheme:rbstd` and compare two sides in
Animate. Select one controller, enter `operandi.acs.itemColor color:ctrl1Wire`,
then deselect it. Save and reopen to check the override.


## Rig Clay

- Bind a body and attach a rigid hat to the head. Run **Auto Setup Rig Clay…** from bind weights and attachments. In **Animate Context**, turn on **Rig Clay**. Hover the body and hat to highlight their regions. Click a limb, then Shift-click the hat and verify that both controllers are selected. Orbit and check that the region under the pointer follows the posed mesh.
- In Polygon mode, assign a region with **Axis**, then repeat on a mesh with matching topology and asymmetric proportions using **Topological**. Open and dismiss **Clear Polygon Region…** without picking. Clear the region and its twin, then undo and redo. Save, reopen, and confirm that enabling Rig Clay restores the remaining picks.
