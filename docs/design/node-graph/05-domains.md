# Node graphs: domains

**Draft 6, 2026-12-19** (Mesh Stack graph settled with Sylvain: free layout, order from wires only, drop a step on a chain wire, unplugged steps, delete joins, linked meshes, a stack unfolds and edits on the rig: NG-459..466; group E settled: no inner branches yet, reach bands, shared value nodes, tool form first, bake, stash step, rig to mesh wires; reference nodes; groups per domain; accepted targets). Part of the node graph specification. Pages 02 to
04 say what every node graph shares. This page says what each **domain**
adds on top: its levels, node kinds, types, what a wire is in its data,
when it evaluates, and what it refuses. Rules continue the numbering,
**NG-250 to NG-349**.

Four domains (Sylvain, 2026-12-12):

1. **Rigging**: the rig Schematic (exists).
2. **Materials**: the material board and node material graphs (exist).
3. **Mesh**: procedural modelling, the Mesh Stack as a graph (the stack
   exists; the graph is new).
4. **Tool**: tool presets built as a graph (presets exist as a table;
   the graph is new).

Built from the code on upstream `main` (2026-12-12) and the public guide.
Written without Jason's private specs (RG, SC, NE, NM, MO, TP); where they
disagree, the specs win until we've talked.

---

## 1. What every domain must say

- **NG-250** A domain is described by the same list, so a new one (or a
  kit's) can be checked against it:
  1. its **levels**: what one level is, and how many there are;
  2. its **node kinds**, each marked **stored**, **reference** or
     **locked** (NG-12, NG-105), and the **targets**
     each accepts (NG-14, NG-19);
  2a. which of its ports are **channel ports** (generic, NG-16) and which
     are **domain ports**, with what each domain port carries (NG-15);
  3. the **types** it uses from NG-21 and adds (NG-21a/b);
  4. what a **wire is in its data** (NG-33);
  5. **when it evaluates** and what a failure does (NG-62);
  6. what it **refuses**, with the reasons it gives (NG-34);
  7. its **other views** of the same data (a list, a tree, a form);
  8. what it **links to** in the scene (selection sync, NG-164);
  9. whether it has **groups** of its own, or uses graph-owned groups
     (NG-58).
- **NG-251** **The graph and the other views agree** (NG-01, UIC-244).
  The graph can only make what the domain's data can hold, and anything
  the data holds shows in the graph and in the other views. Where a view
  can't show something (a list can't show a branch), the domain says so
  and either refuses it or shows it another way.
- **NG-252** A node kind can belong to **several domains** when it means
  the same thing in each (a falloff in the Mesh and Tool domains). It
  then has one name, one set of ports and one look everywhere.
- **NG-253** **Value nodes** (Math, Clamp, Expression, Linear Blend,
  Switch) work only on value types (NG-21). They form **one shared set**
  every domain offers, with the same names, settings and behaviour
  (Sylvain, 2026-12-13, Q23), so a Mesh level computes a bevel width the way a
  rig computes a channel. Each domain only decides how they're stored
  and evaluated (on materials, saved as the matching MaterialX nodes).

## 2. Rigging

| | |
|---|---|
| **Level** | One: the scene's rig. Pages are the user's workspaces (plus "Workspace" and "Unplaced"). |
| **Accepted targets** | Any item with channels; rig pieces; kit drivers. |
| **Reference nodes** | Items (their mapped channels as ports). |
| **Stored nodes** | Rig pieces: constraints, links, modifiers (Math, Expression, Linear Blend, Clamp, Switch), IK, kit drivers. |
| **Types** | `number`, `integer`, `boolean`, `vector3` (pos, rot, scale), `matrix` (world). |
| **A wire in data** | A field on a rig piece (an input name, a driven channel, a target). |
| **Evaluates** | Every frame, in dependency order, on a copy of the scene. |
| **Failure** | A loop that came in with a file breaks the pieces in it: drawn broken, skipped. |
| **Other views** | Channels list, Properties ("Driven by…"), Items list. |
| **Links** | Item nodes sync with the scene selection. |

- **NG-259** **Ports.** Item and piece values are channel ports (NG-16):
  an item node shows the channels the user mapped on it, each as an input
  or an output (NG-17), a piece shows its inputs and settings as
  channels. The rig has no domain ports.
- **NG-260** Rig ports get types (NG-21): this is the main change the
  rig needs, and it brings the composed switch (NG-28) for pos, rot and
  scale.
- **NG-261** A modifier's settings (Math operation, Expression formula,
  Clamp limits) show in Properties (NG-221). PR #1196 adds the first
  two on the canvas.
- **NG-261a** **A plain link is a wire** (Sylvain, 2026-12-16). A direct
  link (one channel copies another) has no node: it is drawn as a wire
  from the driver item's channel to the driven item's channel. Deleting
  the wire removes the link (RG-72). A relationship link keeps its node,
  because it holds a curve; so does a link missing an end or broken by a
  loop, so it can be found and fixed.

## 3. Materials

| | |
|---|---|
| **Levels** | One per Material Group (its board), one per imported node material graph, and "As rendered" (read only). A group node can open a graph level (NG-50). |
| **Accepted targets** | Shader Tree items (layers, Material Groups); free nodes. |
| **Reference nodes** | Shader Tree layers; their channels are the ports. |
| **Locked nodes** | Mixing nodes and Output (the tree makes them). |
| **Stored nodes** | Free MaterialX nodes (textures, inputs, math, adjust). |
| **Types** | `number`, `integer`, `boolean`, `vector3`, `color3`, `text`, `shader`. |
| **A wire in data** | An entry in the group's wire list; a wired layer channel becomes a node expression. |
| **Evaluates** | On change: compiled for Cycles and for the 3D view's shader. |
| **Failure** | A node that can't be translated refuses the whole material, naming the node; the 3D view falls back. |
| **Other views** | Shader Tree, Properties, the "Nodes (N)" row. |
| **Links** | Layer nodes light with the Shader Tree selection. |

- **NG-269** **Ports.** Layer and free node values are channel ports
  (NG-16); shader outputs and a mixing node's layer inputs are domain
  ports (`shader`).
- **NG-270** Materials split ports like every domain: a colour into
  r, g, b (and a), a UV into u, v, a vector into x, y, z (Sylvain,
  2026-12-13, Q1c). Since MaterialX has no wire to one part of a port,
  component wires (NG-29) are saved as MaterialX extract and combine
  nodes and read back as component wires, so the file stays standard
  and the graph shows the split ports.

## 4. Mesh (procedural modelling)

The Mesh Stack already is a chain of operations: the Base Mesh, then each
step on the result of the one below. Every step depends only on its input,
its values and the items it reads, results are cached per step, and
Boolean and Merge Meshes already read other mesh items. The graph is a
second view of that stack.

| | |
|---|---|
| **Level** | One per mesh item that has a Mesh Stack. |
| **Accepted targets** | The level's mesh item; its stack steps; selection and falloff items; other mesh items a step reads. |
| **Locked and reference nodes** | **Base Mesh** (the item's own mesh) and **Result** (what the 3D view, render and export show), both locked. **Linked items**: other meshes a step reads, each showing that item's result as a `mesh` output. |
| **Stored nodes** | Steps (built-in and kits' op types: modelling, curve, UV, vertex map, deformers, tool pipe), selection items, falloff items. |
| **Types** | `mesh`, `selection`, `falloff`, `curve` (NG-21a), plus value types for step values. |
| **A wire in data** | Stack order (the main `mesh` wire), a step's Selection and Falloffs rows, a step's item links. |
| **Evaluates** | On change: only the changed step and those after it. The result lives outside the scene: never in undo or the file. |
| **Failure** | A failing step passes its input through and is drawn broken with its reason; the rest keeps working. |
| **Other views** | The Mesh Stack list, Properties, the Items list (selections and falloffs are items). |
| **Links** | The 3D view shows the result at the selected step. |

- **NG-279** **Ports.** A step's values are channel ports (NG-16); its
  `mesh` input and output, and its `selection` and `falloff` inputs, are
  domain ports (NG-15) the stack stores in its own order and links.
- **NG-280** **The main chain.** Every step has one `mesh` input and one
  `mesh` output. The chain from Base Mesh to Result **is** the stack
  order: moving a step in the list moves it in the chain, and rewiring the
  chain reorders the list, in one undo step.
- **NG-281** **Branches come from linked items.** A step that reads other
  meshes (Boolean's driver surface, Merge Meshes' sources) has extra
  `mesh` inputs wired from **linked item** nodes. A linked item's own
  stack is its own level (double-click goes in, NG-153). Branches
  **inside** one level, which the list can't show, are refused **for
  now** (Sylvain, 2026-12-13, Q21; NG-251): one chain per mesh item.
- **NG-459** **Free layout** (Sylvain, 2026-12-19). Every node on a stack
  level, **Base Mesh and Result included**, can be dragged anywhere. The
  places are saved with the stack as its layout (NG-40) and a move is one
  undo step, as on the rig (NG-141, NG-210). The level opens with the
  layout it was left in; a stack never laid out before is arranged once
  (NG-212c).
- **NG-460** **The order comes from the wires only** (Sylvain, 2026-12-19;
  extends NG-280). The stack order is the chain of `mesh` wires from Base
  Mesh to Result and nothing else: where a node sits never changes it.
  Each step on the chain shows its place as a number on its corner; the
  Mesh Stack list follows the wires.
- **NG-461** **Drop a step on a chain wire** (Sylvain, 2026-12-19).
  Dragging a step over a `mesh` wire of the chain lights that wire;
  letting go there moves the step to that place in the chain (its old
  neighbours join). A selection or falloff node dropped on a wire of its
  own type joins that chain there. One undo step.
- **NG-462** **Unplugged steps** (Sylvain, 2026-12-19). A step can sit off
  the chain: it keeps its settings, **isn't evaluated**, shows "–" where
  the number goes, and is listed in the Mesh Stack list under
  **Unplugged**, below Base Mesh. A step added on empty space starts
  unplugged (NG-457). **Pulling a chain step's `mesh` input** unplugs it:
  its neighbours join, and the wire follows the pointer; let go on a
  step's or Base Mesh's output to plug it in right after that node, or on
  empty space to leave it unplugged. Wiring a chain node's output into
  an unplugged step plugs it in after that node. An unplugged step is not
  a branch (NG-281): it feeds nothing. Saved with the stack; one undo
  step per change.
  A wire forward along the chain that skips steps leaves the skipped
  steps unplugged where they are: A → B → C → D, wired B → D, gives
  A → B → D with C unplugged (Sylvain, 2026-12-19).
- **NG-463** **Delete joins** (Sylvain, 2026-12-19). Deleting a step joins
  the steps on either side; deleting a selection or falloff node joins
  the rows around it. Base Mesh and Result can't be deleted.
- **NG-464** **Linked meshes on the level** (Sylvain, 2026-12-19; see
  NG-281). Another mesh's Result comes in as a linked mesh node wired
  into the step that reads it (Merge Meshes' sources, Boolean's driver).
  A linked mesh node feeds only those inputs, never the chain, and the
  wire from it takes **no node in between** (NG-458), with the reason
  shown. Double-clicking it opens that mesh's stack in its own tab
  (NG-451).
- **NG-465** **A stack unfolds and edits on the rig** (Sylvain,
  2026-12-19). On a rig page, a mesh with a Mesh Stack is a node carrying
  its stack, with a ▸ mark. ▸ **unfolds** it in place, in a frame that
  edits exactly like the stack's tab: add, wire, move, delete, insert
  into a link, arrange the nodes picked in it. Clicking inside a frame
  makes that stack the one being edited, and the breadcrumb says so. ▾
  folds it back into the node. A mesh read by another stack is wired, on
  the rig page, from its node (or frame) into the linked mesh node that
  reads it, so several stacks show together. Double-clicking the mesh
  node or the frame's title opens the stack in its own tab. Unfolding and
  folding are layout of the rig page, one undo step each; edits inside
  the frame belong to the stack, as in its tab.
- **NG-466** **Stack levels use the shared canvas** (Sylvain, 2026-12-19).
  The toolbar (page 03, NG-452), the Add menu (page 04, NG-170, NG-457,
  NG-458), link hover and selection (NG-454, NG-456) and the right
  button (NG-455) work on a stack level exactly as on the rig.
- **NG-282** **Values become ports.** Each step value is an input of the
  matching value type (distances, angles and percentages are `number`
  with their unit; choices `integer`; switches `boolean`), with its own
  value (NG-24). Wiring a value node into one is allowed (NG-253);
  wiring a rig channel into one is a wire between levels (NG-288b).
- **NG-283** **Selections.** A step that picks elements has a
  `selection` input. Selection items are nodes with a `selection` output
  and an optional `selection` input, so selections stack as a chain, the
  bottom one first, as they do in the list today. A selection shared by
  several steps is one node with several wires; on another mesh's level
  it shows with a "shared" mark.
- **NG-284** **Falloffs.** A step that can be shaped has a `falloff`
  input; falloff items are nodes with a `falloff` output and an optional
  `falloff` input, chained the same way (several falloffs multiply).
  Sharing works as for selections. Deformers' **Influence** stays a
  setting of the deformer, not a wire.
- **NG-285** **Tool pipe steps** (Symmetry, Set Work Plane) don't change
  the mesh; they set something for every step after them, up to the next
  step of the same kind. They stay on the **main chain** and pass the
  mesh through (Sylvain, 2026-12-13, Q22). **No reach band** (Sylvain,
  2026-12-18, plan 4.3): each step they act on says so in its title
  ("mirrored X", "on Work Plane"). Mirroring **one step's selection** is
  a **Symmetric** selection row in that step's chain (NG-283): selection
  in, mirrored selection out. Mirroring **the mesh** is the **Mirror**
  step: mesh in, mesh out (axis, keep original, merge at the plane;
  slice at the plane asked in #1701). The Symmetry step stays so
  existing scenes keep working; retiring it is Jason's call.
- **NG-286** **Turning a step off** (its eye) is a node state (NG-100,
  disabled): the mesh passes through, the wires stay.
- **NG-287** **Picking on the result at a step.** Selecting a step node
  shows the mesh at that step in the 3D view, as selecting its row does
  today.
- **NG-288** **Bake into Base Mesh** (Sylvain, 2026-12-13, Q25). On a step,
  *Bake into Base Mesh* turns that step and every step before it into
  plain geometry in the Base Mesh, and removes them from the stack;
  later steps stay live and now start from the baked mesh. Baking the
  last step flattens the whole stack. One undo step. It's the way back
  from procedural to direct modelling. *To check against what the Mesh
  Stack already offers before building it.*
- **NG-288a** **Stash step** (*proposed*, Sylvain, 2026-12-13; a feature
  request on its own). A step that **stores the mesh coming into it**
  at the moment the user presses *Stash* and passes that stored copy on,
  so the steps before it can change, or be turned off, without the steps
  after it recomputing. *Update stash* stores the current incoming mesh
  again; *Clear* makes it pass the live mesh through. The stored mesh is
  saved with the scene. Unlike Bake, nothing before it is removed.
- **NG-288b** **A rig channel driving a mesh step** (Sylvain, 2026-12-13, Q26).
  A mesh level may hold a **reference node to a rig item**, mapping
  only outputs: its channels feed step values like any value. The wire
  belongs to the **Mesh domain** and is stored with the step's input.
  Each frame the **rig is evaluated first**, then the mesh steps read
  its values; a step driven this way recomputes when the channel
  changes. A loop back from the mesh into the rig is refused. This is
  the first wire between domains; other pairs follow the same rules
  (page 02, NG-35).

## 5. Tool (tool presets)

A tool preset is a recipe: which pipe layers to put in place (action
centre, action axis, falloff, snapping), then which tool to start with
which values. Factory presets are a table read at start; user presets are
planned with the same format. The graph builds one recipe.

| | |
|---|---|
| **Level** | One per tool preset. Factory presets are read only (NG-83); duplicating one makes an editable user preset. |
| **Accepted targets** | The preset's layers and its tool (records in the recipe); falloff items. |
| **Locked node** | **Preset** (the output): label, icon, tooltip, where its button sits, whether it waits for a click. |
| **Stored nodes** | One **layer** node per slot used (action centre, action axis, falloff, snapping, symmetry, work plane) and one **tool** node (the tool, or a one-shot operation). |
| **Types** | `tool` (NG-21a), `falloff`, plus value types for layer and tool values. |
| **A wire in data** | The order of the recipe's layers, and the tool's values. |
| **Evaluates** | Never on its own: the preset runs when it's started, and the mesh changes when the user uses the tool in the 3D view. On edit, the domain only checks the recipe. |
| **Failure** | A recipe that can't run (unknown tool, two layers in one slot) shows the reason on the Preset node; its button is greyed. |
| **Other views** | A form (the preset editor), the preset's button. A **form first**: the canvas comes once falloffs are shared between presets (NG-294). |
| **Links** | Starting the preset from the graph's toolbar, to try it. |

- **NG-289** **Ports.** Layer and tool values are channel ports on
  their recipe records (NG-14, NG-16); the `tool` chain is a domain port.
- **NG-290** **A chain of layers.** Each layer node has a `tool` input
  and a `tool` output and adds its layer; the chain runs from the tool
  node to the Preset node, in pipe order. Slots the recipe doesn't name
  keep the user's own layers when the preset runs, and the Preset node
  lists them as "from the user".
- **NG-291** **Falloff layers take a falloff.** A falloff layer node has
  a `falloff` input, so the same falloff nodes as the Mesh domain
  (NG-252) set its shape.
- **NG-292** **Exposed values** (*provisional*). Any tool or layer value
  can be marked **exposed**: it then shows on the preset's own panel when
  the preset runs; the others are fixed by the recipe.
- **NG-294** **Form first** (Sylvain, 2026-12-13, Q24). Tool presets are edited
  in a **form** (the ordered layers, then the tool and its values)
  before they get a canvas. The canvas is added once falloffs are shared
  between presets and wiring them helps; the rules on this page describe
  that canvas, and the form shows the same recipe (NG-251).
- **NG-293** **No branches.** A recipe is a straight chain, so the level
  refuses branches (NG-251). Since a form can show the whole recipe, the
  graph comes after the form for this domain (NG-294).

## 6. Between Mesh and Tool: one set of steps

A Mesh Stack step runs the same code as its tool, so the tool and the step
give the same result from the same values.

- **NG-300** A tool that has a Mesh Stack step uses **one node kind** in
  both domains (NG-252), with the same ports and values.
- **NG-301** *Provisional*: **Keep as Step** (from a tool node or a tool
  just used) adds the matching step to a mesh's stack with the same
  values; **Make Preset from Step** builds a tool preset level from a step
  and its selection and falloff. Each is one undo step. Whether a third
  direction, turning steps back into the Base Mesh, is Bake into Base
  Mesh (NG-288).

## 6a. Groups in each domain

- **NG-310** **Rigging**: graph-owned groups (NG-58). A group input's own
  value is written into the member inputs it feeds (NG-56). A typical use:
  one group per limb, with its controls as group inputs.
- **NG-311** **Materials**: a group is saved as a **MaterialX node graph**
  with its interface inputs and outputs (Sylvain, 2026-12-13, Q32); imported
  node graphs open as groups. A group input's own value is the interface
  input's value.
- **NG-312** **Mesh**: a group of steps sits **on the main chain** with
  one `mesh` input and one `mesh` output (plus any value, selection or
  falloff ports it exposes). The Mesh Stack list shows it as a folder
  holding its steps, in order, so the list and the graph still agree
  (NG-251). A group's members must form one unbroken stretch of the chain.
- **NG-313** **Tool**: a group of layers on the chain, shown as a folder
  in the preset form; *provisional*, little use until recipes grow
  (NG-294).

## 7. The four side by side

| | Rigging | Materials | Mesh | Tool |
|---|---|---|---|---|
| Levels | 1 (the rig) | 1 per Material Group + graphs | 1 per stacked mesh | 1 per preset |
| Main types | values, `matrix` | values, `color3`, `shader` | `mesh`, `selection`, `falloff` | `tool`, `falloff` |
| Evaluates | Every frame | On change, compiled | On change, from the changed step | When the preset runs |
| Branches | Yes | Yes | Through linked items only | No |
| Other view | Channels | Shader Tree | Mesh Stack list | Preset form |
| Groups | Graph-owned | MaterialX node graphs | A stretch of the chain (folder in the list) | A stretch of the chain |
| Exists today as a graph | Yes | Yes | No | No |

---

## 8. Open questions

Decided (Sylvain, 2026-12-13): Q21 one chain per mesh item for now; Q22 Symmetry and Work Plane on the chain with a reach band; Q23 one shared set of value nodes; Q24 Tool domain as a form first; Q25 Bake into Base Mesh, plus a proposed Stash step; Q26 rig channels drive mesh steps, rig evaluated first, the Mesh domain owns the wire.
