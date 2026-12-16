<!-- help-ids: meshop.falloffAdd, meshop.falloffLink, meshop.falloffLinkSet, meshop.falloffMove, meshop.falloffUnlink, meshop.falloffSet, meshop.falloffGroup, meshop.falloffUngroup, Falloffs, Weight Map Falloff, Add Falloff, Falloff Row ; template: concept ; since: 0.1.2 -->
# Falloffs in the Mesh Stack

A falloff sets the strength of a Mesh Stack edit across the mesh or
defines the profile of a primitive. Each step that can use one has its
own **Falloffs** row, so a falloff shapes only the steps it's plugged into.

## Add a falloff to a step

1. In the **Mesh Stack**, click the arrow on the step's row to show its
   **Falloffs** row.
2. Click **(Add Falloff)** under it.
3. Under **New**, pick **Linear**, **Radial**, **Cylinder** or **Noise**
   (a [Noise falloff](../deform/noise-falloff.md) has a **Noise Type** menu).

The new falloff is fitted to the step's shape: a Linear falloff runs along
a primitive's axis, from full at its top to nothing at its base. It is
an item of its own, named after its type (**Linear Falloff**). While only
this mesh's steps use it, the **Items** list shows it under the mesh's
**Stack Helpers** row; once steps on another mesh use it too, it is
listed at the top level like any other item.

## Shape a step with a weight map

A **Weight Map Falloff** shapes a step with the values you painted into a
[weight map](vertex-maps.md) instead of a position in space.

1. Click **(Add Falloff)** under the step's **Falloffs** row and pick
   **New → Weight Map Falloff**. Primitives don't offer it: they are shaped
   by position.
2. On its tab, choose the map in **Weight Map**. The falloff's name follows
   it, for example **Weight Map Falloff (Weight)**.
3. Set **Strength** to scale every value (100% uses them as painted).

Each point takes its value from the map exactly: 0.5 moves it half as far,
a negative value pushes the other way and a value over 1 goes further.
Points with no value in the map don't move. With **Weight Map** set to
**(none)** every point gets the full effect; a map the mesh doesn't have
moves nothing. The row's **Invert** uses 1 minus the value, before
**Strength**. A stack that holds a Weight Map Falloff isn't kept between
0% and 100%, so those values come through.

## Use a custom curve

On the falloff item's **Falloff** tab, choose **Shape → Curve** for a Linear,
Radial or Cylinder falloff. The graph starts with the same fade as Linear.
[Add, drag or remove keys](../interface/action-centers.md#draw-a-custom-falloff-curve)
to change how the linked steps fade. A drag previews the operation and takes
one Undo step. The keys save with the falloff item.

## Stack several falloffs on one step

Click **(Add Falloff)** again to add another falloff. Each new falloff
goes on top of the ones already there, and the **Falloffs** row lists
them top to bottom.

The step's strength at each point comes from the stack, bottom first:

1. The bottom falloff gives the starting strength.
2. Each falloff above it is combined with the strength so far, using its
   **Blend**.
3. After every falloff the strength is kept between 0% and 100%.

So a Linear falloff with a Noise falloff above it set to **Multiply**
gives a fade that's broken up by the noise.

## A falloff row's settings

Click a falloff's row (or its tab in **Properties**). The **Falloff Row**
section at the top holds the settings for this falloff in this step:

| Setting | What it does | Default |
|---|---|---|
| **Enable** | Uses the falloff, or skips it. The eye on the row does the same. | On |
| **Invert** | Uses 100% minus the falloff's strength. | Off |
| **Blend** | How the falloff combines with the ones below it: **Override** uses only this falloff; **Add**, **Subtract**, **Multiply**, **Min** and **Max** combine the two. | **Override** for the bottom falloff, **Add** for the ones above |

The bottom falloff that's on starts the strength, so its **Blend** changes
nothing and is greyed out.

These settings belong to the row, not to the falloff item. A falloff
shared by two steps can **Add** in one and be inverted in the other.

With every falloff in the stack turned off, the step works as if it had no
falloff at all, at full strength everywhere.

## Reorder falloffs

Drag a falloff's row onto another falloff's row to put it just below that
one. Drag it onto the **Falloffs** row to put it on top. With **Add** the
order doesn't matter; with **Subtract**, **Override** and the others it
does.

## Change a falloff

Select the step. **Properties** shows the step's own tab and, beside it,
a tab named after its falloff, with the falloff's **Falloff Type** and its
values (**Start** and **End**, or **Center** and **Size**, and **Shape**).
Clicking the falloff's row in the list brings that tab up.

For a **Linear** falloff, **Symmetric** controls what happens outside its
two endpoints. **None** keeps full strength before **Start** and zero
beyond **End**. Choose **Start** to make the strength rise again beyond
**End**, or **End** to make it fade again before **Start**. This setting
applies to every step that uses the falloff item.

A **Radial** or **Cylinder** falloff also has **Solid Core**: the share
of its radius, from 0 to 100%, that stays at full strength. **Shape**
then eases the weight over the rest of the radius, so 50% gives a
constant middle and a soft edge over the outer half. At 0% (the default)
the shape runs from the centre; at 100% the falloff has a hard edge.

With the step selected, drag a falloff point or its coloured axis line in
the view. You can grab these handles where they overlap the mesh. In
**Item** mode, the handle takes the press before an item drag can start.

A falloff works in the mesh item's own space: its values (and its item's
**Position**, **Rotation** and **Scale**) are measured from the mesh
item, not from the world. Moving, turning or scaling the mesh item never
changes what the falloff does to it, and the view draws the falloff
where it acts, carried along with the mesh item. Values typed in the
falloff's tab are in the mesh item's space; dragging a handle in the view
puts it under the cursor. To move, turn or scale the falloff as a whole,
click **Select Falloff Item** and change its **Position**, **Rotation**
and **Scale**.

A falloff shared by several mesh items still works in each item's own
space. The view draws it with the selected item that uses it, or, when
none is selected, with the first item in the list that uses it.

### Animate falloff values

Use the key lights beside the falloff's values to key them on the timeline.
The available channels depend on the falloff type. For example, a Linear
falloff has **Start** and **End** channels, while a Radial falloff has
**Center** and **Size**. Every operation linked to the falloff reads the
same animated values.

## Share one falloff between steps

Click **(Add Falloff)** under another step and pick the falloff under
**Existing**. Both steps now follow the same falloff item: change it once
and both update. The falloff's tab says how many steps use it.

## Group falloffs

To blend some falloffs together before they meet the rest, put them in a
group. Pick **(Add Falloff)**, then **New > Falloff Group**. The group's
row has an arrow. Under it are its own rows and its own
**(Add Falloff)** row. The rows in a group blend bottom first, the same
way a step's falloffs do. The group's weight then blends in as one row,
using the group row's own **Enable**, **Invert** and **Blend**. A group
with no rows on is skipped.

Groups can hold groups. You can share a group from **Existing**. A group
can't hold itself, either directly or through another group. Click a row
inside a group to set its **Enable**, **Invert** and **Blend** in the
**Group Row** section of the tab. Use **Select Falloff Item** to change
its shape. Drag rows to reorder them within their group.

To group falloff rows you already have, click one, **Ctrl+click** the
others in the same list, then right-click and pick **Group**. They move
into a new group in their place. **Ungroup** on a group row puts its rows
back. Drag rows onto a group's row to move them in, or onto a row of the
step (or its **Falloffs** row, for the top) to move them out.

## Remove a falloff

Right-click the falloff's row and choose **Remove Falloff**, or click
**Remove Falloff** on its tab. The falloff item stays in the scene, so you
can plug it in again. Deleting the falloff item removes it from every step
that used it.

## What a falloff does to each step

- Steps that move points (**Push**, **Jitter**, **Edge Slide**,
  **Edge Relax** ...) move each point by the falloff's strength at its old
  place.
- Deformers (**Bend**, **Twist**, **Magnet**, **Lattice**, **Wrap** ...)
  move each point by the falloff's strength there, on top of their own
  **Strength**.
- **Polygon Bevel**, **Smooth Shift** and **Thicken** weigh their shift
  and inset by it, as their tools do.
- Primitives (**Cube**, **Sphere**, **Cylinder**, **Cone**, **Capsule**,
  **Ellipsoid**, **Torus**) use the weight as a shape profile, just like
  their direct modelling tools. At the default **Falloff Scale** of 0%,
  each radius is multiplied by the weight. With a fitted Linear falloff,
  a cylinder keeps its original radius at the thick end, tapers to half
  its radius halfway along, and comes to a point at the thin end.
  **Falloff Scale** sets the percentage of the original radius to keep
  at zero weight. Set it to 100% to turn off the radius taper.
  **Falloff Offset** and **Falloff Twist** still reach their full values
  at full weight.
- The clone steps (**Array**, **Clone**, **Mirror**, **Radial Array**,
  **Radial Sweep**, **Scatter Clone**, **Curve Clone**, **Pen Clone** and
  **Curve Extrude**) have a **Falloffs** row and keep the falloffs you
  plug in, but the falloffs don't change them: every copy keeps its
  place, size and count. To fade copies, put a step that moves points,
  such as **Push**, above the clone step and give that step the falloff.
- A step that adds or removes points, such as **Subdivide** or the
  slices (**Loop Slice**, **Primitive Slice** ...), and the UV
  and vertex map steps aren't shaped yet: their row says "Not shaped by
  falloffs yet".

Only the steps that can use a falloff have a **Falloffs** row. Booleans,
drills, curve steps and the **Symmetry** and **Set Work Plane** steps
don't.

## Older scenes

Scenes saved with a **Falloff** step open with that step turned into a
falloff item, plugged into each step above it that has a **Falloffs** row,
so those steps can still use it. Saved primitive **Falloff Scale** values
now set the radius at zero weight.

Scenes saved before falloffs could be stacked open with each falloff
turned on, not inverted, and blending as it did, so they look the same.

Scenes saved before falloffs followed their mesh item open with each
falloff's Position, Rotation and Scale changed so it shapes its mesh as it
did. A falloff that sat on a moved mesh ends up with no transform of its
own. A falloff shared by meshes in different places matches the first of
them in the **Items** list.

## Scripts

- `meshop.falloffAdd type:linear` adds a new falloff to the selected step
  (or the one named with `op:op:<item>:<op>`).
- `meshop.falloffLink falloff:<id>` plugs an existing falloff item in, on
  top.
- `meshop.falloffLinkSet falloff:<id> enable:false invert:true
  blend:multiply` sets that falloff's row in the step.
- `meshop.falloffMove falloff:<id> position:0` moves its row; 0 is the
  bottom.
- `meshop.falloffUnlink falloff:<id>` takes it out.
- `meshop.falloffSet falloff:<id> layers:<json>` sets its values.
- `meshop.falloffAdd type:group` adds a new, empty falloff group.
  Add `group:<id>` (the group's item id) to `meshop.falloffAdd`,
  `meshop.falloffLink`, `meshop.falloffLinkSet`, `meshop.falloffMove` or
  `meshop.falloffUnlink` to work on that group's rows.
- `meshop.falloffGroup falloffs:<id>,<id>` groups rows in place and
  `meshop.falloffUngroup falloff:<group id>` puts a group's rows back.

## Related

- [Tool steps in the Mesh Stack](mesh-stack-tool-steps.md)
- [Mesh Stack selections](mesh-stack-selections.md)
