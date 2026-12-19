<!-- Operandi User Guide: Sand, snow, soil and liquids (physics stages 8 and 10). Provisional names and defaults: PHYS-Q20. -->
<!-- requires-feature: physics -->
# Sand, snow, soil and liquids

A closed mesh can become a body of **material** that the physics solver fills with grains or liquid. Use it for a sandcastle that collapses, snow that drops off a roof, a pile of earth, mud that oozes, or a block of water that splashes into a tank.

The mesh only says where the material starts. At the solver's start frame its inside fills with thousands of small points. From then on they fall, pile, flow and bounce off the rigid bodies, and the mesh shows those points instead of its polygons.

Material bodies belong to a Dynamics Solver, like [rigid bodies](rigid-body-physics.md), [particles](particles.md) and [cloth](cloth.md). The solver simulates, caches and saves them with everything else.

## Make a mesh sand, snow, soil or liquid

1. Model the starting shape as a **closed** mesh, for example a cube or a sphere.
2. Select it and choose one of these from **Animate > Dynamics**:
   - **Make Sand** for dry sand that piles at an angle.
   - **Make Snow** for snow that packs and breaks into clumps.
   - **Make Soil** for damp earth that holds together.
   - **Make Slurry** for a thick liquid such as mud or honey.
   - **Make Liquid** for water that keeps its volume and splashes.

   The scene gets a Dynamics Solver if it has none, and the mesh gets a **Material Body** tab.
3. Make the things it should land on **Colliders**, or Dynamic bodies.
4. Play, or click **Simulate**.

Before the start frame you see your mesh. After it you see one point per grain, and the mesh itself doesn't change. To change the type later, pick another type on the tab or choose another Make command.

## Grains you can see

The simulated points carry the same maps as [particles](particles.md), so a **Replicator** can put a pebble, a sand grain or a droplet on every point. Use a small prototype and keep the count in mind: a 1 m cube of sand at the default resolution is 8,000 grains.

## The domain

Material needs no box of its own. With **Grow** on (the default) it moves freely, like the rigid bodies: it falls until a Collider or Kinematic body holds it, and the solver follows it wherever it goes. Give it a ground, for example a flat plane made a Collider, or it keeps falling.

Turn **Grow** off to hold the material in a box called the **domain**. The box's sides are walls, so a liquid sloshes against them like the sides of a tank. With **Automatic** on, the box is the mesh's bounds grown by **Margin** on every side (1 m by default), and it reaches down to the highest Collider or Kinematic body under the material. Turn Automatic off to type the box's corners. A bigger box costs memory and time even where it is empty. Materials from scenes saved before this setting have Grow off.

A material that spreads too far for the solver's grid is held where it is (sand, snow, soil and slurry), or the liquid outside its starting box is taken away.

While the material body is selected, the view shows its domain as a box: with Grow on the box around the material, which moves with it, and with Grow off the one it is simulated in. A dashed box means nothing is simulated, for example because the domain is too big; the tab says why. **Show Locators** off hides it.

## The Material Body tab

**Material**
- **Enable**: off leaves the mesh as it is.
- **Solver**: the Dynamics Solver it belongs to.
- **Type**: Sand, Snow, Soil, Slurry or Liquid. The type picks how the material behaves (its material law); the numbers that tune it are under Material Values.
- **Preset**: fills in the type and every material value for a common material, as a starting point. It shows the preset's name while the values match it, and **Custom** once you change one.
- **Resolution**: the distance between grains, or the voxel size for Liquid. Smaller is finer and much slower: half the distance makes eight times the points.
- **Start Velocity**: how fast the material moves at the start, in m/s.
- **Gravity Scale**.
- **Method** (all but Liquid): how the material is solved. **MLS** (the default) works from the material's stiffness and takes many short steps per frame, more the stiffer the material. **Position Based** nudges the material back into shape a few times per step instead, so it can take far longer steps: sand and soil simulate about twice as fast or more, snow a little faster. It ignores Stiffness, Poisson's Ratio, Hardening and Bulk Modulus, and the material comes out a little softer: sand slumps more slowly and spreads a little less.
- **Iterations** (Position Based): how often each step nudges the material back into shape, from 1 to 64 (4 by default). More is stiffer and slower.
- With **Compute** set to **Graphics Card** on the Dynamics Solver, Position Based material runs on the graphics card. The result lands very close to the CPU's and is the same every time on the same machine. Material that a force pushes, or that has rest layers for textures, stays on the CPU.

**Material Values**. Rows the type doesn't use are greyed, and hovering tells you why. Until you change a value, the row shows the type's own.
- **Density** (all but Liquid): mass per cubic metre, in kg/m³.
- **Stiffness** (sand, snow, soil, MLS): Young's modulus in Pa, how hard the material springs back. Stiffer material takes more small steps per frame, so it simulates more slowly.
- **Poisson's Ratio** (sand, snow, soil): how much it bulges sideways when squeezed, from 0 to 0.49.
- **Friction Angle** (sand and soil): how steep a pile can stand, in degrees.
- **Cohesion** (soil): how much it holds together, in Pa.
- **Critical Compression** and **Critical Stretch** (snow): how far snow can be squeezed or pulled, as a share of its size, before it packs or breaks for good. Smaller values make it crumble sooner.
- **Hardening** (snow): how much harder snow gets where it was packed. Low values make it mushy, high values make it hold its clumps.
- **Bulk Modulus** (slurry): how hard it resists being squeezed, in Pa. Higher keeps its volume better and simulates more slowly.
- **Viscosity** (slurry): how thick it is, in Pa·s.

**Domain** shows Grow, and with Grow off Automatic and Margin, or Min and Max.

**Behaviour**. Rows that don't apply to the type are greyed, and hovering tells you why.
- **Collide**: rigid bodies push the material aside.
- **Push Bodies** (on by default): the material pushes back. [Dynamic](rigid-body-physics.md) bodies land on sand, snow or soil, sink in as deep as their weight takes them, are carried along by a slide and wake when it hits them. In Liquid they float as deep as their density says (set the body's Mass to a density: wood is about 500 kg/m³, water 1000), heavier ones sink slower than they fall, a wave carries them along, and what lies on the floor comes up when the water around it carries more than its weight. Colliders and Kinematic bodies are never pushed. Off, bodies move as if the material weren't there, as they did before this setting; materials from scenes saved before it have it off.
- **Friction**: against walls and bodies.
- **Keep Swirls** (Liquid, on by default): swirls, waves and splashes keep their shape instead of slowly smearing out. Switch it off for the older behaviour that **Splashiness** sets (1 lively and splashy, 0 calm).
- **Even Particles** (Liquid, on by default): refills the liquid where its particles ran thin and thins out crowds, so it neither loses volume nor clumps. It also moves particles into the holes that open in thin, stretching sheets (a splash crown, a fanning jet), so they don't tear into droplets too early.
- **Surface Tension** (Liquid), in N/m: pulls drops round and holds thin streams together. Water is 0.073; 0 is none. It matters at small scales (drops, trickles) and makes steps smaller, so it costs time.
- **Narrow Band** (Liquid): keeps particles only this many voxels under the surface and the deeper liquid on the grid. Good for big bodies of water (a pool, a sea), where it saves most of the particles; 0 is off, otherwise 2 to 16.
- **Max Substeps** (Liquid, 4 by default): the most steps the solver takes per frame, however fast the liquid moves, from 1 to 64. Fewer is faster; more follows fast splashes more finely.
- **CFL Number** (Liquid, 4 by default): fast liquid takes more steps, up to Max Substeps, so that no step moves it further than this many voxels (0.5 to 16). Higher is faster and coarser. Liquids from scenes saved before these two settings keep 2 and 64, and with them their look and their speed; set 4 and 4 to make them about twice as fast.
- **Sticky Walls** (Liquid): the liquid clings to bodies instead of sliding along them.
- **Open Top** (Liquid) lets liquid leave through the top of its domain. It shows with Grow off.

The liquid's surface sits between its particles at sub-voxel precision, and the solver treats sloped and curved bodies by how much of each voxel face is open, so liquid slides down a slope instead of catching on stair steps.

### Presets

| Type | Presets |
|---|---|
| Sand | Dry Sand, Gravel, Fine Sand |
| Snow | Packed Snow, Powder Snow, Wet Snow, Crusty Snow |
| Soil | Damp Soil, Wet Sand, Clay |
| Slurry | Slurry, Mud, Honey |
| Liquid | Water |

The first preset of each type holds the type's own values. Changing the type alone keeps values you set yourself and uses the new type's own values for the rest.

**Remove Material** takes the material off and leaves the mesh.

## Scripts

`operandi.physics.continuum.make type:sand` (or snow, soil, slurry, liquid), `operandi.physics.continuum.set attr:<setting> value:<v>` and `operandi.physics.continuum.remove`. `attr:preset value:wetSnow` applies a preset; `poissonRatio`, `criticalCompression`, `criticalStretch`, `hardening` and `bulkModulus` take `value:own` to go back to the type's own value. `attr:method value:positionBased` (or `mls`) and `attr:iterations value:6` set the method. `attr:cfl value:4` and `attr:maxSubsteps value:4` set a liquid's steps. `operandi.physics.query` lists the material bodies under `continua`.

## Good to know

- Sand, snow, soil and slurry run on a material-point solver (MLS-MPM, or position-based MPM with Method set to Position Based). Liquid runs on a FLIP solver. Both run on the CPU, except Position Based material with Compute set to Graphics Card, and give the same result every time.
- No material mixes with cloth or with other material bodies yet.
- Liquid sees a body as finely as its voxels: a floating body sits within about a voxel of where its density puts it, and a body smaller than two or three voxels is not held. Around a body that keeps moving, the liquid slowly loses a little volume (a few percent over some seconds in a small tank).
- The sides of a liquid's domain hold the liquid, not the bodies: put a Collider there (a floor, a tank) for bodies to rest on or bump into.
- When a frame's steps are capped by Max Substeps, particles still can't pass through a thin body: each one moves in shorter hops and meets the bodies after each.
- A body has to be at least two or three times as big as Resolution × 2 (one grid cell) for the material to hold it well; smaller ones sink through.
- While a Dynamic body is near, material with Push Bodies takes at least 20 steps a frame (at 24 frames per second) and runs on the CPU, so it is slower than without.
- To render liquid (or sand) as one smooth body instead of points, add a [Particle Surface](particle-surface.md).
- Names, defaults and ranges are Operandi's own and may still change.
