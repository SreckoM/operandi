<!-- help-ids: Schematic, operandi.rig.schematicView, operandi.rig.workspaceAdd, operandi.rig.workspaceRename, operandi.rig.workspaceClear, operandi.rig.workspaceRemove, operandi.rig.workspaces, operandi.rig.schematicPlace, operandi.rig.schematicRemove, operandi.rig.schematicArrange, operandi.rig.schematicFit, operandi.rig.schematic, operandi.graph.openLevel, operandi.graph.levelUp, operandi.graph.followSelection, operandi.graph.newWindow, operandi.graph.panels, operandi.graph.tool ; template: panel ; since: 0.1.0, operandi.graph.pin, operandi.graph.pinSelection, operandi.graph.arrangeSafeZone -->
# Schematic

The Schematic shows your rig as boxes and wires: items and rig pieces (constraints, relationship links, modifiers) as nodes, and the channels they pass between them as wires. A plain link, where one channel simply copies another, is just a wire from one item to the other; delete the wire to remove the link. Open it with Animate > Schematic, or show it in a viewport zone (see [Viewport zones](../interface/windows-pie.md)).

When a link moves or turns a mesh, its origin follows in the viewport. In **Vertices**, **Edges** and **Polygons** modes, **Move**, **Rotate**, **Scale** and **Transform** use the mesh's linked placement with the current [Action Center](../interface/action-centers.md).

## Levels and the bar at the top

The Schematic is one editor for every kind of box and wire in a scene. It shows one **level** at a time:

- **Scene**: the rig, on its workspaces (below).
- **A Material Group**: its layers as a board. Window > Node View, **Show as Nodes** in the Shader Tree and the Windows pie's Node View zone open a group here.
- **A node graph**: the graph inside a Node Material layer. **Show Graph** opens it here. A node graph is read only.
- **A group on the rig**: only the nodes inside it (see [Groups](#groups)).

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
- **Add ▾** puts a modifier (Expression, Linear Blend, Math and so on) on the page. You can add it with nothing selected. Drag between ports to wire it when you're ready.
- A new rig piece that touches an item on the page shows up beside that item.

Added nodes land in the middle of the view, laid out together, and a line at the bottom of the page says what was added. Nodes already on the page aren't added twice.

A port with a ring around it has a wire to a node that isn't on this page. Hover it to see which, and double-click it to bring that node onto the page beside this one.

## Compact and expanded nodes

Nodes start **compact**: just a coloured strip for their kind (items, constraints, links, maths) and their name. Each port on the node has a dot on its edge, wired or not: inputs on the left (top when the flow runs downward), outputs on the right (bottom), and a node with many ports grows to fit them: taller when the flow runs left to right, wider when it runs downward. That size depends only on how many ports the busier edge has, and never goes below the standard size. Along the flow every compact node keeps the same size; when the flow runs downward, a name too long for its node ends in "…". A wired port's dot sits on the edge facing the node at the other end. Wires take the colour of what they carry and have an arrow in the middle that points the way the value flows. A port with no wire has a hollow dot. An input takes only one wire: once it has one, its dot is filled light inside its coloured outline, to show it's taken. That holds on every page the node is on, even when the wire comes from a node on another page.

The port under the pointer lights up with a ring, so you can see what a press will grab.

- Hover a compact node to see each port's name beside its dot (outputs on the right, inputs on the left), and two buttons under the node: **(+) IN** and **OUT (+)** (on the node's right when the flow runs downward). An expanded node shows the same two buttons under it when you point at it, IN on the left and OUT on the right, whichever way the flow runs. Drag from a port to wire it. While you drag a wire, every node labels the ports that can take it and shows its **+** buttons.
- Double-click a node to **expand** it and see every port with its value; double-click it again to shrink it back. One node is expanded at a time: expanding another shrinks the first. An expanded node grows from its middle and sits on top of the others, with a shadow.
- **Nodes: Compact / Expanded** in the toolbar switches every page between the two looks. **Flow: → / ↓** turns the layout of every page so it reads left to right or top to bottom; turning it is one undo step, and switching back gives the layout you had. Both choices are kept for next time.

## Arrange

**Arrange** lays nodes out by data flow. Sources sit on the left in horizontal flow and at the top in vertical flow. Each modifier sits between its inputs and the item it drives, ordered to cross as few wires as it can. Nodes are spaced for the size they're drawn at, so compact nodes sit close together with short wires. With two or more nodes picked on the Schematic it lays out only those, centred where they were; with nothing picked it lays out the whole page. Items selected in the item list or the viewport don't count. With one node selected it does nothing and the status bar says why. Arrange is one undo step.

Groups are laid out as blocks: each group's inside is arranged first, with the nodes fed from outside upstream and the ones feeding out downstream, then the group is placed as one block the size of its frame, so frames never overlap other nodes and members never leave their group. A closed group takes the room its open frame would, so opening it later doesn't run into its neighbours. Selecting a group (or every node in it) arranges it as a block; selecting some members of a group arranges only those, inside it, where they were. Inside a group, Arrange with nothing selected lays out that group's nodes.

After Arrange, the status bar says how many wires crossed before and after.

**Pin** (or **P** with the pointer over the Schematic) pins the selected nodes; press it again to unpin them. A pinned node has a second, dashed border just outside its own. You can still drag it, but Arrange never moves it: the rest of the layout lines up with the pins, and nodes that would land on a pin slide past it. A group with a pinned member is laid out around that member. The status bar says how many pinned nodes stayed. Pin and Unpin are one undo step each.

**Gap**, next to Pin, is the safe zone: the smallest space Arrange leaves between two nodes (24 by default). Columns sit two gaps apart, plus a little room for the wires, and lining nodes up with their neighbours never leaves more than two gaps between them. It's your preference, kept for next time and never saved in the scene; the next Arrange uses it.

## Move around

The Schematic moves like an orthographic 3D view, with the same keys from your navigation preset (Preferences > Input), so your 3D-view habits carry over:

- The wheel or a pinch zooms about the pointer.
- The preset's pan and zoom drags work here. With the Operandi preset, Alt+Shift+drag pans and Alt+Ctrl+drag zooms. The orbit drag pans too, since a page can't turn.
- Right-dragging also pans. Dragging empty space selects instead (see below), and middle-dragging cuts wires, unless your preset uses those drags.
- With the pointer over the Schematic, **A** runs **Frame All** and **Shift+A** runs **Frame Selection**. These are the same editable Input Map actions as in the 3D views.
- **Fit** frames every node on the page. Shift-click it to frame the selected nodes.

### The minimap

A small map in the bottom right corner of the canvas shows the whole page: each node is a small block (selected ones in orange), an open group is a dashed outline and a closed group a filled block. The orange rectangle is the part of the page you can see. The map always fits both the page and that rectangle, so it zooms out when you move away from the nodes.

- Click in the map to centre the view on that spot, or drag in it to slide the view (`operandi.graph.centerView`). Like panning, this is never an undo step.
- Drag the map's title strip to move it, or its bottom-right corner to resize it. It stays inside the canvas.
- The **✕** in its corner hides it; **Show ▾ > Minimap** in the toolbar shows or hides it (`operandi.graph.minimap`).

Whether the map shows, where it sits and its size are your preferences, kept for next time and never saved in the scene.

## Live values

Hover a port's dot or a wire to see the value it carries at the current frame. A rig piece's port shows the item channel at the other end of its wire: what feeds an input, or what an output drives.

**Show ▾ > Values** in the toolbar writes that value beside every connected port of the page's compact nodes, as a small label next to the dot. It's kept with the page, so each page can show values or not, and it's saved with the scene; turning it on or off is one undo step (`operandi.graph.showValues`).

## Work with nodes and wires

- Drag a node to move it. Its new place is saved with the scene, and the move is one undo step.
- Click an item's node to select the item.

## Nodegraph ports

A nodegraph port carries the value of one output across the page, so other nodes can use it without a long wire.

- Drag a wire from an output (or from a channel's dot in a node's **OUT** menu) and let go on empty background. A small window asks for the port's **name** (it starts as the node and channel, such as "Camera 1 pos.X") and whether it is **Local** (used on this level only) or **Global** (also inside the groups on this level). **Create** (or Enter) makes it where you let go, in one undo step; **Cancel** or Esc changes nothing.
- The port is drawn as its dot ringed with a dashed circle (wider for a global port) and its name. When the flow runs left to right, the name sits beside the ring, level with the dot. When it runs top to bottom, the name sits under the ring of the instance wired from the output, and over the ring of an instance that feeds inputs.
- A thick dashed link, a little lighter than the background and curved like a wire, joins the first instance to each other instance on the page, under the wires, so you can see which belong together. It isn't a wire and can't be selected. **Show ▾ > Port links** in the toolbar shows or hides these links (`operandi.graph.portLinks`); they are shown by default.
- To use a port, open a node's **IN** menu, drag a channel's dot and let go on empty background: a list of the level's ports opens (type to search). Pick one and a second instance of the port appears there, wired to that input, in one undo step. Ports that come from the same node are greyed (it would read itself back).
- Drag from that instance's dot to other inputs to feed them too.
- The rig keeps an ordinary wire from the port's source to each input; the page draws it through the instance instead.
- Drag an instance to move it; its dashed ring moves with it. Select an instance and press Delete: a second instance goes with the wires it stands for. Deleting the first one (the one wired from the source) leaves the port **unbound**: its other instances stay, drawn hollow with a dim name, and the inputs they fed go back to their own values. A port whose source node is deleted is unbound too.
- To bind an unbound port again, drag a wire from any output and let go on empty background: the window lists **Bind "name"** for each unbound port. Pick one and the port takes that output as its source, with its first instance where you let go, and every input it fed is wired to the new source again, in one undo step.
- An output that already feeds a port can't make a second one: letting its wire go on empty background offers **Place another instance of "name"** instead (or press Enter).
- Hover an instance to light every instance of the same port and its source node; its tooltip gives the port's name, scope, type, source and the number of inputs it feeds.
- Select one instance to show its port in a box at the top right of the page: its name (type a new one and press Enter), **Local** or **Global**, its type, source, instances and inputs fed, and **Delete port**, which deletes the port, all its instances and the wires they stand for, in one undo step.

## Groups

A group gathers several nodes in a frame so a big rig reads in parts. Grouping only changes how the page looks: the rig itself and its wires stay exactly as they were.

- Select two or more nodes and press **Cmd+G** (Ctrl+G on Windows and Linux) to group them, in one undo step. With fewer than two nodes selected, the status bar says why. Groups can hold other groups.
- An open group is drawn as a frame around its members, with its name in a title band at the top. Each wire that comes in from outside gets one port on the frame's upstream edge, and each value a member sends out gets one port on its downstream edge; the ports sit in the middle of their edge. The wires run through those ports.
- Only the title band picks the group: click it to select the group. Inside the frame is ordinary canvas, so a box or lasso drag can start there to pick members. A box or lasso picks the group itself only when it takes in the whole frame.
- Drag the title band to move the group with everything inside. Moving a member resizes the frame around it as you drag.
- Double-click the title band to close the group: it becomes one compact node with its ports, and its members are hidden on this workspace. Double-click it again to open it. Each workspace remembers which groups are closed.
- Select a group and press **Cmd+Shift+G** to ungroup it: its members stay where they are.
- The **▾** at the right of a frame's title band closes the group; the **▸** on a closed group opens it again.
- **Going inside:** click the go-in mark left of the ▾ (or ▸) to go into the group. Only its nodes show, and its ports become two bars along the canvas's edges, inputs on the left and outputs on the right, which stay there as you pan. Wire to and from them as you would to the banks. The trail at the top shows the group (**Scene › Legs**); click **Scene**, or press Ctrl+Up (Cmd+Up on a Mac), to come back out, to the view you left. Scripts go in with `operandi.graph.openLevel level:group:<id>`.
- **Moving nodes in and out:** a plain drag only moves a node, and its frame grows to keep it. Hold **Cmd** (Ctrl on Windows and Linux) while you drag to change its group: let go with the node over an open frame and it joins that group, let go outside its frame and it leaves, and it can go straight from one group into another. While Cmd is held the frames stay put; the frame it would enter gets an accent outline and "drop to move in", the one it would leave a dashed outline and "drop to move out". Moving changes no result: the wires stay, and the group ports follow them. A group left empty is removed.
- **Wiring a group:** you can wire any two nodes, even in different groups: the wire runs through a port on every group edge it crosses, and the ports it needs are made for it. A group's port, though, only wires to the nodes that see it (its members from inside, its neighbours from outside); anything else is refused, and the status bar says why. Wiring through a port: from outside onto an input port feeds every member that port feeds; from inside, drag from an input port to more members, or from a member's output to an output port. To make a new port, let go of a wire on a bank's background: a wire from outside or a member's input on the input bank, a member's output or an input outside on the output bank. The port is made there and wired in one step. A closed group shows **IN** and **OUT** "+" buttons under it when you point at it; they take wires the same way, and a click on one adds a port with nothing wired.
- **Port banks:** an open group's ports sit in a darker column on each side (a row at the top and bottom when the flow runs downward). Each port's name is in the bank, with a dot on each side: the outer dot on the frame's edge takes the wires from outside, the inner dot takes the members' wires. A port nothing uses has a faded name. A port is named after the node it's wired to inside the group (or, with only a node outside wired, that one); double-click the name to edit it right where it is, then press Enter or click anywhere else to keep it (Esc cancels). Leave it empty to go back to the default: **none**, or the name of what it's wired to. A port can be wired outside only, inside only, or both: cut the wire on one side of a port and the port stays, with the other side, until you remove it (✕ in the group's box). A port with nothing wired is called **none** until you wire it, and then takes the name of what it's wired to. A side with no ports still has a narrow bank to drop wires on.
- **A group's properties:** select a group (click its title band) and a box at the canvas's top right shows its name and its ports. Click a name to rename it; ▲ and ▼ reorder the ports; ✕ removes a port and every wire through it, and the canvas says how many went. An input nothing outside is wired to shows a value: it gives that value to every member input it feeds (if the members differ, it's "mixed"). A port you made that nothing uses any more also shows a small ✕ on the frame.
- Scripts use `operandi.graph.group`, `ungroup`, `groupRename`, `groupOpen`, `groupMove`, `groupPortAdd`, `groupPortSet`, `groupPortRemove` and `operandi.graph.groups`.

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
- Drag from an output port (right side) to an input port (left side), or from an input to an output, to wire them. An output can feed many inputs, but an input takes only one wire: let a wire go on an input that already has one and a **Replace Wire** question asks first. **OK** replaces the old wire with the new one (one undo step); **Cancel** keeps the old one. Let an output's wire go on empty background to make a nodegraph port from it; let an input's wire go there to pick a port to feed it.
- Every item node has a **+** button for each side (on a compact node, hover it to see them). Drop a wire on **+** and a menu asks which channel to use: type to search, and pick one to wire it, in one undo step. Channels already on that side are greyed, and so are channels whose type doesn't fit the wire; hovering one says why. Esc or a click outside closes the menu without changing anything.
- Press **+** without a wire and the same menu opens beside it (to the right of **OUT**, to the left of **IN**), to add a channel to that side of the node, ready to wire later. Each channel in it has its own port dot (on the right in the OUT menu, on the left in the IN menu): drag from that dot to a port on another node to link the channel straight away, in one undo step. Let go on another node's **+** and that node's menu opens to pick the other end. Keep the button down, move onto a channel (it lights up) and let go to pick it; or let go where you pressed and the menu stays open, to type a search or click a channel. Enter takes the first channel in the list. When there are more channels than fit, a small arrow above or below the list shows it; rest the pointer on the arrow, or use the scroll wheel, to scroll.
- A channel you added that has no wire shows a small round **✕** beside its name while the node's ports fan out, or while the node is expanded. Click it to take the channel off the node (one undo step). Channels with a wire have no ✕: delete the wire first.
- Press Delete (or **Delete** in the toolbar) to delete the selected wires and nodes, as one undo step:
  - a rig piece node (a constraint, modifier or relationship link) is deleted from the rig, with its wires;
  - an item's node leaves the current page only, and the wires to and from it are deleted. The item itself stays in the scene, and its node stays on other pages;
  - a group is deleted with everything inside it: its pieces are deleted, its items' nodes leave the page, and groups inside it go too.

  To take a node off the page but keep its wires, right-click it and choose **Remove from Page**.

## Scenes from other apps

Opening an LXO scene brings its schematic pages along: each workspace with its name and order, and each node at its place. Backdrops, notes and elbows aren't shown yet; the import report counts them.
