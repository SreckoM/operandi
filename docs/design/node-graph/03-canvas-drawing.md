# Node graphs: canvas and drawing

**Draft 27, 2026-12-19** (tabs for open pages and stacks, one following tab, one toolbar for every domain, one panel kind with several windows, links light up under the pointer: NG-450..454; read-only layout saved per user; group C settled: families, type colours, live values, notes, elbows, pinned sides; port links; nodegraph port instances; unused mapped ports get a ✕; hover "+" on compact nodes; array inputs as pills; locked rig wires; connected channels not editable; channel rows are Properties rows; one expanded node at a time; expanded nodes on top with a shadow; pin mark; group frames keep room for port labels; ✕ on unused group ports; minimap move and resize; minimap, Q13 settled; double-click expands a node, Q43 settled; node dims behind its port fan; pill port labels; reference nodes; values centred in their rows; selected nodes expand; port fan; wire arrows; gesture overlays; closing in place; drop feedback; looks for the domain types; groups; targets; channel mapping; orientation, compact nodes, free port sides). Part of the node graph specification. It says how
every node graph is drawn: the panel, levels and pages, nodes, ports,
wires, stubs and their states. What gestures do comes in the interaction
page. The words come from `02-glossary-data-model.md`; rules continue its
numbering, **NG-70 to NG-139**.

Built from what the shared canvas (`crates/operandi-app/src/node_canvas/`)
and the two existing editors already draw (see `01-inventory.md`), plus
the decisions on page 02. Written without Jason's private specs (SC, NE);
where they disagree, the specs win until we've talked. Exact colours and
sizes are *provisional* and belong to the theme, not to this page.

---

## 1. One canvas for every level

- **NG-70** Every level is drawn by **the same canvas**, with the same
  look, sizes, states and navigation. A domain supplies what to draw
  (nodes, ports, wires, stubs, states); it never draws its own boxes or
  wires. *(This is One Schematic's shared canvas; the rig Schematic still
  has its own drawing until step 4.)*
- **NG-71** **Data flows downstream**, in the user's orientation (NG-44):
  left to right when **horizontal**, top to bottom when **vertical**.
  Inputs sit on a node's **upstream** edges (left or top), outputs on its
  **downstream** edges (right or bottom); automatic layout puts sources
  upstream and results downstream (the rig's layered layout and the
  material board both do this horizontally today). Every rule below says
  "upstream" and "downstream" so it holds in both orientations.
- **NG-72** The canvas background uses the theme's darkest panel colour
  (`extreme_bg_color` today). *Provisional:* a faint dot grid at the
  layout's snap spacing, shown from zoom 0.5 up, so moved nodes line up.
- **NG-73** **Zoom** runs from 0.1 to 3 and zooms about the pointer;
  **Fit** frames all nodes of the page (or the selected ones) with a margin
  and never zooms in past 1.5. *(Both match today's code.)*
- **NG-74** **Level of detail** follows zoom, the same on every level:

  | Zoom | Shown |
  |---|---|
  | ≥ 0.6 | Everything, including inline own-value cells (NG-95) |
  | 0.45 – 0.6 | Port labels and the detail line, no value cells |
  | 0.25 – 0.45 | Header and port dots only, no port labels |
  | < 0.25 | Header only (title, state marks); wires end at the node's edge |

  *(Today: labels hide below 0.45 on the rig, value cells need 0.6 on the
  board; the two lower steps are new.)*

### 1.1 Orientation, node display and port sides

- **NG-75** **Two node displays** (Sylvain, 2026-12-12). The page sets
  the default, and each node can be switched on its own (NG-76a, Q43):
  - **expanded**: header plus one labelled row per port, with inline
    values and the composed switch on the node (NG-90..95, NG-120);
  - **compact**: a header with the node's name and **bare dots** on its
    edges. Port names, own values, the composed switch and the mapping
    (NG-17) live in the node's **properties** (NG-221a), one row per port.
    Compact is the **collapsed** form: there's no separate header-only
    flag (Sylvain, 2026-12-13, Q11).

  Vertical orientation defaults to compact; horizontal to expanded.
- **NG-76** **Expanded nodes have fixed sides**: inputs on the upstream
  edge, outputs on the downstream edge (left/right when horizontal,
  top/bottom when vertical), because their labelled rows need the width.
- **NG-76a** **Double-click expands a node** (Sylvain, 2026-12-13). On a
  compact page, **double-clicking a node** draws it **expanded** (NG-75):
  one labelled row per port with its value. **Double-clicking it again**
  shrinks it back. Selecting never expands or shrinks a node, so a box
  selection in a dense area never makes nodes overlap. **Only one node
  is expanded at a time** (Sylvain, 2026-12-13): expanding a node
  shrinks the one that was expanded, and the status bar says so. Which
  node is expanded is saved with the page's layout (NG-40); like the
  other display switches it isn't an undo step. A node grows **in every
  direction from its centre** and shrinks back around the same centre,
  so it stays where the eye is. While expanded it has fixed sides
  (NG-76); the centre used to choose free sides (NG-77) stays the
  compact node's centre, so its wires don't flip. On an expanded page
  every node is already expanded and double-click does nothing (the
  status bar says so). Double-click on a node's go-in mark (NG-81) still
  goes into its level (NG-153).
  A node expanded this way is drawn **on top of every other node**, with
  its own dots and labels, and a **deep drop shadow**, so it reads
  clearly where it overlaps its neighbours (Sylvain, 2026-12-13). Other
  nodes' dots and wires pass under it. On an expanded page nodes are
  drawn as usual.
- **NG-77** **Compact nodes have free sides** (Sylvain, 2026-12-12): a
  port's identity is fixed by the port map, but **where its dot is drawn
  is chosen wire by wire** from where the other node sits, so horizontal
  and vertical arrangements can mix in one graph:
  - an **input** arrives on the **left or top** edge, an **output**
    leaves from the **right or bottom** edge, so the flow never reads
    backwards (Sylvain, 2026-12-13, Q45; an awkward route is fixed with wire
    elbows, NG-135c);
  - for each wire, the side faces the other node: if it's more to the
    side than above or below, the left/right edge, otherwise top/bottom;
  - a port gets **one dot per side it has wires on** (an output feeding a
    node to its right and one below has two dots, one on each edge), and
    never more; an unwired port has no dot on the canvas;
  - a port can be **pinned** to one side on one node (Sylvain, 2026-12-13,
    Q44): right-click its dot → *Pin to side*, among the sides the flow
    allows (upstream edges for an input, downstream for an output).
    It's saved with the page layout, is one undo step and never changes
    a result (`graph.pinSide`). *Unpin* returns it to the automatic
    side.
- **NG-78** **Several ports on a compact node** stay readable:
  1. on any edge, dots are ordered by **where their wires go** (the other
     ends' places along that edge), so wires leaving one edge don't cross;
     ties and ports without a wire follow the **port map's order**
     (Sylvain's QA, 2026-12-16; this replaces "always the port map's
     order");
  2. each dot keeps its **type's colour and shape** (NG-110);
  3. a port's **name** shows when hovering its dot (and in its tooltip,
     NG-136), and as a small label beside the dot from the "everything"
     zoom step up (NG-74);
  4. **the port fan** (Sylvain, 2026-12-13): hovering a compact node
     shows **all** its ports, wired or not, as hollow dots just outside
     its edges, each with its name: inputs on the upstream side, outputs
     on the downstream side. The fan stays up while the pointer is
     within about 56 canvas units of the node (*provisional*), so the
     pointer can leave the node to reach a dot; its dots start and end
     wires (NG-180a). While a wire is dragged, every other compact node
     shows its fan with only the ports that can take the wire (NG-113).
     While the fan is up on hover, the **node box and its own dots dim**
     (about half their brightness, a short fade) so the fan stands out;
     the fan's dots and labels stay at full brightness. A selected or
     expanded node doesn't dim, and nothing dims while a wire is dragged.
- **NG-79** **No jitter.** Near the diagonal, a margin of about 10°
  (*provisional*) keeps a dot on the side it's on, and the orientation's
  side wins inside that margin. Dots change side only when a dragged node
  is **released**, never during the drag.

## 2. Panel, levels and pages

- **NG-80** The panel's top bar holds, from left to right:
  1. a **breadcrumb** of the levels you went through
     (`Scene › Wood Material › Noise Graph`); each part is a button that
     goes back to that level;
  2. the **page picker** of the current level (when it has more than one
     page), with New Page…; it now lives in the tab strip (NG-450);
  3. the level's own **toolbar** buttons (Add ▾, Arrange, Fit…), supplied
     by its domain, using the same icon-button look as the rest of the app.
     *Changed (Sylvain, 2026-12-19): one general toolbar serves every
     domain (NG-452); a domain only adds its own buttons at its end.*
- **NG-81** A node that **opens another level** (NG-50) shows a small
  "go in" mark in its header corner. The breadcrumb always shows where you
  are, even on the top level (`Scene`).
- **NG-82** Each level and page keeps **its own view** (pan, zoom) for the
  session (NG-43). Going back up restores the view you left.
- **NG-83** A level that's **read only** (an imported graph, "As
  rendered") says so in the top bar ("Read only") and draws every node and
  wire as locked (NG-105).
- **NG-450** **Tabs: one per open page or graph** (Sylvain, 2026-12-19).
  Above the canvas, a strip of tabs, one per page or graph you opened:
  each rig page (Workspace, your own pages) and each Mesh Stack you open
  (Cube Stack, Sphere Stack…), so several can sit side by side. A tab
  names its domain. Rig page tabs stay; any other tab closes with ×,
  which only closes the view, never the graph. A ▾ at the end of the
  strip lists every page and graph that can be opened (the page picker,
  with New Page…). **Going into a group stays in the same tab** (NG-153),
  with the breadcrumb to come back out; a group never opens a tab.
- **NG-451** **One tab follows the selection** (Sylvain, 2026-12-19). With
  **Follow selection** on (📌 in the toolbar), one stack tab, marked 📌,
  always shows the stack of the selected mesh, and comes to the front
  when the selection changes to a mesh with a stack; selecting anything
  else leaves the graph where it is. **⇱** on that tab keeps the stack it
  shows in a tab of its own, and double-clicking a mesh node or a linked
  mesh (page 05, NG-281) also opens a tab of its own; the 📌 tab goes on
  following. Turning Follow selection off removes the following tab.
  `graph.followSelection` already runs it.
- **NG-452** **One toolbar for every domain** (Sylvain, 2026-12-19). One
  toolbar above the tabs holds every display control of the workspace,
  the same on every tab and domain, as switch bars and icon buttons;
  pages have no toolbar of their own. From left to right: Undo, Redo;
  **Flow** (→, ↓, or the domain default) and the domain default itself
  (NG-156); **Nodes** Compact / Expanded (NG-157); **Sides** Free / Fixed
  (NG-77); **Dots** by type or by direction; **Select** Box / Lasso
  (NG-162); Show values (NG-137), nodegraph port links, minimap
  (NG-135a); Arrange, the safe zone (NG-212f) and Pin (NG-212e); Fit All,
  Fit Selected and the zoom readout (NG-151, NG-152); Follow selection
  (NG-451). It always shows the active tab's settings. Flow and Nodes
  belong to each graph (saved with it, one undo step); Show values is
  per page; the rest are user preferences. Icons come from the icon
  studio (UIC rules); the mockup uses labelled placeholders.
- **NG-452a** **A narrow toolbar folds into ⋯** (Sylvain, 2026-12-19). The
  toolbar stays on one line. When the panel is too narrow, whole groups
  move into a ⋯ button at its end, least used first: Sides, Dots,
  Select, Arrange and safe zone, the view toggles and framing, Nodes,
  Flow. Undo, Redo and Follow selection never fold.
- **NG-453** **One kind of panel, several windows** (Sylvain, 2026-12-19).
  Every domain lives in the one node graph panel (today's Schematic),
  with its tabs, toolbar and Follow selection; there is no separate
  stack graph panel. More than one can be open (`graph.newWindow`), each
  docked where the user likes, for example one beside the Mesh Stack list
  following the selection. Each window has its own tabs and view.
- **NG-83a** **Layout on a read-only level** (Sylvain, 2026-12-13, Q18). The data
  can't be edited, but the user may still move nodes, open or close
  groups and composed ports, and pin or arrange, to read the graph
  better. Those layout changes are kept in the **user's own
  preferences** for that level, never written into the read-only file
  or scene, and come back the next time the user opens it.

## 3. Nodes

- **NG-90** A node is a rounded box with a **header** and a **body**:
  - the header holds the **label**, and under it the optional **detail**
    line (smaller, monospace, cut with "…" when too long); a node that
    opens a level adds its mark (NG-81); state marks (NG-100) sit at the
    header's right;
  - in an **expanded** node (NG-75) the body holds **one row per port**:
    inputs aligned to the upstream edge, outputs to the downstream edge.
    A channel is never both on one node (NG-17b), so each row has one
    dot.
- **NG-91** All **expanded** nodes share one **width**, wide enough for a
  label and a value cell; a node grows taller, never wider, as it gains
  rows (in vertical orientation, it's their height that's shared). A
  compact node's side across the flow depends only on how many ports its
  busier edge shows, never below the design minimum (Sylvain,
  2026-12-17): flowing right, every compact node is as wide as its name
  (within a minimum and maximum) and as tall as its ports need; flowing
  down, every compact node has the same height and is as wide as its
  ports need, a longer name being cut with "…".
  *Provisional:* 180 canvas units (today 170 on the rig, 190 on the board),
  header 22 (+14 with a detail line), rows 18.
- **NG-92** **Header tint by family.** The header carries a thin strip in
  the colour of the node's family, so kinds read at a glance without
  replacing state colours. The families are a **short fixed list** set by
  Operandi, each with a theme colour; a kit's nodes **pick one of them**
  and can't add a family or a colour (Sylvain, 2026-12-13, Q8). The list
  itself is still *provisional*: Item, Constraint, Link/Modifier,
  Texture, Math, Input, Material layer, Output, Kit. The body fill is the
  same for every family.
- **NG-93** **Stored and reference nodes** (NG-12) look alike except for one
  cue: reference nodes have a plain (untinted) header strip and show what
  they point at in their tooltip ("Layer 'Base Coat' of Wood Material").
  A **broken** reference (its target was deleted elsewhere) shows its
  header struck through and a warning in the tooltip. A **pinned** node
  (NG-212e) shows a small pin before its name, in the accent colour.
- **NG-94** Port **labels** use the port's label (NG-20); a component row
  shows only the component (`x`, `r`, `translation`).
  Labels drawn **outside** a node (the port fan on a compact node, NG-78,
  and a closed group's ports) sit in a **rounded pill with a thin
  border** (theme tokens for fill and border), so they read over wires
  and the grid. Sylvain, 2026-12-13.
- **NG-95** **A channel row is a Properties row** (Sylvain, 2026-12-13;
  replaces the earlier centred value cell). In an expanded node, every
  channel port is drawn **from the channel's own definition, exactly as
  the Properties panel draws it**, with the same widget code, not a copy:
  - its **label** (Title Case, "Position X", "Focal Length"),
    right-aligned in a label column (UIC-111, UIC-319);
  - the **channel status light** between label and field (UIC-112):
    default, constant, animated, key, driven, driver, mixed;
  - the **field** for its type (UIC-113): a number with its **unit** and
    precision ("0.80 m", "45.0 °") and the mini-slider arrows (UIC-53);
    a colour field (UIC-58); a checkbox row (UIC-115); a dropdown for a
    choice (UIC-88); a text field;
  - **vector channels** as one row per component (UIC-114), the port's
    dot on the first row; the composed switch (NG-120) still applies;
  - the channel's **limits, steps, detents and presets** (UIC-54, UIC-55);
  - **connected channels can't be edited in the node** (Sylvain,
    2026-12-13): a channel port with a wire, input or output, shows its
    value but **no mini-slider arrows**, and a click doesn't type. A
    driven input's field is also dimmed and its tooltip names the driver;
    a connected output's tooltip says to disconnect it to edit it here.
    The edit controls come back as soon as the wire goes. *(This departs
    from UIC-53, where a greyed field keeps greyed arrows: to raise with
    Jason.)* A node's computed output that isn't a channel (a Math
    result) is a read-only value with no light and no arrows.

  So a channel looks and behaves the same in a node, in Properties and
  in the Channels list, and a change to its definition (a new unit, a
  new limit) shows everywhere at once. Rows are about 24 units tall;
  an expanded node is wide enough for the label column and the field.
  Ports that aren't channels (domain ports, NG-15) keep a plain labelled
  row.

### 3.1 Node states

- **NG-100** Node states and how they show. A node can have several at
  once; the marks stack in the header's right corner.

  | State | Look | Today |
  |---|---|---|
  | Selected | Accent outline, 2 px (UIC-01) | Same on both |
  | Lit (its item is selected in the 3D view) | Accent outline, 1 px | Rig only |
  | Locked | Padlock mark; the node can't be deleted or rewired, but can be moved | Board (mixing nodes) |
  | Broken | Body tinted with the error colour, warning mark; tooltip gives the reason | Rig (loops), board (unsupported, error header) |
  | Dimmed | Whole node at reduced opacity: nothing it outputs is used | Board (unwired free nodes) |
  | Disabled (domain switch off) | Faded header, "off" mark | Not shown today |
  | Hovered | Outline brightens | Partly |

- **NG-101** Accent (orange) means **selection only**. No node family,
  port type or state other than selection and hover uses the accent colour
  (UIC-01).

## 4. Ports

- **NG-110** **A port's dot shows its type** by colour *and* shape, so the
  type reads without relying on colour alone. The colours are
  **Operandi's own**, written fresh from theme tokens, not borrowed from
  another node editor (Sylvain, 2026-12-13, Q9); the values below are still
  placeholders:

  | Type | Shape | Colour (*provisional*, from the theme) |
  |---|---|---|
  | `number` | circle | grey |
  | `integer` | circle | teal |
  | `boolean` | circle | red-pink |
  | `vector3` | square | violet |
  | `color3` | square | yellow |
  | `matrix` | square with a cross | blue |
  | `text` | circle | white-grey |
  | `shader` | diamond | green |
  | `mesh` | hexagon | light blue |
  | `selection` | triangle | brown (never the accent, NG-101) |
  | `falloff` | wedge (a triangle lying on its side) | lavender |
  | `curve` | rounded bar | mint |
  | `tool` | hexagon with a dot | sand |

  Circles are single values, squares composed types (NG-27), the diamond
  surfaces, and the other shapes the domain types of NG-21a. A wire that
  carries a whole mesh (`mesh`) is drawn **thicker** than value wires, so
  the main flow of a stack stands out. A type added by a domain or kit
  (NG-21b) brings its own shape and colour token. A component row uses its component's type (`pos.x` is a grey
  circle).
- **NG-110a** **Array inputs** (Sylvain, 2026-12-13, NG-31a) are drawn as
  a **pill** instead of a dot: as wide as a normal dot, and as long as it
  needs for its wires, one slot per wire plus one empty slot at the end.
  The pill runs **across the flow** (vertical when the graph is
  horizontal, horizontal when it's vertical, NG-71), so its wires fan in
  side by side without crossing. It keeps the type's colour (NG-110),
  with a thin line between slots.
  - The pill **grows** by one slot as each wire is added and shrinks when
    one is removed; the node grows with it, so slots never overlap the
    next row.
  - Dropping a wire on a slot **inserts** it there; dropping on the empty
    end slot appends it. Dragging a wire's end along the pill
    **reorders** it.
  - Hovering a slot shows its place and source ("[2] ← Camera 1 ·
    pos.x"). An empty array shows a pill of one empty slot.
- **NG-111** A **connected** port has a filled dot; an **unconnected**
  port a hollow ring of the same colour and shape. A connected **input**
  is drawn **taken** (Sylvain, 2026-12-17): filled in the text colour
  inside an outline of its type's colour, since it can take no other
  wire (NG-182). An input that's driven
  part by part (NG-29a) shown composed has a **half-filled** dot.
- **NG-112** A port that **leads to a stub** (NG-52) gets an extra outer
  ring. *(SC-14 does this on the rig today.)*
- **NG-113** While a wire is being dragged, ports it **can't connect to**
  (wrong direction, wrong type by NG-22, would make a loop, locked) fade
  out, and ports it can connect to stay full. This is the main way type
  rules show before a drop.

- **NG-114** **Channel ports and domain ports look the same** (NG-15):
  same dots, rows and wires. The tooltip (NG-136) says what a port is
  bound to ("Sphere · pos.X", or "mesh from the step below").
- **NG-115** A node whose target has channels it doesn't map (NG-17)
  has an **IN** and an **OUT** "+" button; clicking one opens the
  channel picker (NG-176) for that side. Like the rig's `+` port today,
  it's a UI affordance, not a port (NG-26). On a compact node and on an
  expanded one alike, the buttons appear only while the pointer is over
  the node, under it (an expanded node's always under it; a compact
  node's on its right when the flow runs downward), beside the port fan
  (NG-78); while a wire is dragged they show on every node that can
  take it, as the **add connector** (NG-178): let go on one and the
  picker opens to choose the channel the wire ends on (Sylvain,
  2026-12-16). Its header shows the target's name, and the
  kind in its detail line when the two differ ("Left Hand · Position
  constraint").

### 4.1 The composed / decomposed switch

- **NG-120** Every composed port's row (NG-27) has a small **disclosure
  arrow** before its label: ▸ when composed, ▾ when decomposed. Clicking
  it is the switch of NG-28.
- **NG-121** **Decomposed**, the port's row stays as a header row and its
  components are listed under it, indented, each with its own dot on the
  same side. Components that are composed have their own arrow, so a
  `matrix` can open to `translation / rotation / scale` and `translation`
  further to `x / y / z`.
- **NG-122** **Composed with component wires** (NG-29b): those wires all
  end on the composed port's dot, which is half-filled (NG-111), and a
  small badge beside the dot names the driven parts (`x z`). Hovering the
  badge lists each part and its driver.
- **NG-123** **Decomposed with a whole wire** (NG-29b): the wire ends on
  the header row's dot; the component rows show their values faded and no
  dots of their own are filled, so it's clear the whole value drives them.
- **NG-124** Switching between composed and decomposed **animates the
  rows** open or closed (short, under 150 ms) and keeps the node's top-left
  corner in place, so nothing jumps under the pointer. (A node expanded by
  double-click is different: it grows from its centre, NG-76a.)

### 4.2 Groups

- **NG-125** **Closed**, a group is drawn as **one node**: a header with
  its name and a group mark (two stacked boxes), its input ports
  upstream and output ports downstream, like any node (compact or
  expanded, NG-75), with a body slightly
  darker than a node's so it reads as "holds more". The go-in mark (NG-81)
  sits on its header.
- **NG-126** **Inside**, the group's ports are drawn as two **port bars**
  at the edges of the canvas: the inputs along the upstream edge (left, or
  top when vertical; each a dot you wire **from**), the outputs along the
  downstream edge (right, or bottom; each a dot you wire **into**). The bars stay at the edges while panning, so they're always
  in reach. The breadcrumb (NG-80) shows the group's name.
- **NG-127** **Open in place** (*provisional*): a group can also be shown
  open on its parent's page, as a rounded frame around its members, with
  its ports on the frame's edges. Wires crossing the frame visibly pass
  through a port dot.
  **Room for the ports** (Sylvain, 2026-12-13): on the sides that carry
  ports (upstream and downstream), the frame keeps a margin wide enough
  for the longest port label, the ✕ of an unused port (NG-128a) and the
  "+ input" / "+ output" slots, so members never sit under them. The
  margin is reserved even when no ✕ or slot is showing, so the frame
  doesn't jump. The other two sides keep a small fixed margin. Arrange
  uses the same margins (NG-212c).
- **NG-127a** **Closing and opening in place.** An open frame's title
  tab carries a ▾ mark: clicking it closes the group into one node
  (NG-125) at the frame's top-left corner; the closed node's ▸ mark, or a
  double-click, opens it again. Wires inside a closed group are hidden,
  not removed. This is page layout (NG-40), not a scene change.
- **NG-127b** **Drop feedback while moving nodes in or out** (NG-218).
  While a member is dragged with the take-out modifier, or an outside
  node with the add modifier, every open frame **stays where it was**
  instead of following its members, so the node can be pulled past the
  edge. The frame the node would **enter** gets a solid accent border and
  "drop to move in" on its tab; the frame it would **leave** gets a
  dashed warning border and "drop to move out". Without a modifier
  nothing is highlighted, and dragging a member just makes its frame
  grow to keep it inside.
- **NG-128** A group port shows its type like any port (NG-110). An
  unwired group input with an own value (NG-56) shows it in a value cell
  (NG-95), or "mixed".
- **NG-127c** **Nodegraph port instances** (Sylvain, 2026-12-13, NG-64).
  An instance is drawn as a **normal port dot** in its type's colour and
  shape (NG-110), surrounded by a second **dashed ring**, with the port's
  **name** beside it on the side away from its wires. A receiving
  instance has its dot on the upstream side of the name, a giving
  instance on the downstream side. A **global** port's ring is drawn
  slightly wider than a local one's and its tooltip says "global". An
  **unbound** instance (NG-69) has a hollow dot and its name in the dim
  text colour. Hovering an instance **lights every instance** of the
  same port and its source. Tooltip: name, type, scope, source
  ("← Add · out"), and the number of inputs fed. The name is always shown in
  full: the instance is as wide as its name, and the name is never cut
  off by the instance's outline.
- **NG-127d** **Port links** (Sylvain, 2026-12-13). A nodegraph port's
  receiving instance is joined to each of its giving instances by a
  **thick, dark, dashed link** drawn **behind** wires and nodes, from
  the end of the receiving instance's name to the start of the giving
  instance's name. It only shows which instances belong together: it
  is not a wire, can't be selected or cut, and changes nothing.
  Instances hidden inside a closed group get no link. A **Port links**
  toggle in the toolbar shows or hides them for the whole canvas
  (`graph.portLinks`, a view setting: never saved in the scene, never an
  undo step); shown by default.
- **NG-127e** **Port banks** (Sylvain, 2026-12-16; replaces the label
  margin and the "+ input" / "+ output" slots of NG-127). On each side of
  an open frame that has ports, a **darker column** (a row when the flow
  runs downward) holds the ports, centred along it. Each port's name sits
  in the bank with a dot on each side of it: the outer dot on the frame's
  edge takes the wires outside, the inner dot on the bank's inner edge
  takes the members' wires; no wire is drawn across the bank, under the
  name. A port nothing uses has a faded name. A port's name is the one
  the user gave it (double-click the name in its bank to edit it in
  place, in the name's own place and size; Enter or a click elsewhere
  keeps it, Esc cancels; emptied, it goes back to the default); by default the name of the
  node it's wired to inside the group, or with only an outside node
  wired, that node's, or `none` with nothing wired (two ports on one
  side that would share a node's name also show their channel). The
  bank is as deep as the longest name plus room for its two dots, and
  members never sit in it; between a bank and the members there is at
  least twice a wire's least reach out of a port, so a wire from the bank
  to a member bends once instead of folding into a Z. A side with no
  ports still has its bank, at least 20 points deep. A wire let go on a
  bank's background makes a port there and wires it: an outside output
  or a member's input on the input bank, a member's output or an outside
  input on the output bank (a wire on the wrong bank is refused, naming
  the bank to use). A port may be wired outside only, inside only, or
  both; the rig has a wire only when both sides are there, and the wires
  of a one-sided port are drawn from its record. Cutting a stretch beside
  a port takes away only that side; the port stays, with the other side,
  until the user removes it. An open group has no IN / OUT buttons; a
  closed group shows **IN** (left) and **OUT** (right) "+" buttons under
  it while the pointer is over it, which take wires like the banks
  (NG-178a), and a click on one makes a port on that side with nothing
  wired (`none`, until it's wired).
- **NG-128a** **Removing an unused port** (Sylvain, 2026-12-13). On an
  open group, a port that **nothing inside uses any more** (an input that
  feeds no member, an output that no member feeds) shows a small round
  **✕** next to its label. Clicking it removes the port, and any wire
  still reaching it from outside, as one undo step
  (`graph.groupPortRemove`, NG-217). A group input that still feeds a
  member but has nothing upstream keeps its own value (NG-56) and gets
  no ✕. The ✕ is hidden while a wire is being dragged.
- **NG-128b** **Removing an unused mapped port** (Sylvain, 2026-12-13,
  Q40): the same as NG-128a, on nodes. A port the user mapped (NG-17)
  that **has no wire** shows a small round **✕** next to its label when
  the node is hovered or expanded; clicking it unmaps the channel
  (`graph.map … as:none`), one undo step. Fixed ports a node kind
  declares (NG-17) never get one. The ✕ is hidden while a wire is being
  dragged.
- **NG-129** While a wire is dragged, ends **out of scope** (NG-55) fade
  like incompatible ports (NG-113), and the reason names the group to go
  through.

## 5. Wires

- **NG-130** A wire is a curve that leaves and arrives **straight out of
  the edges its dots are on**: horizontal tangents on left/right edges,
  vertical on top/bottom (at least 40 canvas units long), so a wire can
  leave sideways and arrive from the top (NG-77). *(SC-33: horizontal in
  both editors today.)* Wires are drawn under nodes.
- **NG-130a** **Direction arrow** (Sylvain, 2026-12-13): every wire
  carries a small arrowhead at its **middle**, pointing from the output
  to the input, in the wire's colour, so the direction reads even where
  free sides (NG-77) make a wire run upward or backward on screen. The
  wire being dragged has one too.
- **NG-454** **A link lights up under the pointer** (Sylvain, 2026-12-19).
  A wire within a few pixels of the pointer is drawn lighter and thicker
  until the pointer leaves it, so it's clear which one a click or
  right-click will reach. A **selected** wire (NG-160) is drawn in the
  accent colour with a soft halo, and stays so until something else is
  clicked or the graph changes.
- **NG-131** A wire is drawn in the **colour of its source port's type**,
  at a softer strength than the dot, so a graph reads by type at a glance.
  *(New: today the rig draws wires in the text colour and the board in
  orange/grey.)*
- **NG-132** Wire states:

  | State | Look |
  |---|---|
  | Selected | Accent colour, 1 px thicker (NG-101) |
  | Hovered | Brighter, slightly thicker; tooltip `from node.port → to node.port (type)` |
  | Locked | Dashed, in the type colour (NG-105); on the rig, a wire a piece makes itself (a constraint's wire to its target, Q5) |
  | Part of a loop that came with a file (NG-32) | Error colour, dashed |
  | Being dragged | Follows the pointer from its fixed end, in the type colour |
  | Refused drop | Turns the error colour while over the bad target, and the reason shows next to the pointer and in the status bar (NG-34) |

- **NG-133** A wire whose two ends are on **component** dots attaches to
  those dots; one whose source is a composed port shown composed attaches
  to that port's dot, whatever happens on the other end.
- **NG-134** **Stubs** (NG-52): a short wire, about 40 canvas units, from
  the port toward where the other node would be, ending in a small ring
  with the other node's label beside it (cut with "…"). Its tooltip gives
  the full `node.port` and the page it's on, if any.

- **NG-135** **Gesture overlays** (interaction page): a **box**
  selection is a dashed accent rectangle with a faint fill; a **lasso**
  is the same along the pointer's path, closed back to its start; a
  **cut line** (NG-184a) is a straight dashed line in the error colour.
  Overlays sit above wires and nodes and vanish on release.

### 5.1 Locked things

- **NG-105** **Locked** nodes and wires (made by the domain, or on a read
  only level) are drawn as normal but with the padlock mark (nodes) or
  dashed (wires). They can be selected and hovered for information; edits
  on them are refused with a reason (interaction page).

- **NG-135a** **Minimap** (Sylvain, 2026-12-13, Q13). A small map in a
  corner of the canvas (bottom right by default) shows the whole page
  scaled to fit: nodes as small blocks (selected ones in the accent
  colour), open groups as dashed outlines, closed groups as filled
  blocks, and the **visible area** as an accent rectangle. It always fits
  both the page and the visible area, so it zooms out when the view moves
  away from the nodes. It's drawn over the graph with a translucent fill
  and a thin border. A **Minimap** toggle in the level's toolbar shows
  or hides it, and a small ✕ in its corner hides it; this is a view
  setting, never saved in the scene and never an undo step. The user
  **moves** it by dragging its title strip and **resizes** it from its
  bottom-right corner; it stays inside the canvas, and its place and
  size are kept as a user preference. Gestures are on the interaction
  page (NG-152a).

- **NG-135b** **Notes** (Sylvain, 2026-12-13, Q12). A note is a block of free
  text placed on the canvas to explain part of a graph. It's
  **layout only** (saved with the page, never changes a result), drawn
  under nodes and wires in a muted fill, resizable, with the text
  wrapping inside. It can be selected, moved, copied and deleted like a
  node, and Arrange leaves it where it is. Backdrop frames are **not**
  part of the canvas: groups (NG-53) cover sets of nodes.
- **NG-135c** **Wire elbows** (Sylvain, 2026-12-13, Q12). A wire can carry
  **elbows**: points it passes through, so it can be routed around
  nodes. The wire stays one connection from its output to its input;
  elbows are **layout only**, saved with the page. Between elbows the
  wire is drawn as smooth curves along the flow. An elbow shows as a
  small dot on the wire when the wire is hovered or selected. When both
  ends of a wire move together (a dragged selection, Shift+drag), its
  elbows move with them. Arrange (NG-212) clears the elbows of the wires
  it re-lays and gives any wire that would still pass over a node two
  elbows on a free lane, just past its start and just before its end.

## 6. Hover and information

- **NG-136** Every node, port, wire and stub has a **tooltip** (UIC-04):
  - node: label, kind, family, and for reference nodes what they point at;
    broken nodes add the reason;
  - port: name, type, own value, and its driver or what it drives;
  - wire: `from node.port → to node.port`, type;
  - stub: the other end and its page.
- **NG-137** **Live values** (Sylvain, 2026-12-13, Q10). Hovering a port's dot
  or a wire shows its **live value** (the value at the current frame,
  for rig levels) in the tooltip. A per-page **Show values** toggle in
  the toolbar writes the value as a small label beside **every
  connected port** of compact nodes (expanded nodes always show values
  in their rows). The toggle is saved with the page layout
  (`graph.showValues`). *Provisional (2026-12-17, node graph 1.8):* it
  is one undo step, like pins and opening a group, so undo, save and
  reopen agree. A piece's port shows the item channel at the far end of
  its wire. Not on material levels, whose outputs
  are shaders and textures.

## 7. Theme and accessibility

- **NG-138** Every colour on the canvas comes from **theme tokens** and
  works in the light and dark themes. The type colours of NG-110 are one
  token set; changing it changes ports and wires together.
- **NG-139** Nothing is told by **colour alone**: types also have shapes
  (NG-110), states have marks (NG-100), locked wires are dashed, refusals
  have text.

---

## 8. How today's code lines up

| Rule | Rig Schematic | Material board / graph | Gap |
|---|---|---|---|
| NG-70 one canvas | Own drawing in `schematic_ui.rs` | Shared `node_canvas` | One Schematic step 4 |
| NG-74 level of detail | Labels hide < 0.45 | Value cells ≥ 0.6 | Two lower steps new |
| NG-80 breadcrumb | Page picker only | Group / graph switch | One Schematic step 5 |
| NG-91 one width | 170 | 190 (board), 160 (graph) | Pick one |
| NG-92 family tint | Item vs piece fill | Role tint (free orange, mix/layer grey) | Free nodes use the accent colour (breaks NG-101) |
| NG-95 inline values | None | Yes | Rig needs typed values first (NG-21) |
| NG-100 states | Selected, lit, broken | Selected, locked, broken, dimmed | Disabled not shown |
| NG-110 port colour + shape | One orange dot | One port colour | New |
| NG-111 filled / hollow | No | Faded untargeted inputs | New |
| NG-113 fade incompatible ports while dragging | No | Red wire on mismatch only | New |
| NG-120 composed switch | No (always split) | No (always whole) | New |
| NG-131 wire colour by type | Text colour | Orange / grey | New |
| NG-130a direction arrow | No | No | New |
| NG-76a double-click expands a node | No | No | New |
| NG-135a minimap | No | No | New |
| NG-78 port fan on hover | No | No | New |
| NG-134 stubs | Yes (ring) | Yes (hidden boxes) | Labels on stubs new |

---

## 9. Open questions

Decided (Sylvain, 2026-12-13): Q8 fixed family list, Q9 Operandi's own type colours, Q10 hover plus a Show values toggle, Q11 compact is the collapsed form, Q12 notes and wire elbows (no backdrops), Q44 pinned sides, Q45 no backwards wires. None left open on this page.
