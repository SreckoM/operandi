<!-- help-ids: Vertex Maps ; template: panel ; since: 0.1.1 -->
# Vertex Maps

The **Vertex Maps** panel lists every vertex map of the selected mesh,
grouped by kind: **Weight Maps**, **UV Maps**, **Morph Maps**, **Color
Maps**, **Normal Maps** and **Other Maps**. Add it to a panel group with
**+** > **Data Lists** > **Vertex Maps**.

## Parts

| Part | What it does |
|---|---|
| Kind rows | One row per kind the mesh has. Click the triangle to close or open the kind. |
| Map rows | The maps of that kind, in their list order. The selected weight map and the current UV map are highlighted. |

## Common tasks

- **Select a weight map**: click it. Vertex Map falloffs and the weight
  tools use it. You can also pick it without this panel: open the mode
  bar's **Falloff** menu and choose a map under **Weight Map** at the
  bottom.
- **See painted weights on the surface**: select a weight map, then choose
  **Vertex Map** from the 3D viewport’s **Display** menu. This shading
  style colours the surface from the weights and updates as you paint or
  select another map. You can also use **Show Weight Maps** as an overlay
  with other shading styles.
- **Pick the UV map to work on**: click it, as in the **UV Maps** panel.
  Double-click it to open the **UV Editor** on it.
- **Pick several maps**: **Shift**-click or **Control**-click (**Cmd**-click
  on a Mac) more maps.
- **Rename a map**: click it, pause, and click it again, or right-click it
  and choose **Rename…**. One **Undo** takes it back.
- **Delete a map**: right-click it and choose **Delete**. The mesh's
  points stay; only the map goes.
- **Change the order of maps**: drag a map up or down within its kind, or
  right-click it and choose **Move Up** or **Move Down**. One **Undo**
  takes a move back. The order is saved with the scene and used when you
  export.

## Map order

Maps keep the order a file gave them. A mesh imported from an FBX, LXO
or LWO file lists its maps as the file did, and saving, reopening
and exporting to FBX, LXO or LWO keep that order. A mesh with no order of
its own lists its maps by name; new maps go after the ones already in
order.

When no UV map is picked, UV tools use **Texture** if the mesh has one,
otherwise the first UV map in the list. A texture with no UV map set uses
the first UV map in the list.
- **Copy UVs from one map to another**: in the **UV Maps** panel,
  right-click a map and choose **Copy**, then right-click the other map
  and choose **Paste**. Copy always takes the whole map. Paste writes it
  all when nothing is selected; with polygons, points or edges selected
  it writes only theirs (a point gets every copy it has on both sides of
  a seam). Where a selected polygon shares a UV with an unselected
  neighbour, the neighbour's corner moves with it, so the neighbour
  stretches. Spots the copied map has no UVs for keep what they had. One
  **Undo** takes a Paste back.

## Find the other side of a UV seam

1. Open the **UV Editor** and switch to **Vertex** or **Edge** mode.
2. Click a lavender point or edge along a seam. The copy you click takes
   the selection color. The matching copy on the other island brightens.

You can change **UV Discontinuity** and **Seam Partner** under
**Preferences > Display > Colors > UV View**.

## Related

- [Properties panel](properties.md)
- [Items list](items-list.md)
