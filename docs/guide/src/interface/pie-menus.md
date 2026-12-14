<!-- help-ids: operandi.pie.open, operandi.pie.assignKey, operandi.pie.export, operandi.pie.import, operandi.pie.notBuilt, operandi.pie.toolOption, operandi.paint.activeTip, operandi.form.slot, operandi.form.swap, operandi.form.pick, operandi.form.setIcon, operandi.form.chooseIcon ; template: concept ; since: 0.1.0 -->
# Pie menus

A pie menu is a ring of up to eight commands that opens around the
pointer when you press its key. Hold the key, point toward a slot and let
go: that slot runs. You can change any pie, make your own, put pies inside
pies and give any of them a key.

## Using a pie

1. Point where you want the pie, then press and hold its key (for
   example **Control+Space** for **View Direction**).
2. Move the pointer toward the slot you want. The slot lights up, and a
   small arrow next to the pie's name points at it.
3. Let go of the key. The slot runs, as its button or shortcut would.

Tap the key instead of holding it and the pie stays open: click a slot to
run it, or click anywhere else (or press **Esc**) to close it.

- The pie's name sits in the centre, with its slots around it.
- A greyed slot can't run right now; point at it to see why under the pie.
- A slot in red runs a command Operandi doesn't know, so it does nothing.
- A greyed slot whose reason starts "Not built yet" is waiting for a
  command Operandi doesn't have yet. It keeps its place so the other
  slots stay where you expect them.
- Slots with a box or a dot show a state: a ticked box is a setting
  that is on, a filled dot the choice in use (the current view, shading
  style or selection mode).

## Pies inside pies

A slot can open another pie, called a sub-pie. It has a small triangle at
its outer end.

1. Point at the slot and let go of the key (or click it). The sub-pie
   opens in the same place, with its own name in the centre.
2. Click a slot to run it.
3. To go back to the pie you came from, press **Esc** or click in the
   centre. In the first pie, **Esc** closes it.

A pie can never hold itself, not even through one of its sub-pies.

## The pies Operandi starts with

| Pie | Key |
|---|---|
| View Direction | **Control+Space** |
| Selection & Transforms | **Alt+Q** |
| Shading Style | **Control+2** |
| Viewport Toggles | **Control+1** |
| Falloffs | none |
| Action Centers | none |
| Modeling (Extrude, Bevel, Edge Extend, Edge Knife, Loop Slice, Smooth Shift, Smooth, Soft Drag) | none |
| Panels (pops out the Graph Editor, Items, Properties, Timeline or Toolbox) | **Control+3** |
| Background Mesh Display (how this view draws the meshes that aren't active) | **Control+6** |
| Layouts (your starred layouts) | **Control+` (backtick)** |
| Shading (a second shading pie, with Toggle Verts) | none |
| Viewport (a second view pie, with Maximize) | none |
| Viewports (pops out Tools, Items, Info & Stats, the Graph Editor or the UV Editor) | none |
| Quick Launch (Tools, Shader Tree, Presets) | none |
| Topology Tools (Topology Pen, Pen, Topology Sketch, Bridge and the topology toggles) | **Control+4** |
| Topology Pen (its options while the Topology Pen is on; **Mode** opens a pie of its modes) | **Control+5** |
| Viewport Restore (split, close or switch the view under the pointer) | **Control+Shift+`** |
| Viewport Restore 2 (a second version with 3D Ani) | none |
| Palettes (Items, Shading, Graph Editor, Groups and more as floating windows) | **Alt+`** |
| Tool Palettes (Model Toolbar, Tool Properties, Item Properties, Snaps and more) | **Shift+`** |
| Animate (keys, play and Preview GL) | **Alt+Space** in the **Animate** layout |
| Brushes (the brush tip) | **B** while a sculpt or paint brush is on |

**Selection & Transforms** and **Modeling** show each slot's icon next to
its label. The **Layouts** pie shows the layouts you starred in the
layout switcher, in the switcher's order; with none starred it shows
them all (up to eight).

### Pies for one tool or one layout

- **Control+5** changes the **Topology Pen**'s options. Its slots are
  greyed until the Topology Pen is on, and each change shows in **Tool
  Properties** as if you'd made it there. **Mode** opens a second pie
  with Move, Duplicate, Remove, Split and Add Loop; the current mode has
  a dot.
- **B** opens **Brushes** only while a sculpt or paint brush is the
  active tool. Pick a slot to change the brush's tip. The rest of the
  time **B** is Bevel, as always.
- In the **Animate** layout, **Alt+Space** opens the **Animate** pie
  instead of the Windows pie.

### The Viewport Toggles pie

**Control+1** turns things on and off in the view under the pointer.
Clockwise from the top: **Toggle Lights**, **Toggle Cameras**,
**Toggle Wireframe**, **Toggle Verts**, **Toggle Grid Work Plane**,
**Toggle Background Shading**, **Toggle Texture Locators** and **Toggle
Locators**. **Toggle Background Shading** turns **Make
Inactive Same As Active** on or off, so the meshes that aren't active
either draw like the active ones or in their own inactive style. The view's gradient background is set in
**Viewport Properties**.

### The Background Mesh Display pie

**Control+6** sets how the view under the pointer draws the meshes that
aren't active:

- **Invisible** (top) hides them; pick it again to show them.
- **Same as Active** (upper left) draws them like the active meshes.
- **Wireframe** (upper right) and **Flat Shaded** (right) draw them as a
  wire or with a flat, unlit fill. Picking either also turns **Invisible**
  and **Same as Active** off, so you see the result straight away.
- **Show Weightmaps** (bottom) tints meshes by the selected weight map.

These are the same settings as in **Viewport Properties**, and like them
they aren't undo steps.

## Editing a pie

Pies are edited in the **Form Editor** (**System > Form Editor**), under
**Pies**.

1. Click a pie in the tree. On the right, a ring shows its eight slots as
   the pie lays them out, with its name in the middle.
2. Click a slot. Below the ring, choose what it **Holds**:
   - **Command**: type a command line in **Command** and press Enter,
     pick one you ran recently from **History**, or use **Pick** (below).
   - **Sub-pie**: choose the pie it opens. Only pies that don't lead back
     to this one are listed.
   - **Panel popover**: choose a panel in **Panel**. The slot pops that
     panel out on its own next to the pointer, as the **Panels** pie does.
   - **Empty**: the slot stays blank and keeps its place.
3. Give the slot a **Label**, and an **Icon** if you like (below).
4. To move a slot, drag it onto another slot: the two swap places and the
   rest stay where they are.

### Taking a command from a button

1. Click **Pick** next to **Command**. The pointer turns into a pointing
   hand.
2. Click any button in the toolbox, a toolbar or a menu in the window.
   It doesn't run: its command goes into the slot, with its icon, and its
   label if the slot has none yet.

Press **Esc** or right-click to stop picking without choosing. Every
button you select in the Form Editor has the same **Pick** next to its
**Command**, and the same icon choices below.

### Choosing an icon

- Click the square icon button next to **Icon** to **Browse Icons**: type
  part of a name to narrow the grid, then click an icon.
- **Choose File…** uses a picture of your own (PNG, JPEG or SVG).
  Operandi keeps a copy in its data folder, so moving or deleting the
  original doesn't matter.
- **Clear** takes the icon off.

The icon's name, or the copied file, shows under the button. If an icon
file has gone missing, the slot shows a box with a question mark instead.

**Icons** in the pie's properties chooses whether slots show their label,
their icon, or both. A slot without an icon always shows its label.

Your changes are kept as your own copy of the pie. **Undo Edit** takes the
last change back, and **Revert** puts a pie Operandi came with back the
way it was. On a pie you made, the same button deletes it.

### Making a new pie

1. Type an id for it in the field next to **New Form** (for example
   `my.views`).
2. Click **New Pie**. It starts with eight empty slots.
3. Fill the slots as above, and set **Label** to the name the centre
   shows.

## Giving a pie a key

Every pie, yours too, has a row in the **Input Map** (**Edit > Input
Map…**) named **Pie:** and its name.

1. In the Form Editor, select the pie and click **Assign Key…**. The Input
   Map opens on the pie's row, waiting.
2. Press the keys you want. If another action already uses them, the
   Input Map says which, and you can take the key from it or undo.
3. Click **Save Input Map**.

A key set while **Keys for** shows a layout works in that layout only.

## Sharing a pie

**Export Pie…** saves the selected pie to one file together with every
sub-pie it opens, and any icon pictures of your own that they use. **Import Pie…** (next to **New Pie**) reads such a file.

If a pie in the file has the same id as one you already have, Operandi
asks first:

- **Rename** keeps yours and gives the imported ones new ids (such as
  `my.views.2`).
- **Replace** puts the imported ones over yours.
- **Cancel** imports nothing.

## Related

- [System menu](../menus/system.md)
- [Keyboard shortcuts](../reference/keyboard-shortcuts.md)
