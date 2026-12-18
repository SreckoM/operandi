# `graphics/`: GPU drawing (app)

Everything the 3D view draws on the graphics card with wgpu: meshes and
wireframes, subdivision surfaces as GPU patches, image layers per pixel,
the grid, environments, backdrops, matcaps, item outlines, Gaussian
Splats, VDB Volumes and Storm (Hydra) pictures. Also speed and memory
watching.

## Start here

- `gpu_scene.rs`: meshes kept on the graphics card. Each visible item's
  polygons and wireframe are built once and patched when they change. The
  biggest file in the app; start with its header comment. Its
  `gpu_scene/diffuse.rs` assigns opaque single-tag fills a material row.
  The fill draw selects that row through its first instance, so changing
  the colour keeps the geometry generation and vertex layout.
- `gpu.rs`: the viewport's offscreen resources and render passes.
- `viewport_lighting.rs` and `viewport_lighting.wgsl`: the Advanced view's
  direct-light table and shading. `viewport_shadows.rs` fits the directional
  splits and local-light projections drawn by `gpu/advanced_shadows.rs`.
  The card watch budgets the shared depth array before planning mesh stand-ins.
-   `gpu/screen_reflections.rs` captures the opaque color and depth for
  optional screen-space reflections. The material shader uses these
  samples for visible hits, and the snapshot yields to mesh residency.
- `gpu/view_colour.rs` and `gpu/view_colour.wgsl`: each Advanced view's
  Color Space (sRGB, Linear, OCIO). OCIO's display transform is baked once
  with the `ocio` crate into a table in the scene group; it is optional
  shading, so it yields to mesh residency like the snapshot above.
- `subd_gpu.rs`: subdivision drawn as patches
  ([SUBD_GPU_DESIGN.md](../../../../docs/SUBD_GPU_DESIGN.md)).
- `material_gpu.rs`: image layers per pixel, from the shader tree's WGSL.
- `gpu_arena.rs`, `gpu_chunks.rs`, `gpu_memory.rs`: packing small items,
  splitting big buffers, and the graphics memory watch. Under pressure
  `budget_depth.rs` reads one coarse level of each viewport's depth
  asynchronously. `budget_visibility.rs` combines views for eviction and
  readmission. The driver reports process usage. The viewport counts its
  resident meshes separately to estimate what boxing can release. A final
  Cycles render announces its GPU after its kernels load and before it uploads
  the scene. If it shares the viewport card, it reserves its estimated peak against the
  headroom below the 85% render reservation mark. Each paused view keeps its last color
  texture and releases mesh lists only to cover the shortfall (`gpu/render_stills.rs`). On resume
  the current edit bypasses the queue. Visible parts and other meshes edited
  during the pause have priority. A return is complete when the view has
  drawn the mesh, which can be a frame after the planner admits it. Pending
  uploads reserve their estimated bytes. A batch member without an individual
  draw list cannot block later batches. The log’s “other” figure is the
  driver reading minus held mesh lists. Vulkan reports heap totals, so that
  remainder has no per-resource breakdown.
- `draw_calls.rs`: counts mesh draw calls for speed probes (test builds
  only; `ViewportGpu::draw_calls`).
- `display_shading` lives in [`materials/`](../materials/README.md); the
  per-style colour formula is there.
- `environment_gpu.rs`, `backdrop_gpu.rs`, `grid.rs` (+ `grid.wgsl`),
  `matcap.rs`, `item_outline_gpu.rs`, `outline.rs`.
- `splat_*.rs`, `volume_*.rs`, `item_kinds_gpu.rs`: non-mesh items, read
  in the background.
- `kit_raymarch_gpu.rs` (+ `kit_raymarch_tests.rs`): kit items a kit draws
  as ray marched surfaces from its own WGSL (`operandi.kit_draw`).
- `storm_gpu.rs`: Storm and Cycles pictures in a view. Storm supplies depth and Cycles uses raster depth.
- `frame_stats.rs`: Window > Frame Time and scripted timing.

## Testing

`drawing_equivalence_tests.rs` (fast paths draw the same picture),
`drag_patch_tests.rs`, `subd_gpu_tests.rs`, `material_gpu_tests.rs`
(viewport vs the shader-tree evaluator), `small_patches_tests.rs`,
`heavy_mesh_frames_tests.rs`, `list_release_tests.rs`,
`shared_geometry_tests.rs`, plus splat and
volume draw tests. The `gpu_chunks` tests are among the slowest.

## Gotchas

- **Update only what changed.** Drags patch points in place; selection
  changes patch only the polygons whose state changed. A change that
  rebuilds whole buffers per frame will fail the speed guard
  (`tools/tool_speed_guard_tests.rs`).
- Draw overlays on the GPU, not with CPU hidden-line tests.
- **Big meshes are in their own space.** A mesh of `OWN_SPACE_POLYGONS`
  or more (gpu_scene.rs) is built once at the identity and drawn through
  each item's placement; Mesh Instances and copies that share the mesh
  share the build and the card's buffers (`shared_geometry_tests.rs`).
  Smaller items are built at their places. Don't assume an item's cached
  points are world points: go through `ItemGeometry::built` and the
  placement the cache returns.
- **A fill may be indexed, whatever the mesh's size.** A mesh nobody is
  editing stores distinct corners and corner numbers
  (`ItemGeometry::indices`; on the card `gpu_arena::Store::Indexed` for a
  big mesh, `Store::SharedIndexed` in the shared buffers for a small
  one); `fill.len()` is then not its triangle
  count (use `fill_corners()`), and it has no per-polygon blocks, so its
  first edit builds it again as plain triangles. A fill past
  `INDEXED_PIECE` corners is indexed in pieces (`index_pieces`), each
  piece's numbers counted from its own first corner.
- **A mesh nobody edits, and a big one being edited, keeps its wire one
  record per stroke.** From `LIGHT_WIRE_POLYGONS` (not being edited) or
  `OWN_SPACE_POLYGONS` polygons (being edited; gpu_scene.rs `per_stroke`),
  `ItemGeometry::strokes` holds one `EdgeVertex` per stroke instead of six
  in `edges`. A big mesh being edited also keeps each polygon's block of
  records (`edge_ranges`), which an edit rewrites in place, on the card as
  40-byte instanced records. For a mesh nobody edits, on the card it is a
  table of its distinct stroke ends (after a small table of its styles,
  colour and width) plus a 12-byte record per stroke naming two of them,
  its style, whether the fade keeps it, and coarse side normals for
  Topology Mode; drawn as six plain vertices a stroke whose vertex stage
  reads both lists (wire_pull.rs, `vs_pull*` in gpu.rs). Where the vertex
  stage can't read lists, the table doesn't fit one binding, or the wire
  has more than `STYLES_MOST` styles, 40-byte records drawn as six-corner
  instances (`vs_stroke*`). Such an item has no
  `edge_ranges`, so an edit builds it again. The picture must match the
  six-corner wire exactly (`wire_kept_per_stroke_makes_the_same_pictures`).
- **An edit keeps a big mesh's clusters** (gpu_scene.rs
  `ItemGeometry::keep_clusters`). The clusters the rewritten blocks fall
  in are measured again (`FillCull::remeasure`, `WireCull::remeasure`),
  and the card's copies of never-fading strokes are rewritten or, when
  their number changed, sent again (gpu.rs `rewire`), so a mesh being
  edited is culled like one at rest.
- **A giant mesh is built behind the frames** (`build_behind.rs`,
  gpu_scene.rs `Resident::built_behind`). From `BEHIND_POLYGONS` a mesh
  that has to be built is built on a thread of its own, one at a time,
  while the frames go on: `item_patched` gives `None` (the view draws a
  waiting box) or the geometry the item had, and a later frame takes the
  build. A build is kept even if the item changed meanwhile: the change
  is patched into it when it is an edit, else it shows until the next
  build is there. Frames that must show everything (tests, picture
  captures: `Fill::waits` is false) still build in the frame.
  A giant mesh in the light form is also made ready to edit this way
  (`Resident::made_ready`): when the selection goes to a component mode
  and it is the active mesh, the form edits patch is built behind the
  frames, once, so the first click or drag is a patch.
- **Big meshes out of view aren't drawn** (`viewport/out_of_view.rs`):
  the view's `WorldDraw` lists them as `LookGroup::Hidden`, so every pass
  skips them. A new pass that must reach beyond the view (as shadows do)
  needs its own rule there.
- `gpu_scene/triangle_counts.rs` caches the HUD total and the memory
  watch's plain-mesh weights. A mesh finishing a build, leaving a shared
  pool or being forgotten can change the counts between scene edits.
- The real Apple GPU is only exercised by the Mac merge check; cloud CI
  runs without one.
