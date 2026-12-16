<!-- help-ids: Extrude ; template: tool ; since: 0.1.0 -->
# Extrude

**Extrude** pushes the selected polygons out along a direction and joins them to the mesh with new side polygons.

![The top of a 1 m cube extruded 0.5 m up](../images/extrude.png)

## How to use

1. Press **3** for Polygons and select the polygons.
2. Press **Shift+X**, or click **Extrude**. **Extent** starts at zero each time
   you pick the tool.
3. Drag anywhere in the view: the first drag makes the extrusion and moves it
   with the pointer (a click alone makes it in place). Then drag the handles,
   or type **Extent** and click **Apply**.
4. **Shift**-click in the view away from the handles to extrude again from
   the new caps (**Continue on Caps**).
5. Middle-click to extrude again from the new caps by the same amount;
   a middle drag then moves the new extrusion. Before anything is
   extruded, a middle drag works like a left drag and a middle click does
   nothing.
6. Press **Q**, or click **Drop Tool**, to keep the result. **Cancel** takes it back.

## Properties

| Name | What it does |
|---|---|
| **Extent (offset)** | How far the polygons move, along world X, Y and Z. |
| **Sides** | How many rows of side polygons. |
| **Make UVs** | Lays UVs on the sides: **None**, **U** or **V**. |
| **Mode** | **Auto**, **Thick** or **Shift**. |
| **UV Map** | Which UV map gets the side UVs. |

## Shifting sideways

When the shift moves a corner of the new polygons exactly onto one of the
selected polygons' own points (for example a polygon moved sideways by its
own width), Extrude reuses that point instead of making a second one in the
same place. The side polygons all stay: one that folds onto itself becomes a
flat triangle, and one that lands on another polygon lies on top of it.

## Related

- [Polygon tab](index.md)
- [Selection modes](../selection/selection-modes.md)
- [Smooth Shift and Thicken](smooth-shift.md)
