# `render/`: rendering, preview, cameras, lights and environments (app)

The app's render side: Render Viewport (Cycles stills), the progressive
Preview window (F8), the Render Passes panel, render outputs and EXR
saves, Image Processing (Bloom, Glare), bake dialogs, camera and light
items in the view and Properties, environments and HDRIs, backdrops,
Constrain to Background, and live viewport rendering.

Core data: [`render/`](../../../operandi-core/src/render/README.md). The
renderer: [`operandi-cycles`](../../../operandi-cycles/README.md).

## Start here

- `render_ui.rs`: Render > Render Viewport; `render_finish.rs`: the
  render thread's work around the renderer (helper render, background,
  output cache, saving); `render_motion.rs`: scene states across the
  shutter for motion blur; `camera_motion_ui.rs`: the Motion Blur rows
  (camera) and a mesh item's Render section.
- `preview.rs`, `preview_ui.rs`: the Preview window; `preview_kit.rs`:
  the Preview drawing with a kit's live renderer (Storm, other Hydra
  renderers).
- `render_passes_ui.rs`, `pass_group_tree_ui.rs`, `render_item_ui.rs`,
  `post_effects_ui.rs`, `exr_multilayer.rs`, `lpe_rows.rs`.
- `camera_light_ui.rs` (+ `camera_light_handles.rs`, `camera_props_ui.rs`,
  `light_tier2_ui.rs`, `light_tier3_ui.rs`): cameras and lights.
- `item_icons.rs`: shared type icons for scene rows and the Add Item browser.
- `environment_ui.rs`, `environment_preset_ui.rs`, `backdrop_ui.rs`,
  `background_ui.rs`.
- `bake_dialogs.rs`: Atlas Unwrap, Bake Curvature, Bake Thickness, Pad
  Texture.
- `cycles_view.rs`: live Cycles in one Perspective view, using the Preview
  worker and raster depth. Camera changes reuse the prepared mesh export and
  render at reduced resolution until the view settles.
- `cycles_view_settings.rs`: the viewport's saved quality controls and
  Fast/Full presets. Texture-cap changes reload textures in the Cycles session.
- `storm_view.rs`: Storm shading mode (only offered with the Hydra kit).

## Testing

`*_tests.rs` here. Some write pictures to compare by eye
(`picture_capture_tests.rs`, `usd_render_tests.rs`,
`viewport_transparency_capture_tests.rs`); read their headers for how
to run them. Cycles tests need the `cycles` feature, which only the Mac
merge check and the nightly build.

## Gotchas

- Cycles is the source of truth for how a render looks (RENDERING.md).
- Storm shadows can't work on Metal; that's a known limit, not a bug.
