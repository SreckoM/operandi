<!-- help-ids: operandi.mdd.attach, operandi.mdd.relink, operandi.mdd.export, menu.file.mdd ; template: concept ; since: 0.1.0 -->
# MDD point caches

An MDD cache stores the positions of a mesh's points at different times. Attach one to play the point motion on an editable mesh, or export a mesh's evaluated motion to a new `.mdd` file.

## Attach a point cache

1. Select the unlocked mesh in its rest shape with an empty **Mesh Stack**.
2. Choose **File > MDD Point Cache > Attach Cache…** and pick the `.mdd` file.
3. Scrub the **Timeline** to see **MDD Playback** move the points.

For a standard MDD, the first sample must match the mesh's rest points in order, at the file's precision. Rest points that coincide at that precision make the order ambiguous. This attach mode reads object-local metres relative to the pivot, with Y up and a left-handed coordinate system. If the rest shape or polygon topology below the row changes, the row reports a problem and passes the input mesh through.

Playback interpolates between stored times and holds the first and last poses beyond the cache's range. Set **Time Offset (seconds)** on the row to delay playback with a positive value or advance it with a negative value.

## Attach a Layout 2025.0.5 world cache

For the default Y-up MDD output of **MD Multi-Baker**, choose **File > MDD Point Cache > Attach Layout World Cache…** if you opened a scene (`.lws`) or the layer pivot is zero. A scene keeps the original LWO points and handles the pivot in the item transform. Leave the pivot out of the cache command in that case.

If you opened the object (`.lwo`) on its own, its editable points are relative to the layer pivot. For a nonzero pivot, open the picker with this command, replacing the numbers with the source layer pivot in XYZ file metres.

```text
operandi.mdd.attach space:layout-world pivot:1.25,-2.5,0.75
```

The cache's extra LWO rest row must match the editable mesh's rest points in order after adding any supplied pivot. Keep point numbering fixed throughout the bake. Its timed world samples play at their recorded scene seconds. Operandi uses the destination item's evaluated world transform to place the vertices, so its item motion and its parents' motion are already accounted for. This mode reproduces recorded world geometry and leaves the original item channels editable. Other Layout writer modes may use different coordinates.

## Find or replace a cache

1. Select the mesh that owns the **MDD Playback** row.
2. Choose **File > MDD Point Cache > Locate Cache…** if the saved file moved. Select the matching copy.
3. To use a new revision, choose **File > MDD Point Cache > Replace Cache…**. It must use the same cache format and its rest points must still match the original mesh in order.

The scene saves the file path. Locate or replace a cache to update the link and keep the playback row and its timing. Save the scene to keep the updated path. The playback row needs to be directly above **Base Mesh** for recovery.

## Export point motion

1. Select the mesh and set the scene's time range.
2. Choose **File > MDD Point Cache > Export Cache…** and pick a new `.mdd` file name.

Operandi samples the **Mesh Stack** once per frame in object-local coordinates. Every sample must use the base mesh's polygon topology and point order. The exported times follow the scene's clock in seconds. Use `operandi.mdd.export first:0 last:24` to pick the output file and write just those frames. Both ends are included. Operandi accepts caches up to 256 MiB.

### Bake for the Layout Object Space reader

For a standalone object with pivot-relative points, supply the source LWO layer pivot in XYZ file metres to export standard MDD with absolute LWO coordinates. Operandi adds that pivot to the local samples and writes one sample per scene frame at the original scene times. If you are baking a world-cache row, use the same item motion in both scenes to reproduce the world positions. Omit the filename to choose one in the picker.

```text
operandi.mdd.export space:layout-object pivot:1.25,-2.5,0.75 first:3 last:7
```

To use that standard MDD in Operandi, attach it with `operandi.mdd.attach space:layout-object pivot:1.25,-2.5,0.75`. The first sample must match the original rest points in order. Operandi removes the supplied pivot during playback. For a mesh opened as part of an `.lws` scene, use `space:layout-object` without the pivot argument for both export and attach. Entering the pivot again would offset the original LWO points twice.

In Layout 2025.0.5, use **MD Reader**, **Object Space**, **Y-up**, **Point Order**, **Meter** and **Frame Offset** 0. Bake at the target shot's frame rate over the full playback range. At 24 fps, Layout played a 25-sample export over the expected 25 frames. A sparse two-sample cache spanning one second reached its last pose at frame 1. The first timestamp set the start frame in the nonzero-pivot test. Check the start and end positions after attaching the dense export.

## Related

- [Time settings](../animation/time-settings.md)
- [Mesh Stack tool steps](../panels/mesh-stack-tool-steps.md)
