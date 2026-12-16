<!-- help-ids: Make, poly.make, Vertex Split, vert.split, Vertex Split Edge, vert.splitEdge, Split, poly.split ; template: tool ; since: 0.1.0 -->
# Make Polygon and Split

Commands that build polygons from points, or cut points and polygons apart.

![Two opposite corners of a cube face joined by a new edge with Split Polygon](../images/split-polygon.png)

## The commands

| Button | Key | What it does |
|---|---|---|
| **Make Polygon** | **P** | Makes a polygon from the selected points, or from a chain of connected edges. Two border edges make a quad. |
| **Split** |  | Gives each polygon at the selected points its own copy of the point, so the polygons come apart there. |
| **Split Edge** |  | Splits the selected points along edges. |
| **Split Polygon** | **Control+L** | Connects consecutive selected points with a cut. |

## Cutting through neighboring polygons

In Vertex mode, select two points across a connected, flat surface and run **Split Polygon**. Where the straight cut crosses a shared edge, it adds a point on that edge and joins the cuts on both sides.

## Making a polygon from edges

In Edges mode, select three or more edges that join end to end and press **P**. Make Polygon builds one polygon through their points in order:

- an open chain closes from its last point back to its first, so three edges make a four-sided polygon, four edges a five-sided one;
- a closed loop of edges is filled.

The edges can be picked in any order. Where the chain borders existing polygons, the new one faces the same way as them. Select several separate chains to make one polygon from each in a single step; Undo removes them all. Two edges make a quad as before. One edge alone makes nothing, and neither do edges that branch or a short group beside a chain.

## Related

- [Vertex tab](index.md)
- [Selection modes](../selection/selection-modes.md)
