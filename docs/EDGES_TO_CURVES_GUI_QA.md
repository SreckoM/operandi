# Edges To Curves curve types — GUI check

Build: the QA app in ~/Developer/Operandi-Builds named in the thread. Fresh
scene. "Left-click" = left mouse button; "Shift+left-click" adds to the
selection; "double-click" an edge selects its loop. Keys: 2 Edge mode.

1. Make a cube (Create tab: Cube, then Q). Press 2 (Edge mode). Left-click
   one top edge, Shift+left-click the next top edge along (two edges in a
   row).
2. Edge tab: left-click **Edges To Curves**. A dialog opens: Curve Type
   (Polyline, Spline Curve, Bezier Curve, B-Spline Curve) and Create New
   Mesh (off). Pick **Bezier Curve**, left-click OK. A smooth curve
   appears along the two edges; the cube's faces are still there and the two edges stay selected.
   Cmd+Z removes it in one step.
3. Double-click a top edge (the whole top loop). Edges To Curves again:
   the dialog starts on Bezier Curve (it remembers). Pick **Spline
   Curve**, OK: one closed smooth curve round the top. Cmd+Z. Repeat with
   **B-Spline Curve** (the curve sits inside the square, touching nothing)
   and **Polyline** (it follows the edges).
4. With the loop still selected, Edges To Curves, turn **Create New Mesh**
   on, OK. A new item **Curve Mesh** appears in the Items list holding only
   the curve and becomes the selected item (nothing inside it selected,
   still Edge mode); the cube is unchanged. Cmd+Z removes the new item.
5. Curve tab: the **Edges to Curves** button opens the same dialog. Esc
   cancels and changes nothing.
6. Mesh Stack: on a fresh cube add the **Edges to Curves** operator. Its
   properties read Delete Geometry, Curve Type, Curve Mode (Single Curve /
   Curve Per Edge), Bezier Tangent Weight. Bezier Tangent Weight is greyed
   unless Curve Type is Bezier Curve. With Bezier Curve, drag the weight
   from 0% (straight spans) to 100% (rounder). With nothing selected every
   edge of the cube gets a curve. Curve Per Edge + Bezier Curve makes one
   small Bezier per edge.
