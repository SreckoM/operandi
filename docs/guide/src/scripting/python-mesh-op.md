<!-- help-ids: python.meshop.item ; template: tool ; since: 0.1.0 -->
# Python Mesh Op

A Python Mesh Op is a mesh operation whose result a short Python script
works out. It sits in the **Mesh Stack** like any other operation: it gets
the mesh below it, and what it returns is passed up the stack.

Use it for shapes and patterns no tool makes yet: a pyramid with any
number of sides, scales laid over a surface, an animated wave. Its
settings are your own **channels**, shown as ordinary rows in
**Properties**.

## How to use

1. Select a mesh item.
2. In the **Mesh Stack**, click **Add Operator** and choose
   **Mesh Operations > Python > Python Mesh Op**.
3. In **Properties**, pick an example from **Load Preset** (try
   **Pyramid**), or type a script into the editor.
4. Click **Apply Script**. The script runs, and the channels its header
   declares appear under **Channels**.
5. Change a channel's value: the result updates as you drag.

**Apply Script** is one undo step. **Revert Script** throws away edits
you haven't applied.

## Writing a script

A script defines one function, `run(mesh, channels)`:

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

- `mesh.points` is a list of `(x, y, z)` in metres, in the item's own
  space, Y up.
- `mesh.polygons` is a list of point-index lists. A polygon's front is
  the side its points run anticlockwise round.
- `mesh.materials` holds one material tag per polygon.
- `Mesh()` makes an empty mesh; `add_point(x, y, z)` and
  `add_polygon([i, j, k], material)` add to it and return the new index.
  `copy()`, `polygon_center(i)` and `polygon_normal(i)` help too.
- `channels["name"]` reads a channel. Vector channels come as
  `(x, y, z)`.
- `scene_time` is the scene time in seconds. A script that reads it runs
  again when the time changes, so it plays with the timeline.

- `mesh.selected` lists the polygons the operation's **Selection** picked
  (`None` when it picks nothing, for the whole mesh); `mesh.selection()`
  gives the picked polygons, or all of them.
- `mesh.falloff` holds a weight per point from the operation's
  **Falloffs**, or `None` without one. Points a script moves are faded by
  the falloffs on their own, as with any deformer.
- `inputs` lists the items linked under **Inputs**, each a `Mesh` already
  placed in this item's space (the item the operation sits on), with
  `.name`. It carries the input's parts, kinds, UVs and vertex maps as
  well, so `inputs[0].copy()` is a whole copy. Use it to bend along a
  curve or copy another mesh.

Return a new `Mesh` to replace the mesh below. To move points only, edit
`mesh.points` and return `None`: when the polygons stay the same, the
mesh keeps its UVs, vertex maps and materials.

`print()` text shows under the editor. An error turns the operation's
row red: the mesh below passes through unchanged, and **Properties**
shows the error with the script line it happened on.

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
- `mesh.rotations` and `mesh.scales` are `{point: (x, y, z)}`: how a
  **Replicator** turns (angles in radians) and sizes the copy on each
  point.

A map you leave alone stays exactly as it was. Change it and your
version replaces it; delete it (`del mesh.weights["Map"]`) and it's gone.

## Point clouds for a Replicator

A script can make the points a **Replicator** places its copies on.
Return a mesh with points and no polygons, and give each point a turn
and a size:

```python
def run(mesh, channels):
    out = Mesh()
    for i in range(10):
        p = out.add_point(i * 0.5, 0.0, 0.0)
        out.rotations[p] = (0.0, i * 0.3, 0.0)
        out.scales[p] = (1.0, 1.0 + i * 0.1, 1.0)
    return out
```

Then pick this item as the Replicator's **Point Source**. The copies
follow whenever the script or its channels change. A point with no entry
keeps no turn and a size of 1.

## Channels

Channels are the script's settings. Declare them in a comment block at
the top, and **Apply Script** adds any that are missing:

```python
# channels:
#   size: distance = 1.0  "Size"
#   count: integer = 3
#   tint: rgb = (1.0, 0.5, 0.0)
```

One `name: type = value` per line, with an optional label in quotes.
The types are `float`, `integer`, `boolean`, `string`, `distance`
(metres), `angle` (radians, shown in degrees), `percent` (a fraction,
shown as a percentage), `xyz` and `rgb`.

You can also add one with **New Channel**, **Type** and **Add Channel**,
and take one away with **Remove Channel**.

### Driving channels from another item

Every number channel is also a channel of the operation's mesh item,
named `op<id>.<name>`, where `<id>` is the operation's number in the
stack (`op3.count`). Vector and colour channels have `.X`, `.Y` and `.Z`
parts. A link can drive it like any other channel, so one control can
set many operations at once, for example a locator whose position sets
the detail of every generator:

```
operandi.rig.linkAdd driven:12:op1.count driver:30:pos.X
```

While the link is there, the driven value wins; the operation keeps its
own value underneath. A whole-number channel rounds what drives it.

## Examples

**Load Preset** has these: **Color Gradient**, **Curve Deform**,
**Falloff Weight**, **Fish Scales**, **Flip Poly**, **Jitter**,
**Matrix**, **Pyramid**, **Rail Curve**, **Replicator Merge**,
**Spikes**, **Triangle**, **Vertex Maps** and **Wave**. Curve Deform,
Rail Curve and Replicator Merge need an item under **Inputs**.

## Approving scripts

A script runs only once it is approved on this computer. **Apply Script**
approves what you wrote. A scene from someone else, or from another
computer, opens with its scripts waiting: its rows say *Not approved*,
and nothing runs until you read the script and click **Approve**. Any
change to the script needs approving again.

## What a script can't do

Scripts run in a sandbox: no files, no other programs, no network.
`open`, `eval`, `exec`, `getattr` and similar are gone, names with double
underscores are refused, and only these modules can be imported: `math`,
`cmath`, `random`, `itertools`, `functools`, `operator`, `collections`,
`re`, `json`, `string`, `statistics`, `heapq`, `bisect`, `copy`, `enum`,
`dataclasses`, `typing`, `numbers`, `array`, `struct`, `colorsys`,
`decimal`, `fractions`, and `numpy` when it is installed. A run that
takes longer than 10 seconds is stopped.

The sandbox keeps mistakes and unwanted extras out; it is not a wall
against someone set on harm. That is what approving is for.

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
| **Remove Channel** | Take a channel away | — |

## Related

- [Python scripting](python.md)
- [Mesh Stack selections](../panels/mesh-stack-selections.md)
