<!-- help-ids: Properties ; template: panel ; since: 0.1.0 -->
# Properties panel

The **Properties** panel shows the settings of the selected item. With
an item selected, tabs down its right side switch between pages of
settings. The active tab has an accent-coloured name and a thin accent
line on its right edge.

To return from a Mesh Stack step's or selection step's Properties to its
mesh's own tabs, click the mesh in **Items** again.

![The Properties panel for a selected mesh item](../images/panel-properties.png)

## Pages (for a mesh item)

| Tab | Holds |
|---|---|
| **Mesh** | The item's name, **Item Transform** (position, rotation, scale and shear, with **Reset** and **Freeze**), **Subdivision** and **Render** (motion blur settings for this item, folded shut until you open it). |
| **Surface** | Smoothing and other surface settings. |
| **Display** | How the item draws in the 3D view. |
| **Assembly** | Settings for the item's place in an assembly. |
| **User Channels** | Channels you add yourself (**Add User Channel...**). They are the same channels the **Channels** panel lists, so you can key and link them; **✕** deletes one. |
| **Tags** | Tags on the item. |

An item imported from a USD file shows where it came from as a grey line
on its first page, for example "From USD: set.usda, /World/Chair_01
(reference to chair.usda)": the file you opened, the item's path in it,
and the references, payloads, variants or sublayers that brought it in.
Point at the line to see the file's full path. You can't edit it. A
copy of the item (Duplicate, Merge, Unmerge pieces) doesn't have one,
because it is a new item.

Other kinds of item (cameras, lights, the render item) show their own
pages. A shader tree layer's settings show here when you click it in the
[Shader Tree](shader-tree.md).

When **Shader Tree** is the front tab in its group, **Properties** shows
its selection even if **Mesh Stack** is open in a separate panel. If
you haven't selected a layer or tree item, **Properties** prompts you
to select a layer and leaves the side strip empty.

Every Shader Tree layer (materials, shaders, groups, textures, render
outputs) and the **Environment** also end with **User Channels** and
**Tags** tabs.
**User Channels** works like a mesh item's: **Add User Channel...** makes a channel of
your own on that layer, which you can key and link like any other.
**Tags** holds notes and tags of your own (**Add Tags**, **Remove Tags**),
like an item's.

In a narrow panel, a label too long to fit beside its field sits on its
own line above it, and the field takes the whole width underneath. A
value with X, Y and Z rows keeps its letters: the name (Rotation
(degrees), Scale Factor) goes on the line above, and "X" stays beside its
field, lined up with Y and Z.
Anything cut short with "…" (a label, a checkbox's text, a tool
button's name) shows in full in its tooltip.

## Camera Effects

Select the render camera and open **Camera Effects**. Each section has its own **Enable** checkbox.

- Under **Depth of Field**, turn on **Enable** to blur objects away from the **Focus Distance** in a Cycles render. A lower **F-Stop** gives a shallower depth of field.
- Under **Motion Blur**, turn on **Enable** to blur anything that moves while the shutter is open in a Cycles render. **Shutter** is how long the shutter stays open, in frames (0.5 is half a frame). **Shutter Position** says whether the shutter opens at the frame (**Start on Frame**), closes at it (**End on Frame**) or is centred on it. **Rolling Shutter** set to **Top to Bottom** opens the image a row at a time, like a phone camera; **Rolling Shutter Duration** sets how much of the shutter time that sweep takes.
- Under **Clipping Plane**, turn on **Enable** to show only geometry between **Clipping Distance** and **Far Clip**.

You can use any of these effects on its own or together. Press **F9** to render.

Motion blur works on final renders (**F9**), not in the live Preview. Each mesh item's **Mesh** tab has a **Render** section for it:

- **Motion Blur Steps** (1 to 7): more steps follow curved or fast movement more closely, at the cost of a slower render. 1 suits straight movement.
- **Deformation Blur**: also blurs changes in the mesh's shape (a bending arm, not just a moving item). Turn it off to blur only the item's movement.

Lights don't blur yet, and an item that is displaced blurs its movement but not its change of shape.

## Common tasks

- **Load a Backdrop image**. Select the **Backdrop** in **Items**, or press
  **5** and click an exposed part of the backdrop in the 3D view. Click its
  **Image** field, open **Add Clip** and choose **(load image)…**.
  The picker accepts PNG, JPEG, TIFF, OpenEXR, HDR, TGA and BMP.
- **Trace a Backdrop in front of the model**. Press **O** over a 3D view
  to open its **Viewport Properties**, and on the **Visibility** tab turn
  on **Backdrop Overlay** (under **Show Backdrop**). In that view the
  picture now draws on top of the meshes and grid. Raise the Backdrop's
  own **Transparency** to see the model through it, for example 50 %.
  Other views keep the picture behind the meshes.
- **Type an exact value**: click a field, type, and press **Return**.
  Fields take expressions, such as `250 mm` or `1 m/4`. A number typed
  after the shown value replaces it: `0 m` with `1` typed after it
  becomes 1 m. Nothing changes
  until you press **Return** or **Tab**, or click somewhere else; **Esc**
  puts the old value back.
- **Nudge a value**: drag the small arrows at a field's right end to
  change it as you drag (**Shift** coarser, **Option** finer; a percentage
  snaps to whole percents with **Control** and to tens with **Shift**), or click
  them to step it once: the right arrow up, the left arrow down. A click
  steps a distance by 10 cm, an angle by 5°, a percentage by 5% and a
  plain number by 0.1; whole numbers step by one. Hold **Shift** to step
  ten times as far. Each click or drag is one undo step.
- **Link X, Y and Z**: click the chain at the end of the first row, so
  changing one changes all three, whether you type a value or drag a
  row's arrows. Tool Properties X, Y and Z rows (such as Move's
  Position) have the same chain.
- **Animate a value**: click the dot before a field to set a key on it.
  Right-click a row for Add Key, Remove Key, Remove Animation, Reset and
  Bake; on a selected row they act on every selected channel.
- **Haul a channel**: drag on the small mouse at a number row's left
  edge with a mouse button, sideways or up and down. That button and
  direction then change the channel when you drag in a 3D view, and
  [Channel Haul](../animation/channel-haul.md) turns on. Click the mouse
  to clear it.
- **Select channels**: click anywhere in a row's label area (not just on
  the letters, so a short "Y" or "Z" row is easy to hit) to select that value; its
  status light gets an orange bar. **Shift**-click another label to
  select every row in between, **Cmd**-click (**Ctrl** on Windows and
  Linux) to add or remove one row, or press a label and drag up or down
  over the others to select every row from there to the pointer (drag
  back to let rows go again; hold **Cmd** to add them to the selection).
  Dragging a selected label straight out of Properties, without passing
  another row, takes the selected channels into the
  [Schematic](../rigging/schematic.md).
- **Copy values to another item**: select the channels, point at
  Properties and press **Cmd+C** (or right-click one of them and choose
  **Copy**). Select the other item, point at Properties and press
  **Cmd+V** (or right-click and choose **Paste**). Each channel takes the
  copied value of the same name; if you select rows on the other item
  first, only those take a value. One **Undo** takes it back. Away from
  Properties, Cmd+C and Cmd+V copy and paste geometry as before.
- **Save and load presets**: the small menus at the top of the panel
  keep settings for the kind of thing selected (a mesh, a spot light, a
  material…). **One Tab** saves the values of the tab on show under a
  name you type ("(new for Spot Light)"); **All Tabs** saves every tab,
  or only the tabs you tick. **All Tabs** is available when exactly one
  item or shader layer is selected. Pick a saved preset from **One Tab**, **All
  Tabs** or **Presets** (every preset for this kind) to load it onto the
  selected items: each value goes onto the setting of the same name, and
  one **Undo** takes it back. Pasting values and loading a preset both follow
  your **Auto Key** setting. With **Animated**, either action updates the
  keys on channels you already animate. **(rename)** and **(delete)** tidy the list.
  Presets are yours, not the scene's: they stay after a restart and work
  in every scene. They hold the settings that have a status dot; text
  fields and links to other items aren't saved yet.
- **Freeze** the transform into the mesh, or **Reset** it to zero, with the
  **Reset** and **Freeze** buttons under **Item Transform**: each opens a
  list of Position, Rotation, Scale and All.
  On an animated (or baked) channel, Reset also sets a key with the reset
  value at the current frame, replacing a key already there; keys on other
  frames stay. A channel without keys is just set. Auto Key makes no
  difference.

## Related

- [Items list](items-list.md)
- [Interface](../interface/window.md): part 12 is the Properties panel
