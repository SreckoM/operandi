<!-- help-ids: operandi.graph.openLevel ; template: panel ; since: 0.1.0 -->
# The Mesh Stack as a graph

A mesh's **Mesh Stack** can also be shown as boxes and wires on the
**Schematic**. It's another view of the same stack: what you change in
one shows in the other at once, and every change is an undo step, as in
the list.

## Opening it

- In the Mesh Stack panel, click **Graph** (it shows once the mesh has a
  step). The Schematic opens on the stack.
- On the Schematic, a mesh item whose stack has steps has a go-in mark in
  its header's corner: double-click the mark.

The breadcrumb at the top of the Schematic reads **Scene › Cube Stack**.
Click **Scene**, or press Cmd+Up (Ctrl+Up on Windows and Linux), to go
back to the rig.

## What it shows

- **Base Mesh**, then each step in stack order, then **Result**: the
  mesh the 3D view, render and export show. Base Mesh and Result can't be
  deleted.
- The wires between them are the stack order: the mesh goes from the Base
  Mesh through each step to the Result. Only the wires set the order;
  where a box sits doesn't. Each step on the chain has its place as a
  number in its title ("2 · Bevel").
- An **unplugged** step sits off the chain: it keeps its settings but
  isn't worked out, so the mesh goes past it. It's drawn faded with "–"
  instead of a number, and the Mesh Stack panel lists it below Base Mesh
  as "Unplugged · …".
- A step that's turned off (its eye in the list) is drawn faded with
  "(off)"; it passes the mesh through.
- A step that failed is drawn red with "(failed)"; point at it to read
  why. It passes the mesh through and the rest keeps working.
- A step that reads other meshes (a Boolean's driver surface, the meshes
  Merge Meshes takes in) has an input for each, wired from that mesh's
  node above it.
- A step that works on part of the mesh has a **selection** input, and a
  step that can be shaped has a **falloff** input. Its selection rows are
  drawn below it as a **chain**: each row's node takes the selection made
  by the rows below it and passes its result up, and the top row feeds
  the step, as the rows add up in the list (bottom first). Falloffs chain
  the same way.
- **Symmetry** and **Set Work Plane** steps don't change the mesh: they
  set something for the steps after them, until the next step of the
  same kind. They stay on the chain, and the steps they act on say so in
  their title: "· mirrored X" on a step whose selection Symmetry mirrors,
  "· on Work Plane" on a shape or primitive Set Work Plane places.

To mirror one step's selection only, add a **Symmetric** row to its
selection, on top of the rows it should mirror (with Blend Mode Add to
keep the original as well): on the graph it's a node in the chain that
takes the selection below it and gives it back mirrored. To mirror the
mesh itself, use a **Mirror** step.

### Port types

Every port has a type, shown by its colour and shape, and a wire only
joins two ports of the same type:

- **mesh**: one mesh. An input marked `[]` (Merge Meshes' `sources`)
  takes several wires, one mesh each, in order.
- **curve**: the curves of a linked mesh, for steps that follow a curve
  (a Spline deformer's `curveItem`). A linked mesh has a `mesh` and a
  `curve` output.
- **selection**: which points, edges or polygons a step works on.
- **falloff**: how strongly a step acts across the mesh.

## Changing it

- **Add a step:** right-click empty space (a click, not a drag), or
  press **Tab** with the pointer over the graph. The **Add Mesh
  Operation** browser opens, the same list as the Mesh Stack's **Add
  Operator**, with its search field ready: type part of a name and pick
  one. The new step appears where you clicked, **unplugged**: wire it in
  when it's ready. Right-click a step or the Base Mesh and choose **Add
  Step After…** to put it straight on the chain right after that one.
- **Add a step into a wire:** point at a wire (it lights up), then
  right-click it, or click it to select it and press **Tab**. The step
  you pick goes between the wire's two boxes; if there isn't room, the
  boxes from there on move along to make some. It's one undo step.
- **Add a step from a wire:** drag from a step's mesh output (or the Base
  Mesh's) and let go on empty space: the browser opens, and the step you
  pick goes right after that one. Dragging from a step's mesh input puts
  the new step right before it; from Result's input, at the top.
- **Move a box:** drag any box, Base Mesh and Result too: it stays where
  you let it go, and the places are saved with the scene. Moving a box
  is an undo step, and doesn't change the stack order.
- **Move a step in the stack:** drag its box onto a wire of the chain
  (the wire lights up) and let go: it goes into the chain there, and its
  old neighbours join up. Wiring a step's output back into an earlier
  step's input also moves it there. The step moves in the list too.
- **Skip steps:** wire a step's (or the Base Mesh's) output into a later
  step's input, or into Result. The steps in between come off the chain
  and stay where they are, unplugged: with A → B → C → D, wiring B into
  D leaves C unplugged and gives A → B → D.
- **Unplug a step:** drag the wire coming into it off into empty space,
  or click that wire and press Delete. The steps on either side join up.
  To plug it back in, drag a wire from a step's (or the Base Mesh's)
  mesh output to its input, or from its output to the next step's input
  or Result.
- **Link another mesh:** drag from that mesh's node to the step's input
  (`driver`, `sources`). Drag the wire off into empty space to unlink it.
- **Share a selection or a falloff:** drag from its node to another
  step's `selection` or `falloff` input: it's added on top of that step's
  rows. Drop it on a row's input instead to put it right below that row
  (under a Symmetric row, say, to mirror it). Both steps now use the same
  item, as when you link an existing one in the list. Drag a wire off
  into empty space to unlink the row it comes from; the rows around it
  join up.
- **Select a wire:** click it; it's drawn in the highlight colour.
- **Select a step:** click it. Its row is selected in the Mesh Stack
  panel, and the 3D view shows the mesh at that step, as clicking the row
  does. Click Base Mesh to select its row.
- **Delete:** select a step and press Delete. Deleting a linked mesh's,
  selection's or falloff's node unlinks it from the steps; the item
  itself stays in the scene.
- **Go into another mesh:** double-click a linked mesh's node (or the
  go-in mark) to show that mesh's own stack.

## Baking steps into the Base Mesh

Right-click a step for its menu:

- **Freeze** bakes that step and every step below it into the Base
  Mesh: they become plain geometry and leave the stack. The steps above
  it stay live and now start from the baked mesh. It's one undo step,
  and the same as **Freeze** in the Mesh Stack panel's row menu.
- **Duplicate and Freeze** makes a new mesh item with those steps
  baked, and leaves this one as it is.
- **Delete** deletes the step.

Right-click **Result** and pick **Freeze All** to bake the whole stack:
the mesh keeps its shape with no steps left, and the Schematic goes
back to the page you came from. A step that failed can't be
frozen; the status line says why.

Right-clicking a linked mesh offers **Go In** and **Unlink**; a
selection or falloff node offers **Unlink**.

A **Stash** step's menu also has **Stash** (or **Update Stash** once it
holds a copy) and **Clear Stash**: see
[Stash](mesh-stack-tool-steps.md). A Stash step holding a copy says
"· stashed" in its title.

A step can't read another step of its own stack: the list couldn't show
that branch, so the wire is refused. Wire in another mesh item instead.
A wire between two different types is refused too, and the status line
says which types they are.

New selections and falloffs are added in the Mesh Stack panel; the graph
shows them once a step uses them.

A box you haven't moved is laid out from the stack order: the chain in a
row, linked meshes above it, selections and falloffs below, unplugged
steps past Result.

Scripts reach the same graph with the `operandi.graph.*` commands on the
level `stack:<item id>`: see [the Schematic](../rigging/schematic.md).
