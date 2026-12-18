<!-- help-ids: ; template: concept ; since: 0.1.0 -->
<!-- Written by crates/operandi-app/src/commands/guide_python_tests.rs from crates/operandi-python/src/operandi.py and the command registry. Don't edit by hand: run OPERANDI_BLESS_GUIDE=1 scripts/check-fast.sh guide_python -->
# Python reference

This page lists everything the `operandi` module offers, the commands a script can ask questions with, and the commands that run scripts. It is made from Operandi's own code, so it matches the version it came with. For how to run a script, see [Python scripting](python.md).

## The `operandi` module

`import operandi` in a script file. In the **Script Console** it is already imported.

### `CommandError` (exception)

A command refused or failed; the message is the command's own.

### `operandi.run(command, check=True, **args)`

Runs a command line, e.g. run("operandi.time.set frame:12") or run("operandi.time.set", frame=12).

Returns True, or the command's answer text for a line that answers. A command that refuses or fails raises CommandError with its own message; with check=False it returns False instead.

### `operandi.query(command, **args)`

Runs a query (it changes nothing) and returns its answer: a Python value for a JSON answer, else the text. Raises CommandError when the line isn't a query or the query fails.

### `with operandi.undo_group(name="Script"):`

Every undo step the block makes becomes one, named name. Groups nest: only the outermost one makes the step.

### `operandi.mesh_get(item=None, flat=False)`

A mesh item's points and polygons (item space, metres) as {"item", "points", "polygons"}. points is a list of (x, y, z), or with flat=True one memoryview of doubles x0, y0, z0, x1, ...

### `operandi.mesh_set(points, polygons=None, item=None, materials=None, parts=None, kinds=None, uvs=None, weights=None, colors=None, morphs=None, creases=None)`

Sets a mesh item's points, and its polygons when given, as one undo step. points: a list of (x, y, z), or any buffer of doubles (array("d"), a memoryview) holding x0, y0, z0, x1, ... polygons: lists of point indices. Points alone must keep the point count.

Per-polygon data, in the same step and the same shapes as a Python Mesh Op's Mesh: materials and parts (one name or None per polygon; a None material is Default, or the polygon's own when only points are given; a None part is no part; each new material tag shows in the Shader Tree), kinds ("face", "subdiv", "curve" ... per polygon), uvs ({map name: per polygon a list of (u, v) per corner, or None}), weights / colors / morphs ({map name: {point index: value}}) and creases ([(a, b, weight), ...]). Each one given replaces what the mesh had of that kind.

### `operandi.put_items(entries, label="Put Items", instances=False)`

Creates and changes many items as one undo step and returns their ids, in order. Much faster than one command per item for a bridge bringing a whole file in. Each entry is a dict: item (an id to change; left out makes a new item), kind ("mesh" or "group"), name, parent (an id, or "root"), parent_entry (the index of an earlier or later entry in this list), points and polygons (as for mesh_set), or weld instead of them: {"positions": x, y, z per loop corner as array("f"), "indices": array("i"), "faces": array("i") face id per loop (left out: triangles), "scale": 1.0, "z_up_to_y_up": False}, welded into shared points by Operandi; material (every polygon's material tag), tags ({type: value}; "" removes), visible, position, rotation (radians, XYZ order) and scale ([x, y, z] each), instance_of (a mesh item's id) or instance_of_entry (an entry's index): the item becomes a Mesh Instance showing that mesh; mesh_from or mesh_from_entry instead: it gets its own copy of that mesh (normals, hard edges, UVs), which later edits don't share. instances=True finds copies among the entries' meshes (the same polygons, the points turned, moved, scaled or mirrored) and makes them instances of the first, placed by position, rotation and scale. Any problem refuses the whole call.

### `operandi.cloud_set(points, rotations=None, scales=None, item=None)`

Makes mesh item `item` (default the active item) a points-only cloud for Replicators, as one undo step: points (x, y, z) place the copies, rotations (x, y, z angles in radians, as item rotations) and scales ((x, y, z), or one number for a uniform scale) give each copy its own turn and size, one per point. Point a Replicator's Point Source at the item to place copies there; rewriting a cloud with as many points keeps each copy's random values.

### `operandi.import_file(path)`

Adds the meshes of an interchange file (OBJ, STL, glTF/GLB, PLY, FBX, Alembic, 3MF, USD ...) to the open scene as one undo step, as File > Import does but without a dialog, and returns the new items' ids. The new items become the item selection.

### `operandi.export_file(path, format=None)`

Writes the scene to an interchange file as File > Export does (the format from format, e.g. "obj", "glb", "fbx", "usd", or from the file's extension). The document keeps its own file name and saved state.

### `operandi.select_items(ids, mode="set")`

Selects items by id for Merge Meshes, Parent to Group Locator or Delete: mode "set" makes them the item selection (the first one primary), "add" adds them, "remove" takes them out, "toggle" flips each. One step for the whole list.

### `operandi.create_item(type, name=None, parent=None, position=None, rotation=None, scale=None)`

Adds an item of `type` (a key from command_help item.create, e.g. "mesh", "locator", "camera", "light.area") and returns its id, as one undo step: named `name`, under `parent` (an item id; None: the scene root) and with its local position (m), rotation (radians, XYZ) and scale given as (x, y, z). The new item is selected, as Add Item leaves it.

### `operandi.undo(steps=1)`

Undoes the last step (or `steps` steps), as Edit > Undo does. Returns True; raises CommandError when there is nothing to undo.

### `operandi.redo(steps=1)`

Redoes the last undone step (or `steps` steps), as Edit > Redo. Returns True; raises CommandError when there is nothing to redo.

### `operandi.set_time(frame)`

Goes to a frame (not an undo step).

### `operandi.set_channel(item, name, value)`

Sets an item channel such as pos.Y, rot.X or scl.Z (one undo step; Auto Key keys it when on).

### `operandi.set_key(item, *names)`

Keys the named channels of item at the current time.

### `operandi.items(tag=None, value=None)`

Every item as a dict: id, name, kind, parent, visible, selected, tags. With tag, only items that have a tag of that type (with value, that value).

### `operandi.tag(item, kind)`

The item's tag of type kind ("" when it has none).

### `operandi.tags(item)`

Every tag of the item as {type: value}: its key/value metadata (set with set_tag, found with items(tag=..., value=...)).

### `operandi.set_tag(item, kind, value)`

Sets the item's tag of type kind; "" removes it (one undo step).

### `operandi.scene_snapshot(geometry=None, time=None, lxo=False, transforms=False, matrices=None)`

The evaluated scene for a bridge to an outside renderer, as a dict: time, render size, render camera, every mesh (id, name, parent, visible, world, revision), materials by tag, lights, Replicators as scatters and the environment. geometry: mesh ids (or "all") whose points, polygons, tags, UVs and normals come too. time: seconds, the scene at that moment (the document doesn't move). lxo: True adds "lxo", the records an LXO import kept for kits (plug-in materials, node graphs and settings). matrices: which scatters carry their copies' world rows: None or "all" (every one), "none", or scatter ids. Every scatter has a count and a revision, so a bridge that polls asks for rows only when one changed. transforms: True answers only where things are (camera, lights, meshes' id, visible and world), cheap enough for every tick.

### `operandi.view_camera()`

The active 3D view's eye, in the shape scene_snapshot() gives the render camera (world rows, horizontal fov, projection, ortho_width), with the view's aspect, size and name: for a bridge whose renderer follows the viewport. Only the app answers it.

### `operandi.post(fn, label="Kit", kit=None)`

Runs fn() on Operandi's turn, as its own undo step named label. Any thread may post (a socket thread, a timer); fn itself may call everything in this module. Inside a kit's code kit= is known.

### `operandi.kit_draw(item, shader=None, params=None, bounds=None, hide_box=False, kit=None)`

Draws kit item `item` in the 3D view as a ray marched surface (docs/guide/src/kits/drawing.md). shader: WGSL defining kit_map(p) -> vec4 (distance, then linear RGB) and kit_dist(p) -> f32 in the item's space, reading kit_params (vec4s); params: its numbers (a multiple of 4); bounds: ((x0, y0, z0), (x1, y1, z1)), the box that is marched; hide_box: don't draw the item's box. With params alone, only the numbers change (no recompile); with nothing, it stops drawing. Not an undo step, never saved. Only the kit's own items. Answers the shader's compile problem (None while there is none).

### `operandi.kit_draw_status(item, kit=None)`

The compile problem of kit item `item`'s drawing shader, or None (also None before the view has drawn it once).

### `operandi.every(seconds, fn, label="Kit", kit=None)`

Calls fn() every `seconds` (at least 0.05) on Operandi's turn, each call its own undo step named label. Returns a Timer; a kit's timers stop when it is turned off.

### `operandi.panel_set(panel, key, value)`

Sets a value of a kit's panel ([[panel]] in kit.toml); key "status" sets its status line ("Connected"). panel is "<kit>.<panel>", or just the panel's id inside the kit's own code.

### `operandi.panel_choices(panel, key, names)`

Gives choice value key of a kit's panel the names in the list names (a renderer's passes, a colour config's views); the chosen one stays when it is still there.

### `operandi.panel_hide(panel, keys)`

Shows every value of a kit's panel but the ones in the list keys (a renderer's settings of another kernel); hidden values keep their values. An empty list shows them all.

### `operandi.panel_get(panel, key=None)`

A value of a kit's panel (a number, True/False, a choice's index or text); "status" is its status line. Without key, every value as a dict.

## Queries

These commands answer a question and change nothing. Ask them with `operandi.query(...)`; a JSON answer comes back as Python lists and dictionaries. `item.channel` and `transform.channel` are queries only when `value` is `"?"`.

| Command | What it answers | Example |
|---|---|---|
| `item.channel` | Sets (or with ? reads) one channel of an item or shader layer; one undo step. Channel names are Operandi's own for now. | `item.channel intensity ?` |
| `operandi.acs.bindMap` | Reads a mesh's bind map as JSON: each joint of the rig and the weight map Bind from Maps would give it. | `operandi.acs.bindMap` |
| `operandi.acs.query` | Reads the scene's character rigs as JSON: context, options, modules, guides, joints, controllers, the spline spine's items, controller spaces, bound meshes and retargeting. | `operandi.acs.query` |
| `operandi.anim.query` | Reads the scene's time settings, playback, pending edits, markers and animated channels with their keys and values, as JSON. | `operandi.anim.query frames:0,12,24` |
| `operandi.cage.query` | Reads every Cage Deformer step as JSON: its cage, strength and binding. | `operandi.cage.query` |
| `operandi.channel.state` | Reads keyable channels' values and states (static, animated, key, edited, driven, driver), as JSON: an item's, a shader layer's or the listed ones. | `operandi.channel.state item:3` |
| `operandi.curveDeformer.query` | Reads every curve deformer step and where its curve comes from, as JSON. | `operandi.curveDeformer.query` |
| `operandi.eval.graph` | Reads the scene's evaluation graph (who reads whom: time, channels, fields, transforms, shown meshes) as JSON nodes and edges (the Schematic's data). | `operandi.eval.graph` |
| `operandi.graph.canConnect` | Says whether an output port can be wired to an input port, and why not (node graph 1.9, NG-22, NG-34). | `operandi.graph.canConnect from:item:3.pos.X to:piece:7.a` |
| `operandi.graph.groups` | Reads the rig level's groups and their ports as JSON (node graph, NG-53, NG-54). | `operandi.graph.groups` |
| `operandi.graph.kinds` | Reads the kinds of node a level's Add menu makes, with their ports and types, as JSON (node graph 1.9, NG-170). | `operandi.graph.kinds level:rig` |
| `operandi.graph.levels` | Reads the node graph levels and their pages as JSON (node graph 1.9, NG-50). | `operandi.graph.levels` |
| `operandi.graph.ngPorts` | Reads the rig level's nodegraph ports as JSON (node graph, NG-64). | `operandi.graph.ngPorts` |
| `operandi.graph.query` | Reads a level's nodes, ports, wires, groups and stubs as JSON, built from what the canvas draws (node graph 1.9, NG-370..373). | `operandi.graph.query level:rig page:rig/Workspace` |
| `operandi.graph.types` | Reads the node graph's port types, their components and what each connects to, as JSON (node graph 1.9, NG-21). | `operandi.graph.types` |
| `operandi.ik.jointQuery` | Reads a joint's IK settings and limits as JSON (angles in degrees). | `operandi.ik.jointQuery joint:4` |
| `operandi.ik.query` | Reads IK solvers as JSON: chain joints' solved positions and rotations at a time, goal, pole, and whether the goal is met. | `operandi.ik.query` |
| `operandi.item.list` | Reads every item (id, name, kind, parent, visible, selected, tags) as JSON; tag: (and value:) keep only the items with that tag. | `operandi.item.list tag:PLID` |
| `operandi.kit.check` | Reads a kit written for the reference app (path: folder or .zip) without running anything and reports each part: works, partly, not yet (with the step) or never, where it came from, and the command names it uses that Operandi doesn't have. format:json gives the same report as JSON. | `operandi.kit.check path:/nonexistent/reference_kit` |
| `operandi.kit.panelGet` | Reads a kit panel's values as JSON (panel:&lt;kit>.&lt;panel>, key: for one value; status is its status line). | `operandi.kit.panelGet panel:command_macro.pair key:status` |
| `operandi.multires.query` | Reads the active mesh's multiresolution levels as JSON. | `operandi.multires.query` |
| `operandi.muscle.query` | Reads the scene's muscles and the meshes that ride them as JSON: values, length, fatness and radius now. | `operandi.muscle.query` |
| `operandi.physics.events` | Reads what happened in the simulated frames: impacts and broken constraints, as JSON. | `operandi.physics.events minImpulse:50` |
| `operandi.physics.query` | Reads every Dynamics Solver and physics body, with the cache's state, as JSON. | `operandi.physics.query` |
| `operandi.render.renderers` | Lists the renderers the Renderer choice offers as JSON: id, label, kit, available on this computer, missing, outputs. | `operandi.render.renderers` |
| `operandi.render.snapshot` | Writes the render snapshot (ORS) the scene's renderer would read for the current frame (or frame:) into a folder, without rendering; for kit authors (docs/guide/src/kits/ors.md). Needs a render camera. | `operandi.render.snapshot path:/nonexistent/snapshot` |
| `operandi.rig.query` | Reads the rig pieces (all, or one item's) with their channels, inputs, outputs and state, and the item's evaluated world, driven channels and pivot, as JSON. | `operandi.rig.query` |
| `operandi.rig.schematic` | Reads the Schematic's nodes (items and rig pieces), their ports and wires as JSON. | `operandi.rig.schematic` |
| `operandi.rig.workspaces` | Reads the Schematic workspaces and their node places as JSON. | `operandi.rig.workspaces` |
| `operandi.scene.sample` | Reads chosen items' world matrices, and cameras' lenses and lights' values, on every frame of a range as JSON, for exporters that bake animation; the document's time doesn't move. | `operandi.scene.sample items:12,14 start:0 end:120` |
| `operandi.scene.snapshot` | Reads the evaluated scene for a bridge to an outside renderer as JSON: render size, render camera, shown meshes with world matrix and revision, materials by tag, environment, lights, Replicators as scatters, Render Outputs; geometry: adds points, polygons, tags, UVs and normals. | `operandi.scene.snapshot geometry:all` |
| `operandi.shader.tree` | Reads the Shader Tree's layers as JSON, top row first: id (layer), parent, depth, name, type, enable, library; a Material Group its tag_type and tag, a kit's material its kit kind. | `operandi.shader.tree` |
| `operandi.skel.query` | Reads the skeleton's joints as JSON: parent, children, first child, world position, bone length and axes. | `operandi.skel.query` |
| `operandi.skin.query` | Reads a bound mesh's skin as JSON: channels and joints; with vertex, its weights and deformed position at a time. | `operandi.skin.query vertex:0` |
| `operandi.weight.query` | Reads weight maps as JSON: the mesh's maps, one map's values, or every map's value at a point. | `operandi.weight.query vertex:0` |
| `transform.channel` | Sets (or with ? reads) one transform channel: pos.X/Y/Z, rot.X/Y/Z, scl.X/Y/Z, shearXY/XZ/YZ; one undo step. | `transform.channel name:scl.X value:2` |

## Script commands

The commands behind the **Script Console** and **System > Run Script…**. You can put them on a button or a menu like any other command. A script can't run these itself: a script can't start another script.

| Command | What it does |
|---|---|
| `operandi.python.console [open:toggle\|true\|false]` | Shows or hides the Script Console. |
| `operandi.python.run [code:text] [file:path]` | Runs Python: code:{...} or file:&lt;path.py>. The script is one undo step; its output goes to the Script Console. |
| `operandi.python.runScript` | Run Script…: chooses a .py file (starting in the Scripts folder) and runs it. |
| `operandi.python.stop` | Stops the running script (KeyboardInterrupt); Ctrl+C in the Script Console does the same. |

The bulk mesh write that `operandi.mesh_set` makes is also a command of its own, for the test bridge and typed lines:

| Command | What it does |
|---|---|
| `operandi.mesh.setData [item:integer] points:array [polygons:array] [materials:array] [parts:array] [kinds:array] [uvs:object] [weights:object] [colors:object] [morphs:object] [creases:array]` | Set Mesh Data: replaces a mesh item's points, and its polygons when given, as one undo step (scripts, K9). |
