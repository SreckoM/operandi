<!-- help-ids: Center, Pivot, operandi.center.toBounds, operandi.pivot.toBounds, operandi.center.toPivot, operandi.transform.setPosition, operandi.transform.setRotation ; template: concept ; since: 0.1.1 -->
# Centers and Pivots

Edit a mesh's origin or the point it turns around while its geometry stays in place.

## Move or turn a center or pivot

1. Choose **Center** or **Pivot** from the mode bar or the **Select** menu. In the mode bar they share one button, to the right of **Materials**: it shows the one you used last, and right-clicking it, holding it down or clicking its **▾** lists both. **Center** shows a circle at each item's origin. **Pivot** shows a diamond and a line back to the origin. Click the lit button again to go back to **Items**, as with **Vertices**, **Edges** and **Polygons**.
2. Pick a marker or an item in the view or in **Items**. Shift-click to add to the selection.
3. Use **Move**, **Rotate** or **Transform**. The current **Action Center**, **Snapping** and **Work Plane** steer the drag. Press **Esc** to cancel or release to keep the change.

On an independent base mesh, a center edit leaves mesh points and children in their world positions. Moving a locator, camera or light's center moves the item itself. Pivot edits leave the item in place. The next time you rotate or scale in **Items** mode, the item uses the new pivot. Scaling in **Center** or **Pivot** mode leaves the frame unchanged.

## Place a frame on a mesh's bounding box

1. Select the meshes you want to change.
2. Open **Edit > Center to Bounding Box** or **Edit > Pivot to Bounding Box**.
3. Choose **Center** or the face of the world-aligned box. Each mesh uses its own box.

## Set or match a frame

In **Setup > Set**, choose **Position…** or **Rotation…** and enter X, Y and Z. **Local** adds an offset in the current frame. **World** sets an absolute position or rotation. The selection mode chooses the frame to change.

Use [Set to Work Plane](../interface/window.md#place-a-locator-on-the-work-plane) in **Center** or **Pivot** mode to match that frame to the plane. In **Items** mode, **Center to Pivot** moves the center onto the pivot.

To match another item, select the items to change first and the item to match last. Use **Setup > Match > Position** or **Rotation**. In **Center** or **Pivot** mode, the command matches that frame.

Native scenes save both frames. LXO files exported by Operandi retain the editable pivot when reopened in Operandi.

## Related

[Action Centers](../interface/action-centers.md)
