<!-- help-ids: scene.importReference format:lws, scene.saveAs format:lws ; template: concept ; since: 0.1.0 -->
# LWS scene files

**File > Export ▸ LWS Scene (.lws)** writes a new LWSC 8 scene for Layout 2025. It records where each item sits, what it's parented to, and its lights and cameras. The meshes go into an LWO object file with the same name beside it, so the scene file and the object file travel together. **File > Import…** and **File > Open…** read `.lws` files back, including older scenes, loading the objects they name.

## What goes out

- **Meshes** as layers of the object file (`shot.lws` writes `shot.lwo`), each in its own space, and loaded into the scene under its own name. A mesh without polygons becomes a null object. Its placement and children survive. Isolated points from that layer are omitted from the scene.
- **Group Locators** as null objects, so the hierarchy survives.
- **Every item's place.** Position, pivot, rotation and scale in its parent's space. The nearest written ancestor becomes its parent. Items of other kinds (bones, replicators and so on) are skipped, and their children move up to the next written parent.
- **Lights.** Directional, point, spot, cylinder and area lights use linear RGB and intensity relative to a new light of that kind. Spotlights include the cone and soft edge. The report lists lights converted to point lights and any inverse-square point or spot falloff approximated by Layout's falloff mode.
- **Cameras** with position, rotation, frame size, vertical aperture, zoom, focus distance, f-stop and supported iris blade counts. The current render camera is selected in the file. Layout camera motion has six channels. The exporter reports omitted scale on a single camera and refuses scaled camera parents that would move their children.
- **Animation.** Direct linear and stepped curves can keep their original key times, including subframes, and their behavior outside the keys. This includes motion, camera lenses, focus distance, f-stop, light intensity and spot angles. Other curves and converted transforms get linear samples on whole frames, up to 10,000 frames. Check subframe motion where the export report mentions sampling.

## What comes in

- Every object the scene loads, through the [LWO reader](lwo-files.md), placed where the scene puts it. An object loaded twice comes in as two items sharing a mesh.
- Null objects become Group Locators. Items keep their parents and pivot positions. Copies of one layer can use different pivots.
- On LWSC 8 objects and nulls with explicit rotation order 3, a rotated pivot becomes part of the static item rotation. Position and scale stay editable. Check the import report before editing orientation. A rotated source pivot with animated heading, pitch or bank requires conversion in the source application first.
- Cameras keep their zoom and depth of field settings when representable. The saved camera becomes the render camera when available. A resolution multiplier scales both dimensions. Non-square pixels become a square-pixel frame with a width adjusted for the display aspect. The import report shows the original settings and the converted size. A 1440 × 1080 camera at half size with a 4:3 pixel aspect becomes a 960 × 540 frame. Ordinary export uses that square-pixel frame. **Save Scene Copy** keeps the original dimensions, multiplier and pixel aspect.
- LWSC 8 lights with an explicit Linear or sRGB colour space use that setting. Intensity is relative to the native light type. Nonzero point and spot falloff is approximate. Keep the original shot to check rendered brightness, range and attenuation. Unsupported light types become locators so their children keep their places.
- Spotlights keep their cone and soft edge angles. Where a linear ramp reaches the maximum cone or the soft edge reaches the cone, the importer can add a key at the crossing. This preserves the ramp on either side. The report flags unsupported angle limits. **Save Scene Copy** keeps the original light controls.
- The timeline takes the saved frame rate, range and current frame when opening a shot.
- Layout 2025 can ignore motion in envelopes indented with a single space. Operandi reads the numbers and reports the risk. **Save Scene Copy** refuses edits to those envelopes. Ordinary export writes two spaces. Check the new file in Layout before relying on its motion.
- Position, rotation, scale, camera zoom, focus distance, f-stop, light intensity and spot angles can have editable animation curves. Camera zoom becomes focal length. Scenes older than LWSC 3 use the first motion key.
- Linear and stepped spans keep their interpolation. Layout 2025 TCB and supported Hermite and Bézier spans become editable manual slopes. On full TCB keys, Operandi uses tension, continuity and bias because Layout can recalculate the saved tangent values. The import report flags unsupported handles and any linear approximation.
- Full weighted Bézier spans retain Layout 2025 timing when you save and reopen a native document. Documents with these spans need native file version 135. Older builds may refuse those documents. Ordinary curves keep their previous precision and file version.
- On curves that mix interpolation modes, the key at the end of each span sets its shape. A weighted Bézier key followed by TCB, Hermite or ordinary Bézier uses an outgoing handle that depends on the key's time and value. **Save Scene Copy** refuses to slide these curves in time or value because that would change the motion between keys. You can still transfer edits on other channels.
- At 24 or 30 fps, linear extrapolation on a curved motion channel can add a support key one tick beyond an endpoint. This keeps the original handles inside the span and matches the measured Layout slope outside it. Move the support key with the rest of the curve. Save Scene Copy leaves it out of the shot. Where an extra key would change a loop period, or the frame rate differs, the report flags use of the native endpoint slope.
- For a multi-key Layout curve, **Repeat** starts again at the exact last key and **Reset** returns to zero there. You can still edit the last value to shape the incoming motion. A single linear key holds its value. Imported curves with these timing differences, including linear extrapolation from a linear key into a step, need native file version 136. Previously saved native curves keep their timing. Check the export report when sending native curves with different endpoint behavior.
- A pivoted Reset can include an offset so the pivot reaches zero without changing the loop length. Some older or single-key curves have a stepped boundary key one tick outside the original range. Keep those boundary keys intact. **Save Scene Copy** refuses changes that would lose an endpoint or its reset offset.

Keep the original Layout shot for rig controls, plug-ins, constraints and original key controls. An LWS export creates a new scene description. It cannot restore those parts of the original. Import refuses unsupported rotation orders, rotated camera or light pivots, and missing or cyclic parents.

The object file is looked for where the scene says, then beside the scene, then in an `Objects` folder beside it or one level up.

## Save a copy of a Layout 2025 shot

The optional **LWO Link** kit can transfer selected local transform edits into a fresh copy of an LWSC 8 scene. This keeps the source shot's object references, original item IDs, plug-ins, bones and unrelated channels.

1. Open the original shot with **File > Open…**. You can save and reopen the native scene before continuing.
2. Edit local position, rotation, scale or pivot position and select the original items to transfer. Apply or discard pending animation edits.
3. Choose **Kits > LWO Link > Save Scene Copy…**. Pick the unchanged source and a new `.lws` name beside it. Click **Save Selected Transforms**.
4. Open the new file separately in Layout. Check parented items, pivot placements and motion at intermediate frames.

The command changes only existing motion envelopes and pivot positions. On a source with a rotated pivot, leave the item rotation and pivot orientation unchanged. The command keeps the original pivot rotation and refuses rotation edits that would apply it twice. Linear and stepped curves support retiming. Adding keys or changing interpolation can require a new envelope body. Save Scene Copy refuses that rewrite if it would discard nonzero source controls or edited manual or weighted handles, even on a held span. Supported tangent curves can move as a whole in time or value. You can change a supported behavior before or after the keys when the original handles and boundary keys can stay intact. A new parent, an unsupported curve edit, a duplicate item or changed source files can prevent the transfer. Camera and light settings, mesh edits and native links stay as they were. Nothing is written when no supported transforms changed.

## Review shot changes

Use **Kits > LWO Link > Review Shot Changes…** to compare one original item with a saved LWSC 8 revision. Save your native document to keep the history when you reopen it.

1. Open the saved shot with **File > Open…**. Keep the original and its referenced objects intact. Make any later shot edits in a copy beside the original.
2. Select one original item in Operandi. Leave **Setup** and apply or discard pending edits.
3. Choose **Saved Shot** and click **Check Shot Changes**. Each group shows its owner, revision and any edits on either side.
4. List the groups to send in **From Operandi** and the groups to receive in **From Layout**. Separate names with commas. Leave out any changes you want to defer.
5. Click **Apply Selected**. If both sides edited a group or a non-owner changed it, list that group under the version to keep and click **Resolve Conflicts and Apply** instead.
6. Save the native document. If the transfer created a new shot, open it separately to check the result. Choose that copy for the next comparison.

| Group | What it transfers |
| --- | --- |
| `transforms` | Static local position, rotation, scale and supported pivot position on ordinary items |
| `rig` | Joint setup position and direction, static forward kinematic pose and object morph setup strength |
| `animation` | Existing keyed motion on items or joints and supported morph amount keys |

After checking the shot, enter groups in **Channels to Assign** to change their owners. Choose **Set Operandi as Owner**, **Set Layout as Owner** or **Allow Either App**. Assigning an owner leaves edits pending. A conflict choice applies once and keeps the assigned owner. Check again before the next action. Each check clears the previous choices.

**Undo** restores one transfer or owner change. It leaves all files on disk. Sending creates a new sibling only when the shot contents change. Receiving updates the selected item at the current native frame. Geometry, weight maps, materials and other object channels stay in their original files.

Layout can round key values when it saves a shot again. The comparison ignores tiny rounding differences in key values and cached linear controls. Any change to the shot or its referenced objects after a check requires another check.

Keep the hierarchy, controllers, plug-ins, frame rate, referenced objects and keyed tracks intact. Keep the pivot fixed on items with keyed positions. Use **Save Scene Copy…** for supported new tracks, then open that copy. If an older native document lacks channel history, check the unchanged original and assign an owner or send a supported edit first. Open a fresh shot when the original structure or dependencies have changed.

## Work with a saved skeleton

An LWSC 8 skeleton with complete standard bone records becomes a chain of joints. The setup pose uses the saved rest positions and directions. Operandi keeps the original bone keys and reports which controllers it can reconstruct. Joint display lengths follow the next child. Source lengths stay with the joint.

The **Skin** step uses normalised linear blending for active bones with unit strength and normalised, map-only weights. The original weight maps stay on the mesh. The report flags cases where the skin cannot be represented, including animated mesh space, missing maps and distance weighting.

An enabled object morph with a matching target becomes a separate relative map and a **Morph Influence** step before skinning. Use **Strength** to change the amount. Saved amount keys become editable Strength keys. The original amount is the setup value. The map holds the difference between the source and target at import. Editing the target later leaves that map unchanged.

A supported **Morph Mixer** with one relative map drives that map through a separate **Morph Influence** step. The named keys control Strength. When the mixer follows Bones in Layout, its offsets are applied after skinning. Keep the named map, its original key channel and the zero setup value intact. Check the import report for unsupported mixes, absolute maps and other deformer orders.

## Edit a goal or target

- A straight two-bone chain with a third joint at the tip can come in as editable **Two-Bone IK**. Both links must use heading IK and the tip needs a full-time position goal. The measured setup uses a stationary, unscaled parent and an independent null. Keep the goal in the heading plane, ahead of the chain and on the positive X side in file space. The bend and tip positions can differ slightly from the source.
- A root bone that targets a null in both heading and pitch can become a **Direction Constraint**. Keep the target in front of the joint.
- Move the goal or target to pose the chain. **Setup** shows the original bind pose. To return a supported edit, select the original goal or target and use **Save Selected Transforms**. Keep controlled joint motion and controller options in the source shot.
- To turn a supported IK solve into editable joint keys in a native document, select a joint and run `operandi.rig.bake` for the current range. The whole chain gets a key per frame and switches to forward kinematics. The original shot stays unchanged. Use **Undo** to recover the live solve.

## Import a sampled skeleton

When the report says a skeleton uses keyed motion only, the visible pose may differ from the solved shot. You can import a recording of that shot with the optional **LWO Link** kit.

1. In the source application, save the objects and select one mesh with bones. Run the kit's **Operandi Sample Rig** helper. It saves a new shot copy and matching JSON file.
2. Choose **Kits > LWO Link > Import Sampled Rig…**.
3. Choose the new `.lws` in **Shot Copy** and the matching `.json` in **Skeleton Samples**. Both files must be in the same folder.
4. Click **Import Sampled Rig**. Check the poses and the deformed mesh at the start, middle and end of the range.

The command adds a new assembly for the shot. Only the recorded skeleton uses sampled motion. Each joint has position, rotation and scale keys at whole source frames. An already animated document keeps its timeline. Imported keys keep their times in seconds and can fall between frames at a different rate. In between keys, linear interpolation follows the nearest equivalent angle. Fast turns and subframe motion can differ. The helper records local joint transforms. Unsupported movement on the mesh or its parents can still change the world pose. Use **Undo** to remove the import. Keep the source objects intact. A changed file, missing joint or mismatched bind pose can prevent import.

## Save selected rig edits

1. Open an original LWSC 8 shot with **File > Open…**.
2. Edit supported joint channels or change a supported morph's **Strength**. Leave setup mode and apply or discard pending edits.
3. Select the original joints for motion and setup edits. Select the mesh for a morph amount edit.
4. Choose **Kits > LWO Link > Save Scene Copy…** and set **Original Shot** and **New Scene Copy** to different files in the same folder.
5. Click **Save Selected Rig Edits**. Open the new file separately in Layout and check both keyed and intermediate poses.

The copy changes supported motion keys, setup positions and directions, object morph amounts and supported Morph Mixer keys. It leaves other item transforms, geometry, weights and target maps in their original files. Keep mesh data, parent links, pivots, deformer settings and referenced objects intact. A joint controlled by IK, mixed key shapes on an edited curve or a changed dependency can prevent the copy. To animate a static object morph, key Strength with linear or stepped interpolation. Keep at least one key on an existing amount curve. No changes means no file is created.

## Tips

- Export into a folder of its own: the export writes two files, and the scene file names the object file by its full path.
- A turned or scaled item keeps its rotation and scale on the item, not baked into the points, unlike a plain LWO export.

## Related

- [LWO files](lwo-files.md)
- [File menu](../menus/file.md)
