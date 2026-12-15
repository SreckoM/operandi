<!-- help-ids: python.meshop.item ; template: tool ; since: 0.1.0 -->
# Python Mesh Op

A Python Mesh Op runs a Python script as one step in the **Mesh Stack**.
Your script receives the mesh from the step below and passes its result
to the step above. You can modify the incoming mesh or generate a new one.

For example, you can add spikes to a cube and adjust their height in
**Properties**. The adjustable settings you define in the script are
called **channels**.

## How to use

1. Select a mesh item.
2. In the **Mesh Stack**, click **Add Operator** and choose
   **Mesh Operations > Python > Python Mesh Op**.
3. In **Properties**, pick an example from **Load Preset** (try
   **Pyramid**), or type a script into the editor.
4. Click **Apply Script**. The script runs, and the channels its header
   declares appear under **Channels**.
5. Drag a channel value to see the mesh update.

**Apply Script** is one undo step. **Revert Script** discards edits
you haven't applied.

## Writing a script

Start with a cube. Paste this script into the **Python Mesh Op** editor
and click **Apply Script**. You should see six spikes, one on each face.
Drag **Height** to change the length of all six spikes.

Operandi calls `run(mesh, channels)` with the incoming mesh and the
current channel values. For each face, the script places a tip along
the face normal and connects each edge to that tip with a triangle.

```python
# python
# channels:
#   height: distance = 0.2  "Height"
def run(mesh, channels):
    out = Mesh(points=list(mesh.points))
    for i, poly in enumerate(mesh.polygons):
        cx, cy, cz = mesh.polygon_center(i)
        nx, ny, nz = mesh.polygon_normal(i)
        h = channels["height"]
        tip = out.add_point(cx + nx * h, cy + ny * h, cz + nz * h)
        for a, b in zip(poly, poly[1:] + poly[:1]):
            out.add_polygon([a, b, tip], mesh.materials[i])
    return out
```

### Read and build geometry

- `mesh.points` contains one `(x, y, z)` position per point. Coordinates
  are in metres relative to the item, with Y up.
- `mesh.polygons` contains one list of point indices per polygon. Viewed
  from the front, the points run anticlockwise.
- `mesh.materials[i]` is the material tag for polygon `i`.
- `mesh.polygon_center(i)` and `mesh.polygon_normal(i)` give the centre
  and normal of polygon `i`.
- `Mesh()` creates an empty mesh. `mesh.copy()` copies the input mesh.
  `add_point(x, y, z)` and `add_polygon([a, b, c], material)` return the
  index of the new point or polygon.

Return a new `Mesh` when you build new geometry, as in the spike example.
If you only move points, edit `mesh.points` in place and return `None`.
The mesh retains its UVs, vertex maps and materials.

### Use settings, selections and other items

- `channels["height"]` reads the current **Height** value. Vector channels
  return an `(x, y, z)` tuple.
- `scene_time` is the scene time in seconds. If your script reads it,
  Operandi reruns the script when the time changes.
- `mesh.selected` lists the polygon indices chosen under **Selection**.
  When there’s no selection, it holds `None`. Use `mesh.selection()` to
  get the selected indices or all polygon indices when nothing is selected.
- `mesh.falloff` contains one weight per point, or `None` if there are no
  **Falloffs**. Operandi automatically applies the weights to point movement.
- `inputs` contains a `Mesh` for each item linked under **Inputs**.
  Operandi converts the geometry to the current item's local coordinates.
  Use `inputs[0].name` to read the first item's name or `inputs[0].copy()`
  to copy its geometry, parts, polygon kinds, UVs and vertex maps.

### Check the result

Output from `print()` appears below the editor. If the script fails,
the operation's row turns red and **Properties** shows the error and
line number. The input mesh passes through unchanged.

## Vertex maps, edge weights and parts

A mesh carries its maps into the script and back out:

- `mesh.weights["Map"]` is `{point: weight}`; `mesh.colors["Map"]` is
  `{point: (r, g, b, a)}`; `mesh.morphs["Map"]` is
  `{point: (dx, dy, dz)}`.
- `mesh.uvs["Map"]` has one entry per polygon: a list of `(u, v)`, one
  per corner, or `None`.
- `mesh.creases` is `{(a, b): weight}`, the edge weights subdivision
  surfaces use.
- `mesh.parts` and `mesh.kinds` give each polygon's part name and kind
  (`face`, `subdiv`, `catmull_clark`, `line`, `curve` and the rest).
  Line and curve polygons show in the viewport but don't render.
- `mesh.rotations` and `mesh.scales` map each point index to an
  `(x, y, z)` tuple. A **Replicator** uses these values to set the
  rotation (in radians) and scale of each copy.

Edits to a map replace its previous values. For example,
`del mesh.weights["Map"]` removes the weight map named `Map`.
Other maps stay unchanged.

## Point clouds for a Replicator

A **Replicator** places one copy at each point in a point cloud.
This script creates ten points along the X axis, spaced 0.5 m apart.
Each successive copy rotates another 0.3 radians about Y and increases
its Y scale by 0.1.

```python
def run(mesh, channels):
    out = Mesh()
    for i in range(10):
        p = out.add_point(i * 0.5, 0.0, 0.0)
        out.rotations[p] = (0.0, i * 0.3, 0.0)
        out.scales[p] = (1.0, 1.0 + i * 0.1, 1.0)
    return out
```

Choose the mesh item that runs this script as the Replicator's
**Point Source**. The copies update when the script or its channels
change. The default rotation is `(0, 0, 0)` and the default scale is
`(1, 1, 1)`.

## Channels

Channels are the script's settings. Declare them in a comment block at
the top, and **Apply Script** adds any that are missing:

```python
# channels:
#   size: distance = 1.0  "Size"
#   count: integer = 3
#   tint: rgb = (1.0, 0.5, 0.0)
```

Write one declaration per line using `name: type = default`. You can
add a display label in quotes. In the spike example, **Height** is the
label you see in **Properties** and `height` is the name you use in code.

| Type | Value in Python |
|---|---|
| `float`, `integer` | Decimal number or whole number, respectively |
| `boolean`, `string` | True or false, or a text string, respectively |
| `distance` | Metres |
| `angle` | Radians, displayed in degrees |
| `percent` | Fraction, so `0.5` displays as 50% |
| `xyz`, `rgb` | Three numbers for a vector or colour |

To add a channel manually, enter its name in **New Channel**, choose
its **Type** and click **Add Channel**. Use **Remove Channel** to delete it.

### Driving channels from another item

You can control the spikes by moving a locator. The locator's Y position
is the **driver** (the source value). The mesh operation's **Height**
channel is the **driven** setting (the value the script reads).

1. Apply the spike script above as the first operation on a new cube.
2. Add a locator and set its Y position to 0.5 m.
3. Open **System > Script Console**. Run
   `operandi.query("operandi.item.list")` to find the IDs of the cube
   and locator.
4. Run the following line in the console, replacing `12` with the cube's
   ID and `30` with the locator's ID. The link belongs to the scene,
   so leave the spike script unchanged.

```python
operandi.run("operandi.rig.linkAdd driven:12:op1.height driver:30:pos.Y")
```

The command lists the destination first. The value flows from the locator to the mesh.

**Locator Y position** (`30:pos.Y`) → **Height** (`12:op1.height`) → **spike length**

Move the locator from Y = 0.5 m to Y = 1 m. Each spike grows from
0.5 m to 1 m. The script still reads `channels["height"]`.

To restore the stored height (0.2 m if you kept the default), remove
the link in the console. Use the same cube ID as before.

```python
operandi.run("operandi.rig.linkRemove driven:12:op1.height")
```

#### Link other channels

Use `op<id>.<name>` on the mesh item. The first operation created in
a new stack has ID `1`. Reordering operations preserves their IDs.
For an existing stack, the MCP Bridge tool `pymeshop_list` lists each
Python operation as `op:<item ID>:<operation ID>`.

Integer channels round the incoming value. Boolean channels use 1 for
true and 0 for false. Link individual vector or colour components with
`.X`, `.Y` or `.Z`, as in `op3.offset.Y`. String channels can't be linked.

## Examples

**Load Preset** includes **Color Gradient**, **Curve Deform**,
**Falloff Weight**, **Fish Scales**, **Flip Poly**, **Jitter**,
**Matrix**, **Pyramid**, **Rail Curve**, **Replicator Merge**,
**Spikes**, **Triangle**, **Vertex Maps** and **Wave**. Curve Deform,
Rail Curve and Replicator Merge need an item under **Inputs**.

## Approving scripts

**Apply Script** approves the script on this computer and runs it.
When you open a scene with an unfamiliar script, look for *Not approved*
in the **Mesh Stack**. Review the code before you click **Approve**.
If the code changes, you need to approve it again.

## What a script can't do

The sandbox restricts file access, running other programs and network
access. It blocks functions such as `open`, `eval`, `exec` and `getattr`,
and rejects names containing double underscores.

You can import the following modules only — `math`,
`cmath`, `random`, `itertools`, `functools`, `operator`, `collections`,
`re`, `json`, `string`, `statistics`, `heapq`, `bisect`, `copy`, `enum`,
`dataclasses`, `typing`, `numbers`, `array`, `struct`, `colorsys`,
`decimal`, `fractions`, and `numpy` when it is installed. A run that
takes longer than 10 seconds is stopped.

Only approve scripts you trust. The sandbox helps prevent accidental
changes but can't guarantee protection against malicious code.

A build made without Python keeps the operation and its script, and its
row says *Python isn't in this build*.

## Writing scripts with an assistant

The test bridge (**Window > MCP Bridge**) has tools for writing these
operations live: `pymeshop_list`, `pymeshop_get`, `pymeshop_validate`,
`pymeshop_set_code`, `pymeshop_channels`, `pymeshop_presets` and
`pymeshop_help` (the scripting notes).
`pymeshop_set_code` checks a script, adds its channels, approves it, runs
it and answers with the error or the result's point and polygon counts,
all as one undo step. With `viewport_capture` an assistant can look at
the result and fix the script.

## Properties

| Name | What it does | Default |
|---|---|---|
| **Approval** | Whether the script may run on this computer | — |
| **Approve** | Lets a script from a file or another computer run | — |
| **Load Preset** | Puts an example script into the editor | — |
| **Apply Script** | Writes, approves and runs the edited script | — |
| **Revert Script** | Throws away edits not yet applied | — |
| **Inputs** | Other mesh items the script reads as `inputs` | none |
| Channel rows | The script's own settings | As declared |
| **New Channel**, **Type**, **Add Channel** | Add a channel | — |
| **Remove Channel** | Remove a channel | — |

## Related

- [Python scripting](python.md)
- [Mesh Stack selections](../panels/mesh-stack-selections.md)
