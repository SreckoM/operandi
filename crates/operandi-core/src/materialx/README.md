# `materialx/`: MaterialX graphs (core)

Operandi's own MaterialX reader and writer (no MaterialX C++ library),
with the node definitions it needs bundled. MaterialX is the saved master
copy of a material: the shader tree has a MaterialX form, and graphs the
tree can't show as layers are kept whole.

The owner file is `../materialx.rs` (module list and top-level entry
points). The bundled `.mtlx` library files are in
`crates/operandi-core/materialx/` (Apache-2.0).

## Start here

- `doc.rs`, `write.rs`: a MaterialX document as plain data, and back to
  text.
- `import.rs`, `export.rs`: `.mtlx` import (surface shader → OpenPBR
  inputs) and export (a Material Group → `open_pbr_surface`).
- `tree.rs`, `tree_library.rs`, `tree_standard.rs`: the shader tree's
  MaterialX form, its `operandi_*` node definitions, and the same as
  standard MaterialX.
- `graph.rs`, `saved.rs`: graphs kept whole, and what a scene file saves.
- `cycles.rs`: MaterialX graphs translated to Cycles nodes.
- `view.rs`: a graph as boxes and links for the Node View panel.
- `colour.rs`, `stdlib.rs`, `library_probe.rs`: colour spaces, the
  bundled library, an opt-in probe.

## Testing

Unit tests in this folder: `tests.rs` (MX-T1..T4 and the round trip),
`cycles_tests.rs`, `tree_tests.rs`, `tree_library_tests.rs` (checks the
library against the tree's own sums with a small evaluator),
`tree_standard_tests.rs`. Run `cargo test --locked --workspace -- materialx::`.

## Gotchas

- Every colour becomes linear Rec.709, Operandi's working space.
- A vector2 `geompropvalue` with a literal name can drive an image's
  named UV locator through `place2d`. Single-image sockets keep both
  address modes on import. The Cycles graph path approximates differing
  wrap modes and UV sets and reports these cases. The material channel
  baker uses `cycles::translate_with_images` to recover the source
  settings for direct top-level stills without changing the render graph.
- `import/luma.rs` recognises a named UV image read as Rec.709 luminance
  for metalness and roughness, including a literal opacity over a constant.
  It also recognises power 2.2 on a raw fourth component. A direct
  alpha extract ignores the RGB profile, including sRGB. The Base Color
  mix uses the alpha of the same RGBA node multiplied by a literal opacity.
  A packed RGB scalar can mix over a constant using the fourth component
  of the same named RGBA sample, either raw or with the standard piecewise
  sRGB curve applied after filtering. The weight accepts a literal
  opacity multiplier. These become PackedLinear and
  PackedSrgb image alpha settings. Other masks and altered transfer curves
  keep the complete graph.
  On a Reset axis an unmasked scalar image default supplies the outside value
  before component extraction and alpha power. A faded layer can use
  that value only if it matches the background of the mix. Connected
  defaults and unsupported placements require a renderer bake.
  A direct tangent normal with Reset has a flat encoded outside default
  of (0.5, 0.5, 1). Other outside normals stay in the graph.
- Named EXR and HDR colour pictures default to linear. An explicit
  sRGB colour override uses a gamma approximation after sampling in the
  image layer. A stored MaterialX graph decodes sRGB before filtering.
  `import/relief.rs` uses the same shape for bump over an optional normal
  map and keeps displacement at zero. Other coefficients, connected
  weights and additional placement controls keep the whole graph.
- Changing a tree node's maths means changing `tree_library.rs` too; its
  tests compare the two.

## See also

[MATERIALX_GRAPHS.md](../../../../docs/MATERIALX_GRAPHS.md).
