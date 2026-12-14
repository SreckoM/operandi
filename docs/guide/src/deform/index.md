<!-- help-ids: ; template: concept ; since: 0.1.0 -->
# Deform tab

The **Deform** tool tab holds tools that bend and reshape a mesh without
adding or removing polygons. Most of them are one of the three transform
tools (**Move**, **Rotate**, **Scale**, or **Transform**, which does all
three) set up with a *falloff*: a weight that fades the tool's effect
from full strength to nothing, so part of the mesh moves and the rest
blends smoothly into place.

- A Deform tool starts with its own falloff and puts your own falloff back
  when you drop it.
- The **Falloff** menu lists the falloff types, then **Invert**, which
  turns the weights round on top of the falloff in use, then **Add** (to
  stack another falloff) and **Clear Falloffs**.
- The falloff's settings appear under the tool's own in **Tool
  Properties**, and its handles in the 3D view.
- Type a falloff value and press **Enter**, or drag the arrows at the
  end of its field, and the tool's result updates at once (a **Noise**
  falloff's **Scale** sets the size of its lumps).
- **Esc** in the view clears the falloff while no edit is in progress.
- Falloffs also shape the [Cube](../modeling/cube.md),
  [Sphere](../modeling/sphere.md) and [Cylinder](../modeling/cylinder.md)
  while you make them.
- The tools that build new geometry follow the falloff too:
  - **Extrude** raises each point by its weight's share of the distance.
    A polygon with a corner at zero weight isn't extruded and stays
    selected.
  - **Inset** insets each corner by its weight's share. **Shift** moves
    each polygon by the average weight of its corners. Both skip polygons
    with a zero-weight corner.
  - **Smooth Shift** and **Thicken** weigh the shift distance only;
    **Scale** ignores the falloff.
  - **Extend** weighs Offset at each end point; Inset and Shift aren't
    weighed. An edge whose two ends are both at zero weight isn't
    extended.
  - **Edge Extrude** weighs Width and Extrude at each end point. An edge
    whose two ends are both at zero weight isn't extruded and stays
    selected.
  - **Vertex Slide** slides each point its weight's share of the
    distance (with Merge on, a point that reaches its neighbour still
    merges), and **Edge Relax** weighs Offset point by point.
  - Smart Inset, Chamfer Edit, Poly Haul, Merge and Tear don't take a
    falloff yet: with one active they say so and change nothing.
  - **Bevel** scales Shift and Inset by the weight. A polygon at zero
    weight is still beveled, its new points on top of the old ones.
- A transform that squashes some polygons flat (for example a Scale
  under a symmetric Linear falloff) keeps them flat rather than
  refusing the edit; move them apart again and they are ordinary
  polygons once more.
- Each drag is one undo step. With nothing selected, a tool works on the
  whole mesh.
- With **View > Show Falloffs** on, the active mesh is shaded by the
  falloff's weight: green where the tool leaves it alone, blending to red
  where it moves fully. In a wireframe view, and on curves or loose
  points, coloured dots show the weight instead. Only the points the tool
  moves get weight: with a selection, that's the selected points (and
  those a **Soft Selection**, **Coplanar** or **Element** falloff
  reaches).

The **Move Tools** section:

| Tool | What it does |
|---|---|
| [Element Move](element-move.md) | Drag one point, edge or polygon. |
| [Element Push](element-push.md) | Push the element under the pointer along its normal. |
| [Flex](flex.md) | Bend the selection at its border, like a limb at a joint. |
| [Soft Drag](soft-drag.md) | Drag what is inside a circle round the pointer. |
| [Soft Move](soft-move.md) | Move with a round falloff placed where you click. |
| [Shear](shear.md) | Move with a falloff from one end to the other. |
| [Smooth](smooth.md) | Even out bumps. |
| [Jitter](jitter.md) | Move each point by a random amount. |
| [Quantize](quantize.md) | Snap points to a grid. |
| [Soft Selection tools](soft-selection.md) | Move, rotate or scale the selection, fading out beyond it. |

The other sections:

| Section | Tools |
|---|---|
| **Rotate Tools** | [Twist](twist.md), [Bend](bend.md), [Vortex](vortex.md), [Swirl](swirl.md) |
| **Scale Tools** | [Push](push.md), [Taper](taper.md), [Bulge](bulge.md), [Flare](flare.md) |
| **Align Tools** | [Radial and Linear Align](align.md), [Quick Align](../modeling/quick-align.md), [Ground Align](../modeling/ground-align.md) |
| **Commands** | [Relax Mesh](relax-mesh.md) |

The **Sculpt** button in **Scale Tools** opens the **Brush** tool set's
**Sculpt** tab, where the sculpting brushes are.

## Related

- [Selection modes](../selection/selection-modes.md)
