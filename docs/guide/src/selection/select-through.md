<!-- help-ids: Select Through, componentMode.autoSelect ; template: concept ; since: 0.1.0 -->
# Select Through

**Select Through** lets you pick something new while **Move**, **Rotate**,
**Scale** or **Transform** is on, without dropping the tool first.

## Turning it on

Click its button, the first of the four small switches just left of
**Vertices** on the **Mode bar**, or run the **Select Through** command (type
it in the command line, or give it a key in **Edit > Input Map…**). The
button is lit while it is on. It is off until you turn it on, and it stays
as you left it.

## What a press does

With Select Through on and a transform tool on:

| You press on | What happens |
|---|---|
| a handle | the handle drags, as always |
| an item (**Items** mode), or a point, edge or polygon (**Vertices**, **Edges**, **Polygons**) that isn't selected | it becomes the selection, and the same drag moves it |
| something already selected | the drag moves the whole selection |
| empty space | the drag moves the selection; the selection stays |

The step you made before picking something new is kept, as if you had
dropped the tool. Picking and moving are separate undo steps.

**Shift**-press on a point, edge, polygon or item adds it to the selection,
and **Ctrl**-press removes it; the tool stays on. In empty space **Shift**
and **Ctrl** keep their usual tool jobs (**Shift** continues the last move,
**Ctrl** keeps the drag to one axis).

## The other selection switches

The four small switches left of **Vertices** are, in order:

| Switch | When it is on |
|---|---|
| **Select Through** | as above |
| **Lasso Partial** | the lasso also takes edges and polygons it only partly covers (hold **8** while lassoing for just one lasso) |
| **Shortest Path** | **Shift**-click adds the element and the shortest path to it ([Between and shortest path](between-and-paths.md)) |
| **Auto Select** | with nothing selected in **Vertices**, **Edges** or **Polygons** mode, a click on another kind of element switches to its mode and selects it |

**Auto Select** works only in **Vertices**, **Edges** and **Polygons** mode. In
other modes its button is greyed, and it is still on when you come back.
With something already selected, clicks work as usual. It acts on plain
clicks with no tool on.

## Related

- [Selection modes](selection-modes.md)
