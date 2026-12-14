<!-- help-ids: Tool Properties ; template: panel ; since: 0.1.0 -->
# Tool Properties

**Tool Properties** shows the active tool's settings, under the toolbox
on the left. Every tool page in this guide lists its rows.

![Tool Properties while Bevel is active](../images/panel-tool-properties.png)

## What it shows

- The tool's name, with the selection mode it works in (**Bevel ·
  Polygon**).
- Its settings. A typed value updates the tool's result when you press
  **Return** or **Tab**, or click somewhere else; **Esc** puts the old
  value back. Dragging a field's arrows updates it as you drag;
  clicking the right arrow steps it up once, the left arrow down.
  Fields take expressions, such as `250 mm` or `1 m/4`.
- A haul icon to the left of each number: drag on it with a mouse
  button to choose that button and direction for changing the value by
  dragging in the 3D view. See
  [Dragging tool values](../interface/hauling.md).
- Sections for the falloff and other layers the tool uses, when it has
  them. In the **3D view**, a falloff's points (a **Linear** falloff's
  start and end, a **Radial** or **Cylinder** falloff's center) snap to
  points, edges and polygons as you drag them while **Snapping** is on.
  A **Radial** or **Cylinder** falloff's **Solid Core** keeps that share
  of its radius at full strength; **Shape** eases over the rest (0%, the
  default, eases from the centre).
  While **Move**, **Rotate**, **Scale** or **Transform** is still open in
  a component selection mode, editing the falloff updates the latest
  transform on the mesh. You can drag a falloff handle or change a
  setting such as **Shape** before you drop the tool. Each released
  handle drag, committed property change, or change to the falloff stack
  is one **Undo** step. A field scrub counts as one change. While the
  transform stays open, **Undo** and **Redo** restore both the falloff
  and the matching mesh preview. If you undo the last of two drags,
  you can edit the falloff again to adjust the first drag from its
  starting mesh. **Drop Tool** keeps the session as one step.
- Its buttons: **Apply** (run once with these values), **Drop Tool** (keep
  the result and close the tool), **Cancel** (take the result back) and,
  where the tool has one, **Reset**. On a tool that waits for a click or a
  drag (the Cube, Sphere and Cylinder, Bend, Twist), **Apply** works while
  the tool is picked and not started yet: it runs the tool once with the
  values shown, as one undo step, and the tool stays ready for another.
  The Cube, Sphere and Cylinder each start from the size and position
  they finished with last time, so **Apply** makes the same one in the
  same spot; **Reset Tool Attributes** puts back the starting size at the
  origin. The copy tools (Mirror, Clone, Array, Radial Array, Scatter
  Clone, Radial Sweep) make their copies once and stay ready, so
  **Apply** again makes a second set; click in the view when you want to
  adjust the copies live. Polygon Slice cuts once along its **Start** to
  **End** line, which starts as the last cut you made. Once you have
  started the tool, **Apply** turns grey.
- Notes under the rows on how to use the tool.

Rows in grey aren't available right now; rest the pointer on one to see
why. With no tool active, the panel says so and shows nothing else.

**Ctrl+D** (**Reset Tool Attributes**) puts the active tool's settings back
to their starting values.

## Fit a falloff to the selection

In the falloff section, click **Auto Size X**, **Auto Size Y** or
**Auto Size Z** to run a **Linear** falloff from one side of the
selection to the other. An axis with no depth keeps its current fit.
For **Radial** or **Cylinder**, click **Auto Size** to place the center
at the middle of the selection and set each radius to half its extent.

The fit uses your selected points, edges or polygons across the active
meshes. With no components selected, or in **Item** mode, it uses the
whole selected meshes. In component mode with **Symmetry** on, Auto Size
fits where the falloff reads its weights, reflecting points on the **−**
side of the plane onto the **+** side. Auto Size fits once. Click it again
after changing the selection, or click **Draw in View** to place the
falloff by hand.

## Mini Properties

Tap **Space** over the 3D view for **Mini Properties**: a small pop-over
by the pointer with the active tool's most-used rows, or the selected
item's **Name** and **Item Transform** when no tool is on. It stays open
until you press **Space** again or click its circle. Drag its top strip to
move it, and drag its bottom-right corner to make it bigger or smaller.
It keeps that size until you quit Operandi.

Every tool has Mini Properties. They show the values the tool's mouse
drags change (its hauls, the same rows that show a lit mouse in Tool
Properties), plus its mode and main values: for example **Mode**,
**Current**, **Count** and **Position** for **Loop Slice**, or **Shift**,
**Inset**, **Segments** and **Group Polygons** for **Bevel**. Everything
else stays in Tool Properties. While any tool is on, Mini Properties
shows that tool, never the item; a tool with nothing to set says so.

Space is only the default key. To use another, change **Mini Properties**
in **Edit > Input Map…**; Space is then free for any
other action, such as **Select Next Mode**. The first time Space opens
Mini Properties, a note offers to make that swap for you (see
[Selection modes](../selection/selection-modes.md#space-for-the-selection-modes)).

## Related

- [Interface](../interface/window.md): part 13 is Tool Properties
- [Bevel (polygons)](../modeling/polygon-bevel.md)
