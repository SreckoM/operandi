<!-- help-ids: Triple, poly.triple, Triple Fan, Quadruple, poly.quadruple, Detriangulate, Spin Quad, poly.spinQuads ; template: tool ; since: 0.1.0 -->
# Triangles and quads

Commands that split polygons into triangles, or join them back into quads.

![Two polygons of a 1 m cube split into triangles with Triple](../images/triple.png)

## The commands

| Button | Key | What it does |
|---|---|---|
| **Triple** | **Shift+T** | Splits the selected polygons into triangles. With nothing selected in **Polygons** mode, it splits all editable surface polygons in the active meshes and leaves the polygon selection empty. |
| **Triple Fan** |  | Splits the selected polygons into triangles that all meet at the selected point. |
| **Quadruple** |  | Turns a two-row polygon into a row of quads. |
| **Detriangulate...** |  | Joins pairs of triangles back into quads. |
| **Spin Quad** | **Alt+V** | Turns the shared edge of two selected polygons to their next corners. |

## Related

- [CDT Triangulation](cdt-triangulation.md)
- [Polygon tab](index.md)
- [Selection modes](../selection/selection-modes.md)
