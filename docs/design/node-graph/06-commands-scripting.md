# Node graphs: commands and scripting

**Draft 15, 2026-12-14** (graph.openLevel, Jason; group A decided by Jason: Q27, Q28, Q29, Q31; Q30 settled; nodegraph port commands; graph.zoom; graph.pin; every button is a command; graph.delete on reference nodes; reparent details; groups; targets; channel mapping; orientation and display). Part of the node graph specification. Pages 02 to
05 say what a node graph is and what the user does with it. This page says
which **commands** carry out every one of those rules, how they name
levels, nodes, ports and wires, what the **query** returns, and how
scripts, macros and the MCP bridge use them. Rules continue the
numbering, **NG-350 to NG-449**.

Built from the command registry on upstream `main` (2026-12-12): today the
rig has about 45 `operandi.rig.*` commands and the material board 9
`operandi.nodes.*` commands; the Mesh Stack has its own (`meshop.*`) and
tool presets start with `tool.set <id> on`. Written without Jason's
private specs; where they disagree, the specs win until we've talked. All
command names here are *provisional*.

---

## 1. Ground rules

- **NG-350** **Every rule that changes something has a command** (NG-60,
  UIC-160/161). Canvas gestures, menus, keys, Properties, scripts and the
  MCP bridge all go through these commands; there's no second path.
- **NG-351** **Commands run headless.** They live in core, take the scene
  and their arguments, and need no window, canvas or GPU. The canvas only
  turns gestures into command lines.
- **NG-352** **Every command has a class** (UIC-225): data and layout
  edits are **undoable**; view, page switching, graph selection and copy
  are **UI**; the query is **quiet**.
- **NG-353** **Recorded lines carry explicit values** (NG-61, UIC-224):
  `split:true`, never "toggle"; final positions, never mouse moves; the
  resulting key of a node that was added. Replaying a recorded line gives
  the same result on the same scene. The **gesture's command is
  recorded**: the reference name map's name where it has one, otherwise
  the `graph.*` name, with the domain command it runs shown under it as a
  sub-command (Jason, 2026-12-13, Q29).
- **NG-354** **One gesture, one undo step** (NG-141). A gesture that
  needs several commands (add from a wire = add + connect; delete a
  selection = disconnect + delete) runs them as **one compound command**
  with the lines as sub-commands (UIC-227).
- **NG-355** **A refused command changes nothing** and returns the same
  reason text the canvas shows (NG-34, NG-143). Scripts can read it.
- **NG-356** **Results depend only on the scene and the arguments**
  ("keep the door open for scene meaning", CODE_REVIEW.md). Commands never
  read the canvas's view, the pointer or the graph selection; a gesture
  that uses them (paste at the pointer) puts the resolved values in the
  line.
- **NG-357** **Every button is a command** (Sylvain, 2026-12-13). Every
  toolbar button, toggle, menu entry and panel button in a node graph
  runs a `graph.*` command (section 3.6 lists them), never code of its
  own. So any of them can be bound to a key, a menu, a pie, a toolbar of
  the user's or a macro through the Input Map (UIC-160/161), and scripts
  and the MCP bridge can run it.
- **NG-358** **Bindings fill in the obvious arguments.** A command run
  from a key or a button may leave out the level and page (the current
  ones), the nodes (the graph selection) and an on/off value (`toggle`).
  The binding layer resolves them **before** the command runs, so the
  command itself still reads only the scene and its arguments (NG-356)
  and the recorded line carries explicit values (NG-353).
- **NG-359** **Undo and Redo are the app's own commands**, not graph
  commands: the graph's steps go on the app's one undo stack (NG-141), so
  the app's Undo and Redo keys and buttons cover them.

## 2. Addresses

- **NG-360** **Level**: `<domain>:<id>`, stable while the thing exists.

  | Domain | Level address | Example |
  |---|---|---|
  | Rigging | `rig` | `rig` |
  | Materials | `material:<group item id>`, `mtlx:<graph id>`, `rendered:<group item id>` | `material:42` |
  | Mesh | `stack:<mesh item id>` | `stack:17` |
  | Tool | `preset:<preset id>` | `preset:xfrm.magnet` |

- **NG-361** **Page**: `<level>/<page name>`; every level has a default
  page, named **"Workspace"** on every level, as the rig Schematic names
  it today (Jason, 2026-12-13, Q31).
- **NG-362** **Node**: its key (NG-10), `<kind>:<id>`, unique within its
  level: `item:12`, `piece:7`, `layer:3`, `free:noise1`, `step:4`,
  `selection:9`, `falloff:11`, `layer:falloff`, `tool`, `group:2`. A
  node's key doesn't say which group it's in; the query does (NG-53).
- **NG-362a** **By name too** (Sylvain, 2026-12-13, Q30). Wherever a command
  takes a node, a script may write `name:"Camera 1"` instead of the key.
  A name that matches no node, or several, is refused with the list of
  matching keys. Recorded lines and copied text always write **keys**, so
  replaying them never depends on names.
- **NG-363** **Port**: `<node>.<port>` and, for a component (NG-29),
  `<node>.<port>.<component>`: `item:12.pos.y`, `piece:7.out`,
  `item:12.world.translation.x`.
- **NG-364** **Wire**: `<from port>><to port>`, written in arguments as
  `from:<port> to:<port>`. A wire has no id of its own: an input takes at
  most one wire (NG-23), so its input port names it.
- **NG-365** **Group ports** are addressed like node ports,
  `group:2.<port>`, the same from inside and outside. A wire from a group
  input to a member is `from:group:2.height to:piece:7.a`; one from a
  member to a group output is `from:piece:7.out to:group:2.result`
  (NG-54).

## 3. The commands

One shared set, `graph.*`, for every domain. Each domain implements them
on its own data (NG-62); a domain that doesn't support one refuses it with
a reason. *Provisional names*; they follow the reference name map where it
has an entry (AGENTS.md, COMMAND_NAMES.md).

### 3.1 Reading

| Command | Arguments | Class | Rules |
|---|---|---|---|
| `graph.levels` | (none) | quiet | NG-50 |
| `graph.query` | `level`, optional `page`, `nodes` | quiet | NG-63, section 4 |
| `graph.kinds` | `level` | quiet | NG-170: the kinds the Add menu lists, with ports and types |
| `graph.types` | `level` | quiet | NG-21, NG-21a/b: types, components, what connects to what |
| `graph.canConnect` | `level`, `from`, `to` | quiet | NG-22, NG-32, NG-34: yes, or the reason |

### 3.2 Data edits (undoable)

| Command | Arguments | Rules |
|---|---|---|
| `graph.add` | `level`, `kind` or `target`, optional `page`, `along`, `across`, `name` | NG-170..175. `target:item:13` makes a reference node (NG-12, NG-174). Returns the new key. |
| `graph.delete` | `level`, `nodes` | NG-200, NG-203, NG-204. On a reference node it deletes the node only, never its target (NG-12). |
| `graph.connect` | `level`, `from`, `to` | NG-180..187, NG-29a, NG-31 |
| `graph.reorder` | `level`, `to` (an array input), `from:N`, `at:N` | NG-31a, NG-110a: moves one wire of an array input to another place |
| `graph.disconnect` | `level`, `to` | NG-184 |
| `graph.set` | `level`, `port` (an input), `value` | NG-24, NG-220: an input's own value. On a channel port it runs the same channel edit as Properties (NG-16), so the record shows that line. |
| `graph.setting` | `level`, `node`, `name`, `value` | NG-221, NG-223: a node setting (Math operation, Expression formula) |
| `graph.paste` | `level`, `page`, `along`, `across`, `data` | NG-213, NG-214. `data` is the text `graph.copy` returned. |
| `graph.enable` | `level`, `node`, `on` | NG-286 |
| `graph.map` | `level`, `node`, `channel`, `as` (input, output, none) | NG-17..17d, NG-176..179. Data edit, not layout (NG-17a): `as:none` on a wired channel removes its wire and says so. |

### 3.3 Layout (undoable, NG-40)

| Command | Arguments | Rules |
|---|---|---|
| `graph.place` | `level`, `page`, `nodes`, `along`, `across` (one pair per node) | NG-210, NG-174, NG-40a |
| `graph.pin` | `level`, `page`, `nodes`, `on` (true, false, toggle) | NG-212e: pinned nodes stay where they are when you Arrange. |
| `graph.pinSelection` | none | NG-212e: P over a Schematic; runs `graph.pin on:toggle` for the selected nodes on the panel last used (built, 2026-12-17). |
| `graph.arrange` | `level`, `page`, optional `nodes` | NG-212..212d: columns by depth, fewer crossings, groups as blocks; `nodes` (the selection) arranges only those, centred where they were. Returns the crossings before and after. |
| `graph.removeFromPage` | `level`, `page`, `nodes` | NG-201 |
| `graph.hide` | `level`, `page`, `nodes`, `hidden` | NG-202 |
| `graph.split` | `level`, `page`, `port`, `split` (true/false), optional `all` | NG-28, NG-190, NG-191 |
| `graph.display` | `level`, `page`, `display` (compact, expanded, toggle), optional `node` | NG-75, NG-157. Without `nodes` it sets the page default (one undo step). With `node` it expands or shrinks that node (NG-76a: the double-click); expanding one shrinks any other, since only one is expanded at a time. Saved with the page, not an undo step. |
| `graph.pinSide` | `level`, `page`, `port`, `side` (auto, left, right, top, bottom) | NG-77 (Q44, decided). Refuses a side against the flow (Q45). |
| `graph.pageAdd` / `graph.pageRename` / `graph.pageRemove` | `level`, `page`, `name` | NG-154 |

### 3.3a Groups (undoable)

| Command | Arguments | Rules |
|---|---|---|
| `graph.group` | `level`, `nodes`, optional `name` | NG-59, NG-215. Returns the group key and the ports it made. |
| `graph.ungroup` | `level`, `group` | NG-59, NG-215 |
| `graph.groupRename` | `level`, `group`, `name` | NG-53 |
| `graph.groupOpen` | `level`, `page`, `group`, `open` (true, false, toggle) | NG-127a: close or open in place. Page layout (NG-40). |
| `graph.groupPortAdd` | `level`, `group`, `side` (in/out), `name`, `type`, optional `index` | NG-54, NG-217 |
| `graph.groupPortEdit` | `level`, `group`, `port`, optional `name`, `index` | NG-217 |
| `graph.groupPortRemove` | `level`, `group`, `port` | NG-217 |
| `graph.ngPortAdd` | `level`, `from` (an output), `name`, `scope:local\|global`, `along`, `across` | NG-64, NG-188: makes the port and its receiving instance, and connects it |
| `graph.ngPortPlace` | `level`, `port` (name), `to` (an input, optional), `along`, `across` | NG-65, NG-189: places a giving instance, and connects it if `to` is given |
| `graph.ngPortEdit` | `level`, `port`, `name`, `scope` | NG-64, NG-66 |
| `graph.ngPortRemove` | `level`, `port`, optional `instance` | NG-69: one instance, or the whole port with its wires |
| `graph.reparent` | `level`, `nodes`, `parent` (a group or `top`) | NG-59b, NG-218. Reroutes wires through ports, reusing a port that already carries the value; removes ports left without wires and a group left empty. Returns the ports made and removed. Recorded after the `graph.place` of the same drag, in the same undo step. |

`graph.connect` refuses ends out of scope (NG-55); `graph.set` on a group
input sets its own value (NG-56).

### 3.4 View and selection (UI, never undo steps)

| Command | Arguments | Rules |
|---|---|---|
| `graph.openLevel` | `level`, optional `page`, `frame` (nodes) | NG-153, NG-230. Not `graph.open`: that name belongs to the animation Graph Editor (Jason, 2026-12-14, #1283). The app's command is `operandi.graph.openLevel` (One Schematic step 5A, #1323). |
| `graph.fit` | `selected` (true/false) | NG-152 |
| `graph.orientation` | `value` (horizontal, vertical, toggle, default), `scope` (level, or a domain name) | NG-44, NG-156: with `scope:level` (the default) sets or clears this nodegraph's override, saved in the scene, one undo step; with a domain name sets that domain's default in the user's preferences |
| `graph.portSides` | `value` (free, fixed, toggle) | NG-77: free sides on compact nodes, or always the orientation's sides. User preference. |
| `graph.dotColours` | `value` (type, direction, toggle) | NG-110: dots coloured by type or by direction. User preference. |
| `graph.tool` | `value` (box, lasso, cut) | NG-162, NG-184a: what a left-drag on empty space does. Box and lasso select; `cut` draws the cut line, so a trackpad user can bind it to a key. Back to the selection tool after one cut. |
| `graph.minimap` | `on` (true, false, toggle), optional `at` (x, y in the canvas), `size` (w×h) | NG-135a, NG-152a. User preference: shown or not, where, and how big. |
| `graph.portLinks on:true\|false\|toggle` | NG-127d: shows or hides the background links between a nodegraph port's instances; view setting, not an undo step |
| `graph.arrangeSafeZone` | `value` (canvas units) | NG-212f: the smallest gap Arrange leaves between nodes; a user preference, not saved in the scene, not an undo step |
| `graph.showValues` | `workspace` (the page), `on` (true, false, toggle) | NG-137: labels the live value beside every connected port; saved with the page, one undo step (provisional) |
| `graph.noteAdd` / `graph.noteEdit` / `graph.noteRemove` | `level`, `page`, `at`, `text`, `size` | NG-135b, NG-184c: layout only, one undo step each |
| `graph.elbowAdd` / `graph.elbowMove` / `graph.elbowRemove` | `level`, `page`, `wire`, `index`, `at` | NG-135c, NG-184b: layout only, one undo step each |
| `graph.zoom` | `value` (10%..300%), optional `at` (a canvas point) | NG-151: what the wheel, Alt+Shift+drag and the zoom readout record. View, never an undo step. |
| `graph.centerView` | `center` (x, y on the page) | NG-150, NG-152a: what panning and a minimap click record. (`graph.view` already belongs to the Graph Editor.) |
| `graph.select` | `level`, `nodes`, `groups`, `wires`, `mode` (set, add, remove) | NG-160..163: a group in `groups` brings all its members; nodegraph port instances are given in `nodes` |
| `graph.copy` | `level`, `nodes` | NG-213: returns the text `graph.paste` takes |
| `graph.find` | `level`, `text` | NG-155 |

### 3.5 Domain bridges (undoable)

| Command | Arguments | Rules |
|---|---|---|
| `graph.keepAsStep` | `item` (mesh), `tool`, values | NG-301 |
| `graph.presetFromStep` | `level` (a stack), `node`, `id`, `label` | NG-301 |
| `graph.bakeToBase` | `level` (a stack), `node` (the last step to bake) | NG-288: bakes that step and every step before it into the Base Mesh; one undo step |
| `graph.stash` | `level`, `node`, `action` (store, update, clear) | NG-288a (*proposed*): stores the incoming mesh in a Stash step |

### 3.6 Every button and its command (NG-357)

The node graph's buttons, toggles and panel actions, as drawn in the
mockup, with the command each runs.

| Button or action | Command |
|---|---|
| Orientation: Horizontal / Vertical | `graph.orientation value:horizontal` / `vertical` |
| Nodes: Compact / Expanded (page) | `graph.display display:compact` / `expanded` |
| Double-click a node (expand / shrink) | `graph.display node:… display:toggle` |
| Sides: Free / Fixed | `graph.portSides value:free` / `fixed` |
| Dots: By type / By direction | `graph.dotColours value:type` / `direction` |
| Select: Box / Lasso | `graph.tool value:box` / `lasso` |
| Cut line (middle-drag, or X then drag) | gesture: `graph.disconnect` per wire, one step. Key X: `graph.tool value:cut` |
| Minimap button, minimap ✕ | `graph.minimap on:toggle` / `on:false` |
| Port links button | `graph.portLinks on:toggle` |
| Show values button | `graph.showValues on:toggle` |
| Safe zone menu (next to Arrange) | `graph.arrangeSafeZone value:…` |
| Orientation: Use domain default | `graph.orientation value:default` |
| Drag the minimap's title strip / corner | `graph.minimap at:…` / `size:…` |
| Click or drag in the minimap | `graph.centerView center:…` |
| Mouse wheel, Alt+Shift+drag | `graph.zoom value:… at:…` |
| Zoom readout (click for 100%) | `graph.zoom value:100%` |
| Undo / Redo | the app's Undo / Redo (NG-359) |
| Arrange | `graph.arrange` |
| Pin / Unpin (P, panel button) | `graph.pin on:toggle` |
| Fit All / Fit Selected | `graph.fit selected:false` / `true` |
| Delete | `graph.delete` (or `graph.disconnect` with a wire selected) |
| Group (button, Cmd+G) / Ungroup | `graph.group` / `graph.ungroup` |
| Group tab ▾ / ▸, double-click a closed group | `graph.groupOpen open:toggle` |
| Group name field | `graph.groupRename` |
| Group port ✕ (panel, or next to an unused port's label, NG-128a) | `graph.groupPortRemove` |
| Drop a wire on a group's + slot | `graph.groupPortAdd` + `graph.connect`, one step |
| Mapping row: channel, In / Out, + Add port, ✕ | `graph.map` |
| Math operation | `graph.setting name:operation` |
| Disconnect (wire selected) | `graph.disconnect` |
| Scene items: Add node | `graph.add target:…` |

The mockup's Reset button only restarts the mockup; it isn't part of the
spec.

## 4. The query

- **NG-370** `graph.query` returns JSON built from the **same code the
  canvas draws from**, so a script sees exactly what the user sees.
- **NG-371** It returns, for the level (and page if given):
  ```json
  {
    "level": "rig",
    "domain": "rigging",
    "readOnly": false,
    "page": "rig/Workspace",
    "display": "expanded",
    "nodes": [
      {
        "key": "piece:7", "kind": "math", "name": "Math",
        "target": "piece:7",
        "stored": true, "locked": false, "state": ["enabled"],
        "settings": { "operation": "multiply" },
        "inputs": [
          { "name": "a", "type": "number", "bind": "channel", "channel": "piece:7.a", "fixed": true,
            "value": 0, "driven": true },
          { "name": "b", "type": "number", "bind": "channel", "channel": "piece:7.b",
            "value": 24.26, "driven": true }
        ],
        "outputs": [ { "name": "out", "type": "number", "bind": "channel", "channel": "piece:7.out" } ],
        "unmappedChannels": 0,
        "parent": "top",
        "layout": { "along": 320, "across": 80, "hidden": false, "split": [],
                    "pinnedSides": {} }
      }
    ],
    "wires": [
      { "from": "item:3.pos.x", "to": "piece:7.a", "locked": false },
      { "from": "piece:7.out", "to": "item:12.pos.y", "locked": false }
    ],
    "groups": [
      { "key": "group:2", "name": "Left Arm", "parent": "top",
        "inputs": [ { "name": "height", "type": "number", "value": 1.0 } ],
        "outputs": [ { "name": "result", "type": "vector3" } ] }
    ],
    "stubs": [ { "port": "item:12.rot", "otherPage": "rig/Arms" } ],
    "refusals": []
  }
  ```
- **NG-371a** Each port says what it's **bound to** (NG-15): `"bind":
  "channel"` with the channel address, or `"bind": "domain"` with what it
  carries (`"carries": "mesh"`). `value` is the own value; a driven
  port's evaluated value is under `live` when asked for (`live:true`),
  never mixed with it (NG-18).
- **NG-372** `nodes:` limits the reply to some nodes and their wires, for
  big levels. Without a page the reply has every node of the level and
  no layout.
- **NG-373** Broken nodes (NG-100) carry a `reason`. Unknown kinds (NG-13)
  keep their saved data under `raw` so a script can still read it.

## 5. Today's commands

- **NG-380** The existing commands **stay working**. Each one either
  becomes the domain's implementation of a `graph.*` command, or stays as
  a deprecated alias in `command_names.rs` that runs the `graph.*` line,
  so old scripts and macros keep running. One **shared `graph.*` set**
  serves every domain (Jason, 2026-12-13, Q27). Where Jason's reference name
  map already names an action, **his name wins** and `graph.*` adapts;
  only actions it doesn't cover get `graph.*` names (Jason, 2026-12-13, Q28). The domain-specific commands
  with no graph meaning (rig bake, user channels, parent) stay as they
  are.

| Today | Becomes |
|---|---|
| `operandi.rig.schematic` | `graph.query level:rig` |
| `operandi.rig.modifierAdd`, `linkAdd` | `graph.add level:rig kind:…` |
| `operandi.rig.modifierSet` (wiring) | `graph.connect` |
| `operandi.rig.modifierSet` (settings) | `graph.setting` |
| `operandi.rig.unwire`, `linkRemove` | `graph.disconnect` |
| `operandi.rig.remove` (a piece) | `graph.delete` |
| `operandi.rig.schematicPlace` | `graph.place` |
| `operandi.rig.schematicChannels` | `graph.map` (and `graph.place` for items not on the page yet) |
| `operandi.rig.schematicRemove` | `graph.removeFromPage` |
| `operandi.rig.schematicArrange` | `graph.arrange` |
| `operandi.rig.workspaceAdd`, `Rename`, `Remove` | `graph.pageAdd`, `pageRename`, `pageRemove` |
| `operandi.nodes.add` | `graph.add level:material:…` |
| `operandi.nodes.connect`, `disconnect` | `graph.connect`, `graph.disconnect` |
| `operandi.nodes.delete` | `graph.delete` |
| `operandi.nodes.hide`, `show`, `showAll` | `graph.hide` |
| `operandi.nodes.move` | `graph.place` |
| `operandi.nodes.setValue` | `graph.set` |
| `meshop.create`, Mesh Stack row edits | `graph.add level:stack:…`, `graph.connect` (reorder) |
| `meshop.falloffAdd`, `falloffLink`, `falloffUnlink` | `graph.add` / `graph.connect` / `graph.disconnect` on a stack level |
| `tool.set <id> on` | unchanged: starts a preset; editing it is `graph.*` on `preset:<id>` |

## 6. Scripting, macros and the MCP bridge

- **NG-390** **Python and the command line** use the same lines. A rig
  driven by a Math node, as a script:
  ```text
  graph.add level:rig kind:math along:320 across:80          → piece:7
  graph.setting level:rig node:piece:7 name:operation value:multiply
  graph.connect level:rig from:item:3.pos.x to:piece:7.a
  graph.connect level:rig from:item:3.X to:piece:7.b
  graph.connect level:rig from:piece:7.out to:item:12.pos.y
  ```
- **NG-390a** The camera example: map the camera's position as an input
  and its rotation as an output, then use them:
  ```text
  graph.map level:rig node:item:5 channel:pos as:input
  graph.map level:rig node:item:5 channel:rot as:output
  graph.connect level:rig from:item:8.pos to:item:5.pos
  graph.connect level:rig from:item:5.rot to:piece:9.a
  ```
- **NG-391** **Macros** record canvas gestures as these lines (NG-353),
  so a recorded macro replays on another scene when the keys it names
  exist there, and refuses with a reason when they don't.
- **NG-392** **The MCP bridge** exposes `graph.query`, `graph.kinds`,
  `graph.types` and `graph.canConnect` as read tools, and the edits
  through `command_run`, so an agent can read a graph, check a connect
  and then make it, one undo step each.
- **NG-393** **Paste between files** (page 04, NG-213a): `graph.copy`
  returns the selection as text (these same lines, with keys made local),
  so the system clipboard carries it between scenes.

## 7. Tests

- **NG-400** Every undoable `graph.*` command is covered by the
  command contract test (undo, redo and save/reopen agree) the day it
  lands, for every domain that supports it.
- **NG-401** **Gesture = command.** For each gesture on page 04, a test
  drives the canvas (as `node_canvas` tests already do), records the
  line, replays it on a fresh copy of the scene and checks both scenes
  match.
- **NG-402** **Query = canvas.** A test checks that what `graph.query`
  returns and what the canvas model draws come from the same build
  (same nodes, ports, types, wires and stubs).
- **NG-403** **Refusals are the same everywhere.** For each refusal
  rule (types, loops, locked, read only, missing kind), the canvas, the
  command and `graph.canConnect` return the same reason text.

---

## 8. Open questions

All decided; Jason settled the group A questions on commands (Q27, Q28,
Q29, Q31) on 2026-12-13.
