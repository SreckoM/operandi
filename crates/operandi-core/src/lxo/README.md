# `lxo/`: LXO scene import and export (core)

Reads and writes the `.lxo` scene format and reads `.lxp` material
presets, written from public format descriptions and behaviour specs.
Import covers modelling content (meshes, polygons, maps, tags), plus
animation, rigs, cameras, lights, user channels, schematic pages and static
surface materials from newer scenes.
Export writes the minimal "LXE" profile Operandi reads back.

## Start here

- `mod.rs`: the import entry point, the `Error` type (a category plus a
  byte offset) and the safety `Limits` (`MAX_LXO_BYTES`, point and corner
  caps) with the `Control` that charges work against them.
- `decode.rs`: chunk and value decoding (the raw bytes).
- `phase1.rs`: modelling content (meshes, points, polygons, maps).
- `convert.rs`: turns decoded chunks into an Operandi `Scene` and
  validates it.
- `anim_import.rs`, `envelope.rs`, `actions.rs`: keys, envelopes, action
  layers.
- `channel_set_import.rs`: channel sets (spec lxo-channel-sets).
- `render_pass_import.rs`: render pass groups into the Render Passes
  (#1012, provisional RP-Q14). Planned before the scene conversion
  consumes the items, added after; material values are found by
  rebuilding the material with the pass's values.
- `acs3_rig_read.rs` reads ACS3 rigs (modules, guide places, panels);
  `acs3_import.rs` maps them module by module onto Auto Rig and drops
  the rig's own items before the scene conversion (spec lxo-acs3-rigs).
  Both scene readers call it. The legacy branch in `mod.rs` also takes
  format 4.1 character presets (`LXPR`) and uses their saved mesh-to-rig
  associations to rebuild skins and rigid attachments.
- `rig_import.rs`, `user_channels.rs`, `cameras_lights.rs`,
  `schematic_import.rs`: the rest of the scene.
- `export.rs` (+ `export/tests.rs`) and `lxe.rs`: export and its read-back
  profile.
- `shading_import.rs`: static surface layers under Render, built from the
  scene's item links. It shares channel conversion with material presets.
  Texture layers stay outside this step; `build` also returns which
  layer each Modo item became, for render passes.
- `preset_items.rs`: `.lxp` presets for the material converter.
- `metadata.rs`, `q001.rs`, `wire.rs`: small fixed byte profiles.

## Testing

- `tests/lxo*.rs` (about 15 files: old formats, legacy scenes, budgets,
  animation, resource safety) and `lxp_local_presets.rs`.
- `cargo test --locked --workspace -- lxo` runs them.
- Some tests read a local corpus of real files and are skipped without it.

## Gotchas

- **Untrusted input.** Every size read from a file is checked against
  `Limits` before anything is allocated (`Control::charge`). Keep that
  pattern for any new chunk; a damaged file must give an error, never a
  panic or a huge allocation.
- Imported meshes go through keyhole splitting like every importer.
- Clean room: this code comes from format descriptions and specs, never
  from looking inside another program. See
  [CLEAN_ROOM.md](../../../../docs/CLEAN_ROOM.md).
