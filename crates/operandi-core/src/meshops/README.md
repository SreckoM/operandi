# `meshops/`: the Mesh Stack and the evaluation graph (core)

The Mesh Stack is a procedural list of operations on a mesh item:
primitives, modelling ops, selection ops, deformers, UV and vertex-map
ops, Python ops and kit ops. Each op re-runs on its input when anything
upstream changes. This folder also holds the evaluation graph that turns
the saved scene into what gets drawn and rendered.

The biggest area in core (about 90 files), but most files are one op
each and look alike, so it is easier than it looks.

## Start here

- `meshop_types.rs`: **read this first.** The op type table. One `OpDef`
  entry per op type says its saved id, label, browser folder, Selection
  input, values and form fields, linked items and how to run it. Most ops
  are a plain struct implementing `TypedOp`, wrapped by `Typed`, which
  turns saved JSON into the struct and refuses unknown names in one place.
- `mesh_stack.rs`: the stack itself (rows, enable, order, running it).
- `mesh_stack_editor.rs`: Mesh Stack commands on the editor (add, delete,
  move, set values, Freeze); `mesh_stack_row_scripts.rs` turns the
  `selop.*` and `meshop.falloff*` script commands into commands.
- `mesh_stack_builtin.rs`, `mesh_stack_tools.rs`, `mesh_stack_deform.rs`,
  `mesh_stack_items.rs`: groups of built-in ops (direct tools as ops,
  Deform tools, Boolean and Merge Meshes).
- `meshop_<name>.rs`: one op each. `meshop_*_common.rs` hold what a
  family shares (deformers, curves, cutters, vertex maps).
- `meshop_selection.rs`, `meshop_selection_items.rs`,
  `mesh_stack_selection.rs`: selection ops, selection items, and
  selecting on a stack's result.
- `meshop_tool_chain.rs`, `meshop_tool_pipe.rs`: falloffs and tool-pipe
  steps (Symmetry, Work Plane) inside a stack.
- `evaluate.rs`, `eval_graph.rs`, `eval_build.rs`, `eval_state.rs`: the
  evaluated scene and the graph of who reads whom.
- `eval_drivers.rs`, `eval_driver_nodes.rs`: API 4 driver and constraint
  batches, their sampled results, and typed Schematic wiring.
- `meshop_python.rs` (+ `_data.rs`, `python_presets/`), `script_mesh.rs`:
  Python Mesh Op and bulk mesh data for scripts.
- `primitive_ops.rs`, `procedural.rs`, `generator_ops.rs`: primitive ops,
  procedural textures, generators.
- `splat_stack.rs`, `volume_stack.rs`: deformers on Gaussian Splats and
  VDB Volumes.
- `meshop_screw.rs` + `screw_*.rs` + `screw_catalog.json`: the Screw op.

## Adding an op

One new `meshop_<name>.rs` with a `TypedOp` struct, one entry in the type
table (`meshop_types.rs`), and one sorted `mod` line in `mod.rs`. Nothing
else in the stack changes. Add a test file in `tests/` and a guide page.

## Testing

- `tests/mesh_stack_*.rs` (including `mesh_stack_stress.rs`, one of the
  slowest tests), `meshop_*.rs` (one per op or batch), `eval_*.rs`,
  `generator_ops.rs`.
- `cargo test --locked --workspace -- meshop_` runs the op tests.

## Gotchas

- The type table is process-wide, because a scene's ops are read before
  any editor exists. An op type that isn't registered yet loads as a
  placeholder that keeps its data, and runs once a kit registers it. Never
  drop unknown ops' data.
- `OpDef::input_scope` declares what `links` and `scene_reads` can read.
  Typed ops get the values-only scope. An op that expands links through the
  item hierarchy also depends on the item list. The runtime tracks linked
  stack results, time, selections and falloffs as it resolves them. Keep the
  default live scope for callbacks that read outside the document, such as
  a kit worker's revision.
- A deformer op only moves points; it never changes topology.
- Tool Chain falloffs are read in the mesh item's own space, falloff
  item placement included (FLS-01/02): never feed the mesh's world
  matrix into a falloff, or moving the item re-runs its stack. The
  viewport draws them through `Scene::falloff_to_world`. Scenes older
  than native version 110 read them in the world; opening one re-places
  each linked falloff (`meshop_falloff_item_space.rs`, before the Falloff
  steps are retired). Never make that run on version 110 scenes.
- Saved type ids follow the reference name map (TYPE-IDS); ids marked
  "Operandi's own id" are ours. Never rename a saved id without a
  file-version step.
- The app's Properties rows for ops are drawn from the `OpDef` fields, so
  a new op usually needs no app code.

## See also

[MESH_STACK.md](../../../../docs/MESH_STACK.md), and
`docs/design/EVAL-GRAPH-PROPOSAL.md`.
