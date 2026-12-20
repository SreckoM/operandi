<!-- help-ids: Edge Spin, edge.spinQuads, Join, edge.join, Join Averaged, Edge Collapse, edge.collapse, Edge Remove, edge.remove, Edges To Curves, edges.toCurve, pmodel.edgeToCurveCMD, Unbevel, edge.unbevel, Edge Subdivide, edge.subdivide ; template: tool ; since: 0.1.0 -->
# Edge commands

One-click commands on the selected edges.

## The commands

| Button | Key | What it does |
|---|---|---|
| **Spin** | **V** | Turns each selected edge to the next corners of its two polygons. |
| **Join** |  | Joins each selected edge into one point, at its end. |
| **Join Averaged** |  | Joins each selected edge into one point, at its middle. |
| **Collapse** | **Control+Backspace** | Removes the edges and joins their polygons. |
| **Remove** | **Shift+Backspace** | Removes the edges, merging the polygons either side into one. |
| **Edges To Curves** |  | Makes curves along the selected edges; a dialog asks for the Curve Type (see below). |
| **Unbevel** |  | Turns a bevel's rows of edges back into a sharp edge. |
| **Edge Subdivide** | **D** | Adds points along the selected edges. |

## Edges To Curves

**Edges To Curves** asks for a **Curve Type**, then makes one curve along
each connected run of selected edges (a run that meets itself makes a
closed curve). The curves get their own points, so the polygons are left
as they were.

| Curve Type | What you get |
|---|---|
| **Polyline** | Straight spans through the run's points. |
| **Spline Curve** | A smooth curve through every point. |
| **Bezier Curve** | A smooth curve through every point, with a handle pair on each one, so you can reshape it with the Bezier tool. |
| **B-Spline Curve** | A smooth curve pulled toward the points, passing through the ends of an open run only. |

The selected edges stay selected and the new curves aren't, so you can
run it again with another type. Turn on **Create New Mesh** to put the
curves in a new **Curve Mesh** item instead, in the same place; the
original mesh is left untouched and the new item becomes the selected
one. Where three or more selected edges meet at one point, the two
closest to a straight line join into one curve (then the next
straightest pair), and any edge left over ends there. The dialog
remembers your last choice.

From a script: `pmodel.edgeToCurveCMD curveType:bezier createNewMesh:true`
(types `polyline`, `spline`, `bezier`, `bspline`). The older
`edges.toCurve` still makes Polylines.

## Spinning across a straight row of points

On a boxy model, a spin can line a polygon up with a straight row of
points, so every corner sits on one line and the polygon has no area.
Spin keeps that flat polygon rather than refusing; press **V** again and
the edge turns on to the next corners, giving the polygon its area back.

## Related

- [Edge tab](index.md)
- [Selection: loops and rings](../selection/loops.md)
- [Remove and Collapse (points)](../vertex/remove-collapse.md)
