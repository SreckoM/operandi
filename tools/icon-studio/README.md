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

Create → Primitives ships without wires (Jason, 2026-12-18). A sparse
wire-grid version, 0.5 px wide at 32 px, is kept for later: its finished
renders are in `wire-variants/<slug>-wire-<px>.png` (one set; both themes
use the same art) and are not used by the app. The projected edges are
grayscale coverage masks in `wires/<slug>/<physical size>.png`. Black
leaves the render alone and white applies charcoal at 82% opacity.
`--wires` makes the studio apply these masks to the outline-free satin
renders before saving the PNGs and contact sheet; without it the masks
are ignored. If the framing or geometry changes, update the masks to
match. The 32 px mask serves both 32 px and 16 px at 2×.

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

### Brush → Sculpt Tools

[Approved Sculpt contact sheet](sculpt-contact-sheet.png) · UIC-22, UIC-23

The 15 sculpt brushes use the satin studio and a 0.85 px inset charcoal
border at 32 px. Clay, Smooth, Emboss and Attenuate keep their surfaces
clear. Both Pinch choices have their own artwork. The internal mesh lines
are in the scenes. Border masks in `wires/<slug>/` follow each silhouette
and use the studio wire compositor automatically. The smaller scenes have
their own masks under `16/` and, for Tangent Pinch, `20/` to keep a clear margin after scaling.
Update the matching masks if the shape or framing changes.

```sh
scripts/render-icons.sh --install --samples 512 tools/icon-studio/icons/sculpt-*.opscene
```

### Edge toolbox

[Edge icons](edge-contact-sheet.png) use the satin studio. The renderer
reads the 24 names from `edge-studios.txt`. Edge Bridge and Set Position
have their own artwork (`edge-bridge` and `edge-position`) so Polygon can
keep its versions. The form keeps compact icons on compact rows (UIC-22).

At 32 px each adjoining face contributes a 0.425 px strip of Ink for a
0.85 px shared edge. The strips are part of the scene. Keep exposed edges
between points silver and omit hidden edges and rendering triangulation.
Render at 512 samples without an exterior outline. Both themes use the
same PNGs and the theme supplies the active button color (UIC-23).

### Edit toolbox

[Approved Edit contact sheet](edit-contact-sheet.png) · UIC-22, UIC-23

The 33 Edit icons use the satin studio without automatic outlines. Both
themes use the same renders. The flat Slice grid keeps the knife, pen and
edge crossings easy to compare. Charcoal mesh lines are part of the scenes,
normally 0.85 px at 32 px and 0.5 px on Remesh. Faceted and Smooth each show four
faces with flush ice blue cuts on a flat or curved surface.

Edit uses `edit-topology-pen` to keep Element Move in UV and Topology Tweak
unchanged. The other tabs keep their existing `topology-pen` artwork.
Other controls using the same icon as Edit share its new artwork.

### Select, Topology and Curve toolboxes

[Select, Topology and Curve sheet](select-topology-curve-contact-sheet.png) · UIC-22, UIC-23

The 46 new scenes use satin silver at 512 samples with no automatic outline.
Their charcoal borders are inside the shapes, 0.85 px at 32 px. Adjacent
grid faces share one border. The compact Select grids have size-specific
scenes to keep transparent corners when the app scales them down.
Lazy Selection is shared with Topology. Curve uses Edit’s Freeze artwork
and keeps its command to apply the last settings.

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

The app chooses the set by the colour scheme's Panel colour
(`rendered_icons.rs`): the dark outline when Panel is lighter than mid grey,
the light outline otherwise. There is no preference to force one (the
Rendered Icon Outline setting was removed 2026-12-19). Charcoal-outlined
(`--charcoal-outline`) and outline-free icons install the same image in
both sets, so they look the same either way.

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

## Deform toolbox

[Deform contact sheet](deform-contact-sheet.png) · UIC-22, UIC-23

The 27 Deform icons use the satin silver studio and the same transparent
renders in both themes. Charcoal mesh lines follow the deformation. Bend
and Flex share a tube silhouette. Flex has twice as many sections, with
the selected upper half in gold and lengthwise edges marking the quads.
Quick Align and Ground Align also appear in Create.

To rebuild one icon, run
`scripts/render-icons.sh --install --samples 512 tools/icon-studio/icons/flex.opscene`.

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
Create, transform and Deform icons are listed in `satin-studios.txt`. Icons absent
from all three lists use the default studio.

## Vertex toolbox

[Approved Vertex contact sheet](vertex-contact-sheet.png) · UIC-22, UIC-23

The 24 scenes in `vertex-studios.txt` use the Polygon flat studio. Their
0.85 px charcoal lines at 32 px are part of the geometry. Keep the outline
behind the subject, clear of its shadow, and leave the renderer’s extra
outline off. Both themes use the same PNGs.

Create and New Vertex have separate icons, as do Merge Tool and Merge.
Make Polygon and Split Polygon use `vertex-make-face` and
`vertex-split-polygon` here so the Polygon tab keeps its own artwork.

To render just the Vertex set, run the following from the repository root.

```sh
scripts/render-icons.sh --install --samples 512 $(awk '{print "tools/icon-studio/icons/" $1 ".opscene"}' tools/icon-studio/vertex-studios.txt)
```

## Duplicate toolbox

[Approved Duplicate contact sheet](duplicate-contact-sheet.png) · UIC-22, UIC-23

The Duplicate tab uses the satin studio. Gold marks the source, ice blue
marks copies, open frames show linked instances and violet faces with points
show procedural copies. The seven Transform variants use silver and an
ivory arrow because they move existing items. Keep `duplicate-transform`
available for saved forms. Bridge, Patch Curves and Paste reuse their
existing artwork. Keep existing mesh lines when present. On adjoining
cube faces, two 0.425 px Ink strips make a 0.85 px edge at 32 px.

## Brush → Paint Tools

[Approved Paint Tools contact sheet](paint-contact-sheet.png) · UIC-22, UIC-23

The 13 Paint Tools entries in `satin-studios.txt` use `paint-charcoal.opscene`.
It adds a neutral gradient ramp and an unlit charcoal material to the satin
studio. The exterior contour is part of the scene, 0.85 px at 32 px.
Keep automatic outlines off and use the same renders on both themes.
The 16 px variants leave extra space at the edge of the button. The tips,
Save Brush Preset, Nozzle and inks share Sculpt artwork and stay separate.

## Animate toolbox

[Approved Animate sheet](animate-contact-sheet.png) · UIC-22, UIC-23

The rightmost icon in each tile shows the approved 32 px version. Animate
has 46 dedicated scenes, including 11 based on Items artwork. Duplicate,
Instance and Snaps and Precision keep their shared icons. Other forms and
the timeline keep their existing art.

The satin studio applies the masks in `wires/animate-*/` automatically.
They add charcoal inside the silhouette and along visible seams. At 32 px
the seams are 0.85 px wide and inside borders are 0.5 px. The cube and
bones also have Ink edges in their scenes. Keep masks aligned when editing
a scene. To rebuild the set, run
`scripts/render-icons.sh --install --samples 512 tools/icon-studio/icons/animate-*.opscene`.

## Setup toolbox

[Approved Setup contact sheet](setup-contact-sheet.png) · UIC-22, UIC-23

The 21 Setup icons listed in `satin-studios.txt` use dedicated scenes so
the other toolboxes and the Items list keep their own artwork. Ink geometry
behind each subject gives a 0.85 px charcoal border at 32 px. The compact
scenes in `icons/16/` leave extra room at the edges. Both themes use the
same renders. The contact sheet compares the first proposal on the left
with the approved bordered version on the right.

To render just these icons, run

```sh
scripts/render-icons.sh --install --samples 512 $(awk '/^setup-/ {print "tools/icon-studio/icons/" $1 ".opscene"}' tools/icon-studio/satin-studios.txt)
```

## UV toolbox

[UV contact sheet](uv-contact-sheet.png) · UIC-22, UIC-23

The 66 scenes in `uv-studios.txt` use the satin studio. The other 12
icons come from Create and Deform. Keep Box Transform separate from
the shared transform row. Merge UV Maps shares `tree-uv-map` with the
UV and vertex map lists. Its 16 and 20 px scenes leave extra room so
the square frame keeps transparent corners when scaled down.

Use silver for existing islands, gold for selected components and seams,
ice for new UVs and ivory for control marks. The studio draws charcoal
contours and sharp folds in `#222B35` at 0.85 px for a 32 px image.
The stroke scales with the image, from 0.425 px at 16 px to 1.7 px at
64 px. Both themes use the same artwork without a second outline.

```sh
scripts/render-icons.sh --install --samples 512 $(awk '{print "tools/icon-studio/icons/" $1 ".opscene"}' tools/icon-studio/uv-studios.txt)
```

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

## Brush → Vertex Map Tools

These six controls use their own `brush-*` artwork (UIC-22, UIC-23).
Live Deformers appears only in Compact. Keep the shared Sculpt, Game and
Setup icons separate. The `satin-charcoal` entries in `satin-studios.txt`
use the satin silver rig with `--charcoal-outline` in both themes.
The charcoal silhouette (#222B35) scales from 0.85 px at 32 px.
Keep the smaller scenes under `icons/16/` for the 16 px margin.

Run `scripts/render-icons.sh --install --samples 512 tools/icon-studio/icons/brush-*.opscene`
to rebuild this set.

### Selection toggles

`selection.opscene` uses the studio camera and lighting with blue-grey Clay,
orange Selected highlights and cyan Action arrows. Accent marks the pointer,
lasso and path endpoint.
Each scene supplies its own Ink contours on both themes (UIC-22, UIC-23).
Select Through uses the X1 wire cube Jason picked (2026-12-20) with a
Selected rear vertex. Fine strips of Clay let the background show through
the faces without changing the shared materials. The X2/X3 and speed-line
studies were dropped; they are in Codex's `select-through-icon` branch.

```sh
scripts/render-icons.sh --install --samples 512 tools/icon-studio/icons/{select-through,lasso-partial,shortest-path-mode,auto-select}.opscene
```

## Preset browser

`preset-browser-folder-tiles` (the footer's Folder Tiles toggle) and
`preset-browser-parent-folder` (the "(parent)" tile) use the satin studio
with no automatic outline. Each piece sits on a slightly larger Ink
backing for a charcoal border. The folders keep `tree-folder`'s Selected
colour so "(parent)" matches the other folder tiles; the up arrow is
silver (Clay). The scenes come from `studio/preset_browser.rs`
(`operandi-icon-studio sample <slug> <out.opscene>`).
