<!-- help-ids: Sphere, prim.sphere, Sphere Unit, Sphere New Unit ; template: tool ; since: 0.1.0 -->
# Sphere

**Sphere** adds a ball: rings of polygons around an axis, closed at both poles, an evenly split ball of triangles, or a Quad Ball, a cube of quads made to subdivide into a ball.

![A sphere of radius 0.75 m, with its handles and its Tool Properties](../images/sphere.png)

## How to use

1. Select the mesh you want to add to in the **Items list**. With no
   mesh selected, the shape goes into the mesh you selected last. If
   there is none, a new **Mesh** item appears to hold it; drop the tool
   without drawing and that empty mesh goes away again.
2. Click **Sphere** in the **Primitives** section of the **Create** tool tab.
3. Drag in the **3D view**. The drag draws the sphere's base flat on the
   **Work Plane**, from where you press to where you let go.
   While you drag, a shaded yellow circle on the plane shows the radius
   you are drawing.
4. Drag a side handle to give the flat draft its depth, or type its **Radius**.
5. Fine-tune it: drag its handles, or type values in **Tool Properties**.
6. Press **Q** (or **Esc**), or click **Sphere** again, to drop the tool
   and keep the sphere.

To draw it the same size in every direction instead, hold **Control** before
you start the drag: the press is the centre and the pointer sets the
size.

## Without a drag

- **Shift**-click **Sphere** adds a 1 m sphere as a new mesh item at
  the scene's origin.
- **Control**-click **Sphere** adds a 1 m sphere to the selected mesh, at
  its origin. With no mesh selected, it goes into the
  mesh you selected last, or into a new **Mesh** item if there is none.

## Handles

| Handle | Drag it to |
|---|---|
| Square on a side | Change the **Radius** along that axis; hold **Control** to move the sphere instead |
| Arrows in the middle | Move the sphere |

## Properties

| Name | What it does | Default |
|---|---|---|
| **Position** | Where the sphere's centre is (X, Y, Z). | 0 m |
| **Radius** | Half the sphere's size along X, Y and Z. Different values make an egg shape. | 0.5 m |
| **Sides** | How many polygons go round the axis. | 24 |
| **Segments** | How many rings of polygons go from pole to pole. | 12 |
| **Sphere Mode** | **Globe**: rings round an axis. **Tessellated**: an evenly split ball of triangles. **Quad Ball**: a cube of quads pushed out into a ball, made to subdivide. | Globe |
| **Subdivision Level** | How finely a **Tessellated** sphere or **Quad Ball** is split, 0 to 6. A Quad Ball's sides each get (Level + 1) × (Level + 1) quads. | 0 |
| **Polygon Type** | The kind of polygons made. | Face |
| **Axis** | The axis the poles sit on. | Y |
| **Make UVs** | Gives the shape a UV layout in the **Texture** UV map, for textures. | On |
| **Distortion Compensation** | Gives U and V the same scale, so the texture keeps the shape's real proportions instead of each piece filling its own patch. The layout is then fitted to the UV square by its longer side. Grey while **Make UVs** is off. | Off |
| **Gaps** | Shrinks the whole UV layout toward the middle so it keeps clear of the square's edges: 10% leaves a 0.1 margin on every side. Grey while **Make UVs** is off. | 0% |
| **Flip Plane** | Which side of the work plane a shape you draw grows to. Typed values aren't affected. | Off |
| **Handle Mode** | Side handles resize from the centre. | Resize from Center |
| **Min**, **Max** | The sphere's lowest and highest corner. | from Position and Radius |

**Show Corner** isn't available yet; it shows its value only.

- **Reset Tool Attributes** puts **Sides** and **Segments** back to their
  starting values; later uses start from them too.
- **Drop Tool** keeps the sphere and closes the tool. **Cancel** takes
  back the last change.

## Tips

- With the **Radius** link set to **Relative**, a radius can stay at zero
  while the others keep changing. With **Proportional**, dragging past
  zero grows the sphere again in its original proportions.
- A **Quad Ball** is a cage for subdivision, so it's a little bigger
  than its **Radius**: subdivided, it comes out close to that size. At
  Level 0 it's a plain cube; higher levels sit closer to the **Radius**.

- To get a round ball, keep the three **Radius** values equal: hold
  **Control** while you draw, or type one value and press **Tab** to the
  next.

## Shaping it with a falloff

A falloff can taper, bend or twist the sphere while you make it. At the
default **Scale** of 0%, the radius follows the falloff's weight. A
Linear falloff keeps the original radius at its thick end and brings
it to zero at its thin end. More **Segments** give a smoother result.

1. With the sphere still being drawn, pick a **Linear**, **Radial**,
   **Cylinder** or **Noise** falloff from the **Falloff** menu. The tool
   stays open.
2. Open the **Falloff** section in **Tool Properties** to adjust
   **Scale**, **Offset** or **Twist**.
3. Drag the falloff's handles to move it, or click **Fit Falloff to Shape**
   to run a Linear falloff from the sphere's base (none) to its top (full).
4. Go back to the sphere's own handles and fields whenever you like. The
   shape updates as you change either.
5. Drop the tool to keep the shaped sphere. **Undo** takes it back in one
   step.

| Name | What it does | Default |
|---|---|---|
| **Scale** | The percentage of the original radius to keep where the weight is zero. Set 100% to turn off the radius taper. | 0% |
| **Offset** | How far the rings move where the weight is full (X, Y, Z). | 0 m |
| **Twist** | How far the rings turn about the axis where the weight is full. | 0° |
| **Sample At** | **Spine** reads one weight per ring on the axis, so rings stay round. **Points** reads each point's own weight, so a Noise or Radial falloff dents the rings. | Spine |
| **Spacing** | Greyed on the **Sphere**: moving its rings would change the sphere. | Even |

The rows stay grey until a falloff that can shape new geometry is on.
Falloffs that weigh points that already exist (**Selection**, **Element**,
**Vertex Map** and the painted ones) can't, and the rows say so.

## In the Mesh Stack

You can also add a Sphere as a step of a mesh's **Mesh Stack**: choose
**Sphere** under **Create > Primitives** in the stack's **Add Operator**
list. It has the same properties as the tool, and the tool and the stack
step build exactly the same sphere from the same values, so you can
change it later without rebuilding the mesh. A **Falloff** step below it in the stack shapes it (see Mesh Stack tool
steps): its **Falloff** rows work as above, with that step's falloff. **Handle Mode** only steers the tool's handles, so it isn't there. On the step, **Min** and **Max** don't change **Position** or **Size**: a side you set away from its starting value sits exactly there, and a side left at its starting value follows **Position** and **Size**. The step also has **Polygon Type** (**Face**, **Subdivs** or
**Catmull-Clark**), which the tool doesn't offer yet; a new step starts at
the **Default Primitive Polygon** preference. Scripts
add it with `meshop.create type:prim.sphere.item`.

With the step selected in the stack and no tool on, its handles show in the
**3D view**. Drag an arrow to move it along that axis, a plane square or the centre dot to move it across a plane, and a size square at its edge to resize it, and its falloff's handles to change the falloff (they work as the tool falloff's do: points, arrows and Size boxes). Each drag is one undo step. A right-drag anywhere else changes its counts, as with the tool: left and right for **Sides**, up and down for **Segments**.

## Related

- [Primitives](../interface/window.md): the **Toolbox** on the **Create** tab
- [Interface](../interface/window.md): the **Work Plane** and **Tool Properties**
- [Ellipsoid](ellipsoid.md), [Capsule](capsule.md)
