<!-- help-ids: Cube, prim.cube, Cube Unit, Cube New Unit ; template: tool ; since: 0.1.0 -->
# Cube

**Cube** adds a box: six sides, each split into as many rows of polygons as you ask for. Give it a **Radius** and its edges and corners come out rounded.

![A cube 1.5 m on every side, with its handles and its Tool Properties](../images/cube.png)

## How to use

1. Select the mesh you want to add to in the **Items list**. With no
   mesh selected, the shape goes into the mesh you selected last. If
   there is none, a new **Mesh** item appears to hold it; drop the tool
   without drawing and that empty mesh goes away again.
2. Click **Cube** in the **Primitives** section of the **Create** tool tab.
3. Drag in the **3D view**. The drag draws the cube's base flat on the
   **Work Plane**, from where you press to where you let go.
4. Drag the handle on top of the flat base up or down to give it its height.
   In a Top, Front or Right view, where you look straight down on the base,
   drag anywhere up the screen: the Cube grows toward you.
5. Fine-tune it: drag its handles, or type values in **Tool Properties**.
6. Press **Q** (or **Esc**), or click **Cube** again, to drop the tool
   and keep the cube.

A right drag sets the segments. After you've drawn the Cube, a right
drag away from it changes all three **Segments** together, one every 20
pixels sideways (up and down do nothing). Started on the Cube, or before
you've drawn one, it changes only **Segments X**, one about every 67 pixels.

To draw it the same size in every direction instead, hold **Control** before
you start the drag: the press is the centre and the pointer sets the
size.

## Without a drag

- **Shift**-click **Cube** adds a 1 m cube as a new mesh item at
  the scene's origin.
- **Control**-click **Cube** adds a 1 m cube to the selected mesh, at
  its origin. With no mesh selected, it goes into the
  mesh you selected last, or into a new **Mesh** item if there is none.

## Handles

| Handle | Drag it to |
|---|---|
| Square on a side | Move that side; the box grows or shrinks (see **Handle Mode**) |
| Arrows in the middle | Move the whole box |

## Properties

| Name | What it does | Default |
|---|---|---|
| **Position** | Where the box's centre is (X, Y, Z). | 0 m |
| **Size** | How big the box is along X, Y and Z. A size of 0 makes one flat polygon. | 1 m |
| **Segments** | How many rows of polygons each side has, along X, Y and Z. | 1 |
| **Radius** | Rounds every edge and corner by this much. The box keeps its size: the flat part of each side stops this far from the edge. 0 is a sharp box. | 0 m |
| **Radius Segments** | How many rows go across each rounded edge. | 3 |
| **Sharp** | Adds a holding row on the flat side next to each rounded edge, so the edges stay crisp when you subdivide the box. | On |
| **Bulge** | Makes the rounding fuller (above 0) or flatter (below 0). Grey until **Radius** is above 0. | 0 |
| **Axis** | The axis the rounded corners are built around (their rows run around it), and the axis a falloff shapes the cube along. | Y |
| **Patch** | Makes the cube's polygons subdivision polygons, so it shows as a smooth surface. The points and UVs stay the same. | Off |
| **Make UVs** | Gives the shape a UV layout in the **Texture** UV map, for textures. | On |
| **Distortion Compensation** | Gives U and V the same scale, so the texture keeps the shape's real proportions instead of each piece filling its own patch. The layout is then fitted to the UV square by its longer side. Grey while **Make UVs** is off. | Off |
| **Gaps** | Shrinks the whole UV layout toward the middle so it keeps clear of the square's edges: 10% leaves a 0.1 margin on every side. Grey while **Make UVs** is off. | 0% |
| **Flip Plane** | Which side of the work plane a shape you draw grows to. Typed values aren't affected. | Off |
| **Handle Mode** | What a side handle does: **Resize** moves only that side; **Resize from Center** moves both opposite sides; **Move All** moves the box. | Resize |
| **Min**, **Max** | The box's lowest and highest corner. Type here to place a side exactly. | from Position and Size |

Rows in grey aren't available yet; they show their value only. They are **Show Corner** and **Apply**.

- **Reset Tool Attributes** puts **Segments**, the rounding rows and
  **Axis** back to their starting values; later uses start from them too.
  Otherwise the next Cube starts with the rounding you used last.
- **Drop Tool** keeps the cube and closes the tool. **Cancel** takes
  back the last change.

## Tips

- A negative **Size** gives the same box as a positive one.
- Change **Segments** before you add bevels or loops, so the sides already
  have the rows you need.
- For a rounded box to subdivide, keep **Sharp** on and a small
  **Radius Segments** (1 or 2): the holding rows keep the edges tight.
- If **Radius** is more than half the box's smallest side, the rounding
  stops at half that side.

## Shaping it with a falloff

A falloff can taper, bend or twist the cube while you make it. At the
default **Scale** of 0%, the radius follows the falloff's weight. A
Linear falloff keeps the original radius at its thick end and brings
it to zero at its thin end. More **Segments** give a smoother result.

1. With the cube still being drawn, pick a **Linear**, **Radial**,
   **Cylinder** or **Noise** falloff from the **Falloff** menu. The tool
   stays open.
2. Open the **Falloff** section in **Tool Properties** to adjust
   **Scale**, **Offset** or **Twist**.
3. Drag the falloff's handles to move it, or click **Fit Falloff to Shape**
   to run a Linear falloff from the cube's base (none) to its top (full).
4. Go back to the cube's own handles and fields whenever you like. The
   shape updates as you change either.
5. Drop the tool to keep the shaped cube. **Undo** takes it back in one
   step.

| Name | What it does | Default |
|---|---|---|
| **Scale** | The percentage of the original radius to keep where the weight is zero. Set 100% to turn off the radius taper. | 0% |
| **Offset** | How far the rings move where the weight is full (X, Y, Z). | 0 m |
| **Twist** | How far the rings turn about the axis where the weight is full. | 0° |
| **Sample At** | **Spine** reads one weight per ring on the axis, so rings stay round. **Points** reads each point's own weight, so a Noise or Radial falloff dents the rings. | Spine |
| **Spacing** | **Even** keeps the rings where they are. **Follow Falloff** packs them where the falloff changes fastest, so a curved profile stays smooth with fewer **Segments**. | Even |
The falloff shapes the cube along its **Axis** (in the rows above).

The rows stay grey until a falloff that can shape new geometry is on.
Falloffs that weigh points that already exist (**Selection**, **Element**,
**Vertex Map** and the painted ones) can't, and the rows say so.

## In the Mesh Stack

You can also add a Cube as a step of a mesh's **Mesh Stack**: choose
**Cube** under **Create > Primitives** in the stack's **Add Operator**
list. It has the same properties as the tool, and the tool and the stack
step build exactly the same cube from the same values, so you can
change it later without rebuilding the mesh. A **Falloff** step below it in the stack shapes it (see Mesh Stack tool
steps): its **Falloff** rows work as above, with that step's falloff. **Handle Mode** only steers the tool's handles, so it isn't there. On the step, **Min** and **Max** don't change **Position** or **Size**: a side you set away from its starting value sits exactly there, and a side left at its starting value follows **Position** and **Size**. Scripts
add it with `meshop.create type:prim.cube.item`.

With the step selected in the stack and no tool on, its handles show in the
**3D view**. Drag an arrow to move it along that axis, a plane square or the centre dot to move it across a plane, and a size square at its edge to resize it, and its falloff's handles to change the falloff (they work as the tool falloff's do: points, arrows and Size boxes). Each drag is one undo step. A right-drag anywhere else changes its segments: left and right for **Segments X**, up and down for **Segments Z**.

## Related

- [Primitives](../interface/window.md): the **Toolbox** on the **Create** tab
- [Interface](../interface/window.md): the **Work Plane** and **Tool Properties**
- [Sphere](sphere.md), [Cylinder](cylinder.md)
