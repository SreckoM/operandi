# Viewport zones and the Windows pie: GUI checks

For Leo, Jason or Codex (Claude can't click Operandi). Use the QA app from
`scripts/bundle-dev.sh` with its own data folder (`OPERANDI_DEV_DATA`),
never your installed app. Start on the Model layout with a cube. "Alt" is
the Option key on a Mac. Each line: do this → expect that.

## The pie

1. Pointer over the 3D view, hold Alt+Space → a pie opens: Left Viewport
   on the left (W), Right Viewport on the right (E), Lower Viewport at the
   bottom (S); the other slots are layouts, Model at the top and marked.
2. Ctrl+Space still opens the View pie, unchanged.
3. Edit > Input Map, search "Pie" → **Pie: Windows** with Alt+Space; no
   clash banner.
4. Pick another layout from the pie → it switches; the pie marks it.

## Zones

5. Note the 3D view's size. Pie → Left Viewport → a zone opens left of the
   views (about 40% of their width) showing the Preview; with Cycles the
   Preview starts rendering in it, and no Preview window opens.
6. Pie → Right Viewport → Mesh Stack on the right, from the top down to the
   bottom of the work area (beside where the Lower Viewport will be). The
   Mesh Stack tab leaves the side column.
7. Pie → Lower Viewport → Schematic under the Left Viewport and the views,
   not under the Right Viewport.
8. Each zone button is lit while its zone is open. Close them in any
   order → the 3D view ends exactly at its size from step 5; the Mesh
   Stack tab is back in the side column at its old place; the Preview
   stops.

## Choosing content

9. With a zone open, its top row has icons (3D View, UV View, Preview,
   Render, Mesh Stack, Schematic, Node View, Shader Tree, Items); hover →
   names. The shown one is lit in the accent colour.
10. Click Render in the Left Viewport → the render window's picture and
    controls show there; F9 renders into it, and no Render window opens.
11. Click UV View in the Lower Viewport → a UV view there; orbit or pan it
    without touching the main 3D view.
12. While a zone is open, the main view has the same icon row: 3D View and
    UV View switch it in place; the other icons are greyed with a tooltip.
13. Pick Mesh Stack in the Lower Viewport while the Right Viewport shows it
    → it moves to the Lower Viewport and the Right one closes.
14. Close the Left Viewport and open it again → it shows what you picked
    last.
15. Switch to the UV layout → its own zones (none at first); back to Model
    → the zones as you left them. Quit and start again → the same.

## Any panel in a zone (#1454)

15a. Open the Lower Viewport. Click the ▾ at the right end of its icon row
     → a list: the usual panels with icons, then All Panels with the "+"
     menu's categories. All Panels → Data Lists → Channels → the Channels
     list fills the zone; "Channels" is written left of the ▾; no icon is
     lit. Click the Schematic icon → back to the Schematic.
15b. Right Viewport ▾ → All Panels → Properties → Properties leaves the
     side column and shows in the zone; pick Mesh Stack again → Properties
     is back at its old tab place.
15c. Close the Lower Viewport. Right-click its top-bar button (it has a
     small corner triangle) → the same list opens and the zone stays shut;
     pick Statistics → the zone opens with Statistics. Press and hold the
     button instead of right-clicking → the list opens too; a short click
     still just opens or closes the zone.

## Other

16. None of this leaves an undo step (Edit > Undo is unchanged).
17. Tap Alt+Space without moving → the pie stays; click Lower Viewport →
    it toggles. Tap again, Esc → closes, nothing changes.
