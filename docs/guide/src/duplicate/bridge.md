<!-- help-ids: Bridge, edge.bridge ; template: tool ; since: 0.1.0 -->
# Bridge

**Bridge** joins separate selections with new polygons: polygons or groups of polygons, or border edges, runs or loops.

## How to use

1. Select two or more polygons (or groups of them) that share no edge, or
   two or more border edges, edge runs or loops. Edges of lines and curves
   with no polygons work too (see below). Select them in the order
   you want them joined: Bridge joins the first to the second, the second
   to the third, and so on.
2. Click **Bridge** on the **Duplicate** tool tab, or press **Ctrl+Shift+B**.
3. Press the mouse button anywhere in the 3D view, or click **Apply** in
   **Tool Properties**. The bridge appears as soon as you press, and Bridge
   stays on.
4. Change **Segments**, **Twist** or any other value. The bridge you just
   made changes as you go. You can also keep the button down and drag left
   or right to add or remove segments.
5. Press **Q** to keep the bridge and turn Bridge off.

The bridge and all your changes to it are one undo step. **Cancel** removes
the bridge. While Bridge is on, clicks in the view don't select anything, so
select both sides first. To bridge another pair, press **Q**, select the next
pair, and pick **Bridge** again.

## Bridging lines

Bridge also joins lines: elements made only of points and edges, with no
polygons, such as two-point lines. Select edges of each line and use
Bridge as usual.

- Each end joins the nearest end of the other line, whichever way the
  lines were drawn.
- The new polygons face the way set by the line you selected first:
  select the lines in the other order, or turn on **Flip Polygons**, to
  face them the other way. **Reverse Direction** changes nothing on open
  lines.
- With **Remove Polygons** on, a line whose every edge you selected is
  replaced by the bridge. Bridge only part of a line and the line stays.
- Two closed lines (loops) make a band whose polygons face outward.
  **Flip Polygons** faces them inward.
- Curves bridge along their control points, so a bridge from a curve can
  look coarser than the curve.

## Sides of different sizes

The two sides don't need the same number of edges. With one segment, the
points of the smaller side fan out to the larger one, so a few of the new
polygons are triangles. With more segments, every ring of new points has the
larger side's count, and the triangles all sit in the row next to the
smaller side, so the rest of the bridge stays quads.

## Chains

With three or more sections, **Continuous Bridges** (on) joins each
section to the next, making one tube through all of them. Turn it off to
join them two at a time instead: the first to the second, the third to the
fourth, and so on. **Close Bridges** also joins the last section back to the
first, closing the ring.

## Properties

| Name | What it does | Default |
|---|---|---|
| **Segments** | How many rows of polygons across the bridge. | 0 |
| **Twist** | Turns the bridge along its length. | 0 |
| **Mode** | The bridge's path between the two sides. | Curve |
| **Remove Polygons** | Deletes the selected polygons, so the bridge opens into them. | On |
| **Flip Polygons** | Turns the new polygons to face the other way. | Off |
| **Reverse Direction** | Joins the two sides the other way round. | Off |
| **Tension** | How far the curve bulges between the sides. | 100% |
| **Auto Connection** | Kept for scripts; it doesn't change the bridge. | On |
| **Continuous Bridges** | Joins every section to the next one. Off joins them two at a time. | On |
| **Close Bridges** | Also joins the last section back to the first. Needs **Continuous Bridges**. | Off |

**Remove Polygons**, **Flip Polygons** and **Reverse Direction** are greyed
in Edge mode: an edge bridge always faces the same way as the polygons it
joins. **Use Guide Curve**, the profile options (**Profile**, **Inset**,
**Reverse Inset**, **Reverse Profile**, **Keep Aspect**), **Automatic**,
**Steps** and **Make UVs** are greyed, with the reason in their tooltip.

**Reset Attributes** puts every value back to its starting value.

## Related

- [Duplicate tab](index.md): copies, instances, Instancers and Transform versions
- [Selection modes](../selection/selection-modes.md)
