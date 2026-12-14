<!-- help-ids: Channels ; template: panel ; since: 0.1.2 -->
# Channels

The **Channels** panel lists every channel of the selected items, one row
per channel: their position, rotation and scale, their other settings and
their user channels. It is where you find a channel to key, link or drag
into the Schematic. It sits beside **Properties** in the Model and Animate
layouts; add it anywhere with **+** > **Data Lists** > **Channels**, or open
it as a floating palette from **Layout** > **Palettes**.

## Parts

| Part | What it does |
|---|---|
| **Lock** (padlock) | While on, the list keeps the items it shows when you select others. |
| **Load Selected** | While locked, puts the selected items at the top of the list. |
| **Group Members** | Lists the members of the group picked in the **Groups** panel instead of the selection. |
| **Animated Only** | Shows only animated channels. |
| **Transform** | Shows or hides position, rotation and scale. |
| **Item Channels** | Shows or hides every channel that isn't position, rotation or scale. |
| **Search** (funnel) | Opens the search row: type part of a channel name to narrow the list. |
| **Options** (gear) | **Group by Item** or **Flat List**, **Show Merged** (one row per channel for all the listed items), **Show Group Members** and **Show Add Transform Entries**. |
| Name heading | The first listed item's name, or "Name, etc." when there are more. |
| Item rows | One per item, in bold. Its **Position**, **Rotation** and **Scale** sit in their own rows under it, each with a greyed **Transform** row (added transforms sit among them in stack order), then the item's type with its matrices and other channels, user channels last. |
| Add rows | **(add position)**, **(add rotation)** and **(add scale)**. A click adds another transform of that kind at the top of the item's transform stack, listed as its own node (for example **Position (Cube) (2)**) above the item's own. Right-click an added node to **Reset Transform** or **Delete Transform**. Hide the add rows in **Options**. |
| **Value** | The channel's value as plain text. Driven values are blue. |
| **S** | A mark for the channel's state: nothing at its default, a grey dot for a changed value, green when animated, red on a key, a gear for values Operandi works out, and an arrow for a channel link. Hover it for the words. Click it to set a key here. |
| **Source** | Where the value comes from: **keys**, **edit** (changed, not keyed yet), **link**, or the render pass that holds it. |
| **Haul** | Which mouse button and direction drive the channel in a 3D view while [Channel Haul](../animation/channel-haul.md) is on. A selected channel with no choice of its own shows the left button, sideways. Press a mouse button on the cell and drag sideways or up and down to choose that button and direction: it selects the channel and turns Channel Haul on. Click the cell (left or right button) for its menu: pick one of the six buttons and directions to use that one instead (the ticked one is the channel's now; picking it again clears it), or **Clear This Hauling Assignment** and **Clear All Hauling Assignments**. A row for several items whose channels differ shows a solid mouse with an any-direction arrow. Choices are saved with the scene and can be undone. |

Right-click a column heading to show or hide **Value**, **S**, **Source**
and **Haul**. Drag a heading sideways to move its column.

## Common tasks

- **Select a channel**: click its name. **Shift**-click selects a range;
  **Control**-click (**Cmd**-click on a Mac) adds or removes one. Click an
  item's or a Position row's name to select all its channels.
- **Key a channel**: click its light in the **S** column. Clicking a red
  light again leaves the key where it is.
- **Select a whole set**: double-click a channel to select it with the
  rest of its set, such as Position X, Y and Z.
- **See a channel's links**: a linked channel has a **+**; click it to list
  what it reads from and what it drives.
- **Clear the item selection**: press **Esc** with the pointer over the
  panel.
- **Change a value**: select the row, then click the value and type. **Enter** keeps it, **Esc**
  cancels. On/off channels read **True** or **False** and flip with one
  click. Choices and item links show a small arrow; click to open the list
  (long lists have a filter). Text channels take typed text. Numbers stay
  inside the channel's minimum and maximum. One **Undo** takes it back.
- **Greyed rows**: a locked channel's name and dividers show greyed and
  can't be edited here. A value driven by a link is blue.
- **Edit several items at once**: select them, turn on **Options** >
  **Show Merged**, and change the row. Values that differ show
  **(mixed)**.
- **Drag channels into the Schematic**: press on a channel's name and drag
  it onto the **Schematic**. It appears there as a port on its item. If the
  row is selected, every selected channel comes along; otherwise only that
  row. Press on the name, not on the value or the light, and drag a few
  pixels before it picks up (a plain click still selects).
- **Add channels to a channel set or pass group**: drag the name onto a
  pass group's rows in the **Groups** panel. The group's row is outlined
  while you hover; let go to add the channels.
- **Keep a list while you select other things**: turn on **Lock**.

## Right-click menu

Right-click a channel's name or its **S** light. The menu acts on every
selected channel when the one you clicked is selected, else on the one you
clicked. An entry that can't apply is greyed, and its hover text says why.

| Entry | What it does |
|---|---|
| **Cut**, **Copy**, **Paste** | Copy keeps the value. Cut copies, then puts the channel back to its default. Paste goes only onto the same kind of channel: an angle onto an angle, never onto a distance. |
| **Graph Editor**, **Channel Links**, **Groups** | Open that panel as a floating palette. |
| **Add to Current Channel Set**, **Add to Current Pass Group** | Add the channels to the current set or pass group. |
| **Lock** / **Unlock** | A locked channel can't have its value changed (typing, Paste, Cut, Remove Value, Remove All, scripts). Keying it still works. |
| **Add Key**, **Remove Key** | Key the channel at the current time, or take that key away. Remove Key is greyed when there is no key here. |
| **Next Key**, **Previous Key**, **First Key**, **Last Key** | Move the current time to a key of the selected channels. |
| **Bake** | Puts a key on every frame of the current range. |
| **Remove Value** | Deletes all keys and leaves the channel at its **first key's** value. |
| **Remove All** | Deletes all keys and puts the channel back to its default. |
| **Select Input Items**, **Select Output Items** | Select the items that drive the channels, or the items they drive. |
| **Add Channel to Schematic** | Shows the channels as ports on the Schematic. |

Clicking a light only adds a key. Taking one away is **Remove Key** here.

With the pointer over the panel, **S** keys the selected channels, **I**
selects their input items and **O** their output items. You can change
these in the Input Map.
