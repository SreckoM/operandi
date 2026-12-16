# LWO3 import checks

Use a generated LWO3 object with a disconnected red Standard node, a connected grey Principled BSDF and a Scalar wired to Roughness.

1. Open the object. Verify the grey material in the Shader Tree and check its smoothing and vertex normal map.
2. Compare copies with surface NSTA 0 and 1. Both follow the connected Scalar in 2025.0.5. Disconnect the wire to see the stored roughness. Change roughness in the Shader Tree and check the viewport follows it (UIC-244).
3. Save an .opscene copy and reopen. Check the edit and the material group’s LWO3 source tags survive.
4. Import into a second scene. Check selection, undo and redo. Cancel a file choice and check a damaged file leaves the scene unchanged.
5. Open an LWS scene referring to the same object. Check the same surface and UV seams. Export LWO2 to a new name and check the original is untouched.

## Export

6. Choose File > Export > LWO3 (.lwo) on the edited scene. Cancel once, then write a fresh file. Check the document name and undo history stay unchanged. Check the report identifies preserved and converted materials (UIC-244).
7. Load the copy in Layout 2025. Check the connected Principled surface and edited roughness. Save a separate object copy and compare surface values, layers and maps. Keep the original for comparison.
8. Reopen the unedited material, move the mesh and export again. Verify the report names the preserved network. In Layout check the unused Standard node and the Scalar connection. Compare a Scalar wired to Luminous at zero and one against a disconnected control.
9. Connect Image Color to Principled Color with a named UV map. Save, open in Operandi and check the image layer. Save and reopen the native scene. Export once unchanged, then change roughness and export again. Check the image, UV name, disconnected nodes and wires in Layout 2025. Relink a picture with a longer name and check both clip paths.
10. Share one UV image across Color, Roughness (green), Metallic (blue) and Bump. Connect a NormalMap to Normal. Reopen the native scene. Export unchanged and compare all wires. Swap the scalar channels, disable Normal, then assign another picture to just Roughness in separate copies. Confirm other inputs still use the first image in Layout 2025. Check that an unused node survives and that the exported clips include both pictures.
11. Set different U and V repeats, mirror one axis and clamp the other. Fade the texture and adjust bump amplitude. Verify in Layout 2025. Rotate one layer and check for a new UV map alongside the untouched original. Compare linear and sRGB clip settings before and after native save and reopen.
12. Feed Checkerboard and Wood through a Mixer into Color. Change a packed roughness channel, then replace Color in a separate copy. Check the report counts against the Layout graph. Keep both branches feeding the Mixer even when its output is disconnected. Compare unchanged renders.

## LWO Link

1. Install and enable kits/lwo_link. Create from two selected meshes at a fresh path containing spaces. Cancel the file picker first. Verify empty selection and existing files are refused.
2. Checkpoint a generated Layout 2025 shot containing a weighted mesh, IK chain, animated goal and separate morph target. Import the checkpoint pair, save and reopen the native scene. Rename a linked layer. A duplicate must never send as the original.
3. Send two point edits, each followed by a no-op send. Open each shot separately and check object paths, instance IDs, key values and bone positions at frames 0, 6, 12 and 24. Confirm the old files survive.
4. Change a supported scalar connection in Layout and checkpoint again. Adopt the new pair and receive materials only. Check the node graph on export. Undo and redo. Check conflicting point edits, missing layers and changed topology before and after explicit conflict resolution.
