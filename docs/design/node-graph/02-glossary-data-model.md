# Node graphs: glossary and data model

**Draft 19, 2026-12-13** (group A decided by Jason: Q6, Q7; Q32 to Q35 settled; assemblies proposed; Q42, Q44, Q45 settled; nodegraph ports, NG-64..69; Q38 settled: several nodes for one target; Q39, Q40 settled; mapping works like group ports; Q1d, Q1e, Q2, Q3, Q5 settled: curve type, one mesh per wire, free: keys, array inputs, locked rig wires; Q1, Q1b, Q1c settled: Euler rotation, T/R/S matrix split, colours and UVs are vectors; Q43 settled; reference nodes: deleting one never deletes its target; moving nodes in and out of groups; every port typed; composed / decomposed ports; domain types for meshes and tools; groups; nodes as views of targets; the user-built channel mapping; orientation-free layout). Part of the node graph specification. It defines
the words and the structure every Operandi node graph shares (rig
Schematic, material board, imported material graphs, and future levels
such as procedural modelling). UI and interaction come in later pages.

Built from what the code already does (see `01-inventory.md`). Written
without Jason's private specs (RG, SC, NE, NM); where this page and those
specs disagree, the specs win until we've talked. Rules are numbered
**NG-nn** (the prefix is unused in the repo). *Provisional* marks a call
made here that still needs agreement; **Open** items are listed at the end.

---

## 1. Glossary

| Term | Meaning | Rig Schematic today | Material board today |
|---|---|---|---|
| **Domain** | A kind of data that can be shown as a graph, and the code that owns it. | Rigging (`rigging/`) | Materials (`nodes/`, Shader Tree) |
| **Backing data** | The scene data a graph is drawn from. The only source of truth. | Rig pieces in `scene.animation.rig` | Shader Tree layers + `GroupNodes` |
| **Graph** | The nodes and wires of one domain instance, rebuilt from its backing data. Never stored. | `rig_schematic::build` → `Schematic` | `node_view_board` → board |
| **Level** | One graph you can open in the Schematic panel. Levels nest: going *into* a node can open another level. | Scene level (planned, One Schematic step 4) | Material level (one Material Group); Graph level (one imported graph) |
| **Page** | A saved, named subset of a level's nodes with their places. A level has one or more pages. | Workspaces, plus "Workspace" and "Unplaced" | One implicit page per group |
| **Node** | A box on the canvas standing for one thing in the backing data. | An item, a rig piece, a kit driver | A layer, a mixing node, the Output, a free node |
| **Target** | The one thing a node stands for and works on: an item, or another record the domain can name, that has channels. | An item; a rig piece | A Shader Tree layer; a free node |
| **Channel** | A named, typed value on a target, read and written as `target.channel` (`item:3.pos.X`). | Item and piece channels | Layer channels; a free node's inputs |
| **Port map** | A node's list of ports and what each is bound to: a channel of its target (mapped by the user as an input or an output), or something the domain provides. | `schematicChannels` picks an item's channel ports | Fixed by the layer role or node definition |
| **Channel port** | A port bound to one channel of the node's target. Generic: the graph handles it the same way in every domain. | Item channel ports | Layer value ports |
| **Domain port** | A port bound to something that isn't a channel (a mesh flowing through a stack, a shader, a tool recipe). The domain stores and evaluates it. | (none) | Shader outputs |
| **Node kind** | What a node is, which decides its ports and what it does. | `position`, `link`, `mod.math`… | MaterialX node definitions (`ND_*`), layer roles |
| **Stored node** | A node that exists as its own record in the backing data and can be added or deleted as a node. | Rig pieces | Free nodes |
| **Reference node** | A node whose target exists on its own (an item, a layer). The node is not the target: it's a graph record holding the reference and its port map. Deleting it removes the node and breaks that reference; the target stays (NG-12). | Item nodes |
| **Locked node** | A node that belongs to the level itself (a material's Output, a stack's Base Mesh and Result, a Preset node). It can't be added or deleted (NG-105). | Layer, mixing and Output boxes |
| **Port** | A named connection point on a node. **Inputs** on the left, **outputs** on the right. | Name lists (`A`, `B`, `target 0`, `pos.X`) | MaterialX inputs / `out` |
| **Port type** | What kind of value flows through a port. Every port has one. | Untyped numbers, plus `world` matrices | `float`, `color3`, `vector3`… |
| **Composed type** | A type made of named parts: `vector3`, `color3`, `matrix`… | `pos` / `rot` / `scale` exist only as separate X/Y/Z channels | `vector3`, `color3` ports |
| **Component** | One named part of a composed value: `x` of a vector, `r` of a colour, `translation` of a matrix. | `pos.X`, `rot.Y`… | Not exposed |
| **Composed / decomposed port** | The same port shown as one connection point for the whole value, or split into one connection point per component. A display choice. | Always decomposed (one port per channel) | Always composed |
| **Group** | A box that holds a set of nodes (and other groups) inside one level, with its own input and output ports. Organises; never changes a result. | (none) | (none on the board; MaterialX has node graphs with an interface) |
| **Group port** | An input or output on a group. Seen from outside, it's an ordinary port; seen from inside, a group input is a source and a group output a destination. | (none) | MaterialX interface inputs / outputs |
| **Scope** | Which nodes a node can wire to: its siblings (same group), and its group's ports from the inside. | (none) | (none) |
| **Own value** | The value an input uses when nothing is wired into it. | Settings channels; unwired modifier inputs read 0 | The socket's value / the layer's channel value |
| **Wire** | A connection from one node's output port to another node's input port. | A field on a rig piece (`in.A`, `driven`, targets) | A `GroupNodes.wires` entry |
| **Driven** | An input that has a wire into it: its value comes from the wire, not its own value. | "Driven by…" in Properties | "driven by nodes" marker |
| **Locked** | A node or wire the user can't change on the canvas because the domain makes it. | (none) | Mixing nodes; wires the tree makes |
| **Broken** | A node the domain can't evaluate (a loop that came in with a file, a missing kind). | Red pieces | Unsupported nodes (error header) |
| **Nodegraph port** | A named connection point on a surface (a level, or the inside of a group) that carries the value of one channel, the output it was made from, to any node on that surface; drawn as instances with a dashed ring. Local or global (NG-64..69). | (none) | (none) |
| **Stub** | The visible end of a wire whose other node isn't shown on this page (not placed, or hidden). | Wires leaving the page | Hidden boxes |
| **Layout** | Where nodes sit, and which are hidden or pinned. Belongs to the graph, not the domain. | Workspace placements | `places`, `hidden` |
| **View** | Pan and zoom of a page. Not saved with the scene. | Per page, per session | Fit on first show |
| **Evaluation** | How the domain turns backing data into results. Not part of the graph. | Every frame, dependency order | Compiled to Cycles and the viewport shader |

---

## 2. Data model

### 2.1 Graphs are views

- **NG-01** A graph is a **view of backing data, never a copy.** It's
  rebuilt from the backing data whenever it's drawn or queried. Nothing
  about a node or wire is stored *as graph data* except layout (NG-40).
  *(Matches UIC-244 and the One Schematic plan.)*
- **NG-02** Every graph belongs to exactly **one domain**. The domain
  provides the graph (nodes, ports, wires) and the commands that change its
  backing data. The graph layer never edits backing data itself.
- **NG-03** Anything the graph shows must be something the backing data
  can hold. If the domain can't store a wire, the canvas can't make it
  (the drop is refused with a reason, see NG-34).

### 2.2 Nodes

- **NG-10** A node has:
  - a **key**: a stable text id, unique within its level, built as
    `<kind of thing>:<id>` (`item:12`, `piece:40`, `layer:7`, `free:Noise2`);
  - a **kind** (NG-11);
  - a **target** (NG-14): the thing it stands for;
  - a **port map** (NG-15): its ports and what each is bound to;
  - a **label** (the name shown in its header, by default the target's
    name) and an optional one-line **detail** (a formula, an operation, a
    problem);
  - flags: **stored**, **reference** or **locked** (NG-12), **broken**.
- **NG-11** A node kind decides the node's fixed ports, their types, which
  targets it accepts and what the node does. Kinds come from the domain: a
  fixed list (rig), a definition library (MaterialX), or a kit. A node
  whose kind isn't known is kept and shown as broken, never dropped.
  *(Both domains do this today.)*
- **NG-12** **Three kinds of node, by what they own** (Sylvain,
  2026-12-13: "a node that references an item is not the item itself"):
  - a **stored node** owns its target: adding one creates it (a rig
    piece, a stack step, a free node), deleting one deletes it;
  - a **reference node** points at a target that exists on its own (an
    item, a layer). The node is a graph record: the reference plus its
    port map (NG-15, NG-17). Adding one (placing the item, NG-174) creates
    only that record. **Deleting one removes only the node**: its
    reference, its mapped channels and its wires. The target is never
    deleted, moved or changed by it; channels that were driven through
    the node go back to their own values (NG-18). Adding a node for the
    same target again starts with an empty mapping. If the target itself
    is deleted elsewhere (Items list, Shader Tree), its node is shown
    **broken** until it's deleted or the target comes back with undo;
  - a **locked node** belongs to the level itself (NG-14: a material's
    Output, a stack's Base Mesh and Result, a Preset node); it can't be
    added or deleted (NG-105).
- **NG-13** A node key never changes while the thing it stands for exists,
  and a key is never reused for something else in the same scene (item
  and piece ids are never reused today). Layout and wires refer to nodes
  by key. Keys name their kind: `item:3`, `piece:7`, and for material
  free nodes `free:<name>`, where `<name>` is the node's MaterialX name,
  kept unchanged in the `.mtlx` file (Sylvain, 2026-12-13, Q2).

### 2.2a Targets, channels and the port map

Sylvain, 2026-12-12: depending on its domain, a node holds a reference to
an Operandi item and a mapping of the item's channels it works on. The
graph model stays the same for every domain; the domain decides which
targets its nodes may reference.

- **NG-14** **Every node has one target** (NG-10): an **item**, or another
  record the domain can name **that has channels** (a rig piece, a Mesh
  Stack step, a material free node, a preset layer). The target is
  addressed by the domain (`item:3`, `piece:7`, `step:17/4`) and is what
  Properties shows when the node is selected. *Locked* nodes with
  nothing behind them (a material's Output, a stack's Result, a Preset
  node) have the **level itself** as their target.
- **NG-14a** **Several nodes for one target** (Sylvain, 2026-12-13, Q38).
  A target may have **several nodes on one level**, for example Camera 1
  near the controls that read it and again near the nodes it feeds, to
  avoid long wires. Each node has **its own mapping** (NG-17) and its own
  layout; pages place a given node as before (NG-51).
  - **Keys:** the first node keeps the target's key (`item:5`); the others
    add a number, `item:5#2`, `item:5#3`, never reused (NG-13). Scripts
    that name `item:5` keep working.
  - **A channel is driven from one place only.** Mapping a channel as an
    **input** on a second node of the same target is refused with the
    reason ("Camera 1 · pos is already an input on Camera 1 (2)"). A
    channel can be an **output** on any number of them.
  - **Header:** when a target has more than one node on the level, each
    header adds its number ("Camera 1 (2)"); hovering one lights its
    siblings.
  - Deleting one of them removes only that node and its mapping; the
    others and the target stay (NG-12).
- **NG-15** **The port map** lists a node's ports in order. Each entry is
  one of:
  - a **channel port**, bound to one channel of the target
    (`item:3.pos.X`), or to a group of channels that form a composed value
    (`pos.X`, `pos.Y`, `pos.Z` as one `vector3` port named `pos`, NG-27),
    with a **direction**, input or output (NG-17);
  - a **domain port**, bound to something that isn't a channel (the mesh
    a step takes and gives, a material's shader output, a recipe's `tool`
    chain); the domain says what it carries and how it's stored.

  Both kinds **look and behave the same** on the canvas and in commands:
  same dots, same wires, same gestures (NG-114, page 04).
- **NG-16** **A channel port is generic.** Its name is the channel's name,
  its label the channel's label, its type the channel's type (NG-21), and
  its own value **is the channel's value** (NG-24). The graph reads and
  edits it through the same channel commands Properties uses (UIC-244),
  so no domain code is needed to show or edit it.
- **NG-17** **Fixed ports and the user's mapping** (Sylvain,
  2026-12-12). A node kind fixes some ports (a Math node's `a`, `b`,
  `out`). For targets with many channels (an item: a camera, a light, a
  mesh), the **user builds the mapping** while building the graph: they
  pick only the channels this node needs, and for each one its
  **direction**:
  - **input**: wires drive that channel; while driven, its value comes
    from the graph (NG-18);
  - **output**: the channel's value feeds other nodes.

  A camera node can map `pos` as an input and `rot` as an output, and
  nothing else: its other channels don't appear on the node at all.
- **NG-17a** **The mapping is part of the node**, not layout: it decides
  which wires can exist, so it's saved with the node (the same on every
  page) and every change is a command and one undo step. A mapped port
  with no wire changes nothing; results only change once a wire is made.
- **NG-17b** **One direction per channel per node.** Mapping the same
  channel as both an input and an output on one node would read a value
  the graph is driving: it's refused with the reason ("pos is already an
  input here: reading it back would make a loop"). Decided (Sylvain,
  2026-12-13, Q39); a "rest value" output can be added later if a real
  need appears.
- **NG-17c** **Mapping and unmapping work like group ports** (Sylvain,
  2026-12-13, Q40; NG-54, NG-128a, NG-217). A channel is mapped by dropping a
  wire on the node's add connector or by its hover "+" (page 04,
  NG-178); a mapped port that **no wire uses** gets a ✕ that unmaps it
  (page 03, NG-128b). Unmapping a channel that still has wires (from the
  picker or the properties panel) removes those wires in the same undo
  step, and the command says which (as for dynamic ports, NG-25).
- **NG-17d** A composed channel group (`pos`) is mapped as one entry; its
  components (`pos.x`) then follow the composed switch (NG-28). A single
  component can also be mapped on its own (`pos.y` only).
- **NG-18** **Two kinds of writing, never mixed.**
  - **Editing**: the user sets a channel port's own value (on the canvas,
    in Properties, by script). That's a command, one undo step, saved in
    the file.
  - **Evaluating**: a wire drives a channel port. The **domain** computes
    the value (every frame, on change, at render, NG-62); it's shown as
    driven (NG-24), never written into the channel's own value, never
    saved and never an undo step.

  Nodes and the graph never write evaluated values into channels.
- **NG-19** **Accepted targets.** Each domain lists the targets its nodes
  may reference: the items and records that belong to it (page 05,
  NG-250). A node references a target from another domain only as the
  source of a wire between levels (NG-35). Wires themselves stay domain
  data (NG-33): the port map says what a port is bound to, not where its
  wire is stored.

### 2.2b Note: the same shape as USD's graphs

The model follows the way USD describes a graph formally (Sylvain,
2026-12-12). This is a structural parallel, not an export plan:

| USD | This spec |
|---|---|
| A prim | A target (NG-14) |
| A prim's attributes | Its channels |
| Attributes authored in `inputs:` / `outputs:` | The user-built mapping, with a direction per channel (NG-17) |
| A connection, stored on the input and pointing to its source | A wire, owned by its input (NG-30, NG-31) |
| A NodeGraph with interface inputs and outputs | A group with group ports (NG-53..59) |
| Interface inputs seen by the nodes inside | Scope (NG-55) and injected values (NG-56) |

One difference: in USD's shading graphs a node *is* its prim, while here a
node *points at* a target and maps some of its channels.

### 2.3 Ports

- **NG-20** A port has:
  - a **name**: stable, unique among the node's inputs (or outputs), used
    in commands and saved data;
  - a **label** shown on the canvas (may differ from the name);
  - a **direction** (input or output) and a **type** (NG-21);
  - its **binding** in the port map (NG-15): a channel of the target, or a
    domain port;
  - for inputs: an optional **own value** (NG-24); for a channel port it's
    the channel's value (NG-16).
- **NG-21** **Every port is typed** (Sylvain, 2026-12-12). A port has
  exactly one type, set by its node kind; there are no untyped or "any"
  ports, in any domain. The rig domain has to give its ports types too.
  The type set itself is *provisional*:

  | Type | Holds | Rig today | Material today |
  |---|---|---|---|
  | `number` | one floating-point value | every channel | `float` |
  | `integer` | a whole number | (choice channels) | `integer` |
  | `boolean` | on/off | (toggle channels) | `boolean` |
  | `vector2` | two numbers (a UV) | (none) | `vector2` |
  | `vector3` | three numbers | (pos/rot/scale as three ports) | `vector3` |
  | `vector4` | four numbers | (none) | `vector4` |
  | `color3` | a colour (a vector of r, g, b) | (none) | `color3` |
  | `color4` | a colour with alpha (r, g, b, a) | (none) | `color4` |
  | `matrix` | a transform | `world` | (none) |
  | `text` | a string | (refused today) | `string`, file names |
  | `shader` | a surface/closure | (none) | `surfaceshader`, BSDFs |

  A domain may use only part of the set. In the rig domain, an item's
  `pos`, `rot` and `scale` become `vector3` ports (their X/Y/Z channels
  are its components, NG-27), single channels become `number`, toggles
  `boolean`, choices `integer`, and `world` becomes `matrix`.
- **NG-21a** **Domain types** (Sylvain, 2026-12-12: the procedural mesh
  and tool preset domains). Some types carry a whole piece of data rather
  than a value. They're *provisional* and belong to the domains that use
  them (page 05):

  | Type | Holds | Used by |
  |---|---|---|
  | `mesh` | **one** mesh: points, polygons, maps, tags | Mesh domain: the main wire through a stack. A `mesh` wire never carries several meshes; several meshes come together through a group of meshes (Sylvain, 2026-12-13, Q1e) |
  | `selection` | which elements of a mesh (points, edges or polygons) | Mesh domain (a step's Selection); Tool domain |
  | `falloff` | a strength across space, 0 to 1 | Mesh domain (a step's Falloffs); Tool domain |
  | `curve` | one or more curves | Mesh domain (curve steps, a sweep's path). Its own type, never carried inside `mesh` (Sylvain, 2026-12-13, Q1d) |
  | `tool` | a tool definition: pipe layers plus the tool and its values | Tool domain only |

  Domain types are **not composed** (NG-27): they have no components and
  are always wired whole. They connect only to the **same type**; NG-22's
  conversions never apply to them.
- **NG-21b** **The type list is open.** The value types of NG-21 are
  shared by every domain. A domain adds its own types (NG-21a), and a kit
  can add types to a domain it extends (NG-21c). A new type comes with its
  name, whether it's composed (and its components), what it connects to,
  and its look on the canvas (NG-110). Two domains that add a type with
  the same name must mean the same thing by it.
- **NG-21c** **What a kit may add** (Jason, 2026-12-13, Q7; through the Kit API's versioning): **node kinds** in
  an existing domain (as the Mesh Stack's op table already allows, keeping
  an unknown kind's data until its kit is back), **port types**
  (NG-21b), **assemblies** once they exist (NG-58b), and **whole
  domains**: a new kind of graph with its own level, storage and
  evaluation, described by the same list as every domain (page 05,
  NG-250).
- **NG-22** **Type compatibility** (*provisional*, from what the material
  board already allows):
  - same type: always;
  - `number` into `vector3` or `color3`: allowed (the value is copied to
    all three);
  - `vector3` ↔ `color3`: allowed;
  - `integer`/`boolean` into `number`: allowed;
  - anything else: refused. No hidden conversion nodes are made.
- **NG-23** Inputs take **at most one wire** (NG-31). Outputs can feed
  **any number** of wires.
- **NG-24** **Own value and driven.** An input keeps its own value whether
  or not it's wired. While a wire drives it, the wire's value is used;
  removing the wire brings the own value back unchanged. An input with no
  own value and no wire uses the type's zero (`0`, black, identity
  matrix). *(The material board does exactly this; the rig mostly does,
  with unwired modifier inputs reading 0.)*
- **NG-25** **Dynamic ports.** A node kind may make its port list depend
  on its settings, for example one input per name in an Expression's
  formula, or one per target of a constraint. When a setting removes a
  port, wires into it are removed in the same undo step, and the command
  says so. *(PR #1196 does this for Expression nodes.)*
- **NG-26** **Add-port placeholders** (the rig's `+` port) are a UI
  affordance, not a port: they never appear in queries or saved data.

### 2.3a Composed types and decomposed ports

Sylvain, 2026-12-12: composed values (vectors, colours, matrices…) can be
connected whole or part by part, and the user switches each port between
the two.

- **NG-27** A **composed type** has a fixed, ordered list of named
  **components**, each with its own type. *Provisional* list:

  | Type | Components |
  |---|---|
  | `vector2` | `x`, `y`; a UV's are named `u`, `v` (`number`) |
  | `vector3` | `x`, `y`, `z` (`number`) |
  | `vector4` | `x`, `y`, `z`, `w` (`number`) |
  | `color3` | `r`, `g`, `b` (`number`) |
  | `color4` | `r`, `g`, `b`, `a` (`number`) |
  | `matrix` | `translation` (`vector3`), `rotation` (`vector3`, Euler angles in the item's rotation order), `scale` (`vector3`) |

  Decided (Sylvain, 2026-12-13): **colours and UVs are vectors** and
  split like any vector (a colour into r, g, b or r, g, b, a; a UV into
  u, v), in every domain, materials included (Q1c). **Rotation is an
  Euler `vector3`** in the item's rotation order, as Properties shows it;
  there's no quaternion type (Q1). **A matrix splits only into
  translation, rotation and scale** (then each into its three numbers),
  never into its 16 raw cells (Q1b).

  Components can themselves be composed (a `matrix`'s `translation` is a
  `vector3`), so a port can be split one level or all the way down to
  numbers. A component is addressed as `port.component`
  (`pos.x`, `world.translation.y`).
- **NG-28** Every composed port, input or output, can be shown
  **composed** (one connection point for the whole value) or
  **decomposed** (one connection point per component). Which one is shown
  is a per-node, per-port **display choice**, switched in the UI. It's
  layout data (NG-40): it's saved with the page, never changes a result
  (NG-41), and never adds or removes a wire.
- **NG-29** A wire attaches either to a **whole** port or to **one
  component** (`to node.port` or `to node.port.component`; the same on the
  output side). Types follow NG-22: a component wire connects component
  types (`pos.x` is a `number`).
- **NG-29a** An input is driven **either whole or per component, not
  both.** Connecting a whole wire replaces its component wires; connecting
  a component wire replaces a whole wire. Either way it's one undo step
  and the command says what it removed (extends NG-31). Undriven
  components keep their own values (NG-24).
- **NG-29b** Switching a port to **composed** while it has component wires
  doesn't touch them: they're drawn gathered onto the composed port with a
  mark saying it's driven part by part. Switching to **decomposed** while
  it has a whole wire shows that wire on the port's composed row. *How*
  both look is for the canvas page.
- **NG-29c** A port starts composed or decomposed according to its node
  kind's default; the domain sets it. *Provisional*: decomposed when a
  component is already wired, composed otherwise.

### 2.4 Wires

- **NG-30** A wire is `(from node, from output port) → (to node, to input
  port)`. Its identity is its **input end**: since an input has at most
  one wire, `to node.to port` names it.
- **NG-31** Connecting into an input that already has a wire **replaces**
  that wire, in one undo step. *(The board does this; the rig's map keys
  do too.)* Array inputs (NG-31a) are the one exception.
- **NG-31a** **Array inputs** (Sylvain, 2026-12-13, Q3). A node kind may
  declare an input as an **array** of its type (`number[]`,
  `vector3[]`, `mesh[]`…). An array input takes **any number of wires**,
  kept in an **order** that is part of the data (a Sum adds them in that
  order, a Switch picks by index). On an array input:
  - a new wire is **added** at the end (or where it's dropped, NG-110a),
    never replacing another;
  - each wire is named by its input and its place: `node.port[2]`
    (NG-30); removing one closes the gap, and the command says which
    places moved;
  - reordering wires is an undo step (`graph.reorder`, page 06);
  - each wire follows the port's element type (NG-22); an array never
    takes a whole array from one wire unless its source is an array
    output of the same type;
  - an array input with no wire holds an empty list, never an own
    value (NG-24).

  Only a node kind can declare an array; the user's channel mapping
  (NG-17) never makes one. Nodes that grow one port per wire (NG-25)
  stay valid where each input needs its own name (an Expression's `a`,
  `b`).
- **NG-32** **No loops inside a level.** A connect that would make a node
  depend on itself is refused with a message naming the loop. A loop that
  arrives in a file is kept, its nodes are shown broken, and they evaluate
  as disabled.
- **NG-33** A wire is stored **in the backing data**, in whatever form the
  domain uses (a rig piece field, a `GroupNodes` entry). The graph reads
  wires; it never keeps its own list.
- **NG-34** Every refused connect gives a **reason** the user can read
  ("Those types don't fit", "Wire constraints from Animate > Constrain",
  "That would make X depend on itself"). A refusal changes nothing.
- **NG-35** **Wires between levels** (a rig channel driving a material
  input, a procedural output feeding a deformer) follow the rules of
  rig → mesh (page 05, NG-288b) (Jason, 2026-12-13, Q6; built after One Schematic steps 4 to 6):
  - the source comes in through a **reference node** in the receiving
    level, mapping only outputs;
  - the **receiving domain owns the wire** and stores it with its input;
  - the **source domain is evaluated first**, then the receiving one;
  - a loop across domains is refused.

  Rig → mesh is built first (Q26, decided); other pairs follow it.

### 2.5 Layout

- **NG-40** **Layout is the only graph-owned data**: per page, each
  placed node's **position**, **pinned** flag, **hidden** flag, its
  **display** (compact or expanded, NG-75), which ports are shown
  **decomposed** (NG-28) and any port **pinned to a side** (NG-77);
  collapsed and notes later. It's saved with the scene as optional,
  versioned data.
- **NG-40a** **Positions are stored along and across the flow**, not as
  screen x/y: `along` grows from sources to results, `across` is the
  other direction. The canvas turns them into x/y for the user's
  orientation (NG-44), so switching orientation turns the whole graph 90°
  and keeps its arrangement; the file doesn't change.
- **NG-41** Layout **never changes a result.** Moving, hiding, pinning or
  arranging nodes doesn't change evaluation, renders or the backing data.
  *(NE-09 / NE-16 say this for the board.)*
- **NG-42** A node without a saved position is placed **automatically**;
  an automatic place is never saved until the user moves something on that
  page.
- **NG-43** **View** (pan, zoom) is per page and per session; it's not
  saved with the scene and isn't an undo step.
- **NG-44** **Orientation is a user preference** (Sylvain, 2026-12-12):
  **horizontal** (flow left to right) or **vertical** (flow top to
  bottom). It sets the default sides of ports, where Arrange puts
  things, and which side wins when a node sits diagonally (page 03,
  NG-71, NG-77).
  - **One preference per domain** (Sylvain, 2026-12-13, Q42): rigging,
    materials, mesh and tool graphs each have their own default, saved
    in the user's preferences, never in the scene.
  - **A nodegraph can override it** (Sylvain, 2026-12-13, Q42): each level can
    be set to horizontal or vertical on its own, or follow its domain's
    default (the starting state). The override is saved with the level's
    layout in the scene, so it travels with the file; clearing it goes
    back to the domain default.

### 2.6 Levels and pages

- **NG-50** A **level** is one domain graph: the scene's rig, one Material
  Group, one imported graph. A level can contain nodes that **open another
  level** (a Material Group node opening its material level). Going in and
  out is navigation, not an edit.
- **NG-51** A level has one or more **pages**. A page shows a subset of
  the level's nodes with their layout. Removing a node **from a page**
  only changes layout; deleting a node changes backing data. The two are
  always separate commands with different names.
- **NG-52** A wire whose other end isn't on the current page is drawn as
  a **stub** on the node that is. Stubs are never stored; they follow from
  NG-33 and the page's node list.

### 2.6a Groups

Sylvain, 2026-12-12: a group organises a set of nodes into a
self-contained box, with input and output ports for talking to the nodes
around it.

- **NG-53** A **group** holds nodes and other groups of **one level**
  (NG-50); groups nest. Every node and group has exactly one **parent**:
  a group, or the level itself (the top). A group has a key (`group:<id>`,
  NG-10), a name, and its ports. Node keys don't change when a node moves
  into or out of a group.
- **NG-54** **Group ports.** A group has **input ports** and **output
  ports**, each with a name and a type (NG-21; composed ports and the
  switch work as on any node, NG-27..29c). Each port has two sides:
  - an **input port**: from **outside** it's an input (it takes at most
    one wire, NG-23); from **inside** it's a source that **any number** of
    the group's members can read;
  - an **output port**: from **inside** it's a destination that takes one
    wire from a member; from **outside** it's an output that **any number**
    of the group's siblings can read.
- **NG-55** **Scope** (who can wire to whom). A wire joins two ends that
  see each other:
  1. two **siblings** (same parent);
  2. a **member** and **its own group's ports**, from the inside;
  3. a **group's ports**, from the outside, and that group's **siblings**.

  Nothing else: a wire never crosses a group's edge except through one of
  its ports. Reaching a node two groups down goes through each group's
  port in turn: nested members never read an outer group's inputs
  directly (Sylvain, 2026-12-13, Q34). A value needed at every depth goes in a
  global nodegraph port (NG-66). A connect between two **nodes** in
  different groups isn't refused: the ports it needs are made for it on
  every group edge it crosses (outward from the source's groups, inward
  to the target's), so it still runs through each group's port in turn
  (Sylvain, 2026-12-16). A connect from or to a group port that breaks
  scope is refused with the reason ("Wire into the group's ports: Bevel
  is inside Detail") (NG-34).
- **NG-56** **Own values on group inputs.** An unwired group input may
  have an own value (NG-24), which "injects" that value into the group.
  Groups stay out of the backing data where the domain has no place for
  them (NG-58): the domain stores it by setting the own value of
  every member input wired to that port; the group shows the value they
  share, or "mixed" if a member was edited directly. A domain that can
  store group ports itself (MaterialX node graphs) stores it there
  instead.
- **NG-57** **Groups never change a result** (like NG-41). Evaluation
  sees through them: each group port is a plain pass-through, so grouping
  a set of nodes and ungrouping it again gives exactly the same result
  and the same wires as before.
- **NG-58** **Where groups live.** A group and its ports are
  **graph-owned structure** for the level (with layout, NG-40), saved with
  the scene, not with a page, on the rig, Mesh and Tool levels. Materials
  save a group as a **MaterialX node graph** with its interface, so the
  file stays standard (Sylvain, 2026-12-13, Q32). Pages show a group as one node
  (NG-51); going **into** a group is navigation, like going into a level
  (NG-153), and the inside has its own layout. A member is **only** shown
  inside its group: it can't also be placed on a page outside it; to
  reach it, open the group or go in (Sylvain, 2026-12-13, Q35).
- **NG-58a** **Reusing a group: copies** (Sylvain, 2026-12-13, Q33). Copy,
  paste and duplicate make **independent copies** of a group; nothing
  links them afterwards.
- **NG-58b** **Assemblies** (*proposed*, Sylvain, 2026-12-13, Q33; a
  later step). A group can be **turned into an assembly**: a
  self-contained, **protected** node graph with clearly declared inputs
  and outputs. Its inside can't be edited where it's used; every use is
  an **instance** of one definition and follows it when the definition
  changes. An assembly could be **compiled** for faster evaluation, and
  later compiled to **GPU code** for heavy work such as simulations and
  particles. Assemblies are the natural way for kits to ship reusable
  graphs (NG-21c). Still to design: where definitions live, versioning, and
  what "protected" allows (opening read-only, or not at all).
- **NG-59** **Grouping makes the ports.** Grouping a selection keeps every
  existing wire working: a wire from outside into a member becomes
  outside → new group input → member (one group input per outside source,
  however many members it feeds); a wire from a member to outside becomes
  member → new group output → outside (one group output per member output
  used outside). Ungrouping does the reverse. Each is one undo step
  (NG-60).
- **NG-59b** **Moving nodes in and out keeps every wire working.**
  Changing a node's group (NG-218) reroutes its wires so scope (NG-55)
  still holds and every result stays the same (NG-57):
  - a wire between the moved node and a node it no longer shares a
    level with goes through a group port: the group's **existing** port
    when one already carries that value (same source), otherwise a **new**
    one, named and typed after the end it serves (as in NG-59);
  - a wire that reached the moved node **through** a port of the group it
    just entered or left becomes direct, since both ends now sit at the
    same level;
  - a port that had wires before the move and has none after it is
    **removed**; a port the user made and never wired stays;
  - a group left with **no members** is removed.
  The whole change, layout and wires, is **one undo step** (NG-60).
- **NG-59a** **Not a frame.** A group has ports and scope; a frame or
  backdrop has neither. The canvas has no backdrops; notes (page 03,
  NG-135b) explain parts of a graph instead.

### 2.6b Nodegraph ports

Sylvain, 2026-12-13: think of the graph's background as a conductive
surface. A value dropped on it can be picked up anywhere else on the same
surface, without a wire running across the graph.

- **NG-64** A **nodegraph port** is a named connection point that belongs
  to one **surface**: a level, or the inside of one group (NG-53). It
  carries a **reference to one channel**: the output it was made from
  (its **source**). Its type is the source's type (NG-21); its default
  name comes from the source ("Camera Pos X") and can be changed. Names
  are **unique on their surface**.
- **NG-65** **Instances.** A nodegraph port is drawn as one or more
  **instances**, each placed anywhere on its surface (the place is page
  layout, NG-40):
  - exactly **one instance receives** the value: the one wired from the
    source output. A second receiving instance is refused, and so is a
    second output into the receiving one (one source per value, like
    NG-30);
  - every other instance **gives** the value, and each may feed **any
    number of inputs** (NG-23).
- **NG-66** **Scope.** A nodegraph port is **local** (the default) or
  **global**, a setting of the port:
  - **local**: usable only on the surface where it's defined, not inside
    the groups placed there;
  - **global**: usable on that surface and inside every group nested in
    it, at any depth;
  - **never outward**: a nodegraph port defined inside a group is never
    usable outside that group (NG-55).
- **NG-67** **The backing data doesn't change.** The domain stores
  ordinary wires from the source to each input an instance feeds (NG-33);
  the nodegraph port itself (name, scope, source, instances and their
  places) is graph data, saved with the level like groups (NG-58). A
  nodegraph port **never changes a result** (like NG-57): replacing it by
  direct wires gives the same evaluation.
- **NG-68** **A global port used inside a group** reaches in through an
  **automatic group input** (NG-54), hidden on the group's edge and drawn
  only as the dashed instance inside. So the group stays self-contained:
  copied or moved elsewhere, it shows an **unbound** instance rather than
  reaching outside its edge (NG-55).
- **NG-69** **Unbound.** Deleting the receiving instance, its wire or its
  source leaves the other instances in place, shown **unbound** (no
  value); the inputs they fed go back to their own values (NG-24).
  To bind it again, drop a wire from an output on the background and
  pick *Bind "name"* in the drop menu (NG-173): a new receiving instance
  is placed there. Deleting the
  nodegraph port itself removes all its instances and the wires they
  stood for, in one undo step.

Nodegraph ports and stubs (NG-52) are different things: a stub is drawn
automatically for a wire whose other end is on another page; a nodegraph
port is made on purpose, named, and can be placed many times.

### 2.7 Edits and evaluation

- **NG-60** Every change to backing data or layout is a **named command**
  with its arguments recorded, and is **one undo step** (a drag is one
  step on release). The canvas only turns gestures into commands.
  *(UIC-160, UIC-224.)*
- **NG-61** Recorded commands carry **explicit values**, never toggles, so
  replaying a record gives the same scene whatever the starting state.
- **NG-62** **Evaluation belongs to the domain**, not the graph. Each
  domain says when it evaluates (every frame, on change, at render) and
  what a node's output means. The graph only shows evaluation *state*:
  broken nodes, unsupported nodes, driven inputs.
- **NG-63** Every level answers a **query** that returns its nodes, ports
  (with types) and wires as JSON, built from the same code the canvas
  uses. *(`operandi.rig.schematic` does this for the rig.)*

---

## 3. How today's code lines up

| Rule | Rig Schematic | Material board | Gap |
|---|---|---|---|
| NG-01 view, not copy | Yes | Yes | |
| NG-10 node keys | `item:`, `piece:`, `driver:` | `layer:`, `mix:`, `output`, free node names | Free nodes use bare names, not `free:<name>` |
| NG-14..17d target and port map | Item nodes: target and channels added one by one (`schematicChannels`), direction implied by how they're wired; piece ports are name lists | Layer boxes: target layer, ports are its channels; free nodes: MaterialX inputs | Make the binding explicit in both; pieces' inputs as channels |
| NG-18 edit vs evaluate | Driven channels evaluated, not saved | Driven inputs compiled, own value kept | Already followed |
| NG-12 stored/reference/locked | Pieces / items | Free / layer, mix / Output | Not a named flag in either; today item nodes come and go with the item's place in a workspace |
| NG-21 every port typed | No | Yes | Rig ports must get types |
| NG-27..29 composed / decomposed ports | Decomposed only (X/Y/Z channels, no `pos` port) | Composed only (no component wires) | Neither has the switch; SC-Q12's "expanded vector rows" is the rig side of it |
| NG-22 compatibility | Refuses `world` and text only | Yes | |
| NG-24 own value | Partly (unwired inputs read 0) | Yes | |
| NG-25 dynamic ports | Expression (PR #1196), constraint targets | No | |
| NG-31 replace on connect | Yes | Yes | |
| NG-32 loops refused | Yes | Yes | |
| NG-40 layout saved | Saved workspaces only | Yes | |
| NG-51 remove from page vs delete | Yes ("Remove from Page" / "Delete Piece") | Hide vs Delete | Different words for similar ideas |
| NG-63 query | `operandi.rig.schematic` | Not found | No board query |

---

## 4. Open questions


- **Decided (Sylvain, 2026-12-13):** `curve` is its own type (Q1d); a `mesh` wire carries one mesh, and several meshes come together through a group of meshes (Q1e); material free nodes are keyed `free:<name>` in the graph while the MaterialX name stays as it is in the file (Q2, NG-13); an input declared as an array takes several ordered wires (Q3, NG-31a, drawn as NG-110a); rig wires a piece makes itself, such as a constraint's wire to its target, are locked and drawn like the board's (Q5, NG-105).
- ~~Q1 Port types for the rig~~: decided, every port is typed (NG-21).
- **Q36 Where does a graph live in the scene?** *Needs deeper thought*
  (Sylvain, 2026-12-13): making every target a scene item isn't the
  right answer either. The question is wider than targets:
  - **Where does a node graph live** in the scene: in the scene itself,
    on an item, inside each domain's data?
  - **What represents it**: an item of its own, a record, or nothing
    beyond the data it shows?
  - **What is it attached to**: a mesh, a material, a rig, the scene?

  Until this is settled, the pages keep NG-14 as written (records with
  channels are targets too) as a working assumption, not a decision.
- ~~Q37 Shown channels per node or per page~~: decided, the mapping is
  part of the node, the same on every page (Sylvain, 2026-12-12, NG-17a).
