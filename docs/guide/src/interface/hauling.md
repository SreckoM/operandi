<!-- help-ids: FreeHaul, haul icon ; template: concept ; since: 0.1.0 -->
# Dragging tool values in the 3D view (hauling)

With a tool on, a drag in the 3D view away from the tool's handles can change one of its values: for example, a right drag sideways changes Polygon Bevel's **Segments**. This is called *hauling*. Each tool comes with a few of these, and you can choose your own for any number in its Tool Properties.

## The haul icon

Every number in a tool's Tool Properties (and in the Mini Properties) has a small mouse icon to its left, including the falloff and **Constrain to Background** rows under a tool:

- **Empty** until you point at the value's row, when a faint mouse appears: no drag changes that value yet. Click it to give it one.
- **A lit mouse with an arrow**: the lit button, dragged in the arrow's direction (sideways or up and down), changes that value. Point at the icon to see every button and direction that does.

## Choosing your own

1. Press a mouse button on a value's haul icon and drag sideways or up and down. That button and direction now also change this value. On a Mac, **Command**-drag stands for the middle button and **Command+Shift**-drag for the right.
2. Hold **Control** while you drag on the icon to make that button and direction change *only* this value, instead of adding it to what they changed before.
3. One button and direction can change several values at once: drag on each value's icon in turn. A drag in the 3D view then changes them all together, as one undo step.

Your choices last until you quit Operandi, unless you save them as the tool's default (see below).

## What a drag in the 3D view does then

- A button you gave a value changes it, instead of the tool's own drag for that button. The tool's handles, its on-screen controls and navigation still come first, and **Shift** drags still do what they did.
- A click without a drag does what it did before: with Move, Rotate, Scale or Transform a left or right click still places the Action Center, and a middle click still repeats the last step.
- **Control** makes a left or right drag ten times finer. A percentage snaps instead: **Control** lands it on whole percents and **Shift** on tens, at full speed.
- A value that is greyed out, or that reaches its limit, stays where it is while the others go on changing.

### Tools that keep the left button

Bridge, Spike, Polygon Reduction, the click-to-insert edge tools, Draw, Pen, Solid Sketch, the sculpt brushes and the Utility items (locators and the like) use every left click and drag themselves. Their values take the middle and right buttons only: the menu shows their left-button entries greyed. The falloff and **Constrain to Background** rows take the left button too while an editing tool such as Move or Bevel is on.

## Changing or clearing

Click a haul icon, with the left or the right button, for its menu. Its top part lists the six buttons and directions (**Left Drag Sideways**, **Left Drag Up and Down**, and so on for the middle and right buttons), with a tick by each one that changes this value now:

| Entry | What it does |
|---|---|
| An entry without a tick | That button and direction now change this value *instead of* the ones ticked before. Anything else it already changed, it keeps changing. |
| An entry with a tick | That button and direction stop changing this value. |
| A greyed entry with a tick | The tool's own drag changes this value with that button and direction. That can't be taken away. |
| **Clear This Hauling Assignment** | No drag changes this value any more. |
| **Clear All Hauling Assignments** | No drag changes any of this tool's values, the ones it came with included. A button with nothing left goes back to the tool's own drag. |

Changes made from the menu last until you quit Operandi, like the ones you drag, and **Undo** doesn't take them back: open the menu again to change them.

## Saving a tool's hauling

The bottom of the same menu keeps each tool's hauling between sessions:

| Entry | What it does |
|---|---|
| **Save Hauling as Default** | Saves what every button and direction changes for this tool now. Operandi starts with these next time. |
| **Load Default Hauling** | Puts back the tool's saved hauling, dropping changes made since. With nothing saved, puts back the tool's own. |
| **Restore Factory Hauling** | Forgets the saved hauling and puts back the tool's own. |

Changes you make after saving last until you quit, unless you save again.

## Related

- [Tool Properties](../panels/tool-properties.md)
- [Channel Haul](../animation/channel-haul.md), which does the same for animation channels
- [Action Centers](action-centers.md)
