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

The script targets the Python 2.7 interpreter in Layout 2025.0.5. The SDK mock tests run outside Layout with `python3 -B -m unittest test_checkpoint` from this directory.
