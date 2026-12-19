<!-- help-ids: operandi.generator.set, operandi.pushApart.set, operandi.replicator.detach, operandi.replicator.set ; template: concept ; since: 0.1.0 -->
# Duplicate tab

The **Duplicate** tool tab makes copies: in a line, a grid, round a circle,
along a path, scattered, or mirrored. Most tools come in up to four
versions:

| Version | Makes |
|---|---|
| Plain (**Clone**, **Array** ...) | Copies of the selected geometry inside the same mesh. |
| **Instance** (Alt-click, or its own button) | Mesh Instances: new items that share the source item's mesh, so editing one edits them all. |
| **Instancer** | One **Instancer** item with a point per copy, drawn as boxes until shaded. Light on memory for thousands of copies. |
| **Transform** | No copies: moves the selected *items* onto the places the tool works out, one item per place. |

You can also make an empty Instancer by hand: **Add Item ▾ › Particles ›
Instancer** in the Items list (or type `item.create replicator`). In its
**Instancer** tab in Properties, pick a **Point Source** (the mesh whose
points place the copies) and a **Prototype** (the item copied). It shows
nothing until both are picked.

Moving, rotating or scaling the Instancer item moves, turns or scales all
its copies with it, about the Instancer's own position. Moving the mesh
whose points it uses moves them too; a group that holds both moves them
once. The **Prototype**'s own position doesn't matter.

More on the **Instancer** tab:

- **Point Source** can also be a **Surface Generator** (**Add Item ▾ ›
  Particles › Surface Generator**). Pick a mesh as its **Source** and it
  spreads points over that mesh's polygons, about one per **Spacing** ×
  **Spacing** (in metres); **Seed** changes where they land. A smaller
  Spacing keeps the points you have and adds more, and editing one polygon
  only moves the points on it. With **Align to Normal** each copy stands
  along its polygon's normal (its Y axis), so **Random Rotation Y** spins
  copies on the surface. One generator can feed several Instancers. Good
  for scattering stones or plants on a ground mesh.
- **Max Points** (on both generators, 1,000 to start) is a safety limit:
  when Spacing would make more points than that, the generator spreads
  them wider so they still cover the whole Source, and the count under
  the settings says how many Spacing alone would make. Raise it when you
  need more; 0 means no limit. Scenes saved before Max Points existed
  open with no limit.
- A **Curve Generator** (**Add Item ▾ › Particles › Curve Generator**)
  places points along the curves of its **Source** mesh instead: one at
  each curve's start and then one every **Spacing** metres (a closed curve
  doesn't repeat its start). With **Align to Curve** each copy's X axis
  follows the curve and its Y axis stays upright. Good for fence posts,
  lamps along a road or beads on a wire. Editing one curve leaves the
  copies on the other curves alone.
- A **Push Apart** (**Add Item ▾ › Particles › Push Apart**) sits between
  a generator (or a mesh) and the Instancer so copies don't overlap: set
  its **Input** to the generator and pick the Push Apart as the
  Instancer's **Point Source**. It reads the copies' sizes from that
  Instancer's prototypes, random scale and rotation included. **Shape**:
  **Sphere** (round each copy), **Footprint** (its width only, so trees
  and posts can stand close) or **Detailed** (a cluster of spheres that
  follows the mesh, for long or odd shapes). **Mode**: **Push Apart**
  moves crowded points apart, sliding along the surface or curve they came
  from, over a number of **Iterations**; with **Remove Leftovers** the
  ones still overlapping are dropped. **Remove Overlaps** only drops.
  **Padding** keeps extra room. The result depends only on the points and
  settings, so it's the same every time, and moving or animating the
  source moves the copies as one.
- **Edit Points** shows the hidden point cloud and selects it, so you can
  move, add or delete copies' points (with a Surface or Curve
  Generator, **Select Generator** selects it).
- **Assign Instance Ids** gives every point a fixed id. Each copy then
  keeps its random values when you add, delete or reorder points, or
  change **Density**. Clouds made by the Instancer versions of the tools
  and by Mesh Paint get ids already. One undo step.
- **Extended options**: turn on **Preferences › Defaults › Mesh Items ›
  Extended Instancer Options** and the Instancer tab shows more.
  **Use Weighted Variants** lists the items copies pick from, each with a
  **Weight** (2 shows twice as often as 1) and an on/off check; **Pick**
  chooses Random (by weight), Point Map (Mesh Paint's choice per point)
  or Sequential (in turn by id). **Add Variant** and the × button edit
  the list; **Use Prototype** goes back to the Prototype alone.
  **Any Item Type** lets the Prototype (or a group's members and the
  variants) be lights, cameras and locators too; a locator with
  **Hierarchy** copies everything under it. The **Time** rows give each
  copy its own time in the prototype's animation: **Time Offset** (every
  copy that many seconds behind), **Random Time Offset** (up to that much
  more, per copy), **Speed** and **Random Speed** (percent), and **Time
  Loop** (Hold, Loop or Ping-Pong within the scene's range). Copies of
  flickering lights or a rig of moving parts then don't move in
  lockstep. Deformed meshes still show the scene's time.
  **Viewport Detail** keeps big fields quick to navigate: past the
  **Detail Distance** from the view (or everywhere, at 0) copies draw as
  a **Proxy** (a lighter mesh you pick, placed like each copy), a
  **Bounding Box** or a small **Point** marker. Renders and Freeze always
  use the full copies.
  Shaded copies of one prototype are drawn together on the graphics
  card, the prototype's shape built once, so tens of thousands of copies
  still orbit smoothly. With **Transparency** overrides on inactive items,
  or a see-through or cut-out material on the prototype, the copies are
  drawn one at a time instead: they look the same, only slower.
- To give each copy its own colour in renders, add a **Variation
  Texture** to the prototype's material and set its **Source** to
  **Particle**: every copy reads its own random number (from the
  Instancer's **Seed**) on the texture's gradient. An ordinary mesh reads
  0. The viewport shows every copy at the gradient's start; the render
  shows the variation.
- In Item mode, click a copy in the view to select its Instancer. The
  nearest surface takes the click, so a copy wins over a mesh behind it.
  The pointer over a copy pre-highlights the whole Instancer, and a
  selected one shows all its copies in the selection color: boxes as
  colored boxes, shaded copies as **Item Highlight** says (an outline by
  default).
  With the extended options on, that click also picks the copy (Shift+click adds more of
  the same Instancer's copies) for the **Picked Copies** rows: with one
  copy picked, **Copy Offset**, **Copy Rotation**, **Copy Scale** and
  **Copy Variant** change only that copy; **Hide Copies** hides the picked
  copies, **Reset Copies** gives them back what the Instancer gives them,
  and **Clear Overrides** does that for every copy. **Detach Selected**
  turns the picked viewport copies into items beside the Instancer, even
  if **Density** would leave them out of the render. When **Hierarchy** is
  on, each detached item keeps its copied children. The original copies
  are hidden in the Instancer. Overrides follow stable ids when other
  points change (a generator's points, or
  **Assign Instance Ids**).
- To turn the copies into ordinary instance items, right-click the
  Instancer (or its group) in the Items list and choose **Freeze
  Instancer**. It keeps the copied children when **Hierarchy** is on and
  preserves point clouds shared by another Instancer.

**Convert to Instancer** (type it in the command line) goes the other
way: select the original mesh last and its loose copies before it (moved,
turned or evenly scaled copies, even ones baked into the points), and
they become one Instancer of the original with a point per copy. Mirrored
copies and meshes of a different shape are left as they are.

Each tool has a *generator* (where the copies go) and an *effector* (what
happens to them), shown as sections in **Tool Properties**. Most wait for
a first click in the view before they start.

| Tool | Copies |
|---|---|
| [Clone](clone.md) | in a line |
| [Array](array.md) | in a 3D grid |
| [Radial Array](radial-array.md) | round an axis |
| [Scatter Clone](scatter-clone.md) | at random in a box |
| [Mirror](mirror.md) | across a plane |
| [Path tools](path-tools.md) | along a curve or a path you click out |
| [Radial Sweep](radial-sweep.md) | swept round an axis into one shape |
| [Symmetrize](symmetrize.md) | one side over the other |

Also on the tab: [Bridge](bridge.md), [Tack Tool](tack-tool.md),
[Duplicate and Duplicate Hierarchy](duplicate-item.md),
[Mesh Paint](../modeling/mesh-paint.md), [Patch](../modeling/patch.md)
(as **Patch Curves**) and the [Paste Tool](../modeling/cut-copy-paste.md).
