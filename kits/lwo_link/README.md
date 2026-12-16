# LWO Link

This kit adds three palettes to **Kits > LWO Link**. It needs an Operandi build with the `operandi.lwoLink` command. Install the folder containing this `kit.toml` and enable **LWO Link**. The palettes use the host's API 2 file pickers and command buttons. They run only when you click a button.

- **Create Link…** writes selected meshes into a new LWO3 file. Choose a new filename. Load it into a shot and save that shot if you want to link the scene too.
- **Import or Reconnect…** opens an existing object and an optional matching shot. **Import and Link** adds layers. **Reconnect Selected Link** associates a selected link with a matching copy or attaches the shot. To start from Layout 2025, see [Operandi Checkpoint](layout/README.md).
- **Transfer Changes…** uses the link on the selected mesh. **Check Changes** reports differences. Enter one or more channel names separated by commas, such as `geometry,uv`. The other names are `weights`, `morphs` and `materials`. Send creates a new revision. Open the new shot or object separately. Receive reads the linked object from disk, so save changes there first.

For further checkpoints from the current object and shot, choose both new files and press **Use New Checkpoint**. The link checks the pair and retains the channel differences for review. Use **Receive Changes** to apply them.

Save the native scene to keep the link. Each transfer covers the linked object, including its other layers. Review both copies before using **Resolve Conflicts**. Its buttons explicitly replace changes on the receiving side for the listed channels. That choice applies to one transfer. Changes to topology or incompatible dependencies can still block a transfer. **Detach Selected Link** leaves files on disk.
