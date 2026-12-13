# Channels

Declare the channels a script reads in a comment block, so
`pymeshop_set_code` (and Apply Script in Properties) makes the missing
ones. Read them with `channels["name"]`.

    # channels:
    #   size: distance = 1.0  "Size"
    #   count: integer = 3
    #   tint: rgb = (1.0, 0.5, 0.0)
    #   offset: xyz = (0.0, 1.0, 0.0)
    #   on: boolean = True
    #   name: string = "Scales"  "Material"

One `name: type = value` per line, indented under `# channels:`, with an
optional label in quotes. The block ends at the first line that isn't an
indented comment.

| Type | Holds | Shown as |
|---|---|---|
| `float` | a number | a plain number |
| `integer` | a whole number | a count |
| `boolean` | True / False | a check box |
| `string` | text | a text field |
| `distance` | metres | distance units |
| `angle` | radians | degrees |
| `percent` | a fraction (1.0 = 100 %) | a percentage |
| `xyz` | (x, y, z), metres | three rows |
| `rgb` | (r, g, b), linear 0-1 | three rows |

A missing channel raises `KeyError` naming the ones there are.

Each channel is also a channel of the op's mesh item, named
`op<id>.<name>` (`op<id>.<name>.X` / `.Y` / `.Z` for `xyz` and `rgb`),
where `<id>` is the op's id (`pymeshop_list`). Links, modifiers and keys
drive it like any item channel, so one control can drive many ops:

    command_run operandi.rig.linkAdd driven:12:op1.count driver:30:pos.X

A driven value is posed, not stored: the op keeps its own value and the
link wins while it is there. A whole-number channel rounds what drives it.
The op's other number values (any Mesh Op's, by the names `meshop_set`
uses) are channels the same way.
`pymeshop_channels` sets, removes or syncs channels; `sync` adds what the
header declares and removes channels neither declared nor read.
