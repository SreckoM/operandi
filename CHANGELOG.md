# Changelog

Notable changes, newest first. The day-to-day build log is
[docs/PROGRESS.md](docs/PROGRESS.md).

## Unreleased

- Liquid pushes the Dynamic bodies it touches (Push Bodies, on for new
  liquids): wood floats as deep as its density says, a stone sinks
  slower than it falls, a wave carries a box along and what lies on the
  floor comes up when it is lighter than the water. Scenes saved before
  keep it off.
- Smoke, fire and liquid simulate faster: a frame takes at most Max
  Substeps steps (4 for new ones) at a CFL Number of 4, where fast
  smoke and liquid took 6 to 8. A capped dam break runs more than twice
  as fast, fire about 1.5 times. Scenes saved before keep their steps
  and their look. Liquid also spreads its particles onto the grid on
  all cores, and smoke its forces.
- Sand, snow, soil and slurry push the Dynamic bodies they touch (Push
  Bodies, on for new ones): a box lands on sand instead of falling
  through it. Scenes saved before keep it off.
- Smoke, sand, snow, soil and liquids no longer need a domain that fits
  them: with Grow (on for new ones) the simulation goes on past its box
  and the solver follows it. Scenes saved before keep their boxes.
- Sand, snow and the other materials skip the empty grid between pieces
  that lie far apart.
- Fires that stand well apart simulate faster: each piece of smoke gets
  a box of its own, so the empty space between them costs nothing.
  Liquid does the same for drops and pools far from the rest.
- Particles, sand, snow and liquid draw with the scene's depth: an item in
  front of them hides them, where they always drew on top (#1690).
- A selected material body shows the domain it is simulated in as a box.
- Smoke and fire in a small domain no longer blow up: air drawn in
  through an open side came in at the edge's own speed and fed the flow.
- Liquid: lone drops fall instead of hanging in the air, a spreading
  puddle keeps its volume instead of gaining particles as long as it
  runs, and a step costs what the liquid costs, not its whole domain.
- MCP `scene_info` gives particles, sand, snow and liquid the bounds of
  their simulated points at the current frame, not of the starting mesh.
- Live play keeps up with a running simulation: the playhead moves on
  as soon as each frame is simulated instead of holding until the whole
  range is done. The simulation worker now lets the window read between
  frames.
- Playblast records particles and material points; it left them out
  with the view's overlays.
- MCP `scene_info` now gives each item's world bounds (`bounds`: min,
  max and size in metres, a Reference item's whole file included), so an
  agent can check where a part is without reading every point. It also
  tells the eye (`visible`, `shown`) apart from the Display tab's Visible
  row (`display_visible`, 3D view only). A headless `reference.reload`
  now moves `revision`, so an agent polling it sees the new file.
- Layouts kept in the scene: blocking items tagged `layout.part`
  (plus `layout.shape`, `layout.contacts`, `layout.allow`) are a part's
  proxies. MCP `layout_get` returns or writes them as a layout file for
  headless workers, and `layout_check` reads them when no layout is
  given.
- MCP `layout_check`: checks a part of a multi-agent build against its
  layout (proxy hull, floor / wall / top / on contacts, other parts'
  proxies except allowed pairs) and answers how far off each is in
  millimetres, so an agent can fix a floating or sunk part without a
  shadowed render.
- Agents can start over in the running app: `scene_new` with
  `discard: true` throws away unsaved changes instead of being refused,
  and says so (`discarded_unsaved_changes`, status bar). Without it the
  app still refuses, as before.
- Reference items from scripts and agents: `reference.add`, `reference.reload`
  and `reference.makeLocal` now run without a window (`operandi-mcp`,
  `command_run`). A new Reference item goes to the top of the scene, or
  under the item `parent:` names, instead of next to whatever was
  selected (which nested each new part inside the last one). Reload takes
  `item:` or `filename:`, the Properties Reload button reads only that
  item's file, and Make Local takes `item:`. The bridge's `scene_info`
  lists every Reference item with its file, what it shows and whether the
  file changed on disk since it was read.
- Several copies of Operandi running at once (for example copies agents
  drive over the MCP bridge) no longer overwrite each other's renders in
  the Render window's Recent Frames: each render claims its own slot, and
  saving the list keeps the other copies' renders.
- The headless MCP sidecar (`operandi-mcp`) can render: `render` writes a
  PNG of the session's scene and returns the picture, so agents working
  without the app can look at their result. `renderer: "hydra.storm"`
  renders a quick Storm picture through the bundled Hydra kit; Cycles
  works when the sidecar is built with `--features cycles`. Without a
  render camera it frames every mesh.
- Cached smoke plays back smoothly: the next frames of a simulated
  domain are read ahead while one is shown, instead of each frame being
  read only once it is due, which held the smoke on one frame now and
  then (#1078).
- Sand, snow, soil and slurry: a new Method row on the Material Body tab.
  Position Based solves the material with position-based MPM, which nudges
  it back into shape a few times per step (Iterations) instead of working
  from its stiffness, so it takes far longer steps: a sand column
  simulates about 2.3 times as fast and snow about 1.4 times, a little
  softer than before. MLS stays the default, and older scenes simulate as
  they did. Scenes using it save as native version 152. With Compute
  set to Graphics Card on the Dynamics Solver, Position Based material
  runs whole frames on the graphics card (very close to the CPU's
  result, the same every time on the same machine).
- Cloth has a second Method, VBD (Vertex Block Descent): a few passes per
  step keep stiff cloth stiff with fewer substeps. XPBD stays the
  default. Pick it on the Cloth tab, or with
  `operandi.physics.cloth.set attr:method value:vbd` and `attr:passes`.
- Instancers on simulations: a 3D view now shows how many particles each
  shown simulation has at the current frame (a liquid's particles, a sand
  pile's grains), and warns in orange when it shows more than 100,000
  Instancer copies, with the hint to lower Display Density. Copies on big
  point clouds are made on every core, and `operandi.scene.snapshot`
  keeps a still scene's copies between polls (0.6 s to 0.04 s for 200,000
  copies). Each scatter now has a `count` and a `revision`, and the new
  `matrices:` option (all, none or scatter ids) lets a render bridge ask
  for the 18 MB of rows only when a revision changed.
- Sand, snow, soil and slurry: the Material Body tab has a new Material
  Values section with every number the material law uses (Density,
  Stiffness, Poisson's Ratio, Friction Angle, Cohesion, snow's Critical
  Compression, Critical Stretch and Hardening, slurry's Bulk Modulus and
  Viscosity), and a Preset menu (Dry Sand, Gravel, Packed Snow, Powder
  Snow, Wet Sand, Clay, Mud, Honey and more) that fills them in as a
  starting point. Older scenes simulate as before.
- Liquids look and behave better: velocity moves between particles and
  grid with APIC (new Keep Swirls, on by default, also for liquids in
  older scenes), so swirls and splashes keep their shape; Even Particles
  refills thin spots, thins crowds and keeps stretching sheets from
  tearing early; the surface sits between particles at sub-voxel
  precision (calmer still water, smoother waves); sloped and curved
  bodies are treated by how open each voxel face is, so liquid slides
  down slopes; over-packed liquid spreads back out, so volume holds; new
  Surface Tension (N/m) rounds drops; new Narrow Band keeps particles
  only near the surface for big bodies of water.
- Particles stay lit balls in the viewport farther from the camera,
  instead of turning into flat dots a short way off.
- Mesh Stacks update live while you drag a falloff, a handle or a value,
  even when the stack takes longer to run than the pointer moves: each
  result shows as soon as it is ready and the newest drag step follows.
  Before, a slow stack only updated on mouse-up (#980). Preferences >
  Defaults > Mesh Items > Defer Mesh Stacks During Interaction brings
  back waiting for the mouse-up.
- Falloff items' values are channels: Start, End, Center, Size, Shape,
  Symmetric, Axis, Solid Core, the Custom shape's In and Out, and Noise
  Scale hold keys like any other channel (key lights on the falloff's
  Properties rows, the Channels list, `item.channel`). Every Mesh Stack
  operation the falloff is linked into, on any mesh, follows the
  animation.
- Keys while a tool is on: Shift+W, Shift+E, S, Shift+S, the status
  lights and the Animate ▸ Key entries now key while Move, Rotate, Scale
  or Transform is on, instead of asking you to drop the tool first. The
  tool stays on.
- Smoke and fire simulate much faster: the solver now works only in a box
  around the smoke that grows as it spreads, the air's pressure is solved
  with multigrid, and every step uses all cores. A small fire in a big
  domain went from 26.6 s to 0.95 s a frame in our test; smoke filling
  its whole domain is about twice as fast. Results look the same but
  are not bit for bit the old ones; a cache already made keeps its
  frames until you simulate again.
- Smoke and fire keep the last loaded frame visible while the viewport
  reads the next one. Ray samples stay anchored to the camera, which
  reduces playback shimmer, and fire's heat range is shared across
  frames. Simulated volumes use the flame grid by default, so warm smoke
  does not glow just because it is hot. The viewport blends samples
  across brick edges, and open domain walls draw in clean air (#977).
- Dynamics Solver tab: its settings are split into Solver (what every
  simulation reads), Rigid Bodies (Method, Iterations, Substeps) and
  Particles (Compute). A part is greyed while the solver has nothing it
  reaches, each row's tooltip says which simulations it affects, and a
  line names the members (cloth, smoke, liquid, sand…) whose steps are
  set on their own items. Setting names and scripts are unchanged.
- Particle Surface plays smoothly: every frame's surface is kept once
  built (up to about 1 GB), frames after the current one are built in
  the background, the mesher is about twice as fast, and a hidden
  surface is no longer built for the viewport.
- Particle Surface: wrap simulated liquid, sand or a particle system in one
  smooth, closed mesh that follows it every frame, so water renders as
  water instead of dots. Add it with **Add Particle Surface** on the
  Particles or Material Body tab (or Animate > Dynamics); set Particle
  Radius, Voxel Size, Reach and Smoothing on its tab, and Freeze it into
  an ordinary mesh. New guide page: Particle Surface.
- Properties presets: Presets, One Tab and All Tabs menus at the top of
  the Properties panel save the settings of the tab on show, or of every
  (or chosen) tab, for the kind of thing selected (mesh, light, camera,
  material, shader layer…), and load them onto the selected items as one
  undo step. They are kept in your data folder and work in every scene.
- Keys: each key now carries where it works (a panel, selection modes, a
  tool), and where two could apply the more specific one wins. The Input
  Map file now saves only your changes, so keys added in an update
  arrive without overwriting yours.
- Panel keys: with the pointer over the Items list, L adds a Locator in
  any selection mode. Over the 3D view L keeps its job (Loop in Vertex,
  Edge and Polygon mode). It's an extra key under Add Locator in the
  Input Map.
- Input Map: any action can have more keys, each with its own place
  (anywhere, over a view, over the Items list), selection modes and tool
  state; the **+** on a row adds one and says what the key already does
  there. Clashing keys now warn and stay instead of blocking Save; your
  own key wins over a factory one. New guide page: The Input Map.
- Map Command to Key: right-click a line in the Command History (History,
  Results or Commands) to give it a key, with any arguments it has.
  Scripts get operandi.key.bind, operandi.key.unbind and
  operandi.key.query.
- UV views stay responsive on big meshes: the UV map is worked out once
  per edit and drawn by the graphics card, so a 486k-quad map redraws in
  a few milliseconds instead of seconds, and the Overlap overlay on
  stacked UVs takes about a second instead of minutes.
- LightWave scenes: File > Export ▸ LWS Scene (.lws) writes the layout
  (items, hierarchy, lights, cameras, per-frame animation) with the
  meshes in an .lwo beside it, and File > Import reads .lws files back.
- LightWave objects: File > Import reads .lwo files (layers with their
  pivots and parents, every UV, weight, morph, colour and selection map by
  name, parts, subpatches, surfaces as materials with UV image layers),
  and File > Export ▸ LWO (.lwo) writes them back the same way.
- Muscles: Add Body Muscles gives a bound Biped arm, forearm, thigh,
  calf and chest muscles on each side; Mirror Muscle makes or updates a
  muscle's twin on the other side.
- Muscles: Tension and Bulge have key status lights in Properties, and a
  muscle with Jiggle wobbles live in the 3D view while you drag its ends
  by hand (view only; renders and playback are unchanged).
- Skin influences: any item (a locator, group, mesh or muscle) can move
  part of a bound mesh next to its joints. Add Influence, then Fill by
  Distance or paint its weights.
- Muscles (first slice): a Muscle is a capsule between two items that
  bulges as they come together, with Tension and Jiggle; Attach Muscles
  makes it push a skinned mesh out. Add Arm Muscles gives a bound Biped
  a bicep and tricep on each arm.
- Tools aren't modal (UIC-307, GitHub #36): with a tool on, Properties,
  the Items list, the Mesh Stack and N work. The tool's change so far is
  kept as its own step, the command runs, and the tool starts again.
- Dragged handles stay under the pointer at any depth and angle (GitHub
  #40): axis arrows and Free Move used one scale taken at the orbit
  centre.

- USD import brings animation: moving items, camera lens changes and
  light intensity and colour changes come in as keys, at the file's frame
  rate and range, so a USD export and re-import keeps the motion.

## 0.1.1 (2026-11-24)

- **Updates:** Operandi checks for a newer build each time it starts
  (Preferences > Defaults > Application > Updates; Help > Check for
  Updates). It follows the Test channel by default for now, so new test
  builds, made every night the code changes, are offered as they come
  out; switch to Release to hear only about releases.

- OpenPBR Surface 1.1.2 is Operandi's material model: every Material
  channel has an OpenPBR identity, and new channels cover coat colour,
  IOR, darkening and anisotropy, sheen colour and roughness, thin film,
  Abbe number, transmission scatter, thin walled and subsurface albedo.
  New materials start at OpenPBR's defaults (scenes with them save as
  native version 41).
- MaterialX import and export: File > Import MaterialX… and File > Export
  Material as MaterialX…; the Preset Browser lists `.mtlx` files.
- **Look change:** the Material's Dispersion, stored only before, now
  renders on see-through glass. Older scenes that set it look different.
