# `scene_items/`: the scene, its items and identities (core)

The `Scene` and everything item-level: items and their hierarchy, the
shared item tabs (Display, Assembly), item groups, deleting, merging,
shear, targeting, Reset and Freeze of item transforms, guides, profiles,
projects, statistics, Gaussian Splats and VDB Volume items, and the
session identities that let the app follow points and polygons across
edits.

## Start here

- `scene.rs`: `Scene` (items, shader tree, images, selection) and its
  validation. `scene_index.rs` caches item id → position.
- `identity.rs`, `identity_block.rs`, `identity_editor.rs`: session
  identities. `identity_editor.rs` also holds the public
  `Editor::dispatch`, which wraps the editor's `dispatch_inner` with
  identity tracking.
- `item_common.rs`, `item_extras.rs`, `item_common_channels.rs`: the tabs
  every item shares, and their `item.channel` table.
- `item_list.rs`, `item_groups.rs`, `item_delete.rs`, `item_merge.rs`,
  `item_put.rs`, `item_query.rs`, `item_target.rs`, `item_shear.rs`,
  `item_transform_ops.rs`: named after what they do.
- `last_mesh.rs`: with nothing selected, the last selected mesh stays
  active.
- `statistics.rs`, `statistics_edit.rs`: the Statistics panel's counts
  and its +/− commands.
- `vertex_map_order.rs`: the order of a mesh's vertex maps (a file's, or
  where a person moved them); list them with `ordered` /
  `ordered_uv_maps`, never by the map tables' keys, which sort by name.
- `project.rs`, `project_paths.rs`: projects and project-relative paths.
- `profile.rs`, `profile_preset.rs`: the shared profile library (used by
  Bevel and Loop Slice).
- `splat_*.rs`, `volume*.rs`: Gaussian Splats and VDB Volume items.
- `kit_item.rs`: items of a kind this build doesn't know (kept, not
  dropped).
- `kit_drawing.rs`: kit items' ray marched drawings (display state, set
  through `kits/kit_drawings.rs`).
- `background_constraint.rs`, `guides.rs`, `polygon_groups.rs`.

## Testing

`tests/item_*.rs`, `scene_*.rs`, `statistics.rs`, `identity_*.rs`,
`i1_*.rs` / `i2_*.rs` (identity and live history), `project*.rs`,
`splat_items.rs`, `vdb_volumes.rs`, `last_mesh*.rs`, `item_shear.rs`,
`vertex_map_order.rs`.

## Gotchas

- `scene.rs` knows every item kind, so it links to many areas
  ([AREA_DEPENDENCIES.md](../../../../docs/AREA_DEPENDENCIES.md)). Put new
  item-kind logic in its own file, not in `scene.rs`.
- Identities are session-only. They are never written to `.opscene`
  files; saved files use positions.
- Unknown item kinds (from kits or newer builds) must round-trip
  untouched.
- New item channels go in a `*_channels.rs` table
  ([COMMAND_REGISTRY.md](../../../../docs/COMMAND_REGISTRY.md), "How to
  add channels").

## See also

[DATA_MODEL.md](../../../../docs/DATA_MODEL.md) "Scene and items",
[PROJECT_SYSTEM.md](../../../../docs/PROJECT_SYSTEM.md),
[ITEM_SHEAR.md](../../../../docs/ITEM_SHEAR.md).
