<!-- help-ids: Select Through ; template: concept ; since: 0.1.0 -->
# Select Through

**Select Through** lets you pick something new while **Move**, **Rotate**,
**Scale** or **Transform** is on, without dropping the tool first.

## Turning it on

Run the **Select Through** command (type it in the command line, or give it
a key in **Edit > Input Map…**). Running it again turns it off. It is off
until you turn it on, and it stays as you left it.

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

## Related

- [Selection modes](selection-modes.md)
