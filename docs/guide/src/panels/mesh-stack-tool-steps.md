<!-- help-ids: edge.bridge.item, poly.loopSlice.item, poly.thicken.item, poly.setType.meshop.item, edge.slide.item, setvmap.subd.item, hardedge.meshop.item, hardedgeconvert.meshop.item, freeze.meshop.item, chamfer.edit.item, pmodel.partTag.item, assignselectionset.meshop.item, curveconvert.meshop.item, curveWinding.meshop.item, curvefill, curveBoolean.meshop.item, pmodel.edgeToCurve.item, cRebuild.mOp, curve.rebuildSpan, laceGeom, uvtransform, deformer.rebind, curve.sweep, curve.extrude.item, curve.clone.item, pen.clone.item, radial.sweep.item, prim.text.item, prim.arc.item, uv.create.item, uv.relax.item, uv.pelt.item, uvflip.meshop.item, uvconvert.meshop.item, setvmap.create.item, setvmap.weight.item, setvmap.flood.item, setvmap.rgb.item, setvmap.seam.item, setvmap.vnorm.item, pmodel.geodesic.mOp, Create UV Map, UV Relax, UV Unwrap and Relax, UV Flip, Convert UV to Mesh, Create Vertex Map, Set Weight, Flood Weight, Set RGB, Set Seam, Set Vertex Normals, Geodesic Weight, Curve Convert, Curve Winding Aligner, Curve Fill, Curve Boolean, Curve Rebuild, Curve Rebuild Spans, Lace Geometry, UV Transform, Curve Sweep, Assign Selection Set, Set Polygon Type, Hard Edge, Hard Edge Convert, Freeze, Part Tag ; template: concept ; since: 0.1.2 -->
# Tool steps in the Mesh Stack

Many modeling tools can also be a step in a mesh's **Mesh Stack**, so you
can change their values later without rebuilding the mesh. A step runs
the same code as its tool, so the tool and the step give the same result
from the same values. Add one from the stack's **Add Operator** list. Its
values show in **Properties**, and its **Selection** section says which
part of the mesh it works on (see
[Mesh Stack selections](mesh-stack-selections.md)).

With nothing in its **Selection**, a step works on the whole mesh: every
polygon, or every edge for the edge steps.

## The steps

| Step | Folder | Works on | What it does |
|---|---|---|---|
| **Bridge** | Edit | Edges | Joins two edge runs or loops with new polygons, as [Bridge](../duplicate/bridge.md). With nothing selected it bridges the mesh's open borders, so two loose pieces with one open border each join up. |
| **Loop Slice** | Edit | Edges | Cuts loops across the ring of each chosen edge, as [Loop Slice](../edit/slice-tools.md). With a **Count** above 1 the loops are spaced evenly and **Position** is set aside. |
| **Hard Edge** | Edit | Edges | Marks the chosen edges hard (or, with **Hardness** set to **Soft**, soft) and rebuilds the vertex normals. **Mode: By Angle** takes only the chosen edges sharper than **Angle**. **Clear Other Hard Edges** softens the rest. |
| **Hard Edge Convert** | Edit | Edges | Turns every chosen edge where the shading splits into a hard edge; other edges keep what they had. It can also remove the normal map and the smoothing groups (always for the whole mesh). |
| **Freeze** | Edit | Polygons | Turns subdivision polygons, curves and patches into plain polygons part way up the stack, as [Freeze](../edit/freeze.md) does, at the mesh's own subdivision level, so the steps above work on the frozen shape. Turn a kind off (**Subdivs**, **Catmull-Clark**, **Curves**, **Bezier**, **B-Spline**, **Spline Patch**) to leave it as it is. **Freeze Curves As**, **Fixed Spans** and **Curve Refinement Angle** work as in the Freeze dialog. **Polyline**, **Text** and **Curve Fill** are greyed: lines are already straight, and the Text and Curve Fill steps already make polygons. With nothing to freeze the mesh passes through unchanged. |
| **Edge Slide** | Edge | Edges | Slides the chosen edges along their neighboring edges, as [Slide](../edit/slide.md), by **Percent** or by **Distance**. |
| **Chamfer Edit** | Edge | Polygons | Reworks a chamfer or bevel made lower in the stack: pick its strip polygons, then change **Offset**, **Segments** and **Depth**. |
| **Polygon Bevel** | Polygon | [Bevel](../modeling/polygon-bevel.md) with every option of the tool: **Shift** and **Inset** with their **+/-** random ranges, **Edges**, **Use Material** and **Material Name**, **Group Polygons**, **Segments**, **Square Corner**, **Edge Rail**, **Offset Even**, **Thicken Polygons**, **Max. Smoothing Angle**, **Use Vertex Normal Map**, **Open Boundary**, **Auto Weld** and **Weld Range**, **Falloff Weight**, **Falloff Shift**, **Falloff Inset** and **Make UVs**. Rows that do nothing with the current values are greyed, with the reason, as in the tool panel. **Reverse Direction**, **Reverse Inset**, **Keep Aspect** and **Profile Start Index** shape a bevel profile; a step has no profile yet, so they stay greyed. Turn either falloff switch off to apply its amount at full strength. |
| **Thicken** | Polygon | Polygons | [Smooth Shift](../polygon/smooth-shift.md) with **Thicken** on: a sheet gets a back side and walls. **Offset** sets the thickness. |
| **Set Polygon Type** | Polygon | Polygons | Makes the chosen polygons plain faces, **Subdivision** polygons or **Catmull-Clark** polygons. It sets the type rather than switching it, so it gives the same result every time. |
| **Part Tag** | Polygon | Polygons | Gives the chosen polygons a part name, as [Set Part](../polygon/part-material.md). |
| **Assign Selection Set** | Selection | Polygons | Stores the chosen polygons as a selection set called **Name**, so steps above it can pick them with **Select by Selection Set**. |
| **Set Edge Weight** | Vertex Map | Edges | Gives the chosen edges a subdivision weight, as [Edge Weight](../edge/edge-weight.md). **0%** removes their weights. |
| **Radial Sweep** | Duplicate | Edges | Spins a profile round an axis into a surface, as [Radial Sweep](../duplicate/radial-sweep.md). With nothing selected the whole mesh is the profile, and its lines and curves are used up. |
| **Text** | Create / Primitives | Adds | Adds the letters of **Text** as flat polygons, as the [Text](../modeling/text.md) tool. Empty text adds nothing. |
| **Arc** | Create / Primitives | Adds | Adds an arc-shaped polygon round **Center**, starting toward **Start** and turning **Angle** toward **End**, as the [Arc](../modeling/arc.md) tool. |

## Curve steps

These steps work on the curves in the mesh. Polygons among the chosen
elements pass through unchanged, and with nothing selected a step uses
every curve. **Curve Sweep**, **Curve Fill** and **Curve Rebuild** have no
**Selection**: they always use every curve (Curve Sweep's **Curve Index**
picks some).

| Step | Works on | What it does |
|---|---|---|
| **Curve Extrude** | Polygons, along a curve | Extrudes the chosen polygons along a path, as [Curve Extrude](../duplicate/path-tools.md). Pick a mesh in **Path Item** and the polygons follow **every curve** in it, one extrusion each; **Curves** picks some of them by number, counting from 0 (`1`, `0,2`, `0-1`; empty means all). The step stays live: reshape, move or hide that mesh and the extrusion follows. With no **Path Item** it uses the path drawn with the tool. **Start** and **End** keep only part of the curve, measured along its length, and **Slide** moves that part along it (round and round on a closed curve; on an open one the part shortens at the end). **Start at Source** on lays the part's start on the polygons; off, the polygons move onto the curve. **Align to Normal** first turns the polygons to face along the curve. A whole closed curve makes a ring with no caps. A new step starts with **Start at Source** off, **Cap Start** on and **Invert** off, which makes an inside-out tube whichever way the polygons face: tick **Invert** for a normal solid. |
| **Curve Clone**, **Pen Clone** | Polygons, along a curve | Copies the chosen polygons along a path, as [Curve Clone](../duplicate/path-tools.md), with the same **Path Item**, **Curves**, **Start**, **End**, **Slide** and **Align to Normal**. With **Start at Source** off the original stays where it is and every copy sits on the curve. Pen Clone puts one copy on each of the curve's points (with Start or End set, also one where the part starts and ends). |
| **Curve Sweep** | Curves | Puts a round tube of diameter **Size** along each curve. **Steps** sets how many rings follow the curve (or **Auto** adds them where it bends), **Rotation** rolls the tube and **End Caps** closes its ends. **Curve Index** picks curves by their order, for example `0,2`. The curves stay. |
| **Curve Fill** | Curves | Fills each closed curve with a flat polygon, as [Make Curve Fill](../curve/curve-commands.md). **Delete Source Curve** (on at first) removes the curves; **Flip Source Curves** turns the fills over. |
| **Curve Boolean** | Curves | Cuts the chosen closed curves against the others: **Slice**, **Union**, **Intersect** or **Subtract**. With nothing selected the curves cut each other. |
| **Edges to Curves** | Edges | Turns the chosen edges into curves, joined end to end (**Continuous**) or one per edge (**Separate**), as lines, Curves or Beziers. With nothing selected it traces the open borders. **Delete Geometry** removes the polygons the edges came from. |
| **Curve Rebuild** | Curves | Rebuilds each curve through evenly spaced points: **Point Count** points, or one every **Point Spacing**. |
| **Curve Rebuild Spans** | Edges | Splits each chosen span of a curve into **Count** spans, or one every **Distance**, keeping its shape; the curve comes out as a Bezier. **Offset Amount** pushes the new knots (all knots with **Effect All Points**) along the **Offset Vector**, the curve's own bend (**Curve Normal**) or the **Alignment Mesh**'s surface (**Mesh Normal**), by **Apply**. **Base Position: Mesh Position** first snaps the knots onto the Alignment Mesh, found by **Normal Method** within **Max Search Distance** (0 is no limit). **Falloff By Parameter** fades the push toward the original knots. |
| **Lace Geometry** | Curves of another mesh | Adds a capped tube along curve **Guide Curve ID** (counting from 0) of the **Guide Mesh**, from **Start** to **End** of its length. **Shape** is Circle, Oval, Square or Rectangle (**Sides**, **Aspect Ratio**, **Radius**, **Shape Angle**); rings follow bends wherever the curve turns more than **Refinement Angle**. **Make UVs** writes the Texture map, repeating every **Pattern Size** along the tube. The mesh's own geometry stays. |
| **Curve Convert** | Curves | Converts curves of one type (**From**) to another (**To**): Curve, Bezier or B-Spline, as [Convert Curves](../curve/offset-convert.md). It starts as Curve to Bezier. |
| **Curve Winding Aligner** | Curves | Makes every closed curve run the same way round, as [Align Winding](../curve/curve-commands.md). **Merge Curves** first joins open curves that meet end to end; **Reverse** turns them all the other way. |

## UV and vertex map steps

These steps write into a mesh's UV maps and vertex maps. A step names its
map in **UV Map** or **Map Name**; a map that doesn't exist yet is made.

| Step | Works on | What it does |
|---|---|---|
| **Create UV Map** | Polygons | Projects the chosen polygons into the map using the mesh’s own coordinates. **Automatic** fits the shape to the polygons. **Manual** uses **Center**, **Size** and **Rotation**. See [Project](../uv/project.md) for the projection types. |
| **UV Relax** | Polygons | Relaxes the chosen polygons' UVs, as the UV Relax tool. **Iterations** starts at 0, which leaves the UVs alone, so raise it to see a change. Polygons not chosen stay still. |
| **UV Unwrap and Relax** | Polygons | A UV Unwrap followed by a UV Relax, each switched on or off with its own checkbox and with its own **Iterations**. |
| **UV Flip** | Polygons | Mirrors the chosen polygons' UVs in U or V about their middle, as [Flip UVs](../uv/flip-uvs.md). **Flip per Polygon** flips each polygon on its own. |
| **Convert UV to Mesh** | Polygons | Replaces the mesh with its flat UV layout: U along X, V along Y. |
| **Create Vertex Map** | Whole mesh | Adds an empty map called **Map Name**: Weight, UV, Morph, RGB or RGBA. |
| **Set Weight** | Points | Gives the chosen points **Map Value** in a weight map, or adds it with **Additive**. |
| **Flood Weight** | Points | Sets every chosen point to 100% (**High**) or 0% (**Low**). |
| **Set RGB** | Points | Gives the chosen points a colour in a colour map; **Map Type: RGBA** uses **Value A** too. |
| **Geodesic Weight** | Points | Makes a weight map of each point's distance from the chosen points, measured along the edges. **Normalize** makes the farthest point 100%; **Invert** turns it round. |
| **Set Seam** | Edges | Adds the chosen edges to a UV seam map, so a UV Unwrap above can cut there. |
| **Set Vertex Normals** | Whole mesh | Rebuilds the vertex normal map, splitting at hard edges. It has no **Selection**. |

## Slice steps

These steps cut new edges into polygons along a path, as the Slice tools
do: Primitive Slice, Curve Slice and Pen Slice (see
[Slice tools](../edit/slice-tools.md)). The path is pushed along **Axis** (X, Y, Z, **Custom** with
**Vector X/Y/Z**, or **Action Axis**) and cuts every polygon it passes,
or only the step's chosen polygons. No point moves.

| Step | What it cuts with |
|---|---|
| **Primitive Slice** | A **Rectangle**, **Circle** or **Ellipse** at **Center**, lying square to its own **Axis X/Y/Z** (Action Axis cuts along that axis). **Half Size**, **Radius**, **Sides**, **Corner Radius**, **Heading**, **Pitch**, **Bank**, **Flip** and the **Clone X/Y** grid work as in the tool. |
| **Curve Slice** | One of the mesh's own curves, picked by **Curve Index** (0 is the first). **Steps** sets how many straight pieces the curve is cut in (or **Automatic**, by **Smoothing Angle**). **Start** and **End** keep part of the curve and **Slide** moves that part along it. The curve itself isn't cut and stays. |
| **Pen Slice** | One of the mesh's curves, picked by **Polyline Index**, as straight lines between its points. A closed curve cuts a closed outline. |

**Operation** picks what the cut does: **Slice** only cuts; **Stencil**
gives the polygons inside a closed outline **Material**; **Core** keeps
only those inside polygons; **Tunnel** deletes them, leaving a hole. **Select
Sliced Edges** adds the new edges to the edge selection set named in
**Edge Selection Set**, so a step above can use them. With no curves in
the mesh, Curve Slice and Pen Slice pass the mesh through.

## Tool pipe steps

These steps don't change the mesh themselves. Each one sets something for
every step above it in the stack, until another step of the same kind
replaces it. Turn a step's eye off and it sets nothing.

| Step | What it does to the steps above |
|---|---|
| **Symmetry** | A step with a **Selection** also works on the mirror image of what it picked, across the mesh's own X, Y or Z = 0 plane (**Axis**). Elements with no mirror partner are used as they are. |
| **Set Work Plane** | Primitives and curve shapes are made on this plane: moved by **Offset X/Y/Z** and turned by **Angle X**, then **Y**, then **Z**, about the mesh's origin. Geometry that's already there doesn't move. |

## Deformer steps

Deformers live in their own **Deformers** folder when you add a step. They
only move points: they never add or remove any, so the mesh's polygons stay
the same. A deformer has no **Selection**. Its **Influence** section says
which points it moves:

- **Type** picks them: **Entire Mesh** (every point, the default),
  **Weight Map** (points with a weight above 0, each moved by its share of
  its weight), **Vertex Selection Set**, **Material**, **Part** or
  **Polygon Selection Set** (the points of the polygons with that tag or
  in that set).
- Under it, a row named for the Type (**Weight Map Name**, **Selection Set
  Name**, **Material Name** or **Part Name**) lists the maps or tags the
  mesh has; pick one. If the name is empty or the mesh doesn't have it,
  the step moves nothing and says so on its row.

Turn a deformer off with its eye in the stack. **Strength** scales the move:
100% moves the points fully, 50% half way. Add a falloff to a deformer's
**Falloffs** row to fade it out across the mesh as well (see
[Falloffs in the Mesh Stack](mesh-stack-falloffs.md)); a falloff and a
Weight Map multiply.

Scenes from earlier versions open with their deformers' Selection turned
into a vertex selection set named after the step (so the same points
move), when only deformers are below it. Otherwise the step moves the
entire mesh and its row says so until you set its Influence. Old **Vortex**
steps open as **Twist** using its spiral, and old **Weight Influence**
steps open as a **Transform Effector** with Weight Map influence.

With no curve to follow, the curve deformers pass the mesh through.

| Step | What it does |
|---|---|
| **Bend** | Curls the points into an arc along **Axis**, from **Center**. With **Use Length** on, the bend builds up over **Length** to the full **Angle**; with it off, **Radius** sets the arc's radius instead (it is greyed while Use Length is on). Points beyond carry on bent at the full amount; points behind the center stay. A new Bend (Angle 0°) changes nothing. |
| **Twist** | Turns the points around a line through **Center** along **Axis**. **Twist Per Unit** turns them more for every metre along the axis; **Taper Per Unit** widens (or, below 0%, narrows) them for every metre along it; **Spiral Amount** turns them more the further they are from the axis, by the full amount at **Spiral Radius**. With **Spiral Decay** on, the spiral fades with distance along the axis. A new Twist changes nothing. |
| **Transform Effector** | Moves, turns and scales the points about **Center**: scaled by **Scale X/Y/Z** first, then turned by **Rotation X**, then **Y**, then **Z**, then moved by **Position X/Y/Z**. A new step changes nothing. Select the step and press **W**, **E** or **R** to move, turn or scale the effector with handles in the view, the same handles as the Move, Rotate and Scale tools; **Space** puts them away. |
| **Rotate Effector** | Turns the points by **Angle** around a line through **Center** along **Axis**. |
| **Magnet** | Pulls the points near **Center** by **Offset X/Y/Z**: fully at the center, fading smoothly to nothing at **Radius**. |
| **Push Influence** | Pushes each point out along its normal by **Distance**. With a **Map Name**, each point is pushed by its share of that weight map. |
| **Morph Influence** | Moves each point by its offset in the morph map named in **Map Name**, times **Strength**, so you can dial a morph in partway, or past 100%. |
| **Lattice** | A box cage from **Min** to **Max** with **Divisions X/Y/Z** control points. Select the step and drag a control point in the view: the points inside the box bend smoothly with it. Points outside the box don't move. Changing **Divisions** starts the control points over. |
| **Spline Deformer** | Bends the mesh along one of its own curves (**Curve Index** counts them from 0), or one of another item's curves picked in **Curve Item** (see [Curve Item](../rigging/curve-items.md)). The distance along **Axis**, from **Start** and times **Length Scale**, becomes the distance along the curve, so a straight column follows the curve. Past the curve's ends the mesh carries on straight. The curve itself doesn't move. |
| **Bezier Deformer** | The same bend as **Spline Deformer**, along one of the mesh's Bezier curves (**Curve Index** counts only those), or the **Curve Item**'s. |
| **Curve Constraint** | Pulls each point onto the nearest spot of one of the mesh's curves (or the **Curve Item**'s), by **Strength**. With a **Radius**, only points that close to the curve are pulled; 0 pulls every point. |
| **UV Transform** | Moves each point onto the **Target** mesh's surface, using the Target's **Target UV Map** as the address: the point's place seen down **Axis**, in a square of **Scale** (100% is 1 m) centred on **Offset**, is a UV spot, and the point goes where the Target has that UV. With a **Source UV Map**, the point's own UV is the address. **Wrap** off keeps each point's depth off the surface; **Push** lifts every point along the surface's normal. **Use Source Transform** reads the places where the mesh sits in the scene. Points whose address is on no Target polygon stay. It moves points only; it doesn't change UVs. |
| **Wrap** | Sticks each point to its nearest spot on the **Target** mesh, so the mesh follows when the target moves or changes shape. Pick a **Target**, then press **Rebind** in the step's **Binding** section; the binding is saved with the scene. Press **Rebind** again after changing the mesh below or the target's polygons (the row tells you when). **Strength** below 100% moves the points only part of the way. Scripts rebind with `deformer.rebind`. |
| **Cage Deformer** | Deforms the mesh with another mesh item, its **Cage**: pick it, click **Bind** in the step's **Binding** section, then move, key, reshape or skin the cage and the mesh follows smoothly. **Strength** below 100% moves the points only part of the way. See [Cage Deformer](../rigging/cage-deformer.md). |

A step that can't run (for example **Bridge** on a closed mesh with no
open border) turns its row red and passes the mesh below through
unchanged, so the rest of the stack still works.

Falloffs aren't a step: many steps take their own falloff in their
**Falloffs** row (see [Falloffs in the Mesh Stack](mesh-stack-falloffs.md)).

## Related

- [Falloffs in the Mesh Stack](mesh-stack-falloffs.md)
- [Mesh Stack selections](mesh-stack-selections.md)
- [Properties panel](properties.md)
