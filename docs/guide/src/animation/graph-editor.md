<!-- help-ids: operandi.graph.open, operandi.graph.view, operandi.anim.editors ; template: panel ; since: 0.1.1 -->
# Graph Editor

The Graph Editor shows each animated channel as a curve, with time across and value up, so you can see and shape how a value changes between keys.

It opens as a window of its own. You can drag it onto another screen and resize it from any edge, and it reopens where you left it.

## Open it

- **F7**, in any selection mode. Press it again to close the Graph Editor.
- **Animate > Graph Editor**, or the **Graph Editor** button on the timeline (in the extended button row: click **»** at the left of the timeline's buttons).
- **Animate > Animation Editors** opens the tall timeline and the Graph Editor together.
- **Control+3** opens the **Panels** pie; pick **Graph Editor** to pop it up next to the pointer.

The Graph Editor shows the channels of the **selected items**. Nothing selected? The list says so: select an item in the viewport or the Items list first.

## Parts of the window

1. **Toolbar** (top): **Frame** and **Value** fields for the selected keys, **Key** and **Key Keeping Shape**, slope buttons, **Break Handles** / **Unify Handles**, the **In** and **Out** slope menus, **Pre** and **Post** behaviour menus, **Cycle**, **Box Scale**, **Retime**, envelope presets, and **Set Frame…**, **Set Value…**, **Scale Keys…**.
2. **Channel list** (left): every keyable channel of the selected items. Animated channels show a red ◆. Click a channel to show only its curve; Shift-click or Ctrl-click adds more. With no channel picked, every animated channel shows.
3. **Graph** (middle): the curves. X channels are red, Y green, Z blue. Keys are white, keys with broken handles magenta, selected keys orange. The orange line is the current frame.
4. **Time strip** (under the graph): click or drag it to change the current frame.
5. **Bottom bar**: view switches (**Normalised**, **Stacked**, **Isolate**, **Velocity**, **Link Related**, **Speed**), **Show Shadow**, **Animated Only**, **Lock List**, the shadow buttons and **Fit**.

## Select keys

| Do this | To |
|---|---|
| Click a key | Select it. |
| Shift-click | Add to the selection. |
| Ctrl-click | Remove from the selection. |
| Drag on empty graph | Box-select the keys inside. |
| Double-click a key | Select every key on its curve. |
| Click empty graph | Clear the selection. |

The Graph Editor and the timeline share one key selection, so keys you pick here are picked there too.

## Move keys

1. Press on a key and drag. It moves in time and value; the key is selected first if it wasn't. The curve reshapes as you drag, showing what you get when you let go.
2. Release to keep the move as one undo step, or press Esc to cancel.

In **Normalised** and **Stacked** views, a key drag changes time only. With **Link Related** on, related keys at the same frame follow the time change.

Middle-drag moves keys in value only, right-drag in time only. These work on empty graph too, and move the selected keys.

For exact numbers, type in the toolbar's **Frame** or **Value** field and press Enter. With several keys selected and different values, the field shows **(mixed)**.

**Ctrl+Shift+drag** a selected key to drop copies where you let go; the originals stay.

## Add and delete keys

- **Middle-click** (or **Ctrl+Alt+click**) on the graph adds a key to the nearest curve at that frame. On the curve, the key keeps the curve's value; off it, the key takes the value under the pointer.
- **Key** (toolbar) keys every shown channel at the current frame. **Key Keeping Shape** does the same without changing the curves' shape.
- **Delete** or **Backspace** over the graph deletes the selected keys.

## Shape the curve

Select a key to see its handles, then drag a handle end to change the slope. A longer handle pulls the curve further. The curve follows the handle while you drag. Release to keep the change or press Esc to cancel.

- **Slope buttons**: **Auto**, **Manual**, **Smooth Flat**, **Auto Flat**, **Flat**, **Linear**, **Stepped**. Right-click **Linear** for **Linear In** or **Linear Out**.
- **Break Handles** lets each side of a key move on its own (the key turns magenta). **Unify Handles** joins them into one straight line again.
- **Shift+double-click** a key to reset its handles to Auto.
- **In** / **Out** menus set one side's slope. **Out** is greyed while the handles are unified, because it follows **In**.

## Before and after the keys

**Pre** and **Post** set what a curve does before its first key and after its last: **Constant**, **Linear**, **Repeat**, **Oscillate**, **Offset Repeat**, **Reset** and their smooth versions. **Cycle** makes the last key match the first, so a repeat loops without a jump. Its button is lit while cycle is on for the selected channels (or the channels of the selected keys); click it again to turn cycle off.

## Look around

| Key or mouse | Does |
|---|---|
| A | Fit every shown key. |
| Shift+A | Fit the selected keys. |
| F | Fit time only. |
| Shift+F | Fit values only. |
| N | Normalised on or off. |
| Mouse wheel | Zoom at the pointer. |
| Alt+middle-drag or Alt+right-drag | Pan. |
| Alt+Shift+middle-drag | Zoom values. |
| Alt+Shift+right-drag | Zoom time. |
| Ctrl+Alt+right-drag | Zoom to the box you draw. |
| Your 3D view's left-button pan and zoom | Pan, and zoom time and values together. With **Operandi (native)** navigation that is Alt+Shift+left-drag and Alt+Ctrl+left-drag. |

The keys work while the pointer is over the graph.

- **Normalised** squeezes every curve into the same band, so channels with very different values are easy to compare.
- **Stacked** gives each curve its own row. Ctrl+wheel changes how many rows fit; Shift+wheel scrolls through them.
- **Isolate** shows just the selected key's curve (or the first curve when no key is selected).
- **Velocity** draws how fast the one shown curve changes, in cyan. **Speed** draws how fast the item moves and updates while you drag a position key or handle.

## Scale and retime

- **Box Scale** puts a box around the selected keys. Drag an edge to scale time or value, Ctrl-drag a corner to scale both, or drag inside to move them.
- **Shift+right-drag** scales the selected keys in time around where you pressed; **Shift+middle-drag** scales their values.
- **Retime**: click the time strip to drop markers. Drag a marker and the keys between its neighbours stretch or squeeze to follow. Right-click a marker to remove it.

## Shadows and presets

A shadow is a faded copy of a curve, handy for trying a change and comparing. Use the shadow buttons to **Copy to Shadow**, **Swap with Shadow**, **Replace** or **Clear**, and **Show Shadow** to see it.

The envelope presets button saves the shown curves as a preset (**Save Envelope…**) and puts a saved one back on the shown channels at the current frame.

## Right-click menu

Right-click the graph for **Cut**, **Copy**, **Paste** (also **Paste Insert** and **Paste Replace**), the slopes, **Break Handles**, **Unify Handles**, **Auto Weights**, **Invert**, **Delete**, **Interpolation**, **Euler Filter**, **Simplify** and **Bake**. Right-clicking a key adds it to the selection first.

## Related

- [Channel status lights](channel-status-lights.md)
- [Channel panel](channel-panel.md)
- [Time settings](time-settings.md)
- [Animate menu](../menus/animate.md)
