<!-- help-ids: Ellipsoid, prim.ellipsoid, Ellipsoid Unit, Ellipsoid New Unit ; template: tool ; since: 0.1.0 -->
# Ellipsoid

**Ellipsoid** adds a rounded ball with its own size along each axis, which you can push toward a box shape with **Bulge**.

![An ellipsoid 2 m long and 1.2 m across, with its Tool Properties](../images/ellipsoid.png)

## How to use

Use **(none)** or **Automatic** in the **Action Center** menu.

1. Select the mesh you want to add to in the **Items list**. With no
   mesh selected, the shape goes into the mesh you selected last. If
   there is none, a new **Mesh** item appears to hold it; drop the tool
   without drawing and that empty mesh goes away again.
2. Click **Ellipsoid** in the **Primitives** section of the **Create** tool tab.
3. Drag in the **3D view**. The drag draws the ellipsoid's base flat on the
   **Work Plane**, centred on where you press.
   While you drag, a shaded yellow circle on the plane shows the radius
   you are drawing.
4. Press on the dot in the middle of the flat base and drag up to give it its height.
5. Fine-tune it: drag its handles, or type values in **Tool Properties**.
6. Press **Q** (or **Esc**), or click **Ellipsoid** again, to drop the tool
   and keep the ellipsoid.

To draw it the same size in every direction instead, hold **Control** before
you start the drag: the press is the centre and the pointer sets the
size.

## Handles

Once the ellipsoid has height, it shows its handles in the **3D view**:

- **Arrows** at the centre move it along X, Y or Z.
- **Squares** at the ends of each axis resize it along that axis. The ellipsoid grows or shrinks on both sides at once, keeping its centre.

A handle that points straight at you is hidden; orbit the view to reach it.

## Without a drag

- **Shift**-click **Ellipsoid** adds a 1 m ellipsoid as a new mesh item at
  the scene's origin.
- **Control**-click **Ellipsoid** adds a 1 m ellipsoid to the selected mesh, at
  its origin. With no mesh selected, it goes into the
  mesh you selected last, or into a new **Mesh** item if there is none.

## Properties

| Name | What it does | Default |
|---|---|---|
| **Position** | Where the centre is (X, Y, Z). | 0 m |
| **Radius** | Half the size along X, Y and Z. | 0.5 m |
| **Sides** | How many polygons go round the axis. | 24 |
| **Segments** | How many rings go from pole to pole. | 12 |
| **Polygon Type** | **Face**, **Subdivs** or **Catmull-Clark** polygons. | Face |
| **Bulge Top** | Flattens the ends toward a box shape. | 0 |
| **Side** | Pushes the sides out toward a box shape. | 0 |
| **Axis** | The axis the poles sit on. | Y |
| **Make UVs** | Gives the shape a UV layout in the **Texture** UV map, for textures. | On |
| **Distortion Compensation** | Keeps UV tiles in proportion to the polygons' sizes. | Off |
| **Gaps %** | Space left round the UV layout. | 0 |
| **Flip Plane** | Which side of the work plane a drawn ellipsoid grows to. Typed values aren't affected. | Off |
| **Hole Size** | Kept for scripts; it doesn't change the ellipsoid. | 2 |
| **Min**, **Max** | The lowest and highest corner. | from Position and Radius |
| **UV Map** | Which UV map gets the layout. | Texture |
| **Numeric Symmetry** | Makes the shape symmetric along X, Y or Z. | Off |

- **Apply** adds the ellipsoid to the mesh and keeps the tool, so you can
  make another.
- **Drop** adds it and closes the tool.
- **Cancel** throws the preview away.
- **Reset** puts every value back to its starting value.

## Tips

- Right-drag in the **3D view**, away from the handles: left and right change **Sides**, up and down change **Segments**.

## Shaping it with a falloff

A falloff can taper, bend or twist the ellipsoid while you make it. At the
default **Scale** of 0%, the radius follows the falloff's weight. A
Linear falloff keeps the original radius at its thick end and brings
it to zero at its thin end. More **Segments** give a smoother result.

1. With the ellipsoid tool open, pick a **Linear**, **Radial**, **Cylinder** or
   **Noise** falloff from the **Falloff** menu. The tool stays open.
2. Open the **Falloff** section in **Tool Properties** to adjust
   **Scale**, **Offset** or **Twist**.
3. Drag the falloff's handles to move it. The ellipsoid updates as you go, and
   as you change its own fields.
4. **Apply** or **Drop** to keep the shaped ellipsoid. **Undo** takes it back
   in one step.

| Name | What it does | Default |
|---|---|---|
| **Scale** | The percentage of the original radius to keep where the weight is zero. Set 100% to turn off the radius taper. | 0% |
| **Offset** | How far the rings move where the weight is full (X, Y, Z). | 0 m |
| **Twist** | How far the rings turn about the axis where the weight is full. | 0° |
| **Sample At** | **Spine** reads one weight per ring on the axis, so rings stay round. **Points** reads each point's own weight, so a Noise or Radial falloff dents the rings. | Spine |
| **Spacing** | Always **Even**: moving the ellipsoid's rings would change its shape, so **Follow Falloff** is greyed. | Even |

The rows stay grey until a falloff that can shape new geometry is on.
Falloffs that weigh points that already exist (**Selection**, **Element**,
**Vertex Map** and the painted ones) can't, and the rows say so.

## In the Mesh Stack

You can also add an Ellipsoid as a step of a mesh's **Mesh Stack**: choose
**Ellipsoid** under **Create > Primitives** in the stack's **Add Operator**
list. It has the same properties as the tool, and the tool and the stack
step build exactly the same ellipsoid from the same values, so you can
change it later without rebuilding the mesh. A **Falloff** step below it in the stack shapes it (see Mesh Stack tool
steps): its **Falloff** rows work as above, with that step's falloff. **Numeric Symmetry** isn't there; use a **Symmetrize** step for symmetry. On the step, **Min** and **Max** don't change **Position** or **Size**: a side you set away from its starting value sits exactly there, and a side left at its starting value follows **Position** and **Size**. Scripts
add it with `meshop.create type:prim.ellipsoid.item`.

With the step selected in the stack and no tool on, its handles show in the
**3D view**. Drag an arrow to move it along that axis, a plane square or the centre dot to move it across a plane, and a size square at its edge to resize it, and its falloff's handles to change the falloff. Each drag is one undo step. A right-drag anywhere else changes its counts, as with the tool: left and right for **Sides**, up and down for **Segments**.

## Related

- [Primitives](../interface/window.md): the **Toolbox** on the **Create** tab
- [Interface](../interface/window.md): the **Work Plane** and **Tool Properties**
- [Sphere](sphere.md)
