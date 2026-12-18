<!-- help-ids: item.create ; template: concept ; since: 0.1.0 -->
# Item kinds

A kit (API 3) can add its own kinds of item: a renderer's light, a
proxy that stands for a big file, a settings object. Once the kit is on:

- `item.create <kit id>.<name>` adds one, placed after the selected
  item like the Items list's Add Item, alone selected. A kit usually
  offers it as a Kits menu entry (`[[menu]]` with that command).
- It is an ordinary item: it has a transform, a parent, tags and user
  channels, and moves, saves and undoes like any other. It holds no
  mesh and draws in the 3D view as its box, unless the kit draws it as
  a surface ([Drawing kit items as surfaces](drawing.md)).
- Properties shows a **Kit Item** tab with one row per value the kit
  declares, in its order. Each change is one undo step (a drag is one
  step), and so is `item.channel <key> <value> item:<id>`, which scripts
  and kit commands use. `item.channel <key> ? item:<id>` reads a value.
  The rows work while a tool is on.
- `operandi.scene.snapshot` lists every kit item under `kit_items`, so
  the kit's renderer or bridge can use it (below).

A scene with kit items opens without the kit, too. The items keep their
values, show **Needs kit** in the Items list, can't be edited, and save
back exactly as they came.

## The `[[item]]` table

```toml
[kit]
id = "studio"
name = "Studio Lights"
version = "0.1.0"
api_version = 3
licence = "GPL-3.0-or-later"

[[item]]
name = "softbox"
label = "Softbox"
size = [1.0, 0.6, 0.2]

  [[item.field]]
  key = "power"
  label = "Power"
  kind = "number"
  default = 10.0

  [[item.field]]
  key = "shape"
  label = "Shape"
  kind = "choice"
  choices = ["Rectangle", "Disc"]

[[menu]]
label = "Add Softbox"
command = "item.create studio.softbox"
```

| Field | Type | Required | Notes |
|---|---|---|---|
| `name` | text | yes | Letters and digits, starting lower case; the item type is `<kit id>.<name>`. |
| `label` | text | yes | The new item's name and the Kit Item tab's heading. |
| `version` | integer | no | The kind's data version (default 1), saved on each item so a later kit version can upgrade old items. |
| `size` | three numbers | no | The box it draws as, centred on its origin, in metres (default 1 m cube). |
| `[[item.field]]` | tables | no | Its values, with the same keys and kinds as [`[[meshop.field]]`](manifest.md): `distance`, `angle`, `percent`, `number`, `count`, `choice`, `check`, `text`, `item`, `items`. |

Typed values follow the field's kind: numbers, whole numbers, a choice
by its name or number, `true`/`false` (or `on`/`off`, `1`/`0`), an item
id, or ids as `1,2,3`. A value that doesn't fit is refused and changes
nothing. Angles are stored in radians and percents as fractions, as in
mesh operations.

## In the snapshot

`operandi.scene.snapshot` answers with a `kit_items` list:

```json
"kit_items": [
  {"id": 7, "name": "Softbox", "kit": "studio", "kind": "studio.softbox",
   "version": 1, "values": {"power": 10.0, "shape": 0},
   "world": [[1,0,0,0],[0,1,0,0],[0,0,1,0],[0,0,0,1]], "visible": true}
]
```

`values` has every value the kind declares: one the item doesn't have
yet (the kit added a field after the scene was saved) comes with its
default. `world` is the item's world matrix by rows, as for meshes.
