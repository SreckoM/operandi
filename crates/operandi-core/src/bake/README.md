# `bake/`: texture bakes from geometry (core)

Bakes a mesh's own geometry into its UV layout (for example Curvature:
edges light, cavities dark) and pads UV islands so filtering and mip-maps
don't pull in the background colour.

## Start here

- `mod.rs`: the bake entry points and the list of bake kinds. Unusually,
  the real code is in `mod.rs` here, not only `mod` lines.
- `curvature.rs`: curvature by rays.
- `bvh.rs`: the small bounding volume hierarchy the rays use.
- `padding.rs` handles UV padding (dilation) for any texture. The fallible
  path lets a background material bake stop during a pass. A cancelled
  apply must discard its private output.
- `tests.rs`: this area's unit tests.

## How it fits

The bake commands are registered in
`command_registry/commands/remesh_bake.rs`. The app's
[`render/`](../../../operandi-app/src/render/README.md) area runs them and
saves the images. Renderer-based bakes (through Cycles) are not here.

## Testing

`scripts/check-fast.sh bake`, or `cargo test --locked --workspace -- bake::`.

## Gotchas

- Bakes read the mesh's UVs. A mesh without a UV map has nothing to bake
  into, so check that case when you add a bake kind.
