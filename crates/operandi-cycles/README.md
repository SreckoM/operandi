# operandi-cycles

Final renders through the Cycles path tracer (Apache-2.0), used as a C++
library behind a small C interface. The Rust side syncs the scene into a
kept Cycles session (meshes in local space, instanced by key, materials
from the shader tree) and streams progressive renders back.

## Layout

- `cycles/operandi_cycles.h` and `.cpp`: the C interface and its C++
  implementation. `cycles/patches/` holds our patches to Cycles.
- `src/lib.rs`: the Rust side (scene hand-off, sessions, the C structs).
- `src/outputs.rs`: render outputs and passes.
- `src/motion_samples.rs`: motion blur samples (scene states across the
  shutter) attached to meshes and the camera.
- `src/snapshot.rs`: the render snapshot ("ORS") for renderer kits.
- `src/surface_export.rs`: one item's polygons as render meshes, grouped by shader tree surface.
- `src/kit_renderer.rs`, `kit_outputs.rs`: outside renderers through kits.
- `src/*_tests.rs`: render tests (they need the `cycles` feature).

## Building

Cycles is built at a pinned commit by `scripts/build-cycles.sh` into
`liboperandi_cycles`. The `cycles` feature links it; without the feature
the crate still builds and `render` reports that Cycles isn't included.
Cloud CI doesn't build with Cycles; the Mac merge check and the nightly
do.

## Gotchas

- **The C structs are versioned.** Change anything in `operandi_cycles.h`
  (a struct, enum value or function) and bump `OC_ABI_VERSION` there and
  in `src/lib.rs`, then rerun `scripts/build-cycles.sh`. The app compares
  versions and struct sizes before its first render.
- Cycles is the source of truth for how things look. Fix real bugs, don't
  add look-alike fudges ([RENDERING.md](../../docs/RENDERING.md)).

See also [RELEASE_BUILDS.md](../../docs/RELEASE_BUILDS.md).
