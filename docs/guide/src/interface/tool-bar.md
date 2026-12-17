<!-- help-ids: Toolbox, operandi.toolbox.mode, operandi.toolbox.buttons, operandi.toolbox.tabOrder, Tool Tabs ; template: panel ; since: 0.1.0 -->
# The tool bar

The tool bar on the left holds the tools of the tab you picked. It has
three modes. **Open** shows each tool's icon and name. **Compact** shows
one narrow column of icons, so the view gets more room, and the tool's
settings pop out only while you use a tool. **Collapsed** shows only the
tabs; a tab opens a list of its tools beside it, each with its icon and
name. You can change how the buttons look in **Compact** and in
**Collapsed**: icons only, icons and text, or text only.

## Parts of the tool bar

1. **Transform row** (**Open** only): **Transform**, **Move**, **Rotate**
   and **Scale**, with **Mesh Cleanup...** and **New Mesh** under them.
   Their keys (**Y**, **W**, **E**, **R**) work in every mode.
2. **Tools**: the buttons of the tab you picked. In **Open** each one shows
   its icon and name, with a label above each group. In **Compact** they
   show as one column of icons in the same order, the groups split by a
   small gap. Rest the pointer on an icon to see its name. There is no
   scroll bar in either mode: scroll the tools with the mouse wheel, or
   drag them up and down. Flick them (drag quickly and let go while still
   moving) and they keep scrolling, slowing to a stop or stopping at the
   end of the list; press anywhere on the tools to stop them. A small
   arrow at the top or bottom means there are more tools that way; click
   it to scroll a page. A button without an icon shows its initials. **Compact** leaves the keys off
   its buttons; to show them, open the tab's form in the **Form Editor**
   and turn on **Keys in Compact**.
3. **Tool Tabs**: a strip of tabs down the right side of the tools, inside
   the tool bar. The tabs pick which tools show. In **Open** they start
   under the shared rows and stop where **Tool Properties** begins,
   which takes the tool bar's full width below them. In **Compact** the
   tabs start below the viewport header, beside the tool icons. They
   always show and move with the tool bar. In UI build mode they have no
   pad of their own. (A layout saved with the tabs
   moved out on their own opens with them back inside.) In
   **Collapsed** the strip is all of the tool bar: it always shows, in a
   narrow column of its own, and the view starts right after it, so the
   tabs never cover the view's menus, axes or info text. The tabs start
   below the view's header row, level with the top of a tab's pop-out,
   leaving the corner beside the header empty.
4. **Tool Properties**: the active tool's settings. In **Open** they sit
   under the tools. In **Compact** they open as a popover when you pick a
   tool and stay until you drop the tool. It opens at least as wide as the
   tool bar is in **Open** by default, however narrow the bar is. Drag its
   title strip to move it and its bottom-right corner to resize it; it
   comes back where and how big you left it, even after a restart. Its
   circle drops the tool.
   **Collapsed** uses the same popover.

Stacked buttons (the ones with a small corner mark) work the same in every
mode: click to use the tool shown, hold the button or right-click it to
pick another one, which then shows on the button. Their list closes as
soon as the pointer leaves both the button and the list.

The thin, darker bar down the tool bar's right edge, beside the tabs and
**Tool Properties**, is the tool bar's grip: it lightens under the
pointer. Drag it to resize the tool bar in **Open**, or to switch between
**Open**, **Compact** and **Collapsed**. In **Collapsed** it runs down the
right edge of the tabs.

## Common tasks

### Switch modes

Drag the tool bar's right edge (the right edge of the tabs in
**Collapsed**); the pointer turns into a resize arrow over it. This edge is the tool bar's only handle: the line between
the tool bar and the view doesn't drag. In **Open** dragging the edge
sizes the tool bar, smoothly, all the way down to one icon wide, where
it becomes **Compact**. On the way the buttons adapt: rows of icons wrap
onto more lines, names shorten with "…" and then leave just the icon
(the name stays in the tooltip), group labels shorten, the
**Transform** row wraps two to a row and then hides (its keys still
work), and below about 150 points **Tool Properties** opens as a popover
instead of under the tools. Drag further in and it snaps to
**Collapsed**. Drag outward to go back: out of **Compact** the tool bar
is **Open** again at once and follows the pointer. One drag can go all
the way and turn back without letting go; on the way through, the drag
holds in **Compact** for a moment, so it's easy to stop there. **Layout
> Tool Bar** has the three modes too.

Dragging outward stops once every button shows whole, with its full
name and key and each row on one line: any wider would only add empty
space. Resizing the window doesn't change the tool bar's width: the
views take the difference.

Switching keeps the tool you are using and the tab you are on. Each layout
remembers its own mode, and layouts saved before the modes existed open in
**Open**. To switch with a key, give **operandi.toolbox.mode** with
**open**, **compact** or **collapsed** a shortcut in the input map; the
command on its own steps to the next mode.

### Use a tool from the Collapsed tool bar

1. Point at a tab (or click it). Its tools open right beside that tab,
   centred on it, one tool to a row with its icon and name, under the
   same group labels as in **Open**. The pop-out is just wide
   enough for the longest tool name in your tabs, and only as tall as its tools; a tab
   with more tools than fit scrolls. Hover a button for the tool's keys
   (the pop-out shows no keys on its buttons); **Shift** and **Ctrl**
   switch a button to its other versions, as in the other modes. The
   pop-out stays inside the view: it never covers the view's header row,
   and near the bottom it moves up so all of it shows.
2. Click a tool. The pop-out closes and the tool's **Tool Properties**
   open in their popover, which stays until you drop the tool.

If you move away without picking a tool, the pop-out closes.

### Change how the buttons look

**Compact** and **Collapsed** each have a button style with three
choices:

| Style | What each button shows |
| --- | --- |
| **Icons only** | The tool's icon. Rest the pointer on it to see the name. |
| **Icons + Text** | The icon, then the tool's name. |
| **Text only** | The tool's name. |

At first **Compact** uses **Icons only** and **Collapsed** uses **Icons +
Text**. To change them:

1. Open **System > Form Editor**.
2. Select one of the toolbox's forms (any tab, for example
   **toolbox.create**), or nothing at all.
3. Under **Tool Bar Buttons**, pick a style for **Compact** and one for
   **Collapsed**.

With names, **Compact** widens to fit the longest name in your tabs; with
**Icons only** it is one icon wide again. In **Collapsed**, **Icons
only** makes the pop-out one icon wide, still one tool to a row. Keys stay
in the tooltips. **Open** isn't affected: each form keeps its own look
there.

The styles belong to the layout, like its mode: each layout remembers its
own, and layouts saved before they existed get the defaults. To set them
with a key or a script, use **operandi.toolbox.buttons** with the mode
(**compact** or **collapsed**) and the style (**icons**, **both** or
**text**), for example `operandi.toolbox.buttons compact both`.

### Reorder the tabs

Drag a tab up or down the strip. A line shows where it will go when you
release it. To cancel, press **Esc** or release outside the strip. A
click still opens the tab. Each tool set keeps its order across layouts
and restarts. **Ctrl+Tab** steps through the tabs in their new order.
To go back to the built-in order, right-click any tab and choose
**Reset Tab Order**.

To read a set’s order from a script, use `operandi.toolbox.tabOrder Model ?`.
To apply it again, pass the comma-separated names in braces in place of
`?`. Use `default` to reset that set.

### Other panels in the tool bar's column

You can dock another panel (**Properties**, for example) into the tool
bar's column, between the tools and **Tool Properties**. The tool bar
still narrows and switches modes as usual: while it is narrow (**Compact**,
**Collapsed**, or **Open** below about 150 points) the docked panel hides
along with **Tool Properties**, and it comes back when the tool bar is
wide again.

### Keep Tool Properties in a panel of its own

If you'd rather have **Tool Properties** somewhere fixed, add it as a
panel: click **+** on the panel group beside **Scenes** and choose **Tool
Properties**. You can tear that tab off, dock it or float it like any
other panel. While it is anywhere in the layout, the tool bar shows no
Tool Properties in any mode: no section under the tools in **Open**, no
popover in **Compact**, and in **Collapsed** the tab's pop-out shows just
the tools and closes when you pick one. Picking a tool never switches
tabs to bring the panel forward. Close the panel to get the tool bar's
own Tool Properties back.

### Change the timings

**Preferences > Defaults > UI** has two settings for the tool bar:

| Setting | What it does | Default |
| --- | --- | --- |
| **Compact Tool Name Delay** | How soon a tool in the **Compact** tool bar shows its name. | 250 ms |
| **Button Stack Hold Time** | How long to hold a stacked button before its list opens. | 350 ms |

## Related

- [Interface](window.md)
- [Tool Properties](../panels/tool-properties.md)
