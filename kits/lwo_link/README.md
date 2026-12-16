# LWO Link

This kit adds ten palettes to **Kits > LWO Link**. Use a matching Operandi build with the `operandi.lwoLink` command and its material, scene, rig and sync actions. Install the folder containing this `kit.toml` and enable **LWO Link**. The palettes use the host's API 2 file pickers and command buttons. Transfers run only when you click a button.

- **Create Link…** writes selected meshes into a new LWO3 file. Choose a new filename. Load it into a shot and save that shot if you want to link the scene too.
- **Import or Reconnect…** opens an existing object and an optional matching shot. **Import and Link** adds layers. **Reconnect Selected Link** associates a selected link with a matching copy or attaches the shot. To start from Layout 2025, see [Operandi Checkpoint](layout/README.md).
- **Transfer Changes…** uses the link on the selected mesh. **Check Changes** reports differences. Enter one or more channel names separated by commas, such as `geometry,uv`. The other names are `weights`, `morphs` and `materials`. Send creates a new revision. Open the new shot or object separately. Receive reads the linked object from disk, so save changes there first.
- **Sync Checkpoint…** pairs the selected link with one [Layout observation](layout/README.md#observe-one-checkpoint). Pair the saved originals first. Check for a newly shared copy, choose a source for each channel and apply the reviewed changes in one undo step.
- **Channel Owners…** shows the selected link's revisions and lets you [assign editing responsibility](#assign-channel-owners) for individual channels.
- **Review Shot Changes…** compares [one original shot item](#review-shot-changes) with a saved Layout revision and lets you choose which edits to keep.
- **Export Source MaterialX…** reads the archived LWO3 material by tag. Choose a new `.mtlx` beside the original object so relative picture references still resolve. Review conversion notes. Unsupported inputs can use stored defaults.
- **Bake Material Channel…** reads the current edited material on one selected mesh. Enter its material tag and UV map. Choose a channel, dimensions, optional island padding and a new PNG file. Supply the image folder if the material reads pictures. **Normal Map** (`channel:normalMap`) writes linear tangent RGB with layer strength. Separate bump height stays out of the map.

Use a complete UV layout without overlap. With **UDIM** at 0 the layout must fit the unit tile. For a multi-tile layout enter a tile number from 1001 to 1999, for example `udim:1012`. Each run writes a single tile at the chosen path. Source images still need individual file paths.

Both material actions leave the link and the scene untouched. The source action never runs plug-ins and never copies pictures. The bake reads only supported Shader Tree inputs. A fallback preview bakes its current values. Neither action replaces files.

**Bake Current Material** runs on a snapshot and shows a progress window. **Cancel** or **Esc** stops it before publication. Typed and scripted `operandi.lwoLink action:bake` calls wait for the result unless you specify `background:true`.

For further checkpoints from the current object and shot, choose both new files and press **Use New Checkpoint**. The link checks the pair and retains the channel differences for review. Use **Receive Changes** to apply them.

Save the native scene to keep the link. Each transfer covers the linked object, including its other layers. Review both copies before using **Resolve Conflicts**. Its buttons explicitly replace changes on the receiving side for the listed channels. That choice applies to one transfer. Changes to topology or incompatible dependencies can still block a transfer. **Detach Selected Link** leaves files on disk.

## Save Scene Copy…

Open the original Layout 2025 shot through **File > Open**. Select the original items whose local position, rotation, scale or pivot position you edited. In **Save Scene Copy…**, choose that unchanged shot, choose a new `.lws` filename in the same folder and click **Save Selected Transforms**. Open the new copy separately in Layout.

This action keeps the original object references and leaves material, rig and plug-in data in the shot. It does not send mesh edits or change your links. Original item IDs survive native save and reopen. A duplicate, a remapped import, a changed source or a pending unkeyed animation edit can prevent the copy. Apply or discard pending edits first. Move a supported tangent curve as a whole to keep its handles. Linear or stepped spans can also be retimed individually. The command refuses unsupported curve changes and existing output files. If no selected transforms changed it writes nothing.

For a supported LWSC 8 skeleton, select original joints to transfer forward kinematic motion and setup positions or directions. Select the original mesh to transfer its object morph strength or amount keys, or to edit a supported single-map Morph Mixer channel. Use **Save Selected Rig Edits** in the same panel or run `operandi.lwoLink action:rigCopy shot:{original.lws} file:{edited.lws}`. The copy keeps ordinary object transforms and the referenced objects intact. Keep original mesh data, weight bindings and deformer order unchanged. IK-driven joints stay under Layout control. Check interpolation, the setup pose and evaluated points in the new shot before adopting it.

## Review Shot Changes…

1. Open a Layout 2025 LWSC 8 scene with **File > Open…**. Keep the original, its objects and all later copies. Save the native document to retain channel history. You can reopen it before continuing.
2. In Layout, save shot edits to a separate copy beside the original, keeping object references intact. In Operandi, leave Setup, apply or discard pending edits and select one original item. In **Review Shot Changes…**, choose the latest **Saved Shot** and click **Check Shot Changes**. You can use the original shot for a first send.
3. Read the owner, revision and change for each group. Enter the groups to send in **From Operandi** and the groups to receive in **From Layout**. Separate names with commas. Choose each group once. Leave a group out to defer it.
4. Click **Apply Selected**. If both sides edited a group, or a non-owner edited it, put its name under the version to keep and click **Resolve Conflicts and Apply** instead. A choice applies once. Each check clears earlier choices. Repeat the check after a failed attempt.
5. Save your native document. A send writes any changed shot to a fresh `-op-` sibling. Open it separately in Layout and choose it for the next comparison. A receive updates the selected original in Operandi. Undo restores the previous native channels, owners and revisions together. All shot files stay on disk.

| Group | Controls |
| --- | --- |
| `transforms` | Static local position, rotation, scale and supported pivot position on ordinary items |
| `rig` | FK setup position and direction, static FK pose and object morph setup strength |
| `animation` | Existing keyed transform and FK curves, object morph amount keys and supported Morph Mixer keys |

To set ownership, check the shot, then enter the group names in **Channels to Assign**. Choose **Set Operandi as Owner**, **Set Layout as Owner** or **Allow Either App**. The change is undoable and leaves pending edits for another check. With an older native document that lacks these baselines, first check the unchanged original and assign an owner or send a supported edit.

Keep hierarchy, controllers, plug-in data, object files, frame rate and track assignments intact. Use **Save Scene Copy…** for supported new tracks, then reopen the result. For a keyed position keep its pivot fixed. Driven joint controls stay in Layout. Rig transfers require the original mesh, maps and deformers. Some source changes, including unsupported tangents or unrelated opaque records, require opening a fresh shot. This review is separate from the five object channels and from **Sync Checkpoint…**.

Typed commands use the same checks. Run `operandi.lwoLink action:shotCheck shot:{C:/Shots/Take.lws}` before `operandi.lwoLink action:shotApply shot:{C:/Shots/Take.lws} send:transforms receive:animation`. Use `shotResolve` for a reviewed conflict. Ownership actions are `shotOwnOperandi`, `shotOwnLayout` and `shotShare`, with the same `shot` and a `channels` list.

## Import Sampled Rig…

An opened LWSC 8 shot can reconstruct a straight two-link heading IK chain with a full-time position goal or a root bone targeting a null with heading and pitch. The solver is approximate. Keep the goal on the positive X side in the heading plane and ahead of the chain in file space. Move or key the original goal or target, then select it and use **Save Selected Transforms** to create a new shot copy. Joint edits on these chains remain blocked. You can bake the native solve with `operandi.rig.bake` on a selected joint.

For unsupported motion, use [Operandi Sample Rig](layout/README.md#sample-a-skeleton) to capture the solved joints for one mesh. In **Import Sampled Rig…**, choose the new shot in **Shot Copy**, its adjacent JSON in **Skeleton Samples**, and click **Import Sampled Rig**. The command `operandi.lwoLink action:sampledRig shot:{C:/Shots/Rig.lws} file:{C:/Shots/Rig.json}` does the same. This adds the shot as a new assembly in one undo step, keeping your selection. Paths in this example stand for the generated pair. A nearby JSON file has no effect on ordinary scene opening.

The import checks the shot and referenced object digests, frame range, rate, bone identities, hierarchy and rest data before creating keys. Changes during staging cancel the import. Each recorded bone receives local position, heading, pitch, bank and scale at each whole frame. Between frames, keys interpolate linearly through the nearest equivalent angles. Rotations over half a turn per frame, subframes, unsupported deformers and animated mesh space can differ. Preserve the original shot and its object files. A sampled assembly cannot overwrite the original controls.

## Assign channel owners

Select an original linked mesh and open **Channel Owners…**. Click **Show Channel Owners** to see the selected link and all five channel revisions. A shared channel allows either app to propose a change. Simultaneous changes still require review.

1. List just the channels to assign, for example `geometry,uv`. Click **Set Operandi as Owner**. To leave surfaces under Layout's control, enter `materials` and click **Set Layout as Owner**. Use **Allow Either App** to share the listed channels again. If this link is paired, click **Stop Sync** first.
2. Save the native scene. Each change to the owner or accepted contents advances that channel's revision. Unchanged channels keep their revisions. A new checkpoint by itself leaves all channel revisions unchanged. On an older link, each channel starts at the existing link revision. Showing owners leaves the old link untouched.
3. If the other app edits an owned channel, review the conflict even when only one side changed. Choose the version to keep with the explicit conflict buttons in **Transfer Changes…** or **Sync Checkpoint…**. This resolves that edit once and preserves the owner.

Owner changes affect all layers of the selected link and are undoable. They never change the object or shot. Older Operandi builds may reject a link saved with channel metadata. Keep an earlier native copy if you need to return to those builds.

## Review a shared checkpoint

1. Work in a trusted local folder. Import or reconnect both original files, then select the original linked mesh. Receive any pending edits from the saved object before pairing.
2. Follow [Observe one checkpoint](layout/README.md#observe-one-checkpoint). In **Sync Checkpoint…**, choose the new `.lwobs` file beside the saved shot and click **Pair Selected Link**. Each new pairing clears the previous channel choices. Only one observation can be paired at a time.
3. Keep **Sync Checkpoint…** open on the paired tab with the linked mesh selected. After you share the checkpoint from Layout, a notice appears here. While waiting, the visible panel checks only the small observation records, at most once per second. Click **Check for Updates** to validate the original files and both copies and see which channels changed on each side. You can click it without waiting for the notice. Repeat this check after any edits.
4. Name only the channels you want to transfer. For example, put `uv` in **From Operandi** and `materials` in **From Layout**. Leave the unused side empty. Click **Apply Selected**. For a conflict, put that channel only under the version to keep, then use **Resolve Conflicts and Apply**. The choice applies once. Unselected changes remain pending in **Transfer Changes…**.
5. Save the native scene under a new name. Receiving links to the fresh checkpoint. Sending any channel creates a further object and shot with matching `-op-` names. Open the reported shot separately in Layout to inspect the result. Keep the original and all companion files together.

**Undo Paired Transfer** restores the exact previous native scene and link while that transfer is still the latest unchanged history step. Ordinary Undo and Redo remain available. No undo removes published copies or changes the open Layout scene. **Stop Sync** releases the observation and its special undo receipt.

For the next edit, click **Stop Sync** and open the newly linked shot separately in Layout. Keep the current linked mesh in Operandi. Start another observation on the new pair and choose its new `.lwobs` file. To try a different resolution after undoing, return to the restored link and open its matching shot. After a crash or restart, reopen a known native save and pair a fresh observation. Never reuse an old acknowledgement.
