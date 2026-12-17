<!-- help-ids: Items List, operandi.item.gpuUnload ; template: panel ; since: 0.1.0 -->
# Items list

The **Items list** shows every item in the scene (meshes, cameras, lights,
locators, groups) as a tree, with children under their parents. It is the
**Scenes** tab of the panel at the top right.

![The Items list with one mesh, Cube, selected](../images/panel-items.png)

## Parts

| Part | What it does |
|---|---|
| **Add Item ▾** | Adds a new item; the arrow lists every kind (mesh, camera, light, locator, group, Instancer and more). |
| **Select**, **Filter**, **Sel** | Select items by type, show only some kinds of item, and show only the selected items. |
| **Notes**, **F** | Show the items' notes column; **F** is a filter field to find items by name. |
| Eye column | Click to hide or show an item. Drag down the column to change several. A red box in place of the eye marks a mesh unloaded from graphics memory (it still renders). |
| Target column | Next to the eye. In **Vertices**, **Edges** and **Polygons** mode it shows four squares on each mesh: the orange one is the active mesh, the one component tools work on. In **Items** mode it shows a cross on every item: the orange one is the transform target, the item the tools put their handle on and turn about. Click another to change it. |
| Name column | The items, as a tree. The scene itself is the top row. |

## Common tasks

- **Select an item**: click its name. **Shift**-click selects a range;
  **Control**-click (or **Cmd**-click on a Mac) adds or removes one item.
- **Rename**: double-click the name and type. The current scene's row renames
  the same way, and so does its **Rename…** in the right-click menu; both
  work while a tool is on, as does an Instancer's **Freeze Instancer**.
  Press **Enter** to rename the selected item while the Items list has
  focus or while your pointer is over it.
- **Parent an item**: drag it onto another item; drag it to the top level
  to unparent it. Hold the pointer near the top or bottom of the list
  while dragging and the list scrolls, faster the nearer the edge.
- **Sort items**: drag an item between two rows to put it there, at that
  row's level. This works while **Move**, **Rotate**, **Scale** or
  **Transform** is on, as do parenting drags: the tool stays on, as it
  does when you click another item.
- **Parent or sort from the 3D view**: in **Items** mode, press on an
  item in the **3D view** and drag it onto a row of the list: onto a row
  parents it there, between two rows puts it there.
- **Hide an item**: click its eye. Drag down (or up) the eye column to
  hide or show a run of items; hold the pointer near or past the top or
  bottom of the list and it scrolls, so the drag can reach rows that were
  out of sight.
- **Free graphics memory** by right-clicking a mesh and choosing
  **Show as Bounding Box**, or by middle-clicking its open eye. A red box
  replaces the eye of the unloaded mesh. To restore it, right-click and choose
  **Load into Viewport**, or click or middle-click the red box. When
  you right-click a selected mesh, the menu action applies to all
  selected meshes. The meshes still appear in renders and render
  previews. A manual unload stays in effect for that open scene until
  you load the mesh again. See [Open a very big scene](../interface/window.md#open-a-very-big-scene).
- **Choose the item to transform about**: in **Items** mode, click the
  cross next to an item. It becomes the transform target and the handle
  of **Move**, **Rotate** or **Scale** jumps to it. The other selected
  items stay selected and move with it; an item that wasn't selected is
  added to the selection.
- **Clear an Add browser search** by clicking **×** (**Clear Search**) at
  the right edge of the search field. Your folder and search scope
  (**Search All** or **Search View**) stay the same. You can start typing
  a new search right away.
- **Keep Add Item open**: click the circle at the right of the **Add
  Item** browser's title strip (or drag it by the strip) to pin it. A
  pinned browser stays open while you work: with the pointer over the 3D
  view, tool keys such as **W** for **Move** work as usual, and **Esc**
  is the view's. Over the browser, **Enter** adds the selected entry and
  **Esc** closes it. Click the circle again to close it. Once closed, it
  opens unpinned beside the button next time.
- **Step through the list with the arrow keys**: with the pointer over
  the list, **Up** and **Down** select the item above or below, **Right**
  opens a closed item (or steps into an open one) and **Left** closes it
  (or steps out to its parent). The same keys work in the
  [Shader Tree](shader-tree.md). Over the 3D view the arrow keys keep
  their own jobs.
- **Press L over the list** to add a Locator, in any selection mode. Over
  the 3D view **L** keeps its own job (**Loop** in Vertex, Edge and
  Polygon mode). The list's key also works while the list has the focus
  and the pointer isn't over a view. Change it in the **Input Map**: it's
  the extra key under **Add Locator** (see
  [The Input Map](../interface/input-map.md)).
- **Right-click** a row for that item's menu. When the row is one of
  several selected items, the menu's choices work on all of them:
  **Delete Item**, **Duplicate**, **Parent To**, **Unparent**, **Lock**,
  **Editor Color** and the rest. **Change Type** turns a mesh into a
  [static mesh](../reference/static-meshes.md) and back. **Rename…** gives the row you edit the
  name you type and the other selected items numbered copies of it
  ("Bolt (2)", "Bolt (3)", ...). Right-click a row that isn't selected
  to work on just that item.
- **Mesh steps**: a mesh with [Mesh Stack](mesh-stack-tool-steps.md)
  steps has a small gear on its row. The steps themselves are listed in
  the **Mesh Stack** panel, not here. A deformer's
  [effector](mesh-stack-tool-steps.md#effector-items) is an item of its
  own, listed here beside its mesh like any other item.
- **Stack Helpers**: when a mesh's steps use
  [selections](mesh-stack-selections.md) or
  [falloffs](mesh-stack-falloffs.md), a **Stack Helpers** row follows
  its steps, closed at first. Open it to see each selection those steps
  use, listed once. Click one to select the mesh and bring up that
  selection's tab in **Properties**. A selection that steps on other
  meshes use too says **shared**. Falloffs that only this mesh's steps
  use are listed there too, after the selections, instead of at the top
  of the list; click one to select it and see its tab.

Pressing **5** switches to Items mode, where clicks in the 3D view select
whole items.
**Shift+A** (**View > Frame Selection**) then fits every selected item in
the view, where it sits in the scene, children of a group included. A
camera, light or locator is framed by its position.

With the pointer over the **Items list**, press **F** or **Shift+A** to
find the selected item in the list. Its parent rows open and the list
scrolls to the item. The 3D view stays where it is. To change the list's
**F** shortcut, edit the extra key under **Frame Selection** in the
**Input Map**.

## Related

- [Interface](../interface/window.md): part 10 is the Items list
- [Properties panel](properties.md)
- [Merge and Unmerge](../modeling/merge-unmerge.md)
