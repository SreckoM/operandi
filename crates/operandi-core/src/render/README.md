# `render/`: cameras, lights, environments and render settings (core)

The render-side items and settings: cameras and lights, environments,
backdrops, locators, the Render item's settings, render outputs and post
effects (Bloom, Glare), render passes, light path expressions, photometry
(IES files) and the Physical Sun.

Rendering itself is in [`operandi-cycles`](../../../operandi-cycles/README.md)
and the app's [`render/`](../../../operandi-app/src/render/README.md).

## Start here

- `camera_light.rs` (+ `camera_light_defaults.rs`, `camera_props.rs`):
  camera and light items, every default in one place, and camera
  Properties.
- `motion_blur.rs` (+ `motion_blur_channels.rs`): camera motion blur
  settings and each mesh item's motion steps; defaults cited from Cycles.
- `environment.rs` (+ `environment_channels.rs`): what a ray sees when it
  misses everything.
- `render_settings.rs`: the Render item at the top of the Shader Tree.
- `render_outputs.rs`, `post_effects.rs`, `light_path_expressions.rs`,
  `per_light_outputs.rs`: outputs and image processing.
- `render_passes.rs`: named variants of one scene (colourways, lighting
  setups).
- `backdrop.rs`, `locator.rs`: reference pictures and Group Locators.
- `photometry.rs`, `physical_sun.rs`: IES lights and the sun position.

## Testing

`tests/camera_*.rs`, `light_*.rs`, `environments.rs`, `backdrop*.rs`,
`render_*.rs`, `post_effects.rs`, `group_locators.rs`.

## Gotchas

- Cycles is the source of truth. Don't add fudges to make renders match
  another app; fix only real bugs (units, missing features, colour,
  ignored settings). See [RENDERING.md](../../../../docs/RENDERING.md).
- Backdrops are drawn in the viewport and never rendered.
