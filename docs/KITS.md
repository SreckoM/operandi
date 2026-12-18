# Operandi kit developer guide

A kit is an optional add-on for Operandi: a folder with a `kit.toml`
manifest and the files it needs. People install it from an `.opkit`
package (double-click, a drop on the window, or System > Install Kit…,
which shows what it adds first) and turn it on themselves; the Kit
Manager (System > Kits…) lists, turns on and off and removes kits. This guide is for kit authors, including contributors
working from a fork with their own AI assistant: everything you need is
here and in `examples/kits/`.

The user guide's page for people installing kits is
[guide/src/scripting/kits.md](guide/src/scripting/kits.md).

## What a kit can do

| Kit API | A kit can | Page |
|---|---|---|
| 1 | add file types to **File > Import**, read by a helper program the kit ships | [Importers](guide/src/kits/importers.md) |
| 2 | add commands made of command lines Operandi already runs | [Kit commands](guide/src/kits/commands.md) |
| 2 | run a Python part: commands, timers, mesh operations, permissions (`[python]`, `[[python.command]]`) | [Kit API 2: a Python part](#kit-api-2-a-python-part) |
| 2 | add entries to a Kits menu, panels with values, buttons and pictures, and views (`[[menu]]`, `[[panel]]`, `[[view]]`) | [Kit menus and panels](guide/src/kits/ui.md), [Kit UI](#kit-ui-menu-and-panel-api-2) |
| 3 | add an outside renderer to the Render item's **Renderer** choice, run by a helper program that reads a render snapshot | [Renderers](guide/src/kits/renderers.md), [The render snapshot](guide/src/kits/ors.md) |
| 3 | add item kinds with their own values, edited in Properties and listed in the scene snapshot (`[[item]]`) | [Item kinds](guide/src/kits/items.md) |
| 3 | add materials to the Shader Tree that their renderer draws, with a stand-in look in Cycles (`[[material]]`) | [Kit materials](guide/src/kits/materials.md) |

The installed-kit loader supports API 1–3 contributions and API 4 worker packages. See [API 4 workers](guide/src/kits/api4-contract.md) for installation, trust, the runnable echo example, and the callback surfaces available in this build.
[Try a headless document edit](guide/src/kits/api4-contract.md#try-a-document-edit) to see how packages are saved.
[Run a channel driver](guide/src/kits/api4-contract.md#run-channel-drivers-in-the-schematic) to wire two typed outputs in the Schematic.
Run the first viewport proof from the [recorded viewport tool guide](guide/src/kits/api4-viewport.md).
The [Loom widget proof](guide/src/kits/ui.md#loom-widget-proof) exercises host-drawn API 4 input through the panel and view renderers.

A kit that needs something from a later Operandi release without a new
kit API (a command, a panel feature) says so with `min_operandi = "0.2.0"`
in `[kit]`; an older Operandi refuses it with "needs Operandi 0.2.0 or
newer", and the install dialog shows "Works with Operandi 0.2.0 or newer"
([kit.toml reference](guide/src/kits/manifest.md#which-operandi-min_operandi)).

## Kit reach

Every kind of thing Operandi has, and whether a kit can add one. When a
change adds a new kind of thing (a new list of tools, operations, file
types, nodes ...), add its row here and in
`crates/operandi-core/tests/kit_reach.rs`: that test fails when the two
disagree, when `kit.toml` gains a table that isn't a Yes row, or when a
row's code has moved. Everything a kit can't add, it can still *drive*
when it has a command: kit commands and Python run any command line.

| Kind of thing | Kits can add it | kit.toml | Code |
|---|---|---|---|
| File importers | Yes | `[[importer]]` | `kits/kit_import.rs` |
| Commands made of command lines | Yes | `[[command]]` | `kits/kit_commands.rs` |
| A Python part: commands and timers | Yes | `[python]` | `kits/kit_manifest.rs` |
| Mesh operations | Yes | `[[meshop]]` | `meshops/meshop_types.rs` |
| Entries in the Kits menu | Yes | `[[menu]]` | `kits/kit_manifest.rs` |
| Panels | Yes | `[[panel]]` | `kits/kit_manifest.rs` |
| Views | Yes | `[[view]]` | `kits/kit_manifest.rs` |
| Outside renderers | Yes | `[[renderer]]` | `kits/kit_render.rs` |
| Hydra render-delegate plug-ins | Yes | `[hydra]` | `kits/kit_hydra.rs` |
| Item kinds | Yes | `[[item]]` | `kits/kit_items.rs` |
| Shader Tree materials | Yes | `[[material]]` | `kits/kit_materials.rs` |
| Worker runtimes | Yes | `[runtime]` | `kits/kit_worker_package.rs` |
| Channel drivers and Schematic channel modifiers | Yes | `[[channel_driver]]` | `kits/kit_driver_package.rs` |
| API 4 worker callbacks | Planned | - | `kits/kit_contract.rs` |
| File exporters | Planned | - | `interchange/mod.rs` |
| Entries in Operandi's own menus, pies and toolbars | Planned | - | app `window_layout/form/command_form.rs` |
| Key bindings | Planned | - | app `window_layout/layout_keys.rs` |
| Preferences of its own | No | - | app `settings/prefs_commands.rs` |
| Interactive tools | No | - | `command_registry/tool_ids.rs` |
| Falloff kinds | No | - | `deformers/falloff.rs` |
| Other Shader Tree layer kinds | No | - | `materials/shader_tree/layers.rs` |
| Paint inks | No | - | `painting/paint_inks.rs` |
| Sculpt brushes | No | - | `sculpting/sculpt.rs` |

Paths are under `crates/operandi-core/src/` unless they say app
(`crates/operandi-app/src/`).

## The guide

The pages live in the User Guide, so they are published with it at
operandi3d.org/guide/ under **Scripting and the test bridge > Making
kits** ([guide/src/kits/](guide/src/kits/README.md)). The web pages call
Modo "the reference app", as the whole User Guide does.

1. **[Getting started](guide/src/kits/getting-started.md)**: build a kit end to
   end, an importer and a command, in about half an hour.
2. **[kit.toml reference](guide/src/kits/manifest.md)**: every table and field,
   which API brought it, and the checks.
3. **[Importers and helper protocol 1](guide/src/kits/importers.md)**: how
   Operandi runs a helper, output formats, writing and testing helpers.
4. **[Kit commands](guide/src/kits/commands.md)**: arguments, undo, queries, names,
   and the `operandi.kit.*` commands that manage kits.
5. **[Kit menus and panels](guide/src/kits/ui.md)**: `[[menu]]`, `[[panel]]`,
   and reading and setting panel values.
6. **[Packaging, licences and shipping](guide/src/kits/packaging.md)**: the `.opkit` package and the install dialog,
   signing, licences, a checklist before you publish.
7. **[Troubleshooting](guide/src/kits/troubleshooting.md)**: every error message,
   what causes it, how to fix it.
8. **[Porting a Modo kit](guide/src/kits/porting.md)**: `operandi.kit.check` and
   its port report, what works today, porting by hand.
8. **[Renderers and helper protocol 2](guide/src/kits/renderers.md)**: the
   `[[renderer]]` table, protocol 2, cancel, outputs and cheap textures.
9. **[The render snapshot (ORS)](guide/src/kits/ors.md)**: the published
   scene format a renderer reads.

## Examples

| Folder | Shows |
|---|---|
| [`examples/kits/tri_import`](../examples/kits/tri_import) | The tutorial's kit: a Python helper importer plus a command (API 2). |
| [`examples/kits/off_import`](../examples/kits/off_import) | An importer with a compiled Rust helper and a `build-kit.sh` (API 1). |
| [`examples/kits/command_macro`](../examples/kits/command_macro) | Commands only, no helper (API 2). |
| [`examples/kits/snapshot_preview`](../examples/kits/snapshot_preview) | A renderer: a Rust helper that reads the render snapshot and writes EXR (API 3). |
| [`kits/hydra`](../kits/hydra) | The bundled Hydra renderer (Storm): a C++ helper on OpenUSD, Apache-2.0, built by `scripts/build-hydra-helper.sh` (API 3). |
| [`fixtures/kits/reference_demo`](../fixtures/kits/reference_demo) | A hand-written Modo-style kit for `operandi.kit.check`. |

## Kit API compatibility checks

`kit_compatibility.rs` installs the checked-in API 1–3 examples, discovers
bundled Hydra and runs the command macro. For a release check, build the
unchanged OFF and Snapshot Preview helpers with the `build-kit.sh` in each
example.
Run `OPERANDI_REQUIRE_KIT_EXAMPLE_HELPERS=1 scripts/test-all.sh kit_compatibility`
after building them.

The test runs helper protocol 1 against the OFF cube, checks that import preserves
selection, and checks the protocol 2 renderer's EXR outputs from an ORS v1
snapshot. The bundled Hydra manifest and registration are checked even on a
build without the optional Hydra helper.

Run `scripts/check-kit-api-native.sh` on each SDK target with a supported
shell, or use the MSVC commands in the [contract guide](guide/src/kits/api4-contract.md#use-the-native-bootstrap).
The native fixture is built from its frozen header and opened by a host
compiled against the current SDK. Existing tests also cover the embedded
Python kit runtime, declarative views, Mesh Stack callbacks, saved kit
items and materials.

## Where the old sections went

Code comments and older notes point at sections of this file by name.
They now live here:

| Old section | Now |
|---|---|
| Start from the example | [Getting started](guide/src/kits/getting-started.md) |
| The kit folder, Packaging, Licences | [Packaging](guide/src/kits/packaging.md) |
| kit.toml | [kit.toml reference](guide/src/kits/manifest.md) |
| Helper protocol 1, Testing your kit | [Importers](guide/src/kits/importers.md) |
| Kit commands, Names, Commands | [Kit commands](guide/src/kits/commands.md) |
| Reference-style kits | [Porting](guide/src/kits/porting.md) |

## Where it lives in the code

| File | What |
|---|---|
| `crates/operandi-core/src/kits/kit_manifest.rs` | `kit.toml`, `KIT_API_VERSION`, the checks |
| `crates/operandi-core/src/kits/kit_folder.rs` | Finding kits, `kits.toml` (on, and seen), packages (`.opkit`), installing, removing |
| `crates/operandi-core/src/kits/kit_panel.rs` | Kit panels' values (`operandi.kit.panelGet`) |
| `crates/operandi-core/src/kits/kit_import.rs` | The importer table, helper protocol 1 |
| `crates/operandi-core/src/kits/kit_reference.rs` | Modo-style kits: index.cfg, imports, conditions, `PART_RULES`, the port report |
| `crates/operandi-core/src/kits/kit_commands.rs` | `[[command]]` tables, their checks, the kit command table (one per editor, `Editor::added_commands`), running them headless |
| `crates/operandi-core/src/commands/command_runtime.rs` | `Registry::register_kit` / `unregister_kit`, the API 2 name rule |
| `crates/operandi-core/src/interchange/mod.rs` | `import` hands kit file types to the table |
| `crates/operandi-core/src/kits/kit_render.rs` | The renderer table (built-ins and kits), helper protocol 2 |
| `crates/operandi-core/src/kits/render_snapshot.rs` | The ORS snapshot format: writer, reader, output names |
| `crates/operandi-core/src/kits/render_renderer.rs` | `operandi.render.renderer`, `renderers`, `snapshot` |
| `crates/operandi-cycles/src/snapshot.rs` | Building a snapshot from the Cycles hand-off's own data (KIT-2) |
| `crates/operandi-cycles/src/kit_renderer.rs`, `kit_outputs.rs` | Running a kit renderer, its pictures back into Render Outputs |
| `crates/operandi-app/src/kits/kit_commands.rs` | `operandi.kit.*`, loading kits at start-up |
| `crates/operandi-app/src/kits/kit_command_run.rs` | Kit commands in the app's registry, running their lines |
| `crates/operandi-app/src/kits/kit_manager.rs` | The install dialog, the Kit Manager, new kits |
| `crates/operandi-app/src/kits/kit_ui.rs` | The Kits menu, kit panels as palettes |
| `crates/operandi-app/src/kits/kit_view.rs` | Kit views (`[[view]]`) in view areas |
| `crates/operandi-python/` | Kits' Python parts, the `operandi` module |
| `crates/operandi-core/src/kits/kit_drawings.rs` | Kit items' ray marched drawings (`operandi.kit_draw`): display state, never saved |
| `crates/operandi-app/src/graphics/kit_raymarch_gpu.rs` | Drawing them in the 3D view (sphere tracing, half resolution while moving) |
| [operandi-kit-plasticity](https://github.com/operandi3d/operandi-kit-plasticity), [operandi-kit-octane](https://github.com/operandi3d/operandi-kit-octane) | Bridge kits with Python parts, panels and views (API 2), in their own repositories |
| `assets/macos/opkit-document-type.plist` | The `.opkit` file type on macOS |
| `scripts/package-kit.sh` | Packaging |

Tests: `crates/operandi-core/tests/kits.rs` (manifest, folder, importers),
`kit_commands.rs` (commands, and the tutorial kit end to end),
`kit_reference.rs` (Modo-style kits); in the app,
`kit_command_run_tests.rs` runs `command_macro` typed, from a script and
over the MCP bridge; `kit_packages.rs` (core) and `kit_manager_tests.rs`
(app) cover packages, the install dialog, the Kit Manager, menus and
panels. Renderer kits: `kit_renderers.rs` in core (manifest, table,
protocol 2 with stand-in helpers), `snapshot_tests.rs` and the opt-in
`kit_renderer_tests.rs` (the example kit end to end) in operandi-cycles,
`render_kit_tests.rs` in the app.

## Rules that don't change (KIT-1..KIT-4, approved 2026-11-17)

- **KIT-1**: each new kind of thing (file formats, items, MeshOps, panels,
  render outputs) comes from one table that built-ins and kits share, and
  an unknown kind loads, shows as missing and saves back unchanged.
- **KIT-2**: renderers, the viewport and bridges read one evaluated scene.
- **KIT-3**: outside renderers connect only through a published protocol,
  in their own process.
- **KIT-4**: kits don't draw their own UI pixels; they describe forms.

Scene files never carry runnable code (D5).

## Kit API 2: a Python part

`api_version = 2` lets a kit carry Python that Operandi runs while the
kit is on. Operandi's macOS, Windows and Linux packages include the
interpreter. Any native Python dependencies a kit ships must support the
platform, architecture and bundled CPython version.

```toml
[kit]
id = "plasticity_link"
api_version = 2
...

[python]
path = "python"            # default; holds the module named like the id

[permissions]              # shown when the kit is turned on
network = ["localhost:8980"]
folders = ["{cache}/OctaneRender/bridge"]

[[python.command]]         # plasticity_link.liveLink on:true
name = "liveLink"
label = "Live Link"
description = "Streams every change made in Plasticity."
args = ["on"]

[[meshop]]                 # type id plasticity_link.cable.item
name = "cable"
label = "Cable"
folder = "Create"          # Add Operator folder (default Kits)
function = "cable"         # default: the name
selection = false          # a Selection input (polygons)
time = false               # the result depends on the scene time

[[meshop.field]]
key = "radius"
label = "Radius"
kind = "distance"          # distance angle percent number count choice
default = 0.01             #   check text item items
```

**Starting.** When the kit is turned on (or Operandi starts with it on),
Operandi puts `<kit>/<path>` on `sys.path`, imports the module named like
the kit's id and calls its `start(kit)` (`kit.id`, `kit.name`,
`kit.folder`). Turning it off calls `stop()` and ends its timers.
`operandi.kit.reload` and `operandi.kit.install replace:true` start it
again.

**Commands.** Each `[[python.command]]` is the line `<id>.<name> arg:value...`
(typed, or `operandi.run` from a script, where it runs once the script ends). It calls
the module's function of that name with the arguments as text, on
Operandi's turn, as one undo step named "<kit name> <label>". Unknown
arguments are refused before anything runs. (`[[command]]` tables are the
command-line commands above; a kit may have both, as long as the names
differ.)

**Jobs: the kit's own threads.** A kit may run threads (a socket, a
watcher). Only Operandi's turn may call Operandi, so a thread hands work
over:

```python
operandi.post(fn, "Plasticity Live Link", kit="plasticity_link")
t = operandi.every(0.1, tick, "Octane Sync", kit="octane_bridge")
t.stop()
```

`post` runs `fn()` when no script runs, as its own undo step with that
label, so the person's own steps in between stay theirs. `every` posts
`fn` every so many seconds (at least 0.05), skipping a tick while the last
one still waits. A tick that waits 5 s (or ten intervals, if longer) is handed
over again, so a job the app never ran doesn't stop the timer. Inside the kit's own functions `kit=` can be left out.
What its threads print goes to the Script Console.

**Item tags.** Kits find their items by tags, which save with the scene
and follow undo: `item.channel item:<id> name:tag:PLID value:11` (an empty
value removes it; `value:?` reads it) and the query
`operandi.item.list [tag:<type>] [value:<v>]` (id, name, kind, parent,
visible, tags). In Python: `operandi.items(tag=, value=)`,
`operandi.tag(item, kind)`, `operandi.set_tag(item, kind, value)`.

**Polygon groups.** A bridge can keep which source face each polygon is
in an item tag (`put_items` weld `groups_tag`, runs `group:count`), and
`operandi.groups.select`, `.borders`, `.parts` and `.sets tag:<type>`
work with whole faces: grow the polygon selection to them, select the
edges between them, a Part tag or a selection set per face
(`polygon_groups.rs`). A mesh whose polygon count changed since is
refused.

**Mesh operations.** Each `[[meshop]]` is an op type in the same table as
the built-ins (KIT-1): Add Operator lists it, Properties shows its fields,
it saves its values, links items through `item`/`items` fields and runs
again when its input, values, links or (with `time`) the scene time
change. It is computed by the module's function:

```python
def cable(mesh, values, time):
    # mesh: {"points": [(x, y, z)], "polygons": [[i, ...]],
    #        "selection": [polygon, ...] or None,
    #        "links": [{"item", "name", "points", "polygons"}]}  (item space)
    # values: the fields by key; time: seconds
    return {"points": [...], "polygons": [...]}
```

The function must be pure: it gets data and returns data, and must not
call Operandi (evaluation runs in the background and at any time). A
failure makes the op pass its input through with the message, as any op
does. A scene with the op opens without the kit: the op loads as a
placeholder that keeps its values and runs once the kit is on.

**Permissions.** `network` names programs on this computer
(`localhost`, `127.0.0.1` or `[::1]` with a port); kit API 2 allows no
other host. `folders` start with `{cache}`, `{data}`, `{documents}`,
`{home}` or `{temp}`. `programs` names the programs it starts
(`["Octane Standalone"]`). All three are shown when the kit is turned on
and in `operandi.kit.list`. Python isn't sandboxed: this is the kit's promise,
which the person weighs when trusting it; a kit that reaches further
breaks the contract.

**Licences.** The Python part runs inside Operandi, so it must be
GPL-compatible (MIT, BSD, Apache-2.0, LGPL, GPL).

Where it lives: `kit_manifest.rs` (the fields), `kit_meshop.rs` (ops),
`item_query.rs` and `channels.rs` (`tag:`), `operandi-python/src/kit_jobs.rs`
and `operandi.py` (jobs, `post`, `every`), `operandi-app/src/kits/kit_commands.rs`
(starting, commands). Tests: `operandi-python/src/tests.rs`
(`a_kit_starts...`, `a_kit_mesh_operation...`).

**Scene snapshot for bridges.** A kit that hands the scene to an
outside renderer (KIT-2, KIT-3) reads it with the query
`operandi.scene.snapshot [geometry:<ids>|all]`, in Python
`operandi.scene_snapshot(geometry=None)`: render size, the render camera
(world rows, horizontal field of view, lens shift, depth of field),
materials by tag (main values and image files), the top visible environment
(its image or its material, including gradient exponents, sun light ID,
sun direction and daylight settings as described in the [kit command guide](guide/src/kits/commands.md)),
every light that renders (kind, world rows, intensity, colour, sizes and
angles), the enabled Render Outputs (type, depth range,
Cryptomatte kind, file), every shown Replicator's copies as scatters (one per source
mesh: its id, count, revision and a world matrix per copy) and every mesh with id, visible, world matrix and `revision`.
Use `matrices:none` (Python `matrices="none"`) to poll scatter counts and
revisions, then request rows by scatter ID when its revision changes.
It reads the scene renders read: mesh stacks, deformers and animation
at the current time. A Mesh Instance names its source (`instance_of`)
and has the same `revision`, and each mesh carries its shader's render
flags (`render`: camera, shadows, reflection, refraction).
Geometry (points, polygons, tag per polygon, UVs and normals per polygon
corner, subdivision at its render level) comes only for the meshes named,
so a bridge polling with `operandi.every` asks again only when a
`revision` changed. `transforms:true` (Python `transforms=True`) answers
only where things are, without evaluating materials, geometry or the
environment: the camera, the lights and each mesh's id, visible and world
matrix, cheap enough for a bridge that sends moves on every tick. It always
reads the current document and ignores the full-snapshot arguments `time`,
`geometry`, `matrices` and `lxo`.
`time:<seconds>` (Python `time=`) reads the scene
at another moment, posed and evaluated, without moving the document's
time; the answer's `time` gives current, fps, start and end. `lxo:true`
(Python `lxo=True`) adds `lxo`: the records an LXO import kept because
Operandi has no item for them, as the file had them (plug-in materials,
node graphs and settings, the shader tree, the render item, and the
extra channels plug-ins add to cameras, lights and meshes). Each has the
file's `id` and `kind`, its `name`, the Operandi `item` it became (if
any), `channels` (vectors as `name.X`), `links` (`graph`, `to`,
`ordinal`), `channel_links` leaving it (`from` channel into `to`'s
`to_channel`), `gradients` (keys `[position, value]`) and `keys` (a
keyed channel's keys `[seconds, value]`). Values from the file's setup
and scene action layers override the item's own. They are saved
with the scene, don't follow edits in Operandi, and LXO export doesn't
write them back. Without `lxo:true` a scene that has them answers only
`lxo_kept` {source (the file's name), items (how many)}, so a polling
kit asks for the records again only when that changes. The Octane Live Bridge kit (its own repository) uses it. Code:
`operandi-core/src/command_registry/scene_snapshot.rs`.

**Following the viewport.** `operandi.view.camera`, in Python
`operandi.view_camera()`, answers the active 3D view's eye in the same
shape as the snapshot's camera (world rows, horizontal field of view,
projection, `ortho_width`), with the view's `aspect`, `size` in points,
`view` name and `through` (true in Camera view, which looks through a
camera item; `camera` is that item's id). Navigating in Camera view
moves the camera item only when the gesture ends, so a bridge takes the
view's eye for that camera meanwhile. Only the app answers it, since it needs the window. The
Octane bridge renders through it by default, at the render's width and
the view's aspect, so Octane follows while you navigate. Code:
`operandi-app/src/commands/view_camera.rs`.

## Kit UI: `[[menu]]` and `[[panel]]` (API 2)

Kits describe their UI as data and Operandi draws it (KIT-4); both parts
are optional and checked as strictly as the rest.

```toml
[[menu]]                          # an entry in the Kits menu
path = "Kits/Plasticity/Live Link"  # submenus, then the label; "Kits/" may be left out
command = "plasticity_link.liveLink on:true"
separator_before = true           # a separator above it
key = "Ctrl+Shift+L"              # optional, not used yet (see below)

[[panel]]                         # a panel, palette hash kit.<kit>.<id>
id = "link"                       # lowerCamelCase; full id plasticity_link.link
label = "Plasticity Link"         # the window's title
status = "Not connected"          # optional status line, set by the kit

[[panel.field]]                   # the kinds of [[meshop.field]] but item/items
key = "server"
label = "Server"
kind = "text"
default = "localhost:8980"
section = "Connection"            # optional: fields with one section share a box

[[panel.field]]                   # kind "file": a path, with a Browse… button
key = "lut"
label = "LUT File"
kind = "file"
extensions = ["cube", "csp"]      # optional: what Browse… offers (any file without)
save = false                      # optional: Browse… asks where to save a new file
folder = false                    # optional: Browse… asks for a folder

[[panel.button]]
label = "Connect"
command = "plasticity_link.connect"
icon = "icons/plug_on.svg"        # optional, an .svg or .png in the kit's folder
section = "Link"                  # optional: buttons with one section share a row

[[panel.image]]                   # a picture from a file (a renderer's frame)
label = "Octane render"
path = "{cache}/OctaneRender/qkLiveBridge/out/frame.png"   # inside [permissions] folders
```

- **Menus.** Entries of every kit that is on make one **Kits** menu,
  before Help; it is there only while some kit adds entries, and entries
  come and go as kits turn on and off. Kit API 2 adds nothing to
  Operandi's own menus: a path starting `File/`, `Render/` ... is refused
  (a kit's importers already join File > Import). At most three submenus
  deep; the same path twice is refused. An entry for one of the kit's own
  commands is greyed, saying why, while the kit's Python isn't running. A `[[panel.button]]`
with `auto = true` is not shown and runs whenever a value of the panel
changes (once the pointer is let go), so the panel applies itself.
  `key` is checked and kept but not used yet (shortcuts come from the
  Input Map, and kits can't bind keys there yet).
- **Panels.** Each panel is a palette listed under Layout >
  Windows/Palettes while its kit is on (it opens as its own window; it
  can't be docked into a layout yet). `operandi.panel.popover
  panel:kit.<kit>.<id>` opens it as a popover near the pointer instead,
  as the Panels pie opens Operandi's own panels: it closes when the
  pointer rolls off unless pinned, and a pinned popover stays when another
  one opens. It shows the status line (a status
  of several lines shows a row per line: a list the kit keeps), the fields
  and the buttons, drawn by the shared form panel. A button runs its line,
  adding `key:value` for each panel value whose key is an argument of that
  command (the kit's `[[python.command]] args`, or an Operandi command's own
  arguments) and isn't on the line already. Angles are in degrees,
  percentages as shown, choices by index. A panel needs a field, a button
  or a status; `status` can't be a field's key. A `file` value is text
  with a Browse… button under it; the chosen path replaces the text. The
  kit can give a choice other names while it runs (a renderer's passes, a
  colour config's views): `operandi.panel_choices(panel, key, names)`, or
  the key `<key>.choices` of `operandi.kit.panelSet` with a JSON list. The
  chosen index stays when it still names something, else the first is
  chosen; turning the kit on again brings back the declared names. The
  kit can also show only the values that matter now (a renderer's
  settings of the chosen kernel): `operandi.panel_hide(panel, keys)`, or
  the key `.hidden` of `operandi.kit.panelSet` with a JSON list, hides
  those values and shows the rest; a section whose values are all hidden
  goes too. Hidden values keep their values and still fill a button's
  command.
- **Views.** A `[[view]]` is a kind of view-area panel, like the 3D
  and UV views: while its kit is on, every view area's content arrow
  lists it by its label, and the slot docks, tabs, tears off and saves
  with the layout (kind `Kit View <kit>.<id>`; with the kit off it says
  so and keeps its place). It shows `image` (a file in the kit's
  folders, loaded again whenever it changes) with zoom about the pointer
  (wheel), pan (middle button, or dragging), Fit (F or a double-click)
  and 100%; `info` is a JSON file in the same folders whose `info_keys`
  (`[label, dotted.key]`) make a line under the picture; `region` is one
  of the kit's commands: in Region mode a dragged rectangle runs it with
  `x0 y0 x1 y1` (0..1 from the picture's top left), Clear Region without
  them. "To Render Window" keeps the frame in the Render window, to save
  or compare it. `[[view.button]]`s run their lines from the view's top
  row; one with an `icon` shows only the icon (its label is the tooltip),
  `on = "dotted.key"` draws it pressed while that key of `info` is true,
  and `pick = true` makes it a picking tool: while it is pressed a click
  on the picture runs its line with `x y` (0..1), and `with:shift`,
  `with:command` or `with:shift+command` when those keys are held (a
  command that reads them lists `with` in its args); Esc lets it go. A `[[view.choice]]` is
  a drop-down in the same row: `items` (`[label, value]`) or `file`, a
  JSON file the kit writes into its folders (`{"items": [{"label",
  "value"}], "current": value}`, or a list of `[label, value]` pairs);
  choosing runs `command value:<value>`, and `current` (a key of `info`)
  shows the one in use. With `tabs = true` it is a row of buttons, one
  per entry, the current one pressed (a renderer's passes, as Octane
  Standalone lists them under its picture). With `settings_below = true` on the `[[view]]` the drop-downs,
  Fit, 100%, To Render Window and Region move to a row under the picture,
  and the top row keeps only the buttons. The key `click` of `info`, when
  it holds one of the kit's own command lines (`<kit>.…`), makes the
  picture a button: a click on it runs that line (a renderer's stopped
  picture: click to start).
- **Stack views.** A `[[view]]` with `stack` (a JSON file in the kit's
  folders; `image` may then be left out) draws a layer stack in place of
  the picture, like a compositor's: `tabs` (`id`, `label`, and a `menu`
  for its right-click, run with the tab's id) with the
  shown `tab`, `columns` (`key`, `label`, `kind` check, label, choice or
  number, `width`, `choices`, `min`, `max`, `suffix`, `decimals`) and
  `rows`, top first (`id`, `depth`, `cells` by column key, a choice cell
  may be `{"value", "choices"}`, `open` when it has rows under it,
  `selected`, `dim`, `note`, `fixed`). With `time` (`start`, `end`,
  in frames) a timeline sits right of the columns. Its ruler sets
  the scene's time, and each row shows its `bar` (first and last frame) and
  `keys`. Operandi keeps nothing: every change runs the file's `command`
  (only one of the kit's own) with `action:tab|select|open|set|move|range|key|animate|drop`,
  `id:{row}` and the values (`key value`, `to place`, `start end`,
  `from to`); the kit changes its data and writes the file again, and
  the view reads it whenever it changes. The view's buttons stay in the
  top row. A row's `menu` and the stack's `menu` (the right-click menu of
  the space under the rows; its submenus also sit right of the tabs) are
  lists of entries: a command (`label`, `action`, `value`, `checked`), a
  submenu (`label`, `items`), a `separator`, or a setting (`field`: `key`,
  `label`, `kind`, `value`, `choices`, `min`, `max`, `suffix`, `decimals`,
  and `animated` for a stopwatch that runs `action:animate key
  value:true|false`); a setting runs `action:set key value`. An entry of
  a choice row in `tabs` style (a renderer's pass row) can be dragged onto
  a stack of the same kit: it runs `action:drop value` with the row it
  landed next to (`id`, `place above|below`), or none on the empty space; `no_drop` (`{value: reason}`) names values the stack refuses, and the reason shows while one is over it. U over the stack runs `action:reveal` (show or hide the values with keys). A number being dragged runs `action:preview key value` about ten times a second (show it, keep nothing) and `action:set` once on release, so a drag is one undo step. A choice column with `whip = true` gets an "@" pick whip: dragging it onto another top-level row runs `action:whip id key to:{row}`.

    ```toml
    [[view]]
    id = "render"
    label = "Octane Render"
    image = "{cache}/OctaneRender/qkLiveBridge/out/frame.png"
    info = "{cache}/OctaneRender/qkLiveBridge/out/status.json"
    info_keys = [["Samples", "spp"], ["Time", "stats.renderTime"]]
    region = "octane_bridge.region"

    [[view.button]]
    label = "Live"
    command = "octane_bridge.live"
    icon = "icons/live.svg"
    on = "live"

    [[view.choice]]
    label = "Pass"
    command = "octane_bridge.pass"
    file = "{cache}/OctaneRender/qkLiveBridge/out/passes.json"
    current = "pass"
    ```
- **Pictures.** A `[[panel.image]]` shows the PNG (or JPEG, EXR, TIFF)
  at `path`, as wide as the panel, under the buttons, and loads it again
  whenever the file changes (looked at about three times a second while
  the panel is open). The kit or the program it talks to writes the file;
  the kit draws no pixels itself (KIT-4). `path` starts with one of the
  `[permissions] folders` roots and must lie inside a declared folder.
  A picture bigger than the graphics card's largest texture (often 8192
  pixels a side) is scaled down to fit, keeping its shape. If showing a
  picture ever stops Operandi, the next start leaves that picture out
  (the view says why) until the file changes, so a saved layout can't
  stop Operandi from opening (#239). Kit views use the same loading.
- **Commands they run** must be the kit's own `[[command]]`s or `[[python.command]]`s, or Operandi
  commands; another kit's commands are refused.
- **Python.** `operandi.panel_set(panel, key, value)` and
  `operandi.panel_get(panel, key=None)` read and set the values
  (`"status"` is the status line); inside the kit's own code `panel` may
  be just the panel's id. They run `operandi.kit.panelSet` and the query
  `operandi.kit.panelGet`. Values start at the defaults when the kit is
  turned on, survive a reload, and aren't saved. Call them on Operandi's
  turn (in a command, a `post` or `every` function), never from your own
  thread.

Not in API 2 yet: docked kit panels, lights and instances in the
snapshot, change events, `mesh_set` with normals and hard edges.

Kit panels' values from Python: `operandi.panel_set(panel, key, value)` and
`operandi.panel_get(panel, key=None)` (`"status"` is the status line;
inside the kit's own code `panel` may be just the panel's id). Menu entries
and panel buttons may run the kit's `[[python.command]]`s, passing the
panel's values for the command's `args`; an entry for one is greyed,
saying why, while the kit's Python isn't running.

## What's next

Later steps, each a small merge; API 1, 2 and 3 kits keep working
through all of them:

- exporters through the same helper route;
- kit panels docked into layouts, kit entries in Operandi's own menus
  where the UI bible allows them, keys kits bind themselves;
- Modo-style kits, step by step, each step flipping rows of `PART_RULES`
  (and the port report) to works: help, script aliases, key mappings and
  icons (step 3), forms such as menus, toolbars and pies (step 4), Python
  scripts (step 5), Python commands and user values (step 6), then scene
  access;
- renderer kits slice B (live, progressive frames in the Preview, a
  change feed, renderer settings declared as data) and slice C
  (renderer-owned nodes and outputs; kit item kinds and materials are
  done), then USD
  snapshots;
- an in-app list of kits to download.

If your kit needs one of these sooner, say so in an issue: the order
follows what kit authors need.
