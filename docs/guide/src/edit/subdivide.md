<!-- help-ids: SDS Subdivide, SDS Subdivide 2X, Faceted Subdivide, Smooth Subdivide, Subdivide Options, UnSubdivide, poly.subdivide, poly.unsubdiv ; template: tool ; since: 0.1.0 -->
# Subdivide

**Subdivide** splits the selected polygons into smaller ones, either keeping the shape or smoothing it.

![A 1 m cube after SDS Subdivide twice](../images/sds-subdivide.png)

## The commands

| Button | Key | What it does |
|---|---|---|
| **SDS Subdivide** | **D** | Splits each polygon and smooths the result (Catmull-Clark). **Alt**-click to do it twice. |
| **Faceted** |  | Splits the polygons without changing the shape. |
| **Smooth** |  | Splits and rounds the polygons, keeping sharp edges. |
| **Options...** | **Shift+D** | Opens the full Subdivide dialog. |
| **UnSubdivide...** |  | Undoes a Catmull-Clark subdivision by merging quads back. |

With nothing selected, they work on the whole mesh. In Edge mode **D** is **Edge Subdivide** instead.

![The Subdivide options dialog](../images/subdivide-options.png)

## Toggle a smooth surface

Press **Tab** for **Catmull-Clark** or **Shift+Tab** for **Subdivision**.
These shortcuts change the polygon type while keeping the original points
and edges. Press again to turn smooth polygons back into face polygons.

With polygons selected, the shortcut changes those polygons. With nothing
selected, it changes all polygons on the active mesh in one undo step.
The shortcut needs a visible, editable active mesh. For a mesh with a
Mesh Stack, enter **Edit Base Mesh** to toggle its cage.

## Subdivide options

| Name | What it does | Default |
|---|---|---|
| **Subdivision Method** | **Catmull-Clark**, faceted or smooth splitting, or **Loop** (see below). | Catmull-Clark |
| **Fractal** | Moves the new points by a random amount, for a rough surface. | 0% |
| **Max Smoothing Angle** | Edges sharper than this stay sharp. | 89.5° |
| **Linear UVs** | Splits the UVs straight instead of smoothing them. | Off |
| **Boundary Rules** | How open borders are smoothed. | Smooth All |
| **Ignore Subdivision Edge Weights** | Smooths creased edges too. | Off |

## Loop

**Loop** splits every triangle into four triangles and smooths the result, so a triangle mesh stays a triangle mesh (Catmull-Clark turns it into quads). Each new point on an edge takes three eighths of the edge's ends and one eighth of the corners across from it; each old point moves toward its neighbours. Open borders and the edge of the selection smooth only along themselves, so the polygons next to the selection still meet it.

Loop works on triangles only. If the selection holds any other polygon, nothing changes and the status bar says so: use **Triple** first. With Loop, the UVs are split straight and edge weights are kept but not used. In a script: `poly.subdivide loop`.

## Big results

Each pass makes about four times as many polygons. When the result would take more than half of the memory that is free right now, Subdivide asks first; **OK** goes ahead and **Cancel** changes nothing. It still asks when the result needs more than is free: your computer makes room by compressing and moving things aside, so it may slow down for a while, but it works. Only a result bigger than all of your computer's memory is refused, and the status bar gives the numbers.

## Related

- [Edit tab](index.md)
- [Freeze](freeze.md)
