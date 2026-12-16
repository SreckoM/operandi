<!-- help-ids: operandi.lwoLink, scene.importReference format:lwo, scene.saveAs format:lwo, scene.saveAs format:lwo3 ; template: concept ; since: 0.1.0 -->
# LWO files

**File > Import…** and **File > Open…** read LWO object files (`.lwo`): every layer as an item, with its pivot, parent, maps and surfaces. **File > Export ▸ LWO (.lwo)** writes LWO2. Choose **File > Export ▸ LWO3 (.lwo)** for a node material and vertex normals. Both use the same file extension. Save an **.opscene** copy to keep imported LWO3 surface records.

## What comes in

- **Layers.** Each layer becomes a mesh item with the layer's name. The layer's pivot becomes the item's position, so the points stay where they were and the item turns around its pivot. A layer with a parent layer comes in under that item. Hidden layers come in hidden.
- **Polygons.** Ordinary polygons stay polygons. Subpatch polygons come in as **Subdivs**, and Catmull-Clark ones as **Catmull-Clark**.
- **Maps, by their own names.** Every UV map, weight map, morph (relative or absolute), vertex colour map, vertex normal map and point selection set comes in under the name it had in the file.
- **LWO2 surfaces.** Each surface becomes a material group in the **Shader Tree**, named after the surface. Colour, diffuse, specular, glossiness, reflection, transparency, refraction index and luminosity set the **Material**. Image layers mapped by a UV map come in as **Image Map** layers on the same input, reading that UV map. A surface with a smoothing angle makes its polygons smooth.
- **LWO3 surfaces.** Open the material group in the **Shader Tree** to edit the values from the connected Standard or Principled BSDF material. These include colour, roughness, metalness, transparency and emission. A connected constant Scalar can supply a value such as roughness. Disconnect that input in the source object to use the material’s stored setting. A still image wired directly from Color to Color with a named UV map becomes an editable image layer. Roughness and Metallic can each read a separate channel from the same picture. Bump and Normal arrive as separate image layers. Operandi assumes sRGB for ordinary colour pictures and linear data for the other maps. Explicit linear and sRGB settings for RGB and alpha can override the defaults. The preview uses approximate gamma. Check the receiving project’s colour settings. If a picture is already loaded, the project may keep its existing settings. Use separate files when you need two interpretations of the same picture.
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

## What goes out

- **Items as layers.** Every mesh item becomes a layer under its own name, with its position as the pivot and the nearest mesh item above it as its parent. A layer has a pivot but no rotation or scale, so an item that is turned or scaled has that baked into its points; the export report says how many were. Hidden items are written as hidden layers.
- **Polygons.** Polygons, **Subdivs** and **Catmull-Clark** polygons. Curves and polygons with more than 1,023 corners are left out.
- **Maps.** Every UV map, weight map, morph, colour map and vertex selection set, under its own name.
- **LWO2 surfaces.** Each material tag becomes a surface with what the renderer shades with: colour, specular, glossiness, reflection, transparency and refraction index, and luminosity. Pictures on those inputs go out as UV-mapped image layers.
- **LWO3 surfaces.** Check the export report for each material. A supported Standard or Principled BSDF network keeps its node positions, unaffected wires and unused material nodes. You can change a value such as roughness or metalness, or replace a linked picture. A constant Scalar can take an edit if it drives just that input. The exporter compares the result with the edited material in Operandi and reports approximations.
- **LWO3 pictures.** Base colour, roughness, metalness, bump and normal maps can go out as still images on named UV maps. You can set separate horizontal and vertical repeat counts and choose Repeat, Mirror, Edge or Reset. Rotation creates an extra UV map with the rotation and repeat applied to the coordinates. The original map stays intact. Each mesh using the material needs the named map and room for an extra set. The file links to pictures on disk. Keep them available when moving the object to another computer.
- **Changing connections.** Change the image layer’s effect or channel in the **Shader Tree**. For example, switch roughness from green to blue. On a supported network, export changes that wire and leaves other uses of the same picture alone. Replacing a picture on one of several shared inputs can add a node. Disabling a layer can leave an unused node in the exported object. If you move a data map to base colour, use RGBA with image alpha enabled. With RGB alone, transparent pixels can look different after export.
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

## Tips

- Keep the pictures next to the object file, or in an `Images` folder beside it or one level up. Operandi looks in those places; a picture it can't find shows as missing.
- A surface's diffuse and colour come back as one colour after a round trip, because the Shader Tree keeps them together.

## Related

- [File menu](../menus/file.md)
- [glTF files](gltf-files.md)
