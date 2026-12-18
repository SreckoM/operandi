# Icon studio

Rendered UI icons: small 3D scenes modelled in Operandi and rendered with
Cycles, so every icon made this way shares one camera, one light rig and one
set of materials. It is a tool for **new** icons. The existing icons come
from the vector generator in `tools/operandi-icons` and are approved as they
are; nothing here redraws them.

## What's here

| Path | What it is |
| --- | --- |
| `studio.opscene` | The studio: camera, key light, sky and shared materials. No geometry. |
| `icons/<slug>.opscene` | One icon scene each: a copy of the studio with geometry added. |
| `../../scripts/render-icons.sh` | Renders every icon and the contact sheet. |

Code: the developer-tool crate `crates/operandi-icon-studio` (the app
doesn't depend on it): `src/studio.rs` (the studio and how icon scenes are
rendered through it) and `src/main.rs` (the `operandi-icon-studio` command:
the Cycles renders, outline and contact sheet). The app ships only the
finished PNGs.

## Satin silver

Use `satin-silver.opscene` as the starting scene for matching artwork.
It preserves the approved camera, key, sky and satin material for the Create
primitives and the shared Transform, Move, Rotate and Scale row. Transform
uses the medium-weight ring with a square center. Keep the subject
tagged Clay. The individual scenes in `icons/` store the framing.

Create → Draw uses the same satin studio. Tag new faces `Mesh Ice`, curve
strokes `Curve Ice`, and control points `Ivory`. Both ice materials share a
color but can be edited independently. Use the same artwork on normal and
active buttons. The theme supplies the active background (UIC-23).

Create → Edit, Merge, Align and Measure also use the satin studio.
The two clipboard icons share a silhouette. Paste uses a down arrow and
Paste Tool uses a pointer beside the new mesh. Merge and Unmerge reverse
the arrows and change the gap between the cubes to stay distinct in grayscale.
For these eleven scenes, the studio draws the visible contours and sharp
folds in charcoal at 60% opacity, 0.5 logical px wide. Keep the pieces in
separate depth layers so a foreground object hides the edges behind it.
The sidebar uses the same artwork wherever these commands share an icon.

`scripts/render-icons.sh` selects this rig for the filenames listed in
`satin-studios.txt`. Add matching new icons there. It skips the automatic outer outline and
installs the same PNGs in both theme folders. A mixed run produces
`contact-sheet-satin.png` alongside the standard sheet. For a new study,
pass `--studio tools/icon-studio/satin-silver.opscene --no-outline` to
the studio binary. Check the result at 32 px on both toolbar backgrounds.

### Item list icons

The `item-list-*` scenes use the satin rig without outlines. Leaf marks
effectors, Violet marks procedural items, Coral marks muscles and Warm
marks light details. Blue and Grey / Mid support the folder and falloff.
The render script also installs native 14 and 28 px renders for compact
rows (UIC-139). To regenerate this set alone, run
`scripts/render-icons.sh --install --samples 512 tools/icon-studio/icons/item-list-*.opscene`.
See [the approved list preview](item-list-preview.png).

### Draw edge widths

Arc, Curve, Bézier, B-Spline and Sketch have a charcoal edge inside the
blue stroke. It scales from 0.5 px at 32 px to 0.25 px at 16 px.
Draw Patch uses the same scaled edge only on the outer perimeter, leaving
the inner grid blue.
Tube uses a 0.85 px wireframe, Pen has a 0.85 px inside edge connecting
the points, and Solid Sketch has a 0.5 px inside edge with no interior wires.

For fixed widths, the studio looks for `icons/<size>/<slug>.opscene` at
each logical size before using `icons/<slug>.opscene`. Edit the 16, 20 and
24 px variants alongside the 32 px base. Render the base file as usual.
The app shares one PNG per physical size, so 16 px at 2× uses the same
32 px artwork as 32 px at 1×. Both theme sets use the same files (UIC-23).

## The studio

- **Camera:** orthographic, looking down the (1, 1, 1) diagonal at the
  origin: the generator's 30° isometric view. Its frame is sized so a 1 m
  cube centred on the origin fills the picture as the generator's unit cube
  fills its 32 px canvas. Keep every icon's silhouette within that cube's
  (a round subject can be a little bigger, as `prim-sphere` is); the margin
  left is for the outline.
- **Light:** one strong directional key from above and a little to the left,
  with crisp shadows, plus a dim, slightly cool 4-colour sky for fill. A clay
  cube's top, left and right faces come out light, mid and dark.
- **Materials:** picked by polygon tag (Polygon ▸ Set Material, or the tag
  field), in the generator's palette:

  | Tag | Colour | Means |
  | --- | --- | --- |
  | `Clay` (and untagged) | light grey | the subject |
  | `Selected` | yellow-orange `#FFD470` | selected, always |
  | `New` | cyan `#56B4D3` | new geometry |
  | `Axis X`, `Axis Y`, `Axis Z` | red, green, blue | X/Y/Z |
  | `Glow` | warm white `#FFE4A0`, glowing | lit things: lights, lamps |
  | `Ink` | dark `#263442` | small dark details |

  Any other tag renders as Clay, and the renderer warns about it.
- **Render settings:** transparent background, 512 samples, no denoising.

## Making a new icon

1. Open `tools/icon-studio/studio.opscene` in Operandi and **File ▸ Save As**
   `tools/icon-studio/icons/<slug>.opscene` (the slug is the file name, in
   lowercase with hyphens, like the generator's).
2. Model the subject inside the 1 m box. Look through the camera (View ▸
   Camera) to see the framing.
3. Tag polygons with the studio's material names above.
4. Run the renderer and look at the contact sheet.

Only the icon scene's **geometry** is used. Its own copies of the camera,
light, sky and materials are ignored at render time; the renderer always uses
`studio.opscene`'s. So an icon can't drift from the shared look, and changing
the studio restyles every icon at once.

## Rendering

```bash
scripts/render-icons.sh
```

builds the app with Cycles (the `qa` profile, as QA builds use) and renders
every icon in `icons/` to `development/icon-studio/`:

- two sets with the same file names: `<slug>/dark-outline/` for light
  interface colours and `<slug>/light-outline/` for dark ones, each holding
  `<slug>-16.png`, `-20`, `-24`, `-32`, and `-16@2x.png` … `-32@2x.png` for
  high-density screens;
- `contact-sheet.png`: every icon at every size at its real pixel size, plus
  the 16 px one zoomed 4×: the dark-outline set on the generator's light
  preview background, the light-outline set on its dark one.

Each size is **rendered at that size**: the camera's frame is fitted to a 16,
20, 24 or 32 px picture (or twice that), and Cycles' own pixel filter and
samples anti-alias the edges. Nothing is shrunk from a big render.

After the render each picture gets an outline round its silhouette, the
generator's edge stroke scaled to the picture (0.96 px at 32 px, never under
0.7 px): ink `#263442` in the dark-outline set, `#DCE3E9` in the
light-outline set. Each size is rendered once and outlined twice.
`--no-outline` writes one `no-outline/` set instead.

The app chooses the set with **Preferences ▸ Display ▸ Colors ▸ Rendered
Icon Outline** (`rendered_icons.rs`): Automatic (the default) takes the dark
outline when the scheme's Panel colour is lighter than mid grey and the
light outline otherwise; Dark Outline and Light Outline force one.

Options: `scripts/render-icons.sh icons/prim-cube.opscene` renders just that
one; `--samples <n>` overrides the studio's samples; `--out <folder>` writes
elsewhere.

The command underneath:

```text
operandi-icon-studio template <studio.opscene>        writes the studio
operandi-icon-studio sample <slug> <icon.opscene>     writes a sample icon
operandi-icon-studio render <icon.opscene | folder>... --out <folder>
             [--studio <studio.opscene>] [--samples <n>] [--no-outline]
```

`studio.opscene` and the samples (`prim-cube`, `select-polygon`,
`prim-sphere`, `prim-cylinder`, `edge-bevel`, `light-point`) were written by
`template` and `sample`; rerun them only to start the studio over.

## Polygon toolbox

[Approved Polygon contact sheet](polygon-contact-sheet.png) · UIC-22, UIC-23

The Polygon icons use the same transparent renders in both theme folders.
The button fill shows activation. Gold marks the selected source, ice blue
marks generated geometry and ivory picks out points and direction arrows.
The medium wireframe is geometry in the icon scenes. At 32 px, each of
two adjoining faces contributes a 0.425 px strip of Ink for a 0.85 px edge.
Use silver for exposed edges between points on a dark panel. Keep arrows
and point markers clear. Leave out hidden edges and triangulation used
only to render curved surfaces.

Polygon Pen and Smart Inset have dedicated art. The other shared icons also
appear on controls using the same icon elsewhere.

Run `scripts/render-icons.sh --install tools/icon-studio/icons/poly-bevel.opscene`
to rebuild one. The script groups inputs using `polygon-studios.txt`.
All three studios share the satin camera and lighting. The material settings
compensate for the different angles of the surfaces facing the light in
solid models (`polygon`), diagrams (`polygon-flat`) and the tilted gold face
of Sketch Extrude (`polygon-sweep`). These groups use no exterior outline.
Each gets its own `contact-sheet-<studio>.png` in the output folder.
Create and transform icons are listed in `satin-studios.txt`. Icons absent
from both lists use the default studio.

## Not done yet

- In the app: the icons listed in
  `crates/operandi-app/assets/rendered-icons/icons.txt` are drawn from these renders
  instead of the generator's SVGs (every UI icon except the eye and disclosure
  glyphs, 2026-11-24). To swap another icon, add its scene here, run
  `scripts/render-icons.sh --install`, and add its `<slug> <Icon>` line to
  `icons.txt`; the app's build embeds the PNGs it lists. Sizes between the installed ones
  (16, 20, 24, 32, 40, 48, 64, 128 px) are scaled down from the next one
  up.
- No per-size pixel hinting: at 16 px a few edges fall between pixels and go
  soft. Moving the subject a fraction of a pixel per size would sharpen them.
- Only silhouette outlines: inner edges show by shading alone.
- **Curves** are modelled as thin tubes (`icon_studio::tube`, smoothed
  through their points with `through`), with small balls for their points:
  Cycles renders surfaces, not lines. Cyan for the new curve, Clay for
  points, Selected for handles.
- The light is the "more dramatic" rig Jason chose (2026-11-20): a strong
  key with crisp shadows and about half the sky fill of the first rig. Faces
  come out more neutral and contrasty than the generator's greys.