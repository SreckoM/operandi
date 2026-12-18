<!-- help-ids: ; template: concept ; since: 0.1.0 -->
# Drawing kit items as surfaces

A kit item (see [Item kinds](items.md)) draws in the 3D view as its box.
A kit can draw it as a surface instead: it gives Operandi a small WGSL
shader that answers "how far is this point from the surface", and the view
sphere traces it for every pixel of the item. This is how a signed
distance field modeller shows its shapes live, without making polygons.

The surface is a real part of the view. Meshes, the grid and other kit
items cover it and are covered by it correctly, it is shaded like a mesh
in the view's solid style, and it moves with the item's transform.

## From Python

```python
import operandi

SHADER = """
fn kit_map(p: vec3<f32>) -> vec4<f32> {
  // distance, then linear red, green, blue
  return vec4<f32>(length(p) - kit_params[0].x, 0.9, 0.3, 0.1);
}
fn kit_dist(p: vec3<f32>) -> f32 { return kit_map(p).x; }
"""

# The whole drawing: shader, numbers, and the box that is marched.
operandi.kit_draw(item, SHADER, [0.5, 0, 0, 0], ((-1, -1, -1), (1, 1, 1)),
                  hide_box=True)

# Only new numbers: no recompile, cheap enough for every drag step.
operandi.kit_draw(item, params=[0.8, 0, 0, 0])

# Stop drawing the surface.
operandi.kit_draw(item)

# The shader's compile problem, or None.
print(operandi.kit_draw_status(item))
```

- `item` is one of the kit's own items. Another kit's item is refused.
- `shader` defines `kit_map(p) -> vec4<f32>` (the distance, then the
  colour as linear RGB) and `kit_dist(p) -> f32` (the distance alone,
  used while marching and for normals). `p` is in the item's own space.
  It reads its numbers from `kit_params`, an `array<vec4<f32>>`. Names
  that start with `op_` belong to Operandi.
- `params` are the numbers, a multiple of 4 (one `vec4` each).
- `bounds` is the box, in the item's space, that is marched. Keep it
  tight: pixels outside it cost nothing.
- `hide_box` leaves out the item's box while the item isn't selected.
  A selected item always shows its box.

A drawing is display state. It is not an undo step, it is never saved,
and it is gone when the kit is turned off or the scene closes. A kit
sends it again when it starts, usually from an `operandi.every` timer
that watches its items.

A shader that isn't valid WGSL draws nothing. Operandi checks it before
the graphics card sees it, and `kit_draw_status` answers the message once
the view has tried to draw it.

## Speed

Each pixel of the box runs `kit_dist` up to 256 times, so keep it lean:

- Put the structure (which shapes, which operations) in the shader text
  and every number that can change in `params`. A drag then sends only
  params and never recompiles. Operandi keeps compiled shaders by their
  text, so sending the same text again is cheap too.
- Skip far-away parts with a bounding sphere test before evaluating them.

With **Kit Surfaces at Half Resolution While Moving** (Preferences >
Display > Viewport, on by default), a kit surface draws every other pixel
while the view is navigated or its drawing changes, and sharpens 120 ms
after it rests.

## Not yet

- Clicking the surface doesn't pick the item: the item is picked by its
  box, as before. Select it in the Items list or click its box.
- The selected item isn't tinted or outlined.
