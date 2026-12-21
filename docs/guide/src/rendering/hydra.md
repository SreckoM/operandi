<!-- help-ids: ; template: concept ; since: 0.1.0 -->
# Rendering with Storm (Hydra)

**Storm (Hydra)** is a second renderer that comes with Operandi on the
Mac and on Linux (x86_64), and builds for Windows (x64) too. It draws a frame in a second or two, with real materials and
environment lighting, so it suits quick material and lighting checks.
Cycles stays the renderer for final pictures.

Storm is the fast renderer that comes with OpenUSD, and Hydra is
OpenUSD's way of talking to renderers. Operandi hands Storm the same
evaluated scene it hands Cycles: deformers, the Mesh Stack, Replicators
and render-level subdivision are already applied.

## Render with Storm

1. Select the **Render** item and open its **Settings** tab.
2. Set **Renderer** to **Storm (Hydra)**.
3. Press F9 (**Render**), or use **Render Range**.

The picture comes into the Render window and is saved exactly as a
Cycles render is. Rows only Cycles reads (the ray depths, Noise
Threshold, the Global Illumination tab) grey out; frame size, camera,
frame range and Render Outputs stay live.

The scene keeps the choice, so it opens with Storm next time. Set
**Renderer** back to **Cycles** for a final render.

## Other Hydra renderers

The **Renderer** choice lists every Hydra renderer installed beside the
kit, each with "(Hydra)" after its name. Storm is always there. A
renderer that is installed but can't run on this computer shows as
"(not available on this computer)".

## Arnold

**Arnold** can render through the Hydra kit too. Arnold isn't
part of Operandi, and Operandi never ships it: you install Arnold from
Arnold's maker, and a small separate kit, the **Arnold kit**, connects it. Once
both are in place, **Arnold (Hydra)** appears in the **Renderer** choice
and renders with F9 and **Render Range**, with Arnold's own settings
under **Renderer Settings** (samples, ray depths and so on). Without an
Arnold licence its pictures carry a watermark.

1. **Install Arnold.** From Arnold's download site, with a free account
   there, download the **Arnold SDK** for your
   computer (Arnold 7.5, for example `Arnold-7.5.4.2-darwin.tgz`), then
   unpack it somewhere it can stay, such as
   `~/Developer/Arnold-7.5.4.2-darwin`. If you already have Arnold
   installed as part of another application, that works too.
2. **Install the Arnold kit.** In **Preferences > Rendering > Renderer
   Libraries**, click **Get Arnold Kit…**, or download the kit's `.opkit`
   for your computer from the kit's releases
   (github.com/operandi3d/operandi-kit-arnold) and open it in Operandi.
   Choose **Install and Turn On**.
3. **Check the Arnold folder.** **Preferences > Rendering > Renderer
   Libraries > Arnold Folder** shows where Operandi found Arnold and its
   version. Operandi looks in the usual places (the Arnold installer's
   folders, and `Arnold-*` folders in your home and
   `~/Developer` folders). If Arnold is somewhere else, click
   **Choose...** and pick the folder that has `bin` in it; **Automatic**
   goes back to searching.

What the note under **Arnold Folder** tells you:

- **"Arnold 7.5.4.2, found automatically"**: all set.
- **"Arnold wasn't found"**: Operandi found no Arnold. Install it, or
  choose its folder. Until then **Arnold (Hydra)** isn't offered.
- **"… has no bin/libai.dylib"** (`libai.so` on Linux, `ai.dll` on
  Windows): the chosen folder isn't Arnold's. Pick the folder above
  `bin`.
- **"This is Arnold 7.4…; the Arnold kit was built for Arnold 7.5"**:
  another Arnold version. It may work; if Arnold (Hydra) fails, install
  the version the kit names, or a newer kit.

`operandi.kit.libraryFolder pref:arnold_folder path:<folder>` sets the
folder from a script (`auto:true` goes back to searching). Turning the
Arnold kit off (`operandi.kit.disable id:arnold`) takes **Arnold
(Hydra)** out of the **Renderer** choice.

What to expect:

- Press F9 and the Render window shows Arnold's picture filling in,
  sharper every half second, until it's done. Storm finishes in one
  pass, so its picture simply appears.
- Each render starts by checking for an Arnold licence. Without one,
  that takes about ten seconds, then Arnold renders with a watermark.
- USD's simple shapes (a Cube prim in an imported file) don't draw in
  Arnold; Operandi's own meshes do.
- The Hydra option in the 3D view's **Display** menu is **Storm**.
  Arnold's first live picture works, but it doesn't follow the camera
  yet.

## 3Delight

**3Delight** can render through the Hydra kit as well. Like Arnold, it
isn't part of Operandi: you install 3Delight from its maker, and a small
separate kit, the **3Delight kit**, connects it. 3Delight's free licence
renders on up to 12 processor cores and allows commercial work. Once
both are in place, **3Delight (Hydra)** appears in the **Renderer**
choice and renders with F9 and **Render Range**, with 3Delight's own
settings under **Renderer Settings** (Pixel Samples, Shading Samples,
ray depths and so on).

1. **Install 3Delight.** Download 3Delight for your computer from
   3delight.com (3Delight 2.9) and run its installer. On the Mac it goes
   to `/Applications/3Delight`.
2. **Install the 3Delight kit.** In **Preferences > Rendering > Renderer
   Libraries**, click **Get 3Delight Kit…**, or download the kit's
   `.opkit` for your computer from the kit's releases
   (github.com/operandi3d/operandi-kit-3delight) and open it in
   Operandi. Choose **Install and Turn On**. (The kit's files are named
   `delight-…`: a kit's name can't start with a digit.)
3. **Check the 3Delight folder.** **Preferences > Rendering > Renderer
   Libraries > 3Delight Folder** shows where Operandi found 3Delight and
   its version, for example "3Delight 2.9.220, found automatically".
   Operandi looks in the usual install places (`/Applications/3Delight`
   on the Mac, `/opt/3delight-*` on Linux, `C:\Program Files\3Delight`
   on Windows). If 3Delight is somewhere else, click **Choose...** and
   pick the folder that has `lib` in it (`bin` on Windows); **Automatic**
   goes back to searching. The folder panel shows folders only, not the
   library file, so it can look empty inside `lib` or `bin`: that's
   normal. Picking `lib` or `bin` itself works too; Operandi uses the
   3Delight folder above it.

The note under **3Delight Folder** reads like Arnold's: "wasn't found",
"has no lib/lib3delight.dylib" (`lib3delight.so` on Linux,
`bin\3Delight.dll` on Windows) when the chosen folder isn't 3Delight's,
or a warning when it isn't the 3Delight 2.9 the kit was built for.

The free licence also runs **one 3Delight render at a time** on a
computer: while another program (or a second Operandi) is rendering
with 3Delight, a render comes back empty. Materials with image maps
reach 3Delight as MaterialX, maps included (Storm's preview-surface
fallback, below, is for Storm only). The render window's **Statistics**
name the renderer and its kit under **Device**; Operandi doesn't know
whether a kit renderer uses the processor or the graphics card
(3Delight and Arnold use the processor), so it doesn't say.
`operandi.kit.libraryFolder pref:delight_folder path:<folder>` sets the
folder from a script, and `operandi.kit.disable id:delight` takes
**3Delight (Hydra)** out of the **Renderer** choice.

What to expect:

- **Known issue:** 3Delight currently renders materials too shiny (a
  bug in 3Delight's MaterialX shaders that ignores how reflective a
  surface should be). It will look right once 3Delight's makers fix
  it. The install and **Turn On Kit** dialogs
  show the same note. Cycles shows the materials as they are.
  3Delight's **Simple Lighting** row (under **Renderer Settings**)
  hides the shine and renders faster, but only because it leaves out
  reflections altogether: a metal turns black. Use it to check colours
  and image maps, not for final pictures.
- Materials render from their OpenPBR values, through 3Delight's own
  MaterialX shaders; image maps and light strengths match Cycles.
- **Samples** on the Render item set 3Delight's shading samples (its
  samples per pixel) and the Final Color output's **Denoising** row turns
  3Delight's denoiser on or off, unless you change 3Delight's own rows
  under **Renderer Settings**.
- A scene with no lights renders by its environment alone, as in
  Cycles (3Delight's own camera light is off).
- The Hydra option in the 3D view's **Display** menu is **Storm**.

## Storm's settings

With a Hydra renderer chosen, a **Renderer Settings** section appears
right under **Renderer**. Its rows are the settings the renderer itself
declares, so they differ from renderer to renderer. For Storm:

| Setting | What it does | Default |
|---|---|---|
| **Enable Tiny Prim Culling** | Skips objects too small to see in the frame. | Off |
| **Maximum Number of Lights** | The most lights Storm uses; the rest are left out. | 16 |
| **Step Size when Raymarching Volume** and **… for Lighting Computation** | How finely Storm steps through volumes. | 1, 10 |
| **Maximum Memory for a Volume Field Texture in Mb …** | Memory per volume field. | 128 |
| **Maximum Memory Target, in MB, of Calculated Cubemap Texture for Dome Light** | Memory for the Environment's lighting picture; 0 lets Storm choose. | 0 |
| **Enable Exposure Compensation** | Storm's own exposure compensation. | On |

The scene keeps each renderer's own values, so switching to Cycles and
back finds them again. `operandi.render.rendererSetting` sets and lists
them from a script.

## What Storm shows

| Part of the scene | In Storm |
|---|---|
| Meshes, UVs, smoothing | As Cycles gets them. Both sides of every polygon are drawn. |
| Materials | From each material's OpenPBR values, as MaterialX (with image maps, as USD's preview surface; see below): colours, roughness, metalness, coat, emission, opacity, and image maps with their UV set, repeat, rotation and wrap. |
| Directional, point, spot, area and cylinder lights | Yes, with the same strength units as Cycles. On Linux directional lights cast shadows; on the Mac no light does (see below). |
| Normal maps | Yes, including those of imported USD materials. |
| Photometric lights | Lit as point lights; Storm doesn't read the IES profile. |
| The Environment | Its colours and gradients light the scene and show behind it; a lat-long picture is used as it is. In the 3D view it shows behind Storm's surfaces only when the view's **Background** is **Environment** (the **Lux** preset sets it); otherwise the view's own background shows there. |
| Cameras | Perspective and orthographic, with film shift and clipping. |

When something can't be carried over, the Render window lists it in the
render's notes instead of guessing. Things to expect there:

- **Shader Tree layers with no MaterialX form yet** (procedurals, layered
  blends, bump): the material is drawn from its nearest flat values. An
  image layer that only changes the one below it, such as an ambient
  occlusion map multiplied over the colour (imported USD materials have
  these), is left out, and the image under it is drawn.
- **Node Materials kept as MaterialX graphs** (an imported material
  whose network Operandi can't turn into layers): Storm draws the
  graph's plain values and image maps; an input that is computed some
  other way (a noise, say) is left at its default.
- **Materials with image maps** are drawn by Storm through USD's preview
  surface rather than MaterialX in this version (other renderers get
  MaterialX): colour, roughness, metalness,
  coat, emission, opacity and normal maps all show, but OpenPBR's other
  lobes (sheen, subsurface, thin film) don't.
- **No shadows on the Mac**: Storm lights every surface a light faces,
  whatever stands in between, and the render's notes say "Storm can't
  draw shadows on macOS yet". Storm's shadow maps don't draw with the
  Mac's Metal graphics in this version of OpenUSD; use Cycles for
  shadows. On Linux, directional lights cast shadows (other lights
  still don't). We'll check the Mac again when Operandi updates its
  OpenUSD.
- **Glass and transmission** are rough: Storm has no refraction.
- **Mesh lights** glow but don't light other surfaces.
- **Depth of field, motion blur and panorama cameras** aren't drawn.
- **Portal lights, light linking, and linear or no falloff** are left out.
- **Physical Sky** is drawn from its four-colour approximation, without
  the sun disc.

## Render Outputs

Besides **Final Color** (and **Alpha**), Storm makes these Render
Outputs:

| Render Output | From Storm |
|---|---|
| **Depth** | Distance from the camera along its view axis; the background is far away. |
| **Shading Normal**, **Geometric Normal** | The normal of the surface Storm drew, in the output's **Normal Space** (World, Camera or Image Generation). |
| **Segment ID** | Each item's segment colour. |
| **Diffuse Color** | The surfaces' base colour, unlit (metals included): the scene drawn a second time with no lights. Cycles writes metals dark here, as they have no diffuse colour. |

Other Render Outputs are left out, with a note naming them.

## Storm in the Preview

With **Storm (Hydra)** (or another Hydra renderer, such as Arnold) chosen
as the Render item's renderer, the **Preview** window (**F8**) draws with
it too, so the Preview shows what **F9** will render. Press Play as
usual. Storm's picture is ready almost at once and the status reads
**Finished**; a path tracer such as Arnold refines while the status reads
**Rendering**. The status bar names the renderer.

- Edits, the Preview's camera popup, navigating in the picture and the
  window's size all update the picture as they do with Cycles, without
  starting the renderer again.
- **Pause** holds the renderer where it is (Arnold keeps its samples);
  pressing the button again carries on. With the picture **Finished**,
  the button draws it again from the start.
- **F9** pauses the Preview while the final render runs and carries on
  after.
- Options that only Cycles reads (Shadows, Global Illumination,
  Reflections, Refractions, the thread choice) and the Preview Settings'
  Samples, Noise Threshold and Denoise grey out with "Used by Cycles".
  The renderer's own settings (Render item > **Renderer Settings**)
  apply instead.
- A scene with no lights is lit from the camera, as in the Storm shading
  mode below (F9 would render it black).
- Not yet: film offset, panoramic cameras and depth of field in the
  Preview (F9 has them), and pictures past 8 bits per colour (Save Image
  saves what you see).

## Storm in the viewport

A 3D view can be drawn live by Storm instead of Operandi's own shading:
real materials and image maps, the Environment's light, and the scene's
lights, while you model. For shadows, bounced light, reflections and glass,
see [Cycles in the viewport](cycles-viewport.md).

1. Open the view's **Display** menu (the button naming the shading
   style in the view's header).
2. Pick **Storm**, under the shading styles.

The Display button then says **Storm**. Operandi's grid, the selected
items' wire, points, edges, the selection and every tool handle still
draw on top, and they hide behind Storm's surfaces just as they hide
behind Operandi's own. Selecting and picking work as always: they use
Operandi's geometry, not Storm's picture.

- **Selected polygons** show as a see-through tint of the selection
  colour over Storm's surfaces, with their edges in the selection colour,
  so Storm's own shading still shows through them.
- **While something moves** (a drag, playback), Storm's picture can be a
  moment behind the scene. The selection wire, points and selected
  polygons then stay with the picture, so they don't slide off the mesh,
  and catch up with it when it catches up.

- **Tumbling** sends Storm only the camera, so it stays smooth.
  **Editing** sends only what changed: a moved item sends its place, an
  edited mesh sends that mesh, a changed light or Environment sends the
  lights or the world. Adding or deleting items or changing materials
  sends the whole scene again.
- **While it starts**, the view's lower-left corner says "Storm:
  Starting Storm…" with the seconds waited, until the first picture.
  After that it just says **Storm**; hover it to see what Storm can't
  draw of this scene (for example "Storm can't draw shadows on macOS
  yet … use Cycles for shadows").
- **A scene with no lights** is lit from the camera in this view so you
  can see it (the note says so). A render (F9) with Storm stays black,
  as the scene asks.
- **If Storm stops** (it runs as its own program, so a crash never takes
  Operandi down), the corner says **Storm stopped** with the reason on
  hover, and a **Restart** button starts it again.
- **To go back**, pick any shading style in the Display menu.

Each view has its own choice: one view can show Storm while another
shows Wireframe. The choice isn't saved with the scene or the layout.
`operandi.view.hydra on:true` (or `on:false`; bare toggles) does the
same from a script for the active view.

### Other kits' live renderers

A renderer kit whose renderer runs live (it says `live = true` in its
`kit.toml`, see [Renderers](../kits/renderers.md#live-sessions)) is
listed in the Display menu right under Storm, by its own name, as soon
as the kit is installed and on and its helper runs on this computer. It
draws the view the same way Storm does: Operandi's grid, selection and
handles on top, its status in the lower-left corner, a Restart button if
it stops. Picking it in a view that shows Storm swaps the renderer;
turning its kit off puts the view back to its shading style.
`operandi.view.hydra on:true renderer:<kit id>.<name>` picks it from a
script.

Arnold and 3Delight, which draw through the Hydra kit, are listed the
same way once their own kits are installed (Get Arnold Kit…, Get
3Delight Kit…), and not before.

Storm in the viewport works on the Mac and on Linux, and on Windows where
the kit is installed; with the Hydra kit turned off, or where Storm can't
run, the Display menu doesn't list it.

## Turning it off

Storm comes in a kit called **hydra**, inside the app, and is on until
you turn it off. To turn it off, run `operandi.kit.disable id:hydra`;
`operandi.kit.enable id:hydra` turns it back on. `operandi.kit.list`
shows it as "on, bundled". A scene set to Storm then says so when you
press F9, and you can pick Cycles instead.

On Windows, Storm draws with OpenGL 4.5 on the graphics card (Vulkan if
OpenGL can't start). The Windows download carries the kit in the
**kits** folder beside `Operandi.exe`; keep that folder next to it, or
the choice shows **Storm (Hydra) (not available on this computer)**. A
computer with no graphics driver (Microsoft Basic Display
Adapter, as in many virtual machines) can't run Storm, and the error
says so.

On Linux, Storm draws with OpenGL on the graphics card without a window,
so it also works over SSH or with no desktop running. It needs Mesa's
(or your driver's) EGL and OpenGL 4.5, and your user must be allowed to
use the graphics card: on most distributions that means being in the
`render` group. If Storm can't start, the render's error (or the view's
"Storm stopped" note) says which of these is missing. The Linux
download (the AppImage) carries the kit inside it; there is nothing
extra to install.

## For kit authors: seeing what Storm got

Storm reads a USD stage the kit builds in memory from the render
snapshot. To look at that stage:

1. Start Operandi with `OPERANDI_HYDRA_DUMP_USDA=1` in its environment
   (and `OPERANDI_KEEP_RENDER_SNAPSHOT=1` to keep the render's folders).
2. Render. The render's notes say where `scene.usda` was written.
3. Open it in any USD viewer. Without `OPERANDI_KEEP_RENDER_SNAPSHOT`,
   the copy kept is `last-scene.usda` in the kit's cache folder.

The kit's helper is its own program, `operandi-hydra`, under the Apache
licence; it reads the snapshot described in [The render snapshot
(ORS)](../kits/ors.md) and speaks [helper protocol 2](../kits/renderers.md).

## Related

- [Renderers and helper protocol 2](../kits/renderers.md)
- [The render snapshot (ORS)](../kits/ors.md)
- [Render passes](render-passes.md)
