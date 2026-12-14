# `nodes/`: node materials and the node view (core)

Node graphs as a shader-tree layer (the Node Material layer), the shared
node-graph JSON format, and the data behind the Node View panel: a
Material Group drawn as boxes and wires that can be edited.

## Start here

- `node_graph.rs`: node graphs for the Node Material layer.
- `node_material.rs`: that layer in the shader tree.
- `node_graph_reader.rs`: the shared `operandi-node-graph` JSON (written
  by an outside exporter in `tools/blender-export/`).
- `node_view.rs`, `node_view_board.rs`: node editing, and a Material
  Group's layers as boxes and wires.
- `node_view_commands.rs`: every node-view gesture as a command line.
- `node_view_settings.rs`: which texture-layer settings a wire can drive.
- `graph_model.rs` (with `graph_keys.rs`, `graph_types.rs`,
  `graph_components.rs` for component wires): the shared
  node graph model every domain builds its graph from
  (docs/design/node-graph, page 02): keys, node roles, port maps, typed
  ports and the refusal checks. Plain data, no UI.
- `graph_view.rs`: a node graph's surface as viewport channels.

## Testing

Unit tests in this folder (`*_tests.rs`): `cargo test --locked --workspace -- nodes::`
(the graph model alone: `-- graph_model::`).

## See also

[NODE_EDITING_PLAN.md](../../../../docs/NODE_EDITING_PLAN.md),
[MATERIALX_GRAPHS.md](../../../../docs/MATERIALX_GRAPHS.md). The panels are
in the app's [`nodes/`](../../../operandi-app/src/nodes/README.md).
