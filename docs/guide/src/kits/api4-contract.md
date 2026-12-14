<!-- help-ids: operandi.kit.edit, operandi.kit.driverStack, operandi.kit.driverWire ; template: concept ; since: 0.1.0 -->
# API 4 contract preview

API 4 runs enabled kits in separate worker processes. This preview supports
the echo fixture, Python callbacks using the recorded exchange types, and
native library startup through the API 4.0 table.

## Try the echo worker

1. Copy `fixtures/kit-api/v1/contract.toml` into an empty folder and name the
   copy `kit.toml`.
2. Run `operandi.kit.install path:{/path/to/the/folder}` in the command line.
   You can also package the folder as an `.opkit` and open it from **System >
   Install Kit…**.
3. Open **System > Kits…** and turn on **Loom contract fixture**.
4. Review the source and digest shown in the confirmation and choose **Turn On**.
   The kit's section shows **Worker on** after the echo check returns.
5. Turn **On** off to stop the worker. **Reload** restarts approved workers
   whose installed bytes still match, including workers that failed.

Installing leaves the kit off. Trust lasts for the current app session.
Review a kit again after replacing it or changing its files. Worker processes
run with your account's file, program and network access. The digest checks
the files you reviewed. The publisher is the one stated by the kit.

## Bundle a Python callback

Add `[runtime]` to the example manifest and set `python = "entry.py"`.
Save this code as `entry.py`.

```python
import operandi_kit

def callback(request):
    return {"kind": "echo", "value": request}

def callback_bulk(request, data):
    return callback(request), data
```

The worker calls `callback(request)` for a metadata-only exchange and
`callback_bulk(request, data)` for a request with one bulk packet. `data`
is immutable Python `bytes`. Return the typed reply body and, for a bulk
callback, any output bytes. The host supplies the reply stamp. The module
`operandi_kit` provides `capability(name, major)`, `target()` and
`has_dependency(name)`.

Put a `runtime.lock` next to `kit.toml`. Pick the exact target e.g.
`macos-aarch64`, `windows-x86_64` or `linux-x86_64`. Use the cache tag
of the CPython shipped with the build. The example below uses CPython 3.14.

```toml
target = "macos-aarch64"
python_tag = "cpython-314"

[[file]]
path = "entry.py"
version = "1.0.0"
licence = "GPL-3.0-or-later"
sha256 = "<64 lower-case hexadecimal digits for entry.py>"
```

List each bundled file other than `kit.toml` and `runtime.lock`. Include
a filename, exact version, licence and SHA-256 of every wheel. Use
`py3-none-any` for pure Python wheels. Binary wheels need the exact
CPython ABI and platform tag reported by the build. Only wheel entries
that can be extracted into the import directory are supported. Keep
external setup commands, path hooks and source builds outside the kit.
The worker adds its own copied package and wheel directories to its
isolated interpreter.

For native startup, use `[runtime.native]` with the target as the key and
the library's package-relative path as the value. Use a lock for that target
without `python_tag`. API 4.0 calls `op_kit_open` and checks the returned
table. The echo probe is supplied by the worker. Native scene callbacks
require additional table slots.

## Connect a host adapter

Use `operandi_kit_worker::Worker` from Rust. Set the request stamp from
`Worker::generation()` and an increasing sequence. Submit one request at a
time and poll with the current snapshot basis. On timeout or protocol
failure the worker revokes leases and stops. Start a new worker to retry.
In the app, `Workers::running(id)` gives an adapter the enabled worker.
The adapter polls its own requests with the current document basis.

Use `Worker::pages()` and `submit_bulk` to send a byte range in one call.
The worker copies bytes across the pipe with a separate length prefix.
Hold a `PageRead` if accepted output must survive a worker stop. Release
the page handle when a read is finished. Scene adapters still validate
the meaning of the returned picks, edits, forms and geometry.

## Check a worker manifest

Use `operandi_core::kits::kit_contract::KitContract::parse` to check the
shared `[kit]` metadata and capability requirements. Use
`operandi_core::kits::kit_worker_package::WorkerPackage::read` for a folder
with runtime and dependency declarations. The ordinary `[kit]` identity, release and licence fields
apply. Add capability lists after those fields.

```toml
[kit]
id = "loom"
name = "Loom contract fixture"
version = "1.0.0"
api_version = 4
licence = "GPL-3.0-or-later"
required_capabilities = ["fixture.echo@1"]
optional_capabilities = ["scene.raycast@1"]
```

The lists default to empty. Each entry has a dot-qualified lower-case
name and a positive decimal major without leading zeroes. Components begin
with a letter and
may contain digits and underscores. Repeated entries are errors.
A host catalog describes implemented versions. Negotiation uses the
exact capability major and returns its minor version and named limits.
A missing required major rejects the entire set. A missing optional
major is absent from the result. Check again on reload, using the new
generation's catalog. `fixture.echo` is a test capability.

## Use the native bootstrap

Include `operandi_kit_v4.h` from `crates/operandi-kit-api/include`. For
C++, `operandi_kit_v4.hpp` adds a checked capability-slot accessor.
The worker and kit communicate within the same process at this boundary.

- The host calls `op_kit_open` with an initialized table header on each
  side and zeroed kit callback slots. A header carries byte size and
  major and minor versions. Check the major, the minor that introduced
  the slot, the size through the slot and the function pointer.
- Keep published offsets and signatures. Append new slots within the
  major and only write into the prefix supplied by the caller. The kit
  returns the initialized prefix size and its minor. `OpKitV4` at minor
  zero contains only the header.
- `OpText` is counted UTF-8 in bytes. An empty span may use a null pointer.
  A tagged value carries a Boolean
  encoded as 0 or 1, a signed 64-bit integer, a double, text, or a scene
  item ID. Check the tag before reading the payload.
- The capability query fills a caller-owned result and limits array.
  `OP_UNAVAILABLE` means the exact major is missing.
  `OP_BUFFER_TOO_SMALL` reports the required count and leaves the array
  intact. Limit names remain valid for the open kit generation.

Run `scripts/check-kit-api-native.sh` from the repository on macOS,
Linux or a MinGW shell to compile the C/C++ examples and load the
independently built fixture. On Windows with MSVC, use a Developer
Command Prompt and the following commands from a scratch directory with
the indicated paths set.

```bat
cl /nologo /std:c11 /LD "%sdk_fixture%\old_kit.c" /Fe:old_kit.dll
cl /nologo /std:c11 /I"%sdk_include%" /c "%sdk_fixture%\native_layout.c"
cl /nologo /std:c++17 /EHsc /I"%sdk_include%" "%sdk_fixture%\native_host.cpp" /Fe:native_host.exe
native_host.exe "%CD%\old_kit.dll"
```

Set `sdk_fixture` to the repository's `fixtures/kit-api/v1` directory and
`sdk_include` to `crates/operandi-kit-api/include`. The frozen source and header
let you reproduce the original table layout on each target.

## Read a recording

The [fixture directory](https://github.com/operandi3d/operandi/tree/main/fixtures/kit-api/v1)
contains a manifest and a schema 1 recording of an echo, a tool pick
and a widget input. Use `operandi_kit_api::fixture::Recording` in Rust
or run `python3 fixtures/kit-api/v1/check.py` to check the example's
structure with Python. The JSON recording is test data for bindings and
mock replies.
To exercise the tool reply in the viewport host, run the [recorded viewport tool](api4-viewport.md) example.

| Field | Contract |
|---|---|
| `schema` | Integer `1`. Readers reject unsupported versions. |
| `exchanges` | Ordered request and reply pairs. |
| `request.stamp`, `reply.stamp` | Kit generation, document token and input sequence. A reply echoes the initiating stamp. |
| `request.basis` | Document, snapshot and revision identifying the read. |
| `request.target` | Tagged echo, tool or widget target. Tool sessions and widget instances are scoped to the indicated view and kit generation. |
| `request.modifiers`, `request.input` | Modifier snapshot and tagged input. Pointer coordinates are logical points from the view's top left. Wheel deltas carry a unit. |
| `reply.body` | Tagged echo, tool or widget reply. Tool replies can carry a pick, and tool and widget replies can carry drawing primitives and a proposed channel edit. Widget replies can also carry form controls. |

IDs are unsigned 64-bit integers with meaning supplied by their field
and scope. Keep a scene item ID in links to that scene and request a fresh
snapshot after a new read. A hit's element carries its item, surface,
topology generation, kind and index. A generated hit may lack an editable
source. World positions and distances use metres. Draw lists name their
space, theme role and depth mode. Use zero for the unused Z coordinate
of a logical-point primitive. Widget hit bounds are `[x, y, width, height]`
in logical points. A channel edit names an item, a qualified channel key
and a tagged value, with the snapshot basis it was prepared against.

## Try a document edit

The editor host can replay a resolved edit on a scene with no kit running.
For example, create a Point Light with **Items > Add Item** and use its ID
in the following bridge call. The example uses item 1.

```json
{
  "command": "operandi.kit.edit",
  "args": {
    "plan": {
      "operations": [
        {
          "kind": "attach",
          "item": 1,
          "package": "loom.profile",
          "record": {
            "version": 1,
            "data": {"gain": 0.5, "profile_hint": {"shape": "round"}}
          }
        }
      ]
    }
  }
}
```

Pass this object to `command_run`. Open the light's **Properties > Display**
tab to see the saved package under **Kit Behavior**. You can undo or redo
the whole plan in one step. Save and reopen the scene to see the same
package and light. Use `item.channel` with `name:loom.profile.gain` and
`value:?` to read the saved or sampled gain. Opening the scene preserves
unknown settings such as
`profile_hint` and leaves the light's built-in controls available.

Each operation names an explicit item ID. A failed operation leaves the
entire plan unapplied. The host records the complete plan so replay and
redo work on a matching scene with the kit disabled. Attachments and
driver setup use native scene version 113 when present. Driver records that leave an input unbound use version 114.

### Integrate with the editor host

- `editor::kit_request::EditRequest` captures an immutable snapshot. Pass
  its stamp and basis to a tool or widget callback. Use the current
  generation's `EditGrant` to resolve and apply the reply. Drop or cancel
  a preview to leave the authored scene and undo stack as they were.
- `editor::kit_edit::list` and `describe` read scalar channels at the
  snapshot's time. Resolved plans can set supported values or keys.
  Use exact scene ticks for key times. Use metres, radians and
  fractions for the matching built-in units.
- `editor::kit_events` delivers batches after publication with read
  access to the corresponding scene. On resync, refresh from the
  supplied scene. Close subscriptions on disable, and post edits only
  from a later user action.
- Driver records retain ordered channel bindings and their blend or
  override modes. The host pairs those bindings with named ports from
  the enabled worker's declaration.

These entry points are available to the Rust host.

## Try a live tool and panel

The Loom worker sample in `examples/kits/loom/worker` uses a viewport tool and
a host-drawn panel to change a mesh item's Y position. Build an installable
folder by running `python3 package.py loom-worker-kit` from the sample folder.
Use the same Python major and minor version that Operandi bundles.

Install the folder with `operandi.kit.install path:{/path/to/loom-worker-kit}`.
Open **System > Kits**, review the worker and turn it on. Add a mesh with a
polygon surface, choose **Pick Mesh for Loom** in Kit
Manager, and drag on the mesh in a 3D view. The host checks the picked source
and applies the worker's channel edit on release as one undo step. Escape
cancels the pending interaction. Open **Loom Height** in **Layout >
Windows/Palettes**, or choose it in a layout view's content menu. Drag in the
panel after picking a mesh to adjust its height. The worker clears its pick
when the document is replaced or the item list loses an item.

The Python worker requests `tool.input@1`, `ui.widget@1`, `scene.events@1`
and `scene.channels.edit@1` in its manifest. The host still verifies the
request's document, generation and revision. The edit capability permits
built-in item channel edits. Event replies are read-only acknowledgements.
## Run channel drivers in the Schematic

A channel driver reads sampled channels and supplies values to other channels.
The Split sample sends a value and twice that value to the Sum driver.
Both results arrive in one call.

1. From `fixtures/kit-api/channel-drivers`, run
   `python3 package.py sample-driver-kit` using the same Python major and
   minor version that Operandi bundles.
2. Install that folder with `operandi.kit.install path:{/path/to/sample-driver-kit}`.
3. In **System > Kits…**, review **Sample Channel Drivers** and turn it on.
4. Add two items and look up their item IDs. The commands below use IDs 1
   and 2. Replace them with yours. The first command binds Split's two
   outputs to X and Y Position on the first item. Its input uses the
   declared default of 2. The second command gives Sum two starting input
   links and drives Y Position on the second item.

```text
operandi.kit.driverStack item:1 stack:{[{"kind":"sample_drivers.split","version":1,"settings":{},"inputs":[null],"outputs":[{"channel":"pos.X","mix":{"mode":"override"}},{"channel":"pos.Y","mix":{"mode":"override"}}]}]}
operandi.kit.driverStack item:2 stack:{[{"kind":"sample_drivers.sum","version":1,"settings":{},"inputs":[{"item":1,"key":"pos.Z"},{"item":1,"key":"pos.Z"}],"outputs":[{"channel":"pos.Y","mix":{"mode":"override"}}]}]}
```

5. Open **Schematic** with F12. If you have saved workspaces, look for the
   drivers in **Unplaced**.
6. Drag from Split's **Straight** output to Sum's **First** input. Then
   drag from **Double** to **Second**. The second item moves to Y = 6.
   Undo reverses the last wire. Redo restores it.

You can also wire the same ports through the command line. Slot and port
positions start at zero.

```text
operandi.kit.driverWire source:1 sourceSlot:0 output:0 target:2 targetSlot:0 input:0
operandi.kit.driverWire source:1 sourceSlot:0 output:1 target:2 targetSlot:0 input:1
```

The timeline samples keys before drivers run. Each wire reads the final
driver stack value of its source channel. A wire from an earlier output
that another driver overrides is refused. A wire that closes a dependency
cycle is also refused.

Replace the ordered JSON array to edit, reorder, or remove driver setup.
Use an empty array to clear the stack. An output can use
`{"mode":"blend","weight":0.5}` to blend a number with the preceding value.

The scene saves the driver setup and channel links. If you turn off the kit
or reopen without it, the scene uses the preceding driver, keyed, or rest
values. The Schematic keeps the unavailable nodes and wires visible. Turning
the kit on again restores the results.

### Declare a driver

Declare each Python callback in a `[[channel_driver]]` table and request
`scene.channels.driver@1`. Each row supplies `id`, `version`, `label`,
`callback`, and ordered input and output lists. Input values can be
`bool`, `integer`, `number`, `text`, or `item`. Outputs bind to keyable
channels of the matching type. An unbound input can use a typed default
declared on its port. The last input or the last output can set
`repeat = true`. A saved driver then carries that port any number of
times, none included, and the Schematic shows the copies as **Value 1**,
**Value 2** and so on. No other port of that driver may start with the
repeating port's name and a space.

The callback receives `(arguments, bulk_bytes)`. Its JSON arguments include
the qualified driver kind, version, owning item ID, stack slot, exact time
in ticks, saved settings, ordered typed inputs, and output channel
addresses. It returns `(values, b"")` with one typed value per output. For
example, a numeric output is `{"type":"number","value":2.0}`. The host
applies a reply only after the whole batch validates. If a batch fails,
each output retains its preceding value.

## Build channel modifiers and formulas

A channel modifier is a channel driver used as a Schematic node. Its
outputs feed other drivers' inputs, and through ordinary channels they
reach lights, falloffs, deformers and Mesh Stack steps. The sample kit's
**Total** driver adds up any number of inputs. A formula or expression
kit works the same way: save the formula text in the driver's settings
and give it one repeating input for its variables.

```text
operandi.kit.driverStack item:2 stack:{[{"kind":"sample_drivers.total","version":1,"settings":{},"inputs":[null,null,null],"outputs":[{"channel":"pos.Y","mix":{"mode":"override"}}]}]}
```

This gives Total three inputs, **Value 1** to **Value 3**. Wire Split's
outputs to any of them in the Schematic. An unwired copy uses its
default, 0. To add or remove a variable, send the stack again with
more or fewer entries in `inputs`.

### When drivers run

Each time the scene is shown, rendered or exported, Operandi:

1. Samples keys, or the rest value where a channel has none.
2. Runs drivers in dependency order. A driver runs after every driver
   that writes a channel it reads. Drivers on one channel apply in their
   saved stack order.
3. Shapes geometry: the Mesh Stack, deformers and falloffs read the
   driven channels.

Each driver is one call to your worker per sampled time, with all its
inputs and outputs. The results are cached per document, time, input
values, saved setup and kit generation. An edit that a driver doesn't
read reuses its cached result, so your callback doesn't run again. A
changed input, a new time or a kit reload runs it and every driver
downstream of it.

Driver results never add undo steps. Adding a driver, wiring it,
reordering the stack and removing it are each one undo step.

### Keep drivers fast

- Do the whole formula in one callback. One driver with many inputs and
  outputs costs one call. A chain of tiny drivers costs one call each.
- Return plain values and no bulk bytes. A reply with bulk data is
  refused.
- An item holds up to 32 drivers. A driver has up to 64 inputs and
  64 outputs.
- If a reply is short, has the wrong type, is not a finite number or
  arrives after the kit reloaded, the whole batch is dropped. Each of its
  outputs keeps its preceding value and the Schematic shows the problem.

## Run a Mesh Stack callback

The headless Lift fixture ports the API 2 Toy Ops step to a batch of
positions. It keeps the saved type ID `toy_ops.lift.item` and the
`height` field in metres. The installable API 4 kit declares `callback = "lift_worker"` and
`effect = "positions"` in its `[[meshop]]` table.

- The step uses the same **Add Operator** entry, Properties fields, and
  **Selection** and **Falloffs** rows as other Mesh Stack operators.
- The callback receives the upstream positions and indexed polygons in
  item space. Linked meshes are in the same space. Time is in seconds
  and is supplied when you declare it.
- Apply the supplied weight to each point's displacement once. A weight
  of zero keeps the input position. Return one finite XYZ position per
  input point in the same order. The host keeps the polygons, material
  and part tags, smoothing, and maps.
- Saving keeps the step and its field values. With the kit missing, the
  step passes its input through. When the kit is available again, the
  same fields return to Properties. Freeze bakes a resolved result that
  you can use with the kit off.

Existing API 2 Python kits keep using `function(mesh, values, time)`.
To exercise both installed API 4 callbacks on macOS or Linux, run
`cargo test --locked -p operandi-app --test kit_worker -- mesh_positions_callback`.

### Try the Lift worker in Operandi

From `fixtures/kit-api/lift`, run `python3 package.py lift-kit` with the same
Python major and minor version as the app. Install the resulting folder with
`operandi.kit.install path:{/path/to/lift-kit}`. Open **System > Kits**, review
and enable **Toy Ops**, then add **Lift** from **Mesh Stack > Add Operator**
and change **Height**. Disable the kit to see the upstream mesh. Re-enable it
to restore the saved step and height. **Freeze** bakes the current result.

A reviewed package declares `mesh.positions@1` and names each callback in
`[[meshop]]`. A Python callback receives `(arguments, packet)` and returns
`([], positions)`. The equivalent native export has type
`OpEvaluatePositions` and is named `op_mesh_positions_<callback>`.
In either runtime, the output is one little-endian XYZ double triple per point.

The request describes each mesh's packet offset and point, face, corner and
tag counts. The primary mesh starts with XYZW doubles (W is the combined
selection and falloff weight). Linked meshes use XYZ doubles. Each mesh is
followed by its face offsets, corner indices, face tags and tag names. Offsets
and indices are 32-bit unsigned integers. Face tags contain the material and
part indices and one smoothing byte. When there is no part, its index is the
maximum unsigned 32-bit value. Each UTF-8 tag name starts with its 32-bit
length. Selected face indices follow the linked meshes. The JSON arguments
also carry the saved field values and the sample time when the step uses time.
