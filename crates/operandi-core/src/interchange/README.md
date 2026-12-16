# `interchange/`: import and export formats (core)

General-purpose file formats: OBJ, STL, PLY, glTF/GLB, FBX, Alembic, 3MF,
LWO and LWS, VideoScape GEO, plus SVG, STEP and IGES export. Each is
written from the format's public description (or uses a permissively
licensed reader such as ufbx).

LXO lives in its own area, [`lxo/`](../lxo/README.md). USD is in the
separate [`operandi-usd`](../../../operandi-usd/README.md) crate.

## Start here

- `mod.rs`: the format lists (`ExportFormat`, `IMPORT_EXTENSIONS`),
  `import`, `finish_mesh` (the checks every imported mesh gets) and the
  hooks where USD and kit importers plug in. Real code, not only `mod`
  lines.
- One file per format: `obj.rs` (writing) + `obj_read.rs` (reading, on
  every core: the text is cut into pieces read in parallel;
  `obj_read/flat.rs` reads Import as Static Mesh into flat lists and
  builds packed meshes directly), `stl.rs`, `ply.rs`, `gltf_*.rs`,
  `fbx.rs` / `fbx_write.rs`, `abc.rs`, `threemf.rs` + `zip.rs`,
  `lwo.rs` / `lwo_write.rs`, `lws.rs`, `geo.rs`, `svg.rs`.
- `lwo/lwo3.rs` reads nested FORM SURF records. Follow NNME references from
  the Surface input, since unused nodes can precede the active material.
  `lwo/lwo3/channels.rs` maps static values to OpenPBR. Material group tags
  `LWO3.SURF.v1.<part>` hold the original SURF body after its type ID in
  zero-based numeric order, each part base64-encoded separately. Treat the
  bytes as untrusted. Only `lwo/lwo3/preserve.rs` can return the original
  NODS after checking all nodes. `lwo/lwo3/edit.rs` changes the active
  inputs on a copy and checks the result against the combined shader by
  importing it again. `lwo_write/image.rs` writes a numbered CLIP and an
  independent unnumbered clip inside Image. Its canonical encoding limits
  reuse to validated static UV stills. Numbered clip overrides that differ
  from inline profiles survive separately as LWO3.CLIP.v1.<part> tags.
  `lwo_write/rotation.rs` adds transformed UV sets on the export copy.
  `lwo/lwo3/procedural.rs` checks static node layouts and dependencies.
  These branches use stored defaults in the preview. `lwo/lwo3/routing.rs` rewires the active
  material and collects paths even for unused nodes. Bump temporarily
  uses the preset builder’s height slot, then becomes a Bump layer before
  installation. Explicit format lwo3 otherwise uses
  `lwo_write/modern.rs` for static node surfaces and per-corner normals.
  Extension-only .lwo and LWS companions still use LWO2.
- CAD export: `cad.rs` (shared exact surfaces), `step.rs`, `iges.rs`.

## Adding a format

Add `<format>.rs` here, its `mod` line in `mod.rs` (sorted), its entry in
the format list, a test file next to it (`<format>_tests.rs`) or a case in
`tests.rs`, and a line in [FILE_FORMATS.md](../../../../docs/FILE_FORMATS.md).

## Testing

`tests.rs`, `gltf_scene_tests.rs`, `gltf_write_tests.rs`, `lwo_tests.rs`,
`lws_tests.rs`, `cad_tests.rs`, `obj_read_tests.rs` (the parallel OBJ
reader against the old line-by-line one), `obj_static_tests.rs` (the
direct Static Mesh route against the old one; all unit tests in this
folder):
`cargo test --locked --workspace -- interchange::`.

## Gotchas

- Every imported mesh should go through `finish_mesh` in `mod.rs`. It
  splits keyhole polygons (Operandi meshes never hold them), records
  degenerate polygons and odd edges as notes, and validates the mesh.
- FBX import is converted to Y-up metres by ufbx; other formats convert
  units themselves.
- Alembic keeps mesh points and normals in local space. Its transform
  nodes become items, with non-inheriting branches at the scene root.
- Never copy code from other apps' exporters unless the licence fits and
  is recorded in [DEPENDENCIES.md](../../../../docs/DEPENDENCIES.md).

### Linked LWO3 revisions

`lw_link.rs` tracks the local and file fingerprints separately in versioned item tags. Linked items use original IDs and layer order, with frozen file pivots. `lw_object.rs` checks and patches selected object chunks. `lw_receive.rs` updates an isolated native scene. `lw_stage.rs` retargets only matching load records in a saved LWSC 8 shot. A hard link publishes each fully written sibling without overwriting an existing name. The shot goes last. An interrupted transaction can leave an unused object. Never retry by overwriting the previous revision.
