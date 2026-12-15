<!-- help-ids: Schematic, operandi.rig.schematicView, operandi.rig.workspaceAdd, operandi.rig.workspaceRename, operandi.rig.workspaceClear, operandi.rig.workspaceRemove, operandi.rig.workspaces, operandi.rig.schematicPlace, operandi.rig.schematicRemove, operandi.rig.schematicArrange, operandi.rig.schematicFit, operandi.rig.schematic, operandi.graph.openLevel, operandi.graph.levelUp, operandi.graph.followSelection, operandi.graph.newWindow, operandi.graph.panels, operandi.graph.tool ; template: panel ; since: 0.1.0 -->
# Schematic

The Schematic shows your rig as boxes and wires: items and rig pieces (constraints, links, modifiers) as nodes, and the channels they pass between them as wires. Open it with Animate > Schematic, or show it in a viewport zone (see [Viewport zones](../interface/windows-pie.md)).

## Levels and the bar at the top

The Schematic is one editor for every kind of box and wire in a scene. It shows one **level** at a time:

- **Scene**: the rig, on its workspaces (below).
- **A Material Group**: its layers as a board. Window > Node View, **Show as Nodes** in the Shader Tree and the Windows pie's Node View zone open a group here.
- **A node graph**: the graph inside a Node Material layer. **Show Graph** opens it here. A node graph is read only.

The bar at the top of every Schematic shows where you are, as a trail such as **Scene › Wood › Grain**. Click a part of the trail to go back to that level. With the pointer over the Schematic, **Ctrl+Up** (Cmd+Up on a Mac) goes up one level. A level you can't change says **Read only** in the bar.

A box that opens a level, such as a Material Group inside the one you're in or a Node Material layer with a graph, has a small go-in mark in the corner of its header. Double-click the mark, or right-click the box and choose **Open**, to go in.

Each level remembers where you were looking, so going out and back in again brings you back to the same view.

## More than one Schematic

Click **New Window** in the bar to open the level you're on in another Schematic window. Each Schematic keeps its own level and view, so you can watch a material and the rig side by side. Extra windows close with their window and aren't saved with the layout.

**Follow selection** in the bar decides whether a Schematic follows what you select in the Shader Tree. On, it shows the material you select, and Node View and Show as Nodes may open their material in it. Off, it stays on its level; those commands open a new window instead. New windows start with it off.

The Node View tab of earlier layouts is a Schematic too, so saved layouts open as before.

## Workspaces

A big rig is easier to read in pieces, so the Schematic shows one **workspace** at a time: a named page that holds only the nodes put on it, at the places you put them. Workspaces are saved with the scene.

- Pick a workspace from the list at the top left.
- **New Workspace…** adds an empty page and asks for its name.
- Right-click empty space for **Rename Workspace…**, **Clear Workspace** (takes every node off the page) and **Delete Workspace**. None of these change the scene: the items and pieces stay.

A scene with a rig but no workspace yet shows everything on one page called **Workspace**, laid out for you. It is saved as a real workspace the first time you move a node or change the page. When workspaces exist, rig pieces that are on none of them show on a page called **Unplaced**.

## Put nodes on a page

- **Add Selected** puts the selected items on the page. Select them first in a 3D view or the Items list; the button is greyed until you do.
- **Add Rig** puts the selected items' rig pieces on the page, with the items those pieces use.
- Drag items from the **Items** list onto the page: each one not on the page yet comes in where you let go. Several items line up evenly across the flow: one below another when the flow runs left to right, side by side when it runs downward.
- Drag a channel's label from the **Properties** panel onto the page: its item comes onto the page where you let go (or stays where it is), with that channel as an **output**, ready to wire. Let go on the left half of the item's own node (the top half when the flow runs downward) to add it as an **input** instead. Drag one of several selected labels to bring them all. A channel an item node shows is the same on every page.
- **Add ▾** adds a modifier (Expression, Blend, Math and so on) to the selected item and puts it on the page. Wire it by dragging from port to port.
- A new rig piece that touches an item on the page shows up beside that item.

Added nodes land in the middle of the view, laid out together, and a line at the bottom of the page says what was added. Nodes already on the page aren't added twice.

A port with a ring around it has a wire to a node that isn't on this page. Hover it to see which, and double-click it to bring that node onto the page beside this one.

## Compact and expanded nodes

Nodes start **compact**: just a coloured strip for their kind (items, constraints, links, maths) and their name. A dot sits on a node's edge for each side that has wires: inputs on the left (top when the flow runs downward), outputs on the right (bottom). Wires take the colour of what they carry and have an arrow in the middle that points the way the value flows. A port with no wire has a hollow dot.

- Hover a compact node to fan out all its ports with their names, and the rest of the node dims. Drag from a fanned port to wire it. While you drag a wire, a node you pass over fans out the ports that can take it.
- Double-click a node to **expand** it and see every port with its value; double-click it again to shrink it back. One node is expanded at a time: expanding another shrinks the first. An expanded node grows from its middle and sits on top of the others, with a shadow.
- **Nodes: Compact / Expanded** in the toolbar switches every page between the two looks. **Flow: → / ↓** switches between left-to-right and top-to-bottom. Both are kept for next time.

## Arrange

**Arrange** lays the page out by data flow: what drives sits on the left, what is driven on the right, each modifier between its inputs and the item it drives, ordered to cross as few wires as it can. Nodes you moved by hand stay where you put them. Arrange is one undo step.

## Move around

The Schematic moves like an orthographic 3D view, with the same keys from your navigation preset (Preferences > Input), so your 3D-view habits carry over:

- The wheel or a pinch zooms about the pointer.
- The preset's pan and zoom drags work here. With the Operandi preset, Alt+Shift+drag pans and Alt+Ctrl+drag zooms. The orbit drag pans too, since a page can't turn.
- Right-dragging also pans. Dragging empty space selects instead (see below), and middle-dragging cuts wires, unless your preset uses those drags.
- With the pointer over the Schematic, **A** runs **Frame All** and **Shift+A** runs **Frame Selection**. These are the same editable Input Map actions as in the 3D views.
- **Fit** frames every node on the page. Shift-click it to frame the selected nodes.

## Work with nodes and wires

- Drag a node to move it. Its new place is saved with the scene, and the move is one undo step.
- Click an item's node to select the item.

## Select, move and cut

- Click a node or a wire to select only it. Shift-click or Cmd-click (Ctrl-click on Windows and Linux) adds it to the selection, or takes it out if it's already selected. Click empty space to clear the selection; the items whose nodes are on this page are deselected in the scene too, and other items stay selected.
- Drag on empty space to select every node the box touches, with the wires between them. **Select: Box / Lasso** in the toolbar switches to a lasso, which selects the nodes whose middle you draw around. Hold Shift to add to the selection, or Cmd (Ctrl) to switch nodes in or out. Your choice of box or lasso is kept for next time.
- Selecting an item's node selects the item in the scene too. Selecting a rig piece changes nothing in the scene.
- Drag any selected node to move the whole selection, as one undo step.
- Shift-drag a node to move it with every node it drives, further down the chain. Cmd+Shift-drag (Ctrl+Shift-drag) moves it with every node that drives it.
- To cut wires, middle-drag across them, or press **X** (or **Cut** in the toolbar) and then drag. Every wire the line crosses is deleted, as one undo step. After one cut you're back to selecting; press X again or Esc to put the cut away without cutting.
- An expression node shows its formula under its name; hover it to see the whole formula and what it drives.
- To write an expression's formula, right-click the node and choose **Edit Expression…** (it also opens by itself when you add an Expression from **Add ▾**). Type the formula, for example `speed * 2 + sin(time)`, and press Enter or **OK**. Each name in it becomes an input port on the node, ready to wire; `time` (seconds), `frame`, `pi` and `e` are built in and need no wire. A formula with a mistake isn't taken: the prompt says where the mistake is. Each change is one undo step.
- A **Math** node shows its operation under its name (A + B, A − B, A × B, A ÷ B, min(A, B), max(A, B) or A ^ B). To change it, right-click the node and pick **Add**, **Subtract**, **Multiply**, **Divide**, **Minimum**, **Maximum** or **Power** at the top of the menu; the ticked one is the current operation. Each change is one undo step.
- Drag from an output port (right side) to an input port (left side) to wire them.
- Every item node has a **+** port on each side (on a compact node, hover it to see them). Drop a wire on **+** and a menu asks which channel to use: type to search, and pick one to wire it, in one undo step. Channels already on that side aren't listed; channels whose type doesn't fit the wire are greyed, and hovering one says why. Esc or a click outside closes the menu without changing anything.
- Click **+** without a wire to add a channel to that side of the node with the same menu, ready to wire later. Enter takes the first channel in the list.
- A channel you added that has no wire shows a small round **✕** beside its name while the node's ports fan out, or while the node is expanded. Click it to take the channel off the node (one undo step). Channels with a wire have no ✕: delete the wire first.
- Press Delete (or **Delete** in the toolbar) to delete the selected wires and take the selected nodes off the page, as one undo step. The scene keeps the nodes. To delete a rig piece from the scene, right-click it and choose **Delete Piece**.

## Scenes from other apps

Opening an LXO scene brings its schematic pages along: each workspace with its name and order, and each node at its place. Backdrops, notes and elbows aren't shown yet; the import report counts them.
