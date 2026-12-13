# `duplication/`: Duplicate tab, instances and replicators (core)

Everything that makes copies: Mirror, Clone, Array, Radial Array, Lathe,
Duplicate Hierarchy, the transform tools' Duplicate Mode (Ctrl+Shift
drag), mesh instances and Replicators.

## Start here

- `duplicate.rs`: the Duplicate tools and their shared placers (line,
  grid, circle).
- `duplicate_items.rs`, `duplicate_copier.rs`: the item copier (a new item
  per copy, or an instance).
- `duplicate_sweep.rs`: Lathe (Circle placer + Sweep copier).
- `duplicate_transform.rs`: the Transform buttons (Transform Array,
  Radial Array, Scatter).
- `duplicate_hierarchy.rs`: copy an item with all its children.
- `transform_duplicate.rs`: what a Ctrl+Shift drag on a transform handle
  makes.
- `mesh_instance.rs`: an item whose `instance_of` names a mesh item and
  shares its storage.
- `replicator.rs`: virtual copies of a prototype and the shared viewport
  and render expansion path.
- `instance_lod.rs`: each viewport keeps copy centres and distance decisions
  from its evaluated scene. Rig pivots and physics poses can change those
  centres without changing the item list or advancing time.
- `generator.rs`, `push_apart.rs`: generated point sources and overlap
  removal before placement.
- `instance_override.rs`, `instancer_commands.rs`: per-copy edits, Detach
  Selected and the headless command arguments.
- `best_fit.rs`, `merge_instance.rs`: Convert to Instancer support and
  Merge Instance.
- `radial.rs`: analytic face primitives used by the radial tools.

## Testing

- `tests/duplicate_tools.rs`, `duplicate_instances.rs`,
  `duplicate_hierarchy.rs`, `duplicate_transform.rs`, `transform_duplicate.rs`,
  `replicator.rs`, `merge_instance_spec.rs`.
- `scripts/check-fast.sh duplicate`.

## Gotchas

- Instances share mesh storage with their source. Editing the source
  edits every instance; an edit "on the instance" has to be decided on
  purpose (DATA_MODEL.md "Shared and packed storage").
