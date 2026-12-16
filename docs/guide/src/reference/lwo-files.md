<!-- help-ids: operandi.lwoLink, scene.importReference format:lwo, scene.saveAs format:lwo, scene.saveAs format:lwo3 ; template: concept ; since: 0.1.0 -->
# LWO files

**File > Import…** and **File > Open…** read LWO object files (`.lwo`): every layer as an item, with its pivot, parent, maps and surfaces. **File > Export ▸ LWO (.lwo)** writes LWO2. Choose **File > Export ▸ LWO3 (.lwo)** for a node material and vertex normals. Both use the same file extension. Save an **.opscene** copy to keep imported LWO3 surface records.

## What comes in

- **Layers.** Each layer becomes a mesh item with the layer's name. The layer's pivot becomes the item's position, so the points stay where they were and the item turns around its pivot. A layer with a parent layer comes in under that item. Hidden layers come in hidden.
- **Polygons.** Ordinary polygons stay polygons. Subpatch polygons come in as **Subdivs**, and Catmull-Clark ones as **Catmull-Clark**.
- **Maps, by their own names.** Every UV map, weight map, morph (relative or absolute), vertex colour map, vertex normal map and point selection set comes in under the name it had in the file.
- **LWO2 surfaces.** Each surface becomes a material group in the **Shader Tree**, named after the surface. Colour, diffuse, specular, glossiness, reflection, transparency, refraction index and luminosity set the **Material**. Image layers mapped by a UV map come in as **Image Map** layers on the same input, reading that UV map. A surface with a smoothing angle makes its polygons smooth.
- **LWO3 surfaces.** Open the material group in the **Shader Tree** to edit the values from the connected Standard or Principled BSDF material. These include colour, roughness, metalness, transparency and emission. Static **Scalar**, **Color** and **Add** nodes supply editable values. A **Mixer** with default blending, no inversion and constant inputs gives an approximate linear blend. Check the import report for inputs that used their stored settings.
- **LWO3 pictures.** A still image wired directly from Color to Color with a named UV map becomes an editable image layer. Roughness and Metallic can each read a separate channel from the same picture. Bump and Normal arrive as separate image layers. If a picture path includes a folder, check the import report for missing pictures. Restore the file at that path or relink it in the **Shader Tree**. Operandi assumes sRGB for ordinary colour pictures and linear data for the other maps. Explicit linear and sRGB settings for RGB and alpha can override the defaults. EXR and HDR colour pictures default to linear. If you mark one as sRGB, its image layer approximates the conversion with gamma 2.2. If numbered clips disagree, the import report names the picture and Operandi uses the first valid clip. Check the receiving project’s colour settings. If a picture is already loaded, the project may keep its existing settings. If two inputs request different RGB or alpha settings on one file, export uses the project default for the conflicting setting. It keeps the setting that both agree on. Use separate files when you need two interpretations of the same picture.
- **Parts.** Part names come in as each polygon's part.

Older object files (the format before layers had pivots) come in too: points, polygons and surface colours.

LWO files are in metres with Y up, so nothing is rescaled.

## What is left out

The import report lists what didn't come in. The common ones:

- Curves, bones, metaballs, and one- and two-point polygons.
- Image layers placed by planar, cylindrical, spherical, cubic or front projection, procedural textures and gradients.
- Legacy bump layers and envelopes (animated surface values).
- LWO3 node networks do not become editable graphs. Textures, procedural nodes and plug-in effects can change the look. Check the import report for settings that used a stored value or a default material.

The material group’s tags keep the original LWO3 surface record, including disconnected nodes. They do not include external pictures. Editing the material changes the shading in Operandi and leaves that record alone. Keep the original files if you need to use the network again. LWO2 export leaves out the record and vertex normals.

Older **.opscene** files keep their saved material values when you reopen them. To see the newly supported node values, import a fresh copy of the LWO3 object in a separate scene.

## What goes out

- **Items as layers.** Every mesh item becomes a layer under its own name, with its position as the pivot and the nearest mesh item above it as its parent. A layer has a pivot but no rotation or scale, so an item that is turned or scaled has that baked into its points; the export report says how many were. Hidden items are written as hidden layers.
- **Polygons.** Polygons, **Subdivs** and **Catmull-Clark** polygons. Curves and polygons with more than 1,023 corners are left out.
- **Maps.** Every UV map, weight map, morph, colour map and vertex selection set, under its own name.
- **LWO2 surfaces.** Each material tag becomes a surface with what the renderer shades with: colour, specular, glossiness, reflection, transparency and refraction index, and luminosity. Pictures on those inputs go out as UV-mapped image layers.
- **LWO3 surfaces.** Check the export report for each material. A supported Standard or Principled BSDF network keeps its node positions, unaffected wires and unused material nodes. You can change a value such as roughness or metalness, or replace a linked picture. A constant Scalar can take an edit if it drives just that input. The exporter compares the result with the edited material in Operandi and reports approximations.
- **MaterialX graphs.** A supported MaterialX graph at full opacity can become a new Principled BSDF with UV pictures and simple connected Scalar, Color, Add and Mixer nodes. Check the export report. A mask, partial opacity or unsupported graph can leave only the layers underneath. Bake the relevant channels first when you need their combined appearance.
- **LWO3 pictures.** Base colour, roughness, metalness, bump and normal maps can go out as still images on named UV maps. You can set separate horizontal and vertical repeat counts and choose Repeat, Mirror, Edge or Reset. Rotation creates an extra UV map with the rotation and repeat applied to the coordinates. The original map stays intact. Each mesh using the material needs the named map and room for an extra set. The file links to pictures on disk. Export beside the original object to keep relative links to existing pictures in that folder or its subfolders. If you export elsewhere or relink a picture, check the full path before moving the object to another computer.
- **Changing connections.** Change the image layer’s effect or channel in the **Shader Tree**. For example, switch roughness from green to blue. On a supported network, export changes that wire and leaves other uses of the same picture alone. Replacing a picture on one of several shared inputs can add a node. Disabling a layer can leave an unused node in the exported object. If you move a data map to base colour, use RGBA with image alpha enabled. With RGB alone, transparent pixels can look different after export.
- **Picture background.** Transparent areas of a base colour picture show the image node’s background, even at 100% layer opacity. **Reset** shows the same background outside the tile. Edit the colour beneath the picture in the **Shader Tree** to change it. A red, green or blue channel driving roughness or metalness uses the matching component of that background. Layer opacity scales the coverage from the picture’s alpha profile. Operandi assumes linear alpha when the file leaves that choice to the project. Older saved scenes keep their previous preview. Import a fresh copy of the original object to see its image background.
- **Surface detail.** Use a greyscale height picture for Bump and a tangent-space picture for Normal. Check bump strength and normal direction in the receiving project. Simple changes to image opacity, bump height and normal strength can transfer. Inversion, masks and stacked effects can require conversion.
- **Procedural textures.** Some static textures, including checkerboard, wood and marble, can remain connected in the exported object. Operandi previews the material’s stored value on those inputs. Replacing that input with a picture or a constant can disconnect the branch while keeping its nodes and internal connections. Check the export report for the number of wires kept, removed and added.
- **Conversion.** When the network or edit is unsupported, export builds a new Principled BSDF with supported pictures and constant material settings. Other maps, animated inputs and procedural textures can change the look. The file includes named corner normals. Save an **.opscene** copy and export to a new object file to keep your source intact.

## Update a linked object (Preview)

Install and enable the **LWO Link** kit from the project’s `kits/lwo_link` folder. The link works with saved LWO3 objects. Save your Operandi scene as **.opscene** to keep the link.

1. To start here, select editable meshes without a Mesh Stack. Choose **Kits > LWO Link > Create Link…** and a new object file. Each layer uses local mesh coordinates. Place the object in the receiving shot. To start with an existing object, use **Import or Reconnect…**, choose the object and optionally its saved **.lws** shot, then click **Import and Link**. This adds the layers and keeps the previous selection. Use a separate scene if surface names clash.
2. Select one original linked mesh. **Transfer Changes… > Check Changes** compares both saved revisions with your scene. Each transfer covers all linked layers and all uses of that file in the shot. The other objects in your scene stay separate.
3. Enter one or more channel names separated by commas. Use `geometry` for point positions, `uv`, `weights` or `morphs` for existing maps, and `materials` for compatible surface settings. For example, `geometry,uv` leaves weights and shaders alone.
4. **Send to New Revision** creates sibling files with the same new suffix. Open the new shot separately. **Receive Changes** reads changes saved in the linked object. For a new checkpoint from the current pair, choose both checkpoint files under **Import or Reconnect…** and press **Use New Checkpoint** before checking and receiving changes.
5. If both sides changed the same channel, inspect both versions. The buttons under **Resolve Conflicts** choose which side to keep for the channels you entered. Undo restores the previous scene and link. Files already written stay on disk.

**Reconnect Selected Link** accepts a matching copy after a move or attaches a shot that references the linked object. **Detach Selected Link** keeps the files. Make a separate link for changed topology, new map names, different surface assignments or changed shot instances. The link leaves item transforms, animation, bones and constraints in the shot. Keep the same file axis setting and use a local folder that supports hard links.

### Assign channel owners (Preview)

Select an original linked mesh and choose **Kits > LWO Link > Channel Owners…**. Click **Show Channel Owners** to see the current link and its channel revisions. By default either app may edit a channel. To assign responsibility, list the channels, such as `geometry,uv`, then click **Set Operandi as Owner** or **Set Layout as Owner**. **Allow Either App** restores shared editing for the listed channels. Use **Stop Sync** before changing owners on a paired link.

Save the native scene to retain these choices. Owner changes and accepted transfers advance the revisions of the affected channels. An edit by the other app requires explicit conflict resolution even if the owner made no changes. Resolving that edit preserves ownership.

### Review a Layout checkpoint (Preview)

Use **Kits > LWO Link > Sync Checkpoint…** to compare a fresh Layout 2025 copy with the selected link. Start from a saved object and shot in trusted local folders. Install the optional `OperandiSync.py` and `OperandiCheckpoint.py` helpers from `kits/lwo_link/layout` with **Add Plug-ins** in Layout.

1. Link the original object and shot in Operandi. In Layout, attach **Operandi Sync Watch** once as a scene Master. Select the mesh and run **Operandi Start Observation**. In Operandi choose the new **.lwobs** file and click **Pair Selected Link**.
2. Edit the mesh or surface in Layout. Keep the original files unchanged on disk. With the same mesh selected, run **Operandi End Observation** and remove the Master. Run **Operandi Checkpoint** once, then **Operandi Share Checkpoint**.
3. Keep **Sync Checkpoint…** open on the paired tab with the linked mesh selected to see a notice after sharing. The panel checks only the observation records, at most once per second. Click **Check for Updates** to validate both pairs and see which channels changed. Enter the channels to keep from each side, such as `uv` in **From Operandi** and `materials` in **From Layout**. Click **Apply Selected**. For a conflict, name that channel only under the side to keep and click **Resolve Conflicts and Apply**. Other changes stay pending.
4. Save your native scene. A receive links to the checkpoint. A send creates another pair. Inspect the reported shot separately. **Undo Paired Transfer** restores the previous native scene and link while that transfer remains the latest unchanged history step. Copies stay on disk.

For the next edit, click **Stop Sync**, open the newly linked shot in Layout and begin a fresh observation. Keep the linked mesh selected in Operandi and pair the new **.lwobs** file. Each pairing clears previous channel choices. To cancel on the Layout side, use **Operandi Cancel Observation** and remove the Master. After restarting either application, begin a new observation. Changes transfer only when you apply a reviewed choice.

## Export an original material or bake the current one

Use **Kits > LWO Link > Export Source MaterialX…** to read the original network kept with an imported LWO3 surface. Enter its material tag and choose a new **.mtlx** file beside the original object. Relative image paths still point there. The command leaves the pictures in place. Base Color combines picture alpha with layer opacity. A separate sRGB alpha input uses a gamma approximation of 2.2. If you connect picture alpha directly to metalness or roughness, that input uses the raw alpha value. Supported connections can share a value even when one input converts gloss to roughness or metres to centimetres. Check the report for approximations and inputs that used their stored value.

To turn your edits into a texture, select one mesh and choose **Kits > LWO Link > Bake Material Channel…**.

1. Enter the material tag and UV map name. Each corner needs a UV. Overlapping islands can stop the bake.
2. Choose **Base Color** for an sRGB image or **Roughness**, **Metallic** or **Opacity** for linear greyscale data. **Normal Map** writes the tangent-space map as linear RGB with layer strength applied. It leaves out separate bump height. If the channel uses pictures, choose an **Image Folder** containing all of them.
3. Leave **UDIM** at 0 for a single tile with coordinates from 0 to 1. For a layout with several tiles, enter a number from 1001 to 1999. Only that tile goes into the file. A face crossing the border contributes to both tiles when you bake them separately. Choose a new filename for each tile.
4. Enter the pixel width and height. The total can be up to 16,777,216 pixels. **Padding** extends the colour of each island by the chosen number of pixels.
5. Pick a new **.png** file and click **Bake Current Material**. To stop before the file is published, click **Cancel** or press **Esc**. The 16-bit file contains the channel value before lighting. Check the number of covered and clipped pixels.

The bake uses the current **Shader Tree** and the mesh’s stored shape. Use the UV map named by your picture. A direct MaterialX still can use that map and separate horizontal and vertical tiling even when the graph preview uses the first UV map. For a packed RGB channel, the bake applies the alpha profile after sampling. Filtering can change the result at transitions. A separate alpha output uses its own setting. Check the edges if your renderer substitutes black outside **Reset**. The bake needs a single file for each input picture. If a source texture imported as a constant, that constant is what you get. Inputs that need a renderer, such as occlusion, can stop the bake. Both commands leave the scene and link unchanged. Files you create stay on disk after Undo.

If you use an sRGB picture for roughness or metalness, check transitions between light and dark pixels. An image layer applies gamma 2.2 after filtering. A MaterialX graph decodes sRGB before filtering. A bake follows the material you selected.

## Tips

- Keep the pictures next to the object file, or in an `Images` folder beside it or one level up. Operandi looks in those places; a picture it can't find shows as missing.
- A surface's diffuse and colour come back as one colour after a round trip, because the Shader Tree keeps them together.

## Related

- [File menu](../menus/file.md)
- [glTF files](gltf-files.md)
