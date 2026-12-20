# MCP bridge

Status: first slice built (2026-11-03). Crate `crates/operandi-mcp`.
Built into the app (Window > MCP Bridge) on 2026-11-03.

The bridge lets an agent drive Operandi headlessly over the Model Context
Protocol: read scene and mesh state, change the selection, run tools and
one-shot commands with parameters, and undo or redo. The research side can
then run one recipe in each application and compare results. Nothing in this
repo talks to Modo or compares against it; the comparison happens on the
research side.

## Shape

```
agent (MCP client)
   │  JSON-RPC 2.0, one message per line
   ▼
operandi-mcp  (sidecar binary)
   protocol.rs   initialize / ping / tools/list / tools/call
   bridge.rs     MCP tool → operandi_core::Command, scene → JSON
   ▼
operandi_core::Editor   (same dispatch, history and validation as the app)
```

Think of `Editor` as the hypervisor and the GUI as one management console:
the bridge is a second console on the same control plane, not a separate
modeling implementation. Every edit goes through `Editor::dispatch(Command)`,
so selection rules, symmetry, falloff, history labels and refusals are the
app's own.

Renderer kits can query `operandi.shader.tree` before editing an older scene.
The returned IDs include groups derived from its material tags. A new
`operandi.shader.addGroup` uses the first free numbered suffix starting at
` (2)` when the tag name is taken.

In `operandi.scene.snapshot`, `opacity_tex` is an optional direct opacity
image path (white is opaque). A Dissolve image, mask or cutout needs the
folded `opacity_osl` shader. A Dissolve image contributes one minus its value.

### Transport

The MCP **stdio** transport: the client launches `operandi-mcp`, writes one
JSON-RPC message per line on stdin, and reads responses from stdout.
Protocol revisions 2025-06-18, 2025-03-26 and 2024-11-05 are accepted;
an unknown request gets the newest. No async runtime and no new third-party
dependencies (only `serde_json` and `glam`, already in the workspace).

```bash
cargo build -p operandi-mcp
# Claude Code / any MCP client:
claude mcp add operandi -- /path/to/target/debug/operandi-mcp
# Batch mode, no client: run a recipe and print one JSON line per step.
target/debug/operandi-mcp --recipe recipe.json
```

A recipe is a JSON array of `{"tool": "<mcp tool>", "arguments": {...}}`.
It stops at the first failing step and exits 1.

### Inside the running app

The app answers the same messages against the scene on screen. Two ways in:

| Launch command | Scene it drives |
|---|---|
| `operandi-mcp` | its own headless scene (no window, no GPU) |
| `operandi-mcp --attach [SOCKET or N]` | the running app's scene, via Window > MCP Bridge |
| `operandi-mcp --list` | prints the running copies' numbers, sockets and process ids |

```bash
claude mcp add operandi-live -- /path/to/target/debug/operandi-mcp --attach
```

**Without building anything** (2026-12-17): the app is its own helper.
`Operandi --mcp-attach [N | SOCKET]` and `Operandi --mcp-list` do what
`operandi-mcp --attach` / `--list` do (`operandi_mcp::client`), and open no
window. Release and test builds ship no `operandi-mcp`, so this is the way
in for testers. Because a test build's folder is named after its commit,
the app keeps one launcher at a fixed path, `~/.operandi/bin/operandi-mcp`
(Windows: `%USERPROFILE%\.operandi\bin\operandi-mcp.cmd`, started as
`cmd /c <path>`; `OPERANDI_MCP_LAUNCHER_DIR` moves it), that runs the app
that wrote it last with `--mcp-attach`. Every copy rewrites it when its
bridge turns on, so an AI app set up once keeps working with each new
build. On Linux the launcher names the AppImage file (`$APPIMAGE`), not
its per-launch mount. A macOS app running translocated (opened from
Downloads without being moved) is refused, since its path vanishes.

**Window > Copy MCP Setup** (`operandi.mcp.copySetup`) turns the bridge on,
refreshes the launcher, and copies the `mcpServers` JSON for it
(`operandi_mcp::client_setup`). Guide: docs/guide/src/scripting/ai-apps.md.

```bash
# What Copy MCP Setup points at; for a terminal client:
claude mcp add operandi -- ~/.operandi/bin/operandi-mcp
codex mcp add operandi -- ~/.operandi/bin/operandi-mcp
```

- **Default:** on in development/QA builds (including `scripts/bundle-dev.sh`
  bundles), off in packaged release builds (`OPERANDI_MILESTONE1_PACKAGE=1`).
  Once the person switches it on or off in the menu (or with Copy MCP
  Setup), that choice is kept in `mcp-bridge.txt` in the data folder and
  wins over the build's default at every later launch, in any build
  (Jason, 2026-12-17). `OPERANDI_MCP=1` or `OPERANDI_MCP=0` at launch
  overrides all of these. An
  always-open control socket is fine on a dev machine and not something to
  ship switched on.
- **Toggle:** Window > MCP Bridge (checkmark). While on, the window title ends
  in `· MCP` (`· MCP 2` and so on for a later copy, below) and the status
  bar names the socket.
- **Socket:** a Unix domain socket at `$TMPDIR/operandi-mcp.sock` (Windows:
  `%TEMP%\operandi-mcp.sock`) or `OPERANDI_MCP_SOCKET`. Not a network port:
  nothing off the machine, and no other user on it, can connect. On macOS
  and Linux the file is owner-only (0600). On Windows (10 version 1803 or
  later, which have AF_UNIX sockets) it gets a protected access list with
  one entry, full control for the user running the app, and nothing
  inherited from its folder; Windows checks that list on every connect
  (`socket_access.rs`). A stale socket from a crash is replaced.
- **Several copies at once** (2026-12-04): a copy that finds the default
  socket live takes the next free one, `operandi-mcp-2.sock`, `-3` and so on
  (up to 16), and its title says `· MCP 2`. A copy launched with
  `OPERANDI_MCP_SOCKET` uses exactly that socket, or none if it's taken.
  `--attach` with no argument connects to the lowest-numbered running copy
  (and says so on stderr when there are several); `--attach 2` picks the
  second; `--list` shows them all. A socket is "running" while its
  `<socket>.lock` is locked; the lock also holds the serving process id
  (on Windows, where a locked file can't be read, `<socket>.pid` does).
  Copies share one data folder: the Render window's Recent Frames are
  safe to share (each render claims its own slot id, and saving the list
  keeps the other copies' renders), but preferences are still written
  whole by each copy, so the last one to save wins. To keep a copy's
  preferences apart, start it with its own data folder,
  `OPERANDI_DEV_DATA=<folder>`.
- **Threads:** socket threads only move JSON lines. Each request runs on the
  UI thread between frames (`crates/operandi-app/src/commands/mcp.rs`), against the
  app's own `Editor`, so undo labels, the viewport and the person's Undo all
  see the agent's steps.
- **The person at the keyboard wins.** Editing calls are refused (as
  `isError` results) while a dialog is open, a drag is in progress, or a tool
  is active in the app; the refusal names the dialog, and `scene_info`
  reports it as `dialog` (null when none). No bridge call opens a dialog
  (an `app_command` line that does is an error, and the dialog waits for
  the person). `app_command` and `pointer_stroke` act as the person does,
  so an active tool doesn't refuse them; a dialog or a drag still does.
  `scene_new` / `scene_load` are refused while the
  document has unsaved changes (`scene_new` with `discard: true` throws
  them away instead, and says so in `discarded_unsaved_changes` and the
  status bar; never without it), and go through the app's own New/Open paths
  so app-wide settings, the saved copy and the title stay right.
  `scene_load` opens `.opscene` only. Reads (`scene_info`, `mesh_get`) and
  `scene_save` always run. `scene_save` is Save As (the document takes
  that path and its title loses the `*`), so `scene_new` works after it;
  `copy: true` saves a copy and leaves the document alone. `scene_revert`
  reopens the document's file, dropping unsaved changes. `scene_load` of
  the file that is already open reads it from disk again (so an edit made
  to the file shows); a file open in another scene tab is switched to and
  read again, unless that tab has unsaved changes.
- **Later answers.** `viewport_capture` and `render` are answered on a
  later frame: the request waits on its socket thread while the app keeps
  drawing, so the bridge never blocks the window. A capture gives up after
  10 s (no frame drawn: window hidden); a render answers when done or when
  its `timeout` (default 120 s) runs out, saying it is still rendering.

## Command surface

| MCP tool | What it does | Core mapping |
|---|---|---|
| `scene_info` | items (id, name, parent, `visible` (the eye), `shown` (after parents' eyes), `display_visible` (Display tab, 3D view only), transform, counts, `bounds`: world-space {min, max, size} of the shown geometry, a Reference item's whole file included; exact unless rotated), selection, live tool, symmetry, undo/redo labels, `document` {path, name, modified}, and `references`: each Reference item's id, name, parent, `file`, `state` (ok or missing, with `error`), `changed_on_disk` (a worker saved a newer version: run `command_run reference.reload` with its `item`) and the file's `items` (name, kind, parent index, faces). `reference.add` / `reload` / `makeLocal` run through `command_run` without the app. A big scene is read in parts (`scene_info_filter.rs`): `under` (an item and everything below it), `name` (case-blind, `*` wildcards), `kind` and `within` ({min, max} world box) filter the items, `brief` keeps id, name, kind, parent and bounds, `history: false` drops the undo/redo labels, `offset` / `limit` page them; the answer then carries `total` and, while more remain, `next_offset` | reads `Editor` (app: its document) |
| `mesh_get` | vertices, polygons (vertex loop, material, part), edges, the smoothing rule; item or world space. Faces no longer carry `smooth` (it never changed shading); shading comes from `smoothing`, set with `command_run smoothing.set` | reads `Scene` |
| `scene_new` | fresh scene with one empty mesh, no history; `discard: true` to throw away unsaved changes in the running app (headless it always replaces the scene); answers `discarded_unsaved_changes` | `Editor::default` + `NewMesh` |
| `scene_load` / `scene_save` | `.opscene` files (`scene_save {path, copy?}`) | `persistence::load`, `Editor::save_committed` (app: File > Save As) |
| `scene_revert` | app only: reopen the document's file, dropping unsaved changes | app's open path |
| `scene_import` | add an OBJ, STL, glTF/GLB, GEO, PLY, FBX, Alembic, 3MF or USD file's meshes to the open scene (`{"path": "/x/vase.obj"}`): same reader and File I/O preferences as File > Import, but the scene is kept (File > Import replaces it); the meshes come in as separate items with no hierarchy and their transforms baked into the points, except USD (.usd/.usda/.usdc/.usdz), whose Xform hierarchy arrives as parented items with local transforms (the import dialog's defaults; docs/BEHAVIOR-USD-IMPORT.md); the file's material groups join when the scene has none for their tags, the new items become the selection; one undo step "Import <file>"; answers `imported` [{id, name, parent}] and the reader's `notes`. Never opens a dialog: a missing, unreadable or unsupported file (`.lxo`, `.opscene`) is an error and nothing changes. Scripts reach the same step as `operandi.scene.import` (Python `operandi.import_file`) | `Editor::import_into` (`interchange/import_into.rs`) → `LoadPreset` (Assembly) |
| `select` | mode plus vertices/edges/faces by index; replace or add; `item` makes that item active in any mode; one "Selection" undo step | `Mode`, `SelectItem`, `BeginSelection`, `ClearSelection`, `Select`, `EndSelection` |
| `selection_op` | grow, shrink, loop, ring, all, invert, connected, boundary, more, less, between, close_loop, convert | `Selection(SelectionOperation)` |
| `tool_run` | activate a tool, set parameters, commit; one undo step (Element Move: `{"tool": "ElementMove", "params": {"tweak": {"vertex": 3}, "delta": [x, y, z]}}`, also `edge: [a, b]` or `polygon: n`; optional `"tweak_options": {"mode": "Auto Center", "range": 1.5, "connect": "Use Connectivity", "shape": "Smooth"}`) | `Activate` → `Preview` (or `ConfigureSmoothShift`) → `Apply` for primitives and Smooth Shift/Thicken → `Drop` |
| `command_run` | one-shot commands (poly.*, edge.*, vert.*, item.*, symmetry.set, select.symmetrical, smoothing.set); an argument the command doesn't take is an error | the matching `Command` variant |
| `command_help` | every command's arguments: name, type, unit, default (below) | `crates/operandi-mcp/src/commands.rs` |
| `primitive_add` | Cube, Sphere, Cylinder, Cone, Ellipsoid, Torus, Capsule, Arc or Tube (any case) on the active mesh from the tool's Reset values plus the given settings; `position` is the centre in **world space** (below), e.g. `{"shape": "torus", "params": {"ring_radius": 1, "sides": 32}}` or `{"shape": "tube", "params": {"points": [[0,0,0],[0,1,0]]}}`; one undo step | Cube/Sphere/Cylinder: `Activate` → `Preview` → `Apply` → `Drop`; others `ArmCone`/`ArmEllipsoid`/`ArmShape` → `Configure…` → `Apply` → `Drop` |
| `item_get` | one item's kind, transform and own properties (camera lens, film, clipping, depth of field, resolution; light type, intensity, colour, shape; a mesh's subdivision levels and polygon kinds), each with its unit | reads `Scene` |
| `shader_tree_get` | the shader tree top row first (id, parent, depth, name, type, effect, eye, group tag); with `layer`, one layer in full: Layer block, channels with units, Gradient input and keys, Vertex Map map, Image Map image | `Scene::render_shader_tree` |
| `graph_query` / `graph_kinds` / `graph_types` / `graph_can_connect` | the node graph's read tools (NG-392): a level's nodes, typed ports (channel, own `value`, `live` with `live: true`), wires, groups and nodegraph ports; the kinds the Add menu makes; the port types; whether a wire can be made and what it would replace, or why not. Nodes may be given by name (`{name:Arm}`). Make the wire with `command_run operandi.graph.connect`. Read only | `rigging/graph_query.rs` |
| `material_get` / `material_set` | one Material's channels by material tag (`poly.setMaterial` name, default "Default"), Material layer name or `layer` id, e.g. `{"material": "Red", "diffuse_color": [0.8, 0.05, 0.05], "roughness": 0.25, "metallic": 1}`; also shading_model, name, enable, opacity, blend; one undo step | `ShaderTreeEdit::Replace` (the Shading panel's edit) |
| `shader_layer_add` / `shader_layer_set` | add a layer (material, group, folder, shader, constant, image_map, gradient, vertex_map, variation, process, occlusion, or a procedural) into `parent` or a `material`'s group, then set it; or change one layer: effect, Gradient `input` and `value_keys` / `color_keys`, Vertex Map `map`, Image Map `image` (PNG/JPEG path or scene image id), group `tag`, `channels` (a channel can also go at the top level, e.g. `"roughness": 0.3`, as in `material_set`); one undo step | `ShaderTreeEdit::Add`, `Replace`, `SetImage` |
| `subdivision_set` | Shift+Tab / Tab (`toggle`: subdivision or catmull_clark) on the selected polygons (all when none, or outside Polygon mode) and the mesh's levels and boundary rules; one undo step | `ToggleSubdivision`, `SetSubdivision` |
| `camera_set` / `light_set` | camera or light properties, one undo step | `EditCamera` / `EditLight` (the panels' edits), `SetRenderCamera` |
| `environment_set` | the environment (Shader Tree > Environments): type, zenith/sky/ground/nadir colours, exponents, haze, intensity, visibility, fog (stored; not rendered yet) and `image` (an HDRI, as Load Image…); default the top environment, made when there is none; one undo step "Environment Properties"; answers the environment as `item_get` reports it (`item_get` on an environment item gives the same `environment` block) | `item.channel` on the environment and its Environment Material, `SetEnvironmentImage` |
| `view_set` | app only: a view shows a named view or looks through a camera, and its `shading` style (wireframe, solid, vertex_map, shaded, texture, default, advanced, gooch, cel, reflection; the Display menu's names work too); `viewport` (index, 0 = first) picks the view and makes it active, default the active view; answers view, shading, viewport and the viewport count. Not saved with the scene, not an undo step | Camera view; `view3d.shadingStyle` |
| `panel_show` | app only: bring a side panel's tab to the front (`items`, `shader_tree`, `groups`, `properties`), adding a closed one back to its group, so a capture or screenshot shows it; answers both groups' tabs and front tab. Layout only: runs with a dialog open, opens none | panel groups (the tab strip's click) |
| `app_command` | app only: one of the app's own command lines, as typed on its command line (`{"line": "operandi.paint.airbrush"}`): paint tools, `operandi.paint.set`, `operandi.paint.addTexture …`, `operandi.image.*` and every other app command `command_run` can't reach; recorded in the History tab as a bridge line; answers the state echo, `line` and `status` | the app's command line (`execute_reporting`, source bridge) |
| `pointer_stroke` | app only: press, drag and release in a viewport, one point per frame (below); answered after the release | scripted pointer events in `raw_input_hook` (`commands/mcp_pointer.rs`) |
| `viewport_capture` | app only: PNG of the active view (current, a named view, or through a camera), saved and returned as an image | eframe screenshot, cropped to the view |
| `layout_check` | checks one part of a multi-agent build against its layout, in millimetres, changing nothing: the layout (inline `layout`, a JSON `layout_file`, or neither: the session's blocking items tagged `layout.part`, see `layout_get`) gives each part `proxies` (boxes `min`/`max` and upright cylinders `centre`/`radius`/`height`, world space, Y up), `contacts` (`floor` with `y` default 0, `wall` with `z`, `top` with `y`, `on` with `y`, `point` [x, z] and `radius`), `allowed_overlaps` and `tolerance_hull` / `tolerance_contact` (default 0.005 m); the part's geometry is the given `items` (a Reference item covers its file, an item its children), else the items named like the part (an item called the part, or a Reference item whose file is `<part>.opscene`), else, with a `layout` or `layout_file` (a worker's own scene), every shown mesh but tagged proxies; reading the layout from the scene's tags needs `items` or a named item; answers `pass`, `bounds`, `hull` (worst point outside the part's proxies), each contact's `off_mm` and `collisions` (other parts' proxies its vertices or polygon centres reach into, deepest first, with `allowed`; `depth_mm` is the deepest point's distance to that proxy's nearest face). A moved part fails both its contact and its hull. Storm pictures have no shadows on the Mac, so a floating or sunk part can look right in a preview; this measures it. Before handing a part over, a low-sample Cycles render of the merged scene shows shadows and contact | reads the evaluated `Scene` |
| `layout_get` | the layout the session's blocking describes, as the JSON `layout_check` takes; with `path`, also written there for headless workers. Mesh items tagged `layout.part` (`item.channel name:"tag:layout.part" value:<part>`) are proxies of that part: their world bounds as a box, or with `layout.shape` `cylinder` an upright cylinder. `layout.contacts` holds the part's contacts, `;`-separated (`floor`, `floor y=0.1`, `wall z=-1.35`, `top y=0.55`, `on y=0.55 x=0.85 z=0.12 r=0.03`); `layout.allow` names parts it may reach into, comma-separated. The tags are Item tags, saved with the scene; `layout_check` leaves tagged items out of the part's geometry | reads the evaluated `Scene` |
| `render_outputs_get` / `render_output_set` | Render Output layers (Add Layer > Special > Render Output): list each output's layer id, name, effect, enable and settings; add one by `effect` (`depth`, `shading_normal`, `geometric_normal`, `segment_id`, `cryptomatte`, `ambient_occlusion` ...; it goes to the top of the tree) or change one by `output` id; `settings` changes only the keys it names (`filename`, `format`, `max_depth`, `remap`, `normalize`, `cryptomatte_type`, `cryptomatte_levels`, `lpe` ...); normals are world space; one undo step | `ShaderTreeEdit::Add`, `Replace`, `SetOutput` |
| `render_settings_get` / `render_settings_set` | render settings: samples, denoise, adaptive threshold (scene, saved, native version 27), render camera resolution, and the Final Color output's exposure, white level, ISO and gamma; one undo step | `SetRenderSettings`, `EditCamera`, `ShaderTreeEdit::SetOutput` |
| `render` / `render_status` | `render`: a final render to a file at a chosen size and sample count; the answer returns the picture as an image (`include_image`, default true; `max_size`, default 1024 px longest side), as `viewport_capture` does. In the app it renders with the scene's renderer. Headless it always waits and writes a `.png` (default a new file in the temporary folder), takes `renderer` (`hydra.storm`: Storm from the bundled Hydra kit, fast and needing no Cycles; `cycles`: needs `--features cycles`; default the scene's), and without a render camera frames every mesh at 960 x 540; it reads only the bundled kits (`OPERANDI_BUNDLED_KITS` or beside the program) and saves only the picture, not the other Render Outputs. A scene with no light and no environment (a new headless scene) renders black; `notes` says so. Storm needs the GPU, so it fails inside a sandbox without GPU access, where Cycles still renders on the CPU. `render_status` (app only) gives progress and the last result, and its picture with `include_image: true` | Render > Render Viewport |
| `undo` / `redo` | `count` steps; refuses more than the stack holds | `Undo` / `Redo` |
| `pymeshop_list` / `pymeshop_get` | every Python Mesh Op (`op:<item>:<op>`, approved, channels, state); one in full: code, channels, error with traceback, printed text, input and result counts; `include_help` adds the scripting contract | reads `Scene`, `Runtime::current`, `Runtime::op_result` |
| `pymeshop_validate` | syntax and sandbox check of a script without running it: issues with lines, `refused`, declared and used channels | `meshop_python::check` |
| `pymeshop_set_code` | check, add declared channels, approve (default), set the code and evaluate: one undo step (adds the op when the mesh has none); answers the outcome. `preset` instead of `code`; `inputs` links other mesh items | `MeshOpCreate`, `MeshOpSet` |
| `pymeshop_channels` / `pymeshop_presets` | set, remove or sync user channels (one undo step); the shipped example scripts | `MeshOpSet`; `meshop_python::presets` |
| `pymeshop_help` | the scripting contract and notes (api, channels, lessons); `note` for one, `query` to search | `operandi-mcp/src/pymeshop_notes/` |

Tool ids reuse the app command line's spellings (`prim.cube`, `poly.extrude`,
`TransformMove`, `edge.slide`, `vert.bevel`...), so a recipe reads like the
command line. `tool_run` parameters are the fields of
`operandi_core::Parameters` (Move `delta` is an offset, Rotate `delta` is
radians, Scale `delta` is factors; Extrude uses `extent`, Bevel `inset` and
`shift`). An unknown parameter or argument is an error rather than being
ignored, so a recipe can't silently run with defaults. The transform
tools' own options go in `transform_options`: `translate`, `rotate` and
`scale` (Transform's part switches), `negative_scale`, `slip_uvs`, and
the stored-only rows (`morph`, `pivot`, `haul`, Radial Align's `center`
and `radial_handle`...); an option the tool doesn't have is refused.

`tool_run CurveExtrude` extrudes the selected polygons along a path, one
undo step, from the Curve Extrude button's Reset values (Start at Source
on, Cap Start off, Invert on). Its options go in `params.curve_extrude`:
`points` (`[[x, y, z], ...]`, world metres, in order; required), `closed`,
`steps` (default 24), `kind` (`curve`, `bezier`, `b_spline`, `pen`),
`start_control`, `end_control`, `by_length`, `create_curve_polygon`,
`bank` and `twist` (radians), `automatic`, `smoothing_angle` (radians),
`align_to_path`, `start_at_source`, `cap_start`, `cap_end`, `invert`,
`size` (the last section's scale) and `corner_scale` (pen paths). Example:
`{"tool": "CurveExtrude", "params": {"curve_extrude": {"points": [[0, 0, 0],
[0, 1, 0], [1, 2, 0]], "steps": 4}}}`.

Every edit returns a short state echo: revision, active mesh counts,
selection (the mode and every mode's own list, in pick order: each mode
keeps its list while another is current), undo and redo depth.

### Painting and other pointer work

`pointer_stroke` drives the viewport as a mouse or pen does, through the
app's real input path, so what it does is what that drag does: paint with
a paint tool on, sculpt, select, drag a handle. `points` are view points
from the view's top-left corner (`[[x, y], ...]`, 1 to 4000), or `world`
points (`[[x, y, z], ...]`, metres) projected through the view's camera;
every point must land inside the view. The first point is pressed, the
last released (one point is a click), one point per frame. `button` is
`left` (default), `right` or `middle`; `modifiers` lists keys held for the
whole stroke (`shift`, `ctrl`, `alt`, `cmd`; `cmd` is Command on macOS).
`pressure` (0-1, one number or one per point) sends the points as a pen's,
recorded as tablet samples, so the Tablet Nozzle and sculpt brushes read
it; without it they are a mouse's, full pressure. `viewport` (index) picks
the view and makes it active. One stroke runs at a time.

A painting session:

```json
{"tool": "primitive_add", "arguments": {"shape": "sphere"}}
{"tool": "view_set", "arguments": {"view": "front", "shading": "texture"}}
{"tool": "app_command", "arguments": {"line": "operandi.paint.addTexture kind:color resolution:1024 color:0,0,0"}}
{"tool": "app_command", "arguments": {"line": "operandi.paint.airbrush"}}
{"tool": "app_command", "arguments": {"line": "operandi.paint.set size:30 fg:1,1,1"}}
{"tool": "pointer_stroke", "arguments": {"world": [[-0.3, 0, 0.45], [0, 0.05, 0.5], [0.3, 0, 0.45]]}}
{"tool": "undo", "arguments": {}}
{"tool": "app_command", "arguments": {"line": "operandi.image.saveAs filename:/tmp/skin.png"}}
```

App command lines that would open a dialog (a bare `operandi.image.new`,
File > Save Image on an unnamed image) are errors: give their values
(`resolution:512 name:Skin`, `filename:/x/skin.png`) instead. Clicking a
lit tool's command again turns the tool off (UIC-24), as its button does.

### Units

One rule for every tool and argument: **metres, radians, fractions 0–1**
(1 = 100 %), pixels for picture sizes, kelvins for colour temperature. The
panels show millimetres, degrees and percent for the same values; the
bridge converts where a tool keeps those (Rotate, Transform, Smooth Shift
angle, Arc angle, Tube twist, Chamfer depth, Smoothing). Camera film and
focal length are metres too: `focal_length 0.05` is 50 mm. Shader channels
are named after the Shading panel's rows in snake_case ("Clearcoat Amount"
is `clearcoat_amount`); angles there (Smoothing Angle, Gradient keys on an
angle input) are radians too. `light_set render` takes the panel's Default,
Yes and No (On and Off mean Yes and No).

### Primitive sizes

| Shape | Size setting | Meaning |
|---|---|---|
| cube (`prim.cube`, `primitive_add cube`) | `size [x, y, z]` | **full** edge lengths |
| sphere, cylinder, ellipsoid, capsule | `radius [x, y, z]` or one number | **half** extents (cylinder Y = half the height) |
| cone | `size` or `radius` `[x, y, z]` | **half** extents |
| torus | `ring_radius` | axis to the middle of the tube |
| torus | `cross_section`, `height` | **half** extents of the tube: across the ring (outer radius = ring_radius + cross_section) and along the axis (the torus is 2 × height tall) |
| arc, tube | `radius` (a number) | as named |

**Position.** `position` is the primitive's centre in world space, metres,
for cube, sphere, cylinder, cone (centre of its bounding box), ellipsoid,
torus and capsule; without it the centre is the world origin. The geometry
is built in world space and then put into the active mesh's item space, so
a moved, turned or scaled mesh item still gets the primitive at that world
point (its vertices in `mesh_get` without `world` are item space). The work
plane and action centre are not used. Arc (`center`, `start`, `end`) and
tube (`points`) take world-space points instead.

`sides` is always the count around the axis. `segments` is the count along
the axis: latitude bands for the sphere, rows for the cylinder; the cube's
is `[x, y, z]` (or one number). `tool_run prim.sphere` names it
`radial_segments`. `tool_run prim.*` starts from the segment counts last
used in the app; `primitive_add` always starts from the Reset values.

### Command arguments

`command_help` returns this list; a test keeps it the same as here.

<!-- command-args -->
- **`poly.setPart`** — Set the Part tag of the selected polygons.
  - `name` (string, required): Part name.
- **`uv.unwrap`** — UV Unwrap of the visible polygons into the UV map (one-shot for now); unnamed attributes keep the last values.
  - `iter` (integer): 0 keeps the Initial Projection (default 100).
  - `gaps` (number): Relative Gap Size, 0-1 (default 0.2).
  - `matr` (boolean): Segment by Material.
  - `part` (boolean): Segment by Part.
  - `project` (integer|string): 0 planar, 1 cylindrical, 2 spherical, 3 current, 4 groupNormal.
  - `pinning` (integer|string): 0 u, 1 v.
  - `axis` (integer|string): Projection Axis: 0 x, 1 y, 2 z.
  - `angle` (number): Offset Angle in radians.
  - `seal` (boolean): Seal Holes.
  - `layout` (boolean): Update Layout.
  - `mode` (integer|string): 0 conformal (LSCM), 1 angleBased (ABF++), 2 slim (SLIM).
  - `symmetrize` (boolean): Symmetrize (not built yet; must be false).
  - `symmAxis` (integer|string): 0 x, 1 y, 2 z.
  - `symmComp` (integer|string): Mirror Axis: 0 u, 1 v.
  - `name` (string): UV map; made when missing (default Texture).
  - `seam` (integer|string): 0 selectedEdges, 1 seamMap, 2 selectionSet.
  - `seamName` (string): Seam map name.
  - `pickName` (string): Edge selection set name.
- **`uv.relax`** — UV Relax of the active mesh's UV map on its visible polygons, one undo step. A polygon selection doesn't limit it; with noEdge false, islands holding a selected edge stay still. Unnamed attributes take the tool's Reset values; iter 0 (the Reset value) changes nothing.
  - `mode` (integer|string): 0 spring, 1 conformal (default), 2 angleBased, 3 adaptive.
  - `iter` (integer): Iterations, the amount of relaxing (default 0: no change).
  - `seal` (boolean): Seal Holes (Conformal and Angle Based only; default false).
  - `boundary` (integer|string): 0 smooth (default), 1 locked, 2 maintain, 3 straighten; not used in Spring mode.
  - `area` (number): Area Weight, 0-1 (Adaptive only; default 0.1).
  - `uniform` (boolean): Uniform Spans (Straighten only; default false).
  - `noEdge` (boolean): Ignore Edge Selection (default true); false holds islands with a selected edge still.
  - `name` (string): UV map (default: the selected one).
- **`operandi.uv.atlas`** — Atlas Unwrap of the active mesh's visible polygons into the UV map: charts of neighbouring polygons whose normals stay within angle of the chart's first, packed into 0-1 at one texel density. One undo step. Unnamed attributes keep the last values.
  - `name` (string): UV map; made when missing (default Texture).
  - `angle` (number): Most a chart bends, radians (default 1.0472, 60°).
  - `gaps` (number): Space around each chart in texels at resolution (default 4).
  - `resolution` (integer): Texture size the gaps are measured at (default 1024).
- **`uv.pack`** — Pack UVs of the UV map; only the selected polygons' islands move when polygons are selected.
  - `pack` (boolean): Islands may move.
  - `stretch` (boolean): Match each island's UV area to its 3D area first.
  - `orient` (boolean): Islands may rotate.
  - `keepSize` (boolean): Islands keep their size.
  - `direction` (integer|string): 0 horizontal, 1 vertical, 2 auto.
  - `gaps` (number): Gaps, 0-1 (default 0.2).
  - `byPixel` (boolean): Set Gaps by Pixel.
  - `gapsByPixel` (number): Pixel Size (gap in pixels of a 1024 texture).
  - `bbox` (boolean): Based on Bounding Box.
  - `stack` (boolean): Lock Stacked.
  - `region` (integer|string): 0 normalized, 1 nearest, 2 udim, 3 manual, 4 tiles, 5 polygonTag, 6 byItem.
  - `udim` (integer): Target UDIM tile (from 1001).
  - `regionX` (number): Manual region corner U.
  - `regionY` (number): Manual region corner V.
  - `regionW` (number): Manual region width.
  - `regionH` (number): Manual region height.
  - `tileU` (integer): Tiles wide.
  - `tileV` (integer): Tiles high.
  - `polygonTag` (integer|string): 0 material, 1 part, 2 smoothingGroup, 3 selectionSet: the Polygon Tag region's groups.
  - `background` (boolean): Background Constraint: other visible meshes' islands stay put and are packed round.
  - `writeNew` (boolean): Pack UVs to New Map: keep the original map.
  - `newName` (string): The new map's name (with writeNew).
  - `bestrot` (boolean): Find Best Box Rotation.
- **`operandi.uvMap.select`** — Select a UV map of the active mesh (the UV view, the UV tools and Unwrap use it), one undo step.
  - `name` (string, required): The map's name.
- **`operandi.uvMap.rename`** — Rename a UV map of the active mesh, one undo step.
  - `name` (string, required): The map's name now.
  - `newName` (string, required): Its new name.
- **`operandi.uvMap.delete`** — Delete one or several UV maps of the active mesh in one undo step.
  - `name` (string, required): The map's name, or several separated by commas.
- **`operandi.uvMap.copy`** — Copy a whole UV map's values to the UV map clipboard (no undo step).
  - `name` (string, required): The map's name.
- **`operandi.uvMap.paste`** — Replace a UV map's values with the copied map's (same polygons needed), one undo step.
  - `name` (string, required): The map pasted into.
- **`operandi.uv.fit`** — Fit UVs: scale and move the selected UVs (all visible ones with nothing selected) to fill a UDIM tile, one undo step. Unnamed attributes keep the last values.
  - `fit` (string): entire (default), island or polygon.
  - `keepProportion` (boolean): Scale uniformly (default true).
  - `gaps` (number): Margin inside the tile, percent (default 0).
  - `gapsByPixel` (number): The margin in pixels of a 1024 texture instead.
  - `udim` (integer): The tile (default 1001).
- **`operandi.uv.flip`** — Flip U or V: mirror the selected UVs about their bounding-box centre, or each polygon about its own, one undo step.
  - `axis` (string): u (default, left to right) or v (top to bottom).
  - `perPolygon` (boolean): Each polygon about its own centre.
- **`operandi.uv.quickAlign`** — Quick Align (UVT-54): turn each island holding the selection so its first selected edge (or the line between its first two selected points) lies along an axis, one undo step.
  - `mode` (string): auto (default: the nearer axis), horizontal or vertical.
- **`operandi.uv.islandAlign`** — Island Align (UVT-55): move each selected island so their left sides, right sides or centres (u) and bottoms, tops or middles (v) line up, one undo step.
  - `u` (string): min, max, center or unchanged (default).
  - `v` (string): min, max, center or unchanged (default).
- **`operandi.uv.orient`** — Orient Pieces (UVT-56): turn each island in its smallest box (auto), or with its longer side along U (horizontal) or V (vertical), one undo step.
  - `mode` (string): auto (default), horizontal or vertical.
- **`operandi.uv.toOrigin`** — To Origin (UVT-57): move each selected island so its lower-left corner sits on the tile's lower-left corner, one undo step.
  - `udim` (integer): The tile (default 1001).
- **`operandi.uv.texel`** — Texel Density (UVT-58/59): density = Image Size x sqrt(UV area / 3D area). Apply individually or overall, or normalize, one undo step.
  - `action` (string): individually (default), overall or normalize.
  - `imageSize` (number): Texture size in pixels (the panel's value).
  - `density` (number): Target pixels per metre (the panel's value).
  - `worldSpace` (boolean): Item scale counts (the panel's value).
  - `upright` (boolean): Turn islands upright first (Alt).
- **`operandi.uv.realWorldSize`** — Real World Size: scale the selected islands together so one UV unit covers size metres, one undo step.
  - `size` (number): Metres one UV unit stands for (default 1).
  - `worldSpace` (boolean): Item scale counts (default true).
- **`operandi.uv.split`** — Split UVs (UVT-60): split along the selected edges, round a polygon selection, or at selected points, the sides moved apart by distance, one undo step.
  - `size` (string): plain (default, invisibly apart), medium or large.
  - `distance` (number): A custom distance in UV units instead.
- **`operandi.uv.sew`** — Sew UVs (UVT-61): join each selected seam's two sides into one UV position, one undo step.
  - `connect` (string): average (default), selected or unselected.
  - `selectedOnly` (boolean): Keep the unselected side still (Move Selected Only).
- **`operandi.uv.moveSew`** — Move and Sew (UVT-62): move (turn, and scale) the island across each selected seam so the seam lines up, then join it, one undo step.
  - `connect` (string): average (default), selected or unselected.
  - `scale` (boolean): Scale the island to fit (default true).
- **`operandi.uv.selectBorder`** — Select UV Border (UVT-80): select the edges on every island's outline. No arguments.
- **`operandi.uv.selectErrors`** — Select Error UVs (UVT-81): select the polygons that fail any ticked test.
  - `cross` (boolean): Overlapping another UV polygon.
  - `self` (boolean): Twisted (bow-tie) UV polygons.
  - `flipped` (boolean): Wound clockwise in UV.
  - `stacked` (boolean): Exactly on top of another.
  - `udim` (boolean): Crossing a UDIM tile border.
  - `zero` (boolean): Zero UV area.
- **`operandi.uv.selectUnmapped`** — Select Unmapped (UVT-82): select the polygons with no UVs in the selected map, or the mapped ones with invert.
  - `invert` (boolean): Select the mapped polygons instead.
- **`operandi.uv.copy`** — Copy UVs (UVT-90): the selected polygons' UVs onto the UV clipboard. No arguments.
- **`operandi.uv.cut`** — Cut UVs (UVT-90): copy, then remove the selected polygons' UVs, one undo step. No arguments.
- **`operandi.uv.paste`** — Paste UVs (UVT-91): write the clipboard onto the selected polygons, matched by topology or by selection order, one undo step.
  - `mode` (string): connectivity (default) or selection.
- **`operandi.uv.delete`** — Delete UVs (UVT-93): the selected polygons become unmapped, one undo step. No arguments.
- **`operandi.uv.setValue`** — Set UV Value (UVT-94): set U, V or both of the selected UVs, one undo step.
  - `u` (number): The U value.
  - `v` (number): The V value.
- **`operandi.uv.rotatePolygons`** — Rotate Polygon UVs (UVT-95): each selected polygon's corners take the next corner's UV, one undo step. No arguments.
- **`operandi.uv.straighten`** — Straighten UV edges (STR-01..08): each open chain of selected edges in UV space goes onto the line between its ends, one undo step; loops and branches stay.
  - `align` (boolean): Auto Align: the line runs along U or V (default true).
  - `keepLength` (boolean): Keep Length: the chain keeps its UV length (default false).
  - `equal` (boolean): Equidistant Distribution: equal spacing (default false).
- **`operandi.uv.mergeMaps`** — Merge UV Maps (UVT-96): fill the first map from the others where it has no UVs, then delete the others, one undo step.
  - `names` (string): The maps, comma separated, the target first.
- **`operandi.uv.seam`** — UV seam maps (UVT-100/101, UVS-1 §1.6): add the selected edges (all with none selected), clear them, select the map's edges, delete the map, or mark the Conditional Loop from the selected edges, one undo step.
  - `action` (string): add (default), clear, select, delete, marker, or use (pick the map the buttons use).
  - `name` (string): The seam map (default: the one in use, UV Seam to start).
- **`operandi.uv.symmetry`** — The UV Symmetry layer (UVT-70): in a UV view, an edit to a UV is copied, mirrored, to its partner across the line.
  - `axis` (string): off (default), u or v.
  - `center` (number): The line's position (default 0.5, the last used).
- **`operandi.uv.symmetryCenter`** — Center (UVT-70): UVs on the UV symmetry line land on it, and one point's UVs there become one, one undo step. No arguments.
- **`operandi.uv.symmetrize`** — Symmetrize (UVT-71): each polygon on the target side gets its 3D mirror partner's UVs, mirrored across the UV symmetry line, one undo step.
  - `axis` (string): The 3D mirror axis: x (default), y or z.
  - `positiveToNegative` (boolean): Copy from the + side to the - side (default true).
  - `mirror` (string): The UV axis mirrored: u (default) or v.
- **`operandi.uv.selectTile`** — Select UVs in the Region (UVT-113): select the polygons whose UVs lie wholly inside the UDIM tile.
  - `udim` (integer): The tile (default 1001).
- **`operandi.uv.nudgeTile`** — Move the selected islands whole tiles over (UVT-113 arrows), one undo step.
  - `u` (integer): Tiles right (negative left).
  - `v` (integer): Tiles up (negative down).
- **`operandi.uv.export`** — Export UVs to SVG or EPS (UVT-120): the current map's edges, the 0-1 tile size units square, V up.
  - `filename` (string): Where to write it.
  - `format` (string): svg (default) or eps.
  - `size` (number): The drawing's width and height (default 1024).
- **`operandi.uv.toMesh`** — Convert UVs to Mesh (UVT-120): a new mesh with a point per UV position (U to X, V to Y) and a polygon per mapped polygon, one undo step. No arguments.
- **`operandi.uv.transfer`** — Transfer UVs (UVT-92): the primary active mesh's current map onto every other active mesh with the same polygons, one undo step. No arguments.
- **`operandi.uv.mirror`** — Mirror the selected UVs across the line axis = center, one undo step.
  - `axis` (string): u (default) or v.
  - `center` (number): The line's position (default 0.5, the last used).
- **`operandi.uv.align`** — Align UVs: set the selected UVs' U (left, right) or V (up, down) to one value of their bounding box, one undo step.
  - `direction` (string): up, down, left or right.
  - `alignTo` (string): low, average, center or high (default the direction's far side).
  - `perRow` (boolean): Each run of connected selected edges on its own.
- **`mesh.retopo`** — Automatic Retopology: rebuilds the active mesh as even quads that follow its shape (QuadriFlow); unnamed attributes keep the last values.
  - `countMode` (string): number or percent (polyTargetNum or polyTargetPct).
  - `polyTargetNum` (integer): About how many quads (default 5000).
  - `polyTargetPct` (number): About this share of the polygon count, 0-10 (default 0.25).
  - `creaseAngle` (number): Radians; new edges follow sharper creases, 0 is off (default 0).
  - `boundaryAlign` (boolean): New edges follow open borders (default true).
  - `vertNormals` (boolean): Smooth shade the result (default true).
  - `newMesh` (boolean): Put the result in a new mesh item (default false).
  - `seed` (integer): Operandi only: random start; the same seed gives the same quads.
- **`sculpt.remesh`** — Voxel Remesh: rebuilds the active mesh as an even quad skin on a voxel grid; joins overlaps and closes holes. Unnamed attributes keep the last values.
  - `density` (number): 0-1, higher is finer (default 0.5).
  - `voxelSize` (number): Operandi only: voxel size in metres; above 0 it replaces density.
  - `keepMaps` (boolean): Operandi only: weight and colour maps carry over (default true).
  - `vertNormals` (boolean): Operandi only: smooth shade the result (default true).
- **`operandi.multires.subdivide`** — Add a multiresolution level above the top one (Catmull-Clark) and step to it; the first one makes the mesh multiresolution, with its current shape as the base. One undo step.
  - `item` (integer): The mesh item (default the active one).
- **`operandi.multires.level`** — Step a multiresolution mesh to level (0 = base), or step:up / step:down. Detail sculpted at higher levels rides along on changes made at lower ones. One undo step.
  - `level` (integer): The level to show, 0 (the base) up to the top.
  - `step` (string): up or down, instead of level.
  - `item` (integer): The mesh item (default the active one).
- **`operandi.multires.deleteHigher`** — Delete the multiresolution levels above the current one (at the base, the mesh becomes plain again). One undo step.
  - `item` (integer): The mesh item (default the active one).
- **`operandi.multires.apply`** — Keep the mesh as it is at its current level as a plain mesh, dropping the base and the other levels. One undo step.
  - `item` (integer): The mesh item (default the active one).
- **`operandi.multires.query`** — Read a mesh's multiresolution state as JSON: multiresolution (bool), level, levels, polygons per level (base first) and in_step (false once the mesh's polygons changed under it).
  - `item` (integer): The mesh item (default the active one).
- **`operandi.bake.curvature`** — Bake the active mesh's Curvature map into its UV layout and write it as a 16-bit greyscale PNG: convex edges light, cavities dark, flat 50 % grey. The scene doesn't change.
  - `filename` (string, required): The .png to write.
  - `size` (integer): Width and height in pixels, 16-16384 (default 1024).
  - `padding` (integer): Pixels of padding around each UV island (default 16).
  - `fill` (boolean): Fill the rest of the image smoothly (default true).
  - `uvMap` (string): UV map baked into (default the mesh's Texture map).
  - `rays` (integer): Rays per pixel, 1-1024 (default 32).
  - `radius` (number): Sampling radius as a share of the mesh's size (default 0.001).
- **`operandi.bake.thickness`** — Bake the active mesh's Thickness map into its UV layout and write it as a 16-bit greyscale PNG: thin parts dark, thick parts light. The scene doesn't change.
  - `filename` (string, required): The .png to write.
  - `size` (integer): Width and height in pixels, 16-16384 (default 1024).
  - `padding` (integer): Pixels of padding around each UV island (default 16).
  - `fill` (boolean): Fill the rest of the image smoothly (default true).
  - `uvMap` (string): UV map baked into (default the mesh's Texture map).
  - `rays` (integer): Rays per pixel, 1-1024 (default 64).
  - `distance` (number): Longest distance measured, as a share of the mesh's size (default 0.1).
- **`operandi.bake.padImage`** — Pad a PNG texture around the active mesh's UV islands (seam padding), writing output or the file itself. The scene doesn't change.
  - `filename` (string, required): The .png to pad.
  - `output` (string): Where to write the result (default: replace filename).
  - `padding` (integer): Pixels of padding (default 16).
  - `uvMap` (string): UV map whose islands are used (default the mesh's Texture map).
- **`operandi.remesh`** — Remesh Blocks, Smooth or Sharp: rebuilds the active mesh on an octree-sized grid. Unnamed attributes keep the last values.
  - `mode` (string): blocks, smooth or sharp (default smooth).
  - `depth` (integer): Octree Depth 2-12 (default 6).
  - `scale` (number): How much of the octree the mesh fills, 0-1 (default 0.9).
  - `sharpness` (number): Sharp mode: higher keeps more edges sharp (default 1).
  - `removeDisconnected` (boolean): Drop small loose pieces (default false).
  - `threshold` (number): With removeDisconnected: smallest piece kept, as a share of the biggest, 0-1 (default 1).
  - `vertNormals` (boolean): Smooth shade the result (default true).
- **`poly.boolean`** — Boolean of the active mesh with its drivers (BOOL-25); the drivers are untouched.
  - `mode` (integer|string): 0 union (default), 1 intersect, 2 subtract, 3 add.
  - `cutmesh` (integer|string): Drivers: 0 background (default: visible unselected meshes), 1 lastSelected (the selected pieces of the active mesh), 2 item.
  - `item` (integer): Driver item id for cutmesh item (a group drives with its meshes).
  - `children` (boolean): Add the drivers' child meshes; default false.
- **`poly.solidDrill`** — Solid Drill: cut the active mesh's polygons with a closed driver (DRILL-06); no driver faces are added.
  - `mode` (integer|string, required): 0 core, 1 tunnel, 2 stencil, 3 slice (or the word).
  - `material` (string): Stencil's material for the inside pieces; default Stencil, created if missing.
  - `cutmesh` (integer|string): Drivers: 0 background (default), 1 lastSelected, 2 item.
  - `item` (integer): Driver item id for cutmesh item.
  - `children` (boolean): Add the drivers' child meshes; default false.
- **`poly.drill`** — Axis Drill: cut the active mesh's polygons with the driver outline's prism along an axis (DRILL-06).
  - `mode` (integer|string, required): 0 core, 1 tunnel, 2 stencil, 3 slice (or the word).
  - `axis` (integer|string, required): 0 x, 1 y, 2 z (or the letter).
  - `material` (string): Stencil's material for the inside pieces; default Stencil, created if missing.
  - `cutmesh` (integer|string): Drivers: 0 background (default), 1 lastSelected, 2 item.
  - `item` (integer): Driver item id for cutmesh item.
  - `children` (boolean): Add the drivers' child meshes; default false.
- **`poly.setMaterial`** — Set the material tag of the selected polygons (a new material when the name is new).
  - `name` (string, required): Material name.
- **`poly.unify`** — Remove polygons that duplicate another (same points, either winding), keeping the lowest of each group; one undo step.
  - `force` (boolean): Also remove duplicates whose tags or corner data differ (default false).
- **`mesh.cleanup`** — Mesh Cleanup: run the checked operations on the selected polygons (the whole active mesh when none), one undo step (BRQ-60). Each switch not given takes the dialog's Reset value, on; all off is refused.
  - `floatingVertex` (boolean): Remove Floating Vertices (default true).
  - `onePointPolygon` (boolean): Remove 1 Point Polygons (default true).
  - `twoPointPolygon` (boolean): Remove 2 Point Polygons (default true).
  - `dupPointPolygon` (boolean): Fix Duplicate Points in Polygons (default true).
  - `colinear` (boolean): Remove Colinear Vertices (default true).
  - `faceNormal` (boolean): Make Face Normals Consistent (default true).
  - `mergeVertex` (boolean): Merge Overlapping Vertices (default true).
  - `mergeDisco` (boolean): Merge Discontinuous UVs (default true).
  - `unifyPolygon` (boolean): Unify Polygons (default true).
  - `forceUnify` (boolean): Force Unify (default true).
  - `removeDiscoWeight` (boolean): Remove Discontinuous Weights (default true).
  - `fixGaps` (boolean): Fix Gaps (default true).
- **`chamfer.edit`** — Chamfer Edit once on the selected polygons; one undo step. Options not given take the Reset values.
  - `offset` (number): Metres (default 0).
  - `segments` (integer): Default 1.
  - `sourceSegs` (integer): Default 1.
  - `depth` (number): Factor, 1 = 100 % (default 1).
  - `mode` (string): inset (default) or width: what Offset changes.
  - `absSize` (boolean): Absolute Size: Offset is the inset or width itself (default false).
  - `swapSide` (boolean): Swap Side: the strip runs the other way; Offset moves its open ends (default false).
  - `reverseX` (boolean): Reverse Direction; no effect without a profile (default false).
  - `reverseY` (boolean): Reverse Depth; no effect without a profile (default false).
- **`poly.haul`** — Poly Haul once on the selected polygons; one undo step.
  - `offset` (number, required): Metres.
- **`@ppi_flatten_ngons.py`** — Flatten the selected polygons of more than four sides. No arguments.
- **`operandi.mesh.fixBlackDots`** — Fix Black Dots (MT2): every pair of polygons sharing two or more edges in a row (inner points used by those two only) becomes one polygon; the inner points are kept unused and selected with the run's ends, Vertex mode, one undo step. 'No black dots found.' when there are none. No arguments.
- **`operandi.mesh.setData`** — Set Mesh Data (K9): sets a mesh item's points (a list of [x, y, z] in item space, metres) and, when polygons is given, its polygons (lists of point indices; the mesh is rebuilt and its UV maps, vertex maps and component selection go). Points alone must keep the point count. Per-polygon data comes in the same step: materials, parts, kinds and uvs (one entry per polygon), and the point maps weights, colors, morphs and creases, in the shapes a Python Mesh Op uses; each one given replaces the mesh's own. One undo step; a bad mesh is refused and nothing changes.
  - `item` (integer): Mesh item id; default the active item.
  - `points` (array, required): Points as [x, y, z] lists.
  - `polygons` (array): Polygons as lists of point indices.
  - `materials` (array): Per polygon: its material tag, or null for the default (the first old polygon's material, else Default).
  - `parts` (array): Per polygon: its part name, or null for none.
  - `kinds` (array): Per polygon: face, subdiv, catmull_clark, patch, line, curve, bspline or bezier (the line kinds also closed_...).
  - `uvs` (object): UV maps: {map name: per polygon [per corner [u, v] or null] or null}; each map given replaces the mesh's map of that name.
  - `weights` (object): Weight maps: {map name: {point index: weight}}.
  - `colors` (object): Colour maps: {map name: {point index: [r, g, b] or [r, g, b, a]}}.
  - `morphs` (object): Relative morph maps: {map name: {point index: [dx, dy, dz]}}.
  - `creases` (array): Subdivision creases: [[a, b, weight], ...] by point index.
- **`operandi.edge.zip`** — Edge Zip (MT3): each selected edge needs a quad on each side; its points and the points across those quads weld at their average, the quads collapse, one undo step, nothing selected afterwards. No arguments.
- **`operandi.poly.diagonalRedirect`** — Diagonal Re-Direct (MT4): two selected quads touching at one corner split along the diagonal through it; each side quad off the border gets a centre point and is rebuilt so the diagonal is an edge loop, one undo step. No arguments.
- **`poly.split`** — Split polygons between consecutive selected vertices in Vertex mode. No arguments.
- **`poly.quadruple`** — Turn selected triangle pairs into quads. No arguments.
- **`poly.spinQuads`** — Spin the edge shared by two selected quads. No arguments.
- **`poly.align`** — Make the selected polygons face the same way as the first. No arguments.
- **`poly.triple`** — Triangulate the selected polygons. No arguments.
- **`poly.flip`** — Flip the selected polygons' facing. No arguments.
- **`poly.remove`** — Remove the selected polygons. No arguments.
- **`poly.merge`** — Merge the selected polygons into one. No arguments.
- **`poly.collapse`** — Collapse each selected polygon to a point. No arguments.
- **`poly.make`** — Make a polygon from the selected vertices, in selection order. No arguments.
- **`poly.makeCurveOpen`** — Make an open Curve through the selected vertices in selection order; Polygon mode with the curve selected after. No arguments.
- **`poly.makeCurveClosed`** — Make a closed Curve through the selected vertices in selection order; Polygon mode with the curve selected after. No arguments.
- **`poly.makeCurveFill`** — Add a Curve Fill polygon to each selected closed curve. No arguments.
- **`curve.winding`** — Align the selected curves' winding: counter-clockwise seen from the automatic axis (clockwise with reverse).
  - `merge` (boolean): Join open curves that share end points first (default true).
  - `reverse` (boolean): Wind the other way (default false).
- **`operandi.uv.rectangle`** — UV Rectangle on the selected polygons (all when none): each island that is a full grid of quads becomes a grid of rectangles.
  - `name` (string): UV map (default Texture).
  - `pack` (boolean): Pack the islands into 0..1 after (default false).
  - `gaps` (number): Pack gap, 0-1 (default 0.2).
  - `uniformX` (boolean): Equal spans along U (default false).
  - `uniformY` (boolean): Equal spans along V (default false).
  - `orient` (boolean): Line each island up with U (default false).
- **`operandi.dicer`** — Dicer: cut the active (closed) mesh with random planes into closed chunks; the same seed gives the same chunks.
  - `seed` (integer): Random Seed (default 40).
  - `planes` (integer): Max. Cutting Planes, 1-16 (default 6).
  - `gap` (number): Space between chunks (default 0.001).
  - `innerMaterial` (string): Material of the new inside faces.
  - `scaleX` (number): Fragment Scale X (default 1).
  - `scaleY` (number): Fragment Scale Y (default 1).
  - `scaleZ` (number): Fragment Scale Z (default 1).
- **`operandi.vertMap.transfer`** — Transfer Vertex Map from the first shown background mesh to the active mesh's selected points (all when none), sampling the source surface (values interpolate across its polygons).
  - `source` (string): The map's name (Position needs none).
  - `type` (string): position, weight, uv, morph, rgb or rgba (default position).
  - `space` (string): world (the items' placements count, default) or local (GO-33).
  - `method` (string): distance (nearest spot, default) or raycast (along each point's normal; misses get no value, GO-34).
- **`vert.set`** — Set Position: give every selected point (or the points of the selected edges or polygons) one coordinate; one undo step.
  - `axis` (string, required): x, y or z.
  - `value` (number, required): Metres.
  - `workPlane` (boolean): Along the work plane's axis from its centre (default false).
  - `worldSpace` (boolean): A world coordinate (default false).
- **`poly.subdivide`** — Subdivide the selected polygons (all when none), one undo step (BRQ-10). Options not given take the Subdivide dialog's Reset values (Catmull-Clark, fractal 0, max angle 89.5°, Smooth All), not the last used.
  - `type` (string): Method: "ccsds" (Catmull-Clark, the default; the SDS Subdivide button), "flat" (Faceted), "smooth", "sds" (the dialog's SDS Subdivide) or "loop" (Loop, triangles only).
  - `fractal` (number): Fractal, 0-1 (default 0).
  - `maxangle` (number): Max Smoothing Angle, radians (default 89.5°).
  - `linear` (boolean): Linear UVs (default false).
  - `bound` (string): Boundary rule (Catmull-Clark): "smooth" (Smooth All, default), "crease" (Crease All) or "creaseEdges".
  - `noEdgeWeight` (boolean): Ignore edge weights (default false).
  - `iterations` (integer): How many times to subdivide, 1-8 (default 1; an Operandi extra: the button's repeat count).
- **`poly.unsubdiv`** — UnSubdivide: merge groups of four quads back into one, one undo step (BRQ-10). Options not given take the dialog's Reset values (iteration 1, uv and material hints on).
  - `iteration` (integer): Iterations, 0-16 (default 1).
  - `flat` (boolean): Flat (default false).
  - `uv` (boolean): UV hint (default true).
  - `material` (boolean): Material hint (default true).
  - `part` (boolean): Part hint (default false).
  - `smoothingGroup` (boolean): Smoothing group hint (default false).
  - `selectionSet` (boolean): Selection set hint (default false).
  - `selectionSetName` (string): The selection set the hint reads.
- **`scale.absolute`** — Absolute Scaling: scale the selection (or the active mesh) to typed sizes, one undo step. mode grab only reads: it answers the selection's size and changes nothing. Values not given take the Absolute Scaling window's defaults (0 sizes leave that axis alone, centre Center).
  - `mode` (string, required): "grab", "uniform", "explicit" or "reference".
  - `absolute_size_uniform` (number): uniform: the length, metres, the Uniform Axis becomes.
  - `absolute_size_uniform_pref` (string): Uniform Axis: "longestAxis" (default), "x", "y" or "z".
  - `orient_to_selection` (boolean): Measure along the selection's own sides; default false.
  - `absolute_size_x` (number): explicit / reference: X size, metres (0 leaves X alone).
  - `absolute_size_y` (number): explicit / reference: Y size, metres (0 leaves Y alone).
  - `absolute_size_z` (number): explicit / reference: Z size, metres (0 leaves Z alone).
  - `absolute_size_center_x` (string): What stays put along X: "center" (default), "high", "low" or "origin" (the item's origin).
  - `absolute_size_center_y` (string): Along Y: "center", "high", "low" or "origin".
  - `absolute_size_center_z` (string): Along Z: "center", "high", "low" or "origin".
- **`vert.center`** — Center: move the selected points, edges or polygons (the whole mesh when none) so their bounding-box centre is 0 on the given axes of the fixed work plane or world, one undo step (BRQ-10).
  - `axis` (string, required): "all", "x", "y", "z", "xy", "yz" or "zx".
- **`poly.freeze`** — Freeze curves and subdivision surfaces of the active mesh into plain polygons (the selected polygons in Polygon mode, else all), one undo step. Arguments not given keep the last Freeze's values (defaults: faces, tess true, fixed true, 5°). Never opens the dialog here.
  - `face` (string): Curves become 0 / "faces", 1 / "polylines" or 2 / "twoPointPolygons" (2 is Operandi's).
  - `tess` (boolean): Freeze subdivision surfaces too (Tessellation); default true.
  - `fixed` (boolean): Fixed spans per curve segment; false uses cangle instead.
  - `cangle` (number): Curve Refinement Angle, radians (above 0, at most π), used when fixed is false.
  - `drill` (boolean): Accepted and ignored (not built yet).
  - `axis` (integer): Accepted and ignored (not built yet).
  - `disp` (boolean): Accepted and ignored (not built yet).
  - `deform` (boolean): Accepted and ignored (not built yet).
  - `morphSave` (boolean): Accepted and ignored (not built yet).
  - `morphName` (string): Accepted and ignored (not built yet).
- **`edge.addLoop`** — Add an edge loop across the edge a–b.
  - `a` (integer, required): Edge start vertex index.
  - `b` (integer, required): Edge end vertex index.
  - `t` (number, required): Position along a→b, 0–1.
- **`edge.addPoint`** — Add a point on the edge a–b.
  - `a` (integer, required): Edge start vertex index.
  - `b` (integer, required): Edge end vertex index.
  - `t` (number, required): Position along a→b, 0–1.
- **`edge.growQuads`** — Grow quads from the selected boundary edges. No arguments.
- **`edge.fillQuads`** — Fill the hole bounded by the selected edges with quads. No arguments.
- **`edge.split`** — Split the mesh along the selected edges. No arguments.
- **`edge.spinQuads`** — Spin the selected edges. No arguments.
- **`edge.join`** — Join each selected edge's ends.
  - `average` (boolean): At their average position (true) or not (false, default).
- **`edge.collapse`** — Collapse the selected edges. No arguments.
- **`edge.remove`** — Remove the selected edges. No arguments.
- **`edge.unbevel`** — Undo a bevel on the selected edges. No arguments.
- **`edge.subdivide`** — Subdivide the selected edges.
  - `count` (integer): New points per edge; omit for the plain one-cut Subdivide.
  - `percent` (number): With count 1: where the point goes along the edge, 0–1 (0.5 = middle).
- **`vert.new`** — Add a vertex to the active mesh.
  - `position` ([x, y, z]): Item-space position, metres (or give x, y and z).
  - `x` (number): Metres, with y and z.
  - `y` (number): Metres.
  - `z` (number): Metres.
- **`vert.split`** — Split the selected vertices. No arguments.
- **`vert.splitEdge`** — Split the edges at the selected vertices. No arguments.
- **`vert.align`** — Align the selected vertices.
  - `axes` ([bool, bool, bool]): Which of X, Y, Z to align; default all.
  - `uniform` (boolean): Uniform spacing; default false.
- **`vert.merge`** — Merge selected vertices closer than a distance.
  - `range` (string): "fixed" merges within dist; "auto" only coincident points. Left out: dist decides.
  - `dist` (number): Metres; default 0 (coincident only).
  - `keep` (boolean): Keep 1-point polygons (default false).
- **`vert.join`** — Join the selected vertices into one.
  - `average` (boolean): At their average position (true) or the first (false, default).
- **`vert.collapse`** — Collapse the selected vertices. No arguments.
- **`vert.remove`** — Remove the selected vertices from their polygons; a polygon left with fewer than three corners is deleted, and unselected points stay. No arguments.
- **`vert.removeEdge`** — Remove the selected vertices, keeping polygons. No arguments.
- **`delete`** — Delete the selection of the current mode: points take their polygons, edges dissolve, polygons go; unused points go too; items are deleted (the Delete and Backspace keys). No arguments.
- **`vert.weld`** — Weld vertices onto a target vertex.
  - `sources` (array of integers, required): Vertex indices to weld.
  - `target` (integer, required): Vertex index they move to.
- **`item.create`** — Add an item from the Items list's Add menu (camera, a light, a mesh...), alone selected. Without parent it goes after the selected item, as the Add menu places it; scripts that build a scene give parent.
  - `type` (string, required): Item type key; see the `types` list in command_help item.create.
  - `parent` (string): An item id: the new item becomes its last child (local transform at the parent's origin). "root": at the end of the scene root. Left out: after the selected item, as the Add menu does (the MCP bridge's command_run uses root then).
- **`operandi.kit.edit`** — Replay an owned kit edit plan on explicit item IDs. No running kit is required.
  - `plan` (object, required): Edit plan containing an operations array.
- **`item.pattern`** — Select, unselect or hide the items whose names match a pattern (Items list header).
  - `action` (string, required): "select", "unselect" or "hide".
  - `pattern` (string): Name pattern with * and ? wildcards; default "*".
  - `limit_to_children` (boolean): Only descendants of the selected items; default false.
- **`operandi.groups.borders`** — Select the edges between the polygon groups kept in an item tag (polygon_groups.rs).
  - `tag` (string, required): The item tag holding the groups (for example PLFG).
  - `item` (integer): The mesh item (default the active item).
  - `angle` (number): Degrees: only borders where the groups meet at more than this, their edges' bends averaged by length (default 0: every border).
- **`operandi.groups.parts`** — Set every polygon's Part tag to its group (prefix + group number), one undo step.
  - `tag` (string, required): The item tag holding the groups.
  - `item` (integer): The mesh item (default the active item).
  - `prefix` (string): Part name before the group number (default "Face ").
- **`operandi.groups.select`** — Select every polygon of the groups the selected polygons belong to; fillets:true adds the fillets next to them (a bent group between two or more others, angle: degrees of bend at least, default 5; ratio: its area at most this share of its largest neighbour's, default 0.06), again until none is left.
  - `tag` (string, required): The item tag holding the groups.
  - `item` (integer): The mesh item (default the active item).
  - `fillets` (boolean): Add the fillets next to the faces.
  - `angle` (number): With fillets: the least bend, degrees (default 5).
  - `ratio` (number): With fillets: the largest area share of a neighbour (default 0.06).
- **`operandi.groups.sets`** — Make one polygon selection set per group (prefix + group number), one undo step; at most 1024 sets.
  - `tag` (string, required): The item tag holding the groups.
  - `item` (integer): The mesh item (default the active item).
  - `prefix` (string): Set name before the group number (default "Face ").
- **`operandi.item.list`** — Read the items as JSON: id, name, kind (mesh, groupLocator, locator, camera, light, backdrop, environment, kit), parent, visible, tags {type: value} and groups (the item groups it is in, by name), in Items-list order. tag keeps the items that have a tag of that type; value also its value.
  - `tag` (string): Only items with a tag of this type.
  - `value` (string): With tag: only items whose tag has this value.
- **`operandi.scene.snapshot`** — Read the evaluated scene as JSON (kit API 2, docs/KITS.md): time {current, fps, start, end} (seconds), render {width, height, samples}, camera {world rows, fov (horizontal degrees), projection, lens_shift, focus_distance, dof, aperture_radius}, materials {tag: values, image files and OSL texture shaders (albedo_osl, roughness_osl, metallic_osl, specular_osl, opacity_osl, bump_osl) for inputs that change across a surface}, environment {image, intensity} or {kind, zenith, sky, ground, nadir, horizon, sky_exponent, ground_exponent, sun, sun_light, haze, disc_size, disc_color, disc_in_scatter, sky_gamma, clamp_sky_brightness, ground_albedo, intensity, visible_to_camera} or null, lights [{id, name, kind, world, intensity, color, shadows, sizes and angles}], scatters [{id, replicator, source, count, revision, matrices}], outputs [{id, name, effect, max_depth, occlusion_range, cryptomatte, filename, format}], meshes [{id, name, parent, visible, world, revision, instance_of, render {camera, shadows, reflection, refraction}}]. It reads the scene renders read (mesh stacks, animation at the current time). geometry adds points, polygons, tags, uvs and normals (per polygon corner) for those meshes. matrices: none (or scatter ids) leaves the copies' rows out of the other scatters, so a bridge that polls asks for them only when a scatter's revision changed. lxo:true adds the records an LXO import kept for kits. transforms:true answers only where things are, without evaluating materials, geometry or the environment: camera, lights and meshes {id, visible, world}, cheap enough for every tick.
  - `geometry` (string): Mesh item ids, comma-separated, or all: their evaluated geometry too.
  - `time` (number): Seconds: the scene at that moment (posed and evaluated) rather than the current time; the document doesn't move.
  - `matrices` (string): Which scatters carry their copies' world rows: all (default), none, or scatter ids ("<replicator>|<source>"), comma-separated.
  - `lxo` (boolean): Also the records an LXO import kept for kits (plug-in materials, node graphs and settings): lxo {source, items [{id, kind, name, item, channels, links, channel_links, gradients, keys}]}.
  - `transforms` (boolean): Only where things are: camera, lights and meshes {id, visible, world}, without evaluating materials, geometry or the environment.
- **`operandi.itemGroup.add`** — Add items to an item group by name (item_query.rs), making it when missing, as the Groups panel does.
  - `name` (string, required): The item group's name.
  - `items` (string): Item ids, comma-separated (default the selected items).
- **`operandi.itemGroup.remove`** — Remove items from an item group by name (item_query.rs).
  - `name` (string, required): The item group's name.
  - `items` (string): Item ids, comma-separated (default the selected items).
- **`operandi.scene.sample`** — Read items over a frame range as JSON (kit API 2): fps, start, end, step, render {width, height}, render_camera, items [{id, name, kind, parent, frames [{frame, world rows, visible, camera {projection, width, height, focal_length_mm, film_width_mm, film_height_mm, film_fit, fov_h, fov_v (degrees, after Film Fit), lens_shift, focus_distance, f_stop, dof, ortho_width}, light {kind, intensity, color, shadows, cone_angle, soft_edge, radius}}]}]. Each frame is posed by keys and the rig; mesh stacks aren't evaluated.
  - `items` (string, required): Item ids, comma-separated.
  - `start` (number): First frame (default the scene's start).
  - `end` (number): Last frame (default the scene's end).
  - `step` (number): Frames between samples (default 1).
- **`mesh.new`** — Add an empty mesh item and make it active.
  - `name` (string): Name for the new mesh; default "Mesh" (numbered when taken).
- **`select.item`** — Make an item the active (selected) item (the map's Select Item; was item.select, still accepted). Doesn't change the component mode; the select tool's item argument does the same in any mode.
  - `item` (item reference): Item id; omit to clear the item selection. op:<item>:<op> selects a Mesh Stack row, op:<item>:base its Base Mesh row.
  - `mode` (string): set (default: the only selected item), add (to the item selection, as the primary item), remove (from it) or toggle; 0-3 name the same, in that order.
  - `mask` (string): Accepted, not used yet (the map's mask).
- **`item.delete`** — Delete the active item; with `item`, that item whatever is selected (the rest of the selection stays); with only `children`, every selected item.
  - `children` (string): "delete" deletes their child items too; "root" moves them to the scene root in place (default).
  - `item` (item reference): The item to delete (an item id), or a mesh operation written op:<item>:<op> (Mesh Stack).
- **`item.name`** — Rename the active item, a shader-tree layer, or a Mesh Stack or selection operation.
  - `name` (string, required): New name, 1–1024 bytes.
  - `layer` (integer): A shader-tree layer id to rename instead (Operandi's own argument).
  - `item` (string): A mesh operation op:<item>:<op> or selection operation selop:<id>.
- **`item.visibility`** — Show or hide an item, as its eye in the Items list does: visible true shows it, false hides it, left out toggles. A hidden item hides its children in the 3D view too unless children is false.
  - `item` (integer): Item id; default the active item.
  - `visible` (boolean): true shows the item, false hides it; left out, the eye toggles.
  - `children` (boolean): When hiding: true (default, as the eye with Auto Hide Child Items on) hides its children with it; false hides only the item.
- **`item.parent`** — Parent an item to another (or to the scene root).
  - `item` (item reference): Item id (default the active item), or a mesh operation op:<item>:<op> to move it in its Mesh Stack (with position).
  - `parent` (integer): New parent's id; omit for the scene root.
  - `keep_position` (boolean): true (default, as dragging in the Items list): the item stays where it is in the world, so its local transform changes. false: its local transform is kept, so it moves with its new parent.
  - `position` (integer): With item:op:<item>:<op>, the op's new place in evaluation order (0 runs first).
- **`meshop.create`** — Add a mesh operation to the selected mesh, directly above the selected row of its Mesh Operations list (on top when none is selected). Polygons selected on the Base Mesh become its Select by Index.
  - `type` (string, required): Op type, such as prim.cube.item, poly.bevel.item, pmodel.meshmerge (Merge Meshes), boolean.meshop.item, solidDrill.meshop.item or axisDrill.meshop.item; command_help meshop.create lists every type (types).
  - `mode` (integer): Accepted, not used yet.
  - `category` (string): Accepted, not used yet.
  - `applyDefaultPreset` (boolean): Accepted, not used yet.
- **`meshop.falloffAdd`** — Add a new falloff item (Linear, Radial, Cylinder or Noise) placed where the mesh is and fitted to the operation's shape, and link it into the operation's Falloffs as a new row on top. The falloff shapes only the operations it is linked to.
  - `type` (string, required): linear, radial, cylinder or noise; weightmap adds a Weight Map Falloff (set its map with meshop.falloffSet map:); group adds a new, empty falloff group.
  - `op` (string): The op, op:<item>:<op>; default the selected one.
  - `group` (integer): A falloff group's item id: work on that group's rows instead of the op's own.
- **`meshop.falloffGroup`** — Wrap falloff rows in a new falloff group where the lowest of them was, as the row menu's Group does. The rows keep their order and settings; the group row gets a new row's settings.
  - `falloffs` (array of integers, required): The falloff items whose rows to group.
  - `op` (string): The op, op:<item>:<op>; default the selected one.
  - `group` (integer): A falloff group's item id: work on that group's rows instead of the op's own.
- **`meshop.falloffLink`** — Link an existing falloff item into a mesh operation's Falloffs as a new row on top. One falloff can feed several operations, but not the same one twice.
  - `falloff` (integer, required): The falloff item's id.
  - `op` (string): The op, op:<item>:<op>; default the selected one.
  - `group` (integer): A falloff group's item id: work on that group's rows instead of the op's own.
- **`meshop.falloffLinkSet`** — Set one falloff row of a mesh operation: Enable, Invert and Blend belong to the row, not the falloff item, so a shared falloff can blend differently on each operation. Rows are evaluated bottom first; the bottom row that's on starts the weight, so its Blend changes nothing. Settings not given keep their value.
  - `falloff` (integer, required): The falloff item's id.
  - `op` (string): The op, op:<item>:<op>; default the selected one.
  - `group` (integer): A falloff group's item id: work on that group's rows instead of the op's own.
  - `enable` (boolean): The row is used (true) or skipped.
  - `invert` (boolean): Use 1 minus the falloff's weight.
  - `blend` (string): override, add, subtract, multiply, min or max: how the row combines with the rows below it.
- **`meshop.falloffMove`** — Move a falloff row of a mesh operation to a new place among its rows. position counts from the bottom row (0), which is evaluated first.
  - `falloff` (integer, required): The falloff item's id.
  - `position` (integer, required): The row's new place, 0 = bottom.
  - `op` (string): The op, op:<item>:<op>; default the selected one.
  - `group` (integer): A falloff group's item id: work on that group's rows instead of the op's own.
- **`meshop.falloffSet`** — Set a falloff item's layers: {"first": <falloff>, "added": [[<falloff>, <mix>], ...]}, as scene files save them. Only Linear, Radial, Cylinder and Noise layers (and Invert) are taken. For a Weight Map Falloff, give map and/or strength instead.
  - `falloff` (integer, required): The falloff item's id.
  - `layers` (object): The layers, as JSON.
  - `map` (string): A Weight Map Falloff's weight map, by name; none reads no map (every point weighs 1).
  - `strength` (number): A Weight Map Falloff's Strength, percent (100 = full).
- **`meshop.falloffUnlink`** — Take a falloff item out of a mesh operation's Falloffs. The falloff item stays in the scene (delete it with item.delete).
  - `falloff` (integer, required): The falloff item's id.
  - `op` (string): The op, op:<item>:<op>; default the selected one.
  - `group` (integer): A falloff group's item id: work on that group's rows instead of the op's own.
- **`meshop.falloffUngroup`** — Put a falloff group row's rows back where the group row was, as the row menu's Ungroup does. The group item stays.
  - `falloff` (integer, required): The falloff group's item id.
  - `op` (string): The op, op:<item>:<op>; default the selected one.
  - `group` (integer): A falloff group's item id: the group row is in that group's rows instead of the op's own.
- **`deformer.enable`** — Turn a mesh operation on or off (its eye); off passes its input through.
  - `deformer` (string): The op, op:<item>:<op>; default the selected one.
  - `enable` (boolean): Default true.
- **`deformer.freeze`** — Freeze a mesh operation and every op below it into the Base Mesh; the ops above stay live. With duplicate, the frozen copy is a new mesh item.
  - `duplicate` (boolean): Freeze into a new mesh item; default false.
  - `deformer` (string): The op, op:<item>:<op>; default the selected one.
  - `mesh` (integer): Accepted, not used yet.
- **`deformer.rebind`** — Rebind a Wrap mesh operation, as its Rebind button does: stick each point of the step's input to its nearest spot on the Target as they are now, and save that binding with the step. Refuses when the op isn't a Wrap or has no Target.
  - `deformer` (string): The Wrap op, op:<item>:<op>; default the selected one.
- **`deformer.stash`** — Store the mesh coming into a Stash step now (its Stash and Update Stash buttons): the step then passes that stored copy on, so the steps below can change without the steps above recomputing. With clear, forget it and pass the live mesh. Refuses when the op isn't a Stash step or a step below it failed. One undo step.
  - `deformer` (string): The Stash step, op:<item>:<op>; default the selected one.
  - `clear` (boolean): Forget the stored mesh; default false.
- **`operandi.meshStack.place`** — Place nodes on a mesh item's Mesh Stack graph level (stack:<item>), saved with the stack: base, result, op:<id>, sel:<id>, falloff:<id> or item:<id>, each key@x/y as drawn. forget drops nodes' places (a selection or falloff node no step uses leaves the level). Layout only, never the result. One undo step.
  - `item` (integer, required): The mesh item whose stack it is.
  - `place` (string): Places, key@x/y,... (op:3@120/40).
  - `forget` (string): Keys whose places to forget, key,...
- **`operandi.meshStack.unplug`** — Take a step off its Mesh Stack's chain: it keeps its settings but isn't evaluated, so the mesh passes through, and it moves to the top of the op list, shown under Unplugged. unplugged:false puts it back where it stands now (move it with item.parent first). One undo step.
  - `deformer` (string): The step, op:<item>:<op>; default the selected one.
  - `unplugged` (boolean): Off the chain (default true) or back on it.
- **`operandi.effector.mode`** — Set an effector item's Deformation Mode: world reads the effector's move in the world; local reads it against each deformed mesh's setup placement, as if the mesh were still at rest; the three local rotation modes apply only the effector's turn. One undo step.
  - `mode` (string, required): world, local, localYZ, localXZ or localXY.
  - `item` (integer): The effector item (default the active item).
- **`operandi.effector.setRest`** — Make an effector item's rest pose its current local transform. The meshes it drives go back to their undeformed shape until the effector moves again. One undo step.
  - `item` (integer): The effector item (default the active item).
- **`operandi.cage.add`** — Add a Cage Deformer step on top of a mesh's Mesh Stack, reading another mesh item as its cage, and bind it at once: moving or deforming the cage then moves the mesh inside with it. Default: select the cage, then the mesh last. One undo step.
  - `item` (integer): The mesh to deform (default the last selected item).
  - `cage` (integer): The cage mesh item (default the first other selected item).
- **`operandi.cage.bind`** — Bind or rebind a Cage Deformer step, as its Bind button does: the cage's points as they are now (its own stack included) become its rest shape, so the mesh stays where it is until the cage moves again. One undo step.
  - `deformer` (string): The step, op:<item>:<op> (default: item's top cage step, else the selected step).
  - `item` (integer): A mesh whose top Cage Deformer step to bind.
- **`operandi.cage.query`** — Read the Cage Deformer steps as JSON: steps (item, name, op, deformer, enabled, cage, cageName, cagePoints, strength, bound, restPoints, points; problem when the step has one). item limits it to one item's steps.
  - `item` (integer): Only this item's steps.
- **`operandi.curveDeformer.clearCurve`** — Set the Curve Item of a Spline Deformer, Bezier Deformer or Curve Constraint step back to none: it follows the mesh's own curves again. One undo step.
  - `deformer` (string): The step, op:<item>:<op>; default the selected one.
- **`operandi.curveDeformer.query`** — Read the Spline Deformer, Bezier Deformer and Curve Constraint steps as JSON: steps (item, name, op, deformer, type, curveItem, index, source own/item/missing, and with a Curve Item its curveItemName and curves; problem when the step has one). item limits it to one item's steps.
  - `item` (integer): Only this item's steps.
- **`operandi.curveDeformer.setCurve`** — Make a Spline Deformer, Bezier Deformer or Curve Constraint step follow a curve of another mesh item (Curve Index counts that item's curves), live where the item sits and as its own stack shapes it. curve:0 goes back to the mesh's own curves. One undo step.
  - `deformer` (string): The step, op:<item>:<op>; default the selected one.
  - `curve` (integer): The curve item's id; 0 clears it.
- **`cable.simulate`** — Simulate a Cable Sim mesh operation, as its Simulate button does: pin the drawn cable's ends to parts of the scene, solve every sample from Start Frame to End Frame with collision, and save the bake with the step. Refuses when the op isn't a Cable Sim or no end can be pinned.
  - `deformer` (string): The Cable Sim op, op:<item>:<op>; default the selected one.
- **`cable.assignSlots`** — Write the slot order that sorts the wires round each sheath mouth by their exit angle (at the current time) into the Cable Geometry step's Slot Order, as its Assign Slots button does. Refuses when the op isn't a Cable Geometry or there is nothing to sort.
  - `deformer` (string): The Cable Geometry op, op:<item>:<op>; default the selected one.
- **`mesh.freeze`** — Freeze the selected mesh's whole Mesh Stack into a plain mesh. No arguments.
- **`mirror.clone.create`** — Add a Mirror mesh operation (a Clone Effector with a pmodel.mirror generator) to the selected mesh, as meshop.create does. No arguments.
- **`array.clone.create`** — Add an Array mesh operation (a Clone Effector with a pmodel.array generator) to the selected mesh, as meshop.create does. No arguments.
- **`deformer.selectBaseMesh`** — Edit Base Mesh on or off: direct tools then edit the mesh's Base Mesh, with the stack's result drawn as a ghost.
  - `item` (integer): Item id; default the active item.
  - `select` (boolean): Default true.
- **`meshblend.new`** — Make a MeshBlend Item: a new mesh whose Mesh Stack blends the selected meshes (all Primaries, unioned) as smooth surfaces. The new item is selected and the sources are hidden, so only the result draws (they still shape it). No arguments.
- **`meshblend.addSource`** — Add a mesh to a MeshBlend Item with a role. A Trim acts on the Primaries in of, or on every Primary when of is left out. The mesh is hidden; it still shapes the result.
  - `item` (integer): Item id; default the active item.
  - `source` (integer, required): The mesh item to add.
  - `role` (string): primary (default), subtract or intersect.
  - `of` (array): For a Trim: the Primary mesh ids it acts on.
- **`meshblend.role`** — Change a MeshBlend source's role (primary, subtract or intersect). A new Trim acts on every Primary until Trim or Untrim changes that.
  - `item` (integer): Item id; default the active item.
  - `source` (integer, required): The source mesh.
  - `role` (string, required): primary, subtract or intersect.
- **`meshblend.trim`** — Relate Trims to Primaries: each Trim in source then acts on each Primary in of.
  - `item` (integer): Item id; default the active item.
  - `source` (array, required): The Trim mesh id, or a list of them.
  - `of` (array, required): The Primary mesh id, or a list of them.
- **`meshblend.untrim`** — Remove relationships: each Trim in source stops acting on each Primary in of.
  - `item` (integer): Item id; default the active item.
  - `source` (array, required): The Trim mesh id, or a list of them.
  - `of` (array, required): The Primary mesh id, or a list of them.
- **`meshblend.clearRole`** — Take a source out of a MeshBlend Item; it is an ordinary mesh again and is shown, unless another MeshBlend still uses it.
  - `item` (integer): Item id; default the active item.
  - `source` (integer, required): The source mesh.
- **`meshblend.source`** — Set a MeshBlend source's settings: enabled (in the result or not), subdivision (0-3, how finely its smooth surface becomes polygons) and keepCage (use the cage's points).
  - `item` (integer): Item id; default the active item.
  - `source` (integer, required): The source mesh.
  - `enabled` (boolean): In the result or not.
  - `subdivision` (integer): 0 to 3; 0 uses the cage as it is.
  - `keepCage` (boolean): Use the cage's points instead of the smooth surface.
- **`meshblend.strip`** — Give one strip of a MeshBlend Item its own Width and Profile (Override Defaults), or a width that tapers from startWidth to endWidth, by the strip's stable id as the MeshBlend panel lists it. clear removes the override.
  - `item` (integer): Item id; default the active item.
  - `id` (string, required): The strip, like 3-7-0 (its two sources' ids and its place).
  - `override` (boolean): Override Defaults on or off; default on for a new override.
  - `width` (number): Its Strip Width, a distance.
  - `profile` (number): Its Strip Profile in percent, 0 to 200.
  - `taper` (boolean): Taper on or off: the width runs from startWidth at the strip's Start end to endWidth at the other. Turning it on fills both with the strip's current width unless given. A strip that closes on itself has no ends and ignores it.
  - `startWidth` (number): Its width at the Start end while tapered, a distance.
  - `endWidth` (number): Its width at the far end while tapered, a distance.
  - `clear` (boolean): Remove the override.
- **`meshblend.convert`** — Freeze a MeshBlend Item's result into an ordinary mesh: in place, or as a new mesh item with duplicate.
  - `item` (integer): Item id; default the active item.
  - `duplicate` (boolean): Make a new mesh item; default false.
- **`selop.indexcreate`** — Give the selected mesh operation a Select by Index of the polygons selected on its Base Mesh. No arguments.
- **`selop.selection`** — Edit a mesh operation's Select by Index from the polygons selected on its Base Mesh.
  - `mode` (string): set (default), clear, add or remove; or 0 to 3.
  - `item` (string): The op, op:<item>:<op>; default the selected one.
- **`selop.create`** — Add a selection operation (index.selop.item, selbyrange.selop.item, pattern.selop.item, previous.selop, operandi.selset.selop, or operandi.group.selop for a new, empty selection group) on top of a mesh operation's Selection input, or of a selection group's rows.
  - `type` (string): The selection operation's type; required unless existing is given.
  - `existing` (integer): Link this selection item, already in the scene, instead of making a new one.
  - `item` (string): The op, op:<item>:<op>; default the selected one.
  - `group` (integer): A selection group's item id: work on that group's rows instead of the op's own.
- **`selop.edit`** — Change values of, or remove, a mesh operation's selection operation (0 = bottom).
  - `index` (integer, required): Which selection operation, from the bottom (0).
  - `values` (object): Values to set: enable, invert, blendmode (override, add, subtract, multiply), convertfrom, tightconvert, space (model or world on geometric rules), and the kind's own (index, start, end, step, pattern, source, name).
  - `remove` (boolean): Remove it instead.
  - `position` (integer): Move it to this place instead, 0 = bottom.
  - `item` (string): The op, op:<item>:<op>; default the selected one.
  - `group` (integer): A selection group's item id: work on that group's rows instead of the op's own.
  - `space` (string): Geometric measurement space: model or world.
- **`selop.group`** — Wrap selection rows in a new selection group where the lowest of them was, as the row menu's Group does. The rows keep their order and settings; the group row gets a new row's settings.
  - `rows` (array of integers, required): The rows, counted from the bottom (0).
  - `item` (string): The op, op:<item>:<op>; default the selected one.
  - `group` (integer): A selection group's item id: work on that group's rows instead of the op's own.
- **`selop.ungroup`** — Put a selection group row's rows back where the group row was, as the row menu's Ungroup does. The group item stays.
  - `index` (integer, required): The group row, counted from the bottom (0).
  - `item` (string): The op, op:<item>:<op>; default the selected one.
  - `group` (integer): A selection group's item id: work on that group's rows instead of the op's own.
- **`item.drop`** — Run a Drop Action, as when dragging items onto another in the Items list.
  - `action` (string, required): Drop action key; see the `actions` list in command_help item.drop.
  - `destination` (integer): The item dropped onto; default the last selected item, with the items selected before it as the sources (the Setup toolset's Match buttons).
  - `sources` (array of integers): Items dropped; default the item selection in order (without destination, all but the last).
  - `ray_origin` ([x, y, z]): Place / Place and Align only: world-space ray start, metres.
  - `ray_direction` ([x, y, z]): Place / Place and Align only: world-space ray direction.
- **`item.transform`** — Set an item's transform (one undo step). Values are absolute; channels not given keep their value.
  - `item` (integer): Item id; default the active item.
  - `translation` ([x, y, z]): Position relative to the parent, metres, absolute.
  - `rotation` ([x, y, z]): Euler angles, radians, absolute (X then Y then Z, as scene_info reports).
  - `scale` ([x, y, z]): Scale factors, absolute (1 = unscaled).
  - `shear` ([x, y, z]): The lean as [XY, XZ, YZ], absolute (0 = none): XY is how far the item's Y axis leans toward X per unit of Y, XZ Z toward X, YZ Z toward Y.
- **`symmetry.set`** — Set modelling symmetry.
  - `axis` (string): "off" (default), "x", "y" or "z".
  - `offset` (number): Symmetry plane offset along the axis, metres; default 0.
- **`select.symmetrical`** — Add the symmetrical counterparts of the selection. No arguments.
- **`operandi.cloud.set`** — Set Point Cloud: mesh item (default the active item) becomes a points-only cloud, as the Replica tools make: points place the copies' pivots (item space, metres), rotations (XYZ angles in radians, as item rotations) and scales (factors; one number is a uniform scale) go in the cloud's Replica Rotation and Replica Scale maps, one per point. Each point's instance id is its index, so rewriting a cloud with as many points keeps every copy's random values. Point a Replicator's Point Source at the item (operandi.replicator.set) to place copies there. One undo step; a list of the wrong length or a value that isn't finite is refused and nothing changes.
  - `item` (integer): Mesh item id; default the active item.
  - `points` (array, required): Points as [x, y, z] lists.
  - `rotations` (array): Per point [x, y, z] rotation in radians; default none.
  - `scales` (array): Per point [x, y, z] scale, or one number for a uniform scale; default 1.
- **`operandi.generator.set`** — Sets kind (surface or curve, matching the item), source mesh ID, spacing in metres, seed and align.
  - `item` (integer, required): The item ID.
  - `settings` (object, required): Settings in scene-file JSON format. Omitted fields take their defaults. In a typed line, enclose the JSON object in another pair of braces.
- **`operandi.pushApart.set`** — Sets input item ID, shape, mode, padding in metres, iterations and remove_leftovers.
  - `item` (integer, required): The item ID.
  - `settings` (object, required): Settings in scene-file JSON format. Omitted fields take their defaults. In a typed line, enclose the JSON object in another pair of braces.
- **`operandi.replicator.detach`** — Detaches the given instance IDs at Display Density and selects the new roots.
  - `item` (integer, required): The item ID.
  - `ids` (array of integers, required): Picked instance IDs, distinct from item IDs.
- **`operandi.replicator.set`** — Sets the Instancer's Properties in scene-file units, including point_source and prototype item IDs, density and display_density in percent, and overrides by instance ID.
  - `item` (integer, required): The item ID.
  - `settings` (object, required): Settings in scene-file JSON format. Omitted fields take their defaults. In a typed line, enclose the JSON object in another pair of braces.
- **`operandi.anim.query`** — Read animation state as JSON: current frame, fps, scene and current range, time display, Auto Key, snap, real time, end behavior, key time, playing, pending edits, markers, and each animated channel's keys (frame, value, slopes), value now and values at frames.
  - `channels` (string): Only these channels, item:name,...
  - `item` (integer): Only this item's channels.
  - `frames` (string): Frames to read each curve at, comma separated.
- **`operandi.channel.state`** — Read channel states as JSON: for each channel its item:name (layer:id:name for a shader layer), value now, whether it can hold keys, and its state: static, animated (keys, none at the key time), key, edited (not keyed yet), driven (a link, constraint or node wire sets it) or driver (it feeds a link).
  - `channels` (string): These channels, item:name or layer:id:name, comma separated.
  - `item` (integer): Every keyable channel of this item (default the selected item).
  - `layer` (integer): Every keyable channel of this shader-tree or environment layer.
- **`operandi.rig.query`** — Read rig pieces as JSON: id, kind, label, item, targets, refs, channels (name: value), missing, broken, inputs, outputs; with item, also its evaluated world (position, rotation XYZ radians, scale, axes), driven channels, whether it drives a piece, and its pivot.
  - `item` (integer): Only this item's pieces, plus its evaluated world.
- **`operandi.rig.compensation`** — Turn Compensation on or off (on: toggle, true or false). Rig commands default to it.
  - `on` (string): toggle (default), true or false.
- **`operandi.rig.constrain`** — Apply a constraint, one undo step. kind: position, rotation, scale, transform, direction, distance, path, pathPosition or pathNormal. items and targets as id lists (default the selection: first picked = item, the rest = targets; multiple:true = every item but the last gets its own constraint on the last). compensate keeps the item where it is (default Compensation).
  - `kind` (string, required): Constraint kind.
  - `items` (string): Constrained item ids, comma separated.
  - `targets` (string): Target item ids (curve items for paths), comma separated.
  - `multiple` (boolean): Each item gets its own constraint on the last selected.
  - `compensate` (boolean): Keep the item where it is (default Compensation).
- **`operandi.rig.unconstrain`** — Remove constraints of kind from items (default the selection), one undo step.
  - `kind` (string, required): Constraint kind.
  - `items` (string): Item ids, comma separated.
- **`operandi.rig.remove`** — Delete a rig piece (its keys go too), one undo step; a dynamic parent with compensate keeps the item where it is.
  - `piece` (integer, required): Rig piece id.
  - `compensate` (boolean): Keep the item where it is (default Compensation).
- **`operandi.rig.rename`** — Give a rig piece (constraint, link, modifier, IK solver) its own name in the Items list and Schematic, one undo step; an empty name goes back to the kind's label.
  - `piece` (integer, required): The rig piece.
  - `name` (string): The new name (empty: the kind's label).
- **`operandi.rig.set`** — Set a channel of a rig piece, one undo step; Auto Key keys it as for any channel. Names as operandi.rig.query lists them (influence 0-1, weight.0, axis 0/1/2, roll radians, percent 0-1...).
  - `piece` (integer, required): Rig piece id.
  - `channel` (string, required): Channel name.
  - `value` (number, required): New value.
- **`operandi.rig.upVector`** — Up vector of a direction constraint: item (its position defines up), with axis X/Y/Z (that item's axis is up); no item removes it (back to the Up Vector channels). One undo step.
  - `piece` (integer, required): Direction constraint id.
  - `item` (integer): Up item id; omit to remove.
  - `axis` (string): X, Y or Z: use that item's axis.
- **`operandi.rig.dynamicParentAdd`** — Add dynamic parents to item (default the selection: first picked = child, the rest = parents), one undo step. Index 0 is World. compensate keeps the child where it is.
  - `item` (integer): The child item id.
  - `parents` (string): Parent item ids, comma separated.
  - `compensate` (boolean): Keep the child where it is (default Compensation).
- **`operandi.rig.dynamicParentSet`** — Set the dynamic parent index, one undo step. compensate rewrites the offsets so nothing jumps; key (default: when Parent is animated and Auto Key is on) keys the switch and its offsets, stepped.
  - `item` (integer): The child item id.
  - `piece` (integer): Or the dynamic parent piece id.
  - `parent` (integer, required): 0 = World, 1.. = the parents in order.
  - `compensate` (boolean): Keep the child where it is (default Compensation).
  - `key` (boolean): Key the switch and offsets now.
- **`operandi.rig.dynamicParentRemove`** — Delete the item's dynamic parent, one undo step; compensate rewrites the item's own transform so it stays where it is now.
  - `item` (integer): The child item id (default the selection).
  - `compensate` (boolean): Keep the item where it is (default Compensation).
- **`operandi.rig.parent`** — Parent items to parent (default the selection: the last picked is the parent), one undo step; compensate keeps them where they are.
  - `items` (string): Child item ids, comma separated.
  - `parent` (integer): Parent item id.
  - `compensate` (boolean): Keep them where they are (default Compensation).
- **`operandi.rig.unparent`** — Unparent items (default the selection), one undo step; compensate keeps them where they are.
  - `items` (string): Item ids, comma separated.
  - `compensate` (boolean): Keep them where they are (default Compensation).
- **`operandi.rig.insert`** — Insert item above child in the hierarchy, one undo step; compensate keeps them where they are.
  - `item` (integer): The new parent.
  - `child` (integer): The item that goes under it.
  - `compensate` (boolean): Keep them where they are (default Compensation).
- **`operandi.rig.extract`** — Extract item from the hierarchy, one undo step; compensate keeps everything where it is.
  - `item` (integer): Item id (default the selection).
  - `compensate` (boolean): Keep them where they are (default Compensation).
- **`operandi.rig.pivot`** — Set the pivot position and/or rotation (x,y,z; metres and radians, in the item's space), one undo step; the geometry doesn't move.
  - `item` (integer): Item id (default the active item).
  - `position` (string): Pivot position x,y,z.
  - `rotation` (string): Pivot rotation x,y,z (radians).
- **`operandi.rig.linkAdd`** — Link driven (item:channel) to driver (item:channel), one undo step. mode direct (default: the raw value, no unit conversion) or relationship (through a curve keyed with operandi.rig.relationshipKey). Groups (pos, a vector user channel) link component by component; text channels are refused.
  - `driven` (string, required): The driven channel, item:name.
  - `driver` (string, required): The driver channel, item:name.
  - `mode` (string): direct (default) or relationship.
- **`operandi.rig.linkRemove`** — Remove a link by piece, or every link driving driven (item:channel, or a group), one undo step.
  - `piece` (integer): The link piece id.
  - `driven` (string): The driven channel, item:name.
- **`operandi.rig.relationshipKey`** — Store a key on a relationship link's curve: driver and driven values (default the driver's current value and the driven channel's own value), smooth-flat, holding outside the keys. One undo step.
  - `piece` (integer, required): The relationship link id.
  - `driver` (number): Driver value.
  - `driven` (number): Driven value.
- **`operandi.rig.relationshipKeyRemove`** — Delete the relationship key at driver (default the driver's current value), one undo step.
  - `piece` (integer, required): The relationship link id.
  - `driver` (number): Driver value of the key.
- **`operandi.rig.userChannelAdd`** — Add a user channel to item (default the active item), one undo step. type float, distance, angle, percentage, time, integer, boolean, choice, string or divider; mode scalar, xy, xyz, rgb, rgba, uv or uvw (name.X... channels); default (the starting value; there is no value: argument), min, max; choices for a choice.
  - `item` (integer): Item id (default the active item).
  - `name` (string, required): Channel name (no spaces).
  - `display` (string): Display name.
  - `type` (string): Value type (default float).
  - `mode` (string): Components (default scalar).
  - `default` (number): Default value.
  - `min` (number): Minimum.
  - `max` (number): Maximum.
  - `choices` (string): Choice names, comma separated.
- **`operandi.rig.userChannelEdit`** — Edit a user channel, one undo step; renaming keeps its keys and links.
  - `item` (integer): Item id (default the active item).
  - `name` (string, required): Channel name.
  - `rename` (string): New name.
  - `display` (string): Display name.
  - `min` (number): Minimum.
  - `max` (number): Maximum.
  - `default` (number): Default value.
  - `type` (string): New value type for a number channel (CHL-76); it keeps its name and place.
  - `removeMin` (boolean): Remove the minimum (CHL-75).
  - `removeMax` (boolean): Remove the maximum (CHL-75).
- **`operandi.rig.userChannelRemove`** — Delete a user channel, its keys and every link using it, one undo step (the status line says how many links went).
  - `item` (integer): Item id (default the active item).
  - `name` (string, required): Channel name.
- **`operandi.rig.userChannelSet`** — Set a user channel's value (name.X for one component of a vector channel), one undo step; Auto Key keys it like any channel edit.
  - `item` (integer): Item id (default the active item).
  - `name` (string, required): Channel name.
  - `value` (number): The value: percents 0–1, angles radians, true/false for a boolean.
  - `text` (string): A String channel's text (instead of value).
- **`operandi.channelSet.create`** — Create a channel set from the named or selected channels, one undo step; it becomes the current set and its panel shows over the 3D view.
  - `name` (string): Its name (default Channel Set).
  - `channels` (string): item:name,... (default the channel selection, UIC-119).
- **`operandi.channel.lock`** — Lock or unlock channels, one undo step. A locked channel refuses value edits (item.channel, transform.channel, userChannelSet); reading and keying stay allowed.
  - `channels` (string): item:name,... (default the channel selection, UIC-119).
  - `lock` (boolean): true locks, false unlocks; left out it toggles (locks unless every channel is locked).
- **`operandi.channel.haulAssign`** — Assign a mouse button and direction to channels for Channel Haul, one undo step (Assign Hauling); none when nothing changes. A channel with no assignment hauls with the left button sideways.
  - `channels` (string): item:name,... (default the channel selection, UIC-119).
  - `button` (string, required): left, middle or right.
  - `axis` (string, required): sideways or up.
- **`operandi.channel.haulClear`** — Clear the Channel Haul assignments of the named channels (channels:), or of every channel of the named items (items:), one undo step (Clear Hauling); none when nothing changes.
  - `channels` (string): item:name,...
  - `items` (string): Item ids, comma separated; clears every assignment on those items.
- **`operandi.channel.setValues`** — Set number channels to the given values, one per channel in order, as one undo step (Channel Haul); none when every value is already there. A locked, driven or locked-item channel refuses the whole command. time: is where Auto Key puts keys.
  - `channels` (string): item:name,... (default the channel selection, UIC-119).
  - `values` (string, required): Numbers, comma separated, one per channel.
  - `time` (number): Seconds: the key time keys land at (default the current key time).
- **`operandi.channel.selectItems`** — Select the items that drive (direction:input) or are driven by (direction:output) the channels, from the rig's pieces and channel links.
  - `direction` (string, required): input or output.
  - `channels` (string): item:name,... (default the channel selection, UIC-119).
- **`operandi.key.removeValue`** — Delete every key of the channels and leave each static at its first key's value, one undo step.
  - `channels` (string): item:name,... (default the channel selection, UIC-119).
- **`operandi.channelSet.add`** — Add channels to a channel set, one undo step; ones already in it stay where they are.
  - `set` (integer): Channel set id (default the current set).
  - `channels` (string): item:name,... (default the channel selection, UIC-119).
- **`operandi.channelSet.remove`** — Remove channels from a channel set (all:true empties it), one undo step.
  - `set` (integer): Channel set id (default the current set).
  - `channels` (string): item:name,... (default the channel selection, UIC-119).
  - `all` (boolean): Remove every channel.
- **`operandi.channelSet.move`** — Move one row of a channel set to to: (0 is the top) or by: rows, one undo step.
  - `set` (integer): Channel set id (default the current set).
  - `channel` (string, required): The row, item:name.
  - `to` (integer): New place, 0 = top.
  - `by` (integer): Rows to move, negative = up.
- **`operandi.channelSet.rename`** — Rename a channel set, one undo step.
  - `set` (integer): Channel set id (default the current set).
  - `name` (string, required): New name.
- **`operandi.channelSet.delete`** — Delete a channel set, one undo step; the channels themselves are untouched.
  - `set` (integer): Channel set id (default the current set).
- **`operandi.channelSet.current`** — Pick the channel set whose panel shows over the 3D view, or none; view state, not an undo step.
  - `set` (string): Channel set id, or none.
- **`operandi.rig.bindUserChannel`** — Add a user channel of the same kind to target (named after the channel unless name is given) and link the channel to it, one undo step; the channel becomes driven.
  - `channel` (string, required): The channel to drive, item:name.
  - `target` (integer, required): Item that gets the user channel.
  - `name` (string): User channel name.
- **`operandi.rig.modifierAdd`** — Add a modifier, one undo step. kind expression, blend, math, clamp or switch; output item:channel it drives (optional: a modifier added without one only exists until wired); inputs as name=item:channel,... (A, B, Blend, Min, Max, Index, or an expression's variable names; up to 16); expr the expression (RG-60 syntax); op for math: add, subtract, multiply, divide, min, max or power.
  - `kind` (string, required): Modifier kind.
  - `output` (string): The driven channel, item:name.
  - `inputs` (string): Inputs, name=item:channel, comma separated.
  - `expr` (string): Expression text.
  - `op` (string): Math operation.
  - `item` (integer): Item it belongs to before its output is wired. Defaults to the selected item. Use 0 to add it without an item.
- **`operandi.rig.modifierSet`** — Edit a modifier, one undo step: output item:channel, inputs name=item:channel,... (name= unwires), expr, op. Loops are refused.
  - `piece` (integer, required): The modifier id.
  - `output` (string): The driven channel, item:name.
  - `inputs` (string): Inputs, name=item:channel, comma separated.
  - `expr` (string): Expression text.
  - `op` (string): Math operation.
- **`operandi.rig.bake`** — Bake items (default the selection) over the current range (or start..end frames): their evaluated transforms become keys on every frame and their rig pieces are disabled, not deleted. One undo step.
  - `items` (string): Item ids, comma separated.
  - `start` (number): First frame (default the current range's).
  - `end` (number): Last frame (default the current range's).
- **`operandi.rig.schematic`** — Read the rig as Schematic nodes and wires: nodes (key item:<id> or piece:<id>, label, kind, inputs, outputs, broken, column) and wires (from, from_port, to, to_port, piece). No arguments.
- **`operandi.rig.schematicArrange`** — Lay out a workspace's nodes left to right (or top to bottom with vertical:true) by data flow, ordered to cut wire crossings, one undo step. Pinned nodes (operandi.graph.pin) never move: the rest lines up with them and slides past them (NG-212e). With nodes, just those (even hand-placed ones); without, every node not moved by hand since the last Arrange, placed below the hand-placed ones.
  - `workspace` (integer, required): The workspace id (operandi.rig.workspaces).
  - `nodes` (string): Node keys to arrange, comma-separated (item:<id>, piece:<id>).
  - `vertical` (boolean): Lay the nodes out top to bottom, for a Schematic whose flow runs down (NG-212); groups go as blocks either way (NG-212c).
  - `compact` (boolean): Space the nodes for their compact size, for a Schematic that draws them compact (NG-212a).
  - `safeZone` (number): The smallest gap between two nodes, in page units (NG-212f; default 24).
- **`operandi.rig.schematicChannels`** — Map channels on their items' nodes, one undo step: each channel's item comes onto the page (at at:, else arranged below) and the channel is mapped as an output (as:input for an input), the same on every page. Channels already shown there are left as they are.
  - `workspace` (integer, required): The workspace id.
  - `channels` (string, required): item:name pairs, comma-separated: 3:pos.X,3:rot.Y.
  - `at` (string): x/y on the page for items not on it yet.
  - `as` (string): output (the default) or input.
- **`operandi.graph.map`** — Map a channel on an item node, one undo step: as:input lets the graph drive it, as:output lets the graph read it, as:none removes the port and its wires. The mapping is the node's, the same on every Schematic page. Refused with the reason when it would loop, is already mapped, or would remove a locked wire.
  - `level` (string): The graph level; only rig for now (the default).
  - `node` (string, required): The item node: item:<id>.
  - `channel` (string, required): The channel: pos, pos.X, world, or a user channel's name.
  - `as` (string, required): input, output or none.
- **`operandi.graph.group`** — Group the nodes, one undo step: nodes (and groups) that sit in the same group, or at the top, go into a new group there. The group's ports follow from the wires that cross its edge (NG-59), so the result never changes. Refused with fewer than two nodes or nodes from different groups.
  - `nodes` (string, required): Node or group keys, comma-separated: item:3,piece:7,group:12.
  - `name` (string): The group's name (Group, Group 2... by default).
- **`operandi.graph.ungroup`** — Ungroup, one undo step: the group's nodes and groups go back where the group was. The wires never change (NG-57).
  - `group` (string, required): The group: group:<id> or its id.
- **`operandi.graph.groupPortAdd`** — Add a kept group port, one undo step: an input (with the member inputs it feeds, and the outside output wired to it, if any) or an output (with the member output that feeds it and the outside inputs it feeds, if any). Graph data only: the rig's wires are added by their own commands.
  - `group` (string, required): The group: group:<id> or its id.
  - `side` (string): input (the default) or output.
  - `name` (string): The port's name; none: the name of the node it's wired to inside the group, else outside, else none.
  - `source` (string): The output it carries: node|channel (outside for an input, a member's for an output).
  - `feeds` (string): An input's member inputs, node|channel, comma-separated.
  - `targets` (string): An output's outside inputs, node|channel, comma-separated.
- **`operandi.graph.groupPortRemove`** — Remove the kept port, one undo step. Graph data only: the rig wires through it are removed by their own commands.
  - `group` (string, required): The group: group:<id> or its id.
  - `port` (string, required): The port: #<id>.
- **`operandi.graph.groupPortSet`** — Change the port, one undo step: a worked-out port (named by its source) becomes a kept one the first time. Graph data only.
  - `group` (string, required): The group: group:<id> or its id.
  - `port` (string, required): The port: #<id>, or a worked-out port's source node|channel.
  - `name` (string): A new name; empty goes back to the name of what it's wired to.
  - `source` (string): The output it carries, node|channel; empty clears it.
  - `feeds` (string): An input's member inputs, node|channel, comma-separated (replaces the list).
  - `targets` (string): An output's outside inputs, node|channel, comma-separated (replaces the list).
  - `index` (integer): Its new place among the ports on its side, from 0.
- **`operandi.graph.groupRename`** — Rename the group, one undo step. Refused when the name is empty.
  - `group` (string, required): The group: group:<id> or its id.
  - `name` (string, required): The new name.
- **`operandi.graph.groupMove`** — Move the nodes, one undo step: they leave their groups and go into the given group (or the top with group:level). The wires never change (NG-57); the group ports follow them, and a group left empty is removed. Refused when a group would go inside itself.
  - `nodes` (string, required): Node or group keys, comma-separated: item:3,piece:7,group:12.
  - `group` (string): The group to move into: group:<id>, or level (the default) for the top.
- **`operandi.graph.groupOpen`** — Open or close the group on the workspace, one undo step. Page layout only: wires inside a closed group are hidden, never removed.
  - `group` (string, required): The group: group:<id> or its id.
  - `workspace` (integer, required): The workspace id.
  - `open` (string): true, false or toggle (the default).
- **`operandi.graph.groups`** — Read the groups: key, name, parent, members, the workspaces where each is closed, and the sources of its input and output ports (node|channel). No arguments.
- **`operandi.graph.pin`** — Pin or unpin the nodes, one undo step: a layout flag on the page, never a change to the rig. Toggle pins them all unless every one is pinned.
  - `workspace` (integer, required): The workspace id (operandi.rig.workspaces).
  - `nodes` (string, required): Node keys, comma-separated (item:<id>, piece:<id>).
  - `on` (string): true, false or toggle (the default).
- **`operandi.graph.wireElbows`** — Set the wire's elbows on the workspace, one undo step: layout only, never a change to the rig. No points clears them.
  - `workspace` (integer, required): The workspace id (operandi.rig.workspaces).
  - `wire` (string, required): The wire, by its ends: from|port>to|port, such as item:3|pos.X>piece:7|A.
  - `points` (string): The elbows from the output end: x/y,x/y in page units; none clears them.
- **`operandi.graph.noteAdd`** — Place a note, one undo step: layout only, saved with the page, never a change to the rig. text is percent-escaped: %0A a line break, %22 a quote, %25 a percent sign.
  - `workspace` (integer, required): The workspace id (operandi.rig.workspaces).
  - `at` (string, required): Its top-left corner: x/y in page units.
  - `size` (string): w/h in page units (200/100 by default; at least 60/30).
  - `text` (string): Its text, percent-escaped.
- **`operandi.graph.noteRemove`** — Delete the note, one undo step.
  - `note` (integer, required): The note id.
- **`operandi.graph.noteSet`** — Change the note, one undo step; give at least one of text, at and size.
  - `note` (integer, required): The note id.
  - `text` (string): New text, percent-escaped (%0A a line break).
  - `at` (string): New top-left corner: x/y.
  - `size` (string): New size: w/h (at least 60/30).
- **`operandi.graph.showValues`** — Show or hide the values, one undo step: a layout flag on the page, never a change to the rig.
  - `workspace` (integer, required): The workspace id (operandi.rig.workspaces).
  - `on` (string): true, false or toggle (the default).
- **`operandi.graph.ngPortAdd`** — Make a nodegraph port, one undo step: it carries the value of node's output channel and is drawn at at on the workspace. The name defaults to the source's node and channel; scope is local (the default) or global. Refused when the output already feeds a port, the name is taken, or the output doesn't exist.
  - `workspace` (integer, required): The workspace id.
  - `node` (string, required): The source node: item:<id> or piece:<id>.
  - `channel` (string, required): The source output channel.
  - `name` (string): The port's name, unique on the level.
  - `scope` (string): local (the default) or global.
  - `at` (string, required): Where the instance goes on the page: x/y.
- **`operandi.graph.ngPortMove`** — Move the port's instance on the workspace to at, one undo step. Never changes a result.
  - `port` (integer, required): The port id.
  - `instance` (integer): Which instance (0, the receiving one, by default).
  - `at` (string, required): The new place: x/y.
- **`operandi.graph.ngPortPlace`** — Place a giving instance of the port at at on the workspace, one undo step; feeds lists the inputs it stands for (each also needs its ordinary wire from the port's source, NG-67). Refused for the source's own node or a missing input.
  - `port` (integer, required): The port id.
  - `workspace` (integer, required): The workspace id.
  - `at` (string, required): Where the instance goes on the page: x/y.
  - `feeds` (string): Inputs it feeds, node|channel, comma-separated: piece:7|A.
- **`operandi.graph.ngPortFeed`** — Add inputs the giving instance feeds, one undo step (each also needs its ordinary wire from the port's source). Refused on the receiving instance.
  - `port` (integer, required): The port id.
  - `instance` (integer, required): The giving instance.
  - `feeds` (string, required): Inputs, node|channel, comma-separated.
- **`operandi.graph.ngPortUnplace`** — Remove the giving instance, one undo step; its wires are removed separately. Refused on the receiving instance (delete the port instead).
  - `port` (integer, required): The port id.
  - `instance` (integer, required): The giving instance.
- **`operandi.graph.ngPortRemove`** — Delete the port and its instances, one undo step.
  - `port` (integer, required): The port id.
- **`operandi.graph.ngPortBind`** — Bind the unbound port to node's output channel, with its receiving instance at at on the workspace, one undo step. The inputs its giving instances feed need their ordinary wires from the new source (NG-67). Refused when the port still has a source, the output already feeds a port, or it would feed its own node.
  - `port` (integer, required): The port id.
  - `workspace` (integer, required): The workspace id.
  - `node` (string, required): The new source node: item:<id> or piece:<id>.
  - `channel` (string, required): The new source output channel.
  - `at` (string, required): Where the receiving instance goes on the page: x/y.
- **`operandi.graph.ngPortSet`** — Change the port's name or scope, one undo step. Refused when the name is empty or taken.
  - `port` (integer, required): The port id.
  - `name` (string): The new name, unique on the level.
  - `scope` (string): local or global.
- **`operandi.graph.ngPortUnbind`** — Unbind the port, one undo step: its source and receiving instance go, and its giving instances stay with the inputs they fed, ready for ngPortBind. The source's wires to those inputs are removed separately.
  - `port` (integer, required): The port id.
- **`operandi.graph.add`** — Add a node, one undo step: kind makes a new piece (its key is the scene's next id, piece:<id>); target:item:<id> puts that item's node on page. along/across place it on page (x and y). Runs operandi.rig.modifierAdd and operandi.rig.schematicPlace as sub-commands.
  - `level` (string): The level: rig (the default), or stack:<mesh item id> for a Mesh Stack.
  - `kind` (string): A node kind (graph.kinds): math, expression, blend, clamp, switch; on a Mesh Stack level, an op type (poly.bevel.item).
  - `after` (string): On a Mesh Stack level: the node the new step goes right after (base or op:<id>); left out, the step stays unplugged at along/across, or goes on top of the stack without them.
  - `place` (string): On a Mesh Stack level: other nodes' new places in the same step, key@x/y,... (the room an insert makes).
  - `target` (string): The item a reference node shows: item:<id>.
  - `page` (string): The page to put it on: its name, rig/<name> or its id.
  - `along` (number): Its x on the page.
  - `across` (number): Its y on the page.
  - `name` (string): Not supported on rig nodes yet.
- **`operandi.graph.arrange`** — Arrange a page, or only nodes, one undo step (runs operandi.rig.schematicArrange). How the page is drawn comes as arguments: vertical, compact, safeZone.
  - `level` (string): The level: rig (the default), or stack:<mesh item id> for a Mesh Stack.
  - `page` (string, required): The page: its name, rig/<name> or its id.
  - `nodes` (string): Only these nodes: {item:3,piece:7}.
  - `vertical` (boolean): The flow runs top to bottom.
  - `compact` (boolean): Space the nodes for their compact size.
  - `safeZone` (number): The smallest gap between two nodes (default 24).
- **`operandi.graph.connect`** — Wire from to to, one undo step, with the canvas's rules and refusals (graph.canConnect says the same). A wire already in the input is replaced. Runs the rig command the wire stands for as a sub-command.
  - `level` (string): The level: rig (the default), or stack:<mesh item id> for a Mesh Stack.
  - `from` (string, required): The output port, <node>.<port>: item:3.pos.X, piece:7.out.
  - `to` (string, required): The input port, <node>.<port>: piece:7.a, item:12.rot.Y.
- **`operandi.graph.delete`** — Delete nodes, one undo step: an item's node leaves page with its wires and the item stays (give page); a rig piece is deleted with its wires; a group goes with what it holds; a note is deleted.
  - `level` (string): The level: rig (the default), or stack:<mesh item id> for a Mesh Stack.
  - `nodes` (string, required): Node keys: {item:3,piece:7}.
  - `page` (string): The page the item nodes leave: its name, rig/<name> or its id.
- **`operandi.graph.disconnect`** — Remove the wire into to, one undo step (runs operandi.rig.unwire). A piece's own wires and kit drivers' wires are refused with the reason.
  - `level` (string): The level: rig (the default), or stack:<mesh item id> for a Mesh Stack.
  - `from` (string): The output port the wire comes from, <node>.<port>: needed when the input takes several wires (a Mesh Stack's Merge Meshes sources).
  - `to` (string, required): The input port, <node>.<port>.
- **`operandi.graph.pageAdd`** — Add an empty page, one undo step (runs operandi.rig.workspaceAdd).
  - `level` (string): The level: rig (the default), or stack:<mesh item id> for a Mesh Stack.
  - `name` (string): The name (default Workspace).
- **`operandi.graph.pageRemove`** — Remove a page, one undo step (runs operandi.rig.workspaceRemove).
  - `level` (string): The level: rig (the default), or stack:<mesh item id> for a Mesh Stack.
  - `page` (string, required): The page: its name, rig/<name> or its id.
- **`operandi.graph.pageRename`** — Rename a page, one undo step (runs operandi.rig.workspaceRename).
  - `level` (string): The level: rig (the default), or stack:<mesh item id> for a Mesh Stack.
  - `page` (string, required): The page: its name, rig/<name> or its id.
  - `name` (string, required): The new name.
- **`operandi.graph.place`** — Place nodes on page, one undo step (runs operandi.rig.schematicPlace): one along (x) and one across (y) per node, in order; nodes not on the page come onto it. On a Mesh Stack level the places are saved with the stack (operandi.meshStack.place) and no page is given.
  - `level` (string): The level: rig (the default), or stack:<mesh item id> for a Mesh Stack.
  - `page` (string): On the rig: the page, its name, rig/<name> or its id.
  - `nodes` (string, required): Node keys: {item:3,piece:7}.
  - `along` (string, required): One x per node: {320,480}.
  - `across` (string, required): One y per node: {80,80}.
- **`operandi.graph.removeFromPage`** — Take nodes off page, one undo step (runs operandi.rig.schematicRemove).
  - `level` (string): The level: rig (the default), or stack:<mesh item id> for a Mesh Stack.
  - `page` (string, required): The page: its name, rig/<name> or its id.
  - `nodes` (string, required): Node keys: {item:3,piece:7}.
- **`operandi.graph.set`** — Set the own value of port, one undo step (runs operandi.channel.setValues, the same channel edit as Properties). Rig pieces' inputs have no own value.
  - `level` (string): The level: rig (the default), or stack:<mesh item id> for a Mesh Stack.
  - `port` (string, required): The port, <node>.<port>: item:3.pos.X.
  - `value` (number, required): The value.
- **`operandi.graph.setting`** — Change a node setting, one undo step (runs operandi.rig.modifierSet): name operation on a Math node, expression on an Expression node.
  - `level` (string): The level: rig (the default), or stack:<mesh item id> for a Mesh Stack.
  - `node` (string, required): The node, piece:<id>.
  - `name` (string, required): operation or expression.
  - `value` (string, required): The operation (add, multiply...) or the formula.
- **`operandi.graph.canConnect`** — Check a wire without making it: ok, the line the wire would run and the wire it would replace, or the reason, in the Schematic's own words (NG-403).
  - `level` (string): The level: rig (the default), or stack:<mesh item id> for a Mesh Stack.
  - `from` (string, required): The output port, <node>.<port>: item:3.pos.X, piece:7.out.
  - `to` (string, required): The input port, <node>.<port>: piece:7.a, item:12.rot.Y.
- **`operandi.graph.kinds`** — Read the kinds of node the Add menu makes on the level: kind, name, and the inputs and outputs a new one has, with their types.
  - `level` (string): The level: rig, or stack:<mesh item id> (its op types, with label and folder).
- **`operandi.graph.levels`** — Read the levels on the node graph model (rig so far) with their pages, as rig/<page name>. No arguments.
- **`operandi.graph.query`** — Read the level: nodes (key, kind, name, target, state, inputs and outputs with type and channel, parent group, and with a page its layout), wires (from and to ports, locked), groups, nodegraph ports, and with a page its stubs. Without a page, every node of the level and no layout.
  - `level` (string): The level: rig (the default), or stack:<mesh item id> for a Mesh Stack.
  - `page` (string): The page: a workspace id, its name, or rig/<name>.
  - `nodes` (string): Only these nodes and their wires: keys, comma-separated.
  - `live` (boolean): Also give each port's live value, what it carries at the current frame (NG-371a).
- **`operandi.graph.types`** — Read every port type: its name, whether it carries data, its components, and the types it connects to.
  - `level` (string): The level: rig (the only one so far).
- **`operandi.graph.ngPorts`** — Read the nodegraph ports: id, name, global, source node and channel, and instances (workspace, x, y, receiving). No arguments.
- **`operandi.rig.schematicPlace`** — Place nodes on a workspace, one undo step: place puts each key at x/y (moving it if it is there already, marked as moved by hand unless pinned:false); nodes adds keys not on the page yet, arranged together below what is there (SC-60). Never changes the items or pieces.
  - `workspace` (integer, required): The workspace id.
  - `place` (string): key@x/y pairs, comma-separated: item:3@10/20,piece:7@-40/5.
  - `nodes` (string): Node keys to add without a place, comma-separated.
  - `pinned` (boolean): Mark placed nodes as moved by hand (default true).
- **`operandi.rig.schematicRemove`** — Remove nodes from a workspace page, one undo step. The items and rig pieces are untouched.
  - `workspace` (integer, required): The workspace id.
  - `nodes` (string, required): Node keys, comma-separated (item:<id>, piece:<id>).
- **`operandi.rig.workspaceAdd`** — Add a Schematic workspace, one undo step. place puts nodes on it at once (key@x/y pairs, as schematicPlace). The new workspace is the last in operandi.rig.workspaces.
  - `name` (string): The name (default Workspace).
  - `place` (string): key@x/y pairs, comma-separated.
- **`operandi.rig.workspaceClear`** — Remove every node from a workspace, one undo step; nothing in the scene changes.
  - `workspace` (integer, required): The workspace id.
- **`operandi.rig.workspaceRemove`** — Delete a workspace page, one undo step; nothing in the scene changes.
  - `workspace` (integer, required): The workspace id.
- **`operandi.rig.workspaceRename`** — Rename a workspace, one undo step.
  - `workspace` (integer, required): The workspace id.
  - `name` (string, required): The new name.
- **`operandi.rig.workspaces`** — Read the saved Schematic workspaces: id, name and nodes (key, x, y, pinned). No arguments.
- **`operandi.rig.unwire`** — Delete the wire at piece's port (a link: the link; a modifier: that input, or out; a constraint or dynamic parent: that target, the piece with its last), one undo step.
  - `piece` (integer, required): The rig piece id.
  - `port` (string, required): The piece's port (A, driver, target 2, out...).
- **`operandi.anim.setup`** — Turn Setup mode on or off (on: toggle, true or false). A view state: not an undo step.
  - `on` (string): toggle (default), true or false.
- **`operandi.anim.itemToSetup`** — Copy the current (edit) values of the items' animated channels into their setup values, one undo step. channels limits it to names such as pos.Y.
  - `items` (string): Item ids (default the selection).
  - `channels` (string): Only these channels, comma separated.
- **`operandi.anim.restoreSetup`** — Throw away the edit values (the keys) of the items' animated channels and put back their setup values, one undo step. channels limits it to names such as pos.Y.
  - `items` (string): Item ids (default the selection).
  - `channels` (string): Only these channels, comma separated.
- **`operandi.ik.addGoal`** — Add a goal at the joint's world place and position + orientation tasks on it (mode position, rotation or both), one undo step.
  - `joint` (integer): The joint (default the selected item).
  - `mode` (string): position, rotation or both (default).
- **`operandi.ik.addTask`** — Add a position or orientation task with no goal (mode), holding the joint at its world position or orientation now; one undo step.
  - `joint` (integer): The joint (default the selected item).
  - `mode` (string, required): position or orientation.
- **`operandi.ik.addToChain`** — Add joints (default the selection) to the full-body IK chain above them, one undo step.
  - `joints` (string): Joint ids, comma separated.
  - `piece` (integer): The solver (default the one above the joints).
- **`operandi.ik.assign`** — Make one full-body IK solver on the root joint covering its joint hierarchy (or the branches to the end joints listed after it), one undo step. Needs Setup mode; joints with scale are refused.
  - `joints` (string): The root, then any end joints (default the selection).
- **`operandi.ik.assignGoal`** — Wire tasks on the joint to goal (mode position, rotation or both), one undo step.
  - `joint` (integer): The joint (default the selected item).
  - `goal` (integer, required): The goal item.
  - `mode` (string): position, rotation or both (default).
- **`operandi.ik.remove`** — Remove the selected joint's (or piece's) IK solver with its tasks, joint IK settings and keys, one undo step.
  - `piece` (integer): The solver (default the selected chain's).
- **`operandi.ik.removeFromChain`** — Remove joints' branches (default the selection) from their full-body IK chain, one undo step.
  - `joints` (string): Joint ids, comma separated.
  - `piece` (integer): The solver (default the one above the joints).
- **`operandi.ik.removeTask`** — Remove the joint's position or orientation task (kind) or both, one undo step.
  - `joint` (integer): The joint (default the selected item).
  - `kind` (string): position or orientation (default both).
- **`operandi.ik.taskSet`** — Change the joint's tasks (kind, default both), one undo step: enable, weight, precision, joints (how far up the chain; -1 all).
  - `joint` (integer): The joint (default the selected item).
  - `kind` (string): position or orientation (default both).
  - `enable` (boolean): On or off.
  - `weight` (number): Pull (default 1).
  - `precision` (number): Default 1.
  - `joints` (number): Joints up the chain it moves (-1 all).
- **`operandi.ik.applyChain`** — Make the chain from root to end (default the selection: root, then end) one FABRIK IK chain, one undo step. Needs Setup mode. Adds <root>_IKGoal under <root>_IKRoot.
  - `joints` (string): Root and end joint ids, comma separated.
- **`operandi.ik.disable`** — Turn every IK solver off or on (on: toggle, true or false), one undo step. Setup mode only.
  - `on` (string): toggle (default), true or false.
- **`operandi.ik.match`** — Move each solver's goal onto its end joint's world position, rotation or both (mode), one undo step.
  - `piece` (integer): One solver (default every solver of the selected joints and goals).
  - `mode` (string): position, rotation or both (default).
- **`operandi.ik.selectSolvers`** — Select the root joints of the IK solvers of the selected joints and goals.
  - `piece` (integer): One solver (default every solver of the selected joints and goals).
- **`operandi.ik.selectSwitch`** — Select the chain's joints, goal and pole of the selected solvers (the switch channels' items).
  - `piece` (integer): One solver (default every solver of the selected joints and goals).
- **`operandi.ik.setKeys`** — Key (or with delete, remove the keys at the current time of) Blend, the chain's joints' position and rotation, the goal's position and rotation and the pole's position, one undo step.
  - `piece` (integer): One solver (default every solver of the selected joints and goals).
  - `delete` (boolean): Delete the keys instead (Shift+click).
- **`operandi.ik.switch`** — Switch the selected chains (mode toggle by their Blend, fk or ik), one undo step. To FK: the solved pose into the joints, keyed, Blend keyed 0. To IK: the goal and pole onto the FK pose, keyed, Blend keyed 1.
  - `piece` (integer): One solver (default every solver of the selected joints and goals).
  - `mode` (string): toggle (default), fk or ik.
- **`operandi.ik.updateRest`** — Re-read the rest pose of the selected solvers (or all), one undo step: the two-bone bend side and the chain's goal twist reference.
  - `piece` (integer): One solver (default every solver of the selected joints and goals).
  - `all` (boolean): Every solver (default the selected).
- **`operandi.ik.applyTwoBone`** — Make three joints (root, middle, end; default the selection in pick order) a two-bone IK chain, one undo step. Needs Setup mode; the chain's bend there is the side it keeps. Adds <root>_IKGoal under <root>_IKRoot.
  - `joints` (string): Root, middle and end joint ids, comma separated.
- **`operandi.ik.jointQuery`** — Read a joint's IK settings as JSON: active, enableLimits, limitFk, limitsAxis, maxVelocity and per axis X/Y/Z translate, translateWeight, rotate, rotateWeight, useLimits, min, max (degrees).
  - `joint` (integer): The joint (default the selected item).
- **`operandi.ik.jointSet`** — Change a joint's IK settings, one undo step: active, enableLimits, limitFk, limitsAxis X/Y/Z, maxVelocity (degrees), and per axis (X, Y, Z suffix) useLimits, min, max (degrees), translate, translateWeight, rotate, rotateWeight.
  - `joint` (integer): The joint (default the selected item).
  - `active` (boolean): The joint takes part in IK (default true).
  - `enableLimits` (boolean): Use the axes' limits (default false).
  - `limitFk` (boolean): Limits clamp FK edits too (default false).
  - `limitsAxis` (string): The axis down the bone: X, Y or Z (default Z).
  - `maxVelocity` (number): Degrees a solver step may turn it.
  - `useLimitsX` (boolean): Limit X.
  - `minX` (number): Degrees.
  - `maxX` (number): Degrees.
  - `translateX` (boolean): Full-body IK may move it along X.
  - `translateWeightX` (number): Translation weight on X.
  - `rotateX` (boolean): Full-body IK may turn it about X (default true).
  - `rotateWeightX` (number): 0 locks, above 1 favours X.
  - `useLimitsY` (boolean): Limit Y.
  - `minY` (number): Degrees.
  - `maxY` (number): Degrees.
  - `translateY` (boolean): Full-body IK may move it along Y.
  - `translateWeightY` (number): Translation weight on Y.
  - `rotateY` (boolean): Full-body IK may turn it about Y (default true).
  - `rotateWeightY` (number): 0 locks, above 1 favours Y.
  - `useLimitsZ` (boolean): Limit Z.
  - `minZ` (number): Degrees.
  - `maxZ` (number): Degrees.
  - `translateZ` (boolean): Full-body IK may move it along Z.
  - `translateWeightZ` (number): Translation weight on Z.
  - `rotateZ` (boolean): Full-body IK may turn it about Z (default true).
  - `rotateWeightZ` (number): 0 locks, above 1 favours Z.
- **`operandi.ik.pole`** — mode create (default) adds a pole locator one bone out on the bend side; assign uses pole (any item); remove goes back to Orient. One undo step.
  - `piece` (integer): The solver (default the selected chain's).
  - `mode` (string): create (default), assign or remove.
  - `pole` (integer): The item, for assign.
- **`operandi.ik.query`** — Read IK solvers as JSON: piece, kind, root, goal, pole, blend, enable, joints (joint, name, position, rotation w,x,y,z), distance (end to goal) and met (within tolerance).
  - `piece` (integer): Only this solver.
  - `time` (number): Seconds (default the current time).
  - `tolerance` (number): Met within this distance (default 0.001).
- **`operandi.pose.drag`** — Pose a hierarchy, one undo step (Auto Key keys what moved). mode ik (default): joint to world position to, the chain up to the nearest pin (or the root) follows, pins hold; rigid: the whole hierarchy moves (by, or so joint reaches to); twist: the joint turns angle degrees about its bone; fk: only the joint turns, aiming its bone at to.
  - `joint` (integer): The joint (default the selected item).
  - `to` (string): World position x,y,z.
  - `by` (string): Offset x,y,z (rigid).
  - `mode` (string): ik (default), rigid, twist or fk.
  - `angle` (number): Degrees (twist).
  - `pins` (string): Pinned joints, comma separated.
  - `root` (integer): The hierarchy's root (default the joint's top item).
  - `rootWeight` (number): 0 (default) keeps the root still; above 0 it moves too.
  - `pinWeight` (number): Position Pins weight (default 1).
  - `pinPrecision` (number): Position Pins precision (default 1).
- **`operandi.skel.add`** — Add a joint at a world position, as a child of parent (or a new chain's root), one undo step. symmetry X/Y/Z also adds the mirrored joint under the mirrored parent, named with the side suffixes; the parent is re-aimed at its new first child unless preserveAlignment.
  - `position` (string, required): World position x,y,z.
  - `parent` (integer): Parent joint id (none: a new root).
  - `symmetry` (string): off (default), X, Y or Z.
  - `prefix` (string): Name prefix (SK-15).
  - `name` (string): Base name (default Joint); a number is added.
  - `suffixPlus` (string): Suffix on the + side of the mirror plane (default _L).
  - `suffixMinus` (string): Suffix on the - side (default _R).
  - `direction` (string): Axis down the bone: X, Y or Z (default Z, SK-16).
  - `axis` (string): Axis across the bone (roll): X, Y or Z (default X).
  - `preserveAlignment` (boolean): Keep orientations instead of re-aiming (default false).
- **`operandi.skel.align`** — Re-aim a joint (or the selected joints), and with chain its descendants, at their first children, one undo step. Children keep their world places.
  - `joint` (integer): The joint (default the selected joints).
  - `chain` (boolean): Also its descendants (default true).
  - `direction` (string): Axis down the bone: X, Y or Z (default Z, SK-16).
  - `axis` (string): Axis across the bone (roll): X, Y or Z (default X).
  - `preserveAlignment` (boolean): Keep orientations instead of re-aiming (default false).
- **`operandi.skel.delete`** — Delete a joint, one undo step; its children move to its parent keeping their world places.
  - `joint` (integer, required): The joint.
- **`operandi.skel.insert`** — Split the bone from joint to its first child with a new joint at its middle, one undo step.
  - `joint` (integer, required): The joint whose bone is split.
  - `prefix` (string): Name prefix (SK-15).
  - `name` (string): Base name (default Joint); a number is added.
  - `suffixPlus` (string): Suffix on the + side of the mirror plane (default _L).
  - `suffixMinus` (string): Suffix on the - side (default _R).
  - `direction` (string): Axis down the bone: X, Y or Z (default Z, SK-16).
  - `axis` (string): Axis across the bone (roll): X, Y or Z (default X).
  - `preserveAlignment` (boolean): Keep orientations instead of re-aiming (default false).
- **`operandi.skel.move`** — Move a joint to a world position, one undo step. compensate (default true) keeps its children in place; off, they move with it. The parent and the joint are re-aimed unless preserveAlignment.
  - `joint` (integer, required): The joint.
  - `position` (string, required): World position x,y,z.
  - `compensate` (boolean): Children stay put (default true).
  - `direction` (string): Axis down the bone: X, Y or Z (default Z, SK-16).
  - `axis` (string): Axis across the bone (roll): X, Y or Z (default X).
  - `preserveAlignment` (boolean): Keep orientations instead of re-aiming (default false).
- **`operandi.skel.query`** — Read joints as JSON: id, name, parent, firstChild, children, position, boneLength, axes X/Y/Z. root limits it to that joint's chain, depth first.
  - `root` (integer): Only this joint's chain.
- **`operandi.skin.bind`** — Bind the meshes (items, default the selected meshes) to the skeleton under root (default the last selected joint), one undo step. Needs Setup mode. A failed Heat bind changes nothing and selects the points to fix.
  - `items` (string): Mesh item ids, comma separated (default the selected meshes).
  - `root` (integer): The root joint (default the last selected joint).
  - `type` (string): rigid, distance, visible or heat (default heat).
  - `falloff` (string): low, medium (default) or high.
  - `segments` (boolean): Bind as Segments: weight along each joint's line to its children (default true).
  - `limitWeights` (boolean): Keep at most weightsPerVertex joints a point (default false).
  - `weightsPerVertex` (integer): 1 to 8 (default 4).
  - `minimumWeight` (number): Drop weights below this, 0 to 1 (default 0).
  - `dualQuaternion` (boolean): The skin blends by dual quaternions (default false).
- **`operandi.skin.addInfluence`** — Add items of any kind (items, default the selected items other than the mesh) to the skin of a bound mesh (item, default the last selected bound mesh), each with an empty weight map named after it. An item moves its points by its own move from where it is now, like a joint. Items already in the skin are left alone. One undo step. Needs Setup mode.
  - `item` (integer): The bound mesh (default the last selected bound mesh).
  - `items` (string): Item ids, comma separated (default the other selected items).
- **`operandi.skin.bakeWeights`** — Write the effective weights (after normalise, limit, threshold, sharpness, smooth influences) into the joints' weight maps and reset those options, one undo step.
  - `item` (integer): The bound mesh (default the selected one).
- **`operandi.skin.fillByDistance`** — Give influences of a bound mesh's skin their weights by distance: points within radius of the item get weight, full at the item and fading to nothing at radius; the other influences' weights there shrink to make room. Measured in the setup pose. Points outside lose the influence. One undo step.
  - `item` (integer): The bound mesh (default the last selected bound mesh).
  - `influences` (string): Influence item ids, comma separated (default the selected items that are in the skin).
  - `radius` (number): Radius in metres (default 0.1).
- **`operandi.skin.query`** — Read the skin as JSON: item, op, interpolation, limitSources, maxSources, threshold, sharpness, world, joints (joint, name, map, enable, influence, missing). With vertex: weights (map: effective weight), rest and position (deformed, at time seconds, default now).
  - `item` (integer): The bound mesh (default the selected one).
  - `vertex` (integer): A point index.
  - `time` (number): Seconds (default the current time).
- **`operandi.skin.rebind`** — Add joints (default the selected joints) not yet in the skin of the meshes (items, default the selected meshes), with empty weight maps, leaving the other weights alone; one undo step. Needs Setup mode.
  - `items` (string): Mesh item ids (default the selected meshes).
  - `joints` (string): Joint ids, comma separated (default the selected joints).
- **`operandi.skin.removeInfluence`** — Take influences (joints or other items) out of a bound mesh's skin. Their weight maps are deleted unless keepMaps is true, and at each point they held the other influences are scaled back up to 100%. One undo step. Needs Setup mode.
  - `item` (integer): The bound mesh (default the last selected bound mesh).
  - `influences` (string): Influence item ids, comma separated (default the selected items that are in the skin).
  - `keepMaps` (boolean): Keep their weight maps on the mesh (default false).
- **`operandi.skin.set`** — Change the skin of a bound mesh, one undo step: interpolation local/linear/dualQuaternion, limitSources, maxSources 1-8, threshold 0-1, sharpness, world; with joint, that influence's enable and influence linear/smooth.
  - `item` (integer): The bound mesh (default the selected one).
  - `interpolation` (string): local (default), linear or dualQuaternion.
  - `limitSources` (boolean): Keep only the strongest maxSources joints a point.
  - `maxSources` (integer): 1 to 8 (default 3).
  - `threshold` (number): Ignore weights below this (0-1).
  - `sharpness` (number): Positive binds harder to the strongest joint, negative spreads.
  - `world` (boolean): Joints act in world space (default true).
  - `joint` (integer): One influence's joint, for enable and influence.
  - `enable` (boolean): That influence on or off.
  - `influence` (string): That influence's weights: linear or smooth.
- **`operandi.skin.unbind`** — Remove the skin from the meshes (items, default the selected meshes), one undo step; keepMaps false deletes the joints' weight maps too. Needs Setup mode.
  - `items` (string): Mesh item ids (default the selected meshes).
  - `keepMaps` (boolean): Keep the weight maps (default true).
- **`operandi.physics.makeDynamic`** — Make the selected (or given) mesh and locator items dynamic rigid bodies, keeping the settings of items that already are bodies; adds a Dynamics Solver when the scene has none. One undo step.
  - `item` (integer): The item; default the selected items.
- **`operandi.physics.makeKinematic`** — Make the selected (or given) mesh and locator items kinematic rigid bodies: moved by their animation, never by the solver, pushing dynamic bodies. One undo step.
  - `item` (integer): The item; default the selected items.
- **`operandi.physics.makeCollider`** — Make the selected (or given) mesh and locator items static colliders that dynamic bodies hit. One undo step.
  - `item` (integer): The item; default the selected items.
- **`operandi.physics.remove`** — Remove the physics body from the selected (or given) items; they are ordinary items again. One undo step.
  - `item` (integer): The item; default the selected items.
- **`operandi.physics.set`** — Set one setting of the selected (or given) physics bodies. One undo step.
  - `attr` (string, required): type, shape, massMode, density, mass, friction, bounce, margin, velocity, spin, sleep, asleep (start asleep until hit), group, filter, size or solver.
  - `value` (any, required): The new value: a word, a number, on/off, or [x, y, z] for velocity and spin. SI units (kg/m³, kg, m, m/s, rad/s); solver 0 is the scene's first solver.
  - `item` (integer): The item; default the selected items.
- **`operandi.physics.solver.add`** — Add a Dynamics Solver item and select it. One undo step. No arguments.
- **`operandi.physics.solver.set`** — Set one setting of a Dynamics Solver. One undo step.
  - `attr` (string, required): enable, start, end, substeps, iterations, gravity, seed, checkpoint, method or compute.
  - `value` (any, required): The new value; start and end take a frame or auto (the scene's time range), gravity [x, y, z] in m/s², method rapier or avbd, compute cpu or gpu (particles on the graphics card).
  - `item` (integer): The solver; default the selected one, else the scene's first.
- **`operandi.physics.constraint.add`** — Add a Dynamics Constraint (fixed, ball, hinge, slider or spring) joining body A to body B, or to the world when only one body is selected; it is placed between their centres with the world's axes (a hinge turns about its X axis) and selected. One undo step.
  - `type` (string): fixed (glue), ball, hinge, slider or spring; default fixed.
  - `bodyA` (integer): The body that moves; default the first selected body.
  - `bodyB` (integer): The body it is held to; default the second selected body, else the world.
- **`operandi.physics.constraint.set`** — Set one setting of the selected (or given) Dynamics Constraints. One undo step.
  - `attr` (string, required): type, bodyA, bodyB, limits, lower, upper, motor, motorSpeed, motorStrength, springEnd, restLength, stiffness, damping, breakForce, breakTorque or collide.
  - `value` (any, required): The new value: a word, a number, on/off, an item id (bodyB 0 or world: the world) or [x, y, z] for springEnd. SI units (rad or m, rad/s or m/s, N·m or N, N/m); breakForce and breakTorque none or 0 never break, restLength auto keeps the start distance.
  - `item` (integer): The constraint; default the selected ones.
- **`operandi.physics.constraint.strength`** — Multiply the Break Force and Break Torque of the selected bonds (or of every bond under or joined to the selected pieces or shattered group) by factor, as much as the active falloff weighs each bond's position: weight 1 takes the whole factor, weight 0 keeps the bond as it is. With no falloff every bond gets the whole factor. Reads Linear, Radial, Cylinder and Noise falloffs. One undo step.
  - `item` (integer): The item; default the selected items.
  - `factor` (number, required): What the break limits are multiplied by at full weight: below 1 weaker, above 1 stronger (0.001 to 1000).
- **`operandi.physics.glue`** — Join every pair of the selected physics bodies whose bounding boxes touch (or are at most distance apart) with a fixed constraint; pairs glued already are skipped. One undo step.
  - `distance` (number): How far apart two bodies may be and still be glued, metres; default 0.001.
- **`operandi.physics.force.add`** — Add a Dynamics Force of the given type at the middle of the selection (or position), its axis along world Y; it pushes every dynamic body of every solver until its falloff or body list says otherwise. One undo step.
  - `type` (string): directional, wind, radial, newton, drag, vortex or turbulence; default directional.
  - `position` (array): Where it goes, [x, y, z] in metres; default the middle of the selection, else the origin.
- **`operandi.physics.force.set`** — Set one setting of the selected (or given) Dynamics Forces. One undo step.
  - `attr` (string, required): type, strength, ignoreMass, speed, softening, spinDrag, inward, frequency, octaves, seed, falloff, falloffSize, curve, invert, bodies or enable.
  - `value` (any, required): The new value: a word, a number, on/off, [x, y, z] for falloffSize, a list of body item ids (or all) for bodies. SI units: strength in N (m/s² with ignoreMass; wind 1/s), speed m/s, sizes m.
  - `item` (integer): The force; default the selected ones.
- **`operandi.physics.particles.add`** — Add a Particles item (its points are the simulated particles) and a Particle Emitter of the given type at the middle of the selection (or position), shooting along world Y; a surface emitter emits from the selected mesh. Adds a Dynamics Solver when the scene has none. One undo step.
  - `type` (string): point, sphere, box, disc, surface (a mesh's polygons), impacts (where bodies hit), hits or deaths (of particles), breaks (where constraints break); default point.
  - `position` (array): Where the emitter goes, [x, y, z] in metres; default the middle of the selection, else the origin.
  - `surface` (integer): A surface emitter's mesh item; default the selected mesh.
- **`operandi.physics.particles.set`** — Set one setting of the selected (or given) Particles items. One undo step.
  - `attr` (string, required): enable, solver, radius, mass, drag, gravityScale, collide, bounce, friction, roll, dieOnHit, maxParticles, prototypes or seed.
  - `value` (any, required): The new value: a number, on/off, or an item id (solver; none for the first). SI units: radius m, mass kg, drag 1/s.
  - `item` (integer): The Particles item; default the selected ones.
- **`operandi.physics.particles.replicate`** — Add a Replicator whose Point Source is the selected (or given) Particles item and whose prototypes are the other selected meshes; with several, each particle picks one (the item's Prototypes is set to their number). Copies turn and scale with their particles. One undo step.
  - `item` (integer): The Particles item; default the selected one.
- **`operandi.physics.replicas.freeze`** — Freeze Simulation on the selected (or given) Instancers that are physics bodies: each copy's point takes the place and turn the copy has at the current frame (its random offsets stay), and the Instancer stops being a body. One undo step.
  - `item` (integer): The item; default the selected items.
- **`operandi.physics.emitter.add`** — Add a Particle Emitter of the given type at the middle of the selection (or position), shooting along world Y, feeding the selected (or given, else the first) Particles item. One undo step.
  - `type` (string): point, sphere, box, disc, surface (a mesh's polygons), impacts (where bodies hit), hits or deaths (of particles), breaks (where constraints break); default point.
  - `position` (array): Where it goes, [x, y, z] in metres; default the middle of the selection, else the origin.
  - `surface` (integer): A surface emitter's mesh item; default the selected mesh.
  - `system` (integer): The Particles item it feeds; default the selected one, else the first.
- **`operandi.physics.emitter.set`** — Set one setting of the selected (or given) Particle Emitters. One undo step.
  - `attr` (string, required): enable, system, type, size, surface, eventSystem, minImpulse, rate, burst, start, end, speed, speedRandom, spread, inherit, lifetime, lifetimeRandom, particleSize, sizeRandom, spin or randomRotation.
  - `value` (any, required): The new value: a word, a number, on/off, [x, y, z] for size, an item id (none to clear), a frame or auto for start and end. Rate per second (per event for impacts, hits, deaths, breaks), speed m/s, spread degrees, lifetime s, spin rad/s.
  - `item` (integer): The emitter; default the selected ones.
- **`operandi.physics.cloth.make`** — Make the selected (or given) meshes cloth: their polygons stretch, bend, fall and collide with the physics bodies, their lines (polylines, two-point polygons) hang as ropes, and points in their Pin map follow the item. preset:softBody starts them as soft bodies that keep their shape. Adds a Dynamics Solver when the scene has none. One undo step.
  - `preset` (string): cloth (default) or softBody: Keep Shape 0.5, stiffer bend and stretch.
  - `item` (integer): The item; default the selected items.
- **`operandi.physics.cloth.remove`** — Take the cloth settings off the selected (or given) meshes; their Pin maps stay. One undo step.
  - `item` (integer): The item; default the selected items.
- **`operandi.physics.cloth.set`** — Set one setting of the selected (or given) cloth meshes. One undo step.
  - `attr` (string, required): enable, solver, mass, stretch, bend, strainLimit, tethers, pressure, drag, dragAlong, damping, gravityScale, collide, thickness, friction, selfCollide, substeps, shape or massPerLength.
  - `value` (any, required): The new value: a number, on/off, or an item id (solver; none for the first). SI units: mass kg/m², stretch and bend m/N, thickness m; strainLimit and pressure 0 for off; shape (Keep Shape) 0 to 1, massPerLength kg/m for lines.
  - `item` (integer): The item; default the selected items.
- **`operandi.physics.cloth.pin`** — Pin (or with pinned:false unpin) the selected (or given) points of a mesh: weight 1 in its Pin weight map, which cloth reads. One undo step.
  - `item` (integer): The mesh; default the one whose points are selected.
  - `points` (array): Point indices; default the selected points.
  - `pinned` (boolean): false unpins them; default true.
- **`operandi.physics.cloth.freeze`** — Freeze Simulation on the selected (or given) cloth meshes: their points take the simulated shape at the current frame and the meshes stop being cloth. One undo step.
  - `item` (integer): The item; default the selected items.
- **`operandi.physics.continuum.make`** — Make the selected (or given) closed meshes sand, snow, soil, slurry or liquid: at the solver's start frame their inside fills with material points (liquid: FLIP particles) that fall, pile, splash and collide with the physics bodies inside a box around the mesh. The simulated frames show the mesh as one point per grain, which a Replicator can instance. A mesh that already is one changes type. Adds a Dynamics Solver when the scene has none. One undo step.
  - `type` (string): sand (default), snow, soil, slurry (a thick liquid on the material-point solver) or liquid (the FLIP solver).
  - `item` (integer): The item; default the selected items.
- **`operandi.physics.continuum.remove`** — Take the material settings off the selected (or given) meshes. One undo step.
  - `item` (integer): The item; default the selected items.
- **`operandi.physics.continuum.set`** — Set one setting of the selected (or given) sand, snow, soil or liquid meshes. One undo step.
  - `attr` (string, required): enable, solver, type, preset, resolution, domainMargin, domain, grow, velocity, gravityScale, collide, pushBodies, friction, frictionAngle, cohesion, stiffness, density, poissonRatio, criticalCompression, criticalStretch, hardening, bulkModulus, viscosity, splash, noSlip, openTop, apic, reseed, surfaceTension, narrowBand, cfl, maxSubsteps, method or iterations.
  - `value` (any, required): The new value: a number, on/off, a type word, [x, y, z] (velocity), auto or [minX, minY, minZ, maxX, maxY, maxZ] (domain), or an item id (solver; none for the first). SI units: resolution and domainMargin m, frictionAngle degrees, cohesion and stiffness Pa (0 the material's own), density kg/m³ (0 the material's own), poissonRatio 0 to 0.49, criticalCompression and criticalStretch shares of 1 (snow), hardening (snow), bulkModulus Pa (slurry) (these five: own for the type's own value), viscosity Pa·s, surfaceTension N/m; splash 0 calm to 1 lively; narrowBand 0 (off) or 2 to 16 voxels; cfl 0.5 to 16 voxels a step and maxSubsteps 1 to 64 steps a frame (liquid); method mls or positionBased (sand, snow, soil, slurry); iterations 1 to 64 (positionBased). preset fills the type and every material value: drySand, gravel, fineSand, packedSnow, powderSnow, wetSnow, crustySnow, dampSoil, wetSand, clay, slurry, mud, honey or water.
  - `item` (integer): The item; default the selected items.
- **`operandi.physics.shatter`** — Shatter a closed mesh: Voronoi pieces of it (seeds placed evenly or crowded around an impact point) become Dynamic mesh items under a new group, and every two pieces that share a cut face are glued by a Fixed Dynamics Constraint with a Break Force. Cut faces get the material Shatter Inside. The mesh is hidden. Adds a Dynamics Solver when the scene has none. One undo step.
  - `item` (integer): The mesh; default the selected one.
  - `preset` (string): A material to start from: glass, ceramic, ice, concrete or stone (pieces, pattern, break force and density); other arguments win.
  - `pieces` (integer): How many pieces, 2 to 500; default 20.
  - `seed` (integer): Another seed gives other pieces; default 1.
  - `pattern` (string): uniform (default): pieces of about one size; impact: small pieces around impact, large ones away from it.
  - `impact` (any): Where the impact pattern crowds its pieces: [x, y, z] in metres (world), or hit: where the mesh is first hit hard when the scene is simulated (sets pattern impact); default the mesh's middle.
  - `glue` (boolean): Bond neighbouring pieces; default true.
  - `breakForce` (any): The bonds' Break Force: newtons of impact past the body's weight, or none to never break; default 500.
  - `minVolume` (number): Leave out pieces smaller than this share of the mesh's volume, 0 to 0.5; default 0.0001.
  - `levels` (integer): Secondary Shatter: 1 to 3; each level past the first breaks every piece again into subPieces bonded pieces, glued twice as strongly; default 1.
  - `subPieces` (integer): How many pieces each piece breaks into on a deeper level, 2 to 50; default 6.
  - `crumbs` (integer): Grains thrown off where a bond breaks (a Particles item with a Bond Breaks emitter), 0 to 1000; default 0 (none).
- **`operandi.physics.smoke.add`** — Add a Smoke Domain: a VDB Volume item whose box (Size wide and deep around it, Size high above it) the Dynamics Solver fills with smoke, heat and fire from the smoke sources. Every simulated frame is written as a .vdb file the volume shows. Adds a Dynamics Solver when the scene has none. One undo step.
  - `position` (array): [x, y, z] in metres (world) for the middle of the domain's floor; default under the selected item, else the origin.
- **`operandi.physics.smoke.export`** — Write every simulated frame of the selected (or given, or every) Smoke Domain as an OpenVDB file sequence with density, temperature, flame and fuel grids: folder/<domain>/<domain>.0042.vdb. The scene doesn't change.
  - `folder` (string, required): The folder the .vdb files go into, one subfolder per domain.
  - `item` (integer): The item; default the selected items.
- **`operandi.physics.smoke.remove`** — Take the smoke settings off the selected (or given) Smoke Domains and sources; a domain stays a VDB Volume. One undo step.
  - `item` (integer): The item; default the selected items.
- **`operandi.physics.smoke.set`** — Set one setting of the selected (or given) Smoke Domains. One undo step.
  - `attr` (string, required): enable, solver, voxelSize, size, buoyancy, weight, fade, cooling, swirl, collide, closedFloor, grow, ignition, burnRate, flameHeat, flameSmoke, substeps, cfl or maxSubsteps.
  - `value` (any, required): The new value: a number, on/off, [x, y, z] (size, m), or an item id (solver; none for the first). voxelSize m; buoyancy m/s² per kelvin; weight m/s² per density; fade and cooling share lost per second; ignition and flameHeat kelvin; substeps the fewest and maxSubsteps the most steps a frame (1 to 64); cfl 0.5 to 16 voxels a step.
  - `item` (integer): The item; default the selected items.
- **`operandi.physics.smoke.source`** — Make the selected (or given) meshes or locators smoke sources (type:fire: fuel that burns once hot). A mesh emits from a shell around its surface, a locator from a ball. Adds a Smoke Domain under the first when the scene has none, and a Dynamics Solver. One undo step.
  - `type` (string): smoke (default) or fire (fuel that burns).
  - `item` (integer): The item; default the selected items.
- **`operandi.physics.smoke.sourceSet`** — Set one setting of the selected (or given) smoke and fire sources. One undo step.
  - `attr` (string, required): enable, domain, density, temperature, fuel, velocity, radius, thickness, start or end.
  - `value` (any, required): The new value: a number, on/off, [x, y, z] (velocity, m/s in the item's space), an item id (domain; none for every domain), or a frame or auto (start, end). density and fuel per second, temperature kelvin above ambient, radius and thickness m.
  - `item` (integer): The item; default the selected items.
- **`operandi.physics.surface.add`** — Add a Particle Surface around each selected (or given) Particles item, sand, snow, soil or liquid mesh, or any mesh's points: a new mesh item that shows a closed, smooth surface around the simulated particles at every frame (a field from the particles, meshed on a voxel grid), so it renders, exports and freezes like any mesh. Radius and Voxel Size start from the source's particle size; the polygons take the source's material. Selects the new surface. One undo step.
  - `item` (integer): The item; default the selected items.
- **`operandi.physics.surface.freeze`** — Freeze the selected (or given) Particle Surfaces: the surface shown at the current frame becomes the item's own mesh and the item stops following the particles. Simulates up to the current frame when it isn't cached. One undo step.
  - `item` (integer): The item; default the selected items.
- **`operandi.physics.surface.set`** — Set one setting of the selected (or given) Particle Surfaces. One undo step.
  - `attr` (string, required): enable, source, radius, voxelSize, reach, smoothing, useSizes or material.
  - `value` (any, required): The new value: a number, on/off, an item id (source) or a material name. SI units: radius and voxelSize m; reach is a multiple of the radius (1 to 8); smoothing is a pass count (0 to 50).
  - `item` (integer): The item; default the selected items.
- **`operandi.physics.simulate`** — Simulate every Dynamics Solver from its start to its last frame (or to frame), filling the simulation cache. The scene itself doesn't change and nothing is undone; the cache is saved beside the scene as <scene>.opsim.
  - `frame` (integer): Simulate up to this frame; default each solver's last.
- **`operandi.physics.clearCache`** — Forget every simulated frame of every Dynamics Solver; bodies show their setup poses until simulated again. No arguments.
- **`operandi.physics.bake`** — Write the cached motion of every dynamic body (or item) as thinned linear position and rotation keys, and make the baked bodies kinematic. One undo step. Simulate first.
  - `item` (integer): Only this body; default every dynamic body.
- **`operandi.physics.query`** — Read the Dynamics Solvers (settings, frame range, cache: valid, stale and missing frames, problems), every physics body's settings (goal included), every Dynamics Constraint (with whether it has broken by the current frame), every Dynamics Force, every Particles item (with how many particles it shows) and every Particle Emitter as JSON. No arguments.
- **`operandi.physics.events`** — Read every event of the simulated frames of every Dynamics Solver: impacts (two bodies that start touching at least minImpulse hard, with the place) and constraints that broke, by solver and frame, as JSON.
  - `minImpulse` (number): Leave out impacts softer than this, N·s; default 1.
- **`operandi.acs.rigAdd`** — Add a character rig with the chosen preset’s guides, height tall, standing at position facing +Z. One undo step; the rig is selected.
  - `preset` (string): biped (default: the ACS3 Biped), bipedGame, bipedUnreal, bipedAdv, retargetBiped, retargetBipedGame, retargetBipedUnreal (ACS3's Retarget Biped and its face-less variants), quadruped, rex, car (path-driven vehicle) or simpleBiped (the 15-guide biped of older scenes).
  - `name` (string): The root’s name (defaults to the preset label).
  - `height` (number): Reference size: the character's height in metres (default 1.8; use 5 for the Car preset's original scale).
  - `position` (string): Where its feet stand, x,y,z (default 0,0,0).
- **`operandi.acs.bind`** — Bind the meshes (items, default the selected meshes) to the rig's skeleton from its root joint, one undo step; the rig goes to the Form context. Takes operandi.skin.bind's options (type heat by default, falloff, segments, limitWeights, weightsPerVertex, minimumWeight, dualQuaternion).
  - `rig` (integer): The rig's root (default the selected rig, else the newest).
  - `items` (string): Mesh item ids, comma separated (default the selected meshes).
  - `type` (string): rigid, distance, visible or heat (default heat).
  - `falloff` (string): low, medium (default) or high.
  - `limitWeights` (boolean): Keep at most weightsPerVertex joints a point (default false).
  - `weightsPerVertex` (integer): 1 to 8 (default 4).
  - `dualQuaternion` (boolean): The skin blends by dual quaternions (default false).
- **`operandi.acs.meshAssign`** — Add the meshes (items, default the selected meshes) to the rig's bind meshes; rig items are refused. One undo step; Bind with nothing selected binds the ones not yet bound.
  - `rig` (integer): The rig's root (default the selected rig, else the newest).
  - `items` (string): Mesh item ids, comma separated (default the selected meshes).
- **`operandi.acs.meshUnassign`** — Take the meshes (items, default the selected meshes) off the rig's bind meshes, one undo step. A bound mesh is refused unless autoUnbind, which unbinds it first (keeping its weight maps).
  - `rig` (integer): The rig's root (default the selected rig, else the newest).
  - `items` (string): Mesh item ids, comma separated (default the selected meshes).
  - `autoUnbind` (boolean): Unbind bound meshes first (default false).
- **`operandi.acs.unbind`** — Unbind the meshes (items, default the selected meshes bound to the rig), one undo step in the Form context. keepMaps true (default) leaves the weight maps so Bind from Maps can bind again as it was.
  - `rig` (integer): The rig's root (default the selected rig, else the newest).
  - `items` (string): Mesh item ids, comma separated (default the selected bound meshes).
  - `keepMaps` (boolean): Keep the weight maps (default true).
- **`operandi.acs.bindFromMap`** — Bind the meshes (items, default the selected meshes) to the rig's joints using their own weight maps, one undo step in the Form context: each joint takes the map given in map, else the map named like the joint, else like its role (case ignored); empty maps and joints with no map are left out. operandi.acs.bindMap shows the matches first.
  - `rig` (integer): The rig's root (default the selected rig, else the newest).
  - `items` (string): Mesh item ids, comma separated (default the selected meshes).
  - `map` (string): role=map (or joint name=map) pairs, comma separated, for maps named otherwise; role= (empty) gives the joint no map.
- **`operandi.acs.bindMap`** — Read the bind map of item (default the selected mesh): rig, item, bound, and joints (role, joint id, name, map or null). map takes the same pairs as Bind from Maps.
  - `rig` (integer): The rig's root (default the selected rig, else the newest).
  - `item` (integer): The mesh (default the selected one).
  - `map` (string): role=map pairs to try first, comma separated.
- **`operandi.acs.bindCopy`** — Copy the skin of from (default the selected mesh bound to the rig) to the meshes (items, default the other selected meshes), one undo step in the Form context: each keeps only the joints whose weight map it has with some weight. They join the rig's bind meshes.
  - `rig` (integer): The rig's root (default the selected rig, else the newest).
  - `from` (integer): The bound mesh to copy from (default the selected bound mesh).
  - `items` (string): Mesh item ids, comma separated (default the other selected meshes).
- **`operandi.acs.bindTransfer`** — Sample the skin weight maps of from (default the selected mesh bound to the rig) onto the meshes (items, default the other selected meshes) in world space, then copy its bind, leaving out joints whose map came out empty; one undo step in the Form context. They join the rig's bind meshes.
  - `rig` (integer): The rig's root (default the selected rig, else the newest).
  - `from` (integer): The bound mesh to transfer from (default the selected bound mesh).
  - `items` (string): Mesh item ids, comma separated (default the other selected meshes).
  - `method` (string): distance (nearest spot, default) or raycast (along each point's normal).
- **`operandi.acs.mirrorWeights`** — Rebuild the weights on the side away from from (default right) as the mirror image of that side across the rig root's YZ plane, one undo step in the Form context: a point takes, in each joint's map, the weight its mirror point has in the twin joint's map; centre joints mirror onto themselves. Meshes are items, default the selected meshes bound to the rig.
  - `rig` (integer): The rig's root (default the selected rig, else the newest).
  - `items` (string): Mesh item ids, comma separated (default the selected bound meshes).
  - `from` (string): right (default) or left: the side copied.
  - `joints` (string): Only these joint roles (and their twins), comma separated.
  - `tolerance` (number): How close a point must be to its mirror spot, in metres (default 0.0001).
  - `symmetry` (string): position (default): mirror points by place; topology: by the mesh's connectivity, for a posed or uneven mesh whose sides are built alike.
- **`operandi.acs.optimize`** — Remove from the skins of the meshes (items, default the selected bound meshes, else every mesh bound to the rig) the joints whose weight map is missing or empty; the maps stay. One undo step in the Form context.
  - `rig` (integer): The rig's root (default the selected rig, else the newest).
  - `items` (string): Mesh item ids, comma separated (default the selected bound meshes, else all).
- **`operandi.acs.selectDeforming`** — Select the joints of the rig with some weight on item (default the selected mesh), one undo step.
  - `rig` (integer): The rig's root (default the selected rig, else the newest).
  - `item` (integer): The bound mesh (default the selected one).
- **`operandi.acs.rigidAttach`** — Attach the items (default the selected items that aren't the rig's) to joint (an id or role, default the last selected joint) with a Transform constraint holding their rest offset, one undo step in the Form context. An item attached before moves to the new joint.
  - `rig` (integer): The rig's root (default the selected rig, else the newest).
  - `items` (string): Item ids, comma separated (default the selected items).
  - `joint` (string): The joint: an id or a role such as head.C.base (default the last selected joint).
- **`operandi.acs.mergeRigid`** — Merge rigid meshes into a mesh bound to the rig, one undo step in the Form context: each one's polygons are added to it with full weight in its joint's map (the joint joins the skin if it wasn't in it), so it moves as before; the merged rigid meshes are deleted.
  - `rig` (integer): The rig's root (default the selected rig, else the newest).
  - `items` (string): Rigid mesh ids, comma separated (default the selected rigid meshes, else all of the rig's).
  - `into` (integer): The bound mesh to merge into (default the shown resolution's first bound bind mesh).
- **`operandi.acs.detach`** — Detach the items (default the selected items) from the rig, one undo step in the Form context; each keeps its place.
  - `rig` (integer): The rig's root (default the selected rig, else the newest).
  - `items` (string): Item ids, comma separated (default the selected items).
- **`operandi.acs.proxyAutoSetup`** — Cut each bound bind mesh (of the current resolution) into one mesh per joint (a polygon goes to the joint with the most weight on its points), attach each to its joint as a proxy, put them in a new resolution name and show it; one undo step in the Form context. The first time, the bind meshes go in a Default resolution.
  - `rig` (integer): The rig's root (default the selected rig, else the newest).
  - `name` (string): The new resolution (default Proxy).
- **`operandi.acs.boxProxyAutoSetup`** — Make a box along each joint's bone to its first child joint, 0.3 of its length across, attach it to the joint as a proxy, put them in a new resolution name and show it; one undo step in the Form context.
  - `rig` (integer): The rig's root (default the selected rig, else the newest).
  - `name` (string): The new resolution (default Box Proxy).
- **`operandi.acs.resolutionAdd`** — Add resolution name holding the meshes (items, default the selected meshes), one undo step.
  - `rig` (integer): The rig's root (default the selected rig, else the newest).
  - `name` (string, required): The resolution's name.
  - `items` (string): Mesh item ids, comma separated (default the selected meshes).
- **`operandi.acs.resolutionRemove`** — Remove resolution name, one undo step; if it was shown, every mesh shows.
  - `rig` (integer): The rig's root (default the selected rig, else the newest).
  - `name` (string, required): The resolution's name.
- **`operandi.acs.resolutionRename`** — Rename resolution name to newName, one undo step.
  - `rig` (integer): The rig's root (default the selected rig, else the newest).
  - `name` (string, required): The resolution's name.
  - `newName` (string, required): Its new name.
- **`operandi.acs.resolutionSet`** — Show resolution name: meshes in other resolutions hide, meshes in none always show; no name shows every mesh. One undo step.
  - `rig` (integer): The rig's root (default the selected rig, else the newest).
  - `name` (string): The resolution (none: show every mesh).
- **`operandi.acs.resolutionAssign`** — Add the meshes (items, default the selected meshes) to resolution name, one undo step.
  - `rig` (integer): The rig's root (default the selected rig, else the newest).
  - `name` (string, required): The resolution's name.
  - `items` (string): Mesh item ids, comma separated (default the selected meshes).
- **`operandi.acs.resolutionUnassign`** — Take the meshes (items, default the selected meshes) out of resolution name, one undo step.
  - `rig` (integer): The rig's root (default the selected rig, else the newest).
  - `name` (string, required): The resolution's name.
  - `items` (string): Mesh item ids, comma separated (default the selected meshes).
- **`operandi.acs.build`** — Build the rig's bind skeleton from its guides under a Skeleton group, or move the existing joints onto the guides, one undo step in Setup mode. Joints keep their ids, so bound meshes keep their weights; joints a lower option count drops are deleted unless a mesh is bound to them.
  - `rig` (integer): The rig's root (default the selected rig, else the newest).
- **`operandi.acs.context`** — Switch the rig's context: guide shows only its guides, the others its skeleton; every context but animate is Setup mode. A view state saved with the scene: not an undo step.
  - `rig` (integer): The rig's root (default the selected rig, else the newest).
  - `context` (string, required): assembly, guide, meshes, form or animate.
- **`operandi.acs.controllerMove`** — Move one of the rig's controllers by offset (a world x,y,z), one undo step. The joints it drives follow; moving the spine's Lower (spine.C.lower) or Upper (spine.C.upper) controller bends the vertebrae between them. Controllers show and pick in the Animate context.
  - `rig` (integer): The rig's root (default the selected rig, else the newest).
  - `controller` (string, required): The controller's id, the role of the joint it drives (spine.C.chest), or spine.C.lower / spine.C.upper.
  - `offset` (string, required): The world move x,y,z.
- **`operandi.acs.controllerScale`** — Set one of the rig's controllers' scale (a number, or x,y,z in its own axes), one undo step. On a Stretch controller (leg.L.stretch, arm.R.stretch, neck.C.stretch, head.C.stretch, root.C.stretch, spine.C.hipsStretch, spine.C.chestStretch) Z lengthens the part's bones and X and Y squash their thickness; Root Stretch scales the whole rig.
  - `rig` (integer): The rig's root (default the selected rig, else the newest).
  - `controller` (string, required): The controller's id or role (leg.L.stretch).
  - `scale` (string, required): The scale: one number for all three axes, or x,y,z.
- **`operandi.acs.controllerTurn`** — Turn one of the rig's controllers by angle (radians) about axis (a world direction, default 0,0,1) through its own centre, one undo step. The joint it drives, and the joints under that one, follow. Controllers show and pick in the Animate context.
  - `rig` (integer): The rig's root (default the selected rig, else the newest).
  - `controller` (string, required): The controller's id, the role of the joint it drives (arm.L.forearm), or spine.C.lower / spine.C.upper.
  - `axis` (string): The world axis x,y,z to turn about (default 0,0,1).
  - `angle` (number, required): How far to turn, in radians.
- **`operandi.acs.ikfk`** — Switch an arm or leg of the rig between IK and FK, one undo step. With match on (the default) the controllers being switched to first take the limb's current pose: FK controllers copy the IK pose, or the IK hand (or reverse foot) and pole move to the FK pose. In the Animate context only the active mode's controllers show.
  - `rig` (integer): The rig's root (default the selected rig, else the newest).
  - `limb` (string): Limb module id, such as arm.L, leg.R, or frontLeg.L (defaults to the selected controller’s limb).
  - `to` (string): ik, fk or toggle (default toggle).
  - `match` (boolean): Match the pose before switching (default true).
- **`operandi.acs.panelSet`** — Set a channel of one of the rig's panel controllers, one undo step, keyed per Auto Key like any user channel. Leg and Arm panels: IKFKBlend, AutoSteppedBlending, IKStretching, SoftIK, IsolateOrientation, Thigh/Shin/Arm/Forearm AutoTwist and ManualTwist, MinimumTwist and MaximumTwist. Spine: StretchAmount, IsolateOrientation. Head and Eyes: Targeting, SteppedBlending, PinToTarget, TargetStretchAmount, IsolateOrientation. Shoulders: Targeting, PinToTarget, AutoStretchAmount. Base: CycleMode. Neck and fingers: IsolateOrientation, IndControllersVisible. Car Body: Offset, FrontWheelsPathOffset, EnableAutoBanking, AutoBankingStrength, MaximumAutoBankingAngle.
  - `rig` (integer): The rig's root (default the selected rig, else the newest).
  - `panel` (string, required): The panel: its part (leg.L, arm.R, spine, neck, head, eyes, shoulder.L, base, thumb.L ...), its role (leg.L.panel) or its id.
  - `channel` (string, required): The channel's name (IKStretching).
  - `value` (string, required): The value: a number (0..1 for amounts), or true/false for IndControllersVisible.
- **`operandi.acs.animSpace`** — Set a controller's Animation Space, one undo step made in Setup. Dynamic adds a Space Switcher whose spaces are World and Default (the controller's parent), on Default, so nothing moves; Fixed removes the switcher and its keys. Build Skeleton makes the IK hands, reverse feet and pole vectors Dynamic.
  - `rig` (integer): The rig's root (default the selected rig, else the newest).
  - `controller` (string): The controller: its id or role (arm.L.ikHand); default the first selected controller.
  - `space` (string): fixed, dynamic or toggle (default toggle).
- **`operandi.acs.spaceSet`** — Switch a Dynamic controller's space, one undo step. The switch is compensated: the controller stays where it is and follows the new space from then on. When the space is Animated the switch is keyed (stepped) at the current frame, so earlier frames keep the old space.
  - `rig` (integer): The rig's root (default the selected rig, else the newest).
  - `controller` (string): The controller: its id or role (arm.L.ikHand); default the first selected controller.
  - `space` (string, required): world, default, a space number (0 World, 1 Default, 2 and up the added parents) or an added parent's name.
- **`operandi.acs.spaceAdd`** — Add a parent to a Dynamic controller's spaces and switch to it, one undo step, compensated (keyed when Animated). With no parent given, the item selected after the controller is the new parent. A parent it has already is just switched to.
  - `rig` (integer): The rig's root (default the selected rig, else the newest).
  - `controller` (string): The controller: its id or role (arm.L.ikHand); default the first selected controller.
  - `parent` (string): The new space: an item id, an item name or a controller role (default the item selected after the controller).
- **`operandi.acs.spaceRemove`** — Remove the space a Dynamic controller follows now, one undo step. World and Default can't be removed. When the space is Animated, the keys that chose it go and later choices renumber; otherwise the controller goes back to Default without moving.
  - `rig` (integer): The rig's root (default the selected rig, else the newest).
  - `controller` (string): The controller: its id or role (arm.L.ikHand); default the first selected controller.
- **`operandi.acs.spaceDefault`** — Make an item the Default space of a controller, one undo step made in Setup. The Space Switcher is made again with that item as Default (added spaces and the switcher's keys go), on Default, and the controller doesn't move.
  - `rig` (integer): The rig's root (default the selected rig, else the newest).
  - `controller` (string): The controller: its id or role (arm.L.ikHand); default the first selected controller.
  - `parent` (string): The new Default: an item id, an item name or a controller role (default the item selected after the controller).
- **`operandi.acs.spaceAnimated`** — Turn a Dynamic controller's space animation on or off, one undo step. On keys the Space Switcher at frame 0 (stepped), so every later switch is keyed and earlier frames keep their space. Off removes the switcher's keys and puts it back to its setup values (Default).
  - `rig` (integer): The rig's root (default the selected rig, else the newest).
  - `controller` (string): The controller: its id or role (arm.L.ikHand); default the first selected controller.
  - `on` (boolean): true, false or toggle (default toggle).
- **`operandi.acs.guideFit`** — Fit the rig's guides to a character mesh (mesh, default the selected mesh), one undo step: the rig stands on the mesh's floor at its centre, its reference size becomes the mesh's height and the guides go to their places; with embed (default true) each guide moves into the middle of the mesh where it is (limb centres, head top, finger and toe tips). Best on a T-pose character facing +Z.
  - `rig` (integer): The rig's root (default the selected rig, else the newest).
  - `mesh` (integer): The character's mesh item (default the selected mesh).
  - `embed` (boolean): Move guides into the mesh (default true).
- **`operandi.acs.guideMirror`** — Mirror the guides from one side to the other across the rig root's centre plane, one undo step. Centre guides go onto the plane.
  - `rig` (integer): The rig's root (default the selected rig, else the newest).
  - `from` (string): left (default) or right.
- **`operandi.acs.guideMove`** — Move a guide (an id or a role such as leg.L.shin) to a world position, one undo step; its child guides move with it. With symmetry on, the other side's twin follows and a centre guide stays on the centre plane.
  - `rig` (integer): The rig's root (default the selected rig, else the newest).
  - `guide` (string, required): The guide's id or role.
  - `position` (string, required): World position x,y,z.
- **`operandi.acs.guideReset`** — Put the rig's guides back at the Biped template for its reference size, relative to the root, one undo step. Guides deleted by hand are made again.
  - `rig` (integer): The rig's root (default the selected rig, else the newest).
- **`operandi.acs.options`** — Set the rig's options, one undo step: spine (vertebrae: 2-15 on the ACS3 Biped, 1-8 on the Simple Biped), neck (1-4), upperArmTwist, forearmTwist, thighTwist, shinTwist (twist joints, both sides: 0-15, or 0-4 on the Simple Biped), symmetry (guide symmetry) and referenceSize (scales the guides about the root). A built skeleton rebuilds to the new counts.
  - `rig` (integer): The rig's root (default the selected rig, else the newest).
  - `spine` (string): Vertebrae between the spine root and the chest (default 3), each with its own guide on the ACS3 Biped; more or fewer steps it, as for the other counts.
  - `neck` (string): Neck joints, 1 to 4 (default 1).
  - `upperArmTwist` (string): Upper arm twist joints (ACS3 Biped default 2).
  - `forearmTwist` (string): Forearm twist joints (default 2).
  - `thighTwist` (string): Thigh twist joints (default 2).
  - `shinTwist` (string): Shin twist joints (default 1).
  - `symmetry` (string): Guide symmetry (ACS-31): true, false or toggle.
  - `referenceSize` (number): The character's height in metres; guides scale to it.
- **`operandi.acs.query`** — Read rigs as JSON: root, name, preset, context, symmetry, referenceSize, options, modules (with their guides), guides, joints, controllers and spineRig (role, id, name, side, parent, world position, and posed: where the rig puts it now), panels (role, id and each channel's value), stretchScale (each stretch controller's scale), spaces (each Dynamic controller's role, switcher, current space, its spaces World, Default and added ones, and whether it is animated), boundMeshes, bindMeshes (id, name, bound) attach (attachments, resolutions and the shown resolution) and retarget (source, sourceName and links: role, controller, source, sourceName). rig limits it to one.
  - `rig` (integer): Only this rig.
- **`operandi.acs.retargetInit`** — Set the rig's retarget source to source (the root of another skeleton, default the selected item) and, unless autoLink is false, link its joints to the controllers by ACS3's name map (mixamorig:LeftArm, LeftUpLeg, lShldr ...; the source root drives the Root controller). Needs an ACS3 Biped with its skeleton built. One undo step.
  - `rig` (integer): The rig's root (default the selected rig, else the newest).
  - `source` (integer): The source skeleton's root item (default the selected item).
  - `autoLink` (boolean): Link joints to controllers by name (default true).
- **`operandi.acs.retargetAutoLink`** — Replace the rig's retarget links with ACS3's name matches on its source skeleton. One undo step.
  - `rig` (integer): The rig's root (default the selected rig, else the newest).
- **`operandi.acs.retargetLink`** — Link controller (an id or a role such as arm.L.forearm) to source joint source (an item in the source skeleton; none unlinks it). A source joint drives one controller, so its old link goes. One undo step.
  - `rig` (integer): The rig's root (default the selected rig, else the newest).
  - `controller` (string, required): The controller: an item id or a role (arm.L.forearm, root.C.main).
  - `source` (string, required): A joint of the source skeleton (item id), or none.
- **`operandi.acs.retargetClearLinks`** — Remove every retarget link of the rig. One undo step.
  - `rig` (integer): The rig's root (default the selected rig, else the newest).
- **`operandi.acs.retargetBake`** — Key the rig's linked controllers on every frame from from to to (default the current range): each takes its source joint's turn since the rest pose (world space), and the Root controller puts the hips where the source's root goes, scaled by hip height; with solve fullBody (the default) the arms and legs then bend so the feet follow the source's (scaled the same) and the hands reach as far as the source's. Rotation keys on every linked controller and position keys on the Root only; those channels' old keys go. The arms and legs switch to FK. One undo step.
  - `rig` (integer): The rig's root (default the selected rig, else the newest).
  - `from` (integer): First frame (default the current range's start).
  - `to` (integer): Last frame (default the current range's end).
  - `solve` (string): fullBody (default: then the arms and legs bend so the hands and feet reach the source's) or rotations (turns only).
- **`operandi.acs.retargetReduceKeys`** — Remove keys from the channels a retarget bake writes wherever the curve stays within tolerance of every original key (default 0.0017: 0.1 degree, 0.1 mm). One undo step.
  - `rig` (integer): The rig's root (default the selected rig, else the newest).
  - `tolerance` (number): Largest change allowed, radians or metres (default 0.0017).
- **`operandi.acs.retargetCleanUp`** — Remove the rig's retargeting (source and links). Baked keys stay. One undo step.
  - `rig` (integer): The rig's root (default the selected rig, else the newest).
- **`operandi.acs.retargetMapSave`** — Write the rig's retarget links to filename as JSON: each controller role with its source joint's name. Changes nothing in the scene.
  - `rig` (integer): The rig's root (default the selected rig, else the newest).
  - `filename` (string, required): The map file to write (.json).
- **`operandi.acs.retargetMapLoad`** — Read a retarget map file and link each controller it names to the source joint of that name (exactly, else by ACS3's name key). Replaces the rig's links. One undo step.
  - `rig` (integer): The rig's root (default the selected rig, else the newest).
  - `filename` (string, required): The map file to read.
- **`operandi.acs.retargetSkeletonAttach`** — Attach the rig's retarget skeleton, one undo step in the Form context: each mapped controller turns by its retarget joint's turn away from rest (the Root also moves with it), times the Retargeting panel's Blending and the part's weight; the controllers keep their own keys on top. Attaching again measures rest anew.
  - `rig` (integer): The rig's root (default the selected rig, else the newest).
- **`operandi.acs.retargetSkeletonDetach`** — Detach the rig's retarget skeleton, one undo step in the Form context: the controllers go back to their own keys only.
  - `rig` (integer): The rig's root (default the selected rig, else the newest).
- **`operandi.acs.presetSave`** — Write a preset of kind guide (every guide's channels and the reference size), pose (the selected controllers' channels, or all controllers' when none is selected) or action (every keyed controller channel's curve) to filename. Changes nothing in the scene.
  - `rig` (integer): The rig's root (default the selected rig, else the newest).
  - `kind` (string, required): guide, pose or action.
  - `filename` (string, required): The .rigpreset file to write.
- **`operandi.acs.presetLoad`** — Load a .rigpreset file (or an ACS3 pose or action .lxp, matched to the controllers by name) onto the rig, one undo step. A guide preset places the guides (Setup mode) and sets the reference size; a pose preset sets and keys the controllers at the current time, mirrored when mirror is true (auto: when a one-sided pose loads onto a selected controller of the other side); an action preset replaces its channels' curves.
  - `rig` (integer): The rig's root (default the selected rig, else the newest).
  - `filename` (string, required): The .rigpreset (or ACS3 .lxp pose or action) file to read.
  - `mirror` (string): Pose presets: auto (default), true or false.
- **`operandi.muscle.add`** — Add a muscle: a mesh item with a Muscle step running from start to end (any two items; default the first two selected, or two new locators 30 cm apart when nothing is selected). Its Rest Length is their distance now. One undo step; the muscle is selected.
  - `start` (integer): The item the muscle starts at (default the first selected item).
  - `end` (integer): The item it ends at (default the second selected item).
- **`operandi.muscle.addArmMuscles`** — Add a bicep and a tricep to each arm of an ACS3 Biped whose skeleton is built, in a Muscles group under the rig, mirrored left and right, and attach them to every mesh bound to the rig. Arms that already have theirs are left alone. One undo step.
  - `rig` (integer): The rig's root (default the selected rig, else the newest).
- **`operandi.muscle.addBodyMuscles`** — Add a bicep, tricep, forearm top and underside, front and back thigh, calf, pectoral, deltoid, trapezius, lat, glute, abs, neck and jaw muscle to each side of an ACS3 Biped whose skeleton is built, in a Muscles group under the rig, sized to the rig, mirrored left and right, colliding with each other, and attach them to every mesh bound to the rig. Muscles that are already there are left alone, so it never makes doubles. One undo step.
  - `rig` (integer): The rig's root (default the selected rig, else the newest).
- **`operandi.muscle.attach`** — Make a mesh ride muscles: adds them to the mesh's Muscle Push step, made right after its skin step the first time. Muscles it already has are left alone. One undo step.
  - `item` (integer): The mesh to push (default the last selected mesh that isn't a muscle).
  - `muscles` (string): Muscle item ids, comma separated (default the selected muscles).
- **`operandi.muscle.mirror`** — Make each muscle's twin on the other side of its rig (the world's X = 0 without a rig): the same values between the mirrored Start and End. A twin that already exists (the same name with _L and _R swapped) is updated instead, and its anchors moved. A new twin is attached to the meshes the muscle pushes. One undo step.
  - `item` (integer): One muscle item (default the selected muscles).
  - `muscles` (string): Muscle item ids, comma separated (default the selected muscles).
- **`operandi.muscle.query`** — Read muscles as JSON: muscles (item, name, op, values, length, start and end in world space, fatness, restRadius and radius at the middle, points; or problem) and skins (item, name, op, muscles, reach, strength, weightMap, afterSkin). item limits it to one.
  - `item` (integer): Only this item.
- **`operandi.muscle.setRest`** — Set the Rest Length of the muscles (items, default the selected muscles) to the distance between their Start and End now. One undo step.
  - `items` (string): Muscle item ids, comma separated (default the selected muscles).
- **`operandi.weight.adjust`** — Change a weight map over the points, one undo step: additive (default) adds weight (negative lowers), off sets it; normalize lowers the other maps so totals stay at most 100%.
  - `item` (integer): The mesh (default the selected one).
  - `map` (string): The weight map (default the selected one).
  - `points` (string): Point indices, comma separated (default the selected points, else all).
  - `weight` (number, required): The amount (0-1; negative lowers when additive).
  - `additive` (boolean): Add (default true) or set.
  - `normalize` (boolean): Keep totals at most 100% by lowering the other maps.
- **`operandi.weight.isolate`** — Remove the map's values outside the points (default the selected points), one undo step.
  - `item` (integer): The mesh (default the selected one).
  - `map` (string): The weight map (default the selected one).
  - `points` (string): Point indices, comma separated (default the selected points, else all).
- **`operandi.weight.merge`** — Add map from into map into (default the selected map), capped at 1, and remove from unless remove is false; one undo step.
  - `item` (integer): The mesh (default the selected one).
  - `from` (string, required): The map merged in.
  - `into` (string): The map it goes into (default the selected one).
  - `remove` (boolean): Remove from afterwards (default true).
- **`operandi.weight.mirror`** — Mirror every weight map (or map) across axis (default X) from the + side to the − side (from:minus the other way), matching points by position within tolerance, _L/_R maps swapped; one undo step.
  - `item` (integer): The mesh (default the selected one).
  - `map` (string): The weight map (default the selected one).
  - `axis` (string): X (default), Y or Z.
  - `from` (string): plus (default) or minus: the side copied.
  - `tolerance` (number): Matching distance (default 0.0001).
  - `suffixPlus` (string): Default _L.
  - `suffixMinus` (string): Default _R.
- **`operandi.weight.normalize`** — Scale each point's weights (the skin's joint maps on a bound mesh, else every weight map) to add up to 1, over the points (default selected, else all); one undo step.
  - `item` (integer): The mesh (default the selected one).
  - `map` (string): The weight map (default the selected one).
  - `points` (string): Point indices, comma separated (default the selected points, else all).
- **`operandi.weight.query`** — Read weight maps as JSON: item, maps, skin (its joint maps), selected; with map, values (point: weight) or with vertex its value; with vertex alone, weights (map: weight) and total.
  - `item` (integer): The mesh (default the selected one).
  - `map` (string): The weight map (default the selected one).
  - `vertex` (integer): A point index.
- **`operandi.weight.set`** — Set map's value at points to value (0-1), or erase:true removes it; normalize lowers the other maps; one undo step.
  - `item` (integer): The mesh (default the selected one).
  - `map` (string): The weight map (default the selected one).
  - `points` (string, required): Point indices, comma separated.
  - `value` (number): 0 to 1.
  - `erase` (boolean): Remove the value (no weight at all).
  - `normalize` (boolean): Keep totals at most 100%.
- **`operandi.weight.smooth`** — Blur the map once over the points (default selected, else all): each moves amount (default 0.5) of the way to its neighbours' mean; one undo step.
  - `item` (integer): The mesh (default the selected one).
  - `map` (string): The weight map (default the selected one).
  - `points` (string): Point indices, comma separated (default the selected points, else all).
  - `amount` (number): 0 to 1 (default 0.5).
- **`operandi.weight.split`** — Split map by the side of axis (default X): + side into map_L, − side into map_R, points on the plane half to each; removes the map unless remove is false; one undo step.
  - `item` (integer): The mesh (default the selected one).
  - `map` (string): The weight map (default the selected one).
  - `axis` (string): X (default), Y or Z.
  - `remove` (boolean): Remove the original (default true).
  - `suffixPlus` (string): Default _L.
  - `suffixMinus` (string): Default _R.
- **`operandi.weight.transfer`** — Copy every weight map (or map) of mesh from onto this mesh's points (default selected, else all): each takes the nearest source point's weights in world space; one undo step.
  - `item` (integer): The mesh (default the selected one).
  - `map` (string): The weight map (default the selected one).
  - `points` (string): Point indices, comma separated (default the selected points, else all).
  - `from` (integer, required): The source mesh item.
- **`operandi.eval.graph`** — Read the evaluation graph as JSON: nodes (id, kind time/channel/field/transform/shownMesh, item, name, label, dirty) and edges [from, to] (to reads from). item limits it to one item's nodes and the edges touching them.
  - `item` (integer): Only this item's nodes.
- **`operandi.render.frameRange`** — Render frames start..end (default the current range) with Cycles into folder (default the project's renders/) as <name>_0000.png; needs the running app. operandi.anim.query reports progress (job).
  - `start` (number): First frame (default the current range's).
  - `end` (number): Last frame (default the current range's).
  - `range` (string): current (default) or scene: which range start and end default to.
  - `folder` (string): Folder to write to.
  - `name` (string): File name before the frame number (default Render).
  - `samples` (integer): Samples per pixel (default the render settings').
  - `width` (integer): Width in pixels (with height).
  - `height` (integer): Height in pixels (with width).
  - `camera` (integer): Camera item (default the render camera).
- **`operandi.render.cancelRange`** — Stop the running frame range render or playblast. No arguments.
- **`operandi.view.playblast`** — Record frames start..end (default the current range) of the active 3D view, or through camera (render or an id) at its render size, times scale, to folder (default the project's renders/) as name (tokens <scene> <camera> <date> <time> <v>; never overwrites), then open it unless open is false; needs the running app.
  - `start` (number): First frame.
  - `end` (number): Last frame.
  - `range` (string): current (default) or scene.
  - `camera` (string): view (default: the view as it is), render (the render camera) or a camera's id: the movie is that camera's render picture.
  - `width` (number): Picture width in pixels (with height; default the camera's render size, or the view's).
  - `height` (number): Picture height in pixels (with width).
  - `scale` (number): Multiplier on the picture size, 0.05 to 4 (default 1).
  - `folder` (string): Folder to write to.
  - `name` (string): Name template (default <scene>_<camera>_v<v>; <v> is the next free version).
  - `open` (boolean): Open the result in the system player after (default true).
  - `format` (string): mp4 (default; also movie), mov (ProRes) or images (a PNG sequence). A movie needs ffmpeg; without it the images are kept.
  - `keep` (boolean): Keep the frames in <name>_frames beside the movie (default false).
  - `step` (number): Record every step-th frame, 1 to 100 (default 1); the movie plays at the scene rate divided by it.
  - `alpha` (boolean): Transparent background (default false). Use mov or images and a GPU-backed 3D view with a built-in shading style. MOV uses ProRes 4444 when available.
  - `burnIn` (boolean): Burn the frame number into the movie's lower left corner (default false; needs ffmpeg's drawtext, skipped with a note when it has none).
- **`operandi.acs.standardize`** — Save <scene><suffix>.opscene beside the saved scene and leave the open scene unchanged. Remove the selected Auto Rig's record while keeping its joints, controllers, constraints, IK and skin.
  - `rig` (integer): The rig's root (default the selected rig, else the newest).
  - `suffix` (string): Append to the scene name (default _std).
  - `delGuide` (boolean): Delete the rig's guides and Guides group (default true).
- **`operandi.acs.skeletonBake`** — Bake the evaluated bind joints into a separate plain joint hierarchy. The Unreal presets apply export names and orientation offsets. Each whole frame in the inclusive range is keyed, in one undo step.
  - `rig` (integer): The rig's root (default the selected rig, else the newest).
  - `preset` (string): none (default), unrealBiped or unrealRetargetBiped.
  - `start` (number): First frame (default the rig's first key, or 0).
  - `end` (number): Last frame (default the rig's last key, or 1).
- **`operandi.acs.moduleAdd`** — Add a module of kind with new guides above its socket (or at at), one undo step made in Setup. Build Skeleton then makes its joints and controller. Spines, arms and legs come from duplicating or mirroring one the rig has.
  - `rig` (integer): The rig's root (default the selected rig, else the newest).
  - `kind` (string, required): std.joint, std.advJoint, std.aimAtJoint or std.fkChain.
  - `name` (string, required): Its name: letters and digits, starting with a letter (tail).
  - `side` (string): center (default), left or right.
  - `plug` (string): The module it plugs into (spine.C); default none (a root module).
  - `socket` (string): The socket it plugs into (default that module's end: a chain's end, a limb's last joint).
  - `count` (integer): A chain's segments, 1 to 16 (default 1).
  - `controller` (boolean): Whether it gets FK controllers (default true).
  - `at` (string): x,y,z world place of its first guide (default above its socket).
- **`operandi.acs.moduleDelete`** — Delete a module with its submodules and guides, one undo step made in Setup. A right (lead side) module takes its left mirror twin along, as in ACS3; modules plugged into it are disconnected. Build Skeleton then removes its joints and controllers.
  - `rig` (integer): The rig's root (default the selected rig, else the newest).
  - `module` (string, required): The module's id: name.side (arm.L, neck.C).
- **`operandi.acs.moduleDuplicate`** — Duplicate a module and its submodules, one undo step made in Setup. The copy is named after it with a number (index2) and its guides move by offX, offY, offZ.
  - `rig` (integer): The rig's root (default the selected rig, else the newest).
  - `module` (string, required): The module's id: name.side (arm.L, neck.C).
  - `offX` (number): Guide offset X in metres (default -0.1).
  - `offY` (number): Guide offset Y in metres (default 0).
  - `offZ` (number): Guide offset Z in metres (default 0.1).
- **`operandi.acs.moduleMirror`** — Copy a left or right module and its submodules to the other side, guides mirrored across the rig's X = 0 plane, one undo step made in Setup. Plugs into sided modules go to their twins. With symmetry true the two become mirror twins. Centre modules don't mirror.
  - `rig` (integer): The rig's root (default the selected rig, else the newest).
  - `module` (string, required): The module's id: name.side (arm.L, neck.C).
  - `symmetry` (boolean): Link the copy and the original as mirror twins (default false).
- **`operandi.acs.moduleRename`** — Rename a module, one undo step made in Setup. Its guides, joints and controllers keep their items and take the new name in their roles; plugs, owners and twins naming it follow. Built-in features (IK, stretch, panels) find the Biped's arms, legs and spine by their names, so renaming those turns their features off.
  - `rig` (integer): The rig's root (default the selected rig, else the newest).
  - `module` (string, required): The module's id: name.side (arm.L, neck.C).
  - `name` (string, required): The new name: letters and digits, starting with a letter.
- **`operandi.acs.moduleSet`** — Set one or more properties of a module, one undo step made in Setup: side (with its submodules), count (a chain's segments; it then stops following the rig-wide option), controller, plug (another module, or none) and socket. Build Skeleton applies them.
  - `rig` (integer): The rig's root (default the selected rig, else the newest).
  - `module` (string, required): The module's id: name.side (arm.L, neck.C).
  - `side` (string): center, left or right.
  - `count` (integer): A chain's segments, 1 to 16.
  - `controller` (boolean): Whether it has FK controllers.
  - `plug` (string): The module it plugs into, or none.
  - `socket` (string): The socket it plugs into.
- **`operandi.acs.guideFlip`** — Flip the first guide of a Quadruped or Rex FK chain. Build Skeleton applies its new direction.
  - `rig` (integer): Rig root item id (default: selected or newest rig).
  - `module` (string): FK chain module id, for example tail.C or tail2.C.
- **`operandi.acs.eyelids`** — Add or remove both eyelid modules, one undo step. On a built rig this updates the skeleton and the eye panels.
  - `rig` (integer): Rig root id (defaults to the selected rig).
  - `enabled` (boolean): True adds eyelids, false removes them. Omit to toggle.
- **`operandi.acs.muscleDeform`** — Add or remove the muscle's deformation tip and skin eligibility, one undo step. Select the muscle, or specify its module id.
  - `rig` (integer): Rig root id (defaults to the selected rig).
  - `module` (string): Muscle module id, such as pectoralisMajor.L.
  - `enabled` (boolean): True enables deformation, false disables it. Omit to toggle.
- **`operandi.acs.carSetPathFromMesh`** — Copy a mesh containing a curve into the built Car's internal path mesh, preserving the source and its world geometry. The first curve supplies the route. One undo step.
  - `rig` (integer): The Car rig's root (default the selected Car, else the newest Car).
  - `mesh` (integer): The source mesh (default the first selected mesh).
- **`operandi.acs.carSelectPathMesh`** — Add the built Car's internal path mesh to the item selection.
  - `rig` (integer): The Car rig's root (default the selected Car, else the newest Car).
- **`operandi.acs.carRearAxles`** — Set the Car's rear axle count. A built skeleton updates in the same undo step. Removing joints in use by a skin is refused.
  - `rig` (integer): The Car rig's root (default the selected Car, else the newest Car).
  - `count` (integer or string, required): Rear axle count (zero or more), more or fewer.
- **`operandi.acs.carFrontAxle`** — Add or remove the Car's front axle. A built skeleton updates in the same undo step. Removing joints in use by a skin is refused.
  - `rig` (integer): The Car rig's root (default the selected Car, else the newest Car).
  - `enabled` (boolean or string, required): True, false, or toggle.
- **`operandi.acs.rootMotion`** — Add or remove the Base root-motion controller and bind joint in one undo step. Rebuilds a built rig.
  - `rig` (integer): Rig root item id (default: selected or newest rig).
  - `on` (boolean, required): True adds root motion, false removes it.
- **`operandi.acs.namingScheme`** — Rename the Auto Rig's items in one undo step.
  - `rig` (integer): Rig root id (defaults to selected or newest rig).
  - `scheme` (string, required): standard or alternate.
- **`operandi.acs.colorScheme`** — Set the palette used by the Auto Rig's guides and controllers.
  - `rig` (integer): Rig root id (defaults to selected or newest rig).
  - `scheme` (string, required): rbstd, rbdrk, rbvvd, rgstd, rgdrk, ymono or default.
- **`operandi.acs.itemColor`** — Set an item colour by its palette identifier, or clear the override.
  - `item` (integer): Guide or controller id (defaults to first selected item).
  - `color` (string, required): Palette colour id, such as ctrl1Wire or guide1, or none.
- **`operandi.acs.clayAutoSetup`** — Build Rig Clay polygon regions in one undo step.
  - `rig` (integer): Rig root id (defaults to the selected rig).
  - `mesh` (integer): One rig mesh (defaults to the selected meshes or the current resolution).
  - `source` (string): Default (weights and attachments), weights, attachments, or selectionSets.
  - `symmetry` (string): None (default), axis (local X), or topological.
- **`operandi.acs.clayAssign`** — Assign polygons to a Rig Clay region in one undo step.
  - `rig` (integer): Rig root id (defaults to the selected rig).
  - `mesh` (integer): Rig mesh (defaults to the selected meshes).
  - `polygons` (array of integers): Zero-based polygon indices (defaults to the polygon selection).
  - `module` (string): Module id, such as arm.L.
  - `controller` (string): Controller role, such as arm.L.hand, in place of a module.
  - `symmetry` (string): None (default), axis (local X), or topological.
- **`operandi.acs.clayClear`** — Clear a Rig Clay polygon region in one undo step.
  - `rig` (integer): Rig root id (defaults to the selected rig).
  - `mesh` (integer): Limit clearing to this rig mesh (defaults to every rig mesh).
  - `module` (string): Module id, such as arm.L.
  - `controller` (string): Controller role, such as arm.L.hand, in place of a module.
  - `symmetry` (string): None (default), axis, or topological. Axis and topological also clear the twin region.
- **`operandi.acs.clayMode`** — Turn Rig Clay viewport picking on or off for the open scene.
  - `enabled` (boolean): True enables Rig Clay, false disables it. Omit to toggle.
- **`operandi.key.offset`** — Move the selected keys by frames in time and by value, one undo step (GE-40/45).
  - `frames` (number): Frames to move by (default 0).
  - `value` (number): Value to add (default 0).
  - `link` (boolean): Related keys (X/Y/Z, R/G/B) at the same times move in time too (GE-42).
- **`operandi.key.transform`** — Transforms the selected keys at once, one undo step: times scaled around a pivot then moved, values the same (GE-44 Box Scale, GE-40/43).
  - `frames` (number): Frames to move by (default 0).
  - `value` (number): Value to add (default 0).
  - `timeFactor` (number): Time scale (default 1).
  - `timePivot` (number): Frame to scale time around (default 0).
  - `valueFactor` (number): Value scale (default 1).
  - `valuePivot` (number): Value to scale around (default 0).
- **`operandi.key.dropCopies`** — Drops copies of the selected keys on every frame along a drag, values moving evenly (GE-31 Ctrl+Shift+drag).
  - `frames` (number, required): Frames dragged (negative: earlier).
  - `value` (number): Value change at the end (default 0).
- **`operandi.curve.retime`** — Stretches timing between two frames so one frame lands on another; keys between follow (GE-X5 retime).
  - `channels` (string): Channels as item:name,...; default the selected channels, else the selected keys' channels.
  - `low` (number, required): Fixed frame before.
  - `high` (number, required): Fixed frame after.
  - `from` (number, required): The frame that moves.
  - `to` (number, required): Where it lands.
- **`operandi.curve.saveEnvelope`** — Saves channels' curves as an envelope preset file (GE-83).
  - `channels` (string): Channels as item:name,...; default the selected channels, else the selected keys' channels.
  - `path` (string, required): The .openvelope file to write.
- **`operandi.curve.applyEnvelope`** — Puts an envelope preset's curves on channels from a frame (GE-83).
  - `channels` (string): Channels as item:name,...; default the selected channels, else the selected keys' channels.
  - `path` (string, required): The .openvelope file.
  - `frame` (number): Start frame (default the current frame).
- **`operandi.key.setValue`** — Sets, adds to or multiplies the selected keys' values (GE-71 Set Value).
  - `value` (number, required): The value.
  - `mode` (string): set (default), add or multiply.
- **`operandi.key.scaleValue`** — Scales the selected keys' values around a value (GE-43).
  - `factor` (number, required): Factor.
  - `pivot` (number): The value to scale around (default 0).
- **`operandi.key.setFrame`** — Puts the selected keys at a frame (the earliest there, spacing kept), or moves them by frames (GE-71 Set Frame).
  - `frame` (number, required): Frame (or frames to move by with relative).
  - `relative` (boolean): Move by frame instead of to it.
- **`operandi.key.handle`** — Sets the selected keys' in or out handle: slope (value per frame) and/or weight; that side becomes Manual, a unified key's other side follows the slope (GE-50/53).
  - `side` (string): in or out (default out).
  - `slope` (number): Slope, value per frame.
  - `weight` (number): Weight 0.01-3 (1 is the plain length).
- **`operandi.key.break`** — Breaks the selected keys' handles so each side moves alone (GE-51). No arguments.
- **`operandi.key.unify`** — Unifies the selected keys' handles into one line (GE-51). No arguments.
- **`operandi.key.autoHandles`** — Puts the selected keys' handle weights back to Auto; with slopes:true their slopes too (GE-51/52).
  - `slopes` (boolean): Slopes back to Auto as well.
- **`operandi.key.add`** — Adds a key on a channel at a time and value (GE-31); the curve's own value when value is left out.
  - `channel` (string, required): item:name.
  - `frame` (number): Time in frames.
  - `time` (number): Time in seconds (instead of frame).
  - `value` (number): The key's value.
- **`operandi.key.keepShape`** — Keys channels at a time without changing their curves (GE-32 Key Keeping Shape).
  - `channels` (string): Channels as item:name,...; default the selected channels, else the selected keys' channels.
  - `frame` (number): Time in frames.
  - `time` (number): Time in seconds (instead of frame).
- **`operandi.curve.behavior`** — Sets curves' behaviour before the first key and/or after the last (GE-61).
  - `channels` (string): Channels as item:name,...; default the selected channels, else the selected keys' channels.
  - `pre` (string): constant, constantSmooth, linear, repeat, oscillate, oscillateSmooth, offsetRepeat, offsetRepeatSmooth or reset.
  - `post` (string): As pre.
- **`operandi.curve.interpolation`** — Sets curves' interpolation: every key's slopes (GE-60).
  - `channels` (string): Channels as item:name,...; default the selected channels, else the selected keys' channels.
  - `type` (string, required): curve, linear or stepped.
- **`operandi.curve.cycle`** — Turns the cycle option on or off: the last key matches the first (GE-62).
  - `channels` (string): Channels as item:name,...; default the selected channels, else the selected keys' channels.
  - `on` (boolean): On (default true).
- **`operandi.curve.shadow`** — Copy to Shadow, Replace with Shadow, Swap or Clear Shadow (GE-80).
  - `channels` (string): Channels as item:name,...; default the selected channels, else the selected keys' channels.
  - `action` (string): copy (default), replace, swap or clear.
- **`operandi.curve.eulerFilter`** — Unwraps rotation curves that jump by whole turns (GE-X1).
  - `channels` (string): Channels as item:name,...; default the selected channels, else the selected keys' channels.
- **`operandi.curve.simplify`** — Removes keys that change the curve by no more than a tolerance (GE-X2).
  - `channels` (string): Channels as item:name,...; default the selected channels, else the selected keys' channels.
  - `tolerance` (number): Largest change allowed (default 0.001).
- **`operandi.time.set`** — Sets the current time (TK-01); not an undo step (TK-05). Snaps to a frame with Time Snap on.
  - `frame` (number): Time in frames.
  - `time` (number): Time in seconds (instead of frame).
- **`operandi.time.step`** — Steps the current time by frames (TK-63; Shift+Left/Right, comma/period).
  - `frames` (number): Frames to step (default 1; negative steps back).
- **`operandi.time.go`** — Goes to the current range's first or last frame, or the previous, next, first or last key of the selected items or channels (TK-63).
  - `to` (string): first, last, prevKey, nextKey, firstKey or lastKey (default first).
- **`operandi.time.play`** — Plays or stops playback through the current range (TK-60; /).
  - `backwards` (boolean): Play backwards (default false).
  - `stop` (boolean): true stops, false starts; default toggles.
- **`operandi.time.keyTime`** — Sets the key time alone, where new keys land (TL-20), or resets it to follow the current time.
  - `frame` (number): Time in frames.
  - `time` (number): Time in seconds (instead of frame).
  - `reset` (boolean): Follow the current time again.
- **`operandi.channel.applyPreset`** — Apply Properties preset values to explicit item or shader layer channels.
  - `preset` (object, required): Preset name and channels as [target, value] pairs. Targets use item:name or layer:id:name.
- **`operandi.channel.copy`** — Copies channel values for Paste.
  - `channels` (string): item:name,... (default the selected channels).
- **`operandi.channel.paste`** — Pastes copied channel values: by name, else in order; one undo step.
  - `channels` (string): item:name,... (default the selected channels, else the selected items).
- **`operandi.channel.select`** — Selects a channel for keying (UIC-119), or clears the channel selection.
  - `channel` (string): item:name, or none.
  - `channels` (string): item:name,... all selected, none toggled (a Shift-click range or label sweep, #133).
  - `add` (boolean): Toggle channel: in the selection, or add channels: to it (default false: replace).
- **`operandi.key.select`** — Selects keys in the track row (TL-41).
  - `keys` (string): Comma-separated keys as item:name@frame or item:name@123t for exact ticks.
  - `mode` (string): replace, add, remove, all or clear (default replace).
- **`operandi.marker.select`** — Selects markers (TL-52).
  - `ids` (string): Marker ids, comma separated.
  - `add` (boolean): Add to the selection (default false).
- **`operandi.key.copy`** — Copies the selected keys (or the selected items' keys at the key time) to the key clipboard (TL-45/47); not an undo step. No arguments.
- **`operandi.key.set`** — Sets keys at the key time with the channels' current values (TK-20/21; S keys the selected channels).
  - `channels` (string): Channels as item:name,... (pos.X, rot.Y, scl.Z or an item.channel name); default the selected channels.
- **`operandi.key.toggle`** — A status-light click: keys the channels, or removes their keys at the key time when every one has one (TK-20).
  - `channels` (string): Channels as item:name,... (pos.X, rot.Y, scl.Z or an item.channel name); default the selected channels.
- **`operandi.key.remove`** — Removes the channels' keys at the key time or the given time (TK-24 Remove Key).
  - `channels` (string): Channels as item:name,... (pos.X, rot.Y, scl.Z or an item.channel name); default the selected channels.
  - `frame` (number): Time in frames.
  - `time` (number): Time in seconds (instead of frame).
- **`operandi.key.transforms`** — Keys position, rotation, scale or all three of the selected items (TK-22; Shift+W/E/R/Y).
  - `type` (string): position, rotation, scale or all (default all).
- **`operandi.key.items`** — Keys every animated channel of the selected items (TK-23; Shift+S). No arguments.
- **`operandi.key.removeAnimation`** — Removes every key of the channels, keeping their current values (TK-24).
  - `channels` (string): Channels as item:name,... (pos.X, rot.Y, scl.Z or an item.channel name); default the selected channels.
- **`operandi.key.reset`** — Removes every key of the channels and puts back their default values (TK-24).
  - `channels` (string): Channels as item:name,... (pos.X, rot.Y, scl.Z or an item.channel name); default the selected channels.
- **`operandi.key.bake`** — Keys the channels on every frame of the current range (TK-24).
  - `channels` (string): Channels as item:name,... (pos.X, rot.Y, scl.Z or an item.channel name); default the selected channels.
- **`operandi.key.apply`** — Keys every edited-but-not-keyed channel at the key time (TK-41 Apply). No arguments.
- **`operandi.key.discard`** — Drops every edited-but-not-keyed value back to its curve (TK-41 Discard). No arguments.
- **`operandi.key.autoKey`** — Sets Auto Key: off, animated or all (TK-30).
  - `mode` (string, required): off, animated or all.
- **`operandi.key.move`** — Moves the selected keys by frames (TL-42, Shift...).
  - `frames` (number, required): Frames to move (negative moves earlier).
- **`operandi.key.scale`** — Scales the selected keys' timing around a pivot (TL-43, Scale...).
  - `factor` (number, required): Timing factor, above 0.
  - `frame` (number): Pivot frame (default the key time).
  - `time` (number): Time in seconds (instead of frame).
- **`operandi.key.invert`** — Reverses the selected keys' timing within their span (TL-45 Invert...). No arguments.
- **`operandi.key.delete`** — Deletes the selected keys (TL-45 Delete / Delete Related).
  - `related` (boolean): Also the sibling X/Y/Z keys at the same times.
- **`operandi.key.slope`** — Sets the selected keys' slope type (TL-45/46).
  - `type` (string, required): auto, smoothFlat, autoFlat, flat, linear, linearIn, linearOut, stepped or manual.
  - `side` (string): in, out or both (default both; linearIn/Out pick theirs).
- **`operandi.key.cut`** — Copies the selected keys to the key clipboard, then deletes them (TL-45). No arguments.
- **`operandi.key.paste`** — Pastes the key clipboard at the key time (TL-45): merge, insert (later keys move along) or replace (keys in the pasted span go).
  - `mode` (string): merge, insert or replace (default merge).
- **`operandi.time.insertFrame`** — Moves the selected items' keys after the key time one frame later (TL-21). No arguments.
- **`operandi.time.removeFrame`** — Moves the selected items' keys after the key time one frame earlier, never deleting keys (TL-21). No arguments.
- **`operandi.time.settings`** — Sets the scene's time settings (TK-03/04): frame rate, scene and current range (frames), time display, Auto Key, Time Snap, Play Real Time, End Behavior, Auto Update Existing Keys.
  - `fps` (number): Frames per second.
  - `start` (number): Scene range start, frames.
  - `end` (number): Scene range end, frames.
  - `rangeStart` (number): Current range start, frames.
  - `rangeEnd` (number): Current range end, frames.
  - `display` (string): frames, seconds, smpte or film.
  - `autoKey` (string): off, animated or all.
  - `snap` (boolean): Time Snap.
  - `realTime` (boolean): Play Real Time.
  - `endBehavior` (string): hold, repeat or wrap.
  - `autoUpdate` (boolean): Auto Update Existing Keys.
- **`operandi.time.range`** — Sets the current range in frames (TL-13), or resets it to the scene range.
  - `start` (number): Start frame.
  - `end` (number): End frame.
  - `reset` (boolean): Back to the scene range.
- **`operandi.time.fit`** — Fits the current range to the selected items' or channels' keys, or every key (TL-14; A / Shift+A).
  - `all` (boolean): Every key in the scene.
- **`operandi.marker.add`** — Adds a time marker at the current or given time, owned by the selected item or the scene (TL-50/51; M).
  - `frame` (number): Time in frames.
  - `time` (number): Time in seconds (instead of frame).
  - `scene` (boolean): Owned by the scene even with items selected.
- **`operandi.marker.edit`** — Changes markers (TL-52/53): time, shift, length, end, label, shape, colour, Show Label, Frame Limits, Snap to Frames.
  - `ids` (string): Marker ids; default the selected markers.
  - `frame` (number): New start frame.
  - `shift` (number): Frames to move by.
  - `length` (number): Range length, frames (0: a plain marker).
  - `endFrame` (number): Range end frame.
  - `label` (string): Label.
  - `shape` (string): triangle, square, diamond or bar.
  - `color` (string): r,g,b 0-1.
  - `showLabel` (boolean): Show the label above the marker.
  - `frameLimits` (boolean): Limit playback and stepping to the range.
  - `snapToFrames` (boolean): Move start and end onto whole frames.
- **`operandi.marker.delete`** — Deletes markers (TL-52).
  - `ids` (string): Marker ids; default the selected markers.
- **`transform.channel`** — Set one transform channel of an item (default the active item); value "?" answers the current value. One undo step; on the Texture Locator a live Move/Rotate/Scale/Transform holds, one step inside that tool, as a drag of its handle (PD-Q12).
  - `name` (string, required): pos.X/Y/Z (metres), rot.X/Y/Z (radians, or with deg), scl.X/Y/Z (a Texture Locator's Size, at least 0.001) or shearXY/XZ/YZ (the lean: XY is how far the item's Y axis leans toward X per unit of Y; 0 is none).
  - `value` (any, required): The new value; "?" reads it.
  - `mode` (integer): Not supported yet (the map's mode); leave it out.
  - `item` (integer): Item id; default the active item.
  - `filter` (string): Not supported yet (the map's filter); leave it out.
  - `replace` (string): Not supported yet (the map's replace); leave it out.
- **`transform.reset`** — Reset part of every selected item's transform to identity (position 0, rotation 0, scale 100%, shear 0). Children follow; geometry is untouched; locked items are skipped. One undo step, none when nothing changes.
  - `type` (string): translation, rotation, scale, shear or all; default all.
- **`transform.freeze`** — Bake part of every selected mesh item's transform into its points, then set that part to identity, so nothing moves on screen. Children are compensated; mirrored scale reverses polygons; locked items and non-mesh items are skipped. One undo step, none when nothing changes.
  - `type` (string): translation, rotation, scale, shear or all; default all.
- **`item.setType`** — Change a light's type, keeping what both types share (Light Properties > Type), or a mesh item's type (Items list > Change Type).
  - `type` (string, required): Light type: Directional, Point, Spot, Area, Cylinder, Photometric, Mesh, Dome or Portal. On a mesh item: staticMesh (triangles that can be placed but not edited) or mesh (editable again).
  - `mask` (string): Not supported yet (the map's mask); leave it out.
  - `item` (integer): Item id; default the active item.
- **`light.temperature`** — Set a light's colour from a colour temperature (Light Material > Set Temperature).
  - `kelvins` (number, required): Colour temperature, kelvins.
  - `gamma` (number): Not supported yet (the map's gamma); leave it out.
  - `item` (integer): Item id; default the active item.
- **`light.mesh`** — Set a Mesh Light's Prototype mesh (or none).
  - `light` (integer): The Mesh Light's item id; default the active item.
  - `mesh` (string, required): The mesh item id, or "none".
- **`texture.setIMap`** — Set an Image Map layer's Image: a scene image by name or file path, or none.
  - `image` (string, required): Scene image name or file path, or "none".
  - `name` (string): Not supported yet (the map's name); leave it out.
  - `layer` (integer, required): The Image Map layer's id.
- **`operandi.material.rename`** — Rename a material tag on polygons, masks, stored settings and its Material layer in one undo step.
  - `old` (string, required): The material's current name.
  - `new` (string, required): The new name.
- **`operandi.shader.addGroup`** — Add a Material Group masking a polygon tag to the Shader Tree.
  - `tag` (string, required): The polygon tag the group masks.
  - `type` (string): Material (default), Part or Selection Set.
  - `layer` (integer): The selected layer it is placed relative to.
- **`operandi.shader.create`** — Add a kit's material (a renderer-owned material) to the Shader Tree.
  - `type` (string, required): The kit material type, <kit id>.<name>.
  - `layer` (integer): The selected layer it is placed relative to.
- **`texture.delete`** — Delete a texture layer (Shader Tree or environment) and its unshared Texture Locator.
  - `item` (integer, required): The texture layer's id.
- **`texture.setLocator`** — Set a texture layer's Texture Locator item (or none).
  - `locator` (string, required): Locator item id, or "none".
  - `layer` (integer, required): The texture layer's id.
- **`texture.setVMap`** — Set a Vertex Map texture layer's map by name (or none).
  - `name` (string, required): Vertex map name, or "none".
  - `layer` (integer, required): The Vertex Map layer's id.
- **`mask.setPTag`** — Set a Group's Polygon Tag: a tag name, "(all)" or "(none)".
  - `name` (string, required): Tag name, (all) or (none).
  - `layer` (integer, required): The Group layer's id.
- **`mask.setPTagType`** — Set a Group's Polygon Tag Type (Material, Part or Selection Set); the tag goes back to (none).
  - `name` (string, required): Tag type.
  - `layer` (integer, required): The Group layer's id.
- **`item.channel`** — Set one channel of an item (default the active item) or of a shader layer; value "?" answers the current value. Channel names are Operandi's own for now (docs/COMMAND_REGISTRY.md lists them).
  - `name` (string, required): Channel name, e.g. intensity, color (color.r for one part), opacity.
  - `value` (any, required): The value: number, true/false, text, r,g,b, an item id or none; "?" reads it. Percents 0–1, distances metres, angles radians.
  - `mode` (integer): Not supported yet (the map's mode); leave it out.
  - `item` (item reference): Item id (default the active item) or mesh operation op:<item>:<op>.
  - `layer` (integer): A shader-tree layer id instead of an item (Operandi's own argument).
  - `scene` (boolean): true: the scene's own time channels fps, start, end, time (seconds) instead of an item (Operandi's own argument).
- **`environment.light`** — Set Physical Sun: the directional light whose direction places the sun of a Physically-based Daylight environment (environments-2026-11-09 §3). One undo step.
  - `envMaterial` (integer): The Environment Material's layer id; default the active environment's.
  - `sunLight` (any, required): A directional light's item id, or none.
- **`smoothing.set`** — Set the smooth-shading rule (one for every mesh: the default material's smoothing). Fields not given keep their value. Viewport, exports and renders all use it.
  - `amount` (number): How far corners bend toward the averaged normal: 0 flat, 1 fully smooth (the default); -1..2 allowed.
  - `angle` (number): Smoothing angle, radians: neighbouring polygons within this angle blend (default 40° = 0.698).
  - `crease_by_angle` (boolean): Off blends every connected polygon (creases only from groups); default true.
  - `groups` (string): Smoothing groups: "off", "crease" (default) or "force".
- **`operandi.shader.tree`** — Read the Shader Tree as JSON: layers [{layer, parent, depth, name, type, enable, library, tag_type and tag (Material Groups), kit (a kit's material kind)}], top row first. The ids work with layer: arguments (operandi.shader.create, operandi.shader.addGroup, item.channel, mask.setPTag). No arguments.
- **`Center`** — Center selection mode. No arguments.
- **`Pivot`** — Pivot selection mode. No arguments.
- **`operandi.center.toBounds`** — Move centers to a point on each mesh's world bounding box.
  - `side` (string): center (default), top, bottom, left, right, front, or back
- **`operandi.pivot.toBounds`** — Move pivots to a point on each mesh's world bounding box.
  - `side` (string): center (default), top, bottom, left, right, front, or back
- **`operandi.center.toPivot`** — Move the center onto the pivot. No arguments.
- **`operandi.transform.setPosition`** — Set the selected item, center or pivot position.
  - `mode` (string): local (default) or world
  - `x` (number): X value (default 0)
  - `y` (number): Y value (default 0)
  - `z` (number): Z value (default 0)
- **`operandi.transform.setRotation`** — Set the selected item, center or pivot rotation (radians).
  - `mode` (string): local (default) or world
  - `x` (number): X value (default 0)
  - `y` (number): Y value (default 0)
  - `z` (number): Z value (default 0)
- **`operandi.transform.addEntry`** — Add a transform entry of kind position, rotation or scale at row (0 = top, default), starting at no move, no turn or 100%. One undo step.
  - `kind` (string, required): position, rotation or scale.
  - `row` (integer): Where it goes, counted from the top; default 0.
  - `name` (string): The entry's name; default `<Kind> (<item>)`.
  - `item` (integer): Item id; default the active item.
- **`operandi.transform.deleteEntry`** — Delete an added transform entry. The item's own Position, Rotation and Scale can't be deleted. One undo step.
  - `entry` (integer, required): The entry's id, as `operandi.transform.addEntry` made it. Rows can move; the id stays.
  - `item` (integer): Item id; default the active item.
- **`operandi.transform.moveEntry`** — Move the row at from to row to (0 = top). Nothing compensates: the item's placement changes with the order. One undo step.
  - `from` (integer, required): The row to move, counted from the top.
  - `to` (integer, required): Where it goes.
  - `item` (integer): Item id; default the active item.
- **`operandi.transform.resetEntry`** — Reset an added transform entry to its default value. The item's own entries reset with transform.reset. One undo step.
  - `entry` (integer, required): The entry's id, as `operandi.transform.addEntry` made it. Rows can move; the id stays.
  - `item` (integer): Item id; default the active item.
- **`operandi.transform.renameEntry`** — Rename an added transform entry. One undo step.
  - `entry` (integer, required): The entry's id, as `operandi.transform.addEntry` made it. Rows can move; the id stays.
  - `name` (string, required): The new name.
  - `item` (integer): Item id; default the active item.
- **`operandi.transform.setEntry`** — Set an added entry's value as [x, y, z]: metres for position, radians for rotation, factors for scale. One undo step.
  - `entry` (integer, required): The entry's id, as `operandi.transform.addEntry` made it. Rows can move; the id stays.
  - `value` (array, required): [x, y, z].
  - `item` (integer): Item id; default the active item.
- **`operandi.workPlane.matchPosition`** — Move to the Work Plane origin. No arguments.
- **`operandi.workPlane.matchRotation`** — Turn to the Work Plane axes. No arguments.
- **`operandi.workPlane.matchItemPosition`** — Move the selected items to the Work Plane origin. No arguments.
- **`operandi.workPlane.matchItemRotation`** — Turn the selected items to the Work Plane axes. No arguments.
- **`operandi.workPlane.matchCenterPosition`** — Move the selected items' centers to the Work Plane origin. No arguments.
- **`operandi.workPlane.matchCenterRotation`** — Turn the selected items' centers to the Work Plane axes. No arguments.
- **`operandi.workPlane.matchPivotPosition`** — Move the selected items' pivots to the Work Plane origin. No arguments.
- **`operandi.workPlane.matchPivotRotation`** — Turn the selected items' pivots to the Work Plane axes. No arguments.
- **`operandi.nodeMaterial.import`** — Import a node graph file (JSON) as Node Material layers, placed as Add Layer places one; all or nothing per material. One undo step.
  - `filename` (string, required): The node graph file.
  - `layer` (integer): A shader-tree layer the new layers go next to; default as Add Layer with nothing selected.
- **`operandi.nodeMaterial.setDefault`** — Set a node graph's shared exposed default (layers without their own value follow), one undo step; value "?" answers the current default.
  - `graph` (integer, required): The graph's id (shader_tree_get lists node graphs).
  - `input` (string, required): The exposed input's name, e.g. Tint.
  - `value` (any, required): A number, r,g,b text or [r, g, b] (0..1 components); "?" reads it.
- **`operandi.nodes.add`** — Add a free MaterialX node (noise3d, multiply... with its output type) to a Material Group's node view.
  - `group` (integer, required): The Material Group's layer id.
  - `node` (string, required): The MaterialX category, e.g. noise3d.
  - `type` (string): Its output type, e.g. color3 (the default) or float.
  - `x` (number): Canvas x.
  - `y` (number): Canvas y.
- **`operandi.nodes.addToPage`** — Put boxes taken off a Material Group's board back on its page.
  - `group` (integer, required): The Material Group's layer id.
  - `node` (string, required): Box names or node graph keys (free:Noise), comma-separated.
- **`operandi.nodes.connect`** — Wire a free node into <node>.<input> or layer:<id>.<channel>; the input's own value is kept but stops applying.
  - `group` (integer, required): The Material Group's layer id.
  - `from` (string, required): The free node.
  - `output` (string): Its output (out).
  - `to` (string, required): <node>.<input> or layer:<id>.<channel>, e.g. layer:4.diffuse_color.
- **`operandi.nodes.delete`** — Delete free nodes or layer boxes (layer:<id>) from a Material Group's node view; mixing nodes are refused.
  - `group` (integer, required): The Material Group's layer id.
  - `node` (string, required): Box names, comma-separated.
- **`operandi.nodes.disconnect`** — Remove the wire into <node>.<input> or layer:<id>.<channel>.
  - `group` (integer, required): The Material Group's layer id.
  - `to` (string, required): <node>.<input> or layer:<id>.<channel>.
- **`operandi.nodes.hide`** — Hide boxes in a Material Group's node view; renders don't change.
  - `group` (integer, required): The Material Group's layer id.
  - `node` (string, required): Box names, comma-separated.
- **`operandi.nodes.move`** — Place a box in a Material Group's node view.
  - `group` (integer, required): The Material Group's layer id.
  - `node` (string, required): The box.
  - `x` (number, required): Canvas x.
  - `y` (number, required): Canvas y.
- **`operandi.nodes.removeFromPage`** — Take boxes off a Material Group's board page; renders don't change.
  - `group` (integer, required): The Material Group's layer id.
  - `node` (string, required): Box names or node graph keys (free:Noise), comma-separated.
- **`operandi.nodes.setValue`** — Set a free node's input value (a number, or comma-separated numbers).
  - `group` (integer, required): The Material Group's layer id.
  - `node` (string, required): The free node.
  - `input` (string, required): Its input.
  - `value` (any, required): A number or comma-separated numbers.
- **`operandi.nodes.show`** — Show hidden boxes in a Material Group's node view.
  - `group` (integer, required): The Material Group's layer id.
  - `node` (string, required): Box names, comma-separated.
- **`operandi.nodes.showAll`** — Show every hidden box in a Material Group's node view.
  - `group` (integer, required): The Material Group's layer id.
- **`operandi.kit.driverStack`** — Replace the ordered driver setup on an item in one undo step. Driver output channels belong to the item.
  - `item` (integer, required): The destination item id.
  - `stack` (array, required): Ordered driver records with kind, version, settings, inputs and outputs.
- **`operandi.kit.driverWire`** — Connect two typed Schematic ports in one undo step. Rejects cycles and links from a shadowed output.
  - `source` (integer, required): Source item id.
  - `sourceSlot` (integer, required): Source driver position in its stack.
  - `output` (integer, required): Source output port.
  - `target` (integer, required): Target item id.
  - `targetSlot` (integer, required): Target driver position in its stack.
  - `input` (integer, required): Target input port.
- **`operandi.kit.check`** — Port report of a reference-style kit (folder or .zip with an index.cfg), read without running anything: parts with status works/partly/not yet/never, count, files and step, and the commands it uses, known and unknown. Text by default; format json for {kit, name, version, platform_ok, parts, notes, commands}.
  - `path` (string, required): The kit folder or .zip.
  - `format` (string): "text" (default) or "json".
- **`operandi.kit.panelGet`** — Read a kit panel's values (docs/KITS.md, [[panel]]): with key, that value as JSON; without, every value and the status.
  - `panel` (string, required): The panel, <kit id>.<panel id>.
  - `key` (string): One value's key, or status.
- **`operandi.statistics.count`** — Count a Statistics panel row (e.g. polygons.vertices:3) on the active meshes: "n (m selected)".
  - `row` (string, required): A Statistics row, e.g. polygons.vertices:3, edges.border:flat, polygons.part:Wheel.
- **`operandi.statistics.select`** — Add (default), remove or select only a Statistics panel row's elements, one undo step.
  - `row` (string, required): A Statistics row, e.g. polygons.vertices:3, edges.border:flat, polygons.part:Wheel.
  - `action` (string): "add" (default), "remove" or "only".
- **`operandi.statistics.hide`** — Hide (default) or unhide a Statistics panel row's elements, one undo step.
  - `row` (string, required): A Statistics row, e.g. polygons.vertices:3, edges.border:flat, polygons.part:Wheel.
  - `action` (string): "hide" (default) or "unhide".
- **`operandi.statistics.rename`** — Rename a named Statistics panel row everywhere, one undo step.
  - `row` (string, required): A Statistics row, e.g. polygons.vertices:3, edges.border:flat, polygons.part:Wheel.
  - `name` (string, required): The new name.
- **`operandi.statistics.delete`** — Delete a named Statistics panel row's tag, set or map (elements stay), one undo step.
  - `row` (string, required): A Statistics row, e.g. polygons.vertices:3, edges.border:flat, polygons.part:Wheel.
- **`operandi.statistics.move`** — Move a vertex map row to place index: (0 = first) among its kind's maps, one undo step.
  - `row` (string, required): A Statistics row, e.g. polygons.vertices:3, edges.border:flat, polygons.part:Wheel.
  - `index` (integer, required): The vertex map's new place among its kind's maps, 0 = first.
- **`operandi.statistics.paste`** — Paste row from: onto row: (sets add members, maps overwrite values), one undo step.
  - `row` (string, required): A Statistics row, e.g. polygons.vertices:3, edges.border:flat, polygons.part:Wheel.
  - `from` (string, required): The copied row.
- **`operandi.statistics.clear`** — Clear a vertex map's values to zero (the map stays), one undo step.
  - `row` (string, required): A Statistics row, e.g. polygons.vertices:3, edges.border:flat, polygons.part:Wheel.
- **`select.editSet`** — Store the current selection as a named selection set.
  - `name` (string, required): Set name.
- **`select.useSet`** — Select a named selection set.
  - `name` (string, required): Set name.
  - `mode` (string): "replace" (default), "add" or "remove".
- **`select.deleteSet`** — Delete a selection set.
  - `name` (string): Set name; omit to delete every set of the current mode.
  - `all` (boolean): true deletes every set of the current mode.
- **`selset.ungroup`** — Delete a selection-set group (the sets stay).
  - `name` (string, required): Group name.
- **`select.convertGroup`** — Group selection sets.
  - `name` (string, required): Group name.
  - `sets` (array of strings): Set names; default every set of the current mode.
- **`vertMap.new`** — Add a weight map to the active meshes and select it (the one the Vertex Map Tools and the Vertex Map falloff use), or with type uv a UV map to the active mesh that becomes its selected UV map; one undo step.
  - `name` (string, required): The new map's name.
  - `type` (string): "weight" (the default) or "uv" (also "txuv").
  - `init` (boolean): Fill every point with value (0 when value is left out); false leaves the map empty. Default: filled only when value is given.
  - `color` (string): Accepted and ignored.
  - `value` (number): The weight every point gets, e.g. 0.5.
- **`select.vertexMap`** — Select the weight map the Vertex Map Tools and the Vertex Map falloff use (one at a time).
  - `name` (string): The map's name; left out selects none.
  - `type` (string): "weight" (default) or "wght".
  - `mode` (string): "set" (default) or "add" select it; "remove" selects none.
- **`scene.saveAs`** — Export the scene to an interchange file, as File > Export does (Mesh Stack results, hidden items as hidden). The document keeps its own file name and unsaved state, and nothing is added to the history. Here it only exports: it needs filename plus a format (format:, or a file extension that names one); to save the .opscene use scene_save.
  - `filename` (string, required): The file to write.
  - `format` (string): obj, stl, stlAscii, gltf, glb, geo, svg, lxo, ply, plyAscii, abc, usd, usda, usdc, usdz, fbx, 3mf, step, iges, lwo or lws; default from the file's extension (.stl and .ply mean binary, .stp and .igs are STEP and IGES). USD needs the running app's exporter (operandi-mcp --attach).
  - `export` (boolean): Accepted; here scene.saveAs always exports.
  - `animation` (string): USD: on (default; time samples once a frame over the scene range), off, or current (the current frame only).
- **`operandi.mdd.attach`** — Attach standard MDD in pivot-relative or absolute LWO coordinates, or explicitly attach a Layout MDDE world cache. The cache rest points must match the editable mesh in order.
  - `filename` (string): The existing MDD cache. Omit in the app to choose a file.
  - `item` (integer): The mesh item. Defaults to the active item.
  - `offset` (number): Delay playback by this many seconds. Defaults to zero.
  - `space` (string): local (default), layout-object for absolute LWO coordinates, or layout-world for the Layout 2025.0.5 MD Multi-Baker Y-up MDDE variant.
  - `pivot` ([x, y, z]): Source LWO layer pivot in XYZ file metres for layout-object or layout-world. Defaults to zero.
- **`operandi.mdd.relink`** — Relink the first Mesh Stack row to a byte-identical MDD cache. Use replace:true to bind a different cache that matches the original rest points in order.
  - `filename` (string): The existing MDD cache. Omit in the app to choose a file.
  - `item` (integer): The mesh item. Defaults to the active item.
  - `replace` (boolean): Allow a new cache revision. Defaults to false.
- **`operandi.mdd.export`** — Bake the specified mesh at each scene frame. The destination must be a new MDD filename.
  - `filename` (string): The new MDD cache. Omit in the app to choose a file.
  - `item` (integer): The mesh item. Defaults to the active item.
  - `first` (signed integer): First frame, inclusive. Defaults to the frame containing the scene start.
  - `last` (signed integer): Last frame, inclusive. Defaults to the frame containing the scene end.
  - `space` (string): local (default) or layout-object for absolute LWO coordinates.
  - `pivot` ([x, y, z]): Source LWO layer pivot in XYZ file metres for layout-object. Defaults to zero.
- **`operandi.scene.import`** — Add the meshes of an interchange file (OBJ, STL, glTF/GLB, GEO, PLY, FBX, Alembic, 3MF, USD ...) to the open scene as one undo step "Import <file>", with the same reader as File > Import. The added items keep the file's hierarchy and become the item selection. A missing, unreadable or unsupported file is an error and nothing changes; .opscene files open with scene.open and .lxo needs File > Open.
  - `filename` (string, required): The file to import.
- **`reference.add`** — Add a Reference item linking a file (USD, an Operandi scene, or any file Import reads): its items show and render under it, read-only, and the scene saves only the path. It goes at the top of the scene, or under parent; the new item becomes the selection. One undo step.
  - `filename` (string, required): The file to link.
  - `parent` (integer): The item to put it under; omit for the top of the scene.
- **`reference.makeLocal`** — Make Local: a Reference item's linked items become ordinary items under it (item, else the selected Reference item); it stays as a Group Locator. One undo step.
  - `item` (integer): The Reference item; omit for the selected one.
- **`reference.reload`** — Read linked files again to show changes made on disk: one Reference item's (item), one file (filename), else the selected Reference items', else every one's. Not an undo step; scene_info's references say which files changed on disk.
  - `item` (integer): A Reference item whose file to read again.
  - `filename` (string): A linked file to read again.
- **`layer.mergeMeshes`** — Merge the selected meshes (two or more; select.item mode:add picks more) into one, as Merge Meshes does; one undo step. No arguments.
- **`hide.sel`** — Hide the selected elements of the active mesh (everything when nothing is selected), one undo step; hidden polygons drop out of the UV tools. No arguments.
- **`hide.unsel`** — Hide the elements of the active mesh that aren't selected, one undo step. No arguments.
- **`hide.invert`** — Swap which elements of the active mesh are hidden, one undo step. No arguments.
- **`unhide`** — Show every hidden element of the selected meshes (every mesh when none is selected), one undo step. No arguments.
- **`operandi.falloff.setCurve`** — Choose Shape Curve and replace its keys in one undo step.
  - `keys` (array, required): Ordered [position, weight] pairs from position 0 to 1.
  - `layer` (integer): Layer index. 0 is the first layer and the default.
  - `falloff` (integer): Mesh Stack falloff item ID. Omit for a tool falloff.
- **`operandi.falloff.getCurve`** — Read the Curve's keys as ordered [position, weight] pairs.
  - `layer` (integer): Layer index. 0 is the first layer and the default.
  - `falloff` (integer): Mesh Stack falloff item ID. Omit for a tool falloff.
- **`operandi.render.addPerLightOutputs`** — Add one Light Path Expressions Render Output per renderable light, skipping lights that already have one. No arguments.
- **`operandi.render.renderer`** — Set the scene's renderer to name (cycles, or a kit renderer's full id <kit>.<name>); name ? reads it.
  - `name` (string, required): The renderer id, or ? to read it.
- **`operandi.render.renderers`** — List the renderers as JSON: id, label, kit, available, missing, outputs. No arguments.
- **`operandi.render.rendererSetting`** — Set one of the scene's kit renderer's own settings: key is the setting's key, value its new value (true/false, a number or text, as the setting takes). Without value, list the settings as JSON or read key's value.
  - `key` (string): The setting's key (from the list).
  - `value` (string): The new value; leave out to read.
- **`operandi.render.snapshot`** — Write the render snapshot (scene.json, scene.bin, materials/) for the current frame or frame into the folder path, without rendering. Needs a render camera.
  - `path` (string, required): The folder to write (made if needed).
  - `frame` (number): The frame (default the current one).
- **`operandi.passGroup.create`** — Create a render pass group, one undo step; it becomes the group the pass table shows.
  - `name` (string): Its name (default Passes).
  - `channels` (string): item:name, layer:id:name or scene:name, comma separated (default the channel selection).
  - `items` (string): Item ids or names for the group's Items (default none).
- **`operandi.passGroup.delete`** — Delete a pass group, one undo step; the scene gets the base values back.
  - `group` (string): Group id or name (default the current group).
- **`operandi.passGroup.rename`** — Rename a pass group, one undo step.
  - `group` (string): Group id or name (default the current group).
  - `name` (string, required): New name.
- **`operandi.passGroup.current`** — Pick the group the pass table shows; view state, not an undo step.
  - `group` (string): Group id or name, or none.
- **`operandi.passGroup.addChannels`** — Add channels to a pass group, one undo step; ones already in it stay.
  - `group` (string): Group id or name (default the current group).
  - `channels` (string): item:name, layer:id:name or scene:name (default the channel selection).
- **`operandi.passGroup.removeChannels`** — Remove channels from a pass group (all:true empties it), one undo step; their overrides are dropped and the base comes back.
  - `group` (string): Group id or name (default the current group).
  - `channels` (string): The channels (default the channel selection).
  - `all` (boolean): Remove every channel.
- **`operandi.passGroup.addItems`** — Add items to a pass group's item list, one undo step; ones already in it stay. channels: names channels of each item to add as well.
  - `group` (string): Group id or name (default the current group).
  - `items` (string): Item ids or names, comma separated (default the selected items).
  - `channels` (string): Channel names to add for each item too, e.g. visible,pos.X (default none).
- **`operandi.passGroup.removeItems`** — Remove items from a pass group's item list (all:true empties it), one undo step. channels:true also removes the group's channels of those items, as removeChannels does.
  - `group` (string): Group id or name (default the current group).
  - `items` (string): Item ids or names (default the selected items).
  - `channels` (boolean): Also remove the group's channels of these items.
  - `all` (boolean): Remove every item.
- **`operandi.pass.create`** — Create a pass that stores nothing yet (it shows the base), one undo step.
  - `group` (string): Group id or name (default the current group).
  - `name` (string): Its name (default Pass).
  - `activate` (boolean): Activate it too.
- **`operandi.pass.duplicate`** — Duplicate a pass after itself, one undo step.
  - `pass` (string, required): Pass id, or name with group.
  - `group` (string): Group for a pass name.
- **`operandi.pass.delete`** — Delete a pass, one undo step.
  - `pass` (string, required): Pass id, or name with group.
  - `group` (string): Group for a pass name.
- **`operandi.pass.rename`** — Rename a pass, one undo step; names are unique in their group.
  - `pass` (string, required): Pass id, or name with group.
  - `group` (string): Group for a pass name.
  - `name` (string, required): New name.
- **`operandi.pass.uniqueNames`** — Rename passes that share a name, one undo step.
  - `group` (string): Group id or name (default the current group).
- **`operandi.pass.move`** — Move a pass to to: (0 is first) or by: places, one undo step.
  - `pass` (string, required): Pass id, or name with group.
  - `group` (string): Group for a pass name.
  - `to` (integer): New place, 0 = first.
  - `by` (integer): Places to move, negative = earlier.
- **`operandi.pass.sort`** — Sort the passes A to Z, one undo step.
  - `group` (string): Group id or name (default the current group).
- **`operandi.pass.activate`** — Activate a pass: its values go into the scene and edits to the group's channels go into it; one undo step.
  - `pass` (string): Pass id, name with group, or none.
  - `group` (string): Group (for a name, or none).
- **`operandi.pass.setRender`** — Set whether batch renders include a pass (no value toggles), one undo step.
  - `pass` (string, required): Pass id, or name with group.
  - `group` (string): Group for a pass name.
  - `value` (boolean): On or off.
- **`operandi.pass.setValue`** — Set what a pass stores for one of its group's channels, one undo step; an active pass's value reaches the scene, an inactive one's is only stored.
  - `pass` (string, required): Pass id, or name with group.
  - `group` (string): Group for a pass name.
  - `channel` (string, required): item:name, layer:id:name or scene:name.
  - `value` (string, required): The value, as item.channel takes it.
- **`operandi.pass.clearValue`** — Drop what a pass stores for a channel, one undo step.
  - `pass` (string, required): Pass id, or name with group.
  - `group` (string): Group for a pass name.
  - `channel` (string, required): item:name, layer:id:name or scene:name.
- **`operandi.pass.render`** — Render passes one after another with Cycles, each to <name>_<pass>.<format>; the passes active before come back at the end. The app runs it; cancel:true stops after the current picture.
  - `group` (string): Group id or name (default the current group).
  - `passes` (string): Pass ids or names (default every pass whose Render is on).
  - `all` (boolean): Every pass of the group.
  - `combinations` (boolean): Render the ticked combinations instead.
  - `folder` (string): Folder (default the project's renders folder).
  - `name` (string): File name before the pass (default Render).
  - `format` (string): png or exr (default png).
  - `samples` (integer): Samples per pixel.
  - `width` (integer): Picture width (with height).
  - `height` (integer): Picture height (with width).
  - `camera` (integer): Camera item id.
  - `frames` (boolean): Render every pass over the current frame range, <name>_<pass>_<frame>.<format> (default false: one picture at the current time).
  - `start` (number): First frame (renders frames; default the current range's).
  - `end` (number): Last frame (renders frames; default the current range's).
  - `cancel` (boolean): Stop the running batch.
- **`operandi.passCombo.categories`** — Set the combination categories, in order, one undo step.
  - `groups` (string): Group ids or names, comma separated, or all.
- **`operandi.passCombo.add`** — Add one combination to the list, one undo step; one already in it isn't added twice.
  - `passes` (string, required): Pass ids or names, comma separated, one per group.
- **`operandi.passCombo.addCross`** — Add the cross product of the category groups' passes to the list, one undo step. No arguments.
- **`operandi.passCombo.remove`** — Remove combinations, one undo step.
  - `index` (integer): Its place in the list, from 0.
  - `all` (boolean): Remove every combination.
- **`operandi.passCombo.setRender`** — Set whether a batch render includes a combination (no value toggles; all:true sets every one), one undo step.
  - `index` (integer): Its place in the list, from 0.
  - `all` (boolean): Every combination.
  - `value` (boolean): On or off.
- **`operandi.passCombo.toGroup`** — Make one pass per ticked combination in a pass group (made when missing, kept out of the categories); each holds what its chosen passes hold, else the base. Passes of the same name are replaced. One undo step.
  - `name` (string): The group (default Combinations).
  - `all` (boolean): Every combination, ticked or not.
- **`operandi.pass.record`** — Start or stop recording channels into a pass group: while on, every item or layer channel an undo step changes becomes a member (with a pass active, its old value stays the base and the new one goes into the pass). Session state, not saved, not an undo step.
  - `group` (string): Group id or name (default the current group).
  - `enable` (boolean): On or off (default toggles).
- **`operandi.pass.fromItems`** — Make one pass per item, named after it, in which that item shows and the other given items are hidden; existing passes of the group hide them too, and a pass with an item's name is reused. One undo step.
  - `group` (string): Group name or id (default the current group; a new name makes one).
  - `items` (string): Item ids, comma separated (default the selected items).
  - `shown` (string): The pass's own item: default or on.
  - `hidden` (string): The other items: allOff (with children) or off.
- **`operandi.pass.snapshot`** — Make a pass holding the current values of the selected channels and the selected items' transforms (or channels:), in a group (default Snapshots, made when missing). One undo step.
  - `group` (string): Group name (default Snapshots).
  - `name` (string): Pass name (default Snapshot).
  - `channels` (string): The channels (default the channel and item selection).
- **`operandi.passGroup.exportCsv`** — Write the group's stored values as CSV; an empty cell means the pass inherits the base.
  - `group` (string): Group id or name (default the current group).
  - `path` (string, required): The .csv file.
- **`operandi.passGroup.importCsv`** — Read a CSV written by Export CSV (or a spreadsheet) back into the group, one undo step; dryRun:true only reports what would change, create:true makes missing passes.
  - `group` (string): Group id or name (default the current group).
  - `path` (string, required): The .csv file.
  - `create` (boolean): Make passes the file names but the group lacks.
  - `dryRun` (boolean): Only report the changes.
<!-- /command-args -->

### Commands made headless on 2026-11-11 (branch mcp-gaps)

- `poly.freeze`: bare uses the last successful Freeze's options (core
  `Editor::freeze_preset`), never the dialog.
- `scale.absolute`: values not given take the window's defaults (the
  window's own fields stay the app's); `mode:grab` is answered as a query
  (`{"value": "Grab Size: x × y × z m"}`) and changes nothing.
- `vertMap.new`, `select.vertexMap`.
- `operandi.nodeMaterial.import`; `operandi.nodeMaterial.setDefault`, with
  `value:"?"` answered like `item.channel`.
- `scene.saveAs` with a filename plus a format (`format:`, or an
  extension that names one) writes obj/stl/gltf/glb/geo/svg/lxo/ply/abc
  and USD files as File > Export does, from the scene as Mesh Stacks evaluate
  it. It never changes the document's path or saved state and adds no
  history step. Without a filename, or for a plain `.opscene`, it refuses
  (use `scene_save`). USD needs the exporter the app registers: it works
  through `--attach`; the headless sidecar says so instead.
- `tool_run` takes `falloffs`: a Vertex Map (mode, index, mix) and Invert
  stack the tool runs under for that call only (the falloff from before
  comes back afterwards). The Add Falloff menu's `falloff.vertexMap` and
  `falloff.invert` are tool-starting entries in the registry, so they stay
  out of `command_run`.
- Not headless: `sculpt.liveWeightEdit`. Its setting belongs to the app's
  sculpt session (it only changes what a brush stroke updates), so a
  command run on the editor has nothing to change.

### Bridge tools waiting for registry commands

These bridge tools still do their own work because the command registry
has no command for it yet (plan L6 / UIC-160: the bridge should run
registry commands). They move onto the registry when these are added:

- `scene_import`: `scene.importReference` (filename, meshes, shaders,
  lights, environments, cameras) is in the name map
  (`specifications/command-names/MODO-NAMES-SUBSET.txt`) but not in the
  registry. Until then it reads the file with File > Import's reader and adds
  it through the Assembly preset load.
- `view_set viewport`: no registry command makes a viewport the active one.
  (`view_set shading` already runs the registry's `view3d.shadingStyle`.)
- `panel_show`: no registry command shows a panel or brings its tab to the
  front. The Window menu has no panel entries; the tab strip and its "+" menu
  change the panel groups directly.

### Atomic calls

Each call runs on a clone of the editor and is published only if every
command in it succeeds. A failed `tool_run` never leaves a tool armed, and a
failed `select` never leaves a half-made selection. Failures come back as
tool results with `isError: true` and the editor's own message (for example
"Extend supports open boundary edges"), not as protocol errors, so the agent
can read and react to them.

## What the first slice covers

Tested end to end through the message layer (`crates/operandi-mcp/tests`):
handshake and errors; cube → select → extrude → bevel with exact counts;
undo/redo restoring identical meshes; failed calls leaving state unchanged;
grow, convert, triple, rename, item transform, world-space readback; save and
reload.

Smoke-run on a cube (not yet in tests): sphere, cylinder, Transform, Move,
Rotate, Scale, Smooth Shift, Thicken, edge extrude/slide/crease/bevel/chamfer,
vertex bevel/extrude/merge/slide. Extend, Edge Relax and Tear correctly refuse
a closed cube; they need suitable fixtures.

Not exposed yet: Pen, Ellipsoid and Cone sessions (their one-shot
`primitive_add` is), Bridge, Spike, Polygon
Reduction, Chamfer Edit, Poly Haul, Sketch Extrude, Linear and Radial
falloffs (Vertex Map and Invert are `tool_run falloffs`), action center,
work plane, bevel presets, LXO import (`scene_import` refuses `.lxo`:
its import asks which groups to bring in), and multi-step interactive staging
(`Apply`/`Continue` within one tool session). Each is a few lines in
`bridge.rs` when a recipe needs it.

## Next

1. ~~**Attach to the running app.**~~ Done: see "Inside the running app".
2. **Interactive staging.** `tool_activate` / `tool_set` / `tool_apply` /
   `tool_drop` / `tool_cancel` for recipes that test live-session history.
3. **Stable identities.** Expose the identity runtime (`FaceHandle` etc.) so
   recipes can name elements independently of index order after edits.
4. **Scene digests.** A canonical, rounded mesh dump and hash for cheap
   result comparison on the research side.
