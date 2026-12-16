# Layout 2025 checkpoint

**Operandi Checkpoint** takes a snapshot of one selected disk object and the current scene. It leaves your open shot linked to its previous files. Use this when starting a link from Layout. Keep the original shot as your fallback.

1. In Layout 2025, save the scene in the current format. Save your mesh to a local LWO3 file. Save any unrelated changes to other objects separately.
2. Use **Add Plug-ins** to register `OperandiCheckpoint.py`. Select exactly one saved mesh, then run **Operandi Checkpoint** from Generic plug-ins or enter `Generic_OperandiCheckpoint` in **Utilities > Command Input**.
3. Find the new `-checkpoint-<id>.lwo` beside the object and the matching `-checkpoint-<id>.lws` beside the scene. In Operandi, open **LWO Link > Import or Reconnect…**, choose the two new files in **Object** and **Shot (Optional)** and press **Import and Link**. This starts a fresh link. For subsequent pulls, make a checkpoint from the current linked pair, pick the new files and use **Use New Checkpoint**. Check the changes and receive the channels you want.
4. Open the new shot separately to inspect the result. Every reference to that object file in the saved copy shares the new object, including any other layers or instances. All other objects and external pictures remain linked to their previous files.

The helper uses Layout's `SaveObjectCopy` and `SaveSceneCopy`. It does not switch selections, replace live items, edit curves or use Undo. It requires local ASCII filenames and a saved LWSC 8 scene. Relative object paths must resolve uniquely beside the scene or from its parent directory. Keep copies in their original folders for relative dependencies. The shot is published last. If publishing fails, a newly created object may remain without a matching shot. Only use complete pairs.

## Command Input

For a one-off checkpoint without registration, replace the example path with the absolute path to this script.

```text
PCorePython execfile('/absolute/path/OperandiCheckpoint.py',{'__name__':'operandi_once'})
```

## Observe one checkpoint

This optional workflow requires **Sync Checkpoint…** in Operandi and the original saved object and shot on both sides. Use one trusted, local, writable folder or two local folders. Start from a private work copy. Pairing uses small files alongside the shot. These records assume everyone able to write in those folders is trusted.

1. Use **Add Plug-ins** to register `OperandiSync.py` as well as the checkpoint script. Attach **Operandi Sync Watch** once as a scene Master. Select the saved mesh. Run **Operandi Start Observation**. It shows a new `-watch-<id>.lwobs` path. Do not save the scene with the Master attached.
2. In Operandi choose that observation and [pair the selected link](../README.md#review-a-shared-checkpoint). A single-use `.lwack` beside the invitation identifies the paired link, session and revision.
3. Make your edit in Layout. Leave the original files on disk untouched. Select the same mesh and run **Operandi End Observation**. Remove **Operandi Sync Watch** from the Master list before making any copy.
4. Run **Operandi Checkpoint** once. Wait for both new paths, then run **Operandi Share Checkpoint** while the original object and shot are still selected and open. The new `.lwnote` identifies the fresh copy by its suffix and hashes and reports a count of the observed callbacks. It carries no executable command or file path.
5. After sharing, the visible **Sync Checkpoint…** panel in Operandi can show a notice for the paired link. It reads only the observation records. Click **Check for Updates** and follow the [channel review](../README.md#review-a-shared-checkpoint). Keep both original files, the new copies and all observation records until finished. Opening a new shot and undoing any Layout action remain manual choices.

**Operandi Cancel Observation** abandons the current Layout observation. Remove the Master manually. Use **Stop Sync** in Operandi to release the app session. A `.lwstop` marker lets the other side detect a cancellation on its next action. Start fresh if either app restarts, a folder disappears, or any record or source changes unexpectedly. Once both sides have stopped, the four small record files for that observation can be archived together. Remove the two scripts from the plug-in list if you no longer need them.

Observation stops on a scene load, clear, save, render, item addition or removal, thread change or more than 100,000 notifications. The Master only counts callbacks. It never saves, sends data or edits the scene. The Generic actions run on demand. Neither application starts a network service.

The scripts target the Python 2.7 interpreter in Layout 2025.0.5. Run the SDK mock tests outside Layout with `python3 -B -m unittest test_checkpoint test_sync` from this directory.

## Sample a skeleton

1. Save every mesh to disk, then save the shot in Layout 2025.0.5. Set a short whole-frame range and place the playhead on a whole frame. Select exactly one saved mesh with bones.
2. Register `OperandiSampleRig.py` through **Add Plug-ins** and run **Operandi Sample Rig**. For one-off use, replace the absolute path in `PCorePython execfile('/absolute/path/OperandiSampleRig.py',{'__name__':'operandi_once'})` and enter it in **Utilities > Command Input**.
3. The helper uses **Save Scene Copy** and steps through the range in the foreground, restoring the original frame. Leave the scene and selection unchanged while it runs. Keep the new `-rig-<id>.lws` and `-rig-<id>.json` together beside the original shot. The copy points to the same saved object files. Interrupted publication may leave a shot without samples. Use only a complete pair.
4. In Operandi use **Kits > LWO Link > Import Sampled Rig…** to load the pair. Compare the motion before editing it.

The helper supports local ASCII paths, explicit LWSC 8 object identities, up to 10,000 frames, 512 bones and 64,000 joint poses in total. The shot limit is 64 MiB and the JSON limit is 16 MiB. Capture a shorter range for larger rigs. The companion contains IDs, hashes, timing, rest transforms and dense local position, HPB and scale data. It never supplies file paths to the importer. To run both sets of SDK mock tests from this folder, use `python3 -B -m unittest test_checkpoint test_sample_rig`.
