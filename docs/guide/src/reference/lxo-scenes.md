<!-- help-ids: scene.open format:lxo ; template: concept ; since: 0.1.0 -->
# Opening LXO scenes

**File > Open…** reads `.lxo` scene files: their meshes, basic materials, animation, cameras, lights and rigs. The scene opens ready to play, with the same frame rate and time range it was saved with.

## What comes in

- **Meshes, locators and groups** keep their names, places and parents. Keyed items open with their keys, so a mesh that moves still moves.
- **Replicators** in newer LXO scenes (including versions 16 and 17) keep their point-source mesh and prototype mesh or group of meshes. **File > Import** links them to the newly imported items. Copies start at the source points with full density and no random offsets. The report lists missing, unsupported or ambiguous links so you can reconnect them in **Properties**. The legacy reader for LXO formats 2.x through 4.x imports geometry and leaves Replicators out.
- **Keys and curves.** Every keyed channel Operandi has becomes a key curve on that channel, with the same shape between keys, the same slopes and handle weights, stepped and linear segments, and the same behaviour before the first key and after the last (Repeat, Oscillate, Offset Repeat, Linear and the rest). Where Operandi would work a handle out differently, the handle comes in as **Manual** so the curve keeps its exact shape. A key whose in and out values differ comes in as two keys one tick apart.
- **Time.** The frame rate, the scene range, the playback range, the time display and the current time.
- **Cameras** with their lens, film back, clipping, depth of field and resolution settings, and **lights** of every type with their intensity, falloff, shadows, size, cone and colour. Keyed focal length, intensity, colour and cone angle play back.
- **ACS3 character rigs** come in as an **Auto Rig**, rebuilt from the scene's guides and counts. See [Auto Rig](../rigging/auto-rig.md#opening-acs3-scenes).
- **Joints and skins.** Joints come in as joints, and each skinned mesh gets a skin whose weight maps are named after their joints. The joints' setup values become the setup pose the skin binds to.
- **Custom channels** (user channels) with their type, label, limits, value and keys, so the sliders a rig is driven by are there before anything that reads them.
- **Constraints.** Position, rotation, scale, direction and path constraints, and dynamic parents, with their offsets and target weights. Open curves come in too, so a path constraint has its path.
- **Channel links and modifiers.** A channel driving another comes in as a link (or, between a rotation and a distance, as an Expression that converts degrees). A Channel Relationship comes in as a link in **Relationship** mode with its curve. Math (add, subtract, multiply, divide, min, max) and Expression modifiers come in as Operandi modifiers.
- **IK.** Two-bone IK and two-bar planar IK come in as two-bone IK; three-bar planar IK comes in as chain IK.
- **Materials in newer LXO scenes** keep their basic saved settings, including color and roughness. In the **Shading** tab, the Shader Tree shows the imported material layers and their groups. If a material's refractive index exceeds Operandi's limit, the import caps it at 10 and lists the adjustment in the report. Polygon material tags still come in from older scenes.
- **Morph maps** come in as morph shapes on the mesh, and weight maps as weight maps.
- **Channel sets** come in with their names, their channels in the same order, and the same set current, so the channel panel opens as it was. Whole items placed in a set, and channels Operandi has no equivalent for (such as a mesh's visibility), are left out. Key sets and other kinds of group are not channel sets and stay out.
- **Render pass groups** come in with **File > Open** and show in the **Render Passes** panel: each group with its name, its channels and items, and its passes in the same order with their names, their **Render** setting and the values each pass stores. Material settings a pass changes, such as a colour, come in as that material's channels. No pass is active when the scene opens, so it shows its base values; click a pass to switch to it. Values on channels Operandi has no equivalent for are left out, and the report counts them.

## ACS3 characters and older samples

Use **File > Open…** for an ACS3 sample scene (`.lxo`) or a format 4.1 character preset (`.lxp`). The importer keeps mesh cages and their weight maps, and rebuilds recognized Biped, Retarget Biped, Quadruped, Rex and Car rigs using Operandi's Auto Rig. Bolo's skin uses the matching weight maps. Dog's proxy meshes follow their matching joints.

The import report lists unsupported rig modules, skipped instances and any maps or attachments that could not be matched. Save your imported character as an Operandi scene to keep editing it.

## What is left out

The import report lists everything it didn't bring in, by kind. The common ones:

- Sculpt and multiresolution levels. The base mesh comes in, and the report names the layers whose sculpt levels were left out.
- Animated morph amounts (the shapes come in, still).
- Deformers other than skins, most rig modifiers (including matrix blends, and Math's remainder and average), physics, particles and baked point caches.
- Texture layers, selection-set material masks, and keys on materials and shader layers.
- Extra animation layers; only the main animation comes in.
- Render pass groups when you use **File > Import** (use **File > Open** for them).
- Changes made at the current time without keying them, on keyed channels. The report says how many.
- Keys on pivot transforms.

## Tips

- **Older scenes.** LXO files saved by older versions (2xx to 10) open too: their meshes, UV maps, material tags and parts. Data that plug-ins (renderers, importers) saved into a scene is left out, with one note per kind in the import report. The very first LXO files (version 202 and earlier) can't be read yet; re-save those in a newer version. If an older scene still won't open, the message says what went wrong and where. Please report it with the file attached (**Help > Report Bug or Idea…**) so support for older scenes can improve. As a last resort, re-saving it from version 16 or 17 lets it open.
- A rig's custom channels (the sliders that drive it, such as an arm angle or landing gear) are on the **User Channels** tab of the item that holds them, usually the rig's top locator. Drag a slider to pose the rig; with Auto Key on, the change is keyed.
- An imported two-bone IK chain bends to the side its setup pose bends. If the knee points the wrong way, set a pole target on the IK. A three-bar chain shares its bend the way Operandi's chain IK does, which can differ from the original.
- **File > Open** and **File > Import** both bring the animation in. Import adds the file's items to your scene; if your scene has no keys yet, it also takes the file's frame rate and time range.
- **File > Import** adds tagged material groups when the current scene has no material for those tags. **File > Open** opens the source materials in their own scene, including the Base Material.
- Open the **Graph Editor** to see the imported curves; handles that came in as **Manual** show it in their slope type.
