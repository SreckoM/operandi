<!-- help-ids: Polygon Slice, Curve Slice, Edge Slice, Pen Slice, Loop Slice, Primitive Slice, Polygon Axis Slice ; template: tool ; since: 0.1.0 -->
# Slice tools

The slice tools cut new edges into a mesh: along a line, a curve, a loop round the mesh, or the outline of a shape.

![One loop added round a 2 m column with Loop Slice](../images/loop-slice.png)

## The tools

| Tool | Key | What it does |
|---|---|---|
| **Polygon Slice** | **Shift+C** | Cuts the selected polygons along a line you drag across them. |
| **Polygon Axis Slice** |  | Cuts the polygons along a plane square to an axis. |
| **Curve Slice** |  | Cuts along a curve you click out. |
| **Edge Slice** | **G** | Cuts a path through the edges, points and polygons you click. |
| **Pen Slice** |  | Cuts along a straight-line path you click out. |
| **Loop Slice** | **Alt+C** | Adds loops all the way round a ring of polygons. |
| **Primitive Slice** |  | Cuts along the outline of a shape (a rectangle, a circle) you draw. |

## Loop Slice

1. Select polygons (or edges) in the ring you want to cut across.
2. Press **Alt+C**, or click **Loop Slice**.
3. Set **Count** for how many loops, and drag in the view (or set
   **Position**) to place them. The current loop's marker on the slider
   bar is orange, and so is that loop on the model; middle-click another
   marker to make it current.
4. Press **Q** to keep them.

### Loop Slice properties

| Name | What it does | Default |
|---|---|---|
| **Edit** | What a drag does to the loops: **Move** them, or other edits. | Move |
| **Mode** | How the loops are placed: **Free**, or evenly. | Free |
| **Count** | How many loops. | 1 |
| **Current** | Which loop the **Position** field edits. | 0 |
| **Uniform** | Spaces the loops evenly. |  |
| **Position** | Where the current loop crosses its polygons. | 50% |
| **Slice Selected** | Cuts only the selected polygons, not the whole ring. With edges selected, the cut crosses only those edges: a polygon is cut when both sides the cut crosses are selected, and a lone selected edge cuts just the polygons either side of it. | Off |
| **Slice N-gon** | Also cuts through polygons with more than four sides. | Off |
| **Preserve Curvature** | Bends new points out to follow the surface's curve. | Off |

## Polygon Slice

1. Press **Shift+C**, or click **Polygon Slice**.
2. Drag a line across the polygons you want to cut. The cut is a flat
   plane through the line, standing straight up from the work plane.
3. Drag the line's ends or the line itself to move it. **Shift+drag**
   starts another cut. Press **Q** to keep the cuts.

You can also type **Start** and **End**. A typed cut's plane runs through
the line and contains **Axis**, so the cut is the line seen looking down
that axis. Drawing a cut in a view sets **Axis** to that view's axis.

### Polygon Slice properties

| Name | What it does | Default |
|---|---|---|
| **Start**, **End** | The ends of the current cut's line. | |
| **Axis** | The direction the cut's plane contains: **X**, **Y**, **Z** or **Custom**. | Y |
| **Vector** | With Axis set to Custom, the direction to use. Greyed otherwise. | 0, 1, 0 |
| **Infinite** | On, the plane cuts everything it meets. Off, the line's length counts as seen down Axis: a polygon it crosses completely is cut, and one it stops inside only gets a new point where the line ends. | Off |

## Edge Slice

1. Press **G**, or click **Edge Slice**.
2. Click where the cut starts: on an edge, on a point, or inside a polygon.
3. Click the next place along the cut. It must be on a polygon next to the
   last one: one of its edges or corner points, or a spot inside it.
4. To close the loop, click the first point again. It turns the closing
   colour when the pointer is on it.
5. Press **Q** to keep the cut.

A vertex or edge under the pointer highlights before you click.
A click near a point uses that point, so the cut runs right through it.
Drag a point on an edge to slide it along the edge. It slides all the way
to either end; there the cut goes through the point already at that end,
without adding a new one.

With **Multi Slice** on, press and drag along the edge to place a new
endpoint. The dashed line follows the endpoint as you drag. Release to
add the point and cut the edges the line crosses. Where polygons overlap
on screen, the cut prefers the nearer path that reaches the endpoint. If
you release at a corner, you can continue the cut across any polygon that
meets there.

Hold **Shift** while placing the first point of another cut, with Multi
Slice on or off. This keeps the previous cut as it is and starts a new
path with the same tool settings. The new point isn't joined to the old
path, and on its own it adds nothing: the cut starts with the next click.

### Edge Slice properties

| Name | What it does | Default |
|---|---|---|
| **Split at Middle** | Puts every edge point at the middle of its edge. Hold **Ctrl** for one click. | Off |
| **Split Polygons** | Joins the points with new edges. Off, it only adds the points. | On |
| **Add Support Edges** | Splits any polygon the cut leaves with more than four sides into quads and triangles. It adds edges between existing corners, preferring ones that start at the cut's new points, and never adds points. | Off |
| **Show** | The readout while you place a point: **None**, **Position** or **Distance**. | Position |
| **Snap Value** | Rounds edge points to steps along the edge. | 0.5% |
| **Inside Polygons** | Lets you click inside a polygon to add a point there. | On |
| **Always Raycast** | Picks only what faces you, also in wireframe. | On |
| **Multi Slice** | Lets you click an edge on a polygon further along. A straight line on the screen joins it to the last point (a dashed line shows it), and every edge the line crosses gets a point. Off, each click must be on a polygon next to the last point. | Off |

### Tips

- A cut never leaves a loose end inside a polygon. If you stop with an end
  inside one, that end runs on to the polygon's nearest corner.
- To cut a shape into a polygon, click its outline inside the polygon and
  close it on the first point. The shape becomes a polygon of its own,
  joined to the outer polygon's corners by two new edges.
- Turn on **Add Support Edges** to keep a mesh in quads for subdivision.
  The cut's neighbours that pick up a point on their edge are tidied too.

## Polygon Axis Slice

1. Pick **Polygon Axis Slice** and set **Number** for each axis.
   Nothing is cut yet.
2. Click in the viewport to cut, or drag to slide the cuts (Offset).
3. Drop the tool to keep the cuts.

The tool remembers Number and Offset. When you pick it again it cuts
nothing until you click or drag: a click cuts at the remembered values,
and a drag carries on from the remembered Offset. The earlier cuts stay.

## Related

- [Edit tab](index.md)
- [Selection: loops and rings](../selection/loops.md)
