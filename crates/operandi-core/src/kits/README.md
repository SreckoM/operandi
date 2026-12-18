# `kits/`: optional add-ons (core)

Kits are add-ons installed into the user's Kits folder and turned on in
Kit Manager. This area reads the `kit.toml` manifest, installs kits, and
runs what they add: importers (kit API 1), commands and Mesh Stack ops
(kit API 2), and outside renderers (kit API 3). Kits run as helper
programs in their own process; Operandi never loads their code.

The app side (commands, Kit Manager, Kits menu, panels) is in
[`operandi-app/src/kits/`](../../../operandi-app/src/kits/README.md).

## Start here

- `kit_manifest.rs`: parsing and checking `kit.toml`.
- `kit_folder.rs`: finding installed kits, on/off state, installing from a
  zip or folder.
- `kit_import.rs` (+ `kit_progress.rs`, `kit_structure.rs`): importers and
  helper protocol 1.
- `kit_commands.rs`, `kit_meshop.rs`, `kit_panel.rs`, `kit_fields.rs`:
  kit API 2 (commands, mesh ops, panels and their values).
- `kit_drawings.rs`: kit items drawn as ray marched surfaces
  (`operandi.kit_draw`, whose kit owns the item; shader problems).
- `kit_render.rs`, `render_snapshot.rs` ("ORS"), `kit_live.rs`,
  `live_delta.rs`, `render_renderer.rs`: kit renderers and helper
  protocol 2.
- `kit_reference.rs`: reading reference-style kit folders and printing a
  port report (`operandi.kit.check`).

## Testing

`tests/kits.rs`, `kit_commands.rs`, `kit_packages.rs`, `kit_reference.rs`,
`kit_renderers.rs`, `kit_live.rs`, `kit_reach.rs`, `taz_kits.rs`.

## Gotchas

- The protocols are versioned contracts with outside programs. Additions
  must keep older helpers working (see how `kit_progress.rs` is an
  optional addition to protocol 1).
- Foundry's own kits stay off-limits. A third-party kit's code may be
  reused only when its licence is GPL-compatible or its author brings it.

## See also

[KITS.md](../../../../docs/KITS.md) (the contract) and the user guide's
`kits/` pages.

API 4 worker manifest preflight lives in `kit_contract.rs`. The installed-kit
loader still uses `kit_manifest.rs` for API 1–3.


API 4 package validation, dependency locks and private staging live in
`kit_worker_package.rs`. The older loaders get only the package's metadata
and never register its worker callbacks.

`kit_meshop_bulk.rs`
owns the API 4 position batch, validation and registration lifetime. Its
runner is supplied by the binding for the enabled worker.
