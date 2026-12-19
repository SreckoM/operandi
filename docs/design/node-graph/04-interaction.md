# Node graphs: interaction

**Draft 32, 2026-12-19** (right button: click opens the Add menu, drag pans, needs Jason's OK; adding on empty space places an unwired node; adding into a link: NG-455..458; group A decided by Jason: Q4, Q14, Q19; Q47 settled: group to group in one drag; Q16, Q17, Q18, Q20 settled; Arrange packs nodes down to a safe zone; orientation per domain with a nodegraph override; wire elbows; notes; Q46 settled: Cmd on macOS; groups reached by Shift+drag move as one block; Ctrl+Shift+drag moves upstream; box and lasso select groups and nodegraph ports; Shift+drag a group; Ctrl+drag into and out of groups; Shift+drag moves downstream; attached nodegraph port instances; drop menu with nodegraph ports; paste makes another node of the same target (Q38); wire to add connector opens a searchable channel menu (Q40); zoom like the viewport; X cut tool; channel editing as in Properties; pinned nodes; Arrange: fewer crossings, groups as blocks; every button is a command; minimap gestures; double-click expands; Delete on reference nodes, Q15 settled; Alt+Shift+drag cuts; pan, box/lasso, cut line, port fan; Ctrl/Cmd+G; moving nodes in and out with a modifier; groups; targets; the user-built channel mapping; orientation and compact nodes). Part of the node graph specification. It covers
what the user does with a node graph: moving around, selecting, adding
nodes, connecting, splitting a composed port, deleting, arranging, editing
values, and how the graph links to the rest of Operandi. The words come
from `02-glossary-data-model.md`, the looks from `03-canvas-drawing.md`.
Rules continue the numbering, **NG-140 to NG-249**.

Built from what the shared canvas (`crates/operandi-app/src/node_canvas/`),
the rig Schematic and the material board do today (see `01-inventory.md`),
plus the decisions on pages 02 and 03. Written without Jason's private
specs (SC, NE, RG); where they disagree, the specs win until we've talked.
Default keys are *provisional*: every one lives in the editable Input Map.

---

## 1. Ground rules

- **NG-140** **Every gesture is a command** (UIC-160/161, NG-60). A drag,
  a menu entry, a key and a typed command line go through the same
  operation and give the same result. The canvas only changes its own
  view; everything else is the level's command.
- **NG-141** **One gesture, one undo step.** A drag that moves five nodes,
  a connect that replaces a wire, or a switch that moves wires from a
  whole port to its components is one step, named after the gesture
  ("Connect Math.out → Mesh.pos.y"). **View changes** (pan, zoom, page,
  level) are never undo steps (NG-43).
- **NG-142** **Escape cancels** a drag in progress (move, wire, marquee)
  and leaves everything as it was. Nothing is committed until the pointer
  is released.
- **NG-143** **A refused gesture changes nothing and says why** (NG-34):
  the reason appears next to the pointer while dragging, and in the status
  bar after a refused drop or command. Refusals are never silent.
- **NG-144** **The same gesture means the same thing on every level.**
  A level may refuse a gesture (a read-only level, a locked node), but it
  never gives it another meaning.

## 2. Moving around

- **NG-150** **Pan** follows the user's **3D view navigation preset**
  (Jason, 2026-12-13, Q14), so the graph and the flat 3D views pan the
  same way, over nodes and wires too; two-finger scroll on a trackpad
  also pans. Left-drag on empty space is always the selection (NG-162).
  Middle-drag is the cut line (NG-184a) only where the preset leaves the
  middle button free; otherwise X then drag cuts. The mockup pans with
  Alt+drag and right-drag as a stand-in for a preset. Panning is never an undo step.
  The right-click menu opens on a right-click that doesn't move.
- **NG-455** **Right mouse button** (Sylvain, 2026-12-19; *needs Jason's
  OK*, it adds to his Q14 answer in NG-150). A right click, released
  **without moving**, opens the Add menu where it was clicked (NG-170),
  or on a link, the Add menu into that link (NG-458); the menu opens on
  the button's release, never on its press. A **right-drag pans** the
  whole graph, like Alt+drag or middle-drag, starting on empty space, a
  link or a node, and never opens the menu. If Jason keeps panning on
  the navigation preset only, the right click still opens the menu on
  release.
- **NG-151** **Zoom** (Sylvain, 2026-12-13): the same controls as the
  3D viewport: the **mouse wheel**, **Alt+Shift+drag** (right or up zooms
  in), or pinch on a trackpad. Zooming is always **about the pointer**
  (for a drag, where it started): the graph point under it stays put.
  Limits 10% to 300% (NG-73). A zoom readout in the toolbar shows the
  level; clicking it goes back to 100%. Zoom is a view change, never an
  undo step and never saved in the scene.
- **NG-152** **Fit:** *Fit All* frames every node on the page; *Fit
  Selected* frames the selection. Both are in the level's toolbar and on
  the same keys as the 3D view: **A** frames everything, **Shift+A**
  frames the selection (Jason, 2026-12-13, Q19; NG-240). A page shown for the first time fits itself.
- **NG-152a** **Minimap** (NG-135a): a click in it centres the view on
  that spot; dragging in it slides the view. Like panning, it's never an
  undo step.
- **NG-153** **Going into a level:** double-click a node's go-in mark
  (NG-81), or its menu's *Open*. **Going out:** a breadcrumb part
  (NG-80), or the go-out key. The level you leave keeps its view (NG-82).
- **NG-154** **Pages:** the page picker in the top bar switches pages.
  Creating, renaming and deleting a page are commands; deleting a page
  never deletes a node (NG-51).
- **NG-156** **Switching orientation** (NG-44): a toggle in the level's
  toolbar sets **this nodegraph's** orientation, with a *Use domain
  default* entry to clear it; Preferences holds the default for each
  domain (Sylvain, 2026-12-13, Q42). It turns the whole graph 90° (NG-40a). The
  level's override is saved in the scene with its layout, and is one
  undo step; changing a domain default in Preferences isn't.
- **NG-157** **Compact or expanded** (NG-75): a toggle in the toolbar for
  the page. Layout, one undo step.
- **NG-155** **Jump to a node:** a *Find* field (search by node name,
  kind or port) lists matches on the current level; picking one selects
  it, switches to a page that shows it, and frames it.

## 3. Selecting

- **NG-160** **Click** a node or wire to select only it. **Shift-click**
  adds to the selection, **Cmd-click** (Ctrl on Windows and Linux)
  toggles one thing in or out. Clicking empty space clears the selection.
  A Shift-click on a node that's already selected takes it out only when
  the button is released **without moving**; if the pointer moves, the
  gesture is a Shift+drag instead (NG-210a) and the node stays selected.
  The same holds for Cmd: a Cmd-click toggles, a Cmd+drag moves nodes
  out of their group.
- **NG-456** **Selecting a link** (Sylvain, 2026-12-19). Clicking a wire
  selects it and clears the node selection; it's drawn as NG-454 says.
  With a wire selected, **Tab** (the Add key) opens the Add menu into it
  (NG-458), as a right-click on it would.
- **NG-161** Nodes and wires can be **selected together**. Ports aren't
  selected; a port is a place to start or end a wire.
- **NG-162** **Box or lasso** (Sylvain, 2026-12-13): left-drag on empty
  space selects nodes, in one of two modes chosen with a **Select: Box /
  Lasso** switch in the level's toolbar (a user preference, not saved in
  the scene):
  - **box**: every node and nodegraph port instance the rectangle
    touches, and every open group whose **whole frame** it holds (a
    closed group counts as soon as the box touches it, like a node);
  - **lasso**: every node, nodegraph port instance and group whose
    centre is inside the drawn shape.

  A box drawn **inside** a group's frame selects its members, not the
  group (Sylvain, 2026-12-13). A selected group brings **all its
  members** into the selection, so dragging, Delete (NG-219), Arrange
  (NG-212c) and Shift+drag treat it as one block; its frame is drawn
  selected. A selected nodegraph port instance has its ring drawn in
  the accent colour. The status bar counts nodes, groups and nodegraph
  port instances separately.

  Either also selects the wires between selected nodes. Shift adds to the
  selection and Cmd toggles, as with clicks; a press and release without
  moving clears the selection. Nodes inside a closed group can't be
  picked (the group is one node). Selecting never expands a node;
  double-click does (page 03, NG-76a).
- **NG-163** **Select all / none / invert** apply to the current page.
  *Select upstream* and *select downstream* add everything that feeds, or
  is fed by, the selection.
- **NG-164** **Scene selection sync.** A node that stands for something
  the scene can select (an item, a material layer) selects it in the scene
  when clicked, and lights up when the scene selects it (NG-100 "lit"),
  both ways. Nodes that stand for nothing selectable outside the graph
  (rig pieces, free material nodes) only have graph selection: selecting
  one changes **nothing** in the scene (Sylvain, 2026-12-13, Q16). This stays so
  until it's decided what a rig piece shows in the scene tree, and where
  (tied to Q36, where a graph lives in the scene).
- **NG-165** Graph selection is **kept per page for the session**, like
  the view (NG-43): it isn't saved in the file and isn't an undo step.

## 4. Adding nodes

- **NG-170** **One Add menu per level**, the same list wherever it opens:
  from the toolbar's *Add ▾*, from a right-click on empty space, and from
  the *Add* key (NG-240). It groups node kinds **by family** (NG-92), in
  a fixed order, under a short **Recent** group at the top with the last
  few kinds used on this kind of level (Sylvain, 2026-12-13, Q17).
- **NG-171** **Search first.** The Add menu opens with a search field
  already focused; typing filters every kind by name and by what it does
  ("multiply" finds Math). Enter adds the first match.
- **NG-172** **The new node appears where the menu opened** (the pointer,
  or the middle of the view for the toolbar), is the only thing selected,
  and is one undo step.
- **NG-457** **Added on empty space, a node is not wired** (Sylvain,
  2026-12-19). From a right-click on empty space or Tab with no wire
  selected, the new node lands where the click was (for Tab, under the
  pointer), wired to nothing. On a Mesh Stack level a step added this way
  stays **unplugged** until it's wired (page 05, NG-462).
- **NG-458** **Add into a link** (Sylvain, 2026-12-19). A right-click on a
  wire, or Tab with a wire selected, opens the Add menu showing only the
  kinds that fit that wire: an input and an output of its type. The new
  node goes **between the wire's two nodes**: the wire now ends at the
  new node's input, and a new wire leaves its output for the old end.
  It's placed between them; if the gap is too small, the old end node and
  every node from there onwards along the flow move along by the room
  needed, so nothing overlaps. One undo step, which also covers the
  moves. A wire that runs backwards on screen gets the node with nothing
  moved. A domain may refuse a node in some wires and says why (page 05,
  NG-464).
- **NG-173** **Add from a wire.** Dropping a dragged wire on empty space
  opens the **drop menu** at the pointer, with a search field
  (Sylvain, 2026-12-13):
  - dragged from an **output**: *New nodegraph port* at the top (NG-188),
    then the Add menu's kinds that have a **compatible input** (NG-22);
  - dragged from an **input**: the **nodegraph ports** this input can use
    (matching type, in scope by NG-66, not making a loop) at the top
    (NG-189), then the kinds with a compatible output.

  Picking an entry adds it and connects it, as one undo step. Escape
  leaves nothing behind. A **lifted** wire (NG-183) dropped on empty
  space still disconnects, with no menu.
- **NG-174** **Add from the scene.** Dragging items from the Items list,
  channels from the Channels list or layers from the Shader Tree onto the
  canvas makes a reference node for each one (NG-12) on the current page.
  Something already on the page is selected and framed instead of placed
  twice.
- **NG-175** Kinds that need something first (a rig piece that needs an
  item) are **shown greyed with a reason**, not hidden, so the user learns
  what's missing (UIC-07).

- **NG-176** **Build the mapping** (NG-17). A node's **"+"** row
  (NG-115) or *Channels…* in its menu opens the **channel picker**: the
  target's channels, grouped as in Properties, with a search field and a
  three-way choice per channel, **In / Out / off**. Opening it from the
  input side's "+" puts the choice on In; from the output side, on Out.
  Each change is one undo step.
- **NG-177** **Drag channels in.** Dragging a channel from Properties or
  the Channels list onto a node maps it: dropped on the node's
  **upstream half** (left, or top when vertical) it becomes an input, on
  its **downstream half** an output. Dropped on
  empty space, it places the target's node there (if it isn't on the
  page) with that one channel mapped as an output (the common case:
  reading a value). One undo step.
- **NG-178** **Map from a wire, like a group port** (Sylvain,
  2026-12-13, Q40; compare NG-217). While a wire is dragged over a node
  whose target has unmapped channels, an **add connector** ("+") appears
  on the side the wire would arrive at: the upstream edge for a wire
  from an output, the downstream edge for one dragged back from an
  input. Releasing on it opens a **channel menu** at the pointer:
  - a **search field** at the top, focused, filtering as you type;
  - the target's **unmapped** channels, grouped as in Properties, showing
    only those whose type fits the wire (NG-22); the others are listed
    faded with the reason;
  - picking one maps it in that direction and connects the wire, in one
    undo step (`graph.map` plus `graph.connect`); Esc or a click outside
    cancels and nothing changes.
- **NG-178a** **Map without a wire.** Hovering a node shows its "+"
  (NG-115); clicking it opens the same channel menu, with search, for
  that side, and picking a channel maps it with no wire. One undo step.
- **NG-179** Refusals while mapping say why: a channel already mapped the
  other way (NG-17b), a channel the domain won't let the graph drive (a
  read-only channel can only be an output).

## 5. Connecting and disconnecting

- **NG-180** **Drag from a port to a port** to connect, in either
  direction (output to input, or input to output). While dragging, ports
  that can't take the wire fade (NG-113) and the wire shows the refusal
  reason next to the pointer when it's over one (NG-143).
- **NG-180a** **Starting a wire on a compact node** (NG-75): hover the
  node and its **port fan** opens (page 03, NG-78): every port as a dot
  just outside its edges, with its name. Drag from one of those dots to
  start a wire. While dragging, every other compact node opens its fan
  with only the ports that can take the wire; release on one to
  connect. On a node expanded by double-click (NG-76a), its ports are
  its rows' dots.
- **NG-181** **Drop on a node's body** connects to its **first free
  compatible input**, top to bottom; if none is free, to the first
  compatible one, replacing its wire (NG-31).
- **NG-182** **Replace.** An input takes one wire (NG-31). Connecting
  into an input that already has a wire **asks first** (Sylvain,
  2026-12-17): a Replace Wire confirmation names the input, the wire it
  has and the new one; OK replaces it in one undo step, Cancel keeps the
  wire that was there. Letting the same wire go on the same input again
  does nothing.
- **NG-183** **Lift a wire.** Dragging from a **connected input** picks
  up its wire: drop it on another input to move it, or on empty space to
  disconnect it. Dragging from an output always starts a **new** wire
  (NG-23: outputs feed many inputs).
- **NG-188** **Make a nodegraph port** (NG-64): drag a wire from an
  output, drop it on empty background and pick *New nodegraph port*. The
  port's receiving instance appears where the wire was dropped, named
  after the source channel, local, and selected so it can be renamed in
  its properties. One undo step (`graph.ngPortAdd`). An output already
  feeding a nodegraph port on the same surface reuses it: the menu
  offers *Place another instance of "Camera Pos X"* instead.
- **NG-189** **Use a nodegraph port**: drag a wire from an input, drop it
  on empty background and pick a port in the menu. A giving instance is
  placed there and connected, one undo step (`graph.ngPortPlace`).
  Dragging from a giving instance's dot starts a new wire to more
  inputs; dragging an instance's body moves it (NG-210). Selecting an
  instance shows the port in the properties panel: name, scope
  (local / global), source, instances, inputs fed, and *Delete port*.
  Delete on a selected **instance** removes that instance and its wires;
  deleting the receiving one leaves the port unbound (NG-69).
- **NG-189a** **Attached instances follow their node** (Sylvain,
  2026-12-13). An instance stays where the user put it **relative to
  the node it belongs to**:
  - a **receiving** instance belongs to the node whose output feeds it;
  - a **giving** instance belongs to the node it feeds, **only while it
    feeds exactly one input**. One feeding several nodes belongs to none
    and stays where it is.

  Dragging that node, by itself or in a selection or group, moves its
  attached instances with it, in the same undo step. Arrange (NG-212)
  lays the node and its attached instances out as **one block** and
  keeps their offset, measured from the node's edge: a receiving
  instance always ends up downstream of the node it reads, a giving
  instance upstream of the node it feeds, so a node that grows (expanded,
  NG-76a) never covers its own instance. Dragging an instance on its own
  changes its offset. Arrange routes other wires around an attached
  instance with elbows (NG-135c).
- **NG-184** **Disconnect** also by selecting wires and pressing Delete
  (NG-200), or with *Disconnect* in a wire's or an input's right-click
  menu. A disconnected input goes back to its own value (NG-24).
- **NG-184a** **Cut line** (Sylvain, 2026-12-13): **middle-drag**
  anywhere, or on a trackpad or a mouse without a middle button, press
  **X** (the cut tool, `graph.tool value:cut`) and then left-drag; the
  tool goes back to selecting after one cut, and X again or Escape
  cancels it (Q49; Alt+Shift+drag now zooms, NG-151). It draws a straight line (page 03, NG-135); on release, every
  visible wire it crosses is **disconnected**, as one undo step named
  "Cut wires". The status bar says how many were cut; each input goes
  back to its own value (NG-24). The gesture is recorded as one
  `graph.disconnect` per wire. A line that crosses no wire changes
  nothing. Wires hidden inside a closed group can't be cut from outside.
- **NG-184b** **Wire elbows** (Sylvain, 2026-12-13, NG-135c). **Double-click a
  wire** to add an elbow there; drag an elbow to move it (the wire
  follows); select an elbow and press Delete, or double-click it, to
  remove it. Each is one undo step, layout only. Cutting or
  disconnecting a wire removes its elbows with it. *Provisional:* the
  double-click gesture.
- **NG-184c** **Notes** (Sylvain, 2026-12-13, NG-135b). *Add note* in the
  background's right-click menu places a note at the pointer and starts
  editing its text; double-click a note to edit it again, drag it to
  move it, drag its corner to resize it, Delete to remove it. Each
  change is one undo step, layout only.
- **NG-185** **Loops** (NG-32) are refused while dragging, with the
  reason "This would make a loop through Math, Clamp", not after the drop.
- **NG-186** **Composed ports and components** (NG-29):
  - a drop on a **composed port's row** connects the whole port;
  - a drop on a **component row** connects that component;
  - hovering a **collapsed** composed port for about half a second while
    dragging opens it, so a component can be reached; it closes again if
    the wire leaves without a drop (*provisional* timing);
  - a whole wire and component wires never share a port (NG-29a): the
    connect replaces the others, and the status bar says which.
- **NG-187** **Driving a single value from a composed one** (or the
  reverse) is never guessed. A `vector3` output dropped on a `number`
  input is refused with "Pick a component: open pos to wire x, y or z"
  unless a component row is the target. *Provisional*, see NG-22.

## 6. The composed / decomposed switch

- **NG-190** **Click a composed port's arrow** (NG-120) to open or close
  it. It's a layout command (NG-28, NG-40): one undo step, saved with the
  page, never changes a result or a wire.
- **NG-191** **Alt-click** an arrow opens or closes every composed port
  on that node. A node's right-click menu has *Open All Ports* and *Close
  All Ports*.
- **NG-192** The switch works the same on **inputs and outputs**, on
  every level, and on read-only levels too: it's layout, so it doesn't
  edit the backing data. NG-83a: layout changes on a read-only level are
  allowed and saved per user (Sylvain, 2026-12-13, Q18).

## 7. Delete, remove from page, hide

Three different actions with three different names, on every level
(NG-144). Today Delete and Backspace mean different things on the rig and
the material board; this section makes them one.

- **NG-200** **Delete** (Delete or Backspace) removes the selection
  **from the backing data**:
  - selected **wires** are disconnected (NG-184);
  - selected **stored nodes** (rig pieces, free material nodes) are
    deleted, with their wires;
  - selected **reference nodes** (items, material layers) leave the
    **current page only**, and their wires are deleted (Sylvain,
    2026-12-17). The **target is never deleted**: the item or layer stays
    in the scene, and channels the node drove go back to their own
    values (NG-12). The status bar says so ("Camera 3: node deleted; the
    item stays in the scene"). Sylvain, 2026-12-13 (Q15);
  - **locked nodes** refuse Delete (NG-203).
- **NG-201** **Remove from Page** takes nodes off the current page only.
  Their wires stay in the data and show as stubs on the nodes left behind
  (NG-52). It's in the node menu and on its own key.
- **NG-202** **Hide** keeps a node on the page but folds it out of sight;
  its wires show as stubs, and double-clicking a stub shows it again
  (today's material board). Hide and Remove from Page stay **two
  actions with clear names** (Jason, 2026-12-13, Q4).
- **NG-203** **Locked nodes and wires** (NG-105) refuse Delete with the
  reason ("The Output node belongs to the material"). Deleting a mixed
  selection deletes what it can, skips the locked parts, and says how many
  were skipped.
- **NG-204** **Deleting something used elsewhere** (a stored node with
  wires on other pages) is allowed; the status bar names the other pages
  that lost wires, and Undo brings everything back.

## 8. Moving, arranging, copying

- **NG-210** **Drag a node** to move it. Dragging a selected node moves
  the whole selection. The move is one undo step (NG-141) and is layout
  only (NG-41).
- **NG-210a** **Shift+drag moves a node with everything downstream**
  (Sylvain, 2026-12-13). Every node fed, directly or further along, by
  the dragged node (or the dragged selection) moves with it by the same
  amount. The chain is followed through group ports (members fed by a
  group input, and what a group output feeds) and through nodegraph
  ports (from the receiving instance to its giving instances). Nodes
  upstream and beside it stay put. Attached instances follow their
  nodes (NG-189a). A **group the chain reaches from outside moves as one
  block** (Sylvain, 2026-12-13): all its members shift by the same
  amount, keeping the layout inside it, whichever of them the chain
  actually feeds, and the chain carries on from all its outputs. Inside
  the dragged node's own group, members follow the chain one by one. It's layout only, one undo step, and the status bar
  says how many downstream nodes moved. The selection doesn't change.
  **Shift+drag a group** (its tab, or a closed group) the same way: it
  moves with every node downstream of its output ports (Sylvain,
  2026-12-13).
- **NG-210b** **Ctrl+Shift+drag moves a node with everything upstream**
  (Sylvain, 2026-12-13; Cmd+Shift on macOS, decided Q46): the mirror of NG-210a.
  Every node that feeds the dragged node or group, directly or further
  back, moves with it, through group ports and from a giving nodegraph
  port instance back to its receiving one. A group the chain reaches
  from outside moves as one block, as in NG-210a, and the chain carries
  on from all its inputs. It **never changes what a
  group holds**: Ctrl alone takes nodes in and out (NG-218), Ctrl+Shift
  only moves. Layout only, one undo step; the status bar says how many
  upstream nodes moved.
- **NG-211** **Snapping** (*provisional*): nodes snap to the dot grid
  (NG-72) while a modifier is held, or always when the page's snap toggle
  is on.
- **NG-212** **Arrange** places the selected nodes (or the whole page if
  nothing is selected) downstream by data flow, in the user's
  orientation (NG-71), keeping pinned
  nodes where they are. One undo step. How it lays nodes out
  (Sylvain, 2026-12-13):
  - **NG-212a Columns by depth.** A node's depth is the longest chain of
    wires leading into it; nodes go in columns by depth along the flow.
    Column width and spacing follow the nodes' **real sizes** (compact or
    expanded), so nothing overlaps.
  - **NG-212b Fewer crossings.** Inside each column, nodes are reordered
    to reduce the wires that cross between neighbouring columns: each
    node moves towards the average place of the nodes it connects to,
    sweeping downstream then upstream a few times, and the order with
    the fewest crossings wins. A wire that **skips columns** counts in
    every column it crosses: it gets a placeholder lane there, ordered
    with the nodes, so the node it starts from sits on the side it runs
    to and no node is placed across its path (Sylvain, 2026-12-13).
    Across the flow, each node then lines up with the nodes it connects
    to, keeping its column's order and spacing, so a long wire's ends
    line up with its lane. An instance attached to a node (NG-189a)
    moves with that node as one block; a giving instance feeding several
    nodes is placed just upstream of the first node it feeds. A
    long diagonal wire can still pass over a node, since wires are drawn
    as one curve between their ends; Arrange then adds wire elbows
    (NG-135c) so it routes around nodes. Ties keep the nodes' current order, so
    running Arrange twice changes nothing. The status bar says how many
    crossings there were before and after.
  - **NG-212c Groups as blocks.** Each group is arranged **inside first**
    (its members by the same rules, with its inputs upstream and outputs
    downstream), then placed at the top level as **one block** the size
    of its frame, wired to the rest through its ports. Members never
    leave their group and frames never overlap other nodes. A closed
    group takes the room of its open frame, so opening it later doesn't
    push into its neighbours. Nested groups do the same, innermost
    first.
  - **NG-212d Selection only** (Sylvain, 2026-12-13). With two or more
    nodes selected, Arrange lays out **only those**, using only the
    wires between them, and keeps them **centred where they were**;
    every other node stays put. A group whose members are all selected
    (or a selected group) is arranged as a block; selected members of a
    group that isn't wholly selected are arranged inside it, in place.
    A selected group on its own arranges its inside. With one node
    selected, Arrange does nothing and says why; with nothing selected,
    it arranges the whole page. It doesn't push unselected nodes out of
    the way, so the result can overlap them (*provisional*).
  - **NG-212e Pinned nodes stay put** (Sylvain, 2026-12-13). **Pin**
    (P, the node menu, or the Pin button in its panel) marks the
    selected nodes as pinned on the current page (a layout flag, NG-40);
    pressing it again unpins them. A pinned node has a second, dashed
    border just outside its own (Sylvain, 2026-12-17) and can still be
    dragged by hand. Arrange never moves a
    pinned node: it lays everything out as usual, shifts the result so
    it lines up with the pins on average, then slides the other nodes in
    each column across the flow past any pin in their way. A group with
    a pinned member is laid out around that member and then stays where
    that puts it. The status bar says how many pinned nodes stayed.
    Pin and Unpin are one undo step each.
  - **NG-212f Tight spacing with a safe zone** (Sylvain, 2026-12-13).
    Arrange packs nodes **as close as it can**, never closer than the
    **safe zone**: a user preference (default 24 canvas units) giving
    the smallest gap between two nodes in a column. Columns are spaced
    by twice the safe zone plus a little room for the wire curves. After
    lining nodes up with their neighbours (NG-212b), no gap in a column
    is left wider than its minimum plus one safe zone, so alignment
    never spreads nodes far apart. Group frames and attached instances
    count as part of their block. The preference is set next to the
    Arrange button and in Preferences (`graph.arrangeSafeZone`); it's
    never saved in the scene and isn't an undo step, and it applies the
    next time Arrange runs.
- **NG-213** **Copy, Cut, Paste and Duplicate** work on **stored nodes**
  and the wires between them. Pasted nodes get new keys (NG-13), land at
  the pointer, and become the selection. Wires to nodes that weren't copied
  are dropped, except on Duplicate with Alt, which keeps incoming wires
  (*provisional*). A pasted **reference node** points at the same target
  and becomes **another node of it** (NG-14a, key `item:5#2`), with its
  outputs mapped as copied; inputs already driven on another node of that
  target are left unmapped, with a note (one driver per channel).
  Locked nodes are never pasted.
- **NG-213a** **Paste between files** (Sylvain, 2026-12-13, Q20). Copy puts
  the selection on the **system clipboard as text**: the `graph.*` lines
  that rebuild it, with keys made local (NG-393). Pasting in another
  scene replays them as one undo step. A reference node whose target
  doesn't exist in that scene comes in as a **broken reference**
  (NG-93), keeping its mapping, so it can be pointed at another target.
- **NG-214** Paste works across levels **of the same domain** (rig to rig,
  material to material). Across domains it's refused with a reason.

### 8.1 Groups

- **NG-215** **Group** (Cmd+G on macOS, Ctrl+G on Windows and Linux)
  puts the selected nodes into a new group where they were, making the
  ports their wires need (NG-59). It needs **two or more** selected nodes;
  with fewer, nothing happens and the status bar says why. The same
  action is in the right-click menu and in the Properties panel of a
  multi-selection. **Ungroup** (Cmd+Shift+G, Ctrl+Shift+G) puts a group's
  members back in its parent and restores the direct wires. Each is one
  undo step; the result never changes (NG-57).
- **NG-216** **Go in and out**: a click on a group's go-in mark, left of
  its ▾ / ▸ mark, goes in (a double-click on the title band already
  closes and opens the group, NG-127a; *provisional*, 2026-12-17); the
  breadcrumb or the go-out key comes back out (NG-153). Inside, the
  group's ports are the port bars (NG-126), and `graph.openLevel
  level:group:<id>` goes straight in.
- **NG-217** **Adding ports.** Inside a group, drag a wire from a
  member's input to the **input bar's empty slot** to make a new group
  input wired to it (named and typed after that input); drag from a
  member's output to the **output bar's empty slot** for a new group
  output. From outside, dropping a wire on a closed group's empty slot
  does the same from the other side. Ports can be renamed, reordered and
  removed from their right-click menu; removing a port removes its
  wires, and says so.
- **NG-218** **Moving nodes in and out** takes one modifier, **Ctrl**
  (Sylvain, 2026-12-13; Cmd on macOS, where Ctrl+click is a right-click,
  decided Q46), so an ordinary drag never changes what a group holds:
  - a **plain drag** of a member only moves it; the group's frame grows
    to keep it (NG-127b);
  - **Ctrl+drag a member out** past its frame's edge and release: it
    leaves the group and lands at the group's level. Releasing while
    still inside the frame changes nothing;
  - **Ctrl+drag a node from outside** onto an open group's frame and
    release: it joins the group;
  - **Ctrl+drag a member onto another group's frame** and release: it
    moves **straight across**, out of its group and into the other, in
    one undo step, with its wires rerouted through both groups' ports
    (NG-59b) (Sylvain, 2026-12-13, Q47).

  Shift+drag no longer adds to a group: it moves a node with everything
  downstream (NG-210a). Ctrl+Shift+drag never changes a group either: it
  moves a node with everything upstream (NG-210b).
  The decision follows the dragged node's centre, and the modifier can
  be pressed or let go during the drag; the frames show what will happen
  (NG-127b). A multi-selection moves together. Wires are rerouted as
  NG-59b says, in one undo step, and the status bar says how many ports
  were made or removed.
- **NG-219** **Copy and paste** a group copies its members, inner wires
  and ports together (NG-213). A group can't be deleted while keeping its
  members: Delete deletes the group **and** its member nodes (reference
  nodes only as nodes, NG-200; locked members go back to the parent);
  Ungroup keeps them.

## 9. Editing values and settings

- **NG-220** **Editing a channel in a node** (NG-95) behaves exactly as
  in Properties, because it is the same field: one click types (the
  whole value selected), arithmetic works (UIC-52), **nothing changes
  until Enter, Tab or a click elsewhere**, Escape puts the old value back
  (UIC-51); the mini-slider drags live, steps on a click of either half,
  Shift is 10× faster and Ctrl 10× slower (UIC-53), with the same
  detents (UIC-54). Clicking the status light keys the channel, clicking
  the label selects it (UIC-112, UIC-119), and the field's right-click
  menu is the channel's menu from Properties. Each edit runs the same
  command as Properties (`graph.set`, NG-16): one undo step per typed
  value, one per drag.
- **NG-221** **The Properties panel shows the selected node's target**
  (NG-14): its channels, the same page Properties shows for that item or
  record anywhere else. Its settings (a Math node's operation, an Expression's formula, a Clamp's
  limits) and every input's own value appear there, in the same form as
  any other Properties page. The canvas and Properties edit **the same
  value** (UIC-244).
- **NG-221a** **The mapping in properties** (Sylvain's mockup,
  2026-12-12). A node's properties list its ports one per row: the port
  name, a **channel dropdown** (which channel of the target the port is
  bound to, NG-17) and its direction (In or Out), with a "+" row to add
  one. For compact nodes this is where ports are built and renamed; for
  expanded nodes it's the same list the canvas shows.
- **NG-222** A **driven input** (NG-24) shows its value read-only, in the
  driven style, with "Driven by Math.out". Clicking that link selects and
  frames the driving node.
- **NG-223** **Settings that change ports** (an Expression's formula, a
  Switch's case count) change them in the same undo step. Wires on ports
  that disappear are dropped, and the status bar names them (NG-25).
- **NG-224** A node's right-click menu holds its **most used settings**
  as a shortcut (today's Math operation list), never as the only place to
  change them.

## 10. Links to the rest of Operandi

- **NG-230** **From Properties to the graph.** A driven channel's "Driven
  by…" button opens the graph's level and page, selects the driving node
  and frames it.
- **NG-231** **From the graph to the scene.** *Show in Items List* and
  *Show in Properties* in a node's menu, plus *Frame in 3D View* for a
  reference node, which selects and frames its item. (Double-click on a
  node expands it, NG-76a, so it no longer does this.)
- **NG-232** **Shader Tree.** A layer's "Nodes (N)" row opens the
  material's level. Selecting a layer in the Shader Tree lights its node
  (NG-164).
- **NG-233** **Live result.** Every committed edit updates the 3D view
  right away; a drag that scrubs a value updates it while dragging, using
  the domain's evaluation (NG-62).

## 11. Keys

- **NG-240** Every key is an Input Map action (shown in menus and tooltips from the
map). Every button runs a command too (NG-357), so any toolbar, menu or
panel button can be given a key; page 06 lists them (section 3.6). These keys act **only while the pointer is over the canvas**, never
elsewhere in the app, and every one can be remapped (Jason, 2026-12-13, Q19).
**Space is not used** on the canvas: it already opens Mini Properties or
cycles selection modes (#1075).

| Action | Default |
|---|---|
| Add menu (search) | Tab |
| Delete | Delete, Backspace |
| Remove from Page | Shift+Delete |
| Hide | H |
| Fit All / Fit Selected | A / Shift+A (as in the 3D view) |
| Arrange | L |
| Pin / Unpin the selection | P |
| Select All / None | Cmd+A / Cmd+Shift+A |
| Copy / Cut / Paste / Duplicate | Cmd+C / Cmd+X / Cmd+V / Cmd+D |
| Group / Ungroup | Cmd+G / Cmd+Shift+G (Ctrl on Windows and Linux) |
| Move into or out of a group | Ctrl+drag (Cmd+drag on macOS) |
| Move a node with everything downstream | Shift+drag |
| Move a node with everything upstream | Ctrl+Shift+drag (Cmd+Shift on macOS) |
| Go out a level | Cmd+Up |
| Find | Cmd+F |
| Pan | The user's 3D view navigation preset, two-finger scroll, click or drag in the minimap |
| Box or lasso selection (switch in the toolbar) | Left-drag on empty space |
| Cut wires | Middle-drag where the navigation preset leaves it free, or X then drag |
| Zoom | Mouse wheel, Alt+Shift+drag, pinch |
| Cancel drag | Escape |

These apply only while the pointer is over the canvas, so they don't
clash with the same keys in the 3D view.

## 12. Undo at a glance

| Gesture | Undo step? | Changes the file? |
|---|---|---|
| Pan, zoom, fit, page or level switch | No | No |
| Select | No | No |
| Move, arrange, composed switch, hide, remove from page | Yes | Yes (layout) |
| Add, delete, connect, disconnect (also a cut line), edit a value or setting | Yes | Yes (data) |
| Create, rename, delete a page | Yes | Yes (layout) |
| Group, ungroup, add or remove a group port, move into or out of a group | Yes | Yes (structure; results unchanged) |

---

## 13. How today's code lines up

| Rule | Rig Schematic | Material board / graph | Gap |
|---|---|---|---|
| NG-150 marquee vs pan | Left-drag pans | Left-drag pans | SC-Q12 |
| NG-160 multi-select | One node or wire | One node | New |
| NG-164 scene sync | Items only | Layers | Pieces stay graph-only (as proposed) |
| NG-170 one Add menu | Toolbar only | Right-click only | Merge |
| NG-171 search | No | No | New |
| NG-173 add from a wire | No | No | New |
| NG-183 lift a wire | Partly (unwire) | Yes (lift from input) | Rig |
| NG-186 component drops | Channels are separate ports | No | Depends on NG-27 |
| NG-200 Delete meaning | Removes from page / unwires | Deletes; Backspace hides | Make one |
| NG-213 copy / paste | No | No | New |
| NG-221 Properties shows the node | No | Layers yes, free nodes in a side panel | Rig |
| NG-230 Driven by… | Yes | "driven by nodes" button | Frame the node too |
| NG-150 pan by the 3D view navigation preset | Left-drag pans | Middle / left-drag pans | Change |
| NG-162 box or lasso selection | No | Box | Lasso new |
| NG-184a cut line | No | No | New |
| NG-215 groups | No | No (MaterialX graphs have them in files) | New |
| NG-218 move in / out with a modifier | No | No | New |

---

## 14. Open questions

Decided (Sylvain, 2026-12-13): Q16 rig pieces stay graph-only for now; Q17 Add menu by family with a Recent group; Q18 layout on read-only levels saved per user; Q20 paste between files as text through the clipboard.

- ~~Q14 Left-drag on empty space~~: decided (Jason, 2026-12-13):
  selection; panning follows the 3D view navigation preset (NG-150). This
  changes the rig Schematic, which pans on left-drag today (SC-Q12).
